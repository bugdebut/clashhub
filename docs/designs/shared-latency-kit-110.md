# 设计：共享测速结果与面板操作

## 1. 延迟板（`src/features/node_latency/board.rs`）

- `Record { name, rtt_ms: Option<u64>, reason: String, via: String, at_ms: u64 }`，`Serialize` / `Deserialize`，可直接放进 IPC 消息。`rtt_ms = Some(ms)` 为测得的延迟，`None` 为失败（`reason` 说明），`at_ms` 为测量时刻的 UNIX 毫秒。
- `Record::latency()` 转成页面使用的 `Latency::{Measured, Failed}`；`Record::measured(name, ms, via)`、`Record::failed(name, reason)` 生成当前时刻的记录；`from_results(&[(String, Latency)]) -> Vec<Record>` 把主窗口既有结果转成记录（`Pending` 跳过）。
- 进程内全局 `OnceLock<Mutex<HashMap<String, Record>>>`：
  - `snapshot() -> Vec<Record>`：按名称排序，便于 IPC 与测试稳定。
  - `get(name)`：单条读取。
  - `publish(records) -> Vec<Record>`：本进程新结果总是覆盖，返回同一批记录供转发。
  - `merge(records) -> Vec<Record>`：来自另一进程的记录只在目标不存在或 `incoming.at_ms > existing.at_ms` 时接收；返回被接收的那部分。收到对方记录后不再回发，避免来回转发。
  - `latency_map() -> HashMap<String, Latency>`：给页面状态用。
  - `#[doc(hidden)] pub fn clear()`：供测试清理全局状态。

## 2. mihomo 控制器（`src/features/mihomo_controller/mod.rs`）

- `DelayError::GroupNotFound`：`404` 用于组接口，消息「核心中没有该策略组，可能需要重新生成运行时配置」。
- `delay_request_timeout(timeout_ms) -> Duration`：`timeout_ms + HTTP_MARGIN`。组测速由内核按整体 `timeout` 并发执行全部成员，不再按「每 10 人一轮」放大超时。
- `group_delay_url(controller, group, test_url, timeout_ms)`：路径 `/group/{encode_uri_component(group)}/delay`，查询 `url=...&timeout=...`；`.` 与 `..` 拒绝。
- `parse_group_delay(status, body) -> Result<BTreeMap<String, u64>, DelayError>`：
  - 2xx：解析 JSON 对象为 `name -> ms`，过滤 `0`（mihomo 用 0 表示不可达；实际组接口只返回成功项）。
  - 400 `BadRequest`、401/403 `Unauthorized`、404 `GroupNotFound`、503 `TestFailed`。
  - 504：mihomo 在全部成员失败时返回 `{"message":"get delay: all proxies timeout"}`，视为 `Ok(空表)`（每个成员按不可达显示）；其他 504 视为 `Timeout`。
  - 其余状态 `Status(code)`，JSON 形状不对 `BadResponse`。
- `fetch_status_body(controller, url, timeout)`：统一本地套接字与 HTTP 两条路径，返回状态码与响应体；`test_node_delay` 与 `test_group_delay` 共用。
- `test_group_delay(controller, group, test_url, timeout_ms)`：调用组接口并解析。
- `test_node_delay(controller, provider, node, test_url, timeout_ms)`：先请求 `/proxies/{node}/delay`；只有返回 `NodeNotFound` 且 `provider` 存在时，才回退旧的 `provider_delay_url`（provider 内联节点）。其余错误原样返回。
- `test_nodes_delay(controller, provider, nodes, test_url, timeout_ms, parallel)`：`std::thread::scope` + 原子下标 + 结果互斥表，并发上限 `parallel`（调用方传 10，与内核 provider 测速并发一致）；按输入顺序返回 `Vec<(String, Result<u64, DelayError>)>`，单个节点失败不影响其他节点。

## 3. 面板（`src/features/panel/groups.rs`）

- `test_path(path, group, test_url, timeout_ms) -> Result<BTreeMap<String, u64>, String>`：读取 controller 后调用 `test_group_delay`；`CoreNotRunning` 映射为「内核未启动，无法测速」，其余「测速失败：{message}」。
- `group_records(member_names, delays, via) -> Vec<Record>`：命中表为 `measured`，缺失成员为 `failed("节点不可达")`。
- `overlay_records(groups, records) -> bool`：按成员名覆盖 `PanelMember.delay`（成功写 `Some(ms)`，失败写 `None`），并把每个组的 `delay` 设为当前成员的值；返回值表示是否有变化。
- `apply_board(cx)`：把延迟板快照覆盖到 `PanelGroupsState.groups`，变化时 `panel::notify`（仅在面板可见时重绘）。
- `accept_records(cx, records)`：宿主收到子进程记录时调用，先 `merge` 进延迟板，再 `apply_board`。
- `test_group` 完成：成员列表与 `seq` 一致时才发布；`publish` 后覆盖面板状态、`window_process::send_latency` 转发给主窗口、`notify`。
- `load_path`：`build_groups` 之后叠加延迟板快照，新打开的面板直接显示共享结果。

## 4. 主窗口（`src/app.rs`）

- `measure_group_latency`：线程内 `test_group_delay(&controller, &group_name, &test_url, timeout_ms)`；结果为组内每个成员生成 `Latency`（命中为 Measured，缺失为 Failed("节点不可达")）；watchdog 截止时间改为 `delay_request_timeout(timeout_ms) + 15s`。完成后发布延迟板、`send_to_host(ChildToHost::Latency)`、写入 `subscriptions.latency` 与数据库。
- `measure_node_speed`：沿用 `test_node_delay(Some(&provider), ...)`（现在优先 `/proxies/{node}/delay`，404 回退 provider）。完成且节点已知时写入页面、发布、发送宿主、写库。
- `measure_providers_latency`：每个被选中的订阅，用 `test_nodes_delay(&controller, Some(&group.name), &group.nodes, &test_url, timeout_ms, 10)` 逐节点测；汇总为 `(name, Latency)` 列表（失败保留 `DelayError::message()`）；完成时发布、发送宿主、写入页面与数据库。
- `apply_shared_latency(&mut self, records)`：把记录写入 `subscriptions.latency` 并 `save_measured_delays`。
- `apply_board_latencies(&mut self)`：把延迟板快照叠加到页面延迟表（不写库）。在 `build` 末尾、`load_node_catalog` 读完数据库之后、`apply_core_providers` 读完内核 history 之后调用，保证共享的测速结果优先于数据库/历史值。
- `accept_latency_records(cx, records)`（公开给 IPC）：`board::merge`，有接收则取打开的 `Entity<App>` 更新并 `cx.notify()`；窗口尚未打开时记录已进延迟板，`build` / `load_node_catalog` 会叠加。
- `src/main_window.rs` 新增 `pub(crate) fn app_entity(cx: &mut gpui_kit::App) -> Option<Entity<crate::app::App>>`。

## 5. 进程通信（`window_ipc.rs` / `window_process.rs`）

- `HostToChild::Latency { records: Vec<Record> }`、`ChildToHost::Latency { records: Vec<Record> }`（kebab-case 标签 `latency`）。
- 宿主 `spawn_child` 在发送 stats 快照后，若延迟板非空发送 `HostToChild::Latency` 全量快照。
- 宿主 `send_latency(cx, records)`：无子进程或空列表不发；否则 `send_command`。
- 子进程 `handle_command`：`HostToChild::Latency` → `app::accept_latency_records(cx, records)`。
- 宿主 `handle_event`：`ChildToHost::Latency` → `panel::groups::accept_records(cx, records)`。即使面板收起也更新 `PanelGroupsState`，下次打开即是新值。

## 6. 浮窗右键

- 非 macOS（`floating_window/gpui_window.rs`）：`FloatingView::render` 根 div 增加 `.on_mouse_down(MouseButton::Right, |_, _, cx| crate::panel::toggle(cx))`；左键拖动与双击逻辑不变。
- macOS（`floating_window/mac.rs`）：`Event::OpenPanel`；`FloatingView` 实现 `#[unsafe(method(rightMouseDown:))]` 发送该事件（不启动拖动、不改窗口位置）。`floating_window/mod.rs::events` 分发到 `crate::panel::toggle(cx)`。
- 面板位置沿用 `panel_bounds`：托盘图标位置可用时在图标下方居中，否则屏幕右上角。

## 7. 面板图标按钮（`src/panel.rs`）

- 返回：`Button::new("panel-group-back").ghost().small().icon(IconName::ArrowLeft).tooltip("返回")`。
- 测速：`Button::new("panel-group-test").ghost().small().icon(IconName::Gauge).tooltip(if testing { "测速中" } else { "测速" }).loading(testing)`；点击条件（`testing.is_none()`）不变。

## 8. 依赖升级（gpui-kit 1.1.0）

- `Cargo.toml`：两处 `gpui-kit` 改为 `"1.1.0"`，特性不变；删除 `[patch.crates-io]` 段。
- `vendor/gpui-fast-windows/`：上游 `gpui-fast-windows 0.1.24` 的 `platform.rs` 已原生按「先取走帧请求、不可呈现时丢弃并清信号」处理，补丁不再需要；用 `git rm -r` 退役（若命令被拒则保留目录并在 ADR 0050 说明）。
- `Cargo.lock`：由 cargo 重新解析；核对 `cargo tree -i gpui-kit`、`cargo tree -i gpui-fast-windows`，各一份且版本正确。
- 文档：更新 `docs/technology/stack.md` 的 GPUI Kit / GPUI Fast / GPUI Kit Assets 版本与补丁退役说明；`docs/decisions/0050-*` 追加退役记录；新增 `docs/decisions/0051-gpui-kit-1-1-0.md`。

## 9. 测试策略

- 控制器：组 URL 生成与编码、`parse_group_delay` 各状态、504 全部失败语义、组接口 mock 请求行、节点测速优先 `/proxies/.../delay`、404 回退 provider、`test_nodes_delay` 并发顺序与单个失败隔离。
- 延迟板：发布覆盖、合并只接收更新记录、快照排序、`Latency` 互转、结果转换、夹具清理。
- 面板：`group_records` 成功/失败、`overlay_records` 覆盖成员与组延迟并报告变化。
- IPC：两种延迟消息 JSON 行往返。
- 图标：`every_icon_the_program_uses_can_be_loaded` 覆盖新增的 `ArrowLeft`、`Gauge`。
- 既有的测速与 IPC 测试随新接口更新；门禁 `scripts/check.ps1` 全量运行。

## 10. 错误与空状态

- 面板测速出错（内核未启动、组不存在、参数被拒、超时）显示在分组详情的错误行；全部成员失败时每个成员显示「—」，不弹错误横幅。
- 主窗口保留各自原有错误展示（`node_groups.error`、`subscriptions.latency_error`、节点卡片失败原因）。
- 延迟板为空时子进程不发送快照；主窗口未打开时宿主收到的记录只进延迟板，等窗口构建后叠加。
