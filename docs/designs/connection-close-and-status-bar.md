# 设计：连接页断开连接，状态栏的开关与状态

## 内核接口（`src/features/mihomo_controller/mod.rs`）

- `close_connection(controller, id) -> Result<(), String>`：
  `DELETE /connections/{encode_uri_component(id)}`，和 `select_member` 一样分两条路
  （本地端点用 `request_over_local_with`，否则用 reqwest），状态码 ≥ 400 算失败。
- `close_connection_now(id)`：读运行时配置里的控制器，再调上面那个。

## 程序（`src/app.rs`）

- `App::close_connection(id, cx)`：起一个线程调用 `close_connection_now`，失败写日志
  （`connections` 域）。断开成功与否都只影响内核，下一次快照里自然能看到。

## 连接页（`src/pages/connections.rs`）

- `ConnectionsDelegate::render_td` 知道行号和连接 `id` ✓，所以右键菜单挂在单元格上：
  `cell_text(...).context_menu(|menu, _, _| menu.item(PopupMenuItem::new("断开连接")...))`。
- 菜单项点击时取 `app_entity` 再调 `App::close_connection`。

## 状态栏（`src/ui/status_bar.rs`）

- 签名从 `render(current_page, cx)` 改成 `render(app, current_page, cx)`（外壳传入程序）。
- 左边：TUN 开关 + 「开/关」，系统代理开关 + 「开/关」。
  写入用的是设置页同一套：`MihomoSettings::set_bool(cx, "tun.enable", …)`、
  `ApplicationSettings::set_system_proxy(cx, …)`。
- 右边：IP 评分（`CleanIpState.report.score`，没有时写「IP 未检测」）、内存和流量
  （`core_charts::memory_text` / `traffic_text`，和概览页同一套文字）。
- 原来的「就绪」「当前页面：…」去掉：状态栏现在放的是状态，不是导航信息。

## 测试

- `close_connection` 的请求行与鉴权头。
- 其余是界面与后台线程，沿用现有的状态，不新增测试。
