//! The ordered finding collector.

use std::path::PathBuf;

use super::report::{FindingReport, ReportEntry};
use super::{Diagnostic, DiagnosticRelated, NOT_CHECKED_CODE, Severity, Trail};

/// A subject registered with a [`FindingSink`]: an opaque index, assigned in
/// registration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SubjectId(usize);

/// A finding pushed into a [`FindingSink`]: an opaque index, assigned in push
/// order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FindingId(usize);

/// What findings are grouped under: a document for `md`, or one occurrence of
/// a task for Claudine.
///
/// Two subjects may share a file or a label; each registration is its own
/// subject, so two task occurrences loading the same document stay apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// The host noun (`task`, `group`), or `None` for a document subject.
    pub noun: Option<&'static str>,
    /// The display label: a task's name, or a document's path as shown.
    pub label: String,
    /// The authored property path of the occurrence (`sequence[1]`), when
    /// the subject is a construct inside a document.
    pub property: Option<String>,
    /// The file the subject is authored in, when known.
    pub file: Option<PathBuf>,
}

impl Subject {
    /// A document subject shown as `label`.
    pub fn document(label: impl Into<String>, file: Option<PathBuf>) -> Self {
        Self { noun: None, label: label.into(), property: None, file }
    }

    /// A host construct subject, such as task `find` at `sequence[0]`.
    pub fn construct(
        noun: &'static str,
        label: impl Into<String>,
        property: impl Into<String>,
        file: Option<PathBuf>,
    ) -> Self {
        Self { noun: Some(noun), label: label.into(), property: Some(property.into()), file }
    }

    /// The heading a report writes for this subject:
    /// `task find (sequence[0])`, or the document's label.
    pub fn heading(&self) -> String {
        match (self.noun, &self.property) {
            (Some(noun), Some(property)) => format!("{noun} {} ({property})", self.label),
            (Some(noun), None) => format!("{noun} {}", self.label),
            (None, _) => self.label.clone(),
        }
    }
}

/// Collects findings across a document tree without stopping.
///
/// Subjects keep their registration order and findings their push order
/// within each subject.
///
/// One problem is held once per subject. A finding whose producer identified
/// it ([`Diagnostic::identity`], a [`FindingKey`](super::FindingKey)) is the
/// held finding with the same key, however differently the two render: the
/// reference check's row and composition's warning about one recovered
/// inclusion. The held one keeps its place, code, grade, and message, and
/// takes from the newcomer only what it lacks: a hint, a line, a span, notes,
/// related locations, reference details. Two identified findings with
/// different keys stay apart even when they render alike (two entries of a
/// list naming one file).
///
/// An attached event retains its observation time and cause while following
/// the collector's final location, trail, related positions, and evidence.
///
/// A finding without an identity, or held beside one without, is compared by
/// what it renders: pushing one equivalent to a held finding (same code,
/// severity, location, message, and trail) stores nothing. Two producers that
/// report one problem may differ only in how much of its location they
/// proved: a finding that names only the file of a held finding located at a
/// line in that file, all else equal, is that finding, and the held one keeps
/// (or takes) the line.
#[derive(Debug, Default)]
pub struct FindingSink {
    subjects: Vec<Subject>,
    entries: Vec<ReportEntry>,
}

impl FindingSink {
    #[allow(missing_docs)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `subject`, which the report shows after every subject
    /// registered before it.
    pub fn register_subject(&mut self, subject: Subject) -> SubjectId {
        self.subjects.push(subject);
        SubjectId(self.subjects.len() - 1)
    }

    /// Records `finding` for `subject`.
    ///
    /// ## Panics
    ///
    /// When `subject` was not registered with this sink. In a debug build,
    /// also when `finding` is a `dm.reference.*` record with no identity:
    /// every producer of one identifies it where it places it
    /// ([`UnidentifiedReference`](super::reference::UnidentifiedReference)).
    pub fn push(&mut self, subject: SubjectId, mut finding: Diagnostic) -> FindingId {
        assert!(subject.0 < self.subjects.len(), "finding pushed for an unregistered subject");
        crate::user_events::document::refresh(&mut finding);
        debug_assert!(
            !finding.code.starts_with(crate::markdown::compose::report_diagnostics::REFERENCE_CODE_PREFIX)
                || finding.identity.is_some(),
            "a `{}` record reached the sink with no identity: {}",
            finding.code,
            finding.message
        );
        if let Some(index) = self.entries.iter().position(|entry| entry.subject == subject && same_finding(&entry.diagnostic, &finding)) {
            fill(&mut self.entries[index].diagnostic, finding);
            return FindingId(index);
        }
        if let Some(index) = self.entries.iter().position(|entry| {
            entry.subject == subject && unidentified(&entry.diagnostic, &finding) && located_in(&finding, &entry.diagnostic)
        }) {
            let held = &mut self.entries[index].diagnostic;
            if held.event.occurrence().is_none() { held.event = finding.event.clone(); }
            held.source = finding.source;
            held.span = finding.span;
            // The excerpt moves with the location it proves.
            held.display.excerpt = finding.display.excerpt;
            fill_display_text(held, finding.display.notes, finding.display.descriptions);
            if !held.identity.is_some() {
                held.identity = finding.identity;
            }
            crate::user_events::document::refresh(held);
            return FindingId(index);
        }
        self.entries.push(ReportEntry { subject, diagnostic: finding, check: None });
        FindingId(self.entries.len() - 1)
    }

    /// Records one traversal's `findings` for `subject`, in order, after
    /// numbering their identities ([`number_occurrences`](super::number_occurrences)),
    /// and returns their ids.
    ///
    /// ## Panics
    ///
    /// When `subject` was not registered with this sink.
    pub fn push_all(&mut self, subject: SubjectId, mut findings: Vec<Diagnostic>) -> Vec<FindingId> {
        super::number_occurrences(findings.iter_mut());
        findings.into_iter().map(|finding| self.push(subject, finding)).collect()
    }

    /// The held finding for `subject` identified as `key`, if any.
    pub fn identified(&self, subject: SubjectId, key: &super::FindingKey) -> Option<FindingId> {
        self.entries
            .iter()
            .position(|entry| entry.subject == subject && entry.diagnostic.identity.key() == Some(key))
            .map(FindingId)
    }

    /// Records that `check` could not run for `subject` because of `reason`,
    /// as one `info` [`NOT_CHECKED_CODE`] finding. `blocked_by` names the
    /// finding that stopped it; its location becomes the record's related
    /// location when it has one, retaining the captured cause's reason.
    pub fn not_checked(
        &mut self,
        subject: SubjectId,
        check: &str,
        reason: &str,
        blocked_by: Option<FindingId>,
    ) -> FindingId {
        self.not_checked_within(subject, check, reason, blocked_by, Trail::default())
    }

    /// [`Self::not_checked`] for a subject that is one occurrence among
    /// several (a task a repeated reference reaches): the record carries
    /// `trail`, so occurrences that share a file stay apart in data output.
    pub fn not_checked_within(
        &mut self,
        subject: SubjectId,
        check: &str,
        reason: &str,
        blocked_by: Option<FindingId>,
        trail: Trail,
    ) -> FindingId {
        let mut finding = Diagnostic::projected(
            NOT_CHECKED_CODE,
            Severity::Info,
            format!("not checked: {check} ({reason})"),
            None,
        )
        .with_trail(trail);
        if let Some(source) = blocked_by
            .and_then(|id| self.entries.get(id.0))
            .and_then(|entry| {
                let diagnostic = &entry.diagnostic;
                let message = diagnostic.event.occurrence().and_then(blocking_reason)
                    .unwrap_or_else(|| diagnostic.message.clone());
                diagnostic.source.clone().map(|source| (source, message))
            })
            .map(|(source, message)| DiagnosticRelated { message, source })
        {
            finding.related.push(source);
        }
        let id = self.push(subject, finding);
        if let Some(entry) = self.entries.get_mut(id.0) {
            entry.check = Some((check.to_string(), reason.to_string()));
        }
        id
    }

    /// The finding `id` refers to.
    pub fn get(&self, id: FindingId) -> Option<&Diagnostic> {
        self.entries.get(id.0).map(|entry| &entry.diagnostic)
    }

    /// Link a proven source to an existing finding, including one whose
    /// corresponding finding has yet to be visited.
    pub fn add_related(&mut self, id: FindingId, related: DiagnosticRelated) {
        if let Some(entry) = self.entries.get_mut(id.0)
            && !entry.diagnostic.related.contains(&related)
        {
            entry.diagnostic.related.push(related);
            crate::user_events::document::refresh(&mut entry.diagnostic);
        }
    }

    /// Whether any finding is an error.
    pub fn has_errors(&self) -> bool {
        self.entries.iter().any(|entry| entry.diagnostic.severity == Severity::Error)
    }

    /// The finished report: subjects in registration order, each subject's
    /// findings in push order.
    pub fn finish(self) -> FindingReport {
        FindingReport::new(self.subjects, self.entries)
    }
}

/// The explanation a "not checked" record quotes for the finding that blocked
/// it. A migrated template's `detail.reason` is a token for lifecycle
/// handlers, so its first rendered paragraph explains instead; an unmigrated
/// template's `detail.reason` (a code under a legacy prefix) is still the
/// producer's sentence.
fn blocking_reason(event: &crate::user_events::catalog::EventOccurrence) -> Option<String> {
    let code = event.facts().classification.as_str();
    let legacy = crate::user_events::catalog::LEGACY_DETAIL_USAGE.iter()
        .any(|prefix| code == *prefix || code.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('/')));
    if legacy {
        return event.facts().detail().get("reason")
            .and_then(serde_json::Value::as_str).map(str::to_string);
    }
    let finished = event.finished();
    let paragraph = finished.message().split("\n\n").next().unwrap_or_default().trim();
    (!paragraph.is_empty()).then(|| paragraph.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Whether `new` is the problem `held` reports: the same identity when both
/// carry one, otherwise the same rendering ([`equivalent`] or [`located_in`]).
fn same_finding(held: &Diagnostic, new: &Diagnostic) -> bool {
    match (held.identity.key(), new.identity.key()) {
        (Some(held), Some(new)) => held == new,
        _ => equivalent(held, new) || located_in(held, new),
    }
}

/// Whether at most one of `held` and `new` carries an identity, so their
/// renderings decide.
fn unidentified(held: &Diagnostic, new: &Diagnostic) -> bool {
    !(held.identity.is_some() && new.identity.is_some())
}

/// Fills what `held` lacks from `new`, a later report of the same problem:
/// never replaces a hint, location, or anything else `held` already has.
fn fill(held: &mut Diagnostic, new: Diagnostic) {
    let Diagnostic { source, span, hint, notes, related, reference_details, identity, display, event, .. } = new;
    if held.event.occurrence().is_none() { held.event = event; }
    // A held record located at no line takes the newcomer's located source
    // in the same file (or any source, when it names none).
    let takes_source = match (&held.source, &source) {
        (None, Some(_)) => true,
        (Some(at), Some(new)) => at.line.is_none() && new.line.is_some() && (at.file.is_none() || at.file == new.file),
        _ => false,
    };
    if takes_source {
        held.source = source;
        held.span = held.span.take().or(span);
        // The excerpt moves with the location it proves.
        held.display.excerpt = display.excerpt;
    } else if held.excerpt().is_none() {
        // A missing excerpt is filled only by one that proves the held
        // location.
        let incoming = held.clone().with_excerpt(display.excerpt);
        if incoming.excerpt().is_some() {
            held.display.excerpt = incoming.display.excerpt;
        }
    }
    fill_display_text(held, display.notes, display.descriptions);
    if held.hint.is_none() {
        held.hint = hint;
    }
    if held.notes.is_empty() {
        held.notes = notes;
    }
    for related in related {
        if !held.related.contains(&related) {
            held.related.push(related);
        }
    }
    if held.reference_details.is_none() {
        held.reference_details = reference_details;
    }
    if !held.identity.is_some() {
        held.identity = identity;
    }
    crate::user_events::document::refresh(held);
}

/// Adds the terminal-only evidence `held` lacks.
fn fill_display_text(held: &mut Diagnostic, notes: Vec<String>, descriptions: Vec<String>) {
    for description in descriptions {
        if !held.display.descriptions.contains(&description) {
            held.display.descriptions.push(description);
        }
    }
    for note in notes {
        if !held.display.notes.contains(&note) && !held.notes.contains(&note) {
            held.display.notes.push(note);
        }
    }
}

fn equivalent(held: &Diagnostic, new: &Diagnostic) -> bool {
    held.code == new.code
        && held.severity == new.severity
        && held.source == new.source
        && held.span == new.span
        && held.message == new.message
        && held.trail == new.trail
}

/// Whether `file_only` is `located` but for naming only `located`'s file,
/// not its line.
fn located_in(located: &Diagnostic, file_only: &Diagnostic) -> bool {
    let (Some(at), Some(file)) = (&located.source, &file_only.source) else { return false };
    at.line.is_some()
        && file.line.is_none()
        && file.column.is_none()
        && file.file.is_some()
        && file.file == at.file
        && file_only.span.is_none()
        && located.code == file_only.code
        && located.severity == file_only.severity
        && located.message == file_only.message
        && located.trail == file_only.trail
}

impl SubjectId {
    pub(super) fn from_index(index: usize) -> Self {
        Self(index)
    }

    pub(super) fn index(self) -> usize {
        self.0
    }
}
