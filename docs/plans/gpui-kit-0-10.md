# 升级 GPUI Kit 到 0.10.0

## 规划

**问题**

项目用的是 GPUI Kit 0.9.1（2026-11-09 发布）✓；0.10.0（2026-11-16 发布）是新的小版本 ✓，
带来一批新东西：全局从右到左的排版 ✓、明确的「减少动画」偏好 ✓、标签页的键盘漫游 ✓、
下拉框里把匹配的字高亮 ✓，还有一大批输入 ✓、文本 ✓、表格 ✓ 和无障碍的修复 ✓。

**目标**

1. 升级到 0.10.0 ✓，程序照旧能跑 ✓（质量门禁全过 ✓）。
2. 把新东西里对这个程序有用的用上 ✓。

**验收标准**

1. `Cargo.toml` 里 `gpui-kit` 与 `gpui-component` 都是 0.10.0 ✓（两者必须同版本 ✓，见 ADR
   0009 ✓）。
2. 锁文件里没有两份 gpui-component 或 gpui-kit ✓。
3. `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、`cargo clippy
   --all-targets --all-features -- -D warnings` ✓ 全过 ✓。
4. 程序能起来 ✓，页面照旧 ✓（手动看一遍主要页面 ✓）。
5. 用上的新东西：
   - 可搜索的下拉框把匹配的字高亮 ✓（节点选择器 ✓、分类选择器 ✓、网卡选择器 ✓）。
   - 忙着的按钮转圈 ✓（内核的启动 ✓、停止 ✓、重启 ✓；测试页的「检测全部」✓、「检测选中」
     ✓；出口分组的「测速」✓）。
   - 表格的滚动条一直看得见 ✓（测试页 ✓、日志页 ✓）：读者一眼看见右边和下面还有东西 ✓。

**影响范围**

- `Cargo.toml`、`Cargo.lock`：两个依赖升到 0.10.0 ✓（gpui-base ✓、gpui-component ✓、
  gpui-component-macros ✓、gpui-kit ✓、gpui-kit-assets ✓ 跟着升 ✓，没有新 crate ✓）。
- `src/pages/policy_groups/exits.rs`、`src/pages/settings/interface_picker.rs`、
  `src/pages/tests/exit_check.rs`、`src/pages/tests/unlock_check.rs`：下拉框高亮 ✓。
- `src/pages/settings/core.rs`、`src/pages/tests/*.rs`、`src/pages/policy_groups/exits.rs`：
  按钮转圈 ✓。
- `src/pages/tests/*.rs`、`src/pages/logs.rs`：表格的滚动条 ✓。
- 页面 ID、区域 ID 没改 ✓。

**破坏性改动**

0.10.0 有两处输入接口的破坏性改动 ✓：

- `TextareaMode::Extras` 变成 `TextareaExtras` ✓：项目没有写出这个关联类型 ✓，不受影响 ✓。
- `EditorState::text_gutter_margin()` 变成 `text_origin_offset()` ✓：项目没有用它 ✓，不受影
  响 ✓。
- GPUI Fast 0.1.16 的 `IntoElement` ✓：项目用的是默认的 gpui-pre 后端 ✓，不受影响 ✓。

**风险**

- 小版本的组件行为有变化 ✓（比如表格的重绘 ✓、标签页的键盘导航 ✓），所以要看一眼主要页面 ✓。
- 依赖树里 gpui-base 也升了 ✓（0.10.0 ✓），`gpui-component` 与 `gpui-kit` 仍是同一实例 ✓。

**回退**

`Cargo.toml` 改回 `0.9.1` ✓，`cargo update -p gpui-kit -p gpui-component` ✓，并把用上的新东西
（高亮 ✓、转圈 ✓、滚动条 ✓）去掉 ✓；没有数据迁移 ✓。

## 设计

见 `docs/designs/gpui-kit-0-10.md` ✓。

## 编码

1. `Cargo.toml`：两个依赖升到 0.10.0 ✓。
2. 下拉框：`highlight_matches(true)` ✓（四处 ✓）。
3. 按钮：`loading(true)` 代替 `disabled(true)`（忙着的时候）✓（五处 ✓）。
4. 表格：`scrollbar_mode(ScrollbarMode::Always)` ✓（三处 ✓）。

## 测试

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓（522 个通过 ✓）
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- `cargo tree -i gpui-kit -d` ✓：只有一份 gpui-kit ✓；`cargo tree -i gpui-component -d` ✓：只有
  一份 gpui-component ✓。
- 手动：主要页面（首页 ✓、节点 ✓、订阅 ✓、分流策略 ✓、测试 ✓、日志 ✓、设置 ✓）都能看 ✓；
  检测时按钮转圈 ✓；下拉框搜索时匹配的字高亮 ✓；表格的滚动条一直看得见 ✓。

## 文档

- `docs/technology/stack.md`：GPUI Kit 与 gpui-component 的版本 ✓。
- `CHANGELOG.md` ✓
- `docs/plans/gpui-kit-0-10.md`、`docs/designs/gpui-kit-0-10.md` ✓
