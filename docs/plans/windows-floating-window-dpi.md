# Windows 浮窗跟随 DPI 调整尺寸：规划

## 要解决的问题

用户反馈：**在 Windows 上运行中改系统缩放比例，浮窗尺寸没跟着变**（已通过问答确认是「运行中改了缩放比例，浮窗没跟着变」）。

已经确认的代码事实：

- 浮窗只在打开时按主显示器的逻辑尺寸（`WIDTH = 128`、`HEIGHT = 46` 逻辑像素）交给框架换算物理像素；运行中尺寸完全依赖 `gpui-fast-windows` 对 `WM_DPICHANGED` 的处理。
- 隔离实例里向浮窗合成 `WM_DPICHANGED`（144 dpi → 192×69、192 dpi → 256×92、回到 96 dpi → 128×46）时，框架能把窗口与画面一起放大/缩小并重绘（`.tools/fd2-*.png`）。
- 但每秒看护 `keep_on_screen` 在 Windows 上是空实现：`windows.rs` 的 `state_of_the_floating_window()` 固定返回 `None`、`put_back_on_screen()` 为空。系统缩放/分辨率变化没有送达或被错过时，浮窗不会自愈；窗口也不会被夹回显示器内。
- `Drag::step` 把物理坐标换算成逻辑坐标时用的是拖动开始时的 `scale`；跨 DPI 边界后记忆的位置按旧 scale 换算。

## 范围

- **做**：
  - `src/floating_window/windows.rs`：新增 `fit_to_display(gpui_scale)` 与 `apply_display_fix()`。每秒看护时核对窗口当前 DPI（`GetDpiForWindow`）与框架 scale、客户区物理尺寸（目标为 `round(WIDTH×scale)` × `round(HEIGHT×scale)`）、窗口是否仍在所在显示器内；不一致时记下要修正的内容（建议矩形按逻辑位置换算并夹回显示器），等本次更新结束后再同步发送 `WM_DPICHANGED` 交给框架更新 scale、渲染尺寸与布局并重绘；仅位置越界时只移动不改尺寸。`Drag::step` 改用当前窗口 DPI 换算逻辑坐标。
  - `src/floating_window/gpui_window.rs`：`keep_on_screen` 每秒（拖动中除外）对非 macOS 平台调用 `fit_to_display`；看护任务在 `cx.update(keep_on_screen)` 返回后调用 `apply_display_fix()`。
  - `src/floating_window/other.rs`：补同名空实现（其它平台行为不变）。
  - `Cargo.toml`：`windows` crate 增加 `Win32_UI_HiDpi` 特性（读 `GetDpiForWindow`）。
  - 单测：`scaled_size` 在 100% / 125% / 150% / 200% 下的取整；`keep_inside` 的夹取与显示器小于窗口的退化。
- **不做**：不改 `vendor/gpui-fast-windows`（上一轮帧调度补丁保持），不改 macOS 原生浮窗、不改 Linux 行为、不改浮窗样式与配置格式、不改 `ui-map.md` 的页面/区域、不提交/推送。

## 受影响页面 / 区域 ID

没有页面或区域 ID 变化；只改 `src/floating_window/` 的 Windows 窗口管理。

## 验收标准

1. 隔离实例于 100% 启动，浮窗客户区 128×46。
2. 合成 `WM_DPICHANGED` 到 120 / 144 / 192 dpi，窗口矩形/客户区分别为 160×58 / 192×69 / 256×92，画面随之缩放（截图）。
3. 自愈路径（隔离实例，系统 DPI 仍为 96）：
   - 合成 120 / 144 / 192 dpi 消息后，看护在 1 秒内发现框架 scale 与系统 DPI 不一致并按 96 dpi 恢复 128×46；
   - 外部把窗口改成 100×40 后，1 秒内恢复 128×46；
   - 外部把窗口挪到 (3000, -300) 后，1 秒内夹回显示器内（1792, 0）且尺寸不变。
4. 门禁 `scripts/check.ps1` 四项退出码全为 0（测试数在 849 通过以上）；`scripts/build-windows.ps1` 退出码 0。
5. 文档与 `CHANGELOG.md` 更新。
