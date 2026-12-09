# 修复内核服务的安装与卸载脚本（macOS）

## 规划

**为什么**

用户报告内核服务在应用里卸不掉。应用日志里是：

    卸内核服务失败：0:300: execution error: /bin/sh: -c: line 0: syntax error near unexpected token '('

两个缺陷（都在 macOS 这一侧）：

1. `uninstall_script` 把 `rm -f {installed}` 和旧服务的部分 `{old}` 直接拼在一起，中间没有分隔符，
   拼出来是 `rm -f '…plist'(launchctl …`。shell 先解析整行，于是一行都没执行。
2. 三处 `launchctl bootout system {label}`（标签单独一个参数）不被 launchctl 接受：实测返回
   `5: Input/output error`，服务仍在运行；`launchctl bootout system/{label}` 才成功。
   安装脚本「先 bootout 再 bootstrap」用的也是错的写法，所以服务已装时重装会失败。

**目标**

macOS 上安装与卸载内核服务都能成功；Windows 的逻辑一行不动。

**不做的事**

- 不改 Windows 的计划任务逻辑（`#[cfg(windows)]` 的分支）。
- 不改服务的 plist 内容、socket、协议。
- 不改 `uninstall` / `install` 之外的调用方。

**验收标准**

1. 卸载脚本是合法的 shell：`/bin/sh -n` 通过。
2. 三处 `bootout` 都用 `system/{label}` 形式。
3. 现有测试更新后通过，并新增「脚本是合法 shell」的测试。
4. `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings` 通过。

**影响面**

- `src/features/core_service/mod.rs`：`install_script`、`uninstall_script`、`remove_old_services`
  （都是 `#[cfg(target_os = "macos")]`）与它们的测试。

**替代方案**

- 卸载失败时回退到逐条执行：脚本仍然无法解析，回退也执行不了。
- 用 `launchctl unload`：已过时，且同样要求 plist 路径。

**风险**

- `bootout` 之后 `bootstrap` 的时序不变；`bootout` 失败时 `|| true` 兜底，行为与现在一致。

**回退**

还原三个脚本函数与测试即可；没有数据迁移。

## 结果（2026-12-09，macOS arm64，rustc 1.100.1）

- `install_script`、`uninstall_script`、`remove_old_services`：三处 `bootout` 改成 `system/{label}`；
  卸载脚本在 `rm -f {installed}` 之后加 `; `。
- 测试：两处断言改成新的写法；新增 `the_scripts_are_valid_shell`（`/bin/sh -n` 解析两条脚本）。把分隔符
  去掉时这条测试失败，报出的脚本与应用日志里的错误一致。
- 实测依据：在用户域用 `launchctl submit` 起一次性服务，`bootout <域> <标签>` 返回 5 且服务仍在运行，
  `bootout <域>/<标签>` 成功。
- 门禁：`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（683 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings` 0。
- Windows：`#[cfg(windows)]` 的安装、卸载与计划任务逻辑没有动。
- 未运行：真的装一次、卸一次（需要管理员密码，这个环境没有做）。
