//! A `null` invocation setter (`topic=null`) clears its key in every document
//! the invocation reaches, as an explicit `null` in `with:` does: the call's
//! `with:`, the called document's own value, and the caller's state are all
//! masked, and the called document's `default-values` still fills the key.
//!
//! Each call site gets its own test. The called document authors
//! `topic: child`, declares `default-values: { topic: fallback }`, and is
//! called with `with: { topic: call }` where the site takes one; the caller
//! holds `topic: parent`. Every document launches a recording stub provider,
//! so the recorded prompts are what each one read.

use std::fs;

use crate::common::{CliProcessFixture, launch_recorder, strip_ansi};

/// The called document: it reads `topic` into its prompt.
const TARGET: &str = "---\ntopic: child\ndefault-values:\n  topic: fallback\n---\nTOPIC=[{{ topic }}]\n";

/// Run `claudine <args> <entry> <setters>` over `files` with a `claude` stub
/// and return the prompts it read, in launch order.
fn prompts(name: &str, files: &[(&str, &str)], args: &[&str], entry: &str, setters: &[&str]) -> Vec<String> {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    for (file, text) in files {
        let path = fixture.cwd().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    let output = fixture.command().args(args).arg(fixture.cwd().join(entry)).args(setters).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "stderr:\n{stderr}");
    launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect()
}

fn composed(name: &str, router: &str, setters: &[&str]) -> Vec<String> {
    prompts(name, &[("router.md", router), ("target.md", TARGET)], &["compose", "--claude", "--yolo"], "router.md", setters)
}

fn sequenced(name: &str, root: &str, setters: &[&str]) -> Vec<String> {
    prompts(name, &[("seq.yaml", root), ("target.md", TARGET)], &["sequence", "--claude", "--yolo"], "seq.yaml", setters)
}

const PROXY: &str = "---\ntopic: parent\ninitialize:\n  - proxy: { target: \"./target.md\", with: { topic: call } }\n---\nRouter\n";

#[test]
fn an_initialize_proxy_target_falls_back() {
    assert_eq!(composed("null-setter-proxy", PROXY, &["topic=null"]), ["TOPIC=[fallback]"]);
}

#[test]
fn a_returning_prep_target_falls_back() {
    let router = "---\ntopic: parent\nstart:\n  - prep: { target: \"./target.md\", with: { topic: call } }\n---\nRouter\n";
    assert_eq!(composed("null-setter-prep", router, &["topic=null"]), ["TOPIC=[fallback]", "Router"]);
}

#[test]
fn a_direct_prompt_task_falls_back() {
    let root = "kind: sequence\ntopic: parent\nsequence:\n  - name: one\n    prompt: ./target.md\n    with: { topic: call }\n";
    assert_eq!(sequenced("null-setter-prompt-task", root, &["topic=null"]), ["TOPIC=[fallback]"]);
}

#[test]
fn a_nested_inline_sequence_task_falls_back() {
    let root = "kind: sequence\ntopic: parent\nsequence:\n  - name: outer\n    sequence:\n      - name: one\n        prompt: ./target.md\n        with: { topic: call }\n";
    assert_eq!(sequenced("null-setter-nested", root, &["topic=null"]), ["TOPIC=[fallback]"]);
}

#[test]
fn a_group_prompt_leg_falls_back() {
    let root = "kind: sequence\ntopic: parent\nsequence:\n  - name: checks\n    group:\n      name: checks\n      tasks:\n        - name: leg\n          prompt: ./target.md\n          with: { topic: call }\n";
    assert_eq!(sequenced("null-setter-group", root, &["topic=null"]), ["TOPIC=[fallback]"]);
}

/// A root's whole `sequence:` reference has no `with:`: the setter masks the
/// referenced document's own `topic`, so its rows, and a prompt one of them
/// calls, read its fallback.
#[test]
fn a_root_whole_document_reference_falls_back() {
    let fixture = CliProcessFixture::named("null-setter-root-reference");
    fixture.seed_user_config();
    crate::common::write_shell_permissions(fixture.home(), "exact echo SHOWN=fallback\n");
    for (file, text) in [
        ("seq.yaml", "kind: sequence\ntopic: parent\nsequence: ./child.yaml\n"),
        ("child.yaml", "kind: sequence\ntopic: child\ndefault-values:\n  topic: fallback\nsequence:\n  - { name: show, shell: \"echo SHOWN={{ topic }}\" }\n  - name: one\n    prompt: ./reads.md\n"),
        ("reads.md", "TOPIC=[{{ topic }}]\n"),
    ] {
        fs::write(fixture.cwd().join(file), text).unwrap();
    }
    let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    let output = fixture.command().args(["sequence", "--claude", "--yolo", "seq.yaml", "topic=null"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "stderr:\n{stderr}");
    assert!(stdout.contains("SHOWN=fallback"), "stdout:\n{stdout}\nstderr:\n{stderr}");
    let prompts: Vec<String> = launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect();
    assert_eq!(prompts, ["TOPIC=[fallback]"]);
}

/// Control: a non-null setter still outranks the call's `with:`.
#[test]
fn a_non_null_setter_outranks_with() {
    assert_eq!(composed("null-setter-control", PROXY, &["topic=typed"]), ["TOPIC=[typed]"]);
}

/// The passive preview of a prompt task reads the same cleared value the run
/// composes, and launches nothing.
#[test]
fn a_dry_run_preview_of_a_prompt_task_falls_back() {
    let fixture = CliProcessFixture::named("null-setter-dry-run");
    fixture.seed_user_config();
    let root = "kind: sequence\ntopic: parent\nsequence:\n  - name: one\n    prompt: ./target.md\n    with: { topic: call }\n";
    for (file, text) in [("seq.yaml", root), ("target.md", TARGET)] {
        fs::write(fixture.cwd().join(file), text).unwrap();
    }
    let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    let output = fixture.command().args(["sequence", "--claude", "--dry-run", "seq.yaml", "topic=null"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("TOPIC=[fallback]"), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(launch_recorder::launches(&recordings).is_empty(), "a dry run launched a provider");
}

/// The passive preview of the invocation document itself clears the key as
/// the run does, leaving its own fallback.
#[test]
fn a_dry_run_preview_of_the_invocation_document_falls_back() {
    let fixture = CliProcessFixture::named("null-setter-dry-run-root");
    fixture.seed_user_config();
    fs::write(fixture.cwd().join("target.md"), TARGET).unwrap();
    let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    let output = fixture.command().args(["compose", "--claude", "--dry-run", "target.md", "topic=null"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("TOPIC=[fallback]"), "stdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(launch_recorder::launches(&recordings).is_empty(), "a dry run launched a provider");
}

/// A `prep` in a loop gate reaches its target with the invocation's setters,
/// as every other call does: the setter outranks the target's own value.
#[test]
fn a_loop_gate_prep_target_reads_the_invocations_setter() {
    let router = "---\ntopic: parent\nloop:\n  until: \"true\"\n  gate: [{ prep: \"./target.md\" }]\n---\nRouter\n";
    assert_eq!(composed("setter-gate-prep", router, &["topic=typed"]), ["Router", "TOPIC=[typed]"]);
}

/// A `prep` in `blocked`, after the run's pre-flight refused a lifecycle
/// shell, reaches its target with the invocation's setters too.
#[test]
fn a_preflight_blocked_prep_target_reads_the_invocations_setter() {
    let fixture = CliProcessFixture::named("setter-blocked-prep");
    fixture.seed_user_config();
    let router = "---\ntopic: parent\nstart: [{ shell: \"echo refused\" }]\nblocked: [{ prep: \"./target.md\" }]\n---\nRouter\n";
    for (file, text) in [("router.md", router), ("target.md", TARGET)] {
        fs::write(fixture.cwd().join(file), text).unwrap();
    }
    let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    // No `--yolo` and no terminal: the `start` shell is refused before launch.
    let output = fixture.command().args(["compose", "--claude", "router.md", "topic=typed"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_ne!(output.status.code(), Some(0), "stderr:\n{stderr}");
    let prompts: Vec<String> = launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect();
    assert_eq!(prompts, ["TOPIC=[typed]"], "stderr:\n{stderr}");
}

/// A recovery attempt whose read fails routes through `blocked` before its own
/// preparation is installed. A `prep` there still reaches its target with the
/// invocation's setters and the source's live state, its authored `colour` and
/// the `mood` its `failure` set: launch 0 fails, `failure` retries with a
/// `count` its schema refuses, and the retried read's `blocked` calls the
/// target.
fn recovery_blocked_prep(name: &str, setter: &str) -> Vec<String> {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    let router = "---\n$schema:\n  count: number(required)\ntopic: parent\ncolour: red\ncount: 1\nfailure:\n  - set: { mood: calm }\n  - retry: { max_attempts: 1, with: { count: \"not a number\" } }\nblocked: [{ prep: \"./target.md\" }]\n---\nRouter\n";
    let target = "---\ntopic: child\ndefault-values:\n  topic: fallback\n---\nTOPIC=[{{ topic }}] COLOUR=[{{ colour }}] MOOD=[{{ mood }}]\n";
    for (file, text) in [("router.md", router), ("target.md", target)] {
        fs::write(fixture.cwd().join(file), text).unwrap();
    }
    let recordings = launch_recorder::install(&fixture, "claude", "[ \"$n\" = 0 ] && exit 1\nprintf 'ok\\n'");
    let output = fixture.command().args(["compose", "--claude", "--yolo", "router.md", setter]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_ne!(output.status.code(), Some(0), "the retried read is refused\nstderr:\n{stderr}");
    let prompts: Vec<String> = launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect();
    assert_eq!(prompts.first().map(String::as_str), Some("Router"), "stderr:\n{stderr}");
    prompts.into_iter().skip(1).chain(std::iter::once(stderr)).collect()
}

#[test]
fn a_recovery_blocked_prep_target_falls_back_under_a_null_setter() {
    let seen = recovery_blocked_prep("null-setter-recovery-prep", "topic=null");
    assert_eq!(seen[0], "TOPIC=[fallback] COLOUR=[red] MOOD=[calm]", "stderr:\n{}", seen.last().unwrap());
}

#[test]
fn a_recovery_blocked_prep_target_reads_the_invocations_setter() {
    let seen = recovery_blocked_prep("setter-recovery-prep", "topic=cli");
    assert_eq!(seen[0], "TOPIC=[cli] COLOUR=[red] MOOD=[calm]", "stderr:\n{}", seen.last().unwrap());
}
