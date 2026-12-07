//! End-to-end proof that the CLI renders the **effective diagnostic**.
//!
//! Feature: `claudine/features/2026-07-13-error-propogation/` (Phase 5).
//!
//! Where `characterization_error_routes.rs` pins what the migration must *not*
//! change (exit code, event order, emission count), this file asserts what it
//! exists to change: a typed failure reaches the user as a rendered
//! `StatusBlock` carrying actionable content, instead of the generic `Error:`
//! line it produced before the walker resolved through
//! `claudine::diagnostics::select_effective_diagnostic`.
//!
//! These drive the real binary through the normal invocation path — the fix is
//! in the CLI's top-level render boundary, so a unit test on the walker cannot
//! prove the wiring reaches it.
//!
//! ## Placement
//!
//! Un-prefixed (runs under `just test`): every route here fails headlessly, so
//! no TTY, tmux, or PTY is needed. Phase 7 adds the L2 coverage for the surfaces
//! whose output contract depends on a real terminal (TTY vs `NO_COLOR` vs
//! `FORCE_COLOR`, OSC 8 links, SGR).


use crate::common;
use common::{CliProcessFixture, strip_ansi, write, write_executable};

#[cfg(windows)]
fn shim_name(name: &str) -> String {
    format!("{name}.cmd")
}

#[cfg(not(windows))]
fn shim_name(name: &str) -> String {
    name.to_string()
}

#[cfg(windows)]
const PROVIDER_SHIM: &str = "@echo off\r\nexit /b 0\r\n";

#[cfg(not(windows))]
const PROVIDER_SHIM: &str = "#!/bin/sh\nexit 0\n";

/// A provider that fails, so the `failure` lifecycle stack runs.
#[cfg(windows)]
fn failing_provider_shim() -> String {
    "@echo off\r\nexit /b 3\r\n".to_string()
}

#[cfg(not(windows))]
fn failing_provider_shim() -> String {
    "#!/bin/sh\nexit 3\n".to_string()
}

/// Run `claudine compose --claude <doc>` in an isolated workspace, returning
/// plain (escape-stripped) stderr.
fn compose_stderr(doc_body: &str, extra_args: &[&str]) -> String {
    let fixture = CliProcessFixture::named("claudine-effective-diagnostic");
    let root = fixture.cwd();
    let bin_dir = fixture.bin_dir();
    write_executable(&bin_dir.join(shim_name("claude")), PROVIDER_SHIM);

    let doc = root.join("route.md");
    write(&doc, doc_body);

    let mut args: Vec<&str> = vec!["compose", "--claude"];
    args.extend_from_slice(extra_args);
    let doc_arg = doc.to_str().unwrap().to_string();
    args.push(&doc_arg);

    let output = fixture
        .command()
        .args(&args)
        .output()
        .expect("spawn claudine");

    strip_ansi(&String::from_utf8_lossy(&output.stderr))
}

/// A report frame: a document entry or a standalone error header followed
/// by its body gutter. Ordinary provider status lines have no body gutter.
fn has_status_block(stderr: &str) -> bool {
    let lines: Vec<&str> = stderr.lines().collect();
    lines.iter().enumerate().any(|(index, line)| {
        (line.trim_start().starts_with("■ Error:") || line.trim_start().starts_with('\u{292B}'))
            && lines[index + 1..].iter()
                .take_while(|line| !line.trim_start().starts_with('■'))
                .any(|line| line.trim_start().starts_with('\u{2503}'))
    })
}

fn has_generic_error_line(stderr: &str) -> bool {
    stderr
        .lines()
        .any(|line| line.trim_start().starts_with("Error:"))
}

/// The motivating incident (spec §"Motivating Incident").
///
/// Before Phase 5 this reported:
///
/// ```text
/// Error: lifecycle initialize proxy: path resolution failed for "…": proxy target does not exist: …
/// ```
///
/// The typed `HarnessError` was in the chain the whole time — the walker's own
/// downcast list just could not see it.
#[test]
fn initialize_proxy_resolution_failure_renders_a_status_block() {
    let stderr = compose_stderr(
        r#"---
title: motivating incident
initialize:
  - {proxy: "no/such/target.md"}
---
Body
"#,
        &[],
    );

    assert!(
        has_status_block(&stderr) && stderr.contains("(sequence/missing-file)"),
        "the motivating failure must render a StatusBlock; stderr:\n{stderr}"
    );
    assert!(
        !has_generic_error_line(&stderr),
        "the motivating failure must not fall back to the generic `Error:` line; \
         stderr:\n{stderr}"
    );

    // Actionable content, not a `to_string()` substring: the block must name
    // the authored reference, the surface that authored it, and the contract it
    // violated.
    assert!(
        stderr.contains("no/such/target.md"),
        "the authored reference must be named; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("initialize"),
        "the authoring event must be named; stderr:\n{stderr}"
    );
    // Structured `property` path, driven by the real `route_initialize`
    // constructor: it names the authoring stack location, not a bare event
    // root. Fails against the pre-fix `"initialize"` value, which lacks
    // `[*].proxy`.
    assert!(
        stderr.contains("initialize[*].proxy"),
        "the block must name the authored `initialize[*].proxy` property; \
         stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("route.md"),
        "the authoring document must be named; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("no file exists there"),
        "the resolution failure must be stated; stderr:\n{stderr}"
    );

    // The original flattened report text must be gone.
    assert!(
        !stderr.contains("lifecycle initialize proxy:"),
        "the pre-migration flattened report text survived; stderr:\n{stderr}"
    );
}

/// Proxy hand-off from a terminal (`failure`) event — the second proxy route.
///
/// Regression test for the `Box` un-downcastability recorded in `decisions.md`
/// D-7, caught at Phase 7 by driving this route through a real terminal.
///
/// `preflight_harness_document` returns `Result<(), Box<CompositionError>>`, and
/// `loop_control.rs` handed that straight to `Report::from`. A `Report` built
/// from `Box<E>` publishes **`Box<E>`** to the cause chain — `Box<E>` is itself
/// an `Error` — so `as_diagnostic`'s downcast allowlist, which is keyed on the
/// concrete type, could not see the `CompositionError` inside. Worse, `Box<E>`'s
/// own `source()` delegates to `E::source()`, so the walk skipped past `E`
/// entirely and it was never a chain member at any depth.
///
/// The registry listed the type and the source-parity guard passed; the error
/// was simply unreachable, and the route degraded to:
///
/// ```text
/// Error: failed to load Markdown: …: No such file or directory (os error 2)
/// ```
///
/// This is the same failure shape as the motivating incident — a typed error
/// present in the chain but invisible to selection — reached by a different
/// mechanism, which is why it survived Phase 5.
#[test]
fn terminal_proxy_resolution_failure_renders_a_status_block() {
    let fixture = CliProcessFixture::named("claudine-terminal-proxy");
    let root = fixture.cwd();
    let bin_dir = fixture.bin_dir();
    // Exit non-zero so the `failure` stack — and its proxy hand-off — runs.
    write_executable(&bin_dir.join(shim_name("claude")), &failing_provider_shim());

    let doc = root.join("route.md");
    write(
        &doc,
        r#"---
title: terminal proxy
failure:
  - {proxy: "no/such/target.md"}
---
Body
"#,
    );

    let output = fixture
        .command()
        .args(["compose", "--claude", doc.to_str().unwrap()])
        .output()
        .expect("spawn claudine");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert!(
        has_status_block(&stderr) && stderr.contains("(sequence/missing-file)"),
        "the terminal-proxy failure must render a StatusBlock; stderr:\n{stderr}"
    );
    assert!(
        !has_generic_error_line(&stderr),
        "the terminal-proxy failure must not fall back to the generic `Error:` \
         line — a `Box<CompositionError>` reaching `Report::from` unboxed is how \
         this regresses; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("target.md"),
        "the adopted target must be named; stderr:\n{stderr}"
    );
    // Structured `property` path, driven by the real `dispatch_terminal_control`
    // constructor: it names the terminal stack location (`failure[*].proxy`),
    // not a bare `proxy`. Fails against the pre-fix `"proxy"` value.
    assert!(
        stderr.contains("failure[*].proxy"),
        "the block must name the authored `failure[*].proxy` property; \
         stderr:\n{stderr}"
    );
}

/// Plain / piped stderr carries the same information with no escape bytes —
/// the block is not a TTY-only surface.
#[test]
fn status_block_is_plain_and_informative_when_piped() {
    let raw = {
        let fixture = CliProcessFixture::named("claudine-effective-diagnostic-plain");
        let root = fixture.cwd();
        let bin_dir = fixture.bin_dir();
        write_executable(&bin_dir.join(shim_name("claude")), PROVIDER_SHIM);
        let doc = root.join("route.md");
        write(
            &doc,
            "---\ntitle: t\ninitialize:\n    - {proxy: \"no/such/target.md\"}\n---\nBody\n",
        );
        let output = fixture
            .command()
            .args(["compose", "--claude", doc.to_str().unwrap()])
            .output()
            .expect("spawn claudine");
        String::from_utf8_lossy(&output.stderr).into_owned()
    };

    assert!(
        !raw.contains('\u{1b}'),
        "NO_COLOR / piped stderr must carry no ANSI or OSC 8 bytes; stderr:\n{raw:?}"
    );
    assert!(
        raw.contains("no/such/target.md"),
        "plain output lost the reference; stderr:\n{raw}"
    );
}

/// A reserved positional-argument name is a command argument failure, and
/// the classified entry says how to pass the values instead.
#[test]
fn reserved_positional_setter_renders_a_command_argument_entry() {
    let stderr = compose_stderr("---\ntitle: t\n---\nBody\n", &["argv=x"]);
    assert!(stderr.contains("is reserved for the words after the file"), "stderr:\n{stderr}");
    assert!(stderr.contains("(command/invalid-value)"), "stderr:\n{stderr}");
    assert!(has_status_block(&stderr), "stderr:\n{stderr}");
    assert!(!has_generic_error_line(&stderr), "stderr:\n{stderr}");
}

#[test]
fn typed_argument_error_renders_a_block_not_the_generic_line() {
    let stderr = compose_stderr(
        "---\ntitle: t\n---\nBody\n",
        &["--timeout", "not-a-duration"],
    );

    assert!(
        has_status_block(&stderr) && stderr.contains("(command/invalid-value)"),
        "a typed caller duration refusal must render a StatusBlock; \
         stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("not-a-duration"),
        "the rejected value must be named; stderr:\n{stderr}"
    );
}

#[cfg(feature = "test-fixtures")]
#[test]
fn inline_document_failure_preserves_expression_and_proven_source() {
    let fixture = CliProcessFixture::named("claudine-inline-document-entry");
    fixture.install_fake_provider("goose");
    let doc = fixture.cwd().join("inline.md");
    write(&doc, "---\nprompt: \"Hello {{ toupper( }}.\"\n---\nBody\n");
    let marker = fixture.workspace_path().join("launched");
    let output = fixture.command()
        .args(["inline-compose", "--goose", "--no-interactive", doc.to_str().unwrap()])
        .env("PROVIDER_MARKER", &marker).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(stderr.matches("(expression/malformed)").count(), 1, "{stderr}");
    assert!(stderr.contains("`toupper(`"), "{stderr}");
    assert!(stderr.lines().any(|line| line.trim_end().ends_with("inline.md:2")), "the authored line: {stderr}");
    assert!(stderr.contains("▶ prompt: \"Hello {{ toupper( }}.\""), "retained prompt source proves its authored line: {stderr}");
    assert!(!stderr.lines().any(|line| line.trim_end().ends_with('^')), "the field location proves no column: {stderr}");
    assert!(!marker.exists(), "document failure must stop before launch");
    assert!(!stderr.split("(expression/malformed)").nth(1).unwrap().contains('\x1b'), "piped entry must be plain: {stderr}");

}

#[cfg(feature = "test-fixtures")]
#[test]
fn provider_runtime_failure_uses_one_agent_entry() {
    let fixture = CliProcessFixture::named("claudine-inline-provider-entry");
    fixture.install_fake_provider("goose");
    let doc = fixture.cwd().join("inline.md");
    write(&doc, "---\nprompt: Do it\n---\nBody\n");
    let output = fixture.command()
        .args(["inline-compose", "--goose", "--no-interactive", doc.to_str().unwrap()])
        .env("FAKE_DIR", fixture.workspace_path().join("provider-runtime"))
        .env("FAKE_PLAN", "fail").output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(fixture.workspace_path().join("provider-runtime/launch-1.txt").exists(), "provider control must launch: {stderr}");
    assert_eq!(stderr.matches("(agent/exited)").count(), 1, "{stderr}");
    assert!(!stderr.contains("(expression/malformed)"), "runtime failure must retain its own classification: {stderr}");
    assert!(!output.status.success(), "provider failure fails the command: {stderr}");
}

#[cfg(feature = "test-fixtures")]
#[test]
fn an_early_document_entry_precedes_failure_and_finalize_once() {
    let fixture = CliProcessFixture::named("claudine-early-document-entry");
    fixture.install_fake_provider("goose");
    let doc = fixture.cwd().join("early.md");
    write(&doc, "---\ninitialize:\n  - when: \"missing_root() == true\"\n    then: {stderr: unreachable}\nfailure:\n  stderr: FAILURE_MARKER\nfinalize:\n  stderr: FINALIZE_MARKER\n---\nBody\n");
    let marker = fixture.workspace_path().join("launched");
    let output = fixture.command()
        .args(["compose", "--goose", doc.to_str().unwrap()])
        .env("PROVIDER_MARKER", &marker).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let header = "(expression/unknown)";
    assert_eq!(stderr.matches(header).count(), 1, "{stderr}");
    let error = stderr.find(header).unwrap();
    let failure = stderr.find("FAILURE_MARKER").expect("failure runs");
    let finalize = stderr.find("FINALIZE_MARKER").expect("finalize runs");
    assert!(error < failure && failure < finalize, "{stderr}");
    assert!(!marker.exists(), "initialize fails before launch");
    assert!(output.stdout.is_empty(), "no preview on a failed live run");
}
