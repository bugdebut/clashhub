# 把 /traffic 统一为宿主单条读取并转发给主窗口

## 规划

**目标**

全程序只有宿主进程与 mihomo 建立 `/traffic` 连接（以及同一个 `StatsReader` 管的
`/memory` 连接）；主窗口子进程不再自己连内核，只通过 stdin/stdout 的逐行 JSON 管道接收
宿主转发的样本与连接状态。主窗口状态栏、概览页流量 / 内存卡片与曲线、浮窗、菜单栏测速和
面板读到的是同一串样本、同一时间戳、同一刷新节奏。

**事实**

- 现在宿主与主窗口子进程各有一个 `StatsReader`：宿主在浮窗、菜单栏测速或面板需要时
  `core_stats::sync` 启动（`app::stats_are_wanted`）；主窗口子进程在窗口打开时调用
  `sync_core_stats`，`main_window::is_open` 为 true，于是它自己打开 `/traffic` 与
  `/memory` 两条 WebSocket（`src/main_window.rs:218`）。两边订阅同一个 `/traffic`，数值
  原则上来自同一份统计，但建连时刻、读取线程以及 `>= 1000ms` 的刷新判定互相独立；上一轮
  状态栏与浮窗不一致已定位到门槛与刷新节奏两处，即使门槛一致，两条连接仍可能出现相位或一拍
  的差异（`docs/plans/status-bar-speed-consistency.md`）。
- IPC 在 `src/window_ipc.rs`：匿名管道的换行 JSON。宿主 → 子进程现有 `Focus`、`ShowReport`、
  `IpReportChanged`、`IpReportFailed`、`FloatingMoved`、`CoreStarted`、`Quit`；子进程 →
  宿主现有 `Log`、`SettingsChanged`、`RefreshIpReport`、`QuitApp`、`StartCore`、
  `CoreRunning`、`QuitForUpdate`；没有样本通道。
- `StatsEvent` 只有 `Connected` / `Traffic(Traffic)` / `Memory(Memory)` / `Error(String)`；
  `StatsState::apply` 统一更新状态；`carry` 任务负责 apply → 画原生浮窗与菜单栏图标 →
  按 `repaint_interval(traffic_is_drawn_as_a_curve)` 节流 `cx.refresh_windows()`。
  `Traffic` / `Memory` 的 `time` 是读取方记下的秒级时间戳。
- 子进程关窗即退出、宿主常驻；如果由子进程持有连接，主窗口关掉后浮窗和菜单栏测速会停更，
  所以唯一的读取方只能是宿主。

**范围决定**

- 必做：`/traffic` 只由宿主读取；宿主把每个 `StatsEvent` 转发给主窗口子进程；子进程不再
  启动 `core_stats::start`。
- 同一通道也转发 `/memory`：主窗口的 `StatsReader` 同时承载 traffic 与 memory（内存卡片、
  状态栏内存、内存曲线）。如果只迁 `/traffic`，子进程还得保留自己的 `/memory` 连接，并把
  「管道来的 traffic」与「自读的 memory」合进同一个 `StatsState`，状态机反而更复杂。因此
  宿主同时成为 `/memory` 的唯一读取方，把 memory 样本一并转发；全程序 `/traffic` 与
  `/memory` 都从「最多每个进程各一条」变为各一条。
- 备选（如果只希望迁 `/traffic`）：保留子进程自读 `/memory`，只把 traffic 经管道注入。因为
  `StatsState` 现在用同一个 `running` / `error` 字段表示两条流的状态，拆开需要给 traffic 与 memory
  分别建状态和错误源，改动面反而比一起迁更大；所以推荐 `/memory` 同走宿主转发，若你希望严格
  只动 `/traffic`，实施前可以改成该备选。
- 不做：连接列表 `/connections` 与日志流 `/logs` 仍归主窗口（关窗即不需要，也不在浮窗里
  显示）；不改 mihomo 接口；不改 IPC 传输方式（仍是匿名管道逐行 JSON）；不合并其它后台任务。

**验收标准**

1. 全程序任一时刻只有宿主进程与内核建立 1 条 `/traffic` 连接（以及 1 条 `/memory`）；
   主窗口进程不再连接 `/traffic` 或 `/memory`（用内核连接数或按 PID 的网络连接核对）。
2. 主窗口打开时，状态栏速度、浮窗速度、菜单栏测速、面板和概览页卡片使用同一个
   `StatsEvent::Traffic` 样本（同一个 `time`、`up` / `down`）；空闲时 1 KB/s 以下都写 0，
   活跃流量下数值同拍。
3. 主窗口关闭、子进程退出后：浮窗 / 菜单栏测速 / 面板还在时宿主继续读取并照常显示；
   宿主不再向已退出的子进程写样本；重新开窗时新子进程从下一拍开始累积历史并正常刷新。
4. 所有消费者都关掉（无主窗口子进程、浮窗关、菜单栏测速关、面板关）时，宿主停止读取
   `/traffic` 与 `/memory`，保持现有「没人看就不连」的节能行为。
5. 内核断开与恢复：宿主转发 `StatsEvent::Error`，主窗口状态栏、卡片与曲线的断开 / 恢复
   状态与宿主浮窗、面板一致（文案相同，重连后恢复 `running`）；重复的同一错误不重复触发重绘。
   新打开的主窗口即使宿主已经在读取或已经处于错误状态，也会立即拿到当前状态（已连接或错误
   原因），不会停在未连接；宿主从错误恢复后子进程同步恢复。
6. 不新增 crate 或依赖；`scripts/check.ps1` 四道退出码如实报告；新增单测覆盖协议往返、
   事件转换、wanted 组合与刷新节流；隔离数据目录真机验证，不碰用户的内核进程。

**影响的页面 / 区域 ID**

- `shell.status_bar`：数据来源改为宿主转发，文字、宽度与布局不变。
- `page.dashboard`：流量卡与内存卡的曲线和文字吃转发样本，布局与行为不变。
- 非页面窗口：浮窗（Windows `floating_window`、macOS `mac.rs`）、菜单栏面板 `panel`、菜单栏
  测速图标；它们本来就读宿主自己的 `StatsReader`，数据来源不变。

**影响模块**

- `src/window_ipc.rs`：`HostToChild` 新增 `StatsConnected` / `StatsTraffic` / `StatsMemory` /
  `StatsError` 变体，以及 `StatsEvent` ↔ 协议消息的转换函数、由当前 `StatsState` 生成状态快照
  （已连接 / 错误）的函数；`handle_command` 分发。
- `src/features/core_stats/mod.rs`：宿主 `carry` 在每个状态有变化的事件处理后通知转发；
  新增 `accept_relayed(cx, event)` 给子进程应用转发事件并共用节流刷新；读写线程只在宿主启动。
- `src/app.rs`：`stats_are_wanted` 纳入 `window_process::is_running(cx)`（主窗口子进程存在即
  主窗口需要）；拆出纯函数便于测试；`sync_core_stats` 在 `MainWindow` 角色下为空操作。
- `src/window_process.rs`：`spawn_child` 后调用 `sync_core_stats` 让宿主开始读，并立即把当前
  连接状态快照发给新子进程；`Event::Exited` 清掉子进程后调用 `sync_core_stats` 让宿主在无人需要
  时停下；新增转发函数把转换后的消息经 `send_command` 发给当前子进程；`window_process::init`
  给 `core_stats` 注册事件观察者（`main.rs` 调整顺序，先 `window_process::init` 再
  `sync_core_stats`，保证第一次读取前观察者已存在）。
- `src/main_window.rs`：窗口打开时不再调用 `sync_core_stats`，主窗口子进程不启动读取。
- 测试：`window_ipc`、`core_stats`、`app`（纯函数）、`window_process`（能单测的部分）。

**风险与权衡**

- 管道同步写：现有 `send_command` 在宿主 UI 线程同步写 stdin。正常时每秒只有 traffic 与 memory
  各一行短 JSON（tests 不依赖精确长度），子进程的 stdin 线程会立刻读走；只有子进程挂起读不动时
  管道缓冲才可能被填满并阻塞宿主 UI，这是已知风险。缓解：只给当前子进程写，写失败即关闭 stdin
  交给退出事件；若后续发现风险再改为独立写线程与有界队列（本轮先用同步写，并在 ADR 记录）。
- 子进程样本队列：stdin 读取线程 → futures 无界通道 → UI 循环。UI 长时间阻塞时会积压，恢复后
  连续 apply（历史最多留 120 条，旧样本被丢弃），不会卡住宿主。
- 启动时序：宿主在 `spawn_child` 立即开始读；第一拍样本可能早于子进程窗口创建，但
  `window_ipc::init_child` 在开窗之前就注册了命令处理，子进程的 `StatsReader.state` 会先累积
  样本，开窗后直接显示。
- 迟到加入的子进程：宿主只转发「状态有变化」的事件，因此新子进程如果恰好在宿主已经连上或已经
  处于错误状态时启动，单靠后续样本不会知道当前的 `running` / `error`。所以 `spawn_child` 在
  `sync_core_stats` 之后立即把当前状态快照（`StatsConnected` 或 `StatsError`，两者都没有时
  不发）发给新子进程；之后的变化照常由事件转发。
- 读取观察者注册顺序：`main.rs` 当前在 `window_process::init` 之前就调用 `sync_core_stats`；
  调整为先 `window_process::init`（注册观察者）再 `sync_core_stats`，否则第一拍事件可能早于
  观察者存在而漏转发。
- 依赖方向：`StatsEvent` 与协议消息的转换放在顶层 `window_ipc.rs`（顶层依赖 features），
  `features/core_stats` 不反向依赖 `window_process`；转发通过注册的观察者完成（与
  `ipok::watch_report`、`config_change::watch` 同一种模式）。
- 行为变化：`/memory` 也由宿主转发；宿主读取 memory 的条件从「面板需要」扩为「面板或主窗口
  子进程存在」。主窗口打开时原来也是子进程每两秒抓一次 memory，总读取量不增加，只是换了进程。
- 找不到内核运行配置时：宿主 `core_stats::start` 原来直接改宿主自己的状态，现在必须把这个
  失败作为 `StatsEvent::Error` 转发给子进程，否则主窗口会停在「还没有连上内核」而不是显示
  原因。
- 版本兼容：宿主与子进程由同一个可执行文件启动，升级时自更新会先换掉宿主与子进程；不需要
  跨版本的协议兼容。
- 难以自动测试的部分：管道阻塞与跨进程时序只能靠集成 / 手动验证；单测覆盖转换、状态机、
  wanted 组合与节流判定。

**步骤**

1. `window_ipc` 增加四个 `HostToChild` 变体、`stats_command` / `stats_event` / 状态快照转换、
   `handle_command` 分发与往返测试。
2. `core_stats`：宿主 `carry` 在状态变化的事件上通知观察者；新增 `accept_relayed` 复用
   `StatsState::apply` 与节流刷新；抽公共刷新判定并补单测；启动时找不到运行配置也走同一
   `Error` 事件。
3. `app` / `window_process` / `main_window` / `main.rs`：wanted 纳入主窗口子进程、宿主在
   `spawn_child`（同步读取并发送状态快照）与 `Exited` 同步读取、`sync_core_stats` 在子进程为空
   操作、移除 `main_window::open` 的 `sync_core_stats` 调用、注册转发观察者并调整 `main.rs` 的
   初始化顺序。
4. 跑 `scripts/check.ps1`；隔离数据目录真机核对：只有宿主 PID 连接控制器的
   `/traffic` / `/memory`，开关主窗口与浮窗时速度持续、状态栏与浮窗同拍、全部关掉后连接
   消失（Windows 不碰用户 mihomo PID 6592）。
5. 更新 ADR 0051、`docs/architecture.md`、`docs/designs/main-window-child-process.md`、
   `docs/designs/floating-window-speed-floor.md`、`docs/designs/status-bar-speed-consistency.md`、
   CHANGELOG；重建 release。
