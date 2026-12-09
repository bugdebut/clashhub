# 设计：应用预设时保留内置分组

## 变更点

- `src/features/policy_presets/mod.rs`
  - 新增 `is_builtin_id`：`built-in-default-nodes`（默认节点）与 `builtin-fallback`（漏网之鱼）。
  - `apply_to_store`：删除策略组时跳过两个内置 id；写入策略组时跳过与内置 id 相同的分组；写入出口分组时
    跳过 id 为内置漏网之鱼的分组。规则与出口分组的替换照旧。
  - 新增 `after_apply(store, policy_groups)`：返回应用后库里会留下的策略组（不含漏网之鱼）和漏网之鱼本身，
    供应用前的校验使用。
- `src/app.rs`
  - `candidate_runtime` 的 `PolicyConfig` 分支：用 `after_apply` 的结果去问内核，漏网之鱼也取库里的。
  - `commit_runtime_change` 的 `PolicyConfig` 分支：应用后不再把内存里的策略组直接换成预设的，而是
    `load_policy_groups()` 重新读库（它会调用 `ensure_default_group` 维护两个内置分组）。

## 边界

内置分组仍由 `policy_groups` / `node_groups` 与 `app.rs` 的 `ensure_default_group` 维护；预设模块只负责
「不碰它们」。

## 数据流与状态

预设 → `resolve` → `after_apply`（校验用）→ 内核校验 → `apply_to_store`（写入）→
`load_policy_groups` + `ensure_default_group`（维护内置分组）→ `regenerate_runtime`。

## 错误与空状态

- 内核拒绝时不写库，与现在一样。
- 写入失败时只设置错误信息，与现在一样。
- 库里没有漏网之鱼时（不该出现），候选配置里就没有它；应用后 `ensure_default_group` 会补上。

## 测试策略

- `policy_presets` 的库级测试：内置分组原样保留；预设自带的同 id 分组不写入；`after_apply` 与写入一致。
- 四道门禁。
- 手动：应用默认策略后看策略组页（这个环境没有显示器，未运行）。
