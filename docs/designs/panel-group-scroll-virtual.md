# 策略组列表滚动条留白与虚拟滚动设计

## 1. 现状

`panel.rs` 的 `group_list_view` 与 `group_detail_view` 用普通 `div().overflow_y_scrollbar()` 撑出全部行。gpui-component 的 `Scrollable` 把滚动条叠在滚动区域右边缘，长名称/延迟会落在滚动条下方；同时行数多时每帧都会创建全部行元素。

## 2. 虚拟列表

gpui-fast（gpui-kit 1.1.0 的 `gpui_kit::*` 导出）提供 `uniform_list(id, item_count, render_range)`：只渲染可见范围，要求所有项等高并以内置 `overflow.y = Scroll` 自行滚动，支持 `.track_scroll(&UniformListScrollHandle)`。面板用到的两个列表都能做成等高项：

- 组项：行内容高 50px（`py_1p5` 6+6 + `text_sm` 行高 20 + `gap` 2 + `text_xs` 行高 16）；把原有“行间 4px 间距 + 1px 分隔线 + 4px 间距”放进每一项，项高 `GROUP_ITEM_HEIGHT = 59.0`。项结构：`div().h(59).flex().flex_col()` → 行（`h(50)`）→ 4px 间隔 → 1px 线（仅非末项着 `theme.border` 色，末项保留 1px 透明占位）→ 4px 间隔。首行从列表顶部开始，与标题对齐。
- 成员项：行内容高 32px（`py_1p5` 12 + `text_sm` 行高 20）+ 行间 4px；`MEMBER_ITEM_HEIGHT = 36.0`，行本身 `h(32)`，下方 4px 间隔（末项同样保留，作为底部呼吸空间）。
- 行内保留原有 `.id(...)`、hover/选中背景、圆角、`on_click`、延迟文字/颜色与“切换中…”/✓ 显示；移除行上冗余的 `.py_1p5()`（改由固定高度与 `items_center` 居中）。

## 3. 滚动条留白

- 常量 `SCROLLBAR_GUTTER = 16.0`，等于 gpui-base `Scrollbar` 的默认轨道宽（`WIDTH = 4*2+8`）。
- 新增私有辅助 `list_with_scrollbar(list, handle, scrollbar_id)`（或两个视图内联同样结构）：
  ```
  div().flex().flex_1().min_h_0().w_full()
    .child(list.flex_1().min_w_0().h_full())      // uniform_list + track_scroll
    .child(
      div().relative().w(px(SCROLLBAR_GUTTER)).h_full().flex_shrink_0()
        .child(Scrollbar::vertical(handle).id(...).viewport_from_layout())
    )
  ```
- `Scrollbar` 的 `request_layout` 是 `position: absolute; size: 100%`，放在 `.relative()` 的留白列内即占满留白列；`viewport_from_layout()` 让滚动条视口等于留白列布局框，而不是列表内容框，因此滚动条始终画在留白列中，不覆盖内容。轨道宽 16px，滑块宽 8px、内缩 4px，恰好落在留白列内。滚动与拖拽通过 `UniformListScrollHandle` 的 `ScrollbarHandle` 实现（gpui-base 已实现）驱动虚拟列表偏移。
- 列表不溢出时仍保留 16px 留白列，宽度固定，不随滚动状态跳动；列表内容区仍与上方内容列对齐。

## 4. 状态与滚动句柄

- `PanelView` 新增 `group_scroll: UniformListScrollHandle` 与 `member_scroll: UniformListScrollHandle`，`new()` 里用 `UniformListScrollHandle::new()` 初始化；`render` 把引用传给 `groups_view` → `group_list_view`/`group_detail_view`。
- 点击组行展开时，对 `member_scroll` 调用 `scroll_to_item(0, ScrollStrategy::Top)`，再 `groups::expand`；`UniformList` 下一帧消费延迟滚动，成员列表从顶部开始。返回列表时 `group_scroll` 保留上次滚动位置；重新打开面板会创建新的 `PanelView`，句柄归零。
- `groups_view` 通过 `state.groups.iter().position(|g| g.name == name)` 得到展开组下标，`group_detail_view` 接收 `Arc<Vec<PanelGroup>>`（`state.groups.clone()`）与下标，避免每帧克隆成员列表；`uniform_list` 闭包捕获 `Arc`、下标、图标大小/主题色（`border`、`muted_foreground`、`accent`、`danger`、`primary`、`foreground`、`radius` 均从 `cx.theme()` 取，`&mut App` 实现 `ActiveTheme`）。
- `delay_style(delay, cx)` 的 `cx` 改为 `&mut App`（内部只用主题色），组/成员闭包内可直接调用。
- 错误提示与空状态仍在虚拟列表外，加载/空文案不变。

## 5. 测试与验证

- 新增单测：`group_item_height = group_row_height + 2 * list_gap + divider`、`member_item_height = member_row_height + list_gap`，并断言 `scrollbar_gutter >= 16.0`（滚动条轨道默认宽）；现有面板定位/高度单测继续通过。
- 运行 `scripts/check.ps1`：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings` 并记录真实退出码。
- 隔离 APPDATA 下启动调试构建（沿用 `.tools/verify/appdata` 与隔离 mihomo 管道），从浮窗右键打开面板：截图确认列表滚动条在右侧留白列、不遮挡名称/延迟/箭头；滚动或展开有多个成员的策略组，截图确认虚拟列表渲染、行高与分隔线正常；浅色、深色各核对一次（尽量）。验证后停止隔离进程并确认真实宿主/服务/代理注册表未被改动。
