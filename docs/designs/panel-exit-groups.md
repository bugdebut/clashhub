# 面板出口组当前节点、单独测速与节点子菜单设计

## 1. 数据模型（`features/panel/groups.rs`）

- 新增 `PanelNode { name, delay: Option<u64>, alive: bool }`。
- `PanelMember` 增加 `is_group: bool`、`current: Option<String>`、`nodes: Vec<PanelNode>`；普通节点上 `is_group=false, current=None, nodes=[]`。
- `group_from_proxy`：组成员在 `by_name` 里能找到且 `CoreProxy::is_group()` 为真时，标记 `is_group=true`，`current = target.fixed.or(target.now)`（mihomo 对 url-test 的 `PUT /proxies/{组}` 写入 `fixed`，优先显示；`mihomo_controller` 解析 `/proxies` 时把空字符串的 `now`/`fixed`/`emptyFallback` 归一为 `None`，因为没有固定节点时 mihomo 写的是 `"fixed": ""`），`nodes` 按 `target.all` 顺序生成；成员延迟取当前节点延迟，缺失时回退出口组自身延迟。顶层策略组的 `current` 同样改为 `fixed.or(now)`。
- `overlay_records`：更新成员延迟时，若成员是出口组，也把延迟覆盖到 `member.nodes`；若板里没有该出口组自身记录但当前节点有记录，则出口组延迟跟随当前节点；策略组延迟仍取选中成员延迟（否则回退组自身记录）。
- `apply_selection`：先按顶层策略组名匹配（原逻辑）；否则在所有成员的嵌套组中匹配 `group_name`，更新该组成员 `current` 与延迟（取所选节点延迟），若它是父组选中成员则同步父组延迟。
- 新增 `PanelSelecting { group, member }`，`PanelGroupsState.selecting: Option<PanelSelecting>`，用于区分“给策略组选成员”与“给出口组选节点”。
- `PanelGroupsState.testing` 从 `Option<String>` 改为 `Vec<String>`：每个测速目标单独记录、各自发请求，同一目标正在测速时忽略重复点击；测速结果不再受 `seq` 刷新代际牵连（结果写入共享延迟板后由 `apply_board` 覆盖当前分组）。
- 新增 `find_test_target(groups, name) -> Option<TestTarget { name, members, current }>`：先找顶层策略组，再找任意成员里 `is_group && name == name` 的出口组（成员为其 `nodes`）；`test_group` 与新增的 `test_exit` 共用内部 `test_named`，对目标调用现有 `test_group_delay`（`GET /group/{name}/delay`），结果用 `group_records` + `group_own_record` 发布到共享板并 `send_latency` / `apply_board`。
- 新增 `group_current_label(group) -> String`：无 current → “未选择”；选中的成员是出口组且有 current → “成员 · 当前节点”；否则 “成员”。

## 2. 界面（`src/panel.rs`）

- 成员行高度统一为 `MEMBER_ROW_HEIGHT = 44.0`（`MEMBER_ITEM_HEIGHT = 48.0`），保持 `uniform_list` 与滚动条留白列结构。
- 行结构：外层行（hover/选中背景、圆角）→ 可点击内容区（`flex_1`，点击调用 `groups::select_member(cx, 策略组, 成员)`，带“切换中…”/延迟/✓）→ 出口组行追加两个 small secondary 图标按钮：
  - 单独测速：`IconName::Gauge`，`loading` 显示正在测速，只禁用自身按钮（其他出口组/头部的测速按钮保持可点），点击 `groups::test_exit(cx, 出口组名)`。
  - 节点菜单：`IconName::ChevronDown`，`Button::dropdown_menu`（gpui-kit `DropdownMenu` + `Popover` + `PopupMenu`），菜单直接列出 `member.nodes` 的节点（`PopupMenuItem::new(节点名).checked(节点 == current)`），点击 `groups::select_member(cx, 出口组名, 节点名)`（`PUT /proxies/{出口组}`）；节点为空时显示禁用的“没有可选的节点”。菜单里不放“单独测速”项，单独测速由行内的测速图标按钮完成。
- 出口组行内容区左侧为两行（名称 + `当前：<current>`），普通节点行保持单行；文本 `min_w_0` + `truncate` 防溢出。
- 列表行与详情标题的“当前：…”改用 `groups::group_current_label`。
- 菜单构建闭包捕获 `Arc` 之外的克隆数据（节点列表、当前节点、出口组名）以满足 `'static + Fn`；按钮点击与菜单项回调调用 `cx.stop_propagation()`，行点击只挂在左侧内容区，避免点按钮误触策略组切换。

## 3. 测试与验证

- `groups.rs` 单测：
  - 构建嵌套出口组字段（`is_group`、`current`、`nodes` 延迟）与 `fixed` 优先。
  - `apply_selection` 对嵌套出口组节点与父组延迟的更新。
  - `overlay_records` 更新出口组节点延迟、当前节点延迟回填与无变化幂等。
  - `find_test_target` 顶层/嵌套解析与 `group_current_label`。
- `panel.rs` 单测：成员行高度公式与滚动留白断言随新常量更新。
- 运行 `scripts/check.ps1` 并记录四项退出码。
- 隔离 `.tools/verify/appdata` 启动调试构建，从浮窗右键打开面板，展开“默认节点”，核对出口组行当前节点、单独测速与“选择节点”子菜单（选节点后核心 `fixed/now` 与面板显示更新）；截图覆盖深色/浅色。验证后停止隔离进程、恢复真实注册表。
