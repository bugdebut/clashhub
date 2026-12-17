# 设计：一键断开全部连接

## 内核接口（`src/features/mihomo_controller/mod.rs`）

- `close_all_connections(controller: &Controller) -> Result<(), String>`：
  URL 路径 `/connections`（不带 id），方法 `DELETE`，无请求体；本地端点用
  `request_over_local_with(..., Duration::from_secs(10), "DELETE", "")`，否则用 reqwest；
  状态码 ≥ 400 算失败，文案「内核没有断开全部连接：…」。
- `close_all_connections_now()`：用 `read_controller` 从运行时配置读控制器，再调上面那个。
- 复用而不是另写一套：请求的拼装、鉴权头、分块解码、204 的判定都走 `close_connection` 用过的那条路。

## 程序状态（`src/app.rs`）

- `ConnectionsPageState` 加一个字段：`closing: bool`（防连点；不存结果，页面不显示结果）。
- `App::close_all_connections(&mut self, cx)`：
  - `closing` 为真时直接返回；
  - `closing = true`、`cx.notify()`；
  - 起线程调 `close_all_connections_now()`，用通道把结果送回来；
  - `cx.spawn` 里轮询通道（100ms，与 `check_app_update` 同一套写法），拿到结果后 `this.update`：
    `closing = false`；失败 `warn` 写日志（`connections` 域，与单条断开一致）—— 页面什么都不写；
  - 任务存进 `_close_all_connections_task`，窗口关掉时随之取消，与别的后台任务一致。

## 连接页（`src/pages/connections.rs`）

按用户的反馈，按钮从页头挪到了表格上方、搜索框的右边，并且点完不说话：

- 按钮 `Button::new("connections-close-all")` 放在 `table()` 里那一行控件中 ✓：
  `.flex().items_center().gap_3().child(controls).when(tab == ACTIVE_CONNECTIONS_TAB, …)` ✓，
  也就是紧挨着「按关键字筛选」的输入框 ✓。
- 只在「活动连接」页出现 ✓：「已关闭连接」页的那些连接已经没了 ✓，没有东西可断 ✓；页头不再有它 ✓。
- `closing`（等内核回答）时禁用 ✓，`state.running == false`（内核没连上）时禁用 ✓；标签始终是「断开全部连接」✓。
- **执行之后不显示任何提示语** ✓：原来那行「内核已断开全部连接…」整段去掉 ✓，
  连 `note` / `note_failed` 两个字段也一并删掉 ✓；行没了就是结果 ✓，内核拒绝只 `warn` 进日志 ✓。
- 头部仍然是「标题 / 说明 / 状态 + 合计」✓，`connections-status` 这个 id 不动 ✓。

## 策略切换时断开全部连接（`application_settings`）

- 键 `close-connections-on-policy-change` ✓（`src/config/default.yaml` 的 `application` 段 ✓，默认 `false` ✓），
  `ApplicationSettings::close_connections_on_policy_change` / `set_close_connections_on_policy_change` ✓。
- 程序配置 → 应用组的最后一个字段 ✓，用现有的 `switch_field` ✓，开关状态就是这个键 ✓。
- 挂点只有一个：`App::select_group_member` 成功之后 ✓（分流策略页手点成员走这里 ✓）。
  打开着的时候调 `App::close_all_connections(cx)` ✓ —— 与连接页那个按钮同一条路 ✓、同一个防连点 ✓。
- 只挂**手动切换成员**：换预设 ✓、改策略定义 ✓、订阅更新 ✓ 都不触发 ✓。
  那些路径本来就会重载配置 ✓，再叠一次「断开全部连接」只会让用户意外 ✓。

## 为什么不要确认框

用户要的是「一键」。这个动作的影响面就是「连接断一下，重连后重新匹配规则」，
比它更细的做法（右键断开某一条）已经在表格里，加确认只会把一键的路径变长。
页面不写结果，断开之后行直接消失 —— 这就是反馈。

## 测试

- `mihomo_controller`：假服务器收一次请求，断言请求行是 `DELETE /connections HTTP/1.1`、
  带 `Authorization: Bearer`、没有 `content-length`（无请求体）、204 → `Ok(())`；
  500 → `Err`，文案里有「全部连接」。
- 渲染测试：按钮在「活动连接」页画出来、没有内核时禁用 ✓；把读取器置成内核在线后可用 ✓；
  切到「已关闭连接」页后找不到这个按钮 ✓；程序配置页画出了「策略切换时断开全部连接」开关且可用 ✓。
- 默认值：`application` 段里 `close-connections-on-policy-change` 是 `false` ✓。
- 「切换策略后确实断开」这一步要真机换一次策略才会发生 ✓，会把用户的连接断掉 ✓，所以没有自动化 ✓。
