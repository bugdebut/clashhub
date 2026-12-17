# 0051：宿主进程单条读取 /traffic 与 /memory 并转发给主窗口

## 背景

- 此前宿主进程与主窗口子进程各自向 mihomo 控制器开启 `/traffic` 与 `/memory` 两条 WebSocket 读取线程：宿主的样本供浮窗、菜单栏测速与菜单栏面板，子进程的样本供状态栏、概览页流量卡与内存卡。
- 两条连接相互独立，样本的到达时刻与统计窗口不同拍：同一时刻状态栏和浮窗可能一个显示 `0 B/s`、另一个显示非零，内存数值也会各自缓慢变化；门槛与刷新节奏统一后这只是缩小了差别，没有消除数据源本身的两份。
- 重复连接也意味着每个进程各一套读取线程与 JSON 解析，且内核控制器多一份订阅者；主窗口开着而没有任何其他显示时，宿主的读取是多余的。
- 已有 `window_process` / `window_ipc` 的 stdin/stdout 逐行 JSON 管道承载宿主与主窗口子进程之间的命令（如 `ipok` 报告、内核启动/停止）；把统计样本并入同一条管道不需要新机制。

## 决策

1. **宿主进程是 `/traffic` 与 `/memory` 的唯一读取方**。`core_stats` 的读取线程只由宿主调用（`app::sync_core_stats` 在 `MainWindow` 角色直接返回），主窗口子进程不再连接控制器读统计。
2. **复用现有管道转发**。`window_ipc::HostToChild` 增加 `stats-connected`、`stats-traffic`、`stats-memory`、`stats-error` 四个 JSON 行变体。`core_stats::carry` 在 `StatsState::apply(event)` 返回 `changed` 时，通过全局观察者 `core_stats::watch_events` 通知 `window_process` 转发；`window_process::init` 注册观察者并调用 `stats_command`/`send_command`。`features` 不反向依赖顶层模块。
3. **只转发状态有变化的事件**。重复的同一错误、已经连接时的重复 `Connected` 不转发也不重绘，宿主与子进程对「重复事件不算变化」的判断一致。迟到打开的子进程由 `spawn_child` 在 `sync_core_stats` 之后发送一次状态快照（`stats_status_command`：有错误先发 `StatsError`，其次 `running` 发 `StatsConnected`，否则不发），只补状态、不重放旧样本。
4. **多平台共用同一条路径**。`window_process` / `window_ipc` 在 Windows、macOS、Linux 上相同；Windows 的主窗口在子进程、浮窗在宿主原生窗口，macOS 的浮窗与菜单栏测速也在宿主，Linux 托盘不可用时仍按 `quit_when_closed` 退出。宿主 `Event::Exited` 在 `schedule_reload` 之前立即重新计算是否继续读，全部消费者消失后立刻停止读取。
5. **性能门控**。`StatsReader` 记录 `last_paint`，宿主与子进程共用纯函数 `refresh_due` 与 `repaint_interval`（画曲线 1 秒、普通数字 2 秒）；`refresh_if_due` 只在本次进程确有显示统计的窗口（`main_window::is_open || panel::is_open || floating_window::is_open`）时才 `cx.refresh_windows()`。宿主没有可见窗口时只读流转发、不唤醒重绘；每条流每秒最多一行 IPC（traffic、memory 各一行），随 UI 线程同步写入管道，由子进程 stdin 线程立即读走。
6. **初始化顺序**。`main.rs` 先 `window_process::init` 注册转发观察者，再 `app::sync_core_stats`，保证第一次读取前观察者已就位；`main_window::open` 的子进程开窗回调移除 `sync_core_stats`；找不到内核运行配置的错误改发 `StatsEvent::Error("找不到内核的运行配置")` 走同一 apply 与转发路径。

## 候选方案与后果

- **保持两个进程各自读取**：不采用。门槛和节流只能对齐显示口径，无法让两边拿到同一条样本，状态栏与浮窗仍可能不同拍，也保留两份内核连接。
- **只迁 `/traffic`、`/memory` 留给子进程自读**：不采用。内存卡的数值仍与宿主/面板可能不同，且需要维护两套读取路径；设计与实施的复杂度差别很小。
- **改用命名管道或共享内存**：不采用。现有 stdin/stdout 管道已可靠承载命令并有测试覆盖，单条管道天然排序；新增 IPC 机制只会增加多平台维护面。
- **子进程读、转发给宿主**：不采用。主窗口可关闭，关闭后浮窗、菜单栏测速与面板仍需要数据，宿主必须自己能读。
- **采用后的后果**：主窗口的统计显示完全依赖宿主与管道；管道写失败时 `send_command` 清空 stdin 由等待线程报告 `Exited`，子进程收到 EOF 退出（现有流程）。管道为同步写，子进程若不读 stdin 可能阻塞宿主 UI 线程，但子进程的 stdin 线程持续读取且流量为每秒至多两行。宿主保留 `stop` 后的旧样本，新子进程不会回放这些样本，从下一拍开始重新累积曲线，与以前新开子进程一致。
- **回退策略**：子进程重新调用 `sync_core_stats` 并恢复 `start` 读取，去掉四个 `HostToChild` 变体与 `watch_events` 注册即可；由于协议变体是新增的且未知类型被忽略，回退不需要协议版本协商。

## 验证

- 单元测试：`window_ipc` 覆盖四个新变体的 JSON 行往返、`stats_command` → `stats_event` 对四种 `StatsEvent` 相等、`stats_status_command` 对默认/已连接/错误与错误优先的断言；`core_stats` 覆盖 `refresh_due` 的首次/间隔内/到 1 秒与 2 秒边界，以及 `accept_relayed` 处理 Connected/Traffic/Memory/Error 与重复 Error 不重复变化；`app::stats_wanted_tests` 覆盖全关、仅浮窗、仅菜单栏测速、仅面板、子进程、子进程退出后浮窗仍在等组合。
- 门禁 `scripts/check.ps1` 的四项退出码与通过数记录在 `CHANGELOG.md` 与交付说明中。
- 真机隔离验证（只宿主连接控制器、状态栏与浮窗同拍、关闭/重开主窗口与浮窗、全关后停止连接、迟到子进程状态）在本轮交付说明中如实标注是否完成。
