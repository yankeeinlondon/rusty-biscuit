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
