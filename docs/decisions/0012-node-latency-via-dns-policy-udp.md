# 0012：节点延迟通过 DNS 策略的 UDP 查询计时，不调用 mihomo-speedtest

> **状态更新（2026-11-01）**：本决策的 DNS 解析计时实现已被删除。节点延迟改由内核测量：单节点用 controller 的 delay 接口（ADR 0013），批量测速用代理合集的 healthcheck 接口（ADR 0018）。`features/node_latency` 只保留延迟结果类型 `Latency`、`Band` 与 `band()`。本文件保留为历史记录。

## 背景

节点页需要显示延迟（RTT），并且延迟要通过 `dns.proxy-server-nameserver-policy` 中该节点域名对应的 DNS 服务器测得。ADR 0011 曾选择调用 `mihomo-speedtest` CLI 做完整测速（延迟与带宽）。本次需求只需要 RTT，且要求走指定的 DNS 策略，与 ADR 0011 的目标不同。

## 已验证的事实

- `runtime.yaml` 中的 `dns.proxy-server-nameserver-policy` 由 `features/runtime_config` 生成，键为服务器域名，值为 nameserver 字符串或列表（`src/features/runtime_config/mod.rs` 的 `generate_policy`）。
- 默认配置 `src/config/default.yaml` 中 `proxy-server-nameserver: []`，因此默认不生成策略。
- `mihomo-speedtest` CLI 默认直连测速，测到的是本机网络；使用 `--use-mihomo` 才经过节点（ADR 0011）。它不支持"只用某个 DNS 服务器解析"，因此无法满足本次要求。
- 标准库 `std::net::UdpSocket` 足以完成一次 A 记录查询，无需新依赖。

## 决策

1. 节点延迟为解析节点服务器域名所用的时间，解析顺序遵循 mihomo 文档（<https://wiki.metacubex.one/config/dns/>）：
   - 若 `proxy-server-nameserver` 非空：先 `proxy-server-nameserver-policy`，再 `proxy-server-nameserver`。
   - 若 `proxy-server-nameserver` 为空：先 `nameserver-policy`，再 `nameserver`，最后 `fallback`。`proxy-server-nameserver-policy` 在此情况下不生效，与 mihomo 一致。
   - 每一步内按顺序尝试服务器。明文 UDP 服务器发送一次 A 记录查询并计时；加密或未知协议跳过并在结果中列出。
   - 全部失败后使用系统 DNS（`getaddrinfo`）兜底，超时 2 秒。
   - 结果显示耗时与实际解析所用的服务器（或失败时列出的每次尝试）。
2. 使用标准库手写最小 DNS 报文（RFC 1035），不新增依赖，不修改 `Cargo.toml`。
3. 只支持明文 UDP nameserver。加密协议（`https://`、`tls://`、`quic://`）被跳过并在结果中注明，不伪造结果。当前默认配置的 `nameserver` 与 `fallback` 均为加密协议，因此默认情况下将由系统 DNS 兜底。
4. IP 地址服务器不查询，直接标记"IP 直连"。
5. 结果只保存在内存中，不写入数据库或运行时配置。
6. 本决策取代 ADR 0011 中"用于延迟显示"的部分。ADR 0011 中的测速（带宽）方案仍保留为未来选项，但当前不实施。

## 候选方案

- **调用 mihomo 的 delay API**：经过节点真实链路，但需要核心运行并携带 controller 密钥，且测的是代理路径而非 DNS 策略。不满足需求。
- **TCP 连接计时**：不依赖 DNS，但测的是节点端口，不是 DNS 策略，不满足需求。
- **引入 DNS 库（如 hickory-dns）**：功能完整，但增加依赖与技术栈变更成本，而本次只需要 A 记录的单次查询。
- **手写 UDP 查询（采用）**：无新依赖，范围小，可以用本地 UDP 服务器完整测试。代价是只支持明文 DNS，并需要维护报文解析。

## 后果

- 默认配置下延迟由系统 DNS 兜底测得，结果反映的是系统解析器而非 mihomo 的解析路径。界面需要说明这一点。
- RTT 反映的是 DNS 服务器的响应时间，不是节点的端到端延迟。文档与界面需要使用"DNS 延迟"的准确含义，避免被理解为节点速度。
- 加密 DNS 策略暂不支持，需要后续单独评估。

## 风险

- DNS 报文解析需要严格校验事务 ID 与 RCODE；错误响应必须报告为失败，而不是被当作成功。
- UDP 没有可靠性保证，单次查询可能因丢包而失败。2 秒超时后标记为 error，用户可以重新测试。

## 回退

删除 `features/node_latency`、节点页的延迟 Tag 与排序选项。不影响订阅、运行时配置或核心管理。
