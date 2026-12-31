//! The production policy date.

use std::time::{SystemTime, UNIX_EPOCH};

use evidence_client::plan_contract::PolicyDate;

/// Today's date in UTC, from the system clock.
///
/// Departure: the reference's `date.today()` is the host's local date. The
/// planner uses the UTC date (the trusted policy date the plan specifies),
/// so hosts in different time zones judge approval expiry alike.
pub fn today_utc() -> PolicyDate {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    from_unix_days((seconds / 86_400) as i64)
}

/// The civil date `days` after 1970-01-01 (Howard Hinnant's
/// `civil_from_days`), clamped to what [`PolicyDate`] represents.
pub fn from_unix_days(days: i64) -> PolicyDate {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let year = u16::try_from(year.clamp(1, 9999)).unwrap_or(1970);
    PolicyDate::new(year, month as u8, day as u8)
        .or_else(|| PolicyDate::new(1970, 1, 1))
        .expect("1970-01-01 is a valid date")
}
