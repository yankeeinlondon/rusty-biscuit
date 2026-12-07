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
    // Only the type and value templates place a refusal inside the value;
    // an unknown or removed key is named by `property` alone.
    if let Some(pointer) = &drop.pointer
        && matches!(code, "parameters/invalid-type" | "parameters/invalid-value")
    {
        detail["pointer"] = pointer.clone().into();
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

/// Where `document`'s own frontmatter (a YAML document's root) wrote the
/// value of top-level `property`, with its authored line, read from the text
/// the run already loaded; `None` when the value is not written there.
#[must_use]
pub fn authored_value_site(
    document: &ResolvedCompositionSource,
    property: &str,
) -> Option<(DiagnosticSource, Option<DiagnosticExcerpt>)> {
    authored_value_sites(document, [property]).remove(property)
}

/// The authored value sites of one document, sharing its lexical and line
/// indexes across every requested property. Properties not written in the
/// source are absent from the result.
#[must_use]
pub fn authored_value_sites<'a>(
    document: &ResolvedCompositionSource,
    properties: impl IntoIterator<Item = &'a str>,
) -> std::collections::BTreeMap<String, (DiagnosticSource, Option<DiagnosticExcerpt>)> {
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
    // One shared copy of the document for every site this call captures.
    let retained = std::cell::LazyCell::new(|| std::sync::Arc::<str>::from(text));
    properties.into_iter().filter_map(|property| {
        let offset = span.start + index.value_offset(&[YamlPathSegment::Key(property.to_string())])?;
        let (line, column) = positions.position(offset)?;
        let file = Some(document.resolved_path.clone());
        let excerpt = DiagnosticExcerpt::at_offset(file.clone(), text, offset, line, column).map(|excerpt| {
            if plain_yaml {
                let site = darkmatter::user_events::source::CapturedSite::data_text(file.clone(), std::sync::Arc::clone(&retained), offset..offset);
                excerpt.with_site(site)
            } else {
                excerpt.retaining(&retained, offset..offset)
            }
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
