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

/// The writer of the program's log.
static APP_WRITER: OnceLock<Mutex<Option<writer::LogWriter>>> = OnceLock::new();

/// The writer of the core's log.
static CORE_WRITER: OnceLock<Mutex<Option<writer::LogWriter>>> = OnceLock::new();

/// The directory the log files live in.
pub fn log_directory() -> Result<PathBuf, String> {
    core_manager::log_dir().map_err(|error| error.to_string())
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
    info(
        "app",
        &format!("程序启动（版本 {}）", env!("CARGO_PKG_VERSION")),
    );
    if let Some(error) = ApplicationSettings::persistence_error(cx) {
        warn("config", &format!("程序配置有问题：{error}"));
    }
}

/// Writes what the program does into the program's log.
pub fn info(scope: &str, message: &str) {
    write("INFO", scope, message);
}

/// Writes what may go wrong into the program's log.
pub fn warn(scope: &str, message: &str) {
    write("WARN", scope, message);
}

/// Writes what went wrong into the program's log.
pub fn error(scope: &str, message: &str) {
    write("ERROR", scope, message);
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

/// Writes a line into the program's log.
fn write(level: &str, scope: &str, message: &str) {
    let now = datetime::now();
    let line = format!("{} {:<5} [{}] {}", now.timestamp(), level, scope, message);
    write_to(&APP_WRITER, &line);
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
