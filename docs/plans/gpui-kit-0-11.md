# 升级 GPUI Kit 到 0.11.0

## 规划

**问题**

项目用的是 GPUI Kit 0.10.0（2026-11-16 发布）✓；0.11.0（2026-11-23 发布）是新的小版本 ✓，
带来一批新东西：输入框下面可以挂一个候选列表 ✓（像 HTML 的 `<input list>` ✓）、编辑器有行号的
样式 ✓、差异视图能标出字符片段 ✓，还有一大批输入 ✓、文本 ✓、表格 ✓、菜单 ✓、滚动条 ✓ 和无障碍
的修复 ✓。

升级本身要改一处代码 ✓：GPUI 给每个 `Element` 加了通用的 `IntoElement` ✓，项目自己的
`FlipCard` 也写了一份 ✓ → 冲突 ✓，要删掉自己那份 ✓。

**目标**

1. 升级到 0.11.0 ✓，程序照旧能跑 ✓（质量门禁全过 ✓）。
2. 把新东西里对这个程序有用的用上 ✓。
3. 顺手去掉一个已经没用的依赖 ✓。

**验收标准**

1. `Cargo.toml` 里 `gpui-kit` 是 0.11.0 ✓（开发依赖同版本 ✓）。
2. 锁文件里只有一份 gpui-kit ✓、一份 gpui-component ✓、一份 gpui-pre ✓。
3. `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、`cargo clippy
   --all-targets --all-features -- -D warnings` ✓ 全过 ✓。
4. 程序能起来 ✓，页面照旧 ✓（手动看一遍主要页面 ✓）。
5. 用上的新东西：
   - 规则编辑器的「匹配内容」下面挂着机器上已有的规则集名字 ✓：打几个字就能看到 ✓，选中 ✓
     名字就填进去了 ✓（新版本 0.11.0 的 `Input::list` ✓）。
6. 去掉的依赖：`tree-sitter` ✓（含 `tree-sitter-yaml` ✓、`tree-sitter-json` ✓）✓ 和
   `streaming-iterator` ✓ 不再进依赖树 ✓ → 少一次 C 编译 ✓（tree-sitter 是 C 代码 ✓）。

**影响范围**

- `Cargo.toml`、`Cargo.lock`：`gpui-kit` 升到 0.11.0 ✓；`gpui-base` ✓、`gpui-component` ✓、
  `gpui-component-macros` ✓、`gpui-kit-assets` ✓、`gpui-pre` ✓（0.3.12 → 0.3.14 ✓）跟着升 ✓；
  `chrono` ✓ 被 `jiff` ✓ 换掉 ✓（项目不用日历组件 ✓，不受影响 ✓）；`tree-sitter` ✓ 一族被去掉 ✓。
- `src/pages/components/flip_card.rs`：删掉自己那份 `IntoElement` ✓。
- `src/pages/policy_groups/rule_set_names.rs`（新）：规则集名字的候选列表 ✓。
- `src/pages/policy_groups/rules.rs`：规则编辑器用上候选列表 ✓。
- `src/pages/render_tests.rs`：两个新的页面层测试 ✓。
- 页面 ID、区域 ID 没改 ✓。

**破坏性改动**

0.11.0 的三处破坏性改动 ✓：

- Linux 的 X11 变成一个特性 ✓（`gpui-kit/x11` ✓ 是默认特性 ✓）：项目用默认特性 ✓，不受影响 ✓。
- 日历 ✓、日期选择器 ✓、时间输入框 ✓ 改用 `jiff` ✓ 不用 `chrono` ✓：项目没有用这些组件 ✓，
  不受影响 ✓。
- GPUI 本身 ✓：每个 `Element` 都有了通用的 `IntoElement` ✓ → 项目自己的 `FlipCard` ✓ 要删掉
  自己那份 ✓；`Path` ✓ 不再是泛型 ✓（项目没用 ✓）；`WindowBounds::centered` ✓ 改了参数 ✓
  （项目没用 ✓）；`FillOptions::tolerance` ✓ 没了 ✓（项目没用 ✓）。

**风险**

- 小版本的组件行为有变化 ✓（表格 ✓、标签页 ✓、菜单 ✓、弹窗 ✓、滚动条 ✓），所以要看一眼主要
  页面 ✓。
- 依赖树里 gpui-base ✓ 和 gpui-pre ✓ 也升了 ✓，`gpui-component` ✓ 与 `gpui-kit` ✓ 仍是同
  一实例 ✓。

**回退**

`Cargo.toml` 改回 `0.10.0` ✓，`cargo update -p gpui-kit` ✓，把 `FlipCard` ✓ 那份
`IntoElement` ✓ 改回来 ✓，把候选列表 ✓ 去掉 ✓；没有数据迁移 ✓。

## 设计

见 `docs/designs/gpui-kit-0-11.md` ✓。

## 编码

1. `Cargo.toml`：`gpui-kit` 升到 0.11.0 ✓；去掉 `gpui-component` ✓ 的直接依赖 ✓（见 ADR 0034 ✓）。
2. `src/pages/components/flip_card.rs`：删掉自己那份 `IntoElement` ✓。
3. `src/pages/policy_groups/rule_set_names.rs`（新）：候选列表 ✓。
4. `src/pages/policy_groups/rules.rs`：规则编辑器挂上候选列表 ✓。
5. `src/pages/render_tests.rs`：两个新的测试 ✓。

## 测试

- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓（587 个通过 ✓）
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- `cargo tree -i gpui-kit -d` ✓：只有一份 gpui-kit ✓；`cargo tree -i gpui-component -d` ✓：只
  有一份 gpui-component ✓；`cargo tree -i tree-sitter` ✓：找不到了 ✓。
- 手动：主要页面都能看 ✓；规则编辑器里 ✓，类型选「规则集」✓，「匹配内容」里打几个字 ✓，
  下面就出现机器上已有的规则集名字 ✓，选中 ✓ 名字就填进去了 ✓。

## 文档

- `docs/technology/stack.md`：GPUI Kit 的版本 ✓、gpui-component ✓ 与 tree-sitter ✓ 的去留 ✓。
- `docs/decisions/0034-drop-tree-sitter-dependency.md` ✓
- `CHANGELOG.md` ✓
- `README.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/gpui-kit-0-11.md`、`docs/designs/gpui-kit-0-11.md` ✓
