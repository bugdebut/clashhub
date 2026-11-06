# 设计：保存前用内核校验运行时配置

## 概念

节点分组和分流策略都会变成内核的代理组（proxy-group），路由规则会变成内核的 `rules`。名字重了、成员空了、名字和某个节点撞了、规则引用了 geosite.dat 里没有的集合，内核在启动时才报错，用户看到的是「内核起不来」，而不是「这个名字不能用」。

所以：保存之前先用改动后的内容生成一份运行时配置，交给 mihomo 自己检验（`mihomo -t`）。内核说不行，就不保存，并把它的原话给用户看。

## 三块

### 1. 生成「改动后」的运行时配置

现在的 `runtime_config::regenerate` 从数据库读出所有东西，生成 `runtime.yaml`。校验需要的是同样的东西，但**带着尚未保存的改动**。

所以把「读数据库」和「生成配置」分开：

```rust
/// The runtime configuration, before it is written anywhere.
pub struct RuntimeConfig {
    pub value: Value,
    pub warnings: Vec<String>,
}

/// The pieces the runtime configuration is built from.
pub struct RuntimeInputs {
    pub profiles: Vec<ProfileSource>,
    pub groups: Vec<NodeGroup>,
    pub policies: Vec<PolicyGroup>,
    pub rules: Vec<RoutingRule>,
}

/// Reads the inputs from the database.
pub fn read_inputs(store: &SubscriptionStore) -> Result<RuntimeInputs, String>;

/// Builds the configuration from the inputs.
pub fn build(inputs: &RuntimeInputs, custom: &Value, health_check: &ProviderHealthCheck) -> RuntimeConfig;
```

于是校验的流程是：

1. `read_inputs(store)` 读出当前的状态；
2. 把待保存的分组替换进去（按 id 找到就替换，找不到就加上）；
3. `build(...)` 生成配置。

正式的保存流程复用同样的 `read_inputs` + `build`，只是多了一步「写文件」。

### 2. 检验

新建 `features/core_check`：

```rust
/// Asks the core whether it accepts a runtime configuration.
///
/// The configuration is written to a temporary file in the application data
/// directory and checked with `mihomo -t`. The reason the core gives is
/// returned as the error.
pub fn check(value: &Value) -> Result<(), String>;
```

要点：

- **临时文件放在应用数据目录里**，和正式的 `runtime.yaml` 同目录。这样配置里的相对路径（geoip 数据之类）解析一致，检验的就是真正会跑起来的那份配置。
- **文件名固定**（`runtime.check.yaml`），每次检验前覆盖。这样不会有无穷多个临时文件。
- **内核的输出要提取原因**。mihomo 的输出长这样：

  ```
  time="..." level=error msg="ProxyGroup 香港: duplicate group name"
  ```

  时间戳和 `level=error` 对用户没有意义，只留下 `msg=` 后面的内容。多条错误用「；」连起来。
- **内核没装就跳过**。没有内核就没有可检验的对象，保存照旧进行。

### 3. 保存流程

现在 `App::save_node_group` 是同步的：校验 → 写数据库 → 重建配置 → 返回。

改成：

```
App::save_node_group(group, cx)
  → 内存校验（不变）
  → 生成改动后的配置 + 写临时文件（同步，很快）
  → 后台线程跑 mihomo -t
  → 回到界面线程：
      通过 → 写数据库 → 重建 runtime.yaml → 关闭对话框
      失败 → 错误留在对话框里，不保存
```

对话框的保存按钮因此需要一个「正在校验」的状态，校验期间禁用按钮并显示提示。

状态放在 `NodeGroupsState` / `PolicyGroupsState` 里：

```rust
/// Whether the core is checking a change.
pub checking: bool,
```

校验的结果通过 `App` 的状态回到对话框：对话框本来就从 `App` 读状态（`app.policy_groups.error`），所以把错误放进 `App` 的状态里即可。

### 4. 三种改动，同一条校验

改动分成三类：节点分组、分流策略、路由规则。三类都会让运行时配置失效，所以走同一条路：

```rust
/// A change to the runtime configuration that the core has to accept first.
enum RuntimeChange {
    NodeGroup { group: NodeGroup, groups: Vec<NodeGroup> },
    PolicyGroup { group: PolicyGroup, policies: Vec<PolicyGroup> },
    RoutingRule { rule: RoutingRule, rules: Vec<RoutingRule> },
}
```

每个变体带着「改动之后」的那一份数据。`candidate_runtime` 按变体决定替换哪一块，其余的照旧从数据库读。

失败时，错误要落在改动所属的那一页（`node_groups.error` / `policy_groups.error` / `routing_rules.error`），所以对话框读的是自己那一份。

## 为什么校验的是「改动后」的配置

校验整个配置而不是只校验这一个分组，有两个好处：

1. 报错的原因通常不在这个分组本身。一个新分组叫「香港」，而已经有一个叫「香港」了 —— 只看这个分组看不出问题，看整个配置才知道内核会抱怨 `duplicate group name`。
2. 规则会引用策略组。改了策略组的名字，规则可能就指向了一个不存在的代理组 —— 这也只有看整个配置才发现得了。

## 失败时给用户什么

内核的原话。例如：

- `ProxyGroup 香港: duplicate group name`（名字重了）
- `proxy group[0]: 空组: `use` or `proxies` missing`（成员空了）
- `rules[0] [DOMAIN-SUFFIX,google.com,不存在的组] error: proxy [不存在的组] not found`（规则指向了不存在的组）
- `rules[0] [GEOSITE,55,兜底] error: load GeoSite data error, … list 55 not found in geosite.dat`（规则引用了 geosite.dat 里没有的集合）

前缀说明这是内核的校验结果，用户能明白这是内核在拒绝，而不是应用自己拦下的。
