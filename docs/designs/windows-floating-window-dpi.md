# Windows 浮窗跟随 DPI 调整尺寸：设计

## 模块与职责

| 地方 | 做什么 |
|---|---|
| `src/floating_window/windows.rs` | Windows 窗口管理：拖动、去阴影，新增「按当前 DPI 摆正尺寸与位置」`fit_to_display` 和 `apply_display_fix` |
| `src/floating_window/gpui_window.rs` | 浮窗视图与每秒看护：`keep_on_screen` 里调用 `fit_to_display`，更新结束后调用 `apply_display_fix` |
| `src/floating_window/other.rs` | 其它非 macOS 平台的同名空实现 |
| `Cargo.toml` | `windows` crate 增开 `Win32_UI_HiDpi` |

状态归属不变：浮窗窗口句柄仍由 GPUI 持有，Windows 侧沿用按标题 `ClashHub floating status` 的 `FindWindowW` 找窗口；修正请求放在线程局部变量 `PENDING: RefCell<Option<DisplayFix>>` 里，只在看护任务里读写，不新增全局状态。

## 数据流（每秒一次）

1. 看护任务：`timer(1s).await` → `cx.update(keep_on_screen)` → `apply_display_fix()`。
2. `keep_on_screen(cx)` 先从 `FloatingTarget.window` 取框架当前 `window.scale_factor()`；`dragging` 为真时跳过（拖动中系统会自己发 `WM_DPICHANGED`）。然后 `fit_to_display(gpui_scale)`：
   - `GetDpiForWindow` → `scale = dpi / 96`，目标物理尺寸 `scaled_size(scale) = round(WIDTH×scale) × round(HEIGHT×scale)`；
   - 比较 `scale` 与 `gpui_scale`（容差 0.001）、`GetClientRect` 与目标尺寸；
   - 取窗口所在显示器 `MonitorFromWindow(MONITOR_DEFAULTTONEAREST)` + `GetMonitorInfoW` 的 `rcMonitor`；
   - 目标位置 = 显示器原点 + `(窗口当前物理坐标 - 显示器原点) / gpui_scale × scale`，再 `keep_inside` 夹到 `[left, right - 目标宽]` / `[top, bottom - 目标高]`；
   - **scale 或尺寸不一致**：记下 `DisplayFix::Dpi { window, dpi, suggested }`（建议矩形 = 目标位置与目标尺寸）；
   - **仅位置越界**：记下 `DisplayFix::Move { window, left, top }`；都不需要就什么都不记。
3. `cx.update` 返回后（此时程序不再被借用）`apply_display_fix()` 取出记下的修正：
   - `Dpi`：`SendMessageW(window, WM_DPICHANGED, MAKEWPARAM(dpi, dpi), &suggested)`；框架在窗口过程里更新 `scale_factor`、边框偏移、DirectManipulation、`SetWindowPos` 建议矩形、`handle_size_change`（渲染器、布局与 `bounds_changed`），随后重绘；
   - `Move`：`SetWindowPos(SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)` 挪回显示器内。

## 为什么分两步送出

- **不能在 `cx.update` 里直接 `SendMessage`**：同步发送会在程序仍被借用时重入窗口过程；`WM_DPICHANGED` 触发的 resize 回调调用 `handle.update(&mut cx)`，`AsyncApp::update_window` 用 `try_borrow_mut` 拿不到借用会返回错误，`bounds_changed`（更新 scale、布局缓存、viewport）就不会执行。
- **不能用 `PostMessage`**：实测 `PostMessageW(..., WM_DPICHANGED, ...)` 返回 `HRESULT 0x80070487`（Win32 1159「消息只能与同步操作一起使用」）——这条系统消息只能同步发送。
- 因此 `keep_on_screen` 只记下修正，看护任务在 `cx.update` 返回之后（前台任务由执行器直接轮询，不持有程序借用）再 `SendMessageW`；窗口过程里的回调可以正常借用程序完成缩放与重排。

## 边界与错误

- 找不到窗口、`GetDpiForWindow` 返回 0、取矩形失败：直接返回，不报错、不影响每秒看护的其它逻辑。
- 目标显示器比浮窗还小：`keep_inside` 的上界退到显示器左/上边，窗口贴边，不产生反向区间。
- 去阴影后没有标题栏，客户区即窗口区；判断用客户区尺寸，位置用窗口左上角。
- 拖动跨显示器：拖动中跳过，松手后的下一次看护按新窗口当前 DPI 摆正并夹回；`Drag::step` 用窗口当前 DPI 换算，写入配置的逻辑位置与当前 scale 一致。
- 分数缩放（125%）：`round` 取整，`46×1.25=57.5→58`；若系统建议矩形取整不同，看护会再修正一次到同一目标后稳定。
- 看护每 1 秒一次：修正最多延迟 1 秒；若拖动中跨 DPI，由系统自己的 `WM_DPICHANGED` 即时处理。

## 测试策略与结果

- 单元测试（Windows 门禁内运行，共新增 3 条）：`scaled_size(1.0/1.25/1.5/2.0)`、`keep_inside` 越界与界内、显示器小于窗口。
- 隔离实例真机探测（`.tools/float-dpi-follow.ps1`，复制 `%APPDATA%\clashhub`、`auto-launch:false`、`core-auto-start:false`、保留 `floating-window:true`，不碰用户内核；1920×1080 @100%，系统 DPI 96）：
  - 启动并挪到 (200,200)：客户区 128×46（`.tools/fdf-0-baseline.png`）；
  - 合成 `WM_DPICHANGED`：120 dpi → 160×58（`.tools/fdf-1-120.png`）、144 dpi → 192×69、192 dpi → 256×92（`.tools/fdf-3-192.png`），窗口与画面按 scale 缩放；
  - 自愈：合成 120 / 144 / 192 dpi 后看护发现框架 scale 与系统 DPI 不一致，下一次看护即按 96 dpi 恢复 128×46；
  - 外部 `SetWindowPos` 改成 100×40 → 1 秒内恢复 128×46（200,200）；
  - 外部挪到 (3000, -300) → 1 秒内夹回 (1792, 0)，尺寸仍 128×46。
- 门禁 `scripts/check.ps1` 四项退出码 0；release 重建并复测用 dist 产物。

## 文档

- `docs/plans/windows-floating-window-dpi.md`、`docs/designs/windows-floating-window-dpi.md`；
- `docs/designs/floating-window.md` 的 Windows 段补 DPI 自检；
- `CHANGELOG.md` Unreleased 增条目。
