# 发布包的文件名与 Windows 一致

## 规划

**为什么**

Windows 的发布包叫 `ClashHub-<版本>-windows-x86_64.zip`，macOS 的叫 `ClashHub-macos.zip`：
没有版本、也没有架构。用户要求 GitHub 构建出的文件名与 Windows 包一致。

**目标**

macOS 的 zip 叫 `ClashHub-<版本>-macos-<架构>.zip`（架构取 `uname -m`），构建产物与上传到
Release 的文件都用这个名字。

**不做的事**

- 不改 `scripts/build-macos-app.sh` 与 `scripts/build-windows.ps1`。
- 不改构建、签名与上传的步骤。

**验收标准**

1. `build.yml` 里 macOS 的 zip 名、产物名、上传路径都带版本与架构。
2. 工作流 YAML 语法正确（`ruby -ryaml` 解析通过）。

**回退**

还原 `build.yml` 即可。

## 结果（2026-12-09）

- `.github/workflows/build.yml` 的 macOS 作业：新增「Name the zip」一步，用发布标签去掉 `v` 后的版本号和
  `uname -m` 算出 `ClashHub-<版本>-macos-<架构>.zip`；构建产物名、zip 名与上传到 Release 的路径都用它。
- 校验：`ruby -ryaml` 解析通过；本机算出 `ClashHub-0.1.0-macos-arm64.zip`，与 Windows 的
  `ClashHub-<版本>-windows-x86_64.zip` 同一套命名。
- 未运行：真的在 GitHub 上跑一次构建。
