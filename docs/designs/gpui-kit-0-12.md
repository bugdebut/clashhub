# 设计：GPUI Kit 0.12.0

## 变更点

- `Cargo.toml`：`[dependencies]` 与 `[dev-dependencies]` 的 `gpui-kit` 都改成 `"0.12.0"`，
  开发依赖继续带 `test-support` 特性。
- `Cargo.lock`：由 cargo 重新解析（gpui-kit 0.12.0、gpui-component 0.12.0、gpui-kit-assets 0.12.0、
  gpui-base 0.12.0、gpui-pre 0.3.15、GPUI Fast 0.1.20）。

## 边界

UI 框架仍然只在 `src/ui/`、`src/pages/`、`src/tray.rs`、`src/panel.rs`、`src/app.rs` 使用，
业务模块不直接依赖它；这次升级不改变这条边界。

## 数据流与状态

不变。

## 错误与空状态

不变。

## 测试策略

- 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 依赖树：`cargo tree -i gpui-kit -d`、`cargo tree -i gpui-component -d`、`cargo tree -i tree-sitter`。
- 页面层的渲染测试（`src/pages/render_tests.rs`）在无屏幕窗口里画页面并模拟点击，
  能挡住大部分组件行为变化。
- 手动：运行应用看主要页面（本次未运行，见计划的结果）。
