//! Typed schema, list, and heading verdicts attached after source placement.

use std::error::Error;

use serde_json::{Value, json};
use simplified_schema::{SchemaError, ValidationEvidence, ValidationProblem, ValidationProblemCode};

use crate::findings::{Diagnostic, DiagnosticSource};
use crate::markdown::compose::{Supplier, SupplySite};
use crate::markdown::compose::expression::SchemaDefaultOrigin;
use crate::markdown::lists::{ListError, ListErrorCode, ListReason};
use crate::markdown::normalize::{NormalizationError, StructureIssueKind};

use super::document::attach;

/// A document value's validator verdict. The schema is the authority; no value
/// is evaluated or read to prepare the event.
pub fn validation_problem(record: &mut Diagnostic, problem: &ValidationProblem, certain: bool) {
    validation_problem_with_supplier(record, problem, None, certain);
}

/// A validator problem's evidence from the host that checked the input.
#[derive(Debug, Clone, Default)]
pub struct ValidationProblemSite {
    /// The independently proved source for this problem.
    pub source: Option<DiagnosticSource>,
    /// The operation that supplied the value when known.
    pub supply: Option<SupplySite>,
    /// Who supplied it, independently of the operation.
    pub origin: Option<super::EventOrigin>,
}

impl ValidationProblemSite {
    pub(crate) fn from_supplier(source: Option<DiagnosticSource>, supplier: Option<&Supplier>) -> Self {
        let written = supplier.and_then(Supplier::at).map(|(file, span)| {
            DiagnosticSource::at(Some(file.to_path_buf()), span.line(), span.column())
        });
        Self { source: written.or(source), supply: supplier.map(Supplier::site), origin: supplier.map(Supplier::origin) }
    }
}

/// Project the host's retained problems in order. The first supplies the
/// aggregate's classification, primary property, and source. One surviving
/// problem already has its own record and needs no aggregate list.
pub fn validation_problems<'a>(
    record: &mut Diagnostic,
    problems: impl IntoIterator<Item = (&'a ValidationProblem, ValidationProblemSite)>,
    certain: bool,
) {
    let problems: Vec<_> = problems.into_iter().collect();
    let Some((first, site)) = problems.first() else { return };
    // Keep the aggregate's existing human explanation even when filtering
    // left one problem in the row.
    let reason = problems.iter().map(|(problem, _)| {
        let property = property_pointer(problem);
        if property.is_empty() { problem.message.clone() } else { format!("{property}: {}", problem.message) }
    }).collect::<Vec<_>>().join("; ");
    let mut aggregate = serde_json::Map::from_iter([("reason".into(), reason.into())]);
    if problems.len() > 1 {
        aggregate.insert("validation_problems".into(), Value::Array(validation_summaries(&problems)));
    }
    if let Some(event) = record.event.occurrence() {
        record.event = event.with_detail_fields(aggregate).into();
        return;
    }
    record.source.clone_from(&site.source);
    record.schema_default = first.default.as_ref().map(Into::into);
    let (code, mut detail) = validation_detail(first, site.supply);
    detail.as_object_mut().expect("typed validation object").extend(aggregate);
    super::document::attach_with_origin(record, code, detail, certain, site.origin);
}

/// Keep a report's independently selected event and add the cohort it
/// represents to the lifecycle reader. The other reports retain their own
/// classification and source.
pub fn retain_validation_problems(
    record: &mut Diagnostic,
    problems: &[(&ValidationProblem, ValidationProblemSite)],
) {
    let Some(event) = record.event.occurrence() else { return };
    if problems.len() < 2 || event.facts().detail().get("validation_problems").is_some() {
        return;
    }
    let fields = serde_json::Map::from_iter([(
        "validation_problems".into(), Value::Array(validation_summaries(problems)),
    )]);
    record.event = event.with_detail_fields(fields).into();
}

fn validation_summaries(problems: &[(&ValidationProblem, ValidationProblemSite)]) -> Vec<Value> {
    problems.iter().map(|(problem, site)| {
        let (code, mut detail) = validation_detail(problem, site.supply);
        detail["code"] = code.into();
        if let Some(origin) = site.origin { detail["origin"] = json!(origin); }
        if let Some(mut location) = site.source.as_ref().and_then(super::document::location) {
            if problem.default.is_some() || problem.caller_file.is_some() {
                location.line = None;
                location.column = None;
                location.section = None;
            }
            detail["location"] = json!(location);
        }
        if let Some(hint) = &problem.hint { detail["hint"] = hint.clone().into(); }
        if let Some(arm) = problem.arm_index { detail["arm_index"] = arm.into(); }
        if !problem.offending_properties.is_empty() {
            detail["offending_properties"] = json!(problem.offending_properties);
        }
        if let Some(default) = &problem.default {
            let origin = SchemaDefaultOrigin::from(default);
            let mut schema_default = json!({"path": origin.path, "schema_location": origin.schema_location});
            if let Some(file) = origin.schema_file {
                schema_default["schema_file"] = biscuit_file::to_forward_slash_string(&file).into();
            }
            detail["schema_default"] = schema_default;
        }
        match &problem.evidence {
            Some(ValidationEvidence::MinimumItems(limit)) => detail["minimum_items"] = (*limit).into(),
            Some(ValidationEvidence::MinimumNumber(limit)) => detail["minimum"] = limit.clone(),
            Some(ValidationEvidence::Pattern(pattern)) => detail["pattern"] = pattern.clone().into(),
            Some(ValidationEvidence::UnionMissingRequired(name)) => detail["missing_key"] = name.clone().into(),
            Some(ValidationEvidence::UnionTypeMismatch) => detail["union_type_mismatch"] = true.into(),
            Some(ValidationEvidence::UnionScalarRejections(arms)) => {
                use simplified_schema::validation::ScalarRejection;
                let rules = arms.iter().enumerate().flat_map(|(arm, rules)| rules.iter().map(move |rule| match rule {
                    ScalarRejection::Type(expected) => json!({"arm":arm,"kind":"type","expected_type":expected}),
                    ScalarRejection::MinimumNumber(limit) => json!({"arm":arm,"kind":"minimum","minimum":limit}),
                    ScalarRejection::Pattern(pattern) => json!({"arm":arm,"kind":"pattern","pattern":pattern}),
                }));
                detail["union_rules"] = Value::Array(rules.collect());
            }
            _ => {}
        }
        detail
    }).collect()
}

/// A supplied value carries the operation and authored location its producer proved.
/// A declared property description stays with the diagnostic it explains.
pub fn validation_problem_with_supplier(
    record: &mut Diagnostic,
    problem: &ValidationProblem,
    supplier: Option<&Supplier>,
    certain: bool,
) {
    let site = ValidationProblemSite::from_supplier(record.source.clone(), supplier);
    let (code, detail) = validation_detail(problem, site.supply);
    if let Some(description) = &problem.description
        && !description.trim().is_empty() && !record.display.descriptions.contains(description)
    {
        record.display.descriptions.push(description.clone());
    }
    if record.schema_default.is_none() {
        record.schema_default = problem.default.as_ref().map(Into::into);
    }
    let mut placed = record.clone();
    placed.source = site.source;
    if placed.source != record.source {
        placed.display.excerpt = None;
        placed.display.captured = None;
    }
    // A supplier proven to have written the value shows its own text.
    if let Some(captured) = supplier.and_then(Supplier::captured) {
        placed.display.captured = Some(std::sync::Arc::clone(captured));
    }
    super::document::attach_with_origin(&mut placed, code, detail, certain, site.origin);
    record.event = if supplier.and_then(Supplier::at).is_some() {
        placed.event.occurrence().expect("the supplier's typed event").pin_location().into()
    } else { placed.event };
}

fn validation_detail(problem: &ValidationProblem, supply: Option<SupplySite>) -> (&'static str, Value) {
    let default_failure = matches!(problem.evidence, Some(ValidationEvidence::DefaultPreparationFailed));
    let code = if default_failure { "schema/malformed" } else { match problem.code {
        ValidationProblemCode::MissingRequired => "parameters/missing",
        ValidationProblemCode::TypeMismatch => "parameters/invalid-type",
        ValidationProblemCode::ConstraintViolation | ValidationProblemCode::KindCheck => "parameters/invalid-value",
        ValidationProblemCode::UnknownKey | ValidationProblemCode::NearMissKey => "parameters/unknown",
        ValidationProblemCode::RemovedKey => "parameters/removed",
        ValidationProblemCode::InvalidFileReference => match problem.file_reference.as_ref() {
            Some(simplified_schema::FileReferenceDiagnostic::InvalidSyntax { .. }) => "parameters/malformed-path",
            Some(simplified_schema::FileReferenceDiagnostic::NoMatch { .. }) => "parameters/missing-file",
            Some(simplified_schema::FileReferenceDiagnostic::ResolutionFailed { failure, .. }) => {
                match failure {
                    biscuit_file::ResolutionFailure::NoMatch => "parameters/missing-file",
                    biscuit_file::ResolutionFailure::Io => "system/file/not-readable",
                    biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext
                    | biscuit_file::ResolutionFailure::UnsupportedRemote => "parameters/malformed-path",
                }
            }
            None => "parameters/malformed-path",
        },
    } };
    let mut detail = json!({ "reason": problem.message, "property": property_pointer(problem) });
    if let Some(supplier) = supply { detail["via"] = supplier.as_str().into(); }
    else if problem.default.is_some() || default_failure { detail["via"] = "schema-default".into(); }
    else if problem.caller_file.is_some() { detail["via"] = "caller".into(); }
    else if problem.line.is_some() || problem.code == ValidationProblemCode::MissingRequired { detail["via"] = "frontmatter".into(); }
    if let Some(path) = &problem.schema_path { detail["schema_path"] = path.as_pointer_string().into(); }
    if let Some(simplified_schema::ValidationEvidence::NearMissKey { candidate }) = &problem.evidence {
        detail["suggestions"] = json!([candidate]);
    }
    if let Some(reference) = &problem.file_reference {
        let raw = match reference {
            simplified_schema::FileReferenceDiagnostic::InvalidSyntax { raw }
            | simplified_schema::FileReferenceDiagnostic::ResolutionFailed { raw, .. }
            | simplified_schema::FileReferenceDiagnostic::NoMatch { raw, .. } => raw,
        };
        detail["reference"] = raw.clone().into();
        detail["failure"] = crate::markdown::errors::resolution_failure_name(reference.resolution_failure()).into();
    }
    (code, detail)
}

pub(crate) fn property_pointer(problem: &ValidationProblem) -> String {
    let mut property = problem.path.clone();
    if let Some(name) = problem.property.as_ref().or(problem.offending_property.as_ref()) {
        property.push('/');
        property.push_str(&name.replace('~', "~0").replace('/', "~1"));
    }
    property
}

/// Schema definition failures retain their typed category independently of the
/// legacy `dm.schema.prepare` envelope.
pub fn schema_error(record: &mut Diagnostic, error: &SchemaError, certain: bool) {
    let Some(code) = schema_classification(error) else { return; };
    let mut detail = json!({ "reason": error.to_string() });
    schema_detail(error, &mut detail);
    let mut placed = record.clone();
    if placed.source.as_ref().is_none_or(|source| source.file.is_none()) {
        let file = match error {
            SchemaError::Io { path, .. } | SchemaError::NotASchemaDocument { path, .. }
            | SchemaError::UnsupportedJsonDialect { path, .. } | SchemaError::InvalidJsonSchema { path, .. }
            | SchemaError::SchemaDocument { path, .. } | SchemaError::CallableCatalog { path, .. }
            | SchemaError::ReferencedSchema { path, .. } | SchemaError::TriggerLoad { path, .. } => Some(path.clone()),
            SchemaError::SlotResult { slot, .. } | SchemaError::SlotReadRefused { slot, .. } => slot.origin.clone(),
            _ => None,
        };
        if let Some(file) = file { placed.source = Some(DiagnosticSource::file_only(Some(file))); }
    }
    attach(&mut placed, code, detail, certain);
    // A rejected file role belongs at its requesting declaration; a host
    // may prove that carrier after this file-only fallback.
    record.event = if placed.source != record.source && !matches!(error, SchemaError::NotASchemaDocument { .. }) {
        placed.event.occurrence().expect("the schema's typed event").pin_location().into()
    } else { placed.event };
}

/// Preserve the author's trigger label independently of its typed schema cause.
pub fn trigger_finding(record: &mut Diagnostic, finding: &simplified_schema::triggers::InvalidTriggerFinding, certain: bool) {
    schema_error(record, finding.cause(), certain);
    if let Some(name) = finding.name()
        && let Some(occurrence) = record.event.occurrence()
    {
        let fields = json!({"name": name}).as_object().expect("typed trigger label").clone();
        record.event = occurrence.with_detail_fields(fields).into();
    }
}

/// Independent definition problems become entries in their existing order.
pub fn schema_error_records(error: &SchemaError, base: &Diagnostic, certain: bool) -> Vec<Diagnostic> {
    match error {
        SchemaError::Aggregate { errors } if errors.is_empty() => {
            let mut record = base.clone();
            record.event = Default::default();
            attach(&mut record, "internal/bug", json!({"reason": "schema validation reported a failure without any problems"}), certain);
            vec![record]
        }
        SchemaError::Aggregate { errors } => errors.iter().flat_map(|error| schema_error_records(error, base, certain)).collect(),
        SchemaError::ReferencedSchema { path, source } | SchemaError::TriggerLoad { path, source } => {
            let mut record = base.clone();
            record.event = Default::default();
            record.source = Some(DiagnosticSource::file_only(Some(path.clone())));
            schema_error_records(source, &record, certain)
        }
        _ => {
            let mut record = base.clone();
            // Even an uninitialized cloned attachment shares its first observation.
            record.event = Default::default();
            record.message = error.to_string();
            schema_error(&mut record, error, certain);
            vec![record]
        }
    }
}

/// A list failure keeps its authored row and declaration while a typed cause
/// determines schema or expression classifications.
pub fn list_error(record: &mut Diagnostic, error: &ListError, certain: bool) {
    if record.event.occurrence().is_some() { return; }
    record.event = error.event().clone();
    let code = match error.code() {
        ListErrorCode::InvalidRoot => match error.reason() {
            Some(ListReason::Missing) => "list/missing",
            Some(ListReason::UnknownKey | ListReason::WrongRowsKey) => "list/unknown",
            Some(ListReason::Null | ListReason::WrongType) => "list/invalid-type",
            Some(ListReason::Blank | ListReason::Reserved | ListReason::Generated | ListReason::ExecutionOnly
                | ListReason::Unresolved | ListReason::Invalid) | None => "list/malformed",
        },
        ListErrorCode::InvalidName => match error.reason() {
            Some(ListReason::Missing) => "list/missing",
            Some(ListReason::Blank) => "list/empty",
            Some(ListReason::Null | ListReason::WrongType | ListReason::UnknownKey | ListReason::Reserved
                | ListReason::Generated | ListReason::ExecutionOnly | ListReason::Unresolved | ListReason::Invalid
                | ListReason::WrongRowsKey) | None => "list/invalid-type",
        },
        ListErrorCode::InvalidRow => "list/invalid-type",
        ListErrorCode::ReservedField | ListErrorCode::TemplateShell => "list/not-allowed",
        ListErrorCode::Requirement | ListErrorCode::State => "list/invalid-value",
        ListErrorCode::InvalidDeclaration => error.source().and_then(|cause| cause.downcast_ref::<SchemaError>())
            .and_then(schema_classification).unwrap_or("list/malformed"),
        ListErrorCode::TemplateExpression => {
            if let Some(cause) = error.source() {
                let records = crate::markdown::compose::report_diagnostics::error_diagnostics(cause);
                if let Some(event) = records.iter().find_map(Diagnostic::user_event) {
                    let mut detail = event.facts().detail().clone();
                    list_detail(error, &mut detail);
                    attach(record, event.facts().classification.as_str(), detail, certain);
                    return;
                }
            }
            let mut detail = json!({});
            list_detail(error, &mut detail);
            detail["reason"] = format!("the list template failure has no typed expression cause: {}", error.message()).into();
            attach(record, "internal/bug", detail, certain);
            return;
        }
        ListErrorCode::Cycle => "list/cycle",
        ListErrorCode::Depth => "list/runaway",
    };
    let mut detail = json!({});
    list_detail(error, &mut detail);
    if code.starts_with("list/") { detail["explanation"] = error.message().into(); }
    if let Some(cause) = error.source().and_then(|cause| cause.downcast_ref::<SchemaError>()) {
        detail["reason"] = cause.to_string().into();
        schema_detail(cause, &mut detail);
        // The list's authored pointer remains primary when its schema cause
        // names a property inside the referenced definition.
        detail["property"] = error.property().into();
    }
    attach(record, code, detail, certain);
}

fn list_detail(error: &ListError, detail: &mut Value) {
    detail["reason"] = error.reason().map_or_else(|| error.message().to_string(), |reason| reason.as_str().to_string()).into();
    detail["property"] = error.property().into();
    if let Some(file) = error.source_file() { detail["file"] = biscuit_file::to_forward_slash_string(file).into(); }
    if let Some(row) = error.row() { detail["row"] = row.into(); }
    if let Some(id) = error.id() { detail["id"] = id.into(); }
    if let Some(key) = error.key() { detail["key"] = key.into(); }
    if let Some(file) = error.document() { detail["document"] = biscuit_file::to_forward_slash_string(file).into(); }
    if !error.trail().is_empty() { detail["trail"] = json!(error.trail().iter().map(|file| biscuit_file::to_forward_slash_string(file)).collect::<Vec<_>>()); }
    if let Some(limit) = error.limit() { detail["limit"] = limit.into(); }
    match error.code() {
        ListErrorCode::Requirement => detail["position"] = "requirements".into(),
        ListErrorCode::State => detail["position"] = "state".into(),
        _ => {}
    }
}

/// The structural validator's issue order is also the report order.
pub fn normalization_records(error: &NormalizationError, base: &Diagnostic) -> Vec<Diagnostic> {
    match error {
        NormalizationError::LevelOverflow { target, affected_count, deepest_title, would_become } => {
            let mut record = base.clone();
            attach(&mut record, "heading/invalid-value", json!({
                "reason": error.to_string(), "name": deepest_title, "target": target.as_u8(),
                "count": affected_count, "would_become": would_become,
            }), true);
            vec![record]
        }
        NormalizationError::ValidationFailed(issues) if issues.is_empty() => {
            let mut record = base.clone();
            record.event = Default::default();
            attach(&mut record, "internal/bug", json!({"reason": "heading validation reported a failure without any problems"}), true);
            vec![record]
        }
        NormalizationError::ValidationFailed(issues) => issues.iter().map(|issue| {
            let mut record = base.clone();
            record.event = Default::default();
            record.message = issue.description.clone();
            if let Some(source) = record.source.as_mut() {
                source.line = (issue.line_number > 0).then_some(issue.line_number);
                source.column = None;
            }
            if let Some(suggestion) = &issue.suggestion { record.hint = Some(suggestion.clone()); }
            let code = match issue.kind {
                StructureIssueKind::MultipleH1 => "heading/conflict",
                StructureIssueKind::HierarchyViolation | StructureIssueKind::SkippedLevel | StructureIssueKind::LevelOverflow => "heading/invalid-value",
            };
            attach(&mut record, code, json!({ "reason": issue.description, "name": issue.heading_title, "position": issue.line_number }), true);
            record
        }).collect(),
    }
}

fn schema_classification(error: &SchemaError) -> Option<&'static str> {
    use SchemaError::*;
    Some(match error {
        Aggregate { errors } => return errors.first().and_then(schema_classification),
        ReferencedSchema { source, .. } | TriggerLoad { source, .. } | EmbeddedTriggerLoad { source, .. }
        | CompositionReference { source, .. } | ComposedMember { source, .. } => return schema_classification(source),
        Baseline { source: Some(source), .. } if matches!(source.as_ref(), UnresolvedSlots(_)) => "schema/not-allowed",
        SchemaDocument { source: Some(source), .. } | Baseline { source: Some(source), .. } => return schema_classification(source),
        UnresolvedSlots(_) => return None,
        SlotResolution(failure) => return match failure.error.as_ref() {
            simplified_schema::slots::SlotResolutionError::Schema(error) => schema_classification(error),
            simplified_schema::slots::SlotResolutionError::Canceled => None,
            simplified_schema::slots::SlotResolutionError::Refused(refused) => refused.first().map(|(_, refusal)| admission_classification(refusal)),
            simplified_schema::slots::SlotResolutionError::Failed(failed) => failed.first().map(|(_, failure)| {
                crate::markdown::compose::report_diagnostics::error_diagnostics(failure.error()).iter()
                    .find_map(Diagnostic::user_event).map_or("internal/bug", |event| event.facts().classification.as_str())
            }),
            _ => Some("internal/bug"),
        },
        SlotResult { kind, .. } => match kind {
            simplified_schema::SlotResultKind::Empty => "schema/empty",
            simplified_schema::SlotResultKind::WrongShape { .. } => "schema/invalid-type",
            simplified_schema::SlotResultKind::SuffixConflict(_) => "schema/conflict",
            simplified_schema::SlotResultKind::Inadmissible(_) | simplified_schema::SlotResultKind::PatternRejected(_)
            | simplified_schema::SlotResultKind::NotATypeDefinition(_) | simplified_schema::SlotResultKind::NestedSlot
            | simplified_schema::SlotResultKind::ReachableSlot | simplified_schema::SlotResultKind::LocalReference(_)
            | simplified_schema::SlotResultKind::InvalidExpansion(_) => "schema/malformed",
            _ => "internal/bug",
        },
        SlotReadRefused { refusal, .. } => admission_classification(refusal),
        RemoteUnsupported { .. } | BundleBoundary { .. } | TriggerForbiddenConstraint { .. }
        | UnsupportedMergeReference { .. } | UnionReference { .. } | TriggerSchemaReferenced { .. } => "schema/not-allowed",
        Unresolved { source, .. } => match source.resolution_failure() {
            biscuit_file::ResolutionFailure::NoMatch => "schema/missing-file",
            biscuit_file::ResolutionFailure::Io => "schema/not-readable",
            biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext
            | biscuit_file::ResolutionFailure::UnsupportedRemote => "schema/malformed-path",
        },
        NoMatch { .. } => "schema/missing-file",
        Io { source, .. } => if source.kind() == std::io::ErrorKind::NotFound { "schema/missing-file" } else { "schema/not-readable" },
        BareNameSiblingExists { .. } => "schema/malformed-path",
        UnknownNamedType { .. } | UnresolvedReference { .. } => "schema/unknown",
        ConstraintConflict { .. } | ConflictingDefaults { .. } | HostTriggerConflict(_)
        | TriggerCaseFoldCollision { .. } | TriggerMixedMapping { .. } => "schema/conflict",
        ReferenceCycle { .. } | ImportCycle { .. } | NonDescendingCycle { .. } | RecursiveDefault { .. }
        | TriggerPayloadCycle { .. } | ReferenceDepthExceeded { .. } => "schema/cycle",
        KindSelection { cause, .. } => match cause {
            simplified_schema::KindSelectionCause::Duplicate { .. } => "schema/conflict",
            simplified_schema::KindSelectionCause::RootUnreadable { .. } => "schema/not-readable",
            simplified_schema::KindSelectionCause::Reserved { code, .. } | simplified_schema::KindSelectionCause::Unavailable { code, .. } => {
                if *code == Some(crate::markdown::schemas::slots::codes::SLOT_NOT_ALLOWED_IN_KIND_CODE) { "schema/not-allowed" }
                else { "schema/malformed" }
            },
        },
        Grammar { .. } | Convert { .. } | NotASchemaDocument { .. } | UnsupportedJsonDialect { .. }
        | InvalidJsonSchema { .. } | SchemaDocument { source: None, .. } | CallableCatalog { .. }
        | Baseline { source: None, .. } | BuildValidator { .. } | FrontmatterShape { .. }
        | InvalidCompositionTarget { .. } | InvalidExample { .. } | TriggerMatch { .. } | TriggerRenamed { .. }
        | TriggerEnvelopeYaml { .. } | TriggerVacuousMatch | EmbeddedBundle { .. }
        | TriggerPayloadNotMergeable { .. } | TriggerPayloadCompile { .. } | InvalidDefault { .. } => "schema/malformed",
    })
}

fn schema_detail(error: &SchemaError, detail: &mut Value) {
    use SchemaError::*;
    match error {
        ReferencedSchema { path, source } | TriggerLoad { path, source } => {
            detail["file"] = biscuit_file::to_forward_slash_string(path).into();
            schema_detail(source, detail);
        }
        CompositionReference { source, .. } | ComposedMember { source, .. } | EmbeddedTriggerLoad { source, .. }
        | SchemaDocument { source: Some(source), .. } | Baseline { source: Some(source), .. } => schema_detail(source, detail),
        Grammar { property, .. } | Convert { property, .. } | TriggerForbiddenConstraint { property, .. }
        | ConflictingDefaults { property, .. } => detail["property"] = property.clone().into(),
        UnknownNamedType { name, site, .. } | ConstraintConflict { name, site, .. }
        | UnionReference { name, site, .. } | InvalidCompositionTarget { name, site, .. } => {
            detail["name"] = name.clone().into();
            detail["property"] = site.path.to_string().into();
        }
        Unresolved { reference, .. } | NoMatch { reference, .. } | RemoteUnsupported { reference, .. }
        | BundleBoundary { reference, .. } | BareNameSiblingExists { reference, .. }
        | TriggerSchemaReferenced { reference, .. } | InvalidExample { reference, .. } | RecursiveDefault { reference, .. }
        | UnresolvedReference { reference, .. } => detail["reference"] = reference.clone().into(),
        Io { path, source } => {
            detail["file"] = biscuit_file::to_forward_slash_string(path).into();
            detail["reason"] = format!("{error}: {source}").into();
        }
        NotASchemaDocument { path, .. } | UnsupportedJsonDialect { path, .. }
        | InvalidJsonSchema { path, .. } | CallableCatalog { path, .. } | SchemaDocument { path, .. } => {
            detail["file"] = biscuit_file::to_forward_slash_string(path).into();
        }
        SlotReadRefused { slot, .. } => detail["expression"] = slot.expression.clone().into(),
        SlotResult { slot, property, kind, .. } => {
            detail["expression"] = slot.expression.clone().into();
            if let Some(property) = property { detail["property"] = property.clone().into(); }
            if let simplified_schema::SlotResultKind::WrongShape { expected, found } = kind {
                detail["expected_type"] = (*expected).into();
                detail["actual_type"] = found.clone().into();
            }
        }
        ReferenceDepthExceeded { limit, .. } => detail["limit"] = (*limit).into(),
        InvalidDefault { path, pointer, .. } => {
            detail["property"] = path.to_string().into();
            detail["schema_path"] = pointer.clone().into();
        }
        _ => {}
    }
}

/// Project the typed failure of this particular slot. Pending and canceled
/// observations keep their existing bookkeeping contract.
pub fn slot_record(
    record: &mut Diagnostic,
    error: &SchemaError,
    slot: Option<&simplified_schema::simplified::Slot>,
    certain: bool,
) {
    let SchemaError::SlotResolution(failure) = error else {
        if !matches!(error, SchemaError::UnresolvedSlots(_)) { schema_error(record, error, certain); }
        return;
    };
    slot_resolution_record(record, &failure.error, slot, certain);
}

/// The same projection for a host retaining the resolution result directly.
pub fn slot_resolution_record(
    record: &mut Diagnostic,
    resolution: &simplified_schema::slots::SlotResolutionError,
    slot: Option<&simplified_schema::simplified::Slot>,
    certain: bool,
) {
    use simplified_schema::slots::SlotResolutionError;
    let matches = |candidate: &simplified_schema::simplified::Slot| slot.is_some_and(|slot| {
        slot.origin == candidate.origin && slot.span == candidate.span && slot.expression == candidate.expression
    });
    match resolution {
        SlotResolutionError::Refused(refused) => {
            let Some((slot, refusal)) = refused.iter().find(|(slot, _)| matches(slot)) else { return; };
            let code = admission_classification(refusal);
            attach(record, code, json!({ "reason": refusal.message, "expression": slot.expression }), certain);
        }
        SlotResolutionError::Failed(failed) => {
            let Some((slot, failure)) = failed.iter().find(|(slot, _)| matches(slot)) else { return; };
            if let Some(cycle) = failure.downcast_ref::<crate::markdown::schemas::slots::session::SlotCycle>() {
                attach(record, "schema/cycle", json!({ "reason": cycle.to_string(), "name": cycle.template, "expression": slot.expression }), certain);
            } else if let Some(expression) = failure.downcast_ref::<crate::markdown::compose::expression::ExpressionError>() {
                crate::markdown::compose::report_diagnostics::document_events::expression(record, expression, certain);
            } else if let Some(schema) = failure.downcast_ref::<SchemaError>() {
                schema_error(record, schema, certain);
            } else {
                attach(record, "internal/bug", json!({ "reason": format!("the slot failure has no typed document cause: {failure}"), "expression": slot.expression }), certain);
            }
        }
        SlotResolutionError::Schema(schema) => schema_error(record, schema, certain),
        SlotResolutionError::Canceled => {}
        _ => attach(record, "internal/bug", json!({ "reason": "the slot resolution returned an unclassified outcome" }), certain),
    }
}

fn admission_classification(refusal: &simplified_schema::slots::SlotAdmissionError) -> &'static str {
    use crate::markdown::schemas::slots::codes;
    match refusal.code {
        Some(codes::SLOT_SYNTAX_CODE) => "expression/malformed",
        Some(codes::SLOT_FORBIDDEN_BINDING_CODE | codes::SLOT_FORBIDDEN_FUNCTION_CODE) => "expression/not-allowed",
        Some(codes::SLOT_APPROVAL_REQUIRED_CODE) => "schema/not-approved/non-interactive",
        Some(codes::SLOT_DENIED_CODE | codes::SLOT_NETWORK_DENIED_CODE) => "schema/not-approved/rejected",
        Some(codes::SLOT_CYCLE_CODE) => "schema/cycle",
        _ => "schema/not-allowed",
    }
}
