//! A `shell` call in a sequence: a container's call resolves at graph
//! approval and is approved only by its exact bytes, and a referenced prompt
//! document's call is stamped per occurrence, so its task runs the bytes
//! approval saw whatever state it meets when it prepares.

use std::fs;

use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest};
use tempfile::TempDir;

use super::container_calls_tests::{OK, graph, placements};
use super::*;
use crate::composition::error::ShellApprovalFailure;
use crate::composition::preflight::{PreFlightResult, resolve_graph_shell_approvals};
use crate::harness::shell::ShellApprovalOptions;

/// Writes `files` (and the leg's `ok.md`) under a new directory.
fn written(files: &[(&str, String)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(OK.0), OK.1).unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

/// Approve `graph` against user permissions holding `rules`, with no
/// handler, composing each referenced prompt under its `with:`.
fn approve(graph: &PreflightGraph, rules: &[&str]) -> Result<PreFlightResult, CompositionError> {
    let policy = TempDir::new().unwrap();
    let options = ShellApprovalOptions {
        permissions: crate::harness::shell::test_support::user_permissions(policy.path(), rules),
        ..Default::default()
    };
    resolve_graph_shell_approvals(graph, &options, &|reference| {
        let options = ComposeOptions::new()
            .with_source_file(&reference.path)
            .with_deferred_schema_verdict(true)
            .with_deferred_shell_roots(reference.deferred_shell_roots())
            .with_data_overrides(Value::Object(reference.with.clone()));
        Ok(ComposeRequest::with_context(options, crate::test_support::context_for(&reference.path)).unwrap())
    }, None)
}

#[test]
fn lifecycle_call_form_a_container_shell_call_reading_a_late_sequence_root_is_refused() {
    let events = "success:\n  - \"shell('echo ' + seq.index)\"\n";
    for (files, file, owner) in placements(events) {
        let dir = written(&files);

        // As `claudine sequence` reports a refusal.
        let root = super::runtime_fixture::load_sequence_fixture(&dir.path().join(files[0].0).display().to_string()).unwrap();
        let error = graph(dir.path(), files[0].0)
            .expect_err("`seq.index` has no value at approval")
            .locate_sequence_refusal(&root, &Default::default(), false);

        let CompositionError::LifecycleCall(failure) = error.presented() else { panic!("{files:?}: {error:?}") };
        assert_eq!(failure.code(), "lifecycle/not-allowed/shell-call", "{files:?}");
        assert_eq!(failure.facts()["name"], "seq.index", "{files:?}");
        assert_eq!(failure.source_path.file_name().unwrap(), file, "{files:?}");
        assert_eq!(failure.property, format!("{owner}success[0]"), "{files:?}");
    }
}

#[test]
fn lifecycle_call_form_a_container_shell_call_is_approved_by_its_exact_bytes() {
    let events = "success:\n  - \"shell('echo hi')\"\n";
    for (at, (files, _, _)) in placements(events).into_iter().enumerate() {
        let dir = written(&files);
        let graph = graph(dir.path(), files[0].0).expect("the call resolves at approval");
        let calls: Vec<_> = graph.shell_commands.iter().filter(|command| command.exact_call).collect();
        assert_eq!(calls.len(), 1, "{files:?}: {:?}", graph.shell_commands);
        assert_eq!(calls[0].command, "echo hi", "{files:?}");
        // Approval reads every placement's commands alike: one inline group
        // and one referenced group file prove it.
        if ![1, 4].contains(&at) {
            continue;
        }

        let error = approve(&graph, &[]).expect_err("nothing approves the call");
        let CompositionError::ShellApprovalUnavailable { command, failure: ShellApprovalFailure::NoHandler, .. } = &error else {
            panic!("{files:?}: {error:?}");
        };
        assert_eq!(command, "echo hi", "{files:?}");
        let approved = approve(&graph, &["exact echo hi"]).expect("an exact rule approves the call");
        assert!(approved.approved_commands.contains_exact("echo hi"), "{files:?}");
    }
}

/// A sequence calling `p.md` twice, `with: {x: one}` then `with: {x: two}`;
/// the document's own `x` is `base`.
fn two_calls() -> (TempDir, PreflightGraph) {
    let dir = written(&[
        ("p.md", "---\nx: base\nsuccess:\n  - \"shell('echo ' + x)\"\n---\nBody.\n".to_string()),
        (
            "seq.yaml",
            "kind: sequence\nsequence:\n  - {name: a, prompt: ./p.md, with: {x: one}}\n  - {name: b, prompt: ./p.md, with: {x: two}}\n"
                .to_string(),
        ),
    ]);
    let graph = graph(dir.path(), "seq.yaml").unwrap();
    (dir, graph)
}

/// The stamps graph approval recorded for each prompt occurrence, in order.
fn stamps(graph: &PreflightGraph) -> Vec<Option<Vec<(String, String)>>> {
    graph.prompt_references.iter().map(|reference| graph.call_stamps_for(&reference.path, reference.position, &reference.with)).collect()
}

#[test]
fn lifecycle_call_form_each_prompt_occurrence_keeps_its_own_shell_call_stamp() {
    let (_dir, graph) = two_calls();
    assert_eq!(stamps(&graph), [None, None], "nothing is stamped before approval");

    let approved = approve(&graph, &["exact echo one", "exact echo two"]).expect("both occurrences are approved");

    assert!(approved.approved_commands.contains_exact("echo one") && approved.approved_commands.contains_exact("echo two"));
    let stamp = |bytes: &str| Some(vec![(bytes.to_string(), "success[0]".to_string())]);
    assert_eq!(stamps(&graph), [stamp("echo one"), stamp("echo two")]);
}

#[test]
fn lifecycle_call_form_a_prompt_task_prepares_its_approved_call_bytes() {
    let (dir, graph) = two_calls();
    approve(&graph, &["exact echo one", "exact echo two"]).unwrap();
    let reference = &graph.prompt_references[0];
    let approved = graph.call_stamps_for(&reference.path, reference.position, &reference.with);
    // The state the task meets when it prepares differs from approval's.
    fs::write(dir.path().join("p.md"), "---\nx: changed\nsuccess:\n  - \"shell('echo ' + x)\"\n---\nBody.\n").unwrap();
    let source = crate::composition::resolve_fixture_source(&dir.path().join("p.md").display().to_string()).unwrap();
    let prepare = |stamps: Option<Vec<(String, String)>>| {
        let mut options = crate::composition::PrepareOptions::new(crate::test_support::context_for(&source.resolved_path));
        options.shell_call_stamps = stamps;
        crate::composition::prepare_direct(&source, options)
    };

    let prepared = prepare(approved).expect("the stamped call prepares");
    let mut commands = Vec::new();
    crate::composition::lifecycle_actions::for_each_action(
        prepared.lifecycle.stack(crate::composition::LifecycleSignal::Success),
        &mut |action| {
            if let crate::composition::lifecycle_actions::LifecycleActionKind::Shell(shell) = &action.kind {
                commands.push(shell.command.clone());
            }
        },
    );
    assert_eq!(commands, [darkmatter::markdown::compose::expression::Expr::StringLiteral("echo one".into())]);

    let error = prepare(Some(Vec::new())).expect_err("a call approval never saw");
    let CompositionError::LifecycleShellResolution { property, message, .. } = &error else { panic!("{error:?}") };
    assert_eq!(property, "success[0]");
    assert_eq!(message, "the `shell` call was not approved at sequence preflight");
}
