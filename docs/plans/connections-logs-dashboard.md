# 连接页用表格、日志页用表格、首页加流量与内存图

## 规划

**目标**

1. 连接页（`page.connections`）从 mihomo 的 `/connections` 接口用 WebSocket 读
   活跃连接，用 `data-table` 组件展示，默认按连接建立时间倒序，条目多时靠组件
   自带的虚拟滚动。
2. 日志页（`page.logs`）的程序日志与内核日志都改用 `data-table` 组件展示。
3. 首页（`page.dashboard`）加流量信息与内存信息，用 `plot` 组件的图表画，数据
   从 mihomo 的 `/traffic` 与 `/memory` 接口用 WebSocket 读。

**验收标准**

1. 连接页列出内核报告的活跃连接，每行显示来源、目标、域名、协议、链路、规则、
   上下行流量和建立时间；默认最新的连接在最上面。
2. 连接多的时候表格滚动流畅，只有可见的行被画出来（组件的虚拟滚动）。
3. 日志页的两个标签都用表格展示日志行，列是时间、级别、来源、内容；级别按
   错误 / 警告着色。
4. 首页画出上传/下载速率的曲线和内存占用的曲线，数字每秒更新，横轴是时间。
5. 内核没跑或接口读不到时，页面显示原因而不是空白或崩溃。

**涉及范围**

- Region：无新增。Page `page.connections`、`page.logs`、`page.dashboard`。
- 模块：`src/features/core_ws/`（新的共享 WebSocket 客户端）、
  `src/features/core_stats/`（连接、流量、内存的读取与模型）、
  `src/features/core_logs/`（改用共享客户端）、`src/features/logging/`（日志行拆分）、
  `src/pages/connections.rs`、`src/pages/logs.rs`、`src/pages/dashboard.rs`、
  `src/pages/components/core_charts.rs`、`src/app.rs`。

## 设计

### 复用已有的 WebSocket 客户端

`src/features/core_logs/ws.rs` 已经有一个能用的 WebSocket 客户端（握手、文本帧、
ping、close）。它现在放在 `core_logs` 下面，但日志、连接、流量、内存四条流用的是
同一套协议。

**决定**：把它搬到 `src/features/core_ws/`，改名 `Socket`，`core_logs` 改用它。
理由：复制一份必然漂移；搬一次，四条流共用一份，握手和帧解析只有一处。

`core_ws` 只管「把字节变成消息」，不知道消息是什么形状——那是各条流自己的事。

### 连接、流量、内存的数据来源

mihomo 的外部控制器有三条 WebSocket 流（见 <https://wiki.metacubex.one/api/>）：

- `GET /connections?interval=1000` —— 每秒推一次全部活跃连接的快照
- `GET /traffic` —— 每秒推一次 `{up, down, upTotal, downTotal}`，速率是字节/秒
- `GET /memory` —— 每秒推一次 `{inuse, oslimit}`，字节

**决定**：新增 `src/features/core_stats/`，一个模块三件事：

- `connections.rs`：连接的数据形状与解析（`TrackerInfo` + `Metadata`）
- `traffic.rs`：流量与内存的形状与解析
- `mod.rs`：三个读取器，各自带一个后台线程和一份全局状态

**状态归属**：连接、流量、内存都跟着内核跑，主窗口关了再开数据应该还在，所以
跟 `core_logs::CoreLogReader` 一样做成 `Global`：最新的窗口接管读取器，程序
里始终只有一条连接。

### 字段名的坑

内核写的字段名是驼峰的（`sourceIP`、`destinationPort`、`rulePayload`、
`downloadTotal`、`upTotal`），serde 默认按蛇形匹配，**不重命名就全部读成空值**。
每一个这样的字段都写了 `rename`，并且有一条测试用真实内核的响应做样本。

### 连接页的表格

表格的 `TableDelegate` 读一份连接列表。列表每秒钟换一次，所以：

- 委托里存一份快照，读取线程换了新快照就换掉它
- 排序由委托的 `perform_sort` 做；默认排序是「建立时间倒序」，即最新在最前

**默认排序**：内核给的 `start` 是 RFC 3339 的时间戳，字符串比较即可排序——它
的格式是固定长度的，同一时区下字典序就是时间序。

**表格状态**：表格的滚动位置和列的顺序要留下来，所以 `TableState` 用
`window.use_keyed_state` 存在窗口里，不每帧新建。

### 日志页的表格

程序日志和内核日志都用表格。行是日志行，列是时间、级别、来源、内容。

程序日志的行本来是整行字符串，拆成四列；内核日志的 `CoreLogLine` 本来就有时间
和级别，来源补上 `core`。

### 首页的图

`gpui_kit::component::chart::AreaChart` 画曲线。

- 流量图：两条线（上传、下载），单位字节/秒，横轴是时间
- 内存图：一条线，单位字节

**决定**：图表需要一段历史，所以读取器保留最近 120 个采样点（两分钟）。

**取舍**：`/traffic` 和 `/memory` 是两条流，各开一个线程。也可以只用
`/connections` 快照里的 `downloadTotal`/`uploadTotal` 差分算速率，但那个精度差
（快照每秒一次，且是累计值差分），不如直接用内核报的速率。

## 编码

1. `src/features/core_ws/`：搬 `core_logs/ws.rs` 与 `sha1.rs`，改名 `Socket`。
2. `src/features/core_logs/`：改用 `core_ws`。
3. `src/features/core_stats/`：连接的形状与解析、流量的形状与解析、三个读取器。
4. `src/features/logging/`：把程序自己的一行日志拆成时间、级别、来源、内容。
5. `src/pages/connections.rs`：表格。
6. `src/pages/logs.rs`：表格。
7. `src/pages/components/core_charts.rs`：两张图。
8. `src/pages/dashboard.rs`：把图放进概览页。
9. `src/app.rs`：接线——进入页面时开流。

## 测试

- `cargo fmt --check`
- `cargo check`
- `cargo test`
- `cargo clippy --all-targets --all-features -- -D warnings`
- 手动：跑起来看三个页面。

## 文档

- `CHANGELOG.md` 的 Unreleased 加条目
- `docs/ui-map.md` 更新三个页面的说明
- `docs/architecture.md` 加上新的两个 feature 模块
- 本文件

## 风险

- 连接可能很多（几百条），每秒钟换一次快照。表格只画可见的行，所以代价可控；
  但每次换快照都要重新排序一次，上百条也就毫秒级。
- WebSocket 断了要能重连，四个读取器各有一套重连逻辑会重复。`core_ws` 里放
  一个共用的「连上、读、重连」循环，各条流只提供「怎么解释一条消息」。
