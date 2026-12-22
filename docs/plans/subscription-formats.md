# 订阅格式兼容扩展（通用 / v2ray / URI / JSON）

## 规划

**目标**

订阅导入与更新（远程下载、本地文件、自动更新）在现有 mihomo YAML 基础上，自动识别并兼容以下常见订阅格式，统一转换成 mihomo 可用的明文 YAML 后入库：

1. **mihomo / Clash YAML**：明文或 Base64 编码的 mihomo 配置（`proxies` / `proxy-providers`），含 Clash JSON 形式。
2. **通用格式**：明文或 Base64 编码的分享链接列表（universal subscription），自动识别整体 Base64（含 URL-safe、无填充）。
3. **v2ray 格式**：v2rayN 分享链接（`vmess://`、`vless://` 等及 `ssr://`）与 v2ray 核心 JSON 配置（`outbounds`）。
4. **URI 格式**：单条或多行 URI 分享链接：`ss://`、`ssr://`、`vmess://`、`vless://`、`trojan://`、`hysteria://`、`hysteria2://` / `hy2://`、`tuic://`、`wireguard://` / `wg://`、`socks5://` / `socks://`、`http(s)://`。
5. **JSON 格式**：Clash JSON（`proxies` / `proxy-providers`）、sing-box JSON（`outbounds` + `type`）、v2ray JSON（`outbounds` + `protocol`）、SIP008（`servers`）、JSON 分享链接数组/代理对象数组。

**验收标准**

- 远程订阅、本地订阅文件、自动更新三条路径都经同一格式识别与转换入口；无法识别的格式或空节点集返回明确中文错误；单条无法解析的行/出站计入 `skipped` 而不丢弃其他节点。
- 新协议/字段映射为 mihomo 代理定义：ws / grpc / h2 / http / httpupgrade（ws + `v2ray-http-upgrade`）/ xhttp、TLS、REALITY、uTLS 指纹、ALPN、跳过证书校验、SS 插件、Hysteria/Hysteria2/TUIC/WireGuard 常用参数。
- 现有 mihomo YAML、Base64 YAML、基础分享链接行为与错误提示不回归；`subscription-userinfo` / `content-disposition` / 10MB 限制 / UTF-8 检查保持不变。
- 单测覆盖各格式识别、各协议映射、跳过与错误；完整门禁 `scripts/check.ps1` 四道退出码如实报告。

**影响的页面 / 区域 ID**

- `page.subscriptions`（订阅管理：添加远程/本地订阅与更新流程的结果）；不新增或改名页面/区域 ID。
- 不涉及 shell 区域与 `ui-regions.json`。

**影响模块**

- `src/features/subscription_manager/share_links.rs`：扩展协议与参数解析、共享代理构造助手、Base64 整体解码。
- `src/features/subscription_manager/json_profiles.rs`（新增）：SIP008 / sing-box / v2ray / Clash JSON / 数组转换。
- `src/features/subscription_manager/formats.rs`（新增）：统一格式识别与规范化入口。
- `src/features/subscription_manager/download.rs`：本地与远程共用规范化入口，去掉重复逻辑。
- `src/features/subscription_manager/parser.rs`：保留 mihomo YAML 校验与 Base64 处理，供统一入口调用。
- 文档：本计划、设计、`README.md`、`docs/ui-map.md`、`docs/architecture.md`、`CHANGELOG.md`。

**测试**

- `share_links.rs`：新增 ss 插件 / ssr / vless reality / trojan / hysteria2 / hysteria / tuic / wireguard / socks/http URI 测试；保留既有测试。
- `json_profiles.rs`：SIP008、sing-box（vmess/vless/trojan/ss/hysteria2/tuic/wireguard/socks/http、忽略 direct/block/selector/urltest）、v2ray JSON（vmess/vless/ss/trojan、忽略 freedom/blackhole）、Clash JSON、JSON 数组、跳过与空错误。
- `formats.rs`：识别顺序测试（YAML / Base64 YAML / 通用链接 / Base64 链接 / v2ray JSON / sing-box JSON / SIP008 / Clash JSON / Base64 JSON）、单条 URI、无法识别错误。
- `download.rs`：本地订阅分别以 JSON、分享链接、mihomo YAML 读取；确保错误提示兼容既有断言。
- 门禁：`pwsh -NoProfile -File scripts/check.ps1`。

**风险与权衡**

- 格式名为常见客户端/订阅约定；不尝试解析 Loon/Surge/Quantumult X 等平台专属配置（会按无法识别拒绝）。
- 未映射的高级选项（如 ECH、部分 REALITY 新字段、mKCP/QUIC 传输、TUIC 旧 token 等）不静默削弱：整条节点跳过并计数；可见格式与已知字段尽量完整映射。
- 转换后的代理字段按 mihomo 文档书写；单测校验结构，必要时用内核 `mihomo -t` 做真机校验。

## 实施记录（2026-12-21）

- 新增 `src/features/subscription_manager/formats.rs`（`normalize_subscription`、`NormalizedSubscription`）与 `json_profiles.rs`（Clash JSON、SIP008、sing-box、v2ray、字符串/代理对象数组）；扩展 `share_links.rs`（12 种 scheme、SS 插件、SSR、REALITY、hy2/hysteria/tuic/wireguard/socks/http、ws early data、httpupgrade/xhttp、共享 `apply_tls`/`apply_network`/`apply_ss_plugin`/`apply_wireguard`/`base_proxy`/`canonical_params`/`profile_from_proxies`）；`download.rs` 本地与远程路径统一调用 `normalize_subscription`，`mod.rs` 注册新模块。
- `url_decode` 不再把 `+` 转成空格，保证 REALITY 公钥、WireGuard 密钥与密码中的字面 `+` 不被破坏。
- 校验：订阅模块 116 项单测通过；`mihomo.exe -t -f` 对合并后的全部转换样例返回 `test is successful`（期间修正的是样例里的 REALITY 公钥、证书指纹与 WireGuard 密钥格式，字段名本身全部被内核接受）；完整门禁 `scripts/check.ps1` 退出码 0，`cargo test` 902 通过 / 0 失败 / 2 忽略。
- 文档：`README.md`、`docs/ui-map.md`（`page.subscriptions`）、`docs/architecture.md`、`CHANGELOG.md` Unreleased、订阅页两处文案。
