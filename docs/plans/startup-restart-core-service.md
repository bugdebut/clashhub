# 程序启动时尝试重启内核服务：规划

## 规划

**目标**

程序每次启动时（宿主进程启动一次），如果内核提权服务（`core_service`）已安装，尝试重新启动该服务（与设置页「重启服务」按钮一致：让服务停掉它跑着的内核并重新启动），使上次运行遗留的内核按本次启动的配置重新起来。

**事实**

- 程序采用宿主 + 主窗口子进程模型：静默启动（`silent-launch: true`）时只有宿主，主窗口子进程不会启动（`src/main.rs`）。因此启动动作必须放在宿主 `main.rs`，不能只放在窗口进程的 `App::build`（每次打开主窗口都会执行）。
- `core_service` 的安装状态：macOS 看 launchd plist，Windows 走 `schtasks /Query`（阻塞，必须在后台线程）；Windows 计划任务名为 `ClashHubCoreService`，任务进程是 `ClashHub.exe --core-service <data_dir>`。
- 服务协议：`start`、`stop`、`restart`、`quit`；`restart` 是 `stop_core` 后 `start_core`。
- 「退出程序时也退出内核服务」关闭（默认）时，退出程序后服务和内核都还在；下次启动时 `App` 探测到内核已在运行会跳过 `start_core`，内核不会按新配置重启。
- 服务已安装但未在跑（例如勾选退出时停止服务后再次启动）：Windows 上计划任务已注册，可用 `schtasks /Run /TN ClashHubCoreService` 无提权拉起；但任务指向的程序路径要与当前程序一致（`core-service-task.txt` 标记），否则不应擅自拉起旧程序。macOS 则尝试 `launchctl kickstart system/com.clashhub.core`，不弹密码框。

**验收标准**

1. 宿主启动时后台执行一次检查：未安装服务时什么都不做、不写日志错误；已安装时尝试重启服务。
2. 服务在跑时发送 `restart`；服务已安装但没在跑时，先无提权尝试拉起助手（Windows 校验任务指向当前程序），等待最多 5 秒再发送 `restart`。
3. 所有阻塞操作（`schtasks` 查询、命名管道等待、服务回答）在后台线程执行，不阻塞窗口打开或宿主初始化；失败只写 `[core]` 警告日志，不弹 UAC/授权框。
4. 与主窗口 `core_auto_start` 并发时，`start_core_with_elevation` 在服务返回 `start` 失败后复查 PID，如果内核已在运行则按成功返回，不把并发重启显示为启动失败。
5. 单元测试覆盖：未安装不动作、已运行直接发 `restart`、未运行先拉起再发 `restart`、拉起失败/等不到不发送 `restart`；`service_start_result` 四种组合。
6. `scripts/check.ps1` 四道门禁全部退出码 0。

**影响区域与模块**

- 无页面/区域 ID 变化（不涉及 UI 布局与导航）。
- `src/main.rs`：宿主启动时后台调用。
- `src/features/core_service/mod.rs`：`restart_if_installed`、`restart_service_with`、`start_helper`、`start_task`。
- `src/app.rs`：`start_core_with_elevation` 复查已运行内核（`service_start_result`）。
- 文档：`docs/architecture.md`、`CHANGELOG.md`、本计划与设计文档。

**风险**

- 已有服务任务指向旧路径时不会自动拉起，只记录警告（避免启动时弹 UAC 或运行旧程序）；用户可到设置页重新安装/启动服务。
- macOS 未在真机验证；`launchctl kickstart` 在非 root 下可能返回权限错误，只记警告。
- 宿主启动重启与窗口进程自动启动内核可能并发，由 `service_start_result` 兜底；极端情况下窗口显示的 PID 可能短暂滞后，进入内核页会刷新。

## 实施记录

- 改动文件：`src/main.rs`、`src/features/core_service/mod.rs`、`src/app.rs`、`docs/architecture.md`、`docs/features-detail.md`、`CHANGELOG.md`，新增本计划与 `docs/designs/startup-restart-core-service.md`。
- 测试：`pwsh -NoProfile -File C:\Projects\clashhub\scripts\check.ps1` 退出码 0；四项退出码均 0（`cargo fmt --check`、`cargo check --all-targets`、`cargo clippy --all-targets --all-features -- -D warnings`；`cargo test` 911 通过 / 0 失败 / 2 忽略）；工具链 `stable-x86_64-pc-windows-msvc`（`rust-toolchain.toml` 覆盖），rustc 1.100.1。
- 未验证：未在真机触发启动重启（会重启当前用户运行中的内核服务与 mihomo PID 6592）；macOS 分支只过编译，未在 macOS 运行。
