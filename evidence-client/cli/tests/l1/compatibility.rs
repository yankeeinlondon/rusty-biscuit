//! `evidence-client compatibility` reports the generations the library
//! accepts, so a caller can refuse a binary before handing it documents.

use std::process::Command;

use evidence_client::contracts::{EXISTING, INTRODUCED};

#[test]
fn compatibility_prints_the_library_generation_table() {
    let output = Command::new(biscuit_test_harness::bin_exe!("evidence-client"))
        .arg("compatibility")
        .output()
        .expect("run evidence-client");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON on stdout");

    assert_eq!(document["kind"], "compatibility");
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["client_version"], env!("CARGO_PKG_VERSION"));
    for (section, generations) in [("existing", EXISTING), ("introduced", INTRODUCED)] {
        let table = document[section].as_object().expect(section);
        assert_eq!(table.len(), generations.len(), "{section}");
        for generation in generations {
            assert_eq!(table[generation.kind], generation.version, "{section}.{}", generation.kind);
        }
    }
    assert_eq!(document["existing"]["collection"], 3);
    // The highest plan generation read; the planner writes 12 by default.
    assert_eq!(document["existing"]["resolved-plan"], 13);
    // The transport generations activation requires (plan Rule 15).
    assert_eq!(document["introduced"]["inbox_submission"], 2);
    assert_eq!(document["introduced"]["hosted_observation_envelope"], 2);
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    let output = Command::new(biscuit_test_harness::bin_exe!("evidence-client"))
        .arg("no-such-command")
        .output()
        .expect("run evidence-client");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}
