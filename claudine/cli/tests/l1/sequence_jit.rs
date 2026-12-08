//! End-to-end coverage for just-in-time serial sequence orchestration.
//!
//! Sequence Plus phase 8 (`claudine/features/2026-07-11-sequence-plus/`).
//!
//! Every test here distinguishes *eager* preparation from *just-in-time*
//! preparation, which is only observable through effects that do not exist when
//! the sequence starts: a body a prior step wrote back, a frontmatter value a
//! prior step `set`, an `outputs` entry a prior step committed, and a file an
//! earlier step created on disk. A sequence that composed every step up front
//! would render step 2 against the pre-run document and fail these.

use std::fs;
use crate::common;
use common::{CliProcessFixture, strip_ansi};

/// Install a fake `goose` that runs `script` as its body.
///
/// `$HOME` is the workspace, so a script can leave state behind for a later
/// step to observe — which is how "this ran at its turn" becomes assertable.
fn fake_goose(fixture: &CliProcessFixture, script: &str) {
    common::launch_recorder::install(fixture, "goose", script);
}

/// A fake provider that echoes an incrementing counter, so each launch's output
/// is distinguishable and the launch count is readable from disk afterwards.
fn counting_goose(fixture: &CliProcessFixture) {
    fake_goose(
        fixture,
        r#"count=0
if [ -f "$HOME/n.txt" ]; then
  IFS= read -r count < "$HOME/n.txt"
fi
count=$((count + 1))
printf '%s' "$count" > "$HOME/n.txt"
printf 'run-%s\n' "$count"
exit 0"#,
    )
}

fn recorded_prompts(fixture: &CliProcessFixture) -> Vec<String> {
    common::launch_recorder::launches(&fixture.home().join("launches"))
        .into_iter()
        .map(|argv| {
            let at = argv.iter().position(|arg| arg == "-t").expect("goose run -t <prompt>");
            argv[at + 1].clone()
        })
        .collect()
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> (String, String, i32) {
    let output = fixture
        .command()
        .args(args)
        .assert()
        .get_output()
        .clone();
    (
        strip_ansi(&String::from_utf8_lossy(&output.stdout)),
        strip_ansi(&String::from_utf8_lossy(&output.stderr)),
        output.status.code().unwrap_or(-1),
    )
}

// ============================================================================
// Live-disk chaining
// ============================================================================

/// The ratified live-disk contract: a step re-reads the source at its turn, so
/// a frontmatter value an earlier step's agent wrote is composed into the later
/// step's prompt.
///
/// Under eager preparation every step is composed before step 1 launches, so
/// step 2 would render the pre-run `marker` and this fails.
#[test]
fn a_later_step_composes_against_the_edit_an_earlier_step_made() {
    let fixture = CliProcessFixture::named("sequence-jit");
    let md = fixture.cwd().join("seq.md");
    // The provider rewrites the sequence document's own frontmatter on its
    // first (and only its first) launch.
    fake_goose(
        &fixture,
        &format!(
            r#"if [ ! -f "$HOME/done" ]; then
  : > "$HOME/done"
  printf -- '---\nmarker: rewritten\nsequence:\n  - alpha\n  - beta\nstart:\n  info: "marker is {{{{ fm.marker }}}}"\n---\nBody {{{{seq}}}} marker is {{{{ fm.marker }}}}.\n' > "{md}"
fi
printf 'ok\n'
exit 0"#,
            md = md.display()
        ),
    );
    fs::write(
        &md,
        "---\nmarker: original\nsequence:\n  - alpha\n  - beta\nstart:\n  info: 'marker is {{ fm.marker }}'\n---\nBody {{seq}} marker is {{ fm.marker }}.\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "sequence should succeed; stderr:\n{stderr}");
    let prompts = recorded_prompts(&fixture);
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[0].contains("marker is original"),
        "step 1 composes the pre-run document; stderr:\n{stderr}"
    );
    assert!(
        prompts[1].contains("marker is rewritten"),
        "step 2 must re-read the live file and see step 1's edit; stderr:\n{stderr}"
    );
}

/// The *step list* is snapshotted at preflight and is never re-derived, even
/// though the document itself is re-read at each boundary.
///
/// The provider rewrites `sequence:` to three entries during step 1; the run
/// must still end after two steps.
#[test]
fn a_mid_run_edit_to_the_sequence_list_does_not_change_the_plan() {
    let fixture = CliProcessFixture::named("sequence-jit");
    let md = fixture.cwd().join("seq.md");
    fake_goose(
        &fixture,
        r#"if [ ! -f "$HOME/done" ]; then
  : > "$HOME/done"
  printf -- '---\nsequence:\n  - alpha\n  - beta\n  - gamma\n---\nBody {{seq}}.\n' > "$HOME/seq.md"
fi
printf 'ok\n'
exit 0"#,
    );
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\n---\nBody {{seq}}.\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "sequence should succeed; stderr:\n{stderr}");
    assert!(
        stderr.contains("2 step(s)"),
        "the snapshot decides the plan; stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("3/3") && !stderr.contains("gamma"),
        "a mid-run edit to `sequence:` must not add a step; stderr:\n{stderr}"
    );
}

/// A `::shell` expansion in the body re-runs at each step's turn, so it reads
/// the filesystem as of that moment rather than as of sequence start.
#[test]
fn a_body_shell_expansion_reads_the_filesystem_at_its_turn() {
    let fixture = CliProcessFixture::named("sequence-jit");
    let md = fixture.cwd().join("seq.md");
    // The `::shell` expansion reads `log.txt` from the *launch* directory, so
    // the stub has to append to that same file rather than to one under `$HOME`.
    let log = fixture.cwd().join("log.txt");
    fake_goose(
        &fixture,
        &format!(
            "printf 'step-ran\\n' >> \"{log}\"\nprintf 'ok\\n'\nexit 0",
            log = log.display()
        ),
    );
    fs::write(&log, "").unwrap();
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\nstart:\n  info: 'lines so far'\n---\nSeen so far: ::shell wc -l < log.txt\n",
    )
    .unwrap();
    // Pre-approve the command so the run is non-interactive.
    common::write_shell_permissions(fixture.home(), "prefix wc\n");

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "sequence should succeed; stderr:\n{stderr}");
    let log = fs::read_to_string(&log).unwrap();
    assert_eq!(
        log.lines().count(),
        2,
        "both steps must have launched; log:\n{log}"
    );
}

// ============================================================================
// Runtime layers across steps
// ============================================================================

/// A `set` in step 1's lifecycle is the sequence's live state from then on:
/// step 2's document, which leaves the key unset, composes with the written
/// value, and step 3's document keeps the value it authors itself.
#[test]
fn a_set_from_an_earlier_step_is_composed_into_a_later_step() {
    let fixture = CliProcessFixture::named("sequence-jit");
    counting_goose(&fixture);
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        "kind: sequence\nphase: initial\nsequence:\n  - name: alpha\n    prompt: child.md\n  - name: beta\n    prompt: child.md\n  - name: gamma\n    prompt: own.md\n",
    )
    .unwrap();

    fs::write(fixture.cwd().join("child.md"), "---\nsuccess:\n  - {set: {phase: advanced}}\nstart:\n  info: 'phase={{ fm.phase }}'\n---\nBody for {{seq}} in {{ fm.phase }}.\n").unwrap();
    fs::write(fixture.cwd().join("own.md"), "---\nphase: own\nstart:\n  info: 'phase={{ fm.phase }}'\n---\nBody for {{seq}} in {{ fm.phase }}.\n").unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "sequence should succeed; stderr:\n{stderr}");
    assert!(
        stderr.contains("phase=initial"),
        "step 1 predates the mutation; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("phase=advanced"),
        "step 2 must compose against the accumulated mutation; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("phase=own"),
        "step 3's own value outranks the mutation; stderr:\n{stderr}"
    );
    let prompts = recorded_prompts(&fixture);
    assert_eq!(prompts.len(), 3);
    assert!(prompts[2].contains("in own."), "{prompts:?}");
    assert!(prompts[0].contains("in initial."), "{prompts:?}");
    assert!(prompts[1].contains("in advanced."), "{prompts:?}");
    // The mutation is in-memory only: the document on disk is untouched.
    let on_disk = fs::read_to_string(&md).unwrap();
    assert!(
        on_disk.contains("phase: initial"),
        "`set` must never write the file; document:\n{on_disk}"
    );
}

/// A mutation of authored `state` cannot overwrite the separate `seq` binding.
/// Referenced prompt lifecycle events continue to observe their lexical step.
#[test]
fn an_authored_state_mutation_does_not_override_the_sequence_binding() {
    let fixture = CliProcessFixture::named("sequence-jit");
    counting_goose(&fixture);
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        "kind: sequence\nsequence:\n  - name: alpha\n    prompt: child.md\n  - name: beta\n    prompt: child.md\n",
    )
    .unwrap();

    fs::write(fixture.cwd().join("child.md"), "---\nsuccess:\n  - {set: {state: hijacked}}\nstart:\n  info: 'state={{ seq.name }}'\n---\nBody {{seq}}.\n").unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "{stderr}");
    assert!(
        stderr.contains("state=alpha") && stderr.contains("state=beta"),
        "the overlay must keep naming each step; stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("state=hijacked"),
        "authored state mutations must not replace seq; stderr:\n{stderr}"
    );
}

/// A later step composes `{{ last(seq.outputs) }}` against the entry the previous
/// step committed — the accumulator is a live runtime layer, not a preflight
/// snapshot.
#[test]
fn a_later_step_composes_the_previous_steps_output() {
    let fixture = CliProcessFixture::named("sequence-jit");
    counting_goose(&fixture);
    let md = fixture.cwd().join("seq.md");
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\n---\nBody {{seq}} prior=[{{ last(seq.outputs) }}].\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "sequence should succeed; stderr:\n{stderr}");
    let prompts = recorded_prompts(&fixture);
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[0].contains("prior=[]"),
        "step 1 sees an empty accumulator; stderr:\n{stderr}"
    );
    assert!(
        prompts[1].contains("prior=[run-1]"),
        "step 2 must see step 1's committed entry; stderr:\n{stderr}"
    );
}

// ============================================================================
// Failure policy
// ============================================================================

/// The removed continuation flag is rejected before any provider starts.
#[test]
fn removed_continuation_flag_never_starts_the_first_step() {
    let fixture = CliProcessFixture::named("sequence-jit");
    // Fail the first launch, succeed afterwards.
    fake_goose(
        &fixture,
        r#"if [ ! -f "$HOME/first" ]; then
  : > "$HOME/first"
  printf 'boom\n'
  exit 3
fi
printf 'ok\n'
exit 0"#,
    );
    let md = fixture.cwd().join("seq.md");
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\n---\nBody {{seq}}.\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &[
            "sequence",
            "--goose",
            "--fail-fast",
            "false",
            md.to_str().unwrap(),
        ],
    );

    assert_ne!(code, 0, "{stderr}");
    assert!(stderr.contains("removed") && stderr.contains("--fail-fast"), "{stderr}");
    assert!(!fixture.home().join("first").exists());
}

/// The same fixture under `fail_fast: true` stops at the first failure and
/// never launches step 2.
#[test]
fn a_step_failure_stops_the_run_when_fail_fast_is_true() {
    let fixture = CliProcessFixture::named("sequence-jit");
    fake_goose(
        &fixture,
        r#"printf 'ran\n' >> "$HOME/launches.txt"
printf 'boom\n'
exit 3"#,
    );
    let md = fixture.cwd().join("seq.md");
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\n---\nBody {{seq}}.\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &[
            "sequence",
            "--goose",
            md.to_str().unwrap(),
        ],
    );

    assert_ne!(code, 0, "a failed step must fail the run; stderr:\n{stderr}");
    let launches = fs::read_to_string(fixture.home().join("launches.txt")).unwrap();
    assert_eq!(
        launches.lines().count(),
        1,
        "fail-fast must not launch step 2; launches:\n{launches}"
    );
    assert!(
        !stderr.contains("2/2"),
        "step 2 must not start; stderr:\n{stderr}"
    );
}

// ============================================================================
// Explicit tasks replace the body
// ============================================================================

/// A step declaring `shell:` runs that command instead of the document body —
/// no provider is launched for it — and its stdout becomes the step's `outputs`
/// entry, visible to the next step.
#[test]
fn a_shell_task_contributes_its_stdout_to_a_later_prompt() {
    let fixture = CliProcessFixture::named("sequence-jit");
    fake_goose(
        &fixture,
        r#"printf 'launched\n' >> "$HOME/launches.txt"
printf 'ok\n'
exit 0"#,
    );
    fs::write(fixture.cwd().join("report.md"), "Body {{seq}} prior=[{{ last(seq.outputs) }}].\n").unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        "kind: sequence\nsequence:\n  - name: work\n    shell: \"echo from-shell\"\n  - name: report\n    prompt: report.md\n",
    )
    .unwrap();
    common::write_shell_permissions(fixture.home(), "prefix echo\n");

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "sequence should succeed; stderr:\n{stderr}");
    let launches = fs::read_to_string(fixture.home().join("launches.txt")).unwrap_or_default();
    assert_eq!(
        launches.lines().count(),
        1,
        "only the bodyless step launches a provider; launches:\n{launches}"
    );
    let prompts = recorded_prompts(&fixture);
    assert_eq!(prompts.len(), 1);
    assert!(
        prompts[0].contains("prior=[from-shell]"),
        "the shell task's stdout must be the accumulator entry; stderr:\n{stderr}"
    );
}

/// A failing `shell:` task fails its step, and `fail_fast` governs the run
/// exactly as it does for a failing provider step.
#[test]
fn a_failing_shell_task_fails_its_step() {
    let fixture = CliProcessFixture::named("sequence-jit");
    fake_goose(&fixture, "printf 'ok\\n'\nexit 0");
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        "kind: sequence\nsequence:\n  - name: work\n    shell: \"false\"\n",
    )
    .unwrap();
    common::write_shell_permissions(fixture.home(), "prefix false\n");

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_ne!(code, 0, "a failing task must fail the run; stderr:\n{stderr}");
    assert!(
        stderr.contains("failed"),
        "the step must be reported failed; stderr:\n{stderr}"
    );
}

// ============================================================================
// Dry-run
// ============================================================================

/// Dry-run checks every step and previews each one composed against the
/// *initial* state, launching nothing and writing nothing back.
#[test]
fn dry_run_composes_every_step_and_launches_nothing() {
    let fixture = CliProcessFixture::named("sequence-jit");
    fake_goose(
        &fixture,
        r#"printf 'launched\n' >> "$HOME/launches.txt"
exit 0"#,
    );
    let md = fixture.cwd().join("seq.md");
    let original = "---\nprompt: 'Do {{seq}}'\nsequence:\n  - alpha\n  - beta\n---\nBody.\n";
    fs::write(&md, original).unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--dry-run", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "dry-run should succeed; stderr:\n{stderr}");
    assert!(
        !fixture.home().join("launches.txt").exists(),
        "dry-run must launch no provider; stderr:\n{stderr}"
    );
    assert_eq!(
        fs::read_to_string(&md).unwrap(),
        original,
        "dry-run must not write the document back"
    );
    assert!(
        stderr.contains("Previewed 2 of 2 tasks."),
        "every step must be composed and previewed; stderr:\n{stderr}"
    );
}

/// Dry-run composes the first step against its empty `outputs`, which are
/// known before the run; a later step's `seq.outputs` are what the earlier
/// steps produce, so its read is left as written and marked.
#[test]
fn dry_run_composes_only_the_first_steps_outputs() {
    let fixture = CliProcessFixture::named("sequence-jit");
    fake_goose(&fixture, "exit 0");
    let md = fixture.cwd().join("seq.md");
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\n---\nPrior was [{{ last(seq.outputs) }}].\n",
    )
    .unwrap();

    let (stdout, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--dry-run", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "dry-run should succeed; stderr:\n{stderr}");
    assert_eq!(
        stdout.matches("Prior was [].").count(),
        1,
        "only the first step shows the empty accumulator; stdout:\n{stdout}"
    );
    assert_eq!(
        stdout.matches("Prior was [{{ last(seq.outputs) }} [not evaluated in a dry run]].").count(),
        1,
        "the second step's outputs are known only at its turn; stdout:\n{stdout}"
    );
}

// ============================================================================
// Interruption
// ============================================================================

/// Ctrl+C observed *between* steps stops the run at the next boundary and exits
/// `130`, having reported the work that did complete.
///
/// The fake provider signals the orchestrator directly, which is the same flag
/// a real Ctrl+C sets; the boundary check is what the just-in-time loop performs
/// before composing the next step.
#[test]
fn an_interrupt_between_steps_exits_130_with_a_partial_summary() {
    let fixture = CliProcessFixture::named("sequence-jit");
    fake_goose(
        &fixture,
        r#"printf 'launched\n' >> "$HOME/launches.txt"
kill -INT "$PPID" 2>/dev/null
printf 'ok\n'
exit 0"#,
    );
    let md = fixture.cwd().join("seq.md");
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\n---\nBody {{seq}}.\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert_eq!(
        code, 130,
        "an interrupted sequence must exit 130; stderr:\n{stderr}"
    );
    let launches = fs::read_to_string(fixture.home().join("launches.txt")).unwrap();
    assert_eq!(
        launches.lines().count(),
        1,
        "step 2 must not launch after the interrupt; launches:\n{launches}"
    );
    assert!(
        stderr.contains("1/2"),
        "the partial summary must still report step 1; stderr:\n{stderr}"
    );
}
