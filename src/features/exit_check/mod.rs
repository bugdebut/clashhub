//! The exit check: which address the sites see.
//!
//! The core goes out through a proxy, so the traffic of every site can leave
//! through a different address. This module asks a list of sites which address
//! they see: when they all see the same one, there is one exit; when they see
//! different ones, the rules of the core split the traffic.
//!
//! The sites are asked through the proxy port of the core, so what is measured
//! is what the rules of the core do. The question is the one Cloudflare
//! answers everywhere: `/cdn-cgi/trace` tells the address of the caller, the
//! country that address is in, and the data centre that answered.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use gpui_kit::Global;

/// How long one request may take.
pub const TIMEOUT: Duration = Duration::from_secs(8);

/// How many sites are asked at the same time.
pub const CONCURRENCY: usize = 4;

/// One site the check asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// The name of the site, as it is shown in the table.
    pub name: &'static str,
    /// The group the site belongs to.
    pub category: &'static str,
    /// The host of the site.
    pub host: &'static str,
}

impl Target {
    /// The address the site is asked at.
    pub fn url(&self) -> String {
        format!("https://{}/cdn-cgi/trace", self.host)
    }
}

/// The sites the check asks.
///
/// They are the sites of the `routing-ip-check` script: every one of them is
/// behind Cloudflare, so every one of them answers with the address it sees.
pub const TARGETS: &[Target] = &[
    Target {
        name: "Cloudflare",
        category: "CDN Trace",
        host: "www.cloudflare.com",
    },
    // Finance
    Target {
        name: "wise.com",
        category: "金融",
        host: "wise.com",
    },
    Target {
        name: "revolut.com",
        category: "金融",
        host: "revolut.com",
    },
    Target {
        name: "eToro",
        category: "金融",
        host: "www.etoro.com",
    },
    Target {
        name: "LINE Bank TW",
        category: "金融",
        host: "www.linebank.com.tw",
    },
    Target {
        name: "JKO Pay",
        category: "金融",
        host: "www.jkopay.com",
    },
    Target {
        name: "PX Pay",
        category: "金融",
        host: "www.pxpay.com",
    },
    Target {
        name: "StockFeel",
        category: "金融",
        host: "www.stockfeel.com.tw",
    },
    Target {
        name: "WantGoo",
        category: "金融",
        host: "www.wantgoo.com",
    },
    Target {
        name: "FinLab",
        category: "金融",
        host: "www.finlab.tw",
    },
    // Crypto
    Target {
        name: "coinbase.com",
        category: "加密货币",
        host: "coinbase.com",
    },
    Target {
        name: "okx.com",
        category: "加密货币",
        host: "okx.com",
    },
    Target {
        name: "kraken.com",
        category: "加密货币",
        host: "kraken.com",
    },
    Target {
        name: "Crypto.com",
        category: "加密货币",
        host: "crypto.com",
    },
    Target {
        name: "Bitget",
        category: "加密货币",
        host: "www.bitget.com",
    },
    Target {
        name: "KuCoin",
        category: "加密货币",
        host: "www.kucoin.com",
    },
    Target {
        name: "Bitfinex",
        category: "加密货币",
        host: "www.bitfinex.com",
    },
    Target {
        name: "MaiCoin",
        category: "加密货币",
        host: "www.maicoin.com",
    },
    Target {
        name: "MAX Exchange",
        category: "加密货币",
        host: "max.maicoin.com",
    },
    // AI and work
    Target {
        name: "openai.com",
        category: "AI/办公",
        host: "openai.com",
    },
    Target {
        name: "ChatGPT",
        category: "AI/办公",
        host: "chatgpt.com",
    },
    Target {
        name: "Claude",
        category: "AI/办公",
        host: "claude.ai",
    },
    Target {
        name: "Anthropic",
        category: "AI/办公",
        host: "www.anthropic.com",
    },
    Target {
        name: "Perplexity",
        category: "AI/办公",
        host: "www.perplexity.ai",
    },
    Target {
        name: "Poe",
        category: "AI/办公",
        host: "poe.com",
    },
    Target {
        name: "canva.com",
        category: "AI/办公",
        host: "www.canva.com",
    },
    Target {
        name: "notion.so",
        category: "AI/办公",
        host: "notion.so",
    },
    Target {
        name: "Zoom",
        category: "AI/办公",
        host: "zoom.us",
    },
    // Learning
    Target {
        name: "Udemy",
        category: "学习",
        host: "www.udemy.com",
    },
    // Shopping
    Target {
        name: "Shopify",
        category: "购物",
        host: "www.shopify.com",
    },
    Target {
        name: "iHerb",
        category: "购物",
        host: "www.iherb.com",
    },
    Target {
        name: "Books TW",
        category: "购物",
        host: "www.books.com.tw",
    },
    Target {
        name: "Ruten",
        category: "购物",
        host: "www.ruten.com.tw",
    },
    Target {
        name: "Buy123",
        category: "购物",
        host: "www.buy123.com.tw",
    },
    Target {
        name: "citiesocial",
        category: "购物",
        host: "www.citiesocial.com",
    },
    // Forum
    Target {
        name: "Dcard",
        category: "论坛",
        host: "dcard.tw",
    },
    Target {
        name: "Bahamut",
        category: "论坛",
        host: "www.gamer.com.tw",
    },
    Target {
        name: "Plurk",
        category: "论坛",
        host: "www.plurk.com",
    },
    // Media
    Target {
        name: "PanSci",
        category: "媒体",
        host: "pansci.asia",
    },
    Target {
        name: "chinatimes.com",
        category: "媒体",
        host: "www.chinatimes.com",
    },
    // Career
    Target {
        name: "104.com.tw",
        category: "求职",
        host: "www.104.com.tw",
    },
    // Government
    Target {
        name: "GSN",
        category: "政府",
        host: "gsn.nat.gov.tw",
    },
];

/// The categories the sites are in, in the order they are first seen.
pub fn categories() -> Vec<&'static str> {
    let mut categories: Vec<&'static str> = Vec::new();
    for target in TARGETS {
        if !categories.contains(&target.category) {
            categories.push(target.category);
        }
    }
    categories
}

/// The countries of the Cloudflare data centres.
///
/// The name of a data centre is the code of the airport or the city it is in
/// (`HKG` is Hong Kong), so the country of it is written out here. The data
/// centres that are not in the table are shown without a flag.
const COLO_COUNTRIES: &[(&str, &str)] = &[
    // The Americas
    ("ATL", "US"),
    ("BNA", "US"),
    ("BOS", "US"),
    ("DFW", "US"),
    ("DEN", "US"),
    ("DTW", "US"),
    ("EWR", "US"),
    ("HNL", "US"),
    ("IAD", "US"),
    ("IAH", "US"),
    ("LAX", "US"),
    ("LAS", "US"),
    ("MCI", "US"),
    ("MCO", "US"),
    ("MIA", "US"),
    ("MSP", "US"),
    ("ORD", "US"),
    ("PDX", "US"),
    ("PHL", "US"),
    ("PHX", "US"),
    ("PIT", "US"),
    ("SAN", "US"),
    ("SEA", "US"),
    ("SJC", "US"),
    ("SLC", "US"),
    ("SMF", "US"),
    ("STL", "US"),
    ("TPA", "US"),
    ("YUL", "CA"),
    ("YYZ", "CA"),
    ("YVR", "CA"),
    ("MEX", "MX"),
    ("GRU", "BR"),
    ("SCL", "CL"),
    ("EZE", "AR"),
    ("BOG", "CO"),
    ("LIM", "PE"),
    // Europe
    ("AMS", "NL"),
    ("ARN", "SE"),
    ("ATH", "GR"),
    ("BCN", "ES"),
    ("BFS", "GB"),
    ("BHX", "GB"),
    ("BRU", "BE"),
    ("BUD", "HU"),
    ("CDG", "FR"),
    ("CPH", "DK"),
    ("DUB", "IE"),
    ("DUS", "DE"),
    ("EDI", "GB"),
    ("EIN", "NL"),
    ("FJR", "AE"),
    ("FRA", "DE"),
    ("GLA", "GB"),
    ("GVA", "CH"),
    ("HEL", "FI"),
    ("KEF", "IS"),
    ("LHR", "GB"),
    ("LIS", "PT"),
    ("LUX", "LU"),
    ("MAD", "ES"),
    ("MAN", "GB"),
    ("MRS", "FR"),
    ("MUC", "DE"),
    ("NCE", "FR"),
    ("OSL", "NO"),
    ("OTP", "RO"),
    ("PRG", "CZ"),
    ("SOF", "BG"),
    ("STR", "DE"),
    ("TXL", "DE"),
    ("VIE", "AT"),
    ("WAW", "PL"),
    ("ZRH", "CH"),
    // Asia
    ("BKK", "TH"),
    ("BLR", "IN"),
    ("BOM", "IN"),
    ("CGK", "ID"),
    ("DEL", "IN"),
    ("HAN", "VN"),
    ("HKG", "HK"),
    ("ICN", "KR"),
    ("KHH", "TW"),
    ("KIX", "JP"),
    ("MAA", "IN"),
    ("MNL", "PH"),
    ("NRT", "JP"),
    ("PEK", "CN"),
    ("PVG", "CN"),
    ("SIN", "SG"),
    ("SGN", "VN"),
    ("TPE", "TW"),
    // The Middle East and Africa
    ("AUH", "AE"),
    ("BAH", "BH"),
    ("CAI", "EG"),
    ("CPT", "ZA"),
    ("DMM", "SA"),
    ("DOH", "QA"),
    ("DXB", "AE"),
    ("JNB", "ZA"),
    ("KWI", "KW"),
    ("MCT", "OM"),
    ("RUH", "SA"),
    ("TLV", "IL"),
    // Oceania
    ("AKL", "NZ"),
    ("BNE", "AU"),
    ("CHC", "NZ"),
    ("MEL", "AU"),
    ("PER", "AU"),
    ("SYD", "AU"),
    ("WLG", "NZ"),
];

/// The country a data centre is in.
pub fn colo_country(colo: &str) -> Option<&'static str> {
    COLO_COUNTRIES
        .iter()
        .find(|(code, _)| *code == colo)
        .map(|(_, country)| *country)
}

/// The flags the system cannot draw.
///
/// macOS has no picture for the flag of Taiwan and draws a placeholder in its
/// place, so the name of the country is written instead of a broken picture.
const MISSING_FLAGS: &[&str] = &["TW"];

/// The flag of a country, from its two-letter code.
///
/// The flag is written with the two letters of the country as the two halves
/// of a regional indicator symbol.
pub fn flag_of(country: &str) -> Option<String> {
    if MISSING_FLAGS.contains(&country) {
        return None;
    }
    let mut letters = country.chars();
    let first = letters.next()?;
    let second = letters.next()?;
    if letters.next().is_some() {
        return None;
    }
    if !first.is_ascii_alphabetic() || !second.is_ascii_alphabetic() {
        return None;
    }
    let mut flag = String::new();
    for letter in [first, second] {
        let code = 0x1F1E6 + (letter.to_ascii_uppercase() as u32 - 'A' as u32);
        flag.push(char::from_u32(code)?);
    }
    Some(flag)
}

/// What a site answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    /// The address the site sees.
    pub ip: Option<String>,
    /// The country the address is in.
    pub loc: Option<String>,
    /// The data centre that answered.
    pub colo: Option<String>,
}

/// Reads the answer of a site.
///
/// The answer of `/cdn-cgi/trace` is a list of `key=value` lines: the address
/// is the one of the `ip` line, the country of that address is the `loc` line
/// and the data centre that answered is the `colo` line.
pub fn parse_trace(body: &str) -> Trace {
    let mut trace = Trace::default();
    for line in body.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match key.trim() {
            "ip" => trace.ip = Some(value.to_string()),
            "loc" => trace.loc = Some(value.to_string()),
            "colo" => trace.colo = Some(value.to_string()),
            _ => {}
        }
    }
    trace
}

/// Whether the site answered with an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The site answered and told the address it sees.
    Ok,
    /// The site did not answer, or answered without an address.
    Failed,
}

/// The result of one site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    /// The name of the site.
    pub name: String,
    /// The group the site belongs to.
    pub category: String,
    /// The host of the site.
    pub host: String,
    /// Whether the site answered.
    pub status: Status,
    /// The address the site sees, when it answered.
    pub ip: Option<String>,
    /// The country the address is in, when it answered.
    pub loc: Option<String>,
    /// The data centre that answered, when it answered.
    pub colo: Option<String>,
    /// Why the site did not answer, when it did not.
    pub reason: Option<String>,
    /// How long the request took.
    pub elapsed: Duration,
}

impl Probe {
    /// The text of the result, for the table.
    pub fn outcome(&self) -> String {
        match self.status {
            Status::Ok => "成功".to_string(),
            Status::Failed => self.reason.clone().unwrap_or_else(|| "失败".to_string()),
        }
    }
}

/// The results of a check.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The result of every site that answered.
    pub probes: Vec<Probe>,
}

impl Report {
    /// Puts the result of a site in place of the old one.
    pub fn put(&mut self, probe: Probe) {
        match self.probes.iter_mut().find(|old| old.name == probe.name) {
            Some(old) => *old = probe,
            None => self.probes.push(probe),
        }
    }

    /// How many sites answered.
    pub fn ok_count(&self) -> usize {
        self.probes
            .iter()
            .filter(|probe| probe.status == Status::Ok)
            .count()
    }

    /// How many sites did not answer.
    pub fn fail_count(&self) -> usize {
        self.probes.len() - self.ok_count()
    }

    /// The addresses the sites saw, each one once, in the order they were
    /// seen.
    pub fn exits(&self) -> Vec<String> {
        let mut exits: Vec<String> = Vec::new();
        for probe in self.probes.iter() {
            if let Some(ip) = &probe.ip {
                if !exits.contains(ip) {
                    exits.push(ip.clone());
                }
            }
        }
        exits
    }

    /// Whether the sites saw more than one address.
    pub fn is_split(&self) -> bool {
        self.exits().len() > 1
    }
}

/// What the check sends back to the program.
#[derive(Clone, Debug)]
pub enum Message {
    /// The answer of a site.
    Probe(Probe),
    /// The check is over; every site was asked.
    Done,
}

/// The state of the check.
#[derive(Clone, Debug, Default)]
pub struct ExitCheckState {
    /// Whether a check is running.
    pub running: bool,
    /// The reason the last check could not be run.
    pub error: Option<String>,
    /// The results of the check, as they came in.
    pub report: Report,
    /// Whether the requests went through the proxy of the core.
    pub through_core: bool,
}

impl Global for ExitCheckState {}

/// Asks the given sites which address they see.
///
/// Every answer is sent through the channel as it comes in ✓, so the page can
/// show it right away ✓.
///
/// The requests go through the given proxy (`http://127.0.0.1:7890` for the
/// mixed port of the core ✓); without one they go out directly ✓, which
/// measures the machine itself and not the rules of the core.
///
/// This blocks, so it belongs on a thread of its own.
pub fn run(targets: &[Target], proxy: Option<&str>, tx: Sender<Message>) {
    let client = match client(proxy) {
        Ok(client) => client,
        Err(_) => {
            // The client cannot be built, so every site fails the same way.
            for target in targets {
                let _ = tx.send(Message::Probe(Probe {
                    name: target.name.to_string(),
                    category: target.category.to_string(),
                    host: target.host.to_string(),
                    status: Status::Failed,
                    ip: None,
                    loc: None,
                    colo: None,
                    reason: Some("请求无法发出".to_string()),
                    elapsed: Duration::ZERO,
                }));
            }
            return;
        }
    };

    let next = AtomicUsize::new(0);
    let workers = CONCURRENCY.min(targets.len()).max(1);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::SeqCst);
                let Some(target) = targets.get(index) else {
                    break;
                };
                let probe = probe(&client, target);
                let _ = tx.send(Message::Probe(probe));
            });
        }
    });
}

/// The client the requests are made with.
fn client(proxy: Option<&str>) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(TIMEOUT)
        .user_agent(
            "Mozilla/5.0 (compatible; yanet-clash exit check; +https://github.com/rexffan/routing-ip-check)",
        );
    if let Some(proxy) = proxy {
        let proxy = reqwest::Proxy::all(proxy).map_err(|error| format!("代理地址无效：{error}"))?;
        builder = builder.proxy(proxy);
    }
    builder
        .build()
        .map_err(|error| format!("创建请求失败：{error}"))
}

/// Asks one site which address it sees.
fn probe(client: &reqwest::blocking::Client, target: &Target) -> Probe {
    let started = Instant::now();
    let url = target.url();
    let mut probe = Probe {
        name: target.name.to_string(),
        category: target.category.to_string(),
        host: target.host.to_string(),
        status: Status::Failed,
        ip: None,
        loc: None,
        colo: None,
        reason: None,
        elapsed: Duration::ZERO,
    };
    match client.get(&url).send() {
        Err(error) => {
            probe.reason = Some(reason_of(&error));
        }
        Ok(response) => {
            let code = response.status().as_u16();
            let success = response.status().is_success();
            let body = response.text().unwrap_or_default();
            let trace = parse_trace(&body);
            match trace.ip {
                Some(ip) if success => {
                    probe.status = Status::Ok;
                    probe.ip = Some(ip);
                    probe.loc = trace.loc;
                    probe.colo = trace.colo;
                }
                _ => {
                    probe.reason = Some(format!("没有读到出口地址（HTTP {code}）"));
                }
            }
        }
    }
    probe.elapsed = started.elapsed();
    probe
}

/// What to say when the request did not get through.
fn reason_of(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "请求超时".to_string()
    } else if error.is_connect() {
        "连接失败".to_string()
    } else if error.is_body() || error.is_decode() {
        "回答读不出来".to_string()
    } else {
        "请求失败".to_string()
    }
}

/// The proxy of the core, read from the runtime configuration.
///
/// The mixed port is used first ✓, because it speaks HTTP as well ✓; the HTTP
/// port is the second choice ✓. Without either of them the requests go out
/// directly ✓.
pub fn proxy_from_runtime(text: &str) -> Option<String> {
    let document: serde_yaml::Value = serde_yaml::from_str(text).ok()?;
    let port = ["mixed-port", "port"]
        .iter()
        .find_map(|key| document.get(*key).and_then(|value| value.as_u64()))
        .filter(|port| *port > 0)?;
    Some(format!("http://127.0.0.1:{port}"))
}

#[cfg(test)]
mod tests {
    use super::{
        categories, colo_country, flag_of, parse_trace, proxy_from_runtime, Report, Status, Trace,
        TARGETS,
    };

    #[test]
    fn the_address_is_read_out_of_the_answer() {
        let body = "fl=123abc\nh=www.cloudflare.com\nip=203.0.113.7\nts=1700000000.1\n";
        let trace = parse_trace(body);
        assert_eq!(trace.ip, Some("203.0.113.7".to_string()));
        assert_eq!(trace.loc, None);
        assert_eq!(trace.colo, None);
    }

    #[test]
    fn the_country_and_the_data_centre_are_read_out_of_the_answer() {
        let body = "ip=203.0.113.7\ncolo=HKG\nloc=HK\nhttp=http/2\n";
        let trace = parse_trace(body);
        assert_eq!(trace.ip, Some("203.0.113.7".to_string()));
        assert_eq!(trace.colo, Some("HKG".to_string()));
        assert_eq!(trace.loc, Some("HK".to_string()));
    }

    #[test]
    fn an_answer_without_an_address_has_none() {
        let trace = parse_trace("fl=123abc\nh=www.cloudflare.com\n");
        assert_eq!(trace.ip, None);
        assert_eq!(parse_trace(""), Trace::default());
        assert_eq!(parse_trace("ip=\n").ip, None);
    }

    #[test]
    fn the_address_may_have_spaces_around_it() {
        assert_eq!(
            parse_trace("ip = 203.0.113.7\n").ip,
            Some("203.0.113.7".to_string())
        );
    }

    #[test]
    fn the_flag_the_system_cannot_draw_is_not_written() {
        // macOS draws a placeholder in the place of the flag of Taiwan.
        assert_eq!(flag_of("TW"), None);
    }

    #[test]
    fn the_flag_is_written_with_the_letters_of_the_country() {
        assert_eq!(flag_of("HK"), Some("🇭🇰".to_string()));
        assert_eq!(flag_of("JP"), Some("🇯🇵".to_string()));
        assert_eq!(flag_of("us"), Some("🇺🇸".to_string()));
        // A code that is not two letters has no flag.
        assert_eq!(flag_of("H"), None);
        assert_eq!(flag_of("HKG"), None);
        assert_eq!(flag_of("12"), None);
        assert_eq!(flag_of(""), None);
    }

    #[test]
    fn the_data_centres_are_told_where_they_are() {
        assert_eq!(colo_country("HKG"), Some("HK"));
        assert_eq!(colo_country("NRT"), Some("JP"));
        assert_eq!(colo_country("LAX"), Some("US"));
        // A data centre that is not in the table has no country.
        assert_eq!(colo_country("ZZZ"), None);
    }

    #[test]
    fn every_site_is_asked_at_the_trace_of_cloudflare() {
        for target in TARGETS {
            assert!(
                target.url().ends_with("/cdn-cgi/trace"),
                "{} is not asked at the trace of Cloudflare",
                target.name
            );
        }
    }

    #[test]
    fn the_sites_are_told_apart_by_their_names() {
        let mut names: Vec<&str> = TARGETS.iter().map(|target| target.name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(count, names.len(), "the same site is in the list twice");
    }

    #[test]
    fn the_categories_are_told_apart() {
        let categories = categories();
        let mut sorted = categories.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            categories.len(),
            sorted.len(),
            "a category is twice in the list"
        );
        // Every site is in a category of the list.
        for target in TARGETS {
            assert!(
                categories.contains(&target.category),
                "{} is in a category that is not in the list",
                target.name
            );
        }
    }

    #[test]
    fn the_summary_counts_the_answers_and_the_exits() {
        let mut report = Report::default();
        report.put(super::Probe {
            name: "a".to_string(),
            category: "c".to_string(),
            host: "a.example".to_string(),
            status: Status::Ok,
            ip: Some("203.0.113.7".to_string()),
            loc: Some("HK".to_string()),
            colo: Some("HKG".to_string()),
            reason: None,
            elapsed: std::time::Duration::ZERO,
        });
        report.put(super::Probe {
            name: "b".to_string(),
            category: "c".to_string(),
            host: "b.example".to_string(),
            status: Status::Ok,
            ip: Some("203.0.113.7".to_string()),
            loc: Some("HK".to_string()),
            colo: Some("HKG".to_string()),
            reason: None,
            elapsed: std::time::Duration::ZERO,
        });
        report.put(super::Probe {
            name: "c".to_string(),
            category: "c".to_string(),
            host: "c.example".to_string(),
            status: Status::Failed,
            ip: None,
            loc: None,
            colo: None,
            reason: Some("请求超时".to_string()),
            elapsed: std::time::Duration::ZERO,
        });
        assert_eq!(report.ok_count(), 2);
        assert_eq!(report.fail_count(), 1);
        assert_eq!(report.exits(), vec!["203.0.113.7".to_string()]);
        assert!(!report.is_split());
    }

    #[test]
    fn the_answer_of_a_site_replaces_the_old_one() {
        let mut report = Report::default();
        for _ in 0..2 {
            report.put(super::Probe {
                name: "a".to_string(),
                category: "c".to_string(),
                host: "a.example".to_string(),
                status: Status::Ok,
                ip: Some("203.0.113.7".to_string()),
                loc: None,
                colo: None,
                reason: None,
                elapsed: std::time::Duration::ZERO,
            });
        }
        assert_eq!(report.probes.len(), 1);
    }

    #[test]
    fn different_answers_mean_the_traffic_is_split() {
        let mut report = Report::default();
        for (name, ip) in [("a", "203.0.113.7"), ("b", "198.51.100.9")] {
            report.put(super::Probe {
                name: name.to_string(),
                category: "c".to_string(),
                host: "a.example".to_string(),
                status: Status::Ok,
                ip: Some(ip.to_string()),
                loc: None,
                colo: None,
                reason: None,
                elapsed: std::time::Duration::ZERO,
            });
        }
        assert_eq!(report.exits().len(), 2);
        assert!(report.is_split());
    }

    #[test]
    fn the_proxy_of_the_core_is_read_out_of_the_runtime_configuration() {
        assert_eq!(
            proxy_from_runtime("mixed-port: 7890\n"),
            Some("http://127.0.0.1:7890".to_string())
        );
        assert_eq!(
            proxy_from_runtime("port: 7892\n"),
            Some("http://127.0.0.1:7892".to_string())
        );
        // The mixed port comes first.
        assert_eq!(
            proxy_from_runtime("mixed-port: 7890\nport: 7892\n"),
            Some("http://127.0.0.1:7890".to_string())
        );
        // Without a port the requests go out directly.
        assert_eq!(proxy_from_runtime("mode: rule\n"), None);
        assert_eq!(proxy_from_runtime("mixed-port: 0\n"), None);
    }
}
