//! A `--timeout`, `--step-timeout`, or `--stall-timeout` value the duration
//! grammar rejects stops `compose`, `inline-compose`, and `sequence` before
//! they read the document, so the dry run reports it as one error under the
//! root (`command/invalid-value`, the real refusal's code). Valid
//! values are clean, and their real run launches once.
//!
//! The real runs use the compiled `claudine-fake-goose`, which appends one
//! line per launch to `PROVIDER_MARKER`; no dry run launches it.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::CliProcessFixture;

/// Each command's document, run on Goose.
const DOCUMENTS: &[(&str, &str)] = &[
    ("doc.md", "---\nagent: goose\n---\nHello.\n"),
    ("inline.md", "---\nagent: goose\nprompt: Say hello.\n---\n"),
    ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: child\n    prompt: child.md\n"),
    ("child.md", "Do it.\n"),
];

fn staged(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (path, text) in DOCUMENTS {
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

/// Runs `command file flags` as a dry run and for real, each in its own
/// fixture. With `refused`, the dry run exits 2 with one error, at the
/// root, naming `flag`, and the real run exits 1 having launched nothing;
/// otherwise the dry run is clean and the real run launches once.
fn cell(name: &str, command: &str, file: &str, flags: &[&str], refused: Option<&str>) {
    let dry = staged(&format!("{name}-dry"));
    let output = dry.command().args([command, file]).args(flags).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let errors: Vec<&Value> =
        envelope["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
    assert_eq!(launches(&dry), 0, "a dry run launched a provider");

    let real = staged(&format!("{name}-real"));
    let live = real.command().env("PROVIDER_MARKER", marker(&real)).args([command, file]).args(flags).output().unwrap();
    let stderr = String::from_utf8_lossy(&live.stderr);
    match refused {
        Some(flag) => {
            assert_eq!(output.status.code(), Some(2), "{envelope:#}");
            assert_eq!(errors.len(), 1, "{envelope:#}");
            assert_eq!(errors[0]["code"], "command/invalid-value", "{envelope:#}");
            assert_eq!(errors[0]["origin"], "caller", "{envelope:#}");
            assert!(errors[0].get("location").is_none(), "a flag is not a file: {envelope:#}");
            assert_eq!(errors[0]["detail"]["option"], flag, "{envelope:#}");
            assert_eq!(errors[0]["detail"]["value"], "abc", "{envelope:#}");
            assert_eq!(errors[0]["detail"]["reason"], "invalid_duration", "{envelope:#}");
            let message = errors[0]["message"].as_str().unwrap_or_default();
            assert!(message.contains(flag) && message.contains("abc") && message.contains("is not a usable duration"), "{envelope:#}");
            assert!(errors[0].get("trail").and_then(Value::as_array).is_none_or(Vec::is_empty), "under the root: {envelope:#}");
            assert_eq!((live.status.code(), launches(&real)), (Some(1), 0), "{stderr}");
            let live_words = crate::common::report_words(&stderr);
            assert_eq!(live_words.matches("(command/invalid-value)").count(), 1, "{stderr}");
            assert!(live_words.contains(flag) && live_words.contains("abc"), "{stderr}");
        }
        None => {
            assert_eq!(output.status.code(), Some(0), "{envelope:#}");
            assert!(errors.is_empty(), "{envelope:#}");
            // The launch is what the flags no longer stop; `inline-compose`
            // then fails on its own, since the fake agent writes no body back.
            assert_eq!(launches(&real), 1, "{stderr}");
        }
    }
}

macro_rules! commands {
    ($($name:ident: $command:expr, $file:expr;)*) => {$(
        mod $name {
            #[test]
            fn invalid_timeout() {
                super::cell(concat!("duration-", stringify!($name), "-timeout"), $command, $file, &["--timeout", "abc"], Some("--timeout"));
            }

            #[test]
            fn invalid_step_timeout() {
                super::cell(concat!("duration-", stringify!($name), "-step"), $command, $file, &["--step-timeout", "abc"], Some("--step-timeout"));
            }

            #[test]
            fn invalid_stall_timeout() {
                super::cell(concat!("duration-", stringify!($name), "-stall"), $command, $file, &["--stall-timeout", "abc"], Some("--stall-timeout"));
            }

            #[test]
            fn valid_durations() {
                super::cell(
                    concat!("duration-", stringify!($name), "-valid"),
                    $command,
                    $file,
                    &["--timeout", "30s", "--step-timeout", "30s", "--stall-timeout", "0s"],
                    None,
                );
            }
        }
    )*};
}

commands! {
    compose: "compose", "doc.md";
    inline_compose: "inline-compose", "inline.md";
    sequence: "sequence", "seq.yaml";
}
