# 应用预设时保留内置分组

## 规划

**为什么**

用户报告：应用「默认策略」后，策略组里的默认分组不见了；内置的「默认节点」和「漏网之鱼」不能被覆盖。

原因：`policy_presets::apply_to_store` 把策略组表整表删除再写入预设的策略组。默认策略自己不带两个内置分组
（`default_policy::groups()` 明确跳过它们），应用之后也没有人把它们补回来，所以两个内置分组从库里和界面里
一起消失。预设里若自带同 id 的分组，还会把它们覆盖掉。

**目标**

应用任何预设（内置的默认策略、导入的配置）时：

1. 两个内置分组不被删除、不被覆盖。
2. 应用后界面与运行时配置里它们都在。
3. 应用前问内核的候选配置，与写进数据库的一致。

**不做的事**

- 不改出口分组的处理：应用预设仍然整表替换出口分组（用户决定保持现状）。
- 不改预设文件格式，不改导出。
- 不改内置分组自己的维护逻辑（`ensure_default_group`）。

**验收标准**

1. `apply_to_store` 不删除两个内置分组，也不写入与它们同 id 的分组；出口分组里 id 为内置漏网之鱼的不写入。
2. 应用前问内核的候选配置包含两个内置分组（与写入一致）。
3. 应用后重新读库，`ensure_default_group` 把两个内置分组维护好。
4. 新增库级测试：库里已有两个内置分组时应用预设，它们原样保留；预设自带同 id 分组时不被覆盖。
5. `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings` 通过。

**影响面**

- `src/features/policy_presets/mod.rs`：写入规则，以及「应用后会留下哪些策略组」。
- `src/app.rs`：候选配置与应用后的状态刷新。
- 页面与区域 ID 不变，`docs/ui-map.md` 与 `ui-regions.json` 不动。

**替代方案**

- 只在应用后补建内置分组（`ensure_default_group`）：补回来的是空的，而且预设里同 id 的分组仍会覆盖它们，
  不满足「不能被覆盖」。
- 在界面层拦下：数据库仍会被写坏，运行时配置也缺分组。

**风险**

- 内置分组的成员指向被替换掉的出口分组：应用后由 `ensure_default_group` 把不存在的成员去掉，并按现有出口分组
  补齐。用户已确认接受「出口分组保持现状」，所以内置分组可能变成没有成员的空分组。
- 候选配置与写入不一致会让内核校验漏掉内置分组本身，所以两边用同一个函数算。

**回退**

还原 `apply_to_store`、`after_apply` 与 `app.rs` 的两处改动即可；没有数据迁移。

## 结果（2026-12-09，macOS arm64，rustc 1.100.1）

- `src/features/policy_presets/mod.rs`：`apply_to_store` 不删两个内置分组、不写入与它们同 id 的分组；
  新增 `is_builtin_id` 与 `after_apply`（应用后库里会留下的策略组）。
- `src/app.rs`：应用前的候选配置用 `after_apply`（含两个内置分组）；应用后 `load_policy_groups()` 重新读库，
  由 `ensure_default_group` 把内置分组维护好。
- 出口分组：按用户决定保持整表替换，没有改。
- 测试：新增 `applying_a_configuration_keeps_the_built_in_groups`；把 `is_builtin_id` 临时改成恒假时它失败
  （库里出现冒牌的两个内置分组），恢复后通过。
- 门禁：`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（682 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings` 0。
- 未运行：手动在应用里应用默认策略看策略组页（这个环境没有显示器）。
