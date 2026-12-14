//! The recovering walk ([`check_sequence_tree`]): every task is reached in
//! authored order, and each failure stays with the task or leg it belongs to
//! while its siblings are still read.

use std::fs;
use std::path::Path;

use darkmatter::markdown::compose::ContextRequirements;
use tempfile::TempDir;

use super::*;
use super::runtime_fixture::load_sequence_fixture;
use crate::diagnostics::Diagnostic as _;
use crate::invocation_context::InvocationContext;

fn write(dir: &Path, name: &str, text: &str) {
    fs::write(dir.join(name), text).unwrap();
}

/// The walk a live run's barrier makes: the root's `initialize` already ran.
pub(super) fn check(dir: &Path, root: &str) -> SequenceCheck {
    check_at(dir, root, true)
}

/// The walk a dry run makes, with the root's `initialize` still pending.
pub(super) fn check_before_root_initialize(dir: &Path, root: &str) -> SequenceCheck {
    check_at(dir, root, false)
}

fn check_at(dir: &Path, root: &str, root_initialize_ran: bool) -> SequenceCheck {
    let path = dir.join(root);
    let source = load_sequence_fixture(&path.display().to_string()).unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), dir).unwrap();
    let source_context = invocation.derive_composition_source(&source).unwrap();
    let compose_context = invocation.capture_launch_context(&ContextRequirements::for_document(&source.markdown));
    check_sequence_tree(SequenceCheckRequest {
        source: &source,
        compose_context,
        invocation: &invocation,
        source_context: &source_context,
        caller_layers: None,
        launch_dir: Some(dir),
        session: None, completion: crate::composition::CompletionCheck::Findings,
        root_initialize_ran,
    })
}

/// One line per task: `identity name property file`, then `!` and the
/// failure's code for each failure (`!ref` when it carries a reference
/// finding).
fn rows(check: &SequenceCheck) -> Vec<String> {
    check
        .tasks
        .iter()
        .map(|task| {
            let file = task.site.file.file_name().unwrap().to_string_lossy().into_owned();
            let mut row = format!("{} {} {} {file}", task.site.identity, task.site.name, task.site.property);
            for failure in &task.failures {
                row.push_str(if failure.finding.is_some() { " !ref " } else { " ! " });
                row.push_str(failure.error.code());
            }
            row
        })
        .collect()
}

fn root_codes(check: &SequenceCheck) -> Vec<String> {
    check.root_failures.iter().map(|failure| failure.error.code().to_string()).collect()
}

/// Writes the fixtures into a fresh directory and checks the sequence root.
fn check_files(files: &[(&str, &str)]) -> SequenceCheck {
    let dir = TempDir::new().unwrap();
    for (name, text) in files {
        write(dir.path(), name, text);
    }
    let (root, _) = files.iter().find(|(name, _)| matches!(*name, "seq.md" | "seq.yaml")).unwrap();
    check(dir.path(), root)
}

#[test]
fn an_unread_root_list_does_not_hide_loaded_owner_schema_evidence() {
    let unread = "---\nkind: sequence\nmode: true\nsequence: null\n---\n";
    let readable = "---\nkind: sequence\nmode: true\nsequence: []\n---\nBody.\n";
    let selected = "---\nkind: sequence\nmode: true\nsequence: null\nrows: []\n---\n";
    let reference = "---\nsequence: ./owner.md\n---\n";
    for (files, list, owner) in [
        (vec![("seq.md", unread)], RootList::Unread, Some("seq.md")),
        (vec![("seq.md", readable)], RootList::Read, Some("seq.md")),
        (vec![("seq.md", reference), ("owner.md", unread)], RootList::Unread, Some("owner.md")),
        (vec![("seq.md", reference), ("owner.md", readable)], RootList::Read, Some("owner.md")),
        (vec![("seq.md", "---\nsequence: './owner.md -> rows'\n---\nBody.\n"), ("owner.md", selected)], RootList::Read, None),
    ] {
        let check = check_files(&files);
        assert_eq!(check.list, list, "{files:?}");
        assert!(check.tasks.is_empty(), "{files:?}");
        let owner_failures: Vec<_> = check.owner_failures.iter().map(|failure| {
            assert!(matches!(&failure.failure.error, crate::composition::CompositionError::SchemaValidation {
                problems, ..
            } if problems.iter().any(|path| path == "/mode")), "{failure:?}");
            assert!(failure.task.is_none(), "{failure:?}");
            failure.document.file_name().unwrap().to_str().unwrap()
        }).collect();
        assert_eq!(owner_failures, owner.into_iter().collect::<Vec<_>>(), "{files:?}");
    }
}

/// Every failure's message, task by task, then the root's.
fn messages(check: &SequenceCheck) -> Vec<String> {
    check.tasks.iter().flat_map(|task| &task.failures)
        .chain(&check.root_failures)
        .map(|failure| failure.error.to_string())
        .collect()
}

const OK: (&str, &str) = ("ok.md", "ok\n");

/// A YAML root whose first task references `child` and whose second,
/// `tail`, is a control the walk must still reach.
fn referencing(child: &str) -> String {
    format!("kind: sequence\nsequence:\n  - name: rs\n    sequence: ./{child}\n  - name: tail\n    prompt: ./ok.md\n")
}

#[track_caller]
fn assert_rows(check: &SequenceCheck, expected: &[&str]) {
    assert_eq!(rows(check), expected, "failures: {:#?}", messages(check));
}

#[track_caller]
fn assert_message(check: &SequenceCheck, needle: &str) {
    let messages = messages(check);
    assert!(messages.iter().any(|message| message.contains(needle)), "no failure says `{needle}`: {messages:#?}");
}

#[test]
fn a_failed_second_of_three_tasks_leaves_the_third_read() {
    let check = check_files(&[OK, ("seq.yaml", "kind: sequence\nsequence:\n  - name: one\n    prompt: ./ok.md\n  - name: two\n    prompt: ./missing.md\n  - name: three\n    prompt: ./ok.md\n")]);
    assert_eq!(check.list, RootList::Read);
    assert_rows(&check, &[
        "tasks[0] one sequence[0] seq.yaml",
        "tasks[1] two sequence[1] seq.yaml !ref composition.failed",
        "tasks[2] three sequence[2] seq.yaml",
    ]);
    assert!(check.root_failures.is_empty());
    assert_eq!(check.tasks[2].prompt.as_deref().and_then(Path::file_name), Some("ok.md".as_ref()));
}

/// A group inside a group: the bad leg of the inner group is recorded at its
/// own identity, and its sibling, the outer group's other leg, and the next
/// root task are all reached, each container before its children.
#[test]
fn nested_groups_record_a_bad_leg_at_its_own_identity() {
    let check = check_files(&[OK, ("seq.yaml", "kind: sequence\nsequence:\n  - name: outer\n    group:\n      tasks:\n        - name: inner\n          group:\n            tasks:\n              - name: deep-bad\n                prompt: ./gone.md\n              - name: deep-ok\n                prompt: ./ok.md\n        - name: side\n          prompt: ./ok.md\n  - name: after\n    prompt: ./ok.md\n")]);
    assert_rows(&check, &[
        "tasks[0] outer sequence[0] seq.yaml",
        "tasks[0].group.tasks[0] inner sequence[0].group.tasks[0] seq.yaml",
        "tasks[0].group.tasks[0].group.tasks[0] deep-bad sequence[0].group.tasks[0].group.tasks[0] seq.yaml !ref composition.failed",
        "tasks[0].group.tasks[0].group.tasks[1] deep-ok sequence[0].group.tasks[0].group.tasks[1] seq.yaml",
        "tasks[0].group.tasks[1] side sequence[0].group.tasks[1] seq.yaml",
        "tasks[1] after sequence[1] seq.yaml",
    ]);
    let frames: Vec<&str> = check.tasks[2].site.frames.iter().map(|frame| frame.name.as_str()).collect();
    assert_eq!(frames, ["outer", "inner"]);
}

/// A selected catalog entry keeps its authored index and name in the
/// catalog; an entry the catalog does not define fails only its task.
#[test]
fn a_catalog_entry_keeps_its_authored_place() {
    let check = check_files(&[
        OK,
        ("cat.yaml", "kind: group-catalog\ngroups:\n  - name: first\n    tasks:\n      - name: c1\n        prompt: ./ok.md\n  - name: second\n    tasks:\n      - name: c2\n        prompt: ./gone.md\n      - name: c3\n        prompt: ./ok.md\n"),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: pick\n    group: second@./cat.yaml\n  - name: nope\n    group: third@./cat.yaml\n"),
    ]);
    assert_rows(&check, &[
        "tasks[0] pick sequence[0] seq.yaml",
        "tasks[0].group.tasks[0] c2 groups[1].tasks[0] cat.yaml !ref composition.failed",
        "tasks[0].group.tasks[1] c3 groups[1].tasks[1] cat.yaml",
        "tasks[1] nope sequence[1] seq.yaml ! composition.failed",
    ]);
    assert_message(&check, "group `third` is not defined in catalog");
    assert!(check.files.iter().any(|file| file.ends_with("cat.yaml")), "the catalog is judged: {:?}", check.files);
}

/// A catalog whose `groups` is not a list fails the task naming it.
#[test]
fn a_catalog_without_a_groups_list_fails_its_task() {
    let check = check_files(&[OK, ("cat.yaml", "kind: group-catalog\ngroups: 4\n"), ("seq.yaml", "kind: sequence\nsequence:\n  - name: cg\n    group: g@./cat.yaml\n  - name: tail\n    prompt: ./ok.md\n")]);
    assert_rows(&check, &["tasks[0] cg sequence[0] seq.yaml ! composition.failed", "tasks[1] tail sequence[1] seq.yaml"]);
    assert_message(&check, "must declare a `groups:` list, got number");
}

/// A sequence file that references itself is a cycle at the inner task; its
/// sibling and the root's next task are still read.
#[test]
fn a_cycle_fails_only_the_task_that_closes_it() {
    let check = check_files(&[
        OK,
        ("loop.yaml", "kind: sequence\nsequence:\n  - name: again\n    sequence: ./loop.yaml\n  - name: sib\n    prompt: ./ok.md\n"),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: enter\n    sequence: ./loop.yaml\n  - name: after\n    prompt: ./ok.md\n"),
    ]);
    assert_rows(&check, &[
        "tasks[0] enter sequence[0] seq.yaml",
        "tasks[0].sequence[0] again sequence[0] loop.yaml ! composition.failed",
        "tasks[0].sequence[1] sib sequence[1] loop.yaml",
        "tasks[1] after sequence[1] seq.yaml",
    ]);
    assert_message(&check, "sequence reference cycle");
}

/// Each reference to one file is its own occurrence, with its own failure.
#[test]
fn a_repeated_reference_is_checked_at_each_occurrence() {
    let check = check_files(&[
        OK,
        ("child.yaml", "kind: sequence\nsequence:\n  - name: c\n    prompt: ./gone.md\n"),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: a\n    sequence: ./child.yaml\n  - name: b\n    sequence: ./child.yaml\n"),
    ]);
    assert_rows(&check, &[
        "tasks[0] a sequence[0] seq.yaml",
        "tasks[0].sequence[0] c sequence[0] child.yaml !ref composition.failed",
        "tasks[1] b sequence[1] seq.yaml",
        "tasks[1].sequence[0] c sequence[0] child.yaml !ref composition.failed",
    ]);
    assert_eq!(check.files.len(), 1, "the file is read once: {:?}", check.files);
}

/// Each task records the data files its own reference read and the part it
/// uses: a whole task or sequence file, or a selected catalog entry.
#[test]
fn each_task_records_the_files_its_reference_read() {
    let check = check_files(&[
        OK,
        ("t.yaml", "kind: task\nprompt: ./ok.md\n"),
        ("child.yaml", "kind: sequence\nsequence:\n  - name: c\n    prompt: ./ok.md\n"),
        ("cat.yaml", "kind: group-catalog\ngroups:\n  - name: first\n    tasks:\n      - name: f\n        prompt: ./ok.md\n  - name: second\n    tasks:\n      - name: s\n        prompt: ./ok.md\n"),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: t\n    task: ./t.yaml\n  - name: q\n    sequence: ./child.yaml\n  - name: g\n    group: second@./cat.yaml\n"),
    ]);
    let loaded: Vec<_> = check
        .tasks
        .iter()
        .map(|task| {
            let files = task.loaded.iter()
                .map(|loaded| (loaded.path.file_name().unwrap().to_string_lossy().into_owned(), loaded.property.clone()))
                .collect::<Vec<_>>();
            (task.site.name.clone(), files)
        })
        .collect();
    let file = |name: &str, property: &str| vec![(name.to_string(), Some(property.to_string()))];
    assert_eq!(loaded, vec![
        ("t".to_string(), file("t.yaml", "")),
        ("q".to_string(), file("child.yaml", "")),
        ("c".to_string(), Vec::new()),
        ("g".to_string(), file("cat.yaml", "groups[1]")),
        ("s".to_string(), Vec::new()),
    ]);
}

/// A file whose first occurrence failed after it was entered is not left on
/// the reference chain: the next occurrence reads it and fails the same way,
/// not as a cycle.
#[test]
fn a_failed_occurrence_leaves_the_reference_chain() {
    let check = check_files(&[
        OK,
        ("child.yaml", "kind: sequence\nfail_fast: true\nsequence:\n  - name: c\n    prompt: ./ok.md\n"),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: a\n    sequence: ./child.yaml\n  - name: b\n    sequence: ./child.yaml\n"),
    ]);
    let messages = messages(&check);
    assert_eq!(messages.len(), 2, "{messages:#?}");
    assert!(messages.iter().all(|message| message.contains("removed `fail_fast` grammar")), "{messages:#?}");
}

/// A root list from a command is known only once it runs: no task is read.
#[test]
fn a_command_backed_root_list_is_left_unread() {
    let check = check_files(&[("seq.md", "---\nsequence: \"$(echo hi)\"\n---\nBody.\n")]);
    assert_eq!(check.list, RootList::Command);
    assert!(check.tasks.is_empty() && check.root_failures.is_empty(), "{:#?}", messages(&check));
}

/// A root `sequence` of the wrong whole type, or authored null, is a root
/// failure and no task is read; an empty list is a zero-task plan; no key
/// is the real run's refusal.
#[test]
fn the_root_list_shape_decides_what_is_read() {
    for (text, kind) in [("5", "number"), ("null", "null"), ("", "null"), ("true", "boolean"), ("{name: task}", "object")] {
        let check = check_files(&[("seq.md", &format!("---\nsequence: {text}\n---\n"))]);
        assert_eq!(check.list, RootList::Unread, "sequence: {text}");
        assert!(check.tasks.is_empty());
        assert_eq!(root_codes(&check), ["composition.sequence_shape"]);
        let error = &check.root_failures[0].error;
        assert!(matches!(error, CompositionError::SequenceSourceShape { actual_type, .. } if *actual_type == kind));
        assert_eq!(error.detail()["actual_type"], kind);
        assert_eq!(error.sequence_site().and_then(|site| site.property.as_deref()), Some("sequence"));
        assert_message(&check, &format!("expected a list, a file reference, an expression, or a shell expansion, got {kind}"));
    }
    let empty = check_files(&[("seq.md", "---\nsequence: []\n---\nBody.\n")]);
    assert_eq!((empty.list, empty.tasks.len(), empty.root_failures.len()), (RootList::Read, 0, 0));
    // A file with no `sequence` is refused as the real run refuses it.
    let undefined = check_files(&[("seq.md", "---\nagent: claude\n---\nBody\n")]);
    assert_eq!((undefined.list, undefined.tasks.len()), (RootList::Unread, 0));
    assert_eq!(root_codes(&undefined), ["composition.sequence_undefined"]);
}

/// Formal root items: each invalid shape is recorded at its own position,
/// never coerced into a body step, and the valid item after them is read.
#[test]
fn invalid_root_items_keep_their_positions() {
    let check = check_files(&[OK, ("seq.yaml", "kind: sequence\nsequence:\n  - null\n  - 17\n  - [a]\n  - {prompt: ./ok.md}\n  - name: two-exec\n    prompt: ./ok.md\n    shell: echo hi\n  - name: seq-pair\n    sequence: []\n    shell: echo\n  - name: empty-ref\n    prompt: \"\"\n  - name: null-exec\n    prompt: null\n  - name: \"\"\n    prompt: ./ok.md\n  - name: 7\n    prompt: ./ok.md\n  - name: last\n    prompt: ./ok.md\n")]);
    assert_rows(&check, &[
        "tasks[0] step-1 sequence[0] seq.yaml ! composition.failed",
        "tasks[1] step-2 sequence[1] seq.yaml ! composition.failed",
        "tasks[2] step-3 sequence[2] seq.yaml ! composition.failed",
        "tasks[3] step-4 sequence[3] seq.yaml ! composition.failed",
        "tasks[4] two-exec sequence[4] seq.yaml ! composition.failed",
        "tasks[5] seq-pair sequence[5] seq.yaml ! composition.failed",
        "tasks[6] empty-ref sequence[6] seq.yaml ! composition.failed",
        "tasks[7] null-exec sequence[7] seq.yaml ! composition.failed",
        "tasks[8] step-9 sequence[8] seq.yaml ! dm.list.invalid_name",
        "tasks[9] step-10 sequence[9] seq.yaml ! composition.failed",
        "tasks[10] last sequence[10] seq.yaml",
    ]);
    for needle in [
        "sequence item 1 is null",
        "step 2 must be a string or object, got number",
        "step 3 must be a string or object, got array",
        "step 4 is missing its required `name` property",
        "declares more than one executable field (prompt, shell)",
        "declares more than one executable field (sequence, shell)",
        "must be a non-empty file reference, got string",
        "must be a non-empty file reference, got null",
        "step 10 has a `name` of type number",
    ] {
        assert_message(&check, needle);
    }
}

/// A list of only invalid items still reports each one.
#[test]
fn an_all_invalid_root_list_reports_every_item() {
    let check = check_files(&[("seq.md", "---\nsequence:\n  - null\n  - 3\n---\nBody.\n")]);
    assert_rows(&check, &["tasks[0] step-1 sequence[0] seq.md ! composition.failed", "tasks[1] step-2 sequence[1] seq.md ! composition.failed"]);
}

/// `with: {}` is an explicit empty overlay; a wrong-type `with` or `when`
/// fails at its property; a mixed or all-invalid inline group reports each
/// bad leg beside the good ones; a `tasks` that is not a list fails the group.
#[test]
fn task_and_group_fields_fail_at_their_property() {
    let check = check_files(&[OK, ("seq.yaml", "kind: sequence\nsequence:\n  - name: w\n    prompt: ./ok.md\n    with: {}\n  - name: wbad\n    prompt: ./ok.md\n    with: 5\n  - name: whenbad\n    prompt: ./ok.md\n    when: 5\n  - name: mixed\n    group:\n      tasks:\n        - 4\n        - name: fine\n          prompt: ./ok.md\n        - name: nul\n          prompt: null\n  - name: allbad\n    group:\n      tasks: [1, null]\n  - name: notlist\n    group:\n      tasks: 3\n")]);
    assert_rows(&check, &[
        "tasks[0] w sequence[0] seq.yaml",
        "tasks[1] wbad sequence[1] seq.yaml ! composition.lifecycle_invalid",
        "tasks[2] whenbad sequence[2] seq.yaml ! composition.failed",
        "tasks[3] mixed sequence[3] seq.yaml",
        "tasks[3].group.tasks[0] step-1 sequence[3].group.tasks[0] seq.yaml ! composition.failed",
        "tasks[3].group.tasks[1] fine sequence[3].group.tasks[1] seq.yaml",
        "tasks[3].group.tasks[2] nul sequence[3].group.tasks[2] seq.yaml ! composition.failed",
        "tasks[4] allbad sequence[4] seq.yaml",
        "tasks[4].group.tasks[0] step-1 sequence[4].group.tasks[0] seq.yaml ! composition.failed",
        "tasks[4].group.tasks[1] step-2 sequence[4].group.tasks[1] seq.yaml ! composition.failed",
        "tasks[5] notlist sequence[5] seq.yaml ! composition.failed",
    ]);
    assert!(check.tasks[0].with.is_empty());
    assert_message(&check, "`sequence[1].with` must be a mapping, got number");
    assert_message(&check, "`when` must be an expression string, got number");
    assert_message(&check, "`tasks` must be a list, got number");
}

/// A control and one invalid child at each alternate entry point: a
/// referenced group, an external task, a selected catalog entry, and a
/// referenced sequence. Each bad child is its own record; the walk reaches
/// every control and the root's last task.
#[test]
fn every_entry_point_reports_its_bad_child_beside_its_control() {
    let check = check_files(&[
        OK,
        ("grp.yaml", "kind: group\ntasks:\n  - name: g-ok\n    prompt: ./ok.md\n  - 9\n"),
        ("t.yaml", "kind: task\nprompt: ./ok.md\nwith: 3\n"),
        ("cat.yaml", "kind: group-catalog\ngroups:\n  - name: g\n    tasks:\n      - name: k-ok\n        prompt: ./ok.md\n      - null\n"),
        ("child.yaml", "kind: sequence\nsequence:\n  - name: s-ok\n    prompt: ./ok.md\n  - 8\n"),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: rg\n    group: ./grp.yaml\n  - name: tf\n    task: ./t.yaml\n  - name: cg\n    group: g@./cat.yaml\n  - name: rs\n    sequence: ./child.yaml\n  - name: tail\n    prompt: ./ok.md\n"),
    ]);
    assert_rows(&check, &[
        "tasks[0] rg sequence[0] seq.yaml",
        "tasks[0].group.tasks[0] g-ok tasks[0] grp.yaml",
        "tasks[0].group.tasks[1] step-2 tasks[1] grp.yaml ! composition.failed",
        "tasks[1] tf sequence[1] seq.yaml ! composition.lifecycle_invalid",
        "tasks[2] cg sequence[2] seq.yaml",
        "tasks[2].group.tasks[0] k-ok groups[0].tasks[0] cat.yaml",
        "tasks[2].group.tasks[1] step-2 groups[0].tasks[1] cat.yaml ! composition.failed",
        "tasks[3] rs sequence[3] seq.yaml",
        "tasks[3].sequence[0] s-ok sequence[0] child.yaml",
        "tasks[3].sequence[1] step-2 sequence[1] child.yaml ! composition.failed",
        "tasks[4] tail sequence[4] seq.yaml",
    ]);
    let files: Vec<_> = check.files.iter().map(|file| file.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(files, ["grp.yaml", "t.yaml", "cat.yaml", "child.yaml"]);
}

/// Lenient foreign-data rows: a bare name, a number, and a boolean are
/// steps named by their scalar; a nameless object takes its one-based
/// ordinal; a null row is still invalid, alone, in the walk and in input
/// discovery.
#[test]
fn lenient_rows_keep_their_projection_and_refuse_only_null() {
    let check = check_files(&[OK, ("rows.yaml", "- just-a-name\n- 5\n- true\n- {prompt: ./ok.md}\n- null\n"), ("seq.yaml", &referencing("rows.yaml"))]);
    assert_rows(&check, &[
        "tasks[0] rs sequence[0] seq.yaml",
        "tasks[0].sequence[0] just-a-name sequence[0] rows.yaml",
        "tasks[0].sequence[1] 5 sequence[1] rows.yaml",
        "tasks[0].sequence[2] true sequence[2] rows.yaml",
        "tasks[0].sequence[3] 4 sequence[3] rows.yaml",
        "tasks[0].sequence[4] step-5 sequence[4] rows.yaml ! composition.failed",
        "tasks[1] tail sequence[1] seq.yaml",
    ]);
    assert_message(&check, "sequence item 5 is null");
    // Input discovery skips the null row too, so the other rows' inputs
    // are still checked.
    assert!(check.inventory.is_ok(), "{:?}", check.inventory.as_ref().err().map(ToString::to_string));
}

/// Every loader: a file that was read and failed to parse fails only the
/// task referencing it, with the loader's located cause; a file that does
/// not exist is a reference finding instead.
#[test]
fn a_document_that_fails_to_parse_fails_only_its_referencing_task() {
    let cases: [(&str, &str, &str); 9] = [
        ("child.yaml", "kind: sequence\nsequence:\n  - name: a\n    name: b\n    prompt: ./ok.md\n", "duplicate entry with key \"name\" at line 3 column 5"),
        ("child.yaml", "kind: sequence\nsequence:\n  - name: a\n    prompt: ./ok.md\n]]]\n", "did not find expected key at line 5 column 1"),
        ("child.yaml", "kind: sequence\nsequence: []\n---\nkind: sequence\n", "more than one document"),
        ("rows.json", "[{\"name\": \"a\", \"name\": \"b\", \"prompt\": \"./ok.md\"}]\n", "duplicate key `name` at `[0]`"),
        ("rows.json5", "[{name: 'a'}] xx\n", "line 1 column 15"),
        // The blank line does not shift the later line's number.
        ("rows.jsonl", "{\"name\": \"a\", \"prompt\": \"./ok.md\"}\n\n{\"name\": \"b\", \"name\": \"c\"}\n", "line 3: duplicate key `name`"),
        ("rows.ndjson", "{\"name\": \"a\"}\n{oops\n", "line 2: key must be a string"),
        ("child.md", "---\nkind: sequence\nsequence:\n  - name: a\n    name: b\n---\n", "duplicate entry with key \"name\""),
        ("child.yml", "kind: sequence\nsequence: [\n", "YAML parse error"),
    ];
    for (name, text, cause) in cases {
        let check = check_files(&[OK, (name, text), ("seq.yaml", &referencing(name))]);
        assert_rows(&check, &["tasks[0] rs sequence[0] seq.yaml ! composition.failed", "tasks[1] tail sequence[1] seq.yaml"]);
        assert_message(&check, cause);
        assert!(check.files.iter().any(|file| file.ends_with(name)), "{name} was read");
    }
    let missing = check_files(&[OK, ("seq.yaml", &referencing("nope.yaml"))]);
    assert_rows(&missing, &["tasks[0] rs sequence[0] seq.yaml !ref composition.failed", "tasks[1] tail sequence[1] seq.yaml"]);
    assert!(missing.files.is_empty(), "nothing was read: {:?}", missing.files);
}

/// The shared JSON5 path admits comments and trailing commas, and an
/// explicit YAML null at a referenced root is refused like an inline one.
#[test]
fn loader_controls_read_their_admitted_syntax() {
    let check = check_files(&[OK, ("rows.json5", "// rows\n[{name: 'a', prompt: './ok.md'},]\n"), ("seq.yaml", &referencing("rows.json5"))]);
    assert_rows(&check, &["tasks[0] rs sequence[0] seq.yaml", "tasks[0].sequence[0] a sequence[0] rows.json5", "tasks[1] tail sequence[1] seq.yaml"]);
    let null = check_files(&[OK, ("child.yaml", "kind: sequence\nsequence: null\n"), ("seq.yaml", &referencing("child.yaml"))]);
    assert_eq!(null.tasks.len(), 2, "{:#?}", rows(&null));
    assert!(!null.tasks[0].failures.is_empty(), "a null referenced list is invalid: {:#?}", rows(&null));
    assert!(null.tasks[1].failures.is_empty());
}

#[test]
fn closed_container_tasks_recover_their_reachable_children_and_discover_inputs() {
    let root = "kind: sequence\nsequence: [{ name: outer, task: ./task.yaml }]\n";
    let cases = [
        (ExecutableField::Sequence, "kind: task\nsequence:\n  - { name: refused, prompt: ./refused.md, when: 3 }\n  - { name: admitted, prompt: ./ok.md }\n"),
        (ExecutableField::Group, "kind: task\ngroup:\n  tasks:\n    - { name: refused, prompt: ./refused.md, when: 3 }\n    - { name: admitted, prompt: ./ok.md }\n"),
    ];
    for (executable, task) in cases {
        let graph = check_files(&[("seq.yaml", root), ("task.yaml", task), ("refused.md", "unused\n"), OK]);
        let [outer, refused, admitted] = graph.tasks.as_slice() else {
            panic!("{}: {:#?}", executable.key(), rows(&graph));
        };
        assert_eq!(outer.terminal_executable(), Some(executable));
        assert!(outer.children_reached);
        assert!(outer.admission_failure.is_none());
        assert_eq!(refused.site.name, "refused");
        assert_eq!(refused.admission_failure, Some(0));
        assert!(matches!(&refused.failures[0].error, CompositionError::TaskWhenInvalid { .. }));
        assert!(refused.prompt.is_none());
        assert_eq!(admitted.site.name, "admitted");
        assert!(admitted.failures.is_empty());
        assert!(admitted.prompt.as_ref().is_some_and(|path| path.ends_with("ok.md")));
        // List input discovery reads references before normalizing the list;
        // a closed group leg validates its own options before following it.
        let inventory = graph.inventory.unwrap();
        let prompts: Vec<_> = inventory.prompts.iter().map(|prompt| prompt.path.file_name().unwrap().to_str().unwrap()).collect();
        let expected: &[&str] = match executable {
            ExecutableField::Sequence => &["refused.md", "ok.md"],
            _ => &["ok.md"],
        };
        assert_eq!(prompts, expected);
    }
}

/// The root's own refusals do not wait for its list: a removed read in the
/// body is reported even when the list comes from a command, and once when
/// the list is read.
#[test]
fn root_refusals_are_made_before_the_list_is_read() {
    let command = check_files(&[("seq.md", "---\nsequence: '$(must-not-run)'\n---\n{{ outputs }}\n")]);
    assert_eq!(command.list, RootList::Command);
    assert_eq!(root_codes(&command), ["composition.lifecycle_invalid"], "{:#?}", messages(&command));
    assert_message(&command, "seq.outputs");

    let read = check_files(&[("seq.md", "---\nsequence: [one]\n---\n{{ outputs }}\n")]);
    assert_eq!(root_codes(&read), ["composition.lifecycle_invalid"], "reported once: {:#?}", messages(&read));
    assert_rows(&read, &["tasks[0] one sequence[0] seq.md"]);
}

#[test]
fn malformed_referenced_lists_keep_independent_authoring_refusals() {
    let child = (
        "child.yaml",
        "kind: sequence\nsequence: null\nwhen: true\nstart: 5\n",
    );
    let directly_referenced = check_files(&[child, ("seq.md", "---\nsequence: ./child.yaml\n---\n")]);
    assert_eq!(directly_referenced.list, RootList::Unread);
    assert!(directly_referenced.tasks.is_empty());
    let assert_failures = |failures: &[CheckFailure]| {
        assert!(matches!(&failures[0].error, CompositionError::WhenMisplaced { property, .. } if property == "when"));
        assert!(matches!(&failures[1].error, CompositionError::LifecycleStackInvalidShape { property, .. } if property == "start"));
        assert!(matches!(&failures[2].error, CompositionError::SequenceSourceShape { actual_type: "null", list_only: true, site }
            if site.property.as_deref() == Some("sequence") && site.file.as_ref().is_some_and(|file| file.ends_with("child.yaml"))));
        assert_eq!(failures.len(), 3, "{failures:#?}");
    };
    assert_failures(&directly_referenced.root_failures);

    let nested = check_files(&[OK, child, ("seq.yaml", &referencing("child.yaml"))]);
    assert_eq!(nested.list, RootList::Read);
    assert!(nested.root_failures.is_empty(), "{:#?}", messages(&nested));
    assert_eq!(nested.tasks.len(), 2);
    assert_failures(&nested.tasks[0].failures);
    assert!(nested.tasks[1].failures.is_empty());
}

#[test]
fn malformed_markdown_lists_keep_retired_reads_from_the_loaded_document() {
    let root = ("seq.md", "---\nsequence: ./child.md\n---\n");
    let body = ("child.md", "---\nkind: sequence\nsequence: null\n---\n{{ outputs }}\n");
    let direct = check_files(&[root, body]);
    assert_eq!(root_codes(&direct), ["composition.lifecycle_invalid", "composition.sequence_shape"]);
    assert_message(&direct, "seq.outputs");

    let invoking = referencing("child.md");
    let nested = check_files(&[OK, body, ("seq.yaml", &invoking)]);
    assert_rows(&nested, &[
        "tasks[0] rs sequence[0] seq.yaml ! composition.sequence_shape",
        "tasks[1] tail sequence[1] seq.yaml",
    ]);

    let legal = ("child.md", "---\nkind: sequence\nsequence: null\n---\n{{ seq.outputs }}\n");
    let direct = check_files(&[root, legal]);
    assert_eq!(root_codes(&direct), ["composition.sequence_shape"]);
    let nested = check_files(&[OK, legal, ("seq.yaml", &invoking)]);
    assert_rows(&nested, &[
        "tasks[0] rs sequence[0] seq.yaml ! composition.sequence_shape",
        "tasks[1] tail sequence[1] seq.yaml",
    ]);

    let frontmatter = ("child.md", "---\nkind: sequence\nsequence: null\ntitle: '{{ outputs }}'\n---\n");
    let direct = check_files(&[root, frontmatter]);
    assert_eq!(root_codes(&direct), ["composition.lifecycle_invalid", "composition.sequence_shape"]);
    assert_message(&direct, "seq.outputs");
    let nested = check_files(&[OK, frontmatter, ("seq.yaml", &invoking)]);
    assert_rows(&nested, &[
        "tasks[0] rs sequence[0] seq.yaml ! composition.sequence_shape",
        "tasks[1] tail sequence[1] seq.yaml",
    ]);
}

/// A referenced prompt whose single-pass lifecycle literal nests a span is
/// refused at each task that composes it, as a real run's graph check does;
/// the task beside it is unaffected.
#[test]
fn a_prompts_nested_lifecycle_literal_is_refused_at_its_task() {
    let check = check_files(&[
        OK,
        ("bad.md", "---\nsuccess:\n    say: \"{{ ok ? 'done in {{area}}' : 'failed' }}\"\n---\nBody\n"),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: fine\n    prompt: ./ok.md\n  - name: nested\n    prompt: ./bad.md\n"),
    ]);
    assert_rows(&check, &["tasks[0] fine sequence[0] seq.yaml", "tasks[1] nested sequence[1] seq.yaml ! composition.lifecycle_invalid"]);
    assert_message(&check, "nests `{{area}}` inside the string literal");
    assert!(check.tasks[1].prompt.is_some(), "the prompt was read");
}

/// The three-row split every root source route is judged by: rows 1 and 3
/// name prompts (`first`/`third`, missing unless `ok`), and the middle row
/// is `middle`.
fn rows_with(middle: &str, outer: &str) -> String {
    format!("- name: one\n  prompt: ./{outer}\n- {middle}\n- name: three\n  prompt: ./{outer}\n")
}

/// The same rows under a key, indented as `key:`'s list.
fn rows_under(key: &str, middle: &str, outer: &str) -> String {
    let rows = rows_with(middle, outer);
    let indented: String = rows.lines().map(|line| format!("  {line}\n")).collect();
    format!("{key}:\n{indented}")
}

/// The middle rows: a valid shell task, two executables, an invalid
/// `with:`, and a prompt reference that is not text.
const CONTROL: &str = "name: two\n  shell: echo hi";
const TWO_EXECUTABLES: &str = "name: two\n  shell: echo hi\n  prompt: ./ok.md";
const BAD_WITH: &str = "name: two\n  shell: echo hi\n  with: 5";
const NUMBER_PROMPT: &str = "name: two\n  prompt: 123";

/// Every executable source route whose rows have known boundaries.
fn root_routes(middle: &str, outer: &str) -> Vec<(&'static str, Vec<(String, String)>)> {
    let own = |name: &str, text: String| (name.to_string(), text);
    vec![
        ("inline", vec![own("seq.yaml", rows_under("sequence", middle, outer))]),
        ("formal reference", vec![
            own("child.yaml", format!("kind: sequence\n{}", rows_under("sequence", middle, outer))),
            own("seq.md", "---\nsequence: ./child.yaml\n---\n".into()),
        ]),
        ("data reference", vec![
            own("rows.yaml", rows_with(middle, outer)),
            own("seq.yaml", "sequence: ./rows.yaml\n".into()),
        ]),
        ("data offset", vec![
            own("data.yaml", rows_under("tasks", middle, outer)),
            own("seq.yaml", "sequence: ./data.yaml -> tasks\n".into()),
        ]),
        ("expression", vec![
            own("seq.yaml", format!("sequence: \"{{{{ rows }}}}\"\n{}", rows_under("rows", middle, outer))),
        ]),
    ]
}

fn check_route(files: &[(String, String)]) -> SequenceCheck {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "ok.md", "ok\n");
    for (name, text) in files {
        write(dir.path(), name, text);
    }
    let (root, _) = files.iter().find(|(name, _)| matches!(name.as_str(), "seq.md" | "seq.yaml")).unwrap();
    check(dir.path(), root)
}

/// Each row's failure codes, by authored position.
fn failure_codes(check: &SequenceCheck) -> Vec<Vec<&'static str>> {
    check.tasks.iter()
        .map(|task| task.failures.iter().map(|failure| if failure.finding.is_some() { "ref" } else { failure.error.code() }).collect())
        .collect()
}

/// R1-F2: a bad middle row is reported at its own position on every root
/// source route, and both siblings are still checked: their missing prompts
/// are reference findings, or, with working prompts, both are read.
#[test]
fn every_root_source_route_checks_the_siblings_of_a_bad_row() {
    for (route, files) in root_routes(CONTROL, "missing.md") {
        let check = check_route(&files);
        assert_eq!(check.list, RootList::Read, "{route}");
        assert_eq!(failure_codes(&check), [vec!["ref"], vec![], vec!["ref"]], "{route} control: {:#?}", rows(&check));
        assert!(check.root_failures.is_empty(), "{route}: {:#?}", messages(&check));
    }
    for middle in [TWO_EXECUTABLES, BAD_WITH, NUMBER_PROMPT] {
        for (route, files) in root_routes(middle, "missing.md") {
            let check = check_route(&files);
            assert_eq!(check.list, RootList::Read, "{route}: {middle}");
            let codes = failure_codes(&check);
            assert_eq!(codes.len(), 3, "{route} {middle}: {:#?}", rows(&check));
            assert_eq!((&codes[0], &codes[2]), (&vec!["ref"], &vec!["ref"]), "{route} {middle}: {:#?}", rows(&check));
            assert!(!codes[1].is_empty() && !codes[1].contains(&"ref"), "{route} {middle}: {:#?}", rows(&check));
            assert!(check.root_failures.is_empty(), "{route} {middle}: {:#?}", messages(&check));
            // Input discovery skips the bad row too, so the siblings'
            // inputs are still checked.
            assert!(check.inventory.is_ok(), "{route} {middle}: {:?}", check.inventory.as_ref().err().map(ToString::to_string));
        }
        for (route, files) in root_routes(middle, "ok.md") {
            let check = check_route(&files);
            let read: Vec<bool> = check.tasks.iter().map(|task| task.prompt.is_some()).collect();
            assert_eq!(read, [true, false, true], "{route} {middle}: {:#?}", rows(&check));
        }
    }
}

/// The rows of each route keep their authored positions and files; the
/// two-executables refusal names the middle row.
#[test]
fn a_root_source_routes_bad_row_keeps_its_authored_place() {
    let routes = root_routes(TWO_EXECUTABLES, "ok.md");
    let found: Vec<Vec<String>> = routes.iter().map(|(_, files)| rows(&check_route(files))).collect();
    assert_eq!(found, [
        vec!["tasks[0] one sequence[0] seq.yaml", "tasks[1] two sequence[1] seq.yaml ! composition.failed", "tasks[2] three sequence[2] seq.yaml"],
        vec!["tasks[0] one sequence[0] child.yaml", "tasks[1] two sequence[1] child.yaml ! composition.failed", "tasks[2] three sequence[2] child.yaml"],
        vec!["tasks[0] one sequence[0] rows.yaml", "tasks[1] two sequence[1] rows.yaml ! composition.failed", "tasks[2] three sequence[2] rows.yaml"],
        vec!["tasks[0] one sequence[0] data.yaml", "tasks[1] two sequence[1] data.yaml ! composition.failed", "tasks[2] three sequence[2] data.yaml"],
        vec!["tasks[0] one sequence[0] seq.yaml", "tasks[1] two sequence[1] seq.yaml ! composition.failed", "tasks[2] three sequence[2] seq.yaml"],
    ].map(|rows| rows.into_iter().map(str::to_string).collect::<Vec<_>>()));
    let formal = check_route(&routes[1].1);
    assert_message(&formal, "step 2 declares more than one executable field (shell, prompt)");
}

/// Strict formal rows and converted data rows survive recovery: a scalar
/// row in a referenced formal document is refused, the same scalar in
/// selected data is a named step, and a null or array record in selected data is still
/// refused, each beside its readable siblings.
#[test]
fn recovered_root_rows_keep_their_strictness() {
    let formal = check_route(&[
        ("child.yaml".into(), "kind: sequence\nsequence:\n  - name: one\n    prompt: ./ok.md\n  - 17\n  - name: three\n    prompt: ./ok.md\n".into()),
        ("seq.md".into(), "---\nsequence: ./child.yaml\n---\n".into()),
    ]);
    assert_eq!(failure_codes(&formal), [vec![], vec!["composition.failed"], vec![]], "{:#?}", rows(&formal));
    let data = check_route(&[
        ("rows.yaml".into(), "- name: one\n  prompt: ./ok.md\n- 17\n- null\n- [a]\n- name: five\n  prompt: ./ok.md\n".into()),
        ("seq.yaml".into(), "sequence: ./rows.yaml\n".into()),
    ]);
    assert_eq!(
        failure_codes(&data),
        [vec![], vec![], vec!["composition.failed"], vec!["composition.failed"], vec![]],
        "{:#?}", rows(&data),
    );
    assert_eq!(data.tasks[1].site.name, "17");
}

/// A root reference whose whole file does not parse has no rows to
/// recover: the list is unread and the failure is the root's.
#[test]
fn a_root_reference_that_fails_to_parse_leaves_the_list_unread() {
    for (name, text) in [
        ("child.yaml", "kind: sequence\nsequence:\n  - name: a\n]]]\n"),
        ("rows.json5", "[{name: 'a'}] xx\n"),
        ("rows.jsonl", "{\"name\": \"a\"}\n{oops\n"),
        ("child.md", "---\nkind: sequence\nsequence:\n  - name: a\n    name: b\n---\n"),
    ] {
        let check = check_route(&[(name.into(), text.into()), ("seq.md".into(), format!("---\nsequence: ./{name}\n---\n"))]);
        assert_eq!(check.list, RootList::Unread, "{name}");
        assert!(check.tasks.is_empty(), "{name}: {:#?}", rows(&check));
        assert_eq!(root_codes(&check), ["composition.failed"], "{name}: {:#?}", messages(&check));
    }
}

/// A real run keeps reading each root source route fail-fast: the plan
/// fails at the bad middle row with the typed failure it always returned.
#[test]
fn a_real_runs_root_plan_still_stops_at_the_bad_row() {
    for (route, files) in root_routes(TWO_EXECUTABLES, "ok.md") {
        let dir = TempDir::new().unwrap();
        write(dir.path(), "ok.md", "ok\n");
        for (name, text) in &files {
            write(dir.path(), name, text);
        }
        let (root, _) = files.iter().find(|(name, _)| matches!(name.as_str(), "seq.md" | "seq.yaml")).unwrap();
        let path = dir.path().join(root);
        let source = load_sequence_fixture(&path.display().to_string()).unwrap();
        let error = crate::composition::resolve_sequence_plan(&source, &crate::test_support::context_for(&path))
            .expect_err(route);
        assert_eq!(error.code(), "composition.failed", "{route}");
        assert!(error.to_string().contains("step 2 declares more than one executable field (shell, prompt)"), "{route}: {error}");
    }
}

/// R1-F10: a referenced file that does not load carries the position its
/// parser proved as data, in the file's frame. Each case is checked through
/// the walk as authored, with `N` lines prepended (the reported line moves
/// by `N`, the code stays), and fixed (the failure is gone).
mod load_positions {
    use super::*;

    /// The first task's failures for `seq.yaml` referencing `child` (`text`):
    /// each one's code and proven position.
    fn failures(child: &str, text: &str) -> Vec<(String, Option<(usize, usize)>)> {
        let check = check_files(&[OK, ("seq.yaml", &referencing(child)), (child, text)]);
        check.tasks[0]
            .failures
            .iter()
            .map(|failure| {
                let site = failure.error.sequence_site().unwrap_or_else(|| panic!("{child}: {}", failure.error));
                assert!(site.file.as_ref().is_some_and(|file| file.ends_with(child)), "{child}: {site:?}");
                (failure.error.code().to_string(), site.position)
            })
            .collect()
    }

    /// `text` with `lines` prepended `n` times.
    fn shifted(lines: &str, n: usize, text: &str) -> String {
        format!("{}{text}", lines.repeat(n))
    }

    #[track_caller]
    fn assert_located(child: &str, pad: &str, text: &str, at: (usize, usize), fixed: &str) {
        for n in [0, 3] {
            let found = failures(child, &shifted(pad, n, text));
            let [(code, position)] = found.as_slice() else { panic!("{child} +{n}: {found:?}") };
            assert_eq!(code, "composition.failed", "{child} +{n}");
            assert_eq!(*position, Some((at.0 + n, at.1)), "{child} +{n}");
        }
        assert!(failures(child, fixed).is_empty(), "{child}: the fixed file loads");
    }

    const TASK: &str = "  - name: a\n    prompt: ./ok.md\n";

    #[test]
    fn yaml_duplicate_key_and_trailing_syntax() {
        let duplicate = "kind: sequence\nsequence:\n  - name: a\n    name: b\n    prompt: ./ok.md\n";
        assert_located("dup.yaml", "# note\n", duplicate, (3, 5), &format!("kind: sequence\nsequence:\n{TASK}"));
        let trailing = format!("kind: sequence\nsequence:\n{TASK}  ]\n");
        assert_located("trail.yaml", "\n", &trailing, (5, 3), &format!("kind: sequence\nsequence:\n{TASK}"));
    }

    #[test]
    fn markdown_frontmatter_checks_duplicate_keys_and_trailing_syntax_inside_the_fence() {
        use crate::composition::error::MarkdownLoadCause;
        use darkmatter::markdown::MarkdownError;

        let contents = format!("---\nkind: sequence\nprompt:\nsequence:\n{TASK}");
        let body = "---\n] This is Markdown body text.\n";
        let fixed = format!("{contents}{body}");
        let check_child = |text: &str| check_files(&[OK, ("seq.yaml", &referencing("child.md")), ("child.md", text)]);
        assert!(check_child(&fixed).tasks[0].failures.is_empty());

        for (edit, expected_line) in [("    name: b\n", 4), ("] trailing\n", 6)] {
            let text = format!("{contents}{edit}{body}");
            let check = check_child(&text);
            let [failure] = check.tasks[0].failures.as_slice() else { panic!("{edit:?}: {check:#?}") };
            let CompositionError::MarkdownLoad { path, source: MarkdownLoadCause::Parse(error) } = &failure.error else {
                panic!("{edit:?}: {failure:?}");
            };
            assert!(path.ends_with("child.md"));
            let MarkdownError::FrontmatterParse { source, .. } = error.as_ref() else { panic!("{error:?}") };
            assert_eq!(source.location().unwrap().line(), expected_line, "{edit:?}: {error:?}");
        }
    }

    #[test]
    fn json_and_json5_trailing_token_and_duplicate_key() {
        let fixed = r#"[{"name": "a", "prompt": "./ok.md"}]"#;
        assert_located("trail.json", "\n", &format!("{fixed} xx\n"), (1, 38), fixed);
        let duplicate = "[{name: 'a', name: 'b', prompt: './ok.md'}]\n";
        assert_located("dup.json5", "// note\n", duplicate, (1, 20), "[{name: 'a', prompt: './ok.md',},] // trailing commas\n");
    }

    #[test]
    fn jsonl_duplicate_after_a_blank_line_and_malformed_record() {
        let row = "{\"name\": \"a\", \"prompt\": \"./ok.md\"}\n";
        let duplicate = format!("{row}\n{{\"name\": \"b\", \"name\": \"c\", \"prompt\": \"./ok.md\"}}\n");
        assert_located("dup.jsonl", "\n", &duplicate, (3, 23), &format!("{row}\n{row}"));
        assert_located("bad.ndjson", "\n", &format!("{row}{{\"name\": \n"), (2, 8), row);
    }

    /// A second YAML document has no parser coordinate: the file alone.
    #[test]
    fn an_unproven_position_stays_file_only() {
        let found = failures("two.yaml", &format!("kind: sequence\nsequence:\n{TASK}---\nfoo: 1\n"));
        assert!(matches!(found.as_slice(), [(_, None)]), "{found:?}");
    }

    /// R1-F10.8: a row a root data selection reads is located in the data
    /// file, at its own property, and resolves from that file.
    #[test]
    fn a_selected_data_row_names_the_file_and_row_that_wrote_it() {
        let rows = "- name: one\n  prompt: ./ok.md\n- name: two\n  prompt: ./ok.md\n";
        for (reference, data, row) in [
            ("./rows.yaml", rows.to_string(), "[1]"),
            ("./list.yaml -> items", format!("items:\n{}", rows.lines().map(|line| format!("  {line}\n")).collect::<String>()), "items[1]"),
        ] {
            let file = reference.trim_start_matches("./").split(' ').next().unwrap();
            let check = check_files(&[OK, (file, &data), ("seq.yaml", &format!("sequence: \"{reference}\"\n"))]);
            let site = &check.tasks[1].site;
            assert!(site.file.ends_with(file), "{reference}: resolves from the data file");
            let (authored, property) = site.authored();
            assert!(authored.ends_with(file), "{reference}: {authored:?}");
            assert_eq!(property, row, "{reference}");
        }
        let formal = check_files(&[OK, ("child.yaml", &format!("kind: sequence\nsequence:\n{TASK}")), ("seq.md", "---\nsequence: ./child.yaml\n---\n")]);
        assert_eq!(formal.tasks[0].site.row, None, "a formal file's rows are its own");
    }
}

/// An owner whose own values fail its `$schema` is the real run's refusal:
/// the root's belongs to the root, a referenced document's to the task that
/// references it, and the walk still reads every task.
#[test]
fn an_owners_own_schema_failure_is_recorded_at_its_owner() {
    let schema = "$schema: { count: 'number(required)' }\ncount: abc\n";
    let root = check_files(&[("seq.yaml", &format!("kind: sequence\n{schema}sequence:\n  - name: a\n    shell: echo a\n"))]);
    assert_eq!((root.list, root.tasks.len()), (RootList::Read, 1));
    let owners: Vec<_> = root.owner_failures.iter().map(|owner| (owner.task.clone(), owner.failure.error.code())).collect();
    assert_eq!(owners, [(None, "composition.schema_validation")]);

    let nested = check_files(&[
        ("child.yaml", &format!("kind: sequence\n{schema}sequence:\n  - name: inner\n    shell: echo inner\n")),
        ("seq.yaml", "kind: sequence\nsequence:\n  - name: a\n    shell: echo a\n  - name: b\n    sequence: ./child.yaml\n"),
    ]);
    assert_eq!(nested.tasks.len(), 3, "the walk reads the failed owner's tasks too");
    let owners: Vec<_> = nested.owner_failures.iter()
        .map(|owner| (owner.task.as_ref().map(|task| task.as_str().to_string()), owner.document.file_name().unwrap().to_owned()))
        .collect();
    assert_eq!(owners, [(Some("tasks[1]".to_string()), std::ffi::OsString::from("child.yaml"))]);
}

#[test]
fn a_selected_child_keeps_its_authored_row_and_template_supplier() {
    use biscuit_file::yaml::YamlPathSegment::{Index, Key};

    let source = "\"01\":\n  - name: outer\n    template: {agent: goose}\n    incoming: [{name: leaf, prompt: ./ok.md}]\n";
    let check = check_files(&[
        OK, ("rows", source),
        ("seq.yaml", "kind: sequence\nsequence: './rows -> 01::map(incoming, sequence)'\n"),
    ]);
    let [outer, leaf] = check.tasks.as_slice() else { panic!("{:#?}", rows(&check)) };
    assert!(outer.failures.is_empty() && leaf.failures.is_empty(), "{:#?}", rows(&check));
    assert_eq!(outer.site.property, "sequence[0]");
    assert_eq!(leaf.site.property, "sequence[0].sequence[0]");
    assert_eq!(leaf.site.authored().1, "01[0].incoming[0]");
    assert!(leaf.site.authored().0.ends_with("rows"));
    assert_eq!(leaf.site.frames[0].property, "01[0]");
    assert!(leaf.site.frames[0].file.ends_with("rows"));
    assert_eq!(leaf.site.row_pointer.as_deref(), Some([
        Key("01".into()), Index(0), Key("incoming".into()), Index(0),
    ].as_slice()));
    assert_eq!(leaf.template_source, Some((vec![Key("01".into()), Index(0), Key("template".into())], vec!["agent".into()])));
}

#[test]
fn a_computed_step_uses_its_list_declaration_without_an_authored_row_pointer() {
    let check = check_files(&[
        OK, ("seq.yaml", "kind: sequence\nitems: [{name: leaf, prompt: ./ok.md}]\nsequence: '{{ items }}'\n"),
    ]);
    let [leaf] = check.tasks.as_slice() else { panic!("{:#?}", rows(&check)) };
    assert!(leaf.failures.is_empty(), "{:#?}", rows(&check));
    assert_eq!(leaf.site.property, "sequence[0]");
    assert_eq!(leaf.site.authored().1, "sequence");
    assert_eq!(leaf.site.row_pointer, None);
}

/// The check reads the graph's runtime writes as the real graph does: it
/// lists every key a lifecycle `set` may write before a task, and a `with:`
/// value that reads one, directly or through the sequence's own derived
/// values, is known only at the task's turn. A value reading an unrelated
/// key, and a literal, stay evaluated.
#[test]
fn a_with_value_reading_a_runtime_write_is_known_only_at_the_tasks_turn() {
    let files = [
        (
            "seq.yaml",
            "kind: sequence\ntopic: missing\nchoice: \"{{ topic }}\"\nplain: fixed\nsequence:\n  - name: first\n    prompt: ./writer.md\n  - name: reader\n    prompt: ./ok.md\n    with: { subject: \"{{ choice }}\", label: \"{{ plain }}\", literal: a }\n",
        ),
        ("writer.md", "---\nsuccess:\n  - set:\n      topic: a\n---\nWrite.\n"),
        OK,
    ];
    let check = check_files(&files);

    assert!(check.runtime_written.contains(&"topic".to_string()), "{:?}", check.runtime_written);
    let reader = check.tasks.iter().find(|task| task.site.name == "reader").unwrap();
    assert_eq!(reader.with_late, ["subject"]);
    assert_eq!(reader.with_evaluated.get("label"), Some(&serde_json::json!("fixed")));
    assert_eq!(reader.with_evaluated.get("literal"), Some(&serde_json::json!("a")));

    let control = check_files(&[(files[0].0, files[0].1), ("writer.md", "---\nsuccess:\n  - set:\n      other: a\n---\nWrite.\n"), OK]);
    let reader = control.tasks.iter().find(|task| task.site.name == "reader").unwrap();
    assert!(reader.with_late.is_empty(), "{:?}", reader.with_late);
    assert_eq!(reader.with_evaluated.get("subject"), Some(&serde_json::json!("missing")));
}

/// The walk of `root` in `dir` with the session its check holds, and how
/// many times each of `watched` was opened during it (the root is read
/// before the walk starts).
#[cfg(feature = "work-counters")]
fn walk_counting_opens(dir: &Path, root: &str, watched: &[&str]) -> (SequenceCheck, Vec<usize>, u64) {
    let source = load_sequence_fixture(&dir.join(root).display().to_string()).unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), dir).unwrap();
    let source_context = invocation.derive_composition_source(&source).unwrap();
    let compose_context = invocation.capture_launch_context(&ContextRequirements::for_document(&source.markdown));
    let opens = |name: &str| simplified_schema::work_counters::source_opens(&dir.join(name));
    let before: Vec<usize> = watched.iter().map(|name| opens(name)).collect();
    let work = crate::work_counters::snapshot();

    let check = check_sequence_tree(SequenceCheckRequest {
        source: &source,
        compose_context,
        invocation: &invocation,
        source_context: &source_context,
        caller_layers: None,
        launch_dir: Some(dir),
        session: None, completion: crate::composition::CompletionCheck::Off, root_initialize_ran: true,
    });

    let reads = crate::work_counters::snapshot().since(&work).get(crate::work_counters::Work::CompositionSourceRead);
    (check, watched.iter().zip(before).map(|(name, before)| opens(name) - before).collect(), reads)
}

/// R2-F5.6/R2-F5.11: one and two task occurrences of one prompt open it
/// once, and that one read is the graph's captured source, its parse, and
/// the document handed to the check; the read counter counts the open.
#[cfg(feature = "work-counters")]
#[test]
fn a_prompt_two_tasks_compose_is_read_once_and_handed_to_the_check() {
    for occurrences in [1, 2] {
        let dir = TempDir::new().unwrap();
        write(dir.path(), "ask.md", "---\nagent: claude\n---\nAsk.\n");
        let steps = (0..occurrences).map(|index| format!("  - name: t{index}\n    prompt: ./ask.md\n")).collect::<String>();
        write(dir.path(), "seq.yaml", &format!("kind: sequence\nsequence:\n{steps}"));

        let (check, opens, reads) = walk_counting_opens(dir.path(), "seq.yaml", &["ask.md", "seq.yaml"]);

        // The walk captures the root it was handed, opened before it began.
        assert_eq!(opens, [1, 1], "{occurrences} occurrence(s): the prompt is opened once");
        assert_eq!(reads, 2, "{occurrences} occurrence(s): the counter counts those opens");
        let prompts: Vec<_> = check.tasks.iter().filter_map(|task| task.prompt.clone()).collect();
        assert_eq!(prompts.len(), occurrences);
        assert!(prompts.iter().all(|prompt| *prompt == prompts[0]));
        let loaded = check.prompts.get(&prompts[0]).expect("the walk hands its read over");
        assert_eq!(check.prompts.len(), 1);
        assert_eq!(loaded.original_text, "---\nagent: claude\n---\nAsk.\n");
        assert_eq!(loaded.markdown.content().trim(), "Ask.");
    }
}

/// Two different prompts are two sources: each is opened once.
#[cfg(feature = "work-counters")]
#[test]
fn distinct_prompts_are_each_opened_once() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "ask.md", "---\nagent: claude\n---\nAsk.\n");
    write(dir.path(), "other.md", "---\nagent: claude\n---\nOther.\n");
    write(
        dir.path(),
        "seq.yaml",
        "kind: sequence\nsequence:\n  - name: a\n    prompt: ./ask.md\n  - name: b\n    prompt: ./other.md\n  - name: c\n    prompt: ./ask.md\n",
    );

    let (check, opens, reads) = walk_counting_opens(dir.path(), "seq.yaml", &["ask.md", "other.md", "seq.yaml"]);

    assert_eq!(opens, [1, 1, 1]);
    assert_eq!(reads, 3);
    assert_eq!(check.prompts.len(), 2);
}

/// R3-F4.4: a referenced sequence, task, group, and selected catalog
/// entry, reached once or twice, are each opened once by the walk.
#[cfg(feature = "work-counters")]
#[test]
fn referenced_data_documents_are_opened_once_for_each_occurrence_count() {
    let files = [
        ("x.md", "---\nagent: claude\n---\nDo x.\n"),
        ("child.yaml", "kind: sequence\nsequence:\n  - name: c1\n    prompt: ./x.md\n"),
        ("t.yaml", "kind: task\nprompt: ./x.md\n"),
        ("g.yaml", "kind: group\ntasks:\n  - name: leg\n    prompt: ./x.md\n"),
        ("cat.yaml", "kind: group-catalog\ngroups:\n  - name: first\n    tasks:\n      - name: a\n        prompt: ./x.md\n  - name: second\n    tasks:\n      - name: b\n        prompt: ./x.md\n"),
    ];
    let steps = "  - name: sNN\n    sequence: ./child.yaml\n  - name: tNN\n    task: ./t.yaml\n  - name: gNN\n    group: ./g.yaml\n  - name: cNN\n    group: first@cat.yaml\n";
    for occurrences in [1, 2] {
        let dir = TempDir::new().unwrap();
        for (name, text) in files {
            write(dir.path(), name, text);
        }
        let list = (0..occurrences).map(|index| steps.replace("NN", &index.to_string())).collect::<String>();
        write(dir.path(), "seq.yaml", &format!("kind: sequence\nsequence:\n{list}"));

        let (check, opens, _) = walk_counting_opens(dir.path(), "seq.yaml", &["x.md", "child.yaml", "t.yaml", "g.yaml", "cat.yaml"]);

        assert!(check.root_failures.is_empty(), "{:?}", rows(&check));
        assert_eq!(opens, [1, 1, 1, 1, 1], "{occurrences} occurrence(s)");
    }
}

/// Whether the turn `task` (by name) reads in the walk of `root` holds
/// `gen/facts.md` as created at launch.
fn turn_creates_facts(root: &str, task: &str) -> bool {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "seq.yaml", root);
    write(dir.path(), "ok.md", "Do it.\n");
    let check = check(dir.path(), "seq.yaml");
    assert!(check.root_failures.is_empty(), "{:?}", messages(&check));
    assert!(check.tasks.iter().all(|task| task.failures.is_empty()), "{:?}", messages(&check));
    let task = check.tasks.iter().find(|candidate| candidate.site.name == task).unwrap();
    task.turn_writes.as_ref().is_some_and(|turn| turn.created_file(&dir.path().join("gen/facts.md")).is_some())
}

/// `events` (a container's event keys, at `indent`) ensuring `gen/facts.md`.
fn facts_events(event: &str) -> String {
    let stack = "[{ ensure_file: [gen/facts.md, Generated] }]";
    if event == "loop" { format!("loop: {{ until: \"true\", max: 1, gate: {stack} }}") } else { format!("{event}: {stack}") }
}

/// A nested list or group `box` whose `event` writes `gen/facts.md`, with
/// its child `inside` and the sibling `after` running `ok.md`.
fn container_root(group: bool, event: &str) -> String {
    let events = facts_events(event);
    let children = "[{ name: inside, prompt: ok.md }]";
    let task = if group { format!("group:\n      tasks: {children}\n      {events}") } else { format!("sequence: {children}\n    {events}") };
    format!("kind: sequence\nsequence:\n  - name: box\n    {task}\n  - name: after\n    prompt: ok.md\n")
}

/// R6-F1.2–.4: every event of a container reaches the task after it; only
/// its entry events reach its child.
macro_rules! container_event_turns {
    ($($name:ident: $group:expr, $event:expr, inside: $inside:expr;)*) => {$(
        #[test]
        fn $name() {
            let root = container_root($group, $event);
            assert!(turn_creates_facts(&root, "after"), "the sibling after the container reads its `{}`", $event);
            assert_eq!(turn_creates_facts(&root, "inside"), $inside, "the child's turn and the container's `{}`", $event);
        }
    )*};
}

container_event_turns! {
    a_nested_lists_initialize_reaches_its_child_and_its_sibling: false, "initialize", inside: true;
    a_nested_lists_start_reaches_its_child_and_its_sibling: false, "start", inside: true;
    a_nested_lists_success_reaches_only_its_sibling: false, "success", inside: false;
    a_nested_lists_blocked_reaches_only_its_sibling: false, "blocked", inside: false;
    a_nested_lists_failure_reaches_only_its_sibling: false, "failure", inside: false;
    a_nested_lists_cancelled_reaches_only_its_sibling: false, "cancelled", inside: false;
    a_nested_lists_finalize_reaches_only_its_sibling: false, "finalize", inside: false;
    a_nested_lists_loop_gate_reaches_only_its_sibling: false, "loop", inside: false;
    a_groups_initialize_reaches_its_leg_and_its_sibling: true, "initialize", inside: true;
    a_groups_start_reaches_its_leg_and_its_sibling: true, "start", inside: true;
    a_groups_success_reaches_only_its_sibling: true, "success", inside: false;
    a_groups_blocked_reaches_only_its_sibling: true, "blocked", inside: false;
    a_groups_failure_reaches_only_its_sibling: true, "failure", inside: false;
    a_groups_cancelled_reaches_only_its_sibling: true, "cancelled", inside: false;
    a_groups_finalize_reaches_only_its_sibling: true, "finalize", inside: false;
    a_groups_loop_gate_reaches_only_its_sibling: true, "loop", inside: false;
}

/// R6-F1.1: the root's `start` reaches every task's turn; its
/// `initialize` is the invocation's observation, not the walk's; its
/// completion events and loop gate fire after its tasks.
macro_rules! root_event_turns {
    ($($name:ident: $event:expr, $reaches:expr;)*) => {$(
        #[test]
        fn $name() {
            let root = format!("kind: sequence\n{}\nsequence:\n  - name: first\n    prompt: ok.md\n", facts_events($event));
            assert_eq!(turn_creates_facts(&root, "first"), $reaches);
        }
    )*};
}

root_event_turns! {
    a_root_start_reaches_the_first_tasks_turn: "start", true;
    a_root_initialize_is_left_to_the_invocations_observation: "initialize", false;
    a_root_success_does_not_reach_a_task: "success", false;
    a_root_finalize_does_not_reach_a_task: "finalize", false;
    a_root_loop_gate_does_not_reach_a_task: "loop", false;
}

/// What writes `gen/facts.md` before the readers: an earlier task, or the
/// root's `initialize` (declared on the session, as the CLI declares it).
#[derive(Clone, Copy, PartialEq)]
enum FactsWriter {
    Task,
    RootInitialize,
}

const FACTS_EXISTS: &str = "{{ file_exists('gen/facts.md') }}";

/// The walk of a root whose tasks (`tasks`, YAML list items at the list's
/// indentation) follow `writer`'s write of `gen/facts.md`.
fn check_after_facts_write(writer: FactsWriter, tasks: &str) -> SequenceCheck {
    check_after_facts_write_with(writer, tasks, &[])
}

/// [`check_after_facts_write`] with `files` beside the root.
fn check_after_facts_write_with(writer: FactsWriter, tasks: &str, files: &[(&str, &str)]) -> SequenceCheck {
    let dir = TempDir::new().unwrap();
    for (name, text) in files {
        write(dir.path(), name, text);
    }
    let writer_task = if writer == FactsWriter::Task {
        "  - name: writer\n    side_effect:\n      ensure_file: [gen/facts.md, Generated]\n"
    } else {
        ""
    };
    write(dir.path(), "seq.yaml", &format!("kind: sequence\nsequence:\n{writer_task}{tasks}"));
    write(dir.path(), "ok.md", "Do it.\n");
    let path = dir.path().join("seq.yaml");
    let source = load_sequence_fixture(&path.display().to_string()).unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), dir.path()).unwrap();
    let source_context = invocation.derive_composition_source(&source).unwrap();
    let compose_context = invocation.capture_launch_context(&ContextRequirements::for_document(&source.markdown));
    let session = darkmatter::markdown::compose::passive::PassiveSession::new();
    if writer == FactsWriter::RootInitialize {
        session.declare_initializer_write(
            &dir.path().join("gen/facts.md"),
            darkmatter::markdown::compose::passive::InitializerChange::CreatesIfAbsent,
            darkmatter::markdown::compose::passive::DeferralReason::CreatedAtLaunch { path: "gen/facts.md".into() },
        );
    }
    let check = check_sequence_tree(SequenceCheckRequest {
        source: &source,
        compose_context,
        invocation: &invocation,
        source_context: &source_context,
        caller_layers: None,
        launch_dir: Some(dir.path()),
        session: Some(&session), completion: crate::composition::CompletionCheck::Off, root_initialize_ran: true,
    });
    assert!(check.root_failures.is_empty(), "{:?}", messages(&check));
    check
}

/// A reader task `name` running `ok.md` with `with` (a YAML flow mapping).
fn reader(name: &str, with: &str) -> String {
    format!("  - name: {name}\n    prompt: ok.md\n    with: {with}\n")
}

/// A reader's name, its late `with:` keys, and the keys its approval
/// reference (what document discovery reads) holds as late.
type LateBinding = (String, Vec<String>, Vec<String>);

/// Each reader's [`LateBinding`], in task order.
fn late_bindings(check: &SequenceCheck) -> Vec<LateBinding> {
    check
        .tasks
        .iter()
        .filter(|task| task.site.name != "writer")
        .map(|task| {
            let reference = task.reference.as_ref().map(|reference| reference.deferred_with.clone()).unwrap_or_default();
            (task.site.name.clone(), task.with_late.clone(), reference)
        })
        .collect()
}

fn names(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_string()).collect()
}

/// R6-F2.1/.2/.4/.6: every evaluation of a `with:` value that reads a file
/// the run writes first is late by its own record, however often the same
/// text was evaluated before. A root `initialize` write is known before
/// approval, so the approval reference holds the value as late too; an
/// earlier task's write only at the task's turn, so approval keeps its own
/// observation (the file absent).
macro_rules! repeated_binding_cases {
    ($($name:ident: $writer:expr, $tasks:expr, late: [$(($task:literal, [$($late:literal),*], [$($approval:literal),*])),* $(,)?];)*) => {$(
        #[test]
        fn $name() {
            let check = check_after_facts_write($writer, &$tasks);
            let expected: Vec<LateBinding> =
                vec![$(($task.to_string(), names(&[$($late),*]), names(&[$($approval),*]))),*];
            assert_eq!(late_bindings(&check), expected);
        }
    )*};
}

repeated_binding_cases! {
    two_tasks_binding_one_expression_after_a_task_write_are_both_late_at_their_turn: FactsWriter::Task,
        format!("{}{}", reader("first", &format!("{{ ready: \"{FACTS_EXISTS}\" }}")), reader("second", &format!("{{ ready: \"{FACTS_EXISTS}\" }}"))),
        late: [("first", ["ready"], []), ("second", ["ready"], [])];
    a_renamed_receiving_field_is_late_too: FactsWriter::Task,
        format!("{}{}", reader("first", &format!("{{ ready: \"{FACTS_EXISTS}\" }}")), reader("second", &format!("{{ done: \"{FACTS_EXISTS}\" }}"))),
        late: [("first", ["ready"], []), ("second", ["done"], [])];
    a_second_binding_in_parentheses_is_late_too: FactsWriter::Task,
        format!("{}{}", reader("first", &format!("{{ ready: \"{FACTS_EXISTS}\" }}")), reader("second", "{ ready: \"{{ (file_exists('gen/facts.md')) }}\" }")),
        late: [("first", ["ready"], []), ("second", ["ready"], [])];
    a_second_binding_of_an_unrelated_path_stays_evaluated: FactsWriter::Task,
        format!("{}{}", reader("first", &format!("{{ ready: \"{FACTS_EXISTS}\" }}")), reader("second", "{ ready: \"{{ file_exists('gen/other.md') }}\" }")),
        late: [("first", ["ready"], []), ("second", [], [])];
    two_bindings_in_one_task_after_a_task_write_are_both_late: FactsWriter::Task,
        reader("both", &format!("{{ other: \"{FACTS_EXISTS}\", ready: \"{FACTS_EXISTS}\" }}")),
        late: [("both", ["other", "ready"], [])];
    two_tasks_binding_one_expression_after_a_root_initialize_write_are_both_late: FactsWriter::RootInitialize,
        format!("{}{}", reader("first", &format!("{{ ready: \"{FACTS_EXISTS}\" }}")), reader("second", &format!("{{ ready: \"{FACTS_EXISTS}\" }}"))),
        late: [("first", ["ready"], ["ready"]), ("second", ["ready"], ["ready"])];
    two_bindings_in_one_task_after_a_root_initialize_write_are_both_late: FactsWriter::RootInitialize,
        reader("both", &format!("{{ other: \"{FACTS_EXISTS}\", ready: \"{FACTS_EXISTS}\" }}")),
        late: [("both", ["other", "ready"], ["other", "ready"])];
    a_root_initialize_write_of_an_unrelated_path_leaves_the_bindings_evaluated: FactsWriter::RootInitialize,
        format!("{}{}", reader("first", "{ ready: \"{{ file_exists('gen/other.md') }}\" }"), reader("second", "{ ready: \"{{ file_exists('gen/other.md') }}\" }")),
        late: [("first", [], []), ("second", [], [])];
}

/// Each task's predicted `agent`, as `static <value>` or `launch`.
fn predicted_agents(check: &SequenceCheck) -> Vec<String> {
    check
        .tasks
        .iter()
        .filter(|task| task.site.name != "writer")
        .map(|task| match task.provider.as_ref().map(|prediction| &prediction.agent) {
            Some(super::providers::HintState::Static { value, .. }) => format!("static {value}"),
            Some(super::providers::HintState::DecidedAtLaunch { .. }) => "launch".to_string(),
            other => format!("{other:?}"),
        })
        .collect()
}

const GOOSE_IF_FACTS: &str = "{{ file_exists('gen/facts.md') ? 'goose' : 'nope' }}";

/// R6-F2.5: an `agent` that reads a file the root's `initialize` writes is
/// decided at launch at every occurrence, as a `with:` value or a prompt
/// document's own; one an earlier task writes keeps its pre-flight value,
/// which the real run's selection judges before any task runs.
macro_rules! repeated_agent_cases {
    ($($name:ident: $writer:expr, $files:expr, $tasks:expr, [$($agent:literal),*];)*) => {$(
        #[test]
        fn $name() {
            let check = check_after_facts_write_with($writer, &$tasks, $files);
            assert_eq!(predicted_agents(&check), [$($agent),*]);
        }
    )*};
}

const AGENT_DOCUMENT: &[(&str, &str)] = &[("agent.md", "---\nagent: \"{{ file_exists('gen/facts.md') ? 'goose' : 'nope' }}\"\n---\nDo it.\n")];
const DOCUMENT_TASKS: &str = "  - name: first\n    prompt: agent.md\n  - name: second\n    prompt: agent.md\n";

fn with_agent() -> String {
    format!("{}{}", reader("first", &format!("{{ agent: \"{GOOSE_IF_FACTS}\" }}")), reader("second", &format!("{{ agent: \"{GOOSE_IF_FACTS}\" }}")))
}

repeated_agent_cases! {
    a_with_agent_reading_a_root_initialize_write_is_decided_at_launch_at_every_occurrence:
        FactsWriter::RootInitialize, &[], with_agent(), ["launch", "launch"];
    a_document_agent_reading_a_root_initialize_write_is_decided_at_launch_at_every_occurrence:
        FactsWriter::RootInitialize, AGENT_DOCUMENT, DOCUMENT_TASKS, ["launch", "launch"];
    a_with_agent_reading_a_task_write_keeps_its_preflight_value:
        FactsWriter::Task, &[], with_agent(), ["static \"nope\"", "static \"nope\""];
    a_document_agent_reading_a_task_write_keeps_its_preflight_value:
        FactsWriter::Task, AGENT_DOCUMENT, DOCUMENT_TASKS, ["static \"nope\"", "static \"nope\""];
}

/// Whether the turn `task` (by name) reads in the walk of `root`, beside
/// `files`, holds `gen/facts.md` as changed at launch: created if absent,
/// or rewritten if it exists ([`PassiveSession::initializer_changes`]).
///
/// [`PassiveSession::initializer_changes`]: darkmatter::markdown::compose::passive::PassiveSession::initializer_changes
fn turn_changes_facts(root: &str, files: &[(&str, &str)], task: &str) -> bool {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("gen")).unwrap();
    write(dir.path(), "seq.yaml", root);
    write(dir.path(), "ok.md", "Do it.\n");
    for (name, text) in files {
        write(dir.path(), name, text);
    }
    let check = check(dir.path(), "seq.yaml");
    assert!(check.root_failures.is_empty(), "{:?}", messages(&check));
    assert!(check.tasks.iter().all(|task| task.failures.is_empty()), "{:?}", messages(&check));
    let task = check.tasks.iter().find(|candidate| candidate.site.name == task).unwrap();
    task.turn_writes.as_ref().is_some_and(|turn| turn.initializer_changes(&dir.path().join("gen/facts.md")).is_some())
}

/// Each verb that writes a file, with the existing `gen/facts.md` it needs
/// (a frontmatter verb refuses an absent file).
const WRITING_VERBS: &[(&str, Option<&str>)] = &[
    ("ensure_file: [gen/facts.md, Generated]", None),
    ("append_line: [gen/facts.md, Generated]", None),
    ("append_jsonl: [gen/facts.md, \"{{ {row: 1} }}\"]", None),
    ("set_frontmatter: [gen/facts.md, ready, true]", Some("---\nready: false\n---\n")),
    ("merge_frontmatter: [gen/facts.md, \"{{ {ready: true} }}\"]", Some("---\nready: false\n---\n")),
    ("delete_frontmatter: [gen/facts.md, ready]", Some("---\nready: false\n---\n")),
];

/// R6-F1 sweep: every writing verb in a container's entry event reaches
/// its child, and in its completion event the sibling after it only.
#[test]
fn every_writing_verb_in_a_container_event_reaches_its_boundary() {
    for (verb, existing) in WRITING_VERBS {
        let files: Vec<(&str, &str)> = existing.iter().map(|text| ("gen/facts.md", *text)).collect();
        for group in [false, true] {
            let children = "[{ name: inside, prompt: ok.md }]";
            for (event, inside) in [("start", true), ("success", false)] {
                let events = format!("{event}: [{{ {verb} }}]");
                let task = if group { format!("group:\n      tasks: {children}\n      {events}") } else { format!("sequence: {children}\n    {events}") };
                let root = format!("sequence:\n  - name: box\n    {task}\n  - name: after\n    prompt: ok.md\n");
                assert!(turn_changes_facts(&root, &files, "after"), "`{verb}` in `{event}` (group: {group}) reaches the sibling");
                assert_eq!(turn_changes_facts(&root, &files, "inside"), inside, "`{verb}` in `{event}` (group: {group}) and the child");
            }
        }
    }
}

/// R6-F1 sweep: a whole referenced Markdown sequence document's own events
/// are its container's: `start` reaches its child, `success` only the
/// sibling after it.
#[test]
fn a_referenced_markdown_sequences_events_reach_their_boundaries() {
    let root = "kind: sequence\nsequence:\n  - name: box\n    sequence: child.md\n  - name: after\n    prompt: ok.md\n";
    for (event, inside) in [("initialize", true), ("start", true), ("success", false), ("finalize", false)] {
        let child = format!(
            "---\n{event}: [{{ ensure_file: [gen/facts.md, Generated] }}]\nsequence: [inside]\n---\nDo it.\n"
        );
        let files = [("child.md", child.as_str())];
        assert!(turn_changes_facts(root, &files, "after"), "the referenced document's `{event}` reaches the sibling");
        assert_eq!(turn_changes_facts(root, &files, "inside"), inside, "the referenced document's `{event}` and its child");
    }
}

/// R6-F1 sweep: an outer container's entry events reach the children of a
/// container nested in it.
#[test]
fn an_outer_containers_entry_events_reach_a_nested_containers_child() {
    let start = "start: [{ ensure_file: [gen/facts.md, Generated] }]";
    let inner = "[{ name: inner, sequence: [{ name: deep, prompt: ok.md }] }]";
    for outer in [format!("group:\n      tasks: {inner}\n      {start}"), format!("sequence: {inner}\n    {start}")] {
        let root = format!("kind: sequence\nsequence:\n  - name: outer\n    {outer}\n");
        assert!(turn_changes_facts(&root, &[], "deep"), "`{outer}`'s `start` reaches a nested child");
    }
}

/// A group's legs are walked in declaration order and each leg reads the
/// legs before it: a leg's write may or may not have landed when its
/// sibling reads, so the later reader is left to the run rather than judged
/// on the file as it was. An earlier leg never reads a later one's.
#[test]
fn a_group_leg_reads_the_writes_of_the_legs_before_it() {
    let root = "kind: sequence\nsequence:\n  - name: box\n    group:\n      tasks:\n        - { name: first, prompt: ok.md }\n        - { name: writer, side_effect: { ensure_file: [gen/facts.md, Generated] } }\n        - { name: last, prompt: ok.md }\n";
    assert!(!turn_changes_facts(root, &[], "first"));
    assert!(turn_changes_facts(root, &[], "last"));
}

#[test]
fn nested_body_preview_mode_requires_an_admitted_registration() {
    use crate::composition::CompositionMode;

    let child = ("child.md", "---\nprompt: 'Rewrite the body'\nrows: [{name: body}]\n---\nBody.\n");
    for (start, expected_mode, expected_refusal) in [
        ("'echo {{ err.message }}'", CompositionMode::ChainedDocument, true),
        ("'echo start'", CompositionMode::InlineFrontmatterPrompt, false),
    ] {
        let seq = format!("kind: sequence
sequence:
  - {{name: reader, sequence: './child.md -> rows'}}
  - name: registering
    group:
      start: [{{shell: {start}}}]
      tasks: [{{name: writer, prompt: ./child.md}}]
");
        let checked = check_files(&[("seq.yaml", &seq), child]);
        let body = checked.tasks.iter().find(|task| task.site.name == "body").unwrap();
        assert_eq!(body.prompt_mode, Some(expected_mode), "{:#?}", checked.tasks);
        let container = checked.tasks.iter().find(|task| task.site.name == "registering").unwrap();
        assert_eq!(!container.failures.is_empty(), expected_refusal, "{:#?}", container.failures);
        let writer = checked.tasks.iter().find(|task| task.site.name == "writer").unwrap();
        assert!(writer.prompt.as_ref().is_some_and(|path| path.ends_with("child.md")));
    }
}

#[test]
fn cached_prompt_does_not_admit_an_occurrence_in_its_own_ancestry() {
    let seq = "kind: sequence
sequence:
  - {name: register, prompt: ./child.md}
  - {name: selected, sequence: './child.md -> rows'}
";
    let child = "---
prompt: Rewrite
rows:
  - {name: recursive, prompt: ./child.md}
  - {name: independent, prompt: ./ok.md}
---
Before.
";
    let check = check_files(&[("seq.yaml", seq), ("child.md", child), OK]);
    let [registered, _, recursive, independent] = check.tasks.as_slice() else {
        panic!("unexpected task walk: {:#?}", check.tasks);
    };
    assert!(registered.prompt.as_ref().is_some_and(|path| path.ends_with("child.md")));
    assert!(registered.failures.is_empty());
    assert!(recursive.prompt.is_none());
    assert!(matches!(recursive.failures.as_slice(), [failure]
        if matches!(failure.error, CompositionError::SequenceReferenceCycle { .. })));
    assert!(independent.prompt.as_ref().is_some_and(|path| path.ends_with("ok.md")));
    assert!(independent.failures.is_empty());
}

#[test]
fn a_refused_row_does_not_promote_later_event_preparation_to_first() {
    let seq = "kind: sequence
sequence:
  - name: enclosing
    $state: {needed: 'string(required)'}
    sequence:
      - {name: failed}
      - name: registering
        needed: yes
        group:
          start: [{shell: '{{ \"echo\" }} hello'}]
          tasks: [{name: writer, prompt: ./child.md}]
  - {name: reader, sequence: './child.md -> rows'}
";
    let child = ("child.md", "---\nprompt: Rewrite\nrows: [{name: body}]\n---\nBefore.\n");
    let first = seq.replace("      - {name: failed}\n", "");
    for (seq, mode) in [
        (seq, crate::composition::CompositionMode::ChainedDocument),
        (first.as_str(), crate::composition::CompositionMode::InlineFrontmatterPrompt),
    ] {
        let checked = check_files(&[("seq.yaml", seq), child]);
        let registering = checked.tasks.iter().find(|task| task.site.name == "registering").unwrap();
        match mode {
            crate::composition::CompositionMode::ChainedDocument => {
                assert!(matches!(registering.failures.as_slice(), [failure]
                    if matches!(failure.error, CompositionError::SequenceShellResolution { .. })), "{:#?}", checked.tasks);
            }
            crate::composition::CompositionMode::InlineFrontmatterPrompt => {
                assert!(registering.failures.is_empty(), "{:#?}", registering.failures);
            }
        }
        let body = checked.tasks.iter().find(|task| task.site.name == "body").unwrap();
        assert_eq!(body.prompt_mode, Some(mode));
    }
}

#[test]
fn a_refused_root_row_preserves_the_following_groups_authored_position() {
    let seq = "kind: sequence
sequence:
  - null
  - name: registering
    group:
      start: [{shell: '{{ \"echo\" }} hello'}]
      tasks: [{name: writer, prompt: ./child.md}]
  - {name: reader, sequence: './child.md -> rows'}
";
    let child = ("child.md", "---\nprompt: Rewrite\nrows: [{name: body}]\n---\nBefore.\n");
    let checked = check_files(&[("seq.yaml", seq), child]);
    let registering = checked.tasks.iter().find(|task| task.site.name == "registering").unwrap();
    assert!(matches!(registering.failures.as_slice(), [failure]
        if matches!(failure.error, CompositionError::SequenceShellResolution { .. })), "{:#?}", checked.tasks);
    let body = checked.tasks.iter().find(|task| task.site.name == "body").unwrap();
    assert_eq!(body.prompt_mode, Some(crate::composition::CompositionMode::ChainedDocument));
}

#[test]
fn successful_root_reference_records_the_observed_rows() {
    let authored = "{kind: 'sequence', sequence: [{name: 'step', prompt: './ok.md', wth: {},}],}\n";
    let dir = TempDir::new().unwrap();
    let path = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    for (name, text) in [OK, ("seq.md", "---\nsequence: ./steps.json5\n---\n"), ("steps.json5", authored)] {
        write(&path, name, text);
    }
    let check = check(&path, "seq.md");
    let [file] = check.files.as_slice() else { panic!("unexpected file observations: {:?}", check.files) };
    assert_eq!(file.file_name().unwrap(), "steps.json5");
    let observed = check.document(file).expect("the successful root reference retains its parse");
    assert_eq!(observed.text, authored);
    assert_eq!(observed.value["sequence"][0]["wth"], serde_json::json!({}));
    assert_eq!(check.tasks.len(), 1);
    assert_eq!(check.tasks[0].site.authored(), (file.as_path(), "sequence[0]"));
}

/// A dry run types a placeholder from the `$schema` of the document that
/// authored its command, also when that document is a referenced sequence
/// file and the command sits in an inline list there.
#[test]
fn shell_schema_owner_dry_run_uses_the_document_declaration() {
    const INNER: &str = "echo inner {{ input }}";

    let dir = TempDir::new().unwrap();
    let path = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    fs::create_dir(path.join("sub")).unwrap();
    write(&path, "input.md", "input\n");
    let input = path.join("input.md");
    write(&path, "root.yaml", &format!(
        "kind: sequence\n$schema:\n  input: string(required)\ninput: '{}'\nsequence:\n  - name: first\n    shell: \"echo first\"\n  - name: nested\n    sequence: ./sub/nested.yaml\n",
        input.display(),
    ));
    write(&path, "sub/nested.yaml", &format!(
        "kind: sequence\n$schema:\n  input: file(required)\nsequence:\n  - name: inline\n    sequence:\n      - name: inner\n        shell: \"{INNER}\"\n",
    ));

    let check = check(&path, "root.yaml");
    assert!(check.root_failures.is_empty(), "{:#?}", messages(&check));
    assert_rows(&check, &[
        "tasks[0] first sequence[0] root.yaml",
        "tasks[1] nested sequence[1] root.yaml",
        "tasks[1].sequence[0] inline sequence[0] nested.yaml",
        "tasks[1].sequence[0].sequence[0] inner sequence[0].sequence[0] nested.yaml",
    ]);

    let nested = path.join("sub").join("nested.yaml");
    let candidate = check.template_candidates.iter()
        .find(|candidate| candidate.authored() == Some(INNER))
        .unwrap_or_else(|| panic!("no candidate for `{INNER}`: {:#?}", check.template_candidates));
    assert_eq!(biscuit_file::canonicalize_simplified(&candidate.site.source_file).unwrap(), nested);
    assert!(
        matches!(&candidate.site.origin, darkmatter::markdown::compose::shell_expansion::ShellCommandOrigin::Frontmatter { key, .. }
            if key == "sequence[0].sequence[0].shell"),
        "{:?}", candidate.site,
    );
    let template = candidate.template.as_ref().expect("the command parses as a template");
    let [hole] = template.placeholders().collect::<Vec<_>>()[..] else { panic!("one hole: {template:#?}") };
    assert_eq!(hole.expression, "input");
    assert_eq!(
        hole.typing.approval.text(), "file",
        "`{INNER}` in {} is typed by that file's `$schema` (`input: file(required)`)", nested.display(),
    );
}
