//! Converts a universal subscription (a list of share links) into mihomo proxies.
//!
//! Supports `ss://`, `trojan://`, `vmess://` and `vless://`. Lines that cannot be
//! parsed or use an unsupported option are skipped and counted, so one bad line
//! does not discard the rest of the subscription.

use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use serde_yaml::{Mapping, Value};

/// Result of converting a share-link list.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareLinkConversion {
    /// Complete mihomo profile: a `proxies` list and nothing else.
    pub profile_yaml: String,
    /// Number of proxies produced.
    pub converted: usize,
    /// Number of non-empty lines that were skipped.
    pub skipped: usize,
}

/// Returns true when `text` looks like a share-link list rather than YAML.
pub fn looks_like_share_links(text: &str) -> bool {
    let candidate = decode_whole_body(text).unwrap_or_else(|| text.to_string());
    candidate
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .is_some_and(|line| SCHEMES.iter().any(|scheme| line.starts_with(scheme)))
}

const SCHEMES: [&str; 4] = ["ss://", "trojan://", "vmess://", "vless://"];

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
    if proxies.is_empty() {
        return Err("订阅中没有可识别的分享链接（支持 ss、trojan、vmess、vless）".to_string());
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
/// share links. Returns `None` for plain text.
fn decode_whole_body(text: &str) -> Option<String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() || compact.contains("://") {
        return None;
    }
    [STANDARD, URL_SAFE, URL_SAFE_NO_PAD]
        .into_iter()
        .find_map(|engine| engine.decode(compact.as_bytes()).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .filter(|decoded| decoded.contains("://"))
}

fn parse_line(line: &str) -> Option<Value> {
    if let Some(rest) = line.strip_prefix("ss://") {
        parse_shadowsocks(rest)
    } else if let Some(rest) = line.strip_prefix("trojan://") {
        parse_trojan(rest)
    } else if let Some(rest) = line.strip_prefix("vmess://") {
        parse_vmess(rest)
    } else if let Some(rest) = line.strip_prefix("vless://") {
        parse_vless(rest)
    } else {
        None
    }
}

/// `ss://base64(method:password)@host:port#name` or `ss://base64(method:password@host:port)#name`.
fn parse_shadowsocks(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (userinfo, host_port) = match body.split_once('@') {
        Some((user, hp)) => (decode_b64_text(user)?, hp.to_string()),
        None => {
            let decoded = decode_b64_text(body)?;
            let (user, hp) = decoded.rsplit_once('@')?;
            (user.to_string(), hp.to_string())
        }
    };
    if host_port.contains('?') {
        return None;
    }
    let (method, password) = userinfo.split_once(':')?;
    let (server, port) = split_host_port(&host_port)?;
    let mut proxy = base_proxy("ss", &name, &server, port);
    proxy.insert(Value::from("cipher"), Value::from(method));
    proxy.insert(Value::from("password"), Value::from(password));
    Some(Value::Mapping(proxy))
}

/// `trojan://password@host:port?sni=...&type=...#name`.
fn parse_trojan(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (password, after) = body.split_once('@')?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let params = parse_query(query);
    let mut proxy = base_proxy("trojan", &name, &server, port);
    proxy.insert(Value::from("password"), Value::from(url_decode(password)?));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    if let Some(sni) = params.get("sni").or_else(|| params.get("peer")) {
        proxy.insert(Value::from("sni"), Value::from(sni.as_str()));
    }
    apply_network(&mut proxy, &params)?;
    if params.get("allowInsecure").map(String::as_str) == Some("1") {
        proxy.insert(Value::from("skip-cert-verify"), Value::Bool(true));
    }
    Some(Value::Mapping(proxy))
}

/// `vmess://base64(json)` with the common v2rayN JSON fields.
fn parse_vmess(rest: &str) -> Option<Value> {
    let decoded = decode_b64_text(rest)?;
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
    let params = json_params(&json);
    apply_network(&mut proxy, &params)?;
    if params.get("tls").map(String::as_str) == Some("tls") {
        proxy.insert(Value::from("tls"), Value::Bool(true));
        if let Some(sni) = params.get("sni").filter(|value| !value.is_empty()) {
            proxy.insert(Value::from("servername"), Value::from(sni.as_str()));
        }
    }
    Some(Value::Mapping(proxy))
}

/// `vless://uuid@host:port?type=...&security=tls&sni=...&flow=...#name`.
fn parse_vless(rest: &str) -> Option<Value> {
    let (body, name) = split_fragment(rest);
    let (uuid, after) = body.split_once('@')?;
    let (host_port, query) = split_query(after);
    let (server, port) = split_host_port(host_port)?;
    let params = parse_query(query);
    // Reality and encryption options are not mapped; skip rather than emit a proxy
    // that would silently fail to connect.
    if params.get("security").map(String::as_str) == Some("reality")
        || params
            .get("encryption")
            .is_some_and(|value| value != "none")
    {
        return None;
    }
    let mut proxy = base_proxy("vless", &name, &server, port);
    proxy.insert(Value::from("uuid"), Value::from(uuid));
    proxy.insert(Value::from("udp"), Value::Bool(true));
    if let Some(flow) = params.get("flow").filter(|value| !value.is_empty()) {
        proxy.insert(Value::from("flow"), Value::from(flow.as_str()));
    }
    if params.get("security").map(String::as_str) == Some("tls") {
        proxy.insert(Value::from("tls"), Value::Bool(true));
        if let Some(sni) = params.get("sni").filter(|value| !value.is_empty()) {
            proxy.insert(Value::from("servername"), Value::from(sni.as_str()));
        }
    }
    apply_network(&mut proxy, &params)?;
    Some(Value::Mapping(proxy))
}

/// Maps `type=` to mihomo `network`. Returns `None` for transports this converter
/// does not map, so such a line is skipped instead of producing a broken proxy.
fn apply_network(
    proxy: &mut Mapping,
    params: &std::collections::HashMap<String, String>,
) -> Option<()> {
    match params.get("type").map(String::as_str).unwrap_or("tcp") {
        "tcp" | "" => {}
        "ws" => {
            proxy.insert(Value::from("network"), Value::from("ws"));
            let mut opts = Mapping::new();
            if let Some(path) = params.get("path") {
                opts.insert(Value::from("path"), Value::from(path.as_str()));
            }
            if let Some(host) = params.get("host") {
                let mut headers = Mapping::new();
                headers.insert(Value::from("Host"), Value::from(host.as_str()));
                opts.insert(Value::from("headers"), Value::Mapping(headers));
            }
            if !opts.is_empty() {
                proxy.insert(Value::from("ws-opts"), Value::Mapping(opts));
            }
        }
        "grpc" => {
            proxy.insert(Value::from("network"), Value::from("grpc"));
            if let Some(service) = params.get("serviceName") {
                let mut opts = Mapping::new();
                opts.insert(
                    Value::from("grpc-service-name"),
                    Value::from(service.as_str()),
                );
                proxy.insert(Value::from("grpc-opts"), Value::Mapping(opts));
            }
        }
        _ => return None,
    }
    Some(())
}

fn base_proxy(kind: &str, name: &str, server: &str, port: u16) -> Mapping {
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

/// Splits off the `#name` fragment and percent-decodes it. A malformed name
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

fn parse_query(query: &str) -> std::collections::HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((key.to_string(), url_decode(value)?))
        })
        .collect()
}

fn json_params(json: &serde_json::Value) -> std::collections::HashMap<String, String> {
    let mut params = std::collections::HashMap::new();
    for (vmess_key, mapped) in [
        ("net", "type"),
        ("host", "host"),
        ("path", "path"),
        ("tls", "tls"),
        ("sni", "sni"),
    ] {
        if let Some(value) = json.get(vmess_key).and_then(serde_json::Value::as_str) {
            params.insert(mapped.to_string(), value.to_string());
        }
    }
    params
}

fn json_u16(value: &serde_json::Value) -> Option<u16> {
    match value {
        serde_json::Value::Number(number) => number.as_u64().and_then(|n| u16::try_from(n).ok()),
        serde_json::Value::String(text) => text.trim().parse::<u16>().ok(),
        _ => None,
    }
}

fn decode_b64_text(text: &str) -> Option<String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    [STANDARD, URL_SAFE, URL_SAFE_NO_PAD]
        .into_iter()
        .find_map(|engine| engine.decode(compact.as_bytes()).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

/// Percent-decodes `text`. Returns `None` for malformed escapes.
fn url_decode(text: &str) -> Option<String> {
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
            b'+' => {
                out.push(b' ');
                index += 1;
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
    fn converts_trojan_with_sni_and_ws_transport() {
        let line = "trojan://pass%40word@t.example.com:443?sni=sni.example.com&type=ws&path=%2Fws&host=h.example.com#Trojan";
        let result = convert_share_links(line).unwrap();
        let proxy = first_proxy(&result.profile_yaml);
        assert_eq!(proxy["type"], Value::from("trojan"));
        assert_eq!(proxy["password"], Value::from("pass@word"));
        assert_eq!(proxy["sni"], Value::from("sni.example.com"));
        assert_eq!(proxy["network"], Value::from("ws"));
        assert_eq!(proxy["ws-opts"]["path"], Value::from("/ws"));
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
    fn skips_unsupported_lines_and_keeps_the_rest() {
        let good = "trojan://p@a.example.com:443#ok";
        let body = format!("hysteria2://x@h:1#skip\n{good}\nvless://u@b:443?security=reality#reality-skip\nnot a link\n");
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
        assert!(convert_share_links("hysteria2://x@h:1#only\n").is_err());
    }

    #[test]
    fn detects_share_link_bodies() {
        assert!(looks_like_share_links("trojan://p@a:443#n\n"));
        assert!(looks_like_share_links(
            &STANDARD.encode("vless://u@a:443#n\n")
        ));
        assert!(!looks_like_share_links("proxies:\n  - name: a\n"));
    }

    #[test]
    fn yaml_subscription_is_never_routed_to_share_link_conversion() {
        let yaml = "proxies:\n  - name: a\n    type: ss\n    server: h\n    port: 1\n    cipher: aes-128-gcm\n    password: p\n";
        assert!(!looks_like_share_links(yaml));
        assert!(!looks_like_share_links(&STANDARD.encode(yaml)));
    }
}
