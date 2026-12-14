# 连接页一键断开全部连接

## 规划

**目标**

连接页加一个「断开全部连接」，一次把内核当时的所有连接都断开，让之后的流量重新按规则匹配策略。

**现状**

- 连接页只有表格单元格上的右键「断开连接」：`DELETE /connections/{id}`，一条一条来。
- 内核接口层只封装了单条 `close_connection` / `close_connection_now`。
- 想让流量重新过一遍规则时，现在只能一条条点，或者重启内核 —— 后者会把内核停一下，TUN 和系统代理一起抖。

**先看 mihomo 自己的做法**

`hub/route/connections.go` 里的连接路由（`v1.19.35` 与 `Alpha` 相同）：

```go
r.Get("/", getConnections)          // 快照 / WebSocket
r.Delete("/", closeAllConnections)  // 一次关掉全部
r.Delete("/{id}", closeConnection)  // 关一条
```

`closeAllConnections` 在内核里遍历自己的 tracker 表逐个 `Close()`，最后 `render.NoContent`（204）。
所以**有更好的做法**：直接 `DELETE /connections`，一次请求，不用带 id。与逐条删除相比：

1. 只走一趟本地套接字 / 命名管道，不是 N 趟；
2. 不需要界面上的 id 列表，也就不会因为列表过期而漏掉某条；
3. 快照之后、点击之前新开的连接也一起关掉 —— 逐条删会漏掉那一秒里新开的连接。

chi 的 `Mount` 对不带尾斜杠的路径也注册了处理函数（`/connections` 与 `/connections/` 都在），
所以 `DELETE /connections` 直达子路由，不会 301 到带斜杠的地址。

**做法**

- `mihomo_controller`：加 `close_all_connections(controller)` 与 `close_all_connections_now()`，
  方法 `DELETE`、路径 `/connections`、无请求体，两条路（本地端点 / HTTP）与 `close_connection` 一致。
- `App`：加 `close_all_connections(cx)`，后台线程 + 通道，结果写进连接页的状态。
- 连接页：头部右侧加按钮「断开全部连接」，内核没连上时禁用，进行中显示「正在断开…」，
  最后一次的结果写在按钮旁。

**验收标准**

1. `close_all_connections` 有单测：请求行是 `DELETE /connections`（不带 id）、带 Bearer 鉴权、没有请求体；
   204 算成功；500 报错且文案说明是「全部连接」。
2. 连接页头部有「断开全部连接」，内核没连上时是禁用的；点了之后活动连接在下一秒的快照里清空，
   并出现在「已关闭连接」里。
3. 四道门禁通过（`cargo fmt --check`、`cargo check --all-targets`、`cargo test`、`cargo clippy -D warnings`）。
4. 文档：`docs/ui-map.md` 的 `page.connections`、`CHANGELOG.md`；新增本文件与 `docs/designs/connections-close-all.md`。

**风险**

- 断开是内核的动作，页面要等下一次快照（每秒一次）才看到行消失。
- 「重新匹配策略」只对**重新建立的连接**成立：不重连的程序不会换策略。按钮只说「让内核断开现有连接」，
  不说「所有流量立刻换策略」。

## 后续调整（按用户的反馈）

**1. 按钮挪到「活动连接」页的搜索框旁边，并且不再显示提示语**

- 原来按钮在页面头部 ✓，点完在按钮旁写一行「内核已断开全部连接…」✓。现在：按钮跟着表格走 ✓ ——
  只在「活动连接」页出现在搜索框右边 ✓（那一页的连接才是它能断的 ✓），「已关闭连接」页不显示 ✓。
- 执行之后**不显示任何提示语** ✓：行没了就是结果 ✓；内核拒绝只写日志 ✓。
- 仍保留防连点 ✓：等内核回答时按钮禁用 ✓（标签不变 ✓，不做「正在断开…」这种字样 ✓）。

**2. 程序配置增加「策略切换时断开全部连接」开关**

- 新键 `close-connections-on-policy-change` ✓，默认关 ✓，在程序配置 → 应用的最后一个字段 ✓。
- 打开之后 ✓，在分流策略页手动切换策略组成员成功时 ✓，同一个后台流程里叫内核断开全部连接 ✓
  （复用 `close_all_connections` ✓，也就是 `DELETE /connections` ✓），之后新建的连接按新成员匹配 ✓。
- 只挂在**手动切换成员**这一条路上 ✓：换预设 ✓、改策略定义 ✓、订阅更新 ✓ 都不触发 ✓（那些路径会重载配置 ✓）。

**这一轮的验收标准**

1. 「断开全部连接」只在「活动连接」页、搜索框右边 ✓；页头和「已关闭连接」页都没有 ✓。
2. 点完没有任何提示语 ✓，只有连接消失 ✓；内核拒绝只进日志 ✓。
3. 程序配置 → 应用有「策略切换时断开全部连接」开关 ✓，默认关 ✓，值写进 `application.yaml` ✓。
4. 打开开关后，手动切换策略组成员成功会接着断开全部连接 ✓。
5. 四道门禁通过 ✓。
