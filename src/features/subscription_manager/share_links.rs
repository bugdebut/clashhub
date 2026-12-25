//! Converts share links into mihomo proxies and shares the proxy-building
//! helpers with the JSON profile converter.
//!
//! Supported links: ss://, ssr://, vmess://, vless://, trojan://,
//! hysteria://, hysteria2:// / hy2://, tuic://, wireguard:// / wg://,
//! socks5:// / socks:// and http(s)://. Lines that cannot be parsed or use an
//! option this converter does not map are skipped and counted, so one bad line
//! does not discard the rest of the subscription.

use std::collections::HashMap;

use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use serde_yaml::{Mapping, Value};

/// Result of converting a list of proxies.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareLinkConversion {
    /// Complete mihomo profile: a proxies list and nothing else.
    pub profile_yaml: String,
    /// Number of proxies produced.
    pub converted: usize,
    /// Number of non-empty lines that were skipped.
    pub skipped: usize,
}

/// Normalised link/JSON parameters shared by the URI and JSON converters.
pub(crate) type Params = HashMap<String, String>;

const SCHEMES: [&str; 15] = [
    "ss://",
    "ssr://",
    "vmess://",
    "vless://",
    "trojan://",
    "hysteria://",
    "hysteria2://",
    "hy2://",
    "tuic://",
    "wireguard://",
    "wg://",
    "socks5://",
    "socks://",
    "http://",
    "https://",
];

const EMPTY_SHARE_LINK_ERROR: &str = "订阅中没有可识别的分享链接（支持 ss、ssr、vmess、vless、trojan、hysteria、hysteria2、tuic、wireguard、socks、http）";

/// Returns true when text looks like a share-link list rather than YAML.
pub fn looks_like_share_links(text: &str) -> bool {
    let candidate = decode_whole_body(text).unwrap_or_else(|| text.to_string());
    candidate
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .is_some_and(is_share_link_line)
}

/// Whether one line starts with a supported share-link scheme.
pub(crate) fn is_share_link_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    SCHEMES.iter().any(|scheme| lower.starts_with(scheme))
}

/// Converts a share-link list (plain or Base64-encoded) into a mihomo profile.
pub fn convert_share_links(text: &str) -> Result<ShareLinkConversion, String> {
    let body = decode_whole_body(text).unwrap_or_else(|| text.to_string());
    let mut proxies = Vec::new();
    let mut skipped = 0usize;
    for line in body.lines().map(str::trim).filter(|line| !line.is_empty()) {
        match parse_line(line) {
            Some(proxy) => proxies.push(proxy),
            None => skipped += 1,
        }
    }
    profile_from_proxies(proxies, skipped, EMPTY_SHARE_LINK_ERROR)
}

/// Parses one share-link line. Returns None for unsupported or malformed links.
pub(crate) fn parse_share_link_line(line: &str) -> Option<Value> {
    parse_line(line)
}

/// Wraps converted proxies in a mihomo profile. Fails when there are none.
pub(crate) fn profile_from_proxies(
    proxies: Vec<Value>,
    skipped: usize,
    empty_error: &str,
) -> Result<ShareLinkConversion, String> {
    if proxies.is_empty() {
        return Err(empty_error.to_string());
    }
    let converted = proxies.len();
    let mut profile = Mapping::new();
    profile.insert(Value::from("proxies"), Value::Sequence(proxies));
    let profile_yaml = serde_yaml::to_string(&Value::Mapping(profile))
        .map_err(|error| format!("生成订阅配置失败：{error}"))?;
    Ok(ShareLinkConversion {
        profile_yaml,
        converted,
        skipped,
    })
}

/// Decodes the whole body as Base64 when it is a single encoded blob that yields
/// share links. Returns None for plain text.
fn decode_whole_body(text: &str) -> Option<String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() || compact.contains("://") {
        return None;
    }
    decode_b64_text(&compact).filter(|decoded| decoded.contains("://"))
}

fn parse_line(line: &str) -> Option<Value> {
    let (scheme, rest) = line.split_once("://")?;
    match scheme.to_ascii_lowercase().as_str() {
        "ss" => parse_shadowsocks(rest),
        "ssr" => parse_ssr(rest),
        "vmess" => parse_vmess(rest),
        "vless" => parse_vless(rest),
        "trojan" => parse_trojan(rest),
        "hysteria2" | "hy2" => parse_hysteria2(rest),
        "hysteria" => parse_hysteria(rest),
        "tuic" => parse_tuic(rest),
        "wireguard" | "wg" => parse_wireguard(rest),
        "socks5" | "socks" => parse_socks(rest),
        "http" => parse_http_proxy(rest, false),
        "https" => parse_http_proxy(rest, true),
        _ => None,
    }
}

/// ss://base64(method:password)@host:port[/?plugin=...]#name,
/// ss://method:password@host:port#name or the legacy
/// ss://base64(method:password@host:port)#name.
fn parse_shadowsocks(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (raw_userinfo, host_rest) = match body.split_once('@') {
        Some((user, after)) => (user.to_string(), after.to_string()),
        None => {
            let decoded = decode_b64_text(body)?;
            let (user, after) = decoded.rsplit_once('@')?;
            (user.to_string(), after.to_string())
        }
    };
    let (host_port, query) = split_query(&host_rest);
    let host_port = host_port.trim_end_matches('/');
    let params = parse_query(query);
    let userinfo = decode_userinfo(&raw_userinfo)?;
    let (method, password) = userinfo.split_once(':')?;
    let (server, port) = split_host_port(host_port)?;
    let mut proxy = base_proxy("ss", &name, &server, port);
    proxy.insert(Value::from("cipher"), Value::from(method));
    proxy.insert(Value::from("password"), Value::from(password));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    if let Some(spec) = params.get("plugin").filter(|value| !value.is_empty()) {
        let (plugin, opts) = match spec.split_once(';') {
            Some((plugin, opts)) => (plugin, opts),
            None => (spec.as_str(), ""),
        };
        apply_ss_plugin(&mut proxy, plugin, opts)?;
    }
    Some(Value::Mapping(proxy))
}

/// Applies a shadowsocks plugin specification as mihomo plugin and plugin-opts.
/// Returns None for plugins that cannot be mapped, so the node is skipped
/// instead of silently dropping its transport.
pub(crate) fn apply_ss_plugin(proxy: &mut Mapping, plugin: &str, opts: &str) -> Option<()> {
    let mut options: Params = Params::new();
    for part in opts
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let (key, value) = part.split_once('=').unwrap_or((part, "1"));
        options.insert(key.to_ascii_lowercase(), value.to_string());
    }
    match plugin.trim().to_ascii_lowercase().as_str() {
        "obfs-local" | "simple-obfs" | "obfs" => {
            proxy.insert(Value::from("plugin"), Value::from("obfs"));
            let mut plugin_opts = Mapping::new();
            let mode = param(&options, &["obfs", "mode"]).unwrap_or("http");
            plugin_opts.insert(Value::from("mode"), Value::from(mode));
            if let Some(host) = param(&options, &["obfs-host", "host"]).filter(|v| !v.is_empty()) {
                plugin_opts.insert(Value::from("host"), Value::from(host));
            }
            proxy.insert(Value::from("plugin-opts"), Value::Mapping(plugin_opts));
        }
        "v2ray-plugin" => {
            proxy.insert(Value::from("plugin"), Value::from("v2ray-plugin"));
            let mut plugin_opts = Mapping::new();
            plugin_opts.insert(
                Value::from("mode"),
                Value::from(param(&options, &["mode"]).unwrap_or("websocket")),
            );
            if options.get("tls").is_some_and(|value| is_truthy(value)) {
                plugin_opts.insert(Value::from("tls"), Value::Bool(true));
            }
            if let Some(host) = options.get("host").filter(|v| !v.is_empty()) {
                plugin_opts.insert(Value::from("host"), Value::from(host.as_str()));
            }
            if let Some(path) = options.get("path").filter(|v| !v.is_empty()) {
                plugin_opts.insert(Value::from("path"), Value::from(path.as_str()));
            }
            if options.get("mux").is_some_and(|value| is_truthy(value)) {
                plugin_opts.insert(Value::from("mux"), Value::Bool(true));
            }
            proxy.insert(Value::from("plugin-opts"), Value::Mapping(plugin_opts));
        }
        "shadow-tls" => {
            let password = options.get("password").filter(|v| !v.is_empty())?;
            proxy.insert(Value::from("plugin"), Value::from("shadow-tls"));
            let mut plugin_opts = Mapping::new();
            if let Some(host) = options.get("host").filter(|v| !v.is_empty()) {
                plugin_opts.insert(Value::from("host"), Value::from(host.as_str()));
            }
            plugin_opts.insert(Value::from("password"), Value::from(password.as_str()));
            if let Some(version) = options
                .get("version")
                .and_then(|value| value.parse::<u16>().ok())
            {
                plugin_opts.insert(Value::from("version"), Value::from(version));
            }
            proxy.insert(Value::from("plugin-opts"), Value::Mapping(plugin_opts));
        }
        _ => return None,
    }
    Some(())
}

/// ssr://base64(host:port:protocol:method:obfs:base64(password)/?params).
fn parse_ssr(rest: &str) -> Option<Value> {
    let (body, fragment_name) = split_fragment(rest);
    let decoded = decode_b64_text(body)?;
    let (main, query) = split_query(&decoded);
    let main = main.trim_end_matches('/');
    let mut fields: Vec<&str> = main.rsplitn(6, ':').collect();
    fields.reverse();
    if fields.len() != 6 {
        return None;
    }
    let host = fields[0]
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']');
    let port = fields[1].trim().parse::<u16>().ok()?;
    let protocol = fields[2].trim();
    let method = fields[3].trim();
    let obfs = fields[4].trim();
    let password = decode_b64_text(fields[5].trim())?;
    if host.is_empty() || protocol.is_empty() || method.is_empty() || obfs.is_empty() {
        return None;
    }
    let params = parse_query(query);
    let decode_param = |key: &str| params.get(key).and_then(|value| decode_b64_text(value));
    let remarks = decode_param("remarks").unwrap_or_default();
    let name = if remarks.trim().is_empty() {
        fragment_name
    } else {
        remarks
    };
    let mut proxy = base_proxy("ssr", &name, host, port);
    proxy.insert(Value::from("cipher"), Value::from(method));
    proxy.insert(Value::from("password"), Value::from(password));
    proxy.insert(Value::from("protocol"), Value::from(protocol));
    proxy.insert(Value::from("obfs"), Value::from(obfs));
    if let Some(obfs_param) = decode_param("obfsparam").filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("obfs-param"), Value::from(obfs_param));
    }
    if let Some(protocol_param) = decode_param("protoparam").filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("protocol-param"), Value::from(protocol_param));
    }
    proxy.insert(Value::from("udp"), Value::Bool(true));
    Some(Value::Mapping(proxy))
}

/// vmess://base64(json) or the vmess://uuid@host:port?...#name variant.
fn parse_vmess(rest: &str) -> Option<Value> {
    parse_vmess_json(rest).or_else(|| parse_vmess_uri(rest))
}

fn parse_vmess_json(rest: &str) -> Option<Value> {
    let body = rest.split('#').next().unwrap_or(rest);
    let decoded = decode_b64_text(body)?;
    let json: serde_json::Value = serde_json::from_str(&decoded).ok()?;
    let server = json.get("add")?.as_str()?.to_string();
    let port = json_u16(json.get("port")?)?;
    let uuid = json.get("id")?.as_str()?.to_string();
    let name = json
        .get("ps")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut proxy = base_proxy("vmess", &name, &server, port);
    proxy.insert(Value::from("uuid"), Value::from(uuid));
    let alter_id = json.get("aid").and_then(json_u16).unwrap_or(0);
    proxy.insert(Value::from("alterId"), Value::from(alter_id));
    let cipher = json
        .get("scy")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or("auto");
    proxy.insert(Value::from("cipher"), Value::from(cipher));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    let params = canonical_params(vmess_json_params(&json));
    apply_tls(&mut proxy, &params, "servername", true)?;
    apply_network(&mut proxy, &params)?;
    Some(Value::Mapping(proxy))
}

fn vmess_json_params(json: &serde_json::Value) -> Params {
    let mut params = Params::new();
    let text = |key: &str| {
        json.get(key)
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    if let Some(net) = text("net") {
        params.insert("type".to_string(), net);
    }
    if let Some(host) = text("host") {
        params.insert("host".to_string(), host);
    }
    if let Some(path) = text("path") {
        params.insert("path".to_string(), path);
    }
    if text("tls").as_deref() == Some("tls") {
        params.insert("security".to_string(), "tls".to_string());
    }
    if let Some(sni) = text("sni") {
        params.insert("sni".to_string(), sni);
    }
    if let Some(fp) = text("fp") {
        params.insert("fp".to_string(), fp);
    }
    if let Some(alpn) = text("alpn") {
        params.insert("alpn".to_string(), alpn);
    }
    for key in ["allowInsecure", "skip-cert-verify", "insecure"] {
        if let Some(value) = json.get(key) {
            let truthy = match value {
                serde_json::Value::Bool(flag) => *flag,
                serde_json::Value::Number(number) => number.as_u64() == Some(1),
                serde_json::Value::String(text) => is_truthy(text),
                _ => false,
            };
            if truthy {
                params.insert("insecure".to_string(), "1".to_string());
            }
        }
    }
    params
}

fn parse_vmess_uri(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (uuid, after) = body.split_once('@')?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let params = canonical_params(parse_query(query));
    let mut proxy = base_proxy("vmess", &name, &server, port);
    proxy.insert(Value::from("uuid"), Value::from(url_decode(uuid)?));
    proxy.insert(Value::from("alterId"), Value::from(0_u16));
    let cipher = param(&params, &["scy", "encryption", "cipher"])
        .filter(|value| !value.is_empty() && *value != "none")
        .unwrap_or("auto");
    proxy.insert(Value::from("cipher"), Value::from(cipher));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    apply_tls(&mut proxy, &params, "servername", true)?;
    apply_network(&mut proxy, &params)?;
    Some(Value::Mapping(proxy))
}

/// vless://uuid@host:port?type=...&security=tls|reality&sni=...&flow=...#name.
fn parse_vless(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (uuid, after) = body.split_once('@')?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let params = canonical_params(parse_query(query));
    if let Some(encryption) = params.get("encryption") {
        if !encryption.is_empty() && encryption != "none" {
            return None;
        }
    }
    let mut proxy = base_proxy("vless", &name, &server, port);
    proxy.insert(Value::from("uuid"), Value::from(url_decode(uuid)?));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    if let Some(flow) = params.get("flow").filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("flow"), Value::from(flow.as_str()));
    }
    apply_tls(&mut proxy, &params, "servername", true)?;
    apply_network(&mut proxy, &params)?;
    Some(Value::Mapping(proxy))
}

/// trojan://password@host:port?sni=...&type=...#name.
fn parse_trojan(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (password, after) = body.split_once('@')?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let mut params = canonical_params(parse_query(query));
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    let mut proxy = base_proxy("trojan", &name, &server, port);
    proxy.insert(Value::from("password"), Value::from(url_decode(password)?));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    apply_tls(&mut proxy, &params, "sni", true)?;
    apply_network(&mut proxy, &params)?;
    Some(Value::Mapping(proxy))
}

/// hysteria2://password@host:port?sni=...&obfs=salamander&obfs-password=...#name.
fn parse_hysteria2(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (user, after) = body.split_once('@')?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let mut params = canonical_params(parse_query(query));
    let password = url_decode(user)?;
    if password.is_empty() {
        return None;
    }
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    let mut proxy = base_proxy("hysteria2", &name, &server, port);
    proxy.insert(Value::from("password"), Value::from(password));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    apply_tls(&mut proxy, &params, "sni", false)?;
    if let Some(obfs) = params.get("obfs").filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("obfs"), Value::from(obfs.as_str()));
        if let Some(password) = params
            .get("obfs-password")
            .filter(|value| !value.is_empty())
        {
            proxy.insert(Value::from("obfs-password"), Value::from(password.as_str()));
        }
    }
    if let Some(pin) =
        param(&params, &["pinSHA256", "pin_sha256", "pinSsha256"]).filter(|value| !value.is_empty())
    {
        proxy.insert(Value::from("fingerprint"), Value::from(pin));
    }
    insert_rate(&mut proxy, &params, &["up", "upmbps"], "up");
    insert_rate(&mut proxy, &params, &["down", "downmbps"], "down");
    Some(Value::Mapping(proxy))
}

/// hysteria://host:port?protocol=udp&auth=...&peer=sni&insecure=1#name.
fn parse_hysteria(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (userinfo, after) = match body.split_once('@') {
        Some((user, after)) => (Some(user), after),
        None => (None, body),
    };
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let mut params = canonical_params(parse_query(query));
    let auth = params
        .get("auth")
        .filter(|value| !value.is_empty())
        .cloned()
        .or_else(|| {
            userinfo
                .and_then(url_decode)
                .filter(|value| !value.is_empty())
        });
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    let mut proxy = base_proxy("hysteria", &name, &server, port);
    if let Some(auth) = auth {
        proxy.insert(Value::from("auth-str"), Value::from(auth));
    }
    apply_tls(&mut proxy, &params, "sni", false)?;
    if let Some(protocol) = params.get("protocol").filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("protocol"), Value::from(protocol.as_str()));
    }
    if let Some(obfs) = params.get("obfs").filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("obfs"), Value::from(obfs.as_str()));
    }
    if truthy_param(&params, &["fastopen", "fast-open"]) {
        proxy.insert(Value::from("fast-open"), Value::Bool(true));
    }
    if let Some(pin) =
        param(&params, &["pinSHA256", "pin_sha256"]).filter(|value| !value.is_empty())
    {
        proxy.insert(Value::from("fingerprint"), Value::from(pin));
    }
    insert_rate(&mut proxy, &params, &["upmbps", "up"], "up");
    insert_rate(&mut proxy, &params, &["downmbps", "down"], "down");
    Some(Value::Mapping(proxy))
}

/// tuic://uuid:password@host:port?sni=...&alpn=...&congestion_control=...#name.
fn parse_tuic(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (userinfo, after) = body.split_once('@')?;
    let (uuid_raw, password_raw) = userinfo.split_once(':')?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let mut params = canonical_params(parse_query(query));
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    let mut proxy = base_proxy("tuic", &name, &server, port);
    proxy.insert(Value::from("uuid"), Value::from(url_decode(uuid_raw)?));
    proxy.insert(
        Value::from("password"),
        Value::from(url_decode(password_raw)?),
    );
    apply_tls(&mut proxy, &params, "sni", false)?;
    if let Some(controller) = param(&params, &["congestion_control", "congestion-controller"])
        .filter(|value| !value.is_empty())
    {
        proxy.insert(
            Value::from("congestion-controller"),
            Value::from(controller),
        );
    }
    if let Some(mode) =
        param(&params, &["udp_relay_mode", "udp-relay-mode"]).filter(|value| !value.is_empty())
    {
        proxy.insert(Value::from("udp-relay-mode"), Value::from(mode));
    }
    if truthy_param(&params, &["disable_sni", "disable-sni", "disableSni"]) {
        proxy.insert(Value::from("disable-sni"), Value::Bool(true));
    }
    Some(Value::Mapping(proxy))
}

/// wireguard://private-key@host:port?publickey=...&address=...&mtu=...#name.
fn parse_wireguard(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (userinfo, after) = match body.split_once('@') {
        Some((user, after)) => (Some(user), after),
        None => (None, body),
    };
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let params = canonical_params(parse_query(query));
    let private_key = match userinfo {
        Some(user) => url_decode(user)?,
        None => param(&params, &["privatekey", "private_key", "private-key"])?.to_string(),
    };
    if private_key.is_empty() {
        return None;
    }
    let public_key = param(
        &params,
        &["publickey", "public_key", "public-key", "peer_public_key"],
    )?
    .to_string();
    let addresses: Vec<String> = param(&params, &["address", "ip", "local_address"])?
        .split(',')
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect();
    let mtu = param(&params, &["mtu"]).and_then(|value| value.trim().parse::<u16>().ok());
    let reserved = match param(&params, &["reserved"]) {
        Some(value) => Some(parse_reserved(value)?),
        None => None,
    };
    let mut proxy = base_proxy("wireguard", &name, &server, port);
    proxy.insert(Value::from("private-key"), Value::from(private_key));
    let pre_shared = param(
        &params,
        &[
            "presharedkey",
            "preshared_key",
            "pre_shared_key",
            "pre-shared-key",
        ],
    );
    apply_wireguard(
        &mut proxy,
        &public_key,
        pre_shared,
        &addresses,
        mtu,
        reserved,
    )?;
    Some(Value::Mapping(proxy))
}

/// Fills the WireGuard fields shared by the URI and JSON converters.
pub(crate) fn apply_wireguard(
    proxy: &mut Mapping,
    public_key: &str,
    pre_shared_key: Option<&str>,
    addresses: &[String],
    mtu: Option<u16>,
    reserved: Option<Vec<u8>>,
) -> Option<()> {
    if public_key.is_empty() {
        return None;
    }
    proxy.insert(Value::from("public-key"), Value::from(public_key));
    if let Some(key) = pre_shared_key.filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("pre-shared-key"), Value::from(key));
    }
    let mut ipv4: Option<String> = None;
    let mut ipv6: Option<String> = None;
    for address in addresses {
        let plain = address.split('/').next().unwrap_or(address).trim();
        if plain.is_empty() {
            continue;
        }
        if plain.contains(':') {
            if ipv6.is_none() {
                ipv6 = Some(plain.to_string());
            }
        } else if ipv4.is_none() {
            ipv4 = Some(plain.to_string());
        }
    }
    if ipv4.is_none() && ipv6.is_none() {
        return None;
    }
    if let Some(ip) = ipv4 {
        proxy.insert(Value::from("ip"), Value::from(ip));
    }
    if let Some(ip) = ipv6 {
        proxy.insert(Value::from("ipv6"), Value::from(ip));
    }
    if let Some(mtu) = mtu {
        proxy.insert(Value::from("mtu"), Value::from(mtu));
    }
    if let Some(reserved) = reserved {
        let values = reserved
            .into_iter()
            .map(|byte| Value::from(u64::from(byte)))
            .collect();
        proxy.insert(Value::from("reserved"), Value::Sequence(values));
    }
    proxy.insert(Value::from("udp"), Value::Bool(true));
    Some(())
}

pub(crate) fn parse_reserved(value: &str) -> Option<Vec<u8>> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || c == ',' || c == ' ')
    {
        let numbers: Option<Vec<u8>> = trimmed
            .split([',', ' '])
            .filter(|part| !part.trim().is_empty())
            .map(|part| part.trim().parse::<u8>().ok())
            .collect();
        if let Some(numbers) = numbers {
            if numbers.len() == 3 {
                return Some(numbers);
            }
        }
    }
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = [STANDARD, URL_SAFE, URL_SAFE_NO_PAD]
        .into_iter()
        .find_map(|engine| engine.decode(compact.as_bytes()).ok())?;
    (bytes.len() == 3).then_some(bytes)
}

fn parse_socks(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (credentials, after) = split_credentials(body)?;
    let (host_port, _query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let mut proxy = base_proxy("socks5", &name, &server, port);
    if let Some((username, password)) = credentials {
        proxy.insert(Value::from("username"), Value::from(username));
        proxy.insert(Value::from("password"), Value::from(password));
    }
    proxy.insert(Value::from("udp"), Value::Bool(true));
    Some(Value::Mapping(proxy))
}

fn parse_http_proxy(rest: &str, tls: bool) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (credentials, after) = split_credentials(body)?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let params = canonical_params(parse_query(query));
    let mut proxy = base_proxy("http", &name, &server, port);
    if let Some((username, password)) = credentials {
        proxy.insert(Value::from("username"), Value::from(username));
        proxy.insert(Value::from("password"), Value::from(password));
    }
    if tls {
        proxy.insert(Value::from("tls"), Value::Bool(true));
        if truthy_param(&params, &["insecure"]) {
            proxy.insert(Value::from("skip-cert-verify"), Value::Bool(true));
        }
        if let Some(sni) = params.get("sni").filter(|value| !value.is_empty()) {
            proxy.insert(Value::from("sni"), Value::from(sni.as_str()));
        }
    }
    proxy.insert(Value::from("udp"), Value::Bool(true));
    Some(Value::Mapping(proxy))
}

fn split_credentials(body: &str) -> Option<(Option<(String, String)>, &str)> {
    match body.split_once('@') {
        Some((raw, after)) if !raw.is_empty() => {
            let credentials = parse_credentials(raw)?;
            Some((Some(credentials), after))
        }
        Some((_, after)) => Some((None, after)),
        None => Some((None, body)),
    }
}

fn parse_credentials(raw: &str) -> Option<(String, String)> {
    if let Some(decoded) = url_decode(raw) {
        if let Some((user, pass)) = decoded.split_once(':') {
            return Some((user.to_string(), pass.to_string()));
        }
    }
    let decoded = decode_b64_text(raw)?;
    let (user, pass) = decoded.split_once(':')?;
    Some((user.to_string(), pass.to_string()))
}

/// Canonicalises parameter names used by both URI and JSON converters.
pub(crate) fn canonical_params(mut params: Params) -> Params {
    if !params.contains_key("sni") {
        if let Some(peer) = params
            .get("peer")
            .cloned()
            .filter(|value| !value.is_empty())
        {
            params.insert("sni".to_string(), peer);
        }
    }
    for (target, sources) in [
        ("fp", &["fingerprint"][..]),
        ("pbk", &["publicKey", "public_key"][..]),
        ("sid", &["shortId", "short_id"][..]),
        ("serviceName", &["service_name"][..]),
    ] {
        if !params.contains_key(target) {
            if let Some(value) = sources.iter().find_map(|key| params.get(*key).cloned()) {
                params.insert(target.to_string(), value);
            }
        }
    }
    if ["allowInsecure", "allow_insecure", "insecure"]
        .iter()
        .any(|key| params.get(*key).is_some_and(|value| is_truthy(value)))
    {
        params.insert("insecure".to_string(), "1".to_string());
    }
    if let Some(security) = params.get("security").cloned() {
        params.insert("security".to_string(), security.to_ascii_lowercase());
    }
    if let Some(kind) = params.get("type").cloned() {
        params.insert("type".to_string(), kind.to_ascii_lowercase());
    }
    params
}

/// Applies TLS, REALITY, ALPN, fingerprint and skip-cert-verify options.
///
/// server_name_key is the field mihomo expects (servername for vmess and
/// vless, sni for trojan, hysteria and tuic). Returns None when REALITY is
/// requested without a public key, so the node is skipped instead of emitting a
/// proxy that cannot connect.
pub(crate) fn apply_tls(
    proxy: &mut Mapping,
    params: &Params,
    server_name_key: &str,
    allow_fingerprint: bool,
) -> Option<()> {
    let security = params.get("security").map(String::as_str).unwrap_or("");
    let is_tls = matches!(security, "tls" | "reality");
    if is_tls {
        proxy.insert(Value::from("tls"), Value::Bool(true));
        if let Some(sni) = params.get("sni").filter(|value| !value.is_empty()) {
            proxy.insert(Value::from(server_name_key), Value::from(sni.as_str()));
        }
        if truthy_param(params, &["insecure"]) {
            proxy.insert(Value::from("skip-cert-verify"), Value::Bool(true));
        }
        if let Some(alpn) = params.get("alpn").filter(|value| !value.is_empty()) {
            let list: Vec<Value> = alpn
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(Value::from)
                .collect();
            if !list.is_empty() {
                proxy.insert(Value::from("alpn"), Value::Sequence(list));
            }
        }
    }
    if allow_fingerprint {
        if let Some(fp) = params.get("fp").filter(|value| !value.is_empty()) {
            proxy.insert(Value::from("client-fingerprint"), Value::from(fp.as_str()));
        } else if security == "reality" {
            proxy.insert(Value::from("client-fingerprint"), Value::from("chrome"));
        }
    }
    if security == "reality" {
        let public_key = params.get("pbk").filter(|value| !value.is_empty())?;
        let mut opts = Mapping::new();
        opts.insert(Value::from("public-key"), Value::from(public_key.as_str()));
        if let Some(sid) = params.get("sid") {
            opts.insert(Value::from("short-id"), Value::from(sid.as_str()));
        }
        proxy.insert(Value::from("reality-opts"), Value::Mapping(opts));
    }
    Some(())
}

/// Maps the transport parameters to mihomo network and its options.
/// Returns None for transports this converter does not map, so the node is
/// skipped instead of producing a broken proxy.
pub(crate) fn apply_network(proxy: &mut Mapping, params: &Params) -> Option<()> {
    let kind = params
        .get("type")
        .map(String::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    match kind.as_str() {
        "" | "tcp" | "raw" => {}
        "ws" => {
            proxy.insert(Value::from("network"), Value::from("ws"));
            let mut opts = Mapping::new();
            apply_ws_fields(&mut opts, params);
            if !opts.is_empty() {
                proxy.insert(Value::from("ws-opts"), Value::Mapping(opts));
            }
        }
        "httpupgrade" => {
            proxy.insert(Value::from("network"), Value::from("ws"));
            let mut opts = Mapping::new();
            apply_ws_fields(&mut opts, params);
            opts.insert(Value::from("v2ray-http-upgrade"), Value::Bool(true));
            proxy.insert(Value::from("ws-opts"), Value::Mapping(opts));
        }
        "grpc" => {
            proxy.insert(Value::from("network"), Value::from("grpc"));
            if let Some(service) =
                param(params, &["serviceName", "path"]).filter(|value| !value.is_empty())
            {
                let mut opts = Mapping::new();
                opts.insert(Value::from("grpc-service-name"), Value::from(service));
                proxy.insert(Value::from("grpc-opts"), Value::Mapping(opts));
            }
        }
        "h2" => {
            proxy.insert(Value::from("network"), Value::from("h2"));
            let mut opts = Mapping::new();
            if let Some(path) = params.get("path").filter(|value| !value.is_empty()) {
                opts.insert(Value::from("path"), Value::from(path.as_str()));
            }
            if let Some(host) = params.get("host").filter(|value| !value.is_empty()) {
                let hosts = host_list(host);
                if !hosts.is_empty() {
                    opts.insert(Value::from("host"), Value::Sequence(hosts));
                }
            }
            if !opts.is_empty() {
                proxy.insert(Value::from("h2-opts"), Value::Mapping(opts));
            }
        }
        "http" => {
            proxy.insert(Value::from("network"), Value::from("http"));
            let mut opts = Mapping::new();
            if let Some(path) = params.get("path").filter(|value| !value.is_empty()) {
                opts.insert(
                    Value::from("path"),
                    Value::Sequence(vec![Value::from(path.as_str())]),
                );
            }
            if let Some(host) = params.get("host").filter(|value| !value.is_empty()) {
                let mut headers = Mapping::new();
                headers.insert(Value::from("Host"), Value::Sequence(host_list(host)));
                opts.insert(Value::from("headers"), Value::Mapping(headers));
            }
            if !opts.is_empty() {
                proxy.insert(Value::from("http-opts"), Value::Mapping(opts));
            }
        }
        "xhttp" | "splithttp" => {
            proxy.insert(Value::from("network"), Value::from("xhttp"));
            let mut opts = Mapping::new();
            if let Some(path) = params.get("path").filter(|value| !value.is_empty()) {
                opts.insert(Value::from("path"), Value::from(path.as_str()));
            }
            if let Some(host) = params.get("host").filter(|value| !value.is_empty()) {
                opts.insert(Value::from("host"), Value::from(host.as_str()));
            }
            if let Some(mode) = params.get("mode").filter(|value| !value.is_empty()) {
                opts.insert(Value::from("mode"), Value::from(mode.as_str()));
            }
            if !opts.is_empty() {
                proxy.insert(Value::from("xhttp-opts"), Value::Mapping(opts));
            }
        }
        _ => return None,
    }
    Some(())
}

fn apply_ws_fields(opts: &mut Mapping, params: &Params) {
    if let Some(path) = params.get("path").filter(|value| !value.is_empty()) {
        opts.insert(Value::from("path"), Value::from(path.as_str()));
    }
    if let Some(host) = params.get("host").filter(|value| !value.is_empty()) {
        let mut headers = Mapping::new();
        headers.insert(Value::from("Host"), Value::from(host.as_str()));
        opts.insert(Value::from("headers"), Value::Mapping(headers));
    }
    if let Some(early_data) = params
        .get("ed")
        .and_then(|value| value.trim().parse::<u32>().ok())
    {
        opts.insert(
            Value::from("max-early-data"),
            Value::from(u64::from(early_data)),
        );
    }
    if let Some(header) = params.get("eh").filter(|value| !value.is_empty()) {
        opts.insert(
            Value::from("early-data-header-name"),
            Value::from(header.as_str()),
        );
    }
}

fn host_list(host: &str) -> Vec<Value> {
    host.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(Value::from)
        .collect()
}

fn insert_rate(proxy: &mut Mapping, params: &Params, keys: &[&str], target: &str) {
    if let Some(value) = param(params, keys)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        proxy.insert(Value::from(target), Value::from(normalize_rate(value)));
    }
}

fn normalize_rate(value: &str) -> String {
    let trimmed = value.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit() || c == '.') {
        format!("{trimmed} Mbps")
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn base_proxy(kind: &str, name: &str, server: &str, port: u16) -> Mapping {
    let mut proxy = Mapping::new();
    let display = if name.trim().is_empty() {
        format!("{kind}-{server}:{port}")
    } else {
        name.trim().to_string()
    };
    proxy.insert(Value::from("name"), Value::from(display));
    proxy.insert(Value::from("type"), Value::from(kind));
    proxy.insert(Value::from("server"), Value::from(server));
    proxy.insert(Value::from("port"), Value::from(port));
    proxy
}

fn param<'a>(params: &'a Params, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| params.get(*key).map(String::as_str))
}

fn truthy_param(params: &Params, keys: &[&str]) -> bool {
    param(params, keys).is_some_and(is_truthy)
}

fn is_truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Decodes userinfo that is either base64-encoded or percent-encoded plain
/// method:password text.
fn decode_userinfo(raw: &str) -> Option<String> {
    if let Some(decoded) = url_decode(raw) {
        if decoded.contains(':') {
            return Some(decoded);
        }
    }
    decode_b64_text(raw).filter(|decoded| decoded.contains(':'))
}

/// Splits off the #name fragment and percent-decodes it. A malformed name
/// falls back to the raw text instead of dropping the whole line.
fn split_fragment(rest: &str) -> (&str, String) {
    match rest.split_once('#') {
        Some((body, name)) => (body, url_decode(name).unwrap_or_else(|| name.to_string())),
        None => (rest, String::new()),
    }
}

fn split_query(rest: &str) -> (&str, &str) {
    match rest.split_once('?') {
        Some((host, query)) => (host, query),
        None => (rest, ""),
    }
}

fn split_host_port(text: &str) -> Option<(String, u16)> {
    let text = text.trim().trim_end_matches('/');
    let (host, port) = if let Some(stripped) = text.strip_prefix('[') {
        let (host, rest) = stripped.split_once(']')?;
        (host.to_string(), rest.strip_prefix(':')?)
    } else {
        let (host, port) = text.rsplit_once(':')?;
        (host.to_string(), port)
    };
    let port = port.parse::<u16>().ok()?;
    (!host.is_empty()).then_some((host, port))
}

fn parse_query(query: &str) -> Params {
    query
        .split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((key.to_string(), url_decode(value)?))
        })
        .collect()
}

fn json_u16(value: &serde_json::Value) -> Option<u16> {
    match value {
        serde_json::Value::Number(number) => number.as_u64().and_then(|n| u16::try_from(n).ok()),
        serde_json::Value::String(text) => text.trim().parse::<u16>().ok(),
        _ => None,
    }
}

pub(crate) fn decode_b64_text(text: &str) -> Option<String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    [STANDARD, URL_SAFE, URL_SAFE_NO_PAD]
        .into_iter()
        .find_map(|engine| engine.decode(compact.as_bytes()).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

/// Percent-decodes text. Returns None for malformed escapes. A plus sign is
/// kept literal because share-link fields such as keys and passwords use it.
pub(crate) fn url_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let hex = text.get(index + 1..index + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                index += 3;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_proxy(yaml: &str) -> Mapping {
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        value["proxies"][0].as_mapping().unwrap().clone()
    }

    #[test]
    fn converts_shadowsocks_with_base64_userinfo() {
        let userinfo = STANDARD.encode("aes-128-gcm:secret");
        let line = format!("ss://{userinfo}@example.com:8388#Node%20A");
        let result = convert_share_links(&line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("ss"));
        assert_eq!(proxy["name"], Value::from("Node A"));
        assert_eq!(proxy["server"], Value::from("example.com"));
        assert_eq!(proxy["port"], Value::from(8388));
        assert_eq!(proxy["cipher"], Value::from("aes-128-gcm"));
        assert_eq!(proxy["password"], Value::from("secret"));
    }

    #[test]
    fn converts_shadowsocks_in_fully_encoded_form() {
        let encoded = STANDARD.encode("aes-256-gcm:pw@1.2.3.4:443");
        let result = convert_share_links(&format!("ss://{encoded}#x")).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["server"], Value::from("1.2.3.4"));
        assert_eq!(proxy["password"], Value::from("pw"));
    }

    #[test]
    fn converts_shadowsocks_plain_userinfo_and_obfs_plugin() {
        let line = "ss://aes-256-gcm:sec%3Aret@example.com:8388/?plugin=obfs-local%3Bobfs%3Dhttp%3Bobfs-host%3Dexample.com#S";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["password"], Value::from("sec:ret"));
        assert_eq!(proxy["plugin"], Value::from("obfs"));
        assert_eq!(proxy["plugin-opts"]["mode"], Value::from("http"));
        assert_eq!(proxy["plugin-opts"]["host"], Value::from("example.com"));
    }

    #[test]
    fn converts_shadowsocks_v2ray_plugin() {
        let line = "ss://YWVzLTI1Ni1nY206c2VjcmV0@example.com:8388/?plugin=v2ray-plugin%3Btls%3Bhost%3Dcdn.example.com%3Bpath%3D%2Fws#S";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["plugin"], Value::from("v2ray-plugin"));
        assert_eq!(proxy["plugin-opts"]["tls"], Value::Bool(true));
        assert_eq!(proxy["plugin-opts"]["mode"], Value::from("websocket"));
        assert_eq!(proxy["plugin-opts"]["host"], Value::from("cdn.example.com"));
        assert_eq!(proxy["plugin-opts"]["path"], Value::from("/ws"));
    }

    #[test]
    fn skips_shadowsocks_with_an_unknown_plugin() {
        let line =
            "ss://YWVzLTI1Ni1nY206c2VjcmV0@example.com:8388/?plugin=unknown-plugin%3Bfoo%3Dbar#S";
        assert!(convert_share_links(line).is_err());
    }

    #[test]
    fn converts_ssr_link() {
        let password = STANDARD.encode("pw");
        let obfs_param = URL_SAFE_NO_PAD.encode("obfs.example.com");
        let proto_param = URL_SAFE_NO_PAD.encode("1:abc");
        let remarks = URL_SAFE_NO_PAD.encode("SSR Node");
        let raw = format!(
            "ssr.example.com:8388:auth_aes128_md5:aes-256-cfb:tls1.2_ticket_auth:{password}/?obfsparam={obfs_param}&protoparam={proto_param}&remarks={remarks}"
        );
        let line = format!("ssr://{}", URL_SAFE_NO_PAD.encode(raw));
        let result = convert_share_links(&line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("ssr"));
        assert_eq!(proxy["name"], Value::from("SSR Node"));
        assert_eq!(proxy["server"], Value::from("ssr.example.com"));
        assert_eq!(proxy["port"], Value::from(8388));
        assert_eq!(proxy["protocol"], Value::from("auth_aes128_md5"));
        assert_eq!(proxy["cipher"], Value::from("aes-256-cfb"));
        assert_eq!(proxy["obfs"], Value::from("tls1.2_ticket_auth"));
        assert_eq!(proxy["password"], Value::from("pw"));
        assert_eq!(proxy["protocol-param"], Value::from("1:abc"));
        assert_eq!(proxy["obfs-param"], Value::from("obfs.example.com"));
        assert_eq!(proxy["udp"], Value::Bool(true));
    }

    #[test]
    fn converts_trojan_with_sni_and_ws_transport() {
        let line = "trojan://pass%40word@t.example.com:443?sni=sni.example.com&type=ws&path=%2Fws&host=h.example.com#Trojan";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("trojan"));
        assert_eq!(proxy["password"], Value::from("pass@word"));
        assert_eq!(proxy["sni"], Value::from("sni.example.com"));
        assert_eq!(proxy["tls"], Value::Bool(true));
        assert_eq!(proxy["network"], Value::from("ws"));
        assert_eq!(proxy["ws-opts"]["path"], Value::from("/ws"));
    }

    #[test]
    fn keeps_a_literal_plus_in_credentials() {
        let result = convert_share_links("trojan://pa+ss@h.example.com:443#n").unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["password"], Value::from("pa+ss"));
    }

    #[test]
    fn converts_trojan_with_reality_and_alpn() {
        let line = "trojan://pw@t.example.com:443?security=reality&sni=sni.example.com&fp=chrome&pbk=pk&sid=ab&alpn=h2%2Chttp%2F1.1#T";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["tls"], Value::Bool(true));
        assert_eq!(proxy["reality-opts"]["public-key"], Value::from("pk"));
        assert_eq!(proxy["reality-opts"]["short-id"], Value::from("ab"));
        assert_eq!(proxy["client-fingerprint"], Value::from("chrome"));
        assert_eq!(proxy["alpn"][0], Value::from("h2"));
        assert_eq!(proxy["alpn"][1], Value::from("http/1.1"));
    }

    #[test]
    fn converts_vmess_json_payload() {
        let json = r#"{"v":"2","ps":"VM","add":"v.example.com","port":"443","id":"11111111-2222-3333-4444-555555555555","aid":"0","scy":"auto","net":"tcp","tls":"tls","sni":"v.example.com"}"#;
        let result = convert_share_links(&format!("vmess://{}", STANDARD.encode(json))).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("vmess"));
        assert_eq!(
            proxy["uuid"],
            Value::from("11111111-2222-3333-4444-555555555555")
        );
        assert_eq!(proxy["alterId"], Value::from(0));
        assert_eq!(proxy["tls"], Value::Bool(true));
        assert_eq!(proxy["servername"], Value::from("v.example.com"));
    }

    #[test]
    fn converts_vmess_json_with_httpupgrade_and_grpc_transports() {
        let upgrade = r#"{"ps":"U","add":"v.example.com","port":443,"id":"id-1","aid":0,"net":"httpupgrade","host":"h.example.com","path":"/up","tls":"tls"}"#;
        let result = convert_share_links(&format!("vmess://{}", STANDARD.encode(upgrade))).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["network"], Value::from("ws"));
        assert_eq!(proxy["ws-opts"]["v2ray-http-upgrade"], Value::Bool(true));
        assert_eq!(proxy["ws-opts"]["path"], Value::from("/up"));
        assert_eq!(
            proxy["ws-opts"]["headers"]["Host"],
            Value::from("h.example.com")
        );

        let grpc = r#"{"ps":"G","add":"v.example.com","port":443,"id":"id-2","aid":0,"net":"grpc","path":"svc","tls":"tls"}"#;
        let result = convert_share_links(&format!("vmess://{}", STANDARD.encode(grpc))).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["network"], Value::from("grpc"));
        assert_eq!(proxy["grpc-opts"]["grpc-service-name"], Value::from("svc"));
    }

    #[test]
    fn converts_vmess_uri_variant() {
        let line = "vmess://uuid-1@v.example.com:443?type=ws&security=tls&sni=v.example.com&path=%2Fws&host=h.example.com#VM";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("vmess"));
        assert_eq!(proxy["uuid"], Value::from("uuid-1"));
        assert_eq!(proxy["tls"], Value::Bool(true));
        assert_eq!(proxy["servername"], Value::from("v.example.com"));
        assert_eq!(proxy["network"], Value::from("ws"));
        assert_eq!(proxy["ws-opts"]["path"], Value::from("/ws"));
    }

    #[test]
    fn converts_vless_with_flow_and_tls() {
        let line = "vless://uuid-1@v.example.com:443?security=tls&sni=v.example.com&flow=xtls-rprx-vision&type=tcp#VL";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("vless"));
        assert_eq!(proxy["uuid"], Value::from("uuid-1"));
        assert_eq!(proxy["flow"], Value::from("xtls-rprx-vision"));
        assert_eq!(proxy["tls"], Value::Bool(true));
    }

    #[test]
    fn converts_vless_reality() {
        let line = "vless://uuid-1@v.example.com:443?security=reality&sni=example.com&fp=firefox&pbk=pubkey&sid=1234&flow=xtls-rprx-vision#R";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["tls"], Value::Bool(true));
        assert_eq!(proxy["servername"], Value::from("example.com"));
        assert_eq!(proxy["reality-opts"]["public-key"], Value::from("pubkey"));
        assert_eq!(proxy["reality-opts"]["short-id"], Value::from("1234"));
        assert_eq!(proxy["client-fingerprint"], Value::from("firefox"));
        assert_eq!(proxy["flow"], Value::from("xtls-rprx-vision"));
    }

    #[test]
    fn maps_xhttp_h2_and_http_transports() {
        let xhttp = "vless://u@v.example.com:443?security=tls&type=xhttp&path=%2Fx&host=x.example.com&mode=packet-up#X";
        let proxy = first_proxy(&convert_share_links(xhttp).unwrap().profile_yaml);
        assert_eq!(proxy["network"], Value::from("xhttp"));
        assert_eq!(proxy["xhttp-opts"]["path"], Value::from("/x"));
        assert_eq!(proxy["xhttp-opts"]["host"], Value::from("x.example.com"));
        assert_eq!(proxy["xhttp-opts"]["mode"], Value::from("packet-up"));

        let h2 = "vless://u@v.example.com:443?security=tls&type=h2&path=%2Fh&host=a.example.com%2Cb.example.com#H";
        let proxy = first_proxy(&convert_share_links(h2).unwrap().profile_yaml);
        assert_eq!(proxy["network"], Value::from("h2"));
        assert_eq!(proxy["h2-opts"]["path"], Value::from("/h"));
        assert_eq!(proxy["h2-opts"]["host"][0], Value::from("a.example.com"));
        assert_eq!(proxy["h2-opts"]["host"][1], Value::from("b.example.com"));

        let http = "vless://u@v.example.com:443?type=http&path=%2Fi&host=a.example.com#I";
        let proxy = first_proxy(&convert_share_links(http).unwrap().profile_yaml);
        assert_eq!(proxy["network"], Value::from("http"));
        assert_eq!(proxy["http-opts"]["path"][0], Value::from("/i"));
        assert_eq!(
            proxy["http-opts"]["headers"]["Host"][0],
            Value::from("a.example.com")
        );
    }

    #[test]
    fn maps_ws_early_data() {
        let line = "vless://u@v.example.com:443?security=tls&type=ws&path=%2Fws&host=h.example.com&ed=2048&eh=Sec-WebSocket-Protocol#W";
        let proxy = first_proxy(&convert_share_links(line).unwrap().profile_yaml);
        assert_eq!(proxy["ws-opts"]["max-early-data"].as_u64(), Some(2048));
        assert_eq!(
            proxy["ws-opts"]["early-data-header-name"],
            Value::from("Sec-WebSocket-Protocol")
        );
    }

    #[test]
    fn converts_hysteria2() {
        let line = "hysteria2://secret@h.example.com:443?sni=h.example.com&insecure=1&obfs=salamander&obfs-password=ob&alpn=h3&up=100&down=50#Hy2";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("hysteria2"));
        assert_eq!(proxy["password"], Value::from("secret"));
        assert_eq!(proxy["sni"], Value::from("h.example.com"));
        assert_eq!(proxy["tls"], Value::Bool(true));
        assert_eq!(proxy["skip-cert-verify"], Value::Bool(true));
        assert_eq!(proxy["obfs"], Value::from("salamander"));
        assert_eq!(proxy["obfs-password"], Value::from("ob"));
        assert_eq!(proxy["alpn"][0], Value::from("h3"));
        assert_eq!(proxy["up"], Value::from("100 Mbps"));
        assert_eq!(proxy["down"], Value::from("50 Mbps"));
    }

    #[test]
    fn converts_hysteria_v1() {
        let line = "hysteria://h.example.com:443?protocol=udp&auth=secret&peer=h.example.com&insecure=1&upmbps=100&downmbps=50&alpn=h3&fastopen=1#Hy";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("hysteria"));
        assert_eq!(proxy["auth-str"], Value::from("secret"));
        assert_eq!(proxy["sni"], Value::from("h.example.com"));
        assert_eq!(proxy["protocol"], Value::from("udp"));
        assert_eq!(proxy["skip-cert-verify"], Value::Bool(true));
        assert_eq!(proxy["fast-open"], Value::Bool(true));
        assert_eq!(proxy["up"], Value::from("100 Mbps"));
        assert_eq!(proxy["down"], Value::from("50 Mbps"));
    }

    #[test]
    fn converts_tuic() {
        let line = "tuic://uuid-1:secret@t.example.com:443?sni=t.example.com&alpn=h3&congestion_control=bbr&udp_relay_mode=native&allow_insecure=1#T";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("tuic"));
        assert_eq!(proxy["uuid"], Value::from("uuid-1"));
        assert_eq!(proxy["password"], Value::from("secret"));
        assert_eq!(proxy["sni"], Value::from("t.example.com"));
        assert_eq!(proxy["alpn"][0], Value::from("h3"));
        assert_eq!(proxy["congestion-controller"], Value::from("bbr"));
        assert_eq!(proxy["udp-relay-mode"], Value::from("native"));
        assert_eq!(proxy["skip-cert-verify"], Value::Bool(true));
    }

    #[test]
    fn skips_tuic_old_token_form() {
        assert!(convert_share_links("tuic://token-only@t.example.com:443#T").is_err());
    }

    #[test]
    fn converts_wireguard() {
        let private_key = STANDARD.encode("private-key-bytes");
        let public_key = STANDARD.encode("public-key-bytes");
        let line = format!(
            "wireguard://{private_key}@wg.example.com:51820?publickey={public_key}&address=10.0.0.2%2F32%2Cfd00%3A%3A2%2F128&mtu=1420&reserved=1,2,3&presharedkey=psk#WG"
        );
        let result = convert_share_links(&line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("wireguard"));
        assert_eq!(proxy["name"], Value::from("WG"));
        assert_eq!(proxy["server"], Value::from("wg.example.com"));
        assert_eq!(proxy["port"], Value::from(51820));
        assert_eq!(proxy["private-key"], Value::from(private_key.as_str()));
        assert_eq!(proxy["public-key"], Value::from(public_key.as_str()));
        assert_eq!(proxy["pre-shared-key"], Value::from("psk"));
        assert_eq!(proxy["ip"], Value::from("10.0.0.2"));
        assert_eq!(proxy["ipv6"], Value::from("fd00::2"));
        assert_eq!(proxy["mtu"], Value::from(1420));
        assert_eq!(proxy["reserved"][0], Value::from(1));
        assert_eq!(proxy["reserved"][1], Value::from(2));
        assert_eq!(proxy["reserved"][2], Value::from(3));
        assert_eq!(proxy["udp"], Value::Bool(true));
    }

    #[test]
    fn converts_socks_and_http_uris() {
        let socks = "socks5://user:pass@s.example.com:1080#S";
        let proxy = first_proxy(&convert_share_links(socks).unwrap().profile_yaml);
        assert_eq!(proxy["type"], Value::from("socks5"));
        assert_eq!(proxy["username"], Value::from("user"));
        assert_eq!(proxy["password"], Value::from("pass"));

        let encoded = STANDARD.encode("user:pass");
        let socks = format!("socks://{encoded}@s.example.com:1080#S2");
        let proxy = first_proxy(&convert_share_links(&socks).unwrap().profile_yaml);
        assert_eq!(proxy["username"], Value::from("user"));
        assert_eq!(proxy["password"], Value::from("pass"));

        let https = "https://u:p@h.example.com:8443#H";
        let proxy = first_proxy(&convert_share_links(https).unwrap().profile_yaml);
        assert_eq!(proxy["type"], Value::from("http"));
        assert_eq!(proxy["tls"], Value::Bool(true));
        assert_eq!(proxy["name"], Value::from("H"));
    }

    #[test]
    fn skips_unsupported_lines_and_keeps_the_rest() {
        let good = "trojan://p@a.example.com:443#ok";
        let body = format!(
            "vless://u@b:443?type=kcp#kcp-skip\n{good}\nvless://u@b:443?security=reality#reality-skip\nnot a link\n"
        );
        let result = convert_share_links(&body).unwrap();
        assert_eq!(result.converted, 1);
        assert_eq!(result.skipped, 3);
    }

    #[test]
    fn decodes_base64_wrapped_subscription_body() {
        let list = "trojan://p@a.example.com:443#one\ntrojan://p@b.example.com:443#two\n";
        let result = convert_share_links(&STANDARD.encode(list)).unwrap();
        assert_eq!(result.converted, 2);
    }

    #[test]
    fn rejects_text_without_any_supported_link() {
        assert!(convert_share_links("vless://u@h:443?type=kcp#only\nnot a link\n").is_err());
    }

    #[test]
    fn detects_share_link_bodies() {
        assert!(looks_like_share_links("trojan://p@a:443#n\n"));
        assert!(looks_like_share_links(
            &STANDARD.encode("vless://u@a:443#n\n")
        ));
        assert!(looks_like_share_links("hy2://p@a:443#n\n"));
        assert!(looks_like_share_links("socks5://u:p@a:1080#n\n"));
        assert!(looks_like_share_links("http://u:p@a:8080#n\n"));
        assert!(!looks_like_share_links("proxies:\n  - name: a\n"));
    }

    #[test]
    fn yaml_subscription_is_never_routed_to_share_link_conversion() {
        let yaml = "proxies:\n  - name: a\n    type: ss\n    server: h\n    port: 1\n    cipher: aes-128-gcm\n    password: p\n";
        assert!(!looks_like_share_links(yaml));
        assert!(!looks_like_share_links(&STANDARD.encode(yaml)));
    }
}
