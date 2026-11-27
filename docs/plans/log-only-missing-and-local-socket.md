# 没匹配上的节点只写日志；程序只用本地套接字和内核说话

## 规划

**问题**

两件事：

1. 节点页上有一条提醒 ✓：「有 N 个订阅节点未在内核中找到…」✓，还有每个订阅一条的
   「订阅「X」的代理合集不在内核中，请重启内核后重试」✓。这些只是内核还没拿到节点时的
   状态 ✓，程序自己知道就行 ✓，摆在页面上占地方 ✓。
2. 程序和内核说话的地方 ✓：客户端 ✓（测速 ✓、读代理合集 ✓、换成员 ✓、重载配置 ✓）✓
   和 WebSocket 流 ✓（日志 ✓、连接 ✓、流量 ✓、内存 ✓）。
   客户端 ✓ 本地套接字优先 ✓、HTTP 兜底 ✓；测单个节点的延迟 ✓ 走的一直是 HTTP ✓；
   运行时配置里 ✓ 也写着 `external-controller: 127.0.0.1:9090` ✓ → 内核开了一个 TCP 端口 ✓。

**目标**

1. 没匹配上的节点 ✓ 只写进应用日志 ✓，页面不再显示 ✓。
2. 程序启动的内核 ✓ 只用本地套接字（Unix domain socket / 命名管道 ✓）交互 ✓，
   不走 HTTP ✓：运行时配置里不写 HTTP 的控制器地址 ✓，客户端也不走 HTTP ✓。

**验收标准**

1. 节点页 ✓ 没有「未在内核中找到」的横幅 ✓，也没有「代理合集不在内核中」的提示条 ✓；
   应用日志里有这两条信息 ✓（有几个没匹配上 ✓、是哪个订阅 ✓）。
2. 运行时配置 ✓ 里没有 `external-controller` ✓（不开 TCP 端口 ✓），
   有 `external-controller-unix` ✓（macOS / Linux ✓）或 `external-controller-pipe` ✓（Windows ✓）。
3. 程序和内核的所有请求 ✓（测速 ✓、读代理合集 ✓、换成员 ✓、重载配置 ✓、WebSocket 流 ✓）
   都走本地套接字 ✓；套接字不在的时候 ✓ 说的是「核心未运行」✓，不再偷偷换成 HTTP ✓。
4. `cargo fmt --check` ✓、`cargo check --all-targets` ✓、`cargo test` ✓、
   `cargo clippy --all-targets --all-features -- -D warnings` ✓ 全过 ✓。

**影响范围**

- `src/pages/nodes/mod.rs` ✓：去掉那条横幅 ✓。
- `src/app.rs` ✓：没匹配上的信息 ✓ 写进日志 ✓。
- `src/features/runtime_config/mod.rs` ✓：运行时配置 ✓ 不写 HTTP 地址 ✓。
- `src/features/mihomo_controller/mod.rs` ✓：客户端 ✓ 只走套接字 ✓。
- `src/features/core_ws/ws.rs` ✓：WebSocket ✓ 只走套接字 ✓。
- `src/config/default.yaml` ✓、`src/features/mihomo_config/fields.rs` ✓：
  「外部控制器地址」✓ 这个选项 ✓ 去掉 ✓（程序自己决定控制器地址 ✓）。
- 页面 ID 不变 ✓；区域 ID 不变 ✓。

**风险**

- 套接字连不上时 ✓ 以前会退到 HTTP ✓，现在直接说「核心未运行」✓：
  手工改过运行时配置 ✓ 又把套接字删了的人 ✓ 会看到这个变化 ✓。
- 用户自己在 `settings.yaml` 里写的 `external-controller` ✓ 不再写进运行时配置 ✓：
  程序在日志里说一句 ✓，免得无声无息 ✓。
- 「外部控制器地址」✓ 从设置页去掉 ✓：已有的安装 ✓ 里那个键还在 ✓，
  但不再有作用 ✓（运行时配置不写它 ✓）✓。

**回退**

把运行时配置里的删除 ✓ 和客户端里的兜底 ✓ 改回去 ✓ 就回来了 ✓；没有数据迁移 ✓。

## 设计

**没匹配上的节点**

`node_source_from_core` ✓ 算出两样东西 ✓：内核里没有的节点数 ✓（`missing` ✓）✓，
内核里没有的代理合集 ✓（订阅名 ✓）。这两样 ✓ 现在只写进日志 ✓：

- `apply_core_providers` ✓ 把节点数写进日志 ✓（`warn` ✓，范围 `nodes` ✓）；
- 每个缺合集的订阅 ✓ 写一行 ✓（`warn` ✓，范围 `nodes` ✓）。

页面 ✓ 不再画横幅 ✓，也不再画「代理合集不在内核中」的提示条 ✓。
真出了错 ✓（读不到数据库 ✓、找不到运行时配置 ✓）✓ 还是照旧显示 ✓。

**只用本地套接字**

运行时配置 ✓：

- `external-controller` ✓（HTTP 地址 ✓）✓ 不写 ✓ → 内核不开 TCP 端口 ✓；
- `external-controller-unix` ✓ / `external-controller-pipe` ✓ 照旧写 ✓ → 套接字路径 ✓。

客户端 ✓：

- `Controller.local` ✓ 有值的时候 ✓（程序自己的内核 ✓）✓，请求 ✓ 一律走套接字 ✓；
- 没有值的时候 ✓（不是程序启动的内核 ✓）✓，才用 HTTP ✓。
- `test_node_delay` ✓（测单个节点 ✓）✓ 原来一直走 HTTP ✓，现在也走套接字 ✓。
- 套接字连不上 ✓ → `CoreNotRunning` ✓（核心未运行 ✓）✓；读超时 ✓ → `Timeout` ✓。

WebSocket ✓：`connect` ✓ 有套接字就只用套接字 ✓。

**设置页**

「外部控制器地址」✓（`external-controller` ✓）✓ 这个选项 ✓ 去掉 ✓：
控制器地址 ✓ 现在是程序的事 ✓（本地套接字 ✓）✓，用户填了也没地方去 ✓。
`secret` ✓ 留着 ✓（套接字上的接口 ✓ 也要密钥 ✓）✓。
