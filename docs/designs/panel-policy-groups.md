# 菜单栏面板策略组菜单设计

## 组件边界

- `src/features/panel/groups.rs` 拥有策略组菜单的全部业务逻辑与宿主全局状态：
  - 纯函数：`group_order`（从 `runtime.yaml` 读取 `proxy-groups` 名称顺序）、`build_groups`（过滤 `Selector` 且排除 `GLOBAL`，按顺序排序，组装当前成员、成员延迟与选中标记）、`overlay_provider_delays`（把 healthcheck 后 provider 返回的延迟写回成员）、`apply_selection`（切换成功后的乐观更新）、`delay_label`；
  - 全局状态 `PanelGroupsState`（`Global`）：`groups`、`order`、`expanded`（当前展开的组）、`loading`、`loaded`、`error`、`testing`（测速中的组）、`selecting`（切换中的成员）、`seq`（刷新 / 测速代际，用于丢弃过期结果）；
  - 后台操作：`refresh(cx)` 读取 `runtime.yaml` 顺序与 `/proxies`；`test_group(cx, group)` 调 `healthcheck_provider` 后 `fetch_provider` 与 `fetch_proxies`；`select_member(cx, group, member)` 调 `PUT /proxies/{group}`，按设置调用 `close_all_connections`，成功后调用 `ipok::auto_refresh` 并强制刷新策略组；
  - 所有会阻塞的系统调用 / 控制请求都在 `std::thread::spawn` 中完成，结果经 oneshot channel 回到 `AsyncApp::update` 更新全局状态并 `refresh_windows()`。
- `src/panel.rs` 只负责呈现：面板高度 `panel_height(items)` 包含固定高度 `GROUPS_HEIGHT = 244`（与 `panel.rs` 的 padding/gap 公式一致）；`groups_view` 显示标题「策略组」、刷新按钮，以及列表或组详情；`open` 时调用 `groups::collapse` 与 `groups::refresh`。
- 不把策略组塞进 `PanelItem` / `panel-items` 配置：它始终显示在已启用面板项目下方，设置页面板开关语义不变。

## 状态归属与并发

- 面板窗口运行在宿主进程；`PanelGroupsState` 是宿主全局，面板关闭后后台任务仍可安全写回，下一次打开直接显示最近结果并再次刷新。
- `seq` 机制：每次 `refresh` / `test_group` 开始递增 `seq`；完成时只在 `seq` 仍匹配时应用结果，避免较早的刷新覆盖刚切换后的状态。切换成功后用 `start_refresh(cx, true)` 启动新刷新，即使旧刷新仍在途也会被新代际取代。
- `loading` / `testing` / `selecting` 三个标记分别禁止重复刷新、重复测速、重复切换；`test_group` 开始时把 `loading` 清掉并由测速刷新接管数据。
- 测速超时：`timeout_ms * ceil(members / 10).max(1) + 30_000` ms，与主窗口分组测速一致；成员可能很多（如 AI专用），因此按钮显示加载态并允许用户关闭面板。
- 切换成功后：先乐观更新 `current` / `selected` / `delay`，再 `ipok::auto_refresh(cx)`（宿主全局 IP 报告自动刷新，受配额与最小间隔约束）与强制刷新；`close-connections-on-policy-change` 打开时同一后台线程调用 `close_all_connections`，失败只写警告日志。

## 数据流

1. 打开面板 → `groups::collapse(cx)` + `groups::refresh(cx)` → 后台线程读 `runtime.yaml`（顺序）、`read_controller`、`fetch_proxies` → `build_groups` → 更新 `PanelGroupsState` → 面板重绘。
2. 列表点击组行 → `expanded = Some(name)`（不发请求）→ 详情视图。
3. 详情点击「测速」→ 后台 `healthcheck_provider` → `fetch_provider` + `fetch_proxies` → 重建列表并 `overlay_provider_delays` → 更新状态。
4. 详情点击成员 → 后台 `select_member`（+ 可选断开连接）→ 成功乐观更新 → `ipok::auto_refresh` → 强制刷新。

## 错误与空态

- 加载中且无数据：`正在读取策略组…`；
- `fetch_proxies` 返回 `DelayError::CoreNotRunning` 时显示「内核未启动」原因；其他错误显示对应 `DelayError::message()`；
- 已加载但无 `Selector` 组：`还没有可用的策略组。`；
- 组没有成员：`这个组没有成员。`；
- 切换 / 测速 / 读取失败写入 `state.error`，在区块内以 `danger` 颜色显示，并写入 `[panel]` 日志；
- 延迟为空显示 `—`（muted），有色延迟按 `features::node_latency::band` 映射 success / warning / danger。

## 测试策略

- `groups.rs` 纯函数单测覆盖排序、过滤、当前成员与延迟、provider 延迟覆盖、乐观选择、延迟文案与 YAML 顺序解析；
- `panel.rs` 单测覆盖 `panel_height` 在三种面板项目组合下包含策略组固定高度；
- 门禁 `scripts/check.ps1` 验证 fmt / check / test / clippy。
