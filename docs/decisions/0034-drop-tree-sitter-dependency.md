# 0034：去掉 gpui-component 的直接依赖，不再编译 tree-sitter

## 背景

ADR 0009 决定直接依赖 `gpui-component` 并启用 `tree-sitter-yaml`，为的是「查看运行时配置」弹窗
里的 YAML 语法高亮与代码折叠。

那个弹窗后来没有了：运行时配置现在用系统的编辑器打开（内核管理页的「编辑运行时配置」按钮），
程序里没有代码编辑器组件了。ADR 0009 的前提没了，那份直接依赖就只剩下代价：

- `tree-sitter` 是 C 代码，编译它要 C 编译器（macOS 上是 Apple clang ✓）。
- 它带着 `tree-sitter-yaml`、`tree-sitter-json`、`tree-sitter-language`、`streaming-iterator`
  和三个 `lyon` 一起进依赖树。
- 项目代码从来没有直接用过 `gpui_component::` 的任何东西（`grep` 结果是 0 处），组件全是经
  `gpui_kit::component::` 用的，而 `gpui-kit` 本来就重导出 `gpui-component`。

0.11.0 的升级把这件事又提了一遍：新的小版本带来了新的依赖变动（`chrono` → `jiff`），依赖树
越小越好核对，所以趁这次升级把没用的部分去掉。

## 决策

1. `Cargo.toml` 里去掉 `gpui-component` 的直接依赖，`gpui-kit` 是唯一的 UI 依赖。
2. 不启用 `tree-sitter` 一族的任何特性（`gpui-kit` 的默认特性里也没有它）。
3. 组件仍然经 `gpui_kit::component::` 使用，类型仍然是同一份（`gpui-kit` 重导出它）。
4. 如果以后又要一个内置的代码编辑器（带高亮 ✓、折叠 ✓），再把 `gpui-component` 和
   `tree-sitter-yaml` 加回来 ✓，那时候写新的 ADR ✓。

## 候选方案与后果

- **留着那份直接依赖**：没有坏处，只是每次编译都多编一次 C 代码 ✓，依赖树里多五个 crate ✓，
  而且 `stack.md` 里要一直记着一个没有用户的依赖 ✓。不采用 ✓。
- **换成直接依赖 `gpui-component` 但不启用 tree-sitter**：和现在的做法一样 ✓，还是没有好处 ✓，
  不采用 ✓。
- **去掉直接依赖（采用）**：依赖树小一圈 ✓，少一次 C 编译 ✓，少一份要核对的许可 ✓，
  `stack.md` ✓ 和 ADR ✓ 里不再有没用的条目 ✓。代价是：以后要内置代码编辑器的话 ✓ 要重新
  加回来 ✓。

## 验证

- `cargo tree -i tree-sitter`：找不到这个包了（升级前有 4 个 tree-sitter 一族的包 ✓）。
- `cargo tree -i gpui-component -d`：只有一份 `gpui-component 0.11.0` ✓（经 `gpui-kit` ✓）。
- `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、`cargo clippy --all-targets
  --all-features -- -D warnings`：均退出码 0 ✓。
- 手动：主要页面都能看 ✓。

未测量编译时间的增量（升级本身要重编整个 GPUI ✓，单独量 tree-sitter 的那几秒意义不大 ✓）。

## 回退

把 `Cargo.toml` 里那两行加回来 ✓（`gpui-component = { version = "0.11.0", features =
["tree-sitter-yaml"] }` ✓），`cargo update` ✓ 即可 ✓；没有数据迁移 ✓。

## 关联

- `docs/decisions/0009-tree-sitter-yaml-highlighting.md`（前提没了 ✓，本决策取代它的第 1 条 ✓）
- `docs/technology/stack.md`
- `docs/plans/gpui-kit-0-11.md`、`docs/designs/gpui-kit-0-11.md`
