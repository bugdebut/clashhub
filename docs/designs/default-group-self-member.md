# 设计：策略组把自己加为成员时忽略它

## 组件边界

- `features::policy_groups` 是纯逻辑，不依赖界面：
  - `without_itself(group) -> Vec<PolicyMember>`：丢掉 `reference()` 等于分组自己 id 的成员。
    内置组的自引用就是 `default_member()`（它的 id 就是 `DEFAULT_GROUP_ID`），所以同一个函数对谁都对。
  - `members_for_editing(group)`：先 `without_itself`，再决定要不要把内置组放到第一位
    （内置组自己不加）。
  - `validate` 不为自引用报错：这是**忽略**，不是拒绝。
  - `MemberNames::picked`：一个成员解析出来的名字若等于分组自己的名字，就跳过。
    分组引用自己是内核拒绝的配置（`loop is detected in ProxyGroup`），不该被写出去。
    与 `runtime_config` 里已有的 `default_holds_the_fallback` 是同一类兜底。
- `App::save_policy_group`：拿到分组后先 `without_itself`，再 `validate`、再问内核、再写库。
  所以自引用成员不会进库，也不会让保存失败。

## 状态归属

不变。编辑框的状态仍是 `PolicyEditorState`（`pages/policy_groups/groups.rs`），
保存仍走 `App::save_policy_group` → `check_runtime_change` → 内核校验 → 写库 → `regenerate_runtime`。

## 数据流

1. 右键「默认节点」→「编辑策略」：`open_group_dialog` 用 `members_for_editing(&target)` 初始化成员，
   指向自己的成员不会出现。
2. 「已选成员」里每一行：只有成员是内置的「默认节点」时才没有「移除」按钮（原来按第一行判断）。
3. 点保存：`without_itself` → `validate` 通过 → 内核校验候选配置（不再自引用，通过）→ 写库 → 重建运行时配置。

## 错误与空状态

- 内置组的成员被用户全部移除：`validate` 仍报「至少需要一个成员」，行为不变。
- 只有一个自引用成员的分组：丢掉后没有成员，同样报「至少需要一个成员」。
- 其它分组：与现在一致。

## 测试策略

- `policy_groups::tests`：`without_itself`（自己被丢掉、其它组保留内置组）；`validate` 对自引用 `Ok`；
  `members_for_editing` 三种情形；`picked` 不返回自己的名字。
- `runtime_config::tests`：内置组带自引用成员时，生成的代理组成员里没有自己的名字。
- 真内核的行为已用 `mihomo.exe -t -f` 手工验证（自引用退出码 1，对照组 0），不写进自动化测试。
