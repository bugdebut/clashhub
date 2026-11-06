//! The log of the program and of the core.
//!
//! The page shows the end of the two log files and the files that were
//! rotated away. The rules of the rotation are set in the program settings.

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::*;

use crate::app::App;
use crate::features::core_manager;
use crate::features::logging;

/// How many bytes of a log file are read.
const TAIL_BYTES: u64 = 128 * 1024;

/// How many lines of a log file are shown.
const TAIL_LINES: usize = 200;

/// Page ID: page.logs
pub fn render(cx: &mut Context<App>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(page_header(cx))
        .child(content(cx))
}

fn page_header(cx: &mut Context<App>) -> Div {
    let refresh = Button::new("logs-refresh")
        .label("刷新")
        .icon(Icon::new(IconName::RefreshCw))
        .ghost()
        .on_click(|_, window, cx| {
            if let Some(app) = crate::pages::settings::app_entity(window, &*cx) {
                app.update(cx, |_, cx| cx.notify());
            }
        });
    let open = Button::new("logs-open-directory")
        .label("打开日志目录")
        .ghost()
        .on_click(|_, _, cx| open_log_directory(cx));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().text_lg().font_semibold().child("日志"))
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("程序运行日志与内核日志；轮转规则在「程序配置」里设置。"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(refresh)
                .child(open),
        )
}

fn open_log_directory(cx: &mut gpui_kit::App) {
    match logging::log_directory() {
        Ok(path) => cx.open_with_system(&path),
        Err(error) => {
            crate::features::application_config::ApplicationSettings::set_persistence_error(
                cx,
                format!("无法确定日志目录：{error}"),
            )
        }
    }
}

fn content(cx: &mut Context<App>) -> impl IntoElement {
    let policy = logging::current_policy(cx);
    let app_log = LogView::read(logging::APP_LOG_NAME);
    let core_log = LogView::read(core_manager::CORE_LOG_NAME);
    div()
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .p_4()
        .flex()
        .flex_col()
        .gap_4()
        .child(rules_card(&policy, cx))
        .child(app_log.card("程序日志", cx))
        .child(core_log.card("内核日志", cx))
}

/// The rules the log files are rotated by.
fn rules_card(policy: &logging::RotationPolicy, cx: &mut Context<App>) -> Div {
    let rules = if !policy.enabled {
        "已关闭：日志写进同一个文件，不再轮转".to_string()
    } else {
        let mut parts = Vec::new();
        if policy.by_date {
            parts.push("按日期".to_string());
        }
        if policy.by_size {
            parts.push(format!("按大小（上限 {} MB）", policy.max_size_mb()));
        }
        if parts.is_empty() {
            "已开启，但没有选择轮转的条件".to_string()
        } else {
            format!("{}；最多保留 {} 个文件", parts.join("、"), policy.max_files)
        }
    };
    card(
        div().text_sm().font_semibold().child("轮转规则").child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(rules),
        ),
        cx,
    )
}

/// One log: the file that is written to and the files that were rotated away.
struct LogView {
    /// Where the file that is written to is.
    path: Option<PathBuf>,
    /// How big the file is.
    size: u64,
    /// The lines at the end of the file.
    lines: Vec<String>,
    /// The files that were rotated away, newest first.
    rotated: Vec<(String, u64)>,
}

impl LogView {
    /// Reads the log of `base` from the log directory.
    fn read(base: &str) -> Self {
        let directory = logging::log_directory().ok();
        let path = directory
            .as_ref()
            .map(|directory| directory.join(format!("{base}.log")));
        let (size, lines) = match path.as_ref() {
            Some(path) => read_tail(path),
            None => (0, Vec::new()),
        };
        let rotated = logging::rotated_files(base)
            .into_iter()
            .map(|path| {
                let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                (name, size)
            })
            .collect();
        Self {
            path,
            size,
            lines,
            rotated,
        }
    }

    /// The card the page shows for this log.
    fn card(&self, title: &str, cx: &mut Context<App>) -> Div {
        let where_ = match &self.path {
            Some(path) => format!("{} · {}", path.display(), format_bytes(self.size)),
            None => "日志目录不可用".to_string(),
        };
        let mut content = div()
            .text_sm()
            .font_semibold()
            .child(title.to_string())
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(where_),
            );
        if self.lines.is_empty() {
            content = content.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("还没有内容。"),
            );
        } else {
            let family = cx.theme().mono_font_family.clone();
            content = content.child(
                div()
                    .max_h(px(320.0))
                    .overflow_y_scrollbar()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .p_2()
                    .children(self.lines.iter().map(|line| {
                        div()
                            .text_xs()
                            .font_family(family.clone())
                            .whitespace_nowrap()
                            .child(line.clone())
                    })),
            );
        }
        if !self.rotated.is_empty() {
            content = content.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("已轮转 {} 个文件：", self.rotated.len())),
            );
            content = content.child(div().children(self.rotated.iter().map(|(name, size)| {
                div()
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .whitespace_nowrap()
                    .child(format!("{name} · {}", format_bytes(*size)))
            })));
        }
        card(content, cx)
    }
}

/// A card with a border around it.
fn card(content: Div, cx: &mut Context<App>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .p_3()
        .child(content)
}

/// Reads the size of the file and the lines at its end.
fn read_tail(path: &std::path::Path) -> (u64, Vec<String>) {
    let Ok(metadata) = std::fs::metadata(path) else {
        return (0, Vec::new());
    };
    let size = metadata.len();
    let Ok(mut file) = std::fs::File::open(path) else {
        return (size, Vec::new());
    };
    let start = size.saturating_sub(TAIL_BYTES);
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return (size, Vec::new());
    }
    let mut buffer = Vec::new();
    if file.read_to_end(&mut buffer).is_err() {
        return (size, Vec::new());
    }
    let text = String::from_utf8_lossy(&buffer);
    let all: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    let lines: Vec<String> = all.into_iter().rev().take(TAIL_LINES).rev().collect();
    (size, lines)
}

/// The size of a file, the way the page shows it.
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::{read_tail, TAIL_LINES};

    #[test]
    fn reads_the_lines_at_the_end_of_a_file() {
        let path = std::env::temp_dir().join(format!(
            "yanet-clash-logs-page-test-{}.log",
            std::process::id()
        ));
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        let (size, lines) = read_tail(&path);
        assert_eq!(size, 14);
        assert_eq!(lines, vec!["one", "two", "three"]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn shows_only_the_last_lines_of_a_long_file() {
        let path = std::env::temp_dir().join(format!(
            "yanet-clash-logs-page-long-{}.log",
            std::process::id()
        ));
        let text: String = (0..500).map(|number| format!("line {number}\n")).collect();
        std::fs::write(&path, text).unwrap();
        let (_, lines) = read_tail(&path);
        assert_eq!(lines.len(), TAIL_LINES);
        assert_eq!(lines.last().unwrap(), "line 499");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_that_is_not_there_has_no_lines() {
        let path = std::env::temp_dir().join("yanet-clash-logs-page-missing.log");
        let _ = std::fs::remove_file(&path);
        let (size, lines) = read_tail(&path);
        assert_eq!(size, 0);
        assert!(lines.is_empty());
    }
}
