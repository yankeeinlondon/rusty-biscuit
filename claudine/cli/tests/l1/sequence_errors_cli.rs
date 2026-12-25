//! Acceptance-criteria error coverage for `claudine sequence`, end to end.
//!
//! Every case here is rejected *before* a provider is launched, so none of them
//! needs a provider stub on `PATH`. That is what makes this binary
//! cross-platform: the sibling sequence binaries gate on `unix` only because a
//! `#!/bin/sh` fake provider cannot exist on Windows, and no test below needs
//! one.
//!
//! Sibling coverage that is deliberately not duplicated here: reference cycles,
//! nested sequences, direct group execution, group `loop`, write-back
//! collisions, late-binding shell, and static empty lists all live in
//! `sequence_cli.rs`; reserved-key *writes* (the `set` side effect) live in
//! `composition_outputs.rs`.

use std::fs;
use std::path::Path;
use crate::common;
use common::{CliProcessFixture, strip_ansi};

/// Run `claudine sequence --dry-run` against `file` and return flattened stderr.
///
/// The dry run is the passive check: it reports every problem it finds and
/// exits non-zero when any is an error or a warning. Errors render through `Prose`, which wraps to the terminal width and
/// prefixes continuation lines. Flattening to single-spaced text lets an
/// assertion name the message rather than the wrap points, which are a
/// function of the host's width and would make these tests width-sensitive.
fn run_and_flatten(workspace: &CliProcessFixture, file: &Path, extra_args: &[&str]) -> String {
    let mut args: Vec<&str> = vec!["--dry-run"];
    args.extend_from_slice(extra_args);
    run_live_and_flatten(workspace, file, &args)
}

/// Run `claudine sequence` for real against `file` and return flattened
/// stderr; for a rejection only a run observes, such as shell approval or a
/// task's timeout, which the dry run neither asks for nor parses.
fn run_live_and_flatten(workspace: &CliProcessFixture, file: &Path, extra_args: &[&str]) -> String {
    let mut args: Vec<&str> = vec!["sequence"];
    args.extend_from_slice(extra_args);
    let file_arg = file.to_str().unwrap();
    args.push(file_arg);

    let output = workspace
        .command()
        .args(&args)
        .assert()
        .failure()
        .get_output()
        .clone();

    flatten(&strip_ansi(&String::from_utf8_lossy(&output.stderr)))
}

/// Collapse block-quote prefixes and wrapped whitespace into one line.
fn flatten(text: &str) -> String {
    text.replace('\u{2503}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Write `body` as `<workspace>/<name>` and return its path.
fn write(workspace: &CliProcessFixture, name: &str, body: &str) -> std::path::PathBuf {
    let path = workspace.cwd().join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, body).unwrap();
    path
}

/// Write a Markdown sequence document whose `sequence:` value is `source`.
fn source_doc(workspace: &CliProcessFixture, name: &str, source: &str) -> std::path::PathBuf {
    write(
        workspace,
        name,
        &format!("---\nsequence: \"{source}\"\n---\nStep {{{{ seq.name }}}}.\n"),
    )
}

// ============================================================================
// Step shape: executable exclusivity, reserved state, invalid task fields
// ============================================================================

#[test]
fn a_step_declaring_two_executables_names_both_fields() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "two.yaml",
        "kind: sequence\nsequence:\n  - name: alpha\n    shell: echo hi\n    prompt: other.md\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("This task declares more than one executable"),
        "expected the exclusivity rejection; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("declares more than one executable: shell, prompt"),
        "the error must name both offending fields; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("task alpha (sequence[0])"),
        "the error must locate the step; stderr:\n{stderr}"
    );
}

#[test]
fn a_generated_state_key_cannot_be_authored() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "gen.md",
        "---\nsequence:\n  - name: alpha\n    index: 9\n---\nBody\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("reserved key `index`") && stderr.contains("Claudine generates it"),
        "expected the generated-key rejection; stderr:\n{stderr}"
    );
}

#[test]
fn a_root_reserved_key_cannot_be_authored_as_state() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "root.md",
        "---\nsequence:\n  - name: alpha\n    outputs: mine\n---\nBody\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("reserved key `outputs`"),
        "`outputs` is the accumulator, never authored state; stderr:\n{stderr}"
    );
}

#[test]
fn a_task_field_meaningless_for_the_executable_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    // `with` sets values on a *prompt* document; a shell task has no document
    // to set them on, so silently dropping them would hide a real authoring
    // mistake.
    let doc = write(
        &workspace,
        "field.yaml",
        "kind: sequence\nsequence:\n  - name: alpha\n    shell: echo hi\n    with:\n      topic: x\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("A `shell:` task does not take `with`"),
        "expected the invalid-task-field rejection; stderr:\n{stderr}"
    );
}

/// A prompt task's `with` shares every `with`'s shape errors, rendered at the
/// task's own `with` in the sequence document before anything runs.
fn assert_malformed_task_with(name: &str, with: &str, says: &str) {
    let workspace = CliProcessFixture::named("sequence-errors-cli-with-shape");
    let doc = write(
        &workspace,
        name,
        &format!("kind: sequence\nsequence:\n  - name: beta\n    prompt: child.md\n    with: {with}\n"),
    );
    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(stderr.contains(says), "{name}: stderr:\n{stderr}");
    assert!(stderr.contains("sequence[0].with"), "{name}: the error names the task's `with`; stderr:\n{stderr}");
}

// One test per shape, so each spawn runs on its own core.
macro_rules! malformed_task_with {
    ($($test:ident: $name:literal, $with:literal => $says:literal;)+) => {$(
        #[test]
        fn $test() {
            assert_malformed_task_with($name, $with, $says);
        }
    )+};
}

malformed_task_with! {
    a_malformed_task_with_whole_value_is_the_with_family_error_at_the_task: "whole.yaml", "'{{ payload }}'" => "computes the whole `with:` mapping from one expression";
    a_malformed_task_with_list_is_the_with_family_error_at_the_task: "list.yaml", "[1]" => "`with` takes a mapping of property names to values, but this one was written as array";
    a_malformed_task_with_null_is_the_with_family_error_at_the_task: "null.yaml", "null" => "`with` takes a mapping of property names to values, but this one was written as null";
    a_malformed_task_with_dynamic_key_is_the_with_family_error_at_the_task: "dynamic.yaml", "{ '{{ key }}': 1 }" => "has the computed key `{{ key }}`. A `with:` mapping must spell each key as a static string";
}

// ============================================================================
// Strict authoring: formal states
// ============================================================================

#[test]
fn an_authored_object_step_without_a_name_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "noname.md",
        "---\nsequence:\n  - topic: parsing\n---\nBody\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("Step 1 has no `name`"),
        "an inline list is authored-for-sequences and stays strict; stderr:\n{stderr}"
    );
}

#[test]
fn an_authored_non_string_scalar_step_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "num.md",
        "---\nsequence:\n  - alpha\n  - 42\n---\nBody\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("Step 2 is number."),
        "the error must locate the offending step; stderr:\n{stderr}"
    );
    assert!(
        stderr.to_lowercase().contains("string"),
        "a strict scalar must be a string; stderr:\n{stderr}"
    );
}

#[test]
fn a_null_item_is_rejected_even_from_a_lenient_source() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    // A whole-value expression source is lenient — numbers and booleans coerce
    // — but `null` has no name to derive and stays an error.
    let doc = write(
        &workspace,
        "null.md",
        "---\nraw:\n  - alpha\n  - null\nsequence: \"{{ raw }}\"\n---\nBody\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("item 2 is `null`"),
        "expected the null-item rejection naming the index; stderr:\n{stderr}"
    );
}

// ============================================================================
// Source suffix grammar
// ============================================================================

#[test]
fn more_than_one_operator_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.yaml", "a:\n  - color: blue\n");
    let doc = source_doc(&workspace, "two-ops.md", "data.yaml -> a::map(color, name)::name(x)");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("applies more than one operator; a reference takes one"),
        "v1 permits exactly one operator; stderr:\n{stderr}"
    );
}

#[test]
fn an_unknown_operator_is_rejected_with_the_accepted_set() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.yaml", "a:\n  - color: blue\n");
    let doc = source_doc(&workspace, "unknown.md", "data.yaml -> a::rename(color, name)");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("`rename` is not a sequence source operator"),
        "expected the unknown-operator rejection; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`map`") && stderr.contains("`name`") && stderr.contains("`template`"),
        "the rejection must list what is accepted; stderr:\n{stderr}"
    );
}

#[test]
fn an_operator_with_the_wrong_arity_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.yaml", "a:\n  - color: blue\n");
    let doc = source_doc(&workspace, "arity.md", "data.yaml -> a::name(color, extra)");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("takes 1 argument, but 2 were given"),
        "expected the arity rejection; stderr:\n{stderr}"
    );
}

// ============================================================================
// Offsets
// ============================================================================

#[test]
fn a_missing_offset_path_reports_where_traversal_failed() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.yaml", "colors:\n  data:\n    - blue\n");
    let doc = source_doc(&workspace, "missing.md", "data.yaml -> colors.palette");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("`colors.palette` does not exist"),
        "the error must quote the whole attempted path; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("colors.palette` is not present") || stderr.contains("not present"),
        "the error must say which segment failed; stderr:\n{stderr}"
    );
}

#[test]
fn an_offset_resolving_to_a_non_list_reports_what_it_found() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.yaml", "colors:\n  data: just-a-string\n");
    let doc = source_doc(&workspace, "notalist.md", "data.yaml -> colors.data");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("selects string, not a list"),
        "the error must name the observed type; stderr:\n{stderr}"
    );
}

#[test]
fn an_offset_against_a_line_delimited_file_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.jsonl", "{\"color\": \"blue\"}\n");
    let doc = source_doc(&workspace, "jsonl-offset.md", "data.jsonl -> anything");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("A `->` offset cannot select from") && stderr.contains("it is a JSONL file"),
        "JSONL is always a list at the root; stderr:\n{stderr}"
    );
}

// ============================================================================
// Operator item failures
// ============================================================================

#[test]
fn an_operator_missing_its_source_field_names_the_item_index() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(
        &workspace,
        "data.yaml",
        "a:\n  - color: blue\n  - shade: green\n",
    );
    let doc = source_doc(&workspace, "op-missing.md", "data.yaml -> a::name(color)");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("reads `color`, but item 2 does not have it"),
        "the failure must be attributable to one item; stderr:\n{stderr}"
    );
}

#[test]
fn an_operator_applied_to_a_scalar_item_names_the_item_index() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.yaml", "a:\n  - color: blue\n  - plain\n");
    let doc = source_doc(&workspace, "op-scalar.md", "data.yaml -> a::map(color, name)");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("reads fields of each item, but item 2 is string"),
        "expected the scalar-item rejection; stderr:\n{stderr}"
    );
}

#[test]
fn a_template_operator_producing_an_empty_name_names_the_item_index() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "data.yaml", "a:\n  - color: blue\n  - color: \"\"\n");
    let doc = source_doc(&workspace, "op-empty.md", "data.yaml -> a::template(color)");

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("produced an empty name for item 2"),
        "a name must be a non-empty string; stderr:\n{stderr}"
    );
}

// ============================================================================
// Groups
// ============================================================================

#[test]
fn removed_serial_execution_names_the_sequence_replacement() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "mp-serial.yaml",
        "kind: sequence\nsequence:\n  - name: g\n    group:\n      name: G\n      execution: serial\n      max_parallel: 2\n      tasks:\n        - name: member\n          shell: echo hi\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("removed") && stderr.contains("execution") && stderr.contains("sequence"),
        "serial groups must migrate to a sequence; stderr:\n{stderr}"
    );
}

#[test]
fn removed_parallel_execution_names_the_implicit_concurrency_replacement() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "parallel.yaml",
        "kind: sequence\nsequence:\n  - name: g\n    group:\n      name: G\n      execution: parallel\n      tasks:\n        - name: member\n          shell: echo hi > ran.txt\n",
    );
    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(stderr.contains("removed") && stderr.contains("execution") && stderr.contains("omit"), "{stderr}");
    assert!(!workspace.cwd().join("ran.txt").exists(), "no task ran: {stderr}");
}

#[test]
fn max_parallel_below_one_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "mp-zero.yaml",
        "kind: sequence\nsequence:\n  - name: g\n    group:\n      name: G\n      max_parallel: 0\n      tasks:\n        - name: member\n          shell: echo hi\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("The group's `max_parallel` is `0`. Write it as a whole number of 1 or more."),
        "expected the cap-range rejection; stderr:\n{stderr}"
    );
}

#[test]
fn a_group_with_no_tasks_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "g-empty.yaml",
        "kind: sequence\nsequence:\n  - name: g\n    group:\n      name: G\n      tasks: []\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("The group declares no tasks. Give its `tasks:` at least one task."),
        "`min(1)` is the schema floor; stderr:\n{stderr}"
    );
}

#[test]
fn a_named_group_nested_inside_a_group_passes_preflight() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "g-nested.yaml",
        "kind: sequence\nsequence:\n  - name: g\n    group:\n      name: Outer\n      tasks:\n        - name: inner\n          group:\n            name: Inner\n            tasks:\n              - name: member\n                shell: echo hi\n",
    );

    let output = workspace.command().args(["sequence", "--dry-run", "--yolo", doc.to_str().unwrap()]).assert().success().get_output().clone();
    assert!(!String::from_utf8_lossy(&output.stderr).contains("not supported"));
}

#[test]
fn a_catalog_reference_to_an_undefined_group_lists_what_is_available() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(
        &workspace,
        "catalog.yaml",
        "kind: group-catalog\ngroups:\n  - name: build\n    tasks:\n      - name: member\n        shell: echo hi\n",
    );
    let doc = write(
        &workspace,
        "cat.yaml",
        "kind: sequence\nsequence:\n  - name: g\n    group: ship@catalog.yaml\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("does not define the group `ship`"),
        "expected the catalog-lookup rejection; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("build"),
        "the rejection must offer the names the catalog does define; stderr:\n{stderr}"
    );
}

// ============================================================================
// Blocked constructs
//
// `sequence_cli.rs` asserts these same rejections *and* that no provider
// launched, which requires a `#!/bin/sh` stub and therefore a `unix` gate. The
// message contract is platform-independent, so it is asserted here too — the
// gated sibling adds the zero-launch witness rather than owning the whole case.
// ============================================================================

#[test]
fn a_group_document_cannot_be_executed_directly() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let group = write(
        &workspace,
        "group.yaml",
        "kind: group\nname: bundle\ntasks:\n  - name: member\n    shell: echo x\n",
    );

    let stderr = run_and_flatten(&workspace, &group, &[]);
    assert!(
        stderr.contains("kind: group") && stderr.contains("sequence task"),
        "the rejection must name the construct and the fix; stderr:\n{stderr}"
    );
}

#[test]
fn an_explicit_compose_task_refuses_a_markdown_sequence() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "inner.md", "---\nsequence:\n  - one\n---\nInner.\n");
    let doc = write(
        &workspace,
        "seq.yaml",
        "kind: sequence\nsequence:\n  - name: one\n    compose: inner.md\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("`compose:` cannot run") && stderr.contains("sequence:"),
        "stderr:\n{stderr}"
    );
}

#[test]
fn a_reference_cycle_reports_every_hop() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "a.yaml", "kind: task\ntask: b.yaml\n");
    write(&workspace, "b.yaml", "kind: task\ntask: a.yaml\n");
    let doc = write(
        &workspace,
        "seq.yaml",
        "kind: sequence\nsequence:\n  - name: one\n    task: a.yaml\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(stderr.contains("references form a cycle: they return to a file they already left"), "stderr:\n{stderr}");
    // Counting list items rather than matching paths: long absolute paths are
    // hyphen-wrapped by the renderer, which would split a path substring.
    assert_eq!(
        stderr.matches("- `").count(),
        4,
        "the chain must name every hop (entry, a, b, a); stderr:\n{stderr}"
    );
}

#[test]
fn a_shell_command_depending_on_outputs_needs_a_template_approval() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    // `outputs` does not exist at preflight, so the command can be approved
    // only by its shape; a non-interactive run has no one to ask. The dry run
    // asks for no approval at all, so only a real run observes this.
    let doc = write(
        &workspace,
        "seq.yaml",
        "kind: sequence\nsequence:\n  - name: one\n    shell: \"echo {{ last(seq.outputs) }}\"\n",
    );

    let stderr = run_live_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("The shell command `echo {{ last(seq.outputs) }}` needs approval"),
        "stderr:\n{stderr}"
    );
}

#[test]
fn a_parallel_write_back_collision_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    write(&workspace, "target.md", "---\nprompt: Write something.\n---\nold\n");
    let doc = write(
        &workspace,
        "seq.yaml",
        "kind: sequence\nsequence:\n  - name: one\n    group:\n      name: racers\n      tasks:\n        - prompt: target.md\n          name: first\n        - prompt: target.md\n          name: second\n",
    );

    let stderr = run_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("write back")
            && stderr.contains("racers")
            && stderr.contains("first, second"),
        "stderr:\n{stderr}"
    );
}

// ============================================================================
// Shell task timeouts
//
// A real run: the dry run does not parse a shell task's `timeout`. An exact
// rule approves the task's command at preflight; the rejection below happens
// while *parsing* the duration, before any process is spawned, so these cases
// stay cross-platform.
// ============================================================================

#[test]
fn a_zero_shell_timeout_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    crate::common::write_shell_permissions(workspace.home(), "exact printf ok\n");
    let doc = write(
        &workspace,
        "t-zero.yaml",
        "kind: sequence\nsequence:\n  - name: t\n    shell: printf ok\n    timeout: 0s\n",
    );

    let stderr = run_live_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("This task's `timeout` is `0s`, which is not a duration"),
        "`0s` is rejected rather than read as unbounded; stderr:\n{stderr}"
    );
}

#[test]
fn a_unitless_shell_timeout_is_rejected() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    crate::common::write_shell_permissions(workspace.home(), "exact printf ok\n");
    let doc = write(
        &workspace,
        "t-bare.yaml",
        "sequence:\n  - name: t\n    shell: printf ok\n    timeout: 30\n",
    );

    let stderr = run_live_and_flatten(&workspace, &doc, &[]);
    assert!(
        stderr.contains("This task's `timeout` is `30`, which is not a duration"),
        "the unit is part of the grammar; stderr:\n{stderr}"
    );
}

// ============================================================================
// Removed budget ledger: usage errors before anything runs
// ============================================================================

#[test]
fn the_budget_subcommand_is_an_unknown_subcommand() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let output = workspace
        .command()
        .args(["budget", "init", "ledger.json"])
        .assert()
        .code(2)
        .get_output()
        .clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(
        stderr.contains("unrecognized subcommand") && stderr.contains("budget"),
        "the removed subcommand is a clap usage error; stderr:\n{stderr}"
    );
}

#[test]
fn the_removed_ledger_option_is_an_unknown_option() {
    let workspace = CliProcessFixture::named("sequence-errors-cli");
    let doc = write(
        &workspace,
        "ledger.yaml",
        "kind: sequence\nsequence:\n  - name: only\n    shell: printf ok\n",
    );
    let file_arg = doc.to_str().unwrap();
    let removed_option = concat!("--budget", "-ledger");
    let output = workspace
        .command()
        .args(["sequence", removed_option, "ledger.json", file_arg])
        .assert()
        .code(2)
        .get_output()
        .clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let compact = stderr.replace('┃', "").split_whitespace().collect::<String>();
    assert!(stderr.contains("(command/invalid-value)"), "a rejected caller argument has its own classification: {stderr}");
    assert!(
        compact.contains(&format!("`{removed_option}`")) && flatten(&stderr).contains("Name the file first"),
        "the removed option is refused as an unowned switch with usage guidance before anything runs; stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("Sequence:"),
        "no step ran; stderr:\n{stderr}"
    );
    assert!(
        !workspace.cwd().join("ledger.json").exists(),
        "no ledger file is created by the refusal"
    );
}

/// Messenger's generated admission-hook shape must refuse before a provider
/// launches, even when the sequence continues after a failed prompt.
#[cfg(unix)]
#[test]
fn a_refused_messenger_admission_prevents_every_provider_launch() {
    let workspace = CliProcessFixture::named("messenger-admission");
    crate::common::write_shell_permissions(workspace.home(), "exact messenger research admit-agent 2026-09-18-12345678 --root .\n");
    let launches = common::launch_recorder::install(&workspace, "claude", "exit 0");
    common::write_executable(&workspace.bin_dir().join("messenger"), "#!/bin/sh\necho 'agent-invocation limit reached' >&2\nexit 1\n");
    write(&workspace, "prompt.md", "---\nstart:\n  - shell: messenger research admit-agent 2026-09-18-12345678 --root .\n---\nResearch.\n");
    let sequence = write(&workspace, "run.yaml", "kind: sequence\nsequence:\n  - name: first\n    prompt: './prompt.md'\n  - name: second\n    prompt: './prompt.md'\n");
    let output = workspace.command().args(["sequence", "--yolo", "--claude", sequence.to_str().unwrap()]).assert().failure().get_output().clone();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("agent-invocation limit"), "{stderr}");
    assert!(common::launch_recorder::launches(&launches).is_empty(), "a denied admission launched a provider");
}

macro_rules! removed_fail_fast {
    ($name:ident, $value:literal) => {
        #[test]
        fn $name() {
            let workspace = CliProcessFixture::named("removed-fail-fast");
            let stderr = run_and_flatten(&workspace, &workspace.cwd().join("missing.md"), &["--fail-fast", $value]);
            assert!(stderr.contains("removed") && stderr.contains("--fail-fast") && stderr.contains("failure"), "{stderr}");
            assert!(!stderr.contains("Sequence:"), "{stderr}");
            assert!(!workspace.cwd().join("missing.md").exists());
        }
    };
}

removed_fail_fast!(criterion_2_fail_fast_true_is_a_removed_grammar_error, "true");
removed_fail_fast!(criterion_2_fail_fast_false_is_a_removed_grammar_error, "false");
removed_fail_fast!(criterion_2_fail_fast_malformed_is_still_a_removed_grammar_error, "invalid");

#[test]
fn removed_fail_fast_is_absent_from_sequence_help() {
    let workspace = CliProcessFixture::named("removed-fail-fast-help");
    let output = workspace.command().args(["sequence", "--help"]).assert().success().get_output().clone();
    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    // Absence is meaningful only on the sequence screen itself.
    assert!(stdout.contains("Usage: claudine sequence"), "expected sequence usage; got: {stdout}");
    for option in ["--provider", "--set", "--dry-run"] {
        assert!(stdout.contains(option), "sequence help must list `{option}`; got: {stdout}");
    }
    assert!(!stdout.contains("--fail-fast"), "`--fail-fast` was removed; got: {stdout}");
    assert!(output.stderr.is_empty(), "help must leave stderr empty; got: {}", String::from_utf8_lossy(&output.stderr));
}

macro_rules! sequence_rename_error {
    ($name:ident, $old:literal, $new:literal) => {
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named("sequence-rename");
            let path = write(&fixture, "seq.md", &format!(
                "---\nsequence: [alpha]\n---\nOriginal read: {{{{ {} }}}}.\n", $old));
            let stderr = run_and_flatten(&fixture, &path, &[]);
            assert!(stderr.contains("(lifecycle/removed)"), "{stderr}");
            assert!(stderr.contains("is a retired name"), "{stderr}");
            assert!(stderr.contains(concat!("Read `", $new, "` instead.")), "{stderr}");
            assert!(!fixture.audio_spool().exists());
        }
    };
}
sequence_rename_error!(rename_state, "state", "seq");
sequence_rename_error!(rename_state_member, "state.name", "seq.name");
sequence_rename_error!(rename_state_static_index, "state['sequence_id']", "seq.run_id");
sequence_rename_error!(rename_previous, "previous", "seq.previous");
sequence_rename_error!(rename_previous_state, "previous_state", "seq.previous");
sequence_rename_error!(rename_next, "next", "seq.next");
sequence_rename_error!(rename_next_state, "next_state", "seq.next");
sequence_rename_error!(rename_outputs, "outputs", "seq.outputs");
sequence_rename_error!(rename_sequence_id, "sequence_id", "seq.run_id");
sequence_rename_error!(rename_step, "step", "seq.index");
sequence_rename_error!(rename_total_steps, "total_steps", "seq.count");
sequence_rename_error!(rename_is_first, "is_first", "seq.is_first");
sequence_rename_error!(rename_is_last, "is_last", "seq.is_last");

#[test]
fn rename_cli_matrix_covers_the_catalog() {
    let covered = ["state", "previous", "previous_state", "next", "next_state", "outputs",
        "sequence_id", "step", "total_steps", "is_first", "is_last"];
    let declared: Vec<_> = claudine::composition::lifecycle::bindings::RETIRED_SEQUENCE_NAMES.iter().map(|(name, _)| *name).collect();
    assert_eq!(declared, covered);
}

#[test]
fn a_rename_error_precedes_dynamic_sequence_source_effects() {
    let fixture = CliProcessFixture::named("sequence-rename-before-source");
    let path = write(&fixture, "seq.md", "---\nsequence: '$(must-not-run)'\n---\n{{ outputs }}\n");
    let stderr = run_and_flatten(&fixture, &path, &[]);
    assert!(stderr.contains("`outputs` is a retired name") && stderr.contains("Read `seq.outputs` instead."), "{stderr}");
    assert!(stderr.contains("not checked: tasks"), "the source command is never run; stderr:\n{stderr}");
    assert!(!stderr.contains("command not found"), "{stderr}");
}

/// A container's handler gets the same check before anything runs as a root
/// document's does, whichever file wrote it.
#[test]
fn a_referenced_containers_impossible_handler_is_refused_before_any_task_runs() {
    let workspace = CliProcessFixture::named("container-handler");
    let nested = |read: &str| format!(
        "kind: sequence\nsequence:\n  - name: inner\n    side_effect: {{ append_line: [ran.log, inner] }}\n\
         failure:\n  - when: \"err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null\"\n    then:\n      - warn: \"{{{{ {read} }}}}\"\n"
    );
    let nested_path = write(&workspace, "live.yaml", &nested("keys(err.cause.detail.exit_code)"));
    let root = write(&workspace, "root.yaml",
        "kind: sequence\nsequence:\n  - name: first\n    side_effect: { append_line: [ran.log, first] }\n  - name: second\n    sequence: ./live.yaml\n");
    let live = run_live_and_flatten(&workspace, &root, &[]);
    assert!(live.contains("(expression/arguments/invalid-type)"), "{live}");
    let dry = workspace.command().args(["sequence", "--dry-run", "--json", root.to_str().unwrap()]).assert().failure();
    let report: serde_json::Value = serde_json::from_slice(&dry.get_output().stdout).unwrap();
    let rejected = report["diagnostics"].as_array().unwrap().iter()
        .find(|row| row["code"] == "expression/arguments/invalid-type")
        .unwrap_or_else(|| panic!("{report:#}"));
    assert!(rejected["location"]["file"].as_str().is_some_and(|file| file.ends_with("live.yaml")), "{rejected:#}");
    assert_eq!(rejected["location"]["line"], 8, "{rejected:#}");
    assert!(!workspace.cwd().join("ran.log").exists(), "nothing runs");

    std::fs::write(&nested_path, nested("err.cause.detail.exit_code + 1")).unwrap();
    workspace.command().args(["sequence", root.to_str().unwrap()]).assert().success();
    assert_eq!(std::fs::read_to_string(workspace.cwd().join("ran.log")).unwrap().lines().count(), 2);
}
