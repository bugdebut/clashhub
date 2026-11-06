# 设计：GPUI Kit 主题模式与图标资源

## 状态与数据流

主题状态由 GPUI Kit 的全局 `Theme` 持有，不复制到 `App`。主菜单读取 `cx.theme().mode`，点击时计算另一模式并调用 `Theme::change(mode, None, cx)`；框架负责同步窗口和刷新组件。

## UI 边界

- `shell.main_menu`：标题、右侧主题图标按钮，无页面导航。
- `shell.sidebar`：标准 Button 的 primary/ghost 样式，容器使用 sidebar token。
- Shell、状态栏和页面：使用 background/foreground/muted/border/card 等语义 token。
- 状态色保留 success/danger/info 等语义用途；进度条使用 primary。

## Lucide 资源

通过 `gpui_kit::assets` 重导出接口调用 `icon_assets!(ExtraIcons, [Sun, Moon])` 创建按需资源，项目不直接依赖 `gpui-kit-assets`。`AppAssets::load/list` 先查 ExtraIcons，再回退默认 `Assets`，在 `main.rs` 注册。不得改成 `AllAssets`，避免嵌入完整目录。

## 测试策略

编译验证图标枚举、AssetSource 和主题 API；现有单元测试回归业务逻辑。视觉对比度与鼠标切换需要后续在浅色/深色模式手动检查，本任务不虚报自动验证。
