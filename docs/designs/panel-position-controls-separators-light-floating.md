# 面板跟随触发位置、核心控制区、策略组分隔线与浅色浮窗配色设计

## 1. 面板定位

- `panel::toggle(cx)` 保留为托盘/菜单栏触发入口，内部把托盘锚点换算为 points：
  - `tray::icon_rect(cx)` 返回物理像素矩形，用 `tray::icon_scale()` 转为 `Bounds<Pixels>`（x、y、宽、高都按 scale 换算）。
  - 托盘图标缺失或 scale 异常（不在 0.5..=4.0）时回退现有 `top_right`。
- 浮窗右键触发：
  - Windows：右键回调里直接取当前 `window.bounds()` 并调用 `panel::toggle_at(cx, Some(bounds))`（GPUI 的 `handle.update` 在回调内回读 bounds 可能返回空，因此不经过句柄回读）。
  - macOS：新增 `floating_window::bounds(cx)`（用 `place(cx)` + `WIDTH/HEIGHT`），`Event::OpenPanel` 分发到 `panel::toggle_from_floating(cx)`。
- 托盘图标缩放：Windows 的 `tray_icon` rect 是物理像素，`tray::icon_scale()` 用 `GetDpiForSystem() / 96` 转成逻辑点（本机 200% 缩放下 32×48 物理像素换算为 16×24 点），macOS 菜单栏沿用 1.0。
- 公共定位函数 `anchored_on(anchor, size, display) -> Bounds<Pixels>`：
  - 水平：以锚点中心居中，再夹取到 `display.left()+SIDE_GAP` 与 `display.right()-WIDTH-SIDE_GAP`。
  - 垂直：优先 `anchor.bottom() + GAP`（下方）；若面板底部超过 `display.bottom() - SIDE_GAP`，改放 `anchor.top() - GAP - height`（上方）；若上下都放不下，夹取到显示范围内。
  - 仍使用现有 `WIDTH`、`GAP`、`SIDE_GAP` 与显示器 bounds，和浮窗 `place_in` 相同的“夹回显示器”思路。
- `panel_height` 计入控制区固定高度 `CONTROLS_HEIGHT`：总高 = padding*2 + 数据项之和 + CONTROLS_HEIGHT + GROUPS_HEIGHT + GAP_BETWEEN*(items.len()+1)。
- 单测：保留菜单栏图标在点坐标下的旧行为（下方、居中、夹取）；新增托盘在屏幕底部时放到上方、浮窗锚点在底部时放到上方、浮窗锚点在顶部时放下方。

## 2. 核心控制区

新增 `src/features/panel/controls.rs`：

- `CoreMode` 枚举：`Rule/Global/Direct`，字符串 `rule/global/direct`，标签 `规则/全局/直连`，带 `parse` 与 `ALL`。
- `Action` 枚举：`Tun/Mode/SystemProxy/Reload/Restart`。
- 全局 `PanelControlsState`：`tun`、`mode`、`system_proxy`、`loading`、`busy`、`error`、`status`、`live`（核心状态是否成功读取过）、`seq`。
- `open(cx)`：从已保存设置初始化 `tun/mode/system_proxy`，随后后台 `GET /configs` 覆盖为核心真实值；失败时保留已保存值并在状态行提示“核心未连接，显示已保存设置”。
- 动作模式与策略组一致：`oneshot` + `std::thread::spawn` 做阻塞请求，`cx.spawn` 回 UI 线程更新状态并调用 `features::panel::notify(cx)`；同一时间只允许一个动作，动作期间设置 `busy` 并显示加载态。
- `set_mode`：读 runtime.yaml 的 controller，`PATCH /configs {"mode": ...}`；成功后更新 `state.mode`，并把新值交给主窗口子进程保存（`HostToChild::SetCoreMode`）或宿主直接 `MihomoSettings::set_live_text`。
- `set_tun`：`PATCH /configs {"tun":{"enable": ...}}`；成功后同样持久化 `tun.enable`。核心拒绝（如非管理员开启 TUN）时只显示错误、不修改设置。
- `set_system_proxy`：
  - 子进程在跑：发送 `HostToChild::SetSystemProxy`；子进程写 `application.yaml` 后通过 `SettingsChanged` 通知宿主，宿主 `reload_host_settings` 重读配置、调用 `system_proxy::refresh/check_now`，并调用 `controls::settings_reloaded` 同步界面状态/错误。
  - 子进程不在：宿主直接 `ApplicationSettings::set_system_proxy` 后调用 `system_proxy::refresh`，错误写入控制区。
- `reload`：后台调用 `mihomo_controller::reload_config(controller, runtime_path)`（`PUT /configs?force=true`），随后再 `GET /configs` 刷新界面状态，成功写状态行“已重载核心配置”。
- `restart`：
  - 若 `window_process::send_command(cx, &HostToChild::RestartCore)` 成功，子进程 `main_window::restart_core` 调 `App::restart_core`（沿用现有停止→启动、TUN/服务处理），面板显示“已请求主窗口重启核心”。
  - 否则宿主后台执行：数据目录的服务归属且运行中则 `core_service::send(data_dir, "restart")`；否则 `process::stop_recorded` + `process::start_managed` 使用现有 runtime.yaml 重启，完成后刷新控制项与统计流。失败显示错误。
- `settings_reloaded(cx)`：宿主重读配置后同步 `system_proxy`；核心未读取时同步已保存的 `tun/mode`。

界面（`panel.rs::controls_view`，位于数据项与策略组之间，固定高度 `CONTROLS_HEIGHT = 120`）：

1. 第一行：`Switch`（`gpui_kit::component::switch::Switch`，small）加“TUN”“系统代理”开关与状态文字（与状态栏一致）。
2. 第二行：“模式”标签 + 规则/全局/直连三段按钮，选中项使用 primary 淡底与 primary 文字，未选中 muted。
3. 第三行：“重载配置”“重启核心”两个 ghost/small 按钮（带刷新图标可选），按动作进入 loading/disabled。
4. 第四行：单行截断状态/错误文字，错误用 danger 色，状态用 muted 色。

## 3. 核心控制器接口

`src/features/mihomo_controller/mod.rs` 新增：

- `CoreConfigState { mode: Option<String>, tun_enabled: Option<bool> }` 与 `parse_config(body) -> Result<CoreConfigState, String>`。
- `fetch_config(controller) -> Result<CoreConfigState, String>`：`GET /configs`，走现有本地 socket/pipe 或 HTTP 回退；401/403 与连接失败给出中文错误。
- `patch_config(controller, &serde_json::Value) -> Result<(), String>`：`PATCH /configs`，2xx 成功，>=400 解析 `message` 或原 body 返回错误。
- `set_mode(controller, mode)`、`set_tun_enabled(controller, enabled)`、`fetch_config_now()` 便捷封装。
- 共享 JSON 请求路径：本地端点用 `request_over_local_with`（已支持 method+body）；HTTP 回退发送原始 JSON body 并设置 `Content-Type: application/json`。同时修复 `reload_config` 的 HTTP 回退（此前 `.json(&String)` 会把 JSON 再编码为字符串），确保重载在 TCP 回退下真实生效。
- Windows 本地管道连接：mihomo 的控制器管道同一时刻只服务一个连接，而面板打开时会同时读取策略组与核心配置；`request_over_local_with` 对 `ERROR_PIPE_BUSY`（raw OS error 231）在请求超时内每 20 ms 重试，避免把瞬时忙误报成“核心未运行”。
- 单测：`parse_config` 解析 mode/tun；`serve_once` 验证 GET /configs 请求路径与解析、PATCH /configs 请求行/授权头/JSON body、PATCH 错误响应传播、reload PUT body 是 JSON 对象。

## 4. 实时保存（不重生成整份运行时）

`src/features/mihomo_config/mod.rs` 新增：

- `set_live_bool/set_live_text(cx, path, value) -> Result<(), String>`：更新内存值并 `save_overrides()`（写 settings.yaml、通知 config_change），然后把 path 的值原子写回已有 `runtime.yaml`（缺失时跳过），不调用 `regenerate_runtime`，因此不会重算订阅、重载核心或覆盖验证环境中的控制器地址。
- runtime.yaml 写入使用新的嵌套 setter，缺失父映射时自动创建，非映射结构返回错误；写入失败返回错误.
- 重启或下次由主窗口启动核心时仍会按 settings.yaml 重新生成完整 runtime.yaml，持久化不丢失。
- 单测：临时 runtime.yaml 上验证 mode/tun 更新、现有无关字段保留、父映射缺失时创建、非映射返回错误。

## 5. 跨进程协议与配置写者

- `HostToChild` 新增：`SetCoreMode { mode: String }`、`SetTunEnabled { enabled: bool }`、`SetSystemProxy { enabled: bool }`、`RestartCore`。
- 子进程 `handle_command`：
  - SetCoreMode / SetTunEnabled 调 `MihomoSettings::set_live_*`（触发 `SettingsChanged`，宿主重读）；
  - SetSystemProxy 调 `ApplicationSettings::set_system_proxy`；
  - RestartCore 调新增 `main_window::restart_core(cx)`（存在 App 实体时 `app.restart_core(cx)`）。
- 宿主 `reload_host_settings`：系统代理刷新失败时写入 control 区错误；结束后调用 `panel::controls::settings_reloaded(cx)`，面板可见时重绘。
- 协议往返测试补齐四个新变体。
- Windows 服务归属保护：`core_service::is_running(data_dir)` 在 Windows 上先检查 `<data_dir>/core-service-task.txt` 是否指向当前可执行文件，`restart_if_installed` 在服务属于另一份程序时直接返回 `Ok(false)`。这样隔离副本/另一份安装不会重启、停止或误判用户已安装的全局服务。

## 6. 策略组分隔线

`panel.rs::group_list_view` 的每个组行前（第一组除外）插入 `div().id("panel-group-divider-<index>").h(px(1.)).mx(px(1.)).bg(cx.theme().border).flex_shrink_0()`。列表仍使用原有滚动容器和 `gap_1`，分隔线与行同宽，列表与详情固定高度不变。

## 7. 浮窗浅色配色

在 `floating_window/mod.rs` 新增跨平台 `FloatingLook` 与 `floating_look(cx, opacity, score) -> FloatingLook`（读 `ApplicationSettings::current_mode(cx).is_dark()`）：

- 深色模式：与现有公式逐项相同（背景 theme.background + opacity；分数/方块/空方块与速率颜色都乘 opacity；不改色值）。
- 浅色模式：
  - 背景：`#FFFFFF`，`a = opacity.max(0.88)`；
  - 边框：`#D2D2D2`（alpha 0.9），仅在浅色模式绘制 1px border；
  - 分数颜色（按 IPOK 阈值）：0–14 `#065f46`、15–49 `#166534`、50–69 `#854d0e`、70+ `#991b1b`；无分数 `#475569`；
  - 分数方块：分数色 alpha 0.16；无分数/无报告：`#475569` alpha 0.12；
  - 上传 `#92400e`、下载 `#166534`；
  - 所有文字/图标 alpha=1，不随 opacity 淡出。
- 对比度：上述深色文字在“白色 88% 叠加黑色桌面”的最坏合成背景 `#E0E0E0` 上均 ≥ 4.95:1（单测用 sRGB 相对亮度计算断言 ≥ 4.5）。
- mac `labels(cx)` 用 `FloatingLook` 转 `Look`；Windows `gpui_window.rs` 用 `FloatingLook` 替换原 opacity 乘法，浅色时加 border。
- 单测：浅色各分数档、上传/下载、无分数文字对比度 ≥ 4.5；深色 look 背景 alpha==opacity、文字 alpha==opacity、分数色等于 `ip_report::risk_color`（或直接验证与旧公式一致）。

## 8. 验证工具

- `scripts/verify/fake-core.ps1`：维护内存 `configs` 状态（初始 mode=rule、tun.enable=false），支持：
  - `GET /configs` 返回完整状态；
  - `PATCH /configs` 读取 `Content-Length` body 并更新 mode/tun，返回 204；
  - `PUT /configs?force=true` 清除/记录重载次数并返回 204；
  - 日志打印请求方法、路径与 body，便于核对接口调用。
- 验证将优先使用隔离真实 mihomo（复制运行时配置、改独立 mixed-port 与独立命名管道、关闭 TUN、删除隔离 PID/服务标记、silent-launch 打开避免子进程覆盖 runtime.yaml），用于验证真实 PATCH/GET/PUT 与真实重启、系统代理；TUN 在非管理员隔离进程无法实际创建 TUN 设备，用 fake-core 协议级验证开关请求与状态。
