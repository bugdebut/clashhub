//! The charts of the traffic and of the memory of the core.
//!
//! The core pushes a sample of the traffic and of the memory every second;
//! the charts draw them.

use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::features::core_stats::traffic::{Memory, Traffic};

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

/// The time of a sample as the axis shows it: the hour, the minute and the
/// second.
fn time_label(time: u64) -> String {
    let moment = crate::features::logging::datetime::from_unix_seconds(time as i64);
    format!(
        "{:02}:{:02}:{:02}",
        moment.hour, moment.minute, moment.second
    )
}

/// The chart of the traffic of the core.
///
/// The upload and the download are two lines of the same chart, so they can be
/// compared at a glance.
pub fn traffic_chart(points: Vec<TrafficPoint>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let up_color = cx.theme().chart_2;
    let down_color = cx.theme().chart_3;
    div().h(px(180.)).w_full().child(
        AreaChart::new(points)
            .id("dashboard-traffic-chart")
            .x(|point| time_label(point.time))
            .y(|point| point.up as f64)
            .y(|point| point.down as f64)
            .stroke(up_color)
            .stroke(down_color)
            .name("上传")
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

/// The chart of the memory the core takes.
pub fn memory_chart(points: Vec<MemoryPoint>, cx: &mut gpui_kit::App) -> impl IntoElement {
    let color = cx.theme().chart_4;
    div().h(px(180.)).w_full().child(
        AreaChart::new(points)
            .id("dashboard-memory-chart")
            .x(|point| time_label(point.time))
            .y(|point| point.inuse as f64)
            .stroke(color)
            .name("内存")
            .linear()
            .y_axis(true)
            .grid(true)
            // Only a few labels on the time axis, so they do not run into
            // each other.
            .x_tick_count(5)
            .y_tick_format(format_bytes)
            .tooltip_value(|point, _, value| {
                format!("{value} ({})", format_bytes(point.inuse as f64)).into()
            }),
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
    use super::{format_bytes, memory_points, traffic_points};
    use crate::features::core_stats::traffic::{Memory, Traffic};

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
}
