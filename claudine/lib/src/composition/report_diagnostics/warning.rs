//! Report records for the warnings of a composition that goes on.

use std::path::Path;

use darkmatter::findings::{Diagnostic, DiagnosticExcerpt, DiagnosticSource, Severity};
use darkmatter::markdown::compose::ComposeWarning;
use darkmatter::markdown::compose::report_diagnostics::warning_diagnostics;
use darkmatter::markdown::schemas::SCHEMA_INVALID_TRIGGER_CODE;

use biscuit_file::SourcePositions;
use biscuit_file::yaml::{YamlLocations, YamlPathSegment};

use crate::composition::{DroppedOptional, DroppedOptionalSource, DroppedOptionalStage, ResolvedCompositionSource, TriggerWarning, is_yaml_source};

/// The code of an optional value the schema refused and the run discarded.
pub const OPTIONAL_DROPPED: &str = "composition.optional_dropped";
/// The hint of a skipped schema trigger.
pub const TRIGGER_WARNING_HINT: &str = "fix or remove the trigger file; a real run skips it with this warning";

/// The warning of `drop` in `document`. A value the document wrote is
/// located at `authored` when the caller proved where (with the authored
/// line when it holds it); a caller's or a composed value names the
/// document alone.
#[must_use]
pub fn dropped_optional_diagnostic(
    document: &Path,
    drop: &DroppedOptional,
    authored: Option<(DiagnosticSource, Option<DiagnosticExcerpt>)>,
) -> Diagnostic {
    let (source, excerpt) = match authored {
        Some(located) if drop.source == DroppedOptionalSource::Frontmatter => located,
        _ => (DiagnosticSource::file_only(Some(document.to_path_buf())), None),
    };
    let mut record = Diagnostic::actionable(
        OPTIONAL_DROPPED,
        Severity::Warning,
        drop.message(),
        format!("give `{}` a value its schema accepts, or remove it", drop.property),
    )
    .with_source(source)
    .with_excerpt(excerpt);
    use simplified_schema::{FileReferenceDiagnostic, ValidationProblemCode};
    let code = match drop.code {
        ValidationProblemCode::TypeMismatch => "parameters/invalid-type",
        ValidationProblemCode::InvalidFileReference => match drop.file_reference.as_ref() {
            Some(FileReferenceDiagnostic::NoMatch { .. }) => "parameters/missing-file",
            Some(FileReferenceDiagnostic::ResolutionFailed { failure, .. }) => match failure {
                biscuit_file::ResolutionFailure::NoMatch => "parameters/missing-file",
                biscuit_file::ResolutionFailure::Io => "system/file/not-readable",
                biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext
                | biscuit_file::ResolutionFailure::UnsupportedRemote => "parameters/malformed-path",
            },
            Some(FileReferenceDiagnostic::InvalidSyntax { .. }) | None => "parameters/malformed-path",
        },
        ValidationProblemCode::MissingRequired => "parameters/missing",
        ValidationProblemCode::ConstraintViolation | ValidationProblemCode::KindCheck => "parameters/invalid-value",
        ValidationProblemCode::UnknownKey | ValidationProblemCode::NearMissKey => "parameters/unknown",
        ValidationProblemCode::RemovedKey => "parameters/removed",
    };
    let mut detail = serde_json::json!({
        "reason": darkmatter::user_events::document_schema::problem_reason(drop.code),
        "property": drop.property, "consequence": "dropped",
        "stage": match drop.stage {
            DroppedOptionalStage::PreValidation => "pre_validation",
            DroppedOptionalStage::Composition => "composition",
            DroppedOptionalStage::PostShellExpansion => "post_shell_expansion",
        },
        "via": match drop.source {
            DroppedOptionalSource::Frontmatter => "frontmatter",
            DroppedOptionalSource::Override => "caller",
            DroppedOptionalSource::Composed => "composition",
        },
    });
    // A SimplifiedSchema keyword's refusal is typed; otherwise the validator's
    // own wording is quoted where no typed operand states the rule.
    if let Some(fault) = &drop.keyword {
        detail["keyword"] = darkmatter::user_events::document_schema::keyword_facts(fault);
    } else if matches!(drop.code, ValidationProblemCode::TypeMismatch | ValidationProblemCode::ConstraintViolation) && !drop.reason.is_empty() {
        detail["validator_message"] = drop.reason.clone().into();
    }
    // `property` is the discarded value; what failed inside it is these.
    if let Some(pointer) = &drop.pointer {
        detail["pointer"] = pointer.clone().into();
    }
    if drop.code == ValidationProblemCode::UnknownKey && !drop.offending_properties.is_empty() {
        detail["offending_properties"] = drop.offending_properties.clone().into();
    }
    if let Some(candidate) = &drop.suggestion {
        detail["suggestions"] = serde_json::json!([candidate]);
    }
    if let Some(replacement) = &drop.replacement {
        detail["replacement"] = replacement.clone().into();
    }
    if let Some(reference) = &drop.file_reference {
        let raw = match reference {
            FileReferenceDiagnostic::InvalidSyntax { raw } | FileReferenceDiagnostic::NoMatch { raw, .. }
            | FileReferenceDiagnostic::ResolutionFailed { raw, .. } => raw,
        };
        detail["reference"] = raw.clone().into();
        detail["failure"] = darkmatter::markdown::errors::resolution_failure_name(reference.resolution_failure()).into();
    }
    darkmatter::user_events::document::attach(&mut record, code, detail, true);
    record
}

/// Where `document`'s own frontmatter (a YAML document's root) wrote
/// top-level `property`, with its authored site ([`authored_value_sites`]),
/// read from the text the run already loaded; `None` when the property is
/// not written there.
#[must_use]
pub fn authored_value_site(
    document: &ResolvedCompositionSource,
    property: &str,
) -> Option<(DiagnosticSource, Option<DiagnosticExcerpt>)> {
    authored_value_sites(document, [property]).remove(property)
}

/// The authored site of each requested top-level property of one document,
/// cut from one shared copy of its text. The site is the whole property,
/// its key through the end of its value, so a mapping, a list, and a block
/// scalar mark every line they span. The location is where the value starts
/// when that is on the key's line, and the key otherwise. Properties not
/// written in the source are absent from the result.
#[must_use]
pub fn authored_value_sites<'a>(
    document: &ResolvedCompositionSource,
    properties: impl IntoIterator<Item = &'a str>,
) -> std::collections::BTreeMap<String, (DiagnosticSource, Option<DiagnosticExcerpt>)> {
    use darkmatter::user_events::source::CapturedSite;

    let text = document.original_text.as_str();
    let plain_yaml = is_yaml_source(&document.resolved_path);
    let span = if plain_yaml {
        0..text.len()
    } else {
        let Ok(Some(block)) = biscuit_file::frontmatter::extract_frontmatter_block(text) else { return Default::default() };
        block.yaml_span
    };
    let index = YamlLocations::new(&text[span.clone()]);
    let positions = SourcePositions::new(text);
    let retained = std::cell::LazyCell::new(|| std::sync::Arc::<str>::from(text));
    properties.into_iter().filter_map(|property| {
        let file = Some(document.resolved_path.clone());
        let path = simplified_schema::PropertyPath::from_segments([property.to_string()]).ok()?;
        let site = if plain_yaml {
            CapturedSite::data_property(file.clone(), std::sync::Arc::clone(&retained), &path)
        } else {
            CapturedSite::frontmatter_property(file.clone(), std::sync::Arc::clone(&retained), &path)
        };
        let value = index.value_offset(&[YamlPathSegment::Key(property.to_string())])
            .and_then(|offset| Some((span.start + offset, positions.position(span.start + offset)?)));
        let (offset, (line, column)) = match (&site, value) {
            (Some(site), Some(value)) if value.1.0 == site.line() => value,
            (Some(site), _) => (site.marked().start, positions.position(site.marked().start)?),
            (None, value) => value?,
        };
        let excerpt = DiagnosticExcerpt::at_offset(file.clone(), text, offset, line, column).map(|excerpt| match site {
            Some(site) => excerpt.with_site(Some(site.with_caret(offset))),
            // A property the position map cannot resolve keeps its line.
            None if plain_yaml => excerpt.with_site(CapturedSite::data_text(file.clone(), std::sync::Arc::clone(&retained), offset..offset)),
            None => excerpt.retaining(&retained, offset..offset),
        });
        Some((property.to_string(), (DiagnosticSource::at(file, line, column), excerpt)))
    }).collect()
}

/// The warning of a schema trigger discovery skipped as invalid, at the
/// trigger's file when it has one.
#[must_use]
pub fn trigger_warning_diagnostic(warning: &TriggerWarning) -> Diagnostic {
    let mut record = Diagnostic::actionable(
        SCHEMA_INVALID_TRIGGER_CODE,
        Severity::Warning,
        warning.message.clone(),
        TRIGGER_WARNING_HINT,
    );
    record.event = warning.event.clone();
    match warning.source.path() {
        Some(path) => record.with_source(DiagnosticSource::file_only(Some(path.to_path_buf()))),
        None => record,
    }
}

/// Darkmatter's records for a composition's `warnings`, except a skipped
/// trigger, which the invocation reports once through its trigger record
/// ([`trigger_warning_diagnostic`]).
/// A migrated warning keeps Darkmatter's shared event occurrence, including
/// its observation time and prepared message; projection never observes it again.
#[must_use]
pub fn composition_warning_diagnostics(warnings: &[ComposeWarning]) -> Vec<Diagnostic> {
    warning_diagnostics(warnings.iter().filter(|warning| warning.invalid_trigger_source().is_none()))
}

/// A task whose provider must be supplied at execution time. The caller
/// keeps the task heading or trail; `property` is its authored address.
#[must_use]
pub fn agent_advisory_diagnostic(
    advisory: crate::composition::sequence::preflight::providers::AgentAdvisory,
    document: &Path,
    property: &str,
) -> Diagnostic {
    let mut record = Diagnostic::actionable(
        advisory.code(), Severity::Warning, advisory.message(),
        "Supply an agent in the caller or target document.",
    );
    record.detail = Some(serde_json::json!({
        "source_path": biscuit_file::to_forward_slash_string(document),
        "property": property,
    }));
    darkmatter::user_events::document::attach(&mut record, "agent/missing", serde_json::json!({
        "reason": advisory.token(), "property": property,
    }), false);
    record
}
