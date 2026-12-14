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

（推送之后补）
