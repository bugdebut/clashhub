//! Converts JSON subscription formats into a mihomo profile.
//!
//! Supported roots: Clash JSON (proxies / proxy-providers), SIP008 (servers),
//! sing-box outbounds, v2ray outbounds and arrays of share links or proxy
//! objects.

use serde_json::{Map, Value as JsonValue};
use serde_yaml::{Mapping, Value as YamlValue};

use super::share_links::{
    apply_network, apply_ss_plugin, apply_tls, apply_wireguard, base_proxy, canonical_params,
    parse_reserved, parse_share_link_line, profile_from_proxies, Params,
};

const EMPTY_JSON_ERROR: &str = "订阅 JSON 中没有可识别的节点（支持 Clash proxies、SIP008 servers、sing-box outbounds、v2ray outbounds）";

/// Result of converting a JSON subscription.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonConversion {
    /// Complete mihomo profile YAML.
    pub profile_yaml: String,
    /// Number of entries that were skipped.
    pub skipped: usize,
}

/// Converts a parsed JSON document into a mihomo profile.
pub fn convert_json_value(value: &JsonValue) -> Result<JsonConversion, String> {
    match value {
        JsonValue::Object(map) => convert_object(map),
        JsonValue::Array(items) => convert_array(items),
        _ => Err(EMPTY_JSON_ERROR.to_string()),
    }
}

enum Outcome {
    Proxy(YamlValue),
    Ignored,
    Skipped,
}

fn convert_object(map: &Map<String, JsonValue>) -> Result<JsonConversion, String> {
    if map.contains_key("proxies") || map.contains_key("proxy-providers") {
        return convert_clash(map);
    }
    if let Some(servers) = map.get("servers").and_then(JsonValue::as_array) {
        return convert_sip008(servers);
    }
    if let Some(outbounds) = map.get("outbounds").and_then(JsonValue::as_array) {
        return convert_outbounds(outbounds);
    }
    Err(EMPTY_JSON_ERROR.to_string())
}

fn convert_clash(map: &Map<String, JsonValue>) -> Result<JsonConversion, String> {
    let has_proxies = map
        .get("proxies")
        .and_then(JsonValue::as_array)
        .is_some_and(|items| !items.is_empty());
    let has_providers = map
        .get("proxy-providers")
        .and_then(JsonValue::as_object)
        .is_some_and(|providers| !providers.is_empty());
    if !has_proxies && !has_providers {
        return Err(EMPTY_JSON_ERROR.to_string());
    }
    let value: YamlValue =
        serde_yaml::to_value(map).map_err(|error| format!("转换订阅 JSON 失败：{error}"))?;
    let profile_yaml =
        serde_yaml::to_string(&value).map_err(|error| format!("生成订阅配置失败：{error}"))?;
    Ok(JsonConversion {
        profile_yaml,
        skipped: 0,
    })
}

fn conversion_from_proxies(
    proxies: Vec<YamlValue>,
    skipped: usize,
) -> Result<JsonConversion, String> {
    let conversion = profile_from_proxies(proxies, skipped, EMPTY_JSON_ERROR)?;
    Ok(JsonConversion {
        profile_yaml: conversion.profile_yaml,
        skipped: conversion.skipped,
    })
}

fn convert_sip008(servers: &[JsonValue]) -> Result<JsonConversion, String> {
    let mut proxies = Vec::new();
    let mut skipped = 0usize;
    for server in servers {
        match sip008_server(server) {
            Some(proxy) => proxies.push(proxy),
            None => skipped += 1,
        }
    }
    conversion_from_proxies(proxies, skipped)
}

fn sip008_server(server: &JsonValue) -> Option<YamlValue> {
    let host = server.get("server")?.as_str()?.trim();
    if host.is_empty() {
        return None;
    }
    let port = json_u16(server.get("server_port")?)?;
    let method = server.get("method")?.as_str()?;
    let password = server
        .get("password")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let name = server
        .get("remarks")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let mut proxy = base_proxy("ss", name, host, port);
    set_text(&mut proxy, "cipher", method);
    set_text(&mut proxy, "password", password);
    set_bool(&mut proxy, "udp", true);
    if let Some(plugin) = server
        .get("plugin")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        let opts = server
            .get("plugin_opts")
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        apply_ss_plugin(&mut proxy, plugin, opts)?;
    } else if server
        .get("plugin_opts")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.is_empty())
    {
        return None;
    }
    Some(YamlValue::Mapping(proxy))
}

fn convert_outbounds(outbounds: &[JsonValue]) -> Result<JsonConversion, String> {
    let mut proxies = Vec::new();
    let mut skipped = 0usize;
    for outbound in outbounds {
        let outcome = if outbound
            .get("protocol")
            .and_then(JsonValue::as_str)
            .is_some()
        {
            v2ray_outbound(outbound)
        } else if outbound.get("type").and_then(JsonValue::as_str).is_some() {
            sing_box_outbound(outbound)
        } else {
            Outcome::Skipped
        };
        match outcome {
            Outcome::Proxy(proxy) => proxies.push(proxy),
            Outcome::Ignored => {}
            Outcome::Skipped => skipped += 1,
        }
    }
    conversion_from_proxies(proxies, skipped)
}

fn convert_array(items: &[JsonValue]) -> Result<JsonConversion, String> {
    if items.is_empty() {
        return Err(EMPTY_JSON_ERROR.to_string());
    }
    if items.iter().all(JsonValue::is_string) {
        let mut proxies = Vec::new();
        let mut skipped = 0usize;
        for item in items {
            let line = item.as_str().unwrap_or_default().trim();
            match parse_share_link_line(line) {
                Some(proxy) => proxies.push(proxy),
                None => skipped += 1,
            }
        }
        return conversion_from_proxies(proxies, skipped);
    }
    if items.iter().all(JsonValue::is_object) {
        let mut proxies = Vec::new();
        let mut skipped = 0usize;
        for item in items {
            if is_proxy_object(item) {
                match serde_yaml::to_value(item) {
                    Ok(value) => proxies.push(value),
                    Err(_) => skipped += 1,
                }
            } else {
                skipped += 1;
            }
        }
        return conversion_from_proxies(proxies, skipped);
    }
    Err(EMPTY_JSON_ERROR.to_string())
}

fn is_proxy_object(item: &JsonValue) -> bool {
    let Some(map) = item.as_object() else {
        return false;
    };
    let name = map
        .get("name")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.trim().is_empty());
    let kind = map
        .get("type")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.trim().is_empty());
    let server = map
        .get("server")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.trim().is_empty());
    name && kind && server && map.contains_key("port")
}

fn set_text(proxy: &mut Mapping, key: &str, value: &str) {
    proxy.insert(YamlValue::from(key), YamlValue::from(value));
}

fn set_uint(proxy: &mut Mapping, key: &str, value: u64) {
    proxy.insert(YamlValue::from(key), YamlValue::from(value));
}

fn set_bool(proxy: &mut Mapping, key: &str, value: bool) {
    proxy.insert(YamlValue::from(key), YamlValue::Bool(value));
}

fn json_u64(value: &JsonValue) -> Option<u64> {
    match value {
        JsonValue::Number(number) => number.as_u64(),
        JsonValue::String(text) => text.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn json_u16(value: &JsonValue) -> Option<u16> {
    json_u64(value).and_then(|value| u16::try_from(value).ok())
}

fn json_host(value: &JsonValue) -> Option<String> {
    match value {
        JsonValue::String(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
        JsonValue::Array(items) => {
            let hosts: Vec<String> = items
                .iter()
                .filter_map(JsonValue::as_str)
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect();
            if hosts.is_empty() {
                None
            } else {
                Some(hosts.join(","))
            }
        }
        _ => None,
    }
}

fn json_string_list(value: Option<&JsonValue>) -> Option<String> {
    let items: Vec<String> = match value? {
        JsonValue::Array(list) => list
            .iter()
            .filter_map(JsonValue::as_str)
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        JsonValue::String(text) => text
            .split(',')
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        _ => return None,
    };
    if items.is_empty() {
        None
    } else {
        Some(items.join(","))
    }
}

fn json_addresses(value: Option<&JsonValue>) -> Option<Vec<String>> {
    let addresses: Vec<String> = match value? {
        JsonValue::String(text) => text
            .split(',')
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        JsonValue::Array(items) => items
            .iter()
            .filter_map(JsonValue::as_str)
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        _ => return None,
    };
    if addresses.is_empty() {
        None
    } else {
        Some(addresses)
    }
}

fn json_reserved(value: &JsonValue) -> Option<Vec<u8>> {
    match value {
        JsonValue::Array(items) => {
            let bytes: Option<Vec<u8>> = items
                .iter()
                .map(|item| json_u64(item).and_then(|number| u8::try_from(number).ok()))
                .collect();
            bytes.filter(|bytes| bytes.len() == 3)
        }
        JsonValue::String(text) => parse_reserved(text),
        _ => None,
    }
}

fn json_rate(value: Option<&JsonValue>) -> Option<String> {
    let text = match value? {
        JsonValue::Number(number) => number.to_string(),
        JsonValue::String(text) => text.trim().to_string(),
        _ => return None,
    };
    if text.is_empty() {
        return None;
    }
    if text.chars().all(|c| c.is_ascii_digit() || c == '.') {
        Some(format!("{text} Mbps"))
    } else {
        Some(text)
    }
}

fn header_host(headers: Option<&JsonValue>) -> Option<String> {
    let headers = headers?.as_object()?;
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("host"))
        .and_then(|(_, value)| json_host(value))
}

fn copy_if_text(params: &mut Params, key: &str, value: Option<&JsonValue>) {
    if let Some(text) = value
        .and_then(JsonValue::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        params.insert(key.to_string(), text.to_string());
    }
}

fn sing_box_outbound(outbound: &JsonValue) -> Outcome {
    let Some(kind) = outbound.get("type").and_then(JsonValue::as_str) else {
        return Outcome::Skipped;
    };
    let kind = kind.to_ascii_lowercase();
    if matches!(
        kind.as_str(),
        "direct" | "block" | "dns" | "selector" | "urltest" | "loadbalance"
    ) {
        return Outcome::Ignored;
    }
    let peer = outbound
        .get("peers")
        .and_then(JsonValue::as_array)
        .and_then(|peers| peers.first());
    let server = outbound
        .get("server")
        .and_then(JsonValue::as_str)
        .or_else(|| {
            peer.and_then(|peer| peer.get("address"))
                .and_then(JsonValue::as_str)
        });
    let Some(server) = server else {
        return Outcome::Skipped;
    };
    let port = outbound
        .get("server_port")
        .and_then(json_u16)
        .or_else(|| peer.and_then(|peer| peer.get("port")).and_then(json_u16));
    let Some(port) = port else {
        return Outcome::Skipped;
    };
    let tag = outbound
        .get("tag")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let tls = outbound.get("tls");
    let transport = outbound.get("transport");
    let built = match kind.as_str() {
        "shadowsocks" => sing_box_shadowsocks(outbound, tag, server, port),
        "vmess" => sing_box_vmess(outbound, tag, server, port, tls, transport),
        "vless" => sing_box_vless(outbound, tag, server, port, tls, transport),
        "trojan" => sing_box_trojan(outbound, tag, server, port, tls, transport),
        "hysteria" => sing_box_hysteria(outbound, tag, server, port, tls),
        "hysteria2" => sing_box_hysteria2(outbound, tag, server, port, tls),
        "tuic" => sing_box_tuic(outbound, tag, server, port, tls),
        "wireguard" => sing_box_wireguard(outbound, tag, server, port),
        "socks" => sing_box_socks(outbound, tag, server, port),
        "http" => sing_box_http(outbound, tag, server, port, tls),
        _ => None,
    };
    match built {
        Some(proxy) => Outcome::Proxy(YamlValue::Mapping(proxy)),
        None => Outcome::Skipped,
    }
}

fn sing_box_params(tls: Option<&JsonValue>, transport: Option<&JsonValue>) -> Option<Params> {
    let mut params = Params::new();
    if let Some(tls) = tls.filter(|tls| {
        tls.get("enabled")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false)
    }) {
        params.insert("security".to_string(), "tls".to_string());
        if let Some(sni) = tls
            .get("server_name")
            .and_then(JsonValue::as_str)
            .filter(|value| !value.is_empty())
        {
            params.insert("sni".to_string(), sni.to_string());
        }
        if tls
            .get("insecure")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false)
        {
            params.insert("insecure".to_string(), "1".to_string());
        }
        if let Some(alpn) = json_string_list(tls.get("alpn")) {
            params.insert("alpn".to_string(), alpn);
        }
        if let Some(fingerprint) = tls
            .pointer("/utls/fingerprint")
            .and_then(JsonValue::as_str)
            .filter(|value| !value.is_empty())
        {
            params.insert("fp".to_string(), fingerprint.to_string());
        }
        if let Some(reality) = tls.get("reality").filter(|reality| {
            reality
                .get("enabled")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false)
        }) {
            params.insert("security".to_string(), "reality".to_string());
            if let Some(public_key) = reality.get("public_key").and_then(JsonValue::as_str) {
                params.insert("pbk".to_string(), public_key.to_string());
            }
            if let Some(short_id) = reality.get("short_id").and_then(JsonValue::as_str) {
                params.insert("sid".to_string(), short_id.to_string());
            }
        }
    }
    if let Some(transport) = transport {
        let kind = transport
            .get("type")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        match kind.as_str() {
            "" | "tcp" => {}
            "ws" => {
                params.insert("type".to_string(), "ws".to_string());
                copy_if_text(&mut params, "path", transport.get("path"));
                if let Some(host) = header_host(transport.get("headers")).or_else(|| {
                    transport
                        .get("host")
                        .and_then(JsonValue::as_str)
                        .map(str::to_string)
                }) {
                    params.insert("host".to_string(), host);
                }
                if let Some(early) = transport.get("max_early_data").and_then(json_u64) {
                    params.insert("ed".to_string(), early.to_string());
                }
                copy_if_text(&mut params, "eh", transport.get("early_data_header_name"));
            }
            "httpupgrade" => {
                params.insert("type".to_string(), "httpupgrade".to_string());
                copy_if_text(&mut params, "path", transport.get("path"));
                if let Some(host) = transport
                    .get("host")
                    .and_then(JsonValue::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
                    .or_else(|| header_host(transport.get("headers")))
                {
                    params.insert("host".to_string(), host.to_string());
                }
            }
            "grpc" => {
                params.insert("type".to_string(), "grpc".to_string());
                copy_if_text(&mut params, "serviceName", transport.get("service_name"));
            }
            "http" => {
                let tls_on = matches!(
                    params.get("security").map(String::as_str),
                    Some("tls") | Some("reality")
                );
                params.insert(
                    "type".to_string(),
                    if tls_on { "h2" } else { "http" }.to_string(),
                );
                copy_if_text(&mut params, "path", transport.get("path"));
                if let Some(host) = transport.get("host").and_then(json_host) {
                    params.insert("host".to_string(), host);
                }
            }
            "quic" | "kcp" => return None,
            _ => return None,
        }
    }
    Some(canonical_params(params))
}

fn sing_box_vmess(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
    tls: Option<&JsonValue>,
    transport: Option<&JsonValue>,
) -> Option<Mapping> {
    let uuid = outbound.get("uuid")?.as_str()?;
    let mut proxy = base_proxy("vmess", tag, server, port);
    set_text(&mut proxy, "uuid", uuid);
    let alter_id = outbound.get("alter_id").and_then(json_u16).unwrap_or(0);
    set_uint(&mut proxy, "alterId", u64::from(alter_id));
    let cipher = outbound
        .get("security")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or("auto");
    set_text(&mut proxy, "cipher", cipher);
    set_bool(&mut proxy, "udp", true);
    let params = sing_box_params(tls, transport)?;
    apply_tls(&mut proxy, &params, "servername", true)?;
    apply_network(&mut proxy, &params)?;
    Some(proxy)
}

fn sing_box_vless(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
    tls: Option<&JsonValue>,
    transport: Option<&JsonValue>,
) -> Option<Mapping> {
    let uuid = outbound.get("uuid")?.as_str()?;
    if let Some(encryption) = outbound.get("encryption").and_then(JsonValue::as_str) {
        if !encryption.is_empty() && encryption != "none" {
            return None;
        }
    }
    let mut proxy = base_proxy("vless", tag, server, port);
    set_text(&mut proxy, "uuid", uuid);
    set_bool(&mut proxy, "udp", true);
    if let Some(flow) = outbound
        .get("flow")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(&mut proxy, "flow", flow);
    }
    let params = sing_box_params(tls, transport)?;
    apply_tls(&mut proxy, &params, "servername", true)?;
    apply_network(&mut proxy, &params)?;
    Some(proxy)
}

fn sing_box_trojan(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
    tls: Option<&JsonValue>,
    transport: Option<&JsonValue>,
) -> Option<Mapping> {
    let password = outbound.get("password")?.as_str()?;
    let mut proxy = base_proxy("trojan", tag, server, port);
    set_text(&mut proxy, "password", password);
    set_bool(&mut proxy, "udp", true);
    let mut params = sing_box_params(tls, transport)?;
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    apply_tls(&mut proxy, &params, "sni", true)?;
    apply_network(&mut proxy, &params)?;
    Some(proxy)
}

fn sing_box_shadowsocks(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
) -> Option<Mapping> {
    let method = outbound.get("method")?.as_str()?;
    let password = outbound
        .get("password")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let mut proxy = base_proxy("ss", tag, server, port);
    set_text(&mut proxy, "cipher", method);
    set_text(&mut proxy, "password", password);
    set_bool(&mut proxy, "udp", true);
    if let Some(plugin) = outbound
        .get("plugin")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        let opts = outbound
            .get("plugin_opts")
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        apply_ss_plugin(&mut proxy, plugin, opts)?;
    } else if outbound
        .get("plugin_opts")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.is_empty())
    {
        return None;
    }
    Some(proxy)
}

fn sing_box_hysteria(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
    tls: Option<&JsonValue>,
) -> Option<Mapping> {
    let mut proxy = base_proxy("hysteria", tag, server, port);
    if let Some(auth) = outbound
        .get("auth_str")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            outbound
                .get("auth-str")
                .and_then(JsonValue::as_str)
                .filter(|value| !value.is_empty())
        })
    {
        set_text(&mut proxy, "auth-str", auth);
    }
    if let Some(up) = json_rate(outbound.get("up").or_else(|| outbound.get("up_mbps"))) {
        set_text(&mut proxy, "up", &up);
    }
    if let Some(down) = json_rate(outbound.get("down").or_else(|| outbound.get("down_mbps"))) {
        set_text(&mut proxy, "down", &down);
    }
    if let Some(obfs) = outbound
        .get("obfs")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(&mut proxy, "obfs", obfs);
    }
    let mut params = sing_box_params(tls, None)?;
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    apply_tls(&mut proxy, &params, "sni", false)?;
    Some(proxy)
}

fn sing_box_hysteria2(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
    tls: Option<&JsonValue>,
) -> Option<Mapping> {
    let mut proxy = base_proxy("hysteria2", tag, server, port);
    let password = outbound
        .get("password")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    set_text(&mut proxy, "password", password);
    set_bool(&mut proxy, "udp", true);
    if let Some(obfs) = outbound.get("obfs") {
        if let Some(kind) = obfs
            .get("type")
            .and_then(JsonValue::as_str)
            .filter(|value| !value.is_empty())
        {
            set_text(&mut proxy, "obfs", kind);
            if let Some(password) = obfs
                .get("password")
                .and_then(JsonValue::as_str)
                .filter(|value| !value.is_empty())
            {
                set_text(&mut proxy, "obfs-password", password);
            }
        }
    }
    if let Some(up) = json_rate(outbound.get("up").or_else(|| outbound.get("up_mbps"))) {
        set_text(&mut proxy, "up", &up);
    }
    if let Some(down) = json_rate(outbound.get("down").or_else(|| outbound.get("down_mbps"))) {
        set_text(&mut proxy, "down", &down);
    }
    let mut params = sing_box_params(tls, None)?;
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    apply_tls(&mut proxy, &params, "sni", false)?;
    Some(proxy)
}

fn sing_box_tuic(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
    tls: Option<&JsonValue>,
) -> Option<Mapping> {
    let uuid = outbound.get("uuid")?.as_str()?;
    let password = outbound.get("password")?.as_str()?;
    let mut proxy = base_proxy("tuic", tag, server, port);
    set_text(&mut proxy, "uuid", uuid);
    set_text(&mut proxy, "password", password);
    if let Some(controller) = outbound
        .get("congestion_control")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(&mut proxy, "congestion-controller", controller);
    }
    if let Some(mode) = outbound
        .get("udp_relay_mode")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(&mut proxy, "udp-relay-mode", mode);
    }
    if outbound
        .get("zero_rtt_handshake")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false)
    {
        set_bool(&mut proxy, "reduce-rtt", true);
    }
    let disable_sni = outbound
        .get("disable_sni")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false)
        || tls
            .and_then(|tls| tls.get("disable_sni"))
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
    if disable_sni {
        set_bool(&mut proxy, "disable-sni", true);
    }
    let mut params = sing_box_params(tls, None)?;
    params
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    apply_tls(&mut proxy, &params, "sni", false)?;
    Some(proxy)
}

fn sing_box_wireguard(outbound: &JsonValue, tag: &str, server: &str, port: u16) -> Option<Mapping> {
    let peer = outbound
        .get("peers")
        .and_then(JsonValue::as_array)
        .and_then(|peers| peers.first());
    let private_key = outbound.get("private_key")?.as_str()?;
    let public_key = outbound
        .get("peer_public_key")
        .and_then(JsonValue::as_str)
        .or_else(|| {
            peer.and_then(|peer| peer.get("public_key"))
                .and_then(JsonValue::as_str)
        })?;
    let pre_shared = outbound
        .get("pre_shared_key")
        .and_then(JsonValue::as_str)
        .or_else(|| {
            peer.and_then(|peer| peer.get("pre_shared_key"))
                .and_then(JsonValue::as_str)
        });
    let addresses = json_addresses(outbound.get("local_address"))?;
    let mtu = outbound.get("mtu").and_then(json_u16);
    let reserved = match outbound
        .get("reserved")
        .or_else(|| peer.and_then(|peer| peer.get("reserved")))
    {
        Some(value) => Some(json_reserved(value)?),
        None => None,
    };
    let mut proxy = base_proxy("wireguard", tag, server, port);
    set_text(&mut proxy, "private-key", private_key);
    apply_wireguard(
        &mut proxy, public_key, pre_shared, &addresses, mtu, reserved,
    )?;
    Some(proxy)
}

fn sing_box_socks(outbound: &JsonValue, tag: &str, server: &str, port: u16) -> Option<Mapping> {
    let version = outbound
        .get("version")
        .and_then(json_version)
        .unwrap_or_else(|| "5".to_string());
    if version != "5" && version != "5.0" {
        return None;
    }
    let mut proxy = base_proxy("socks5", tag, server, port);
    if let Some(username) = outbound
        .get("username")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(&mut proxy, "username", username);
        let password = outbound
            .get("password")
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        set_text(&mut proxy, "password", password);
    } else if outbound
        .get("password")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.is_empty())
    {
        return None;
    }
    set_bool(&mut proxy, "udp", true);
    Some(proxy)
}

fn sing_box_http(
    outbound: &JsonValue,
    tag: &str,
    server: &str,
    port: u16,
    tls: Option<&JsonValue>,
) -> Option<Mapping> {
    let mut proxy = base_proxy("http", tag, server, port);
    if let Some(username) = outbound
        .get("username")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(&mut proxy, "username", username);
        let password = outbound
            .get("password")
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        set_text(&mut proxy, "password", password);
    } else if outbound
        .get("password")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.is_empty())
    {
        return None;
    }
    let params = sing_box_params(tls, None)?;
    apply_tls(&mut proxy, &params, "sni", false)?;
    set_bool(&mut proxy, "udp", true);
    Some(proxy)
}

fn json_version(value: &JsonValue) -> Option<String> {
    match value {
        JsonValue::Number(number) => Some(number.to_string()),
        JsonValue::String(text) => Some(text.trim().to_string()),
        _ => None,
    }
}

fn v2ray_outbound(outbound: &JsonValue) -> Outcome {
    let Some(protocol) = outbound.get("protocol").and_then(JsonValue::as_str) else {
        return Outcome::Skipped;
    };
    let protocol = protocol.to_ascii_lowercase();
    if matches!(
        protocol.as_str(),
        "freedom" | "blackhole" | "dns" | "loopback"
    ) {
        return Outcome::Ignored;
    }
    let tag = outbound
        .get("tag")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let params = match v2ray_params(outbound.get("streamSettings")) {
        Some(params) => params,
        None => return Outcome::Skipped,
    };
    let settings = outbound.get("settings");
    let built = match protocol.as_str() {
        "vmess" => v2ray_vmess(settings, tag, &params),
        "vless" => v2ray_vless(settings, tag, &params),
        "shadowsocks" => v2ray_shadowsocks(settings, tag),
        "trojan" => v2ray_trojan(settings, tag, &params),
        "socks" => v2ray_socks(settings, tag, &params),
        "http" => v2ray_http(settings, tag, &params),
        _ => None,
    };
    match built {
        Some(proxy) => Outcome::Proxy(YamlValue::Mapping(proxy)),
        None => Outcome::Skipped,
    }
}

fn v2ray_params(stream: Option<&JsonValue>) -> Option<Params> {
    let mut params = Params::new();
    let Some(stream) = stream else {
        return Some(Params::new());
    };
    let security = stream
        .get("security")
        .and_then(JsonValue::as_str)
        .unwrap_or("none")
        .to_ascii_lowercase();
    match security.as_str() {
        "tls" => {
            params.insert("security".to_string(), "tls".to_string());
            if let Some(tls) = stream.get("tlsSettings") {
                if let Some(sni) = tls
                    .get("serverName")
                    .and_then(JsonValue::as_str)
                    .filter(|value| !value.is_empty())
                {
                    params.insert("sni".to_string(), sni.to_string());
                }
                if tls
                    .get("allowInsecure")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false)
                {
                    params.insert("insecure".to_string(), "1".to_string());
                }
                if let Some(alpn) = json_string_list(tls.get("alpn")) {
                    params.insert("alpn".to_string(), alpn);
                }
                if let Some(fp) = tls
                    .get("fingerprint")
                    .and_then(JsonValue::as_str)
                    .filter(|value| !value.is_empty())
                {
                    params.insert("fp".to_string(), fp.to_string());
                }
            }
        }
        "reality" => {
            params.insert("security".to_string(), "reality".to_string());
            if let Some(reality) = stream.get("realitySettings") {
                if let Some(sni) = reality
                    .get("serverName")
                    .and_then(JsonValue::as_str)
                    .filter(|value| !value.is_empty())
                {
                    params.insert("sni".to_string(), sni.to_string());
                }
                if let Some(public_key) = reality
                    .get("publicKey")
                    .and_then(JsonValue::as_str)
                    .filter(|value| !value.is_empty())
                {
                    params.insert("pbk".to_string(), public_key.to_string());
                }
                if let Some(short_id) = reality.get("shortId").and_then(JsonValue::as_str) {
                    params.insert("sid".to_string(), short_id.to_string());
                }
                if let Some(fp) = reality
                    .get("fingerprint")
                    .and_then(JsonValue::as_str)
                    .filter(|value| !value.is_empty())
                {
                    params.insert("fp".to_string(), fp.to_string());
                }
            }
        }
        _ => {}
    }
    let network = stream
        .get("network")
        .and_then(JsonValue::as_str)
        .unwrap_or("tcp")
        .to_ascii_lowercase();
    match network.as_str() {
        "" | "tcp" | "raw" => {}
        "ws" => {
            params.insert("type".to_string(), "ws".to_string());
            if let Some(ws) = stream.get("wsSettings") {
                copy_if_text(&mut params, "path", ws.get("path"));
                if let Some(host) = header_host(ws.get("headers")) {
                    params.insert("host".to_string(), host);
                }
                if let Some(early) = ws.get("maxEarlyData").and_then(json_u64) {
                    params.insert("ed".to_string(), early.to_string());
                }
                copy_if_text(&mut params, "eh", ws.get("earlyDataHeaderName"));
            }
        }
        "httpupgrade" => {
            params.insert("type".to_string(), "httpupgrade".to_string());
            if let Some(upgrade) = stream.get("httpupgradeSettings") {
                copy_if_text(&mut params, "path", upgrade.get("path"));
                if let Some(host) = upgrade
                    .get("host")
                    .and_then(JsonValue::as_str)
                    .filter(|value| !value.is_empty())
                {
                    params.insert("host".to_string(), host.to_string());
                }
            }
        }
        "grpc" => {
            params.insert("type".to_string(), "grpc".to_string());
            if let Some(grpc) = stream.get("grpcSettings") {
                copy_if_text(&mut params, "serviceName", grpc.get("serviceName"));
            }
        }
        "h2" => {
            params.insert("type".to_string(), "h2".to_string());
            if let Some(http) = stream.get("httpSettings") {
                copy_if_text(&mut params, "path", http.get("path"));
                if let Some(host) = http.get("host").and_then(json_host) {
                    params.insert("host".to_string(), host);
                }
            }
        }
        "http" => {
            params.insert("type".to_string(), "http".to_string());
            if let Some(http) = stream.get("httpSettings") {
                copy_if_text(&mut params, "path", http.get("path"));
                if let Some(host) = http.get("host").and_then(json_host) {
                    params.insert("host".to_string(), host);
                }
            }
        }
        "xhttp" | "splithttp" => {
            params.insert("type".to_string(), "xhttp".to_string());
            let settings = stream
                .get("xhttpSettings")
                .or_else(|| stream.get("splithttpSettings"));
            if let Some(xhttp) = settings {
                copy_if_text(&mut params, "path", xhttp.get("path"));
                copy_if_text(&mut params, "host", xhttp.get("host"));
                copy_if_text(&mut params, "mode", xhttp.get("mode"));
            }
        }
        "kcp" | "mkcp" | "quic" => return None,
        _ => return None,
    }
    Some(canonical_params(params))
}

fn v2ray_vnext(settings: Option<&JsonValue>) -> Option<(&str, u16, &JsonValue)> {
    let server = settings?.get("vnext")?.as_array()?.first()?;
    let address = server.get("address")?.as_str()?;
    let port = json_u16(server.get("port")?)?;
    let user = server.get("users")?.as_array()?.first()?;
    Some((address, port, user))
}

fn v2ray_server(settings: Option<&JsonValue>) -> Option<(&str, u16, &JsonValue)> {
    let server = settings?.get("servers")?.as_array()?.first()?;
    let address = server.get("address")?.as_str()?;
    let port = json_u16(server.get("port")?)?;
    Some((address, port, server))
}

fn v2ray_vmess(settings: Option<&JsonValue>, tag: &str, params: &Params) -> Option<Mapping> {
    let (address, port, user) = v2ray_vnext(settings)?;
    let uuid = user.get("id")?.as_str()?;
    let mut proxy = base_proxy("vmess", tag, address, port);
    set_text(&mut proxy, "uuid", uuid);
    let alter_id = user.get("alterId").and_then(json_u16).unwrap_or(0);
    set_uint(&mut proxy, "alterId", u64::from(alter_id));
    let cipher = user
        .get("security")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or("auto");
    set_text(&mut proxy, "cipher", cipher);
    set_bool(&mut proxy, "udp", true);
    apply_tls(&mut proxy, params, "servername", true)?;
    apply_network(&mut proxy, params)?;
    Some(proxy)
}

fn v2ray_vless(settings: Option<&JsonValue>, tag: &str, params: &Params) -> Option<Mapping> {
    let (address, port, user) = v2ray_vnext(settings)?;
    let uuid = user.get("id")?.as_str()?;
    if let Some(encryption) = user.get("encryption").and_then(JsonValue::as_str) {
        if !encryption.is_empty() && encryption != "none" {
            return None;
        }
    }
    let mut proxy = base_proxy("vless", tag, address, port);
    set_text(&mut proxy, "uuid", uuid);
    set_bool(&mut proxy, "udp", true);
    if let Some(flow) = user
        .get("flow")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(&mut proxy, "flow", flow);
    }
    apply_tls(&mut proxy, params, "servername", true)?;
    apply_network(&mut proxy, params)?;
    Some(proxy)
}

fn v2ray_shadowsocks(settings: Option<&JsonValue>, tag: &str) -> Option<Mapping> {
    let (address, port, server) = v2ray_server(settings)?;
    let method = server.get("method")?.as_str()?;
    let password = server
        .get("password")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let mut proxy = base_proxy("ss", tag, address, port);
    set_text(&mut proxy, "cipher", method);
    set_text(&mut proxy, "password", password);
    set_bool(&mut proxy, "udp", true);
    if let Some(plugin) = server
        .get("plugin")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        let opts = server
            .get("pluginOpts")
            .or_else(|| server.get("plugin_opts"))
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        apply_ss_plugin(&mut proxy, plugin, opts)?;
    }
    Some(proxy)
}

fn v2ray_trojan(settings: Option<&JsonValue>, tag: &str, params: &Params) -> Option<Mapping> {
    let (address, port, server) = v2ray_server(settings)?;
    let password = server.get("password")?.as_str()?;
    let mut proxy = base_proxy("trojan", tag, address, port);
    set_text(&mut proxy, "password", password);
    set_bool(&mut proxy, "udp", true);
    let mut effective = params.clone();
    effective
        .entry("security".to_string())
        .or_insert_with(|| "tls".to_string());
    apply_tls(&mut proxy, &effective, "sni", true)?;
    apply_network(&mut proxy, &effective)?;
    Some(proxy)
}

fn v2ray_user_credentials(server: &JsonValue, proxy: &mut Mapping) -> Option<()> {
    let Some(user) = server
        .get("users")
        .and_then(JsonValue::as_array)
        .and_then(|users| users.first())
    else {
        return Some(());
    };
    if let Some(name) = user
        .get("user")
        .and_then(JsonValue::as_str)
        .filter(|value| !value.is_empty())
    {
        set_text(proxy, "username", name);
        if let Some(pass) = user.get("pass").and_then(JsonValue::as_str) {
            set_text(proxy, "password", pass);
        }
    } else if user
        .get("pass")
        .and_then(JsonValue::as_str)
        .is_some_and(|value| !value.is_empty())
    {
        return None;
    }
    Some(())
}

fn v2ray_version_supported(server: &JsonValue) -> bool {
    match server.get("version").and_then(json_version) {
        Some(version) => version == "5" || version == "5.0",
        None => true,
    }
}

fn v2ray_socks(settings: Option<&JsonValue>, tag: &str, params: &Params) -> Option<Mapping> {
    let (address, port, server) = v2ray_server(settings)?;
    if !v2ray_version_supported(server) {
        return None;
    }
    let mut proxy = base_proxy("socks5", tag, address, port);
    v2ray_user_credentials(server, &mut proxy)?;
    set_bool(&mut proxy, "udp", true);
    apply_tls(&mut proxy, params, "sni", false)?;
    apply_network(&mut proxy, params)?;
    Some(proxy)
}

fn v2ray_http(settings: Option<&JsonValue>, tag: &str, params: &Params) -> Option<Mapping> {
    let (address, port, server) = v2ray_server(settings)?;
    let mut proxy = base_proxy("http", tag, address, port);
    v2ray_user_credentials(server, &mut proxy)?;
    set_bool(&mut proxy, "udp", true);
    apply_tls(&mut proxy, params, "sni", false)?;
    apply_network(&mut proxy, params)?;
    Some(proxy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(json: &str) -> (Vec<Mapping>, usize) {
        let value: JsonValue = serde_json::from_str(json).unwrap();
        let conversion = convert_json_value(&value).unwrap();
        let yaml: YamlValue = serde_yaml::from_str(&conversion.profile_yaml).unwrap();
        let proxies = yaml["proxies"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|item| item.as_mapping().unwrap().clone())
            .collect();
        (proxies, conversion.skipped)
    }

    fn named<'a>(proxies: &'a [Mapping], name: &str) -> &'a Mapping {
        proxies
            .iter()
            .find(|proxy| proxy["name"].as_str() == Some(name))
            .unwrap_or_else(|| panic!("missing proxy {name}"))
    }

    #[test]
    fn converts_sip008_servers() {
        let json = r#"{
            "version": 1,
            "servers": [
                {"id":"1","remarks":"SIP Node","server":"s.example.com","server_port":8388,"password":"p","method":"aes-256-gcm","plugin":"simple-obfs","plugin_opts":"obfs=http;obfs-host=o.example.com"},
                {"id":"2","remarks":"Bad","server":"","server_port":8388,"password":"p","method":"aes-256-gcm"}
            ]
        }"#;
        let (proxies, skipped) = convert(json);
        assert_eq!(proxies.len(), 1);
        assert_eq!(skipped, 1);
        let proxy = named(&proxies, "SIP Node");
        assert_eq!(proxy["type"], YamlValue::from("ss"));
        assert_eq!(proxy["server"], YamlValue::from("s.example.com"));
        assert_eq!(proxy["port"], YamlValue::from(8388));
        assert_eq!(proxy["cipher"], YamlValue::from("aes-256-gcm"));
        assert_eq!(proxy["password"], YamlValue::from("p"));
        assert_eq!(proxy["plugin"], YamlValue::from("obfs"));
        assert_eq!(proxy["plugin-opts"]["mode"], YamlValue::from("http"));
        assert_eq!(
            proxy["plugin-opts"]["host"],
            YamlValue::from("o.example.com")
        );
    }

    #[test]
    fn converts_sing_box_outbounds() {
        let json = r#"{
            "outbounds": [
                {"type":"vmess","tag":"VM","server":"v.example.com","server_port":443,"uuid":"u1","alter_id":0,"security":"auto",
                 "tls":{"enabled":true,"server_name":"sni.example.com","insecure":true,"alpn":["h2","http/1.1"],"utls":{"enabled":true,"fingerprint":"chrome"}},
                 "transport":{"type":"ws","path":"/ws","headers":{"Host":"cdn.example.com"},"max_early_data":2048,"early_data_header_name":"Sec-WebSocket-Protocol"}},
                {"type":"vless","tag":"VL","server":"v.example.com","server_port":443,"uuid":"u2","flow":"xtls-rprx-vision",
                 "tls":{"enabled":true,"server_name":"r.example.com","utls":{"enabled":true,"fingerprint":"firefox"},"reality":{"enabled":true,"public_key":"pk","short_id":"ab"}},
                 "transport":{"type":"grpc","service_name":"svc"}},
                {"type":"trojan","tag":"TR","server":"t.example.com","server_port":443,"password":"pw","tls":{"enabled":true,"server_name":"t.example.com"}},
                {"type":"shadowsocks","tag":"SS","server":"s.example.com","server_port":8388,"method":"aes-256-gcm","password":"p","plugin":"simple-obfs","plugin_opts":"obfs=http;obfs-host=o.example.com"},
                {"type":"hysteria2","tag":"H2","server":"h.example.com","server_port":443,"password":"pw","obfs":{"type":"salamander","password":"ob"},"up":"100 Mbps","tls":{"enabled":true,"server_name":"h.example.com","insecure":true,"alpn":["h3"]}},
                {"type":"direct","tag":"direct"},
                {"type":"selector","tag":"proxy","outbounds":["VM"]},
                {"type":"unknown","tag":"U","server":"x.example.com","server_port":1},
                {"type":"vless","tag":"QUIC","server":"x.example.com","server_port":443,"uuid":"u3","tls":{"enabled":true},"transport":{"type":"quic"}}
            ]
        }"#;
        let (proxies, skipped) = convert(json);
        assert_eq!(proxies.len(), 5);
        assert_eq!(skipped, 2);

        let vm = named(&proxies, "VM");
        assert_eq!(vm["type"], YamlValue::from("vmess"));
        assert_eq!(vm["uuid"], YamlValue::from("u1"));
        assert_eq!(vm["cipher"], YamlValue::from("auto"));
        assert_eq!(vm["tls"], YamlValue::Bool(true));
        assert_eq!(vm["servername"], YamlValue::from("sni.example.com"));
        assert_eq!(vm["skip-cert-verify"], YamlValue::Bool(true));
        assert_eq!(vm["alpn"][0], YamlValue::from("h2"));
        assert_eq!(vm["client-fingerprint"], YamlValue::from("chrome"));
        assert_eq!(vm["network"], YamlValue::from("ws"));
        assert_eq!(vm["ws-opts"]["path"], YamlValue::from("/ws"));
        assert_eq!(
            vm["ws-opts"]["headers"]["Host"],
            YamlValue::from("cdn.example.com")
        );
        assert_eq!(vm["ws-opts"]["max-early-data"].as_u64(), Some(2048));
        assert_eq!(
            vm["ws-opts"]["early-data-header-name"],
            YamlValue::from("Sec-WebSocket-Protocol")
        );

        let vl = named(&proxies, "VL");
        assert_eq!(vl["type"], YamlValue::from("vless"));
        assert_eq!(vl["flow"], YamlValue::from("xtls-rprx-vision"));
        assert_eq!(vl["tls"], YamlValue::Bool(true));
        assert_eq!(vl["servername"], YamlValue::from("r.example.com"));
        assert_eq!(vl["reality-opts"]["public-key"], YamlValue::from("pk"));
        assert_eq!(vl["reality-opts"]["short-id"], YamlValue::from("ab"));
        assert_eq!(vl["client-fingerprint"], YamlValue::from("firefox"));
        assert_eq!(vl["network"], YamlValue::from("grpc"));
        assert_eq!(vl["grpc-opts"]["grpc-service-name"], YamlValue::from("svc"));

        let tr = named(&proxies, "TR");
        assert_eq!(tr["type"], YamlValue::from("trojan"));
        assert_eq!(tr["password"], YamlValue::from("pw"));
        assert_eq!(tr["sni"], YamlValue::from("t.example.com"));

        let ss = named(&proxies, "SS");
        assert_eq!(ss["type"], YamlValue::from("ss"));
        assert_eq!(ss["cipher"], YamlValue::from("aes-256-gcm"));
        assert_eq!(ss["plugin"], YamlValue::from("obfs"));

        let h2 = named(&proxies, "H2");
        assert_eq!(h2["type"], YamlValue::from("hysteria2"));
        assert_eq!(h2["password"], YamlValue::from("pw"));
        assert_eq!(h2["obfs"], YamlValue::from("salamander"));
        assert_eq!(h2["obfs-password"], YamlValue::from("ob"));
        assert_eq!(h2["up"], YamlValue::from("100 Mbps"));
        assert_eq!(h2["sni"], YamlValue::from("h.example.com"));
        assert_eq!(h2["skip-cert-verify"], YamlValue::Bool(true));
        assert_eq!(h2["alpn"][0], YamlValue::from("h3"));
    }

    #[test]
    fn converts_other_sing_box_protocols_and_transports() {
        let json = r#"{
            "outbounds": [
                {"type":"vless","tag":"UP","server":"u.example.com","server_port":443,"uuid":"u4","tls":{"enabled":true},"transport":{"type":"httpupgrade","path":"/up","host":"cdn.example.com"}},
                {"type":"trojan","tag":"HT","server":"h.example.com","server_port":443,"password":"pw","tls":{"enabled":true,"server_name":"h.example.com"},"transport":{"type":"http","path":"/h","host":["a.example.com","b.example.com"]}},
                {"type":"socks","tag":"SO","server":"s.example.com","server_port":1080,"version":"5","username":"user","password":"pass"},
                {"type":"http","tag":"HP","server":"p.example.com","server_port":8443,"username":"user","password":"pass","tls":{"enabled":true,"server_name":"p.example.com","insecure":true}},
                {"type":"tuic","tag":"TU","server":"t.example.com","server_port":443,"uuid":"uid","password":"pw","congestion_control":"bbr","udp_relay_mode":"native","zero_rtt_handshake":true,"tls":{"enabled":true,"server_name":"t.example.com","alpn":["h3"]}},
                {"type":"hysteria","tag":"HY","server":"hy.example.com","server_port":443,"auth_str":"auth","up_mbps":100,"down_mbps":50,"tls":{"enabled":true,"server_name":"hy.example.com","insecure":true}},
                {"type":"wireguard","tag":"WG","server":"wg.example.com","server_port":51820,"private_key":"priv","peer_public_key":"pub","pre_shared_key":"psk","local_address":["10.0.0.2/32","fd00::2/128"],"mtu":1420,"reserved":[1,2,3]},
                {"type":"wireguard","tag":"WG2","private_key":"priv2","local_address":["10.0.0.3/32"],"peers":[{"address":"wg2.example.com","port":51821,"public_key":"pub2"}]}
            ]
        }"#;
        let (proxies, skipped) = convert(json);
        assert_eq!(proxies.len(), 8);
        assert_eq!(skipped, 0);

        let up = named(&proxies, "UP");
        assert_eq!(up["network"], YamlValue::from("ws"));
        assert_eq!(up["ws-opts"]["v2ray-http-upgrade"], YamlValue::Bool(true));
        assert_eq!(up["ws-opts"]["path"], YamlValue::from("/up"));
        assert_eq!(
            up["ws-opts"]["headers"]["Host"],
            YamlValue::from("cdn.example.com")
        );

        let ht = named(&proxies, "HT");
        assert_eq!(ht["network"], YamlValue::from("h2"));
        assert_eq!(ht["h2-opts"]["path"], YamlValue::from("/h"));
        assert_eq!(ht["h2-opts"]["host"][0], YamlValue::from("a.example.com"));
        assert_eq!(ht["h2-opts"]["host"][1], YamlValue::from("b.example.com"));

        let so = named(&proxies, "SO");
        assert_eq!(so["type"], YamlValue::from("socks5"));
        assert_eq!(so["username"], YamlValue::from("user"));
        assert_eq!(so["password"], YamlValue::from("pass"));

        let hp = named(&proxies, "HP");
        assert_eq!(hp["type"], YamlValue::from("http"));
        assert_eq!(hp["tls"], YamlValue::Bool(true));
        assert_eq!(hp["sni"], YamlValue::from("p.example.com"));
        assert_eq!(hp["skip-cert-verify"], YamlValue::Bool(true));

        let tu = named(&proxies, "TU");
        assert_eq!(tu["type"], YamlValue::from("tuic"));
        assert_eq!(tu["uuid"], YamlValue::from("uid"));
        assert_eq!(tu["congestion-controller"], YamlValue::from("bbr"));
        assert_eq!(tu["udp-relay-mode"], YamlValue::from("native"));
        assert_eq!(tu["reduce-rtt"], YamlValue::Bool(true));
        assert_eq!(tu["alpn"][0], YamlValue::from("h3"));

        let hy = named(&proxies, "HY");
        assert_eq!(hy["type"], YamlValue::from("hysteria"));
        assert_eq!(hy["auth-str"], YamlValue::from("auth"));
        assert_eq!(hy["up"], YamlValue::from("100 Mbps"));
        assert_eq!(hy["down"], YamlValue::from("50 Mbps"));
        assert_eq!(hy["sni"], YamlValue::from("hy.example.com"));
        assert_eq!(hy["skip-cert-verify"], YamlValue::Bool(true));

        let wg = named(&proxies, "WG");
        assert_eq!(wg["type"], YamlValue::from("wireguard"));
        assert_eq!(wg["private-key"], YamlValue::from("priv"));
        assert_eq!(wg["public-key"], YamlValue::from("pub"));
        assert_eq!(wg["pre-shared-key"], YamlValue::from("psk"));
        assert_eq!(wg["ip"], YamlValue::from("10.0.0.2"));
        assert_eq!(wg["ipv6"], YamlValue::from("fd00::2"));
        assert_eq!(wg["mtu"], YamlValue::from(1420));
        assert_eq!(wg["reserved"][2], YamlValue::from(3));
        assert_eq!(wg["udp"], YamlValue::Bool(true));

        let wg2 = named(&proxies, "WG2");
        assert_eq!(wg2["server"], YamlValue::from("wg2.example.com"));
        assert_eq!(wg2["port"], YamlValue::from(51821));
        assert_eq!(wg2["public-key"], YamlValue::from("pub2"));
    }

    #[test]
    fn converts_v2ray_outbounds() {
        let json = r#"{
            "outbounds": [
                {"tag":"VM","protocol":"vmess","settings":{"vnext":[{"address":"v.example.com","port":443,"users":[{"id":"u1","alterId":0,"security":"auto"}]}]},"streamSettings":{"network":"ws","security":"tls","tlsSettings":{"serverName":"sni.example.com","allowInsecure":true,"alpn":["h2"],"fingerprint":"chrome"},"wsSettings":{"path":"/ws","headers":{"Host":"cdn.example.com"},"maxEarlyData":1024,"earlyDataHeaderName":"eh"}}},
                {"tag":"VL","protocol":"vless","settings":{"vnext":[{"address":"v.example.com","port":443,"users":[{"id":"u2","encryption":"none","flow":"xtls-rprx-vision"}]}]},"streamSettings":{"network":"tcp","security":"reality","realitySettings":{"serverName":"r.example.com","publicKey":"pk","shortId":"ab","fingerprint":"firefox"}}},
                {"tag":"SS","protocol":"shadowsocks","settings":{"servers":[{"address":"s.example.com","port":8388,"method":"aes-256-gcm","password":"p"}]}},
                {"tag":"TR","protocol":"trojan","settings":{"servers":[{"address":"t.example.com","port":443,"password":"pw"}]},"streamSettings":{"network":"httpupgrade","security":"tls","tlsSettings":{"serverName":"t.example.com"},"httpupgradeSettings":{"path":"/up","host":"cdn.example.com"}}},
                {"tag":"SO","protocol":"socks","settings":{"servers":[{"address":"s.example.com","port":1080,"users":[{"user":"user","pass":"pass"}]}]}},
                {"tag":"HP","protocol":"http","settings":{"servers":[{"address":"p.example.com","port":8443,"users":[{"user":"user","pass":"pass"}]}]}},
                {"tag":"X","protocol":"vless","settings":{"vnext":[{"address":"x.example.com","port":443,"users":[{"id":"u3"}]}]},"streamSettings":{"network":"xhttp","security":"tls","xhttpSettings":{"path":"/x","host":"xhost","mode":"auto"}}},
                {"tag":"direct","protocol":"freedom","settings":{}},
                {"tag":"block","protocol":"blackhole","settings":{}},
                {"tag":"bad","protocol":"wireguard","settings":{}},
                {"tag":"kcp","protocol":"vless","settings":{"vnext":[{"address":"k.example.com","port":443,"users":[{"id":"u4"}]}]},"streamSettings":{"network":"kcp"}}
            ]
        }"#;
        let (proxies, skipped) = convert(json);
        assert_eq!(proxies.len(), 7);
        assert_eq!(skipped, 2);

        let vm = named(&proxies, "VM");
        assert_eq!(vm["type"], YamlValue::from("vmess"));
        assert_eq!(vm["uuid"], YamlValue::from("u1"));
        assert_eq!(vm["cipher"], YamlValue::from("auto"));
        assert_eq!(vm["tls"], YamlValue::Bool(true));
        assert_eq!(vm["servername"], YamlValue::from("sni.example.com"));
        assert_eq!(vm["skip-cert-verify"], YamlValue::Bool(true));
        assert_eq!(vm["client-fingerprint"], YamlValue::from("chrome"));
        assert_eq!(vm["network"], YamlValue::from("ws"));
        assert_eq!(vm["ws-opts"]["path"], YamlValue::from("/ws"));
        assert_eq!(
            vm["ws-opts"]["headers"]["Host"],
            YamlValue::from("cdn.example.com")
        );
        assert_eq!(vm["ws-opts"]["max-early-data"].as_u64(), Some(1024));
        assert_eq!(
            vm["ws-opts"]["early-data-header-name"],
            YamlValue::from("eh")
        );

        let vl = named(&proxies, "VL");
        assert_eq!(vl["type"], YamlValue::from("vless"));
        assert_eq!(vl["flow"], YamlValue::from("xtls-rprx-vision"));
        assert_eq!(vl["tls"], YamlValue::Bool(true));
        assert_eq!(vl["reality-opts"]["public-key"], YamlValue::from("pk"));
        assert_eq!(vl["reality-opts"]["short-id"], YamlValue::from("ab"));
        assert_eq!(vl["client-fingerprint"], YamlValue::from("firefox"));

        let ss = named(&proxies, "SS");
        assert_eq!(ss["type"], YamlValue::from("ss"));
        assert_eq!(ss["cipher"], YamlValue::from("aes-256-gcm"));

        let tr = named(&proxies, "TR");
        assert_eq!(tr["type"], YamlValue::from("trojan"));
        assert_eq!(tr["password"], YamlValue::from("pw"));
        assert_eq!(tr["tls"], YamlValue::Bool(true));
        assert_eq!(tr["sni"], YamlValue::from("t.example.com"));
        assert_eq!(tr["network"], YamlValue::from("ws"));
        assert_eq!(tr["ws-opts"]["v2ray-http-upgrade"], YamlValue::Bool(true));
        assert_eq!(
            tr["ws-opts"]["headers"]["Host"],
            YamlValue::from("cdn.example.com")
        );

        let so = named(&proxies, "SO");
        assert_eq!(so["type"], YamlValue::from("socks5"));
        assert_eq!(so["username"], YamlValue::from("user"));
        assert_eq!(so["password"], YamlValue::from("pass"));

        let hp = named(&proxies, "HP");
        assert_eq!(hp["type"], YamlValue::from("http"));
        assert_eq!(hp["username"], YamlValue::from("user"));

        let x = named(&proxies, "X");
        assert_eq!(x["network"], YamlValue::from("xhttp"));
        assert_eq!(x["xhttp-opts"]["path"], YamlValue::from("/x"));
        assert_eq!(x["xhttp-opts"]["host"], YamlValue::from("xhost"));
        assert_eq!(x["xhttp-opts"]["mode"], YamlValue::from("auto"));
    }

    #[test]
    fn converts_clash_json_and_keeps_the_rest_of_the_config() {
        let json = r#"{"proxies":[{"name":"P","type":"ss","server":"h.example.com","port":1,"cipher":"aes-128-gcm","password":"p"}],"rules":["MATCH,DIRECT"]}"#;
        let value: JsonValue = serde_json::from_str(json).unwrap();
        let conversion = convert_json_value(&value).unwrap();
        let yaml: YamlValue = serde_yaml::from_str(&conversion.profile_yaml).unwrap();
        assert_eq!(yaml["proxies"][0]["name"], YamlValue::from("P"));
        assert_eq!(yaml["rules"][0], YamlValue::from("MATCH,DIRECT"));
        assert_eq!(conversion.skipped, 0);
    }

    #[test]
    fn a_clash_json_with_providers_is_accepted() {
        let json = r#"{"proxy-providers":{"main":{"type":"http","url":"https://example.com/p"}}}"#;
        let value: JsonValue = serde_json::from_str(json).unwrap();
        let conversion = convert_json_value(&value).unwrap();
        assert!(conversion.profile_yaml.contains("proxy-providers"));
    }

    #[test]
    fn converts_json_arrays_of_links_and_proxy_objects() {
        let links =
            r#"["trojan://p@a.example.com:443#one","vless://u@h.example.com:443?type=kcp#skip"]"#;
        let value: JsonValue = serde_json::from_str(links).unwrap();
        let conversion = convert_json_value(&value).unwrap();
        assert_eq!(conversion.skipped, 1);
        assert!(conversion.profile_yaml.contains("one"));

        let objects = r#"[{"name":"P","type":"ss","server":"h.example.com","port":1,"cipher":"aes-128-gcm","password":"p"},{"name":"bad"}]"#;
        let value: JsonValue = serde_json::from_str(objects).unwrap();
        let conversion = convert_json_value(&value).unwrap();
        assert_eq!(conversion.skipped, 1);
        assert!(conversion.profile_yaml.contains("name: P"));
    }

    #[test]
    fn a_sing_box_tls_object_without_enabled_is_not_tls() {
        let json = r#"{"outbounds":[{"type":"vless","tag":"Plain","server":"v.example.com","server_port":443,"uuid":"u1","tls":{"server_name":"sni.example.com"}}]}"#;
        let (proxies, skipped) = convert(json);
        assert_eq!(skipped, 0);
        let proxy = named(&proxies, "Plain");
        assert!(proxy.get(YamlValue::from("tls")).is_none());
        assert!(proxy.get(YamlValue::from("servername")).is_none());
    }

    #[test]
    fn rejects_json_without_recognized_nodes() {
        for json in [
            "{}",
            r#"{"hello":"world"}"#,
            r#"{"proxies":[]}"#,
            r#"{"servers":"nope"}"#,
            r#"{"outbounds":[{"type":"direct"}]}"#,
            "[]",
            "123",
        ] {
            let value: JsonValue = serde_json::from_str(json).unwrap();
            let error = convert_json_value(&value).unwrap_err();
            assert!(error.contains("节点"), "{json}: {error}");
        }
    }
}
