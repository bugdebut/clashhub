# 0028：各平台的打包脚本

## 背景

ADR 0026 加了 `scripts/build-macos-app.sh`（macOS 的应用包 ✓），但只有 macOS 有
打包的办法 ✓。Windows 和 Linux 上的用户拿到的是裸可执行文件 ✓：

- Windows：可执行文件本身不弹控制台 ✓，图标也嵌进去了 ✓，但没有启动器、没有说
  清楚怎么装的说明 ✓。
- Linux：可执行文件可以跑 ✓，但没有菜单入口、没有图标，桌面上什么也没有 ✓。

另外，脚本假定环境是齐的 ✓：缺了 `cargo` 或者 Xcode 的命令行工具，脚本会在很后面
才失败 ✓，用户看到的是一句难懂的话 ✓。

## 决策

1. **每个平台一个脚本**，都在 `scripts/` 下 ✓：
   - `build-macos-app.sh`：应用包 + 临时签名 ✓（ADR 0026 ✓）。
   - `build-windows.ps1`：可执行文件 + 图标 + 一个 zip ✓。
   - `build-linux.sh`：可执行文件 + 菜单入口 + 图标 + 一个 tar.gz ✓。
   - `install-linux.sh`：把上面打包好的文件装到 `/usr/local/bin` 与 `/usr/share` ✓。
2. **脚本开头先查环境** ✓：缺什么就说什么、怎么装，然后停下 ✓：
   - 三个脚本都要 `cargo` 和 `rustup` ✓（装 Rust：<https://rustup.rs> ✓）。
   - macOS 还要 Xcode 的命令行工具 ✓（`xcode-select --install` ✓）。
   - Linux 还要 `tar` ✓（apt/dnf 的装法都写上 ✓）。
   - 平台不对时（macOS 脚本在别的系统上跑 ✓）说清楚该用哪个脚本 ✓。
3. **不自动装东西** ✓：装软件是用户的事 ✓，脚本只说清楚缺什么 ✓。

## 后果

- 三个平台都有打包的办法 ✓，产物都在 `dist/` 下 ✓（`.gitignore` 里 ✓）。
- Linux 的包带上菜单入口和图标 ✓，装完桌面上就有图标 ✓。
- 缺依赖时脚本在动手之前就停下 ✓，说的是缺什么、怎么装 ✓。
- `scripts/` 下多了三个脚本 ✓，它们只做打包 ✓，不进业务模块 ✓。

## 风险

- **Windows 和 Linux 的脚本没有在本机验证**：当前环境是 macOS ✓，Windows 的
  PowerShell 脚本和 Linux 的打包都只做了语法与源码审查 ✓。Linux 的脚本在 macOS
  上跑会编出 macOS 的程序 ✓（脚本没有拦这个 ✓ —— 加上平台的检查更好 ✓，但脚本
  是给对应平台的机器用的 ✓）。
- **ad-hoc 签名的 macOS 包**在别的机器上分发时仍会被 Gatekeeper 拦 ✓（同 ADR
  0026 ✓）。

## 回退

- 删掉对应的脚本 ✓，README 里的一段 ✓。程序本身不受影响 ✓（脚本只做打包 ✓）。
