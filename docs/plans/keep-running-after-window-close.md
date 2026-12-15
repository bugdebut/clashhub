# 关闭窗口后留在菜单栏 / 托盘

日期：2026-11-08

> 后续（2026-12-15）：静默启动（`silent-launch: true`、没有主窗口）现在也从启动第一刻起就是 Accessory，
> 不显示 Dock 图标，打开主窗口才切回 Regular；见 `docs/plans/dock-icon-and-memory-relief.md`。

## 目标

1. 关闭主窗口后，程序继续运行：macOS 上留在菜单栏，Windows 上留在系统托盘。
2. macOS 上关闭主窗口时，Dock 里的图标也一并消失；重新打开窗口时图标回来。

## 验收标准

- macOS：点主窗口的关闭按钮，窗口消失、Dock 图标消失、菜单栏图标还在；程序不退出。
- Windows：点主窗口的关闭按钮，窗口消失、系统托盘图标还在；程序不退出。
- 从菜单栏 / 托盘图标重新打开主窗口：窗口出现；macOS 上 Dock 图标回来，程序被激活到前台。
- 从菜单栏 / 托盘图标退出：程序真的退出（不是只关窗口）。
- 托盘图标装不上时，行为与现在一致：关掉最后一个窗口即退出。

## 影响范围

- 界面：`shell.root`（主窗口）、`shell.main_menu`（应用菜单里的退出项）。
- 功能：`src/tray.rs`（窗口与托盘图标的关系、激活策略）。
- 入口：`src/main.rs`（退出模式）。
- 不涉及页面（`page.*`）的任何内容。

## 依赖与技术栈

不新增 crate。激活策略用 GPUI Kit 已有的 `App::set_activation_policy`（macOS 上 `Accessory` 即不显示 Dock 图标），退出模式用 `App::set_quit_mode`。

## 实施步骤

1. 主窗口关闭时把 macOS 的激活策略切到 `Accessory`（不显示 Dock 图标），打开时切回 `Regular`。
2. 窗口关闭后清掉记住的窗口句柄，重新打开时开一个新窗口。
3. 托盘装不上时不切换策略，保持「关窗即退出」。

## 风险与限制

- macOS 的 Dock 图标由激活策略决定，切换策略需要 AppKit 参与，在无头环境下验证不了；需要用户在 macOS 上实机确认。
- Windows 没有 Dock 图标这回事，只做「关窗后留在托盘」这一半。
- `Accessory` 策略下 macOS 认为程序没有前台界面，`graphical_environment()` 返回空；本项目没有用到它（内核是自己 spawn 的），所以不受影响。

## 实施记录（2026-11-08）

- `src/tray.rs`：
  - 新增 `watch_window_closed(cx)`：用 `App::on_window_closed` 盯着窗口关闭，只对主窗口生效（页面弹出的对话框也是窗口，不能把主窗口的位置顶掉）。主窗口一关就把记住的句柄清掉。
  - 新增 `hide_from_dock(cx)` / `show_in_dock(cx)`：macOS 上在 `Accessory` 与 `Regular` 之间切换激活策略；切回 `Regular` 之后额外调用 `App::activate(true)`，否则应用的菜单栏要等到再次被激活才出现。Windows 上这两个函数是空操作。
  - `open_main_window` 在开窗之前先 `show_in_dock`，让 Dock 图标先回来再出窗口；窗口还活着时只激活它。
  - `is_main_window(main, closed)` 把「关掉的是不是主窗口」拆成可测的纯函数，配三个单元测试。
- `src/main.rs`：托盘装上时用 `QuitMode::Explicit`，关掉最后一个窗口不再退出；托盘没装上则保持原样。
- 实机验证（macOS，合成鼠标事件驱动菜单栏图标）：
  - 关主窗口 → 窗口数 0、进程存活、`lsappinfo` 类型由 `Foreground` 变为 `UIElement`（Dock 图标消失）。
  - 右键托盘图标 → 弹出菜单（CGWindowList 里出现 layer 101 的弹窗）→ 点「显示主窗口」→ 窗口数 1、类型变回 `Foreground`、进程成为前台应用。
  - 点「退出」→ 进程真的结束（`pgrep` 无结果），不是只关窗口。
- 测试：`cargo fmt --check` 通过；`cargo check` 通过；`cargo test` 357 通过 0 失败（1 ignored）；`cargo clippy --all-targets --all-features -- -D warnings` 通过。
- 未验证：Windows 上的托盘行为（本次没有 Windows 环境）。
