# IP 综合报告精简展示与圆形总分：设计

## 模块边界

- `src/pages/components/ip_report.rs`
  - 恢复 `risk_circle(report, cx)`：`ProgressCircle::new("ipok-risk-circle").value(score.unwrap_or(0) as f32).color(report_color(report, cx)).with_size(ComponentSize::Size(px(56.)))`，中心为分数文本（无分时 `—`），颜色用固定色板 `report_color`。
  - `risk_with_band(report, cx)`：档位文字（`band_text`，无分时为「证据不足」）`text_xl font_semibold` 用风险色，右侧为 `risk_circle`。
  - 保留既有 `band_hex` / `scene_hex` / `status_hex` / `source_hex` / `value_hex` 等色板函数；`consequence` 若不再被界面使用则一并清理（同时移除其测试或保留纯函数测试按编译结果处理）。
- `src/features/ipok/mod.rs`
  - 保留章节标题常量 `SCENARIO_TITLE` / `AI_TITLE` / `MEDIA_TITLE` 与 `scenario_cap_tag()`（界面仍显示「机房封顶」短标签）。
  - 删除不再显示的说明文案构造器（`scenario_note` / `scenario_estimate_note` / `scenario_cap_note` / `scenario_insufficient` / `ai_note` / `media_note` / `media_collapsed` 及私有 `locality`），同步删除对应单测；保留 `SceneRow::datacenter_capped()`、`country_name` 与 `insufficient_evidence` 字段（`#[serde(default)]`，旧缓存兼容；场景在证据不足时仍为空），保留 `Accept-Language` 请求头以取得中文地点名。
- `src/pages/dashboard.rs`
  - 删除 `verdict_banner`、`score_card`、`report_panel`、`section_heading`。
  - `report_view` 顺序：`header_row`（IP + `risk_with_band`）→ `location_row`（旗帜 + 地点/网络 + `usage_badge`）→ `signals_section` → `breakdown_section` → `scenes_section` → `sources_section` → `services_section`（AI）→ `media_section` → 页脚（评估时间 + 数据来源署名）。
  - `scenes_section`：只返回 `section_title(SCENARIO_TITLE)` + 卡片换行网格（卡片宽 168：居中名称、实心星、结论药丸、机房封顶短标签）；无 `scene_rows` 时仅有旧 `scenes` 走 `items_view`，否则返回 `None`（证据不足不再显示说明卡）。
  - `sources_section`：标题 + 每源一行（数据源名、风险值/「—」、白名单/标记药丸、过期/未返回短标记）；无标记时不显示「本来源未返回阳性标记」。
  - `services_section(title, items, cx)`：标题 + 卡片（居中名称 + 同色 10% 底药丸，标记与文案同色）；卡片内边距收紧为 `py_2`。
  - `media_section`：任一项非未知时走 `services_section(MEDIA_TITLE, ...)`，否则返回 `None`（不显示折叠说明段）。
  - 删除 `report.notes` 文本行。

## 状态与数据流

- 不新增状态；`Report` 仍由全局 `IpReportState` 提供。
- 数据流不变：fetch/缓存 → `Report` → `report_view`。所有判断（证据不足、媒体全未知、旧缓存回退）都在渲染函数内完成。

## 布局

- 报告卡内宽约 350–360pt：顶部 IP 与圆形总分（56px + 档位文字）一行；地点行含用途徽章；栏目均使用 `section_title`（`text_sm font_semibold`）+ 条目，去掉面板外框与说明段，整体高度明显缩短。
- 场景/AI/流媒体卡片保持 168 宽两列换行；无水平溢出。
- 面板（`REPORT_HEIGHT = 70`）沿用旧版「档位文字 + 56px 圆形」布局，尺寸与旧实现一致。

## 测试策略

- 单测：`ip_report` 保留色板与档位测试；`ipok` 保留解析、场景门槛（status insufficient 时场景为空）、`datacenter_capped`、旧缓存读取测试，移除已删除文案构造器的断言。
- 门禁：`scripts/check.ps1` 四项实跑记录退出码。
- 真机：隔离 `APPDATA` + debug 构建，夹具覆盖完整报告、证据不足、流媒体全未知不显示、旧缓存回退；截图核对圆形总分与精简栏目。
