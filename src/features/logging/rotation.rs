//! When a log file is rotated, what the rotated file is called, and which
//! files are kept.
//!
//! The rules here are pure: they do not touch the file system, so they can be
//! tested without any files.

use std::path::PathBuf;
use std::time::SystemTime;

use super::datetime::DateTime;

/// The rules that say when a log file is rotated and how many files are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RotationPolicy {
    /// Whether the logs are rotated at all.
    pub enabled: bool,
    /// Whether the file is rotated when the day changes.
    pub by_date: bool,
    /// Whether the file is rotated when it grows past the size limit.
    pub by_size: bool,
    /// The size limit of one file, in bytes.
    pub max_size: u64,
    /// How many files are kept in total, the file that is written to included.
    pub max_files: usize,
}

impl Default for RotationPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            by_date: true,
            by_size: true,
            max_size: 5 * 1024 * 1024,
            max_files: 10,
        }
    }
}

impl RotationPolicy {
    /// The size limit in megabytes, the way the setting shows it.
    pub fn max_size_mb(&self) -> u64 {
        self.max_size / (1024 * 1024)
    }
}

/// Why a file is rotated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotationReason {
    /// The day changed.
    Date,
    /// The file grew past the size limit.
    Size,
}

/// What is known about the file that is written to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileState {
    /// The size of the file, in bytes.
    pub size: u64,
    /// The day the file was started on.
    pub day: (i64, u32, u32),
}

/// Whether the file is to be rotated, and why.
///
/// The day comes first: a file that is both over the size limit and written
/// to on a new day is kept for the day it belongs to.
pub fn rotation_reason(
    policy: &RotationPolicy,
    state: &FileState,
    now: &DateTime,
) -> Option<RotationReason> {
    if !policy.enabled {
        return None;
    }
    if policy.by_date && state.day != now.day() {
        return Some(RotationReason::Date);
    }
    if policy.by_size && policy.max_size > 0 && state.size >= policy.max_size {
        return Some(RotationReason::Size);
    }
    None
}

/// The name of the file that is written to.
pub fn current_name(base: &str) -> String {
    format!("{base}.log")
}

/// The name of a rotated file.
///
/// A file that is rotated because the day changed keeps the date only; a file
/// that is rotated because of its size keeps the time as well, so two of them
/// on the same day do not have the same name.
pub fn rotated_name(base: &str, reason: RotationReason, at: &DateTime) -> String {
    match reason {
        RotationReason::Date => format!("{base}.{}.log", at.date_text()),
        RotationReason::Size => format!("{base}.{}.{}.log", at.date_text(), at.time_text()),
    }
}

/// Whether a file belongs to the log of `base`.
///
/// The file that is written to is not one of them: it is not a rotated file.
pub fn is_rotated_file(base: &str, name: &str) -> bool {
    name.starts_with(&format!("{base}.")) && name.ends_with(".log") && name != current_name(base)
}

/// The files that are to be deleted, so only `max_files` files are kept.
///
/// The files are given with the time they were last changed. The newest ones
/// are kept; the file that is written to counts as one of them, so
/// `max_files - 1` rotated files are kept.
pub fn files_to_remove(mut files: Vec<(PathBuf, SystemTime)>, max_files: usize) -> Vec<PathBuf> {
    let keep = max_files.saturating_sub(1);
    files.sort_by_key(|file| std::cmp::Reverse(file.1));
    files.into_iter().skip(keep).map(|(path, _)| path).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(year: i64, month: u32, day: u32) -> DateTime {
        DateTime {
            year,
            month,
            day,
            hour: 12,
            minute: 0,
            second: 0,
            millis: 0,
        }
    }

    fn policy() -> RotationPolicy {
        RotationPolicy::default()
    }

    #[test]
    fn does_not_rotate_when_the_rotation_is_off() {
        let mut rules = policy();
        rules.enabled = false;
        let state = FileState {
            size: 10_000_000,
            day: (2026, 1, 1),
        };
        assert_eq!(rotation_reason(&rules, &state, &moment(2026, 1, 2)), None);
    }

    #[test]
    fn rotates_when_the_day_changes() {
        let state = FileState {
            size: 10,
            day: (2026, 1, 1),
        };
        let rules = policy();
        assert_eq!(
            rotation_reason(&rules, &state, &moment(2026, 1, 2)),
            Some(RotationReason::Date)
        );
    }

    #[test]
    fn does_not_rotate_on_the_same_day() {
        let state = FileState {
            size: 10,
            day: (2026, 1, 1),
        };
        let rules = policy();
        assert_eq!(rotation_reason(&rules, &state, &moment(2026, 1, 1)), None);
    }

    #[test]
    fn rotates_when_the_file_grows_past_the_limit() {
        let state = FileState {
            size: 5 * 1024 * 1024,
            day: (2026, 1, 1),
        };
        let rules = policy();
        assert_eq!(
            rotation_reason(&rules, &state, &moment(2026, 1, 1)),
            Some(RotationReason::Size)
        );
    }

    #[test]
    fn rotates_only_by_date_when_the_size_rule_is_off() {
        let mut rules = policy();
        rules.by_size = false;
        let state = FileState {
            size: 100 * 1024 * 1024,
            day: (2026, 1, 1),
        };
        assert_eq!(rotation_reason(&rules, &state, &moment(2026, 1, 1)), None);
    }

    #[test]
    fn names_the_rotated_files_after_the_day_and_the_time() {
        let at = moment(2026, 11, 5);
        assert_eq!(
            rotated_name("yanet-clash", RotationReason::Date, &at),
            "yanet-clash.2026-11-05.log"
        );
        assert_eq!(
            rotated_name("yanet-clash", RotationReason::Size, &at),
            "yanet-clash.2026-11-05.12-00-00.log"
        );
        assert_eq!(current_name("yanet-clash"), "yanet-clash.log");
    }

    #[test]
    fn tells_the_rotated_files_from_the_one_that_is_written_to() {
        assert!(is_rotated_file("yanet-clash", "yanet-clash.2026-11-05.log"));
        assert!(is_rotated_file(
            "yanet-clash",
            "yanet-clash.2026-11-05.12-00-00.log"
        ));
        assert!(!is_rotated_file("yanet-clash", "yanet-clash.log"));
        assert!(!is_rotated_file("yanet-clash", "mihomo.log"));
        assert!(!is_rotated_file("yanet-clash", "yanet-clash.txt"));
    }

    #[test]
    fn keeps_the_newest_files_and_removes_the_rest() {
        let now = SystemTime::UNIX_EPOCH;
        let files = vec![
            (PathBuf::from("a.log"), now),
            (
                PathBuf::from("b.log"),
                now + std::time::Duration::from_secs(2),
            ),
            (
                PathBuf::from("c.log"),
                now + std::time::Duration::from_secs(1),
            ),
            (
                PathBuf::from("d.log"),
                now + std::time::Duration::from_secs(3),
            ),
        ];
        let removed = files_to_remove(files, 3);
        // Three files are kept: the one that is written to and two of the
        // rotated ones, so the two oldest are removed.
        assert_eq!(
            removed,
            vec![PathBuf::from("c.log"), PathBuf::from("a.log")]
        );
    }

    #[test]
    fn keeps_the_written_file_alone_when_the_limit_is_one() {
        let now = SystemTime::UNIX_EPOCH;
        let files = vec![(PathBuf::from("a.log"), now)];
        assert_eq!(files_to_remove(files, 1), vec![PathBuf::from("a.log")]);
    }
}
