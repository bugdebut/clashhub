# 场景适配与服务可用性对齐 ipok.io 字段：设计

## 模块边界

- `src/features/ipok/mod.rs`
  - 数据：`Report` 新增 `country_name: Option<String>`、`insufficient_evidence: bool`（均 `#[serde(default)]`）；`from_wire` 从 `geo.country` 取国家名，按 `status == "insufficient" || !scoreAvailable` 判定证据不足，并在证据不足时不生成 `scene_rows` / `scenes`。
  - 文案：源站静态文案由数据层持有，界面不直接写 IPOK 的词：`SCENARIO_TITLE` / `AI_TITLE` / `MEDIA_TITLE`、`scenario_note()`、`scenario_estimate_note()`、`scenario_cap_note()`、`scenario_cap_tag()`、`scenario_insufficient()`、`ai_note(country: Option<&str>)`、`media_note(country: Option<&str>)`、`media_collapsed()`。`ai_note` / `media_note` 用 `（{country}）` 插值，`country` 为空或全空白时整段括号省略（与源站 `e ? （…） : ""` 一致）。
  - 请求：`fetch()` 加 `Accept-Language: zh-CN,zh;q=0.9`，让 `geo.country` / `geo.city` 返回中文名（如「香港」「荃湾」），与源站浏览器请求一致；接口地址、额度与缓存策略不变。
  - `SceneRow::datacenter_capped()`：`cap` 为「机房封顶」或原始 `"datacenter"`（兼容旧缓存）时为真。
- `src/pages/components/ip_report.rs`
  - 沿用固定色板；补 `scene_star_hex() = 0xfbbf24`、`cap_hex() = 0xf97316`、`cap_text_hex() = 0xfed7aa`、`cap_tag_hex() = 0xfdba74`，未满星用 `cx.theme().foreground.opacity(0.15)`（对应 `text-white/15`）。
- `src/pages/dashboard.rs`
  - `section_heading(title, cx)`：小字半粗、弱化色（对应源站 `text-xs font-semibold text-white/40`）。
  - `report_panel(title, note, content, cx)`：`p_3`、圆角、边框、`accent.opacity(0.03)` 底的区块容器，内部为标题 + 说明（`gap_1`）与内容（`gap_3`）。
  - `scenes_section`：
    - 正常（`scene_rows` 非空）：最外层为引导行 + `report_panel`；内容列依次为（可选）机房封顶提示条（橙 500 边框 30% / 底 10% / 橙 200 文字）、卡片换行网格。卡片宽 `SCENE_WIDTH = 168`，居中纵向排列：名称 `text_sm font_medium foreground(0.8)`、实心星行（琥珀填充 + 前景 15% 剩余）、结论药丸（`px_2 py_0p5 rounded_full`，同色 10% 底）、`cap` 存在时橙色小字 `cap_tag_hex` 80%。
    - 证据不足（`scene_rows` 空且 `insufficient_evidence || !scored()`）：单卡容器，标题 `SCENARIO_TITLE` + `scenario_insufficient()`。
    - 旧缓存（有 `scenes`）：沿用 `items_view`。
  - `services_section(title, note, items, cx)`：`items` 为空返回 `None`；卡片宽 `SERVICE_WIDTH = 168`，中性卡片（边框 `theme.border`、底 `accent.opacity(0.02)`、`py_3`、无水平内边距），名称居中，药丸 `flex items-center gap_1 px_3 py_1 rounded_full`、同色 10% 底，标记与文案同色 `text_xs font_semibold`，长文案在药丸内换行。
  - `media_section`：`media` 中任一项不是「未知 / 未测 / — / 空」时走 `services_section(MEDIA_TITLE, &media_note(country), ...)`；否则返回单独说明段（带边框 `p_3`、`text_sm`、弱化色）显示 `media_collapsed()`。

## 状态归属与数据流

- `Report` 仍是唯一数据源，由 `features/ipok` 从接口或缓存读出并保存在全局 `IpReportState`；界面不新增状态、不发请求。
- 数据流：`fetch()` → `Wire` → `Report { country_name, insufficient_evidence, scene_rows, services, media, … }` → `report_view` → `scenes_section` / `services_section` / `media_section`。所有新增字段可选，旧 `last-report.json` 直接可读。

## 布局与尺寸

- 概览报告卡内宽约 350–360pt（含外层 p-4 与滚动条）；新面板再内缩 `p_3`。卡片固定宽 168，两列加 `gap_2` 共 344，保证两列不换行；窄窗口下自动换行不溢出。
- 不引入响应式测量；与上一轮一致用固定宽度换行网格。

## 空态与错误态

- `scene_rows` 空且证据不足 → 源站证据不足说明卡；`scored` 但无场景且无旧列表 → 不渲染场景区块。
- `services` 空 → 不渲染 AI 服务区块。
- 流媒体全未知或空 → 渲染折叠说明段（与源站一致）；旧缓存没有 `media` 时同样显示该说明，不显示假项目。
- `country_name` 缺失（旧缓存）→ 说明行省略括号。

## 测试策略

- `features/ipok` 单测：`country_name` 从 fixture 读取；`ai_note` / `media_note` 带与不带归属地的完整文案；`scenario_note` / `scenario_cap_note` / `scenario_cap_tag` / `scenario_insufficient` / `media_collapsed` 文案；`status == "insufficient"`（即使 `scoreAvailable = true`）时 `insufficient_evidence = true` 且 `scene_rows` / `scenes` 为空；`datacenter_capped` 对「机房封顶」/ `datacenter` / `None` 的判定。
- `pages/components/ip_report.rs` 单测：新增色值常量；既有 `scene_hex` / `status_hex` / `status_mark` 断言保持。
- 门禁：`scripts/check.ps1` 四项（fmt / check / test / clippy）实跑并记录退出码。
- 真机：隔离 `APPDATA`（`.tools\probe-appdata`）与 debug 构建，用夹具覆盖：① 完整报告（场景 + AI + 流媒体）；② 证据不足（无 score、无 scene_rows）；③ 流媒体全未知（折叠说明）；④ 场景带机房封顶。PrintWindow 截图逐段核对；不动 release 实例与内核进程。

## 风险

- 卡片宽度接近两列上限，若实际内宽更小会换行成单列：验收时截图确认，必要时把固定宽降到 160。
- `Accept-Language` 本地化实测只验证了 `geo.country` / `geo.city` 变中文；其它字段映射以 key / 颜色为主，不受语言影响。验证请求消耗了 2 次自查额度（剩余 17）。
