//! Golden digests: every frozen plan is its own canonical text, and its
//! SHA-256 is the one the corpus manifest records.

use evidence_client::canonical::load_strict;
use evidence_client::plan_contract::{canonical_plan, plan_sha256};

#[test]
fn frozen_plans_are_canonical_and_hash_to_the_manifest_digest() {
    let corpus = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
    let manifest = load_strict(&std::fs::read(corpus.join("manifest.json")).unwrap(), 1 << 24).unwrap();
    let mut checked = 0;
    for case in manifest.as_object().unwrap().get("cases").unwrap().as_array().unwrap() {
        let case = case.as_object().unwrap();
        let name = case.get("name").unwrap().as_str().unwrap();
        let Some(expected) = case.get("plan_sha256").and_then(|digest| digest.as_str()) else {
            continue;
        };
        let bytes = std::fs::read(corpus.join("cases").join(name).join("plan.json")).unwrap();
        let plan = load_strict(&bytes, 1 << 24).unwrap();
        assert_eq!(canonical_plan(&plan).as_bytes(), bytes.as_slice(), "{name}");
        assert_eq!(plan_sha256(&plan), expected, "{name}");
        checked += 1;
    }
    assert_eq!(checked, 17, "every case that writes a plan");
}
