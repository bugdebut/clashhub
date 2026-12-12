# 0036：程序只用本地套接字和内核说话

> 修订：本文的第 2、4 条 ✓（运行时配置不写 `external-controller` ✓、「外部控制器地址」这个选项从设置页去掉 ✓）已被 `docs/decisions/0044-external-controller-option.md` 取代 ✓；第 1、3 条 ✓ 继续有效 ✓。

## 背景

mihomo 的 RESTful 接口可以听在网络上（`external-controller` ✓），也可以听在本地套接字上 ✓
（macOS / Linux ✓ 是 Unix domain socket ✓，Windows ✓ 是命名管道 ✓）。程序自己启动的内核 ✓
本来就是用套接字说话的 ✓（ADR 0020 ✓）：运行时配置里写着套接字的路径 ✓。

但是还有两处走的是 HTTP ✓：

1. 客户端 ✓ 拿到套接字 ✓ 之后 ✓ 套接字失败 ✓ 还会退到网络地址 ✓；
2. 测单个节点的延迟 ✓（`test_node_delay` ✓）✓ 一直直接走 HTTP ✓。

而且运行时配置 ✓ 是从用户的自定义配置开始的 ✓，`external-controller: 127.0.0.1:9090` ✓
（默认配置里就有 ✓）✓ 也被写进去 ✓ → 程序启动的内核 ✓ 在 9090 上开了 TCP 端口 ✓。

## 决策

1. 程序启动的内核 ✓ 只用本地套接字 ✓（Unix domain socket / 命名管道 ✓）交互 ✓：
   读代理合集 ✓、测速 ✓、换成员 ✓、重载配置 ✓、WebSocket 流（日志 ✓、连接 ✓、流量 ✓、内存 ✓）✓
   全都走套接字 ✓，不走 HTTP ✓。
2. 运行时配置 ✓ 不写 `external-controller` ✓ → 内核 ✓ 不开网络端口 ✓。
3. 套接字连不上时 ✓ 不再偷偷换成 HTTP ✓：说的是「核心未运行」✓（`CoreNotRunning` ✓）✓。
4. 「外部控制器地址」✓ 这个选项 ✓ 从设置页去掉 ✓：控制器地址 ✓ 现在是程序的事 ✓。
   老的安装 ✓ 里那个键 ✓ 读的时候 ✓ 一并清掉 ✓，程序 ✓ 在日志里说一句 ✓，
   免得无声无息 ✓。
   （这一条 ✓ 与第 2 条 ✓ 一样 ✓，已被 ADR 0044 ✓ 取代 ✓。）

## 候选方案与后果

- **保留 HTTP 兜底 ✓（不采用）**：套接字不在的时候 ✓ 还能试试网络地址 ✓。
  但程序启动的内核 ✓ 本来就没有网络端口 ✓，兜底 ✓ 只是把「核心没起」✓
  变成一句含糊的错 ✓；而且用户要的 ✓ 就是不走 HTTP ✓。
- **保留「外部控制器地址」这个选项 ✓，只是不写进运行时配置 ✓（不采用）**：
  字段 ✓ 摆在那里 ✓ 却什么也不做 ✓，是留着骗人的 ✓。
- **只用本地套接字 ✓（采用）**：内核 ✓ 不开端口 ✓，程序 ✓ 不走 HTTP ✓；
  代价是 ✓ 手改过运行时配置 ✓ 又把套接字删了的人 ✓ 会看到 ✓「核心未运行」✓。

## 风险与约束

- **内核版本 ✓**：mihomo 1.19 ✓ 有 `external-controller-unix` ✓ 和 `external-controller-pipe` ✓
  （内核 ✓ 不认 `external-controller: unix://…` ✓ 那种写法 ✓）✓。
- **系统服务模式 ✓**：TUN 开着的时候 ✓ 内核由 root 的 launchd 守护进程跑 ✓，
  用的还是同一份 `runtime.yaml` ✓ → 套接字 ✓ 路径 ✓ 一样 ✓。
- **密钥 ✓**：`secret` ✓ 留着 ✓（套接字上的接口 ✓ 也要密钥 ✓）✓。

## 验证

- `cargo fmt --check`、`cargo check --all-targets`、`cargo test`、`cargo clippy --all-targets
  --all-features -- -D warnings`：均退出码 0 ✓。
- 单元测试 ✓：运行时配置里没有 `external-controller` ✓、有本地套接字 ✓；
  客户端 ✓ 走套接字 ✓ 能拿到延迟 ✓；套接字不在的时候 ✓ 说的是「核心未运行」✓，
  网络地址 ✓ 没有被用上 ✓。

## 关联

- `docs/plans/log-only-missing-and-local-socket.md`
- `docs/decisions/0020-node-catalog-local-controller-group-interactions.md`
- `docs/ui-map.md`、`README.md`
