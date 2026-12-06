//! The local date and time, for the timestamps of the log lines.
//!
//! The log shows the time the way the user reads it, so the local time is
//! used. The rotation by date follows the same clock: the day changes at
//! local midnight, not at midnight in UTC.

use std::time::{SystemTime, UNIX_EPOCH};

/// A moment in time, broken into the parts a log line shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateTime {
    /// The year, for example 2026.
    pub year: i64,
    /// The month, from 1 to 12.
    pub month: u32,
    /// The day of the month, from 1 to 31.
    pub day: u32,
    /// The hour, from 0 to 23.
    pub hour: u32,
    /// The minute, from 0 to 59.
    pub minute: u32,
    /// The second, from 0 to 59.
    pub second: u32,
    /// The thousandth of a second, from 0 to 999.
    pub millis: u16,
}

impl DateTime {
    /// The day this moment is on, as the rotation compares it.
    pub fn day(&self) -> (i64, u32, u32) {
        (self.year, self.month, self.day)
    }

    /// The date as `YYYY-MM-DD`, the way file names use it.
    pub fn date_text(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// The time as `HH-MM-SS`, the way file names use it.
    pub fn time_text(&self) -> String {
        format!("{:02}-{:02}-{:02}", self.hour, self.minute, self.second)
    }

    /// The moment as `YYYY-MM-DD HH:MM:SS`, the way a log line shows it.
    pub fn timestamp(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    /// The moment as `YYYY-MM-DD HH:MM:SS.mmm`, the way a log line shows it.
    ///
    /// The thousandth tells the lines of one second apart, so they can be put
    /// in the right order.
    pub fn timestamp_with_millis(&self) -> String {
        format!("{}.{:03}", self.timestamp(), self.millis)
    }
}

/// The current local time.
pub fn now() -> DateTime {
    let (seconds, millis) = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| (elapsed.as_secs() as i64, elapsed.subsec_millis() as u16))
        .unwrap_or_default();
    let mut moment = from_unix_seconds(seconds);
    moment.millis = millis;
    moment
}

/// The local time of a Unix timestamp.
///
/// The timestamp is a number of seconds since 1970-01-01 00:00:00 UTC.
pub fn from_unix_seconds(seconds: i64) -> DateTime {
    #[cfg(unix)]
    {
        use libc::{localtime_r, tm};

        let mut parts: tm = unsafe { std::mem::zeroed() };
        let stamp = seconds as libc::time_t;
        // SAFETY: `parts` is a zeroed `tm`, and `localtime_r` fills it in.
        let result = unsafe { localtime_r(&stamp, &mut parts) };
        if result.is_null() {
            // The clock cannot be read (a broken system date, for example).
            return from_unix_seconds_utc(seconds);
        }
        DateTime {
            year: parts.tm_year as i64 + 1900,
            month: parts.tm_mon as u32 + 1,
            day: parts.tm_mday as u32,
            hour: parts.tm_hour as u32,
            minute: parts.tm_min as u32,
            second: parts.tm_sec as u32,
            millis: 0,
        }
    }
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::Time::{
            GetTimeZoneInformation, SystemTimeToTzSpecificLocalTime, TIME_ZONE_ID_INVALID,
            TIME_ZONE_INFORMATION,
        };

        let utc = from_unix_seconds_utc(seconds);
        let universal = SYSTEMTIME {
            wYear: utc.year as u16,
            wMonth: utc.month as u16,
            wDayOfWeek: 0,
            wDay: utc.day as u16,
            wHour: utc.hour as u16,
            wMinute: utc.minute as u16,
            wSecond: utc.second as u16,
            wMilliseconds: 0,
        };
        let mut zone = TIME_ZONE_INFORMATION::default();
        let mut local = SYSTEMTIME::default();
        // SAFETY: both structs are ours and outlive the calls.
        unsafe {
            if GetTimeZoneInformation(&mut zone) == TIME_ZONE_ID_INVALID {
                return utc;
            }
            if SystemTimeToTzSpecificLocalTime(Some(&zone), &universal, &mut local).is_err() {
                return utc;
            }
        }
        DateTime {
            year: local.wYear as i64,
            month: local.wMonth as u32,
            day: local.wDay as u32,
            hour: local.wHour as u32,
            minute: local.wMinute as u32,
            second: local.wSecond as u32,
            millis: 0,
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        from_unix_seconds_utc(seconds)
    }
}

/// The time of a Unix timestamp in UTC.
///
/// The local time cannot be read on every platform, so this is the fallback.
fn from_unix_seconds_utc(seconds: i64) -> DateTime {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    DateTime {
        year,
        month,
        day,
        hour: (rest / 3_600) as u32,
        minute: ((rest % 3_600) / 60) as u32,
        second: (rest % 60) as u32,
        millis: 0,
    }
}

/// The calendar date of a number of days since 1970-01-01.
///
/// The days are counted from the start of the epoch; the month and the day
/// follow the Gregorian calendar.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    // The days are moved to 0000-03-01, so the leap day is the last day of
    // the year and the months have a fixed number of days.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_of_year = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_of_year + 2) / 5 + 1;
    let month = if month_of_year < 10 {
        month_of_year + 3
    } else {
        month_of_year - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_calendar_date_of_a_timestamp() {
        // 2026-11-05 14:30:22 UTC
        let moment = from_unix_seconds_utc(1_793_889_022);
        assert_eq!(moment.year, 2026);
        assert_eq!(moment.month, 11);
        assert_eq!(moment.day, 5);
        assert_eq!(moment.hour, 14);
        assert_eq!(moment.minute, 30);
        assert_eq!(moment.second, 22);
    }

    #[test]
    fn reads_the_first_day_of_the_epoch() {
        let moment = from_unix_seconds_utc(0);
        assert_eq!(moment.year, 1970);
        assert_eq!(moment.month, 1);
        assert_eq!(moment.day, 1);
        assert_eq!(moment.hour, 0);
    }

    #[test]
    fn reads_a_day_before_the_epoch() {
        let moment = from_unix_seconds_utc(-1);
        assert_eq!(moment.year, 1969);
        assert_eq!(moment.month, 12);
        assert_eq!(moment.day, 31);
        assert_eq!(moment.hour, 23);
        assert_eq!(moment.minute, 59);
        assert_eq!(moment.second, 59);
    }

    /// The local time of this moment is the time the system clock shows.
    #[cfg(windows)]
    #[test]
    fn the_local_time_of_now_is_the_time_of_the_system_clock() {
        use windows::Win32::System::SystemInformation::GetLocalTime;

        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs() as i64)
            .unwrap_or_default();
        let ours = from_unix_seconds(seconds);
        // SAFETY: the call only fills a struct of its own.
        let system = unsafe { GetLocalTime() };
        assert_eq!(ours.year, system.wYear as i64);
        assert_eq!(ours.month, system.wMonth as u32);
        assert_eq!(ours.day, system.wDay as u32);
        assert_eq!(ours.hour, system.wHour as u32);
        assert_eq!(ours.minute, system.wMinute as u32);
        // The second may tick between the two reads.
        let difference = (ours.second as i32 - system.wSecond as i32).abs();
        assert!(
            difference <= 1 || difference == 59,
            "{ours:?} against {system:?}"
        );
    }

    #[test]
    fn writes_the_date_and_the_time_the_way_file_names_use_them() {
        let moment = DateTime {
            year: 2026,
            month: 1,
            day: 2,
            hour: 3,
            minute: 4,
            second: 5,
            millis: 678,
        };
        assert_eq!(moment.date_text(), "2026-01-02");
        assert_eq!(moment.time_text(), "03-04-05");
        assert_eq!(moment.timestamp(), "2026-01-02 03:04:05");
        assert_eq!(moment.timestamp_with_millis(), "2026-01-02 03:04:05.678");
        assert_eq!(moment.day(), (2026, 1, 2));
    }
}
