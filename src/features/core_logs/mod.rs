//! The live log of the core, read over the WebSocket interface of mihomo.
//!
//! The core pushes its log lines over `GET /logs`; the client is in
//! [`crate::features::core_ws::ws`]. This module knows what a line looks like
//! and keeps the ones that arrived.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{Global, Task};
use serde::Deserialize;

use crate::features::core_ws::ws;

/// The path of the log interface of the core, with the structured format.
///
/// The structured format carries the time of the line, which a log without it
/// is hard to read.
pub const LOGS_PATH: &str = "/logs?format=structured";

/// How many lines are kept.
///
/// The core can push a lot while it is busy; the older lines are dropped so
/// the page does not grow without end.
pub const MAX_LINES: usize = 1000;

/// How long the reader waits before it connects to the core again.
///
/// The core drops the connection when it reloads its configuration, which the
/// program does whenever a subscription changes.
const RETRY_DELAY: Duration = Duration::from_secs(2);

/// One line of the log of the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreLogLine {
    /// The time of the line, when the core sent one.
    pub time: Option<String>,
    /// The level of the line: `info`, `warning`, `error` or `debug`.
    pub level: String,
    /// The text of the line.
    pub message: String,
}

impl CoreLogLine {
    /// Whether two lines say the same thing.
    ///
    /// The file of the core and the stream of the core say the same line in
    /// two ways, so this is how a line of the file is recognised in the
    /// stream.
    pub fn same_as(&self, other: &CoreLogLine) -> bool {
        clock_of(self.time.as_deref().unwrap_or_default())
            == clock_of(other.time.as_deref().unwrap_or_default())
            && self.level == other.level
            && self.message == other.message
    }
}

/// Reads a line of the log file of the core.
///
/// The core writes its log in the `key=value` form, e.g.
/// `time="2026-11-09T13:40:54.893579000+08:00" level=info msg="Start initial provider"`.
/// The line is read into the same shape the stream delivers, so the two can
/// be put together.
pub fn parse_file_line(line: &str) -> Option<CoreLogLine> {
    let time = value_of(line, "time")?;
    let level = value_of(line, "level")?;
    let message = value_of(line, "msg")?;
    Some(CoreLogLine {
        time: stamp_of(&time),
        level,
        message,
    })
}

/// The value of a key in a `key=value` line.
///
/// The value is either quoted (`key="value"`) or a bare word (`key=value`).
fn value_of(line: &str, key: &str) -> Option<String> {
    let start = find_key(line, key)? + key.len() + 1;
    let rest = &line[start..];
    let Some(stripped) = rest.strip_prefix('"') else {
        let end = rest.find(' ').unwrap_or(rest.len());
        return Some(rest[..end].to_string());
    };
    let mut value = String::new();
    let mut escaped = false;
    for character in stripped.chars() {
        if escaped {
            value.push(character);
            escaped = false;
            continue;
        }
        match character {
            '\\' => escaped = true,
            '"' => return Some(value),
            _ => value.push(character),
        }
    }
    None
}

/// Where a key of a `key=value` line starts.
///
/// A key counts only when it stands on its own, so a message that mentions
/// `level=` does not pass for the level.
fn find_key(line: &str, key: &str) -> Option<usize> {
    let needle = format!("{key}=");
    let mut from = 0;
    while let Some(at) = line[from..].find(&needle) {
        let at = from + at;
        if at == 0 || line.as_bytes()[at - 1] == b' ' {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

/// The date and the time of a line, as `YYYY-MM-DD HH:MM:SS`.
///
/// The core writes the whole time in its log file, but only the time of day in
/// the stream. A line of the stream is from now, so it gets the date of today.
/// Both kinds of lines therefore say the same thing, and the order of the
/// strings is the order of the times.
fn stamp_of(time: &str) -> Option<String> {
    let clock = clock_of(time)?;
    let date = match time.split_once('T') {
        // The core wrote the whole time: its own day is used.
        Some((date, _)) => date.to_string(),
        // Only the time of day: the line is from now.
        None => crate::features::logging::datetime::now().date_text(),
    };
    Some(format!("{date} {clock}"))
}

/// The time of day of a timestamp: `13:40:54`.
///
/// The timestamp is either the whole time of the core
/// (`2026-11-09T13:40:54.893579000+08:00`) or only the time of day
/// (`13:40:54`).
fn clock_of(timestamp: &str) -> Option<String> {
    let time = match timestamp.split_once('T') {
        Some((_, time)) => time,
        None => timestamp,
    };
    if time.len() < 8 {
        return None;
    }
    Some(time.chars().take(8).collect())
}

/// The lines of the log file of the core, oldest first.
///
/// The core does not send its log to a new subscriber, so the file is the
/// only place the lines that came before the connection are.
pub fn history() -> Vec<CoreLogLine> {
    let file =
        crate::features::logging::read_log_file(crate::features::core_manager::CORE_LOG_NAME);
    file.lines
        .iter()
        .filter_map(|line| parse_file_line(line))
        .collect()
}

/// The shape of the structured format of the core.
#[derive(Deserialize)]
struct StructuredLine {
    time: Option<String>,
    level: Option<String>,
    message: Option<String>,
}

/// The shape of the standard format of the core.
#[derive(Deserialize)]
struct StandardLine {
    #[serde(rename = "type")]
    kind: Option<String>,
    payload: Option<String>,
}

/// Reads a line the core pushed.
///
/// Both shapes the core uses are understood: the structured one, which has the
/// time of the line, and the standard one. A line that is neither is turned
/// into a plain message, so nothing that arrives is lost.
pub fn parse_line(text: &str) -> CoreLogLine {
    if let Ok(structured) = serde_json::from_str::<StructuredLine>(text) {
        if let Some(message) = structured.message {
            return CoreLogLine {
                time: structured.time.as_deref().and_then(stamp_of),
                level: structured.level.unwrap_or_else(|| "info".to_string()),
                message,
            };
        }
    }
    if let Ok(standard) = serde_json::from_str::<StandardLine>(text) {
        if let Some(payload) = standard.payload {
            return CoreLogLine {
                time: None,
                level: standard.kind.unwrap_or_else(|| "info".to_string()),
                message: payload,
            };
        }
    }
    CoreLogLine {
        time: None,
        level: "info".to_string(),
        message: text.trim().to_string(),
    }
}

/// The state of the log of the core.
#[derive(Clone, Debug, Default)]
pub struct CoreLogState {
    /// The lines that arrived, oldest first.
    pub lines: Vec<CoreLogLine>,
    /// Whether the collection is paused. The connection stays open while it is.
    pub paused: bool,
    /// Whether the core is connected.
    pub running: bool,
    /// Why the connection is not there.
    pub error: Option<String>,
    /// Counts the changes of the lines, so a page can tell whether it has to
    /// turn them into rows again.
    pub version: u64,
}

impl CoreLogState {
    /// Adds a line, unless the collection is paused.
    ///
    /// The oldest lines are dropped when there are too many.
    pub fn push(&mut self, line: CoreLogLine) {
        if self.paused {
            return;
        }
        self.lines.push(line);
        if self.lines.len() > MAX_LINES {
            let extra = self.lines.len() - MAX_LINES;
            self.lines.drain(..extra);
        }
        self.version += 1;
    }

    /// Puts the lines of the log file in place of the ones that are there.
    ///
    /// The file of the core has every line the stream delivered, so it is the
    /// truth. The lines that came after the file was read are newer than it
    /// and are kept.
    pub fn merge_history(&mut self, history: Vec<CoreLogLine>) {
        let live = std::mem::take(&mut self.lines);
        let mut merged = history;
        for line in live {
            if !merged.iter().any(|old| old.same_as(&line)) {
                merged.push(line);
            }
        }
        if merged.len() > MAX_LINES {
            let extra = merged.len() - MAX_LINES;
            merged.drain(..extra);
        }
        self.lines = merged;
        self.version += 1;
    }

    /// Empties the lines.
    pub fn clear(&mut self) {
        self.lines.clear();
        self.version += 1;
    }
}

/// What the thread that reads the log reports.
pub enum Event {
    /// The core answered the handshake.
    Connected,
    /// A line arrived.
    Line(CoreLogLine),
    /// The lines of the log file of the core, so the ones that came before the
    /// connection are there too.
    History(Vec<CoreLogLine>),
    /// The connection is gone.
    Error(String),
}

/// The reader of the log of the core, shared by the whole program.
///
/// The main window can be closed and opened again, and every window has an
/// application state of its own. The log of the core belongs to the program
/// and not to a window: the newest window takes the reader over from the one
/// before, so there is only ever one connection to the core, and the lines
/// stay where they are while no window is open.
#[derive(Default)]
pub struct CoreLogReader {
    /// The lines that arrived and the state of the connection.
    pub state: CoreLogState,
    /// The task that reads the log.
    ///
    /// Replacing it cancels the task before it.
    pub task: Option<Task<()>>,
    /// Asks the thread that reads the log to stop.
    pub stop: Option<Arc<AtomicBool>>,
}

impl Global for CoreLogReader {}

impl CoreLogReader {
    /// Starts reading the log of the core.
    ///
    /// The reader of the window before is stopped first, so the core is only
    /// asked once. The thread that reads it blocks on the core, so it is told
    /// to stop rather than waited for.
    ///
    /// The returned receiver carries what the core sends.
    pub fn start(&mut self, config_path: PathBuf) -> Receiver<Event> {
        self.stop_reader();

        let (sender, receiver) = channel::<Event>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);

        std::thread::spawn(move || {
            let controller = match crate::features::mihomo_controller::read_controller(&config_path)
            {
                Ok(controller) => controller,
                Err(reason) => {
                    let _ = sender.send(Event::Error(reason));
                    return;
                }
            };
            // The core drops the connection when it reloads its configuration,
            // so the reader connects again and again until it is told to stop.
            loop {
                if stop_for_thread.load(Ordering::Relaxed) {
                    return;
                }
                let mut socket = match ws::connect(&controller, LOGS_PATH) {
                    Ok(socket) => socket,
                    Err(reason) => {
                        let _ = sender.send(Event::Error(reason));
                        if wait_before_retry(&stop_for_thread) {
                            return;
                        }
                        continue;
                    }
                };
                if sender.send(Event::Connected).is_err() {
                    return;
                }
                // The core does not send its log to a new subscriber, so the
                // lines that came before the connection are taken from the log
                // file of the core.
                let history = history();
                if !history.is_empty() && sender.send(Event::History(history)).is_err() {
                    return;
                }
                loop {
                    if stop_for_thread.load(Ordering::Relaxed) {
                        return;
                    }
                    match socket.next_message() {
                        Ok(ws::Message::Text(text)) => {
                            if sender.send(Event::Line(parse_line(&text))).is_err() {
                                return;
                            }
                        }
                        Ok(ws::Message::Pending) => continue,
                        Ok(ws::Message::Closed) => {
                            let _ = sender.send(Event::Error("内核关闭了日志连接".to_string()));
                            break;
                        }
                        Err(reason) => {
                            let _ = sender.send(Event::Error(reason));
                            break;
                        }
                    }
                }
                if wait_before_retry(&stop_for_thread) {
                    return;
                }
            }
        });

        self.stop = Some(stop);
        receiver
    }

    /// Asks the thread that reads the log to stop.
    pub fn stop_reader(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

/// Waits a little before the reader connects again.
///
/// Returns whether the reader was told to stop while it waited.
fn wait_before_retry(stop: &AtomicBool) -> bool {
    for _ in 0..RETRY_DELAY.as_millis() / 100 {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    stop.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::{parse_file_line, parse_line, CoreLogLine, CoreLogState, MAX_LINES};

    #[test]
    fn reads_the_structured_shape() {
        let line = parse_line(
            r#"{"time":"00:51:24","level":"info","message":"Start initial configuration","fields":[]}"#,
        );
        // The core only says the time of day in the stream; the line is from
        // now, so it gets the date of today.
        let today = crate::features::logging::datetime::now().date_text();
        assert_eq!(
            line.time.as_deref(),
            Some(format!("{today} 00:51:24").as_str())
        );
        assert_eq!(line.level, "info");
        assert_eq!(line.message, "Start initial configuration");
    }

    #[test]
    fn a_line_of_the_log_file_keeps_the_day_the_core_wrote() {
        let line = parse_file_line(
            r#"time="2026-11-09T13:40:54.893579000+08:00" level=info msg="Start initial provider""#,
        )
        .expect("the line is read");
        assert_eq!(line.time.as_deref(), Some("2026-11-09 13:40:54"));
    }

    #[test]
    fn a_line_of_the_file_and_a_line_of_the_stream_are_the_same_line() {
        let file = CoreLogLine {
            time: Some("2026-11-09 13:40:54".to_string()),
            level: "info".to_string(),
            message: "Start initial provider".to_string(),
        };
        let stream = CoreLogLine {
            time: Some("2026-11-14 13:40:54".to_string()),
            level: "info".to_string(),
            message: "Start initial provider".to_string(),
        };
        assert!(file.same_as(&stream));
    }

    #[test]
    fn reads_the_standard_shape() {
        let line = parse_line(r#"{"type":"warning","payload":"Mihomo shutting down"}"#);
        assert_eq!(line.time, None);
        assert_eq!(line.level, "warning");
        assert_eq!(line.message, "Mihomo shutting down");
    }

    #[test]
    fn a_line_that_is_not_json_is_kept_as_it_is() {
        let line = parse_line("  something happened  ");
        assert_eq!(line.level, "info");
        assert_eq!(line.message, "something happened");
    }

    #[test]
    fn a_line_without_a_level_is_an_info_line() {
        let line = parse_line(r#"{"message":"hello"}"#);
        assert_eq!(line.level, "info");
        assert_eq!(line.message, "hello");
    }

    #[test]
    fn a_paused_state_keeps_no_lines() {
        let mut state = CoreLogState {
            paused: true,
            ..CoreLogState::default()
        };
        state.push(CoreLogLine {
            time: None,
            level: "info".to_string(),
            message: "hello".to_string(),
        });
        assert!(state.lines.is_empty());
    }

    #[test]
    fn the_oldest_lines_are_dropped_when_there_are_too_many() {
        let mut state = CoreLogState::default();
        for number in 0..MAX_LINES + 10 {
            state.push(CoreLogLine {
                time: None,
                level: "info".to_string(),
                message: number.to_string(),
            });
        }
        assert_eq!(state.lines.len(), MAX_LINES);
        assert_eq!(state.lines.first().unwrap().message, "10");
        assert_eq!(
            state.lines.last().unwrap().message,
            (MAX_LINES + 9).to_string()
        );
    }

    fn file_line(time: &str, level: &str, message: &str) -> String {
        format!("time=\"{time}\" level={level} msg=\"{message}\"")
    }

    #[test]
    fn a_line_of_the_log_file_is_read_into_the_same_shape() {
        let line = parse_file_line(&file_line(
            "2026-11-09T13:40:54.893579000+08:00",
            "info",
            "Start initial provider",
        ))
        .unwrap();
        // The day the core wrote is kept, so the lines sort by the time.
        assert_eq!(line.time.as_deref(), Some("2026-11-09 13:40:54"));
        assert_eq!(line.level, "info");
        assert_eq!(line.message, "Start initial provider");
    }

    #[test]
    fn a_message_with_quotes_in_it_is_read_as_it_is() {
        let line = parse_file_line(
            "time=\"2026-11-09T13:40:54.000000000+08:00\" level=warning msg=\"say \\\"hi\\\" now\"",
        )
        .unwrap();
        assert_eq!(line.message, "say \"hi\" now");
    }

    #[test]
    fn a_key_inside_a_message_does_not_pass_for_the_key() {
        let line = parse_file_line(
            "time=\"2026-11-09T13:40:54.000000000+08:00\" level=info msg=\"the level=debug of it\"",
        )
        .unwrap();
        assert_eq!(line.level, "info");
        assert_eq!(line.message, "the level=debug of it");
    }

    #[test]
    fn a_line_that_is_not_in_the_form_of_the_core_is_not_read() {
        assert!(parse_file_line("just some text").is_none());
    }

    #[test]
    fn the_history_replaces_the_lines_and_keeps_the_ones_that_are_newer() {
        let mut state = CoreLogState::default();
        state.push(CoreLogLine {
            time: Some("13:40:54".to_string()),
            level: "info".to_string(),
            message: "Start initial provider".to_string(),
        });
        state.push(CoreLogLine {
            time: Some("13:40:55".to_string()),
            level: "info".to_string(),
            message: "Newest".to_string(),
        });

        // The file holds the first line and one that is older.
        let history = vec![
            CoreLogLine {
                time: Some("13:40:50".to_string()),
                level: "info".to_string(),
                message: "Older".to_string(),
            },
            CoreLogLine {
                time: Some("13:40:54".to_string()),
                level: "info".to_string(),
                message: "Start initial provider".to_string(),
            },
        ];
        state.merge_history(history);

        let messages: Vec<&str> = state
            .lines
            .iter()
            .map(|line| line.message.as_str())
            .collect();
        assert_eq!(messages, vec!["Older", "Start initial provider", "Newest"]);
    }

    #[test]
    fn the_history_does_not_put_the_same_line_in_twice() {
        let mut state = CoreLogState::default();
        state.push(CoreLogLine {
            time: Some("13:40:54".to_string()),
            level: "info".to_string(),
            message: "Same".to_string(),
        });
        let history = vec![CoreLogLine {
            time: Some("13:40:54".to_string()),
            level: "info".to_string(),
            message: "Same".to_string(),
        }];
        state.merge_history(history);
        assert_eq!(state.lines.len(), 1);
    }
    /// Every change of the lines raises the version ✓, so a page knows when
    /// it has to turn them into rows again ✓.
    #[test]
    fn every_change_of_the_lines_raises_the_version() {
        let line = |message: &str| CoreLogLine {
            time: None,
            level: "info".to_string(),
            message: message.to_string(),
        };
        let mut state = CoreLogState::default();
        let first = state.version;
        state.push(line("a"));
        assert!(state.version > first, "a line was added");
        let after_one = state.version;
        state.push(line("b"));
        assert!(state.version > after_one, "another line was added");
        let after_two = state.version;
        state.merge_history(vec![line("c")]);
        assert!(state.version > after_two, "the history was merged");
        let after_history = state.version;
        state.clear();
        assert!(state.version > after_history, "the lines were emptied");
        // A line that is not taken (the collection is paused) changes
        // nothing ✓.
        state.paused = true;
        let paused = state.version;
        state.push(line("d"));
        assert_eq!(state.version, paused);
    }
}
