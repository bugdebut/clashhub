# 设计：修复策略组测速结果在嵌套组与其他视图不显示

## 根因

1. 面板 `test_group` 只为被测组的直接成员生成记录（如 香港、台湾…），没有为被测组本身（如 默认节点）写记录；列表行显示的是“当前选中成员的延迟”，而华语媒体、海外娱乐等组当前选中「默认节点」这个组名，查不到记录就显示 `—`。
2. 主窗口 `apply_core_providers` 先调用 `apply_board_latencies()`，随后用订阅节点运行时名称白名单 `retain` 延迟表，把不属于订阅节点的策略组记录全部删掉；同时策略组表对 `MemberRow::Group` 行总是映射到所选叶子节点的延迟，不读组名自身的共享结果。

## 改动

- `features/panel/groups.rs`：新增 `group_own_record`，被测组按当前选中成员在 `/group/{group}/delay` 返回值中取延迟生成组记录；`test_group` 把成员记录与组记录一起 `board::publish` 并转发；`overlay_records` 在组没有选中成员时回退到组自身记录。
- `app.rs`：`measure_group_latency` 在结果中追加组自身记录（依据 `policy_groups.selections` 的 `now`）；`apply_core_providers` 把 `apply_board_latencies()` 移到 `retain` 之后，使延迟板中的策略组记录保留。
- `pages/policy_groups/tree_table.rs`：`delay_name_of` 与排序对组行优先使用延迟表中该组名自身的结果，否则回退到所选节点；`caps_name_of` 仍取所选叶子节点。

## 测试策略

- `a_tested_group_is_shared_with_the_groups_that_point_at_it`：测速「默认节点」后，指向它的「华语媒体」行与成员都得到 52 ms；选中成员不可达时组记录为失败；无选中成员不生成组记录。
- `the_row_of_a_group_shows_what_its_member_can_do` 追加：延迟表含组名时组行优先返回组名，能力列仍指向叶子节点。
