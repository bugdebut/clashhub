//! The parts of the report that more than one place shows.
//!
//! The overview page and the panel of the menu bar icon both show the report:
//! the address the machine goes out by, where it is, how risky it is and where
//! the judgement comes from. The colours follow the result page of ipok.io —
//! fixed tokens of its stylesheet, not the success / warning / danger colours
//! of the theme — so that a report reads the same in both places and the same
//! as it does on the site.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size as ComponentSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::features::ipok::Report;

/// The colour of a low risk address on the result page (emerald 600).
const BAND_EMERALD: u32 = 0x16a34a;
/// The colour of a lower risk address on the result page (green 500).
const BAND_GREEN: u32 = 0x22c55e;
/// The colour of an address to be careful with (amber 500).
const BAND_AMBER: u32 = 0xeab308;
/// The colour of a high risk address (red 500).
const BAND_RED: u32 = 0xef4444;
/// The colour of an address the sources could not judge (slate 400).
const BAND_SLATE: u32 = 0x94a3b8;

/// The colour of the signal chips that carry bad news.
const SIGNAL_BAD: u32 = 0xffd236;
/// The colour of the signal chip that carries good news (the relay).
const SIGNAL_GOOD: u32 = 0x5ee9b5;
/// The colour of the wording used when the evidence is not enough.
const SIGNAL_SLATE: u32 = 0xe2e8f0;

/// The dot of a source that found a strong risk.
const SOURCE_HIGH: u32 = 0xff667f;
/// The dot of a source that found a moderate risk.
const SOURCE_MID: u32 = 0xfcbb00;
/// The dot of a source that found nothing.
const SOURCE_LOW: u32 = 0x00d294;
/// The dot of a source that did not answer.
const SOURCE_NONE: u32 = 0x90a1b9;

/// A colour of the result page as the interface draws it.
pub fn ink(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

/// The colour of a band, by the tokens of the result page.
///
/// A band the program does not know falls back to the thresholds of the site
/// (15 / 50 / 70), so a colour added to the site later still shows something
/// sane.
pub fn band_hex(tone: Option<&str>, risk: u32) -> u32 {
    match tone {
        Some("emerald") => BAND_EMERALD,
        Some("green") | Some("success") | Some("low") => BAND_GREEN,
        Some("amber") | Some("orange") | Some("yellow") | Some("warning") | Some("medium") => {
            BAND_AMBER
        }
        Some("red") | Some("danger") | Some("high") => BAND_RED,
        Some("slate") | Some("muted") | Some("gray") | Some("grey") => BAND_SLATE,
        _ => match risk {
            0..=14 => BAND_EMERALD,
            15..=49 => BAND_GREEN,
            50..=69 => BAND_AMBER,
            _ => BAND_RED,
        },
    }
}

/// The colour of a risk: the higher the number, the worse the address.
///
/// The band IPOK gives carries the colour it was drawn with, so it is taken when
/// it is there; a band the program does not know falls back to the number, so a
/// colour added to the interface later still shows something sane.
pub fn risk_color(risk: u32, tone: Option<&str>, _cx: &gpui_kit::App) -> Hsla {
    ink(band_hex(tone, risk))
}

/// The colour of the risk of a report.
pub fn report_color(report: &Report, cx: &gpui_kit::App) -> Hsla {
    match report.score {
        Some(risk) => risk_color(risk, report.tone.as_deref(), cx),
        // The sources had nothing to go on: there is no risk to colour.
        None => ink(BAND_SLATE),
    }
}

/// The colour of the use of an address, as the badge of the result page.
///
/// Both the short code ("ISP") and the key of the document ("isp") are known,
/// so an older cache with only the words still gets the right colour.
pub fn usage_hex(code: &str) -> u32 {
    match code {
        "ISP" | "isp" => 0x22c55e,
        "双ISP" | "dual_isp" | "dualIsp" => 0x2dd4bf,
        "BUS" | "business" => 0x3b82f6,
        "IDC" | "hosting" | "datacenter" => 0xf97316,
        "MOB" | "mobile" => 0xa78bfa,
        "EDU" | "education" => 0x38bdf8,
        "GOV" | "government" => 0x818cf8,
        _ => BAND_SLATE,
    }
}

/// The colour of a scene verdict.
///
/// The keys of the document and the words of an older cache and of the result
/// page are all understood.
pub fn scene_hex(verdict: &str) -> u32 {
    match verdict {
        "suitable" | "good" | "ok" | "可用" | "适合" | "IP 层不利证据较弱" => BAND_GREEN,
        "try" | "fair" | "caution" | "可试" | "谨慎" | "IP 层证据中等" => BAND_AMBER,
        "risky" | "poor" | "bad" | "不宜" | "不可用" | "IP 层不利证据较强" => BAND_RED,
        _ => BAND_SLATE,
    }
}

/// The colour of the filled stars of a scene (amber 400).
pub fn scene_star_hex() -> u32 {
    0xfbbf24
}

/// The colour of the small cap tag of a scene (orange 300).
pub fn cap_tag_hex() -> u32 {
    0xfdba74
}

/// The colour of a service or media status.
///
/// The words the report writes are taken first, then the keys of the document
/// and the words an older cache wrote.
pub fn status_hex(status: &str) -> u32 {
    match status.trim() {
        text if text.starts_with('✓') => BAND_GREEN,
        "地区名单已列入" | "可用" | "适合" => BAND_GREEN,
        "地区有条件 / IP 层需留意" | "受限" | "谨慎" | "可试" => BAND_AMBER,
        "地区未列入 / 已知限制" | "不可用" | "不宜" => BAND_RED,
        "available" | "ok" | "clean" | "usable" => BAND_GREEN,
        "restricted" | "partial" | "limited" => BAND_AMBER,
        "blocked" | "unavailable" => BAND_RED,
        _ => BAND_SLATE,
    }
}

/// The mark of a service or media status: ✓, !, ✕ or ?.
pub fn status_mark(status: &str) -> &'static str {
    match status_hex(status) {
        BAND_GREEN => "✓",
        BAND_AMBER => "!",
        BAND_RED => "✕",
        _ => "?",
    }
}

/// The colour of a signal chip: good news is emerald, the rest amber.
pub fn signal_hex(good: bool) -> u32 {
    if good {
        SIGNAL_GOOD
    } else {
        SIGNAL_BAD
    }
}

/// The colour of the wording shown when there is not enough evidence.
pub fn signal_slate_hex() -> u32 {
    SIGNAL_SLATE
}

/// The colour of the dot of a source in the risk table.
pub fn source_hex(risk: Option<u32>, ok: bool, stale: bool, flags: &[String]) -> u32 {
    if !ok {
        return SOURCE_NONE;
    }
    let Some(risk) = risk else {
        return SOURCE_NONE;
    };
    let has = |needle: &str| flags.iter().any(|flag| flag == needle);
    let strong = has("Tor")
        || has("tor")
        || has("滥用记录")
        || has("abuser")
        || has("代理")
        || has("proxy")
        || has("VPN")
        || has("vpn");
    if risk >= 65 || strong {
        return SOURCE_HIGH;
    }
    let moderate = has("机房")
        || has("hosting")
        || has("爬虫")
        || has("bot")
        || has("移动网络")
        || has("mobile");
    if risk >= 25 || stale || moderate {
        return SOURCE_MID;
    }
    SOURCE_LOW
}

/// The colour of a value of the report.
///
/// Numbers are risks and are coloured by the thresholds of the result page; a
/// count of findings is bad news unless it is zero; the findings themselves are
/// coloured by what they say.
pub fn value_hex(value: &str) -> Option<u32> {
    let text = value.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(number) = text.parse::<u32>() {
        return Some(band_hex(None, number));
    }
    // An older cache writes a count of findings ("2 项命中").
    if let Some(count) = text
        .split_whitespace()
        .next()
        .and_then(|first| first.parse::<u32>().ok())
    {
        return Some(if count == 0 { BAND_GREEN } else { BAND_RED });
    }
    if text.starts_with('✓') {
        return Some(BAND_GREEN);
    }
    if text.starts_with("命中") {
        return Some(BAND_RED);
    }
    if text.contains("地区名单已列入") {
        return Some(BAND_GREEN);
    }
    if text.contains("地区有条件") {
        return Some(BAND_AMBER);
    }
    if text.contains("地区未列入") {
        return Some(BAND_RED);
    }
    if text.contains("不能据此判定") {
        return Some(BAND_AMBER);
    }
    if text.contains("高连坐风险") {
        return Some(BAND_RED);
    }
    if text.contains("邻里偏脏") {
        return Some(0xf97316);
    }
    if text.contains("邻里尚可") {
        return Some(BAND_AMBER);
    }
    if text.contains("邻里干净") {
        return Some(BAND_GREEN);
    }
    if text.contains("国家一致") {
        return Some(BAND_GREEN);
    }
    if text.contains("国家不同") {
        return Some(BAND_AMBER);
    }
    if text.contains("无法比较") {
        return Some(BAND_SLATE);
    }
    if text.contains("较差") {
        return Some(BAND_RED);
    }
    if text.contains("较好") {
        return Some(BAND_GREEN);
    }
    if text.contains("一般") {
        return Some(BAND_AMBER);
    }
    if text.contains("机房封顶") {
        return Some(0xf97316);
    }
    match text {
        // Nothing was found: that is good news.
        "未检出" | "未命中" => Some(BAND_GREEN),
        "未测" | "未知" | "—" => Some(BAND_SLATE),
        // Not suitable.
        "不宜" | "不可用" => Some(BAND_RED),
        // Use with care.
        "谨慎" | "受限" | "可试" => Some(BAND_AMBER),
        // Fine.
        "适合" | "可用" => Some(BAND_GREEN),
        _ => None,
    }
}

/// The risk of the report, in a circle.
///
/// The circle is filled as far as the risk goes, so it can be read at a glance.
/// An address without a score gets an empty circle.
pub fn risk_circle(report: &Report, cx: &gpui_kit::App) -> impl IntoElement {
    risk_circle_with_size(report, cx, 56.)
}

/// The circle of the risk at the size the surface has room for.
fn risk_circle_with_size(report: &Report, cx: &gpui_kit::App, size: f32) -> impl IntoElement {
    let color = report_color(report, cx);
    ProgressCircle::new("ipok-risk-circle")
        .value(report.score.unwrap_or(0) as f32)
        .color(color)
        .with_size(ComponentSize::Size(px(size)))
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(color)
                .child(match report.score {
                    Some(risk) => risk.to_string(),
                    None => "—".to_string(),
                }),
        )
}

/// The risk of the report in the compact shape of the panel.
///
/// The panel has little horizontal room, so the band words are small and the
/// circle is smaller than on the pages: the address beside them stays whole
/// for an IPv4 address instead of being cut off.
pub fn risk_compact(report: &Report, cx: &gpui_kit::App) -> impl IntoElement {
    let color = report_color(report, cx);
    let band = band_text(report);
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .flex_shrink_0()
        .when(!band.is_empty(), |this| {
            this.child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(color)
                    .child(band),
            )
        })
        .child(risk_circle_with_size(report, cx, 40.))
}

/// The risk of the report with the band beside it.
///
/// The band is the words IPOK puts the number in ("高风险"); it stands to the
/// left of the circle, in the colour of the risk.
pub fn risk_with_band(report: &Report, cx: &gpui_kit::App) -> impl IntoElement {
    let color = report_color(report, cx);
    let band = band_text(report);
    div()
        .flex()
        .items_center()
        .gap_2()
        .flex_shrink_0()
        .when(!band.is_empty(), |this| {
            this.child(
                div()
                    .text_xl()
                    .font_semibold()
                    .text_color(color)
                    .child(band),
            )
        })
        .child(risk_circle(report, cx))
}

/// The band the interface puts the risk in.
///
/// An address without a score is put in the band of the evidence that is not
/// enough, in the words of the result page; nothing is made up for it.
pub fn band_text(report: &Report) -> String {
    if report.scored() {
        report.band.clone().unwrap_or_default()
    } else {
        "证据不足".to_string()
    }
}

/// The flag of the place the address is in.
pub fn flag(report: &Report, cx: &mut gpui_kit::App) -> Option<std::sync::Arc<RenderImage>> {
    if report.country_code.is_empty() {
        return None;
    }
    crate::features::flags::flag(&report.country_code, cx)
}

/// The credit of the site the report comes from: the words and the link.
///
/// The terms of the interface require the source to be named and linked wherever
/// the data is shown, so this is part of the report and not a decoration.
pub fn site_brand(cx: &gpui_kit::App) -> impl IntoElement {
    brand("数据来源 IPOK", cx)
}

/// The credit of the site, short enough for the panel of the menu bar icon.
pub fn site_brand_short(cx: &gpui_kit::App) -> impl IntoElement {
    brand("IPOK", cx)
}

/// The words of the credit, as a link to the site.
fn brand(text: &'static str, cx: &gpui_kit::App) -> impl IntoElement {
    div()
        .id(SharedString::from("ipok-site"))
        .flex()
        .items_center()
        .gap_1()
        .px_1()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(|this| this.bg(cx.theme().accent.opacity(0.1)))
        .on_click(|_, _, cx| {
            cx.open_with_system(std::path::Path::new(crate::features::ipok::SITE_URL));
        })
        .child(div().text_xs().child(text))
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::{
        band_hex, band_text, cap_tag_hex, scene_hex, scene_star_hex, signal_hex, source_hex,
        status_hex, status_mark, usage_hex, value_hex,
    };
    use crate::features::ipok::Report;

    fn report(band: Option<&str>, risk: Option<u32>) -> Report {
        Report {
            band: band.map(str::to_string),
            score: risk,
            ..Report::default()
        }
    }

    #[test]
    fn the_band_of_a_scored_address_is_its_band() {
        assert_eq!(band_text(&report(Some("高风险"), Some(70))), "高风险");
    }

    #[test]
    fn an_address_without_a_score_is_not_given_a_band() {
        // The interface may still put a word in the band of an address it could
        // not judge; the card shows the words of the insufficient evidence
        // instead.
        assert_eq!(band_text(&report(Some("高风险"), None)), "证据不足");
        assert_eq!(band_text(&report(None, Some(70))), "");
    }

    #[test]
    fn the_band_colours_follow_the_tokens_of_the_site() {
        assert_eq!(band_hex(Some("emerald"), 5), 0x16a34a);
        assert_eq!(band_hex(Some("green"), 27), 0x22c55e);
        assert_eq!(band_hex(Some("amber"), 55), 0xeab308);
        assert_eq!(band_hex(Some("red"), 70), 0xef4444);
        assert_eq!(band_hex(Some("slate"), 0), 0x94a3b8);
        // An older name of the same band keeps its colour.
        assert_eq!(band_hex(Some("danger"), 70), 0xef4444);
        assert_eq!(band_hex(Some("warning"), 55), 0xeab308);
        assert_eq!(band_hex(Some("success"), 27), 0x22c55e);
    }

    #[test]
    fn a_band_without_a_tone_falls_back_to_the_thresholds() {
        assert_eq!(band_hex(None, 0), 0x16a34a);
        assert_eq!(band_hex(None, 14), 0x16a34a);
        assert_eq!(band_hex(None, 15), 0x22c55e);
        assert_eq!(band_hex(None, 49), 0x22c55e);
        assert_eq!(band_hex(None, 50), 0xeab308);
        assert_eq!(band_hex(None, 69), 0xeab308);
        assert_eq!(band_hex(None, 70), 0xef4444);
        assert_eq!(band_hex(Some("aToneNobodyKnows"), 80), 0xef4444);
    }

    #[test]
    fn the_use_of_an_address_has_its_own_colour() {
        assert_eq!(usage_hex("ISP"), 0x22c55e);
        assert_eq!(usage_hex("双ISP"), 0x2dd4bf);
        assert_eq!(usage_hex("BUS"), 0x3b82f6);
        assert_eq!(usage_hex("IDC"), 0xf97316);
        assert_eq!(usage_hex("MOB"), 0xa78bfa);
        assert_eq!(usage_hex("EDU"), 0x38bdf8);
        assert_eq!(usage_hex("GOV"), 0x818cf8);
        assert_eq!(usage_hex("N/A"), 0x94a3b8);
        // The key of the document is understood too.
        assert_eq!(usage_hex("isp"), 0x22c55e);
        assert_eq!(usage_hex("hosting"), 0xf97316);
    }

    #[test]
    fn the_verdicts_and_the_statuses_take_their_colours() {
        assert_eq!(scene_hex("suitable"), 0x22c55e);
        assert_eq!(scene_hex("try"), 0xeab308);
        assert_eq!(scene_hex("risky"), 0xef4444);
        // The words an older cache wrote keep their colour.
        assert_eq!(scene_hex("可用"), 0x22c55e);
        assert_eq!(scene_hex("可试"), 0xeab308);
        assert_eq!(scene_hex("不宜"), 0xef4444);

        assert_eq!(status_hex("地区名单已列入"), 0x22c55e);
        assert_eq!(status_hex("地区有条件 / IP 层需留意"), 0xeab308);
        assert_eq!(status_hex("地区未列入 / 已知限制"), 0xef4444);
        assert_eq!(status_hex("未知"), 0x94a3b8);
        assert_eq!(status_hex("可用"), 0x22c55e);
        assert_eq!(status_hex("受限"), 0xeab308);
        assert_eq!(status_hex("不可用"), 0xef4444);
        assert_eq!(status_mark("地区名单已列入"), "✓");
        assert_eq!(status_mark("地区有条件 / IP 层需留意"), "!");
        assert_eq!(status_mark("地区未列入 / 已知限制"), "✕");
        assert_eq!(status_mark("未知"), "?");
    }

    #[test]
    fn the_scene_stars_and_the_datacenter_cap_take_their_colours() {
        assert_eq!(scene_star_hex(), 0xfbbf24);
        assert_eq!(cap_tag_hex(), 0xfdba74);
    }

    #[test]
    fn a_signal_and_a_source_take_their_colours() {
        assert_eq!(signal_hex(false), 0xffd236);
        assert_eq!(signal_hex(true), 0x5ee9b5);

        // High risk or a strong flag is the rose dot.
        assert_eq!(
            source_hex(Some(73), true, false, &["滥用记录".to_string()]),
            0xff667f
        );
        assert_eq!(source_hex(Some(70), true, false, &[]), 0xff667f);
        assert_eq!(
            source_hex(Some(10), true, false, &["Tor".to_string()]),
            0xff667f
        );
        // A moderate risk, a stale answer or a mild flag is amber.
        assert_eq!(source_hex(Some(25), true, false, &[]), 0xfcbb00);
        assert_eq!(source_hex(Some(10), true, true, &[]), 0xfcbb00);
        assert_eq!(
            source_hex(Some(10), true, false, &["机房".to_string()]),
            0xfcbb00
        );
        // Nothing found is green; no answer is slate.
        assert_eq!(source_hex(Some(10), true, false, &[]), 0x00d294);
        assert_eq!(source_hex(Some(0), true, false, &[]), 0x00d294);
        assert_eq!(source_hex(Some(10), false, false, &[]), 0x90a1b9);
        assert_eq!(source_hex(None, true, false, &[]), 0x90a1b9);
    }

    #[test]
    fn the_values_of_the_score_breakdown_are_coloured_by_what_they_say() {
        assert_eq!(value_hex("27"), Some(0x22c55e));
        assert_eq!(value_hex("70"), Some(0xef4444));
        assert_eq!(value_hex("命中 1 / 5 个列表"), Some(0xef4444));
        assert_eq!(value_hex("✓ 已完成查询的列表均未命中"), Some(0x22c55e));
        assert_eq!(
            value_hex("仅 2 / 5 个列表返回有效结果，不能据此判定全部未命中"),
            Some(0xeab308)
        );
        assert_eq!(value_hex("邻里干净 · 0/256"), Some(0x22c55e));
        assert_eq!(value_hex("邻里偏脏 · 12/256"), Some(0xf97316));
        assert_eq!(value_hex("高连坐风险 · 80/256"), Some(0xef4444));
        assert_eq!(value_hex("国家一致 · 注册国 HK · 定位 HK"), Some(0x22c55e));
        assert_eq!(value_hex("国家不同 · 注册国 GB · 定位 HK"), Some(0xeab308));
        assert_eq!(value_hex("无法比较"), Some(0x94a3b8));
        assert_eq!(value_hex("1-5 人 · 较好"), Some(0x22c55e));
        // The counts of an older cache keep their meaning.
        assert_eq!(value_hex("2 项命中"), Some(0xef4444));
        assert_eq!(value_hex("0 项命中"), Some(0x22c55e));
        assert_eq!(value_hex("未检出"), Some(0x22c55e));
        assert_eq!(value_hex("—"), Some(0x94a3b8));
        assert_eq!(value_hex(""), None);
        assert_eq!(value_hex("a word nobody knows"), None);
    }
}
