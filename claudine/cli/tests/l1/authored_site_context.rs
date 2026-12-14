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
/// `topic` is `eager`: a prompt reports a missing required input at launch
/// only when it is eager.
const MISSING: &str = "---\nagent: goose\n$schema:\n    topic: string(required; eager)\nother: neighbor\n---\nBody.\n";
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
        "▶     topic: string(required; eager)",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
}

#[test]
fn each_live_missing_input_shows_its_own_declaration() {
    let both = MISSING.replace("    topic: string(required; eager)\n", "    topic: string(required; eager)\n    count: number(required; eager)\n");
    let fixture = stage("site-context-missing-two", &[("doc.md", &both)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:4"), [
        "  agent: goose",
        "  $schema:",
        "▶     topic: string(required; eager)",
        "      count: number(required; eager)",
        "  other: neighbor",
    ], "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:5"), [
        "  $schema:",
        "      topic: string(required; eager)",
        "▶     count: number(required; eager)",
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
    assert!(!row["message"].as_str().unwrap().contains("string(required; eager)"), "the message carries no source: {row:#}");

    let stderr = refused(&fixture, &["compose", "doc.md", "--dry-run"]);
    assert_eq!(placed(&stderr, "doc.md:4:5"), [
        "  agent: goose",
        "  $schema:",
        "▶     topic: string(required; eager)",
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
    let step = "---\n$schema:\n    topic: string(required; eager)\nother: neighbor\n---\nBody.\n";
    let (stderr, handler) = refused_task("site-context-task-missing", step, &[]);
    assert_eq!(placed(&stderr, "step.md:3"), [
        "  ---",
        "  $schema:",
        "▶     topic: string(required; eager)",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
    assert!(!stderr.contains("step.md:2"), "the frontmatter's first line is no site: {stderr}");
    assert_eq!(handler, "line=3 column= code=parameters/missing", "{stderr}");
}

#[test]
fn a_live_sequence_prompt_tasks_missing_input_declared_in_another_file_names_the_file_alone() {
    let step = "---\n$schema: ./shape.yaml\nother: neighbor\n---\nBody.\n";
    let (stderr, handler) = refused_task("site-context-task-missing-elsewhere", step, &[("shape.yaml", "$schema:\n    topic: string(required; eager)\n")]);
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
    let shape = "$schema:\n    cfg:\n        size: number\n        name: string(required; eager)\n";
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
    let doc = "---\nagent: goose\n$schema:\n    topic: string(required; eager)\nother: neighbor\nsequence:\n  - name: one\n  - name: two\n---\nBody {{ topic }}.\n";
    let fixture = stage("site-context-inline-step-missing", &[("doc.md", doc)]);
    let stderr = refused(&fixture, &["sequence", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:4:5"), [
        "  agent: goose",
        "  $schema:",
        "▶     topic: string(required; eager)",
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

const ROOT_UNKNOWN: &str = "---\n$schema:\n    name: string\n    $constraints: {closed: true}\nnmae: x\n---\nBody.\n";
const ROOT_REMOVED: &str = "---\n$schema:\n    legacy: \"removed(use name instead)\"\nlegacy: true\nother: neighbor\n---\nBody.\n";
const ROOT_BOTH: &str = "---\n$schema:\n    name: string\n    legacy: \"removed(use name instead)\"\n    $constraints: {closed: true}\nnmae: x\nlegacy: true\n---\nBody.\n";
const UNKNOWN_ROWS: [&str; 4] = ["      name: string", "      $constraints: {closed: true}", "▶ nmae: x", "  ---"];
const REMOVED_ROWS: [&str; 5] = ["  $schema:", "      legacy: \"removed(use name instead)\"", "▶ legacy: true", "  other: neighbor", "  ---"];

/// A key the schema refuses is reported at the object that owns it; the
/// site is the key itself.
#[test]
fn a_live_undeclared_root_key_shows_its_line_between_its_neighbors() {
    let fixture = stage("site-context-root-unknown", &[("doc.md", ROOT_UNKNOWN)]);
    let stderr = refused(&fixture, &["compose", "--goose", "doc.md"]);
    assert!(stderr.contains("(parameters/unknown)"), "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:5"), UNKNOWN_ROWS, "{stderr}");
}

#[test]
fn a_live_removed_root_key_shows_its_line_between_its_neighbors() {
    let fixture = stage("site-context-root-removed", &[("doc.md", ROOT_REMOVED)]);
    let stderr = refused(&fixture, &["compose", "--goose", "doc.md"]);
    assert!(stderr.contains("(parameters/removed)"), "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:4"), REMOVED_ROWS, "{stderr}");
}

#[test]
fn each_live_refused_root_key_shows_its_own_line() {
    let fixture = stage("site-context-root-keys", &[("doc.md", ROOT_BOTH)]);
    let stderr = refused(&fixture, &["compose", "--goose", "doc.md"]);
    assert_eq!(placed(&stderr, "doc.md:7"), [
        "      $constraints: {closed: true}",
        "  nmae: x",
        "▶ legacy: true",
        "  ---",
    ], "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:6"), [
        "      legacy: \"removed(use name instead)\"",
        "      $constraints: {closed: true}",
        "▶ nmae: x",
        "  legacy: true",
        "  ---",
    ], "{stderr}");
}

/// The object is required, so the run refuses instead of discarding it;
/// the member is the site, not the object that holds it.
#[test]
fn a_live_undeclared_nested_key_marks_the_member_and_not_its_object() {
    let doc = "---\n$schema:\n    settings:\n        $constraints: {closed: true, required: true}\n        keep: string\nsettings:\n    keeep: x\nother: neighbor\n---\nBody.\n";
    let fixture = stage("site-context-nested-unknown", &[("doc.md", doc)]);
    let stderr = refused(&fixture, &["compose", "--goose", "doc.md"]);
    assert!(stderr.contains("(parameters/unknown)"), "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:7"), [
        "          keep: string",
        "  settings:",
        "▶     keeep: x",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
    assert!(!stderr.contains("doc.md:6"), "the object's own line is no site: {stderr}");
}

#[test]
fn a_live_removed_nested_key_marks_the_member_and_not_its_object() {
    let doc = "---\n$schema:\n    settings:\n        $constraints: {required: true}\n        legacy: \"removed(use keep instead)\"\nsettings:\n    legacy: x\nother: neighbor\n---\nBody.\n";
    let fixture = stage("site-context-nested-removed", &[("doc.md", doc)]);
    let stderr = refused(&fixture, &["compose", "--goose", "doc.md"]);
    assert!(stderr.contains("(parameters/removed)"), "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:7"), [
        "          legacy: \"removed(use keep instead)\"",
        "  settings:",
        "▶     legacy: x",
        "  other: neighbor",
        "  ---",
    ], "{stderr}");
    assert!(!stderr.contains("doc.md:6"), "the object's own line is no site: {stderr}");
}

/// The dry run's rows of the same documents, without the caret row.
fn dry_placed(fixture: &CliProcessFixture, link: &str) -> Vec<String> {
    let stderr = refused(fixture, &["compose", "--goose", "doc.md", "--dry-run"]);
    placed(&stderr, link).into_iter().filter(|row| row.trim() != "^").collect()
}

#[test]
fn a_dry_run_undeclared_root_key_keeps_its_line_between_its_neighbors() {
    let fixture = stage("site-context-root-unknown-dry", &[("doc.md", ROOT_UNKNOWN)]);
    assert_eq!(dry_placed(&fixture, "doc.md:5:1"), UNKNOWN_ROWS);
}

#[test]
fn a_dry_run_removed_root_key_keeps_its_line_between_its_neighbors() {
    let fixture = stage("site-context-root-removed-dry", &[("doc.md", ROOT_REMOVED)]);
    assert_eq!(dry_placed(&fixture, "doc.md:4:1"), REMOVED_ROWS);
}

#[test]
fn a_dry_run_wrong_typed_value_keeps_its_line_between_its_neighbors() {
    let fixture = stage("site-context-wrong-type-dry", &[("doc.md", WRONG_TYPE)]);
    assert_eq!(dry_placed(&fixture, "doc.md:5:8"), [
        "  $schema:",
        "      count: number(required)",
        "▶ count: nope",
        "  other: neighbor",
        "  ---",
    ]);
}

/// The rows a refused `args` placed under `link`, without the caret row.
fn shown(fixture: &CliProcessFixture, args: &[&str], link: &str) -> Vec<String> {
    let stderr = refused(fixture, args);
    placed(&stderr, link).into_iter().filter(|row| row.trim() != "^").collect()
}

const BROKEN_YAML: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: s\n    prompt: [unclosed\n  - name: t\n";
const BROKEN_ROWS: [&str; 3] = ["    - name: s", "      prompt: [unclosed", "▶   - name: t"];

/// A parser proves its position in text only it holds, so the line travels
/// with the failure.
#[test]
fn a_live_unparsable_sequence_file_shows_the_line_its_parser_stopped_at() {
    let fixture = stage("site-context-yaml-live", &[("seq.yaml", BROKEN_YAML)]);
    assert_eq!(shown(&fixture, &["sequence", "seq.yaml"], "seq.yaml:6:9"), BROKEN_ROWS);
}

#[test]
fn a_dry_run_unparsable_sequence_file_shows_the_line_its_parser_stopped_at() {
    let fixture = stage("site-context-yaml-dry", &[("seq.yaml", BROKEN_YAML)]);
    assert_eq!(shown(&fixture, &["sequence", "seq.yaml", "--dry-run"], "seq.yaml:6:9"), BROKEN_ROWS);
}

/// The lines are the referenced file's, never the sequence that names it.
#[test]
fn a_referenced_unparsable_sequence_file_shows_its_own_lines() {
    let outer = "kind: sequence\nagent: goose\nsequence:\n  - name: outer\n    sequence: ./steps.yaml\n";
    let fixture = stage("site-context-yaml-referenced", &[("seq.yaml", outer), ("steps.yaml", &BROKEN_YAML.replace("agent: goose\n", ""))]);
    let rows = ["    - name: s", "      prompt: [unclosed", "▶   - name: t"];
    assert_eq!(shown(&fixture, &["sequence", "seq.yaml"], "steps.yaml:5:9"), rows);
    assert_eq!(shown(&fixture, &["sequence", "seq.yaml", "--dry-run"], "steps.yaml:5:9"), rows);
}

/// The task's document is one the dry run loaded, so a read another layer
/// located in its body shows that body's lines.
#[test]
fn a_dry_run_retired_name_read_shows_its_body_line_between_its_neighbors() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: s\n    prompt: ./p.md\n";
    let prompt = "---\nother: 1\n---\nFirst.\nRun {{ state.sequence_id }} now.\nLast.\n";
    let fixture = stage("site-context-retired-read", &[("seq.yaml", seq), ("p.md", prompt)]);
    let stderr = refused(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    assert!(stderr.contains("(lifecycle/removed)"), "{stderr}");
    assert_eq!(placed(&stderr, "p.md:5:5"), ["  First.", "▶ Run {{ state.sequence_id }} now.", "      ^", "  Last."], "{stderr}");
}

const REFUSED_COMMAND: &str = "---\nagent: goose\n---\nFirst.\n::shell rm -rf /\nLast.\n";

#[test]
fn a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does() {
    let fixture = stage("site-context-refused-command", &[("doc.md", REFUSED_COMMAND)]);
    let rows = ["  First.", "▶ ::shell rm -rf /", "  Last."];
    assert_eq!(shown(&fixture, &["compose", "doc.md"], "doc.md:5:1"), rows);
    assert_eq!(shown(&fixture, &["compose", "doc.md", "--dry-run"], "doc.md:5:1"), rows);
}

/// A site that is a whole authored item marks every line the item spans,
/// in the preflight report of a real run and in a dry run alike.
#[test]
fn a_refused_task_marks_every_line_the_task_spans() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: s\n    prompt: ./x.md\n    task: ./t.yaml\n  - name: after\n    prompt: ./x.md\n";
    let fixture = stage("site-context-task-lines", &[("seq.yaml", seq), ("x.md", "x\n")]);
    let rows = ["  agent: goose", "  sequence:", "▶   - name: s", "▶     prompt: ./x.md", "▶     task: ./t.yaml", "    - name: after", "      prompt: ./x.md"];
    assert_eq!(shown(&fixture, &["sequence", "seq.yaml"], "seq.yaml:4:5"), rows);
    assert_eq!(shown(&fixture, &["sequence", "seq.yaml", "--dry-run"], "seq.yaml:4:5"), rows);
}

const REFUSED_VALUE: &str = "---\nagent: goose\nfirst: 1\nvalue: \"$(rm -rf /)\"\nother: neighbor\n---\nBody.\n";
const REFUSED_VALUE_ROWS: [&str; 5] = ["  agent: goose", "  first: 1", "▶ value: \"$(rm -rf /)\"", "  other: neighbor", "  ---"];

/// The approval walk refuses the command with the document's text in hand,
/// so the real run shows the property the dry run shows.
#[test]
fn a_live_refused_frontmatter_command_shows_its_property_between_its_neighbors() {
    let fixture = stage("site-context-refused-value", &[("doc.md", REFUSED_VALUE)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert!(stderr.contains("(shell/not-approved/rejected)"), "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:4"), REFUSED_VALUE_ROWS, "{stderr}");
}

#[test]
fn a_dry_run_refused_frontmatter_command_keeps_its_property_between_its_neighbors() {
    let fixture = stage("site-context-refused-value-dry", &[("doc.md", REFUSED_VALUE)]);
    assert_eq!(shown(&fixture, &["compose", "doc.md", "--dry-run"], "doc.md:4"), REFUSED_VALUE_ROWS);
}

/// The run stops before any lifecycle event, so the machine record of this
/// refusal is the dry run's row.
#[test]
fn a_refused_frontmatter_commands_record_names_its_line_and_carries_no_source() {
    let fixture = stage("site-context-refused-value-record", &[("doc.md", REFUSED_VALUE)]);
    let output = fixture.command().args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == "shell/not-approved/rejected").collect();
    let [row] = rows.as_slice() else { panic!("{report:#}") };
    assert_eq!(row["location"]["line"], 4, "{row:#}");
    let message = row["message"].as_str().unwrap();
    assert!(message.contains("rm -rf /"), "{message}");
    assert!(!message.contains("value: ") && !message.contains("neighbor") && !message.contains("::code"), "{message}");
}

/// The document's line for a key a setter supplied holds the value the
/// setter displaced, so the refused command has no site in it.
#[test]
fn a_live_refused_command_a_setter_supplied_shows_no_line_of_the_document() {
    let doc = REFUSED_VALUE.replace("\"$(rm -rf /)\"", "kept");
    let fixture = stage("site-context-refused-value-supplied", &[("doc.md", &doc)]);
    let stderr = refused(&fixture, &["compose", "doc.md", "value=$(rm -rf /)"]);
    assert!(stderr.contains("(shell/not-approved/rejected)"), "{stderr}");
    assert!(!stderr.contains('▶') && !stderr.contains("value: kept"), "{stderr}");
}

const RETIRED_READ: &str = "---\nagent: goose\n---\nFirst.\nRun {{ state.sequence_id }} now.\nLast.\n";
const RETIRED_READ_ROWS: [&str; 4] = ["  First.", "▶ Run {{ state.sequence_id }} now.", "      ^", "  Last."];

/// The read is found in the body the run loaded, at a position counted in
/// the file, so the real run shows the line the dry run shows.
#[test]
fn a_live_retired_name_read_shows_its_body_line_between_its_neighbors() {
    let fixture = stage("site-context-retired-read-live", &[("p.md", RETIRED_READ)]);
    let stderr = refused(&fixture, &["compose", "p.md"]);
    assert!(stderr.contains("(lifecycle/removed)"), "{stderr}");
    assert_eq!(placed(&stderr, "p.md:5:5"), RETIRED_READ_ROWS, "{stderr}");
}

/// A sequence task's document is read by the step that runs it.
#[test]
fn a_live_sequence_tasks_retired_name_read_shows_its_body_line_between_its_neighbors() {
    let (stderr, handler) = refused_task("site-context-retired-read-task", &RETIRED_READ.replace("agent: goose\n", "other: 1\n"), &[]);
    assert!(stderr.contains("(lifecycle/removed)"), "{stderr}");
    assert_eq!(placed(&stderr, "step.md:5:5"), RETIRED_READ_ROWS, "{stderr}");
    assert_eq!(handler, "line=5 column=5 code=lifecycle/removed", "{stderr}");
}

#[test]
fn a_live_retired_name_read_in_frontmatter_shows_its_property_between_its_neighbors() {
    let doc = "---\nagent: goose\ntitle: \"Run {{ state.sequence_id }}\"\nother: neighbor\n---\nBody.\n";
    let fixture = stage("site-context-retired-read-frontmatter", &[("p.md", doc)]);
    let rows = ["  ---", "  agent: goose", "▶ title: \"Run {{ state.sequence_id }}\"", "  other: neighbor", "  ---"];
    // The real run stops at the property's value; the dry run composes on
    // and is told where in that value the read is.
    assert_eq!(shown(&fixture, &["compose", "p.md"], "p.md:3:8"), rows);
    assert_eq!(shown(&fixture, &["compose", "p.md", "--dry-run"], "p.md:3:13"), rows);
}

const BAD_OPERATOR: &str = "agent: goose\nsequence: ./steps.yaml -> sequence::bogus(label)\nother: 1\n";
const STEPS: &str = "kind: sequence\nsequence:\n  - name: s\n    prompt: ./ok.md\n";
const BAD_OPERATOR_ROWS: [&str; 3] = ["  agent: goose", "▶ sequence: ./steps.yaml -> sequence::bogus(label)", "  other: 1"];

/// The root is refused before any report is built, from the text the
/// command read to find `sequence`.
#[test]
fn a_live_unknown_source_operator_shows_the_value_that_wrote_it() {
    let fixture = stage("site-context-operator-live", &[("seq.yaml", BAD_OPERATOR), ("steps.yaml", STEPS), ("ok.md", "Ok.\n")]);
    let stderr = refused(&fixture, &["sequence", "seq.yaml"]);
    assert!(stderr.contains("(sequence/not-allowed)"), "{stderr}");
    let rows: Vec<String> = placed(&stderr, "seq.yaml:2:11").into_iter().filter(|row| row.trim() != "^").collect();
    assert_eq!(rows, BAD_OPERATOR_ROWS, "{stderr}");
}

#[test]
fn a_dry_run_unknown_source_operator_shows_the_value_that_wrote_it() {
    let fixture = stage("site-context-operator-dry", &[("seq.yaml", BAD_OPERATOR), ("steps.yaml", STEPS), ("ok.md", "Ok.\n")]);
    assert_eq!(shown(&fixture, &["sequence", "seq.yaml", "--dry-run"], "seq.yaml:2:11"), BAD_OPERATOR_ROWS);
}

#[test]
fn a_live_unknown_source_operator_in_markdown_frontmatter_shows_the_value_that_wrote_it() {
    let doc = format!("---\n{BAD_OPERATOR}---\nBody.\n");
    let fixture = stage("site-context-operator-markdown", &[("seq.md", &doc), ("steps.yaml", STEPS), ("ok.md", "Ok.\n")]);
    let rows = ["  ---", "  agent: goose", "▶ sequence: ./steps.yaml -> sequence::bogus(label)", "  other: 1", "  ---"];
    assert_eq!(shown(&fixture, &["sequence", "seq.md"], "seq.md:3:11"), rows);
}

/// The rows of `link` in both runs of `sequence <file>`, which must agree.
fn both_runs(name: &str, files: &[(&str, &str)], file: &str, link: &str) -> Vec<String> {
    let fixture = stage(name, files);
    let live = shown(&fixture, &["sequence", file], link);
    assert_eq!(live, shown(&fixture, &["sequence", file, "--dry-run"], link), "the dry run shows the same lines");
    live
}

/// The admission proves the row's position in the root's text, which the
/// command still holds when the refusal stops it.
#[test]
fn a_live_markdown_row_action_shows_the_row_key_between_its_neighbors() {
    let doc = "---\nagent: goose\nsequence:\n  - name: draft\n  - name: test\n    shell: just test\n---\nWork on {{ seq.name }}.\n";
    let rows = both_runs("site-context-row-action", &[("review.md", doc)], "review.md", "review.md:6:5");
    assert_eq!(rows, ["    - name: draft", "    - name: test", "▶     shell: just test", "  ---"]);
}

#[test]
fn a_live_list_run_as_a_sequence_shows_its_kind_between_its_neighbors() {
    let rows = both_runs("site-context-list-kind", &[("rows.yaml", "kind: list\nlist: [draft]\n")], "rows.yaml", "rows.yaml:1:1");
    assert_eq!(rows, ["▶ kind: list", "  list: [draft]"]);
}

/// The refused key holds a dot, so it is located by name under `with`.
#[test]
fn a_live_reserved_with_key_shows_the_key_that_wrote_it() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: review\n    compose: ./ask.md\n    with: { topic: x, 'seq.index': parsing }\n  - name: after\n    compose: ./ask.md\n";
    let rows = both_runs("site-context-reserved-with", &[("seq.yaml", seq), ("ask.md", "Review.\n")], "seq.yaml", "seq.yaml:6:23");
    assert_eq!(rows, ["    - name: review", "      compose: ./ask.md", "▶     with: { topic: x, 'seq.index': parsing }", "    - name: after", "      compose: ./ask.md"]);
}

const ROOT_STEP: &str = "sequence:\n  - name: s\n    prompt: ./ok.md\n";

#[test]
fn a_live_misplaced_root_when_shows_its_key_between_its_neighbors() {
    let seq = format!("agent: goose\nwhen: \"true\"\n{ROOT_STEP}");
    let rows = both_runs("site-context-root-when", &[("seq.yaml", &seq), ("ok.md", "Ok.\n")], "seq.yaml", "seq.yaml:2:1");
    assert_eq!(rows, ["  agent: goose", "▶ when: \"true\"", "  sequence:", "    - name: s"]);
}

#[test]
fn a_live_misshapen_root_event_shows_its_value_between_its_neighbors() {
    let seq = format!("agent: goose\nstart: 5\n{ROOT_STEP}");
    let rows = both_runs("site-context-root-event", &[("seq.yaml", &seq), ("ok.md", "Ok.\n")], "seq.yaml", "seq.yaml:2:8");
    assert_eq!(rows, ["  agent: goose", "▶ start: 5", "  sequence:", "    - name: s"]);
}

#[test]
fn a_live_malformed_task_guard_shows_its_value_between_its_neighbors() {
    let seq = format!("agent: goose\n{ROOT_STEP}    when: \"{{{{ ((\"\nother: 1\n");
    let rows = both_runs("site-context-task-guard", &[("seq.yaml", &seq), ("ok.md", "Ok.\n")], "seq.yaml", "seq.yaml:5:11");
    assert_eq!(rows, ["    - name: s", "      prompt: ./ok.md", "▶     when: \"{{ ((\"", "  other: 1"]);
}

#[test]
fn a_live_sequence_roots_retired_name_read_shows_the_value_that_reads_it() {
    let seq = format!("agent: goose\nstart:\n  - say: \"{{{{ sequence_id }}}}\"\n{ROOT_STEP}");
    let rows = both_runs("site-context-root-retired-read", &[("seq.yaml", &seq), ("ok.md", "Ok.\n")], "seq.yaml", "seq.yaml:3:10");
    assert_eq!(rows, ["  agent: goose", "  start:", "▶   - say: \"{{ sequence_id }}\"", "  sequence:", "    - name: s"]);
}

const INTERACTIVE_ROOT: &str = "kind: sequence\ninteractive: true\nagent: goose\nsequence:\n  - name: s\n    prompt: ./ok.md\n";

/// The root is refused before its setters are layered, so the key is always
/// the document's own.
#[test]
fn a_live_interactive_sequence_root_shows_its_key_between_its_neighbors() {
    let rows = both_runs("site-context-root-interactive", &[("seq.yaml", INTERACTIVE_ROOT), ("ok.md", "Ok.\n")], "seq.yaml", "seq.yaml:2:1");
    assert_eq!(rows, ["  kind: sequence", "▶ interactive: true", "  agent: goose", "  sequence:"]);
}

#[test]
fn a_live_interactive_sequence_root_in_markdown_frontmatter_shows_its_key_between_its_neighbors() {
    let doc = format!("---\n{}---\nBody.\n", INTERACTIVE_ROOT.replace("kind: sequence\n", "other: 1\n"));
    let rows = both_runs("site-context-root-interactive-markdown", &[("seq.md", &doc), ("ok.md", "Ok.\n")], "seq.md", "seq.md:3:1");
    assert_eq!(rows, ["  ---", "  other: 1", "▶ interactive: true", "  agent: goose", "  sequence:"]);
}

const UNAPPROVED_VALUE: &str = "---\nagent: goose\nfirst: 1\nvalue: \"$(echo hi)\"\nother: neighbor\n---\nBody.\n";

/// Nothing can approve the command in a run without a terminal; the walk
/// that asks holds the document's text, so the refusal shows the property.
#[test]
fn a_live_unapproved_frontmatter_command_shows_its_property_between_its_neighbors() {
    let fixture = stage("site-context-unapproved-value", &[("doc.md", UNAPPROVED_VALUE)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert!(stderr.contains("(shell/not-approved/non-interactive)"), "{stderr}");
    assert_eq!(placed(&stderr, "doc.md:4"), ["  agent: goose", "  first: 1", "▶ value: \"$(echo hi)\"", "  other: neighbor", "  ---"], "{stderr}");
}

#[test]
fn a_live_unapproved_command_a_setter_supplied_shows_no_line_of_the_document() {
    let doc = UNAPPROVED_VALUE.replace("\"$(echo hi)\"", "kept");
    let fixture = stage("site-context-unapproved-value-supplied", &[("doc.md", &doc)]);
    let stderr = refused(&fixture, &["compose", "doc.md", "value=$(echo hi)"]);
    assert!(stderr.contains("(shell/not-approved/non-interactive)"), "{stderr}");
    assert!(!stderr.contains('▶') && !stderr.contains("value: kept"), "{stderr}");
}

const BAD_TIMEOUT: &str = "---\nagent: goose\ntimeout: nope\nother: neighbor\n---\nBody.\n";
const BAD_TIMEOUT_ROWS: [&str; 5] = ["  ---", "  agent: goose", "▶ timeout: nope", "  other: neighbor", "  ---"];

/// The launch reads the duration from frontmatter whose text the run still
/// holds, so the real run shows the value the dry run shows.
#[test]
fn a_live_unreadable_timeout_shows_its_value_between_its_neighbors() {
    let fixture = stage("site-context-timeout", &[("doc.md", BAD_TIMEOUT)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    assert!(stderr.contains("(parameters/invalid-value)"), "{stderr}");
    let rows: Vec<String> = placed(&stderr, "doc.md:3:10").into_iter().filter(|row| row.trim() != "^").collect();
    assert_eq!(rows, BAD_TIMEOUT_ROWS, "{stderr}");
}

#[test]
fn a_dry_run_unreadable_timeout_keeps_its_value_between_its_neighbors() {
    let fixture = stage("site-context-timeout-dry", &[("doc.md", BAD_TIMEOUT)]);
    assert_eq!(shown(&fixture, &["compose", "doc.md", "--dry-run"], "doc.md:3:10"), BAD_TIMEOUT_ROWS);
}

#[test]
fn an_unreadable_timeouts_record_names_its_value_and_carries_no_source() {
    let fixture = stage("site-context-timeout-record", &[("doc.md", BAD_TIMEOUT)]);
    let output = fixture.command().args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == "parameters/invalid-value").collect();
    let [row] = rows.as_slice() else { panic!("{report:#}") };
    assert_eq!((&row["location"]["line"], &row["location"]["column"]), (&3.into(), &10.into()), "{row:#}");
    let message = row["message"].as_str().unwrap();
    assert!(!message.contains("timeout: nope") && !message.contains("neighbor") && !message.contains("::code"), "{message}");
}

/// The document's line for a key a setter supplied holds the value the
/// setter displaced, so the refused duration has no site in it.
#[test]
fn a_live_unreadable_timeout_a_setter_supplied_shows_no_line_of_the_document() {
    let doc = BAD_TIMEOUT.replace("nope", "5m");
    let fixture = stage("site-context-timeout-supplied", &[("doc.md", &doc)]);
    let stderr = refused(&fixture, &["compose", "doc.md", "timeout=nope"]);
    assert!(stderr.contains("(parameters/invalid-value)"), "{stderr}");
    assert!(!stderr.contains('▶') && !stderr.contains("timeout: 5m"), "{stderr}");
}

/// A `blocked` handler reads the located value, and a message without it.
#[test]
fn a_lifecycle_handler_reads_an_unreadable_timeouts_position_and_a_message_without_the_excerpt() {
    let doc = BAD_TIMEOUT.replace(
        "other: neighbor\n",
        "other: neighbor\nblocked:\n  - append_line: [\"./err.log\", \"line={{ err.location.line }} column={{ err.location.column }} code={{ err.code }}\"]\n  - append_line: [\"./message.log\", \"{{ err.message }}\"]\n",
    );
    let fixture = stage("site-context-timeout-lifecycle", &[("doc.md", &doc)]);
    let stderr = refused(&fixture, &["compose", "doc.md"]);
    let read = |name: &str| fs::read_to_string(fixture.cwd().join(name)).unwrap_or_else(|err| panic!("{name}: {err}\n{stderr}"));
    assert_eq!(read("err.log").trim(), "line=3 column=10 code=parameters/invalid-value", "{stderr}");
    let message = read("message.log");
    assert!(message.contains("is not a duration"), "{message}");
    assert!(!message.contains("timeout: nope") && !message.contains("neighbor") && !message.contains("::code"), "{message}");
}

const PROXY_ROUTER: &str = "---\nagent: goose\ninitialize:\n  - proxy: ./target.md\n---\n\nRoute.\n";

/// The harness parses an adopted target's durations from the target's own
/// reread, so the site is in the target and never in the router.
#[test]
fn a_live_proxied_targets_unreadable_timeout_shows_the_targets_value_between_its_neighbors() {
    let fixture = stage("site-context-timeout-proxied", &[("router.md", PROXY_ROUTER), ("target.md", BAD_TIMEOUT)]);
    let stderr = refused(&fixture, &["compose", "router.md"]);
    assert!(stderr.contains("(parameters/invalid-value)"), "{stderr}");
    let rows: Vec<String> = placed(&stderr, "target.md:3:10").into_iter().filter(|row| row.trim() != "^").collect();
    assert_eq!(rows, BAD_TIMEOUT_ROWS, "{stderr}");
    assert!(!stderr.contains("router.md:"), "the router holds no site: {stderr}");
}

#[test]
fn a_live_proxied_targets_unreadable_timeout_the_router_supplied_shows_no_line_of_the_target() {
    let router = PROXY_ROUTER.replace("  - proxy: ./target.md\n", "  - proxy:\n      target: ./target.md\n      with:\n        timeout: nope\n");
    let target = BAD_TIMEOUT.replace("nope", "5m");
    let fixture = stage("site-context-timeout-proxied-supplied", &[("router.md", &router), ("target.md", &target)]);
    let stderr = refused(&fixture, &["compose", "router.md"]);
    assert!(stderr.contains("(parameters/invalid-value)"), "{stderr}");
    assert!(!stderr.contains('▶') && !stderr.contains("timeout: 5m"), "{stderr}");
}

/// A prompt task's document is read by the task's own launch, which still
/// holds its text when the duration is refused.
#[test]
fn a_live_sequence_prompt_tasks_unreadable_timeout_shows_its_value_between_its_neighbors() {
    let (stderr, handler) = refused_task("site-context-task-timeout", BAD_TIMEOUT, &[]);
    assert!(stderr.contains("(parameters/invalid-value)"), "{stderr}");
    let rows: Vec<String> = placed(&stderr, "step.md:3:10").into_iter().filter(|row| row.trim() != "^").collect();
    assert_eq!(rows, BAD_TIMEOUT_ROWS, "{stderr}");
    assert_eq!(handler, "line=3 column=10 code=parameters/invalid-value", "{stderr}");
}

#[test]
fn a_sequence_handler_reads_an_unreadable_task_timeouts_message_without_the_excerpt() {
    let sequence = format!("{TASK_SEQUENCE}  - append_line: [\"./message.log\", \"{{{{ err.message }}}}\"]\n");
    let fixture = stage("site-context-task-timeout-message", &[("seq.yaml", &sequence), ("step.md", BAD_TIMEOUT)]);
    let stderr = refused(&fixture, &["sequence", "seq.yaml"]);
    let message = fs::read_to_string(fixture.cwd().join("message.log")).unwrap_or_else(|err| panic!("message.log: {err}\n{stderr}"));
    assert!(message.contains("is not a duration"), "{message}");
    assert!(!message.contains("timeout: nope") && !message.contains("neighbor") && !message.contains("::code"), "{message}");
}

#[test]
fn a_live_sequence_prompt_tasks_unreadable_timeout_its_with_supplied_shows_no_line_of_the_document() {
    let sequence = TASK_SEQUENCE.replace("    prompt: ./step.md\n", "    prompt: ./step.md\n    with:\n      timeout: nope\n");
    let step = BAD_TIMEOUT.replace("nope", "5m");
    let fixture = stage("site-context-task-timeout-supplied", &[("seq.yaml", &sequence), ("step.md", &step)]);
    let stderr = refused(&fixture, &["sequence", "seq.yaml"]);
    assert!(stderr.contains("(parameters/invalid-value)"), "{stderr}");
    assert!(!stderr.contains('▶') && !stderr.contains("timeout: 5m"), "{stderr}");
}

const SHELL_TASK: &str = "kind: sequence\nbudget: nope\nfailure:\n  - append_line: [\"./err.log\", \"line={{ err.location.line }} column={{ err.location.column }} code={{ err.code }}\"]\nagent: goose\nsequence:\n  - name: one\n    shell: echo hi\n    timeout: nope\n";

/// A shell task writes its budget in the sequence file itself, whose text
/// the run's graph still holds at the task's turn.
#[test]
fn a_live_shell_tasks_unreadable_timeout_shows_its_value_in_the_sequence_file() {
    let fixture = stage("site-context-shell-task-timeout", &[("seq.yaml", SHELL_TASK)]);
    crate::common::write_shell_permissions(fixture.home(), "exact echo hi\n");
    let stderr = refused(&fixture, &["sequence", "seq.yaml", "--yolo"]);
    assert!(stderr.contains("(sequence/invalid-type)"), "{stderr}");
    let rows: Vec<String> = placed(&stderr, "seq.yaml:9:14").into_iter().filter(|row| row.trim() != "^").collect();
    assert_eq!(rows, ["    - name: one", "      shell: echo hi", "▶     timeout: nope"], "{stderr}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("err.log")).unwrap().trim(), "line=9 column=14 code=sequence/invalid-type", "{stderr}");
}

/// The file writes an expression, not the duration it produced.
#[test]
fn a_live_shell_tasks_unreadable_timeout_an_expression_produced_shows_no_line_of_the_file() {
    let sequence = SHELL_TASK.replace("    timeout: nope\n", "    timeout: \"{{ budget }}\"\n");
    let fixture = stage("site-context-shell-task-timeout-expression", &[("seq.yaml", &sequence)]);
    crate::common::write_shell_permissions(fixture.home(), "exact echo hi\n");
    let stderr = refused(&fixture, &["sequence", "seq.yaml", "--yolo"]);
    assert!(stderr.contains("(sequence/invalid-type)"), "{stderr}");
    assert!(!stderr.contains('▶'), "{stderr}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("err.log")).unwrap().trim(), "line= column= code=sequence/invalid-type", "{stderr}");
}

const TWO_STEPS: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./ok.md\n  - name: two\n    prompt: ./step2.md\n";

/// A later step's document is approved at its own turn, from the text that
/// turn read.
#[test]
fn a_live_sequence_steps_unapproved_frontmatter_command_shows_its_property_between_its_neighbors() {
    let fixture = stage("site-context-step-unapproved", &[("seq.yaml", TWO_STEPS), ("ok.md", "Ok.\n"), ("step2.md", UNAPPROVED_VALUE)]);
    let stderr = refused(&fixture, &["sequence", "seq.yaml"]);
    assert!(stderr.contains("(shell/not-approved/non-interactive)"), "{stderr}");
    assert_eq!(placed(&stderr, "step2.md:4"), ["  agent: goose", "  first: 1", "▶ value: \"$(echo hi)\"", "  other: neighbor", "  ---"], "{stderr}");
}

const SHELL_SOURCE: &str = "kind: sequence\nagent: goose\nsequence: \"$(echo hi)\"\nother: 1\n";

/// The command that supplies a sequence's rows is the value of its
/// `sequence` key, in the root the command still holds.
#[test]
fn a_live_unapproved_sequence_source_command_shows_its_key_between_its_neighbors() {
    let fixture = stage("site-context-unapproved-source", &[("seq.yaml", SHELL_SOURCE)]);
    let stderr = refused(&fixture, &["sequence", "seq.yaml"]);
    assert!(stderr.contains("(shell/not-approved/non-interactive)"), "{stderr}");
    let rows: Vec<String> = placed(&stderr, "seq.yaml:3:11").into_iter().filter(|row| row.trim() != "^").collect();
    assert_eq!(rows, ["  kind: sequence", "  agent: goose", "▶ sequence: \"$(echo hi)\"", "  other: 1"], "{stderr}");
}

/// A root body step composes the invocation document itself, which its
/// probe approves from the text the step read.
#[test]
fn a_live_root_body_steps_unapproved_frontmatter_command_shows_its_property_between_its_neighbors() {
    let root = UNAPPROVED_VALUE.replace("other: neighbor\n", "other: neighbor\nsequence:\n  - name: s\n");
    let fixture = stage("site-context-body-step-unapproved", &[("seq.md", &root)]);
    let stderr = refused(&fixture, &["sequence", "seq.md"]);
    assert!(stderr.contains("(shell/not-approved/non-interactive)"), "{stderr}");
    assert_eq!(placed(&stderr, "seq.md:4"), ["  agent: goose", "  first: 1", "▶ value: \"$(echo hi)\"", "  other: neighbor", "  sequence:"], "{stderr}");
}

#[test]
fn a_live_sequence_steps_unapproved_command_a_setter_supplied_shows_no_line_of_the_document() {
    let step = UNAPPROVED_VALUE.replace("\"$(echo hi)\"", "kept");
    let fixture = stage("site-context-step-unapproved-setter", &[("seq.yaml", TWO_STEPS), ("ok.md", "Ok.\n"), ("step2.md", &step)]);
    let stderr = refused(&fixture, &["sequence", "seq.yaml", "value=$(echo hi)"]);
    assert!(stderr.contains("(shell/not-approved/non-interactive)"), "{stderr}");
    assert!(!stderr.contains('▶') && !stderr.contains("value: kept"), "{stderr}");
}

/// The target's own `blocked` handler reads the position in the target.
#[test]
fn a_proxied_targets_lifecycle_handler_reads_an_unreadable_timeouts_position() {
    let target = BAD_TIMEOUT.replace(
        "other: neighbor\n",
        "other: neighbor\nblocked:\n  - append_line: [\"./err.log\", \"line={{ err.location.line }} column={{ err.location.column }} code={{ err.code }}\"]\n  - append_line: [\"./message.log\", \"{{ err.message }}\"]\n",
    );
    let fixture = stage("site-context-timeout-proxied-lifecycle", &[("router.md", PROXY_ROUTER), ("target.md", &target)]);
    let stderr = refused(&fixture, &["compose", "router.md"]);
    let read = |name: &str| fs::read_to_string(fixture.cwd().join(name)).unwrap_or_else(|err| panic!("{name}: {err}\n{stderr}"));
    assert_eq!(read("err.log").trim(), "line=3 column=10 code=parameters/invalid-value", "{stderr}");
    let message = read("message.log");
    assert!(message.contains("is not a duration"), "{message}");
    assert!(!message.contains("timeout: nope") && !message.contains("neighbor") && !message.contains("::code"), "{message}");
}
