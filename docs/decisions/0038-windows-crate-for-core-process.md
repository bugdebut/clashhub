# 0038：Windows 上用 windows crate 管内核进程

## 背景

程序在 Windows 上要核对「这个 PID 是不是我起的那个 mihomo」（按完整路径），并停掉它。
原来靠 `ps` 和 `kill`，这两个命令 Windows 没有，所以内核启动后状态被判成「已退出」，
「停止」也停不掉。另外程序是 GUI 程序，起控制台子进程会弹黑窗。

## 候选方案

1. **`windows` crate 直接依赖**（0.62.2，已在依赖树里，经 gpui-pre-windows）：
   `OpenProcess` + `QueryFullProcessImageNameW` + `TerminateProcess` + `CREATE_NO_WINDOW`。
   能拿到完整路径，身份核对不变弱；不起子进程，探测快。
2. **`windows-sys` 直接依赖**（0.61.2 也在树里）：更轻，但只有裸 FFI，没有 `Result` 包装；
   两种都能用，`windows` 的错误处理更省事。
3. **`tasklist` / `taskkill`**：不加依赖，但 `tasklist` 只给映像名，拿不到完整路径，
   「不误杀别的 mihomo」这条保证会变弱；`wmic` 在新系统上已被移除。
4. **PowerShell `Get-CimInstance`**：能拿到路径，但每次探测起一个 PowerShell（几百毫秒），
   而探测每 2 秒一次。

## 决策

采用方案 1：`[target.'cfg(target_os = "windows")'.dependencies] windows = { version = "0.62",
features = ["Win32_Foundation", "Win32_System_Threading"] }`，只在
`src/features/core_manager/process.rs` 里使用。

后来日志的本地时间（`GetTimeZoneInformation` + `SystemTimeToTzSpecificLocalTime`）也用它，
在 `src/features/logging/datetime.rs` 里，特性加了 `Win32_System_Time`（和测试用的
`Win32_System_SystemInformation`）。

## 理由

- 保住「按完整路径核对身份」这条保证。
- 探测不再起子进程，内核管理页和每 2 秒一次的状态探测都更快。
- 不新增 crate（0.62.2 已在 lockfile 里），只多一个直接依赖和两个特性。
- 许可证 MIT OR Apache-2.0，与项目已有依赖一致。

## 后果

- `windows` 成为直接依赖，Windows 之外的平台不编译它。
- 特性 `Win32_System_Threading`、`Win32_Foundation` 要在 `Cargo.toml` 里显式打开
  （gpui-pre-windows 已经打开，声明出来是为了不依赖别人的特性集）。
- Windows 上停止内核是 `TerminateProcess`（没有 SIGTERM），内核来不及做收尾。

## 回退

把 `process.rs` 里的 Windows 分支换回 `tasklist`/`taskkill`，并从 `Cargo.toml` 去掉 `windows`；
macOS/Unix 的代码不受影响。
