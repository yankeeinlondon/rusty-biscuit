//! A public error record in frontmatter is judged by the contract its own
//! `code` selects: every invalid field is a located problem.

use std::error::Error;

use darkmatter::lifecycle::cancellation::CancellationCause;
use darkmatter::lifecycle::context::LifecycleErrorInfo;
use darkmatter::lifecycle::envelope::{DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION, DiagnosticCatalog, DiagnosticSnapshot};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::DarkmatterSchemas;
use serde_json::{Value, json};

/// Where the problems of `record`, judged as `kind`, are: each problem's
/// JSON pointer, with a missing or undeclared key appended.
fn refusals(kind: &str, record: &Value) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let schemas = DarkmatterSchemas::new(crate::request_support::context_at(dir.path()));
    let document = json!({"$schema": {"event": format!("{kind}(required)@darkmatter:user-event")}, "event": record});
    let markdown: Markdown = format!("---\n{}---\nBody\n", serde_yaml_ng::to_string(&document).unwrap()).into();
    let report = schemas.validate(&markdown).unwrap();
    let mut places: Vec<String> = report.problems.iter().map(|problem| {
        let key = problem.property.as_ref().or(problem.offending_property.as_ref());
        format!("{}{}", problem.path, key.map_or_else(String::new, |key| format!("/{key}")))
    }).collect();
    places.sort();
    places
}

/// The `shell/failed` record of a command that exited with status 1.
fn shell_failure() -> Value {
    json!({
        "code": "shell/failed", "type": "shell", "subtype": "failed", "severity": "error", "app": "md",
        "at": "2026-12-05T00:00:00Z", "title": "Command failed", "message": "Command exited.",
        "origin": "environment", "disposition": "correctable", "trail": [], "related": [],
        "detail": {"reason": "execution_failed", "exit_code": 1},
    })
}

/// A two-change `resume` refusal: a three-segment code with nested detail.
fn resume_refusal() -> Value {
    let mut record = shell_failure();
    for (key, value) in [("code", "lifecycle/not-allowed/resume"), ("type", "lifecycle"), ("subtype", "not-allowed"), ("kind", "resume")] {
        record[key] = json!(value);
    }
    record["detail"] = json!({
        "reason": "resume_incompatible",
        "changed": [{"property": "model", "before": "a", "after": "b"}, {"property": "overlay"}],
    });
    record
}

/// What a cell does to the field at a pointer.
enum Edit {
    Remove,
    Set(Value),
}
use Edit::{Remove, Set};

fn edited(record: &Value, pointer: &str, edit: &Edit) -> Value {
    let mut record = record.clone();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = record.pointer_mut(parent).unwrap();
    match (edit, parent) {
        (Remove, Value::Object(fields)) => { fields.remove(key).expect("a removed field is present"); }
        (Set(value), Value::Object(fields)) => { fields.insert(key.to_string(), value.clone()); }
        (Set(value), Value::Array(items)) => items[key.parse::<usize>().unwrap()] = value.clone(),
        _ => panic!("{pointer}: not editable"),
    }
    record
}

/// Asserts every `(pointer, edit, where the problem is)` cell of `control`.
fn assert_refused(kind: &str, control: &Value, cells: &[(&str, Edit, &str)]) {
    assert_eq!(refusals(kind, control), Vec::<String>::new(), "the {kind} control");
    let mut wrong = Vec::new();
    for (pointer, edit, expected) in cells {
        let record = edited(control, pointer, edit);
        let found = refusals(kind, &record);
        let expected = format!("/event{expected}");
        if !found.contains(&expected) {
            wrong.push(format!("{pointer} = {:?}: expected {expected}, found {found:?}", record.pointer(pointer)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn assert_accepted(kind: &str, control: &Value, cells: &[(&str, Edit)]) {
    for (pointer, edit) in cells {
        let record = edited(control, pointer, edit);
        assert_eq!(refusals(kind, &record), Vec::<String>::new(), "{pointer} = {:?}", record.pointer(pointer));
    }
}

#[test]
fn a_code_and_its_segments_agree() {
    assert_refused("user_event", &shell_failure(), &[
        ("/code", Remove, "/code"),
        ("/code", Set(Value::Null), "/code"),
        ("/code", Set(json!(3)), "/code"),
        ("/code", Set(json!("")), "/code"),
        ("/code", Set(json!("shell/vanished")), "/code"),
        ("/code", Set(json!("system/cpu")), "/code"),
        ("/type", Remove, "/type"),
        ("/type", Set(Value::Null), "/type"),
        ("/type", Set(json!(3)), "/type"),
        ("/type", Set(json!("lifecycle")), "/type"),
        ("/subtype", Remove, "/subtype"),
        ("/subtype", Set(Value::Null), "/subtype"),
        ("/subtype", Set(json!(3)), "/subtype"),
        ("/subtype", Set(json!("not-allowed")), "/subtype"),
        ("/kind", Set(json!("resume")), "/kind"),
        ("/kind", Set(Value::Null), "/kind"),
    ]);
    assert_refused("user_event", &resume_refusal(), &[
        ("/kind", Remove, "/kind"),
        ("/kind", Set(Value::Null), "/kind"),
        ("/kind", Set(json!("shell")), "/kind"),
    ]);
}

#[test]
fn the_envelope_fields_hold_their_declared_values() {
    let mut control = shell_failure();
    control["location"] = json!({"file": "doc.md", "line": 1, "column": 2});
    assert_refused("user_event", &control, &[
        ("/severity", Remove, "/severity"),
        ("/severity", Set(Value::Null), "/severity"),
        ("/severity", Set(json!(1)), "/severity"),
        ("/severity", Set(json!("warning")), "/severity"),
        ("/app", Remove, "/app"),
        ("/app", Set(Value::Null), "/app"),
        ("/app", Set(json!("other")), "/app"),
        ("/at", Remove, "/at"),
        ("/at", Set(Value::Null), "/at"),
        ("/at", Set(json!("yesterday")), "/at"),
        ("/retry_at", Set(Value::Null), "/retry_at"),
        ("/retry_at", Set(json!("later")), "/retry_at"),
        ("/title", Remove, "/title"),
        ("/title", Set(Value::Null), "/title"),
        ("/title", Set(json!("")), "/title"),
        ("/message", Remove, "/message"),
        ("/message", Set(Value::Null), "/message"),
        ("/location", Set(Value::Null), "/location"),
        ("/location", Set(json!("doc.md")), "/location"),
        ("/location/path", Set(json!("doc.md")), "/location/path"),
        ("/location/line", Set(json!(0)), "/location/line"),
        ("/location/line", Set(Value::Null), "/location/line"),
        ("/location/column", Set(json!(1.5)), "/location/column"),
    ]);
    assert_accepted("user_event", &control, &[
        ("/severity", Set(json!("warn"))),
        ("/severity", Set(json!("info"))),
        ("/severity", Set(json!("debug"))),
        ("/app", Set(json!("claudine"))),
        ("/app", Set(json!("dmls"))),
        ("/retry_at", Set(json!("2026-12-05T01:00:00Z"))),
        ("/message", Set(json!(""))),
        ("/location", Remove),
    ]);
}

#[test]
fn origin_and_disposition_go_together_on_an_actionable_record() {
    for severity in ["error", "warn"] {
        let control = edited(&shell_failure(), "/severity", &Set(json!(severity)));
        assert_refused("user_event", &control, &[
            ("/origin", Remove, "/origin"),
            ("/disposition", Remove, "/disposition"),
            ("/origin", Set(Value::Null), "/origin"),
            ("/disposition", Set(Value::Null), "/disposition"),
            ("/origin", Set(json!("weather")), "/origin"),
            ("/disposition", Set(json!("hopeless")), "/disposition"),
        ]);
        let neither = edited(&edited(&control, "/origin", &Remove), "/disposition", &Remove);
        assert_eq!(refusals("user_event", &neither), ["/event/disposition", "/event/origin"], "{severity}");
    }
    for severity in ["info", "debug"] {
        let control = edited(&shell_failure(), "/severity", &Set(json!(severity)));
        assert_refused("user_event", &control, &[("/origin", Remove, "/origin"), ("/disposition", Remove, "/disposition")]);
        let neither = edited(&edited(&control, "/origin", &Remove), "/disposition", &Remove);
        assert_eq!(refusals("user_event", &neither), Vec::<String>::new(), "{severity}");
    }
}

#[test]
fn trail_and_related_are_lists_of_declared_frames() {
    let mut control = shell_failure();
    control["trail"] = json!([{"frame": "included", "file": "a.md"}, {"frame": "iteration", "collection": "rows", "label": 0}]);
    control["related"] = json!([{"file": "a.md", "note": "first"}, {"file": "b.md", "note": "second"}]);
    assert_refused("user_event", &control, &[
        ("/trail", Remove, "/trail"),
        ("/trail", Set(Value::Null), "/trail"),
        ("/trail", Set(json!("a.md")), "/trail"),
        ("/trail/1", Set(json!("a.md")), "/trail/1"),
        ("/trail", Set(json!(["a.md", "b.md"])), "/trail/0"),
        ("/trail", Set(json!(["a.md", "b.md"])), "/trail/1"),
        ("/trail/0/frame", Set(json!("loop")), "/trail/0/frame"),
        ("/trail/0/file", Set(Value::Null), "/trail/0/file"),
        ("/related", Remove, "/related"),
        ("/related", Set(Value::Null), "/related"),
        ("/related", Set(json!("a.md")), "/related"),
        ("/related/1", Set(json!("a.md")), "/related/1"),
        ("/related", Set(json!([1, 2])), "/related/0"),
        ("/related", Set(json!([1, 2])), "/related/1"),
    ]);
    assert_accepted("user_event", &control, &[
        ("/trail", Set(json!([]))),
        ("/related", Set(json!([]))),
        ("/trail/1/label", Set(json!("west"))),
    ]);
}

#[test]
fn detail_follows_the_codes_own_declaration() {
    assert_refused("user_event", &shell_failure(), &[
        ("/detail", Remove, "/detail"),
        ("/detail", Set(Value::Null), "/detail"),
        ("/detail", Set(json!([])), "/detail"),
        ("/detail/weather", Set(json!("fine")), "/detail/weather"),
        ("/detail/certain", Set(json!("yes")), "/detail/certain"),
        ("/detail/exit_code", Set(json!(1.5)), "/detail/exit_code"),
        ("/detail/exit_code", Set(json!("1")), "/detail/exit_code"),
        ("/detail/exit_code", Set(Value::Null), "/detail/exit_code"),
        ("/detail/reason", Remove, "/detail/reason"),
    ]);
    assert_accepted("user_event", &shell_failure(), &[("/detail/exit_code", Remove)]);
    assert_refused("user_event", &resume_refusal(), &[
        ("/detail/changed/1", Set(json!("model")), "/detail/changed/1"),
        ("/detail/changed", Set(json!(["model", 2])), "/detail/changed/0"),
        ("/detail/changed", Set(json!(["model", 2])), "/detail/changed/1"),
        ("/detail/changed/1/property", Remove, "/detail/changed/1/property"),
        ("/detail/changed/0/before", Set(json!(3)), "/detail/changed/0/before"),
        ("/detail/changed/0/before", Set(Value::Null), "/detail/changed/0/before"),
        ("/detail/changed", Set(json!([])), "/detail/changed"),
    ]);
}

#[test]
fn a_contract_requiring_nothing_accepts_an_empty_detail_and_null_needs_a_declaration() {
    let record = |code: &str, detail: Value| {
        let mut segments = code.split('/');
        let mut record = shell_failure();
        record["code"] = json!(code);
        record["type"] = json!(segments.next());
        record["subtype"] = json!(segments.next());
        if let Some(kind) = segments.next() { record["kind"] = json!(kind); }
        record["detail"] = detail;
        record
    };
    assert_eq!(refusals("user_event", &record("session/interrupted", json!({}))), Vec::<String>::new());
    let unknown = record("parameters/unknown", json!({"reason": "unknown_key", "value": null}));
    assert_eq!(refusals("user_event", &unknown), Vec::<String>::new());
    assert_refused("user_event", &unknown, &[("/detail/property", Set(Value::Null), "/detail/property")]);
}

#[test]
fn an_immediate_cause_has_its_own_contract() {
    let mut control = resume_refusal();
    control["cause"] = shell_failure();
    assert_refused("user_event", &control, &[
        ("/cause", Set(Value::Null), "/cause"),
        ("/cause", Set(json!("shell/failed")), "/cause"),
        ("/cause/code", Set(json!("system/cpu")), "/cause/code"),
        ("/cause/subtype", Set(json!("not-allowed")), "/cause/subtype"),
        ("/cause/kind", Set(json!("resume")), "/cause/kind"),
        ("/cause/app", Remove, "/cause/app"),
        ("/cause/app", Set(Value::Null), "/cause/app"),
        ("/cause/app", Set(json!("other")), "/cause/app"),
        ("/cause/origin", Remove, "/cause/origin"),
        ("/cause/detail/changed", Set(json!([])), "/cause/detail/changed"),
        ("/cause/detail/exit_code", Set(json!(1.5)), "/cause/detail/exit_code"),
        ("/cause/cause", Set(shell_failure()), "/cause/cause"),
    ]);
    assert_accepted("user_event", &control, &[("/cause", Remove), ("/cause/app", Set(json!("dmls")))]);
    assert_refused("user_event_cause", &shell_failure(), &[
        ("/subtype", Set(json!("not-allowed")), "/subtype"),
        ("/detail/exit_code", Set(json!(1.5)), "/detail/exit_code"),
        ("/location", Set(Value::Null), "/location"),
    ]);
}

/// A host whose catalog knows only the routine cancellation code.
struct Cancellations;

impl DiagnosticCatalog for Cancellations {
    fn select(&self, _: &(dyn Error + 'static)) -> Option<DiagnosticSnapshot> { None }
    fn snapshot_for_error_kind(&self, _: &str, _: String) -> Option<DiagnosticSnapshot> { None }
    fn snapshot_for_code(&self, code: &str, message: String) -> Option<DiagnosticSnapshot> {
        Some(DiagnosticSnapshot {
            schema_version: DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION,
            category: "composition".into(),
            code: code.into(),
            disposition: "unrecoverable".into(),
            origin: "author".into(),
            severity: "warning".into(),
            detail: json!({}),
            message,
            cause: None,
            frontmatter_excerpt: None,
        })
    }
}

fn sibling_failure(error: LifecycleErrorInfo) -> LifecycleErrorInfo {
    CancellationCause::SiblingFailure { group: "checks".into(), leg: "lint".into(), error }.error_with(&Cancellations)
}

#[test]
fn a_cancellation_record_wraps_the_failure_that_began_it() {
    let cancelled = sibling_failure(LifecycleErrorInfo::from_action_failure_with(&Cancellations, "shell", "lint failed"));
    let control = cancelled.to_value();
    assert_eq!(control["code"], "composition.cancelled");
    let mut foreign = shell_failure();
    foreign["subtype"] = json!("not-allowed");
    assert_refused("cancellation_error", &control, &[
        ("/detail/group", Remove, "/detail/group"),
        ("/detail/group", Set(Value::Null), "/detail/group"),
        ("/detail/leg", Remove, "/detail/leg"),
        ("/detail/leg", Set(Value::Null), "/detail/leg"),
        ("/detail/group", Set(json!([])), "/detail/group"),
        ("/detail/leg", Set(json!([])), "/detail/leg"),
        ("/detail/cause", Remove, "/detail/cause"),
        ("/detail/cause", Set(Value::Null), "/detail/cause"),
        ("/detail/cause", Set(json!("shell/failed")), "/detail/cause"),
        ("/detail/cause", Set(json!({})), "/detail/cause/code"),
        ("/detail/cause", Set(foreign), "/detail/cause/subtype"),
        ("/detail/cause/schema_version", Set(json!(1)), "/detail/cause/schema_version"),
        ("/type", Set(json!("composition")), "/type"),
        ("/at", Set(json!("2026-12-05T00:00:00Z")), "/at"),
        ("/title", Set(json!("Cancelled")), "/title"),
        ("/severity", Set(json!("warn")), "/severity"),
    ]);
    let mut caused = resume_refusal();
    caused["cause"] = shell_failure();
    assert_accepted("cancellation_error", &control, &[
        ("/detail/group", Set(json!(""))),
        ("/detail/leg", Set(json!(""))),
        // Converted to text, as every declared string is.
        ("/detail/group", Set(json!(3))),
        ("/detail/leg", Set(json!(3))),
        ("/detail/cause", Set(caused)),
        ("/detail/cause", Set(sibling_failure(cancelled).to_value())),
    ]);
    assert_refused("cancellation_error", &edited(&control, "/detail/cause", &Set(control.clone())), &[
        ("/detail/cause/detail/cause/subtype", Set(json!("not-allowed")), "/detail/cause/detail/cause/subtype"),
    ]);
}

/// Document validation converts a scalar to the string its declaration asks
/// for before it judges the record, as it does for every frontmatter value;
/// an event's `detail`, whose types only its code knows, is judged as written.
#[test]
fn a_scalar_written_for_an_envelope_string_is_converted() {
    let mut control = shell_failure();
    control["trail"] = json!([{"frame": "iteration", "collection": "rows", "label": 0}]);
    assert_accepted("user_event", &control, &[
        ("/title", Set(json!(3))),
        ("/message", Set(json!(3))),
        ("/trail/0/label", Set(json!(true))),
    ]);
    assert_refused("user_event", &control, &[
        ("/title", Set(json!([])), "/title"),
        ("/message", Set(json!({})), "/message"),
        ("/trail/0/label", Set(json!([])), "/trail/0/label"),
        ("/detail/command", Set(json!(3)), "/detail/command"),
    ]);
}

#[test]
fn a_record_whose_fields_are_wrong_twice_is_reported_once_each() {
    let mut record = shell_failure();
    record["kind"] = Value::Null;
    record["detail"]["exit_code"] = json!(1.5);
    record["detail"]["weather"] = json!("fine");
    assert_eq!(refusals("user_event", &record), ["/event/detail/exit_code", "/event/detail/weather", "/event/kind"]);
}
