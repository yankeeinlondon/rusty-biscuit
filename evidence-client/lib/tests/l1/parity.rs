//! Every frozen Python answer in `tests/fixtures/parity/manifest.json`,
//! driven through the public contract API. Departures from the Python are
//! asserted as departures, by name, so a fixture change cannot silently flip
//! them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use evidence_client::canonical::{self, Problem};
use evidence_client::contracts::{self, HostReportReader};
use serde_json::Value;

/// Generous: the largest parity input is a few KiB.
const LIMIT: usize = 1 << 20;

/// The kinds this file has one test for, and how many cases each had when
/// the corpus was frozen.
const KINDS: &[(&str, usize)] = &[
    ("canonical", 13),
    ("collection", 9),
    ("loader", 35),
    ("receipt-adapter", 6),
    ("validator", 205),
];

/// Cases whose Python answer the port departs from on purpose.
const DEPARTURES: &[&str] = &[
    "float-overflow",
    "v-counts-part-string",
    "v-counts-part-null",
];

struct Corpus {
    root: PathBuf,
    cases: Vec<Value>,
}

impl Corpus {
    fn open(root: PathBuf) -> Self {
        let manifest: Value = serde_json::from_slice(
            &std::fs::read(root.join("manifest.json")).expect("read manifest"),
        )
        .expect("manifest is JSON");
        let cases = manifest["cases"].as_array().expect("cases").clone();
        Self { root, cases }
    }

    fn of_kind(&self, kind: &str) -> Vec<&Value> {
        self.cases
            .iter()
            .filter(|case| case["kind"] == kind)
            .collect()
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.root.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    fn text(&self, name: &str) -> String {
        String::from_utf8(self.bytes(name)).expect("UTF-8 fixture")
    }

    fn loaded(&self, name: &str) -> canonical::Json {
        canonical::load_strict(&self.bytes(name), LIMIT)
            .unwrap_or_else(|problem| panic!("{name}: {problem}"))
    }
}

fn field<'a>(case: &'a Value, name: &str) -> &'a str {
    case[name]
        .as_str()
        .unwrap_or_else(|| panic!("{}: no {name}", case["name"]))
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("a string").to_owned())
        .collect()
}

fn messages(problems: &[Problem]) -> Vec<String> {
    problems
        .iter()
        .map(|problem| problem.message.clone())
        .collect()
}

fn corpus(root: &Path) -> Corpus {
    Corpus::open(root.to_path_buf())
}

#[test]
fn parity_manifest_kinds_are_exactly_the_tested_kinds() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let corpus = corpus(&root);
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for case in &corpus.cases {
        *found.entry(field(case, "kind").to_owned()).or_default() += 1;
    }
    let tested: BTreeMap<String, usize> = KINDS
        .iter()
        .map(|(kind, count)| ((*kind).to_owned(), *count))
        .collect();
    assert_eq!(found, tested);
    for name in DEPARTURES {
        assert!(
            corpus.cases.iter().any(|case| case["name"] == *name),
            "departure {name} is not in the manifest"
        );
    }
}

#[test]
fn parity_canonical_bytes_and_identities() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let corpus = corpus(&root);
    for case in corpus.of_kind("canonical") {
        let name = field(case, "name");
        if name == "float-overflow" {
            // DEPARTURE: the loader refuses 1e400 instead of loading inf.
            let refused =
                canonical::load_strict(&corpus.bytes(field(case, "input")), LIMIT).expect_err(name);
            assert_eq!(
                (refused.code.as_str(), refused.pointer.as_str()),
                ("nonfinite-number", "/a")
            );
            assert_eq!(
                corpus.text(field(case, "canonical")),
                r#"{"a":Infinity,"b":-Infinity}"#
            );
            continue;
        }
        let text = canonical::canonical(&corpus.loaded(field(case, "input")));
        assert_eq!(text, corpus.text(field(case, "canonical")), "{name}");
        assert_eq!(
            canonical::identity(&text),
            field(case, "identity"),
            "{name}"
        );
    }
}

#[test]
fn parity_loader_acceptance_and_refusal_codes() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let corpus = corpus(&root);
    for case in corpus.of_kind("loader") {
        let name = field(case, "name");
        let result = canonical::load_strict(&corpus.bytes(field(case, "input")), LIMIT);
        if case["accepts"] == true {
            let value = result.unwrap_or_else(|problem| panic!("{name}: {problem}"));
            assert_eq!(
                canonical::canonical(&value),
                field(case, "canonical_text"),
                "{name}"
            );
        } else {
            let problem = result.expect_err(name);
            assert_eq!(problem.code, field(case, "category"), "{name}: {problem}");
            assert!(canonical::LOADER_PROBLEM_CODES.contains(&problem.code.as_str()));
        }
    }
}

#[test]
fn parity_collections_parse_with_frozen_identities() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let corpus = corpus(&root);
    for case in corpus.of_kind("collection") {
        let name = field(case, "name");
        let parsed = contracts::parse_collection(
            &corpus.bytes(field(case, "input")),
            contracts::COLLECTION_SIZE_LIMIT,
        )
        .unwrap_or_else(|problems| panic!("{name}: {problems:?}"));
        assert_eq!(
            parsed.canonical(),
            corpus.text(field(case, "canonical")),
            "{name}"
        );
        assert_eq!(parsed.collection_id(), field(case, "identity"), "{name}");
        assert_eq!(
            parsed.observation_ids().collect::<Vec<_>>(),
            strings(&case["observation_ids"]),
            "{name}"
        );
        for observation in parsed.observations() {
            let (_, without_id) = canonical::observation_canonical(observation.value());
            assert_eq!(canonical::identity(&without_id), observation.id(), "{name}");
            assert_eq!(
                canonical::observation_identity(observation.value()),
                observation.id(),
                "{name}"
            );
        }
        let problems = contracts::validate_collection(&corpus.loaded(field(case, "input")));
        assert_eq!(messages(&problems), strings(&case["problems"]), "{name}");
    }
}

#[test]
fn parity_receipt_adapter_matches_observation_notes() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let corpus = corpus(&root);
    for case in corpus.of_kind("receipt-adapter") {
        let name = field(case, "name");
        let home = root.join(field(case, "home"));
        let receipt = corpus.loaded(field(case, "input"));
        assert_eq!(
            messages(&contracts::validate_receipt(&receipt)),
            strings(&case["receipt_problems"]),
            "{name}"
        );
        let result = contracts::adapt_receipt(&receipt, &HostReportReader::new(&home));
        let Some(error) = case["error"].as_str() else {
            let adapted = result.unwrap_or_else(|problems| panic!("{name}: {problems:?}"));
            assert_eq!(
                adapted.canonical,
                corpus.text(field(case, "canonical")),
                "{name}"
            );
            assert_eq!(adapted.collection_id, field(case, "identity"), "{name}");
            assert_eq!(
                adapted.observation_ids,
                strings(&case["observation_ids"]),
                "{name}"
            );
            continue;
        };
        let problems = result.expect_err(name);
        let first = &problems[0];
        if first.code == "report-unavailable" {
            // The capture drops the OS error text, which differs by platform;
            // the sentence before it is the contract.
            assert_eq!(first.pointer, "/cells/0/report", "{name}");
            let home = home.display().to_string();
            let rendered = first.message.replacen(&home, "$HOME", 1).replace('\\', "/");
            assert_eq!(rendered.split(": ").next(), Some(error), "{name}");
            continue;
        }
        let prefix = if case["receipt_problems"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
        {
            "the receipt is invalid"
        } else {
            "the collection would be invalid"
        };
        assert_eq!(format!("{prefix}: {}", first.message), error, "{name}");
    }
}

#[test]
fn parity_validator_problem_strings_and_codes() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let corpus = corpus(&root);
    for case in corpus.of_kind("validator") {
        let name = field(case, "name");
        let document = corpus.loaded(field(case, "input"));
        let problems = match field(case, "target") {
            "receipt" => contracts::validate_receipt(&document),
            "collection" => contracts::validate_collection(&document),
            other => panic!("{name}: unknown target {other}"),
        };
        if let Some(exception) = case["exception"].as_str() {
            // DEPARTURE: Python raises; the port reports the non-numeric part.
            assert!(
                DEPARTURES.contains(&name),
                "{name} raised {exception} but is not a named departure"
            );
            let part = if name == "v-counts-part-string" {
                "passed"
            } else {
                "skipped"
            };
            let expected = Problem::new(
                "malformed-receipt",
                &format!("/observations/0/cell/counts/{part}"),
                format!(
                    "malformed-receipt: receipt cell claudine/macos-latest/L1 counts.{part} must be a number"
                ),
            );
            assert_eq!(problems, vec![expected], "{name}");
            continue;
        }
        assert_eq!(messages(&problems), strings(&case["problems"]), "{name}");
        let codes: Vec<String> = problems
            .iter()
            .map(|problem| problem.code.clone())
            .collect();
        assert_eq!(codes, strings(&case["codes"]), "{name}");
        assert_eq!(problems.is_empty(), case["valid"] == true, "{name}");
        for problem in &problems {
            assert!(
                problem.pointer.is_empty() || problem.pointer.starts_with('/'),
                "{name}: {}",
                problem.pointer
            );
        }
    }
}
