//! `notes-helper`: the request reader, one member at a time, and a served
//! conversation over a real repository.

use ci_planner::PlanError;
use ci_planner::notes::{Request, REQUEST_LIMIT, serve};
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
    match Request::parse(text.as_bytes()) {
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
    assert!(Request::parse(b"{\"commit\": \"\xff\"}").is_err());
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

/// A plan crediting `alpha`'s macOS lint and one record of it, as
/// `evidence-client` holds them (`lint_credit.rs`).
fn lint_fixture() -> Value {
    serde_json::from_str(include_str!("../../../../scripts/ci/fixtures/command-record/macos-lint.json")).unwrap()
}

/// The fixture's record as a run on `head`, whose tree is `tree`, with `edit`
/// applied before its ID is computed.
fn lint_record(head: &str, tree: &str, edit: impl FnOnce(&mut Value)) -> Value {
    let mut record = lint_fixture()["record"].take();
    let completion = record["members"]["completion.json"].as_str().unwrap().replace(&"b".repeat(40), head);
    record["observation"]["completion"]["sha256"] = json!(evidence_client::canonical::identity(&completion));
    record["members"]["completion.json"] = json!(completion);
    for (name, value) in [("head", head), ("tree", tree)] {
        record["observation"][name] = json!(value);
        record["proof"]["binding"][name] = json!(value);
    }
    edit(&mut record);
    let mut body = record["observation"].clone();
    body.as_object_mut().unwrap().remove("observation_id");
    record["observation"]["observation_id"] = json!(evidence_client::canonical::identity(&canonical(&body)));
    record
}

fn canonical(value: &Value) -> String {
    evidence_client::canonical::canonical(&evidence_client::canonical::load_strict(value.to_string().as_bytes(), 1 << 20).unwrap())
}

/// A repository of one commit, and the version-4 note on it.
struct Noted {
    fixture: Fixture,
    head: String,
    tree: String,
}

impl Noted {
    fn new() -> Self {
        let (fixture, head) = repository();
        let tree = String::from_utf8(fixture.git(&["rev-parse", "HEAD^{tree}"])).unwrap().trim().to_owned();
        Self { fixture, head, tree }
    }

    fn note(&self, commands: &[Value]) -> Value {
        json!({
            "schema_version": 4, "environment": "macos-latest", "head": self.head, "tree": self.tree,
            "observations": [], "commands": commands,
        })
    }

    fn blob(&self, text: &str) -> String {
        self.fixture.write("../note.json", text);
        String::from_utf8(self.fixture.git(&["hash-object", "-w", "../note.json"])).unwrap().trim().to_owned()
    }

    /// The answer about `notes`, each the text of a macOS note on the head,
    /// under the fixture's plan with `edit` applied.
    fn ask(&self, notes: &[String], edit: impl FnOnce(&mut Value)) -> Value {
        let mut plan = lint_fixture()["plan"].take();
        plan["head"] = json!(self.head);
        edit(&mut plan);
        self.fixture.write("../plan.json", &plan.to_string());
        let notes: Vec<Value> = notes
            .iter()
            .map(|text| json!({"environment": "macos-latest", "commit": self.head, "blob": self.blob(text)}))
            .collect();
        let plan = self.fixture.root.join("../plan.json");
        self.answer(&json!({"command": "lint", "plan": plan.to_str().unwrap(), "head": self.head, "notes": notes}))
    }

    fn answer(&self, request: &Value) -> Value {
        let mut answers = Vec::new();
        serve(&self.fixture.root, request.to_string().as_bytes(), &mut answers).expect("a readable request");
        serde_json::from_slice(&answers).unwrap()
    }
}

fn command_request() -> Value {
    json!({
        "command": "lint", "plan": "/plan.json", "head": "a".repeat(40),
        "notes": [{"environment": "macos-latest", "commit": "a".repeat(40), "blob": "b".repeat(40)}],
    })
}

#[test]
fn every_command_request_member_is_judged_where_it_stands() {
    let good = command_request();
    assert_eq!(judged(&good.to_string()), "ok");
    let mut empty = good.clone();
    empty["notes"] = json!([]);
    assert_eq!(judged(&empty.to_string()), "ok");
    let wrong = [json!(7), json!(true), json!({}), json!(""), Value::Null];
    for name in ["command", "plan", "head", "notes"] {
        for wrong in &wrong {
            let mut edited = good.clone();
            edited[name] = wrong.clone();
            refused(&edited, &format!("/{name}"));
        }
    }
    for name in ["plan", "head", "notes"] {
        let mut absent = good.clone();
        absent.as_object_mut().unwrap().remove(name);
        refused(&absent, &format!("/{name}"));
    }
    let mut edited = good.clone();
    edited["command"] = json!("check");
    refused(&edited, "/command");
    let mut edited = good.clone();
    edited["commit"] = json!("a".repeat(40));
    refused(&edited, "/commit");

    for name in ["environment", "commit", "blob"] {
        for wrong in &wrong {
            let mut edited = good.clone();
            edited["notes"][0][name] = wrong.clone();
            refused(&edited, &format!("/notes/0/{name}"));
        }
        let mut absent = good.clone();
        absent["notes"][0].as_object_mut().unwrap().remove(name);
        refused(&absent, &format!("/notes/0/{name}"));
    }
    let mut edited = good.clone();
    edited["notes"][0]["text"] = json!("{}");
    refused(&edited, "/notes/0/text");
    let mut edited = good.clone();
    edited["notes"].as_array_mut().unwrap().push(json!(7));
    refused(&edited, "/notes/1");
    // The WSL2 guest runs Linux under a relocated archive and supplies no lint.
    let mut edited = good;
    edited["notes"][0]["environment"] = json!("wsl2-ubuntu");
    refused(&edited, "/notes/0/environment");
}

#[test]
fn a_noted_macos_lint_is_decided_by_the_qualifier() {
    expect_level!(Level::L1, git_available(), "git");
    let noted = Noted::new();
    let record = lint_record(&noted.head, &noted.tree, |_| {});
    let text = noted.note(std::slice::from_ref(&record)).to_string();
    let answer = noted.ask(&[text], |_| {});
    assert_eq!(answer["rejections"], json!([]), "{answer}");
    let cell = &answer["cells"][0];
    assert_eq!((&cell["package"], &cell["environment"], &cell["gate"]), (&json!("alpha"), &json!("ubuntu-latest"), &json!("lint")));
    assert_eq!((&cell["state"], &cell["blocking"]), (&json!("accepted"), &Value::Null), "{cell}");
    assert_eq!(cell["evidence"]["supplied_by"], "macos-latest");
    assert_eq!(cell["evidence"]["evidence"]["ref"], "refs/notes/ci-local/macos-latest");
    assert_eq!(cell["evidence"]["evidence"]["observation"], record["observation"]["observation_id"]);
}

#[test]
fn a_noted_lint_with_other_flags_is_refused_by_name() {
    expect_level!(Level::L1, git_available(), "git");
    let noted = Noted::new();
    let record = lint_record(&noted.head, &noted.tree, |record| record["proof"]["execution"]["build"]["flags"] = json!([]));
    let answer = noted.ask(&[noted.note(&[record]).to_string()], |_| {});
    let cell = &answer["cells"][0];
    assert_eq!((&cell["state"], &cell["evidence"]), (&json!("missing"), &Value::Null), "{cell}");
    assert!(cell["reasons"][0].as_str().unwrap().starts_with("execution-build: "), "{cell}");
}

#[test]
fn a_noted_linux_failure_blocks_the_cell_and_is_cited() {
    expect_level!(Level::L1, git_available(), "git");
    let noted = Noted::new();
    let mut failed = lint_record(&noted.head, &noted.tree, |record| {
        let status = record["members"]["status.json"].as_str().unwrap().replace("macos-latest", "ubuntu-latest").replace("success", "failure");
        let observation = &mut record["observation"];
        observation["environment"] = json!("ubuntu-latest");
        observation["outcome"] = json!("fail");
        observation.as_object_mut().unwrap().remove("completion");
        observation["status"]["bytes"] = json!(status.len());
        observation["status"]["sha256"] = json!(evidence_client::canonical::identity(&status));
        record["members"] = json!({ "status.json": status });
        record["proof"]["binding"]["cell"]["environment"] = json!("ubuntu-latest");
        record["proof"]["execution"]["platform"] =
            json!({"architecture": "x86_64", "os": "linux", "target": "x86_64-unknown-linux-gnu", "wsl2": false});
    });
    let id = failed["observation"]["observation_id"].clone();
    let mut note = noted.note(&[failed.take()]);
    note["environment"] = json!("ubuntu-latest");
    let plan = noted.fixture.root.join("../plan.json");
    let mut document = lint_fixture()["plan"].take();
    document["head"] = json!(noted.head);
    std::fs::write(&plan, document.to_string()).unwrap();
    let answer = noted.answer(&json!({
        "command": "lint", "plan": plan.to_str().unwrap(), "head": noted.head,
        "notes": [{"environment": "ubuntu-latest", "commit": noted.head, "blob": noted.blob(&note.to_string())}],
    }));
    let cell = &answer["cells"][0];
    assert_eq!((&cell["state"], &cell["evidence"]), (&json!("rejected"), &Value::Null), "{answer}");
    assert_eq!(cell["blocking"]["kind"], "failure", "{cell}");
    assert_eq!(cell["blocking"]["references"], json!([{"identifier": id, "source": "refs/notes/ci-local/ubuntu-latest"}]));
}

#[test]
fn a_plan_without_lint_credit_decides_no_cell() {
    expect_level!(Level::L1, git_available(), "git");
    let noted = Noted::new();
    let text = noted.note(&[lint_record(&noted.head, &noted.tree, |_| {})]).to_string();
    let answer = noted.ask(std::slice::from_ref(&text), |plan| {
        plan["schema_version"] = json!(12);
        plan["cells"][0].as_object_mut().unwrap().remove("native_lint");
    });
    assert_eq!(answer["cells"], json!([]), "{answer}");
    let answer = noted.ask(&[text], |plan| plan["cells"] = json!(7));
    assert_eq!(answer["cells"], json!([]));
    assert!(answer["rejections"][0].as_str().unwrap().starts_with("malformed-receipt: the resolved plan is unreadable: "), "{answer}");
}

#[test]
fn a_note_that_cannot_be_used_is_rejected_and_the_others_still_count() {
    expect_level!(Level::L1, git_available(), "git");
    let noted = Noted::new();
    let good = noted.note(&[lint_record(&noted.head, &noted.tree, |_| {})]);
    let edited = |name: &str, value: Value| {
        let mut note = good.clone();
        note[name] = value;
        note.to_string()
    };
    let elsewhere = lint_record(&"d".repeat(40), &noted.tree, |_| {});
    let cases = [
        ("{".to_owned(), "malformed-receipt"),
        (edited("schema_version", json!(3)), "malformed-receipt"),
        (edited("commands", json!([{"observation": 7}])), "malformed-receipt"),
        (edited("commands", json!([elsewhere])), "malformed-receipt"),
        (json!({"schema_version": 4, "environment": "windows-latest", "head": noted.head, "tree": noted.tree, "observations": [], "commands": []}).to_string(), "environment-mismatch"),
        (json!({"schema_version": 4, "environment": "macos-latest", "head": noted.head, "tree": "d".repeat(40), "observations": [], "commands": []}).to_string(), "revision-mismatch"),
        (json!({"schema_version": 4, "environment": "macos-latest", "head": "d".repeat(40), "tree": noted.tree, "observations": [], "commands": []}).to_string(), "revision-mismatch"),
    ];
    for (bad, code) in cases {
        let answer = noted.ask(&[bad.clone(), good.to_string()], |_| {});
        assert_eq!(answer["cells"][0]["state"], "accepted", "{bad}: {answer}");
        let rejections = answer["rejections"].as_array().unwrap();
        assert_eq!(rejections.len(), 1, "{answer}");
        assert!(rejections[0].as_str().unwrap().starts_with(&format!("{code}: the macos-latest note on ")), "{bad}: {answer}");
    }
}

#[test]
fn a_blob_or_plan_that_is_absent_is_an_answer_and_not_a_crash() {
    expect_level!(Level::L1, git_available(), "git");
    let noted = Noted::new();
    let mut request = command_request();
    request["head"] = json!(noted.head);
    let answer = noted.answer(&request);
    assert_eq!(answer["cells"], json!([]));
    assert!(answer["rejections"][0].as_str().unwrap().contains("/plan.json"), "{answer}");

    let plan = noted.fixture.root.join("../plan.json");
    std::fs::write(&plan, lint_fixture()["plan"].to_string()).unwrap();
    request["plan"] = json!(plan.to_str().unwrap());
    let answer = noted.answer(&request);
    assert_eq!(answer["cells"], json!([]));
    assert!(answer["rejections"][0].as_str().unwrap().contains("is not in this repository"), "{answer}");
}
