# 配色选项的悬停预览

## 目标

配色主题 select 的悬停预览跟着**高亮的选项**走：指针停在选项行的任意位置，
那一项就显示出来，而不是只有指针压在方案名字上才有效果。

## 验收标准

- 指针停在选项行的任意位置（名字、色板、行内空白），高亮的那一项立刻显示出来。
- 指针离开这一行，换回设置里的配色方案。
- 选项列表关闭时（选定、Esc、点别处），预览结束，换回设置里的配色方案。
- 选定的方案照旧写进设置并保留下来。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 原因

select 委托画出来的那一行原来按**内容宽度**排版，鼠标事件挂在它身上，于是
只有指针落在名字和色板那一小块上面时事件才到；而行的高亮是
`SearchableListItemElement` 画的，铺满整行。两者对不上，预览看起来就像
「只有停在名字上才有效」。

## 做法

| 地方 | 变化 |
|---|---|
| `src/pages/settings/application_settings.rs` | 委托里那一行占满整行宽度（`w_full`），悬停用 `on_hover` 挂在整行上 |
| `src/app.rs` | 预览状态只记方案名字：进入一行时预览，离开时还原；列表关闭时还原 |
| `src/features/application_config/mod.rs` | 不变 |

- 预览的状态放在应用里（`App::theme_preview`）：进入一行时预览那一个方案，
  离开时还原；还原只看当前预览的是不是这一项，所以指针从一行直接移到另一行
  时不会把新的一行还原掉。
- 列表关闭时（`DismissEvent`）还原：选项行没了，悬停也不会再触发，预览得
  由列表来结束。

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/pages/settings/application_settings.rs` | 选项行的宽度与悬停处理；订阅列表关闭 |
| `src/app.rs` | `ThemePreview` 只留方案名字；`preview_theme` / `restore_theme` / `restore_previewed_theme` |

## 受影响的 ID

| ID | 变化 |
|---|---|
| `page.settings` | 配色主题 select 的悬停预览范围（整行），页面与区域 ID 不变 |

## 风险

- 悬停预览会整窗重绘，方案多时略有开销。
- 预览依赖行的悬停事件；键盘操作打开列表时，悬停要等指针动一下才生效
  （GPUI 的悬停默认跟随输入方式）。
