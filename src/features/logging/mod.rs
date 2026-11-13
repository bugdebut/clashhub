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
use std::sync::{Mutex, OnceLock};

use gpui_kit::App;

use crate::features::application_config::ApplicationSettings;
use crate::features::core_manager;

pub use rotation::RotationPolicy;

/// The name of the program's log, without the extension.
pub const APP_LOG_NAME: &str = "yanet-clash";

/// How many bytes of a log file are read.
pub const TAIL_BYTES: u64 = 128 * 1024;

/// How many lines of a log file are shown.
pub const TAIL_LINES: usize = 200;

/// A log file and the files that were rotated away.
#[derive(Clone, Debug, Default)]
pub struct LogFile {
    /// Where the file that is written to is.
    pub path: Option<PathBuf>,
    /// How big the file is.
    pub size: u64,
    /// The lines at the end of the file.
    pub lines: Vec<String>,
    /// The files that were rotated away, newest first.
    pub rotated: Vec<(String, u64)>,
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
    let (size, lines) = match path.as_ref() {
        Some(path) => read_tail(path),
        None => (0, Vec::new()),
    };
    let rotated = rotated_files(base)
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
    LogFile {
        path,
        size,
        lines,
        rotated,
    }
}

/// Reads the size of the file and the lines at its end.
pub fn read_tail(path: &std::path::Path) -> (u64, Vec<String>) {
    use std::io::Seek;
    let Ok(metadata) = std::fs::metadata(path) else {
        return (0, Vec::new());
    };
    let size = metadata.len();
    let Ok(mut file) = std::fs::File::open(path) else {
        return (size, Vec::new());
    };
    let start = size.saturating_sub(TAIL_BYTES);
    if start > 0 && file.seek(std::io::SeekFrom::Start(start)).is_err() {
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
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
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
        let now = datetime::now();
        let line = format!(
            "{} {:<5} [{}] {}",
            now.timestamp_with_millis(),
            record.level(),
            record.target(),
            record.args()
        );
        write_to(&APP_WRITER, &line);
    }

    fn flush(&self) {}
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

/// The rules the log files are rotated by right now.
///
/// The writers hold the rules that are used. They are the rules of the
/// settings, unless the log could not be opened at all.
pub fn current_policy(cx: &App) -> RotationPolicy {
    for writer in [&APP_WRITER, &CORE_WRITER] {
        let Some(writer) = writer.get() else {
            continue;
        };
        let guard = match writer.lock() {
            Ok(guard) => guard,
            Err(error) => error.into_inner(),
        };
        if let Some(writer) = guard.as_ref() {
            return writer.policy();
        }
    }
    policy_from_settings(cx)
}

/// The files of the log of `base` that were rotated away, newest first.
pub fn rotated_files(base: &str) -> Vec<PathBuf> {
    let writer = if base == APP_LOG_NAME {
        &APP_WRITER
    } else {
        &CORE_WRITER
    };
    let Some(writer) = writer.get() else {
        return Vec::new();
    };
    let guard = match writer.lock() {
        Ok(guard) => guard,
        Err(error) => error.into_inner(),
    };
    match guard.as_ref() {
        Some(writer) => writer.rotated_files(),
        None => Vec::new(),
    }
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

#[cfg(test)]
mod tests {
    use super::parse_line;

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
    fn a_message_with_brackets_in_it_is_not_cut_short() {
        let row = parse_line("2026-11-07 00:07:25 ERROR [core] failed to read [abc] here");
        assert_eq!(row.scope, "core");
        assert_eq!(row.message, "failed to read [abc] here");
    }
}
