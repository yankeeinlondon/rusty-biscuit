//! `notes-helper`: the request reader, one member at a time, and a served
//! conversation over a real repository.

use ci_planner::PlanError;
use ci_planner::notes::{IdentityRequest, REQUEST_LIMIT, serve};
use evidence_client::git_inputs::{CellInputs, GixObjects, InputIdentity, ObjectId, gate_input_identity, path_identity, read_now};
use serde_json::{Value, json};
use test_toolkit::{Level, expect_level};

use crate::diff::{Fixture, git_available};

fn request() -> Value {
    json!({
        "commit": "a".repeat(40),
        "package": "alpha",
        "gate": "L1",
        "plan_digest": "b".repeat(64),
        "paths": ["alpha"],
        "additions": [],
        "exclusions": ["beta/src/tests.rs"],
    })
}

/// The pointer of the refusal, or `ok`.
fn judged(text: &str) -> String {
    match IdentityRequest::parse(text.as_bytes()) {
        Ok(_) => "ok".to_owned(),
        Err(problem) => format!("{}: {}", problem.pointer, problem.message),
    }
}

#[track_caller]
fn refused(edited: &Value, at: &str) {
    let found = judged(&edited.to_string());
    assert!(found.starts_with(&format!("{at}: ")), "{edited}\nexpected a refusal at {at:?}, found {found:?}");
}

fn with(name: &str, value: Value) -> Value {
    let mut edited = request();
    edited[name] = value;
    edited
}

#[test]
fn every_request_member_is_judged_where_it_stands() {
    assert_eq!(judged(&request().to_string()), "ok");
    for name in ["commit", "package", "gate", "plan_digest", "paths", "additions", "exclusions"] {
        let mut absent = request();
        absent.as_object_mut().unwrap().remove(name);
        refused(&absent, &format!("/{name}"));
        for wrong in [json!(7), json!(true), json!({}), json!("")] {
            refused(&with(name, wrong), &format!("/{name}"));
        }
    }
    refused(&with("commit", Value::Null), "/commit");
    refused(&with("paths", Value::Null), "/paths");
    refused(&with("extra", json!(1)), "/extra");

    for name in ["paths", "additions", "exclusions"] {
        refused(&with(name, json!("alpha")), &format!("/{name}"));
        refused(&with(name, json!(["alpha", 7])), &format!("/{name}/1"));
        refused(&with(name, json!([null, 7])), &format!("/{name}/0"));
        refused(&with(name, json!(["alpha", ""])), &format!("/{name}/1"));
    }
    refused(&with("paths", json!([])), "/paths");
    refused(&with("commit", json!("A".repeat(40))), "/commit");
    refused(&with("commit", json!("HEAD")), "/commit");
    refused(&with("gate", json!("test")), "/gate");
    refused(&with("plan_digest", json!("b".repeat(63))), "/plan_digest");
}

#[test]
fn members_that_belong_together_are_null_together() {
    let nulled = |names: &[&str]| {
        let mut edited = request();
        for name in names {
            edited[*name] = Value::Null;
        }
        edited
    };
    assert_eq!(judged(&nulled(&["additions", "exclusions", "plan_digest"]).to_string()), "ok");
    assert_eq!(judged(&nulled(&["package", "gate", "additions", "exclusions", "plan_digest"]).to_string()), "ok");
    refused(&nulled(&["package"]), "/gate");
    refused(&nulled(&["gate"]), "/gate");
    refused(&nulled(&["additions"]), "/exclusions");
    refused(&nulled(&["exclusions"]), "/exclusions");
    refused(&nulled(&["plan_digest"]), "/plan_digest");
    refused(&nulled(&["additions", "exclusions"]), "/plan_digest");
    refused(&nulled(&["package", "gate"]), "/plan_digest");
}

#[test]
fn a_line_is_exactly_one_strict_json_object() {
    let good = request().to_string();
    for line in [
        String::new(),
        "[]".to_owned(),
        "null".to_owned(),
        format!("{good} {good}"),
        good.replacen('{', "{\"commit\":\"x\",", 1),
        good[..good.len() - 1].to_owned(),
        good.replace("\"alpha\"", "NaN"),
        good.replace("\"alpha\"", "\"\\ud800\""),
    ] {
        assert_ne!(judged(&line), "ok", "{line}");
    }
    assert!(IdentityRequest::parse(b"{\"commit\": \"\xff\"}").is_err());
    let oversized = with("paths", json!(["x".repeat(REQUEST_LIMIT)]));
    assert!(judged(&oversized.to_string()).contains("limit"));
}

/// A repository of one package with no Just file and no manifest: every path
/// stays an input.
fn repository() -> (Fixture, String) {
    let fixture = Fixture::new();
    fixture.write("alpha/src/lib.rs", "pub fn alpha() {}\n");
    fixture.write("Cargo.lock", "version = 4\n");
    let commit = fixture.commit("one");
    (fixture, commit)
}

fn ask(commit: &str, package: Option<&str>) -> String {
    json!({
        "commit": commit, "package": package, "gate": package.map(|_| "L1"), "plan_digest": null,
        "paths": ["alpha"], "additions": null, "exclusions": null,
    })
    .to_string()
}

#[test]
fn a_conversation_answers_each_line_with_the_librarys_identity() {
    expect_level!(Level::L1, git_available(), "git");
    let (fixture, commit) = repository();
    let requests = [ask(&commit, Some("alpha")), ask(&commit, None), ask(&"1".repeat(40), Some("alpha"))].join("\n");
    let mut answers = Vec::new();
    serve(&fixture.root, requests.as_bytes(), &mut answers).expect("every request is readable");
    let answers: Vec<Value> =
        String::from_utf8(answers).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();

    let git = GixObjects::open(&fixture.root).unwrap();
    let commit = ObjectId(commit);
    let paths = vec!["alpha".to_owned()];
    let cell = CellInputs { package: "alpha".into(), gate: "L1".into(), paths: paths.clone(), planned: None };
    let proved = |identity| match identity {
        Ok(InputIdentity::Proved(identity)) => json!({ "identity": identity }),
        other => panic!("{other:?}"),
    };
    assert_eq!(answers[0], proved(read_now(gate_input_identity(&git, &commit, &cell))));
    assert_eq!(answers[1], proved(read_now(path_identity(&git, &commit, &paths))));
    assert_eq!(answers[2]["unproved"], true);
    assert!(answers[2]["reason"].as_str().unwrap().contains("111111111"), "{}", answers[2]);
    assert_eq!(answers.len(), 3);
}

#[test]
fn an_unproved_plan_is_named_by_its_digest() {
    expect_level!(Level::L1, git_available(), "git");
    let (fixture, commit) = repository();
    let mut stated = request();
    stated["commit"] = json!(commit);
    let mut answers = Vec::new();
    serve(&fixture.root, stated.to_string().as_bytes(), &mut answers).unwrap();
    let answer: Value = serde_json::from_slice(&answers).unwrap();
    let reason = answer["reason"].as_str().expect("an unproved answer");
    assert!(reason.contains("refined inputs for alpha") && reason.contains(&"b".repeat(64)), "{reason}");
}

#[test]
fn an_unreadable_request_ends_the_conversation_after_the_answers_before_it() {
    expect_level!(Level::L1, git_available(), "git");
    let (fixture, commit) = repository();
    let requests = [ask(&commit, None), "{\"commit\": 7}".to_owned(), ask(&commit, None)].join("\n");
    let mut answers = Vec::new();
    let error = serve(&fixture.root, requests.as_bytes(), &mut answers).unwrap_err();
    let PlanError::Usage(message) = error else { panic!("{error:?}") };
    assert!(message.starts_with("line 2: /"), "{message}");
    assert_eq!(String::from_utf8(answers).unwrap().lines().count(), 1);
}
