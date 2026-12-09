//! F3/L1: a recovery `delay` is checked by the same lifecycle validator
//! through both document entry points, a Markdown prompt's frontmatter and a
//! YAML sequence's root.
//!
//! Each entry point has a control that prepares cleanly and one edit that
//! the passive check refuses as `lifecycle/invalid-value/duration`, located
//! at the delay of the file that holds it. The check launches no provider.

use std::fs;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

/// The passive check's exit code and JSON envelope.
fn dry_run(fixture: &CliProcessFixture, args: &[&str]) -> (Option<i32>, Value) {
    let marker = fixture.cwd().join("provider.marker");
    let output = fixture.command().env("NO_COLOR", "1").env("PROVIDER_MARKER", &marker)
        .args(args).args(["--dry-run", "--json"]).output().unwrap();
    assert!(!marker.exists(), "the passive check launched a provider");
    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let envelope = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("{error}: {stdout}\n{}", String::from_utf8_lossy(&output.stderr)));
    (output.status.code(), envelope)
}

fn duration_rows(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "lifecycle/invalid-value/duration").collect()
}

fn fixture(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

fn assert_located(row: &Value, file: &str, property: &str, event: &str, reason: &str) {
    assert_eq!(row["detail"]["property"], property, "{row:#}");
    assert_eq!(row["detail"]["event"], event, "{row:#}");
    assert_eq!(row["detail"]["reason"], reason, "{row:#}");
    let location = row["location"]["file"].as_str().or_else(|| row["file"].as_str()).unwrap_or_else(|| panic!("{row:#}"));
    assert!(location.replace('\\', "/").ends_with(file), "{row:#}");
}

const DOC: &str = "---\ntitle: paced\nfailure:\n    - resume: {message: continue, delay: \"2s\", backoff: exponential}\n---\nDo the work.\n";

#[test]
fn a_markdown_resume_delay_prepares_and_a_malformed_one_is_located() {
    let control = fixture("recovery-delay-md-control", &[("doc.md", DOC)]);
    let (status, envelope) = dry_run(&control, &["compose", "doc.md", "--goose"]);
    assert_eq!(status, Some(0), "{envelope:#}");
    assert!(duration_rows(&envelope).is_empty(), "{envelope:#}");

    let edited = DOC.replacen("delay: \"2s\"", "delay: \"2 mins\"", 1);
    assert_ne!(edited, DOC);
    let refused = fixture("recovery-delay-md-refused", &[("doc.md", &edited)]);
    let (status, envelope) = dry_run(&refused, &["compose", "doc.md", "--goose"]);
    assert_ne!(status, Some(0), "{envelope:#}");
    let rows = duration_rows(&envelope);
    let [row] = rows.as_slice() else { panic!("{envelope:#}") };
    assert_located(row, "doc.md", "failure[0].resume.delay", "failure", "malformed");
    assert_eq!((row["detail"]["duration_fault"].as_str(), row["detail"]["unit"].as_str()), (Some("unknown_unit"), Some("mins")), "{row:#}");
}

const SEQUENCE: &str = "kind: sequence\nagent: goose\nfailure:\n  - retry: {delay: \"2s\"}\nsequence:\n  - name: t\n    task: ./task.yaml\n";
const TASK: &str = "kind: task\nprompt: ./p.md\n";

fn sequence_files(sequence: &str) -> [(&'static str, String); 3] {
    [("seq.yaml", sequence.to_string()), ("task.yaml", TASK.to_string()), ("p.md", "do it\n".to_string())]
}

fn sequence_fixture(name: &str, sequence: &str) -> CliProcessFixture {
    let files = sequence_files(sequence);
    fixture(name, &files.iter().map(|(a, b)| (*a, b.as_str())).collect::<Vec<_>>())
}

// The control and the refused edit are separate tests: each is one `claudine`
// spawn, which on a loaded Windows runner kept the pair over the 5 s budget.
#[test]
fn a_yaml_sequence_retry_delay_prepares() {
    let control = sequence_fixture("recovery-delay-seq-control", SEQUENCE);
    let (status, envelope) = dry_run(&control, &["sequence", "seq.yaml"]);
    assert_eq!(status, Some(0), "{envelope:#}");
    assert!(duration_rows(&envelope).is_empty(), "{envelope:#}");
}

#[test]
fn a_yaml_sequence_zero_retry_delay_is_located() {
    let edited = SEQUENCE.replacen("delay: \"2s\"", "delay: \"0s\"", 1);
    assert_ne!(edited, SEQUENCE);
    let refused = sequence_fixture("recovery-delay-seq-refused", &edited);
    let (status, envelope) = dry_run(&refused, &["sequence", "seq.yaml"]);
    assert_ne!(status, Some(0), "{envelope:#}");
    let rows = duration_rows(&envelope);
    let [row] = rows.as_slice() else { panic!("{envelope:#}") };
    assert_located(row, "seq.yaml", "failure[0].retry.delay", "failure", "non_positive");
}
