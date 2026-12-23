# 面板样式与对齐优化设计

## 1. 布局骨架与分隔线

`panel.rs` 根容器保持竖排，但把原来只靠 `gap(GAP_BETWEEN)` 分隔改为显式分区分隔：

- 常量：`WIDTH = 336.0`、`PADDING = 16.0`、`SECTION_PADDING = 8.0`、`GAP_BETWEEN = 8.0`、`DIVIDER_HEIGHT = 1.0`。
- 根容器 `flex_col().gap(GAP_BETWEEN).px(PADDING).py(PADDING).bg(theme.background).rounded(theme.radius_lg)`。
- 渲染顺序：对每个启用数据项输出 `div().px(SECTION_PADDING).child(item_view(...))`，其后追加一条 `section_divider(cx)`（`h(px(1.)).w_full().flex_shrink_0().bg(theme.border)`）；然后输出 `px(SECTION_PADDING)` 包裹的 `controls_view`，再一条分隔线，最后是 `px(SECTION_PADDING)` 包裹的 `groups_view`。
- 这样 n 个数据项时有 n+1 条分隔线（数据项之间、数据项与控制区之间、控制区与策略组之间），所有内容列统一内缩 `PADDING + SECTION_PADDING = 24`。
- 高度：`panel_height = PADDING*2 + Σitem_height + CONTROLS_HEIGHT + GROUPS_HEIGHT + (n+1)*DIVIDER_HEIGHT + GAP_BETWEEN*(2n+2)`。窗口高度与根容器内容高度一致。
- 单测更新 `the_panel_has_room_for_the_controls_and_the_policy_groups` 的高度公式；原有锚定测试继续使用 `WIDTH` 常量。

## 2. IP 报告：紧凑风险展示

`ip_report.rs`：

- 抽出私有 `risk_circle_with_size(report, cx, size)`，原 `risk_circle` 调用 56px，保持仪表盘/详情页外观不变。
- 新增 `pub fn risk_compact(report, cx)`：左侧风险等级文字用 `text_sm().font_semibold()` 与风险色，右侧 `risk_circle_with_size(..., 40.)`；`gap(px(6.))`，`flex_shrink_0`。
- `panel.rs::report_view` 顶部行改用 `ip_report::risk_compact`，IP 使用 `text_xl().font_semibold().truncate()`，在 336 宽面板中常见 IPv4 不再被截断。
- 位置行继续使用国旗、`text_xs` 地点、用途徽标和右侧 IPOK 品牌，保持两端对齐。

## 3. 控制区（controls_view）

固定高度仍为 `CONTROLS_HEIGHT = 120`，行间距由 `justify_between` 分配：

1. 开横行：两列等宽（`flex_1`），每列 `justify_between`：左侧 `text_xs` 标签（开启用 `foreground`，关闭用 `muted_foreground`），右侧 `Switch::new(id).small().checked(..).disabled(busy).accessibility_label(label)`；点击分别调用 `controls::set_tun` / `controls::set_system_proxy`。
2. 模式行：左侧“模式”`text_xs` 标签，右侧 `ToggleGroup::new("panel-mode-group").segmented().single().small().disabled(busy).accessibility_label("核心模式")`，子项为 `Toggle::new(format!("panel-mode-{}", mode.as_str())).label(mode.label()).checked(state.mode == Some(mode))`；`on_click(checks)` 找唯一为真索引映射回 `CoreMode::ALL` 并调用 `controls::set_mode`。
3. 操作行：两个等宽 `flex_1` 容器各放一个 `Button::new(...).secondary().small()`，重载配置带 `RefreshCw` 图标，重启核心带 `RotateCw` 图标，保留 loading/disabled 与点击动作；按钮 `w_full()` 铺满各自半栏。
4. 状态行：固定 `h(px(16.))`、`flex().items_center()`，内部截断文本；有错误用 `danger`，否则 `muted_foreground`。

## 4. 策略组区

- `groups_view` 标题行与列表/详情行保持同一内容列；刷新按钮改为 `.secondary().small()`。
- `group_list_view` 的组行移除 `.px_2()`，保留 `.py_1p5()` 与圆角 hover 背景，使其左边缘与标题“策略组”及上方各区块对齐；组间分隔线改用统一 `section_divider` 样式（行与分隔线同宽，滚动容器内 `gap_1` 保持不变）。
- 空/错误文本保持左对齐；延迟文字与 `›` 在右侧对齐。
- `group_detail_view` 返回与测速按钮改为 `.secondary().small()`；成员行移除 `.px_2()`，名称与标题左对齐，右侧延迟/✓ 对齐；保留选中强调与切换中状态。

## 5. 延迟显示核对

面板组行的延迟来自 `groups::build_groups`（核心 `/proxies` 中当前成员的 `history` 最新延迟）与共享延迟板 `board::snapshot()` 的覆盖；打开面板读取 `GET /proxies`，测速走 `GET /group/{group}/delay` 并发布到延迟板。因此：

- 有测速历史/共享结果时显示 `88 ms` 等并按延迟档位着色（Fast/Medium/Slow）。
- 刚重启核心且尚未测速、核心历史为空、共享板为空时显示 `—`（不是缺失列）。
- 本次样式改动不改变延迟来源与测速流程；运行核对时记录当前宿主实际显示。

## 6. 验证

- `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、`cargo clippy --all-targets --all-features -- -D warnings` 通过 `scripts/check.ps1` 运行并记录退出码。
- 用隔离 APPDATA + fake-core 或隔离核心运行应用，分别切换浅色/深色主题，截取面板（从浮窗触发）确认分隔线、控件对齐、Toggle 模式、secondary 按钮与 IP 完整显示；不触碰真实宿主数据与系统代理。
