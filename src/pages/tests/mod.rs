//! The tests of the program.
//!
//! The page has several tabs. The first one is the exit check: it asks a list
//! of sites which address they see, so the user sees whether the rules of the
//! core send the traffic out through one address or through several.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::app::App;
use crate::features::application_config::ApplicationSettings;
use crate::pages::settings::app_entity;

mod exit_check;
mod unlock_check;

/// The tabs of the page.
const TABS: [&str; 2] = ["出口检测", "解锁检测"];

/// The tab of the exit check.
pub const EXIT_CHECK_TAB: usize = 0;

/// The tab of the unlock check.
pub const UNLOCK_CHECK_TAB: usize = 1;

/// The content of a cell, in the middle of the column.
///
/// The table says how a column is aligned ✓, but the content the page writes
/// is a box of its own ✓, so it is put in the middle here ✓.
pub(super) fn centered(content: AnyElement) -> AnyElement {
    div()
        .w_full()
        .h_full()
        .flex()
        .justify_center()
        .items_center()
        .child(content)
        .into_any_element()
}

/// The colour of the delay of an answer.
///
/// A quick answer is green, a slower one is yellow, a very slow one is red,
/// and an answer that never came (the timeout) is grey.
pub(super) fn delay_color(elapsed: std::time::Duration, cx: &gpui_kit::App) -> Hsla {
    /// An answer that comes this fast is good.
    const QUICK: std::time::Duration = std::time::Duration::from_millis(150);
    /// An answer that comes this fast is still all right.
    const SLOW: std::time::Duration = std::time::Duration::from_millis(500);
    /// An answer that takes longer than this did not come: the test waits
    /// five seconds and then gives up.
    const VERY_SLOW: std::time::Duration = std::time::Duration::from_millis(5000);
    if elapsed < QUICK {
        cx.theme().success
    } else if elapsed < SLOW {
        cx.theme().warning
    } else if elapsed < VERY_SLOW {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    }
}

/// Page ID: page.tests
pub fn render(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(cx))
        .child(tab_bar(app, cx))
        .child(content(app, window, cx))
}

/// The head of the page: what the page is for.
fn page_header(cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().text_lg().font_semibold().child("测试"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("看看这台机器出去的时候是什么样子的。"),
        )
}

/// The tabs that switch between the tests.
fn tab_bar(app: &App, cx: &mut Context<App>) -> Div {
    div()
        .px_4()
        .pt_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            TabBar::new("tests-tabs")
                .underline()
                .selected_index(app.tests.tab)
                .children(TABS.iter().map(|label| Tab::new().label(*label)))
                .on_click(move |index, window, cx| {
                    let tab = *index;
                    if let Some(app) = app_entity(window, cx) {
                        app.update(cx, |app, cx| app.select_test_tab(tab, cx));
                    }
                }),
        )
}

/// The choices of how many are asked at the same time.
///
/// One is a queue: the next one is asked only after the last one is answered.
const CONCURRENCY_CHOICES: [usize; 5] = [1, 2, 4, 8, 16];

/// The button that says how many are asked at the same time.
///
/// Both tests use it ✓, and the number is the same for both ✓.
pub(super) fn concurrency_button(cx: &mut Context<App>) -> impl IntoElement {
    let concurrency = ApplicationSettings::test_concurrency(cx);
    let label = if concurrency == 1 {
        "排队".to_string()
    } else {
        format!("并发 {concurrency}")
    };
    Button::new("tests-concurrency")
        .label(label)
        .accessibility_label("同时问几个站点")
        .tooltip("同时问几个站点；排队就是一个一个来。")
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            for choice in CONCURRENCY_CHOICES {
                let text = if choice == 1 {
                    "排队（一个一个来）".to_string()
                } else {
                    format!("{choice} 个")
                };
                menu = menu.item(PopupMenuItem::new(text).on_click(move |_, _, cx| {
                    if let Err(error) = ApplicationSettings::set_test_concurrency(cx, choice) {
                        crate::features::logging::error("tests", &error);
                    }
                }));
            }
            menu
        })
}

/// The test that is shown.
///
/// The table of the test takes the room that is left in the window, so its
/// last rows are never covered by the status bar.
fn content(app: &App, window: &mut Window, cx: &mut Context<App>) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(match app.tests.tab {
            UNLOCK_CHECK_TAB => unlock_check::render(window, cx).into_any_element(),
            // The first tab is the exit check.
            EXIT_CHECK_TAB => exit_check::render(window, cx).into_any_element(),
            _ => exit_check::render(window, cx).into_any_element(),
        })
}
