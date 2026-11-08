//! The live log of the core, read over the WebSocket interface of mihomo.
//!
//! The core pushes its log lines over `GET /logs`; the client is in
//! [`ws`]. This module knows what a line looks like and keeps the ones that
//! arrived.

pub mod sha1;
pub mod ws;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{Global, Task};
use serde::Deserialize;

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
    /// The line as the page shows it.
    pub fn text(&self) -> String {
        match &self.time {
            Some(time) => format!("{time} [{}] {}", self.level, self.message),
            None => format!("[{}] {}", self.level, self.message),
        }
    }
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
                time: structured.time,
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
    }

    /// Empties the lines.
    pub fn clear(&mut self) {
        self.lines.clear();
    }
}

/// What the thread that reads the log reports.
pub enum Event {
    /// The core answered the handshake.
    Connected,
    /// A line arrived.
    Line(CoreLogLine),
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
    use super::{parse_line, CoreLogLine, CoreLogState, MAX_LINES};

    #[test]
    fn reads_the_structured_shape() {
        let line = parse_line(
            r#"{"time":"00:51:24","level":"info","message":"Start initial configuration","fields":[]}"#,
        );
        assert_eq!(line.time.as_deref(), Some("00:51:24"));
        assert_eq!(line.level, "info");
        assert_eq!(line.message, "Start initial configuration");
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
    fn the_line_is_shown_with_its_time() {
        let line = CoreLogLine {
            time: Some("00:51:24".to_string()),
            level: "info".to_string(),
            message: "hello".to_string(),
        };
        assert_eq!(line.text(), "00:51:24 [info] hello");

        let line = CoreLogLine {
            time: None,
            level: "error".to_string(),
            message: "boom".to_string(),
        };
        assert_eq!(line.text(), "[error] boom");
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
}
