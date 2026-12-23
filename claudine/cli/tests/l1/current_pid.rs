//! `current.claudine_pid` and `current.agent_pid` as a composed document reads
//! them, end to end through the `claudine` binary.
//!
//! The provider is the compiled `claudine-fake-goose` in its `FAKE_DIR` mode:
//! each launch writes its own process ID to `pid-<n>.txt`, which is the child
//! ID the wrapper's spawn returned, since the fake is the binary Claudine
//! spawns. Lifecycle events record what they read with `append_line`, so
//! every case runs on every OS.

use std::fs;
use std::path::{Path, PathBuf};

use crate::common;
use common::CliProcessFixture;

/// A fixture whose `goose` is the compiled fake provider.
fn fixture(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    fixture
}

fn write_doc(fixture: &CliProcessFixture, name: &str, content: &str) -> PathBuf {
    let path = fixture.cwd().join(name);
    fs::write(&path, content).unwrap();
    path
}

fn fake_dir(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("fake")
}

/// The PID launch `n` (1-based) recorded for itself.
fn launch_pid(fixture: &CliProcessFixture, n: usize) -> String {
    fs::read_to_string(fake_dir(fixture).join(format!("pid-{n}.txt")))
        .unwrap_or_else(|error| panic!("launch {n} recorded no PID: {error}"))
}

/// How many times the provider launched.
fn launches(fixture: &CliProcessFixture) -> usize {
    (1..).take_while(|n| fake_dir(fixture).join(format!("pid-{n}.txt")).exists()).count()
}

fn events(fixture: &CliProcessFixture) -> Vec<String> {
    fs::read_to_string(fixture.cwd().join("events.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

struct Run {
    code: Option<i32>,
    stderr: String,
    /// The `claudine` process's own ID, as the test runner spawned it.
    pid: u32,
}

/// Runs `claudine <subcommand> --goose <doc>` with the fake in `FAKE_DIR`
/// mode, following `plan` (`ok`, `fail`, … per launch).
fn run(fixture: &CliProcessFixture, subcommand: &str, doc: &Path, plan: &str, extra_env: &[(&str, &str)]) -> Run {
    let mut command = fixture.command_std();
    command
        .env("FAKE_DIR", fake_dir(fixture))
        .env("FAKE_PLAN", plan)
        .args([subcommand, "--goose", doc.to_str().unwrap()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    for (key, value) in extra_env {
        command.env(key, value);
    }
    let child = command.spawn().expect("spawn claudine");
    let pid = child.id();
    let output = child.wait_with_output().expect("wait for claudine");
    Run {
        code: output.status.code(),
        stderr: common::strip_ansi(&String::from_utf8_lossy(&output.stderr)),
        pid,
    }
}

/// A lifecycle line recording what an event read: the wrapper, the child, and
/// whether the child read as `null` (which renders as empty text).
fn reads(label: &str) -> String {
    format!(
        "\"{label} claudine={{{{ current.claudine_pid }}}} agent={{{{ current.agent_pid }}}} none={{{{ current.agent_pid == null }}}}\""
    )
}

fn line(event: &str, wrapper: u32, agent: Option<&str>) -> String {
    match agent {
        Some(agent) => format!("{event} claudine={wrapper} agent={agent} none=false"),
        None => format!("{event} claudine={wrapper} agent= none=true"),
    }
}

/// A partial-capture warning means some read had no answer: these members
/// always have one in a Claudine run.
fn assert_no_partial_capture(run: &Run) {
    assert!(
        !run.stderr.contains("Partial runtime capture"),
        "no PID read may go unanswered: {}",
        run.stderr
    );
}

fn terminal_events_doc() -> String {
    format!(
        "---\n\
start:\n  - append_line: [events.log, {}]\n\
success:\n  - append_line: [events.log, {}]\n\
failure:\n  - append_line: [events.log, {}]\n\
finalize:\n  - append_line: [events.log, {}]\n\
---\n\
Say hello.\n",
        reads("start"),
        reads("success"),
        reads("failure"),
        reads("finalize"),
    )
}

#[test]
fn terminal_events_read_the_wrapper_and_the_child_it_spawned() {
    let fixture = fixture("current-pid-terminal");
    let doc = write_doc(&fixture, "prompt.md", &terminal_events_doc());
    let run = run(&fixture, "compose", &doc, "ok", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let agent = launch_pid(&fixture, 1);
    assert_eq!(
        events(&fixture),
        [
            line("start", run.pid, None),
            line("success", run.pid, Some(&agent)),
            line("finalize", run.pid, Some(&agent)),
        ],
        "{}",
        run.stderr
    );
    assert_no_partial_capture(&run);
}

/// A child that ran and failed is still the child that ran: `failure` and
/// `finalize` keep its ID after it exited.
#[test]
fn a_failed_child_is_retained_through_failure_and_finalize() {
    let fixture = fixture("current-pid-failure");
    let doc = write_doc(&fixture, "prompt.md", &terminal_events_doc());
    let run = run(&fixture, "compose", &doc, "fail", &[]);
    assert_ne!(run.code, Some(0), "{}", run.stderr);
    let agent = launch_pid(&fixture, 1);
    assert_eq!(
        events(&fixture),
        [
            line("start", run.pid, None),
            line("failure", run.pid, Some(&agent)),
            line("finalize", run.pid, Some(&agent)),
        ],
        "{}",
        run.stderr
    );
}

/// The wrapper's own process, never what the caller put in the launch
/// environment; and an inherited `AGENT_PID` is no evidence of the child.
#[test]
fn spoofed_launch_variables_supply_neither_member() {
    let fixture = fixture("current-pid-spoofed");
    let doc = write_doc(&fixture, "prompt.md", &terminal_events_doc());
    let run = run(&fixture, "compose", &doc, "ok", &[("CLAUDINE_PID", "424242"), ("AGENT_PID", "434343")]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let agent = launch_pid(&fixture, 1);
    assert_eq!(
        events(&fixture),
        [
            line("start", run.pid, None),
            line("success", run.pid, Some(&agent)),
            line("finalize", run.pid, Some(&agent)),
        ],
        "{}",
        run.stderr
    );
}

/// The composed prompt is prepared before the spawn: it reads the wrapper and
/// a `null` child.
#[test]
fn the_composed_body_reads_the_wrapper_and_no_child() {
    let fixture = fixture("current-pid-body");
    let doc = write_doc(
        &fixture,
        "prompt.md",
        "---\ntitle: body\n---\nwrapper={{ current.claudine_pid }} child={{ current.agent_pid == null }}\n",
    );
    let run = run(&fixture, "compose", &doc, "ok", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let prompt = fs::read_to_string(fake_dir(&fixture).join("launch-1.txt")).unwrap();
    assert!(
        prompt.contains(&format!("wrapper={} child=true", run.pid)),
        "prompt: {prompt}"
    );
    assert_no_partial_capture(&run);
}

/// A retried attempt starts empty, and each attempt's events read its own
/// child: attempt 1's `failure` reads launch 1, attempt 2's `start` reads
/// nothing yet, and its `success` reads launch 2.
#[test]
fn a_retry_starts_empty_and_reads_its_own_child() {
    let fixture = fixture("current-pid-retry");
    let doc = write_doc(
        &fixture,
        "prompt.md",
        &format!(
            "---\n\
start:\n  - append_line: [events.log, {}]\n\
success:\n  - append_line: [events.log, {}]\n\
failure:\n  - append_line: [events.log, {}]\n  - retry: {{ max_attempts: 1 }}\n\
---\n\
Say hello.\n",
            reads("start"),
            reads("success"),
            reads("failure"),
        ),
    );
    let run = run(&fixture, "compose", &doc, "fail,ok", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(launches(&fixture), 2, "{}", run.stderr);
    let (first, second) = (launch_pid(&fixture, 1), launch_pid(&fixture, 2));
    assert_ne!(first, second);
    assert_eq!(
        events(&fixture),
        [
            line("start", run.pid, None),
            line("failure", run.pid, Some(&first)),
            line("start", run.pid, None),
            line("success", run.pid, Some(&second)),
        ],
        "{}",
        run.stderr
    );
}

/// Each loop pass is its own attempt: its `start` reads no child, and the
/// gate and the condition after it read the child that pass ran.
#[test]
fn each_loop_pass_reads_its_own_child_at_its_gate_and_condition() {
    let fixture = fixture("current-pid-loop");
    let doc = write_doc(
        &fixture,
        "prompt.md",
        &format!(
            "---\n\
start:\n  - append_line: [events.log, {}]\n\
loop:\n  until: \"current.agent_pid != null && loop.count >= 2\"\n  max: 3\n  gate:\n    - append_line: [events.log, {}]\n\
---\n\
Say hello.\n",
            reads("start"),
            reads("gate"),
        ),
    );
    let run = run(&fixture, "compose", &doc, "ok,ok", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(launches(&fixture), 2, "{}", run.stderr);
    let (first, second) = (launch_pid(&fixture, 1), launch_pid(&fixture, 2));
    assert_eq!(
        events(&fixture),
        [
            line("start", run.pid, None),
            line("gate", run.pid, Some(&first)),
            line("start", run.pid, None),
            line("gate", run.pid, Some(&second)),
        ],
        "{}",
        run.stderr
    );
}

/// A proxy target is another document's attempt: it starts empty and reads
/// its own child, while the outgoing document's `failure` read the first.
#[test]
fn a_proxy_target_starts_empty_and_reads_its_own_child() {
    let fixture = fixture("current-pid-proxy");
    write_doc(
        &fixture,
        "target.md",
        &format!(
            "---\n\
start:\n  - append_line: [events.log, {}]\n\
success:\n  - append_line: [events.log, {}]\n\
---\n\
Target.\n",
            reads("target-start"),
            reads("target-success"),
        ),
    );
    let doc = write_doc(
        &fixture,
        "prompt.md",
        &format!(
            "---\n\
failure:\n  - append_line: [events.log, {}]\n  - proxy: ./target.md\n\
---\n\
Say hello.\n",
            reads("source-failure"),
        ),
    );
    let run = run(&fixture, "compose", &doc, "fail,ok", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let (first, second) = (launch_pid(&fixture, 1), launch_pid(&fixture, 2));
    assert_eq!(
        events(&fixture),
        [
            line("source-failure", run.pid, Some(&first)),
            line("target-start", run.pid, None),
            line("target-success", run.pid, Some(&second)),
        ],
        "{}",
        run.stderr
    );
}

/// Sibling steps each read their own child, and the sequence's own events,
/// which own no provider child, read `null` before and after them.
#[test]
fn sequence_steps_read_their_own_child_and_container_events_read_none() {
    let fixture = fixture("current-pid-sequence");
    for step in ["one", "two"] {
        write_doc(
            &fixture,
            &format!("{step}.md"),
            &format!("---\nsuccess:\n  - append_line: [events.log, {}]\n---\nStep {step}.\n", reads(step)),
        );
    }
    let doc = write_doc(
        &fixture,
        "flow.yaml",
        &format!(
            "kind: sequence\n\
start:\n  - append_line: [events.log, {}]\n\
finalize:\n  - append_line: [events.log, {}]\n\
sequence:\n  - name: one\n    prompt: ./one.md\n  - name: two\n    prompt: ./two.md\n",
            reads("sequence-start"),
            reads("sequence-finalize"),
        ),
    );
    let run = run(&fixture, "sequence", &doc, "ok,ok", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let (first, second) = (launch_pid(&fixture, 1), launch_pid(&fixture, 2));
    assert_eq!(
        events(&fixture),
        [
            line("sequence-start", run.pid, None),
            line("one", run.pid, Some(&first)),
            line("two", run.pid, Some(&second)),
            line("sequence-finalize", run.pid, None),
        ],
        "{}",
        run.stderr
    );
}

/// Parallel legs overlap, yet each reads the child it spawned.
#[test]
fn overlapping_group_legs_each_read_their_own_child() {
    let fixture = fixture("current-pid-group");
    write_doc(
        &fixture,
        "leg.md",
        &format!("---\nsuccess:\n  - append_line: [events.log, {}]\n---\nLeg.\n", reads("leg")),
    );
    let doc = write_doc(
        &fixture,
        "flow.yaml",
        "kind: sequence\nsequence:\n  - name: legs\n    group:\n      name: legs\n      tasks:\n        - name: a\n          prompt: ./leg.md\n        - name: b\n          prompt: ./leg.md\n",
    );
    // Both legs sleep, so the two children are alive at the same time.
    let run = run(&fixture, "sequence", &doc, "sleep:400,sleep:400", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let mut observed = events(&fixture);
    observed.sort();
    let mut expected = vec![
        line("leg", run.pid, Some(&launch_pid(&fixture, 1))),
        line("leg", run.pid, Some(&launch_pid(&fixture, 2))),
    ];
    expected.sort();
    assert_eq!(observed, expected, "{}", run.stderr);
}

/// `prep` runs its target as a new document: the target reads its own child,
/// and the caller's later reads keep the caller's attempt.
#[test]
fn a_prep_target_reads_its_own_child_and_the_caller_keeps_its_own() {
    let fixture = fixture("current-pid-prep");
    write_doc(
        &fixture,
        "helper.md",
        &format!("---\nsuccess:\n  - append_line: [events.log, {}]\n---\nHelper.\n", reads("helper-success")),
    );
    let doc = write_doc(
        &fixture,
        "prompt.md",
        &format!(
            "---\n\
success:\n  - prep: ./helper.md\n  - append_line: [events.log, {}]\n\
---\n\
Say hello.\n",
            reads("caller-success"),
        ),
    );
    let run = run(&fixture, "compose", &doc, "ok,ok", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let (caller, helper) = (launch_pid(&fixture, 1), launch_pid(&fixture, 2));
    assert_eq!(
        events(&fixture),
        [
            line("helper-success", run.pid, Some(&helper)),
            line("caller-success", run.pid, Some(&caller)),
        ],
        "{}",
        run.stderr
    );
}

/// A dry run launches nothing and fires no event: the preview reads the
/// wrapper and a `null` child.
#[test]
fn a_dry_run_previews_the_wrapper_and_no_child() {
    let fixture = fixture("current-pid-dry-run");
    let doc = write_doc(
        &fixture,
        "prompt.md",
        &format!(
            "---\nstart:\n  - append_line: [events.log, {}]\n---\nwrapper={{{{ current.claudine_pid }}}} child={{{{ current.agent_pid == null }}}}\n",
            reads("start"),
        ),
    );
    let output = fixture
        .command_std()
        .env("FAKE_DIR", fake_dir(&fixture))
        .args(["compose", "--goose", "--dry-run", doc.to_str().unwrap()])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let stdout = common::strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = common::strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{stdout}\n{stderr}");
    assert_eq!(launches(&fixture), 0);
    assert!(events(&fixture).is_empty(), "a dry run fires no event");
    assert!(stdout.contains("child=true"), "{stdout}\n{stderr}");
    assert!(stdout.contains("wrapper="), "{stdout}\n{stderr}");
}

/// The PIDs are late `current` reads: no command's bytes may come from them.
///
/// Shell bytes are fixed (and approved) before anything runs, and the PIDs
/// exist only once the run does, so a shell reading either is refused at
/// preflight by the rule every `current` read already meets. A `when:` guard
/// reads them at event time and selects non-shell actions with no approval.
mod shell_approval_boundary {
    use super::*;
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};

    /// The PID fixture plus `argv-recorder`, the program every shell runs, and
    /// a user rule admitting any `argv-recorder` command: a refusal here is
    /// the PID read's, never the policy's.
    fn shell_fixture(name: &str) -> CliProcessFixture {
        let fixture = fixture(name);
        fs::copy(
            biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
            fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
        )
        .expect("the recorder fixture binary is built with `test-fixtures`");
        common::write_shell_permissions(fixture.home(), "prefix argv-recorder\n");
        fixture
    }

    /// The user's configuration, where an approval would be saved. Claudine
    /// moves the rules `write_shell_permissions` wrote into its own file on
    /// first run.
    fn saved_rules(fixture: &CliProcessFixture) -> String {
        [".darkmatter.yaml", ".claudine/config.yaml"]
            .map(|file| fs::read_to_string(fixture.home().join(file)).unwrap_or_default())
            .join("\n")
    }

    /// Every argument vector `argv-recorder` received, in order.
    fn commands(fixture: &CliProcessFixture) -> Vec<Vec<String>> {
        let records = fixture.cwd().join("argv.bin");
        if !records.exists() {
            return Vec::new();
        }
        read_argv_records(&records).expect("the recorder writes whole records")
    }

    fn run_shell(fixture: &CliProcessFixture, subcommand: &str, doc: &Path) -> Run {
        run(fixture, subcommand, doc, "ok,ok", &[(ARGV_RECORDER_FILE, fixture.cwd().join("argv.bin").to_str().unwrap())])
    }

    /// The refusal every `current` read in a shell already meets, by route:
    /// a sequence's closed graph audit, and a single document's lifecycle
    /// shell preparation.
    fn existing_refusal(subcommand: &str) -> &'static str {
        match subcommand {
            "sequence" => "references `current`",
            _ => "is not available in the `claudine.approval.lifecycle-shell` scope (`claudine.preflight-unavailable`)",
        }
    }

    /// Runs `doc` with its shell reading `current.<member>`, expecting the
    /// route's existing `current` refusal before anything runs: no command
    /// ran, no provider launched, the user's rules gained no approval, and the
    /// resolved PID bytes were never offered for approval. Then runs the same
    /// document reading an ordinary value, which the same rule admits and
    /// runs, so the refusal is the PID read's alone.
    fn assert_refused_then_control_runs(name: &str, subcommand: &str, doc: impl Fn(&str) -> String, member: &str) {
        let fixture = shell_fixture(name);
        let name = if subcommand == "sequence" { "doc.yaml" } else { "doc.md" };
        let path = write_doc(&fixture, name, &doc(&format!("current.{member}")));

        let refused = run_shell(&fixture, subcommand, &path);

        assert_ne!(refused.code, Some(0), "{}", refused.stderr);
        // The renderer may wrap inside a word, behind a box gutter.
        let squeezed: String = refused.stderr.replace(['┃', '│'], " ").split_whitespace().collect();
        let expected: String = existing_refusal(subcommand).split_whitespace().collect();
        assert!(squeezed.contains(&expected), "{}", refused.stderr);
        assert!(subcommand == "sequence" || refused.stderr.contains("(expression/not-allowed)"), "{}", refused.stderr);
        assert!(commands(&fixture).is_empty(), "nothing may run: {}", refused.stderr);
        assert_eq!(launches(&fixture), 0, "{}", refused.stderr);
        let saved = saved_rules(&fixture);
        assert_eq!(saved.matches("argv-recorder").count(), 1, "a refusal records no approval: {saved}");
        assert!(
            !squeezed.contains(&format!("argv-recorderpid{}", refused.pid)),
            "the resolved bytes are never offered: {}",
            refused.stderr
        );

        let path = write_doc(&fixture, name, &doc("label"));
        let admitted = run_shell(&fixture, subcommand, &path);
        assert_eq!(admitted.code, Some(0), "{}", admitted.stderr);
        assert!(
            commands(&fixture).contains(&vec!["pid".to_string(), "x".to_string()]),
            "{:?}: {}",
            commands(&fixture),
            admitted.stderr
        );
    }

    fn first_task(read: &str) -> String {
        format!(
            "kind: sequence\nlabel: x\n$schema:\n    label: string\nsequence:\n    - name: one\n      shell: \"argv-recorder pid {{{{ {read} }}}}\"\n"
        )
    }

    fn later_task(read: &str) -> String {
        format!(
            "kind: sequence\nlabel: x\n$schema:\n    label: string\nsequence:\n    - name: one\n      shell: argv-recorder one\n    - name: two\n      shell: \"argv-recorder pid {{{{ {read} }}}}\"\n"
        )
    }

    fn sequence_event(event: &str) -> impl Fn(&str) -> String {
        move |read| {
            format!(
                "kind: sequence\nlabel: x\n$schema:\n    label: string\n{event}:\n    - shell: \"argv-recorder pid {{{{ {read} }}}}\"\nsequence:\n    - name: one\n      shell: argv-recorder one\n"
            )
        }
    }

    fn prompt_event(event: &str) -> impl Fn(&str) -> String {
        move |read| {
            format!(
                "---\nlabel: x\n$schema:\n    label: string\n{event}:\n    - shell: \"argv-recorder pid {{{{ {read} }}}}\"\n---\nSay hello.\n"
            )
        }
    }

    macro_rules! refused {
        ($($name:ident: $subcommand:literal, $doc:expr;)*) => {
            mod claudine_pid {
                use super::*;
                $(#[test] fn $name() { assert_refused_then_control_runs("current-pid-shell", $subcommand, $doc, "claudine_pid"); })*
            }
            mod agent_pid {
                use super::*;
                $(#[test] fn $name() { assert_refused_then_control_runs("current-pid-shell", $subcommand, $doc, "agent_pid"); })*
            }
        };
    }

    refused! {
        first_sequence_task: "sequence", first_task;
        later_sequence_task: "sequence", later_task;
        sequence_start_event: "sequence", sequence_event("start");
        sequence_success_event: "sequence", sequence_event("success");
        prompt_start_event: "compose", prompt_event("start");
        prompt_success_event: "compose", prompt_event("success");
    }

    /// A PID read is refused before approval is consulted, on both routes,
    /// whether or not the provider bypass is requested.
    #[test]
    fn yolo_does_not_admit_a_pid_read() {
        for (subcommand, doc) in [("sequence", first_task("current.agent_pid")), ("compose", prompt_event("start")("current.claudine_pid"))] {
            let fixture = fixture("current-pid-shell-yolo");
            fs::copy(
                biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
                fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
            )
            .unwrap();
            let name = if subcommand == "sequence" { "doc.yaml" } else { "doc.md" };
            let path = write_doc(&fixture, name, &doc);
            let output = fixture
                .command_std()
                .env("FAKE_DIR", fake_dir(&fixture))
                .env(ARGV_RECORDER_FILE, fixture.cwd().join("argv.bin"))
                .args([subcommand, "--goose", "--yolo", path.to_str().unwrap()])
                .stdin(std::process::Stdio::null())
                .output()
                .unwrap();
            let stderr = common::strip_ansi(&String::from_utf8_lossy(&output.stderr));
            let squeezed: String = stderr.replace(['┃', '│'], " ").split_whitespace().collect();
            let expected: String = existing_refusal(subcommand).split_whitespace().collect();
            assert_ne!(output.status.code(), Some(0), "{subcommand}: {stderr}");
            assert!(squeezed.contains(&expected), "{subcommand}: {stderr}");
            assert!(subcommand == "sequence" || stderr.contains("(expression/not-allowed)"), "{subcommand}: {stderr}");
            assert!(commands(&fixture).is_empty(), "{subcommand}: {stderr}");
            assert_eq!(launches(&fixture), 0, "{subcommand}: {stderr}");
        }
    }

    /// A `when:` guard is not shell bytes: terminal events read both PIDs at
    /// event time and select a non-shell action with no approval at all (no
    /// rule, no terminal). The `== null` guard is the false control.
    #[test]
    fn terminal_event_guards_read_the_pids_without_shell_approval() {
        let fixture = fixture("current-pid-guards");
        let doc = write_doc(
            &fixture,
            "prompt.md",
            r#"---
success:
  - when: "current.agent_pid != null"
    append_line: [events.log, success-guarded]
  - when: "current.agent_pid == null"
    append_line: [events.log, success-unguarded]
finalize:
  - when: "current.claudine_pid > 0"
    append_line: [events.log, finalize-guarded]
---
Say hello.
"#,
        );
        let run = run(&fixture, "compose", &doc, "ok", &[]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 1, "{}", run.stderr);
        assert_eq!(events(&fixture), ["success-guarded", "finalize-guarded"], "{}", run.stderr);
        let saved = saved_rules(&fixture);
        assert!(saved.contains("shell-commands: []"), "no rule was needed or saved: {saved}");
    }

    /// The same guards on a sequence's own `finalize` (which owns no child,
    /// so `agent_pid` reads `null`) select their action without approval.
    #[test]
    fn sequence_finalize_guards_read_the_pids_without_shell_approval() {
        let fixture = fixture("current-pid-sequence-guards");
        write_doc(&fixture, "step.md", "---\ntitle: step\n---\nStep.\n");
        let doc = write_doc(
            &fixture,
            "flow.yaml",
            r#"kind: sequence
finalize:
  - when: "current.claudine_pid > 0 && current.agent_pid == null"
    append_line: [events.log, finalize-guarded]
  - when: "current.agent_pid != null"
    append_line: [events.log, finalize-unguarded]
sequence:
  - name: one
    prompt: ./step.md
"#,
        );
        let run = run(&fixture, "sequence", &doc, "ok", &[]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 1, "{}", run.stderr);
        assert_eq!(events(&fixture), ["finalize-guarded"], "{}", run.stderr);
        let saved = saved_rules(&fixture);
        assert!(saved.contains("shell-commands: []"), "no rule was needed or saved: {saved}");
    }
}

/// The selector boundary end to end: only the dotted read, parenthesized or
/// not, reads the wrapper PID. A bracket or member step on bare `current`
/// reads the key listing's `null` placeholder, which the launch check types
/// as `null`, so a numeric call on it is refused before any event runs or
/// any provider launches, and a guard on it takes the `null` branch.
mod selectors {
    use super::*;

    fn guard_doc(read: &str) -> String {
        format!(
            "---\n\
start:\n  - when: \"min({read}, 5) > 0\"\n    then:\n      - append_line: [events.log, guarded]\n\
---\n\
Say hello.\n"
        )
    }

    fn gate_doc(read: &str) -> String {
        format!(
            "---\n\
loop:\n  until: \"true\"\n  max: 1\n  gate:\n    - when: \"min({read}, 5) > 0\"\n      then:\n        - append_line: [events.log, gated]\n\
---\n\
Say hello.\n"
        )
    }

    fn assert_runs(name: &str, doc: String, expected: &str) {
        let fixture = fixture(name);
        let doc = write_doc(&fixture, "prompt.md", &doc);
        let run = run(&fixture, "compose", &doc, "ok", &[]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(events(&fixture), [expected], "{}", run.stderr);
    }

    fn assert_refused(name: &str, doc: String, read: &str) {
        let fixture = fixture(name);
        let doc = write_doc(&fixture, "prompt.md", &doc);
        let run = run(&fixture, "compose", &doc, "ok", &[]);
        assert_ne!(run.code, Some(0), "{}", run.stderr);
        assert!(
            run.stderr.contains("(expression/arguments/invalid-type)") && run.stderr.contains("■ Error:") && run.stderr.contains("is null"),
            "{read}: {}",
            run.stderr
        );
        assert_eq!(launches(&fixture), 0, "{read}: refused before launch: {}", run.stderr);
        assert!(events(&fixture).is_empty(), "{read}: no event ran: {:?}", events(&fixture));
    }

    #[test]
    fn a_dotted_guard_reads_the_wrapper() {
        assert_runs("current-pid-selector-guard-dotted", guard_doc("(current.claudine_pid)"), "guarded");
    }

    #[test]
    fn a_bracket_guard_is_refused_before_launch() {
        assert_refused("current-pid-selector-guard-bracket", guard_doc("current['claudine_pid']"), "bracket");
    }

    #[test]
    fn a_dotted_loop_gate_reads_the_wrapper() {
        assert_runs("current-pid-selector-gate-dotted", gate_doc("current.claudine_pid"), "gated");
    }

    #[test]
    fn a_member_step_loop_gate_is_refused_before_launch() {
        assert_refused("current-pid-selector-gate-member", gate_doc("(current).claudine_pid"), "member step");
    }

    fn assert_prompt_refused(name: &str, subcommand: &str, doc: &str) {
        let fixture = fixture(name);
        let doc = write_doc(&fixture, "prompt.md", doc);
        let run = run(&fixture, subcommand, &doc, "ok", &[]);
        assert_ne!(run.code, Some(0), "{}", run.stderr);
        assert!(run.stderr.contains("is null"), "{}", run.stderr);
        assert_eq!(launches(&fixture), 0, "refused before launch: {}", run.stderr);
    }

    #[test]
    fn a_bracket_read_in_the_body_is_refused_before_launch() {
        assert_prompt_refused(
            "current-pid-selector-body",
            "compose",
            "---\ntitle: body\n---\nwrapper={{ min(current['claudine_pid'], 5) }}\n",
        );
    }

    #[test]
    fn a_member_step_in_an_inline_prompt_is_refused_before_launch() {
        assert_prompt_refused(
            "current-pid-selector-inline",
            "inline-compose",
            "---\nprompt: \"wrapper={{ min((current).claudine_pid, 5) }}\"\n---\n",
        );
    }

    /// A presence guard on the placeholder is no error: it reads `null`, as
    /// typed, and takes the `else` branch where the dotted guard takes `then`.
    #[test]
    fn a_presence_guard_on_the_placeholder_takes_the_null_branch() {
        let doc = "---\n\
start:\n  - when: \"current['claudine_pid'] != null\"\n    then:\n      - append_line: [events.log, bracket-live]\n    else:\n      - append_line: [events.log, bracket-null]\n  - when: \"current.claudine_pid != null\"\n    then:\n      - append_line: [events.log, dotted-live]\n\
---\n\
Say hello.\n";
        let fixture = fixture("current-pid-selector-presence");
        let doc = write_doc(&fixture, "prompt.md", doc);
        let run = run(&fixture, "compose", &doc, "ok", &[]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(events(&fixture), ["bracket-null", "dotted-live"], "{}", run.stderr);
    }
}

/// Each launch boundary, compared with what the fixture observed of its own
/// process: before a successful spawn every event reads `null`; after one, the
/// attempt's terminal and cleanup events read that child even when execution
/// then fails; and a failed replacement clears the visible child while the
/// run still routes to `failure`.
///
/// Failures at the spawn boundary itself come from the `test-fixtures` seam
/// `CLAUDINE_TEST_SPAWN_FAULTS` (`exec/spawn/observation.rs`).
mod launch_boundaries {
    use super::*;

    fn every_event_doc() -> String {
        format!(
            "---\n\
initialize:\n  - append_line: [events.log, {}]\n\
start:\n  - append_line: [events.log, {}]\n\
blocked:\n  - append_line: [events.log, {}]\n\
success:\n  - append_line: [events.log, {}]\n\
failure:\n  - append_line: [events.log, {}]\n  - append_line: [failure-error.log, \"{{{{ err.code }}}} {{{{ err.detail.action_failure }}}} {{{{ err.detail.os_error }}}}\"]\n\
finalize:\n  - append_line: [events.log, {}]\n\
---\n\
Say hello.\n",
            reads("initialize"),
            reads("start"),
            reads("blocked"),
            reads("success"),
            reads("failure"),
            reads("finalize"),
        )
    }

    fn failure_error(fixture: &CliProcessFixture) -> String {
        fs::read_to_string(fixture.cwd().join("failure-error.log")).unwrap_or_default()
    }

    fn reads_only(fixture: &CliProcessFixture) -> Vec<String> {
        events(fixture)
    }

    #[test]
    fn a_first_attempt_reads_no_child_before_its_spawn() {
        let fixture = fixture("current-pid-first-attempt");
        let doc = write_doc(&fixture, "prompt.md", &every_event_doc());
        let run = run(&fixture, "compose", &doc, "ok", &[]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        let agent = launch_pid(&fixture, 1);
        assert_eq!(
            reads_only(&fixture),
            [
                line("initialize", run.pid, None),
                line("start", run.pid, None),
                line("success", run.pid, Some(&agent)),
                line("finalize", run.pid, Some(&agent)),
            ],
            "{}",
            run.stderr
        );
        assert_no_partial_capture(&run);
    }

    /// A provider whose interpreter does not exist: the operating system
    /// refuses the spawn, so no child exists for any event to read, and the
    /// failure still routes through `failure` and `finalize`.
    #[cfg(unix)]
    #[test]
    fn a_provider_whose_interpreter_is_missing_leaves_every_event_without_a_child() {
        let fixture = CliProcessFixture::named("current-pid-missing-interpreter");
        common::write_executable(&fixture.bin_dir().join("goose"), "#!/nonexistent/claudine-test-interpreter\n");
        let doc = write_doc(&fixture, "prompt.md", &every_event_doc());
        let run = run(&fixture, "compose", &doc, "ok", &[]);
        assert_ne!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 0);
        assert_eq!(
            reads_only(&fixture),
            [
                line("initialize", run.pid, None),
                line("start", run.pid, None),
                line("failure", run.pid, None),
                line("finalize", run.pid, None),
            ],
            "{}",
            run.stderr
        );
        assert_no_partial_capture(&run);
    }

    /// The portable form of a refused spawn, at the spawn boundary itself.
    #[test]
    fn a_refused_spawn_leaves_every_event_without_a_child() {
        let fixture = fixture("current-pid-refused-spawn");
        let doc = write_doc(&fixture, "prompt.md", &every_event_doc());
        let run = run(&fixture, "compose", &doc, "ok", &[("CLAUDINE_TEST_SPAWN_FAULTS", "refuse")]);
        assert_ne!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 0);
        assert_eq!(
            reads_only(&fixture),
            [
                line("initialize", run.pid, None),
                line("start", run.pid, None),
                line("failure", run.pid, None),
                line("finalize", run.pid, None),
            ],
            "{}",
            run.stderr
        );
        assert!(failure_error(&fixture).contains("lifecycle/failed operating_system injected spawn failure"), "{:?}", failure_error(&fixture));
        assert_no_partial_capture(&run);
    }

    /// An inclusion missing after `initialize` blocks the run before launch:
    /// `blocked` and its `finalize` read no child.
    #[test]
    fn a_preflight_blocked_run_reads_no_child() {
        let fixture = fixture("current-pid-blocked");
        let doc = write_doc(
            &fixture,
            "prompt.md",
            &every_event_doc().replace("Say hello.\n", "::file ./missing.md\n"),
        );
        let run = run(&fixture, "compose", &doc, "ok", &[]);
        assert_ne!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 0);
        assert_eq!(
            reads_only(&fixture),
            [
                line("initialize", run.pid, None),
                line("blocked", run.pid, None),
                line("finalize", run.pid, None),
            ],
            "{}",
            run.stderr
        );
        assert_no_partial_capture(&run);
    }

    /// A child that started, then a setup error before the attempt could use
    /// it: the error reaches `failure` and `finalize`, and both read the child
    /// that ran, as the child recorded itself.
    #[test]
    fn a_setup_failure_after_the_spawn_reaches_failure_and_finalize_with_that_child() {
        let fixture = fixture("current-pid-post-spawn-failure");
        let doc = write_doc(&fixture, "prompt.md", &every_event_doc());
        let run = run(&fixture, "compose", &doc, "ok", &[("CLAUDINE_TEST_SPAWN_FAULTS", "fail-after-exit")]);
        assert_ne!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 1, "{}", run.stderr);
        let agent = launch_pid(&fixture, 1);
        assert_eq!(
            reads_only(&fixture),
            [
                line("initialize", run.pid, None),
                line("start", run.pid, None),
                line("failure", run.pid, Some(&agent)),
                line("finalize", run.pid, Some(&agent)),
            ],
            "{}",
            run.stderr
        );
        assert!(failure_error(&fixture).contains("lifecycle/failed operating_system injected post-spawn setup failure"), "{:?}", events(&fixture));
    }

    /// Kimi's wire (JSON-RPC) launch: a stub that records its own ID, reads
    /// the session's `initialize` and `prompt` requests, and exits.
    #[cfg(unix)]
    #[test]
    fn a_wire_session_child_is_read_by_its_terminal_events() {
        let fixture = CliProcessFixture::named("current-pid-wire");
        let recorded = fixture.cwd().join("kimi-pid.txt");
        common::write_executable(
            &fixture.bin_dir().join("kimi"),
            &format!(
                "#!/bin/sh\nprintf %s \"$$\" > '{}'\nread -r _initialize\nread -r _prompt\nexit 0\n",
                recorded.display()
            ),
        );
        let doc = write_doc(&fixture, "prompt.md", &every_event_doc());
        let mut command = fixture.command_std();
        command
            .args(["compose", "--kimi", doc.to_str().unwrap()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let child = command.spawn().expect("spawn claudine");
        let pid = child.id();
        let output = child.wait_with_output().expect("wait for claudine");
        let run = Run { code: output.status.code(), stderr: common::strip_ansi(&String::from_utf8_lossy(&output.stderr)), pid };
        let agent = fs::read_to_string(&recorded).unwrap_or_else(|error| panic!("the stub never ran: {error}\n{}", run.stderr));
        assert_eq!(
            reads_only(&fixture),
            [
                line("initialize", run.pid, None),
                line("start", run.pid, None),
                line("success", run.pid, Some(&agent)),
                line("finalize", run.pid, Some(&agent)),
            ],
            "{}",
            run.stderr
        );
        assert_eq!(run.code, Some(0), "{}", run.stderr);
    }

    /// The retained steering launch (Codex's managed app-server), through the
    /// compiled fake Codex, which records each launch's own ID.
    mod retained {
        use super::*;

        fn codex_fixture(name: &str) -> CliProcessFixture {
            let fixture = CliProcessFixture::named(name);
            fixture.seed_user_config();
            fs::copy(
                biscuit_test_harness::bin_exe!("claudine-fake-codex"),
                fixture.bin_dir().join(format!("codex{}", std::env::consts::EXE_SUFFIX)),
            )
            .expect("the fake Codex is built with `test-fixtures`");
            fixture
        }

        fn codex_pid(fixture: &CliProcessFixture, n: usize) -> String {
            fs::read_to_string(fixture.cwd().join("codex").join(format!("pid-{n}.txt")))
                .unwrap_or_else(|error| panic!("Codex launch {n} recorded no PID: {error}"))
        }

        fn codex_launched(fixture: &CliProcessFixture, n: usize) -> bool {
            fixture.cwd().join("codex").join(format!("argv-{n}.json")).exists()
        }

        /// Launch 1 was the retained app-server, not `codex exec`.
        fn assert_retained_launch(fixture: &CliProcessFixture, run: &Run) {
            let argv = fs::read_to_string(fixture.cwd().join("codex").join("argv-1.json")).unwrap_or_default();
            assert!(argv.starts_with("[\"app-server\""), "launch 1 must be the managed app-server: {argv}\n{}", run.stderr);
        }

        fn run_codex(fixture: &CliProcessFixture, plan: &str, faults: &str) -> Run {
            let doc = write_doc(fixture, "prompt.md", &every_event_doc());
            let mut command = fixture.command_std();
            command
                .env("FAKE_CODEX_DIR", fixture.cwd().join("codex"))
                .env("FAKE_CODEX_PLAN", plan)
                .env("CLAUDINE_TEST_SPAWN_FAULTS", faults)
                // `--yolo` makes the run trusted outside a Git repository,
                // which the managed launch requires.
                .args(["compose", "--codex", "--yolo", doc.to_str().unwrap()])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            let child = command.spawn().expect("spawn claudine");
            let pid = child.id();
            let output = child.wait_with_output().expect("wait for claudine");
            Run { code: output.status.code(), stderr: common::strip_ansi(&String::from_utf8_lossy(&output.stderr)), pid }
        }

        #[test]
        fn a_ready_retained_child_is_read_by_its_terminal_events() {
            let fixture = codex_fixture("current-pid-retained-ready");
            let run = run_codex(&fixture, "ok", "");
            assert_retained_launch(&fixture, &run);
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            assert!(!codex_launched(&fixture, 2), "{}", run.stderr);
            let agent = codex_pid(&fixture, 1);
            assert_eq!(
                reads_only(&fixture),
                [
                    line("initialize", run.pid, None),
                    line("start", run.pid, None),
                    line("success", run.pid, Some(&agent)),
                    line("finalize", run.pid, Some(&agent)),
                ],
                "{}",
                run.stderr
            );
        }

        /// The retained child accepted no task and Claudine ended the attempt
        /// without a fallback: its terminal events read the retained child.
        #[test]
        fn an_attempt_ended_without_a_fallback_keeps_the_retained_child() {
            let fixture = codex_fixture("current-pid-retained-no-fallback");
            let run = run_codex(&fixture, "refuse-task", "");
            assert_retained_launch(&fixture, &run);
            assert_ne!(run.code, Some(0), "{}", run.stderr);
            assert!(!codex_launched(&fixture, 2), "no fallback: {}", run.stderr);
            let agent = codex_pid(&fixture, 1);
            assert_eq!(
                reads_only(&fixture),
                [
                    line("initialize", run.pid, None),
                    line("start", run.pid, None),
                    line("failure", run.pid, Some(&agent)),
                    line("finalize", run.pid, Some(&agent)),
                ],
                "{}",
                run.stderr
            );
        }

        /// A retained child that never became ready is replaced: the
        /// fallback's terminal events read the fallback, never the replaced
        /// child.
        #[test]
        fn a_fallback_launch_is_the_child_its_terminal_events_read() {
            let fixture = codex_fixture("current-pid-retained-fallback");
            let run = run_codex(&fixture, "refuse-initialize", "");
            assert_retained_launch(&fixture, &run);
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            let (retained, fallback) = (codex_pid(&fixture, 1), codex_pid(&fixture, 2));
            assert_ne!(retained, fallback);
            assert_eq!(
                reads_only(&fixture),
                [
                    line("initialize", run.pid, None),
                    line("start", run.pid, None),
                    line("success", run.pid, Some(&fallback)),
                    line("finalize", run.pid, Some(&fallback)),
                ],
                "{}",
                run.stderr
            );
        }

        /// A fallback that cannot spawn leaves no child to read, yet the run
        /// still routes to `failure`, since the retained child did start.
        #[test]
        fn a_fallback_that_fails_to_spawn_reads_no_child_and_still_routes_to_failure() {
            let fixture = codex_fixture("current-pid-retained-fallback-refused");
            let run = run_codex(&fixture, "refuse-initialize", "pass,refuse");
            assert_retained_launch(&fixture, &run);
            assert_ne!(run.code, Some(0), "{}", run.stderr);
            assert!(codex_launched(&fixture, 1) && !codex_launched(&fixture, 2), "{}", run.stderr);
            assert_eq!(
                reads_only(&fixture),
                [
                    line("initialize", run.pid, None),
                    line("start", run.pid, None),
                    line("failure", run.pid, None),
                    line("finalize", run.pid, None),
                ],
                "{}",
                run.stderr
            );
            assert!(failure_error(&fixture).contains("lifecycle/failed operating_system injected spawn failure"), "{:?}", events(&fixture));
            assert_no_partial_capture(&run);
        }
    }
}

/// Readers outside a lifecycle event: a sequence's approval discovery of a
/// referenced prompt document, the task values (`with:`, group `variables:`,
/// a shell `timeout:`) every task evaluates before it runs, and a discovered
/// system prompt.
///
/// Each reads the same provider-free `current` the sequence's own events and
/// guards read: the running wrapper, and no child, since none has spawned
/// yet. A misspelled member stays an unknown-member refusal, before launch.
mod sequence_values {
    use super::*;
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};

    /// What one row's expression is expected to produce.
    enum Expect {
        /// The wrapper's own process ID.
        Wrapper,
        /// The literal text.
        Text(&'static str),
    }

    /// The prompt every value-carrying row launches: it shows the task value.
    const SHOW_TAG: &str = "value={{ tag }}\n";

    /// The files of one site, the first being the sequence `claudine` runs,
    /// with every `EXPR` replaced by the row's expression.
    type Site = fn() -> Vec<(&'static str, String)>;

    fn prompt_body() -> Vec<(&'static str, String)> {
        vec![
            ("flow.yaml", "kind: sequence\nsequence:\n  - name: one\n    prompt: ./p.md\n".into()),
            ("p.md", "value={{ EXPR }}\n".into()),
        ]
    }

    fn compose_body() -> Vec<(&'static str, String)> {
        vec![
            ("flow.yaml", "kind: sequence\nsequence:\n  - name: one\n    compose: ./p.md\n".into()),
            ("p.md", "value={{ EXPR }}\n".into()),
        ]
    }

    /// An explicit `agent:` takes the CLI's provider out of the choice.
    fn agent_prompt_body() -> Vec<(&'static str, String)> {
        vec![
            ("flow.yaml", "kind: sequence\nsequence:\n  - name: one\n    prompt: ./p.md\n".into()),
            ("p.md", "---\nagent: goose\n---\nvalue={{ EXPR }}\n".into()),
        ]
    }

    fn inline_compose_prompt() -> Vec<(&'static str, String)> {
        vec![
            ("flow.yaml", "kind: sequence\nsequence:\n  - name: one\n    inline-compose: ./p.md\n".into()),
            ("p.md", "---\nprompt: \"value={{ EXPR }}\"\n---\n".into()),
            // The provider's edit: an inline prompt fails when its body stays empty.
            ("edited.md", "---\nprompt: \"value={{ EXPR }}\"\n---\nAnswered.\n".into()),
        ]
    }

    fn root_with() -> Vec<(&'static str, String)> {
        vec![
            (
                "flow.yaml",
                "kind: sequence\nsequence:\n  - name: one\n    prompt: ./t.md\n    with:\n      tag: \"{{ EXPR }}\"\n".into(),
            ),
            ("t.md", SHOW_TAG.into()),
        ]
    }

    /// The same value at a later step, after an earlier task ran.
    fn later_root_with() -> Vec<(&'static str, String)> {
        vec![
            (
                "flow.yaml",
                "kind: sequence\nsequence:\n  - name: zero\n    side_effect:\n      ensure_file: [zero.txt]\n  - name: one\n    prompt: ./t.md\n    with:\n      tag: \"{{ EXPR }}\"\n"
                    .into(),
            ),
            ("t.md", SHOW_TAG.into()),
        ]
    }

    fn nested_child_with() -> Vec<(&'static str, String)> {
        vec![
            (
                "flow.yaml",
                "kind: sequence\nsequence:\n  - name: outer\n    sequence:\n      - name: one\n        prompt: ./t.md\n        with:\n          tag: \"{{ EXPR }}\"\n"
                    .into(),
            ),
            ("t.md", SHOW_TAG.into()),
        ]
    }

    fn group_leg_with() -> Vec<(&'static str, String)> {
        vec![
            (
                "flow.yaml",
                "kind: sequence\nsequence:\n  - name: legs\n    group:\n      name: legs\n      tasks:\n        - name: one\n          prompt: ./t.md\n          with:\n            tag: \"{{ EXPR }}\"\n"
                    .into(),
            ),
            ("t.md", SHOW_TAG.into()),
        ]
    }

    fn task_file_with() -> Vec<(&'static str, String)> {
        vec![
            ("flow.yaml", "kind: sequence\nsequence:\n  - name: one\n    task: ./one.yaml\n".into()),
            ("one.yaml", "kind: task\nprompt: ./t.md\nwith:\n  tag: \"{{ EXPR }}\"\n".into()),
            ("t.md", SHOW_TAG.into()),
        ]
    }

    fn group_variables() -> Vec<(&'static str, String)> {
        vec![
            (
                "flow.yaml",
                "kind: sequence\nsequence:\n  - name: legs\n    group:\n      name: legs\n      variables:\n        tag: \"{{ EXPR }}\"\n      tasks:\n        - name: one\n          prompt: ./g.md\n"
                    .into(),
            ),
            ("g.md", "value={{ group.tag }}\n".into()),
        ]
    }

    fn write_site(fixture: &CliProcessFixture, site: Site, expression: &str) -> PathBuf {
        let mut files = site().into_iter();
        let (name, content) = files.next().expect("a site names its sequence first");
        let flow = write_doc(fixture, name, &content.replace("EXPR", expression));
        for (name, content) in files {
            write_doc(fixture, name, &content.replace("EXPR", expression));
        }
        flow
    }

    fn run_flow(fixture: &CliProcessFixture, flow: &Path) -> Run {
        let mut command = fixture.command_std();
        let edited = fixture.cwd().join("edited.md");
        if edited.exists() {
            command.env("FAKE_FIRST_REWRITE_PATH", fixture.cwd().join("p.md")).env("FAKE_FIRST_REWRITE_FROM", edited);
        }
        let child = command
            .env("FAKE_DIR", fake_dir(fixture))
            .env("FAKE_PLAN", "ok")
            .env(ARGV_RECORDER_FILE, fixture.cwd().join("argv.bin"))
            .args(["sequence", "--goose", "--yolo", flow.to_str().unwrap()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn claudine");
        let pid = child.id();
        let output = child.wait_with_output().expect("wait for claudine");
        Run { code: output.status.code(), stderr: common::strip_ansi(&String::from_utf8_lossy(&output.stderr)), pid }
    }

    /// The site's prompt launches once and shows the expression's value.
    fn assert_delivers(name: &str, site: Site, expression: &str, expect: Expect) {
        let fixture = fixture(name);
        let flow = write_site(&fixture, site, expression);
        let run = run_flow(&fixture, &flow);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 1, "{}", run.stderr);
        let expected = match expect {
            Expect::Wrapper => run.pid.to_string(),
            Expect::Text(text) => text.to_string(),
        };
        let prompt = fs::read_to_string(fake_dir(&fixture).join("launch-1.txt")).unwrap();
        assert!(prompt.contains(&format!("value={expected}")), "prompt {prompt:?}: {}", run.stderr);
        assert_no_partial_capture(&run);
    }

    /// A one-character typo is an unknown member, refused before the launch.
    fn assert_typo_refused(name: &str, site: Site) {
        let fixture = fixture(name);
        let flow = write_site(&fixture, site, "current.claudine_pidd");
        let run = run_flow(&fixture, &flow);
        assert_ne!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(launches(&fixture), 0, "{}", run.stderr);
        assert!(run.stderr.contains("claudine_pidd"), "{}", run.stderr);
    }

    macro_rules! sites {
        ($($site:ident),* $(,)?) => {$(
            mod $site {
                use super::*;

                #[test]
                fn dotted_reads_the_wrapper() {
                    assert_delivers(concat!("pid-dot-", stringify!($site)), super::$site, "current.claudine_pid", Expect::Wrapper);
                }

                #[test]
                fn parenthesized_reads_the_wrapper() {
                    assert_delivers(concat!("pid-paren-", stringify!($site)), super::$site, "(current.claudine_pid)", Expect::Wrapper);
                }

                #[test]
                fn no_child_has_spawned() {
                    assert_delivers(concat!("pid-null-", stringify!($site)), super::$site, "current.agent_pid == null", Expect::Text("true"));
                }

                #[test]
                fn a_typo_is_refused_before_launch() {
                    assert_typo_refused(concat!("pid-typo-", stringify!($site)), super::$site);
                }
            }
        )*};
    }

    sites!(
        prompt_body,
        compose_body,
        agent_prompt_body,
        inline_compose_prompt,
        root_with,
        later_root_with,
        nested_child_with,
        group_leg_with,
        task_file_with,
        group_variables,
    );

    /// A discovered `system-prompt.md` composes before any provider spawns, as
    /// a prompt does: the wrapper, and no child.
    mod system_prompt {
        use super::*;

        fn run_with(name: &str, expression: &str) -> (CliProcessFixture, Run) {
            let fixture = fixture(name);
            write_doc(&fixture, "system-prompt.md", &format!("SYS value={{{{ {expression} }}}}\n"));
            let doc = write_doc(&fixture, "p.md", "Say hello.\n");
            let run = run(&fixture, "compose", &doc, "ok", &[]);
            (fixture, run)
        }

        fn assert_delivers(name: &str, expression: &str, expect: Expect) {
            let (fixture, run) = run_with(name, expression);
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            assert_eq!(launches(&fixture), 1, "{}", run.stderr);
            let expected = match expect {
                Expect::Wrapper => run.pid.to_string(),
                Expect::Text(text) => text.to_string(),
            };
            assert!(run.stderr.contains(&format!("SYS value={expected}")), "{}", run.stderr);
            assert_no_partial_capture(&run);
        }

        #[test]
        fn dotted_reads_the_wrapper() {
            assert_delivers("pid-system-dot", "current.claudine_pid", Expect::Wrapper);
        }

        #[test]
        fn parenthesized_reads_the_wrapper() {
            assert_delivers("pid-system-paren", "(current.claudine_pid)", Expect::Wrapper);
        }

        #[test]
        fn no_child_has_spawned() {
            assert_delivers("pid-system-null", "current.agent_pid == null", Expect::Text("true"));
        }

        #[test]
        fn a_typo_is_refused_before_launch() {
            let (fixture, run) = run_with("pid-system-typo", "current.claudine_pidd");
            assert_ne!(run.code, Some(0), "{}", run.stderr);
            assert_eq!(launches(&fixture), 0, "{}", run.stderr);
            assert!(run.stderr.contains("claudine_pidd"), "{}", run.stderr);
        }
    }

    /// A shell task's `timeout:` reads the PIDs as task values; its command
    /// bytes still read none.
    mod shell_timeout {
        use super::*;

        fn shell_fixture(name: &str) -> CliProcessFixture {
            let fixture = fixture(name);
            fs::copy(
                biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
                fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
            )
            .expect("the recorder fixture binary is built with `test-fixtures`");
            // Only the fixed command: the pid-reading one must stay refused.
            common::write_shell_permissions(fixture.home(), "exact argv-recorder ran\n");
            fixture
        }

        fn timeout_flow(fixture: &CliProcessFixture, condition: &str) -> PathBuf {
            write_doc(
                fixture,
                "flow.yaml",
                &format!(
                    "kind: sequence\nsequence:\n  - name: one\n    shell: \"argv-recorder ran\"\n    timeout: \"{{{{ {condition} ? '5s' : 'never' }}}}\"\n"
                ),
            )
        }

        fn ran(fixture: &CliProcessFixture) -> bool {
            let records = fixture.cwd().join("argv.bin");
            records.exists() && read_argv_records(&records).unwrap().contains(&vec!["ran".to_string()])
        }

        fn assert_runs(name: &str, condition: &str) {
            let fixture = shell_fixture(name);
            let flow = timeout_flow(&fixture, condition);
            let run = run_flow(&fixture, &flow);
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            assert!(ran(&fixture), "{}", run.stderr);
            assert_no_partial_capture(&run);
        }

        #[test]
        fn dotted_reads_the_wrapper() {
            assert_runs("pid-timeout-dot", "current.claudine_pid > 0");
        }

        #[test]
        fn parenthesized_reads_the_wrapper() {
            assert_runs("pid-timeout-paren", "(current.claudine_pid) > 0");
        }

        #[test]
        fn no_child_has_spawned() {
            assert_runs("pid-timeout-null", "current.agent_pid == null");
        }

        #[test]
        fn a_typo_is_refused_before_the_command() {
            let fixture = shell_fixture("pid-timeout-typo");
            let flow = timeout_flow(&fixture, "current.claudine_pidd > 0");
            let run = run_flow(&fixture, &flow);
            assert_ne!(run.code, Some(0), "{}", run.stderr);
            assert!(!ran(&fixture), "{}", run.stderr);
            assert!(run.stderr.contains("claudine_pidd"), "{}", run.stderr);
        }

        /// The value a timeout may read is still refused as command bytes.
        #[test]
        fn the_command_bytes_still_refuse_a_pid_read() {
            let fixture = shell_fixture("pid-timeout-bytes");
            let flow = write_doc(
                &fixture,
                "flow.yaml",
                "kind: sequence\nsequence:\n  - name: one\n    shell: \"argv-recorder {{ current.claudine_pid }}\"\n    timeout: \"{{ current.claudine_pid > 0 ? '5s' : 'never' }}\"\n",
            );
            let run = run_flow(&fixture, &flow);
            assert_ne!(run.code, Some(0), "{}", run.stderr);
            assert!(!fixture.cwd().join("argv.bin").exists(), "{}", run.stderr);
            let squeezed: String = run.stderr.replace(['┃', '│'], " ").split_whitespace().collect();
            assert!(squeezed.contains("references`current`"), "{}", run.stderr);
        }
    }
}
