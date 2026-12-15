//! The log of the program and of the core.
//!
//! Two files are written:
//!
//! - the program's own log, with what the program does and what goes wrong;
//! - the core's log, with the output of mihomo.
//!
//! Both are rotated by the same rules, so neither of them grows without end.
//! The rules are read from the program configuration and can be changed while
//! the program runs.

pub mod datetime;
pub mod rotation;
pub mod writer;

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{ChildStderr, ChildStdout};
use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::App;

use crate::features::application_config::ApplicationSettings;
use crate::features::core_manager;

pub use rotation::RotationPolicy;

/// The name of the program's log, without the extension.
pub const APP_LOG_NAME: &str = "clashhub";

/// How many bytes of a log file are read.
pub const TAIL_BYTES: u64 = 128 * 1024;

/// How many lines of a log file are shown.
pub const TAIL_LINES: usize = 200;

/// The lines at the end of a log file.
#[derive(Clone, Debug, Default)]
pub struct LogFile {
    /// The lines at the end of the file.
    pub lines: Vec<String>,
}

/// One line of a log, split into the parts a table shows.
///
/// The program's own log writes a line as
/// `2026-11-07 00:07:25 ERROR [subscription] the message`, so the parts are
/// taken out of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogRow {
    /// When the line was written.
    pub time: String,
    /// The level of the line: `INFO`, `ERROR` and so on.
    pub level: String,
    /// The part of the program the line is about.
    pub scope: String,
    /// The text of the line.
    pub message: String,
}

impl LogRow {
    /// The row of a line of the log of the core.
    ///
    /// The core writes its time on its own, so the line is taken as it is.
    pub fn of_core_line(line: &crate::features::core_logs::CoreLogLine) -> Self {
        Self {
            time: line.time.clone().unwrap_or_default(),
            level: line.level.clone(),
            scope: "core".to_string(),
            message: line.message.clone(),
        }
    }
}

/// Reads a line of the program's own log.
///
/// A line that is not in the shape the program writes is taken as it is, so
/// nothing is lost.
pub fn parse_line(line: &str) -> LogRow {
    // The line is written as `2026-11-07 00:07:25 INFO  [scope] message`:
    // the time is two words, the level one, and the rest is the scope in
    // brackets and the message. The parts are taken by their place, so a
    // message with spaces in it stays whole.
    let mut parts = line.splitn(4, ' ');
    let date = parts.next().unwrap_or_default().trim();
    let clock = parts.next().unwrap_or_default().trim();
    let level = parts.next().unwrap_or_default().trim();
    let rest = parts.next().unwrap_or_default().trim_start();
    let time = if clock.is_empty() {
        date.to_string()
    } else {
        format!("{date} {clock}")
    };
    // The scope is written in brackets: `[subscription] the message`.
    let (scope, message) = match rest.strip_prefix('[') {
        Some(rest) => match rest.split_once(']') {
            Some((scope, message)) => (scope.to_string(), message.trim_start().to_string()),
            None => (String::new(), rest.to_string()),
        },
        None => (String::new(), rest.to_string()),
    };
    LogRow {
        time,
        level: level.to_string(),
        scope,
        message,
    }
}

/// Reads the log of `base` from the log directory.
pub fn read_log_file(base: &str) -> LogFile {
    let directory = log_directory().ok();
    let path = directory
        .as_ref()
        .map(|directory| directory.join(format!("{base}.log")));
    let lines = match path.as_ref() {
        Some(path) => read_tail(path),
        None => Vec::new(),
    };
    LogFile { lines }
}

/// Reads the lines at the end of the file.
pub fn read_tail(path: &std::path::Path) -> Vec<String> {
    use std::io::Seek;
    let Ok(metadata) = std::fs::metadata(path) else {
        return Vec::new();
    };
    let size = metadata.len();
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let start = size.saturating_sub(TAIL_BYTES);
    if start > 0 && file.seek(std::io::SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut buffer = Vec::new();
    if file.read_to_end(&mut buffer).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buffer);
    let all: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    all.into_iter().rev().take(TAIL_LINES).rev().collect()
}

/// The writer of the program's log.
static APP_WRITER: OnceLock<Mutex<Option<writer::LogWriter>>> = OnceLock::new();

/// The writer of the core's log.
static CORE_WRITER: OnceLock<Mutex<Option<writer::LogWriter>>> = OnceLock::new();

/// The directory the log files live in.
pub fn log_directory() -> Result<PathBuf, String> {
    core_manager::log_dir().map_err(|error| error.to_string())
}

/// The logger of the program.
///
/// The program writes its log with the standard `log` facade; this is the
/// logger behind it. The lines go into the program's log file, so the page and
/// the tools that read the file keep working. The shape of a line is written
/// here and nowhere else, so the page can rely on it.
struct Logger;

impl log::Log for Logger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let message = record.args().to_string();
        if is_framework_noise(&message) {
            return;
        }
        let line = format_line(&record.level().to_string(), record.target(), &message);
        write_to(&APP_WRITER, &line);
    }

    fn flush(&self) {}
}

/// The one line of the program's log, in the shape the log page reads.
fn format_line(level: &str, scope: &str, message: &str) -> String {
    let now = datetime::now();
    format!(
        "{} {:<5} [{}] {}",
        now.timestamp_with_millis(),
        level,
        scope,
        message
    )
}

/// Where a line the main-window process writes goes.
type LineSender = Arc<dyn Fn(&str, &str, &str) + Send + Sync>;

/// The logger of the main-window process: the lines go over its pipe to the
/// host, which owns the log file and its rotation.
struct BridgeLogger {
    send: LineSender,
}

impl log::Log for BridgeLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let message = record.args().to_string();
        if is_framework_noise(&message) {
            return;
        }
        let level = record.level().to_string();
        (self.send)(&level, record.target(), &message);
    }

    fn flush(&self) {}
}

/// Sets the log up for the main-window process.
///
/// This process does not open the log files: the host is the only writer, so
/// the rotation stays one process's business. Every line is handed to `send`
/// and travels over the pipe.
pub fn init_window(cx: &App, send: impl Fn(&str, &str, &str) + Send + Sync + 'static) {
    let logger = BridgeLogger {
        send: Arc::new(send),
    };
    if log::set_boxed_logger(Box::new(logger)).is_err() {
        eprintln!("日志的 logger 装不上去，主窗口进程不转发日志。");
    }
    log::set_max_level(log::LevelFilter::Info);
    info(
        "window",
        &format!("主窗口进程启动（版本 {}）", env!("CARGO_PKG_VERSION")),
    );
    if let Some(error) = ApplicationSettings::persistence_error(cx) {
        warn("config", &format!("程序配置有问题：{error}"));
    }
}

/// Writes a line the main-window process sent over the pipe into the
/// program's log.
pub fn write_from_window(level: &str, scope: &str, message: &str) {
    if is_framework_noise(message) {
        return;
    }
    let line = format_line(level, scope, message);
    write_to(&APP_WRITER, &line);
}

/// Sets the log up: the files are opened and the program starts writing.
pub fn init(cx: &mut App) {
    let policy = policy_from_settings(cx);
    let directory = match log_directory() {
        Ok(directory) => directory,
        Err(error) => {
            eprintln!("无法确定日志目录，程序不写日志：{error}");
            return;
        }
    };
    match writer::LogWriter::open(&directory, APP_LOG_NAME, policy) {
        Ok(writer) => {
            let _ = APP_WRITER.set(Mutex::new(Some(writer)));
        }
        Err(error) => eprintln!("{error}"),
    }
    match writer::LogWriter::open(&directory, core_manager::CORE_LOG_NAME, policy) {
        Ok(writer) => {
            let _ = CORE_WRITER.set(Mutex::new(Some(writer)));
        }
        Err(error) => eprintln!("{error}"),
    }
    // The standard logger is put in place, so the program writes its log
    // through it.
    if log::set_boxed_logger(Box::new(Logger)).is_err() {
        eprintln!("日志的 logger 装不上去，程序不写日志。");
    }
    log::set_max_level(log::LevelFilter::Info);
    info(
        "app",
        &format!("程序启动（版本 {}）", env!("CARGO_PKG_VERSION")),
    );
    if let Some(error) = ApplicationSettings::persistence_error(cx) {
        warn("config", &format!("程序配置有问题：{error}"));
    }
}

/// Opens the log of the core ✓, so the output of the core can be written into
/// it ✓.
///
/// The service that runs the core as root ✓ uses this ✓: it has no program
/// around it ✓, so it opens the log itself ✓. The directory is handed to it ✓
/// because the home directory of root ✗ is not the one of the user ✓.
#[cfg_attr(not(unix), allow(dead_code))]
pub fn init_core_writer(data_dir: &std::path::Path) {
    let directory = data_dir.join("logs");
    match writer::LogWriter::open(&directory, core_manager::CORE_LOG_NAME, Default::default()) {
        Ok(writer) => {
            let _ = CORE_WRITER.set(Mutex::new(Some(writer)));
        }
        Err(error) => eprintln!("{error}"),
    }
}

/// Writes what the program does into the program's log.
///
/// The scope is the part of the program the line is about; it is the target of
/// the line in the log.
pub fn info(scope: &'static str, message: &str) {
    log::info!(target: scope, "{message}");
}

/// Writes what may go wrong into the program's log.
pub fn warn(scope: &'static str, message: &str) {
    log::warn!(target: scope, "{message}");
}

/// Writes what went wrong into the program's log.
pub fn error(scope: &'static str, message: &str) {
    log::error!(target: scope, "{message}");
}

/// The rotation rules that are set now.
pub fn policy_from_settings(cx: &App) -> RotationPolicy {
    RotationPolicy {
        enabled: ApplicationSettings::log_rotation(cx),
        by_date: ApplicationSettings::log_rotation_by_date(cx),
        by_size: ApplicationSettings::log_rotation_by_size(cx),
        max_size: ApplicationSettings::log_rotation_max_size_mb(cx) * 1024 * 1024,
        max_files: ApplicationSettings::log_rotation_max_files(cx) as usize,
    }
}

/// Applies the rotation rules that are set now.
///
/// The rules are used the next time a line is written, so a change takes
/// effect without restarting the program.
pub fn apply_policy(cx: &App) {
    let policy = policy_from_settings(cx);
    for writer in [&APP_WRITER, &CORE_WRITER] {
        let Some(writer) = writer.get() else {
            continue;
        };
        let mut guard = match writer.lock() {
            Ok(guard) => guard,
            Err(error) => error.into_inner(),
        };
        if let Some(writer) = guard.as_mut() {
            writer.set_policy(policy);
        }
    }
}

/// Writes a line into the core's log.
fn write_core(line: &str) {
    write_to(&CORE_WRITER, line);
}

/// Writes a line into one of the two logs.
fn write_to(writer: &OnceLock<Mutex<Option<writer::LogWriter>>>, line: &str) {
    let Some(writer) = writer.get() else {
        return;
    };
    let mut guard = match writer.lock() {
        Ok(guard) => guard,
        Err(error) => error.into_inner(),
    };
    let Some(writer) = guard.as_mut() else {
        return;
    };
    writer.write_line(line);
    if let Some(error) = writer.error() {
        eprintln!("{error}（{}）", writer.path().display());
    }
}

/// Writes the output of the core into the core's log.
///
/// The output comes through a pipe, so the program writes it into the log
/// itself. That way the log is rotated like the program's own log, even while
/// the core runs.
pub fn attach_core_output(stdout: Option<ChildStdout>, stderr: Option<ChildStderr>) {
    if let Some(stdout) = stdout {
        spawn_pump(stdout, false);
    }
    if let Some(stderr) = stderr {
        spawn_pump(stderr, true);
    }
}

/// Reads a stream of the core and writes it into the core's log.
fn spawn_pump<R: Read + Send + 'static>(reader: R, is_error: bool) {
    std::thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines() {
            let Ok(line) = line else {
                break;
            };
            let line = line.trim_end();
            if line.is_empty() {
                continue;
            }
            if is_error {
                write_core(&format!("[错误] {line}"));
            } else {
                write_core(line);
            }
        }
    });
}

/// Writes a line into the core's log, from the program itself.
pub fn core_line(message: &str) {
    write_core(message);
}

/// Whether a line is one of the messages the framework writes when the system
/// still sends events to a window that has been destroyed.
///
/// GPUI asks a window that is already gone for its placement, gets activation
/// events for windows it no longer has, and reads the cursor when it may not:
/// none of it says anything about the program, so it is left out of the log.
/// The codes are the ones Windows reports, so this holds in every language.
fn is_framework_noise(message: &str) -> bool {
    // ERROR_INVALID_WINDOW_HANDLE and CO_E_OBJNOTCONNECTED.
    message.contains("0x80070578")
        || message.contains("0x80040102")
        || message.contains("handling active status change for window")
        || message.contains("unable to get cursor position")
}

#[cfg(test)]
mod tests {
    use super::{format_line, is_framework_noise, parse_line};

    #[test]
    fn the_noise_of_a_window_that_is_gone_is_left_out() {
        // What the framework writes when the system still sends events to a
        // window that has been destroyed.
        assert!(is_framework_noise("无效的窗口句柄。 (0x80070578)"));
        assert!(is_framework_noise(
            "failed to get window placement: 无效的窗口句柄。 (0x80070578)"
        ));
        assert!(is_framework_noise("无效的窗口句柄 (0x80040102)"));
        assert!(is_framework_noise(
            "handling active status change for window WindowId(2v1): window not found"
        ));
        assert!(is_framework_noise(
            "unable to get cursor position: 拒绝访问。 (0x80070005)"
        ));
        // The same handle on a system that writes its errors in English.
        assert!(is_framework_noise("Invalid window handle. (0x80070578)"));
    }

    #[test]
    fn what_the_program_writes_is_kept() {
        assert!(!is_framework_noise("内核已启动（PID 33500）"));
        assert!(!is_framework_noise("订阅已更新：名字"));
        assert!(!is_framework_noise("Invalid window handle"));
    }

    #[test]
    fn a_line_of_the_program_is_split_into_its_parts() {
        let row = parse_line("2026-11-07 00:07:25 ERROR [subscription] 订阅已更新");
        assert_eq!(row.time, "2026-11-07 00:07:25");
        assert_eq!(row.level, "ERROR");
        assert_eq!(row.scope, "subscription");
        assert_eq!(row.message, "订阅已更新");
    }

    #[test]
    fn a_line_with_a_scope_is_split_into_its_parts() {
        let row = parse_line("2026-11-07 00:07:25 ERROR [subscription] 订阅已更新");
        assert_eq!(row.time, "2026-11-07 00:07:25");
        assert_eq!(row.level, "ERROR");
        assert_eq!(row.scope, "subscription");
        assert_eq!(row.message, "订阅已更新");
    }

    #[test]
    fn a_line_that_is_not_in_the_shape_of_the_program_is_kept() {
        let row = parse_line("something happened");
        assert_eq!(row.time, "something happened");
        assert_eq!(row.level, "");
        assert_eq!(row.message, "");
    }

    #[test]
    fn a_line_from_the_window_process_has_the_same_shape() {
        let row = parse_line(&format_line("WARN", "window", "主窗口进程退出"));
        assert_eq!(row.level, "WARN");
        assert_eq!(row.scope, "window");
        assert_eq!(row.message, "主窗口进程退出");
    }

    #[test]
    fn a_message_with_brackets_in_it_is_not_cut_short() {
        let row = parse_line("2026-11-07 00:07:25 ERROR [core] failed to read [abc] here");
        assert_eq!(row.scope, "core");
        assert_eq!(row.message, "failed to read [abc] here");
    }
}
