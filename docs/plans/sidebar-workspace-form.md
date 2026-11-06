# 规划：Sidebar 导航、全尺寸工作区与 Form 设置布局

## 目标

将左侧导航迁移到 GPUI Kit Sidebar，建立新的页面层级；让 Workspace 只负责全尺寸页面托管；将 Mihomo 配置迁移到紧凑、响应式的 GPUI Kit Form。

## 验收标准

1. 菜单顺序为：首页、代理、订阅、调试（连接、日志、测试）、设置（程序配置、规则配置、内核管理、Mihomo 配置）、关于。
2. 顶级菜单组可展开/收起，子项路由和选中状态正确；设置页不再出现内部第二套导航。
3. Workspace 撑满可用宽高且不添加页边距，各页面自行管理内边距。
4. Mihomo 配置使用 Form/Field 横向标签，宽窗口两列、窄窗口一列；现有编辑、数值步进、恢复默认和版本弹窗不回归。
5. 新页面具有稳定 ID 和独立模块；未要求的业务功能只提供明确空状态。
6. 页面 ID 测试、既有配置测试和完整质量门禁通过，并实际验证菜单、布局和关键交互。

## 受影响 ID

- Shell：`shell.sidebar`、`shell.workspace`。
- 保留：`page.dashboard`、`page.initialization`、`page.projects`、`page.tasks`。
- 重定位：`page.settings` 对应程序配置。
- 新增：`page.proxy`、`page.subscriptions`、`page.connections`、`page.logs`、`page.tests`、`page.rules`、`page.core`、`page.mihomo`、`page.about`。

## 模块与步骤

1. 扩展 `src/pages/mod.rs` 和页面模块，增加 ID 映射测试。
2. 用 Sidebar/SidebarMenu/SidebarMenuItem 重构 `src/ui/sidebar.rs`。
3. 移除 `src/ui/workspace.rs` 宿主留白，并沿 App/Shell/Workspace/Page 传递 Window。
4. 拆分程序配置、规则配置、内核管理和 Mihomo 配置，保留 Release modal 与下载状态。
5. 在 `global_settings.rs` 使用 Form/Field，迁移四类控件并增加整页 reset。
6. 更新 README、架构、UI map、`ui-regions.json` 和旧设置设计文档。
7. 执行 rustup 工具链检查、fmt、check、test、clippy，实际点击全部导航并验证宽窄布局与设置交互。

## 风险与非目标

- 不实现代理、订阅、调试、规则配置的实际业务。
- Projects/Tasks 只从新菜单移除，不删除既有模块。
- 数值字段保留组合控件，避免 GPUI Kit 原生 NumberInput 的无障碍重复焦点崩溃。
- GitHub Release 的外部限流不属于本次导航回归。
