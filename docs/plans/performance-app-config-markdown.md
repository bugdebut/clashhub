# 规划：交互性能、程序配置与 Release Markdown

## 目标

改善 Mihomo 配置页输入、页面滚动和 Release 弹窗的卡顿感；让“程序配置”页使用 `src/config/default.yaml` 的 `application` 段；将 mihomo 版本说明从纯文本改为 Markdown 渲染；最后交给用户做体验验证。

## 验收标准

1. Mihomo 文本和逐行数组输入在快速连续输入时不同步写盘、不逐键刷新整窗；暂停输入后自动保存，离散控件和 reset 立即保存。
2. Release Dialog 使用 Fade 入场；打开、展开、滚动和关闭保持状态正确。
3. `page.settings` 展示并持久化 `theme`、`auto-launch`、`silent-launch`；`theme` 立即应用并支持重启恢复。`auto-launch` / `silent-launch` 明确标注为仅保存配置，不宣称系统行为已完成。
4. 版本说明通过 GPUI Kit TextView Markdown 渲染，空说明保留提示。
5. 测试、Clippy、构建和隔离 HOME 实际运行验证通过；不触发真实下载。
6. 页面 ID 不变，UI map、架构、README 和现有设计文档同步。

## 受影响范围

- `page.settings`：`src/pages/settings/application_settings.rs`、`src/pages/settings/mod.rs`。
- `page.mihomo`：`src/features/mihomo_config/mod.rs`、`src/pages/settings/global_settings.rs`。
- `page.core` / Release：`src/pages/settings/release_modal.rs`。
- `shell.main_menu`：`src/ui/main_menu.rs`。
- 新增：`src/features/config_support/`、`src/features/application_config/`。
- 启动与构建：`src/main.rs`、`src/app.rs`、`Cargo.toml` dev profile。

## 实施步骤

1. 抽取共享 YAML 工具，保持 Mihomo 行为兼容。
2. 新增 ApplicationSettings、程序配置页和主题应用/持久化。
3. 将 Mihomo 文本输入改为防抖保存，保留错误可见性。
4. Release Dialog 改 Fade，版本说明改 TextView Markdown。
5. 增加配置测试并运行完整质量门禁。
6. 更新 README、架构、UI map、技术栈和现有设计文档。
7. 在隔离 HOME 中验证页面、主题、保存和 Markdown，再提供用户验证清单。

## 风险与回退

- 防抖窗口内极短输入后立即退出可能未落盘；离散控件立即保存，防抖仅用于连续文本输入。
- `opt-level = 1` 会略微增加部分编译成本；若体验收益不足，可只回退 Cargo profile。
- Markdown 解析成本仅在展开 Release 时产生；若大版本说明仍卡顿，再考虑截断或虚拟化。
