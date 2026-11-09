# 日志页面分 tab 与内核日志实时流：设计

## 1. 组件边界

| 模块 | 职责 |
| --- | --- |
| `src/features/core_logs/ws.rs` | WebSocket 客户端：握手、帧读取、心跳应答 |
| `src/features/core_logs/mod.rs` | 内核日志的行结构、JSON 解析、状态 |
| `src/features/logging/mod.rs` | 读日志文件（尾部多少行、已轮转的文件） |
| `src/app.rs` | 日志页的状态（当前 tab）与内核日志的后台任务 |
| `src/pages/logs.rs` | 两个 tab 与各自的工具条 |

判定与解析放在 feature 模块里，页面只负责画。

## 2. 状态归属

```text
App
├─ logs: LogsState
│   ├─ tab: usize                 0 = 程序日志，1 = 内核日志
│   ├─ program: LogFile           程序日志文件：路径、大小、尾部若干行、已轮转的文件
│   └─ core: CoreLogState
│       ├─ lines: Vec<CoreLogLine>   内核推来的行（最新在后）
│       ├─ paused: bool              暂停收集
│       ├─ running: bool             连接是否还在
│       └─ error: Option<String>     断开的原因
└─ _core_log_task: Option<Task<()>>  读内核日志的后台任务
```

`App` 是每个窗口一份的（见 `docs/designs/subscription-user-agent-and-auto-update.md` 里的说明），所以关窗再开窗会多一个读日志的任务。这与既有的核心监控等任务是同一个问题，不在本次范围内；内核日志的任务在收到「停止」后自己退出。

## 3. 数据流与时序

```text
程序日志 tab
  └─ 切到该 tab 或点「刷新」→ logging::read_log_file(APP_LOG_NAME)
       └─ 读文件尾部 128KB / 200 行，列出已轮转的文件

内核日志 tab
  └─ 切到该 tab → 若还没有任务，启动一个
       ├─ 后台线程：connect(controller) → 读帧 → 每条 JSON 送进通道
       └─ cx.spawn 的任务：轮询通道
            ├─ 收到一行 → 若没有暂停，追加到 core.lines（超过上限就丢最旧的）
            ├─ 收到错误 → core.error = 原因，core.running = false
            └─ 通道空了 → 等 100ms 再看
```

## 4. WebSocket 客户端

### 握手

```text
GET /logs?format=structured HTTP/1.1
Host: <控制器地址>
Upgrade: websocket
Connection: Upgrade
Sec-WebSocket-Key: <16 字节随机数的 base64>
Sec-WebSocket-Version: 13
Authorization: Bearer <密钥>      （有密钥时才带）

→ 101 Switching Protocols
   Sec-WebSocket-Accept: base64(SHA1(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"))
```

响应读到这个空行为止，检查状态码是 101、`Upgrade` 是 websocket、`Sec-WebSocket-Accept` 与算出来的一致。三样都要对：少一样就断开并报出原因。

传输优先用本地套接字（Unix 域套接字 / Windows 命名管道），没有才用控制器的 TCP 地址。两种传输的握手与读帧完全一样，只有「怎么连上」不同。

### 帧

服务端发来的帧没有掩码（客户端发的才有）。要处理的：

| opcode | 含义 | 做法 |
| --- | --- | --- |
| `0x1` | 文本 | 一条消息 |
| `0x2` | 二进制 | 当作文本处理（内核不会发） |
| `0x0` | 续帧 | 接在上一条消息后面 |
| `0x8` | 关闭 | 连接结束 |
| `0x9` | ping | 回一个 pong |
| `0xA` | pong | 忽略 |

长度有三种写法：7 位、16 位（后接 2 字节）、64 位（后接 8 字节）。

## 5. 内核日志的行

内核推的是一帧一条 JSON。两种形状都认：

```json
{"time":"00:51:24","level":"info","message":"…","fields":[]}   结构化（用的这一种）
{"type":"info","payload":"…"}                                 标准
```

解析出来是 `CoreLogLine { time: Option<String>, level: String, message: String }`。

用结构化格式是因为它带时间：日志页没有时间戳就没法读。

## 6. 暂停

暂停 = **连接不断，只是不再往缓冲区里加行**。这样恢复以后能接着看，不会丢掉暂停期间内核推的内容。

缓冲区上限 1000 行，超了丢最旧的——内核在高负载时能推很多。

## 7. 错误与空状态

| 情况 | 表现 |
| --- | --- |
| 内核没在跑 | 连接失败，页面说「无法连接内核」，并说明控制器的地址 |
| 密钥不对 | 握手返回 401/403，页面说密钥不对 |
| 连接被内核断开 | 页面显示断开原因，并按间隔重连（最多几次，不刷屏） |
| 程序日志文件还没有 | 页面说「还没有内容」 |

## 8. 测试策略

- SHA-1：用标准测试向量（空串、`"abc"`）。
- 握手与帧解析：把构造好的响应与帧喂给纯函数，断言解析结果（状态码、accept 校验、帧类型与载荷、分片拼接）。
- JSON 解析：两种形状各一个用例，另有非法 JSON 的用例。
- 「哪些行该留下」的规则（暂停时不加、上限丢最旧的）是纯函数，可以测。
- 界面行为（tab 切换、按钮）靠实机确认。

## 9. 回退

把 `page.logs` 换回现在的两张卡片，`src/features/core_logs/` 整个删掉即可；数据库与配置都不受影响。

## 10. 实施后的三处修正

1. **读日志的连接放在程序级全局里，不放在 `App` 里。** 与 `docs/designs/subscription-user-agent-and-auto-update.md` 里说的一样：每开一个窗口就会有一个新的 `App`，放在 `App` 里的话关窗再开窗会有两个连接同时问内核。改用全局 `CoreLogReader`（`src/features/core_logs/mod.rs`）之后，新窗口接管旧的，旧线程被告知停下；行也放在全局里，关窗再开窗时日志不丢。
2. **内核重新加载配置会断开 WebSocket。** 程序每次订阅变动都会让内核重载配置，所以连接会断得挺频繁。读日志的线程因此在断开之后等两秒再连上，直到被告知停下；页面上的「已断开」是临时的，重连成功后就没了。
3. **内核不会把日志回放给新的订阅者。** 实机验证过：连上一个已经在跑的内核，八秒内一行也没有——`/logs` 只推新的行。于是内核重启时打的那十几行启动日志正好落在「断了」与「连上」之间，没人收到，页面看上去就是空的。

   所以读日志的线程每次连上内核时，把内核日志文件的尾部作为「历史」一起送上来（`Event::History`）。内核写文件用的是 `time="…" level=… msg="…"` 的形式，解析成与推送一样的结构（时间只取时分秒，两边才对得上），于是：

   - 合并时以文件为准——文件里什么都有；
   - 比文件新的实时行留着，接到后面（文件比推送慢几毫秒）；
   - 按（时间、级别、内容）去重，文件与推送重叠的那几行不会出现两次。

   这样重启内核之后，启动日志立刻就在页面上了。

## 11. 显示的顺序

两个 tab 都是**新的在上面**：内核日志页的新行往下走会顶走旧行，但新的行在顶部，一眼能看见刚发生了什么。程序日志的文件尾部本来是顺着的，也一并倒过来。


