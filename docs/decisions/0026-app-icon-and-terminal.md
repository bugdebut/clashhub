# 0026：应用图标与无终端窗口启动

## 背景

ADR 0006 让程序有了托盘图标，也把窗口和托盘图标绑在一起。但应用图标一直没有
真正出现在 Dock 上，而且启动应用总会带一个终端窗口。

两个问题的根因都不是「忘了画图标」，而是接口和启动方式用错了：

1. `src/tray.rs` 用 `-[NSApplication setDockIcon:]` 设置 Dock 图标。这个接口在
   当前的 macOS（27.0.1）上**已经不存在**：`NSApplication` 的实例方法列表里只有
   私有的 `_setApplicationIconImage:setDockImage:`，公开的接口是
   `setApplicationIconImage:`（macOS 11 起）。

   原来的能力检测也用错了 API：`AnyClass::responds_to` 是
   `class_respondsToSelector`，查的是**类方法**；`setDockIcon:` 是**实例方法**，
   所以检测恒为 `false`，图标从来没有被设置过。

2. 终端窗口不是程序自己弹的，而是启动方式决定的。`cargo run` 和直接运行裸
   可执行文件都在已有的终端里跑，必然带终端。Windows 上则是 Rust 默认的
   `windows_subsystem = "console"` 会分配控制台。

## 决策

1. **Dock 图标改用 `-[NSApplication setApplicationIconImage:]`**。它是公开接口，
   macOS 11 起可用，也是当前系统上唯一能设置 Dock 图标的公开途径。代码先做
   **实例方法**检测（`AnyClass::instance_method`），检测不到就静默跳过，行为
   退回「没有图标」而不是崩溃。

2. **图片从字节解码，不再写临时文件**。原来把 PNG 写到
   `/tmp/yanet-clash-icon.png` 再让 AppKit 读文件。现在用 `NSData::with_bytes`
   + `-[NSImage initWithData:]` 直接给字节，少一次磁盘往返，也不留临时文件。

3. **bundle 是图标的正式来源，代码只是补位**。macOS 上 Dock 的图标来自 app
   bundle 的 `Info.plist`（`CFBundleIconFile`）。所以加了
   `scripts/build-macos-app.sh`：产出 `dist/Yanet-Clash.app`，里面有
   `Contents/Resources/CatHead.icns` 和对应的 `Info.plist`。代码里的
   `setApplicationIconImage:` 只负责**裸可执行文件**（`cargo run`）的情况。

4. **macOS 上「不显示终端窗口」靠 bundle 启动**。`open dist/Yanet-Clash.app`
   把应用交给 LaunchServices，不附带终端。这是 macOS 上唯一能做到的办法 ——
   任何从终端启动的进程都属于那个终端。

5. **Windows 上用 crate 属性关掉控制台**。`#![cfg_attr(target_os = "windows",
   windows_subsystem = "windows")]` 在 `src/main.rs` 上，Windows 启动时不分配
   控制台。

   注意：`windows_subsystem` 是 **rustc 的 crate 属性**，不是 Cargo 的清单键。
   写成 `[package] windows_subsystem` 会被 Cargo 报
   `unused manifest key`，而且不生效。

6. **Windows 的可执行文件图标用资源嵌入**。`build.rs` 在 `cfg(windows)` 下用
   `winres` 把 `src/icon/windows/CatHead-color.ico` 嵌进二进制，`winres` 只在
   `[target.'cfg(target_os = "windows")'.build-dependencies]` 里声明，所以
   macOS 和 Linux 的构建不受影响。

## 后果

- `cargo run` 和裸可执行文件在 Dock 里显示 CatHead 图标。
- `dist/Yanet-Clash.app` 有正式的应用图标（Finder、Dock、`open` 都对），并且
  启动不带终端窗口。
- Windows 的可执行文件不弹控制台，并且有内嵌图标。
- 应用多了一个 `scripts/` 目录和一个 `build.rs`。它们只做打包和资源嵌入，不进
  业务模块。

## 风险

- **`setApplicationIconImage:` 是 macOS 11+ 的接口**。macOS 10.x 上检测不到，
  就没有图标（和之前一样，不会崩）。
- **Windows 的两个改动没有在本机验证**：当前环境是 macOS，没有
  `x86_64-pc-windows-msvc` 工具链，`windows_subsystem` 的效果和 `winres` 的
  资源嵌入都只做了源码审查。这两项标记为待验证。
- **ad-hoc 签名的 bundle** 在别的机器上分发时仍会被 Gatekeeper 拦；正式分发
  需要开发者证书签名。

## 回退

- Dock 图标：把 `set_application_icon` 换回空实现即可，bundle 的图标不受影响。
- 打包脚本：删掉 `scripts/build-macos-app.sh` 即可，`Info.plist` 的图标改回
  没有也无妨。
- Windows：删掉 `src/main.rs` 的 crate 属性和 `build.rs`，控制台窗口会回来。
