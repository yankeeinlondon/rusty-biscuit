//! Delivery of the schema triggers discovery skipped as invalid
//! (`dm.schema.invalid_trigger`) for the commands that are not `md compose`.
//!
//! The library only records findings; each command decides where they go.
//! Ordinary output writes their records to stderr as log entries, the data
//! outputs carry the same records, and an invocation reports each trigger
//! once however many documents discover it.

use std::collections::HashSet;
use std::path::Path;

use darkmatter::markdown::compose::expression::{Diagnostic, Severity};
use simplified_schema::triggers::{InvalidTriggerFinding, TriggerSource};

/// The findings one invocation has already delivered, keyed by the trigger's
/// full identity (never its file name), so a trigger shared by several
/// documents is reported on the first document that discovers it.
#[derive(Default)]
pub(crate) struct DeliveredFindings {
    seen: HashSet<TriggerSource>,
}

impl DeliveredFindings {
    /// The findings in `findings` not delivered before, in discovery order;
    /// each is marked delivered.
    pub(crate) fn first_seen(&mut self, findings: &[InvalidTriggerFinding]) -> Vec<InvalidTriggerFinding> {
        findings
            .iter()
            .filter(|finding| self.seen.insert(finding.identity().clone()))
            .cloned()
            .collect()
    }
}

/// `finding` as a run diagnostic.
pub(crate) fn finding_diagnostic(finding: &InvalidTriggerFinding) -> Diagnostic {
    let mut record = crate::output::output_diagnostic(finding.code(), Severity::Warning, &finding.message());
    record.source = match finding.identity() {
        TriggerSource::File(file) => Some(match finding.position() {
            Some((line, column)) => darkmatter::findings::DiagnosticSource::at(Some(file.clone()), line, column),
            None => darkmatter::findings::DiagnosticSource::file_only(Some(file.clone())),
        }),
        TriggerSource::Embedded { .. } => None,
    };
    darkmatter::user_events::document_schema::trigger_finding(&mut record, finding, true);
    record
}

/// Writes each finding's record ([`finding_diagnostic`]) to stderr as a log
/// entry, with paths under `launch_dir` relative to it; `plain` pins plain
/// output for `--output plain`.
pub(crate) fn emit_warnings(findings: &[InvalidTriggerFinding], launch_dir: Option<&Path>, plain: bool) {
    let records: Vec<Diagnostic> = findings.iter().map(finding_diagnostic).collect();
    crate::output::emit_document_entries(&records, launch_dir, plain);
}
