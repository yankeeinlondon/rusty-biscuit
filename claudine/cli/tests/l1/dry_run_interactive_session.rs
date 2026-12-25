//! The dry run decides a session's interactivity as the real run does,
//! from `--no-interactive`, `-i`, a caller's `interactive=` setter, a
//! task's `with: interactive`, and the document's own `interactive`, and
//! reports each refusal that decision proves:
//!
//! - an interactive `inline-compose` (or a sequence task that composes
//!   inline) on a provider that cannot capture the final assistant message
//!   (`agent/unsupported`);
//! - an interactive session with an explicit timeout from a flag, the
//!   frontmatter, or the environment (`session/conflict`);
//! - a provider that needs a model only when it runs non-interactively
//!   (`agent/missing`), which an interactive session never
//!   refuses.
//!
//! A document whose own `initialize` rewrites `interactive` leaves those
//! refusals not checked. `-i` beside `--timeout` or `--step-timeout` is
//! clap's usage error in both runs.
//!
//! Each row runs the dry run and the real run in fixtures of their own. The
//! real runs use the compiled `claudine-fake-goose`, installed as `goose`
//! and `opencode`, which appends one line per launch to `PROVIDER_MARKER`;
//! no dry run launches it.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::CliProcessFixture;

const INLINE: &str = "agent/unsupported";
const TIMEOUT: &str = "session/conflict";
const MODEL: &str = "agent/missing";

/// What the dry run reports and what the real run does.
enum Expect {
    /// The dry run reports exactly `code` as its one error; the real run
    /// exits 1 having launched nothing.
    Refused(&'static str),
    /// The dry run reports no error and one `not checked: <check>` row;
    /// the real run (which decides at launch) exits 1 having launched
    /// nothing.
    NotChecked(&'static str),
    /// The dry run is clean; the real run launches once.
    Clean,
}

fn staged(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for provider in ["goose", "opencode"] {
        fs::copy(
            biscuit_test_harness::bin_exe!("claudine-fake-goose"),
            fixture.bin_dir().join(format!("{provider}{}", std::env::consts::EXE_SUFFIX)),
        )
        .expect("the fake provider is built with `test-fixtures`");
    }
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

fn launches(fixture: &CliProcessFixture) -> usize {
    fs::read_to_string(marker(fixture)).map_or(0, |log| log.lines().count())
}

/// A command with no model or timeout from the host's environment, and
/// `env` set.
fn command(fixture: &CliProcessFixture, env: &[(&str, &str)]) -> assert_cmd::Command {
    let mut command = fixture.command();
    for var in ["OPENCODE_MODEL", "MODEL", "CLAUDINE_TIMEOUT", "CLAUDINE_STEP_TIMEOUT"] {
        command.env_remove(var);
    }
    command.envs(env.iter().copied()).env("PROVIDER_MARKER", marker(fixture));
    command
}

fn cell(name: &str, files: &[(&str, &str)], args: &[&str], env: &[(&str, &str)], config: Option<&str>, expect: Expect) {
    let fixture = |kind| {
        let fixture = staged(&format!("{name}-{kind}"), files);
        if let Some(config) = config {
            let dir = fixture.home().join(".config").join("opencode");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("opencode.jsonc"), config).unwrap();
        }
        fixture
    };
    let dry = fixture("dry");
    let tail = args.iter().position(|arg| *arg == "--").unwrap_or(args.len());
    let output = command(&dry, env)
        .args(&args[..tail]).args(["--dry-run", "--json"]).args(&args[tail..]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let rows = envelope["diagnostics"].as_array().unwrap();
    let errors: Vec<&str> =
        rows.iter().filter(|row| row["severity"] == "error").filter_map(|row| row["code"].as_str()).collect();
    let not_checked: Vec<&str> = rows
        .iter()
        .filter(|row| row["code"] == "dm.check.not_checked")
        .filter_map(|row| row["message"].as_str())
        .collect();
    assert_eq!(launches(&dry), 0, "a dry run launched a provider");

    let real = fixture("live");
    let live = command(&real, env).args(args).output().unwrap();
    let stderr = String::from_utf8_lossy(&live.stderr);
    match expect {
        Expect::Refused(code) => {
            assert_eq!((output.status.code(), errors.as_slice()), (Some(2), &[code][..]), "{envelope:#}");
            assert_eq!((live.status.code(), launches(&real)), (Some(1), 0), "{stderr}");
        }
        Expect::NotChecked(check) => {
            assert_eq!(output.status.code(), Some(0), "{envelope:#}");
            assert!(errors.is_empty(), "{envelope:#}");
            assert!(
                not_checked.iter().any(|message| message.starts_with(&format!("not checked: {check} "))),
                "{envelope:#}"
            );
            assert_eq!((live.status.code(), launches(&real)), (Some(1), 0), "{stderr}");
        }
        Expect::Clean => {
            assert_eq!(output.status.code(), Some(0), "{envelope:#}");
            assert!(errors.is_empty(), "{envelope:#}");
            // `inline-compose` may then fail on its own, since the fake
            // agent writes no body back: the launch is what is compared.
            assert_eq!(launches(&real), 1, "{stderr}");
        }
    }
}

macro_rules! rows {
    ($($name:ident: $files:expr, [$($arg:expr),*], [$($var:expr => $value:expr),*], $expect:expr;)*) => {$(
        #[test]
        fn $name() {
            cell(stringify!($name), $files, &[$($arg),*], &[$(($var, $value)),*], None, $expect);
        }
    )*};
}

const INLINE_INTERACTIVE: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\ninteractive: true\nprompt: Say hi.\n---\n")];
const INLINE_NON_INTERACTIVE: &[(&str, &str)] =
    &[("doc.md", "---\nagent: goose\ninteractive: false\nprompt: Say hi.\n---\n")];
const INLINE_PLAIN: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\nprompt: Say hi.\n---\n")];
/// An inline document whose `initialize` makes itself interactive.
const INLINE_REWRITTEN: &[(&str, &str)] = &[
    (
        "doc.md",
        "---\nagent: goose\ninteractive: false\nprompt: Say hi.\ninitialize:\n  - set_frontmatter: [doc.md, interactive, true]\n---\n",
    ),
    ("other.md", "---\ninteractive: false\n---\n"),
];
/// The same `initialize`, writing to another document.
const INLINE_REWRITES_ANOTHER: &[(&str, &str)] = &[
    (
        "doc.md",
        "---\nagent: goose\ninteractive: false\nprompt: Say hi.\ninitialize:\n  - set_frontmatter: [other.md, interactive, true]\n---\n",
    ),
    ("other.md", "---\ninteractive: false\n---\n"),
];
/// A sequence whose task composes an interactive inline document.
const SEQUENCE_INLINE_INTERACTIVE: &[(&str, &str)] = &[
    ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n"),
    ("child.md", "---\nagent: goose\ninteractive: true\nprompt: Say hi.\n---\n"),
];

rows! {
    // Defect A: the document's own `interactive: true`.
    inline_compose_interactive_in_frontmatter_is_refused:
        INLINE_INTERACTIVE, ["inline-compose", "doc.md"], [], Expect::Refused(INLINE);
    inline_compose_non_interactive_in_frontmatter_launches:
        INLINE_NON_INTERACTIVE, ["inline-compose", "doc.md"], [], Expect::Clean;
    inline_compose_interactive_setter_is_refused:
        INLINE_PLAIN, ["inline-compose", "doc.md", "interactive=true"], [], Expect::Refused(INLINE);
    inline_compose_non_interactive_setter_launches:
        INLINE_INTERACTIVE, ["inline-compose", "doc.md", "interactive=false"], [], Expect::Clean;
    inline_compose_interactive_flag_is_refused:
        INLINE_PLAIN, ["inline-compose", "doc.md", "-i"], [], Expect::Refused(INLINE);
    inline_compose_no_interactive_flag_launches:
        INLINE_INTERACTIVE, ["inline-compose", "doc.md", "--no-interactive"], [], Expect::Clean;
    a_sequence_task_composing_inline_interactively_is_refused:
        SEQUENCE_INLINE_INTERACTIVE, ["sequence", "seq.yaml"], [], Expect::Refused(INLINE);
    a_sequence_task_composing_inline_without_interactive_launches:
        SEQUENCE_INLINE_INTERACTIVE, ["sequence", "seq.yaml", "--no-interactive"], [], Expect::Clean;
    // The run reads `interactive` from the document its `initialize` left
    // behind.
    an_inline_interactive_rewritten_in_the_document_itself_is_not_checked:
        INLINE_REWRITTEN, ["inline-compose", "doc.md"], [], Expect::NotChecked("interactive inline composition");
    an_inline_interactive_rewritten_in_another_document_launches:
        INLINE_REWRITES_ANOTHER, ["inline-compose", "doc.md"], [], Expect::Clean;
}

const OPENCODE: &[(&str, &str)] = &[("doc.md", "---\nagent: opencode\n---\nBody.\n")];
const OPENCODE_INLINE: &[(&str, &str)] = &[("doc.md", "---\nagent: opencode\nprompt: Say hi.\n---\n")];
const OPENCODE_ROOT_BODY: &[(&str, &str)] = &[
    ("seq.md", "---\nagent: opencode\nsequence:\n  - name: child\n---\nDo it.\n"),
];
const OPENCODE_INLINE_TASK: &[(&str, &str)] = &[
    ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n"),
    ("child.md", "---\nagent: opencode\nprompt: Say hi.\n---\n"),
];
const OPENCODE_SEQUENCE: &[(&str, &str)] = &[
    ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n"),
    ("child.md", "---\nagent: opencode\n---\nDo it.\n"),
];
const OPENCODE_INTERACTIVE_TASK: &[(&str, &str)] = &[
    ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n"),
    ("child.md", "---\nagent: opencode\ninteractive: true\n---\nDo it.\n"),
];
const OPENCODE_INTERACTIVE_WITH: &[(&str, &str)] = &[
    ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n    with:\n      interactive: true\n"),
    ("child.md", "---\nagent: opencode\n---\nDo it.\n"),
];

rows! {
    // Defect B: OpenCode needs a model only when it runs non-interactively.
    compose_interactive_setter_needs_no_model:
        OPENCODE, ["compose", "doc.md", "interactive=true"], [], Expect::Clean;
    compose_non_interactive_setter_needs_a_model:
        OPENCODE, ["compose", "doc.md", "interactive=false"], [], Expect::Refused(MODEL);
    a_sequence_with_the_interactive_flag_needs_no_model:
        OPENCODE_SEQUENCE, ["sequence", "seq.yaml", "-i"], [], Expect::Clean;
    a_sequence_without_the_flag_needs_a_model:
        OPENCODE_SEQUENCE, ["sequence", "seq.yaml"], [], Expect::Refused(MODEL);
    // An invocation setter reaches every document of the run, isolated key
    // or not, so the task's session is interactive.
    a_sequence_interactive_setter_reaches_its_task_and_needs_no_model:
        OPENCODE_SEQUENCE, ["sequence", "seq.yaml", "interactive=true"], [], Expect::Clean;
    a_sequence_task_document_interactive_needs_no_model:
        OPENCODE_INTERACTIVE_TASK, ["sequence", "seq.yaml"], [], Expect::Clean;
    a_sequence_task_document_interactive_under_no_interactive_needs_a_model:
        OPENCODE_INTERACTIVE_TASK, ["sequence", "seq.yaml", "--no-interactive"], [], Expect::Refused(MODEL);
    a_sequence_task_with_interactive_needs_no_model:
        OPENCODE_INTERACTIVE_WITH, ["sequence", "seq.yaml"], [], Expect::Clean;
}

mod model_presence {
    use super::*;

    macro_rules! model_environments {
        ($($route:ident: $files:expr, [$($arg:expr),*];)*) => {$(
            mod $route {
                use super::*;

                rows! {
                    absent: $files, [$($arg),*], [], Expect::Refused(MODEL);
                    empty: $files, [$($arg),*], ["MODEL" => ""], Expect::Refused(MODEL);
                    populated: $files, [$($arg),*], ["MODEL" => "opencode/model"], Expect::Clean;
                }
            }
        )*};
    }

    model_environments! {
        compose: OPENCODE, ["compose", "doc.md"];
        inline: OPENCODE_INLINE, ["inline-compose", "doc.md"];
        root_body: OPENCODE_ROOT_BODY, ["sequence", "seq.md"];
        chained_task: OPENCODE_SEQUENCE, ["sequence", "seq.yaml"];
        inline_task: OPENCODE_INLINE_TASK, ["sequence", "seq.yaml"];
    }

    const ENCLOSING_MODEL: &str = "kind: sequence\nagent: opencode\nmodel: opencode/model\nsequence:\n  - name: child\n    prompt: child.md\n";

    rows! {
        empty_provider_environment: OPENCODE, ["compose", "doc.md"], ["OPENCODE_MODEL" => ""], Expect::Refused(MODEL);
        populated_provider_environment: OPENCODE, ["compose", "doc.md"], ["OPENCODE_MODEL" => "opencode/model"], Expect::Clean;
        explicit_model: OPENCODE, ["compose", "doc.md", "-m", "opencode/model"], [], Expect::Clean;
        empty_explicit_model: OPENCODE, ["compose", "doc.md", "-m", ""], [], Expect::Refused(MODEL);
        empty_frontmatter_model: &[("doc.md", "---\nagent: opencode\nmodel: ''\n---\nBody.\n")],
            ["compose", "doc.md"], [], Expect::Refused(MODEL);
        empty_frontmatter_model_list: &[("doc.md", "---\nagent: opencode\nmodel: ['', '']\n---\nBody.\n")],
            ["compose", "doc.md"], [], Expect::Refused(MODEL);
        forwarded_model: OPENCODE, ["compose", "doc.md", "--", "--model", "opencode/model"], [], Expect::Clean;
        empty_forwarded_model: OPENCODE, ["compose", "doc.md", "--", "--model="], [], Expect::Refused(MODEL);
        empty_separate_forwarded_model: OPENCODE, ["compose", "doc.md", "--", "--model", ""], [], Expect::Refused(MODEL);
        bare_forwarded_model: OPENCODE, ["compose", "doc.md", "--", "--model"], [], Expect::Refused(MODEL);
        forwarded_model_after_literal_provider_boundary:
            OPENCODE, ["compose", "doc.md", "--", "--", "--model=opencode/model"], [], Expect::Refused(MODEL);
        attached_short_forwarded_model: OPENCODE, ["compose", "doc.md", "--", "-mopencode/model"], [], Expect::Clean;
        // An empty winning model names no model and replaces the enclosing
        // one, so the ordinary fallback (none here) decides.
        a_task_with_an_empty_hint_replaces_its_enclosing_model:
            &[("seq.yaml", ENCLOSING_MODEL), ("child.md", "---\nmodel: ''\n---\nDo it.\n")],
            ["sequence", "seq.yaml"], [], Expect::Refused(MODEL);
        a_task_with_an_empty_hint_list_replaces_its_enclosing_model:
            &[("seq.yaml", ENCLOSING_MODEL), ("child.md", "---\nmodel: []\n---\nDo it.\n")],
            ["sequence", "seq.yaml"], [], Expect::Refused(MODEL);
        a_task_with_a_list_of_empty_hints_replaces_its_enclosing_model:
            &[("seq.yaml", ENCLOSING_MODEL), ("child.md", "---\nmodel: ['']\n---\nDo it.\n")],
            ["sequence", "seq.yaml"], [], Expect::Refused(MODEL);
        a_task_with_an_empty_hint_uses_the_environment_model:
            &[("seq.yaml", ENCLOSING_MODEL), ("child.md", "---\nmodel: ''\n---\nDo it.\n")],
            ["sequence", "seq.yaml"], ["MODEL" => "opencode/other"], Expect::Clean;
        a_task_without_a_hint_can_use_its_enclosing_model:
            &[("seq.yaml", ENCLOSING_MODEL), ("child.md", "Do it.\n")],
            ["sequence", "seq.yaml"], [], Expect::Clean;
    }

    #[test]
    fn empty_provider_configuration() {
        cell("empty-model-config", OPENCODE, &["compose", "doc.md"], &[], Some(r#"{"model": ""}"#), Expect::Refused(MODEL));
    }

    #[test]
    fn populated_provider_configuration() {
        cell("populated-model-config", OPENCODE, &["compose", "doc.md"], &[], Some(r#"{"model": "opencode/model"}"#), Expect::Clean);
    }

    #[test]
    fn non_unicode_model_cannot_supply_a_model_name() {
        #[cfg(unix)]
        let model = <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(vec![0xff]);
        #[cfg(windows)]
        let model = <std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(&[0xd800]);
        assert!(model.to_str().is_none());

        let dry = staged("non-unicode-model-dry", OPENCODE);
        let output = command(&dry, &[]).env("MODEL", &model)
            .args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(envelope["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == MODEL));
        assert_eq!(launches(&dry), 0);

        let live = staged("non-unicode-model-live", OPENCODE);
        let output = command(&live, &[]).env("MODEL", &model).args(["compose", "doc.md"]).output().unwrap();
        assert_eq!((output.status.code(), launches(&live)), (Some(1), 0), "{}", String::from_utf8_lossy(&output.stderr));
    }

    macro_rules! direct_wrapper_models {
        ($($name:ident: [$($arg:expr),*], $status:literal, $launches:literal;)*) => {$(
            #[test]
            fn $name() {
                let fixture = staged(stringify!($name), &[]);
                let output = command(&fixture, &[]).args(["opencode", "Say hi."]).args([$($arg),*]).output().unwrap();
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert_eq!((output.status.code(), launches(&fixture)), (Some($status), $launches), "{stderr}");
                if $launches == 0 {
                    assert!(stderr.contains("(agent/missing)") && stderr.contains("needs a model in a non-interactive run"), "{stderr}");
                }
            }
        )*};
    }

    direct_wrapper_models! {
        wrapper_empty_explicit_model: ["-m", ""], 1, 0;
        wrapper_empty_forwarded_model: ["--", "--model="], 1, 0;
        wrapper_valid_forwarded_model: ["--", "--model=opencode/model"], 0, 1;
    }
}

const GOOSE_INTERACTIVE: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\ninteractive: true\n---\nBody.\n")];
const GOOSE_INTERACTIVE_TIMEOUT: &[(&str, &str)] =
    &[("doc.md", "---\nagent: goose\ninteractive: true\ntimeout: 5m\n---\nBody.\n")];
const GOOSE_TIMEOUT: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\ntimeout: 5m\n---\nBody.\n")];
const GOOSE_INTERACTIVE_TASK: &[(&str, &str)] = &[
    ("seq.yaml", "kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n"),
    ("child.md", "---\nagent: goose\ninteractive: true\n---\nDo it.\n"),
];

rows! {
    // An interactive session never honors an explicit timeout.
    compose_interactive_in_frontmatter_with_a_timeout_flag_is_refused:
        GOOSE_INTERACTIVE, ["compose", "doc.md", "--timeout", "30s"], [], Expect::Refused(TIMEOUT);
    compose_interactive_in_frontmatter_with_a_step_timeout_flag_is_refused:
        GOOSE_INTERACTIVE, ["compose", "doc.md", "--step-timeout", "30s"], [], Expect::Refused(TIMEOUT);
    compose_interactive_in_frontmatter_with_no_timeout_launches:
        GOOSE_INTERACTIVE, ["compose", "doc.md"], [], Expect::Clean;
    compose_interactive_with_a_frontmatter_timeout_is_refused:
        GOOSE_INTERACTIVE_TIMEOUT, ["compose", "doc.md"], [], Expect::Refused(TIMEOUT);
    compose_no_interactive_with_a_frontmatter_timeout_launches:
        GOOSE_INTERACTIVE_TIMEOUT, ["compose", "doc.md", "--no-interactive"], [], Expect::Clean;
    compose_interactive_setter_with_a_frontmatter_timeout_is_refused:
        GOOSE_TIMEOUT, ["compose", "doc.md", "interactive=true"], [], Expect::Refused(TIMEOUT);
    compose_interactive_with_an_environment_step_timeout_is_refused:
        GOOSE_INTERACTIVE, ["compose", "doc.md"], ["CLAUDINE_STEP_TIMEOUT" => "5m"], Expect::Refused(TIMEOUT);
    compose_interactive_with_an_environment_timeout_of_zero_launches:
        GOOSE_INTERACTIVE, ["compose", "doc.md"], ["CLAUDINE_TIMEOUT" => "0s"], Expect::Clean;
    a_sequence_task_interactive_with_a_timeout_flag_is_refused:
        GOOSE_INTERACTIVE_TASK, ["sequence", "seq.yaml", "--timeout", "30s"], [], Expect::Refused(TIMEOUT);
}

/// Defect C: `-i` beside `--timeout` or `--step-timeout` is a usage
/// error, the same in both runs: exit 2, clap's message, no report, no
/// launch.
fn usage(name: &str, command_name: &str, file: &str, flags: &[&str]) {
    let files: &[(&str, &str)] = &[
        ("doc.md", "---\nagent: goose\n---\nHello.\n"),
        ("inline.md", "---\nagent: goose\nprompt: Say hello.\n---\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: child\n    prompt: child.md\n"),
        ("child.md", "Do it.\n"),
    ];
    for dry_run in [&["--dry-run", "--json"][..], &[]] {
        let fixture = staged(&format!("{name}-{}", dry_run.len()), files);
        let output = command(&fixture, &[]).args([command_name, file]).args(flags).args(dry_run).output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{stderr}");
        assert!(stderr.contains("cannot be used with") && stderr.contains("Usage:"), "{stderr}");
        assert!(output.stdout.is_empty(), "no report: {}", String::from_utf8_lossy(&output.stdout));
        assert_eq!(launches(&fixture), 0, "{stderr}");
    }
}

macro_rules! usage_rows {
    ($($name:ident: $command:expr, $file:expr;)*) => {$(
        mod $name {
            #[test]
            fn interactive_beside_timeout() {
                super::usage(concat!(stringify!($name), "-timeout"), $command, $file, &["-i", "--timeout", "30s"]);
            }

            #[test]
            fn step_timeout_beside_interactive() {
                super::usage(concat!(stringify!($name), "-step"), $command, $file, &["--step-timeout", "30s", "--interactive"]);
            }
        }
    )*};
}

usage_rows! {
    compose_flags: "compose", "doc.md";
    inline_compose_flags: "inline-compose", "inline.md";
    sequence_flags: "sequence", "seq.yaml";
}
