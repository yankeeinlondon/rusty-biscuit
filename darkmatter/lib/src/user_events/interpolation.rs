//! Typed evidence shared by evaluated reads and passive editor predictions.

use chrono::Utc;
use serde::Serialize;

use super::catalog::EventOccurrence;
use super::{EventDisposition, EventFacts, EventLocation, EventOrigin, EventSeverity};

/// The authored operation that reads the missing value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueSite {
    #[allow(missing_docs)]
    Interpolation,
    #[allow(missing_docs)]
    Condition,
}

/// What an evaluated read of the missing value produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadConsequence {
    /// The read evaluated to `null`, which a substitution renders as empty text.
    Null,
}

/// Only evidence the observing surface established belongs in these fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UndefinedValue {
    #[allow(missing_docs)]
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub suggestion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub member: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub declared_type: Option<String>,
    #[allow(missing_docs)]
    pub site: ValueSite,
    /// Set only by an evaluated read; a passive prediction has no consequence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consequence: Option<ReadConsequence>,
    /// False for passive predictions, true for an evaluated absent read.
    pub certain: bool,
}

impl UndefinedValue {
    /// Capture the observation time once, before a consumer prepares text.
    pub fn occurrence(self, location: Option<EventLocation>) -> EventOccurrence {
        let code = match self.site {
            ValueSite::Interpolation => "interpolate/undefined-untyped",
            ValueSite::Condition => "condition/undefined-untyped",
        };
        let mut facts = EventFacts::new(code.parse().expect("registered value classification"), self, EventSeverity::Warn, Utc::now())
            .expect("typed value facts serialize to an object");
        facts.origin = Some(EventOrigin::Author);
        facts.disposition = Some(EventDisposition::Correctable);
        facts.location = location;
        EventOccurrence::new(facts).expect("value warnings carry action metadata")
    }
}
