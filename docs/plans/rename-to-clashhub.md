# 项目、仓库、程序包改名为 ClashHub

## 规划

**问题**

程序现在叫 Yanet-Clash ✓：Cargo 包 ✓、可执行文件 ✓、macOS 的程序包 ✓（`dist/Yanet-Clash.app` ✓）✓、
bundle id ✓、界面上的名字 ✓、托盘的提示 ✓、数据目录 ✓、日志文件名 ✓、Windows 的命名管道 ✓、
内核服务的标签 ✓、查新版的仓库 ✓、User-Agent ✓、Linux 的桌面项 ✓，还有项目目录本身 ✓。

**目标**

1. 一切都叫 ClashHub ✓：包 ✓、程序包 ✓、界面 ✓、数据目录 ✓、日志 ✓、管道 ✓、服务 ✓、
   仓库地址 ✓、User-Agent ✓、文档 ✓。
2. 改了名 ✓ 东西不能丢 ✓：数据目录 ✓ 整个搬过去 ✓（订阅 ✓、设置 ✓、日志 ✓ 都在里面 ✓）✓，
   老的内核服务 ✓ 也卸得掉 ✓。

**验收标准**

1. `cargo build` ✓ 出来的可执行文件叫 `ClashHub` ✓，Cargo 包叫 `clashhub` ✓。
2. `scripts/build-macos-app.sh` ✓ 做出 `dist/ClashHub.app` ✓，bundle id ✓ 是 `com.clashhub.app` ✓。
3. 界面上的名字 ✓（左上角 ✓、关于页 ✓、托盘提示 ✓）✓ 都是 ClashHub ✓。
4. 数据目录 ✓ 是 `clashhub` ✓；老的 `yanet-clash` 目录 ✓ 第一次启动时 ✓ 整个搬过去 ✓，
   搬不动时 ✓ 日志里说清 ✓。
5. 内核服务 ✓ 的标签 ✓ 是 `com.clashhub.core` ✓；老的 `com.yanet.clash.core` ✓
   装新的 ✓ 或卸旧的 ✓ 时 ✓ 一并清掉 ✓。
6. Windows 的管道 ✓ 是 `\\.\pipe\clashhub-mihomo` ✓；日志文件 ✓ 是 `clashhub.log` ✓；
   User-Agent ✓ 是 `ClashHub` ✓；查新版的仓库 ✓ 默认是 `clashhub/clashhub` ✓。
7. 代码里 ✓ 文档里 ✓ 脚本里 ✓ 都不再出现旧名字 ✓（只剩迁移用的那几处 ✓）。
8. `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、
   `cargo clippy --all-targets --all-features -- -D warnings` ✓ 全过 ✓。

**影响范围**

- `Cargo.toml` ✓、`Cargo.lock` ✓。
- `src/features/core_manager/mod.rs` ✓：数据目录 ✓、迁移 ✓、管道 ✓。
- `src/features/core_service/mod.rs` ✓：服务标签 ✓、老标签 ✓。
- `src/features/logging/mod.rs` ✓：日志文件名 ✓。
- `src/features/app_update/mod.rs` ✓：仓库 ✓、User-Agent ✓。
- `src/ui/main_menu.rs` ✓、`src/tray.rs` ✓、`src/pages/about.rs` ✓：名字 ✓。
- `src/features/core_manager/download.rs` ✓、`geodata.rs` ✓：User-Agent ✓。
- 各个测试的临时目录名 ✓（`yanet-clash-…-test-…` ✓ → `clashhub-…-test-…` ✓）。
- `scripts/build-macos-app.sh` ✓、`build-linux.sh` ✓、`install-linux.sh` ✓、`build-windows.ps1` ✓。
- `README.md` ✓、`docs/**` ✓。
- 项目目录 ✓：`Projects/yanet-clash` ✓ → `Projects/clashhub` ✓。

**风险**

- 数据目录搬家 ✓：搬之前 ✓ 先把程序自己起的内核 ✓ 停掉 ✓（它还指着老目录 ✓）✓；
  搬不动 ✓（磁盘满 ✓、权限 ✓）✓ 就把话写进日志 ✓，程序 ✓ 用新目录 ✓ 继续 ✓。
- 老的内核服务 ✓ 还在跑 ✓（root 起的 ✓ 程序停不了 ✓）：装新的 ✓ 或卸旧的 ✓ 的时候 ✓
  一并清掉 ✓；清不掉 ✓ 就说清楚 ✓。
- GitHub 上的仓库 ✓：这台机器上没有远端 ✓ 也没有 `gh` ✓，改不了 ✓ →
  仓库里的默认值 ✓ 改成 `clashhub/clashhub` ✓，远端那个 ✓ 要用户自己去改 ✓。

**回退**

把名字改回去 ✓ 就行 ✓；数据目录 ✓ 反向搬回去 ✓ 也能用 ✓（搬过一次以后 ✓ 就搬不动了 ✓，
除非手动搬 ✓）。

## 设计

**名字**

| 地方 | 原来 | 现在 |
|---|---|---|
| Cargo 包 | `yanet-clash` | `clashhub` |
| 可执行文件 | `Yanet-Clash` | `ClashHub` |
| macOS 程序包 | `Yanet-Clash.app` | `ClashHub.app` |
| bundle id | `com.yanet.clash` | `com.clashhub.app` |
| 内核服务标签 | `com.yanet.clash.core` | `com.clashhub.core` |
| 数据目录 | `yanet-clash` | `clashhub` |
| 日志文件 | `yanet-clash.log` | `clashhub.log` |
| Windows 管道 | `\\.\pipe\yanet-clash-mihomo` | `\\.\pipe\clashhub-mihomo` |
| 查新版的仓库 | `yanet-clash/yanet-clash` | `clashhub/clashhub` |
| User-Agent | `yanet-clash` | `ClashHub` |
| Linux 桌面项 | `yanet-clash` | `clashhub` |
| 界面上的名字 | `Yanet-Clash` | `ClashHub` |

**数据目录搬家**

`core_manager::migrate_data_dir()` ✓：程序一启动 ✓ 就跑 ✓（`main` ✓ 里 ✓ 最前面 ✓）。

1. 新目录 ✓ 已经有了 ✓ → 老目录 ✓ 里的东西 ✓ 一个一个 ✓ 搬进去 ✓，
   新目录里 ✓ 已经有了的 ✓ 留在原地 ✓（新目录 ✓ 算数 ✓）。
2. 老目录 ✓ 没有 ✓ → 什么都不做 ✓。
3. 老目录 ✓ 有 ✓ → 程序自己起的内核 ✓ 先停掉 ✓（它还指着老目录 ✓）✓ →
   整个目录 ✓ 搬过去 ✓ → 日志里说一句 ✓。
4. 搬不动 ✓ → 日志里说清 ✓ 搬不了 ✓ 和该搬到哪 ✓，程序 ✓ 用新目录 ✓ 继续 ✓。

**内核服务**

- `SERVICE_LABEL` ✓ 换成新的 ✓；老的标签 ✓ 记在 `OLD_SERVICE_LABELS` ✓ 里 ✓。
- `is_installed()` ✓：新的 ✓ 或老的 ✓ 装了 ✓ 就算装了 ✓（页面 ✓ 如实说 ✓）。
- 装服务 ✓ 的脚本 ✓：先把老的 ✓ 卸掉 ✓（`bootout` ✓ + 删 plist ✓）✓，
  免得两个内核 ✓ 抢同一个端口 ✓。
- 卸服务 ✓ 的脚本 ✓：新的 ✓ 和老的 ✓ 一并卸 ✓。

**测试**

- 数据目录搬家 ✓：老目录 ✓ 有 ✓ 新目录 ✓ 没有 ✓ → 搬过去 ✓，里面东西 ✓ 还在 ✓；
  新目录 ✓ 已经有了 ✓ → 老目录里的东西 ✓ 搬进去 ✓、新目录里的 ✓ 不动 ✓。
- 服务 ✓：老的标签 ✓ 也在 ✓ `is_installed` ✓ 里 ✓；装 ✓ 和卸 ✓ 的脚本 ✓
  都提到老的标签 ✓。
- 测真实内核的测试 ✓（校验配置 ✓ 那几个 ✓）✓：内核 ✓ 可能在老目录里 ✓，
  所以测试 ✓ 用 `mihomo_path_on_this_machine()` ✓ 找 ✓，不搬用户的东西 ✓。
