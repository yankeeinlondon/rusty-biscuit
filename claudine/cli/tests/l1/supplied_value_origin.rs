//! A finding about any frontmatter value the run supplied (a setter, a task's
//! `with:`, a `proxy.with:`) never cites the document's displaced value: no
//! document position, no excerpt of the displaced line, and no warning that
//! blames the document's value. Each case has an authored control that keeps
//! its position or excerpt. Section values are covered in
//! `section_value_origin.rs`.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const TYPED: &str = "---\nagent: goose\n$schema:\n  qty: number(required)\nqty: 3\n---\n\nTask body.\n";

fn stage(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (name, text) in files {
        fs::write(fixture.cwd().join(name), text).unwrap();
    }
    fixture
}

/// The errors and warnings of a dry run of `args`.
fn dry_rows(fixture: &CliProcessFixture, args: &[&str]) -> Vec<Value> {
    let output = fixture.command().args(args).args(["--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] != "info").cloned().collect()
}

fn one_row(fixture: &CliProcessFixture, args: &[&str], code: &str) -> Value {
    let rows = dry_rows(fixture, args);
    let [row] = rows.as_slice() else { panic!("{args:?}: {rows:#?}") };
    assert_eq!(row["code"], code, "{args:?}: {row:#?}");
    row.clone()
}

fn assert_file_only(row: &Value, file: &str) {
    assert!(row["location"]["file"].as_str().is_some_and(|path| path.ends_with(file)), "{row:#?}");
    assert!(row["location"]["line"].is_null() && row["location"]["column"].is_null(), "{row:#?}");
    assert!(row.get("span").is_none(), "retired span fields are absent: {row:#?}");
}

/// The words of a live run's stderr with excerpts enabled, as on a terminal.
fn live_words(fixture: &CliProcessFixture, args: &[&str]) -> String {
    let output = fixture
        .command()
        .env("FAKE_DIR", fixture.cwd().join("launches"))
        .env("FORCE_COLOR", "1")
        .args(args)
        .output()
        .unwrap();
    crate::common::report_words(&String::from_utf8_lossy(&output.stderr))
}

/// `supplier` is the supplying operation's `via` token, the detail field
/// holding the name it proves, and that name.
fn assert_supplied_schema_row(fixture: &CliProcessFixture, args: &[&str], supplier: (&str, &str, &str)) {
    let row = one_row(fixture, args, "parameters/invalid-type");
    assert_file_only(&row, "typed.md");
    assert_eq!(row["detail"]["reason"], "type_mismatch", "{row:#?}");
    let (via, field, name) = supplier;
    assert_eq!((&row["detail"]["via"], &row["detail"][field]), (&Value::from(via), &Value::from(name)), "{row:#?}");
}

#[test]
fn a_schema_row_for_a_setter_value_has_no_document_position() {
    let fixture = stage("supplied-origin-schema", &[("typed.md", TYPED)]);
    assert_supplied_schema_row(&fixture, &["compose", "typed.md", "qty=abc"], ("setter", "setter_argument", "qty=abc"));
    fs::write(fixture.cwd().join("typed.md"), TYPED.replace("qty: 3", "qty: abc")).unwrap();
    let row = one_row(&fixture, &["compose", "typed.md"], "parameters/invalid-type");
    assert_eq!(row["location"]["line"], 5, "{row:#?}");
}

#[test]
fn a_schema_row_for_a_sequence_supplied_value_has_no_document_position() {
    let sequence = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./typed.md\n    with:\n      qty: abc\n";
    let plain = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./typed.md\n";
    let fixture = stage("supplied-origin-sequence-schema", &[("typed.md", TYPED), ("seq.yaml", sequence), ("plain.yaml", plain)]);
    assert_supplied_schema_row(&fixture, &["sequence", "seq.yaml"], ("with", "supplier_key", "qty"));
    assert_supplied_schema_row(&fixture, &["sequence", "plain.yaml", "qty=abc"], ("setter", "setter_argument", "qty=abc"));
}

#[test]
fn a_live_schema_failure_shows_no_excerpt_of_a_displaced_value() {
    let fixture = stage("supplied-origin-schema-live", &[("typed.md", TYPED)]);
    let words = live_words(&fixture, &["compose", "typed.md", "qty=abc"]);
    assert!(words.contains("The value comes from a setter. The setter was written as `qty=abc`."), "{words}");
    assert!(!words.contains("qty: 3"), "{words}");
    // The document's own value is excerpted.
    fs::write(fixture.cwd().join("typed.md"), TYPED.replace("qty: 3", "qty: abc")).unwrap();
    let words = live_words(&fixture, &["compose", "typed.md"]);
    assert!(words.contains("abc") && words.contains("qty:"), "{words}");
    assert!(!fixture.cwd().join("launches").exists(), "{words}");
}

#[test]
fn a_supplied_prompt_or_hint_of_the_wrong_type_cites_no_document_value() {
    let inline = "---\nagent: goose\nprompt: Visible.\n---\n";
    let hinted = "---\nagent: goose\ninteractive: false\n---\n\nTask body.\n";
    let fixture = stage("supplied-origin-hints", &[("inline.md", inline), ("hinted.md", hinted)]);
    for (args, displaced) in [
        (["inline-compose", "inline.md", "prompt=[1,2]"], "prompt: Visible."),
        (["compose", "hinted.md", "interactive=banana"], "interactive: false"),
        (["compose", "hinted.md", "agent=[1,2]"], "agent: goose"),
    ] {
        let words = live_words(&fixture, &args);
        assert!(words.contains("must be"), "{args:?}: {words}");
        assert!(!words.contains(displaced), "{args:?}: {words}");
    }
}

#[test]
fn a_supplied_inline_prompt_of_the_wrong_type_is_not_placed_at_the_documents() {
    let inline = "---\nagent: goose\nprompt: Visible.\n---\n";
    let fixture = stage("supplied-origin-prompt", &[("inline.md", inline)]);
    let row = one_row(&fixture, &["inline-compose", "inline.md", "prompt=[1,2]"], "parameters/invalid-type");
    assert_file_only(&row, "inline.md");
    // The document's own wrong value is excerpted.
    fs::write(fixture.cwd().join("inline.md"), "---\nagent: goose\nprompt: [1, 2]\n---\n").unwrap();
    let words = live_words(&fixture, &["inline-compose", "inline.md"]);
    assert!(words.contains("[1, 2]"), "{words}");
}

#[test]
fn a_dropped_override_is_not_blamed_on_the_documents_value() {
    let optional = TYPED.replace("number(required)", "number");
    let fixture = stage("supplied-origin-dropped", &[("typed.md", &optional)]);
    let row = one_row(&fixture, &["compose", "typed.md", "qty=abc"], "parameters/invalid-type");
    assert_file_only(&row, "typed.md");
    assert_eq!(row["severity"], "warn", "{row:#?}");
    assert_eq!(row["detail"]["consequence"], "dropped", "{row:#?}");
    assert_eq!(row["detail"]["via"], "caller", "{row:#?}");
    let words = live_words(&fixture, &["compose", "typed.md", "qty=abc"]);
    assert!(words.contains("The value comes from the caller.") && !words.contains("the document's frontmatter"), "{words}");

    fs::write(fixture.cwd().join("typed.md"), optional.replace("qty: 3", "qty: abc")).unwrap();
    let row = one_row(&fixture, &["compose", "typed.md"], "parameters/invalid-type");
    assert_eq!(row["location"]["line"], 5, "{row:#?}");
    assert_eq!(row["severity"], "warn", "{row:#?}");
    assert_eq!(row["detail"]["consequence"], "dropped", "{row:#?}");
    assert_eq!(row["detail"]["via"], "frontmatter", "{row:#?}");
}

/// The document's own wrong value is the same failure whether the document is
/// launched or reached through a `proxy`, so both entries say where it came from.
#[test]
fn a_documents_own_wrong_value_names_the_frontmatter_on_the_direct_and_proxied_routes() {
    let router = "---\nagent: goose\ninitialize:\n  - proxy: ./typed.md\n---\n\nRoute.\n";
    let fixture = stage("supplied-origin-authored-routes", &[
        ("typed.md", &TYPED.replace("qty: 3", "qty: abc")), ("router.md", router),
    ]);
    for document in ["typed.md", "router.md"] {
        let words = live_words(&fixture, &["compose", document]);
        assert!(words.contains("(parameters/invalid-type)"), "{document}: {words}");
        assert!(words.contains("The value comes from the document's frontmatter."), "{document}: {words}");
    }
}

#[test]
fn a_proxy_supplied_launch_setting_names_the_proxy() {
    let target = "---\nagent: goose\ninteractive: false\ntimeout: 5s\n---\n\nTarget body.\n";
    let router = "---\nagent: goose\ninitialize:\n  - proxy:\n      target: ./target.md\n      with:\n        interactive: true\n        timeout: 7s\n---\n\nRoute.\n";
    let fixture = stage("supplied-origin-proxy-setting", &[("target.md", target), ("router.md", router)]);
    let words = live_words(&fixture, &["compose", "router.md"]);
    assert!(words.contains("with.interactive") && words.contains("with.timeout"), "{words}");
    assert!(!words.contains("target.md:3") && !words.contains("target.md:4"), "{words}");
    assert!(!fixture.cwd().join("launches").exists(), "{words}");
}

#[test]
fn a_supplied_expression_failure_is_one_row_naming_the_file_alone() {
    let fixture = stage("supplied-origin-expression", &[("doc.md", "---\nagent: goose\ntitle: x\n---\n\nBody.\n")]);
    let row = one_row(&fixture, &["compose", "doc.md", "title={{ 1 + }}"], "expression/malformed");
    assert_file_only(&row, "doc.md");
}

/// A document booted in stages (it authors `initialize`) and a proxy target
/// excerpt no line a setter or `proxy.with` displaced.
#[test]
fn a_staged_or_proxied_schema_failure_shows_no_displaced_line() {
    let staged = TYPED.replacen("agent: goose\n", "agent: goose\ninitialize:\n  - info: boot\n", 1);
    let router = "---\nagent: goose\ninitialize:\n  - proxy:\n      target: ./typed.md\n      with:\n        qty: abc\n---\n\nRoute.\n";
    let fixture = stage("supplied-origin-staged", &[("typed.md", TYPED), ("staged.md", &staged), ("router.md", router)]);
    for args in [&["compose", "staged.md", "qty=abc"][..], &["compose", "router.md"]] {
        let words = live_words(&fixture, args);
        assert!(words.contains("is not of type"), "{args:?}: {words}");
        assert!(!words.contains("qty: 3"), "{args:?}: {words}");
    }
    assert!(!fixture.cwd().join("launches").exists());
}

/// A sequence document's own refused value, supplied by a setter.
#[test]
fn a_sequence_documents_supplied_value_is_not_placed_in_it() {
    let sequence = "kind: sequence\nagent: goose\n$schema:\n  qty: number(required)\nqty: 3\nsequence:\n  - name: one\n    shell: echo one\n";
    let fixture = stage("supplied-origin-sequence-owner", &[("seq.yaml", sequence)]);
    let rows = dry_rows(&fixture, &["sequence", "seq.yaml", "qty=abc"]);
    assert!(!rows.is_empty(), "{rows:#?}");
    for row in &rows {
        assert!(row["location"]["line"].is_null(), "{rows:#?}");
    }
    fs::write(fixture.cwd().join("seq.yaml"), sequence.replace("qty: 3", "qty: abc")).unwrap();
    let rows = dry_rows(&fixture, &["sequence", "seq.yaml"]);
    assert!(rows.iter().any(|row| row["location"]["line"] == 5), "{rows:#?}");
}

/// `$schema=…` is not a setter (a setter key starts with a letter or `_`), so
/// the word joins `argv` and neither the dry run nor the run reads a schema.
/// `--set` does set `$schema`, and both refuse its missing file with no
/// position in the document.
#[test]
fn a_dollar_schema_word_is_an_argument_and_a_set_schema_is_judged_by_both_runs() {
    let document = "---\nagent: goose\n---\n\nArguments {{ argv }}\n";
    let fixture = stage("supplied-origin-schema-word", &[("doc.md", document)]);
    let word = ["compose", "doc.md", "$schema=./nosuch.yaml"];
    assert!(dry_rows(&fixture, &word).is_empty());
    let launches = fixture.cwd().join("launches");
    let words = live_words(&fixture, &word);
    let prompt = fs::read_to_string(launches.join("launch-1.txt")).unwrap_or_else(|err| panic!("{err}: {words}"));
    assert!(prompt.contains("[\"$schema=./nosuch.yaml\"]"), "{prompt}");

    fs::remove_dir_all(&launches).unwrap();
    let set = ["compose", "doc.md", "--set", "{\"$schema\":\"./nosuch.yaml\"}"];
    let row = one_row(&fixture, &set, "schema/missing-file");
    assert_file_only(&row, "doc.md");
    let words = live_words(&fixture, &set);
    assert!(words.contains("nosuch.yaml") && !launches.exists(), "{words}");
}
