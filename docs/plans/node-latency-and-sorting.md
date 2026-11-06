# 节点延迟测试与排序

日期：2026-11-01

## 目标

1. 节点名称按自然顺序排序：数字按大小比较，`香港 2` 排在 `香港 10` 前。
2. 节点卡片名称不换行，超长时省略并在鼠标悬停时用 HoverCard 显示完整名称。
3. 卡片不再显示服务器域名，改为显示延迟（RTT）。
4. RTT 为通过 `dns.proxy-server-nameserver-policy` 中该节点域名所对应的 DNS 服务器完成一次解析的耗时。
5. 延迟用 Tag 展示：小于 100 ms 绿色，100 至 500 ms 橙色，超过 500 ms 红色。解析失败或无法连通显示红色 `error` Tag。
6. 增加按延迟排序的选项（从低到高，未测或失败的排在最后）。

## 验收标准

- `香港 2` 在 `香港 10` 之前；非数字部分仍按 Unicode 顺序比较。
- 节点名称超出卡片宽度时单行省略，悬停后显示含完整名称的 HoverCard。
- 卡片不显示 `server:port`。
- RTT 阈值：`< 100` 绿，`100..=500` 橙，`> 500` 红。
- DNS 查询失败、超时或 nameserver 无法连通时显示红色 `error`。
- 节点服务器为 IP 地址时不需要 DNS，显示"IP 直连"而不是错误。
- 解析链遵循 mihomo 规则（见设计文档第 5 节）；无 `proxy-server-nameserver` 时使用 `nameserver-policy` → `nameserver` → `fallback`，全部失败后系统 DNS 兜底。
- 排序菜单包含：名称 A→Z、名称 Z→A、延迟从低到高。
- 延迟结果只存在于内存中，不写入订阅数据库或运行时配置。

## 影响范围

- 页面：`page.nodes`（`src/pages/nodes.rs`）。
- 功能：`src/features/subscription_manager/nodes.rs`（自然排序、按延迟排序）；新增 DNS 延迟探测模块。
- 状态：`src/app.rs` 与 `SubscriptionListState`（延迟结果、测试进行中标记、排序选项）。
- 文档：`docs/ui-map.md`、`ui-regions.json`（页面描述）、`docs/decisions/0012-*`（延迟测试方式，取代 ADR 0011 中的测速方案）。

## 依赖与技术栈

- 不新增 crate。DNS 查询使用标准库 `std::net::UdpSocket` 手写最小 A 记录查询。
- 理由与替代方案见 ADR 0012。

## 实施步骤

1. 自然排序函数与测试（替换原有的"按 Unicode 排序"测试）。
2. RTT 分类函数与测试（阈值边界）。
3. 从运行时配置读取 `dns.proxy-server-nameserver-policy`，为域名节点找到对应 nameserver（支持精确匹配与 `*.` 通配）。
4. UDP DNS 查询计时，在后台线程执行，不阻塞 UI。
5. 页面：卡片标题截断与 HoverCard，RTT Tag，错误 Tag，排序菜单。
6. 文档与测试门禁。

## 风险与限制

- 默认配置 `proxy-server-nameserver` 为空，且 `nameserver`、`fallback` 为加密协议。这些服务器本次不支持查询，因此默认由系统 DNS 兜底，结果不反映 mihomo 的解析路径。
- 策略中的 nameserver 若是 `https://`、`tls://`、`quic://` 等加密协议，本次只支持明文 UDP（`IP` 或 `IP:端口`）。其他协议显示"暂不支持该 DNS 协议"，不会伪造结果。
- 运行时配置读取失败时，测试不能静默跳过，需要显示原因。

## 实施记录（2026-11-01）

- 自然排序：`natural_cmp` 按数字段数值比较，`香港 2 < 香港 10`；取代了原有的"Unicode 顺序"测试。
- 延迟模块：`src/features/node_latency/`，手写 RFC 1035 A 记录查询，标准库 UDP，无新依赖。
- 状态：`SubscriptionListState` 增加 `latency`、`latency_running`、`latency_error`；`refresh_nodes` 会丢弃已不存在节点的结果。
- 页面：卡片标题 `truncate` + HoverCard；RTT 为绿（<100 ms）、橙（100–500 ms）、红（>500 ms）Tag；失败为红色 `error` Tag，悬停显示原因；排序菜单含"延迟从低到高"。
- 测试门禁：`cargo fmt --check` 通过；`cargo clippy --all-targets --all-features -- -D warnings` 通过；`cargo test` 114 个通过。
- 未验证：界面效果（截断、HoverCard、Tag 颜色、排序菜单）需要用户在运行中的应用里确认。

## 解析链修正（2026-11-01）

- 依据 mihomo DNS 文档修正：`proxy-server-nameserver-policy` 仅在 `proxy-server-nameserver` 非空时生效；否则使用 `nameserver-policy` → `nameserver` → `fallback`，再以系统 DNS 兜底。
- 策略键支持 `+.`、`.`、`*.` 三种通配，精确优先，后缀长者优先。
- 加密 DNS（`https://`、`tls://`）被跳过并在结果中注明，不伪造结果。
- 悬停显示实际解析所用的服务器，或失败时每次尝试的原因。
- 测试：`cargo test` 124 个通过；`cargo fmt --check` 与 `cargo clippy --all-targets --all-features -- -D warnings` 通过。
