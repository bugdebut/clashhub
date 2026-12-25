# 设计：策略配置结构校验与策略视图开关修复

对应计划：`docs/plans/policy-import-version-and-view-fix.md`。范围：`page.policy_groups`（策略视图标签、策略管理导入导出）。

## 1. 策略配置结构校验（`features/policy_presets`）

### 语义

- `FILE_VERSION: u32 = 1` 是当前程序导出时写入的格式版本；导入不再要求版本号等于 `FILE_VERSION`。
- 兼容性由文件结构决定：根与各分区必须是已知字段集合、已知形状，字段类型/枚举值/必填字段由 serde 反序列化校验。结构兼容则导入（即使版本号不同），导入后版本规范化为 `FILE_VERSION`；结构不兼容（未知字段、缺必填字段、类型或枚举非法、分区形状不对）则拒绝并说明原因。
- 版本号作为元数据仍须存在且为正整数：缺失/为 0/非数字/超范围拒绝；仅版本号不同不拒绝。
- `dns` 分区按既有设计保持开放键集合（mihomo 选项随内核版本变化），只校验它必须是映射。

### 实现

- `PolicyConfig::from_yaml(text)`：
  1. `serde_yaml::from_str::<serde_yaml::Value>(text)`，YAML 解析失败返回「配置文件无法解析为 YAML：…」；
  2. `check_structure(&raw)`：根映射、根/分区已知键、列表与映射形状、嵌套 `conditions` / `params` / `members` / `rule_set` / `rule-providers` 键集合，以及 `check_file_version`；失败返回「配置文件结构不兼容（…），不能导入」；
  3. `serde_yaml::from_value::<PolicyConfig>(raw)`，字段类型、枚举变体、必填字段错误包装为「配置文件结构不兼容（配置可能来自更新版本或已发生破坏性更新：…），不能导入」；
  4. `config.version = FILE_VERSION` 规范化；
  5. 继续剔除 DNS 节点 nameserver 与回填 rule-providers。
- 已知键集合：根 `version/name/geo/dns/exit-groups/policy-groups/rule-providers/rules`；`geo` 六个 kebab-case 字段；	exit group `id/name/combinator/conditions/enabled/position/kind/nodes/params/icon`；condition `field/operator/value`；params `url/interval/tolerance/lazy/strategy`；policy group `id/name/kind/params/enabled/position/members/icon/default_selected`；member `source/reference/name`；rule set `kind/url/behavior/format/interval/path/payload`；rule `id/kind/value/target/enabled/no_resolve/src/rule_set/position`。
- 导出：`PolicyConfig::capture` 与内置 `default_policy::preset` 继续写入 `FILE_VERSION`，`to_yaml` 保留 version 字段。
- 调用方无需改动：`app::import_policy_config`、`policy_presets::store::list`、`app::apply_policy_preset`、`app::export_policy_preset`、导入对话框 `presets::read_file` 都经 `from_yaml`，拒绝时沿用现有错误展示路径，不会写入数据库或文件。

### 测试

- 版本兼容：`a_file_of_another_version_with_the_same_structure_is_imported`（`FILE_VERSION + 1 / +7 / 若大于 1 的 -1` 均导入并规范化为 `FILE_VERSION`）、`an_exported_file_records_the_current_version`。
- 版本元数据：`a_file_without_a_version_is_refused`、`a_file_of_an_invalid_version_is_refused`、`a_file_of_a_zero_version_is_refused`。
- 结构不兼容：`a_file_with_an_unknown_section_is_refused`、`a_file_with_an_unknown_field_in_a_rule_is_refused`、`a_file_with_an_unknown_field_in_a_rule_set_is_refused`、`a_file_missing_a_required_field_is_refused`、`a_file_with_an_unknown_kind_is_refused`、`a_file_whose_section_has_the_wrong_shape_is_refused`。
- 既有往返与旧格式用例：`a_configuration_survives_the_round_trip_through_a_file`、`a_file_that_keeps_the_rule_set_in_the_rule_is_read_as_it_is` 等继续通过。

## 2. 策略视图开关（`app::enter_page`）

### 根因

- 策略视图的链路宽度与「只看有连接的链路」过滤依赖全局 `ConnectionsReader.state.connections`，它由 `app::start_connections` 启动读取。
- `enter_page` 只在 `Page::Connections` 调用 `start_connections`；从侧栏直接进入 `Page::PolicyGroups` 时读取从未启动，连接为空，`only_active_flow` 把全部链路过滤掉，界面只剩空状态。
- `Page::shows_connections` 已经包含 `Page::PolicyGroups`（因为策略视图统计连接并需要随连接重绘），`start_connections` 的重绘条件也使用它，唯独进入页面时的启动条件漏了策略页。

### 实现

- `src/app.rs` 的 `enter_page` 把 `if page == Page::Connections { self.start_connections(cx); }` 改为 `if page.shows_connections() { ... }`，使「启动读取」和「随连接重绘」共用同一判定，直接进入策略页时就开始读取连接。
- 更新注释：策略视图把连接数计到链路宽度上，所以也需要连接流；连接页与策略页共用同一读取任务，窗口关闭时由现有 `stop_window_readers` 停止。
- 复核 `only_active_flow`：保留带连接链路及其完整前向链路；有连接时展示完整图，无连接时返回空图（空状态文案「还没有可画的策略」）。不改过滤算法。
- 修正 `features/policy_groups/mod.rs` 中 `view_only_active` 的过时注释（默认 `None` 表示显示全部链路，而非仅带连接链路）。

### 测试

- 现有 `pages::tests::only_the_pages_that_show_the_connections_are_redrawn_for_them` 断言 `Page::PolicyGroups.shows_connections()` 为真，成为启动与重绘共用的守卫。
- 现有 `policy_groups::view::tests` 覆盖 `only_active_flow` 在有连接时保留完整链路、无连接时为空图；本次不改过滤语义。
- 可选真机/渲染核对：进入分流策略 → 策略视图，打开开关后在有活动连接时看到链路而不是空图。

## 文档更新

- `docs/ui-map.md`：在 `page.policy_groups` 条目补充导入按结构校验文件、版本号不同但结构兼容可导入并规范化，以及策略视图依赖页面启动连接读取。
- `docs/architecture.md`：`features/policy_presets` 职责句补充结构校验。
- `CHANGELOG.md` Unreleased 新增本轮条目（门禁实际结果在运行后填入）。
