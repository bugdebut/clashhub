# IP 综合报告改用 IPOK：设计

> 2026-12：呈现层已按 ipok.io 结果页的色板与字段同步，见 `docs/designs/ipok-report-sync.md`；本文件的数据模型与界面结构描述的是最初接入时的样子。

## 目标

概览页、菜单栏面板、浮窗、状态栏四处显示的「出口地址报告」，由「解析 cleanip.io 画的 SVG」
改为「读 IPOK 的 JSON 接口」。判定与分数由接口给出，本程序只负责取数、缓存与呈现。

规划见 `docs/plans/ipok-ip-report.md`，契约见 <https://ipok.io/developers>。

## 模块划分

| 位置 | 职责 |
|---|---|
| `src/features/ipok/mod.rs` | 接口契约（serde 模型）、`parse`、`fetch`、错误分类、配额、缓存文件读写、`IpReportState`、出口监视 `start_watch` |
| `src/pages/components/ip_report.rs` | 四处共用的呈现：风险环、档位文字、来源署名与回链 |
| `src/pages/dashboard.rs` | 卡片：地址、风险、两段清单、说明、署名 |
| `src/panel.rs`、`src/floating_window/*`、`src/ui/status_bar.rs` | 只读 `report.score`（风险数字）与 `loading`，改动仅在取名与配色函数 |

`src/features/cleanip/` **整个删除**。它剩下的 `parse(svg)`、`flag_of`、`save_flag`、
`cached_favicon`/`download_favicon`、`DrawnPictures` 都只服务于 SVG 那条路，换接口后没有调用者 ✓。
国旗不再从响应里抠 base64，改用现成的 `crate::features::flags::flag(countryCode, cx)`（rs-grid-icons）✓。

改名一并做掉，免得模块名骗人：`CleanIpState` → `IpReportState`、`CleanIpReader` → `IpReportReader`、
`App::refresh_cleanip` → `App::refresh_ip_report`、`components/cleanip_report.rs` → `components/ip_report.rs`。

## 数据模型

接口模型（`Wire`）逐字段 `Option` + `#[serde(default)]`，**不** `deny_unknown_fields`：
实测响应里有 7 个文档未列的字段（`consensus`/`segment`/`purityBand`/`fetchedAt`/`upstream`/`sourceAttempts`/`diagnostics`），
文档也明说「新增可选字段不升版」。

呈现模型（`Report`）只留卡片要用的东西，并且**已把英文枚举翻成中文**，这样渲染层不需要认识接口：

| 字段 | 来源 | 说明 |
|---|---|---|
| `ip` | `geo.ip` | |
| `country_code` | `geo.countryCode` | 国旗用它；`geo.country` 是地区全名，不是码 |
| `place` | `city` / `region` / `country` | 逐级降级，缺的跳过 |
| `network` | `AS{asn} · {asName}`，缺则 `isp` | |
| `kind` / `usage` | `ipType` / `usageType` | residential→住宅、hosting→机房、mobile→移动、business→企业 |
| `score` | `riskAssessment.scoreAvailable` 为真时取 `risk` | **越高越差**，与 cleanip 相反 |
| `band` / `tone` | `purityBand.label` / `tone` | 接口已给中文档位（如「高风险」），不再自己造 A/B/C |
| `dimensions` / `risks` / `scenes` / `services` | 见下 | `Vec<(String, String)>`，沿用原来两段清单的渲染 |
| `notes` | `reasons[]` + `status` + `quota.selfDegraded` | 中文短句 |
| `quota_remaining` | `quota.selfLookup.remaining` | 按钮提示与额度耗尽时用 |
| `assessed_at` | `riskAssessment.assessedAt` | 卡片底部「评估于」 |

清单的组法：

- **参考维度**：来源评分（`riskBreakdown.weightedAvg`）、黑名单（`blocklist.listed` 命中数）、
  号段（`segment.verdict` + `flagged/total`）、共享用户（`sharedUsers.range`）。
- **风险检测**：`sources[].flags` 合并出 VPN / 代理 / Tor / 中继 / 机房 / 滥用，命中写「命中」，否则「未检出」。
- **场景适配**：`scenarios[]`，`suitable`→适合、`try`→可试、`risky`→不宜；**接口不给 scenarios 就整块不画**。
- **服务可用性**：`services[]`，`ok`→适合、`restricted`→谨慎、`blocked`→不宜。

取值用词刻意落在 `dashboard::value_color` 已有的词表（未检出/未命中/未测/不宜/谨慎/可试/适合）上，
配色不用另写一套 ✓。`media` **不展示**：文档要求不得写成实测解锁，而它和场景里的流媒体条目重复。

## 展示口径（硬要求）

- `scoreAvailable=false`：不画风险环、不画档位、**不画场景与服务**，改在 `notes` 里说清为什么（`reasons` 翻译）。
  旧 `risk` 数字仅为兼容保留，不得当结论。
- 署名：卡片底部「数据来源 IPOK」，点击打开 <https://ipok.io>；面板太窄，只写「IPOK」，同样可点。
  这是引用条款的硬要求，不是装饰。
- 风险数字的颜色**反着来**：`risk_color` 优先用 `purityBand.tone`（red/orange/green），缺省按阈值
  （<30 绿、<70 橙、否则红）。`dashboard::value_color` 里「纯数字当成 cleanip 评分」那一支同步改成风险语义。

## 刷新与额度（方案 A + 三处保护）

| 常量 | 值 | 理由 |
|---|---|---|
| `WATCH_INTERVAL` | 60 s | 问内核出口，不花 IPOK 额度，但每问一次都是一次唤醒；用户自己点节点不必等这一眼（改选成功后程序立刻要报告），这一盯只针对「自动选择」自己换节点 |
| `MAX_AGE` | 6 h | 缓存上限：到期才主动重读 |
| `MIN_AUTO_INTERVAL` | 60 s | **出口抖动下限**：`exit_of` 把每个分组的选中项拼成一行，切几次节点就是几次「出口变了」，没有下限时连点十个节点就是十次读取，一天 20 次就没了 |
| `RESERVED_QUOTA` | 2 | 自动刷新在余量 ≤2 时停手，把最后几次留给用户手动点 |

- `needs_a_new_report(exit_changed, age)`：`age` 为空 → 是；`age ≥ MAX_AGE` → 是；
  `exit_changed && age ≥ MIN_AUTO_INTERVAL` → 是；否则否。
- **被推迟的变更不会丢**：`IpReportReader::pending` 记下「出口变了但当时不该读」，
  下一轮盯梢把它当成仍在变化的出口，等下限一过就读。少了这一条，第一次被推迟就等于
  这次变更被吞掉，报告要等 6 小时才更新。
- 手动「刷新」不受 `MIN_AUTO_INTERVAL` 限制（那是用户明确的意思），但仍受退避约束；
  余量为 0 时也照读——自查桶用尽后接口不拒绝，只是商业源改读缓存，那种情况写进 `notes`。
- `quota.selfDegraded=true`（自查桶用尽，接口不返回 429 而是商业源只读缓存）→ 记进 `notes`。
- 429 → 读 `Retry-After`，记 `retry_at`，在此之前不自动重试；失败保留上一份报告并显示它的时间。
- 400/502/503 → 明确各自的中文原因，不重试。

## 缓存

`<程序数据目录>/ipok/last-report.json`：`{ "fetched_at": <unix 秒>, "report": {...} }`。
启动时读它，未过期就直接用，不再问接口——否则每重启一次就烧一次额度。
写失败只记日志，不影响显示。

## 空状态与错误

卡片四种态：加载中「正在读取报告…」、从未成功「还没有报告。」、失败且无旧报告「报告没有读出来：{原因}」、
失败但有旧报告（正常显示 + 一行「{原因}；显示 {时间} 的结果」）。

## 测试

- 夹具：这次真实响应**脱敏后**存 `src/features/ipok/fixture.json`，IP 换成 `203.0.113.7`、
  去掉 `raw.query`/`raw.reverse`/`reverse`。
- 单测：字段映射与三块清单的组法；`scoreAvailable=false` 时无分数无场景；未知枚举（tone/status/verdict）
  走缺省不 panic；未知顶层字段被忽略；`needs_a_new_report` 四条分支；429/400/502/503 分类；
  缓存序列化往返；`risk_color` 的 tone 与阈值两条路。
- 渲染测试抓不住布局（无字体度量），所以布局靠真机截图验收，不写假测试。

## 不做

`rdap`/`asnHistory`/`diagnostics`/`sourceAttempts`/`intel`/`attribution`/`evidence` 不展示；
`?ip=` 查指定地址（另一个 15 次/日的桶）不是这次的范围；cleanip 不再作为第二来源。
