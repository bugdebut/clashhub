# 0045：CI 跑两个平台，门禁与验证工具进仓库

## 背景

这个仓库的开发是**双平台**的 ✓：程序在 macOS 与 Windows 上都跑 ✓，
而平台相关的代码不少 ✓ —— `features/core_service/mod.rs` 里有 40 处 `cfg` ✓，
`core_service/service.rs` 21 处 ✓，`core_manager/process.rs` 17 处 ✓，
`system_proxy/mod.rs` 16 处 ✓。

但 CI 只在 `macos-latest` 上跑门禁 ✓（`.github/workflows/ci.yml` ✓）：
**Windows 那一半代码从来没有被 CI 编译过** ✓，只在 `build.yml` 往 `main` 推的时候才编一次 ✓。

同时 CI 只在 `main` 上触发 ✓：`dev` 分支推完**没有任何反馈** ✓，
而 `dev` 正是日常工作的分支 ✓。

还有两件每天都要重做的事 ✓：

1. **四道门禁** ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、
   `cargo clippy --all-targets --all-features -- -D warnings` ✓）没有统一入口 ✓ →
   每次都要手拼「先调 `vcvars64.bat` 准备 MSVC 环境 ✓，再逐条跑 cargo ✓」的长命令 ✓。
2. **隔离实机验证** ✓（假内核 ✓、隔离的 APPDATA 副本 ✓、截图与点击 ✓）的脚本一直放在 `target/` 下 ✓ →
   一次清理就没了 ✓，本轮已经丢过两轮 ✓，每次都要重写 ✓。

## 决策

1. **CI 的门禁改成矩阵** ✓：`macos-latest` 与 `windows-latest` **各跑一遍** ✓，
   两个作业**并行** ✓ → 墙钟时间不变 ✓，覆盖翻倍 ✓。
   矩阵的 `fail-fast` 关掉 ✓ → 两个平台的结果都要看 ✓。
2. **CI 在 `dev` 上也触发** ✓：`push` 与 `pull_request` 的分支都加上 `dev` ✓。
   `build.yml`（发布打包 ✓）**仍然只在 `main` 上跑** ✓ —— 每次推送都打四个包太贵 ✓。
3. **门禁脚本进仓库** ✓：`scripts/check.ps1`（Windows ✓）与 `scripts/check.sh`（macOS/Linux ✓）✓，
   CI 跑的**就是这两个脚本** ✓ → 本地和 CI 跑的是同一套命令 ✓。
   脚本**不因为某一道门禁没过就停下** ✓：四道都跑完 ✓，各自打印退出码 ✓，
   最后只要有一道没过就以非零码退出 ✓ → 一次就能看到全部问题 ✓。
4. **`scripts/check.ps1` 自己准备 MSVC 环境** ✓：用 `vswhere.exe` 找 `vcvars64.bat` ✓，
   找不到就在常见安装位置里找 ✓，找到就把它的环境变量导进当前进程 ✓；
   环境已经就绪时跳过 ✓。Windows 上的 `cargo test` 要链接 ✓，没有链接器就编不出来 ✓。
5. **验证工具进 `scripts/verify/`** ✓：`fake-core.ps1` ✓、`prepare-appdata.ps1` ✓、
   `capture.ps1` ✓、`README.md` ✓。它们**不参与构建** ✓、不新增依赖 ✓，
   只在开发者要「看一眼真的跑起来是什么样」时手动用 ✓。

## 候选方案与后果

- **只把 CI 加到 `dev`，不动平台**（不采用）：反馈快了 ✓，但 Windows 的代码还是没有 CI ✓ →
  平台差异只能靠本机发现 ✓。
- **Windows 的门禁只跑 `cargo check`**（不采用）：省时间 ✓，但 `cargo test` 才是最容易在平台上出问题的 ✓
  （链接 ✓、路径 ✓、权限 ✓）→ 只跑 check 等于把 `cargo test` 的问题留到打包时才发现 ✓。
- **CI 不跑脚本，直接写四条 cargo**（不采用）：CI 里更直观 ✓，但**本地与 CI 会慢慢不一样** ✓ →
  脚本一改 CI 不会跟着改 ✓，本地过了 CI 挂掉 ✓。让 CI 跑脚本 ✓，两边永远一致 ✓。
- **验证工具写成 Rust 的集成测试**（不采用）：能进 `cargo test` ✓，但要驱动真窗口 ✓、
  要一个假的 HTTP 内核 ✓，会把「手工看一眼」的流程塞进 CI ✓，慢且脆 ✓。
  留在 `scripts/verify/` 里手动跑 ✓ 更合适 ✓。

## 风险与约束

- **Windows runner 的会话 0 可能开不了窗** ✓：页面测试要画窗口 ✓（GPUI Kit 的 test-support ✓）。
  本机 Windows 上 759 个测试全过 ✓，但 CI 的 runner 没有交互桌面 ✓ →
  真跑不通时，Windows 的 `cargo test` 挪回 macOS ✓，Windows 只留 `check` 与 `clippy` ✓。
- **矩阵多花一份机器时间** ✓：两个作业并行 ✓，墙钟不变 ✓。
- **脚本里的 MSVC 查找会过时** ✓：VS 的版本目录名会变 ✓ → 先问 `vswhere.exe` ✓，
  再扫常见目录 ✓，都找不到就明说「没找到 vcvars64.bat」✓，不猜 ✓。
- **`scripts/verify/` 依赖 sqlite3** ✓：macOS 自带 ✓；Windows 上脚本会找 PATH ✓ 与
  winget 的 platform-tools ✓，找不到就说清楚怎么装 ✓。
- **假内核只能过 TCP** ✓：程序与内核之间走本地套接字 / 命名管道 ✓（ADR 0036 ✓、ADR 0044 ✓）✓，
  管道名在 Windows 上是固定的 ✓ → 隔离副本靠改 `runtime.yaml` 去掉管道 ✓、
  改用 `external-controller` ✓ 让程序走 HTTP ✓。改了 mihomo 设置会重写 `runtime.yaml` ✓ →
  重跑 `prepare-appdata.ps1` 即可 ✓。
- **不改产品代码** ✓：本次只碰 CI ✓、`scripts/` ✓ 与文档 ✓。

## 验证

- `pwsh -NoProfile -File scripts\check.ps1` ✓：本机实跑 ✓，四道门禁各自的退出码见完成报告 ✓。
- `bash scripts/check.sh` ✓：本机是 Windows ✓，在 Git Bash 上实跑 ✓ → 四道门禁全过 ✓；
  **macOS 与 Linux 上未运行** ✓ → 由 CI 验证 ✓。
- `scripts/verify/` ✓：本机实跑一遍假内核与隔离 APPDATA ✓，结果见完成报告 ✓。
- **CI 的两个矩阵作业都成功了** ✓：`dev` 上的第一次矩阵运行 ✓（运行号 10 ✓，提交 `64dab45` ✓）→
  `macos-latest` ✓ 与 `windows-latest` ✓ 两个作业**都成功** ✓（整个运行 23 分 5 秒 ✓）。
  → **会话 0 开窗的担心没有出现** ✓：Windows 的 runner 上 `cargo test`（759 个测试 ✓）跑通了 ✓，
  预案（把 `cargo test` 挪回 macOS ✓）**不用动用** ✓。

## 关联

- `docs/plans/dev-efficiency-tooling.md`
- `docs/decisions/0036-local-socket-only.md`
- `docs/decisions/0044-external-controller-option.md`
- `docs/technology/stack.md`
- `docs/agent-workflow.md`

## 2026-12-14：矩阵扩到五个平台

矩阵从 `macos-latest` + `windows-latest` 扩到五行 ✓：`macos-latest` ✓、`macos-26` ✓、`macos-15` ✓、
`windows-latest` ✓、`windows-11-arm` ✓。

- **每条路都要有备用的池子** ✓：2026-12-14 那天 `macos-latest` 连续两小时拿不到机器 ✓（每个作业都
  排满 15 分钟被取消 ✓），而 `macos-15` 之后接单了 ✓。把 macOS 15 与 26 也列上 ✓，就多几条进去的路 ✓。
- **名字决定覆盖的系统** ✓：macOS 15 与 macOS 26 是两套系统 ✓；Windows ARM64 是另一套 ABI ✓，
  以前只有打包用它 ✓，门禁从没在上面跑过 ✓。
- **`scripts/check.ps1` 要认主机架构** ✓：`$HostTools` 按 `$env:PROCESSOR_ARCHITECTURE` 给出组件名与
  vcvars 脚本名 ✓（`VC.Tools.x86.x64` / `vcvars64.bat` ✓，`VC.Tools.ARM64` / `vcvarsarm64.bat` ✓），
  `Find-Vcvars` 的两条找法都用它 ✓，报错文字也用它 ✓。
- **缓存键带上镜像名** ✓（`${{ matrix.os }}` ✓）：只带 `runner.os` 时三个 macOS 作业会互相覆盖缓存 ✓。

代价：作业从 2 个变 5 个 ✓；macOS 占三个 ✓，那个池子没机器时它们会一起长排队 ✓。

