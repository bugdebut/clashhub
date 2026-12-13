//! The parts of the CleanIP report that more than one place shows.
//!
//! The overview page and the panel of the menu bar icon both show the report:
//! the address the machine goes out by, where it is and the score the site
//! gives it. The colour of the score, the circle that draws it and the brand
//! of the site live here, so that both places look the same.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size as ComponentSize};
use gpui_kit::*;

use crate::features::cleanip::{self, Report};

/// The colour of a score: green when it is high, orange in the middle, red when
/// it is low.
pub fn score_color(score: u32, cx: &gpui_kit::App) -> Hsla {
    match score {
        80..=100 => cx.theme().success,
        50..=79 => cx.theme().warning,
        _ => cx.theme().danger,
    }
}

/// The score of the report, in a circle.
///
/// The circle is filled as far as the score goes, so the score can be read at
/// a glance. An address the site has not scored gets an empty circle.
pub fn score_circle(report: &Report, cx: &gpui_kit::App) -> impl IntoElement {
    let color = match report.score {
        Some(score) => score_color(score, cx),
        // The site has no score for this address.
        None => cx.theme().muted_foreground,
    };
    ProgressCircle::new("cleanip-score-circle")
        .value(report.score.unwrap_or(0) as f32)
        .color(color)
        .with_size(ComponentSize::Size(px(56.)))
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(color)
                .child(match report.score {
                    Some(score) => score.to_string(),
                    None => "—".to_string(),
                }),
        )
}

/// The score of the report with the grade beside it.
///
/// The grade is the letter the site gives the score; it stands to the left of
/// the circle, in the colour of the score.
pub fn score_with_grade(report: &Report, cx: &gpui_kit::App) -> impl IntoElement {
    let color = match report.score {
        Some(score) => score_color(score, cx),
        None => cx.theme().muted_foreground,
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_xl()
                .font_semibold()
                .text_color(color)
                .child(grade_text(report)),
        )
        .child(score_circle(report, cx))
}

/// The grade the site gives the score.
///
/// The site has no grade for an address it has not scored; then it says why
/// instead.
pub fn grade_text(report: &Report) -> String {
    match &report.grade {
        Some(grade) => grade.clone(),
        None => report.score_note.clone().unwrap_or_default(),
    }
}

/// The brand of the site of the report: its icon and its name.
///
/// Clicking it opens the site of the report.
pub fn site_brand(cx: &mut gpui_kit::App) -> impl IntoElement {
    // The icon of the site is drawn at the size it is shown in ✓, not at the
    // size the file says it is ✓.
    let icon =
        match cleanip::cached_favicon().and_then(|path| cleanip::drawn_picture(&path, 14., cx)) {
            Some(image) => img(ImageSource::Render(image))
                .size(px(14.0))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => div().size(px(14.0)).into_any_element(),
        };
    div()
        .id(SharedString::from("cleanip-site"))
        .flex()
        .items_center()
        .gap_1()
        .px_1()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(|this| this.bg(cx.theme().accent.opacity(0.1)))
        .on_click(|_, _, cx| {
            cx.open_with_system(std::path::Path::new(cleanip::SITE_URL));
        })
        .child(icon)
        .child(div().text_xs().child("cleanip.io"))
}

#[cfg(test)]
mod tests {
    // The parent's glob import brings in `gpui_kit::*`, whose `test` module
    // shadows the built-in `#[test]` attribute, so the imports are explicit.
    use super::grade_text;
    use crate::features::cleanip::Report;

    fn report(grade: Option<&str>, score: Option<u32>, note: Option<&str>) -> Report {
        Report {
            grade: grade.map(str::to_string),
            score,
            score_note: note.map(str::to_string),
            ..Report::default()
        }
    }

    #[test]
    fn the_grade_of_a_scored_address_is_its_grade() {
        assert_eq!(grade_text(&report(Some("B"), Some(66), None)), "B");
    }

    #[test]
    fn an_address_without_a_grade_shows_what_the_site_says() {
        assert_eq!(
            grade_text(&report(None, None, Some("暂未检测"))),
            "暂未检测"
        );
    }

    #[test]
    fn an_address_without_a_grade_and_without_a_note_shows_nothing() {
        assert_eq!(grade_text(&report(None, Some(66), None)), "");
    }
}
