# 关窗时归还内存：设计

## 组件边界

| 模块 | 负责 |
|---|---|
| `src/memory.rs` | 只做一件事：让 mimalloc 把空闲页还给系统。不认识窗口，也不认识缓存。 |
| `src/features/*/mod.rs` | 各自提供 `forget(cx)`，只清自己持有的东西。 |
| `src/app.rs::forget_window_caches` | 把四个 `forget` 串起来，是「什么只属于窗口」的唯一清单。 |
| `src/tray.rs::watch_window_closed` | 关窗时按顺序调用：停读取器 → 清缓存 → 延后归还内存。 |

## 状态归属

- 只属于主窗口、关窗即清：`DrawnSvgs`（画好的 SVG 图标）、`FlagCache`（画好的国旗）、`IconSet`（图标集）、`ExitCheckState` 的报告、`UnlockCheckState` 的结论。
- 不动：`CleanIpState`、`StatsReader`（面板与浮窗要读）、`ApplicationSettings`、`MihomoSettings`、`NetworkInterfaces`、`CoreLogReader` / `ConnectionsReader`（由 `stop_window_readers` 处理）。

## 数据流

```
主窗口关闭
  → on_window_closed（主窗口才继续）
  → stop_window_readers        停日志/连接读取器，丢行与连接
  → forget_window_caches       清图标画片、国旗、图标集、检测结果
  → memory::give_back_later    后台线程：等 500 ms 收一次，3 s 后再收一次
```

延后的原因：框架在窗口对象析构之前就回调 `on_window_closed`，当场归还收不回窗口持有的那部分；日志/连接的读取任务、GPU 画片也可能稍后才释放。

## 图标集

`IconSet` 只有图标选择器读，而选择器是主窗口的对话框。关窗时换成空集（`cx.global::<IconSet>()` 仍然存在，不会 panic），打开主窗口前用 `icons::init` 从磁盘与内置文件重新载入。

## 错误与空状态

- `mi_collect` 没有返回值，失败不了；符号不存在会在链接时报错。
- 检测正在跑时清结果：`running` / `pending` 保留，答案重新写回；不会出现两个检测同时跑。
- 关窗时若图标选择器对话框还开着，它会读到空图标集（显示地址而不是名字），不会崩。

## 测试策略

- `src/app.rs`：用 `TestAppContext` 造出国旗、图标画片、检测结果，调用 `forget_window_caches` 后断言全空、`running` 保留。
- `src/features/flags`、`exit_check`、`unlock_check`：对状态结构本身断言。
- 归还内存的效果只能实测：重新构建安装后，关窗前后采样 `ps -o rss` 与 `vmmap -summary`。
