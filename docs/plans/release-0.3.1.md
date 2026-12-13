# 发布 0.3.1：规划

## 规划

**目标**

程序的版本号改成 **0.3.1** ✓，把 Windows 上那道门禁修回来 ✓，并把改动推到 **dev** 分支。

**事实**

- 版本号只有一处 ✓：`Cargo.toml` 里的 `version` ✓。程序各处显示的版本都读它 ✓
  （`env!("CARGO_PKG_VERSION")` ✓：关于页 ✓、启动日志 ✓、检查更新 ✓），打包脚本也是从那儿读 ✓，
  所以不用改脚本 ✓；`Cargo.lock` 编译时自己跟上 ✓。
- 上一次发 0.3.0 的做法 ✓（`3c02381` ✓）：改版本号 ✓、更新记录写一条 ✓、跑门禁 ✓、提交 ✓、
  推送 ✓、重新打包换上 ✓。

**验收标准**

1. `Cargo.toml` 与 `Cargo.lock` 里都是 `0.3.1` ✓。
2. 门禁四道全绿 ✓（`scripts/check.sh` 每道都打印退出码 ✓，全为 0 ✓）。
3. `CHANGELOG.md` 的 `Unreleased` 里有关于这次版本号的条目 ✓。
4. 推到 `origin/dev` ✓，CI 的 **Windows 那道**这次要过 ✓（结果记在下面的「验证」里 ✓）。
5. 本机跑的那份也变成 0.3.1 ✓（重新打包 ✓、装上 ✓、重启 ✓，日志里写着
   「程序启动（版本 0.3.1）」✓）。

## 为什么这次要多修一处

上一轮把 macOS 专用的浮窗代码挪进 `gpui_window.rs` 之后 ✓，`mod.rs` 里有两个导入 ✓、
`gpui_window.rs` 里有一个常量 ✓ 只有 macOS 用得上 ✓，Windows 上 `clippy -D warnings`
直接报「未使用导入」✓（CI 运行 49133248529 ✓：macOS 那道 6 分 24 秒过了 ✓，
Windows 那道 19 分 46 秒时失败 ✓）。所以 0.3.1 除了改版本号 ✓，还按平台补了 `cfg` ✓。

## 影响的区域与模块

- 页面 / 区域 ID：无 ✓。版本号不碰界面 ✓。
- 模块：`Cargo.toml` ✓、`Cargo.lock` ✓、`CHANGELOG.md` ✓、
  `src/floating_window/mod.rs` ✓、`src/floating_window/gpui_window.rs` ✓。

## 风险

- 没有打 tag ✓、没有发 GitHub Release ✓ —— 这次只改版本号并推送 ✓。
- Windows 那次编译要将近二十分钟 ✓（加了依赖之后缓存失效 ✓），**CI 慢不等于失败** ✓。

## 步骤

1. 改版本号 ✓，编译让 `Cargo.lock` 跟上 ✓。
2. 更新记录写两条 ✓（版本号 ✓、Windows 门禁 ✓）。
3. 跑 `scripts/check.sh` ✓。
4. 提交（`fix(floating-window): …` 与 `build(release): 版本号改成 0.3.1`，已在本次收尾里做掉）。
5. 推送到 `origin/dev`，看 CI 两道。
6. 重新打包 ✓、装上 ✓、重启 ✓，看日志里的版本 ✓。

## 验证

- **门禁** ✓：`scripts/check.sh` 四道都跑过 ✓ —— `cargo fmt --check` ✓、
  `cargo check --all-targets` ✓、`cargo test` ✓（786 passed ✓ / 0 failed ✓ / 1 ignored ✓）、
  `cargo clippy --all-targets --all-features -- -D warnings` ✓，退出码全是 0 ✓。
- **版本号** ✓：`Cargo.toml` 与 `Cargo.lock` 里都是 `0.3.1` ✓；仓库里再搜不到写死的 `0.3.0` ✓；
  打包脚本本来就从 `Cargo.toml` 读 ✓（`build-macos-app.sh` 第 26 行 ✓），不用改 ✓。
- **装机** ✓：重新打包 ✓、原子替换已装的那份 ✓、重签 ✓、重启 ✓（pid 85377 ✓），日志里写着
  「程序启动（版本 0.3.1）」✓，浮窗仍是 `layer=21 bounds=128x46` ✓，没有新的崩溃报告 ✓，
  跑内核服务的那个进程（44193）全程没动 ✓。
- **Windows 门禁**：本机验不了 ✗ —— 交叉编译卡在 `ring` 缺 Windows 的头文件 ✗，只能靠 CI。
- **CI**（运行 `49136338247`）：**Windows 那道 success** ✓ —— 这就是 0.3.1 要修的那道 ✓；
  **macOS 那道没跑起来** ✗ —— 注解原文是 `The job was not acquired by Runner of type hosted
  even after multiple attempts` ✓，GitHub 的 macOS 托管机没有容量 ✓，停在排队上被取消 ✓，
  不是代码问题 ✓。用 `gh run rerun --job` 重跑了一次 ✓（attempt 2 ✓），**又被同样地取消** ✗ ——
  那 15 分钟仍然卡在排队上 ✓。之后运行 `49141516402`（含菜单栏那两笔 ✓）里 **Windows 也是
  success** ✓，macOS 到写这段时还排在队里 ✓。所以 **Windows 这道已经证明修好了** ✓；
  macOS 这道只能等 GitHub 给机器 ✓（上一轮它跑过 ✓，6 分 24 秒 ✓），代码本身在本机四道门禁
  全 0 ✓。
  本机 macOS 四道门禁全 0 ✓，上一轮 macOS 那道也是过的 ✓（运行 `49133248529` ✓，6 分 24 秒 ✓）。
