//! `DATA` and `DATA_HORA` runtime types (`no_std`, Howard Hinnant civil calendar).

use alloc::format;
use alloc::string::String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DataThz {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DataHoraThz {
    pub date: DataThz,
    pub hour: u8,
    pub min: u8,
    pub sec: u8,
}

/// Converts proleptic Gregorian date to days since 1970-01-01.
pub fn days_from_civil(y: i32, m: u8, d: u8) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let m = m as i64;
    let d = d as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// Converts days since 1970-01-01 to proleptic Gregorian (year, month, day).
pub fn civil_from_days(z: i64) -> DataThz {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    DataThz {
        year,
        month: m as u8,
        day: d as u8,
    }
}

impl DataThz {
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        Self {
            year,
            month: month.clamp(1, 12),
            day: day.clamp(1, 31),
        }
    }

    pub fn from_epoch_secs(epoch_secs: i64) -> Self {
        let days = epoch_secs.div_euclid(86400);
        civil_from_days(days)
    }

    pub fn to_days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    pub fn add_days(self, days: i64) -> Self {
        civil_from_days(self.to_days() + days)
    }

    pub fn diff_days(self, other: Self) -> i64 {
        self.to_days() - other.to_days()
    }

    /// Day of week: 0 = Sunday .. 6 = Saturday (1970-01-01 was Thursday = 4).
    pub fn day_of_week(self) -> i64 {
        (self.to_days() + 4).rem_euclid(7)
    }

    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl DataHoraThz {
    pub fn new(year: i32, month: u8, day: u8, hour: u8, min: u8, sec: u8) -> Self {
        Self {
            date: DataThz::new(year, month, day),
            hour: hour.min(23),
            min: min.min(59),
            sec: sec.min(59),
        }
    }

    pub fn from_epoch_secs(epoch_secs: i64) -> Self {
        let days = epoch_secs.div_euclid(86400);
        let rem = epoch_secs.rem_euclid(86400);
        Self {
            date: civil_from_days(days),
            hour: (rem / 3600) as u8,
            min: ((rem % 3600) / 60) as u8,
            sec: (rem % 60) as u8,
        }
    }

    pub fn to_epoch_secs(self) -> i64 {
        self.date.to_days() * 86400
            + (self.hour as i64) * 3600
            + (self.min as i64) * 60
            + (self.sec as i64)
    }

    pub fn add_hours(self, hours: i64) -> Self {
        Self::from_epoch_secs(self.to_epoch_secs() + hours * 3600)
    }

    pub fn format_iso(self) -> String {
        format!(
            "{}T{:02}:{:02}:{:02}",
            self.date.format_iso(),
            self.hour,
            self.min,
            self.sec
        )
    }
}
