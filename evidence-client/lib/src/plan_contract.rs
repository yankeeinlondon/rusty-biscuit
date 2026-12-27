//! The resolved-plan wire contract shared by the CI planner (`ci-planner`),
//! qualification ([`crate::qualification::Plan`]), and plan transport
//! ([`crate::storage::plans`]).
//!
//! The rules are byte-compatible with `scripts/ci/schema.py`: a plan is read
//! by the strict loader under [`PLAN_SIZE_LIMIT`], its `schema_version` is
//! checked before any other field, and it is written as its canonical text
//! with no trailing newline. [`validate_resolved_plan`] is the port of
//! `schema.validate_resolved_plan`: it returns every problem, each beginning
//! with its stable code, in the order the Python reports them.
//!
//! The planner-only rules (which cells to select) live in `ci-planner`; this
//! module owns only what a reader of a stored or carried plan must agree on.

use std::fmt;

use crate::canonical::{Json, Problem, canonical, identity, load_strict};

mod anchors;
mod builds;
mod cells;
pub mod coverage;
pub mod fields;
mod inventory;
mod maintenance;
mod refined;
mod release;
mod reporting;
pub mod selectors;
mod support;
pub mod transport;
mod validate;

pub use crate::contracts::{
    EARLIER_PLAN_SCHEMA_VERSION, EARLIER_REPORTING_PLAN_SCHEMA_VERSION, HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION,
    PREDECESSOR_PLAN_SCHEMA_VERSION, PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION,
    RESOLVED_PLAN_SCHEMA_VERSION,
};
pub use crate::qualification::PLAN_SIZE_LIMIT;
pub use anchors::{policy_digest, validate_anchor_input};
pub use cells::{blocking_evidence_problems, known_failure_problems};
pub use release::release_verdict_problems;
pub use reporting::{plan_generation_problem, reporting_mode};
pub use support::is_version;
pub use validate::validate_resolved_plan;

/// Generations a dispatching reader accepts (`schema.READABLE_PLAN_SCHEMA_VERSIONS`).
pub const READABLE_PLAN_SCHEMA_VERSIONS: &[u32] = &[
    EARLIER_PLAN_SCHEMA_VERSION,
    EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
    PREDECESSOR_PLAN_SCHEMA_VERSION,
    PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
    RESOLVED_PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSION,
];

/// The readable generations that carry the reporting arrays
/// (`schema.REPORTING_PLAN_SCHEMA_VERSIONS`).
pub const REPORTING_PLAN_SCHEMA_VERSIONS: &[u32] = &[
    EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
    PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSION,
];

/// The generations that define the maintenance shapes
/// (`schema.MAINTENANCE_PLAN_SCHEMA_VERSIONS`); every other generation,
/// historical ones included, refuses them by generation.
pub const MAINTENANCE_PLAN_SCHEMA_VERSIONS: &[u32] = &[
    PREDECESSOR_PLAN_SCHEMA_VERSION,
    PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
    RESOLVED_PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSION,
];

/// The generations that define the change-aware members
/// (`schema.REFINED_PLAN_SCHEMA_VERSIONS`), refused by generation in every
/// other one.
pub const REFINED_PLAN_SCHEMA_VERSIONS: &[u32] = &[RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION];

/// Whether `version` is a readable generation that carries the reporting
/// arrays.
pub fn is_reporting_generation(version: u32) -> bool {
    REPORTING_PLAN_SCHEMA_VERSIONS.contains(&version)
}

/// The reporting generation paired with `version`, the one a message names
/// when `version` carries a reporting fact it does not define.
pub fn reporting_partner(version: u32) -> u32 {
    if REFINED_PLAN_SCHEMA_VERSIONS.contains(&version) {
        REPORTING_PLAN_SCHEMA_VERSION
    } else if MAINTENANCE_PLAN_SCHEMA_VERSIONS.contains(&version) {
        PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION
    } else {
        EARLIER_REPORTING_PLAN_SCHEMA_VERSION
    }
}

/// Stored generations read only as history (`schema.HISTORICAL_PLAN_SCHEMA_VERSIONS`).
pub const HISTORICAL_PLAN_SCHEMA_VERSIONS: &[u32] = &[7, 8, 9];

/// Loads plan bytes with the strict loader under [`PLAN_SIZE_LIMIT`], the
/// exact-byte reader every plan consumer shares. Version checks belong to the
/// caller: qualification reads historical generations that a dispatching
/// reader refuses.
///
/// # Errors
///
/// The loader's located [`Problem`].
pub fn load_document(bytes: &[u8]) -> Result<Json, Problem> {
    load_strict(bytes, PLAN_SIZE_LIMIT)
}

/// Loads plan bytes with the strict loader and checks that the document is an
/// object whose `schema_version` is one of `readable`, before any other field
/// is read.
///
/// # Errors
///
/// The loader's located [`Problem`], or a `schema-version` problem at
/// `/schema_version`.
pub fn load_plan(bytes: &[u8], readable: &[u32]) -> Result<Json, Problem> {
    let value = load_document(bytes)?;
    plan_version(&value, readable)?;
    Ok(value)
}

/// The plan's `schema_version`, when it is an exact integer in `readable`.
///
/// # Errors
///
/// A located `schema-version` problem naming what was found.
pub fn plan_version(value: &Json, readable: &[u32]) -> Result<u32, Problem> {
    let Some(root) = value.as_object() else {
        return Err(Problem::new(
            "schema-version",
            "",
            "schema-version: a resolved plan must be a JSON object".to_owned(),
        ));
    };
    let listed = readable
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    match root.get("schema_version").and_then(Json::as_u64) {
        Some(version) if readable.iter().any(|known| u64::from(*known) == version) => {
            Ok(version as u32)
        }
        Some(version) => Err(Problem::new(
            "schema-version",
            "/schema_version",
            format!("schema-version: plan is version {version}; this reader reads {listed}"),
        )),
        None => Err(Problem::new(
            "schema-version",
            "/schema_version",
            format!("schema-version: schema_version must be one of {listed}"),
        )),
    }
}

/// A plan's stored bytes: its canonical text, without a trailing newline, as
/// `ci-planner --plan-out` writes it.
pub fn canonical_plan(value: &Json) -> String {
    canonical(value)
}

/// The SHA-256 of a plan's canonical text, the digest stored plans are keyed by.
pub fn plan_sha256(value: &Json) -> String {
    identity(&canonical(value))
}

/// A calendar date in the proleptic Gregorian calendar, the policy date that
/// approval expiry is judged against (`datetime.date`).
///
/// An approval is valid through its expiry day, so the first day it is
/// expired is [`PolicyDate::next_day`] of the expiry. Years have four digits,
/// so an approval expiring on 9999-12-31 never expires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PolicyDate {
    year: u16,
    month: u8,
    day: u8,
}

impl PolicyDate {
    /// A valid date, or `None`.
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        (year >= 1 && (1..=12).contains(&month) && day >= 1 && day <= days_in(year, month))
            .then_some(Self { year, month, day })
    }

    /// Parses `YYYY-MM-DD` exactly, as Python's `date.fromisoformat` reads
    /// the extended form.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let digits = |range: std::ops::Range<usize>| -> Option<u32> {
            let part = &text[range];
            part.bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| part.parse().ok())
                .flatten()
        };
        Self::new(
            u16::try_from(digits(0..4)?).ok()?,
            u8::try_from(digits(5..7)?).ok()?,
            u8::try_from(digits(8..10)?).ok()?,
        )
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }

    /// The following day, or `None` after 9999-12-31: a five-digit year is
    /// not a date [`PolicyDate::parse`] reads back.
    pub fn next_day(self) -> Option<Self> {
        if self.day < days_in(self.year, self.month) {
            Some(Self {
                day: self.day + 1,
                ..self
            })
        } else if self.month < 12 {
            Some(Self {
                month: self.month + 1,
                day: 1,
                ..self
            })
        } else if self.year < 9999 {
            Some(Self {
                year: self.year + 1,
                month: 1,
                day: 1,
            })
        } else {
            None
        }
    }
}

impl fmt::Display for PolicyDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn days_in(year: u16, month: u8) -> u8 {
    match month {
        2 if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_dates_parse_only_the_extended_form() {
        assert_eq!(PolicyDate::parse("2026-11-25").map(|d| d.to_string()).as_deref(), Some("2026-11-25"));
        for bad in ["2026-2-01", "20261125", "2026-02-30", "2026-13-01", "２０26-11-25", ""] {
            assert_eq!(PolicyDate::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_day_after_crosses_month_and_year_boundaries() {
        let next = |text| PolicyDate::parse(text).unwrap().next_day().map(|day| day.to_string());
        assert_eq!(next("2026-02-28").as_deref(), Some("2026-03-01"));
        assert_eq!(next("2028-02-28").as_deref(), Some("2028-02-29"));
        assert_eq!(next("2026-12-31").as_deref(), Some("2027-01-01"));
        assert_eq!(next("9999-12-30").as_deref(), Some("9999-12-31"));
        // The day after the last four-digit date is not a date a reader accepts.
        assert_eq!(next("9999-12-31"), None);
    }

    #[test]
    fn the_version_is_checked_before_any_other_field() {
        let error = load_plan(br#"{"schema_version":16,"cells":"not a list"}"#, READABLE_PLAN_SCHEMA_VERSIONS)
            .unwrap_err();
        assert_eq!(error.code, "schema-version");
        assert_eq!(error.pointer, "/schema_version");
        let error = load_plan(br#"{"schema_version":"10"}"#, READABLE_PLAN_SCHEMA_VERSIONS).unwrap_err();
        assert_eq!(error.code, "schema-version");
        let error = load_plan(br#"{"schema_version":10,"a":1,"a":2}"#, READABLE_PLAN_SCHEMA_VERSIONS).unwrap_err();
        assert_eq!(error.code, "duplicate-key");
    }
}
