# 菜单栏图标 objc 直设与刷新对齐：设计

## 结构

```
core_stats::carry（有变化的样本，约 1 Hz）
        │
        ├─ floating_window::paint_the_numbers(cx)   ← 浮窗（macOS 原生图层）
        │      ├─ 没开 / 屏幕关着 → 返回（屏幕翻转写一行日志）
        │      ├─ labels(cx) 组出两行 + 评分 + 颜色
        │      └─ mac::paint：与上次相同 → 不写；不同 → 写图层
        │
        └─ tray::paint_the_speed(cx)                ← 菜单栏图标
               ├─ 开关没开 / 屏幕关着 → 返回（屏幕翻转写一行日志）
               ├─ labels = menu_bar_speed::labels(up, down)
               ├─ 和 TrayTarget.painted 相同 → 不画
               └─ draw_the_speed：一个 autoreleasepool 里 render → set_menu_bar_picture
```

`cx.refresh_windows()` 仍按原来的 `repaint_interval`（画曲线时 1 秒、否则 2 秒）
给框架窗口出图，与菜单栏、macOS 浮窗无关。

## 菜单栏换图（macOS）

新增 `tray.rs` 内的助手 `set_menu_bar_picture(tray, &RgbaImage) -> bool`：

1. `MainThreadMarker::new()`；`tray.ns_status_item()`（tray-icon 公开的
   `NSStatusItem`）→ `button(mtm)`。
2. 进入 `objc2::rc::autoreleasepool`：
   - `NSBitmapImageRep::initWithBitmapDataPlanes:` 空（自管缓冲）、
     `pixelsWide=w`、`pixelsHigh=h`、`bitsPerSample=8`、`samplesPerPixel=4`、
     `hasAlpha=true`、`isPlanar=false`、`NSDeviceRGBColorSpace`、
     `bytesPerRow=w*4`、`bitsPerPixel=32`；
   - `memcpy` 拷贝 RGBA；
   - `NSImage::initWithSize`（`height > 22` 时按 22pt 等比缩放：32 px 高 → 22 pt 高，
     宽 `w*22/32`）+ `addRepresentation(&rep)` + `setTemplate(true)`；
   - `button.setImage(Some(&image))`、`button.setImagePosition(ImageLeft)`；
   - 同步点击转发视图：对 `button.subviews()` 的每个子视图
     `setFrame(button.frame())`（tray-icon 在私有 `update_dimensions()` 里做的同一件事）。
3. 成功才让调用方记录 `painted`。

- **为什么保留 tray-icon**：菜单、左右键、事件通道、工具提示、`rect()`（面板定位用
  `button.window()` 的屏幕矩形）都由它维护；我们只替换「把图放到按钮上」这一步。
- `restore_the_icon`（关掉菜单栏测速时恢复纯图标）：macOS 走同一个助手，图来自
  `MENU_BAR_ICON` 解码出的 RgbaImage（同样模板图）；其他系统仍用
  `tray.set_icon`。
- 初始图标（`install`）仍由 tray-icon 的 `with_icon_templated` 设置一次，不涉及
  每秒路径。

## 刷新节奏

- `TrayTarget` 只保留 `painted: Option<(String, String)>`；删掉 `last_paint`、
  `SPEED_INTERVAL`。`needs_painting(painted, labels)` 等价于
  `painted != Some(labels)`。
- `core_stats::carry` 在「状态真的变了」之后同时调用
  `floating_window::paint_the_numbers(cx)` 与 `tray::paint_the_speed(cx)`，
  与浮窗读同一份样本、同一拍判断；两边都只在自己内容变了时才真正写。
- 保留原来的 `repaint_interval` 给 `cx.refresh_windows()`。

## 熄屏与类似情况

- 菜单栏：`tray::the_screen_is_off(cx)`（已有）——`screen::is_asleep()` 为真就
  不画，翻转时写 `[tray] 屏幕关着，菜单栏测速先不画` /
  `[tray] 屏幕亮了，菜单栏测速接着画`。
- 浮窗：`paint_the_numbers` 原来的 `screen::is_asleep()` 早退保留；新增同一模式的
  状态记录（thread-local `Option<bool>`）：开窗时初始化为当前屏幕状态（避免第一次
  样本就误报），翻转时写 `[float] 屏幕关着，浮窗先不画` /
  `[float] 屏幕亮了，浮窗接着画`。
- 两边早退都发生在算标签之前；窗口/图标关掉时同样不画。

## 错误与空状态

- 每层 pool 在 `draw_the_speed` 里包住「render → 造位图与 image → setImage → 同步子视图帧」整次更新，
  `restore_the_icon` 的纯图标也包一层 pool。
- 系统没有可画的字体时 `render` 返回 `None`，菜单栏不画（纯图标留着），与原来一致。
- `set_menu_bar_picture` 任一步失败返回带原因的 `Err`（不在主线程 / 找不到状态栏项 / 没有按钮 /
  位图没建出来），`draw_the_speed` 不更新 `painted`，下个样本重试；同一个失败原因只写一行
  `[tray]` 警告，成功后写一行恢复日志。第一次画上写一行
  `[tray] 菜单栏测速图标已画上（objc 直设 NSImage）`，供从日志确认新路径生效。
- 样本还没有时 `traffic` 返回 `(0, 0)`，两行都是 `0B`，与浮窗 `0 B/s` 一致。

## 测试策略

- `tray::tests::the_icon_is_drawn_again_only_when_the_lines_changed` 改为不依赖时间：
  第一次画、两行没变不画、上行变画、下行变画、两行同时变画。
- 删掉钉 `SPEED_INTERVAL == 1s` 的旧测试（常量已删）。
- 浮窗、阈值、布局的现有测试全部保留。
- 门禁脚本四道退出码；装到本机核对进程在、日志无错、菜单栏与浮窗刷新逻辑用
  `sample`/日志抽查。
