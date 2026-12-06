# GitHub Actions：main 更新时构建 Windows 和 macOS 的可运行程序

## 规划

**目标**

每次 `main` 有新提交，GitHub Actions 构建两份用户能直接运行的程序，并作为这次运行的
产物（artifact）保存：Windows 的 `ClashHub-<版本>-windows-x86_64.zip` 和 macOS 的
`ClashHub.app`。

**不做的事**

- 不发布 Release（不发 tag、不写 Release 页面），只留产物。
- 不改 `ci.yml`：四道门禁仍然由它跑。
- 不做代码签名公证（macOS 脚本只做临时签名）。

**验收标准**

1. `.github/workflows/build.yml` 语法正确，`on: push: branches: [main]` 触发。
2. Windows 任务用 pwsh 7 跑 `scripts\build-windows.ps1`，上传 zip。
3. macOS 任务跑 `scripts/build-macos-app.sh`，上传 `dist/ClashHub.app`。
4. 工具链由 `rust-toolchain.toml` 决定（dtolnay/rust-toolchain 读它）。

**风险**

- 没法在本机跑 GitHub Actions：只能核对 YAML 和它调用的命令；Windows 那条命令本机跑过
  （pwsh 7），macOS 那条没有。
- `macos-latest` 现在是 Apple Silicon（arm64）；要 Intel 版得加一个 `macos-13` 的任务。
- macOS 脚本里 `sed … | head -1` 在 `pipefail` 下如果 `sed` 被 SIGPIPE 打断会失败；
  小文件通常不会，但没有在 runner 上验证过。
- 首次构建没有缓存，整棵依赖树要编，60 分钟的超时应该够。

## 设计

两个独立的 job，各自装工具链、各自缓存、各自上传产物：

- `windows`（`windows-latest`）：`pwsh -NoProfile -ExecutionPolicy Bypass -File
  scripts\build-windows.ps1` → `dist/ClashHub-*-windows-x86_64.zip`。
  用 pwsh 7 而不是 `powershell`，因为 5.1 按 ANSI 读脚本，解析不了里面的中文。
- `macos`（`macos-latest`）：`scripts/build-macos-app.sh` → `dist/ClashHub.app`，
  `upload-artifact` 会把目录压成 zip。

`workflow_dispatch` 也加上，方便手动重跑。

## 结果

见本文件末尾的「验证记录」（提交时补上）。
