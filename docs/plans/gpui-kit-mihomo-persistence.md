# 规划：GPUI Kit 组件迁移与 Mihomo 配置持久化

> 结构更新：Mihomo 覆盖配置已提升为顶层结构，旧 `mihomo.root` 包装仅作为兼容读取路径；见 `docs/decisions/0007-subscription-sqlite-flat-mihomo-config.md`。

## 目标

将现有可替换的自定义 UI 全部迁移到 GPUI Kit 组件；统一通过 Icon 使用图标并移除直接 `gpui-kit-assets` 依赖；将 Mihomo 配置扩展为全局、DNS、TUN、NTP 四类，提供自动保存、默认配置深合并和正确滚动。

## 验收标准

1. Dashboard、初始化、空状态、内核管理、Release 弹窗等使用合适的 GroupBox、Progress、Empty、Settings、Dialog、Accordion、Button。
2. 所有图标通过 `gpui_kit::component::Icon` 和共享 `IconName` 使用，项目不再直接依赖 `gpui-kit-assets`。
3. `page.mihomo` 使用 Settings、SettingPage、SettingGroup/GroupBox、Form/Field；数值关联控件使用 InputGroup，数组使用逐行 Textarea。
4. 默认 YAML 按 Mihomo 官方 general/dns/tun/ntp 文档更新，四类字段和枚举完整可用。
5. 修改自动保存至系统应用数据目录的 `settings.yaml`；重启可恢复。稀疏自定义配置与默认配置深合并，并递归清除 null、空字符串、空数组、空映射，保留 false 和 0。
6. 读写错误可见，恢复默认清除覆盖项；配置文件原子写入，Unix 权限为 0600。
7. Settings 独占配置页滚动，滚轮、滚动条拖动、窗口缩放和编辑后位置正确。
8. 配置单元测试、完整质量门禁和 macOS 实际运行验证通过。

## 受影响 ID 与模块

- `page.mihomo`：`src/pages/settings/global_settings.rs`、`src/features/mihomo_config/`、`src/config/default.yaml`。
- 组件迁移：`page.dashboard`、`page.initialization`、`page.projects`、`page.tasks`、`page.core`、空状态页面和 Release 弹窗。
- 图标：`shell.main_menu`、`shell.sidebar`、`src/main.rs`、`Cargo.toml`、`Cargo.lock`。
- 不新增页面/区域 ID，不新增内核进程管理。

## 实施顺序

1. 用 serde_yaml Value 替代手写解析器，更新默认 schema 和字段元数据。
2. 实现稀疏覆盖保存、启动重载、深合并、空值清理、运行时配置和错误状态。
3. 使用 Settings/Form/GroupBox/InputGroup/Textarea 重建 Mihomo 页面，由 Settings 独占滚动。
4. 迁移 Icon 资源和其余自定义 UI，保留既有下载与 Release 行为。
5. 补充测试，更新技术栈、ADR、架构、README 和 UI 映射，执行完整验证。

## 风险与回退

- 配置可能包含 secret/TLS 私钥，不写日志或仓库，使用原子写入和 Unix 0600 权限。
- 损坏的自定义配置在启动时回退默认并显示警告，不立即覆盖原文件；后续用户保存会写回有效覆盖项。
- 空值清理只影响运行时配置，不移除 UI schema 字段。
- serde_yaml 上游维护风险记录在 ADR；仅移除项目直接 assets 依赖，上游传递依赖以实际 cargo tree 为准。
- 回退代码时保留用户 settings.yaml，不执行破坏性删除或格式迁移。
