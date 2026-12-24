# 托盘触发的面板点击外部自动隐藏

## 目标

面板（`shell.panel`，`src/panel.rs`）由系统托盘图标触发打开时，点击屏幕其他位置自动隐藏，与状态浮窗右键触发的面板行为一致。

## 验收标准

- 从系统托盘左键触发的面板：点击面板之外的任意位置（桌面、其他程序窗口、任务栏空白处等）即隐藏面板。
- 以下点击不算外部点击，不得收起面板：
  - 面板窗口内部（含滚动条、开关、按钮、列表行与空白留白）；
  - 面板弹出的下拉菜单与子菜单（节点菜单及其子级 `GpuiFast::Popup` / `GpuiFast::PopupInput` 窗口链）；
  - 再次点击托盘图标本身（点击托盘图标仍按既有行为切换面板开关）。
- 状态浮窗右键触发的面板行为与托盘触发一致：内部/菜单/托盘点击不隐藏，外部点击隐藏。
- 点击外部收起后，面板状态（`PanelTarget.window`、`features::panel::set_visible`、`sync_core_stats`）与既有关闭路径一致，不残留窗口或监听线程。
- 不改变面板定位、控制区与策略组功能；`scripts/check.ps1` 四道门禁全部退出码 0。
- 隔离数据目录运行验证：托盘触发打开 → 面板内部点击不隐藏 → 节点菜单与子菜单点击不隐藏 → 点击外部隐藏 → 再点托盘图标切换面板，并保留截图。

## 影响范围

- 区域 ID：`shell.panel`（不变）。
- 代码：`src/panel.rs`（`PanelTarget` 增加 Windows 外部点击监听句柄、关闭路径清理、Windows 下停用失焦关闭、新增监听启动与外部点击关闭函数）、新增 `src/panel/outside_click.rs`（Windows 低级鼠标钩子与窗口归属判定 + 单测）。
- 文档：本计划、`docs/designs/panel-outside-click.md`、`docs/ui-map.md`、`docs/features-detail.md`、`docs/architecture.md`、`CHANGELOG.md` Unreleased。

## 风险

- 面板由托盘触发时并未取得系统前台激活（Windows 前台锁），因此现有 `observe_window_activation` 失焦关闭不会触发；而点击面板内部后窗口会被系统激活，此时点击托盘会让面板先失焦收起、再由托盘点击重开。Windows 改用显式外部点击判定并停用失焦关闭，避免这一竞态。
- 低级鼠标钩子回调运行在独立线程，需要避免阻塞：回调只做 Win32 查询（窗口矩形、`WindowFromPoint` 与父/所有者链、托盘矩形）并通过无界通道唤醒主循环关闭面板。
- 托盘图标矩形来自 `tray_icon::rect()`（物理像素），与钩子坐标一致；图标在溢出区时矩形由系统报告，仍按该矩形排除。
- 外部点击关闭使用独立线程安装 `WH_MOUSE_LL`，面板每次打开安装、关闭时通过 `WM_QUIT` 退出并 `UnhookWindowsHookEx`；安装失败只记录警告，不影响面板其余功能。
- macOS/Linux 保留原有 `observe_window_activation` 路径（菜单栏失焦关闭已工作），本轮不改其行为。
