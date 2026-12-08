# 计划：策略组与出口分组改为左树右表

## 目标

策略组 tab 与出口分组 tab 从卡片改成「左树右表」：树只画到分组层，选中一个分组，右边表格列出它的下一级，
末级节点由表格显示；表格里可以勾选多个出口分组做批量加入。

## 验收标准

1. 策略组 tab：左边是树（默认节点第一、漏网之鱼最后、策略组→出口分组两级，树里没有节点），
   右边是表格；选中策略组列出成员（出口分组行、节点行、`DIRECT`、`REJECT`），选中出口分组列出它的节点。
2. 出口分组 tab：左边是树（「全部分组」+ 各出口分组），右边是表格；选中「全部分组」列出所有出口分组，
   选中某个出口分组列出它的节点。
3. 表格第一列是勾选框（只有出口分组行可勾），其余列与节点页一致（名称 / 延迟 / 协议 / 订阅 / 能力）；
   点延迟测该节点；点行让内核切到这个成员；行右键「测试延迟」；关键字过滤；名称和延迟可排序；当前成员行有标记。
4. 「添加到策略组」：有勾选就用勾选的出口分组，没有就用当前选中的那一个。
4b. 表格行可以拖拽排序：策略组的成员行（出口分组成员和节点成员）拖拽后写回成员顺序；「全部分组」的出口分组行
    拖拽后写回分组位置；`DIRECT` / `REJECT` 行和出口分组自己的节点表不能拖；只能拖到同一张表里。
5. 树节点右键：编辑 / 禁用·启用 / 上移 / 下移 / 删除（内置「默认节点」没有删除和移动）。
6. 顶部按钮：新建、导入预置分组、添加到策略组、测试延迟（对选中分组）。
7. 卡片、卡片拖拽、展开成员、成员卡片网格、卡片勾选框在两个 tab 里都没有了；编辑对话框照旧能用。
8. 已删除的成员不进树也不进表格。
9. 门禁全绿：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings`。

## 受影响的页面与模块

- 页面 ID：`page.policy_groups`（策略组 tab、出口分组 tab）。不涉及导航与外壳区域，`ui-regions.json` 不改。
- `src/pages/policy_groups/tree_table.rs`（新增）：树条目与表格行的纯函数、树面板、表格委托（含勾选集合）。
- `src/pages/policy_groups/groups.rs`：卡片列表换成树 + 表；树右键菜单；顶部按钮。
- `src/pages/policy_groups/exits.rs`：同上。
- `src/features/policy_groups/mod.rs`：`PolicyGroupsState` 加 `tree_selected`，去掉不再使用的 `expanded` /
  `drag_target` / `drag_index`；新增纯函数 `move_member_before`。
- `src/features/node_groups/mod.rs`：`NodeGroupsState` 加 `tree_selected`，去掉 `expanded` / `drag_target` /
  `drag_index`；`selected` 保留（表格的勾选框用它）。
- `src/app.rs`：去掉 `toggle_policy_group` / `toggle_node_group` / `node_entry` / `node_entry_by_id` /
  `policy_group_members` / `exit_group`（只有卡片用）；新增 `move_policy_member(group_id, moved, target)`、
  `set_policy_tree_selection`、`set_exit_tree_selection`。
- `src/features/policy_groups/mod.rs`：新增纯函数 `move_member(members, from, to)`（带单测），App 的方法调它。
- `src/pages/policy_groups/{identity.rs,preview.rs}` 与 `pages/components/flip_card.rs`：已确认只被这两个 tab 用
  （规则页用自己的 `rule_text` 预览，`mod.rs` 里的插入线仍被规则页用，保留），已移到回收站。
- `src/pages/components/node_card.rs`：卡片构造都删了，只留表格还在用的 `ClickAction`、`delay_text`、`soft_tag`。

## 阶段

### 1. 纯函数与状态

- 新增 `tree_table.rs`，先写 `policy_tree_items` / `exit_tree_items` / `rows_for_selection` 三个纯函数和它们的测试。
- 状态字段加上，测试确认失败后再实现。
- 出口分组的节点用 `node_groups::matching_nodes`；已删除的成员不进树也不进表格。

### 2. 共用组件

- 树面板：`TreeState` 放进窗口 keyed state，按需 `set_items`，展开集合写回，`cx.observe` 同步选中项。
- 表格委托 `MemberDelegate`：复用 `pages::components::data_table` 的 `TableShell` / `TableColumn` / `cell_text`；
  第一列勾选框（勾选集合在委托里，`select_on_modifier_click(false)`）；延迟单元格点击测速；行右键「测试延迟」；
  订阅 `TableEvent::SelectRow` 调 `App::select_group_member`；可拖的行在单元格上挂 `on_drag` / `on_drop` 调顺序。
- 渲染测试：两个 tab 都画出树与表格；选中变化后行数变化。

### 3. 策略组 tab

- `groups.rs` 的 `render` 换成左树右表；删掉卡片、拖拽、展开、成员卡片网格。
- 树节点右键菜单接 `open_group_dialog` / `set_policy_group_enabled` / `move_policy_group` / `delete_policy_group`。
- 页头保留「新建策略」。

### 4. 出口分组 tab

- `exits.rs` 的 `render` 换成左树右表；删掉卡片、卡片勾选框、卡片上的「测速」。
- 顶部按钮：新建出口分组、导入预置分组、添加到策略组（勾选优先，否则选中分组）、测试延迟（选中分组）。
- 树节点右键菜单接 `exits.rs` 自己的 `open_group_dialog` / `set_node_group_enabled` / `move_node_group` / `delete_node_group`；
  「添加到策略组」沿用 `open_add_to_policy_dialog`。

### 5. 清理与文档

- 删除不再使用的组件与状态字段（见上），跑 clippy 确认没有死代码。
- 改写 `docs/ui-map.md` 的 `page.policy_groups` 一行。
- 跑门禁；需要提交时再写 `CHANGELOG.md`（本次不提交）。

## 测试

- 先写测试确认失败，再实现（每个阶段都如此）。
- 纯函数单测：树的层级与顺序、选中项到行的映射、选中项失效的回落。
- 渲染测试：树与表格都画出来、选中后行数变化、`draw_safety_tests` 仍然成立。
- 现有 641 个测试保持绿。

## 风险

- `TreeState` 不发选中事件，靠 `observe` 同步；如果观察订阅放错地方，选中不会刷新表格——渲染测试覆盖这一点。
- 点行切换成员靠订阅 `TableEvent::SelectRow`：已确认 `row_selectable(true)` 时点行会发出这个事件
  （`on_row_left_click` → `select_row` → `emit(TableEvent::SelectRow)`）。勾选框的点击不能顺带触发切换成员。
- 多选由委托自己管：`select_on_modifier_click(false)` 之后，带 Ctrl/Shift 的点击要由勾选框处理，不能被表格改掉选中行。
- 树的展开状态要自己保存，否则每次数据变化都会把展开的节点收起来。
- 树里不再有节点行，所以树节点右键没有「测试延迟」；测速在表格里（点延迟、行右键、顶部按钮）。

## 回退

两个 tab 的 `render` 各自独立，改动集中在 `groups.rs` / `exits.rs` 与新增的 `tree_table.rs`；
要回退时把这两个 `render` 换回卡片实现、删掉 `tree_table.rs` 与新增的状态字段即可，
`App` 的保存、删除、移动、切换成员等方法都没有改。
