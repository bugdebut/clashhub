# 面板跟随触发位置、核心控制区、策略组分隔线与浅色浮窗配色

## 目标

面板（`shell.panel`）与状态浮窗需要一组体验优化：

1. 面板显示位置跟随触发位置：从系统托盘/菜单栏图标触发时贴着图标，从状态浮窗右键触发时贴着浮窗；在任何显示器边界内都不出屏，定位约束与现有状态浮窗一致。
2. 面板增加核心控制区：TUN 开关、系统代理开关、模式选择（规则/全局/直连）、重载配置、重启核心。每个动作都必须调用真实接口/流程并反馈结果，而不只是改变界面。
3. 面板策略组列表中，策略组之间显示分隔线。
4. 浅色模式下为状态浮窗重新配色，保证文字可读；深色模式外观保持不变。

## 验收标准

- 托盘触发：面板水平居中对齐图标并夹取在显示器内；下方空间不足时显示在图标上方，不再掉出屏幕。
- 浮窗右键触发：面板使用浮窗窗口 bounds 作为锚点，同样居中夹取、下方不足时放上方；浮窗关闭或取不到 bounds 时回退到托盘/右上角逻辑。
- 面板高度把控制区算进去；位置与内容不重叠、不裁切。
- 控制区渲染在数据项与策略组之间：
  - TUN 开关调用 `PATCH /configs {"tun":{"enable":...}}`，成功后持久化 `tun.enable`（同时更新 `settings.yaml` 与 `runtime.yaml`，不重生成整份运行时配置）。
  - 模式选择调用 `PATCH /configs {"mode":"rule|global|direct"}`，成功后持久化 `mode`。
  - 系统代理开关调用 `ApplicationSettings::set_system_proxy`，并由宿主执行 `system_proxy::refresh` 真正写入系统代理；主窗口子进程运行时由 IPC 交给子进程写配置，宿主重读后刷新系统代理。
  - 重载配置调用 `PUT /configs?force=true`（`mihomo_controller::reload_config`），修复 HTTP 回退发送 JSON 字符串的问题。
  - 重启核心：主窗口子进程运行时交给其现有 `App::restart_core`；否则宿主在后台停止并重新启动托管核心（服务运行时发送 `restart`）。操作期间按钮进入加载状态，成功/失败在控制区显示。
  - 打开面板时通过 `GET /configs` 读取核心实际 `mode` 与 `tun.enable`；读取失败回退已保存设置并给出提示。
- 策略组列表除第一组外每组前有一条 1px 主题边框色分隔线；滚动和固定高度不变。
- 浅色浮窗：背景为高不透明度浅色卡片（最低 88% 不透明度），文字与图标全部不随浮窗透明度淡出；风险分数与上下行速率使用满足对比度 ≥ 4.5:1 的深色；无分数窗口同样可读。深色浮窗继续使用原背景/文字/方块透明度公式和原风险色、速率色。
- 平台代码一致应用浅色配色：Windows 的 GPUI 浮窗与 macOS 的 `labels` / `Look` 都从同一配色函数取色。
- 单测覆盖：面板定位（托盘菜单栏、托盘底部、浮窗近底部、左右夹取）、配置解析与请求体、模式解析、浅色对比度、深色值保持。运行 `scripts/check.ps1` 并如实记录四项退出码。
- 真实隔离环境运行验证并截图（浅色、深色各一组），确认控制项调用核心接口并生效（检查核心状态/进程/注册表/日志），不触碰用户真实数据目录、核心服务、系统代理与 TUN。
- 文档：`docs/plans/`、`docs/designs/`、`docs/ui-map.md`（`shell.panel` 文案）、必要时 `docs/architecture.md` / `README.md`、`CHANGELOG.md` Unreleased。

## 影响范围

- 区域 ID：`shell.panel`（面板位置、控制区、策略组列表）；浮窗属于同一宿主界面体验，无独立区域 ID。
- 代码：
  - `src/panel.rs`（锚点定位、控制区布局、策略组分隔线、高度与单测）
  - `src/features/panel/controls.rs`（新增：控制区状态与动作）
  - `src/features/panel/mod.rs`（注册模块）
  - `src/floating_window/mod.rs`、`src/floating_window/gpui_window.rs`（右键锚点、浅色/深色配色与对比度单测）
  - `src/features/mihomo_controller/mod.rs`（`GET /configs`、`PATCH /configs`、请求辅助与单测，修复重载 HTTP JSON body）
  - `src/features/mihomo_config/mod.rs`（实时保存 mode/tun 并同步 runtime.yaml，不重生成）
  - `src/window_ipc.rs`、`src/window_process.rs`（面板设置/重启命令与宿主重载阶段同步控制区）
  - `src/features/core_service/mod.rs`（Windows 服务归属校验，避免隔离实例或另一份安装误操作全局内核服务）
  - `src/tray.rs`（Windows 托盘图标物理像素到逻辑点的 DPI 换算）
  - `scripts/verify/fake-core.ps1`（支持 `GET/PATCH /configs`、`PUT /configs?force=true` 与请求日志，辅助协议级验证）
- 文档：本计划、设计文档、`docs/ui-map.md`、`docs/architecture.md`（如涉及跨进程设置写者说明）、`CHANGELOG.md`。

## 风险

- 宿主与主窗口子进程的配置写者约定：面板动作优先通过 IPC 让子进程写入配置；子进程不在时宿主才直接写，避免两进程同时写文件。
- `MihomoSettings::set_bool` 会重生成 runtime.yaml 并重载核心，可能覆盖运行中的实时设置并影响隔离验证；面板控制使用新增的“实时保存”路径，只更新该字段并原子写回 settings.yaml 与已有 runtime.yaml。
- 重启核心在 TUN（需服务）与普通模式路径不同；Windows 全局服务管道可能被另一份安装的实例误用，需要服务归属检查。
- 隔离验证时用户真实实例与服务仍在运行：必须清理隔离副本的 PID/服务标记，禁止服务重启/停止误伤；系统代理测试需记录并恢复注册表。
- 浅色背景透明度提高会削弱用户透明度设置在极端低值上的透明效果，但为可读性至少保证 88%，作为取舍记录。
- 重启/重载/切换模式需要核心可访问；核心未运行或权限不足（如非管理员开 TUN）会失败并在控制区显示核心返回的错误，不静默假装成功。
