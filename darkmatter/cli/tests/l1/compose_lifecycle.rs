//! `md compose` as Darkmatter's core-only lifecycle host, through the binary.
//!
//! Each document marks its events with `info` lines naming the event, so the
//! order of those lines on stderr is the order the events ran. The engine's
//! routing (every outcome, cancellation at each step, late replies) is
//! covered in-process by `darkmatter::lifecycle::md_host::tests`; these tests
//! prove the invocation path: parsing, the terminal channels, the shell
//! approval, composition, the document write, and exit statuses.

use crate::common;

use common::CliProcessFixture;
use std::path::Path;

/// The run's event markers, in the order they reached stderr.
fn events(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        // An excerpt quotes the authored `info: "event:…"` line; that is the
        // document's text, not an event that ran.
        .filter(|line| !line.contains("info: \"event:"))
        .filter_map(|line| line.split("event:").nth(1))
        .map(|rest| rest.split_whitespace().next().unwrap_or_default())
        .collect()
}

struct Ran {
    status: Option<i32>,
    stdout: String,
    stderr: String,
}

fn compose(fixture: &CliProcessFixture, document: &Path, extra: &[&str]) -> Ran {
    let output = fixture
        .command_builder()
        .host_path()
        .build()
        .arg("compose")
        .arg(document)
        .args(extra)
        .output()
        .expect("md runs");
    Ran {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// A stack for each of `md`'s events that only announces itself.
const EVERY_EVENT: &str = "\
initialize:
  - info: \"event:initialize\"
composed:
  - info: \"event:composed\"
failed:
  - info: \"event:failed {{ err.detail.reason }}\"
cancelled:
  - info: \"event:cancelled\"
finalize:
  - info: \"event:finalize\"
";

#[test]
fn a_successful_run_fires_initialize_composed_then_finalize() {
    let fixture = CliProcessFixture::named("lifecycle-success");
    let doc = fixture.write_file("cwd/doc.md", &format!("---\ntitle: Report\n{EVERY_EVENT}---\n# {{{{ title }}}}\n"));
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["initialize", "composed", "finalize"]);
    assert!(ran.stdout.contains("# Report"), "{}", ran.stdout);
}

#[test]
fn a_shell_audit_denial_runs_failed_then_finalize() {
    // A lifecycle-only command still needs approval, and a non-interactive
    // run with nothing whitelisted refuses it before any shell runs.
    let fixture = CliProcessFixture::named("lifecycle-denial");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ninitialize:\n  - info: \"event:initialize\"\ncomposed:\n  - shell: \"echo lifecycle-only\"\n\
         failed:\n  - info: \"event:failed\"\nfinalize:\n  - info: \"event:finalize\"\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["initialize", "failed", "finalize"], "{}", ran.stderr);
    assert!(ran.stderr.contains("The shell command `echo lifecycle-only` needs approval"), "{}", ran.stderr);
    assert!(!ran.stdout.contains("lifecycle-only"), "the refused command never ran");
    assert!(!ran.stdout.contains("body"), "no document is written");
}

#[test]
fn a_missing_include_runs_failed_then_finalize() {
    let fixture = CliProcessFixture::named("lifecycle-missing-include");
    let doc = fixture.write_file("cwd/doc.md", &format!("---\n{EVERY_EVENT}---\n::file ./missing.md\n"));
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["initialize", "failed", "finalize"], "{}", ran.stderr);
    assert!(ran.stderr.contains("missing.md"), "{}", ran.stderr);
}

#[test]
fn skip_writes_no_document_runs_no_finalize_and_exits_zero() {
    let fixture = CliProcessFixture::named("lifecycle-skip");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ninitialize:\n  - info: \"event:initialize\"\n  - skip\nfinalize:\n  - info: \"event:finalize\"\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["initialize"]);
    assert!(ran.stdout.trim().is_empty(), "{}", ran.stdout);
}

#[test]
fn stdout_holds_only_the_document_and_every_verb_uses_stderr_in_run_order() {
    let fixture = CliProcessFixture::named("lifecycle-stdout-order");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - stdout: \"before-document\"\n  - warn: \"warn-line\"\n  - message: \"message-line\"\n\
         finalize:\n  - stdout: \"after-document\"\n  - success: \"success-line\"\n  - stderr: \"stderr-line\"\n---\n\
         the-document\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(ran.stdout, "the-document\n");
    let mut remaining = ran.stderr.as_str();
    for line in ["before-document", "warn-line", "message-line", "after-document", "success-line", "stderr-line"] {
        let found = remaining.find(line).unwrap_or_else(|| panic!("{line} on stderr, in run order: {}", ran.stderr));
        remaining = &remaining[found + line.len()..];
    }
}

#[test]
fn a_piped_stdout_action_is_plain_prose_on_stderr() {
    let fixture = CliProcessFixture::named("lifecycle-stdout-piped");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - stdout: \"hello **bold** <!-- note -->\"\n---\nthe-document\n",
    );
    // A capable, colored terminal environment: only the pipe turns styling off.
    let output = fixture
        .command_builder()
        .host_path()
        .rendering_input_removed("NO_COLOR")
        .rendering_input("FORCE_COLOR", "1")
        .rendering_input("TERM", "xterm-256color")
        .build()
        .arg("compose")
        .arg(&doc)
        .output()
        .expect("md runs");
    let (stdout, stderr) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(stdout, "the-document\n");
    assert!(!stderr.contains('\u{1b}'), "no escape sequence on a pipe: {stderr:?}");
    let lines: Vec<&str> = stderr.lines().map(str::trim_end).filter(|line| !line.is_empty()).collect();
    assert_eq!(lines, ["hello bold"], "{stderr:?}");
}

/// `document` names one action `md` does not run, between two that it does.
fn assert_skipped_once(name: &str, action: &str, verb: &str) {
    let fixture = CliProcessFixture::named(name);
    let doc = fixture.write_file(
        "cwd/doc.md",
        &format!("---\ncomposed:\n  - info: \"event:composed\"\n  - {action}\n  - info: \"after-skipped\"\n---\nbody\n"),
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "the exit is unaffected: {}", ran.stderr);
    let warning = format!("does not run {verb}; skipped it in composed");
    assert_eq!(common::unwrapped(&ran.stderr).replace('`', "").matches(&warning).count(), 1, "{}", ran.stderr);
    assert!(ran.stderr.contains("after-skipped"), "the rest of the stack runs: {}", ran.stderr);
    assert!(ran.stdout.contains("body"));
}

#[test]
fn say_is_skipped_with_one_warning_naming_it_and_the_event() {
    assert_skipped_once("lifecycle-say", "say: \"hello\"", "say");
}

#[test]
fn retry_is_skipped_with_one_warning_naming_it_and_the_event() {
    assert_skipped_once("lifecycle-retry", "retry: 3", "retry");
}

#[test]
fn an_unknown_verb_is_skipped_with_one_warning_naming_it_and_the_event() {
    assert_skipped_once("lifecycle-unknown", "frobnicate: { any: shape }", "frobnicate");
}

#[test]
fn an_unselected_branch_warns_nothing() {
    let fixture = CliProcessFixture::named("lifecycle-unselected");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - when: \"false\"\n    then:\n      - say: \"never\"\n    else:\n      - info: \"else-ran\"\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert!(ran.stderr.contains("else-ran"));
    assert!(!ran.stderr.contains("does not run"), "{}", ran.stderr);
}

#[test]
fn ignored_actions_warn_per_reached_occurrence_without_checking_their_calls() {
    let fixture = CliProcessFixture::named("lifecycle-ignored-occurrences");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - say: \"{{ length(42) }}\"\n  - when: \"false\"\n\
         \x20   then:\n      - say: \"{{ length(42) }}\"\n\
         \x20 - say: \"{{ length(42) }}\"\nfinalize:\n  - say: \"{{ length(42) }}\"\n---\nbody\n",
    );

    let ran = compose(&fixture, &doc, &[]);

    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(ran.stdout.trim(), "body");
    let stderr = common::unwrapped(&ran.stderr).replace('`', "");
    assert_eq!(stderr.matches("does not run say; skipped it in composed").count(), 2, "{stderr}");
    assert_eq!(stderr.matches("does not run say; skipped it in finalize").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("does not run say").count(), 3, "{stderr}");
}

#[test]
fn host_only_keys_are_plain_frontmatter() {
    let fixture = CliProcessFixture::named("lifecycle-host-only-keys");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\nstart: start-value\nsuccess: success-value\nfinalize:\n  - info: \"event:finalize\"\n---\n\
         {{ start }} {{ success }}\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert!(ran.stdout.contains("start-value success-value"), "{}", ran.stdout);
    assert_eq!(events(&ran.stderr), ["finalize"]);
}

#[test]
fn report_only_shell_mode_lists_lifecycle_commands_and_runs_nothing() {
    let fixture = CliProcessFixture::named("lifecycle-report-only");
    let marker = fixture.cwd().join("ran-marker");
    let doc = fixture.write_file(
        "cwd/doc.md",
        &format!("---\n{EVERY_EVENT}  - shell: \"touch ran-marker\"\n---\nbody\n"),
    );
    let ran = compose(&fixture, &doc, &["--shell"]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert!(ran.stdout.contains("touch ran-marker"), "{}", ran.stdout);
    assert!(events(&ran.stderr).is_empty(), "no stack fires: {}", ran.stderr);
    assert!(!marker.exists());
}

#[test]
fn a_composed_error_runs_finalize_without_failed_and_exits_nonzero() {
    let fixture = CliProcessFixture::named("lifecycle-composed-error");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - info: \"event:composed\"\n  - error: \"refused-here\"\nfailed:\n  - info: \"event:failed\"\n\
         finalize:\n  - info: \"event:finalize {{ err.detail.reason }}\"\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["composed", "finalize"], "{}", ran.stderr);
    assert!(ran.stderr.contains("refused-here"));
    assert!(!ran.stdout.contains("body"), "{}", ran.stdout);
}

#[test]
fn a_long_composed_error_reaches_the_diagnostic_and_err_authored_message_whole() {
    let fixture = CliProcessFixture::named("lifecycle-long-composed-error");
    let text = format!("{}TAIL-MARKER", "long reason ".repeat(49));
    assert!(text.chars().count() > 590, "the error must exceed the old 240-character limit");
    let doc = fixture.write_file(
        "cwd/doc.md",
        &format!(
            "---\ncomposed:\n  - error: \"{text}\"\nfinalize:\n  - info: \"event:finalize {{{{ err.detail.authored_message }}}}\"\n---\nbody\n"
        ),
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["finalize"], "{}", ran.stderr);

    let finalize = ran
        .stderr
        .lines()
        .find(|line| line.contains("event:finalize"))
        .expect("finalize ran");
    assert!(finalize.contains(&text), "err.detail.authored_message was shortened: {finalize}");
    assert!(!finalize.contains('…'), "{finalize}");
    assert!(
        ran.stderr
            .lines()
            .any(|line| !line.contains("event:finalize") && line.contains("TAIL-MARKER")),
        "the terminal diagnostic lost the tail: {}",
        ran.stderr
    );
}

#[test]
fn a_bare_error_in_composed_names_the_md_event() {
    let fixture = CliProcessFixture::named("lifecycle-bare-error");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - error\nfinalize:\n  - info: \"event:finalize {{ err.detail.reason }}\"\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(ran.stderr.contains("event:finalize authored_error"), "{}", ran.stderr);
    assert!(ran.stderr.contains("composed event raised"), "{}", ran.stderr);
    assert!(!ran.stderr.contains("start event"), "{}", ran.stderr);
}

#[test]
fn a_shell_reached_before_preflight_is_refused_naming_the_md_event_where_shells_unlock() {
    let fixture = CliProcessFixture::named("lifecycle-locked-shell");
    fixture.shell_permissions(&["exact touch locked-marker"]);
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\nfailed:\n  - info: \"event:failed\"\n  - shell: \"touch locked-marker\"\n\
         finalize:\n  - info: \"event:finalize {{ err.message }}\"\n---\n::file ./missing.md\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_ne!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["failed", "finalize"], "{}", ran.stderr);
    assert!(
        ran.stderr.contains("(lifecycle/not-allowed)") && ran.stderr.contains("Move the command to `composed` or a later event"),
        "{}",
        ran.stderr
    );
    assert!(!ran.stderr.contains("`start`"), "{}", ran.stderr);
    assert!(!fixture.cwd().join("locked-marker").exists(), "the locked shell never ran");
}

#[test]
fn stop_ends_only_its_stack_and_keeps_the_document_and_finalize() {
    let fixture = CliProcessFixture::named("lifecycle-stop");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - info: \"event:composed\"\n  - stop\nfinalize:\n  - info: \"event:finalize\"\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["composed", "finalize"]);
    assert!(ran.stdout.contains("body"));
}

#[test]
fn initialize_can_create_the_file_the_body_includes() {
    let fixture = CliProcessFixture::named("lifecycle-initialize-include");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ninitialize:\n  - ensure_file: [\"part.md\", \"created-by-initialize\"]\n---\n::file ./part.md\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert!(ran.stdout.contains("created-by-initialize"), "{}", ran.stdout);
}

#[test]
fn an_initialize_set_reaches_the_composition() {
    let fixture = CliProcessFixture::named("lifecycle-initialize-set");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\nstamp: authored\ninitialize:\n  - set: { stamp: \"from-initialize\" }\n---\nstamp={{ stamp }}\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert!(ran.stdout.contains("stamp=from-initialize"), "{}", ran.stdout);
}

/// The document fails to parse its lifecycle, so nothing in it ran: neither
/// the `ensure_file` in `initialize` nor any event.
fn assert_refused_before_any_effect(name: &str, stack: &str, expected: &str) {
    let fixture = CliProcessFixture::named(name);
    let marker = fixture.cwd().join("marker.md");
    let doc = fixture.write_file(
        "cwd/doc.md",
        &format!("---\ninitialize:\n  - ensure_file: [\"marker.md\", \"x\"]\n  - info: \"event:initialize\"\n{stack}---\nbody\n"),
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(common::unwrapped(&ran.stderr).contains(expected), "{}", ran.stderr);
    // The refusal's entry may quote an authored `info` line as source; only
    // a line outside the entry is an event that ran.
    let outside_entry: String = ran.stderr.lines().filter(|line| !line.starts_with(['┃', '■'])).map(|line| format!("{line}\n")).collect();
    assert!(events(&outside_entry).is_empty(), "{}", ran.stderr);
    assert!(!marker.exists(), "no effect ran");
    assert!(!ran.stdout.contains("body"));
}

#[test]
fn a_malformed_provided_action_fails_before_any_effect() {
    assert_refused_before_any_effect(
        "lifecycle-malformed",
        "composed:\n  - info: { bogus: x }\n",
        "The `info` action is missing a required parameter.",
    );
}

#[test]
fn shell_in_initialize_fails_before_any_effect() {
    assert_refused_before_any_effect("lifecycle-initialize-shell", "  - shell: \"echo no\"\n", "initialize");
}

#[test]
fn skip_in_composed_fails_before_any_effect() {
    assert_refused_before_any_effect("lifecycle-composed-skip", "composed:\n  - skip\n", "skip");
}

#[test]
fn malformed_lifecycle_yaml_shape_fails_before_any_effect() {
    assert_refused_before_any_effect(
        "lifecycle-malformed-when",
        "composed:\n  - then: [{ info: x }]\n",
        "`then` is written on an item that has no `when`.",
    );
}

#[test]
fn an_ignored_actions_operand_and_payload_cause_no_effect() {
    let fixture = CliProcessFixture::named("lifecycle-inert");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - say: \"$(touch say-marker)\"\n  - notify: { title: \"{{ missing.deep }}\", payload: { shell: \"touch notify-marker\" } }\n\
         \x20 - info: \"after-ignored\"\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert!(ran.stderr.contains("after-ignored"));
    assert!(!ran.stderr.contains("needs approval"), "an ignored payload is never audited: {}", ran.stderr);
    assert!(!fixture.cwd().join("say-marker").exists());
    assert!(!fixture.cwd().join("notify-marker").exists());
}

#[test]
fn an_approved_lifecycle_shell_runs_once_shells_unlock_at_composed() {
    let fixture = CliProcessFixture::named("lifecycle-approved-shell");
    fixture.shell_permissions(&["exact echo lifecycle-said"]);
    let doc = fixture.write_file("cwd/doc.md", "---\ncomposed:\n  - shell: \"echo lifecycle-said\"\n---\nthe-body\n");
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(ran.stdout, "the-body\n", "a lifecycle command's output never reaches stdout");
    assert_eq!(ran.stderr.matches("lifecycle-said").count(), 1, "{}", ran.stderr);
}

#[test]
fn a_childs_lifecycle_keys_never_fire() {
    let fixture = CliProcessFixture::named("lifecycle-child");
    fixture.write_file(
        "cwd/child.md",
        "---\ninitialize:\n  - info: \"event:child-initialize\"\ncomposed:\n  - info: \"event:child-composed\"\n---\nchild-body\n",
    );
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - info: \"event:composed\"\n---\n::file ./child.md\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["composed"], "{}", ran.stderr);
    assert!(ran.stdout.contains("child-body"));
}

#[test]
fn an_unreadable_root_fails_before_any_effect() {
    let fixture = CliProcessFixture::named("lifecycle-unreadable");
    let doc = fixture.cwd().join("doc.md");
    std::fs::write(&doc, b"---\nfinalize:\n  - info: \"event:finalize\"\n---\n\xff\xfe not utf-8\n").unwrap();
    let ran = compose(&fixture, &doc, &[]);
    assert_ne!(ran.status, Some(0), "{}", ran.stderr);
    assert!(events(&ran.stderr).is_empty(), "{}", ran.stderr);
}

#[test]
fn an_error_in_failed_replaces_the_error_without_running_failed_again() {
    let fixture = CliProcessFixture::named("lifecycle-cleanup-error");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\nfailed:\n  - info: \"event:failed\"\n  - error: \"cleanup-broke\"\nfinalize:\n  - info: \"event:finalize {{ err.detail.reason }}\"\n\
         ---\n::file ./missing.md\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["failed", "finalize"], "{}", ran.stderr);
}

#[test]
fn a_closed_stdout_runs_finalize_and_exits_nonzero_without_failed() {
    let fixture = CliProcessFixture::named("lifecycle-closed-stdout");
    let doc = fixture.write_file(
        "cwd/doc.md",
        &format!("---\n{EVERY_EVENT}---\n{}\n", "document line\n".repeat(64)),
    );
    let mut child = fixture
        .command_builder()
        .build_std()
        .arg("compose")
        .arg(&doc)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("md starts");
    drop(child.stdout.take());
    let output = child.wait_with_output().expect("md ends");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(events(&stderr), ["initialize", "composed", "finalize"], "{stderr}");
    let shown = crate::common::unwrapped(&stderr);
    assert!(shown.contains("(lifecycle/failed)"), "{shown}");
    assert!(shown.contains("The composed document could not be written to standard output. The operating system reported:"), "{shown}");
    assert!(!shown.contains("failed to write the composed document"), "the native message is not shown: {shown}");
}

/// The one real-signal test: Ctrl-C reaches `md`'s handler while `composed`
/// runs a command, so the rest of `composed` and the document are dropped,
/// and `cancelled` then `finalize` run before the interrupted exit. Every
/// other cancellation path is covered in-process with a fake interrupt.
/// Unix only: it delivers `SIGINT` to a process group with `kill(2)`.
#[cfg(unix)]
#[test]
fn ctrl_c_runs_cancelled_then_finalize_and_exits_130() {
    use std::io::{BufRead, BufReader, Read};
    use std::os::unix::process::CommandExt as _;

    let fixture = CliProcessFixture::named("lifecycle-ctrl-c");
    // The command announces itself only once it is the running program, so
    // the interrupt cannot land before it starts. The marker is a builtin
    // redirection, never `touch`: the file exists before `touch` exits, and a
    // shell interrupted while waiting on a child that then exits 0 assumes the
    // child handled it and runs on into the full `sleep`.
    let started = fixture.cwd().join("started");
    common::write_executable(
        &fixture.bin_dir().join("slow-step"),
        &format!("#!/bin/sh\n: > '{}'\nexec sleep 5\n", started.display()),
    );
    fixture.shell_permissions(&["exact slow-step"]);
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\ncomposed:\n  - info: \"event:composed\"\n  - shell: \"slow-step\"\n  - info: \"event:after-shell\"\n\
         cancelled:\n  - info: \"event:cancelled\"\nfinalize:\n  - info: \"event:finalize\"\n---\nbody\n",
    );
    let mut child = fixture
        .command_builder()
        .host_path()
        .build_std()
        .arg("compose")
        .arg(&doc)
        // Its own process group, so the interrupt reaches `md` and its
        // command together, as a terminal's Ctrl-C does.
        .process_group(0)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("md starts");
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let mut seen = String::new();
    while !seen.contains("event:composed") {
        let mut line = String::new();
        assert_ne!(stderr.read_line(&mut line).unwrap(), 0, "md ended before composed: {seen}");
        seen.push_str(&line);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
    while !started.exists() {
        assert!(std::time::Instant::now() < deadline, "the command never started: {seen}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // SAFETY: `kill` of the child's own process group with SIGINT has no
    // memory effects.
    unsafe {
        libc::kill(-(child.id() as libc::pid_t), libc::SIGINT);
    }
    stderr.read_to_string(&mut seen).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130), "{seen}");
    assert_eq!(events(&seen), ["composed", "cancelled", "finalize"], "{seen}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("body"));
}

/// A lifecycle call the design-time check proves wrong is rejected before any
/// event runs, with the verdict the same call gets in the body, and the
/// document is not written.
#[test]
fn a_provably_wrong_lifecycle_call_rejects_before_any_event() {
    let fixture = CliProcessFixture::named("lifecycle-call-check");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\n$schema:\n  flag: boolean(required)\nflag: true\ninitialize:\n  - info: \"event:initialize\"\ncomposed:\n  - when: min(flag, 5) > 1\n    then:\n      - stdout: hi\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(events(&ran.stderr).is_empty(), "no event runs: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "no document is written: {}", ran.stdout);
    assert!(ran.stderr.contains("■ Error: Wrong Argument Type: min (expression/arguments/invalid-type)"), "{}", ran.stderr);
    assert!(ran.stderr.contains("- argument 1 (`a`) expects number but is boolean"), "{}", ran.stderr);
    assert_eq!(common::shown_sites(&ran.stderr, "doc.md", &std::fs::read_to_string(&doc).unwrap()), [(8, 15)], "the `composed[0].when` call site: {}", ran.stderr);
    assert!(!ran.stderr.contains("can never bind") && !ran.stderr.contains("category 5"), "{}", ran.stderr);
}

// ── Flags follow conversion; a declared but unwritten key is not written ────

/// A native number never converts to a Boolean flag, so the document fails
/// before any effect.
#[test]
fn a_numeric_no_error_fails_before_any_effect() {
    assert_refused_before_any_effect(
        "lifecycle-numeric-no-error",
        "composed:\n  - info: \"event:composed\"\n    no_error: 5\n",
        "no_error",
    );
}

/// Two authored placements of one flag conflict even when equal; a filled-in
/// default never counts as one.
#[test]
fn two_authored_no_error_placements_fail_before_any_effect() {
    assert_refused_before_any_effect(
        "lifecycle-duplicate-no-error",
        "composed:\n  - info: { text: \"event:composed\", no_error: true }\n    no_error: true\n",
        "no_error",
    );
}

/// Boolean-like text converts, a `null` flag counts as omitted, and the
/// lifecycle reads the document's values: `title` is declared but unwritten,
/// so it reads as `null` and no `title` key reaches the composed output.
#[test]
fn converted_and_null_flags_run_and_an_unwritten_declared_key_stays_absent() {
    let fixture = CliProcessFixture::named("lifecycle-converted-flags");
    let doc = fixture.write_file(
        "cwd/doc.md",
        "---\n$schema:\n  title: string\ncomposed:\n  - info: \"event:composed title-null={{ is_null(title) }}\"\n    no_error: \"yes\"\n\
         \x20 - info: \"event:second\"\n    no_error: null\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &["--frontmatter"]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert_eq!(events(&ran.stderr), ["composed", "second"], "{}", ran.stderr);
    assert!(ran.stderr.contains("title-null=true"), "{}", ran.stderr);
    assert!(!ran.stdout.lines().any(|line| line.starts_with("title:")), "{}", ran.stdout);
}

// The mutation root is the caller's launch scope (the Git working tree
// containing the launch directory, else that directory), never the composed
// document's directory; relative targets still resolve against the document.

#[test]
fn a_prompt_in_a_subdirectory_writes_to_the_launch_root_through_a_parent_reference() {
    let fixture = CliProcessFixture::named("lifecycle-root-launch-scope");
    let doc = fixture.write_file(
        "cwd/prompts/doc.md",
        "---\ninitialize:\n  - ensure_file: [\"../root-note.md\", \"from-prompt\"]\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    let written = fixture.cwd().join("root-note.md");
    assert_eq!(
        std::fs::read_to_string(&written).expect("the launch root holds the target"),
        "from-prompt"
    );
    assert!(!fixture.cwd().join("prompts/root-note.md").exists());
}

#[test]
fn a_prompt_outside_the_launch_scope_cannot_write_beside_itself() {
    let fixture = CliProcessFixture::named("lifecycle-root-foreign-prompt");
    let doc = fixture.write_file(
        "shared/doc.md",
        "---\ninitialize:\n  - ensure_file: [\"beside.md\", \"from-prompt\"]\n---\nbody\n",
    );
    let ran = compose(&fixture, &doc, &["--output", "json"]);
    assert_eq!(ran.status, Some(1), "{}", ran.stdout);
    let envelope: serde_json::Value = serde_json::from_str(&ran.stdout).expect("one JSON envelope");
    let refusal = &envelope["diagnostics"][0];
    assert_eq!((refusal["code"].as_str(), refusal["detail"]["reason"].as_str()), (Some("system/file/not-allowed"), Some("outside_mutation_root")), "{refusal:#}");
    let target = fixture.workspace_path().join("shared").join("beside.md");
    assert_eq!(refusal["detail"]["path"], biscuit_file::to_forward_slash_string(&target), "{refusal:#}");
    let root = biscuit_file::canonicalize_simplified(fixture.cwd()).expect("the launch directory exists");
    assert_eq!(refusal["detail"]["root"], biscuit_file::to_forward_slash_string(&root), "{refusal:#}");
    assert!(envelope["document"].is_null(), "no document was written: {envelope}");
    assert!(!fixture.workspace_path().join("shared/beside.md").exists());
    assert!(!fixture.cwd().join("beside.md").exists());
}

#[test]
fn a_launch_from_a_repository_subdirectory_bounds_writes_by_the_working_tree_top() {
    let fixture = CliProcessFixture::named("lifecycle-root-working-tree");
    if !fixture.initialize_repository() {
        eprintln!("git is unavailable; skipping");
        return;
    }
    let launch = fixture.cwd().join("sub");
    std::fs::create_dir_all(&launch).expect("launch directory");
    let doc = fixture.write_file(
        "cwd/prompts/doc.md",
        "---\ninitialize:\n  - ensure_file: [\"../top-note.md\", \"from-prompt\"]\n---\nbody\n",
    );
    let output = fixture
        .command_builder()
        .host_path()
        .ambient_context(&launch)
        .build()
        .arg("compose")
        .arg(&doc)
        .output()
        .expect("md runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(fixture.cwd().join("top-note.md")).expect("the working tree top holds the target"),
        "from-prompt"
    );
}

/// `md compose <input>` launched from `launch` (a directory the test built),
/// reading `stdin` when given.
fn compose_from(fixture: &CliProcessFixture, launch: &Path, input: &Path, stdin: Option<&str>) -> Ran {
    let mut command = fixture.command_builder().host_path().ambient_context(launch).build();
    command.arg("compose").arg(input);
    if let Some(text) = stdin {
        command.write_stdin(text);
    }
    let output = command.output().expect("md runs");
    Ran {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// How a run that wrote `written` and left every `absent` path uncreated ended.
enum Ended {
    Succeeded,
    /// Failed on a target outside the mutation root.
    Refused,
}

/// The run's path expectations: it ended as `ended`, every `written` file
/// holds exactly its text, and no `absent` path exists.
fn assert_writes(ran: &Ran, ended: Ended, written: &[(&Path, &str)], absent: &[&Path]) {
    match ended {
        Ended::Succeeded => assert_eq!(ran.status, Some(0), "{}", ran.stderr),
        Ended::Refused => {
            assert_eq!(ran.status, Some(1), "{}", ran.stderr);
            assert!(ran.stderr.contains("(system/file/not-allowed)") && ran.stderr.contains("is outside the folder this run may change"), "{}", ran.stderr);
        }
    }
    for (path, text) in written {
        let found = std::fs::read_to_string(path).unwrap_or_else(|_| panic!("{} was written: {}", path.display(), ran.stderr));
        assert_eq!(found, *text, "{}", path.display());
    }
    for path in absent {
        assert!(!path.exists(), "{} must not exist", path.display());
    }
}

/// A document whose `initialize` runs each action, in order.
fn initializing(actions: &[String], body: &str) -> String {
    let mut text = String::from("---\ninitialize:\n");
    for action in actions {
        text.push_str(&format!("  - {action}\n"));
    }
    text.push_str("---\n");
    text.push_str(body);
    text
}

/// `ensure_file: [<path>, <content>]`, quoted for YAML.
fn ensure_file(path: impl AsRef<Path>, content: &str) -> String {
    let path = serde_json::to_string(&path.as_ref().to_string_lossy()).expect("a path string");
    format!("ensure_file: [{path}, \"{content}\"]")
}

#[test]
fn the_specs_example_resolves_each_target_by_the_file_reference_contract() {
    let fixture = CliProcessFixture::named("lifecycle-root-spec-example");
    // The implicit relative path's second candidate is the repository root.
    if !fixture.initialize_repository() {
        eprintln!("git is unavailable; skipping");
        return;
    }
    let auth = fixture.write_file("cwd/specs/auth.md", "# Auth\nexisting\n");
    let doc = fixture.write_file(
        "cwd/prompts/doc.md",
        &initializing(
            &[
                ensure_file("specs/auth.md", "# Auth"),
                "append_line: [\"specs/auth.md\", \"reviewed\"]".to_string(),
                ensure_file("specs/new.md", "# New"),
            ],
            "body\n",
        ),
    );

    let ran = compose_from(&fixture, fixture.cwd(), &doc, None);

    let created = fixture.cwd().join("prompts/specs/new.md");
    assert_writes(
        &ran,
        Ended::Succeeded,
        &[(&auth, "# Auth\nexisting\nreviewed\n"), (&created, "# New")],
        &[&fixture.cwd().join("specs/new.md")],
    );
}

#[test]
fn stdin_input_resolves_relative_targets_against_the_launch_directory() {
    let fixture = CliProcessFixture::named("lifecycle-root-stdin");
    let launch = fixture.cwd().join("here");
    std::fs::create_dir_all(&launch).expect("launch directory");
    let document = initializing(&[ensure_file("notes.md", "x"), ensure_file("a/b/c.md", "nested")], "body\n");

    let ran = compose_from(&fixture, &launch, Path::new("-"), Some(&document));

    assert_writes(&ran, Ended::Succeeded, &[(&launch.join("notes.md"), "x"), (&launch.join("a/b/c.md"), "nested")], &[]);
    assert!(ran.stdout.contains("body"), "{}", ran.stdout);
    assert!(!fixture.cwd().join("notes.md").exists());
}

#[test]
fn outside_any_repository_the_launch_directory_is_the_root() {
    let fixture = CliProcessFixture::named("lifecycle-root-no-repository");
    let inside = fixture.cwd().join("inside.md");
    let sibling = fixture.workspace_path().join("sibling/beyond.md");
    let doc = fixture.write_file("cwd/doc.md", &initializing(&[ensure_file(&inside, "in"), ensure_file(&sibling, "out")], "body\n"));

    let ran = compose_from(&fixture, fixture.cwd(), &doc, None);

    assert_writes(&ran, Ended::Refused, &[(&inside, "in")], &[&sibling, sibling.parent().unwrap()]);
}

#[test]
fn a_launch_from_a_monorepo_package_is_bounded_by_the_repository_top_not_the_package() {
    let fixture = CliProcessFixture::named("lifecycle-root-package");
    // A one-member workspace is not detected as a monorepo; two are.
    fixture.write_file("cwd/Cargo.toml", "[workspace]\nmembers = [\"area/pkg\", \"other\"]\n");
    for (relative, name) in [("area/pkg", "pkg"), ("other", "other")] {
        fixture.write_file(
            format!("cwd/{relative}/Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        );
        fixture.write_file(format!("cwd/{relative}/src/lib.rs"), "");
    }
    if !fixture.initialize_repository() {
        eprintln!("git is unavailable; skipping");
        return;
    }
    let package = fixture.cwd().join("area/pkg");
    let beyond = fixture.workspace_path().join("beyond.md");
    let doc = fixture.write_file(
        "cwd/area/pkg/doc.md",
        &initializing(
            &[ensure_file("../../top-note.md", "from-package"), ensure_file(&beyond, "out")],
            "body\n",
        ),
    );

    let ran = compose_from(&fixture, &package, &doc, None);

    assert_writes(&ran, Ended::Refused, &[(&fixture.cwd().join("top-note.md"), "from-package")], &[&beyond]);
    // The launch really was a package launch.
    let pinned = fixture.write_file("cwd/area/pkg/scope.md", "package={{ ctx.current_package }}\n");
    let scope = compose_from(&fixture, &package, &pinned, None);
    assert!(scope.stdout.contains("package=pkg"), "{}{}", scope.stdout, scope.stderr);
}

#[test]
fn a_launch_inside_a_linked_worktree_is_bounded_by_that_worktree_never_the_main_checkout() {
    let fixture = CliProcessFixture::named("lifecycle-root-worktree");
    let main = fixture.cwd().join("main");
    let linked = fixture.cwd().join("linked");
    fixture.write_file("cwd/main/README.md", "main\n");
    if !fixture.initialize_repository_at(&main) || !fixture.add_worktree(&main, &linked) {
        eprintln!("git is unavailable; skipping");
        return;
    }
    let in_worktree = linked.join("in-worktree.md");
    let in_main = main.join("in-main.md");
    let doc = fixture.write_file("cwd/linked/doc.md", &initializing(&[ensure_file(&in_worktree, "wt"), ensure_file(&in_main, "main")], "body\n"));

    let ran = compose_from(&fixture, &linked, &doc, None);

    assert_writes(&ran, Ended::Refused, &[(&in_worktree, "wt")], &[&in_main]);
}

#[test]
fn a_corrupt_repository_at_launch_fails_before_any_file_action() {
    let fixture = CliProcessFixture::named("lifecycle-root-corrupt-git");
    // `objects/` and `refs/` make it a repository to discovery; a `.git`
    // holding only `HEAD` is no repository at all, to Git and to `md`.
    for dir in ["objects", "refs"] {
        std::fs::create_dir_all(fixture.cwd().join(".git").join(dir)).expect("repository directory");
    }
    fixture.write_file("cwd/.git/HEAD", "garbage\n");
    let made = fixture.cwd().join("made.md");
    let doc = fixture.write_file("cwd/doc.md", &initializing(&[ensure_file("made.md", "x")], "body\n"));

    let ran = compose_from(&fixture, fixture.cwd(), &doc, None);

    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(ran.stderr.contains("\"HEAD\" could not be decoded"), "{}", ran.stderr);
    assert!(!made.exists(), "no file action ran");
    assert!(ran.stdout.is_empty(), "nothing composed: {}", ran.stdout);
}

#[test]
fn a_broken_gitfile_at_launch_fails_rather_than_bounding_writes_by_the_enclosing_repository() {
    let fixture = CliProcessFixture::named("lifecycle-root-broken-gitfile");
    if !fixture.initialize_repository() {
        eprintln!("git is unavailable; skipping");
        return;
    }
    let inner = fixture.cwd().join("inner");
    let missing = fixture.workspace_path().join("missing-admin");
    fixture.write_file("cwd/inner/.git", &format!("gitdir: {}\n", missing.display()));
    let doc = fixture.write_file("cwd/inner/doc.md", &initializing(&[ensure_file("../escaped.md", "x")], "body\n"));

    let ran = compose_from(&fixture, &inner, &doc, None);

    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(ran.stderr.contains("does not point to a valid repository"), "{}", ran.stderr);
    assert!(!fixture.cwd().join("escaped.md").exists(), "the enclosing repository is never the boundary");
    assert!(ran.stdout.is_empty(), "nothing composed: {}", ran.stdout);
}

// ── Actions written as calls ─────────────────────────────────────────────

/// The motivating initializer writes an actual empty array, byte for byte
/// what its mapping writes, and composing again rewrites the same bytes.
#[test]
fn lifecycle_call_form_the_motivating_initializer_writes_the_array_its_mapping_writes() {
    let spec = "---\ntitle: Review\n---\nSpec body\n";
    let written = [
        "  - set_frontmatter(spec, 'open-rulings', [])\n",
        "  - set_frontmatter: [\"{{ spec }}\", open-rulings, \"{{ [] }}\"]\n",
    ]
    .map(|action| {
        let fixture = CliProcessFixture::named("lifecycle-call-form-initializer");
        fixture.write_file("cwd/spec.md", spec);
        let doc = fixture.write_file(
            "cwd/doc.md",
            &format!("---\nspec: spec.md\ninitialize:\n{action}---\nRulings {{{{ length(frontmatter(spec, 'open-rulings')) }}}}\n"),
        );
        let first = compose(&fixture, &doc, &[]);
        assert_eq!(first.status, Some(0), "{action}: {}", first.stderr);
        assert_eq!(first.stdout.trim(), "Rulings 0", "{action}: the value is an array");
        let after_first = std::fs::read_to_string(fixture.cwd().join("spec.md")).unwrap();
        let second = compose(&fixture, &doc, &[]);
        assert_eq!(second.status, Some(0), "{action}: {}", second.stderr);
        assert_eq!(std::fs::read_to_string(fixture.cwd().join("spec.md")).unwrap(), after_first, "{action}");
        after_first
    });
    assert_eq!(written[0], written[1], "the call and the mapping write the same file");
    assert!(written[0].starts_with("---\ntitle: Review\nopen-rulings: []\n---\nSpec body"), "{}", written[0]);
}

/// A transcluded child's events are judged only by its composition's schema
/// stage, which reports a mistyped call operand under the same registered
/// expression code, at the same operand, as the root's call check does.
#[test]
fn lifecycle_call_form_a_transcluded_childs_mistyped_operand_keeps_its_expression_code() {
    let fixture = CliProcessFixture::named("lifecycle-call-form-child");
    fixture.write_file("cwd/x.md", "---\nvalue: before\n---\n");
    fixture.write_file("cwd/child.md", "---\ncomposed:\n  - merge_frontmatter('./x.md', 5)\n---\nchild body\n");
    let root = fixture.write_file("cwd/root.md", "# Root\n\n::file ./child.md\n");
    let ran = compose(&fixture, &root, &[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert!(ran.stderr.contains("(expression/arguments/invalid-type)"), "{}", ran.stderr);
    assert!(!ran.stderr.contains("parameters/invalid-type"), "{}", ran.stderr);
    // `  - merge_frontmatter('./x.md', ` is 32 characters: the operand is column 33.
    assert_eq!(common::shown_sites(&ran.stderr, "child.md", &std::fs::read_to_string(fixture.cwd().join("child.md")).unwrap()), [(3, 33)], "{}", ran.stderr);
    assert_eq!(std::fs::read_to_string(fixture.cwd().join("x.md")).unwrap(), "---\nvalue: before\n---\n");
}

/// A transcluded child whose call has the wrong operand count is refused by
/// its composition's schema stage under the parser's registered code, at the
/// call's own site in the child, not as the schema's `parameters/*` problem.
macro_rules! child_operand_count_refusals {
    ($($name:ident: $call:literal => $code:literal at $column:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named("lifecycle-call-form-child-count");
            fixture.write_file("cwd/x.md", "---\nvalue: before\n---\n");
            fixture.write_file("cwd/child.md", concat!("---\ncomposed:\n  - ", $call, "\n---\nchild body\n"));
            let root = fixture.write_file("cwd/root.md", "# Root\n\n::file ./child.md\n");
            let ran = compose(&fixture, &root, &[]);
            assert_eq!(ran.status, Some(1), "{}", ran.stderr);
            assert!(ran.stderr.contains(concat!("(", $code, ")")), "{}", ran.stderr);
            assert!(!ran.stderr.contains("parameters/"), "{}", ran.stderr);
            assert_eq!(common::shown_sites(&ran.stderr, "child.md", &std::fs::read_to_string(fixture.cwd().join("child.md")).unwrap()), [(3, $column)], "{}", ran.stderr);
            assert_eq!(std::fs::read_to_string(fixture.cwd().join("x.md")).unwrap(), "---\nvalue: before\n---\n");
        }
    )*};
}

child_operand_count_refusals! {
    // `  - merge_frontmatter('./x.md'` is 30 characters: the missing operand
    // belongs at column 31.
    lifecycle_call_form_a_transcluded_childs_missing_operand_keeps_its_expression_code:
        "merge_frontmatter('./x.md')" => "expression/arguments/missing" at 31;
    // `  - edit('a.md', ` is 17 characters: the surplus operand is column 18.
    lifecycle_call_form_a_transcluded_childs_surplus_operand_keeps_its_expression_code:
        "edit('a.md', true)" => "expression/arguments/too-many" at 18;
}

/// A call `md` refuses before any action runs is reported with its code and
/// property, runs no handler, and leaves an existing file unchanged.
#[test]
fn lifecycle_call_form_a_refused_call_runs_no_handler_and_changes_nothing() {
    for (call, code, named_property) in [
        ("info('a'", "expression/malformed", true),
        ("info('a') + 1", "lifecycle/invalid-value/call-shape", true),
        ("set(key, true)", "lifecycle/invalid-value/set-destination", true),
        ("info('a', 'b')", "expression/arguments/too-many", true),
        ("append_line('trace.log')", "expression/arguments/missing", true),
        ("merge_frontmatter('./note.md', 5)", "expression/arguments/invalid-type", true),
        ("keys(true)", "expression/arguments/invalid-type", true),
        // A nested call keeps its ordinary expression record, which names no
        // lifecycle property.
        ("warn(keys(true))", "expression/arguments/invalid-type", false),
    ] {
        let fixture = CliProcessFixture::named("lifecycle-call-form-refused");
        fixture.write_file("cwd/note.md", "---\nvalue: before\n---\n");
        let doc = fixture.write_file(
            "cwd/doc.md",
            &format!(
                "---\ninitialize:\n  - set_frontmatter('note.md', 'value', 'changed')\ncomposed:\n  - {call}\n\
                 failed:\n  - info: \"event:failed\"\nfinalize:\n  - info: \"event:finalize\"\n---\nbody\n"
            ),
        );
        let ran = compose(&fixture, &doc, &[]);
        assert_eq!(ran.status, Some(1), "{call}: {}", ran.stderr);
        assert!(ran.stderr.contains(&format!("({code})")), "{call}: {}", ran.stderr);
        assert!(!named_property || ran.stderr.contains("composed[0]"), "{call}: {}", ran.stderr);
        assert!(events(&ran.stderr).is_empty(), "{call}: no handler runs: {}", ran.stderr);
        assert!(!ran.stdout.contains("body"), "{call}");
        assert_eq!(std::fs::read_to_string(fixture.cwd().join("note.md")).unwrap(), "---\nvalue: before\n---\n", "{call}");
    }
}
