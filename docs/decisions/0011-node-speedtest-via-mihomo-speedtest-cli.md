# 0011：节点测速调用 mihomo-speedtest CLI，不把 mihomo-speedtest-rs 作为库依赖

> **状态更新（2026-11-01）**：节点页的延迟显示改由 ADR 0012 实现（DNS 策略的 UDP 查询计时），不再调用 `mihomo-speedtest`。本文件中的测速（带宽）方案仍保留为未来选项，当前未实施。

## 背景

需要对启用订阅中的节点做测速（延迟、下载速度）。候选工具是 crates.io 上的 `mihomo-speedtest-rs`（1.1.2，Apache-2.0）。

## 已验证的事实

- 作为库依赖会新增 **39 个依赖包**，并引入 `native-tls` 与 `openssl-sys`。本项目目前只使用 `rustls`，这会形成第二套 TLS。
- 其 CLI 依赖 `clap`、`indicatif`、`colored`、`comfy-table` 与 `tokio`，这些是终端和异步运行时技术栈，GUI 应用不需要。
- 库的 `ProxyConfig` 对订阅节点的往返转换是忠实的（已测试：ss、vless+reality、vmess+ws 三例语义一致，包括 `extra` 兜底字段）。
- CLI 的 `--json` 输出为 `serde_json::to_string_pretty` 的结果数组。`latency` 等 `Duration` 字段序列化为 `{secs, nanos}`，不是毫秒。
- `--filter` 是对节点名的无锚点子串正则匹配（`regex.is_match`）。直接用节点名过滤会误选同前缀节点（例如 `香港 01` 匹配 `香港 010`）。必须使用 `^<regex::escape(name)>$`。已用同一 `regex` crate 验证。
- CLI 支持 `--mihomo-binary`，可以复用应用已安装的 mihomo 内核；支持 `--mihomo-config-dir`，可把临时目录指向应用数据目录内。

## 已验证的关键修正（2026-10-31）

- CLI 默认走 **直连测速**（`main.rs` 的 `else` 分支，`SpeedTester`）。对 Trojan、Hysteria2、AnyTLS、Shadowsocks、VMess、VLESS、WireGuard，客户端不设置代理（`network/client.rs`），因此直连模式测到的是**本机网络**，而不是节点。
- 实测同一 VLESS 节点：直连 70 ms；`--use-mihomo` 经代理 485 ms。两者差距证明直连结果无效。
- **因此必须传入 `--use-mihomo`**，它启动独立的 mihomo 进程并经其代理端口测速。应用不得使用默认直连模式。

## 决策

1. **不把 mihomo-speedtest-rs 加入 `Cargo.toml`**。应用通过子进程调用 `mihomo-speedtest` 可执行文件，解析其 JSON 输出。
2. CLI 可执行文件的位置由设置决定，默认为应用数据目录中的 `tools/mihomo-speedtest`，并允许用户指定路径。应用不负责自动安装它。调用时必须带 `--use-mihomo --mihomo-binary <应用内核路径>`。
3. 每个节点单独调用一次 CLI，过滤器为 `^<regex::escape(显示名)>$`，避免误选。
4. 显示名为 `订阅名 + 节点名`；过滤使用的是订阅中的原始节点名，而非显示名。注意：CLI 只看到它收到的配置文件，因此写入临时配置时节点名必须与过滤器一致。

## 候选方案与后果

- **库依赖**：功能完整，但 39 个包、第二套 TLS 与 tokio 运行时，成本明显高于收益，因此不采用。
- **自实现（复用 mihomo 进程管理 + reqwest）**：无新依赖，但需要自行实现测速逻辑，用户已选择不采用。
- **调用 CLI（采用）**：依赖隔离在进程边界之外，应用的依赖树不变；代价是用户需要一个额外的可执行文件，并且要维护 JSON 解析与进程超时。

## 风险

- CLI 输出格式随上游版本变化：需固定版本并在解析失败时给出明确错误，不静默。
- 测速会真实访问 `speed.cloudflare.com`，消耗流量（默认下载 50 MB、上传 20 MB）。需在界面说明并允许用户调整或仅测延迟（`--fast`）。
- 每个节点启动一次 CLI 会很慢；需要并发与取消能力，并且不能阻塞 UI 线程。

## 回退

删除节点菜单与 `subscription_manager` 中的测速调用即可。不影响订阅数据与运行时配置。
