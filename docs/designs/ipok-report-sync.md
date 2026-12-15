# IP 综合报告与 ipok.io 结果页同步：设计

规划见 `docs/plans/ipok-report-sync.md`。分析依据是 ipok.io 当前的前端资源（文案字典、结果页组件与 CSS
色板变量，采集于 2026-12-16）与 `https://ipok.io/developers` 的字段说明。

## 色板（与源站 CSS 令牌一致）

| 语义 | 键 | 颜色 |
|---|---|---|
| 档位 emerald | `emerald` | `#16a34a`（低风险迹象，<15） |
| 档位 green | `green` | `#22c55e`（较低风险迹象，15–<50） |
| 档位 amber | `amber` | `#eab308`（警惕，50–<70） |
| 档位 red | `red` | `#ef4444`（高风险，≥70） |
| 证据不足 | `slate` | `#94a3b8` |
| 用途 isp / dual_isp / business / hosting / mobile / education / government / unknown | usageCode | `#22c55e` / `#2dd4bf` / `#3b82f6` / `#f97316` / `#a78bfa` / `#38bdf8` / `#818cf8` / `#94a3b8` |
| 场景 suitable / try / risky | 场景结论 | `#22c55e` / `#eab308` / `#ef4444` |
| 服务 available / blocked / restricted / unknown | 状态 | `#22c55e` / `#ef4444` / `#eab308` / `#94a3b8` |
| 信号（不利） | signal amber | 文本 `#ffd236`，底同色 15% |
| 信号（中继/无信号） | signal emerald | 文本 `#5ee9b5`，底同色 15% |
| 信号（证据不足） | signal slate | 文本 `#e2e8f0`，底同色 15% |
| 源风险点 高 / 中 / 低 / 未返回 | source dot | `#ff667f` / `#fcbb00` / `#00d294` / `#90a1b9` |
| 注册地比较 native / broadcast / unknown | 比较结果 | `#22c55e` / `#eab308` / `#94a3b8` |
| 共享质量 good / ok / poor / unknown | 质量 | `#22c55e` / `#eab308` / `#ef4444` / `#94a3b8` |
| C 段邻居 clean / ok / dirty / toxic | 邻居结论 | `#22c55e` / `#eab308` / `#f97316` / `#ef4444` |

色板用 `rgb(0x...)` 转 `Hsla`，不经过主题的 success / warning / danger（源站颜色是固定的）。

## 数据模型（`features/ipok`）

`Report` 保留既有字段（类型不变），新增字段全部 `#[serde(default)]`，旧缓存（`ipok/last-report.json`）
仍可反序列化：

- 既有字段的内容按源站更新：
  - `kind`：residential→家庭宽带、hosting→数据中心 / 机房、mobile→移动蜂窝、business→商业宽带；
  - `usage`：isp→家庭宽带、dual_isp→静态住宅、business→商业 / 企业、hosting→数据中心 / 机房、
    mobile→移动蜂窝、education→教育网、government→政府；
  - `band` / `tone`：缺少 `purityBand` 时按源站档位表与「机房」特例计算；证据不足时
    `band = "证据不足"`、`tone = "slate"`；
  - `dimensions`：多源加权平均、命中硬性下限、黑名单（命中 x / y 个列表 / ✓ 已完成查询的列表均未命中 /
    仅 x / y 个列表返回有效结果…）、C 段邻居（邻里干净 / 尚可 / 偏脏 / 高连坐风险 + flagged/total）、
    共享人数（range + 质量）、注册地与定位比较（+ 注册国/定位）；
  - `scenes` / `services` 文案按源站更新（供旧缓存回退与新字段并存）；
  - `notes`：补齐 `source_unavailable` 等翻译，保持中文短句。
- 新增字段：
  - `usage_code: Option<String>`（ISP / 双ISP / BUS / IDC / MOB / EDU / GOV / N/A）
  - `verdict: Option<String>`（源站结论句，按 scoreAvailable / tone / usageType / nativeType / signals 选择）
  - `consequence: Option<String>`（档位后果句，按 tone）
  - `signals: Vec<Signal>`（`Signal { label, good }`，good 用于中继的 emerald 药丸）
  - `scene_rows: Vec<SceneRow>`（`name / stars / verdict / tone / cap`）
  - `source_rows: Vec<SourceRow>`（`source / ok / stale / risk / whitelisted / flags`）
  - `media: Vec<(String, String)>`（流媒体参考，状态同 services）
  - `native: Option<String>`、`native_basis: Option<String>`、`blocklist_hits: Vec<String>`

`Wire` 扩展（全部 `#[serde(default)]`）：`signals`、`media`、`rdap { country }`、`nativeType`、
`scenarios[].stars / cap`、`sources[].source / ok / stale / risk`、`flags` 补 mobile / bot / whitelisted、
`blocklist.checked / total`、`riskBreakdown.floors`、`sharedUsers.quality`。

### 兼容旧缓存

- 旧缓存没有 `usage_code` / `signals` / `scene_rows` / `source_rows` / `media` / `verdict` 等：
  - `Report::signal_rows()` 在 `signals` 为空时由旧 `risks` 里的「命中」行反推；
  - 卡片在 `scene_rows` 为空时用旧 `scenes`、`source_rows` 为空时用旧 `risks`；
  - `consequence` 为空时按 `tone` 补；
  - `media` 为空时不显示流媒体分区。
- 不改缓存文件名、不升 API 版本、不改额度与刷新节奏。

## 界面

- `pages/components/ip_report.rs`（共用）：
  - `band_hex(tone, risk)`：档位色板 + 阈值（15/50/70）的纯函数，可单测；
  - `risk_color` / `report_color` 用它；
  - `risk_with_band`：分数（xl semibold 档位色）+ `/ 100` + 同色 10% 底药丸档位；无分数显示「—」与
    「证据不足」药丸；
  - `tone_hex` / `usage_hex` / `scene_hex` / `service_hex` / `source_hex` 等纯函数供卡片与测试使用；
  - `site_brand` / `flag` / `band_text` 保留（`band_text` 证据不足时返回「证据不足」）。
- `pages/dashboard.rs` 的 `report_view`：
  1. 第一行：IP（text_xl）+ 右侧用途徽章（`usage_code` 药丸 + `usage` 文案）；
  2. 结论句横幅：档位色 25% 边框 + 5% 底 + 档位色文字（`verdict`）；
  3. 风险分卡：小字「风险分 · 越低越好」+ `risk_with_band` + 进度条（`relative(score/100)`）+ 档位后果句；
  4. 位置与网络行（国旗 + `place · network`）；
  5. 风险信号行：小字「风险信号」+ 药丸（无信号 / 证据不足 / 中继 emerald / 其余 amber）；
  6. 评分依据：换行药丸列表（label + 着色 value）+ 黑名单命中列表（若有）；
  7. 场景 IP 层参考：标题 + 换行卡片（名称、★、结论色药丸；旧缓存回退为旧场景清单）；
  8. 风险源明细（N 个数据源）：源名 + 风险圆点 + 风险值 + 命中标记（无阳性标记写「本来源未返回阳性标记」）；
     旧缓存回退为旧风险检测清单；
  9. AI 服务地区快照与 IP 证据 与 流媒体地区参考：状态图标与药丸色；
  10. 说明（notes）、评估时间、来源署名。
- `panel.rs`：`risk_with_band` 随共用组件变新样式；第二行国旗 + 位置 + 用途小徽章 + IPOK 署名。
- 状态栏 `shell.status_bar` 与浮窗只调 `risk_color`，随新色板/阈值自动同步，不改结构。

## 测试

- `ipok`：现有夹具断言更新（类型/用途/维度文案、场景星级、服务/流媒体状态、源明细、信号、结论句、
  证据不足的档位与 tone、旧缓存回退方法、`source_unavailable` 翻译、缺 `purityBand` 时按阈值计算档位）。
- `ip_report`：`band_text` 新语义（证据不足显示「证据不足」）；`band_hex` 覆盖 emerald/green/amber/red/
  slate 与 15/50/70 边界；`usage_hex` 覆盖全部代码。
- 布局无字体度量，真机截图验收（隔离数据目录，用夹具生成缓存，不消耗额度）。

## 不做

网站上的交互式检测（WebRTC / 双栈 / DNS 泄露 / 网速 / BGP / 反查 / 指纹 / 地图 / 分享卡 / 批量 / 对比）
与任何网页抓取；不引入新的 GPUI 依赖或自绘控件。
