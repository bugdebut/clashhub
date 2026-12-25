# 托盘触发的面板点击外部自动隐藏设计

## 1. 现状与根因

`PanelView::render` 通过 `cx.observe_window_activation` 在“曾经激活过且现在失活”时收起面板（`src/panel.rs`）。

- 状态浮窗右键打开面板：右键发生在程序自己的浮窗窗口上，程序进程已是前台，面板以 `focus: true` 打开后能成为系统前台窗口，因此点击外部会失焦收起。
- 托盘左键打开面板：点击发生在任务栏，程序进程不在前台，Windows 前台锁阻止 `ShowWindow` / `SetForegroundWindow` 把面板带到前台，面板的 `was_active` 始终为 `false`，失焦回调永不触发，点击外部不会收起。
- 若用户先点击面板内部，面板会被系统激活（实测真实点击后面板窗口成为 `GetForegroundWindow()`）；此时点击托盘图标会让面板先失焦收起，随后托盘左键抬起事件又调用 `panel::toggle` 重新打开，形成竞态。

## 2. 方案

Windows 上不再依赖窗口激活状态，改为面板打开期间安装进程级低级鼠标钩子（`WH_MOUSE_LL`）判断“面板外按下”：

- 钩子安装在独立线程（`panel-outside-click`），线程先 `PeekMessageW` 建立消息队列，再 `SetWindowsHookExW(WH_MOUSE_LL, ..., None, 0)`，运行 `GetMessageW` 循环；`Watcher` 的 `Drop` 向该线程 `PostThreadMessageW(WM_QUIT)`，线程退出前 `UnhookWindowsHookEx` 并清空线程局部状态。
- 钩子回调只处理按键按下消息（`WM_LBUTTONDOWN` / `WM_RBUTTONDOWN` / `WM_MBUTTONDOWN` / `WM_XBUTTONDOWN` 及对应双击消息），取 `MSLLHOOKSTRUCT.pt`（物理屏幕像素）。其余消息立即 `CallNextHookEx`。
- 判定为“不是外部点击”的情况（满足任一即忽略）：
  1. 点落在面板窗口矩形内（`GetWindowRect(panel_hwnd)`）；
  2. `WindowFromPoint(pt)` 命中面板窗口本身或其弹出窗口：沿 `GetParent` 向上遍历（弹出宿主里 `GpuiFast::PopupInput` 的父是 `GpuiFast::Popup`，再父是面板 `GpuiFast::Window`；子菜单的输入窗口再经由上一级输入窗口/视觉窗口回到面板），链上出现面板窗口句柄即归属面板；
  3. 点落在托盘图标矩形内（`tray::icon_rect`，物理像素，与钩子坐标一致），交给托盘图标的点击事件按既有 `panel::toggle` 切换。
- 其余按下判定为外部点击，通过 `futures::channel::mpsc::unbounded` 发送一次信号；主线程 `cx.spawn` 任务接收后调用 `close_by_outside_click`：取出 `PanelTarget.window`、释放监听（停钩子线程）、`window.remove_window()`、`features::panel::set_visible(cx, false)`、`crate::app::sync_core_stats(cx)`，与既有关闭路径一致。

## 3. 状态与生命周期

- `PanelTarget` 新增（仅 Windows）`outside: Option<outside_click::Watcher>`。
- 面板打开完成（`opening.await` 的 `Ok` 回调）时：通过 `EnumWindows` 在宿主进程内找类名 `GpuiFast::Window` 且标题为空的可见顶层窗口作为面板句柄（宿主的浮窗标题为 `ClashHub floating status`，主窗口在独立进程），读取托盘矩形，启动监听与接收任务。
- 面板通过 `toggle_at` 关闭时清空 `outside`（释放钩子线程）；通过外部点击关闭时同样清空；面板重开时重新安装。
- Windows 的 `PanelView` 不再注册 `observe_window_activation`（相关字段与订阅仅在非 Windows 编译），避免“托盘点击先失焦收起再被托盘事件重开”的竞态；macOS/Linux 保持原失焦逻辑。Windows 下 Alt+Tab 等非鼠标切换窗口不再收起面板（需求只针对点击外部，此为取舍）。

## 4. 测试与验证

- `outside_click.rs` 单测：`PixelRect::contains` 边界（内/边界/外）、按键消息分类（按下/双击为真，抬起/移动等为假）、托盘矩形排除。
- `scripts/check.ps1` 四项门禁。
- 隔离 `.tools/verify/appdata` + 独立 mihomo 管道运行调试构建：
  - 托盘消息触发打开面板（不激活）；
  - 真实鼠标点击面板内部空白/控件 → 面板仍可见；
  - 打开出口组节点菜单，探测 `WindowFromPoint` 父链确认为 `PopupInput → Popup → Window`，真实点击菜单项 → 面板仍可见；
  - 真实鼠标点击桌面/其他窗口 → 面板隐藏（检查窗口不再可见、日志记录）；
  - 再次通过托盘打开，真实点击托盘图标矩形 → 面板按托盘事件切换关闭，不出现“先收起又重开”。
  - 截图保存到工作树 `.tools/`。
