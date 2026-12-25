//! Timestamps, durations, and the half-open windows queries use.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Datelike, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::error::Violation;

const MICROS_PER_SECOND: i64 = 1_000_000;

/// A UTC instant in microseconds, written as RFC 3339 with six fractional
/// digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Timestamp(DateTime<Utc>);

impl Timestamp {
    #[must_use]
    pub fn now() -> Self {
        Self::from_micros(Utc::now().timestamp_micros()).unwrap_or(Self(DateTime::UNIX_EPOCH))
    }

    /// `None` when the instant falls outside the years RFC 3339 can write.
    #[must_use]
    pub fn from_micros(micros: i64) -> Option<Self> {
        DateTime::from_timestamp_micros(micros)
            .filter(|instant| (0..=9999).contains(&instant.year()))
            .map(Self)
    }

    #[must_use]
    pub fn as_micros(self) -> i64 {
        self.0.timestamp_micros()
    }

    fn checked_sub(self, duration: QueryDuration) -> Option<Self> {
        let micros = duration.as_secs().checked_mul(MICROS_PER_SECOND)?;
        Self::from_micros(self.as_micros().checked_sub(micros)?)
    }
}

impl FromStr for Timestamp {
    type Err = Violation;
    /// Digits past the microsecond are dropped.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let instant = DateTime::parse_from_rfc3339(value).map_err(|_| Violation::Timestamp)?;
        Self::from_micros(instant.timestamp_micros()).ok_or(Violation::Timestamp)
    }
}

impl TryFrom<String> for Timestamp {
    type Error = Violation;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<Timestamp> for String {
    fn from(value: Timestamp) -> Self {
        value.to_string()
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.to_rfc3339_opts(SecondsFormat::Micros, true))
    }
}

/// A positive whole number of seconds, minutes, hours, or days, such as `15m`.
///
/// The spelling is kept, because a cursor request repeats the original options
/// and must compare equal to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct QueryDuration {
    count: u32,
    unit: char,
}

impl QueryDuration {
    #[must_use]
    pub fn as_secs(self) -> i64 {
        let unit = match self.unit {
            's' => 1,
            'm' => 60,
            'h' => 3_600,
            _ => 86_400,
        };
        i64::from(self.count) * unit
    }
}

impl FromStr for QueryDuration {
    type Err = Violation;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let unit = value.chars().last().filter(|unit| matches!(unit, 's' | 'm' | 'h' | 'd'));
        let unit = unit.ok_or(Violation::Duration)?;
        let count = &value[..value.len() - 1];
        if !count.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Violation::Duration);
        }
        match count.parse() {
            Ok(count) if count > 0 => Ok(Self { count, unit }),
            _ => Err(Violation::Duration),
        }
    }
}

impl TryFrom<String> for QueryDuration {
    type Error = Violation;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<QueryDuration> for String {
    fn from(value: QueryDuration) -> Self {
        value.to_string()
    }
}

impl fmt::Display for QueryDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.count, self.unit)
    }
}

/// One end of a time window: relative to the start of the request, or fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum TimeBound {
    Ago(QueryDuration),
    At(Timestamp),
}

impl TimeBound {
    fn resolve(self, now: Timestamp) -> Option<Timestamp> {
        match self {
            TimeBound::Ago(duration) => now.checked_sub(duration),
            TimeBound::At(instant) => Some(instant),
        }
    }
}

impl FromStr for TimeBound {
    type Err = Violation;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .parse()
            .map(TimeBound::Ago)
            .or_else(|_| value.parse().map(TimeBound::At))
            .map_err(|_| Violation::TimeBound)
    }
}

impl TryFrom<String> for TimeBound {
    type Error = Violation;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<TimeBound> for String {
    fn from(value: TimeBound) -> Self {
        match value {
            TimeBound::Ago(duration) => duration.to_string(),
            TimeBound::At(instant) => instant.to_string(),
        }
    }
}

/// A resolved window that includes `since` and excludes `until`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeWindow {
    pub since: Timestamp,
    pub until: Timestamp,
}

impl TimeWindow {
    /// Resolve a request's bounds against one reading of the clock. An omitted
    /// `until` is `now`.
    ///
    /// ## Errors
    ///
    /// [`Violation::TimeOrder`] when the window would be empty, and
    /// [`Violation::TimeBound`] when a duration reaches before year 0.
    pub fn resolve(
        since: TimeBound,
        until: Option<TimeBound>,
        now: Timestamp,
    ) -> Result<Self, Violation> {
        let since = since.resolve(now).ok_or(Violation::TimeBound)?;
        let until = match until {
            Some(until) => until.resolve(now).ok_or(Violation::TimeBound)?,
            None => now,
        };
        if since < until { Ok(Self { since, until }) } else { Err(Violation::TimeOrder) }
    }

    #[must_use]
    pub fn contains(&self, instant: Timestamp) -> bool {
        self.since <= instant && instant < self.until
    }
}
