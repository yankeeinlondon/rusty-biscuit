//! A lifecycle `set` written as a call writes the same keys as its mapping,
//! so passive provider prediction moves a hint that reads one to the
//! launch exactly as it does for the mapping. Only a parsed action counts
//! as a write: a data property that is merely named `set` is no evidence.

use serde_json::{Value, json};
use tempfile::TempDir;

use super::super::{HintState, LaunchDecision, ProviderPrediction};
use super::super::super::{PreflightAction, PreflightGraph};
use super::{build, prediction, sequence, static_agent, write};

fn written(state: &HintState) -> bool {
    matches!(state, HintState::DecidedAtLaunch { reason: LaunchDecision::RuntimeWritten, .. })
}

/// The first leg of the group at step `step`.
fn leg(graph: &PreflightGraph, step: usize) -> &ProviderPrediction {
    let PreflightAction::Group(group) = &graph.steps[step].task.as_ref().unwrap().action else { panic!("a group") };
    group.tasks[0].provider.as_ref().expect("a prompt leg predicts")
}

/// Each placement writes `key` with `stack`, a YAML flow list holding one
/// `set` action, and reads back the prediction the write must move.
#[test]
fn lifecycle_call_form_a_set_call_invalidates_a_prediction_like_its_mapping() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    write(dir.path(), "claude.md", "---\nagent: claude\n---\n\nClaude.\n");
    for (form, chosen, agent) in [
        ("mapping", r#"[{"set": {"chosen": "opencode"}}]"#, r#"[{"set": {"agent": "codex"}}]"#),
        ("call", r#"["set('chosen', 'opencode')"]"#, r#"["set('agent', 'codex')"]"#),
    ] {
        // A prompt document's `success` writes a key a later `with:` reads.
        write(dir.path(), "writes.md", &format!("---\nsuccess: {chosen}\n---\n\nWrites.\n"));
        let path = sequence(
            dir.path(),
            json!([
                { "name": "first", "prompt": "writes.md" },
                { "name": "second", "prompt": "plain.md", "with": { "agent": "{{ chosen }}" } }
            ]),
            "chosen: codex\n",
        );
        let graph = build(&path, json!({}));
        assert!(written(&prediction(&graph, 1).agent), "{form} in a prompt document: {:?}", prediction(&graph, 1));

        // The root's `initialize` writes the agent a document names.
        let path = sequence(dir.path(), json!([{ "name": "only", "prompt": "claude.md" }]), &format!("initialize: {agent}\n"));
        let graph = build(&path, json!({}));
        assert!(written(&prediction(&graph, 0).agent), "{form} in the root: {:?}", prediction(&graph, 0));

        // A group's `initialize` writes the agent its leg's document names.
        let group = json!([{ "name": "fan", "group": {
            "initialize": serde_json::from_str::<Value>(agent).unwrap(),
            "tasks": [{ "name": "leg", "prompt": "claude.md" }],
        } }]);
        let graph = build(&sequence(dir.path(), group, ""), json!({}));
        assert!(written(&leg(&graph, 0).agent), "{form} in a group: {:?}", leg(&graph, 0));

        // An inline list's `success` writes a key a later sibling reads.
        let nested = json!([
            { "name": "inner", "sequence": [{ "name": "a", "prompt": "plain.md" }],
              "success": serde_json::from_str::<Value>(chosen).unwrap() },
            { "name": "after", "prompt": "plain.md", "with": { "agent": "{{ chosen }}" } }
        ]);
        let graph = build(&sequence(dir.path(), nested, "chosen: codex\n"), json!({}));
        assert!(written(&prediction(&graph, 1).agent), "{form} in an inline list: {:?}", prediction(&graph, 1));
    }
}

/// A frontmatter value, a task's `with:`, and a group's variables may hold a
/// property named `set`: it is data, never an action, so nothing is written
/// and the hint that reads its key is predicted now.
#[test]
fn lifecycle_call_form_a_data_property_named_set_is_no_write_evidence() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    write(dir.path(), "data.md", "---\nmeta:\n  set:\n    chosen: opencode\n---\n\nData.\n");
    let path = sequence(
        dir.path(),
        json!([
            { "name": "first", "prompt": "data.md", "with": { "options": { "set": { "chosen": "gemini" } } } },
            { "name": "second", "prompt": "plain.md", "with": { "agent": "{{ chosen }}" } }
        ]),
        "chosen: codex\nconfig:\n  set:\n    chosen: claude\n",
    );
    let graph = build(&path, json!({}));
    assert_eq!(static_agent(&prediction(&graph, 1).agent).0, &json!("codex"), "{:?}", prediction(&graph, 1));

    let group = json!([{ "name": "fan", "group": {
        "variables": { "set": { "chosen": "gemini" } },
        "tasks": [{ "name": "leg", "prompt": "plain.md", "with": { "agent": "{{ chosen }}", "set": { "chosen": "claude" } } }],
    } }]);
    let graph = build(&sequence(dir.path(), group, "chosen: codex\n"), json!({}));
    assert_eq!(static_agent(&leg(&graph, 0).agent).0, &json!("codex"), "{:?}", leg(&graph, 0));
}
