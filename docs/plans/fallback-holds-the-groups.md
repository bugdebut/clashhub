# 漏网之鱼兜住出口分组和默认节点

## 规划

**目标**

让运行时配置长成下面这样（流量从左到右）：

```
入站 → 路由规则 → 策略分组 → 出站
                 → 默认节点 → 出站
                 → DIRECT / REJECT → 出站
                 → 漏网之鱼 → 出站
```

每一层的成员：

| 组 | 成员 |
| --- | --- |
| 策略分组 | `DIRECT`、`REJECT`、出口分组、默认节点 |
| 默认节点（内置） | `DIRECT`、`REJECT`、出口分组 |
| 漏网之鱼（内置） | `DIRECT`、`REJECT`、默认节点、出口分组 |

**验收标准**

1. 运行时配置里的「漏网之鱼」装着默认节点和所有的出口分组 ✓，还有 `DIRECT` 和 `REJECT` ✓。
2. 「默认节点」装着所有的出口分组 ✓，还有 `DIRECT` 和 `REJECT` ✓。
3. 每个策略分组装着「默认节点」✓（第一个成员 ✓）、它自己挑的出口分组和节点 ✓，还有
   `DIRECT` 和 `REJECT` ✓。
4. 路由规则可以指着默认节点 ✓（它是一个策略组 ✓），也可以指着漏网之鱼 ✓。
5. 内核认得这份配置 ✓（内核能启动 ✓）。
6. 漏网之鱼不会指着自己 ✓（内核拒绝一个转回自己的组 ✓），所以默认节点里即使挑了漏网之鱼也
   不会转圈 ✓。
7. 页面上说得清楚 ✓：漏网之鱼的卡片写着它兜住什么 ✓，展开看得见它的成员 ✓；策略视图里
   默认节点画在出口那一列 ✓（它是别的策略组的成员 ✓）。

**影响范围**

- `src/features/runtime_config/mod.rs`：`build_fallback_exit` ✓、策略组的名字先算出来 ✓、
  `build_policy_groups` ✓。
- `src/pages/policy_groups/groups.rs`：漏网之鱼的卡片 ✓、成员的标签 ✓。
- `src/pages/policy_groups/view.rs`：策略视图里默认节点 ✓。
- 页面 ID、区域 ID 没改 ✓。

**风险**

- 漏网之鱼不再兜住全部节点 ✓：没命中规则的流量改走出口分组 ✓（或者 `DIRECT` ✓）。
- 兜底组指着一个组 ✓，所以内核的组是套着的 ✓：组里套组 ✓，内核认得 ✓（别的组早就是这么
  套的 ✓）。
- 转圈 ✓：漏网之鱼 → 默认节点 → 漏网之鱼 ✗ → 挑了的时候把默认节点从漏网之鱼里拿掉 ✓。

**回退**

`build_fallback_exit` 改回兜住全部节点 ✓。

## 设计

见 `docs/designs/fallback-holds-the-groups.md` ✓。

## 编码

1. 兜底组的成员 ✓：默认节点 ✓、出口分组 ✓、`DIRECT` 和 `REJECT` ✓。
2. 策略组的名字先算出来 ✓（兜底组要知道默认节点叫什么 ✓）。
3. 转圈 ✓：默认节点里挑了兜底组 ✓，兜底组就不指它 ✓。
4. 页面 ✓：卡片 ✓、展开的成员 ✓、策略视图 ✓。

## 测试

- 单元测试：三层的成员 ✓；兜底组不指自己 ✓；默认节点画在出口列 ✓。
- `cargo fmt --check` ✓
- `cargo check --all-targets` ✓
- `cargo test` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓
- 手动：runtime.yaml 里的三个组 ✓；内核启动 ✓；漏网之鱼的卡片 ✓。

## 文档

- `CHANGELOG.md` ✓
- `docs/ui-map.md` ✓
- `docs/plans/fallback-holds-the-groups.md`、`docs/designs/fallback-holds-the-groups.md` ✓
