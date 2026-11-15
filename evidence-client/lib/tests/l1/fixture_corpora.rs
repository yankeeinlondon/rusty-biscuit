//! The frozen corpora are complete: every file a manifest names exists, and
//! every file on disk is named, so a partial copy or a stray edit fails here
//! instead of weakening the port's comparison.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

fn files_under(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("read fixture directory") {
            let path = entry.expect("fixture entry").path();
            if path.is_dir() {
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
fn qualification_cases_and_their_stores_are_complete() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let manifest = json(&root.join("manifest.json"));
    assert_eq!(manifest["generator"], "evidence-client/tests/fixtures/qualification/capture.py");

    let on_disk = files_under(&root);
    let cases = manifest["cases"].as_array().expect("cases");
    assert!(cases.len() >= 1365, "the frozen corpus had 1365 cases, found {}", cases.len());
    let listed: BTreeSet<_> = cases.iter().map(|case| case["file"].as_str().expect("file").to_owned()).collect();
    let case_files: BTreeSet<_> = on_disk.iter().filter(|path| path.starts_with("cases/")).cloned().collect();
    assert_eq!(case_files, listed, "cases/ and the manifest disagree");

    let mut missing = BTreeSet::new();
    let mut require = |path: String| {
        if !on_disk.contains(&path) {
            missing.insert(path);
        }
    };
    for file in &listed {
        let case = json(&root.join(file));
        let mut references = Vec::new();
        strings(&case, &mut references);
        for reference in references {
            let store = reference.split_once('/').map(|(store, _)| store);
            if matches!(store, Some("graphs" | "snapshots" | "values" | "blobs" | "objects")) {
                require(reference.to_owned());
            }
        }
    }
    for path in on_disk.iter().filter(|path| path.starts_with("graphs/")) {
        for object in json(&root.join(path))["objects"].as_array().expect("objects") {
            require(format!("objects/{}", object.as_str().expect("object id")));
        }
    }
    for path in on_disk.iter().filter(|path| path.starts_with("snapshots/")) {
        for file in json(&root.join(path))["files"].as_object().expect("files").values() {
            if let Some(digest) = file["sha256"].as_str() {
                require(format!("blobs/{digest}"));
            }
        }
    }
    assert!(missing.is_empty(), "referenced but absent: {missing:#?}");
}
