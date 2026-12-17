# IP 综合报告与 ipok.io 结果页同步：规划

## 要解决的问题

本程序的「IP 综合报告」数据来自 IPOK 的 `/api/ip`，但呈现仍是上一版的一套：

- 风险配色用主题的 success / warning / danger，阈值是 <30 / <70；ipok.io 结果页（2026-12 版）用固定色板与
  **<15 / 15–<50 / 50–<70 / ≥70** 四档，另有「证据不足」slate 档；接口给的 `tone` 里有 `emerald` / `amber` /
  `slate`，现在的 `risk_color` 认不出来，只能退回按数字猜。
- 字段与用词滞后：仍显示「参考维度 / 风险检测 / 场景适配 / 服务可用性」，场景仍是「可用 / 可试 / 不宜」，
  服务是「可用 / 受限 / 不可用」；源站现在是「场景 IP 层参考」（带星级）、「AI 服务地区快照与 IP 证据」、
  「流媒体地区参考」、「风险信号」、「风险源明细（N 个数据源）」、「注册地与定位比较」、「C 段邻居画像」、
  「共享人数」等，并带各自的结论色。
- 源站已有的字段未用上：结论句（verdict）、风险信号列表（signals）、逐源明细（sources）、场景星级与
  verdict、流媒体参考（media）、原生/广播比较（nativeType / rdap）、共享质量（sharedUsers.quality）、
  黑名单的「命中 x / y 个列表」、加权平均与硬性下限。
- 旧缓存里 `notes` 会出现未翻译的 `source_unavailable`。

## 对源网站（ipok.io）的分析结论

- **档位色板**：`#16a34a` 低风险迹象（<15，emerald）、`#22c55e` 较低风险迹象（<50，green）、
  `#eab308` 警惕（<70，amber）、`#ef4444` 高风险（≥70，red）、`#94a3b8` 证据不足（slate）。
  显示为「大号分数 + /100 + 同色 10% 底药丸档位 + 进度条 + 档位后果句」，分段渐变
  `#16a34a → #22c55e → #eab308 → #f97316 → #ef4444`。
- **IP 类型与用途**：usageCode 药丸 + 用途文案，色板 isp `#22c55e`、dual_isp `#2dd4bf`、business
  `#3b82f6`、hosting `#f97316`、mobile `#a78bfa`、education `#38bdf8`、government `#818cf8`、
  unknown `#94a3b8`；代码 ISP / 双ISP / BUS / IDC / MOB / EDU / GOV / N/A。
- **风险信号**：amber 药丸（文本 `#ffd236`，底 15% amber-500）；中继（iCloud 私密转发）用 emerald 药丸；
  无信号「✓ 本次返回数据未发现风险信号」（emerald）；证据不足「暂无足够的现时风险证据」（slate）。
- **逐源明细**：标题「风险源明细（N 个数据源）」，每源风险值 + 命中标记（可信白名单、iCloud 私密转发、
  代理、VPN、Tor、机房、移动网络、爬虫、滥用记录）；风险圆点 rose `#ff667f`（高风险 ≥65 或 Tor /
  abuser / proxy / vpn）、amber `#fcbb00`（≥25 或 hosting / bot / stale）、emerald `#00d294`（低）、
  slate `#90a1b9`（未返回 / 不计分）。
- **场景 IP 层参考**：11 个场景（TikTok、跨境电商、社媒运营、AI 应用、Netflix、PayPal、Stripe、
  Prolific、Steam、Google、Telegram），星级 ★ 与结论色：`#22c55e` IP 层不利证据较弱、
  `#eab308` IP 层证据中等、`#ef4444` IP 层不利证据较强；机房封顶标注。
- **服务与流媒体**：状态 ✓ 地区名单已列入 `#22c55e`、✕ 地区未列入 / 已知限制 `#ef4444`、
  ! 地区有条件 / IP 层需留意 `#eab308`、? 未知 `#94a3b8`；标题「AI 服务地区快照与 IP 证据」与
  「流媒体地区参考」（media 全是 unknown 时不逐项展示）。
- **其它**：结论句（证据不足 / Tor / 滥用 / 代理 / 机房 / 移动 / 商业 / 住宅原生 / 住宅干净 / 住宅警惕 /
  默认）；注册地与定位比较（国家一致 `#22c55e` / 国家不同 `#eab308` / 无法比较 `#94a3b8`）；
  共享人数质量（较好 / 一般 / 较差 / 未知）；C 段邻居（邻里干净 / 邻里尚可 / 邻里偏脏 / 高连坐风险，
  色板 `#22c55e` / `#eab308` / `#f97316` / `#ef4444`）；黑名单「命中 x / y 个列表」与
  「✓ 已完成查询的列表均未命中」；「这分怎么算的？」含多源加权平均与命中硬性下限。

## 范围

- **做**：
  - `features/ipok`：按源站字段补齐 `Wire` 解析与 `Report` 新字段（逐字段 `#[serde(default)]`，兼容旧缓存）；
    文案与枚举按源站同步（类型、用途、档位、场景、服务、流媒体、信号、源、黑名单、结论句、说明）；
    档位缺省按源站阈值与「机房」特殊档计算；`scheme` 的结论句与档位后果句。
  - `pages/components/ip_report.rs`：改用源站固定色板（含 tone / usageCode / 场景 / 服务 / 状态色）；
    `risk_with_band` 改成源站紧凑样式（分数 + /100 + 同色药丸档位）；移除风险环。
  - `pages/dashboard.rs`：IP 综合报告卡片按源站紧凑结构重排（IP + 用途徽章、结论句、风险分卡、
    位置与网络、风险信号、评分依据、场景 IP 层参考、风险源明细、AI 服务地区快照与 IP 证据、
    流媒体地区参考、说明、评估时间与来源署名）；旧缓存字段合理回退。
  - `panel.rs`：风险样式随共用组件同步，位置行补用途徽章。
  - 状态栏与浮窗的 `risk_color` 调用随新色板与阈值同步（不改调用方式）。
- **不做**：网站上的其它检测（WebRTC 泄露、双栈出口、DNS 泄露、网速、BGP、反查、指纹、地图、分享卡、
  批量/对比/MCP）；不抓取网页，只读现有 JSON 接口；不改额度、缓存与刷新策略；不新增依赖。

## 受影响页面 / 区域 ID

- `page.dashboard`（概览页 IP 综合报告卡片）
- 共用组件影响：菜单栏面板（`src/panel.rs`）、状态栏 `shell.status_bar`（`src/ui/status_bar.rs`）、
  浮窗（`src/floating_window/`）的风险配色

## 验收标准

1. 风险分数、档位药丸、类型徽章、场景、服务/流媒体、风险信号、源点、注册地比较、共享质量、C 段邻居、
   黑名单与状态栏/浮窗颜色，与 ipok.io 的色板一致（`emerald/green/amber/red/slate` 与 15/50/70 阈值）。
2. 接口新字段解析：结论句、signals、sources（含 flags / risk）、scene_rows（含 stars / verdict / cap）、
   media、native、blocklist 文案与命中列表、sharedUsers.quality、floors、usageCode。
3. 旧格式缓存（缺少新字段）仍能读取并显示（按旧 `scenes` / `dimensions` / `risks` 回退），不 panic；
   `scoreAvailable=false` 时不显示分数、场景为空，档位显示「证据不足」。
4. `notes` 不再出现未翻译的 `source_unavailable` 等 key。
5. 概览卡片在默认与最小窗口宽度下不溢出、可在卡片内滚动；面板 70 高布局不溢出。
6. 门禁 `scripts/check.ps1` 四项退出码全为 0。
7. 文档更新：`docs/ui-map.md`（`page.dashboard`）、`docs/architecture.md` / `docs/features-detail.md`、
   `CHANGELOG.md` Unreleased。

## 验证（2026-12-16，Windows 真机隔离）

- 数据层单测：`cargo test --bin ClashHub ipok::tests`（24 passed / 0 failed）、`ip_report::tests`（9 passed / 0 failed），覆盖新字段解析、档位阈值与「机房」特例、旧缓存反序列化与 `signal_rows()` 回退、`source_unavailable` 翻译、黑名单部分返回、结论句分支、场景星级与机房封顶、配色纯函数。
- 门禁 `scripts/check.ps1`（最终运行）：`cargo fmt --check` 退出码 0；`cargo check --all-targets` 退出码 0；`cargo test` 退出码 0（844 passed / 0 failed / 2 ignored）；`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。
- 真机界面验收（隔离 `APPDATA=.tools/probe-appdata`，debug 构建，不消耗 IPOK 额度；release 实例 pid 31056 未动）：
  - 新格式完整报告：`.tools/sync-dashboard.png`（IP + ISP 徽章、红色结论横幅、70/100 高风险与进度条、位置行、信号药丸、评分依据六项与黑名单命中）；
  - 场景与数据源：`.tools/sync-dashboard-b.png`、`.tools/sync-dashboard-b2.png`（场景星级/结论药丸/机房封顶；ip-api 绿点、StopForumSpam 玫红点＋滥用记录、IPOK-DB 可信白名单；说明与署名页脚）；
  - AI 服务与流媒体：`.tools/sync-dashboard-c2.png`（✓ / ! / ✕ 图标与红 / 琥珀色卡片，状态单行不折行）；
  - 旧缓存回退：`.tools/sync-dashboard-old.png`（无 verdict / usage_code 时显示旧维度、场景与风险清单，不 panic）；
  - 证据不足：`.tools/sync-dashboard-slate.png`（`— / 100`、灰蓝「证据不足」药丸、无进度条、灰蓝信号药丸与未返回源点）。
- 限制：当前桌面会话输入桌面不可用（`OpenInputDesktop` 为 0），无法发送真实滚轮滚动卡片；改以分段夹具重启逐段截图覆盖卡片全部分区。菜单栏面板 / 浮窗 / 状态栏只验证共用 `risk_color` 逻辑与单测，未单独截图面板 / 浮窗。

## 风险

- **缓存兼容**：`Report` 新字段必须带 `#[serde(default)]`，且渲染层对空的 `scene_rows` / `source_rows` /
  `signals` / `media` / `usage_code` 有回退，不能因为旧 `last-report.json` 丢字段或刷新额度。
- **阈值变化**：状态栏与浮窗也共用 `risk_color`，阈值 30/70 → 15/50/70、主题色 → 固定色板会让它们
  的颜色变化；这是本次同步的预期。
- **卡片变长**：IP 卡片内容增多，保持卡片内纵向滚动，不改网格布局。
- **站点继续加字段**：`Wire` 所有字段可选、忽略未知字段，不变更 API 版本。
