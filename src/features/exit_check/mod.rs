//! The exit check: which address the sites see.
//!
//! The core goes out through a proxy, so the traffic of every site can leave
//! through a different address. This module asks a list of sites which address
//! they see: when they all see the same one, there is one exit; when they see
//! different ones, the rules of the core split the traffic.
//!
//! The sites are asked through the proxy port of the core, so what is measured
//! is what the rules of the core do. The question is the one Cloudflare
//! answers everywhere: `/cdn-cgi/trace` tells the address of the caller.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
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

/// The results of a whole check.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The result of every site, in the order the sites are asked.
    pub probes: Vec<Probe>,
}

impl Report {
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

/// The state of the check.
#[derive(Clone, Debug, Default)]
pub struct ExitCheckState {
    /// Whether a check is running.
    pub running: bool,
    /// The reason the last check could not be run.
    pub error: Option<String>,
    /// The results of the last check.
    pub report: Option<Report>,
    /// Whether the requests went through the proxy of the core.
    pub through_core: bool,
}

impl Global for ExitCheckState {}

/// Reads the address out of the answer of a site.
///
/// The answer of `/cdn-cgi/trace` is a list of `key=value` lines; the address
/// is the one of the `ip` line.
pub fn parse_trace(body: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if key.trim() == "ip" {
            let value = value.trim();
            (!value.is_empty()).then(|| value.to_string())
        } else {
            None
        }
    })
}

/// Asks every site which address it sees.
///
/// The requests go through the given proxy (`http://127.0.0.1:7890` for the
/// mixed port of the core ✓); without one they go out directly ✓, which
/// measures the machine itself and not the rules of the core.
///
/// This blocks, so it belongs on a thread of its own.
pub fn run(proxy: Option<&str>) -> Report {
    let client = match client(proxy) {
        Ok(client) => client,
        Err(_) => {
            // The client cannot be built, so every site fails the same way.
            return Report {
                probes: TARGETS
                    .iter()
                    .map(|target| Probe {
                        name: target.name.to_string(),
                        category: target.category.to_string(),
                        host: target.host.to_string(),
                        status: Status::Failed,
                        ip: None,
                        reason: Some("请求无法发出".to_string()),
                        elapsed: Duration::ZERO,
                    })
                    .collect(),
            };
        }
    };

    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, Probe)>> = Mutex::new(Vec::new());
    let workers = CONCURRENCY.min(TARGETS.len()).max(1);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::SeqCst);
                let Some(target) = TARGETS.get(index) else {
                    break;
                };
                let probe = probe(&client, target);
                results.lock().unwrap().push((index, probe));
            });
        }
    });

    let mut results = results.into_inner().unwrap_or_default();
    // The sites keep the order of the list, however they were answered.
    results.sort_by_key(|(index, _)| *index);
    Report {
        probes: results.into_iter().map(|(_, probe)| probe).collect(),
    }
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
            match parse_trace(&body) {
                Some(ip) if success => {
                    probe.status = Status::Ok;
                    probe.ip = Some(ip);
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
    use super::{parse_trace, proxy_from_runtime, Report, Status, TARGETS};

    #[test]
    fn the_address_is_read_out_of_the_answer() {
        let body = "fl=123abc\nh=www.cloudflare.com\nip=203.0.113.7\nts=1700000000.1\n";
        assert_eq!(parse_trace(body), Some("203.0.113.7".to_string()));
    }

    #[test]
    fn an_answer_without_an_address_has_none() {
        assert_eq!(parse_trace("fl=123abc\nh=www.cloudflare.com\n"), None);
        assert_eq!(parse_trace(""), None);
        assert_eq!(parse_trace("ip=\n"), None);
    }

    #[test]
    fn the_address_may_have_spaces_around_it() {
        assert_eq!(
            parse_trace("ip = 203.0.113.7\n"),
            Some("203.0.113.7".to_string())
        );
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
    fn the_summary_counts_the_answers_and_the_exits() {
        let report = Report {
            probes: vec![
                super::Probe {
                    name: "a".to_string(),
                    category: "c".to_string(),
                    host: "a.example".to_string(),
                    status: Status::Ok,
                    ip: Some("203.0.113.7".to_string()),
                    reason: None,
                    elapsed: std::time::Duration::ZERO,
                },
                super::Probe {
                    name: "b".to_string(),
                    category: "c".to_string(),
                    host: "b.example".to_string(),
                    status: Status::Ok,
                    ip: Some("203.0.113.7".to_string()),
                    reason: None,
                    elapsed: std::time::Duration::ZERO,
                },
                super::Probe {
                    name: "c".to_string(),
                    category: "c".to_string(),
                    host: "c.example".to_string(),
                    status: Status::Failed,
                    ip: None,
                    reason: Some("请求超时".to_string()),
                    elapsed: std::time::Duration::ZERO,
                },
            ],
        };
        assert_eq!(report.ok_count(), 2);
        assert_eq!(report.fail_count(), 1);
        assert_eq!(report.exits(), vec!["203.0.113.7".to_string()]);
        assert!(!report.is_split());
    }

    #[test]
    fn different_answers_mean_the_traffic_is_split() {
        let report = Report {
            probes: vec![
                super::Probe {
                    name: "a".to_string(),
                    category: "c".to_string(),
                    host: "a.example".to_string(),
                    status: Status::Ok,
                    ip: Some("203.0.113.7".to_string()),
                    reason: None,
                    elapsed: std::time::Duration::ZERO,
                },
                super::Probe {
                    name: "b".to_string(),
                    category: "c".to_string(),
                    host: "b.example".to_string(),
                    status: Status::Ok,
                    ip: Some("198.51.100.9".to_string()),
                    reason: None,
                    elapsed: std::time::Duration::ZERO,
                },
            ],
        };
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
