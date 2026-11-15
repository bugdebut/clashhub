//! The tests of the program.
//!
//! The page has several tabs. The first one is the exit check: it asks a list
//! of sites which address they see, so the user sees whether the rules of the
//! core send the traffic out through one address or through several.

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::app::App;
use crate::pages::settings::app_entity;

mod exit_check;
mod unlock_check;

/// The tabs of the page.
const TABS: [&str; 2] = ["出口检测", "解锁检测"];

/// The tab of the exit check.
pub const EXIT_CHECK_TAB: usize = 0;

/// The tab of the unlock check.
pub const UNLOCK_CHECK_TAB: usize = 1;

/// The room the page needs around the table.
///
/// The head of the page, the tabs, the summary and the toolbar take this much
/// room; the table takes what is left of the window. The number is a guess,
/// because the height of the text depends on the font of the system: what
/// does not fit is read by scrolling the page.
pub(super) const ROOM_AROUND_TABLE: f32 = 478.;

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

/// The test that is shown.
///
/// The window can be too short for the whole test, so the content scrolls:
/// the table keeps the room it needs, and the user scrolls the page to it.
fn content(app: &App, window: &mut Window, cx: &mut Context<App>) -> impl IntoElement {
    div()
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .child(match app.tests.tab {
            UNLOCK_CHECK_TAB => unlock_check::render(window, cx).into_any_element(),
            // The first tab is the exit check.
            EXIT_CHECK_TAB => exit_check::render(window, cx).into_any_element(),
            _ => exit_check::render(window, cx).into_any_element(),
        })
}
