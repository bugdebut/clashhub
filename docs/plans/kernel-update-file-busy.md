# 计划：内核更新时写不进正在运行的内核文件（os error 32）

## 目标

1. 内核正在运行时更新内核也能装上，不再报 `os error 32`。
2. 更新装不上时给出能看懂、能动手的原因（文件被占用），而不是裸的 `os error 32`。
3. 装不上不能把已装好的内核弄坏；装机过程要么换成新的，要么原来的一动不动。

## 现象与复现

- 现象：内核在跑时点「更新内核」/ 在版本选择里装别的 Release，安装失败，界面显示
  `vX 安装失败：file system error: os error 32`。
- 复现（本机 Windows，内核 PID 19476 正在跑）：

  ```powershell
  $p = "$env:APPDATA\clashhub\core\mihomo.exe"
  [System.IO.File]::OpenWrite($p)   # HResult=0x80070020
  ```

  报错原文：`The process cannot access the file ... because it is being used by another process.`
  Windows 的 `ERROR_SHARING_VIOLATION` 就是 32，Rust 显示成 `os error 32`。

## 根因

- `src/features/core_manager/download.rs` 的 `install_from_gz` / `install_from_zip` 直接
  `File::create(destination)`，`destination` 就是正在运行的 `core/mihomo.exe`。
- `download_release` 在替换之前从不停止内核：`App::install_release` 只起一个下载线程，
  没有碰 `core_run`。
- Windows 不允许写入正在运行的映像文件（占着共享冲突），所以这一步必然失败；
  macOS/Linux 可以直接覆盖，所以这个 bug 只在 Windows 上被看见。
- 顺带的风险：直接覆盖目标文件时，内容写到一半失败就会留下半个内核（Windows 上是在打开时就失败，
  没有损坏；但别的平台会）。改成先写临时文件再换名，两条都解决。

## 影响的页面 / 区域

- `page.core`（内核管理，`src/pages/settings/core.rs`）：安装状态那行的文案来源不变，
  失败原因变清楚。
- 版本选择对话框（`src/pages/settings/release_modal.rs`）：安装按钮的行为不变。
- 不改导航、不改区域 ID、不加页面。

## 影响的模块

- `src/features/core_manager/download.rs`：解压到 `core/mihomo.new`，整份写好后才换名；
  换名带重试与超时，失败给「被占用」的说法。
- `src/features/core_manager/mod.rs`：新增「停掉正在跑的内核」，内核服务在跑就让它停，
  否则停 PID 记录里的那个 —— 与内核管理页的规则一致。
- `src/app.rs`：`install_release` 记住安装前内核是否在跑；装完（成功或失败）把它重新起起来。
- 不动 `App::start_core` / `stop_core` 的语义。

## 验收标准

1. 内核运行中安装新 Release：安装成功，页面的当前版本与「已安装」显示新版本，内核用新版本重新跑起来。
2. 安装期间不会出现两个内核：换名前停掉，装完用 `App::start_core` 起（TUN 开着时仍走内核服务）。
3. 安装失败（网络、压缩包坏、文件一直占用）时：已装的内核文件内容不变，内核恢复成安装前的样子（该跑就跑）。
4. 文件一直占用时，错误信息说明是内核文件被占用，并带上原始错误，不只有 `os error 32`。
5. 内核没在跑时安装：不产生多余的停/起动作。
6. 门禁通过：`scripts/check.ps1`（fmt / check / test / clippy -D warnings）。

## 测试

- `download.rs` 单元测试：
  - 坏压缩包：目标内核内容保持原样，返回错误。
  - 好压缩包：目标内核内容被换掉，暂存文件不留下。
  - Windows：目标文件被一个正在跑的程序占着时，换成新文件的行为是重试后成功（占用的进程结束后）。
  - Windows：一直占用时，错误信息里能读到「占用」与文件名，且超时可控（不拖 20 秒）。
- 现有 `install_from_zip` 的两条测试保持通过。

## 风险

- **停内核会让用户的连接断一下**：更新本来就要换内核，只有装成功/失败后重新起回来才能保持可用；
  下载阶段不停，只有换文件那一刻停。
- **内核服务跑着的内核是 root/SYSTEM 的**：程序自己杀不掉，必须让服务停 —— 复用
  `core_service::is_running` + `send("stop")`，与 `App::stop_core` 同一条规则。
- **模块依赖**：`core_manager` 会用到 `core_service`，而 `core_service` 已经用到 `core_manager`。
  Rust 同 crate 内允许；规则放在 `core_manager` 一处，避免两处判断不一致。
- **杀毒软件/版本检查短暂占用**：重试窗口 20 秒覆盖；超时后报占用，用户可重试。

## 结果（2026-12-14）

- 本机真机验证：`v1.19.34` → `v1.19.35`，`stopped_core=true`，内核以新 PID 起来，全程无 `os error 32`。
- 门禁：fmt / check / test / clippy 全 0（781 条通过，另有 2 条 ignored）。

