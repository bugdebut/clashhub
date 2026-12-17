# 发布 0.4.0：规划

## 规划

**目标**

版本号到 **0.4.0**；CI 的四道门禁在**五个平台**上跑：`macos-latest`、`macos-26`、`macos-15`、
`windows-latest`、`windows-11-arm`。

**事实**

- 版本号只有一处（`Cargo.toml`），`Cargo.lock` 编译时自己跟上，打包脚本也从那儿读。
- 现在的矩阵只有两个平台（`.github/workflows/ci.yml`，`os: [macos-latest, windows-latest]`）。
- `windows-11-arm` 这个 runner 项目里已经在用，但只在 `build.yml` 里打包（`build-windows.ps1 -Arm64`），
  门禁从没在上面跑过。
- `scripts/check.ps1` 原来只认 x64 的 MSVC 环境：`vcvars64.bat` 加组件 `VC.Tools.x86.x64`。
  ARM64 机器上要的是 `vcvarsarm64.bat` 加 `VC.Tools.ARM64`，所以得先按 `$env:PROCESSOR_ARCHITECTURE` 选。
- `macos-15` 不等于 `macos-latest`：macOS 15 与 macOS 26 是两套独立的镜像，`macos-latest` 指向最新的那套。

**验收标准**

1. `Cargo.toml` 与 `Cargo.lock` 里都是 `0.4.0`。
2. `ci.yml` 的矩阵就是那五个名字，`fail-fast` 仍然关着（一个平台失败不取消别的平台）。
3. 五个作业都跑起来；`windows-11-arm` 上 `check.ps1` 找得到 ARM64 的 MSVC 环境。
4. 本机四道门禁退出码 0。
5. 更新记录里有版本号与 CI 两条。

## 设计

- **作业名沿用 `${{ matrix.os }} · fmt · check · test · clippy`**：五个平台一眼能分开。
- **缓存键带上镜像名**（`${{ matrix.os }}-cargo-…`）：原来只带 `runner.os`，三个 macOS 作业会互相
  覆盖缓存，谁的构建被留着全看运气。
- **`check.ps1` 选 MSVC 环境**：`$HostTools` 按主机架构给出「安装器里的组件名」与「vcvars 脚本名」，
  `Find-Vcvars` 两处路径（vswhere 与手翻目录）都用它，报错文字也用它。ARM64 的 runner 上本来就
  装着 ARM64 的构建工具，脚本不必自己装。
- **不动 `scripts/check.sh`**：macOS 那三个作业跑的是同一个脚本。

## 影响的区域与模块

- 页面 / 区域 ID：无 —— CI 不改界面。
- 模块：`.github/workflows/ci.yml`、`scripts/check.ps1`、`Cargo.toml`、`Cargo.lock`、
  `docs/technology/stack.md`、`docs/decisions/0045-ci-matrix-and-gate-scripts.md`、`CHANGELOG.md`。

## 风险

- `macos-15`、`macos-26` 这两个名字如果有错，作业会当场失败：好的一面是立即失败，不用排满 15 分钟。
- `windows-11-arm` 第一次跑门禁，可能暴露 ARM64 特有的编译问题（某个依赖没有 aarch64 MSVC 的实现）；
  那属于另一件活，不是这次配置改坏的。
- 作业从 2 个变 5 个，macOS 占三个；仓库公开，标准 runner 不计量，但 macOS 的池子仍可能没机器
  （1 小时前刚连续空了两次），所以三个 macOS 作业可能长时间排队。

## 步骤

1. `check.ps1` 认 ARM64 的 MSVC 环境。
2. 矩阵换成五个平台，缓存键带上镜像名。
3. 版本号改成 0.4.0，让 `Cargo.lock` 跟上。
4. 跑 `scripts/check.sh`。
5. 更新文档与 `CHANGELOG.md`，提交、推送，盯五个作业。

## 验证

- **门禁（本机，macOS）** ✓：`scripts/check.sh` 四道退出码全 0 ✓，**787 passed** ✓ / 0 failed ✓ / 1 ignored ✓。
- **CI 的五个作业全部成功** ✓（运行 `49192138059` ✓，整次 `completed / success` ✓）：
  - `macos-26` ✓ **14 分 12 秒** ✓，787 passed ✓
  - `macos-15` ✓ **12 分 48 秒** ✓（01:33:51 才开跑 ✓，排了 3 分半 ✓）
  - `macos-latest` ✓ **19 分 30 秒** ✓，787 passed ✓
  - `windows-latest` ✓ **16 分 07 秒** ✓，777 passed ✓
  - `windows-11-arm` ✓ **15 分 43 秒** ✓，777 passed ✓，工具链 `stable-aarch64-pc-windows-msvc` ✓
- **两个 Windows 平台的测试数一样（777）** ✓，三个 macOS 一样（787）✓：差的 10 条是只在 macOS 上编译的
  测试 ✓，不是 ARM64 少了什么 ✓。
- **`check.ps1` 新加的 ARM64 分支这次没被走到** ✗：两个 Windows 作业的日志里都没有「准备 MSVC 环境」✓，
  说明 runner 上 `cl.exe` / `link.exe` 本来就在 `PATH` 里 ✓，`Test-MsvcReady` 直接返回真 ✓。所以
  `vcvarsarm64.bat` + `VC.Tools.ARM64` 这条路**还没有实跑过** ✓，要等一台没配好 MSVC 环境的
  Windows ARM64 机器 ✓。CI 证明的是「ARM64 上四道门禁能过」✓，不是「脚本在 ARM64 上找得到环境」✓。
- **装机** ✓：发布构建按 `v0.4.0` 编译 ✓、原子替换 ✓、重签 ✓、重启 ✓（pid 46327 ✓），日志
  「程序启动（版本 0.4.0）」✓，浮窗 `layer=21 bounds=128x46` ✓，没有新的崩溃报告 ✓，
  内核服务 44193 没动 ✓。
