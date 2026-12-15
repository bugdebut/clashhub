//! The report of the address the machine goes out by, read from IPOK.
//!
//! The address is the one the machine has as the wider internet sees it, so the
//! report follows the node the core goes out by. IPOK answers with a JSON
//! document (see <https://ipok.io/developers>), and the fields it gives are the
//! ones the report is made of: where the address is, how the sources judge it,
//! what it can be used for.
//!
//! The report belongs to the program and not to a window: the panel of the menu
//! bar icon and the floating window show it, and they are there while the main
//! window is closed. So the program reads it, and reads it again when the node
//! the machine goes out by changes — within the daily budget IPOK gives an
//! address, which is small (twenty a day for asking about itself), so an answer
//! is kept for hours and the budget is never spent on a whim.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// A process-wide hook; the host and the main-window process install what they
/// need to keep the report in step.
type Hook = Arc<dyn Fn() + Send + Sync>;
type ReportHook = Arc<dyn Fn(&mut gpui_kit::App, Option<&str>) + Send + Sync>;

static FOLLOWER: OnceLock<Mutex<Option<Hook>>> = OnceLock::new();
static REPORT_WATCHER: OnceLock<Mutex<Option<ReportHook>>> = OnceLock::new();

/// Makes this process follow the host's report: it reads the cache kept on
/// disk and asks the host when a new report should be fetched, but never asks
/// IPOK itself. Only the host spends the daily budget.
pub fn follow_host(request_refresh: impl Fn() + Send + Sync + 'static) {
    let slot = FOLLOWER.get_or_init(|| Mutex::new(None));
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(Arc::new(request_refresh));
    }
}

fn follower() -> Option<Hook> {
    FOLLOWER
        .get()
        .and_then(|slot| slot.lock().ok())
        .and_then(|slot| slot.clone())
}

/// Tells the listener that a new report was read, so the window process can
/// show it without asking IPOK a second time.
pub fn watch_report(listener: impl Fn(&mut gpui_kit::App, Option<&str>) + Send + Sync + 'static) {
    let slot = REPORT_WATCHER.get_or_init(|| Mutex::new(None));
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(Arc::new(listener));
    }
}

fn notify_report(cx: &mut gpui_kit::App, error: Option<&str>) {
    let listener = REPORT_WATCHER
        .get()
        .and_then(|slot| slot.lock().ok())
        .and_then(|slot| slot.clone());
    if let Some(listener) = listener {
        listener(cx, error);
    }
}

/// The interface that answers with the report.
pub const API_URL: &str = "https://ipok.io/api/ip";

/// The site the report belongs to.
///
/// The terms of the interface require a link back to it wherever the data is
/// shown, so the report is never drawn without it.
pub const SITE_URL: &str = "https://ipok.io";

/// The version of the interface this code was written against.
///
/// Pinning it means a change of the document does not change the answer under
/// this program's feet; fields may still be added, and they are ignored.
pub const API_VERSION: &str = "1";

/// The folder the answer of the last read is kept in.
const CACHE_DIR: &str = "ipok";

/// The file the answer of the last read is kept in.
const CACHE_FILE: &str = "last-report.json";

/// How long a request for the report may take.
///
/// A read of the whole document takes about two seconds, some of it spent
/// waiting for the sources of IPOK itself, so the wait is generous.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The largest answer the program accepts.
const MAX_BODY_BYTES: usize = 256 * 1024;

/// How often the exit of the core is looked at.
///
/// Asking the core costs nothing of the budget IPOK gives, but it does cost a
/// wake-up: the request goes to the core over the loopback, on a thread of its
/// own, and the machine does not go to sleep as deeply while it happens. A node
/// the user picks is read at once and does not wait for this ✓ (the program
/// asks for it when it asks the core to switch ✓); this watch is only for the
/// groups that pick their own node. Once a minute is enough for those.
pub const WATCH_INTERVAL: Duration = Duration::from_secs(60);

/// How old a report may be before it is read again, whether the way out changed
/// or not.
///
/// The budget is twenty reads a day for the address of the machine itself, so
/// reading it every half hour would spend the whole budget before noon. Six
/// hours is four reads a day.
pub const MAX_AGE: Duration = Duration::from_secs(6 * 60 * 60);

/// How soon after a read another one may be read on its own.
///
/// The way out is written down as the member every group points at, so picking
/// three nodes in a row is three changes of the way out. A switch costs nothing,
/// but every read of the report does — twenty a day is the whole budget — so a
/// read on its own waits this long after the one before it, and a burst of
/// switches costs one read instead of one each. A change that is held back is
/// remembered, not dropped ✓: the report is read as soon as the wait is over ✓.
/// The button on the card is not held back by this: that is the user asking.
pub const MIN_AUTO_INTERVAL: Duration = Duration::from_secs(60);

/// How many reads of the day are kept for the user.
///
/// When the budget is nearly spent, the reads on their own stop, so the ones
/// left are still there when the user presses the button themselves.
pub const RESERVED_QUOTA: u32 = 2;

/// The words the report uses for a thing that was found.
const HIT: &str = "命中";

/// The words the report uses for a thing that was not found.
const NOT_FOUND: &str = "未检出";

/// The words the report uses for an address that is not on a list.
const NOT_LISTED: &str = "未命中";

/// A service the address can be used with.
const USABLE: &str = "可用";

/// A service the address is partly held back from.
const RESTRICTED: &str = "受限";

/// A service the address cannot be used with.
const BLOCKED: &str = "不可用";

/// The report of the address the machine goes out by, as the card shows it.
///
/// Everything here is ready to draw: the words are in the language of the
/// program, and the cases the interface leaves out are left out here too. So the
/// windows do not have to know what IPOK says, and a change of its document does
/// not reach them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// The address the report is about.
    pub ip: String,
    /// The two-letter code of the country the address is in, for the flag.
    pub country_code: String,
    /// Where the address is, as the card writes it ("香港 · Hong Kong").
    pub place: String,
    /// The network the address belongs to ("AS48266 · Example Networks").
    pub network: String,
    /// What the address is ("住宅", "机房", "移动"), when IPOK says.
    pub kind: Option<String>,
    /// How the address is used ("运营商"), when IPOK says.
    pub usage: Option<String>,
    /// The risk IPOK gives the address, from 0 to 100, where `a higher number
    /// is a worse address`.
    ///
    /// `None` when the sources did not have enough to go on: then there is no
    /// score at all, and the card says why instead of inventing one.
    pub score: Option<u32>,
    /// The band of the score, in the words IPOK uses ("高风险").
    pub band: Option<String>,
    /// The colour IPOK gives the band ("red", "orange", "green").
    pub tone: Option<String>,
    /// What the score is made of, as rows of a list.
    pub dimensions: Vec<(String, String)>,
    /// What the detection found, as rows of a list.
    pub risks: Vec<(String, String)>,
    /// What the address can be used for, as rows of a list.
    ///
    /// Empty when there is no score: the interface does not judge the scenes of
    /// an address it cannot judge, and neither does the card.
    pub scenes: Vec<(String, String)>,
    /// The services the address is judged by, as rows of a list.
    pub services: Vec<(String, String)>,
    /// Why the judgement is what it is, in the words of the program.
    pub notes: Vec<String>,
    /// How many reads of the day are left.
    pub quota_remaining: Option<u32>,
    /// When IPOK judged the address.
    pub assessed_at: Option<String>,
}

impl Report {
    /// Whether the sources had enough to give a score.
    pub fn scored(&self) -> bool {
        self.score.is_some()
    }
}

/// The document IPOK answers with.
///
/// Every field is optional and unknown fields are ignored: the interface adds
/// fields without telling the version, and a field that is not there is not an
/// error. That is the shape the interface asks for, not laziness.
#[derive(Clone, Debug, Default, Deserialize)]
struct Wire {
    #[serde(default)]
    geo: Geo,
    #[serde(default, rename = "ipType")]
    ip_type: Option<String>,
    #[serde(default, rename = "usageType")]
    usage_type: Option<String>,
    #[serde(default)]
    risk: Option<u32>,
    #[serde(default, rename = "riskAssessment")]
    risk_assessment: Assessment,
    #[serde(default, rename = "riskBreakdown")]
    breakdown: Breakdown,
    #[serde(default)]
    blocklist: Blocklist,
    #[serde(default)]
    segment: Option<Segment>,
    #[serde(default, rename = "purityBand")]
    purity_band: Option<Band>,
    #[serde(default, rename = "sharedUsers")]
    shared_users: Option<SharedUsers>,
    #[serde(default)]
    scenarios: Option<Vec<Scenario>>,
    #[serde(default)]
    services: Vec<Service>,
    #[serde(default)]
    sources: Vec<Source>,
    #[serde(default)]
    quota: Option<Quota>,
}

/// Where the address is, and what network it belongs to.
#[derive(Clone, Debug, Default, Deserialize)]
struct Geo {
    #[serde(default)]
    ip: Option<String>,
    #[serde(default, rename = "countryCode")]
    country_code: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    region: Option<String>,
    #[serde(default)]
    city: Option<String>,
    #[serde(default)]
    asn: Option<String>,
    #[serde(default, rename = "asName")]
    as_name: Option<String>,
    #[serde(default)]
    isp: Option<String>,
}

/// How sure IPOK is of the judgement, and why.
#[derive(Clone, Debug, Default, Deserialize)]
struct Assessment {
    #[serde(default)]
    status: Option<String>,
    #[serde(default, rename = "scoreAvailable")]
    score_available: bool,
    #[serde(default)]
    reasons: Vec<String>,
    #[serde(default, rename = "assessedAt")]
    assessed_at: Option<String>,
}

/// What the score is made of.
#[derive(Clone, Debug, Default, Deserialize)]
struct Breakdown {
    #[serde(default, rename = "weightedAvg")]
    weighted_avg: Option<u32>,
}

/// The blacklists the address was looked up in.
#[derive(Clone, Debug, Default, Deserialize)]
struct Blocklist {
    #[serde(default)]
    listed: Vec<String>,
}

/// The addresses around this one.
#[derive(Clone, Debug, Default, Deserialize)]
struct Segment {
    #[serde(default)]
    flagged: Option<u32>,
    #[serde(default)]
    total: Option<u32>,
    #[serde(default)]
    verdict: Option<String>,
}

/// The band of the score, as IPOK words it.
#[derive(Clone, Debug, Default, Deserialize)]
struct Band {
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    tone: Option<String>,
}

/// How many other people go out by the address.
#[derive(Clone, Debug, Default, Deserialize)]
struct SharedUsers {
    #[serde(default)]
    range: Option<String>,
}

/// What the address can be used for.
#[derive(Clone, Debug, Default, Deserialize)]
struct Scenario {
    #[serde(default)]
    key: String,
    #[serde(default)]
    verdict: Option<String>,
}

/// A service the address is judged by.
#[derive(Clone, Debug, Default, Deserialize)]
struct Service {
    #[serde(default)]
    key: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

/// What one source of IPOK found.
#[derive(Clone, Debug, Default, Deserialize)]
struct Source {
    #[serde(default)]
    flags: Option<Flags>,
}

/// What a source found, one flag for each kind of address.
#[derive(Clone, Debug, Default, Deserialize)]
struct Flags {
    #[serde(default)]
    tor: Option<bool>,
    #[serde(default)]
    vpn: Option<bool>,
    #[serde(default)]
    abuser: Option<bool>,
    #[serde(default)]
    proxy: Option<bool>,
    #[serde(default)]
    relay: Option<bool>,
    #[serde(default)]
    hosting: Option<bool>,
}

/// How much of the day's budget is left.
#[derive(Clone, Debug, Default, Deserialize)]
struct Quota {
    #[serde(default, rename = "selfLookup")]
    self_lookup: Option<Bucket>,
    /// Set when the budget of the day is spent: the answer is then made of what
    /// the sources had already said, and the commercial ones are read from the
    /// cache. The interface does not refuse the request for it.
    #[serde(default, rename = "selfDegraded")]
    self_degraded: Option<bool>,
}

/// One bucket of the budget.
#[derive(Clone, Debug, Default, Deserialize)]
struct Bucket {
    #[serde(default)]
    remaining: Option<u32>,
}

impl Report {
    /// The report out of the document IPOK answered with.
    fn from_wire(wire: Wire) -> Report {
        let scored = wire.risk_assessment.score_available;
        let score = if scored { wire.risk } else { None };
        let band = wire
            .purity_band
            .as_ref()
            .and_then(|band| band.label.clone());
        let tone = wire.purity_band.as_ref().and_then(|band| band.tone.clone());
        let notes = notes_of(&wire);
        Report {
            ip: wire.geo.ip.clone().unwrap_or_default(),
            country_code: wire.geo.country_code.clone().unwrap_or_default(),
            place: place_of(&wire.geo),
            network: network_of(&wire.geo),
            kind: wire.ip_type.as_deref().and_then(kind_of),
            usage: wire.usage_type.as_deref().and_then(usage_of),
            score,
            band,
            tone,
            dimensions: dimensions_of(&wire),
            risks: risks_of(&wire.sources),
            // The interface does not judge the scenes of an address it cannot
            // score, and it says so by leaving them out.
            scenes: if scored {
                scenes_of(wire.scenarios.as_deref().unwrap_or(&[]))
            } else {
                Vec::new()
            },
            services: services_of(&wire.services),
            notes,
            quota_remaining: wire
                .quota
                .as_ref()
                .and_then(|quota| quota.self_lookup.as_ref())
                .and_then(|bucket| bucket.remaining),
            assessed_at: wire.risk_assessment.assessed_at.clone(),
        }
    }
}

/// Where the address is, in one line.
///
/// The city is enough when the region is only its district, so the region is
/// left out then; the country is always there, unless that is the city already.
fn place_of(geo: &Geo) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let city = geo.city.as_deref().unwrap_or_default().trim();
    let region = geo.region.as_deref().unwrap_or_default().trim();
    let country = geo.country.as_deref().unwrap_or_default().trim();
    let first = if city.is_empty() { region } else { city };
    if !first.is_empty() {
        parts.push(first);
    }
    if !country.is_empty() && !parts.iter().any(|part| part.eq_ignore_ascii_case(country)) {
        parts.push(country);
    }
    parts.join(" · ")
}

/// The network the address belongs to.
fn network_of(geo: &Geo) -> String {
    let asn = geo.asn.as_deref().unwrap_or_default().trim();
    let name = geo
        .as_name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .or(geo.isp.as_deref())
        .unwrap_or_default()
        .trim();
    match (asn.is_empty(), name.is_empty()) {
        (false, false) => {
            // Some answers already write the prefix of the number.
            let number = if asn.to_ascii_uppercase().starts_with("AS") {
                asn.to_string()
            } else {
                format!("AS{asn}")
            };
            format!("{number} · {name}")
        }
        (false, true) => asn.to_string(),
        (true, false) => name.to_string(),
        (true, true) => String::new(),
    }
}

/// What the address is, in the words of the program.
fn kind_of(kind: &str) -> Option<String> {
    let text = match kind {
        "residential" => "住宅",
        "hosting" => "机房",
        "mobile" => "移动",
        "business" => "企业",
        "unknown" | "" => return None,
        other => return Some(other.to_string()),
    };
    Some(text.to_string())
}

/// How the address is used, in the words of the program.
fn usage_of(usage: &str) -> Option<String> {
    let text = match usage {
        "isp" => "运营商",
        "hosting" | "datacenter" => "机房",
        "business" => "企业",
        "education" => "教育网",
        "unknown" | "" => return None,
        other => return Some(other.to_string()),
    };
    Some(text.to_string())
}

/// The rows of what the score is made of.
fn dimensions_of(wire: &Wire) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if let Some(average) = wire.breakdown.weighted_avg {
        rows.push(("来源评分".to_string(), average.to_string()));
    }
    // A count is read as a count of findings, so the row of nothing found says
    // "未命中" rather than "5 项未命中": the second one would be coloured as if
    // five things had been found ✓.
    let listed = wire.blocklist.listed.len();
    let text = if listed == 0 {
        NOT_LISTED.to_string()
    } else {
        format!("{listed} 项{HIT}")
    };
    rows.push(("黑名单".to_string(), text));
    if let Some(segment) = &wire.segment {
        let text = match (segment.flagged, segment.total, segment.verdict.as_deref()) {
            (Some(flagged), Some(total), _) if flagged > 0 => format!("{flagged}/{total} {HIT}"),
            (_, _, Some("clean")) => "干净".to_string(),
            (_, _, Some(other)) => other.to_string(),
            (_, _, None) => "未测".to_string(),
        };
        rows.push(("号段".to_string(), text));
    }
    if let Some(shared) = &wire.shared_users {
        if let Some(range) = shared.range.as_deref().filter(|range| !range.is_empty()) {
            rows.push(("共享用户".to_string(), format!("{range} 人")));
        }
    }
    rows
}

/// The rows of what the detection found.
///
/// Every source has its own flags, and any source that says yes is a yes: the
/// rows are about what was found, not about how many sources found it.
fn risks_of(sources: &[Source]) -> Vec<(String, String)> {
    let mut tor = false;
    let mut vpn = false;
    let mut proxy = false;
    let mut relay = false;
    let mut hosting = false;
    let mut abuser = false;
    for source in sources {
        let Some(flags) = &source.flags else {
            continue;
        };
        tor |= flags.tor == Some(true);
        vpn |= flags.vpn == Some(true);
        proxy |= flags.proxy == Some(true);
        relay |= flags.relay == Some(true);
        hosting |= flags.hosting == Some(true);
        abuser |= flags.abuser == Some(true);
    }
    [
        ("VPN", vpn),
        ("代理", proxy),
        ("Tor", tor),
        ("中继", relay),
        ("机房段", hosting),
        ("滥用记录", abuser),
    ]
    .into_iter()
    .map(|(label, found)| {
        let text = if found { HIT } else { NOT_FOUND };
        (label.to_string(), text.to_string())
    })
    .collect()
}

/// The rows of what the address can be used for.
fn scenes_of(scenarios: &[Scenario]) -> Vec<(String, String)> {
    scenarios
        .iter()
        .map(|scenario| {
            (
                scene_name(&scenario.key),
                verdict_text(scenario.verdict.as_deref()),
            )
        })
        .collect()
}

/// The name of a scene, in the words of the program.
fn scene_name(key: &str) -> String {
    let text = match key {
        "tiktok" => "抖音",
        "ecommerce" => "电商",
        "social" => "社媒",
        "ai" => "AI 应用",
        "netflix" => "流媒体",
        "paypal" => "PayPal",
        "stripe" => "收款",
        "prolific" => "问卷",
        "steam" => "游戏",
        "google" => "谷歌",
        "telegram" => "电报",
        other => other,
    };
    text.to_string()
}

/// What the verdict of a scene means, in the words of the program.
fn verdict_text(verdict: Option<&str>) -> String {
    let text = match verdict {
        Some("suitable") | Some("good") | Some("ok") => USABLE,
        Some("try") | Some("fair") | Some("caution") => "可试",
        Some("risky") | Some("poor") | Some("bad") => "不宜",
        Some(other) if !other.is_empty() => other,
        _ => "未测",
    };
    text.to_string()
}

/// The rows of the services the address is judged by.
fn services_of(services: &[Service]) -> Vec<(String, String)> {
    services
        .iter()
        .map(|service| {
            let name = service
                .name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or(&service.key);
            let text = match service.status.as_deref() {
                Some("ok") | Some("available") | Some("clean") => USABLE,
                Some("restricted") | Some("partial") | Some("limited") => RESTRICTED,
                Some("blocked") | Some("unavailable") => BLOCKED,
                Some(other) if !other.is_empty() => other,
                _ => "未测",
            };
            (name.to_string(), text.to_string())
        })
        .collect()
}

/// Why the judgement is what it is, in the words of the program.
fn notes_of(wire: &Wire) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    for reason in &wire.risk_assessment.reasons {
        let text = match reason.as_str() {
            "source_missing" => "有数据源没答上来",
            "independence_unverified" => "数据源独立性未验证",
            "blocklisted" => "在被监测的黑名单里",
            "abuser" => "有滥用记录",
            "tor" => "命中 Tor 出口",
            "hosting" => "属于机房号段",
            other => other,
        };
        if !notes.iter().any(|note| note == text) {
            notes.push(text.to_string());
        }
    }
    if !wire.risk_assessment.score_available {
        notes.insert(0, "证据不足，没有总分".to_string());
    } else if wire.risk_assessment.status.as_deref() == Some("limited")
        && !notes.iter().any(|note| note == "结论有限")
    {
        notes.push("结论有限".to_string());
    }
    if wire.quota.as_ref().and_then(|quota| quota.self_degraded) == Some(true)
        && !notes.iter().any(|note| note.contains("额度"))
    {
        notes.push("今日额度已用完，商业源读的是缓存".to_string());
    }
    notes
}

/// Why the report could not be read.
///
/// The reasons are kept apart, because they are shown apart: a request that was
/// refused for the day is not the same as a site that does not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// IPOK answered, but not with a report.
    Status {
        /// The code it answered with.
        status: u16,
        /// How long it asked to wait, in seconds, when it said.
        retry_after: Option<u64>,
    },
    /// The request did not reach IPOK, or the answer did not come back.
    Network(String),
    /// The answer came back, but it was not the document the report is made of.
    Format(String),
    /// The answer was larger than the program accepts.
    TooLarge,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Status {
                status: 429,
                retry_after,
            } => match retry_after {
                Some(seconds) => write!(formatter, "IPOK 说问得太快了，{seconds} 秒后再试"),
                None => write!(formatter, "IPOK 说问得太快了，稍后再试"),
            },
            Failure::Status { status: 400, .. } => write!(formatter, "IPOK 说这个地址不能查"),
            Failure::Status { status: 502, .. } => write!(formatter, "IPOK 的上游数据源不可用"),
            Failure::Status { status: 503, .. } => write!(formatter, "IPOK 的额度服务暂时不可用"),
            Failure::Status { status, .. } => write!(formatter, "IPOK 返回了 HTTP {status}"),
            Failure::Network(error) => write!(formatter, "请求 IPOK 失败：{error}"),
            Failure::Format(error) => write!(formatter, "{error}"),
            Failure::TooLarge => write!(formatter, "IPOK 的答复超过大小限制"),
        }
    }
}

impl From<Failure> for String {
    fn from(failure: Failure) -> String {
        failure.to_string()
    }
}

/// The report the document is made of.
///
/// The document is read with the fields that are known and the rest ignored, so
/// a field IPOK adds later is not an error.
pub fn parse(body: &str) -> Result<Report, Failure> {
    let wire: Wire = serde_json::from_str(body)
        .map_err(|error| Failure::Format(format!("IPOK 的答复读不懂：{error}")))?;
    Ok(Report::from_wire(wire))
}

/// The client that reaches IPOK over IPv4.
///
/// The report is about the address the machine goes out by, and IPOK sees the
/// address of the connection. Over IPv4 that is the IPv4 address of the machine,
/// which is what the report is about.
fn client() -> Result<reqwest::blocking::Client, Failure> {
    use std::net::ToSocketAddrs;

    let build = |addresses: Option<&[std::net::SocketAddr]>| {
        let mut builder = reqwest::blocking::Client::builder().timeout(REQUEST_TIMEOUT);
        if let Some(addresses) = addresses {
            builder = builder.resolve_to_addrs("ipok.io", addresses);
        }
        builder.build()
    };
    let addresses: Vec<std::net::SocketAddr> = ("ipok.io", 443)
        .to_socket_addrs()
        .map(|addresses| addresses.filter(|address| address.is_ipv4()).collect())
        .unwrap_or_default();
    let client = if addresses.is_empty() {
        build(None)
    } else {
        build(Some(&addresses))
    };
    client.map_err(|error| Failure::Network(format!("创建请求失败：{error}")))
}

/// Reads the report of the address the machine goes out by.
///
/// This blocks, so it belongs on a thread of its own.
pub fn fetch() -> Result<Report, Failure> {
    let client = client()?;
    // An honest client: the interface refuses a request that claims to be a
    // browser and does not bring what a browser brings.
    let response = client
        .get(API_URL)
        .header("Accept", "application/json")
        .header("Accept-Version", API_VERSION)
        .send()
        .map_err(|error| Failure::Network(error.to_string()))?;
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    if status != 200 {
        return Err(Failure::Status {
            status,
            retry_after,
        });
    }
    if response
        .content_length()
        .is_some_and(|length| length as usize > MAX_BODY_BYTES)
    {
        return Err(Failure::TooLarge);
    }
    let body = response
        .text()
        .map_err(|error| Failure::Network(format!("读取答复失败：{error}")))?;
    if body.len() > MAX_BODY_BYTES {
        return Err(Failure::TooLarge);
    }
    parse(&body)
}

/// The file the last answer is kept in.
fn cache_path() -> Option<std::path::PathBuf> {
    let directory = crate::features::core_manager::app_data_dir()
        .ok()?
        .join(CACHE_DIR);
    std::fs::create_dir_all(&directory).ok()?;
    Some(directory.join(CACHE_FILE))
}

/// The answer of the last read, and how old it is.
///
/// The report is kept between runs so that starting the program again does not
/// spend a read of the day on an address that was judged an hour ago.
pub fn load_cache() -> Option<(Report, Duration)> {
    let text = std::fs::read_to_string(cache_path()?).ok()?;
    let kept: Kept = serde_json::from_str(&text).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let age = now.saturating_sub(kept.fetched_at);
    Some((kept.report, Duration::from_secs(age)))
}

/// Keeps the answer of the last read.
///
/// A file that cannot be written is not worth telling the user about: the report
/// is there, and the next read is one more of the day.
pub fn save_cache(report: &Report) {
    let Some(path) = cache_path() else {
        return;
    };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return;
    };
    let kept = Kept {
        fetched_at: now.as_secs(),
        report: report.clone(),
    };
    let Ok(text) = serde_json::to_string(&kept) else {
        return;
    };
    if let Err(error) = std::fs::write(&path, text) {
        crate::features::logging::warn("ipok", &format!("缓存出口地址报告失败：{error}"));
    }
}

/// The report as it is kept between runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Kept {
    /// When the report was read, in seconds since the epoch.
    fetched_at: u64,
    /// The report itself.
    report: Report,
}

/// The report of the address the machine goes out by, and how it came by.
///
/// It belongs to the program and not to a window: the panel of the menu bar
/// icon shows the report as well, and that panel is a window of its own.
#[derive(Clone, Debug, Default)]
pub struct IpReportState {
    /// The report, when it was read.
    pub report: Option<Report>,
    /// Whether the report is being read.
    pub loading: bool,
    /// Why the report could not be read.
    pub error: Option<String>,
    /// When the report was read.
    pub fetched_at: Option<Instant>,
    /// How many reads of the day were left when the report was read.
    pub quota_remaining: Option<u32>,
    /// When IPOK asked to be asked again, after it refused once.
    pub retry_at: Option<Instant>,
}

impl IpReportState {
    /// How old the report is.
    ///
    /// `None` means the report was not read yet.
    pub fn age(&self) -> Option<Duration> {
        self.fetched_at.map(|at| at.elapsed())
    }

    /// Whether IPOK asked to be left alone for now.
    pub fn waiting(&self) -> bool {
        self.retry_at.is_some_and(|at| at > Instant::now())
    }
}

impl gpui_kit::Global for IpReportState {}

/// The reader of the report, shared by the whole program.
#[derive(Default)]
pub struct IpReportReader {
    /// The task that reads the report.
    ///
    /// Replacing it cancels the task before it.
    pub task: Option<gpui_kit::Task<()>>,
    /// The task that watches the exit of the core.
    ///
    /// Replacing it cancels the task before it.
    pub watch: Option<gpui_kit::Task<()>>,
    /// The exit the core had the last time it was looked at.
    exit: Option<String>,
    /// Whether the way out changed while it was too soon to read the report.
    ///
    /// A change that was seen is not dropped when the read is held back: it is
    /// written down here, and the report is read as soon as it is worth reading.
    pending: bool,
}

impl gpui_kit::Global for IpReportReader {}

impl IpReportReader {
    /// Remembers the exit the core has now, and says whether it has changed.
    pub fn remember_exit(&mut self, exit: Option<String>) -> bool {
        if self.exit == exit {
            return false;
        }
        self.exit = exit;
        true
    }

    /// Writes down that the way out changed, so the report is read later when it
    /// is not read now.
    pub fn note_exit_changed(&mut self) {
        self.pending = true;
    }
}

/// Whether the report has to be read again.
///
/// The way out changed, so the address the machine goes out by may have changed;
/// or the report is old, so the sources may have judged the address again.
pub fn needs_a_new_report(exit_changed: bool, age: Option<Duration>) -> bool {
    match age {
        None => true,
        Some(age) if age >= MAX_AGE => true,
        Some(age) => exit_changed && age >= MIN_AUTO_INTERVAL,
    }
}

/// Whether the report may be read on its own.
///
/// Reading it on its own is only worth a read of the day when the report is not
/// there, the way out changed, or the report is old; and the reads left are kept
/// for the user once the budget is nearly spent. A refusal that asked to wait is
/// waited out.
pub fn should_read_on_its_own(
    exit_changed: bool,
    age: Option<Duration>,
    quota_remaining: Option<u32>,
    waiting: bool,
) -> bool {
    if waiting {
        return false;
    }
    if quota_remaining.is_some_and(|remaining| remaining <= RESERVED_QUOTA) {
        return false;
    }
    needs_a_new_report(exit_changed, age)
}

/// Reads the report of the address the machine goes out by.
///
/// The read belongs to the program and not to a window: the panel of the menu
/// bar icon and the floating window show the report, and they are there while
/// the main window is closed.
///
/// The site is asked on a thread of its own, so the program stays responsive. A
/// report that is being read is not read again.
pub fn refresh(cx: &mut gpui_kit::App) {
    if let Some(follower) = follower() {
        // The host owns the read: ask it to read, and wait for its event.
        {
            let state = cx.default_global::<IpReportState>();
            if state.loading {
                return;
            }
            state.loading = true;
            state.error = None;
        }
        crate::features::logging::info("ipok", "请求宿主读取出口地址报告");
        follower();
        return;
    }
    let waiting = {
        let state = cx.default_global::<IpReportState>();
        if state.loading {
            // The read that is already running tells both sides when it is
            // done.
            return;
        }
        if state.waiting() {
            true
        } else {
            state.loading = true;
            state.error = None;
            false
        }
    };
    if waiting {
        // IPOK asked to be left alone; the window is told so it does not wait
        // for a report that is not coming.
        notify_report(cx, Some("站点要求稍后再读"));
        return;
    }
    crate::features::logging::info("ipok", "读取出口地址报告");
    // The report is read on a thread of its own ✓, and the answer is waited for ✓
    // instead of being looked for every now and then ✓: looking for it would wake
    // the program up again and again ✓ while nothing has changed ✓, and every
    // wake-up makes the windows draw again ✓.
    let (tx, rx) = futures::channel::oneshot::channel::<Result<Report, Failure>>();
    std::thread::spawn(move || {
        let result = fetch();
        // The report is kept, so the next run does not spend a read of the day
        // on an answer that is already here.
        if let Ok(report) = &result {
            save_cache(report);
        }
        let _ = tx.send(result);
    });
    let task = cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        let Ok(result) = rx.await else {
            // The thread is gone without an answer: nothing is read any more.
            cx.update(|cx: &mut gpui_kit::App| {
                cx.default_global::<IpReportState>().loading = false;
                notify_report(cx, Some("读取出口地址报告没有结果"));
                cx.refresh_windows();
            });
            return;
        };
        cx.update(|cx: &mut gpui_kit::App| {
            let outcome: Result<(), String> = {
                let state = cx.default_global::<IpReportState>();
                state.loading = false;
                match result {
                    Ok(report) => {
                        state.quota_remaining = report.quota_remaining;
                        state.report = Some(report);
                        state.error = None;
                        state.fetched_at = Some(Instant::now());
                        state.retry_at = None;
                        Ok(())
                    }
                    Err(failure) => {
                        let message = failure.to_string();
                        crate::features::logging::warn(
                            "ipok",
                            &format!("读取出口地址报告失败：{message}"),
                        );
                        if let Failure::Status { retry_after, .. } = &failure {
                            let seconds = retry_after.unwrap_or(60).min(60 * 60);
                            state.retry_at =
                                Instant::now().checked_add(Duration::from_secs(seconds));
                        }
                        state.error = Some(message.clone());
                        Err(message)
                    }
                }
            };
            if outcome.is_ok() {
                // The report is up to date, so a change that was waiting for
                // this read is done with too.
                cx.default_global::<IpReportReader>().pending = false;
            }
            // The main-window process shows the same report, or why there is
            // none.
            match &outcome {
                Ok(()) => notify_report(cx, None),
                Err(message) => notify_report(cx, Some(message)),
            }
            // Every window shows the report: the card of the overview, the panel
            // of the menu bar icon and the floating window.
            cx.refresh_windows();
        });
    });
    // Dropping the task stops it, so it is kept.
    cx.default_global::<IpReportReader>().task = Some(task);
}

/// Reads the report unless the one there is still fresh.
///
/// This is what opening the page and starting the program ask for: the report
/// that is here is shown at once, and the site is asked only when it has aged.
/// The answer of the last run is picked up first, so a program that starts again
/// does not spend a read on an address that was judged an hour ago.
pub fn ensure_report(cx: &mut gpui_kit::App) {
    if follower().is_some() {
        // The window process shows what the host has kept; it never reads the
        // site on its own. A new report arrives through reload_cache.
        load_cache_if_empty(cx);
        return;
    }
    // The cached report is shown at once, and read again only when it aged.
    let _ = load_cache_if_empty(cx);
    let state = cx.default_global::<IpReportState>();
    if state.report.is_some() && state.age().is_some_and(|age| age < MAX_AGE) {
        return;
    }
    refresh(cx);
}

/// Puts the report kept on disk into the state when nothing is shown yet.
fn load_cache_if_empty(cx: &mut gpui_kit::App) -> bool {
    let state = cx.default_global::<IpReportState>();
    if state.report.is_some() {
        return false;
    }
    let Some((report, age)) = load_cache() else {
        return false;
    };
    let state = cx.default_global::<IpReportState>();
    state.quota_remaining = report.quota_remaining;
    state.report = Some(report);
    state.fetched_at = Instant::now().checked_sub(age);
    true
}

/// Replaces the report with the one the host has just kept on disk.
///
/// The window process calls this when the host says the report changed; it
/// never asks IPOK itself.
pub fn reload_cache(cx: &mut gpui_kit::App) -> bool {
    let Some((report, age)) = load_cache() else {
        return false;
    };
    let state = cx.default_global::<IpReportState>();
    state.quota_remaining = report.quota_remaining;
    state.report = Some(report);
    state.fetched_at = Instant::now().checked_sub(age);
    state.error = None;
    state.loading = false;
    state.retry_at = None;
    cx.default_global::<IpReportReader>().pending = false;
    cx.refresh_windows();
    true
}

/// Shows the window process why the report could not be read.
pub fn report_failed(cx: &mut gpui_kit::App, error: &str) {
    let state = cx.default_global::<IpReportState>();
    state.loading = false;
    state.error = Some(error.to_string());
    state.retry_at = None;
    cx.refresh_windows();
}

/// Reads the report on its own, when that is worth a read of the day.
///
/// This is what a change of the way out asks for: the user picked another node,
/// so the address may be another one.
pub fn auto_refresh(cx: &mut gpui_kit::App) {
    let (age, quota_remaining, waiting) = {
        let state = cx.default_global::<IpReportState>();
        (state.age(), state.quota_remaining, state.waiting())
    };
    // The way out is not read again here: the change that comes from the user
    // picking a node is a change, and the watch tells the other ones. When the
    // read is held back — too soon after the last one — the change is written
    // down, so the watch reads the report as soon as it is worth reading ✓.
    cx.default_global::<IpReportReader>().note_exit_changed();
    if should_read_on_its_own(true, age, quota_remaining, waiting) {
        refresh(cx);
    }
}

/// Starts watching the exit of the core, and reading the report again when it
/// changes.
///
/// The watcher belongs to the program and not to a window: the report is about
/// the address the machine goes out by, and that address follows the node the
/// core goes out by — even while the main window is closed.
pub fn start_watch(cx: &mut gpui_kit::App) {
    let task = cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        let cx = cx.clone();
        // The exit the core has right now is remembered at once, so the first
        // look is not taken for a change of the exit.
        let exit = read_exit().await;
        cx.update(|cx: &mut gpui_kit::App| {
            cx.default_global::<IpReportReader>().remember_exit(exit);
        });
        loop {
            cx.background_executor().timer(WATCH_INTERVAL).await;
            // The core is asked on a thread of its own: the request blocks.
            let exit = read_exit().await;
            let (changed, age, quota_remaining, waiting) = cx.update(|cx: &mut gpui_kit::App| {
                let reader = cx.default_global::<IpReportReader>();
                // A change that was seen while it was too soon to read the
                // report is still a change ✓, so it counts here ✓.
                let changed = reader.remember_exit(exit) || reader.pending;
                let state = cx.default_global::<IpReportState>();
                (changed, state.age(), state.quota_remaining, state.waiting())
            });
            if !should_read_on_its_own(changed, age, quota_remaining, waiting) {
                if changed {
                    cx.update(|cx: &mut gpui_kit::App| {
                        cx.default_global::<IpReportReader>().note_exit_changed();
                    });
                }
                continue;
            }
            if changed {
                crate::features::logging::info("ipok", "内核的出口变了，重读出口地址报告");
            } else {
                crate::features::logging::info("ipok", "报告太旧了，重读出口地址报告");
            }
            cx.update(|cx: &mut gpui_kit::App| refresh(cx));
        }
    });
    cx.default_global::<IpReportReader>().watch = Some(task);
}

/// Reads the exit of the core, on a thread of its own.
///
/// The request to the core blocks, so it does not belong on the thread that
/// draws the windows. The answer is waited for ✓ instead of being looked for
/// every now and then ✓: looking for it would wake the program up twenty times a
/// second ✓ while the answer is not there yet ✓.
async fn read_exit() -> Option<String> {
    let (tx, rx) = futures::channel::oneshot::channel::<Option<String>>();
    std::thread::spawn(move || {
        let Ok(config_path) = crate::features::core_manager::runtime_config_path() else {
            let _ = tx.send(None);
            return;
        };
        let _ = tx.send(exit_of_the_core(&config_path));
    });
    rx.await.ok().flatten()
}

/// The exit of the core: the members every group points at.
///
/// The core says which member every group points at (`GET /proxies`), so the
/// exit is written down as those members. Which group the traffic goes out by is
/// not known here, so every group is taken — a change of any of them means the
/// exit may have changed.
///
/// `None` means the core cannot be asked: the machine then goes out by itself.
fn exit_of_the_core(config_path: &std::path::Path) -> Option<String> {
    let Ok(controller) = crate::features::mihomo_controller::read_controller(config_path) else {
        return None;
    };
    let Ok(selections) = crate::features::mihomo_controller::fetch_selections(&controller) else {
        return None;
    };
    Some(exit_of(&selections))
}

/// The members every group points at, as one line.
///
/// The order does not matter, so the members are put in order of their names: the
/// same members are then the same line, and a change of one of them is a change
/// of the line.
fn exit_of(selections: &crate::features::mihomo_controller::Selections) -> String {
    let mut lines: Vec<String> = selections
        .iter()
        .map(|(group, member)| format!("{group}={member}"))
        .collect();
    lines.sort();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The document one real answer was, with the address and the names of the
    /// network replaced by the ones the standards keep for tests.
    const DOCUMENT: &str = include_str!("fixture.json");

    #[test]
    fn the_report_is_read_out_of_the_document() {
        let report = parse(DOCUMENT).expect("the report");
        assert_eq!(report.ip, "203.0.113.7");
        assert_eq!(report.country_code, "HK");
        assert_eq!(report.place, "Tsuen Wan · Hong Kong");
        assert_eq!(report.network, "AS48266 · Example Networks");
        assert_eq!(report.kind.as_deref(), Some("住宅"));
        assert_eq!(report.usage.as_deref(), Some("运营商"));
        assert_eq!(report.score, Some(70));
        assert_eq!(report.band.as_deref(), Some("高风险"));
        assert_eq!(report.tone.as_deref(), Some("red"));
        assert_eq!(report.quota_remaining, Some(19));
        assert!(report.scored());
        assert_eq!(
            report.assessed_at.as_deref(),
            Some("2026-12-14T12:23:18.529Z")
        );
    }

    #[test]
    fn what_the_score_is_made_of_is_written_down() {
        let report = parse(DOCUMENT).expect("the report");
        assert_eq!(
            report.dimensions,
            vec![
                ("来源评分".to_string(), "27".to_string()),
                ("黑名单".to_string(), "1 项命中".to_string()),
                ("号段".to_string(), "干净".to_string()),
                ("共享用户".to_string(), "1-5 人".to_string()),
            ]
        );
    }

    #[test]
    fn every_source_that_found_something_is_a_hit() {
        let report = parse(DOCUMENT).expect("the report");
        assert_eq!(
            report.risks,
            vec![
                ("VPN".to_string(), "未检出".to_string()),
                ("代理".to_string(), "未检出".to_string()),
                ("Tor".to_string(), "未检出".to_string()),
                ("中继".to_string(), "未检出".to_string()),
                ("机房段".to_string(), "未检出".to_string()),
                ("滥用记录".to_string(), "命中".to_string()),
            ]
        );
    }

    #[test]
    fn a_blacklist_nothing_was_found_on_says_so_without_a_count() {
        // A count of findings is coloured as bad news, so nothing found must not
        // be written as a count.
        let document = r#"{"blocklist": {"listed": [], "checked": 5}}"#;
        let report = parse(document).expect("the report");
        assert_eq!(
            report.dimensions,
            vec![("黑名单".to_string(), "未命中".to_string())]
        );
    }

    #[test]
    fn the_scenes_and_the_services_are_read_in_the_words_of_the_program() {
        let report = parse(DOCUMENT).expect("the report");
        assert_eq!(report.scenes.len(), 11);
        assert_eq!(
            report.scenes.first(),
            Some(&("抖音".to_string(), "可用".to_string()))
        );
        assert_eq!(
            report.services,
            vec![
                ("ChatGPT".to_string(), "不可用".to_string()),
                ("Claude".to_string(), "不可用".to_string()),
                ("Gemini".to_string(), "受限".to_string()),
            ]
        );
    }

    #[test]
    fn an_address_without_a_score_has_neither_a_score_nor_scenes() {
        let document = DOCUMENT.replace("\"scoreAvailable\": true", "\"scoreAvailable\": false");
        assert_ne!(document, DOCUMENT, "the fixture changed shape");
        let report = parse(&document).expect("the report");
        assert_eq!(report.score, None, "the old risk number is not a verdict");
        assert!(!report.scored());
        assert!(
            report.scenes.is_empty(),
            "the scenes of an address that could not be judged are not shown"
        );
        // The rows of the sources keep being shown: they are evidence, not a
        // verdict.
        assert!(!report.risks.is_empty());
        assert!(report.notes.iter().any(|note| note.contains("没有总分")));
    }

    #[test]
    fn the_notes_say_why_the_judgement_is_what_it_is() {
        let report = parse(DOCUMENT).expect("the report");
        assert_eq!(
            report.notes,
            vec![
                "有数据源没答上来".to_string(),
                "数据源独立性未验证".to_string(),
                "结论有限".to_string(),
            ]
        );
    }

    #[test]
    fn a_field_the_program_does_not_know_is_left_alone() {
        let document = r#"{
            "geo": { "ip": "198.51.100.9", "countryCode": "ZZ" },
            "somethingTheInterfaceAddedLater": { "a": 1 },
            "services": [{ "key": "x", "status": "aStatusNobodyKnows" }]
        }"#;
        let report = parse(document).expect("the report");
        assert_eq!(report.ip, "198.51.100.9");
        assert_eq!(report.country_code, "ZZ");
        assert_eq!(report.score, None);
        assert!(report.scenes.is_empty());
        // A word the program does not know is shown as it came, not dropped.
        assert_eq!(
            report.services,
            vec![("x".to_string(), "aStatusNobodyKnows".to_string())]
        );
    }

    #[test]
    fn the_place_is_the_city_and_the_country() {
        let geo = |city: Option<&str>, region: Option<&str>, country: Option<&str>| Geo {
            city: city.map(str::to_string),
            region: region.map(str::to_string),
            country: country.map(str::to_string),
            ..Geo::default()
        };
        // The region is the district of the city, so it is left out.
        assert_eq!(
            place_of(&geo(
                Some("Tsuen Wan"),
                Some("Tsuen Wan District"),
                Some("Hong Kong")
            )),
            "Tsuen Wan · Hong Kong"
        );
        // Without a city the region is the best there is.
        assert_eq!(
            place_of(&geo(None, Some("Tsuen Wan District"), Some("Hong Kong"))),
            "Tsuen Wan District · Hong Kong"
        );
        // A country that is the city is written once.
        assert_eq!(
            place_of(&geo(Some("Singapore"), None, Some("Singapore"))),
            "Singapore"
        );
        assert_eq!(place_of(&Geo::default()), "");
    }

    #[test]
    fn the_network_is_the_number_and_the_name() {
        let geo = |asn: &str, name: &str| Geo {
            asn: Some(asn.to_string()),
            as_name: Some(name.to_string()),
            ..Geo::default()
        };
        // A number that already writes its prefix is not written twice.
        assert_eq!(
            network_of(&geo("AS48266", "Example Networks")),
            "AS48266 · Example Networks"
        );
        assert_eq!(
            network_of(&geo("48266", "Example Networks")),
            "AS48266 · Example Networks"
        );
        assert_eq!(network_of(&geo("", "")), "");
    }

    #[test]
    fn a_report_is_not_read_again_before_it_is_worth_it() {
        // Nothing was read yet.
        assert!(needs_a_new_report(false, None));
        // The way out changed, so the address may be another one.
        assert!(needs_a_new_report(true, Some(Duration::from_secs(60))));
        // The way out changed a moment ago: the read is held back, not dropped.
        assert!(!needs_a_new_report(true, Some(Duration::from_secs(1))));
        // The report is old, whether the way out changed or not.
        assert!(needs_a_new_report(false, Some(MAX_AGE)));
        assert!(!needs_a_new_report(false, Some(Duration::from_secs(60))));
    }

    #[test]
    fn the_reads_left_are_kept_for_the_user() {
        let age = Some(Duration::from_secs(60));
        // Twenty reads a day is the whole budget, so the last ones are the
        // user's.
        assert!(!should_read_on_its_own(
            true,
            age,
            Some(RESERVED_QUOTA),
            false
        ));
        assert!(!should_read_on_its_own(true, age, Some(0), false));
        assert!(should_read_on_its_own(
            true,
            age,
            Some(RESERVED_QUOTA + 1),
            false
        ));
        // A refusal that asked to wait is waited out.
        assert!(!should_read_on_its_own(true, age, Some(19), true));
        // Nothing read yet: the report is worth a read of the day.
        assert!(should_read_on_its_own(false, None, None, false));
    }

    #[test]
    fn a_refusal_says_what_happened() {
        let text = |failure: Failure| failure.to_string();
        assert!(text(Failure::Status {
            status: 429,
            retry_after: Some(30)
        })
        .contains("30 秒"));
        assert!(text(Failure::Status {
            status: 429,
            retry_after: None
        })
        .contains("太快"));
        assert!(text(Failure::Status {
            status: 400,
            retry_after: None
        })
        .contains("不能查"));
        assert!(text(Failure::Status {
            status: 502,
            retry_after: None
        })
        .contains("上游"));
        assert!(text(Failure::Status {
            status: 503,
            retry_after: None
        })
        .contains("额度"));
        assert!(text(Failure::Status {
            status: 418,
            retry_after: None
        })
        .contains("418"));
        assert!(text(Failure::Format("读不懂".to_string())).contains("读不懂"));
    }

    #[test]
    fn the_report_is_kept_between_runs_as_it_was() {
        let report = parse(DOCUMENT).expect("the report");
        let kept = Kept {
            fetched_at: 1_800_000_000,
            report: report.clone(),
        };
        let text = serde_json::to_string(&kept).expect("the text");
        let back: Kept = serde_json::from_str(&text).expect("the report again");
        assert_eq!(back.report, report);
        assert_eq!(back.fetched_at, 1_800_000_000);
    }
}
