# 节点测速 503 修复设计

日期：2026-11-01

## 1. 现象

节点页点击节点的延迟 Tag 触发测速，请求 `GET /proxies/{name}/delay?url=...&timeout=...` 后，界面悬停提示为 `controller 返回 HTTP 503`。所有节点都如此。

## 2. 根因

mihomo 的 `getProxyDelay`（`hub/route/proxies.go`）在 `proxy.URLTest(...)` 失败或返回 0 时返回 **503**，在上下文超时时返回 504。也就是说 503 是"内核发起的测速请求失败"，不是应用层错误。

`URLTest` 会让内核**经该节点**向测试 URL 发起一次 HEAD 请求。只要内核的出站连接失败，测试就失败。

本机复现（用 `~/Library/Application Support/yanet-clash/runtime.yaml` 启动内核）：

| 配置 | `DIRECT` 测速 | 节点测速 |
| --- | --- | --- |
| `interface-name: en0` | 503 | 503 |
| `interface-name: ""` | 200 `{"delay":20}` | 200 `{"delay":201}` |

`en0` 在本机没有 IP 地址（默认路由走 `en9`），mihomo 把所有出站套接字绑定到 `en0`，于是每一次拨号都失败，所有测速都返回 503。

`interface-name: en0` 来自 `src/config/default.yaml`（抄自 mihomo 示例配置），是随应用分发的默认值，因此每台出口网卡不叫 `en0` 的机器都会中招。

## 3. 设计

### 3.1 配置

- `src/config/default.yaml`：`interface-name: ""`，注释说明留空表示内核自动选择出口网卡，写错网卡会导致所有节点连接失败。
- 空字符串在生成运行时配置时会被 `prune_empty` 去掉，因此 `runtime.yaml` 中不再出现该键，mihomo 使用系统默认路由。
- `features/mihomo_config`：`make_field` 为 `interface-name` 增加说明文字，让用户在 mihomo 配置页能看到风险。

### 3.2 错误映射

`features/mihomo_controller` 的 `DelayError` 增加两个变体：

| 变体 | 触发状态码 | 界面文案 |
| --- | --- | --- |
| `TestFailed(String)` | 503 | 内核测速失败：内核无法通过该节点访问测试 URL；若所有节点都失败，请检查测速 URL 与内核配置中的 `interface-name` |
| `BadRequest(String)` | 400 | 内核拒绝了测速参数，请检查测速超时（1000–32767 ms）与测试 URL |

503 时附带内核返回的 `message`（mihomo 的错误体为 `{"message": "..."}`）；内核的通用文案 `An error occurred in the delay test` 不重复展示。

`parse_delay` 是唯一的状态码映射点，签名不变，因此页面与 `app.rs` 不需要改动。

### 3.3 超时范围

mihomo 用 `strconv.ParseInt(timeout, 10, 16)` 解析 `timeout`，超过 32767 会返回 400。因此：

- `SPEED_TEST_TIMEOUT_RANGE` 收窄为 `1000..=32767`。
- `ApplicationSettings::speed_test_timeout` 读取时夹紧到该范围，旧的非法配置值不会让请求失败。

### 3.4 状态与数据流

状态流不变：`pages/nodes.rs` 点击 Tag → `app.rs::measure_node_speed` → 后台线程 `mihomo_controller::test_node_delay` → 结果写入 `subscriptions.latency`（`Latency::Measured` / `Latency::Failed`）→ 页面显示 Tag，悬停显示 `via` 或失败原因。

## 4. 测试策略

- `mihomo_controller`：503 → `TestFailed`，400 → `BadRequest`，503 的内核 message 被提取、通用文案被过滤。
- `application_config`：超时范围边界；读取时夹紧；默认配置的 `interface-name` 为空。
- `mihomo_config`：`interface-name` 字段带说明。
- 手工验证：用真实 `runtime.yaml` 启动内核，分别在 `interface-name` 为 `en0` 与空的情况下调用 delay 接口，确认状态码从 503 变为 200。

## 5. 不在本次范围

- 不自动探测出口网卡并改写用户配置：网卡"存在"不等于"有地址"，可靠检测需要读系统接口列表，超出本次范围。
- 不改批量"测试延迟"（DNS 计时）的实现。
