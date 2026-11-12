//! The parts of the CleanIP report that more than one place shows.
//!
//! The overview page and the panel of the menu bar icon both show the report:
//! the address the machine goes out by, where it is and the score the site
//! gives it. The colour of the score and the circle that draws it live here,
//! so that both places look the same.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Size as ComponentSize};
use gpui_kit::*;

use crate::features::cleanip::Report;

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
