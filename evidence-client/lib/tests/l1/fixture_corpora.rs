//! The frozen corpora are complete: every file a manifest names exists, and
//! every file on disk is named, so a partial copy or a stray edit fails here
//! instead of weakening the port's comparison.
//!
//! The qualification corpus is checked in independently scheduled tests: the
//! case inventory, [`CASE_SHARDS`] shards of case-file references, and the
//! graph and snapshot stores. One test reading the whole corpus passed alone
//! and exceeded the L1 budget in a Windows package run.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

/// Shards of the qualification case files, by manifest index modulo this
/// count. Each shard has its own `qualification_case_references_resolve_shard_*`
/// test; `every_qualification_case_belongs_to_exactly_one_shard` checks the
/// tests cover `0..CASE_SHARDS` and that no shard outgrows [`SHARD_CASE_LIMIT`].
const CASE_SHARDS: usize = 8;
const SHARD_CASE_LIMIT: usize = 200;

/// The stores a case file may reference, each a directory of the corpus.
const STORES: [&str; 5] = ["graphs", "snapshots", "values", "blobs", "objects"];

fn files_under(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("read fixture directory") {
            let entry = entry.expect("fixture entry");
            // The entry's own type needs no extra `stat` per file, which
            // costs most on Windows.
            let path = entry.path();
            if entry.file_type().expect("fixture entry type").is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(root).expect("under root");
                let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
                found.insert(parts.join("/"));
            }
        }
    }
    found
}

/// The corpus-relative paths (`store/name`) of every file in `stores`.
fn store_files(root: &Path, stores: &[&str]) -> BTreeSet<String> {
    stores
        .iter()
        .flat_map(|store| files_under(&root.join(store)).into_iter().map(move |file| format!("{store}/{file}")))
        .collect()
}

fn json(path: &Path) -> Value {
    let text = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_slice(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn strings<'a>(value: &'a Value, into: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => into.push(text),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(map) => map.values().for_each(|item| strings(item, into)),
        _ => {}
    }
}

/// The qualification manifest's case list, after checking its generator and
/// that no case was lost.
fn qualification_cases(root: &Path) -> Vec<Value> {
    let mut manifest = json(&root.join("manifest.json"));
    assert_eq!(manifest["generator"], "evidence-client/tests/fixtures/qualification/capture.py");
    let Value::Array(cases) = manifest["cases"].take() else { panic!("cases") };
    assert!(cases.len() >= 1365, "the frozen corpus had 1365 cases, found {}", cases.len());
    cases
}

fn assert_resolved(missing: &BTreeSet<String>) {
    assert!(missing.is_empty(), "referenced but absent: {missing:#?}");
}

/// Every store reference of the case files in `shard` names a file on disk.
fn case_shard_resolves(root: &Path, shard: usize) {
    let cases = qualification_cases(root);
    let on_disk = store_files(root, &STORES);
    let mut missing = BTreeSet::new();
    for case in cases.iter().skip(shard).step_by(CASE_SHARDS) {
        let case = json(&root.join(case["file"].as_str().expect("file")));
        let mut references = Vec::new();
        strings(&case, &mut references);
        for reference in references {
            let store = reference.split_once('/').map(|(store, _)| store);
            if store.is_some_and(|store| STORES.contains(&store)) && !on_disk.contains(reference) {
                missing.insert(reference.to_owned());
            }
        }
    }
    assert_resolved(&missing);
}

#[test]
fn parity_manifest_names_exactly_the_files_on_disk() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/parity");
    let manifest = json(&root.join("manifest.json"));
    assert_eq!(manifest["generator"], "evidence-client/tests/fixtures/capture_parity.py");

    let cases = manifest["cases"].as_array().expect("cases");
    assert!(cases.len() >= 268, "the frozen corpus had 268 cases, found {}", cases.len());
    let mut named = BTreeSet::from(["manifest.json".to_owned()]);
    for case in cases {
        for file in case["files"].as_array().expect("files") {
            named.insert(file.as_str().expect("file name").to_owned());
        }
    }
    assert_eq!(files_under(&root), named);
}

#[test]
fn qualification_manifest_lists_exactly_the_case_files() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let cases = qualification_cases(&root);
    let listed: BTreeSet<_> = cases.iter().map(|case| case["file"].as_str().expect("file").to_owned()).collect();
    assert_eq!(store_files(&root, &["cases"]), listed, "cases/ and the manifest disagree");
}

#[test]
fn every_qualification_case_belongs_to_exactly_one_shard() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let cases = qualification_cases(&root);
    assert!(
        cases.len().div_ceil(CASE_SHARDS) <= SHARD_CASE_LIMIT,
        "{} cases need more than {CASE_SHARDS} shards of {SHARD_CASE_LIMIT}; add a shard test",
        cases.len()
    );

    // Each shard test, as written in this file, and the shard it checks.
    let mut tests = Vec::new();
    let mut lines = include_str!("fixture_corpora.rs").lines();
    while let Some(line) = lines.next() {
        let Some(named) = line.strip_prefix("fn qualification_case_references_resolve_shard_") else { continue };
        let named: usize = named.trim_end_matches("() {").parse().expect("shard test index");
        let call = lines.find(|line| line.contains("case_shard_resolves(&root, ")).expect("shard test body");
        let checked: usize = call.trim().trim_start_matches("case_shard_resolves(&root, ").trim_end_matches(");").parse().expect("shard");
        tests.push((named, checked));
    }
    let expected: Vec<_> = (0..CASE_SHARDS).map(|shard| (shard, shard)).collect();
    assert_eq!(tests, expected, "one test per shard, in order, each checking its own shard");
}

#[test]
fn qualification_case_references_resolve_shard_0() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 0);
}

#[test]
fn qualification_case_references_resolve_shard_1() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 1);
}

#[test]
fn qualification_case_references_resolve_shard_2() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 2);
}

#[test]
fn qualification_case_references_resolve_shard_3() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 3);
}

#[test]
fn qualification_case_references_resolve_shard_4() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 4);
}

#[test]
fn qualification_case_references_resolve_shard_5() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 5);
}

#[test]
fn qualification_case_references_resolve_shard_6() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 6);
}

#[test]
fn qualification_case_references_resolve_shard_7() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    case_shard_resolves(&root, 7);
}

#[test]
fn qualification_graph_objects_resolve() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let objects = store_files(&root, &["objects"]);
    let mut missing = BTreeSet::new();
    for path in store_files(&root, &["graphs"]) {
        for object in json(&root.join(&path))["objects"].as_array().expect("objects") {
            let object = format!("objects/{}", object.as_str().expect("object id"));
            if !objects.contains(&object) {
                missing.insert(object);
            }
        }
    }
    assert_resolved(&missing);
}

#[test]
fn qualification_snapshot_blobs_resolve() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let blobs = store_files(&root, &["blobs"]);
    let mut missing = BTreeSet::new();
    for path in store_files(&root, &["snapshots"]) {
        for file in json(&root.join(&path))["files"].as_object().expect("files").values() {
            if let Some(digest) = file["sha256"].as_str() {
                let blob = format!("blobs/{digest}");
                if !blobs.contains(&blob) {
                    missing.insert(blob);
                }
            }
        }
    }
    assert_resolved(&missing);
}
