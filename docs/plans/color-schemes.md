# 配色方案与明暗模式

## 目标

1. 程序配置里的「配色主题」改成 select 组件，选 GPUI Kit 自带的配色方案
   （<https://github.com/longbridge/gpui-kit/tree/main/themes>），默认 `macos-classic`。
2. 右上角的配色切换按钮恢复原来的样式，作用是在当前的配色方案里切换明暗模式。

## 验收标准

- 程序配置页的「配色主题」是 select，列出全部内置方案，每项带配色预览；悬停一项
  （整行，不只是方案名字）立刻显示那个方案，移开以后换回设置里的那个。
- 列表只列当前模式有的方案：深色模式只列有暗色配色的，浅色模式只列有亮色配色的。
- 当前方案只有一种模式时，顶栏的明暗按钮（和程序配置页的明暗下拉）禁用。
- 默认是 `macos-classic`。
- 右上角的按钮是原来的明暗按钮（太阳 / 月亮），在当前配色方案里切换明暗。
- 老配置里的 `theme: system / light / dark` 仍然能用，启动时改写成
  `macos-classic` 加对应的明暗模式。
- `cargo fmt --check`、`cargo check`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 文件

GPUI Kit 的主题文件（`ThemeSet`）里带着亮色和暗色两套配色：

```
src/config/themes/*.json     21 个方案，随应用发布，编译进可执行文件
```

`src/features/color_schemes/` 读它们，给出方案的名字、亮色版、暗色版和配色预览。

## 设置

```yaml
application:
  theme: macos-classic   # 配色方案的名字
  theme-mode: system     # 明暗模式：system 跟随系统 / light / dark
```

详见 [配色方案与明暗模式](../designs/color-schemes.md)。

## 受影响的 ID

| ID | 变化 |
|---|---|
| `page.settings` | 配色主题改成 select（列出内置方案，带配色预览），另加一个明暗模式的下拉 |
| `shell.main_menu` | 右上角恢复明暗切换按钮，在当前配色方案里切换 |

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/features/color_schemes/` | 新增：内置配色方案的读取、查找与预览 |
| `src/features/application_config/mod.rs` | 配色方案与明暗模式的设置、应用、预览与旧值的改写 |
| `src/pages/settings/application_settings.rs` | 配色主题的 select 与明暗模式的下拉 |
| `src/ui/main_menu.rs` | 恢复明暗切换按钮 |

## 风险

- 内置方案有 21 个，都随应用发布（约 220 KB 的 JSON）。
- 悬停预览会整窗重绘，方案多时略有开销。
- 旧值在启动时改写，改写前的那个窗口里仍按旧值解释。
