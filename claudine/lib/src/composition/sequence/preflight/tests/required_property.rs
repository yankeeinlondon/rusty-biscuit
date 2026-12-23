//! The completion findings attached to each checked prompt occurrence, and
//! the sequence-wide barrier that reads them ([`SequenceCheck::completion_refusal`]).

use std::fs;

use darkmatter::findings::Severity;
use darkmatter::lifecycle::prompt_completion::RequiredPropertyCertainty;
use tempfile::TempDir;

use super::check_tree_tests::check;
use super::*;

/// A prompt requiring `summary` (not `eager`) that supplies nothing itself.
const NEEDS: &str = "---\n$schema:\n    summary: string(required)\n---\nSummary.\n";
/// A prompt whose `start` writes `summary`.
const WRITER: &str = "---\nstart:\n    - set: {summary: written}\n---\nWrite.\n";

fn check_files(files: &[(&str, &str)]) -> SequenceCheck {
    let dir = TempDir::new().unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    let (root, _) = files.iter().find(|(name, _)| matches!(*name, "seq.md" | "seq.yaml")).unwrap();
    check(dir.path(), root)
}

/// [`check_files`] as a dry run walks them: the root's `initialize` has not
/// run yet.
fn check_files_before_root_initialize(files: &[(&str, &str)]) -> SequenceCheck {
    let dir = TempDir::new().unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    let (root, _) = files.iter().find(|(name, _)| matches!(*name, "seq.md" | "seq.yaml")).unwrap();
    super::check_tree_tests::check_before_root_initialize(dir.path(), root)
}

fn sequence(tasks: &str) -> String {
    format!("kind: sequence\nagent: goose\nsequence:\n{tasks}")
}

/// The completion of the task at `identity`.
fn completion<'c>(check: &'c SequenceCheck, identity: &str) -> &'c CheckedCompletion {
    let task = check.tasks.iter().find(|task| task.site.identity.as_str() == identity).unwrap_or_else(|| panic!("no {identity}"));
    task.completion.as_ref().unwrap_or_else(|| panic!("{identity} has no completion: {:?}", task.failures))
}

/// `(property, severity, certainty)` of each finding.
fn graded(completion: &CheckedCompletion) -> Vec<(String, Severity, RequiredPropertyCertainty)> {
    completion.findings.iter().map(|finding| (finding.property().to_string(), finding.severity, finding.detail.certainty)).collect()
}

fn refused_property(check: &SequenceCheck) -> Option<String> {
    check.completion_refusal().map(|error| match error {
        CompositionError::RequiredProperty { finding, .. } => finding.property().to_string(),
        other => panic!("not a required-property refusal: {other:?}"),
    })
}

fn certain() -> (String, Severity, RequiredPropertyCertainty) {
    ("summary".into(), Severity::Error, RequiredPropertyCertainty::Certain)
}

#[test]
fn required_property_findings_attach_to_a_later_prompt_occurrence_and_refuse() {
    let tasks = "  - name: one\n    prompt: ./plain.md\n  - name: two\n    prompt: ./needs.md\n";
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);

    let needs = completion(&check, "tasks[1]");

    assert!(completion(&check, "tasks[0]").findings.is_empty(), "a prompt without a requirement has nothing to complete");
    assert_eq!(graded(needs), [certain()]);
    assert!(needs.decisive);
    assert!(needs.document.ends_with("needs.md"), "{:?}", needs.document);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_earlier_task_writer_leaves_only_a_possible_finding() {
    let tasks = "  - name: writer\n    prompt: ./writer.md\n  - name: reader\n    prompt: ./needs.md\n";
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("writer.md", WRITER), ("needs.md", NEEDS)]);

    let reader = completion(&check, "tasks[1]");

    assert!(reader.findings.iter().all(|finding| finding.severity == Severity::Warning), "{:?}", graded(reader));
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_late_with_value_is_pending() {
    let tasks = "  - name: one\n    prompt: ./plain.md\n  - name: two\n    prompt: ./needs.md\n    with:\n      summary: \"{{ last(seq.outputs) }}\"\n";
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);

    let needs = completion(&check, "tasks[1]");

    assert!(needs.findings.iter().all(|finding| finding.severity == Severity::Warning), "{:?}", graded(needs));
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_guarded_task_keeps_its_finding_but_is_not_decisive() {
    let tasks = "  - name: one\n    prompt: ./needs.md\n    when: \"true\"\n";
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", NEEDS)]);

    let needs = completion(&check, "tasks[0]");

    assert_eq!(graded(needs), [certain()], "the task's own admission refuses once its guard selects it");
    assert!(!needs.decisive);
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_parallel_leg_reads_the_common_pre_group_state() {
    let tasks = concat!(
        "  - name: legs\n    group:\n      tasks:\n",
        "        - name: writer\n          prompt: ./writer.md\n",
        "        - name: reader\n          prompt: ./needs.md\n",
    );
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("writer.md", WRITER), ("needs.md", NEEDS)]);

    let reader = completion(&check, "tasks[0].group.tasks[1]");

    assert_eq!(graded(reader), [certain()], "the writer leg is no earlier writer");
    assert!(reader.decisive);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_group_entry_write_and_later_tasks_see_leg_writes() {
    let tasks = concat!(
        "  - name: legs\n    group:\n      start:\n        - set: {summary: entry}\n      tasks:\n",
        "        - name: reader\n          prompt: ./needs.md\n",
        "  - name: after\n    prompt: ./needs.md\n",
    );
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", NEEDS)]);

    assert!(completion(&check, "tasks[0].group.tasks[0]").findings.iter().all(|finding| finding.severity == Severity::Warning));
    assert!(completion(&check, "tasks[1]").findings.iter().all(|finding| finding.severity == Severity::Warning));
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_enclosing_failure_handoff_is_not_decisive() {
    let root = format!("{}failure:\n    - proxy: ./fallback.md\n", sequence("  - name: one\n    prompt: ./needs.md\n"));
    let check = check_files(&[("seq.yaml", &root), ("needs.md", NEEDS), ("fallback.md", "Fallback.\n")]);

    let needs = completion(&check, "tasks[0]");

    assert_eq!(graded(needs), [certain()]);
    assert!(!needs.decisive, "the root's handoff may replace the failing run");
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_root_body_step_masks_its_own_hooks() {
    // At prompt scope `failure` would write `summary` and `resume`; the body
    // run masks it, and a container refuses `resume`.
    let masked = concat!(
        "---\nkind: sequence\nagent: goose\n$schema:\n    summary: string(required)\n",
        "sequence:\n  - name: body\n",
        "failure:\n    - set: {summary: late}\n    - resume: \"again\"\n",
        "---\nBody.\n",
    );
    let check = check_files(&[("seq.md", masked)]);

    let body = completion(&check, "tasks[0]");

    assert_eq!(graded(body), [certain()]);
    assert!(body.decisive);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_root_start_write_reaches_a_body_step() {
    let carried = concat!(
        "---\nkind: sequence\nagent: goose\n$schema:\n    summary: string(required)\n",
        "sequence:\n  - name: body\n",
        "start:\n    - set: {summary: entry}\n",
        "---\nBody.\n",
    );
    let check = check_files(&[("seq.md", carried)]);

    let body = completion(&check, "tasks[0]");

    assert!(body.findings.iter().all(|finding| finding.severity == Severity::Warning), "{:?}", graded(body));
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_inline_prompt_is_never_refused() {
    let inline = "---\n$schema:\n    summary: string(required)\nprompt: \"Review the page.\"\n---\nPage.\n";
    let check = check_files(&[("seq.yaml", &sequence("  - name: one\n    prompt: ./inline.md\n")), ("inline.md", inline)]);

    let task = completion(&check, "tasks[0]");

    assert_eq!(
        graded(task),
        [("summary".to_string(), Severity::Warning, RequiredPropertyCertainty::Certain)],
        "inline completion reads the agent's edits"
    );
    assert_eq!(refused_property(&check), None);
}

/// A union prompt whose `mode: a` arm demands `summary`; `extra` follows.
fn union_prompt(extra: &str) -> String {
    format!(
        "---\n$schema:\n    - mode: literal(a)\n      summary: string(required)\n    - mode: literal(b)\n      note: string\nmode: a\n{extra}---\nSummary.\n"
    )
}

#[test]
fn required_property_start_write_to_a_discriminant_keeps_its_arm() {
    let tasks = "  - name: read\n    prompt: ./needs.md\n";
    let written = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", &union_prompt("start:\n    - set: {mode: b}\n"))]);
    let unwritten = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", &union_prompt(""))]);

    let admitted = completion(&written, "tasks[0]");
    assert!(admitted.findings.is_empty(), "arm b stays viable: {:?}", graded(admitted));
    assert_eq!(refused_property(&written), None);

    assert_eq!(graded(completion(&unwritten, "tasks[0]")), [certain()], "control: arm a alone applies");
    assert_eq!(refused_property(&unwritten).as_deref(), Some("summary"));
}

/// A `shell:` task that may rewrite `needs.md`: its writes are undeclared.
const PUBLISH: &str = "    shell: \"publish ./needs.md\"\n";

/// The completion of the task named `name`.
fn named<'c>(check: &'c SequenceCheck, name: &str) -> &'c CheckedCompletion {
    let task = check.tasks.iter().find(|task| task.site.name == name).unwrap_or_else(|| panic!("no {name}"));
    task.completion.as_ref().unwrap_or_else(|| panic!("{name} has no completion: {:?}", task.failures))
}

/// The reader's requirement stays a finding, but an earlier writer the walk
/// cannot list may supply it: only possible, and left to the reader's turn.
fn assert_left_to_its_turn(check: &SequenceCheck, reader: &CheckedCompletion) {
    assert_eq!(
        graded(reader),
        [("summary".to_string(), Severity::Warning, RequiredPropertyCertainty::Possible)],
        "an unknown earlier writer leaves it possible"
    );
    assert!(!reader.decisive);
    assert_eq!(refused_property(check), None);
}

#[test]
fn required_property_shell_task_before_the_reader_is_an_unknown_writer() {
    let tasks = format!("  - name: publish\n{PUBLISH}  - name: read\n    prompt: ./needs.md\n");
    let check = check_files(&[("seq.yaml", &sequence(&tasks)), ("needs.md", NEEDS)]);

    assert_left_to_its_turn(&check, named(&check, "read"));
}

#[test]
fn required_property_shell_task_in_a_referenced_sequence_is_an_unknown_writer() {
    let inner = format!("kind: sequence\nsequence:\n  - name: publish\n{PUBLISH}  - name: read\n    prompt: ./needs.md\n");
    let check = check_files(&[
        ("seq.yaml", &sequence("  - name: inner\n    sequence: ./inner.yaml\n")),
        ("inner.yaml", &inner),
        ("needs.md", NEEDS),
    ]);

    assert_left_to_its_turn(&check, named(&check, "read"));
}

#[test]
fn required_property_shell_leg_before_the_reader_in_a_serial_group_is_an_unknown_writer() {
    let tasks = concat!(
        "  - name: legs\n    group:\n      max_parallel: 1\n      tasks:\n",
        "        - name: publish\n          shell: \"publish ./needs.md\"\n",
        "        - name: read\n          prompt: ./needs.md\n",
    );
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", NEEDS)]);

    assert_left_to_its_turn(&check, named(&check, "read"));
}

#[test]
fn required_property_parallel_shell_leg_does_not_reach_a_sibling_leg() {
    let tasks = concat!(
        "  - name: legs\n    group:\n      tasks:\n",
        "        - name: publish\n          shell: \"publish ./needs.md\"\n",
        "        - name: read\n          prompt: ./needs.md\n",
    );
    let check = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", NEEDS)]);

    let reader = named(&check, "read");

    assert_eq!(graded(reader), [certain()], "a parallel leg starts from the common pre-group state");
    assert!(reader.decisive);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_root_start_command_is_an_unknown_writer() {
    let root = format!("{}start:\n    - shell: \"publish ./needs.md\"\n", sequence("  - name: read\n    prompt: ./needs.md\n"));
    let check = check_files(&[("seq.yaml", &root), ("needs.md", NEEDS)]);

    assert_left_to_its_turn(&check, named(&check, "read"));
}

#[test]
fn required_property_container_entry_and_completion_commands_are_unknown_writers() {
    let entry = concat!(
        "  - name: legs\n    group:\n      start:\n        - edit: ./needs.md\n      tasks:\n",
        "        - name: read\n          prompt: ./needs.md\n",
    );
    let entered = check_files(&[("seq.yaml", &sequence(entry)), ("needs.md", NEEDS)]);
    assert_left_to_its_turn(&entered, named(&entered, "read"));

    let completed = concat!(
        "  - name: inner\n    sequence:\n      - name: one\n        prompt: ./plain.md\n",
        "    finalize:\n      - shell: \"publish ./needs.md\"\n",
        "  - name: read\n    prompt: ./needs.md\n",
    );
    let after = check_files(&[("seq.yaml", &sequence(completed)), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);
    assert_left_to_its_turn(&after, named(&after, "read"));
}

#[test]
fn required_property_earlier_prompt_events_with_a_command_are_an_unknown_writer() {
    let tasks = "  - name: write\n    prompt: ./writer.md\n  - name: read\n    prompt: ./needs.md\n";
    for events in ["success:\n    - shell: \"publish ./needs.md\"\n", "finalize:\n    - prep: ./plain.md\n"] {
        let writer = format!("---\n{events}---\nWrite.\n");
        let check = check_files(&[("seq.yaml", &sequence(tasks)), ("writer.md", &writer), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);

        assert_left_to_its_turn(&check, named(&check, "read"));
    }
}

#[test]
fn required_property_root_initialize_rewrite_of_unknown_keys_is_an_unknown_writer() {
    let root = format!(
        "{}initialize:\n    - set_frontmatter: [\"./seq.yaml\", \"{{{{ key }}}}\", \"x\"]\n",
        sequence("  - name: read\n    prompt: ./needs.md\n"),
    );
    let check = check_files(&[("seq.yaml", &root), ("needs.md", NEEDS)]);

    assert_left_to_its_turn(&check, named(&check, "read"));
}

/// A Markdown sequence root whose rows each compose `body`, requiring
/// `summary`.
fn body_rows(body: &str) -> String {
    format!(
        "---\nkind: sequence\nagent: goose\n$schema:\n    summary: string(required)\nsequence:\n  - name: one\n  - name: two\n---\n{body}\n"
    )
}

#[test]
fn required_property_body_step_composing_a_command_is_an_unknown_writer() {
    let commanded = check_files(&[("seq.md", &body_rows("Body $(publish ./seq.md)."))]);
    // The first row reads the root before its own command runs.
    assert_eq!(graded(named(&commanded, "one")), [certain()]);
    let second = named(&commanded, "two");
    assert_eq!(graded(second), [("summary".to_string(), Severity::Warning, RequiredPropertyCertainty::Possible)]);
    assert!(!second.decisive, "the first row's command may rewrite the root the second rereads");

    let plain = check_files(&[("seq.md", &body_rows("Body."))]);
    assert_eq!(graded(named(&plain, "two")), [certain()], "control: a plain body writes nothing");
    assert!(named(&plain, "two").decisive);
}

#[test]
fn required_property_nested_body_step_composing_a_command_is_an_unknown_writer() {
    let child = |body: &str| format!("---\nkind: sequence\nsequence:\n  - name: body\n---\n{body}\n");
    let tasks = "  - name: inner\n    sequence: ./child.md\n  - name: read\n    prompt: ./needs.md\n";
    let commanded = check_files(&[("seq.yaml", &sequence(tasks)), ("child.md", &child("Body $(publish ./needs.md).")), ("needs.md", NEEDS)]);
    assert_left_to_its_turn(&commanded, named(&commanded, "read"));

    let plain = check_files(&[("seq.yaml", &sequence(tasks)), ("child.md", &child("Body.")), ("needs.md", NEEDS)]);
    assert_eq!(graded(named(&plain, "read")), [certain()], "control: a plain body writes nothing");
}

/// A prompt whose own frontmatter writes `summary: null`.
const PLACEHOLDER: &str = "---\n$schema:\n    summary: string(required)\nsummary: null\n---\nSummary.\n";

#[test]
fn required_property_document_null_is_a_placeholder_but_a_with_null_is_the_callers() {
    let own = check_files(&[("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")), ("needs.md", PLACEHOLDER)]);
    assert_eq!(graded(completion(&own, "tasks[0]")), [certain()], "control: the document's null stands for a later value");

    let tasks = "  - name: one\n    prompt: ./needs.md\n    with:\n      summary: null\n";
    let supplied = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", PLACEHOLDER)]);
    let needs = completion(&supplied, "tasks[0]");
    assert!(needs.findings.is_empty(), "the caller's null is the launch verdict's to judge: {:?}", graded(needs));
    assert_eq!(refused_property(&supplied), None);
}

#[test]
fn required_property_root_body_setter_null_is_the_callers() {
    let root = "---\nkind: sequence\nagent: goose\n$schema:\n    summary: string(required)\nsummary: null\nsequence:\n  - name: body\n---\nBody.\n";
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("seq.md"), root).unwrap();
    let path = dir.path().join("seq.md");
    let check_with = |setters: Option<serde_json::Value>| {
        let source = super::runtime_fixture::load_sequence_fixture(&path.display().to_string()).unwrap();
        let invocation = crate::invocation_context::InvocationContext::capture_at(&crate::test_support::snapshot(), dir.path()).unwrap();
        let source_context = invocation.derive_composition_source(&source).unwrap();
        let compose_context = invocation.capture_launch_context(
            &darkmatter::markdown::compose::ContextRequirements::for_document(&source.markdown),
        );
        let mut layers = crate::composition::CallerInputLayers::new(crate::test_support::context());
        layers.set_overrides = setters;
        check_sequence_tree(SequenceCheckRequest {
            source: &source,
            compose_context,
            invocation: &invocation,
            source_context: &source_context,
            caller_layers: Some(&layers),
            launch_dir: Some(dir.path()),
            session: None,
            completion: crate::composition::CompletionCheck::Findings,
            root_initialize_ran: true,
        })
    };

    let own = check_with(None);
    assert_eq!(graded(completion(&own, "tasks[0]")), [certain()], "control: the root's own null stands for a later value");

    let supplied = check_with(Some(serde_json::json!({ "summary": null })));
    let body = completion(&supplied, "tasks[0]");
    assert!(body.findings.is_empty(), "the setter's null is the launch verdict's to judge: {:?}", graded(body));
}

/// A Markdown document requiring `summary` whose `rows` are one body row,
/// with `events` in its frontmatter.
fn rows_owner(events: &str) -> String {
    format!("---\n$schema:\n    summary: string(required)\n{events}rows:\n  - name: inner\n---\nChild.\n")
}

/// A plain prompt, then a nested sequence that reaches `child.md`.
fn nested_after_plain(reference: &str) -> String {
    sequence(&format!("  - name: first\n    prompt: ./plain.md\n  - name: nested\n    sequence: '{reference}'\n"))
}

#[test]
fn required_property_selected_nested_body_is_decisive() {
    let check = check_files(&[("seq.yaml", &nested_after_plain("./child.md -> rows")), ("plain.md", "Plain.\n"), ("child.md", &rows_owner(""))]);

    let body = named(&check, "inner");

    assert_eq!(graded(body), [certain()]);
    assert!(body.document.ends_with("child.md"), "{:?}", body.document);
    assert!(body.decisive, "nothing before the nested body can supply `summary`");
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_selected_rows_ignore_their_files_events() {
    // Rows selected out of a file are data: its events never run, and its
    // body is still the document the rows compose, with those events masked.
    let child = rows_owner("start:\n    - set: {summary: entry}\nfailure:\n    - retry: 1\n");
    let check = check_files(&[("seq.yaml", &nested_after_plain("./child.md -> rows")), ("plain.md", "Plain.\n"), ("child.md", &child)]);

    assert_eq!(graded(named(&check, "inner")), [certain()]);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

/// A plain prompt, then an inline container carrying `events` around the
/// selected body rows of `child.md`.
fn enclosed_selection(events: &str) -> String {
    sequence(&format!(concat!(
        "  - name: first\n    prompt: ./plain.md\n",
        "  - name: outer\n    sequence:\n      - name: nested\n        sequence: './child.md -> rows'\n{}",
    ), events))
}

#[test]
fn required_property_nested_body_enclosing_entry_write_leaves_it_possible() {
    let files = |root: &str| check_files(&[("seq.yaml", root), ("plain.md", "Plain.\n"), ("child.md", &rows_owner(""))]);
    let written = files(&enclosed_selection("    start:\n      - set: {summary: entry}\n"));
    let body = named(&written, "inner");
    assert!(body.findings.iter().all(|finding| finding.severity == Severity::Warning), "{:?}", graded(body));
    assert_eq!(refused_property(&written), None);

    let plain = files(&enclosed_selection(""));
    assert_eq!(graded(named(&plain, "inner")), [certain()], "control: a container that writes nothing");
    assert!(named(&plain, "inner").decisive);
    assert_eq!(refused_property(&plain).as_deref(), Some("summary"));
}

#[test]
fn required_property_nested_body_enclosing_control_averts_it() {
    let check = check_files(&[
        ("seq.yaml", &enclosed_selection("    failure:\n      - retry: 1\n")),
        ("plain.md", "Plain.\n"),
        ("child.md", &rows_owner("")),
    ]);

    let body = named(&check, "inner");

    assert_eq!(graded(body), [certain()], "the body's own admission still refuses at its turn");
    assert!(!body.decisive, "the container's retry may run the body again");
    assert_eq!(refused_property(&check), None);
}

/// A plain prompt, then the prompt requiring `summary`.
const PLAIN_THEN_NEEDS: &str = "  - name: first\n    prompt: ./plain.md\n  - name: second\n    prompt: ./needs.md\n";

#[test]
fn required_property_root_reference_rows_are_decisive_like_inline_rows() {
    let inline = check_files(&[("seq.yaml", &sequence(PLAIN_THEN_NEEDS)), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);
    let referenced_document = check_files(&[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: ./rows.yaml\n"),
        ("rows.yaml", &format!("kind: sequence\nsequence:\n{PLAIN_THEN_NEEDS}")),
        ("plain.md", "Plain.\n"),
        ("needs.md", NEEDS),
    ]);
    let selected_rows = check_files(&[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: ./rows.yaml -> sequence\n"),
        ("rows.yaml", &format!("sequence:\n{PLAIN_THEN_NEEDS}")),
        ("plain.md", "Plain.\n"),
        ("needs.md", NEEDS),
    ]);

    for (form, check) in [("inline", &inline), ("whole document", &referenced_document), ("selection", &selected_rows)] {
        let second = named(check, "second");
        assert_eq!(graded(second), [certain()], "{form}");
        assert!(second.decisive, "{form}");
        assert_eq!(refused_property(check).as_deref(), Some("summary"), "{form}");
    }
}

#[test]
fn required_property_root_reference_owner_events_are_counted() {
    // A whole referenced document's `start` write and `failure` control are
    // weighed like a container's; the same file read as a selection is data.
    for (events, expect_refusal) in [("start:\n    - set: {summary: entry}\n", false), ("failure:\n    - retry: 1\n", false), ("", true)] {
        let owner = format!("---\n{events}sequence:\n{PLAIN_THEN_NEEDS}---\nOwner.\n");
        let check = check_files(&[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence: ./owner.md\n"),
            ("owner.md", &owner),
            ("plain.md", "Plain.\n"),
            ("needs.md", NEEDS),
        ]);
        assert_eq!(refused_property(&check).is_some(), expect_refusal, "{events:?}: {:?}", graded(named(&check, "second")));

        let selected = check_files(&[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence: ./owner.md -> sequence\n"),
            ("owner.md", &owner),
            ("plain.md", "Plain.\n"),
            ("needs.md", NEEDS),
        ]);
        assert_eq!(refused_property(&selected).as_deref(), Some("summary"), "{events:?}: selected rows run no event");
    }
}

#[test]
fn required_property_nested_inline_and_referenced_lists_agree() {
    let inline = sequence(&format!(
        "  - name: nested\n    sequence:\n{}",
        PLAIN_THEN_NEEDS.lines().map(|line| format!("    {line}\n")).collect::<String>(),
    ));
    let referenced = sequence("  - name: nested\n    sequence: ./rows.yaml\n");
    let rows = format!("kind: sequence\nsequence:\n{PLAIN_THEN_NEEDS}");
    let inline = check_files(&[("seq.yaml", &inline), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);
    let referenced = check_files(&[("seq.yaml", &referenced), ("rows.yaml", &rows), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);

    for check in [&inline, &referenced] {
        assert_eq!(graded(named(check, "second")), [certain()]);
        assert!(named(check, "second").decisive);
        assert_eq!(refused_property(check).as_deref(), Some("summary"));
    }
}

/// A nested sequence after a plain prompt whose entry stack is `start`
/// (authored list items), running one plain prompt.
fn entry_handoff(start: &str) -> String {
    sequence(&format!(
        "  - name: one\n    prompt: ./plain.md\n  - name: inner\n    sequence:\n      - name: two\n        prompt: ./plain.md\n    start:\n{start}",
    ))
}

/// The handoffs judged at the task named `name`.
fn handoffs<'c>(check: &'c SequenceCheck, name: &str) -> &'c [CheckedCompletion] {
    &check.tasks.iter().find(|task| task.site.name == name).unwrap_or_else(|| panic!("no {name}")).handoffs
}

fn handoff_check(start: &str) -> SequenceCheck {
    check_files(&[("seq.yaml", &entry_handoff(start)), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)])
}

#[test]
fn required_property_container_entry_prep_target_is_refused_before_any_task() {
    let check = handoff_check("      - prep: ./needs.md\n");

    let [target] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };

    assert_eq!(graded(target), [certain()]);
    assert!(target.decisive);
    assert!(target.document.ends_with("needs.md"), "{:?}", target.document);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_container_entry_proxy_target_is_refused_before_any_task() {
    let check = handoff_check("      - proxy: ./needs.md\n");

    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_handoff_target_the_call_or_its_caller_supplies_is_clean() {
    let with = handoff_check("      - prep:\n          target: ./needs.md\n          with: {summary: given}\n");
    let caller = check_files(&[
        ("seq.yaml", &entry_handoff("      - prep: ./needs.md\n").replace("agent: goose\n", "agent: goose\nsummary: inherited\n")),
        ("plain.md", "Plain.\n"),
        ("needs.md", NEEDS),
    ]);

    for check in [&with, &caller] {
        let [target] = handoffs(check, "inner") else { panic!("{:?}", handoffs(check, "inner")) };
        assert!(target.findings.iter().all(|finding| finding.severity == Severity::Warning), "{:?}", graded(target));
        assert_eq!(refused_property(check), None);
    }
}

#[test]
fn required_property_guarded_or_tolerated_handoff_is_not_followed() {
    for start in [
        "      - when: \"seq.index > 0\"\n        then:\n          - prep: ./needs.md\n",
        "      - prep:\n          target: ./needs.md\n          no_error: true\n",
        "      - prep: \"./{{ 'needs' }}.md\"\n",
    ] {
        let check = handoff_check(start);

        assert!(handoffs(&check, "inner").is_empty(), "{start}");
        assert_eq!(refused_property(&check), None, "{start}");
    }
}

#[test]
fn required_property_handoff_with_a_recovering_caller_is_not_decisive() {
    let check = check_files(&[
        ("seq.yaml", &format!("{}    failure:\n      - retry: 1\n", entry_handoff("      - prep: ./needs.md\n"))),
        ("plain.md", "Plain.\n"),
        ("needs.md", NEEDS),
    ]);

    let [target] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };

    assert_eq!(graded(target), [certain()]);
    assert!(!target.decisive, "the container's `failure` may retry past the call");
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_prompt_start_and_root_start_prep_targets_are_refused() {
    let prompt = check_files(&[
        ("seq.yaml", &sequence("  - name: one\n    prompt: ./plain.md\n  - name: two\n    prompt: ./caller.md\n")),
        ("plain.md", "Plain.\n"),
        ("caller.md", "---\nstart:\n    - prep: ./needs.md\n---\nCaller.\n"),
        ("needs.md", NEEDS),
    ]);
    let root = check_files(&[
        ("seq.yaml", &format!("{}start:\n    - prep: ./needs.md\n", sequence("  - name: one\n    prompt: ./plain.md\n"))),
        ("plain.md", "Plain.\n"),
        ("needs.md", NEEDS),
    ]);

    let [target] = handoffs(&prompt, "two") else { panic!("{:?}", handoffs(&prompt, "two")) };
    assert!(target.decisive);
    assert_eq!(refused_property(&prompt).as_deref(), Some("summary"));
    let [target] = root.root_handoffs.as_slice() else { panic!("{:?}", root.root_handoffs) };
    assert!(target.decisive);
    assert_eq!(refused_property(&root).as_deref(), Some("summary"));
}

/// A sequence whose container `start` preps `link.md`, which itself calls on
/// from its own `start` as `link_start` writes.
fn chain_check(link_start: &str, extra: &[(&str, &str)]) -> SequenceCheck {
    let link = format!("---\nstart:\n{link_start}---\nLink.\n");
    let mut files = vec![
        ("seq.yaml", entry_handoff("      - prep: ./link.md\n")),
        ("plain.md", "Plain.\n".to_string()),
        ("link.md", link),
        ("needs.md", NEEDS.to_string()),
    ];
    files.extend(extra.iter().map(|(name, text)| (*name, (*text).to_string())));
    let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
    check_files(&files)
}

#[test]
fn required_property_chained_handoff_target_is_refused_before_any_task() {
    let check = chain_check("    - prep: ./needs.md\n", &[]);

    let [link, target] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };

    assert!(link.document.ends_with("link.md"), "{:?}", link.document);
    assert!(link.findings.is_empty(), "{:?}", graded(link));
    assert!(target.document.ends_with("needs.md"), "{:?}", target.document);
    assert_eq!(graded(target), [certain()]);
    assert!(target.decisive);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

#[test]
fn required_property_guarded_chain_link_is_not_followed() {
    let check = chain_check("    - when: \"fm.go == true\"\n      then:\n        - prep: ./needs.md\n", &[]);

    let [link] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };

    assert!(link.document.ends_with("link.md"), "{:?}", link.document);
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_chain_link_the_target_recovers_from_is_not_decisive() {
    let check = chain_check("    - prep: ./needs.md\nfailure:\n    - retry: 1\n", &[]);

    let [_, target] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };

    assert_eq!(graded(target), [certain()]);
    assert!(!target.decisive, "the link's own `failure` may retry past the call");
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_handoff_cycle_terminates() {
    // link → back → link: the second call of `link.md` is the run's.
    let back = "---\n$schema:\n    summary: string(required)\nstart:\n    - prep: ./link.md\n---\nBack.\n";
    let check = chain_check("    - prep: ./back.md\n", &[("back.md", back)]);

    let [link, back] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };

    assert!(link.document.ends_with("link.md"), "{:?}", link.document);
    assert!(back.document.ends_with("back.md"), "{:?}", back.document);
    assert_eq!(refused_property(&check).as_deref(), Some("summary"));
}

/// A `when: true` branch that stops its event, as list items at `indent`.
fn stopped(indent: &str) -> String {
    format!("{indent}- when: \"true\"\n{indent}  then: [stop]\n")
}

/// The same stop under a guard the walk cannot decide.
fn maybe_stopped(indent: &str) -> String {
    format!("{indent}- when: \"fm.go == true\"\n{indent}  then: [stop]\n")
}

/// A prompt requiring `summary` whose own `initialize` is `initialize`.
fn bypassing(initialize: &str) -> String {
    format!("---\n$schema:\n    summary: string(required)\ninitialize:\n{initialize}---\nSummary.\n")
}

const SKIPS: &str = "    - skip\n";
const PROXIES: &str = "    - proxy: ./plain.md\n";
const MAYBE_SKIPS: &str = "    - when: \"fm.go == true\"\n      then: [skip]\n";

#[test]
fn required_property_root_start_prep_after_a_stop_is_unreachable() {
    for (stop, followed) in [(stopped("    "), false), (maybe_stopped("    "), true)] {
        let root = format!("{}start:\n{stop}    - prep: ./needs.md\n", sequence("  - name: plain\n    prompt: ./plain.md\n"));
        let check = check_files(&[("seq.yaml", &root), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);

        assert_eq!(check.root_handoffs.len(), usize::from(followed), "{stop}");
        assert!(check.root_handoffs.iter().all(|target| !target.decisive), "{stop}");
        assert_eq!(refused_property(&check), None, "{stop}");
    }
}

#[test]
fn required_property_container_entry_prep_after_a_stop_is_unreachable() {
    for event in ["start", "initialize"] {
        let root = entry_handoff(&format!("{}      - prep: ./needs.md\n", stopped("      "))).replace("    start:\n", &format!("    {event}:\n"));
        let check = check_files(&[("seq.yaml", &root), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);

        assert!(handoffs(&check, "inner").is_empty(), "{event}");
        assert_eq!(refused_property(&check), None, "{event}");
    }
}

#[test]
fn required_property_prompt_entry_prep_after_a_stop_is_unreachable() {
    for event in ["start", "initialize"] {
        let caller = format!("---\n{event}:\n{}    - prep: ./needs.md\n---\nCaller.\n", stopped("    "));
        let check = check_files(&[
            ("seq.yaml", &sequence("  - name: two\n    prompt: ./caller.md\n")),
            ("caller.md", &caller),
            ("needs.md", NEEDS),
        ]);

        assert!(handoffs(&check, "two").is_empty(), "{event}");
        assert_eq!(refused_property(&check), None, "{event}");
    }
}

#[test]
fn required_property_chained_prep_after_a_stop_is_unreachable() {
    let check = chain_check(&format!("{}    - prep: ./needs.md\n", stopped("    ")), &[]);

    let [link] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };

    assert!(link.document.ends_with("link.md"), "{:?}", link.document);
    assert_eq!(refused_property(&check), None);
}

#[test]
fn required_property_prompt_whose_initialize_leaves_is_not_refused() {
    for initialize in [SKIPS, PROXIES] {
        let check = check_files(&[
            ("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")),
            ("needs.md", &bypassing(initialize)),
            ("plain.md", "Plain.\n"),
        ]);

        let needs = completion(&check, "tasks[0]");

        assert!(needs.findings.is_empty(), "{initialize}: {:?}", graded(needs));
        assert!(!needs.decisive, "{initialize}");
        assert_eq!(refused_property(&check), None, "{initialize}");
    }
}

#[test]
fn required_property_prompt_whose_initialize_may_leave_is_possible() {
    let check = check_files(&[("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")), ("needs.md", &bypassing(MAYBE_SKIPS))]);

    assert_left_to_its_turn(&check, completion(&check, "tasks[0]"));
}

#[test]
fn required_property_group_leg_whose_initialize_leaves_is_not_decisive() {
    let tasks = "  - name: legs\n    group:\n      tasks:\n        - name: reader\n          prompt: ./needs.md\n";
    for (initialize, empty) in [(SKIPS, true), (MAYBE_SKIPS, false)] {
        let check = check_files(&[("seq.yaml", &sequence(tasks)), ("needs.md", &bypassing(initialize))]);

        let reader = completion(&check, "tasks[0].group.tasks[0]");

        assert_eq!(reader.findings.is_empty(), empty, "{initialize}: {:?}", graded(reader));
        assert!(reader.findings.iter().all(|finding| finding.severity == Severity::Warning), "{initialize}");
        assert!(!reader.decisive, "{initialize}");
        assert_eq!(refused_property(&check), None, "{initialize}");
    }
}

#[test]
fn required_property_prompt_start_prep_after_its_own_initialize_skip_is_unreachable() {
    let caller = "---\ninitialize:\n    - skip\nstart:\n    - prep: ./needs.md\n---\nCaller.\n";
    let check = check_files(&[("seq.yaml", &sequence("  - name: two\n    prompt: ./caller.md\n")), ("caller.md", caller), ("needs.md", NEEDS)]);

    assert!(handoffs(&check, "two").is_empty(), "{:?}", handoffs(&check, "two"));
    assert_eq!(refused_property(&check), None);
}

/// Every handoff target's own `initialize` leaves before its check: none
/// has a finding, and nothing refuses.
fn assert_targets_bypassed(check: &SequenceCheck, targets: &[CheckedCompletion]) {
    assert!(!targets.is_empty());
    for target in targets {
        assert!(target.findings.is_empty(), "{:?}: {:?}", target.document, graded(target));
        assert!(!target.decisive || !target.document.ends_with("skipper.md"));
    }
    assert_eq!(refused_property(check), None);
}

#[test]
fn required_property_handoff_target_whose_initialize_leaves_is_not_refused() {
    let plain = ("plain.md", "Plain.\n");
    for initialize in [SKIPS, PROXIES] {
        let skipper = bypassing(initialize);
        // A root `start` prep and proxy.
        for call in ["prep", "proxy"] {
            let root = format!("{}start:\n    - {call}: ./skipper.md\n", sequence("  - name: one\n    prompt: ./plain.md\n"));
            let check = check_files(&[("seq.yaml", &root), plain, ("skipper.md", &skipper)]);
            assert_targets_bypassed(&check, &check.root_handoffs);
        }
        // A nested sequence's `start` prep.
        let check = check_files(&[("seq.yaml", &entry_handoff("      - prep: ./skipper.md\n")), plain, ("skipper.md", &skipper)]);
        assert_targets_bypassed(&check, handoffs(&check, "inner"));
        // A prompt task's `start` prep.
        let check = check_files(&[
            ("seq.yaml", &sequence("  - name: two\n    prompt: ./caller.md\n")),
            ("caller.md", "---\nstart:\n    - prep: ./skipper.md\n---\nCaller.\n"),
            plain,
            ("skipper.md", &skipper),
        ]);
        assert_targets_bypassed(&check, handoffs(&check, "two"));
        // The last link of a chain.
        let check = chain_check("    - prep: ./skipper.md\n", &[("skipper.md", &skipper)]);
        assert_targets_bypassed(&check, handoffs(&check, "inner"));
    }
}

/// The dry run's projection: the root's `initialize` is still pending, so
/// its `skip` (certain or guarded) may leave the run before any task.
#[test]
fn required_property_root_initialize_that_leaves_refuses_nothing() {
    for (initialize, empty) in [("initialize:\n    - skip\n", true), ("initialize:\n    - when: \"fm.go == true\"\n      then: [skip]\n", false)] {
        let root = format!("{}{initialize}start:\n    - prep: ./needs.md\n", sequence("  - name: one\n    prompt: ./needs.md\n"));
        let check = check_files_before_root_initialize(&[("seq.yaml", &root), ("needs.md", NEEDS)]);

        let needs = completion(&check, "tasks[0]");

        assert_eq!(needs.findings.is_empty(), empty, "{initialize}: {:?}", graded(needs));
        assert!(needs.findings.iter().all(|finding| finding.severity == Severity::Warning), "{initialize}");
        assert!(!needs.decisive, "{initialize}");
        assert_eq!(check.root_handoffs.is_empty(), empty, "{initialize}");
        assert_eq!(refused_property(&check), None, "{initialize}");
    }
}

/// A live barrier runs after the root's `initialize` fell through: a guarded
/// `skip` that did not fire there weakens no certain refusal of a task.
#[test]
fn required_property_live_root_initialize_guard_that_fell_through_still_refuses() {
    let root = format!("{}initialize:\n{MAYBE_SKIPS}", sequence("  - name: one\n    prompt: ./plain.md\n  - name: two\n    prompt: ./needs.md\n"));
    let files = [("seq.yaml", root.as_str()), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)];

    let live = check_files(&files);
    let dry = check_files_before_root_initialize(&files);

    let needs = completion(&live, "tasks[1]");
    assert_eq!(graded(needs), [certain()]);
    assert!(needs.decisive);
    assert_eq!(refused_property(&live).as_deref(), Some("summary"));
    assert_left_to_its_turn(&dry, completion(&dry, "tasks[1]"));
}

/// A prompt requiring `summary` whose own `initialize` is `initialize`, and
/// whose body reads it with a fallback.
fn initialized(initialize: &str) -> String {
    format!("---\n$schema:\n    summary: string(required)\ninitialize:\n{initialize}---\nSummary: {{{{ summary || '(pending)' }}}}\n")
}

/// `needs.md`'s `initialize` rewrites its own `summary` on disk.
const REWRITES_ITSELF: &str = "    - set_frontmatter: [\"./needs.md\", \"summary\", \"ready\"]\n";

/// `targets` hold no certain finding and nothing refuses: what the
/// occurrence's own `initialize` rewrites is read after it runs.
fn assert_rewrite_pending(check: &SequenceCheck, targets: &[&CheckedCompletion]) {
    assert!(!targets.is_empty());
    for target in targets {
        assert!(
            target.findings.iter().all(|finding| finding.detail.certainty != RequiredPropertyCertainty::Certain),
            "{:?}: {:?}",
            target.document,
            graded(target)
        );
    }
    assert_eq!(refused_property(check), None);
}

#[test]
fn required_property_prompt_whose_initialize_rewrites_it_is_pending() {
    let needs = initialized(REWRITES_ITSELF);
    let plain = ("plain.md", "Plain.\n");
    // An explicit prompt task.
    let check = check_files(&[("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")), ("needs.md", &needs)]);
    assert_rewrite_pending(&check, &[completion(&check, "tasks[0]")]);
    // A root `start` prep and proxy target.
    for call in ["prep", "proxy"] {
        let root = format!("{}start:\n    - {call}: ./needs.md\n", sequence("  - name: one\n    prompt: ./plain.md\n"));
        let check = check_files(&[("seq.yaml", &root), plain, ("needs.md", &needs)]);
        assert_rewrite_pending(&check, &check.root_handoffs.iter().collect::<Vec<_>>());
    }
    // A nested sequence's `start` prep target.
    let check = check_files(&[("seq.yaml", &entry_handoff("      - prep: ./needs.md\n")), plain, ("needs.md", &needs)]);
    assert_rewrite_pending(&check, &handoffs(&check, "inner").iter().collect::<Vec<_>>());
    // A prompt task's `start` prep target.
    let check = check_files(&[
        ("seq.yaml", &sequence("  - name: two\n    prompt: ./caller.md\n")),
        ("caller.md", "---\nstart:\n    - prep: ./needs.md\n---\nCaller.\n"),
        ("needs.md", &needs),
    ]);
    assert_rewrite_pending(&check, &handoffs(&check, "two").iter().collect::<Vec<_>>());
    // The last link of a chain.
    let check = chain_check("    - prep: ./needs.md\n", &[("needs.md", &needs)]);
    let [_, target] = handoffs(&check, "inner") else { panic!("{:?}", handoffs(&check, "inner")) };
    assert_rewrite_pending(&check, &[target]);
}

/// A rewrite whose keys are known only when it runs may supply anything:
/// the finding stays possible.
#[test]
fn required_property_prompt_whose_initialize_rewrites_unknown_keys_is_possible() {
    let needs = initialized("    - set_frontmatter: [\"./needs.md\", \"{{ fm.key }}\", \"ready\"]\n");
    let check = check_files(&[("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")), ("needs.md", &needs)]);

    assert_left_to_its_turn(&check, completion(&check, "tasks[0]"));
}

/// Controls: an event-local `set` and a rewrite of another file leave the
/// document's own value as it was, so the refusal stands.
#[test]
fn required_property_initialize_set_or_other_file_rewrite_still_refuses() {
    for initialize in ["    - set:\n          summary: ready\n", "    - set_frontmatter: [\"./other.md\", \"summary\", \"ready\"]\n"] {
        let check = check_files(&[
            ("seq.yaml", &sequence("  - name: one\n    prompt: ./needs.md\n")),
            ("needs.md", &initialized(initialize)),
            ("other.md", "Other.\n"),
        ]);

        assert_eq!(graded(completion(&check, "tasks[0]")), [certain()], "{initialize}");
        assert_eq!(refused_property(&check).as_deref(), Some("summary"), "{initialize}");
    }
}

/// Each target an undecidable `stop` may bypass the call to keeps its
/// finding, only possible, and refuses nothing before its turn.
fn assert_possibly_called(check: &SequenceCheck, targets: &[CheckedCompletion], label: &str) {
    let [target] = targets else { panic!("{label}: {targets:?}") };
    assert!(target.document.ends_with("needs.md"), "{label}: {:?}", target.document);
    assert_eq!(graded(target), [("summary".to_string(), Severity::Warning, RequiredPropertyCertainty::Possible)], "{label}");
    assert!(!target.decisive, "{label}");
    assert_eq!(refused_property(check), None, "{label}");
}

#[test]
fn required_property_root_start_call_after_a_possible_stop_is_possible() {
    for call in ["prep", "proxy"] {
        let root = format!("go: true\nstart:\n{}    - {call}: ./needs.md\n", maybe_stopped("    "));
        let root = format!("{}{root}", sequence("  - name: plain\n    prompt: ./plain.md\n"));
        let files = [("seq.yaml", root.as_str()), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)];
        for (check, mode) in [(check_files(&files), "live"), (check_files_before_root_initialize(&files), "dry run")] {
            assert_possibly_called(&check, &check.root_handoffs, &format!("{call} {mode}"));
        }
    }
}

#[test]
fn required_property_nested_sequence_entry_call_after_a_possible_stop_is_possible() {
    let plain = ("plain.md", "Plain.\n");
    for event in ["initialize", "start"] {
        for call in ["prep", "proxy"] {
            let label = format!("{event} {call}");
            let stack = format!("{}      - {call}: ./needs.md\n", maybe_stopped("      "));
            let inline = entry_handoff(&stack).replace("    start:\n", &format!("    {event}:\n"));
            let check = check_files(&[("seq.yaml", &inline), plain, ("needs.md", NEEDS)]);
            assert_possibly_called(&check, handoffs(&check, "inner"), &format!("inline {label}"));

            let referenced = format!(
                "kind: sequence\ngo: true\nsequence:\n  - name: two\n    prompt: ./plain.md\n{event}:\n{}  - {call}: ./needs.md\n",
                maybe_stopped("  ")
            );
            let root = sequence("  - name: one\n    prompt: ./plain.md\n  - name: inner\n    sequence: ./inner.yaml\n");
            let check = check_files(&[("seq.yaml", &root), ("inner.yaml", &referenced), plain, ("needs.md", NEEDS)]);
            assert_possibly_called(&check, handoffs(&check, "inner"), &format!("referenced {label}"));
        }
    }
}

/// A prompt requiring nothing whose `event` possibly stops before it calls
/// `needs.md` with `call`.
fn possibly_stopped_caller(event: &str, call: &str) -> String {
    format!("---\ngo: true\n{event}:\n{}    - {call}: ./needs.md\n---\nCaller.\n", maybe_stopped("    "))
}

#[test]
fn required_property_prompt_entry_call_after_a_possible_stop_is_possible() {
    for event in ["initialize", "start"] {
        for call in ["prep", "proxy"] {
            let caller = possibly_stopped_caller(event, call);
            let check = check_files(&[
                ("seq.yaml", &sequence("  - name: two\n    prompt: ./caller.md\n")),
                ("caller.md", &caller),
                ("needs.md", NEEDS),
            ]);
            assert_possibly_called(&check, handoffs(&check, "two"), &format!("{event} {call}"));
        }
    }
}

#[test]
fn required_property_group_leg_entry_call_after_a_possible_stop_is_possible() {
    let tasks = "  - name: legs\n    group:\n      tasks:\n        - name: reader\n          prompt: ./caller.md\n";
    for event in ["initialize", "start"] {
        for call in ["prep", "proxy"] {
            let caller = possibly_stopped_caller(event, call);
            let check = check_files(&[("seq.yaml", &sequence(tasks)), ("caller.md", &caller), ("needs.md", NEEDS)]);
            assert_possibly_called(&check, handoffs(&check, "reader"), &format!("{event} {call}"));
        }
    }
}

#[test]
fn required_property_chained_call_after_a_possible_stop_is_possible() {
    for event in ["initialize", "start"] {
        for call in ["prep", "proxy"] {
            let label = format!("{event} {call}");
            let link = possibly_stopped_caller(event, call);
            let check = check_files(&[
                ("seq.yaml", &entry_handoff("      - prep: ./link.md\n")),
                ("plain.md", "Plain.\n"),
                ("link.md", &link),
                ("needs.md", NEEDS),
            ]);
            let (link, rest): (Vec<_>, Vec<_>) = handoffs(&check, "inner").iter().cloned().partition(|target| target.document.ends_with("link.md"));
            assert!(link.iter().all(|link| link.findings.is_empty()), "{label}: {link:?}");
            assert_possibly_called(&check, &rest, &label);
        }
    }
}

#[test]
fn required_property_certainly_reached_or_stopped_call_keeps_its_grade() {
    let tasks = "  - name: plain\n    prompt: ./plain.md\n";
    for (guard, expected) in [("\"false\"", Some(certain())), ("\"true\"", None)] {
        let root = format!("{}start:\n    - when: {guard}\n      then: [stop]\n    - prep: ./needs.md\n", sequence(tasks));
        let check = check_files_before_root_initialize(&[("seq.yaml", &root), ("plain.md", "Plain.\n"), ("needs.md", NEEDS)]);

        let grades: Vec<_> = check.root_handoffs.iter().flat_map(graded).collect();
        assert_eq!(grades, Vec::from_iter(expected), "{guard}");
    }
}

#[test]
fn required_property_call_after_a_target_with_an_unprepared_schema_is_possible() {
    let link = "---\n$schema:\n    summary: \"not-a-type((\"\nstart:\n    - prep: ./needs.md\n---\nLink.\n";
    let check = check_files(&[
        ("seq.yaml", &entry_handoff("      - prep: ./link.md\n")),
        ("plain.md", "Plain.\n"),
        ("link.md", link),
        ("needs.md", NEEDS),
    ]);

    assert_possibly_called(&check, handoffs(&check, "inner"), "unprepared link");
}
