# 设计：Settings 组件与全局配置数据流

> 历史设计。当前实现使用 serde_yaml、逐行 Textarea 和 `settings.yaml` 持久化，见 `gpui-kit-mihomo-persistence.md`。

## 组件边界

- `features/mihomo_config`：解析嵌入的 `default.yaml`，产出有序分组/字段元数据、默认值与当前值；不依赖 UI。
- `pages/settings/global_settings.rs`：将字段元数据映射为响应式 Form/Field；Switch、Input、Dropdown 使用 GPUI Kit 原生字段，数值字段使用 Input、InputState 和加减按钮组合。
- `pages/settings/core.rs`：独立的内核管理页，包含当前版本、版本选择及安装状态；通过 Base Root 的应用视图取得 `App` 实体。
- `pages/settings/mod.rs`：独立的程序配置页，不再拥有六段内部导航；Release modal 由页面分发层组合。
- `release_modal.rs`：保留现有发行版流程，交互按钮统一改用 GPUI Kit Button。

## 状态与数据流

启动时 `main.rs` 调用 `mihomo_config::init(cx)`，将 `MihomoSettings` 注册为 GPUI Global。它保存从 YAML 得到的分组元数据和 `BTreeMap<String, ConfigValue>` 当前值。字段 getter 按路径读值，setter 按路径更新；控件自身负责可见状态更新，不在每次写入时强制 `refresh_windows`。所有字段提供 YAML 默认值，Mihomo 配置页的 reset 因而可恢复默认配置。

解析只处理 `mihomo.root`：根级叶子进入“基础设置”，嵌套映射各成一个分组，空映射不生成无意义字段。YAML 空数组显示为空输入，数组显示为逗号连接文本。枚举选项按字段路径提供中文标签；未标注选项的字符串保持输入框。Form 使用横向标签，宽屏两列、窄屏一列，文本字段跨全部列。

数值字段以 `window.use_keyed_state` 保存 InputState 和已解析值。直接输入仅接受可解析数值并应用最小值；加减按钮同步更新 Global 与输入框。未使用原生 NumberInput，因为其外层 InputBase 与内部 Input 在 GPUI 0.3.10 无障碍路径重复声明焦点，实际点击“+”会触发 `set_focus called more than once in a single frame`。组合控件沿用 GPUI Kit 组件并令步进按钮不可聚焦，避免该问题。滚动区使用 keyed ScrollHandle，字段更新不会重置滚动位置。

## 错误与空状态

- 嵌入 YAML 在启动时解析，结构不合法会带配置错误信息立即失败，避免空白设置页。
- 类型不匹配的字段路径在开发期由测试和调试断言发现；setter 不静默把值改成其他类型。
- 程序配置、规则配置以及未实现的新业务页显示明确空状态。
- Release 加载失败、无版本、无说明和下载失败沿用现有可见状态。

## 测试策略

- 单元测试：根字段数量与顺序、布尔/字符串/数值/数组/嵌套字段解析、页面所需字段完整、配置 setter 与重置默认值。
- 编译验证 Form/Field 布局和 Base Root 到 `App` 的实体访问。
- 运行应用验证版本选择打开/关闭 modal、Sidebar 页面切换、Switch/Dropdown/Input 读写、数值加减、滚动位置以及整页恢复 YAML 默认值。
- 不写回用户配置，不在自动测试中触发真实内核下载。
