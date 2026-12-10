# 优化方案评估：PGO 与 Windows ARM64

## 规划

**目标**

评估《针对 macOS 和 Windows 双平台架构优化.md》对 ClashHub 的适用性，给出修订后的路线。

**验收标准**

1. 方案里每一条优化项都给出「结论 + 依据」（依据要么指向仓库文件，要么指向本机的实测）。
2. PGO 给出可执行的插桩 → 采集 → 合并 → 出包步骤，且步骤在本机被实测过。
3. 指出目标平台（macOS arm64 / Windows x64 / Windows arm64）的缺口与前置条件。

**不做的事**

不改 `Cargo.toml`、不改脚本、不动 CI、不提交代码。本文件是本轮唯一新增的文件。

**目标平台**

macOS arm64、Windows x64、Windows arm64（三份产物，PGO 的 profile 也分三份）。

## 评估：逐条结论

| 方案项 | 文档写的 | 本仓库现状 | 结论 |
|---|---|---|---|
| `lto = "thin"` | 换成 thin | 已经是 `lto = "fat"`（`Cargo.toml`） | **不做**：thin 是运行时性能上的降级，只是把构建时间换回来 |
| `opt-level = 3` | 改成 3 | `opt-level = "s"`，按体积编译，有实测数据 | **有条件**：仓库自己记了「`opt-level = "s"` 偏体积，界面渲染可能略慢（未实测）」，这才是唯一值得测的点；但它与体积目标冲突，须走 ADR |
| `panic = "abort"` | 加上 | `docs/plans/release-profile-size.md` 已明确否决 | **不做**：会改变行为；本程序有 40 多处 `thread::spawn`，后台线程 panic 会带走整个 GUI，且未找到 Job Object 之类的子进程兜底 |
| `strip = true` | 改成 true | `strip = "symbols"` | 保持现状 |
| PGO 流程 | CI 里自动插桩 + 跑 60 秒 + 合并 | 无 llvm-tools 组件；GUI 程序在 CI 里采不到真实操作 | **方向对，流程要重做**：见下面「PGO 正确做法」 |
| SmallVec | 跨平台通用 | 流量图每秒 1 个样本，`traffic_points` 是 map/collect（`src/pages/components/core_charts.rs:34`） | **不做**：没有热点可优化；还要新增 crate，与「不新增 crate」的依赖政策相悖 |
| Cow | 跨平台通用 | 已在用（`src/main.rs` 的资源加载） | 已满足，无需改动 |
| SoA | 跨平台通用 | 节点存在 SQLite 里（`src/features/subscription_manager/nodes.rs` 的 `NodeRecord`），界面是虚拟化表格 | **不做**：要重写存储层与渲染层，收益不可测 |
| SIMD（portable_simd / wide） | 图表计算加速 | 图表每秒 1 个样本，绘制在 GPU 侧；没有可 SIMD 的数组 | **整条删掉**：收益为 0，成本是 Nightly 或新依赖 |
| mimalloc 按平台拆分 | Windows / macOS 分开配置 | 已经是全局分配器（`src/main.rs` 的 `#[global_allocator]`，ADR 0041） | **空操作**：macOS 的 `local_dynamic_tls` 是可选的小改进，收益未测；文档的「要分发 mimalloc.dll」只对动态链接成立，本项目是静态链接 |
| CI 双平台 PGO | yaml 从零拼 | 现有 `build.yml` 是 windows + macos + release 三个 job；`ci.yml` 的四道门禁在 macOS 上跑 | **不照抄**：见「CI 该做什么」 |
| Windows ARM64 | 文档完全没提 | 仓库只有 x86_64：脚本的 zip 名写死、CI 只有一个 Windows job | **最大的缺口**：见下面「先补 ARM64」 |

优先级表里的收益数字（5–10%、10–20% CPU 降低、5–15%）没有出处，不能当验收标准。

## PGO 正确做法（本机已实测）

探针工程：`target/pgo-probe`（一次性工程，不在版本控制里）。rustc 1.100.1 / Windows x64。

| 步骤 | 命令要点 | 实测结果 |
|---|---|---|
| 插桩编译 | `RUSTFLAGS="-Cprofile-generate=<目录>" cargo build --release --target x86_64-pc-windows-msvc` | ✓ 成功，运行后产出 `.profraw` |
| 合并 | `$(rustc --print sysroot)/lib/rustlib/<宿主三元组>/bin/llvm-profdata.exe merge -o default.profdata *.profraw` | ✓ 成功（IR 级插桩，7 个函数） |
| 出正式包 | `RUSTFLAGS="-Cprofile-use=<default.profdata 文件>" cargo build --release --target <三元组>` | ✓ 成功，二进制哈希与不用 PGO 时不同 → profile 确实生效 |

踩过的坑（都实测过）：

1. **`-Cprofile-use` 必须指向 `.profdata` 文件**，给目录会得到 `warning: ... is a directory`，profile 不生效，代码却变了（哈希与两种正确结果都不同）→ 静默的坏结果。
2. **没有 `-Cprofile-correction` 这个选项**：rustc 1.100.1 报 `error: unknown codegen option: profile-correction`。文档里若写了这个，要删掉。
3. **`rustup which llvm-profdata` 不可用**：工具在 `$(rustc --print sysroot)/lib/rustlib/<宿主三元组>/bin/` 下。macOS 上要用**宿主**三元组，不是文档里写的 target 三元组。
4. **训练包与正式包必须来自同一份源码**：训练后改了源码，rustc 报 `function control flow change detected (hash mismatch) ... count discarded`——该函数的计数被丢弃，构建仍然成功，所以失配不会挡住你，只会悄悄损失收益。
5. **必须带 `--target`**：不带时 RUSTFLAGS 也会作用到 build script 与过程宏（宿主产物），profile 会被污染。仓库里有过程宏（gpui-component-macros、gpui-fast-macros）。
6. **训练完要从托盘「退出」**：profile 在进程正常退出时落盘；托盘菜单「退出」走 `cx.quit()`（`src/tray.rs:371`），正常退出即可写盘。强杀进程（任务管理器结束）会丢 profile。
7. **训练包与正式包的编译选项必须一致**：opt-level / lto / codegen-units / panic 策略的任何差异都会让 profile 大面积失配。

### 训练包与正式包的具体分工

- 训练包：`cargo build --release --target <三元组>`，`RUSTFLAGS="-Cprofile-generate=<目录>"`，产物单独取名（如 `ClashHub-pgo-train.exe`），在真机上正常使用一段时间。
- 采集：训练包的 profile 写到指定目录；用完后从托盘退出，把 `.profraw` 收回来。
- 正式包：合并成 `.profdata`，再用 `-Cprofile-use=<文件>` 出包；三个平台各一份 profile（macOS arm64 / Windows x64 / Windows arm64），不可跨平台复用。

### CI 该做什么

- **CI 不做训练**：CI 里没有显示器也没有真人操作，GUI 程序只能采到启动路径；macOS runner 更是没有窗口服务器。
- CI 只做「用已提交/已归档的 `.profdata` 出正式包」，profile 当作发布资产保存，与平台绑定。
- `.profdata` 与源码版本绑定（见第 4 条），所以 profile 要和它对应的提交一起记录。

## 先补 ARM64（当前最大的缺口）

目标平台有三个，仓库只产出一个：

1. **目标与工具链**：`rustup target add aarch64-pc-windows-msvc`（本机未装，`rustup component list --installed` 里只有 `rust-std-x86_64-pc-windows-msvc`）。
2. **原生依赖**：`gpui-fast-d3d11` 的 `build.rs` 会用 `find_msvc_tools::find_windows_sdk(&target_arch)` 找 Windows SDK，并用 SDK 里的 `fxc.exe` 编译着色器 → 需要 Visual Studio 的 **ARM64 生成工具**与 ARM64 SDK 库。在 x64 机器上交叉编译时，SDK 的 arm64 目录里是 ARM64 版的 `fxc.exe`，x64 上跑不了，需要用 `GPUI_FXC_PATH` 指到 x64 的 `fxc.exe`（着色器字节码与架构无关）。此条待实测。
3. **打包**：`scripts/build-windows.ps1` 的 zip 名写死 `$AppName-$Version-windows-x86_64.zip`，要按目标区分。
4. **CI**：`build.yml` 只有一个 Windows job（x86_64），需要补一个 ARM64 job（`windows-11-arm` runner + ARM64 工具链）。
5. **内核**：代码侧已经就绪——`mihomo_arch("aarch64") → "arm64"`（`src/features/core_manager/platform.rs:142`），mihomo 也确实发布 `mihomo-windows-arm64-*.zip`，这一段不用改。

## 只在有实测支撑时才动 release profile

仓库的目标是「按体积编译」，实测 49,856,512 → 32,102,912 字节（−35.6%），构建 8 分 49 秒 → 25 分 53 秒（`docs/plans/release-profile-size.md`）。同一份文档记着「`opt-level = "s"` 偏体积，界面渲染可能略慢（未实测）」。

所以正确顺序是：先用现成的工具量（GPUI Kit 的 hang monitor 与 `src/timed.rs` 的分阶段计时，ADR 0040），把渲染帧时间量出来；确有损失再评估 `opt-level = 2`（体积会涨），并出 ADR、走技术变更清单。不要在没有数字的情况下直接改成 `opt-level = 3`。

## 未验证与风险

- Windows ARM64 上 `gpui-fast` / `gpui-fast-d3d11` 的可用性未验证（离线无法确认上游对 `aarch64-pc-windows-msvc` 的支持），这是三平台目标的**唯一硬阻塞**。
- macOS arm64 无法在本机验证：从 Windows 交叉编译会在 `build.rs`（按宿主判断 Windows 并用 winres）与 mimalloc / SQLite 的 C 编译处失败。
- PGO 对本程序的收益未知：GUI 程序的 CPU 大头在 mihomo 内核进程（独立进程），Rust 侧收益落在渲染、JSON/YAML 解析、SQLite 查询上，需要拿「冷启动时间 / 订阅解析耗时 / 节点表滚动帧时间」做前后对比。
- 本轮在本机给 stable 工具链补装了 `llvm-tools-preview` 组件（`rust-toolchain.toml` 未改，仍是 minimal + rustfmt + clippy）。
