# 关闭窗口后留在菜单栏 / 托盘设计

## 1. 组件边界

| 模块 | 职责 | 依赖 |
| --- | --- | --- |
| `src/tray.rs` | 托盘图标与主窗口的关系：记住主窗口句柄、在窗口关闭时清掉它、在开窗时切回前台 | `gpui_kit`（`ActivationPolicy`）、`tray-icon` |
| `src/main.rs` | 决定退出模式：托盘在就用 `Explicit`（关窗不退出），托盘不在就保持默认 | `gpui_kit::QuitMode` |

托盘模块是唯一知道「主窗口开着没有」的地方，所以激活策略的切换也放在那里。

## 2. 状态归属

`TrayTarget` 这个全局里已经有主窗口句柄与托盘图标：

- `window: Option<AnyWindowHandle>`：主窗口开着时是它的句柄，关掉后清空。
- `tray: Option<tray_icon::TrayIcon>`：托盘图标，随程序活着。

不新增状态。

## 3. 数据流与时序

```text
启动
  └─ tray::install(cx) 成功 → cx.set_quit_mode(QuitMode::Explicit)
       └─ 关掉最后一个窗口不再退出程序（托盘图标还在）

关主窗口
  └─ cx.on_window_closed(...) 收到该窗口的 id
       └─ 若它是主窗口：清空句柄，macOS 上把激活策略切成 Accessory
            └─ Dock 图标消失，菜单栏图标还在，程序继续跑

从托盘图标开主窗口
  └─ tray::open_main_window(cx)
       ├─ 有句柄且还活着 → activate_window()，切回前台
       └─ 没有句柄（关过） → 新开一个窗口
            └─ macOS 上把激活策略切回 Regular，再 activate，图标回来
```

## 4. macOS 的 Dock 图标

Dock 图标由激活策略决定，`gpui_kit::platform::ActivationPolicy` 有两个值：

- `Regular`：前台应用，有 Dock 图标。
- `Accessory`：没有 Dock 图标，但仍然能开窗口——正是菜单栏工具的样子。

GPUI Kit 的 `App::set_activation_policy` 直接调用 AppKit 的 `setActivationPolicy:`，切到 `Regular` 之后要自己 `App::activate(true)`，否则菜单栏要等到程序被重新激活才出现。

`Accessory` 之下 `App::graphical_environment()` 返回空（macOS 认为程序没有前台界面）。本项目没有用到它——内核是应用自己 spawn 的，不走 GPUI 的启动器——所以没有副作用。

Windows 上没有 Dock 图标，只有「关窗后留在托盘」这一半，由 `QuitMode::Explicit` 保证。

## 5. 错误与空状态

- 托盘图标装不上（`install` 返回 false）：不切退出模式，行为与从前一样——关掉最后一个窗口就退出，程序不会变成没有入口的僵尸。
- 主窗口句柄还在但窗口已经没了（`update` 失败）：当作没有句柄，重新开一个。
- 切激活策略失败：GPUI Kit 的接口不返回错误，失败时保持原样，不崩溃。

## 6. 测试策略

- 纯逻辑部分（哪个窗口是主窗口、句柄是否还有效）写成可测的函数并加单元测试。
- 界面行为（关窗后 Dock 图标消失、托盘图标还在、重新开窗图标回来）无法在无头环境验证，需要用户在 macOS 与 Windows 上实机确认。

实机验证结果（macOS，2026-11-08）见 `docs/plans/keep-running-after-window-close.md` 的实施记录：关窗后进程存活且 Dock 图标消失，从菜单栏图标可以重新开窗、Dock 图标回来，点「退出」进程真的结束。Windows 的托盘行为仍未验证。

## 7. 回退

把 `src/tray.rs` 里切激活策略的两处调用去掉，并把 `src/main.rs` 的 `set_quit_mode` 去掉，即回到「关窗即退出」。
