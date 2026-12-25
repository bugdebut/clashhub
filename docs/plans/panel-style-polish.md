# 面板样式与对齐优化

## 目标

优化菜单栏/tray 面板（`shell.panel`，`src/panel.rs`）的视觉层次、对齐与控件样式，不改变已有定位、控制动作与策略组功能：

1. 统一面板内边距与左右对齐基线，各功能区域之间加 1px 分隔线。
2. 顶部 IP 报告使用紧凑风险评分展示，减少 IP 被截断，信息区、控制区、策略组区视觉一致。
3. 模式选择使用 gpui-kit `ToggleGroup`（segmented、single、small），不再使用手写 div 选项。
4. 面板内所有按钮统一使用 `ButtonVariants::secondary()`；重载/重启两个按钮等宽铺满操作行。
5. 明确回答并核对“现在有没有显示延迟了”：面板延迟列在核心历史或共享延迟板有数据时显示 `N ms`，刚重启且未测速时为 `—`。

## 验收标准

- 面板宽 336、内边距 16、各功能区内容左右对齐（以内缩 8 的内容列对齐），IP 报告不再因风险徽标过宽而截断常见 IPv4 地址。
- 每个启用的数据项之后、控制区与策略组区之前都有 1px 主题边框色分隔线；分隔线宽度一致、不参与滚动。
- 控件区：
  - TUN 与系统代理各占一列，标签左对齐、开关右对齐；
  - 模式行左侧“模式”标签、右侧 `ToggleGroup`（规则/全局/直连），选中态由 `Toggle` 的 checked 驱动，点击调用 `controls::set_mode`；
  - 重载配置、重启核心为 secondary 按钮，等宽排列并带图标；
  - 状态行固定高度，错误红色/状态弱化色。
- 策略组标题与列表行左边缘对齐；列表行与详情行移除多余横向内边距，分隔线与行同宽；刷新、返回、测速按钮均为 secondary 图标按钮。
- `panel_height` 计入新增分隔线与间距，定位测试与高度测试更新并通过；`scripts/check.ps1` 四项门禁实际运行并记录退出码。
- 在隔离数据目录运行应用（浅色、深色各一次），截图确认样式与对齐，不触碰用户真实数据、服务、系统代理与 TUN。
- 更新 `docs/ui-map.md` 的 `shell.panel` 描述与 `CHANGELOG.md` Unreleased。

## 影响范围

- 区域 ID：`shell.panel`（不变）。
- 代码：`src/panel.rs`（布局、分隔线、控件样式、高度与单测）、`src/pages/components/ip_report.rs`（新增紧凑风险展示辅助，复用现有风险色与圆环；不改 `risk_with_band` 现有行为）。
- 文档：本计划、`docs/designs/panel-style-polish.md`、`docs/ui-map.md`、`CHANGELOG.md`。

## 风险

- 高度常量与真实渲染不一致会出现裁切：分隔线和间距必须计入 `panel_height`，并通过运行截图核对。
- `ToggleGroup` 的 `single` 会在点击已选项时把所有项清空，回调只在有选中项时切换模式，界面由状态重新渲染保持选中。
- secondary 按钮在浅色/深色主题下的可读性依赖主题 token，不额外写死颜色。
