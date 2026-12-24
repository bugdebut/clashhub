# 面板顶部改为简报与内核设置两个 tab，移除菜单栏面板开关

## 目标

面板（`shell.panel`）顶部红框内的两块内容改成两个 tab，让策略组区域获得更多空间，并去掉程序设置（`page.settings`）里的“菜单栏面板”开关：

1. 第一个 tab **简报**：IP 综合报告、流量、内存三项固定全部显示（不再由配置开关决定）。
2. 第二个 tab **内核设置**：TUN、系统代理、模式、重载配置、重启核心与状态行，保持现有行为。
3. 策略组区域始终显示在 tab 内容下方，占据面板剩余高度，显示比改版前（固定 244）更多的分组行；列表虚拟滚动与滚动条留白保持不变。
4. 程序设置中删除“菜单栏面板”分组及 IP 综合报告 / 流量 / 内存三个开关，同时移除 `panel-items` 配置项及其读写与面板数据项开关逻辑。

## 验收标准

- 面板顶部显示“简报”和“内核设置”两个 tab，默认选中“简报”；点击可在两者之间切换，tab 内容随选中项切换。
- “简报” tab 固定显示 IP 综合报告、流量、内存三项，块间保留 1px 分隔线；点击报告仍打开主窗口概览。
- “内核设置” tab 显示 TUN、系统代理开关，规则/全局/直连模式，重载配置/重启核心按钮与固定高度状态行；切换、重载、重启等行为与改版前一致。
- 面板窗口高度保持 618；“简报” tab 下策略组可用高度约 341（改版前固定 244），“内核设置” tab 下约 409；策略组标题与刷新按钮、策略组列表/详情虚拟滚动、16px 滚动条留白列、出口组当前节点/测速/节点菜单均正常。
- 程序设置页不再出现“菜单栏面板”及 IP 综合报告 / 流量 / 内存开关；`panel-items` 配置项从默认配置与配置读写中移除，旧配置文件中残留的该键不影响启动。
- 拖盘/浮窗触发、点击外部隐藏、菜单/子菜单/托盘排除等既有面板行为不回退。
- 新增/更新单测覆盖 tab 标签与顺序、tab 对应的高度计算；`scripts/check.ps1` 四道门禁退出码全 0。
- 隔离数据目录运行验证并截图（浅色与深色，覆盖两个 tab 与设置页移除开关）；更新 `docs/ui-map.md`、`docs/features-detail.md`、`docs/architecture.md`、`CHANGELOG.md` Unreleased。

## 影响范围

- 区域 ID：`shell.panel`、`page.settings`。
- 代码：`src/panel.rs`（tab 栏、tab 状态、简报/内核设置内容与高度计算、策略组弹性高度、单测）；`src/features/panel/mod.rs`（移除 `PanelItem` / `ALL` / `enabled_items` / `set_item_enabled` 及单测）；`src/features/panel/groups.rs`（移除固定 `GROUPS_HEIGHT`，策略组由父布局分配高度）；`src/features/panel/controls.rs`（控制区常量保留）；`src/pages/settings/application_settings.rs`（移除“菜单栏面板”字段与 `panel_items_field`）；`src/features/application_config/mod.rs`（移除 `panel_items` / `set_panel_items`）；`src/config/default.yaml`（移除 `panel-items`）。
- 文档：本计划、`docs/designs/panel-tabs.md`、`docs/ui-map.md`、`docs/features-detail.md`、`docs/architecture.md`、`CHANGELOG.md`。

## 风险

- `TabBar` 下划线指示条与分隔线的对齐需要在实机截图上确认，必要时调整 tab 栏高度或内边距。
- 策略组改为弹性高度后根容器必须有确定高度与 `min_h_0` 链，否则虚拟列表不会滚动或会撑破面板；需在隔离运行中检查滚动条与展开详情。
- 移除 `panel-items` 后，旧 `settings.yaml` 中残留该键应被忽略；需保留兼容读取，不因未知键报错。
- 控制区与简报高度不同，切换 tab 时分隔线与策略组区域上下位置变化；面板窗口整体保持 618 不跳动。
