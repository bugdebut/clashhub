# 计划：分流策略页的路由规则

## 目标

在「分流策略」页面里配置 mihomo 的路由规则：一条规则把某种流量匹配出来，分流到用户选的策略组。规则可以停用，也可以拖动排序。

规则格式见 <https://wiki.metacubex.one/config/rules/>，一条规则是：

```yaml
rules:
  - DOMAIN-SUFFIX,google.com,我的策略
  - GEOIP,CN,DIRECT
  - MATCH,兜底
```

规则从上到下匹配，列表顶部的优先级最高。

## 验收标准

1. 「分流策略」页面分成两个标签页：「策略组」和「路由规则」。
2. 路由规则页列出所有规则，按用户安排的顺序排列。
3. 每条规则显示：规则类型、匹配内容、目标策略组、启用状态。
4. 新建/编辑规则用对话框：规则类型下拉、匹配内容输入、目标策略组下拉。
5. 规则可以停用（停用的规则不写进运行时配置，但在页面上仍然显示，标为已停用）。
6. 规则可以拖动排序，顺序写进运行时配置的 `rules` 列表。
7. 规则保存在数据库里，重启后仍在。
8. 运行时配置的 `rules` 列表由页面上的规则生成，顺序一致。
9. 规则保存前用改动后的内容生成一份临时的运行时配置，交给内核检验（`mihomo -t`）；内核拒绝时规则不保存，对话框里显示内核的报错（ADR 0024）。

## 涉及的 ID 与模块

| ID | 说明 |
|---|---|
| `page.policy_groups` | 新增「路由规则」标签页 |
| `page.rules` | 现有的空壳页面，暂时不动 |

新增/改动的模块：

- `src/features/routing_rules/mod.rs`：规则模型、规则类型、校验。
- `src/features/routing_rules/store.rs`：规则的读写。
- `src/features/subscription_manager/store.rs`：schema 版本 8，`routing_rules` 表。
- `src/features/runtime_config/mod.rs`：把规则写进 `rules`。
- `src/app.rs`：状态、动作、重建运行时配置。
- `src/pages/policy_groups/mod.rs`、`src/pages/policy_groups/rules.rs`：标签页与规则页。

## 规则类型

只支持不带参数的常见类型，也就是 `类型,内容,目标` 的形式：

| 类型 | 说明 |
|---|---|
| DOMAIN | 完整域名 |
| DOMAIN-SUFFIX | 域名后缀 |
| DOMAIN-KEYWORD | 域名关键字 |
| DOMAIN-REGEX | 域名正则 |
| GEOSITE | GeoSite 集合 |
| IP-CIDR | IP 网段 |
| GEOIP | 国家代码 |
| DST-PORT | 目标端口 |
| SRC-PORT | 来源端口 |
| PROCESS-NAME | 进程名 |
| UID | Linux 用户 ID |
| NETWORK | tcp / udp |
| MATCH | 匹配所有请求 |

不在第一版里做的：`AND`/`OR`/`NOT`（要嵌套子规则）、`SUB-RULE`（要子规则文件）、`RULE-SET`（要规则集合 provider）、`no-resolve`/`src` 附加参数。

后来 ADR 0025 把简单形式的类型补齐到 31 种（加了 `IP-ASN`、`SRC-IP-CIDR`、`IN-TYPE`、`PROCESS-PATH` 这一族等等），并按组展示。

## 目标策略组

规则的目标是「分流策略」页上的策略组，另外还有内核自带的 `DIRECT` 和 `REJECT`。目标按名字存：策略组改名后规则会指向旧名字，所以**保存时把目标解析成策略组 id**，写运行时配置时再解析回名字。

## 风险

- **规则指向不存在的策略组**：策略组被删除后规则会指向一个内核不认的名字，内核会拒绝启动。所以删除策略组时要检查有没有规则指向它。
- **规则指向被禁用的策略组**：禁用的策略组不生成代理组，规则同样会指向不存在的名字。
- **MATCH 不是最后一条**：MATCH 匹配所有请求，放在中间会让后面的规则永远不生效。页面要提示用户把 MATCH 放在最后。
- **同名规则**：内核允许重复的规则，顺序决定谁先命中，不用去重。
- **规则指向 geosite.dat 里没有的集合**：应用看不出来，只有内核知道。规则保存前要交给内核检验（ADR 0024）。
- **规则指向内置兜底组**：兜底组不存进数据库，但它是内核知道的代理组。写运行时配置时要把它的 id 解析成名字，否则这条规则会被悄悄丢掉，内核也就检验不到它。

## 验证

- 单元测试：规则类型与内容、目标解析、校验、数据库往返、运行时配置的 `rules` 列表、指向兜底组的规则会写进配置、geosite.dat 里没有的集合会被内核拒绝。
- 手工：新建规则、停用、拖动排序，确认 `runtime.yaml` 的 `rules` 与页面一致；新建一条 `GEOSITE,55` 的规则，确认内核的报错出现在对话框里且规则没有保存。
