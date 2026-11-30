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
        "flow.md",
        &format!(
            "---\n\
start:\n  - append_line: [events.log, {}]\n\
finalize:\n  - append_line: [events.log, {}]\n\
sequence:\n  - name: one\n    prompt: ./one.md\n  - name: two\n    prompt: ./two.md\n\
---\n",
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
        "flow.md",
        "---\nsequence:\n  - name: legs\n    group:\n      name: legs\n      tasks:\n        - name: a\n          prompt: ./leg.md\n        - name: b\n          prompt: ./leg.md\n---\n",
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
