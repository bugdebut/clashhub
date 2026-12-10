//! The unlock check: which services work on this address.
//!
//! The core goes out through a proxy, so every service can be reached through
//! a different exit. This module asks each service whether it is available
//! here, and which country it sees, so the user sees whether the rules of the
//! core let the services through.
//!
//! The methods are the ones of the
//! [unlock-check](https://github.com/yt1988/unlock-check) project (MIT © 2026
//! yt1988): a service's own region API, its own Cloudflare edge, the redirects
//! it adds, and whether it opens at all. In a browser most of those answers
//! cannot be read (no CORS); here they can.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::Global;

mod services;

pub use services::SERVICES;

/// How long one request may take.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// The countries Netflix is tried in, after the ones the other services see.
const NETFLIX_TRY: &str = "JP SG HK TW KR GB DE FR CA AU IN BR MX ES IT NL TR TH MY ID PH VN AE SA IL PL SE NO DK FI CH AT BE IE PT AR CL CO NZ ZA EG UA RO CZ HU GR";

/// The category a service belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// The AI services.
    Ai,
    /// The streaming services.
    Video,
    /// The social apps.
    Social,
    /// The services of one place.
    Local,
}

impl Category {
    /// The name of the category, as it is shown.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ai => "AI",
            Self::Video => "影视",
            Self::Social => "社交",
            Self::Local => "地区",
        }
    }
}

/// One service the check asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Service {
    /// The stable name of the service.
    pub id: &'static str,
    /// The name shown.
    pub name: &'static str,
    /// The group the service belongs to.
    pub category: Category,
    /// How the service is asked.
    pub probe: Probe,
    /// The countries where the service is offered.
    pub allow: Option<&'static str>,
    /// The countries where the service is not offered.
    pub deny: Option<&'static str>,
    /// The one country the service serves.
    pub only: Option<&'static str>,
    /// The address to ask when the main one fails.
    pub fallback: Option<&'static str>,
}

/// How a service is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    /// The service's own region API.
    Api {
        url: &'static str,
        read: Reader,
        init: Option<Init>,
        edge: Option<&'static str>,
    },
    /// The service's own Cloudflare edge: the trace tells the country it sees.
    Trace { url: &'static str },
    /// The answer is a script (JSONP), so the callback around it is stripped.
    Jsonp { url: &'static str, read: Reader },
    /// The redirects the service adds.
    Hops { url: &'static str, zero: bool },
    /// Netflix's country paths.
    Netflix,
    /// Whether the service opens at all.
    Reach { url: &'static str },
}

/// The request a service needs before it answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Init {
    /// The method of the request.
    pub method: &'static str,
    /// The body of the request.
    pub body: &'static str,
}

/// How the answer of a service is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    Openai,
    Dazn,
    Kktv,
    Philo,
    Tvb,
    Sbs,
    Nbc,
    Dmm,
    Shudder,
    Bein,
    Zdf,
    Fod,
    Mgtv,
    Qq,
    Ten,
    Molotov,
    Nhk,
    Sling,
    Itv,
    Telasa,
    Aetv,
    Catchplay,
    Bbc,
}

/// What a service answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// Whether the service says it is available here.
    pub ok: Option<bool>,
    /// The country the service sees.
    pub cc: Option<String>,
    /// Whether the service can be reached.
    pub reach: Option<bool>,
    /// The redirects the service adds.
    pub hops: Option<usize>,
    /// The address the service sees.
    pub ip: Option<String>,
    /// Why the request failed.
    pub error: Option<String>,
    /// How long the connection to the service took.
    ///
    /// This is the delay of the route ✓: the tunnel ✓ and the handshake with
    /// the service ✓ are in it ✓, and the answer of the service is not ✓.
    pub handshake: Option<Duration>,
}

/// What the check says about a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The service is available here.
    Ok,
    /// The service is not available here.
    No,
    /// The service opens, but there is no rule to judge it by.
    Unknown,
    /// The service could not be reached.
    Failed,
}

impl Status {
    /// The text of the status, as it is shown.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "可用",
            Self::No => "不可用",
            Self::Unknown => "未知",
            Self::Failed => "连不上",
        }
    }

    /// The order the statuses are sorted by: the ones that work come first.
    pub fn order(self) -> u8 {
        match self {
            Self::Ok => 0,
            Self::No => 1,
            Self::Unknown => 2,
            Self::Failed => 3,
        }
    }
}

/// How the answer of a service was got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// The service's own region API answered.
    Api,
    /// The service's own Cloudflare edge answered.
    Edge,
    /// The redirects the service adds told it.
    Hops,
    /// The country the other services see was used.
    Guess,
}

impl How {
    /// The text of the way, as it is shown.
    pub fn name(self) -> &'static str {
        match self {
            Self::Api => "接口",
            Self::Edge => "边缘",
            Self::Hops => "重定向",
            Self::Guess => "推断",
        }
    }
}

/// The verdict for one service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// The stable name of the service.
    pub id: String,
    /// The name shown.
    pub name: String,
    /// The group the service belongs to.
    pub category: Category,
    /// What the check says about it.
    pub status: Status,
    /// The country the service sees.
    pub cc: Option<String>,
    /// How the answer was got.
    pub how: How,
    /// How long the connection to the service took.
    pub handshake: Option<Duration>,
    /// Why the request failed, when it did.
    pub reason: Option<String>,
}

/// The state of the check.
#[derive(Clone, Debug, Default)]
pub struct UnlockCheckState {
    /// Whether a check is running.
    pub running: bool,
    /// The services that are being checked right now.
    ///
    /// A service that is checked again keeps the verdict of last time until the
    /// new one comes ✓, so the page needs to know which ones are being asked
    /// ✓ to show that they are on their way ✓.
    pub pending: Vec<String>,
    /// The reason the last check could not be run.
    pub error: Option<String>,
    /// The verdicts, as they came in.
    pub verdicts: Vec<Verdict>,
    /// Whether the requests went through the proxy of the core.
    pub through_core: bool,
}

impl UnlockCheckState {
    /// Forgets the verdicts of the given services.
    ///
    /// The services are asked again ✓, so the verdicts of last time are not
    /// true any more ✓ and are gone ✓; the name and the group of the service
    /// stay ✓.
    pub fn clear(&mut self, ids: &[String]) {
        self.verdicts
            .retain(|verdict| !ids.iter().any(|id| id == &verdict.id));
    }

    /// Forgets the verdicts of the last check.
    ///
    /// A check that is running keeps going: what it answers comes back.
    pub fn forget_results(&mut self) {
        self.verdicts = Vec::new();
    }
}

/// Forgets the verdicts of the last check, so what they hold is given back.
pub fn forget(cx: &mut gpui_kit::App) {
    cx.default_global::<UnlockCheckState>().forget_results();
}

impl Global for UnlockCheckState {}

/// What the check sends back to the program.
pub enum Message {
    /// The verdict of a service.
    Verdict(Verdict),
    /// The check is over.
    Done,
}

/// Whether a service is offered in a country by its published rules.
///
/// `None` when the service publishes no rules or the country is unknown.
pub fn offered(service: &Service, country: &str) -> Option<bool> {
    if let Some(only) = service.only {
        return Some(country == only);
    }
    if let Some(allow) = service.allow {
        return Some(has(allow, country));
    }
    if let Some(deny) = service.deny {
        return Some(!has(deny, country));
    }
    None
}

/// The country to assume for a service whose own answer cannot be read: the
/// one most services see.
pub fn guess_country(countries: &[String]) -> Option<String> {
    let mut best: Option<String> = None;
    let mut most = 0;
    for country in countries {
        let count = countries.iter().filter(|other| *other == country).count();
        if count > most {
            best = Some(country.clone());
            most = count;
        }
    }
    best
}

/// The verdict for one service from what its probe got.
///
/// The country most services see is used for the services whose own answer
/// cannot be read.
pub fn judge(service: &Service, answer: &Answer, guess: Option<&str>) -> Verdict {
    let (status, cc, how) = match &service.probe {
        Probe::Api { .. } | Probe::Jsonp { .. } => {
            if answer.error.is_some() {
                (Status::Failed, None, How::Api)
            } else if answer.ok.is_none() {
                by_list(service, guess, How::Guess)
            } else {
                (
                    if answer.ok == Some(true) {
                        Status::Ok
                    } else {
                        Status::No
                    },
                    answer.cc.clone(),
                    How::Api,
                )
            }
        }
        Probe::Trace { .. } => {
            if answer.error.is_none() {
                by_list(service, answer.cc.as_deref(), How::Edge)
            } else if answer.reach == Some(true) {
                by_list(service, guess, How::Guess)
            } else {
                (Status::Failed, None, How::Edge)
            }
        }
        Probe::Netflix => {
            if answer.reach == Some(false) {
                (Status::Failed, None, How::Hops)
            } else if let Some(country) = &answer.cc {
                by_list(service, Some(country), How::Hops)
            } else {
                match guess {
                    Some(country) if offered(service, country) == Some(false) => {
                        by_list(service, Some(country), How::Guess)
                    }
                    _ => (Status::Unknown, None, How::Hops),
                }
            }
        }
        Probe::Hops { zero, .. } => {
            if answer.reach == Some(false) {
                (Status::Failed, None, How::Hops)
            } else {
                match answer.hops {
                    None => match service.only {
                        Some(_) => by_list(service, guess, How::Guess),
                        None => (Status::Unknown, None, How::Guess),
                    },
                    Some(hops) => {
                        let available = if *zero { hops == 0 } else { hops > 0 };
                        (
                            if available { Status::Ok } else { Status::No },
                            if available {
                                service.only.map(str::to_string)
                            } else {
                                None
                            },
                            How::Hops,
                        )
                    }
                }
            }
        }
        Probe::Reach { .. } => {
            if answer.reach == Some(false) {
                (Status::Failed, None, How::Guess)
            } else {
                by_list(service, guess, How::Guess)
            }
        }
    };
    Verdict {
        id: service.id.to_string(),
        name: service.name.to_string(),
        category: service.category,
        status,
        cc,
        how,
        handshake: answer.handshake,
        reason: answer.error.clone(),
    }
}

/// The verdict of a service whose own answer does not tell whether it is
/// available: its published rules and the country it sees decide.
fn by_list(service: &Service, country: Option<&str>, how: How) -> (Status, Option<String>, How) {
    match country {
        Some(country) => match offered(service, country) {
            Some(true) => (Status::Ok, Some(country.to_string()), how),
            Some(false) => (Status::No, Some(country.to_string()), how),
            None => (Status::Unknown, Some(country.to_string()), how),
        },
        None => (Status::Unknown, None, how),
    }
}

/// Whether the list of countries holds the country.
fn has(list: &str, country: &str) -> bool {
    list.split_whitespace().any(|one| one == country)
}

/// Asks the given services whether they are available here.
///
/// Every verdict is sent through the channel as it comes in ✓. The services
/// that can tell which country they see are asked first ✓, so the country the
/// other services see is known before they are asked ✓.
///
/// The requests go through the given proxy (`http://127.0.0.1:7890` for the
/// mixed port of the core ✓); without one they go out directly ✓.
///
/// `concurrency` is how many services are asked at the same time ✓; one is a
/// queue ✓.
///
/// This blocks, so it belongs on a thread of its own.
pub fn run(
    targets: Vec<&'static Service>,
    proxy: Option<&str>,
    concurrency: usize,
    tx: Sender<Message>,
) {
    let client = match client(proxy) {
        Ok(client) => client,
        Err(_) => {
            for service in &targets {
                let _ = tx.send(Message::Verdict(Verdict {
                    id: service.id.to_string(),
                    name: service.name.to_string(),
                    category: service.category,
                    status: Status::Failed,
                    cc: None,
                    how: How::Api,
                    handshake: None,
                    reason: Some("请求无法发出".to_string()),
                }));
            }
            let _ = tx.send(Message::Done);
            return;
        }
    };

    // The services that can tell which country they see go first: the country
    // most of them see is what the others are judged by.
    let (traces, others): (Vec<&'static Service>, Vec<&'static Service>) = targets
        .iter()
        .copied()
        .partition(|service| matches!(service.probe, Probe::Trace { .. }));

    let mut countries: Vec<String> = Vec::new();
    let mut answers: Vec<(&'static Service, Answer)> = Vec::new();
    let client = Arc::new(client);
    for (service, answer) in ask(client.clone(), proxy, concurrency, &traces) {
        if let Some(country) = &answer.cc {
            countries.push(country.clone());
        }
        answers.push((service, answer));
    }
    let guess = guess_country(&countries);
    for (service, answer) in answers {
        let verdict = judge(service, &answer, guess.as_deref());
        let _ = tx.send(Message::Verdict(verdict));
    }

    // The rest is asked and the answers go out as they come in.
    for (service, answer) in ask(client.clone(), proxy, concurrency, &others) {
        let verdict = judge(service, &answer, guess.as_deref());
        let _ = tx.send(Message::Verdict(verdict));
    }
    let _ = tx.send(Message::Done);
}

/// Asks the given services, a few at a time.
///
/// The answers are handed over as they come in ✓, so the table fills up while
/// the check is running ✓.
fn ask(
    client: Arc<reqwest::blocking::Client>,
    proxy: Option<&str>,
    concurrency: usize,
    services: &[&'static Service],
) -> Receiver<(&'static Service, Answer)> {
    let (tx, rx) = channel();
    let next = Arc::new(AtomicUsize::new(0));
    let workers = concurrency.min(services.len()).max(1);
    for _ in 0..workers {
        let next = next.clone();
        let tx = tx.clone();
        let client = client.clone();
        let services = services.to_vec();
        // The address of the proxy is copied ✓, so the thread owns it ✓.
        let proxy = proxy.map(str::to_string);
        std::thread::spawn(move || loop {
            let index = next.fetch_add(1, Ordering::SeqCst);
            let Some(&service) = services.get(index) else {
                break;
            };
            // One service is asked for five seconds in all: the service may
            // be asked several times, and the reader waits for one answer.
            let deadline = Instant::now() + TIMEOUT;
            let answer = ask_one(&client, proxy.as_deref(), service, deadline);
            let _ = tx.send((service, answer));
        });
    }
    // The last sender is dropped here, so the channel ends when the workers
    // are done.
    drop(tx);
    rx
}

/// Asks one service whether it is available here.
///
/// The deadline is when the asking stops ✓: the service may be asked several
/// times ✓ (its own answer ✓, its edge ✓, the fallback ✓), and the reader
/// does not wait longer than the timeout ✓.
fn ask_one(
    client: &reqwest::blocking::Client,
    proxy: Option<&str>,
    service: &'static Service,
    deadline: Instant,
) -> Answer {
    let mut answer = Answer::default();
    match &service.probe {
        Probe::Api {
            url,
            read,
            init,
            edge,
        } => {
            match send(client, url, init.as_ref(), deadline) {
                Err(error) => {
                    answer.error = Some(error);
                    if let Some(edge) = edge {
                        // The service's own edge still knows the country.
                        if let Ok(edge) = client.get(*edge).timeout(left(deadline)).send() {
                            if let Ok(body) = edge.text() {
                                answer.cc = trace_country(&body);
                            }
                        }
                    }
                }
                Ok((status, body)) => {
                    answer.ok = read_answer(*read, status, &body);
                    answer.cc = read_country(*read, status, &body);
                    answer.ip = read_ip(*read, status, &body);
                    answer.reach = Some(true);
                }
            }
        }
        Probe::Trace { url } => match client.get(*url).timeout(left(deadline)).send() {
            Err(error) => {
                answer.error = Some(reason_of(&error));
                answer.reach = Some(false);
            }
            Ok(response) => {
                let body = response.text().unwrap_or_default();
                answer.cc = trace_country(&body);
                answer.reach = Some(true);
                if answer.cc.is_none() {
                    answer.error = Some("没有读到国家".to_string());
                }
            }
        },
        Probe::Jsonp { url, read } => match client.get(*url).timeout(left(deadline)).send() {
            Err(error) => answer.error = Some(reason_of(&error)),
            Ok(response) => {
                let status = response.status().as_u16();
                let body = response.text().unwrap_or_default();
                let body = strip_jsonp(&body);
                answer.ok = read_answer(*read, status, &body);
                answer.cc = read_country(*read, status, &body);
                answer.ip = read_ip(*read, status, &body);
                answer.reach = Some(true);
            }
        },
        Probe::Hops { url, .. } => {
            let (hops, status) = count_hops(client, url, deadline);
            answer.hops = Some(hops);
            answer.reach = Some(status != 0);
            if status == 0 {
                answer.error = Some("没有回答".to_string());
            }
        }
        Probe::Netflix => {
            let (country, status) = netflix_region(client, deadline);
            answer.cc = country;
            answer.reach = Some(status != 0);
            if status == 0 {
                answer.error = Some("没有回答".to_string());
            }
        }
        Probe::Reach { url } => match client.get(*url).timeout(left(deadline)).send() {
            Err(error) => {
                answer.error = Some(reason_of(&error));
                answer.reach = Some(false);
            }
            Ok(response) => {
                answer.reach = Some(true);
                answer.ok = Some(response.status().is_success());
            }
        },
    }
    // A service that could not be reached at all is not available; the
    // address that tells whether it is blocked or just not offered is asked
    // when there is one.
    if answer.reach == Some(false) {
        if let Some(fallback) = service.fallback {
            if let Ok(response) = client.get(fallback).timeout(left(deadline)).send() {
                answer.reach = Some(response.status().is_success());
                if answer.reach == Some(true) {
                    answer.error = None;
                    answer.ok = None;
                }
            }
        }
    }
    // The delay of the route is measured on its own ✓, so the table can say
    // how far the route is ✓.
    answer.handshake = service_url(service)
        .and_then(|url| crate::features::handshake::connection_time(proxy, url));
    answer
}

/// The address a service is asked at.
///
/// The delay of the route is measured to that address ✓, so the address the
/// service is asked at is needed ✓.
fn service_url(service: &Service) -> Option<&'static str> {
    let url = match &service.probe {
        Probe::Api { url, .. } => *url,
        Probe::Trace { url } => *url,
        Probe::Jsonp { url, .. } => *url,
        Probe::Hops { url, .. } => *url,
        Probe::Reach { url } => *url,
        Probe::Netflix => "https://www.netflix.com/",
    };
    Some(url).or(service.fallback)
}

/// The time that is left before the deadline.
///
/// The requests of one service may be several ✓, and they all have to fit in
/// the timeout ✓.
fn left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

/// The client the requests are made with.
fn client(proxy: Option<&str>) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36",
        );
    if let Some(proxy) = proxy {
        let proxy = reqwest::Proxy::all(proxy).map_err(|error| format!("代理地址无效：{error}"))?;
        builder = builder.proxy(proxy);
    }
    builder
        .build()
        .map_err(|error| format!("创建请求失败：{error}"))
}

/// Sends the request of a service and reads its answer.
fn send(
    client: &reqwest::blocking::Client,
    url: &str,
    init: Option<&Init>,
    deadline: Instant,
) -> Result<(u16, String), String> {
    // A place the browser fills in cannot be filled in here, so the service
    // cannot be asked.
    if url.contains('{') {
        return Err("这个服务要浏览器里的令牌，程序里问不了".to_string());
    }
    let request = match init {
        Some(init) => client
            .post(url)
            .header("content-type", "application/json")
            .body(init.body.to_string()),
        None => client.get(url),
    };
    match request.timeout(left(deadline)).send() {
        Err(error) => Err(reason_of(&error)),
        Ok(response) => {
            let status = response.status().as_u16();
            let body = response.text().unwrap_or_default();
            Ok((status, body))
        }
    }
}

/// Counts the redirects the service adds.
///
/// The redirects are not followed automatically, so they are counted here.
fn count_hops(client: &reqwest::blocking::Client, url: &str, deadline: Instant) -> (usize, u16) {
    let mut hops = 0;
    let mut current = url.to_string();
    let mut status = 0;
    for _ in 0..10 {
        let Ok(response) = client.get(&current).timeout(left(deadline)).send() else {
            return (hops, status);
        };
        status = response.status().as_u16();
        if (300..400).contains(&status) {
            let Some(location) = response.headers().get("location") else {
                return (hops, status);
            };
            let Some(location) = location.to_str().ok() else {
                return (hops, status);
            };
            current = if location.starts_with("http") {
                location.to_string()
            } else {
                format!(
                    "https://{}/{}",
                    host_of(url),
                    location.trim_start_matches('/')
                )
            };
            hops += 1;
            continue;
        }
        return (hops, status);
    }
    (hops, status)
}

/// Finds the country Netflix serves from this address.
///
/// Netflix answers only its own country's path directly, so the countries are
/// tried one after another.
fn netflix_region(client: &reqwest::blocking::Client, deadline: Instant) -> (Option<String>, u16) {
    for country in NETFLIX_TRY.split_whitespace() {
        let url = format!("https://www.netflix.com/{country}/");
        let (hops, status) = count_hops(client, &url, deadline);
        if status == 200 && hops == 0 {
            return (Some(country.to_string()), status);
        }
    }
    (None, 200)
}

/// The host of an address.
fn host_of(url: &str) -> String {
    url.split("//")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_default()
        .to_string()
}

/// The country the Cloudflare trace of a service names.
fn trace_country(body: &str) -> Option<String> {
    for line in body.lines() {
        if let Some((key, value)) = line.split_once('=') {
            if key.trim() == "loc" {
                let value = value.trim();
                if value.len() == 2 && value.chars().all(|letter| letter.is_ascii_alphabetic()) {
                    return Some(value.to_uppercase());
                }
            }
        }
    }
    None
}

/// Strips the callback around a script answer.
fn strip_jsonp(body: &str) -> String {
    let body = body.trim();
    let Some(start) = body.find('(') else {
        return body.to_string();
    };
    let Some(end) = body.rfind(')') else {
        return body.to_string();
    };
    body[start + 1..end].trim().to_string()
}

/// The text of a field of a JSON answer.
fn text_of(json: &serde_json::Value, path: &[&str]) -> Option<String> {
    let mut value = json;
    for key in path {
        value = value.get(*key)?;
    }
    value.as_str().map(str::to_string)
}

/// Whether a field of a JSON answer is true.
fn bool_of(json: &serde_json::Value, path: &[&str]) -> Option<bool> {
    let mut value = json;
    for key in path {
        value = value.get(*key)?;
    }
    value.as_bool()
}

/// The JSON of an answer.
fn json_of(body: &str) -> Option<serde_json::Value> {
    serde_json::from_str(body).ok()
}

/// The country of a two-letter code.
fn country_of(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| {
            value.len() == 2 && value.chars().all(|letter| letter.is_ascii_alphabetic())
        })
        .map(|value| value.to_uppercase())
}

/// Whether the service says it is available here.
///
/// `None` when the answer is not one that can be read.
fn read_answer(reader: Reader, status: u16, body: &str) -> Option<bool> {
    match reader {
        Reader::Openai => {
            let json = json_of(body)?;
            let code = json
                .get("error")
                .and_then(|error| error.get("code").or_else(|| error.get("type")))
                .and_then(|code| code.as_str())
                .unwrap_or_default()
                .to_lowercase();
            Some(
                !code.contains("unsupported_country")
                    && !body.to_lowercase().contains("unsupported_country"),
            )
        }
        Reader::Dazn => {
            if let Some(json) = json_of(body) {
                if let Some(allowed) = bool_of(&json, &["isAllowed"]) {
                    return Some(allowed);
                }
            }
            if status == 403
                && body
                    .to_lowercase()
                    .contains("security policy has been breached")
            {
                return Some(false);
            }
            None
        }
        Reader::Kktv => json_of(body).and_then(|json| bool_of(&json, &["data", "is_allowed"])),
        Reader::Philo => json_of(body).and_then(|json| {
            let status = text_of(&json, &["status"])?;
            Some(status == "SUCCESS")
        }),
        Reader::Tvb => json_of(body).and_then(|json| bool_of(&json, &["allow_in_this_country"])),
        Reader::Sbs => json_of(body).and_then(|json| {
            let country = text_of(&json, &["get", "response", "country_code"])?;
            Some(country == "AU")
        }),
        Reader::Nbc => json_of(body).and_then(|json| {
            let restricted = bool_of(&json, &["restricted"])?;
            Some(!restricted)
        }),
        Reader::Dmm => {
            if body.contains("FOREIGN") {
                return Some(false);
            }
            if body.contains("UNAUTHORIZED") {
                return Some(true);
            }
            None
        }
        Reader::Shudder => {
            let lower = body.to_lowercase();
            if lower.contains("not available") || lower.contains("not yet available") {
                return Some(false);
            }
            if lower.contains("movies") {
                return Some(true);
            }
            None
        }
        Reader::Bein => match status {
            451 => Some(false),
            500 => Some(true),
            _ => None,
        },
        Reader::Zdf => match status {
            403 => Some(false),
            404 => Some(true),
            _ => None,
        },
        Reader::Fod => {
            let upper = body.to_uppercase();
            let start = upper.find("<FLAG")?;
            let rest = &upper[start..];
            let end = rest.find('>')?;
            let tag = &rest[..end];
            if tag.contains("TYPE=\"TRUE\"") {
                return Some(true);
            }
            if tag.contains("TYPE=\"FALSE\"") {
                return Some(false);
            }
            None
        }
        Reader::Mgtv => {
            let json = json_of(body)?;
            if json.get("code").and_then(|code| code.as_i64()) == Some(200)
                && json.get("data").is_some()
            {
                return Some(true);
            }
            let message = json
                .get("msg")
                .and_then(|msg| msg.as_str())
                .unwrap_or_default()
                .to_lowercase();
            if ["地区", "区域", "海外", "版权", "region", "country"]
                .iter()
                .any(|word| message.contains(word))
            {
                return Some(false);
            }
            None
        }
        Reader::Qq => json_of(body).and_then(|json| {
            let em = json.get("em").and_then(|value| value.as_i64())?;
            match em {
                0 => Some(true),
                80 => Some(false),
                _ => None,
            }
        }),
        Reader::Ten => json_of(body).and_then(|json| bool_of(&json, &["allow"])),
        Reader::Molotov => json_of(body).and_then(|json| bool_of(&json, &["is_france"])),
        Reader::Nhk => json_of(body).and_then(|json| {
            let country = text_of(&json, &["country_code"])?;
            Some(country == "JP")
        }),
        Reader::Sling => {
            let json = json_of(body)?;
            let allowed = bool_of(&json, &["playback_allowed"]);
            let disallowed = bool_of(&json, &["playback_disallowed"]);
            if allowed.is_none() && disallowed.is_none() {
                return None;
            }
            Some(allowed == Some(true) || disallowed == Some(false))
        }
        Reader::Itv => {
            if status == 403 && body.to_lowercase().contains("geoblock") {
                return Some(false);
            }
            if status == 404 {
                return Some(true);
            }
            None
        }
        Reader::Telasa => {
            if body.contains("IPLocationNotAllowed") {
                return Some(false);
            }
            if body.contains("\"type\":\"OK\"") || body.contains("\"type\" : \"OK\"") {
                return Some(true);
            }
            None
        }
        Reader::Aetv => {
            if body.contains("GeoLocationBlocked") {
                return Some(false);
            }
            None
        }
        Reader::Catchplay => {
            let json = json_of(body)?;
            let code = json
                .get("code")
                .map(|code| code.to_string())
                .unwrap_or_default();
            if code == "100016" {
                return Some(false);
            }
            if code == "0" {
                return Some(true);
            }
            None
        }
        Reader::Bbc => {
            if body.contains("\"result\":\"geolocation\"")
                || body.contains("\"result\" : \"geolocation\"")
            {
                return Some(false);
            }
            if body.contains("\"media\":[") || body.contains("\"media\" : [") {
                return Some(true);
            }
            None
        }
    }
}

/// The country the service says it sees.
fn read_country(reader: Reader, status: u16, body: &str) -> Option<String> {
    match reader {
        Reader::Dazn => {
            let found = json_of(body).and_then(|json| text_of(&json, &["GeolocatedCountry"]));
            let found = match found {
                Some(found) => Some(found),
                // The answer is not JSON, so the text is read.
                None => body
                    .split("GeolocatedCountry")
                    .nth(1)?
                    .split('"')
                    .nth(2)
                    .map(str::to_string),
            };
            country_of(found.as_deref())
        }
        Reader::Kktv => json_of(body).and_then(|json| text_of(&json, &["data", "country"])),
        Reader::Philo => json_of(body).and_then(|json| text_of(&json, &["country"])),
        Reader::Tvb => json_of(body).and_then(|json| text_of(&json, &["country"])),
        Reader::Sbs => {
            json_of(body).and_then(|json| text_of(&json, &["get", "response", "country_code"]))
        }
        Reader::Nbc => {
            json_of(body).and_then(|json| text_of(&json, &["requestInfo", "countryCode"]))
        }
        Reader::Nhk => json_of(body).and_then(|json| text_of(&json, &["country_code"])),
        Reader::Sling => {
            let found = json_of(body).and_then(|json| text_of(&json, &["country"]))?;
            if found.to_lowercase() == "usa" {
                Some("US".to_string())
            } else {
                None
            }
        }
        Reader::Catchplay => {
            let json = json_of(body)?;
            let code = json
                .get("code")
                .map(|code| code.to_string())
                .unwrap_or_default();
            if code == "100016" {
                let message = json
                    .get("message")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_string();
                let found = message.split("location ").nth(1)?;
                let found = found.split_whitespace().next()?;
                country_of(Some(found))
            } else if code == "0" {
                json.get("data")
                    .and_then(|data| data.get("isoCode"))
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            } else {
                None
            }
        }
        // These name the country themselves.
        Reader::Dmm
        | Reader::Fod
        | Reader::Mgtv
        | Reader::Qq
        | Reader::Ten
        | Reader::Molotov
        | Reader::Zdf
        | Reader::Itv
        | Reader::Bbc => {
            if read_answer(reader, status, body) != Some(true) {
                return None;
            }
            let country = match reader {
                Reader::Dmm | Reader::Mgtv | Reader::Qq => "CN",
                Reader::Fod => "JP",
                Reader::Ten => "AU",
                Reader::Molotov => "FR",
                Reader::Zdf => "DE",
                _ => "GB",
            };
            Some(country.to_string())
        }
        _ => None,
    }
}

/// The address the service sees.
fn read_ip(reader: Reader, _status: u16, body: &str) -> Option<String> {
    match reader {
        Reader::Kktv => json_of(body).and_then(|json| text_of(&json, &["data", "ip"])),
        Reader::Tvb => json_of(body).and_then(|json| text_of(&json, &["ip"])),
        Reader::Qq => json_of(body).and_then(|json| text_of(&json, &["ip"])),
        _ => None,
    }
}

/// What to say when the request did not get through.
fn reason_of(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "请求超时".to_string()
    } else if error.is_connect() {
        "连接失败".to_string()
    } else if error.is_redirect() {
        "重定向太多".to_string()
    } else {
        "请求失败".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        guess_country, judge, offered, read_answer, read_country, strip_jsonp, trace_country,
        Answer, Category, How, Probe, Reader, Service, Status, NETFLIX_TRY,
    };

    fn service(probe: Probe, only: Option<&'static str>, allow: Option<&'static str>) -> Service {
        Service {
            id: "test",
            name: "Test",
            category: Category::Video,
            probe,
            allow,
            deny: None,
            only,
            fallback: None,
        }
    }

    /// The verdicts of the last check are forgotten, and a check that is
    /// running keeps going.
    #[test]
    fn the_verdicts_of_the_last_check_are_forgotten() {
        let mut state = super::UnlockCheckState {
            running: true,
            pending: vec!["netflix".to_string()],
            ..Default::default()
        };
        state.verdicts.push(super::Verdict {
            id: "netflix".to_string(),
            name: "Netflix".to_string(),
            category: super::Category::Video,
            status: super::Status::Ok,
            cc: Some("HK".to_string()),
            how: super::How::Api,
            handshake: None,
            reason: None,
        });

        state.forget_results();

        assert!(state.verdicts.is_empty(), "the verdicts are gone");
        assert!(state.running, "a check that is running keeps going");
        assert_eq!(state.pending, vec!["netflix".to_string()]);
    }

    #[test]
    fn the_country_of_a_trace_is_read_out_of_it() {
        assert_eq!(
            trace_country("fl=1\nip=203.0.113.7\nloc=HK\ncolo=HKG\n"),
            Some("HK".to_string())
        );
        assert_eq!(trace_country("ip=203.0.113.7\n"), None);
        // A value that is not a country has none.
        assert_eq!(trace_country("loc=ho1\n"), None);
        assert_eq!(trace_country("loc=ho\n"), Some("HO".to_string()));
    }

    #[test]
    fn the_callback_of_a_script_answer_is_stripped() {
        assert_eq!(strip_jsonp("unlockQQ({\"em\":0})"), "{\"em\":0}");
        assert_eq!(strip_jsonp("{\"em\":0}"), "{\"em\":0}");
    }

    #[test]
    fn the_answers_of_the_services_are_read() {
        assert_eq!(read_answer(Reader::Openai, 200, "{}"), Some(true));
        assert_eq!(
            read_answer(
                Reader::Openai,
                200,
                "{\"error\":{\"code\":\"unsupported_country\"}}"
            ),
            Some(false)
        );
        assert_eq!(
            read_answer(
                Reader::Dazn,
                200,
                "{\"isAllowed\":true,\"GeolocatedCountry\":\"JP\"}"
            ),
            Some(true)
        );
        assert_eq!(read_answer(Reader::Dazn, 200, "{}"), None);
        assert_eq!(
            read_answer(Reader::Dazn, 403, "Security policy has been breached"),
            Some(false)
        );
        assert_eq!(
            read_answer(
                Reader::Kktv,
                200,
                "{\"data\":{\"is_allowed\":false,\"country\":\"TW\"}}"
            ),
            Some(false)
        );
        assert_eq!(
            read_answer(
                Reader::Philo,
                200,
                "{\"status\":\"SUCCESS\",\"country\":\"US\"}"
            ),
            Some(true)
        );
        assert_eq!(
            read_answer(
                Reader::Tvb,
                200,
                "{\"allow_in_this_country\":true,\"country\":\"HK\"}"
            ),
            Some(true)
        );
        assert_eq!(
            read_answer(Reader::Nbc, 200, "{\"restricted\":true}"),
            Some(false)
        );
        assert_eq!(read_answer(Reader::Dmm, 200, "FOREIGN"), Some(false));
        assert_eq!(read_answer(Reader::Dmm, 200, "UNAUTHORIZED"), Some(true));
        assert_eq!(read_answer(Reader::Bein, 451, ""), Some(false));
        assert_eq!(read_answer(Reader::Bein, 500, ""), Some(true));
        assert_eq!(read_answer(Reader::Zdf, 403, ""), Some(false));
        assert_eq!(read_answer(Reader::Zdf, 404, ""), Some(true));
        assert_eq!(
            read_answer(Reader::Fod, 200, "<FLAG TYPE=\"true\"/>"),
            Some(true)
        );
        assert_eq!(read_answer(Reader::Qq, 200, "{\"em\":0}"), Some(true));
        assert_eq!(read_answer(Reader::Qq, 200, "{\"em\":80}"), Some(false));
        assert_eq!(
            read_answer(Reader::Nhk, 200, "{\"country_code\":\"JP\"}"),
            Some(true)
        );
        assert_eq!(
            read_answer(Reader::Nhk, 200, "{\"country_code\":\"US\"}"),
            Some(false)
        );
        assert_eq!(read_answer(Reader::Itv, 403, "geoblock"), Some(false));
        assert_eq!(read_answer(Reader::Itv, 404, ""), Some(true));
        assert_eq!(
            read_answer(Reader::Bbc, 200, "{\"result\":\"geolocation\"}"),
            Some(false)
        );
        assert_eq!(read_answer(Reader::Bbc, 200, "{\"media\":[1]}"), Some(true));
        assert_eq!(
            read_answer(
                Reader::Catchplay,
                200,
                "{\"code\":100016,\"message\":\"The location JP is not allowed\"}"
            ),
            Some(false)
        );
    }

    #[test]
    fn the_country_a_service_names_is_read_out_of_it() {
        assert_eq!(
            read_country(
                Reader::Dazn,
                200,
                "{\"isAllowed\":true,\"GeolocatedCountry\":\"JP\"}"
            ),
            Some("JP".to_string())
        );
        assert_eq!(
            read_country(Reader::Nhk, 200, "{\"country_code\":\"JP\"}"),
            Some("JP".to_string())
        );
        assert_eq!(
            read_country(
                Reader::Catchplay,
                200,
                "{\"code\":100016,\"message\":\"The location JP is not allowed\"}"
            ),
            Some("JP".to_string())
        );
    }

    #[test]
    fn a_service_is_offered_by_its_published_rules() {
        let only = service(Probe::Reach { url: "" }, Some("US"), None);
        assert_eq!(offered(&only, "US"), Some(true));
        assert_eq!(offered(&only, "JP"), Some(false));

        let allow = service(Probe::Reach { url: "" }, None, Some("US CA"));
        assert_eq!(offered(&allow, "CA"), Some(true));
        assert_eq!(offered(&allow, "JP"), Some(false));

        let mut deny = service(Probe::Reach { url: "" }, None, None);
        deny.deny = Some("CN RU");
        assert_eq!(offered(&deny, "CN"), Some(false));
        assert_eq!(offered(&deny, "JP"), Some(true));

        // A service that publishes no rules cannot be judged by the country.
        let none = service(Probe::Reach { url: "" }, None, None);
        assert_eq!(offered(&none, "JP"), None);
    }

    #[test]
    fn the_country_most_services_see_is_the_one_that_is_guessed() {
        let countries = vec![
            "HK".to_string(),
            "HK".to_string(),
            "TW".to_string(),
            "JP".to_string(),
        ];
        assert_eq!(guess_country(&countries), Some("HK".to_string()));
        assert_eq!(guess_country(&[]), None);
    }

    #[test]
    fn a_service_that_says_yes_is_available() {
        let service = service(
            Probe::Api {
                url: "",
                read: Reader::Openai,
                init: None,
                edge: None,
            },
            None,
            None,
        );
        let answer = Answer {
            ok: Some(true),
            ..Answer::default()
        };
        let verdict = judge(&service, &answer, None);
        assert_eq!(verdict.status, Status::Ok);
        assert_eq!(verdict.how, How::Api);
    }

    #[test]
    fn a_service_that_cannot_be_reached_is_a_failure() {
        let service = service(Probe::Reach { url: "" }, None, None);
        let answer = Answer {
            reach: Some(false),
            error: Some("连接失败".to_string()),
            ..Answer::default()
        };
        let verdict = judge(&service, &answer, None);
        assert_eq!(verdict.status, Status::Failed);
        assert_eq!(verdict.reason, Some("连接失败".to_string()));
    }

    #[test]
    fn a_service_without_an_answer_is_judged_by_the_country() {
        let service = service(Probe::Reach { url: "" }, Some("US"), None);
        let answer = Answer {
            reach: Some(true),
            ..Answer::default()
        };
        let verdict = judge(&service, &answer, Some("US"));
        assert_eq!(verdict.status, Status::Ok);
        assert_eq!(verdict.cc, Some("US".to_string()));
        assert_eq!(verdict.how, How::Guess);

        let verdict = judge(&service, &answer, Some("JP"));
        assert_eq!(verdict.status, Status::No);
    }

    #[test]
    fn a_service_without_a_rule_is_unknown() {
        let service = service(Probe::Reach { url: "" }, None, None);
        let answer = Answer {
            reach: Some(true),
            ..Answer::default()
        };
        let verdict = judge(&service, &answer, Some("JP"));
        assert_eq!(verdict.status, Status::Unknown);
    }

    #[test]
    fn the_countries_netflix_is_tried_in_are_written_out() {
        assert!(NETFLIX_TRY.starts_with("JP SG HK"));
        assert!(NETFLIX_TRY.split_whitespace().count() > 30);
    }
}
