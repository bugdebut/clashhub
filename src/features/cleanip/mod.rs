//! The CleanIP report of the address the machine goes out by.
//!
//! CleanIP draws the report as an SVG. The application reads the text out of
//! that SVG and shows the report in its own words: the address, where it is,
//! the score CleanIP gives it and what the report says about it.
//!
//! The address of the report is the one of the machine, so the report follows
//! the place the machine is in.
//!
//! The report belongs to the program and not to a window: the panel of the
//! menu bar icon shows it as well, and that panel is a window of its own.
//! So the program reads it, and reads it again when the node the machine goes
//! out by changes — even while the main window is closed.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{App, DevicePixels, RenderImage, Size, SvgSize};

/// The SVG of the report.
pub const REPORT_URL: &str = "https://cleanip.io/c/RPor.svg";

/// The site the report belongs to.
pub const SITE_URL: &str = "https://cleanip.io/";

/// The icon of the site.
pub const FAVICON_URL: &str = "https://cleanip.io/favicon.svg";

/// The folder the pictures of the report are kept in.
const PICTURE_DIR: &str = "cleanip";

/// The host the report is fetched from.
const HOST: &str = "cleanip.io";

/// How long a request for the report may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

/// The largest report the application accepts.
const MAX_REPORT_BYTES: usize = 2 * 1024 * 1024;

/// The report of the address the machine goes out by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The address the report is about.
    pub ip: String,
    /// Where the address is.
    pub location: String,
    /// The network the address belongs to.
    pub network: String,
    /// The score CleanIP gives the address.
    pub score: Option<u32>,
    /// The grade the score means.
    pub grade: Option<String>,
    /// What the site says when it has no score ("暂未检测").
    pub score_note: Option<String>,
    /// The dimensions the score is made of.
    pub dimensions: Vec<(String, String)>,
    /// What the risk detection found.
    pub risks: Vec<(String, String)>,
    /// What the scenes say about the address.
    pub scenes: Vec<(String, String)>,
    /// The address of the whole report.
    pub report_url: Option<String>,
    /// The flag of the place, as the SVG the report carries.
    pub flag: Option<String>,
}

/// The titles of the sections of the report, in the order they come.
const SECTION_TITLES: [&str; 3] = ["参考维度", "风险检测", "场景适配"];

/// The report of the address the machine goes out by, and how it came by.
///
/// It belongs to the program and not to a window: the panel of the menu bar
/// icon shows the report as well, and that panel is a window of its own.
#[derive(Clone, Debug, Default)]
pub struct CleanIpState {
    /// The report, when it was read.
    pub report: Option<Report>,
    /// The file the flag of the report is kept in.
    pub flag: Option<std::path::PathBuf>,
    /// Whether the report is being read.
    pub loading: bool,
    /// Why the report could not be read.
    pub error: Option<String>,
    /// When the report was read.
    pub fetched_at: Option<Instant>,
}

impl CleanIpState {
    /// How old the report is.
    ///
    /// `None` means the report was not read yet.
    pub fn age(&self) -> Option<Duration> {
        self.fetched_at.map(|at| at.elapsed())
    }
}

impl gpui_kit::Global for CleanIpState {}

/// The pictures of the SVG files of the report that were drawn.
///
/// The flag of the place and the icon of the site are SVG files ✓, and the
/// framework draws an SVG file at the size the file says it is ✓: the flag of
/// the place is 640 by 480 pixels in the file ✓, so drawing it as it is takes
/// a texture of about five megabytes ✓ — for a picture that is shown sixteen
/// pixels wide ✓. So the files are drawn here ✓, at the size they are shown
/// in ✓, and the picture is kept ✓.
///
/// The pictures belong to the program and not to a window ✓: the panel of the
/// menu bar icon and the floating window show them ✓, and those are there
/// while the main window is closed ✓.
#[derive(Default)]
pub struct DrawnPictures {
    drawn: HashMap<String, Option<Arc<RenderImage>>>,
}

impl gpui_kit::Global for DrawnPictures {}

/// The picture of an SVG file, drawn at `size` points.
///
/// The picture is drawn twice the size it is shown in ✓, so it is sharp on a
/// screen with more pixels ✓. The same file at the same size is drawn once ✓.
pub fn drawn_picture(path: &Path, size: f32, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = format!("{}@{size}", path.display());
    if let Some(image) = cx
        .default_global::<DrawnPictures>()
        .drawn
        .get(&key)
        .cloned()
    {
        return image;
    }
    let image = draw_picture(path, size, cx);
    cx.default_global::<DrawnPictures>()
        .drawn
        .insert(key, image.clone());
    image
}

/// Draws an SVG file at the size it is shown in.
fn draw_picture(path: &Path, size: f32, cx: &mut App) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(path).ok()?;
    let renderer = cx.svg_renderer();
    let parsed = renderer.parse_svg(&bytes).ok()?;
    // The height is left to the renderer ✓: it follows the shape of the
    // picture ✓.
    let size = Size {
        width: DevicePixels::from((size * 2.) as i32),
        height: DevicePixels::from(1),
    };
    renderer.render_parsed(&parsed, SvgSize::Size(size)).ok()
}

/// The reader of the report, shared by the whole program.
///
/// The report belongs to the program and not to a window: the main window can
/// be closed and opened again, and every window has an application state of
/// its own. The reader is here for the same reason: it keeps reading the
/// report and watching the exit of the core, however many windows the
/// program has had.
#[derive(Default)]
pub struct CleanIpReader {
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
}

impl gpui_kit::Global for CleanIpReader {}

impl CleanIpReader {
    /// Remembers the exit the core has now, and says whether it has changed.
    ///
    /// The exit is what the machine goes out by, so a change of it means the
    /// address of the machine may have changed, and the report has to be read
    /// again.
    pub fn remember_exit(&mut self, exit: Option<String>) -> bool {
        if self.exit == exit {
            return false;
        }
        self.exit = exit;
        true
    }
}

/// How often the exit of the core is looked at.
///
/// The core may change the node it goes out by on its own — a group of the
/// kind 自动选择 picks by itself — so the exit is looked at every now and
/// then, and the report is read again when it has changed.
pub const WATCH_INTERVAL: Duration = Duration::from_secs(30);

/// How old the report may be before it is read again.
///
/// The exit did not change, but the address of the node may have changed, and
/// the site may have a new score for it — so the report is read again now and
/// then, whether the exit changed or not.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 60);

/// Reads the report of the address the machine goes out by.
///
/// The read belongs to the program and not to a window: the panel of the menu
/// bar icon and the floating window show the report, and they are there while
/// the main window is closed.
///
/// The site is asked on a thread of its own, so the program stays responsive.
/// A report that is being read is not read again.
pub fn refresh(cx: &mut gpui_kit::App) {
    {
        let state = cx.default_global::<CleanIpState>();
        if state.loading {
            // The report is being read already.
            return;
        }
        state.loading = true;
        state.error = None;
    }
    crate::features::logging::info("cleanip", "读取出口地址报告");
    // The report is read on a thread of its own ✓, and the answer is waited
    // for ✓ instead of being looked for every now and then ✓: looking for it
    // would wake the program up again and again ✓ while nothing has changed
    // ✓, and every wake-up makes the windows draw again ✓.
    let (tx, rx) = futures::channel::oneshot::channel::<Result<Report, String>>();
    std::thread::spawn(move || {
        let result = fetch();
        // The icon of the site is fetched as well, so the link to the site
        // can show it.
        let _ = download_favicon();
        let _ = tx.send(result);
    });
    let task = cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        let Ok(result) = rx.await else {
            // The thread is gone without an answer: nothing is read any more.
            cx.update(|cx: &mut gpui_kit::App| {
                cx.default_global::<CleanIpState>().loading = false;
            });
            return;
        };
        cx.update(|cx: &mut gpui_kit::App| {
            let state = cx.default_global::<CleanIpState>();
            state.loading = false;
            match result {
                Ok(report) => {
                    // The flag of the place is a picture inside the
                    // report, so it is kept on its own.
                    state.flag = report.flag.as_deref().and_then(|flag| save_flag(flag).ok());
                    state.report = Some(report);
                    state.error = None;
                    state.fetched_at = Some(Instant::now());
                }
                Err(error) => {
                    crate::features::logging::warn(
                        "cleanip",
                        &format!("读取出口地址报告失败：{error}"),
                    );
                    state.error = Some(error);
                }
            }
            // Every window shows the report: the status bar of the
            // main window, the panel of the menu bar icon and the
            // floating window.
            cx.refresh_windows();
        });
    });
    // Dropping the task stops it, so it is kept.
    cx.default_global::<CleanIpReader>().task = Some(task);
}

/// Starts watching the exit of the core, and reading the report again when it
/// changes.
///
/// The watcher belongs to the program and not to a window: the report is
/// about the address the machine goes out by, and that address follows the
/// node the core goes out by — even while the main window is closed.
pub fn start_watch(cx: &mut gpui_kit::App) {
    let task = cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        let cx = cx.clone();
        // The exit the core has right now is remembered at once, so the first
        // look is not taken for a change of the exit.
        let exit = read_exit().await;
        cx.update(|cx: &mut gpui_kit::App| {
            cx.default_global::<CleanIpReader>().remember_exit(exit);
        });
        loop {
            cx.background_executor().timer(WATCH_INTERVAL).await;
            // The core is asked on a thread of its own: the request blocks.
            let exit = read_exit().await;
            let (changed, age) = cx.update(|cx: &mut gpui_kit::App| {
                let reader = cx.default_global::<CleanIpReader>();
                let changed = reader.remember_exit(exit);
                let age = cx.default_global::<CleanIpState>().age();
                (changed, age)
            });
            if changed {
                crate::features::logging::info("cleanip", "内核的出口变了，重读出口地址报告");
            } else if age.is_none_or(|age| age >= MAX_AGE) {
                crate::features::logging::info("cleanip", "报告太旧了，重读出口地址报告");
            }
            if needs_a_new_report(changed, age) {
                cx.update(|cx: &mut gpui_kit::App| refresh(cx));
            }
        }
    });
    cx.default_global::<CleanIpReader>().watch = Some(task);
}

/// Whether the report has to be read again.
///
/// The exit changed, so the address the machine goes out by may have changed.
/// The report is old, so the site may have a new score for the address.
pub fn needs_a_new_report(exit_changed: bool, age: Option<Duration>) -> bool {
    exit_changed || age.is_none_or(|age| age >= MAX_AGE)
}

/// Reads the exit of the core, on a thread of its own.
///
/// The request to the core blocks, so it does not belong on the thread that
/// draws the windows. The answer is waited for ✓ instead of being looked for
/// every now and then ✓: looking for it would wake the program up twenty
/// times a second ✓ while the answer is not there yet ✓, and every wake-up
/// makes the windows draw again ✓.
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
/// exit is written down as those members. Which group the traffic goes out by
/// is not known here, so every group is taken — a change of any of them means
/// the exit may have changed.
///
/// `None` means the core cannot be asked: the machine then goes out by
/// itself.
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
/// The order does not matter, so the members are put in order of their names:
/// the same members are then the same line, and a change of one of them is a
/// change of the line.
fn exit_of(selections: &crate::features::mihomo_controller::Selections) -> String {
    let mut lines: Vec<String> = selections
        .iter()
        .map(|(group, member)| format!("{group}={member}"))
        .collect();
    lines.sort();
    lines.join("\n")
}

/// Reads the report from the SVG of a report.
///
/// The report is a picture with words in it, so the words are read out of it.
/// The parts the application shows are found by what they are: the address, the
/// number that is the score, and the sections of the report.
pub fn parse(svg: &str) -> Result<Report, String> {
    let texts = texts(svg);
    let Some(index) = texts.iter().position(|text| is_address(text)) else {
        return Err("报告里没有 IP 地址".to_string());
    };
    let ip = texts[index].clone();
    let location = texts.get(index + 1).cloned().unwrap_or_default();
    let network = texts.get(index + 2).cloned().unwrap_or_default();

    // The link to the whole report is at the end.
    let report_url = texts
        .iter()
        .position(|text| text.contains("cleanip.io"))
        .and_then(|at| report_link(&texts[at]));

    // The sections of the report are marked by their titles.
    let places: Vec<Option<usize>> = SECTION_TITLES
        .iter()
        .map(|title| texts.iter().position(|text| text == title))
        .collect();
    let first_section = places
        .iter()
        .flatten()
        .copied()
        .min()
        .unwrap_or(texts.len());

    // The score is in the head of the report, before the sections.
    let head = &texts[index + 3..first_section];
    let score_at = head.iter().rposition(|text| {
        text.parse::<u32>()
            .map(|number| number <= 100)
            .unwrap_or(false)
    });
    let score = score_at.and_then(|at| head[at].parse::<u32>().ok());
    // The grade is the letter after the score ("A", "A+", "C").
    let grade = score_at
        .and_then(|at| head.get(at + 1))
        .filter(|text| {
            !text.is_empty()
                && text.chars().count() <= 2
                && text
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '+')
        })
        .cloned();
    // When the site has no score, it says so instead of a number.
    let score_note = if score.is_some() {
        None
    } else {
        // The last thing the head says, unless that is the name of the score.
        head.iter()
            .rposition(|text| !text.contains("CleanIP"))
            .map(|at| head[at].clone())
    };

    // Every section is a list of pairs.
    let mut sections: Vec<Vec<(String, String)>> = vec![Vec::new(); SECTION_TITLES.len()];
    for (index, _) in SECTION_TITLES.iter().enumerate() {
        let Some(start) = places[index] else {
            continue;
        };
        let end = places
            .iter()
            .enumerate()
            .filter(|(other, place)| *other > index && place.is_some())
            .map(|(_, place)| place.unwrap_or_default())
            .min()
            .unwrap_or(texts.len());
        let mut pairs = Vec::new();
        let mut texts = texts[start + 1..end].iter();
        while let (Some(label), Some(value)) = (texts.next(), texts.next()) {
            pairs.push((label.clone(), value.clone()));
        }
        sections[index] = pairs;
    }

    let mut sections = sections.into_iter();
    Ok(Report {
        ip,
        location,
        network,
        score,
        grade,
        score_note,
        dimensions: sections.next().unwrap_or_default(),
        risks: sections.next().unwrap_or_default(),
        scenes: sections.next().unwrap_or_default(),
        report_url,
        flag: flag_of(svg),
    })
}

/// The client that reaches the site over IPv4.
///
/// The report is about the address the machine goes out by, and the site sees
/// the address of the connection. Over IPv4 that is the IPv4 address of the
/// machine, which is what the report is about.
pub fn ipv4_client() -> Result<reqwest::blocking::Client, String> {
    use std::net::ToSocketAddrs;

    let client = reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| format!("创建报告请求失败：{error}"))?;
    let host = HOST;
    let addresses: Vec<std::net::SocketAddr> = (host, 443)
        .to_socket_addrs()
        .map_err(|error| format!("无法解析 {host}：{error}"))?
        .filter(|address| address.is_ipv4())
        .collect();
    if addresses.is_empty() {
        return Ok(client);
    }
    reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .resolve_to_addrs(host, &addresses)
        .build()
        .map_err(|error| format!("创建报告请求失败：{error}"))
}

/// Downloads the report and reads it.
///
/// This blocks, so it belongs on a thread of its own.
pub fn fetch() -> Result<Report, String> {
    let client = ipv4_client()?;
    let response = match client.get(REPORT_URL).send() {
        Ok(response) => response,
        // The pinned address may not answer; the ordinary way is tried then.
        Err(_) => reqwest::blocking::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|error| format!("创建报告请求失败：{error}"))?
            .get(REPORT_URL)
            .send()
            .map_err(|error| format!("下载报告失败：{error}"))?,
    };
    if !response.status().is_success() {
        return Err(format!("下载报告失败：HTTP {}", response.status()));
    }
    let bytes = response
        .bytes()
        .map_err(|error| format!("读取报告失败：{error}"))?;
    if bytes.len() > MAX_REPORT_BYTES {
        return Err("报告超过 2MB 大小限制".to_string());
    }
    let text =
        String::from_utf8(bytes.to_vec()).map_err(|_| "报告不是有效 UTF-8 文本".to_string())?;
    parse(&text)
}

/// The file the icon of the site is kept in, when it is there.
pub fn cached_favicon() -> Option<std::path::PathBuf> {
    crate::features::web_image::cached(PICTURE_DIR, FAVICON_URL)
}

/// Downloads the icon of the site and keeps it.
///
/// This blocks, so it belongs on a thread of its own.
pub fn download_favicon() -> Result<std::path::PathBuf, String> {
    let client = ipv4_client()?;
    crate::features::web_image::download_with(PICTURE_DIR, FAVICON_URL, &client)
}

/// The words of an SVG, in the order they come.
fn texts(svg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<text") {
        rest = &rest[start..];
        // A tag that is not a text element (`<textPath`) is left alone.
        let after = rest["<text".len()..].chars().next();
        if !matches!(
            after,
            Some(' ') | Some('>') | Some('\n') | Some('\r') | Some('\t')
        ) {
            rest = &rest["<text".len()..];
            continue;
        }
        let Some(open) = rest.find('>') else {
            break;
        };
        rest = &rest[open + 1..];
        let Some(close) = rest.find("</text>") else {
            break;
        };
        let content = &rest[..close];
        rest = &rest[close + "</text>".len()..];
        let text = decode_entities(&strip_tags(content));
        let text = text.trim();
        if !text.is_empty() {
            out.push(text.to_string());
        }
    }
    out
}

/// The text of a piece of an SVG, without the tags in it.
fn strip_tags(content: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for character in content.chars() {
        match character {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(character),
            _ => {}
        }
    }
    out
}

/// The characters an SVG writes as entities.
fn decode_entities(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Whether the text is the address of the report.
fn is_address(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() == 4
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    {
        return true;
    }
    text.contains(':')
        && text
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
}

/// The flag of the report, as the SVG the report carries.
///
/// The flag is a picture inside the picture: an SVG of its own, written into
/// the report as base64.
fn flag_of(svg: &str) -> Option<String> {
    use base64::Engine as _;

    let start = svg.find("<image")?;
    let end = svg[start..].find('>')?;
    let tag = &svg[start..start + end];
    let href = tag.split("xlink:href=\"").nth(1)?.split('"').next()?;
    let payload = href.strip_prefix("data:image/svg+xml;base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .ok()?;
    String::from_utf8(bytes).ok()
}

/// Keeps the flag of the report and says where it is.
pub fn save_flag(svg: &str) -> Result<std::path::PathBuf, String> {
    let directory = crate::features::core_manager::app_data_dir()
        .map_err(|error| format!("无法确定程序目录：{error}"))?
        .join(PICTURE_DIR);
    std::fs::create_dir_all(&directory).map_err(|error| format!("无法创建图标目录：{error}"))?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in svg.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let path = directory.join(format!("flag-{hash:016x}.svg"));
    std::fs::write(&path, svg).map_err(|error| format!("保存旗帜失败：{error}"))?;
    Ok(path)
}

/// The address of the whole report, out of the line that holds it.
fn report_link(text: &str) -> Option<String> {
    let index = text.find("cleanip.io")?;
    let rest = text[index..].trim();
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    Some(format!("https://{}", &rest[..end]))
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;

    use super::*;

    const REPORT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="720" height="664">
<text x="32" y="51">IP 综合报告</text>
<text x="32" y="106">你的 IP · IPv4</text>
<text x="32" y="150">61.18.128.12</text>
<text x="64" y="185">中国香港</text>
<text x="32" y="213">AS48266 · Catixs Ltd</text>
<text x="608" y="173.1">65</text>
<text x="608" y="132">C</text>
<text x="608" y="194">CleanIP 评分</text>
<text x="32" y="292">参考维度</text>
<text x="52" y="332">信誉记录</text>
<text x="350" y="332">78</text>
<text x="370" y="332">邻居号段</text>
<text x="668" y="332">未测</text>
<text x="32" y="428">风险检测</text>
<text x="74" y="469">VPN</text>
<text x="74" y="486">未检出</text>
<text x="598.8" y="469">风险因素</text>
<text x="598.8" y="486">2 项</text>
<text x="32" y="528">场景适配</text>
<text x="86.7" y="565">支付</text>
<text x="86.7" y="584">不宜</text>
<text x="305.3" y="565">流媒体</text>
<text x="305.3" y="584">可试</text>
<text x="32" y="640">完整报告  cleanip.io/61.18.128.12</text>
</svg>"#;

    #[test]
    #[ignore]
    fn the_report_can_be_fetched() {
        let report = super::fetch().expect("the report");
        println!("{report:?}");
    }

    #[test]
    fn the_report_is_read_out_of_the_svg() {
        let report = parse(REPORT).unwrap();
        assert_eq!(report.ip, "61.18.128.12");
        assert_eq!(report.location, "中国香港");
        assert_eq!(report.network, "AS48266 · Catixs Ltd");
        assert_eq!(report.score, Some(65));
        assert_eq!(report.grade.as_deref(), Some("C"));
        assert_eq!(
            report.dimensions,
            vec![
                ("信誉记录".to_string(), "78".to_string()),
                ("邻居号段".to_string(), "未测".to_string()),
            ]
        );
        assert_eq!(
            report.risks,
            vec![
                ("VPN".to_string(), "未检出".to_string()),
                ("风险因素".to_string(), "2 项".to_string()),
            ]
        );
        assert_eq!(
            report.scenes,
            vec![
                ("支付".to_string(), "不宜".to_string()),
                ("流媒体".to_string(), "可试".to_string()),
            ]
        );
        assert_eq!(
            report.report_url.as_deref(),
            Some("https://cleanip.io/61.18.128.12")
        );
    }

    #[test]
    fn the_flag_of_the_report_is_read_out_of_it() {
        let flag = "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0h24v16H0z\"/></svg>";
        let encoded = base64::engine::general_purpose::STANDARD.encode(flag.as_bytes());
        let svg = format!(
            "<svg><image x=\"32\" y=\"170\" width=\"22\" height=\"16.5\" xlink:href=\"data:image/svg+xml;base64,{encoded}\"/></svg>"
        );
        assert_eq!(flag_of(&svg).as_deref(), Some(flag));
        // A report without a picture has no flag.
        assert_eq!(flag_of("<svg></svg>"), None);
    }

    #[test]
    fn a_report_without_a_score_says_so() {
        let svg = r#"<svg><text>IP 综合报告</text><text>你的 IP · IPv6</text>
<text>2404:c804::1</text><text>香港</text><text>AS4760 · 香港电讯</text><text>IPv6</text>
<text>—</text><text>暂未检测</text><text>CleanIP 评分</text><text>参考维度</text>
<text>信誉记录</text><text>—</text><text>点击卡片检测此 IP</text></svg>"#;
        let report = parse(svg).unwrap();
        assert_eq!(report.ip, "2404:c804::1");
        assert_eq!(report.score, None);
        assert_eq!(report.score_note.as_deref(), Some("暂未检测"));
        assert_eq!(
            report.dimensions,
            vec![("信誉记录".to_string(), "—".to_string())]
        );
    }

    #[test]
    fn a_svg_without_an_address_is_not_a_report() {
        assert!(parse("<svg><text>IP 综合报告</text></svg>").is_err());
    }

    #[test]
    fn the_entities_of_the_svg_are_read() {
        let texts = texts("<text>a &amp; b &lt;c&gt;</text><text> d </text>");
        assert_eq!(texts, vec!["a & b <c>".to_string(), "d".to_string()]);
    }

    #[test]
    fn an_address_is_recognized() {
        assert!(is_address("61.18.128.12"));
        assert!(is_address("2001:db8::1"));
        assert!(!is_address("中国香港"));
        assert!(!is_address("AS48266"));
    }

    /// The same members are the same line whatever order they come in, so a
    /// change of one of them is seen as a change of the exit.
    #[test]
    fn the_exit_is_the_same_line_for_the_same_members() {
        let mut selections = crate::features::mihomo_controller::Selections::new();
        selections.insert("默认节点".to_string(), "日本 02".to_string());
        selections.insert("自动选择".to_string(), "香港 01".to_string());
        let line = exit_of(&selections);

        let mut other = crate::features::mihomo_controller::Selections::new();
        other.insert("自动选择".to_string(), "香港 01".to_string());
        other.insert("默认节点".to_string(), "日本 02".to_string());
        assert_eq!(exit_of(&other), line);

        // One member is another one: the exit has changed.
        other.insert("默认节点".to_string(), "日本 03".to_string());
        assert_ne!(exit_of(&other), line);
    }

    /// The exit changed, so the report has to be read again; the report is
    /// old, so it has to be read again as well.
    #[test]
    fn a_new_report_is_needed_when_the_exit_changes_or_the_report_is_old() {
        assert!(needs_a_new_report(true, Some(Duration::from_secs(1))));
        assert!(needs_a_new_report(false, None));
        assert!(needs_a_new_report(false, Some(MAX_AGE)));
        assert!(!needs_a_new_report(false, Some(Duration::from_secs(1))));
    }

    /// The exit is read from the core: the members every group points at.
    #[test]
    fn the_exit_is_read_from_the_core() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let body = r#"{"proxies":{"自动选择":{"now":"香港 01"},"默认节点":{"now":"日本 02"}}}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        // A core that answers with the members of its groups.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let _ = stream.read(&mut buffer);
            let _ = stream.write_all(response.as_bytes());
        });

        let root =
            std::env::temp_dir().join(format!("clashhub-cleanip-exit-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("runtime.yaml");
        std::fs::write(&path, format!("external-controller: 127.0.0.1:{port}\n")).unwrap();

        let exit = exit_of_the_core(&path).expect("the exit of the core");
        assert_eq!(exit, "自动选择=香港 01\n默认节点=日本 02");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// The picture of an SVG file is drawn at the size it is shown in ✓, and
    /// not at the size the file says it is ✓.
    ///
    /// The flag of the place is 640 by 480 pixels in the file ✓, and it is
    /// shown sixteen pixels wide ✓: drawn as the file says it is, it would
    /// take a texture of about five megabytes ✓.
    #[gpui_kit::test]
    fn a_picture_is_drawn_at_the_size_it_is_shown_in(cx: &mut gpui_kit::TestAppContext) {
        let root = std::env::temp_dir().join(format!(
            "clashhub-cleanip-picture-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("flag.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 480"><rect width="640" height="480" fill="#EC1B2E"/></svg>"##,
        )
        .unwrap();

        cx.update(|cx| {
            gpui_kit::init(cx);
            let image = super::drawn_picture(&path, 16., cx).expect("the picture of the flag");
            let size = image.size(0);
            // Twice the size it is shown in ✓, so it is sharp on a screen with
            // more pixels ✓.
            assert_eq!(
                size.width.0, 32,
                "the picture is not as wide as it should be"
            );
            // The shape of the file is kept ✓.
            assert_eq!(size.height.0, 24, "the picture does not keep the shape");
        });

        let _ = std::fs::remove_dir_all(&root);
    }

    /// What the framework would do with the same file ✓: it draws it at the
    /// size the file says it is ✓ — 1280 by 960 pixels for this flag ✓,
    /// about five megabytes ✓.
    #[gpui_kit::test]
    fn the_framework_draws_the_file_at_the_size_of_the_file(cx: &mut gpui_kit::TestAppContext) {
        let root = std::env::temp_dir().join(format!(
            "clashhub-cleanip-framework-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("flag.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 480"><rect width="640" height="480" fill="#EC1B2E"/></svg>"##,
        )
        .unwrap();

        cx.update(|cx| {
            gpui_kit::init(cx);
            let bytes = std::fs::read(&path).unwrap();
            let renderer = cx.svg_renderer();
            let image = renderer
                .render_single_frame(&bytes, 1.0)
                .expect("the picture of the flag");
            let size = image.size(0);
            assert_eq!(size.width.0, 1280, "the file is drawn as big as it is");
            assert_eq!(size.height.0, 960, "the file is drawn as big as it is");
        });

        let _ = std::fs::remove_dir_all(&root);
    }

    /// The same file at the same size is drawn once ✓, and a file that is
    /// not there has no picture ✓.
    #[gpui_kit::test]
    fn a_picture_is_drawn_once(cx: &mut gpui_kit::TestAppContext) {
        let root = std::env::temp_dir().join(format!(
            "clashhub-cleanip-picture-once-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("flag.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 480"><rect width="640" height="480" fill="#EC1B2E"/></svg>"##,
        )
        .unwrap();

        cx.update(|cx| {
            gpui_kit::init(cx);
            let first = super::drawn_picture(&path, 16., cx).expect("the picture of the flag");
            let second = super::drawn_picture(&path, 16., cx).expect("the picture of the flag");
            assert!(
                std::sync::Arc::ptr_eq(&first, &second),
                "the picture is drawn again"
            );
            // A file that is not there has no picture ✓.
            assert!(super::drawn_picture(&root.join("nothing.svg"), 16., cx).is_none());
        });

        let _ = std::fs::remove_dir_all(&root);
    }

    /// The exit is remembered, so the same exit is not a change.
    #[test]
    fn the_exit_is_remembered() {
        let mut reader = CleanIpReader::default();
        assert!(reader.remember_exit(Some("默认节点=日本 02".to_string())));
        assert!(!reader.remember_exit(Some("默认节点=日本 02".to_string())));
        assert!(reader.remember_exit(Some("默认节点=日本 03".to_string())));
        // The core is not there any more: the machine goes out by itself.
        assert!(reader.remember_exit(None));
        assert!(!reader.remember_exit(None));
    }
}
