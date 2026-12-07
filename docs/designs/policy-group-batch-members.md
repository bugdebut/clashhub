# 设计：策略组批量加成员

## 模型（`src/features/policy_groups/mod.rs`）

- `add_members(members, added) -> Vec<PolicyMember>`：把 `added` 里还没在 `members` 里的接在后面，顺序不变。
- `all_exit_members(exit_ids) -> Vec<PolicyMember>`：每个出口分组一个成员。
- `with_every_exit_group(groups, exit_ids) -> Vec<PolicyGroup>`：给每个策略组补上所有出口分组，
  返回**改过的组**（没改的不返回，所以第二次跑什么都不做）。内置的「默认节点」自己就装着出口分组，不动它。

## 状态

- `NodeGroupsState` 加 `selected: Vec<String>`：出口分组页勾选的分组。
- 策略组编辑框的 `PolicyEditorState` 加 `selected: Vec<PolicyMember>`：候选里勾选的成员。

## 什么时候写数据库

- **启动时**：`App::ensure_default_group` 里本来就有一遍清理（去掉没了的成员、保证内置组在最前），
  现在顺手把出口分组补齐；改过的组逐个 `policy_groups::store::save`。
- **出口分组页的批量加入**：`App::add_exits_to_policy_groups(exit_ids, group_ids, cx)`，
  改过的组逐个保存，然后 `regenerate_runtime`。不先问内核：加成员不会让内核拒绝一个组。

## 界面

- 策略组编辑框（`pages/policy_groups/groups.rs`）：候选行前面加勾选框（已添加的成员不能勾）；
  候选列表上方加「添加所选（N）」，点了把勾选的加进成员并清空勾选。单个「添加」按钮照旧。
- 出口分组页（`pages/policy_groups/exits.rs`）：卡片头部加勾选框；页头加「添加到策略组…」
  （没勾选时禁用）；弹窗里列出策略组（内置的默认节点除外）并可多选，点「添加」后一起加。

## 测试

- `add_members`：不重复、保序。
- `with_every_exit_group`：内置组不动；其它组补齐；再跑一次没有组变化。
- `the_page_draws_nothing_that_asks_the_system` 之外不新增界面测试：勾选与弹窗走的是已有的状态。
