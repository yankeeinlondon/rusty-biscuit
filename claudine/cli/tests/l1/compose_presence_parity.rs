//! Claudine's launch and completion gates follow Darkmatter's presence end
//! to end: through a real `claudine compose`, `required` asks only whether
//! the key was written. A null-admitting type (`null`, `unknown`, a union
//! with a `null` arm) accepts a written `null` but never cancels `required`;
//! a concrete `required` property and a required list of `unknown` items
//! reject `null` as a wrong type. A value that fails an *optional* nullable
//! union's concrete arm is dropped with a warning.
//!
//! Each row launches a stub provider that records that it ran, so the row
//! shows which gate decided: a launch-gate failure never starts the provider;
//! a completion-gate failure starts it and then fails the run. Darkmatter's
//! own surfaces are covered by its `schemas_effective_presence` suite.
//!
//! Every required property is `eager`: a prompt's launch gate judges only
//! eager presence, and these rows need it to judge presence at launch.

use std::path::Path;

use crate::common;
use common::{CliProcessFixture, write};

const SCHEMA: &str = concat!(
    "$schema:\n",
    "  a: 'null(required; eager)'\n",
    "  b: 'unknown(required; eager)'\n",
    "  c: ['string(required; eager; min(3))', 'null']\n",
    "  d: 'string(required; eager)'\n",
    "  e: 'unknown[](required; eager)'\n",
    "  f: ['string(min(3))', 'null']\n",
);

#[cfg(unix)]
fn write_provider_stub(bin_dir: &Path) {
    common::write_executable(
        &bin_dir.join("goose"),
        "#!/bin/sh\n: > \"$PROVIDER_MARKER\"\nprintf 'done\\n'\nexit 0\n",
    );
}

// A built binary, not a `.cmd` shim: Rust refuses to pass the multi-line
// prompt argument to a batch file ("batch file arguments are invalid"). Its
// marker mode honors `PROVIDER_MARKER` as the Unix stub does.
#[cfg(windows)]
fn write_provider_stub(bin_dir: &Path) {
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        bin_dir.join("goose.exe"),
    )
    .unwrap();
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// Both gates passed and the run succeeded.
    Succeeded,
    /// The launch gate passed, the provider ran, and completion failed.
    FailedAtCompletion,
    /// The launch gate failed; the provider never started.
    FailedAtLaunch,
}

fn compose(values: &str) -> (Outcome, String) {
    let fixture = CliProcessFixture::named("compose-presence-parity");
    write_provider_stub(fixture.bin_dir());
    let marker = fixture.cwd().join("provider-ran");
    let document = fixture.cwd().join("prompt.md");
    write(&document, &format!("---\n{SCHEMA}{values}---\nBody.\n"));

    let output = fixture
        .command()
        .env("PROVIDER_MARKER", &marker)
        .args(["compose", "--goose"])
        .arg(&document)
        .output()
        .expect("claudine runs");
    let stderr = common::strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(!fixture.audio_spool().exists(), "no lifecycle audio is published");
    let outcome = match (output.status.success(), marker.exists()) {
        (true, true) => Outcome::Succeeded,
        (false, true) => Outcome::FailedAtCompletion,
        (false, false) => Outcome::FailedAtLaunch,
        (true, false) => panic!("the run succeeded without starting the provider:\n{stderr}"),
    };
    (outcome, stderr)
}

/// One test per row: each spawns one `claudine compose`.
macro_rules! presence_rows {
    ($($name:ident: $values:expr => $expected:expr, $evidence:expr;)*) => {$(
        #[test]
        fn $name() {
            let (outcome, stderr) = compose($values);
            assert_eq!(outcome, $expected, "stderr:\n{stderr}");
            let evidence: &[&str] = $evidence;
            for &property in evidence {
                assert!(stderr.contains(property), "stderr lacks `{property}`:\n{stderr}");
            }
            if outcome == Outcome::FailedAtCompletion {
                assert_eq!(stderr.matches("(output/invalid-value)").count(), 1, "{stderr}");
            }
        }
    )*};
}

/// A `start` effect that rewrites values between the two gates, so the
/// completion gate judges what the launch gate never saw.
const CLEAR_AT_START: &str = "start:\n    - {set: {a: null, b: null, c: null}}\n";

presence_rows! {
    // Control row: every requirement met, the null-admitting ones by `null`.
    null_admitting_properties_may_be_explicitly_null:
        "a: null\nb: null\nc: null\nd: present\ne: [1, x, null]\n" => Outcome::Succeeded, &[];
    // A null-admitting type does not make its key optional.
    null_admitting_required_properties_must_be_written:
        "d: present\ne: []\n" => Outcome::FailedAtLaunch, &["(parameters/missing)", "Missing Parameter: a", "Missing Parameter: b", "Missing Parameter: c"];
    // The required properties are `eager`, so the launch gate demands them;
    // a non-eager one would wait for the completion gate.
    an_omitted_required_string_fails_before_launch:
        "a: null\nb: null\nc: null\ne: []\n" => Outcome::FailedAtLaunch, &["(parameters/missing)", "`d` (string) is required and has no value"];
    an_omitted_required_unknown_list_fails_before_launch:
        "a: null\nb: null\nc: null\nd: present\n" => Outcome::FailedAtLaunch, &["(parameters/missing)", "`e` (unknown[]) is required and has no value"];
    nullables_cleared_by_start_pass_completion:
        &format!("a: null\nb: x\nc: abc\nd: present\ne: []\n{CLEAR_AT_START}") => Outcome::Succeeded, &[];
    a_required_string_cleared_by_start_fails_completion:
        "a: null\nb: null\nc: null\nd: present\ne: []\nstart:\n    - {set: {d: null}}\n" => Outcome::FailedAtCompletion, &["(output/invalid-value)", "d: string (invalid)", "`d` has the wrong type; the validator reported: null is not of type \"string\""];
    a_required_unknown_list_cleared_by_start_fails_completion:
        "a: null\nb: null\nc: null\nd: present\ne: []\nstart:\n    - {set: {e: null}}\n" => Outcome::FailedAtCompletion, &["(output/invalid-value)", "e: unknown[] (invalid)", "`e` has the wrong type; the validator reported: null is not of type \"array\""];
    // Claudine's consumer policy for an invalid *optional* value: it is
    // dropped with a warning rather than failing the run.
    a_short_value_in_an_optional_nullable_union_is_dropped:
        "a: null\nb: null\nc: null\nd: present\ne: []\nf: ab\n" => Outcome::Succeeded, &["Parameter: f", "The run discarded this optional value and goes on without it."];
    // A required one is not dropped: the run fails before launch.
    a_short_value_in_a_required_nullable_union_fails_before_launch:
        "a: null\nb: null\nc: ab\nd: present\ne: []\n" => Outcome::FailedAtLaunch, &[];
}
