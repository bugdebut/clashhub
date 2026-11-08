use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{CONTENT_DISPOSITION, USER_AGENT};

use super::model::{SubscriptionPayload, SubscriptionUsage};
use super::parser::{decode_profile_text, parse_filename_header, parse_subinfo_header};
use super::share_links::{convert_share_links, looks_like_share_links};

pub const DEFAULT_USER_AGENT: &str = "clash.mate";
const MAX_PROFILE_BYTES: usize = 10 * 1024 * 1024;
/// How long a subscription request may take, from connecting to the last byte.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the connection to the subscription host may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub fn fetch_subscription(url: &str, user_agent: &str) -> Result<SubscriptionPayload, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("订阅链接不能为空".to_string());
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
    let (profile_text, skipped) = match decode_profile_text(&text) {
        Ok(profile_text) => (profile_text, 0),
        Err(yaml_error) => {
            if !looks_like_share_links(&text) {
                return Err(yaml_error);
            }
            let conversion = convert_share_links(&text)?;
            (conversion.profile_yaml, conversion.skipped)
        }
    };

    Ok(SubscriptionPayload {
        skipped,
        name: filename,
        usage,
        profile_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_default_user_agent_is_clash_mate() {
        assert_eq!(DEFAULT_USER_AGENT, "clash.mate");
    }
}
