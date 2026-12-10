# 网速与内存的读取属于程序，不属于窗口

## 目标

关掉主窗口后，菜单栏图标、状态浮窗和面板上的网速要继续更新。

## 现象与根因

用户报告：关掉主窗口，菜单栏和浮窗的网速显示就停止更新了。

根因（读代码定位）：

1. `App::start_core_stats` 在 `app::build` 里被调用，也就是主窗口打开时才启动；它用 `cx.spawn` 挂在主窗口的 `App` 实体上（`WeakEntity<App>`）。
2. 任务循环里 `this.update(...)` 一失败就 `break`：主窗口关闭后实体被丢掉，任务随之结束。
3. 任务结束 → `receiver` 被丢掉 → 读取线程 `sender.send` 失败后 `return`，两条流（`/traffic`、`/memory`）都停了。
4. 菜单栏（`tray::traffic`）、浮窗与面板读的都是全局 `StatsReader.state`，不再有人往里写，于是数字冻住。

`stop_window_readers` 的注释本来就写着「流量与内存留着，因为托盘图标的面板要显示」——意图是对的，实现却把它绑在了窗口上。

## 验收标准

1. 主窗口关闭后，菜单栏、浮窗、面板的网速继续更新。
2. 不再因为打开/关闭主窗口而重连内核。
3. 程序以「静默启动」打开（没有主窗口）时，网速也在更新。
4. 门禁：fmt、check、test 通过；clippy 只剩 `dev` 上原有的两处。

## 改动

- `src/features/core_stats/mod.rs`：`StatsState::apply`（把读到的事件放进状态）、`carry`（属于程序的搬运任务）、`start`（启动读取器并把任务存进全局）。
- `src/app.rs`：删掉 `start_core_stats` 与 `build` 里的调用。
- `src/main.rs`：程序启动时 `features::core_stats::start(cx)`。
- 测试：`what_the_reader_sends_goes_into_the_state`、`the_samples_are_carried_without_a_window`（没有任何窗口实体时样本照样进状态）。

## 风险

- 任务不再随窗口结束，只在程序退出时结束（任务存在全局里，不会被丢掉）。
- `AsyncApp::update` 在程序退出后不会失败，循环靠任务被取消而结束。
