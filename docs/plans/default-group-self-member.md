# 计划：策略组把自己加为成员时忽略它

## 目标

修掉「修改默认节点图标时会报错」：在策略组页右键「默认节点」→「编辑策略」，改图标后点保存，
对话框报内核的拒绝理由，保存不进去。

按要求，策略组把自己加为成员时**忽略**这个成员，不报错。

## 验收标准

1. 编辑「默认节点」时，已选成员里**没有**「默认节点 · 内置分组」这一行。
2. 编辑「默认节点」时，每个出口分组成员都能移除（原来第一行不能移除）。
3. 改图标（或任何字段）后点保存能存进去，不弹任何错误。
4. 任何策略组带着指向自己的成员时，这个成员被丢掉：编辑框里不显示、保存时不写库、
   运行时配置里不出现。
5. 其它策略组照旧：第一个成员是「默认节点」，且不能移除。
6. 门禁全绿：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings`。

## 根因（已用真内核证实）

`src/pages/policy_groups/groups.rs` 的 `open_group_dialog` 对**任何**分组都调用
`policy_groups::with_default_member`，把内置组「默认节点」塞成第一个成员——包括默认节点自己。
`save_policy_group` 对内置组不再补成员，于是这份「自己装自己」的成员被写进候选运行时配置；
`MemberNames::picked` 把 `Group{DEFAULT_GROUP_ID}` 解析成默认节点自己的代理组名，
内核校验时报 `loop is detected in ProxyGroup, please check following ProxyGroups: [默认节点]` 并拒绝。
实测：`mihomo.exe -t -f` 对自引用配置退出码 1，对照组退出码 0。

日志里看不到这条错误，是因为 `src/features/core_check` 不写日志（只在对话框里显示）。

## 受影响的页面/区域

- `page.policy-groups`（策略组页的编辑对话框），源码 `src/pages/policy_groups/groups.rs`
- 不涉及导航与 `ui-regions.json`

## 涉及的模块

- `src/features/policy_groups/mod.rs`：新增 `without_itself`（丢掉指向自己的成员）；
  `members_for_editing` 用它；`validate` **不**再为此报错；`MemberNames::picked` 不取自己的名字。
- `src/app.rs`：`save_policy_group` 在校验之前先 `without_itself`，所以库里不会存下自引用。
- `src/pages/policy_groups/groups.rs`：编辑框用 `members_for_editing`；「不能移除」按成员判断，不按第一行。

## 测试

- `policy_groups`：`without_itself`（自己被丢掉、其它组保留内置组）、`validate` 对自引用不报错、
  `members_for_editing`（内置组不装自己、其它组照旧）、`picked` 不返回自己的名字。
- `runtime_config`：内置组即使带着自引用成员，生成的代理组也不引用自己。
- 先跑测试确认失败，再实现。

## 风险

- 库里如果已经有自引用的默认节点（此前保存一直被拒，应该没有），`picked` 的兜底保证不会生成自引用配置，
  下次保存时 `without_itself` 会把它清掉。
- 一个只把自己当成员的分组，丢掉自己后没有成员了，会得到「至少需要一个成员」——这是成员不足的错，不是自引用的错。
- 不改 `PolicyEditorState::group()` 里 `enabled: true` 的行为：那是另一件事，本次不动。
