//! The lifecycle's own classification of a call scalar the schema refuses.
//!
//! A document's lifecycle call (`merge_frontmatter('./x.md', 5)`) is a
//! string at a stack slot, so schema validation can only refuse it as a
//! `parameters/*` problem on the whole scalar. The lifecycle classifies the
//! same call under its registered code (`expression/arguments/invalid-type`,
//! `expression/arguments/missing`, …) at the offending operand.
//! [`DarkmatterSchemas::lifecycle_call_refusals`] gives a validation surface
//! that record for each refused scalar, from the same judge the compose
//! schema stage prefers.

use simplified_schema::{JsonPointer, ValidationProblem};

use super::{DarkmatterSchemas, ValidationReport, document_path};
use crate::lifecycle::error::LifecycleError;
use crate::markdown::Markdown;
use crate::markdown::compose::expression::Diagnostic;
use crate::markdown::compose::schema_validation::classified_call_record;

/// A lifecycle call scalar a [`ValidationReport`] refused, as the lifecycle
/// classifies it: [`Self::diagnostic`] replaces every problem
/// [`Self::replaces`] matches.
#[derive(Debug, Clone)]
pub struct LifecycleCallRefusal {
    at: JsonPointer,
    diagnostic: Diagnostic,
}

impl LifecycleCallRefusal {
    /// The classified record: its registered code is the event's
    /// classification, and its `source` line and column are the offending
    /// operand's (the call's, when no single operand is at fault).
    pub fn diagnostic(&self) -> &Diagnostic {
        &self.diagnostic
    }

    /// The pointer of the refused call scalar (`/composed/0`).
    pub fn pointer(&self) -> &JsonPointer {
        &self.at
    }

    /// Whether `problem` is the schema's verdict on the refused scalar: at
    /// it or below it.
    pub fn replaces(&self, problem: &ValidationProblem) -> bool {
        about(&self.at, problem)
    }
}

impl DarkmatterSchemas {
    /// The lifecycle's classification of every call scalar `report` refused
    /// in `source`'s `md` lifecycle events, so a validation surface reports
    /// the registered code and operand position that `md compose` reports
    /// for the same call. One per refused scalar, in event order and then
    /// authored order.
    ///
    /// Empty when `report` is valid, `source` has no file, or its events
    /// refuse no call. A refused call whose scalar has no problem in
    /// `report` (a call inside a valid string is composition's to report) is
    /// left out. The call check classifies every refused scalar; the parser
    /// stops at the first call it refuses in each event, so an event holding
    /// one contributes that call alone, and a later refused scalar in the
    /// same event keeps its schema problem.
    pub fn lifecycle_call_refusals(&self, source: &Markdown, report: &ValidationReport) -> Vec<LifecycleCallRefusal> {
        if report.valid {
            return Vec::new();
        }
        let Some(path) = document_path(source) else { return Vec::new() };
        let host = self.registered_identification(source).map(|(profile, _)| profile);
        let schema = self.effective_for(source).ok().flatten();
        let refusals = crate::markdown::compose::schema_validation::lifecycle_call_refusals(
            source,
            path,
            host.as_ref().map(|profile| profile.lifecycle().registry().as_ref()),
            schema.as_ref(),
        );
        refusals
            .iter()
            .filter_map(|refused| {
                let property = match refused {
                    LifecycleError::Call(failure) => failure.property.as_str(),
                    LifecycleError::LifecycleCallRejected { property, .. } => property.as_str(),
                    _ => return None,
                };
                let at = JsonPointer::from_segments(crate::user_events::source::authored_path(property)?.segments().to_vec());
                if !report.problems.iter().any(|problem| about(&at, problem)) {
                    return None;
                }
                let diagnostic = classified_call_record(refused, path, source)?;
                Some(LifecycleCallRefusal { at, diagnostic })
            })
            .collect()
    }
}

fn about(at: &JsonPointer, problem: &ValidationProblem) -> bool {
    problem.instance_path.segments().starts_with(at.segments())
}
