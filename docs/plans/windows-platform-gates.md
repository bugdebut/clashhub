# Windows 平台门：让程序在 Windows 上能编译

## 规划

**目标**

程序在 Windows 上编译不过（`cargo check --all-targets` 退出码 101：bin 9 个错误、test 10 个错误），
所以测试和构建一步都跑不了。给 Unix/macOS 专用的代码加上平台门，让 Windows 能编译、能跑测试、
能出包；macOS 的行为一行不改。

**不做的事**

- 不给 Windows 新写能力（内核提权服务在 Windows 上仍然返回「这个系统还没有让内核提权的办法」）。
- 不改 macOS 的任何表达式，只加 `cfg` 门和非 Unix 分支的最小实现。
- 不改工具链（`rust-toolchain.toml` 仍是 stable + rustfmt + clippy）。

**验收标准**

1. `cargo fmt --check` 通过。
2. `cargo check --all-targets` 在 Windows 上通过。
3. `cargo test` 在 Windows 上通过（平台相关的测试用 `cfg` 门跳过，不算通过）。
4. `cargo clippy --all-targets --all-features -- -D warnings` 通过。
5. `cargo build --release` 通过，`scripts\build-windows.ps1` 产出
   `dist/ClashHub-0.1.0-windows-x86_64.zip`。
6. `git diff` 里 macOS 分支的表达式没有变化。

**涉及范围（页面 ID：无；都是功能模块）**

| 文件 | 问题 |
|---|---|
| `src/features/core_service/service.rs` | 整个模块用 `UnixListener`/`UnixStream`/`PermissionsExt` |
| `src/features/core_service/mod.rs` | `is_running`、`send` 直接用 `UnixStream`；测试导入 macOS-only 的 `install_script` |
| `src/main.rs` | `--core-service` 调 `core_service::service::run` |
| `src/features/core_ws/ws.rs` | `LocalEndpoint::Unix` 分支在 Windows 也编译 |
| `src/features/mihomo_controller/mod.rs` | 同上 |
| `src/features/system_proxy/mod.rs` | `matches_settings` 调 `windows::matches`，但 Windows 版实现被放进了 `linux` 模块（Linux 因此有重复定义和未定义的 `SETTINGS`） |
| `src/tray.rs` | `with_icon_templated` 在 tray-icon 0.26.1 里是 `#[cfg(target_os = "macos")]` |

**风险**

- Windows 从来没在这台机器上编过，这 6 处修完后可能还有新的错误（rustc 在第一批就停了）。
- macOS-only 的辅助函数（`shell_quote`、`apple_quote`、`SERVICE_LABEL`、`OLD_SERVICE_LABELS`、
  `plist_path_of`）在 Windows 上会变成未使用，clippy `-D warnings` 会报 `dead_code`。
- macOS 的行为没法在这台机器上编译验证，只能靠 diff 审查。

**验证命令**

```bash
cargo fmt --check
cargo check --all-targets
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
```

Windows 上每条命令都要在 `vcvars64.bat` + `.cargo\bin` 的环境里跑（MSVC 链接器不在 PATH）。

## 结果（2026-12-06，Windows x86_64，rustc 1.100.1）

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --check` | 0 | 通过 |
| `cargo check --all-targets` | 0 | 通过，零警告（修复前 9 个编译错误） |
| `cargo test` | 0 | 599 通过、0 失败、1 忽略（`the_report_can_be_fetched`，联网测试） |
| `cargo clippy --all-targets --all-features -- -D warnings` | 0 | 通过 |
| `cargo build --release` | 0 | 通过 |
| `pwsh -File scripts\build-windows.ps1` | 0 | `dist/ClashHub-0.1.0-windows-x86_64.zip`（17.4 MB） |

比计划多做的三处：

- clippy 两条：本次加的 `return` 多余；`core_manager` 里 Windows 专用的
  `Ok(required_env_dir("APPDATA")?)` 改成 `required_env_dir("APPDATA")`。
- `the_computer_has_interfaces` 加 `#[cfg(unix)]`：Windows 上 `list()` 按设计返回空列表。
- 非 Unix 上会变成未使用的项加 `#[cfg_attr(..., allow(dead_code))]`：`SERVICE_LABEL`、
  `OLD_SERVICE_LABELS`、`SOCKET_NAME`、`socket_path`、`shell_quote`、`apple_quote`、
  `init_core_writer`、`LocalError::Timeout`、`is_loopback_name`。

需要真实内核的 7 个测试：这台机器原本没装 mihomo，它们第一次跑失败了；按用户决定装了
mihomo v1.19.34（`%APPDATA%\clashhub\core\mihomo.exe`）和四个 geo 文件之后，它们真跑并通过。
