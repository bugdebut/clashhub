# 设计：策略组与出口分组改为左树右表

## 目标与范围

把分流策略页的**策略组**和**出口分组**两个 tab 从「可展开、可拖拽的卡片」改成「左边一棵树、右边一张表格」。

- 树只画到**分组**这一层，不画节点。
- 在树上选中一个分组，右边的表格列出它的**下一级**；末级（单个节点）由表格显示。
- 表格里可以多选出口分组，用于「添加到策略组」。

不改：路由规则 tab、策略视图 tab、页面导航、外壳区域。编辑对话框（策略组、出口分组、漏网之鱼）保持原样。

## 布局

两个 tab 各自是左右两栏：

- 左栏：固定宽 280 的树，自带竖向滚动条。
- 右栏：占满剩余宽度的 `DataTable`（虚拟滚动），表格上方只有一行关键字过滤框。
- 页面按钮都在页头（标题那一行），不进表格上方。

## 树

### 策略组 tab

根节点按 `position` 排列，内置「默认节点」永远第一，「漏网之鱼」是最后一个根节点。

- 策略组（根）
  - 成员里的出口分组（`PolicyMember::Group`，不含 `DEFAULT_GROUP_ID`）
- 「漏网之鱼」（根）：子节点是它成员里的出口分组，以及成员里的「默认节点」（一个分组层的叶子）。
- 树里不出现单个节点，也不出现 `DIRECT` / `REJECT`。

### 出口分组 tab

- 「全部分组」（根，固定第一个）：选中它时表格列出所有出口分组，批量加入在这里多选。
- 每个出口分组（根）。

### 节点 id

树的条目 id 带类型前缀，选中项靠它反查：`policy:{group_id}`、`exit:{exit_id}`、`fallback`、`exit-all`。

### 行的样子

图标（`group_icon_sized`，没有图标就留空位）+ 名称，右侧是节点数与「已禁用」标记。

### 展开与选中

- `TreeState::set_items` 会重建条目，展开状态存在 `TreeItem` 里会丢，所以换条目之前先按 id 读出哪些节点是展开的，
  再按 id 写回 `expanded(true)`；只有条目签名（id、名称、节点数、是否禁用、子节点数）变化时才 `set_items`。
- `TreeState` 只发 `TreeEvent::Expanded/Collapsed`，**不发选中事件**，所以用 `cx.observe` 订阅树实体，
  读 `selected_item()` 的 id 写进 `policy_groups.tree_selected` / `node_groups.tree_selected`，再 `cx.notify()`。
- 选中的组被删掉或不再存在：选中回落到第一个根节点。

## 表格

### 选中谁就列谁的下一级

| 选中的树节点 | 表格的行 |
|---|---|
| 策略组 | 它的成员：出口分组行、节点行，最后是 `DIRECT`、`REJECT` 两行 |
| 出口分组 | 它的节点（`node_groups::matching_nodes`） |
| 「全部分组」 | 所有出口分组 |
| 「漏网之鱼」 | 它的成员：默认节点行、出口分组行、`DIRECT`、`REJECT` |
| 没选中任何节点 | 一句提示：「在左边选一个分组」 |

行类型 `MemberRow`：`Group`（出口分组或默认节点）、`Node`、`Core`（DIRECT / REJECT）。

### 列

第一列是勾选框（只有出口分组行可勾），其余与节点页一致：名称 / 延迟 / 协议 / 订阅 / 能力
（`TableShell` + `TableColumn`，名称列固定在左侧，延迟列右对齐）。

- 节点行：五列都有值。
- 出口分组行：名称是组名，延迟是它当前所用节点的延迟，协议 / 订阅 / 能力留空。
- `DIRECT` / `REJECT` 行：只有名称。

### 动作

- 点延迟单元格：测这一个节点（`App::measure_node_speed`），测速中显示转圈。
- 点行（订阅 `TableEvent::SelectRow`）：`App::select_group_member(组名, 成员名)`，让内核切到这个成员；
  只有手动选择类会听，和现在点成员卡片一样。点行**不**下钻，下钻靠树。
- 行右键：「测试延迟」（节点行）。
- 关键字框过滤行；名称和延迟两列可排序。
- 内核当前选中的成员那一行：名称前加一个主题色圆点（`policy_groups.selections`）。
- 已删除的成员（节点或出口分组不在了）不进树也不进表格。

## 行拖拽排序

表格的行可以拖拽调顺序，用 GPUI 的 `on_drag` / `on_drop`（拖拽句柄是 `gpui_kit::AnyDrag`）挂在单元格的元素上；
表格自带的拖拽只用于表头重排和列宽，不会抢走单元格的拖拽。

- 策略组 tab 选中策略组（或「默认节点」、「漏网之鱼」）时：成员行可以拖拽（出口分组成员和节点成员都是成员），
  顺序写回成员的顺序。
- 出口分组 tab 选中「全部分组」时：出口分组行可以拖拽，顺序写回分组的位置。
- `DIRECT` / `REJECT` 行不能拖；选中某个出口分组时的节点表也不能拖（那些节点的顺序不存）。
- 只能拖到同一张表里（同一个树节点下的行）；拖到别的表里不算。
- 拖动时显示被拖的那一行的预览。

## 多选与批量加入

- 表格自带的选中只有一行；多选由委托自己管：第一列勾选框，勾选集合（出口分组 id）放在委托里，
  `TableState` 设 `select_on_modifier_click(false)`，这样带 Ctrl/Shift 的点击不会被表格自己改掉选中行。
- 切换树节点时清空勾选。
- 「添加到策略组」：有勾选就用勾选的出口分组，没有勾选就用当前选中的那一个出口分组；
  弹窗沿用 `open_add_to_policy_dialog`（多选策略组），提交走 `App::add_exits_to_policy_groups`。

## 现有功能的落点

- 卡片右键菜单搬到树节点右键（`Tree::context_menu`）：
  - 策略组：编辑策略 / 禁用·启用策略 / 上移 / 下移 / 删除策略（内置「默认节点」没有删除和移动）。
  - 出口分组：编辑出口分组 / 禁用·启用出口分组 / 上移 / 下移 / 删除出口分组。
  - 策略组之间的顺序只有这里能调（表格里没有策略组的列表）；出口分组的顺序在「全部分组」的表格里拖。
  - 上移下移复用 `App::move_policy_group(id, target)` 与 `App::move_node_group(id, target)`，target 取当前位置 ±1。
- 顶部按钮：
  - 策略组 tab：新建策略。
  - 出口分组 tab：新建出口分组、导入预置分组、添加到策略组、测试延迟（对当前选中的分组，`App::measure_group_latency`）。
- 取消：策略组与出口分组的卡片、卡片拖拽、卡片展开、成员卡片网格、卡片滑动动画、插入线、卡片上的勾选框与「测速」。
- 卡片勾选框取消，勾选改到表格第一列；状态 `node_groups.selected` 与 `toggle_exit_group_selection` /
  `clear_exit_group_selection` 保留，页头的「添加到策略组…（N）」和「取消选择」照旧读它。

## 状态与数据流

- 树：`Entity<TreeState>` 放在窗口的 keyed state（`policy-tree` / `exit-tree`）。
- 表格：`Entity<TableState<MemberDelegate>>` 放在窗口的 keyed state（`policy-member-table` / `exit-member-table`）。
- 选中项在 `App` 上（`PolicyGroupsState.tree_selected` / `NodeGroupsState.tree_selected`）；
  勾选集合沿用 `NodeGroupsState.selected`（表格的勾选框调 `App::toggle_exit_group_selection`），页头的按钮读它。
- 每帧渲染：按 `App` 的数据算树条目 → 必要时 `set_items`；按 `tree_selected` 算表格行 → `set_rows`。
- 保存分组、删除分组、切换成员等仍走现有的 `App` 方法，界面只是换了一种画法。

## 空态与错误

- 没选中树节点：表格提示「在左边选一个分组」。
- 选中的组没有成员 / 出口分组没有节点：表格显示「这个分组还没有成员」/「这个分组没有节点」。
- 内核没启动：延迟列显示上次测量的值，页头提示，沿用节点页的做法。
- 现有的错误横幅（`policy_groups.error` / `node_groups.error`）位置不变。

## 测试策略

- 纯函数单测（放在 `src/pages/policy_groups/tree_table.rs` 的 `tests` 里）：
  - 树条目：策略组树两级（默认节点第一、漏网之鱼最后、不出现节点与 `DIRECT`/`REJECT`、成员里不出现自己）；
    出口分组树（「全部分组」第一 + 各出口分组）。
  - 选中项到表格行：五种选中各得到什么行。
  - 选中项失效时回落到第一个根节点。
- 渲染测试（`src/pages/render_tests.rs`）：两个 tab 都画出树和表格；选中树节点后表格行数随之变化。
- 现有测试保持绿；`pages::draw_safety_tests` 仍然成立（画页面时不问系统）。

## 文档与登记

- `docs/ui-map.md` 的 `page.policy_groups` 一行改写：策略组与出口分组改为左树右表、树只到分组层、表格显示下一级、
  去掉卡片与拖拽、新增上移/下移、批量加入改为在表格里勾选。
- `ui-regions.json` 只有页面级登记（id / name / aliases / source），不需要改。
- `docs/architecture` 不涉及（没有新的模块边界）。
