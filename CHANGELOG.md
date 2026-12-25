# Changelog

All notable project changes are documented here. Commits made by an agent add
an entry under `Unreleased` and carry the `Co-Authored-By: Claude Code` commit
trailer.

## Unreleased

- **默认策略的国内规则由 `GEOSITE,cn` 改为 `GEOIP,cn`** ✓：`src/config/default_policy.yaml` 的 `- GEOSITE,cn,国内网站` 改为 `- GEOIP,cn,国内网站`（其余规则与目标不变，规则数仍为 39）；新增单测 `the_domestic_rule_matches_cn_addresses_by_geoip` 钉住 `GEOIP,cn → 国内网站` 且旧 `GEOSITE,cn` 已移除。规划见 `docs/plans/default-rule-geoip-cn.md`。**门禁**（`bash scripts/check.sh`，stable-aarch64-apple-darwin / rustc 1.100.1）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（**962 通过 / 0 失败 / 2 忽略**）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0；Windows 门禁由推送后的 GitHub Actions CI 完成（run 51729641356：`windows-latest`、`windows-11-arm` 均为 success；三个 macOS 作业在云端排队后被 cancelled，整体 run 因此标记 failure，macOS 以本地门禁为准）。**本机发布**：`scripts/build-macos-app.sh` 产出 0.5.0 的 `dist/ClashHub.app`（ad-hoc 签名校验通过）与 `dist/ClashHub-0.5.0-macos-arm64.dmg`（13 MB），原子替换 `/Applications/ClashHub.app`（旧 0.4.0 备份 `dist/ClashHub.app.backup-0.4.0-20261225-132202`），新宿主 pid 94261 启动日志「程序启动（版本 0.5.0）」，内核服务 pid 586 未变、mihomo 重启为新 pid 94297。默认规则改动只影响新安装与内置默认策略，本机已有数据库未改写。
- **macOS 与 Windows 对齐 0.5.0 面板与浮窗改动、修复 macOS 门禁** ✓：`dev` 快进到 `96d350e`（Windows 侧 0.5.0 提交）。macOS 原生浮窗套用与 Windows 相同的浅色卡片 1px 边框（`Look` 新增 `border`，`floating_look` 的 `#D2D2D2` / 0.9 透明度边框经 `look_of` 写入 `CALayer` 的 `borderWidth` / `borderColor`；深色不带边框），并删除随共享配色退役的 macOS 死代码 `Colour::with_alpha`（修复 macOS `clippy -D warnings` 退出码 101）；macOS 右键浮窗打开面板的锚点改为 `NSPanel` 当前真实 frame（`top_left_frame` 从屏幕左下坐标换到程序左上坐标，与 `mouseUp` 的位置上报复用），与 Windows 的 `window.bounds()` 一致，不再使用会被夹回主显示器的配置位置 `place(cx)`。`Cargo.toml` 为 `objc2-quartz-core` 显式声明 `objc2-core-foundation` / `objc2-core-graphics` 特性；新增 `top_left_frame` 与 `Look` 边框映射单测。规划、设计见 `docs/plans/mac-windows-parity.md`、`docs/designs/mac-windows-parity.md`，同步更新 `docs/ui-map.md`、`docs/architecture.md`。**门禁**（`bash scripts/check.sh`，stable-aarch64-apple-darwin / rustc 1.100.1）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（**961 通过 / 0 失败 / 2 忽略**）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。**说明/尚未验证**：macOS 桌面真机未目视复验浅色边框与多显示器右键定位（只由编译与单测覆盖）；Windows 门禁未重跑；未推送、未合并。
- **面板顶部改为“简报 / 内核设置”双 tab 并移除菜单栏面板开关** ✓：宿主菜单栏面板（`src/panel.rs`，区域 `shell.panel`）顶部原红框内的两块内容改为 `TabBar::underline().small()` 两个 tab——**简报**（固定展示 IP 综合报告、流量、内存三项，块间保留 1px 分隔线，不再读取 `panel-items`）与**内核设置**（TUN / 系统代理开关、规则 / 全局 / 直连模式、重载配置 / 重启核心按钮与固定高度状态行，行为不变）；每次打开默认选中“简报”，`PanelView` 新增 `tab: PanelTab` 随点击切换。面板窗口高度保持 618，根布局改为 `flex_col + size_full`，策略组区域去掉固定 `GROUPS_HEIGHT = 244`，改为 `flex_1().min_h_0()` 并沿列表链保持 `min_h_0`，策略组可用高度在简报 tab 为 341、内核设置 tab 为 409（均大于旧 244，可见分组行更多），虚拟滚动、滚动条 16px 留白、组详情成员列表均保持正常。程序设置（`src/pages/settings/application_settings.rs`，区域 `page.settings`）删除“菜单栏面板”字段与三个开关及 `panel_items_field`；清理 `src/features/panel/mod.rs` 的 `PanelItem` / `ALL` / `enabled_items` / `set_item_enabled` 与相关单测（保留 `set_visible` / `notify`）、`src/features/panel/groups.rs` 的 `GROUPS_HEIGHT`、`src/features/application_config/mod.rs` 的 `panel_items` / `set_panel_items` 及 `src/config/default.yaml` 的 `panel-items`（旧配置残留该键按未知键忽略）。`panel.rs` 单测更新为覆盖 tab 顺序与标签、默认 tab、简报三项固定高度与两个 tab 下策略组高度；规划、设计见 `docs/plans/panel-tabs.md`、`docs/designs/panel-tabs.md`，同步更新 `docs/ui-map.md`、`docs/features-detail.md`、`docs/architecture.md`。**门禁**（`scripts/check.ps1`，stable-x86_64-pc-windows-msvc / rustc 1.100.1）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（957 通过 / 0 失败 / 2 忽略）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。**隔离运行验证**（工作树 `.tools\verify\appdata` + 隔离 mihomo 管道与 17890 端口，调试构建 `target\debug\ClashHub.exe`，未触碰真实宿主 PID 16420 / 服务 15584 / 真实 mihomo 27628 及系统代理）：浅色主题浮窗右键打开面板，默认“简报”tab 显示 IP 报告 / 流量 / 内存与 6 行以上策略组（`.tools\panel-tabs-light-brief.png`），窗口消息点击“内核设置”后显示控制区且策略组更高（`.tools\panel-tabs-light-core.png`）；切深色主题重启宿主后同样截取两 tab（`.tools\panel-tabs-dark-brief.png`、`.tools\panel-tabs-dark-core.png`）；面板内点击“国外AI”展开详情（`.tools\panel-tabs-dark-detail.png`），`WM_MOUSEWHEEL` 滚动成员列表到 菲律宾 / 巴西 / 普通BGP / AI专用等行（`.tools\panel-tabs-dark-detail-scrolled.png`），确认弹性高度下虚拟滚动正常；从面板报告点开主窗口进入“程序配置”，应用分组只剩配色主题 / 明暗模式 / 开机自启动 / 静默启动 / 策略切换时断开全部连接，“菜单栏面板”与三个开关已消失（`.tools\panel-tabs-settings.png`）。**取舍/未验证**：macOS/Linux 失焦与面板布局路径只通过编译与单测、未在对应系统运行；面板 tab 切换以窗口消息（`PostMessage`）验证，未完成真实鼠标驱动点击的自动切换复测（真实鼠标点击外部收起沿用上一轮验证）；本轮未重新安装 release、未推送、未合并。
- **托盘触发的面板点击外部自动隐藏** ✓：托盘左键触发的面板在 Windows 上拿不到系统前台激活（前台锁），原有 `observe_window_activation` 失焦关闭不会触发；而点击面板内部后面板会被激活，再点托盘会“先失焦收起、又被托盘事件重开”。现在新增 `src/panel/outside_click.rs`：面板打开期间在独立线程装 `WH_MOUSE_LL` 低级鼠标钩子（先建消息队列，`Watcher` 丢弃时 `PostThreadMessageW(WM_QUIT)` 让线程退出并 `UnhookWindowsHookEx`），只处理按下/双击按下消息；面板窗口矩形内、`WindowFromPoint` 命中窗口沿 `GetParent` 父/所有者链回到面板（`GpuiFast::PopupInput → GpuiFast::Popup → 面板 GpuiFast::Window`，含子菜单）以及 `tray::icon_rect` 的托盘图标矩形（物理像素）都不算外部点击，其余按下经 `futures` 无界通道通知主循环调用 `close_from_outside_click`（清 `PanelTarget.window/outside`、`remove_window`、`set_visible(false)`、`sync_core_stats`，并校验打开时的窗口句柄，避免极短时间内关闭又重开时旧监听的残留信号误关新面板）。`src/panel.rs` 的 `PanelTarget` 增加 Windows 专用 `outside` 监听句柄，`toggle_at` 与外部点击关闭都会释放监听；Windows 编译去掉 `PanelView` 的失焦订阅（避免托盘点击的失焦/重开竞态），macOS/Linux 保留原失焦关闭。新增 2 条单测（矩形边界、按下/双击消息分类）。**门禁**（`scripts/check.ps1`，stable-x86_64-pc-windows-msvc / rustc 1.100.1）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（958 通过 / 0 失败 / 2 忽略）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。**隔离运行验证**（工作树 `.tools\verify\appdata` + 独立 mihomo 管道，未触碰真实宿主 PID 16420 / 服务助手 / 真实 mihomo）：托盘消息打开面板时面板非前台（`.tools/outside-panel-open.png`）→ 真实鼠标点击面板内部空白，面板保持打开并成为前台（`.tools/outside-inside-click.png`）→ 展开默认节点、打开香港节点菜单，探测父链为 `GpuiFast::PopupInput → GpuiFast::Popup → GpuiFast::Window`（`.tools/outside-panel-menu.png`），真实点击菜单项选中 HK 02 后面板仍打开 → 真实点击 Chrome 区域面板收起，日志记录 `点击面板外，面板收起`（`.tools/outside-after-click.png`）→ 真实点击托盘图标矩形外部关闭日志不增加、面板不被当作外部点击收起 → 托盘切换关闭不记外部关闭 → 浮窗右键触发的面板外部点击同样收起；最终版再次冒烟复测内部点击保留、外部点击隐藏通过。**取舍/未验证**：Windows 下 Alt+Tab 等非鼠标切换窗口不再自动收起面板（换取托盘图标点击不产生失焦-重开竞态）；当前面板只有一级节点菜单，无实际子菜单可点，子菜单由同一父链递归判定覆盖；macOS/Linux 沿用原失焦路径，本轮未在实机重测；未推送、未合并、未重装 release。规划、设计见 `docs/plans/panel-outside-click.md`、`docs/designs/panel-outside-click.md`，同步更新 `docs/ui-map.md`、`docs/features-detail.md`、`docs/architecture.md`。
- **面板列表虚拟滚动与滚动条留白、出口组当前节点与单独测速** ✓：策略组列表与成员列表改用 gpui-fast `uniform_list` 虚拟滚动（组项 59px、成员项 48px），滚动条放在右侧 16px 独立留白列的 `Scrollbar::vertical(...).viewport_from_layout()` 中，不再覆盖名称/延迟/箭头，展开组时成员列表回到顶部。出口组（策略组里的核心分组，如 香港/台湾）作为成员时显示第二行 `当前：<当前节点>`（按核心 `/proxies` 的 `fixed` 优先、否则 `now`；`mihomo_controller` 解析时把空字符串的 `now`/`fixed`/`emptyFallback` 归一为 `None`，修复 `"fixed": ""` 导致当前节点显示为空的问题），行内新增 secondary `Gauge` 单独测速按钮与 `ChevronDown` 节点菜单按钮：菜单直接列出该出口组的全部节点（当前节点打 ✓，不含“单独测速”项），点击节点调用 `PUT /proxies/{出口组}`（`mihomo_controller::select_member`）并立即更新面板显示与父组延迟；策略组列表/详情标题的“当前：…”在选中出口组时显示 `成员 · 当前节点`。测速按目标记录在 `PanelGroupsState.testing: Vec<String>`，多个出口组/策略组可同时测速、只禁用正在测速的那个按钮（转圈），结果仍写入共享延迟板并转发主窗口。单测覆盖固定节点优先、空字符串归一、嵌套选择与 `group_current_label`；**门禁**（`scripts/check.ps1`）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（956 通过 / 0 失败 / 2 忽略）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。**隔离运行验证**（工作树 `.tools/verify/appdata` 与独立 mihomo 管道，未触碰真实宿主 PID 8392 / 内核 PID 20108 与系统代理，验证后按备份恢复注册表）：展开默认节点后出口组行显示当前节点、节点菜单直接列出节点（`.tools/verify/exit2-menu-0.png`）、选中 HK 02 后核心 `fixed` 与面板行均更新为 HK 02（`.tools/verify/exit-light-after-pick.png`）、连续点击香港/台湾测速时两行按钮同时转圈且其他测速按钮保持可用（`.tools/verify/exit2-both-spinners.png`）；浅色与深色列表/详情/菜单截图 `.tools/verify/exit2-light-detail.png`、`exit2-dark-list.png`、`exit2-dark-detail.png`、`exit2-dark-menu.png`。**说明/未验证**：隔离网络下出口节点对测试地址均超时（核心返回 504 `all proxies timeout`），面板按既有约定把未回答成员显示为 `—`，成功测速的延迟数字由既有主窗口/真实节点场景验证；规划、设计见 `docs/plans/panel-group-scroll-virtual.md`、`docs/designs/panel-group-scroll-virtual.md`、`docs/plans/panel-exit-groups.md`、`docs/designs/panel-exit-groups.md`，同步更新 `docs/ui-map.md`、`docs/features-detail.md`、`docs/architecture.md`。
- **面板样式与对齐优化** ✓：面板（`shell.panel`）宽度改为 336，统一根内边距 16 与内容列内缩 8，启用的数据项、控制区、策略组之间都加 1px `theme.border` 分隔线（每个数据项后、控制区前、策略组前），`panel_height` 计入分隔线与间距（`src/panel.rs`）。顶部 IP 报告改用新增的 `ip_report::risk_compact`（`text_sm` 风险等级 + 40px 分环）并让 IP 占满剩余宽度，常见 IPv4 不再被截断；内存行改为左“内核占用”、右数值对齐。控制区改为两列开关（标签左、开关右）、模式选择使用 gpui-kit `ToggleGroup::segmented().single().small()` 的 `Toggle` 项（规则/全局/直连，回调映射到 `controls::set_mode`），重载配置/重启核心改为等宽 `secondary` 按钮（`RefreshCw` / `RotateCw`），状态行固定高度；策略组刷新、返回、测速按钮统一 `secondary`，策略组列表与详情行去掉多余横向内边距，与“策略组”标题左边缘对齐，组间分隔线复用统一分隔线（`src/pages/components/ip_report.rs`、`src/panel.rs`）。规划、设计见 `docs/plans/panel-style-polish.md`、`docs/designs/panel-style-polish.md`，同步更新 `docs/ui-map.md`。**门禁**（`scripts/check.ps1`）：`cargo fmt --check` 退出码 0、`cargo check --all-targets` 退出码 0、`cargo test` 退出码 0（949 通过 / 0 失败 / 2 忽略）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0。**隔离运行验证**（工作树 `.tools/verify/appdata` 与独立 mihomo 管道，未触碰真实宿主 PID 22132 / 服务 / 系统代理）：浮窗右键打开面板日志 `x=1432.0 y=190.0 w=336.0 h=618.0`（锚点 `x=1536.0 y=814.0 w=128.0 h=46.0`），深色 `.tools/verify/style-dark-panel.png` 与浅色 `.tools/verify/style-light-panel.png` 显示完整 IP、分区分隔线、对齐的开关/模式 Toggle/等宽 secondary 按钮与对齐的策略组列表；验证后已停止隔离进程并恢复真实 `HKCU\...\Run\ClashHub` 与代理注册表。**延迟显示说明**：面板延迟列来自核心 `/proxies` 历史与共享延迟板，隔离运行刚启动/未测速时策略组行显示 `—`（不是没有延迟列）；点开策略组测速后会显示 `N ms` 并与主窗口共享，本次未改动延迟来源。**遗留**：macOS 与真实 TUN 未在本轮重测。
- **面板跟随触发位置、核心控制区、策略组分隔线与浅色浮窗配色** ✓：面板（`shell.panel`）不再固定在右上/托盘下方，而是贴近触发位置——托盘/菜单栏用图标 rect（Windows 以 `GetDpiForSystem()/96` 把物理像素换成逻辑点，200% 缩放下 32×48 物理→16×24 点），状态浮窗右键直接用当前窗口 `window.bounds()`（macOS 走 `floating_window::bounds` + `Event::OpenPanel`）；统一 `anchored_on` 水平居中夹取、下方不足放上方、再夹取在显示器内（`src/panel.rs`、`src/tray.rs`）。数据项与策略组之间新增固定高度 120 的控制区（`src/features/panel/controls.rs`、`src/panel.rs`）：TUN、系统代理开关，规则/全局/直连模式，重载配置、重启核心与单行状态/错误；打开面板以 `GET /configs` 读取真实状态，模式/TUN 调 `PATCH /configs` 成功后用 `MihomoSettings::set_live_*` 同步 settings.yaml 与已有 runtime.yaml（不重生成整份配置），重载调 `PUT /configs?force=true`，重启优先 IPC 让主窗口走现有 `App::restart_core`，否则宿主停止并由服务或托管进程重启核心，系统代理走设置 + `system_proxy::refresh`（子进程在跑时经 `HostToChild::SetSystemProxy` 由主窗口写配置、宿主重载后应用）。`src/features/mihomo_controller/mod.rs` 新增 `GET/PATCH /configs`、`PUT /configs?force=true` 与错误详情传播，修复重载 HTTP 回退把 JSON 二次编码的问题，并对 Windows 控制器管道 `ERROR_PIPE_BUSY` 在请求超时内每 20 ms 重试（消除面板打开时策略组与配置并发读取的偶发“内核未运行”）；`src/window_ipc.rs`、`src/main_window.rs`、`src/window_process.rs` 增加四个宿主→窗口命令与设置重载后的控制区同步；`src/features/core_service/mod.rs` 在 Windows 校验 `core-service-task.txt` 归属，避免隔离副本/另一份安装误操作全局服务；`scripts/verify/fake-core.ps1` 支持 `GET/PATCH /configs`、`PUT /configs?force=true` 与请求日志（`src/features/mihomo_config/mod.rs` 新增 `set_live_bool/set_live_text` 与 runtime 单路径写入）。策略组列表在非首组前插入 1px `theme.border` 分隔线（`panel.rs::group_list_view`）。浅色浮窗新增跨平台 `FloatingLook` / `floating_look`（`src/floating_window/mod.rs`、`gpui_window.rs`）：白色卡片最低 88% 不透明、1px `#D2D2D2` 边框、分数档位深色、上传 `#92400e`、下载/无分数深绿/slate、文字 alpha=1；深色继续沿用原背景/方块/文字透明度公式与 `ip_report::risk_color`，macOS `labels` 也取同一配色。单测覆盖面板定位（托盘上方/下方、浮窗上方/下方、左右夹取、控制区高度）、配置解析/请求体/错误传播、HTTP reload JSON 对象、实时设置写入、Windows 服务归属、浅色各档对比度（≥4.5）与深色值保持，`panel::tests` 新增/调整 5 条、`mihomo_controller` 与 `mihomo_config` 新增 8 条等。**门禁**（`scripts/check.ps1`，工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1）：`cargo fmt --check` 退出码 0 ✓、`cargo check --all-targets` 退出码 0 ✓、`cargo test` 退出码 0（**949 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**）、`cargo clippy --all-targets --all-features -- -D warnings` 退出码 0 ✓。**隔离真机验证**（复制 %APPDATA%\clashhub 到工作树 `.tools\verify\appdata`，独立 mixed-port 17890 与命名管道，不触碰真实宿主 PID 9284 / 内核服务 / 真实 mihomo PID 26720）：浮窗右键触发日志锚点 `x=1792 y=900 w=128 h=46` → 面板 `x=1592 y=296 w=320 h=598`；托盘触发日志锚点 `x=1675 y=969 w=32 h=48` → 面板 `x=1531 y=365`（均夹在显示器 0,0,1920,1017 内）；真实核心上依次切全局/直连/规则，核心 `GET /configs` 与 settings.yaml/runtime.yaml 一致，日志记录 `面板把核心模式切换为 …`；重载显示“已重载核心配置”并记 `面板让核心重载了配置`；重启后托管内核 PID 31428→19416、新进程接口可用且真实 PID 26720 未动；系统代理开关使 HKCU `ProxyEnable` 1→0、`ProxyServer` 变为 127.0.0.1:17890（验证后按备份恢复原值 0 / 127.0.0.1:7897 与 Run 启动项）；TUN 用独立 fake-core 验证 `PATCH /configs {"tun":{"enable":true}}` / `false`、`GET /configs` 状态与 settings/runtime 持久化（真实 TUN 设备未创建以免干扰用户 TUN）；连续 4 次打开面板日志 0 条“读取核心配置失败”。截图：深色 `.tools/verify/dark-floating-check.png`、`dark-panel-floating-anchor.png`、`dark-panel-mode-global.png`、`dark-panel-reload2.png`、`dark-panel-restart.png`、`dark-panel-proxy-on.png` / `dark-panel-proxy-off.png`；浅色 `.tools/verify/light-floating.png`、`light-panel-floating-anchor.png`、`light-panel-tray-anchor.png`；TUN `.tools/verify/fake-tun-on.png`。规划、设计见 `docs/plans/panel-position-controls-separators-light-floating.md`、`docs/designs/panel-position-controls-separators-light-floating.md`，同步更新 `docs/ui-map.md`、`docs/architecture.md`。**说明/尚未验证**：macOS 右键与 `labels` 配色路径只通过编译与单测、未在 macOS 运行；浅色浮窗为可读性把最低不透明度抬到 88%（取舍）；真实 TUN 设备创建仍取决于管理员/服务权限，核心拒绝时错误会显示在控制区；面板锚点日志 `[panel] 面板位置` 保留用于诊断。
- **修复：策略组测速结果只在被测试的组显示** ✓：面板对「默认节点」测速后，当前选中「默认节点」的其他策略组（华语媒体、海外娱乐等）仍显示 `—`，主窗口策略组表也不显示共享结果。根因有两点：`features/panel/groups.rs` 的 `test_group` 只按直接成员生成记录，没有记录被测组自身，指向该组的成员查不到记录；主窗口 `apply_core_providers` 先用 `apply_board_latencies()` 再按订阅节点名称白名单 `retain`，把策略组名的记录全部删掉，且 `pages/policy_groups/tree_table.rs` 的组行总是映射到所选叶子节点而不读组名自身的共享结果 ✓。现在新增 `group_own_record`（按当前选中成员从 `/group/{group}/delay` 返回值取组延迟，缺失成员记失败），面板测速把成员记录与组记录一起写入并转发延迟板，`overlay_records` 在组没有选中成员时回退组自身记录 ✓；主窗口 `measure_group_latency` 同样追加组自身记录，`apply_core_providers` 把 `apply_board_latencies()` 移到 `retain` 之后，策略组表 `delay_name_of` 与排序对已有延迟记录的组行优先用组名自身结果、否则回退所选节点，能力列仍取所选叶子节点 ✓。新增单测 `a_tested_group_is_shared_with_the_groups_that_point_at_it` 并扩充 `the_row_of_a_group_shows_what_its_member_can_do`；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **933 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计见 `docs/plans/shared-group-latency-fix.md`、`docs/designs/shared-group-latency-fix.md` ✓。release 重建并部署 ✓：`cargo build --release --target x86_64-pc-windows-msvc` 退出码 0（`Finished release profile` 9m55s ✓），`dist/ClashHub-windows-x86_64/ClashHub.exe`（39,939,584 字节，SHA-256 `6CFE7418FD2399C00D74A32092B5F2BC9D1762E4DFCD24BC1C13D65C9B67A915` ✓，上一版改名 `ClashHub.exe.old4` 留存）与 `dist/ClashHub-0.5.0-windows-x86_64.zip`（14,751,922 字节 ✓）已更新，新宿主 PID 9284 于 17:34:55 启动 ✓。真机复验（新版本）✓：面板测速「默认节点」后详情为 香港 52 ms、台湾 64 ms、日本 96 ms、新加坡 97 ms，返回列表后 默认节点 52 ms、国外AI 175 ms、华语媒体 52 ms、海外娱乐 52 ms（截图 `.tools/fix-detail-after.png`、`fix-list.png`）✓；通过面板报告卡打开主窗口子进程 PID 4016，策略组页「默认节点」成员同为 香港 52 ms、台湾 64 ms、日本 96 ms、新加坡 97 ms、美国 175 ms、韩国 error，切到「华语媒体」其成员行「默认节点」显示 52 ms 且能力仍为所选叶子节点的 UDP · 存活（截图 `.tools/fix-main-groups.png`、`fix-main-huayu.png`）✓，验证后关闭主窗口，宿主 PID 9284 保留 ✓。**说明/尚未验证**：mihomo `/group/{group}/delay` 实测只返回 24 个直接成员（香港、台湾等组名），不返回叶子节点，因此「节点」页的订阅叶子节点不会被组测速更新（需节点页单节点测速经 `/proxies/{name}/delay` 更新）；切换策略组成员后组自身的延迟记录不会立即重算，下一次测速刷新。
- **测速改走 mihomo 原生接口并全局共享显示、升级 gpui-kit 1.1.0、浮窗右键面板、面板按钮改图标** ✓：测速不再依赖 `/providers/proxies/{group}/healthcheck`（原实现对订阅与组内节点只能读本地 provider 文件）：`src/features/mihomo_controller/mod.rs` 新增 `GET /group/{group}/delay`（组名 URL 编码、`url` + `timeout` 查询参数、请求超时 `timeout_ms + HTTP_MARGIN`，2xx 解析延迟表并过滤 0，400 BadRequest、401/403 Unauthorized、404 `DelayError::GroupNotFound`、503 TestFailed、504 且消息含 `all proxies timeout` 按空结果成功处理，其它 504 Timeout，解析失败 BadResponse）；单节点优先 `GET /proxies/{node}/delay`，仅 404 `NodeNotFound` 且已知 provider 时回退 `provider_delay_url`；订阅批量测速用 `test_nodes_delay` 按输入顺序返回、并发上限 10；删除不再用的 `fetch_provider` / `parse_provider` / `healthcheck_provider` 与 `DelayError::ProviderNotFound` ✓。新增 `src/features/node_latency/board.rs` 进程内全局延迟板（`Record { name, rtt_ms, reason, via, at_ms }`，`OnceLock<Mutex<HashMap>>`；`publish` 本进程总是覆盖并返回需转发的记录，`merge` 只接收比本地更新的 `at_ms` 且不回发避免循环，`snapshot` 按名排序）；面板 `features/panel/groups.rs` 组测速调 `test_group_delay`，成员结果写入延迟板并 `window_process::send_latency` 转发宿主→主窗口子进程，列表/详情用 `overlay_records` 叠加延迟板并仅面板可见时重绘；主窗口 `src/app.rs` 在 `build`、`load_node_catalog`、`apply_core_providers` 末尾用 `apply_board_latencies` 以共享结果覆盖数据库/内核历史，`measure_group_latency` / `measure_node_speed` / `measure_providers_latency`（改为 `test_nodes_delay` 逐节点测速）测完都 `publish_to_board`；`window_ipc.rs` 新增双向 `Latency { records }` 消息（进入往返单测），`spawn_child` 启动子进程后补发非空延迟板快照，子进程 `accept_latency_records` 合并并更新 `App` ✓。**gpui-kit 升级到 1.1.0** ✓：`Cargo.toml` 两处 `gpui-kit = "1.1.0"`，移除 `[patch.crates-io] gpui-fast-windows` 并用 `git rm` 退役 `vendor/gpui-fast-windows`（0.1.23 帧调度修复已进上游 0.1.24）；`Cargo.lock` 中 gpui-kit/base/component/component-macros/kit-assets 1.1.0、gpui-fast 系列与 gpui-fast-windows/platform 0.1.24（`cargo tree -i` 核对唯一版本）；1.1.0 默认图标包缺 `icons/gauge.svg`，`src/main.rs` 将 `Gauge` 加入 `icon_assets!(ExtraIcons, …)` ✓。**浮窗右键切换面板** ✓：`src/floating_window/gpui_window.rs` 根 div 加 `on_mouse_down(MouseButton::Right, toggle)`，macOS `src/floating_window/mac.rs` 新增 `rightMouseDown:` 发送 `Event::OpenPanel` 由 `floating_window/mod.rs` 分发给 `panel::toggle` ✓。**面板按钮改图标** ✓：`src/panel.rs` 返回按钮改为 `.icon(IconName::ArrowLeft).tooltip("返回")`，测速按钮改为 `.icon(IconName::Gauge).tooltip("测速"/"测速中").loading(testing)`，不再显示文字标签 ✓。新增/替换单测覆盖组/节点 URL 编码、`parse_group_delay` 各状态与 504 全失败、mock 组请求、批量顺序与单点失败隔离、节点 404 回退 provider、延迟板发布/合并/快照、面板覆盖与成员记录、IPC `Latency` 往返、ExtraIcons 图标加载；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **932 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链稳定版 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计见 `docs/plans/shared-latency-kit-110.md`、`docs/designs/shared-latency-kit-110.md`，同步更新 `docs/technology/stack.md`、`docs/decisions/0050-vendor-gpui-fast-windows-frame-schedule.md`、新增 `docs/decisions/0051-gpui-kit-1-1-0.md`、`docs/architecture.md`、`docs/features-detail.md`、`docs/ui-map.md`、`ui-regions.json`（区域 ID `shell.panel` / `page.nodes` / `page.policy_groups` 不变）✓。release 重建并部署 ✓：`cargo build --release --target x86_64-pc-windows-msvc` 退出码 0（`Finished release profile` 16m17s ✓），`dist/ClashHub-windows-x86_64/ClashHub.exe`（39,936,000 字节，SHA-256 `26B2DC2D60680B06FB1F37FDBEC2F59D5B7F1A785AC61917E001AAD1F3458098` ✓，上一版改名 `ClashHub.exe.old3` 留存）与 `dist/ClashHub-0.5.0-windows-x86_64.zip`（14,751,004 字节，仅含 `ClashHub.exe` 与 `CatHead-color.ico` ✓）已更新；新宿主 PID 11364 于 17:00:49 启动，日志 `[app] 程序启动（版本 0.5.0）`、`[core] 程序启动时重启了内核服务` 正常 ✓。真机交互验证（Win32 `PostMessage` 驱动运行中的新宿主真实窗口消息）✓：向浮窗发右键打开 336×474 面板、再发右键收起 ✓；进入「默认节点」详情，标题栏为返回箭头与测速图标按钮（无文字）✓；点测速后右侧变加载指示，完成显示 香港 52 ms、台湾 74 ms、日本 96 ms、新加坡 345 ms（真实 `/group/默认节点/delay` 结果）✓；点返回回到列表，组行叠加显示 默认节点 52 ms、国外AI 193 ms ✓（截图 `.tools/panel-110.png`、`panel-detail-110.png`、`panel-testing-110.png`、`panel-tested-110.png`、`panel-back-110.png`）。**尚未验证**：主窗口子进程页面跨进程接收共享延迟板的真机目视（本轮无法打开主窗口子进程），由 IPC 往返单测、延迟板合并单测与面板真实测速间接覆盖；macOS `rightMouseDown:` / `Event::OpenPanel` 路径未在 macOS 编译运行；gpui-kit 1.1.0 下主窗口实时点击重绘未复测。
- **菜单栏面板策略组按主窗口顺序显示并带图标，优化刷新与资源占用** ✓：宿主托盘面板（`src/panel.rs`）的「策略组」菜单改为与主窗口策略组树根一致：默认节点置顶、其余按数据库 `position, name`、漏网之鱼最后，出口分组不再混入；顺序与图标来自只读查询 `subscriptions.sqlite3` 的 `policy_groups` 头（`policy_groups::store::load_headers`，只取 `id, name, icon`，不写库），按数据库文件戳缓存，数据库不可用或为空时回退 `runtime.yaml` 的 `select` 元数据。新增 `src/features/panel/group_icons.rs`：列表行与详情标题显示 18px 图标，优先读共享图标磁盘缓存，缺失时由 2 个工作线程共享一个 `reqwest::blocking::Client` 下载（在途地址去重、10 分钟失败冷却、最多 64 个 SVG 解码图缓存），失败或未就绪显示同尺寸占位，宿主不加载主窗口 `IconSet`。性能与资源：`PanelGroupsState.groups` 改用 `Arc<Vec<PanelGroup>>`，每帧渲染克隆状态由复制全部组与成员降为常数开销；常规刷新不再全量解析 `runtime.yaml`；测速只调用 `/providers/proxies/{group}/healthcheck` 并读取 provider，把新延迟直接覆盖到现有组，不再重复拉取 `/proxies`；新增 `features::panel::PanelVisibility` 与 `notify`，面板关闭后后台刷新、测速与图标下载完成不再触发宿主重绘；图标文件状态只在首次遇到地址时查盘。新增/调整单测覆盖主窗口排序（默认节点置顶、漏网之鱼最后、图标透传、出口分组过滤）、只读头查询、图标失败冷却与无 `IconSet` 占位渲染；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **924 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计见 `docs/plans/panel-policy-groups-order-icons.md`、`docs/designs/panel-policy-groups-order-icons.md`，同步更新 `docs/architecture.md`、`docs/features-detail.md`、`docs/ui-map.md` ✓（区域 ID `shell.panel` 不变）。release 重建并部署 ✓：`cargo build --release --target x86_64-pc-windows-msvc` 退出码 0（`Finished release profile` 12m38s ✓），`dist/ClashHub-windows-x86_64/ClashHub.exe`（39,773,184 字节，SHA-256 `2DF9DD5520F0E4997DA9C2DB9353BD8812C496FB842084D50F6045156321B874` ✓；上一版改名 `ClashHub.exe.old2` 留存）与 `dist/ClashHub-0.5.0-windows-x86_64.zip`（14,719,670 字节，仅含 `ClashHub.exe` 与 `CatHead-color.ico` ✓）已更新 ✓；新包于 14:26:24 启动（宿主 PID 17812，`[app] 程序启动（版本 0.5.0）`、`[core] 程序启动时重启了内核服务` 日志正常，浮窗 128×46 正常显示，宿主工作集约 53 MB）✓。**尚未验证**：当前桌面会话无法截屏、合成点击托盘图标未能打开面板，因此未在真机目视复核面板的排序、图标显示与关闭后不重绘；排序与图标映射由 924 条单测与数据库只读查询结果（默认节点→国外AI→…→日本网站→漏网之鱼，排除出口分组）间接覆盖。
- **程序启动时尝试重启内核服务** ✓：宿主 `src/main.rs` 启动时在后台线程调用 `core_service::restart_if_installed(&data_dir)`：服务未安装静默跳过；已安装且服务在跑时发送 `restart`（停掉服务跑着的内核并重新启动）；已安装但没在跑时先无提权尝试拉起助手（Windows 校验 `core-service-task.txt` 指向当前程序后隐藏调用 `schtasks /Run /TN ClashHubCoreService`，macOS 尝试 `launchctl kickstart system/com.clashhub.core`，最多等 5 秒）再发送 `restart`；失败只写 `[core]` 警告日志，不阻塞窗口/宿主启动，不弹 UAC 或授权框 ✓。`src/features/core_service/mod.rs` 新增 `restart_if_installed`、可注入闭包的 `restart_service_with`、`start_helper`（按平台分支）与 Windows `start_task`（`install` 复用）✓。`src/app.rs` 抽出 `service_start_result`：TUN 路径发送 `start` 失败后复查 PID，若内核已在运行（例如启动重启与窗口自动启动并发）按成功返回 PID，避免界面误报启动失败 ✓。新增 5 条 `core_service` 与 4 条 `app::service_start_result_tests` 单测；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **911 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计见 `docs/plans/startup-restart-core-service.md`、`docs/designs/startup-restart-core-service.md`，同步更新 `docs/architecture.md`、`docs/features-detail.md` ✓。**尚未验证**：未在真机执行启动重启流程（会重启用户当前运行中的内核服务/内核 PID 6592，留待用户启动新构建时验证）；macOS 的 `launchctl kickstart` 路径只通过编译与代码审查，未在 macOS 运行。
- 版本号改成 **0.5.0** ✓：只改 `Cargo.toml` 一处（关于页、启动日志、检查更新与打包脚本都读它），`Cargo.lock` 根包条目同步，issue 模板里的版本示例同时更新。
- **订阅格式兼容扩展：通用、v2ray、URI 与 JSON** ✓：订阅导入/更新（远程、本地、自动更新）统一经过 `subscription_manager::formats::normalize_subscription`，在 mihomo YAML（明文/Base64，含 Clash JSON）之外新增兼容通用分享链接列表（明文/Base64）、v2rayN 链接与 v2ray JSON、单条/多行 URI，以及 Clash JSON（`proxies` / `proxy-providers`）、SIP008（`servers`）、sing-box（`outbounds` + `type`）、v2ray（`outbounds` + `protocol`）与分享链接/代理对象数组，全部转换为明文 mihomo YAML 入库，无法映射的条目整条计入 `skipped` 而不静默降级 ✓。`share_links.rs` 扩展 `ss`（SIP002/旧式、`plugin`/`plugin-opts`：obfs-local/simple-obfs、v2ray-plugin、shadow-tls）、`ssr`、`vmess`（v2rayN Base64 JSON 与 `uuid@host` URI）、`vless`（TLS/REALITY/flow/alpn/fp/encryption）、`trojan`（TLS/REALITY）、`hysteria2`/`hy2`、`hysteria`、`tuic`、`wireguard`/`wg`、`socks5`/`socks`、`http`/`https`，传输映射 `tcp/raw`、`ws`（含 early data）、`grpc`、`h2`、`http`、`httpupgrade`（`ws` + `v2ray-http-upgrade`）、`xhttp`（`network: xhttp` + `xhttp-opts`），不支持的传输（kcp/quic 等）与缺失公钥的 REALITY 整条跳过；`url_decode` 保留字面 `+` 以正确解析密钥/密码 ✓。新增 `json_profiles.rs` 与 `formats.rs`，`download.rs` 本地/远程共用入口并保留 10MB/UTF-8/`name`/`usage`/`skipped` 行为；订阅页文案、`README.md`、`docs/ui-map.md`、`docs/architecture.md` 同步更新 ✓。新增/更新单测覆盖各协议与传输、SS 插件、SSR、REALITY、hy2/hysteria/tuic/wireguard/socks/http、SIP008/sing-box/v2ray/Clash JSON、数组根、Base64 JSON、格式识别顺序、跳过计数与本地下载路径；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **902 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）；转换生成的覆盖全部协议/传输/JSON 类型的配置已用本机 `mihomo.exe -t -f` 校验通过（`configuration file ... test is successful`）✓。规划、设计见 `docs/plans/subscription-formats.md`、`docs/designs/subscription-formats.md`。**尚未验证**：仅改动订阅页两处说明文案，未做真机界面截图复验；未解析 Loon/Surge/Quantumult X 等平台专属配置（按无法识别拒绝）。
- **策略导入导出改为校验数据结构，策略视图开关修复空图** ✓：策略导入不再单纯比较版本号（用户无法保证各端版本号一致）；`src/features/policy_presets/mod.rs` 的 `PolicyConfig::from_yaml` 先解析 `serde_yaml::Value` 再递归校验结构——根与 `geo` / `exit-groups` / `conditions` / `params` / `policy-groups` / `members` / `rule-providers` / `rules` / `rule_set` 只接受本构建已知字段，列表与映射形状不符、非文本键、未知字段都返回「配置文件结构不兼容（…），不能导入」；字段类型、枚举变体与必填字段由 `serde_yaml::from_value` 校验并包装为同一类结构不兼容错误；`dns` 分区按既有设计保持开放键集合；版本号作为元数据仍须存在且为正整数（缺失/0/非数字/超范围拒绝），但版本不同的文件只要结构兼容即可导入，导入后 `config.version` 规范化为 `FILE_VERSION`，导出继续写 `FILE_VERSION` ✓。策略视图开关空图的根因是 `src/app.rs` 的 `enter_page` 只在 `Page::Connections` 启动 `start_connections`，直接进入 `Page::PolicyGroups` 时全局连接为空、`only_active_flow` 过滤掉全部链路；现在改为 `if page.shows_connections()`，与「随连接重绘」共用同一判定，并修正 `features/policy_groups/mod.rs` 中 `view_only_active` 的过时注释 ✓。新增/替换单测：`a_file_of_another_version_with_the_same_structure_is_imported`、`a_file_without_a_version_is_refused`、`a_file_of_an_invalid_version_is_refused`、`a_file_of_a_zero_version_is_refused`、`a_file_with_an_unknown_section_is_refused`、`a_file_with_an_unknown_field_in_a_rule_is_refused`、`a_file_with_an_unknown_field_in_a_rule_set_is_refused`、`a_file_missing_a_required_field_is_refused`、`a_file_with_an_unknown_kind_is_refused`、`a_file_whose_section_has_the_wrong_shape_is_refused`、`an_exported_file_records_the_current_version`，既有往返与旧格式用例继续通过 ✓；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **865 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc (overridden by 'C:\Projects\clashhub\rust-toolchain.toml') ✓）。规划、设计写在 `docs/plans/policy-import-version-and-view-fix.md` ✓、`docs/designs/policy-import-version-and-view-fix.md` ✓，并更新 `docs/ui-map.md` 与 `docs/architecture.md` ✓。真机复验（Windows，200% 缩放，隔离 APPDATA 实例 + `core-auto-start: false`，不碰用户内核 PID 6592）：从侧栏进入分流策略→策略视图，默认关闭开关显示全图 39 条规则 / 11 个策略组 / 36 个出口 / 24 个节点；点开开关（蓝色、滑块在右）后显示 4 条规则 / 3 个策略组 / 36 个出口 / 2 个节点的链路图，等待 1.5 秒仍稳定不为空；关闭开关恢复全图 ✓（截图 `.tools/pv-2-view.png`、`pv-3-only-active.png`、`pv-4-only-active-stable.png`、`pv-5-all-again.png` ✓）。
- **宿主进程单条读取 `/traffic` 与 `/memory` 并转发给主窗口** ✓：此前宿主（浮窗、菜单栏测速、面板）与主窗口子进程各连内核的 `/traffic`、`/memory`，同一时刻两边可能拿着相位不同的样本，也多一份内核连接；现在宿主是唯一读取方：`src/window_process.rs` 的 `init` 注册 `core_stats::watch_events` 观察者，宿主 `carry` 在 `StatsState::apply` 返回有变化时用 `window_ipc::stats_command` 转成 `HostToChild` 新增的 `stats-connected` / `stats-traffic` / `stats-memory` / `stats-error` 四个 JSON 行变体，经现有 stdin/stdout 管道发给子进程；子进程 `handle_command` 调 `core_stats::accept_relayed` 应用同一样本（同一 `time`），`main_window` 开窗不再调 `sync_core_stats`，`app::sync_core_stats` 在 `MainWindow` 角色直接返回 ✓。迟到打开的子进程由 `spawn_child` 在 `sync_core_stats` 后收到一次 `stats_status_command` 状态快照（错误优先，其次已连接；不回放旧样本），`Event::Exited` 立即重算是否需要继续读，`main.rs` 调整为先 `window_process::init` 再 `sync_core_stats`，找不到内核运行配置改发 `StatsEvent::Error` 走同一路径 ✓。性能与多平台：`StatsReader.last_paint` 与 `refresh_due` 让宿主与子进程共用节流（画曲线 1 秒、普通数字 2 秒），`refresh_if_due` 仅在本进程有显示统计的窗口时 `refresh_windows`（宿主只为子进程读流时不重绘），只转发有变化事件、每条流每秒最多一行 IPC；Windows 子进程、macOS 原生浮窗/菜单栏测速、Linux `quit_when_closed` 共用同一 `window_process` / `window_ipc` 路径，`app::stats_are_wanted` 纳入 `window_process::is_running` 并抽出 `stats_wanted` 纯函数 ✓。新增 `window_ipc` 协议往返/转换/快照、`core_stats::refresh_due` 与 `accept_relayed`、`app::stats_wanted` 组合单测 ✓；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **855 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计、ADR 分别写在 `docs/plans/host-single-traffic-stream.md` ✓、`docs/designs/host-single-traffic-stream.md` ✓、`docs/decisions/0051-host-single-core-stats-stream.md` ✓，并更新 `docs/architecture.md` 与相关设计文档 ✓。隔离真机冒烟（Windows，隔离数据目录副本 + `auto-launch: false` / `core-auto-start: false` / `silent-launch: false`，不碰用户内核 PID 6592 与用户实例）：宿主启动主窗口子进程；同一拍 `PrintWindow` 截屏主窗口状态栏与浮窗都显示 `30.6 KB/s / 6.4 KB/s`，2.6 秒后主窗口状态栏与浮窗都显示 `66.3 KB/s / 10.0 KB/s`（主窗口画面像素差 1.14%、浮窗 8.76%，概览页流量/内存曲线与内存卡 158.4 MB 都在更新）✓；向主窗口发 `WM_CLOSE` 后子进程退出、宿主仍在，浮窗 2.6 秒间隔截图仍有 2.45% 像素变化（速度 31.2→31.1 KB/s）✓；release 重新编译 `cargo build --release --target x86_64-pc-windows-msvc` 退出码 0（11m47s）✓，新构建的 `ClashHub.exe`（SHA-256 前缀 `974DC5527BC9B390`）已打入 `dist/ClashHub-0.4.0-windows-x86_64.zip` 并解压校验哈希一致 ✓。**尚未验证**：控制器的统计流走本地命名管道，无法用按 PID 的 TCP 连接数直接核对「只有宿主连着」，连接归属由代码路径、单测与上述同拍显示间接证明；关闭全部消费者后停止读取、内核断开/恢复、迟到开窗状态快照与错误文案只由单元测试覆盖、未做真机复现；macOS 与 Linux 只共用代码路径、未在对应系统运行门禁或真机核验；`dist/ClashHub-windows-x86_64/ClashHub.exe` 因用户实例运行中锁定未替换，仍是旧构建。
- **状态栏速度与浮窗统一门槛与刷新节奏** ✓：状态栏的速度原来直接 `format_bytes(traffic.up)`、不过 1 KB/s 门槛，空闲时显示几百 B/s 而浮窗是 `0 B/s`；现在 `src/pages/components/core_charts.rs` 新增 `speed_text(bytes)`（`core_stats::shown_rate` + `format_bytes`）作为速度文字的唯一口径，`traffic_parts` / `traffic_text` 改用它，状态栏、概览页流量卡与菜单栏面板的文字统一在 1 KB/s 以下写 `0 B/s`，`src/floating_window/mod.rs` 的 `speed_text` 改为转调同一函数 ✓；图表曲线、纵轴刻度与数据点仍用原始样本 ✓。另外 Windows 上主窗口在子进程、浮窗在宿主进程，宿主判断「在画曲线」只认本进程的 `main_window::is_open`（宿主恒为 false），主窗口开着时浮窗按 2 秒节流而状态栏按 1 秒刷新；`src/app.rs` 的 `traffic_is_drawn_as_a_curve` 现在把 `window_process::is_running(cx)` 也算作曲线，主窗口打开期间宿主浮窗按 1 秒刷新与状态栏同节奏，关闭后仍回到 2 秒 ✓。单测 `the_speed_uses_the_floor_shared_with_the_floating_window` 钉住 0 / 340 / 1023 B/s 写 `0 B/s`、1024 B/s 起 `1.0 KB/s`，以及 `traffic_text` / `traffic_parts` 的门槛与原文案 ✓；四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **850 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计分别写在 `docs/plans/status-bar-speed-consistency.md` ✓、`docs/designs/status-bar-speed-consistency.md` ✓。**尚未验证**：新的状态栏文字与浮窗刷新节奏未做真机界面截图复测（只由单元测试钉住格式；两个进程各读一条 `/traffic` 流，刷新时刻可能有毫秒到一拍抖动）。
- **Windows 浮窗跟随 DPI 调整尺寸并留在显示器内** ✓：原有实现中运行中尺寸完全依赖框架处理 `WM_DPICHANGED`，而每秒看护在 Windows 上是空实现（`state_of_the_floating_window()` 返回 `None`、`put_back_on_screen()` 为空），系统缩放/分辨率变化没有送达或被错过时浮窗不会自愈、也不会被夹回屏幕；`Drag::step` 还沿用拖动开始时的 scale 换算位置 ✓。现在 `src/floating_window/windows.rs` 新增 `fit_to_display` / `apply_display_fix`：每秒核对 `GetDpiForWindow` 与框架 scale、客户区是否等于 `round(128×scale) × round(46×scale)`、窗口是否仍在所在显示器 `rcMonitor` 内，必要时按逻辑位置换算建议矩形并夹回显示器，等看护更新结束后（不占用程序借用）同步发送 `WM_DPICHANGED` 让框架更新缩放/渲染/布局并重绘，仅越界时只移动；`Drag::step` 改为按当前窗口 DPI 换算；`gpui_window.rs` 看护任务更新后调用 `apply_display_fix()`，`other.rs` 补空实现，`Cargo.toml` 为 `windows` crate 增开 `Win32_UI_HiDpi` ✓。中途实测 `PostMessageW(WM_DPICHANGED)` 被系统拒绝（`0x80070487`「消息只能与同步操作一起使用」），且在 `cx.update` 内直接 `SendMessage` 会让框架 resize 回调拿不到程序借用、`bounds_changed` 不执行，所以拆成两步 ✓。隔离实例真机验证（1920×1080 @100%，系统 DPI 96，不碰用户内核）：启动客户区 128×46 ✓；合成 `WM_DPICHANGED` 120 / 144 / 192 dpi → 160×58 / 192×69 / 256×92 且画面随之缩放（截图 `.tools/fdf-0-baseline.png`、`fdf-1-120.png`、`fdf-3-192.png`）✓；下一次看护按系统 96 dpi 恢复 128×46 ✓；外部改成 100×40 → 1 秒内恢复 128×46 ✓；外部挪到 (3000,-300) → 1 秒内夹回 (1792,0) ✓。四道门禁退出码全 0 ✓（`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` **849 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**、`cargo clippy --all-targets --all-features -- -D warnings` ✓；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓），release 重建 `scripts/build-windows.ps1` 退出码 0 ✓（编译 10m10s ✓），`dist/ClashHub-windows-x86_64/ClashHub.exe`（39,393,792 字节 ✓，SHA-256 前 16 位 `4AE9C5C16AE3DC06` ✓）与 `dist/ClashHub-0.4.0-windows-x86_64.zip`（14,586,071 字节 ✓）已更新 ✓；用 dist 新包复测：启动 128×46 ✓、合成 120 / 144 / 192 dpi → 160×58 / 192×69 / 256×92 ✓、每次看护按系统 96 dpi 恢复 128×46 ✓、外部 100×40 → 1 秒内恢复 128×46 ✓、外部 (3000,-300) → 1 秒内夹回 (1792,0) ✓（这一轮桌面已锁，`CopyFromScreen` 不可用，抓屏以同一份源码的 dev 构建 `.tools/fdf-0-baseline.png`、`fdf-1-120.png`、`fdf-3-192.png` 为准 ✓）。规划 `docs/plans/windows-floating-window-dpi.md` ✓、设计 `docs/designs/windows-floating-window-dpi.md` ✓。**尚未验证**：问答时用户不方便改系统缩放，真正的「运行中改 Windows 缩放比例」没有在真机上复测 ✓；已用合成 `WM_DPICHANGED` 与看护自愈（按系统 DPI 恢复）两条路径覆盖 ✓。
- **修复主窗口点击后画面不刷新（帧调度卡死）** ✓：根因在 `gpui-fast-windows 0.1.23` 的按需帧调度 —— 主窗口创建时尚未显示，`open_window()` 就发出第一次帧请求唤醒 VSync 线程，线程看到窗口不可呈现而跳过却没有取走 `fast_frame_request.pending`，之后所有帧请求都不再唤醒线程，不再 `RedrawWindow`/`WM_PAINT`，界面停在第一帧（点击菜单后要最小化再恢复才显示新页面）✓；把 `gpui-fast-windows` 0.1.23 放进 `vendor/gpui-fast-windows/` 并在根 `Cargo.toml` 用 `[patch.crates-io]` 接入 ✓，只改 `src/platform.rs` VSync 线程循环：每轮先 `take_request` 取走窗口的帧请求，再判断是否可呈现，不可呈现时丢弃本次请求并清 `frame_signal` ✓；业务代码零改动 ✓。隔离数据目录 + 全屏抓屏真机复现：修复前点击侧栏后抓屏差异 0%、最小化恢复后 29.33% ✓；修复后（1920×1080 @100%）启动后无输入 1.4 秒画面随图表更新（差异 10.9% ✓），真实点击「节点」差异 33.2% ✓、「订阅」33.15% ✓、「首页」11.21% ✓，最小化恢复后再点「节点」30.87% ✓，均无需最小化即刷新（截图 `.tools/vf-1-node.png`、`vf-2-sub.png`、`vf-5-node2.png`）✓；`scripts/check.ps1` 四项退出码全 0 ✓（846 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓），`scripts/build-windows.ps1` 退出码 0 ✓，`dist/ClashHub-windows-x86_64/ClashHub.exe`（39,391,232 字节）与 `dist/ClashHub-0.4.0-windows-x86_64.zip` 已更新 ✓。规划 `docs/plans/windows-frame-schedule-fix.md` ✓、设计 `docs/designs/windows-frame-schedule-fix.md` ✓、ADR 0050 ✓。
- **IP 综合报告精简为栏目项目/分值，总评分改回圆形** ✓：`pages/components/ip_report.rs` 恢复 `risk_circle`（`ProgressCircle` 56px，环按分数填充、取固定风险色，圆内显示分数或 `—`）与 `risk_with_band`（档位文字 + 圆形总分），删除 `consequence` 渲染 ✓；`pages/dashboard.rs` 删除结论横幅、分数卡（风险分标签、进度条、后果句）、场景引导行/场景说明/机房封顶说明条、AI 与流媒体说明行、流媒体折叠说明与底部判断说明行 ✓；顶部为 IP + 圆形总分，下一行为旗帜 + 地点/网络 + 用途徽章；各栏目只保留标题与项目/分值：风险信号药丸、评分依据药丸与黑名单命中、场景星级卡片（名称/实心星/结论药丸/机房封顶短标签）、风险源明细（数据源/风险值或 `—`/标记）、AI 服务与流媒体名称 + 状态药丸 ✓；场景无数据与流媒体全未知时整栏不显示，旧缓存回退保留 ✓；`features/ipok` 删除不再展示的说明文案构造函数与对应测试，保留栏目标题常量、`scenario_cap_tag`、`country_name` / `insufficient_evidence` 与 `Accept-Language` 请求头 ✓。隔离数据目录真机截图验证正常、AI 服务、流媒体、证据不足与旧缓存回退五种状态 ✓（Windows，截图不消耗额度）。四道门禁退出码都是 0 ✓：`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓（**846 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**）、`cargo clippy --all-targets --all-features -- -D warnings` ✓（工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计分别写在 `docs/plans/ipok-report-compact.md` ✓、`docs/designs/ipok-report-compact.md` ✓。
- **IP 综合报告场景与服务区块对齐 ipok.io 源码字段** ✓：`features/ipok` 新增 `Report.country_name` / `insufficient_evidence`（`#[serde(default)]` ✓，旧缓存可读），场景在 `riskAssessment.status === "insufficient"` 或无总分时为空 ✓；源站文案常量与构造器（`SCENARIO_TITLE` / `AI_TITLE` / `MEDIA_TITLE`、`scenario_note` / `scenario_estimate_note` / `scenario_cap_note` / `scenario_cap_tag` / `scenario_insufficient`、`ai_note(country)`、`media_note(country)`、`media_collapsed`）✓；请求补 `Accept-Language: zh-CN,zh;q=0.9` 以取得本地化归属地（实测 `?lang=zh` 不带语言头仍返回 Hong Kong，带头返回「香港 / 荃湾」✓）；`SceneRow::datacenter_capped()` 兼容旧缓存原始 `datacenter` ✓。概览页新增 `report_panel` / `section_heading` 复现源站区块容器：场景区增加「场景评分基于本次结果估算，不代表服务实时状态。」引导行、说明、橙色机房封顶提示条、居中卡片（名称 / 实心 ★ 已得 `#fbbf24` 与剩余前景 15% / 结论药丸 / 橙色机房封顶小字）、证据不足说明卡 ✓；AI 服务与流媒体改为带归属地说明的容器与居中名称 + 同色 10% 底药丸（✓ / ! / ✕ / ? + 文案）✓；流媒体全未知或为空显示折叠说明段 ✓；`ip_report.rs` 补 `#fbbf24` / `#f97316` / `#fed7aa` / `#fdba74` 常量 ✓。隔离数据目录真机分段截图验证场景（含机房封顶）、AI 服务、流媒体、证据不足与旧缓存回退五种状态 ✓（Windows，截图不消耗额度；接口语言验证消耗 2 次自查额度，剩余 17 ✓）。四道门禁退出码都是 0 ✓：`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓（**848 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**）、`cargo clippy --all-targets --all-features -- -D warnings` ✓（工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1 ✓）。规划、设计分别写在 `docs/plans/ipok-scenes-services.md` ✓、`docs/designs/ipok-scenes-services.md` ✓。
- **IP 综合报告对齐 ipok.io 结果页的色板与字段** ✓：新增固定色板 `src/pages/components/ip_report.rs`（档位 `#16a34a` / `#22c55e` / `#eab308` / `#ef4444` / `#94a3b8` 与 15/50/70 阈值；用途徽章、场景结论、服务/流媒体状态、信号、源点、注册地比较、共享质量、C 段邻居各用自己的色值，不再用主题 success / warning / danger）✓，状态栏、菜单栏面板与浮窗随 `risk_color` 自动同步 ✓；`src/features/ipok/mod.rs` 扩展解析 `signals` / `media` / `rdap.country` / `nativeType` / `scenarios[].stars·cap` / `sources[].source·ok·stale·risk` / `flags.mobile·bot·whitelisted` / `blocklist.checked·total` / `riskBreakdown.floors` / `sharedUsers.quality` ✓，`Report` 新增 `usage_code` / `verdict` / `consequence` / `signals` / `scene_rows` / `source_rows` / `media` / `native` / `native_basis` / `blocklist_hits`（全部 `#[serde(default)]` ✓）；评分依据改为源站六项口径，说明补齐 `source_unavailable` 等翻译，证据不足时档位「证据不足」/ `slate` 且不显示场景 ✓。概览页卡片重排为 IP + 用途徽章、结论横幅、风险分卡（分数＋档位药丸＋进度条＋后果句）、位置与网络、风险信号药丸、评分依据、场景星级卡片、风险源明细（圆点＋标记）、AI 服务地区快照与 IP 证据、流媒体地区参考、说明与署名 ✓；旧格式 `last-report.json` 回退到旧 `scenes` / `risks` / `dimensions`，`signal_rows()` 由旧风险行反推 ✓。隔离数据目录真机截图验证新格式卡片、旧缓存回退与证据不足状态 ✓（Windows，不消耗额度）✓。四道门禁退出码都是 0 ✓：`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓（**844 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**）、`cargo clippy --all-targets --all-features -- -D warnings` ✓。规划、设计分别写在 `docs/plans/ipok-report-sync.md` ✓、`docs/designs/ipok-report-sync.md` ✓。
- **主窗口拆进独立子进程，关闭主窗口即归还窗口内存与 GPU 资源** ✓：主进程（宿主）常驻菜单栏/托盘图标、浮窗、面板、后台统计、系统代理守护、IP 报告与日志写入 ✓；主窗口 UI（`App`、各页面与 GPUI 窗口画布）按需拉起 `--main-window` 子进程 ✓，关窗后子进程整体退出 ✓。新增 `src/role.rs`（`Host` / `MainWindow` / `CoreService` 入口解析 ✓）、`src/window_ipc.rs`（父子管道逐行 JSON 协议 ✓：Focus / ShowReport / IpReportChanged / IpReportFailed / FloatingMoved / CoreStarted / Quit ✓ 与 Log / SettingsChanged / RefreshIpReport / QuitApp / StartCore / CoreRunning / QuitForUpdate ✓）、`src/window_process.rs`（宿主监督子进程、按代际过滤迟到事件、150 ms 防抖重读配置并按需刷新系统代理与托盘 ✓）、`src/main_window.rs`（子进程主窗口生命周期 ✓）、`src/features/config_change.rs`（配置写入广播 ✓）；配置、日志、IP 报告与系统代理保持单一写者/请求方 ✓；托管内核由宿主启动 ✓，TUN/服务路径由子进程启动后通知宿主刷新 ✓；Windows 自更新由窗口进程告知宿主退出后再由子进程拉起新版本 ✓。平台差异 ✓：macOS 宿主始终 `WindowingRequest::Headless`（Accessory，无 Dock 图标 ✓），Dock 图标与菜单栏只属于窗口子进程 ✓；Windows/Linux 子进程拥有任务栏窗口 ✓；无托盘时关窗后宿主随之退出 ✓。四道门禁退出码都是 0 ✓：`cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓（**835 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**）、`cargo clippy --all-targets --all-features -- -D warnings` ✓。release 重建并原子安装 ✓（编译 2m 33s ✓，内核服务 pid 44193 未动 ✓）。macOS 实机 ✓：静默启动仅宿主 pid 29839（`lsappinfo` 为 `UIElement` ✓，浮窗仍在 ✓，footprint 24 MB ✓）；托盘打开主窗口出现子进程 29887（`Foreground` ✓，主窗口 owner 为子进程 ✓，子进程 footprint 108 MB，含 `IOAccelerator` 17 MB / graphics 10 MB / `IOSurface` 12 MB ✓，宿主仍 24 MB ✓）；关窗后子进程退出 ✓、宿主仍 `UIElement` 且 footprint 24 MB ✓（旧版开窗 119 MB → 关窗 46 MB ✓）；第二轮开关换新 pid 30011 ✓，日志正常 ✓。Windows/Linux 未实机运行 ✓。规划、设计与 ADR 分别写在 `docs/plans/main-window-child-process.md` ✓、`docs/designs/main-window-child-process.md` ✓、`docs/decisions/0049-main-window-child-process.md` ✓。
- **Windows CI 修复：静默启动的 macOS 私有实现不再进入其他平台** ✓：
  `silent_launch_at` 与 `ApplicationSettings::silent_launch_before_start` 只在 `src/main.rs` 的
  macOS 平台分支使用，但原来在共享配置模块里没有平台门 ✓，Windows 的 `windows-latest` 与
  `windows-11-arm` 两个 CI 作业在 `clippy --all-targets --all-features -- -D warnings` 里把它们
  报成 `dead_code`（退出码 101）✓。现在这两个函数和对应单测都只在 `#[cfg(target_os = "macos")]`
  下编译 ✓，macOS 行为不变 ✓，其他平台不再看到它们 ✓。macOS 四道门禁退出码都是 0 ✓：
  **827 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**；Windows 两个 CI 作业的结果待推送后确认 ✓。
- **静默启动不显示 Dock 图标、关窗后补系统 malloc 区压力释放** ✓：静默启动（`silent-launch: true`、
  没有主窗口）原来仍以 `Foreground` 注册在 Dock 里 ✓，用户要求没有主窗口就不要 Dock 图标 ✓。
  现在 `src/main.rs` 在创建应用平台前从配置读一次 `silent-launch`（`ApplicationSettings::silent_launch_before_start` ✓，
  与 `init` 同一套读法 ✓，文件缺失/损坏退回默认 false ✓），为 true 时在 macOS 上
  `with_windowing(WindowingRequest::Headless)` ✓ —— gpui-fast 的 macOS 平台在 `NSApp.run` 之前就
  `setActivationPolicy: Accessory` ✓，启动第一刻起不进 Dock ✓；从菜单栏打开主窗口时原有的
  `show_in_dock`（`Regular` + 激活）把图标带回来 ✓，关窗 `hide_from_dock` 再消掉 ✓；托盘装不上时
  即使静默启动也打开主窗口 ✓（避免无窗口无托盘）。`src/memory.rs` 的 `give_back()` 在既有
  `mi_collect(true)` 之外补上 macOS 的 `malloc_zone_pressure_relief(null, 0)` ✓（系统 malloc 区 ✓，
  后台线程 500 ms 与 3.5 s 各一次 ✓）。新增配置单元测试 ✓；四道门禁退出码都是 0 ✓：
  **827 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**；release 重建并原子安装 ✓（pid 17795 ✓，内核服务 pid 44193 未动 ✓）。
  实机（`CGEvent` 右键菜单开主窗口 ✓、辅助功能按关闭按钮 ✓）：静默启动 `lsappinfo` 为
  `UIElement` ✓（改前 `Foreground` ✓），开窗变 `Foreground` ✓、关窗回 `UIElement` ✓、进程与浮窗都在 ✓；
  全新静默基线 footprint 21 MB / RSS 82,640 KB ✓ → 开主窗口 119 MB / 134,768 KB ✓ → 关窗 t+9
  **46 MB / 126,864 KB** ✓（footprint −73 MB / −61% ✓，RSS −7,904 KB / −6% ✓）；关窗后
  `Malloc Small` 13 MB（旧构建同场景 19 MB ✓，`IOAccelerator` 18 MB ✓）；第二轮开关 44 → 119 → 49 MB ✓
  （`IOAccelerator` 21 MB ✓，已知每轮增加 ✓，`Malloc Small` 仍 13 MB ✓）。Dock 图标未目视 ✓
  （以 `lsappinfo` 类型为准 ✓）；非静默启动分支未在场复测 ✓。规划与设计分别写在
  `docs/plans/dock-icon-and-memory-relief.md` ✓、`docs/designs/dock-icon-and-memory-relief.md` ✓。
- **菜单栏测速图标改走 objc 直设、刷新与浮窗对齐、浮窗熄屏也停** ✓：用户拍板改用基准里的 C 路径 ✓ ——
  `src/tray.rs` 新增 `set_menu_bar_picture` ✓：RGBA 像素直接装进 `NSBitmapImageRep` ✓，再放进
  `NSImage`（模板图 ✓、高 22pt 等比 ✓、`ImageLeft` ✓）设到 `NSStatusItem` 的按钮上 ✓，
  跳过 `tray-icon` 的 RGBA→PNG→`NSImage::initWithData` 往返 ✓；每次更新（render → 造位图与 image →
  setImage → 同步 tray-icon 的点击子视图帧 ✓）都在一层 `objc2::rc::autoreleasepool` 里 ✓，
  `restore_the_icon` 的纯图标也走同一助手并套池 ✓；失败返回带原因信息 ✓，同一原因只写一行
  `[tray]` 警告 ✓，第一次画上写一行 `[tray] 菜单栏测速图标已画上（objc 直设 NSImage）` ✓。
  刷新节奏对齐浮窗 ✓：`core_stats::carry` 在每个「状态真的变了」的样本上并排调用
  `floating_window::paint_the_numbers` 与 `tray::paint_the_speed` ✓，删掉 `SPEED_INTERVAL`、
  `TrayTarget.last_paint` 与时间门 ✓，`needs_painting` 只看两行是否变了 ✓（与浮窗同规则 ✓）；
  `cx.refresh_windows()` 仍按原 `repaint_interval` ✓。浮窗的熄屏门保留 ✓，补上状态翻转日志 ✓：
  `[float] 屏幕关着，浮窗先不画` / `[float] 屏幕亮了，浮窗接着画` ✓（开窗时先记当前状态不误报 ✓）。
  测试改为不依赖时间的 4 条断言 ✓；四道门禁退出码都是 0 ✓：**826 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**；
  release 重建并原子安装 ✓（pid 13858 ✓，启动日志确认首次画上 ✓，浮窗 `layer=21 128x46` ✓，
  内核服务 pid 44193 未动 ✓）；同一实现的上一实例（pid 11810）在 55 次每秒变化流量的更新里
  进程占用 24→25 MB 平线 ✓（每次一层池生效 ✓）；
  菜单栏数字与熄屏翻转未实测（本机没有截屏权限 ✓，熄屏需先征得同意 ✓）。规划与设计分别写在
  `docs/plans/menu-bar-objc-image.md` ✓、`docs/designs/menu-bar-objc-image.md` ✓。
- **直接用 objc 设 NSStatusItem 图片的基准（CPU / GPU / 内存 / 能耗）**（临时基准已删，不改代码 ✓）：
  三路对照（现状 `tray-icon` ✓、objc+PNG ✓、objc+原始 RGBA 经 `NSBitmapImageRep` ✓）。CPU：同步调用本身
  **1.75 / 1.45 / 0.92 ms** ✓，加 AppKit 延后重绘后总计 **8.1 / 7.9 / 6.8 ms** ✓（4 样本均值 ✓，约 6 ms
  是 AppKit 自己的重排重画 ✓）；GPU：同一条 NSImage→NSStatusBarButton→CA→WindowServer 链 ✓，
  应用侧 IOAccelerator 映射都约 1 MB ✓，系统级 ioreg 利用率无路径差异 ✓；内存：稳态都约 10 MB ✓，
  A/B 不涨 ✓，C 在手动 runloop 基准里线性 +34 KB/次 ✓、每次套 `autoreleasepool` 后 100 次只 +0.28 MB ✓；
  能耗（RUSAGE_INFO_V6 `ri_energy_nj` ✓，V4 的 `ri_billed_energy` 在普通进程恒 0 ✓）：每次约 **1.5–3.2 mJ** ✓，
  差异被 P/E 核调度噪声盖住 ✓。`tray-icon` 虽公开 `ns_status_item()` ✓，但点击子视图尺寸靠私有
  `update_dimensions()` 跟着按钮走 ✓，结论**不替换** ✓。详见 `docs/plans/menu-bar-icon-objc-bench.md` ✓。
- **浮窗的速度与菜单栏用同一个门槛** ✓：低于 1 KB/s 时菜单栏写 `0B` ✓，浮窗原来显示 `340 B/s` ✓ ——
  两边不一致 ✓。现在门槛只在 `features::core_stats` 一处定义（`SHOWN_RATE_FLOOR = 1024` 与
  `shown_rate()` ✓），菜单栏的 `compact()` 与浮窗（macOS 的 `rate_label` ✓、其他系统的 `speed_text` ✓）
  都过它 ✓：低于 1024 B/s 浮窗也写 `0 B/s` ✓，1024 起照旧（`1.0 KB/s` ✓、菜单栏 `1.0K` ✓）。
  写法、布局、菜单栏每秒刷新、面板与主窗口里的精确字节都不动 ✓；浮窗 `mac::paint` 在标签不变时早退 ✓，
  空闲时也少重写图层 ✓。新增 3 条边界测试 ✓；四道门禁退出码都是 0 ✓：**827 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**；
  release 重建并原子安装 ✓（pid 99820 ✓，静默常驻 26 MB ✓，浮窗 `layer=21 128x46` ✓，内核服务进程未动 ✓）；
  浮窗上那两行字没有目视（本机没有截屏权限 ✓）。
  **关于「菜单栏改用 SVG 生成图片」的评估**（用户提问 ✓，不改代码 ✓）：当前 `render()` 用 `tiny-skia`
  直接把字形轮廓栅格化成 RGBA ✓，实测一次 **0.096 ms** ✓（dev 优化构建 ✓，300 次平均 ✓，临时计时测试已删 ✓）；
  之前量过换一次状态栏图片本身约 **8.3 ms** ✓（空缓冲也算 ✓），大头在 AppKit 重排重绘与 `tray-icon` 的
  RGBA→PNG→`NSImage` 往返 ✓。`tray-icon 0.26` 在 macOS 只收 `Icon::from_rgba` ✓（`from_path` 是 Windows
  专用 ✓），SVG 交不进去 ✓；改成 SVG 要新增一个栅格化 crate ✓、最后仍变回 RGBA ✓，那 8.3 ms 一分不少 ✓，
  只会更慢、依赖更重 ✓。唯一有效的杠杆仍是减少更新次数 ✓（熄屏不画 ✓、文字没变不画 ✓、1 KB/s 以下不画 ✓）。
  规划 `docs/plans/floating-window-speed-floor.md` ✓、设计 `docs/designs/floating-window-speed-floor.md` ✓。
- **开着菜单栏测速与浮窗时的内存复查** ✓：在 release 构建（1.0.0）上把三种状态量了一遍 ✓ —— 两个开关都关、
  没有主窗口 25 MB ✓；两个开关都开、没有主窗口（带持续流量、亮屏 10 分钟）**28–33 MB，不单调上涨** ✓，
  IOAccelerator 11–15 MB 恒定 ✓，逐秒重画路径不泄漏 ✓（开关本身只多 4–8 MB ✓）。主窗口开过（1536×1103 /
  1409 @2x）是 **145–235 MB** ✓，其中 IOSurface 66–100 MB 是 Metal 层 3 个 drawable（每个约 27–34 MB）✓；
  **关窗后不回落** ✓：单次约 60–67 MB ✓（IOAccelerator 约 20 MB、Malloc Small 19 MB ✓），反复开关时
  IOAccelerator 每轮涨约 5 MB ✓（20→25→30→36 ✓，在 Metal 驱动私有共享堆里 ✓），8 轮后残留 55–60 MB
  左右 ✓（上一版跑了 15 小时的进程是 131 MB ✓，日志里 `Accessibility activated` 4 次对应主窗口被打开过 ✓）。
  归因实验：反复开关 GPUI 的**小面板**（与本应用页面无关）也落约 10 MB、每轮约 +1 MB ✓，指向 gpui-fast 的
  进程级缓存与 GPU 堆 ✓；已排除动态纹理 ✓、实例缓冲池 ✓、profiler 的 4 MB 有界环 ✓、挂窗的
  `bounds_observer` 订阅 ✓（不持窗口 ✓）、`leaks` 只报零星 AppKit/字体小对象 ✓、`Malloc Small` 跨轮稳定
  ✓。gpui-fast 没有释放窗口 GPU 堆的公开接口 ✓（没有 `hide_window` 也没有清缓存 API ✓），0.1.22→0.1.23
  的差异里 `metal_atlas` / `metal_renderer` / `tile_cache` / `window.rs` 都没有相应改动 ✓；不改依赖、
  不关窗即重启进程的前提下，应用层无法把这块还回去 ✓。
  **程序这边做的**：`src/main.rs` 启动期不再读图标集 ✓ —— 原来启动读一次、开主窗口再读一次 ✓，静默常驻
  则一直持有一份只有图标选择器用的 309 KB JSON 解析结果 ✓；现在只在 `tray::open_main_window_and` 开窗时
  读 ✓、关窗由 `forget_window_caches` 清空 ✓（菜单栏图标、浮窗、面板都不读它 ✓）。静默常驻实测：改动前
  8 秒 31 MB / 38 秒 26 MB / 60 秒流量后 27 MB ✓，改动后 8 秒 26 MB / 38 秒 25 MB / 45 秒流量后 27 MB
  （Malloc Small 8.0–8.3 MB ✓）—— 量级一致、略低 ✓，确定的收益是启动不再解析两遍 ✓。**没有降刷新率** ✓
  （菜单栏测速与浮窗仍是每秒 ✓）。验收里「关窗后回落到 40 MB 以内」与「反复开关不累积」**未达成** ✓，
  原因在框架 ✓（`docs/plans/menu-bar-speed-floating-memory.md` 有完整实测与归因 ✓）；1.0.0 下只复测了后台
  基线 ✓，开窗残留没有在 1.0.0 下重新量 ✓；诊断用临时补丁已全部回滚 ✓。
  四道门禁退出码都是 0 ✓：**824 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**；规划与设计分别写在
  `docs/plans/menu-bar-speed-floating-memory.md` ✓、`docs/designs/menu-bar-speed-floating-memory.md` ✓，
  `docs/architecture.md` 的 `features/icons` 一条补了读取时机 ✓。
- **GPUI Kit 升到 1.0.0** ✓：2026-12-14 发布的第一个稳定版 ✓（此后 1.x 不再破坏 Kit 自己的公开 API ✓）。
  `Cargo.toml` 两处 `gpui-kit = "1.0.0"` ✓，特性列表不变 ✓（仍只用 GPUI Fast ✓，不开默认的 `gpui-pre` ✓）；
  gpui-kit / gpui-base / gpui-component / gpui-component-macros / gpui-kit-assets 1.0.0 ✓，底层 GPUI Fast
  0.1.22 → 0.1.23 ✓（原理由 ADR 0041 ✓）。1.0 的默认后端改成官方 GPUI 0.3.0 ✓（`gpui-pre` 特性名保留 ✓），
  项目不开它 ✓，`cargo tree -i gpui-pre` 找不到 ✓、`cargo tree -i gpui` 无输出 ✓（锁文件里有它的解析
  条目 ✓）；`cargo tree -i gpui-kit` 与 `-i gpui-component` 各只有一份 1.0.0 ✓。**破坏性改动逐条核对**：
  `IconName` 变 `#[non_exhaustive]` ✓、`Colorize::mix` 权重修正 ✓、`Sheet::title` 要 `'static` ✓、
  GPUI Shell `set_props` 回滚 ✓ —— 项目都没用到 ✓；**业务代码一行未改** ✓。
  只改了一处构建脚本：1.0.0 的 `gpui-fast` 特性不再打开 `windows-manifest-provided-by-host` ✓，只用
  GPUI Fast 的构建由 GPUI Fast 自己嵌 Windows 清单 ✓（与项目原来那份逐字节一致 ✓，已 diff ✓），所以
  `build.rs` 不再嵌清单 ✓、`src/icon/windows/app.manifest.xml` 删除 ✓ —— 两边都嵌会在 Windows 链接时
  报重复 MANIFEST 资源 ✓。行为变化（只读/禁用输入框清撤销历史 ✓、单行输入框粘多行折成空格 ✓、键盘移焦
  只滚到露出焦点 ✓、`SidebarMenu::children` 改追加 ✓、TextView 行内图片贴基线 ✓）：`src/ui/sidebar.rs`
  的 `children` 每个菜单项只调一次 ✓，其余不改代码 ✓。
  四道门禁退出码都是 0 ✓：**824 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**；`scripts/build-macos-app.sh` 产出
  `dist/ClashHub.app` 与 dmg ✓，原子安装后日志写出「程序启动（版本 0.4.0）」✓、浮窗正常（`layer=21 128x46` ✓）、
  内核服务进程没动 ✓（pid 44193 ✓）。**未验证**：Windows 构建（本机不能交叉编译 ✓，等 CI 五个平台 ✓）、
  页面目视与面板开合（本机没有截屏/辅助功能权限 ✓）。
  规划 `docs/plans/gpui-kit-1-0.md` ✓、设计 `docs/designs/gpui-kit-1-0.md` ✓、ADR 0048 ✓、
  `docs/technology/stack.md` 已更新 ✓。
- **导入导出策略带上 DNS 分流** ✓：策略文件原来只带出口分组 ✓、策略组 ✓、路由规则 ✓ 和 geo 读取方式 ✓ ——
  可分流落地的另一半在 Mihomo 配置的 `dns` 段里 ✓：`nameserver-policy` 按 `geosite:` 集合决定问哪台 DNS ✓、
  `fallback-filter` 用 `geosite:` / `geoip:` 判定 ✓、`fake-ip-filter` 也用 `geosite:` ✓。别人导入这份策略后
  规则跟着走了 ✓、DNS 没跟着走 ✓，同一份策略在两台机器上结果不同 ✓。现在文件里多一段 `dns:` ✓，
  内容是整个 `dns` 段 ✓ **去掉** `proxy-server-nameserver` 与 `proxy-server-nameserver-policy` ✓ ——
  这两条是程序从节点生成的 ✓（后者拿节点的 `server` 域名当 key ✓，见 `runtime_config::generate_policy` ✓），
  写进文件就是把节点的服务器地址送出去 ✓；两个方向都挡 ✓：导出时剔除 ✓，导入时手写的文件里带这两条也剔除 ✓。
  `GeoSettings` 顺手补上 `geosite-matcher` ✓（`GEOSITE` 规则拿它匹配 ✓，同属「用 geo 的设置」✓）。
  导入确认对话框在 geo 之后多一个「DNS 分流」分组 ✓，按 `dns` 的顶层 key 逐条选「当前 / 配置里的」✓，
  默认「当前」✓；只有选「配置里的」才写回 Mihomo 配置并重生成 `runtime.yaml` ✓（整棵子树写回 ✓，
  映射和列表都能写 ✓）。**应用已保存的预设仍然不动 DNS 与 geo** ✓ —— 和改动前的 geo 行为一致 ✓。
  **代价**：整段搬会把 `dns.listen` ✓、`fake-ip-range` ✓、缓存条数这类本机项也带出来 ✓，
  逐条选「当前」即可跳过 ✓；`respect-rules` 依赖不导出的 `proxy-server-nameserver` ✓，
  导入方沿用自己的那条 ✓，两边不一致时行为可能不同 ✓（对话框里有说明 ✓）；用户把手写节点域名塞进
  `nameserver-policy` 的话仍会带出去 ✓ —— 程序生成的条目只进 `runtime.yaml` ✓，不被读回设置 ✓，
  这条边界记在设计文档里 ✓。文件里没有的 DNS 项不产生那一行选择 ✓（不然「配置里的」等于把本机这项清掉 ✓）。
  内置的「默认策略」导出**不带** `dns:` ✓ —— 它是程序自己的默认 ✓，对方本来就按默认走 ✓；
  要分享现在这套分流就「保存当前配置」再导出 ✓（保存会连 DNS 一起捕获 ✓）。
  旧版本没有 `dns` 这个字段 ✓，`PolicyConfig` 也没有 `deny_unknown_fields` ✓，读到这一段会忽略 ✓、
  回写时丢掉 ✓，属可接受降级 ✓。
  规划 `docs/plans/policy-dns-export.md` ✓、设计 `docs/designs/policy-dns-export.md` ✓。
  四道门禁（`fmt` ✓ / `check` ✓ / `test` ✓ / `clippy` ✓）退出码都是 0 ✓：**817 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**
  （改动前是 811 ✓；本轮新增 7 条 ✓，删掉 1 条被 `settings_yaml` 取代的 ✓）。
  界面路径（导入 → 确认 → 写回 `runtime.yaml`）当时没有在真机上手动点过 ✓ —— 不去动正在跑的内核与配置 ✓；
  2026-12-15 在 Windows 真机（debug 构建 + 隔离数据目录 `.tools/probe-appdata`，真实屏幕 200% 缩放，
  release 实例与托管内核未动 ✓）补验 ✓：分流策略 → 策略视图 → 策略管理 → 导入 → 读取文件 → 确认界面
  「DNS 分流：每一项保留哪一边」分组（fake-ip 名单 / take-ip 名单 / 哪些答案改用 fallback /
  按域名或集合指定 DNS，每行「当前 / 配置里的」默认「当前」✓）→ 点 fake-ip 名单的「配置里的」选中态切换 ✓ →
  「继续导入」生成预设 `import-dns-20261215-151643`（标签「设置与现在不同」✓、提示「已存入策略管理，还没有生效」✓），
  预设文件与 `runtime.yaml` 的 `dns.fake-ip-filter` 均为所选的 `[geosite:gfw]` ✓，未改选的 `nameserver-policy`
  保持本机 3 项 ✓。
- **加了一个介绍站，每次发版自动发布** ✓：`website/` 用官方的 nuxt-ui-docs 模板 ✓（MIT ✓），中文 ✓，
  一个页面一个 Markdown ✓；`.github/workflows/docs.yml` 在 `v*` tag ✓ 与手动触发 ✓ 时构建成静态文件 ✓
  并发到 GitHub Pages ✓ —— 只保留最新一份 ✓，地址固定 ✓。程序那边一行代码都没动 ✓。
  截图只从**隔离的数据目录**出 ✓：假订阅（本地一个小服务发的 YAML ✓）、假节点（全指向本地几个小代理 ✓，
  毫秒数是真的量出来的 ✓，所以颜色有层次 ✓）、假出口报告（`203.0.113.7` ✓，文档保留段 ✓）。
  为此撞到一个真的坑 ✓：程序的本地控制器是**固定名字**的命名管道 ✓（ADR 0036 ✓），
  副本一旦把 `runtime.yaml` 里的管道写回去 ✓ 就连上了**本机正在跑的那个内核** ✓ —— 节点页会显示真实节点 ✓
  （本轮真的出现过一次 ✓，从状态栏突然有内核数据看出来 ✓）。现在的做法是：副本不启自己的内核 ✓、
  改用 `external-controller` ✓，每次改完订阅再把管道那行去掉 ✓（补丁脚本幂等 ✓）；
  本地代理顺手掐掉 `ipok.io` ✓，出口报告也一样只可能是假的那一份 ✓。
  **代价与没做到的** ✓：策略视图 ✓、测试 ✓、菜单栏面板 ✓ 三页没有截图 ✓ —— 策略视图那个页签在自动化点击下切不过去 ✓、
  测试页会把真实出口地址读出来 ✓、面板要在托盘里点 ✓；订阅卡片的名称由链接的文件名推出来 ✓，
  截图里是 `a.yaml` ✓ 与 `b.yaml` ✓。
  技术栈登记在 `docs/technology/stack.md` ✓（Node 固定 22 ✓，依赖由 `pnpm-lock.yaml` 锁死 ✓，
  CI 用 `--frozen-lockfile` ✓），取舍记在 `docs/decisions/0047-github-pages-site.md` ✓。
  **需要手动做一次**：仓库 Settings → Pages → Source 选 **GitHub Actions** ✓，否则工作流失败在 `configure-pages` ✓。
  四道门禁（`fmt` ✓ / `check` ✓ / `test` ✓ / `clippy` ✓）退出码都是 0 ✓：**811 通过 ✓ / 0 失败 ✓ / 2 忽略 ✓**；
  Rust 侧没有改动 ✓，结果与改动前一致 ✓。发布工作流本身**没有在 GitHub 上跑过** ✓（本轮只在本机生成与预览 ✓）。
  CI 用的是 Node 22 ✓，本机是 26 ✓：另跑了一次 Node 22.24.0 ✓，装 `better-sqlite3` 并真的建了表 ✓ ——
  两个版本都有预编译包 ✓，不会退化成现编 ✓（**整条 22 下的构建没有跑** ✓，只验了那个原生模块 ✓）。
- **策略视图不再把「内核还没回答」显示成「0 个节点」** ✓：图上的节点列画的是「每个分组现在指向哪个节点」✓，
  数据来自进页面时向内核 `/proxies` 的那一问 ✓。内核重载配置的那几秒不会回答 ✓，第一问落空时原来：
  节点列不画 ✓、汇总行写「0 个节点」✓ —— 读起来像这套策略里根本没有节点 ✓。真机上就是这样迷惑过一回 ✓
  （刚重启程序那几分钟显示 0 个 ✓，跑了一阵又变回 24 个 ✓，同一份构建 ✓）。现在：汇总行不出现节点那一项 ✓，
  下面那句说明「还不知道内核把每个分组指向哪个节点，所以图上没有节点一列」✓；失败会隔 1.5 秒再问一次 ✓
  （`SELECTION_ATTEMPTS = 2` ✓、`SELECTION_RETRY_DELAY` ✓），有答复就用答复 ✓；两次都没答复时保留上一次的答复 ✓，
  不清空 ✓。测试：汇总行在未知时不数节点 ✓、已知时数 ✓；那句话在未知时说「还不知道内核」✓、已知时仍是原来那句 ✓。
  两次失败这条分支**没有在真机上验证** ✓ —— 要复现得让内核不回答 ✓（动外部控制器会牵连你正在用的配置 ✓）。

- **导出的配置不再带节点** ✓：导出原来把「手工挑的节点」✓ 和「策略组里的单个节点」✓ 一起写进文件 ✓ ——
  节点名是机场起的 ✓、节点 id 里带着订阅 id ✓，等于把用户买了哪家机场写进一份准备贴到 GitHub 的文件里 ✓。
  现在两条导出路径（当前配置 ✓、保存着的方案 ✓）写文件之前都过一遍 `PolicyConfig::sharable()` ✓：
  出口分组的 `nodes` 清空 ✓、`source: node` 的成员去掉 ✓、`default_selected` 指的是节点时去掉 ✓
  （指的是出口分组时留着 ✓，那个名字文件里本来就有 ✓）。留下的是分流本身 ✓：路由规则 ✓、规则集 ✓、
  策略组的类型与参数 ✓、出口分组的条件与组合方式 ✓、geo 设置 ✓ —— 对方的节点由条件匹配 ✓，
  策略照样跑得起来 ✓。导出对话框的提示改成明说「节点不会写进去」✓。
  **代价**：导出不再能当本机备份用 ✓（手工挑的节点不写进文件 ✓）；本机备份走「保存当前配置」✓，
  那一份存在 `policies/` 里、带节点 ✓，因为它只打算回到这台机器 ✓。导入照旧认带节点成员的文件 ✓
  （老版本导出的 ✓、别人手写的 ✓），先按 id 找 ✓、再按名字找 ✓。
  测试：分享出去的文件里没有节点名也没有节点 id ✓、出口分组只剩条件 ✓、策略组只剩分组成员 ✓、
  手工挑的节点与指向节点的默认选中被去掉 ✓、默认选中指的是出口分组时保留 ✓、本机预设仍然带节点名 ✓。

- **策略视图页能直接把一套策略交给别人** ✓：原来「策略管理」里能导出成一个 YAML ✓，但导出来之后
  还得自己找地方贴 ✓。现在「策略视图」页签的右上角、「策略管理」旁边多一个「策略分享」✓，
  点了在系统浏览器里打开本仓库的「策略分享」issue 模板 ✓（`issues/new?template=policy_share.yml` ✓）。
  仓库名取「关于」页同一个配置 ✓（`update-repository` ✓，默认 `bugdebut/clashhub` ✓），不写死 ✓ ——
  换仓库时按钮跟着走 ✓。模板要的就是「导出」写出来的那份 YAML ✓：现在它连节点都不带 ✓
  （见上一条 ✓），剩下的只有规则 ✓、分组 ✓、geo 设置 ✓；分组条件里可能还带着机场的字样 ✓，
  所以模板开头仍然明说「贴之前过一遍」✓。
  按钮只负责打开网页 ✓：导出 ✓、检查 ✓、提交 ✓ 都在浏览器里 ✓，程序不读用户的策略 ✓、
  不替用户发任何东西 ✓。
  按钮一加，真机上的问题露出来了 ✓：那行说明原本一行写到底 ✓，多一个按钮就被挤出窗口 ✓
  （截图里只剩半个「策略」✓）—— 现在说明占剩下的宽度 ✓、写不下就换行 ✓，按钮不让位 ✓（`flex_1` + `min_w_0` ✓，
  按钮那侧 `flex_shrink_0` ✓）。测试：地址是 `<仓库>/issues/new?template=policy_share.yml` ✓（仓库名两侧的
  空白不进地址 ✓）；点「策略视图」页签之后按钮在页面上 ✓、其余三个页签上没有它 ✓。真机上**没有点下去** ✓ —— 点了会弹出
  真的浏览器 ✓，这一步未验证 ✓。

- **许可证改成 AGPL v3** ✓：仓库原来没有 `LICENSE` ✓，`Cargo.toml` 也没有 `license` 字段 ✓ ——
  别人想用 ✓、想改 ✓、想分发 ✓ 等于没有许可 ✓。现在 `LICENSE` 是 FSF 的 AGPL v3 原文 ✓
  （34 KB ✓，逐字取自 SPDX 的 `AGPL-3.0-only` 文本 ✓，不手抄 ✓），`Cargo.toml` 写
  `license = "AGPL-3.0-only"` ✓。选它而不是 MIT：这是个桌面客户端 ✓，但改一改放到服务器上当面板
  也能跑 ✓，AGPL 比 GPL 多出来的那一条正好管这个 ✓；固定 v3 ✓ 不写 `or-later` ✓，免得将来 v4
  自动套上 ✓。取舍与边界记在 `docs/decisions/0046-agpl-3-license.md` ✓；**依赖没有逐条审计** ✓，
  这一点在决定里写明了 ✓，不是法律意见 ✓。

- **README 换成中文，issue 模板补齐** ✓：原来的 README 是一份英文功能长文 ✓，没有图标 ✓ ——
  第一次来的人得读到最后才知道这东西要什么 ✓。现在开头是图标 ✓、四个徽章 ✓（许可证 ✓ / 平台 ✓ /
  内核 ✓ / 最新版本 ✓）、一句话定位 ✓，接着是「省掉哪些事」✓、三平台下载与安装 ✓、第一次打开的
  四步 ✓、每个页面干什么 ✓、数据目录在哪 ✓、遇到问题往哪报 ✓、自己怎么编译 ✓、文档索引 ✓。
  旧长文没有丢 ✓，全文搬到 `docs/features-detail.md` ✓。`.github/ISSUE_TEMPLATE/` 新增三种表单 ✓：
  BUG 反馈 ✓（版本 ✓ / 系统与架构 ✓ / 内核版本 ✓ / 复现步骤 ✓ / 期望 ✓ / 实际 ✓ / 日志 ✓）、
  功能建议 ✓（先问要解决什么问题 ✓、和哪个页面有关 ✓）、策略分享 ✓（导出的 YAML ✓、依赖什么 ✓、
  来源 ✓、三条提交前确认 ✓）；三种都要求先删掉订阅与密钥 ✓。`config.yml` 关掉空白 issue ✓，
  并给文档与提交规范两个入口 ✓。README 里的安装方式照 `scripts/build-*.{sh,ps1}` 的实际产物写 ✓
  （Linux 是 tarball 里的 `clashhub/` ✓，仓库里的 `install-linux.sh` 是源码编译后用的 ✓）。

- **连接页能一键断开全部连接** ✓：原来只能右键一条一条断 ✓（`DELETE /connections/{id}` ✓），
  想让流量重新过一遍规则就得点到手软 ✓，或者重启内核 ✓（内核停一下 ✓，TUN 和系统代理跟着抖 ✓）。
  先看内核自己有没有更好的办法 ✓：`hub/route/connections.go` 除了单条还有 `DELETE /connections` ✓
  （`r.Delete("/", closeAllConnections)` ✓，`v1.19.35` 与 `Alpha` 一致 ✓），
  内核在内部遍历自己的 tracker 表逐个 `Close()` ✓，再回 204 ✓。于是程序走这条批量接口 ✓：
  一次请求 ✓、不用带 id ✓、不依赖界面上的列表 ✓ —— 连「上一份快照之后、点击之前」新开的连接也一起关掉 ✓，
  逐条删会漏掉那一条 ✓。内核的路由是 chi 的 `Mount` ✓，`/connections` 与 `/connections/` 都注册了 ✓，
  所以 `DELETE /connections` 不带尾斜杠直达 ✓、不会 301 ✓。
  按钮放在「活动连接」页的搜索框旁边 ✓（那一页的连接才是它能断的 ✓，「已关闭连接」页不显示 ✓），
  内核没连上时禁用 ✓，等内核回答时也禁用 ✓（防连点 ✓）。**执行之后页面不显示任何提示语** ✓：
  行没了就是结果 ✓，内核拒绝了只写进日志 ✓。
  **说清边界**：断开只对之后**重新建立**的连接生效 ✓，不重连的程序不会换策略 ✓。
  测试：请求行是 `DELETE /connections`（不带 id ✓）、带 Bearer ✓、没有请求体 ✓、204 算成功 ✓；
  500 报错且带「全部连接」与内核的答复 ✓；界面三条 ✓ —— 无内核时按钮禁用 ✓、内核在线时可用 ✓、
  「已关闭连接」页没有这个按钮 ✓。

- **策略切换时可以顺手断开全部连接** ✓：已经在用的连接不会自己换路 ✓ —— 在分流策略页把某个组换到别的成员 ✓，
  原来那些连接还走旧成员 ✓，要等它们自己结束才轮到新成员 ✓。程序配置 → 应用里新增「策略切换时断开全部连接」开关 ✓
  （`close-connections-on-policy-change` ✓，默认关 ✓）：打开之后 ✓，手动切换策略组成员成功时 ✓，
  在同一个后台流程里叫内核断开全部连接 ✓（`DELETE /connections` ✓，与连接页那个按钮同一条路 ✓），
  之后新建的连接按新成员匹配 ✓。开关只挂在**手动切换成员**这一条路上 ✓ —— 换预设 ✓、改策略定义 ✓、
  订阅更新 ✓ 都不触发它 ✓，那些路径本来就会重载配置 ✓。测试：默认值是关 ✓；程序配置页画出了这个开关 ✓。
  真机上「切换后确实断开」这一步**没有验证** ✓ —— 要验证得在真机上换一次策略 ✓，会把用户的连接断掉 ✓。

- **主窗口在系统里有了名字** ✓：枚举窗口时主窗口的标题是空的 ✓（`title=` ✓），
  而窗口标题就是任务栏 ✓、窗口切换器 ✓、读屏软件 ✓ 称呼这个窗口的东西 ✓ —— 为空它们就没名字 ✓。
  原因是 `src/tray.rs` 的 `window_options` 只设了图标 ✓、位置 ✓、最小尺寸 ✓，其余走默认值 ✓，
  而默认的 `TitlebarOptions { title: None }` 就是没有标题 ✓（旁边的流量浮窗早就设了 ✓，主窗口漏了 ✓）。
  现在主窗口的标题是 `ClashHub` ✓，界面上的外观不动 ✓。

- **程序自身的升级现在能装了** ✓：关于页的「检查更新」原来只到「告诉你有新版本」为止 ✓（拿到 tag ✓，
  给一个 releases 网页链接 ✓），而且默认配置指向的仓库 `clashhub/clashhub` ✓ **在 GitHub 上不存在** ✓
  （`GET /repos/clashhub/clashhub` → 404 ✓），所以连「有新版本」都说不出 ✓ —— 本机 12:29 点一次 ✓，
  页面显示「没查到新版本（可能没有网，或仓库里还没有发布）」✓，与网络无关 ✓。现在：默认仓库改成
  `bugdebut/clashhub` ✓（实际发布的地方 ✓，仍可由 `update-repository` 改到别的仓库 ✓）；检查时读整个
  release ✓（含资产清单 ✓）；按「系统 + 架构 + 扩展名」挑本平台的文件 ✓（`ClashHub-<版本>-windows-<架构>.zip` ✓、
  `ClashHub-<版本>-macos-<架构>.dmg` ✓，`aarch64`/`arm64` 视为同一个 ✓）；下载到数据目录的 `updates/` ✓
  （先写 `<名字>.part` ✓，下完才改成正式名字 ✓，断在中途的半个文件不会被当成安装包 ✓）；
  用发布页给的 SHA-256 `digest` 对一遍 ✓（`ring` ✓，已随 rustls 在树里 ✓，不多编译一份 ✓），
  对不上就删掉并说清楚 ✓；**没有 digest 的版本明说「没有校验和可对」✓，不谎称校验过** ✓。
  Windows 上换掉自己再重启 ✓：运行中的 exe 先改名成 `.old` ✓（Windows 允许改名 ✓、不允许删除 ✓），
  新的顶上 ✓，第二步失败就把 `.old` 改回来 ✓，`.old` 留到下次启动再删 ✓；macOS 上下 dmg 并打开镜像 ✓，
  让用户拖进「应用程序」✓ —— 原地换 bundle 会破坏签名 ✓，所以不做 ✓；发行包里 macOS 那份还是应用包的 zip 时 ✓，
  不当镜像打开 ✓（原来会去 `open` 一个 zip ✓），而是说清楚「不能自己装，请到发行页下载后手动放进「应用程序」」✓；
  没有本平台文件的版本说清原因 ✓
  并给发行页 ✓。关于页的按钮从「检查更新」扩到「检查更新 ✓ / 下载并安装 <版本> ✓ / 去看 ✓」，
  下载过程中写「下载中 x / y MB ✓」「校验下载的文件… ✓」「安装中… ✓」。
  测试：挑资产 ✓（用 v0.3.1 真实资产名 ✓）、digest 对/不对/没有 ✓、从 zip 里取 `ClashHub.exe` ✓、
  换名 ✓、换名失败回滚 ✓、清理 `.old` ✓。

- **macOS 的发布产物改成 dmg** ✓：`scripts/build-macos-app.sh` 在 ad-hoc 签名之后打
  `dist/ClashHub-<版本>-macos-<架构>.dmg` ✓（里面是 `ClashHub.app` 和指向 `/Applications` 的软链接 ✓，
  拖一下就能装 ✓；先签名后打镜像 ✓，因为签名覆盖的是 bundle 而不是镜像 ✓）；
  `.github/workflows/build.yml` 的 macos 作业改成上传 dmg ✓（artifact 里同时留 `.app` ✓，方便排查 ✓），
  发布说明同步改成 dmg ✓，不再发 zip ✓。**本机是 Windows ✓，`hdiutil` 跑不了 ✓，
  这条只做到 `bash -n` 语法检查 ✓ 与参数逐条核对 ✓，镜像能不能挂载、CI 能不能出 dmg 都**没验证** ✓。

- **内核更新在真机上跑通了** ✓：本机（Windows ✓、TUN 开着 ✓、内核由服务以 SYSTEM 跑着 ✓）从
  `v1.19.34` 更到 `v1.19.35` ✓ —— `before: Ok("v1.19.34"), running=true` ✓ →
  `installed v1.19.35 (stopped_core=true)` ✓ → `running again: true` ✓ → `after: v1.19.35` ✓，
  **全程没有 `os error 32`** ✓。落盘证据：`mihomo.exe` 从 61136384 字节 ✓（SHA256 `7916F0E5…` ✓）
  换成 61185024 字节 ✓（SHA256 `0D406BCC…` ✓），时间 11:20:55 ✓；内核以新 PID 7576 起来 ✓，
  目录里不留 `mihomo.download` ✓、`mihomo.new` ✓。这条验证做成了手动测试 ✓
  `a_real_update_on_this_machine` ✓（`#[ignore]` ✓，`cargo test a_real_update_on_this_machine -- --ignored --nocapture` ✓），
  它会下载一个 Release 并把本机内核停一下 ✓，所以不进 `cargo test` ✓。
- **内核在跑的时候也能更新内核了** ✓：原来更新是把新内核直接写进 `core/mihomo.exe` ✓，
  Windows 不让写正在运行的映像文件 ✓（`ERROR_SHARING_VIOLATION` ✓，界面上就是 `os error 32` ✓），
  于是内核一跑起来更新就必然失败 ✓。现在压缩包下到 `core/mihomo.download` ✓、解到 `core/mihomo.new` ✓，
  整份写好才一次 `rename` 换到 `mihomo.exe` ✓ —— 换名是同目录里的事 ✓，要么换成新的 ✓、要么原来的一动不动 ✓，
  不会留下半个内核 ✓。换名前先停内核 ✓：内核服务跑着的交给服务停 ✓（与内核管理页同一条规则 ✓），
  否则停 PID 记录里那个 ✓（都等到进程真的不在了 ✓）；只要为换文件停过内核 ✓，装完不论成败都照原来的方式起回来 ✓（TUN 开着仍由服务起 ✓），
  新版本当场生效 ✓、安装失败也不至于把用户的连接一起弄断 ✓。文件被别的东西占着 ✓（杀毒软件 ✓、
  `mihomo -v` 的版本检查 ✓）时 200ms 一次重试 ✓、最多 20 秒 ✓，超时后报「内核文件被占用」并带上文件名与原始错误 ✓，
  不再只有一句 `os error 32` ✓。测试：坏压缩包不碰已装内核 ✓、好压缩包换掉且不留暂存文件 ✓、
  Windows 上占着的文件在进程结束后换成新的 ✓、一直占着时按给定时长报错 ✓（`cargo test core_manager` ✓，37 条 ✓）。

- 版本号改成 **0.4.0** ✓：只改 `Cargo.toml` 一处 ✓（关于页 ✓、启动日志 ✓、检查更新 ✓ 都读它 ✓），
  `Cargo.lock` 编译时跟上 ✓，打包脚本从那儿读 ✓。

- **CI 的门禁扩到五个平台** ✓：`macos-latest` ✓、`macos-26` ✓、`macos-15` ✓、`windows-latest` ✓、
  `windows-11-arm` ✓。`scripts/check.ps1` 因此按主机架构选 MSVC 环境 ✓（x64 用 `vcvars64.bat` ✓、
  组件 `VC.Tools.x86.x64` ✓；ARM64 用 `vcvarsarm64.bat` ✓、组件 `VC.Tools.ARM64` ✓），缓存键带上
  镜像名 ✓（原来三个 macOS 作业会互相覆盖缓存 ✓）。作业名仍是 `${{ matrix.os }} · fmt · check · test · clippy` ✓。
  **五个作业全绿** ✓（运行 `49192138059` ✓）：三套 macOS 各 787 条测试 ✓、两套 Windows 各 777 条 ✓
  （差的 10 条只在 macOS 编 ✓），`windows-11-arm` 上工具链是 `stable-aarch64-pc-windows-msvc` ✓。
  不过 `check.ps1` 新加的 ARM64 分支这次**没被走到** ✓（runner 上链接器已在 `PATH` ✓，脚本直接放行 ✓），
  那条路还没实跑 ✓。

- **0.3.1 的 CI 结果记下了** ✓：**Windows 那道过了** ✓（运行 `49136338247` ✓，15 分钟 ✓）——
  这正是 0.3.1 要修的那道 ✓；**macOS 那道没跑起来** ✗：注解原文是
  `The job was not acquired by Runner of type hosted even after multiple attempts` ✓，
  GitHub 的 macOS 托管机没有容量 ✓，停在排队上被取消 ✓，不是代码问题 ✓；重跑了一次 ✓，
  **又被同样地取消** ✗（15 分钟仍卡在排队 ✓）。之后那次运行 ✓（含菜单栏回到每秒的两笔 ✓）里
  **Windows 也是 success** ✓，macOS 还在排队 ✓ —— Windows 这道已经证明修好了 ✓，
  macOS 只能等 GitHub 给机器 ✓（本机四道门禁全 0 ✓，上一轮 macOS 跑过 ✓）。
  **换标签也试过了** ✓：草稿 PR 里同时放到 `macos-15` ✓、`macos-15-arm64` ✓、`macos-26` ✓
  三个池子上 ✓，全都在排满 15 分钟后被取消 ✓；同一时段 GitHub 状态页是 `operational` ✓、
  仓库公开 ✓、排队运行只有 1 个 ✓，所以不是标签 ✓、不是额度 ✓、不是并发 ✓，是 macOS 托管机
  这段时间没有容量 ✓。CI 配置没有改 ✓。
  **后来补跑通过了** ✓：04:05:15 接单 ✓、04:10:40 结束 ✓，**5 分 25 秒 success** ✓（运行
  `49146197737` 的第 3 次尝试 ✓），Windows 与 macOS 两道现在都是绿的 ✓。

- **菜单栏测速回到每秒** ✓（你拍板 ✓）：浮窗与菜单栏显示的是同一份样本 ✓，浮窗每个样本都画 ✓、
  菜单栏最多两秒画一次 ✓，两边数字因此经常差一拍 ✓。现在 `SPEED_INTERVAL` 从 2 秒改成 1 秒 ✓，
  另外三道门不动 ✓（熄屏不画 ✓、两行字没变不画 ✓、1 KB/s 以下写 `0B` ✓）；空转时文字恒为
  `0B` ✓，仍然几乎不画 ✓，涨的能耗只出现在真有流量的时候 ✓。1 KB/s 以下的口径与单位写法这次
  没动 ✓，所以空转时仍会看到「浮窗 340 B/s ✓、菜单栏 0B ✓」✓。

- 版本号改成 **0.3.1** ✓：程序各处显示的版本都读 `Cargo.toml` ✓（关于页 ✓、启动日志 ✓、
  检查更新 ✓），打包脚本也是从那儿读 ✓，所以只改了这一处 ✓；本机装上的那份也重新打包换上了 ✓。

- **Windows 上的门禁修好了** ✓：把 macOS 专用的那套从 `mod.rs` 挪进 `gpui_window.rs` 之后 ✓，
  `mod.rs` 里有两个导入 ✓、`gpui_window.rs` 里有一个常量 ✓ 只有 macOS 用得上 ✓，Windows 上
  `clippy -D warnings` 因此报「未使用导入」✓ 而失败 ✓（CI 运行 49133248529 ✓：macOS 那道
  6 分 24 秒过了 ✓，Windows 那道在 19 分 46 秒时失败 ✓）。现在这三个都按平台加了 `cfg` ✓，
  本机四道门禁 0 ✓。

- **浮窗圆角外侧那四块黑楔没有了** ✓（装机看过 ✓，你确认「干净了」✓）：两个原因叠在一起 ✓。
  一是**窗口自己的底色** ✓：原来把窗口背景设成「空」（nil）✓，这在窗口上**不等于透明** ✓ ——
  它会退回*主题的窗口底色* ✓，深色主题下那块接近黑 ✓，正好露在圆角外侧 ✓；现在设成明确的
  透明色 ✓，并且在窗口上屏之后**再设一次** ✓（系统首次显示会自己给窗口安上颜色与阴影 ✓，
  上屏前说的不算数 ✓）。二是**圆角画在了视图自己的图层上** ✓：`contentView.layer` 是 AppKit
  保存窗口画面的地方 ✓，窗口被它裁成圆角之后 ✓，画面里那四个角是填满的 ✓；现在圆角与底色
  放在**自己的图层**上 ✓（`plate` ✓），其余图层都挂在它下面 ✓。四道门禁全过 ✓
  （786 passed ✓）。两条坑都记进了设计 `docs/designs/native-floating-window.md` ✓。

- **macOS 的浮窗换成了系统原生的窗口** ✓（设计 `docs/designs/native-floating-window.md` ✓）：
  以前是框架窗口 ✓，每重画一次约 **6 毫秒** ✓，只能用「最多两秒一次」省电 ✓。现在是一个
  `NSPanel` 加三个 `CATextLayer` ✓：改一个字只是把一个图层标脏 ✓，没有元素树重建 ✓、
  没有文字重排 ✓、没有 Metal 提交 ✓，而且**不用 Auto Layout** ✓（状态栏那 8.3 毫秒里很大一块
  就是它 ✓）。重画由**新样本**驱动 ✓，一秒一次 ✓；屏幕关着不画 ✓；文字和颜色都没变也不画 ✓；
  改字时系统的隐式淡入也关掉了 ✓。其余平台仍然是框架窗口 ✓（`gpui_window.rs` ✓），
  Windows 那条路一行没动 ✓。**实测**（同一份发布构建 ✓、同一时段 ✓、按住屏幕各 90 秒 ✓）：
  浮窗关 **0.36%** ✓、浮窗开（每秒一次）**0.54%** ✓ —— 每次约 **1.6 毫秒** ✓；上一轮框架窗口
  每秒一次是 0.74%（每次约 3.6 毫秒）✓、两秒一次是 0.49%（约 2.4 毫秒）✓。所以**每次便宜了
  一半，不是原型暗示的五十倍** ✓：原型是个几乎空的进程 ✓，而贵的是「提交一张新画面、和窗口
  服务器同步一次」✓，这件事在图层多的程序里更贵 ✓。这一轮真正换来的是**刷新率** ✓
  （同样是每秒的开销从 0.74% 降到 0.54% ✓），但比上一轮「两秒一次」还高约 0.06% ✓。
  **用户拍板保持每秒刷新** ✓：浮窗上跳动的数字是它存在的理由 ✓，多出来的 0.06% 换这个划算 ✓。
  更省的选项仍然在 ✓（把原生窗口也压回两秒一次 ✓，按每次 1.6 毫秒推算约 0.09% ✓，**未实测** ✓），
  真要省电时改一处常量即可 ✓。装机验过 ✓：窗口在 Dock 之上、菜单栏
  之下 ✓，`layer=21 bounds=128x46` ✓，日志里每秒一次的评分与上下行速度都在变 ✓，
  没有崩溃也没有错误 ✓。**没验的**：外观 ✓（这台机器没有屏幕录制权限 ✓），
  以及拖动、双击打开主窗口 ✓（要人用手试 ✓）。

- **原生浮窗的成本量出来了** ✓（原型在设计 `docs/designs/floating-window-implementation.md` ✓）：
  原来担心「换个框架也只是把 gpui 的 6 毫秒换成另一种几毫秒」✓，实测是多余的 ✓ ——
  一个小原型量出 **`CATextLayer` 改 `string` 每次 0.12 毫秒** ✓、**`NSTextField` 改
  `stringValue` 每次 0.5 毫秒** ✓、空转 0.07–0.09 毫秒 ✓，1 Hz 与 4 Hz 每次一样 ✓
  （说明量的就是一次更新 ✓，不是定时器 ✓）。gpui 是 6 毫秒 ✓，所以原生**每秒刷新**
  只要 **0.012%** ✓，比现在「两秒一次」的约 0.12% 还低一个数量级 ✓；每秒 4 次（0.05% ✓）
  也仍然更省 ✓。顺带量出一条硬约束 ✓：**不能引入 Auto Layout** ✓ —— 状态栏那 8.3 毫秒里
  很大一块正是它 ✓，小小的浮窗里再用约束会把省下的还回去 ✓。设计文档里原来那句
  「只为了更省不值得重构」被这次实测推翻 ✓，已改 ✓。外观**没验** ✓（这台机器没有屏幕录制
  权限 ✓），拖拽 / 双击 / 透明度 / 主题色这些正式实现要补的部分也还没量 ✓。

- **浮窗开着时的能耗降下来了** ✓：浮窗每重画一次约 **6 毫秒** CPU ✓（状态栏图标是 8.3 毫秒 ✓），
  两者都和画面大小无关 ✓ —— 钱花在「送一张新画面给合成器」上 ✓，所以只能少送 ✓。
  主窗口与面板开着时仍然每秒重画 ✓（它们把流量画成折线 ✓），只有浮窗 / 菜单栏图标在看时
  改成**最多每 2 秒一次** ✓。同时段实测（亮屏按住屏幕 ✓，各 90 秒 ✓）：浮窗关 **0.37%** ✓、
  浮窗开（1 秒）**0.74%** ✓、浮窗开（2 秒）**0.49%** ✓ —— 浮窗的额外开销从约 0.36% 降到约 0.12% ✓。
  「原生化能不能更省」的分析写在设计 `docs/designs/floating-window-implementation.md` ✓：
  现在的架构下 2 秒预算已经接近极限 ✓，要「每秒实时又省电」才值得换原生窗口 ✓。

- **低于 1 KB/s 的网速不再画成数字** ✓（用户拍板 ✓）：空闲时程序自己的心跳让几百字节每秒
  来回跑 ✓，数字每秒都变 ✓，而每变一次就要换一张状态栏图片 ✓（8.3 毫秒 ✓）。现在一律写
  `0B` ✓，几百字节的心跳不再牵动图标 ✓（本机 120 个样本里 58 个两行都低于 1 KB/s ✓，
  但中间夹着出网的突发 ✓，所以重画只从 47 次降到 44 次 ✓ —— 这一条让画面安静 ✓，
  省电主要靠「屏幕关着不画」与「2 秒上限」✓）。想知道「有没有在跑」照样看得出来 ✓；
  1 KB/s 以下的精确字节数看不到了 ✓，这是知道代价之后选的 ✓。刷新上限按用户拍板定在
  **2 秒** ✓。

- **只开菜单栏测速时不再每秒重画图标** ✓（能耗）：这个状态下程序的全部能耗就是「换一次状态栏图片」✓ —— 本机配对量出来的成本是 **每次 8.3 毫秒** ✓（用一个只建一个状态栏项、把全零的图交给它的测量程序量了四组 ✓：有重画 428.9 / 414.2 / 407.2 / 372.5 毫秒每 20 秒 ✓，无重画 249.0 / 246.5 / 249.5 / 262.6 毫秒 ✓，每段 19 次 ✓），而每次的开销几乎全在系统那边 ✓：Auto Layout 整棵子树重解 ✓、按钮重绘 ✓、CoreAnimation 提交 ✓、再把快照同步给菜单栏 ✓（采样里看到 `NSStatusItem _redrawReplicantSnapshot` 与 `FBSScene _updateClientSettings:` ✓），程序自己画的字只占其中一小部分 ✓。所以这一轮只改**什么时候画** ✓：屏幕关着时不画 ✓（本机最近 12 小时里有约 5.9 小时屏幕是关的 ✓，那段时间菜单栏根本看不见 ✓）；两行字没变时不画 ✓（以前比的是原始字节 ✓，而空闲时也有 158B/139B 这种心跳抖动 ✓ —— 直接订阅内核的 `/traffic` 数过 ✓：61 个样本里原始字节变了 59 次 ✓、格式化后的文本变了 58 次 ✓，只靠这一条只值 2% ✓）；并且最多两秒画一次 ✓（样本仍然每秒到 ✓，图标跟上即可 ✓）。**实测**：亮屏时空转从 0.83–0.92% 降到 0.41–0.53% ✓，`top` 的 POWER 从 **1.0 降到 0.4–0.5** ✓，空闲唤醒数从约 2744 降到 153–285 ✓。**熄屏那一条当场验过** ✓：让屏幕熄掉 36 秒 ✓，日志里先后写着「屏幕关着，菜单栏测速先不画」✓ 与「屏幕亮了，菜单栏测速接着画」✓，那 30 秒 CPU 只走了 0.01 秒 ✓（0.03% ✓），亮屏之后回到 0.48% ✓，中间没有来回抖动 ✓，从熄屏那一刻起零错误零警告 ✓。

- **Windows 的门禁修好了** ✓：上一版把「浮窗要不要放回去」的判定放在只有 macOS 才调用的地方 ✓，于是 Windows 上它成了没人用的死代码 ✓，`clippy -D warnings` 那一道直接失败 ✓。现在判定放回**每个平台都用到**的那一层 ✓（平台只管问系统 ✓ 与做动作 ✓），本机把「其它平台」那条路切上来编译验过 ✓，退出码 0 ✓；推上去之后 **Windows 那一道也过了** ✓（12m59s ✓）。

- 版本号改成 **0.3.0** ✓：程序各处显示的版本都读 `Cargo.toml` ✓（关于页 ✓、启动日志 ✓、检查更新 ✓），打包脚本也是从那儿读 ✓，所以只改了这一处 ✓；本机装上的那份也重新打包换上了 ✓，日志里写着「程序启动（版本 0.3.0）」✓。

- 装上之后的**实测记下来了** ✓（计划 `docs/plans/floating-window-independence.md` ✓）：最小化主窗口 ✓，右下角的浮窗**还在** ✓，画面正常 ✓。

- **浮窗不再跟着主窗口一起被最小化** ✓：浮窗是桌面上的便条 ✓，它跟主窗口没有关系 ✓。查下来 ✓，浮窗其实**从来没有被系统最小化** ✓（真实程序里插着桩量过 ✓：主窗口 `mini=true visible=false` ✓，浮窗还是 `visible=true mini=false` ✓）—— 它是**被盖住**了 ✓：浮窗的层级本来是「浮动窗口」那一级 ✓（3 ✓），比 **Dock** 低 ✓；而主窗口一最小化 ✓，系统就在**右下角**画出最小化窗口的那一块 ✓（Dock 自动隐藏的时候 ✓，那一块就在屏幕的右下角 ✓），那块是 Dock 画的 ✓，在 **Dock 自己的层级**（20 ✓）✓ —— 浮窗正好放在右下角 ✓，于是被它压住了 ✓。现在浮窗的层级抬到 **Dock 之上、菜单栏之下** ✓（21 ✓），Dock 画的东西盖不住它 ✓；浮窗**不能被最小化**了 ✓（样式里已经没有「可最小化」那一项 ✓，系统也不理「最小化它」这件事 ✓），所以它永远进不了 Dock 的最小化区 ✓；程序还**每秒看一眼它还在不在屏幕上** ✓，不在就放回去 ✓（用户自己关掉的不放 ✓，用户用 `Cmd-H` 把整个程序藏起来的也不放 ✓）。这件事**有测试钉住** ✓：判定的几种情形 ✓，层级比 Dock 高 ✓、比菜单栏低 ✓。

- 报告里的**国旗与站点图标按显示的大小画**了 ✓：以前交给框架画 SVG ✓，框架按**文件自己说的尺寸**光栅化 ✓，那面国旗在文件里是 640×480 像素 ✓，于是占了约 5 MB 的纹理 ✓ —— 而它在界面上只有十四到十六个点宽 ✓。现在自己画 ✓，画成显示大小的两倍 ✓（旗子是 28×21 像素 ✓），几 KB 就够了 ✓，画面上的样子一点没变 ✓。画好的图片记在程序里 ✓，面板 ✓、概览页 ✓ 与浮窗都还画得出国旗 ✓。这件事**有测试钉住** ✓：那面旗子画出来是 32×24 像素 ✓，而框架那种画法是 1280×960 像素 ✓；装上之后也**在机器上看过** ✓，面板里 ✓、概览页里 ✓，旗子都还在 ✓。

- 计划与设计文档记下了这轮的**归因实验与实测** ✓（计划 `docs/plans/menu-bar-only-memory.md` ✓，设计 `docs/designs/menu-bar-only-memory.md` ✓）。

- 关掉主窗口、只剩菜单栏图标和测速时，**内存降回上一次打包的水平** ✓：新加的**出口地址报告**这个特性在等后台线程的回话时**每 50 毫秒轮询一次** ✓——那不是「等」✓，是**一遍遍把程序叫醒** ✓；每次唤醒窗口都要重画一遍 ✓，GPU 侧的表面就一层层堆起来 ✓（实测 12 MB → 24 MB ✓），活动监视器里看着就多了一倍多 ✓，UI 线程也被拖住 ✓（卡死监视器报的次数从 2 次涨到 8 次 ✓）。现在改成**等回话** ✓（oneshot ✓，回话到了才醒一次 ✓），GPU 侧的表面不再堆积 ✓；后台看出口的那条路也变窄了 ✓（只读分组当前指向谁 ✓，不再把 148 KB 的回答读成一棵 JSON 值树再克隆一遍 ✓）；内核的运行配置按文件时间戳**只解析一次** ✓（244 KB 的 YAML 不再每 30 秒重读一遍 ✓）。程序空闲时的空档也**不再当成卡死报警** ✓（卡死监视器只在用户正在用程序的时候才报警告 ✓，别的时候照旧写进日志 ✓）——以前程序一直在轮询 ✓，从来不空闲 ✓，也就从来没有这种空档 ✓。

- 开发效率的**三件套**进仓库了 ✓：CI 现在**在 `dev` 上也跑** ✓，而且门禁在 **Windows 与 macOS 两个平台各跑一遍** ✓（矩阵并行 ✓，墙钟时间不变 ✓）—— Windows 那一半代码（`core_service` 40 处 `cfg` ✓）**以前从来没被 CI 编过** ✓。四道门禁有了**统一的入口** ✓：`scripts/check.ps1`（Windows ✓，自己准备 MSVC 环境 ✓）与 `scripts/check.sh`（macOS/Linux ✓），CI 跑的就是这两个脚本 ✓，本地与 CI 永远一致 ✓；每道门禁各自打印退出码 ✓，一次能看到全部问题 ✓。隔离验证的工具也**进了仓库** ✓（`scripts/verify/` ✓）：假内核 ✓、隔离的数据目录 ✓、截图与点击 ✓，用法写在 `scripts/verify/README.md` ✓ —— 以前这些脚本放在 `target/` 下 ✓，一次清理就没了 ✓。CI 在 `dev` 上的**第一次矩阵运行两个平台都过了** ✓（运行号 10 ✓，23 分 5 秒 ✓）—— Windows 的 runner 上 `cargo test` **开得了窗** ✓，ADR 里写的那个担心没有出现 ✓。

- 策略视图的链路**连贯**了 ✓：以前默认只画**有连接的那几段** ✓，图是碎的 ✓；现在默认画**完整的链路** ✓（规则 → 策略组 → 出口分组 → 节点 ✓），出口分组指向的还是分组时 ✓，就一直看到节点为止 ✓，链不会断在半路 ✓；共用一个出口分组的策略组很多时 ✓，那条到节点的带子**只画一次** ✓（以前每个策略组画一条 ✓，叠在一起 ✓）。图的高度按最挤的一列算 ✓，名字不叠了 ✓；图例与计数**放在图上面** ✓（图很高 ✓，挤在下面会被压没了 ✓），不用滚就能看见 ✓。「只看有连接的链路」打开时留的也是**整条链** ✓；页面**下方的表格删了** ✓。

- 退出 ClashHub 时内核与内核服务**一起停掉**了 ✓：以前那个开关只让服务把内核停掉 ✓，**服务自己还跑着** ✓；现在服务多了一条 `quit` 命令 ✓ —— 它先把内核停掉 ✓，再把自己停掉 ✓（Windows 上服务是计划任务 ✓，进程一退任务就停 ✓，不用管理员密码 ✓；macOS 上服务自己从 launchd 里退出来 ✓，launchd 不会再拉起它 ✓）。开关的名字没动 ✓，说明改成了实话 ✓。

- 文档补上了本轮的改动 ✓：界面地图 ✓、架构说明 ✓ 与 README ✓ 都写了新的样子 ✓。

- 状态栏不跳了 ✓：评分 ✓、内存 ✓、速度三块各有固定宽度 ✓，文字靠右 ✓，数字变长变短都不动 ✓；评分按分数上色 ✓（跟概览页一个色 ✓），上传下载各一个色 ✓（跟曲线一个色 ✓）。

- 内核服务有了「重启服务」按钮 ✓（服务那边本来就有 restart 这条命令 ✓，程序一直没发过 ✓）；「运行」里多了「退出程序时也退出内核服务」开关 ✓（默认关 ✓，老样子不变 ✓）——开着的时候退出程序会把内核停掉 ✓（服务跑着的那个让服务自己停 ✓，程序自己起的直接停 ✓），服务本身不停 ✓（Windows 上结束计划任务要管理员 ✓，退出时弹密码不行 ✓）。

- 连接页多了「已关闭连接」这一页 ✓：内核只报还活着的连接 ✓，所以程序自己记着哪些连接不见了 ✓（最近 500 条 ✓）。

- 策略视图不再每帧重算布局了 ✓（以前每帧都重跑一遍桑基图 ✓，还量一遍每个名字的宽度 ✓，所以看着发顿 ✓）；现在图变了才重算 ✓。链路也画全了 ✓：规则 → 策略组 → 出口分组 → 节点 ✓，不再把单个节点并成「单个节点 ×N」✓，链接上也不重复写去向了 ✓。

- 策略组与出口分组左边的树现在写着组当前指向的成员 ✓（没有 now 就写固定的成员 ✓，标上「固定」✓），树和成员表都能测速 ✓（树右键菜单里的「测试延迟」✓，成员表里组行也能测 ✓）。

- 测速字段改成纯文字了 ✓：以前是一颗按钮 ✓，测速的时候是一圈转圈 ✓；现在就是文字 ✓，测速中的节点写着灰色的「测速中…」✓，测速的入口在右键菜单里 ✓。

- 表格里的内容都垂直居中了 ✓：datatable 的单元格本来是个普通盒子 ✓，内容贴在顶上 ✓；现在每个单元格的内容都站在中间 ✓（`data_table::cell` ✓ 与 `cell_text` ✓）——节点页 ✓、连接页 ✓、日志页 ✓、分流策略页 ✓、测试页 ✓ 都改了 ✓。

- 节点与分组的信息改从内核的 `/proxies` 取 ✓：以前只留「哪个组选了谁」✓，其余全丢 ✓；现在节点有内核测出来的**最新延迟** ✓，也有 udp ✓、uot ✓、xudp ✓、tfo ✓、mptcp ✓、smux ✓、存活 ✓ 七个能力 ✓；分组有 now ✓、fixed ✓、emptyFallback ✓。节点页多出七个能力列 ✓，延迟不再只读数据库里上次测速的结果 ✓（内核没测过时才用它 ✓）。

- IP 评分现在跟着节点走 ✓：以前抓 cleanip.io 报告的任务挂在主窗口的实体上 ✓，主窗口一关任务就结束 ✓，而且节点变化根本没有触发点 ✓ —— 只有开窗口 ✓、进概览页 ✓、点刷新按钮才抓一次 ✓，浮窗也只抓第一次 ✓。现在抓取属于程序 ✓（任务存在全局里 ✓，程序退出才结束 ✓），程序每 30 秒问一次内核出口 ✓（`GET /proxies` ✓），出口变了就重读报告 ✓；报告太旧了（30 分钟 ✓）也重读 ✓；用户改选组成员成功后立刻重读 ✓。主窗口关着的时候，浮窗 ✓、菜单栏面板 ✓ 和状态栏上的评分一样跟着节点变 ✓。

- macOS 专用的内核服务那套东西，在别的系统上不再被当成死代码 ✓：`ProxyRequest` ✓、`DnsRequest` ✓、`dns_list` ✓、`dns_servers_in_settings` ✓、`PROXY_COMMAND` ✓ 这些只有 macOS 的内核服务在用 ✓，别的系统上只有测试用得到 ✓，以前在 Windows 上会报「never used」✓，把门禁卡住 ✓；现在按仓库里别的写法标上「别的系统上允许没人用」✓，Windows 上的 clippy 门禁也过了 ✓。

- 打开主窗口或菜单栏面板时不再先闪一下「还没有连上内核」✓：以前内存这个开关一变 ✓，整个读取器就重启 ✓，已读到的样本也被丢掉 ✓（`core_stats::stop()` 里把状态清空 ✓），于是到处显示「还没有连上内核。」✓，要等一两秒才恢复 ✓。现在流量与内存是两条流 ✓，各读各的 ✓ —— 内存的开与关不再动流量 ✓，样本也不再被扔掉 ✓（谁再打开时看到的是上一次的数字 ✓）；内存刚开起来时先问一次内核眼下占多少 ✓（`GET /memory` ✓），数字马上就在 ✓，不用等 WebSocket 的第一个样本 ✓。

- 「Mihomo 配置」页多了顶级分类「外部控制」✓：控制器的选项 ✓ 归到一起 ✓ —— `external-controller` ✓（外部控制器地址 ✓，可以改 ✓，写进 `runtime.yaml` ✓，内核按填的地址开 TCP 端口 ✓）、CORS ✓、TLS ✓、路由标记 ✓（Linux ✓）、API 上的 DoH ✓、`secret` ✓（API 密钥 ✓）、外部界面 ✓（目录 ✓、名字 ✓、下载地址 ✓）；本地套接字 ✓（*nix ✓）和命名管道 ✓（Windows ✓）仍由程序接管 ✓，页面只读展示 ✓，并写着「程序自管」✓（ADR 0044 ✓）。

- 没拿到机器的作业会自动重跑了 ✓：新工作流在 CI / Build 完成后 ✓，只把「排队被取消、从没拿到机器」的作业重跑（`POST /actions/jobs/<id>/rerun` ✓，不用 `gh run rerun` ✓，那个要先靠 git 找仓库 ✓，而作业机器上没有仓库 ✓）✓，真正跑过并失败的不动 ✓；最多 4 次尝试 ✓，超过一小时的运行不再重跑 ✓。

- macOS 上也能开机自启动了 ✓：「开机自启动」开关在 macOS 上可点 ✓，写的是当前用户的登录项 `~/Library/LaunchAgents/com.clashhub.app.plist` ✓（登录时由 launchd 启动 ✓，只在有窗口服务器的会话里 ✓，不需要管理员权限 ✓）；程序被挪动后启动会把登录项改到新位置 ✓。Windows 的做法不动 ✓。

- 外网 DNS 跟着 TUN 走，由内核服务定时检查 ✓：代理守卫不碰 DNS ✓（它守的是代理 ✓）；TUN 开着且「外网 DNS」非空时 ✓，服务每分钟逐个网络服务比对并改回 ✓。依据是 mihomo 文档：macOS 上 `dns-mode` 默认 `disabled` ✓，`dns-hijack` 劫持不到发往局域网的 DNS 请求 ✓。

- 外网 DNS 改由内核服务定时检查 ✓：代理守卫不再碰 DNS ✓；服务每分钟自己读程序配置里的「外网 DNS」与守卫开关 ✓，逐个启用网络服务比对 `networksetup -getdnsservers` ✓，不一致就改回来 ✓（只接受 IP ✓）。守卫开着且列表非空才管 ✓，留空则不动 ✓。

- 闲置唤醒又少了一截 ✓：卡死监视器从半秒改成两秒 ✓；菜单栏测速不再每秒定时 ✓（图标在流量样本到达时画 ✓，只留 5 秒自检 ✓）；流量/内存的搬运不再轮询 ✓（线程阻塞等样本 ✓）；ws 读超时 1 秒改 3 秒 ✓；`/memory` 只在主窗口或面板开着时才订阅 ✓。

- 出口分组的「测试延迟」按钮不会再一直转 ✓：按钮原来用转圈动画 ✓，动画每帧都让整个标签页重绘 ✓（这个标签页一帧要十几毫秒 ✓），而 `node_groups.testing` 一旦没被清掉（任务被丢掉或内核一直不回答 ✓）按钮就永远转 ✓、CPU 一直下不来 ✓。现在按钮改成写「测试中…」✓（不再逐帧重绘 ✓），测速另加看门狗 ✓：超过请求本身能花的时间还没结束就把状态复位 ✓。

- 进入分流策略页时不再把分组节点匹配两遍 ✓：按条件匹配每个分组对每个节点是打开页面最慢的一步 ✓（33 个分组 × 3000 个节点一遍约 0.4 秒 ✓），原来 `sync_members` 写库时算一遍 ✓、页面要的名字又算一遍 ✓；现在匹配时顺手把名字带回来 ✓。

- 打开出口分组页面 CPU 占用很高 ✓：分组图标下载不到（或文件在却画不出来）时，图标每画一帧就重新下载一次 ✓，下载结束又触发重绘 ✓，于是「重绘 → 下载 → 重绘」不停循环 ✓（预置的 33 个出口分组都带外网图标 ✓）。现在下载失败不再重绘 ✓，失败的地址十分钟内不再问 ✓，文件在却画不出来的也不再反复问 ✓。

- 菜单栏和浮窗的网速换了字体 ✓：两处都改用为小字屏幕显示设计的 Verdana ✓（菜单栏依次试 Verdana、Tahoma、Helvetica Neue、Arial ✓；浮窗的速度文字用 Verdana ✓），字母在菜单栏里实际只有八点左右 ✓，Arial 在这个大小会糊 ✓。

- 守卫也保持外网 DNS 了 ✓：mihomo 在 macOS 上只有系统用外网 DNS 时才能劫持 DNS ✓，所以守卫打开时会把每个启用网络服务的 DNS 保持为「程序配置 → 外网 DNS」里的地址 ✓（默认 `8.8.8.8` 和 `1.1.1.1` ✓，可填 ✓，留空则不动 DNS ✓）；被别的程序改掉会被改回来 ✓，写 DNS 同样交给内核服务 ✓（`dns <json>` ✓，只接受 IP ✓），不弹密码 ✓。守卫另加每 5 分钟一次的兜底检查 ✓，打开守卫开关时也立刻查一次 ✓。

- 系统代理守卫改版了 ✓：它原来挂在主窗口上 ✓，窗口一关就失效 ✓；现在属于程序 ✓，关窗后照样把被改掉的系统代理改回来 ✓。检查改成事件驱动 ✓：macOS 的系统配置一变就通知 ✓，平时不启进程、不读系统 ✓（监听不上时退回定时检查 ✓）。

- 改系统代理不再要密码 ✓：写系统代理交给以 root 常驻的内核服务去做 ✓（`proxy <json>` 命令 ✓），服务没装就自动装一次 ✓（弹一次密码 ✓）；装好之后只有卸载服务才要密码 ✓。内核自启、重启本来就走服务 ✓，不用改。服务套接字收紧了 ✓：只听数据目录属主和 root ✓，而且只接受指向本机回环地址的请求 ✓。

- 程序空转时更省电了 ✓：菜单栏测速在数字没变时不重画 ✓（图标只解码一次 ✓）；托盘事件改成阻塞等待 ✓（原来每 200 毫秒空醒一次 ✓）；流量与内存只在有东西显示时才订阅 ✓（主窗口、面板、浮窗、菜单栏测速都关着就不读 ✓）。

- `cargo clippy --all-targets --all-features -- -D warnings` 在 macOS 与 Linux 上也过了 ✓：开机自启动的 `VALUE_NAME` 与 `login_command` 只有 Windows 的登录项和测试在用 ✓，别的系统上按 `menu_bar_speed` 的老办法标成「别的系统不用」✓（不删 ✓，Windows 与测试照旧 ✓）。

- 关掉主窗口后菜单栏和浮窗的网速不再更新 ✓：网速与内存的搬运任务原来挂在主窗口的实体上 ✓，窗口一关实体没了 ✓，任务就结束 ✓，读取线程也跟着退出 ✓；现在它属于程序 ✓，程序一启动就开始读 ✓，没有窗口时照样更新 ✓（面板也一起好了 ✓）。

- 关主窗口后内存占用真的降下来 ✓：关窗时清掉只属于窗口的缓存（画好的图标与国旗、图标集、两个检测的结果）✓，并让 mimalloc 把空闲的页还给系统 ✓（延后 500 毫秒与 3 秒各收一次 ✓，因为框架要先松手窗口）；面板与浮窗要读的状态不动 ✓，重新打开窗口时图标集会重新载入 ✓。

- 改 mihomo 配置不再每次要管理员密码 ✓：保存设置后，只有系统代理真的需要变（开关、地址、端口与系统不一致）
  才重新写系统 ✓；顺带修掉 macOS 上「系统代理是否已是设置要的样子」的判断被变量遮蔽的问题 ✓（固定模式下
  开关状态没有被比较 ✓，代理守卫也因此会漏改 ✓）。

- 「默认节点」这个内置分组带上所有出口分组了 ✓：它本来就是每个策略组通往出口分组的路 ✓，成员该是所有出口分组 ✓；以前它只在建组那一刻记下当时的出口分组 ✓，出口分组换了以后就留着旧的 ✓，本机上甚至一个成员都没有 ✓（运行配置里它只有 `DIRECT` 与 `REJECT` ✓）。现在程序每次同步都把它补齐 ✓（没了的成员去掉 ✓，现在有的加上 ✓）。

- 内置预置里也有「默认节点」了 ✓：预置以前只写策略组与规则 ✓（10 个策略组 ✓），现在把「默认节点」也写进去 ✓（11 个 ✓），它的成员是预置带的那 33 个出口分组 ✓ —— 这样导出的文件把整套默认策略说全了 ✓。应用预置之后本机的「默认节点」由所有出口分组组成 ✓。

- 内置的两个分组有图标了 ✓：「默认节点」与「漏网之鱼」是程序自己建的 ✓，图标写在默认策略的文件里 ✓，以前建这两个分组时没带上 ✓；现在建的时候带上 ✓，已经建好却没有图标的也补上并写回库里 ✓（内置分组是程序自己的 ✓，图标该由程序给 ✓），运行配置里也写着图标 ✓。

- 默认策略改版了 ✓：策略组全是「手动选择」✓，只有「国内网站」默认指向直连 ✓（内核的 `default-selected: DIRECT` ✓），其他分组不指定 ✓（由内核自己挑第一个 ✓）；出口分组里地区国家分组是「自动选择」✓（`url-test` ✓），其他分组是「手动选择」✓。

- 策略组多了「默认选择」这一项 ✓：它是内核 `proxy-groups` 里的 `default-selected` ✓，存进了数据库 ✓（`policy_groups` 多了一列 `default_selected` ✓，schema 版本 14 → 15 ✓），写运行配置时策略组有值就写上 ✓，没有就不写 ✓。

- 「内置预设」带上出口分组了 ✓：以前预置里的出口分组是空的 ✓，现在带的是程序自带的那些 ✓，所以按一下「应用内置预设」就能把整套默认策略装回去 ✓；机器上已有的分组程序不会悄悄改掉 ✓，要回到默认得自己按这一下 ✓。

- 桌面上的状态浮窗没有阴影了 ✓：Windows 上系统会给每个带标题栏的窗口画一圈阴影 ✓，所以浮窗开出来之后把标题栏去掉 ✓（“去掉标题栏” 的窗口系统不画阴影 ✓），窗口也收到内容那么大 ✓（四周不留空边 ✓）；macOS 上用 `setHasShadow(false)` ✓。系统的模糊背板也去掉了 ✓。

- 浮窗的透明度看得见了 ✓：之前浮窗是拿组件库的根开出来的 ✓，那个根会把主题的背景色铺满整个窗口 ✓，半透明被压在下面看不见 ✓；现在改用框架自己的窗口 ✓，没画的地方是透的 ✓，底色和文字一起淡 ✓。

- 浮窗的透明度改成滑块 ✓：「程序配置」页上的「浮窗透明度」是一个滑块 ✓（40–100 ✓），旁边写着百分比 ✓，拖动时数字跟着变 ✓，松手时才写进配置 ✓（拖的过程不写文件 ✓）。

- 浮窗里的速度改成上下两行 ✓：左边是评分的方块 ✓（不会被挤扁 ✓），右边上行在上、下行在下 ✓，窗口因此窄了一截 ✓。

- 桌面上的状态浮窗做好了 ✓：「程序配置」页多了「状态浮窗」开关与「浮窗透明度」✓（40–100 ✓，默认 85 ✓）；浮窗上写着 IP 评分与上下行速度 ✓，可以拖着走 ✓，拖完的位置会记住 ✓，双击打开主窗口 ✓。

- macOS 菜单栏图标上写上下行速度 ✓：上下两行 ✓（菜单栏横向位置紧张 ✓），用系统的字体画成一张模板图 ✓，跟着菜单栏的明暗反色 ✓；「程序配置」页有「菜单栏测速」开关 ✓，别的系统上这个开关是灰的 ✓（Windows 托盘没有位置 ✓，速度由状态浮窗显示 ✓）。

- 订阅下载的默认 User-Agent 换成了 `clash.verge/v2.5.2` ✓：之前用的 `clash.mate` ✓，有的订阅站点不认它 ✓，下载就失败了 ✓。

- Windows 的 ARM64 版本能打包了 ✓：`scripts/build-windows.ps1` 加了 `-Arm64` ✓，产出 `ClashHub-<版本>-windows-arm64.zip` ✓；CI 多了一个 `windows-11-arm` 的 job ✓，产物与 x64 一样进 release ✓；`rust-toolchain.toml` 不动 ✓，只有那个 job 自己装目标 ✓。

- 内核下载解压修好了 ✓：mihomo 的 Windows 压缩包里是 `mihomo-windows-amd64-v3.exe` 这类文件名 ✓，不是 `mihomo.exe` ✓，程序之前按固定名字找，所以报「decompression failed: entry mihomo.exe: specified file not found in archive」✓；现在先按资源名找 ✓，找不到就取压缩包里那个内核 ✓。

- 内核按 CPU 挑最好的版本 ✓：v3 ✓、v2 ✓、v1 ✓、compatible ✓ 一级一级往下找 ✓，发布里没有那一档时用下一档 ✓，不会因为「没有这个文件」而装不上 ✓。

- 系统代理的地址跟着内核走 ✓：PAC 文件里的代理地址用设置里的主机和内核的 `mixed-port` ✓（内核没有这个端口时用设置里的端口 ✓），固定代理模式和代理守卫用同一个地址 ✓；PAC 模式下每次应用系统代理都重写 PAC 文件 ✓，里面写着默认绕过的地址 ✓；默认绕过里去掉 PAC 与 Windows 都不认的网段 ✓（`10.0.0.0/8` ✓、`172.16.0.0/12` ✓、`192.168.0.0/16` ✓），换成了 `*.lan` ✓。

- 改了内核的端口后，系统代理跟着换端口 ✓：运行时配置写完后 PAC 文件重写一遍 ✓，内核启动时也重写一遍 ✓，「Mihomo 配置」页改端口与「程序配置」页改设置都算 ✓；系统代理指向的地址用的是内核的 `mixed-port` ✓，页面上写明了 ✓。

- 订阅更新后可以让内核重读配置 ✓：「程序配置」页在「更新后重启内核」上面多了「更新后重载内核」开关 ✓，重读配置不断开连接 ✓；两个开关不能同时打开 ✓，打开一个就把另一个关掉 ✓；两个都关时更新完内核不动 ✓。

- Windows 的开机自启动能用了 ✓：写的是用户自己的登录项（`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`）✓，不需要管理员权限 ✓；程序启动时把登录项重写一遍 ✓，程序搬了家也不会失效 ✓；别的系统这个开关还是灰的，并说清楚原因 ✓。

- 「Mihomo 配置」页只显示本平台能用的设置项 ✓：别的平台的项不显示 ✓，隐藏的项仍然写进配置文件与运行时配置 ✓。

- 「Mihomo 配置」页按 mihomo 的配置项补全了 ✓：新增全局端口与监听项 ✓、DNS ✓、TUN ✓、嗅探 ✓、TLS ✓，以及
  `tuic-server` ✓、`iptables` ✓、`experimental` ✓、`clash-for-android` ✓ 四个新段落 ✓；`hosts` ✓、`listeners` ✓、
  `tunnels` ✓ 这类结构自由的配置项仍然只能改配置文件 ✓。

- 整数配置值不再被写成浮点 ✓：`mixed-port` 这类整数在运行时配置里曾被写成 `7894.0` ✓，现在保存与读回都保持整数 ✓。

- 预置出口分组「低倍率」的图标换成 Qure 的 Magic ✓（原来是不丹国旗，看起来是选错了）。

- 默认策略带上图标了 ✓：预置的 33 个出口分组和 11 个策略组都写进了现在设的图标 ✓；预置出口分组的文件以前只认名字和正则，现在也认 `icon` ✓。

- GPUI Kit 升到 0.13.0 ✓：底层换成 gpui-pre 0.3.16 与 GPUI Fast 0.1.22 ✓；`open_window` 变成异步 ✓
  （主窗口 ✓、菜单栏面板 ✓、页面测试 ✓ 三处改成等开窗任务 ✓，主窗口与面板各加一个「正在打开」的标记
  挡住重复开窗 ✓，面板里点报告改成等主窗口真正打开再标记 ✓）；对话框返回 `DialogId` ✓（项目的调用
  一处不用改 ✓）。

- 升级后左侧导航不显示 ✓：0.13 的布局引擎不再让「高度由内容决定」的父元素里的百分比高度回退到
  窗口高度 ✓，应用的根元素没有尺寸 ✓，外壳的高度塌掉 ✓，导航占着宽度却没有高度 ✓。根元素补上
  `size_full()` ✓，并加了一条回归测试 ✓（去掉这行修复时它会失败 ✓）。

- 应用预设不再动两个内置分组 ✓：「默认节点」和「漏网之鱼」是程序自己的 ✓，应用「默认策略」或导入的配置时
  不再被删除 ✓，预设里自带的同 id 分组也不会覆盖它们 ✓；应用前问内核的配置与写进数据库的一致 ✓，
  应用后重新读库把它们放回界面 ✓。出口分组仍按原样整表替换 ✓。

- 内核服务的安装与卸载脚本修好了 ✓（macOS）：卸载脚本里 `rm -f` 与旧服务部分之间少了分隔符 ✓，shell
  解析整行时就报错、一行都没执行 ✓；三处 `launchctl bootout system <标签>` 改成 launchctl 接受的服务
  目标形式 `system/<标签>` ✓（标签单独一个参数会被拒绝，服务继续跑 ✓，所以重装也会失败）。新增「脚本
  是合法 shell」的测试 ✓。Windows 的计划任务逻辑没有动 ✓。

- 策略页的内置分组锁住了 ✓：「默认节点」和「漏网之鱼」不能改名 ✓（编辑器里名称不可改 ✓，程序里保存时
  也拒绝 ✓），也不能调整位置 ✓（树与表格行的拖拽、程序里的移动都拒绝 ✓，别的也不能落在它们身上 ✓）。

- 树节点与表格行拖拽排序的指示线，改成与拖拽列位置时一样 ✓：2px 的线贴在插入缝隙的边上 ✓、贯穿整行 ✓、
  颜色用 `drag_border` ✓，不再跟着指针在行内游走 ✓；落点规则不变 ✓。

- 策略页表格的表头全选框与行的选择框对齐了 ✓；表里没有可勾选的行时不画全选框 ✓。

- macOS 的发布包改成与 Windows 一样的命名 ✓：`ClashHub-<版本>-macos-<架构>.zip` ✓。

- macOS 上的检查不再报死代码和多余的 `mut` ✓：系统代理的「当前设置」与两条规则只在 Windows 和测试里用，别的系统不再编译它们 ✓；不弹控制台窗口的命令只在 Windows 上被改动，别的系统不再因为 `mut` 被 lint 拦下 ✓。

- 界面引擎换成 GPUI Fast ✓（ADR 0041）：`gpui-kit` 的 `gpui-fast` 特性换掉默认的 `gpui-pre`，业务代码一行没改 ✓；宿主在 `build.rs` 里嵌 Windows 应用程序清单（没有它，程序在启动前报「无法定位程序输入点 TaskDialogIndirect」）✓。

- 全局分配器换成 mimalloc ✓（ADR 0041）。同一条件下实测内存变多（工作集 103 → 124 MB，提交 64 → 121 MB），空闲 CPU 没有变好（1.4% → 1.7%）✓；用户决定保留 ✓。

- 进入分流策略页时，出口分组的成员没变就不再写库 ✓（原来每次都整组删掉再写回，33 个事务）。

- 内核日志页只在日志变化时重建表格行 ✓（原来每帧最多重解析 1000 行）。

- 流量与内存每秒最多重绘一次 ✓（原来两个数据流各触发一次整窗重绘）。

- 关掉主界面后，内核日志与连接的读取器停止、状态清空 ✓（流量与内存继续跑，托盘面板要显示）✓。实测内存没有可测的变化：占着内存的大头是渲染器的全局缓存，没有接口可以清 ✓。

- 分流策略页改成左树右表 ✓：左边是策略组和出口分组的树，右边是所选分组的下一级（出口分组、节点、DIRECT、REJECT）✓；路由规则改成表格，行可以拖拽改优先级 ✓；策略视图在图下面加了连接去向汇总表，默认只画有连接的链路 ✓。

- 表格拖拽的指示线跟随光标 ✓：线画在光标所在的行内位置，光标在行的上半部就插到该行之前，下半部插到之后 ✓；左侧树拖拽也有指示线 ✓。以前每一行都会抢着响应拖拽（框架在捕获阶段把监听器全部调用一遍），线总是落在最后一行 ✓。

- 进入分流策略页不再卡顿 ✓：读数据库、把出口分组的节点匹配出来并写回去原来都在界面线程上（实测约 400 毫秒），现在放到后台线程，页面先显示已有的内容 ✓。

- 启动内核后不再连续重绘 ✓：内核日志、连接、流量三个后台读取器以前每来一条事件就整窗重绘一次，内核没跑时每两秒重试也各重绘一次；现在一批事件只重绘一次，状态没变不重绘，连接和日志只在看得到它们的页面上重绘 ✓。实测（锁屏状态下，内核由程序启动时自动拉起）启动前 75 秒、启动后 80 秒，慢帧为 0 ✓。

- 表格只在内容变化时重画 ✓：节点表、连接表、日志表不再每帧重画；节点表在只有延迟变化时也会更新（以前会漏掉）✓。

- 「添加到策略组」对话框显示策略组的图标 ✓。

- 新增「圆形国旗」图标包 ✓（249 个 ISO 代码，SVG）；emoji 仍用字体绘制 ✓。

- 节点页的「启动内核」按钮和出口组的「测试延迟」按钮在忙碌时显示加载状态 ✓。

- 漏网之鱼改用策略组编辑器 ✓；内置「默认节点」的菜单去掉禁用/启用 ✓。

- 状态栏显示开关和状态了 ✓：左边是 TUN 和系统代理的开关与「开/关」状态（和设置页写的是同一套）✓，右边是 IP 评分、内核内存占用和上传下载速率 ✓。

- 连接页可以右键断开连接了 ✓：在表格里右键一行点「断开连接」，程序让内核关掉这条连接（`DELETE /connections/<id>`）✓，失败的原因写进日志 ✓。

- 需要真内核的测试在没装内核的机器上会跳过 ✓：以前内核不存在时仍然返回路径，测试没有跳过而是硬跑，GitHub 的 macOS runner 上因此有 7 个测试失败；现在没装内核时这些测试跳过，装了内核的机器照旧真跑 ✓。

- 构建用的 GitHub Actions 升到 Node 24 的版本 ✓：`actions/checkout@v5`、`actions/upload-artifact@v6`，不再提示 Node.js 20 已弃用 ✓。
- 构建产物发到 Release 了 ✓：每次 `main` 更新都会更新版本对应的那个 Release（标签 `v<版本号>`，同名文件覆盖）✓，里面是 Windows x86_64 的 zip 和 macOS 应用包的 zip ✓。

- 策略组可以批量加成员了 ✓：编辑框的候选列表能勾选多个，点「添加所选」一次加入 ✓；出口分组页能勾选多个分组，点「添加到策略组…」选一个或多个策略组一起加进去 ✓；现有的策略组在启动时自动补上所有出口分组（内置的「默认节点」自己就装着它们，不动）✓。

- 安装和卸载内核服务时显示状态 ✓：内核管理页的「内核服务 → 状态」在操作期间显示「安装中… / 卸载中…」，不再显示操作之前读到的「没装上 / 已装上」；按钮照旧转圈并禁用 ✓。

- 内核服务在 Windows 上能连上了 ✓：提权助手建的命名管道是高完整性级别，程序自己（普通权限）写不进去，报「拒绝访问」，启动内核和卸载服务都被卡住；现在管道带明确的安全描述符——允许当前用户、系统和管理员使用，并把完整性级别标成中等——程序能和助手说话，内核由助手以管理员权限启动 ✓。

- 问系统时不再弹黑窗口 ✓：`schtasks /Query`、`schtasks /Run` 和系统代理读注册表的 `reg` 都改成不弹控制台窗口的启动方式 ✓（后台读内核服务状态从每 5 秒改成每 10 秒）✓。
- 运行时配置的提醒不再显示在界面上 ✓：出口分组没有匹配的节点这类提醒只写进程序日志 ✓，页面只显示配置真的写不了时的错误 ✓。

- 内核管理页不再把窗口卡死 ✓：页面每画一帧都去问系统「内核服务装没装、在不在跑」，
  在 Windows 上这要启动一次 `schtasks` 并等它结束，一帧里要问二十多次，窗口每 6 秒才画一帧 ✓。
  现在状态由后台线程每 5 秒读一次，页面只读状态 ✓；装/卸服务后立刻再读 ✓。
  顺带加了卡死监视器：主线程被占住超过 200 毫秒会写进日志 ✓，和一条回归测试——
  任何页面在绘制时都不许问系统 ✓。

- Windows 上开 TUN 内核也能起了 ✓：程序注册一个最高权限的计划任务（装的时候弹一次 UAC）✓，之后由它以管理员权限起内核 ✓，停止也走它（普通权限停不了提权的内核）✓。助手用命名管道跟程序说话 ✓，只认 start / stop / restart 三个命令 ✓；任务只注册一次，第二次启动不再弹 UAC ✓。

- 默认配置换成脚本产出的那一份 ✓：本机代理端口 7894 ✓、日志级别 warning ✓、IPv6 关 ✓、路由标记 6666 ✓、外部面板 zashboard ✓、geo 自动更新 ✓（ASN 用脚本里的地址）✓；DNS 整段按脚本（fake-ip、白名单、两个 DoH 的 fallback、三条 nameserver-policy）✓；TUN 除开关外按脚本 ✓（默认仍然关）✓；NTP 用 ntp.aliyun.com ✓；嗅探（sniffer）整段按脚本 ✓；默认策略多一条 `GEOIP,private,直连,no-resolve` ✓。系统代理的默认地址跟着改成 127.0.0.1:7894 ✓。

- 系统代理的 PAC 模式修好了 ✓：`matches` 原来查 `ProxyEnable` 却在输出里找 `AutoConfigURL`，
  开着 PAC 时永远判成「不匹配」（守卫每个间隔都重写一遍）✓；写进 `AutoConfigURL` 的地址原来不是
  合法的文件地址（`file://C:\…`），现在是 `file:///C:/…` ✓；固定地址和 PAC 不再同时生效 ✓；
  关掉系统代理时 PAC 文件也不再留着（原来关掉后系统还在走 PAC）✓。关掉时不动别的程序的 PAC ✓，
  系统代理和 TUN 互不影响 ✓。

- 交出去的程序按体积编译 ✓：release 用 `lto = "fat"`、`codegen-units = 1`、
  `strip = "symbols"`、`opt-level = "s"` ✓，Windows 的 exe 从 49.9 MB 降到 32.1 MB（−36%）✓，
  构建时间从约 9 分钟变成约 26 分钟 ✓。

- GitHub Actions 每次 `main` 更新都构建 Windows 和 macOS 的可运行程序 ✓：产物是
  `ClashHub-<版本>-windows-x86_64.zip` 和 `ClashHub.app` ✓（`.github/workflows/build.yml`）✓，
  不发 Release ✓。

- 记窗口大小时不再向系统查窗口位置 ✓：改用窗口自己缓存的尺寸（`window.bounds()`）✓，
  窗口销毁过程中不再往日志里写「failed to get window placement」✓；窗口最大化时记住的是
  最大化后的大小 ✓。

- 程序日志不再写框架的窗口句柄噪音 ✓：内核窗口销毁后系统还在给它发事件，GPUI 会写
  「无效的窗口句柄」「window not found」「unable to get cursor position」这类 ERROR ✓，
  它们与程序无关，按 Windows 的错误码过滤掉 ✓，其它框架错误照旧写 ✓。
- Windows 上程序日志的时间是本地时间了 ✓（原来是 UTC，比本地早 8 小时）✓，按本地午夜轮转 ✓。

- 主窗口的大小按屏幕算了 ✓：第一次打开取屏幕的 80%（不超过 1600×1000，不小于 720×640）并居中 ✓；
  用户调过的大小会记住（写进程序配置）✓，下次打开用它，屏幕变小时按屏幕缩小 ✓。

- 添加订阅时卡片立刻出现 ✓：点完「添加」订阅页就多一张「下载中」的卡片（名字是链接的域名）✓，
  下载完换成正式卡片 ✓，失败则移除并说明原因 ✓。可以连续添加多个，每个都有自己的卡片 ✓。

- GPUI Kit 升到 0.12.0 ✓：底层换成 gpui-pre 0.3.15 和 GPUI Fast 0.1.20 ✓；项目用到的 API 都在
  破坏性改动之外 ✓，代码一行没改 ✓，四道门禁通过 ✓。

- 托盘图标右键只弹菜单、左键才开面板 ✓：原来左右键都会开面板，面板一出现菜单就被顶掉，
  右键菜单里的「退出」点不到。

- 内核在 Windows 上不再弹黑色命令行窗口 ✓：起内核、校验配置、读版本都不开控制台 ✓。
  Windows 上也能核对内核进程的身份并停掉它了 ✓（原来靠 `ps` 和 `kill`，Windows 没有，
  内核一启动就被判成「已退出」）✓。
- 切换到内核管理页不再卡 ✓：版本和内核状态在后台线程里读 ✓，页面先用已有的值 ✓。

- 程序在 Windows 上能编译、能跑测试、能出包了 ✓：给 Unix/macOS 专用的代码加了平台门 ✓
  （内核提权服务 ✓、本地套接字的 `Unix` 分支 ✓、托盘图标 ✓），macOS 的行为没变 ✓。
  顺手把放错在 Linux 模块里的 Windows 系统代理比对函数 ✓ 挪回了 Windows 模块 ✓
  （Linux 那边因此少了一个重复定义 ✓）。

- 程序改名了 ✓：现在叫 ClashHub ✓。Cargo 包 ✓、可执行文件 ✓、macOS 的程序包 ✓
  （`dist/ClashHub.app` ✓）、bundle id ✓、界面上的名字 ✓、托盘提示 ✓、
  数据目录 ✓、日志文件名 ✓、Windows 的管道 ✓、内核服务的标签 ✓、
  查新版的仓库 ✓、User-Agent ✓、Linux 的桌面项 ✓，都换了名字 ✓。
  老的数据目录 ✓ 第一次启动时 ✓ 整个搬过去 ✓（订阅 ✓、设置 ✓、日志 ✓ 都在里面 ✓）✓，
  搬不动时 ✓ 日志里说清 ✓。顺手去掉一个误提交的 Python 字节码缓存 ✓（里面写着旧的项目路径 ✓）。
- 程序启动的内核只用本地套接字说话 ✓：读节点 ✓、测速 ✓、换成员 ✓、重载配置 ✓、
  日志和连接那些流 ✓，全都走套接字 ✓，不走 HTTP ✓。
  运行时配置里不再写 `external-controller` ✓ → 内核 ✓ 不开网络端口 ✓；
  「外部控制器地址」这个选项 ✓ 从设置页去掉 ✓（老安装里那个键 ✓ 读的时候清掉 ✓，
  日志里说一句 ✓）。
- 没匹配上的节点 ✓ 只写进应用日志 ✓：页面上不再有「有 N 个订阅节点未在内核中找到」✓
  那条横幅 ✓，也没有「代理合集不在内核中」✓ 的提示条 ✓。
- 订阅卡片上「即将过期」的提醒挪到订阅名字后面了 ✓：提醒就挨着名字 ✓，一眼就能看见 ✓。
- mihomo 配置页面的每个选项都有中文名字和说明：标签是中文名，说明里写着这个选项在配置文件里的键名和
  它做什么；只在某个平台上内核才认的选项（Linux、Android、macOS 的那些）单独分组，不和通用的选项
  混在一起。
- mihomo 配置页面的数字选项不再用加减号：只保留一个输入框，输入非数字的字符不会写进配置。
- mihomo 配置页面去掉了内核已经移除的 `global-client-fingerprint`（填了内核每次启动都报错），补上了
  macOS 专用的 `recvmsgx` 和 `sendmsgx`；覆盖文件里还留着这个键的，读取时一并丢掉。

- 节点页改成表格了 ✓：名字 ✓、延迟 ✓、协议 ✓、订阅 ✓、能力 ✓ 五列 ✓；
  点表头就排序 ✓（名字和延迟两列 ✓，再点一次换方向 ✓），表上面那个框打几个字就筛 ✓；
  右键点一行 ✓ 有个菜单 ✓，里面能「测试延迟」✓（就测那一行那个节点 ✓）；
  表格只画看得见的行 ✓，节点多的时候也不卡 ✓。
- 出口分组可以用正则挑节点了 ✓：条件里多一个「正则匹配」✓，正则写得不对时 ✓
  保存前就拦下来 ✓（说得清是哪一条 ✓）。
- 预置了 33 个常用的出口分组 ✓（地区 ✓、线路类型 ✓、倍率 ✓、用途 ✓）：
  新的安装 ✓ 第一次启动就有 ✓；已有的安装 ✓ 在出口分组页点「导入预置分组」✓ 就补上 ✓。
  它们就是普通的分组 ✓：能改名 ✓、能改条件 ✓、能禁用 ✓、能删除 ✓。
- 规则编辑器的「匹配内容」下面挂着机器上已有的规则集名字 ✓（新版本 0.11.0 的
  输入框候选列表 ✓）：打几个字就能看到 ✓，选中 ✓ 名字就填进去了 ✓。
- GPUI Kit 升到 0.11.0 ✓：表格 ✓、标签页 ✓、菜单 ✓、滚动条 ✓、弹窗 ✓ 和输入框 ✓
  都修了一批毛病 ✓。
- 顺手去掉一个没用的依赖 ✓：内置的代码编辑器没有了 ✓，`tree-sitter` ✓ 一族（还带 C
  编译 ✓）不再进依赖树 ✓，少编一次 C ✓。
- 策略管理的导出文件 ✓ 更全了 ✓：
  geo 那部分 ✓ 现在有 geo 文件要用的每一项 ✓（dat 还是 mmdb ✓、加载模式 ✓、
    自动更新 ✓、更新间隔 ✓、四个 geo 文件的下载地址 ✓）；
  规则集 ✓ 自己一节 ✓（`rule-providers` ✓，按名字 ✓），规则按名字指着它 ✓，
    一个规则集的设置 ✓ 只写一遍 ✓；旧文件 ✓（设置写在规则里 ✓）✓ 照样读 ✓。
- 关于页能查程序自己的新版本了 ✓：按一下「检查更新」✓ 就问 GitHub ✓ 有没有新版本 ✓，
  有的话 ✓ 说一声 ✓，再点一下 ✓ 就打开发布页 ✓；没网 ✓ 不报错 ✓，只说没查到 ✓。
  查哪个仓库 ✓ 由程序配置说了算 ✓（`update-repository` ✓）。
- 有 CI 了 ✓：推 main 和提 PR 都会跑格式 ✓、编译 ✓、测试 ✓、clippy ✓ 四道检查 ✓。
- 页面层也有测试了 ✓：程序在没屏幕的窗口里画出来 ✓，点击也模拟 ✓，
  所以测试说的就是用户看到的样子 ✓ 和用户能做到的事 ✓。
- 写运行时配置不再卡界面了 ✓：读数据库、写文件、让内核重新读一遍，
  全都在后台线程里做 ✓，写完了界面自己刷新 ✓。
- 顺手修了两个真 bug ✓：
  mihomo 配置页上的开关和数字项改了以后 ✓ 以前只写 settings.yaml ✓，
    runtime.yaml 没跟着变 ✓，内核拿到的还是老值 ✓，现在跟着变了 ✓；
  内核接口的请求在设了密钥的时候 ✓ 少了空行 ✓，请求是坏的 ✓，
    「重新加载运行时配置」和自动重载都收不到回应 ✓，现在好了 ✓。
- 两个用不到的遗留页面删掉了（项目管理、任务中心 ✓），地图也跟着改了 ✓。
- README 里那句「把配置交给运行中的内核还没做」✗ 改掉了 ✓（内核管理页的「重新加载运行时配置」就是它 ✓）。
- 规则集的两个坑说清楚了（规则集是规则的一部分 ✓）：路径要放在内核的数据目录里（写相对路径 ✓，留空就由内核自己放 ✓，
  填了别的 ✓ 保存前就拦下来 ✓）；两个规则用同一个规则集名字 ✓ → 编辑器里就说重名 ✓
  （内核只存一份 ✓）。
- 程序配置里的开关不再是摆设了：「订阅更新后重启内核」✓ 打开之后订阅更新完内核自己重启 ✓；
  「静默启动」✓ 打开之后程序启动时不开窗口 ✓，菜单栏图标是唯一的入口 ✓；
  「开机自启动」✓ 还没做（要往系统登录项里写东西，得管理员权限）✓，所以先置灰 ✓ 并说明为什么 ✓。
- 策略管理里多了一份内置的「默认策略」：已经在用的机器也能一键拿到那套分组和规则了（之前只有新的安装有）；
  它能应用、不能删，也能导出成文件。
- 策略组里能手动挑「默认节点」、DIRECT 和 REJECT 了（以前这三张卡片点了没反应）；内核现在指着谁，
  那张卡片就亮边框。
- 展开的策略组卡片不再把下面的内容顶出页面：成员有自己的一份高度，多出来的在卡片里滚。
- mihomo 配置页面的说明文字不再超出边界：说明改到控件下面（按控件的宽度换行），页面改成单列（这一页自己左边还有一列目录，两列放不下），单行的输入框也不再拉满整行。
- mihomo 配置页面的默认设置回到程序自己那份（DNS 还是 Redir Host、NTP 关着、路由标记 0、没有嗅探，
  也没有规则集）；默认的策略分组和路由规则还是给的那套 ✓。
- 新的安装默认带上了给的那套策略分组和路由规则：`proxy-groups` 里只取分组配置（名字、类型、测速地址、
  间隔、懒惰模式、图标），里面的成员由程序自己生成（每个分组都先装上「默认节点」）。已经装好的程序不受
  影响，它自己的分组和规则一个字都不动。
- 图标集里加了 Qure 彩色图标包（310 个图标，在自己的分组里；两个包里有同一个图标时两个都留着）。
- 图标集之前不出来，是因为程序用的是上次「更新图标集」存下来的那份（里面没有新加的图标包）；现在存下来
  的那份和程序自带的那份合起来用，新加的图标包就出来了。
- 策略组里那个「已删除的出口分组」不是真删了：那是内置的「默认节点」（每个策略都装它），程序以前
  认不出它才那么显示（数据本身是好的 ✓）。现在它有自己的卡片（默认节点 · 内置分组），编辑框里也是
  它的名字，不是 id。
- 路由规则多了一种类型「规则集」（RULE-SET）：规则集不再混在 mihomo 配置里，改成在规则里填它的设置
  （类型、行为、格式、下载地址、更新间隔、路径），程序自己把它写进运行时配置的 `rule-providers`。
- 关于目标 IP 的规则（IP 网段、IP 后缀、IP 所属 ASN、国家代码、规则集）多了「附加参数」：不解析域名
  （`no-resolve`）和匹配来源 IP（`src`）。

- 表格里的字能选中复制了：连接、日志、出口检测、解锁检测这四张表，都可以用鼠标划一段字，
  按 ⌘C 就复制走了（表格的样子没变：日志的级别还是彩色的，日志的内容还是等宽的）。
- 表格比窗口宽的时候，下面有一条横向的滚动条：连接页的表格有八列，窗口窄的时候最后一列
  「流量」以前会被挡住，现在拖得动了。表格装得下的时候（比如日志页）不会多出一条没用的滚动条。

- 内核管理页多了一组「内核服务」：说清楚服务装没装、在不在跑，有「安装服务」和「卸载服务」两个
  按钮（装的时候 macOS 问一次管理员密码，卸的时候再问一次）。
- 程序里所有的提示条都能手动关掉了（右上角一个叉）：页面上的错、对话框里的错、节点页那几条提
  醒都算。关掉的只是提示，日志里的话都还在。

- 内核开着 TUN 的时候不再报 `operation not permitted` 了：建 TUN 网卡要管理员权限，所以这种
  情况下内核改由系统服务来起——程序会装一个 launchd 的守护进程（装的时候 macOS 问一次管理员
  密码，**系统就记住了**，以后重启内核不用再输）。守护进程只听「起/停/重启」三种命令，服务本身
  跑在 root 身份上，所以 TUN 能建起来。不用 TUN 的时候一切照旧，内核还是以用户的身份跑。
- 修好了「连不上内核服务」：服务被杀之后会留下一个套接字文件 ✓，程序以前只看文件在不在 ✓，
  就以为服务还在 ✓，于是不装服务 ✓，连过去被拒绝 ✓。现在程序要真的连上才算服务在 ✓，服务不在
  就重新装 ✓（已经装过的也会先卸下来再装 ✓）。
- 内核被强杀之后 TUN 设备会留在那里 ✓，下一个内核就用不了它 ✓（`resource busy` ✓）。程序现在会
  看看设备名有没有被占 ✓，占了就换一个空着的 ✓（日志里会说一声 ✓）。

- 拖拽的时候能看清楚会插到哪里了：两个卡片之间有一条线，指着哪条线就插在那里；两张卡片中间
  的空隙也算一个位置（插在那条缝里）。策略分组、出口分组、路由规则都一样。
- 策略分组和出口分组里，正在用的那张成员卡片边框是亮的（内核说这个组现在指着谁，就高亮谁）。
- 内置的「漏网之鱼」和「默认节点」也能像自定义分组那样编辑了：「漏网之鱼」右键有「编辑分组」，
  可以挑它要用的出口分组和「默认节点」；「默认节点」的「编辑策略」能改它的成员，而且不会把它
  自己装进自己（那会让内核转圈）。「漏网之鱼」的成员存下来了，下次打开还在。

- 拖拽排序能把卡片放到任何位置了（策略分组、出口分组、路由规则）：以前落点总是按第一张能拖的
  卡片算，所以往上拖不动、只跟下面那张换；现在指针在哪张卡片上，就放在它前面还是后面，内置的
  「默认节点」照样在最前。
- 策略分组和出口分组里能手动选成员了：展开以后点一个成员卡片（一个节点或一个出口分组），这个
  组就走它——内核那边的 `select` 组听用户的。只有「手动选择」的组能这样挑（自动选择、自动回退
  和负载均衡是内核自己挑的）。

- 内置的「漏网之鱼」改成兜住出口分组和「默认节点」，不再摊开全部节点：没命中规则的流量从出口
  分组出去，而不是从节点里随便挑一个。现在三层是套着的——策略分组装着「默认节点」和出口分
  组，「默认节点」装着出口分组，「漏网之鱼」装着「默认节点」、出口分组、DIRECT 和 REJECT。
- 分流策略页最后一张卡片（「漏网之鱼」）说的是它兜住什么，展开看得见它的成员：「默认节点」、每
  个出口分组、DIRECT 和 REJECT。
- 策略视图里「默认节点」画在出口那一列了（它是别的策略组的成员），不再算成「指向的出口已经不存
  在」。

- 策略分组里指着已经不存在的出口分组（或已经不在的节点）的成员，会被自动排除：程序读策略组时就
  收拾掉并写回数据库，所以内核能启动，那个出口分组也删得掉了。删掉一个出口分组时，所有指着它的
  策略分组也不再指着它。
- 运行时配置的提醒不再挡住内核启动：提醒（成员已经不在了之类）只是写进日志，配置写不出来才是
  错。
- 订阅停用以后，策略分组里指着它节点的成员也自动清掉（订阅删除、订阅更新、程序启动时也一样）：
  订阅关掉以后内核就拿不到它的节点了，那个成员也就没有意义。订阅重新开回来以后成员不自己回来，
  重新挑一下就行；订阅只是流量用完或者到期了的话，成员还留着。

- 分流策略页多了一个内置的「默认节点」策略组，永远在最前：它默认装着所有的出口分组（可以改成
  别的），其他的每个策略分组都带着它，而且它在成员里排第一——出口分组不用再一个一个挑了。
- 拖拽排序能往上排了（策略分组、出口分组、路由规则）：以前落点是按被拖的卡片自己的位置算的，所以只
  能往下挪一格；现在按指针走了多远算，想放哪儿就放哪儿。
- 出口分组和策略分组的编辑器能滚动了，手动选节点（出口分组的「手动指定节点」、策略分组的「添加成
  员 → 节点」）都够得着。

- GPUI Kit 升到 0.10.0：可搜索的下拉框把输入匹配的字高亮（选节点、选分类、选网卡）；忙着
  的按钮转圈（内核的启动/停止/重启、测试页的检测按钮、出口分组的测速）；表格的滚动条一直看得见
  （测试页和日志页），一眼知道右边和下面还有东西。

- 测试页：一项检测算不算完，看耗时那一格有没有数：站点（或服务）回答了就显示它的耗时，这项检测
  也就算完了；正在问的那一项转圈，其它列空着。以前要等整轮检测结束，耗时才一起出来。
- 测试页：能改并发数了——按钮旁边有一个下拉，写着现在的并发数（排队 / 2 / 4 / 8），排队就是一个
  一个来；两个标签（出口检测、解锁检测）用同一个数，记在程序配置里。
- 测试页：表格里每一列的内容都居中（表格中间，小结卡片还是老样子）；「耗时」这一列改成线路的
  往返时间：连上代理、开隧道、和站点做完 TLS 握手要多久（和 clash-verge 的延迟同一个口径，也能
  和节点页的延迟对着看）；站点自己回答的快慢不在里面；测不到时那一格是空的。
- 测试页：重新检测时，上一次的答案先清掉——只有名称和分类留着，地址、地区、CDN 节点、耗时和
  结果都空着（答案不是真的了），正在测的那一项的耗时那一格转圈，转圈的图标也上下居中了。
- 日志页：级别按钮（全部 / 错误 / 警告 / 信息 / 调试）挪到筛选框前面，文字也用那个级别的颜色
  （错误是红的，警告是黄的，调试是灰的），所以一眼就看得见按钮在筛什么。
- 分流策略页：拖动策略组时跟着指针的整张卡片在暗黑模式里看得见了（它在自己的窗口里画，那
  里的字没有颜色，所以颜色说清楚了）；内置的「漏网之鱼」也能展开，展开以后看得见它兜住的节
  点；出口分组的卡片和策略组一样了：拖动时整张卡片跟着指针，放下以后滑到新的位置。
- 内核管理页：「查看运行时配置」改成「编辑运行时配置」，用系统的编辑器打开 runtime.yaml；旁边
  多一个「重新加载运行时配置」——读回用户改过的文件，让内核重新读它（走本地套接字，不走网
  络），并把改动同步回 mihomo 配置（程序自己写的节点、代理组和规则不搬回去，用户的设置搬回
  去，所以下一次生成运行时配置时改动还在）。
- 出口分组可以手动指定节点了：编辑器里能搜索节点并多选；挑了节点以后，这个组在运行时是
  select，成员就是挑的节点（条件只在没有手挑节点的时候用）。
- 拖动策略组排序：整张卡片跟着指针走；放下以后卡片滑到新的位置，不是跳过去。
- 测试页：重新测试的时候，正在测的那一项延迟那一格也转圈（它还留着上次的答案，所以要单独标出
  来）；按关键字筛选的输入框挪到检测按钮那一行；小结卡片还是原来的样子（数字不居中），只有表格
  里的内容居中；出口检测结果卡片里的 IP 地址带上地方和旗帜。
- 日志页：去掉表格上面的「程序日志」几个字，筛选框和级别按钮跟刷新按钮同一行；两个标签都一
  样。
- 分流策略页：内置的「兜底」分组改成策略组里的一张卡片，改名叫「漏网之鱼」，用 yu(1) 的图标，
  也不再说「永远排在最后」。
- 系统代理：设置里写明 PAC 文件在哪儿，按钮直接用系统的编辑器打开它。
- 测试页清爽了：跟结果有关的字都居中（小结里的数字和地址、表格里的判定和耗时），说明性的
  文字都去掉（表格的标题、「分流规则在起作用」这类句子、「还没有检测过」的提示）。
- 解锁检测的总超时也是 5 秒：一个服务可能要问好几次（它自己的回答、它的边缘节点、备用地
  址），现在这些加起来最多 5 秒，单次请求用剩下的时间。
- 程序配置页里加了「系统代理」这一组：可以把系统的代理指向内核（地址和端口），用 PAC 模式
  （页面上能看见 PAC 文件的内容），有代理守卫（别的程序改了系统的代理设置时改回来，也能设
  守卫多久看一次），还有默认绕过哪些地址。macOS 上改系统的代理设置要管理员密码，程序会像
  别的程序那样问一次。
- 测试页的延迟有颜色了：150 毫秒以下（成功、可用）是绿色，500 毫秒以下是黄色，5000 毫秒以
  下（不可用）是红色，连不上这类没测出结果的是灰色；两个测试的默认超时时间也从 8 秒改成 5 秒。
  正在测的那一项，延迟那一格显示一个转圈的图标。
- 添加订阅的对话框开着的时候，从菜单栏面板点 IP 信息跳到首页，添加完订阅会回到订阅页（以
  前留在首页，添加的订阅看不见了）；对话框也不会再自己冒出来。
- 订阅页不再有横幅：订阅出的问题（上次更新失败、上次操作失败、添加时的提醒）用红色的图标
  标在它自己的卡片上，鼠标移上去用 hover card 说出详情；不属于任何订阅的问题（订阅数据库
  不可用、运行配置写不出来）标在页面标题旁边。添加订阅时表单填错，话在对话框里说。更新
  订阅一开始就把卡片上的旧标记清掉，别让卡片在更新的时候还说着上次的事。
- 日志页清爽了：轮转规则、程序日志的文件路径、已轮转的文件清单都不显示了（轮转规则在「程序
  配置」里看），内核日志上面那句「通过内核的 WebSocket 接口读取」的说明也去掉了；「打开日志
  目录」按钮挪到页面右上角。表格因此高了一大截，最小窗口下也有两百多像素了。
- 出口检测的表格：没检测的时候「分类」那一列不再是空的（分类是清单里就有的 ✓）；以前
  「colo」那一列改名叫「CDN 节点」——它是回答请求的那个 CDN 节点（机房），和「出口地区」
  不是一回事。
- 测试页表格里的目标名和服务名写成普通文字了（以前是个按钮，看着像按钮）：写着「Cloudflare」
  「ChatGPT」那样的字，点它还是只检测那一个。
- 窗口不够高的时候，用了数据表格的页面（连接、日志、测试）里，表格的底部不再被状态栏挡
  住，最后几行数据滚得到：工作区的高度改成算出来的（窗口减去菜单栏和状态栏），页面因此
  有了确定的高度，表格占满页面上剩下的地方，底边始终在状态栏上面。连接页的表格以前只有
  表头那么高（页面外面那一层不是 flex 盒子），现在填满页面。窗口也有最小尺寸了
  （720×640），拖不下去，所以表格永远有地方；日志页的日志文件路径写成一行，路径再长也
  不会占掉表格的地方。
- 测试页的第二个标签「解锁检测」：问 154 个流媒体和 AI 服务（Netflix、Disney+、ChatGPT、
  Claude、TikTok、BBC iPlayer……）在你这个地址上开不开，它们看到的是哪个国家。检测办法照
  unlock-check（服务自己的地区接口、它的 Cloudflare 边缘、重定向的次数、能不能打开），请求
  经过内核的代理端口，所以测到的是分流规则的结果。结果用数据表格展示（服务 / 分类 / 判定 /
  地区 / 依据 / 耗时，判定分可用、不可用、未知、连不上），可以单个检测、勾选批量检测或全
  部检测，答案一个一个回来，不用等全部跑完。
- 测试页改成多标签页，先做了第一个标签「出口检测」：问四十来个站点（Cloudflare 的
  `/cdn-cgi/trace`）看到的是哪个出口地址，结果用数据表格展示（能排序、能按关键字筛）。
  表格上面的小结写着成功几个、失败几个、看到几个不同的出口地址；看到不止一个就说分流规
  则在起作用。请求经过内核的代理端口，所以测到的是分流规则的结果；内核没有代理端口时直
  连，页面上会说明。
- 出口检测还能看地方：表格里多了「出口地区」和「colo」两列，国家的旗帜写在旁边（Cloud
  flare 的 colo 是回答请求的那个机房，`HKG` 就是香港）。旗帜是画出来的图片，不是 emoji：
  emoji 的旗在有的系统上画不出来（macOS 没有台湾的旗，画出来是空框），所以加了依赖
  `rs-grid-icons` 拿 254 面国旗的 SVG 来画。
- 出口检测可以自己挑要检测的站点：没检测过的时候表格里就是所有的站点，点站点的名字就检
  测那一个，勾上几个再点「检测选中」就检测那几个，「检测全部」是全查。几个一起检测的时候，
  谁的答案先回来谁先显示，不用等全部跑完。
- 表格的分类筛选换成了可以多选的下拉框：勾哪几个分类，表格就只显示哪几个分类。
- 内核默认开一个本机的混合代理端口（7890，mihomo 自己的默认也是这个），出口检测用它；端
  口可以在「Mihomo 配置」里改。
- Mihomo 配置页里选出口网卡不用手写了：`interface-name` 改成下拉菜单，没选的时候写着
  「自动选择」，旁边有按钮可以重新读一遍网卡。`tun.include-interface` 和
  `tun.exclude-interface` 也一样（这两项可以多选：点一下加进去，再点一下拿掉，选中的打
  勾）。
- 网卡的下拉清爽了：只放内核能用的网卡（有 IP 地址、不是回环的那些），每一项写着它的
  IP 地址，下拉顶上可以搜索（按网卡名或按地址）。现在选中的网卡总在下拉里，所以看得见
  自己选的是什么。
- 首页「IP 综合报告」下面的三段（参考维度、风险检测、场景适配）每一项改成上下排列：项目
  名在上、分数在下（居中），几项横着排，横着放不下就换到下一行，分数排成列；小标
  题用更亮的颜色并且加粗。
- 订阅卡片上标出报错了：上次更新失败的订阅，卡片上有一个红色的警示圈图标，悬停在上面
  能看到报错的原文（以前只有页面顶上的一条横幅，看不出是哪个订阅出的问题）。顺带把
  「已用完」的标记改成禁止号，免得和报错的图标一样。
- 点菜单栏面板里的 IP 信息卡片（任何地方都行），主窗口会打开在首页，首页里的
  「IP 综合报告」卡片亮一下（边框和光晕是主题的品牌色），过一会儿自己恢复。
- 程序日志改用标准的 logger（`log` crate）写：日志的格式只有一处写，页面解析不再靠
  猜；行的末尾多了毫秒，同一秒里的几行也能分出先后。
- 内核日志页的时间列带上日期了，排序是真的按时间排（跨天也对）：内核写日志文件时写
  的是完整时间，从内核实时来的行补上今天的日期。
- 订阅卡片用图标代替一部分文字：本地、已用完、已过期各有图标，节点数、更新时间、
  到期时间前面也各有图标。
- 节点页的测速结果不再弹 hover card（点它测速照旧）。
- **IP 综合报告改用 IPOK 的 JSON 接口** ✓：概览页那张卡片原来读的是 cleanip.io 画的一张 SVG ✓，
  靠从图里抠文字 ✓ —— 改个措辞、换行位置、加一行说明都能让解析失败 ✓，而且它没有「这次结论可靠吗」的概念 ✓。
  现在直接读 <https://ipok.io/developers> 的 `GET /api/ip` ✓（新模块 `features/ipok` ✓：请求 ✓、契约 ✓、
  解析 ✓、缓存文件 ✓、程序级状态与出口监视 ✓），字段与判定由接口说了算 ✓。
  显示：地址 ✓、国旗 ✓（按接口给的 `countryCode` 从已有的图标集画 ✓，不再从响应里抠 base64 ✓、也不再下载站点图标 ✓）、
  风险环 ✓（0–100，**越高越差** ✓，颜色优先用接口给的 `purityBand.tone` ✓，认不出的颜色退回阈值 ✓）、
  档位 ✓（接口给的中文 ✓，如「高风险」✓）、风险构成 ✓（来源评分 ✓ / 黑名单 ✓ / 号段 ✓ / 共享用户 ✓）、
  检出项 ✓（VPN ✓ / 代理 ✓ / Tor ✓ / 中继 ✓ / 机房段 ✓ / 滥用记录 ✓）、场景 ✓、服务可用性 ✓、
  判定说明 ✓（`reasons` 与 `status` 翻成中文 ✓）、评估时间 ✓；卡片底部「数据来源 IPOK」可点开 <https://ipok.io> ✓
  —— 引用条款要求在展示数据处标注来源并给回链 ✓，不是装饰 ✓。
  口径：`scoreAvailable=false` 时不画分数 ✓、不画档位 ✓、不画场景 ✓（旧 `risk` 数字只为兼容保留 ✓，不当结论 ✓），
  说明里写清为什么 ✓。`media` 不展示 ✓：条款要求不得写成实测解锁 ✓，而且它和场景里的流媒体重复 ✓。
  额度：接口给同一个来源地址 **每天 20 次**自查 ✓，所以缓存 6 小时 ✓、出口变了才重查 ✓、
  两次自动重读之间至少隔 60 秒 ✓（连点几个节点不至于几分钟烧完一天 ✓；被推迟的那次会**记下来** ✓ ✓，
  到点就查 ✓，不会丢 ✓）、余量 ≤2 时自动刷新停手 ✓、留给手动 ✓、`429` 按 `Retry-After` 退避 ✓、
  `quota.selfDegraded` 写进说明 ✓。最后一次答复存进数据目录的 `ipok/last-report.json` ✓，
  重启程序不再花一次额度 ✓。手动「刷新」不受 60 秒限制 ✓（用户明确要求 ✓），提示里写今天还能查几次 ✓。
  顺带省电：问内核出口从每 30 秒改成每分钟 ✓ —— 用户自己点节点不必等这一眼 ✓（改选成功后立刻重读 ✓），
  Windows 与 macOS 都少一半唤醒 ✓；macOS 浮窗那套「图层复用、不重新出图」的写法没动 ✓（只改了类型名与配色函数 ✓）。
  模块搬家：`features/cleanip` 整个删掉 ✓（SVG 解析 ✓、base64 抠旗 ✓、favicon 下载 ✓ 都没有调用者了 ✓），
  `CleanIpState`→`IpReportState` ✓、`App::refresh_cleanip`→`refresh_ip_report` ✓、
  组件 `cleanip_report.rs`→`ip_report.rs` ✓；详情见 `docs/designs/ip-report-ipok.md` ✓。
  测试：13 个新单测 ✓ —— 夹具是这次真实响应的**脱敏版** ✓（地址换成 `203.0.113.7` ✓、去掉反向解析名 ✓，
  免得把出口地址写进公开仓库 ✓）：字段映射 ✓、三段清单 ✓、无分时无分数无场景 ✓、未知字段被忽略 ✓、
  未知枚举原样显示且不 panic ✓、地名与网络名的降级 ✓、重读的四条分支 ✓、额度预留 ✓、错误文案 ✓、缓存往返 ✓。
  **布局没有单测** ✓ —— 渲染测试没有字体度量、抓不住这类问题（上一批已实测确认 ✓），所以靠真机截图验收 ✓。

- 打包成各平台应用的脚本齐了：macOS（应用包）、Windows（可执行文件加 zip）、Linux
  （可执行文件、菜单入口、图标加 tar.gz，另有一个安装脚本）。脚本开头先查环境，缺
  什么就说什么、怎么装，再停下。
- 提交都用 agent 身份了（`agent <agent@localhost>`，仓库本地的 git 配置里写好了），
  克隆下来按 CONTRIBUTING 里的说明设一下就行。
- 菜单栏面板里：等级的字母（B）放在分数的左边，旗子和地方那一行的右边是 cleanip 的
  品牌（图标加名字，点它打开站点的网址）；「IP 综合报告」「流量」「内存」这些字样
  没有了。
- 菜单栏面板里的流量用图画出来了（上传和下载两条线），下面写着这一刻的速率。
- 首页的 IP 综合报告也照着面板的样子画：地址大，等级和分数在右边，下面是旗子和地
  方；解析出来的内容一段都没有少（参考维度、风险检测、场景适配都还在）。
- 菜单栏面板里的报告照着 cleanip.io 的报告重画了：地址用大字，分数放在一个圆环里
  （圆环填到分数那么满，分数写在圆中间），下面一行是旗子和地方，右边是等级。
- 菜单栏面板的边不再有两条线：卡片不画自己的边，只留窗口影子的那条线（以前影子
  和卡片的边挨在一起，看着是重影）。
- 菜单栏面板的中线对着菜单栏图标的中线：以前是面板的右边对着图标的右边，面板偏在
  一边。面板摆在显示器边上时会被挪回来，不会挂到屏幕外面。
- 点面板外面的地方，面板自己收起来了（点别的程序、点主窗口、点桌面都算）。
- 点菜单栏图标，面板不会开一下就没了：图标上的点击以前算两次（按下一次、松开一次），
  面板开了又被收掉。
- 节点页的节点卡片换位置时有过渡效果了：位置变了（改了排序、换了订阅标签、窗口
  的大小变了、上面的卡片变高了）卡片会从原来的地方滑到新的地方。移动得太远（超过
  半个屏幕）就不滑，而是淡出再淡入——不然整张列表换顺序的时候，页面会空一大阵。
- 卡片的标识从「第几张」改成用节点的名字：换顺序的时候，悬停的高亮跟着卡片走，
  不会跑到别的卡片上。
- 点菜单栏图标弹出一个小面板：一行 IP 综合报告（地址 · 位置 · 评分）、一行流量
  （上传/下载速率）、一行内存（内核占用）。面板在图标下面，主窗口关着的时候
  也能用；右键菜单里也有「显示面板」。
- 程序配置里多了一项「菜单栏面板」，IP 综合报告、流量、内存每一项都能单独开关，
  记在程序配置里（`panel-items`）。
- 出口地址报告的状态改成全局的：主窗口和菜单栏面板看的是同一份报告。

- 订阅页顶部那条「添加栏」收起来了：标题栏右边多了一个「+」图标按钮，点它弹出
  「添加订阅」对话框，对话框里有「远程订阅」（链接和 User-Agent）和「本地订阅」
  两页；本地订阅的「选择文件」按钮弹出系统自己的文件选择框（GPUI 的
  `App::prompt_for_paths`），选中的文件直接加进来；选择框打不开时对话框里会写出
  原因。
- 节点页原来那一行「测速」收进对话框了：标题栏有个「测速设置」按钮，里面是测速
  链接和超时（毫秒），保存后写进程序配置。
- 节点页的「测试延迟」按钮改成主按钮样式；点某个节点的延迟时，这个按钮**不会**变成
  加载状态（只有整组的测试才会）。「重启内核」按钮在重启的过程中变成转圈的加载
  状态。
- 连接页的筛选框下面留了一段空隙，筛选框和表格不再挤在一起。

- 订阅更新失败的日志也带上订阅的名字（`更新订阅失败（白月光）：…`）：一轮定期更新
  更新好几个订阅，每个订阅一行，没有名字就不知道是哪一行。
- 生成运行时配置时，除了停用的订阅，**流量已用完**和**已过期**的订阅也不带节点
  进去。节点页用同一条规则列节点，所以不会出现「内核里没有这些节点」的假警告；
  订阅卡片上标着「已用完」「已过期」，说明节点为什么少了。
- 程序日志记「订阅已更新」的时候，把订阅的名字也记上（`订阅已更新：白月光`）：一轮
  定期更新会更新好几个订阅，日志里每个订阅一行，没有名字就不知道是哪一行。
- 去掉「代理」和「规则配置」两个空页面：它们只有一句「尚未实现」，规则的内容由
  「分流策略」页管着。
- 节点页提示「有 N 个订阅节点未在内核中找到」时，「重启内核」的按钮放进提示框
  里面，不再挂在提示框外面；「内核未启动」的提示也是一样的画法。
- 节点页点节点的测速结果，重新测的就是这个节点（问内核要这个节点的延迟，不是
  整个订阅的）；测试中的时候延迟那里是一个转圈的小图标，不是「测试中…」的字样。
- 订阅页：链接和 User-Agent 两个输入框上面加了 label；多了一个「添加本地订阅」，
  填一个本地 yaml 文件的路径就能把它加进来（卡片上标着「本地」）。本地订阅也是
  一条 `file://` 开头的链接，所以添加、更新、定期更新走的是同一套代码，每一轮
  定期更新都会重新读一遍那个文件。
- 节点页提示「有 N 个订阅节点未在内核中找到」时，提示旁边多了一个「重启内核」
  按钮：内核重启前会用订阅重新生成一次运行时配置，所以缺的节点就补进去了；
  内核起来之后节点列表自动重新读一遍，页面自己就更新了，不用切页面。
- 节点列表的排序记在程序配置里（`node-sort`），换程序之后还是换过的那一种排序。
  配置里的词不认识就用默认排序，程序照常起来。
- 连接页和日志页的表格支持调列宽、排序、换列顺序和筛选：列宽可以拖表头右边的
  把手调整，双击把手把列宽贴合内容，调整好的宽度不会被每秒刷新的数据弹回去；
  每一列都能点表头的箭头排序（降序、升序、回到默认顺序）；表头可以拖着换顺序，
  换完之后表头和每一行的内容仍然对得上。连接页可以按关键字筛（来源、目标、
  域名、协议、链路、规则），日志页可以按关键字筛，也能按级别筛（错误、警告、
  信息、调试）。列宽、列顺序和筛选条件跟着窗口活着，不写到磁盘。
- 定期更新订阅改成整体更新：以前每个订阅各自记着上次更新的时间、各自算自己
  到没到间隔，所以同一轮更新里的订阅其实散在不同的时间里。现在整轮只有一个
  时钟——间隔到了，把所有参与了定期更新的订阅一起下载，收齐之后统一刷新列表、
  统一重生成一次运行时配置。手动更新其中一个订阅不再把整轮推后。这一轮的时间
  记在订阅数据库里，所以重启程序不会立刻又跑一轮。
- Lay the overview page out as a grid: the IP report, the traffic and the
  memory are three cards of a GPUI Kit `GridLayout`, so they can be dragged and
  resized. The 「Agent 工作流」and 「模块导航」cards are gone.
- Draw the traffic of the core as a line plot with two lines on one pair of
  axes, the upload rate and the download rate, with a legend that names them.
- Read the traffic and the memory of the core in the background all the time
  instead of when the overview page is opened, so the samples are already there
  when the page opens and the curve is not cut off when the page is left and
  opened again. The reader reads the address of the controller again on every
  attempt, so it finds the core again after it has been restarted.
- Say the unit of the traffic and the memory charts: the traffic is a rate per
  second, so the numbers carry `/s`, and the time axis of both charts labels
  only a few moments, so the labels of two minutes of samples do not run into
  each other.
- Show the connections of the core on the 连接 page: the core pushes its
  active connections over the WebSocket interface `/connections`, every second,
  and the page lists them in a table with the newest connection first. The
  columns are the establishment time, the source, the destination, the domain,
  the protocol, the chain of proxies, the rule that was hit and the traffic of
  the connection. The table scrolls virtually, so a core with hundreds of
  connections costs the same as one with ten.
- Show the logs in a table: the 程序日志 and the 内核日志 tabs both list their
  lines with the columns 时间 / 级别 / 来源 / 内容, and the level of a line is
  coloured, so an error is seen at once.
- Show the traffic and the memory of the core on the overview page: the core
  sends a sample of both every second, over the WebSocket interfaces
  `/traffic` and `/memory`, and they are drawn as two charts — the upload and
  the download rate, and the memory the core takes.
- Show the icons that were missing: the program registered only the default
  icon bundle of GPUI Kit, so every icon outside it — the crossed out refresh
  of a subscription that keeps out of the automatic update, and the icons of
  首页 / 订阅 / 分流策略 / 调试 in the sidebar — was never drawn. The bundle is
  a super set of the icons the program names, so the extra ones are embedded
  by hand now, and a test reads the icon names out of the source and checks
  that every one of them can be loaded.
- Split the log page into two tabs: 程序日志 shows the log file of the program
  and the files that were rotated away, 内核日志 shows the live log of the core.
  Each tab is refreshed on its own.
- Read the log of the core over its WebSocket interface (`GET /logs`) instead
  of its log file, so the lines arrive while they happen; the collection can be
  paused and resumed, and the connection is made again when the core drops it.
- Fill the log of the core with the lines that came before the connection, so
  a restarted core does not leave the page empty: the core does not send its
  log to a new subscriber, so the lines are taken from its log file.
- Show the logs the other way round, with the newest line on top.
- Use `clash.mate` as the User-Agent of a new subscription; it can be changed
  in the add bar and in the edit dialog, and every subscription keeps its own.
- Let a subscription keep out of the automatic update on its own: the edit
  dialog has an 自动更新 switch, a subscription that has turned it off shows a
  crossed out refresh icon after its name on its card, and it is left alone
  even while the program-wide 定期更新订阅 switch is on. The icon is drawn in
  the secondary text colour of the theme, which is the only one of them that
  every colour scheme keeps readable.
- Update the subscriptions that are due on their own, following the program-wide
  定期更新订阅 switch and the update interval; the worker was configured but
  never run before.
- Keep the application running in the menu bar (macOS) and the system tray
  (Windows) when the main window is closed: the window can be opened again from
  the icon, and only the "退出" item of its menu really quits the application.
- On macOS, take the Dock icon out together with the main window and bring it
  back when the window opens again, so the application behaves like a menu bar
  tool while no window is open.
- Redraw the node cards in the layout of Clash Verge: the name and the latency
  on the first line, the protocol and the UDP/XUDP tags on the second; an exit
  group shows the node it currently points at together with its type.
- Let the exit groups inside a policy group share one grid with the nodes, and
  give DIRECT and REJECT the same card, leaving out the information they do not
  have.
- Initialize the Git repository with ignore rules for build output and runtime
  data, normalized text files, and identifiable agent commits that follow
  `<type>(<scope>): <subject>` and update this changelog.
- Record the plan for the repository setup and the commit conventions in
  `docs/plans/git-repo-and-commit-conventions.md`.
