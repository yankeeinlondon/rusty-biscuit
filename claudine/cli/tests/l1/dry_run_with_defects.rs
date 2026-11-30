//! A task's `with:` entry that fails over values already known before the run
//! fails the task at its turn, so a dry run reports it, at the entry. One
//! that reads what the run writes first, or a task its guard may skip, is
//! left to the run.

use std::fs;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const CHILD: &str = "---\nagent: goose\n---\nRead {{ v }}.\n";

fn staged(name: &str, document: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    fs::write(fixture.cwd().join("c.md"), CHILD).unwrap();
    fs::write(fixture.cwd().join("doc.md"), document).unwrap();
    fixture
}

/// The dry run's `(source line, message)` for each error row, and whether
/// the real run of the same files succeeds.
fn dry_and_real(name: &str, document: &str, extra: &[&str]) -> (Vec<(Option<u64>, String)>, bool) {
    let dry = staged(&format!("{name}-dry"), document);
    let output = dry.command().args(["sequence", "doc.md"]).args(extra).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{name}: {error}: {stdout}"));
    let errors = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["severity"] == "error")
        .map(|row| {
            assert_eq!(row["code"], "composition.lifecycle_invalid", "{name}: {row}");
            (row["source"]["line"].as_u64(), row["message"].as_str().unwrap().to_string())
        })
        .collect();
    let real = staged(&format!("{name}-real"), document);
    let marker = real.cwd().join("provider-launched.txt");
    let output = real.command().env("PROVIDER_MARKER", marker).args(["sequence", "doc.md", "-y"]).args(extra).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success() || stderr.contains("could not be resolved"), "{name}: {stderr}");
    (errors, output.status.success())
}

fn task(value: &str) -> String {
    format!("---\nagent: goose\nd: 0\nsequence:\n  - name: a\n    prompt: ./c.md\n    with:\n      v: \"{value}\"\n---\n")
}

#[test]
fn a_with_entry_that_fails_over_known_values_is_a_finding() {
    let group = "---\nagent: goose\nd: 0\nsequence:\n  - name: g\n    group:\n      name: legs\n      tasks:\n        - name: l\n          prompt: ./c.md\n          with:\n            v: \"{{ 3 / d }}\"\n---\n";
    let cases: [(&str, String, u64, &[&str]); 5] = [
        ("unknown-function", task("{{ nosuchfn(1) }}"), 8, &[]),
        ("division", task("{{ 3 / d }}"), 8, &[]),
        ("arity", task("{{ upper(1, 2, 3) }}"), 8, &[]),
        // A caller's value replaces what the document reads, but the task's
        // turn still evaluates the entry.
        ("under-a-setter", task("{{ 3 / 0 }}"), 8, &["v=ok"]),
        ("group-leg", group.to_string(), 12, &[]),
    ];
    std::thread::scope(|scope| {
        for (name, document, line, extra) in &cases {
            scope.spawn(move || {
                let (errors, ran) = dry_and_real(&format!("with-defect-{name}"), document, extra);
                assert!(!ran, "{name}: the real run succeeds");
                let [(at, message)] = errors.as_slice() else { panic!("{name}: {errors:?}") };
                assert_eq!(*at, Some(*line), "{name}: {message}");
                assert!(message.contains("with.v` could not be resolved"), "{name}: {message}");
            });
        }
    });
}

#[test]
fn a_with_entry_the_run_may_change_or_skip_is_not_a_finding() {
    let written = "---\nagent: goose\nd: 0\nsequence:\n  - name: set\n    side_effect:\n      set: {d: 1}\n  - name: a\n    prompt: ./c.md\n    with:\n      v: \"{{ 3 / d }}\"\n---\n";
    let created = "---\nagent: goose\nsequence:\n  - name: write\n    shell: \"echo {} > data.json\"\n  - name: a\n    prompt: ./c.md\n    with:\n      v: \"{{ load_data('./data.json') }}\"\n---\n";
    let guarded = "---\nagent: goose\nsequence:\n  - name: skipped\n    prompt: ./c.md\n    when: \"false\"\n    with:\n      v: \"{{ nosuchfn(1) }}\"\n  - name: a\n    prompt: ./c.md\n---\n";
    let cases = [("runtime-write", written), ("created-by-a-command", created), ("guarded", guarded)];
    std::thread::scope(|scope| {
        for (name, document) in cases {
            scope.spawn(move || {
                let (errors, ran) = dry_and_real(&format!("with-late-{name}"), document, &[]);
                assert!(ran, "{name}: the real run fails");
                assert!(errors.is_empty(), "{name}: {errors:?}");
            });
        }
    });
}
