//! A prompt task carries the `shell` call bytes graph approval resolved for
//! its own occurrence into the document's preparation.

use super::*;
use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest};

#[test]
fn lifecycle_call_form_each_prompt_task_requests_its_own_shell_call_stamps() {
    let dir = TempDir::new().unwrap();
    write_source(dir.path(), "p.md", &[("x", json!("base")), ("success", json!(["shell('echo ' + x)"]))], "Body.\n");
    let source = write_sequence_fixture(dir.path(), "seq.yaml", &[(
        "sequence",
        json!([
            { "name": "a", "prompt": "p.md", "with": { "x": "one" } },
            { "name": "b", "prompt": "p.md", "with": { "x": "two" } },
        ]),
    )]);
    let fixture = Fixture::build(dir, &source).unwrap();
    let policy = TempDir::new().unwrap();
    let options = crate::harness::shell::ShellApprovalOptions {
        permissions: crate::harness::shell::test_support::user_permissions(policy.path(), &["exact echo one", "exact echo two"]),
        ..Default::default()
    };
    crate::composition::preflight::resolve_graph_shell_approvals(&fixture.graph, &options, &|reference| {
        let options = ComposeOptions::new()
            .with_source_file(&reference.path)
            .with_deferred_schema_verdict(true)
            .with_deferred_shell_roots(reference.deferred_shell_roots())
            .with_data_overrides(Value::Object(reference.with.clone()));
        Ok(ComposeRequest::with_context(options, crate::test_support::context_for(&reference.path)).unwrap())
    }, None)
    .expect("both occurrences are approved");
    let recorder = Recorder::default();
    let shell = FakeTaskShell::default();
    let prompt = FakePrompt::succeeding("done");
    let mut wiring = Wiring::new(&recorder, &shell);
    wiring.prompt = &prompt;

    for index in 0..2 {
        let outcome = fixture.execute_step(index, &wiring);
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
    }

    let stamps: Vec<_> = prompt.requests.lock().unwrap().iter().map(|request| request.shell_call_stamps.clone()).collect();
    let stamp = |bytes: &str| Some(vec![(bytes.to_string(), "success[0]".to_string())]);
    assert_eq!(stamps, [stamp("echo one"), stamp("echo two")]);
}
