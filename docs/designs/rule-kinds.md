# 设计：路由规则的类型

## 概念

mihomo 的规则有两种写法：

1. **简单形式**：`类型,内容,目标`。比如 `DOMAIN-SUFFIX,google.com,我的策略`。
2. **复杂形式**：嵌套子规则、引用规则集合、引用子规则文件。比如
   `AND,((DOMAIN,baidu.com),(NETWORK,UDP)),DIRECT`。

第一版只做了简单形式里的 13 种（ADR 0023 第 3 条）。剩下能塞进简单形式的类型
（`IP-ASN`、`SRC-IP-ASN`、`SRC-IP-CIDR`、`IP-SUFFIX`、`DOMAIN-WILDCARD`、
`IN-TYPE`、`IN-NAME`、`IN-USER`、`REMATCH-NAME`、`PROCESS-PATH` 这一族、
`DSCP` 等）也都能用同一条规则表达，所以这一次把它们都补上：类型是数据，不是逻辑，
多加一种只是多一行枚举。

复杂形式仍然不做 —— 它们要的是另一种编辑器（嵌套规则的子树编辑器、规则集合的
provider 管理、子规则的文件），混在一个下拉框和一行输入框里做不好。

## 类型

`RuleKind` 枚举，一个变体一种类型。三个属性：

```rust
impl RuleKind {
    pub const fn config_name(self) -> &'static str;  // 内核认识的名字
    pub const fn label(self) -> &'static str;        // 页面上的中文
    pub const fn value_hint(self) -> &'static str;   // 内容长什么样
    pub const fn group(self) -> RuleGroup;           // 属于哪一组
    pub const fn needs_value(self) -> bool;          // MATCH 没有内容
}
```

`ALL` 是所有类型的清单，按组排好，页面照着它渲染下拉。

## 分组与搜索

类型多了以后，一长条 31 项的下拉没人扫得动。所以类型按「匹配什么」分组，组之间
用一个标题隔开：

| 组 | 类型 |
|---|---|
| 域名 | DOMAIN / DOMAIN-SUFFIX / DOMAIN-KEYWORD / DOMAIN-WILDCARD / DOMAIN-REGEX / GEOSITE |
| IP | IP-CIDR / IP-SUFFIX / IP-ASN / GEOIP |
| 来源 IP | SRC-IP-CIDR / SRC-IP-SUFFIX / SRC-IP-ASN / SRC-GEOIP |
| 端口 | DST-PORT / SRC-PORT / IN-PORT |
| 入站 | IN-TYPE / IN-NAME / IN-USER / REMATCH-NAME |
| 进程 | PROCESS-NAME / PROCESS-NAME-WILDCARD / PROCESS-NAME-REGEX / PROCESS-PATH / PROCESS-PATH-WILDCARD / PROCESS-PATH-REGEX |
| 其它 | UID / NETWORK / DSCP / MATCH |

所以类型的顺序有讲究：**同一组的类型要挨在一起**。有一条测试守着这件事，免得
以后加类型时插错了位置。

## 选择器

用组件库的 `Select`（`gpui_component::select`），它自己带搜索框和分组列表：

- 数据是 `SearchableVec<SelectGroup<RuleKindItem>>` —— `SelectGroup` 就是带标题的
  一组，组标题由组件渲染。
- 搜索是组件的默认行为：`perform_search` 按每一项的 `matches` 过滤，组里一项都
  不匹配就整组藏起来。
- `RuleKindItem` 是页面这一层的展示项，实现 `SearchableListItem`：标题是中文名，
  值是 `RuleKind`。
- 搜索词同时比三样东西：中文名、内核认识的名字（`IP-ASN`）、组名。内核的名字
  很重要 —— 那正是规则格式里用的名字，照着文档写规则的人敲的就是它。放在
  `RuleKind::search_texts` 上，模型自己知道该怎么被搜到，页面只管拿来比。

选择器是有状态的（`Entity<SelectState<...>>`），放在编辑器的状态里。打开对话框时
用当前规则的类型定位（`delegate.position(&kind)`），用户选了就订阅
`SelectEvent::Confirm` 改类型。取消（Esc）时组件会把光标退回已选的那一项，类型
不变。

## 数据库

不用改表。类型是按内核认识的名字存进数据库的（`DOMAIN-SUFFIX` 这样的字符串），
读回来时按名字找。老数据照旧读得出来，新类型只是多几个名字。

## ASN 数据库

`IP-ASN` 和 `SRC-IP-ASN` 要用 `ASN.mmdb`。这个文件：

- 内核找不到时会自己去 GitHub 下载；
- 实测那个下载在本机**卡了 75 秒才超时失败**（GitHub 不通）；
- 而保存前的校验正是在内核读配置的时候发生的 —— 校验会跟着一起卡住。

所以文件得先在。`core_manager::geodata` 的预下载清单里加上 `ASN.mmdb`，用
jsDelivr 镜像（和其它三个 geodata 文件一样的源，实测 1.7 秒下完 9 MB）。同时把
`default.yaml` 里的 `geox-url.asn` 也换成这个镜像：内核自己下载时用的是
`geox-url.asn`，指着 GitHub 就会卡住。

镜像文件和内核自己下的那份 sha256 一致，所以换源不影响内容。

## 校验

类型是内核认识的名字，内核才认。新加的类型必须让内核验一遍，所以有一条测试把
每种类型都做成一条规则交给 `mihomo -t`，逐个确认内核接受。

`UID` 是例外：内核只在 Linux 上读用户 ID，在 macOS 上会报
`uid rule not support this platform`。这条测试在非 Linux 上跳过 UID；应用照旧
提供这个类型，用户选了它内核会拒绝，页面上会显示内核的原话 —— 这是内核的限制，
不是应用的错。
