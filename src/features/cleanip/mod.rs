//! The CleanIP report of the address the machine goes out by.
//!
//! CleanIP draws the report as an SVG. The application reads the text out of
//! that SVG and shows the report in its own words: the address, where it is,
//! the score CleanIP gives it and what the report says about it.
//!
//! The address of the report is the one of the machine, so the report follows
//! the place the machine is in.

use std::time::Duration;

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
}

impl gpui_kit::Global for CleanIpState {}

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
}
