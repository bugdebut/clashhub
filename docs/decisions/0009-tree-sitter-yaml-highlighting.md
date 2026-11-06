# 0009：运行时配置查看器启用 tree-sitter-yaml 高亮与折叠

## 背景

"查看运行时配置"弹窗需要 YAML 语法高亮与代码折叠，便于阅读较长的 `runtime.yaml`。gpui-component 0.8.1 的 YAML 高亮只在 `tree-sitter-yaml` 特性下注册（`src/highlighter/languages.rs`），syntect 路径不提供 YAML。折叠区间也由同一个高亮器计算，因此高亮与折叠依赖同一组依赖。

项目原本只依赖 `gpui-kit`，它没有转发 `tree-sitter-yaml`，因此要启用它，必须直接依赖 `gpui-component`。

## 决策

1. 在 `Cargo.toml` 直接依赖 `gpui-component = { version = "0.8.1", features = ["tree-sitter-yaml"] }`。版本与 `gpui-kit` 一致，锁文件中只有一个 `gpui-component` 实例。
2. 只启用 `tree-sitter-yaml`，不启用 `tree-sitter-languages` 或其他语言。
3. 不直接调用 tree-sitter API；只通过 gpui-component 的编辑器组件使用。

## 候选方案与后果

- **只做搜索、行号、只读，不做高亮与折叠**：零新依赖，但不满足用户要求的高亮与折叠，因此不采用。
- **自实现 YAML 着色与折叠**：与编辑器的装饰层耦合，维护成本高，且需要持续跟进 YAML 语法，因此不采用。
- **启用 `tree-sitter-languages`（全部语言）**：新增依赖远多于需要，增加编译时间与体积，因此不采用。
- **采用本决策**：新增 5 个 crate（tree-sitter、tree-sitter-yaml、tree-sitter-json、tree-sitter-language、streaming-iterator），均为 MIT 或 MIT OR Apache-2.0。需要 C 编译器，且要求 Rust 1.90 或更新版本（当前工具链满足）。

## 验证

- `cargo fmt --check`、`cargo check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test`：均退出码 0（67 个测试通过）。
- `cargo tree -i gpui-component -d`：锁文件中仅一个 `gpui-component` 版本，没有重复实例。
- 运行应用：用户确认 YAML 高亮与折叠正常。

未测量编译时间与二进制体积的增量，如需作为性能指标，应补充基线。

## 回退

从 `Cargo.toml` 移除 `gpui-component` 直接依赖，恢复 `Cargo.lock` 为变更前的版本（备份在变更前生成），并把编辑器替换回只读文本视图。已有的用户配置文件不受影响。

## 关联

- `docs/technology/stack.md`（gpui-component 与 tree-sitter 登记）
- `docs/plans/runtime-config-viewer.md`
- `docs/designs/runtime-config-viewer-fold-and-maximize.md`
