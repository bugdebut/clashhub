# 规划：设置页导航修复

## 目标与验收

修复 `shell.sidebar` 点击“应用设置”不切换页面的问题。所有侧栏入口改用 GPUI Kit 标准 Button，点击后更新 `App::current_page`，设置页显示五个设置区，当前入口有选中状态。

## 范围

- `shell.sidebar` / `src/ui/sidebar.rs`
- 保持 `page.settings`、其他页面 ID 和主菜单不变。

## 测试与风险

执行格式、编译、测试和 Clippy。桌面自动点击能力本会话不可用，因此不宣称已完成手动 UI 验证。
