# 主窗口拆进独立子进程

日期：2026-12-15

## 目标

1. 把主窗口（包括 GPUI 主窗口画布、页面与 `App` 状态）拆到一个按需启动的独立子进程；关闭主窗口即退出子进程，主窗口占用的 GPU 堆与内存随进程退出全部归还系统。
2. 宿主进程只保留常驻部分：菜单栏/托盘图标、状态浮窗、面板、内核流量/内存统计、系统代理守护、IP 出口报告、日志与程序配置。
3. 平台差异明确处理：macOS 宿主始终是 Accessory（不显示 Dock 图标），子进程是独立的 Regular 前台应用，Dock 图标、菜单栏和窗口关闭语义由子进程承担；Windows/Linux 宿主留在托盘，子进程承担主窗口与任务栏项。
4. 跨进程的一致性：配置、日志、IP 报告保持单一写入方或同步机制；避免重复启动内核、重复订阅更新、重复消耗 IP 报告配额及配置互相覆盖。

## 验收标准

- 启动宿主后（静默启动）只有宿主进程，macOS 类型为 UIElement，无主窗口、无 Dock 图标。
- 从菜单栏/托盘“显示主窗口”、面板报告链接或浮窗双击打开主窗口时，启动子进程；主窗口属于子进程，宿主保持常驻且 macOS 仍为 UIElement，子进程为 Foreground。
- 关闭主窗口后子进程退出，宿主继续运行、托盘和浮窗仍在；再次打开会启动新的子进程（新 pid）。
- macOS 子进程的 Cmd+Q / Dock 退出会通知宿主清理并退出整个程序；关窗口（红叉）只退出子进程。
- 宿主在子进程运行时仍能保持托盘测速、浮窗、面板、系统代理守护和 IP 报告；配置修改从子进程同步到宿主，宿主在子进程运行时修改浮窗位置通过子进程落盘，不覆盖子进程的配置。
- 日志仍只由宿主写入文件（子进程日志经管道转发），轮转规则由宿主统一执行。
- IP 报告只由宿主请求外部站点；子进程手动刷新请求转交宿主，并接收宿主广播的更新（成功与失败都会回传）。
- 托管内核仍由宿主启动并持有其输出管道：子进程要求启动内核时发送 IPC 请求，宿主启动并把内核输出写进宿主日志；关闭主窗口退出子进程后内核继续运行。窗口进程不直接设置系统代理，由宿主在读取配置后应用。
- Windows 自更新：窗口进程完成替换后通知宿主退出（不停内核），等宿主进程消失后由窗口进程启动新版本，避免两个带托盘的实例同时运行。
- `scripts/check.sh` 四道检查全部退出码 0；Windows/Linux 未实机验证时如实标为未运行。

## 影响范围

- 入口与角色：`src/main.rs`（`--core-service`、`--main-window`、宿主默认角色），新增 `src/role.rs`、`src/window_process.rs`（宿主侧监督与 IPC）、`src/main_window.rs`（子进程侧主窗口）。
- 功能模块：`src/features/application_config`（reload 与配置变更通知）、`src/features/mihomo_config`（reload 与通知）、`src/features/logging`（子进程日志桥接、宿主单写入）、`src/features/ipok`（宿主独占刷新、缓存广播）、新增 `src/features/config_change.rs`。
- 窗口与托盘：`src/tray.rs`（移除进程内主窗口打开/关闭，改为子进程控制；保留托盘、测速、浮窗/面板入口、退出流程）、`src/floating_window`（设置同步、位置修改转发）、`src/panel.rs`（无需改内部，`show_report` 走 IPC）、`src/pages/settings/application_settings.rs`（浮窗开关与菜单栏测速副作用改为可跨进程）。
- 界面区域：`shell.root`、`shell.main_menu`、`shell.sidebar`、`shell.workspace`、`shell.status_bar`（页面实现不变，仅运行进程改变）；页面 ID 与 `ui-regions.json` 不变。

## 不新增依赖

只用标准库 `std::process`、标准输入输出管道、`serde_json` 与已有的 `futures` 通道，不引入新 crate；不改变技术栈。

## 平台差异矩阵

| 关注点 | macOS | Windows | Linux / 其他 |
| --- | --- | --- | --- |
| 宿主激活策略 | 始终 `WindowingRequest::Headless`（Accessory），永不显示 Dock 图标 | 无 Dock；托盘图标常驻 | 无 Dock；托盘（若可用）常驻 |
| 子进程窗口 | 默认 Regular 前台应用，拥有独立 Dock 图标与菜单栏 | 独立 GUI 进程，拥有任务栏按钮 | 独立 GUI 进程，窗口/任务栏由窗口管理器处理 |
| 打开主窗口 | 宿主 `Command::new(current_exe)` 带 `--main-window`；已存在则管道发送 Focus / ShowReport | 相同；GUI 子系统无控制台窗口 | 相同；继承 DISPLAY/WAYLAND_DISPLAY |
| 关闭主窗口 | 窗口关闭回调保存尺寸 → 子进程退出 → Dock 图标消失；宿主保持 UIElement | 窗口关闭 → 子进程退出 → 任务栏按钮消失；宿主留在托盘 | 相同 |
| 应用级退出 | 子进程 Cmd+Q / Dock 退出 → IPC QuitApp → 宿主停内核（按设置）并退出 | 托盘“退出”或任务栏关闭窗口（仅关窗口）；宿主退出时通知子进程 | 同 Windows；无托盘时子进程关闭后宿主也退出 |
| 宿主退出清理 | 写 Quit 命令并关闭 stdin；宿主崩溃时管道 EOF 使子进程自退 | 同左 | 同左 |
| 托盘不可用回退 | 仍启动子进程；子进程关闭后宿主退出 | 同左 | 同左 |

## 测试策略

- 单元测试：角色参数解析（`--core-service` 优先、`--main-window`、默认宿主）、IPC 协议 JSON 往返与非法行忽略、窗口尺寸计算/主窗口识别（从托盘测试迁移）、配置重载/通知辅助逻辑、IP 报告 follower 行为（只读缓存不发请求）、日志桥接格式化。
- 现有测试：页面渲染测试、`app.rs` 关窗缓存/读线程测试、托盘测试继续通过；不再需要的旧进程内窗口关闭测试替换为子进程协议/角色测试。
- 实机（macOS）：release 构建并安装，验证宿主/子进程 pid、`lsappinfo` 类型、主窗口 owner、关闭后子进程退出与宿主内存、托盘打开/关闭两轮、托盘/浮窗/面板与日志。
- 门禁：`scripts/check.sh` 四道检查；Windows/Linux 无环境则标为未运行。

## 风险与后续

- Windows/Linux 的真实进程、任务栏、托盘行为本机无法实测，只能保证使用标准库跨平台 API 与条件编译正确。
- 宿主面板（macOS 之外的浮窗也是 GPUI 窗口）仍可能在宿主内留下少量 GPU 内存；本次只拆主窗口，不拆面板/浮窗。
- 配置写入以“子进程运行时由子进程为唯一写者，宿主浮窗位置改动经 IPC 交给子进程”为约束；若子进程异常退出，宿主在下一次配置事件或退出重启时读取文件。
- 子进程启动/退出有短暂延迟，托盘点击到窗口出现比进程内略慢；失败会写日志并可在托盘重试。

## 实施与验证结果

- 门禁（macOS，`bash scripts/check.sh`）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（**835 passed / 0 failed / 2 ignored**）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。
- release 构建：`bash scripts/build-macos-app.sh` 退出码 0（编译 2m 33s），原子安装到 `/Applications/ClashHub.app` 并 `codesign --force --sign - --timestamp=none`。
- 静默启动（`silent-launch: true`）：仅宿主 `ClashHub`（pid 29839）启动，无 `--main-window` 子进程；`lsappinfo` 为 `type="UIElement"`（不显示 Dock 图标）；浮窗 `layer=21 128x46` owner=29839；日志 `程序启动（版本 0.4.0）`；宿主 footprint 24 MB / RSS 108,640 KB。
- 从托盘打开主窗口：出现 `--main-window` 子进程（第一次 pid 29887）；宿主仍为 `UIElement`，子进程为 `Foreground`（Dock 图标归子进程）；主窗口 `layer=0 1536x1049` owner=29887；日志桥接两行 `[window] 主窗口进程已启动（pid 29887）` 与 `[window] 主窗口进程启动（版本 0.4.0）`。宿主 footprint 24 MB，子进程 footprint 108 MB（其中 `IOAccelerator` 17 MB、`IOAccelerator (graphics)` 10 MB、`IOSurface` 12 MB）。
- 关闭主窗口（辅助功能按 `AXCloseButton`，需对子进程 pid 操作）：子进程退出，`pgrep` 只剩宿主与内核服务；浮窗仍在；宿主仍为 `UIElement`；日志 `[window] 主窗口进程已退出`；宿主 footprint 仍 24 MB。旧版同场景基线为开窗 119 MB → 关窗 46 MB；现在主窗口的 ~108 MB 内存与 GPU 资源随子进程整体归还。
- 第二轮打开/关闭：新子进程 pid 30011（与上一轮不同），footprint 108 MB → 关窗后退出，宿主保持 24 MB；日志无异常。
- 内核服务（pid 44193）与 mihomo（pid 89066）全程未动；托盘菜单、浮窗保持由宿主提供。
- Windows / Linux：本机无环境，**未运行**；仅静态检查通过（标准库跨平台 API 与条件编译）。
