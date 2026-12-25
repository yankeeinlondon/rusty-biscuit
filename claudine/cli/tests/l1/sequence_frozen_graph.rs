//! A container's discovered children stay frozen for the invocation: an
//! earlier task that adds a child to a container's source, using a command the
//! invocation already approved, never changes which children run or their order.
//! Nor does a `$state` added to a source on disk, or a value a template read
//! changing across a loop pass or retry: rows keep their planned ids and
//! template-derived state, and are never typed again.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

/// Writes each `(name, contents)` file into a private workspace, runs the
/// `root` document as a sequence, and returns its stdout and exit code.
fn run_sequence(root: &str, files: &[(&str, &str)]) -> (String, String, i32) {
    let fixture = CliProcessFixture::named("sequence-frozen-graph");
    // Rows run a templated `echo`, which Windows has no program for.
    #[cfg(feature = "test-fixtures")]
    fixture.install_echo();
    // `--yolo` requests the provider's bypass and approves no shell command.
    crate::common::write_shell_permissions(fixture.home(), "prefix echo\n");
    for (name, contents) in files {
        let path = fixture.cwd().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    let output = fixture.command().args(["sequence", "--goose", "--yolo", "--silent"])
        .arg(fixture.cwd().join(root)).assert().get_output().clone();
    assert!(!fixture.audio_spool().exists());
    (strip_ansi(&String::from_utf8_lossy(&output.stdout)),
     strip_ansi(&String::from_utf8_lossy(&output.stderr)), output.status.code().unwrap_or(-1))
}

/// Replaces the path an `append_line` step reports as its output with
/// `<rewrite>`, so expectations do not depend on the private workspace path.
///
/// The path is redacted in the text, before JSON parsing: the `stdout` action
/// prints `\\` as `\`, so a Windows path reaches stdout with bare backslashes.
fn redact_rewrites(stdout: &str) -> String {
    let mut redacted = String::with_capacity(stdout.len());
    let mut rest = stdout;
    while let Some(open) = rest.find('"') {
        let Some(len) = rest[open + 1..].find('"') else { break };
        let quoted = &rest[open + 1..open + 1 + len];
        redacted.push_str(&rest[..open]);
        if quoted.ends_with(".yaml") {
            redacted.push_str("\"<rewrite>\"");
        } else {
            redacted.push_str(&rest[open..open + len + 2]);
        }
        rest = &rest[open + len + 2..];
    }
    redacted.push_str(rest);
    let value: serde_json::Value = serde_json::from_str(&redacted)
        .unwrap_or_else(|error| panic!("stdout is not JSON ({error}): {stdout}"));
    value.to_string()
}

macro_rules! frozen_graph {
    ($name:ident, root: $root:literal, files: [$(($file:literal, $contents:expr)),* $(,)?], expected: $expected:literal) => {
        #[test]
        fn $name() {
            let (stdout, stderr, code) = run_sequence($root, &[$(($file, $contents)),*]);
            assert_eq!(code, 0, "{stderr}\n{stdout}");
            assert_eq!(redact_rewrites(stdout.trim()), $expected, "{stderr}");
        }
    };
}

/// A root that rewrites `$target` by appending `$line`, then runs `$step`.
macro_rules! rewriting_root {
    ($target:literal, $line:literal, $step:literal) => {
        concat!("kind: sequence\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n",
            "  - name: rewrite\n    side_effect: { append_line: [", $target, ", '", $line, "'] }\n",
            "  - ", $step, "\n")
    };
}

frozen_graph!(root_sequence_keeps_its_steps_when_its_own_file_changes,
    root: "root.yaml",
    files: [("root.yaml", "kind: sequence\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - name: rewrite\n    side_effect: { append_line: [root.yaml, '  - { name: added, shell: echo child }'] }\n  - { name: original, shell: echo child }\n")],
    expected: r#"["<rewrite>","child"]"#);

frozen_graph!(referenced_nested_sequence_keeps_its_discovered_children,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("child.yaml", "  - { name: added, shell: echo child }", "{ name: nested, sequence: child.yaml }")),
        ("child.yaml", "kind: sequence\nsequence:\n  - { name: original, shell: echo child }\n"),
    ],
    expected: r#"["<rewrite>",["child"]]"#);

frozen_graph!(inline_nested_sequence_keeps_its_discovered_children,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("outer.yaml", "      - { name: added, shell: echo child }", "{ name: outer, sequence: outer.yaml }")),
        ("outer.yaml", "kind: sequence\nsequence:\n  - name: nested\n    sequence:\n      - { name: original, shell: echo child }\n"),
    ],
    expected: r#"["<rewrite>",[["child"]]]"#);

frozen_graph!(inline_group_keeps_its_discovered_legs,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("outer.yaml", "        - { name: added, shell: echo child }", "{ name: outer, sequence: outer.yaml }")),
        ("outer.yaml", "kind: sequence\nsequence:\n  - name: checks\n    group:\n      name: checks\n      tasks:\n        - { name: original, shell: echo child }\n"),
    ],
    expected: r#"["<rewrite>",[{"original":"child"}]]"#);

frozen_graph!(referenced_group_keeps_its_discovered_legs,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("group.yaml", "  - { name: added, shell: echo child }", "{ name: checks, group: group.yaml }")),
        ("group.yaml", "kind: group\nname: checks\ntasks:\n  - { name: original, shell: echo child }\n"),
    ],
    expected: r#"["<rewrite>",{"original":"child"}]"#);

frozen_graph!(catalog_group_keeps_its_discovered_legs,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("catalog.yaml", "      - { name: added, shell: echo child }", "{ name: checks, group: checks@catalog.yaml }")),
        ("catalog.yaml", "kind: group-catalog\ngroups:\n  - name: checks\n    tasks:\n      - { name: original, shell: echo child }\n"),
    ],
    expected: r#"["<rewrite>",{"original":"child"}]"#);

frozen_graph!(external_task_sequence_keeps_its_discovered_children,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("child.yaml", "  - { name: added, shell: echo child }", "{ name: nested, task: task.yaml }")),
        ("task.yaml", "kind: task\nsequence: child.yaml\n"),
        ("child.yaml", "kind: sequence\nsequence:\n  - { name: original, shell: echo child }\n"),
    ],
    expected: r#"["<rewrite>",["child"]]"#);

frozen_graph!(external_task_group_keeps_its_discovered_legs,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("group.yaml", "  - { name: added, shell: echo child }", "{ name: checks, task: task.yaml }")),
        ("task.yaml", "kind: task\ngroup: group.yaml\n"),
        ("group.yaml", "kind: group\nname: checks\ntasks:\n  - { name: original, shell: echo child }\n"),
    ],
    expected: r#"["<rewrite>",{"original":"child"}]"#);

frozen_graph!(nested_sequence_retry_runs_its_discovered_children,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nready: false\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - { name: nested, sequence: child.yaml }\n"),
        ("child.yaml", "kind: sequence\nfailure: [{ retry: { max_attempts: 1, with: { ready: true } } }]\nsequence:\n  - { name: original, shell: echo child }\n  - name: rewrite\n    side_effect: { append_line: [child.yaml, '  - { name: added, shell: echo child }'] }\n  - name: gate\n    sequence: []\n    start: [{ when: \"!ready\", then: [{ error: not-ready }] }]\n"),
    ],
    expected: r#"[["child","<rewrite>",[]]]"#);

frozen_graph!(root_retry_runs_the_discovered_children_of_a_changed_reference,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nready: false\nfailure: [{ retry: { max_attempts: 1, with: { ready: true } } }]\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - { name: nested, sequence: child.yaml }\n  - name: rewrite\n    side_effect: { append_line: [child.yaml, '  - { name: added, shell: echo child }'] }\n  - name: gate\n    sequence: []\n    start: [{ when: \"!ready\", then: [{ error: not-ready }] }]\n"),
        ("child.yaml", "kind: sequence\nsequence:\n  - { name: original, shell: echo child }\n"),
    ],
    expected: r#"[["child"],"<rewrite>",[]]"#);

frozen_graph!(group_retry_runs_its_discovered_legs,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nready: false\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - { name: checks, group: group.yaml }\n"),
        ("group.yaml", "kind: group\nname: checks\nfailure: [{ retry: { max_attempts: 1, with: { ready: true } } }]\ntasks:\n  - name: gate\n    sequence:\n      - { name: original, shell: echo child }\n      - name: rewrite\n        side_effect: { append_line: [group.yaml, '  - { name: added, shell: echo child }'] }\n      - name: check\n        sequence: []\n        start: [{ when: \"!ready\", then: [{ error: not-ready }] }]\n"),
    ],
    expected: r#"[{"gate":["child","<rewrite>",[]]}]"#);

// ============================================================================
// Declarations and document inputs across rereads, passes, and retries
// ============================================================================

// A `$state` added to a referenced document's root never types the rows its
// reread keeps: they lack `color`, and still run.
frozen_graph!(a_reread_root_state_declaration_never_retypes_a_referenced_documents_rows,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("child.yaml", "$state: { color: string(required) }", "{ name: nested, sequence: child.yaml }")),
        ("child.yaml", "kind: sequence\nsequence:\n  - { name: a, shell: \"echo {{ seq.who }}\" }\ntemplate:\n  who: original\n"),
    ],
    expected: r#"["<rewrite>",["original"]]"#);

frozen_graph!(a_reread_state_declaration_never_retypes_the_roots_inline_container,
    root: "root.yaml",
    files: [("root.yaml", "kind: sequence\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - name: rewrite\n    side_effect: { append_line: [root.yaml, '    $state: { color: string(required) }'] }\n  - name: outer\n    sequence:\n      - { name: a, shell: \"echo {{ seq.who }}\" }\n    template:\n      who: original\n")],
    expected: r#"["<rewrite>",["original"]]"#);

// Regression: a nested reread read only its own rows as authored, so an
// inline container one level down was normalized again under its current
// `$state` and its frozen rows failed state validation.
frozen_graph!(a_reread_state_declaration_never_retypes_an_inline_container_inside_a_referenced_document,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("outer.yaml", "    $state: { color: string(required) }", "{ name: nested, sequence: outer.yaml }")),
        ("outer.yaml", "kind: sequence\nsequence:\n  - name: outer\n    sequence:\n      - { name: a, shell: \"echo {{ seq.who }}\" }\n    template:\n      who: original\n"),
    ],
    expected: r#"["<rewrite>",[["original"]]]"#);

// Regression: as above, through a group's reread of its changed file.
frozen_graph!(a_reread_state_declaration_never_retypes_a_group_legs_inline_container,
    root: "root.yaml",
    files: [
        ("root.yaml", rewriting_root!("group.yaml", "    $state: { color: string(required) }", "{ name: checks, group: group.yaml }")),
        ("group.yaml", "kind: group\nname: checks\ntasks:\n  - name: leg\n    sequence:\n      - { name: a, shell: \"echo {{ seq.who }}\" }\n    template:\n      who: original\n"),
    ],
    expected: r#"["<rewrite>",{"leg":["original"]}]"#);

// A root retry after a `$state` was added to a referenced document runs the
// first attempt's graph: its rows, which lack `color`, are not typed again.
frozen_graph!(a_root_retry_after_a_state_declaration_edit_runs_the_untyped_rows,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nready: false\nfailure: [{ retry: { max_attempts: 1, with: { ready: true } } }]\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - { name: nested, sequence: child.yaml }\n  - name: rewrite\n    side_effect: { append_line: [child.yaml, '$state: { color: string(required) }'] }\n  - name: gate\n    sequence: []\n    start: [{ when: \"!ready\", then: [{ error: not-ready }] }]\n"),
        ("child.yaml", "kind: sequence\nsequence:\n  - { name: a, shell: \"echo {{ seq.who }}\" }\ntemplate:\n  who: original\n"),
    ],
    expected: r#"[["original"],"<rewrite>",[]]"#);

// A template is filled when the graph is built: `mark`'s write is read
// directly on pass 2 but never refills `who`.
frozen_graph!(a_template_keeps_its_planned_value_across_loop_passes,
    root: "root.yaml",
    files: [("root.yaml", "kind: sequence\nstamp: planned\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - name: inner\n    loop: { until: \"loop.count >= 2\" }\n    template:\n      who: \"{{ stamp }}\"\n    sequence:\n      - { name: a, shell: \"echo {{ seq.id }}:{{ seq.who }}-{{ stamp }}\" }\n      - { name: mark, side_effect: { set: { stamp: rewritten } } }\n")],
    expected: r#"[["a:planned-planned","{\"stamp\":\"planned\"}","a:planned-rewritten","{\"stamp\":\"rewritten\"}"]]"#);

// A retry's `with:` changes the referenced document's input `reviewer`:
// the retried row reads the new value directly, while its id and the
// template-derived `who` keep what was planned.
frozen_graph!(a_retry_that_changes_a_document_input_keeps_the_planned_ids_and_template_state,
    root: "root.yaml",
    files: [
        ("root.yaml", "kind: sequence\nready: false\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\nsequence:\n  - { name: nested, sequence: child.yaml }\n"),
        ("child.yaml", "kind: sequence\n$schema:\n  reviewer: string(required)\nreviewer: own\ntemplate:\n  who: \"{{ reviewer }}\"\nfailure: [{ retry: { max_attempts: 1, with: { reviewer: changed, ready: true } } }]\nsequence:\n  - { name: a, shell: \"echo {{ seq.id }}:{{ seq.who }}/{{ reviewer }}\" }\n  - name: gate\n    sequence: []\n    start: [{ when: \"!ready\", then: [{ error: not-ready }] }]\n"),
    ],
    expected: r#"[["a:own/changed",[]]]"#);

// The same at the root: the root's rows are filled once, after its
// `initialize`, and its retry runs them as planned.
frozen_graph!(a_root_retry_that_changes_an_input_keeps_the_planned_template_state,
    root: "root.yaml",
    files: [("root.yaml", "kind: sequence\nreviewer: own\nready: false\nfailure: [{ retry: { max_attempts: 1, with: { reviewer: changed, ready: true } } }]\nsuccess: [{ stdout: \"{{ seq.outputs }}\" }]\ntemplate:\n  who: \"{{ reviewer }}\"\nsequence:\n  - { name: a, shell: \"echo {{ seq.id }}:{{ seq.who }}/{{ reviewer }}\" }\n  - name: gate\n    sequence: []\n    start: [{ when: \"!ready\", then: [{ error: not-ready }] }]\n")],
    expected: r#"["a:own/changed",[]]"#);

/// A root whose first container fails its inline `$schema` check, and whose
/// `failure` prints the refusal, runs the `edit` actions, and then retries
/// with the missing value.
fn failed_admission_root(edit: &str) -> String {
    format!("kind: sequence\nfailure:\n  - stdout: \"refused: {{{{ err.message }}}}\"\n{edit}  - retry: {{ max_attempts: 1, with: {{ reviewer: ada }} }}\nsuccess: [{{ stdout: \"{{{{ seq.outputs }}}}\" }}]\nsequence:\n  - name: checked\n    $schema: {{ reviewer: string(required) }}\n    sequence: [{{ name: sign, shell: echo signed }}]\n  - {{ name: nested, sequence: child.yaml }}\n")
}

const ADMISSION_CHILD: &str = "kind: sequence\nsequence:\n  - { name: original, shell: echo child }\n";

/// The control: the refused container is retried and the frozen graph runs.
#[test]
fn a_retry_after_a_failed_inline_check_runs_the_frozen_graph() {
    let (stdout, stderr, code) = run_sequence("root.yaml", &[
        ("root.yaml", &failed_admission_root("")), ("child.yaml", ADMISSION_CHILD),
    ]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    let (refusal, outputs) = stdout.trim_end().rsplit_once('\n').unwrap();
    assert_eq!(refusal.matches("refused:").count(), 1, "one refusal: {stdout}");
    assert!(refusal.starts_with("refused:") && refusal.contains("The schema requires `/reviewer`, but no value was given for it"), "{stdout}");
    assert_eq!(outputs, r#"[["signed"],["child"]]"#, "{stderr}");
}

/// A failed admission is not an approval boundary: a command its `failure`
/// writes into a referenced source before retrying is refused, `--yolo`
/// notwithstanding, and never runs.
#[test]
fn a_failed_inline_check_never_reopens_command_approval() {
    let (stdout, stderr, code) = run_sequence("root.yaml", &[
        ("root.yaml", &failed_admission_root("  - append_line: [child.yaml, '  - { name: added, shell: echo forbidden }']\n")),
        ("child.yaml", ADMISSION_CHILD),
    ]);
    assert_ne!(code, 0, "{stderr}\n{stdout}");
    let flat = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(stdout.contains("refused:") && stdout.contains("The schema requires `/reviewer`, but no value was given for it"), "{stdout}");
    assert!(flat.contains("The shell command `echo forbidden` first appeared after sequence approval closed"), "{flat}");
    assert!(!stdout.lines().any(|line| line.trim() == "forbidden"), "{stdout}");
}

/// The check an earlier step tightens: appending a line to the file that
/// declares it adds a required property under the container's `$schema`,
/// which is authored last, so the container is refused at its turn. The
/// root's `failure` sees whether the container's `initialize` wrote.
const TIGHTENED: &str = "reviewer: string(required)";

/// A root that appends `TIGHTENED`, indented by `indent`, to `target`, and
/// then runs `rest` (the rest of its `sequence:` list).
fn tightening_root(target: &str, indent: usize, rest: &str) -> String {
    format!(
        "kind: sequence\ninitialized: false\nworked: false\nfailure:\n  - stdout: \"handled initialized={{{{ initialized }}}} worked={{{{ worked }}}}: {{{{ err.message }}}}\"\nsuccess:\n  - stdout: \"done worked={{{{ worked }}}}\"\nsequence:\n  - name: tighten\n    side_effect: {{ append_line: [{target}, '{}{TIGHTENED}'] }}\n{rest}",
        " ".repeat(indent),
    )
}

/// An inline container, indented by `indent`, whose `$schema` is its last key.
fn checked_container(indent: usize) -> String {
    let pad = " ".repeat(indent);
    format!("{pad}- name: inner\n{pad}  initialize:\n{pad}    - stdout: INIT-RAN\n{pad}    - set: {{ initialized: true }}\n{pad}  sequence:\n{pad}    - {{ name: work, side_effect: {{ set: {{ worked: true }} }} }}\n{pad}  $schema:\n{pad}    rank: number\n")
}

/// The refused container printed nothing, neither its `initialize` nor its
/// child wrote, and the root's `failure` handled the refusal.
fn assert_refused_before_initialize(stdout: &str, stderr: &str, code: i32) {
    assert_ne!(code, 0, "{stderr}\n{stdout}");
    assert!(!stdout.contains("INIT-RAN"), "{stdout}");
    assert!(stdout.contains("handled initialized=false worked=false"), "{stdout}\n{stderr}");
    assert!(stdout.contains("The schema requires `/reviewer`, but no value was given for it"), "{stdout}");
}

#[test]
fn a_check_tightened_by_an_earlier_step_refuses_the_container_before_initialize() {
    let root = tightening_root("root.yaml", 6, &checked_container(2));
    let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", &root)]);
    assert_refused_before_initialize(&stdout, &stderr, code);
}

#[test]
fn a_tightened_check_on_a_group_leg_refuses_the_leg_before_initialize() {
    let root = tightening_root("root.yaml", 12,
        &format!("  - name: legs\n    group:\n      name: legs\n      tasks:\n{}", checked_container(8)));
    let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", &root)]);
    assert_refused_before_initialize(&stdout, &stderr, code);
}

#[test]
fn a_tightened_check_in_a_task_file_refuses_the_container_before_initialize() {
    let root = tightening_root("task.yaml", 2, "  - { name: inner, task: task.yaml }\n");
    let task = "kind: task\nname: inner\ninitialize:\n  - stdout: INIT-RAN\n  - set: { initialized: true }\nsequence:\n  - { name: work, side_effect: { set: { worked: true } } }\n$schema:\n  rank: number\n";
    let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", &root), ("task.yaml", task)]);
    assert_refused_before_initialize(&stdout, &stderr, code);
}

#[test]
fn a_tightened_check_in_a_referenced_document_refuses_its_child_before_initialize() {
    let root = tightening_root("child.yaml", 6, "  - { name: nested, sequence: child.yaml }\n");
    let child = format!("kind: sequence\nsequence:\n{}", checked_container(2));
    let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", &root), ("child.yaml", &child)]);
    assert_refused_before_initialize(&stdout, &stderr, code);
}

/// The control: an unedited check admits the container, whose events and
/// child run.
#[test]
fn an_unedited_check_admits_the_container() {
    let root = tightening_root("unrelated.yaml", 0, &checked_container(2));
    let (stdout, stderr, code) = run_sequence("root.yaml", &[("root.yaml", &root), ("unrelated.yaml", "")]);
    assert_eq!(code, 0, "{stderr}\n{stdout}");
    assert!(stdout.contains("INIT-RAN") && stdout.contains("done worked=true"), "{stdout}");
}

#[test]
fn data_root_json5_mapping_runs_nested_generic_prompt() {
    let (stdout, stderr, code) = run_sequence("run.JSON5", &[
        ("run.JSON5", "// Formal data root\n{kind: 'sequence', success: [{stdout: '{{ seq.outputs }}'}], sequence: [{name: 'call', prompt: './child.json'},],}\n"),
        ("child.json", r#"{"kind":"sequence","sequence":[{"name":"child","shell":"echo child ran"}]}"#),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("child ran"), "{stdout}");
}

#[test]
fn data_root_ndjson_rows_run_in_file_order() {
    let fixture = CliProcessFixture::named("sequence-ndjson");
    fs::write(fixture.cwd().join("run.ndjson"), concat!(
        "{\"side_effect\":{\"append_line\":[\"order.txt\",\"first\"]}}\n\n",
        "{\"side_effect\":{\"append_line\":[\"order.txt\",\"second\"]}}\n",
    )).unwrap();
    fixture.command().args(["sequence", "--silent", "./run.ndjson"]).assert().success();
    let order = fs::read_to_string(fixture.cwd().join("order.txt")).unwrap();
    assert_eq!(order.lines().collect::<Vec<_>>(), ["first", "second"]);
}

#[test]
fn data_root_rejects_duplicate_keys_before_a_task_runs() {
    let (stdout, stderr, code) = run_sequence("run.json", &[
        ("run.json", "{\n\"sequence\": [{\"side_effect\":{\"stdout\":\"unexpected\"}}],\n\"sequence\": []\n}\n"),
    ]);
    assert_ne!(code, 0, "{stdout}");
    assert!(stdout.trim().is_empty(), "{stdout}");
    let flat = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("run.json") && flat.contains("The key `sequence` appears twice"), "{stderr}");
}

#[test]
fn caller_values_rank_equally_in_inline_and_referenced_sequences() {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", concat!(
            "topic: outer\nsuccess: [{stdout: \"{{ seq.outputs }}\"}]\nsequence:\n",
            "  - name: inline\n    with: {topic: inline}\n    default-values: {tag: chosen}\n",
            "    template: {label: '{{ tag }}'}\n    sequence:\n",
            "      - name: report\n        shell: \"echo {{ fm.topic }} {{ seq.label }}\"\n",
            "  - name: external\n    with: {topic: external}\n    default-values: {tag: chosen}\n    sequence: ./child.yaml\n",
            "  - name: report\n    shell: \"echo {{ fm.topic }}\"\n",
        )),
        ("child.yaml", "topic: child\ntemplate: {label: '{{ tag }}'}\nsequence:\n  - name: report\n    shell: \"echo {{ fm.topic }} {{ seq.label }}\"\n"),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(serde_json::from_str::<serde_json::Value>(stdout.trim()).unwrap(), serde_json::json!([["inline chosen"], ["external chosen"], "outer"]));
}

#[test]
fn deferred_sequence_resolves_from_the_task_file_at_its_turn() {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", concat!(
            "success: [{stdout: \"{{ seq.outputs }}\"}]\nsequence:\n",
            "  - name: select\n    side_effect: {set: {target: './child.yaml'}}\n",
            "  - name: call\n    task: ./nested/call.yaml\n",
        )),
        ("nested/call.yaml", "kind: task\nprompt: '{{ fm.target }}'\n"),
        // A target found at its turn may run only commands the sequence
        // approved before it started, so the reached child reports by a
        // lifecycle action rather than a new shell command.
        ("nested/child.yaml", "kind: sequence\nstart: [{stdout: 'dynamic child'}]\nsequence: []\n"),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("dynamic child"), "{stdout}");
}

/// A target first met at its turn is a closed gate: its unapproved command is
/// refused as `approval_closed` before its `initialize` or the command runs,
/// and a provider bypass request neither reopens the gate nor marks the
/// refusal.
#[cfg(feature = "test-fixtures")]
#[rstest::rstest]
#[case::no_request(&[])]
#[case::yolo(&["--yolo"])]
fn a_deferred_target_cannot_run_an_unapproved_shell_or_initialize(#[case] flags: &[&str]) {
    use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;
    let fixture = CliProcessFixture::named("sequence-deferred-shell-admission");
    fixture.install_argv_recorder("argv-recorder");
    fs::write(fixture.cwd().join("run.yaml"), concat!(
        "failure:\n",
        "  - append_line: [handled.txt, \"{{ err.code }} {{ err.detail.reason }} started={{ file_exists('child-started.log') }}\"]\n",
        "  - append_line: [detail.json, \"{{ err.detail }}\"]\n",
        "sequence:\n",
        "  - name: select\n    side_effect: {set: {target: './child.yaml'}}\n",
        "  - name: call\n    prompt: '{{ fm.target }}'\n",
    )).unwrap();
    fs::write(fixture.cwd().join("child.yaml"), concat!(
        "initialize: [{append_line: [child-started.log, started]}]\n",
        "sequence: [{name: command, shell: 'argv-recorder dynamic-only'}]\n",
    )).unwrap();
    let records = fixture.cwd().join("argv.bin");
    let output = fixture.command().env(ARGV_RECORDER_FILE, &records)
        .args(["sequence"]).args(flags).arg("./run.yaml").assert().failure().get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains("dynamic-only") && stderr.contains("approval"), "{stderr}");
    let handled = fs::read_to_string(fixture.cwd().join("handled.txt"))
        .unwrap_or_else(|_| panic!("the root `failure` handler ran: {stderr}"));
    assert_eq!(handled.trim(), "shell/failed approval_closed started=false", "{stderr}");
    let detail: serde_json::Value = serde_json::from_str(&fs::read_to_string(fixture.cwd().join("detail.json")).unwrap()).unwrap();
    assert!(detail["reason"] == "approval_closed" && detail.get("provider_bypass_requested").is_none(), "{detail:#}");
    assert!(!fixture.cwd().join("child-started.log").exists());
    assert!(!records.exists(), "the refused command never ran");
}

/// A nested task the graph knows before the run is audited with it, so its
/// unapproved command refuses the whole sequence before the step ahead of it
/// runs, with or without a provider bypass request.
#[cfg(feature = "test-fixtures")]
#[rstest::rstest]
#[case::no_request(&[])]
#[case::yolo(&["--yolo"])]
fn a_known_nested_unapproved_command_refuses_the_graph_before_any_step(#[case] flags: &[&str]) {
    use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;
    let fixture = CliProcessFixture::named("sequence-known-nested-unapproved");
    fixture.install_argv_recorder("argv-recorder");
    fs::write(fixture.cwd().join("run.yaml"), concat!(
        "sequence:\n",
        "  - name: prior\n    side_effect: {append_line: [prior.log, ran]}\n",
        "  - name: nested\n    sequence: ./child.yaml\n",
    )).unwrap();
    fs::write(fixture.cwd().join("child.yaml"), "sequence: [{name: command, shell: 'argv-recorder nested'}]\n").unwrap();
    let records = fixture.cwd().join("argv.bin");
    let output = fixture.command().env(ARGV_RECORDER_FILE, &records)
        .args(["sequence"]).args(flags).arg("./run.yaml").assert().failure().get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let flat = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("`argv-recorder nested` needs approval"), "{stderr}");
    assert!(!fixture.cwd().join("prior.log").exists(), "the prior step never ran");
    assert!(!records.exists(), "the nested command never ran");
}

#[test]
fn a_deferred_sequence_checks_known_agents_before_its_initializer() {
    let fixture = CliProcessFixture::named("sequence-deferred-agent-admission");
    fs::write(fixture.cwd().join("run.yaml"), concat!(
        "sequence:\n",
        "  - name: select\n    side_effect: {set: {target: './child.yaml'}}\n",
        "  - name: call\n    sequence: '{{ fm.target }}'\n",
    )).unwrap();
    fs::write(fixture.cwd().join("child.yaml"), concat!(
        "initialize: [{append_line: [child-started.log, started]}]\n",
        "sequence: [{name: missing, prompt: './leaf.md'}]\n",
    )).unwrap();
    fs::write(fixture.cwd().join("leaf.md"), "Prompt body.\n").unwrap();
    let output = fixture.command().args(["sequence", "./run.yaml"]).assert().failure().get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains("(agent/missing)") && stderr.contains("step 1 (`missing`) has no agent"), "{stderr}");
    assert!(!fixture.cwd().join("child-started.log").exists());
}

#[test]
fn deferred_sequence_detects_a_mixed_prompt_and_sequence_cycle() {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", concat!(
            "failure: [{stderr: \"{{ err.message }}\"}]\nsequence:\n",
            "  - name: select\n    side_effect: {set: {target: './child.yaml'}}\n",
            "  - name: call\n    sequence: '{{ fm.target }}'\n",
        )),
        ("child.yaml", "sequence:\n  - name: cycle\n    prompt: ./run.yaml\n"),
    ]);
    assert_ne!(code, 0, "{stdout}");
    assert!(stderr.to_ascii_lowercase().contains("cycle"), "{stderr}");
    assert!(stdout.trim().is_empty(), "{stdout}");
}

#[rstest::rstest]
#[case::missing("Prompt.\n", "has no agent")]
#[case::invalid("---\nagent: unrecognized-provider\n---\nPrompt.\n", "unrecognized-provider")]
fn known_agent_refusal_blocks_root_initialize_and_earlier_tasks(#[case] prompt: &str, #[case] reason: &str) {
    let fixture = CliProcessFixture::named("sequence-missing-descendant");
    fs::write(fixture.cwd().join("run.yaml"), concat!(
        "initialize: [{stdout: 'initialized'}]\nsequence:\n",
        "  - name: first\n    side_effect: {set: {started: true}}\n",
        "  - name: descend\n    sequence: ./child.yaml\n",
    )).unwrap();
    fs::write(fixture.cwd().join("child.yaml"), "sequence:\n  - {name: missing, prompt: ./leaf.md}\n").unwrap();
    fs::write(fixture.cwd().join("leaf.md"), prompt).unwrap();
    let output = fixture.command().args(["sequence", "--silent", "./run.yaml"]).assert().failure().get_output().clone();
    assert!(output.stdout.is_empty(), "{:?}", output.stdout);
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains("inside descend") && stderr.contains("task `missing`") && stderr.contains(reason), "{stderr}");
}

#[test]
fn a_known_nested_shape_error_precedes_root_initialize() {
    let fixture = CliProcessFixture::named("sequence-nested-shape-before-initialize");
    fs::write(fixture.cwd().join("run.yaml"), concat!(
        "initialize: [{append_line: [root-started.log, started]}]\n",
        "sequence: [{name: call, sequence: ./child.yaml}]\n",
    )).unwrap();
    fs::write(fixture.cwd().join("child.yaml"), "kind: sequence\nsequence: [{name: malformed, shell: echo refuse, side_effect: {set: {flag: true}}}]\n").unwrap();
    let output = fixture.command().args(["sequence", "./run.yaml"]).assert().failure().get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(stderr.contains("child.yaml") && stderr.contains("executable"), "{stderr}");
    assert!(!fixture.cwd().join("root-started.log").exists());
}

#[test]
fn fallback_file_values_keep_the_origin_of_their_author() {
    let fixture = CliProcessFixture::named("sequence-file-fallback");
    fs::create_dir_all(fixture.cwd().join("children")).unwrap();
    fs::write(fixture.cwd().join("run.yaml"), concat!(
        "default-values: {input: './data.json'}\nsequence:\n",
        "  - {name: authored, sequence: ./children/authored.yaml}\n",
        "  - {name: inherited, sequence: ./children/inherited.yaml}\n",
    )).unwrap();
    fs::write(fixture.cwd().join("data.json"), r#"{"origin":"caller"}"#).unwrap();
    fs::write(fixture.cwd().join("children/data.json"), r#"{"origin":"child"}"#).unwrap();
    let body = concat!(
        "$schema: {input: 'file(required)'}\n",
        "start: [{stdout: '{{ load_data(input).origin }}'}]\nsequence: []\n",
    );
    fs::write(fixture.cwd().join("children/authored.yaml"), format!("input: ./data.json\n{body}")).unwrap();
    fs::write(fixture.cwd().join("children/inherited.yaml"), body).unwrap();
    let output = fixture.command().args(["sequence", "--silent", "./run.yaml"]).assert().success().get_output().clone();
    assert_eq!(String::from_utf8_lossy(&output.stdout).lines().collect::<Vec<_>>(), ["child", "caller"]);
}

#[rstest::rstest]
#[case::serial("task: ./nested/mutate.yaml")]
#[case::parallel("group: {tasks: [{name: writer, task: ./nested/mutate.yaml}]}")]
fn a_runtime_file_value_keeps_its_writers_directory(#[case] route: &str) {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", &format!("sequence:\n  - name: write\n    {route}\n  - name: read\n    sequence: ./leaf.yaml\n")),
        ("nested/mutate.yaml", "kind: task\nside_effect: {set: {input: ./data.json}}\n"),
        ("leaf.yaml", "$schema: {input: file}\nstart: [{stdout: '{{ load_data(input).origin }}'}]\nsequence: []\n"),
        ("data.json", r#"{"origin":"root"}"#),
        ("nested/data.json", r#"{"origin":"task"}"#),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.trim(), "task");
}

/// `child.yaml` authors the value its caller's fallback also offers, so it
/// passes it on as live state: above its own nearer fallback in a leaf that
/// leaves the key unset, and beneath a leaf's own authored value.
#[test]
fn an_authored_value_equal_to_a_fallback_remains_defined_on_the_next_call() {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", "default-values: {topic: shared}\nsequence: [{name: child, sequence: ./child.yaml}]\n"),
        ("child.yaml", "topic: shared\ndefault-values: {topic: nearer}\nsequence: [{name: unset, sequence: ./unset.yaml}, {name: leaf, sequence: ./leaf.yaml}]\n"),
        ("unset.yaml", "start: [{stdout: '{{ topic }}'}]\nsequence: []\n"),
        ("leaf.yaml", "topic: leaf\nstart: [{stdout: '{{ topic }}'}]\nsequence: []\n"),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.lines().collect::<Vec<_>>(), ["shared", "leaf"]);
}

/// The contrast: a value `child.yaml` only took from its caller's fallback
/// stays a fallback, so the nearer declaration wins in the leaf.
#[test]
fn a_value_taken_from_a_fallback_yields_to_a_nearer_fallback_on_the_next_call() {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", "default-values: {topic: shared}\nsequence: [{name: child, sequence: ./child.yaml}]\n"),
        ("child.yaml", "default-values: {topic: nearer}\nsequence: [{name: unset, sequence: ./unset.yaml}]\n"),
        ("unset.yaml", "start: [{stdout: '{{ topic }}'}]\nsequence: []\n"),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.trim(), "nearer");
}

#[rstest::rstest]
#[case::native("4")]
#[case::quoted("'4'")]
fn a_coerced_fallback_stays_a_fallback_on_the_next_call(#[case] rank: &str) {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", &format!("default-values: {{rank: {rank}}}\nsequence: [{{name: child, sequence: ./child.yaml}}]\n")),
        ("child.yaml", "$schema: {rank: 'number(required)'}\nstart: [{stdout: '{{ as_json([rank]) }}'}]\nsequence: [{name: leaf, sequence: ./leaf.yaml}]\n"),
        ("leaf.yaml", "rank: 11\nstart: [{stdout: '{{ as_json([rank]) }}'}]\nsequence: []\n"),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.lines().collect::<Vec<_>>(), ["[4]", "[11]"]);
}

#[test]
fn deferred_sequence_detects_a_cycle_of_sequence_calls() {
    let (stdout, stderr, code) = run_sequence("run.yaml", &[
        ("run.yaml", concat!(
            "failure: [{stderr: \"{{ err.message }}\"}]\nsequence:\n",
            "  - name: select\n    side_effect: {set: {target: './child.yaml'}}\n",
            "  - name: call\n    sequence: '{{ fm.target }}'\n",
        )),
        ("child.yaml", "sequence:\n  - name: cycle\n    sequence: ./run.yaml\n"),
    ]);
    assert_ne!(code, 0, "{stdout}");
    assert!(stderr.to_ascii_lowercase().contains("cycle"), "{stderr}");
    assert!(stdout.trim().is_empty(), "{stdout}");
}

/// A nested source generator the graph knows before the run is recorded as
/// the key its runner looks up, so extra spacing in the authored command
/// still finds the approval once the window has closed.
#[cfg(feature = "test-fixtures")]
#[test]
fn a_known_nested_shell_source_runs_from_its_recorded_approval_despite_extra_spacing() {
    let fixture = CliProcessFixture::named("sequence-nested-shell-source");
    fixture.install_echo();
    fixture.install_fake_provider("goose");
    crate::common::write_shell_permissions(fixture.home(), "exact echo alpha,beta\n");
    fs::write(fixture.cwd().join("run.yaml"), "sequence: [{name: nested, sequence: ./child.md}]\n").unwrap();
    fs::write(fixture.cwd().join("child.md"), "---\nsequence: \"$(echo   alpha,beta)\"\n---\nStep {{ seq.name }}.\n").unwrap();
    let launches = fixture.cwd().join("launches.log");
    let output = fixture.command().env("PROVIDER_MARKER", &launches)
        .args(["sequence", "--goose", "--silent", "./run.yaml"]).output().unwrap();
    assert!(output.status.success(), "{}", strip_ansi(&String::from_utf8_lossy(&output.stderr)));
    assert_eq!(fs::read_to_string(&launches).unwrap().lines().count(), 2, "one launch per generated step");
}

/// A source generator first met after the sequence started is refused against
/// the recorded approvals before it runs, though a user rule would allow it
/// in an open window, with or without a provider bypass request.
#[cfg(feature = "test-fixtures")]
#[rstest::rstest]
#[case::no_request(&[])]
#[case::yolo(&["--yolo"])]
fn a_late_shell_source_is_refused_before_it_runs_despite_a_matching_rule(#[case] flags: &[&str]) {
    use test_toolkit::argv_recorder::ARGV_RECORDER_FILE;
    let fixture = CliProcessFixture::named("sequence-late-shell-source");
    fixture.install_argv_recorder("argv-recorder");
    crate::common::write_shell_permissions(fixture.home(), "prefix argv-recorder\n");
    fs::write(fixture.cwd().join("run.yaml"), concat!(
        "sequence:\n",
        "  - name: select\n    side_effect: {set: {target: './child.md'}}\n",
        "  - name: call\n    sequence: '{{ fm.target }}'\n",
    )).unwrap();
    fs::write(fixture.cwd().join("child.md"), "---\nsequence: \"$(argv-recorder late)\"\n---\nStep.\n").unwrap();
    let records = fixture.cwd().join("argv.bin");
    let output = fixture.command().env(ARGV_RECORDER_FILE, &records)
        .args(["sequence", "--goose"]).args(flags).arg("./run.yaml").assert().failure().get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let flat = stderr.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("`argv-recorder late` first appeared after sequence approval closed"), "{stderr}");
    assert!(flat.contains("(shell/failed)"), "{stderr}");
    assert!(!records.exists(), "the generator never ran");
}
