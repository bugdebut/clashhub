# 内核代理信息与界面打磨（8 条）

## 规划

**目标**（用户列的 8 条）

1. 节点与策略组的信息改从 mihomo 的 `GET /proxies` 取**最新一条延迟** ✓；节点补 `udp/uot/xudp/tfo/mptcp/smux/alive` ✓，分组补 `now/emptyFallback/fixed` ✓。
2. datatable 与 table 的单元格内容**垂直居中** ✓。
3. 测速字段改成**纯文字** ✓，测速时显示灰色的「测速中...」✓。
4. 策略组与出口组左边的树显示 `now` 或 `fixed` ✓；树与表格都要有测速 ✓。
5. 策略视图不再每帧重算 ✓，显示**完整的入口—出口链路** ✓，链接去向不再显示 ✓。
6. 连接页加一个**已关闭连接**标签页 ✓。
7. 内核管理页的内核服务加**重启** ✓；运行设置加「退出程序时也退出服务」开关 ✓。
8. 状态栏不随文字长度跳动 ✓；上传下载速度与 IP 评分上色 ✓。

**根因与现状**（读代码与官方 API 文档查证）

- `GET /proxies` 的公共字段：`name/type/udp/uot/xudp/tfo/mptcp/smux/alive/history/extra/interface/routing-mark/provider-name/dialer-proxy` ✓；
  策略组另有 `now/all/testUrl/hidden/icon/emptyFallback/expectedStatus/fixed` ✓（见 <https://wiki.metacubex.one/api/#proxies> ✓）。
- 现在 `mihomo_controller::parse_selections` 只留 `now` ✓，其余全丢 ✓；节点页的延迟**全部来自数据库**（上次测速的结果 ✓），
  内核自己测出来的 `history` 最后一条**被丢掉** ✓。
- 表格控件来自 `gpui-component` ✓，`DataTable` 的单元格容器是普通块级 div ✓（没有 `items_center` ✓），
  而 `render_td` 返回的元素是单元格的直接子元素 ✓ → **可以在本仓库里改** ✓，不用改 crate ✓。
- 策略视图的 `flow_chart::Plot::prepaint` **每帧**重算布局与文字宽度 ✓ → 这就是「延迟渲染」的来处 ✓。
- 内核服务**已经实现** `restart` 命令 ✓（`core_service/service.rs` 的 `answer_for` ✓），程序从来没发过 ✓。
- 程序退出时**什么都不停** ✓（内核与服务都继续跑 ✓）。

**验收标准**

1. 节点页的延迟显示内核 `/proxies` 里的最新值 ✓；内核没有测过时用数据库里的上次结果 ✓。
2. 节点页多出 7 个能力列 ✓；策略组的树行显示 `now` 或 `fixed` ✓。
3. 所有表格单元格的内容垂直居中 ✓。
4. 测速字段是纯文字 ✓；测速时是灰色的「测速中...」✓。
5. 树的右键菜单与成员表都有测速 ✓。
6. 策略视图的链路是入口→策略组→出口分组→节点 ✓；链接上不再写去向 ✓；布局不再每帧重算 ✓。
7. 连接页有两个标签页 ✓，第二个是已关闭的连接 ✓。
8. 内核服务有重启按钮 ✓；退出程序时能按开关把内核服务停下来 ✓。
9. 状态栏的三个数字块宽度固定 ✓；速度与评分有颜色 ✓。
10. 四道门禁全绿 ✓。

**受影响 ID**

`page.nodes` ✓、`page.policy-groups` ✓、`page.connections` ✓、`page.core` ✓、`shell.status_bar` ✓、
`page.logs` ✓、`page.tests` ✓（表格的单元格居中）。没有新增页面或区域 ✓。

**改动范围**

| 需求 | 文件 |
|---|---|
| 1 数据 | `src/features/mihomo_controller/mod.rs`、`src/features/subscription_manager/nodes.rs`、`src/features/policy_groups/mod.rs`、`src/app.rs` |
| 2 居中 | `src/pages/components/data_table.rs` + 各个 `render_td` 所在页 |
| 3 测速文字 | `src/pages/nodes/table.rs`、`src/pages/policy_groups/tree_table.rs` |
| 4 树 | `src/pages/policy_groups/{tree_table,groups,exits}.rs` |
| 5 策略视图 | `src/pages/policy_groups/{view,flow_chart}.rs` |
| 6 已关闭连接 | `src/features/core_stats/{mod,connections}.rs`、`src/pages/connections.rs`、`src/app.rs` |
| 7 服务 | `src/pages/settings/{core,state}.rs`、`src/features/application_config/mod.rs`、`src/config/default.yaml`、`src/tray.rs` |
| 8 状态栏 | `src/ui/status_bar.rs`、`src/pages/components/core_charts.rs` |

**风险**

- 并行改同一份文件会打架 ✓ → 文件归属在 `docs/designs/proxies-and-ui-polish.md` 里定死 ✓。
- `Selections = HashMap<String,String>` 这个类型被 `features/cleanip`（上一轮的出口守望）用着 ✓ → 改成结构体时两边一起改 ✓。
- 关闭程序时停内核服务要提权 ✓ → Windows 上结束计划任务要管理员 ✓ → 这里只做「让服务把内核停掉」✓（服务自己停 ✓），
  不结束服务本身 ✓，免得退出时弹密码 ✓。
- macOS 上本机不能编译验证 ✓（CI 在 macos-latest 上跑 ✓）。

## 设计

见 `docs/designs/proxies-and-ui-polish.md`。

## 文档

`README.md`、`docs/ui-map.md`、`docs/architecture.md`、`CHANGELOG.md` ✓。
