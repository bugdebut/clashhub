# IP 综合报告改用 IPOK 接口：规划

## 目标

概览页那张「IP 综合报告」卡片不再靠解析 cleanip.io 画的 SVG，而是直接读 IPOK 的
JSON 接口（https://ipok.io/developers），字段、判定与「有没有分」都由接口说了算。

## 现状

`src/features/cleanip/` 现在的做法：

| 环节 | 现在 |
|---|---|
| 数据来源 | `GET https://cleanip.io/c/RPor.svg`，返回的是一张**画好的报告图**（SVG） |
| 取数 | `parse(svg)` 从图里的文字节点抠出 IP、归属地、参考维度、风险检测、场景适配、总分与等级 |
| 刷新 | 每 30 秒问内核出口指向谁；出口变了或报告超过 30 分钟就重读 |
| 状态 | `CleanIpState`（程序级，菜单栏面板与浮窗也读它） |

脆弱点：SVG 是给人看的，改个措辞、换行位置、加一行说明都能让解析失败；而且它没有
「这次结论可靠吗」的概念。

## IPOK 接口要点（按 2026-12-14 的文档）

- `GET https://ipok.io/api/ip`（不带 `?ip=`）＝ 查**本次请求的来源地址**，正是「这台机器从公网看起来是谁」；
  带 `?ip=` 是查指定地址。返回 JSON。
- 免费、无需鉴权、无验证码；**必须按「忽略不认识的字段」解析**，新增可选字段不升版；
  可以用 `Accept-Version: 1` 把契约钉住，响应里有 `apiVersion`/`X-IPOK-API-Version`。
- 关键字段：`geo{ip,version,country,city,asn,asName,isp,lat,lon}`、`ipType`（residential/hosting/mobile/business/unknown）、
  `usageType`、`risk`（仅为兼容保留）、`riskAssessment{status,scoreAvailable,safeConclusion,currentSources,staleSources,reasons,assessedAt}`、
  `riskBreakdown{contributors,weightedAvg,floors,final}`、`signals[]`、`blocklist{listed,checked,total}`、
  `nativeType`、`sharedUsers{range,quality}`、`scenarios?[{key,stars,verdict}]`、`services[{key,status}]`、
  `media[{key,status}]`（只是地区参考，不是实测解锁）、`sources[{source,risk,flags,observedAt}]`、
  `evidence?{dedicatedVotes,voters,floors,confidence}`、`attribution?{provider,datacenter,company,asnOrg}`、
  `intel?`、`rdap?`、`quota{selfLookup,arbitraryLookup,note}`。
- 状态码：200 成功；400 参数错（无效/私有 IP）；429 分钟或每日额度用尽（按 `Retry-After` 重试）；
  502 上游不可用；503 额度服务或批量上游暂时不可用。
- **展示口径有硬要求**：`scoreAvailable=false` 时**必须隐藏总分与场景星级**（旧 `risk` 数字不得当结论用）；
  `media` 不得写成「实测解锁」。
- **引用条款**：在产品里展示这份数据，必须明确标注数据来源为 IPOK 并给出指向 https://ipok.io 的可访问超链接。

## 实测（2026-12-14，本机真打一次 `GET /api/ip`）

- 通：200，`Content-Type: application/json`，响应体 **10066 字节**（`MAX_REPORT_BYTES` 2 MiB 够，可以收紧到 64 KiB）。
- `apiVersion: "1"`；顶层键共 27 个：`geo ipType usageType risk riskAssessment riskBreakdown signals consensus evidence sources services media segment nativeType scenarios purityBand sharedUsers rdap asnHistory blocklist fetchedAt upstream attribution sourceAttempts diagnostics apiVersion quota`。
- **文档里没有、但确实存在的字段**：`consensus`（`{total,votes[],disagreement}`）、`segment`、`purityBand`、`fetchedAt`、`upstream`、`sourceAttempts`、`diagnostics`。这印证了「按忽略未知字段解析」不是客套话，结构体一律 `#[serde(default)]` + 不 `deny_unknown_fields`。
- **`geo.country` 是地区全名**（实测 "Hong Kong"），两位代码在 `countryCode`（"HK"）。规划早先写「`geo.country` 是地区码」是错的，以本条为准；国旗认 `countryCode`。
- 实测样本：`riskAssessment.scoreAvailable=true`、`status="limited"`、`safeConclusion=false`、`reasons=["source_missing","independence_unverified"]`；`riskBreakdown.final=70`（`weightedAvg=27`，`floors` 把分抬到 70）；`signals=["blocklisted","abuser"]`；`blocklist={listed:["S5H"],checked:5,total:5}`；`ipType=residential`、`usageType=isp`、`nativeType=native`、`sharedUsers={range:"1-5",quality:"good"}`。
- `scenarios` **11 项**（tiktok/ecommerce/social/ai/netflix/paypal/stripe/prolific/steam/google/telegram，带 `stars`+verdict）、`services` 3 项（chatgpt/claude/gemini）、`media` 4 项（netflix/youtube/spotify/tiktok）。字段名是 `name`+`status`，不是文档示例里的缩写。
- 额度实测：`quota.selfLookup={used:1,limit:20,remaining:19,resetsInSeconds:41804}`、`arbitraryLookup={used:0,limit:15,remaining:15}`。**余量直接在 body 里**，不必读响应头；`resetsInSeconds` 可直接用来显示「几点重置」。
- `diagnostics.timings.totalMs=2236` —— 一次要 2 秒多，`REQUEST_TIMEOUT` 要按 10 秒留余量，别沿用现在的短超时。
- **本机直连也能通**：这台机器 `ProxyEnable=0`（系统代理没开），请求照样返回了出口侧那个住宅 IP，说明不依赖系统代理设置。

### 这条解决了一个风险

「不带 `?ip=` 查到的是发请求那台机器的地址」—— 现在 cleanip 的 SVG 也是同一语义（都是**第三方看到的来源地址**），
所以换接口不会改变卡片标题里「本机出口地址」的含义，也不会出现「一个查到直连、一个查到出口」的分裂。
若将来要查**指定**出口（例如某条策略选中的节点），那是 `?ip=` 那个 15 次/日的桶，属于新功能，不在这次范围。

## 配额（这次换接口最大的约束）

| 桶 | 额度 | 说明 |
|---|---|---|
| 查自己（不带 `?ip=`） | 20 次 / UTC 日 | `/api/ip` 另有每实例 30 次/分钟突发闸 |
| 查指定 IP（带 `?ip=`） | 15 次 / UTC 日 | |
| 超额 | 429 + `Retry-After`；诚实 CLI 客户端对指定目标超额时降为商业源只读缓存 | |
| 读余量 | 响应的 `quota` 块，或 `X-IPOK-Quota-*-Remaining` 头 | |

现在的「出口变了或超过 30 分钟就重读」一天最多能问 48 次，换到 IPOK 会**当天就把 20 次烧完**。
所以刷新策略必须一起改：

1. 只查**自己**（不带 `?ip=`）：报告本来就是说「这台机器从公网看起来是谁」，走 20 次那个桶。
2. 同一 IP 的结果**本地缓存**，缓存期内不重复问（建议 6 小时，可配）。
3. 每天自设上限（建议 12 次），到顶就只用缓存，并在卡片上说明；余量取响应里的 `quota`。
4. 出口变了**不等于**立刻要问：先看缓存的 IP 与当前出口是否一致，不一致才问（避免同一出口下的抖动）。
5. 429 按 `Retry-After` 退避，不重试到死；失败保留上一次的报告并标上它的时间。

## 字段映射

| 卡片上的位置 | 现在（SVG 解析） | 换成 IPOK |
|---|---|---|
| 大号 IP + 国旗 + 归属地 | `ip` / `flag` / `location` | `geo.ip` / `geo.countryCode`（两位码，喂现有国旗图标集）/ 地名拼 `geo.city`+`geo.region`+`geo.country`，缺省逐级降级 |
| 分数圆环 | `score` / `grade` / `score_note` | `riskAssessment.scoreAvailable` 为真时用 `risk`（0–100）与分档；为假时**不显示分数**，改说「证据不足，没有总分」+ `reasons` |
| 参考维度 | 信誉记录/邻居号段/归属来源/网络画像 | `riskBreakdown.contributors`（逐源分数与权重）、`blocklist{listed,checked,total}`、`sources[].observedAt`；「邻居号段」IPOK 没有对应字段 → 这一项去掉 |
| 风险检测 | VPN / 代理 / Tor / 中继 未检出/命中 | `signals[]` 与 `sources[].flags`；`evidence.dedicatedVotes`/`confidence` 说明证据强度；`anonAsn?` 指向已知机房/VPN |
| 风险因素 | 一段文字 | `riskAssessment.reasons[]` + `riskBreakdown.floors[]`（例如 tor 下限 90） |
| 场景适配 | 跨境电商/支付/AI 应用/社媒/广告/流媒体/游戏/加密货币 | `scenarios[{key,stars,verdict}]`（**证据不足时接口不返回**，缺就整块不画）；`services[]` 给「能不能用」，`media[]` 只能标成「地区参考」 |
| 站点图标与链接 | cleanip.io 图标 + 链接 | **IPOK 的链接与文字**（引用条款要求），写成「数据来源 IPOK」并可点开 |
| 新增（可选） | — | `ipType`/`usageType` 标签（住宅/机房/移动）、`sharedUsers.range`、`attribution`、`rdap`、`quota` 余量 |

## 风险

- **额度**：默认 30 分钟一刷会当天烧完；必须同时改刷新策略，否则换完接口一天就废。
- **字段会变**：按「忽略不认识的字段」解析，`Option` 一律允许缺失；不要把某个字段当必然存在。
- **口径**：没有总分时不能显示总分或星级，这是文档的硬要求，不是我们的选择。
- **必须署名**：卡片上要给 IPOK 回链；这一条不能靠「反正没人看」跳过。
- **本机请求走不走代理**：已实测（见上）—— 系统代理关闭时请求照样通，且与 cleanip 的 SVG 同语义，
  不存在「和卡片标题不一致」的问题；不必为此加代理配置。
- **真实样本不能进仓库**：留档的响应里带着真实 IP 与反向解析名。做单测夹具时必须把它们换成文档保留段
  （`203.0.113.0/24`）并去掉 `raw` 里的 `query`/`reverse`，再提交。
- **旧模块**：`cleanip` 的国旗保存、favicon/图片缓存要留着用（旗子还要），只删 `parse(svg)`、`REPORT_URL` 与配套测试；
  别把 `DrawnPictures`/`CleanIpReader` 一起删了。

## 分步实现

1. `features/ipok/`：请求与解析（带 `Accept-Version: 1`、超时、429/400/502/503 分类）、`quota` 读完记下来、单测夹具用这次留档的真实响应**脱敏后**（换 IP、去 `query`/`reverse`）的样本。
2. 状态与缓存：`IpReportState{report, fetched_at, ip, quota, error}`；同一 IP 的缓存放数据目录（`cache.db` 或一个 JSON 文件），重启后仍然有效。
3. 刷新策略：出口变化 + 缓存过期 + 每日上限 + 退避；把 `WATCH_INTERVAL` 与 `MAX_AGE` 的语义改成「先比缓存」再决定要不要问。
4. 卡片与菜单栏面板改渲染：分数与星级的隐藏规则、场景缺省、署名与链接、余量提示。
5. 真机验证：正常一次查询看字段对不对；把响应缓存删掉连续查两次确认第二次不请求；429 用错误响应体模拟一次留档。

## 决定（2026-12-14 定）

- **刷新触发：A 保守** ✓ —— 缓存 6 小时、出口变了才重查、手动随时可查。实现时另外加了两处保护额度的细节：
  自动重读之间至少隔 60 秒（切节点不至于把一天 20 次烧完），被推迟的变更记在 `IpReportReader::pending` 里、
  等到点就读，不会丢；问内核出口的频率也从 30 秒放宽到 60 秒（用户自己点节点是立刻读，不等这一眼）。
- 另外两项按默认办（见下）。

- 兜底：**不保留** cleanip 的 SVG 解析当第二来源。两条解析路径要一起维护、两套口径要解释，而 SVG 正是这次要摆脱的东西；
  IPOK 失败就显示上一次的报告并标出它的时间。`cleanip` 模块里国旗保存、图片缓存留着继续用，只删 `parse(svg)` 与 `REPORT_URL`。
- 新字段：显示 `ipType`/`usageType` 标签、`sharedUsers.range`、`blocklist` 命中数、额度余量；
  `rdap`/`asnHistory`/`diagnostics`/`sourceAttempts` **不显示**（给开发者看的，卡片放不下也没人读）。

### 刷新触发三选一

| 方案 | 行为 | 一天最多几次 | 代价 |
|---|---|---|---|
| A 保守 | 缓存 6 小时；出口 IP 变了才重查；用户点「刷新」随时可查 | 4 + 手动 | 换出口后最多等一次轮询（30 秒）才更新 |
| B 折中 | 缓存 1 小时 + 每日 12 次上限，到顶只用缓存并在卡片注明 | 12 | 频繁切节点时较早到顶，之后要靠手动 |
| C 手动 | 只在用户点「刷新」时查；没有自动请求 | 0 自动 | 换完节点不刷新就一直显示旧 IP，容易误导 |
