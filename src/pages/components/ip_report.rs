//! The parts of the report that more than one place shows.
//!
//! The overview page and the panel of the menu bar icon both show the report:
//! the address the machine goes out by, where it is, how risky it is and where
//! the judgement comes from. The colour of the risk, the circle that draws it
//! and the credit of the site live here, so that both places look the same.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size as ComponentSize};
use gpui_kit::*;

use crate::features::ipok::Report;

/// The colour of a risk: the higher the number, the worse the address.
///
/// The band IPOK gives carries the colour it was drawn with, so it is taken when
/// it is there; a band the program does not know falls back to the number, so a
/// colour added to the interface later still shows something sane.
pub fn risk_color(risk: u32, tone: Option<&str>, cx: &gpui_kit::App) -> Hsla {
    match tone {
        Some("red") | Some("danger") | Some("high") => cx.theme().danger,
        Some("orange") | Some("amber") | Some("warning") | Some("medium") => cx.theme().warning,
        Some("green") | Some("success") | Some("low") => cx.theme().success,
        _ => match risk {
            0..=29 => cx.theme().success,
            30..=69 => cx.theme().warning,
            _ => cx.theme().danger,
        },
    }
}

/// The colour of the risk of a report.
pub fn report_color(report: &Report, cx: &gpui_kit::App) -> Hsla {
    match report.score {
        Some(risk) => risk_color(risk, report.tone.as_deref(), cx),
        // The sources had nothing to go on: there is no risk to colour.
        None => cx.theme().muted_foreground,
    }
}

/// The risk of the report, in a circle.
///
/// The circle is filled as far as the risk goes, so it can be read at a glance.
/// An address without a score gets an empty circle.
pub fn risk_circle(report: &Report, cx: &gpui_kit::App) -> impl IntoElement {
    let color = report_color(report, cx);
    ProgressCircle::new("ipok-risk-circle")
        .value(report.score.unwrap_or(0) as f32)
        .color(color)
        .with_size(ComponentSize::Size(px(56.)))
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

/// The risk of the report with the band beside it.
///
/// The band is the words IPOK puts the number in ("高风险"); it stands to the
/// left of the circle, in the colour of the risk.
pub fn risk_with_band(report: &Report, cx: &gpui_kit::App) -> impl IntoElement {
    let color = report_color(report, cx);
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_xl()
                .font_semibold()
                .text_color(color)
                .child(band_text(report)),
        )
        .child(risk_circle(report, cx))
}

/// The band the interface puts the risk in.
///
/// An address without a score has no band; the card says why in the notes
/// instead of making one up.
pub fn band_text(report: &Report) -> String {
    match (&report.band, report.scored()) {
        (Some(band), true) => band.clone(),
        _ => String::new(),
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
    use super::band_text;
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
    fn an_address_without_a_score_has_no_band() {
        // The interface may still put a word in the band of an address it could
        // not judge; the card must not show it as if it were a verdict.
        assert_eq!(band_text(&report(Some("高风险"), None)), "");
        assert_eq!(band_text(&report(None, Some(70))), "");
    }
}
