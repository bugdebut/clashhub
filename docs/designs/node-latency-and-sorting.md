# 节点延迟测试与排序设计

## 1. 组件边界

| 模块 | 职责 | 依赖 |
| --- | --- | --- |
| `features/subscription_manager/nodes.rs` | 节点列表、自然排序、按延迟排序；纯函数，无 IO | `features/node_latency::Latency` |
| `features/node_latency/` | 读取 `runtime.yaml` 的 `dns` 段、按 mihomo 规则生成解析链、UDP 查询计时、系统 DNS 兜底 | 标准库 `std::net`、`std::fs`；不依赖 `core_manager` 或 `app.rs` |
| `app.rs` | 启动后台测试、保存结果、管理排序与 tab 状态 | `features/*` |
| `pages/nodes.rs` | 渲染卡片、Tag、HoverCard、排序菜单 | `App` 状态 |

路径由调用方传入，`node_latency` 不查找应用数据目录。

## 2. 状态归属

`SubscriptionListState` 新增：

- `latency: HashMap<String, Latency>`：以节点的运行时名称为键保存结果。
- `latency_running: bool`：探测进行中，禁用"测试延迟"按钮，避免重复启动。
- `node_sort`：扩展为 `NodeSort::{NameAscending, NameDescending, LatencyAscending}`。

结果只在内存中。重启应用后需要重新测试。节点列表刷新时保留仍然存在的节点的结果。

## 3. 自然排序

`natural_cmp(a, b)`：把字符串切分为数字段与非数字段。两段都是数字时按数值比较（先去掉前导零，再比较长度与字典序，避免整数溢出）；否则按字符比较。数字段与非数字段相遇时按字符比较。相等时按原始字符串比较，保证顺序确定。

`香港 2 < 香港 10`，`a2 < a10`，`节点 01` 与 `节点 1` 按数值相等后由原始字符串决定顺序。

## 4. 延迟结果

```text
enum Latency {
    Pending,                  // 尚未测试
    Measured { rtt, via },    // 解析耗时，以及实际解析所用的服务器说明
    IpDirect,                 // 服务器为 IP，无需解析
    Failed(String),           // 所有解析方式均失败，列出每次尝试
}
```

展示规则：

- `Measured`：`rtt < 100ms` 绿色 `success` Tag；`100ms ≤ rtt ≤ 500ms` 橙色 `warning` Tag；`rtt > 500ms` 红色 `danger` Tag。文本为毫秒数。悬停显示 `via`。
- `Failed`：红色 `danger` Tag，文本 `error`。悬停显示每次尝试的原因。
- `IpDirect`：灰色 `secondary` Tag，文本"IP 直连"。
- `Pending`：灰色 Tag "未测试"。

"橙色"对应 `warning`，"绿色"对应 `success`，"红色"对应 `danger`。

## 5. 解析链（mihomo 规则）

依据 mihomo DNS 文档（<https://wiki.metacubex.one/config/dns/>），解析节点域名时：

- `proxy-server-nameserver` 非空：`proxy-server-nameserver-policy` → `proxy-server-nameserver`。
- `proxy-server-nameserver` 为空：`nameserver-policy` → `nameserver` → `fallback`。此时 `proxy-server-nameserver-policy` 不生效。

每一步内按顺序尝试服务器。空的步骤跳过。全部失败后使用系统 DNS（`getaddrinfo`）兜底。

策略键的匹配规则（依据 mihomo 通配符语法）：

- `example.com`：精确匹配（忽略大小写与末尾 `.`）。
- `+.example.com`：匹配 `example.com` 本身及所有子域名。
- `.example.com`：只匹配子域名，不含 `example.com` 本身。
- `*.example.com`：只匹配上一级的一个标签。
- 多条匹配时：精确优先，其次按后缀长度取最长者。

服务器格式：

- `IP`、`IP:端口`、IPv6（裸地址或 `[地址]:端口`）、以及带 `#接口` 后缀的写法：明文 UDP，可查询。
- 带协议前缀（`https://`、`tls://`、`quic://`、`dhcp://` 等）：不是明文 UDP，跳过，并在结果中注明。

当前默认配置的 `nameserver` 与 `fallback` 均为加密协议，因此默认会由系统 DNS 兜底。

## 6. 查询与计时

明文 UDP 服务器（RFC 1035 手写 A 记录查询）：

1. 随机 16 位事务 ID，标志位设为递归查询。
2. 问题段：域名按标签编码，类型 A（1），类 IN（1）。
3. `UdpSocket` 设置读写超时 2 秒。发送前取 `Instant::now()`，收到响应后计时。
4. 校验响应：事务 ID 一致、响应位为 1、RCODE 为 0 或 3（NXDOMAIN 也说明服务器可达）。其他 RCODE 视为失败。

系统 DNS：在独立线程调用 `getaddrinfo`，主线程用 `recv_timeout` 限制 2 秒。超时后该线程仍会运行到系统返回，但结果被丢弃。

IP 类型服务器不做解析，直接标记 `IpDirect`。

## 7. 后台执行与取消

- 点击"测试延迟"时，在后台线程对所有节点依次（或以小并发）执行探测，结果通过 `mpsc::channel` 回传，与订阅任务的模式一致（`cx.spawn` 循环 `try_recv`）。
- 同一时间只允许一个探测任务。`latency_running` 为真时忽略新请求。
- 每个查询有 2 秒超时，整体不会无限阻塞。
- 切换页面不取消任务；结果回传时若节点已不存在，丢弃该结果。

## 8. 错误与空状态

- 运行时配置不存在或无法读取：`latency` 中所有域名节点标记为 `Failed("无法读取运行时配置：…")`，并在页面顶部 Alert 显示原因。不静默。
- 无任何节点：沿用现有空状态。
- 运行时配置读取失败：域名节点全部标记为 `Failed`，并附原因。
- 默认配置（加密 DNS）：由系统 DNS 兜底，悬停说明中写明"经系统 DNS 解析"。

## 9. 排序

`NodeSort` 三个选项：

- `NameAscending` / `NameDescending`：自然顺序（数字按数值，`香港 2 < 香港 10`）。
- `LatencyAscending`：`Measured` 按 `rtt` 升序，同值按自然顺序；其余（`Pending`、`IpDirect`、`Failed`）排在后面，组内按自然顺序。

排序菜单使用 `Button::dropdown_caret` + `dropdown_menu`，当前项用 `PopupMenuItem::checked` 标示。

## 10. 卡片布局

- 标题：节点的运行时名称，单行，`truncate()`，外层 `min_w_0` 允许收缩。
- 标题 hover：`HoverCard` 包裹标题，内容为完整名称，使用 `appearance(true)`。仅当名称确实被截断时才有意义，但为简单起见始终提供，内容与标题一致，不产生误导。
- 下方：类型（小字）与延迟 Tag，靠右对齐。
- 不显示服务器地址。

## 11. 测试策略

- 单元测试（纯函数，无 IO）：
  - 自然排序：`2 < 10`、前导零、混合段、相等字符串的确定顺序。
  - RTT 分类：99、100、500、501 ms 的归属。
  - 排序：延迟升序、失败与未测排在后面。
  - 策略匹配：精确、`+.`、`.`、`*.` 四种键；精确优先，后缀长者优先；大小写与末尾点。
  - nameserver 解析：`IP`、`IP:端口`、IPv6 两种写法、加密协议被拒绝。
  - 解析链：有无 `proxy-server-nameserver` 两种顺序；空步骤跳过；`proxy-server-nameserver-policy` 在无 `proxy-server-nameserver` 时不生效。
  - 回退：加密服务器被跳过后由系统 DNS 兜底；静默的服务器超时后尝试下一个；全部失败时结果列出每次尝试。
  - DNS 报文编码与响应校验：事务 ID、RCODE、截断报文。
- 集成测试：本地绑定 `127.0.0.1:0` 的 UDP 服务器模拟 nameserver，验证 RTT 计时与超时路径。
- 界面：`cargo check` 与 clippy 覆盖编译；界面效果需要用户在运行中的应用里确认。

## 12. 回退

删除 `features/node_latency`、`latency` 状态与页面中的 Tag、HoverCard 和排序选项即可。节点列表、订阅数据与运行时配置不受影响。
