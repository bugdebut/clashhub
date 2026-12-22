//! Recognises a subscription body regardless of its format and normalises it
//! into a mihomo YAML profile.
//!
//! Order: JSON (plain or Base64-wrapped), share links (plain or Base64), then
//! mihomo YAML (plain or Base64).

use super::json_profiles;
use super::parser;
use super::share_links;

/// A subscription body normalised into a mihomo profile.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedSubscription {
    /// The profile YAML ready to be stored.
    pub profile_yaml: String,
    /// Number of entries that were skipped during conversion.
    pub skipped: usize,
}

/// Recognises JSON, share links and mihomo YAML (plain or Base64) and returns
/// the profile YAML plus the count of skipped entries.
pub fn normalize_subscription(text: &str) -> Result<NormalizedSubscription, String> {
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("订阅内容为空".to_string());
    }
    if let Some(candidate) = json_candidate(trimmed) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&candidate) {
            let conversion = json_profiles::convert_json_value(&value)?;
            return Ok(NormalizedSubscription {
                profile_yaml: conversion.profile_yaml,
                skipped: conversion.skipped,
            });
        }
    }
    if share_links::looks_like_share_links(trimmed) {
        let conversion = share_links::convert_share_links(trimmed)?;
        return Ok(NormalizedSubscription {
            profile_yaml: conversion.profile_yaml,
            skipped: conversion.skipped,
        });
    }
    let profile_yaml = parser::decode_profile_text(trimmed)?;
    Ok(NormalizedSubscription {
        profile_yaml,
        skipped: 0,
    })
}

/// Returns the JSON text of the body when it is plain JSON or a Base64 blob
/// whose decoded text starts like a JSON document.
fn json_candidate(text: &str) -> Option<String> {
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return Some(trimmed.to_string());
    }
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return None;
    }
    let decoded = share_links::decode_b64_text(&compact)?;
    let decoded = decoded.trim_start_matches('\u{feff}').trim();
    (decoded.starts_with('{') || decoded.starts_with('[')).then(|| decoded.to_string())
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;

    use super::*;

    const PROFILE: &str = "proxies:\n  - name: 香港 01\n    type: ss\n    server: h.example.com\n    port: 443\n    cipher: aes-128-gcm\n    password: p\n";

    #[test]
    fn normalizes_plain_and_base64_mihomo_yaml() {
        let plain = normalize_subscription(PROFILE).unwrap();
        assert!(plain.profile_yaml.contains("香港 01"));
        assert_eq!(plain.skipped, 0);

        let encoded = STANDARD.encode(PROFILE);
        let decoded = normalize_subscription(&encoded).unwrap();
        assert!(decoded.profile_yaml.contains("香港 01"));
        assert_eq!(decoded.skipped, 0);
    }

    #[test]
    fn normalizes_plain_and_base64_share_link_lists() {
        let plain = normalize_subscription("hysteria2://pw@h.example.com:443#Hy2\n").unwrap();
        assert!(plain.profile_yaml.contains("hysteria2"));
        assert!(plain.profile_yaml.contains("Hy2"));

        let list = "trojan://p@a.example.com:443#one\ntrojan://p@b.example.com:443#two\n";
        let decoded = normalize_subscription(&STANDARD.encode(list)).unwrap();
        assert!(decoded.profile_yaml.contains("one"));
        assert!(decoded.profile_yaml.contains("two"));
    }

    #[test]
    fn normalizes_json_formats() {
        let v2ray = r#"{"outbounds":[{"tag":"V","protocol":"socks","settings":{"servers":[{"address":"s.example.com","port":1080}]}}]}"#;
        assert!(normalize_subscription(v2ray)
            .unwrap()
            .profile_yaml
            .contains("V"));

        let sing_box = r#"{"outbounds":[{"type":"trojan","tag":"S","server":"t.example.com","server_port":443,"password":"pw","tls":{"enabled":true}}]}"#;
        assert!(normalize_subscription(sing_box)
            .unwrap()
            .profile_yaml
            .contains("S"));

        let sip008 = r#"{"servers":[{"remarks":"SIP","server":"s.example.com","server_port":8388,"password":"p","method":"aes-128-gcm"}]}"#;
        assert!(normalize_subscription(sip008)
            .unwrap()
            .profile_yaml
            .contains("SIP"));

        let clash = r#"{"proxies":[{"name":"C","type":"ss","server":"h.example.com","port":1,"cipher":"aes-128-gcm","password":"p"}]}"#;
        assert!(normalize_subscription(clash)
            .unwrap()
            .profile_yaml
            .contains("C"));
    }

    #[test]
    fn normalizes_base64_wrapped_json() {
        let json = r#"{"servers":[{"remarks":"SIP64","server":"s.example.com","server_port":8388,"password":"p","method":"aes-128-gcm"}]}"#;
        let encoded = STANDARD.encode(json);
        let normalized = normalize_subscription(&encoded).unwrap();
        assert!(normalized.profile_yaml.contains("SIP64"));
    }

    #[test]
    fn flow_style_yaml_falls_back_to_the_yaml_reader() {
        let flow = "{proxies: [{name: n, type: ss, server: h, port: 1, cipher: aes-128-gcm, password: p}]}";
        let normalized = normalize_subscription(flow).unwrap();
        assert!(normalized.profile_yaml.contains("proxies"));
    }

    #[test]
    fn rejects_json_without_nodes_with_a_json_message() {
        let error = normalize_subscription(r#"{"hello":"world"}"#).unwrap_err();
        assert!(error.contains("节点"), "{error}");
    }

    #[test]
    fn rejects_unrecognized_text_with_a_yaml_message() {
        for text in ["hello", "- item", "just: a mapping\n", "not a yaml: ["] {
            let error = normalize_subscription(text).unwrap_err();
            assert!(
                error.contains("YAML") || error.contains("节点"),
                "{text}: {error}"
            );
        }
    }

    #[test]
    fn rejects_html_error_page_with_a_yaml_message() {
        let error = normalize_subscription("<html><body>404</body></html>").unwrap_err();
        assert!(error.contains("YAML") || error.contains("节点"), "{error}");
    }

    #[test]
    fn rejects_empty_text() {
        let error = normalize_subscription("  \n\n").unwrap_err();
        assert!(error.contains("空"), "{error}");
    }
}
