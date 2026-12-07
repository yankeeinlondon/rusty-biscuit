//! The dry run judges a task's launch settings (`interactive`, `timeout`,
//! `step_timeout`, `timeout_warn`, `step_timeout_warn`) from the values the
//! real launch reads: the prepared document's, after interpolation, schema
//! defaults, `with:` values, and setters. A value the run decides only at
//! launch (the document's own `initialize` rewriting it) leaves the verdict
//! that depends on it not checked, while a conflict a flag or the
//! environment proves on its own is still reported.
//!
//! - an interactive session with a timeout from any of those sources is
//!   `session/conflict`;
//! - a session made interactive by a schema default or an interpolation
//!   needs no model (`agent/missing` only when it is not);
//! - a timeout the launch refuses is refused where it is written: by
//!   Claudine's schema (`parameters/invalid-type`: wrong type)
//!   or by the harness's duration parser (`parameters/invalid-value`:
//!   an empty or invalid duration, zero, a warning not below its timeout);
//! - every other Claudine control (`mode`, `exit_expressions`,
//!   `guard_settings`, `description`, a lifecycle action's operand) is
//!   judged by the launch's schema verdict where it is written, and
//!   `exit_expressions` by the runaway guards' own reader
//!   (`config/invalid-value` or `config/malformed`: no pattern, an unknown `scope` agent, a regex that
//!   does not compile); one the document's own `initialize` rewrites is not
//!   checked.
//!
//! Each row runs the dry run and the real run in fixtures of their own.
//! The real runs use the compiled `claudine-fake-goose` (as `goose` and
//! `opencode`), which appends one line per launch to `PROVIDER_MARKER`,
//! and `claudine-fake-codex` (as `codex`), which writes one `argv-<n>.json`
//! per launch into `FAKE_CODEX_DIR`; no dry run launches either.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::common::CliProcessFixture;

const TIMEOUT: &str = "session/conflict";
const INLINE_UNSUPPORTED: &str = "agent/unsupported";
const MODEL: &str = "agent/missing";
const SCHEMA: &str = "parameters/invalid-value";
const SCHEMA_TYPE: &str = "parameters/invalid-type";
const DURATION: &str = "parameters/invalid-value";
const GUARD: &str = "config/invalid-value";
const EVALUATION: &str = "expression/arguments/invalid-value";

/// What the real run does with an unchecked verdict.
enum Live {
    Launches,
    Refuses,
}

/// What the dry run reports and what the real run does.
enum Expect {
    /// The dry run's one error is `code`; the real run exits 1 having
    /// launched nothing.
    Refused(&'static str),
    /// [`Expect::Refused`], the error located at `line` of the prompt.
    RefusedAt(&'static str, usize),
    /// Each refusal is present exactly once, with its location where known.
    /// Newline-separated phrases each occur in the live refusal.
    Independent(&'static [(&'static str, Option<usize>)], Option<&'static str>),
    /// A failed owner records its refusal and relates the unchecked preview to it.
    Owner(&'static str, usize),
    /// Rendering failed while a launch control remained unresolved.
    PendingControl(&'static str, usize),
    /// The dry run reports no error and a `not checked: <check>` row.
    NotChecked(&'static str, Live),
    /// The dry run is clean; the real run launches once.
    Clean,
}

fn staged(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for (provider, fake) in [
        ("goose", biscuit_test_harness::bin_exe!("claudine-fake-goose")),
        ("opencode", biscuit_test_harness::bin_exe!("claudine-fake-goose")),
        ("codex", biscuit_test_harness::bin_exe!("claudine-fake-codex")),
    ] {
        fixture.install_fixture_executable(&fake, provider);
    }
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

fn codex_dir(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("codex-launches")
}

fn launches(fixture: &CliProcessFixture) -> usize {
    let goose = fs::read_to_string(marker(fixture)).map_or(0, |log| log.lines().count());
    let codex = fs::read_dir(codex_dir(fixture)).map_or(0, |entries| {
        entries.filter_map(Result::ok).filter(|entry| entry.file_name().to_string_lossy().starts_with("argv-")).count()
    });
    goose + codex
}

/// A command with no model or timeout from the host's environment, and
/// `env` set.
fn command(fixture: &CliProcessFixture, env: &[(&str, &str)]) -> assert_cmd::Command {
    let mut command = fixture.command();
    for var in ["OPENCODE_MODEL", "MODEL", "CLAUDINE_TIMEOUT", "CLAUDINE_STEP_TIMEOUT"] {
        command.env_remove(var);
    }
    command.envs(env.iter().copied()).env("PROVIDER_MARKER", marker(fixture)).env("FAKE_CODEX_DIR", codex_dir(fixture));
    command
}

fn cell(name: &str, files: &[(&str, &str)], args: &[&str], env: &[(&str, &str)], expect: Expect) -> Value {
    let dry = staged(&format!("{name}-dry"), files);
    let output = command(&dry, env).args(args).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let rows = envelope["diagnostics"].as_array().unwrap();
    let errors: Vec<&Value> = rows.iter().filter(|row| row["severity"] == "error").collect();
    let codes: Vec<&str> = errors.iter().filter_map(|row| row["code"].as_str()).collect();
    let not_checked: Vec<&str> = rows
        .iter()
        .filter(|row| row["code"] == "dm.check.not_checked")
        .filter_map(|row| row["message"].as_str())
        .collect();
    assert_eq!(launches(&dry), 0, "a dry run launched a provider");

    let real = staged(&format!("{name}-real"), files);
    let live = command(&real, env).args(args).output().unwrap();
    let stderr = String::from_utf8_lossy(&live.stderr);
    let refused = |code: &str| {
        assert_eq!((output.status.code(), codes.as_slice()), (Some(2), &[code][..]), "{envelope:#}");
        assert_eq!((live.status.code(), launches(&real)), (Some(1), 0), "{stderr}");
    };
    match expect {
        Expect::Refused(code) => refused(code),
        Expect::RefusedAt(code, line) => {
            refused(code);
            let source = &errors[0]["location"];
            assert_eq!(source["line"], line, "{envelope:#}");
            assert!(source["file"].as_str().is_some_and(|file| file.ends_with(".md")), "{envelope:#}");
        }
        Expect::Independent(expected, live_message) => {
            let mut actual: Vec<_> = errors.iter().map(|row| {
                (row["code"].as_str().unwrap(), row["location"]["line"].as_u64().map(|line| line as usize))
            }).collect();
            actual.sort_unstable();
            let mut expected = expected.to_vec();
            expected.sort_unstable();
            assert_eq!((output.status.code(), actual), (Some(2), expected), "{envelope:#}");
            assert_eq!((live.status.code(), launches(&real)), (Some(1), 0), "{stderr}");
            if let Some(message) = live_message {
                for fragment in message.lines() { assert!(stderr.contains(fragment), "{stderr}"); }
            }
        }
        Expect::Owner(file, line) => {
            refused(SCHEMA);
            let failure = errors[0];
            assert_eq!(failure["detail"]["property"], "/mode", "{envelope:#}");
            assert!(failure["location"]["file"].as_str().is_some_and(|source| source.ends_with(file)), "{envelope:#}");
            assert_eq!(failure["location"]["line"], line, "{envelope:#}");
            assert!(rows.iter().any(|row| {
                row["code"] == "dm.check.not_checked"
                    && row["message"].as_str().is_some_and(|message| message.contains("preview") || message.contains("composition"))
                    && ["file", "line", "column"].into_iter().all(|coordinate| row["related"][0]["source"][coordinate] == failure["location"][coordinate])
            }), "{envelope:#}");
        }
        Expect::PendingControl(key, line) => {
            refused(EVALUATION);
            assert_eq!(errors[0]["location"]["line"], line, "{envelope:#}");
            assert!(not_checked.iter().any(|message| message.starts_with(&format!("not checked: launch control `{key}`"))), "{envelope:#}");
        }
        Expect::NotChecked(check, then) => {
            assert_eq!((output.status.code(), codes.as_slice()), (Some(0), &[][..]), "{envelope:#}");
            assert!(
                not_checked.iter().any(|message| message.starts_with(&format!("not checked: {check} "))),
                "{envelope:#}"
            );
            match then {
                Live::Launches => assert_eq!(launches(&real), 1, "{stderr}"),
                Live::Refuses => assert_eq!((live.status.code(), launches(&real)), (Some(1), 0), "{stderr}"),
            }
        }
        Expect::Clean => {
            assert_eq!((output.status.code(), codes.as_slice()), (Some(0), &[][..]), "{envelope:#}");
            // `inline-compose` may then fail on its own, since the fake
            // agent writes no body back: the launch is what is compared.
            assert_eq!(launches(&real), 1, "{stderr}");
        }
    }
    envelope
}

macro_rules! rows {
    ($($name:ident: $files:expr, [$($arg:expr),*], [$($var:expr => $value:expr),*], $expect:expr;)*) => {$(
        #[test]
        fn $name() {
            cell(stringify!($name), $files, &[$($arg),*], &[$(($var, $value)),*], $expect);
        }
    )*};
}

/// One document, `doc.md`.
macro_rules! doc {
    ($text:expr) => {
        &[("doc.md", $text)]
    };
}

/// A sequence whose one task composes `child.md`.
macro_rules! task {
    ($text:expr) => {
        &[("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n"), ("child.md", $text)]
    };
}

/// R7-F3.1: the effective duration, however the document reaches it.
mod interactive_timeout {
    use super::*;

    rows! {
        literal_timeout:
            doc!("---\nagent: goose\ninteractive: true\ntimeout: 5m\n---\nB.\n"), ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        literal_step_timeout:
            doc!("---\nagent: goose\ninteractive: true\nstep_timeout: 5m\n---\nB.\n"), ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        interpolated_timeout:
            doc!("---\nagent: goose\ninteractive: true\nduration: 5m\ntimeout: \"{{ duration }}\"\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        interpolated_step_timeout:
            doc!("---\nagent: goose\ninteractive: true\nduration: 5m\nstep_timeout: \"{{ duration }}\"\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        defaulted_timeout:
            doc!("---\nagent: goose\ninteractive: true\n$schema:\n  timeout: string(default(5m))\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        defaulted_step_timeout:
            doc!("---\nagent: goose\ninteractive: true\n$schema:\n  step_timeout: string(default(5m))\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        interpolated_timeout_under_an_interactive_setter:
            doc!("---\nagent: goose\nduration: 5m\ntimeout: \"{{ duration }}\"\n---\nB.\n"),
            ["compose", "doc.md", "interactive=true"], [], Expect::Refused(TIMEOUT);
        interpolated_timeout_without_interactive_launches:
            doc!("---\nagent: goose\nduration: 5m\ntimeout: \"{{ duration }}\"\n---\nB.\n"), ["compose", "doc.md"], [], Expect::Clean;
        absent_timeout_launches:
            doc!("---\nagent: goose\ninteractive: true\n---\nB.\n"), ["compose", "doc.md"], [], Expect::Clean;
        // Codex can close an interactive inline composition, so the
        // timeout is the one refusal.
        inline_literal_timeout:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: 5m\nprompt: Hi.\n---\n"), ["inline-compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        inline_interpolated_timeout:
            doc!("---\nagent: codex\ninteractive: true\nduration: 5m\ntimeout: \"{{ duration }}\"\nprompt: Hi.\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        inline_interpolated_step_timeout:
            doc!("---\nagent: codex\ninteractive: true\nduration: 5m\nstep_timeout: \"{{ duration }}\"\nprompt: Hi.\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        inline_defaulted_step_timeout:
            doc!("---\nagent: codex\ninteractive: true\nprompt: Hi.\n$schema:\n  step_timeout: string(default(5m))\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::Refused(TIMEOUT);
    }
}

mod independent_timeouts {
    use super::*;

    rows! {
        invalid_warning_does_not_hide_a_valid_hard_timeout:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: 25s\nstep_timeout_warn: banana\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (DURATION, Some(5))], Some("(session/conflict)\ncannot apply to an interactive session"));
        invalid_warning_without_a_hard_timeout:
            doc!("---\nagent: codex\ninteractive: true\nstep_timeout_warn: banana\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(DURATION, 4);
        valid_warning_leaves_only_the_conflict:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: 25s\nstep_timeout_warn: 10s\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(TIMEOUT, 4);
        inline_warning_beside_an_interpolated_hard_timeout:
            doc!("---\nagent: codex\ninteractive: true\nduration: 25s\ntimeout: '{{ duration }}'\nstep_timeout_warn: banana\nprompt: Hi.\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::Independent(&[(TIMEOUT, Some(5)), (DURATION, Some(6))], Some("(session/conflict)\ncannot apply to an interactive session"));
        inline_warning_beside_a_step_timeout:
            doc!("---\nagent: codex\ninteractive: true\nstep_timeout: 25s\nstep_timeout_warn: banana\nprompt: Hi.\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (DURATION, Some(5))], Some("(session/conflict)\ncannot apply to an interactive session"));
        warning_does_not_hide_a_root_body_timeout:
            doc!("---\nagent: codex\nsequence: [{name: body}]\ntimeout: 25s\nstep_timeout_warn: banana\n---\nB.\n"),
            ["sequence", "doc.md", "--interactive"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (DURATION, Some(5))], Some("(session/conflict)\ncannot apply to an interactive session"));
        warning_does_not_hide_a_referenced_body_timeout:
            task!("---\nagent: codex\ninteractive: true\ntimeout: 25s\nstep_timeout_warn: banana\n---\nB.\n"),
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (DURATION, Some(5))], Some("(session/conflict)\ncannot apply to an interactive session"));
        referenced_inline_warning_leaves_both_launch_refusals:
            task!("---\nagent: goose\ninteractive: true\ntimeout: 25s\nstep_timeout_warn: banana\nprompt: Hi.\n---\n"),
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(INLINE_UNSUPPORTED, Some(3)), (TIMEOUT, Some(4)), (DURATION, Some(5))], Some("(agent/unsupported)\ncannot run Goose interactively"));
        valid_step_timeout_survives_invalid_wall_clock:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: banana\nstep_timeout: 25s\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(DURATION, Some(4)), (TIMEOUT, Some(5))], Some("(session/conflict)\ncannot apply to an interactive session"));
        invalid_hard_timeouts_leave_no_conflict:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: banana\nstep_timeout: apple\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(DURATION, Some(4)), (DURATION, Some(5))], None);
        a_hard_relation_and_a_warning_syntax_failure_have_separate_locations:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: 25s\nstep_timeout: 30s\ntimeout_warn: banana\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (DURATION, Some(5)), (DURATION, Some(6))], Some("(session/conflict)\ncannot apply to an interactive session"));
        a_warning_relation_leaves_the_hard_timeout_conflict:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: 25s\ntimeout_warn: 25s\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (DURATION, Some(5))], Some("(session/conflict)\ncannot apply to an interactive session"));
        a_schema_refusal_leaves_independent_harness_checks:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: 25s\nstep_timeout: false\ntimeout_warn: 25s\nstep_timeout_warn: banana\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (SCHEMA_TYPE, Some(5)), (DURATION, Some(6)), (DURATION, Some(7))], None);
        a_rewritten_hard_timeout_cannot_prove_a_conflict:
            doc!("---\nagent: codex\ninteractive: true\ntimeout: 25s\nstep_timeout_warn: banana\ninitialize:\n  - delete_frontmatter: [doc.md, timeout]\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(DURATION, 5);


        a_disabled_environment_timeout_does_not_prove_a_conflict:
            doc!("---\nagent: codex\ninteractive: true\nstep_timeout_warn: banana\n---\nB.\n"),
            ["compose", "doc.md"], ["CLAUDINE_TIMEOUT" => "0s"], Expect::RefusedAt(DURATION, 4);
    }
    #[test]
    fn a_flag_timeout_keeps_precedence_beside_malformed_warning() {
        let report = cell("a_flag_timeout_keeps_precedence_beside_malformed_warning", doc!("---\nagent: codex\ninteractive: true\ntimeout: 30s\nstep_timeout_warn: banana\n---\nB.\n"), &["compose", "doc.md", "--timeout", "25s"], &[("CLAUDINE_TIMEOUT", "40s")],
            Expect::Independent(&[(TIMEOUT, None), (DURATION, Some(5))], Some("the command line (`--timeout 25s`)")));
        let conflict = report["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == TIMEOUT).unwrap();
        assert_eq!(conflict["detail"]["timeout_origin"], json!({"supplier":"the command line (`--timeout 25s`)"}), "{report:#}");
    }
    #[test]
    fn an_environment_timeout_survives_the_warning() {
        let report = cell("an_environment_timeout_survives_the_warning", doc!("---\nagent: codex\ninteractive: true\nstep_timeout_warn: banana\n---\nB.\n"), &["compose", "doc.md"], &[("CLAUDINE_TIMEOUT", "25s")],
            Expect::Independent(&[(TIMEOUT, None), (DURATION, Some(4))], Some("the environment variable `CLAUDINE_TIMEOUT`")));
        let conflict = report["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == TIMEOUT).unwrap();
        assert_eq!(conflict["detail"]["timeout_origin"], json!({"supplier":"the environment variable `CLAUDINE_TIMEOUT`"}), "{report:#}");
    }

}

/// R7-F3.2: a timeout the document's own `initialize` deletes or adds.
mod rewritten_timeout {
    use super::*;

    const DELETES_TIMEOUT: &[(&str, &str)] =
        doc!("---\nagent: goose\ninteractive: true\ntimeout: 5m\ninitialize:\n  - delete_frontmatter: [doc.md, timeout]\n---\nB.\n");
    const DELETES_STEP_TIMEOUT: &[(&str, &str)] = doc!(
        "---\nagent: goose\ninteractive: true\nstep_timeout: 5m\ninitialize:\n  - delete_frontmatter: [doc.md, step_timeout]\n---\nB.\n"
    );
    const ADDS_TIMEOUT: &[(&str, &str)] =
        doc!("---\nagent: goose\ninteractive: true\ninitialize:\n  - set_frontmatter: [doc.md, timeout, 5m]\n---\nB.\n");
    const ADDS_STEP_TIMEOUT: &[(&str, &str)] =
        doc!("---\nagent: goose\ninteractive: true\ninitialize:\n  - set_frontmatter: [doc.md, step_timeout, 5m]\n---\nB.\n");
    const DELETES_ANOTHER: &[(&str, &str)] = &[
        ("doc.md", "---\nagent: goose\ninteractive: true\ntimeout: 5m\ninitialize:\n  - delete_frontmatter: [other.md, timeout]\n---\nB.\n"),
        ("other.md", "---\ntimeout: 5m\n---\n"),
    ];
    const INLINE_ADDS_TIMEOUT: &[(&str, &str)] = doc!(
        "---\nagent: codex\ninteractive: true\nprompt: Hi.\ninitialize:\n  - set_frontmatter: [doc.md, timeout, 5m]\n---\n"
    );
    const INLINE_DELETES_INVALID: &[(&str, &str)] =
        doc!("---\nagent: goose\nprompt: Hi.\ntimeout: banana\ninitialize:\n  - delete_frontmatter: [doc.md, timeout]\n---\n");

    rows! {
        deleting_the_timeout_is_not_checked:
            DELETES_TIMEOUT, ["compose", "doc.md"], [], Expect::NotChecked("interactive timeout", Live::Launches);
        deleting_the_step_timeout_is_not_checked:
            DELETES_STEP_TIMEOUT, ["compose", "doc.md"], [], Expect::NotChecked("interactive timeout", Live::Launches);
        adding_a_timeout_is_not_checked:
            ADDS_TIMEOUT, ["compose", "doc.md"], [], Expect::NotChecked("interactive timeout", Live::Refuses);
        adding_a_step_timeout_is_not_checked:
            ADDS_STEP_TIMEOUT, ["compose", "doc.md"], [], Expect::NotChecked("interactive timeout", Live::Refuses);
        inline_adding_a_timeout_is_not_checked:
            INLINE_ADDS_TIMEOUT, ["inline-compose", "doc.md"], [], Expect::NotChecked("interactive timeout", Live::Refuses);
        deleting_an_invalid_timeout_leaves_its_verdict_not_checked:
            INLINE_DELETES_INVALID, ["inline-compose", "doc.md"], [], Expect::NotChecked("timeout `timeout`", Live::Launches);
        deleting_another_documents_timeout_keeps_the_conflict:
            DELETES_ANOTHER, ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        a_timeout_flag_proves_the_conflict_whatever_the_document_writes:
            DELETES_TIMEOUT, ["compose", "doc.md", "--step-timeout", "30s"], [], Expect::Refused(TIMEOUT);
        an_environment_timeout_proves_the_conflict_whatever_the_document_writes:
            DELETES_TIMEOUT, ["compose", "doc.md"], ["CLAUDINE_TIMEOUT" => "5m"], Expect::Refused(TIMEOUT);
        an_environment_step_timeout_proves_the_conflict_whatever_the_document_writes:
            DELETES_TIMEOUT, ["compose", "doc.md"], ["CLAUDINE_STEP_TIMEOUT" => "5m"], Expect::Refused(TIMEOUT);
        an_environment_timeout_of_zero_proves_nothing:
            DELETES_TIMEOUT, ["compose", "doc.md"], ["CLAUDINE_TIMEOUT" => "0s"], Expect::NotChecked("interactive timeout", Live::Launches);
    }
}

/// R7-F3.3: a sequence task's timeout at its launch boundary.
mod task_timeout {
    use super::*;

    rows! {
        literal_timeout:
            task!("---\nagent: goose\ninteractive: true\ntimeout: 5m\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        literal_step_timeout:
            task!("---\nagent: goose\ninteractive: true\nstep_timeout: 5m\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        interpolated_timeout:
            task!("---\nagent: goose\ninteractive: true\nduration: 5m\ntimeout: \"{{ duration }}\"\n---\nDo it.\n"),
            ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        interpolated_step_timeout:
            task!("---\nagent: goose\ninteractive: true\nduration: 5m\nstep_timeout: \"{{ duration }}\"\n---\nDo it.\n"),
            ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        defaulted_timeout:
            task!("---\nagent: goose\ninteractive: true\n$schema:\n  timeout: string(default(5m))\n---\nDo it.\n"),
            ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        defaulted_step_timeout:
            task!("---\nagent: goose\ninteractive: true\n$schema:\n  step_timeout: string(default(5m))\n---\nDo it.\n"),
            ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        // The task's own `initialize` edits the file on disk; the launch
        // keeps the timeout it loaded.
        its_own_initialize_deleting_the_timeout_keeps_the_conflict:
            task!("---\nagent: goose\ninteractive: true\ntimeout: 5m\ninitialize:\n  - delete_frontmatter: [child.md, timeout]\n---\nDo it.\n"),
            ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        absent_timeout_launches:
            task!("---\nagent: goose\ninteractive: true\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::Clean;
    }
}

/// R7-F3.4: a session mode from a schema default or an interpolation.
mod session_mode {
    use super::*;

    const DEFAULT_TRUE: &str = "---\nagent: opencode\n$schema:\n  interactive: boolean(default(true))\n---\nDo it.\n";
    const DEFAULT_FALSE: &str = "---\nagent: opencode\n$schema:\n  interactive: boolean(default(false))\n---\nDo it.\n";

    rows! {
        a_task_defaulted_interactive_needs_no_model:
            task!(DEFAULT_TRUE), ["sequence", "seq.yaml"], [], Expect::Clean;
        a_task_defaulted_non_interactive_needs_a_model:
            task!(DEFAULT_FALSE), ["sequence", "seq.yaml"], [], Expect::Refused(MODEL);
        a_task_interpolated_interactive_needs_no_model:
            task!("---\nagent: opencode\nchat: true\ninteractive: \"{{ chat }}\"\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::Clean;
        a_task_interpolated_non_interactive_needs_a_model:
            task!("---\nagent: opencode\nchat: false\ninteractive: \"{{ chat }}\"\n---\nDo it.\n"),
            ["sequence", "seq.yaml"], [], Expect::Refused(MODEL);
        a_compose_defaulted_interactive_needs_no_model:
            doc!(DEFAULT_TRUE), ["compose", "doc.md"], [], Expect::Clean;
        a_compose_defaulted_non_interactive_needs_a_model:
            doc!(DEFAULT_FALSE), ["compose", "doc.md"], [], Expect::Refused(MODEL);
        a_task_defaulted_interactive_with_a_timeout_is_refused:
            task!("---\nagent: goose\ntimeout: 5m\n$schema:\n  interactive: boolean(default(true))\n---\nDo it.\n"),
            ["sequence", "seq.yaml"], [], Expect::Refused(TIMEOUT);
        a_compose_defaulted_interactive_with_a_timeout_is_refused:
            doc!("---\nagent: goose\ntimeout: 5m\n$schema:\n  interactive: boolean(default(true))\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
        // The explicit mode overrides keep their precedence over a default.
        the_no_interactive_flag_overrides_a_default:
            task!(DEFAULT_TRUE), ["sequence", "seq.yaml", "--no-interactive"], [], Expect::Refused(MODEL);
        a_setter_overrides_a_default:
            doc!(DEFAULT_TRUE), ["compose", "doc.md", "interactive=false"], [], Expect::Refused(MODEL);
        a_with_value_overrides_a_default:
            &[
                ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n    with:\n      interactive: false\n"),
                ("child.md", DEFAULT_TRUE),
            ],
            ["sequence", "seq.yaml"], [], Expect::Refused(MODEL);
    }
}

/// R7-F3.5: the harness's duration verdicts, at the field they refuse.
mod durations {
    use super::*;

    macro_rules! shapes {
        ($($key:ident),*) => {$(
            mod $key {
                use super::super::*;

                const KEY: &str = stringify!($key);

                fn doc(value: &str) -> String {
                    format!("---\nagent: goose\n{KEY}: {value}\n---\nB.\n")
                }

                fn at(name: &str, text: &str, expect: Expect) {
                    cell(&format!("{KEY}-{name}"), &[("doc.md", text)], &["compose", "doc.md"], &[], expect);
                }

                #[test]
                fn invalid_literal() { at("invalid", &doc("banana"), Expect::RefusedAt(DURATION, 3)); }
                #[test]
                fn null() { at("null", &doc("null"), Expect::RefusedAt(SCHEMA_TYPE, 3)); }
                #[test]
                fn bare_null() { at("bare", &doc(""), Expect::RefusedAt(SCHEMA_TYPE, 3)); }
                #[test]
                fn empty_string() { at("empty", &doc("\"\""), Expect::RefusedAt(SCHEMA, 3)); }
                #[test]
                fn wrong_type() { at("number", &doc("5"), Expect::RefusedAt(SCHEMA_TYPE, 3)); }
                #[test]
                fn zero() { at("zero", &doc("0s"), Expect::RefusedAt(DURATION, 3)); }
                #[test]
                fn expression_of_the_wrong_type() { at("expr-number", &doc("\"{{ 1 + 1 }}\""), Expect::RefusedAt(SCHEMA_TYPE, 3)); }
                #[test]
                fn expression_of_an_invalid_duration() {
                    at("expr-invalid", &format!("---\nagent: goose\nvalue: banana\n{KEY}: \"{{{{ value }}}}\"\n---\nB.\n"), Expect::RefusedAt(DURATION, 4));
                }
                #[test]
                fn valid_launches() { at("valid", &doc("5m"), Expect::Clean); }
            }
        )*};
    }

    shapes!(timeout, step_timeout, timeout_warn, step_timeout_warn);

    fn pair(first: (&str, &str), second: (&str, &str)) -> String {
        format!("---\nagent: goose\n{}: {}\n{}: {}\n---\nB.\n", first.0, first.1, second.0, second.1)
    }

    macro_rules! pairs {
        ($($name:ident: $first:expr, $second:expr, $expect:expr;)*) => {$(
            #[test]
            fn $name() {
                cell(stringify!($name), &[("doc.md", &pair($first, $second))], &["compose", "doc.md"], &[], $expect);
            }
        )*};
    }

    pairs! {
        a_warning_equal_to_its_timeout: ("timeout", "5m"), ("timeout_warn", "5m"), Expect::RefusedAt(DURATION, 4);
        a_warning_past_its_timeout: ("timeout_warn", "6m"), ("timeout", "5m"), Expect::RefusedAt(DURATION, 3);
        a_step_warning_equal_to_its_step_timeout: ("step_timeout", "5m"), ("step_timeout_warn", "5m"), Expect::RefusedAt(DURATION, 4);
        a_step_warning_past_its_step_timeout: ("step_timeout_warn", "6m"), ("step_timeout", "5m"), Expect::RefusedAt(DURATION, 3);
        a_step_timeout_past_the_timeout: ("timeout", "5m"), ("step_timeout", "6m"), Expect::RefusedAt(DURATION, 4);
        a_warning_below_its_timeout_launches: ("timeout", "5m"), ("timeout_warn", "4m"), Expect::Clean;
        a_step_warning_below_its_step_timeout_launches: ("step_timeout", "5m"), ("step_timeout_warn", "4m"), Expect::Clean;
    }

    rows! {
        an_environment_timeout_of_zero_launches:
            doc!("---\nagent: goose\n---\nB.\n"), ["compose", "doc.md"], ["CLAUDINE_TIMEOUT" => "0s"], Expect::Clean;
        an_invalid_environment_timeout_is_ignored:
            doc!("---\nagent: goose\n---\nB.\n"), ["compose", "doc.md"], ["CLAUDINE_TIMEOUT" => "banana"], Expect::Clean;
        inline_invalid_timeout:
            doc!("---\nagent: goose\nprompt: Hi.\ntimeout: banana\n---\n"), ["inline-compose", "doc.md"], [], Expect::RefusedAt(DURATION, 4);
        inline_invalid_step_timeout:
            doc!("---\nagent: goose\nprompt: Hi.\nstep_timeout: banana\n---\n"), ["inline-compose", "doc.md"], [], Expect::RefusedAt(DURATION, 4);
        task_invalid_timeout:
            task!("---\nagent: goose\ntimeout: banana\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::RefusedAt(DURATION, 3);
        task_invalid_step_timeout:
            task!("---\nagent: goose\nstep_timeout: banana\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::RefusedAt(DURATION, 3);
        task_valid_timeout_launches:
            task!("---\nagent: goose\ntimeout: 5m\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::Clean;
    }
}

/// R7-F3.6: a sequence root's own `interactive: true` is refused before any
/// task, whatever its tasks' modes.
mod earlier_values {
    use super::*;

    rows! {
        a_sequence_root_interactive_is_refused:
            &[
                ("seq.yaml", "kind: sequence\ninteractive: true\nsequence:\n  - name: child\n    prompt: child.md\n"),
                ("child.md", "---\nagent: goose\ninteractive: false\n---\nDo it.\n"),
            ],
            ["sequence", "seq.yaml"], [], Expect::Refused("sequence/not-allowed");
    }
}

/// R7-F3.S1: the other Claudine controls the launch judges before it
/// starts the provider, from the prepared values.
mod controls {
    use super::*;

    rows! {
        literal_exit_expressions:
            doc!("---\nagent: goose\nexit_expressions: 5\n---\nB.\n"), ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 3);
        an_exit_expression_beside_a_number:
            doc!("---\nagent: goose\nexit_expressions:\n  - pattern: done\n  - 5\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA_TYPE, 5);
        literal_mode:
            doc!("---\nagent: goose\nmode: true\n---\nB.\n"), ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 3);
        interpolated_mode:
            doc!("---\nagent: goose\nchoice: true\nmode: \"{{ choice }}\"\n---\nB.\n"), ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 4);
        interpolated_exit_expressions:
            doc!("---\nagent: goose\nrules: 5\nexit_expressions: \"{{ rules }}\"\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 4);
        guard_settings_below_its_minimum:
            doc!("---\nagent: goose\nguard_settings:\n  volume:\n    max_lines: -1\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 5);
        description_as_a_list:
            doc!("---\nagent: goose\ndescription: [a]\n---\nB.\n"), ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA_TYPE, 3);
        lifecycle_operand:
            doc!("---\nagent: goose\nstart:\n  - length:\n      - true\n---\nB.\n"), ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA_TYPE, 5);
        valid_controls_launch:
            doc!("---\nagent: goose\nmode: append\ndescription: d\nexit_expressions:\n  - pattern: done\n    scope: goose\nguard_settings:\n  volume:\n    max_lines: 10\nstart:\n  - set: { a: 1 }\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::Clean;
        inline_literal_exit_expressions:
            doc!("---\nagent: goose\nprompt: Hi.\nexit_expressions: 5\n---\n"), ["inline-compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 4);
        inline_interpolated_mode:
            doc!("---\nagent: goose\nprompt: Hi.\nchoice: true\nmode: \"{{ choice }}\"\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 5);
        task_literal_exit_expressions:
            task!("---\nagent: goose\nexit_expressions: 5\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::RefusedAt(SCHEMA, 3);
        task_interpolated_mode:
            task!("---\nagent: goose\nchoice: true\nmode: \"{{ choice }}\"\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::RefusedAt(SCHEMA, 4);
        task_valid_mode_launches:
            task!("---\nagent: goose\nmode: replace\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::Clean;
        a_with_value_is_judged:
            &[
                ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n    with:\n      mode: true\n"),
                ("child.md", "---\nagent: goose\nmode: append\n---\nDo it.\n"),
            ],
            ["sequence", "seq.yaml"], [], Expect::Refused(SCHEMA);
        rewriting_an_invalid_mode_is_not_checked:
            doc!("---\nagent: goose\nmode: true\ninitialize:\n  - set_frontmatter: [doc.md, mode, append]\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::NotChecked("launch control `mode`", Live::Launches);
        rewriting_to_an_invalid_mode_is_not_checked:
            doc!("---\nagent: goose\ninitialize:\n  - set_frontmatter: [doc.md, mode, prepend]\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::NotChecked("launch control `mode`", Live::Refuses);
        rewriting_another_documents_mode_keeps_the_verdict:
            &[
                ("doc.md", "---\nagent: goose\nmode: true\ninitialize:\n  - set_frontmatter: [other.md, mode, append]\n---\nB.\n"),
                ("other.md", "---\nmode: true\n---\n"),
            ],
            ["compose", "doc.md"], [], Expect::RefusedAt(SCHEMA, 3);
    }
}

mod failed_preview {
    use super::*;

    #[test]
    fn an_early_hint_and_other_controls_have_separate_verdicts() {
        let fixture = staged("hint-beside-control", doc!("---\nagent: goose\nyolo: 5\nmode: true\n---\n{{ 3 / 0 }}\n"));
        let run = command(&fixture, &[]).args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
        let envelope: Value = serde_json::from_slice(&run.stdout).unwrap();
        let errors: Vec<_> = envelope["diagnostics"].as_array().unwrap().iter()
            .filter(|row| row["severity"] == "error").collect();
        assert_eq!(run.status.code(), Some(2), "{envelope:#}");
        assert_eq!(launches(&fixture), 0);
        assert_eq!(errors.len(), 3, "{envelope:#}");
        for (key, line) in [("/mode", 4), ("/yolo", 3)] {
            let matching: Vec<_> = errors.iter()
                .filter(|row| row["detail"]["property"] == key)
                .collect();
            assert_eq!(matching.len(), 1, "{envelope:#}");
            assert_eq!(matching[0]["location"]["line"], line, "{envelope:#}");
        }
        assert_eq!(errors.iter().filter(|row| row["code"] == EVALUATION).count(), 1, "{envelope:#}");
    }

    #[test]
    fn failed_previews_of_the_same_prompt_keep_each_tasks_schema_finding() {
        let fixture = staged("each-early-verdict", &[
            ("seq.yaml", "kind: sequence\nsequence:\n  - name: first\n    prompt: ./child.md\n  - name: second\n    prompt: ./child.md\n"),
            ("child.md", "---\nagent: goose\nmode: true\n---\n{{ 3 / 0 }}\n"),
        ]);
        let run = command(&fixture, &[]).args(["sequence", "seq.yaml", "--dry-run", "--json"]).output().unwrap();
        let envelope: Value = serde_json::from_slice(&run.stdout).unwrap();
        assert_eq!(run.status.code(), Some(2), "{envelope:#}");
        assert_eq!(launches(&fixture), 0);
        assert_eq!(envelope["summary"]["errors"], 4, "{envelope:#}");
        for (code, line) in [(SCHEMA, 3), (EVALUATION, 5)] {
            let rows: Vec<_> = envelope["diagnostics"].as_array().unwrap().iter()
                .filter(|row| row["code"] == code)
                .map(|row| (&row["trail"][0]["label"], &row["location"]["line"]))
                .collect();
            assert_eq!(rows, [(&Value::from("first"), &Value::from(line)), (&Value::from("second"), &Value::from(line))], "{envelope:#}");
        }
    }

    rows! {
        direct_literal_mode:
            doc!("---\nagent: goose\nmode: true\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(SCHEMA, Some(3)), (EVALUATION, Some(5))], Some("/mode"));
        inline_literal_mode:
            doc!("---\nagent: goose\nmode: true\nprompt: '{{ 3 / 0 }}'\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::Independent(&[(SCHEMA, Some(3)), (EVALUATION, Some(4))], Some("/mode"));
        chained_task_literal_mode:
            task!("---\nagent: goose\nmode: true\n---\n{{ 3 / 0 }}\n"),
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(SCHEMA, Some(3)), (EVALUATION, Some(5))], Some("/mode"));
        inline_task_literal_mode:
            task!("---\nagent: goose\nmode: true\nprompt: '{{ 3 / 0 }}'\n---\n"),
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(SCHEMA, Some(3)), (EVALUATION, Some(4))], None);
        valid_mode_and_broken_body:
            doc!("---\nagent: goose\nmode: append\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(EVALUATION, Some(5))], None);
        authored_schema_owns_its_override:
            doc!("---\nagent: goose\n$schema: { mode: boolean }\nmode: true\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(EVALUATION, Some(6))], None);
        caller_mode_is_used:
            doc!("---\nagent: goose\nmode: append\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md", "mode=true"], [], Expect::Independent(&[(SCHEMA, None), (EVALUATION, Some(5))], None);
        caller_mode_replaces_authored_value:
            doc!("---\nagent: goose\nmode: true\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md", "mode=append"], [], Expect::Independent(&[(EVALUATION, Some(5))], None);
        with_mode_is_used:
            &[
                ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n    with:\n      mode: true\n"),
                ("child.md", "---\nagent: goose\nmode: append\n---\n{{ 3 / 0 }}\n"),
            ],
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(SCHEMA, Some(6)), (EVALUATION, Some(5))], Some("/mode"));
        with_mode_is_located_in_the_selected_data_row:
            &[
                ("seq.yaml", "sequence: './data.yaml -> rows'\n"),
                ("data.yaml", "rows:\n  - name: child\n    prompt: child.md\n    with:\n      mode: true\n"),
                ("child.md", "---\nagent: goose\nmode: append\n---\n{{ 3 / 0 }}\n"),
            ],
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(SCHEMA, Some(5)), (EVALUATION, Some(5))], Some("/mode"));
        known_independent_controls:
            doc!("---\nagent: goose\nmode: true\nstep_timeout_warn: true\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(SCHEMA, Some(3)), (SCHEMA_TYPE, Some(4)), (EVALUATION, Some(6))], Some("/mode"));
        pending_control:
            doc!("---\nagent: goose\nmode: '{{ outcome }}'\noutcome: append\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::PendingControl("mode", 6);
        initializer_rewrites_control:
            doc!("---\nagent: goose\nmode: true\ninitialize:\n  - set_frontmatter: [doc.md, mode, append]\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::PendingControl("mode", 7);
        harness_parser_remains_independent:
            doc!("---\nagent: goose\nstep_timeout_warn: banana\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(DURATION, Some(3)), (EVALUATION, Some(5))], None);
        guard_reader_remains_independent:
            doc!("---\nagent: goose\nexit_expressions:\n  - patterns: []\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(GUARD, Some(3)), (EVALUATION, Some(6))], None);
        interactivity_remains_independent:
            doc!("---\nagent: goose\ninteractive: true\ntimeout: 5m\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(TIMEOUT, Some(4)), (EVALUATION, Some(6))], None);
        model_requirement_remains_independent:
            doc!("---\nagent: opencode\n---\n{{ 3 / 0 }}\n"),
            ["compose", "doc.md"], [], Expect::Independent(&[(MODEL, Some(2)), (EVALUATION, Some(4))], None);
        root_body_owner:
            doc!("---\nagent: goose\nmode: true\nsequence:\n  - name: body\n---\n{{ 3 / 0 }}\n"),
            ["sequence", "doc.md"], [], Expect::Owner("doc.md", 3);
        explicit_step_root_owner:
            &[
                ("seq.md", "---\nagent: goose\nmode: true\nsequence: ./steps.yaml\n---\n{{ 3 / 0 }}\n"),
                ("steps.yaml", "sequence:\n  - name: child\n    prompt: child.md\n"),
                ("child.md", "---\nagent: goose\n---\nBody.\n"),
            ],
            ["sequence", "seq.md"], [], Expect::Owner("seq.md", 3);
        root_owner_does_not_hide_its_childs_schema_refusal:
            &[
                ("seq.yaml", "kind: sequence\nagent: goose\nmode: true\nsequence:\n  - name: child\n    prompt: child.md\n"),
                ("child.md", "---\nagent: goose\nmode: true\n---\n{{ 3 / 0 }}\n"),
            ],
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(SCHEMA, Some(3)), (SCHEMA, Some(3))], Some("/mode"));
        nested_body_keeps_its_schema_and_preview_errors:
            &[
                ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: nested\n    sequence: child.md\n"),
                ("child.md", "---\nagent: goose\nmode: true\nsequence:\n  - name: body\n---\n{{ 3 / 0 }}\n"),
            ],
            ["sequence", "seq.yaml"], [], Expect::Independent(&[(EVALUATION, Some(7)), (SCHEMA, Some(3))], None);
        fixed_root_owner_reaches_the_body:
            doc!("---\nagent: goose\nmode: append\nsequence:\n  - name: body\n---\n{{ 3 / 0 }}\n"),
            ["sequence", "doc.md"], [], Expect::Independent(&[(EVALUATION, Some(7))], None);
    }
}

mod defaults_after_preview_failure {
    use super::*;

    const INTERACTIVE: &str = "$schema:\n  interactive: boolean(default(true))\n";
    const BAD: &str = "{{ 2 / 0 }}";
    const GOOD: &str = "Do it.";
    const TAIL: &str = "agent/unsupported";

    fn document(agent: &str, settings: &str, inline: bool, prompt: &str) -> String {
        if inline {
            format!("---\nagent: {agent}\n{settings}prompt: '{prompt}'\n---\n")
        } else {
            format!("---\nagent: {agent}\n{settings}---\n{prompt}\n")
        }
    }

    fn dry(name: &str, files: &[(&str, &str)], args: &[&str], expected: &[&str]) -> Value {
        let fixture = staged(name, files);
        let run = command(&fixture, &[]).args(args).args(["--dry-run", "--json"]).output().unwrap();
        let report: Value = serde_json::from_slice(&run.stdout).unwrap();
        let mut codes: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
            .filter(|row| row["severity"] == "error")
            .map(|row| row["code"].as_str().unwrap()).collect();
        codes.sort_unstable();
        let mut expected = expected.to_vec();
        expected.sort_unstable();
        assert_eq!(codes, expected, "{report:#}");
        assert_eq!(run.status.code(), Some(if expected.is_empty() { 0 } else { 2 }), "{report:#}");
        assert_eq!(launches(&fixture), 0);
        report
    }

    macro_rules! prompts {
        ($($name:ident: $agent:literal, $settings:expr, $inline:expr, $prompt:expr, $route:ident, [$($flag:expr),*], [$($code:expr),*];)*) => {$(
            #[test]
            fn $name() {
                let prompt = document($agent, $settings, $inline, $prompt);
                let (files, mut args) = attach!($route, prompt.as_str(), $inline);
                args.extend_from_slice(&[$($flag),*]);
                dry(stringify!($name), &files, &args, &[$($code),*]);
            }
        )*};
    }

    macro_rules! attach {
        (direct, $prompt:expr, $inline:expr) => {
            (vec![("doc.md", $prompt)], vec![if $inline { "inline-compose" } else { "compose" }, "doc.md"])
        };
        (referenced, $prompt:expr, $inline:expr) => {
            (task!($prompt).to_vec(), vec!["sequence", "seq.yaml"])
        };
    }

    prompts! {
        direct_default_bad: "opencode", INTERACTIVE, false, BAD, direct, [], [EVALUATION];
        direct_default_good: "opencode", INTERACTIVE, false, GOOD, direct, [], [];
        direct_literal_bad: "opencode", "interactive: true\n", false, BAD, direct, [], [EVALUATION];
        direct_literal_good: "opencode", "interactive: true\n", false, GOOD, direct, [], [];
        direct_absent_bad: "opencode", "", false, BAD, direct, [], [EVALUATION, MODEL];
        direct_absent_good: "opencode", "", false, GOOD, direct, [], [MODEL];
        direct_null_default_bad: "opencode", "interactive: null\n$schema:\n  interactive: boolean(default(true))\n",
            false, BAD, direct, [], [EVALUATION];
        referenced_default_bad: "opencode", INTERACTIVE, false, BAD, referenced, [], [EVALUATION];
        referenced_default_good: "opencode", INTERACTIVE, false, GOOD, referenced, [], [];
        referenced_literal_bad: "opencode", "interactive: true\n", false, BAD, referenced, [], [EVALUATION];
        referenced_literal_good: "opencode", "interactive: true\n", false, GOOD, referenced, [], [];
        referenced_absent_bad: "opencode", "", false, BAD, referenced, [], [EVALUATION, MODEL];
        referenced_absent_good: "opencode", "", false, GOOD, referenced, [], [MODEL];
        direct_default_flag_bad: "opencode", INTERACTIVE, false, BAD, direct, ["--no-interactive"], [EVALUATION, MODEL];
        direct_default_setter_bad: "opencode", INTERACTIVE, false, BAD, direct, ["interactive=false"], [EVALUATION, MODEL];
        direct_inline_bad: "goose", concat!("timeout: 5m\n", "$schema:\n  interactive: boolean(default(true))\n"),
            true, BAD, direct, [], [EVALUATION, INLINE_UNSUPPORTED, TIMEOUT];
        direct_inline_good: "goose", concat!("timeout: 5m\n", "$schema:\n  interactive: boolean(default(true))\n"),
            true, GOOD, direct, [], [INLINE_UNSUPPORTED, TIMEOUT];
        referenced_inline_bad: "goose", concat!("timeout: 5m\n", "$schema:\n  interactive: boolean(default(true))\n"),
            true, BAD, referenced, [], [EVALUATION, INLINE_UNSUPPORTED, TIMEOUT];
        referenced_inline_good: "goose", concat!("timeout: 5m\n", "$schema:\n  interactive: boolean(default(true))\n"),
            true, GOOD, referenced, [], [INLINE_UNSUPPORTED, TIMEOUT];
        direct_timeout_bad: "codex", "$schema:\n  timeout: string(default(5m))\n",
            false, BAD, direct, ["--interactive"], [EVALUATION, TIMEOUT];
        direct_timeout_good: "codex", "$schema:\n  timeout: string(default(5m))\n",
            false, GOOD, direct, ["--interactive"], [TIMEOUT];
        inline_timeout_bad: "codex", "$schema:\n  step_timeout: string(default(5m))\n",
            true, BAD, direct, ["--interactive"], [EVALUATION, TIMEOUT];
        inline_timeout_good: "codex", "$schema:\n  step_timeout: string(default(5m))\n",
            true, GOOD, direct, ["--interactive"], [TIMEOUT];
        referenced_timeout_bad: "codex", "$schema:\n  step_timeout: string(default(5m))\n",
            false, BAD, referenced, ["--interactive"], [EVALUATION, TIMEOUT];
        referenced_timeout_good: "codex", "$schema:\n  step_timeout: string(default(5m))\n",
            false, GOOD, referenced, ["--interactive"], [TIMEOUT];
        referenced_inline_timeout_bad: "codex", "$schema:\n  timeout: string(default(5m))\n",
            true, BAD, referenced, ["--interactive"], [EVALUATION, TIMEOUT];
        bad_duration: "codex", "$schema:\n  timeout: string(default(banana))\n",
            false, BAD, direct, [], [EVALUATION, DURATION];
        bad_warning_pair: "codex", "$schema:\n  timeout: string(default(5m))\n  timeout_warn: string(default(6m))\n",
            false, BAD, direct, [], [EVALUATION, DURATION];
        bad_step_warning_pair: "codex", "$schema:\n  step_timeout: string(default(5m))\n  step_timeout_warn: string(default(6m))\n",
            false, BAD, direct, [], [EVALUATION, DURATION];
        defaulted_guard: "goose", "$schema:\n  exit_expressions: 'unknown(default([{\"patterns\":[]}]))'\n",
            false, BAD, direct, [], [EVALUATION, GUARD];
        defaulted_guard_good: "goose", "$schema:\n  exit_expressions: 'unknown(default([{\"patterns\":[]}]))'\n",
            false, GOOD, direct, [], [GUARD];
        defaulted_guard_settings: "goose", "$schema:\n  guard_settings: 'unknown(default({\"posture\":\"strict\"}))'\n",
            false, BAD, direct, [], [EVALUATION, "config/malformed"];
        // Claude keeps the implicit argument eligible through ownership.
        // The resolved Codex provider checks the selected command path.
        direct_interactive_tail_bad: "[codex, claude]", INTERACTIVE, false, BAD, direct, ["--output-last-message"], [EVALUATION];
        direct_interactive_tail_good: "[codex, claude]", INTERACTIVE, false, GOOD, direct, ["--output-last-message"], [];
        direct_noninteractive_tail_bad: "[codex, claude]", "", false, BAD, direct, ["--output-last-message"], [EVALUATION, TAIL];
        sequence_tail_bad: "codex", INTERACTIVE, false, BAD, referenced, ["--output-last-message"], [EVALUATION, TAIL];
    }

    fn body(name: &str, settings: &str, prompt: &str, nested: bool, agent: &str, flags: &[&str], expected: &[&str]) {
        let document = document(agent, &format!("{settings}sequence:\n  - name: body\n"), false, prompt);
        let root = "kind: sequence\nsequence:\n  - name: nested\n    sequence: child.md\n";
        let files = if nested { vec![("seq.yaml", root), ("child.md", document.as_str())] } else { vec![("seq.md", document.as_str())] };
        let mut args = vec!["sequence", files[0].0];
        args.extend_from_slice(flags);
        dry(name, &files, &args, expected);
    }

    macro_rules! bodies {
        ($($name:ident: $settings:expr, $prompt:expr, $nested:expr, $agent:literal, [$($flag:expr),*], [$($code:expr),*];)*) => {$(
            #[test]
            fn $name() {
                body(stringify!($name), $settings, $prompt, $nested, $agent, &[$($flag),*], &[$($code),*]);
            }
        )*};
    }

    bodies! {
        root_body_default_bad: INTERACTIVE, BAD, false, "opencode", [], [EVALUATION];
        root_body_default_good: INTERACTIVE, GOOD, false, "opencode", [], [];
        nested_body_default_bad: INTERACTIVE, BAD, true, "opencode", [], [EVALUATION];
        nested_body_default_good: INTERACTIVE, GOOD, true, "opencode", [], [];
        root_body_timeout_bad: "$schema:\n  timeout: string(default(5m))\n", BAD, false, "codex", ["--interactive"], [EVALUATION, TIMEOUT];
        root_body_timeout_good: "$schema:\n  timeout: string(default(5m))\n", GOOD, false, "codex", ["--interactive"], [TIMEOUT];
        nested_body_timeout_bad: "$schema:\n  step_timeout: string(default(5m))\n", BAD, true, "codex", ["--interactive"], [EVALUATION, TIMEOUT];
        nested_body_timeout_good: "$schema:\n  step_timeout: string(default(5m))\n", GOOD, true, "codex", ["--interactive"], [TIMEOUT];
    }

    fn unchecked(report: &Value, check: &str) {
        assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| {
            row["code"] == "dm.check.not_checked"
                && row["message"].as_str().unwrap().starts_with(&format!("not checked: {check} ("))
        }), "{report:#}");
    }

    #[test]
    fn unresolved_schema_leaves_the_model_requirement_unchecked() {
        let prompt = document("opencode", "$schema: ./missing.yaml\n", false, BAD);
        let report = dry("unresolved-session", doc!(&prompt), &["compose", "doc.md"], &["schema/missing-file"]);
        unchecked(&report, "model requirement");
    }

    #[test]
    fn unresolved_schema_leaves_an_entrypoint_dependent_tail_unchecked() {
        let prompt = document("[codex, claude]", "$schema: ./missing.yaml\n", false, BAD);
        let report = dry("unresolved-tail", doc!(&prompt), &["compose", "doc.md", "--output-last-message"],
            &["schema/missing-file"]);
        unchecked(&report, "provider arguments");
    }

    #[test]
    fn a_flag_and_a_literal_timeout_stand_beside_an_unavailable_schema() {
        let prompt = document("codex", "$schema: ./missing.yaml\ntimeout: 5m\n", false, BAD);
        dry("unresolved-duration-flag", doc!(&prompt), &["compose", "doc.md", "--interactive"],
            &["schema/missing-file", TIMEOUT]);
    }

    #[test]
    fn a_root_probe_has_no_timeout_check_of_its_own() {
        let files = [
            ("seq.yaml", "kind: sequence\n$schema:\n  timeout: string(default(5m))\nprompt: '{{ 2 / 0 }}'\nsequence:\n  - name: child\n    prompt: child.md\n"),
            ("child.md", "---\nagent: codex\n---\nDo it.\n"),
        ];
        dry("root-probe-no-launch-defaults", &files, &["sequence", "seq.yaml", "--interactive"], &[EVALUATION]);
    }

    #[test]
    fn a_missing_required_mode_leaves_model_eligibility_unchecked() {
        let prompt = document("opencode", "$schema:\n  interactive: boolean(required)\n", false, BAD);
        let report = dry("required-session", doc!(&prompt), &["compose", "doc.md"],
            &["parameters/missing", EVALUATION]);
        unchecked(&report, "model requirement");
    }

    #[test]
    fn a_malformed_interactive_hint_does_not_choose_non_interactive_mode() {
        let prompt = document("opencode", "interactive: 5\n", false, BAD);
        let report = dry("malformed-session", task!(prompt.as_str()), &["sequence", "seq.yaml"], &[SCHEMA_TYPE, EVALUATION]);
        unchecked(&report, "model requirement");
    }

    #[test]
    fn a_tasks_with_value_wins_over_the_default_after_a_failed_preview() {
        let prompt = document("opencode", INTERACTIVE, false, BAD);
        let files = [
            ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n    with:\n      interactive: false\n"),
            ("child.md", prompt.as_str()),
        ];
        dry("with-session", &files, &["sequence", "seq.yaml"], &[EVALUATION, MODEL]);
    }
}

/// R7-F3.S1: the runaway guards' reader refuses an `exit_expressions` rule
/// the schema accepts, where it is written.
mod guards {
    use super::*;

    rows! {
        no_pattern:
            doc!("---\nagent: goose\nexit_expressions:\n  - patterns: []\n---\nB.\n"), ["compose", "doc.md"], [], Expect::RefusedAt(GUARD, 3);
        unknown_scope_agent:
            doc!("---\nagent: goose\nexit_expressions:\n  - pattern: done\n    scope: bogus\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(GUARD, 3);
        invalid_regex:
            doc!("---\nagent: goose\nexit_expressions:\n  - pattern: \"(\"\n    kind: regex\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt("config/malformed", 3);
        interpolated_unknown_scope_agent:
            doc!("---\nagent: goose\nwho: bogus\nexit_expressions:\n  - pattern: done\n    scope: \"{{ who }}\"\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::RefusedAt(GUARD, 4);
        a_literal_pattern_need_not_be_a_regex:
            doc!("---\nagent: goose\nexit_expressions:\n  - pattern: \"(\"\n---\nB.\n"), ["compose", "doc.md"], [], Expect::Clean;
        inline_no_pattern:
            doc!("---\nagent: goose\nprompt: Hi.\nexit_expressions:\n  - patterns: []\n---\n"),
            ["inline-compose", "doc.md"], [], Expect::RefusedAt(GUARD, 4);
        task_no_pattern:
            task!("---\nagent: goose\nexit_expressions:\n  - patterns: []\n---\nDo it.\n"), ["sequence", "seq.yaml"], [], Expect::RefusedAt(GUARD, 3);
        rewriting_the_rules_is_not_checked:
            doc!("---\nagent: goose\nexit_expressions:\n  - patterns: []\ninitialize:\n  - delete_frontmatter: [doc.md, exit_expressions]\n---\nB.\n"),
            ["compose", "doc.md"], [], Expect::NotChecked("launch control `exit_expressions`", Live::Launches);
    }
}

/// R7-F3.S6: `compose` reads the session-mode, yolo, and provider hints as
/// the document writes them before any setter, so a hint of the wrong type
/// refuses the run even when a setter replaces it.
mod raw_hints {
    use super::*;

    /// R7-F3.S7: the dry run's one row for a selection hint of the wrong
    /// type is what the real run refuses with first. `compose`'s launch
    /// check and a task's barrier judge the schema before any hint is read,
    /// so a literal the schema refuses is that verdict at its key; a
    /// template the check leaves for composition is the hint's own refusal,
    /// read from the raw text (`it is string`) by `compose` and from the
    /// composed value (`it is number`) by a task. `dry` is the dry run's one
    /// error code, located at `line` when given; `live` is the real run's
    /// code (`compose` writes its diagnostic snapshot); both name `says`.
    fn paired(name: &str, files: &[(&str, &str)], args: &[&str], dry: &str, line: Option<usize>, live: Option<&str>, says: &str) {
        let flat = |text: &str| text.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
        let fixture = staged(&format!("{name}-dry"), files);
        let output = command(&fixture, &[]).args(args).args(["--dry-run", "--json"]).output().unwrap();
        let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
        let errors: Vec<&Value> =
            envelope["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
        let codes: Vec<&str> = errors.iter().filter_map(|row| row["code"].as_str()).collect();
        assert_eq!((output.status.code(), codes.as_slice()), (Some(2), &[dry][..]), "{envelope:#}");
        if let Some((property, reason)) = says.strip_prefix('/').and_then(|says| says.split_once(": ")) {
            assert_eq!(errors[0]["detail"]["property"], format!("/{property}"), "{envelope:#}");
            assert!(errors[0]["message"].as_str().unwrap().contains(reason), "{envelope:#}");
        } else {
            assert!(errors[0]["message"].as_str().unwrap().contains(says), "{envelope:#}");
        }
        if let Some(line) = line {
            assert_eq!(errors[0]["location"]["line"], line, "{envelope:#}");
        }

        let real = staged(&format!("{name}-real"), files);
        let snapshot = real.cwd().join("diagnostic.json");
        let run = command(&real, &[]).args(args).env("CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT", &snapshot).output().unwrap();
        let stderr = flat(&String::from_utf8_lossy(&run.stderr));
        assert_eq!((run.status.code(), launches(&real)), (Some(1), 0), "{stderr}");
        if let Some((property, message)) = says.strip_prefix('/').and_then(|says| says.split_once(": ")) {
            assert!(stderr.contains(&format!("property: /{property}")), "`{property}`:\n{stderr}");
            assert!(stderr.contains(message), "`{message}`:\n{stderr}");
        } else {
            assert!(stderr.contains(says), "`{says}`:\n{stderr}");
        }
        if let Some(live) = live {
            let selected: Value = serde_json::from_slice(&fs::read(&snapshot).unwrap()).unwrap();
            assert_eq!(selected["code"], live, "{stderr}");
        }
    }

    macro_rules! pairs {
        ($($name:ident: $files:expr, [$($arg:expr),*], $dry:expr, $line:expr, $live:expr, $says:expr;)*) => {$(
            #[test]
            fn $name() {
                paired(stringify!($name), $files, &[$($arg),*], $dry, $line, $live, $says);
            }
        )*};
    }

    const FAILED: &str = "parameters/invalid-type";
    const NATIVE_FAILED: &str = "composition.failed";
    const NATIVE_SCHEMA: &str = "composition.schema_validation";

    pairs! {
        a_literal_yolo_of_the_wrong_type_is_the_schema_verdict:
            doc!("---\nagent: goose\nyolo: 5\n---\nB.\n"), ["compose", "doc.md"],
            SCHEMA_TYPE, Some(3), Some(NATIVE_SCHEMA), "/yolo: 5 is not of type \"boolean\"";
        a_literal_interactive_of_the_wrong_type_is_the_schema_verdict:
            doc!("---\nagent: goose\ninteractive: 5\n---\nB.\n"), ["compose", "doc.md"],
            SCHEMA_TYPE, Some(3), Some(NATIVE_SCHEMA), "/interactive: 5 is not of type \"boolean\"";
        a_literal_model_of_the_wrong_type_is_the_schema_verdict:
            doc!("---\nagent: goose\nmodel: 5\n---\nB.\n"), ["compose", "doc.md"],
            SCHEMA, Some(3), Some(NATIVE_SCHEMA), "/model: 5 is not valid";
        a_literal_agent_of_the_wrong_type_is_the_schema_verdict:
            doc!("---\nagent: 5\n---\nB.\n"), ["compose", "doc.md"],
            SCHEMA, Some(2), Some(NATIVE_SCHEMA), "/agent: 5 is not valid";
        an_inline_literal_yolo_of_the_wrong_type_is_the_schema_verdict:
            doc!("---\nagent: goose\nprompt: Hi.\nyolo: 5\n---\n"), ["inline-compose", "doc.md"],
            SCHEMA_TYPE, Some(4), Some(NATIVE_SCHEMA), "/yolo: 5 is not of type \"boolean\"";
        a_templated_yolo_is_one_row_for_the_raw_text:
            doc!("---\nagent: goose\nn: 5\nyolo: \"{{ n }}\"\n---\nB.\n"), ["compose", "doc.md"],
            FAILED, None, Some(NATIVE_FAILED), "`yolo` must be boolean, but it is string";
        a_templated_interactive_is_one_row_for_the_raw_text:
            doc!("---\nagent: goose\nn: 5\ninteractive: \"{{ n }}\"\n---\nB.\n"), ["compose", "doc.md"],
            FAILED, None, Some(NATIVE_FAILED), "`interactive` must be boolean, but it is string";
        a_templated_agent_is_one_row_for_its_selection:
            doc!("---\nn: 5\nagent: \"{{ n }}\"\n---\nB.\n"), ["compose", "doc.md"],
            "agent/unknown", None, None, "{{ n }}";
        // Controls: the launch check does not judge first beside a setter,
        // whose verdict waits for the composition, or in a document that
        // authors `initialize`, whose staged boot judges the reread.
        a_literal_yolo_beside_a_setter_is_the_hint:
            doc!("---\nagent: goose\nyolo: 5\n---\nB.\n"), ["compose", "doc.md", "other=1"],
            FAILED, None, Some(NATIVE_FAILED), "`yolo` must be boolean, but it is number";
        a_literal_yolo_in_a_document_with_initialize_is_the_hint:
            doc!("---\nagent: goose\nyolo: 5\ninitialize:\n  - say: hi\n---\nB.\n"), ["compose", "doc.md"],
            FAILED, None, Some(NATIVE_FAILED), "`yolo` must be boolean, but it is number";
        a_tasks_literal_yolo_is_its_barriers_schema_verdict:
            task!("---\nagent: goose\nyolo: 5\n---\nB.\n"), ["sequence", "seq.yaml"],
            SCHEMA_TYPE, Some(3), None, "/yolo: 5 is not of type \"boolean\"";
        a_tasks_yolo_from_with_is_its_barriers_schema_verdict:
            &[("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n    with: { yolo: 5 }\n"),
              ("child.md", "---\nagent: goose\nyolo: true\n---\nB.\n")],
            ["sequence", "seq.yaml"], SCHEMA_TYPE, None, None, "/yolo: 5 is not of type \"boolean\"";
        a_tasks_templated_yolo_is_one_row_for_the_composed_value:
            task!("---\nagent: goose\nn: 5\nyolo: \"{{ n }}\"\n---\nB.\n"), ["sequence", "seq.yaml"],
            FAILED, None, None, "`yolo` must be boolean, but it is number";
        a_tasks_templated_model_is_one_row_for_its_selection:
            task!("---\nagent: goose\nn: 5\nmodel: \"{{ n }}\"\n---\nB.\n"), ["sequence", "seq.yaml"],
            FAILED, None, None, "`model` must be string | string";
    }

    rows! {
        an_interactive_hint_of_the_wrong_type_beside_a_setter:
            doc!("---\nagent: goose\ninteractive: 5\n---\nB.\n"), ["compose", "doc.md", "interactive=false"], [],
            Expect::Refused(FAILED);
        an_inline_interactive_hint_of_the_wrong_type_beside_a_setter:
            doc!("---\nagent: goose\nprompt: Hi.\ninteractive: 5\n---\n"), ["inline-compose", "doc.md", "interactive=false"], [],
            Expect::Refused(FAILED);
        a_valid_interactive_hint_beside_a_setter_launches:
            doc!("---\nagent: goose\ninteractive: true\n---\nB.\n"), ["compose", "doc.md", "interactive=false"], [], Expect::Clean;
    }
}

/// R7-F3.S10: the runaway guards a launch reads from the configuration
/// files (`wrap/runaway_guard.rs::resolve_guard_inputs`): the repository's
/// `.claudine/config.yaml` and the user's, which the guards also read alone,
/// so a user rule the repository's replaces is still refused. The dry run
/// reports each refusal once, as a root configuration row; a valid rule
/// launches.
mod configuration_guards {
    use super::*;

    const DOC: &str = "---\nagent: goose\n---\nB.\n";

    /// `doc.md` in a Git repository whose `.claudine/config.yaml` is
    /// `repository` and whose user configuration is `user`, when given.
    fn configured(name: &str, repository: Option<&str>, user: Option<&str>) -> CliProcessFixture {
        let fixture = staged(name, &[("doc.md", DOC)]);
        assert!(crate::common::init_git_repo(fixture.cwd()), "git init");
        for (dir, text) in [(fixture.cwd(), repository), (fixture.home(), user)] {
            if let Some(text) = text {
                fs::create_dir_all(dir.join(".claudine")).unwrap();
                fs::write(dir.join(".claudine/config.yaml"), text).unwrap();
            }
        }
        fixture
    }

    /// The dry run's error rows and exit, then the real run's exit and launch
    /// count, each in a fixture of its own.
    fn judged(name: &str, repository: Option<&str>, user: Option<&str>) -> ((Option<i32>, Vec<Value>), (Option<i32>, usize, String)) {
        let dry = configured(&format!("{name}-dry"), repository, user);
        let output = command(&dry, &[]).args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
        let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
        let errors = envelope["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").cloned().collect();
        assert_eq!(launches(&dry), 0);
        let real = configured(&format!("{name}-real"), repository, user);
        let live = command(&real, &[]).args(["compose", "doc.md"]).output().unwrap();
        ((output.status.code(), errors), (live.status.code(), launches(&real), String::from_utf8_lossy(&live.stderr).into_owned()))
    }

    fn refused(name: &str, repository: Option<&str>, user: Option<&str>, says: &str) {
        let ((dry, errors), (live, launched, stderr)) = judged(name, repository, user);
        let codes: Vec<&str> = errors.iter().filter_map(|row| row["code"].as_str()).collect();
        assert_eq!((dry, codes.as_slice()), (Some(2), &[GUARD][..]), "{errors:#?}");
        assert_eq!(errors[0]["detail"]["reason"], "config_validation", "{errors:#?}");
        assert!(errors[0]["detail"]["description"].as_str().unwrap().contains(says), "{errors:#?}");
        assert_eq!((live, launched), (Some(1), 0), "{stderr}");
        assert!(stderr.contains(GUARD), "{stderr}");
    }

    #[test]
    fn a_repository_rule_with_no_pattern() {
        refused("repo-empty", Some("exit_expressions:\n  - patterns: []\n"), None, "empty `patterns` list");
    }

    #[test]
    fn a_repository_rule_scoped_to_an_unknown_agent() {
        refused("repo-scope", Some("exit_expressions:\n  - pattern: done\n    scope: nosuch\n"), None, "unknown agent `nosuch`");
    }

    #[test]
    fn a_user_rule_the_repositorys_replaces() {
        refused(
            "user-replaced",
            Some("exit_expressions:\n  - pattern: done\n"),
            Some("exit_expressions:\n  - patterns: []\n"),
            "empty `patterns` list",
        );
    }

    #[test]
    fn valid_rules_launch() {
        let ((dry, errors), (_, launched, stderr)) = judged(
            "valid",
            Some("exit_expressions:\n  - pattern: done\n    scope: goose\n"),
            Some("exit_expressions:\n  - pattern: stop\n"),
        );
        assert_eq!((dry, errors.len()), (Some(0), 0), "{errors:#?}");
        assert_eq!(launched, 1, "{stderr}");
    }
}
