//! The client's generation table agrees with the Python and Rust owners of
//! the existing document versions, so a bump on either side fails here
//! rather than splitting readers.

use evidence_client::contracts::{self, EXISTING, INTRODUCED};

/// The integer assigned to `name` at the start of a line (`NAME = 7` in
/// Python, `const NAME: u32 = 5;` in Rust).
fn assigned(source: &str, name: &str) -> u32 {
    source
        .lines()
        .map(|line| line.trim_start().trim_start_matches("const "))
        .filter_map(|line| line.strip_prefix(name))
        .filter(|rest| rest.starts_with([' ', '=', ':']))
        .find_map(|rest| rest.split_once('=')?.1.trim().trim_end_matches(';').parse().ok())
        .unwrap_or_else(|| panic!("no integer assignment to {name}"))
}

fn version(kind: &str) -> u32 {
    contracts::generation(kind).unwrap_or_else(|| panic!("{kind} missing")).version
}

#[test]
fn existing_generations_match_schema_py() {
    let schema = include_str!("../../../../scripts/ci/schema.py");
    for (kind, constant) in [
        ("collection", "COLLECTION_SCHEMA_VERSION"),
        ("receipt", "RECEIPT_SCHEMA_VERSION"),
        ("legacy-receipt", "LEGACY_RECEIPT_SCHEMA_VERSION"),
        ("scope-receipt", "SCOPE_RECEIPT_SCHEMA_VERSION"),
        ("certification", "CERTIFICATION_SCHEMA_VERSION"),
        ("expected-listing", "EXPECTED_MANIFEST_SCHEMA_VERSION"),
        ("completion", "COMPLETION_RECORD_SCHEMA_VERSION"),
        // The highest generation read, which is not the one written.
        ("resolved-plan", "REPORTING_PLAN_SCHEMA_VERSION"),
    ] {
        assert_eq!(version(kind), assigned(schema, constant), "{kind} vs schema.py::{constant}");
    }
}

#[test]
fn the_plan_generation_written_and_the_generation_read_match_schema_py() {
    let schema = include_str!("../../../../scripts/ci/schema.py");
    assert_eq!(contracts::RESOLVED_PLAN_SCHEMA_VERSION, assigned(schema, "RESOLVED_PLAN_SCHEMA_VERSION"));
    assert_eq!(contracts::REPORTING_PLAN_SCHEMA_VERSION, assigned(schema, "REPORTING_PLAN_SCHEMA_VERSION"));
    assert_eq!(contracts::PREDECESSOR_PLAN_SCHEMA_VERSION, assigned(schema, "PREDECESSOR_PLAN_SCHEMA_VERSION"));
    assert_eq!(
        contracts::PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
        assigned(schema, "PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION")
    );
    assert_eq!(version("resolved-plan"), contracts::REPORTING_PLAN_SCHEMA_VERSION);
    const { assert!(contracts::RESOLVED_PLAN_SCHEMA_VERSION < contracts::REPORTING_PLAN_SCHEMA_VERSION) };
}

/// The generations read only as stored history, and the retired field they
/// carry, agree with the generated contract.
#[test]
fn the_historical_plan_generations_match_the_frozen_contract() {
    let contract: serde_json::Value =
        serde_json::from_str(include_str!("../../../../.github/ci/schemas/contract.json")).expect("JSON");
    let plan = &contract["resolved_plan"];
    let historical: Vec<u64> =
        plan["historical_schema_versions"].as_array().expect("a list").iter().filter_map(serde_json::Value::as_u64).collect();
    let pinned: Vec<u64> = evidence_client::plan_contract::HISTORICAL_PLAN_SCHEMA_VERSIONS.iter().copied().map(u64::from).collect();
    assert_eq!(historical, pinned);
    assert_eq!(plan["historical_reporting_schema_version"], contracts::HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION);
    assert_eq!(plan["historical_document"], serde_json::json!({"archive_guard": true}));
    assert_eq!(plan["readable_schema_versions"], serde_json::json!([
        contracts::EARLIER_PLAN_SCHEMA_VERSION, contracts::EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
        contracts::PREDECESSOR_PLAN_SCHEMA_VERSION, contracts::PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
        contracts::RESOLVED_PLAN_SCHEMA_VERSION, contracts::REPORTING_PLAN_SCHEMA_VERSION
    ]));
    let readable: Vec<u64> = evidence_client::plan_contract::READABLE_PLAN_SCHEMA_VERSIONS.iter().copied().map(u64::from).collect();
    assert_eq!(plan["readable_schema_versions"], serde_json::json!(readable));
    let reporting: Vec<u64> = evidence_client::plan_contract::REPORTING_PLAN_SCHEMA_VERSIONS.iter().copied().map(u64::from).collect();
    assert_eq!(plan["reporting_schema_versions"], serde_json::json!(reporting));
    let maintenance: Vec<u64> =
        evidence_client::plan_contract::MAINTENANCE_PLAN_SCHEMA_VERSIONS.iter().copied().map(u64::from).collect();
    assert_eq!(plan["maintenance_schema_versions"], serde_json::json!(maintenance));
    assert_eq!(plan["predecessor_schema_version"], contracts::PREDECESSOR_PLAN_SCHEMA_VERSION);
    assert_eq!(plan["predecessor_reporting_schema_version"], contracts::PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION);
    assert!(plan["document"].get("archive_guard").is_none(), "the current generations retired the scan scope");
}

#[test]
fn results_generation_matches_ci_rollup() {
    let rollup = include_str!("../../../../scripts/ci-rollup.rs");
    assert_eq!(version("results"), assigned(rollup, "RESULT_SCHEMA_VERSION"));
}

#[test]
fn slice_proof_generation_matches_ci_rollup() {
    let rollup = include_str!("../../../../scripts/ci-rollup.rs");
    assert!(rollup.contains(r#"const COVERAGE_PROOF_KIND: &str = "ci_slice_proof";"#), "the rollup writes another kind");
    assert_eq!(version("ci_slice_proof"), assigned(rollup, "COVERAGE_PROOF_SCHEMA_VERSION"));
}

#[test]
fn introduced_documents_advertise_their_current_generations_and_names_are_unique() {
    // `cell_record`, `inbox_submission`, and `hosted_observation_envelope`
    // 2 are read capabilities: writers keep version 1 until a document
    // carries attempt proofs. `ci_post_merge_record` is read at 1 and 2,
    // `retention_certificate` at 1 and 2, and `sweep_manifest` at 1 to 3.
    const SECOND_GENERATION: &[&str] = &[
        "cell_index", "main_pointer", "sweep_pointer", "release_manifest", "cell_record",
        "inbox_submission", "hosted_observation_envelope", "ci_post_merge_record", "retention_certificate",
    ];
    const THIRD_GENERATION: &[&str] = &["sweep_manifest"];
    for generation in INTRODUCED {
        let expected = if THIRD_GENERATION.contains(&generation.kind) {
            3
        } else if SECOND_GENERATION.contains(&generation.kind) {
            2
        } else {
            1
        };
        assert_eq!(generation.version, expected, "{}", generation.kind);
    }
    let mut kinds: Vec<_> = EXISTING.iter().chain(INTRODUCED).map(|generation| generation.kind).collect();
    let total = kinds.len();
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds.len(), total, "a document kind is listed twice");
    assert!(contracts::generation("no-such-document").is_none());
}

/// `anchors certify` writes `outcome.json` as `anchor_certification_outcome`
/// version 1 (asserted on the written bytes in `certify_attempt`), so
/// `evidence-client compatibility` advertises that generation.
#[test]
fn the_certification_outcome_the_client_writes_is_advertised() {
    assert_eq!(version("anchor_certification_outcome"), 1);
}

/// Protected ingestion reads the run record at 1 and 2 and writes the
/// run-record set, so a pin advertises each generation it handles, and the
/// Python writer's version is the one advertised.
#[test]
fn the_run_record_generations_are_advertised() {
    let writer = include_str!("../../../../scripts/ci/post_merge_report.py");
    let line = writer.lines().find(|line| line.starts_with("RECORD_SCHEMA_VERSION = ")).expect("the writer's version");
    let written: u32 = line.trim_start_matches("RECORD_SCHEMA_VERSION = ").trim().parse().expect("an integer");
    assert_eq!(version("ci_post_merge_record"), written);
    assert_eq!(version("ci_post_merge_record"), 2);
    for kind in [
        "ci_build_classification",
        "ci_run_record_manifest",
        "ci_run_record_start",
        "ci_run_record_ref",
        "ci_run_record_receipt",
        "ci_ingestion_source",
    ] {
        assert_eq!(version(kind), 1, "{kind}");
    }
}
