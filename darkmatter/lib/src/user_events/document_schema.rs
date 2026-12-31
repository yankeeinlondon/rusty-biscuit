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
    /// The `key=value` setter as written, when one supplied the value.
    pub setter: Option<String>,
    /// The names the supplier proves beyond [`Self::supply`]: the action,
    /// `with` key, or lifecycle event.
    pub names: Option<Box<crate::markdown::compose::SupplyFacts>>,
}

impl ValidationProblemSite {
    pub(crate) fn from_supplier(source: Option<DiagnosticSource>, supplier: Option<&Supplier>) -> Self {
        let written = supplier.and_then(Supplier::at).map(|(file, span)| {
            DiagnosticSource::at(Some(file.to_path_buf()), span.line(), span.column())
        });
        Self {
            source: written.or(source), supply: supplier.map(Supplier::site), origin: supplier.map(Supplier::origin),
            setter: supplier.and_then(Supplier::setter_argument).map(str::to_string),
            names: supplier.map(|supplier| Box::new(supplier.facts())),
        }
    }

    /// The operands a `parameters/*` event sends beside `via`: this site's,
    /// else the ones composition attributed `problem` with.
    fn write_operands(&self, problem: &ValidationProblem, detail: &mut Value) {
        let detail = detail.as_object_mut().expect("validation facts are an object");
        if let Some(names) = &self.names { names.write_operands(detail); }
        if let Some(setter) = &self.setter { detail.insert("setter_argument".into(), setter.clone().into()); }
        if self.supply.is_some() { return; }
        let Some(supplier) = &problem.supplier else { return };
        let operands = [
            ("supplier_action", &supplier.action), ("supplier_key", &supplier.key),
            ("supplier_event", &supplier.event), ("setter_argument", &supplier.setter_argument),
        ];
        for (field, value) in operands {
            if let Some(value) = value { detail.insert(field.to_string(), value.clone().into()); }
        }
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
    // The first problem's typed facts are the aggregate's own; the ordered
    // cohort rides beside them for the template's list and lifecycle readers.
    let mut aggregate = serde_json::Map::new();
    if problems.len() > 1 {
        aggregate.insert("validation_problems".into(), Value::Array(validation_summaries(&problems)));
    }
    if let Some(event) = record.event.occurrence() {
        // An already selected event keeps its own typed reason.
        if !aggregate.is_empty() { record.event = event.with_detail_fields(aggregate).into(); }
        return;
    }
    record.source.clone_from(&site.source);
    record.schema_default = first.default.as_ref().map(Into::into);
    let (code, mut detail) = validation_detail(first, site.supply);
    site.write_operands(first, &mut detail);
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
        // The resolver's base stays with the first problem; every item shares one closed shape.
        detail.as_object_mut().expect("validation facts are an object").remove("resolution");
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
        if let Some(arm) = problem.arm_index { detail["arm_index"] = arm.into(); }
        if let Some(description) = problem.description.as_deref().filter(|text| !text.trim().is_empty()) {
            detail["description"] = description.into();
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
    let (code, mut detail) = validation_detail(problem, site.supply);
    site.write_operands(problem, &mut detail);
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
    // A namespace category rule is a schema rule, whichever document it is
    // reported in: the event is the one host registration sends for it.
    if let Some(ValidationEvidence::NamespaceCategory(category)) = &problem.evidence {
        let error = SchemaError::NamespaceCategory(category.clone());
        let code = schema_classification(&error).expect("a namespace category error is classified");
        return (code, schema_facts(&error));
    }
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
    let reason = if default_failure { "default_preparation_failed" } else { problem_reason(problem.code) };
    let mut detail = json!({ "reason": reason, "property": property_pointer(problem) });
    if default_failure { detail["via"] = "schema-default".into(); }
    else if let Some(supplier) = supply { detail["via"] = supplier.as_str().into(); }
    else if let Some(supplier) = &problem.supplier { detail["via"] = supplier.operation.into(); }
    else if problem.default.is_some() { detail["via"] = "schema-default".into(); }
    else if problem.caller_file.is_some() { detail["via"] = "caller".into(); }
    else if problem.line.is_some() || problem.code == ValidationProblemCode::MissingRequired { detail["via"] = "frontmatter".into(); }
    if let Some(path) = &problem.schema_path { detail["schema_path"] = path.as_pointer_string().into(); }
    if default_failure { return (code, detail); }
    match &problem.evidence {
        Some(ValidationEvidence::NearMissKey { candidate }) => detail["suggestions"] = json!([candidate]),
        Some(ValidationEvidence::MinimumItems(limit)) => detail["minimum_items"] = (*limit).into(),
        Some(ValidationEvidence::MinimumNumber(limit)) => detail["minimum"] = limit.clone(),
        Some(ValidationEvidence::Pattern(pattern)) => detail["pattern"] = pattern.clone().into(),
        Some(ValidationEvidence::UnionMissingRequired(name)) => detail["missing_key"] = name.clone().into(),
        Some(ValidationEvidence::Keyword(fault)) => detail["keyword"] = keyword_facts(fault),
        _ => {}
    }
    match problem.code {
        ValidationProblemCode::UnknownKey if !problem.offending_properties.is_empty() => {
            detail["offending_properties"] = json!(problem.offending_properties);
        }
        // The schema author's `removed(…)` text: the replacement they named.
        ValidationProblemCode::RemovedKey => if let Some(replacement) = &problem.hint { detail["replacement"] = replacement.clone().into(); },
        // The `jsonschema` validator's own wording where no typed operand
        // states the rule (a SimplifiedSchema keyword's refusal is `keyword`): never a message a schema default's attribution
        // has extended, and never the clause naming a supplier, which `via`,
        // `origin`, `property`, and `setter_argument` state.
        ValidationProblemCode::TypeMismatch | ValidationProblemCode::ConstraintViolation
            if problem.default.is_none() && !problem.message.is_empty()
                && !matches!(problem.evidence, Some(ValidationEvidence::MinimumItems(_) | ValidationEvidence::MinimumNumber(_)
                    | ValidationEvidence::Pattern(_) | ValidationEvidence::UnionMissingRequired(_) | ValidationEvidence::Keyword(_))) => {
            detail["validator_message"] = problem.validator_words().into();
        }
        // A file verdict the resolver cannot reproduce carries no typed
        // `reference` or `failure`; the `jsonschema` words are then the only
        // fact that holds the refused value.
        ValidationProblemCode::InvalidFileReference
            if problem.file_reference.is_none() && problem.default.is_none() && !problem.message.is_empty() => {
            detail["validator_message"] = problem.validator_words().into();
        }
        _ => {}
    }
    if let Some(reference) = &problem.file_reference {
        let raw = match reference {
            simplified_schema::FileReferenceDiagnostic::InvalidSyntax { raw }
            | simplified_schema::FileReferenceDiagnostic::ResolutionFailed { raw, .. }
            | simplified_schema::FileReferenceDiagnostic::NoMatch { raw, .. } => raw,
        };
        detail["reference"] = raw.clone().into();
        detail["failure"] = crate::markdown::errors::resolution_failure_name(reference.resolution_failure()).into();
        if let simplified_schema::FileReferenceDiagnostic::NoMatch { resolved_from: Some(base), .. } = reference {
            detail["resolution"] = json!({"base_dir": biscuit_file::to_forward_slash_string(base)});
        }
    }
    (code, detail)
}

/// The snake_case token of a validator problem's kind, the `reason` a
/// lifecycle handler matches.
pub fn problem_reason(code: ValidationProblemCode) -> &'static str {
    match code {
        ValidationProblemCode::MissingRequired => "missing_required",
        ValidationProblemCode::TypeMismatch => "type_mismatch",
        ValidationProblemCode::ConstraintViolation => "constraint_violation",
        ValidationProblemCode::UnknownKey => "unknown_key",
        ValidationProblemCode::InvalidFileReference => "invalid_file_reference",
        ValidationProblemCode::KindCheck => "kind_check",
        ValidationProblemCode::RemovedKey => "removed_key",
        ValidationProblemCode::NearMissKey => "near_miss_key",
    }
}

/// The JSON pointer of what `problem` names. A missing, undeclared, or
/// removed key is reported at the object that owns it, so its key is appended
/// (`/settings/keeep`); any other problem's path is the value itself.
pub fn property_pointer(problem: &ValidationProblem) -> String {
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
    // A failed slot's own typed verdict decides the event, as the slot
    // projection of the same failure does.
    if let Some((code, detail)) = failed_slot_event(error) {
        attach(record, &code, detail, certain);
        return;
    }
    let Some(code) = schema_classification(error) else { return; };
    let detail = schema_facts(error);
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
            attach(&mut record, "internal/bug", json!({"invariant": "schema_failure_without_problems", "operation": "schema_validation"}), certain);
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
                    // The cause's family owns `reason` and the rest of its
                    // facts; the list adds only its place under `list`.
                    let mut place = json!({});
                    if let Some(key) = error.key() { place["key"] = key.into(); }
                    if let Some(row) = error.row() { place["row"] = row.into(); }
                    if let Some(id) = error.id() { place["id"] = id.into(); }
                    if let Some(object) = detail.as_object_mut() {
                        object.remove("certain");
                        object.entry("property").or_insert_with(|| error.property().into());
                        if place.as_object().is_some_and(|place| !place.is_empty()) { object.insert("list".into(), place); }
                    }
                    attach(record, event.facts().classification.as_str(), detail, certain);
                    return;
                }
            }
            attach(record, "internal/bug", json!({
                "invariant": "list_template_without_cause", "operation": "list_template", "property": error.property(),
            }), certain);
            return;
        }
        ListErrorCode::Cycle => "list/cycle",
        ListErrorCode::Depth => "list/runaway",
    };
    if let Some(cause) = error.source().and_then(|cause| cause.downcast_ref::<SchemaError>())
        && code.starts_with("schema/")
    {
        // The schema family owns the explanation: the cause's own token and
        // operands, beneath the list's authored pointer and key.
        let mut detail = schema_facts(cause);
        detail["property"] = error.property().into();
        if let Some(file) = error.source_file() { detail["file"] = biscuit_file::to_forward_slash_string(file).into(); }
        if let Some(key) = error.key() { detail["key"] = key.into(); }
        attach(record, code, detail, certain);
        return;
    }
    let mut detail = json!({});
    list_detail(error, &mut detail);
    attach(record, code, detail, certain);
}

/// The list failure's typed facts: the fields its code declares
/// ([`ListErrorCode::detail`]) that the failure knows, with `reason` the
/// [`ListReason`] token, or the code's own token when no reason refines it.
fn list_detail(error: &ListError, detail: &mut Value) {
    let declared = |name: &str| error.code().detail().iter().any(|(field, _)| *field == name);
    detail["reason"] = error.reason().map_or_else(|| list_code_token(error.code()), ListReason::as_str).into();
    detail["property"] = error.property().into();
    if let Some(file) = error.source_file() { detail["file"] = biscuit_file::to_forward_slash_string(file).into(); }
    if let Some(row) = error.row().filter(|_| declared("row")) { detail["row"] = row.into(); }
    if let Some(id) = error.id().filter(|_| declared("id")) { detail["id"] = id.into(); }
    if let Some(key) = error.key() { detail["key"] = key.into(); }
    if let Some(suggestion) = error.suggestion() { detail["suggestion"] = suggestion.into(); }
    // Only `list/invalid-value` (a requirement or `$state` refusal) sends it.
    if let Some(refusal) = error.validator_refusal().filter(|_| matches!(error.code(), ListErrorCode::Requirement | ListErrorCode::State)) {
        let (field, value) = refusal.fact();
        detail[field] = value;
    }
    if let Some(file) = error.document().filter(|_| declared("document")) { detail["document"] = biscuit_file::to_forward_slash_string(file).into(); }
    if !error.trail().is_empty() && declared("trail") { detail["trail"] = json!(error.trail().iter().map(|file| biscuit_file::to_forward_slash_string(file)).collect::<Vec<_>>()); }
    if let Some(limit) = error.limit().filter(|_| declared("limit")) { detail["limit"] = limit.into(); }
    match error.code() {
        ListErrorCode::Requirement => detail["position"] = "requirements".into(),
        ListErrorCode::State => detail["position"] = "state".into(),
        _ => {}
    }
}

/// The code's snake_case token: the `reason` of a failure no [`ListReason`]
/// refines.
fn list_code_token(code: ListErrorCode) -> &'static str {
    match code {
        ListErrorCode::InvalidRoot => "invalid_root",
        ListErrorCode::InvalidDeclaration => "invalid_declaration",
        ListErrorCode::InvalidRow => "invalid_row",
        ListErrorCode::InvalidName => "invalid_name",
        ListErrorCode::ReservedField => "reserved_field",
        ListErrorCode::Requirement => "requirement",
        ListErrorCode::State => "state",
        ListErrorCode::TemplateShell => "template_shell",
        ListErrorCode::TemplateExpression => "template_expression",
        ListErrorCode::Cycle => "cycle",
        ListErrorCode::Depth => "depth",
    }
}

/// The structural validator's issue order is also the report order.
pub fn normalization_records(error: &NormalizationError, base: &Diagnostic) -> Vec<Diagnostic> {
    match error {
        NormalizationError::LevelOverflow { target, affected_count, deepest_title, would_become } => {
            let mut record = base.clone();
            attach(&mut record, "heading/invalid-value", json!({
                "reason": "level_overflow", "name": deepest_title, "target": target.as_u8(),
                "count": affected_count, "would_become": would_become,
            }), true);
            vec![record]
        }
        NormalizationError::ValidationFailed(issues) if issues.is_empty() => {
            let mut record = base.clone();
            record.event = Default::default();
            attach(&mut record, "internal/bug", json!({"invariant": "heading_failure_without_problems", "operation": "heading_validation"}), true);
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
            let (code, reason) = match issue.kind {
                StructureIssueKind::MultipleH1 => ("heading/conflict", "multiple_h1"),
                StructureIssueKind::HierarchyViolation => ("heading/invalid-value", "hierarchy_violation"),
                StructureIssueKind::SkippedLevel => ("heading/invalid-value", "skipped_level"),
                StructureIssueKind::LevelOverflow => ("heading/invalid-value", "level_overflow"),
            };
            let mut detail = json!({"reason": reason});
            if !issue.heading_title.is_empty() { detail["name"] = issue.heading_title.clone().into(); }
            if issue.line_number > 0 { detail["position"] = issue.line_number.into(); }
            if let Some(level) = issue.level { detail["level"] = level.as_u8().into(); }
            match (issue.kind, issue.reference_level) {
                (StructureIssueKind::HierarchyViolation, Some(root)) => detail["root_level"] = root.as_u8().into(),
                (StructureIssueKind::SkippedLevel, Some(previous)) => detail["previous_level"] = previous.as_u8().into(),
                _ => {}
            }
            if let Some(count) = issue.count { detail["count"] = count.into(); }
            attach(&mut record, code, detail, true);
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
        NamespaceCategory(error) => match error.reason {
            simplified_schema::NamespaceCategoryReason::BlankName
            | simplified_schema::NamespaceCategoryReason::BlankDescription => "schema/malformed",
            simplified_schema::NamespaceCategoryReason::DuplicateName { .. } => "schema/conflict",
            simplified_schema::NamespaceCategoryReason::Undeclared { .. } => "schema/unknown",
        },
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

/// The typed facts of a schema definition failure, as the `schema/*`
/// templates read them: `reason` is a snake_case token naming the native
/// variant beneath any wrapper, beside that variant's operands. Only a
/// third-party parser's, validator's, or the OS's own words travel as text,
/// each under a field named for its author (`parser_message`,
/// `validator_message`, `os_error`); the error's own `Display` never does.
pub fn schema_facts(error: &SchemaError) -> Value {
    let mut detail = json!({});
    schema_detail(error, &mut detail);
    detail
}

/// A SimplifiedSchema grammar verdict as the facts the templates read:
/// `grammar` is the rule token, `construct` and `inner` name the part of the
/// language, and each operand the rule uses is its own field. An operand the
/// rule does not use is not sent.
pub fn grammar_facts(fault: &simplified_schema::GrammarFault) -> Vec<(&'static str, Value)> {
    let mut facts: Vec<(&'static str, Value)> = vec![("grammar", fault.rule.token().into())];
    let mut put = |name: &'static str, value: Option<Value>| if let Some(value) = value { facts.push((name, value)); };
    put("construct", fault.construct.map(|construct| construct.token().into()));
    put("inner", fault.inner.map(|inner| inner.token().into()));
    put("type_name", fault.type_name.clone().map(Value::from));
    put("option", fault.option.clone().map(Value::from));
    put("other", fault.other.clone().map(Value::from));
    put("name", fault.name.clone().map(Value::from));
    put("expected", (!fault.expected.is_empty()).then(|| fault.expected.clone().into()));
    put("found", fault.found.clone().map(Value::from));
    put("count", fault.count.map(Value::from));
    put("limit", fault.limit.map(Value::from));
    put("actual_type", fault.actual_type.clone().map(Value::from));
    put("position", fault.position.map(Value::from));
    facts
}

/// What a schema validator said about one value, in the only two forms an
/// event sends it.
///
/// Every producer that reports a [`ValidationProblem`] builds its wording
/// fact with [`Self::of`], so a SimplifiedSchema keyword's native sentence
/// never travels as a quotation; `validator_message` holds the `jsonschema`
/// crate's words and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatorRefusal {
    /// One of SimplifiedSchema's own keywords refused the value: sent as the
    /// typed `keyword` fact ([`keyword_facts`]).
    Keyword(Box<simplified_schema::KeywordFault>),
    /// The `jsonschema` validator's own words, without anything a host
    /// appended: sent as the `validator_message` quotation.
    Words(String),
}

impl ValidatorRefusal {
    #[allow(missing_docs)]
    #[must_use]
    pub fn of(problem: &ValidationProblem) -> Self {
        Self::from_evidence(problem.evidence.as_ref(), problem.validator_words())
    }

    /// [`Self::of`] for a host's copy of a problem: its `evidence`, and the
    /// validator's `words` for it.
    #[must_use]
    pub fn from_evidence(evidence: Option<&ValidationEvidence>, words: &str) -> Self {
        match evidence {
            Some(ValidationEvidence::Keyword(fault)) => Self::Keyword(Box::new(fault.clone())),
            _ => Self::Words(words.to_string()),
        }
    }

    /// The detail field this refusal is sent as, and its value.
    #[must_use]
    pub fn fact(&self) -> (&'static str, Value) {
        match self {
            Self::Keyword(fault) => ("keyword", keyword_facts(fault)),
            Self::Words(words) => ("validator_message", words.clone().into()),
        }
    }
}

/// A SimplifiedSchema keyword's refusal as the `keyword` fact: `rule` names
/// the value rule broken, beside its operands. A declaration the
/// SimplifiedSchema grammar refused sends [`grammar_facts`] instead of a
/// `rule`. No field is a sentence; the validator's `message` is not sent.
pub fn keyword_facts(fault: &simplified_schema::KeywordFault) -> Value {
    use simplified_schema::{DeclarationFault as D, DeclarationSubject, KeywordFault as K};
    let subject = |facts: &mut Value, subject: &DeclarationSubject| {
        if let Some(name) = &subject.property { facts["name"] = name.clone().into(); }
        if let Some(arm) = subject.arm { facts["arm"] = arm.into(); }
    };
    match fault {
        K::IntegerMagnitude => json!({"rule": "integer_magnitude"}),
        K::IsoFormat { time_only } => json!({"rule": if *time_only { "time_format" } else { "datetime_format" }}),
        K::ErrorRecord { .. } => json!({"rule": "error_record"}),
        K::UrlScheme { allowed } => json!({"rule": "url_scheme", "allowed": allowed}),
        K::MatchArm { groups } => {
            let allowed: Vec<String> = groups.iter().map(|group| format!("match({})", group.join(", "))).collect();
            json!({"rule": "match_arm", "allowed": allowed})
        }
        K::Declaration(D::Grammar(fault)) => Value::Object(grammar_facts(fault).into_iter().map(|(name, value)| (name.to_string(), value)).collect()),
        K::Declaration(D::Unparsed) => json!({"rule": "declaration_unparsed"}),
        K::Declaration(D::Form { subject: judged, expected, found }) => {
            let mut facts = json!({"rule": "declaration_form", "expected": expected});
            if let Some(found) = found { facts["found"] = found.clone().into(); }
            subject(&mut facts, judged);
            facts
        }
        K::Declaration(D::NotRequired { subject: judged }) => {
            let mut facts = json!({"rule": "declaration_not_required"});
            subject(&mut facts, judged);
            facts
        }
        K::Declaration(D::NotContainer { subject: judged, found }) => {
            let mut facts = json!({"rule": "declaration_not_container", "found": found});
            subject(&mut facts, judged);
            facts
        }
        K::Declaration(D::NotMapping { carrier }) => json!({"rule": "declaration_not_mapping", "actual_type": carrier}),
        K::Declaration(D::MissingProperty { name, arm }) => {
            let mut facts = json!({"rule": "declaration_missing_property", "name": name});
            if let Some(arm) = arm { facts["arm"] = (*arm).into(); }
            facts
        }
    }
}

/// A callable-catalog verdict as the facts the templates read: `catalog` is
/// the rule token, `callable` the `types` entry (or category) it is about,
/// `callable_other` the second name the rule involves, and the type
/// grammar's facts when a type string is what failed.
pub fn catalog_facts(fault: &simplified_schema::CatalogFault) -> Vec<(&'static str, Value)> {
    let mut facts: Vec<(&'static str, Value)> = vec![("catalog", fault.rule.token().into())];
    if let Some(name) = &fault.name { facts.push(("callable", name.clone().into())); }
    if let Some(other) = &fault.other { facts.push(("callable_other", other.clone().into())); }
    if let Some(grammar) = &fault.grammar { facts.extend(grammar_facts(grammar)); }
    facts
}

fn schema_detail(error: &SchemaError, detail: &mut Value) {
    use SchemaError::*;
    use simplified_schema::{KindSelectionCause, SlotResultKind};
    let path = |path: &std::path::Path| Value::from(biscuit_file::to_forward_slash_string(path));
    let mut reason = |token: &str| detail["reason"] = token.into();
    match error {
        Aggregate { errors } => if let Some(first) = errors.first() { schema_detail(first, detail) },
        ReferencedSchema { path: file, source } | TriggerLoad { path: file, source } => {
            detail["file"] = path(file);
            schema_detail(source, detail);
        }
        Baseline { source: Some(source), .. } if matches!(source.as_ref(), UnresolvedSlots(_)) => reason("baseline_slots"),
        CompositionReference { source, .. } | ComposedMember { source, .. } | EmbeddedTriggerLoad { source, .. }
        | SchemaDocument { source: Some(source), .. } | Baseline { source: Some(source), .. } => schema_detail(source, detail),
        Grammar { property, fault, .. } => {
            reason("grammar");
            detail["property"] = property.clone().into();
            for (name, value) in grammar_facts(fault) { detail[name] = value; }
        }
        Convert { property, cause, .. } => {
            reason("convert");
            detail["property"] = property.clone().into();
            if let Some(simplified_schema::ConvertCause::FunctionType) = cause { detail["cause"] = "function_type".into(); }
        }
        UnresolvedSlots(_) => reason("unresolved_slots"),
        SlotResult { slot, property, kind, .. } => {
            reason(match kind {
                SlotResultKind::Empty => "slot_empty",
                SlotResultKind::WrongShape { .. } => "slot_wrong_shape",
                SlotResultKind::SuffixConflict(_) => "slot_suffix_conflict",
                SlotResultKind::Inadmissible(_) => "slot_inadmissible",
                SlotResultKind::PatternRejected(_) => "slot_pattern_rejected",
                SlotResultKind::NotATypeDefinition(_) => "slot_not_a_type",
                SlotResultKind::NestedSlot => "slot_nested",
                SlotResultKind::ReachableSlot => "slot_reachable",
                SlotResultKind::LocalReference(_) => "slot_local_reference",
                SlotResultKind::InvalidExpansion(_) => "slot_invalid_expansion",
                _ => "slot_result",
            });
            detail["expression"] = slot.expression.clone().into();
            if let Some(property) = property { detail["property"] = property.clone().into(); }
            if let SlotResultKind::WrongShape { expected, found } = kind {
                detail["expected_type"] = (*expected).into();
                detail["actual_type"] = found.clone().into();
            }
        }
        SlotReadRefused { slot, refusal } => {
            admission_detail(refusal, detail);
            detail["expression"] = slot.expression.clone().into();
        }
        SlotResolution(failure) => match failure.error.as_ref() {
            simplified_schema::slots::SlotResolutionError::Schema(error) => schema_detail(error, detail),
            simplified_schema::slots::SlotResolutionError::Refused(refused) => if let Some((slot, refusal)) = refused.first() {
                admission_detail(refusal, detail);
                detail["expression"] = slot.expression.clone().into();
            },
            simplified_schema::slots::SlotResolutionError::Failed(failed) => {
                reason("slot_failed");
                if let Some((slot, _)) = failed.first() { detail["expression"] = slot.expression.clone().into(); }
            }
            _ => reason("slot_resolution"),
        },
        Unresolved { reference, source, .. } => {
            reason("unresolved");
            detail["reference"] = reference.clone().into();
            if source.resolution_failure().glob_hint(reference).is_some() { detail["literal_glob"] = true.into(); }
        }
        NoMatch { reference, .. } => {
            reason("no_match");
            detail["reference"] = reference.clone().into();
            if biscuit_file::ResolutionFailure::NoMatch.glob_hint(reference).is_some() { detail["literal_glob"] = true.into(); }
        }
        NotASchemaDocument { path: file, reason: cause, .. } => {
            reason("not_a_schema_document");
            detail["file"] = path(file);
            detail["cause"] = not_schema_cause(*cause).into();
        }
        UnsupportedJsonDialect { path: file, declared, .. } => {
            reason("unsupported_json_dialect");
            detail["file"] = path(file);
            detail["value"] = declared.clone().into();
        }
        InvalidJsonSchema { path: file, pointer, .. } => {
            reason("invalid_json_schema");
            detail["file"] = path(file);
            // The pointer is a fact; only the validator's words are quoted.
            if !pointer.is_empty() { detail["schema_path"] = pointer.clone().into(); }
            detail["validator_message"] = error.json_schema_validator_words().unwrap_or_default().into();
        }
        SchemaDocument { path: file, source: None, parser_message, .. } => {
            reason("schema_document");
            detail["file"] = path(file);
            if let Some(quoted) = parser_message { detail["parser_message"] = quoted.clone().into(); }
        }
        CallableCatalog { path: file, fault, .. } => {
            reason("callable_catalog");
            detail["file"] = path(file);
            for (name, value) in catalog_facts(fault) { detail[name] = value; }
        }
        NamespaceCategory(error) => {
            use simplified_schema::NamespaceCategoryReason as R;
            reason(match &error.reason {
                R::BlankName => "blank_category_name",
                R::BlankDescription => "blank_category_description",
                R::DuplicateName { .. } => "duplicate_category",
                R::Undeclared { .. } => "undeclared_category",
            });
            // `property` is the entry or annotation the event is placed at.
            detail["property"] = error.site.path.clone().into();
            match &error.reason {
                R::BlankName | R::BlankDescription => {}
                R::DuplicateName { name } => detail["name"] = name.clone().into(),
                R::Undeclared { category, property, namespace_file } => {
                    detail["category"] = category.clone().into();
                    detail["property"] = property.clone().into();
                    detail["namespace_file"] = path(namespace_file);
                }
            }
        }
        RemoteUnsupported { reference, .. } => { reason("remote_unsupported"); detail["reference"] = reference.clone().into(); }
        BundleBoundary { reference, .. } => { reason("bundle_boundary"); detail["reference"] = reference.clone().into(); }
        Baseline { source: None, .. } => reason("baseline"),
        BuildValidator { message } => { reason("build_validator"); detail["validator_message"] = message.clone().into(); }
        Io { path: file, source } => {
            reason("io");
            detail["file"] = path(file);
            detail["os_error"] = source.to_string().into();
        }
        FrontmatterShape { .. } => reason("frontmatter_shape"),
        ImportCycle { chain } => { reason("import_cycle"); detail["chain"] = chain.clone().into(); }
        NonDescendingCycle { cycles } => {
            reason("non_descending_cycle");
            if let Some(first) = cycles.first().and_then(|cycle| cycle.first()) {
                detail["name"] = first.target.clone().into();
                detail["property"] = first.site.path.to_string().into();
            }
        }
        UnresolvedReference { reference, location, .. } => {
            reason("unresolved_reference");
            detail["reference"] = reference.clone().into();
            detail["schema_path"] = location.clone().into();
        }
        UnsupportedMergeReference { location, .. } => { reason("unsupported_merge_reference"); detail["schema_path"] = location.clone().into(); }
        UnknownNamedType { name, site, .. } | ConstraintConflict { name, site, .. }
        | UnionReference { name, site, .. } | InvalidCompositionTarget { name, site, .. } => {
            reason(match error {
                UnknownNamedType { .. } => "unknown_named_type",
                ConstraintConflict { .. } => "constraint_conflict",
                UnionReference { .. } => "union_reference",
                _ => "invalid_composition_target",
            });
            detail["name"] = name.clone().into();
            detail["property"] = site.path.to_string().into();
        }
        ReferenceCycle { chain, .. } => { reason("reference_cycle"); detail["chain"] = chain.clone().into(); }
        ReferenceDepthExceeded { limit, chain, .. } => {
            reason("reference_depth_exceeded");
            detail["limit"] = (*limit).into();
            detail["chain"] = chain.clone().into();
        }
        InvalidExample { reference, .. } => { reason("invalid_example"); detail["reference"] = reference.clone().into(); }
        TriggerMatch { rule, .. } => {
            use simplified_schema::{PathPatternFailure, TriggerMatchRule as Rule};
            reason("trigger_match");
            if let Some(field) = error.trigger_match_field() { detail["field"] = field.into(); }
            detail["rule"] = rule.token().into();
            match &**rule {
                Rule::UnknownKeys { keys, allowed } => {
                    detail["keys"] = keys.clone().into();
                    detail["allowed"] = allowed.to_vec().into();
                }
                Rule::MissingKey { key } => detail["missing_key"] = (*key).into(),
                Rule::WrongShape { expected, actual } => {
                    detail["expected_type"] = (*expected).into();
                    detail["actual_type"] = (*actual).into();
                }
                Rule::InvalidName { value } => detail["value"] = value.clone().into(),
                Rule::CountOutOfRange { count, children } => {
                    detail["count"] = (*count).into();
                    detail["children"] = (*children).into();
                }
                Rule::PathPattern { value, failure } => {
                    if let Some(value) = value { detail["value"] = value.clone().into(); }
                    detail["failure"] = failure.token().into();
                    if let PathPatternFailure::Glob { glob_error } = failure { detail["glob_error"] = glob_error.clone().into(); }
                }
                Rule::TypeExpression { fault: Some(fault) } => {
                    for (name, value) in grammar_facts(fault) { detail[name] = value; }
                }
                Rule::TypeExpression { fault: None } => {}
                Rule::DuplicateName { value, others } => {
                    detail["value"] = value.clone().into();
                    detail["others"] = others.clone().into();
                }
                Rule::InvalidValue { value, allowed } => {
                    detail["value"] = value.clone().into();
                    detail["allowed"] = allowed.to_vec().into();
                }
                Rule::AdditivePayload { fault, property } => {
                    detail["additive"] = fault.token().into();
                    if let Some(property) = property { detail["property"] = property.clone().into(); }
                }
                // The token is the whole fact; `_` covers rules a later
                // version adds, which arrive with their token alone.
                _ => {}
            }
        }
        KindSelection { kind, cause } => {
            reason(match cause {
                KindSelectionCause::Duplicate { .. } => "kind_duplicate",
                KindSelectionCause::RootUnreadable { .. } => "kind_root_unreadable",
                KindSelectionCause::Reserved { code, .. } | KindSelectionCause::Unavailable { code, .. }
                    if *code == Some(crate::markdown::schemas::slots::codes::SLOT_NOT_ALLOWED_IN_KIND_CODE) => "slot_not_allowed_in_kind",
                KindSelectionCause::Reserved { .. } => "kind_reserved",
                KindSelectionCause::Unavailable { .. } => "kind_unavailable",
            });
            detail["name"] = kind.clone().into();
            if let KindSelectionCause::Reserved { file, .. } | KindSelectionCause::Unavailable { file, .. }
                | KindSelectionCause::RootUnreadable { root: file, .. } = cause { detail["file"] = path(file); }
        }
        TriggerRenamed { field, found, replacement } => {
            reason("trigger_renamed");
            detail["field"] = field.clone().into();
            detail["value"] = found.clone().into();
            detail["suggestion"] = replacement.clone().into();
        }
        TriggerEnvelopeYaml { message, .. } => { reason("trigger_envelope_yaml"); detail["parser_message"] = message.clone().into(); }
        TriggerForbiddenConstraint { property, constraint, field } => {
            reason("trigger_forbidden_constraint");
            detail["property"] = property.clone().into();
            detail["constraint"] = constraint.clone().into();
            detail["field"] = field.clone().into();
        }
        TriggerMixedMapping { field, .. } => { reason("trigger_mixed_mapping"); detail["field"] = field.clone().into(); }
        TriggerVacuousMatch => reason("trigger_vacuous_match"),
        TriggerCaseFoldCollision { root, .. } => { reason("trigger_case_fold_collision"); detail["file"] = path(root); }
        EmbeddedBundle { bundle, .. } => { reason("embedded_bundle"); detail["name"] = bundle.clone().into(); }
        BareNameSiblingExists { reference, suggestion, .. } | TriggerSchemaReferenced { reference, suggestion, .. } => {
            reason(if matches!(error, BareNameSiblingExists { .. }) { "bare_name_sibling_exists" } else { "trigger_schema_referenced" });
            detail["reference"] = reference.clone().into();
            detail["suggestion"] = suggestion.clone().into();
        }
        TriggerPayloadNotMergeable { payload, .. } => { reason("trigger_payload_not_mergeable"); detail["reference"] = payload.clone().into(); }
        TriggerPayloadCompile { payload, message, .. } => {
            reason("trigger_payload_compile");
            detail["reference"] = payload.clone().into();
            detail["validator_message"] = message.clone().into();
        }
        TriggerPayloadCycle { payload_path, chain, .. } => {
            reason("trigger_payload_cycle");
            detail["file"] = path(payload_path);
            detail["chain"] = chain.clone().into();
        }
        InvalidDefault { path: property, pointer, refusals, .. } => {
            reason("invalid_default");
            detail["property"] = property.to_string().into();
            detail["schema_path"] = pointer.clone().into();
            let fact = |(words, fault): &(String, Option<simplified_schema::KeywordFault>)| match fault {
                Some(fault) => ("keyword", keyword_facts(fault)),
                None => ("validator_message", Value::from(words.clone())),
            };
            // Several refusals are a list of typed items, never one joined
            // sentence.
            match refusals.as_slice() {
                [only] => {
                    let (field, value) = fact(only);
                    detail[field] = value;
                }
                several => detail["refusals"] = several.iter().map(|refusal| {
                    let (field, value) = fact(refusal);
                    json!({field: value})
                }).collect(),
            }
        }
        ConflictingDefaults { pointer, property, .. } => {
            reason("conflicting_defaults");
            detail["property"] = property.clone().into();
            detail["schema_path"] = pointer.clone().into();
        }
        HostTriggerConflict(conflict) => {
            reason("host_trigger_conflict");
            detail["name"] = conflict.host.clone().into();
            if let Some(subject) = &conflict.subject { detail["property"] = subject.clone().into(); }
            let trigger = |file: &std::path::Path, name: &Option<String>| {
                let mut trigger = json!({"file": biscuit_file::to_forward_slash_string(file)});
                if let Some(name) = name { trigger["name"] = name.clone().into(); }
                trigger
            };
            detail["triggers"] = json!([trigger(&conflict.first, &conflict.first_name), trigger(&conflict.second, &conflict.second_name)]);
        }
        RecursiveDefault { path: property, reference } => {
            reason("recursive_default");
            detail["reference"] = reference.clone().into();
            if let Some(property) = property { detail["property"] = property.to_string().into(); }
        }
    }
}

/// The [`simplified_schema::NotSchemaReason`] as the `cause` token.
fn not_schema_cause(cause: simplified_schema::NotSchemaReason) -> &'static str {
    use simplified_schema::NotSchemaReason as R;
    match cause {
        R::TypesOnly => "types_only",
        R::NoSchemaProperty => "no_schema_property",
        R::NotAMapping => "not_a_mapping",
        R::JsonMissingDialect => "json_missing_dialect",
        R::SelectedByKind => "selected_by_kind",
        R::NamespaceCatalog => "namespace_catalog",
        R::CallableCatalog => "callable_catalog",
        R::TriggerEnvelope => "trigger_envelope",
        R::RootUnionImport => "root_union_import",
        R::ReferenceImport => "reference_import",
    }
}

/// The host's refusal of a slot, as the `reason` token: its registered code
/// without the `dm.schema.` namespace.
fn admission_reason(refusal: &simplified_schema::slots::SlotAdmissionError) -> &'static str {
    use crate::markdown::schemas::slots::codes;
    match refusal.code {
        Some(codes::SLOT_SYNTAX_CODE) => "slot_syntax",
        Some(codes::SLOT_FORBIDDEN_BINDING_CODE) => "slot_forbidden_binding",
        Some(codes::SLOT_FORBIDDEN_FUNCTION_CODE) => "slot_forbidden_function",
        Some(codes::SLOT_APPROVAL_REQUIRED_CODE) => "slot_approval_required",
        Some(codes::SLOT_DENIED_CODE) => "slot_denied",
        Some(codes::SLOT_NETWORK_DENIED_CODE) => "slot_network_denied",
        Some(codes::SLOT_CYCLE_CODE) => "slot_cycle",
        Some(codes::SLOT_NOT_ALLOWED_IN_KIND_CODE) => "slot_not_allowed_in_kind",
        Some(codes::SLOT_NOT_ALLOWED_IN_BASELINE_CODE) => "slot_not_allowed_in_baseline",
        _ => "slot_refused",
    }
}

/// The `reason` token a refused slot sends; its template writes the
/// explanation.
fn admission_detail_reason(refusal: &simplified_schema::slots::SlotAdmissionError) -> Value {
    admission_reason(refusal).into()
}

/// A refused slot's `reason` and, for a `permissions.network: deny`
/// refusal, the installed host's `remedy` token.
fn admission_detail(refusal: &simplified_schema::slots::SlotAdmissionError, detail: &mut Value) {
    detail["reason"] = admission_detail_reason(refusal);
    if refusal.code == Some(crate::markdown::schemas::slots::codes::SLOT_NETWORK_DENIED_CODE) {
        detail["remedy"] = crate::config::network::network_remedy().token().into();
    }
}

/// The first failed slot's own verdict, when `error` is (or wraps) a slot
/// resolution whose slots failed to evaluate.
fn failed_slot_event(error: &SchemaError) -> Option<(String, Value)> {
    use SchemaError::*;
    match error {
        Aggregate { errors } => errors.first().and_then(failed_slot_event),
        ReferencedSchema { source, .. } | TriggerLoad { source, .. } | EmbeddedTriggerLoad { source, .. }
        | CompositionReference { source, .. } | ComposedMember { source, .. }
        | SchemaDocument { source: Some(source), .. } | Baseline { source: Some(source), .. } => failed_slot_event(source),
        SlotResolution(failure) => match failure.error.as_ref() {
            simplified_schema::slots::SlotResolutionError::Schema(error) => failed_slot_event(error),
            simplified_schema::slots::SlotResolutionError::Failed(failed) => {
                let (_, failure) = failed.first()?;
                let records = crate::markdown::compose::report_diagnostics::error_diagnostics(failure.error());
                let event = records.iter().find_map(Diagnostic::user_event)?;
                let mut detail = event.facts().detail().clone();
                detail.as_object_mut()?.remove("certain");
                Some((event.facts().classification.as_str().to_string(), detail))
            }
            _ => None,
        },
        _ => None,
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
            let mut detail = json!({ "expression": slot.expression });
            admission_detail(refusal, &mut detail);
            attach(record, code, detail, certain);
        }
        SlotResolutionError::Failed(failed) => {
            let Some((slot, failure)) = failed.iter().find(|(slot, _)| matches(slot)) else { return; };
            if let Some(cycle) = failure.downcast_ref::<crate::markdown::schemas::slots::session::SlotCycle>() {
                attach(record, "schema/cycle", json!({ "reason": "slot_cycle", "name": cycle.template, "expression": slot.expression }), certain);
            } else if let Some(expression) = failure.downcast_ref::<crate::markdown::compose::expression::ExpressionError>() {
                crate::markdown::compose::report_diagnostics::document_events::expression(record, expression, certain);
            } else if let Some(schema) = failure.downcast_ref::<SchemaError>() {
                schema_error(record, schema, certain);
            } else {
                attach(record, "internal/bug", json!({ "invariant": "slot_failure_without_cause", "operation": "slot_resolution", "expression": slot.expression }), certain);
            }
        }
        SlotResolutionError::Schema(schema) => schema_error(record, schema, certain),
        SlotResolutionError::Canceled => {}
        _ => attach(record, "internal/bug", json!({ "invariant": "slot_resolution_unclassified", "operation": "slot_resolution" }), certain),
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
