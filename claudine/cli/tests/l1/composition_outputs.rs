//! End-to-end coverage for the invocation-local runtime layer: the `outputs`
//! accumulator and the `set` side effect, driven through the real
//! `claudine compose` / `claudine inline-compose` / `claudine sequence`
//! invocation paths with a fake provider on `PATH`.
//!
//! Sequence Plus phase 6 (`claudine/features/2026-07-11-sequence-plus/`).

use std::fs;
use crate::common;
use common::{CliProcessFixture, strip_ansi, write_executable};

/// Install a fake `goose` that prints `text` on stdout and exits `code`.
///
/// The wrapped-execution pipeline treats that stdout as the provider's final
/// assistant text, which is exactly what an `outputs` entry is made of.
fn fake_goose(fixture: &CliProcessFixture, text: &str, code: i32) {
    write_executable(
        &fixture.bin_dir().join("goose"),
        &format!("#!/bin/sh\nprintf '%s\\n' '{text}'\nexit {code}\n"),
    );
}

/// Run a claudine subcommand against `file` and return its plain stderr.
fn run(fixture: &CliProcessFixture, args: &[&str]) -> (String, String) {
    let output = fixture
        .command()
        .args(args)
        .assert()
        .get_output()
        .clone();
    (
        strip_ansi(&String::from_utf8_lossy(&output.stdout)),
        strip_ansi(&String::from_utf8_lossy(&output.stderr)),
    )
}

// ============================================================================
// `outputs` in a standalone compose
// ============================================================================

/// A standalone `compose` document reads `{{ last(seq.outputs) }}` in its body and
/// gets an empty accumulator rather than an undefined-root failure or a raw
/// span leaking into the delivered prompt.
#[test]
fn standalone_compose_body_sees_an_initialized_empty_accumulator() {
    let fixture = CliProcessFixture::named("composition-outputs");
    fake_goose(&fixture, "provider said hello", 0);
    let md = fixture.cwd().join("doc.md");
    fs::write(&md, "---\ntitle: t\n---\nPrevious was [{{ last(seq.outputs) }}].\n").unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        !stderr.contains("{{"),
        "no raw span may survive into the run; stderr:\n{stderr}"
    );
    assert!(
        !stderr.to_lowercase().contains("undefined"),
        "`outputs` must be a defined root; stderr:\n{stderr}"
    );
}

/// The `success` hook sees the accumulator with exactly one element — this
/// run's output — so `{{ last(seq.outputs) }}` means the same thing standalone as
/// it does mid-sequence.
#[test]
fn success_sees_this_runs_output_appended() {
    let fixture = CliProcessFixture::named("composition-outputs");
    fake_goose(&fixture, "the summary line", 0);
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nsuccess:\n  info: 'count={{ length(seq.outputs) }} last={{ last(seq.outputs) }}'\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("count=1 last=the summary line"),
        "success must observe the appended entry; stderr:\n{stderr}"
    );
}

/// The entry survives into `finalize`, which the spec says sees whatever has
/// accumulated at that point — including the successful run's output.
#[test]
fn finalize_after_success_sees_the_accumulated_entry() {
    let fixture = CliProcessFixture::named("composition-outputs");
    fake_goose(&fixture, "final text", 0);
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nfinalize:\n  info: 'final={{ last(seq.outputs) }}'\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("final=final text"),
        "finalize must observe the entry; stderr:\n{stderr}"
    );
}

/// `start` fires before the provider has produced anything, so it sees only
/// prior entries — none, in a standalone run.
#[test]
fn start_sees_only_prior_entries() {
    let fixture = CliProcessFixture::named("composition-outputs");
    fake_goose(&fixture, "later output", 0);
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nstart:\n  info: 'at-start={{ length(seq.outputs) }}'\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("at-start=0"),
        "start must not observe the not-yet-produced output; stderr:\n{stderr}"
    );
}

/// A failed run commits no entry: `failure` and `finalize` both see an empty
/// accumulator, not a partial one.
#[test]
fn a_failed_run_commits_no_entry() {
    let fixture = CliProcessFixture::named("composition-outputs");
    fake_goose(&fixture, "partial work", 7);
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nfailure:\n  info: 'at-failure={{ length(seq.outputs) }}'\nfinalize:\n  info: 'at-finalize={{ length(seq.outputs) }}'\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("at-failure=0"),
        "a failure appends nothing; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("at-finalize=0"),
        "finalize after failure sees only prior entries; stderr:\n{stderr}"
    );
}

/// The captured entry is the undecorated stdout payload: interior newlines and
/// indentation survive, no trailing transport newline remains, and none of
/// Claudine's own status rendering leaks in.
///
/// The exact one-newline-only trimming rule is pinned by
/// `composition::runtime_state::tests` — here the provider profile has already
/// normalized its capture, so this asserts the boundary, not the rule.
#[test]
fn the_captured_entry_is_undecorated_and_preserves_interior_whitespace() {
    let fixture = CliProcessFixture::named("composition-outputs");
    // Two content lines plus a trailing blank line: only the final transport
    // newline is stripped, so the authored blank line survives.
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\nprintf 'line one\\n  line two\\n\\n'\nexit 0\n",
    );
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nsuccess:\n  info: 'captured=[{{ last(seq.outputs) }}]'\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("captured=[line one\n  line two]"),
        "interior newline and indentation kept, no trailing newline; stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("captured=[\u{1b}"),
        "the entry must carry no ANSI decoration; stderr:\n{stderr}"
    );
}

/// Provider stderr is not part of the captured entry — only the stdout
/// payload is.
#[test]
fn provider_stderr_is_excluded_from_the_captured_entry() {
    let fixture = CliProcessFixture::named("composition-outputs");
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\nprintf 'diagnostic noise\\n' >&2\nprintf 'real answer\\n'\nexit 0\n",
    );
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nsuccess:\n  info: 'captured=[{{ last(seq.outputs) }}]'\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("captured=[real answer]"),
        "the entry is stdout only; stderr:\n{stderr}"
    );
}

/// `inline-compose` shares the accumulator contract with `compose`.
#[test]
fn inline_compose_success_sees_this_runs_output() {
    let fixture = CliProcessFixture::named("composition-outputs");
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nseq: {name: authored}\nprompt: Write something.\nsuccess:\n  info: 'inline-last={{ last(seq.outputs) }}'\n---\nold body\n",
    )
    .unwrap();
    // Inline mode's output is the agent's summary, and the agent is the writer.
    common::InlineAgentStub::new(&md)
        .body("agent-written body\n")
        .summary("generated body")
        .install(fixture.bin_dir(), "goose");

    let (_, stderr) = run(
        &fixture,
        &["inline-compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("inline-last=generated body"),
        "inline-compose must commit its output too; stderr:\n{stderr}"
    );
    for _ in 0..2 {
        let text = fs::read_to_string(&md).unwrap();
        let document: darkmatter::markdown::Markdown = text.into();
        let fm = document.frontmatter().as_map();
        assert_eq!(fm.get("seq"), Some(&serde_json::json!({"name":"authored"})));
        for key in ["state", "previous", "next", "outputs", "sequence_id", "step", "total_steps", "is_first", "is_last", "group", "loop"] {
            assert!(!fm.contains_key(key), "runtime root {key} was persisted");
        }
        fs::write(&md, document.as_string()).unwrap();
    }

}

// ============================================================================
// `set` — the runtime mutation layer
// ============================================================================

/// A `set` in `start` is visible to a later event in the same run, and never
/// reaches the document on disk.
#[test]
fn set_is_visible_to_a_later_event_and_writes_no_file() {
    let fixture = CliProcessFixture::named("composition-outputs");
    fake_goose(&fixture, "ok", 0);
    let md = fixture.cwd().join("doc.md");
    let source = "---\ntitle: t\nphase: plan\nstart:\n    - {set: {phase: build}}\nsuccess:\n  info: 'phase={{ phase }}'\n---\nBody.\n";
    fs::write(&md, source).unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("phase=build"),
        "the mutation must be visible to `success`; stderr:\n{stderr}"
    );
    assert_eq!(
        fs::read_to_string(&md).unwrap(),
        source,
        "`set` is in-memory only — the document on disk must be byte-identical"
    );
}

/// A `set` targeting a reserved root key fails the run before the provider
/// launches. The classified entry retains the typed reserved-key refusal
/// alongside the failed lifecycle outcome.
#[test]
fn set_targeting_a_reserved_key_fails_the_run_before_launch() {
    let fixture = CliProcessFixture::named("composition-outputs");
    let witness = fixture.cwd().join("launched.txt");
    write_executable(
        &fixture.bin_dir().join("goose"),
        &format!(
            "#!/bin/sh\nprintf 'launched\\n' >> '{}'\nexit 0\n",
            witness.display()
        ),
    );
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nstart:\n    - {set: {seq: hijacked}}\n---\nBody.\n",
    )
    .unwrap();

    let output = fixture
        .command()
        .args(["compose", "--goose", md.to_str().unwrap()])
        .assert()
        .failure()
        .get_output()
        .clone();

    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(
        stderr.contains("(lifecycle/failed)") && stderr.contains("`set` cannot write `seq`: the program owns that name."),
        "the setup stack must fail the run; stderr:\n{stderr}"
    );
    assert_eq!(stderr.matches("(lifecycle/failed)").count(), 1, "{stderr}");
    assert!(stderr.contains("lifecycle start failed"), "the failed phase remains visible: {stderr}");
    assert!(!witness.exists(), "no provider may launch after a refused `set`");
}

/// A whole-value span keeps its type through `set`, so a later expression sees
/// a boolean rather than the string `"true"`.
#[test]
fn set_preserves_a_whole_value_type_end_to_end() {
    let fixture = CliProcessFixture::named("composition-outputs");
    fake_goose(&fixture, "ok", 0);
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nstart:\n    - {set: {ready: '{{ true }}'}}\nsuccess:\n    - when: ready\n      then: {info: 'ready-is-boolean-true'}\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("ready-is-boolean-true"),
        "the `when:` guard must see a truthy typed value; stderr:\n{stderr}"
    );
}

// ============================================================================
// Accumulation across a sequence
// ============================================================================

/// One cell spans the whole sequence: after two steps the accumulator holds
/// both entries, in execution order.
#[test]
fn a_sequence_accumulates_one_entry_per_step() {
    let fixture = CliProcessFixture::named("composition-outputs");
    // Each launch emits a distinct line so the accumulator's order is visible.
    let records = common::launch_recorder::install(
        &fixture,
        "goose",
        r#"
count=0
if [ -f "$HOME/n.txt" ]; then
  IFS= read -r count < "$HOME/n.txt"
fi
count=$((count + 1))
printf '%s' "$count" > "$HOME/n.txt"
printf 'output-%s\n' "$count"
exit 0
"#,
    );
    let md = fixture.cwd().join("seq.md");
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\nfinalize:\n  info: 'acc n={{ length(seq.outputs) }} first={{ first(seq.outputs) }} last={{ last(seq.outputs) }}'\n---\nRun {{seq}} prior=[{{ last(seq.outputs) }}].\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    let prompts: Vec<String> = common::launch_recorder::launches(&records)
        .into_iter()
        .map(|argv| {
            let at = argv.iter().position(|arg| arg == "-t").expect("goose run -t <prompt>");
            argv[at + 1].clone()
        })
        .collect();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].contains("prior=[]"), "{prompts:?}");
    assert!(prompts[1].contains("prior=[output-1]"), "{prompts:?}");
    assert_eq!(stderr.matches("acc n=").count(), 1, "{stderr}");
    assert!(
        stderr.contains("acc n=2 first=output-1 last=output-2"),
        "the container finalizes once with both entries in order; stderr:\n{stderr}"
    );
}

/// A failing step contributes no entry, so the accumulator stays aligned with
/// *successful* work rather than with attempted work.
#[test]
fn a_failing_sequence_step_contributes_no_entry() {
    let fixture = CliProcessFixture::named("composition-outputs");
    // Step 1 fails; step 2 succeeds.
    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$HOME/n.txt" ]; then
  IFS= read -r count < "$HOME/n.txt"
fi
count=$((count + 1))
printf '%s' "$count" > "$HOME/n.txt"
printf 'output-%s\n' "$count"
if [ "$count" = "1" ]; then exit 7; fi
exit 0
"#,
    );
    let md = fixture.cwd().join("seq.md");
    fs::write(
        &md,
        "---\nsequence:\n  - alpha\n  - beta\nfinalize:\n  info: 'acc n={{ length(seq.outputs) }} last={{ last(seq.outputs) }}'\n---\nRun {{seq}}.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["sequence", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("acc n=0 last="),
        "the failed step commits no entry and later steps do not run; stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("last=output-1"),
        "the failed step must not have committed an entry; stderr:\n{stderr}"
    );
}

// ============================================================================
// Accumulation across `--loop` iterations
// ============================================================================

/// One cell spans the whole `--loop` run: `outputs` grows per iteration and a
/// `set` written in iteration 1 survives the iteration-2 re-composition from
/// disk. `loop.last_output` reports the same text the accumulator committed.
#[test]
fn a_loop_accumulates_outputs_and_retains_mutations_across_iterations() {
    let fixture = CliProcessFixture::named("composition-outputs");
    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
count=0
if [ -f "$HOME/n.txt" ]; then
  IFS= read -r count < "$HOME/n.txt"
fi
count=$((count + 1))
printf '%s' "$count" > "$HOME/n.txt"
printf 'output-%s\n' "$count"
exit 0
"#,
    );
    let md = fixture.cwd().join("doc.md");
    fs::write(
        &md,
        "---\ntitle: t\nloop:\n  until: 'length(seq.outputs) >= 2'\n  max: 3\nstart:\n  - info: 'iter n={{ length(seq.outputs) }} carried={{ carried }} prev={{ loop.last_output }}'\n  - {set: {carried: 'from-iteration-1'}}\ncarried: none\n---\nBody.\n",
    )
    .unwrap();

    let (_, stderr) = run(
        &fixture,
        &["compose", "--goose", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("iter n=0 carried=none prev="),
        "iteration 1 starts with an empty accumulator and the authored value; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("iter n=1 carried=from-iteration-1 prev=output-1"),
        "iteration 2 must see the committed entry and the retained mutation, \
         not the on-disk `carried: none`; stderr:\n{stderr}"
    );
}
