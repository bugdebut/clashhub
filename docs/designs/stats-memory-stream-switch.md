# 设计：流量与内存的读取（切换内存时不重连内核）

## 概念

内核的两个接口由程序读，程序把它们放在一个全局的 `StatsReader` 里 ✓：

| 流 | 接口 | 谁要看 |
|---|---|---|
| 流量 | `/traffic`（WebSocket，每秒一个样本 ✓） | 主窗口 ✓、面板 ✓、浮窗 ✓、菜单栏图标 ✓ |
| 内存 | `/memory`（WebSocket，每秒一个样本 ✓） | 主窗口 ✓、面板 ✓ |

两个流各读各的 ✓：**内存的开与关不该动流量** ✓。

## 现在的毛病

`core_stats::sync(cx, wanted, memory)` 把两条流当成一个整体 ✓：

```rust
} else if wanted && reading && reading_memory != memory {
    stop(cx);      // 两条流都停，样本也丢掉
    start(cx, memory);
}
```

而 `stop()` 里 `reader.state = StatsState::default()` ✓ —— 已读到的数字被扔掉 ✓，
重启后的一秒里到处是「还没有连上内核。」✓。

## 改成什么

### 两条流各自开关

`StatsReader` 记着两个停止开关 ✓（流量一个 ✓、内存一个 ✓）与通道的发送端 ✓：

```rust
pub struct StatsReader {
    pub state: StatsState,
    pub task: Option<Task<()>>,
    /// The sender the threads send what they read to.
    ///
    /// It is kept, so the memory can be read later ✓ without the traffic
    /// stopping ✓.
    sender: Option<Sender<StatsEvent>>,
    traffic_stop: Option<Arc<AtomicBool>>,
    memory_stop: Option<Arc<AtomicBool>>,
    pub memory: bool,
}
```

- 流量线程与内存线程各读各的接口 ✓，各���各的停止开关 ✓。
- 通道的发送端留在读取器里 ✓，所以后开的内存线程发的是同一个通道 ✓，
  搬运任务（`carry` ✓）不用重来 ✓。

### 切换时

| 情况 | 做什么 |
|---|---|
| 有东西要看，流量没在读 | 开流量（内存也要就一起开 ✓） |
| 流量在读，内存没在读 | **只开内存** ✓，流量一根汗毛都不动 ✓ |
| 流量在读，内存在读，内存不要了 | **只停内存** ✓，流量继续 ✓ |
| 都没人看了 | 两条流都停 ✓ |

### 样本留着

`stop()` 不再把状态清空 ✓：程序记得内核上次报的数字 ✓，
谁再打开窗口时看到的是那些数字 ✓，而不是空卡片 ✓。

（连接的日志与连接表**仍然**在主窗口关闭时丢掉 ✓ —— 那是只有主窗口看的东西 ✓，
见 `app::stop_window_readers` ✓。）

### 内存的数字马上就在

内存的 WebSocket 每秒才推一个样本 ✓，新开的内存流要等一秒才有数 ✓。
所以开内存流时**先问一次内核** ✓（`GET /memory` ✓，REST ✓），
把眼下是多少读回来 ✓，那个样本先进状态 ✓。

问不到就算了 ✓：等 WebSocket 的第一个样本 ✓，别的不受影响 ✓。

## 改动

- `src/features/core_stats/mod.rs`
  - `StatsReader`：两个停止开关 ✓、留下发送端 ✓。
  - 读一条流的线程挪成自由函数 `read_stream` ✓，流量与内存各调一次 ✓。
  - `sync`：按上面的表走 ✓。
  - `stop`：样本留着 ✓。
  - 新增 `start_memory` ✓、`stop_memory` ✓、`fetch_the_memory_once` ✓。
- `src/features/mihomo_controller/mod.rs`
  - 新增 `fetch_memory(controller)`：读 `GET /memory` 的正文 ✓（阻塞 ✓，放在线程里用 ✓）。

## 测试

- `core_stats`：内存开关不动流量 ✓；停下来时样本留着 ✓。
- `mihomo_controller`：`GET /memory` 的正文能读出来 ✓。
- 四道门禁 ✓。
- 手动：开着浮窗时打开主窗口 ✓，流量与内存不再闪「还没有连上内核」✓。
