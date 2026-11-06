# 计划：应用图标与无终端窗口启动

## 目标

1. 编译出来的应用有图标（macOS 的 Dock 图标，Windows 的可执行文件图标与任务栏图标）。
2. 启动应用时不弹出终端窗口。

## 现状与问题

### 图标

- `src/tray.rs` 的 `set_application_icon()` 走 macOS 的 Dock 图标接口
  `-[NSApplication setDockIcon:]`。
- 这个接口在当前的 macOS（27.0.1）上**已经不存在**：
  `NSApplication` 的实例方法列表里没有 `setDockIcon:`，只有私有的
  `_setApplicationIconImage:setDockImage:`。
- 同时，代码里的能力检测用错了 API：`AnyClass::responds_to` 是
  `class_respondsToSelector`（查**类方法**），而 `setDockIcon:` 是**实例方法**，
  所以检测恒为 `false`，图标从来不会被设置。
- 公开可用的接口是 `-[NSApplication setApplicationIconImage:]`（配
  `applicationIconImage` 读取），macOS 11 起是设置 Dock 图标的正规做法。
- 此外，即便代码把 Dock 图标设好，**直接运行裸可执行文件**时 Dock 仍然显示
  通用图标，因为 Dock 的图标来自 app bundle（`Info.plist` 的
  `CFBundleIconFile`）。裸可执行文件没有 bundle，图标只能靠上面的接口补。

### 终端窗口

- macOS：终端窗口不是应用自己弹的，而是启动方式决定的。`cargo run` /
  直接运行 `target/debug/Yanet-Clash` 都是在已有的终端里跑，必然带终端。
  要「不显示终端窗口」，必须打成 `.app` bundle，再用 `open` 启动。
- Windows：Rust 的默认 `windows_subsystem = "console"` 会弹控制台。改成
  `windows_subsystem = "windows"` 即可不弹。

## 验收标准

- macOS：
  - `scripts/build-macos-app.sh` 产出 `dist/Yanet-Clash.app`，里面有
    `Contents/Info.plist`（`CFBundleIconFile = CatHead`）和
    `Contents/Resources/CatHead.icns`。
  - `open dist/Yanet-Clash.app` 启动：Dock 显示 CatHead 图标，**没有终端窗口**。
  - 裸可执行文件运行时也通过 `setApplicationIconImage:` 显示 CatHead 图标。
- Windows：
  - 可执行文件是 `windows_subsystem = "windows"`，双击不弹控制台。
  - 可执行文件内嵌 `CatHead-color.ico` 作为资源图标。
- `cargo fmt --check`、`cargo check`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings` 全部通过。

## 涉及的模块

| 模块 | 变化 |
|---|---|
| `src/tray.rs` | Dock 图标改用 `setApplicationIconImage:`；能力检测改成实例方法检测 |
| `src/main.rs` | 无（保持只做引导） |
| `scripts/build-macos-app.sh` | 新增：打包 `.app`（Info.plist + icns + 可执行文件） |
| `scripts/build-windows.ps1` | 新增：Windows 打包（可选） |
| `Cargo.toml` | `windows_subsystem = "windows"`；Windows 目标加 `winres`（仅资源嵌入） |
| `build.rs` | 新增：Windows 目标嵌入图标资源 |

## 受影响的 ID

| ID | 变化 |
|---|---|
| （无） | 图标与打包不属于界面区域，菜单栏托盘已在 ADR 0006 之外 |

## 风险

- `setApplicationIconImage:` 在 macOS 11 之前不存在；代码做实例方法检测，
  不存在时静默跳过，行为退回「没有图标」而不是崩溃。
- Windows 的资源嵌入需要 `winres`，它只在 `cfg(windows)` 下启用；本机
  （macOS）无法交叉编译验证 Windows 目标，需记录为待验证项。
- 打包脚本依赖 macOS 自带的 `iconutil`/`plutil`/`codesign`（可选）。

## 后续待办

- Windows 目标未在本机验证（无 `x86_64-pc-windows-msvc` 工具链）：
  `windows_subsystem` 的效果与 `winres` 的资源嵌入只做了源码审查。

## 实际验证结果

- `cargo fmt --check`：通过。
- `cargo check`：通过（无项目代码警告）。
- `cargo test`：325 个测试通过，1 个忽略。
- `cargo clippy --all-targets --all-features -- -D warnings`：通过（顺带修掉了
  `src/tray.rs` 和 `src/app.rs` 里三处原有的 clippy 报错）。
- macOS 打包：`scripts/build-macos-app.sh --debug` 产出
  `dist/Yanet-Clash.app`，`Info.plist` 通过 `plutil -lint`，bundle 完成 ad-hoc
  签名。
- 图标（截图取样，统计品牌蓝像素占比）：
  - 裸可执行文件：Dock 图标区域 10930/19908 为品牌蓝 → CatHead 图标生效。
  - `.app` bundle：Dock 图标区域 10930/19908 为品牌蓝 → CatHead 图标生效。
  - `NSRunningApplication.icon` 取到的 bundle 图标，中心像素为象牙白
    `(235,236,241)`、四分之一处为品牌蓝 `(56,106,234)`。
- 终端窗口：`open dist/Yanet-Clash.app` 后，Terminal 进程的窗口数没有增加
  （原有 1 个窗口是用户自己的），应用由 LaunchServices 启动，没有终端。

