//! The call check over a sequence's or group's own events: the verdict its
//! handlers would get as a document's, in the file that wrote them.

use serde_json::json;
use std::fs;

use tempfile::TempDir;

use super::check_tree_tests::check;
use super::runtime_fixture::load_sequence_fixture;
use super::*;
use crate::composition::sequence::resolve_sequence_plan;
use darkmatter::lifecycle::{AuthoredSegment, LifecycleCallSite};

/// Reads `expression` under guards that prove `exit_code` a number.
fn guarded(expression: &str) -> String {
    let guard = "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null";
    json!([{ "when": guard, "then": [{ "warn": format!("{{{{ {expression} }}}}") }] }]).to_string()
}

pub(super) const OK: (&str, &str) = ("ok.md", "ok\n");
const CHILDREN: &str = "[{name: leg, prompt: ./ok.md}]";

pub(super) fn graph(dir: &std::path::Path, root: &str) -> Result<PreflightGraph, CompositionError> {
    let source = load_sequence_fixture(&dir.join(root).display().to_string()).unwrap();
    let resolution = crate::test_support::context_for(&source.resolved_path);
    let plan = resolve_sequence_plan(&source, &resolution)?.expect("a sequence");
    build_preflight_graph(&plan, &source, &resolution)
}

/// The files to write, the file that wrote the handler, and its property.
pub(super) type Placement = (Vec<(&'static str, String)>, &'static str, &'static str);

/// Every shape a container is written in, with `events` on it: the files
/// (root first), the file that wrote the events, and their place in it.
pub(super) fn placements(events: &str) -> Vec<Placement> {
    let root = |task: &str| ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: one\n    {task}\n"));
    let inline = events.lines().map(|line| format!("    {line}\n")).collect::<String>();
    let deep = events.lines().map(|line| format!("      {line}\n")).collect::<String>();
    let leg = events.lines().map(|line| format!("          {line}\n")).collect::<String>();
    vec![
        (vec![root("sequence: ./live.yaml"), ("live.yaml", format!("kind: sequence\n{events}sequence: {CHILDREN}\n"))], "live.yaml", ""),
        (vec![root("group: ./g.yaml"), ("g.yaml", format!("kind: group\n{events}tasks: {CHILDREN}\n"))], "g.yaml", ""),
        (
            vec![root("group: two@./all.yaml"), (
                "all.yaml",
                format!("kind: group-catalog\ngroups:\n  - {{name: one, tasks: {CHILDREN}}}\n  - name: two\n{inline}    tasks: {CHILDREN}\n"),
            )],
            "all.yaml",
            "groups[1].",
        ),
        (vec![root(&format!("sequence: {CHILDREN}\n{inline}"))], "seq.yaml", "sequence[0]."),
        (vec![root(&format!("group:\n{deep}      tasks: {CHILDREN}"))], "seq.yaml", "sequence[0].group."),
        (
            vec![root(&format!("group:\n      tasks:\n        - name: leg\n          sequence: {CHILDREN}\n{leg}"))],
            "seq.yaml",
            "sequence[0].group.tasks[0].",
        ),
        (vec![root("task: ./t.yaml"), ("t.yaml", format!("kind: task\nsequence: {CHILDREN}\n{events}"))], "t.yaml", ""),
        (vec![root("sequence: ./child.md"), ("child.md", format!("---\n{events}sequence: [{{name: leg}}]\n---\nBody.\n"))], "child.md", ""),
    ]
}

/// Walks `files` as a run does and as a check does, and expects both to
/// refuse `property` in `file`, located there.
fn refused(files: &[(&str, String)], file: &str, property: &str) {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(OK.0), OK.1).unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    let live = graph(dir.path(), files[0].0).expect_err("refused");
    let mut check = check(dir.path(), files[0].0);
    let mut found: Vec<_> = check.tasks.iter_mut().flat_map(|task| task.failures.drain(..)).map(|failure| failure.error).collect();
    assert_eq!(found.len(), 1, "{files:?}: {found:?}");
    for error in [live, found.remove(0)] {
        let CompositionError::LifecycleCallRejected { source_path, property: at, diagnostic, .. } = &error else {
            panic!("{files:?}: {error:?}");
        };
        assert_eq!(source_path.file_name().unwrap(), file, "{files:?}");
        assert_eq!(at, property, "{files:?}");
        let text = &files.iter().find(|(name, _)| *name == file).unwrap().1;
        let line = text.lines().position(|line| line.contains("keys(")).unwrap() + 1;
        assert_eq!(diagnostic.source.as_ref().map(|source| source.line), Some(Some(line)), "{files:?}: {diagnostic:?}");
    }
}

#[test]
fn a_container_handler_its_guards_prove_wrong_is_refused_where_it_is_written() {
    let events = format!("failure: {}\n", guarded("keys(err.cause.detail.exit_code)"));
    for (files, file, owner) in placements(&events) {
        refused(&files, file, &format!("{owner}failure[0].then[0].warn.text"));
    }
}

#[test]
fn a_container_loop_gate_is_checked_too() {
    let events = "loop: {\"max\": 1, \"until\": \"true\", \"gate\": [{\"warn\": \"{{ keys(true) }}\"}]}\n";
    for (files, file, owner) in placements(events) {
        refused(&files, file, &format!("{owner}loop.gate[0].warn.text"));
    }
}

/// An action written as a call is one surface at its own scalar: a list
/// item, a whole event, and a whole loop gate of a container's events, each
/// named and located as the container's file writes it.
#[test]
fn lifecycle_call_form_container_handlers_are_checked_where_they_are_written() {
    for (events, property) in [
        ("failure: [\"warn(keys(true))\"]", "failure[0]"),
        ("failure: warn(keys(true))", "failure"),
        ("loop: {\"max\": 1, \"until\": \"true\", \"gate\": \"warn(keys(true))\"}", "loop.gate"),
    ] {
        let text = format!("kind: sequence\nsequence:\n  - name: one\n    group:\n      tasks: {CHILDREN}\n      {events}\n");
        let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(&text).unwrap();
        let root: Value = serde_json::to_value(yaml).unwrap();
        let owner = [AuthoredSegment::Key("sequence".into()), AuthoredSegment::Index(0), AuthoredSegment::Key("group".into())];
        let path = std::path::Path::new("seq.yaml");
        let site = LifecycleCallSite { source_path: path, authored: Some(&text), owner: &owner };
        let error = crate::composition::lifecycle::reject_incompatible_container_calls(&root["sequence"][0]["group"], site, None)
            .expect_err(events);
        let CompositionError::LifecycleCallRejected { property: at, diagnostic, .. } = &error else {
            panic!("{events}: {error:?}");
        };
        assert_eq!(at, &format!("sequence[0].group.{property}"), "{events}");
        let source = diagnostic.source.as_ref().expect("a source");
        let column = text.lines().nth(5).unwrap().rfind("true").unwrap() + 1;
        assert_eq!((source.line, source.column), (Some(6), Some(column)), "{events}: the caret is on the operand");
    }
}

#[test]
fn a_container_handler_that_can_bind_is_accepted() {
    let events = format!("failure: {}\n", guarded("string(err.cause.detail.exit_code)"));
    for (files, ..) in placements(&events) {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(OK.0), OK.1).unwrap();
        for (name, text) in &files {
            fs::write(dir.path().join(name), text).unwrap();
        }
        graph(dir.path(), "seq.yaml").unwrap_or_else(|error| panic!("{files:?}: {error}"));
        let check = check(dir.path(), "seq.yaml");
        assert!(check.tasks.iter().all(|task| task.failures.is_empty() && task.warnings.is_empty()), "{files:?}");
    }
}

#[test]
fn a_container_two_tasks_run_warns_once_and_types_calls_by_its_own_schema() {
    let check = {
        let dir = TempDir::new().unwrap();
        let live = "kind: sequence\n$schema:\n  count: number | array\ncount: 3\nfailure:\n  - warn: \"{{ keys(count) }}\"\nsequence: [{name: leg, prompt: ./ok.md}]\n";
        fs::write(dir.path().join(OK.0), OK.1).unwrap();
        fs::write(dir.path().join("live.yaml"), live.replace("number | array", "number | object")).unwrap();
        fs::write(dir.path().join("seq.yaml"), "kind: sequence\nsequence:\n  - {name: a, sequence: ./live.yaml}\n  - {name: b, sequence: ./live.yaml}\n").unwrap();
        check(dir.path(), "seq.yaml")
    };
    let warnings: Vec<_> = check.tasks.iter().flat_map(|task| &task.warnings).map(|warning| warning.message.as_str()).collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("failure[0].warn.text"), "{warnings:?}");
}
