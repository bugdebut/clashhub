# 启动内核卡顿（节点页）

## 目标
在节点页点「启动内核」时不再卡顿；启动中效果保持。

## 验收标准
1. 内核启动后，界面不再因为后台读取器而连续整窗重绘。
2. 内核没跑时，读取器重试失败不再每秒触发整窗重绘。
3. 表格只在内容变化时重画。
4. 节点表在只有延迟变化时也会更新（现在会漏掉）。
5. 门禁全绿。

## 影响的页面与区域
- `page.nodes`（节点表、启动内核按钮）
- `page.connections`、`page.logs`、`page.policy_groups`（同一套刷新逻辑）
- `shell.status_bar`（流量与内存，每秒更新，保留）

## 证据
- `%APPDATA%\clashhub\logs\clashhub.log`：08:58:36 内核启动后，08:58:44 起每帧 35–45 ms、每秒数帧的 `[hang]` 记录。
- 真实数据测量（临时测试，已删）：131 个节点，`list_nodes` 2.4 ms、`nodes_for_tab` 0.5 ms、`set_rows` 0.2 ms —— 不是数据量问题。
- 代码：`start_core_log` / `start_connections` / `start_core_stats` 三个循环对每条事件都调用 `cx.refresh_windows()`；读取器连不上时每 2 秒重试一次，每次都发 `Error` 事件。
- 代码：`pages/nodes/mod.rs`、`pages/connections.rs`、`pages/logs.rs` 每帧无条件 `cx.notify()` 表格实体。

## 步骤
1. 测试先行：三个表格的 `set_*` 返回「是否变化」；`Page` 是否需要连接/日志数据的纯函数。
2. 三个读取循环：一批事件应用完后只刷新一次；状态没变就不刷新；页面看不到的数据不刷新。
3. 三个表格：只在变化时 `cx.notify()`；节点表把延迟算进变化判断。
4. 门禁：fmt、check、test、clippy。
5. 重新构建 debug 版，用日志对比帧数。

## 风险
- 页面切换后要读到最新状态：状态仍然照常写入，只是省掉重绘；切页本身会重绘。
- 策略视图页读连接数，刷新条件要包含它。
