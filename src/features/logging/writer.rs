//! The file a log is written to, and the rotation of it.
//!
//! The writer owns the file: it opens it, appends to it, rotates it when the
//! policy says so, and deletes the files that are not kept any more.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::datetime::{self, DateTime};
use super::rotation::{self, FileState, RotationPolicy, RotationReason};

/// A log file that is written to and rotated.
pub struct LogWriter {
    /// The directory the files live in.
    directory: PathBuf,
    /// The name of the log, without the extension.
    base: String,
    /// The rules that say when the file is rotated.
    policy: RotationPolicy,
    /// The file that is written to, as long as it can be opened.
    file: Option<File>,
    /// The size of the file that is written to.
    size: u64,
    /// The day the file that is written to was started on.
    day: (i64, u32, u32),
    /// Why the last write did not work.
    error: Option<String>,
}

impl LogWriter {
    /// Opens the log of `base` in `directory`.
    ///
    /// The file is created when it is not there yet; an existing file is
    /// written to further.
    pub fn open(directory: &Path, base: &str, policy: RotationPolicy) -> Result<Self, String> {
        Self::open_at(directory, base, policy, datetime::now())
    }

    /// Opens the log of `base` in `directory`, as it is at the given moment.
    pub fn open_at(
        directory: &Path,
        base: &str,
        policy: RotationPolicy,
        now: DateTime,
    ) -> Result<Self, String> {
        fs::create_dir_all(directory)
            .map_err(|error| format!("无法创建日志目录 {}：{error}", directory.display()))?;
        let mut writer = Self {
            directory: directory.to_path_buf(),
            base: base.to_string(),
            policy,
            file: None,
            size: 0,
            day: now.day(),
            error: None,
        };
        writer.reopen(now);
        if writer.file.is_none() {
            let reason = writer
                .error
                .clone()
                .unwrap_or_else(|| "无法打开日志文件".to_string());
            return Err(reason);
        }
        Ok(writer)
    }

    /// The file that is written to.
    pub fn path(&self) -> PathBuf {
        self.current_path()
    }

    /// The rules that say when the file is rotated.
    pub fn policy(&self) -> RotationPolicy {
        self.policy
    }

    /// Replaces the rules that say when the file is rotated.
    pub fn set_policy(&mut self, policy: RotationPolicy) {
        self.policy = policy;
    }

    /// Why the last write did not work.
    pub fn error(&self) -> Option<String> {
        self.error.clone()
    }

    /// The files that were rotated away, newest first.
    pub fn rotated_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<(PathBuf, SystemTime)> = Vec::new();
        let Ok(entries) = fs::read_dir(&self.directory) else {
            return Vec::new();
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !rotation::is_rotated_file(&self.base, name) {
                continue;
            }
            let path = entry.path();
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            files.push((path, modified));
        }
        files.sort_by_key(|file| std::cmp::Reverse(file.1));
        files.into_iter().map(|(path, _)| path).collect()
    }

    /// Writes a line into the log.
    pub fn write_line(&mut self, line: &str) {
        let now = datetime::now();
        self.write_line_at(line, now);
    }

    /// Writes a line into the log, as it is at the given moment.
    ///
    /// The file is rotated before the line is written, so the line is always
    /// in a file that is not too big.
    pub fn write_line_at(&mut self, line: &str, now: DateTime) {
        let state = FileState {
            size: self.size,
            day: self.day,
        };
        if let Some(reason) = rotation::rotation_reason(&self.policy, &state, &now) {
            self.rotate(reason, now);
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };
        if let Err(error) = writeln!(file, "{line}") {
            self.error = Some(format!("无法写入日志：{error}"));
            return;
        }
        if let Err(error) = file.flush() {
            self.error = Some(format!("无法写入日志：{error}"));
            return;
        }
        self.size += line.len() as u64 + 1;
    }

    /// The file that is written to.
    fn current_path(&self) -> PathBuf {
        self.directory.join(rotation::current_name(&self.base))
    }

    /// Moves the file that is written to away and opens a new one.
    fn rotate(&mut self, reason: RotationReason, now: DateTime) {
        // The file is closed first, so the new one starts empty.
        self.file.take();
        let current = self.current_path();
        // A file that is rotated because the day changed keeps the day its
        // content belongs to; a file that is rotated because of its size
        // keeps the time it was rotated at.
        let at = match reason {
            RotationReason::Date => DateTime {
                year: self.day.0,
                month: self.day.1,
                day: self.day.2,
                hour: 0,
                minute: 0,
                second: 0,
                millis: 0,
            },
            RotationReason::Size => now,
        };
        let target = unique_path(
            &self.directory,
            rotation::rotated_name(&self.base, reason, &at),
        );
        match fs::rename(&current, &target) {
            Ok(()) => self.remove_old_files(),
            Err(error) => {
                self.error = Some(format!("无法轮转日志文件 {}：{error}", current.display()));
            }
        }
        self.reopen(now);
    }

    /// Opens the file that is written to.
    fn reopen(&mut self, now: DateTime) {
        let path = self.current_path();
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(file) => {
                self.size = file
                    .metadata()
                    .map(|metadata| metadata.len())
                    .unwrap_or_default();
                self.day = now.day();
                self.file = Some(file);
                self.error = None;
            }
            Err(error) => {
                self.file = None;
                self.error = Some(format!("无法打开日志文件 {}：{error}", path.display()));
            }
        }
    }

    /// Deletes the files that are not kept any more.
    fn remove_old_files(&mut self) {
        let mut files: Vec<(PathBuf, SystemTime)> = Vec::new();
        let Ok(entries) = fs::read_dir(&self.directory) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !rotation::is_rotated_file(&self.base, name) {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            files.push((entry.path(), modified));
        }
        for path in rotation::files_to_remove(files, self.policy.max_files) {
            // A file that cannot be deleted is left alone; the next round
            // tries again.
            let _ = fs::remove_file(path);
        }
    }
}

/// The path of a file that is not there yet.
///
/// Two rotations can happen in the same second, so a name that is taken gets
/// a number in front of the extension.
fn unique_path(directory: &Path, name: String) -> PathBuf {
    let candidate = directory.join(&name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = name.trim_end_matches(".log");
    for number in 1..1000 {
        let candidate = directory.join(format!("{stem}.{number}.log"));
        if !candidate.exists() {
            return candidate;
        }
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_directory(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "yanet-clash-log-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn moment(year: i64, month: u32, day: u32, hour: u32) -> DateTime {
        DateTime {
            year,
            month,
            day,
            hour,
            minute: 0,
            second: 0,
            millis: 0,
        }
    }

    fn policy() -> RotationPolicy {
        RotationPolicy {
            enabled: true,
            by_date: true,
            by_size: true,
            max_size: 1024,
            max_files: 3,
        }
    }

    #[test]
    fn writes_the_line_into_the_file() {
        let directory = temporary_directory("write");
        let mut writer =
            LogWriter::open_at(&directory, "app", policy(), moment(2026, 1, 1, 10)).unwrap();
        writer.write_line_at("first line", moment(2026, 1, 1, 10));
        writer.write_line_at("second line", moment(2026, 1, 1, 10));

        let contents = fs::read_to_string(directory.join("app.log")).unwrap();
        assert_eq!(contents, "first line\nsecond line\n");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn rotates_the_file_when_it_grows_past_the_limit() {
        let directory = temporary_directory("size");
        let mut rules = policy();
        // Two lines of eleven bytes are already over the limit.
        rules.max_size = 20;
        let mut writer =
            LogWriter::open_at(&directory, "app", rules, moment(2026, 1, 1, 10)).unwrap();
        writer.write_line_at("0123456789", moment(2026, 1, 1, 10));
        writer.write_line_at("0123456789", moment(2026, 1, 1, 10));
        // The third line does not fit any more, so the file is rotated.
        writer.write_line_at("x", moment(2026, 1, 1, 10));

        let rotated = writer.rotated_files();
        assert_eq!(rotated.len(), 1);
        let contents = fs::read_to_string(&rotated[0]).unwrap();
        assert_eq!(contents, "0123456789\n0123456789\n");
        let current = fs::read_to_string(directory.join("app.log")).unwrap();
        assert_eq!(current, "x\n");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn rotates_the_file_when_the_day_changes() {
        let directory = temporary_directory("date");
        let mut writer =
            LogWriter::open_at(&directory, "app", policy(), moment(2026, 11, 5, 10)).unwrap();
        writer.write_line_at("monday", moment(2026, 11, 5, 23));
        writer.write_line_at("tuesday", moment(2026, 11, 6, 0));

        let rotated = writer.rotated_files();
        assert_eq!(rotated.len(), 1);
        assert!(rotated[0].to_string_lossy().contains("2026-11-05"));
        let current = fs::read_to_string(directory.join("app.log")).unwrap();
        assert_eq!(current, "tuesday\n");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn keeps_only_the_number_of_files_that_is_asked_for() {
        let directory = temporary_directory("keep");
        let mut writer =
            LogWriter::open_at(&directory, "app", policy(), moment(2026, 1, 1, 10)).unwrap();
        for day in 1..=6 {
            writer.write_line_at("a line", moment(2026, 1, day, 10));
            // The next line is on another day, so the file is rotated.
            writer.write_line_at("a line", moment(2026, 1, day, 11));
        }
        let rotated = writer.rotated_files();
        // Two files are kept besides the one that is written to.
        assert!(rotated.len() <= 2, "kept {rotated:?}");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn does_not_rotate_when_the_rotation_is_off() {
        let directory = temporary_directory("off");
        let mut rules = policy();
        rules.enabled = false;
        let mut writer =
            LogWriter::open_at(&directory, "app", rules, moment(2026, 1, 1, 10)).unwrap();
        writer.write_line_at("monday", moment(2026, 11, 5, 23));
        writer.write_line_at("tuesday", moment(2026, 11, 6, 0));

        assert!(writer.rotated_files().is_empty());
        let current = fs::read_to_string(directory.join("app.log")).unwrap();
        assert_eq!(current, "monday\ntuesday\n");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn opens_the_file_that_is_already_there() {
        let directory = temporary_directory("existing");
        fs::write(directory.join("app.log"), "old line\n").unwrap();
        let mut writer =
            LogWriter::open_at(&directory, "app", policy(), moment(2026, 1, 1, 10)).unwrap();
        writer.write_line_at("new line", moment(2026, 1, 1, 10));
        let contents = fs::read_to_string(directory.join("app.log")).unwrap();
        assert_eq!(contents, "old line\nnew line\n");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn gives_a_second_file_another_name_when_the_name_is_taken() {
        let directory = temporary_directory("unique");
        let first = unique_path(&directory, "app.2026-01-01.log".to_string());
        fs::write(&first, "one").unwrap();
        let second = unique_path(&directory, "app.2026-01-01.log".to_string());
        assert_ne!(first, second);
        assert!(second.to_string_lossy().contains("app.2026-01-01.1.log"));
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn keeps_the_old_files_when_the_limit_is_not_reached() {
        let directory = temporary_directory("old");
        let mut rules = policy();
        rules.max_files = 10;
        let mut writer =
            LogWriter::open_at(&directory, "app", rules, moment(2026, 1, 1, 10)).unwrap();
        for day in 1..=4 {
            writer.write_line_at("a line", moment(2026, 1, day, 10));
            writer.write_line_at("a line", moment(2026, 1, day, 11));
        }
        assert_eq!(writer.rotated_files().len(), 3);
        let _ = fs::remove_dir_all(&directory);
    }
}
