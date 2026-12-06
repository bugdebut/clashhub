# 设计：Windows 平台门

## 原则

- macOS/Unix 的代码路径原样保留，只在它外面加 `#[cfg(unix)]` / `#[cfg(target_os = "macos")]`。
- 非 Unix 分支只做「让编译通过并且语义诚实」的事：没有的能力返回错误，不假装有。
- `LocalEndpoint` 的两个变体在所有平台都编译（模块注释写明了这一点），所以 Windows 上
  `Unix` 分支仍然要存在，只是返回一个说明原因的错误。

## 各处的做法

### `src/features/core_service/mod.rs`

- `pub mod service;` → `#[cfg(unix)] pub mod service;`（`service.rs` 监听 Unix 套接字）。
- `is_running(data_dir)`：`#[cfg(unix)]` 里保留原来的 `UnixStream::connect`；非 Unix 返回 `false`。
- `send(data_dir, command)`：非 Unix 直接返回 `Err("这个系统还没有让内核提权的办法")`
  （和 `install`、`uninstall` 在非 macOS 上的说法一致）。
- 测试：`install_script` 的导入加 `#[cfg(target_os = "macos")]`；
  `a_socket_that_nobody_listens_on_does_not_count_as_the_service` 加 `#[cfg(unix)]`
  （否则 Windows 上 `is_running` 恒为 `false`，测试变成空过）。

### `src/main.rs`

`--core-service` 分支：unix 上照旧运行服务；非 unix 打印「这个系统还没有让内核提权的办法」
并以 1 退出。`service_data_dir()` 在两个平台都保留（参数解析不变）。

### `src/features/core_ws/ws.rs` 与 `src/features/mihomo_controller/mod.rs`

`match endpoint` 的 `LocalEndpoint::Unix` 分支加 `#[cfg(unix)]`；再加一个
`#[cfg(not(unix))]` 分支返回错误（WebSocket：`Err(String)`；控制器：
`LocalError::NotRunning`）。`Pipe` 分支不动。

### `src/features/system_proxy/mod.rs`

把 `mod linux` 里那个用 `reg query` 的 `matches` 移到 `mod windows`。它本来就是 Windows 的实现
（读 `HKCU\...\Internet Settings` 的 `ProxyEnable` / `ProxyServer`），放错模块导致
Windows 缺 `windows::matches`、Linux 有重复定义和未定义的 `SETTINGS`。函数体不改。

### `src/tray.rs`

`TrayIconBuilder` 先 `.with_menu(...)`，然后 `#[cfg(target_os = "macos")]` 用
`.with_icon_templated(icon)`、其他平台用 `.with_icon(icon)`，再接原来的
`.with_menu_on_left_click(false).with_menu_on_right_click(true).with_tooltip("ClashHub").build()`。
Windows 上托盘图标不是模板图（`tray_icon()` 已经按平台选图）。

## 状态与数据流

没有新增状态。平台门只影响编译期，运行时行为在 macOS/Unix 上不变。

## 错误与空状态

- Windows 上内核提权服务：`install`、`uninstall`、`send` 都返回
  「这个系统还没有让内核提权的办法」，`is_running` 为 `false`，`is_installed` 为 `false`
  （后两个原本就是这样）。
- Windows 上 `LocalEndpoint::Unix`：请求返回「这个系统上没有 Unix 套接字：<路径>」。
  `LocalEndpoint::from_settings` 在 Windows 上只产生 `Pipe`，所以正常流程走不到这个分支。

### 其它两处（计划外）

- `src/features/core_manager/mod.rs`：Windows 专用的 `data_parent` 里 `Ok(required_env_dir("APPDATA")?)`
  去掉多余的 `Ok`/`?`（clippy `needless_question_mark`）。只影响 Windows。
- `src/features/network_interfaces/mod.rs`：`the_computer_has_interfaces` 加 `#[cfg(unix)]`；
  Windows 上 `list()` 返回空列表，这个断言不可能成立。

## 测试策略

- 现有单测全部保留；平台相关的（Unix 套接字、macOS 的 `install_script`/`uninstall_script`）
  用 `cfg` 门，不在 Windows 上假装通过。
- 门禁：`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、
  `cargo clippy --all-targets --all-features -- -D warnings`。
- macOS 行为不变：靠 `git diff` 审查（macOS 分支只多出 `cfg` 属性）。
