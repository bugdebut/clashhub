# 启动内核卡顿：设计

## 边界
- `src/app.rs`：三个读取循环的刷新时机。
- `src/pages/mod.rs`：`Page` 上两个纯函数，说明哪一页需要连接、哪一页需要日志。
- `src/pages/nodes/table.rs`、`src/pages/connections.rs`、`src/pages/logs.rs`：`set_rows` / `set_connections` 返回是否变化。

## 状态归属
不变。读取器的状态仍在各自的全局里，页面仍从全局读。

## 数据流
1. 读取线程 → 通道 → `App` 的 `cx.spawn` 循环。
2. 循环把一批事件全部应用进状态，记录 `changed`。
3. 循环结束后：`changed` 且当前页需要这份数据 → `cx.refresh_windows()` 一次。

| 数据 | 哪些页要看 | 不看时 |
| --- | --- | --- |
| 流量、内存 | 状态栏（所有页） | 照常刷新 |
| 连接 | 连接页、策略视图页 | 只写状态，不重绘 |
| 内核日志 | 日志页 | 只写状态，不重绘 |

## 空状态与错误
- 读取器连不上时每 2 秒发一次 `Error`：只有错误文字或 `running` 真的变了才重绘。
- `Connected` 同理。

## 表格
- `set_rows` / `set_connections` 返回 `bool`，调用方只在 `true` 时 `cx.notify()`。
- 节点表的判断加入 `latency`：原来只看行、能力、测试目标，延迟单独变化时表格不更新（缺陷）。

## 测试
- 节点表：内容不变返回 `false`；只有延迟变化返回 `true` 且延迟已更新。
- 连接表、日志表：内容不变返回 `false`，变化返回 `true`。
- `Page`：连接页与策略页需要连接，日志页需要日志，其余不需要。
