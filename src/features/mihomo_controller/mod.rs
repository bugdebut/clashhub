//! Client for the mihomo external controller, used for per-node speed tests.
//!
//! Calls `GET /proxies/{name}/delay`. The controller address and secret come from
//! `runtime.yaml`, the file the core was started with, so the client follows the
//! user's settings. See <https://wiki.metacubex.one/api/#proxiesproxies_namedelay>.
//!
//! The core also listens on a local socket: a Unix domain socket on macOS and
//! Linux, a named pipe on Windows. The client speaks HTTP over that socket, so
//! the interface works without opening a network port.

use std::{path::Path, time::Duration};

use reqwest::{blocking::Client, StatusCode, Url};
use serde::Deserialize;
use serde_yaml::Value;

/// The address the controller listens on when the configuration does not say.
const DEFAULT_CONTROLLER_ADDRESS: &str = "127.0.0.1:9090";
/// Default timeout passed to the controller; mihomo reports a timeout as a failed test.
pub const TEST_TIMEOUT_MS: u64 = 5000;
/// Extra time the HTTP client waits beyond the test timeout, so mihomo's own timeout
/// answers first.
const HTTP_MARGIN: Duration = Duration::from_millis(2000);

/// Where the controller listens and how to authenticate to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    /// Base URL such as `http://127.0.0.1:9090/`.
    pub base: Url,
    /// Bearer secret; empty means the controller needs no authentication.
    pub secret: String,
    /// The local socket the core listens on, when it has one.
    pub local: Option<LocalEndpoint>,
}

/// The local endpoint the core's interface listens on.
///
/// Both kinds are always compiled, so the code of the platform that is not
/// built here is still type checked.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalEndpoint {
    /// A Unix domain socket.
    Unix(String),
    /// A Windows named pipe.
    Pipe(String),
}

impl LocalEndpoint {
    /// The endpoint as it is written in the runtime configuration.
    #[allow(unused_variables)]
    pub fn from_settings(unix: Option<&str>, pipe: Option<&str>) -> Option<Self> {
        #[cfg(windows)]
        {
            pipe.filter(|path| !path.trim().is_empty())
                .map(|path| Self::Pipe(path.trim().to_string()))
        }
        #[cfg(not(windows))]
        {
            unix.filter(|path| !path.trim().is_empty())
                .map(|path| Self::Unix(path.trim().to_string()))
        }
    }
}

/// Why a request over the local socket did not work out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalError {
    /// The socket is not there: the core is not running.
    NotRunning(String),
    /// The core did not answer in time.
    #[cfg_attr(not(unix), allow(dead_code))]
    Timeout(String),
    /// The answer could not be read or was not understood.
    Failed(String),
}

impl LocalError {
    /// The message shown to the reader.
    pub fn message(&self) -> &str {
        match self {
            Self::NotRunning(detail) | Self::Timeout(detail) | Self::Failed(detail) => detail,
        }
    }
}

/// Why a speed test did not produce a delay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DelayError {
    /// Nothing answered at the controller address, usually because the core is stopped.
    CoreNotRunning,
    /// The controller rejected the secret.
    Unauthorized,
    /// The controller does not know this node name.
    NodeNotFound,
    /// The controller does not know this policy group.
    GroupNotFound,
    /// The test ran but the node did not respond in time.
    Timeout,
    /// The core ran the test and it failed: the node could not reach the test URL.
    /// The detail is what the core reported, when it reported anything useful.
    TestFailed(String),
    /// The core refused the request parameters, e.g. a timeout it cannot parse.
    BadRequest(String),
    /// The controller answered with another error status.
    Status(u16),
    /// The response was not the documented `{"delay": N}` shape.
    BadResponse(String),
    /// The node answered with a delay of zero, which mihomo uses for "unreachable".
    Unreachable,
}

impl From<LocalError> for DelayError {
    fn from(error: LocalError) -> Self {
        match error {
            // The socket is not there, so the core is not running.
            LocalError::NotRunning(_) => Self::CoreNotRunning,
            LocalError::Timeout(_) => Self::Timeout,
            LocalError::Failed(detail) => Self::BadResponse(detail),
        }
    }
}

impl DelayError {
    /// The message shown on hover, in Chinese like the rest of the page.
    pub fn message(&self) -> String {
        match self {
            Self::CoreNotRunning => "核心未运行，请先启动核心".to_string(),
            Self::Unauthorized => "controller 密钥不正确".to_string(),
            Self::NodeNotFound => "核心中没有该节点，可能需要重新生成运行时配置".to_string(),
            Self::GroupNotFound => "核心中没有该策略组，可能需要重新生成运行时配置".to_string(),
            Self::Timeout => "测试超时".to_string(),
            Self::TestFailed(detail) => {
                let detail = if detail.is_empty() {
                    String::new()
                } else {
                    format!("（{detail}）")
                };
                format!(
                    "内核测速失败：内核无法通过该节点访问测试 URL{detail}。若所有节点都失败，请检查测速 URL 与内核配置中的 interface-name"
                )
            }
            Self::BadRequest(detail) => {
                let detail = if detail.is_empty() {
                    String::new()
                } else {
                    format!("（{detail}）")
                };
                format!("内核拒绝了测速参数{detail}。请检查测速超时（1000–32767 ms）与测试 URL")
            }
            Self::Status(code) => format!("controller 返回 HTTP {code}"),
            Self::BadResponse(detail) => format!("无法解析核心响应：{detail}"),
            Self::Unreachable => "节点不可达".to_string(),
        }
    }
}

#[derive(Deserialize)]
struct DelayBody {
    delay: u64,
}

/// The stamp of a file: when it was written and how long it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileStamp {
    /// When the file was written.
    modified: Option<std::time::SystemTime>,
    /// How long the file was.
    length: u64,
}

/// The controller that was read out of a file, and the stamp of that file.
#[derive(Clone, Debug)]
struct CachedController {
    /// The file the controller was read from.
    path: std::path::PathBuf,
    /// The stamp of the file when it was read.
    stamp: FileStamp,
    /// What the file said.
    controller: Result<Controller, String>,
}

/// The controller of the file that was read last.
///
/// The running configuration is big — the nodes and the rules of every
/// subscription are in it — and reading it into a tree of values costs
/// megabytes. The program asks for it over and over (every time it wants to
/// talk to its core), and the file hardly ever changes: so the last answer is
/// kept ✓, and the file is read again only when it is a different one ✓.
static CONTROLLER_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<CachedController>>> =
    std::sync::OnceLock::new();

/// The stamp of a file, or `None` when the file cannot be read at all.
fn stamp_of(path: &Path) -> Option<FileStamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(FileStamp {
        modified: metadata.modified().ok(),
        length: metadata.len(),
    })
}

/// Reads the controller address and secret from `runtime.yaml`.
///
/// The address defaults to `127.0.0.1:9090`, mihomo's own default. A wildcard
/// listen address (`0.0.0.0` or `::`) is reached through loopback instead.
///
/// The file is read into a tree of values only when it is a different one than
/// the last time ✓: the program asks for the controller again and again ✓,
/// and the file hardly ever changes ✓.
pub fn read_controller(path: &Path) -> Result<Controller, String> {
    let stamp = stamp_of(path);
    let mut cache = CONTROLLER_CACHE
        .get_or_init(|| std::sync::Mutex::new(None))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let (Some(stamp), Some(cached)) = (stamp, cache.as_ref()) {
        if cached.path == path && cached.stamp == stamp {
            return cached.controller.clone();
        }
    }
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("无法读取运行时配置：{error}"))?;
    let controller = controller_from_str(&text);
    // Only a file that could be stamped is kept ✓: a file that is written
    // while it is read is read again the next time ✓.
    if let Some(stamp) = stamp {
        *cache = Some(CachedController {
            path: path.to_path_buf(),
            stamp,
            controller: controller.clone(),
        });
    }
    controller
}

pub fn controller_from_str(text: &str) -> Result<Controller, String> {
    let document: Value =
        serde_yaml::from_str(text).map_err(|error| format!("运行时配置无法解析：{error}"))?;
    // The address of the controller is the user's ✓, so it may be wrong ✓.
    // The program talks to its core through the local socket ✓, so a wrong
    // address does not keep the program from reaching its core ✓: the default
    // address is used ✓ and the log says why ✓.
    let address = match document.get("external-controller") {
        None | Some(Value::Null) => DEFAULT_CONTROLLER_ADDRESS.to_string(),
        Some(Value::String(address)) if !address.trim().is_empty() => address.trim().to_string(),
        Some(_) => {
            crate::features::logging::info(
                "core",
                "运行时配置里的 external-controller 不是地址：程序自己走本地套接字，这个地址只对别的客户端有用",
            );
            DEFAULT_CONTROLLER_ADDRESS.to_string()
        }
    };
    let secret = match document.get("secret") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(secret)) => secret.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(_) => return Err("secret 不是字符串".to_string()),
    };
    let text_of = |key: &str| match document.get(key) {
        Some(Value::String(value)) => Some(value.clone()),
        _ => None,
    };
    let local = LocalEndpoint::from_settings(
        text_of("external-controller-unix").as_deref(),
        text_of("external-controller-pipe").as_deref(),
    );
    let base = match base_url(&address) {
        Ok(url) => url,
        Err(error) => {
            crate::features::logging::info(
                "core",
                &format!(
                    "运行时配置里的 external-controller 用不了（{error}）：程序自己走本地套接字，这个地址只对别的客户端有用"
                ),
            );
            base_url(DEFAULT_CONTROLLER_ADDRESS).expect("the default address is a valid URL")
        }
    };
    Ok(Controller {
        base,
        secret,
        local,
    })
}

fn base_url(address: &str) -> Result<Url, String> {
    let address = address.replace("0.0.0.0:", "127.0.0.1:");
    let address = if let Some(port) = address.strip_prefix("[::]:") {
        format!("127.0.0.1:{port}")
    } else {
        address
    };
    let address = if address.starts_with("http://") || address.starts_with("https://") {
        address
    } else {
        format!("http://{address}")
    };
    let mut url =
        Url::parse(&address).map_err(|error| format!("external-controller 地址无效：{error}"))?;
    url.set_path("/");
    Ok(url)
}

/// Percent-encodes `text` the way the WHATWG `encodeURIComponent` does: every byte
/// except `A-Z a-z 0-9` and `- _ . ! ~ * ' ( )` becomes `%XX` in UTF-8.
///
/// The `url` crate's path encoder keeps `=`, `&`, `+` and others that are not safe
/// inside one segment, so segments are encoded here instead and passed through
/// unchanged.
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The request URL for one node's delay test.
///
/// The node name is one path segment, encoded with [`encode_uri_component`]. A name
/// of `.` or `..` is refused: the WHATWG URL parser treats those as path navigation
/// even when encoded, so they cannot name a node in a URL.
pub fn delay_url(
    controller: &Controller,
    node: &str,
    test_url: &str,
    timeout_ms: u64,
) -> Result<Url, String> {
    if node == "." || node == ".." {
        return Err(format!("节点名称无法用于接口请求：{node}"));
    }
    let mut url = controller.base.clone();
    url.set_path(&format!("/proxies/{}/delay", encode_uri_component(node)));
    set_test_query(&mut url, test_url, timeout_ms);
    Ok(url)
}

/// How long a delay request may take, given the test timeout the core gets.
///
/// The core runs its own timeout first, so the HTTP client waits a little
/// longer and the answer of the core is the one that comes back.
pub fn delay_request_timeout(timeout_ms: u64) -> Duration {
    Duration::from_millis(timeout_ms) + HTTP_MARGIN
}

/// The request URL for one policy group's delay test.
///
/// `GET /group/{name}/delay` tests every member of the group at once and
/// answers with the members that answered. The group name is one path segment,
/// encoded with [`encode_uri_component`]; `.` and `..` are refused the same
/// way a node name is.
pub fn group_delay_url(
    controller: &Controller,
    group: &str,
    test_url: &str,
    timeout_ms: u64,
) -> Result<Url, String> {
    if group == "." || group == ".." {
        return Err(format!("策略组名称无法用于接口请求：{group}"));
    }
    let mut url = controller.base.clone();
    url.set_path(&format!("/group/{}/delay", encode_uri_component(group)));
    set_test_query(&mut url, test_url, timeout_ms);
    Ok(url)
}

/// The request URL for one node of a proxy provider.
///
/// The core keeps the nodes of a provider out of its proxy list, so they are
/// addressed through the provider they belong to.
pub fn provider_delay_url(
    controller: &Controller,
    provider: &str,
    node: &str,
    test_url: &str,
    timeout_ms: u64,
) -> Result<Url, String> {
    if node == "." || node == ".." {
        return Err(format!("节点名称无法用于接口请求：{node}"));
    }
    let mut url = controller.base.clone();
    url.set_path(&format!(
        "/providers/proxies/{}/{}/healthcheck",
        encode_uri_component(provider),
        encode_uri_component(node)
    ));
    set_test_query(&mut url, test_url, timeout_ms);
    Ok(url)
}

/// Adds the test URL and the timeout to a delay request.
fn set_test_query(url: &mut Url, test_url: &str, timeout_ms: u64) {
    let query = format!(
        "url={}&timeout={timeout_ms}",
        encode_uri_component(test_url)
    );
    url.set_query(Some(&query));
}

/// Turns the controller's status and body into a delay, or the reason it failed.
pub fn parse_delay(status: StatusCode, body: &str) -> Result<u64, DelayError> {
    match status.as_u16() {
        200..=299 => {}
        400 => return Err(DelayError::BadRequest(core_message(body))),
        401 | 403 => return Err(DelayError::Unauthorized),
        404 => return Err(DelayError::NodeNotFound),
        503 => return Err(DelayError::TestFailed(core_message(body))),
        504 => return Err(DelayError::Timeout),
        code => return Err(DelayError::Status(code)),
    }
    let parsed: DelayBody =
        serde_json::from_str(body).map_err(|error| DelayError::BadResponse(error.to_string()))?;
    if parsed.delay == 0 {
        return Err(DelayError::Unreachable);
    }
    Ok(parsed.delay)
}

/// Turns the answer of `GET /group/{name}/delay` into the delays of the
/// members that answered.
///
/// The core tests all members of the group at once and puts only the members
/// that answered into the map; a member that is missing did not answer within
/// the timeout. When no member answers at all the core answers `504` with
/// `get delay: all proxies timeout`: the test ran, every member failed, so
/// that is an empty result and not a timeout of the request.
pub fn parse_group_delay(
    status: StatusCode,
    body: &str,
) -> Result<std::collections::BTreeMap<String, u64>, DelayError> {
    match status.as_u16() {
        200..=299 => {}
        400 => return Err(DelayError::BadRequest(core_message(body))),
        401 | 403 => return Err(DelayError::Unauthorized),
        404 => return Err(DelayError::GroupNotFound),
        503 => return Err(DelayError::TestFailed(core_message(body))),
        504 => {
            if core_message(body).contains("all proxies timeout") {
                return Ok(std::collections::BTreeMap::new());
            }
            return Err(DelayError::Timeout);
        }
        code => return Err(DelayError::Status(code)),
    }
    let parsed: std::collections::BTreeMap<String, u64> =
        serde_json::from_str(body).map_err(|error| DelayError::BadResponse(error.to_string()))?;
    Ok(parsed.into_iter().filter(|(_, delay)| *delay > 0).collect())
}

/// The core's own error text, taken from its `{"message": "..."}` body.
///
/// The core's generic wording for a failed delay test says nothing the app does
/// not already say, so it is dropped instead of repeated.
fn core_message(body: &str) -> String {
    const GENERIC: &str = "An error occurred in the delay test";
    let Ok(serde_json::Value::Object(fields)) = serde_json::from_str::<serde_json::Value>(body)
    else {
        return String::new();
    };
    let Some(message) = fields.get("message").and_then(serde_json::Value::as_str) else {
        return String::new();
    };
    let message = message.trim();
    if message.is_empty() || message == GENERIC {
        return String::new();
    }
    message.to_string()
}

/// One proxy entry's measured history, as mihomo reports it.
#[derive(Deserialize)]
struct HistoryEntry {
    /// The measured delay in ms; a delay of zero means the node was not
    /// reached.
    #[serde(default)]
    delay: u64,
}

/// One proxy inside a provider, with the delay the core measured last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderProxy {
    /// The name the core knows the proxy by.
    pub name: String,
    /// Protocol type as mihomo reports it, e.g. `Vless`.
    pub kind: String,
    /// The last measured delay in ms, when the core has one.
    pub delay: Option<u64>,
    /// Whether the core considers the proxy alive.
    pub alive: bool,
    /// Whether the proxy can carry UDP traffic.
    pub udp: bool,
    /// Whether the proxy can carry XUDP traffic.
    pub xudp: bool,
}

/// One proxy provider of the running core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreProvider {
    /// The provider name, which is the subscription name.
    pub name: String,
    /// The proxies the provider holds.
    pub proxies: Vec<ProviderProxy>,
}

#[derive(Deserialize)]
struct ProvidersBody {
    providers: std::collections::BTreeMap<String, ProviderBody>,
}

#[derive(Deserialize)]
struct ProviderBody {
    #[serde(default)]
    name: String,
    #[serde(default)]
    proxies: Vec<ProviderProxyBody>,
}

impl ProviderBody {
    /// The provider this body describes.
    fn into_provider(self) -> CoreProvider {
        CoreProvider {
            name: self.name,
            proxies: self
                .proxies
                .into_iter()
                .map(|proxy| ProviderProxy {
                    name: proxy.name,
                    kind: proxy.kind,
                    delay: proxy
                        .history
                        .last()
                        .map(|history| history.delay)
                        .filter(|delay| *delay > 0),
                    alive: proxy.alive.unwrap_or(true),
                    udp: proxy.udp,
                    xudp: proxy.xudp,
                })
                .collect(),
        }
    }
}

#[derive(Deserialize)]
struct ProviderProxyBody {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    history: Vec<HistoryEntry>,
    #[serde(default)]
    alive: Option<bool>,
    /// Whether the proxy can carry UDP traffic.
    #[serde(default)]
    udp: bool,
    /// Whether the proxy can carry XUDP traffic.
    #[serde(default)]
    xudp: bool,
}

/// Parses the body of `GET /providers/proxies`. A body that is not the documented
/// `{"providers": {...}}` shape is an error, never an empty list.
pub fn parse_providers(body: &str) -> Result<Vec<CoreProvider>, DelayError> {
    let parsed: ProvidersBody =
        serde_json::from_str(body).map_err(|error| DelayError::BadResponse(error.to_string()))?;
    Ok(parsed
        .providers
        .into_iter()
        .map(|(key, provider)| {
            let mut provider = provider.into_provider();
            if provider.name.is_empty() {
                provider.name = key;
            }
            provider
        })
        .collect())
}

/// Lists the proxy providers of the running core.
/// Blocking; call it off the UI thread.
pub fn fetch_providers(controller: &Controller) -> Result<Vec<CoreProvider>, DelayError> {
    let mut url = controller.base.clone();
    url.set_path("/providers/proxies");
    let body = get(
        controller,
        url,
        Duration::from_millis(TEST_TIMEOUT_MS) + HTTP_MARGIN,
    )?;
    parse_providers(&body)
}

/// One proxy of the core, as `GET /proxies` describes it.
///
/// A node and a group are told apart by what the core writes ✓: a group has
/// members (`all`) ✓ and says which one it points at (`now`) ✓.
/// Every field is optional ✓, because the core does not write all of them
/// every time ✓.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreProxy {
    /// The name the core knows the proxy by.
    pub name: String,
    /// Protocol type as mihomo reports it, e.g. `Vless` or `Selector`.
    pub kind: String,
    /// The member the group points at right now.
    pub now: Option<String>,
    /// The member of the group that is pinned.
    pub fixed: Option<String>,
    /// The member the group falls back to when it has none.
    pub empty_fallback: Option<String>,
    /// The members of the group; a node has none.
    pub all: Vec<String>,
    /// The last measured delay in ms, when the core has one.
    pub delay: Option<u64>,
    /// Whether the core considers the proxy alive.
    pub alive: bool,
    /// Whether the proxy can carry UDP traffic.
    pub udp: bool,
    /// Whether the proxy can carry UDP over TCP traffic.
    pub uot: bool,
    /// Whether the proxy can carry XUDP traffic.
    pub xudp: bool,
    /// Whether the proxy can use TCP Fast Open.
    pub tfo: bool,
    /// Whether the proxy can carry MPTCP traffic.
    pub mptcp: bool,
    /// Whether the proxy can carry SMUX traffic.
    pub smux: bool,
    /// The proxy provider the node belongs to.
    pub provider: Option<String>,
}

impl CoreProxy {
    /// Whether the proxy is a group: it has members or points at one.
    ///
    /// A node points at nothing ✓, so a proxy without members and without a
    /// picked member is not a group ✓.
    pub fn is_group(&self) -> bool {
        !self.all.is_empty()
            || self.now.is_some()
            || self.fixed.is_some()
            || self.empty_fallback.is_some()
    }
}

/// A member name the core wrote; an empty one means it has no such member.
fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.is_empty())
}

/// One proxy of the core, as the answer of `GET /proxies` is written.
///
/// Every field is optional ✓: the core does not write all of them every time ✓.
#[derive(Deserialize)]
struct ProxyEntryBody {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    now: Option<String>,
    #[serde(default)]
    fixed: Option<String>,
    #[serde(default, rename = "emptyFallback")]
    empty_fallback: Option<String>,
    #[serde(default)]
    all: Vec<String>,
    #[serde(default)]
    history: Vec<HistoryEntry>,
    #[serde(default)]
    alive: Option<bool>,
    #[serde(default)]
    udp: bool,
    #[serde(default)]
    uot: bool,
    #[serde(default)]
    xudp: bool,
    #[serde(default)]
    tfo: bool,
    #[serde(default)]
    mptcp: bool,
    #[serde(default)]
    smux: bool,
    #[serde(default, rename = "provider-name")]
    provider: Option<String>,
}

impl ProxyEntryBody {
    /// The proxy this body describes.
    fn into_proxy(self, name: String) -> CoreProxy {
        CoreProxy {
            name,
            kind: self.kind,
            // The core writes an empty string when a group has no such
            // member (a url-test group without a pinned node has `"fixed": ""`),
            // so an empty value means there is no member at all.
            now: non_empty(self.now),
            fixed: non_empty(self.fixed),
            empty_fallback: non_empty(self.empty_fallback),
            all: self.all,
            // The last measurement is the one the core has now ✓, and a delay
            // of zero means the node was not reached ✓.
            delay: self
                .history
                .last()
                .map(|history| history.delay)
                .filter(|delay| *delay > 0),
            alive: self.alive.unwrap_or(true),
            udp: self.udp,
            uot: self.uot,
            xudp: self.xudp,
            tfo: self.tfo,
            mptcp: self.mptcp,
            smux: self.smux,
            provider: self.provider,
        }
    }
}

/// Parses the body of `GET /proxies`.
///
/// The core answers with the proxies under a `proxies` key ✓; a plain map of
/// proxies is read as well ✓. A body that is not a map of proxies is an
/// error ✓, never an empty list ✓.
pub fn parse_proxies(body: &str) -> Result<Vec<CoreProxy>, DelayError> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|error| DelayError::BadResponse(error.to_string()))?;
    let map = match value.get("proxies") {
        Some(inner) => inner.clone(),
        None => value,
    };
    let proxies: std::collections::HashMap<String, ProxyEntryBody> =
        serde_json::from_value(map).map_err(|error| DelayError::BadResponse(error.to_string()))?;
    Ok(proxies
        .into_iter()
        .map(|(name, proxy)| proxy.into_proxy(name))
        .collect())
}

/// Lists the proxies of the running core.
/// Blocking; call it off the UI thread.
pub fn fetch_proxies(controller: &Controller) -> Result<Vec<CoreProxy>, DelayError> {
    let mut url = controller.base.clone();
    url.set_path("/proxies");
    let body = get(
        controller,
        url,
        Duration::from_millis(TEST_TIMEOUT_MS) + HTTP_MARGIN,
    )?;
    parse_proxies(&body)
}

/// The member every group points at.
///
/// The core answers `GET /proxies` with every proxy it knows. A group (a
/// `Selector`) says which of its members it has picked, and that is what this
/// reads.
pub type Selections = std::collections::HashMap<String, String>;

/// The answer of `GET /proxies`, as far as the members of the groups go.
///
/// The core answers with every proxy it knows, and every proxy carries its
/// members and its history — but the exit of the machine is only the member
/// every group points at. So the answer is read on its own ✓: the other
/// fields are skipped on the way ✓, and nothing of them is kept ✓.
#[derive(Debug, PartialEq, Eq)]
struct SelectionAnswer {
    /// The member every group points at.
    selections: Selections,
}

/// One proxy of the core, as far as the member it points at goes.
///
/// The fields the core writes that are not read here are skipped by serde
/// itself ✓, and a skipped field is not put into memory ✓.
#[derive(Deserialize)]
struct SelectionBody {
    /// The member the group points at right now.
    #[serde(default)]
    now: Option<String>,
}

impl<'de> Deserialize<'de> for SelectionAnswer {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(SelectionVisitor)
    }
}

/// Reads the map of proxies of the answer of `GET /proxies`.
struct SelectionVisitor;

impl<'de> serde::de::Visitor<'de> for SelectionVisitor {
    type Value = SelectionAnswer;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a map of proxies")
    }

    fn visit_map<A>(self, mut map: A) -> Result<SelectionAnswer, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut selections = Selections::new();
        while let Some(name) = map.next_key::<String>()? {
            if name == "proxies" {
                // The core puts the proxies under a key of its own ✓.
                let inner = map.next_value::<std::collections::HashMap<String, SelectionBody>>()?;
                for (name, body) in inner {
                    if let Some(now) = body.now {
                        selections.insert(name, now);
                    }
                }
            } else {
                // A plain map of proxies is read as well ✓.
                let body = map.next_value::<SelectionBody>()?;
                if let Some(now) = body.now {
                    selections.insert(name, now);
                }
            }
        }
        Ok(SelectionAnswer { selections })
    }
}

/// Parses the body of `GET /proxies`.
///
/// The core answers with the proxies under a `proxies` key ✓; a plain map of
/// proxies is read as well ✓. Only the groups are of interest ✓, so the
/// proxies that point at nothing (a node) are left out ✓.
///
/// The answer is read on its own ✓: the members of every group and the
/// history of every node are skipped ✓ instead of being put into memory ✓ and
/// thrown away again ✓.
pub fn parse_selections(body: &str) -> Result<Selections, DelayError> {
    let answer: SelectionAnswer =
        serde_json::from_str(body).map_err(|error| DelayError::BadResponse(error.to_string()))?;
    Ok(answer.selections)
}

/// Reads the member every group of the running core points at.
/// Blocking; call it off the UI thread.
pub fn fetch_selections(controller: &Controller) -> Result<Selections, DelayError> {
    let mut url = controller.base.clone();
    url.set_path("/proxies");
    let body = get(
        controller,
        url,
        Duration::from_millis(TEST_TIMEOUT_MS) + HTTP_MARGIN,
    )?;
    parse_selections(&body)
}

/// The parts of the core's configuration the panel controls read and change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreConfigState {
    /// The mode the core is in (`rule`, `global` or `direct`), when it says.
    pub mode: Option<String>,
    /// Whether the TUN interface is on, when the core says.
    pub tun_enabled: Option<bool>,
}

/// Parses the body of `GET /configs`.
///
/// Only the two fields the panel controls show are read: the mode and whether
/// the TUN interface is on. A body that is not a JSON object is an error;
/// fields that are missing are reported as unknown rather than guessed.
pub fn parse_config(body: &str) -> Result<CoreConfigState, String> {
    let document: serde_json::Value =
        serde_json::from_str(body).map_err(|error| format!("核心配置响应无法解析：{error}"))?;
    if !document.is_object() {
        return Err("核心配置响应不是 JSON 对象".to_string());
    }
    let mode = document
        .get("mode")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let tun_enabled = document
        .get("tun")
        .and_then(|tun| tun.get("enable"))
        .and_then(serde_json::Value::as_bool);
    Ok(CoreConfigState { mode, tun_enabled })
}

/// The error the core reported in a response body, when it reported one.
fn config_error_detail(body: &str) -> String {
    let message = core_message(body);
    if message.is_empty() {
        body.trim().to_string()
    } else {
        message
    }
}

/// Sends a request to the controller and reads its status and body.
///
/// The local socket is the way the program talks to its own core; without one
/// the request goes to the controller address. The body is sent as it is as
/// JSON, so the core reads an object and not a JSON string.
fn send_controller_request(
    controller: &Controller,
    method: &str,
    url: Url,
    body: Option<&str>,
    timeout: Duration,
) -> Result<(u16, String), String> {
    let body = body.unwrap_or("");
    if let Some(endpoint) = &controller.local {
        return request_over_local_with(endpoint, &url, &controller.secret, timeout, method, body)
            .map_err(|error| match error {
                LocalError::NotRunning(_) => "无法连接核心（核心可能未运行）".to_string(),
                LocalError::Timeout(_) => "核心响应超时".to_string(),
                LocalError::Failed(detail) => detail,
            });
    }
    let method = reqwest::Method::from_bytes(method.as_bytes())
        .map_err(|error| format!("请求方法无效：{error}"))?;
    let client = Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|error| error.to_string())?;
    let mut request = client.request(method, url);
    if !controller.secret.is_empty() {
        request = request.bearer_auth(&controller.secret);
    }
    if !body.is_empty() {
        request = request
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
    }
    let response = request.send().map_err(|error| {
        if error.is_timeout() {
            "核心响应超时".to_string()
        } else if error.is_connect() {
            "无法连接核心（核心可能未运行）".to_string()
        } else {
            error.to_string()
        }
    })?;
    let status = response.status().as_u16();
    let body = response.text().unwrap_or_default();
    Ok((status, body))
}

/// Reads the mode and the TUN state of the running core.
///
/// Blocking; call it off the UI thread.
pub fn fetch_config(controller: &Controller) -> Result<CoreConfigState, String> {
    let mut url = controller.base.clone();
    url.set_path("/configs");
    let (status, body) =
        send_controller_request(controller, "GET", url, None, Duration::from_secs(5))?;
    if !(200..=299).contains(&status) {
        let detail = config_error_detail(&body);
        return Err(match status {
            401 | 403 => "controller 密钥不正确".to_string(),
            _ if detail.is_empty() => format!("读取核心配置失败：HTTP {status}"),
            _ => format!("读取核心配置失败：{detail}（HTTP {status}）"),
        });
    }
    parse_config(&body)
}

/// Reads the mode and the TUN state of the running core, from the controller
/// in the runtime configuration.
pub fn fetch_config_now() -> Result<CoreConfigState, String> {
    let path = crate::features::core_manager::runtime_config_path()
        .map_err(|error| format!("找不到运行时配置：{error}"))?;
    let controller = read_controller(&path)?;
    fetch_config(&controller)
}

/// Changes settings of the running core with `PATCH /configs`.
///
/// Blocking; call it off the UI thread.
pub fn patch_config(controller: &Controller, patch: &serde_json::Value) -> Result<(), String> {
    if !patch.is_object() {
        return Err("要修改的核心配置不是 JSON 对象".to_string());
    }
    let mut url = controller.base.clone();
    url.set_path("/configs");
    let body = patch.to_string();
    let (status, response) = send_controller_request(
        controller,
        "PATCH",
        url,
        Some(&body),
        Duration::from_secs(10),
    )?;
    if !(200..=299).contains(&status) {
        let detail = config_error_detail(&response);
        return Err(match status {
            401 | 403 => "controller 密钥不正确".to_string(),
            _ if detail.is_empty() => format!("核心没有收下设置：HTTP {status}"),
            _ => format!("核心没有收下设置：{detail}"),
        });
    }
    Ok(())
}

/// Switches the running core between `rule`, `global` and `direct`.
///
/// Blocking; call it off the UI thread.
pub fn set_mode(controller: &Controller, mode: &str) -> Result<(), String> {
    if !matches!(mode, "rule" | "global" | "direct") {
        return Err(format!("核心不支持这个模式：{mode}"));
    }
    patch_config(controller, &serde_json::json!({ "mode": mode }))
}

/// Turns the TUN interface of the running core on or off.
///
/// Blocking; call it off the UI thread.
pub fn set_tun_enabled(controller: &Controller, enabled: bool) -> Result<(), String> {
    patch_config(
        controller,
        &serde_json::json!({ "tun": { "enable": enabled } }),
    )
}

/// Reads what the core takes of memory right now.
///
/// Blocking; call it off the UI thread. The answer is the same as the one the
/// websocket of the memory sends ✓, so it is read the same way ✓.
pub fn fetch_memory(controller: &Controller) -> Result<String, DelayError> {
    let mut url = controller.base.clone();
    url.set_path("/memory");
    get(
        controller,
        url,
        Duration::from_millis(TEST_TIMEOUT_MS) + HTTP_MARGIN,
    )
}

/// Sends a GET request and returns the body when the core answers with success.
///
/// The local socket is the way the program talks to its own core: it needs no
/// network port, so the HTTP address of the controller is not used. The
/// network address is only for a core that was not started by the program.
fn get(controller: &Controller, url: Url, timeout: Duration) -> Result<String, DelayError> {
    if let Some(local) = &controller.local {
        let (status, body) = request_over_local(local, &url, &controller.secret, timeout)?;
        return match status {
            200..=299 => Ok(body),
            401 | 403 => Err(DelayError::Unauthorized),
            404 => Err(DelayError::NodeNotFound),
            code => Err(DelayError::Status(code)),
        };
    }
    let client = Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|error| DelayError::BadResponse(error.to_string()))?;
    let mut request = client.get(url);
    if !controller.secret.is_empty() {
        request = request.bearer_auth(&controller.secret);
    }
    let response = request.send().map_err(send_error)?;
    let status = response.status();
    let body = response
        .text()
        .map_err(|error| DelayError::BadResponse(error.to_string()))?;
    match status.as_u16() {
        200..=299 => Ok(body),
        401 | 403 => Err(DelayError::Unauthorized),
        404 => Err(DelayError::NodeNotFound),
        code => Err(DelayError::Status(code)),
    }
}

/// The HTTP request that is sent over the local socket.
///
/// It is a plain HTTP/1.1 GET with `Connection: close`, so the core closes the
/// connection when the answer is written and the response can be read to the
/// end.
/// The HTTP request that is sent over the local socket.
///
/// Only the tests look at it ✓.
#[cfg(test)]
fn local_request(url: &Url, secret: &str) -> String {
    local_request_with(url, secret, "GET", "")
}

/// The HTTP request that is sent over the local socket, with a method and a
/// body of its own.
fn local_request_with(url: &Url, secret: &str, method: &str, body: &str) -> String {
    let mut target = url.path().to_string();
    if let Some(query) = url.query() {
        target.push('?');
        target.push_str(query);
    }
    let mut request = format!(
        "{method} {target} HTTP/1.1\r\nHost: localhost\r\nAccept: */*\r\nConnection: close\r\n"
    );
    if !secret.is_empty() {
        request.push_str(&format!("Authorization: Bearer {secret}\r\n"));
    }
    if !body.is_empty() {
        request.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    // The headers end with an empty line ✓, so the body is read as the body
    // ✓ and not as another header ✓.
    request.push_str("\r\n");
    request.push_str(body);
    request.push_str("\r\n");
    request
}

/// Sends an HTTP request over the local socket and reads the answer.
fn request_over_local(
    endpoint: &LocalEndpoint,
    url: &Url,
    secret: &str,
    timeout: Duration,
) -> Result<(u16, String), LocalError> {
    request_over_local_with(endpoint, url, secret, timeout, "GET", "")
}

/// Sends an HTTP request with a method and a body of its own over the local
/// socket and reads the answer.
fn request_over_local_with(
    endpoint: &LocalEndpoint,
    url: &Url,
    secret: &str,
    timeout: Duration,
    method: &str,
    body: &str,
) -> Result<(u16, String), LocalError> {
    let request = local_request_with(url, secret, method, body);
    let response = match endpoint {
        // No Unix socket on Windows ✓: the endpoint can only be a pipe there ✓.
        #[cfg(not(unix))]
        LocalEndpoint::Unix(path) => {
            return Err(LocalError::NotRunning(format!(
                "这个系统上没有 Unix 套接字：{path}"
            )));
        }
        #[cfg(unix)]
        LocalEndpoint::Unix(path) => {
            use std::io::{Read, Write};
            let mut stream = std::os::unix::net::UnixStream::connect(path)
                .map_err(|error| LocalError::NotRunning(format!("无法连接本地套接字：{error}")))?;
            stream
                .set_read_timeout(Some(timeout))
                .map_err(|error| LocalError::Failed(error.to_string()))?;
            stream
                .set_write_timeout(Some(timeout))
                .map_err(|error| LocalError::Failed(error.to_string()))?;
            stream
                .write_all(request.as_bytes())
                .map_err(|error| LocalError::Failed(format!("发送请求失败：{error}")))?;
            let mut buffer = Vec::new();
            stream.read_to_end(&mut buffer).map_err(|error| {
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut
                {
                    LocalError::Timeout(format!("读取响应失败：{error}"))
                } else {
                    LocalError::Failed(format!("读取响应失败：{error}"))
                }
            })?;
            buffer
        }
        LocalEndpoint::Pipe(path) => {
            use std::io::{Read, Write};
            // The controller pipe of the core takes one caller at a time on
            // Windows. Two reads of the panel (the policy groups and the
            // controls) start together, so a pipe that is busy for a moment
            // is waited for instead of reported as a core that is not there.
            let deadline = std::time::Instant::now() + timeout;
            let mut pipe = loop {
                match std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(path)
                {
                    Ok(pipe) => break pipe,
                    Err(error)
                        if error.raw_os_error() == Some(231)
                            && std::time::Instant::now() < deadline =>
                    {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    Err(error) => {
                        return Err(LocalError::NotRunning(format!("无法连接本地管道：{error}")))
                    }
                }
            };
            pipe.write_all(request.as_bytes())
                .map_err(|error| LocalError::Failed(format!("发送请求失败：{error}")))?;
            pipe.flush()
                .map_err(|error| LocalError::Failed(error.to_string()))?;
            let mut buffer = Vec::new();
            pipe.read_to_end(&mut buffer)
                .map_err(|error| LocalError::Failed(format!("读取响应失败：{error}")))?;
            buffer
        }
    };
    parse_http_response(&response).map_err(LocalError::Failed)
}

/// Tells the core to read the runtime configuration again.
///
/// The file the program wrote ✓ is the one the core is told to read ✓, so a
/// change takes effect ✓.
///
/// A core that is not running ✓ has nothing to read ✓, so nothing is done
/// ✓.
pub fn reload_runtime_config() -> Result<(), String> {
    if !crate::features::core_manager::core_is_running() {
        return Ok(());
    }
    let path = crate::features::core_manager::runtime_config_path()
        .map_err(|error| format!("找不到运行时配置：{error}"))?;
    let controller = read_controller(&path)?;
    reload_config(&controller, &path)
}

/// Tells the core to read its configuration again.
///
/// The core reads the file at `path` ✓ and uses it from then on ✓.
pub fn reload_config(controller: &Controller, path: &std::path::Path) -> Result<(), String> {
    let mut url = controller.base.clone();
    url.set_path("/configs");
    url.set_query(Some("force=true"));
    let body = serde_json::json!({ "path": path.to_string_lossy() }).to_string();
    let (status, response) =
        send_controller_request(controller, "PUT", url, Some(&body), Duration::from_secs(10))?;
    if !(200..=299).contains(&status) {
        let detail = config_error_detail(&response);
        return Err(if detail.is_empty() {
            format!("内核没有收下新的配置：HTTP {status}")
        } else {
            format!("内核没有收下新的配置：{detail}")
        });
    }
    Ok(())
}

/// Tells the core that a group should use another member.
///
/// The core answers `PUT /proxies/{group}` with the member it should point
/// at ✓; from then on the traffic of that group goes through it ✓.
///
/// Blocking; call it off the UI thread.
pub fn select_member(controller: &Controller, group: &str, member: &str) -> Result<(), String> {
    let mut url = controller.base.clone();
    url.set_path(&format!("/proxies/{}", encode_uri_component(group)));
    let body = serde_json::json!({ "name": member }).to_string();
    let response = match &controller.local {
        Some(endpoint) => request_over_local_with(
            endpoint,
            &url,
            &controller.secret,
            Duration::from_secs(10),
            "PUT",
            &body,
        )
        .map_err(|error| error.message().to_string())?,
        None => {
            let client = Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .map_err(|error| error.to_string())?;
            let mut request = client.put(url);
            if !controller.secret.is_empty() {
                request = request.bearer_auth(&controller.secret);
            }
            let response = request
                .json(&body)
                .send()
                .map_err(|error| error.to_string())?;
            let status = response.status().as_u16();
            (status, response.text().unwrap_or_default())
        }
    };
    if response.0 >= 400 {
        return Err(format!("内核没有换成员：{}", response.1.trim()));
    }
    Ok(())
}

/// Tells the core to close one connection ✓.
///
/// The core answers `DELETE /connections/{id}` ✓; the connection is gone from
/// the next snapshot on ✓.
///
/// Blocking; call it off the UI thread.
pub fn close_connection(controller: &Controller, id: &str) -> Result<(), String> {
    let mut url = controller.base.clone();
    url.set_path(&format!("/connections/{}", encode_uri_component(id)));
    let response = match &controller.local {
        Some(endpoint) => request_over_local_with(
            endpoint,
            &url,
            &controller.secret,
            Duration::from_secs(10),
            "DELETE",
            "",
        )
        .map_err(|error| error.message().to_string())?,
        None => {
            let client = Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .map_err(|error| error.to_string())?;
            let mut request = client.delete(url);
            if !controller.secret.is_empty() {
                request = request.bearer_auth(&controller.secret);
            }
            let response = request.send().map_err(|error| error.to_string())?;
            let status = response.status().as_u16();
            (status, response.text().unwrap_or_default())
        }
    };
    if response.0 >= 400 {
        return Err(format!("内核没有断开这条连接：{}", response.1.trim()));
    }
    Ok(())
}

/// Closes one connection of the running core ✓.
pub fn close_connection_now(id: &str) -> Result<(), String> {
    let path = crate::features::core_manager::runtime_config_path()
        .map_err(|error| format!("找不到运行时配置：{error}"))?;
    let controller = read_controller(&path)?;
    close_connection(&controller, id)
}

/// Tells the core to close every connection it has ✓.
///
/// The core answers `DELETE /connections` ✓ — the batch interface next to
/// `DELETE /connections/{id}` ✓. The core walks its own table of connections
/// and closes each one itself ✓, so one request does the work of as many as
/// are open ✓, and a connection the program has not seen in a snapshot yet is
/// closed as well ✓.
///
/// What is open afterwards is matched by the rules again ✓.
///
/// Blocking; call it off the UI thread.
pub fn close_all_connections(controller: &Controller) -> Result<(), String> {
    let mut url = controller.base.clone();
    // No id: the whole table, not one row of it ✓.
    url.set_path("/connections");
    let response = match &controller.local {
        Some(endpoint) => request_over_local_with(
            endpoint,
            &url,
            &controller.secret,
            Duration::from_secs(10),
            "DELETE",
            "",
        )
        .map_err(|error| error.message().to_string())?,
        None => {
            let client = Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .map_err(|error| error.to_string())?;
            let mut request = client.delete(url);
            if !controller.secret.is_empty() {
                request = request.bearer_auth(&controller.secret);
            }
            let response = request.send().map_err(|error| error.to_string())?;
            let status = response.status().as_u16();
            (status, response.text().unwrap_or_default())
        }
    };
    if response.0 >= 400 {
        return Err(format!("内核没有断开全部连接：{}", response.1.trim()));
    }
    Ok(())
}

/// Closes every connection of the running core ✓.
pub fn close_all_connections_now() -> Result<(), String> {
    let path = crate::features::core_manager::runtime_config_path()
        .map_err(|error| format!("找不到运行时配置：{error}"))?;
    let controller = read_controller(&path)?;
    close_all_connections(&controller)
}

/// Reads the status code and the body of an HTTP response.
fn parse_http_response(response: &[u8]) -> Result<(u16, String), String> {
    let text = String::from_utf8_lossy(response);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "核心响应格式无效".to_string())?;
    let status_line = head.lines().next().unwrap_or_default();
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| "核心响应格式无效".to_string())?;
    let body = if head.to_lowercase().contains("transfer-encoding: chunked") {
        decode_chunked(body)
    } else {
        body.to_string()
    };
    Ok((status, body))
}

/// Decodes a chunked response body.
fn decode_chunked(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some((size, tail)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        if tail.len() < size {
            out.push_str(tail);
            break;
        }
        out.push_str(&tail[..size]);
        rest = tail[size..].trim_start_matches("\r\n");
    }
    out
}

fn send_error(error: reqwest::Error) -> DelayError {
    if error.is_timeout() {
        DelayError::Timeout
    } else if error.is_connect() {
        DelayError::CoreNotRunning
    } else {
        DelayError::BadResponse(error.to_string())
    }
}

/// Sends one GET to the controller and returns its status and body.
///
/// The local socket is the way the program talks to its own core; without one
/// the request goes to the controller address.
fn get_status_body(
    controller: &Controller,
    url: Url,
    timeout: Duration,
) -> Result<(StatusCode, String), DelayError> {
    if let Some(local) = &controller.local {
        let (status, body) = request_over_local(local, &url, &controller.secret, timeout)?;
        return Ok((status_code(status), body));
    }
    let client = Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|error| DelayError::BadResponse(error.to_string()))?;
    let mut request = client.get(url);
    if !controller.secret.is_empty() {
        request = request.bearer_auth(&controller.secret);
    }
    let response = request.send().map_err(send_error)?;
    let status = response.status();
    let body = response
        .text()
        .map_err(|error| DelayError::BadResponse(error.to_string()))?;
    Ok((status, body))
}

/// Tests one node through the running core, with the given test URL and timeout
/// (ms). Blocking; call it off the UI thread.
///
/// The node is tested through `GET /proxies/{name}/delay` first. The core keeps
/// the nodes of a provider out of its proxy list when the provider is not
/// inlined; when the proxy list does not know the node, `provider` names the
/// proxy provider it belongs to and the test falls back to the provider's own
/// health check.
pub fn test_node_delay(
    controller: &Controller,
    provider: Option<&str>,
    node: &str,
    test_url: &str,
    timeout_ms: u64,
) -> Result<u64, DelayError> {
    let timeout = delay_request_timeout(timeout_ms);
    let url = delay_url(controller, node, test_url, timeout_ms).map_err(DelayError::BadResponse)?;
    let (status, body) = get_status_body(controller, url, timeout)?;
    match parse_delay(status, &body) {
        Err(DelayError::NodeNotFound) => {
            let Some(provider) = provider else {
                return Err(DelayError::NodeNotFound);
            };
            let url = provider_delay_url(controller, provider, node, test_url, timeout_ms)
                .map_err(DelayError::BadResponse)?;
            let (status, body) = get_status_body(controller, url, timeout)?;
            parse_delay(status, &body)
        }
        other => other,
    }
}

/// Tests every member of one policy group through the running core.
///
/// `GET /group/{name}/delay` runs the test for all members at once; the answer
/// holds the members that answered. Blocking; call it off the UI thread.
pub fn test_group_delay(
    controller: &Controller,
    group: &str,
    test_url: &str,
    timeout_ms: u64,
) -> Result<std::collections::BTreeMap<String, u64>, DelayError> {
    let url = group_delay_url(controller, group, test_url, timeout_ms)
        .map_err(DelayError::BadResponse)?;
    let (status, body) = get_status_body(controller, url, delay_request_timeout(timeout_ms))?;
    parse_group_delay(status, &body)
}

/// Tests many nodes through `GET /proxies/{name}/delay`, a few at a time.
///
/// The answers come back in the order of `nodes`; one node that fails does not
/// keep the others from being tested. Blocking; call it off the UI thread.
pub fn test_nodes_delay(
    controller: &Controller,
    provider: Option<&str>,
    nodes: &[String],
    test_url: &str,
    timeout_ms: u64,
    parallel: usize,
) -> Vec<(String, Result<u64, DelayError>)> {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    if nodes.is_empty() {
        return Vec::new();
    }
    let next = AtomicUsize::new(0);
    let collected = std::sync::Mutex::new(Vec::with_capacity(nodes.len()));
    let workers = parallel.clamp(1, nodes.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Relaxed);
                if index >= nodes.len() {
                    break;
                }
                let result =
                    test_node_delay(controller, provider, &nodes[index], test_url, timeout_ms);
                collected
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .push((index, result));
            });
        }
    });
    let mut indexed = collected
        .into_inner()
        .unwrap_or_else(|error| error.into_inner());
    indexed.sort_by_key(|(index, _)| *index);
    indexed
        .into_iter()
        .map(|(index, result)| (nodes[index].clone(), result))
        .collect()
}

/// The status of a reply that came over the local socket.
fn status_code(code: u16) -> StatusCode {
    StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    /// The shipped default test URL, as in `src/config/default.yaml`.
    const DEFAULT_TEST_URL: &str = "https://www.gstatic.com/generate_204";

    fn controller(base: &str, secret: &str) -> Controller {
        Controller {
            base: Url::parse(base).unwrap(),
            secret: secret.to_string(),
            local: None,
        }
    }

    #[test]
    fn the_request_ends_the_headers_before_the_body() {
        let url = Url::parse("http://127.0.0.1:9090/configs?force=true").unwrap();
        let request = local_request_with(&url, "the-secret", "PUT", "{\"path\":\"a.yaml\"}");
        let (head, body) = request.split_once("\r\n\r\n").expect("the headers end");
        assert!(head.starts_with("PUT /configs?force=true HTTP/1.1"));
        assert!(head.contains("Authorization: Bearer the-secret"));
        assert!(head.contains("Content-Length: 17"));
        assert_eq!(body, "{\"path\":\"a.yaml\"}\r\n");
    }

    #[test]
    fn the_request_without_a_secret_is_read_as_well() {
        let url = Url::parse("http://127.0.0.1:9090/proxies").unwrap();
        let request = local_request_with(&url, "", "GET", "");
        let (head, body) = request.split_once("\r\n\r\n").expect("the headers end");
        assert!(!head.contains("Authorization"));
        assert_eq!(body, "\r\n");
    }

    #[test]
    fn the_member_every_group_points_at_is_read() {
        let body = r#"{"proxies":{
            "AI": {"type":"URLTest","now":"HK 01"},
            "HK 01": {"type":"Vless"},
            "DIRECT": {"type":"Direct"}
        }}"#;
        let selections = parse_selections(body).unwrap();
        assert_eq!(selections.get("AI"), Some(&"HK 01".to_string()));
        // A node points at nothing, so it is not a group.
        assert_eq!(selections.len(), 1);
    }

    #[test]
    fn a_plain_map_of_proxies_is_read_as_well() {
        let body = r#"{"媒体": {"type":"Selector","now":"HK香港"}}"#;
        let selections = parse_selections(body).unwrap();
        assert_eq!(selections.get("媒体"), Some(&"HK香港".to_string()));
    }

    #[test]
    fn an_answer_that_is_not_a_map_of_proxies_is_an_error() {
        assert!(parse_selections("not json").is_err());
        assert!(parse_selections("[1, 2, 3]").is_err());
    }

    /// The narrow road reads the members of the groups out of the answer of
    /// the core ✓, and it reads the same ones the wide road reads ✓.
    #[test]
    fn the_narrow_road_reads_the_same_members_as_the_wide_one() {
        let body = r#"{"proxies":{
            "AI": {"type":"URLTest","now":"HK 01","all":["HK 01","HK 02"],
                    "history":[{"time":"2024-01-01T00:00:00Z","delay":66}]},
            "HK 01": {"type":"Vless","udp":true},
            "DIRECT": {"type":"Direct"}
        }}"#;
        let wide: Selections = parse_proxies(body)
            .unwrap()
            .into_iter()
            .filter_map(|proxy| proxy.now.map(|now| (proxy.name, now)))
            .collect();
        assert_eq!(parse_selections(body).unwrap(), wide);
        assert_eq!(wide.len(), 1);
        assert_eq!(wide.get("AI"), Some(&"HK 01".to_string()));
    }

    /// The narrow road does not keep the members of the groups ✓, so the
    /// answer of a group with a thousand members is read as cheaply as the
    /// answer of a group with one ✓.
    #[test]
    fn the_narrow_road_does_not_keep_the_members_of_the_groups() {
        let members: Vec<String> = (0..1000).map(|number| format!("node {number}")).collect();
        let body = format!(
            r#"{{"proxies":{{"AI":{{"type":"Selector","now":"node 0","all":[{}]}}}}}}"#,
            members
                .iter()
                .map(|member| format!("\"{member}\""))
                .collect::<Vec<String>>()
                .join(",")
        );
        let selections = parse_selections(&body).unwrap();
        assert_eq!(selections.len(), 1);
        assert_eq!(selections.get("AI"), Some(&"node 0".to_string()));
    }

    /// The running configuration is read once ✓: the same file gives the same
    /// controller ✓, and a file that is written again is read again ✓.
    #[test]
    fn the_running_configuration_is_read_once() {
        let root = std::env::temp_dir().join(format!(
            "clashhub-controller-cache-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("runtime.yaml");
        std::fs::write(
            &path,
            "external-controller: 127.0.0.1:9090\nsecret: first\n",
        )
        .unwrap();
        let first = read_controller(&path).unwrap();
        assert_eq!(first.secret, "first");
        assert_eq!(first.base.as_str(), "http://127.0.0.1:9090/");

        // The same file gives the same controller ✓.
        let again = read_controller(&path).unwrap();
        assert_eq!(again, first);

        // The file is written again ✓: the controller follows it ✓.
        std::fs::write(
            &path,
            "external-controller: 127.0.0.1:9091\nsecret: second one\n",
        )
        .unwrap();
        let second = read_controller(&path).unwrap();
        assert_eq!(second.secret, "second one");
        assert_eq!(second.base.as_str(), "http://127.0.0.1:9091/");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn every_field_of_a_proxy_is_read() {
        let body = r#"{"proxies":{
            "HK 01": {"name":"HK 01","type":"Vless","udp":true,"uot":true,"xudp":false,
                      "tfo":true,"mptcp":false,"smux":true,"alive":true,
                      "history":[{"time":"2024-01-01T00:00:00Z","delay":66}],
                      "provider-name":"白月光"}
        }}"#;
        let proxies = parse_proxies(body).unwrap();
        assert_eq!(proxies.len(), 1);
        let proxy = &proxies[0];
        assert_eq!(proxy.name, "HK 01");
        assert_eq!(proxy.kind, "Vless");
        assert!(proxy.udp);
        assert!(proxy.uot);
        assert!(!proxy.xudp);
        assert!(proxy.tfo);
        assert!(!proxy.mptcp);
        assert!(proxy.smux);
        assert!(proxy.alive);
        assert_eq!(proxy.delay, Some(66));
        assert_eq!(proxy.provider.as_deref(), Some("白月光"));
        assert!(proxy.now.is_none(), "a node points at nothing");
        assert!(!proxy.is_group());
    }

    #[test]
    fn a_group_says_what_it_points_at_and_what_it_holds() {
        let body = r#"{"proxies":{
            "AI": {"type":"Selector","now":"HK 01","fixed":"HK 02",
                   "emptyFallback":"DIRECT","all":["HK 01","HK 02","DIRECT"],
                   "history":[{"time":"t","delay":88}]}
        }}"#;
        let proxies = parse_proxies(body).unwrap();
        assert_eq!(proxies.len(), 1);
        let group = &proxies[0];
        assert_eq!(group.kind, "Selector");
        assert_eq!(group.now.as_deref(), Some("HK 01"));
        assert_eq!(group.fixed.as_deref(), Some("HK 02"));
        assert_eq!(group.empty_fallback.as_deref(), Some("DIRECT"));
        assert_eq!(group.all, ["HK 01", "HK 02", "DIRECT"]);
        assert_eq!(group.delay, Some(88));
        assert!(group.is_group());
    }

    #[test]
    fn an_empty_selection_of_the_core_is_read_as_no_member() {
        let body = r#"{"proxies":{
            "香港": {"type":"URLTest","now":"HK 01","fixed":"","all":["HK 01","HK 02"]},
            "直连组": {"type":"Selector","now":"","fixed":"","emptyFallback":"DIRECT","all":["DIRECT"]}
        }}"#;
        let mut proxies = parse_proxies(body).unwrap();
        proxies.sort_by(|left, right| left.name.cmp(&right.name));
        let url_test = proxies.iter().find(|proxy| proxy.name == "香港").unwrap();
        assert_eq!(url_test.now.as_deref(), Some("HK 01"));
        assert!(url_test.fixed.is_none(), "an empty fixed is no fixed node");
        let selector = proxies.iter().find(|proxy| proxy.name == "直连组").unwrap();
        assert!(selector.now.is_none());
        assert!(selector.fixed.is_none());
        assert_eq!(selector.empty_fallback.as_deref(), Some("DIRECT"));
    }

    #[test]
    fn a_proxy_without_fields_does_not_make_the_answer_fail() {
        let body = r#"{"proxies":{"HK 01": {}}}"#;
        let proxies = parse_proxies(body).unwrap();
        assert_eq!(proxies.len(), 1);
        let proxy = &proxies[0];
        assert_eq!(proxy.name, "HK 01");
        assert_eq!(proxy.kind, "");
        assert!(proxy.now.is_none());
        assert!(proxy.fixed.is_none());
        assert!(proxy.empty_fallback.is_none());
        assert!(proxy.all.is_empty());
        assert!(proxy.delay.is_none());
        assert!(proxy.alive, "the core does not say the proxy is dead");
        assert!(!proxy.udp);
        assert!(proxy.provider.is_none());
        assert!(!proxy.is_group());
    }

    #[test]
    fn a_plain_map_of_proxies_is_read_by_the_parser_as_well() {
        let body = r#"{"媒体": {"type":"Selector","now":"HK香港"}}"#;
        let proxies = parse_proxies(body).unwrap();
        assert_eq!(proxies.len(), 1);
        assert_eq!(proxies[0].name, "媒体");
        assert_eq!(proxies[0].now.as_deref(), Some("HK香港"));
    }

    #[test]
    fn the_delay_is_the_last_measurement_of_the_proxy() {
        let body = r#"{"proxies":{
            "a": {"type":"Vless","history":[{"delay":10},{"delay":20}]},
            "b": {"type":"Vless","history":[{"delay":30},{"delay":0}]},
            "c": {"type":"Vless","history":[]}
        }}"#;
        let mut proxies = parse_proxies(body).unwrap();
        proxies.sort_by(|left, right| left.name.cmp(&right.name));
        assert_eq!(proxies[0].delay, Some(20));
        assert_eq!(
            proxies[1].delay, None,
            "a delay of zero means the node was not reached"
        );
        assert_eq!(proxies[2].delay, None);
    }

    #[test]
    fn fetch_proxies_sends_the_secret_and_parses_the_list() {
        let body = r#"{"proxies":{"HK 01":{"name":"HK 01","type":"Vless","alive":true,"history":[{"time":"t","delay":66}]}}}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let leaked: &'static str = Box::leak(response.into_boxed_str());
        let (port, requests) = serve_once(leaked);
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        let proxies = fetch_proxies(&base).unwrap();
        assert_eq!(proxies.len(), 1);
        assert_eq!(proxies[0].name, "HK 01");
        assert_eq!(proxies[0].delay, Some(66));
        let request = requests.recv().unwrap();
        assert!(request.starts_with("GET /proxies HTTP/1.1"), "{request}");
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer s3cret"),
            "{request}"
        );
    }

    #[test]
    fn fetch_proxies_with_no_core_reports_core_not_running() {
        let port = closed_port();
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(fetch_proxies(&base), Err(DelayError::CoreNotRunning));
    }

    #[test]
    fn controller_defaults_to_mihomo_address_without_secret() {
        let parsed = controller_from_str("mode: rule\n").unwrap();
        assert_eq!(parsed.base.as_str(), "http://127.0.0.1:9090/");
        assert_eq!(parsed.secret, "");
    }

    #[test]
    fn controller_reads_address_and_secret() {
        let parsed =
            controller_from_str("external-controller: 127.0.0.1:19090\nsecret: token\n").unwrap();
        assert_eq!(parsed.base.as_str(), "http://127.0.0.1:19090/");
        assert_eq!(parsed.secret, "token");
    }

    #[test]
    fn wildcard_listen_address_is_reached_through_loopback() {
        assert_eq!(
            controller_from_str("external-controller: 0.0.0.0:9090\n")
                .unwrap()
                .base
                .as_str(),
            "http://127.0.0.1:9090/"
        );
        assert_eq!(
            controller_from_str("external-controller: \"[::]:9090\"\n")
                .unwrap()
                .base
                .as_str(),
            "http://127.0.0.1:9090/"
        );
    }

    #[test]
    fn invalid_controller_fields_are_errors_not_guesses() {
        assert!(controller_from_str("secret: [a]\n").is_err());
    }

    /// The address of the controller is the user's ✓, so a wrong one does not
    /// keep the program from reaching its core ✓: the default address is used ✓.
    #[test]
    fn a_wrong_address_does_not_keep_the_program_from_its_core() {
        let parsed = controller_from_str("external-controller: [1, 2]\n").unwrap();
        assert_eq!(parsed.base.as_str(), "http://127.0.0.1:9090/");
        let parsed = controller_from_str("external-controller: \"not a url at all\"\n").unwrap();
        assert_eq!(parsed.base.as_str(), "http://127.0.0.1:9090/");
    }

    #[test]
    fn numeric_secret_is_read_as_text() {
        assert_eq!(
            controller_from_str("secret: 12345\n").unwrap().secret,
            "12345"
        );
    }

    /// Expected paths and queries, generated by Node's WHATWG `URL` and
    /// `encodeURIComponent` (Node 22). These are the reference for the rules above.
    #[test]
    fn matches_the_whatwg_reference_output() {
        let base = controller("http://127.0.0.1:9090/", "");
        let cases = [
            (
                "白月光 HK/01 #2",
                "/proxies/%E7%99%BD%E6%9C%88%E5%85%89%20HK%2F01%20%232/delay",
            ),
            ("a?b=c&d", "/proxies/a%3Fb%3Dc%26d/delay"),
            ("100% sure", "/proxies/100%25%20sure/delay"),
            ("a+b", "/proxies/a%2Bb/delay"),
            ("a.b/..", "/proxies/a.b%2F../delay"),
            ("...", "/proxies/.../delay"),
            ("香港 01", "/proxies/%E9%A6%99%E6%B8%AF%2001/delay"),
        ];
        for (name, expected) in cases {
            let url = delay_url(&base, name, DEFAULT_TEST_URL, TEST_TIMEOUT_MS).unwrap();
            assert_eq!(url.path(), expected, "node {name:?}");
        }
    }

    #[test]
    fn query_matches_the_whatwg_reference_output() {
        let base = controller("http://127.0.0.1:9090/", "");
        let url = delay_url(
            &base,
            "x",
            "https://www.gstatic.com/generate_204?a=1&b=2",
            TEST_TIMEOUT_MS,
        )
        .unwrap();
        assert_eq!(
            url.query(),
            Some("url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204%3Fa%3D1%26b%3D2&timeout=5000")
        );
    }

    #[test]
    fn encode_uri_component_leaves_the_same_bytes_raw_as_the_reference() {
        let raw: String = (0u8..128)
            .map(char::from)
            .filter(|c| encode_uri_component(&c.to_string()) == c.to_string())
            .collect();
        assert_eq!(
            raw,
            "!'()*-.0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz~"
        );
    }

    #[test]
    fn dot_and_dot_dot_names_are_refused_not_sent_to_the_wrong_path() {
        let base = controller("http://127.0.0.1:9090/", "");
        assert!(delay_url(&base, ".", DEFAULT_TEST_URL, TEST_TIMEOUT_MS).is_err());
        assert!(delay_url(&base, "..", DEFAULT_TEST_URL, TEST_TIMEOUT_MS).is_err());
    }

    #[test]
    fn node_name_is_one_encoded_path_segment() {
        let base = controller("http://127.0.0.1:9090/", "");
        let name = "白月光 HK/01 #2";
        let url = delay_url(&base, name, DEFAULT_TEST_URL, TEST_TIMEOUT_MS).unwrap();
        let segments: Vec<String> = url.path_segments().unwrap().map(str::to_string).collect();
        assert_eq!(
            segments.len(),
            3,
            "a slash in the name must not add a segment"
        );
        assert_eq!(segments[0], "proxies");
        assert_eq!(segments[2], "delay");
        assert_eq!(percent_decode(&segments[1]), name);
    }

    #[test]
    fn delay_query_carries_test_url_and_timeout() {
        let base = controller("http://127.0.0.1:9090/", "");
        let url = delay_url(&base, "node", "https://example.com/204", TEST_TIMEOUT_MS).unwrap();
        let query: Vec<(String, String)> = url
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        assert_eq!(
            query,
            [
                ("url".to_string(), "https://example.com/204".to_string()),
                ("timeout".to_string(), "5000".to_string()),
            ]
        );
    }

    #[test]
    fn parses_providers_with_latest_history_delay() {
        let body = r#"{"providers": {
            "白月光": {
                "name": "白月光", "type": "Proxy", "vehicleType": "Inline", "testUrl": "https://example.com/204",
                "proxies": [
                    {"name": "HK 01", "type": "Vless", "alive": true, "history": [{"time": "t1", "delay": 80}, {"time": "t2", "delay": 95}]},
                    {"name": "HK 02", "type": "Shadowsocks", "alive": true, "history": []},
                    {"name": "HK 03", "type": "Vless", "alive": false, "history": [{"time": "t3", "delay": 0}]}
                ]
            },
            "default": {"name": "default", "type": "Proxy", "vehicleType": "Compatible", "proxies": []}
        }}"#;
        let mut providers = parse_providers(body).unwrap();
        providers.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(providers.len(), 2);
        assert_eq!(providers[0].name, "default");
        let group = providers
            .iter()
            .find(|provider| provider.name == "白月光")
            .unwrap();
        assert_eq!(group.proxies.len(), 3);
        assert_eq!(group.proxies[0].name, "HK 01");
        assert_eq!(group.proxies[0].kind, "Vless");
        assert_eq!(group.proxies[0].delay, Some(95));
        assert_eq!(
            group.proxies[1].delay, None,
            "empty history means not tested"
        );
        assert!(group.proxies[1].alive);
        assert_eq!(group.proxies[2].delay, None);
        assert!(!group.proxies[2].alive);
    }

    #[test]
    fn the_capabilities_of_a_node_are_read() {
        let body = r#"{"providers": {
            "白月光": {
                "name": "白月光", "type": "Proxy", "vehicleType": "Inline",
                "proxies": [
                    {"name": "HK 01", "type": "Vless", "udp": true, "xudp": true},
                    {"name": "HK 02", "type": "Vmess"}
                ]
            }
        }}"#;
        let providers = parse_providers(body).unwrap();
        let group = &providers[0];
        assert!(group.proxies[0].udp);
        assert!(group.proxies[0].xudp);
        assert!(
            !group.proxies[1].udp && !group.proxies[1].xudp,
            "a core that does not report the fields means no capability"
        );
    }

    #[test]
    fn a_provider_without_a_name_falls_back_to_its_key() {
        let body = r#"{"providers": {"白月光": {"proxies": []}}}"#;
        let providers = parse_providers(body).unwrap();
        assert_eq!(providers[0].name, "白月光");
    }

    #[test]
    fn empty_providers_object_is_an_empty_list_not_an_error() {
        assert_eq!(parse_providers(r#"{"providers": {}}"#), Ok(Vec::new()));
    }

    #[test]
    fn providers_body_of_the_wrong_shape_is_an_error() {
        assert!(matches!(
            parse_providers("{}"),
            Err(DelayError::BadResponse(_))
        ));
        assert!(matches!(
            parse_providers(r#"{"providers": []}"#),
            Err(DelayError::BadResponse(_))
        ));
    }

    /// Closing a connection is a DELETE on the connection ✓, with the key ✓.
    #[test]
    fn closing_a_connection_asks_the_core_to_drop_it() {
        let (port, requests) = serve_once("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        assert_eq!(close_connection(&base, "abc-123"), Ok(()));
        let request = requests.recv().unwrap();
        assert_eq!(
            request.lines().next().unwrap(),
            "DELETE /connections/abc-123 HTTP/1.1"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer s3cret"),
            "{request}"
        );
    }

    /// Closing every connection is one DELETE on the table ✓, with no key in
    /// it ✓: the core walks its own table ✓, so the program does not have to
    /// send a request per row ✓.
    #[test]
    fn closing_every_connection_asks_the_core_to_drop_them_all() {
        let (port, requests) = serve_once("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        assert_eq!(close_all_connections(&base), Ok(()));
        let request = requests.recv().unwrap();
        assert_eq!(
            request.lines().next().unwrap(),
            "DELETE /connections HTTP/1.1"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer s3cret"),
            "{request}"
        );
        // Nothing goes along with the request ✓: no id ✓, no body ✓.
        assert!(
            !request.to_ascii_lowercase().contains("content-length"),
            "{request}"
        );
    }

    /// A core that refuses the request is not taken for a core that closed
    /// everything ✓.
    #[test]
    fn a_refused_close_of_every_connection_says_so() {
        let body = r#"{"message":"boom"}"#;
        let response = format!(
            "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let leaked: &'static str = Box::leak(response.into_boxed_str());
        let (port, _requests) = serve_once(leaked);
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        let error = close_all_connections(&base).unwrap_err();
        assert!(error.contains("全部连接"), "{error}");
        assert!(error.contains("boom"), "{error}");
    }

    #[test]
    fn the_local_endpoint_is_read_from_the_runtime_configuration() {
        let parsed = controller_from_str(
            "external-controller: 127.0.0.1:9091\nexternal-controller-unix: /tmp/mihomo.sock\n",
        )
        .unwrap();
        #[cfg(not(windows))]
        assert_eq!(
            parsed.local,
            Some(LocalEndpoint::Unix("/tmp/mihomo.sock".to_string()))
        );
        #[cfg(windows)]
        assert!(parsed.local.is_none(), "windows uses the named pipe");
    }

    #[test]
    fn a_runtime_configuration_without_a_socket_has_no_local_endpoint() {
        let parsed = controller_from_str("external-controller: 127.0.0.1:9091\n").unwrap();
        assert_eq!(parsed.local, None);
    }

    #[test]
    fn an_http_response_is_read_into_its_status_and_body() {
        let response = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\n\r\n{\"delay\": 88}";
        let (status, body) = parse_http_response(response).unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, "{\"delay\": 88}");
    }

    #[test]
    fn a_chunked_response_is_decoded() {
        let response =
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
        let (status, body) = parse_http_response(response).unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, "hello");
    }

    #[test]
    fn a_response_without_a_status_line_is_an_error() {
        assert!(parse_http_response(b"not http").is_err());
        assert!(parse_http_response(b"HTTP/1.1\r\n\r\n").is_err());
    }

    #[test]
    fn a_request_over_the_socket_carries_the_path_and_the_secret() {
        let url =
            Url::parse("http://127.0.0.1:9090/proxies/HK%2001/delay?url=x&timeout=5000").unwrap();
        let request = local_request(&url, "s3cret");
        assert!(request.starts_with("GET /proxies/HK%2001/delay?url=x&timeout=5000 HTTP/1.1\r\n"));
        assert!(request.contains("Authorization: Bearer s3cret\r\n"));
        assert!(request.contains("Connection: close\r\n"));
        assert!(request.ends_with("\r\n\r\n"));
    }

    #[test]
    fn a_request_without_a_secret_has_no_authorization_header() {
        let url = Url::parse("http://127.0.0.1:9090/version").unwrap();
        let request = local_request(&url, "");
        assert!(!request.contains("Authorization"));
    }

    #[test]
    fn success_body_yields_the_delay() {
        assert_eq!(parse_delay(StatusCode::OK, r#"{"delay": 120}"#), Ok(120));
    }

    #[test]
    fn zero_delay_means_unreachable() {
        assert_eq!(
            parse_delay(StatusCode::OK, r#"{"delay": 0}"#),
            Err(DelayError::Unreachable)
        );
    }

    #[test]
    fn malformed_success_body_is_reported_not_guessed() {
        assert!(matches!(
            parse_delay(StatusCode::OK, "not json"),
            Err(DelayError::BadResponse(_))
        ));
        assert!(matches!(
            parse_delay(StatusCode::OK, r#"{"latency": 3}"#),
            Err(DelayError::BadResponse(_))
        ));
    }

    #[test]
    fn error_statuses_map_to_specific_reasons() {
        assert_eq!(
            parse_delay(StatusCode::UNAUTHORIZED, ""),
            Err(DelayError::Unauthorized)
        );
        assert_eq!(
            parse_delay(StatusCode::FORBIDDEN, ""),
            Err(DelayError::Unauthorized)
        );
        assert_eq!(
            parse_delay(StatusCode::NOT_FOUND, ""),
            Err(DelayError::NodeNotFound)
        );
        assert_eq!(
            parse_delay(StatusCode::GATEWAY_TIMEOUT, ""),
            Err(DelayError::Timeout)
        );
        assert_eq!(
            parse_delay(StatusCode::INTERNAL_SERVER_ERROR, ""),
            Err(DelayError::Status(500))
        );
    }

    #[test]
    fn a_node_of_a_provider_is_addressed_through_the_provider() {
        let base = controller("http://127.0.0.1:9090/", "");
        let url = provider_delay_url(&base, "白月光", "HK 01", DEFAULT_TEST_URL, 5000).unwrap();
        assert_eq!(
            url.path(),
            "/providers/proxies/%E7%99%BD%E6%9C%88%E5%85%89/HK%2001/healthcheck"
        );
        assert_eq!(
            url.query(),
            Some("url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000")
        );
    }

    #[test]
    fn a_node_is_tested_through_the_proxy_list_first() {
        let (port, requests) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\nConnection: close\r\n\r\n{\"delay\": 88}",
        );
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(
            test_node_delay(
                &base,
                Some("白月光"),
                "HK 01",
                DEFAULT_TEST_URL,
                TEST_TIMEOUT_MS
            ),
            Ok(88)
        );
        let request = requests.recv().unwrap();
        let line = request.lines().next().unwrap();
        assert_eq!(
            line,
            "GET /proxies/HK%2001/delay?url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000 HTTP/1.1"
        );
    }

    #[test]
    fn a_node_only_in_a_provider_falls_back_to_the_provider() {
        use std::io::{Read, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let answers: Vec<String> = vec![
                "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"message\":\"Resource not found\"}".to_string(),
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\nConnection: close\r\n\r\n{\"delay\": 88}".to_string(),
            ];
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 4096];
                let length = stream.read(&mut buffer).unwrap();
                let _ = tx.send(String::from_utf8_lossy(&buffer[..length]).into_owned());
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(
            test_node_delay(
                &base,
                Some("白月光"),
                "HK 01",
                DEFAULT_TEST_URL,
                TEST_TIMEOUT_MS
            ),
            Ok(88)
        );
        let first = rx.recv().unwrap();
        assert_eq!(
            first.lines().next().unwrap(),
            "GET /proxies/HK%2001/delay?url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000 HTTP/1.1"
        );
        let second = rx.recv().unwrap();
        assert_eq!(
            second.lines().next().unwrap(),
            "GET /providers/proxies/%E7%99%BD%E6%9C%88%E5%85%89/HK%2001/healthcheck?url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000 HTTP/1.1"
        );
    }

    #[test]
    fn a_group_test_asks_the_group_interface_with_every_part_encoded() {
        let base = controller("http://127.0.0.1:9090/", "");
        let url = group_delay_url(&base, "香港 01", DEFAULT_TEST_URL, 5000).unwrap();
        assert_eq!(url.path(), "/group/%E9%A6%99%E6%B8%AF%2001/delay");
        assert_eq!(
            url.query(),
            Some("url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000")
        );
        assert!(group_delay_url(&base, "..", DEFAULT_TEST_URL, 5000).is_err());
    }

    #[test]
    fn a_group_answer_keeps_the_members_that_answered() {
        let map = parse_group_delay(StatusCode::OK, r#"{"HK 01": 88, "HK 02": 0, "HK 03": 140}"#)
            .unwrap();
        assert_eq!(map.get("HK 01"), Some(&88));
        assert_eq!(map.get("HK 03"), Some(&140));
        assert_eq!(map.len(), 2, "a zero delay is not a measured delay");
    }

    #[test]
    fn a_group_where_every_member_failed_is_an_empty_result_not_a_timeout() {
        let body = r#"{"message":"get delay: all proxies timeout"}"#;
        assert_eq!(
            parse_group_delay(StatusCode::GATEWAY_TIMEOUT, body),
            Ok(std::collections::BTreeMap::new())
        );
        let other = parse_group_delay(StatusCode::GATEWAY_TIMEOUT, r#"{"message":"gateway"}"#);
        assert_eq!(other, Err(DelayError::Timeout));
    }

    #[test]
    fn group_error_statuses_map_to_specific_reasons() {
        assert_eq!(
            parse_group_delay(StatusCode::NOT_FOUND, ""),
            Err(DelayError::GroupNotFound)
        );
        assert_eq!(
            parse_group_delay(StatusCode::UNAUTHORIZED, ""),
            Err(DelayError::Unauthorized)
        );
        assert_eq!(
            parse_group_delay(StatusCode::BAD_REQUEST, ""),
            Err(DelayError::BadRequest(String::new()))
        );
        assert_eq!(
            parse_group_delay(StatusCode::SERVICE_UNAVAILABLE, ""),
            Err(DelayError::TestFailed(String::new()))
        );
        assert!(matches!(
            parse_group_delay(StatusCode::OK, "not json"),
            Err(DelayError::BadResponse(_))
        ));
        assert!(DelayError::GroupNotFound.message().contains("策略组"));
    }

    #[test]
    fn a_group_test_reads_the_answer_of_the_group_interface() {
        let body = r#"{"HK 01": 88, "HK 02": 140}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let leaked: &'static str = Box::leak(response.into_boxed_str());
        let (port, requests) = serve_once(leaked);
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        let delays = test_group_delay(&base, "香港", DEFAULT_TEST_URL, TEST_TIMEOUT_MS).unwrap();
        assert_eq!(delays.get("HK 01"), Some(&88));
        assert_eq!(delays.get("HK 02"), Some(&140));
        let request = requests.recv().unwrap();
        assert_eq!(
            request.lines().next().unwrap(),
            "GET /group/%E9%A6%99%E6%B8%AF/delay?url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000 HTTP/1.1"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer s3cret"),
            "{request}"
        );
    }

    #[test]
    fn many_nodes_are_tested_in_order_and_one_failure_does_not_stop_the_rest() {
        use std::io::{Read, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let ok_body = r#"{"delay": 42}"#;
            let ok = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                ok_body.len(),
                ok_body
            );
            let bad_body = r#"{"message":"An error occurred in the delay test"}"#;
            let bad = format!(
                "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                bad_body.len(),
                bad_body
            );
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 4096];
                let length = stream.read(&mut buffer).unwrap();
                let request = String::from_utf8_lossy(&buffer[..length]).into_owned();
                let response = if request.starts_with("GET /proxies/bad/") {
                    &bad
                } else {
                    &ok
                };
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        let nodes = vec!["a".to_string(), "bad".to_string(), "c".to_string()];
        let results = test_nodes_delay(&base, None, &nodes, DEFAULT_TEST_URL, TEST_TIMEOUT_MS, 2);
        let names: Vec<&str> = results.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, vec!["a", "bad", "c"]);
        assert_eq!(results[0].1, Ok(42));
        assert_eq!(results[1].1, Err(DelayError::TestFailed(String::new())));
        assert_eq!(results[2].1, Ok(42));
    }

    #[test]
    fn a_failed_test_is_reported_as_a_test_failure_not_a_status_code() {
        let body = r#"{"message":"An error occurred in the delay test"}"#;
        assert_eq!(
            parse_delay(StatusCode::SERVICE_UNAVAILABLE, body),
            Err(DelayError::TestFailed(String::new()))
        );
        let message = DelayError::TestFailed(String::new()).message();
        assert!(message.contains("测试 URL"), "{message}");
        assert!(message.contains("interface-name"), "{message}");
        assert!(!message.contains("503"), "{message}");
    }

    #[test]
    fn the_core_explanation_is_kept_when_it_says_something() {
        let body = r#"{"message":"dial tcp: no such network interface"}"#;
        assert_eq!(
            parse_delay(StatusCode::SERVICE_UNAVAILABLE, body),
            Err(DelayError::TestFailed(
                "dial tcp: no such network interface".to_string()
            ))
        );
        let message =
            DelayError::TestFailed("dial tcp: no such network interface".to_string()).message();
        assert!(message.contains("no such network interface"), "{message}");
    }

    #[test]
    fn a_body_without_a_usable_message_is_not_shown() {
        assert_eq!(
            parse_delay(StatusCode::SERVICE_UNAVAILABLE, "not json"),
            Err(DelayError::TestFailed(String::new()))
        );
        assert_eq!(
            parse_delay(StatusCode::SERVICE_UNAVAILABLE, r#"{"message":""}"#),
            Err(DelayError::TestFailed(String::new()))
        );
    }

    #[test]
    fn a_refused_request_is_reported_as_a_bad_request() {
        assert_eq!(
            parse_delay(StatusCode::BAD_REQUEST, ""),
            Err(DelayError::BadRequest(String::new()))
        );
        let message = DelayError::BadRequest(String::new()).message();
        assert!(message.contains("超时"), "{message}");
    }

    /// Decodes `%XX` escapes in a path segment, enough to check what was sent.
    fn percent_decode(segment: &str) -> String {
        let bytes = segment.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut index = 0;
        while index < bytes.len() {
            if bytes[index] == b'%' {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap();
                out.push(u8::from_str_radix(hex, 16).unwrap());
                index += 3;
            } else {
                out.push(bytes[index]);
                index += 1;
            }
        }
        String::from_utf8(out).unwrap()
    }

    /// A port that was free a moment ago. Nothing listens on it, so connecting fails.
    fn closed_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }

    #[test]
    fn stopped_core_is_reported_as_core_not_running() {
        let port = closed_port();
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(
            test_node_delay(&base, None, "node", DEFAULT_TEST_URL, TEST_TIMEOUT_MS),
            Err(DelayError::CoreNotRunning)
        );
    }

    /// Serves one canned HTTP response and returns the request line and auth header.
    fn serve_once(response: &'static str) -> (u16, std::sync::mpsc::Receiver<String>) {
        use std::io::{Read, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let length = stream.read(&mut buffer).unwrap();
            let _ = tx.send(String::from_utf8_lossy(&buffer[..length]).into_owned());
            stream.write_all(response.as_bytes()).unwrap();
        });
        (port, rx)
    }

    #[test]
    fn sends_bearer_secret_and_reads_the_delay() {
        let (port, requests) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\nConnection: close\r\n\r\n{\"delay\": 88}",
        );
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        assert_eq!(
            test_node_delay(&base, None, "HK 01", DEFAULT_TEST_URL, TEST_TIMEOUT_MS),
            Ok(88)
        );
        let request = requests.recv().unwrap();
        let line = request.lines().next().unwrap();
        assert_eq!(
            line,
            "GET /proxies/HK%2001/delay?url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000 HTTP/1.1"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer s3cret"),
            "{request}"
        );
    }

    #[test]
    fn fetch_providers_sends_the_secret_and_parses_the_list() {
        let body = r#"{"providers":{"白月光":{"name":"白月光","type":"Proxy","vehicleType":"Inline","proxies":[{"name":"HK 01","type":"Vless","alive":true,"history":[{"time":"t","delay":66}]}]}}}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let leaked: &'static str = Box::leak(response.into_boxed_str());
        let (port, requests) = serve_once(leaked);
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        let providers = fetch_providers(&base).unwrap();
        assert_eq!(providers.len(), 1);
        assert_eq!(providers[0].name, "白月光");
        assert_eq!(providers[0].proxies[0].name, "HK 01");
        assert_eq!(providers[0].proxies[0].delay, Some(66));
        let request = requests.recv().unwrap();
        assert!(
            request.starts_with("GET /providers/proxies HTTP/1.1"),
            "{request}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer s3cret"),
            "{request}"
        );
    }

    #[test]
    fn fetch_providers_with_no_core_reports_core_not_running() {
        let port = closed_port();
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(fetch_providers(&base), Err(DelayError::CoreNotRunning));
    }

    /// A socket file of its own, so the tests do not step on each other.
    #[cfg(not(windows))]
    fn socket_path() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "clashhub-test-{}-{number}.sock",
            std::process::id()
        ))
    }

    /// Serves one canned HTTP response over a Unix socket.
    #[cfg(not(windows))]
    fn serve_over_socket(
        response: &'static str,
    ) -> (std::path::PathBuf, std::sync::mpsc::Receiver<String>) {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixListener;
        let path = socket_path();
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let length = stream.read(&mut buffer).unwrap();
            let _ = tx.send(String::from_utf8_lossy(&buffer[..length]).into_owned());
            stream.write_all(response.as_bytes()).unwrap();
        });
        (path, rx)
    }

    /// The core is asked over the local socket, not over the network.
    #[cfg(not(windows))]
    #[test]
    fn the_core_is_asked_over_the_local_socket() {
        let (path, requests) = serve_over_socket(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 13\r\nConnection: close\r\n\r\n{\"delay\": 88}",
        );
        // The address of the controller points at nothing: the socket is the
        // only way to the core.
        let base = Controller {
            base: Url::parse(&format!("http://127.0.0.1:{}/", closed_port())).unwrap(),
            secret: "s3cret".to_string(),
            local: Some(LocalEndpoint::Unix(path.to_string_lossy().to_string())),
        };
        assert_eq!(
            test_node_delay(&base, None, "HK 01", DEFAULT_TEST_URL, TEST_TIMEOUT_MS),
            Ok(88)
        );
        let request = requests.recv().unwrap();
        let line = request.lines().next().unwrap();
        assert_eq!(
            line,
            "GET /proxies/HK%2001/delay?url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=5000 HTTP/1.1"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer s3cret"),
            "{request}"
        );
    }

    /// The network address is not used when the socket is there.
    #[cfg(not(windows))]
    #[test]
    fn the_network_address_is_not_used_when_the_socket_is_there() {
        let (port, requests) = serve_once("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        let base = Controller {
            base: Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap(),
            secret: String::new(),
            // The socket is not there: the core is not running.
            local: Some(LocalEndpoint::Unix(
                socket_path().to_string_lossy().to_string(),
            )),
        };
        assert_eq!(
            test_node_delay(&base, None, "node", DEFAULT_TEST_URL, TEST_TIMEOUT_MS),
            Err(DelayError::CoreNotRunning)
        );
        assert!(
            requests.recv_timeout(Duration::from_millis(300)).is_err(),
            "the network address must not be used"
        );
    }

    #[test]
    fn sends_the_configured_test_url_and_timeout_on_the_wire() {
        let (port, requests) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Length: 12\r\nConnection: close\r\n\r\n{\"delay\": 9}",
        );
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(
            test_node_delay(&base, None, "HK 01", "http://example.com/204?x=a b", 3000),
            Ok(9)
        );
        let request = requests.recv().unwrap();
        let line = request.lines().next().unwrap();
        assert_eq!(
            line,
            "GET /proxies/HK%2001/delay?url=http%3A%2F%2Fexample.com%2F204%3Fx%3Da%20b&timeout=3000 HTTP/1.1"
        );
    }

    #[test]
    fn omits_authorization_when_no_secret_is_set() {
        let (port, requests) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Length: 13\r\nConnection: close\r\n\r\n{\"delay\": 12}",
        );
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(
            test_node_delay(&base, None, "node", DEFAULT_TEST_URL, TEST_TIMEOUT_MS),
            Ok(12)
        );
        let request = requests.recv().unwrap();
        assert!(
            !request.to_ascii_lowercase().contains("authorization"),
            "{request}"
        );
    }

    /// Serves one canned HTTP response and returns the whole request: headers
    /// and the body the client sent with them.
    fn serve_once_request(response: &'static str) -> (u16, std::sync::mpsc::Receiver<String>) {
        use std::io::{Read, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = Vec::new();
            let mut piece = [0u8; 4096];
            loop {
                let read = stream.read(&mut piece).unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&piece[..read]);
                let Some(head_end) = buffer.windows(4).position(|window| window == b"\r\n\r\n")
                else {
                    continue;
                };
                let head = String::from_utf8_lossy(&buffer[..head_end]).to_ascii_lowercase();
                let length = head
                    .lines()
                    .find_map(|line| {
                        line.strip_prefix("content-length:")
                            .and_then(|value| value.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if buffer.len() >= head_end + 4 + length {
                    break;
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&buffer).into_owned());
            stream.write_all(response.as_bytes()).unwrap();
        });
        (port, rx)
    }

    #[test]
    fn parse_config_reads_mode_and_tun_and_does_not_guess() {
        let state = parse_config(r#"{"mode":"global","tun":{"enable":true},"port":7890}"#).unwrap();
        assert_eq!(state.mode.as_deref(), Some("global"));
        assert_eq!(state.tun_enabled, Some(true));
        assert_eq!(parse_config("{}").unwrap(), CoreConfigState::default());
        assert!(parse_config("[]").is_err());
        assert!(parse_config("not json").is_err());
    }

    #[test]
    fn the_core_config_is_read_through_get_configs() {
        let body = r#"{"mode":"rule","tun":{"enable":false}}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let leaked: &'static str = Box::leak(response.into_boxed_str());
        let (port, requests) = serve_once_request(leaked);
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        let state = fetch_config(&base).unwrap();
        assert_eq!(state.mode.as_deref(), Some("rule"));
        assert_eq!(state.tun_enabled, Some(false));
        let request = requests.recv().unwrap();
        assert_eq!(request.lines().next().unwrap(), "GET /configs HTTP/1.1");
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer s3cret"));
    }

    #[test]
    fn switching_the_mode_is_a_patch_of_the_configs() {
        let (port, requests) =
            serve_once_request("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        let base = controller(&format!("http://127.0.0.1:{port}/"), "s3cret");
        assert_eq!(set_mode(&base, "global"), Ok(()));
        let request = requests.recv().unwrap();
        assert_eq!(request.lines().next().unwrap(), "PATCH /configs HTTP/1.1");
        assert!(request
            .to_ascii_lowercase()
            .contains("content-type: application/json"));
        let body: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body, serde_json::json!({ "mode": "global" }));
    }

    #[test]
    fn switching_tun_is_a_patch_of_the_configs() {
        let (port, requests) =
            serve_once_request("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        assert_eq!(set_tun_enabled(&base, true), Ok(()));
        let request = requests.recv().unwrap();
        assert_eq!(request.lines().next().unwrap(), "PATCH /configs HTTP/1.1");
        let body: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body, serde_json::json!({ "tun": { "enable": true } }));
    }

    #[test]
    fn a_refused_config_change_reports_what_the_core_said() {
        let body = r#"{"message":"tun: operation not permitted"}"#;
        let response = format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let leaked: &'static str = Box::leak(response.into_boxed_str());
        let (port, _requests) = serve_once_request(leaked);
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        let error = set_tun_enabled(&base, true).unwrap_err();
        assert!(error.contains("tun: operation not permitted"), "{error}");
        assert!(set_mode(&base, "weird").is_err());
    }

    #[test]
    fn reloading_sends_the_path_as_a_json_object_over_http() {
        let (port, requests) =
            serve_once_request("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        let base = controller(&format!("http://127.0.0.1:{port}/"), "");
        let path = std::path::Path::new("C:/data/runtime.yaml");
        assert_eq!(reload_config(&base, path), Ok(()));
        let request = requests.recv().unwrap();
        assert_eq!(
            request.lines().next().unwrap(),
            "PUT /configs?force=true HTTP/1.1"
        );
        assert!(request
            .to_ascii_lowercase()
            .contains("content-type: application/json"));
        let body: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body, serde_json::json!({ "path": path.to_string_lossy() }));
    }
}
