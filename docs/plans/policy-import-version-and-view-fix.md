# 策略导入导出结构校验与策略视图开关修复

## 规划

**目标**

1. 策略配置导入导出不再单纯比较版本号，改为校验数据结构：只有结构兼容的文件才能导入；配置结构发生过破坏性更新（含旧结构）或来自更新版本、结构不兼容时拒绝导入并说明原因。导出文件继续写入当前 `FILE_VERSION`。
2. 修复分流策略页「策略视图」标签的「只看有连接的链路」开关：打开后能按当前连接展示完整链路，而不是空图。

**事实与根因**

- 版本校验：`src/features/policy_presets/mod.rs` 的 `PolicyConfig::from_yaml` 原仅拒绝 `config.version > FILE_VERSION`，`version` 带 `#[serde(default = "default_version")]`，缺版本号被当当前版本，旧版本也被接受；用户无法保证各端版本号对齐，因此改为校验文件结构。
- 策略视图开关：`src/pages/policy_groups/view.rs` 的 `only_active_flow` 只保留 `link.connections > 0` 的链路；`view::render` 从全局 `ConnectionsReader.state.connections` 读取连接；但 `src/app.rs` 的 `enter_page` 只在 `Page::Connections` 调用 `start_connections`。从导航直接进入「分流策略 → 策略视图」时连接列表为空，链路全被过滤，页面显示空状态。`Page::shows_connections` 已把 `Page::PolicyGroups` 算作展示连接的页面，但只用于重绘。

**验收标准**

- 结构兼容的策略文件（含版本号不同但结构完全兼容、以及只做向后兼容新增的旧文件）可正常导入；导入后版本规范化到 `FILE_VERSION`，导出继续写当前版本。
- 结构不兼容被拒绝且错误说明原因：未知字段（根/嵌套/rule_set/rule-providers）、缺失必填字段、字段类型或枚举值非法、分区形状不对、版本号缺失/非法/为 0；拒绝时不清空或覆盖现有策略。
- 导入对话框预览、导入保存、策略管理列表读取、应用预设、导出预设都走同一 `PolicyConfig::from_yaml` 校验。
- 进入分流策略页（含直接点侧栏进入）会启动连接读取；策略视图开关打开后，有连接时图上有完整链路（规则 → 策略组 → 出口 → 节点），无连接时显示空状态；关闭开关恢复显示全部链路。
- `scripts/check.ps1` 四道检查退出码如实报告；新增/更新单测覆盖结构校验与版本写入。

**影响的页面 / 区域 ID**

- `page.policy_groups`：策略视图标签页与策略管理里的导入、导出流程；不新增或改名页面/区域 ID。
- 不涉及 shell 区域与 `ui-regions.json` 结构变化。

**影响模块**

- `src/features/policy_presets/mod.rs`：递归结构校验、版本号元数据校验与规范化、反序列化错误包装、测试。
- `src/app.rs`：进入页面时按 `page.shows_connections()` 启动连接读取。
- `src/pages/policy_groups/view.rs` / `src/features/policy_groups/mod.rs`：复核开关过滤与注释，不改变默认行为。
- 文档：本计划、设计、`docs/ui-map.md`、`docs/architecture.md`、`CHANGELOG.md`。

**测试**

- 单元测试：`a_file_of_another_version_with_the_same_structure_is_imported`、`a_file_without_a_version_is_refused`、`a_file_of_an_invalid_version_is_refused`、`a_file_of_a_zero_version_is_refused`、`an_exported_file_records_the_current_version`、`a_file_with_an_unknown_section_is_refused`、`a_file_with_an_unknown_field_in_a_rule_is_refused`、`a_file_with_an_unknown_field_in_a_rule_set_is_refused`、`a_file_missing_a_required_field_is_refused`、`a_file_with_an_unknown_kind_is_refused`、`a_file_whose_section_has_the_wrong_shape_is_refused`；沿用现有 `only_active_flow` 与 `shows_connections` 测试。
- 门禁：`pwsh -NoProfile -File scripts/check.ps1`。

**风险与权衡**

- 未知字段一律拒绝：未来新增字段（即使向后兼容）在旧程序里也会被当作结构不兼容拒绝，这是「破坏性更新不允许导入」的保守选择；`dns` 分区按既有设计保持开放（mihomo 选项随内核版本变化）。
- 手写文件缺少版本号或版本号不是正整数会被拒绝；版本号兼容但结构不兼容的文件仍按结构拒绝。
- 策略页开始读取连接后，在该页停留期间多一条 `/connections` 读取；页面本来就为重绘连接纳入 `shows_connections`，且切换页面不会关闭读取（窗口关闭时统一停止），与连接页行为一致。
