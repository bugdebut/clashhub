# 主窗口拆进独立子进程：设计

日期：2026-12-15
关联计划：`docs/plans/main-window-child-process.md`，ADR 0049。

## 1. 进程边界

```text
宿主进程（默认 ClashHub）
  ├─ GPUI 运行时（macOS 始终 Accessory / 无 Dock）
  ├─ 托盘图标 + 菜单（tray.rs）
  ├─ 状态浮窗（macOS 原生 AppKit 图层；其他系统 GPUI 浮窗）
  ├─ 面板（GPUI PopUp 窗口）
  ├─ 后台：配置全局、系统代理守护、核心统计读取、IP 报告（唯一外部请求方）、日志唯一写入方
  └─ 子进程监督 window_process.rs
        │ std::process::Command + stdin/stdout 管道（JSON 行）
        ▼
主窗口子进程（ClashHub --main-window）
  ├─ GPUI 运行时（默认 Regular，独立 Dock/任务栏）
  ├─ 主窗口 + 现有 App/页面/功能（沿用 app::build、pages/*）
  ├─ 自己的核心统计/日志/连接读者（只在窗口存活期间）
  ├─ 不安装托盘、不创建浮窗、不启动系统代理守护、不请求 IP 报告外部接口
  └─ 窗口关闭 → 保存尺寸 → 退出进程
```

选择理由：页面与 `App` 共 6600 行且直接依赖大量 feature 全局状态；把整个主窗口视图与 `App` 留在子进程可以把改动限制在进程边界和少量同步点，同时完整满足“关主窗口即释放主窗口内存/GPU 堆”的目标。宿主与子进程共享数据目录与 SQLite/配置文件，不复制业务模型。

## 2. 角色与入口（`src/role.rs`、`src/main.rs`）

`Role::parse(args)`：
- `--core-service <data_dir>` → CoreService（保持现有提权服务行为，优先匹配）；
- `--main-window` → MainWindow；
- 其他 → Host。
角色写入进程级静态量（默认 Host），供 feature 判断自身所在进程。`main` 按角色分支：CoreService 直接运行服务；MainWindow 调用 `main_window::run()`，跳过迁移/清理旧包；Host 执行现有迁移、清理与宿主初始化。

## 3. IPC 协议（`src/window_process.rs` / 子进程侧 `src/window_ipc` 逻辑）

宿主与子进程是父子关系，使用匿名标准输入/输出管道承载换行分隔的 JSON，不依赖 Unix socket / 命名管道路径，避免权限与残留 socket 问题，也天然跨 macOS/Windows/Linux。

- 宿主 → 子进程 `HostToChild`：`Focus`、`ShowReport`、`IpReportChanged`、`FloatingMoved { x, y }`、`Quit`。
- 子进程 → 宿主 `ChildToHost`：`Log { level, scope, message }`、`SettingsChanged`、`RefreshIpReport`、`QuitApp`。
- 非法/非 JSON 行（第三方打印等）在宿主读取线程忽略；子进程日志通过同一 stdout 锁串行化，保证行完整。
- 宿主用独立线程读取子进程 stdout，逐行解析后经 `futures` 无界通道送回 GPUI 主线程事件循环；同一线程在 stdout EOF 后 `wait()`，发送 `Exited { generation, status }`。
- 每次启动递增 `generation`，旧子进程迟到的退出事件被忽略；宿主写 stdin 失败视为子进程已退出并重新启动一次。

## 4. 宿主侧监督（`window_process.rs`）

全局 `WindowProcess`：`events` 发送端、`generation`、`child: Option<RunningChild { stdin, pid, generation }>`、`quit_when_closed`。

- `init(cx)`：建立事件通道并在 GPUI 中起接收任务；注册 IP 报告通知回调。
- `open_or_focus(cx, show_report)`：已有子进程则写 `Focus`/`ShowReport`；否则 spawn 当前可执行文件 `--main-window`（stdin/stdout piped，stderr 继承），成功后立即写入对应命令（ShowReport 会等待子进程窗口就绪后再执行）。spawn 失败写 `[window]` 日志。
- 事件处理：
  - `Log` → `logging::write_from_window` 写入宿主日志文件；
  - `SettingsChanged` → `reload_host_settings(cx)`（见第 6 节）；
  - `RefreshIpReport` → 宿主 `ipok::refresh(cx)`；
  - `QuitApp` → 宿主 `tray::quit_the_program(cx)`（按设置停内核后退出）；
  - `Exited` → 清除子进程状态、日志退出码、`app::stop_window_readers(cx)`、`memory::give_back_later()`、重读配置；若 `quit_when_closed`（托盘不可用的回退）则 `cx.quit()`。
- `request_quit(cx)`：写 `Quit`、关闭 stdin 并递增 generation，使旧子进程的迟到事件被忽略；宿主退出关闭管道使子进程在 EOF 时自退。
- `ChildToHost::StartCore { request }` → 宿主在工作线程执行 `core_manager::process::start_managed`（路径由 `core_manager` 从数据目录计算），结果以 `HostToChild::CoreStarted { request, result }` 回复给子进程等待中的工作线程；宿主持有内核输出管道并写入宿主日志。`CoreRunning` 用于提权服务启动内核后让宿主刷新 PAC/系统代理。
- `ChildToHost::QuitForUpdate`：宿主记录日志后直接 `cx.quit()`（不停止内核）；子进程的 stdin 读到 EOF 时根据 `RESTART_ON_HOST_GONE` 启动新版本再退出。
- `Exited` 事件：子进程正常退出写 info、异常写 warn，清空 child、`memory::give_back_later()` 并安排重读配置；`quit_when_closed` 时走 `tray::quit_the_program`。
- `save_floating_position(cx, x, y) -> bool`：子进程运行时发送 `FloatingMoved`；否则宿主直接写配置。

## 5. 子进程主窗口（`src/main_window.rs`）

- `run()`：`application().with_assets(AppAssets).run(|cx| { ... })`。初始化顺序：`gpui_kit::init` → `application_config::init` → `window_ipc::init_child`（安装 stdout 写入器、日志桥、配置/报告钩子、stdin 读取线程与命令处理任务）→ `network_interfaces::init` → `mihomo_config::init` → `icons::init` → 应用图标与卡死监视器 → `cx.set_quit_mode(QuitMode::Explicit)` → 打开主窗口。不调用 `system_proxy::start_guard`，不安装托盘、不打开浮窗、不调用 `ipok::start_watch`。
- 窗口创建沿用原 `tray.rs` 的尺寸策略与 `window_options`（迁移到本模块并带走纯函数测试）：读取 `ApplicationSettings::window_size`、`open_window` 中 `cx.new(app::build)`、bounds observer 更新全局 `MainWindowState.size`，完成后记录 window/app handle、应用挂起的 `show_report`、激活窗口。统计流由宿主单一读取并经 `window_ipc` 转发，子进程不调用 `sync_core_stats`（ADR 0051，`docs/designs/host-single-traffic-stream.md`）。
- `MainWindowState`：window handle、app entity、size、pending_show_report、quit_cause（None/WindowClosed/HostRequested）、size_saved。
- 关闭/退出：
  - 主窗口 `on_window_closed`（仅匹配主窗口 id）→ 保存窗口尺寸 → `quit_cause = WindowClosed` → `cx.quit()`；
  - 收到 `HostCommand::Quit` 或 stdin EOF → `quit_cause = HostRequested` → 保存尺寸 → `cx.quit()`；
  - `on_app_quit`：保存尺寸；若 `quit_cause == None`（macOS Cmd+Q / Dock 退出等平台级退出）→ 发送 `QuitApp` 给宿主；窗口关闭与宿主请求的退出不回发。
- 命令处理：`Focus`/`ShowReport` 在窗口尚未就绪时记为 pending；`IpReportChanged` 调 `ipok::reload_cache(cx)`，`IpReportFailed` 调 `ipok::report_failed(cx, error)`；`FloatingMoved` 调 `ApplicationSettings::set_floating_window_position` 落盘；`CoreStarted` 把结果交给等待中的 `start_managed_core` 线程。
- `main_window::is_open(cx)` 在子进程判断主窗口是否打开（供 `traffic_is_drawn_as_curve` 等使用），宿主恒为 false。`app::stats_are_wanted` 另把宿主的 `window_process::is_running(cx)` 算作主窗口在显示统计（ADR 0051），`app::sync_core_stats` 在 `MainWindow` 角色空操作；子进程的命令处理把统计消息交给 `core_stats::accept_relayed`。

## 6. 状态一致性

### 配置（application.yaml / settings.yaml）
- 新增 `features/config_change.rs`：进程内监听钩子；`application_config::save_overrides` 与 `mihomo_config::save_overrides` 成功后调用 `notify()`。宿主未注册监听（no-op）；子进程注册监听 → 发送 `SettingsChanged`。
- 宿主 `ApplicationSettings::reload` 与 `MihomoSettings::reload` 从磁盘重读并替换全局；重读后宿主执行：`apply_theme`、`logging::apply_policy`、仅当代理相关设置（开关/地址/PAC/直连列表/守护/混合端口）变化时 `system_proxy::refresh` + `check_now`、`floating_window::sync_with_setting`、`app::sync_core_stats`、`tray::apply_settings`、`cx.refresh_windows()`。`SettingsChanged` 在宿主做 150ms 防抖合并，避免连续保存反复操作系统代理。
- 系统代理归宿主：`system_proxy::refresh` / `apply_from_settings` / `check_now` 在窗口进程为空操作；设置页写入配置后由宿主重读并应用。
- 浮窗开关：settings 页面在子进程写配置后调用 `floating_window::sync_with_setting`；该函数在子进程直接返回（由宿主收到 SettingsChanged 后执行打开/关闭），宿主才真正操作窗口。菜单栏测速同理统一走 `tray::apply_settings`（子进程无托盘时为空操作）。
- 宿主侧唯一的配置写者风险：浮窗拖动位置。宿主在子进程运行时把位置通过 `FloatingMoved` 交给子进程代写，子进程写后回传 SettingsChanged；子进程未运行时宿主直接写。避免两个进程各自全量覆盖同一 YAML 的竞态。

### 日志
- 宿主是唯一日志文件写者（保留现有轮转/策略）。子进程通过 `logging::init_window(cx, send)` 安装桥接 logger，把 `(level, scope, message)` 经 stdout 发给宿主；宿主 `logging::write_from_window` 用与本地 logger 相同的行格式写入。子进程启动/退出、卡死监视、feature 日志都能在同一个日志里看到。

### IP 报告
- 宿主独占外部请求：`ipok::start_watch` + `ensure_report` 保持现状；刷新完成时调用报告监听器，成功发 `IpReportChanged`，失败发 `IpReportFailed { error }`。
- 子进程 `ipok::follow_host(request_refresh)`：`ensure_report` 只读本地缓存不请求外部；`refresh` 触发时在子进程置 loading 并发送 `RefreshIpReport`，收到宿主 `IpReportChanged` 后 `reload_cache` 更新自身全局并刷新窗口，收到 `IpReportFailed` 后清除 loading 并显示原因。父进程先启动刷新，子进程只等缓存/事件，避免消耗双份日配额。

### 后台任务归属
- 宿主：`system_proxy::start_guard`、`ipok::start_watch`、`ipok::ensure_report`、`core_stats`（`/traffic` 与 `/memory` 的唯一读取方：托盘/浮窗/面板所需，主窗口子进程存在时也读并把样本经 `window_ipc` 转发）、托盘/浮窗/面板事件、日志写入、托管内核的实际启动与其输出管道。
- 子进程：`app::build` 原有窗口期任务（初始化/内核检查/核心服务状态监视/订阅自动更新/核心自启）与页面读者（连接、核心日志；统计样本由宿主转发）；随主窗口退出全部结束——与拆分前“关窗后 App 被丢弃”的行为一致。子进程需要启动托管内核时通过 IPC 请求宿主；提权（TUN）路径仍由子进程调用内核服务后通知宿主刷新系统代理。

## 7. 平台差异处理

- macOS：宿主启动一律 `with_windowing(WindowingRequest::Headless)`（Accessory），去除原 `show_in_dock`/`hide_from_dock` 切换；子进程默认 Regular 并在窗口就绪/收到 Focus 时 `cx.activate(true)` + `window.activate_window()`。Dock 图标与菜单栏自然只属于子进程，关窗退出即消失。`on_app_quit` 区分窗口关闭与平台退出，后者发 `QuitApp` 让宿主退出整个程序。
- Windows：同一 GUI 子系统可执行文件以 `--main-window` 启动，不创建控制台；主窗口拥有任务栏按钮，宿主留在托盘。管道为匿名管道，无命名管道冲突。
- Linux/其他：子进程继承显示环境变量；托盘不可用时宿主启动子进程并设置 `quit_when_closed`，子进程关闭后宿主退出，避免残留不可见进程。

## 8. 测试与验证

- 新增单元测试：角色解析优先级、IPC 消息往返/未知行忽略、窗口尺寸与主窗口识别（迁移原测试）、`config_change` 监听调用、日志行格式、IP 报告 follower 不即时抓取（只读缓存）。
- 保留并运行既有关闭内存/清缓存测试（函数保留但主窗口退出改由进程退出保证）、页面渲染测试。
- 实机验证（macOS arm64）：安装 release 后检查宿主/子进程 pid、`lsappinfo` 类型、窗口 owner、托盘菜单打开主窗口与关闭、子进程退出与重新打开、host 内存回落、日志、浮窗与面板；内核服务 pid 44193 不动。
- Windows/Linux 无法在本机运行，门禁编译通过后如实标注未实机验证。

## 9. 错误与边界

- 子进程启动失败：写日志；托盘仍可重试；无托盘回退时宿主退出避免不可见。
- 子进程崩溃：宿主 `Exited` 收到状态并清理；下次点击重新启动；管道 EOF 保证正常退出路径。
- 宿主退出/崩溃：关闭 stdin 或进程结束使子进程读到 EOF 并退出。
- 配置损坏：reload 失败保留原全局并写 warn，不崩溃宿主。
- 日志/管道写入失败：静默丢弃，不影响界面操作。
