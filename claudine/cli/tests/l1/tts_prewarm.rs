//! TTS pre-warm through the real command flows: which phrases each flow
//! submits, that submission never delays the provider launch, and that every
//! gate prepares nothing.
//!
//! Preparation is observed through the `test-fixtures` recorder: with
//! `CLAUDINE_TEST_PREWARM=record:<path>` each preparation the worker starts
//! appends its text and its playback configuration to `<path>` instead of
//! synthesizing speech, and with
//! `block:<path>` it appends and then never finishes. A run that observes the
//! recorder sets `PLAYA_DRY_RUN=0`, so pre-warm is live; every phrase it uses
//! sits behind a guard that never holds or in an event that never fires, so
//! nothing is ever spoken, and each test asserts the audio spool stays absent.
//! The source-open log proves that the same child had the fixture feature
//! even when preparation is expected to leave no record.

use std::fs;
use std::path::{Path, PathBuf};

use crate::common;
use common::{CliProcessFixture, strip_ansi};

const SEAM: &str = "CLAUDINE_TEST_PREWARM";
const SOURCE_OPENS: &str = "source-opens.log";
// Both ordering probes wait for a condition in the first provider. A second
// leaves time for the fixture worker to run without exceeding the L1 budget
// when there is no recorder.
const PREWARM_POLL_ATTEMPTS: usize = 40;

/// Where the recorder writes, in the fixture's own workspace.
fn record_path(fixture: &CliProcessFixture) -> PathBuf {
    fixture.workspace_path().join("prewarm.log")
}

fn assert_recorder_build(record: &Path) {
    let opens = record.with_file_name(SOURCE_OPENS);
    assert!(
        opens.is_file(),
        "claudine opened no sources through the test-fixtures seam (expected {})",
        opens.display()
    );
}

fn assert_no_preparation(fixture: &CliProcessFixture, reason: &str) {
    let record = record_path(fixture);
    assert_recorder_build(&record);
    assert!(!record.exists(), "{reason}");
}

/// The texts the recorder saw, in preparation order; empty when the worker
/// never prepared anything.
fn recorded(path: &Path) -> Vec<String> {
    recorded_with_config(path).into_iter().map(|(text, _)| text).collect()
}

/// Each recorded preparation as its text and its playback configuration
/// serialized as JSON, in preparation order.
fn recorded_with_config(path: &Path) -> Vec<(String, String)> {
    assert_recorder_build(path);
    fs::read_to_string(path)
        .map(|text| {
            text.lines()
                .map(|line| {
                    let (text, config) = line.split_once('\t').expect("text, a tab, and a config");
                    (text.to_owned(), config.to_owned())
                })
                .collect()
        })
        .unwrap_or_default()
}

fn sorted(mut texts: Vec<String>) -> Vec<String> {
    texts.sort();
    texts
}

/// A command with pre-warm live and observed by the recorder in `mode`.
fn observed(fixture: &CliProcessFixture, mode: &str) -> assert_cmd::Command {
    let mut command = fixture.command();
    command
        .env("PLAYA_DRY_RUN", "0")
        .env("CLAUDINE_TEST_SOURCE_OPENS", fixture.workspace_path().join(SOURCE_OPENS))
        .env(SEAM, format!("{mode}:{}", record_path(fixture).display()));
    command
}

fn write_document(fixture: &CliProcessFixture, name: &str, content: &str) -> PathBuf {
    let path = fixture.cwd().join(name);
    common::write(&path, content);
    path
}

/// Early phrases are prepared with their resolved text, a phrase reading
/// `err` is not, and a guard is never evaluated to decide.
const EARLY_AND_LATE: &str = r#"---
title: Widget
failure:
    - say: "{{ title }} failed"
    - say: "failed: {{ err.msg }}"
    - when: "false"
      then:
          - say: "nested {{ fm['title'] }}"
---
Build the widget.
"#;

#[test]
fn compose_prepares_every_early_phrase_once_with_its_resolved_text() {
    let fixture = CliProcessFixture::named("prewarm-compose");
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    let document = write_document(&fixture, "doc.md", EARLY_AND_LATE);

    let output = observed(&fixture, "record")
        .args(["compose", "--goose", document.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    assert_eq!(
        sorted(recorded(&record_path(&fixture))),
        ["Widget failed", "nested Widget"],
        "{stderr}"
    );
    assert!(!fixture.audio_spool().exists(), "nothing was spoken");
}

/// A preparation that never finishes neither delays the launch nor holds the
/// command open, and pre-warm changes nothing about the outcome.
#[test]
fn a_blocked_preparation_does_not_delay_the_provider_launch() {
    let fixture = CliProcessFixture::named("prewarm-blocked");
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    let document = write_document(&fixture, "doc.md", EARLY_AND_LATE);

    let output = observed(&fixture, "block")
        .args(["compose", "--goose", document.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    assert_eq!(
        recorded(&record_path(&fixture)).len(),
        1,
        "one preparation started and never finished; the rest stayed queued\n{stderr}"
    );
    assert!(!stderr.contains("pre-warm"), "nothing about pre-warm reaches the terminal:\n{stderr}");
}

#[test]
fn dry_run_prepares_nothing() {
    let fixture = CliProcessFixture::named("prewarm-dry-run");
    common::write_dry_run_provider_stub(fixture.bin_dir(), "goose");
    let document = write_document(&fixture, "doc.md", EARLY_AND_LATE);

    let output = observed(&fixture, "record")
        .args(["compose", "--goose", "--dry-run", document.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_no_preparation(&fixture, "`--dry-run` starts no preparation");
}

#[test]
fn prewarm_false_in_config_prepares_nothing_and_still_launches() {
    let fixture = CliProcessFixture::named("prewarm-setting-off");
    common::write(
        &fixture.home().join(".claudine/config.yaml"),
        r#"{ "tts": { "prewarm": false } }"#,
    );
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    let document = write_document(&fixture, "doc.md", EARLY_AND_LATE);

    let output = observed(&fixture, "record")
        .args(["compose", "--goose", document.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    assert_no_preparation(&fixture, "`prewarm: false` starts no preparation");
}

/// Under the fixture's own `PLAYA_DRY_RUN=1`, the production preparer is
/// never reached: a shipped prompt whose `start` speaks leaves no audio cache
/// file, no voice-capability cache, and no spool entry in fixture-owned
/// locations.
#[test]
fn playa_dry_run_prepares_nothing_and_leaves_no_audio_artifacts() {
    let fixture = CliProcessFixture::named("prewarm-playa-dry-run");
    let root = fixture.cwd().to_path_buf();
    common::prompt_staging::stage_frozen_prompts(&root.join("prompts"), &["clarify.md"]);
    common::write(&root.join("specs/demo-spec.md"), "# Demo\n");
    fixture.initialize_repository();
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    let temp = fixture.workspace_path().join("tmp");
    fs::create_dir_all(&temp).unwrap();
    let voice_cache = fixture.workspace_path().join("voice-capabilities.json");

    // The production path, with the fixture's default dry-run value.
    let output = fixture
        .command()
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .env("BISCUIT_SPEAKS_CACHE", &voice_cache)
        .args(["compose", "--goose", "prompts/clarify.md", "spec=specs/demo-spec.md"])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    let audio: Vec<_> = fs::read_dir(&temp)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("biscuit-speaks-"))
        .collect();
    assert!(audio.is_empty(), "no audio cache file: {audio:?}");
    assert!(!voice_cache.exists(), "no voice-capability cache");
    assert!(!fixture.audio_spool().exists(), "no spool entry");
}

/// Every accepted `PLAYA_DRY_RUN` spelling stops the worker before it prepares
/// anything.
mod every_accepted_playa_dry_run_spelling_prepares_nothing {
    use super::*;

    const SPELLINGS: [&str; 4] = ["1", "true", "TRUE", "yes"];

    macro_rules! spelling_tests {
        ($($test:ident => $value:literal),* $(,)?) => {
            $(#[test] fn $test() { assert_spelling_prepares_nothing($value); })*

            #[test]
            fn every_row_has_a_listed_test() {
                assert_eq!(SPELLINGS, [$($value),*]);
            }
        };
    }

    /// The rows are exactly the spellings the pre-warm gate accepts, read
    /// from its `matches!` arm, so a spelling added there gets its own test.
    #[test]
    fn every_accepted_spelling_is_a_row() {
        let source = include_str!("../../../lib/src/composition/lifecycle/prewarm/worker.rs");
        let marker = "matches!(playa_dry_run, Some(";
        let start = source.find(marker).expect("the gate's `matches!` arm") + marker.len();
        let arm = &source[start..start + source[start..].find(')').expect("the arm's close")];
        let accepted: Vec<&str> = arm.split('|').map(|spelling| spelling.trim().trim_matches('"')).collect();
        assert_eq!(SPELLINGS.as_slice(), accepted.as_slice());
    }

    spelling_tests! {
        one => "1",
        lowercase_true => "true",
        uppercase_true => "TRUE",
        yes => "yes",
    }

    fn assert_spelling_prepares_nothing(value: &str) {
        let fixture = CliProcessFixture::named("prewarm-playa-spellings");
        common::launch_recorder::install(&fixture, "goose", "exit 0");
        let document = write_document(&fixture, "doc.md", EARLY_AND_LATE);
        let output = observed(&fixture, "record")
            .env("PLAYA_DRY_RUN", value)
            .args(["compose", "--goose", document.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(output.status.success(), "PLAYA_DRY_RUN={value}");
        assert_no_preparation(&fixture, &format!("PLAYA_DRY_RUN={value}"));
    }
}

/// Writes three prompt documents, each with a never-firing early phrase, and
/// a sequence over them, with one extra never-firing phrase on the first prompt.
fn write_three_prompt_sequence(fixture: &CliProcessFixture) -> PathBuf {
    for (name, title) in [("a.md", "Alpha"), ("b.md", "Beta"), ("c.md", "Gamma")] {
        write_document(
            fixture,
            name,
            &format!("---\ntitle: {title}\nfailure:\n{}    - say: \"{{{{ title }}}} failed\"\n---\nWork on {title}.\n", if name == "a.md" { "    - say: setting up\n" } else { "" }),
        );
    }
    write_document(
        fixture,
        "seq.md",
        "---\nsequence:\n    - name: one\n      prompt: a.md\n    - name: two\n      prompt: b.md\n    - name: three\n      prompt: c.md\n---\nSequence.\n",
    )
}

/// Every prompt document of a three-step sequence is submitted during
/// preflight. Steps two and three are not otherwise prepared until step one
/// has exited, so step one's provider waits (bounded) for their phrases to
/// appear in the recorder and reports what it saw: only preflight submission
/// can put them there while it is still running. The assertion after the run
/// would also pass if ordinary per-step preparation produced them later.
#[test]
fn a_three_prompt_sequence_submits_every_document_before_step_one() {
    let fixture = CliProcessFixture::named("prewarm-sequence");
    let record = record_path(&fixture);
    let launches = common::launch_recorder::install(
        &fixture,
        "goose",
        &format!(
            "if [ \"$n\" = 0 ]; then\n\
             seen=timeout; i=0\n\
             while [ $i -lt {PREWARM_POLL_ATTEMPTS} ]; do\n\
             if grep -q '^Beta failed' '{record}' 2>/dev/null && grep -q '^Gamma failed' '{record}' 2>/dev/null; then seen=prepared; break; fi\n\
             sleep 0.025; i=$((i + 1))\n\
             done\n\
             echo $seen > \"$dir/step-one-saw\"\n\
             fi\n\
             exit 0",
            record = record.display()
        ),
    );
    let sequence = write_three_prompt_sequence(&fixture);

    let output = observed(&fixture, "record")
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 3, "{stderr}");
    let prepared = recorded(&record);
    assert_eq!(
        fs::read_to_string(launches.join("step-one-saw")).unwrap().trim(),
        "prepared",
        "steps two and three were prepared while step one ran\n{stderr}"
    );
    assert_eq!(
        sorted(prepared),
        ["Alpha failed", "Beta failed", "Gamma failed", "setting up"],
        "{stderr}"
    );
    assert!(!fixture.audio_spool().exists(), "nothing was spoken");
}

/// A preparation that never finishes delays none of a sequence's steps: the
/// first phrase queued (the first prompt) starts and blocks the worker,
/// and all three steps still launch. This does not show when the later
/// prompts were submitted; the test above does.
#[test]
fn a_blocked_preparation_does_not_delay_any_sequence_step() {
    let fixture = CliProcessFixture::named("prewarm-sequence-blocked");
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    let sequence = write_three_prompt_sequence(&fixture);

    let output = observed(&fixture, "block")
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 3, "{stderr}");
    assert_eq!(recorded(&record_path(&fixture)), ["setting up"], "{stderr}");
    assert!(!fixture.audio_spool().exists(), "nothing was spoken");
}

/// A `proxy` target's phrases are prepared when the target is prepared, with
/// its `with` overlay applied; the authored value it replaced never is.
#[test]
fn a_proxy_target_is_prepared_with_its_overlay() {
    let fixture = CliProcessFixture::named("prewarm-proxy");
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    write_document(
        &fixture,
        "target.md",
        "---\nname: Authored\nfailure:\n    - say: \"{{ name }} failed\"\n---\nTarget work.\n",
    );
    let router = write_document(
        &fixture,
        "router.md",
        "---\ninitialize:\n    - proxy:\n          target: ./target.md\n          with:\n              name: Overlaid\n---\nRouter.\n",
    );

    let output = observed(&fixture, "record")
        .args(["compose", "--goose", router.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    assert_eq!(recorded(&record_path(&fixture)), ["Overlaid failed"], "{stderr}");
}

/// A retry re-reads the document with its `retry.with` overlay: the retried
/// attempt's new text is prepared, and the unchanged phrase is not prepared
/// again.
#[test]
fn a_retry_prepares_its_new_snapshot_without_repeating_a_candidate() {
    let fixture = CliProcessFixture::named("prewarm-retry");
    // Launch 0 fails, every later launch succeeds.
    let launches =
        common::launch_recorder::install(&fixture, "goose", "[ \"$n\" = 0 ] && exit 1\nexit 0");
    let document = write_document(
        &fixture,
        "retry.md",
        r#"---
reason: first try
failure:
    - when: "false"
      then:
          - say: "never spoken: {{ fm.reason }}"
          - say: "never spoken either"
    - retry:
        max_attempts: 1
        with:
            reason: "{{ fm.reason }}, then retried"
---
reason={{ fm.reason }}
"#,
    );

    let output = observed(&fixture, "record")
        .args(["compose", "--goose", document.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 2, "{stderr}");
    assert_eq!(
        sorted(recorded(&record_path(&fixture))),
        [
            "never spoken either",
            "never spoken: first try",
            "never spoken: first try, then retried",
        ],
        "{stderr}"
    );
    assert!(!fixture.audio_spool().exists(), "nothing was spoken");
}

/// The bootstrap read before `initialize` and the stabilized reread after it
/// submit to one worker: when `initialize` rewrites the document, the changed
/// text is prepared with its new value, and the unchanged phrase is not
/// prepared again.
#[test]
fn initialize_changes_are_discovered_by_the_reread_without_repeating_a_candidate() {
    let fixture = CliProcessFixture::named("prewarm-staged");
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    let document = write_document(
        &fixture,
        "staged.md",
        r#"---
title: Before
initialize:
    - set_frontmatter: ["staged.md", "title", "After"]
failure:
    - when: "false"
      then:
          - say: "{{ title }} is done"
          - say: "unchanged"
---
Work on {{ title }}.
"#,
    );

    let output = observed(&fixture, "record")
        .args(["compose", "--goose", document.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    assert_eq!(
        recorded(&record_path(&fixture)),
        ["Before is done", "unchanged", "After is done"],
        "{stderr}"
    );
}

/// Prompt lifecycle pre-warm retains the configured provider and voice for
/// both top-level prompt steps and group members.
#[test]
fn a_mixed_sequence_prepares_prompts_with_their_playback_configuration() {
    let fixture = CliProcessFixture::named("prewarm-mixed-config");
    common::write(&fixture.home().join(".claudine/config.yaml"),
        r#"{ "tts": { "provider": "kokoro", "voice": "af_heart" } }"#);
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    for name in ["a.md", "m.md", "p.md"] {
        write_document(&fixture, name,
            &format!("---\nfailure:\n    - say: \"{name} failed\"\n---\nWork.\n"));
    }
    let sequence = write_document(&fixture, "seq.md",
        "---\nsequence:\n    - name: top\n      prompt: a.md\n    - name: group\n      group:\n          max_parallel: 1\n          tasks:\n              - name: first\n                prompt: m.md\n              - name: second\n                prompt: p.md\n---\nSequence.\n");
    let output = observed(&fixture, "record")
        .args(["sequence", "--goose", sequence.to_str().unwrap()]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 3, "{stderr}");
    let prepared = recorded_with_config(&record_path(&fixture));
    assert_eq!(prepared.len(), 3, "{prepared:?}");
    assert!(prepared.iter().all(|(_, config)| config == &prepared[0].1
        && config.contains("af_heart") && config.to_lowercase().contains("kokoro")), "{prepared:?}");
    assert!(!fixture.audio_spool().exists(), "nothing was spoken");
}

#[test]
fn container_captured_phrases_are_prepared_before_their_first_child_launches() {
    let fixture = CliProcessFixture::named("prewarm-containers");
    let record = record_path(&fixture);
    let launches = common::launch_recorder::install(&fixture, "goose", &format!(
        "seen=missing; i=0\n\
         while [ $i -lt {PREWARM_POLL_ATTEMPTS} ]; do\n\
         if grep -q '^root Ada' '{record}' 2>/dev/null && \
         grep -q '^group Ada' '{record}' && grep -q '^inline Ada' '{record}' && \
         grep -q '^referenced Ada' '{record}'; then seen=prepared; break; fi\n\
         sleep 0.025; i=$((i + 1))\n\
         done\n\
         echo $seen > \"$dir/containers-seen\"\nexit 0",
        record = record.display(),
    ));
    write_document(&fixture, "prompt.md", "---\n---\nWork.\n");
    write_document(&fixture, "nested.md", r#"---
failure:
    - say: "referenced {{ env.PREWARM_NAME }}"
sequence:
    - name: prompt
      prompt: prompt.md
---
Nested.
"#);
    let sequence = write_document(&fixture, "seq.md", r#"---
failure:
    - say: "root {{ env.PREWARM_NAME }}"
sequence:
    - name: group
      group:
          failure:
              - say: "group {{ env.PREWARM_NAME }}"
          tasks:
              - name: inline
                failure:
                    - say: "inline {{ env.PREWARM_NAME }}"
                sequence:
                    - name: referenced
                      sequence: nested.md
---
Sequence.
"#);
    let output = observed(&fixture, "record")
        .env("PREWARM_NAME", "Ada")
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    let prepared = recorded(&record);
    assert_eq!(fs::read_to_string(launches.join("containers-seen")).unwrap().trim(), "prepared", "{stderr}");
    assert_eq!(sorted(prepared), ["group Ada", "inline Ada", "referenced Ada", "root Ada"], "{stderr}");
    assert!(!fixture.audio_spool().exists(), "nothing was spoken");
}

/// The prompt document every deferred-task test runs: its own `env` and
/// `ctx` reads are the control, prepared when the document is prepared.
const DEFERRED_DOCUMENT: &str = "---\nfailure:\n    - when: \"false\"\n      then:\n          - say: \"doc env {{ env.PREWARM_NAME }}\"\n          - say: \"doc ctx {{ ctx.today_utc }}\"\n---\nWork.\n";

/// A guarded `property:` stack, indented by `indent`, whose phrases read what
/// sequence preflight cannot know: the task's `env` and `ctx` captures and a
/// frontmatter value only a template produces. A literal is the control
/// preflight already queues.
fn deferred_stack(property: &str, indent: &str) -> String {
    format!(
        "{indent}{property}:\n{indent}    - when: \"false\"\n{indent}      then:\n\
         {indent}          - say: literal control\n\
         {indent}          - say: \"task env {{{{ env.PREWARM_NAME }}}}\"\n\
         {indent}          - say: \"task ctx {{{{ ctx.today_utc }}}}\"\n\
         {indent}          - say: \"task derived {{{{ derived }}}}\"\n"
    )
}

/// The sequence document for one task site: a top-level task, a serial group
/// member, or a parallel group member, carrying `stack` (`None` for none).
fn deferred_sequence(site: &str, stack: Option<&str>) -> String {
    let (head, indent) = match site {
        "top" => ("    - name: first\n      prompt: doc.md\n", "      "),
        "serial" | "parallel" => (
            if site == "serial" {
                "    - name: group\n      group:\n          max_parallel: 1\n          tasks:\n              - name: member\n                prompt: doc.md\n"
            } else {
                "    - name: group\n      group:\n          tasks:\n              - name: member\n                prompt: doc.md\n"
            },
            "                ",
        ),
        other => panic!("unknown site {other}"),
    };
    let stack = stack.map(|property| deferred_stack(property, indent)).unwrap_or_default();
    format!("---\nproject: Widget\nderived: \"{{{{ project }}}} ready\"\nsequence:\n{head}{stack}---\nSequence.\n")
}

/// Run `claudine sequence` over one task site with the child environment
/// `PREWARM_NAME=Ada`, returning every preparation and the UTC dates the run
/// could have captured.
fn run_deferred(name: &str, site: &str, stack: Option<&str>) -> (Vec<(String, String)>, Vec<String>) {
    let fixture = CliProcessFixture::named(name);
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    write_document(&fixture, "doc.md", DEFERRED_DOCUMENT);
    let sequence = write_document(&fixture, "seq.md", &deferred_sequence(site, stack));

    let today = || chrono::Utc::now().date_naive().to_string();
    let before = today();
    let output = observed(&fixture, "record")
        .env("PREWARM_NAME", "Ada")
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .output()
        .unwrap();
    let after = today();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(output.status.success(), "{stderr}");
    assert_eq!(common::launch_recorder::launches(&launches).len(), 1, "{stderr}");
    assert!(!fixture.audio_spool().exists(), "nothing was spoken");
    let mut prepared = recorded_with_config(&record_path(&fixture));
    prepared.sort();
    (prepared, vec![before, after])
}

/// Retired task stacks fail before speech preparation or provider launch.
macro_rules! deferred_task_stack_tests {
    ($($test:ident: $site:literal, $property:literal;)*) => {$(
        #[test]
        fn $test() {
            let fixture = CliProcessFixture::named(stringify!($test));
            let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
            write_document(&fixture, "doc.md", DEFERRED_DOCUMENT);
            let sequence = write_document(&fixture, "seq.md", &deferred_sequence($site, Some($property)));
            let output = observed(&fixture, "record")
                .args(["sequence", "--goose", sequence.to_str().unwrap()]).output().unwrap();
            let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
            assert!(!output.status.success(), "{stderr}");
            assert!(stderr.contains($property) && stderr.contains("removed"), "{stderr}");
            assert!(common::launch_recorder::launches(&launches).is_empty(), "{stderr}");
            assert_no_preparation(&fixture, &format!("nothing was prepared: {stderr}"));
            assert!(!fixture.audio_spool().exists(), "nothing was spoken");
        }
    )*};
}

deferred_task_stack_tests! {
    removed_top_level_task_setup_is_rejected_before_preparation: "top", "setup";
    removed_top_level_task_teardown_is_rejected_before_preparation: "top", "teardown";
    removed_serial_member_setup_is_rejected_before_preparation: "serial", "setup";
    removed_serial_member_teardown_is_rejected_before_preparation: "serial", "teardown";
    removed_parallel_member_setup_is_rejected_before_preparation: "parallel", "setup";
    removed_parallel_member_teardown_is_rejected_before_preparation: "parallel", "teardown";
}

/// The control: a prompt task's own document prepares its `env` and `ctx`
/// reads with the values the task captured.
#[test]
fn a_prompt_documents_env_and_ctx_phrases_are_prepared_resolved() {
    let (prepared, dates) = run_deferred("prewarm-deferred-document", "top", None);
    let texts: Vec<&str> = prepared.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        dates
            .iter()
            .any(|date| texts == [format!("doc ctx {date}").as_str(), "doc env Ada"]),
        "{prepared:?}"
    );
}

/// A group container that authors `setup:` is rejected before anything runs,
/// so a group adds no speech site of its own.
#[test]
fn a_group_container_with_setup_is_rejected_before_any_preparation() {
    let fixture = CliProcessFixture::named("prewarm-group-container");
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    write_document(&fixture, "doc.md", DEFERRED_DOCUMENT);
    let sequence = write_document(
        &fixture,
        "seq.md",
        &format!(
            "---\nsequence:\n    - name: group\n{}      group:\n          max_parallel: 1\n          tasks:\n              - name: member\n                prompt: doc.md\n---\nSequence.\n",
            deferred_stack("setup", "      "),
        ),
    );

    let output = observed(&fixture, "record")
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("setup") && stderr.contains("removed"), "{stderr}");
    assert!(common::launch_recorder::launches(&launches).is_empty(), "{stderr}");
    assert_no_preparation(&fixture, &format!("nothing was prepared\n{stderr}"));
}
