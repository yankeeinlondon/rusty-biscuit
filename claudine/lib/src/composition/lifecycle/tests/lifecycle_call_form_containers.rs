//! A sequence's or group's own events admit the call form exactly as a
//! document's do, inline in the sequence file and in a referenced container
//! file: the registered whole-YAML schema and the container parse accept a
//! call at an event root, a list item, a branch item, and a loop's `gate`;
//! a malformed call is refused where its file writes it; a whole branch
//! value stays refused. (A `side_effect:` task's call is refused when the
//! task runs: `sequence::task` tests.)

use crate::composition::CompositionError;
use crate::composition::sequence::preflight::build_preflight_graph;
use crate::composition::sequence::preflight::runtime_fixture::load_sequence_fixture;
use crate::composition::sequence::resolve_sequence_plan;

const OK: (&str, &str) = ("ok.md", "ok\n");
const CHILDREN: &str = "[{name: leg, prompt: ./ok.md}]";

/// Builds the preflight graph of `files` (root first) as a run does.
fn graph(files: &[(&str, String)]) -> Result<(), CompositionError> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(OK.0), OK.1).unwrap();
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    let source = load_sequence_fixture(&dir.path().join(files[0].0).display().to_string())?;
    let resolution = crate::test_support::context_for(&source.resolved_path);
    let plan = resolve_sequence_plan(&source, &resolution)?.expect("a sequence");
    build_preflight_graph(&plan, &source, &resolution).map(|_| ())
}

/// Fixture files, the file a finding names, and the property prefix there.
type Placement = (Vec<(&'static str, String)>, &'static str, &'static str);

/// The container shapes `events` (one YAML line) is written in: a group
/// inline in the sequence file, under `sequence[0].group.`, and a referenced
/// group file, at its root.
fn placements(events: &str) -> [Placement; 2] {
    let root = |task: &str| ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: one\n    {task}\n"));
    [
        (vec![root(&format!("group:\n      tasks: {CHILDREN}\n      {events}"))], "seq.yaml", "sequence[0].group."),
        (vec![root("group: ./g.yaml"), ("g.yaml", format!("kind: group\ntasks: {CHILDREN}\n{events}\n"))], "g.yaml", ""),
    ]
}

#[test]
fn lifecycle_call_form_container_roots_items_branches_and_gates_are_admitted() {
    for events in [
        "failure: info('failed')",
        "finalize: [\"info('done')\", stop]",
        "success: [{when: \"true\", then: [\"info('ok')\"]}]",
        "initialize: set_frontmatter('./ok.md', 'seen', true)",
        "cancelled: info('cancelled')",
        "loop: {max: 1, until: \"true\", gate: \"info('again')\"}",
    ] {
        for (files, ..) in placements(events) {
            graph(&files).unwrap_or_else(|error| panic!("`{events}` in {files:?}: {error:?}"));
        }
    }
}

#[test]
fn lifecycle_call_form_container_malformed_call_is_refused_where_it_is_written() {
    for (events, property) in [
        ("failure: \"info('failed'\"", "failure"),
        ("finalize: [\"info('a')\", \"info(\"]", "finalize[1]"),
        ("loop: {max: 1, until: \"true\", gate: \"info(\"}", "loop.gate"),
        ("success: [{when: \"true\", then: [\"info(\"]}]", "success[0].then[0]"),
    ] {
        for (files, file, owner) in placements(events) {
            let error = graph(&files).expect_err(events);
            let CompositionError::LifecycleCall(failure) = error.presented() else {
                panic!("`{events}` in {file}: {error:?}");
            };
            assert_eq!(failure.source_path.file_name().unwrap(), file, "`{events}`");
            assert_eq!(failure.property, format!("{owner}{property}"), "`{events}` in {file}");
        }
    }
}

#[test]
fn lifecycle_call_form_container_whole_branch_call_is_refused() {
    for (files, file, _) in placements("success: [{when: \"true\", then: \"info('ok')\"}]") {
        let error = graph(&files).expect_err(file);
        assert!(format!("{error:?}").contains("then"), "{file}: {error:?}");
    }
}

/// A call the passive check proves wrong is refused through preparation, at
/// an event root, a list item, and a loop's `gate`, named as the container's
/// file writes it.
#[test]
fn lifecycle_call_form_container_call_the_check_refuses_is_rejected_end_to_end() {
    for (events, property) in [
        ("failure: warn(keys(true))", "failure"),
        ("failure: [\"warn(keys(true))\"]", "failure[0]"),
        ("loop: {max: 1, until: \"true\", gate: \"warn(keys(true))\"}", "loop.gate"),
    ] {
        for (files, file, owner) in placements(events) {
            let error = graph(&files).expect_err(events);
            let CompositionError::LifecycleCallRejected { source_path, property: at, .. } = error.presented() else {
                panic!("`{events}` in {file}: {error:?}");
            };
            assert_eq!(source_path.file_name().unwrap(), file, "`{events}`");
            assert_eq!(at, &format!("{owner}{property}"), "`{events}` in {file}");
        }
    }
}
