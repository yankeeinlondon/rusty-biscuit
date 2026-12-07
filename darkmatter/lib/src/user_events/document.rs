//! Capture a typed document verdict after its diagnostic has been placed.

use std::num::NonZeroUsize;

use chrono::Utc;
use serde_json::Value;

use super::catalog::EventOccurrence;
use super::{EventDisposition, EventFacts, EventLocation, EventOrigin, EventRelated, EventSeverity, EventTrailFrame, EventTrailLabel};
use crate::findings::{Diagnostic, DiagnosticSource, Severity, TrailFrame};
use crate::markdown::compose::expression::iteration::IterationPosition;

/// Preserve one occurrence across clones without changing the legacy diagnostic.
/// Classification comes from the typed checker, never from its message text.
pub fn attach(record: &mut Diagnostic, code: &str, detail: Value, certain: bool) {
    attach_with_origin(record, code, detail, certain, None);
}

/// Preserve an explicitly established actor independently of the construct namespace.
pub fn attach_with_origin(record: &mut Diagnostic, code: &str, mut detail: Value, certain: bool, origin: Option<EventOrigin>) {
    if record.event.occurrence().is_some() { return; }
    let object = detail.as_object_mut().expect("typed document detail is an object");
    object.insert("certain".into(), certain.into());
    // Supporting evidence reaches only a template that declares it; a migrated
    // template writes its explanation from typed facts instead of this prose.
    let declares = |field: &str| declares_detail(code, field);
    for (name, value) in [
        ("data_location", serde_json::to_value(&record.data_location)),
        ("grants_needed", serde_json::to_value(&record.grants_needed)),
        ("schema_default", serde_json::to_value(&record.schema_default)),
    ] {
        let value = value.expect("diagnostic evidence serializes");
        if !value.is_null() && declares(name) { object.insert(name.into(), value); }
    }
    if let Some(hint) = &record.hint && declares("hint") { object.insert("hint".into(), hint.clone().into()); }
    if !record.notes.is_empty() && declares("notes") { object.insert("notes".into(), serde_json::json!(record.notes)); }
    if let Some(reference) = &record.reference_details {
        if let Some(target) = &reference.reference && declares("reference") { object.entry("reference").or_insert_with(|| target.clone().into()); }
        // A reference template's `property` names a section key, not the construct.
        // A producer that names the construct as `construct` keeps `property` for the authored key.
        if let Some(construct) = &reference.construct && declares("property") && !template_owns_reference_evidence(code)
            && !object.contains_key("construct")
        { object.entry("property").or_insert_with(|| construct.clone().into()); }
        if declares("reference_details") {
            let mut value = serde_json::json!({
                "reason": reference.reason, "construct": reference.construct,
                "reference": reference.reference, "failure": reference.failure,
                "base": reference.base, "resolved": reference.resolved,
                "searched": reference.searched, "suggestions": reference.suggestions,
            });
            value.as_object_mut().expect("reference evidence is an object").retain(|_, value| !value.is_null());
            object.insert("reference_details".into(), value);
        }
    }
    if let Some(expected) = &record.expected_type && declares("expected_type") { object.insert("expected_type".into(), expected.clone().into()); }
    if let Some(actual) = &record.actual_type && declares("actual_type") { object.insert("actual_type".into(), actual.clone().into()); }
    let severity = match record.severity {
        Severity::Error => EventSeverity::Error,
        Severity::Warning => EventSeverity::Warn,
        Severity::Info => EventSeverity::Info,
    };
    let at = record.event.pending_facts().map_or_else(Utc::now, |facts| facts.at);
    let mut facts = EventFacts::new(code.parse().expect("registered typed document classification"), detail, severity, at)
        .expect("typed document facts serialize");
    facts.severity_override = Some(severity);
    facts.origin = Some(origin.unwrap_or_else(|| match facts.classification.type_segment() {
        "internal" => EventOrigin::Internal,
        "system" => EventOrigin::Environment,
        "parameters" if facts.detail().get("via").and_then(Value::as_str) == Some("caller") => EventOrigin::Caller,
        _ => EventOrigin::Author,
    }));
    facts.disposition = Some(if facts.classification.type_segment() == "internal" { EventDisposition::Unrecoverable } else { EventDisposition::Correctable });
    if let Some(pending) = record.event.pending_facts() {
        facts.origin = origin.or(pending.origin).or(facts.origin);
        facts.disposition = pending.disposition.or(facts.disposition);
        facts.retry_at = pending.retry_at;
    }
    facts.location = record.source.as_ref().and_then(location);
    facts.related = related(record);
    facts.trail = trail(record);
    let evidence = evidence(record, code, facts.detail());
    let occurrence = EventOccurrence::new(facts).expect("document events carry action metadata").with_evidence(evidence);
    record.event.get_or_init(|| occurrence);
}

/// Whether the embedded template selected for `code` declares the top-level
/// `detail.<field>`. Reads only the selected template's frontmatter, once per
/// template, so a runtime capture never prepares the catalog. A template whose
/// declaration cannot be read admits every field, leaving the verdict to the
/// template's own validation.
pub(crate) fn declares_detail(code: &str, field: &str) -> bool {
    use std::sync::OnceLock;
    static DECLARED: OnceLock<Vec<OnceLock<Option<Vec<String>>>>> = OnceLock::new();
    let sources = super::catalog::embedded_sources();
    let Some(index) = sources.iter().enumerate()
        .filter(|(_, (prefix, _))| code == *prefix || code.strip_prefix(*prefix).is_some_and(|rest| rest.starts_with('/')))
        .max_by_key(|(_, (prefix, _))| prefix.len()).map(|(index, _)| index)
    else { return true; };
    let declared = DECLARED.get_or_init(|| sources.iter().map(|_| OnceLock::new()).collect());
    declared[index].get_or_init(|| declared_detail_fields(sources[index].1))
        .as_ref().is_none_or(|fields| fields.iter().any(|declared| declared == field))
}

fn declared_detail_fields(source: &str) -> Option<Vec<String>> {
    let body = source.strip_prefix("---\n").or_else(|| source.strip_prefix("---\r\n"))?;
    let end = body.find("\n---").map(|end| end + 1)?;
    let frontmatter: Value = serde_yaml_ng::from_str(&body[..end]).ok()?;
    let detail = frontmatter.get("$schema")?.get("detail")?.as_object()?;
    Some(detail.keys().filter(|key| !key.starts_with('$')).cloned().collect())
}

/// A diagnostic can prove a file without proving an authored position.
pub fn location(source: &DiagnosticSource) -> Option<EventLocation> {
    Some(EventLocation {
        file: biscuit_file::to_forward_slash_string(source.file.as_deref()?),
        line: source.line.and_then(NonZeroUsize::new),
        column: source.column.and_then(NonZeroUsize::new),
        section: source.section.clone(),
    })
}

/// Update placement after an enclosing wrapper changes the primary site or trail.
/// Supporting sites from the original producer survive enclosing placement.
/// An unchanged placement keeps the existing attachment and its finished message.
pub fn refresh(record: &mut Diagnostic) {
    let Some(occurrence) = record.event.occurrence() else { return; };
    let proposed = record.source.as_ref().and_then(location);
    let location = occurrence.placement_location(proposed.clone());
    let trail = trail(record);
    let mut retained_related = occurrence.facts().related.clone();
    for site in related(record) {
        if !retained_related.contains(&site) { retained_related.push(site); }
    }
    let related = retained_related;
    let mut evidence = evidence(record, occurrence.facts().classification.as_str(), occurrence.facts().detail());
    if location != proposed {
        let descriptions = evidence.descriptions;
        evidence = occurrence.evidence().clone();
        for description in descriptions {
            if !evidence.descriptions.contains(&description) { evidence.descriptions.push(description); }
        }
    }
    if occurrence.facts().location == location && occurrence.facts().trail == trail && occurrence.facts().related == related
        && occurrence.evidence().excerpt == evidence.excerpt && occurrence.evidence().source == evidence.source && occurrence.evidence().notes == evidence.notes
        && occurrence.evidence().descriptions == evidence.descriptions
        && occurrence.evidence().reference_details == evidence.reference_details && occurrence.evidence().data_location == evidence.data_location
        && occurrence.evidence().inserted == evidence.inserted
    {
        // A capture added to an unchanged placement is evidence only: the
        // finished message and the frozen sources stay shared.
        if !same_captures(occurrence.evidence(), &evidence) {
            record.event = occurrence.clone().with_evidence(evidence).into();
        }
        return;
    }
    let captures_differ = !same_captures(occurrence.evidence(), &evidence);
    let placed = occurrence.with_placement(location, trail, related, evidence.clone());
    record.event = if captures_differ && placed.facts().location == proposed && same_captures(placed.evidence(), occurrence.evidence()) {
        placed.with_evidence(evidence)
    } else {
        placed
    }.into();
}

fn same_captures(held: &crate::findings::DiagnosticDisplay, new: &crate::findings::DiagnosticDisplay) -> bool {
    let same = |left: &Option<std::sync::Arc<super::source::CapturedSite>>, right: &Option<std::sync::Arc<super::source::CapturedSite>>| match (left, right) {
        (Some(left), Some(right)) => std::sync::Arc::ptr_eq(left, right) || left == right,
        (None, None) => true,
        _ => false,
    };
    same(&held.captured, &new.captured)
        && held.captured_related.len() == new.captured_related.len()
        && held.captured_related.iter().zip(&new.captured_related).all(|(left, right)| same(left, right))
}

fn related(record: &Diagnostic) -> Vec<EventRelated> {
    record.related.iter().filter_map(|related| location(&related.source).map(|location| EventRelated {
        location, note: related.message.clone(),
    })).collect()
}

fn trail(record: &Diagnostic) -> Vec<EventTrailFrame> {
    record.trail.frames().iter().map(|frame| match frame {
        TrailFrame::Included { file, line } => EventTrailFrame::Included {
            file: file.document_path().map(|file| biscuit_file::to_forward_slash_string(&file)),
            line: line.and_then(NonZeroUsize::new),
        },
        TrailFrame::Iteration { collection, position } => EventTrailFrame::Iteration {
            collection: collection.clone(),
            label: match position {
                IterationPosition::Index(index) => EventTrailLabel::Index(usize::try_from(*index).expect("iteration index fits the source collection")),
                IterationPosition::Key(key) => EventTrailLabel::Name(key.clone()),
            },
        },
        TrailFrame::Host { host, label, property, source } => {
            let location = source.as_ref().and_then(location);
            match *host {
                "group" => EventTrailFrame::Group { label: label.clone(), property: property.clone(), location },
                "sequence" => EventTrailFrame::Sequence { label: label.clone(), property: property.clone(), location },
                _ => EventTrailFrame::Task { label: label.clone(), property: property.clone(), location },
            }
        }
    }).collect()
}

fn evidence(record: &Diagnostic, code: &str, detail: &Value) -> crate::findings::DiagnosticDisplay {
    let mut evidence = record.display.clone();
    evidence.captured = record.captured().cloned();
    evidence.source = record.source.clone();
    evidence.reference_details = record.reference_details.clone();
    evidence.data_location = record.data_location.clone();
    evidence.trail = record.trail.clone();
    evidence.inserted = record.source.as_ref().is_some_and(|source| source.inserted);
    if template_owns_reference_evidence(code) {
        // The template writes the remedy and the resolver's lists from the
        // facts. Only nearby files a terminal lists after capture (see
        // `add_terminal_file_suggestions`) stay as display evidence, since
        // the frozen facts cannot gain them.
        evidence.notes.clear();
        evidence.reference_details = record.reference_details.as_ref()
            .and_then(|details| details.suggestions.clone())
            .filter(|_| detail.get("suggestions").is_none())
            .map(|suggestions| crate::findings::ReferenceDetails { suggestions: Some(suggestions), ..Default::default() });
        return evidence;
    }
    if template_states_all_evidence(code) { evidence.notes.clear(); }
    if template_owns_remedy(code) { return evidence; }
    for note in record.hint.iter().chain(&record.notes) {
        if !evidence.notes.contains(note) { evidence.notes.push(note.clone()); }
    }
    evidence
}

/// The migrated families whose templates write the remedy from typed facts,
/// so a producer's hint and notes would repeat it beneath the message.
fn template_owns_remedy(code: &str) -> bool {
    matches!(code.split('/').next(), Some("data" | "directive" | "code-block" | "heading" | "style" | "body" | "command" | "changes" | "output" | "sequence" | "lifecycle" | "loop" | "agent" | "session" | "shell" | "system" | "internal"))
}

/// The execution families whose templates state every supporting sentence
/// from typed facts (a command's stderr, an operating-system message, the
/// rules that would approve a command), so no display note reaches their
/// evidence.
fn template_states_all_evidence(code: &str) -> bool {
    matches!(code.split('/').next(), Some("shell" | "system" | "internal"))
}

/// The reference families whose templates own every generated supporting
/// sentence: hints, notes, and resolver rows never reach their evidence.
pub(crate) fn template_owns_reference_evidence(code: &str) -> bool {
    matches!(code.split('/').next(), Some("transclude" | "link" | "image"))
}
