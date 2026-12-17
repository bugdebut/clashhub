# 设计：宿主单条读取 /traffic、/memory 转发给主窗口

范围：`/traffic` 与 `/memory` 都由宿主读取并转发（只迁 `/traffic`、memory 留给子进程自读的
备选与代价见 `docs/plans/host-single-traffic-stream.md`）。

## 变更点

### 协议（`src/window_ipc.rs`）

`HostToChild`（`#[serde(tag = "type", rename_all = "kebab-case")]`）新增四个变体：

```rust
/// 宿主的内核统计流已连上。
StatsConnected,
/// 新的流量样本：宿主读取并带上读到它的秒级时间。
StatsTraffic {
    up: u64,
    down: u64,
    up_total: u64,
    down_total: u64,
    time: u64,
},
/// 新的内存样本。
StatsMemory {
    inuse: u64,
    oslimit: u64,
    time: u64,
},
/// 宿主的内核统计流断了，窗口据此显示断开原因。
StatsError { reason: String },
```

- JSON 的 `type` 分别是 `stats-connected`、`stats-traffic`、`stats-memory`、`stats-error`。
- 新增三个转换 / 快照函数（顶层模块依赖 features，方向正确）：
  - `pub(crate) fn stats_command(event: &StatsEvent) -> HostToChild`：四种事件一一对应。
  - `pub(crate) fn stats_event(command: &HostToChild) -> Option<StatsEvent>`：只认这四个变体。
  - `pub(crate) fn stats_status_command(state: &StatsState) -> Option<HostToChild>`：由宿主当前
    状态生成给新子进程的状态快照 —— `error` 有值时为 `StatsError { reason }`；否则 `running`
    为 true 时为 `StatsConnected`；两者都没有（还没连上、也没报错）返回 `None`。
- `handle_command` 开头先尝试 `stats_event(&command)`：命中就调用
  `core_stats::accept_relayed(cx, event)` 并返回；其余命令保持原样。
- 这四种消息与现有命令共用同一条管道，顺序由管道保证；每个流每秒推送一条，正常时子进程的
  stdin 线程会立刻读走。

### `core_stats`（`src/features/core_stats/mod.rs`）

- 读取线程、`start` / `stop` / `sync` / `start_memory` / `stop_memory`、`read_stream`
  全部保留，只在宿主调用（`sync_core_stats` 在 `MainWindow` 角色直接返回）。
- `StatsEvent` 增加 `Clone, Debug, PartialEq, Eq`（需要被观察者与转发使用）。
- **转发观察者**：新增 `pub fn watch_events(callback)`，把
  `Box<dyn Fn(&mut gpui_kit::App, &StatsEvent) + Send + Sync>` 存进全局 `OnceLock`
  （同类模式见 `ipok::watch_report`、`config_change::watch`），`features/core_stats` 不依赖
  `window_process` 或 `window_ipc`。`window_process::init` 在宿主注册观察者：
  `is_running(cx)` 时把事件用 `stats_command` 转成消息并 `send_command`。
- **宿主 `carry`**：现有循环保持，处理一个事件时：
  1. `reader.state.apply(event)`，得到 `changed`；
  2. `changed` 为 false（重复的同一错误、已经连上时的重复 Connected）直接跳过，不转发也不重绘，
     宿主与子进程两边对「重复事件不算变化」的判断因此一致；新子进程启动时的初始状态由
     `spawn_child` 的快照补上（见 `window_process`），不依赖后续事件重复；
  3. `changed` 为 true：照旧画原生浮窗与菜单栏图标（`paint_the_numbers` /
     `tray::paint_the_speed`），调用已注册的观察者（宿主里就是向子进程转发），再按下面的节流
     判定决定是否 `cx.refresh_windows()`；
  4. 找不到内核运行配置的分支（`start` 里目前直接改 `reader.state`）改为把
     `StatsEvent::Error("找不到内核的运行配置")` 先 `apply` 到宿主状态、再通知同一观察者，
     宿主与随后 `spawn_child` 的状态快照、转发的子进程都会显示同样的原因。
- **节流**：把 `carry` 里局部的 `last_paint` 移进 `StatsReader`（或同模块的全局），抽出一个
  纯函数判定：
  ```rust
  fn refresh_due(last: Option<Instant>, now: Instant, interval: Duration) -> bool
  ```
  `due` 时更新记录并 `cx.refresh_windows()`；间隔仍由现有 `repaint_interval(drawn_as_a_curve)`
  给出（画曲线时 1 秒，否则 2 秒）。宿主与子进程各有一份自己的记录，互不影响。
- **子进程入口**：新增 `pub fn accept_relayed(cx: &mut App, event: StatsEvent)`：
  1. `reader.state.apply(event)`，得到 `changed`；为 false 直接返回；
  2. 不画原生浮窗与菜单栏图标（它们只属于宿主，子进程里本来也是空实现）；
  3. 用同一 `refresh_due` 与 `repaint_interval` 判定，更新子进程自己的记录并
     `cx.refresh_windows()`。
- 子进程不调用 `start`，因此不会创建读取线程，也不会打开任何内核 WebSocket；`StatsReader.state`
  里的历史仍由 `push_traffic` / `push_memory` 限制在 `MAX_SAMPLES`（120）内。

### `app`（`src/app.rs`）

- 抽出纯函数便于单测：

```rust
fn stats_wanted(
    main_window: bool,      // 本进程就是主窗口进程且窗口打开
    window_child: bool,     // 本进程是宿主且主窗口子进程在跑
    panel: bool,            // 面板打开
    floating: bool,         // 浮窗打开
    menu_bar_speed: bool,   // 菜单栏测速打开
) -> (bool, bool) {         // (要读流, 要读 memory)
    let main = main_window || window_child;
    (main || panel || floating || menu_bar_speed, main || panel)
}
```

- `stats_are_wanted(cx)` 依次取 `main_window::is_open(cx)`、`window_process::is_running(cx)`、
  `panel::is_open(cx)`、`floating_window::is_open(cx)`、`ApplicationSettings::menu_bar_speed(cx)`
  传给上面的纯函数。
- `sync_core_stats(cx)`：`if crate::role::is_window_process() { return; }`，其余保持
  `stats_are_wanted` → `core_stats::sync`。这样主窗口进程里散落的设置页、托盘等回调即使
  调用 `sync_core_stats` 也不会启动读取。
- `traffic_is_drawn_as_a_curve(cx)` 不改（已有 `main_window::is_open || window_process::is_running
  || panel::is_open`）：主窗口开着时宿主按 1 秒刷新，关掉且无面板时回到 2 秒。

### `window_process`（`src/window_process.rs`）

- `init(cx)`：在现有 `ipok::watch_report` 注册旁边给 `core_stats::watch_events` 注册观察者：
  `if is_running(cx)` → `let message = window_ipc::stats_command(event); send_command(cx, &message);`。
  不检查角色，因为 `window_process::init` 只在宿主运行。
- `spawn_child(cx, show_report)`：在记录 `child = Some(...)` 之后依次：
  1. 调用 `crate::app::sync_core_stats(cx)`，保证即使浮窗、菜单栏测速和面板都没开，宿主也从
     子进程存在起开始读流；
  2. 读取宿主 `StatsReader.state`，用 `window_ipc::stats_status_command` 生成当前状态快照，
     有则 `send_command` 发给新子进程 —— 这样宿主已经在读取（`StatsConnected`）或已经处于
     错误状态（`StatsError`）时，迟到的子进程立刻拿到当前状态，不会停在未连接；
  3. 第一拍样本在子进程开窗后一秒钟内到达。
- `Event::Exited`：在 `child.take()` 与退出日志之后、`schedule_reload(cx)` 之前调用
  `crate::app::sync_core_stats(cx)`，让宿主在没有任何消费者时立即停掉读取（不依赖 150ms
  防抖）；`quit_when_closed` 为 true 时仍然直接退出程序。
- `send_command` 保持不变（写失败清空 stdin，由等待线程报告退出）；转发失败不重试，下一个
  样本若子进程还在才再试。
- `request_quit` 等路径不需要额外处理：宿主随后退出。
- 初始化顺序：`src/main.rs` 现在先调用 `app::sync_core_stats(cx)`（第 119 行）再调用
  `window_process::init(cx)`（第 124 行）；改为先 `window_process::init`（注册 `watch_events`
  观察者）再 `sync_core_stats`，保证第一次读取前观察者已经在，第一拍事件不会漏转发。

### `main_window`（`src/main_window.rs`）

- 开窗完成回调里删除 `crate::app::sync_core_stats(cx)`（主窗口子进程不再读流）；
  `window_ipc::init_child(cx)` 已在程序启动时注册好 stdin 命令循环，转发的统计消息会经
  `handle_command` 进入 `core_stats::accept_relayed`。

## 数据流

```
宿主进程
  mihomo /traffic、/memory (WebSocket，只有宿主连)
    → core_stats::read_stream 线程 → StatsEvent
    → carry：StatsState::apply
        ├─ changed? 否则跳过
        ├─ paint_the_numbers / tray::paint_the_speed（原生浮窗、菜单栏图标）
        ├─ watch_events 观察者 → window_ipc::stats_command
        │     → window_process::send_command → 子进程 stdin（JSON 行）
        └─ refresh_due → cx.refresh_windows()（1s 或 2s）
主窗口进程
  stdin 读取线程 → HostToChild::Stats*
    → UI 循环 handle_command → core_stats::accept_relayed
        → StatsState::apply（与宿主同一条样本、同一 time）
        → refresh_due → cx.refresh_windows()（1s）
        → 状态栏、概览页流量/内存卡片与曲线
```

生命周期：

- 宿主启动：`main.rs` 在 `window_process::init` 注册观察者之后调用 `sync_core_stats`，在浮窗 /
  菜单栏测速开着时开始读。
- 打开主窗口：`spawn_child` → `sync_core_stats` 开始（或复用已有的）读取 → 发送当前状态
  快照（已连接 / 错误原因）；子进程开窗后接收后续转发。
- 关闭主窗口：子进程退出 → `Event::Exited` → `sync_core_stats`；浮窗 / 菜单栏测速 / 面板
  还在则继续读，全部没有则停止。
- 面板或浮窗设置变化：既有 `sync_core_stats` 调用照常，`window_process::is_running` 让宿主在
  主窗口开着时不会误停 `/traffic` 与 `/memory`。
- 内核重启：`read_stream` 现有的重连循环产生 `Error` 后 `Connected`，两者都经转发到达子进程。

## 错误与空状态

- 宿主读流失败（连不上、握手失败、连接关闭）：产生 `StatsEvent::Error(reason)` 并经转发到达
  子进程，主窗口的断开文案与宿主浮窗 / 面板一致；重复的同一错误 `apply` 返回 false，不重复
  转发与重绘；重连成功后发 `Connected`，两边同时清除错误。
- 找不到内核运行配置：宿主 `start` 发出 `StatsEvent::Error("找不到内核的运行配置")`，子进程
  与宿主显示同一条原因。
- 尚未收到任何样本：子进程 `StatsReader.state` 保持默认（`running = false`、`error = None`），
  状态栏与卡片显示「还没有连上内核。」，浮窗显示 `0 B/s`，与现在一致。
- 迟到加入的子进程：宿主只转发状态有变化的事件，所以 `spawn_child` 的状态快照负责让新子进程
  立即知道宿主已在运行（`StatsConnected`）还是已处于错误（`StatsError`）；只发状态，不重放
  宿主保留的旧样本（`stop` 后宿主仍留着上一次的曲线），新子进程从下一拍开始重新累积历史，
  与以前新开子进程的行为一致。
- 管道断开：宿主 `send_command` 返回 false 并清空 stdin，等待线程随后产生 `Event::Exited`，
  宿主按「无主窗口」重新计算是否继续读。
- 宿主退出：子进程 stdin 读到 EOF，按现有协议收到 `Quit` 退出（自更新流程不变）。

## 测试策略

- `window_ipc`：四个新变体的 JSON 行往返（现有 `the_commands_travel_as_lines_the_other_side_reads`
  增加用例），未知 `type` 仍被忽略；`stats_command` → `stats_event` 对四种 `StatsEvent` 往返
  相等（含 `up` / `down` / `up_total` / `down_total` / `time` 与错误文案）；`stats_status_command`
  覆盖默认状态 `None`、已连接 `Some(StatsConnected)`、已报错 `Some(StatsError { reason })`，以及
  「错误优先于 running」与「子进程加入正在运行 / 出错的宿主」两种场景。
- `core_stats`：
  - `StatsState::apply` 对 `Connected` / `Traffic` / `Memory` / `Error` 的现有语义与「重复同一
    错误不算变化」继续由测试钉住；补一条转发事件同样走这套状态的用例。
  - 抽出 `refresh_due` 后单测：首次为 true；间隔内为 false；到 1 秒 / 2 秒为 true；
    `repaint_interval` 的曲线 / 非曲线切换仍正确。
- `app`：`stats_wanted` 的组合表 —— 全关 `(false, false)`；只有浮窗或只有菜单栏测速
  `(true, false)`；只有面板 `(true, true)`；只有主窗口子进程 `(true, true)`；子进程 + 浮窗
  `(true, true)`；子进程退出后浮窗还在 `(true, false)`。
- 宿主生命周期与管道转发没有现成的无头测试宿主；以代码审阅 + 隔离真机验证覆盖：
  Windows 隔离数据目录启动副本（`auto-launch: false`、`core-auto-start: false`，不碰用户
  mihomo PID 6592），按 PID 查网络连接确认只有宿主进程连着控制器端口的 WebSocket；
  打开主窗口后状态栏与浮窗数值逐拍比对；关主窗口且浮窗开着时浮窗继续变化；关浮窗后再关
  主窗口，确认宿主不再保留到控制器的连接；再开主窗口连接恢复。macOS 侧按同样场景核对
  菜单栏测速与菜单栏面板。
- 门禁 `pwsh -NoProfile -File scripts/check.ps1`（Windows）/ `scripts/check.sh`（macOS、Linux），
  四项退出码如实报告。

## 实施时同步的文档

- 新增 ADR `docs/decisions/0051-host-single-core-stats-stream.md`：背景（双读取导致口径之外的相位
  与刷新差）、决定（宿主为 `/traffic` 与 `/memory` 的唯一读取方并通过既有管道转发）、备选
  （保持双读取；子进程读并转发给宿主；命名管道 / 共享内存；只调刷新节流）、后果（同一样本、
  管道同步写的约束、子进程依赖宿主提供统计、`/memory` 一并迁移）。
- 更新 `docs/architecture.md`（`features/core_stats` 与 `window_ipc` 的职责）、
  `docs/designs/main-window-child-process.md`（子进程不再读统计流，宿主读完转发）、
  `docs/designs/floating-window-speed-floor.md`、`docs/designs/status-bar-speed-consistency.md`
  （指向单条流）、`CHANGELOG.md` Unreleased。
