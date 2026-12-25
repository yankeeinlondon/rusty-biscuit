//! The registered `output/required-property` finding: a required prompt
//! property that is, or may be, missing or invalid when the completion check
//! runs.
//!
//! One template serves error and warning grade; the producer chooses the
//! severity. The detail is closed and states its own certainty, so it never
//! carries the generic `certain` boolean other document events add.

use serde::{Deserialize, Serialize};

use super::document::attach_facts;
use crate::findings::{Diagnostic, DiagnosticSource, Severity};

/// The registered code of this finding.
pub const REQUIRED_PROPERTY_CODE: &str = "output/required-property";

/// What the completion check would find wrong with the property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RequiredPropertyProblem {
    /// No value reaches completion.
    Missing,
    /// A value reaches completion that its declaration refuses.
    Invalid,
}

/// Whether the available facts prove the problem or only allow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RequiredPropertyCertainty {
    #[allow(missing_docs)]
    Certain,
    /// A write, branch, pending input, or unevaluated expression could still
    /// change the answer.
    Possible,
}

/// The serialized `detail` of an `output/required-property` event, exactly
/// the fields its template declares.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(missing_docs)]
pub struct RequiredPropertyDetail {
    /// The top-level property name as declared.
    pub property: String,
    pub problem: RequiredPropertyProblem,
    pub certainty: RequiredPropertyCertainty,
}

impl RequiredPropertyDetail {
    /// This detail as a classified finding of `severity`, placed at `source`
    /// when the caller proved one. The registered template supplies the
    /// title and message for every grade.
    pub fn finding(&self, severity: Severity, source: Option<DiagnosticSource>) -> Diagnostic {
        let mut record = Diagnostic::projected(REQUIRED_PROPERTY_CODE, severity, String::new(), None);
        record.source = source;
        let detail = serde_json::to_value(self).expect("required-property detail serializes");
        attach_facts(&mut record, REQUIRED_PROPERTY_CODE, detail, None, None);
        if let Some(event) = record.user_event() { record.message = event.message().to_owned(); }
        record
    }
}
