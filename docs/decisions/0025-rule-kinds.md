# 0025：补齐路由规则的类型

## 背景

路由规则页面的规则类型下拉只有 13 种（ADR 0023 第 3 条当时挑的）：DOMAIN、
DOMAIN-SUFFIX、DOMAIN-KEYWORD、DOMAIN-REGEX、GEOSITE、IP-CIDR、GEOIP、
DST-PORT、SRC-PORT、PROCESS-NAME、UID、NETWORK、MATCH。

mihomo 支持的简单形式规则远不止这些：`IP-ASN`、`SRC-IP-ASN`、`SRC-IP-CIDR`、
`SRC-GEOIP`、`IP-SUFFIX`、`SRC-IP-SUFFIX`、`DOMAIN-WILDCARD`、`IN-PORT`、
`IN-TYPE`、`IN-NAME`、`IN-USER`、`REMATCH-NAME`、`PROCESS-NAME-WILDCARD`、
`PROCESS-NAME-REGEX`、`PROCESS-PATH`、`PROCESS-PATH-WILDCARD`、
`PROCESS-PATH-REGEX`、`DSCP`。用户要在界面里配这些规则，现在只能去手写
Mihomo 配置。

需求：把 mihomo 的规则类型补齐。

## 决策

1. **凡是「类型,内容,目标」形式的类型都做**。mihomo 的规则分两种写法：简单形式
   和嵌套形式（`AND`/`OR`/`NOT`、`SUB-RULE`、`RULE-SET`）。简单形式的类型在应用
   里是一行枚举，加一种就是加一种，不会带来新的界面概念，所以全部做。

2. **嵌套形式仍然不做**。`AND`/`OR`/`NOT` 要嵌套子规则（另一种编辑器），
   `SUB-RULE` 要子规则文件，`RULE-SET` 要规则集合 provider（另一套管理界面）。
   把它们塞进「一行输入 + 一个下拉」里做不好。等有需要时单独做。

3. **类型按组展示，并且能搜索**。类型有 31 种了，一长条列表没人扫得动。所以按
   「匹配什么」分成七组（域名 / IP / 来源 IP / 端口 / 入站 / 进程 / 其它），组之间
   用标题隔开，同一组的类型在清单里必须挨着 —— 有测试守着，加类型时插错位置会被
   测出来。

   选类型用组件库的 `Select`（它自带搜索框和分组列表），不是自己拼一个下拉。
   搜索同时认三样：中文名、内核认识的名字、组名。内核的名字最重要 —— 那正是规则
   格式里用的名字，照着文档写规则的人敲的就是它。

4. **类型是内核认识的名字，存进数据库的就是这个名字**。所以加类型不用改表，
   老数据照旧读得出来，规则在应用和内核之间不用翻译。

5. **每种类型都要让内核验一遍**。类型名字拼错了、或者内核根本不支持，页面上出现
   一个存下去就起不来的规则，比不提供这个类型更糟。所以有一条测试把每种类型都
   做成规则交给 `mihomo -t` 逐个确认。

6. **`IP-ASN` 需要的 ASN 数据库随应用一起下载**。内核找不到 `ASN.mmdb` 时会自己
   去 GitHub 下载，实测在本机卡了 75 秒才超时失败 —— 而保存前的校验正是内核读
   配置的时候，校验会跟着卡住。所以 `ASN.mmdb` 加进 geodata 的预下载清单，用
   jsDelivr 镜像（和其它三个 geodata 文件同一个源）；`default.yaml` 里的
   `geox-url.asn` 也换成这个镜像，内核自己下载时不会卡在 GitHub 上。

7. **内核不支持的类型照旧提供，由内核来拒绝**。`UID` 只在 Linux 上有效，macOS
   上内核会报 `uid rule not support this platform`。这是内核的限制，不是应用的
   错；用户在别的系统上选了它，保存前的校验会把内核的原话显示出来。

## 后果

- 用户能在界面里配 mihomo 的全部简单形式规则，不用去手写配置。
- 类型清单长了一倍，组标题是唯一让人还扫得动的东西。
- 应用数据目录里多一个 9 MB 的文件（`ASN.mmdb`），跟另外三个 geodata 文件一样
  是缺了才下、下一次不再下。
- `geox-url.asn` 从 GitHub 换成了 jsDelivr 镜像。镜像上少了这个文件的话，内核
  自己下载会失败 —— 但应用已经预下载了，正常的路径不依赖内核下载。

## 风险

- **镜像上还没有这个文件**：预下载会失败，内核自己下载也会失败（`IP-ASN` 的规则
  用不了）。其它三种规则不受影响。
- **多下 9 MB**：每个新装的应用多下一个文件。
- **`UID` 在 macOS 上用不了**：用户选了会看到内核的报错。类型仍然提供，因为
  同一份配置可能在别的机器上跑。

## 回退

把 `RuleKind` 缩回 13 种、`RuleGroup` 去掉、geodata 清单里去掉 `ASN.mmdb`、
`geox-url.asn` 换回去即可。数据库不用动：类型是按名字存的，多的那些名字不再被
用到而已。
