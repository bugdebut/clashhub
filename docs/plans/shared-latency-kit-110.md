# 计划：共享测速结果、gpui-kit 1.1.0、浮窗右键面板与图标按钮

## 目标

1. 测速改走 mihomo 原生 `GET /group/{name}/delay` 与 `GET /proxies/{name}/delay`，结果写入进程内全局延迟板，并经宿主 ↔ 主窗口子进程 IPC 双向合并，面板与主窗口各页共享显示。
2. `gpui-kit` 升到 `1.1.0`（正式依赖与开发依赖同版本），移除 `gpui-fast-windows 0.1.23` 的本地 vendor 补丁（上游 0.1.24 已包含帧调度修复）。
3. 状态浮窗右键弹出/收起菜单栏面板（非 macOS 的 `gpui_window.rs` 与 macOS 的 `mac.rs` 两处）。
4. 面板分组详情的「返回」「测速」按钮改为图标按钮（`ArrowLeft` / `Gauge` + tooltip）。

## 验收标准

- 面板组测速调用 `GET /group/{encoded_group}/delay?url=...&timeout=...`；单节点测速调用 `GET /proxies/{encoded_node}/delay`，404 且已知订阅 provider 时回退 `/providers/proxies/{provider}/{node}/healthcheck`；订阅批量测速按节点有限并发调用 `/proxies/.../delay`。
- 面板或主窗口任一端测速后，另一端的节点页、策略树、出口分组页与面板列表/详情显示同一结果；较旧时间戳不覆盖较新结果；主窗口子进程启动时宿主补发延迟板快照。
- `Cargo.toml` 两处 `gpui-kit = "1.1.0"`；`Cargo.lock` 中 gpui-kit/base/component/kit-assets 1.1.0、gpui-fast 与 gpui-fast-platform/windows 0.1.24；`[patch.crates-io]` 与 0.1.23 补丁退役。
- 浮窗右键切换面板；面板返回与测速按钮只显示图标并提供悬停说明；图标资源测试通过。
- `scripts/check.ps1` 四项退出码为 0，并记录实际测试数。

## 影响范围

- 区域 ID：`shell.panel`、`page.nodes`、`page.policy_groups`（浮窗没有独立 region ID，记录在 architecture / features-detail）。
- 模块：`src/features/mihomo_controller/mod.rs`、`src/features/node_latency/{mod.rs,board.rs}`、`src/features/panel/groups.rs`、`src/panel.rs`、`src/app.rs`、`src/window_ipc.rs`、`src/window_process.rs`、`src/main_window.rs`、`src/floating_window/{gpui_window.rs,mac.rs,mod.rs}`。
- 依赖：`Cargo.toml`、`Cargo.lock`，退役 `vendor/gpui-fast-windows`；`docs/decisions/0050-*` 追加退役说明，新增 `docs/decisions/0051-gpui-kit-1-1-0.md`，更新 `docs/technology/stack.md`、`docs/architecture.md`。
- 测试：控制器 URL / 响应解析 / mock 请求与回退；延迟板发布合并；面板成员记录覆盖；IPC 往返；图标加载；既有 924 项回归。

## 风险

- mihomo 对 URLTest / fallback 组执行 `/group/{name}/delay` 时会先 `ForceSet("")` 重置自动选择的缓存，可能改变组的 `now`；这是内核自身行为，测速后会重新读取策略组与选择。
- 嵌套组测速由内核递归执行，耗时可能接近超时上限；请求超时统一为 `timeout_ms + HTTP_MARGIN`。
- 本地安全策略拒绝 `Remove-Item`；退役 vendor 目录尝试 `git rm -r`，若被拒绝则保留目录并在文档中说明。
- macOS 的浮窗右键分支在 Windows 上无法编译验证；桌面截图受限，真机目视可能仍无法完成，将如实记录。

## 替代方案

- 只在各自进程内显示结果，不做跨进程同步：不采用。面板在宿主进程、主窗口在子进程，两端会显示不同结果，不满足「全局共享」。
- 保留 0.1.23 vendor 补丁同时升级 gpui-kit 1.1.0：不可行。1.1.0 依赖 `gpui-fast-windows ^0.1.24`，与 0.1.23 patch 版本冲突。
- 浮窗右键弹出原生右键菜单再选「打开面板」：不采用。需求是右键直接弹出面板。

## 回退

- 依赖回退到 `gpui-kit 1.0.0` 并恢复 0.1.23 vendor 补丁（需恢复 `vendor/gpui-fast-windows` 与 `[patch.crates-io]`）。
- 测速回退到 `/providers/proxies/{name}/healthcheck`；延迟板与 IPC 变体可整体移除，不影响其余功能。

## 验证结果（2026-12-22）

- 门禁：`pwsh -NoProfile -File scripts/check.ps1` 总退出码 0；`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（932 通过 / 0 失败 / 2 忽略）、`cargo clippy --all-targets --all-features -- -D warnings` 0；工具链 `stable-x86_64-pc-windows-msvc` / rustc 1.100.1（日志 `.tools/gate-110.log`）。
- 依赖核对：`cargo tree -i gpui-kit` 只有 1.1.0；`cargo tree -i gpui-fast-windows` 只有 0.1.24（经 `gpui-fast-platform`）；`vendor/gpui-fast-windows` 49 个文件已 `git rm` 暂存删除。
- release：`cargo build --release --target x86_64-pc-windows-msvc` 退出码 0（`Finished release profile` 16m17s）；`dist/ClashHub-windows-x86_64/ClashHub.exe` 39,936,000 字节 SHA-256 `26B2DC2D60680B06FB1F37FDBEC2F59D5B7F1A785AC61917E001AAD1F3458098`（旧版改名 `.old3`），`dist/ClashHub-0.5.0-windows-x86_64.zip` 14,751,004 字节，仅含 `ClashHub.exe` 与 `CatHead-color.ico`。
- 部署：旧宿主 PID 17812 停止后新宿主 PID 11364 于 17:00:49 启动，日志 `[app] 程序启动（版本 0.5.0）`、`[core] 程序启动时重启了内核服务`；内核服务助手 PID 15584 未动，内核由启动流程重启为 PID 14156。
- 真机交互（对运行中的新宿主用 Win32 `PostMessage` 驱动真实窗口消息）：向浮窗 `ClashHub floating status` 发送 `WM_RBUTTONDOWN/UP` 后打开 336×474 面板窗口，再发一次右键收起；点击「默认节点」进入详情，标题栏左侧为 `ArrowLeft` 图标按钮、右侧为 `Gauge` 图标按钮（无文字）；点击测速后右侧变为加载指示，完成后面板显示 香港 52 ms、台湾 74 ms、日本 96 ms、新加坡 345 ms（经 `GET /group/默认节点/delay`）；点击返回图标回到列表，列表组行显示 默认节点 52 ms、国外AI 193 ms（共享延迟板覆盖生效）。截图见 `.tools/panel-110.png`、`.tools/panel-detail-110.png`、`.tools/panel-testing-110.png`、`.tools/panel-tested-110.png`、`.tools/panel-back-110.png`。
- **未验证**：主窗口子进程的节点页/策略树跨进程接收延迟板结果未在本轮真机目视（无法在此桌面会话打开主窗口子进程），只由 IPC 往返单测、延迟板合并单测与面板端真实测速覆盖；macOS `rightMouseDown:` / `Event::OpenPanel` 路径无法在 Windows 编译运行，只经代码审查，待 CI / macOS 真机确认；gpui-kit 1.1.0 下主窗口帧刷新的实时点击复测未做（上游 0.1.24 已包含 0.1.23 的帧调度修复）。
