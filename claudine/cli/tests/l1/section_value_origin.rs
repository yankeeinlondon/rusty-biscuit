//! A finding about a `prologue:`/`epilogue:` value cites the supplier that
//! won the key (a task's `with:`, a caller setter), never the document's
//! displaced value, in the dry run and the real run; removing the supplier
//! moves the finding back to the authored value. A section that is not a
//! string or a list keeps `parameters/invalid-type` and the line of its
//! key in the file that wrote it, an inline prompt's included.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const MISSING: &str = "transclude/missing-file";
const SHAPE: &str = "parameters/invalid-type";
/// The document's own `prologue:`, on line 3, which exists.
const PROMPT: &str = "---\nagent: goose\nprologue: ./old.md\n---\n\nTask body.\n";

fn stage(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join("old.md"), "# Old\n").unwrap();
    for (name, text) in files {
        fs::write(fixture.cwd().join(name), text).unwrap();
    }
    fixture
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> std::process::Output {
    fixture.command().env("FAKE_DIR", fixture.cwd().join("launches")).args(args).output().unwrap()
}

/// The one error row of a dry run of `args`.
fn dry_error(fixture: &CliProcessFixture, args: &[&str]) -> Value {
    let args: Vec<&str> = args.iter().copied().chain(["--dry-run", "--json"]).collect();
    let output = run(fixture, &args);
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(output.status.code(), Some(2), "{report:#?}");
    assert!(!fixture.cwd().join("launches").exists(), "{report:#?}");
    let rows: Vec<&Value> =
        report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
    let [row] = rows.as_slice() else { panic!("{report:#?}") };
    (*row).clone()
}

/// Asserts the real run of `args` refuses before launching, its error
/// naming each of `expected`.
fn assert_live_refusal(fixture: &CliProcessFixture, args: &[&str], expected: &[&str]) {
    let output = run(fixture, args);
    let stderr = crate::common::report_words(&String::from_utf8_lossy(&output.stderr));
    assert_ne!(output.status.code(), Some(0), "{stderr}");
    for text in expected {
        assert!(stderr.contains(text), "`{text}` in {stderr}");
    }
    assert!(!fixture.cwd().join("launches").exists(), "{stderr}");
}

/// `supplier` is the supplying operation's token and `operand` the one name
/// it proves: a setter's argument, or a `with` key.
fn assert_file_only(row: &Value, file: &str, supplier: &str, operand: &str) {
    assert_eq!(row["code"], MISSING, "{row:#?}");
    assert!(row["location"]["file"].as_str().is_some_and(|path| path.ends_with(file)), "{row:#?}");
    assert!(row["location"]["line"].is_null() && row["location"]["column"].is_null(), "{row:#?}");
    assert!(row.get("span").is_none(), "no legacy span or excerpt of the displaced value: {row:#?}");
    assert_eq!(row["detail"]["supplier"], supplier, "{row:#?}");
    let field = if supplier == "setter" { "setter_argument" } else { "supplier_key" };
    assert_eq!(row["detail"][field], operand, "{row:#?}");
}

fn assert_authored(row: &Value, file: &str) {
    assert_eq!(row["code"], MISSING, "{row:#?}");
    assert!(row["location"]["file"].as_str().is_some_and(|path| path.ends_with(file)), "{row:#?}");
    assert_eq!((row["location"]["line"].as_u64(), row["location"]["column"].as_u64()), (Some(3), Some(11)), "{row:#?}");
}

#[test]
fn a_task_with_section_is_cited_at_its_supplier() {
    let sequence = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./p.md\n    with:\n      prologue: ./clip.md\n";
    let fixture = stage("section-origin-task-with", &[("p.md", PROMPT), ("seq.yaml", sequence)]);
    let row = dry_error(&fixture, &["sequence", "seq.yaml"]);
    assert_file_only(&row, "p.md", "with", "prologue");
    assert_live_refusal(&fixture, &["sequence", "seq.yaml"], &["./clip.md"]);
}

/// The control of [`a_task_with_section_is_cited_at_its_supplier`]: without
/// the `with:`, a missing target of the document's own is at its value.
#[test]
fn a_task_section_without_a_supplier_is_cited_at_its_authored_value() {
    let own = "---\nagent: goose\nprologue: ./clip.md\n---\n\nTask body.\n";
    let plain = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./p.md\n";
    let fixture = stage("section-origin-task-authored", &[("p.md", own), ("seq.yaml", plain)]);
    assert_authored(&dry_error(&fixture, &["sequence", "seq.yaml"]), "p.md");
}

#[test]
fn a_setter_section_is_cited_at_its_supplier() {
    let fixture = stage("section-origin-setter", &[("doc.md", PROMPT)]);
    let row = dry_error(&fixture, &["compose", "doc.md", "prologue=./clip.md"]);
    assert_file_only(&row, "doc.md", "setter", "prologue=./clip.md");
    assert_live_refusal(&fixture, &["compose", "doc.md", "prologue=./clip.md"], &["./clip.md"]);
}

#[test]
fn an_inline_prompt_blank_section_keeps_its_code_and_line() {
    let inline = "---\nagent: goose\nprologue:\nprompt: Visible.\n---\n";
    let fixture = stage("section-origin-inline-shape", &[("inl.md", inline)]);
    let row = dry_error(&fixture, &["inline-compose", "inl.md"]);
    assert_eq!(row["code"], SHAPE, "{row:#?}");
    assert!(row["location"]["file"].as_str().is_some_and(|path| path.ends_with("inl.md")), "{row:#?}");
    assert_eq!(row["location"]["line"], 3, "{row:#?}");
    assert_eq!(row["detail"]["reason"], "section_shape", "{row:#?}");
    assert!(row["message"].as_str().is_some_and(|message| message.contains("`prologue: []`") && !message.contains("::file")), "{row:#?}");
    assert_live_refusal(&fixture, &["inline-compose", "inl.md"], &["(parameters/invalid-type)", "inl.md:3 ---", "▶ prologue:"]);
}

/// The prompt of a direct or inline composition writing `key: ./old.md`.
fn declaring(key: &str, inline: bool, ignore_invalid: bool) -> String {
    let ignore = if ignore_invalid { "ignore_invalid: true\n" } else { "" };
    let body = if inline { "prompt: Visible.\n---\n" } else { "---\n\nTask body.\n" };
    format!("---\nagent: goose\n{key}: ./old.md\n{ignore}{body}")
}

/// A setter over an authored section, in one mode and policy: the dry row is
/// the setter's, refusal or recovery follows `ignore_invalid`, and the live
/// run names the setter without the displaced value.
fn a_setter_over_a_section(key: &str, inline: bool, ignore_invalid: bool) {
    let fixture = stage(&format!("section-origin-{key}-{inline}-{ignore_invalid}"), &[]);
    let command = if inline { "inline-compose" } else { "compose" };
    let setter = format!("{key}=./clip.md");
    let supplier = format!("the setter `{setter}`");
    fs::write(fixture.cwd().join("doc.md"), declaring(key, inline, ignore_invalid)).unwrap();
    let args = [command, "doc.md", setter.as_str()];
    let rows = dry_rows(&fixture, &args);
    let [row] = rows.as_slice() else { panic!("{rows:#?}") };
    assert_eq!(row["severity"], if ignore_invalid { "warn" } else { "error" }, "{row:#?}");
    assert_file_only(row, "doc.md", "setter", &setter);
    assert!(!fixture.cwd().join("launches").exists());

    let output = run(&fixture, &args);
    let stderr = crate::common::report_words(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains(&supplier) && stderr.contains("./clip.md"), "{stderr}");
    assert!(!stderr.contains("./old.md"), "the displaced value: {stderr}");
    // A tolerated miss launches the agent; a refusal never does.
    assert_eq!(fixture.cwd().join("launches").exists(), ignore_invalid, "{stderr}");
}

macro_rules! setter_cases {
    ($($name:ident: $key:literal, $inline:literal, $ignore_invalid:literal;)*) => {$(
        #[test]
        fn $name() {
            a_setter_over_a_section($key, $inline, $ignore_invalid);
        }
    )*};
}

setter_cases! {
    a_setter_prologue_is_refused_in_a_chained_compose: "prologue", false, false;
    a_setter_epilogue_is_refused_in_a_chained_compose: "epilogue", false, false;
    a_setter_prologue_is_refused_in_an_inline_compose: "prologue", true, false;
    a_setter_epilogue_is_refused_in_an_inline_compose: "epilogue", true, false;
    a_tolerated_setter_prologue_is_cited_in_a_chained_compose: "prologue", false, true;
    a_tolerated_setter_epilogue_is_cited_in_a_chained_compose: "epilogue", false, true;
    a_tolerated_setter_prologue_is_cited_in_an_inline_compose: "prologue", true, true;
    a_tolerated_setter_epilogue_is_cited_in_an_inline_compose: "epilogue", true, true;
}

/// The diagnostics of a dry run of `args`, `not checked` rows excepted.
fn dry_rows(fixture: &CliProcessFixture, args: &[&str]) -> Vec<Value> {
    let args: Vec<&str> = args.iter().copied().chain(["--dry-run", "--json"]).collect();
    let output = run(fixture, &args);
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] != "info").cloned().collect()
}

/// A task's `with:` section, written in a referenced task file, a referenced
/// list, a group leg, or as two list entries: each row is the `with:`'s, keeps
/// its task trail, and recovers only under `ignore_invalid`. Each test takes
/// two of those places; together they cover both keys and both policies.
fn a_task_with_section(key: &str, ignore_invalid: bool, places: [&str; 2]) {
    let fixture = stage(&format!("section-origin-with-{key}-{ignore_invalid}"), &[]);
    fs::write(fixture.cwd().join("task.yaml"), format!("kind: task\nprompt: ./p.md\nwith:\n  {key}: ./clip.md\n")).unwrap();
    fs::write(fixture.cwd().join("list.yaml"), format!("- name: one\n  prompt: ./p.md\n  with:\n    {key}: ./clip.md\n"))
        .unwrap();
    fs::write(fixture.cwd().join("p.md"), declaring(key, false, ignore_invalid)).unwrap();
    let group = format!(
        "sequence:\n  - name: g\n    group:\n      tasks:\n        - name: leg\n          prompt: ./p.md\n          with:\n            {key}: ./clip.md\n"
    );
    let shapes = [
        ("task file", "sequence:\n  - name: one\n    task: ./task.yaml\n".to_string(), 1),
        ("list file", "sequence: ./list.yaml\n".to_string(), 1),
        ("group leg", group, 1),
        (
            "two entries",
            format!("sequence:\n  - name: one\n    prompt: ./p.md\n    with:\n      {key}: [./clip.md, ./clip.md]\n"),
            2,
        ),
    ];
    for (shape, list, occurrences) in shapes.into_iter().filter(|(shape, ..)| places.contains(shape)) {
        fs::write(fixture.cwd().join("seq.yaml"), format!("kind: sequence\nagent: goose\n{list}")).unwrap();
        let rows = dry_rows(&fixture, &["sequence", "seq.yaml"]);
        assert_eq!(rows.len(), occurrences, "{shape}: {rows:#?}");
        for row in &rows {
            assert_eq!(row["severity"], if ignore_invalid { "warn" } else { "error" }, "{shape}: {row:#?}");
            assert_file_only(row, "p.md", "with", key);
            assert!(row["trail"].as_array().is_some_and(|trail| !trail.is_empty()), "{shape}: {row:#?}");
        }
    }
}

const REFERENCED: [&str; 2] = ["task file", "list file"];
const INLINE: [&str; 2] = ["group leg", "two entries"];

#[test]
fn a_referenced_task_with_prologue_is_cited_at_its_supplier() {
    a_task_with_section("prologue", false, REFERENCED);
}

#[test]
fn a_group_or_list_task_with_epilogue_is_cited_at_its_supplier() {
    a_task_with_section("epilogue", false, INLINE);
}

#[test]
fn a_tolerated_group_or_list_task_with_prologue_is_cited_at_its_supplier() {
    a_task_with_section("prologue", true, INLINE);
}

#[test]
fn a_tolerated_referenced_task_with_epilogue_is_cited_at_its_supplier() {
    a_task_with_section("epilogue", true, REFERENCED);
}

/// A `proxy.with` section: the target's live refusal names the proxy.
#[test]
fn a_proxy_with_section_is_cited_at_its_supplier() {
    for key in ["prologue", "epilogue"] {
        let target = declaring(key, false, false);
        let router = format!(
            "---\nagent: goose\ninitialize:\n  - proxy:\n      target: ./target.md\n      with:\n        {key}: ./clip.md\n---\n\nRoute.\n"
        );
        let fixture = stage(&format!("section-origin-proxy-{key}"), &[("target.md", &target), ("router.md", &router)]);
        assert_live_refusal(&fixture, &["compose", "router.md"], &[&format!("the `proxy` action's `with.{key}`"), "./clip.md"]);
    }
}

/// A section the root's `initialize` assigns: the real run's preflight report
/// names the lifecycle `set`, never a command-line setter.
#[test]
fn an_initialize_assigned_section_is_cited_as_the_set() {
    let root = "kind: sequence\nagent: goose\ninitialize:\n  - set: {prologue: ./clip.md}\nsequence:\n  - name: one\n    prompt: ./p.md\n";
    let fixture = stage("section-origin-initialize", &[("p.md", PROMPT), ("seq.yaml", root)]);
    let output = run(&fixture, &["sequence", "seq.yaml"]);
    let stderr = crate::common::report_words(&String::from_utf8_lossy(&output.stderr));
    assert_ne!(output.status.code(), Some(0), "{stderr}");
    let words = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words.contains("(the value came from a lifecycle `set` earlier in the run)"), "{stderr}");
    assert!(!words.contains("command-line setter"), "{stderr}");
    assert!(!fixture.cwd().join("launches").exists(), "{stderr}");
}
