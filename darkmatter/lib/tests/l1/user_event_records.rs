use std::num::NonZeroUsize;

use chrono::{DateTime, Utc};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::DarkmatterSchemas;
use darkmatter::user_events::{
    EventDisposition, EventFacts, EventFactsError, EventLocation, EventOrigin,
    EventRelated, EventSeverity, EventTrailFrame, EventTrailLabel, UserEvent,
    calculate_retry_at,
};
use serde::Serialize;
use serde_json::{Value, json};

fn at() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-03T12:34:56.123456789+02:30").unwrap().with_timezone(&Utc)
}

fn warning() -> EventFacts {
    #[derive(Serialize)]
    struct Detail { name: &'static str }
    let mut facts = EventFacts::new(
        "interpolate/undefined-untyped".parse().unwrap(), Detail { name: "nmae" }, EventSeverity::Warn, at(),
    ).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts
}

fn location() -> EventLocation {
    EventLocation { file: "doc.md".into(), line: NonZeroUsize::new(1), column: NonZeroUsize::new(2), section: None }
}

#[test]
fn typed_facts_derive_segments_and_omit_unavailable_fields() {
    let value = serde_json::to_value(warning()).unwrap();
    assert_eq!(value, json!({
        "code": "interpolate/undefined-untyped", "type": "interpolate", "subtype": "undefined-untyped",
        "severity": "warn", "app": "md", "at": "2026-12-03T10:04:56.123456789Z", "origin": "author",
        "disposition": "correctable", "trail": [], "related": [], "detail": {"name": "nmae"},
    }));
    let event = UserEvent::new(warning(), None, "Unknown name", "Use `name`.").unwrap();
    let finished = serde_json::to_value(event).unwrap();
    for (key, value) in value.as_object().unwrap() { assert_eq!(&finished[key], value, "{key}"); }
    assert_eq!(finished["title"], "Unknown name");
    assert_eq!(finished["message"], "Use `name`.");
    assert!(!finished.as_object().unwrap().contains_key("cause"));
}

#[test]
fn template_severity_override_and_fallback_keep_observed_time() {
    let mut facts = warning();
    facts.severity_override = Some(EventSeverity::Warn);
    let event = UserEvent::new(facts, Some(EventSeverity::Error), "Warning", "Body").unwrap();
    assert_eq!(event.severity(), EventSeverity::Warn);
    assert_eq!(event.facts().at, at());
    let event = UserEvent::new(warning(), Some(EventSeverity::Info), "Notice", "Body").unwrap();
    assert_eq!(event.severity(), EventSeverity::Info);
    let event = UserEvent::new(warning(), None, "interpolate/undefined-untyped", "The message for this event could not be prepared.").unwrap();
    assert_eq!(event.severity(), EventSeverity::Warn);
    assert_eq!(serde_json::to_value(event).unwrap()["detail"]["name"], "nmae");
}

#[test]
fn actionable_facts_require_metadata_as_a_pair() {
    for severity in [EventSeverity::Error, EventSeverity::Warn, EventSeverity::Info, EventSeverity::Debug] {
        let mut facts = EventFacts::new("internal/bug".parse().unwrap(), json!({}), severity, at()).unwrap();
        let routine = matches!(severity, EventSeverity::Info | EventSeverity::Debug);
        assert_eq!(serde_json::to_value(&facts).is_ok(), routine);
        assert_eq!(UserEvent::new(facts.clone(), None, "Title", "").is_ok(), routine);
        facts.origin = Some(EventOrigin::Internal);
        assert!(serde_json::to_value(&facts).is_err());
        facts.disposition = Some(EventDisposition::Unrecoverable);
        assert!(serde_json::to_value(&facts).is_ok());
    }
}

#[test]
fn detail_is_an_object_and_title_is_plain_single_line_text() {
    for detail in [Value::Null, json!([]), json!("name"), json!(123), json!(true)] {
        assert!(matches!(EventFacts::new("internal/bug".parse().unwrap(), detail, EventSeverity::Error, at()), Err(EventFactsError::DetailNotObject)));
    }
    for title in ["", "  ", "two\nlines", "tab\there", "escape\u{1b}", "two\u{2028}lines", "two\u{2029}paragraphs"] {
        assert!(matches!(UserEvent::new(warning(), None, title, "Body"), Err(EventFactsError::InvalidTitle)));
    }
    assert!(UserEvent::new(warning(), None, "Unknown `name`", "").is_ok());
}

#[test]
fn immediate_cause_uses_own_classification_and_cannot_publish_a_nested_cause() {
    let mut facts = warning();
    facts.classification = "agent/plan-capped/weekly".parse().unwrap();
    facts.origin = Some(EventOrigin::Provider);
    facts.disposition = Some(EventDisposition::Throttled);
    facts.retry_at = Some(at());
    let mut cause = UserEvent::new(facts, None, "Weekly cap", "Wait.").unwrap();
    cause.cause = Some(UserEvent::new(warning(), None, "Discarded deeper cause", "").unwrap().into());
    let mut event = UserEvent::new(warning(), None, "Unknown name", "Body").unwrap();
    event.cause = Some(cause.into());
    let value = serde_json::to_value(event).unwrap();
    assert_eq!(value["cause"]["code"], "agent/plan-capped/weekly");
    assert_eq!(value["cause"]["kind"], "weekly");
    assert_eq!(value["cause"]["type"], "agent");
    assert_eq!(value["cause"]["retry_at"], "2026-12-03T10:04:56.123456789Z");
    assert!(!value["cause"].as_object().unwrap().contains_key("cause"));
}

#[test]
fn evidence_preserves_host_nouns_property_and_original_iteration_position() {
    let mut facts = warning();
    facts.location = Some(location());
    facts.trail = vec![
        EventTrailFrame::Sequence { label: "build".into(), property: "sequence".into(), location: None },
        EventTrailFrame::Group { label: "prepare".into(), property: "sequence[0].group".into(), location: None },
        EventTrailFrame::Task { label: "compile".into(), property: "sequence[0].group[1].prompt".into(), location: Some(location()) },
        EventTrailFrame::Included { file: Some("parent.md".into()), line: NonZeroUsize::new(3) },
        EventTrailFrame::Iteration { collection: "teams".into(), label: EventTrailLabel::Index(0) },
        EventTrailFrame::Iteration { collection: "teams".into(), label: EventTrailLabel::Name("west".into()) },
    ];
    facts.related.push(EventRelated { location: location(), note: "first declared here".into() });
    let value = serde_json::to_value(facts).unwrap();
    assert_eq!(value["location"], json!({"file":"doc.md","line":1,"column":2}));
    assert_eq!(value["trail"].as_array().unwrap().iter().map(|frame| frame["frame"].as_str().unwrap()).collect::<Vec<_>>(), ["sequence", "group", "task", "included", "iteration", "iteration"]);
    assert_eq!(value["trail"][2]["property"], "sequence[0].group[1].prompt");
    assert_eq!(value["trail"][2]["file"], "doc.md");
    assert_eq!(value["trail"][4]["label"], 0);
    assert_eq!(value["trail"][5]["label"], "west");
    assert_eq!(value["related"][0]["note"], "first declared here");
    let dir = tempfile::tempdir().unwrap();
    let schemas = DarkmatterSchemas::new(crate::request_support::context_at(dir.path()));
    assert_eq!(schema_problems(&schemas, "event_facts", value), Vec::<String>::new());
}

#[test]
fn observation_and_retry_times_share_utc_precision_normalization() {
    for (input, expected) in [
        ("2026-12-03T12:00:00+02:00", "2026-12-03T10:00:00Z"),
        ("2026-12-03T12:00:00.123+02:00", "2026-12-03T10:00:00.123Z"),
        ("2026-12-03T12:00:00.123456+02:00", "2026-12-03T10:00:00.123456Z"),
        ("2026-12-03T12:00:00.123456789+02:00", "2026-12-03T10:00:00.123456789Z"),
    ] {
        let mut facts = warning();
        facts.at = DateTime::parse_from_rfc3339(input).unwrap().with_timezone(&Utc);
        facts.retry_at = Some(facts.at);
        let value = serde_json::to_value(facts).unwrap();
        assert_eq!(value["at"], expected);
        assert_eq!(value["retry_at"], expected);
    }
}

#[test]
fn retry_uses_later_usable_bound_and_rejects_negative_or_overflowing_delay() {
    let observed = DateTime::parse_from_rfc3339("2026-12-03T10:00:00Z").unwrap().with_timezone(&Utc);
    let absolute = "2026-12-03T12:01:00+02:00";
    assert_eq!(calculate_retry_at(observed, Some(absolute), Some(120_000)).unwrap().to_rfc3339(), "2026-12-03T10:02:00+00:00");
    assert_eq!(calculate_retry_at(observed, Some(absolute), Some(0)).unwrap().to_rfc3339(), "2026-12-03T10:01:00+00:00");
    assert_eq!(calculate_retry_at(observed, Some("not a timestamp"), Some(0)), Some(observed));
    assert_eq!(calculate_retry_at(observed, None, None), None);
    assert_eq!(calculate_retry_at(observed, Some("bad"), Some(-1)), None);
    assert_eq!(calculate_retry_at(observed, None, Some(i64::MAX)), None);
    assert_eq!(calculate_retry_at(DateTime::<Utc>::MAX_UTC, None, Some(1)), None);
    assert_eq!(calculate_retry_at(observed, Some(absolute), Some(-1)), calculate_retry_at(observed, Some(absolute), None));
}

fn schema_problems(schemas: &DarkmatterSchemas, kind: &str, value: Value) -> Vec<String> {
    let yaml = serde_yaml_ng::to_string(&json!({"$schema": {"event": format!("{kind}(required)@darkmatter:user-event")}, "event": value})).unwrap();
    let markdown: Markdown = format!("---\n{yaml}---\nBody\n").into();
    schemas.validate(&markdown).unwrap().problems.into_iter().map(|problem| format!("{}: {}", problem.path, problem.message)).collect()
}

#[test]
fn shipped_fact_and_finished_schemas_accept_public_records_and_reject_wrong_shape() {
    let _ = include_str!("../../../registration/partials/user-event.yaml");
    let _ = include_str!("../../../registration/partials/classification.yaml");
    let dir = tempfile::tempdir().unwrap();
    let schemas = DarkmatterSchemas::new(crate::request_support::context_at(dir.path()));
    let facts = serde_json::to_value(warning()).unwrap();
    assert_eq!(schema_problems(&schemas, "event_facts", facts.clone()), Vec::<String>::new());
    let cause = UserEvent::new(warning(), None, "Unknown name", "Body").unwrap();
    let mut event = UserEvent::new(warning(), None, "Unknown name", "Body").unwrap();
    event.cause = Some(cause.clone().into());
    let finished = serde_json::to_value(event).unwrap();
    assert_eq!(schema_problems(&schemas, "user_event", finished.clone()), Vec::<String>::new());
    assert_eq!(schema_problems(&schemas, "user_event_cause", serde_json::to_value(cause).unwrap()), Vec::<String>::new());
    assert!(!schema_problems(&schemas, "user_event", facts).is_empty());
    for key in ["code", "type", "subtype", "severity", "at", "trail", "related", "detail", "title", "message", "origin", "disposition"] {
        let mut invalid = finished.clone();
        invalid.as_object_mut().unwrap().remove(key);
        assert!(!schema_problems(&schemas, "user_event", invalid).is_empty(), "missing {key}");
    }
    for (key, wrong) in [("detail", json!("wrong")), ("trail", Value::Null), ("severity", json!("warning")), ("at", json!("not a timestamp"))] {
        let mut invalid = finished.clone();
        invalid[key] = wrong;
        assert!(!schema_problems(&schemas, "user_event", invalid).is_empty(), "wrong {key}");
    }
    let routine = EventFacts::new("internal/bug".parse().unwrap(), json!({"invariant": "unreachable_arm"}), EventSeverity::Info, at()).unwrap();
    assert_eq!(schema_problems(&schemas, "event_facts", serde_json::to_value(&routine).unwrap()), Vec::<String>::new());
    let routine = UserEvent::new(routine, None, "Notice", "").unwrap();
    assert_eq!(schema_problems(&schemas, "user_event", serde_json::to_value(routine).unwrap()), Vec::<String>::new());
    let mut nested = finished.clone();
    nested["cause"]["cause"] = finished["cause"].clone();
    assert!(!schema_problems(&schemas, "user_event", nested).is_empty());
    let mut internal = finished;
    internal["excerpt"] = json!("must remain internal");
    assert!(!schema_problems(&schemas, "user_event", internal).is_empty());
}

#[test]
fn declared_facets_list_every_value_a_record_serializes() {
    use darkmatter::user_events::EventApp;
    let text = |value: Value| value.as_str().unwrap().to_string();
    // Each match fails to compile when a variant is added, so its list, and
    // the shipped declarations, gain the value with it.
    let severities = [EventSeverity::Error, EventSeverity::Warn, EventSeverity::Info, EventSeverity::Debug];
    let routine: Vec<String> = severities.into_iter().filter(|severity| match severity {
        EventSeverity::Error | EventSeverity::Warn => false,
        EventSeverity::Info | EventSeverity::Debug => true,
    }).map(|severity| text(json!(severity))).collect();
    let severities: Vec<String> = severities.into_iter().map(|severity| text(json!(severity))).collect();
    let origins: Vec<String> = [EventOrigin::Author, EventOrigin::Caller, EventOrigin::Provider, EventOrigin::Environment, EventOrigin::Internal]
        .into_iter().inspect(|origin| match origin {
            EventOrigin::Author | EventOrigin::Caller | EventOrigin::Provider | EventOrigin::Environment | EventOrigin::Internal => {}
        }).map(|origin| text(json!(origin))).collect();
    let dispositions: Vec<String> = [
        EventDisposition::Transient, EventDisposition::Throttled, EventDisposition::Correctable,
        EventDisposition::NeedsInput, EventDisposition::Unrecoverable,
    ].into_iter().inspect(|disposition| match disposition {
        EventDisposition::Transient | EventDisposition::Throttled | EventDisposition::Correctable
        | EventDisposition::NeedsInput | EventDisposition::Unrecoverable => {}
    }).map(|disposition| text(json!(disposition))).collect();
    let apps: Vec<String> = [EventApp::Md, EventApp::Claudine, EventApp::Dmls].into_iter().inspect(|app| match app {
        EventApp::Md | EventApp::Claudine | EventApp::Dmls => {}
    }).map(|app| text(json!(app))).collect();

    let events: Value = serde_yaml_ng::from_str(include_str!("../../../registration/partials/user-event.yaml")).unwrap();
    let error: Value = serde_yaml_ng::from_str(include_str!("../../../registration/partials/error.yaml")).unwrap();
    let declared = |document: &Value, pointer: &str| -> Vec<String> {
        let declaration = document.pointer(pointer).unwrap_or_else(|| panic!("{pointer}"));
        let declaration = declaration.get(0).unwrap_or(declaration).as_str().unwrap();
        let members = declaration.strip_prefix("enum(").unwrap().split([';', ')']).next().unwrap();
        members.split(',').map(|member| member.trim().to_string()).collect()
    };
    for (document, pointer, expected) in [
        (&events, "/types/event_common/app", &apps),
        (&events, "/types/event_action/severity", &severities),
        (&events, "/types/event_action/origin", &origins),
        (&events, "/types/event_action/disposition", &dispositions),
        (&events, "/types/event_routine/severity", &routine),
        (&events, "/types/finished_record/severity", &severities),
        (&events, "/types/finished_record/origin", &origins),
        (&events, "/types/finished_record/disposition", &dispositions),
        (&events, "/types/cancellation_error/origin", &origins),
        (&events, "/types/cancellation_error/disposition", &dispositions),
        (&error, "/types/err/severity", &severities),
        (&error, "/types/err/app", &apps),
        (&error, "/types/err/origin", &origins),
        (&error, "/types/err/disposition", &dispositions),
    ] {
        assert_eq!(&declared(document, pointer), expected, "{pointer}");
    }
}
