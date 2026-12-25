//! L1: the registered `output/required-property` template, its closed typed
//! detail, and the finding projection shared by error and warning grade.

use darkmatter::findings::{DiagnosticSource, Severity};
use darkmatter::user_events::EventSeverity;
use darkmatter::user_events::catalog::{embedded_catalog, embedded_sources};
use darkmatter::user_events::producer_contracts::{ContractMismatch, check_occurrence, check_record};
use darkmatter::user_events::prompt_completion::{
    REQUIRED_PROPERTY_CODE, RequiredPropertyCertainty, RequiredPropertyDetail, RequiredPropertyProblem,
};
use serde_json::{Value, json};

const PRODUCER: &str = "darkmatter.required_property";

fn detail(problem: RequiredPropertyProblem, certainty: RequiredPropertyCertainty) -> RequiredPropertyDetail {
    RequiredPropertyDetail { property: "revision".into(), problem, certainty }
}

/// The registered template's strict verdict on `detail` in its own example record.
fn registered_verdict(detail: Value) -> Result<(), String> {
    let catalog = embedded_catalog().expect("embedded catalog prepares");
    let template = catalog.select(REQUIRED_PROPERTY_CODE.parse().unwrap()).expect("registered template");
    let mut facts = template.example().clone();
    facts["detail"] = detail;
    template.validate_facts(&facts).map_err(|error| error.message)
}

#[test]
fn required_property_embedded_template_is_registered() {
    assert!(embedded_sources().iter().any(|(prefix, _)| *prefix == REQUIRED_PROPERTY_CODE));
    let catalog = embedded_catalog().expect("embedded catalog prepares");
    let template = catalog.select(REQUIRED_PROPERTY_CODE.parse().unwrap()).expect("registered template");
    assert_eq!(template.prefix(), REQUIRED_PROPERTY_CODE);
}

#[test]
fn required_property_renders_each_problem_and_certainty() {
    use RequiredPropertyCertainty::{Certain, Possible};
    use RequiredPropertyProblem::{Invalid, Missing};
    let cases = [
        (Missing, Certain, "`revision` is missing at completion"),
        (Missing, Possible, "`revision` may be missing at completion"),
        (Invalid, Certain, "`revision` is invalid at completion"),
        (Invalid, Possible, "`revision` may be invalid at completion"),
    ];
    for (problem, certainty, expected) in cases {
        let record = detail(problem, certainty).finding(Severity::Error, None);
        let occurrence = record.event.occurrence().expect("classified finding").clone();
        check_occurrence(PRODUCER, &occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
        let event = occurrence.finished();
        assert_eq!(event.title(), "Required Prompt Property");
        assert!(event.message().contains(expected), "{problem:?}/{certainty:?}: {}", event.message());
        assert_eq!(record.message, event.message());
    }
}

#[test]
fn required_property_detail_rejects_an_unknown_problem() {
    let detail = json!({"property": "revision", "problem": "absent", "certainty": "certain"});
    assert!(serde_json::from_value::<RequiredPropertyDetail>(detail.clone()).is_err());
    assert!(registered_verdict(detail.clone()).is_err());
    let record = json!({"code": REQUIRED_PROPERTY_CODE, "detail": detail});
    assert!(matches!(check_record(&[PRODUCER], &record), Err(ContractMismatch::InvalidRecord { .. })));
}

#[test]
fn required_property_detail_rejects_an_unknown_certainty() {
    let detail = json!({"property": "revision", "problem": "missing", "certainty": "likely"});
    assert!(serde_json::from_value::<RequiredPropertyDetail>(detail.clone()).is_err());
    assert!(registered_verdict(detail).is_err());
}

#[test]
fn required_property_detail_rejects_an_extra_field() {
    let detail = json!({"property": "revision", "problem": "missing", "certainty": "certain", "certain": true});
    assert!(serde_json::from_value::<RequiredPropertyDetail>(detail.clone()).is_err());
    assert!(registered_verdict(detail.clone()).is_err());
    let record = json!({"code": REQUIRED_PROPERTY_CODE, "detail": detail});
    assert!(matches!(check_record(&[PRODUCER], &record), Err(ContractMismatch::UnclaimedPath { .. })));
}

#[test]
fn required_property_detail_round_trips_its_tokens() {
    let typed = detail(RequiredPropertyProblem::Invalid, RequiredPropertyCertainty::Possible);
    let value = serde_json::to_value(&typed).unwrap();
    assert_eq!(value, json!({"property": "revision", "problem": "invalid", "certainty": "possible"}));
    assert!(registered_verdict(value.clone()).is_ok());
    assert_eq!(serde_json::from_value::<RequiredPropertyDetail>(value).unwrap(), typed);
}

#[test]
fn required_property_warning_uses_the_error_template() {
    let typed = detail(RequiredPropertyProblem::Missing, RequiredPropertyCertainty::Possible);
    let error = typed.finding(Severity::Error, None).user_event().expect("classified error");
    let warning_record = typed.finding(Severity::Warning, None);
    let warning = warning_record.user_event().expect("classified warning");
    assert_eq!(error.severity(), EventSeverity::Error);
    assert_eq!(warning.severity(), EventSeverity::Warn);
    assert_eq!(warning_record.severity, Severity::Warning);
    assert_eq!((warning.title(), warning.message()), (error.title(), error.message()));
    check_occurrence(PRODUCER, warning_record.event.occurrence().unwrap()).unwrap_or_else(|mismatch| panic!("{mismatch}"));
}

#[test]
fn required_property_finding_has_no_injected_certain() {
    let record = detail(RequiredPropertyProblem::Missing, RequiredPropertyCertainty::Certain).finding(Severity::Error, None);
    let detail = record.event.occurrence().expect("classified finding").facts().detail().clone();
    assert_eq!(detail, json!({"property": "revision", "problem": "missing", "certainty": "certain"}));
}

#[test]
fn required_property_finding_keeps_a_file_only_location() {
    let source = DiagnosticSource::file_only(Some("prompt.md".into()));
    let record = detail(RequiredPropertyProblem::Missing, RequiredPropertyCertainty::Certain)
        .finding(Severity::Error, Some(source));
    let location = record.event.occurrence().unwrap().facts().location.clone().expect("placed finding");
    assert_eq!((location.file.as_str(), location.line), ("prompt.md", None));
}
