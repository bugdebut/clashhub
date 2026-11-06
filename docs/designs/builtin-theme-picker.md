# 设计：内置主题选择器

> 这份设计被 [配色方案与明暗模式](color-schemes.md) 接走了。

## 概念

主题由 GPUI Kit 的主题注册表（`ThemeRegistry`）管着：内置的两个（`Default Light`、
`Default Dark`），加上 `themes/` 目录里的自定义主题。应用不再自己管配色，
只管「用哪一个」。

```text
application.yaml: theme: Default Dark
```

`theme` 的值：

| 值 | 意思 |
|---|---|
| `system` | 跟随系统的外观 |
| `light` / `dark` | 默认的亮色 / 暗色主题（以前的写法） |
| 其它 | 注册表里那个名字的主题 |

## 选择

`ApplicationSettings` 负责主题：

| 函数 | 做什么 |
|---|---|
| `theme_value` | 设置里的主题值 |
| `theme_name` | 这个值对应的名字（列表里显示的） |
| `resolve_theme` | 这个值对应的配置（`system` 没有配置） |
| `set_theme_value` | 记下新的主题并应用 |
| `apply_theme` | 按设置里的值应用 |
| `preview_theme` | 临时应用一个主题，不记下 |
| `restore_theme` | 把设置里的主题换回来 |
| `available_themes` | 注册表里的主题，列表用 |

应用一个主题分两步：把它的配置写进当前主题（`Theme::apply_config`），再按它的
明暗切换模式（`Theme::change`），窗口的外观也跟着走。

## 选择器

顶栏右上角是一个 select 组件（`component::select::Select`），条目由一个
`SearchableListDelegate` 提供：

- 第一项是「跟随系统」，后面是注册表里的每个主题；
- 每项旁边画几个色块（强调色、背景、前景、边框），就是它的配色预览；
- 悬停一项，那个主题立刻应用上去（不写配置）；移开以后换回设置里的主题。

### 预览怎么换回来

列表不一定报告「指针离开了哪一项」，所以换回来有两处：

1. 列表项的 `on_mouse_exit`；
2. 界面每一帧检查指针的位置：离预览开始的地方超过几个像素，就算离开了。

两处都调用同一个动作，把设置里的主题换回来。

## 布局

select 的根元素是撑满的，所以它外面套一个固定宽度的盒子，靠 `margin-left: auto`
停在顶栏的右边。

## 与程序配置页的关系

程序配置页里的「配色主题」下拉也列出同样的主题，两处选的是同一个设置。
