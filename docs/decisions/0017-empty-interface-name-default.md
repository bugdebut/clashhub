# 0017：默认配置不固定出口网卡，测速失败按内核语义分类

## 背景

节点页的单节点测速通过 mihomo 的 `GET /proxies/{name}/delay` 完成（ADR 0013）。用户反馈测速一直失败，界面提示 `controller 返回 HTTP 503`。

排查过程：mihomo 的 `getProxyDelay` 在 `proxy.URLTest(...)` 失败或返回 0 时返回 **503**，上下文超时时返回 504，其余错误状态原样透传。也就是说 503 是"内核发起的测速请求失败"，不是应用层错误，裸的 `HTTP 503` 对用户没有诊断价值。

用本机的 `runtime.yaml` 启动内核直接调用该接口复现：

| 配置 | `DIRECT` 测速 | 节点测速 |
| --- | --- | --- |
| `interface-name: en0` | 503 | 503 |
| `interface-name: ""` | 200 `{"delay":20}` | 200 `{"delay":201}` |

根因是 `src/config/default.yaml` 随应用分发的默认值 `interface-name: en0`（抄自 mihomo 示例配置）。mihomo 会把所有出站套接字绑定到该网卡；本机 `en0` 没有 IP 地址（默认路由走 `en9`），于是每一次拨号都失败，所有节点的测速都返回 503。

顺带发现第二个限制：mihomo 用 `strconv.ParseInt(timeout, 10, 16)` 解析 `timeout`，超过 32767 会返回 **400**（实测 `timeout=60000` 返回 `{"message":"Body invalid"}`），而应用允许的输入上限是 60000。

## 决策

1. 默认配置的 `interface-name` 置空。空字符串在生成运行时配置时被 `prune_empty` 去掉，`runtime.yaml` 中不再出现该键，内核按系统路由自动选择出口网卡。
2. 不自动探测并改写用户的 `interface-name`。网卡"存在"不等于"有 IP 地址"，可靠检测需要读取系统接口列表，超出本次范围。
3. `mihomo_controller` 增加两个错误变体：
   - `TestFailed(String)`：HTTP 503，内核测速失败。文案为"内核无法通过该节点访问测试 URL"，并提示检查测速 URL 与内核配置中的 `interface-name`。
   - `BadRequest(String)`：HTTP 400，内核拒绝参数。文案提示检查测速超时与测试 URL。
4. 503 时附带内核返回的 `message`；内核的通用文案 `An error occurred in the delay test` 不重复展示。
5. 测速超时上限从 60000 收窄为 32767（内核按 int16 解析），并在读取程序配置时把越界值夹紧到范围内，避免旧配置让测速请求直接失败。

## 候选方案

- **保留 `interface-name: en0` 默认值**：在出口网卡恰好是 `en0` 的机器上没问题，但在其他机器上所有节点都不可用，且失败原因极难自查。
- **在应用里探测出口网卡并自动写入**：网卡存在不等于有地址，检测不可靠；且会覆盖用户的显式设置。
- **只改文案不改默认值**：用户仍然无法测速，只是错误信息更好看，不解决问题。
- **在界面提供"重试/切换测速 URL"**：503 与测试 URL 无关（DIRECT 也失败），不解决根因。

## 后果

- 出口网卡由内核按系统路由选择，与 mihomo 官方默认一致；`tun.auto-detect-interface` 仍为 `true`。
- 用户的 `settings.yaml` 若显式写了 `interface-name`，仍按用户设置生效。
- 测速超时的可用上限从 60 秒变为约 32.7 秒，足够覆盖绝大多数节点。
- 测速失败时界面给出可读原因，并指向最常见的两个原因（测试 URL、出口网卡）。

## 风险

- 修改 `interface-name` 会影响所有出站连接。若某个用户的网络确实需要绑定特定网卡，可在 mihomo 配置页自行填写（该字段仍在设置页中，并附有说明）。
- mihomo 的状态码语义属于其内部实现，版本变化时需复核 503/400 的含义。

## 回退

把 `src/config/default.yaml` 的 `interface-name` 改回 `en0`（或删除 ADR 0017 对应的错误映射）即可；错误映射的改动向后兼容，只是文案不同。
