# 场景适配与服务可用性对齐 ipok.io 字段：规划

## 要解决的问题

概览页「IP 综合报告」的场景与 service 区块仍停留在上一轮的简化卡片，和 ipok.io 结果页源码（2026-12 版）有差距：

- **场景 IP 层参考**：现在只有「名称 + 星级」一行、「结论 + 机房封顶」一行，左对齐，星级未满用空心 ☆，没有区块容器、标题样式、说明行，也没有机房封顶提示条；证据不足时整段直接不显示。
- **AI 服务地区快照与 IP 证据 / 流媒体地区参考**：现在是「✕ 名称」一行、状态文字下一行，卡片边框/背景按状态着色；源站是中性卡片、名称居中在上、下方是同色 10% 底药丸（标记 + 文案）。两个区块都没有标题样式、没有带归属地的说明行；流媒体全部未知时整段消失，源站显示的是一段说明。
- **归属地名称**：说明行要写「按 IP 归属地（香港）…」。实测接口 `/api/ip?lang=zh` 不带语言头仍返回 `geo.country = "Hong Kong"`；带上 `Accept-Language: zh-CN,zh;q=0.9` 才返回 `country = "香港"`、`city = "荃湾"`（源站浏览器请求自带该头）。当前请求不带 `Accept-Language`，`Report` 也没有保存国家名。

## 源站字段与文案对照（已核实）

来源：`.tools/ipok-assets/2f7mg-h55n2bx.js`（中文字典）、`3hv44kcbs9btf.js`（`Scenario` 与结果页调用）、`0-o-x144wsuf3.js`（`ServiceUnlock`）。

| 项 | 源站字段 / 结构 | 文案 / 规则 |
|---|---|---|
| 场景标题 | `scenarioTitle` | 场景 IP 层参考 |
| 场景说明 | `scenarioNote` | 按本站 IP 类型、风险值、注册地一致性与官方地区快照生成的启发式 IP 层参考；未检测账号、设备、行为或具体平台结果。 |
| 场景前引导行 | 调用处 `<p className="text-xs text-white/60">` | 场景评分基于本次结果估算，不代表服务实时状态。 |
| 机房封顶提示条 | `scenarioDatacenterCap`，仅当某场景 `cap === "datacenter"` | 该 IP 属于机房 / 数据中心（含公共基础设施）：TikTok、电商、社媒、流媒体、支付类场景最多 2 星，AI 与 Google 最多 3 星——这些平台通常对机房 IP 更严格，风险分低也不代表住宅级可用。 |
| 机房封顶小字 | `scenarioCapTag` | 机房封顶（`text-[10px] text-orange-300/80`） |
| 场景星级 | `L`：`★`.repeat(stars) amber-400 `#fbbf24` + `★`.repeat(5-stars) `text-white/15` | 未满也是实心 ★，只是淡色 |
| 场景结论 | `verdictLabels` + `R`：suitable `#22c55e` / try `#eab308` / risky `#ef4444` | IP 层不利证据较弱 / IP 层证据中等 / IP 层不利证据较强，药丸底色同色 10% |
| 场景卡片 | `Scenario` | 外层 `rounded-2xl border border-white/10 bg-white/[0.03] p-4 sm:p-5`；卡片 `flex flex-col items-center gap-1.5 rounded-xl border border-white/5 bg-white/[0.02] px-2.5 py-3`，名称居中 `text-sm font-medium text-white/80` |
| 场景证据不足 | `riskAssessment.status === "insufficient"` 时 | 卡片 `rounded-2xl border border-white/10 bg-white/[0.03] p-5 text-sm text-slate-300`：标题「场景 IP 层参考」+「现时证据不足，暂不赋予场景星级；网络类型和历史评分仍保留供参考。」 |
| AI 服务标题 | `aiTitle` | AI 服务地区快照与 IP 证据 |
| AI 服务说明 | `aiNote(geo.country)` | 按 IP 归属地（{country}）比对 2026-08-20 官方 Web 产品地区快照，并叠加本站 IP 层证据。非实时连通测试；账号、设备、行为、产品线、支付条件与最新平台政策另算，使用前请核官方页面。（country 为空时省略括号） |
| 流媒体标题 | `mediaTitle` | 流媒体地区参考 |
| 流媒体说明 | `mediaNote(geo.country)` | 按 IP 归属地（{country}）对照 2026-10-18 的官方可用 / 限制快照。名单外显示未知，不代表已解锁。机房或高风险 IP 会从“已列入”降为需留意。非实时实测。（country 为空时省略括号） |
| 流媒体全未知 | `mediaCollapsed` | 仅地区参考，非实测解锁。当前归属地不在已核实的可用或限制名单里，所以不逐项展示。放在 `rounded-xl border border-white/10 p-4 text-sm leading-relaxed text-white/60` 的段落里 |
| 服务状态 | `svc` + `ServiceUnlock` `i/a` | ✓ 地区名单已列入 `#22c55e` / ✕ 地区未列入 / 已知限制 `#ef4444` / ! 地区有条件 / IP 层需留意 `#eab308` / ? 未知 `#94a3b8`；药丸 `px-3 py-1 text-sm font-semibold`，背景同色 `1a`（约 10%） |
| 服务卡片 | `ServiceUnlock` | 外层 `rounded-2xl border border-white/10 bg-white/[0.03] p-5`；标题 `text-xs font-semibold uppercase tracking-wider text-white/40`，说明 `mb-4 text-xs text-white/30`；卡片 `flex flex-col items-center gap-2 rounded-xl border border-white/5 bg-white/[0.02] py-4`，名称 `text-sm font-medium text-white/80` 居中 |

## 范围

- **做**：
  - `features/ipok`：`Report` 新增 `country_name`（来自 `geo.country`，`#[serde(default)]`）与 `insufficient_evidence`（来自 `status === "insufficient"` 或 `scoreAvailable = false`）；场景行在证据不足时为空；新增源站文案常量与构造器（场景标题/说明/引导行/封顶说明/封顶小字/证据不足文案、AI 说明、流媒体说明、流媒体折叠文案），提供 `SceneRow::datacenter_capped()`；请求加 `Accept-Language: zh-CN,zh;q=0.9` 以取得本地化归属地（源站浏览器同款）。
  - `pages/components/ip_report.rs`：补充源站固定色常量（星级 amber-400、机房封顶橙 500/200/300）与测试。
  - `pages/dashboard.rs`：新增 `report_panel` / `section_heading` 复现源站卡片容器；重写 `scenes_section`（引导行、容器、说明、机房封顶提示条、居中卡片、实心淡色星、结论药丸、橙色「机房封顶」、证据不足说明卡、旧缓存回退）；重写 `services_section` / `media_section`（标题与带归属地说明、居中名称 + 同色 10% 底药丸、流媒体全未知显示折叠说明）。
  - 测试与真机截图验收（隔离数据目录、分段夹具）。
- **不做**：不改页面上的其它区块；不改额度、缓存与刷新策略；不抓网页；不新增依赖；不改面板（菜单栏面板不展示场景/服务）。

## 受影响页面 / 区域 ID

- `page.dashboard`（概览页 IP 综合报告卡片的场景与流媒体/AI 服务区块）
- `shell.status_bar`、菜单栏面板：仅共用色板文件新增常量，渲染不变

## 验收标准

1. 场景区块：有「场景评分基于本次结果估算，不代表服务实时状态。」引导行；容器内为标题 + 源站说明；机房封顶 IP 有橙色提示条；场景卡片居中显示名称、实心 ★（已得琥珀 / 剩余淡色）、结论药丸、机房封顶橙色小字；星级 0–5 正确。
2. 证据不足：显示源站证据不足说明卡（标题 + 现时证据不足文案），不再整段消失；旧缓存不 panic。
3. AI 服务区块：标题为「AI 服务地区快照与 IP 证据」，说明含「（归属地）」（无归属地时省略括号）；卡片名称居中，下方同色 10% 底药丸含标记与文案。
4. 流媒体区块：标题与说明对齐源站；有任一非未知状态时展示网格（含未知项 ? 未知），全部未知或为空时展示折叠说明段。
5. 兼容旧缓存（无 `country_name` / `insufficient_evidence` / `scene_rows`）：能读取且回退旧 `scenes` 列表；说明行不出现空括号。
6. 门禁 `scripts/check.ps1` 四项退出码全为 0。
7. 文档更新：`docs/ui-map.md`、`docs/features-detail.md`、`docs/architecture.md`、`CHANGELOG.md` Unreleased，以及本规划与设计文档。
