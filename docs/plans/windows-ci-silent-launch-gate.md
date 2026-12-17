# Windows CI：静默启动的 macOS 私有实现不进入其他平台

## 规划

**目标**

`c255d20`（静默启动隐藏 Dock 图标）在 `src/features/application_config/mod.rs` 里加了
`silent_launch_at` 与 `ApplicationSettings::silent_launch_before_start`，只有 `src/main.rs`
里的 `#[cfg(target_os = "macos")]` 分支调用。Windows 的两个 CI 作业（`windows-latest`、
`windows-11-arm`）因此把两者判为 `dead_code`，`clippy --all-targets --all-features -- -D warnings`
退出码 101，整个 CI 失败。

**不做的事**

- 不改 macOS 的行为和表达式；只给这两个只给 macOS 用的实现加平台门。
- 不关掉 `dead_code` 警告，也不把 macOS 的私有实现留在其他平台的编译单元里。

**验收标准**

1. `silent_launch_at`、`ApplicationSettings::silent_launch_before_start` 与对应单测都只在
   `target_os = "macos"` 下编译。
2. 非 macOS 目标不再包含这两个符号，不再出现 `dead_code` 错误。
3. `scripts/check.sh` 在 macOS 上四道检查退出码都是 0。
4. 推送后 Windows 的两个 CI 作业恢复通过。

**涉及范围（页面 ID：无；功能模块 `application_config`）**

| 文件 | 改动 |
|---|---|
| `src/features/application_config/mod.rs` | 两个仅 macOS 使用的函数和它们的单测加 `#[cfg(target_os = "macos")]` |
| `docs/plans/windows-ci-silent-launch-gate.md` | 本记录 |
| `CHANGELOG.md` | `Unreleased` 记录 |

**风险**

- 本机是 macOS，Windows 目标的交叉构建卡在 `ring` 的 C 构建（本机没有 Windows SDK 头文件）；
  需由 GitHub Actions 的 `windows-latest` / `windows-11-arm` 确认。
- Windows 上少跑一条单测（`the_silent_start_is_read_before_the_application_exists`）：
  被测助手只在 macOS 编译。

## 结果

- 改动：`src/features/application_config/mod.rs` 里 `silent_launch_at`、
  `ApplicationSettings::silent_launch_before_start` 与单测
  `the_silent_start_is_read_before_the_application_exists` 都加了
  `#[cfg(target_os = "macos")]`；macOS 分支的表达式一行未改。
- macOS 门禁 `bash scripts/check.sh`：fmt、check、test、clippy 退出码全部 0；
  **827 通过 / 0 失败 / 2 忽略**。
- 本机交叉编译 Windows 目标不可用：`ring` 的 C 构建缺 Windows SDK 头文件（`assert.h`），
  所以 Windows 上改用 GitHub Actions 的 `windows-latest` 与 `windows-11-arm` 作业确认。
