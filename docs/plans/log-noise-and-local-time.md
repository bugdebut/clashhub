# 程序日志：过滤框架的窗口句柄噪音，Windows 用本地时间

## 规划

**目标**

1. 程序日志里不再出现 GPUI 在窗口销毁后写的那几类 ERROR。
2. Windows 上日志时间用本地时间（原来回退到 UTC）。

**根因**

- 那些 ERROR 的作用域是空的 `[]`：`gpui-pre-util` 的 `log_err()` 用调用方文件路径当模块名，
  而 crate 来自 cargo 仓库，算出来是空的。内容是 `GetWindowPlacement` 对已失效的 HWND、
  已注销窗口的激活事件、无障碍访问已销毁的窗口、`GetCursorPos` 被拒。
- `datetime::from_unix_seconds` 只在 `#[cfg(unix)]` 下用 `localtime_r`，其它平台回退到 UTC。

**不做的事**

- 不过滤其它框架错误。
- 不改日志的格式和轮转规则（轮转跟着本地时间走）。

**验收标准**

1. 四类噪音不写进日志，程序自己的行和别的框架错误照旧写。
2. `from_unix_seconds` 在 Windows 上与 `GetLocalTime` 一致。
3. 四道门禁通过。

## 设计

- `src/features/logging/mod.rs`：`is_framework_noise(message)` 按 Windows 的错误码和框架的
  英文前缀判断（`0x80070578`、`0x80040102`、`handling active status change for window`、
  `unable to get cursor position`），在 `log()` 里直接返回。用错误码而不是本地化的文字，
  英文系统上同样生效。
- `src/features/logging/datetime.rs`：Windows 分支用 `GetTimeZoneInformation` +
  `SystemTimeToTzSpecificLocalTime` 把 UTC 的 `SYSTEMTIME` 换成本地时间；拿不到时区就回退 UTC。
  `Cargo.toml` 的 `windows` 特性加 `Win32_System_Time`、`Win32_System_SystemInformation`。

## 结果（2026-12-06，Windows x86_64）

- 新增测试 3 个，先确认失败再实现：噪音过滤两个（写什么算噪音、程序自己的行要留着）、
  本地时间一个（与 `GetLocalTime` 对照）——全部通过。
- 门禁：`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（618 通过、1 忽略）、
  `cargo clippy --all-targets --all-features -- -D warnings` 0。
- 未验证：真程序里窗口销毁时是否还有别的噪音（要跑程序观察日志）。
