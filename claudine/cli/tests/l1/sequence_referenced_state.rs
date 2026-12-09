//! A called sequence keeps its own authored frontmatter. The caller's live
//! values (authored, inherited, or written at run time) fill only the keys the
//! child leaves unset or null, and never a key the caller's schema isolates. A
//! call's `with:` forces a value and an invocation setter outranks both, even
//! for an isolated key. A child's own `isolated` marker governs what it sends
//! to its children, not what it receives. A root `sequence:` file reference is
//! a call like any other. The child's events and rows read the resulting
//! prepared state.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

/// Writes each `(name, contents)` file (creating its folders) into a private
/// workspace, runs `root` as a sequence with `extra` arguments, and returns
/// stdout, stderr, and the exit code.
fn run_sequence(root: &str, files: &[(&str, &str)], extra: &[&str]) -> (String, String, i32) {
    let fixture = CliProcessFixture::named("sequence-referenced-state");
    run_sequence_in(&fixture, root, files, extra)
}

fn run_sequence_in(fixture: &CliProcessFixture, root: &str, files: &[(&str, &str)], extra: &[&str]) -> (String, String, i32) {
    // Rows run a templated `echo`, which Windows has no program for.
    #[cfg(feature = "test-fixtures")]
    fixture.install_echo();
    crate::common::write_shell_permissions(fixture.home(), "prefix echo\n");
    for (name, contents) in files {
        let path = fixture.cwd().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    let output = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(["sequence", "--goose", "--yolo", "--silent"]).args(extra)
        .arg(fixture.cwd().join(root)).assert().get_output().clone();
    assert!(!fixture.audio_spool().exists());
    (strip_ansi(&String::from_utf8_lossy(&output.stdout)),
     strip_ansi(&String::from_utf8_lossy(&output.stderr)), output.status.code().unwrap_or(-1))
}

macro_rules! referenced_state {
    ($name:ident, root: $root:literal, files: [$(($file:literal, $contents:expr)),* $(,)?], $(args: [$($arg:literal),*],)? expected: $expected:literal) => {
        #[test]
        fn $name() {
            let (stdout, stderr, code) = run_sequence($root, &[$(($file, $contents)),*], &[$($($arg),*)?]);
            assert_eq!(code, 0, "{stderr}\n{stdout}");
            assert_eq!(stdout.trim(), $expected, "{stderr}");
        }
    };
}

/// The reviewer's `child.yaml`: a property beside the event that reads it.
const EMPTY_CHILD: &str = "kind: sequence\nlocal_value: child-value\nstart: [{ stdout: \"{{ local_value }}\" }]\nsequence: []\n";

referenced_state!(direct_root_sequence_reads_its_own_property,
    root: "child.yaml",
    files: [("child.yaml", EMPTY_CHILD)],
    expected: "child-value");

referenced_state!(inline_nested_sequence_reads_its_authoring_root_property,
    root: "root.yaml",
    files: [("root.yaml", "kind: sequence\nlocal_value: root-value\nsequence:\n  - name: nested\n    sequence: []\n    start: [{ stdout: \"{{ local_value }}\" }]\n")],
    expected: "root-value");

referenced_state!(referenced_yaml_sequence_reads_a_target_only_property,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nsequence: [{ name: child, sequence: child.yaml }]\n"),
        ("child.yaml", EMPTY_CHILD),
    ],
    expected: "child-value");

referenced_state!(referenced_markdown_sequence_keeps_its_isolated_value,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.md }]\n"),
        ("child.md", "---\n$schema: { local_value: 'string(isolated)' }\nlocal_value: child-value\nstart: [{ stdout: \"{{ local_value }}\" }]\nsequence: []\n---\nReview {{ seq.name }}.\n"),
    ],
    expected: "child-value");

fn assert_root_prints(files: &[(&str, &str)], expected: &str) {
    let (stdout, stderr, code) = run_sequence("root.yaml", files, &[]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    assert_eq!(stdout.trim(), expected, "{stderr}");
}

/// Runs `files` with the `authors` text cut out of the document that wrote
/// it, so that document leaves the key unset.
fn assert_root_prints_without(files: &[(&str, &str)], authors: &str, expected: &str) {
    let unset: Vec<(&str, String)> = files.iter().map(|(name, contents)| (*name, contents.replace(authors, ""))).collect();
    assert!(unset.iter().zip(files).any(|((_, cut), (_, written))| cut != written), "no file authors `{authors}`");
    let files: Vec<(&str, &str)> = unset.iter().map(|(name, contents)| (*name, contents.as_str())).collect();
    assert_root_prints(&files, expected);
}

/// One route to a called document, run twice: as written the child keeps the
/// value it authors (`authors` is that text), and with it removed the child
/// reads the caller's value.
macro_rules! authored_then_inherited {
    ($kept:ident, $inherited:ident, files: [$(($file:literal, $contents:expr)),* $(,)?], authors: $authors:literal, expected: ($own:literal, $callers:literal)) => {
        #[test]
        fn $kept() {
            assert_root_prints(&[$(($file, $contents)),*], $own);
        }

        #[test]
        fn $inherited() {
            assert_root_prints_without(&[$(($file, $contents)),*], $authors, $callers);
        }
    };
}

const CALLING_ROOT: &str = "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.yaml }]\n";

authored_then_inherited!(referenced_yaml_sequence_keeps_its_authored_value, referenced_yaml_sequence_inherits_an_unset_value,
    files: [("root.yaml", CALLING_ROOT), ("child.yaml", EMPTY_CHILD)],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

authored_then_inherited!(referenced_json_sequence_keeps_its_authored_value, referenced_json_sequence_inherits_an_unset_value,
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.json }]\n"),
        ("child.json", r#"{"kind":"sequence","local_value":"child-value","start":[{"stdout":"{{ local_value }}"}],"sequence":[]}"#),
    ],
    authors: r#""local_value":"child-value","#,
    expected: ("child-value", "caller-value"));

authored_then_inherited!(referenced_json5_sequence_keeps_its_authored_value, referenced_json5_sequence_inherits_an_unset_value,
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.json5 }]\n"),
        ("child.json5", "{ kind: 'sequence', local_value: 'child-value', start: [{ stdout: '{{ local_value }}' }], sequence: [] }"),
    ],
    authors: "local_value: 'child-value', ",
    expected: ("child-value", "caller-value"));

authored_then_inherited!(referenced_sequence_in_a_group_leg_keeps_its_authored_value, referenced_sequence_in_a_group_leg_inherits_an_unset_value,
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence:\n  - name: checks\n    group:\n      name: checks\n      tasks: [{ name: leg, sequence: child.yaml }]\n"),
        ("child.yaml", EMPTY_CHILD),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

authored_then_inherited!(external_task_sequence_keeps_its_authored_value, external_task_sequence_inherits_an_unset_value,
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, task: task.yaml }]\n"),
        ("task.yaml", "kind: task\nsequence: child.yaml\n"),
        ("child.yaml", EMPTY_CHILD),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

authored_then_inherited!(referenced_sequence_initialize_reads_its_authored_property, referenced_sequence_initialize_inherits_an_unset_property,
    files: [
        ("root.yaml", CALLING_ROOT),
        ("child.yaml", "kind: sequence\nlocal_value: child-value\ninitialize: [{ stdout: \"{{ local_value }}\" }]\nsequence: []\n"),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

authored_then_inherited!(referenced_sequence_finalize_reads_its_authored_property, referenced_sequence_finalize_inherits_an_unset_property,
    files: [
        ("root.yaml", CALLING_ROOT),
        ("child.yaml", "kind: sequence\nlocal_value: child-value\nfinalize: [{ stdout: \"{{ local_value }}\" }]\nsequence: []\n"),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

authored_then_inherited!(referenced_sequence_condition_reads_its_authored_property, referenced_sequence_condition_inherits_an_unset_property,
    files: [
        ("root.yaml", CALLING_ROOT),
        ("child.yaml", "kind: sequence\nlocal_value: child-value\nstart:\n  - when: \"local_value == 'caller-value'\"\n    then: [{ stdout: true-branch }]\n    else: [{ stdout: false-branch }]\nsequence: []\n"),
    ],
    authors: "local_value: child-value\n",
    expected: ("false-branch", "true-branch"));

authored_then_inherited!(referenced_sequence_runtime_set_copies_its_authored_property, referenced_sequence_runtime_set_copies_an_inherited_property,
    files: [
        ("root.yaml", CALLING_ROOT),
        ("child.yaml", "kind: sequence\nlocal_value: child-value\nstart:\n  - set: { copied: \"{{ local_value }}\" }\n  - stdout: \"{{ copied }}\"\nsequence: []\n"),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

authored_then_inherited!(referenced_sequence_children_read_its_authored_property, referenced_sequence_children_inherit_an_unset_property,
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.yaml }]\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\n"),
        ("child.yaml", "kind: sequence\nlocal_value: child-value\nsequence:\n  - { name: leaf, shell: \"echo {{ local_value }}\" }\n"),
    ],
    authors: "local_value: child-value\n",
    expected: (r#"[["child-value"]]"#, r#"[["caller-value"]]"#));

authored_then_inherited!(inline_sequence_inside_a_called_document_reads_that_documents_authored_value, inline_sequence_inside_a_called_document_inherits_the_callers_value,
    files: [
        ("root.yaml", CALLING_ROOT),
        ("child.yaml", "kind: sequence\nlocal_value: child-value\nsequence:\n  - name: inner\n    sequence: []\n    start: [{ stdout: \"{{ local_value }}\" }]\n"),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

referenced_state!(called_sequence_reads_caller_only_properties,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\ncaller_only: caller-value\nsequence: [{ name: child, sequence: child.yaml }]\n"),
        ("child.yaml", "kind: sequence\nstart: [{ stdout: \"[{{ caller_only }}]\" }]\nsequence: []\n"),
    ],
    expected: "[caller-value]");

referenced_state!(a_calls_with_forces_the_callers_value_over_the_referenced_property,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.yaml, with: { local_value: \"{{ local_value }}\" } }]\n"),
        ("child.yaml", EMPTY_CHILD),
    ],
    expected: "caller-value");

referenced_state!(invocation_setter_outranks_the_referenced_property,
    root: "root.yaml",
    files: [("root.yaml", CALLING_ROOT), ("child.yaml", EMPTY_CHILD)],
    args: ["--set", r#"{"local_value":"setter-value"}"#],
    expected: "setter-value");

authored_then_inherited!(referenced_property_outranks_a_caller_runtime_mutation, caller_runtime_mutation_fills_an_unset_referenced_property,
    files: [
        ("root.yaml", "kind: sequence\nsequence:\n  - { name: change, side_effect: { set: { local_value: mutated-value } } }\n  - { name: child, sequence: child.yaml }\n"),
        ("child.yaml", EMPTY_CHILD),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "mutated-value"));

authored_then_inherited!(referenced_sequence_mutation_of_its_authored_value_reaches_the_caller, referenced_sequence_mutation_of_an_inherited_value_reaches_the_caller,
    files: [
        ("root.yaml", "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.yaml }]\nsuccess: [{ stdout: \"{{ copied }}\" }]\n"),
        ("child.yaml", "kind: sequence\nlocal_value: child-value\nstart: [{ set: { copied: \"{{ local_value }}\" } }]\nsequence: []\n"),
    ],
    authors: "local_value: child-value\n",
    expected: ("child-value", "caller-value"));

mod child_scope {
    use super::*;

    const ROOT: &str = "kind: sequence\n$schema: { guarded: 'string(isolated)' }\nguarded: parent\ntopic: parent\n";
    const EVENTS: &str = "initialize: [{ stdout: 'INIT [{{ guarded }}] {{ topic }}' }]\nstart: [{ stdout: 'START [{{ guarded }}] {{ topic }}' }]\nsuccess: [{ stdout: 'SUCCESS [{{ guarded }}] {{ topic }}' }]\nfinalize: [{ stdout: 'FINAL [{{ guarded }}] {{ topic }}' }]\nsequence: []\n";

    fn indent(block: &str, prefix: &str) -> String {
        block.lines().map(|line| format!("{prefix}{line}\n")).collect()
    }

    fn child_options(referenced: bool, body: &str) -> &str {
        if referenced { "sequence: child.yaml\n" } else { body }
    }

    /// `expected_guarded` is what the child reads for the key the root's
    /// schema isolates: nothing, unless the call's `with:` or an invocation
    /// setter supplies it.
    fn run_events(referenced: bool, route: &str, root_setup: &str, explicit: bool, args: &[&str], expected_guarded: &str) {
        let with = if explicit { "with: { topic: inner, guarded: explicit }" } else { "with: { topic: inner }" };
        let child = format!("{with}\n{}", child_options(referenced, EVENTS));
        let (rows, outer) = match route {
            "root" => (format!("  - name: child\n{}", indent(&child, "    ")), String::new()),
            "group" => (format!("  - name: group\n    group:\n      tasks:\n        - name: child\n{}", indent(&child, "          ")), String::new()),
            "task" => ("  - name: task\n    task: outer.yaml\n".into(), format!("kind: task\n{child}")),
            "inline" => (format!("  - name: outer\n    sequence:\n      - name: child\n{}", indent(&child, "        ")), String::new()),
            "referenced" => ("  - name: outer\n    sequence: outer.yaml\n".into(), format!("kind: sequence\nsequence:\n  - name: child\n{}", indent(&child, "    "))),
            _ => unreachable!(),
        };
        let root = format!("{ROOT}{root_setup}sequence:\n{rows}finalize: [{{ stdout: 'ROOT {{{{ topic }}}}' }}]\n");
        let (stdout, stderr, code) = run_sequence("root.yaml", &[
            ("root.yaml", &root), ("child.yaml", &format!("kind: sequence\n{EVENTS}")), ("outer.yaml", &outer),
        ], args);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        let expected = format!("INIT [{expected_guarded}] inner\nSTART [{expected_guarded}] inner\nSUCCESS [{expected_guarded}] inner\nFINAL [{expected_guarded}] inner\nROOT parent");
        assert_eq!(stdout.trim(), expected, "{stderr}");
    }

    macro_rules! event_route {
        ($inline:ident, $reference:ident, $route:literal, $setup:expr, $explicit:expr, $args:expr, $guarded:literal) => {
            #[test]
            fn $inline() { run_events(false, $route, $setup, $explicit, $args, $guarded); }
            #[test]
            fn $reference() { run_events(true, $route, $setup, $explicit, $args, $guarded); }
        };
    }

    event_route!(inline_authored, referenced_authored, "root", "", false, &[], "");
    // An invocation setter reaches every document, past the sender's isolation
    // and over the call's `with:`.
    event_route!(inline_cli_setter_reaches_the_child, referenced_cli_setter_reaches_the_child, "root", "", false, &["guarded=cli"], "cli");
    event_route!(inline_cli_setter_outranks_explicit, referenced_cli_setter_outranks_explicit, "root", "", true, &["guarded=cli"], "cli");
    event_route!(inline_runtime, referenced_runtime, "root", "initialize: [{ set: { guarded: runtime } }]\n", false, &[], "");
    event_route!(inline_explicit, referenced_explicit, "root", "", true, &[], "explicit");
    event_route!(inline_group_leg, referenced_group_leg, "group", "", false, &[], "");
    event_route!(inline_task_file, referenced_task_file, "task", "", false, &[], "");
    event_route!(inline_inside_inline, referenced_inside_inline, "inline", "", false, &[], "");
    event_route!(inline_inside_reference, referenced_inside_reference, "referenced", "", false, &[], "");

    fn run_child(fixture: &CliProcessFixture, referenced: bool, input: &str, body: &str) -> (String, String, i32) {
        let task = format!("{input}{}", child_options(referenced, body));
        let root = format!("{ROOT}sequence:\n  - name: child\n{}finalize: [{{ stdout: 'ROOT {{{{ topic }}}}' }}]\n", indent(&task, "    "));
        run_sequence_in(fixture, "root.yaml", &[("root.yaml", &root), ("child.yaml", &format!("kind: sequence\n{body}"))], &[])
    }

    fn guards_and_writes(referenced: bool) {
        let fixture = CliProcessFixture::named("sequence-child-guards-and-writes");
        let body = "initialize: [{ set: { copied: '{{ topic }}' } }]\nstart: [{ stdout: 'COPIED {{ copied }}' }]\nsequence:\n  - name: guarded\n    when: guarded != null\n    side_effect: { append_line: [ran.trace, unexpected] }\n  - name: allowed\n    when: topic == 'inner' && copied == 'inner'\n    side_effect: { append_line: [ran.trace, inner] }\n  - name: publish\n    side_effect: { set: { topic: published } }\n";
        let (stdout, stderr, code) = run_child(&fixture, referenced, "with: { topic: inner }\n", body);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), "COPIED inner\nROOT published", "{stderr}");
        assert_eq!(fs::read_to_string(fixture.cwd().join("ran.trace")).unwrap().trim(), "inner");
    }

    #[test]
    fn inline_guards_and_writes() { guards_and_writes(false); }

    #[test]
    fn referenced_guards_and_writes() { guards_and_writes(true); }

    fn loop_state(referenced: bool) {
        let fixture = CliProcessFixture::named("sequence-child-loop-state");
        let body = "loop:\n  max: '{{ passes }}'\n  until: topic == 'inner' && stopped == true\n  gate: [{ stdout: 'GATE {{ topic }} {{ stopped }}' }]\nstart: [{ stdout: 'PASS {{ topic }}' }]\nfinalize: [{ set: { stopped: true } }]\nsequence: []\n";
        let (stdout, stderr, code) = run_child(&fixture, referenced, "with: { topic: inner, passes: 2 }\n", body);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), "PASS inner\nGATE inner true\nROOT parent", "{stderr}");
    }

    #[test]
    fn inline_loop_state() { loop_state(false); }

    #[test]
    fn referenced_loop_state() { loop_state(true); }

    fn guarded_rows(referenced: bool) {
        let fixture = CliProcessFixture::named("sequence-child-guarded-rows");
        let body = "sequence:\n  - {name: forbidden, when: 'guarded != null', side_effect: {append_line: [ran.trace, unexpected]}}\n  - {name: allowed, when: 'topic == \"parent\"', side_effect: {append_line: [ran.trace, expected]}}\n";
        let (stdout, stderr, code) = run_child(&fixture, referenced, "", body);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), "ROOT parent", "{stderr}");
        assert_eq!(fs::read_to_string(fixture.cwd().join("ran.trace")).unwrap().trim(), "expected");
    }

    #[test]
    fn inline_guarded_rows() { guarded_rows(false); }

    #[test]
    fn referenced_guarded_rows() { guarded_rows(true); }

    #[cfg(feature = "test-fixtures")]
    fn child_shell(referenced: bool, accepts: bool) {
        let fixture = CliProcessFixture::named("sequence-child-shell");
        let body = if accepts {
            "sequence: [{name: work, shell: 'echo CHILD {{ topic }}'}]\nsuccess: [{stdout: '{{ seq.outputs }}'}]\n"
        } else {
            "sequence: [{name: work, shell: 'echo CHILD {{ guarded }}'}]\nsuccess: [{stdout: UNEXPECTED}]\n"
        };
        let (stdout, stderr, code) = run_child(&fixture, referenced, "with: {topic: inner}\n", body);
        if accepts {
            assert_eq!(code, 0, "{stderr}\n{stdout}");
            assert_eq!(stdout.trim(), "[\"CHILD inner\"]\nROOT parent", "{stderr}");
        } else {
            assert_ne!(code, 0, "{stderr}\n{stdout}");
            assert!(stderr.contains("guarded"), "{stderr}");
            assert_eq!(stdout.trim(), "ROOT parent", "{stderr}");
        }
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn inline_shell_uses_explicit_value() { child_shell(false, true); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn referenced_shell_uses_explicit_value() { child_shell(true, true); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn inline_shell_refuses_missing_isolated_value() { child_shell(false, false); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn referenced_shell_refuses_missing_isolated_value() { child_shell(true, false); }

    #[cfg(feature = "test-fixtures")]
    fn child_prompt(referenced: bool, proxy: Option<bool>) {
        let fixture = CliProcessFixture::named("sequence-child-prompt");
        fixture.install_fake_provider("goose");
        fs::write(fixture.cwd().join("leaf.md"), "---\nagent: goose\n---\nVALUE [{{ guarded }}] / {{ topic }}.\n").unwrap();
        let body = match proxy {
            Some(true) => "initialize: [{proxy: {target: leaf.md, with: {guarded: explicit}}}]\nsequence: [{name: approved, when: 'false', compose: leaf.md}]\n",
            Some(false) => "initialize: [{proxy: leaf.md}]\nsequence: [{name: approved, when: 'false', compose: leaf.md}]\n",
            None => "sequence: [{name: work, compose: leaf.md}]\n",
        };
        let (stdout, stderr, code) = run_child(&fixture, referenced, "with: { topic: inner }\n", body);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        let launches = fixture.cwd().join("launches");
        let prompt = fs::read_to_string(launches.join("launch-1.txt")).unwrap();
        let expected = if proxy == Some(true) { "VALUE [explicit] / inner." } else { "VALUE [] / inner." };
        assert!(prompt.contains(expected), "{prompt}");
        assert!(!launches.join("launch-2.txt").exists());
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn inline_prompt_has_folded_values() { child_prompt(false, None); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn referenced_prompt_has_folded_values() { child_prompt(true, None); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn inline_proxy_has_folded_values() { child_prompt(false, Some(false)); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn referenced_proxy_has_folded_values() { child_prompt(true, Some(false)); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn inline_proxy_passes_its_explicit_input() { child_prompt(false, Some(true)); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn referenced_proxy_passes_its_explicit_input() { child_prompt(true, Some(true)); }

    /// The child's own `isolated` marker lets `topic` in, inherited or
    /// explicit, and keeps it from the grandchild.
    fn child_schema(referenced: bool, explicit: bool) {
        let fixture = CliProcessFixture::named("sequence-child-inline-schema");
        fs::write(fixture.cwd().join("grandchild.yaml"),
            "kind: sequence\nstart: [{stdout: 'GRANDCHILD [{{ topic }}]'}]\nsequence: []\n").unwrap();
        let body = "$schema: { topic: 'string(isolated)' }\nstart: [{stdout: 'CHILD [{{ topic }}]'}]\nsequence: [{name: descend, sequence: grandchild.yaml}]\n";
        let input = if explicit { "with: {topic: inner}\n" } else { "" };
        let (stdout, stderr, code) = run_child(&fixture, referenced, input, body);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        let expected = if explicit { "CHILD [inner]" } else { "CHILD [parent]" };
        assert_eq!(stdout.trim(), format!("{expected}\nGRANDCHILD []\nROOT parent"), "{stderr}");
    }

    #[test]
    fn inline_schema_receives_the_parents_value_and_sends_none_on() { child_schema(false, false); }

    #[test]
    fn inline_schema_explicit_input_stays_at_its_edge() { child_schema(false, true); }

    #[test]
    fn referenced_schema_receives_the_parents_value_and_sends_none_on() { child_schema(true, false); }

    #[test]
    fn referenced_schema_explicit_input_stays_at_its_edge() { child_schema(true, true); }


    #[cfg(feature = "test-fixtures")]
    fn child_template(referenced: bool) {
        let fixture = CliProcessFixture::named("sequence-child-template");
        let body = "template: {seen: 'VALUE[{{ guarded }}]/{{ topic }}'}\nsequence: [{name: work, shell: 'echo {{ seq.seen }}'}]\nsuccess: [{stdout: '{{ seq.outputs }}'}]\n";
        let (stdout, stderr, code) = run_child(&fixture, referenced, "", body);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), "[\"VALUE[]/parent\"]\nROOT parent", "{stderr}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn inline_template_uses_folded_values_without_task_options() { child_template(false); }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn referenced_template_uses_folded_values_without_task_options() { child_template(true); }


    /// A schema the child's `initialize` adds to itself isolates only what
    /// the child sends: the value it inherited is still its own to read.
    #[test]
    fn a_schema_initialize_adds_keeps_an_inherited_runtime_value_and_sends_none_on() {
        let root = "kind: sequence\ninitialize: [{set: {topic: ancestor, owned: kept}}]\nfinalize: [{stdout: 'ROOT {{ topic }}'}]\nsequence:\n  - name: child\n    initialize:\n      - stdout: 'INITIAL {{ topic }}'\n      - set: {owned: kept}\n      - append_line: [root.yaml, '    $schema: {topic: \"string(isolated)\", owned: \"string(isolated)\"}']\n    start: [{stdout: 'START [{{ topic }}] [{{ owned }}]'}]\n    sequence:\n      - name: grandchild\n        start: [{stdout: 'GRANDCHILD [{{ topic }}] [{{ owned }}]'}]\n        sequence: []\n";
        let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", root)], &[]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), "INITIAL ancestor\nSTART [ancestor] [kept]\nGRANDCHILD [] []\nROOT ancestor", "{stderr}");
    }

    #[test]
    fn an_edited_inline_schema_isolates_explicit_inputs_from_frozen_children() {
        let root = "kind: sequence\ntopic: root\nsequence:\n  - name: edit\n    side_effect: {append_line: [root.yaml, '    $schema: {topic: \"string(isolated)\"}']}\n  - name: child\n    with: {topic: explicit}\n    start: [{stdout: 'CHILD {{ topic }}'}]\n    sequence:\n      - name: grandchild\n        start: [{stdout: 'GRANDCHILD [{{ topic }}]'}]\n        sequence: []\n";
        let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", root)], &[]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), "CHILD explicit\nGRANDCHILD []", "{stderr}");
    }

}

/// Writes the argv recorder and a sequence whose referenced `start` shell
/// reads a property the caller authors and, when `authored`, the child
/// authors too, and returns the fixture and its record file.
#[cfg(feature = "test-fixtures")]
fn shell_fixture(name: &str, authored: bool) -> (CliProcessFixture, std::path::PathBuf) {
    let fixture = CliProcessFixture::named(name);
    fixture.install_argv_recorder("argv-recorder");
    fs::write(fixture.cwd().join("root.yaml"),
        "kind: sequence\nlocal_value: caller-value\nsequence: [{ name: child, sequence: child.yaml }]\n").unwrap();
    let own = if authored { "local_value: child-value\n" } else { "" };
    fs::write(fixture.cwd().join("child.yaml"),
        format!("kind: sequence\n{own}start: [{{ shell: 'argv-recorder {{{{ local_value }}}}' }}]\nsequence: []\n")).unwrap();
    let records = fixture.cwd().join("argv.bin");
    (fixture, records)
}

#[cfg(feature = "test-fixtures")]
fn assert_shell_executes_with(authored: bool, value: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let (fixture, records) = shell_fixture("sequence-referenced-shell", authored);
    crate::common::write_shell_permissions(fixture.home(), &format!("exact argv-recorder {value}\n"));
    let output = fixture.command().env(ARGV_RECORDER_FILE, &records)
        .args(["sequence", "--goose", "--yolo", "--silent"]).arg(fixture.cwd().join("root.yaml"))
        .assert().get_output().clone();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(read_argv_records(&records).unwrap(), [vec![value.to_string()]]);
    assert!(!fixture.audio_spool().exists());
}

#[cfg(feature = "test-fixtures")]
#[test]
fn referenced_sequence_shell_executes_with_its_authored_property() { assert_shell_executes_with(true, "child-value"); }

#[cfg(feature = "test-fixtures")]
#[test]
fn referenced_sequence_shell_executes_with_an_inherited_property() { assert_shell_executes_with(false, "caller-value"); }

/// Without `--yolo`, preflight discovers the referenced shell with the value
/// the child will run it with, and accepts the exact approval for it.
#[cfg(feature = "test-fixtures")]
fn assert_shell_is_approved_with(authored: bool, value: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let (fixture, records) = shell_fixture("sequence-referenced-shell-approval", authored);
    crate::common::write_shell_permissions(fixture.home(), &format!("exact argv-recorder {value}\n"));
    let output = fixture.command().env(ARGV_RECORDER_FILE, &records)
        .args(["sequence", "--goose", "--silent"]).arg(fixture.cwd().join("root.yaml"))
        .assert().get_output().clone();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(read_argv_records(&records).unwrap(), [vec![value.to_string()]]);
    assert!(!fixture.audio_spool().exists());
}

#[cfg(feature = "test-fixtures")]
#[test]
fn referenced_sequence_shell_is_approved_with_its_authored_property() { assert_shell_is_approved_with(true, "child-value"); }

#[cfg(feature = "test-fixtures")]
#[test]
fn referenced_sequence_shell_is_approved_with_an_inherited_property() { assert_shell_is_approved_with(false, "caller-value"); }

// ============================================================================
// A referenced document's `$schema` inputs
// ============================================================================
//
// A referenced YAML sequence's root `$schema` declares that document's inputs.
// Its own value satisfies them when the caller does not supply one. The two
// reference routes are separate implementation paths: a root
// `sequence: child.yaml` keeps its rows as the root's rows (they run under
// the root's events), and fills its `template:` from the child's values; a
// nested `{ sequence: child.yaml }` task runs the child as its own document.
// Missing-input reports of a nested reference and of an empty root reference
// are proven by `sequence_sources_cli.rs::document_inputs`.

/// A child declaring `reviewer` as an input with its own value, whose
/// template copies it into each row.
const SCHEMA_CHILD: &str = "kind: sequence\n$schema:\n  reviewer: string(required) -> who signs off\nreviewer: own-value\ntemplate:\n  who: \"{{ reviewer }}\"\nstart: [{ stdout: \"{{ reviewer }} [{{ root_only }}]\" }]\nsequence:\n  - { name: sign, shell: \"echo {{ seq.who }}\" }\n";

/// The referring roots. Each declares a property the child never declares.
const ROOT_REFERENCE: &str = "---\nroot_only: root-value\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence: lists/child.yaml\n---\n";
const NESTED_REFERENCE: &str = "kind: sequence\nroot_only: root-value\nsequence: [{ name: child, sequence: lists/child.yaml }]\n";

referenced_state!(a_root_reference_fills_its_template_from_its_own_input_value,
    root: "root.md",
    files: [("root.md", ROOT_REFERENCE), ("lists/child.yaml", SCHEMA_CHILD)],
    expected: r#"["own-value"]"#);

referenced_state!(a_setter_outranks_a_root_references_own_input_value,
    root: "root.md",
    files: [("root.md", ROOT_REFERENCE), ("lists/child.yaml", SCHEMA_CHILD)],
    args: ["reviewer=setter-value"],
    expected: r#"["setter-value"]"#);

referenced_state!(a_nested_reference_reads_its_own_input_and_the_callers_property,
    root: "root.yaml",
    files: [("root.yaml", NESTED_REFERENCE), ("lists/child.yaml", SCHEMA_CHILD)],
    expected: "own-value [root-value]");

referenced_state!(a_setter_outranks_a_nested_references_own_input_value,
    root: "root.yaml",
    files: [("root.yaml", NESTED_REFERENCE), ("lists/child.yaml", SCHEMA_CHILD)],
    args: ["reviewer=setter-value"],
    expected: "setter-value [root-value]");

/// A child whose input has no value, with an `append_line` in each of its
/// events so a run of any of them leaves `lists/events.log`.
const MISSING_CHILD: &str = "kind: sequence\n$schema:\n  reviewer: string(required) -> who signs off\ninitialize: [{ append_line: [events.log, child-initialize] }]\nstart: [{ append_line: [events.log, child-start] }]\nsequence:\n  - { name: sign, shell: \"echo {{ reviewer }}\" }\n";

/// Runs `root` (which also lacks its own `topic`) without setters and asserts
/// the one combined report names both owning documents, the child under
/// the `owner` subject, and both inputs, with no event of either document
/// run.
fn assert_combined_report(root: &str, owner: &str) {
    let root_doc = format!("$schema:\n  topic: string(required) -> what is reviewed\nstart: [{{ append_line: [events.log, root-start] }}]\n{root}");
    let fixture = CliProcessFixture::named("sequence-referenced-inputs");
    fs::create_dir_all(fixture.cwd().join("lists")).unwrap();
    fs::write(fixture.cwd().join("root.yaml"), root_doc).unwrap();
    fs::write(fixture.cwd().join("lists/child.yaml"), MISSING_CHILD).unwrap();

    let output = fixture.command().args(["sequence", "--goose", "--yolo"])
        .arg(fixture.cwd().join("root.yaml")).assert().failure().get_output().clone();

    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let flat = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    // One row per missing input (the spec's one finding per input), no aggregate copy.
    assert!(flat.contains("Sequence preflight found 2 errors and 0 warnings; no task ran"), "{flat}");
    assert!(flat.contains("root.yaml ■ Error: Missing Parameter: topic (parameters/missing)"), "{flat}");
    assert!(flat.contains("`topic` (string — what is reviewed) is required and has no value"), "{flat}");
    assert_eq!(flat.matches("(parameters/missing)").count(), 2, "{flat}");
    let child = flat.find(owner).map(|at| &flat[at..]).unwrap_or_else(|| panic!("no `{owner}` subject: {flat}"));
    assert!(child.contains("`reviewer` (string — who signs off) is required and has no value"), "{flat}");
    assert!(child.contains("lists/child.yaml"), "{flat}");
    assert!(child.contains("Pass `reviewer=<value>` after the file, or give it a default"), "{flat}");
    for log in ["events.log", "lists/events.log"] {
        assert!(!fixture.cwd().join(log).exists(), "collection ran a lifecycle event ({log}): {flat}");
    }
    assert!(!fixture.audio_spool().exists());
}

#[test]
fn a_root_references_missing_input_joins_the_roots_in_one_report_and_runs_no_event() {
    assert_combined_report("sequence: lists/child.yaml\n", "root.yaml ■ Error: Missing Parameter: topic (parameters/missing)");
}

#[test]
fn a_nested_references_missing_input_joins_the_roots_in_one_report_and_runs_no_event() {
    assert_combined_report("sequence: [{ name: review, sequence: lists/child.yaml }]\n", "task review (sequence[0])");
}

// ============================================================================
// Template inputs for root roster references and child calls
// ============================================================================
//
// Each row prints the value its template filled. A direct run uses the
// roster's fallback for an unset key. Root-reference, nested, group-leg, and
// task-file calls supply the caller's live values for it, authored or written
// by `initialize`. A value the roster authors wins over them, and a setter
// wins over that.

/// Runs `root` like [`run_sequence`] but without `--silent`, so a shell row's
/// output reaches stdout, and asserts it printed `expected` and nothing else.
fn assert_filled(root: &str, files: &[(&str, &str)], extra: &[&str], expected: &str) {
    let fixture = CliProcessFixture::named("sequence-referenced-template");
    #[cfg(feature = "test-fixtures")]
    fixture.install_echo();
    crate::common::write_shell_permissions(fixture.home(), "prefix echo\n");
    for (name, contents) in files {
        let path = fixture.cwd().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    let output = fixture.command().args(["sequence", "--goose", "--yolo"]).args(extra)
        .arg(fixture.cwd().join(root)).assert().get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{stderr}");
    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    // A group leg's output carries a leg gutter; only the printed word counts.
    let words: Vec<&str> = stdout.split_whitespace().filter(|word| word.chars().all(char::is_alphanumeric)).collect();
    assert_eq!(words, [expected], "{stdout}\n{stderr}");
    assert!(!fixture.audio_spool().exists());
}

macro_rules! template_fill {
    ($name:ident, root: $root:literal, files: [$(($file:literal, $contents:expr)),* $(,)?], $(args: [$($arg:literal),*],)? expected: $expected:literal) => {
        #[test]
        fn $name() {
            assert_filled($root, &[$(($file, $contents)),*], &[$($($arg),*)?], $expected);
        }
    };
}

/// A child whose `template:` reads `reviewer`, a key it never defines, with a
/// fallback; a row's shell prints what the template filled.
const TEMPLATED_CHILD: &str = "kind: sequence\ntemplate:\n  who: \"{{ reviewer || 'none' }}\"\nsequence:\n  - name: work\n    shell: \"echo {{ seq.who }}\"\n";

template_fill!(a_directly_run_template_reads_its_fallback,
    root: "sub/child.yaml",
    files: [("sub/child.yaml", TEMPLATED_CHILD)],
    expected: "none");

template_fill!(a_root_referenced_template_reads_the_referrers_property,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nreviewer: leaked\nsequence: sub/child.yaml\n"),
        ("sub/child.yaml", TEMPLATED_CHILD),
    ],
    expected: "leaked");

template_fill!(a_nested_referenced_template_reads_the_referrers_property,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nreviewer: leaked\nsequence: [{ name: child, sequence: sub/child.yaml }]\n"),
        ("sub/child.yaml", TEMPLATED_CHILD),
    ],
    expected: "leaked");

template_fill!(a_group_leg_referenced_template_reads_the_referrers_property,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nreviewer: leaked\nsequence:\n  - name: checks\n    group:\n      name: checks\n      tasks: [{ name: leg, sequence: sub/child.yaml }]\n"),
        ("sub/child.yaml", TEMPLATED_CHILD),
    ],
    expected: "leaked");

template_fill!(a_task_file_referenced_template_reads_the_referrers_property,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nreviewer: leaked\nsequence: [{ name: child, task: task.yaml }]\n"),
        ("task.yaml", "kind: task\nsequence: sub/child.yaml\n"),
        ("sub/child.yaml", TEMPLATED_CHILD),
    ],
    expected: "leaked");

template_fill!(a_root_referenced_template_reads_its_own_property_over_the_referrers,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nreviewer: leaked\nsequence: sub/child.yaml\n"),
        ("sub/child.yaml", &format!("reviewer: own\n{TEMPLATED_CHILD}")),
    ],
    expected: "own");

template_fill!(a_setter_fills_a_referenced_template_over_its_own_property,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nreviewer: leaked\nsequence: sub/child.yaml\n"),
        ("sub/child.yaml", &format!("reviewer: own\n{TEMPLATED_CHILD}")),
    ],
    args: ["reviewer=caller"],
    expected: "caller");

template_fill!(a_root_referenced_template_reads_its_own_property_over_a_root_initialize_write,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\ninitialize: [{ set: { reviewer: written } }]\nsequence: sub/child.yaml\n"),
        ("sub/child.yaml", &format!("reviewer: own\n{TEMPLATED_CHILD}")),
    ],
    expected: "own");

// The research fleets' channel: the referrer parameterizes a shared roster by
// writing the value at run time.
template_fill!(a_root_initialize_write_fills_a_referenced_template,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\ninitialize: [{ set: { reviewer: written } }]\nsequence: sub/child.yaml\n"),
        ("sub/child.yaml", TEMPLATED_CHILD),
    ],
    expected: "written");

/// An inline container whose `template:` reads `reviewer`, as a list item
/// indented two spaces: its row's `$state` requires the filled `who`, and its
/// shell prints it.
const READS_REVIEWER: &str = "  - name: nested\n    $state:\n      who: string(required)\n    template:\n      who: \"{{ reviewer }}\"\n    sequence:\n      - name: work\n        shell: \"echo {{ seq.who }}\"\n";

// An inline container's template reads its owner's prepared values: a schema
// default (absent or `null`) and a derived value are filled, judged, and run
// as the owner's own preparation produces them.
template_fill!(an_inline_template_reads_an_absent_owner_value_by_its_default,
    root: "root.yaml",
    files: [("root.yaml", &format!("kind: sequence\n$schema:\n  reviewer: string(default(ada))\nsequence:\n{READS_REVIEWER}"))],
    expected: "ada");

template_fill!(an_inline_template_reads_a_null_owner_value_by_its_default,
    root: "root.yaml",
    files: [("root.yaml", &format!("kind: sequence\n$schema:\n  reviewer: string(default(ada))\nreviewer: null\nsequence:\n{READS_REVIEWER}"))],
    expected: "ada");

template_fill!(an_inline_template_reads_a_derived_owner_value,
    root: "root.yaml",
    files: [("root.yaml", &format!("kind: sequence\nsource: ada\nreviewer: \"{{{{ source }}}}\"\nsequence:\n{READS_REVIEWER}"))],
    expected: "ada");

template_fill!(a_referenced_inline_template_reads_the_caller_before_the_schema_default,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nreviewer: caller\nsequence:\n  - name: outer\n    sequence: sub/child.yaml\n"),
        ("sub/child.yaml", &format!("kind: sequence\n$schema:\n  reviewer: string(default(ada))\nsequence:\n{READS_REVIEWER}")),
    ],
    expected: "caller");

// ============================================================================
// A referenced document's `$schema` judges the values of its turn
// ============================================================================
//
// A whole referenced document is judged by its own `$schema` where it is
// prepared at run time, against the values it ends up with: the setters, its
// own properties and runtime writes, and what it inherits for the keys it
// leaves unset. A caller's earlier write that breaks the contract of a
// document relying on it therefore stops that document before its shell runs,
// on every route that reaches it; a document authoring the key keeps its own
// valid value and runs. `OBSERVED` is printed only by a row that ran.

/// A document requiring a numeric `rank`, authored valid, with one shell row.
const RANKED: &str = "kind: sequence\n$schema:\n  rank: number(required)\nrank: 1\nsequence:\n  - { name: observe, shell: echo OBSERVED }\n";

/// [`RANKED`] leaving `rank` for its caller to supply.
const UNRANKED: &str = "kind: sequence\n$schema:\n  rank: number(required)\nsequence:\n  - { name: observe, shell: echo OBSERVED }\n";

/// [`RANKED`] whose own first row writes `rank` as `value`.
fn self_writing(value: &str) -> String {
    format!("kind: sequence\n$schema:\n  rank: number(required)\nrank: 1\nsequence:\n  - {{ name: change, side_effect: {{ set: {{ rank: {value} }} }} }}\n  - {{ name: observe, shell: echo OBSERVED }}\n")
}

/// A root whose first row writes `rank` as `value` and whose second reaches
/// `sub/check.yaml` through `route` (a list item without its leading `- `).
fn writing_root(value: &str, route: &str) -> String {
    format!("kind: sequence\nsequence:\n  - {{ name: change, side_effect: {{ set: {{ rank: {value} }} }} }}\n  - {route}\n")
}

/// [`writing_root`] authoring a valid `rank` of its own. A child that leaves
/// `rank` to its caller passes the checks made before any row runs, which
/// cannot see a row's write, so only the write itself can break its contract.
fn ranked_writing_root(value: &str, route: &str) -> String {
    writing_root(value, route).replacen("kind: sequence\n", "kind: sequence\nrank: 1\n", 1)
}

const NESTED: &str = "{ name: nested, sequence: sub/check.yaml }";
const GROUP_LEG: &str = "{ name: checks, group: { name: checks, tasks: [{ name: leg, sequence: sub/check.yaml }] } }";
const TASK_FILE: &str = "{ name: delegated, task: task.yaml }";
const TASK_YAML: &str = "kind: task\nsequence: sub/check.yaml\n";

/// Runs `root` without `--silent`, so a shell row's output reaches stdout,
/// and returns stdout, stderr with its frame and wrapping flattened, and the
/// exit code.
fn run_observed(root: &str, files: &[(&str, &str)]) -> (String, String, i32) {
    let fixture = CliProcessFixture::named("sequence-referenced-schema");
    #[cfg(feature = "test-fixtures")]
    fixture.install_echo();
    crate::common::write_shell_permissions(fixture.home(), "prefix echo\n");
    for (name, contents) in files {
        let path = fixture.cwd().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    let output = fixture.command().args(["sequence", "--goose", "--yolo"])
        .arg(fixture.cwd().join(root)).assert().get_output().clone();
    assert!(!fixture.audio_spool().exists());
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let flat = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    (strip_ansi(&String::from_utf8_lossy(&output.stdout)), flat, output.status.code().unwrap_or(-1))
}

/// Asserts the run failed naming `/rank` and `declaring`, and ran no row.
fn assert_rejected(root: &str, files: &[(&str, &str)], declaring: &str) {
    let (stdout, stderr, code) = run_observed(root, files);
    assert_ne!(code, 0, "{stderr}\n{stdout}");
    assert!(!stdout.contains("OBSERVED"), "the row ran: {stdout}\n{stderr}");
    assert!(stderr.contains("/rank"), "{stderr}");
    assert!(stderr.contains(declaring), "the error names the declaring file: {stderr}");
}

/// Asserts the run succeeded and its row ran.
fn assert_observed(root: &str, files: &[(&str, &str)]) {
    let (stdout, stderr, code) = run_observed(root, files);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    assert!(stdout.contains("OBSERVED"), "{stdout}\n{stderr}");
}

#[test]
fn a_root_reference_judges_its_document_after_its_own_row_writes_an_invalid_value() {
    let child = self_writing("bad");
    assert_rejected("root.yaml", &[("root.yaml", "kind: sequence\nsequence: sub/check.yaml\n"), ("sub/check.yaml", &child)], "sub/check.yaml");
}

macro_rules! invalid_write_route {
    ($inherited:ident, $authored:ident, $route:expr) => {
        #[test]
        fn $inherited() {
            assert_rejected("root.yaml", &[
                ("root.yaml", &ranked_writing_root("bad", $route)), ("task.yaml", TASK_YAML), ("sub/check.yaml", UNRANKED),
            ], "sub/check.yaml");
        }

        #[test]
        fn $authored() {
            assert_observed("root.yaml", &[
                ("root.yaml", &writing_root("bad", $route)), ("task.yaml", TASK_YAML), ("sub/check.yaml", RANKED),
            ]);
        }
    };
}

invalid_write_route!(a_nested_reference_judges_its_document_against_an_inherited_invalid_write,
    a_nested_reference_keeps_its_authored_value_over_an_earlier_invalid_write, NESTED);
invalid_write_route!(a_group_leg_reference_judges_its_document_against_an_inherited_invalid_write,
    a_group_leg_reference_keeps_its_authored_value_over_an_earlier_invalid_write, GROUP_LEG);
invalid_write_route!(a_task_file_reference_judges_its_document_against_an_inherited_invalid_write,
    a_task_file_reference_keeps_its_authored_value_over_an_earlier_invalid_write, TASK_FILE);

// Controls: the same schema and write in a directly run document, and in an
// inline container's check, are refused the same way.
#[test]
fn a_directly_run_document_judges_its_own_invalid_write() {
    let child = self_writing("bad");
    assert_rejected("sub/check.yaml", &[("sub/check.yaml", &child)], "sub/check.yaml");
}

#[test]
fn an_inline_container_check_judges_an_earlier_invalid_write() {
    let root = "kind: sequence\nrank: 1\nsequence:\n  - { name: change, side_effect: { set: { rank: bad } } }\n  - name: inner\n    $schema: { rank: number(required) }\n    sequence:\n      - { name: observe, shell: echo OBSERVED }\n";
    assert_rejected("root.yaml", &[("root.yaml", root)], "root.yaml");
}

// A valid write, inherited or not, and no write at all, run the row on every
// route.
#[test]
fn a_root_reference_runs_its_document_after_a_valid_write() {
    let child = self_writing("2");
    assert_observed("root.yaml", &[("root.yaml", "kind: sequence\nsequence: sub/check.yaml\n"), ("sub/check.yaml", &child)]);
}

#[test]
fn a_root_reference_accepts_its_documents_valid_authored_values() {
    assert_observed("root.yaml", &[("root.yaml", "kind: sequence\nsequence: sub/check.yaml\n"), ("sub/check.yaml", RANKED)]);
}

macro_rules! valid_route {
    ($written:ident, $inherited:ident, $authored:ident, $route:expr) => {
        #[test]
        fn $written() {
            assert_observed("root.yaml", &[("root.yaml", &writing_root("2", $route)), ("task.yaml", TASK_YAML), ("sub/check.yaml", RANKED)]);
        }

        #[test]
        fn $inherited() {
            assert_observed("root.yaml", &[("root.yaml", &ranked_writing_root("2", $route)), ("task.yaml", TASK_YAML), ("sub/check.yaml", UNRANKED)]);
        }

        #[test]
        fn $authored() {
            let root = format!("kind: sequence\nsequence:\n  - {}\n", $route);
            assert_observed("root.yaml", &[("root.yaml", &root), ("task.yaml", TASK_YAML), ("sub/check.yaml", RANKED)]);
        }
    };
}

valid_route!(a_nested_reference_runs_its_document_after_a_valid_write,
    a_nested_reference_runs_its_document_after_an_inherited_valid_write,
    a_nested_reference_accepts_its_documents_valid_authored_values, NESTED);
valid_route!(a_group_leg_reference_runs_its_document_after_a_valid_write,
    a_group_leg_reference_runs_its_document_after_an_inherited_valid_write,
    a_group_leg_reference_accepts_its_documents_valid_authored_values, GROUP_LEG);
valid_route!(a_task_file_reference_runs_its_document_after_a_valid_write,
    a_task_file_reference_runs_its_document_after_an_inherited_valid_write,
    a_task_file_reference_accepts_its_documents_valid_authored_values, TASK_FILE);

// A document with no rows has no step whose preparation could catch it: it is
// judged where it is entered all the same.
const EMPTY: &str = "kind: sequence\n$schema:\n  rank: number(required)\nrank: 1\nsequence: []\n";

/// [`EMPTY`] leaving `rank` for its caller to supply.
const EMPTY_UNRANKED: &str = "kind: sequence\n$schema:\n  rank: number(required)\nsequence: []\n";

#[test]
fn an_empty_nested_document_is_judged_against_an_inherited_invalid_write() {
    assert_rejected("root.yaml", &[("root.yaml", &ranked_writing_root("bad", NESTED)), ("sub/check.yaml", EMPTY_UNRANKED)], "sub/check.yaml");
}

#[test]
fn an_empty_nested_document_keeps_its_authored_value_over_an_earlier_invalid_write() {
    let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", &writing_root("bad", NESTED)), ("sub/check.yaml", EMPTY)]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
}

const INITIALIZE_WRITING_ROOT: &str = "kind: sequence\ninitialize: [{ set: { rank: bad } }]\nsequence: sub/check.yaml\n";

#[test]
fn an_empty_root_referenced_document_is_judged_against_an_inherited_root_initialize_write() {
    assert_rejected("root.yaml", &[("root.yaml", INITIALIZE_WRITING_ROOT), ("sub/check.yaml", EMPTY_UNRANKED)], "sub/check.yaml");
}

// The referrer's write is the caller's live state, which the referenced
// document's own valid value outranks, as its template already reads it
// (`a_root_referenced_template_reads_its_own_property_over_a_root_initialize_write`).
#[test]
fn an_empty_root_referenced_document_keeps_its_authored_value_over_a_root_initialize_write() {
    let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", INITIALIZE_WRITING_ROOT), ("sub/check.yaml", EMPTY)]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
}

// The document's own `initialize` runs before the verdict, so it can still
// correct a value an earlier task wrote, whether or not the document also
// authors the key.
#[test]
fn a_referenced_documents_initialize_corrects_a_value_before_it_is_judged() {
    let child = "kind: sequence\n$schema:\n  rank: number(required)\nrank: 1\ninitialize: [{ set: { rank: 2 } }]\nsequence:\n  - { name: observe, shell: echo OBSERVED }\n";
    assert_observed("root.yaml", &[("root.yaml", &writing_root("bad", NESTED)), ("sub/check.yaml", child)]);
}

#[test]
fn a_referenced_documents_initialize_corrects_an_inherited_value_before_it_is_judged() {
    let child = "kind: sequence\n$schema:\n  rank: number(required)\ninitialize: [{ set: { rank: 2 } }]\nsequence:\n  - { name: observe, shell: echo OBSERVED }\n";
    assert_observed("root.yaml", &[("root.yaml", &ranked_writing_root("bad", NESTED)), ("sub/check.yaml", child)]);
}

// Each loop pass enters the document again, and is judged again.
#[test]
fn a_looping_referenced_document_is_judged_again_at_its_next_pass() {
    let child = "kind: sequence\n$schema:\n  rank: number(required)\nrank: 1\nloop: { max: 2, while: \"true\" }\nsequence:\n  - { name: observe, shell: echo OBSERVED }\n  - { name: change, side_effect: { set: { rank: bad } } }\n";
    let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", &format!("kind: sequence\nsequence:\n  - {NESTED}\n")), ("sub/check.yaml", child)]);
    assert_ne!(code, 0, "{stderr}\n{stdout}");
    assert_eq!(stdout.matches("OBSERVED").count(), 1, "only the first pass ran its row: {stdout}\n{stderr}");
    assert!(stderr.contains("/rank") && stderr.contains("sub/check.yaml"), "{stderr}");
}

/// A referenced document whose events and an inline child's event print a
/// schema default and a converted number.
const PREPARED_CHILD: &str = "kind: sequence\n$schema:\n  who: string(default(ada))\n  rank: number\nrank: \"3\"\nstart: [{ stdout: \"start {{ who }} {{ rank + 1 }}\" }]\nsequence:\n  - name: inner\n    sequence: []\n    start: [{ stdout: \"child {{ who }} {{ rank + 1 }}\" }]\n";

// A referenced document's events and children read its prepared values: the
// default fills `who` and `rank` is the number its schema converts it to.
referenced_state!(a_referenced_documents_events_and_children_read_its_prepared_values,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nsequence:\n  - { name: nested, sequence: sub/child.yaml }\n"),
        ("sub/child.yaml", PREPARED_CHILD),
    ],
    expected: "start ada 4\nchild ada 4");

referenced_state!(a_setter_layers_over_a_referenced_documents_prepared_values,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nsequence:\n  - { name: nested, sequence: sub/child.yaml }\n"),
        ("sub/child.yaml", PREPARED_CHILD),
    ],
    args: ["who=grace"],
    expected: "start grace 4\nchild grace 4");

// ============================================================================
// Direct, root-reference, and nested runs agree
// ============================================================================
//
// The same document run directly, through the root's `sequence:` reference,
// and as a nested task reads the same values in its events and its rows: its
// prepared values, then the writes made so far. The caller's value reaches it
// only for a key it leaves unset, and is prepared by the document's schema
// like its own.

/// A document whose events print a schema default and a converted number.
const EVENTS_CHILD: &str = "kind: sequence\n$schema:\n  who: string(default(ada))\n  rank: number\nrank: \"3\"\ninitialize: [{ stdout: \"init {{ who }} {{ rank + 1 }}\" }]\nstart: [{ stdout: \"start {{ who }} {{ rank + 1 }}\" }]\nsuccess: [{ stdout: \"success {{ who }} {{ rank + 1 }}\" }]\nsequence: []\n";

/// Roots that define `rank` themselves and reach `sub/child.yaml` through
/// the root's own `sequence:` reference or a nested task.
const RANKED_ROOT_REFERENCE: &str = "kind: sequence\nrank: 9\nsequence: sub/child.yaml\n";
const RANKED_NESTED_REFERENCE: &str = "kind: sequence\nrank: 9\nsequence:\n  - { name: nested, sequence: sub/child.yaml }\n";

referenced_state!(a_directly_run_documents_events_read_its_prepared_values,
    root: "sub/child.yaml",
    files: [("sub/child.yaml", EVENTS_CHILD)],
    expected: "init ada 4\nstart ada 4\nsuccess ada 4");

referenced_state!(a_nested_documents_events_read_its_prepared_values_over_the_callers,
    root: "root.yaml",
    files: [("root.yaml", RANKED_NESTED_REFERENCE), ("sub/child.yaml", EVENTS_CHILD)],
    expected: "init ada 4\nstart ada 4\nsuccess ada 4");

/// [`EVENTS_CHILD`] leaving `rank` unset, read from a caller that wrote it as
/// text: the child's schema converts the inherited value.
const TEXT_RANKED_NESTED_REFERENCE: &str = "kind: sequence\nrank: \"9\"\nsequence:\n  - { name: nested, sequence: sub/child.yaml }\n";

referenced_state!(a_nested_documents_events_read_prepared_caller_values,
    root: "root.yaml",
    files: [("root.yaml", TEXT_RANKED_NESTED_REFERENCE), ("sub/child.yaml", &EVENTS_CHILD.replace("rank: \"3\"\n", ""))],
    expected: "init ada 10\nstart ada 10\nsuccess ada 10");

/// A derived value an `initialize` write feeds is prepared again when the
/// document starts, directly and nested alike.
const DERIVED_CHILD: &str = "kind: sequence\n$schema:\n  name: string\ndesc: \"{{ name }}-x\"\ninitialize: [{ set: { name: red } }]\nstart: [{ stdout: \"start {{ desc }}\" }]\nsequence: []\n";

referenced_state!(a_directly_run_documents_start_reads_values_prepared_after_initialize,
    root: "sub/child.yaml",
    files: [("sub/child.yaml", DERIVED_CHILD)],
    expected: "start red-x");

referenced_state!(a_nested_documents_start_reads_values_prepared_after_initialize,
    root: "root.yaml",
    files: [("root.yaml", RANKED_NESTED_REFERENCE), ("sub/child.yaml", DERIVED_CHILD)],
    expected: "start red-x");

/// A document whose rows read the effective rank, a schema default, and
/// the runtime value a row writes.
const ROWS_CHILD: &str = "kind: sequence\n$schema:\n  who: string(default(ada))\nrank: 1\nsequence:\n  - { name: first, shell: \"echo FIRST {{ rank }} {{ who }}\" }\n  - { name: write, side_effect: { set: { rank: 2 } } }\n  - { name: second, shell: \"echo SECOND {{ rank }} {{ who }}\" }\n  - { name: guarded, when: \"rank == 2\", shell: echo GUARDED }\n";

fn assert_rows_read_their_document(root: &str, files: &[(&str, &str)], first_rank: u8) {
    let (stdout, stderr, code) = run_observed(root, files);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    let lines: Vec<&str> = stdout.lines().map(str::trim)
        .filter(|line| line.starts_with("FIRST") || line.starts_with("SECOND") || line.starts_with("GUARDED")).collect();
    let first = format!("FIRST {first_rank} ada");
    assert_eq!(lines, [first.as_str(), "SECOND 2 ada", "GUARDED"], "{stdout}\n{stderr}");
}

#[test]
fn a_directly_run_documents_rows_read_its_prepared_values() {
    assert_rows_read_their_document("sub/child.yaml", &[("sub/child.yaml", ROWS_CHILD)], 1);
}

#[test]
fn a_root_reference_rows_read_their_documents_values_not_the_roots() {
    assert_rows_read_their_document("root.yaml", &[("root.yaml", RANKED_ROOT_REFERENCE), ("sub/child.yaml", ROWS_CHILD)], 1);
}

#[test]
fn a_nested_documents_rows_read_its_values_not_the_callers() {
    assert_rows_read_their_document("root.yaml", &[("root.yaml", RANKED_NESTED_REFERENCE), ("sub/child.yaml", ROWS_CHILD)], 1);
}

#[test]
fn a_nested_documents_rows_read_an_unset_callers_value_then_runtime_writes() {
    let child = ROWS_CHILD.replace("rank: 1\n", "");
    assert_rows_read_their_document("root.yaml", &[("root.yaml", RANKED_NESTED_REFERENCE), ("sub/child.yaml", &child)], 9);
}

#[test]
fn a_root_reference_rows_read_an_unset_roots_value_then_runtime_writes() {
    let child = ROWS_CHILD.replace("rank: 1\n", "");
    assert_rows_read_their_document("root.yaml", &[("root.yaml", RANKED_ROOT_REFERENCE), ("sub/child.yaml", &child)], 9);
}

// ============================================================================
// A root `initialize` write supplies a required input
// ============================================================================
//
// The root's `initialize` runs before any input is judged, so a required
// input it writes is supplied on every route: the root's own steps, an empty
// root, and a whole document the root (or one of its containers) references.

/// A YAML root requiring `who`, which only its `initialize` writes.
const INITIALIZED_ROOT: &str = "kind: sequence\n$schema:\n  who: string(required)\ninitialize: [{ set: { who: ada } }]\n";

/// A child requiring `who`, which it never defines; its row prints it.
const REQUIRING_CHILD: &str = "kind: sequence\n$schema:\n  who: string(required)\nsequence:\n  - { name: work, shell: \"echo {{ who }}\" }\n";

template_fill!(a_root_initialize_write_supplies_the_yaml_roots_required_input,
    root: "root.yaml",
    files: [("root.yaml", &format!("{INITIALIZED_ROOT}sequence:\n  - {{ name: work, shell: \"echo {{{{ who }}}}\" }}\n"))],
    expected: "ada");

template_fill!(a_root_initialize_write_supplies_the_markdown_roots_required_input,
    root: "root.md",
    files: [("root.md", "---\n$schema:\n  who: string(required)\ninitialize: [{ set: { who: ada } }]\nsuccess: [{ stdout: \"{{ who }}\" }]\nsequence: []\n---\nReview.\n")],
    expected: "ada");

template_fill!(a_root_initialize_write_supplies_an_empty_roots_required_input,
    root: "root.yaml",
    files: [("root.yaml", &format!("{INITIALIZED_ROOT}sequence: []\nsuccess: [{{ stdout: \"{{{{ who }}}}\" }}]\n"))],
    expected: "ada");

template_fill!(a_root_initialize_write_supplies_a_root_references_required_input,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\ninitialize: [{ set: { who: ada } }]\nsequence: sub/child.yaml\n"),
        ("sub/child.yaml", REQUIRING_CHILD),
    ],
    expected: "ada");

template_fill!(a_root_initialize_write_supplies_a_nested_references_required_input,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\ninitialize: [{ set: { who: ada } }]\nsequence:\n  - { name: inner, sequence: sub/child.yaml }\n"),
        ("sub/child.yaml", REQUIRING_CHILD),
    ],
    expected: "ada");

template_fill!(a_root_initialize_write_supplies_a_group_legs_required_input,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\ninitialize: [{ set: { who: ada } }]\nsequence:\n  - name: checks\n    group:\n      name: checks\n      tasks: [{ name: leg, sequence: sub/child.yaml }]\n"),
        ("sub/child.yaml", REQUIRING_CHILD),
    ],
    expected: "ada");

/// Runs `root` without a terminal and asserts the missing-input report names
/// step 1 and `who`, and that the step's `echo NOT_RUN` did not run.
fn assert_who_reported_missing(root: &str, extra: &[&str]) {
    let fixture = CliProcessFixture::named("sequence-initialize-input");
    #[cfg(feature = "test-fixtures")]
    fixture.install_echo();
    fs::write(fixture.cwd().join("root.yaml"), root).unwrap();
    let output = fixture.command().args(["sequence", "--goose", "--yolo"]).args(extra)
        .arg(fixture.cwd().join("root.yaml")).assert().failure().get_output().clone();
    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let flat = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("Sequence preflight found 1 error and 0 warnings; no task ran"), "{flat}");
    assert!(flat.contains("`who` (string) is required and has no value"), "{flat}");
    assert!(!stdout.contains("NOT_RUN"), "{stdout}");
    assert!(!fixture.audio_spool().exists());
}

#[test]
fn a_required_root_input_nothing_writes_is_still_reported_missing() {
    assert_who_reported_missing("kind: sequence\n$schema:\n  who: string(required)\nsequence:\n  - { name: work, shell: echo NOT_RUN }\n", &[]);
}

// A dry run fires no `initialize`: the input it would write is `not
// checked`, never missing, since the real run reads it before collecting.
#[test]
fn a_dry_run_leaves_an_input_only_initialize_writes_not_checked() {
    let fixture = CliProcessFixture::named("sequence-initialize-input-dry-run");
    fs::write(fixture.cwd().join("root.yaml"), format!("{INITIALIZED_ROOT}sequence:\n  - {{ name: work, shell: echo NOT_RUN }}\n")).unwrap();
    let output = fixture.command().args(["sequence", "--goose", "--dry-run", "--json"]).arg(fixture.cwd().join("root.yaml")).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let envelope: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert!(!diagnostics.iter().any(|diagnostic| diagnostic["code"] == "parameters/missing"), "{stdout}");
    assert!(stdout.contains("input `who`"), "{stdout}");
    assert!(!fixture.audio_spool().exists());
}

// ============================================================================
// A derived value reaches a first-position shell as its document prepares it
// ============================================================================
//
// `greeting` is derived from `name`. A first-position shell reading it, as a
// row, a container's `start` shell, or a shell-valued `set`, runs with the
// prepared `hi ada`, never the expression text, and an inline container's
// reread finds the command it approved, on every route.

/// The declaring document's derived property, written before its rows.
const DERIVED: &str = "name: ada\ngreeting: \"hi {{ name }}\"\n";

/// `sub/child.yaml`, declaring `greeting`, whose body is `rest`.
fn derived_child(rest: &str) -> String {
    format!("kind: sequence\n{DERIVED}{rest}")
}

const FIRST_ROW: &str = "sequence:\n  - name: work\n    shell: \"echo {{ greeting }}\"\n";
const INLINE_CHILD: &str = "sequence:\n  - name: inner\n    sequence:\n      - name: work\n        shell: \"echo {{ greeting }}\"\n";
const START_SHELL: &str = "start: [{ shell: \"echo {{ greeting }}\" }]\nsequence: []\n";
const SHELL_VALUED_SET: &str = "start:\n  - set: { captured: \"$(echo {{ greeting }})\" }\n  - stdout: \"{{ captured }}\"\nsequence: []\n";
const INLINE_START_SHELL: &str = "sequence:\n  - name: inner\n    start: [{ shell: \"echo {{ greeting }}\" }]\n    sequence: []\n";
const GROUP_START_SHELL: &str = "sequence:\n  - name: fan\n    group:\n      name: fan\n      start: [{ shell: \"echo {{ greeting }}\" }]\n      tasks: [{ name: leg, side_effect: { set: { done: true } } }]\n";

/// The roots that reach `sub/child.yaml`.
const DERIVED_ROOT_REFERENCE: &str = "kind: sequence\nsequence: sub/child.yaml\n";
const DERIVED_NESTED_REFERENCE: &str = "kind: sequence\nsequence:\n  - { name: nested, sequence: sub/child.yaml }\n";
const DERIVED_GROUP_LEG_REFERENCE: &str = "kind: sequence\nsequence:\n  - name: fan\n    group:\n      name: fan\n      tasks: [{ name: leg, sequence: sub/child.yaml }]\n";
const DERIVED_TASK_FILE_REFERENCE: &str = "kind: sequence\nsequence:\n  - { name: via, task: task.yaml }\n";
const DERIVED_TASK_FILE: &str = "kind: task\nsequence: sub/child.yaml\n";

/// Asserts the run succeeded and printed `hi ada` (a group leg's output
/// framed by its gutter) and no expression text.
fn assert_prints_derived(root: &str, files: &[(&str, &str)]) {
    let (stdout, stderr, code) = run_observed(root, files);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    assert!(stdout.lines().any(|line| line.trim().trim_start_matches('\u{2502}').trim() == "hi ada"), "{stdout}\n{stderr}");
    assert!(!stdout.contains("{{"), "{stdout}\n{stderr}");
}

macro_rules! derived_shell {
    ($name:ident, body: $body:expr, route: direct) => {
        #[test]
        fn $name() {
            assert_prints_derived("sub/child.yaml", &[("sub/child.yaml", &derived_child($body))]);
        }
    };
    ($name:ident, body: $body:expr, route: $root:expr) => {
        #[test]
        fn $name() {
            assert_prints_derived("root.yaml", &[
                ("root.yaml", $root), ("sub/child.yaml", &derived_child($body)), ("task.yaml", DERIVED_TASK_FILE),
            ]);
        }
    };
}

derived_shell!(a_direct_first_row_prints_a_derived_value, body: FIRST_ROW, route: direct);
derived_shell!(a_root_reference_first_row_prints_a_derived_value, body: FIRST_ROW, route: DERIVED_ROOT_REFERENCE);
derived_shell!(a_nested_first_row_prints_a_derived_value, body: FIRST_ROW, route: DERIVED_NESTED_REFERENCE);
derived_shell!(a_group_leg_first_row_prints_a_derived_value, body: FIRST_ROW, route: DERIVED_GROUP_LEG_REFERENCE);
derived_shell!(a_task_file_first_row_prints_a_derived_value, body: FIRST_ROW, route: DERIVED_TASK_FILE_REFERENCE);
derived_shell!(a_direct_inline_child_runs_its_approved_derived_command, body: INLINE_CHILD, route: direct);
derived_shell!(a_root_reference_inline_child_runs_its_approved_derived_command, body: INLINE_CHILD, route: DERIVED_ROOT_REFERENCE);
derived_shell!(a_nested_inline_child_runs_its_approved_derived_command, body: INLINE_CHILD, route: DERIVED_NESTED_REFERENCE);
derived_shell!(a_group_leg_inline_child_runs_its_approved_derived_command, body: INLINE_CHILD, route: DERIVED_GROUP_LEG_REFERENCE);
derived_shell!(a_task_file_inline_child_runs_its_approved_derived_command, body: INLINE_CHILD, route: DERIVED_TASK_FILE_REFERENCE);
derived_shell!(a_direct_start_shell_prints_a_derived_value, body: START_SHELL, route: direct);
derived_shell!(a_nested_start_shell_prints_a_derived_value, body: START_SHELL, route: DERIVED_NESTED_REFERENCE);
derived_shell!(a_group_leg_start_shell_prints_a_derived_value, body: START_SHELL, route: DERIVED_GROUP_LEG_REFERENCE);
derived_shell!(a_task_file_start_shell_prints_a_derived_value, body: START_SHELL, route: DERIVED_TASK_FILE_REFERENCE);
derived_shell!(a_direct_inline_container_start_shell_prints_a_derived_value, body: INLINE_START_SHELL, route: direct);
derived_shell!(a_nested_inline_container_start_shell_prints_a_derived_value, body: INLINE_START_SHELL, route: DERIVED_NESTED_REFERENCE);
derived_shell!(a_direct_group_start_shell_prints_a_derived_value, body: GROUP_START_SHELL, route: direct);
derived_shell!(a_nested_group_start_shell_prints_a_derived_value, body: GROUP_START_SHELL, route: DERIVED_NESTED_REFERENCE);
derived_shell!(a_direct_shell_valued_set_captures_a_derived_value, body: SHELL_VALUED_SET, route: direct);
derived_shell!(a_nested_shell_valued_set_captures_a_derived_value, body: SHELL_VALUED_SET, route: DERIVED_NESTED_REFERENCE);
derived_shell!(a_group_leg_shell_valued_set_captures_a_derived_value, body: SHELL_VALUED_SET, route: DERIVED_GROUP_LEG_REFERENCE);
derived_shell!(a_task_file_shell_valued_set_captures_a_derived_value, body: SHELL_VALUED_SET, route: DERIVED_TASK_FILE_REFERENCE);

/// A derived value a `start` write changes before the first row runs is
/// read as the row runs with it, not frozen at launch.
#[test]
fn a_first_row_reads_a_derived_value_a_start_write_changes() {
    let child = "kind: sequence\nname: bob\ngreeting: \"hi {{ name }}\"\nstart: [{ set: { name: ada } }]\nsequence:\n  - name: work\n    shell: \"echo {{ greeting }}\"\n";
    assert_prints_derived("sub/child.yaml", &[("sub/child.yaml", child)]);
}

const LATER_ROW: &str = "sequence:\n  - name: begin\n    side_effect: { set: { started: true } }\n  - name: work\n    shell: \"echo {{ greeting }}\"\n";

derived_shell!(a_direct_later_row_prints_a_derived_value, body: LATER_ROW, route: direct);
derived_shell!(a_nested_later_row_prints_a_derived_value, body: LATER_ROW, route: DERIVED_NESTED_REFERENCE);

/// A literal property is read as written by a first-row shell and an inline
/// child alike.
#[test]
fn a_literal_property_is_read_as_written_by_first_position_shells() {
    for body in [FIRST_ROW, INLINE_CHILD] {
        let child = format!("kind: sequence\ngreeting: hi ada\n{body}");
        assert_prints_derived("sub/child.yaml", &[("sub/child.yaml", &child)]);
    }
}

/// A `side_effect:` shell is refused with its typed hint, a derived value
/// or not: it is no shell consumer of its own.
#[test]
fn a_side_effect_shell_reading_a_derived_value_is_refused_with_its_hint() {
    let child = derived_child("sequence:\n  - name: work\n    side_effect: { shell: \"echo {{ greeting }}\" }\n");
    let (stdout, stderr, code) = run_observed("sub/child.yaml", &[("sub/child.yaml", &child)]);
    assert_ne!(code, 0, "{stderr}\n{stdout}");
    assert!(stderr.contains("Run the command in a `shell:` task"), "{stderr}");
    assert!(!stdout.contains("hi "), "{stdout}");
}

// ============================================================================
// An inline list and the same list in a file
// ============================================================================
//
// The rows read the same state, isolation, fallbacks, step bindings, and
// runtime writes, and produce the same outputs, whether the list is written
// inline or in a plain list file, at the root or in a nested call.

mod extracted_lists {
    use super::*;

    /// The sender: an ordinary `index`, a key its schema isolates, and a
    /// fallback.
    const SENDER: &str = "kind: sequence\n$schema: { guarded: 'string(isolated)' }\ntopic: parent\nindex: 7\nguarded: secret\ndefault-values: { region: fallback }\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\n";

    /// Rows reading the sender's state beside their own step binding, with a
    /// runtime write between two reads.
    const ROWS: &str = "- { name: show, shell: \"echo {{ topic }} {{ index }} {{ seq.index }}/{{ seq.count }} {{ region }} {{ guarded || 'withheld' }}\" }\n- { name: write, side_effect: { set: { topic: written } } }\n- { name: after, shell: \"echo {{ topic }} {{ seq.name }}\" }\n";

    fn indented(rows: &str, prefix: &str) -> String {
        rows.lines().map(|line| format!("{prefix}{line}\n")).collect()
    }

    /// The root's own rows read the key its schema isolates; a nested call's
    /// rows are sent without it.
    fn assert_rows(nested: bool, extracted: bool, expected: &str) {
        let list = match (extracted, nested) {
            (true, _) => " ./lists/rows.yaml\n".to_string(),
            (false, true) => format!("\n{}", indented(ROWS, "      ")),
            (false, false) => format!("\n{}", indented(ROWS, "  ")),
        };
        let root = match nested {
            true => format!("{SENDER}sequence:\n  - name: outer\n    sequence:{list}"),
            false => format!("{SENDER}sequence:{list}"),
        };
        let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", &root), ("lists/rows.yaml", ROWS)], &[]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(stdout.trim(), expected, "{stderr}");
    }

    const ROOT_ROWS: &str = r#"["parent 7 1/3 fallback secret","{\"topic\":\"parent\"}","written after"]"#;
    const NESTED_ROWS: &str = r#"[["parent 7 1/3 fallback withheld","{\"topic\":\"parent\"}","written after"]]"#;

    #[test]
    fn a_root_inline_list_reads_the_senders_state() { assert_rows(false, false, ROOT_ROWS); }

    #[test]
    fn a_root_extracted_list_reads_the_same_state() { assert_rows(false, true, ROOT_ROWS); }

    #[test]
    fn a_nested_inline_list_reads_the_senders_state() { assert_rows(true, false, NESTED_ROWS); }

    #[test]
    fn a_nested_extracted_list_reads_the_same_state() { assert_rows(true, true, NESTED_ROWS); }

    /// A whole document that isolates `topic` and calls a grandchild.
    const OWNER: &str = "kind: sequence\n$schema: { topic: 'string(isolated)' }\nstart: [{ stdout: \"OWNER [{{ topic }}]\" }]\nsequence:\n  - { name: descend, sequence: ./grandchild.yaml }\n";
    const GRANDCHILD: &str = "kind: sequence\nstart: [{ stdout: \"GRAND [{{ topic }}]\" }]\nsequence: []\n";

    fn assert_owner(root: &str, owner: (&str, &str), expected: &str) {
        let root = format!("kind: sequence\ntopic: root-topic\n{root}");
        assert_root_prints(&[("root.yaml", &root), owner, ("grandchild.yaml", GRANDCHILD)], expected);
    }

    // A whole document is a sender of its own: it receives the caller's
    // value and its schema withholds it from the document it calls.
    #[test]
    fn a_whole_yaml_owner_sends_under_its_own_schema() {
        assert_owner("sequence:\n  - { name: call, sequence: ./owner.yaml }\n", ("owner.yaml", OWNER), "OWNER [root-topic]\nGRAND []");
    }

    #[test]
    fn a_whole_markdown_owner_receives_the_callers_value_and_keeps_its_own() {
        let owner = "---\n$schema: { topic: 'string(isolated)' }\nrank: 1\nstart: [{ stdout: \"OWNER [{{ topic }}] {{ rank }}\" }]\nsequence: []\n---\nReview.\n";
        assert_owner("rank: 2\nsequence:\n  - { name: call, sequence: ./owner.md }\n", ("owner.md", owner), "OWNER [root-topic] 1");
    }

    // Rows selected out of the same file are data: they run under the
    // referrer's state and schema, and the file's own declarations and
    // events stay inactive.
    #[test]
    fn rows_selected_at_the_root_send_under_the_referrers_schema() {
        assert_owner("sequence: ./owner.yaml -> sequence\n", ("owner.yaml", OWNER), "GRAND [root-topic]");
    }

    #[test]
    fn rows_selected_in_a_nested_call_send_under_the_referrers_schema() {
        assert_owner("sequence:\n  - { name: call, sequence: './owner.yaml -> sequence' }\n", ("owner.yaml", OWNER), "GRAND [root-topic]");
    }

    /// A step's generated fields and the caller's row data stay in the
    /// caller's plan: the called document reads none of them as frontmatter,
    /// and its own rows read their own step binding. An ordinary `index`
    /// property is passed like any other.
    #[test]
    fn step_metadata_stays_with_its_plan_and_an_ordinary_index_passes() {
        let root = "kind: sequence\nindex: 7\nsequence:\n  - { name: first, shell: \"echo PARENT {{ seq.name }} {{ seq.index }} {{ index }}\" }\n  - { name: outer, extra: carried, sequence: ./child.yaml }\n";
        let child = "kind: sequence\nstart: [{ stdout: \"CHILD [{{ name }}] [{{ id }}] [{{ count }}] [{{ extra }}] [{{ index }}]\" }]\nsuccess: [{ stdout: \"{{ as_json(seq.outputs) }}\" }]\nsequence:\n  - { name: inner, shell: \"echo ROW {{ seq.name }} {{ seq.index }}/{{ seq.count }} {{ index }} [{{ seq.extra || 'none' }}]\" }\n";
        assert_root_prints(&[("root.yaml", root), ("child.yaml", child)], "CHILD [] [] [] [] [7]\n[\"ROW inner 1/1 7 [none]\"]");
    }
}

// ============================================================================
// Only the sender's schema withholds a value
// ============================================================================
//
// Each row is one sender holding a key Darkmatter's baseline isolates
// (`change`), one Claudine's shared attributes isolate (`title`), one the
// registered `kind: sequence` contract isolates (`tags`), one its own
// `$schema` isolates (`guarded`), and an ordinary `topic`. The called
// document reads `topic` alone, as live state and as a fallback entry, and
// reads all five when the call's `with:` names them.

mod sender_isolation {
    use super::*;

    const READS: &str = "[{{ change }}] [{{ title }}] [{{ tags }}] [{{ guarded }}] [{{ topic }}]";

    fn child() -> String {
        format!("kind: sequence\nstart: [{{ stdout: \"CHILD {READS}\" }}]\nsequence: []\n")
    }

    const DECLARES: &str = "$schema: { guarded: 'string(isolated)' }\n";

    fn assert_child_reads(root: &str, expected: &str) {
        assert_root_prints(&[("root.yaml", root), ("child.yaml", &child())], expected);
    }

    #[test]
    fn a_whole_document_withholds_isolated_live_state() {
        let root = format!("kind: sequence\n{DECLARES}change: live\ntitle: live\ntags: [live]\nguarded: live\ntopic: live\nsequence:\n  - {{ name: call, sequence: ./child.yaml }}\n");
        assert_child_reads(&root, "CHILD [] [] [] [] [live]");
    }

    #[test]
    fn a_whole_document_withholds_isolated_fallback_entries() {
        let root = format!("kind: sequence\n{DECLARES}default-values: {{ change: fallback, title: fallback, tags: [fallback], guarded: fallback, topic: fallback }}\nsequence:\n  - {{ name: call, sequence: ./child.yaml }}\n");
        assert_child_reads(&root, "CHILD [] [] [] [] [fallback]");
    }

    #[test]
    fn a_whole_documents_call_supplies_isolated_keys_explicitly() {
        let root = format!("kind: sequence\n{DECLARES}sequence:\n  - name: call\n    sequence: ./child.yaml\n    with: {{ change: input, title: input, tags: [input], guarded: input, topic: input }}\n");
        assert_child_reads(&root, "CHILD [input] [input] [[\"input\"]] [input] [input]");
    }

    /// An inline container holding all five through its own `with:`, whose
    /// `inner` lines are its declarations and events.
    fn container(inner: &str) -> String {
        format!("kind: sequence\nsequence:\n  - name: outer\n    {DECLARES}    with: {{ change: input, title: input, tags: [input], guarded: input, topic: input }}\n{inner}")
    }

    #[test]
    fn an_inline_container_withholds_isolated_live_state() {
        let root = container(&format!("    start: [{{ stdout: \"OUTER {READS}\" }}]\n    sequence:\n      - {{ name: call, sequence: ./child.yaml }}\n"));
        assert_child_reads(&root, "OUTER [input] [input] [[\"input\"]] [input] [input]\nCHILD [] [] [] [] [input]");
    }

    #[test]
    fn an_inline_container_withholds_isolated_fallback_entries() {
        let root = "kind: sequence\nsequence:\n  - name: outer\n    $schema: { guarded: 'string(isolated)' }\n    default-values: { change: fallback, title: fallback, tags: [fallback], guarded: fallback, topic: fallback }\n    sequence:\n      - { name: call, sequence: ./child.yaml }\n";
        assert_child_reads(root, "CHILD [] [] [] [] [fallback]");
    }

    #[test]
    fn an_inline_containers_call_supplies_isolated_keys_explicitly() {
        let root = container("    sequence:\n      - name: call\n        sequence: ./child.yaml\n        with: { change: again, title: again, tags: [again], guarded: again, topic: again }\n");
        assert_child_reads(&root, "CHILD [again] [again] [[\"again\"]] [again] [again]");
    }
}

// ============================================================================
// Relative paths written in rows
// ============================================================================
//
// `leaf.md` and `note.md` exist with the same names beside the sender
// (`sub/`), beside the rows (`sub/lists/`), above both, and in the launch
// directory. A row's own `./` and `../` are read from the directory of the
// file that wrote the row, and never found anywhere else; the value the
// sender authors and the rows inherit is read from the sender's directory.
// A root's plain list and a root's `->` selection are the exception pinned
// at the end.

#[cfg(feature = "test-fixtures")]
mod row_paths {
    use super::*;

    const ROWS: &str = "- { name: same, prompt: ./leaf.md, with: { direct: ./note.md } }\n- { name: up, prompt: ../leaf.md, with: { direct: ../note.md } }\n";

    /// Stages the colliding files and `sub/root.yaml` as the sender followed
    /// by `root`, runs it from the fixture root, and returns its stdout.
    fn ran(root: &str, lists: &[(&str, String)], extra: &[&str]) -> (CliProcessFixture, String) {
        let fixture = CliProcessFixture::named("sequence-row-paths");
        fixture.install_fake_provider("goose");
        let mut files: Vec<(String, String)> = vec![("sub/root.yaml".into(), format!("kind: sequence\ninherited: ./note.md\n{root}"))];
        for dir in ["", "sub/", "sub/lists/", "lists/"] {
            files.push((format!("{dir}note.md"), format!("NOTE@/{dir}\n")));
            files.push((format!("{dir}leaf.md"), format!("---\nagent: goose\n$schema: {{ direct: file, inherited: file }}\n---\nLEAF@/{dir}\n\n::file {{{{ direct }}}}\n\n::file {{{{ inherited }}}}\n")));
        }
        files.extend(lists.iter().map(|(name, text)| (name.to_string(), text.clone())));
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
        let (stdout, stderr, code) = run_sequence_in(&fixture, "sub/root.yaml", &files, extra);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        (fixture, stdout)
    }

    fn markers(text: &str) -> Vec<String> {
        text.split_whitespace().filter(|word| word.starts_with("LEAF@") || word.starts_with("NOTE@")).map(str::to_owned).collect()
    }

    /// The directory markers each launched prompt holds: its own, its
    /// `direct` note's, and its `inherited` note's.
    fn launched(root: &str, lists: &[(&str, String)]) -> Vec<Vec<String>> {
        let (fixture, _) = ran(root, lists, &[]);
        (1..).map_while(|n| fs::read_to_string(fixture.cwd().join("launches").join(format!("launch-{n}.txt"))).ok())
            .map(|prompt| markers(&prompt))
            .collect()
    }

    /// The same markers as a dry run previews them, in task order, with
    /// nothing launched.
    fn previewed(root: &str, lists: &[(&str, String)]) -> Vec<String> {
        let (fixture, stdout) = ran(root, lists, &["--dry-run"]);
        assert!(!fixture.cwd().join("launches").exists());
        markers(&stdout)
    }

    fn indented(rows: &str, prefix: &str) -> String {
        rows.lines().map(|line| format!("{prefix}{line}\n")).collect()
    }

    /// Rows written in `sub/lists/`.
    const BESIDE_THE_ROWS: [[&str; 3]; 2] = [["LEAF@/sub/lists/", "NOTE@/sub/lists/", "NOTE@/sub/"], ["LEAF@/sub/", "NOTE@/sub/", "NOTE@/sub/"]];

    /// Rows written in `sub/root.yaml` itself.
    const BESIDE_THE_SENDER: [[&str; 3]; 2] = [["LEAF@/sub/", "NOTE@/sub/", "NOTE@/sub/"], ["LEAF@/", "NOTE@/", "NOTE@/sub/"]];

    fn whole_document() -> (&'static str, String) {
        ("sub/lists/rows.yaml", format!("kind: sequence\nsequence:\n{}", indented(ROWS, "  ")))
    }

    #[test]
    fn inline_rows_resolve_beside_the_document_that_wrote_them() {
        assert_eq!(launched(&format!("sequence:\n{}", indented(ROWS, "  ")), &[]), BESIDE_THE_SENDER);
    }

    #[test]
    fn a_root_referenced_documents_rows_resolve_beside_that_document() {
        assert_eq!(launched("sequence: ./lists/rows.yaml\n", &[whole_document()]), BESIDE_THE_ROWS);
    }

    #[test]
    fn a_nested_documents_rows_resolve_beside_that_document() {
        assert_eq!(launched("sequence:\n  - { name: outer, sequence: ./lists/rows.yaml }\n", &[whole_document()]), BESIDE_THE_ROWS);
    }

    #[test]
    fn a_nested_plain_lists_rows_resolve_beside_the_list_file() {
        assert_eq!(launched("sequence:\n  - { name: outer, sequence: ./lists/rows.yaml }\n", &[("sub/lists/rows.yaml", ROWS.to_string())]), BESIDE_THE_ROWS);
    }

    fn selection() -> (&'static str, String) {
        ("sub/lists/rows.yaml", format!("items:\n{}", indented(ROWS, "  ")))
    }

    #[test]
    fn nested_selected_rows_resolve_beside_the_file_they_were_selected_from() {
        assert_eq!(launched("sequence:\n  - { name: outer, sequence: './lists/rows.yaml -> items' }\n", &[selection()]), BESIDE_THE_ROWS);
    }

    #[test]
    fn a_root_plain_lists_rows_resolve_beside_the_list_file() {
        assert_eq!(launched("sequence: ./lists/rows.yaml\n", &[("sub/lists/rows.yaml", ROWS.to_string())]), BESIDE_THE_ROWS);
    }

    #[test]
    fn rows_selected_at_the_root_resolve_beside_the_file_they_were_selected_from() {
        assert_eq!(launched("sequence: ./lists/rows.yaml -> items\n", &[selection()]), BESIDE_THE_ROWS);
    }

    #[test]
    fn a_dry_run_previews_a_root_plain_lists_rows_beside_the_list_file() {
        assert_eq!(previewed("sequence: ./lists/rows.yaml\n", &[("sub/lists/rows.yaml", ROWS.to_string())]), BESIDE_THE_ROWS.concat());
    }

    #[test]
    fn a_dry_run_previews_rows_selected_at_the_root_beside_the_file_they_were_selected_from() {
        assert_eq!(previewed("sequence: ./lists/rows.yaml -> items\n", &[selection()]), BESIDE_THE_ROWS.concat());
    }

    /// An operator reshapes the selected rows without moving them: the paths
    /// they write still resolve beside the file they were selected from.
    fn reshaped(executable: &str, name: &str) -> (&'static str, String) {
        ("sub/lists/rows.yaml", format!("items:\n{}", indented(&ROWS.replace("prompt:", executable).replace("name:", name), "  ")))
    }

    #[test]
    fn rows_a_root_selection_maps_resolve_beside_the_file_they_were_selected_from() {
        assert_eq!(launched("sequence: './lists/rows.yaml -> items::map(doc, prompt)'\n", &[reshaped("doc:", "name:")]), BESIDE_THE_ROWS);
    }

    #[test]
    fn rows_a_root_selection_names_by_template_resolve_beside_the_file_they_were_selected_from() {
        assert_eq!(launched("sequence: \"./lists/rows.yaml -> items::template(label + '-row')\"\n", &[reshaped("prompt:", "label:")]), BESIDE_THE_ROWS);
    }

    #[test]
    fn rows_a_nested_selection_maps_resolve_beside_the_file_they_were_selected_from() {
        assert_eq!(
            launched("sequence:\n  - { name: outer, sequence: './lists/rows.yaml -> items::map(doc, prompt)' }\n", &[reshaped("doc:", "name:")]),
            BESIDE_THE_ROWS,
        );
    }
}

// ============================================================================
// A root's runtime writes are inherited by the document it references
// ============================================================================
//
// A root `sequence: child.yaml` calls `child.yaml` like a nested task would.
// What the root's `initialize` writes is the root's live state: the child
// inherits it only for a key it leaves unset, and the child's own value wins
// otherwise, in the command it runs, the command approved for it, and the
// guard that decides whether a row runs. A write a child row makes stays the
// child's own value for its later rows. A list with no document of its own
// (inline, or an extracted plain list) is the root's own scope and reads the
// root's write.

mod root_runtime_writes {
    use super::*;

    const WRITING_ROOT: &str = "kind: sequence\nrank: 9\ninitialize: [{ set: { rank: 8, colour: red } }]\nsequence: ./sub/child.yaml\n";

    /// Rows reading `rank` before and after the child's own write, a guard
    /// on the child's value, and a key only the root writes.
    const ROWS: &str = "- { name: observe, shell: \"echo RANK={{ rank }}\" }\n- { name: guarded, when: \"rank == 1\", shell: echo GUARDED }\n- { name: colour, shell: \"echo COLOUR={{ colour }}\" }\n- { name: write, side_effect: { set: { rank: 5 } } }\n- { name: after, shell: \"echo AFTER={{ rank }}\" }\n- { name: written, when: \"rank == 5\", shell: echo WRITTEN }\n";

    fn indented(rows: &str, prefix: &str) -> String {
        rows.lines().map(|line| format!("{prefix}{line}\n")).collect()
    }

    fn child() -> String {
        format!("kind: sequence\n$schema:\n  rank: number(required)\nrank: 1\nsequence:\n{}", indented(ROWS, "  "))
    }

    /// The lines the rows printed, in order.
    fn printed(stdout: &str) -> Vec<&str> {
        stdout.lines().map(str::trim)
            .filter(|line| ["RANK=", "GUARDED", "COLOUR=", "AFTER=", "WRITTEN"].iter().any(|start| line.starts_with(start)))
            .collect()
    }

    #[test]
    fn a_root_referenced_documents_rows_keep_its_value_over_a_root_initialize_write() {
        let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", WRITING_ROOT), ("sub/child.yaml", &child())]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(printed(&stdout), ["RANK=1", "GUARDED", "COLOUR=red", "AFTER=5", "WRITTEN"], "{stdout}\n{stderr}");
    }

    #[test]
    fn a_nested_documents_rows_keep_its_value_over_a_root_initialize_write() {
        let root = WRITING_ROOT.replace("sequence: ./sub/child.yaml\n", "sequence:\n  - { name: nested, sequence: ./sub/child.yaml }\n");
        let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", &root), ("sub/child.yaml", &child())]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(printed(&stdout), ["RANK=1", "GUARDED", "COLOUR=red", "AFTER=5", "WRITTEN"], "{stdout}\n{stderr}");
    }

    // The child's schema refuses the root's value; the child's own valid
    // value is the one judged.
    #[test]
    fn a_root_referenced_document_is_judged_by_its_own_value_not_a_root_initialize_write() {
        let root = WRITING_ROOT.replace("rank: 8", "rank: bad");
        let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", &root), ("sub/child.yaml", &child())]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(printed(&stdout), ["RANK=1", "GUARDED", "COLOUR=red", "AFTER=5", "WRITTEN"], "{stdout}\n{stderr}");
    }

    /// The root's own rows, inline or in an extracted plain list, read the
    /// root's write over its authored value.
    fn assert_root_rows(extracted: bool) {
        let rows = ROWS.replace("rank == 1", "rank == 8");
        let list = match extracted {
            true => " ./lists/rows.yaml\n".to_string(),
            false => format!("\n{}", indented(&rows, "  ")),
        };
        let root = WRITING_ROOT.replace("sequence: ./sub/child.yaml\n", &format!("sequence:{list}"));
        let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", &root), ("lists/rows.yaml", &rows)]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(printed(&stdout), ["RANK=8", "GUARDED", "COLOUR=red", "AFTER=5", "WRITTEN"], "{stdout}\n{stderr}");
    }

    /// Runs `root.yaml` with no provider flag, a fake `goose` installed and
    /// no other provider, and returns the prompt the one launch received.
    #[cfg(feature = "test-fixtures")]
    fn launched_prompt(root: &str, child: &str) -> String {
        launched_prompt_of(&[("root.yaml", root), ("sub/child.yaml", child), ("sub/p.md", "---
$schema: { rank: number }
---
RANK={{ rank }} COLOUR={{ colour }}
")])
    }

    /// [`launched_prompt`] over `files`.
    #[cfg(feature = "test-fixtures")]
    fn launched_prompt_of(files: &[(&str, &str)]) -> String {
        let fixture = CliProcessFixture::named("sequence-root-writes-prompt");
        fixture.install_fake_provider("goose");
        for &(name, contents) in files {
            let path = fixture.cwd().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        let output = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches"))
            .args(["sequence", "--yolo", "--silent"]).arg(fixture.cwd().join("root.yaml")).assert().get_output().clone();
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.status.code(), Some(0), "{stderr}");
        let launches = fixture.cwd().join("launches");
        assert!(!launches.join("launch-2.txt").exists());
        fs::read_to_string(launches.join("launch-1.txt")).unwrap()
    }

    /// A prompt row's document inherits the referenced document's value,
    /// and the provider that document names launches, not the one the root
    /// wrote (`codex`, which is not installed).
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_root_referenced_documents_prompt_row_reads_its_value_and_agent_over_root_writes() {
        let root = "kind: sequence
rank: 9
initialize: [{ set: { rank: bad, colour: red, agent: codex } }]
sequence: ./sub/child.yaml
";
        let child = "kind: sequence
$schema:
  rank: number(required)
rank: 1
agent: goose
sequence:
  - { name: p, prompt: ./p.md }
";
        let prompt = launched_prompt(root, child);
        assert!(prompt.contains("RANK=1 COLOUR=red"), "{prompt}");
    }

    // A run that stops before any row reports what the referenced document
    // inherits from the root's write as that write, never as a setter.
    #[test]
    fn a_preflight_report_names_an_inherited_root_write_as_the_write() {
        let root = WRITING_ROOT.replace("rank: 8", "rank: bad");
        let child = child().replace("rank: 1\n", "");
        let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", &root), ("sub/child.yaml", &child)]);
        assert_ne!(code, 0, "{stderr}\n{stdout}");
        assert!(printed(&stdout).is_empty(), "{stdout}");
        assert!(stderr.contains("/rank") && stderr.contains("lifecycle `set`"), "{stderr}");
        assert!(!stderr.contains("setter"), "{stderr}");
    }

    #[test]
    fn a_roots_inline_rows_read_its_initialize_write() { assert_root_rows(false); }

    #[test]
    fn a_roots_extracted_rows_read_its_initialize_write() { assert_root_rows(true); }

    /// Writes `files` and runs `args` on `root.yaml` with a fake `goose`
    /// installed; returns stdout, ANSI-free stderr, and the exit code.
    #[cfg(feature = "test-fixtures")]
    fn run_with(files: &[(&str, &str)], args: &[&str]) -> (String, String, i32) {
        let fixture = CliProcessFixture::named("sequence-root-writes-check");
        fixture.install_fake_provider("goose");
        for (name, contents) in files {
            let path = fixture.cwd().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        let output = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches"))
            .args(["sequence", "--goose"]).args(args).arg(fixture.cwd().join("root.yaml")).assert().get_output().clone();
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        let flat = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
        (strip_ansi(&String::from_utf8_lossy(&output.stdout)), flat, output.status.code().unwrap_or(-1))
    }

    /// A referenced document whose one row composes `sub/p.md`.
    #[cfg(feature = "test-fixtures")]
    const PROMPT_CHILD: &str = "kind: sequence\nrank: 1\nsequence:\n  - { name: p, prompt: ./p.md }\n";

    #[cfg(feature = "test-fixtures")]
    fn prompt_doc(schema: &str) -> String {
        format!("---\n$schema: {{ rank: {schema} }}\n---\nRANK={{{{ rank }}}} COLOUR={{{{ colour }}}}\n")
    }

    // The referenced document decides `rank` whatever the root writes, so
    // the dry run previews its value; `colour`, which only the root writes,
    // stays known only at launch.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_previews_a_root_referenced_documents_own_value_over_a_root_initialize_write() {
        let files = [("root.yaml", WRITING_ROOT), ("sub/child.yaml", PROMPT_CHILD), ("sub/p.md", &prompt_doc("number"))];
        let (stdout, stderr, _) = run_with(&files, &["--dry-run"]);
        assert!(stdout.contains("RANK=1 COLOUR={{ colour }}"), "{stdout}\n{stderr}");
        assert!(!stderr.contains("reads `rank`") && stderr.contains("reads `colour`"), "{stderr}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_judges_a_root_referenced_documents_own_value_by_the_prompts_schema() {
        let files = [("root.yaml", WRITING_ROOT), ("sub/child.yaml", PROMPT_CHILD), ("sub/p.md", &prompt_doc("number(max(0))"))];
        let (stdout, stderr, code) = run_with(&files, &["--dry-run"]);
        assert_eq!(code, 2, "{stdout}\n{stderr}");
        assert!(stderr.contains("/rank") && !stderr.contains("reads `rank`"), "{stderr}");
    }

    // Control: a document that leaves `rank` unset inherits the root's
    // write, which only the run knows.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_leaves_a_root_initialize_write_a_referenced_document_inherits_unchecked() {
        let child = PROMPT_CHILD.replace("rank: 1\n", "");
        let files = [("root.yaml", WRITING_ROOT), ("sub/child.yaml", child.as_str()), ("sub/p.md", &prompt_doc("number(max(0))"))];
        let (stdout, stderr, code) = run_with(&files, &["--dry-run"]);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(stdout.contains("RANK={{ rank }}"), "{stdout}\n{stderr}");
        assert!(stderr.contains("reads `rank`") && !stderr.contains("/rank"), "{stderr}");
    }

    // A prompt the root's own row calls decides `rank` with its own value;
    // one that leaves it unset reads the write.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_previews_a_root_rows_prompt_value_over_a_root_initialize_write() {
        let root = WRITING_ROOT.replace("sequence: ./sub/child.yaml\n", "sequence:\n  - { name: p, prompt: ./p.md }\n  - { name: q, prompt: ./q.md }\n");
        let files = [("root.yaml", root.as_str()), ("p.md", "---\nrank: 1\n---\nP RANK={{ rank }}\n"), ("q.md", "Q RANK={{ rank }}\n")];
        let (stdout, stderr, code) = run_with(&files, &["--dry-run"]);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(stdout.contains("P RANK=1") && stdout.contains("Q RANK={{ rank }}"), "{stdout}\n{stderr}");
    }

    /// A root that writes `rank` and whose first row calls `p.md`, which
    /// authors `rank: 1` and accepts at most 2; `second` is the next row.
    #[cfg(feature = "test-fixtures")]
    fn setter_files(second: &str) -> Vec<(&'static str, String)> {
        vec![
            ("root.yaml", format!("kind: sequence\ninitialize: [{{ set: {{ rank: 8 }} }}]\nsequence:\n  - {{ name: p, prompt: ./p.md }}\n  - {{ name: q, prompt: {second} }}\n")),
            ("p.md", "---\n$schema: { rank: number(max(2)) }\nrank: 1\n---\nP RANK={{ rank }}\n".to_string()),
        ]
    }

    #[cfg(feature = "test-fixtures")]
    fn run_setter(second: &str) -> (String, String, i32) {
        let files = setter_files(second);
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        run_with(&files, &["--yolo", "rank=3"])
    }

    // A called document takes a setter as the command captured it, over its
    // own value, even where the root's write replaced that setter in the
    // root's own view: the run refuses the setter's 3 at the row's turn.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_prompt_row_reads_a_setter_the_root_rewrote_as_captured() {
        let (stdout, stderr, code) = run_setter("./p.md");
        assert_ne!(code, 0, "{stdout}\n{stderr}");
        assert!(stderr.contains("3 is greater than the maximum of 2") && stderr.contains("comes from a setter"), "{stderr}");
    }

    // The preflight report of a run that stops before any row reads the row's
    // document as that run would: the captured setter, not the root's write.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_preflight_report_reads_a_setter_the_root_rewrote_as_captured() {
        let (stdout, stderr, code) = run_setter("./nope.md");
        assert_ne!(code, 0, "{stdout}\n{stderr}");
        assert!(stderr.contains("nope.md"), "the run stops at preflight: {stderr}");
        assert!(stderr.contains("3 is greater than the maximum of 2") && stderr.contains("comes from a setter"), "{stderr}");
    }

    /// A referenced document (`nested` reaches it through a root row) whose
    /// one row calls `sub/p.md` with `with: { label: "r{{ rank }}" }`, and
    /// which authors `rank: 1` when `authored`.
    #[cfg(feature = "test-fixtures")]
    fn with_files(nested: bool, authored: bool) -> Vec<(&'static str, String)> {
        let root = if nested {
            WRITING_ROOT.replace("sequence: ./sub/child.yaml\n", "sequence:\n  - { name: nested, sequence: ./sub/child.yaml }\n")
        } else {
            WRITING_ROOT.to_string()
        };
        let rank = if authored { "rank: 1\n" } else { "" };
        vec![
            ("root.yaml", root),
            ("sub/child.yaml", format!("kind: sequence\n{rank}sequence:\n  - {{ name: p, prompt: ./p.md, with: {{ label: \"r{{{{ rank }}}}\" }} }}\n")),
            ("sub/p.md", "---\n$schema: { label: string }\n---\nLABEL={{ label }}\n".to_string()),
        ]
    }

    #[cfg(feature = "test-fixtures")]
    fn dry_run_with(nested: bool, authored: bool) -> (String, String, i32) {
        let files = with_files(nested, authored);
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        run_with(&files, &["--dry-run"])
    }

    // A `with:` value the referenced document's row evaluates reads that
    // document's own `rank`, not the root's write it would inherit.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_evaluates_a_referenced_rows_with_by_its_documents_own_value() {
        let (stdout, stderr, code) = dry_run_with(false, true);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(stdout.contains("LABEL=r1"), "{stdout}\n{stderr}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_evaluates_a_nested_rows_with_by_its_documents_own_value() {
        let (stdout, stderr, code) = dry_run_with(true, true);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(stdout.contains("LABEL=r1"), "{stdout}\n{stderr}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_referenced_rows_with_reads_its_documents_own_value_when_run() {
        let mut files = with_files(false, true);
        files[1].1 = files[1].1.replace("kind: sequence\n", "kind: sequence\nagent: goose\n");
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        let prompt = launched_prompt_of(&files);
        assert!(prompt.contains("LABEL=r1"), "{prompt}");
    }

    // Control: a document that leaves `rank` unset reads the root's write,
    // so the value is known only at the task's turn.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_leaves_a_referenced_rows_with_reading_an_inherited_root_write_late() {
        let (stdout, stderr, _) = dry_run_with(false, false);
        assert!(!stdout.contains("LABEL=r"), "{stdout}\n{stderr}");
        assert!(stdout.contains("LABEL={{ label }}"), "{stdout}\n{stderr}");
    }

    /// The root writes `rank` and `colour` in its `start` stack instead of
    /// `initialize`.
    fn start_root(root: &str) -> String {
        root.replace("initialize: [{ set: { rank: 8, colour: red } }]", "start: [{ set: { rank: 8, colour: red } }]")
    }

    // A write the root's `start` makes reaches a referenced document the way
    // an `initialize` one does: beneath that document's own value. (A shell
    // row reading a key only `start` writes is refused at preflight, so the
    // `colour` row is left out.)
    #[test]
    fn a_root_referenced_documents_rows_keep_its_value_over_a_root_start_write() {
        let child = child().replace("  - { name: colour, shell: \"echo COLOUR={{ colour }}\" }\n", "");
        let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", &start_root(WRITING_ROOT)), ("sub/child.yaml", &child)]);
        assert_eq!(code, 0, "{stderr}\n{stdout}");
        assert_eq!(printed(&stdout), ["RANK=1", "GUARDED", "AFTER=5", "WRITTEN"], "{stdout}\n{stderr}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_root_referenced_documents_prompt_row_reads_its_value_over_a_root_start_write() {
        let prompt = launched_prompt(&start_root(WRITING_ROOT), &PROMPT_CHILD.replace("kind: sequence\n", "kind: sequence\nagent: goose\n"));
        assert!(prompt.contains("RANK=1 COLOUR=red"), "{prompt}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_previews_a_root_referenced_documents_own_value_over_a_root_start_write() {
        let root = start_root(WRITING_ROOT);
        let files = [("root.yaml", root.as_str()), ("sub/child.yaml", PROMPT_CHILD), ("sub/p.md", &prompt_doc("number"))];
        let (stdout, stderr, _) = run_with(&files, &["--dry-run"]);
        assert!(stdout.contains("RANK=1 COLOUR={{ colour }}"), "{stdout}\n{stderr}");
        assert!(!stderr.contains("reads `rank`") && stderr.contains("reads `colour`"), "{stderr}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_evaluates_a_referenced_rows_with_by_its_own_value_over_a_root_start_write() {
        let mut files = with_files(false, true);
        files[0].1 = start_root(&files[0].1);
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        let (stdout, stderr, code) = run_with(&files, &["--dry-run"]);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(stdout.contains("LABEL=r1"), "{stdout}\n{stderr}");
    }

    // Control: unset in the referenced document, the root's `start` write is
    // what it reads, known only at launch.
    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_leaves_a_root_start_write_a_referenced_document_inherits_unchecked() {
        let root = start_root(WRITING_ROOT);
        let child = PROMPT_CHILD.replace("rank: 1\n", "");
        let files = [("root.yaml", root.as_str()), ("sub/child.yaml", child.as_str()), ("sub/p.md", &prompt_doc("number(max(0))"))];
        let (stdout, stderr, code) = run_with(&files, &["--dry-run"]);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(stdout.contains("RANK={{ rank }}"), "{stdout}\n{stderr}");
        assert!(stderr.contains("reads `rank`") && !stderr.contains("/rank"), "{stderr}");
    }

    /// A root whose `start` writes `colour` and whose rows are `rows`.
    fn start_colour_root(rows: &str) -> String {
        format!("kind: sequence\nstart: [{{ set: {{ colour: red }} }}]\nsequence:{rows}")
    }

    const COLOUR_ROW: &str = "- { name: colour, shell: \"echo COLOUR={{ colour }}\" }\n";

    fn colour_child() -> String {
        format!("kind: sequence\nsequence:\n{}", indented(COLOUR_ROW, "  "))
    }

    /// Runs `root` beside the colour child, refused before any row runs as
    /// a missing `colour`: a shell command reads its template values at
    /// preflight, before the root's `start` fires, and a key only a runtime
    /// `set` writes is not one of the late values (`seq.outputs`, `loop`,
    /// `group`) left for the task's turn.
    fn assert_start_only_read_refused(root: &str) {
        let (stdout, stderr, code) = run_observed("root.yaml", &[("root.yaml", root), ("sub/child.yaml", &colour_child())]);
        assert_ne!(code, 0, "{stderr}\n{stdout}");
        assert!(printed(&stdout).is_empty(), "{stdout}");
        assert!(stderr.contains("Sequence preflight") && stderr.contains("parameters/missing") && stderr.contains("`colour`"), "{stderr}");
    }

    #[test]
    fn a_roots_inline_shell_row_reading_a_key_only_its_start_writes_is_refused_at_preflight() {
        assert_start_only_read_refused(&start_colour_root(&format!("\n{}", indented(COLOUR_ROW, "  "))));
    }

    #[test]
    fn a_referenced_documents_shell_row_reading_a_key_only_the_roots_start_writes_is_refused_at_preflight() {
        assert_start_only_read_refused(&start_colour_root(" ./sub/child.yaml\n"));
    }

    /// The dry run reports the same refusal the run's preflight makes.
    #[cfg(feature = "test-fixtures")]
    fn assert_dry_run_refuses(root: &str) {
        let (stdout, stderr, code) = run_with(&[("root.yaml", root), ("sub/child.yaml", &colour_child())], &["--dry-run"]);
        assert_eq!(code, 2, "{stdout}\n{stderr}");
        assert!(stderr.contains("parameters/missing") && stderr.contains("`colour`"), "{stderr}");
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_refuses_an_inline_shell_row_reading_a_key_only_the_roots_start_writes() {
        assert_dry_run_refuses(&start_colour_root(&format!("\n{}", indented(COLOUR_ROW, "  "))));
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_dry_run_refuses_a_referenced_shell_row_reading_a_key_only_the_roots_start_writes() {
        assert_dry_run_refuses(&start_colour_root(" ./sub/child.yaml\n"));
    }
}

// ============================================================================
// `yolo` through `::file`
// ============================================================================
//
// `yolo` passes down like any other value: a root sequence's `yolo: true`
// reaches its `prompt:` task, and that document's `::file` child reads it.
// The document's own `boolean(isolated)` marker stops it there.

#[cfg(feature = "test-fixtures")]
mod yolo_transclusion {
    use super::*;

    /// Runs a root authoring `yolo: true` (and no `--yolo`) whose one task is
    /// `leaf.md`, which declares `leaf_schema` and includes `child.md`, and
    /// returns the line `child.md` composed into the launched prompt. The
    /// leaf itself always reads the value it received.
    fn child_line(leaf_schema: &str) -> String {
        let fixture = CliProcessFixture::named("sequence-yolo-transclusion");
        fixture.install_fake_provider("goose");
        let files = [
            ("root.yaml", "kind: sequence\nyolo: true\nsequence:\n  - { name: leaf, prompt: ./leaf.md }\n".to_owned()),
            ("leaf.md", format!("---\nagent: goose\n{leaf_schema}---\nLEAF yolo={{{{ yolo }}}}\n\n::file ./child.md\n")),
            ("child.md", "CHILD yolo={{ yolo || 'unset' }}\n".to_owned()),
        ];
        for (name, text) in &files {
            fs::write(fixture.cwd().join(name), text).unwrap();
        }
        let output = fixture
            .command()
            .env("FAKE_DIR", fixture.cwd().join("launches"))
            .args(["sequence", "--silent"])
            .arg(fixture.cwd().join("root.yaml"))
            .output()
            .unwrap();
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.status.code(), Some(0), "{stderr}");
        let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
        assert!(!fixture.cwd().join("launches/launch-2.txt").exists());
        assert!(prompt.contains("LEAF yolo=true"), "{prompt}");
        prompt.lines().find(|line| line.starts_with("CHILD")).unwrap_or_else(|| panic!("{prompt}")).to_owned()
    }

    #[test]
    fn an_included_child_reads_the_yolo_its_includer_received() {
        assert_eq!(child_line(""), "CHILD yolo=true");
    }

    #[test]
    fn an_includers_isolated_yolo_does_not_reach_its_included_child() {
        assert_eq!(child_line("$schema:\n  yolo: boolean(isolated)\n"), "CHILD yolo=unset");
    }
}
