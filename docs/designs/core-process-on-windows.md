# 设计：内核进程在 Windows 上

## 模块与边界

- `features/core_manager/process.rs` 拥有「起子进程、核对进程身份、停进程」三件事；
  `windows` crate 只在这个文件里出现，类型不外泄。
- `features/core_manager/mod.rs` 的 `installed_version` 复用同一个「不起窗口的命令」。

## 各处的做法

### 不弹窗口的命令

```rust
pub fn command_without_window(program: &Path) -> std::process::Command
```

Windows 上加 `CREATE_NO_WINDOW`（`std::os::windows::process::CommandExt::creation_flags`）；
其它平台就是普通 `Command`。`validate_config`、`start_managed`、`installed_version` 都用它。

### 进程身份

- Unix：`ps -o comm= -p <pid>`（不变）。
- Windows：`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` +
  `QueryFullProcessImageNameW` 读完整路径；句柄用完就 `CloseHandle`。不再起子进程。
- `is_managed_executable` 在 Windows 上按大小写不敏感比较（Windows 路径不区分大小写），
  其它平台仍然精确比较。

### 停止

- Unix：SIGTERM，宽限期后 SIGKILL（不变）。
- Windows：`OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess`。Windows 没有 SIGTERM，
  Go 运行时也收不到 `CTRL_BREAK`（内核没有控制台），所以直接终止；终止前仍然先核对身份，
  宽限期循环保留（进程消失即返回）。

### 不卡页面

- `refresh_installed_version(cx)`：后台线程跑 `mihomo -v`，`cx.spawn` 轮询通道后写回
  `settings.current_version`；进入页面立刻返回。
- `refresh_core_state(cx)`：后台线程跑 `probe_recorded`，同样轮询写回。
- 安装内核成功后的那处同步读取也改成调用 `refresh_installed_version(cx)`。
- `build_state` 启动时读一次版本仍然同步（那时窗口还没出现）。

## 错误与空状态

- `OpenProcess` 失败（进程不在了、没有权限）：`observed_executable` 返回 `None`，
  和 Unix 上 `ps` 失败一样。
- `TerminateProcess` 失败：返回错误文字，和 `kill` 失败一样。

## 测试策略

- 纯逻辑：`is_managed_executable` 在 Windows 上大小写不敏感（单测）。
- Windows 集成：起一个长运行的子进程（`cmd /c ping -n 30 127.0.0.1`），
  `observed_executable` 读得到路径；`stop_managed` 返回 `true` 且进程消失；`#[cfg(windows)]`。
- Unix 的既有测试不动。
- 手动：启动内核无黑窗、页面秒开、状态与停止正常。
