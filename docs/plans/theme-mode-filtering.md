# 明暗模式与配色列表

## 目标

1. 深色模式只列出有暗色配色的方案，浅色模式只列出有亮色配色的方案。
2. 当前方案只有一种模式时，明暗切换按钮禁用。

## 验收标准

- 深色模式下，配色列表里的每一个方案都有暗色配色；浅色模式下都是亮色配色。
- 模式变了（明暗下拉、顶栏的明暗按钮、系统外观变化），列表跟着换，选中的方案
  仍然被选中。
- 当前方案只有一种模式时，顶栏的明暗按钮是禁用的（点它没有反应，提示当前的配色
  方案只有一种模式）；程序配置页的明暗下拉同样禁用。
- 当前方案有两种模式时，明暗按钮照旧切换，列表跟着换成另一种模式的方案。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 两个模式

有的方案只带亮色（aurora、hybrid），有的只带暗色（alduin、tokyonight……），有的
两版都有。所以要分清：

| 名字 | 是什么 |
|---|---|
| 想要的模式 | 设置（`theme-mode`）要求的模式；`system` 跟系统外观 |
| 在用的模式 | 想要的模式，但当前方案没有那一版时，用方案有的那一版 |

在用的模式决定界面：列表只列在用的模式有的方案，明暗切换也只在这个方案内部切。

## 做法

| 地方 | 变化 |
|---|---|
| `src/features/color_schemes/mod.rs` | `has(mode)`、`only_mode()`、`bundled_for(mode)` |
| `src/features/application_config/mod.rs` | `requested_mode`、`current_mode`（受方案约束）、`can_switch_mode` |
| `src/pages/settings/application_settings.rs` | 委托按模式建；模式变了就换掉委托（`set_items`） |
| `src/ui/main_menu.rs` | 明暗按钮在方案只有一种模式时禁用 |

- 委托按在用的模式建：列表里只有这个模式有的方案，色板也是这个模式的颜色。
- 模式变了以后，设置页在渲染时发现状态里的模式对不上，就用新的委托换掉旧的
  （`SelectState::set_items`），选中的方案按名字找回来。
- 明暗按钮和明暗下拉都用 `can_switch_mode` 决定要不要禁用：明暗是在当前方案内部
  切的，方案只有一种模式时就没有可切的。

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/features/color_schemes/` | 方案有没有某一版、只有哪一版、按模式取方案 |
| `src/features/application_config/mod.rs` | 想要的模式、在用的模式、能不能切 |
| `src/pages/settings/application_settings.rs` | 配色列表按模式建，模式变了重建 |
| `src/ui/main_menu.rs` | 明暗按钮的禁用状态 |

## 受影响的 ID

| ID | 变化 |
|---|---|
| `page.settings` | 配色列表只列当前模式有的方案；明暗下拉在方案只有一种模式时禁用 |
| `shell.main_menu` | 明暗按钮在方案只有一种模式时禁用 |

## 风险

- 方案只有一种模式时，用户得先选一个两种模式都有的方案，才能再切明暗；列表里
  一直有两种模式的方案，所以回得去。
- 「跟随系统」而当前方案只有一种模式时，系统外观变了也不会换模式：方案没有那一版。
