# 计划：补齐路由规则的类型

## 目标

「路由规则」页面的规则类型下拉只有 13 种，mihomo 支持的很多类型看不到：`IP-ASN`、`SRC-IP-ASN`、`SRC-IP-CIDR`、`IP-SUFFIX`、`DOMAIN-WILDCARD`、`IN-TYPE`、`IN-NAME`、`IN-USER`、`PROCESS-PATH` 等。

需求：把 mihomo 的规则类型补齐，只要它们是「类型,内容,目标」这种简单形式。

## 验收标准

1. 下拉里有 mihomo 的全部简单形式类型（`类型,内容,目标`）。
2. 每个类型在页面上有中文名字和内容示例。
3. 类型存进数据库后重新打开还是那个类型（老的类型不受影响）。
4. 类型太多（30+）选择器要能分组看、还能搜索，不能是一长条。
5. `IP-ASN` / `SRC-IP-ASN` 用的 ASN 数据库要跟着应用一起下载好，保存前校验不能卡在下载上。

## 涉及的 ID 与模块

| ID | 说明 |
|---|---|
| `page.policy_groups` | 路由规则标签页的类型下拉 |

新增/改动的模块：

- `src/features/routing_rules/mod.rs`：`RuleKind` 枚举、类型名、中文标签、内容示例、类型分组。
- `src/pages/policy_groups/rules.rs`：下拉按分组渲染。
- `src/features/core_manager/geodata.rs`：多预下载一个 ASN 数据库。
- `src/config/default.yaml`：`geox-url.asn` 换成可达的镜像。

## 类型分组与搜索

用组件库的 `Select`（自带搜索框和分组列表），按「匹配什么」分组，用户从上往下扫：

| 组 | 类型 |
|---|---|
| 域名 | DOMAIN / DOMAIN-SUFFIX / DOMAIN-KEYWORD / DOMAIN-WILDCARD / DOMAIN-REGEX / GEOSITE |
| IP | IP-CIDR / IP-SUFFIX / IP-ASN / GEOIP |
| 来源 IP | SRC-IP-CIDR / SRC-IP-SUFFIX / SRC-IP-ASN / SRC-GEOIP |
| 端口 | DST-PORT / SRC-PORT / IN-PORT |
| 入站 | IN-TYPE / IN-NAME / IN-USER / REMATCH-NAME |
| 进程 | PROCESS-NAME / PROCESS-NAME-WILDCARD / PROCESS-NAME-REGEX / PROCESS-PATH / PROCESS-PATH-WILDCARD / PROCESS-PATH-REGEX |
| 其它 | UID / NETWORK / DSCP / MATCH |

## 搜索

搜索词同时比三样：中文名、内核认识的名字（`IP-ASN`）、组名。内核的名字最重要 ——
那正是规则格式里用的名字，照着文档写规则的人敲的就是它。

搜索词比三样这件事放在模型上（`RuleKind::search_texts`），页面只管拿来比。

## 不在这次范围里

- `RULE-SET`：要配规则集合 provider（另一套界面）。
- `AND` / `OR` / `NOT`：要嵌套子规则（另一种编辑器）。
- `SUB-RULE`：要子规则文件（另一种编辑器）。
- `no-resolve` / `src` 附加参数：要按类型分别开关（另一轮）。

## 风险

- **ASN 数据库下载不到**：`IP-ASN` 要用 `ASN.mmdb`。内核自己会去找，找不到就自己去 GitHub 下载，实测卡了 75 秒才超时失败 —— 校验会跟着卡住。所以应用要提前把文件下好。
- **UID 在 macOS 上不被内核支持**：内核会报 `uid rule not support this platform`。这不是应用的错，保存前校验会把这个原因显示出来。
- **老的数据库**：类型是按名字存进数据库的（`DOMAIN-SUFFIX` 这样的字符串），加类型不用改表，老数据照旧读得出来。

## 验证

- 单元测试：每个类型都有名字、标签和示例；类型名不重复；分组覆盖所有类型；数据库往返；类型能按内核的名字和组名搜到。
- 单元测试：改动的配置交给内核检验（跳过的类型除外）。
- 手工：选择器里能看到 `IP-ASN`，建一条 `IP-ASN,13335` 的规则，确认内核接受它。

## 状态

- [x] 规划
- [x] 设计（见 `docs/designs/rule-kinds.md`）
- [x] 编码
- [x] 测试
- [x] 文档

## 交付结果与验证

- 类型从 13 种补到 31 种，覆盖 mihomo 全部简单形式（`类型,内容,目标`）的规则类型；嵌套形式（AND / OR / NOT / SUB-RULE / RULE-SET）仍然不做。
- 规则类型用组件库的 `Select` 选，不再是长下拉：按七组展示（域名 / IP / 来源 IP / 端口 / 入站 / 进程 / 其它），组之间有标题，下拉顶上带搜索框。
- 搜索同时认中文名、内核认识的名字（`IP-ASN`）和组名 —— 敲 `IP-ASN` 能找到「IP 所属 ASN」。
- 逐类型交给 `mihomo -t` 验证：31 种里 30 种内核接受，`UID` 在 macOS 上被内核拒绝（内核只在 Linux 上读用户 ID），非 Linux 上跳过这一种。
- 手工：建一条 `IP-ASN,13335` 的规则，保存成功，`runtime.yaml` 里出现 `IP-ASN,13335,AI`。
- `ASN.mmdb` 加进 geodata 预下载清单，`geox-url.asn` 从 GitHub 换成 jsDelivr 镜像（镜像文件和内核自己下的那份 sha256 一致）。
- 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test` 均退出码 0。
