//! The charts of the traffic and of the memory of the core.
//!
//! The core pushes a sample of the traffic and of the memory every second;
//! the charts draw them.

use gpui_kit::component::chart::{AreaChart, LineChart};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::features::core_stats::traffic::{Memory, Traffic};
use crate::features::core_stats::StatsState;

/// One point of the traffic chart: the rates of the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrafficPoint {
    /// When the sample was taken, in seconds since the epoch.
    pub time: u64,
    /// How much is sent per second, in bytes.
    pub up: u64,
    /// How much is received per second, in bytes.
    pub down: u64,
}

/// One point of the memory chart: the memory the core took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemoryPoint {
    /// When the sample was taken, in seconds since the epoch.
    pub time: u64,
    /// How much memory the core takes, in bytes.
    pub inuse: u64,
}

/// The points of the traffic chart, one for each sample.
pub fn traffic_points(samples: &[Traffic]) -> Vec<TrafficPoint> {
    samples
        .iter()
        .map(|sample| TrafficPoint {
            time: sample.time,
            up: sample.up,
            down: sample.down,
        })
        .collect()
}

/// The points of the memory chart, one for each sample.
pub fn memory_points(samples: &[Memory]) -> Vec<MemoryPoint> {
    samples
        .iter()
        .map(|sample| MemoryPoint {
            time: sample.time,
            inuse: sample.inuse,
        })
        .collect()
}

/// The color of the upload line of the traffic chart.
///
/// The chart colors of the theme are all shades of blue, so the upload and the
/// download would be hard to tell apart. The upload takes the warning colour
/// and the download the success colour, so the two lines read at a glance.
pub fn upload_color(cx: &gpui_kit::App) -> Hsla {
    cx.theme().warning
}

/// The color of the download line of the traffic chart.
pub fn download_color(cx: &gpui_kit::App) -> Hsla {
    cx.theme().success
}

/// The line of the traffic of the core.
///
/// The upload and the download are two lines of the same chart, so they can be
/// compared at a glance. The chart is an area chart with a transparent fill,
/// which leaves only the two lines; the component draws one line per series on
/// one pair of axes, and a line chart of its own draws only one series.
pub fn traffic_chart(points: Vec<TrafficPoint>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let up_color = upload_color(cx);
    let down_color = download_color(cx);
    // The area under the line is not filled, so only the two lines show.
    let no_fill = cx.theme().chart_2.opacity(0.);
    div().size_full().child(
        AreaChart::new(points)
            .id("dashboard-traffic-chart")
            .x(|point| time_label(point.time))
            .y(|point| point.up as f64)
            .stroke(up_color)
            .fill(no_fill)
            .name("上传")
            .y(|point| point.down as f64)
            .stroke(down_color)
            .fill(no_fill)
            .name("下载")
            .linear()
            .y_axis(true)
            .grid(true)
            // Only a few labels on the time axis, so they do not run into
            // each other.
            .x_tick_count(5)
            .y_tick_format(format_rate)
            .tooltip_value(|point, index, value| {
                let rate = if index == 0 {
                    point.up as f64
                } else {
                    point.down as f64
                };
                format!("{}/s ({rate}/s)", format_bytes(value)).into()
            }),
    )
}

/// A small plot of the traffic of the core: the upload and the download.
///
/// The panel has little room, so the plot has neither axes nor a grid: only
/// the two lines show, and the rates of the moment are written under them.
pub fn traffic_sparkline(points: Vec<TrafficPoint>, cx: &gpui_kit::App) -> impl IntoElement {
    let up_color = upload_color(cx);
    let down_color = download_color(cx);
    // The area under the line is not filled, so only the two lines show.
    let no_fill = cx.theme().chart_2.opacity(0.);
    // The scale of the chart needs a range: when there is no traffic at all,
    // every value is the same and the chart would draw nothing. The range
    // starts at one byte per second, so the line still shows.
    let peak = points
        .iter()
        .map(|point| point.up.max(point.down) as f64)
        .fold(1.0, f64::max);
    div().size_full().child(
        AreaChart::new(points)
            .id("panel-traffic-chart")
            .x(|point| time_label(point.time))
            .y(|point| point.up as f64)
            .stroke(up_color)
            .fill(no_fill)
            .y(|point| point.down as f64)
            .stroke(down_color)
            .fill(no_fill)
            .linear()
            .y_domain(0., peak)
            .x_axis(false)
            .y_axis(false)
            .grid(false)
            .interactive(false),
    )
}

/// The chart of the memory the core takes.
pub fn memory_chart(points: Vec<MemoryPoint>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let color = cx.theme().chart_4;
    div().size_full().child(
        LineChart::new(points)
            .id("dashboard-memory-chart")
            .x(|point| time_label(point.time))
            .y(|point| point.inuse as f64)
            .stroke(color)
            .name("内存")
            .linear()
            .y_axis(true)
            .grid(true)
            .x_tick_count(5)
            .y_tick_format(format_bytes)
            .tooltip_value(|point, value| {
                format!(
                    "{} ({})",
                    format_bytes(value),
                    format_bytes(point.inuse as f64)
                )
                .into()
            }),
    )
}

/// What the traffic card says under its title.
///
/// When the core cannot be reached, that is what the card says: the reason is
/// more useful than an empty chart.
pub fn traffic_text(state: &StatsState) -> String {
    if let Some(error) = state.error.as_deref() {
        return format!("已断开：{error}");
    }
    match traffic_parts(state) {
        Some((up, down)) => format!("{up} · {down}"),
        None => "还没有连上内核。".to_string(),
    }
}

/// The upload and the download of the last sample, each as its own text.
///
/// The status bar gives the two halves a colour of their own ✓, so the text
/// has to be in two pieces. The wording is the one of [`traffic_text`] ✓, and
/// the two halves with the "·" between them say the same thing.
///
/// `None` when there is no speed to show: the core has not been reached yet,
/// or it has gone away.
pub fn traffic_parts(state: &StatsState) -> Option<(String, String)> {
    if state.error.is_some() {
        return None;
    }
    let traffic = state.traffic.last()?;
    Some((
        format!("上传 {}/s", format_bytes(traffic.up as f64)),
        format!("下载 {}/s", format_bytes(traffic.down as f64)),
    ))
}

/// The legend of the traffic chart: a dot of the colour of each line and its
/// name, so the two lines can be told apart.
pub fn traffic_legend(cx: &gpui_kit::App) -> impl IntoElement {
    let mut row = div().flex().items_center().gap_3().flex_shrink_0();
    for (label, color) in [("上传", upload_color(cx)), ("下载", download_color(cx))] {
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().size(px(8.)).rounded_full().bg(color))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                ),
        );
    }
    row
}

/// What the memory card says under its title.
pub fn memory_text(state: &StatsState) -> String {
    if let Some(error) = state.error.as_deref() {
        return format!("已断开：{error}");
    }
    match state.memory.last() {
        Some(memory) => format!("内核占用 {}", format_bytes(memory.inuse as f64)),
        None => "还没有连上内核。".to_string(),
    }
}

/// The time of a sample as the axis shows it: the hour, the minute and the
/// second.
fn time_label(time: u64) -> String {
    let moment = crate::features::logging::datetime::from_unix_seconds(time as i64);
    format!(
        "{:02}:{:02}:{:02}",
        moment.hour, moment.minute, moment.second
    )
}

/// A rate of bytes per second as the axis shows it.
fn format_rate(value: f64) -> String {
    format!("{}/s", format_bytes(value))
}

/// A number of bytes as the page shows it.
pub fn format_bytes(value: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = value;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::{
        format_bytes, memory_points, memory_text, traffic_parts, traffic_points, traffic_text,
    };
    use crate::features::core_stats::traffic::{Memory, Traffic};
    use crate::features::core_stats::StatsState;

    #[test]
    fn the_samples_become_the_points_of_the_charts() {
        let traffic = vec![
            Traffic {
                up: 10,
                down: 20,
                ..Default::default()
            },
            Traffic {
                up: 30,
                down: 40,
                ..Default::default()
            },
        ];
        let points = traffic_points(&traffic);
        assert_eq!(points.len(), 2);
        assert_eq!(points[0].up, 10);
        assert_eq!(points[1].down, 40);

        let memory = vec![Memory {
            inuse: 4096,
            ..Default::default()
        }];
        let points = memory_points(&memory);
        assert_eq!(points[0].inuse, 4096);
    }

    #[test]
    fn the_bytes_are_shown_with_a_unit() {
        assert_eq!(format_bytes(0.0), "0 B");
        assert_eq!(format_bytes(512.0), "512 B");
        assert_eq!(format_bytes(2048.0), "2.0 KB");
        assert_eq!(format_bytes(5.0 * 1024.0 * 1024.0), "5.0 MB");
    }

    #[test]
    fn the_card_says_the_rates_of_the_last_sample() {
        let mut state = StatsState::default();
        assert_eq!(traffic_text(&state), "还没有连上内核。");
        assert_eq!(memory_text(&state), "还没有连上内核。");

        state.push_traffic(Traffic {
            up: 1024,
            down: 2048,
            ..Default::default()
        });
        assert_eq!(traffic_text(&state), "上传 1.0 KB/s · 下载 2.0 KB/s");

        state.push_memory(Memory {
            inuse: 4096,
            ..Default::default()
        });
        assert_eq!(memory_text(&state), "内核占用 4.0 KB");
    }

    #[test]
    fn the_speed_is_in_two_halves() {
        let mut state = StatsState::default();
        // Without a sample there is no speed to show.
        assert_eq!(traffic_parts(&state), None);

        state.push_traffic(Traffic {
            up: 1024,
            down: 2048,
            ..Default::default()
        });
        assert_eq!(
            traffic_parts(&state),
            Some(("上传 1.0 KB/s".to_string(), "下载 2.0 KB/s".to_string()))
        );

        // The core is gone: there is no speed either.
        let state = StatsState {
            error: Some("连不上".to_string()),
            ..Default::default()
        };
        assert_eq!(traffic_parts(&state), None);
    }

    #[test]
    fn the_card_says_why_the_core_is_not_there() {
        let state = StatsState {
            error: Some("连不上".to_string()),
            ..Default::default()
        };
        assert_eq!(traffic_text(&state), "已断开：连不上");
        assert_eq!(memory_text(&state), "已断开：连不上");
    }
}
