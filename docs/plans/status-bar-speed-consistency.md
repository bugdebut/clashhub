# 状态栏速度与浮窗保持一致

## 规划

**目标**

主窗口状态栏的上下行速度与状态浮窗显示同一口径、同一刷新节奏：低于 1 KB/s 都写
`0 B/s`，有流量时每秒给出同一个样本的数值；写法保持各自原样（状态栏带「上传 / 下载」，
浮窗带箭头）。

**事实**

- 浮窗 `floating_window::speed_text` 先过 `core_stats::shown_rate`（门槛 1024 B/s，与菜单栏
  `0B` 共用），状态栏走 `core_charts::traffic_parts`，直接 `format_bytes(traffic.up)`，空闲时
  显示几百 B/s，与浮窗的 `0 B/s` 不一致（`docs/designs/floating-window-speed-floor.md` 当时
  有意保留精确值）。
- `traffic_parts` 也拼出 `traffic_text`，概览页流量卡（`pages/dashboard.rs`）与菜单栏面板
  （`panel.rs`）的文字同样不走门槛；曲线本身仍用原始样本。
- Windows 上主窗口在子进程、浮窗在宿主进程：宿主判断「是否在画曲线」只认本进程的
  `main_window::is_open`（宿主恒为 false）与面板，于是主窗口开着时浮窗按 2 秒节流，而主窗口
  状态栏按 1 秒刷新，有流量时两边会差一拍。

**验收标准**

1. 低于 1024 B/s（0、340、1023）：状态栏上传、下行都显示 `0 B/s`；1024 B/s 起与浮窗同一写法
   （`1.0 KB/s`、`2.0 MB/s`…）。
2. 速度文字只有一处口径：`core_charts::speed_text` 过 `shown_rate` + `format_bytes`；浮窗
   `speed_text` 委托给它，状态栏 / 概览页 / 面板由 `traffic_parts` / `traffic_text` 使用。
3. 主窗口进程存在（主窗口打开）时宿主也按 1 秒刷新浮窗，与状态栏同节奏；主窗口关闭后浮窗仍按
   2 秒节流。
4. 曲线坐标、数据点与图表刻度仍是原始样本；不新增依赖、不改布局。
5. 单测钉住门槛边界；`scripts/check.ps1` 四道退出码如实报告。

**影响区域与模块**

- 页面/区域 ID：`shell.status_bar`（仅文字口径与刷新节奏，布局不变）。
- 模块：`src/pages/components/core_charts.rs`、`src/floating_window/mod.rs`、`src/app.rs`；
  测试在 `core_charts` 与 `floating_window`。
- 设计：`docs/designs/status-bar-speed-consistency.md`。

**风险**

- 概览页流量卡与面板文字也随 `traffic_text` 统一门槛；如果希望它们保持精确字节，可让状态栏
  单独走新函数（当前按全局一致处理）。
- 跨进程两个 `/traffic` 连接各自接收同一内核广播；同一秒的数值一致，但两个进程各自的刷新
  时刻与 `>= 1000ms` 判定可能有毫秒到一拍的抖动，不保证逐帧完全同时。本轮对齐节奏与口径，
  不合并读取进程。
- 未真机观察新口径（需要运行实例与可见桌面）；由单元测试钉住格式，宿主节奏改动为一行条件。

**步骤**

1. `core_charts` 增加 `speed_text(bytes)`（`shown_rate` + `format_bytes`），`traffic_parts`
   改用它；`floating_window::speed_text` 改为委托。
2. `traffic_is_drawn_as_a_curve` 把宿主进程的 `window_process::is_running(cx)` 也算作曲线。
3. 补单测；跑 `scripts/check.ps1`；更新文档与 CHANGELOG。
