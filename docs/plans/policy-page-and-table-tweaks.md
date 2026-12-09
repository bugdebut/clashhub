# 策略页与表格的四项调整

## 规划

**为什么**

用户提出四点：

1. 策略组里的内置分组「默认节点」和「漏网之鱼」不能改名，也不能调整位置。
2. 树节点和表格行拖拽排序时，指示线要像 DataTable 拖拽列位置时那样。
3. DataTable 的表头全选框没有和行的选择框对齐。
4. 没有行选择功能的表格（出口分组表）不需要显示表头全选框。

**目标**

1. 两个内置分组改不了名、动不了位置：界面入口关掉，程序里也拒绝。
2. 树与行的拖拽指示线与列拖拽一致：2px、贯穿整行、贴在插入缝隙的边上、颜色用 `drag_border`，
   不再跟着指针在行内游走。
3. 表头全选框与行选择框横向对齐。
4. 表格里没有可勾选的行时，不画表头全选框。

**不做的事**

- 不改拖拽的落点规则（指针在下半行＝放在后面），只改指示线的画法。
- 不改内置分组的成员、类型、参数等其它编辑能力。
- 不改表格的列、排序、筛选。

**验收标准**

1. `can_drag`、`tree_move`、`drag_of`、`move_policy_member` 对两个内置分组一律拒绝；
   `save_policy_group` / `save_fallback_group` 拒绝改名；编辑器里名称输入框对内置分组不可改。
2. 三处指示线（成员表、路由规则表、树）都画在缝隙边上，颜色为 `drag_border`。
3. 表头全选框与行选择框的左边界相同（用测试量出来）。
4. 没有可勾选行时表头没有全选框（用测试断言）。
5. 四道门禁通过。

**影响面**

- `src/pages/policy_groups/tree_table.rs`（树、行拖拽、勾选列）
- `src/pages/policy_groups/rules.rs`（路由规则表的行拖拽）
- `src/pages/policy_groups/groups.rs`（策略编辑器）
- `src/app.rs`（保存与移动的拒绝）
- 页面与区域 ID 不变。

**风险**

- 内置分组被拒绝时页面要给出原因，而不是静默不动。

**回退**

还原上述文件的改动即可；没有数据迁移。

## 结果（2026-12-09，macOS arm64，rustc 1.100.1）

- 内置分组：`can_drag` / `tree_move` / `drag_of` / 行的 `on_drop` / `move_policy_member` 都拒绝两个内置
  分组；`save_policy_group` / `save_fallback_group` 拒绝改名；编辑器里名称输入框对内置分组禁用并说明原因。
- 指示线：`DragOver` / `TreeDragOver` 不再记指针在行内的位置；`drop_line` 画在行的上边或下边、贯穿整行、
  颜色 `drag_border`。成员表、路由规则表、树三处都改用它。
- 勾选列：行与表头用同一种居中包裹；`tickable_ids()` 为空时表头不画全选框。
- 测试：更新两条与新要求冲突的既有测试；新增渲染测试 `the_box_of_the_header_lines_up_with_the_boxes_of_the_rows`
  （去掉行的居中时它失败：表头 15px、行 7px）与 `a_table_whose_rows_cannot_be_ticked_has_no_box_for_all_of_them`。
- 门禁：`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（685 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings` 0。
- 未运行：在应用里手动拖一遍（这个环境没有显示器）。
