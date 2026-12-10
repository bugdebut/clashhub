# 0042：Windows 的 ARM64 构建

## 背景

程序的目标平台是三个 ✓：macOS arm64 ✓、Windows x64 ✓、Windows arm64 ✓。

仓库以前只产 Windows x86_64 ✓：打包脚本的 zip 名写死 `x86_64` ✓，CI 也只有一个
Windows 的 job ✓。ARM64 的 Windows 是真实存在的机器 ✓（Windows 11 ARM 能跑 x64 的
程序 ✓，但那是转译 ✓，不是原生 ✓），原生版本要另编 ✓。

内核这一侧已经就绪 ✓：mihomo 发布 `mihomo-windows-arm64-*.zip` ✓，程序把
`aarch64` 认成 `arm64` ✓（`src/features/core_manager/platform.rs` ✓），装内核不用改 ✓。

## 决策

1. **打包脚本按架构分支** ✓：`scripts/build-windows.ps1` 加 `-Arm64` ✓，目标是
   `aarch64-pc-windows-msvc` ✓，产物是 `ClashHub-<版本>-windows-arm64.zip` ✓；
   两个架构的舞台目录分开 ✓，产物不会互相覆盖 ✓。
2. **脚本不自动装东西** ✓（沿用 ADR 0028 ✓）：目标的标准库不在时，脚本说清楚
   `rustup target add aarch64-pc-windows-msvc` ✓ 然后停下 ✓；在 ARM64 的机器上
   它本来就装好了 ✓。
3. **CI 多一个 job** ✓：`.github/workflows/build.yml` 里加 `windows-11-arm` 的
   `windows-arm64` job ✓，用 `dtolnay/rust-toolchain` 带上那个目标 ✓，产物与 x64
   一样进 release ✓。
4. **`rust-toolchain.toml` 不写目标** ✓：只有 ARM64 的 job 需要那个标准库 ✓，
   写进工具链文件会让每个开发者和每个 runner 都多下一份 ✓。

## 后果

- 三个平台的产物齐了 ✓：macOS 的应用包 ✓、Windows 的两个 zip ✓。
- 同一份源码编两个 Windows 目标 ✓，代码里没有平台分支 ✓。
- 打包脚本多了一个参数 ✓，CI 多了一个 job ✓，其余脚本没动 ✓。

## 风险

- **没有在本机验证过** ✓：这台机器是 x64 的 Windows ✓，没有 ARM64 的生成工具 ✓，
  也没有 ARM64 的 Windows 可跑 ✓；本机只能验证 x64 那条路还照旧 ✓。
- **MSVC 的 ARM64 生成工具与 SDK 的 ARM64 库是硬要求** ✓：链接 d3d11 这类库要用
  ARM64 的版本 ✓。
- **着色器那一步可能要在交叉编译时指路** ✓：GPUI Fast 的 D3D11 后端用 SDK 里的
  `fxc.exe` 编着色器 ✓（`gpui-fast-d3d11` 的 `build.rs` ✓），它按目标架构找
  SDK ✓，在 x64 上交叉编译时找到的可能是 ARM64 版的 `fxc.exe` ✓，跑不起来 ✓；
  实在不行用 `GPUI_FXC_PATH` 指到 x64 的那个 ✓（着色器的字节码与架构无关 ✓）。
  **这一条待实测** ✓。
- **CI 的 `windows-11-arm` runner 是否带 ARM64 的 MSVC 库，待实测** ✓。

## 回退

- 删掉 CI 里的 `windows-arm64` job ✓，删掉脚本里的 `-Arm64` 分支 ✓，README 与
  CHANGELOG 的那几行 ✓。程序本身不受影响 ✓（ARM64 只是多一个构建目标 ✓）。
