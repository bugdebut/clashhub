# 设计：浮窗的速度与菜单栏用同一个门槛

## 变更点

- `src/features/core_stats/mod.rs`：新增
  `pub const SHOWN_RATE_FLOOR: u64 = 1024` 与 `pub fn shown_rate(bytes: u64) -> u64`
  （小于门槛返回 0，否则原值）。为什么放在 `core_stats`：流量样本由这个模块拥有，
  菜单栏与浮窗都是它的展示方，门槛是两边共享的口径。
- `src/menu_bar_speed.rs`：`compact()` 开头先过 `shown_rate()`，为 0 直接写 `"0B"`。
- `src/floating_window/mod.rs`：
  - `pub fn speed_text(bytes: u64) -> String`：`"{format_bytes(shown_rate(bytes))}/s"`。
  - macOS 的 `rate_label(arrow, bytes)`：`"{arrow} {speed_text(bytes)}"`，`labels()` 的
    `up` / `down` 用它。
- `src/floating_window/gpui_window.rs`：`rate_view()` 的速率文字改用 `super::speed_text()`。

## 边界

- 菜单栏 `render()` / 字形绘制 / 亮灭屏与每秒刷新不变；浮窗布局、颜色、拖动不变。
- 面板（`core_charts::traffic_text`）、主窗口仪表盘与状态栏仍显示精确字节 —— 它们有曲线，
  不是菜单栏旁边那个只看量级的读数；本轮只统一浮窗与菜单栏。（后续：状态栏的速度文字改为与浮窗
  同一门槛，`core_charts::traffic_parts` / `traffic_text` 一并走 `shown_rate()`，概览页流量卡
  与面板文字随之统一，图表仍用原始样本，见 `docs/designs/status-bar-speed-consistency.md`。）之后
  宿主成为 `/traffic` 与 `/memory` 的唯一读取方（ADR 0051，`docs/designs/host-single-traffic-stream.md`），
  菜单栏、浮窗、状态栏与面板拿的是同一条样本，不再有两条连接各自计时的差别。

## 数据流

不变：两边都读 `StatsReader.state.traffic.last()`，只是显示前都过 `shown_rate()`。
浮窗的 `mac::paint` 本来就比较两次 `Labels`，低于门槛时标签恒定，空闲不再重写图层。

## 错误与空状态

不变：没有样本时两边都是 0（`0B` / `0 B/s`）。

## 测试策略

- `features/core_stats`：`shown_rate(0/1023) == 0`、`shown_rate(1024) == 1024`。
- `floating_window`：`speed_text(0/340/1023) == "0 B/s"`、`speed_text(1024) == "1.0 KB/s"`；
  macOS 下 `rate_label('↑', 340) == "↑ 0 B/s"`、`rate_label('↓', 2048) == "↓ 2.0 KB/s"`。
- `menu_bar_speed`：既有的 `compact()` 边界测试（1023 → `0B`、1024 → `1.0K`）继续通过。
- 门禁 `scripts/check.sh`；release 构建与原子安装。
