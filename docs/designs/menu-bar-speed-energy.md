# 只开菜单栏测速时的能耗：设计

## 为什么是「少画」而不是「画快」

实测：状态栏项换一次图片约 8.3 ms（`docs/plans/menu-bar-speed-energy.md` 的配对测量），
其中我们自己的绘制与 PNG 编码只占很小一部分，其余是 Auto Layout、重绘、CA 事务提交
与状态栏快照同步。所以这一轮只改**什么时候画**，不改**怎么画**。

顺带记一笔以后别走的路：`tray-icon` 的 `to_nsimage()` 每次都把 RGBA 编码成 PNG
再让 ImageIO 解回来，这确实是浪费；但要绕开它就得自己接管 `NSStatusItem`
（`tray-icon` 不暴露它），菜单、点击、层级全要自己写，风险远大于收益。不改。

## 边界

| 模块 | 职责 |
|---|---|
| `src/screen.rs` | 只回答一个问题：屏幕现在是不是黑的。macOS 问 `CGDisplayIsAsleep`，其他平台答「不是」。不缓存、不知道谁在用它。 |
| `src/menu_bar_speed.rs` | 只负责画：给两行文本，画出一张 RGBA 图。不判断该不该画。 |
| `src/tray.rs` | 判断该不该画，并且记下画了什么。 |
| `src/features/core_stats/mod.rs` | 不变：样本到了就叫一声 `paint_the_speed`。 |

`screen` 独立成一个文件的理由：它回答的不是「tray 要不要画」，而是
「屏幕现在可不可见」，将来浮窗、面板也可能用它。放进 `tray` 会把一个
关于机器状态的问题藏在界面模块里。

## 状态

```rust
struct TrayTarget {
    // 原来就有
    tray: Option<TrayIcon>,
    window: Option<WindowHandle<App>>,
    size: Option<(f32, f32)>,
    // 这一轮改的
    /// 上一次画上去的两行文本。原来是原始字节，改后是格式化结果。
    painted: Option<(String, String)>,
    /// 上一次画的时刻，用来限速。
    last_paint: Option<Instant>,
}
```

记文本而不是记字节：图标上显示的就是这两行字，字没变就是同一张图，
画一遍不会有任何视觉差别。字节会每秒抖（158B/139B），文本不会。

`last_paint` 与 `painted` 分开存：`painted` 决定「图是不是已经对了」，
`last_paint` 决定「现在是不是太早」。两者缺一不可——只看文本会每秒都画，
只看时间会在文本没变时白画。

## 一次重画要过四道门

```
样本到达（每秒一次） / 5 秒自检
        ↓
1. 设置开着吗（menu_bar_speed）      否 → 返回
        ↓
2. 屏幕是黑的吗（screen::is_asleep）  是 → 返回（一行日志只在翻转时写）
        ↓
3. 两行文本和上次一样吗（painted）     一样 → 返回
        ↓
4. 距上次画够 SPEED_INTERVAL 吗       不够 → 返回（留到下次样本再看）
        ↓
render → Icon::from_rgba → set_icon_templated → 记下 painted 与 last_paint
```

第 4 道「不够就返回」不会丢信息：下一个样本一秒后就到，那时文本仍是最新的。

## 显示的口径

`compact` 把低于 1 KB/s 的一律写成 `0B`（用户拍板）。这是一条**显示口径**，不是
节能的小把戏：空闲的机器上，程序自己的心跳让几百字节每秒来回跑，数字每秒都变，
而每变一次就要换一张状态栏图片。菜单栏上的这块地方回答的是「网在不在跑、跑多大」，
一秒几百字节就是没在跑。

它放在 `menu_bar_speed` 里而不是 `tray` 里：这是「画出来的字长什么样」，
不是「该不该画」。判定那边因此自然受益——两行字恒定，就不画。

## 空态与错误

- 屏幕状态取不到（理论上 `CGDisplayIsAsleep` 不失败，它返回 0/1）→ 当作醒着。
  宁可多画一次，也不能把菜单栏测速冻住。
- 没有可用的字体（`font()` 返回 None）→ 现在的行为不变：不画，留着普通图标。
- `set_icon_templated` 失败 → 不记 `painted`，下次样本重试（与现在一致）。

## 测试策略

不需要窗口、不需要真的换图片，全部做成纯函数：

1. `needs_painting`：文本相同 → 不画；任一行不同 → 画；第一次 → 画。
2. `labels`：`0`→`0B`、`1024`→`1.0K`、`1258291`→`1.2M`，与现有
   `compact` 的测试一致（那些测试保留）。
3. `is_due`：`None` → 画；刚画过 → 不画；超过间隔 → 画。
4. `screen::is_asleep`：非 macOS 恒为 false。macOS 的那条路不加断言
   （机器的状态不受测试控制），靠装到本机后看日志核对。

限速与文本判定都做成不依赖 `App` 的函数，这样测试跑在 CI 上、
屏幕状态是什么都不影响结果——CI 的 macOS runner 屏幕多半是黑的，
把判定写进 `stats_are_wanted` 之类的公共路径会让测试随机器状态飘。
