//! End-to-end coverage for concurrent groups and removed container grammar.
//!
//! Sequence Plus phases 9 and 10 (`claudine/features/2026-07-11-sequence-plus/`).
//!
//! A group is only observable end to end through its members' side effects:
//! which shell commands ran, in which order, whether the ones after a failure
//! ran at all, and whether the sequence continued past the failed group. Every
//! test here drives the real `claudine sequence` invocation path.

use std::fs;
use std::path::Path;
use crate::common;
use common::{CliProcessFixture, strip_ansi, write_executable};

/// Install a fake `goose` that succeeds and echoes a fixed line.
fn fake_goose(fixture: &CliProcessFixture) {
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\nprintf 'agent-said\\n'\nexit 0\n",
    );
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> (String, String, i32) {
    let output = fixture
        .command()
        // The task header glyph (`▶`) falls back to ASCII under a non-UTF-8
        // locale, and the fixture inherits the host's: `LANG=C` on the Linux
        // build host turned every header assertion red there.
        .env("LC_ALL", "C.UTF-8")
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

/// Run with ANSI intact, so bar colors can be compared across the two channels.
///
/// `FORCE_COLOR=1` is what routes claudine through an optimistic color terminal
/// when neither stream is a TTY; without it the palette collapses and a body
/// line cannot be matched to its header by color.
fn run_in_color(fixture: &CliProcessFixture, args: &[&str]) -> (String, String, i32) {
    let output = fixture
        .command()
        .env("FORCE_COLOR", "1")
        // See `run`: pin a UTF-8 locale so the header glyph is not the ASCII
        // fallback on a `LANG=C` host.
        .env("LC_ALL", "C.UTF-8")
        // `NO_COLOR` is absolute for this CLI (`log::colors_disabled`), so
        // `FORCE_COLOR` cannot out-vote an inherited one the way it does in
        // bare `biscuit-terminal` detection. Without this the child renders
        // colorless on a `NO_COLOR` host and every bar compares equal.
        .env_remove("NO_COLOR")
        .env("COLUMNS", "100")
        .args(args)
        .assert()
        .get_output()
        .clone();
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code().unwrap_or(-1),
    )
}

/// The rendered gutter of one framed line: everything through the bar glyph,
/// SGR sequences included. This *is* the attribution token.
fn bar_prefix(line: &str) -> Option<&str> {
    line.find('│').map(|byte| &line[..byte + '│'.len_utf8()])
}

/// Read the trace file group tasks append to, one line per command.
fn trace(workspace: &Path) -> Vec<String> {
    fs::read_to_string(workspace.join("trace.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// Approve each of `commands` by its exact bytes. A command using shell syntax
/// beyond one simple command (`>>`, `;`, a loop) is approved only whole, never
/// by a `prefix` rule, and these carry a newline inside a `printf` argument,
/// which `common::write_shell_permissions` (one rule per line) cannot express.
fn approve_exact(fixture: &CliProcessFixture, commands: &[&str]) {
    let rules: Vec<String> =
        commands.iter().map(|command| serde_json::to_string(&format!("exact {command}")).unwrap()).collect();
    fs::write(
        fixture.home().join(".darkmatter.yaml"),
        format!("permissions:\n  shell-commands: [{}]\n", rules.join(", ")),
    )
    .unwrap();
}

/// Root sequence tasks run in declaration order and report each task by name.
#[test]
fn root_sequence_tasks_run_in_declaration_order() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    approve_exact(&fixture, &["printf 'one\n' >> trace.txt", "printf 'two\n' >> trace.txt"]);
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: first
    shell: "printf 'one\n' >> trace.txt"
  - name: second
    shell: "printf 'two\n' >> trace.txt"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(trace(fixture.cwd()), vec!["one", "two"]);
    assert!(
        stderr.contains("first") && stderr.contains("second"),
        "the step breakdown names every member task; stderr:\n{stderr}"
    );
}

/// A `kind: group` file reached by reference behaves exactly like the same
/// group written inline.
#[test]
fn a_group_file_reference_executes_the_same_bundle() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    approve_exact(&fixture, &["printf 'one\n' >> trace.txt", "printf 'two\n' >> trace.txt"]);
    let bundle = fixture.cwd().join("bundle");
    fs::create_dir(&bundle).unwrap();
    fs::write(
        bundle.join("group.yaml"),
        "kind: group\nname: bundle\ntasks:\n  - name: first\n    shell: \"printf 'one\\n' >> trace.txt\"\n  - name: second\n    shell: \"printf 'two\\n' >> trace.txt\"\n",
    )
    .unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        "kind: sequence\nsequence:\n  - name: alpha\n    group: bundle/group.yaml\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "stderr:\n{stderr}");
    let mut ran = trace(fixture.cwd());
    ran.sort();
    assert_eq!(ran, vec!["one", "two"]);
}

/// A named entry in a `kind: group-catalog` file is a third spelling of the
/// same bundle.
#[test]
fn a_named_catalog_entry_executes_the_same_bundle() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    approve_exact(&fixture, &["printf 'one\n' >> trace.txt", "printf 'two\n' >> trace.txt"]);
    fs::write(
        fixture.cwd().join("catalog.yaml"),
        "kind: group-catalog\ngroups:\n  - name: other\n    tasks:\n      - name: unused\n        shell: \"printf 'wrong\\n' >> trace.txt\"\n  - name: bundle\n    tasks:\n      - name: first\n        shell: \"printf 'one\\n' >> trace.txt\"\n      - name: second\n        shell: \"printf 'two\\n' >> trace.txt\"\n",
    )
    .unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        "kind: sequence\nsequence:\n  - name: alpha\n    group: bundle@catalog.yaml\n",
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "stderr:\n{stderr}");
    let mut ran = trace(fixture.cwd());
    ran.sort();
    assert_eq!(ran, vec!["one", "two"]);
}

/// Removed document continuation flags fail before any task runs.
#[test]
fn document_fail_fast_false_is_refused_before_anything_runs() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
fail_fast: false
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: ok
          shell: "printf 'one\n' >> trace.txt"
        - name: boom
          shell: "printf 'two\n' >> trace.txt; exit 3"
        - name: never
          shell: "printf 'three\n' >> trace.txt"
  - name: beta
    shell: "printf 'later\n' >> trace.txt"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("(lifecycle/removed)") && stderr.contains("`fail_fast` is a key of a `group:` object only"), "{stderr}");
    assert!(trace(fixture.cwd()).is_empty(), "no task may run: {stderr}");
}

/// Even the former default document flag is explicitly refused.
#[test]
fn document_fail_fast_true_is_refused_before_anything_runs() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
fail_fast: true
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: boom
          shell: "printf 'one\n' >> trace.txt; exit 3"
  - name: beta
    shell: "printf 'later\n' >> trace.txt"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("(lifecycle/removed)") && stderr.contains("`fail_fast` is a key of a `group:` object only"), "{stderr}");
    assert!(trace(fixture.cwd()).is_empty(), "no task may run: {stderr}");
}

/// Group variables reach a member task's prompt document, and the scope ends
/// with the group: the next step referencing `group.*` fails rather than
/// reading a stale value.
#[test]
fn group_variables_reach_members_and_do_not_leak_to_the_next_step() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    fs::write(
        fixture.cwd().join("member.md"),
        "---\nstart:\n  info: 'label is {{ fm.label }}'\n---\n\nMember body.\n",
    )
    .unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      variables:
        label: release
      tasks:
        - name: member
          prompt: member.md
          with:
            label: "{{ group.label }}"
  - name: beta
    prompt: member.md
    with:
      label: "{{ group.label }}"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert!(
        stderr.contains("label is release"),
        "the member must read the group scope; stderr:\n{stderr}"
    );
    assert_eq!(
        code, 1,
        "the later step's `group.*` reference must fail; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("1 succeeded") && stderr.contains("1 failed"),
        "stderr:\n{stderr}"
    );
}

/// Root sequence tasks expose the previous committed output to later tasks.
#[test]
fn outputs_chain_through_root_sequence_tasks() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    common::write_shell_permissions(fixture.home(), "prefix printf\n");
    fs::write(
        fixture.cwd().join("member.md"),
        "---\nstart:\n  info: 'prior is {{ fm.prior }}'\n---\n\nMember body.\n",
    )
    .unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: producer
    shell: "printf 'produced\n'"
  - name: consumer
    prompt: member.md
    with:
      prior: "{{ last(seq.outputs) }}"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        stderr.contains("prior is produced"),
        "the second task must read the first task's committed output; stderr:\n{stderr}"
    );
}

/// A parallel group really overlaps its members: each task waits until every
/// sibling has started before any of them can finish. Serial execution cannot
/// satisfy that barrier.
#[test]
fn a_parallel_group_overlaps_its_members() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    approve_exact(
        &fixture,
        &[
            "touch started-one; attempts=0; while [ ! -f started-two ] || [ ! -f started-three ]; do attempts=$((attempts + 1)); [ $attempts -lt 500 ] || exit 90; sleep 0.01; done; printf 'one\n' >> trace.txt",
            "touch started-two; attempts=0; while [ ! -f started-one ] || [ ! -f started-three ]; do attempts=$((attempts + 1)); [ $attempts -lt 500 ] || exit 90; sleep 0.01; done; printf 'two\n' >> trace.txt",
            "touch started-three; attempts=0; while [ ! -f started-one ] || [ ! -f started-two ]; do attempts=$((attempts + 1)); [ $attempts -lt 500 ] || exit 90; sleep 0.01; done; printf 'three\n' >> trace.txt",
        ],
    );
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: slow-one
          shell: "touch started-one; attempts=0; while [ ! -f started-two ] || [ ! -f started-three ]; do attempts=$((attempts + 1)); [ $attempts -lt 500 ] || exit 90; sleep 0.01; done; printf 'one\n' >> trace.txt"
        - name: slow-two
          shell: "touch started-two; attempts=0; while [ ! -f started-one ] || [ ! -f started-three ]; do attempts=$((attempts + 1)); [ $attempts -lt 500 ] || exit 90; sleep 0.01; done; printf 'two\n' >> trace.txt"
        - name: slow-three
          shell: "touch started-three; attempts=0; while [ ! -f started-one ] || [ ! -f started-two ]; do attempts=$((attempts + 1)); [ $attempts -lt 500 ] || exit 90; sleep 0.01; done; printf 'three\n' >> trace.txt"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let mut lines = trace(fixture.cwd());
    lines.sort();
    assert_eq!(lines, vec!["one", "three", "two"], "every member must run");
}

/// `max_parallel` bounds the overlap: every task increments one lock-protected
/// active-task counter, records a violation if it exceeds two, then decrements
/// the counter before exiting.
#[test]
fn max_parallel_bounds_the_overlap() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    common::write_shell_permissions(fixture.home(), "prefix /bin/sh\n");
    fs::write(
        fixture.cwd().join("count-active.sh"),
        r#"set -eu
name="$1"
lock() {
  attempts=0
  until mkdir active.lock 2>/dev/null; do
    attempts=$((attempts + 1))
    [ "$attempts" -lt 500 ] || exit 90
    sleep 0.01
  done
}
lock
active=0
[ ! -f active-count ] || read active < active-count
active=$((active + 1))
printf '%s\n' "$active" > active-count
[ "$active" -le 2 ] || touch cap-exceeded
rmdir active.lock
sleep 0.2
lock
read active < active-count
printf '%s\n' "$((active - 1))" > active-count
rmdir active.lock
printf '%s\n' "$name" >> trace.txt
"#,
    )
    .unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      max_parallel: 2
      tasks:
        - name: a
          shell: "/bin/sh count-active.sh a"
        - name: b
          shell: "/bin/sh count-active.sh b"
        - name: c
          shell: "/bin/sh count-active.sh c"
        - name: d
          shell: "/bin/sh count-active.sh d"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(trace(fixture.cwd()).len(), 4);
    assert!(
        !fixture.cwd().join("cap-exceeded").exists(),
        "max_parallel allowed more than two tasks to overlap",
    );
}

/// A parallel group publishes one dictionary with results keyed by leg name.
#[test]
fn a_parallel_group_commits_one_named_result() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    common::write_shell_permissions(fixture.home(), "prefix printf\n");
    fs::write(
        fixture.cwd().join("reader.md"),
        "---\nstart:\n  info: 'entry is {{ fm.entry }}'\n---\n\nReader body.\n",
    )
    .unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: first
          shell: "printf 'from-first\n'"
        - name: second
          shell: "printf 'from-second\n'"
  - name: beta
    prompt: reader.md
    with:
      entry: "slot0={{ last(seq.outputs).first }} slot1={{ last(seq.outputs).second }}"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        stderr.contains("entry is slot0=from-first slot1=from-second"),
        "the named entry must retain each member's result; stderr:\n{stderr}"
    );
}

/// A failing member lets its siblings settle before the sequence stops.
#[test]
fn a_failed_parallel_member_lets_its_siblings_finish() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    approve_exact(
        &fixture,
        &[
            "printf 'boom\n' >> trace.txt; exit 3",
            "sleep 1 && printf 'survivor\n' >> trace.txt",
            "printf 'later-step\n' >> trace.txt",
        ],
    );
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: boom
          shell: "printf 'boom\n' >> trace.txt; exit 3"
        - name: survivor
          shell: "sleep 1 && printf 'survivor\n' >> trace.txt"
  - name: beta
    shell: "printf 'later-step\n' >> trace.txt"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_ne!(code, 0, "a failed member fails the group; stderr:\n{stderr}");
    let lines = trace(fixture.cwd());
    assert!(
        lines.contains(&"survivor".to_string()),
        "the sibling must run to completion after the failure; trace: {lines:?}",
    );
    assert!(
        !lines.contains(&"later-step".to_string()),
        "an unhandled failed group stops later sequence steps; trace: {lines:?}",
    );
}

/// Retired task setup cannot mutate group state or start shell tasks.
#[test]
fn retired_group_member_setup_is_refused_before_mutation() {
    let fixture = CliProcessFixture::named("sequence-groups");
    let launches = common::launch_recorder::install(&fixture, "goose", "exit 0");
    fs::write(
        fixture.cwd().join("reader.md"),
        "---\nstart:\n  info: 'shared is {{ shared }}'\n---\n\nReader body.\n",
    )
    .unwrap();
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
shared: initial
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: early
          shell: "sleep 1; printf 'e\n'"
          setup:
            - set: {shared: from-early}
        - name: late
          shell: "printf 'l\n'"
          setup:
            - set: {shared: from-late}
  - name: beta
    prompt: reader.md
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", md.to_str().unwrap()],
    );

    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("removed") && stderr.contains("setup") && stderr.contains("as its own task ahead of this one"), "{stderr}");
    assert!(!stderr.contains("shared is from-late"), "{stderr}");
    assert!(common::launch_recorder::launches(&launches).is_empty(), "a removed setup launched a provider");
}

/// Concurrent members must be attributable without color: each announces itself
/// by name and closes with its own outcome and duration on stderr, and its body
/// output lands framed on stdout in between.
#[test]
fn parallel_group_members_are_attributed_across_both_channels() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    common::write_shell_permissions(fixture.home(), "prefix printf\n");
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: fetch-data
          shell: "printf 'fetched\n'"
        - name: render-page
          shell: "printf 'rendered\n'"
"#,
    )
    .unwrap();

    let (stdout, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", "seq.yaml"],
    );

    assert_eq!(code, 0, "stderr: {stderr}");
    for name in ["fetch-data", "render-page"] {
        assert!(
            stderr.contains(&format!("▶ {name}")),
            "no header for `{name}` in stderr: {stderr}"
        );
        assert!(
            stderr.lines().any(|l| l.contains(name) && l.contains("succeeded")),
            "no success footer for `{name}` in stderr: {stderr}"
        );
    }
    // Status framing is stderr's job; stdout stays task/provider data only.
    assert!(
        !stdout.contains("▶ fetch-data"),
        "a header leaked onto stdout: {stdout}"
    );

    // The body is the point: each task's actual output must reach stdout inside
    // the same bar geometry its header and footer used, not fall outside the
    // framing (spec → *Reporting Concurrency*).
    for payload in ["fetched", "rendered"] {
        let framed = stdout
            .lines()
            .find(|line| line.contains(payload))
            .unwrap_or_else(|| panic!("`{payload}` never reached stdout: {stdout}"));
        assert!(
            framed.starts_with("│ ") || framed.starts_with("  "),
            "body line `{framed}` is outside the task framing"
        );
        assert!(
            !stderr.contains(payload),
            "task data leaked onto stderr: {stderr}"
        );
    }
}

/// A body line's bar must be the *same* bar its own header carried.
///
/// This is the assertion that makes interleaved concurrent output readable: the
/// header names the task and the body carries only the color, so if the two do
/// not agree the attribution is a lie. Colors are compared across the two
/// channels because that is exactly how a reader resolves them on a terminal.
#[test]
fn parallel_body_lines_carry_their_own_tasks_bar_color() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    common::write_shell_permissions(fixture.home(), "prefix printf\n");
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: fetch-data
          shell: "printf 'fetched\n'"
        - name: render-page
          shell: "printf 'rendered\n'"
"#,
    )
    .unwrap();

    let (stdout, stderr, code) = run_in_color(
        &fixture,
        &["sequence", "--goose", "--yolo", "seq.yaml"],
    );
    assert_eq!(code, 0, "stderr:\n{stderr}");

    let mut bars = Vec::new();
    for (name, payload) in [("fetch-data", "fetched"), ("render-page", "rendered")] {
        let header = stderr
            .lines()
            .find(|line| strip_ansi(line).contains(&format!("▶ {name}")))
            .unwrap_or_else(|| panic!("no header for `{name}`:\n{stderr}"));
        let body = stdout
            .lines()
            .find(|line| line.contains(payload))
            .unwrap_or_else(|| panic!("`{payload}` never reached stdout:\n{stdout}"));

        let header_bar = bar_prefix(header)
            .unwrap_or_else(|| panic!("header for `{name}` drew no bar: {header:?}"));
        let body_bar =
            bar_prefix(body).unwrap_or_else(|| panic!("body for `{name}` drew no bar: {body:?}"));
        assert_eq!(
            header_bar, body_bar,
            "`{name}`'s body line is attributed to a different task than its header"
        );
        bars.push(body_bar.to_string());
    }

    assert_ne!(
        bars[0], bars[1],
        "two concurrent tasks drew the same bar, so their body lines are indistinguishable"
    );
}

/// Changing the concurrency cap preserves the task header geometry.
#[test]
fn bounded_group_frames_share_one_left_edge() {
    let column_of_header = |max_parallel: usize| -> usize {
        let fixture = CliProcessFixture::named("sequence-groups");
        fake_goose(&fixture);
        common::write_shell_permissions(fixture.home(), "prefix printf\n");
        let md = fixture.cwd().join("seq.yaml");
        fs::write(
            &md,
            format!(
                r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      max_parallel: {max_parallel}
      tasks:
        - name: only-task
          shell: "printf 'x\n'"
"#
            ),
        )
        .unwrap();
        let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", "seq.yaml"],
    );
        assert_eq!(code, 0, "stderr: {stderr}");
        let line = stderr
            .lines()
            .find(|line| line.contains("▶ only-task"))
            .unwrap_or_else(|| panic!("no header line in {stderr}"));
        let byte = line.find('▶').unwrap();
        line[..byte].chars().count()
    };

    assert_eq!(
        column_of_header(1),
        column_of_header(2),
        "concurrency caps shift the task header column"
    );
}

/// `--silent` suppresses the framing without changing what runs.
#[test]
fn a_silent_group_run_emits_no_task_frames() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    approve_exact(&fixture, &["printf 'one\n' >> trace.txt", "printf 'two\n' >> trace.txt"]);
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: first
          shell: "printf 'one\n' >> trace.txt"
        - name: second
          shell: "printf 'two\n' >> trace.txt"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", "seq.yaml", "--silent"],
    );

    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(!stderr.contains("▶ first"), "frames survived --silent: {stderr}");
    let mut ran = trace(fixture.cwd());
    ran.sort();
    assert_eq!(ran, vec!["one", "two"], "silencing changed what ran");
}

/// `--perf` attributes a group's wall-clock to its member tasks by name.
#[test]
fn perf_reports_the_group_task_hierarchy() {
    let fixture = CliProcessFixture::named("sequence-groups");
    fake_goose(&fixture);
    common::write_shell_permissions(fixture.home(), "prefix printf\n");
    let md = fixture.cwd().join("seq.yaml");
    fs::write(
        &md,
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: fetch-data
          shell: "printf 'fetched\n'"
        - name: render-page
          shell: "printf 'rendered\n'"
"#,
    )
    .unwrap();

    let (_, stderr, code) = run(
        &fixture,
        &["sequence", "--goose", "--yolo", "seq.yaml", "--perf"],
    );

    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stderr.contains("group"), "no group node in perf tree: {stderr}");
    for name in ["fetch-data", "render-page"] {
        assert!(
            stderr.contains(name),
            "`{name}` missing from the perf tree: {stderr}"
        );
    }
}

/// A prompt task's provider output must land on the channel the command
/// contract puts it on, and stay attributed on both.
///
/// The pane test
/// (`level2_sequence_task_stream_capture::level2_parallel_prompt_streams_keep_task_attribution_in_tmux`)
/// proves both channels still carry the task's bar once merged; it structurally
/// cannot say *which* channel a line came from. This does, with two real pipes:
/// assistant text is data (stdout), reasoning and tool status are status
/// (stderr), and each carries its task's textual label under `NO_COLOR`.
#[test]
fn parallel_prompt_task_splits_data_and_status_across_channels() {
    let fixture = CliProcessFixture::named("sequence-groups");
    // `claude`, not `goose`: only a provider with a `stream_protocol` reaches
    // the semantic spawn where the task decorator is installed.
    write_executable(
        &fixture.bin_dir().join("claude"),
        &format!(
            r#"#!/bin/sh
{find_doc}printf '%s\n' '{{"type":"system","subtype":"init","session_id":"stub-1","model":"stub-model"}}'
printf '%s\n' '{{"type":"content_block_delta","delta":{{"type":"thinking_delta","thinking":"weighing-options"}}}}'
printf '%s\n' '{{"type":"assistant","message":{{"content":[{{"type":"text","text":"body-payload"}}]}}}}'
printf '%s\n' '{{"type":"tool_use","name":"Bash","input":{{"command":"stub-tool-call"}}}}'
CLAUDINE_ADD=''
CLAUDINE_BODY='Agent-written body.
'
{rewrite}printf '%s\n' '{{"type":"result","subtype":"success","is_error":false,"result":"done"}}'
exit 0
"#,
            find_doc = common::INLINE_DOC_FROM_PROMPT,
            rewrite = common::INLINE_BODY_REWRITE,
        ),
    );

    fs::write(fixture.cwd().join("one.md"), "---\nprompt: hi\n---\n\nOne.\n").unwrap();
    fs::write(fixture.cwd().join("two.md"), "---\nprompt: hi\n---\n\nTwo.\n").unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: task-one
          prompt: one.md
        - name: task-two
          prompt: two.md
"#,
    )
    .unwrap();

    let output = fixture
        .command()
        .args(["sequence", "--claude", "--yolo", "seq.yaml"])
        .assert()
        .get_output()
        .clone();
    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");

    // Assistant text is data: stdout only, once per member.
    assert_eq!(
        stdout.matches("body-payload").count(),
        2,
        "each member's assistant text must reach stdout exactly once: {stdout}"
    );
    assert!(
        !stderr.contains("body-payload"),
        "assistant text leaked onto the status channel: {stderr}"
    );

    // Reasoning and tool status are status: stderr only.
    for marker in ["weighing-options", "stub-tool-call"] {
        assert_eq!(
            stderr.matches(marker).count(),
            2,
            "`{marker}` must reach stderr once per member: {stderr}"
        );
        assert!(
            !stdout.contains(marker),
            "`{marker}` leaked onto the data channel: {stdout}"
        );
    }

    // Attribution without color: every member names itself on the status
    // channel, so a reader can still tell the two interleaved streams apart.
    for task in ["task-one", "task-two"] {
        assert!(
            stderr
                .lines()
                .any(|line| line.contains(task) && line.contains("succeeded")),
            "`{task}` has no named outcome footer: {stderr}"
        );
    }
}

/// Concurrency must not merge two members' provider sessions into one JSONL
/// record stream. Each member's run keeps its own session identity.
#[test]
fn parallel_group_members_keep_separate_provider_sessions() {
    let fixture = CliProcessFixture::named("sequence-groups");
    // Each launch records the session id it was handed, then waits for its
    // sibling. Reaching the barrier requires both production task preparations
    // to remain live at once; serial scheduling cannot satisfy it.
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\nprintf '%s\\n' \"${CLAUDINE_SESSION_ID:-none}\" >> \"$CLAUDINE_TEST_SESSIONS\"\nattempts=0\nwhile [ \"$(wc -l < \"$CLAUDINE_TEST_SESSIONS\")\" -lt 2 ]; do attempts=$((attempts + 1)); [ $attempts -lt 500 ] || exit 90; sleep 0.01; done\nprintf 'agent-said\\n'\nexit 0\n",
    );
    let sessions = fixture.cwd().join("sessions.txt");
    fs::write(&sessions, "").unwrap();

    fs::write(
        fixture.cwd().join("one.md"),
        "---\nstart:\n  stderr: '{{ ctx.os }}'\n---\n\nOne {{ ctx.os }}.\n",
    )
    .unwrap();
    fs::write(
        fixture.cwd().join("two.md"),
        "---\nstart:\n  stderr: '{{ ctx.os }}'\n---\n\nTwo {{ ctx.os }}.\n",
    )
    .unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        r#"kind: sequence
sequence:
  - name: alpha
    group:
      name: bundle
      tasks:
        - name: first
          prompt: one.md
        - name: second
          prompt: two.md
"#,
    )
    .unwrap();

    let output = fixture
        .command()
        .env("CLAUDINE_TEST_SESSIONS", &sessions)
        .args(["sequence", "--goose", "--yolo", "seq.yaml", "--perf"])
        .assert()
        .get_output()
        .clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    let recorded: Vec<String> = fs::read_to_string(&sessions)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(recorded.len(), 2, "expected one launch per member: {recorded:?}");
    let distinct: std::collections::HashSet<&String> = recorded.iter().collect();
    assert_eq!(
        distinct.len(),
        2,
        "two concurrent members shared one session id: {recorded:?}"
    );

    let compact_stderr = stderr
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("- ", "-")
        .replace("▌ ", "");
    let exact_member_epoch =
        "captures 1 (extensions 0), fallbacks 0, consumers [body, effective-frontmatter, lifecycle, preflight]";
    assert!(
        compact_stderr.matches(exact_member_epoch).count() >= 2,
        "both overlapping prompt tasks must retain uncontaminated exact epoch maps: {stderr}"
    );
}

/// Parallel members run a prompt task's whole compose pipeline in-process, so
/// each member thread must reserve the main thread's 8 MiB rather than depend
/// on Rust's spawn default.
///
/// `RUST_MIN_STACK` lowers the default for every thread that does not ask for
/// a size. At 384 KiB a debug-build member proxying into a looping document
/// overflows (it needs 512–768 KiB); an explicitly sized member is unaffected.
#[test]
fn parallel_members_do_not_depend_on_the_default_thread_stack() {
    let fixture = CliProcessFixture::named("seq-group-member-stack");
    fake_goose(&fixture);

    fs::create_dir_all(fixture.cwd().join("prompts")).unwrap();
    fs::write(
        fixture.cwd().join("prompts/router.md"),
        "---\ninitialize:\n  - {proxy: './loop-target.md'}\n---\nRouter.\n",
    )
    .unwrap();
    fs::write(
        fixture.cwd().join("prompts/loop-target.md"),
        "---\nphase: 1\nloop:\n  until: 'phase > 2'\n  action: 'increment(phase)'\n  max: 5\n---\nLOOP {{ phase }}\n",
    )
    .unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        r#"kind: sequence
sequence:
  - name: fanout
    group:
      name: bundle
      tasks:
        - name: one
          prompt: prompts/router.md
        - name: two
          prompt: prompts/router.md
"#,
    )
    .unwrap();

    let output = fixture
        .command()
        .env("RUST_MIN_STACK", (384 * 1024).to_string())
        .args(["sequence", "--goose", "--yolo", "seq.yaml"])
        .output()
        .unwrap();

    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "stderr:\n{stderr}");
    assert!(!stderr.contains("overflowed its stack"), "stderr:\n{stderr}");
}
