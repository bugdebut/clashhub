# 设计：内核更新的落盘方式（先写临时文件，再换名）

## 问题

安装内核时把解压结果直接写进 `core/mihomo.exe`。Windows 上正在运行的映像文件不能写，
于是 `File::create` 失败：`ERROR_SHARING_VIOLATION` = 32，界面显示 `os error 32`。

## 决定

1. **两段式落盘**：下载的压缩包放 `core/mihomo.download`，解压结果放 `core/mihomo.new`，
   整份写好（Unix 还要 `chmod 755`）之后，才用一次 `rename` 换到 `core/mihomo.exe`。
   - `rename` 在同一个目录里，是换名而不是复制：装上是原子的。
   - 任何一步失败，`mihomo.exe` 都没被动过，旧内核还能跑。
2. **换名前先停内核**：新增 `core_manager::stop_managed_core()`。
   - 内核服务在跑（`core_service::is_running`）就 `send("stop")`：服务跑的内核是 root/SYSTEM 的，
     程序自己停不掉。
   - 否则 `process::stop_recorded` 停 PID 记录里那个，并删掉记录。
   - 内核本来就没跑就直接返回 `false`，不产生多余动作。
   - 与 `App::stop_core` 用同一条规则；差别是这里先看「有没有在跑」，因为安装完成要据此决定是否重启。
3. **换名带重试**：Windows 上文件可能被别的东西短暂占着（杀毒软件、`mihomo -v` 的版本检查）。
   - 只对「忙」的错误重试：Windows 32（共享冲突）/5（拒绝访问），Unix 16（EBUSY）/26（ETXTBSY）。
   - 每 200ms 一次，最多 20 秒；超时返回带原因的 `DownloadError::Busy`。
   - 超时值做成参数，测试用短超时，不拖时间。
4. **由 App 负责重新启动**：`App::install_release` 在开始安装前记下
   `core_run.running_pid().is_some()`；安装线程结束后（成功或失败）把 `core_run` 置为
   `Stopped` 再调 `start_core`。
   - 用 `start_core` 而不是自己 spawn：TUN 开着时它会让内核服务起内核（`needs_root`），
     免得起来第二个内核抢同一个命名管道。
   - 失败时也重新起：更新失败不该把用户的连接一起弄断。

## 状态与数据流

```
页面「更新内核」/ 版本选择
  → App::install_release（记下 was_running，置 Downloading）
  → 下载线程 download_and_install_release
      → 下载到 core/mihomo.download
      → 解压到 core/mihomo.new（+ chmod）
      → stop_managed_core()       ← 只有换文件这一步停内核
      → rename(mihomo.new → mihomo.exe)，忙则重试
      → 清掉临时文件
  → App 收到结果：改安装状态；was_running 则 core_run=Stopped 并 start_core
```

## 错误与空状态

- 网络/API 错：照旧（`DownloadError::Api` / `Request`）。
- 压缩包坏：`Decompress`，旧内核不动。
- 文件一直占用：`Busy`，文案「内核文件被占用，装不上去：<路径>（<原始错误>）」。
- 暂存文件：无论成败都删；断在中间留下的 `mihomo.new` 下次安装会覆盖。
- 安装状态行仍由 `CoreUpdateState` 驱动，不新增状态。

## 测试策略

- 纯函数/文件级单元测试，不依赖网络与真内核：
  - 坏压缩包不碰目标文件；
  - 好压缩包换掉目标文件且不留暂存文件；
  - Windows 下用一个占着目标文件的进程验证重试（占用解除后成功）；
  - Windows 下一直占用时给出可读错误且按给定超时返回。
- 停机与重启的联动靠 `App::start_core` 既有实现；不新造状态机。

## 真机验证（2026-12-14）

本机 Windows，实时条件：内核 `v1.19.34` 在跑（TUN 开着，所以内核由内核服务以 SYSTEM 起），
`mihomo.exe` 被这个进程占着。跑 `a_real_update_on_this_machine`：

```text
before: Ok("v1.19.34"), running=true
installed v1.19.35 (stopped_core=true)
running again: true
after: v1.19.35
```

- 说明走的就是「先停（这里是让服务停）、再换名、再起」这条新路径，`stopped_core=true` 就是它。
- `mihomo.exe` 61136384 → 61185024 字节，SHA256 `7916F0E5…` → `0D406BCC…`，时间 11:20:55：
  换的确实是新文件，不是「装成功但没换」。
- 内核以新 PID 7576 起来，`after: v1.19.35`：新版本当场生效。
- 全程没有 `os error 32`。旧代码在这台机器上必然失败（写入运行中的映像 → 共享冲突）。
- 目录里没有留下 `mihomo.download`、`mihomo.new`：临时文件按设计清掉了。

