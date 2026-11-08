# 日志页面分 tab 与内核日志实时流

日期：2026-11-09

## 目标

1. 日志页面把「程序日志」和「内核日志」分成两个 tab，各自独立刷新。
2. 内核日志改用 WebSocket 读 mihomo 的 `/logs` 接口，并且可以暂停。

## 现状

- `src/pages/logs.rs` 把两个日志文件当成两张卡片竖排（外加一张「轮转规则」卡片），页头只有一个「刷新」按钮，点了整页重画，两个文件一起重读。
- 程序日志读 `logs/yanet-clash.log`，内核日志读 `logs/mihomo.log`——都是**文件**，每帧重读一次。
- 内核的实时日志从来没有接。mihomo 的外部控制器提供 `GET/WS /logs`（见 <https://wiki.metacubex.one/api/#logs>），实机确认过：
  - 握手是标准的 RFC 6455 升级，响应 `101 Switching Protocols`；
  - 服务端推的是**未掩码的文本帧**（opcode `0x81`），一帧一条 JSON；
  - `?format=structured` 时每帧是 `{"time":"00:51:24","level":"info","message":"…","fields":[]}`，
    不带这个参数时是 `{"type":"info","payload":"…"}`；
  - 本地套接字（`external-controller-unix`）上同样能握手。

## 验收标准

- 日志页有「程序日志」「内核日志」两个 tab，切换只显示当前 tab 的内容。
- 程序日志 tab：显示日志文件的内容与已轮转的文件，「刷新」按钮重新读文件。
- 内核日志 tab：显示内核通过 WebSocket 推来的实时日志，每行带时间、级别与内容；「刷新」按钮清空并重连；「暂停」按钮暂停收集，暂停期间连接不断，再点一次继续收集。
- 内核没在跑时，内核日志 tab 说清楚原因（连不上 / 密钥不对 / 内核未启动），不空转也不刷屏。
- 轮转规则仍然看得见。

## 影响范围

- 界面：`page.logs`（整页重做）。
- 功能：新增 `src/features/core_logs/`（WebSocket 客户端、内核日志状态）；`src/features/logging/`（读日志文件的逻辑搬进来）；`src/app.rs`（日志页的状态与内核日志的任务）。
- 不涉及 `shell.*` 与其它页面。

## 依赖与技术栈

**不新增 crate。**

WebSocket 客户端自己实现，理由与项目在本地套接字上自己实现 HTTP 一样（见 `src/features/mihomo_controller/mod.rs` 的 `request_over_local` / `parse_http_response` / `decode_chunked`）：

- 要用的只是 RFC 6455 的一小半：客户端发掩码帧（关闭与心跳），服务端发未掩码的文本帧；
- 要同时支持 TCP 和本地套接字（Unix 域套接字 / Windows 命名管道），现成的阻塞式 WebSocket 库都是为 TCP 设计的；
- 项目没有异步运行时，阻塞式客户端正好接在现有的 `std::thread::spawn` + 通道 + `cx.spawn` 这套写法上。

握手要校验 `Sec-WebSocket-Accept`，它需要 SHA-1；SHA-1 一并自己实现（约 50 行，带标准测试向量）。`base64` 已经是直接依赖。

## 实施步骤

1. 新增 `src/features/core_logs/ws.rs`：WebSocket 客户端（握手、帧读取、心跳应答、关闭）。
2. 新增 `src/features/core_logs/mod.rs`：内核日志的行结构、JSON 解析、状态。
3. `src/app.rs`：日志页的状态（当前 tab、程序日志内容、内核日志状态）与内核日志的后台任务。
4. `src/pages/logs.rs`：改成两个 tab，每个 tab 自己的工具条。

## 风险与限制

- 握手校验用自己实现的 SHA-1，写错了会导致连不上；用标准测试向量（`""` 与 `"abc"`）盯着。
- 帧解析要处理分片（continuation）、ping/pong 与关闭帧；内核推的都是短文本帧，但协议允许分片。
- Windows 的命名管道用 `std::fs::File` 打开，读取是阻塞的；没有实机验证。
- 内核重启后连接会断，需要重连；重连的间隔与次数要有上限，不能刷屏。

## 实施记录（2026-11-09）

- 新增 `src/features/core_logs/`：
  - `sha1.rs`：SHA-1，握手校验要用。标准测试向量（空串、`"abc"`、一百万个 `a`）与 RFC 6455 的例子都过了。
  - `ws.rs`：WebSocket 客户端。握手（`Sec-WebSocket-Key`、`Sec-WebSocket-Version: 13`、有密钥时带 `Authorization`）、校验 `101` 与 `Sec-WebSocket-Accept`、读帧（7/16/64 位长度、分片、ping 回 pong、关闭帧）。传输先用本地套接字，没有再用控制器地址。
  - `mod.rs`：内核日志的行结构与 JSON 解析（结构化与标准两种形状都认）、状态、程序级的 `CoreLogReader` 全局。
- `src/features/logging/mod.rs`：读日志文件的逻辑（尾部 128KB / 200 行、已轮转的文件）从页面搬进来。
- `src/app.rs`：`LogsState`（当前 tab + 程序日志文件）、`start_core_log` / `refresh_core_log` / `toggle_core_log_pause` / `select_log_tab` / `refresh_log`。
- `src/pages/logs.rs`：整页重做成两个 tab，每个 tab 自己的工具条。

### 两个要注意的地方

1. **每开一个窗口就会有一个新的 `App`**（`gpui_kit::open_window` 重新构造模型），所以读日志的连接放在程序级全局 `CoreLogReader` 里：新窗口接管旧的，旧线程被告知停下。行也放在全局里，关窗再开窗时日志不丢。
2. **内核重新加载配置时会断开 WebSocket**。所以读日志的线程断了以后会等两秒再连上，直到被告知停下。实测：重启内核 → 01:09:52 断开 → 01:09:54 重连成功。

### 实机验证（macOS，mihomo v1.19.32）

- 握手：本地套接字与 TCP 地址都返回 `101 Switching Protocols`，校验值对得上。
- 收行：读到结构化格式，例如 `01:02:16 [info] Start initial compatible provider 兜底`。
- 暂停：触发一批日志时，「收到」从 54 涨到 71，「缓冲」停在 54 不动——连接还在收，只是不往缓冲区里放。
- 恢复：再点一次「继续」，缓冲从 54 涨到 72。
- 刷新：清空缓冲并重连，日志里出现新的「已连接内核日志」。
- 重连：重启内核后连接断开，两秒后重新连上。
- 测试：`cargo fmt --check` 通过；`cargo check` 通过；`cargo test` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过。

### 未验证

- Windows 的命名管道上的 WebSocket（没有 Windows 环境）。
- 分片消息与 ping：内核推的都是短文本帧，没有触发过分片。

