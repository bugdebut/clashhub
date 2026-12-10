# 省电四项与代理守卫：设计

## 组件边界

| 模块 | 负责 |
|---|---|
| `src/tray.rs` | 菜单栏测速画不画（记住上次画过的数字）；托盘事件的等待；主窗口开/关时同步流量订阅。 |
| `src/features/core_stats/mod.rs` | `start`（幂等）/ `stop` / `sync(wanted)`：按需订阅两条流。 |
| `src/app.rs` | `stats_are_wanted` / `sync_core_stats`：谁需要流量。 |
| `src/features/system_proxy/mod.rs` | `ProxyRequest`、走服务的 `apply`、属于程序的守卫 `start_guard`。 |
| `src/features/system_proxy/watch.rs` | 动态存储的监听（macOS）。 |
| `src/features/core_service/service.rs` | `proxy <json>` 命令、连接来源的检查。 |

## 状态归属

- `StatsReader`：全局；`stop` 会停掉两条线程、丢掉任务、清空状态。
- `ProxyGuard`：全局；任务只在程序退出时结束。
- 菜单栏测速：`TrayTarget.painted`。

## 数据流

**网速按需**

```
主窗口开/关、面板开/关、浮窗开/关、菜单栏测速开关、每秒一次的自检
  → app::sync_core_stats(cx)
  → wanted = 主窗口开着 || 面板开着 || 浮窗开着 || 菜单栏测速开着
  → wanted ? core_stats::start(cx) : core_stats::stop(cx)
```

**代理守卫（macOS）**

```
程序启动 → system_proxy::start_guard(cx)
  → 先查一次（把程序没运行时被改掉的也改回来）
  → watch::watch()：动态存储的 run loop 源，睡到系统说代理设置变了
  → 收到信号 → 等 300 毫秒把重复的信号收齐 → matches_settings → 不一致就 apply_from_settings
  → apply → ProxyRequest → 服务没装就装 → send("proxy <json>")
```

监听建不起来（没有那些键、系统不接受）时退回定时检查，间隔取设置里的值，最小 5 秒。

**DNS**：守卫打开时，除了代理，还把每个启用网络服务的 DNS 保持为「程序配置 → 外网 DNS」里的地址（`wanted_dns_servers`，留空则不动）。读是每个服务一次 `networksetup -getdnsservers`，只把能解析成地址的行当作服务器（系统说「没有 DNS 服务器」时输出的是一句话）；写走服务（`dns <json>`）。监听多看一类键 `Setup:/Network/Service/[^/]+/DNS`，匹配不到也不算监听失败。

**兜底**：另有一条任务每 5 分钟调一次 `check_and_restore`，不管系统有没有说。设置页打开守卫开关时也会立刻调一次（`check_now`）。

## 恢复代理：不弹窗

**谁来做**：内核服务（root）。它由 launchd 常驻（`RunAtLoad` + `KeepAlive`），监听数据目录里的 `core-service.sock`，协议是一行命令、一行回答（`好` / `错`）。

**新命令**：`proxy <json>`，一行 JSON：

```json
{ "enabled": true, "pac": false, "host": "127.0.0.1", "port": 7890, "bypass": ["localhost"], "pac_url": "file:///…" }
```

服务端校验后才动手：

| 项 | 规则 |
|---|---|
| 连接来源 | `getpeereid` 得到的 uid 必须是数据目录的属主或 0，否则直接断开 |
| `host` | 必须是回环地址（`127.0.0.1` / `::1` / `localhost`） |
| `port` | 1–65535 |
| `pac_url` | 必须以 `file://` 开头，且路径在数据目录里 |

校验通过后按服务名逐个跑 `networksetup`（`macos::apply_direct`，不带提权）。

**DNS 归服务管，跟着 TUN 走**（2026-12-10 用户决定）：守卫不碰 DNS——它守的是代理（PAC / 固定地址）。服务每分钟自己查一遍：`runtime.yaml` 里 `tun.enable` 为真、且程序配置里的「外网 DNS」非空时，逐个网络服务比对 `networksetup -getdnsservers`，不一致就 `networksetup -setdnsservers`（只接受地址，`DnsRequest::is_safe`）。依据是 mihomo 文档：macOS 上 `dns-mode` 默认 `disabled`，且 `dns-hijack` 劫持不到发往局域网的 DNS 请求。服务的 `dns <json>` 命令去掉了。

**为什么必须收紧**：套接字原来是 `0666`，「对所有人开放」原本没问题，因为三条命令只能开关内核；能改系统代理之后，不收紧就等于把「把全机流量指向任意地址」的能力交给本机任何进程。

## 错误与空状态

- 守卫恢复代理失败：写日志，等下一次系统说变了再试。
- 服务连不上或回答「错」：写日志；`apply_over_service` 在服务没装时会先装，装不上就把错误交回去。
- 没人看流量时 `StatsReader.state` 清空；有人看时从头积累，图表从空开始。
- 监听失败：写一条警告，退回定时检查。

## 测试策略

- 菜单栏测速：`needs_painting(上次, 现在)` 纯函数。
- 流量按需：`nothing_is_read_when_nothing_shows_it`（停止后线程标志被清、任务被丢、状态清空）。
- 代理请求：`is_safe` 的两组用例（只能指向本机、PAC 只能是程序自己的）。
- 监听：`the_system_can_be_watched` 在本机真正建一次动态存储的监听（模式匹配不到键就失败，所以它也验证了模式是对的）。
- 端到端（未做）：真的改一次系统代理，看守卫是否动作；跑新包看服务是否执行 `proxy` 命令。

## 第二轮：闲置唤醒

| 唤醒源 | 原来 | 现在 |
|---|---|---|
| 卡死监视器 | 500 毫秒 | 2 秒 |
| 菜单栏测速定时器 | 1 秒 | 5 秒（自检），重画由样本驱动 |
| 流量搬运 | 空闲 500 毫秒轮询 | 阻塞等待（线程 + `futures` 通道） |
| 每条 ws 连接 | 1 秒读超时 | 3 秒 |
| `/memory` 流 | 总是订阅 | 只有主窗口或面板开着才订阅 |

`carry` 收 `futures` 通道，转发线程放在 `start` 里：这样测试可以在同一个线程上发样本，测试调度器不会因为别的线程唤醒它而判定不确定。`stats_are_wanted` 现在回答两件事——要不要读流量、要不要读内存。
