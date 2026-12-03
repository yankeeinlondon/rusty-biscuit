//! Claudine's half of the schema-key parity fixture
//! (`tests/fixtures/schema_keys/`): its embedded bundle judges the shared
//! sequence document with exactly the findings `expected.json` lists, which
//! DMLS's registered-host test publishes from the same shipped revision
//! (`darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs`).
//!
//! The document covers a root, group, leg, and step removal (one with a
//! `null` value), a closed group's misspelled key, near-miss advice on an
//! open step, unrelated step data (`owner`), the step's `agent` (never
//! advised), and a legal `group.fail_fast`. Lines and columns are one-based,
//! columns in UTF-8 bytes; the leg and step lines hold non-ASCII text before
//! the key.

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::schemas::{DarkmatterSchemas, Route, YamlOutcome};
use serde_json::{Value, json};

const DOCUMENT: &str = include_str!("../fixtures/schema_keys/sequence.yaml");
const EXPECTED: &str = include_str!("../fixtures/schema_keys/expected.json");

/// Each finding of `text` as `{code, severity, message, hint, instance_path,
/// line, column}`, problems then advice.
fn findings(text: &str) -> Vec<Value> {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("sequence.yaml");
    std::fs::write(&path, text).unwrap();
    let schemas = claudine::composition::schema::bundle::with_claudine_registration(DarkmatterSchemas::new(
        FileResolutionContext::new(dir.path()),
    ));
    let YamlOutcome::Validated(validation) = schemas.validate_yaml_document(text, &path).unwrap() else {
        panic!("the sequence file has a registered schema");
    };
    assert_eq!(validation.route, Route::Kind("sequence".into()));
    let report = validation.report;
    let record = |problem: &simplified_schema::ValidationProblem, severity: &str| {
        json!({
            "code": problem.code.diagnostic_code(),
            "severity": severity,
            "message": problem.message,
            "hint": problem.hint,
            "instance_path": problem.path,
            "line": problem.line,
            "column": problem.column,
        })
    };
    report
        .problems
        .iter()
        .map(|problem| record(problem, "error"))
        .chain(report.key_advice.iter().map(|advice| record(advice, "warning")))
        .collect()
}

#[test]
fn the_embedded_bundle_reports_the_parity_findings_for_lf_and_crlf() {
    let expected: Vec<Value> = serde_json::from_str(EXPECTED).unwrap();
    assert_eq!(findings(DOCUMENT), expected, "LF");
    assert_eq!(findings(&DOCUMENT.replace('\n', "\r\n")), expected, "CRLF");
}

/// An embedded schema advisory and the task grammar agree on where a valid
/// spelling may be installed. A reference only gets an owning-document hint.
#[test]
fn sequence_key_advice_follows_the_selected_executable_and_payload() {
    use claudine::composition::sequence::{SequenceSource, normalize::normalize_plan};
    use serde_json::Map;

    let variants = [
        (json!({}), &[][..]),
        (json!({"prompt": "./ask.md"}), &["with", "operation", "flow", "when"][..]),
        (json!({"shell": "echo ok"}), &["timeout", "when"][..]),
        (json!({"side_effect": {"set": {"hello": true}}}), &["when"][..]),
        (json!({"group": {"tasks": [{"name": "leg", "prompt": "./ask.md"}]}}), &["when"][..]),
        (json!({"task": "./task.yaml"}), &["when"][..]),
        (json!({"sequence": "./nested.md"}), &["with", "when"][..]),
        (json!({"sequence": []}), &["with", "when", "inline"][..]),
    ];
    let corrections = [
        ("wth", "with", json!({})),
        ("operaton", "operation", json!("review")),
        ("fow", "flow", json!("review")),
        ("timeot", "timeout", json!("45s")),
        ("whem", "when", json!("true")),
        ("looop", "loop", json!({"until": "true"})),
        ("initialze", "initialize", json!([])),
        ("strt", "start", json!([])),
        ("sucess", "success", json!([])),
        ("failre", "failure", json!([])),
        ("bloked", "blocked", json!([])),
        ("canceleld", "cancelled", json!([])),
        ("finalze", "finalize", json!([])),
        ("$schem", "$schema", json!({})),
        ("$stat", "$state", json!({})),
        ("templat", "template", json!({})),
    ];
    let fixture = tempfile::TempDir::new().unwrap();
    let origin = fixture.path().join("seq.yaml");
    let mut rows = Vec::new();
    let mut expected = Vec::new();
    for (variant, accepts) in variants {
        let map = variant.as_object().unwrap();
        for (index, (typo, key, value)) in corrections.iter().enumerate() {
            let mut row = map.clone();
            row.insert("name".into(), json!("stage"));
            let legal = accepts.contains(key) || index >= 5 && accepts.contains(&"inline");
            if legal {
                let mut fixed = row.clone();
                fixed.insert((*key).into(), value.clone());
                normalize_plan(&[Value::Object(fixed)], SequenceSource::Inline, &origin, true)
                    .unwrap_or_else(|error| panic!("{row:?}, {key}: {error}"));
                expected.push((format!("/sequence/{}", rows.len()), format!("did you mean `{key}`?")));
            } else if index >= 5 && map.get("sequence").is_some_and(Value::is_string) {
                expected.push((format!("/sequence/{}", rows.len()), format!(
                    "`{key}` belongs beside an inline `sequence:` list. Put it in the referenced document if it owns an inline list, or use an inline list here"
                )));
            }
            row.insert((*typo).into(), value.clone());
            rows.push(Value::Object(row));
        }
    }

    for (typo, executable, payload) in [
        ("promt", "prompt", json!("./ask.md")),
        ("shel", "shell", json!("echo ok")),
        ("side_efect", "side_effect", json!({"set": {"hello": true}})),
        ("grop", "group", json!({"tasks": [{"name": "leg", "prompt": "./ask.md"}]})),
        ("taks", "task", json!("./task.yaml")),
        ("seqence", "sequence", json!([])),
    ] {
        let mut row = Map::from_iter([("name".into(), json!("stage")), (typo.into(), payload.clone())]);
        expected.push((format!("/sequence/{}", rows.len()), format!("did you mean `{executable}`?")));
        rows.push(Value::Object(row.clone()));
        row.insert(if executable == "prompt" { "shell" } else { "prompt" }.into(), json!("x"));
        rows.push(Value::Object(row));
        normalize_plan(
            &[json!({"name": "stage", executable: payload})],
            SequenceSource::Inline,
            &origin,
            true,
        ).unwrap_or_else(|error| panic!("{executable}: {error}"));
    }
    let text = format!("kind: sequence\nsequence: {}\n", Value::Array(rows));
    let advised: Vec<(String, String)> = findings(&text).into_iter()
        .filter(|row| row["code"] == "dm.schema.near_miss_key")
        .map(|row| (row["instance_path"].as_str().unwrap().into(), row["hint"].as_str().unwrap().into()))
        .collect();
    assert_eq!(advised, expected);
}

#[test]
fn the_registered_task_file_schema_uses_the_selected_task_options() {
    let dir = tempfile::TempDir::new().unwrap();
    let schemas = claudine::composition::schema::bundle::with_claudine_registration(DarkmatterSchemas::new(
        FileResolutionContext::new(dir.path()),
    ));
    let source = dir.path().join("task.yaml");
    for (executable, expected, edit) in [
        ("prompt: ./prompt.md", "did you mean `with`?", "with: {}\n"),
        ("shell: echo ok", "remove `wth`", ""),
    ] {
        let text = format!("kind: task\n{executable}\nwth: {{}}\n");
        let YamlOutcome::Validated(invalid) = schemas.validate_yaml_document(&text, &source).unwrap() else {
            panic!("the task file has a registered schema");
        };
        assert!(!invalid.report.valid);
        assert_eq!(invalid.report.problems.len(), 1, "{:#?}", invalid.report.problems);
        let problem = &invalid.report.problems[0];
        assert_eq!(problem.code, simplified_schema::ValidationProblemCode::UnknownKey);
        assert_eq!(problem.hint.as_deref(), Some(expected));
        assert_eq!((problem.line, problem.column), (Some(3), Some(1)));

        let text = format!("kind: task\n{executable}\n{edit}");
        let YamlOutcome::Validated(valid) = schemas.validate_yaml_document(&text, &source).unwrap() else {
            panic!("the corrected task file has a registered schema");
        };
        assert!(valid.report.valid, "{:#?}", valid.report.problems);
        assert!(valid.report.key_advice.is_empty());
    }
}
