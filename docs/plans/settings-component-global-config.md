# 规划：设置组件与 Mihomo 全局配置

> 历史计划。数组编辑、持久化和运行时配置要求已由 `gpui-kit-mihomo-persistence.md` 及 ADR 0006 取代。

## 目标

修复 `page.settings` 的版本选择按钮无响应问题，使用 GPUI Kit Settings 组件重构设置页，并在内核设置之后提供由 `src/config/default.yaml` 的 `mihomo.root` 内容驱动的“全局设置”页面。

## 验收标准

1. 点击“版本选择”可打开发行版 modal，原有加载、展开、下载、关闭与重试交互保持可用。
2. 设置相关页面使用 GPUI Kit Settings/Form 组件；后续导航改造将原六段内部导航拆为程序配置、规则配置、内核管理和 Mihomo 配置独立页面。
3. “Mihomo 配置”按嵌入的默认 YAML 生成字段；布尔值使用 Switch，文本和数组使用 Input，枚举使用 Dropdown，数值使用 GPUI Kit Input 与加减按钮组合并限制最小值为 0。
4. 嵌套映射形成分组；数组以英文逗号分隔编辑；字段读写同一份运行中配置，页面重置可恢复 YAML 默认值；宽屏两列、窄屏一列。
5. 最终导航新增独立页面 ID，但不引入新第三方依赖；本次不写回 YAML、不宣称同步到正在运行的内核。
6. 解析器与配置读写有单元测试，质量门禁实际执行。

## 受影响页面与模块

- `page.settings`、`page.rules`、`page.core`、`page.mihomo`：`src/pages/settings/{mod.rs,rules.rs,core.rs,global_settings.rs,release_modal.rs}`。
- 新配置能力：`src/features/mihomo_config/`，由 `src/main.rs` 在开窗前初始化。
- `src/app.rs` 继续拥有 Release modal、加载和下载状态；GPUI 全局只持有配置值，不持有 UI 任务。

## 非目标

- 不实现应用、系统代理、TUN、DNS 的真实配置。
- 不枚举系统网卡；`interface-name` 的 YAML 默认值是字符串且注释同时要求选择控件，本次按文本输入处理。
- 不持久化配置、不实现内核热更新。

## 风险

- 默认 YAML 是受限结构，解析器仅覆盖当前使用的映射、数组、标量和注释，不作为通用 YAML 解析器。
- 输入框逐字更新运行中配置，非法文本不会被静默改写；数值输入应用最小值限制，步进按钮不会低于最小值。
- GPUI Kit 0.8.1 原生 NumberInput 的无障碍焦点声明会在点击步进按钮时崩溃，因此在 Form/Field 内以 Input、InputState 和不可聚焦的加减按钮组合实现数值控件。
- 发行版按钮必须取得 Base Root 内的 `App` 实体，不能使用 `Window::root::<App>()` 直接向下转换。

## 验证

`cargo fmt --check`、`cargo check`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings`，以及 macOS 上设置页切换、版本选择、全局字段编辑、数值步进与恢复默认的实际运行验证。
