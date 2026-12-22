# 菜单栏面板：IP 信息下方增加策略组菜单

## 目标

用户不打开主窗口，在菜单栏 / 托盘图标弹出的面板里，于 IP 综合报告（以及已启用的流量、内存）下方看到策略组菜单，能够：

1. 查看策略组列表（仅可手动选择的 `Selector` 策略组，按 `runtime.yaml` 的 `proxy-groups` 顺序排列），每组显示当前成员与其延迟；
2. 点开一个策略组，查看成员列表（名称、延迟、当前标记）；
3. 在组内执行测速（调用内核 `/providers/proxies/{group}/healthcheck`，并刷新延迟）；
4. 点击成员切换出口（调用内核 `PUT /proxies/{group}`），成功后刷新 IP 报告并按设置断开连接。

## 验收标准

- 面板打开时自动在后台读取策略组；不阻塞绘制线程。
- 面板下方固定高度的「策略组」区块始终显示：顶部标题与刷新按钮；列表 / 组详情两种视图。
- 列表行显示组名、`当前：<成员>`（无选择时写「未选择」）、当前成员延迟；
- 组详情显示返回按钮、组名、测速按钮、当前成员、可滚动成员列表；当前成员有强调色与 ✓ 标记；
- 测速中按钮显示加载态，并禁止重复测速；失败在区块内显示原因并写日志；
- 切换中显示「切换中…」并禁止重复切换；失败显示原因；成功立即乐观更新当前成员，再后台刷新策略组并触发 IP 报告自动刷新；设置 `close-connections-on-policy-change` 打开时断开全部连接；
- 空态 / 加载 / 错误（含内核未启动）都有明确文案；
- 关闭面板不保留展开状态（下次打开回到列表），后台任务可安全完成。

## 受影响 UI 区域 ID

- 新增 `shell.panel`（菜单栏面板，别名：托盘面板、IP 综合报告面板、IP信息面板），源文件 `src/panel.rs`；同步 `ui-regions.json`、`docs/ui-map.md`。
- 不改 `page.settings` 的面板项目开关（`panel-items` 仍只控制 IP 综合报告 / 流量 / 内存，策略组始终显示）。

## 涉及模块

- 新增 `src/features/panel/groups.rs`：面板策略组数据模型、排序过滤、延迟格式化、宿主全局状态 `PanelGroupsState`、后台刷新 / 测速 / 切换。
- `src/features/panel/mod.rs`：导出 `groups` 子模块。
- `src/panel.rs`：面板高度与「策略组」区块渲染；`open` 时折叠并刷新。
- 文档：`docs/ui-map.md`、`ui-regions.json`、`docs/architecture.md`、`docs/features-detail.md`、`CHANGELOG.md`。

## 测试

- 纯逻辑单测：`group_order` 解析；`build_groups` 过滤 `Selector` / 排除 `GLOBAL` / 按 runtime 顺序排序与未知组兜底 / 当前成员与延迟；`overlay_provider_delays`；`apply_selection`；`delay_label`；`panel_height` 计算。
- 门禁：`scripts/check.ps1` 四项（fmt / check / test / clippy）退出码如实报告。

## 验证记录

- `scripts/check.ps1` 总退出码 0：`cargo fmt --check` 0、`cargo check --all-targets` 0、`cargo test` 0（918 通过 / 0 失败 / 2 忽略）、`cargo clippy --all-targets --all-features -- -D warnings` 0；工具链 stable-x86_64-pc-windows-msvc / rustc 1.100.1。
- 新增单测：`features::panel::groups::tests` 6 条（runtime 顺序解析、不可读 runtime、Selector 过滤与排序、乐观选择、provider 延迟覆盖、延迟文案）、`panel::tests::the_panel_has_room_for_the_policy_groups` 1 条。
- 未验证：真机面板测速与切换交互（未重建 dist，未触碰正在运行的 ClashHub / 内核服务 / mihomo 进程）；macOS/Linux 未运行门禁。

## 风险

- 策略组数量或成员数量可能很多（例如 AI专用 约 100 个成员），测速可能持续数十秒：在后台线程执行、超时按成员数分轮计算，面板保持可关闭；
- 面板与主窗口分属不同进程，主窗口若同时打开其已显示的选中项不会主动收到面板切换事件，但每次从内核读取仍一致；
- 不在真机重启现有 ClashHub / 内核服务 / mihomo 进程，验证限于单测与门禁。
