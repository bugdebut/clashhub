use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{CONTENT_DISPOSITION, USER_AGENT};

use super::formats::normalize_subscription;
use super::model::{SubscriptionPayload, SubscriptionUsage};
use super::parser::{parse_filename_header, parse_subinfo_header};

/// The agent the program asks with when the user does not name one.
pub const DEFAULT_USER_AGENT: &str = "clash.verge/v2.5.2";
const MAX_PROFILE_BYTES: usize = 10 * 1024 * 1024;
/// How long a subscription request may take, from connecting to the last byte.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the connection to the subscription host may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The prefix of a link that points at a file on this computer.
pub const LOCAL_PREFIX: &str = "file://";

/// Whether the link points at a file on this computer.
pub fn is_local(url: &str) -> bool {
    url.trim().starts_with(LOCAL_PREFIX)
}

/// The link of a file on this computer, as a subscription link.
///
/// A path that already carries the prefix is left as it is, so a link that
/// was copied somewhere else still works.
pub fn local_url(path: &str) -> String {
    let path = expand_home(path.trim());
    if path.starts_with(LOCAL_PREFIX) {
        path
    } else {
        format!("{LOCAL_PREFIX}{path}")
    }
}

/// The path of the file a local link points at.
pub fn local_path(url: &str) -> Option<PathBuf> {
    let path = url.trim().strip_prefix(LOCAL_PREFIX)?;
    if path.is_empty() {
        return None;
    }
    Some(PathBuf::from(path))
}

/// A path that starts with `~` points at the home directory.
fn expand_home(path: &str) -> String {
    let Some(rest) = path.strip_prefix('~') else {
        return path.to_string();
    };
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let Some(home) = std::env::var_os("HOME") else {
        return path.to_string();
    };
    let home = PathBuf::from(home);
    if rest.is_empty() {
        home.to_string_lossy().into_owned()
    } else {
        home.join(rest).to_string_lossy().into_owned()
    }
}

/// Reads a subscription from a file on this computer.
///
/// The file is read the way a downloaded subscription is: any supported format
/// (mihomo YAML, share links, JSON, plain or Base64) is normalised into a
/// mihomo profile. A local file has no traffic information, so the usage stays
/// empty.
fn fetch_local_subscription(path: &Path) -> Result<SubscriptionPayload, String> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("读取本地订阅文件失败（{}）：{error}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("本地订阅不是一个文件：{}", path.display()));
    }
    if metadata.len() > MAX_PROFILE_BYTES as u64 {
        return Err("订阅内容超过 10MB 大小限制".to_string());
    }
    let bytes = fs::read(path)
        .map_err(|error| format!("读取本地订阅文件失败（{}）：{error}", path.display()))?;
    let text = String::from_utf8(bytes).map_err(|_| "订阅内容不是有效 UTF-8 文本".to_string())?;
    let normalized = normalize_subscription(&text)?;
    Ok(SubscriptionPayload {
        skipped: normalized.skipped,
        name: local_name(path),
        usage: SubscriptionUsage::default(),
        profile_text: normalized.profile_yaml,
    })
}

/// The name of a local subscription: the name of the file without its suffix.
fn local_name(path: &Path) -> Option<String> {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

pub fn fetch_subscription(url: &str, user_agent: &str) -> Result<SubscriptionPayload, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("订阅链接不能为空".to_string());
    }
    // A local file is read instead of downloaded, so the same code adds it,
    // updates it and refreshes it in the periodic update.
    if let Some(path) = local_path(url) {
        return fetch_local_subscription(&path);
    }
    let user_agent = if user_agent.trim().is_empty() {
        DEFAULT_USER_AGENT
    } else {
        user_agent.trim()
    };
    let client = Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .connect_timeout(CONNECT_TIMEOUT)
        .build()
        .map_err(|error| format!("创建订阅请求失败：{error}"))?;
    let response = client
        .get(url)
        .header(USER_AGENT, user_agent)
        .send()
        .map_err(|error| format!("下载订阅失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("下载订阅失败：HTTP {}", response.status()));
    }

    let filename = response
        .headers()
        .get(CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .and_then(parse_filename_header);
    let usage = response
        .headers()
        .get("subscription-userinfo")
        .and_then(|value| value.to_str().ok())
        .map(parse_subinfo_header)
        .unwrap_or_else(SubscriptionUsage::default);

    let bytes = response
        .bytes()
        .map_err(|error| format!("读取订阅内容失败：{error}"))?;
    if bytes.len() > MAX_PROFILE_BYTES {
        return Err("订阅内容超过 10MB 大小限制".to_string());
    }
    let text =
        String::from_utf8(bytes.to_vec()).map_err(|_| "订阅内容不是有效 UTF-8 文本".to_string())?;
    let normalized = normalize_subscription(&text)?;

    Ok(SubscriptionPayload {
        skipped: normalized.skipped,
        name: filename,
        usage,
        profile_text: normalized.profile_yaml,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mihomo configuration with one node in it.
    const PROFILE: &str = "proxies:\n  - name: \"香港 01\"\n    type: ss\n    server: example.com\n    port: 443\n    cipher: aes-128-gcm\n    password: secret\n";

    fn temporary_file(name: &str, content: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "clashhub-local-subscription-{}-{name}",
            std::process::id()
        ));
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn a_subscription_request_may_take_thirty_seconds() {
        assert_eq!(REQUEST_TIMEOUT, Duration::from_secs(30));
        assert!(CONNECT_TIMEOUT < REQUEST_TIMEOUT);
    }

    #[test]
    fn an_empty_url_is_refused_before_a_request_is_made() {
        let error = fetch_subscription("  ", "ua").unwrap_err();
        assert!(error.contains("订阅链接"), "{error}");
    }

    #[test]
    fn the_default_user_agent_is_clash_verge() {
        assert_eq!(DEFAULT_USER_AGENT, "clash.verge/v2.5.2");
    }

    #[test]
    fn a_local_link_is_told_apart_from_a_remote_one() {
        assert!(is_local("file:///Users/me/config.yaml"));
        assert!(!is_local("https://example.com/config.yaml"));
        assert_eq!(
            local_path("file:///Users/me/config.yaml"),
            Some(PathBuf::from("/Users/me/config.yaml"))
        );
        assert_eq!(local_path("https://example.com/config.yaml"), None);
    }

    #[test]
    fn a_local_link_is_built_from_a_path() {
        assert_eq!(
            local_url("/Users/me/config.yaml"),
            "file:///Users/me/config.yaml"
        );
        // A link that is already one is left as it is.
        assert_eq!(
            local_url("file:///Users/me/config.yaml"),
            "file:///Users/me/config.yaml"
        );
    }

    #[test]
    fn a_local_subscription_is_read_from_the_file() {
        let path = temporary_file("read.yaml", PROFILE);
        let payload = fetch_subscription(&local_url(path.to_str().unwrap()), "ua").unwrap();
        assert!(payload.profile_text.contains("香港 01"));
        // The name of the file without its suffix is the name of the
        // subscription.
        let expected = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_string();
        assert_eq!(payload.name.as_deref(), Some(expected.as_str()));
        // A local file has no traffic information.
        assert_eq!(payload.usage, SubscriptionUsage::default());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn a_local_subscription_that_is_not_there_says_so() {
        let error = fetch_subscription("file:///nowhere/at/all.yaml", "ua").unwrap_err();
        assert!(error.contains("本地订阅文件"), "{error}");
    }

    #[test]
    fn a_local_subscription_that_is_not_a_subscription_is_refused() {
        let path = temporary_file("broken.yaml", "just: a mapping\n");
        let error = fetch_subscription(&local_url(path.to_str().unwrap()), "ua").unwrap_err();
        assert!(error.contains("YAML") || error.contains("节点"), "{error}");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn a_local_share_link_subscription_is_converted() {
        let path = temporary_file("links.txt", "trojan://p@a.example.com:443#LinkNode\n");
        let payload = fetch_subscription(&local_url(path.to_str().unwrap()), "ua").unwrap();
        assert!(payload.profile_text.contains("LinkNode"));
        assert_eq!(payload.skipped, 0);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn a_local_json_subscription_is_converted_and_counts_skipped_entries() {
        let json = r#"{"servers":[{"remarks":"JSONNode","server":"s.example.com","server_port":8388,"password":"p","method":"aes-128-gcm"},{"remarks":"Bad","server":"","server_port":1,"method":"aes-128-gcm"}]}"#;
        let path = temporary_file("nodes.json", json);
        let payload = fetch_subscription(&local_url(path.to_str().unwrap()), "ua").unwrap();
        assert!(payload.profile_text.contains("JSONNode"));
        assert_eq!(payload.skipped, 1);
        let _ = fs::remove_file(path);
    }
}
