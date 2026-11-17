# 订阅关掉后，它的节点成员也自动清掉

## 规划

**目标**

订阅关掉（停用）以后，策略分组里指着它的节点的成员也自动清掉 ✓。

**验收标准**

1. 订阅关掉的那一刻，指着它节点的策略组成员就没了 ✓（数据库里也没了 ✓）。
2. 订阅开着的时候，那些成员留着 ✓。
3. 订阅被删除时也一样 ✓（它的节点没了 ✓）。
4. 订阅更新完（节点变了）也一样 ✓（指着没了的节点的成员被清掉 ✓）。
5. 程序启动时也一样 ✓（上次关掉的订阅 ✓）。
6. 只关掉的订阅算数 ✓：订阅开着、只是流量用完或者到期了 ✓，它的成员留着 ✓（它还会回来 ✓）。
7. 出口分组里手挑的节点不受影响 ✓（它们按名字选 ✓，不在了就少一个成员 ✓，内核照样起得来 ✓）。

**影响范围**

- `src/app.rs`：`node_ids_the_core_knows` ✓（内核知道的节点 ✓）、`tidy_policy_groups` ✓、
  订阅改动以后收拾一遍 ✓（关掉 ✓、删除 ✓、更新 ✓）。
- `src/features/policy_groups/mod.rs`：`existing_members` 的说法 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 成员被清掉以后不会自己回来 ✓：订阅再开回来 ✓，成员要重新挑 ✓。
- 订阅的流量用完或者到期了 ✓，成员留着 ✓（它可能还会回来 ✓）；这时运行时配置会有一条提醒
  ✓（内核不认识那个节点 ✓），但内核照常起得来 ✓（提醒不再挡着启动 ✓）。

**回退**

`node_ids_the_core_knows` 改回算所有订阅的节点 ✓，订阅改动以后不收拾 ✓。

## 设计

见 `docs/designs/subscription-off-clears-node-members.md` ✓。

## 编码

1. 「内核知道的节点」✓：只算开着（`enabled`）的订阅的节点 ✓。
2. 订阅一有改动就收拾一遍 ✓（关掉 ✓、删除 ✓、更新 ✓）。
3. 程序启动时收拾 ✓（本来就有 ✓）。

## 测试

- 单元测试：关掉的订阅的节点不算在内 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：策略组里加一个订阅的节点 ✓ → 把订阅停用 ✓ → 那个成员没了 ✓；订阅重新开回来 ✓，
  成员不自己回来 ✓（重新挑就行 ✓）。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/subscription-off-clears-node-members.md`、
  `docs/designs/subscription-off-clears-node-members.md` ✓
