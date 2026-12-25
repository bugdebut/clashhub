# 更新 dev 并让 macOS 与 Windows 的 0.5.0 变更对齐：设计

## 背景

`dev` 上的 0.5.0 面板与浮窗改动在 Windows 上完成并推送，macOS 分支只经过 Windows 门禁的编译面覆盖。拉取后 macOS 上出现两类不对齐：

1. `src/floating_window/mod.rs` 的 `Colour::with_alpha` 只在 macOS 编译，仅供旧配色使用；新的共享 `floating_look` 直接给出颜色后它不再被调用，macOS 的 `cargo check` 报 `dead_code`，`clippy -D warnings` 退出码 101。
2. 浅色浮窗的 1px 边框只在 `floating_window/gpui_window.rs` 的 `border_1().border_color` 里绘制；macOS 原生浮窗的 `Look` 没有边框字段，无法画出同一张浅色卡片。右键浮窗定位面板时，macOS 用 `place(cx)`（记忆位置 + 夹回主显示器），Windows 用当前窗口 `window.bounds()`；浮窗被拖到副显示器或位置配置尚未回写时，macOS 的锚点会错位。

## 决策

### 1. 移除 macOS 死代码

删除 `Colour::with_alpha` 整段 `impl`；颜色透明度已由 `FloatingLook` 在共享层算好，不再需要第二次乘法。

### 2. macOS 原生浮窗沿用共享边框

- `Look`（仅 macOS）新增 `border: Option<Colour>`。
- 新增 `look_of(colours: FloatingLook, font: String) -> Look`：把共享 `FloatingLook` 的背景、边框、方块、分数的颜色与上下行速率原样转换，`labels` 改用它。
- `mac.rs` 新增 `set_border(&CALayer, Option<Colour>)`：`Some` 时 `setBorderWidth(1.0)` + `setBorderColor`，`None` 时宽度归零；在 `paint` 的 `look_changed` 分支随背景一起写入 `plate` 图层。
- `Cargo.toml` 为 `objc2-quartz-core` 显式声明 `objc2-core-foundation` 与 `objc2-core-graphics`，这两个特性分别门控 `setBorderWidth` 与 `setBorderColor`。

深色模式 `border = None`，渲染保持原样；浅色模式使用 `floating_look` 已算好的 `#D2D2D2` / alpha 0.9。

### 3. macOS 右键锚点读取真实窗口坐标

- `mac.rs` 新增 `bounds() -> Option<(f32, f32, f32, f32)>`：读取 `window.panel.frame()`，用抽出的 `top_left_frame` 把 AppKit 左下原点坐标换算成程序的左上原点坐标；`mouseUp` 的位置上报也复用同一换算。
- `floating_window::bounds()` 不再接收 `cx`、不再调用 `place(cx)`，直接返回 `mac::bounds()` 的结果；窗口未打开或不在主线程时返回 `None`，面板照旧回退到托盘/右上角定位。
- `panel.rs::toggle_from_floating` 改调用无参 `bounds()`。

## 数据流与状态

- 浮窗外观：`ApplicationSettings` 明暗/透明度 → `floating_look` 生成 `FloatingLook` → macOS `look_of` 转 `Look` → `paint` 只在 `look` 变化时改写图层；Windows 仍由 GPUI 窗口直接读取 `FloatingLook`。
- 面板锚点：右键事件 `Event::OpenPanel` → `toggle_from_floating` → 读取浮窗当前帧 → `anchored_on` 居中夹取，下方不足放上方。

## 错误与空状态

- 浮窗未打开、取不到主屏高度或不在主线程：`bounds()` 返回 `None`，面板回退到托盘锚点或显示器右上角。
- 深色模式没有边框：`border = None`，并把 `borderWidth` 清为 0，避免切换明暗后残留细线。

## 测试

- `floating_window::mac::tests::the_frame_is_measured_from_the_top_of_the_screen`：主屏内与负 X（副屏）两种帧换算。
- `floating_window::tests::the_window_of_the_system_keeps_the_border_of_the_light_card`（macOS）：`Look` 保留浅色边框颜色，深色边框为 `None`。
- 既有面板定位、浅色对比度与订阅格式等 959 条测试保持通过。
- 门禁：`bash scripts/check.sh`（fmt / check / test / clippy）。
