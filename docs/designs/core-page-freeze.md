# 设计：内核服务的状态由后台读

## 状态放在哪

`src/pages/settings/state.rs` 的 `CoreServiceState` 多了两个字段：

- `installed: bool`：服务装没装。
- `running: bool`：服务在不在跑。

页面只读这两个字段，**不再问系统**。

## 谁去问系统

- `core_service::status(data_dir) -> (bool, bool)`：成对读取，阻塞（Windows 上启动 `schtasks`），
  只能在后台线程调用。
- `App::refresh_core_service_status`：起一个线程读，再用一个任务把结果写回状态；**值变了才重绘**。
- `App::start_core_service_watch`：每 5 秒调用一次上面那个方法（服务可能在程序之外被装上或卸掉）。
- 装/卸服务的结果回来后，立刻再读一次。

## 页面怎么画

`pages/settings/core.rs`：

- `service_words(installed, running) -> (&'static str, ServiceTone)`：纯函数，说出状态和语气。
- `service_status(installed, running, cx)`：按语气取主题色，显示文字。
- `service_controls(installed, busy, cx)`：按 `installed` 决定显示「安装服务」还是「卸载服务」。

两个 `SettingItem::render` 闭包捕获的是 `Copy` 的布尔值，不再在闭包里做系统调用。

## 诊断工具（保留）

- `src/main.rs` 的 `watch_the_main_thread`：框架的卡死监视器（`profiler` 特性），
  主线程上一段工作超过 200 毫秒就写进日志（`[hang]`）。
- `src/timed.rs`：把界面的一部分包起来，量它的 layout / prepaint / paint，超过 50 毫秒写进日志。
  这次就是它指出慢的是 `core-settings`。

## 测试

- `the_state_of_the_service_is_said_in_words`：三种状态的文字和语气。
- `no_page_asks_the_system_while_it_is_drawn`（`pages/mod.rs`）：扫 `src/pages` 下所有源文件，
  不许出现 `core_service::is_installed`、`core_service::is_running`、`std::process::Command`、
  `std::thread::sleep`。要加新的页面查询时，这条测试会拦住。
