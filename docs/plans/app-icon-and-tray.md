# 主程序图标与菜单栏/系统托盘

## 目标

1. `src/icon/` 里的应用图标（CatHead）成为主程序的图标。
2. 菜单栏（macOS）/ 系统托盘（Windows）里有一个应用图标。
3. 关闭主窗口不退出主程序，菜单栏/系统托盘的图标还在，可以从那里再打开窗口。

## 验收标准

- 主窗口的图标是 CatHead（macOS 上是 Dock 里的图标）。
- 菜单栏（macOS）/ 系统托盘（Windows）右上角有 CatHead 图标，右键（或点击）弹出菜单：
  **显示主窗口**、**退出**。
- 关掉主窗口后程序还在跑，菜单栏图标还在；点「显示主窗口」窗口又出来。
- 点「退出」程序退出。
- 托盘图标建不起来时，行为跟现在一样（关窗口就退出），不能留下一个没有窗口的程序。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 图标素材

`src/icon/` 是仓库里现成的猫头图标包（见 `src/icon/README.md`）：

| 用途 | 文件 |
|---|---|
| 应用图标（窗口、Dock） | `src/icon/macos/icons/icon_256x256.png` |
| 菜单栏图标（macOS，模板图） | `src/icon/macos/menubar/CatHeadTemplate.png` |
| 系统托盘图标（Windows，彩色） | `src/icon/macos/icons/icon_32x32.png` |

素材用 `include_bytes!` 编译进可执行文件，程序运行时不用找文件。

## 做法

### 托盘

GPUI Kit 没有托盘的接口，托盘用 [`tray-icon`](https://crates.io/crates/tray-icon)（纯 Rust
的封装，macOS 走 AppKit、Windows 走 `windows-sys`）：

- 图标：PNG 解码成 RGBA，`Icon::from_rgba`；
- 菜单：`muda` 的 `Menu`，两项各有自己的 id；
- 事件：菜单的事件从 `MenuEvent::receiver()` 出来，托盘自己的事件从
  `TrayIcon::receiver()` 出来；一个后台任务轮询这两个通道，把「显示主窗口」「退出」
  交给应用。

### 不退出

- 托盘装好了，程序就用 `QuitMode::Explicit`：窗口关了程序也不退，只有明确让它退
  （托盘菜单的「退出」）才退。
- 托盘没装起来（比如 Linux 上没有托盘后端），就还是现在的行为（关窗口就退），不留下
  一个打不开窗口的程序。

### 主窗口

主窗口的手柄放在一个全局里：

- 窗口开着的时候，「显示主窗口」把它激活（取消最小化、置前）；
- 窗口已经关了，手柄就失效了，这时重新开一个窗口。

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/tray.rs` | 新增：托盘图标、菜单、事件轮询、图标素材 |
| `src/app.rs` | 应用状态的构造挪到一处（窗口和托盘都用它） |
| `src/main.rs` | 装托盘、设置退出方式、开主窗口 |

## 受影响的 ID

| ID | 变化 |
|---|---|
| （无） | 托盘不是界面区域，它在窗口之外 |

## 风险

- 托盘图标在 macOS 上必须是**模板图**（纯黑 + alpha），否则深色模式下看不见；素材里
  已经有模板图。
- 托盘图标建不起来时不能把程序变成「没有窗口还在跑」的状态，所以退出方式跟着托盘走。
- Linux 上 `tray-icon` 没有后端（默认特性 `libappindicator` 关掉了），所以 Linux 上
  没有托盘，行为跟现在一样。
