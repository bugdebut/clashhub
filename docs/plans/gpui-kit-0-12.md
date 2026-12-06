# GPUI Kit 升到 0.12.0

## 规划

**为什么**

GPUI Kit 0.12.0（2026-11-30 发布）是 0.11.0 之后的 minor 版本：底层换成 gpui-pre 0.3.15 与
GPUI Fast 0.1.20，编辑器 API、输入框拼写检查、无障碍（`LiveRegion`、菜单/对话框/图表/侧边栏的
读屏）都有更新。项目现在锁在 0.11.0，0.11.x 没有更新的补丁版。

**目标**

`gpui-kit` 从 `0.11.0` 升到 `0.12.0`（正式依赖与开发依赖同版本），四道门禁全绿，
依赖树里 `gpui-kit` 与 `gpui-component` 各只有一份。

**不做的事**

- 不改用 `gpui-fast` 特性，不引入 WebView、tree-sitter、speech 等特性。
- 不升级别的依赖，不改工具链。

**验收标准**

1. `Cargo.toml` 两处 `gpui-kit = "0.12.0"`，lockfile 更新。
2. `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings` 通过。
3. `cargo tree -i gpui-kit -d`、`cargo tree -i gpui-component -d` 各只有一份；
   `cargo tree -i tree-sitter` 找不到。
4. 0.12.0 的破坏性改动逐条核对（见下）。
5. 主要页面手动看一眼（本次环境没有显示器，标记为未运行）。

**0.12.0 的破坏性改动与项目的关系**

| 改动 | 项目是否受影响 |
|---|---|
| `gpui-pre` 变成默认特性 | 否：项目用默认特性 |
| 新增默认特性 `web-threads` | 否：只影响 wasm |
| WebView 换成上游 Wry | 否：项目不用 `gpui-webview` |
| `PopupMenuItem` 变体加字段（`ElementItem.accessibility_label`、`Item.danger`） | 否：项目只用 `PopupMenuItem::new`、`separator()` 等构造器，没有直接构造或匹配变体 |
| `<InputMode as InputModeKind>::Extras` 变成 `TextareaExtras` | 否：项目没有用到这个关联类型 |

**影响面**

- 依赖树：gpui-pre 0.3.14 → 0.3.15，GPUI Fast 0.1.19 → 0.1.20。
- 代码：上游 GPUI 的窗口/显示 API 如果变了，会落在 `src/tray.rs`、`src/panel.rs`、
  `src/pages/render_tests.rs`；组件行为变化落在 `src/ui/`、`src/pages/`。
- 构建：首次编译要重新编整棵 UI 依赖树。

**替代方案**

- 留在 0.11.0：不升就没有风险，但也拿不到无障碍和编辑器的修复；0.11.x 没有补丁可选。
- 升到 0.12.0（本方案）：唯一可升的版本。

**风险**

- 上游 GPUI 的 API 变化可能带来编译错误（只能靠编译和测试发现）。
- 组件行为的小版本变化（表格、标签页、菜单、弹窗、滚动条）要靠手动看页面确认。
- 许可证 Apache-2.0，未变。

**版本策略与回退**

`gpui-kit = "0.12.0"`（正式依赖与开发依赖同版本）。回退：`Cargo.toml` 改回 `"0.11.0"` 并
`cargo update -p gpui-kit --precise 0.11.0`；没有数据迁移。

## 结果（2026-12-06，Windows x86_64，rustc 1.100.1）

- `Cargo.toml` 两处 `gpui-kit = "0.12.0"`；lockfile 更新：gpui-kit / gpui-component / gpui-base /
  gpui-kit-assets 0.12.0，gpui-pre 0.3.15，GPUI Fast 0.1.20（notify 9.0.0、tiny-skia 0.12.0 等随之更新）。
- 代码改动：无。第一次 `cargo check --all-targets` 就是零错误零警告。
- 门禁：`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（605 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings` 0。
- 依赖树：lockfile 里 gpui-kit、gpui-component、gpui-base、gpui-kit-assets 各只有一份 0.12.0；
  `cargo tree -i tree-sitter` 找不到（退出码 101）。
- 未运行：运行应用看主要页面（这个环境没有显示器）。
