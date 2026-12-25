# 设计：订阅格式兼容扩展

对应计划：`docs/plans/subscription-formats.md`。范围：`page.subscriptions` 背后的 `features/subscription_manager`；不改页面 ID 与 UI 结构。

## 1. 统一入口（`formats.rs`）

```rust
pub struct NormalizedSubscription {
    pub profile_yaml: String,
    pub skipped: usize,
}

pub fn normalize_subscription(text: &str) -> Result<NormalizedSubscription, String>
```

- 去掉 UTF-8 BOM 与前后空白；空内容报错。
- **JSON 候选**：文本以 `{` / `[` 开头，或去除空白后的整段是 Base64 且解码结果以 `{` / `[` 开头 → `serde_json::from_str`，成功则交给 `json_profiles::convert_json_value`；若解析失败则继续按 YAML 处理（兼容 YAML flow 语法）。
- **分享链接**：`share_links::looks_like_share_links`（明文或整体 Base64 后首行是指纹协议）→ `convert_share_links`。
- **mihomo YAML**：`parser::decode_profile_text`（明文或 Base64 YAML，含 `proxies` / `proxy-providers`）。
- 若全部失败：JSON 候选已识别出 JSON 结构但无可识别节点时优先返回其明确错误；否则返回原有 YAML 错误或汇总提示（保留「YAML」/「节点」关键字，兼容既有断言）。

`download.rs` 的 `fetch_local_subscription` 与 `fetch_subscription` 都改调 `normalize_subscription`，保留 10MB、UTF-8、`skipped`、`name`、`usage` 行为。

## 2. 分享链接（`share_links.rs`）

- 协议：`ss`（SIP002 与旧式整体 Base64、`plugin` / `plugin-opts`）、`ssr`、`vmess`（v2rayN Base64 JSON 与 `uuid@host` URI 变体）、`vless`（TLS / REALITY / flow / alpn / fp / encryption）、`trojan`（TLS / REALITY / sni / alpn / fp / insecure）、`hysteria2` / `hy2`、`hysteria`、`tuic`、`wireguard` / `wg`、`socks5` / `socks`、`http` / `https`。
- 传输：`tcp`/`raw`、`ws`、`grpc`、`h2`、`http`、`httpupgrade`（映射 `network: ws` + `ws-opts.v2ray-http-upgrade: true`）、`xhttp`（`network: xhttp` + `xhttp-opts: {path, host, mode}`）；未支持的传输（如 kcp/quic）跳过并计数。
- 共享助手（`pub(crate)`）：`base_proxy`、`set_tls`、`insert_ws_opts`、`insert_grpc_opts`、`insert_h2_opts`、`insert_http_opts`、`insert_xhttp_opts`、`parse_plugin_spec`、`decode_b64_text`、`url_decode` 等，供 JSON 转换复用。
- `looks_like_share_links` 扩展为全部协议；Base64 整体解码沿用 [STANDARD, URL_SAFE, URL_SAFE_NO_PAD]，解码结果必须含 `://`。
- 单行/多行相同处理；空行忽略；无法解析的行计入 `skipped`；全部失败返回「订阅中没有可识别的分享链接（支持 ss、ssr、ves…）」。

## 3. JSON 配置（`json_profiles.rs`）

按根结构分派：

1. **Clash JSON**：对象含 `proxies` 或 `proxy-providers` → 转为 YAML（保留整个配置），校验非空节点。
2. **SIP008**：对象含 `servers` 数组 → 每项 `server/server_port/method/password/remarks/plugin/plugin_opts` 转 `ss` 代理。
3. **outbounds 配置**：对象含 `outbounds` 数组：
   - 项含 `protocol` → v2ray JSON：vmess / vless / shadowsocks / trojan / socks / http；freedom / blackhole / dns / loopback 静默忽略；其余计入 skipped。
   - 项含 `type` → sing-box JSON：shadowsocks / vmess / vless / trojan / hysteria / hysteria2 / tuic / wireguard / socks / http；direct / block / dns / selector / urltest 静默忽略；其余计入 skipped。
   - streamSettings/tls/transport 映射与分享链接共用字段：`reality-opts`、`client-fingerprint`、`skip-cert-verify`、`alpn`、`ws-opts`（含 early data 与 http-upgrade）、`grpc-opts`、`h2-opts`、`xhttp-opts`。
4. **数组根**：字符串数组按分享链接转换；代理对象数组包装成 `proxies`；其余报错。
5. 转换结果为空或无法识别：返回「订阅 JSON 中没有可识别的节点（支持 Clash proxies、SIP008 servers、sing-box outbounds、v2ray outbounds）」；带 JSON 解析失败时返回解析错误。

## 4. 页面与文档

- 订阅页说明文案从「mihomo 订阅」调整为兼容多种常见订阅格式并保存为明文 mihomo YAML。
- 更新 `README.md`、`docs/ui-map.md`（`page.subscriptions`）、`docs/architecture.md`（`subscription_manager` 职责）、`CHANGELOG.md` Unreleased。

## 5. 测试策略

- `share_links.rs`：逐协议/逐传输字段映射；整体 Base64；未知行跳过；不误判 YAML。
- `json_profiles.rs`：SIP008、sing-box、v2ray、Clash JSON、数组根、控制类 outbounds 忽略、非法项跳过、无节点错误。
- `formats.rs`：YAML、Base64 YAML、通用链接、Base64 链接、单条 URI、Base64 JSON、v2ray/sing-box/SIP008/Clash JSON 的识别与转换；完全不识别错误。
- `download.rs`：本地订阅分别以 JSON 与分享链接读取；既有 YAML 与错误断言保持。
- 转换结果用 `nodes::nodes_from_profile` 验证可解析为节点；必要时使用本机 mihomo `-t` 校验示例配置。
