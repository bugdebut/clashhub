# Mihomo 配置页补全配置项，并修整数被写成浮点数

## 目标
1. 「Mihomo 配置」页覆盖 mihomo 的配置项（策略组、代理、规则除外）。
2. 整数类型的值（如 `mixed-port`）在运行时配置里保持整数，不再写成 `7894.0`。

## 依据
- mihomo 的 `Meta/config/config.go`（`RawConfig` 及其嵌套结构）。
- 本地 `src/config/default.yaml`（结构与默认值）+ `src/features/mihomo_config/fields.rs`（名字、说明、平台范围）。

## 范围
补进 `default.yaml` 并在 `fields.rs` 里写名字、说明和平台范围：

| 段落 | 新增 |
| --- | --- |
| 全局 | `port`、`socks-port`、`redir-port`、`tproxy-port`、`ss-config`、`vmess-config`、`inbound-tfo`、`inbound-mptcp`、`external-controller-pipe`、`external-controller-unix`、`geosite-matcher` |
| DNS | `ipv6-timeout`、`listen-routing-mark`、`cache-max-size`、`fallback-filter.ipcidr/domain/geosite` |
| TUN | `auto-redirect-input-mark`、`auto-redirect-output-mark`、`auto-redirect-iproute2-fallback-rule-index`、`loopback-address`、`exclude-src-port(-range)`、`exclude-dst-port(-range)`、`icmp-timeout`、`disable-icmp-forwarding`、`file-descriptor`、`inet4/inet6-route-address`、`inet4/inet6-route-exclude-address`、`processors-per-channel` |
| 嗅探 | `sniffing`、`force-domain`、`port-whitelist` |
| TLS | `client-auth-type`、`client-auth-cert`、`custom-certifactes`（内核的拼写） |
| 新段落 | `tuic-server`、`iptables`、`experimental`、`clash-for-android` |

**不做**（结构自由，现有表单模型表达不了，需要专门的编辑器）：`hosts`、`listeners`、`tunnels`、`tuic-server.users`、`dns.proxy-server-nameserver-policy`、`sniffer.sniff.*.override-destination`。
**不做**（用户排除或程序自有）：`proxy-groups`、`proxies`、`rules`、`sub-rules`、`rule-providers`、`proxy-providers`、`external-controller`、`global-client-fingerprint`。

## 整数问题
- 原因：`MihomoSettings::set_number` 把输入框的值按 `f64` 存成 `Value`，覆盖文件与运行时配置里就成了 `7894.0`。
- 修法：整数值存成整数；读取已保存的覆盖时，把「默认值是整数、覆盖值是整数值的浮点数」改回整数（治好已经存下的 `7894.0`）。

## 步骤
1. 测试先行：整数值保持整数；已存的 `7894.0` 读回来是整数。
2. 实现上面两条。
3. 补 `default.yaml` 与 `fields.rs`。
4. 门禁：fmt、check、test、clippy。

## 风险
- 新增的键会写进运行时配置：mihomo 把配置读进结构体，显式的零值和「不写」是同一个值，不会改变行为。
- 平台范围按 `config.go` 与文档标注；Windows 不在 `Platform` 里，只在说明里写「仅 Windows」。
