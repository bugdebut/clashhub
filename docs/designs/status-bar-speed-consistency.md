# 设计：状态栏速度与浮窗保持一致

## 变更点

- `src/pages/components/core_charts.rs`
  - 新增 `pub fn speed_text(bytes: u64) -> String`：
    `format!("{}/s", format_bytes(core_stats::shown_rate(bytes) as f64))`，作为速度文字的
    唯一定义。
  - `traffic_parts()` 的两半改用 `speed_text(traffic.up)` / `speed_text(traffic.down)`，前缀仍是
    「上传」「下载」；`traffic_text()` 由它拼出，状态栏、概览页流量卡与面板统一带上门槛。
  - 图表纵轴刻度 `format_rate`、`traffic_points` 与 tooltip 仍用原始字节，画曲线不改。
- `src/floating_window/mod.rs`：`speed_text(bytes)` 改为转调 `core_charts::speed_text(bytes)`，
  macOS 的 `rate_label` 与 gpui 窗口的 `rate_view` 不改，测试继续覆盖门槛。
- `src/app.rs`：`traffic_is_drawn_as_a_curve(cx)` 加上
  `crate::window_process::is_running(cx)`。在宿主进程里主窗口子进程存在即表示主窗口开着，浮窗
  与主窗口状态栏都按 `REPAINT`（1 秒）刷新；主窗口关掉后回到 `REPAINT_SLOW`（2 秒）。子进程里
  `is_running` 恒为 false，不影响主窗口自身节奏。

## 边界

- 不改状态栏布局、颜色、宽度与开关控件；不改浮窗尺寸、字体、箭头；不改菜单栏 `compact()`
  （仍是 `0B`、`1.0K`）。
- 不改各窗口的数据来源，不新增 IPC；每个进程仍读自己的
  `StatsReader.state.traffic.last()`。（后续 ADR 0051 改为宿主单条读取 `/traffic` 与 `/memory`、
  经 `window_ipc` 转发给主窗口，见 `docs/designs/host-single-traffic-stream.md`。）

## 数据流

`core_stats` 的 `/traffic` 样本 → `StatsReader.state.traffic` → `shown_rate()` →
`core_charts::speed_text()` → 状态栏 `traffic_parts()`、概览页 / 面板 `traffic_text()`、
浮窗 `floating_window::speed_text()`。

刷新：样本到达 → `carry` 更新状态 → `cx.refresh_windows()`（各进程按自己的
`repaint_interval`）。

## 错误与空状态

- 未连上内核或没有样本：状态栏仍是「还没有连上内核。」/「已断开：…」，浮窗仍显示 `0 B/s`。
- `shown_rate` 只影响显示，不写回样本。

## 测试策略

- `core_charts`：`speed_text(0/340/1023) == "0 B/s"`、`speed_text(1024) == "1.0 KB/s"`、
  `speed_text(1024 * 1024) == "1.0 MB/s"`；`traffic_text` / `traffic_parts` 对 340 / 1023 输出
  「上传 0 B/s」「下载 0 B/s」，对 1024 / 2048 仍为「上传 1.0 KB/s」「下载 2.0 KB/s」。
- `floating_window`：既有 `a_rate_below_a_kilobyte_is_written_as_zero` 继续通过（现在验证委托后的
  同一口径）。
- `features/core_stats`：既有 `shown_rate` 边界测试继续通过。
- 门禁 `pwsh -NoProfile -File scripts/check.ps1`，四项退出码如实报告。
