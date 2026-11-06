# 设计：Sidebar、Workspace 与设置 Form

> 历史设计。程序配置页当前已按 `application` 段实现，见 `performance-app-config-markdown.md`；本文件保留导航、Workspace 和 Form 布局决策。

## 导航与页面边界

`App.current_page` 仍是唯一路由状态。`shell.sidebar` 仅渲染 GPUI Kit Sidebar 并更新路由；调试和设置父项只控制展开状态，子项才对应页面。`shell.workspace` 只做全尺寸页面托管，不包含页边距或页面业务。

`page.settings` 保留原 ID 并改为程序配置。内核管理和 Mihomo 配置分别使用 `page.core`、`page.mihomo`；设置模块内的 internal Settings/Sidebar 被移除。初始化页继续作为系统流程页，Projects/Tasks 保留代码但不出现新菜单中。

新普通页面使用共享空状态组件，但每个 Page 仍有独立模块。关于页展示应用和版本信息，不把空状态描述为已完成业务。

## 页面尺寸与 Form

Window 沿 App → Shell → Workspace → Page 传递。普通页面自行设置 `p_6`；设置页面使用完整高度的页头加滚动内容区，不由 Workspace 再加外框。

Mihomo 配置按 YAML 分组生成 Form：标签使用 `Axis::Horizontal`，固定紧凑标签宽度；窗口达到宽屏阈值时 `columns(2)`，否则 `columns(1)`。长文本和 URL 字段跨全部列，避免输入区过窄。Form 只负责布局，应用继续拥有配置值与重置行为。

## 配置状态

`MihomoSettings` 作为 GPUI Global 保存字段元数据、默认值、有效配置和稀疏覆盖文件路径。文本、逐行数组和数值输入使用 keyed state；修改自动保存到 `settings.yaml`，整页 reset 恢复 YAML 默认并清空覆盖项。

数值字段继续使用 Input 与不可聚焦加减按钮的组合，避免原生 NumberInput 在无障碍模式下重复声明焦点。

## 错误与空状态

- 程序配置、规则配置和未实现的新业务页显示明确的“暂无可配置项/功能尚未实现”。
- 内核管理保留当前版本读取失败、Release 加载/重试、下载进度和安装结果。
- 嵌入 YAML 解析失败仍在启动时报告，不生成空白配置页。

## 测试策略

- 单元测试覆盖新 Page ID/标题以及 Mihomo 整页重置。
- 质量门禁执行 fmt、check、test 和全目标 Clippy。
- 实际运行覆盖所有菜单项、组展开/收起、深浅色选中状态、设置无宿主留白、宽窄 Form 列数、四类字段编辑/重置和版本弹窗。
