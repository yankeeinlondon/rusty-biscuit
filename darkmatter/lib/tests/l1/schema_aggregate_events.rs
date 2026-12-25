use darkmatter::findings::{Diagnostic, DiagnosticSource, Severity};
use darkmatter::markdown::compose::SupplySite;
use darkmatter::user_events::EventOrigin;
use darkmatter::user_events::catalog::embedded_catalog;
use darkmatter::user_events::document_schema::{ValidationProblemSite, validation_problems};
use serde_json::json;
use simplified_schema::{JsonPointer, ValidationEvidence, ValidationProblem, ValidationProblemCode};
use simplified_schema::yaml_documents::locating_problem;

#[test]
fn preserves_independent_problem_facts_and_validates_the_closed_list() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sequence.yaml");
    let count = ValidationProblem {
        code: ValidationProblemCode::TypeMismatch,
        message: "expected a number".into(),
        ..locating_problem(&["count".into()])
    };
    let limit = ValidationProblem {
        code: ValidationProblemCode::ConstraintViolation,
        message: "minimum is 1".into(),
        schema_path: Some(JsonPointer::parse("/properties/limit/minimum")),
        evidence: Some(ValidationEvidence::MinimumNumber(json!(1))),
        ..locating_problem(&["limit".into()])
    };
    let sites = [
        (&count, ValidationProblemSite {
            source: Some(DiagnosticSource::at(Some(file.clone()), 2, 8)),
            ..Default::default()
        }),
        (&limit, ValidationProblemSite {
            source: Some(DiagnosticSource::file_only(Some(file))),
            supply: Some(SupplySite::Setter),
            origin: Some(EventOrigin::Caller),
            ..Default::default()
        }),
    ];
    let mut diagnostic = Diagnostic::projected("test.schema", Severity::Error, "invalid", None);
    diagnostic.detail = Some(json!({"legacy": "untyped"}));
    validation_problems(&mut diagnostic, sites, true);
    let event = diagnostic.user_event().unwrap();
    let facts = event.facts();
    assert_eq!(facts.classification.as_str(), "parameters/invalid-type");
    assert_eq!(facts.detail()["property"], "/count");
    assert!(facts.detail().get("context").is_none());
    assert!(event.message().contains("/limit"), "{}", event.message());
    let problems = facts.detail()["validation_problems"].as_array().unwrap();
    assert_eq!(problems.len(), 2);
    assert_eq!(problems[0]["code"], "parameters/invalid-type");
    assert_eq!(problems[0]["property"], "/count");
    assert_eq!(problems[0]["location"]["line"], 2);
    assert_eq!(problems[0]["location"]["column"], 8);
    assert_eq!(problems[1]["code"], "parameters/invalid-value");
    assert_eq!(problems[1]["property"], "/limit");
    assert_eq!(problems[1]["schema_path"], "/properties/limit/minimum");
    assert_eq!(problems[1]["minimum"], 1);
    assert_eq!(problems[0]["reason"], "type_mismatch");
    assert_eq!(problems[1]["reason"], "constraint_violation");
    assert_eq!(problems[1]["via"], "setter");
    assert_eq!(problems[1]["origin"], "caller");
    assert!(problems[1]["location"].get("line").is_none());

    let template = embedded_catalog().unwrap().select(facts.classification).unwrap();
    let mut value = serde_json::to_value(facts).unwrap();
    template.validate_facts(&value).unwrap();
    value["detail"]["validation_problems"][1]["unexpected"] = json!(true);
    assert!(template.validate_facts(&value).is_err());
}

#[test]
fn every_primary_schema_classification_admits_the_same_closed_summaries() {
    let catalog = embedded_catalog().unwrap();
    for code in [
        "parameters/invalid-type", "parameters/invalid-value", "parameters/missing",
        "parameters/unknown", "parameters/removed", "parameters/malformed-path",
        "parameters/missing-file", "system/file/not-readable", "schema/malformed",
    ] {
        let template = catalog.select(code.parse().unwrap()).unwrap();
        let mut facts = template.example().clone();
        facts["detail"]["validation_problems"] = json!([
            {"code": code, "property": "/count", "reason": "type_mismatch"},
            {"code": "parameters/invalid-value", "property": "/limit", "reason": "constraint_violation", "minimum": 1}
        ]);
        template.validate_facts(&facts).unwrap_or_else(|error| panic!("{code}: {error}"));
        facts["detail"]["validation_problems"][1]["unregistered_field"] = json!(1);
        assert!(template.validate_facts(&facts).is_err(), "{code} admits an extra field");
    }
}
