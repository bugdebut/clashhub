use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use serde_yaml::Value;

use super::model::SubscriptionUsage;

pub fn parse_filename_header(header: &str) -> Option<String> {
    for part in header.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("filename*=") {
            let value = value.trim();
            let encoded = value
                .split_once("''")
                .map(|(_, encoded)| encoded)
                .unwrap_or(value);
            if let Some(filename) = percent_decode(encoded) {
                if !filename.is_empty() {
                    return Some(filename);
                }
            }
        }
    }
    for part in header.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("filename=") {
            let filename = value.trim().trim_matches('"').trim();
            if !filename.is_empty() {
                return Some(filename.to_string());
            }
        }
    }
    None
}

pub fn parse_subinfo_header(header: &str) -> SubscriptionUsage {
    let mut usage = SubscriptionUsage::default();
    for part in header.split(';') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        let value = value.trim().parse::<u64>().unwrap_or(0);
        match key.trim().to_ascii_lowercase().as_str() {
            "upload" => usage.upload = value,
            "download" => usage.download = value,
            "total" => usage.total = value,
            "expire" => usage.expire = (value > 0).then_some(value),
            _ => {}
        }
    }
    usage
}

pub fn decode_profile_text(text: &str) -> Result<String, String> {
    if validate_profile_text(text).is_ok() {
        return Ok(text.to_string());
    }

    let decoded = decode_base64(text)
        .map_err(|_| "订阅内容不是有效的明文 YAML 或 Base64 YAML mihomo 配置".to_string())?;
    let decoded =
        String::from_utf8(decoded).map_err(|_| "Base64 解码结果不是有效 UTF-8 文本".to_string())?;
    validate_profile_text(&decoded)?;
    Ok(decoded)
}

pub fn validate_profile_text(text: &str) -> Result<(), String> {
    let value: Value =
        serde_yaml::from_str(text).map_err(|error| format!("订阅内容不是有效 YAML：{}", error))?;
    let Some(mapping) = value.as_mapping() else {
        return Err("订阅 YAML 顶层必须是 mihomo 配置映射".to_string());
    };
    if !has_nodes(mapping) {
        return Err("订阅不包含任何节点（proxies 为空，且没有 proxy-providers）".to_string());
    }
    Ok(())
}

/// A subscription provides nodes through `proxies` or through `proxy-providers`.
fn has_nodes(mapping: &serde_yaml::Mapping) -> bool {
    let non_empty_list = |key: &str| {
        mapping
            .get(key)
            .and_then(Value::as_sequence)
            .is_some_and(|items| !items.is_empty())
    };
    let non_empty_map = mapping
        .get("proxy-providers")
        .and_then(Value::as_mapping)
        .is_some_and(|providers| !providers.is_empty());
    non_empty_list("proxies") || non_empty_map
}

pub fn derive_name_from_url(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    let path = without_query
        .split_once("://")
        .map(|(_, rest)| rest.split('/').skip(1).collect::<Vec<_>>().join("/"))
        .unwrap_or_else(|| without_query.to_string());
    let name = path
        .trim_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .trim();
    if name.is_empty() {
        "远程订阅".to_string()
    } else {
        percent_decode(name).unwrap_or_else(|| name.to_string())
    }
}

pub fn format_unix_date(timestamp: u64) -> String {
    let days = (timestamp / 86_400) as i64;
    let seconds_of_day = timestamp % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60
    )
}

fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    [STANDARD, URL_SAFE, URL_SAFE_NO_PAD]
        .into_iter()
        .find_map(|engine| engine.decode(compact.as_bytes()).ok())
        .ok_or_else(|| "Base64 解码失败".to_string())
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    #[test]
    fn parses_content_disposition_filename() {
        assert_eq!(
            parse_filename_header("attachment; filename=\"nodes.yaml\""),
            Some("nodes.yaml".to_string())
        );
        assert_eq!(
            parse_filename_header("attachment; filename*=UTF-8''%E8%8A%82%E7%82%B9.yaml"),
            Some("节点.yaml".to_string())
        );
        assert_eq!(parse_filename_header("attachment"), None);
    }

    #[test]
    fn parses_subscription_userinfo() {
        let usage = parse_subinfo_header("upload=10; download=20; total=100; expire=1893456000");
        assert_eq!(usage.upload, 10);
        assert_eq!(usage.download, 20);
        assert_eq!(usage.total, 100);
        assert_eq!(usage.expire, Some(1_893_456_000));
    }

    #[test]
    fn rejects_profiles_without_any_nodes() {
        assert!(decode_profile_text("proxies:\n").is_err());
        assert!(decode_profile_text("proxies: []\n").is_err());
        assert!(decode_profile_text("mode: rule\n").is_err());
        let encoded = STANDARD.encode("proxies:\n");
        assert!(decode_profile_text(&encoded).is_err());
    }

    #[test]
    fn accepts_profiles_that_provide_nodes_through_providers() {
        let text = "proxy-providers:\n  main:\n    type: http\n    url: https://example.com/p\n";
        assert_eq!(decode_profile_text(text).unwrap(), text);
    }

    #[test]
    fn accepts_plain_and_base64_yaml() {
        let plain = "proxies:\n  - name: node\n";
        assert_eq!(decode_profile_text(plain).unwrap(), plain);

        let encoded = STANDARD.encode("proxies:\n  - name: node\n");
        assert_eq!(decode_profile_text(&encoded).unwrap(), plain);
    }

    #[test]
    fn rejects_invalid_profile_formats() {
        assert!(decode_profile_text("not a yaml: [").is_err());
        assert!(decode_profile_text("hello").is_err());
        assert!(decode_profile_text("- item").is_err());
    }

    #[test]
    fn derives_name_and_formats_date() {
        assert_eq!(
            derive_name_from_url("https://example.com/a/nodes.yaml?x=1"),
            "nodes.yaml"
        );
        assert_eq!(derive_name_from_url("https://example.com/"), "远程订阅");
        assert_eq!(
            derive_name_from_url("https://example.com/%E7%99%BD%E6%9C%88%E5%85%89"),
            "白月光"
        );
        assert_eq!(format_unix_date(0), "1970-01-01 00:00");
    }
}
