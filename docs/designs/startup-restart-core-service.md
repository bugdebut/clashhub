# 设计：程序启动时尝试重启内核服务

## 位置与时机

- 宿主进程 `src/main.rs` 的 `init` 中，`features::logging::init(cx)` 之后启动一个独立线程，每次程序启动只执行一次。静默启动只有宿主，也能生效。
- 不让主线程等待：`is_installed`（Windows 启动 `schtasks`）与 `send`（等待服务执行完 `restart`）都可能耗时数秒，全部在后台线程完成。
- 结果日志：成功写 `[core]` info；未安装不写日志；失败写 `[core]` warn，不弹窗、不触发 UAC。

## 服务模块接口

`src/features/core_service/mod.rs` 新增：

- `pub fn restart_if_installed(data_dir: &Path) -> Result<bool, String>`
  - `is_installed()` 为假 → `Ok(false)`。
  - 已安装且 `is_running` 为真 → `send(data_dir, "restart")`，成功返回 `Ok(true)`。
  - 已安装但没在跑 → 调 `start_helper(data_dir)`（无提权）→ 最多等待 5 秒（50 × 100ms）直到 `is_running` → 发送 `restart`；起不来或超时返回 `Err`。
- 内部 `restart_service_with(installed, is_running, start_helper, send_restart, wait_step, attempts)`：把系统调用作为闭包注入，便于单元测试；公开函数用真实闭包调用它。
- `start_task()`（Windows）：隐藏窗口执行 `schtasks /Run /TN ClashHubCoreService`，`install` 复用它。
- `start_helper(data_dir)`：
  - Windows：校验 `core-service-task.txt` 记录的程序路径等于当前 `current_exe()`，一致才 `start_task()`；不一致返回错误（避免启动旧程序或弹 UAC）。
  - macOS：执行 `launchctl kickstart system/com.clashhub.core`，失败返回 stderr 文本。
  - 其他平台：返回不支持错误。

## 与自动启动内核的并发

`src/app.rs` 的 `start_core_with_elevation`（TUN 路径）把「发送 `start` + 探测 PID」抽成 `service_start_result(result, probe)`：

- `send` 成功且探测到 `Running { pid }` → `Ok(pid)`；探测不到 → 保持原错误「内核服务说它起了内核，可它不在跑」。
- `send` 失败但探测到 `Running { pid }` → 说明服务侧已在重启或内核已被服务重启起来，按成功返回 `Ok(pid)`，避免启动瞬间的并发重启在界面上报错。
- `send` 失败且没有运行中的内核 → 返回原错误。

## 错误与空状态

- 未安装服务：静默跳过。
- 已安装但没在跑且无法无提权拉起（任务指向别的程序、macOS 无权限）：记警告，不影响启动流程；窗口的自动启动内核仍按原有路径（需要时会调用 `install`）处理。
- 失败只写日志，不阻塞其他启动工作（托盘、浮窗、PAC 刷新等）。

## 测试

在 `src/features/core_service/mod.rs` 的 `tests` 模块增加：

- `startup_restart_does_nothing_without_the_service`
- `startup_restart_asks_a_running_service_to_restart`
- `startup_restart_starts_a_registered_helper_before_restarting`
- `startup_restart_gives_up_when_the_helper_does_not_start`
- `startup_restart_does_not_send_when_the_helper_fails`

在 `src/app.rs` 增加 `service_start_result` 测试：成功+在跑、成功+不在跑、失败+在跑、失败+不在跑。

## 实施记录

- `src/main.rs` 在 `logging::init` 之后启动后台线程调用 `restart_if_installed`，成功写 info「程序启动时重启了内核服务」，未安装不写，失败写 warn。
- `core_service` 新增 `restart_if_installed` / `restart_service_with` / `start_helper`（Windows、macOS、其他平台三份）与 Windows `start_task`；`install` 改为复用 `start_task`。
- `app.rs` 的 `start_core_with_elevation` 改用 `service_start_result`。
- 单测与门禁结果见 `docs/plans/startup-restart-core-service.md` 的实施记录。
