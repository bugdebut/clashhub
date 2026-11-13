# 日志用标准 logger、内核日志的时间带日期、订阅卡片的图标、节点页不弹提示、打包脚本

## 1. 组件边界

| 模块 | 职责 | 依赖 |
| --- | --- | --- |
| `src/features/logging/` | 程序的日志：标准 logger 的实现、行的格式、轮转、读回来 | `log`、`features/application_config` |
| `src/features/core_logs/` | 内核日志的一行是什么：时间（日期加时分秒）、级别、文本 | `features/core_ws`、`features/logging` |
| `src/pages/logs.rs` | 日志页：两个 tab、表格的列与排序 | `features/logging`、`features/core_logs` |
| `src/pages/subscriptions/mod.rs` | 订阅卡片 | `features/subscription_manager` |
| `src/pages/components/node_card.rs` | 节点卡片（节点页与分流策略页共用） | `features/node_latency` |
| `scripts/` | 各平台的打包 | 只用 cargo 与系统的工具 |

## 2. 状态归属

- 程序的日志是文件（`features/logging/writer.rs` ✓），轮转的规则在程序配置里 ✓。
- logger 本身是全局的（`log::set_boxed_logger` ✓，整个程序一个 ✓）。
- 内核日志的行在一个全局里（`features/core_logs::CoreLogReader` ✓）。
- 订阅卡片和节点卡片不存自己的状态 ✓。

## 3. 日志的写法与读法

程序用标准的 `log` crate 写日志（ADR 0027 ✓）：

```rust
pub fn info(scope: &'static str, message: &str) {
    log::info!(target: scope, "{message}");
}
```

来源就是 target ✓，所以调用处的来源必须是固定的名字 ✓。

行由一个 logger 写进程序一直用的那个日志文件 ✓，格式只有这一处写 ✓：

```text
2026-11-14 00:59:39.049 INFO  [subscription] 订阅已更新
```

- 时间是两段（第二段带毫秒 ✓）：毫秒让同一秒里的几行分得出先后 ✓。
- 级别是一个词 ✓。
- 来源在方括号里 ✓。
- 其余是消息 ✓。

读回来的时候按这个固定的样子拆 ✓；拆不出来的一整行当消息 ✓（不丢东西 ✓）。
旧格式的行（没有毫秒 ✓）照旧能读 ✓。

## 4. 内核日志的时间

内核写日志文件时写的是完整时间（`2026-11-09T13:40:54.893579000+08:00` ✓），
从内核实时来的行只有时分秒 ✓。所以：

- 文件里的行保留内核写的日期 ✓。
- 实时来的行补上今天的日期 ✓（这一行就是刚来的 ✓）。
- 两边写法一样 ✓，时间列是「日期 时间」✓，字符串的顺序就是时间的顺序 ✓。

内核的文件和实时流说的是同一行 ✗（一个带那天的日期、一个带今天的日期 ✗），
所以认「同一行」的时候只比时分秒 ✓。

## 5. 订阅卡片的图标

| 原来 | 现在 |
| --- | --- |
| 本地 | 文件图标（悬停说「本地订阅」） |
| 已用完 | 圆形警示图标（悬停说「已用完」） |
| 已过期 | 三角警示图标（悬停说「已过期」） |
| N 个节点 | 网络图标 + N |
| 更新于 … | 刷新图标 + 时间 |
| 到期 … | 日历图标 + 日期 |

图标用的是默认图标包里的（`gpui-kit-assets` ✓，程序里有测试检查每个图标都拿得到
✓），所以只能用那 106 个里的 ✓。

## 6. 节点页不弹提示

延迟那一块的 hover card（说明是从哪个内核来的、失败的原因）去掉 ✓：节点页上悬停
延迟只该看数字 ✓。点它测速照旧 ✓。卡片是节点页和分流策略页共用的 ✓，所以两边都
一样 ✓。

## 7. 打包脚本

| 平台 | 脚本 | 产物 |
| --- | --- | --- |
| macOS | `scripts/build-macos-app.sh` | `dist/Yanet-Clash.app`（应用包 + 临时签名） |
| Windows | `scripts/build-windows.ps1` | `dist/Yanet-Clash-<版本>-windows-x86_64.zip` |
| Linux | `scripts/build-linux.sh` | `dist/yanet-clash-<版本>-linux-x86_64.tar.gz` |
| Linux | `scripts/install-linux.sh` | 装到 `/usr/local/bin` 与 `/usr/share` |

每个脚本开头先查环境 ✓：缺什么就说什么、怎么装，然后停下 ✓（ADR 0028 ✓）。

## 8. 错误与空状态

- 日志装不上 logger：程序不写日志，有提示 ✓。
- 内核日志的行没有时间：时间那一列空着 ✓。
- 订阅的图标：站点的品牌图标没下载过时只有名字 ✓。

## 9. 测试策略

- 单元测试：内核日志的时间（文件里的行带日期 ✓、实时来的行补今天的日期 ✓、认同一
  行只比时分秒 ✓）；日志的拆行 ✓。
- 界面：日志页的两列（时间带日期 ✓、排序 ✓）、订阅卡片的图标 ✓、节点页没有悬停提
  示 ✓，在真的程序里看 ✓。

## 10. 回退

- logger：把 `features/logging` 的三个函数换回自己写行（ADR 0027 的回退 ✓）。
- 内核日志的时间：把 `stamp_of` 换回 `clock_of` ✓。
- 订阅卡片的图标：把图标去掉、文字放回去 ✓。
- 节点的 hover card：把 `delay_element` 里的 hover card 加回去 ✓。
- 打包脚本：删掉对应的脚本 ✓（ADR 0028 的回退 ✓）。
