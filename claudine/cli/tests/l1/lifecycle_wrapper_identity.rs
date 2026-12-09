//! A failure that a wrapper reports only with its own location added (the
//! `prep` call that met it, the task whose field it was) reaches lifecycle
//! handlers with the code and detail of its typed cause through
//! a host wrapper. The original message retains the cause, and the canonical
//! trail and human report retain the call or task that reached it.
//!
//! The providers are the compiled `claudine-fake-goose`, installed as `goose`
//! and `opencode`, which appends one line per launch to `PROVIDER_MARKER`.

use std::fs;

use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use std::path::PathBuf;

use crate::common::CliProcessFixture;

struct Scope {
    trail: Option<serde_json::Value>,
    stderr: String,
}

/// A handler stack that records what it saw, when `code` is the failure's.
fn record(code: &str) -> String {
    format!(
        "  - when: \"err.code == '{code}'\"\n    then:\n      - append_line: [handled.txt, \"{{{{ err.code }}}} {{{{ err.type }}}} | {{{{ err.message }}}}\"]\n      - append_line: [trail.json, \"{{{{ err.trail }}}}\"]\n"
    )
}

/// Runs `claudine <args>` over `files`: its exit status, the provider's
/// launch count, and what the handler recorded.
fn run(name: &str, files: &[(&str, String)], args: &[&str]) -> (Option<i32>, usize, Option<String>, Scope) {
    run_approving(name, files, args, None)
}

/// [`run`] with `rules` as the user's `permissions.shell-commands`.
fn run_approving(
    name: &str,
    files: &[(&str, String)],
    args: &[&str],
    rules: Option<&str>,
) -> (Option<i32>, usize, Option<String>, Scope) {
    let fixture = CliProcessFixture::named(name);
    if let Some(rules) = rules {
        crate::common::write_shell_permissions(fixture.home(), rules);
    }
    for provider in ["goose", "opencode"] {
        fixture.install_fake_provider(provider);
    }
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    let marker: PathBuf = fixture.cwd().join("provider-launched.txt");
    let mut command = fixture.command();
    for var in ["OPENCODE_MODEL", "MODEL"] {
        command.env_remove(var);
    }
    let output = command.env("PROVIDER_MARKER", &marker).args(args).output().unwrap();
    let launches = fs::read_to_string(&marker).map_or(0, |log| log.lines().count());
    let scope = Scope {
        trail: fs::read_to_string(fixture.cwd().join("trail.json")).ok()
            .map(|text| serde_json::from_str(&text).expect("the handler records the canonical trail")),
        stderr: crate::common::strip_ansi(&String::from_utf8_lossy(&output.stderr))
            .replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" "),
    };
    (output.status.code(), launches, fs::read_to_string(fixture.cwd().join("handled.txt")).ok().map(|text| crate::common::strip_ansi(&Prose::new(text).render_optimistic(None)).split_whitespace().collect::<Vec<_>>().join(" ")), scope)
}

/// A `prep` target that cannot launch for want of a model fails the caller's
/// `start` with `agent/missing`, so the caller's `failure`
/// handler can tell it from any other failed call.
#[test]
fn a_failed_prep_call_reaches_failure_with_its_targets_code() {
    let caller = format!("---\nagent: goose\nstart:\n  - prep: \"@helper.md\"\nfailure:\n{}---\nCaller\n", record("agent/missing"));
    let files = [("caller.md", caller), ("helper.md", "---\nagent: opencode\n---\nHelp.\n".to_string())];
    let (status, launches, handled, scope) = run("prep-model", &files, &["compose", "caller.md"]);
    assert_eq!((status, launches), (Some(1), 0));
    let handled = handled.expect("the `failure` handler matched the target's code");
    assert!(
        handled.starts_with("agent/missing agent | ") && handled.contains("OpenCode needs a model"),
        "{handled}"
    );
    let trail = scope.trail.expect("the matched handler records its trail");
    assert!(trail.as_array().unwrap().iter().any(|frame| frame["frame"] == "task"
        && frame["label"] == "prep @helper.md"
        && frame["property"].as_str().is_some_and(|property| property.ends_with(".prep"))), "{trail:#}");
    assert!(scope.stderr.contains("`prep` of `@helper.md` failed"), "{}", scope.stderr);
}

/// A task whose `timeout:` is not a duration fails with the same code a
/// document's invalid timeout has, and the message names the composed value.
#[test]
fn an_invalid_task_timeout_reaches_failure_with_the_timeouts_code() {
    let seq = format!(
        "kind: sequence\nsequence:\n  - name: build\n    shell: echo hi\n    timeout: \"{{{{ 'soon' }}}}\"\nfailure:\n{}",
        record("sequence/invalid-type")
    );
    let (status, launches, handled, _scope) =
        run_approving("task-timeout", &[("seq.yaml", seq)], &["sequence", "--yolo", "seq.yaml"], Some("exact echo hi\n"));
    assert_eq!((status, launches), (Some(1), 0));
    let handled = handled.expect("the `failure` handler matched the timeout's code");
    assert!(
        handled.starts_with("sequence/invalid-type sequence | ") && handled.contains("This task's timeout is soon, which is not a duration"),
        "{handled}"
    );
}

/// A `$( … )` task list whose command approval refuses stops the run before
/// any task, as pre-flight's refusals do, and reaches `blocked` with
/// the shell approval classification and its reason token, while `err.message`
/// names the command. The blacklisted command would write `ran.txt`, which the
/// handler records as absent: nothing ran it.
fn assert_refused_shell_source(name: &str, source: &str, args: &[&str], reason: &str) {
    let recorder = "  - when: \"(err.code == 'shell/not-approved/non-interactive' || err.code == 'shell/not-approved/rejected')\"\n    then:\n      - append_line: [handled.txt, \"{{ err.code }} {{ err.detail.reason }} {{ err.detail.property }} ran={{ file_exists('ran.txt') }} | {{ err.message }}\"]\n";
    let seq = format!("---\nsequence: \"$({source})\"\nblocked:\n{recorder}---\nDo it.\n");
    let (status, launches, handled, _) = run(name, &[("seq.md", seq)], args);
    assert_eq!((status, launches), (Some(1), 0), "{name}");
    let handled = handled.unwrap_or_else(|| panic!("{name}: the `blocked` handler matched the approval code"));
    let code = if reason == "no_handler" { "shell/not-approved/non-interactive" } else { "shell/not-approved/rejected" };
    let (token, account) = if reason == "no_handler" {
        ("approval_required", "needs approval, and this run could not ask for it")
    } else {
        ("blacklisted", "is on the built-in list of dangerous commands")
    };
    assert!(handled.starts_with(&format!("{code} {token} sequence ran=false | The shell command `{source}` {account}")), "{name}: {handled}");
}

/// One `#[test]` per case of [`assert_refused_shell_source`].
mod a_refused_shell_source_reaches_blocked_with_its_approval_reason {
    use super::assert_refused_shell_source;

    /// The built-in blacklist refuses it whatever is approved.
    #[test]
    fn blacklisted() {
        assert_refused_shell_source("source-blacklisted", "dd if=seq.md of=ran.txt", &["sequence", "--yolo", "seq.md"], "blacklisted");
    }

    #[test]
    fn blacklisted_asked() {
        assert_refused_shell_source("source-blacklisted-asked", "dd if=seq.md of=ran.txt", &["sequence", "seq.md"], "blacklisted");
    }

    /// A non-interactive run has no handler to ask.
    #[test]
    fn no_handler() {
        assert_refused_shell_source("source-no-handler", "echo one", &["sequence", "seq.md"], "no_handler");
    }
}

/// Control: an approved source runs, and its step launches.
#[test]
fn an_approved_shell_source_runs_its_tasks() {
    // The source is spawned as a program, not through a shell, and Windows
    // has no `echo` program (and `cmd` is blacklisted).
    let echo = if cfg!(windows) { "hostname" } else { "echo step" };
    let seq = format!("---\nagent: goose\nsequence: \"$({echo})\"\nblocked:\n  - append_line: [handled.txt, \"{{{{ err.code }}}}\"]\n---\nDo it.\n");
    let (status, launches, handled, _) =
        run_approving("source-approved", &[("seq.md", seq)], &["sequence", "--yolo", "seq.md"], Some(&format!("exact {echo}\n")));
    assert_eq!((status, launches, handled), (Some(0), 1, None));
}
