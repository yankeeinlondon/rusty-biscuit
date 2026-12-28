//! F1/L1: the positive-duration rule `retry` and `resume` delays share, and
//! the `lifecycle/invalid-value/duration` event Darkmatter's lifecycle
//! producer builds from its refusal.
//!
//! Preparation and handler-time evaluation through a host are proven in
//! Claudine's executor tests; this file walks the shared validator once and
//! proves the producer's facts and template.

use std::path::PathBuf;
use std::time::Duration;

use darkmatter::lifecycle::duration::{DurationRule, PositiveDurationError, parse_positive_duration};
use darkmatter::lifecycle::error::LifecycleError;
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::json;

#[test]
fn valid_delays_parse_to_their_exact_duration() {
    for (input, expected) in [
        ("2s", Duration::from_secs(2)),
        ("0.5s", Duration::from_millis(500)),
        ("5 min", Duration::from_secs(300)),
        ("1 hour", Duration::from_secs(3600)),
        (" 30 seconds ", Duration::from_secs(30)),
        ("0.000000001s", Duration::from_nanos(1)),
    ] {
        assert_eq!(parse_positive_duration(input), Ok(expected), "{input:?}");
    }
}

#[test]
fn every_refused_delay_names_its_reason_and_grammar_rule() {
    let malformed = |input: &str| match parse_positive_duration(input) {
        Err(PositiveDurationError::Malformed(syntax)) => (syntax.rule, syntax.unit),
        other => panic!("{input:?}: {other:?}"),
    };
    assert_eq!(malformed("2 mins"), (DurationRule::UnknownUnit, Some("mins".to_string())));
    assert_eq!(malformed("500ms"), (DurationRule::UnknownUnit, Some("ms".to_string())));
    assert_eq!(malformed(""), (DurationRule::Empty, None));
    assert_eq!(malformed("   "), (DurationRule::Empty, None));
    // The grammar has no sign: a leading minus is not a number.
    assert_eq!(malformed("-2s"), (DurationRule::NoNumber, None));
    assert_eq!(malformed("soon"), (DurationRule::NoNumber, None));
    assert_eq!(malformed("2"), (DurationRule::MissingUnit, None));
    assert_eq!(malformed("1.2.3s"), (DurationRule::InvalidNumber, None));

    for zero in ["0s", "0.0 min", "0h"] {
        assert_eq!(parse_positive_duration(zero), Err(PositiveDurationError::NonPositive), "{zero:?}");
    }
    let overflow = format!("{}h", "9".repeat(30));
    let infinite = format!("{}s", "9".repeat(400));
    for out_of_range in ["0.0000000001s", overflow.as_str(), infinite.as_str()] {
        assert_eq!(parse_positive_duration(out_of_range), Err(PositiveDurationError::OutOfRange), "{out_of_range:?}");
    }
}

#[test]
fn the_lifecycle_producer_sends_the_duration_facts_and_never_the_parser_sentence() {
    let cases = [
        (parse_positive_duration("2 mins").unwrap_err(), json!({"reason": "malformed", "duration_fault": "unknown_unit", "unit": "mins"}),
            "Its unit (mins) is not seconds, minutes, or hours."),
        (parse_positive_duration("-1s").unwrap_err(), json!({"reason": "malformed", "duration_fault": "no_number"}),
            "a delay cannot be negative"),
        (PositiveDurationError::NonPositive, json!({"reason": "non_positive"}), "remove `delay` to continue without waiting"),
        (PositiveDurationError::OutOfRange, json!({"reason": "out_of_range"}), "too long to wait for, or too short to measure"),
    ];
    for (source, facts, says) in cases {
        let error = LifecycleError::LifecycleInvalidDuration {
            source_path: PathBuf::from("doc.md").into(),
            property: "failure[0].resume.delay".into(),
            event: "failure".into(),
            source: source.clone(),
        };
        let records = error_diagnostics(&error);
        let occurrence = records[0].event.occurrence().cloned().unwrap_or_else(|| panic!("{error} has no occurrence"));
        assert_eq!(occurrence.facts().classification.as_str(), "lifecycle/invalid-value/duration");
        let mut expected = json!({"property": "failure[0].resume.delay", "event": "failure", "certain": true});
        expected.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
        assert_eq!(occurrence.facts().detail(), &expected, "{source:?}");
        assert_eq!(occurrence.facts().location.as_ref().map(|location| location.file.as_str()), Some("doc.md"));
        for producer in ["darkmatter.lifecycle_error", "lifecycle.invalid_value_family"] {
            check_occurrence(producer, &occurrence).unwrap_or_else(|mismatch| panic!("{source:?}: {mismatch}"));
        }
        let event = occurrence.finished();
        assert_eq!(event.title(), "Invalid Delay: failure[0].resume.delay");
        assert!(event.message().contains(says), "{source:?}: {}", event.message());
        assert!(event.message().contains("recovery in the `failure` event"), "{}", event.message());
        assert!(!event.message().contains(&source.to_string()), "the native sentence is not quoted: {}", event.message());
    }
}
