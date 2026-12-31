//! The slow-test threshold: `[profile.default] slow-timeout`'s period in a
//! `.config/nextest.toml`, and the comparison a measurement is judged by.
//!
//! This is the one definition the slow-test log (`scripts/slow-tests.rs`) and
//! failure reports share, so both call the same test slow. Every profile and
//! every per-test override is measured against the default profile's period,
//! even when CI's own profile marks SLOW later.

use thiserror::Error;

use crate::git_inputs::ObjectId;

use super::model::{Threshold, ThresholdState};

/// The repository-relative path the threshold is read from.
pub const NEXTEST_CONFIG: &str = ".config/nextest.toml";

/// A Nextest duration that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DurationError {
    #[error("`{text}` is not a duration")]
    NotANumber { text: String },
    #[error("unknown duration unit `{unit}` in `{text}`")]
    UnknownUnit { unit: String, text: String },
    /// The number overflowed to infinity once scaled.
    #[error("`{text}` is not a finite duration")]
    NotFinite { text: String },
}

/// Why `.config/nextest.toml` yields no threshold.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{location}: {reason}")]
pub struct ThresholdError {
    /// A dotted TOML path within the file (`profile.default.slow-timeout`),
    /// or `byte N` for a document that is not valid TOML.
    pub location: String,
    pub reason: String,
}

impl ThresholdError {
    fn at(location: &str, reason: impl Into<String>) -> Self {
        Self { location: location.to_owned(), reason: reason.into() }
    }
}

/// A Nextest duration (`500ms`, `5s`, a bare `5`, `2m`/`2min`, `1h`) in
/// seconds. A sign is not a digit, so a negative duration is not a number.
pub fn parse_duration(text: &str) -> Result<f64, DurationError> {
    let text = text.trim();
    let split = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: f64 = number.parse().map_err(|_| DurationError::NotANumber { text: text.to_owned() })?;
    let scale = match unit.trim() {
        "ms" => 0.001,
        "s" | "" => 1.0,
        "m" | "min" => 60.0,
        "h" => 3600.0,
        other => return Err(DurationError::UnknownUnit { unit: other.to_owned(), text: text.to_owned() }),
    };
    let seconds = number * scale;
    if !seconds.is_finite() {
        return Err(DurationError::NotFinite { text: text.to_owned() });
    }
    Ok(seconds)
}

/// `[profile.default] slow-timeout`'s period, in seconds, from the text of a
/// `.config/nextest.toml`. Nextest accepts both `slow-timeout = "5s"` and a
/// table (standard or inline) with a string `period`.
pub fn default_slow_period(config: &str) -> Result<f64, ThresholdError> {
    let document: toml::Table = toml::from_str(config).map_err(|error| {
        let location = error.span().map_or_else(|| "document".to_owned(), |span| format!("byte {}", span.start));
        ThresholdError { location, reason: error.message().to_owned() }
    })?;
    let profile = table(document.get("profile"), "profile")?;
    let default = table(profile.get("default"), "profile.default")?;
    const TIMEOUT: &str = "profile.default.slow-timeout";
    const PERIOD: &str = "profile.default.slow-timeout.period";
    let (location, period) = match default.get("slow-timeout") {
        None => return Err(ThresholdError::at(TIMEOUT, "missing")),
        Some(toml::Value::String(period)) => (TIMEOUT, period.as_str()),
        Some(toml::Value::Table(timeout)) => match timeout.get("period") {
            None => return Err(ThresholdError::at(PERIOD, "missing")),
            Some(toml::Value::String(period)) => (PERIOD, period.as_str()),
            Some(other) => {
                return Err(ThresholdError::at(PERIOD, format!("expected a string, found {}", other.type_str())));
            }
        },
        Some(other) => {
            return Err(ThresholdError::at(
                TIMEOUT,
                format!("expected a duration string or a table, found {}", other.type_str()),
            ));
        }
    };
    parse_duration(period).map_err(|error| ThresholdError::at(location, error.to_string()))
}

fn table<'a>(value: Option<&'a toml::Value>, location: &str) -> Result<&'a toml::Table, ThresholdError> {
    match value {
        None => Err(ThresholdError::at(location, "missing")),
        Some(toml::Value::Table(table)) => Ok(table),
        Some(other) => Err(ThresholdError::at(location, format!("expected a table, found {}", other.type_str()))),
    }
}

/// The threshold in force at `commit`, whose `.config/nextest.toml` is blob
/// `blob` with text `config`. An unreadable threshold is
/// [`ThresholdState::Unavailable`], its location prefixed with
/// [`NEXTEST_CONFIG`]; it leaves the slow side unverified, never zero.
pub fn threshold_at(config: &str, blob: ObjectId, commit: ObjectId) -> ThresholdState {
    match default_slow_period(config) {
        Ok(seconds) => ThresholdState::Known(Threshold { seconds, config_blob: blob, commit }),
        Err(error) => ThresholdState::Unavailable {
            location: format!("{NEXTEST_CONFIG}: {}", error.location),
            reason: error.reason,
        },
    }
}

/// Whether a measured duration is slow: at or above the threshold, compared
/// unrounded, so a test measured at exactly the period is slow.
pub fn is_slow(seconds: f64, threshold: &Threshold) -> bool {
    seconds >= threshold.seconds
}
