# 设计：主窗口大小

## 纯函数

```rust
pub fn initial_window_size(display: Size<Pixels>, saved: Option<(f32, f32)>) -> Size<Pixels>
```

- `saved` 有值（宽高都大于 0）：宽高各取 `min(记住的, 屏幕)`。
- 否则：宽 = `min(屏幕宽 × 0.8, 1600)`，高 = `min(屏幕高 × 0.8, 1000)`；
  再和最小尺寸 720×640 取大，最后和屏幕取小（屏幕比最小尺寸还小时按屏幕算）。

## 打开窗口

`window_options(cx: &App)`：

1. `cx.primary_display()` 的 `bounds()`；拿不到屏幕就 `window_bounds: None`（交给 GPUI）。
2. `ApplicationSettings::window_size(cx)` 读记住的大小。
3. `WindowBounds::centered(None, size, cx)` 居中。

## 记住大小

- `TrayTarget`（`tray.rs` 的全局）加 `size: Option<(f32, f32)>`。
- 打开主窗口时在根视图上 `cx.observe_window_bounds(window, …)`：每次变化只更新内存里的
  `TrayTarget.size`（`window.bounds()` 的 `size`，窗口自己缓存的值）。不用
  `window_bounds()`：它会向系统查窗口位置（`GetWindowPlacement`），窗口销毁过程中会失败并往
  程序日志里写 ERROR。窗口最大化时记住的是最大化后的大小。
- 写文件只在两处：主窗口关闭时（`watch_window_closed` 里判定是主窗口之后）、
  托盘菜单「退出」之前。写的是 `ApplicationSettings::set_window_size`。

## 配置

`src/config/default.yaml` 的 `application` 段加：

```yaml
window-width: 0 # 主窗口的宽度（0 表示没有记住，按屏幕算）
window-height: 0 # 主窗口的高度（0 表示没有记住，按屏幕算）
```

`ApplicationSettings::window_size(cx) -> Option<(f32, f32)>`：两个值都大于 0 才返回。
`set_window_size(cx, width, height)`：四舍五入到整数写进覆盖文件。

## 测试策略

- `initial_window_size` 的单测（见计划）。
- `window_size`/`set_window_size` 的单测（0 表示没记住；写进去能读回来）。
- 手动：不同屏幕上的首次打开大小、调整后重启是否记住。
