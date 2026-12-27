//! L1: `cell_record` version 2 and its `attempt_proof` entries, through the
//! public loader and constructors.
//!
//! The frozen version-1 records under `tests/fixtures/robustness/` are the
//! byte-compatibility controls; every version-2 case is one edit to a valid
//! version-2 record built from them.

use std::collections::BTreeSet;

use evidence_client::contracts::{
    Attachment, AttachmentManifest, Availability, BlobRef, BuildSettings, CellRecord, CheckOutcome, CheckoutChecks, CheckoutProof,
    CompanionActivity, CoverageProof, Document, DocumentError, ExecutionMode, ExecutionProof, Isolation,
    OriginalContext, Platform, ProofBinding, ReferenceKind, Selection, SupplementalRef, ToolVersion, Tools,
    AttemptProof,
};
use serde_json::Value;

const TEST_RECORD: &[u8] = include_bytes!("../../../tests/fixtures/robustness/cell-record.json");
const COMMAND_RECORD: &[u8] = include_bytes!("../../../tests/fixtures/robustness/command-record.json");
/// The passing retry in [`TEST_RECORD`], which the version-2 fixture proves.
const PASS: &str = "c56631ddc341a2409c1125ac264cc01536945fbe1d7fca09d5e5d3cee26aec64";
/// Its retried predecessor, which the fixture leaves without proof.
const FAILURE: &str = "a58b291350f87d01605eb141c0909ed1c192910ddb3cdc5c6ee1ce36578c54bf";
/// The command observation in [`COMMAND_RECORD`].
const COMMAND: &str = "5a26ee35d3a1ba397bae82fd06b717332fbe36aa170bfc11bddfd6d77f509e8c";

/// The supplemental bytes every fixture proof cites.
pub(crate) const LISTING: &str = "alpha::tests::one\nalpha::tests::two\n";
pub(crate) const LISTING_NAME: &str = "expected-listing.txt";

pub(crate) fn listing_blob() -> BlobRef {
    BlobRef::of(LISTING.as_bytes())
}

fn checks(outcome: CheckOutcome) -> CheckoutChecks {
    CheckoutChecks {
        head: outcome,
        tree: outcome,
        index: outcome,
        tracked: outcome,
        untracked: outcome,
        ignored: outcome,
    }
}

/// A valid proof for `id`, bound to the group or run `record` holds it in.
pub(crate) fn proof_of(record: &CellRecord, id: &str) -> AttemptProof {
    let cell = record.header().cell.clone();
    let group = record.groups().iter().find(|group| group.observations().iter().any(|held| held.id() == id));
    let (original, head, tree, selection, nextest) = match group {
        Some(group) => (
            OriginalContext::Collection(group.collection_id().to_owned()),
            group.head().to_owned(),
            group.tree().to_owned(),
            Selection::Tests { filter: None, listing: LISTING_NAME.to_owned() },
            Some("0.9.100".to_owned()),
        ),
        None => {
            let observation = record
                .command_groups()
                .iter()
                .flat_map(|group| group.observations())
                .find(|held| held.id() == id)
                .expect("the record holds the observation");
            let body = observation.body();
            (
                OriginalContext::Run(body.run.clone()),
                body.head.clone(),
                body.tree.clone(),
                Selection::Command {
                    argv: vec!["just".to_owned(), body.gate.clone()],
                    target_kinds: body.invocation.target_kinds.clone(),
                },
                None,
            )
        }
    };
    let os = match cell.environment.as_str() {
        "macos-latest" => "macos",
        "windows-latest" => "windows",
        _ => "linux",
    };
    let blob = listing_blob();
    AttemptProof {
        binding: ProofBinding { cell, head, tree, original },
        checkout: CheckoutProof {
            isolation: Isolation::PrivateSnapshot,
            before: checks(CheckOutcome::Pass),
            after: checks(CheckOutcome::Pass),
        },
        execution: ExecutionProof {
            mode: ExecutionMode::Native,
            platform: Platform {
                os: os.to_owned(),
                wsl2: false,
                architecture: "aarch64".to_owned(),
                target: Some("aarch64-apple-darwin".to_owned()),
            },
            tools: Tools {
                rust: Some("1.91.0".to_owned()),
                nextest,
                others: vec![ToolVersion { name: "just".to_owned(), version: "1.40.0".to_owned() }],
            },
            build: Some(BuildSettings {
                profile: "dev".to_owned(),
                features: vec!["serde".to_owned()],
                flags: vec!["-Dwarnings".to_owned()],
                config_sha256: "f".repeat(64),
                linker: "cc".to_owned(),
            }),
            archive: None,
        },
        coverage: CoverageProof {
            selection,
            backends: vec!["tmux".to_owned()],
            companions: vec![CompanionActivity {
                name: "archive-path-guard".to_owned(),
                outcome: "pass".to_owned(),
                references: vec![LISTING_NAME.to_owned()],
            }],
            references: vec![SupplementalRef { name: LISTING_NAME.to_owned(), sha256: blob.sha256, bytes: blob.bytes }],
        },
    }
}

/// The attachment binding the fixture proof's one reference for `id`.
pub(crate) fn member(id: &str) -> Attachment {
    let blob = listing_blob();
    Attachment {
        observation_id: id.to_owned(),
        reference_kind: ReferenceKind::AttemptProofMember,
        original_reference: LISTING_NAME.to_owned(),
        original_digest: blob.sha256.clone(),
        availability: Availability::Available(blob),
    }
}

/// `record` at version 2 with `proofs`, and the attachments they need.
pub(crate) fn with_proofs(record: &CellRecord, proofs: Vec<(String, AttemptProof)>) -> CellRecord {
    let mut attachments = record.attachments().to_vec();
    attachments.extend(proofs.iter().map(|(id, _)| member(id)));
    CellRecord::with_attempt_proofs(
        record.header().clone(),
        record.groups().to_vec(),
        record.command_groups().to_vec(),
        attachments,
        proofs,
    )
    .expect("a valid version-2 record")
}

/// `record` at version 2, proving each of `ids` with [`proof_of`].
pub(crate) fn proven(record: &CellRecord, ids: &[&str]) -> CellRecord {
    with_proofs(record, ids.iter().map(|id| ((*id).to_owned(), proof_of(record, id))).collect())
}

/// A valid test-observation proof of the frozen record, for a transport
/// test to rebind to its own observation.
pub(crate) fn sample_proof() -> AttemptProof {
    proof_of(&test_v1(), PASS)
}

fn test_v1() -> CellRecord {
    CellRecord::load(TEST_RECORD).expect("the frozen test record")
}

fn command_v1() -> CellRecord {
    CellRecord::load(COMMAND_RECORD).expect("the frozen command record")
}

fn canonical(record: &CellRecord) -> String {
    record.to_canonical().expect("canonical")
}

fn value(record: &CellRecord) -> Value {
    serde_json::from_str(&canonical(record)).expect("JSON")
}

fn load(value: &Value) -> Result<CellRecord, DocumentError> {
    CellRecord::load(&serde_json::to_vec(value).expect("serializes"))
}

// --- Generations ---------------------------------------------------------------

#[test]
fn cell_record_v1_frozen_bytes_round_trip_and_new_records_stay_version_1() {
    for frozen in [TEST_RECORD, COMMAND_RECORD] {
        let record = CellRecord::load(frozen).expect("a frozen version-1 record");
        assert_eq!(record.generation(), 1);
        assert!(record.attempt_proofs().is_empty());
        assert_eq!(canonical(&record).as_bytes(), frozen, "a version-1 record is read and written byte for byte");
        let rebuilt = CellRecord::new(
            record.header().clone(),
            record.groups().to_vec(),
            record.command_groups().to_vec(),
            record.attachments().to_vec(),
        )
        .expect("rebuilt");
        assert_eq!(canonical(&rebuilt).as_bytes(), frozen, "a record built without proofs is version 1");
        // Retention drops a compacted group, so only the generation is compared.
        assert_eq!(record.retain(&record.observation_ids()).expect("retained").generation(), 1);
        assert_eq!(canonical(&record.merge(&rebuilt).expect("merged")).as_bytes(), frozen);
        assert_eq!(canonical(&record.with_header(record.header().clone()).expect("rehomed")).as_bytes(), frozen);
    }
}

#[test]
fn cell_record_v2_round_trips_for_test_and_command_observations() {
    for (record, id) in [(test_v1(), PASS), (command_v1(), COMMAND)] {
        let v2 = proven(&record, &[id]);
        let text = canonical(&v2);
        assert!(text.contains(r#""schema_version":2"#) && text.contains(r#""attempt_proofs":{"#), "{text}");
        let reloaded = CellRecord::load(text.as_bytes()).expect("reloads");
        assert_eq!(canonical(&reloaded), text, "load, write, load, write is stable");
        assert_eq!(reloaded, v2);
        assert_eq!(reloaded.generation(), 2);
        assert_eq!(reloaded.attempt_proof(id), Some(&proof_of(&record, id)));
        let blobs = reloaded.proof_blobs(id).expect("every reference is available");
        assert!(blobs.contains(&&listing_blob()), "proof blobs include the supplemental member");
        assert_eq!(reloaded.supplemental_blobs(id), Some(vec![&listing_blob()]));
    }
}

#[test]
fn cell_record_v2_with_an_empty_map_or_no_entry_carries_no_supplemental_proof() {
    let record = test_v1();
    let empty = with_proofs(&record, Vec::new());
    assert_eq!(empty.generation(), 2);
    let text = canonical(&empty);
    assert!(text.contains(r#""attempt_proofs":{}"#), "{text}");
    let reloaded = CellRecord::load(text.as_bytes()).expect("an empty map is valid");
    assert_eq!((reloaded.generation(), reloaded.attempt_proof(PASS)), (2, None));
    assert_eq!(reloaded.supplemental_blobs(PASS), Some(Vec::new()));
    assert!(reloaded.proof_blobs(PASS).is_some(), "a pass without supplemental proof keeps its original proof");
    let one = proven(&record, &[PASS]);
    assert_eq!(one.attempt_proof(FAILURE), None, "an ID without an entry has no supplemental proof");
}

#[test]
fn cell_record_loader_reads_versions_1_and_2_only_as_integers() {
    let v2 = canonical(&proven(&test_v1(), &[PASS]));
    assert!(CellRecord::load(TEST_RECORD).is_ok());
    assert!(CellRecord::load(v2.as_bytes()).is_ok());
    for version in ["3", "0", "\"2\"", "2.0", "true"] {
        let text = v2.replace(r#""schema_version":2,"scope""#, &format!(r#""schema_version":{version},"scope""#));
        assert_ne!(text, v2);
        match CellRecord::load(text.as_bytes()) {
            Err(DocumentError::Incompatible { kind, found, supported }) => {
                assert_eq!((kind.as_str(), found.as_str(), supported), ("cell_record", version, 2));
            }
            other => panic!("version {version}: {other:?}"),
        }
    }
    let pretty = serde_json::to_string_pretty(&serde_json::from_str::<Value>(&v2).expect("JSON")).expect("pretty");
    assert!(CellRecord::load(pretty.as_bytes()).is_ok(), "JSON whitespace is valid");
    let duplicate_root = v2.replacen('{', r#"{"scope":"main","#, 1);
    let nested = format!(r#""attempt_proofs":{{"{PASS}":{{"#);
    let duplicate_nested = v2.replacen(&nested, &format!(r#"{nested}"kind":"attempt_proof","#), 1);
    assert_ne!(duplicate_nested, v2);
    let trailing = format!("{v2} {{}}");
    for (name, text) in [("root", duplicate_root), ("nested", duplicate_nested), ("trailing", trailing)] {
        assert!(matches!(CellRecord::load(text.as_bytes()), Err(DocumentError::Invalid(_))), "{name}");
    }
}

// --- Proof map and fields ------------------------------------------------------------

#[derive(Clone, Copy)]
enum Edit {
    /// Sets the member at a pointer template, creating it.
    Set(&'static str, &'static str),
    Remove(&'static str),
    /// Moves the proof to another key template, with its attachment.
    Rekey(&'static str),
}

use Edit::{Rekey, Remove, Set};

/// `(name, edits, expected (code, pointer) problems)`; no problems means the
/// edited record is valid. `$P` is the proof's pointer, `$ID` its key,
/// `$OTHER` another retained observation, `$UPPER` the key in uppercase, and
/// `$ORPHAN` an ID the record does not hold.
type Case = (&'static str, &'static [Edit], &'static [(&'static str, &'static str)]);

struct Fixture {
    value: Value,
    id: &'static str,
    other: &'static str,
}

impl Fixture {
    fn expand(&self, template: &str) -> String {
        template
            .replace("$P", &format!("/attempt_proofs/{}", self.id))
            .replace("$ID", self.id)
            .replace("$OTHER", self.other)
            .replace("$UPPER", &self.id.to_uppercase())
            .replace("$ORPHAN", &"e".repeat(64))
    }

    fn edited(&self, edits: &[Edit]) -> Value {
        let mut value = self.value.clone();
        for edit in edits {
            match *edit {
                Set(pointer, json) => {
                    let pointer = self.expand(pointer);
                    let (parent, name) = pointer.rsplit_once('/').expect("a member pointer");
                    let replacement: Value = serde_json::from_str(json).expect("an edit value");
                    match value.pointer_mut(parent).expect("the parent exists") {
                        Value::Object(object) => {
                            object.insert(name.to_owned(), replacement);
                        }
                        Value::Array(items) => items[name.parse::<usize>().expect("an index")] = replacement,
                        other => panic!("{parent} is {other}"),
                    }
                }
                Remove(pointer) => {
                    let pointer = self.expand(pointer);
                    let (parent, name) = pointer.rsplit_once('/').expect("a member pointer");
                    let parent = value.pointer_mut(parent).and_then(Value::as_object_mut).expect("an object parent");
                    assert!(parent.remove(name).is_some(), "{pointer} exists");
                }
                Rekey(key) => {
                    let key = self.expand(key);
                    let proofs = value["attempt_proofs"].as_object_mut().expect("a map");
                    let proof = proofs.remove(self.id).expect("the proof");
                    proofs.insert(key.clone(), proof);
                    for attachment in value["attachments"].as_array_mut().expect("attachments") {
                        if attachment["reference_kind"] == "attempt-proof-member" {
                            attachment["observation_id"] = Value::String(key.clone());
                        }
                    }
                }
            }
        }
        value
    }

    /// Every case whose outcome differs from its expectation.
    fn failures(&self, cases: &[Case]) -> Vec<String> {
        let mut failures = Vec::new();
        let mut names = BTreeSet::new();
        for (name, edits, want) in cases {
            assert!(names.insert(*name), "case {name} is listed twice");
            let found: Vec<(String, String)> = match load(&self.edited(edits)) {
                Ok(_) => Vec::new(),
                Err(DocumentError::Invalid(problems)) => {
                    problems.into_iter().map(|problem| (problem.code, problem.pointer)).collect()
                }
                Err(other) => vec![("incompatible".to_owned(), other.to_string())],
            };
            let missing: Vec<(String, String)> = want
                .iter()
                .map(|(code, pointer)| ((*code).to_owned(), self.expand(pointer)))
                .filter(|expected| !found.contains(expected))
                .collect();
            if (want.is_empty() && !found.is_empty()) || !missing.is_empty() {
                failures.push(format!("{name}: expected {missing:?}, found {found:?}"));
            }
        }
        failures
    }
}

fn test_fixture() -> Fixture {
    Fixture { value: value(&proven(&test_v1(), &[PASS])), id: PASS, other: FAILURE }
}

fn command_fixture() -> Fixture {
    Fixture { value: value(&proven(&command_v1(), &[COMMAND])), id: COMMAND, other: COMMAND }
}

const MAP_CASES: &[Case] = &[
    ("control", &[], &[]),
    ("map-absent", &[Remove("/attempt_proofs")], &[("missing-field", "/attempt_proofs")]),
    ("map-null", &[Set("/attempt_proofs", "null")], &[("null-field", "/attempt_proofs")]),
    ("map-wrong-type", &[Set("/attempt_proofs", "[]")], &[("invalid-field", "/attempt_proofs")]),
    ("one-entry-wrong-type", &[Set("/attempt_proofs/$OTHER", "5")], &[("invalid-field", "/attempt_proofs/$OTHER")]),
    (
        "every-entry-wrong-type",
        &[Set("$P", "5"), Set("/attempt_proofs/$OTHER", "null")],
        &[("invalid-field", "$P"), ("invalid-field", "/attempt_proofs/$OTHER")],
    ),
    ("entry-empty-object", &[Set("$P", "{}")], &[("missing-field", "$P/kind")]),
    ("malformed-key", &[Rekey("$UPPER")], &[("invalid-field", "/attempt_proofs/$UPPER")]),
    ("orphan-key", &[Rekey("$ORPHAN")], &[("invalid-field", "/attempt_proofs/$ORPHAN")]),
    ("unknown-field-in-proof", &[Set("$P/extra", "1")], &[("unknown-field", "$P/extra")]),
    ("unknown-field-nested", &[Set("$P/checkout/extra", "1")], &[("unknown-field", "$P/checkout/extra")]),
    ("proof-kind-other", &[Set("$P/kind", r#""cell_record""#)], &[("wrong-kind", "$P/kind")]),
    ("proof-version-2", &[Set("$P/schema_version", "2")], &[("incompatible-version", "$P/schema_version")]),
    ("proof-version-string", &[Set("$P/schema_version", r#""1""#)], &[("incompatible-version", "$P/schema_version")]),
    ("binding-cell-other", &[Set("$P/binding/cell/package", r#""other""#)], &[("invalid-field", "$P/binding")]),
    ("binding-head-other", &[Set("$P/binding/head", r#""dddddddddddddddddddddddddddddddddddddddd""#)], &[("invalid-field", "$P/binding")]),
    ("binding-tree-other", &[Set("$P/binding/tree", r#""dddddddddddddddddddddddddddddddddddddddd""#)], &[("invalid-field", "$P/binding")]),
    (
        "binding-collection-other",
        &[Set("$P/binding/original/collection_id", r#""e209a552a68c7db96f82d5c6620c026e623ba0390ef65f166b0037881ed9a03e""#)],
        &[("invalid-field", "$P/binding")],
    ),
];

#[test]
fn cell_record_proof_map_matrix() {
    let failures = test_fixture().failures(MAP_CASES);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_version_1_record_refuses_any_proof_map() {
    let v1 = Fixture { value: value(&test_v1()), id: PASS, other: FAILURE };
    let cases: &[Case] = &[
        ("control", &[], &[]),
        ("empty-map", &[Set("/attempt_proofs", "{}")], &[("unknown-field", "/attempt_proofs")]),
        ("null-map", &[Set("/attempt_proofs", "null")], &[("unknown-field", "/attempt_proofs")]),
    ];
    let mut failures = v1.failures(cases);
    // A full version-2 body under a version-1 wrapper.
    failures.extend(test_fixture().failures(&[(
        "proof-on-v1-wrapper",
        &[Set("/schema_version", "1")],
        &[("unknown-field", "/attempt_proofs")],
    )]));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const ARCHIVE: &str = r#"{"verdict":"verified","build_key":"build-1","archive_sha256":"abababababababababababababababababababababababababababababababab"}"#;

const FIELD_CASES: &[Case] = &[
    ("binding-absent", &[Remove("$P/binding")], &[("missing-field", "$P/binding")]),
    ("binding-head-short", &[Set("$P/binding/head", r#""abc""#)], &[("invalid-field", "$P/binding/head")]),
    ("original-both", &[Set("$P/binding/original/run", r#"{"workflow":"ci","run_id":"1","attempt":1}"#)], &[("invalid-field", "$P/binding/original/collection_id")]),
    ("original-neither", &[Set("$P/binding/original", "{}")], &[("invalid-field", "$P/binding/original/collection_id")]),
    ("checkout-null", &[Set("$P/checkout", "null")], &[("null-field", "$P/checkout")]),
    ("isolation-unknown", &[Set("$P/checkout/isolation", r#""none""#)], &[("invalid-field", "$P/checkout/isolation")]),
    ("isolation-shared", &[Set("$P/checkout/isolation", r#""shared""#)], &[]),
    ("isolation-disposable", &[Set("$P/checkout/isolation", r#""disposable-checkout""#)], &[]),
    ("before-wrong-type", &[Set("$P/checkout/before", "[]")], &[("invalid-field", "$P/checkout/before")]),
    ("before-head-unknown", &[Set("$P/checkout/before/head", r#""maybe""#)], &[("invalid-field", "$P/checkout/before/head")]),
    ("after-ignored-absent", &[Remove("$P/checkout/after/ignored")], &[("missing-field", "$P/checkout/after/ignored")]),
    ("before-tracked-failed", &[Set("$P/checkout/before/tracked", r#""fail""#)], &[]),
    ("after-untracked-unchecked", &[Set("$P/checkout/after/untracked", r#""unchecked""#)], &[]),
    ("execution-wrong-type", &[Set("$P/execution", r#""native""#)], &[("invalid-field", "$P/execution")]),
    ("mode-unknown", &[Set("$P/execution/mode", r#""cross""#)], &[("invalid-field", "$P/execution/mode")]),
    ("archive-mode-without-archive", &[Set("$P/execution/mode", r#""archive""#)], &[("missing-field", "$P/execution/archive")]),
    ("archive-mode-with-archive", &[Set("$P/execution/mode", r#""archive""#), Set("$P/execution/archive", ARCHIVE)], &[]),
    (
        "archive-rejected-verdict",
        &[Set("$P/execution/mode", r#""archive""#), Set("$P/execution/archive", ARCHIVE), Set("$P/execution/archive/verdict", r#""rejected""#)],
        &[],
    ),
    ("native-with-archive", &[Set("$P/execution/archive", ARCHIVE)], &[("invalid-field", "$P/execution/archive")]),
    ("native-archive-null", &[Set("$P/execution/archive", "null")], &[("null-field", "$P/execution/archive")]),
    (
        "archive-digest-empty",
        &[Set("$P/execution/mode", r#""archive""#), Set("$P/execution/archive", ARCHIVE), Set("$P/execution/archive/archive_sha256", r#""""#)],
        &[("invalid-field", "$P/execution/archive/archive_sha256")],
    ),
    (
        "archive-build-key-empty",
        &[Set("$P/execution/mode", r#""archive""#), Set("$P/execution/archive", ARCHIVE), Set("$P/execution/archive/build_key", r#""""#)],
        &[("invalid-field", "$P/execution/archive/build_key")],
    ),
    ("os-empty", &[Set("$P/execution/platform/os", r#""""#)], &[("invalid-field", "$P/execution/platform/os")]),
    ("os-wrong-type", &[Set("$P/execution/platform/os", "5")], &[("invalid-field", "$P/execution/platform/os")]),
    ("wsl2-wrong-type", &[Set("$P/execution/platform/wsl2", r#""yes""#)], &[("invalid-field", "$P/execution/platform/wsl2")]),
    ("wsl2-off-linux", &[Set("$P/execution/platform/wsl2", "true")], &[("invalid-field", "$P/execution/platform/wsl2")]),
    ("wsl2-on-linux", &[Set("$P/execution/platform/os", r#""linux""#), Set("$P/execution/platform/wsl2", "true")], &[]),
    ("architecture-empty", &[Set("$P/execution/platform/architecture", r#""""#)], &[("invalid-field", "$P/execution/platform/architecture")]),
    ("target-empty", &[Set("$P/execution/platform/target", r#""""#)], &[("invalid-field", "$P/execution/platform/target")]),
    ("rust-empty", &[Set("$P/execution/tools/rust", r#""""#)], &[("invalid-field", "$P/execution/tools/rust")]),
    ("nextest-null", &[Set("$P/execution/tools/nextest", "null")], &[("null-field", "$P/execution/tools/nextest")]),
    ("nextest-absent-on-a-test", &[Remove("$P/execution/tools/nextest")], &[("invalid-field", "$P/execution/tools/nextest")]),
    ("others-empty", &[Set("$P/execution/tools/others", "[]")], &[]),
    ("others-one-wrong-type", &[Set("$P/execution/tools/others", r#"[{"name":"just","version":"1"},5]"#)], &[("invalid-field", "$P/execution/tools/others/1")]),
    (
        "others-every-wrong-type",
        &[Set("$P/execution/tools/others", "[5,true]")],
        &[("invalid-field", "$P/execution/tools/others/0"), ("invalid-field", "$P/execution/tools/others/1")],
    ),
    ("others-names-rust", &[Set("$P/execution/tools/others", r#"[{"name":"rust","version":"1"}]"#)], &[("invalid-field", "$P/execution/tools/others")]),
    ("features-empty", &[Set("$P/execution/build/features", "[]")], &[]),
    ("features-unsorted", &[Set("$P/execution/build/features", r#"["b","a"]"#)], &[("invalid-field", "$P/execution/build/features")]),
    ("flags-empty", &[Set("$P/execution/build/flags", "[]")], &[]),
    ("flag-empty", &[Set("$P/execution/build/flags", r#"[""]"#)], &[("invalid-field", "$P/execution/build/flags/0")]),
    ("config-digest-empty", &[Set("$P/execution/build/config_sha256", r#""""#)], &[("invalid-field", "$P/execution/build/config_sha256")]),
    ("linker-empty", &[Set("$P/execution/build/linker", r#""""#)], &[("invalid-field", "$P/execution/build/linker")]),
    ("profile-absent", &[Remove("$P/execution/build/profile")], &[("missing-field", "$P/execution/build/profile")]),
    (
        "toolchain-free",
        &[Remove("$P/execution/platform/target"), Remove("$P/execution/tools/rust"), Remove("$P/execution/tools/nextest"), Remove("$P/execution/build")],
        &[],
    ),
    (
        "toolchain-free-with-nextest",
        &[Remove("$P/execution/platform/target"), Remove("$P/execution/tools/rust"), Remove("$P/execution/build")],
        &[("invalid-field", "$P/execution/tools/nextest")],
    ),
    (
        "toolchain-free-from-an-archive",
        &[
            Remove("$P/execution/platform/target"), Remove("$P/execution/tools/rust"), Remove("$P/execution/tools/nextest"),
            Remove("$P/execution/build"), Set("$P/execution/mode", r#""archive""#), Set("$P/execution/archive", ARCHIVE),
        ],
        &[("invalid-field", "$P/execution/mode")],
    ),
    ("rust-absent-alone", &[Remove("$P/execution/tools/rust")], &[("invalid-field", "$P/execution")]),
    ("target-absent-alone", &[Remove("$P/execution/platform/target")], &[("invalid-field", "$P/execution")]),
    ("build-absent-alone", &[Remove("$P/execution/build")], &[("invalid-field", "$P/execution")]),
    ("build-null", &[Set("$P/execution/build", "null")], &[("null-field", "$P/execution/build")]),
    ("coverage-empty", &[Set("$P/coverage", "{}")], &[("missing-field", "$P/coverage/selection")]),
    ("backends-empty", &[Set("$P/coverage/backends", "[]")], &[]),
    ("backends-null", &[Set("$P/coverage/backends", "null")], &[("null-field", "$P/coverage/backends")]),
    ("backends-unsorted", &[Set("$P/coverage/backends", r#"["tmux","kitty"]"#)], &[("invalid-field", "$P/coverage/backends")]),
    ("backends-wrong-member", &[Set("$P/coverage/backends", "[5]")], &[("invalid-field", "$P/coverage/backends/0")]),
    ("companions-empty", &[Set("$P/coverage/companions", "[]")], &[]),
    ("companions-one-wrong-type", &[Set("$P/coverage/companions/0", "5")], &[("invalid-field", "$P/coverage/companions/0")]),
    (
        "companions-every-wrong-type",
        &[Set("$P/coverage/companions", "[5,null]")],
        &[("invalid-field", "$P/coverage/companions/0"), ("invalid-field", "$P/coverage/companions/1")],
    ),
    ("companion-outcome-unknown", &[Set("$P/coverage/companions/0/outcome", r#""maybe""#)], &[("invalid-field", "$P/coverage/companions/0/outcome")]),
    ("companion-reference-unknown", &[Set("$P/coverage/companions/0/references", r#"["nope"]"#)], &[("invalid-field", "$P/coverage/companions")]),
    ("companion-references-empty", &[Set("$P/coverage/companions/0/references", "[]")], &[("invalid-field", "$P/coverage/companions")]),
    ("references-one-wrong-type", &[Set("$P/coverage/references/0", "5")], &[("invalid-field", "$P/coverage/references/0")]),
    ("reference-digest-empty", &[Set("$P/coverage/references/0/sha256", r#""""#)], &[("invalid-field", "$P/coverage/references/0/sha256")]),
    ("reference-name-empty", &[Set("$P/coverage/references/0/name", r#""""#)], &[("invalid-field", "$P/coverage/references/0/name")]),
    ("reference-length-other", &[Set("$P/coverage/references/0/bytes", "1")], &[("integrity", "/attachments/5/blob")]),
    ("references-empty", &[Set("$P/coverage/references", "[]")], &[("invalid-field", "$P/coverage/selection/listing")]),
    ("selection-kind-unknown", &[Set("$P/coverage/selection/kind", r#""lint""#)], &[("invalid-field", "$P/coverage/selection/kind")]),
    ("filter-set", &[Set("$P/coverage/selection/filter", r#""test(/one/)""#)], &[]),
    ("filter-empty", &[Set("$P/coverage/selection/filter", r#""""#)], &[("invalid-field", "$P/coverage/selection/filter")]),
    ("filter-null", &[Set("$P/coverage/selection/filter", "null")], &[("null-field", "$P/coverage/selection/filter")]),
    (
        "filter-kind-test-code",
        &[Set("$P/coverage/selection/filter", r#""test(/one/)""#), Set("$P/coverage/selection/filter_kind", r#""test-code""#)],
        &[],
    ),
    ("filter-kind-alone", &[Set("$P/coverage/selection/filter_kind", r#""test-code""#)], &[("invalid-field", "$P/coverage/selection/filter_kind")]),
    (
        "filter-kind-unknown",
        &[Set("$P/coverage/selection/filter", r#""test(/one/)""#), Set("$P/coverage/selection/filter_kind", r#""Test-Code""#)],
        &[("invalid-field", "$P/coverage/selection/filter_kind")],
    ),
    (
        "filter-kind-null",
        &[Set("$P/coverage/selection/filter", r#""test(/one/)""#), Set("$P/coverage/selection/filter_kind", "null")],
        &[("null-field", "$P/coverage/selection/filter_kind")],
    ),
    (
        "filter-kind-number",
        &[Set("$P/coverage/selection/filter", r#""test(/one/)""#), Set("$P/coverage/selection/filter_kind", "1")],
        &[("invalid-field", "$P/coverage/selection/filter_kind")],
    ),
    ("listing-empty", &[Set("$P/coverage/selection/listing", r#""""#)], &[("invalid-field", "$P/coverage/selection/listing")]),
    ("listing-unknown", &[Set("$P/coverage/selection/listing", r#""nope""#)], &[("invalid-field", "$P/coverage/selection/listing")]),
    (
        "command-selection-on-a-test",
        &[Set("$P/coverage/selection", r#"{"kind":"command","argv":["just","test"],"target_kinds":[]}"#)],
        &[("invalid-field", "$P/coverage/selection")],
    ),
];

#[test]
fn attempt_proof_field_shapes() {
    let failures = test_fixture().failures(FIELD_CASES);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const COMMAND_CASES: &[Case] = &[
    ("control", &[], &[]),
    ("argv-empty", &[Set("$P/coverage/selection/argv", "[]")], &[("invalid-field", "$P/coverage/selection/argv")]),
    ("argv-member-empty", &[Set("$P/coverage/selection/argv", r#"["just",""]"#)], &[("invalid-field", "$P/coverage/selection/argv/1")]),
    ("argv-null", &[Set("$P/coverage/selection/argv", "null")], &[("null-field", "$P/coverage/selection/argv")]),
    ("argv-absent", &[Remove("$P/coverage/selection/argv")], &[("missing-field", "$P/coverage/selection/argv")]),
    ("target-kinds-unsorted", &[Set("$P/coverage/selection/target_kinds", r#"["test","lib"]"#)], &[("invalid-field", "$P/coverage/selection/target_kinds")]),
    ("target-kinds-other", &[Set("$P/coverage/selection/target_kinds", r#"["lib"]"#)], &[("invalid-field", "$P/coverage/selection/target_kinds")]),
    ("test-listing-on-a-command", &[Set("$P/coverage/selection/listing", r#""expected-listing.txt""#)], &[("invalid-field", "$P/coverage/selection/listing")]),
    ("test-filter-on-a-command", &[Set("$P/coverage/selection/filter", r#""test(one)""#)], &[("invalid-field", "$P/coverage/selection/filter")]),
    (
        "test-selection-on-a-command",
        &[Set("$P/coverage/selection", r#"{"kind":"tests","listing":"expected-listing.txt"}"#)],
        &[("invalid-field", "$P/coverage/selection")],
    ),
    ("binding-run-other", &[Set("$P/binding/original/run/run_id", r#""501""#)], &[("invalid-field", "$P/binding")]),
    ("binding-run-attempt-zero", &[Set("$P/binding/original/run/attempt", "0")], &[("invalid-field", "$P/binding/original/run/attempt")]),
    (
        "binding-collection-on-a-command",
        &[Set("$P/binding/original", r#"{"collection_id":"8c7a64a9b78b060bd8a7369b39e6a47b89fbcf2e4defe6e131d8e4618ed047db"}"#)],
        &[("invalid-field", "$P/binding")],
    ),
    ("binding-environment-other", &[Set("$P/binding/cell/environment", r#""macos-latest""#)], &[("invalid-field", "$P/binding")]),
    ("binding-tree-other", &[Set("$P/binding/tree", r#""dddddddddddddddddddddddddddddddddddddddd""#)], &[("invalid-field", "$P/binding")]),
];

#[test]
fn attempt_proof_command_coverage_shapes() {
    let failures = command_fixture().failures(COMMAND_CASES);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_proof_reference_needs_exactly_one_member_attachment() {
    let record = test_v1();
    let proof = proof_of(&record, PASS);
    let unbound = CellRecord::with_attempt_proofs(
        record.header().clone(),
        record.groups().to_vec(),
        Vec::new(),
        record.attachments().to_vec(),
        vec![(PASS.to_owned(), proof)],
    )
    .expect_err("an unbound reference");
    assert!(unbound.problems().iter().any(|found| found.code == "missing-field" && found.pointer == "/attachments"), "{unbound:?}");
    let mut unavailable = member(PASS);
    unavailable.availability = Availability::Unavailable { reason: "not retained".to_owned() };
    let mut attachments = record.attachments().to_vec();
    attachments.push(unavailable);
    let kept = CellRecord::with_attempt_proofs(
        record.header().clone(),
        record.groups().to_vec(),
        Vec::new(),
        attachments,
        vec![(PASS.to_owned(), proof_of(&record, PASS))],
    )
    .expect("unavailable bytes are retained metadata");
    assert_eq!(kept.supplemental_blobs(PASS), None);
    assert_eq!(kept.proof_blobs(PASS), None, "a pass whose proof bytes are gone cannot be proved");
}

#[test]
fn a_failed_or_shared_checkout_is_retained_but_cannot_prove_a_pass() {
    let record = test_v1();
    let control = proof_of(&record, PASS);
    assert!(control.checkout.admits_pass());
    let mut failed = control.clone();
    failed.checkout.after.tracked = CheckOutcome::Fail;
    let mut unchecked = control.clone();
    unchecked.checkout.before.ignored = CheckOutcome::Unchecked;
    let mut shared = control.clone();
    shared.checkout.isolation = Isolation::Shared;
    for proof in [failed, unchecked, shared] {
        let stored = with_proofs(&record, vec![(PASS.to_owned(), proof.clone())]);
        let reloaded = CellRecord::load(canonical(&stored).as_bytes()).expect("valid, retained metadata");
        let kept = reloaded.attempt_proof(PASS).expect("retained");
        assert_eq!(kept, &proof);
        assert!(!kept.checkout.admits_pass(), "{:?}", kept.checkout);
    }
}

// --- Merge and retain ----------------------------------------------------------------

#[test]
fn merge_dedupes_equal_proof_and_refuses_a_conflicting_one() {
    let v1 = test_v1();
    let v2 = proven(&v1, &[PASS]);
    assert_eq!(v2.merge(&v2).expect("equal proofs collapse"), v2);
    for merged in [v1.merge(&v2), v2.merge(&v1)] {
        let merged = merged.expect("mergeable");
        assert_eq!(merged.generation(), 2, "the higher generation wins");
        assert_eq!(merged, v2);
    }
    let mut other = proof_of(&v1, PASS);
    other.execution.tools.rust = Some("1.92.0".to_owned());
    let conflicting = with_proofs(&v1, vec![(PASS.to_owned(), other)]);
    let error = v2.merge(&conflicting).expect_err("two proofs of one attempt");
    assert_eq!(error.problems()[0].code, "integrity", "{error:?}");
    assert_eq!(error.problems()[0].pointer, format!("/attempt_proofs/{PASS}"));
    let both = proven(&v1, &[PASS]).merge(&proven(&v1, &[FAILURE])).expect("distinct IDs");
    assert_eq!(both.attempt_proofs().keys().map(String::as_str).collect::<Vec<_>>(), [FAILURE, PASS]);
}

#[test]
fn retain_keeps_the_generation_and_drops_proofs_of_dropped_observations() {
    let v1 = test_v1();
    let both = proven(&v1, &[PASS, FAILURE]);
    let everything = both.retain(&both.observation_ids()).expect("everything");
    assert_eq!((everything.generation(), everything.attempt_proofs()), (2, both.attempt_proofs()));
    // The chain's root, without its retries, keeps no proof of either retry.
    let root: BTreeSet<&str> = ["d967835d04838d5a36055de10d236137eee3e35c89aa8b3502ee2f085711811a"].into();
    let kept = both.retain(&root).expect("the root");
    assert_eq!((kept.generation(), kept.attempt_proofs().len()), (2, 0));
    assert!(kept.attachments().iter().all(|attachment| attachment.reference_kind != ReferenceKind::AttemptProofMember));
    let empty = both.retain(&BTreeSet::new()).expect("compacted to nothing");
    assert_eq!(empty.generation(), 2, "a compacted record is never downgraded");
    assert!(canonical(&empty).contains(r#""attempt_proofs":{}"#));
    let command = proven(&command_v1(), &[COMMAND]);
    assert_eq!(command.retain(&[COMMAND].into()).expect("kept"), command);
}

#[test]
fn with_header_moves_proof_to_another_scope_unchanged() {
    let pr = {
        let v1 = test_v1();
        let mut header = v1.header().clone();
        header.scope = "prs/7".to_owned();
        proven(&v1.with_header(header).expect("rescoped"), &[PASS])
    };
    let main = pr.with_header(test_v1().header().clone()).expect("promoted");
    assert_eq!(main.header().scope, "main");
    assert_eq!(main.attempt_proofs(), pr.attempt_proofs());
    assert_eq!(main.generation(), 2);
}

#[test]
fn an_attachment_manifest_refuses_attempt_proof_members() {
    let manifest = AttachmentManifest::new(vec![member(PASS)]).expect("sorted");
    let error = manifest.to_canonical().expect_err("version 1 predates attempt proofs");
    assert_eq!(
        (error.problems()[0].code.as_str(), error.problems()[0].pointer.as_str()),
        ("invalid-field", "/attachments/0/reference_kind")
    );
}
