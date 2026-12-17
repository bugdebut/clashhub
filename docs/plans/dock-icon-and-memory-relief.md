# 静默启动不显示 Dock 图标与关窗归还内存：规划

## 目标

用户要求（2026-12-15）：

1. **静默启动时没有显示主窗口就不要显示 Dock 图标**：`silent-launch: true` 启动后应用立即是
   macOS 的 Accessory（`UIElement`）类型——不注册 Dock 图标、不占应用切换器；从菜单栏打开主
   窗口时 Dock 图标回来（`Regular` + 激活），关闭主窗口又消失。非静默启动（主窗口直接打开）不变。
2. **关主窗口后调用 `mi_collect` 与 `malloc_zone_pressure_relief`，实测 footprint 降幅**：
   `src/memory.rs` 的 `give_back()` 已经调用 `mi_collect(true)`，这次补上 macOS 的
   `malloc_zone_pressure_relief(NULL, 0)`（系统 malloc 区，如 CoreText / AppKit 的缓存），
   并在已安装的 release 应用上实测「打开主窗口 → 关闭主窗口」前后的 footprint 与 RSS。

## 验收标准

1. 静默启动后 `lsappinfo` 的 `ApplicationType` 为 `UIElement`（不再像现在这样是 `Foreground`），
   Dock 没有 ClashHub 图标；菜单栏图标与浮窗还在。
2. 从菜单栏菜单点「显示主窗口」→ 类型变回 `Foreground`、主窗口出现；关闭主窗口 → 类型回到
   `UIElement`、程序存活、菜单栏与浮窗不动。
3. 非静默启动仍直接出现主窗口并在 Dock 里。
4. `memory::give_back()` 在 macOS 上同时调用 `mi_collect(true)` 与
   `malloc_zone_pressure_relief(null, 0)`；关窗后两次延后归还（500 ms、3.5 s）保留。
5. 实测数据写进「验证情况」：同一安装上开窗 / 关窗前后 footprint、RSS、`IOAccelerator` 与
   `Malloc Small`，并与旧版（只有 `mi_collect`）的关窗后数字对照。
6. 门禁四道全 0（`scripts/check.sh`，如实报退出码）；release 重建并原子安装到
   `/Applications/ClashHub.app`，内核服务 pid 44193 不动。

## 影响的区域与模块

- 页面 / 区域 ID：无页面改动；Dock 图标与主窗口生命周期属 `shell.root` 的宿主行为，页面内容不变。
- 模块：
  - `src/main.rs`：启动前读一次静默设置，用 `Application::with_windowing(WindowingRequest::Headless)`
    让 macOS 平台在建应用时即选 Accessory；托盘装不上时静默启动也打开主窗口，避免无窗口无托盘。
  - `src/features/application_config/mod.rs`：新增只读文件的 `silent_launch_before_start()`
    （与 `init` 用同一套读取/默认值合并逻辑），加单元测试。
  - `src/memory.rs`：声明并调用 `malloc_zone_pressure_relief`（`cfg(target_os = "macos")`）。
  - 测试与文档：配置测试、CHANGELOG、architecture / stack 相关段落。

## 风险

- **配置读取两次**：启动前读一次文件、`init(cx)` 再读一次；读法完全复用 `from_yaml_and_path`，
  文件损坏时和 `init` 一样退回默认（`silent-launch` 默认 false → 普通启动，不会把程序藏起来）。
- **Accessory 启动与菜单栏面板**：关窗后应用本来就是 Accessory，面板（GPUI 窗口）在该策略下能打开；
  静默启动走同一策略，行为一致。打开主窗口已有 `show_in_dock` 切回 `Regular` 并激活。
- **托盘装不上**：若托盘创建失败且静默启动，Accessory 下既无窗口也无 Dock 图标会无法操作 → 此时
  仍打开主窗口（并因没装上托盘保持「关最后一个窗口即退出」）。
- **两个调用在后台线程**：`malloc_zone_pressure_relief` 是线程安全的系统调用；
  `mi_collect(true)` 已是原实现。它是建议性的，系统可归还的页有限，降幅以实测为准，不夸大。

## 步骤

1. 写规划 / 设计文档。
2. `application_config` 加 `silent_launch_before_start` 与测试；`main.rs` 启动窗口模式与托盘失败兜底。
3. `memory.rs` 补 `malloc_zone_pressure_relief`。
4. `cargo fmt`；`scripts/check.sh` 四道报退出码。
5. release 重建、原子安装、重启；用 `CGEvent` 点状态栏右键菜单「显示主窗口」、用辅助功能按主窗口
   关闭按钮，采 footprint / RSS / vmmap 并核对 `lsappinfo` 类型。
6. 回填文档、`CHANGELOG.md`、提交推送。

## 验证情况

- **门禁**（`scripts/check.sh`）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、
  `cargo test` 退出码 0（**827 passed / 0 failed / 2 ignored**，新增
  `application_config::tests::the_silent_start_is_read_before_the_application_exists`）、
  `cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。
- **重建与安装**：`scripts/build-macos-app.sh` 通过，原子安装并重启；新实例 pid 17795，
  内核服务 pid 44193 未动。
- **静默启动的 Dock 类型**：启动后 `lsappinfo info -only ApplicationType 17795` 为
  `type="UIElement"`（改前是 `Foreground`）；窗口列表只有浮窗 `layer=21 bounds=128x46`；
  启动日志有 `[tray] 菜单栏测速图标已画上（objc 直设 NSImage）`。
- **开 / 关主窗口**（`CGEvent` 右键状态栏图标 → 点「显示主窗口」；辅助功能按关闭按钮）：
  - 打开后：`type="Foreground"`，窗口列表出现 `layer=0 bounds=1536x1049` 的主窗口。
  - 关闭后：`type="UIElement"`，进程仍是 17795、菜单栏图标与浮窗都在，主窗口消失。
  - 第二轮同样 `UIElement → Foreground → UIElement`。
- **内存**（新构建，静默启动全新进程，单次开关）：
  - 静默基线：footprint 21 MB，RSS 82,640 KB（约 81 MB）。
  - 打开主窗口后：footprint 119 MB（`vmmap` 119.0M，峰值 119.2M），RSS 134,768 KB（约 132 MB）；
    `IOAccelerator` 14.0M 常驻（13.0M dirty），`IOAccelerator (graphics)` 10.5M。
  - 关闭主窗口后：footprint t+1 96 MB → t+3 47 MB → t+6 46 MB → t+9 **46 MB**
    （从 119 MB 降 **−73 MB / −61%**）；RSS t+9 126,864 KB（约 124 MB，降 7,904 KB / −6%）。
  - 关窗后分类：`IOAccelerator` 18 MB、`Malloc Small` 13 MB、`IOAccelerator (graphics)` 3.2 MB、
    `__DATA*` 约 5 MB 等。
  - 对照：改前（只有 `mi_collect`）的旧构建在已用过一阵的进程上（基线 31 MB）开窗 122 MB →
    关窗 t+9 53 MB，RSS 几乎不变（144,480 KB），关窗后 `Malloc Small` 19 MB、`IOAccelerator` 21 MB。
    两份进程的开窗史不同（旧进程基线已多 10 MB），所以不能把 53→46 MB 全算在压力释放上；
    但新构建关窗后 `Malloc Small` 13 MB 明显低于旧构建 19 MB。
  - 第二轮开关（新构建）：基线 44 MB → 开窗 119 MB → 关窗 49 MB（t+1/t+3/t+9 均 49 MB），
    RSS 135,776 KB；`Malloc Small` 仍是 13 MB，`IOAccelerator` 21 MB（反复开关每轮增加的已知框架残留）。
- **未实测**：Dock 图标没有目视（本机没有截屏权限），以 `lsappinfo` 的 `UIElement` 为准；
  非静默启动没有在现场重新开关（该分支不调用 `with_windowing`，与改前相同）。
