//! A refusal about frontmatter the document wrote shows that site marked,
//! between the frontmatter lines beside it, wherever the run already held the
//! text: the live schema refusals, a sequence owner's and a sequence task's
//! missing input, and the dry run's missing-input row. A lifecycle handler reads the same line from
//! `err.location`, and never an excerpt in `err.message`.
//!
//! The inline-compose mismatch is covered in
//! `inline_compose_sequence_mismatch.rs`, and values the run supplied in
//! `supplied_value_origin.rs`.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

fn stage(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (name, text) in files {
        fs::write(fixture.cwd().join(name), text).unwrap();
    }
    fixture
}

/// The stderr of `args`, which must fail before any provider launch.
fn refused(fixture: &CliProcessFixture, args: &[&str]) -> String {
    let output = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches")).args(args).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "{stderr}");
    assert!(!fixture.cwd().join("launches").exists(), "no provider runs: {stderr}");
    stderr
}

/// The excerpt rows placed under the location link `link`, as drawn.
fn placed(stderr: &str, link: &str) -> Vec<String> {
    let rows: Vec<String> = stderr
        .lines()
        .map(|line| match line.trim_start().strip_prefix('┃') {
            Some(row) => row.strip_prefix(' ').unwrap_or(row).trim_end().to_string(),
            None => String::new(),
        })
        .collect();
    let at = rows.iter().position(|row| row == link).unwrap_or_else(|| panic!("no `{link}` link:\n{stderr}"));
    rows[at + 1..].iter().take_while(|row| !row.is_empty()).cloned().collect()
}

const GRAMMAR: &str = "---\n$schema:\n    spec: file(required, match(**/*spec*.md))\nspec: x\n---\nPlan.\n";
const MISSING: &str = "---\nagent: goose\n$schema:\n    topic: string(required)\nother: neighbor\n---\nBody.\n";
const WRONG_TYPE: &str = "---\nagent: goose\n$schema:\n    count: number(required)\ncount: nope\nother: neighbor\n---\nBody.\n";

#[test]
fn a_live_schema_grammar_refusal_shows_its_declaration_between_its_neighbors_without_a_caret() {
    let fixture = stage("site-context-grammar", &[("doc.md", GRAMMAR)]);
    let stderr = refused(&fixture, &["compose", "--goose", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:3"), [
        "  ---",
        "  $schema:",
        "▶     spec: file(required, match(**/*spec*.md))",
        "  spec: x",
        "  ---",
    ], "{stderr}");
}

#[test]
fn a_dry_run_schema_grammar_refusal_keeps_its_declaration_between_its_neighbors() {
    let fixture = stage("site-context-grammar-dry", &[("doc.md", GRAMMAR)]);
    let stderr = refused(&fixture, &["compose", "--goose", "doc.md", "--dry-run"]);
    let rows = placed(&stderr, "doc.md:3:11");
    let shown: Vec<&str> = rows.iter().map(String::as_str).filter(|row| row.trim() != "^").collect();
    assert_eq!(shown, [
        "  ---",
        "  $schema:",
        "▶     spec: file(required, match(**/*spec*.md))",
        "  spec: x",
        "  ---",
    ], "{stderr}");
}

#[test]
fn a_live_missing_input_shows_its_declaration_between_its_neighbors() {
    let fixture = stage("site-context-missing", &[("doc.md", MISSING)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:4"), [
        "  agent: goose",
        "  $schema:",
        "▶     topic: string(required)",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
}

#[test]
fn each_live_missing_input_shows_its_own_declaration() {
    let both = MISSING.replace("    topic: string(required)\n", "    topic: string(required)\n    count: number(required)\n");
    let fixture = stage("site-context-missing-two", &[("doc.md", &both)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:4"), [
        "  agent: goose",
        "  $schema:",
        "▶     topic: string(required)",
        "      count: number(required)",
        "  other: neighbor",
    ], "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:5"), [
        "  $schema:",
        "      topic: string(required)",
        "▶     count: number(required)",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
}

#[test]
fn a_dry_run_missing_input_is_located_at_its_declaration_with_context() {
    let fixture = stage("site-context-missing-dry", &[("doc.md", MISSING)]);
    let output = fixture.command().args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == "parameters/missing").collect();
    let [row] = rows.as_slice() else { panic!("{report:#}") };
    assert_eq!((&row["location"]["line"], &row["location"]["column"]), (&4.into(), &5.into()), "{row:#}");
    assert!(!row["message"].as_str().unwrap().contains("string(required)"), "the message carries no source: {row:#}");

    let stderr = refused(&fixture, &["compose", "doc.md", "--dry-run"]);
    assert_eq!(placed(&stderr, "doc.md:4:5"), [
        "  agent: goose",
        "  $schema:",
        "▶     topic: string(required)",
        "      ^",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
}

#[test]
fn a_live_wrong_typed_value_shows_its_line_between_its_neighbors() {
    let fixture = stage("site-context-wrong-type", &[("doc.md", WRONG_TYPE)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:5"), [
        "  $schema:",
        "      count: number(required)",
        "▶ count: nope",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
}

#[test]
fn a_live_key_holding_a_dot_is_marked_as_one_key_between_its_neighbors() {
    let doc = "---\nagent: goose\n$schema:\n    \"a.b\": number(required)\na:\n    b: 7\nfirst: 1\na.b: nope\nother: neighbor\n---\nBody.\n";
    let fixture = stage("site-context-dotted-key", &[("doc.md", doc)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:8"), [
        "      b: 7",
        "  first: 1",
        "▶ a.b: nope",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
}

/// The owner that declares the input is the file the site belongs to, not
/// the sequence that reached it.
#[test]
fn a_live_sequence_owners_missing_input_shows_the_declaration_in_the_file_that_wrote_it() {
    let outer = "kind: sequence\nagent: goose\nsequence:\n  - name: child\n    sequence: ./child.yaml\n";
    let child = "kind: sequence\n$schema:\n    owner: string(required)\nother: neighbor\nsequence:\n  - name: inner\n    prompt: ./ok.md\n";
    let fixture = stage("site-context-sequence-owner", &[("outer.yaml", outer), ("child.yaml", child), ("ok.md", "---\nx: 1\n---\nOk body.\n")]);
    let stderr = refused(&fixture, &["sequence", "outer.yaml"]);
    let rows = placed(&stderr, "child.yaml:3:5");
    let shown: Vec<&str> = rows.iter().map(String::as_str).filter(|row| row.trim() != "^").collect();
    assert_eq!(shown, [
        "  kind: sequence",
        "  $schema:",
        "▶     owner: string(required)",
        "  other: neighbor",
        "  sequence:",
    ], "{stderr}");
    assert!(!stderr.contains("outer.yaml:"), "the referring file holds no site: {stderr}");
}

#[test]
fn a_lifecycle_handler_reads_the_located_line_and_a_message_without_the_excerpt() {
    let doc = WRONG_TYPE.replace(
        "other: neighbor\n",
        "other: neighbor\ninitialize:\n  - append_line: [\"./init.log\", \"started\"]\nblocked:\n  - append_line: [\"./err.log\", \"line={{ err.location.line }} code={{ err.code }}\"]\n  - append_line: [\"./message.log\", \"{{ err.message }}\"]\n",
    );
    let fixture = stage("site-context-lifecycle", &[("doc.md", &doc)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    let read = |name: &str| fs::read_to_string(fixture.cwd().join(name)).unwrap_or_else(|err| panic!("{name}: {err}\n{stderr}"));
    assert_eq!(read("err.log").trim(), "line=5 code=parameters/invalid-type", "{stderr}");
    let message = read("message.log");
    assert!(message.contains("has the wrong type for its declaration"), "{message}");
    assert!(!message.contains("count: nope") && !message.contains("::code") && !message.contains("doc.md"), "{message}");
    assert!(placed(&stderr, "doc.md:5").contains(&"▶ count: nope".to_string()), "{stderr}");
}

/// A sequence whose one task composes `step.md`, and whose `failure`
/// handler records the location it read.
const TASK_SEQUENCE: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./step.md\nfailure:\n  - append_line: [\"./err.log\", \"line={{ err.location.line }} column={{ err.location.column }} code={{ err.code }}\"]\n";

/// The stderr of the refused `claudine sequence seq.yaml` over `step`, and
/// what its `failure` handler wrote.
fn refused_task(name: &str, step: &str, extra: &[(&str, &str)]) -> (String, String) {
    let mut files = vec![("seq.yaml", TASK_SEQUENCE), ("step.md", step)];
    files.extend_from_slice(extra);
    let fixture = stage(name, &files);
    let stderr = refused(&fixture, &["sequence", "seq.yaml"]);
    let handler = fs::read_to_string(fixture.cwd().join("err.log")).unwrap_or_else(|err| panic!("err.log: {err}\n{stderr}"));
    (stderr, handler.trim().to_string())
}

/// A missing value has no token of its own. The task's document declares
/// it, so the declaration is the site, as `compose` shows it; no byte of
/// that line is the missing value, so no caret is drawn.
#[test]
fn a_live_sequence_prompt_tasks_missing_input_shows_its_declaration_without_a_caret() {
    let step = "---\n$schema:\n    topic: string(required)\nother: neighbor\n---\nBody.\n";
    let (stderr, handler) = refused_task("site-context-task-missing", step, &[]);
    assert_eq!(placed(&stderr, "step.md:3"), [
        "  ---",
        "  $schema:",
        "▶     topic: string(required)",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
    assert!(!stderr.contains("step.md:2"), "the frontmatter's first line is no site: {stderr}");
    assert_eq!(handler, "line=3 column= code=parameters/missing", "{stderr}");
}

#[test]
fn a_live_sequence_prompt_tasks_missing_input_declared_in_another_file_names_the_file_alone() {
    let step = "---\n$schema: ./shape.yaml\nother: neighbor\n---\nBody.\n";
    let (stderr, handler) = refused_task("site-context-task-missing-elsewhere", step, &[("shape.yaml", "$schema:\n    topic: string(required)\n")]);
    assert!(stderr.contains("(parameters/missing)"), "{stderr}");
    assert!(stderr.lines().any(|line| line.trim_end() == "┃ step.md"), "{stderr}");
    assert!(!stderr.contains("step.md:") && !stderr.contains('▶') && !stderr.contains('^'), "no line is proven: {stderr}");
    assert_eq!(handler, "line= column= code=parameters/missing", "{stderr}");
}

/// The mapping that lacks the key is authored, and its schema is not: the
/// site is that property.
#[test]
fn a_live_sequence_prompt_tasks_missing_nested_input_marks_the_mapping_that_lacks_it() {
    let step = "---\n$schema: ./shape.yaml\nother: neighbor\ncfg:\n    size: 1\nlast: 2\n---\nBody.\n";
    let shape = "$schema:\n    cfg:\n        size: number\n        name: string(required)\n";
    let (stderr, handler) = refused_task("site-context-task-missing-nested", step, &[("shape.yaml", shape)]);
    assert_eq!(placed(&stderr, "step.md:4"), [
        "  $schema: ./shape.yaml",
        "  other: neighbor",
        "▶ cfg:",
        "▶     size: 1",
        "  last: 2",
        "  ---",
    ], "{stderr}");
    assert_eq!(handler, "line=4 column= code=parameters/missing", "{stderr}");
}

#[test]
fn a_live_sequence_prompt_tasks_wrong_typed_value_shows_its_line_between_its_neighbors() {
    let step = "---\n$schema:\n    count: number(required)\ncount: nope\nother: neighbor\n---\nBody.\n";
    let (stderr, handler) = refused_task("site-context-task-wrong-type", step, &[]);
    assert_eq!(placed(&stderr, "step.md:4:8"), [
        "  $schema:",
        "      count: number(required)",
        "▶ count: nope",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
    assert_eq!(handler, "line=4 column=8 code=parameters/invalid-type", "{stderr}");
}

/// A body step composes the document that holds the list, whose missing
/// input the preflight report locates at its declaration, caret included.
#[test]
fn a_live_inline_sequence_steps_missing_input_shows_its_declaration() {
    let doc = "---\nagent: goose\n$schema:\n    topic: string(required)\nother: neighbor\nsequence:\n  - name: one\n  - name: two\n---\nBody {{ topic }}.\n";
    let fixture = stage("site-context-inline-step-missing", &[("doc.md", doc)]);
    let stderr = refused(&fixture, &["sequence", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:4:5"), [
        "  agent: goose",
        "  $schema:",
        "▶     topic: string(required)",
        "      ^",
        "  other: neighbor",
        "  sequence:",
    ], "{stderr}");
    assert!(!stderr.contains("doc.md:2"), "{stderr}");
}

#[test]
fn a_live_inline_sequence_steps_wrong_typed_value_shows_its_line_and_column() {
    let doc = "---\nagent: goose\n$schema:\n    count: number(required)\ncount: nope\nother: neighbor\nsequence:\n  - name: one\n---\nBody {{ count }}.\n";
    let fixture = stage("site-context-inline-step-wrong-type", &[("doc.md", doc)]);
    let stderr = refused(&fixture, &["sequence", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:5:8"), [
        "  $schema:",
        "      count: number(required)",
        "▶ count: nope",
        "         ^",
        "  other: neighbor",
        "  sequence:",
    ], "{stderr}");
}

/// A proxy target is read afresh by the harness, whose failure is routed to
/// the target's own handlers from there and not from the staged boot.
#[test]
fn a_proxied_targets_lifecycle_handler_reads_the_located_line_and_a_message_without_the_excerpt() {
    let target = WRONG_TYPE.replace(
        "other: neighbor\n",
        "other: neighbor\nblocked:\n  - append_line: [\"./err.log\", \"line={{ err.location.line }} code={{ err.code }}\"]\n  - append_line: [\"./message.log\", \"{{ err.message }}\"]\n",
    );
    let router = "---\nagent: goose\ninitialize:\n  - proxy: ./target.md\n---\n\nRoute.\n";
    let fixture = stage("site-context-lifecycle-proxied", &[("target.md", &target), ("router.md", router)]);
    let stderr = refused(&fixture, &["compose", "router.md"]);
    let read = |name: &str| fs::read_to_string(fixture.cwd().join(name)).unwrap_or_else(|err| panic!("{name}: {err}\n{stderr}"));
    assert_eq!(read("err.log").trim(), "line=5 code=parameters/invalid-type", "{stderr}");
    let message = read("message.log");
    assert!(message.contains("has the wrong type for its declaration"), "{message}");
    assert!(!message.contains("count: nope") && !message.contains("::code") && !message.contains("target.md"), "{message}");
    assert!(placed(&stderr, "target.md:5").contains(&"▶ count: nope".to_string()), "{stderr}");
}
