# 设计：配色方案与明暗模式

## 概念

主题来自 GPUI Kit 的主题注册表，一份主题文件（`ThemeSet`）里带着**亮色和暗色两套**
配色：

```json
{
  "name": "macOS Classic",
  "themes": [
    { "name": "macOS Classic Light", "mode": "light", "colors": { ... } },
    { "name": "macOS Classic Dark",  "mode": "dark",  "colors": { ... } }
  ]
}
```

所以应用里分两样东西：

| 名字 | 是什么 | 设置 |
|---|---|---|
| 配色方案 | 一套配色，带亮色和暗色两版 | `theme` |
| 明暗模式 | 用哪一版：跟随系统 / 浅色 / 深色 | `theme-mode` |

```text
application.yaml:
  theme: macos-classic
  theme-mode: system
```

## 配色方案的来源

GPUI Kit 的主题注册表只带两个默认主题（`Default Light` / `Default Dark`）；
它仓库里的 `themes/` 目录有一整套配色方案（adventure、alduin、catppuccin、
gruvbox、macos-classic、tokyonight……）。

这些文件**随应用一起发布**（`src/config/themes/`），编译进可执行文件，
所以第一次启动就有方案可选，默认是 `macos-classic`。

`src/features/color_schemes/` 读这些文件：

| 函数 | 做什么 |
|---|---|
| `bundled()` | 全部方案，按文件顺序 |
| `bundled_for(mode)` | 有这一版配色的方案（深色模式只列有暗色的，浅色模式只列有亮色的） |
| `find(key)` | 某个方案 |
| `ColorScheme::theme(mode)` | 方案的亮色版或暗色版 |
| `ColorScheme::has(mode)` | 方案有没有这一版 |
| `ColorScheme::only_mode()` | 方案只有一版时，那一版是哪一版 |
| `ColorScheme::preview(mode)` | 方案的配色预览（强调色、背景、前景、边框） |

## 模式

有的方案只带亮色，有的只带暗色，有的两版都有。所以要分清两个模式：

| 名字 | 是什么 |
|---|---|
| 想要的模式 | 设置（`theme-mode`）要求的模式；`system` 跟系统外观 |
| 在用的模式 | 想要的模式，但当前方案没有那一版时，就用方案有的那一版 |

在用的模式决定界面：配色列表只列**在用的模式**有的方案，明暗切换也只在这一个
方案内部切。

## 应用一个方案

1. 把方案那一版的配置写进当前主题（`Theme::apply_config`）；
2. 按它的明暗切模式（`Theme::change`）；
3. 窗口的外观也跟着走（`set_window_appearance`）。

## 旧的设置

以前 `theme` 存的是 `system` / `light` / `dark`。现在 `theme` 存方案的名字，
明暗模式是另一个设置。启动时把旧值改写过来：

| 旧的 `theme` | 新的 `theme` | 新的 `theme-mode` |
|---|---|---|
| `system` | `macos-classic` | `system` |
| `light` | `macos-classic` | `light` |
| `dark` | `macos-classic` | `dark` |

## 界面

- **程序配置页**：配色主题是一个 select，列出每个方案和它的配色预览；明暗模式是
  另一个下拉（跟随系统 / 浅色 / 深色）。
- **顶栏右上角**：还是原来的明暗按钮，它在**当前的配色方案里**切换明暗。

悬停一个方案，那个方案立刻显示出来（不写进设置），移开以后换回设置里的那个。

悬停的范围是**整个选项行**，不是只有方案名字：选项行的高亮铺满整行，预览也跟着
高亮走。做法是让 select 委托画出来的那一行占满整行宽度（`w_full`），鼠标的事件
挂在它身上；离开这一行时预览结束，选项列表关闭时预览也结束。

### 只列出当前模式有的方案

在用的模式是深色时，列表里只有带暗色配色的方案；浅色时只有带亮色配色的方案。
模式一变，列表跟着换（select 的委托换掉，选中的方案按名字找回来）。

### 只有一种模式的方案

当前的方案只有亮色或者只有暗色时，明暗就没得切：顶栏的明暗按钮变成禁用状态，
提示「当前的配色方案只有一种模式」；程序配置页的明暗下拉同样禁用。这时候在用的
模式就是这个方案有的那一版。
