# 面板双 tab（简报 / 内核设置）与移除菜单栏面板开关设计

## 1. 面板结构（src/panel.rs）

- 固定窗口高度 `PANEL_HEIGHT = 618.0`（与改版前一致），宽度 `WIDTH = 336.0` 不变；`panel_bounds` / `panel_height()` 不再依赖数据项。
- 新增 `PanelTab`：`Brief`（标签“简报”）与 `Core`（标签“内核设置”），`ALL` 按此顺序，`index()` / `from_index()` 与 `Default = Brief`。
- `PanelView` 新增 `tab: PanelTab`（新打开面板默认“简报”）。
- 根布局：`h_full w_full flex flex_col gap(GAP_BETWEEN) px(PADDING) py(PADDING)`，子项依次为：
  1. tab 栏：`div().px(SECTION_PADDING).w_full()` 内 `TabBar::new("panel-tabs").underline().small().selected_index(tab.index())`，两个 `Tab::new().label(标签)`；`on_click` 用 `cx.entity()` 捕获的视图句柄更新 `view.tab` 并 `cx.notify()`。tab 栏容器高度 `TAB_BAR_HEIGHT = 32.0`，底部 1px `theme.border` 基线。
  2. 当前 tab 内容：
     - `Brief`：`brief_view` 渲染 `report_view`、`traffic_view`、`memory_view`，块间 1px `section_divider`，外层 `gap(GAP_BETWEEN)`、`px(SECTION_PADDING)`、`flex_shrink_0`；高度 `BRIEF_HEIGHT = REPORT_HEIGHT + TRAFFIC_HEIGHT + MEMORY_HEIGHT + DIVIDER_HEIGHT * 2 + GAP_BETWEEN * 4 = 188`。
     - `Core`：`controls_view`（高度 `CONTROLS_HEIGHT = 120`，行为不变）外包 `px(SECTION_PADDING)` 与 `flex_shrink_0`。
  3. 1px `section_divider`。
  4. 策略组区域：外层 `px(SECTION_PADDING).flex().flex_col().flex_1().min_h_0().w_full()`，`groups_view` 根节点 `flex_1().min_h_0()`，占满剩余高度（不再使用 `GROUPS_HEIGHT` 固定高度；从 `features/panel/groups.rs` 移除该常量）。根容器与列表链上每层都带 `min_h_0`，保证 `uniform_list` 在剩余高度内虚拟滚动。
- 可用高度：固定占用 = `PADDING*2 + TAB_BAR_HEIGHT + GAP_BETWEEN*3 + DIVIDER_HEIGHT = 89`；简报 tab 策略组高度 `618 - 89 - 188 = 341`，内核设置 tab `618 - 89 - 120 = 409`，均显著大于改版前固定 `244`。
- 简报三项固定显示，不再读取 `panel-items`；`item_height` / `item_view` 与 `PanelItem` 依赖移除。

## 2. 移除菜单栏面板开关

- `src/pages/settings/application_settings.rs`：删除“菜单栏面板”表单项与 `panel_items_field`，去掉不再使用的 `crate::features::panel` 导入。
- `src/features/panel/mod.rs`：删除 `PanelItem`、`ALL`、`enabled_items`、`set_item_enabled` 及相关单测；保留 `set_visible`、`notify` 与可见性全局状态。
- `src/features/application_config/mod.rs`：删除 `panel_items` 与 `set_panel_items` 读写方法。
- `src/config/default.yaml`：删除 `panel-items` 配置项及注释。旧用户配置中若仍带有 `panel-items`，配置加载按已有键读取方式忽略未知键，不影响启动。

## 3. 测试与验证

- `panel.rs` 单测：
  - `PanelTab::ALL` 顺序与标签为“简报”“内核设置”，`index/from_index` 互逆，默认选中简报；
  - `BRIEF_HEIGHT` 等于三项高度 + 两条分隔线 + 四个间距；
  - 依据 `PANEL_HEIGHT` 计算两个 tab 下策略组高度，均大于改版前 `244` 且内核设置 tab 更高；
  - 原有定位与列表行高/滚动条留白测试保留。
- `scripts/check.ps1` 四道门禁。
- 隔离数据目录运行（独立 mihomo 管道，不触碰真实宿主）：
  - 浮窗或托盘触发打开面板，截图浅色“简报”与“内核设置”两个 tab；
  - 点击切换 tab 并验证内核设置 tab 控件正常显示，策略组列表可滚动且行数增多；
  - 切换深色主题后同样截取两个 tab；
  - 打开程序设置页确认“菜单栏面板”及三个开关已消失；
  - 截图保存到工作树 `.tools/`。
