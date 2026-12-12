# 设计：IP 评分的读取属于程序

## 概念

报告说的是**机器出去的那个地址** ✓，那个地址是内核选的节点决定的 ✓。

| 东西 | 属于谁 | 放在哪 |
|---|---|---|
| 报告本身（地址 ✓、评分 ✓、旗帜 ✓） | 程序 ✓ | 全局 `CleanIpState` ✓ |
| 抓取任务 ✓ | 程序 ✓ | 全局 `CleanIpReader.task` ✓ |
| 守望出口的任务 ✓ | 程序 ✓ | 全局 `CleanIpReader.watch` ✓ |
| 记住的上一次出口 ✓ | 程序 ✓ | 全局 `CleanIpReader.exit` ✓ |

四个窗口（主窗口 ✓、菜单栏面板 ✓、浮窗 ✓、状态栏 ✓）读的都是同一份全局 ✓，
所以谁都不需要自己去抓 ✓。

## 现在的毛病

`App::refresh_cleanip` 把任务挂在窗口的实体上 ✓：

```rust
self._cleanip_task = Some(task);   // 主窗口一关，实体被丢掉，任务随之结束
```

而且**节点变化根本没有触发点** ✓ —— 只有打开窗口 ✓、进概览页 ✓、点刷新按钮 ✓
这三处会抓一次 ✓，抓完就再也不抓了 ✓。

## 改成什么

### 读取属于程序

```rust
pub struct CleanIpReader {
    /// The task that reads the report.
    pub task: Option<Task<()>>,
    /// The task that watches the exit of the core.
    pub watch: Option<Task<()>>,
    /// The exit the core had the last time it was looked at.
    exit: Option<String>,
}
```

- 抓取用 `cx.spawn` 从程序级上下文发起 ✓（`&mut App` ✓），任务存在全局里 ✓，
  所以主窗口开合都不影响它 ✓，程序退出它才结束 ✓。
- 抓取在后台线程上 ✓（站点要等 ✓），回来的结果写进全局 ✓，
  然后 `refresh_windows()` ✓ —— 所有窗口一起重画 ✓。

### 出口变了就读一次

内核说得出每个分组现在指着哪个成员 ✓（`GET /proxies` ✓ 的 `now` ✓），
那就是出口 ✓。守望任务每 30 秒问一次 ✓，把成员的名单排好序写成一行 ✓：

```
自动选择=香港 01
默认节点=日本 02
```

- 同一批成员永远是同一行 ✓，其中任何一个变了就是变了 ✓。
- 出口变了 → 机器出去的地址可能变了 → 重读报告 ✓。
- 读不到内核 → 出口记成「没有」✓，机器这时是自己出去的 ✓，同样重读 ✓。

### 报告太旧也重读

出口没变 ✓，但节点的地址可能换了 ✓，站点的分数也可能变了 ✓ ——
所以报告比上次读的时候还旧 ✓（30 分钟 ✓）就重读一次 ✓。

### 什么时候重读

| 时候 | 做什么 |
|---|---|
| 程序启动 ✓ | 读一次 ✓ |
| 主窗口打开 ✓ / 进概览页 ✓ | 读一次 ✓（老规矩 ✓） |
| 点概览页的刷新按钮 ✓ | 读一次 ✓ |
| 用户改选组成员 ✓ | 立刻读一次 ✓（不用等守望 ✓） |
| 守望发现出口变了 ✓ | 读一次 ✓ |
| 报告太旧了 ✓ | 读一次 ✓ |

正在读的时候不再读第二遍 ✓（`loading` ✓）。

## 改动

- `src/features/cleanip/mod.rs`
  - `CleanIpReader` ✓：任务宿主 ✓ + 记住的出口 ✓（`remember_exit` ✓）。
  - `refresh(cx)` ✓：程序级抓取 ✓。
  - `start_watch(cx)` ✓：守望出口 ✓，出口变了或报告旧了就重读 ✓。
  - `read_exit` ✓、`exit_of` ✓、`needs_a_new_report` ✓。
  - `CleanIpState`：多一个 `fetched_at` ✓，以及 `age()` ✓。
- `src/app.rs`：`refresh_cleanip` 委托程序 ✓；改选组成员成功后立刻重读 ✓；删掉 `_cleanip_task` ✓。
- `src/floating_window/mod.rs`：`refresh_report` 委托程序 ✓；删掉自己的抓取任务 ✓。
- `src/main.rs`：程序启动时开守望 ✓ 并读一次 ✓。

## 测试

- `cleanip`：同一批成员写出同一行 ✓；出口变了要重读 ✓；报告旧了要重读 ✓。
- 四道门禁 ✓。
- 手动：关掉主窗口 ✓，换一个节点 ✓，浮窗上的评分跟着变 ✓。
