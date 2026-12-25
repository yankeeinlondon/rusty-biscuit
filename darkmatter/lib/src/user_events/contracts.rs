//! What one public error record must hold beyond its declared shape.
//!
//! `registration/partials/user-event.yaml` declares the shape of a record and
//! marks it `$constraints: { error-record: … }`. The check here answers the
//! rest, which depends on the record's own `code`: its classification
//! segments, its template's closed `detail`, and the facts that go together.
//! [`record_check`] is installed on the validator cache of every document
//! validation.

use std::sync::{Arc, LazyLock, OnceLock};

use jsonschema::Validator;
use serde_json::{Map, Value, json};
use simplified_schema::completion::PathStep;
use simplified_schema::validate::{FileRefAnchors, RecordCheck, ValidatorCache, collect_problems_with_anchors};
use simplified_schema::{
    JsonPointer, KeywordFault, PropertyAtom, PropertyDef, RecordContract, SchemaRoot, SchemaShape, SimplifiedSchema, SimplifiedType,
    TypeExpr, ValidationEvidence, ValidationFailure, ValidationProblem, ValidationProblemCode, ValidationProblemKind,
};

use super::Classification;
use super::catalog::{ACTIVE_CLASSIFICATIONS, embedded_detail};

/// The code of a host's routine cancellation record, which is no
/// classification: only its exact spelling selects it.
pub const CANCELLATION_CODE: &str = "composition.cancelled";

/// The check Darkmatter judges error records with.
pub(crate) fn record_check() -> RecordCheck {
    static CHECK: LazyLock<RecordCheck> = LazyLock::new(|| Arc::new(check));
    Arc::clone(&CHECK)
}

fn check(contract: RecordContract, record: &Value) -> Vec<ValidationProblem> {
    let Some(code) = record.get("code").and_then(Value::as_str) else { return Vec::new() };
    match contract {
        RecordContract::Classified => classified_problems(code, record),
        RecordContract::Public => {
            let declared = if code == CANCELLATION_CODE { "cancellation_error" } else { "user_event" };
            public_records().map_or_else(Vec::new, |records| records.problems(declared, record))
        }
    }
}

/// The problems of a classified record its declared shape does not refuse.
fn classified_problems(code: &str, record: &Value) -> Vec<ValidationProblem> {
    let Ok(classification) = code.parse::<Classification>() else { return Vec::new() };
    let mut own = record.clone();
    let cause = own.as_object_mut().and_then(|fields| fields.remove("cause"));
    let refused = public_records().map_or_else(Vec::new, |records| records.structural_problems("user_event", &own));
    let detail_refused = refused.iter().any(|problem| problem.path == "/detail");

    let mut problems = Vec::new();
    if cause.is_some_and(|cause| cause.is_null()) {
        problems.push(null("/cause"));
    }
    if ACTIVE_CLASSIFICATIONS.contains(&code) {
        problems.extend(envelope_nulls(&own));
        problems.extend(identity_problems(classification, &own));
        if let Ok(Some(declaration)) = embedded_detail(classification)
            && let Some(detail) = own.get("detail")
            && !detail_refused
        {
            problems.extend(detail_problems(detail, declaration.schema()));
        }
    } else {
        problems.push(violation("/code", format!("`{code}` is not an active event code")));
    }

    let mut reported: Vec<ValidationProblem> = Vec::new();
    for problem in problems {
        let repeated = |known: &ValidationProblem| known.path == problem.path && known.property == problem.property;
        let already_refused = refused.iter().any(|known| {
            repeated(known) || !known.path.is_empty() && is_at_or_below(&problem.path, &known.path)
        });
        // Two faults of one detail member are two problems; an envelope
        // field has only one thing wrong with it.
        if !already_refused && (problem.path.starts_with("/detail") || !reported.iter().any(repeated)) {
            reported.push(problem);
        }
    }
    reported
}

fn is_at_or_below(path: &str, ancestor: &str) -> bool {
    path.strip_prefix(ancestor).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Why a document could not hold `occurrence`'s record as an error, or as
/// another error's immediate cause.
pub(super) fn occurrence_problem(occurrence: &super::catalog::EventOccurrence) -> Option<String> {
    let Some(records) = public_records() else { return Some("the record types are unavailable".to_string()) };
    let mut record = serde_json::to_value(&*occurrence.finished()).ok()?;
    let refused = |name, record: &Value| records.problems(name, record).first()
        .map(|problem| format!("{name}{}: {}", problem.path, problem.message));
    refused("user_event", &record).or_else(|| {
        record.as_object_mut()?.remove("cause");
        refused("user_event_cause", &record)
    })
}

/// Why `detail` breaks the contract `code` selects.
pub(super) fn code_detail_problem(code: &str, detail: &Value) -> Option<String> {
    let Some(Ok(Some(declaration))) = code.parse().ok().map(embedded_detail) else {
        return Some(format!("`{code}` selects no detail contract"));
    };
    detail_problems(detail, declaration.schema()).first().map(|problem| format!("{}: {}", problem.path, problem.message))
}

/// Refuse a code without a readable detail contract, naming the code.
pub(crate) fn verify_detail_contracts(codes: &[&str]) -> Result<(), String> {
    for code in codes {
        let classification = code.parse::<Classification>().map_err(|error| format!("event code `{code}`: {error}"))?;
        match embedded_detail(classification) {
            Ok(Some(_)) => {}
            Ok(None) => return Err(format!("event code `{code}` has no message template")),
            Err(error) => return Err(format!("event code `{code}`: {error}")),
        }
    }
    Ok(())
}

/// How a record's classification segments and action facts disagree with
/// `classification` and its severity. An absent field is named by the
/// problem's `property`.
pub(super) fn identity_problems(classification: Classification, record: &Value) -> Vec<ValidationProblem> {
    let mut problems = Vec::new();
    let expected = [
        ("type", Some(classification.type_segment())),
        ("subtype", Some(classification.subtype())),
        ("kind", classification.kind()),
    ];
    for (key, expected) in expected {
        match (record.get(key), expected) {
            (None, None) => {}
            (None, Some(_)) => problems.push(missing(key, "field does not match code")),
            (Some(value), expected) if value.as_str() == expected && expected.is_some() => {}
            (Some(_), _) => problems.push(violation(format!("/{key}"), "field does not match code")),
        }
    }
    let actionable = matches!(record.get("severity").and_then(Value::as_str), Some("warn" | "error"));
    let absent = ["origin", "disposition"].map(|key| record.get(key).is_none());
    for (key, other) in [("origin", absent[1]), ("disposition", absent[0])] {
        if record.get(key).is_none() && (actionable || !other) {
            problems.push(missing(key, "origin and disposition are required together for actionable events"));
        }
    }
    problems
}

/// The explicit nulls outside `detail`: a fact that does not apply is
/// omitted.
pub(super) fn envelope_nulls(record: &Value) -> Vec<ValidationProblem> {
    fn walk(value: &Value, path: &mut Vec<String>, problems: &mut Vec<ValidationProblem>) {
        match value {
            Value::Null => problems.push(null(&pointer(path))),
            Value::Object(fields) => for (key, value) in fields {
                if key == "detail" { continue; }
                path.push(key.clone());
                walk(value, path, problems);
                path.pop();
            },
            Value::Array(items) => for (index, value) in items.iter().enumerate() {
                path.push(index.to_string());
                walk(value, path, problems);
                path.pop();
            },
            _ => {}
        }
    }
    let mut problems = Vec::new();
    walk(record, &mut Vec::new(), &mut problems);
    problems
}

/// How `detail` breaks the closed declaration its code selects. Paths start
/// at `/detail`.
pub(super) fn detail_problems(detail: &Value, declaration: &SimplifiedSchema) -> Vec<ValidationProblem> {
    let mut problems = match declaration.validate_strict(detail) {
        Ok(_) => Vec::new(),
        Err(ValidationFailure::Unprepared { error }) => return vec![violation("/detail", error.to_string())],
        Err(failure) => failure.problems().to_vec(),
    };
    for problem in &mut problems {
        place(problem, &format!("/detail{}", problem.path));
    }
    let mut nulls = Vec::new();
    detail_nulls(detail, declaration, &mut Vec::new(), &mut vec!["detail".to_string()], &mut nulls);
    nulls.retain(|null| !problems.iter().any(|problem| problem.path == null.path));
    problems.extend(nulls);
    problems
}

fn detail_nulls<'a>(
    value: &'a Value,
    declaration: &SimplifiedSchema,
    steps: &mut Vec<PathStep<'a>>,
    path: &mut Vec<String>,
    problems: &mut Vec<ValidationProblem>,
) {
    if value.is_null() && declaration.query_steps(steps).is_some_and(|view| !admits_null(view.def())) {
        problems.push(ValidationProblem { message: "null is not admitted by this declaration".into(), ..null(&pointer(path)) });
    }
    let children: Vec<(PathStep<'a>, String, &'a Value)> = match value {
        Value::Object(map) => map.iter().map(|(key, child)| (PathStep::Key(key), key.clone(), child)).collect(),
        Value::Array(items) => items.iter().enumerate().map(|(index, child)| (PathStep::Index(index), index.to_string(), child)).collect(),
        _ => Vec::new(),
    };
    for (step, segment, child) in children {
        steps.push(step);
        path.push(segment);
        detail_nulls(child, declaration, steps, path, problems);
        path.pop();
        steps.pop();
    }
}

fn admits_null(definition: &PropertyDef) -> bool {
    let admits = |atom: &PropertyAtom| {
        atom.admits_null() || matches!(atom.ty, TypeExpr::Primitive(SimplifiedType::Null | SimplifiedType::Unknown))
    };
    match definition {
        PropertyDef::Single(atom) => admits(atom),
        PropertyDef::Union(atoms) => atoms.iter().any(admits),
    }
}

/// The record types of `darkmatter:user-event`, prepared once per process.
/// They import only the classification library, so preparing them loads no
/// message template and no global.
pub(super) struct PublicRecords {
    shape: SchemaShape,
    pub(super) definitions: Arc<simplified_schema::simplified::DefinitionTable>,
    json_schema: Value,
    structural: Arc<Validator>,
    checked: OnceLock<Option<Arc<Validator>>>,
}

pub(super) fn public_records() -> Option<&'static PublicRecords> {
    static RECORDS: OnceLock<Option<PublicRecords>> = OnceLock::new();
    RECORDS.get_or_init(|| PublicRecords::prepare().ok()).as_ref()
}

impl PublicRecords {
    fn prepare() -> Result<Self, String> {
        let names = ["user_event", "user_event_cause", "cancellation_error"];
        let declaration: Map<String, Value> =
            names.iter().map(|name| ((*name).to_string(), json!(format!("{name}@darkmatter:user-event")))).collect();
        let declaration = serde_yaml_ng::to_value(declaration).map_err(|error| error.to_string())?;
        let (resolved, _) = simplified_schema::resolve::prepare_embedded_catalog_declaration(
            &declaration,
            "darkmatter/user-events/contracts.yaml",
            &[],
            simplified_schema::resolve::Sharing::Automatic,
            crate::markdown::schemas::embedded::SHIPPED_SOURCES,
        ).map_err(|error| error.to_string())?;
        let Some(SchemaRoot::Single(shape)) = resolved.simplified else { return Err("the records are one object".into()) };
        let structural = ValidatorCache::with_capacity(1)
            .structural_validator_for(&resolved.json_schema)
            .map_err(|error| error.to_string())?;
        Ok(Self { shape, definitions: resolved.definitions, json_schema: resolved.json_schema, structural, checked: OnceLock::new() })
    }

    pub(super) fn definition(&self, name: &str) -> Option<&PropertyDef> {
        self.shape.properties.get(name)
    }

    fn structural_problems(&self, name: &str, record: &Value) -> Vec<ValidationProblem> {
        self.judge(&self.structural, name, record)
    }

    fn problems(&self, name: &str, record: &Value) -> Vec<ValidationProblem> {
        let checked = self.checked.get_or_init(|| {
            ValidatorCache::with_capacity(1)
                .with_record_check(record_check())
                .validator_for(&self.json_schema, None, &crate::config::schema::shipped_only_context())
                .ok()
        });
        checked.as_ref().map_or_else(Vec::new, |validator| self.judge(validator, name, record))
    }

    fn judge(&self, validator: &Validator, name: &str, record: &Value) -> Vec<ValidationProblem> {
        let instance = Value::Object(Map::from_iter([(name.to_string(), record.clone())]));
        let mut problems = collect_problems_with_anchors(validator, &instance, FileRefAnchors::Syntax);
        simplified_schema::prepared::describe_problems(&self.json_schema, &instance, &mut problems);
        let prefix = format!("/{name}");
        for problem in &mut problems {
            let path = problem.path.strip_prefix(&prefix).unwrap_or(&problem.path).to_string();
            place(problem, &path);
        }
        problems
    }
}

fn pointer(path: &[String]) -> String {
    path.iter().map(|segment| format!("/{}", segment.replace('~', "~0").replace('/', "~1"))).collect()
}

fn place(problem: &mut ValidationProblem, path: &str) {
    problem.path = path.to_string();
    problem.instance_path = JsonPointer::parse(path);
}

fn problem(path: &str, code: ValidationProblemCode, message: impl Into<String>) -> ValidationProblem {
    ValidationProblem {
        path: path.to_string(),
        message: message.into(),
        kind: match code {
            ValidationProblemCode::MissingRequired => ValidationProblemKind::Missing,
            ValidationProblemCode::TypeMismatch => ValidationProblemKind::Type,
            _ => ValidationProblemKind::Invalid,
        },
        property: None,
        line: None,
        column: None,
        arm_index: None,
        description: None,
        code,
        instance_path: JsonPointer::parse(path),
        schema_path: None,
        evidence: None,
        offending_property: None,
        offending_properties: Vec::new(),
        file_reference: None,
        caller_file: None,
        default: None,
        hint: None,
        validator_words_end: None,
        supplier: None,
    }
}

fn missing(property: &str, message: &str) -> ValidationProblem {
    ValidationProblem {
        property: Some(property.to_string()),
        ..problem("", ValidationProblemCode::MissingRequired, message)
    }
}

fn null(path: &str) -> ValidationProblem {
    ValidationProblem {
        evidence: Some(ValidationEvidence::NullValue),
        ..problem(path, ValidationProblemCode::TypeMismatch, "explicit null is not an omitted fact")
    }
}

fn violation(path: impl AsRef<str>, message: impl Into<String>) -> ValidationProblem {
    ValidationProblem {
        evidence: Some(ValidationEvidence::Keyword(KeywordFault::ErrorRecord { contract: RecordContract::Classified })),
        ..problem(path.as_ref(), ValidationProblemCode::ConstraintViolation, message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_active_code_has_a_contract_and_a_code_without_one_is_named() {
        assert_eq!(verify_detail_contracts(ACTIVE_CLASSIFICATIONS), Ok(()));
        let refused = verify_detail_contracts(&["shell/failed", "system/cpu"]).unwrap_err();
        assert!(refused.contains("`system/cpu`"), "{refused}");
        let refused = verify_detail_contracts(&["shell/vanished"]).unwrap_err();
        assert!(refused.contains("`shell/vanished`"), "{refused}");
    }
}
