# 设计：路由规则

## 位置

规则配置放在「分流策略」页面里，因为它要选目标策略组。页面分成两个标签页：

- **策略组**：现有的内容（策略组卡片 + 内置兜底组）。
- **路由规则**：规则的列表。

用标签页而不是两个页面，因为规则和策略组是同一件事的两半：策略组决定「有哪些出口」，规则决定「什么流量走哪个出口」。

## 数据模型

```rust
pub struct RoutingRule {
    pub id: String,
    pub kind: RuleKind,     // DOMAIN / GEOSITE / MATCH ...
    pub value: String,      // 匹配内容；MATCH 没有内容
    pub target: String,     // 策略组 id，或 DIRECT / REJECT
    pub enabled: bool,
    pub position: i64,
}
```

目标存策略组的 **id**，不存名字：策略组改名后，规则自动跟着走，不会有指向旧名字的规则。

`RuleKind` 是枚举，带三个属性：

```rust
impl RuleKind {
    pub const fn config_name(self) -> &'static str;  // 内核认识的名字
    pub const fn label(self) -> &'static str;        // 页面上的中文
    pub const fn needs_value(self) -> bool;          // MATCH 没有内容
}
```

## 规则类型

只做 `类型,内容,目标` 的简单形式。`AND`/`OR`/`NOT` 要嵌套子规则，`SUB-RULE` 要子规则文件，`RULE-SET` 要规则集合 provider，`no-resolve` 和 `src` 是附加参数 —— 这些都在第一版之外。

选的类型覆盖日常够用的一批：域名类（DOMAIN、DOMAIN-SUFFIX、DOMAIN-KEYWORD、DOMAIN-REGEX、GEOSITE）、IP 类（IP-CIDR、GEOIP）、端口类（DST-PORT、SRC-PORT）、进程与其它（PROCESS-NAME、UID、NETWORK、MATCH）。

## 数据库

schema 版本 8，新增一张表：

```sql
CREATE TABLE routing_rules (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    value TEXT NOT NULL DEFAULT '',
    target TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    position INTEGER NOT NULL DEFAULT 0
);
```

`position` 保存规则在列表中的顺序，也就是匹配的优先级。

`src/features/routing_rules/store.rs` 负责行与模型的互转，跟 `policy_groups/store.rs` 一样。

## 运行时配置

`runtime_config::build_runtime` 多接一个参数 `rules`：

```yaml
rules:
  - DOMAIN-SUFFIX,google.com,我的策略
  - GEOIP,CN,DIRECT
  - MATCH,兜底
```

规则按 `position` 排好序，停用的规则不写进去。

目标要解析成内核认识的名字：

- `DIRECT` / `REJECT` 是内核自带的，直接用；
- 策略组 id 解析成策略组的名字；
- 内置兜底组的 id（`builtin-fallback`）解析成「兜底」。它不存进数据库，但它是内核知道的代理组，所以规则可以指向它。

解析不出来的目标（策略组被删了）跳过这条规则并给出警告：内核遇到不存在的目标会拒绝启动。

`rules` 只在有规则时写入，没有规则时不动用户在 Mihomo 配置页里手写的 `rules`。

## 保存前交给内核校验

规则和代理组一样会让运行时配置失效（`GEOSITE,55` 这种 geosite.dat 里没有的集合只有内核知道），所以规则保存前也走内核校验（ADR 0024）：先生成「改动后」的那份配置，交给 `mihomo -t`，内核拒绝就不保存，对话框里显示内核的原话。

这条路上有一个坑：兜底组的 id 不在数据库里，如果解析时只认数据库里的策略组，指向兜底组的规则会被悄悄丢掉，内核就看不见它，校验会形同虚设（规则看着保存成功了，运行时配置里却根本没有它）。所以解析兜底组时要把内置组的 id 一并算进去。

## 状态与动作

`App` 上新增 `routing_rules: RoutingRulesState`：

```rust
RoutingRulesState {
    rules: Vec<RoutingRule>,
    error: Option<String>,
    drag_target: Option<usize>,
}
```

动作：

| 动作 | 作用 |
|---|---|
| `load_routing_rules` | 读数据库 |
| `save_routing_rule` | 校验后交给内核检验，通过了才写库，然后重建运行时配置 |
| `delete_routing_rule` | 删库，然后重建运行时配置 |
| `set_routing_rule_enabled` | 改启用状态，然后重建运行时配置 |
| `move_routing_rule` | 改顺序，然后重建运行时配置 |

## 页面

「分流策略」页面加一个标签栏：

- 「策略组」：现有内容。
- 「路由规则」：规则的列表 + 「新建规则」按钮。

规则列表用卡片，跟策略组卡片一样：

- 每张卡片：规则类型标签、匹配内容、箭头、目标策略组、启用状态标签；
- 拖动排序；
- 右键菜单：编辑规则 / 停用（启用）规则 / 删除规则。

编辑器是对话框：

1. 规则类型下拉；
2. 匹配内容输入（MATCH 时不显示）；
3. 目标下拉：策略组列表 + 内置兜底 + DIRECT + REJECT。

## 与策略组的依赖

规则的目标是策略组，所以：

- 进入页面时两个列表一起读；
- 删除策略组前检查有没有规则指向它，有就拒绝并说明是哪条规则；
- 停用策略组前同样检查。

这样运行时配置里不会出现指向不存在代理组的目标。
