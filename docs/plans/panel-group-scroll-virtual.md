# 策略组列表滚动条留白与虚拟滚动

## 目标

优化面板（`shell.panel`，`src/panel.rs`）策略组列表与成员列表的滚动体验：

1. 滚动条不再覆盖列表内容：滚动条独占内容右侧的固定留白列，不遮挡名称、延迟与箭头。
2. 列表改用虚拟滚动：仅渲染可见行，策略组或组成员再多也保持相同的渲染开销。
3. 保持上一轮的面板视觉：组行高度、组间分隔线、左右对齐、hover/选中样式与测速结果更新不变。

## 验收标准

- 策略组列表与成员列表使用 gpui-fast `uniform_list` 虚拟列表渲染可见范围；行高固定（组项 59px = 行 50 + 间距 4 + 分隔线 1 + 间距 4，成员项 36px = 行 32 + 间距 4），行内文本不截断高度。
- 滚动条放在列表右侧的 16px 留白列（与 gpui-base 滚动条默认轨道宽度一致），通过 `Scrollbar::vertical(handle).viewport_from_layout()` 绑定 `UniformListScrollHandle`；列表内容宽度不含该留白列，滚动条始终不覆盖内容。
- 组间分隔线仍只出现在相邻组之间（最后一项不绘制），组行/成员行的 hover、选中、点击展开、返回、测速与“切换中…”状态保持可用。
- 展开某个策略组时成员列表从顶部开始（重置成员滚动句柄到第 0 项）；返回策略组列表时保留列表滚动位置。
- 空列表、加载中、错误文本路径保持原样；`panel_height` 与定位不变。
- 新增/保留的单测通过；`scripts/check.ps1` 四项门禁实际运行并记录退出码。
- 用隔离数据目录运行调试构建，截图确认滚动条位于内容右侧不遮挡文字、列表可滚动，且组间分隔线与对齐未退化；不触碰真实宿主数据、服务、系统代理与 TUN。UI 核对截图同时覆盖浅色与深色主题（或说明未能覆盖的原因）。
- 更新 `docs/ui-map.md` 的 `shell.panel` 描述与 `CHANGELOG.md` Unreleased。

## 影响范围

- 区域 ID：`shell.panel`（不变）。
- 代码：`src/panel.rs`（`PanelView` 持有 `UniformListScrollHandle`、`groups_view`/`group_list_view`/`group_detail_view` 改为 `uniform_list` + 留白列 `Scrollbar`、行高/留白常量、`delay_style` 接受 `&mut App`、单测）。
- 文档：本计划、`docs/designs/panel-group-scroll-virtual.md`、`docs/ui-map.md`、`CHANGELOG.md`。

## 风险

- `uniform_list` 会以第一项测量行高，所有项必须严格等高：组项把“行 + 间距 + 分隔线 + 间距”整体固定为 59px，成员项固定为 36px；第一项不带分隔线但保留同高占位，避免行高不一致。
- `uniform_list` 的渲染闭包只拿到 `&mut App`（没有 `Context<PanelView>`），主题色与分组数据需要在闭包外取出/克隆 `Arc`，点击回调仍调用原有 `groups::*` 函数。
- 独立的 `Scrollbar` 需要父容器定位与正确视口：留白列使用 `.relative().w(px(16.)).h_full()`，滚动条使用 `.viewport_from_layout()`，否则会使用列表句柄视口覆盖内容。
