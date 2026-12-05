//! The edges of Claudine's `current` extension as a composed document meets
//! them through `claudine compose --dry-run`: bare `current` names the two
//! PID members after Darkmatter's own, bare `ctx` and `claudine context`
//! name neither, and the spellings that are not members stay unknown.
//!
//! A dry run composes with the same catalog and provider a launch does and
//! spawns nothing, so the provider here is only looked up on `PATH`.

use std::fs;

use serde_json::Value;

use crate::common;
use common::CliProcessFixture;

/// A fixture whose `goose` is the compiled fake provider, never launched.
fn fixture(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    fixture
}

/// `claudine compose --goose --dry-run [extra] prompt.md` over a document
/// whose body is `body`; returns the exit code, stdout, and stderr.
fn dry_run(fixture: &CliProcessFixture, body: &str, extra: &[&str]) -> (Option<i32>, String, String) {
    let doc = fixture.cwd().join("prompt.md");
    fs::write(&doc, format!("---\ntitle: boundaries\n---\n{body}\n")).unwrap();
    let output = fixture
        .command_std()
        .args(["compose", "--goose", "--dry-run"])
        .args(extra)
        .arg(&doc)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("claudine runs");
    (
        output.status.code(),
        common::strip_ansi(&String::from_utf8_lossy(&output.stdout)),
        common::strip_ansi(&String::from_utf8_lossy(&output.stderr)),
    )
}

/// The JSON array a composed `label=<array>` line renders.
fn rendered_keys(stdout: &str, label: &str) -> Vec<String> {
    let line = stdout
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{label}=")))
        .unwrap_or_else(|| panic!("no `{label}=` line:\n{stdout}"));
    serde_json::from_str(line).unwrap_or_else(|error| panic!("`{label}` renders a JSON array ({error}): {line}"))
}

/// Bare `current` names every built-in member, then exactly Claudine's two;
/// bare `ctx` names neither, since the PIDs are no context variable.
#[test]
fn bare_current_names_the_pid_members_and_bare_ctx_does_not() {
    let fixture = fixture("current-boundaries-bare");

    let (code, stdout, stderr) = dry_run(&fixture, "current={{ keys(current) }}\nctx={{ keys(ctx) }}", &[]);

    assert_eq!(code, Some(0), "{stdout}\n{stderr}");
    let mut expected: Vec<String> = darkmatter::markdown::compose::context::context_variable_descriptors()
        .iter()
        .map(|descriptor| descriptor.name.to_string())
        .collect();
    expected.extend(["claudine_pid".to_string(), "agent_pid".to_string()]);
    assert_eq!(rendered_keys(&stdout, "current"), expected);
    let ctx = rendered_keys(&stdout, "ctx");
    assert!(ctx.iter().any(|key| key == "today"), "bare `ctx` names its captured variables: {ctx:?}");
    for pid in ["claudine_pid", "agent_pid"] {
        assert!(!ctx.iter().any(|key| key == pid), "bare `ctx` names no `{pid}`: {ctx:?}");
    }
}

/// A misspelled PID and the removed `current.ctx.*` and `current.env.*`
/// nesting fail the document with Darkmatter's reserved-root error, under
/// the code the editor reports for them, never rendering empty. The message
/// says `current` holds the `ctx` variables plus the host's members, and
/// that there is no nesting.
#[rstest::rstest]
#[case::misspelled_pid("current.claudine_pidd")]
#[case::ctx_nesting("current.ctx.claudine_pid")]
#[case::env_nesting("current.env.AGENT_PID")]
fn an_unknown_current_path_is_an_error(#[case] path: &str) {
    let fixture = fixture("current-boundaries-nesting");

    let (code, stdout, stderr) = dry_run(&fixture, &format!("x=[{{{{ {path} }}}}]"), &["--json"]);

    assert_ne!(code, Some(0), "{stdout}\n{stderr}");
    let report: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}:\n{stdout}"));
    assert_eq!(report["outcome"], "failure", "{report:#}");
    let [diagnostic] = report["diagnostics"].as_array().unwrap().as_slice() else { panic!("one diagnostic: {report:#}") };
    assert_eq!(diagnostic["severity"], "error", "{diagnostic:#}");
    assert_eq!(diagnostic["code"], "expression/unknown", "{diagnostic:#}");
    assert_eq!(diagnostic["detail"]["reason"], format!(
        "`{path}` is not a member of the reserved `current` root: `current` holds the `ctx` variables by name, \
         plus any members the selected host adds, so there is no `current.ctx.*` or `current.env.*` nesting"
    ), "{diagnostic:#}");
    assert_eq!(diagnostic["detail"]["name"], path);
    assert_eq!(diagnostic["detail"]["what"], "member");
    assert_eq!(diagnostic["location"]["line"], 4);
    assert_eq!(diagnostic["location"]["column"], 4);
    let message = diagnostic["message"].as_str().unwrap();
    assert!(message.contains(path) && message.contains("nesting"), "{message}");
    assert!(!message.contains("could not be prepared"), "{message}");
}

/// A PID under `ctx` is an unknown context variable: Darkmatter's typed
/// finding fails the dry run instead of reading as a silent `null`.
#[rstest::rstest]
#[case::wrapper("claudine_pid")]
#[case::agent("agent_pid")]
fn a_pid_under_ctx_is_an_unknown_context_variable(#[case] member: &str) {
    let fixture = fixture("current-boundaries-ctx");

    let (code, stdout, stderr) = dry_run(&fixture, &format!("x=[{{{{ ctx.{member} }}}}]"), &["--json"]);

    assert_ne!(code, Some(0), "{stdout}\n{stderr}");
    let report: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}:\n{stdout}"));
    assert_eq!(report["outcome"], "failure", "{report:#}");
    let [diagnostic] = report["diagnostics"].as_array().unwrap().as_slice() else { panic!("one diagnostic: {report:#}") };
    assert_eq!(diagnostic["code"], "expression/unknown", "{diagnostic:#}");
    assert!(diagnostic["message"].as_str().unwrap().contains(&format!("ctx.{member}")), "{diagnostic:#}");
}

/// `claudine context` documents the `ctx` variables, so no report of it
/// lists either PID member.
#[rstest::rstest]
#[case::descriptors(&["context"])]
#[case::values(&["context", "--values"])]
fn claudine_context_lists_neither_pid_member(#[case] args: &[&str]) {
    let fixture = CliProcessFixture::named("current-boundaries-context");

    let output = fixture.command_std().env("COLUMNS", "200").args(args).output().expect("claudine runs");

    let stdout = common::strip_ansi(&String::from_utf8_lossy(&output.stdout));
    assert!(output.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
    assert!(stdout.contains("ctx.today"), "the report lists the context variables:\n{stdout}");
    for pid in ["claudine_pid", "agent_pid"] {
        assert!(!stdout.contains(pid), "`claudine {args:?}` lists `{pid}`:\n{stdout}");
    }
}
