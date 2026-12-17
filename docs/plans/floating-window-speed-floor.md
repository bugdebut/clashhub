# 浮窗的速度与菜单栏用同一个门槛

## 规划

**目标**

状态浮窗与菜单栏测速显示的数一致：低于 1 KB/s 时，菜单栏写 `0B`，浮窗写 `0 B/s`，
不再一个显示 `0B`、另一个显示 `340 B/s`。写法（`1.2K` 与 `1.2 KB/s`）保持各自原样，
只统一门槛。

**事实**

- 菜单栏：`src/menu_bar_speed.rs` 的 `compact()` 把 `bytes < 1024` 一律写成 `"0B"`（用户
  2026-12-13 拍板：空闲时那几百字节是心跳，不读它，也免得每秒重画图标，见
  `docs/plans/menu-bar-speed-energy.md`）。
- 浮窗：`src/floating_window/mod.rs` 的 `labels()`（macOS）与
  `src/floating_window/gpui_window.rs` 的 `rate_view()`（其他系统）直接用
  `core_charts::format_bytes()`，`340` 会写成 `340 B/s`。
- 两边读的是同一份样本（`reader.state.traffic.last()`）；`menu-bar-speed-every-second.md`
  的风险里已经记过这个差别：「要连这个也一致，得再改一次显示口径」。
- 浮窗的 `mac::paint` 在标签不变时早退：门槛统一后空闲时浮窗也少重写图层。

**验收标准**

1. 低于 1024 B/s（0、1、340、1023）：浮窗上行、下行都显示 `0 B/s`（带箭头）；菜单栏仍是 `0B`。
2. 1024 B/s 及以上：浮窗照旧（`1.0 KB/s`、`2.0 KB/s`…），菜单栏照旧（`1.0K`…）。
3. 门槛只有一处定义，两边共用；有测试钉住边界（1023 与 1024）。
4. 菜单栏每秒刷新、浮窗的样式与布局、面板与主窗口里的精确数字都不动。
5. `scripts/check.sh` 四道退出码如实报告。

**关于「菜单栏改用修改 SVG 生成图片」的效率评估（用户提问）**

不在本轮改，结论如下：

- 当前 `menu_bar_speed::render()` 用 `ttf-parser` 取字形轮廓 + `tiny-skia` 直接栅格化到
  RGBA，**实测一次 0.096 ms**（dev 优化构建，300 次平均，临时计时测试已删）。
- 之前量过换一次菜单栏状态栏图片本身约 **8.3 ms**（空缓冲也算，`menu-bar-speed-energy.md`），
  大头在 AppKit 重解 Auto Layout、重绘状态栏、同步快照，以及 `tray-icon` 把 RGBA 编码成
  PNG 再 `NSImage::initWithData` 解回来；绘制只占约 1%。
- `tray-icon 0.26` 在 macOS 只提供 `Icon::from_rgba`（`from_path` / `from_resource` 是
  Windows 专用），**不能直接把 SVG 交给它**；走 SVG 要么加一个 SVG 栅格化 crate（当前依赖树
  没有，属于新增技术栈），要么自己解析 XML 再画，最后仍然要变回 RGBA 交给同一个接口，
  状态栏换图那个 8.3 ms 一分不少，只会更慢、依赖更重。
- 唯一有效的杠杆仍是减少更新次数（屏幕关不画、文字没变不画、低于 1 KB/s 不画），这三条已在用。

**影响的区域与模块**

- 页面/区域 ID：无 —— 浮窗与菜单栏图标都不在 `docs/ui-map.md` 的区域表里，不改界面结构。
- 模块：
  - `src/features/core_stats/mod.rs`：门槛的唯一来源（常量与 `shown_rate()`）。
  - `src/menu_bar_speed.rs`：`compact()` 改用同一个门槛。
  - `src/floating_window/mod.rs`：浮窗的文字（`speed_text` / `rate_label`）。
  - `src/floating_window/gpui_window.rs`：Windows 浮窗的速率文字。
- 设计：`docs/designs/floating-window-speed-floor.md`。

**风险**

- 门槛统一后，浮窗在空闲时也不再显示个位字节数；这是用户要求的「与菜单栏一致」，代价与
  菜单栏当年相同：1 KB/s 以下不再精确。
- 浮窗的写法（`0 B/s`、`1.2 KB/s`）不变，只改门槛，不引入两边的写法统一。
- 浮窗文字在无屏幕/无权限的这个环境看不了一眼，只靠单元测试钉住。

**步骤**

1. `core_stats` 加 `SHOWN_RATE_FLOOR` 与 `shown_rate()`，补测试。
2. `menu_bar_speed::compact()` 改用它；`floating_window` 两边（macOS 与 gpui 窗口）改用同一个门槛；补测试。
3. 跑 `scripts/check.sh`；重建 release、原子安装；确认浮窗开着时内存/浮窗不异常。
4. 更新 CHANGELOG、相关文档；提交、推送并看 CI。
