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
    fs::write(fixture.cwd().join("doc.yaml"), document).unwrap();
    fixture
}

/// The dry run's `(source line, message)` for each error row, and whether
/// the real run of the same files succeeds.
fn dry_and_real(name: &str, document: &str, extra: &[&str], expected: Option<&str>) -> (Vec<(Option<u64>, String)>, bool) {
    let dry = staged(&format!("{name}-dry"), document);
    let output = dry.command().args(["sequence", "doc.yaml"]).args(extra).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{name}: {error}: {stdout}"));
    let errors = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["severity"] == "error")
        .map(|row| {
            assert_eq!(row["code"].as_str(), expected, "{name}: {row}");
            assert!(row["trail"].as_array().unwrap().iter().any(|frame| frame["property"].as_str().is_some_and(|property| property.ends_with(".with.v"))), "{row}");
            (row["location"]["line"].as_u64(), row["message"].as_str().unwrap().to_string())
        })
        .collect();
    let real = staged(&format!("{name}-real"), document);
    // Approves [`CREATED`]'s command, which `-y` does not.
    crate::common::write_shell_permissions(real.home(), "exact echo {} > data.json\n");
    let marker = real.cwd().join("provider-launched.txt");
    let output = real.command().env("PROVIDER_MARKER", &marker).args(["sequence", "doc.yaml", "-y"]).args(extra).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success() || stderr.contains(expected.expect("a refused input has a classification")), "{name}: {stderr}");
    assert_eq!(marker.exists(), output.status.success(), "{name}: {stderr}");
    (errors, output.status.success())
}

fn task(value: &str) -> String {
    format!("kind: sequence\nagent: goose\nd: 0\nsequence:\n  - name: a\n    prompt: ./c.md\n    with:\n      v: \"{value}\"\n")
}

const GROUP: &str = "kind: sequence\nagent: goose\nd: 0\nsequence:\n  - name: g\n    group:\n      name: legs\n      tasks:\n        - name: l\n          prompt: ./c.md\n          with:\n            v: \"{{ 3 / d }}\"\n";

macro_rules! known_defects {
    ($($name:ident: $document:expr, $line:literal, $args:expr, $code:literal, $reason:literal;)*) => {$(
        #[test]
        fn $name() {
            let (errors, ran) = dry_and_real(stringify!($name), &$document, $args, Some($code));
            assert!(!ran, "the real run succeeds");
            let [(line, message)] = errors.as_slice() else { panic!("{errors:?}") };
            assert_eq!(*line, Some($line), "{message}");
            assert!(message.contains($reason), "{message}");
        }
    )*};
}

known_defects! {
    unknown_function_in_with_is_located: task("{{ nosuchfn(1) }}"), 8, &[], "expression/unknown", "nosuchfn";
    division_by_zero_in_with_is_located: task("{{ 3 / d }}"), 8, &[], "expression/arguments/invalid-value", "divides by zero";
    invalid_arity_in_with_is_located: task("{{ upper(1, 2, 3) }}"), 8, &[], "expression/arguments/too-many", "upper";
    // A supplied value still leaves the task responsible for evaluating with.
    overridden_with_is_still_evaluated: task("{{ 3 / 0 }}"), 8, &["v=ok"], "expression/arguments/invalid-value", "divides by zero";
    a_group_legs_with_failure_is_located: GROUP.to_string(), 12, &[], "expression/arguments/invalid-value", "divides by zero";
}

const WRITTEN: &str = "kind: sequence\nagent: goose\nd: 0\nsequence:\n  - name: set\n    side_effect:\n      set: {d: 1}\n  - name: a\n    prompt: ./c.md\n    with:\n      v: \"{{ 3 / d }}\"\n";
const CREATED: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: write\n    shell: \"echo {} > data.json\"\n  - name: a\n    prompt: ./c.md\n    with:\n      v: \"{{ load_data('./data.json') }}\"\n";
const GUARDED: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: skipped\n    prompt: ./c.md\n    when: \"false\"\n    with:\n      v: \"{{ nosuchfn(1) }}\"\n  - name: a\n    prompt: ./c.md\n";

macro_rules! deferred_defects {
    ($($name:ident: $document:expr;)*) => {$(
        #[test]
        fn $name() {
            let (errors, ran) = dry_and_real(stringify!($name), $document, &[], None);
            assert!(ran, "the real run fails");
            assert!(errors.is_empty(), "{errors:?}");
        }
    )*};
}

deferred_defects! {
    with_can_read_a_value_changed_by_an_earlier_step: WRITTEN;
    with_can_read_a_file_created_by_an_earlier_step: CREATED;
    with_is_not_evaluated_on_a_skipped_step: GUARDED;
}
