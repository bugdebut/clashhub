# 内核进程在 Windows 上：不弹黑窗、不卡页面、能跟踪能停

## 规划

**目标**

1. 启动内核不再弹出黑色命令行窗口（`-v`、`-t`、启动内核三个子进程都不弹）。
2. 切换到内核管理页不再卡：版本读取和进程探测不在 UI 线程上做。
3. Windows 上能核对内核进程的身份、能停止内核（现在靠 `ps` 和 `kill`，Windows 没有）。

**根因**

- `start_managed`、`validate_config`、`installed_version` 用普通 `Command` 起子进程；程序是
  `windows_subsystem = "windows"` 的 GUI 程序，Windows 会给控制台子进程开一个黑窗。
- `enter_page(Page::Core)` 同步调用 `refresh_installed_version()`（跑 `mihomo -v`，本机实测
  134 ms）和 `refresh_core_state()`（`probe_recorded` 起 `ps`）；函数注释说「不阻塞 UI 线程」，实际阻塞。
- `observed_executable` 用 `ps`、`send_signal` 用 `kill`，Windows 上都不存在：
  内核启动后 `probe_recorded` 会判成「已退出」并删掉 PID 文件，「停止」也停不掉。

**不做的事**

- 不改 macOS/Unix 的行为（`ps`、`kill`、SIGTERM 保持原样）。
- 不给 Windows 做优雅停止（Windows 没有 SIGTERM，直接终止进程）。

**验收标准**

1. `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
   `cargo clippy --all-targets --all-features -- -D warnings` 全部通过。
2. 新的 Windows 测试通过：起一个子进程，`observed_executable` 读得到它的完整路径，
   `stop_managed` 能把它停掉；路径大小写不同也算同一个可执行文件。
3. 手动（Windows）：启动内核没有黑窗；内核管理页秒开；状态显示「运行中（PID …）」；
   「停止」能停掉内核。

**涉及范围**

- `src/features/core_manager/process.rs`、`src/features/core_manager/mod.rs`、`src/app.rs`、`Cargo.toml`
- 页面 ID：`page.core`（行为变化：进入页面不再同步读版本）
- 技术栈：新增直接依赖 `windows`（走 `docs/technology/README.md` 的流程，见 ADR 0038）

**风险**

- `windows` crate 成为直接依赖（已在依赖树里，版本 0.62.2，不新增 crate）。
- Windows 上路径大小写不敏感：`QueryFullProcessImageNameW` 报的大小写可能和程序拼的不一样。
- Windows 上停止内核是直接终止，mihomo 来不及做收尾。
- 手动验证（黑窗、页面流畅）要跑真的程序，本次只能验证编译与测试。

## 结果（2026-12-06，Windows x86_64）

- 新增测试 4 个，先确认失败再实现：
  `paths_are_compared_the_way_the_system_compares_them`、
  `the_path_of_a_running_process_is_read_on_windows`、
  `a_process_the_program_started_is_stopped_on_windows`、
  `entering_the_core_page_does_not_read_the_version_on_the_ui_thread`（在
  `src/pages/render_tests.rs`）——全部通过。
- 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- 未验证：黑窗是否真的不弹、页面是否流畅、状态是否显示「运行中」——要跑真的程序。
