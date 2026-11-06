# 设计：分流策略

> 本文记录策略组本身的设计。节点分组后来改叫「出口分组」并挪进分流策略页，
> 内置的「兜底」也从策略组层移到了出口分组层；
> 最新的分层见 [出口分组合入分流策略页](exit-groups-in-policy-page.md)。

## 概念

出口分组（原来的节点分组）和策略组是两件事：

| | 出口分组 | 策略组 |
|---|---|---|
| 成员怎么来 | 条件过滤（名称/协议/订阅） | 手工挑选 |
| 成员是什么 | 一组节点 | 出口分组 或 单个节点 |
| 用途 | 把节点归类 | 决定流量怎么走 |

策略组最终成为内核的代理组（`proxy-groups`），供规则引用。

## 数据模型

```rust
PolicyGroup {
    id: String,            // 稳定标识，改名不影响编辑
    name: String,
    kind: GroupKind,       // 复用节点分组的四种策略
    params: GroupParams,   // 复用节点分组的参数
    members: Vec<PolicyMember>,
    enabled: bool,
    position: i64,
}

enum PolicyMember {
    Group { id: String },  // 节点分组的 id
    Node  { id: String },  // 节点的 id
}
```

成员按 id 存，不按名字存。改名、改前缀都不会让成员失效。

## 数据库

schema 版本 7，新增两张表（`src/features/subscription_manager/store.rs`）：

```sql
CREATE TABLE policy_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'select',
    params TEXT NOT NULL DEFAULT '{}',
    enabled INTEGER NOT NULL DEFAULT 1,
    position INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE policy_group_members (
    group_id TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL,     -- 'group' 或 'node'
    reference TEXT NOT NULL,
    PRIMARY KEY (group_id, position)
);
```

`position` 保存成员挑选的顺序。`policy_groups.position` 保存策略组在列表中的顺序。

`src/features/policy_groups/store.rs` 负责行与模型的互转，跟 `node_groups/store.rs` 一样，存储层不认识模型。

## 成员展开

成员展开在 `policy_groups::MemberNames` 里做，需要两张表：

- `group_proxies`：节点分组 id → 它的代理组名（与分组同名）；
- `node_names`：节点 id → 内核认识的名字（带订阅前缀）。

展开规则：

1. 按挑选顺序遍历成员；
2. 指向节点分组的成员贡献该分组自己的代理组名，不是分组里的节点；
3. 指向节点的成员贡献那一个节点；
4. 同一个名字只算一次；
5. 已删除的节点、或没有成为代理组的节点分组，不贡献任何成员；
6. 最后无条件追加 `DIRECT` 和 `REJECT`。

`DIRECT` 和 `REJECT` 不入库，每次展开时追加，所以它们不可能丢。

## 内置兜底出口

兜底组不存进数据库。它现在是出口分组层的内置出口：

- `id` 为 `builtin-fallback`，名字是「兜底」，类型固定是「手动选择」；
- 它的成员是全部节点 + `DIRECT` + `REJECT`；
- 它写进 `runtime.yaml` 时排在策略分组之前，因为策略分组可能选它作成员。

用户不能把策略或出口分组命名为「兜底」。

## 运行时配置

`runtime_config::build_runtime` 多接一个参数 `policies`：

1. 先按原来的方式生成出口分组的代理组，并记下每个分组对应的代理组名；
2. 再生成内置兜底出口的代理组，成员为全部节点名 + `DIRECT` + `REJECT`；
3. 最后生成策略组的代理组，成员为挑选的分组名与节点名 + `DIRECT` + `REJECT`。

内核把代理组嵌套在代理组里，所以策略组指向出口分组时不必把节点列两遍。

重名检查（跳过并警告）：内核内置项（`DIRECT`、`REJECT`、`GLOBAL` 等）、节点名、其它代理组的名字。

## 状态与动作

`App` 上新增 `policy_groups: PolicyGroupsState`：

```rust
PolicyGroupsState {
    groups: Vec<PolicyGroup>,   // 不含兜底组
    error: Option<String>,
    expanded: Vec<String>,
    drag_target: Option<usize>,
}
```

动作：

| 动作 | 作用 |
|---|---|
| `load_policy_groups` | 读数据库 |
| `save_policy_group` | 校验后写库，然后重建运行时配置 |
| `delete_policy_group` | 删库，然后重建运行时配置 |
| `set_policy_group_enabled` | 改启用状态，然后重建运行时配置 |
| `move_policy_group` | 改顺序，然后重建运行时配置 |
| `toggle_policy_group` | 展开/收起卡片 |

进入策略组页面时会一并读取节点分组和节点，因为策略组要挑它们。

## 页面

`src/pages/policy_groups/mod.rs`（页面壳）与 `src/pages/policy_groups/groups.rs`（策略组），沿用节点分组页的结构。页面还有另外两个页签：`rules.rs`（路由规则）、`exits.rs`（出口分组）和 `view.rs`（策略视图，整张分流策略的桑基图），详见 [策略视图](policy-view-tab.md)。

- 页头：标题、说明、「新建策略」按钮；
- 卡片列表：名称、策略类型、启用状态、成员概要；
- 卡片展开：成员用节点卡片展示。成员是出口分组时，卡片上写的是**分组名**，下面左边是
  这个分组当前选中的节点名，右边是那个节点的延迟（延迟标签点它照旧给那个节点测速）；
  成员是单个节点时，卡片就是那个节点。`DIRECT`/`REJECT` 用自己的颜色做标签；
- 右键菜单：编辑策略 / 禁用（启用）策略 / 删除策略；
- 拖动排序。

编辑器是对话框，结构：

1. 策略名称；
2. 策略组类型 + 对应参数；
3. 图标（图标本身 + 名字，点它打开图标选择窗口）；
4. 已选成员（逐个可移除）；
5. 添加成员：来源下拉（出口分组 / 节点）+ 搜索框 + 候选列表（每项一个「添加」按钮）。

候选列表来自打开对话框那一刻的出口分组（含内置兜底）和节点；已添加的候选显示「已添加」并禁用按钮。

## 与出口分组页签的一致性

策略组卡片和出口分组卡片保持一致的做法：都用卡片而不是手风琴，因为手风琴的标题行就是触发器，拖动排序会先触发展开（这一点记在 ADR 0020）。
