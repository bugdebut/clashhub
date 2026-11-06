# 设计：使项目可运行并保证 macOS/Windows 兼容

## 变更范围

本次变更为**纯修复性变更**，不引入新页面、新区域、新状态或新依赖。目标是消除编译错误，使现有代码符合 GPUI Kit 0.8.1 的公开 API。

## 组件边界与状态所有权

- `src/app.rs` 继续拥有 `current_page` 与 `initialization` 状态；仅修正 `cx.spawn` 闭包参数类型与 `AsyncApp` 生命周期处理。
- `src/ui/main_menu.rs`、`src/ui/sidebar.rs` 继续只负责导航渲染；通过 `InteractiveElement::interactivity()` 使用命令式 `on_click` 注册点击回调。
- `src/pages/*.rs` 继续只负责页面渲染；引入 `gpui_kit::base::StyledExt` 以使用 `font_semibold`。
- `src/features/core_manager/` 保持无 UI 依赖；修复 mihomo release asset 命名格式（在 OS 与架构之间补回连字符）。

## 页面导航

导航逻辑不变：点击主菜单/侧边栏导航项后修改 `App.current_page`，`App::render` 重新分发页面。

## 数据流

- 初始化流程数据流不变：
  1. `App::start_initialization` 在后台线程下载 mihomo。
  2. 通过 `mpsc` 通道通知异步任务。
  3. 异步任务通过 `WeakEntity<App>::update` 回写 `initialization` 状态并切换页面。
- 为避免 `cx.spawn` 返回的 Future 借用闭包参数 `&mut AsyncApp`，进入异步块前对 `AsyncApp` 做 `clone()`，使其可跨越 `await` 点。

## 错误/空状态

- 初始化页面保留 `Checking`、`Downloading`、`Failed`、`NotNeeded` 四种状态渲染。
- 下载失败时显示错误信息和重试按钮；重试按钮使用 `Interactivity::on_click` 命令式 API。

## 平台兼容性设计

### macOS

- 使用 `gpui-kit` 默认特性（`component`、`assets`、`gpui_platform`）。
- `core_manager::set_executable` 在 `cfg(unix)` 下设置 `0o755` 权限。

### Windows

- `core_manager::mihomo_path` 已根据 `cfg!(target_os = "windows")` 返回 `mihomo.exe`。
- `core_manager::platform::MihomoPlatform` 已映射 `windows` 操作系统并使用 `.zip` 归档。
- `set_executable` 在 `cfg(not(unix))` 下为空操作，避免编译期依赖 Unix 权限 API。
- 默认依赖 `gpui-kit` 的 `gpui_platform` 特性会启用 `windows-manifest`；若本地构建 Windows 目标时遇到资源编译器问题，可在 `Cargo.toml` 中显式关闭 `gpui-kit` 默认特性或提供主机 manifest。本次修复阶段暂不动特性，留待 Windows 验证后处理。

## 测试策略

1. `cargo fmt --check` 验证代码格式。
2. `cargo check` 验证所有目标无编译错误。
3. `cargo test` 验证 `core_manager` 单元测试。
4. `cargo clippy --all-targets --all-features -- -D warnings` 验证静态检查。
5. 当前环境缺少 Windows 目标，无法执行 `cargo check --target x86_64-pc-windows-msvc`；已做源码审查并记录为待验证项。

## 关键 API 选择

- 半粗体文字：`font_semibold()` 来自 `gpui_kit::base::StyledExt`。
- 点击事件：在 `Div` 的 `Interactivity` 上调用命令式 `on_click()`（`gpui_kit::InteractiveElement::interactivity()`）。
- 行内 flex：GPUI Base 未提供 `inline_flex()`，直接移除；已有 `.flex()` 足以完成按钮布局。
- 百分比宽度：GPUI 提供 `relative(fraction: f32) -> DefiniteLength`，表示父容器尺寸的分数（0.0–1.0）。用 `relative(percent / 100.0)` 替代不存在的 `pct()`。
- 弱引用类型：`gpui_kit::WeakEntity<T>`。
- 异步上下文：`AsyncApp` 可 `clone()`，进入异步块前先克隆以满足 `'static` 要求。
