# ADR 0049：主窗口使用独立子进程

- 状态：已采纳
- 日期：2026-12-15

## 背景

关闭主窗口后 GPUI 的 Metal 渲染器与 GPU 堆（IOAccelerator/IOSurface）仍留在进程内，单靠 `mi_collect` 与 `malloc_zone_pressure_relief` 只能回收一部分，主窗口反复开关仍累积 GPU 堆。把主窗口拆到按需启动的子进程、关窗即退出，可以彻底归还主窗口占用的内存与 GPU 资源，同时让宿主进程保持只负责托盘、浮窗、面板与后台守护的低常驻形态。

## 决定

- 同一可执行文件分角色：默认宿主进程；`--main-window` 主窗口子进程；`--core-service <data_dir>` 保持原提权服务。
- 宿主与子进程通过 stdin/stdout 的换行 JSON 管道通信（宿主→子进程：Focus、ShowReport、IpReportChanged、IpReportFailed、FloatingMoved、CoreStarted、Quit；子进程→宿主：Log、SettingsChanged、RefreshIpReport、QuitApp、StartCore、CoreRunning、QuitForUpdate）。
- 主窗口的 `App`、页面与窗口期任务整体留在子进程，尽量不改页面；宿主继续运行托盘/浮窗/面板和常驻后台任务。
- 配置、日志、IP 报告、内核输出采用单一写入/请求方：子进程保存配置后通知宿主重读（150ms 防抖）；宿主是唯一日志写者、IPOK 外部请求方、系统代理应用方和托管内核启动方（持有内核输出管道写日志）；浮窗位置由宿主经 IPC 交给子进程代写，避免配置覆盖。
- 平台差异：macOS 宿主始终 Accessory，子进程默认 Regular 拥有 Dock 图标；Windows/Linux 子进程拥有任务栏窗口；关闭主窗口时子进程退出，macOS 平台级退出（Cmd+Q/Dock 退出）通过 QuitApp 通知宿主一并退出；宿主与子进程通过管道 EOF 互相清理；Windows 自更新时窗口进程通知宿主退出（不停内核），宿主消失后由窗口进程启动新版本。

## 影响

- `docs/plans/main-window-child-process.md`、`docs/designs/main-window-child-process.md`。
- 新增 `role.rs`、`window_process.rs`、`main_window.rs`、`features/config_change.rs`；调整 tray、floating_window、app、main、application_config、mihomo_config、logging、ipok 与设置页面。
- 不新增依赖；不改页面 ID 与 `ui-regions.json`；不改 `--core-service` 协议。

## 被否决的替代方案

- 在宿主保留 `App`、子进程只做“薄画布”并全量 RPC 同步页面状态：需要重写所有页面与 `App` 的读写路径，改动面过大且风险高。
- 使用 Unix socket / Windows 命名管道：引入路径、权限、残留 socket 与平台条件编译差异，父子匿名管道已足够满足生命周期绑定的通信。
