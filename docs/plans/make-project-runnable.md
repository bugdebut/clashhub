# 计划：使项目可运行并保证 macOS/Windows 兼容

## 目标

修复当前 `cargo check` 失败的编译错误，使项目在当前 macOS 主机上能够完成 `cargo check`、`cargo test`、`cargo fmt --check` 和 `cargo clippy --all-targets --all-features -- -D warnings`。同时审查 Windows 目标下的依赖与代码兼容性，记录已知约束。

## 验收标准

1. `cargo check` 在 `stable-aarch64-apple-darwin`（本地主机）上无错误、无警告。
2. `cargo fmt --check` 通过。
3. `cargo test` 通过所有现有单元测试。
4. `cargo clippy --all-targets --all-features -- -D warnings` 通过（依赖级 future-incompat 报告除外）。
5. Windows 相关代码路径（平台检测、下载解压、可执行权限设置）在源码层面保持兼容；无法直接验证 Windows 构建时，记录待验证项。
6. 不引入未使用的依赖，不修改页面/区域 ID，不改变业务逻辑。

## 受影响区域与模块

### UI 区域 / 页面 ID

- `shell.main_menu` — `src/ui/main_menu.rs`
- `shell.sidebar` — `src/ui/sidebar.rs`
- `shell.status_bar` — `src/ui/status_bar.rs`
- `page.dashboard` — `src/pages/dashboard.rs`
- `page.initialization` — `src/pages/initialization.rs`
- `page.projects` — `src/pages/projects.rs`
- `page.settings` — `src/pages/settings.rs`
- `page.tasks` — `src/pages/tasks.rs`

### 应用状态

- `src/app.rs` — `cx.spawn` 的异步任务闭包类型推断与 `AsyncApp` 生命周期。

### 平台/业务逻辑

- `src/features/core_manager/platform.rs` — asset 名称格式。

## 当前问题清单与修复方式

1. `src/app.rs:71`：`cx.spawn` 闭包参数 `this` 需要显式类型标注（`WeakEntity<App>`）；返回的 Future 不能借用 `&mut AsyncApp`，进入 async 块前需 `clone()`。
2. 多处 `font_semibold()` 调用找不到方法：引入 `gpui_kit::base::StyledExt`。
3. `src/ui/main_menu.rs` 与 `src/ui/sidebar.rs`：`on_click()` 在 `Div` 上需要通过 `InteractiveElement::interactivity()` 获取 `Interactivity` 后命令式调用。
4. `src/pages/initialization.rs`：`pct()` 未定义，使用 `relative(percent / 100.0)` 替代。
5. `src/pages/initialization.rs`：`inline_flex()` 不存在，直接移除。
6. `src/features/core_manager/platform.rs`：asset 名缺少 OS 与架构之间的连字符，已修正。

## 实际验证结果

- `cargo fmt --check`：通过。
- `cargo check`：通过（无项目代码警告）。
- `cargo test`：8 个测试全部通过。
- `cargo clippy --all-targets --all-features -- -D warnings`：通过。
- Windows 目标：当前环境未安装 `x86_64-pc-windows-msvc`，无法执行交叉编译验证。

## 风险

- **GPUI Kit API 漂移**：修复方式严格基于 `gpui-kit 0.8.1` / `gpui-pre 0.3.10` 的实际公开 API，未臆造方法。
- **Windows 构建无法本地验证**：当前环境为 macOS，Windows MSVC/GNU 目标未安装；只能依赖源码审查和 Cargo 特性配置来保障兼容性。
- **依赖 future-incompat**：`block v0.1.6` 被 Cargo 标记为 future-incompatible，属于上游依赖问题，不影响当前构建。

## 后续待办

- 在 Windows 主机或 CI 上安装 Windows 目标后执行 `cargo check --target x86_64-pc-windows-msvc`。
- 若 Windows 构建因 `gpui-kit` 默认特性中的 `windows-manifest` 失败，再评估是否通过 `Cargo.toml` 显式提供 manifest 或关闭默认特性。
