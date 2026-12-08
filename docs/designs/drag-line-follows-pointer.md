# 拖拽指示线跟随光标：设计

## 边界
- `src/pages/policy_groups/tree_table.rs`：`DragOver`、`place_of`、成员表与树。
- `src/pages/policy_groups/rules.rs`：规则表。
- `src/features/policy_groups/mod.rs`：`move_member_to`（`move_member_before` 由它取代）。
- `src/app.rs`：`move_policy_member` 多一个 `after` 参数。

## 状态
- `MemberDelegate.drag_over` / `RuleDelegate.drag_over`：`Option<DragOver>`，记行号、行内偏移（整像素）、是否下半行。
- `GroupTree.drag_over`：`Option<TreeDragOver>`，记节点 id、行内偏移、是否下半行。

## 数据流
1. `on_drag_move`：从 `DragMoveEvent` 的 `bounds` 与 `event.position` 算出偏移和上下半行。
2. 值变了才 `cx.notify()`；行里画一条绝对定位的线，`top` 是偏移。
3. `on_drop`：先读 `after`，再清空状态；落点由 `place_of(from, to, after)` 算出。

## 空状态与错误
- 树里不能拖的节点：`on_drag_move` 把指示线清掉。
- 过滤或排序生效时，表格的行本来就不能拖，指示线不会出现。

## 测试
- `place_of`：从前、从后、相邻三种情况的上下半行。
- `move_member_to`：插到之后；从前面拖来与从后面拖来；同一个成员不动。

## 第一次实现为什么不跟随（已修）

`on_drag_move` 注册的监听器在**捕获阶段**会被全部调用一遍，不管光标是否在那个元素上（gpui 的 `dispatch_mouse_event`）。所以每一行都抢着写「光标在我这里」，最后被调用的那一行赢：指示线永远落在最后一行，行内偏移被夹到 0。

修法：`pointer_is_over(bounds, position)` 先判断光标是否在这一行里；只有光标所在的行更新指示线，光标离开的那一行把自己的线撤掉。树里不能拖的节点也只在光标真的移到它上面时才清线。
