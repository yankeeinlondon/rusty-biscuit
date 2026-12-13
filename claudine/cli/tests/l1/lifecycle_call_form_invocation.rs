//! Lifecycle actions written as calls, through the `claudine` binary: the
//! motivating initializer's array against its mapping, a `prep` or `proxy`
//! child's call resolving beside the child, a call refused at preparation
//! reaching a `prep` caller's handler with the same code the CLI prints, a
//! mutation outside the launch scope, and a group's call stack written inline
//! and in a referenced file.
//!
//! Every document launches a recording `claude` stub, so "what launched" is
//! the prompts it recorded; events append to `trace.log` files.

use std::fs;

use crate::common::{CliProcessFixture, launch_recorder, strip_ansi};

struct Run {
    status: Option<i32>,
    prompts: Vec<String>,
    stderr: String,
}

impl Run {
    /// Stderr with the status block's border and line wrapping removed.
    fn prose(&self) -> String {
        self.stderr.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

fn fixture(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for (file, text) in files {
        let path = fixture.cwd().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fixture
}

/// `claudine <args> --claude --yolo <entry>` in `fixture`.
fn run(fixture: &CliProcessFixture, args: &[&str], entry: &str) -> Run {
    let recordings = launch_recorder::install(fixture, "claude", "printf 'ok\\n'");
    let output =
        fixture.command().args(args).args(["--claude", "--yolo"]).arg(fixture.cwd().join(entry)).output().unwrap();
    let prompts = launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect();
    Run { status: output.status.code(), prompts, stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)) }
}

fn read(fixture: &CliProcessFixture, file: &str) -> Option<String> {
    fs::read_to_string(fixture.cwd().join(file)).ok()
}

fn lines(fixture: &CliProcessFixture, file: &str) -> Vec<String> {
    read(fixture, file).unwrap_or_default().lines().map(str::to_string).collect()
}

// ── The motivating initializer ───────────────────────────────────────────

const SPEC: &str = "---\ntitle: Review\n---\nSpec body\n";

/// The body reads the written value back: `length` of an array is its
/// element count, of the text `[]` two.
const READ_BACK: &str = "Rulings {{ length(frontmatter(spec, 'open-rulings')) }}\n";

/// The file the motivating initializer leaves: an actual empty array beside
/// the existing key. The call and its mapping each write these bytes.
const WRITTEN: &str = "---\ntitle: Review\nopen-rulings: []\n---\nSpec body";

/// Runs `action` as the document's `initialize`, twice: the body reads the
/// array back, and the second run rewrites the same bytes.
fn assert_initializer_writes_the_array(name: &str, action: &str) {
    let doc = format!("---\nspec: spec.md\ninitialize:\n{action}---\n{READ_BACK}");
    let fixture = fixture(name, &[("doc.md", &doc), ("spec.md", SPEC)]);
    let first = run(&fixture, &["compose"], "doc.md");
    assert_eq!(first.status, Some(0), "{}", first.stderr);
    assert_eq!(first.prompts, ["Rulings 0"], "the value is an array");
    let after_first = read(&fixture, "spec.md").unwrap();
    assert!(after_first.starts_with(WRITTEN), "{after_first}");
    let second = run(&fixture, &["compose"], "doc.md");
    assert_eq!(second.status, Some(0), "{}", second.stderr);
    assert_eq!(second.prompts, ["Rulings 0", "Rulings 0"], "the recorder keeps both runs");
    assert_eq!(read(&fixture, "spec.md").unwrap(), after_first, "a rerun rewrites the same bytes");
}

#[test]
fn lifecycle_call_form_the_motivating_initializer_writes_an_actual_empty_array() {
    assert_initializer_writes_the_array(
        "lifecycle-call-form-initializer-call",
        "  - set_frontmatter(spec, 'open-rulings', [])\n",
    );
}

/// The mapping the call stands for writes the same bytes.
#[test]
fn lifecycle_call_form_the_motivating_initializers_mapping_writes_the_same_array() {
    assert_initializer_writes_the_array(
        "lifecycle-call-form-initializer-mapping",
        "  - set_frontmatter: [\"{{ spec }}\", open-rulings, \"{{ [] }}\"]\n",
    );
}

// ── `prep` and `proxy` children ──────────────────────────────────────────

/// A `prep` call returns to the caller's next call, and the child's own call
/// resolves `./helper.log` beside the child, not the caller.
#[test]
fn lifecycle_call_form_a_prep_call_returns_and_its_childs_call_resolves_beside_the_child() {
    let caller = "---\nstart:\n  - prep('./docs/helper.md')\n  - append_line('trace.log', 'caller after')\n---\nCaller\n";
    let helper = "---\ninitialize:\n  - append_line('./helper.log', 'helper ran')\n---\nHelper\n";
    let fixture =
        fixture("lifecycle-call-form-prep-child", &[("caller.md", caller), ("docs/helper.md", helper)]);
    let run = run(&fixture, &["compose"], "caller.md");
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(run.prompts, ["Helper", "Caller"]);
    assert_eq!(lines(&fixture, "trace.log"), ["caller after"], "the action after the returning `prep` ran");
    assert_eq!(lines(&fixture, "docs/helper.log"), ["helper ran"]);
    assert!(read(&fixture, "helper.log").is_none(), "nothing resolved beside the caller");
}

/// A `proxy` call hands the run to its target, whose call resolves beside
/// the target.
#[test]
fn lifecycle_call_form_a_proxy_targets_call_resolves_beside_the_target() {
    let router = "---\ninitialize:\n  - proxy('./sub/target.md')\n---\nRouter\n";
    let target = "---\ninitialize:\n  - append_line('./target.log', 'target ran')\n---\nTarget\n";
    let fixture = fixture("lifecycle-call-form-proxy-child", &[("router.md", router), ("sub/target.md", target)]);
    let run = run(&fixture, &["compose"], "router.md");
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(run.prompts, ["Target"]);
    assert_eq!(lines(&fixture, "sub/target.log"), ["target ran"]);
    assert!(read(&fixture, "target.log").is_none());
}

// ── A call refused at preparation ────────────────────────────────────────

/// A `prep` caller that records what its `failure` handler reads.
const CALLER: &str = "---\nstart:\n  - prep('./target.md')\n  - append_line('trace.log', 'never')\nfailure:\n  - append_line('trace.log', err.code + ' ' + err.detail.property)\nfinalize:\n  - append_line('trace.log', 'finalize')\n---\nCaller\n";

/// A target whose `initialize` would change `note.md` and whose `start`
/// holds `call`.
fn refused_target(call: &str) -> String {
    format!("---\ninitialize:\n  - set_frontmatter('note.md', 'value', 'changed')\nstart:\n  - {call}\n---\nTarget\n")
}

const NOTE: &str = "---\nvalue: before\n---\n";

/// The target is refused before any of its events run, so `note.md` is
/// unchanged and nothing launches. The caller's `failure` reads the target's
/// code and `property` (`handled` is the line it writes); the CLI reports the
/// same code and file for the target composed directly, and its dry run's
/// record carries the same code, property, and file.
fn assert_refused_alike(name: &str, call: &str, code: &str, property: &str) -> Run {
    let handled = format!("{code} {property}");
    let target = refused_target(call);
    let fixture = fixture(name, &[("caller.md", CALLER), ("target.md", &target), ("note.md", NOTE)]);

    let caller = run(&fixture, &["compose"], "caller.md");
    assert_eq!(caller.status, Some(1), "{call}: {}", caller.stderr);
    assert!(caller.prompts.is_empty(), "{call}: nothing launches: {:?}", caller.prompts);
    assert_eq!(lines(&fixture, "trace.log"), [handled, "finalize".to_string()], "{call}: {}", caller.stderr);
    assert_eq!(read(&fixture, "note.md").as_deref(), Some(NOTE), "{call}: the target's `initialize` never ran");

    let direct = run(&fixture, &["compose"], "target.md");
    assert_eq!(direct.status, Some(1), "{call}: {}", direct.stderr);
    assert!(direct.prompts.is_empty(), "{call}");
    assert!(direct.stderr.contains(&format!("({code})")), "{call}: {}", direct.stderr);
    assert!(direct.stderr.contains("target.md:5"), "{call}: located at the call: {}", direct.stderr);
    assert_eq!(read(&fixture, "note.md").as_deref(), Some(NOTE), "{call}");

    let output = fixture
        .command()
        .args(["compose", "--claude", "--dry-run", "--json"])
        .arg(fixture.cwd().join("target.md"))
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{call}: {err}: {}", String::from_utf8_lossy(&output.stderr)));
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == code).collect();
    let [row] = rows.as_slice() else { panic!("{call}: the passive check reports one `{code}`: {report:#}") };
    assert_eq!(row["detail"]["property"].as_str(), Some(property), "{call}: {row:#}");
    assert!(row["location"]["file"].as_str().is_some_and(|file| file.ends_with("target.md")), "{call}: {row:#}");
    assert_eq!(read(&fixture, "note.md").as_deref(), Some(NOTE), "{call}");
    direct
}

macro_rules! refused_calls {
    ($($test:ident: $call:expr => $code:expr, $property:expr;)*) => {$(
        #[test]
        fn $test() {
            assert_refused_alike(concat!("lifecycle-call-form-refused-", stringify!($test)), $call, $code, $property);
        }
    )*};
}

refused_calls! {
    lifecycle_call_form_refused_malformed: "info('a'" => "expression/malformed", "start[0]";
    lifecycle_call_form_refused_call_shape: "info('a') + 1" => "lifecycle/invalid-value/call-shape", "start[0]";
    lifecycle_call_form_refused_unknown_verb: "bogus('x')" => "lifecycle/unknown", "start[0]";
    lifecycle_call_form_refused_missing_argument: "append_line('trace.log')" => "expression/arguments/missing", "start[0]";
    lifecycle_call_form_refused_surplus_argument: "info('a', 'b')" => "expression/arguments/too-many", "start[0]";
    lifecycle_call_form_refused_type_mismatch: "retry('x')" => "expression/arguments/invalid-type", "start[0]";
    lifecycle_call_form_refused_set_destination: "set(key, true)" => "lifecycle/invalid-value/set-destination", "start[0]";
}

/// `proxy`'s `with` is an option only its mapping names: a `prep` caller's
/// handler reads it from `err.detail.mapping_options`.
#[test]
fn lifecycle_call_form_a_proxy_calls_extra_argument_sends_its_mapping_options() {
    let caller = CALLER.replace(
        "err.code + ' ' + err.detail.property",
        "err.code + ' ' + err.detail.property + ' ' + err.detail.mapping_options[0]",
    );
    let target = refused_target("proxy('./next.md', 'extra')");
    let fixture = fixture(
        "lifecycle-call-form-proxy-surplus",
        &[("caller.md", &caller), ("target.md", &target), ("note.md", NOTE), ("next.md", "Next\n")],
    );
    let ran = run(&fixture, &["compose"], "caller.md");
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(ran.prompts.is_empty(), "{:?}", ran.prompts);
    assert_eq!(lines(&fixture, "trace.log"), ["expression/arguments/too-many start[0] with", "finalize"], "{}", ran.stderr);
    assert_eq!(read(&fixture, "note.md").as_deref(), Some(NOTE));
}

/// The CLI's report of the same call names the option and the mapping form.
#[test]
fn lifecycle_call_form_a_proxy_calls_extra_argument_is_reported_with_its_mapping_remedy() {
    let direct = assert_refused_alike(
        "lifecycle-call-form-proxy-surplus-direct",
        "proxy('./next.md', 'extra')",
        "expression/arguments/too-many",
        "start[0]",
    );
    let prose = direct.prose();
    assert!(prose.contains("only its mapping form takes them"), "{}", direct.stderr);
    assert!(prose.contains("- `with`"), "{}", direct.stderr);
}

// ── A mutation outside the launch scope ──────────────────────────────────

/// Runs `action` in `start` against a path outside the launch scope; the
/// `failure` handler records the refusal's `reason` and `operation`.
fn outside_root_handled(name: &str, action: &str) -> Vec<String> {
    let fixture = CliProcessFixture::named(name);
    let outside = fixture.home().join("outside.log");
    let log = biscuit_file::to_forward_slash_string(&outside);
    let doc = format!(
        "---\nlog: \"{log}\"\nstart:\n{action}failure:\n  - when: \"err.code == 'system/file/not-allowed'\"\n    then:\n      - append_line('trace.log', err.detail.reason + ' ' + err.detail.operation)\n---\nBody\n"
    );
    fs::write(fixture.cwd().join("doc.md"), doc).unwrap();
    let ran = run(&fixture, &["compose"], "doc.md");
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(ran.prompts.is_empty(), "{:?}", ran.prompts);
    assert!(!outside.exists(), "nothing was written outside");
    lines(&fixture, "trace.log")
}

/// What the `failure` handler of [`outside_root_handled`] records, for the
/// call and its mapping alike.
const OUTSIDE_ROOT_HANDLED: [&str; 1] = ["outside_mutation_root write"];

/// A call that writes outside the launch scope fails when it runs, and
/// writes nothing.
#[test]
fn lifecycle_call_form_a_mutation_outside_the_launch_scope_is_refused_when_it_runs() {
    let handled = outside_root_handled("lifecycle-call-form-outside-root-call", "  - append_line(log, 'started')\n");
    assert_eq!(handled, OUTSIDE_ROOT_HANDLED);
}

/// Its mapping is refused with the same code and detail.
#[test]
fn lifecycle_call_form_a_mutation_outside_the_launch_scope_reads_as_its_mappings() {
    let handled = outside_root_handled("lifecycle-call-form-outside-root-mapping", "  - append_line: [\"{{ log }}\", started]\n");
    assert_eq!(handled, OUTSIDE_ROOT_HANDLED);
}

// ── A group's stack, inline and referenced ───────────────────────────────

/// One group's events written as calls: they set `note.md` beside the file
/// that wrote them, then log what they read.
fn group_events(indent: &str) -> String {
    format!(
        "{indent}initialize: set_frontmatter('./note.md', 'value', 'seen')\n{indent}finalize:\n{indent}  - append_line('./trace.log', 'group ' + frontmatter('./note.md', 'value'))\n"
    )
}

const LEG: &str = "[{name: leg, prompt: ./leg.md}]";

/// Runs `seq.yaml` (and `group`, when given, as `sub/g.yaml`) beside a
/// `note.md` and `leg.md` in the root and in `sub/`.
fn run_group(name: &str, seq: &str, group: Option<&str>) -> (CliProcessFixture, Run) {
    let shared = [("note.md", NOTE), ("leg.md", "Leg\n"), ("sub/note.md", NOTE), ("sub/leg.md", "Sub leg\n"), ("seq.yaml", seq)];
    let fixture = fixture(name, &shared);
    if let Some(group) = group {
        fs::write(fixture.cwd().join("sub/g.yaml"), group).unwrap();
    }
    let ran = run(&fixture, &["sequence"], "seq.yaml");
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    (fixture, ran)
}

/// Inline in the sequence file, the group's calls resolve beside it.
#[test]
fn lifecycle_call_form_a_groups_inline_call_stack_resolves_beside_the_sequence() {
    let seq = format!("kind: sequence\nsequence:\n  - name: one\n    group:\n      tasks: {LEG}\n{}", group_events("      "));
    let (fixture, ran) = run_group("lifecycle-call-form-group-inline", &seq, None);
    assert_eq!(ran.prompts, ["Leg"]);
    assert_eq!(lines(&fixture, "trace.log"), ["group seen"]);
    assert_eq!(read(&fixture, "sub/note.md").as_deref(), Some(NOTE));
}

/// The same stack in a referenced group file runs the same calls, resolved
/// beside the group file.
#[test]
fn lifecycle_call_form_a_groups_referenced_call_stack_resolves_beside_its_file() {
    let seq = "kind: sequence\nsequence:\n  - name: one\n    group: ./sub/g.yaml\n";
    let group = format!("kind: group\ntasks: {LEG}\n{}", group_events(""));
    let (fixture, ran) = run_group("lifecycle-call-form-group-referenced", seq, Some(&group));
    assert_eq!(ran.prompts, ["Sub leg"]);
    assert_eq!(lines(&fixture, "sub/trace.log"), ["group seen"]);
    assert_eq!(read(&fixture, "note.md").as_deref(), Some(NOTE));
    assert!(read(&fixture, "trace.log").is_none());
}

/// A group whose `start` calls `prep('./target.md')`, in a sequence that
/// writes `topic` under `schema`; returns what the target rendered.
fn group_prep_sees(name: &str, schema: &str) -> Vec<String> {
    let target = "---\ndefault-values:\n  topic: fallback\n---\nTOPIC=[{{ topic }}]\n";
    let seq = format!(
        "kind: sequence\n{schema}topic: private\nsequence:\n  - name: one\n    group:\n      tasks: {LEG}\n      start: prep('./target.md')\n"
    );
    let fixture = fixture(name, &[("target.md", target), ("leg.md", "Leg\n"), ("seq.yaml", &seq)]);
    let ran = run(&fixture, &["sequence"], "seq.yaml");
    assert_eq!(ran.status, Some(0), "{schema}: {}", ran.stderr);
    ran.prompts
}

/// A group's `prep` call does not pass what the sequence's schema isolates:
/// the target falls back to its own default.
#[test]
fn lifecycle_call_form_a_groups_prep_call_does_not_pass_an_isolated_value() {
    let seen = group_prep_sees("lifecycle-call-form-group-isolated", "$schema:\n  topic: 'string(isolated)'\n");
    assert_eq!(seen, ["TOPIC=[fallback]", "Leg"]);
}

/// Without the isolation the same `prep` call passes the sequence's value.
#[test]
fn lifecycle_call_form_a_groups_prep_call_passes_a_value_that_is_not_isolated() {
    assert_eq!(group_prep_sees("lifecycle-call-form-group-shared", ""), ["TOPIC=[private]", "Leg"]);
}
