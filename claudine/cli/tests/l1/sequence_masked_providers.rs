//! A masked or withheld `agent`/`model` stays masked through provider
//! selection.
//!
//! An explicit `null` in a call's `with:` masks the value the sender defined
//! (and the called document's own), and a sender-side `isolated` marker
//! withholds it. Provider selection reads the same folded inputs as every
//! other consumer, so neither the real run nor the passive preview may fall
//! back to an enclosing document's raw `agent` or `model`. A declared
//! fallback (`default-values`) is still available. Every provider is a
//! recording stub (`common::launch_recorder`), so the tests are Unix-only.

use std::fs;

use crate::common::{CliProcessFixture, launch_recorder, strip_ansi};

struct Outcome {
    code: Option<i32>,
    stderr: String,
    /// The argv of each launch, in launch order.
    launches: Vec<Vec<String>>,
}

fn fixture(name: &str, files: &[(&str, &str)]) -> (CliProcessFixture, std::path::PathBuf) {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    launch_recorder::install(&fixture, "codex", "printf 'ok\\n'");
    launch_recorder::install(&fixture, "goose", "printf 'ok\\n'");
    let record = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    for (file, text) in files {
        let path = fixture.cwd().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    (fixture, record)
}

fn run(name: &str, files: &[(&str, &str)], args: &[&str]) -> Outcome {
    let (fixture, record) = fixture(name, files);
    let output = fixture.command().args(args).output().unwrap();
    Outcome {
        code: output.status.code(),
        stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)).split_whitespace().collect::<Vec<_>>().join(" "),
        launches: launch_recorder::launches(&record),
    }
}

/// `claudine sequence seq.yaml` refuses before any launch with the
/// missing-provider condition.
fn assert_missing_provider(name: &str, files: &[(&str, &str)]) {
    let outcome = run(name, files, &["sequence", "seq.yaml", "--yolo"]);
    assert_eq!(outcome.code, Some(1), "stderr:\n{}", outcome.stderr);
    assert!(outcome.launches.is_empty(), "a provider launched: {:?}\nstderr:\n{}", outcome.launches, outcome.stderr);
    assert!(outcome.stderr.contains("agent/missing"), "stderr:\n{}", outcome.stderr);
}

/// `claudine sequence seq.yaml --dry-run --json`: its exit code, error codes,
/// and the provider each `models` row names.
fn preview(name: &str, files: &[(&str, &str)]) -> (Option<i32>, Vec<String>, Vec<String>) {
    let (fixture, record) = fixture(name, files);
    let output = fixture.command().args(["sequence", "seq.yaml", "--yolo", "--dry-run", "--json"]).output().unwrap();
    assert!(launch_recorder::launches(&record).is_empty(), "the preview launched a provider");
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    let errors = envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["severity"] == "error")
        .filter_map(|row| row["code"].as_str().map(str::to_string))
        .collect();
    let providers = envelope["models"].as_array().map(|rows| {
        rows.iter().filter_map(|row| row["provider"].as_str().map(str::to_string)).collect()
    }).unwrap_or_default();
    (output.status.code(), errors, providers)
}

const TARGET: (&str, &str) = ("sub/target.md", "Token T.\n");

/// A root that defines `agent: claude` (plus `extra`) and runs the whole
/// referenced document `sub/rows.yaml`, whose rows are `rows`.
fn referenced(extra: &str, rows: &str) -> [(&'static str, String); 2] {
    [
        ("seq.yaml", format!("kind: sequence\nagent: claude\n{extra}sequence: ./sub/rows.yaml\n")),
        ("sub/rows.yaml", format!("kind: sequence\nsequence:\n{rows}")),
    ]
}

fn files<'a>(staged: &'a [(&'static str, String)], more: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    staged.iter().map(|(name, text)| (*name, text.as_str())).chain(more.iter().copied()).collect()
}

const DIRECT_ROW: &str = "  - { name: t, prompt: ./target.md, with: { agent: null } }\n";
const NESTED_ROW: &str = "  - name: n\n    sequence:\n      - { name: t, prompt: ./target.md, with: { agent: null } }\n";
const GROUP_ROW: &str = "  - name: g\n    group:\n      tasks:\n        - { name: t, prompt: ./target.md, with: { agent: null } }\n";

macro_rules! masked_in_a_root_reference {
    ($($name:ident: $extra:expr, $rows:expr;)+) => {$(
        #[test]
        fn $name() {
            let staged = referenced($extra, $rows);
            assert_missing_provider(stringify!($name), &files(&staged, &[TARGET]));
        }
    )+};
}

// R1-F3.1–F3.4: inside a root's whole-document reference, a cleared or
// withheld root `agent` is not a fallback for any task.
masked_in_a_root_reference! {
    root_reference_direct_task_with_a_null_agent_is_missing_a_provider: "", DIRECT_ROW;
    root_reference_nested_task_with_a_null_agent_is_missing_a_provider: "", NESTED_ROW;
    root_reference_group_leg_with_a_null_agent_is_missing_a_provider: "", GROUP_ROW;
    root_reference_with_a_sender_isolated_agent_is_missing_a_provider:
        "$schema: { agent: 'string(isolated)' }\n", "  - { name: t, prompt: ./target.md }\n";
}

/// R1-F3.5: the passive preview agrees with the run: a located
/// missing-provider error, and no row naming Claude.
#[test]
fn root_reference_preview_reports_the_missing_provider() {
    let staged = referenced("", DIRECT_ROW);
    let (code, errors, providers) = preview("masked-preview", &files(&staged, &[TARGET]));
    assert_eq!(code, Some(2), "errors: {errors:?}");
    assert!(errors.iter().any(|code| code == "agent/missing"), "errors: {errors:?}");
    assert!(!providers.iter().any(|provider| provider == "claude"), "providers: {providers:?}");
}

macro_rules! masked_without_a_root_reference {
    ($($name:ident: $rows:expr;)+) => {$(
        #[test]
        fn $name() {
            let root = format!("kind: sequence\nagent: claude\nsequence:\n{}", $rows.replace("./target.md", "./sub/target.md"));
            assert_missing_provider(stringify!($name), &[("seq.yaml", root.as_str()), TARGET]);
        }
    )+};
}

// R1-F3.6 controls: the same shapes written in the root itself.
masked_without_a_root_reference! {
    root_direct_task_with_a_null_agent_is_missing_a_provider: DIRECT_ROW;
    root_nested_task_with_a_null_agent_is_missing_a_provider: NESTED_ROW;
    root_group_leg_with_a_null_agent_is_missing_a_provider: GROUP_ROW;
}

/// R1-F3.9: a root's `model` is masked with its `agent`; with no fallback
/// nothing launches.
#[test]
fn root_reference_masked_agent_and_model_launch_nothing() {
    let staged = referenced("model: parent-model\n", "  - { name: t, prompt: ./target.md, with: { agent: null, model: null } }\n");
    assert_missing_provider("masked-model", &files(&staged, &[TARGET]));
}

/// R1-F3.9 with a declared agent fallback: the fallback launches, never with
/// the root's masked model.
#[test]
fn root_reference_masked_model_is_not_forwarded_beside_a_declared_fallback() {
    let staged = [
        ("seq.yaml", "kind: sequence\ndefault-values: { agent: claude }\nmodel: parent-model\nsequence: ./sub/rows.yaml\n".to_string()),
        ("sub/rows.yaml", "kind: sequence\nsequence:\n  - { name: t, prompt: ./target.md, with: { model: null } }\n".to_string()),
    ];
    let outcome = run("masked-model-fallback", &files(&staged, &[TARGET]), &["sequence", "seq.yaml", "--yolo"]);
    assert_eq!(outcome.code, Some(0), "stderr:\n{}", outcome.stderr);
    let [argv] = outcome.launches.as_slice() else { panic!("{:?}\nstderr:\n{}", outcome.launches, outcome.stderr) };
    assert!(argv[0].ends_with("claude"), "{argv:?}");
    assert!(!argv.iter().any(|arg| arg == "parent-model"), "the masked model was forwarded: {argv:?}");
}

const INNER: (&str, &str) = ("sub/inner.yaml", "kind: sequence\nagent: goose\nsequence:\n  - { name: t, prompt: ./target.md }\n");
const CALLS_INNER: &str = "  - { name: inner, sequence: ./inner.yaml, with: { agent: null } }\n";

/// R1-F3.10: a nested document's own `agent` is masked by its call's
/// explicit `null`, in the root and inside a root reference alike.
#[test]
fn a_null_call_masks_a_nested_documents_own_agent() {
    let root = format!("kind: sequence\nagent: claude\nsequence:\n{}", CALLS_INNER.replace("./inner.yaml", "./sub/inner.yaml"));
    assert_missing_provider("masked-nested-own", &[("seq.yaml", root.as_str()), INNER, TARGET]);
}

#[test]
fn a_null_call_masks_a_nested_documents_own_agent_inside_a_root_reference() {
    let staged = referenced("", CALLS_INNER);
    assert_missing_provider("masked-nested-own-reference", &files(&staged, &[INNER, TARGET]));
}

const BODY: (&str, &str) = ("sub/body.md", "---\nagent: goose\nsequence:\n  - name: body\n---\nToken BODY.\n");
const CALLS_BODY: &str = "  - { name: outer, sequence: ./body.md, with: { agent: null } }\n";

/// R1-F3.14: a body step of a called Markdown sequence document selects from
/// the call's folded inputs, so the call's `null` masks the document's own
/// `agent` and the root's; no enclosing document's raw `agent` is read.
#[test]
fn a_null_call_masks_a_called_body_documents_agent() {
    let root = format!("kind: sequence\nagent: claude\nsequence:\n{}", CALLS_BODY.replace("./body.md", "./sub/body.md"));
    assert_missing_provider("masked-body", &[("seq.yaml", root.as_str()), BODY]);
}

#[test]
fn a_null_call_masks_a_called_body_documents_agent_inside_a_root_reference() {
    let staged = referenced("", CALLS_BODY);
    assert_missing_provider("masked-body-reference", &files(&staged, &[BODY]));
}

/// R1-F3.7 controls: a `proxy` or `prep` that clears `agent` masks the
/// target's own `agent` and the router's: nothing launches on either.
macro_rules! masked_handoff {
    ($($name:ident: $event:literal, $verb:literal;)+) => {$(
        #[test]
        fn $name() {
            let router = format!("---\nagent: claude\n{}:\n  - {}: {{ target: ./target.md, with: {{ agent: null }} }}\n---\nRouter.\n", $event, $verb);
            let files = [("router.md", router.as_str()), ("target.md", "---\nagent: goose\n---\nToken T.\n")];
            let outcome = run(stringify!($name), &files, &["compose", "router.md", "--yolo"]);
            assert_ne!(outcome.code, Some(0), "stderr:\n{}", outcome.stderr);
            assert!(outcome.launches.is_empty(), "a provider launched: {:?}\nstderr:\n{}", outcome.launches, outcome.stderr);
            assert!(outcome.stderr.contains("agent/missing"), "stderr:\n{}", outcome.stderr);
        }
    )+};
}

masked_handoff! {
    a_proxy_with_a_null_agent_masks_the_targets_and_routers_agent: "initialize", "proxy";
    a_prep_with_a_null_agent_masks_the_targets_and_routers_agent: "start", "prep";
}

/// Control: without a mask, a task inside a root reference inherits the
/// root's `agent` through its folded inputs, and the preview agrees.
#[test]
fn root_reference_task_inherits_the_roots_agent() {
    let staged = referenced("", "  - { name: t, prompt: ./target.md }\n");
    let outcome = run("inherited-root-agent", &files(&staged, &[TARGET]), &["sequence", "seq.yaml", "--yolo"]);
    assert_eq!(outcome.code, Some(0), "stderr:\n{}", outcome.stderr);
    let binaries: Vec<&str> = outcome.launches.iter().map(|argv| argv[0].as_str()).collect();
    assert_eq!(binaries, ["claude"], "stderr:\n{}", outcome.stderr);
    let (code, errors, providers) = preview("inherited-root-agent-preview", &files(&staged, &[TARGET]));
    assert_eq!((code, errors), (Some(0), Vec::<String>::new()));
    assert_eq!(providers, ["claude"]);
}

/// `claudine sequence seq.yaml --dry-run` with `args`: the human report on
/// stderr, whitespace-collapsed.
fn dry_report(name: &str, files: &[(&str, &str)], args: &[&str]) -> String {
    let (fixture, record) = fixture(name, files);
    let output = fixture.command().args(["sequence", "seq.yaml", "--yolo", "--dry-run"]).args(args).output().unwrap();
    assert!(launch_recorder::launches(&record).is_empty(), "the preview launched a provider");
    strip_ansi(&String::from_utf8_lossy(&output.stderr)).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// R1-F3.18: a call's `with: { agent: null }` reaches a called Markdown
/// document's body step as the call's input, and its trace says so: never
/// as a caller setter.
#[test]
fn a_called_body_documents_null_call_input_is_traced_as_the_calls_with() {
    let root = format!("kind: sequence\nsequence:\n{}", CALLS_BODY.replace("./body.md", "./sub/body.md"));
    let report = dry_report("traced-body-with", &[("seq.yaml", root.as_str()), BODY], &[]);
    assert!(report.contains("with.agent: names no provider (null)"), "{report}");
    assert!(!report.contains("agent= setter: names no provider"), "{report}");
}

/// R1-F3.18 control: an invocation setter `agent=null` is still traced as
/// the caller's setter.
#[test]
fn an_invocation_null_agent_setter_is_traced_as_a_setter() {
    let root = "kind: sequence\nsequence:\n  - { name: outer, sequence: ./sub/body.md }\n";
    let report = dry_report("traced-body-setter", &[("seq.yaml", root), BODY], &["agent=null"]);
    assert!(report.contains("agent= setter: names no provider (null)"), "{report}");
}
