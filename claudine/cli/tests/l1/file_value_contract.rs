//! `claudine compose` end to end for a resolved `file` value a caller
//! supplies, with the same fixture shape as Darkmatter's `md compose`
//! contract (`darkmatter/cli/tests/l1/file_value_cli.rs`): one checkout
//! holding `sub/mod.md` (committed, then changed, so dirty), the receiving
//! document `docs/prompt.md`, and `docs/sub/mod.md`, the neighbor ordinary
//! lookup of the text `sub/mod.md` from `docs/` would select.
//!
//! Every way a caller can name the file, from the launch root and from below
//! it, must give the receiving document one spelling, `sub/mod.md`, which is
//! a member of the Git list it belongs to.

use crate::common;

use common::provenance::install_goose;
use common::{CliProcessFixture, strip_ansi, write};
use std::path::Path;

const DIRTY_PROMPT: &str = "---\n$schema:\n  spec: file(required;eager)\ndirty: \"{{ contains(ctx.dirty_files, spec) }}\"\nread: \"{{ frontmatter(spec, 'title') }}\"\n---\nspec={{ spec }} dirty={{ dirty }} read={{ read }}\n";

fn git(fixture: &CliProcessFixture, args: &[&str]) {
    let output = common::helper_command("git")
        .arg("-C")
        .arg(fixture.cwd())
        .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("run git in the fixture");
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// The checkout, with `prompt` as `docs/prompt.md`.
fn checkout(name: &str, prompt: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    write(&fixture.cwd().join("sub/mod.md"), "---\ntitle: before\n---\n");
    git(&fixture, &["add", "-A"]);
    git(&fixture, &["commit", "-q", "-m", "fixture"]);
    write(&fixture.cwd().join("sub/mod.md"), "---\ntitle: root\n---\nROOT-FILE\n");
    write(&fixture.cwd().join("docs/sub/mod.md"), "---\ntitle: shadow\n---\nSHADOW-FILE\n");
    write(&fixture.cwd().join("docs/prompt.md"), prompt);
    fixture
}

/// Runs `claudine compose --goose docs/prompt.md` from `launch` (relative to
/// the checkout) with `args`; returns the prompt the provider received.
fn launched_prompt(fixture: &CliProcessFixture, launch: &str, args: &[String]) -> String {
    let output = fixture
        .command_builder()
        // Escape: a caller's relative reference resolves from this launch directory.
        .ambient_context(&fixture.cwd().join(launch))
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .arg("compose")
        .arg("--goose")
        .arg(fixture.cwd().join("docs/prompt.md"))
        .args(args)
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{args:?}: stderr:\n{stderr}");
    std::fs::read_to_string(fixture.home().join("provider-prompt"))
        .unwrap_or_else(|error| panic!("the provider did not launch ({error}); stderr:\n{stderr}"))
}

/// The reference a row's caller writes for `sub/mod.md` from `launch`.
fn reference_for(root: &Path, launch: &str, form: &str) -> String {
    match (launch, form) {
        ("", "implicit") => "sub/mod.md".to_string(),
        ("", "explicit") => "./sub/mod.md".to_string(),
        ("sub", "implicit") => "mod.md".to_string(),
        ("sub", "explicit") => "./mod.md".to_string(),
        (_, "absolute") => root.join("sub").join("mod.md").to_string_lossy().into_owned(),
        row => panic!("no reference for {row:?}"),
    }
}

fn assert_one_spelling(launch: &str, form: &str) {
    let fixture = checkout(&format!("file-value-form-{form}-{}", if launch.is_empty() { "root" } else { launch }), DIRTY_PROMPT);
    let setter = format!("spec={}", reference_for(fixture.cwd(), launch, form));

    let prompt = launched_prompt(&fixture, launch, std::slice::from_ref(&setter));

    assert!(prompt.contains("spec=sub/mod.md dirty=true read=root"), "{setter}: prompt:\n{prompt}");
}

macro_rules! one_spelling_rows {
    ($($name:ident => ($launch:literal, $form:literal),)*) => {
        $(
            #[test]
            fn $name() {
                assert_one_spelling($launch, $form);
            }
        )*
    };
}

one_spelling_rows! {
    file_value_root_implicit_reference_is_spelled_from_the_checkout => ("", "implicit"),
    file_value_root_explicit_reference_is_spelled_from_the_checkout => ("", "explicit"),
    file_value_root_absolute_reference_is_spelled_from_the_checkout => ("", "absolute"),
    file_value_subdirectory_implicit_reference_is_spelled_from_the_checkout => ("sub", "implicit"),
    file_value_subdirectory_explicit_reference_is_spelled_from_the_checkout => ("sub", "explicit"),
    file_value_subdirectory_absolute_reference_is_spelled_from_the_checkout => ("sub", "absolute"),
}

/// The receiving document's own expression produces the eager file: it is
/// bound to the root's `sub/mod.md` and spelled for the checkout before the
/// expressions reading it run, so the neighbor `docs/sub/mod.md` is never read.
#[test]
fn file_value_a_documents_own_expression_is_spelled_and_bound_before_its_readers() {
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nbase: ../sub\nspec: \"{{ base + '/mod.md' }}\"\n\
                  dirty: \"{{ contains(ctx.dirty_files, spec) }}\"\nread: \"{{ frontmatter(spec, 'title') }}\"\n---\n\
                  spec={{ spec }} dirty={{ dirty }} read={{ read }}\n";
    let fixture = checkout("file-value-document-expression", prompt);

    let prompt = launched_prompt(&fixture, "", &[]);

    assert!(prompt.contains("spec=sub/mod.md dirty=true read=root"), "prompt:\n{prompt}");
}

/// A staged, an untracked, and a dirty source file are members of their
/// lists by their spelling; a clean file (the control) is a member of none.
#[test]
fn file_value_git_lists_and_a_clean_control_use_the_spelling() {
    let prompt = "---\n$schema:\n  staged: file(required;eager)\n  fresh: file(required;eager)\n  code: file(required;eager)\n  clean: file(required;eager)\n\
                  in_staged: \"{{ contains(ctx.staged_files, staged) }}\"\n\
                  in_untracked: \"{{ contains(ctx.untracked_files, fresh) }}\"\n\
                  in_source: \"{{ contains(ctx.dirty_source_code_files, code) }}\"\n\
                  clean_dirty: \"{{ contains(ctx.dirty_files, clean) }}\"\n---\n\
                  LISTS {{ staged }}={{ in_staged }} {{ fresh }}={{ in_untracked }} {{ code }}={{ in_source }} {{ clean }}={{ clean_dirty }}\n";
    let fixture = checkout("file-value-git-lists", prompt);
    write(&fixture.cwd().join("sub/staged.md"), "before\n");
    write(&fixture.cwd().join("sub/lib.rs"), "fn before() {}\n");
    write(&fixture.cwd().join("sub/clean.md"), "clean\n");
    git(&fixture, &["add", "-A"]);
    git(&fixture, &["commit", "-q", "-m", "lists"]);
    write(&fixture.cwd().join("sub/staged.md"), "after\n");
    git(&fixture, &["add", "--", "sub/staged.md"]);
    write(&fixture.cwd().join("sub/lib.rs"), "fn after() {}\n");
    write(&fixture.cwd().join("sub/new.md"), "untracked\n");

    let setters = ["staged=staged.md", "fresh=new.md", "code=lib.rs", "clean=./clean.md"].map(String::from);
    let prompt = launched_prompt(&fixture, "sub", &setters);

    assert!(
        prompt.contains("LISTS sub/staged.md=true sub/new.md=true sub/lib.rs=true sub/clean.md=false"),
        "prompt:\n{prompt}"
    );
}

/// A command receives the spelling, and `absolute(spec)` the selected
/// entry, from the launch root and from below it; the approval pass and the
/// run see the same bytes.
fn assert_shell_arguments(launch: &str, reference: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nspelled: \"$(argv-recorder {{ spec }})\"\nselected: \"$(argv-recorder {{ absolute(spec) }})\"\n---\nARGV\n";
    let fixture = checkout(&format!("file-value-argv-{}", if launch.is_empty() { "root" } else { launch }), prompt);
    // The spelling is approved exactly; an approval of the typed text would
    // not cover it.
    common::write_shell_permissions(fixture.home(), "exact argv-recorder sub/mod.md\ntemplate argv-recorder {{ string }}\n");
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let records = fixture.home().join("argv.bin");

    let output = fixture
        .command_builder()
        // Escape: the caller's reference resolves from this launch directory.
        .ambient_context(&fixture.cwd().join(launch))
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .env(ARGV_RECORDER_FILE, &records)
        .arg("compose")
        .arg("--goose")
        .arg(fixture.cwd().join("docs/prompt.md"))
        .arg(format!("spec={reference}"))
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");

    let runs = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{stderr}"));
    assert!(runs.contains(&vec!["sub/mod.md".to_string()]), "{runs:?}");
    let selected = runs
        .iter()
        .find(|run| run.as_slice() != ["sub/mod.md"])
        .and_then(|run| run.first())
        .unwrap_or_else(|| panic!("no selected argument: {runs:?}"));
    assert_eq!(
        biscuit_file::canonicalize_simplified(Path::new(selected)).unwrap(),
        biscuit_file::canonicalize_simplified(&fixture.cwd().join("sub/mod.md")).unwrap(),
        "{runs:?}"
    );
}

#[test]
fn file_value_shell_at_the_launch_root_receives_the_spelling() {
    assert_shell_arguments("", "sub/mod.md");
}

#[test]
fn file_value_shell_below_the_launch_root_receives_the_spelling_and_absolute_entry() {
    assert_shell_arguments("sub", "mod.md");
}

/// A lifecycle `shell` action receives the spelling and `absolute(spec)` the
/// selected entry; its pre-flight approval reads the same bytes it runs.
/// A `start` shell approved by its resolved bytes (`prefix`) runs what
/// pre-flight stamped; one approved by its shape (`template`) fills its
/// placeholders when the event fires. Both must read the bound file.
#[test]
fn file_value_lifecycle_shell_receives_the_spelling_and_absolute_entry() {
    lifecycle_shell_receives_the_spelling("file-value-lifecycle-bytes", "prefix argv-recorder\n");
}

#[test]
fn file_value_lifecycle_template_shell_receives_the_spelling_and_absolute_entry() {
    lifecycle_shell_receives_the_spelling(
        "file-value-lifecycle-template",
        "template argv-recorder {{ file }} {{ string }}\n",
    );
}

fn lifecycle_shell_receives_the_spelling(name: &str, rules: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nstart:\n    - shell: \"argv-recorder {{ spec }} {{ absolute(spec) }}\"\n---\nLIFECYCLE\n";
    let fixture = checkout(name, prompt);
    common::write_shell_permissions(fixture.home(), rules);
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let records = fixture.home().join("argv.bin");

    let output = fixture
        .command_builder()
        // Escape: the caller's `mod.md` resolves from this launch directory.
        .ambient_context(&fixture.cwd().join("sub"))
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .env(ARGV_RECORDER_FILE, &records)
        .arg("compose")
        .arg("--goose")
        .arg(fixture.cwd().join("docs/prompt.md"))
        .arg("spec=mod.md")
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");

    let recorded = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{stderr}"));
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert_eq!(recorded[0][0], "sub/mod.md", "{recorded:?}");
    assert_eq!(
        biscuit_file::canonicalize_simplified(Path::new(&recorded[0][1])).unwrap(),
        biscuit_file::canonicalize_simplified(&fixture.cwd().join("sub/mod.md")).unwrap(),
        "{recorded:?}"
    );
}

/// A sequence task hands `docs/prompt.md` the root's `sub/mod.md` through
/// `with:`; the prompt's lifecycle `shell` reads `absolute(spec)`. Pre-flight
/// approves the bytes the event runs: the selected root file under a
/// `prefix` rule (stamped at pre-flight), and the same file under a
/// `template` rule (filled when the event fires).
fn sequence_lifecycle_shell_argument(name: &str, rules: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let prompt = "---\n$schema:\n  spec: file(required)\nstart:\n    - shell: \"argv-recorder {{ absolute(spec) }}\"\n---\nSEQUENCE-SHELL\n";
    let fixture = checkout(name, prompt);
    write(
        &fixture.cwd().join("sequence.yaml"),
        "kind: sequence\nsequence:\n  - name: one\n    prompt: docs/prompt.md\n    with:\n      spec: sub/mod.md\n",
    );
    common::write_shell_permissions(fixture.home(), rules);
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let records = fixture.home().join("argv.bin");

    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .env(ARGV_RECORDER_FILE, &records)
        .arg("sequence")
        .arg("--goose")
        .arg(fixture.cwd().join("sequence.yaml"))
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");

    let recorded = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{stderr}"));
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert_eq!(
        biscuit_file::canonicalize_simplified(Path::new(&recorded[0][0])).unwrap(),
        biscuit_file::canonicalize_simplified(&fixture.cwd().join("sub/mod.md")).unwrap(),
        "{recorded:?}"
    );
}

#[test]
fn file_value_sequence_prompt_lifecycle_shell_runs_the_prefix_approved_selected_file() {
    sequence_lifecycle_shell_argument("file-value-sequence-shell-prefix", "prefix argv-recorder\n");
}

#[test]
fn file_value_sequence_prompt_lifecycle_shell_fills_the_template_with_the_selected_file() {
    sequence_lifecycle_shell_argument("file-value-sequence-shell-template", "template argv-recorder {{ string }}\n");
}

/// A refused lifecycle `shell` blocks the run before `start`; the `blocked`
/// event still reads the file the caller selected, not the neighbor.
#[test]
fn file_value_a_refused_shells_blocked_event_reads_the_selected_file() {
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nstart:\n    - shell: \"never-approved {{ spec }}\"\nblocked:\n    - {append_line: ['events.log', \"blocked={{ frontmatter(spec, 'title') }}\"]}\n---\nBLOCKED\n";
    let fixture = checkout("file-value-blocked-event", prompt);

    let output = fixture
        .command_builder()
        // Escape: the caller's reference resolves from the launch root.
        .ambient_context(fixture.cwd())
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .arg("compose")
        .arg("--goose")
        .arg(fixture.cwd().join("docs/prompt.md"))
        .arg("spec=sub/mod.md")
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "stderr:\n{stderr}");

    let events = std::fs::read_to_string(fixture.cwd().join("docs/events.log")).unwrap_or_default();
    assert!(events.contains("blocked=root"), "events:\n{events}\nstderr:\n{stderr}");
}

/// A looping document's `initialize` and its loop gate read the file the
/// caller selected, as every other event of the document does.
#[test]
fn file_value_a_loops_initialize_and_gate_read_the_selected_file() {
    let prompt = "---\n$schema:\n  spec: file(required;eager)\ncounter: 0\n\
                  initialize:\n    - {append_line: ['events.log', \"initialize={{ frontmatter(spec, 'title') }}\"]}\n\
                  loop:\n  while: 'counter < 1'\n  actions:\n    - 'increment(counter)'\n  gate:\n    - {append_line: ['events.log', \"gate={{ frontmatter(spec, 'title') }}\"]}\n---\nLOOP\n";
    let fixture = checkout("file-value-loop-gate", prompt);

    launched_prompt(&fixture, "", &["spec=sub/mod.md".to_string()]);

    let events = std::fs::read_to_string(fixture.cwd().join("docs/events.log")).unwrap_or_default();
    assert!(
        events.contains("initialize=root") && events.contains("gate=root") && !events.contains("shadow"),
        "events:\n{events}"
    );
}

/// A loop condition reads the file the caller selected: it holds only for
/// the root file, so the loop runs its second pass.
#[test]
fn file_value_a_loop_condition_reads_the_selected_file() {
    let prompt = "---\n$schema:\n  spec: file(required;eager)\ncounter: 0\n\
                  start:\n    - {append_line: ['events.log', 'pass']}\n\
                  loop:\n  while: \"frontmatter(spec, 'title') == 'root' && counter < 1\"\n  actions:\n    - 'increment(counter)'\n---\nLOOP\n";
    let fixture = checkout("file-value-loop-condition", prompt);

    launched_prompt(&fixture, "", &["spec=sub/mod.md".to_string()]);

    let events = std::fs::read_to_string(fixture.cwd().join("docs/events.log")).unwrap_or_default();
    assert_eq!(events.lines().count(), 2, "events:\n{events}");
}

/// Runs `claudine sequence --goose <root>` under `rules` with the argv
/// recorder installed; returns whether it succeeded, its stderr, and the
/// recorded argv.
fn recorded_sequence(fixture: &CliProcessFixture, root: &Path, rules: &str) -> (bool, String, Vec<Vec<String>>) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    common::write_shell_permissions(fixture.home(), rules);
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let records = fixture.home().join("argv.bin");
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .env(ARGV_RECORDER_FILE, &records)
        .args(["sequence", "--goose", root.to_str().unwrap()])
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    (output.status.success(), stderr, read_argv_records(&records).unwrap_or_default())
}

/// Runs `root` under an `exact` rule for the root file's bytes only and
/// asserts every `argv-recorder` run received that file. A reference whose
/// approval rebuilt the bound `with:` copy from its text, beside its
/// authoring file in `docs/`, asked about `docs/sub/mod.md` and was refused.
///
/// The rule names the file as the run spells it, through the checkout as the
/// root was opened, never its canonical form: macOS opens the fixture as
/// `/var/...` while its real path is `/private/var/...`.
///
/// Windows quotes a backslashed argument when it renders the command, so
/// there the rule is a prefix: pre-flight still stamps the exact bytes it
/// approved, and a run whose bytes differ is refused as a command that
/// appeared after approval closed.
fn assert_exact_approval_runs_the_selected_file(fixture: &CliProcessFixture, root: &Path, runs: usize) {
    let selected = fixture.cwd().join("sub").join("mod.md");
    let rule = if cfg!(windows) {
        "prefix argv-recorder\n".to_string()
    } else {
        format!("exact argv-recorder {}\n", selected.display())
    };
    let (ok, stderr, records) = recorded_sequence(fixture, root, &rule);
    assert!(ok, "stderr:\n{stderr}");
    assert_eq!(records.len(), runs, "{records:?}\nstderr:\n{stderr}");
    let canonical = biscuit_file::canonicalize_simplified(&selected).unwrap();
    assert!(
        records.iter().all(|run| biscuit_file::canonicalize_simplified(Path::new(&run[0])).unwrap() == canonical),
        "{records:?}"
    );
}

/// R1-F2.42, the referenced route: a `sequence:` selection of rows from a
/// prompt document another leg calls, with a whole-value `with:` copy of the
/// sequence's bound `spec`. Both references reach approval with the call's
/// layers, so discovery stamps the selected file's bytes.
#[test]
fn file_value_a_referenced_rows_call_approves_the_bound_file() {
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nrows:\n  - name: inner\n    side_effect: {set: {x: 1}}\n---\nBODY\n\n::shell argv-recorder {{ absolute(spec) }}\n";
    let fixture = checkout("file-value-referenced-rows-approval", prompt);
    let root = fixture.cwd().join("docs/seq.yaml");
    write(
        &root,
        "kind: sequence\n$schema:\n  spec: 'file(eager)'\nspec: ../sub/mod.md\nsequence:\n  - name: g\n    group:\n      tasks:\n        - name: rows\n          sequence: ./prompt.md -> rows\n          with:\n            spec: '{{ spec }}'\n            extra: 1\n        - name: prompt\n          prompt: prompt.md\n          with:\n            spec: '{{ spec }}'\n",
    );

    assert_exact_approval_runs_the_selected_file(&fixture, &root, 1);
}

/// R1-F2.42, the inline route: a Markdown task file hands its inline list a
/// whole-value `with:` copy; the list's body step composes the task file,
/// which another leg also calls. Approval composes the list's reference with
/// the call's bound entry, so both runs receive the selected file.
#[test]
fn file_value_an_inline_lists_call_approves_the_bound_file() {
    let boxed = "---\nkind: task\n$schema:\n  spec: file(required;eager)\nwith:\n  spec: '{{ spec }}'\n  extra: 1\nsequence:\n  - name: inner\n---\nBODY\n\n::shell argv-recorder {{ absolute(spec) }}\n";
    let fixture = checkout("file-value-inline-list-approval", "---\ntitle: unused\n---\n");
    write(&fixture.cwd().join("docs/box.md"), boxed);
    let root = fixture.cwd().join("docs/seq.yaml");
    write(
        &root,
        "kind: sequence\n$schema:\n  spec: 'file(eager)'\nspec: ../sub/mod.md\nsequence:\n  - name: g\n    group:\n      tasks:\n        - name: list\n          task: box.md\n        - name: prompt\n          prompt: box.md\n          with:\n            spec: '{{ spec }}'\n",
    );

    assert_exact_approval_runs_the_selected_file(&fixture, &root, 2);
}


/// A refused run's pre-flight report holds the refusal alone: the inline
/// list's call supplies the task file's required `spec`, so its body step
/// is not reported missing an input.
#[test]
fn file_value_an_inline_lists_call_supplies_its_body_steps_input() {
    let boxed = "---\nkind: task\n$schema:\n  spec: file(required;eager)\nwith:\n  spec: '{{ spec }}'\nsequence:\n  - name: inner\n---\nBODY\n\n::shell argv-recorder {{ absolute(spec) }}\n";
    let fixture = checkout("file-value-inline-list-input", "---\ntitle: unused\n---\n");
    write(&fixture.cwd().join("docs/box.md"), boxed);
    let root = fixture.cwd().join("docs/seq.yaml");
    write(&root, "kind: sequence\n$schema:\n  spec: 'file(eager)'\nspec: ../sub/mod.md\nsequence:\n  - name: list\n    task: box.md\n");

    let (ok, stderr, records) = recorded_sequence(&fixture, &root, "exact nothing-matches\n");

    assert!(!ok && records.is_empty(), "{records:?}\nstderr:\n{stderr}");
    assert!(stderr.contains("shell/not-approved/non-interactive"), "stderr:\n{stderr}");
    assert!(!stderr.contains("parameters/missing"), "stderr:\n{stderr}");
}

/// Runs `claudine <args…>` with the stub provider from the checkout root;
/// returns the prompt the provider received.
fn launched_with(fixture: &CliProcessFixture, args: &[&str]) -> String {
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .args(args)
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{args:?}: stderr:\n{stderr}");
    std::fs::read_to_string(fixture.home().join("provider-prompt"))
        .unwrap_or_else(|error| panic!("the provider did not launch ({error}); stderr:\n{stderr}"))
}

/// A child whose schema defaults an eager `spec` inside each `paths` item,
/// relative to the child's folder (`docs/`): the root's dirty `sub/mod.md`,
/// never the neighbor `docs/sub/mod.md`. Its readers run in the first pass.
fn defaulted_child(schema: &str, read: &str, own: &str) -> String {
    format!(
        "---\n$schema:\n  paths: \"{schema}\"\n{own}copy: \"{{{{ {read} }}}}\"\n\
         dirty: \"{{{{ contains(ctx.dirty_files, {read}) }}}}\"\nread: \"{{{{ frontmatter(copy, 'title') }}}}\"\n---\n\
         copy={{{{ copy }}}} dirty={{{{ dirty }}}} read={{{{ read }}}}\n"
    )
}

const ITEM_SCHEMA: &str = "{ spec: file(eager; default(../sub/mod.md)), label: string }[]";
const OBJECT_SCHEMA: &str = "{ spec: file(eager; default(../sub/mod.md)), label: string }";
const DEFAULTED_READ: &str = "copy=sub/mod.md dirty=true read=root";

/// The checkout with `child` as `docs/prompt.md` and `sequence` as
/// `docs/seq.yaml`; runs the sequence and returns the provider's prompt.
fn sequence_into(name: &str, child: &str, sequence: &str) -> String {
    let fixture = checkout(name, child);
    let root = fixture.cwd().join("docs/seq.yaml");
    write(&root, sequence);
    launched_with(&fixture, &["sequence", "--goose", root.to_str().unwrap()])
}

const OWN_LIST: &str = "default-values:\n  paths:\n    - label: x\n";
const OWN_OBJECT: &str = "default-values:\n  paths:\n    label: x\n";
const ONE_TASK: &str = "kind: sequence\nsequence:\n  - name: one\n    prompt: prompt.md\n";

/// R2-F1.9: the child's own `default-values` supplies the `paths` container
/// without `spec`; the schema default below it is selected beside the child
/// and bound before `copy`, `dirty`, and `read` run.
#[test]
fn file_value_a_default_below_own_default_values_items_is_bound_before_its_readers() {
    let fixture = checkout("file-value-default-values-list", &defaulted_child(ITEM_SCHEMA, "paths[0].spec", OWN_LIST));
    let child = fixture.cwd().join("docs/prompt.md");

    let prompt = launched_with(&fixture, &["compose", "--goose", child.to_str().unwrap()]);

    assert!(prompt.contains(DEFAULTED_READ), "prompt:\n{prompt}");
}

/// R2-F1.9: the same container written as one object.
#[test]
fn file_value_a_default_below_an_own_default_values_object_is_bound_before_its_readers() {
    let fixture = checkout("file-value-default-values-object", &defaulted_child(OBJECT_SCHEMA, "paths.spec", OWN_OBJECT));
    let child = fixture.cwd().join("docs/prompt.md");

    let prompt = launched_with(&fixture, &["compose", "--goose", child.to_str().unwrap()]);

    assert!(prompt.contains(DEFAULTED_READ), "prompt:\n{prompt}");
}

/// R2-F1.9: the child's own `default-values` container, run as a sequence
/// task.
#[test]
fn file_value_a_task_default_below_own_default_values_items_is_bound_before_its_readers() {
    let prompt =
        sequence_into("file-value-task-default-values", &defaulted_child(ITEM_SCHEMA, "paths[0].spec", OWN_LIST), ONE_TASK);

    assert!(prompt.contains(DEFAULTED_READ), "prompt:\n{prompt}");
}

/// R2-F1.9: a sequence's `default-values` reaches a task as a fallback; the
/// container it supplies gets the child's schema default before readers.
#[test]
fn file_value_a_default_below_a_sequences_default_values_container_is_bound_before_its_readers() {
    let prompt = sequence_into(
        "file-value-sequence-default-values",
        &defaulted_child(ITEM_SCHEMA, "paths[0].spec", ""),
        "kind: sequence\ndefault-values:\n  paths:\n    - label: x\nsequence:\n  - name: one\n    prompt: prompt.md\n",
    );

    assert!(prompt.contains(DEFAULTED_READ), "prompt:\n{prompt}");
}

/// R2-F1.10: a task's `with:` hands the child the container without `spec`.
#[test]
fn file_value_a_default_below_a_with_container_is_bound_before_its_readers() {
    let prompt = sequence_into(
        "file-value-handed-with",
        &defaulted_child(ITEM_SCHEMA, "paths[0].spec", ""),
        &format!("{ONE_TASK}    with:\n      paths:\n        - label: x\n"),
    );

    assert!(prompt.contains(DEFAULTED_READ), "prompt:\n{prompt}");
}

/// R2-F1.10: the child inherits the container from the sequence's own value.
#[test]
fn file_value_a_default_below_an_inherited_container_is_bound_before_its_readers() {
    let prompt = sequence_into(
        "file-value-handed-inherited",
        &defaulted_child(ITEM_SCHEMA, "paths[0].spec", ""),
        "kind: sequence\n$schema:\n  paths: \"{ label: string }[]\"\npaths:\n  - label: x\nsequence:\n  - name: one\n    prompt: prompt.md\n",
    );

    assert!(prompt.contains(DEFAULTED_READ), "prompt:\n{prompt}");
}

/// R2-F1.10: a `proxy` or `prep` `with:` hands the target the container.
/// A `prep` target's launch is followed by the caller's, so the target's
/// `start` records what it read.
fn assert_handoff_default(verb: &str) {
    let logged = defaulted_child(
        ITEM_SCHEMA,
        "paths[0].spec",
        "start:\n    - {append_line: ['events.log', 'copy={{ copy }} dirty={{ dirty }} read={{ read }}']}\n",
    );
    let fixture = checkout(&format!("file-value-handed-{verb}"), &logged);
    let router = fixture.cwd().join("docs/router.md");
    write(
        &router,
        &format!("---\ninitialize:\n    - {{{verb}: {{target: './prompt.md', with: {{paths: [{{label: x}}]}}}}}}\n---\nRouter.\n"),
    );

    let prompt = launched_with(&fixture, &["compose", "--goose", router.to_str().unwrap()]);

    let events = std::fs::read_to_string(fixture.cwd().join("docs/events.log")).unwrap_or_default();
    assert!(events.contains(DEFAULTED_READ), "{verb}: events:\n{events}\nprompt:\n{prompt}");
}

#[test]
fn file_value_a_default_below_a_proxy_with_container_is_bound_before_its_readers() {
    assert_handoff_default("proxy");
}

#[test]
fn file_value_a_default_below_a_prep_with_container_is_bound_before_its_readers() {
    assert_handoff_default("prep");
}

/// A child importing `Paths` whose `spec` defaults to the type file's
/// `./note.md` through a file-or-literal union; only `types/note.md`
/// exists, so nothing beside the child could satisfy the default.
const IMPORTED_UNION_CHILD: &str = "---\n$schema:\n  paths: Paths@../types/types.yaml\npaths:\n  label: x\ncopy: \"{{ paths.spec }}\"\n---\ncopy={{ copy }}\n";

/// The checkout with [`IMPORTED_UNION_CHILD`] as `docs/prompt.md` and the
/// declaring `types/` folder.
fn imported_union_checkout(name: &str) -> CliProcessFixture {
    let fixture = checkout(name, IMPORTED_UNION_CHILD);
    write(
        &fixture.cwd().join("types/types.yaml"),
        "kind: schema\ntypes:\n  Paths:\n    spec: \"file(eager; default(./note.md)) | literal(none)\"\n    label: string\n",
    );
    write(&fixture.cwd().join("types/note.md"), "the declaration's note\n");
    fixture
}

/// R3-F1.15/.19: launch pre-validation, composition, and the post-compose
/// verdicts judge the imported default as the declaring file's note.
#[test]
fn file_value_an_imported_union_default_launches_from_its_declaring_file() {
    let fixture = imported_union_checkout("file-value-imported-union-compose");
    let child = fixture.cwd().join("docs/prompt.md");

    let prompt = launched_with(&fixture, &["compose", "--goose", child.to_str().unwrap()]);

    assert!(prompt.contains("copy=types/note.md"), "prompt:\n{prompt}");
}

/// R3-F1.15: the same child as a sequence task, through the sequence's
/// preflight.
#[test]
fn file_value_an_imported_union_default_passes_sequence_preflight() {
    let fixture = imported_union_checkout("file-value-imported-union-sequence");
    let root = fixture.cwd().join("docs/seq.yaml");
    write(&root, ONE_TASK);

    let prompt = launched_with(&fixture, &["sequence", "--goose", root.to_str().unwrap()]);

    assert!(prompt.contains("copy=types/note.md"), "prompt:\n{prompt}");
}

/// A child whose root union enforces the imported `Note`'s `match(./*.md)`
/// on `spec`, defaulted to the type file's `./note.md`.
const ENFORCED_MATCH_CHILD: &str =
    "---\n$schema:\n  - spec: Note@../types/types.yaml\n  - spec: number(required)\n---\nspec={{ spec }}\n";

/// The checkout with [`ENFORCED_MATCH_CHILD`] as `docs/prompt.md`.
fn enforced_match_checkout(name: &str) -> CliProcessFixture {
    let fixture = checkout(name, ENFORCED_MATCH_CHILD);
    write(
        &fixture.cwd().join("types/types.yaml"),
        "kind: schema\ntypes:\n  Note: file(eager; match(./*.md); default(./note.md))\n",
    );
    write(&fixture.cwd().join("types/note.md"), "the declaration's note\n");
    fixture
}

/// R3-F1.19: the enforcing root union's `match()` judges the imported
/// default from its declaring file in composition, the post-shell verdict,
/// and the completion verdict, and the provider launches.
#[test]
fn file_value_an_enforced_match_default_launches_from_its_declaring_file() {
    let fixture = enforced_match_checkout("file-value-enforced-match-compose");
    let child = fixture.cwd().join("docs/prompt.md");

    let prompt = launched_with(&fixture, &["compose", "--goose", child.to_str().unwrap()]);

    assert!(prompt.contains("spec=types/note.md"), "prompt:\n{prompt}");
}

/// R3-F1.38: the dry run's launch-control verdict and preview accept the
/// enforced default for `compose` and `sequence` alike.
fn assert_enforced_match_dry_run(name: &str, command: &str) {
    let fixture = enforced_match_checkout(name);
    let target = if command == "sequence" {
        let root = fixture.cwd().join("docs/seq.yaml");
        write(&root, ONE_TASK);
        root
    } else {
        fixture.cwd().join("docs/prompt.md")
    };
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args([command, "--dry-run", "--goose"])
        .arg(&target)
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{}: stderr:\n{stderr}", target.display());
}

#[test]
fn file_value_an_enforced_match_default_passes_the_compose_dry_run() {
    assert_enforced_match_dry_run("file-value-enforced-match-dry-run-compose", "compose");
}

#[test]
fn file_value_an_enforced_match_default_passes_the_sequence_dry_run() {
    assert_enforced_match_dry_run("file-value-enforced-match-dry-run-sequence", "sequence");
}

/// R3-F1.32: the same child as a sequence's prompt task.
#[test]
fn file_value_an_enforced_match_default_runs_as_a_sequence_task() {
    let fixture = enforced_match_checkout("file-value-enforced-match-sequence");
    let root = fixture.cwd().join("docs/seq.yaml");
    write(&root, ONE_TASK);

    let prompt = launched_with(&fixture, &["sequence", "--goose", root.to_str().unwrap()]);

    assert!(prompt.contains("spec=types/note.md"), "prompt:\n{prompt}");
}

/// R4-F1.20/.21: with the note only beside the receiving document, the
/// imported default selects nothing from its declaration and is reported as
/// the default's. `compose` drops the optional `paths` and launches without
/// it; a sequence's prompt task stays strict and refuses before launch.
/// Neither reads the receiver's note.
fn assert_receivers_note_never_read(name: &str, command: &str) {
    let fixture = imported_union_checkout(name);
    std::fs::remove_file(fixture.cwd().join("types/note.md")).unwrap();
    write(&fixture.cwd().join("docs/note.md"), "the receiver's note\n");
    let target = if command == "sequence" {
        let root = fixture.cwd().join("docs/seq.yaml");
        write(&root, ONE_TASK);
        root
    } else {
        fixture.cwd().join("docs/prompt.md")
    };
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .args([command, "--goose", target.to_str().unwrap()])
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).ok();
    assert!(stderr.contains("schema default"), "{command}: attributed to the default:\n{stderr}");
    assert!(!stderr.contains("receiver's note"), "{command}:\n{stderr}");
    if command == "compose" {
        // `compose` drops an invalid optional and runs without it.
        let prompt = prompt.unwrap_or_else(|| panic!("compose launches without `paths`:\n{stderr}"));
        assert!(prompt.contains("copy= ") || prompt.contains("copy=\n"), "{prompt}");
        assert!(!prompt.contains("note.md"), "{prompt}");
    } else {
        // A prompt task stays strict: refused before any task launches.
        assert!(!output.status.success(), "{command}:\n{stderr}");
        assert_eq!(prompt, None, "{command}:\n{stderr}");
    }
}

#[test]
fn file_value_a_compose_default_missing_beside_its_declaration_never_reads_the_receivers_note() {
    assert_receivers_note_never_read("file-value-receiver-note-compose", "compose");
}

#[test]
fn file_value_a_sequence_default_missing_beside_its_declaration_never_reads_the_receivers_note() {
    assert_receivers_note_never_read("file-value-receiver-note-sequence", "sequence");
}

/// A union of two types of one name whose `spec` defaults to the `note.md`
/// beside each (distinct bodies); the child selects the second and
/// transcludes the selected file.
fn tagged_union_checkout(name: &str) -> CliProcessFixture {
    let fixture = checkout(
        name,
        "---\n$schema:\n  paths: \"Tagged@../first/types.yaml | Tagged@../second/types.yaml\"\npaths:\n  kind: second\n---\nspec={{ paths.spec }}\n\n::file {{ paths.spec }}\n",
    );
    for folder in ["first", "second"] {
        write(
            &fixture.cwd().join(folder).join("types.yaml"),
            &format!("kind: schema\ntypes:\n  Tagged:\n    kind: literal({folder})\n    spec: file(eager; default(./note.md))\n"),
        );
        write(&fixture.cwd().join(folder).join("note.md"), &format!("the {folder} declared note\n"));
    }
    fixture
}

/// The matched arm's note is both the spelled value and the transcluded
/// text; the unselected arm's note is never read.
#[track_caller]
fn assert_matched_arm_note(prompt: &str) {
    assert!(prompt.contains("spec=second/note.md"), "prompt:\n{prompt}");
    assert!(prompt.contains("the second declared note"), "prompt:\n{prompt}");
    assert!(!prompt.contains("the first declared note"), "prompt:\n{prompt}");
}

/// R5-F1.21: the provider receives the matched arm's file, spelled and
/// transcluded.
#[test]
fn file_value_a_union_default_launches_beside_the_matched_arm() {
    let fixture = tagged_union_checkout("file-value-tagged-union-compose");
    let child = fixture.cwd().join("docs/prompt.md");

    let prompt = launched_with(&fixture, &["compose", "--goose", child.to_str().unwrap()]);

    assert_matched_arm_note(&prompt);
}

/// R5-F1.22: the same child as a sequence task.
#[test]
fn file_value_a_union_default_runs_beside_the_matched_arm_as_a_sequence_task() {
    let fixture = tagged_union_checkout("file-value-tagged-union-sequence");
    let root = fixture.cwd().join("docs/seq.yaml");
    write(&root, ONE_TASK);

    let prompt = launched_with(&fixture, &["sequence", "--goose", root.to_str().unwrap()]);

    assert_matched_arm_note(&prompt);
}
