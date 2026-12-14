# 把 macOS 的浮窗换成原生窗口

## 目标

macOS 上的状态浮窗现在是一个框架（gpui）窗口，每重画一次约 **6 毫秒**，
于是只能用「最多每两秒一次」来省电。原型量出原生窗口每次更新是 **0.12 毫秒**
（`docs/designs/floating-window-implementation.md`），所以把它换成原生窗口，
既能把刷新拿回**每秒一次**，又比现在更省。

非目标：Windows 与其它平台的浮窗不动；主窗口与面板不动；外观不变。

## 验收标准

1. 浮窗能开、能关、能拖、双击打开主窗口、记住上次的位置、跟随设置里的透明度与主题色，
   照样显示出口评分与上下行速度。
2. macOS 上不再为浮窗打开框架窗口；重画由新样本驱动，**最多每秒一次**，屏幕关着时不画。
3. 四道门禁全过（`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy -D warnings`），Windows 那条路仍能编译（靠 CI）。
4. 装机后：窗口枚举看得到 `layer=21 bounds=128x46`；浮窗数字每秒在跳；
   同构建、同时段 90 秒的 CPU 不高于现在；熄屏 30 秒几乎不花 CPU。
5. 没有引入 Auto Layout（原型量过：状态栏那 8.3 毫秒里很大一块就是它）。

## 影响的区域

- 页面 / 区域 ID：**不变**。浮窗不是页面也不是 shell 区域，`docs/ui-map.md` 与
  `ui-regions.json` 不改；`docs/architecture.md` 里讲浮窗的那一段要改。
- 设置页 `page.settings` 的「状态浮窗」开关与透明度滑块：接口不变，行为不变。

## 模块

| 模块 | 改动 |
|---|---|
| `src/floating_window/mod.rs` | 变成平台无关的门面：开/关/切换/位置/格式化/重画入口 |
| `src/floating_window/gpui_window.rs`（新） | 现在 `mod.rs` 里的框架窗口那套（`FloatingView`、拖动、每秒放回、测试），只在非 macOS 编译 |
| `src/floating_window/mac.rs`（重写） | 原生 `NSPanel` + `CATextLayer`：建窗、画字、拖动、双击、销毁 |
| `src/features/core_stats/mod.rs` | 一处钩子：新样本到了就叫浮窗画一次 |
| `Cargo.toml` | 新增 `objc2-quartz-core`（已在依赖树里，见栈文档） |

## 测试

- 平台无关的纯函数加测试：文字的格式化、位置的夹取、颜色的换算、
  「要不要重画」的判断——这些在 macOS 上也跑。
- 窗口本身（层级、圆角、字宽、拖动手感）**测不了**：这台机器没有屏幕录制权限，
  只能装机后由人看。这一点要在完成报告里写明。

## 风险

- **外观**：原生排版与框架排版字宽不同，两行字的对齐可能要调；只能人看。
- **define_class**：本仓库第一次自己定义 Objective-C 类（`objc2::define_class!`），
  写错会崩在运行时而不是编译期。
- **主线程**：`NSPanel` 与 `CALayer` 只能在主线程碰，状态只能放主线程局部变量。
- **Windows**：`-D warnings` 下不能留下只在 macOS 用的死代码。
