//! Input-robustness cells: one edit of a real control document per cell,
//! asserted through the public result as `(code, pointer)` pairs.
//!
//! `evidence-client/docs/input-validation.md` is the field-to-validator map;
//! it cites these tests and the frozen parity corpus row by row. A table here
//! holds only the cells the corpus and `documents` do not already prove.

use evidence_client::canonical::{self, Json, Object, Problem};
use evidence_client::contracts::{
    self, ArtifactRef, Attachment, AttachmentManifest, Availability, BlobRef, CellIndex,
    CellRecord, CellRecordHeader, CollectionGroup, CommandObservation, Document, DocumentError,
    InventoryPage, MainPointer, PageRef, ProofCell, ProofKind, ReferenceKind, StoredCertificate,
    SweepManifest, SweepPointer,
};
use evidence_client::keys::CellKey;

const LIMIT: usize = 1 << 20;

/// One edit of a control document, at an RFC 6901 pointer. `Set` takes JSON
/// text; setting index `len` of an array appends.
#[derive(Clone, Copy)]
enum Edit {
    Set(&'static str, &'static str),
    Remove(&'static str),
}
use Edit::{Remove, Set};

/// One cell: a name, its edits, and the located problems it must produce
/// (empty: the edited document is valid).
type Cell = (
    &'static str,
    &'static [Edit],
    &'static [(&'static str, &'static str)],
);

fn json(text: &[u8]) -> Json {
    canonical::load_strict(text, LIMIT).unwrap_or_else(|problem| panic!("fixture: {problem}"))
}

fn tokens(pointer: &str) -> Vec<String> {
    pointer
        .split('/')
        .skip(1)
        .map(|token| token.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// `value` with the member at `path` replaced (`Some`) or removed (`None`).
fn put(value: &Json, path: &[String], replacement: Option<&Json>) -> Json {
    let Some((head, rest)) = path.split_first() else {
        return replacement.cloned().expect("a whole-document edit sets a value");
    };
    match value {
        Json::Object(object) => {
            let mut edited = Object::new();
            for (key, member) in object.iter() {
                let key = key.to_string_lossy();
                if key != *head {
                    edited.insert(&key, member.clone());
                } else if !rest.is_empty() {
                    edited.insert(&key, put(member, rest, replacement));
                } else if let Some(replacement) = replacement {
                    edited.insert(&key, replacement.clone());
                }
            }
            if rest.is_empty()
                && !object.contains(head)
                && let Some(replacement) = replacement
            {
                edited.insert(head, replacement.clone());
            }
            Json::Object(edited)
        }
        Json::Array(items) => {
            let index: usize = head.parse().expect("an array index");
            let mut items = items.clone();
            if index == items.len() {
                items.push(replacement.cloned().expect("an appended value"));
            } else if rest.is_empty() {
                match replacement {
                    Some(replacement) => items[index] = replacement.clone(),
                    None => {
                        items.remove(index);
                    }
                }
            } else {
                items[index] = put(&items[index], rest, replacement);
            }
            Json::Array(items)
        }
        other => panic!("cannot edit inside {}", canonical::canonical(other)),
    }
}

fn edited(control: &Json, edits: &[Edit]) -> Json {
    edits.iter().fold(control.clone(), |document, edit| match edit {
        Set(pointer, text) => put(&document, &tokens(pointer), Some(&json(text.as_bytes()))),
        Remove(pointer) => put(&document, &tokens(pointer), None),
    })
}

/// Recomputes every original observation's ID, so an edit tests the field
/// it changes instead of tripping the identity check.
fn rehash(collection: &Json) -> Json {
    let Some(observations) = collection
        .as_object()
        .and_then(|object| object.get("observations"))
        .and_then(Json::as_array)
    else {
        return collection.clone();
    };
    let observations = observations
        .iter()
        .map(|observation| match observation {
            Json::Object(object) if object.contains("observation_id") => {
                let mut object = object.clone();
                let id = canonical::observation_identity(&object);
                object.insert("observation_id", Json::string(&id));
                Json::Object(object)
            }
            other => other.clone(),
        })
        .collect();
    put(
        collection,
        &tokens("/observations"),
        Some(&Json::Array(observations)),
    )
}

fn located(problems: &[Problem]) -> Vec<(String, String)> {
    problems
        .iter()
        .map(|problem| (problem.code.clone(), problem.pointer.clone()))
        .collect()
}

fn expected(cell: &[(&str, &str)]) -> Vec<(String, String)> {
    cell.iter()
        .map(|(code, pointer)| ((*code).to_owned(), (*pointer).to_owned()))
        .collect()
}

/// Runs every cell of `table` against `control` through `validate`, and
/// reports every cell that disagrees at once.
fn run(
    control: &Json,
    table: &[Cell],
    prepare: impl Fn(&Json, &[Edit]) -> Json,
    validate: impl Fn(&Json) -> Vec<Problem>,
) {
    let mut failures = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for (name, edits, want) in table {
        assert!(names.insert(*name), "cell {name} is listed twice");
        let problems = validate(&prepare(control, edits));
        if located(&problems) != expected(want) {
            failures.push(format!("{name}: {problems:#?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn document_problems<T: Document>(document: &Json) -> Vec<Problem> {
    let text = canonical::canonical(document);
    match T::load(text.as_bytes()) {
        Ok(_) => Vec::new(),
        Err(DocumentError::Invalid(problems)) => problems,
        Err(DocumentError::Incompatible { found, .. }) => {
            vec![Problem::new("incompatible", "/schema_version", found)]
        }
    }
}

fn plain(control: &Json, edits: &[Edit]) -> Json {
    edited(control, edits)
}

fn rehashed(control: &Json, edits: &[Edit]) -> Json {
    let document = edited(control, edits);
    let touches_id = edits.iter().any(|edit| match edit {
        Set(pointer, _) | Remove(pointer) => pointer.ends_with("/observation_id"),
    });
    if touches_id {
        document
    } else {
        rehash(&document)
    }
}

// --- Original evidence: collections -------------------------------------

/// The hosted control's cell failing completely with one named test.
const FAIL: &[Edit] = &[
    Set("/observations/0/cell/outcome", r#""fail""#),
    Set("/observations/0/cell/exit_code", "100"),
    Set("/observations/0/cell/counts/passed", "8"),
    Set("/observations/0/cell/counts/failed", "1"),
    Set(
        "/observations/0/cell/failed_tests",
        r#"["claudine::level1::fails"]"#,
    ),
];

const COLLECTION_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "environment-null",
        &[Set("/environment", "null")],
        &[("unknown-environment", "/environment")],
    ),
    (
        "environment-empty",
        &[Set("/environment", r#""""#)],
        &[("unknown-environment", "/environment")],
    ),
    (
        "head-wrong-type",
        &[Set("/head", "7")],
        &[("malformed-receipt", "/head")],
    ),
    (
        "tree-empty",
        &[Set("/tree", r#""""#)],
        &[("malformed-receipt", "/tree")],
    ),
    // EXCEPTION: an empty version-3 collection is a valid no-proof result.
    ("observations-empty", &[Set("/observations", "[]")], &[]),
    (
        "observations-mixed",
        &[Set("/observations/1", "null")],
        &[("malformed-receipt", "/observations/1")],
    ),
    (
        "observation-id-null",
        &[Set("/observations/0/observation_id", "null")],
        &[("malformed-receipt", "/observations/0/observation_id")],
    ),
    (
        "observation-id-empty",
        &[Set("/observations/0/observation_id", r#""""#)],
        &[("malformed-receipt", "/observations/0/observation_id")],
    ),
    (
        "retry-of-empty",
        &[Set("/observations/0/retry_of", r#""""#)],
        &[("observation-link-invalid", "/observations/0/retry_of")],
    ),
    (
        "producer-kind-wrong-type",
        &[Set("/observations/0/producer/kind", "7")],
        &[("malformed-receipt", "/observations/0/producer/kind")],
    ),
    (
        "producer-kind-empty",
        &[Set("/observations/0/producer/kind", r#""""#)],
        &[("malformed-receipt", "/observations/0/producer/kind")],
    ),
    (
        "host-os-null",
        &[Set("/observations/0/producer/host/os", "null")],
        &[("malformed-receipt", "/observations/0/producer/host/os")],
    ),
    (
        "host-kernel-absent",
        &[Remove("/observations/0/producer/host/kernel")],
        &[
            ("malformed-receipt", "/observations/0/producer/host/kernel"),
            ("malformed-receipt", "/observations/0/producer/host/kernel"),
        ],
    ),
    // FROZEN: an optional host label is type-checked, never length-checked.
    (
        "host-label-empty",
        &[Set("/observations/0/producer/host/label", r#""""#)],
        &[],
    ),
    (
        "host-report-dir-null",
        &[Set("/observations/0/producer/host/report_dir", "null")],
        &[("malformed-receipt", "/observations/0/producer/host/report_dir")],
    ),
    (
        "producer-workflow-null",
        &[Set("/observations/0/producer/workflow", "null")],
        &[("malformed-receipt", "/observations/0/producer/workflow")],
    ),
    // FROZEN: a producer run_id is type-checked, never length-checked.
    (
        "producer-run-id-empty",
        &[Set("/observations/0/producer/run_id", r#""""#)],
        &[],
    ),
    (
        "producer-attempt-null",
        &[Set("/observations/0/producer/attempt", "null")],
        &[("malformed-receipt", "/observations/0/producer/attempt")],
    ),
    (
        "base-wrong-type",
        &[Set("/observations/0/base", "7")],
        &[("malformed-receipt", "/observations/0/base")],
    ),
    (
        "scope-identity-empty",
        &[Set("/observations/0/scope_identity", r#""""#)],
        &[("malformed-receipt", "/observations/0/scope_identity")],
    ),
    (
        "scope-identity-list",
        &[Set("/observations/0/scope_identity", "[]")],
        &[("malformed-receipt", "/observations/0/scope_identity")],
    ),
    (
        "proof-nextest-version-null",
        &[Set("/observations/0/proof/nextest_version", "null")],
        &[("malformed-receipt", "/observations/0/proof/nextest_version")],
    ),
    (
        "proof-completion-digest-wrong-type",
        &[Set("/observations/0/proof/completion_record_digest", "7")],
        &[(
            "malformed-receipt",
            "/observations/0/proof/completion_record_digest",
        )],
    ),
    (
        "report-path-null",
        &[Set("/observations/0/reports/0/path", "null")],
        &[
            ("malformed-receipt", "/observations/0/reports/0/path"),
            ("observation-report-unavailable", "/observations/0/cell/report"),
        ],
    ),
    (
        "report-sha256-null",
        &[Set("/observations/0/reports/0/sha256", "null")],
        &[("malformed-receipt", "/observations/0/reports/0/sha256")],
    ),
    (
        "report-bytes-null",
        &[Set("/observations/0/reports/0/bytes", "null")],
        &[("malformed-receipt", "/observations/0/reports/0/bytes")],
    ),
    // FROZEN: any non-negative integer is a byte count, however large.
    (
        "report-bytes-beyond-u64",
        &[Set("/observations/0/reports/0/bytes", "18446744073709551616")],
        &[],
    ),
    (
        "cell-package-null",
        &[Set("/observations/0/cell/package", "null")],
        &[("malformed-receipt", "/observations/0/cell/package")],
    ),
    (
        "cell-gate-null",
        &[Set("/observations/0/cell/gate", "null")],
        &[("malformed-receipt", "/observations/0/cell/gate")],
    ),
    (
        "cell-gate-empty",
        &[Set("/observations/0/cell/gate", r#""""#)],
        &[("unknown-gate", "/observations/0/cell/gate")],
    ),
    (
        "cell-outcome-null",
        &[Set("/observations/0/cell/outcome", "null")],
        &[("malformed-receipt", "/observations/0/cell/outcome")],
    ),
    (
        "cell-exit-code-string",
        &[Set("/observations/0/cell/exit_code", r#""0""#)],
        &[("malformed-receipt", "/observations/0/cell/exit_code")],
    ),
    (
        "cell-gate-input-identity-empty",
        &[Set("/observations/0/cell/gate_input_identity", r#""""#)],
        &[("malformed-receipt", "/observations/0/cell/gate_input_identity")],
    ),
    (
        "cell-backends-mixed",
        &[Set("/observations/0/cell/backends", r#"["tmux",1]"#)],
        &[("malformed-receipt", "/observations/0/cell/backends/1")],
    ),
    (
        "cell-report-null",
        &[Set("/observations/0/cell/report", "null")],
        &[("malformed-receipt", "/observations/0/cell/report")],
    ),
    (
        "failed-tests-string",
        &[Set("/observations/0/cell/failed_tests", r#""claudine::a""#)],
        &[("malformed-receipt", "/observations/0/cell/failed_tests")],
    ),
    (
        "build-wrong-type",
        &[Set("/observations/0/cell/build", r#""deadbeef""#)],
        &[("malformed-receipt", "/observations/0/cell/build")],
    ),
    // EXCEPTION: a present-null test_filter is not the absent unfiltered cell.
    (
        "test-filter-null",
        &[Set("/observations/0/cell/test_filter", "null")],
        &[("malformed-receipt", "/observations/0/cell/test_filter")],
    ),
];

/// The failing variants, applied after [`FAIL`].
const FAILURE_CELLS: &[Cell] = &[
    ("fail-control", &[], &[]),
    // EXCEPTION: absent failed_tests reads as []: a complete failure must
    // still name a test or say it truncated the list.
    (
        "fail-failed-tests-absent",
        &[Remove("/observations/0/cell/failed_tests")],
        &[("malformed-receipt", "/observations/0/cell")],
    ),
    (
        "fail-failed-tests-empty",
        &[Set("/observations/0/cell/failed_tests", "[]")],
        &[("malformed-receipt", "/observations/0/cell")],
    ),
    // A failure needs no proof, whatever its producer.
    ("fail-proof-absent", &[Remove("/observations/0/proof")], &[]),
];

#[test]
fn robustness_original_collection_fields() {
    let control = json(include_bytes!(
        "../../../tests/fixtures/parity/v-control-hosted.json"
    ));
    run(
        &control,
        COLLECTION_CELLS,
        rehashed,
        contracts::validate_collection,
    );
    let failing = edited(&control, FAIL);
    run(
        &failing,
        FAILURE_CELLS,
        rehashed,
        contracts::validate_collection,
    );
}

#[test]
fn robustness_original_collection_parse_agrees_with_validation() {
    let control = include_bytes!("../../../tests/fixtures/parity/v-control-hosted.json");
    let parsed =
        contracts::parse_collection(control, contracts::COLLECTION_SIZE_LIMIT).expect("control");
    let observation = &parsed.observations()[0];
    // Absent optional fields read as absent, never as a default value.
    assert_eq!(observation.retry_of(), None);
    assert_eq!(observation.features(), None);
    assert_eq!(observation.test_filter(), None);
    assert!(!observation.cell().contains("build"));
    let mut doubled = control.to_vec();
    doubled.extend_from_slice(control);
    let problems = contracts::parse_collection(&doubled, contracts::COLLECTION_SIZE_LIMIT)
        .expect_err("two documents");
    assert_eq!(
        located(&problems),
        expected(&[("trailing-content", "")]),
        "{problems:?}"
    );
}

// --- Original evidence: receipts ----------------------------------------

const RECEIPT_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "schema-version-null",
        &[Set("/schema_version", "null")],
        &[("unknown-schema-version", "/schema_version")],
    ),
    (
        "schema-version-string",
        &[Set("/schema_version", r#""2""#)],
        &[("unknown-schema-version", "/schema_version")],
    ),
    (
        "base-null",
        &[Set("/base", "null")],
        &[("malformed-receipt", "/base")],
    ),
    (
        "scope-identity-null",
        &[Set("/scope_identity", "null")],
        &[("malformed-receipt", "/scope_identity")],
    ),
    (
        "host-wrong-type",
        &[Set("/host", r#""mac""#)],
        &[("malformed-receipt", "/host")],
    ),
    (
        "cells-wrong-type",
        &[Set("/cells", r#""claudine""#)],
        &[("malformed-receipt", "/cells")],
    ),
    (
        "cells-mixed",
        &[Set("/cells/1", "null")],
        &[("malformed-receipt", "/cells/1")],
    ),
];

#[test]
fn robustness_original_receipt_fields() {
    let control = json(include_bytes!(
        "../../../tests/fixtures/parity/v-receipt-control.json"
    ));
    run(&control, RECEIPT_CELLS, plain, contracts::validate_receipt);
    let bytes = include_bytes!("../../../tests/fixtures/parity/v-receipt-control.json");
    let receipt = contracts::parse_receipt(bytes, LIMIT).expect("control receipt");
    assert_eq!(receipt, control);
    let problems = contracts::parse_receipt(br#"{"cells":[],"cells":[]}"#, LIMIT)
        .expect_err("duplicate key");
    assert_eq!(located(&problems), expected(&[("duplicate-key", "/cells")]));
}

// --- Original evidence: completion records ------------------------------

const COMPLETION_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "not-an-object",
        &[Set("", "[]")],
        &[("completion-plan-unreadable", "")],
    ),
    (
        "schema-version-absent",
        &[Remove("/schema_version")],
        &[("completion-plan-unreadable", "/schema_version")],
    ),
    (
        "schema-version-null",
        &[Set("/schema_version", "null")],
        &[("completion-manifest-schema", "/schema_version")],
    ),
    (
        "schema-version-string",
        &[Set("/schema_version", r#""1""#)],
        &[("completion-manifest-schema", "/schema_version")],
    ),
    (
        "package-null",
        &[Set("/package", "null")],
        &[("completion-plan-unreadable", "/package")],
    ),
    (
        "package-empty",
        &[Set("/package", r#""""#)],
        &[("completion-plan-unreadable", "/package")],
    ),
    (
        "run-wrong-type",
        &[Set("/run", "43053316051")],
        &[("completion-plan-unreadable", "/run")],
    ),
    (
        "attempt-null",
        &[Set("/attempt", "null")],
        &[("completion-plan-unreadable", "/attempt")],
    ),
    (
        "attempt-zero",
        &[Set("/attempt", "0")],
        &[("completion-plan-unreadable", "/attempt")],
    ),
    (
        "attempt-string",
        &[Set("/attempt", r#""1""#)],
        &[("completion-plan-unreadable", "/attempt")],
    ),
    (
        "attempt-float",
        &[Set("/attempt", "1.0")],
        &[("completion-plan-unreadable", "/attempt")],
    ),
    (
        "environment-null",
        &[Set("/environment", "null")],
        &[("completion-cell-unknown", "/environment")],
    ),
    (
        "gate-empty",
        &[Set("/gate", r#""""#)],
        &[("completion-cell-unknown", "/gate")],
    ),
    (
        "head-short",
        &[Set("/head", r#""c26823f6""#)],
        &[("completion-plan-unreadable", "/head")],
    ),
    (
        "complete-absent",
        &[Remove("/complete")],
        &[("completion-plan-unreadable", "/complete")],
    ),
    (
        "complete-false",
        &[Set("/complete", "false")],
        &[("completion-plan-unreadable", "/complete")],
    ),
    (
        "complete-string",
        &[Set("/complete", r#""true""#)],
        &[("completion-plan-unreadable", "/complete")],
    ),
    (
        "reports-null",
        &[Set("/reports", "null")],
        &[("completion-report-missing", "/reports")],
    ),
    (
        "reports-mixed",
        &[Set("/reports/1", "7")],
        &[("completion-report-missing", "/reports")],
    ),
    ("reports-empty", &[Set("/reports", "[]")], &[]),
    (
        "nextest-version-absent",
        &[Remove("/nextest_version")],
        &[("completion-plan-unreadable", "/nextest_version")],
    ),
    (
        "nextest-version-null",
        &[Set("/nextest_version", "null")],
        &[("completion-plan-unreadable", "/nextest_version")],
    ),
    (
        "nextest-version-empty",
        &[Set("/nextest_version", r#""""#)],
        &[("completion-plan-unreadable", "/nextest_version")],
    ),
    // FROZEN: build, gate_inputs, companions, and backends are key-checked
    // only; nothing this client decides reads them.
    ("build-wrong-type", &[Set("/build", "7")], &[]),
    ("gate-inputs-null", &[Set("/gate_inputs", "null")], &[]),
    (
        "bound-to-another-attempt",
        &[Set("/attempt", "2")],
        &[("completion-cell-unknown", "/attempt")],
    ),
    (
        "bound-to-another-head",
        &[Set("/head", r#""cccccccccccccccccccccccccccccccccccccccc""#)],
        &[("completion-cell-unknown", "/head")],
    ),
    (
        "bound-to-another-package",
        &[Set("/package", r#""claudine""#)],
        &[("completion-cell-unknown", "/package")],
    ),
];

/// The hosted-cell observation's proof binding.
fn hosted_cell(envelope: &[u8]) -> ProofCell {
    let envelope = json(envelope);
    let envelope = envelope.as_object().expect("envelope");
    let text = |name: &str| envelope.get(name).and_then(Json::as_str).expect(name);
    let observation = envelope
        .get("observation")
        .and_then(Json::as_object)
        .expect("observation");
    ProofCell::of(observation, text("environment"), text("head"))
}

#[test]
fn robustness_completion_record_fields() {
    let cell = hosted_cell(include_bytes!(
        "../../../tests/fixtures/hosted-cell/observation/observation.json"
    ));
    let control = json(include_bytes!(
        "../../../tests/fixtures/hosted-cell/completion/completion.json"
    ));
    run(&control, COMPLETION_CELLS, plain, |document| {
        let bytes = canonical::canonical(document);
        contracts::proof_problems(ProofKind::CompletionRecord, bytes.as_bytes(), &cell)
    });
    let problems = contracts::proof_problems(
        ProofKind::CompletionRecord,
        br#"{"run":"1","run":"1"}"#,
        &cell,
    );
    assert_eq!(
        located(&problems),
        expected(&[("completion-plan-unreadable", "/run")])
    );
}

// --- Original evidence: expected listings -------------------------------

const LISTING_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "not-an-object",
        &[Set("", "null")],
        &[("completion-manifest-schema", "")],
    ),
    (
        "schema-version-null",
        &[Set("/schema_version", "null")],
        &[("completion-manifest-schema", "/schema_version")],
    ),
    (
        "schema-version-previous",
        &[Set("/schema_version", "1")],
        &[("completion-manifest-schema", "/schema_version")],
    ),
    (
        "from-archive-absent",
        &[Remove("/from_archive")],
        &[("completion-manifest-provenance", "/from_archive")],
    ),
    (
        "selection-absent",
        &[Remove("/selection")],
        &[("completion-manifest-provenance", "/selection")],
    ),
    (
        "unknown-field",
        &[Set("/listed_at", r#""2026-11-02""#)],
        &[("completion-manifest-provenance", "/listed_at")],
    ),
    (
        "target-null",
        &[Set("/target", "null")],
        &[("completion-manifest-target", "/target")],
    ),
    (
        "target-other",
        &[Set("/target", r#""aarch64-pc-windows-msvc""#)],
        &[("completion-manifest-target", "/target")],
    ),
    (
        "environment-null",
        &[Set("/environment", "null")],
        &[("completion-manifest-provenance", "/environment")],
    ),
    (
        "tier-other",
        &[Set("/tier", r#""L2""#)],
        &[("completion-manifest-provenance", "/tier")],
    ),
    (
        "nextest-version-null",
        &[Set("/nextest_version", "null")],
        &[("completion-manifest-provenance", "/nextest_version")],
    ),
    (
        "nextest-version-blank",
        &[Set("/nextest_version", r#"" ""#)],
        &[("completion-manifest-provenance", "/nextest_version")],
    ),
    (
        "nextest-version-wrong-type",
        &[Set("/nextest_version", "151")],
        &[("completion-manifest-provenance", "/nextest_version")],
    ),
    (
        "packages-null",
        &[Set("/packages", "null")],
        &[("completion-manifest-provenance", "/packages")],
    ),
    (
        "packages-empty",
        &[Set("/packages", "{}")],
        &[("completion-manifest-provenance", "/packages")],
    ),
    (
        "package-listing-null",
        &[Set("/packages/queue", "null")],
        &[
            ("completion-manifest-provenance", "/packages/queue/tests"),
            ("completion-manifest-provenance", "/packages/queue/ignored"),
            ("completion-manifest-provenance", "/packages/queue/excluded"),
        ],
    ),
    (
        "package-tests-absent",
        &[Remove("/packages/queue/tests")],
        &[("completion-manifest-provenance", "/packages/queue/tests")],
    ),
    // The structural check needs each list present; comparing the listed
    // identities with a report is qualification's.
    ("package-tests-null", &[Set("/packages/queue/tests", "null")], &[]),
    ("backends-absent", &[Remove("/backends")], &[]),
    (
        "companion-suites-absent",
        &[Remove("/companion_suites")],
        &[],
    ),
];

#[test]
fn robustness_expected_listing_fields() {
    let cell = hosted_cell(include_bytes!(
        "../../../tests/fixtures/hosted-cell/observation/observation.json"
    ));
    let control = json(include_bytes!(
        "../../../tests/fixtures/hosted-cell/junit/expected-L1.json"
    ));
    run(&control, LISTING_CELLS, plain, |document| {
        let bytes = canonical::canonical(document);
        contracts::proof_problems(ProofKind::ExpectedListing, bytes.as_bytes(), &cell)
    });
    let problems = contracts::proof_problems(ProofKind::ExpectedListing, b"{} []", &cell);
    assert_eq!(
        located(&problems),
        expected(&[("completion-manifest-schema", "")])
    );
}

/// A hosted observation whose attempt no `u64` holds still binds its
/// completion record's attempt; it is never skipped.
#[test]
fn robustness_completion_binding_never_skips_an_unrepresentable_attempt() {
    let envelope = json(include_bytes!(
        "../../../tests/fixtures/hosted-cell/observation/observation.json"
    ));
    let envelope = rehash_envelope(&edited(
        &envelope,
        &[Set("/observation/producer/attempt", "18446744073709551617")],
    ));
    let object = envelope.as_object().expect("envelope");
    let observation = object
        .get("observation")
        .and_then(Json::as_object)
        .expect("observation");
    assert_eq!(
        contracts::validate_observation(
            &Json::Object(observation.clone()),
            &Json::string("windows-latest"),
            ""
        ),
        Vec::new(),
        "the frozen validator accepts any positive integer attempt"
    );
    let cell = ProofCell::of(
        observation,
        "windows-latest",
        "c26823f69310efb3ef13ad6d9ffa92da6dda7e2f",
    );
    let completion =
        include_bytes!("../../../tests/fixtures/hosted-cell/completion/completion.json");
    let problems = contracts::proof_problems(ProofKind::CompletionRecord, completion, &cell);
    assert_eq!(
        located(&problems),
        expected(&[("completion-cell-unknown", "/attempt")]),
        "{problems:?}"
    );
}

fn rehash_envelope(envelope: &Json) -> Json {
    let object = envelope.as_object().expect("envelope");
    let mut observation = object
        .get("observation")
        .and_then(Json::as_object)
        .expect("observation")
        .clone();
    let id = canonical::observation_identity(&observation);
    observation.insert("observation_id", Json::string(&id));
    put(envelope, &tokens("/observation"), Some(&Json::Object(observation)))
}

// --- R2 documents: indexes and pointers ---------------------------------

const INDEX_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "revision-wrong-type",
        &[Set("/revision", "7")],
        &[("invalid-field", "/revision")],
    ),
    (
        "revision-empty",
        &[Set("/revision", r#""""#)],
        &[("invalid-field", "/revision")],
    ),
    (
        "revision-lone-surrogate",
        &[Set("/revision", r#""\ud800""#)],
        &[("invalid-field", "/revision")],
    ),
    (
        "revision-not-content-named",
        &[Set("/revision", r#""revisions/main/claudine/latest.json""#)],
        &[("integrity", "/revision")],
    ),
    (
        "sha256-absent",
        &[Remove("/sha256")],
        &[("missing-field", "/sha256")],
    ),
    ("bytes-zero", &[Set("/bytes", "0")], &[("invalid-field", "/bytes")]),
    (
        "bytes-over-bound",
        &[Set("/bytes", "262145")],
        &[("invalid-field", "/bytes")],
    ),
    // `kind` is read before anything else; a null kind is a wrong kind.
    ("kind-null", &[Set("/kind", "null")], &[("wrong-kind", "/kind")]),
    (
        "kind-absent",
        &[Remove("/kind")],
        &[("missing-field", "/kind")],
    ),
];

const POINTER_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("head-empty", &[Set("/head", r#""""#)], &[("invalid-field", "/head")]),
    ("head-wrong-type", &[Set("/head", "7")], &[("invalid-field", "/head")]),
    (
        "head-uppercase",
        &[Set("/head", r#""BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB""#)],
        &[("invalid-field", "/head")],
    ),
    (
        "inputs-not-a-descriptor",
        &[Set("/inputs", r#""latest""#)],
        &[("invalid-field", "/inputs")],
    ),
    (
        "inputs-exact-tree",
        &[Set(
            "/inputs",
            r#""tree-cccccccccccccccccccccccccccccccccccccccc""#,
        )],
        &[],
    ),
    (
        "inputs-narrowed",
        &[Set(
            "/inputs",
            r#""narrowed/e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1/tree-cccccccccccccccccccccccccccccccccccccccc""#,
        )],
        &[],
    ),
    (
        "inputs-narrowed-short-digest",
        &[Set(
            "/inputs",
            r#""narrowed/e1e1/tree-cccccccccccccccccccccccccccccccccccccccc""#,
        )],
        &[("invalid-field", "/inputs")],
    ),
    (
        "revision-absent",
        &[Remove("/revision")],
        &[("missing-field", "/revision")],
    ),
    ("sha256-null", &[Set("/sha256", "null")], &[("null-field", "/sha256")]),
    (
        "bytes-string",
        &[Set("/bytes", r#""6224""#)],
        &[("invalid-field", "/bytes")],
    ),
];

#[test]
fn robustness_cell_index_and_main_pointer_fields() {
    let record = include_bytes!("../../../tests/fixtures/robustness/cell-record.json");
    let index_bytes = include_bytes!("../../../tests/fixtures/robustness/cell-index.json");
    let pointer_bytes = include_bytes!("../../../tests/fixtures/robustness/main-pointer.json");
    let index = CellIndex::load(index_bytes).expect("control index");
    assert_eq!(index.to_canonical().expect("canonical").as_bytes(), index_bytes);
    index.verify(record).expect("the index names the fixture revision");
    let pointer = MainPointer::load(pointer_bytes).expect("control pointer");
    assert_eq!(pointer.to_canonical().expect("canonical").as_bytes(), pointer_bytes);
    pointer.verify(record).expect("the pointer names the fixture revision");

    run(&json(index_bytes), INDEX_CELLS, plain, document_problems::<CellIndex>);
    run(&json(pointer_bytes), POINTER_CELLS, plain, document_problems::<MainPointer>);
}

// --- R2 documents: attachments ------------------------------------------

const ATTACHMENT_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("attachments-empty", &[Set("/attachments", "[]")], &[]),
    (
        "attachments-null",
        &[Set("/attachments", "null")],
        &[("null-field", "/attachments")],
    ),
    (
        "attachments-wrong-type",
        &[Set("/attachments", "{}")],
        &[("invalid-field", "/attachments")],
    ),
    (
        "attachments-mixed",
        &[Set("/attachments/0", "7")],
        &[("invalid-field", "/attachments/0")],
    ),
    (
        "attachments-all-invalid",
        &[Set("/attachments", r#"[7,"report"]"#)],
        &[("invalid-field", "/attachments/0"), ("invalid-field", "/attachments/1")],
    ),
    (
        "observation-id-not-an-identity",
        &[Set("/attachments/0/observation_id", r#""a58b-not-an-id""#)],
        &[("invalid-field", "/attachments/0/observation_id")],
    ),
    (
        "reference-kind-unknown",
        &[Set("/attachments/0/reference_kind", r#""log""#)],
        &[("invalid-field", "/attachments/0/reference_kind")],
    ),
    (
        "original-reference-empty",
        &[Set("/attachments/0/original_reference", r#""""#)],
        &[("invalid-field", "/attachments/0/original_reference")],
    ),
    (
        "original-digest-wrong-type",
        &[Set("/attachments/0/original_digest", "7")],
        &[("invalid-field", "/attachments/0/original_digest")],
    ),
    (
        "availability-unknown",
        &[Set("/attachments/0/availability", r#""expired""#)],
        &[("invalid-field", "/attachments/0/availability")],
    ),
    (
        "available-without-blob",
        &[Remove("/attachments/0/blob")],
        &[("invalid-field", "/attachments/0/blob")],
    ),
    (
        "available-with-reason",
        &[Set("/attachments/0/reason", r#""recovered""#)],
        &[("invalid-field", "/attachments/0/blob")],
    ),
    // EXCEPTION: unavailable bytes keep their audit metadata.
    (
        "unavailable-with-reason",
        &[
            Set("/attachments/0/availability", r#""unavailable""#),
            Remove("/attachments/0/blob"),
            Set("/attachments/0/reason", r#""the host directory is gone""#),
        ],
        &[],
    ),
    // EXCEPTION: a historic proof digest need not be hex, so an
    // unavailable attachment may record any non-empty digest.
    (
        "unavailable-historic-digest",
        &[
            Set("/attachments/0/original_digest", r#""not-a-hex-digest""#),
            Set("/attachments/0/availability", r#""unavailable""#),
            Remove("/attachments/0/blob"),
            Set("/attachments/0/reason", r#""never retained""#),
        ],
        &[],
    ),
    (
        "unavailable-without-reason",
        &[
            Set("/attachments/0/availability", r#""unavailable""#),
            Remove("/attachments/0/blob"),
        ],
        &[("invalid-field", "/attachments/0/reason")],
    ),
    (
        "unavailable-reason-empty",
        &[
            Set("/attachments/0/availability", r#""unavailable""#),
            Remove("/attachments/0/blob"),
            Set("/attachments/0/reason", r#""""#),
        ],
        &[("invalid-field", "/attachments/0/reason")],
    ),
    (
        "available-digest-differs-from-blob",
        &[Set(
            "/attachments/0/original_digest",
            r#""abababababababababababababababababababababababababababababababac""#,
        )],
        &[("integrity", "/attachments/0/blob")],
    ),
    (
        "blob-sha256-uppercase",
        &[Set(
            "/attachments/0/blob/sha256",
            r#""ABABABABABABABABABABABABABABABABABABABABABABABABABABABABABABABAB""#,
        )],
        &[("invalid-field", "/attachments/0/blob/sha256")],
    ),
    (
        "blob-bytes-negative",
        &[Set("/attachments/0/blob/bytes", "-1")],
        &[("invalid-field", "/attachments/0/blob/bytes")],
    ),
    (
        "blob-unknown-field",
        &[Set("/attachments/0/blob/etag", r#""x""#)],
        &[("unknown-field", "/attachments/0/blob/etag")],
    ),
    (
        "blob-key-not-named-by-digest",
        &[Set("/attachments/0/blob/key", r#""blobs/sha256/claudine-L1.xml""#)],
        &[("integrity", "/attachments/0/blob/key")],
    ),
];

#[test]
fn robustness_attachment_manifest_fields() {
    let bytes = include_bytes!("../../../tests/fixtures/robustness/attachment-manifest.json");
    let manifest = AttachmentManifest::load(bytes).expect("control manifest");
    assert_eq!(manifest.to_canonical().expect("canonical").as_bytes(), bytes);
    run(&json(bytes), ATTACHMENT_CELLS, plain, document_problems::<AttachmentManifest>);

    // One list in another order has another spelling, so it is refused.
    let control = json(bytes);
    let mut reversed = control
        .as_object()
        .and_then(|object| object.get("attachments"))
        .and_then(Json::as_array)
        .expect("attachments")
        .to_vec();
    reversed.reverse();
    let unsorted = put(&control, &tokens("/attachments"), Some(&Json::Array(reversed)));
    assert_eq!(
        located(&document_problems::<AttachmentManifest>(&unsorted)),
        expected(&[("invalid-field", "/attachments")])
    );
}

// --- R2 documents: cell records -----------------------------------------

const RECORD_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "repository-id-zero",
        &[Set("/repository_id", "0")],
        &[("invalid-field", "/repository_id")],
    ),
    (
        "repository-id-string",
        &[Set("/repository_id", r#""1131837348""#)],
        &[("invalid-field", "/repository_id")],
    ),
    ("scope-null", &[Set("/scope", "null")], &[("null-field", "/scope")]),
    ("scope-pull-request", &[Set("/scope", r#""prs/7""#)], &[]),
    (
        "scope-pull-request-zero",
        &[Set("/scope", r#""prs/0""#)],
        &[("invalid-field", "/scope")],
    ),
    (
        "scope-pull-request-padded",
        &[Set("/scope", r#""prs/07""#)],
        &[("invalid-field", "/scope")],
    ),
    (
        "scope-branch-not-a-digest",
        &[Set("/scope", r#""branches/feature""#)],
        &[("invalid-field", "/scope")],
    ),
    ("cell-wrong-type", &[Set("/cell", r#""claudine""#)], &[("invalid-field", "/cell")]),
    (
        "cell-unknown-member",
        &[Set("/cell/target", r#""aarch64-apple-darwin""#)],
        &[("unknown-field", "/cell/target")],
    ),
    (
        "cell-package-empty",
        &[Set("/cell/package", r#""""#)],
        &[("invalid-field", "/cell/package")],
    ),
    (
        "cell-environment-empty",
        &[Set("/cell/environment", r#""""#)],
        &[("invalid-field", "/cell/environment")],
    ),
    (
        "cell-environment-wrong-type",
        &[Set("/cell/environment", "7")],
        &[("invalid-field", "/cell/environment")],
    ),
    (
        "cell-environment-other",
        &[Set("/cell/environment", r#""ubuntu-latest""#)],
        &[
            ("invalid-field", "/groups/0/environment"),
            ("invalid-field", "/groups/1/environment"),
        ],
    ),
    (
        "cell-gate-unknown",
        &[Set("/cell/gate", r#""L9""#)],
        &[("invalid-field", "/cell/gate")],
    ),
    (
        "inputs-not-a-descriptor",
        &[Set("/inputs", r#""latest""#)],
        &[("invalid-field", "/inputs")],
    ),
    // Unfiltered observations of tree `ccc…` are also exact-tree evidence.
    (
        "inputs-exact-tree",
        &[Set(
            "/inputs",
            r#""tree-cccccccccccccccccccccccccccccccccccccccc""#,
        )],
        &[],
    ),
    (
        "inputs-other-identity",
        &[Set("/inputs", r#""0123abcd""#)],
        &[
            ("invalid-field", "/groups/0/observations/0/cell"),
            ("invalid-field", "/groups/0/observations/1/cell"),
            ("invalid-field", "/groups/0/observations/2/cell"),
        ],
    ),
    ("groups-null", &[Set("/groups", "null")], &[("null-field", "/groups")]),
    (
        "groups-wrong-type",
        &[Set("/groups", "{}")],
        &[("invalid-field", "/groups")],
    ),
    (
        "command-groups-absent",
        &[Remove("/command_groups")],
        &[("missing-field", "/command_groups")],
    ),
    (
        "attachments-absent",
        &[Remove("/attachments")],
        &[("missing-field", "/attachments")],
    ),
    (
        "group-collection-id-not-a-digest",
        &[Set("/groups/0/collection_id", r#""8c7a64a9""#)],
        &[("invalid-field", "/groups/0/collection_id")],
    ),
    (
        "group-collection-bytes-over-bound",
        &[Set("/groups/1/collection_bytes", "262145")],
        &[("document-too-large", "/groups/1/collection_bytes")],
    ),
    (
        "group-collection-bytes-string",
        &[Set("/groups/1/collection_bytes", r#""1400""#)],
        &[("invalid-field", "/groups/1/collection_bytes")],
    ),
    (
        "group-retained-digest-other",
        &[Set(
            "/groups/1/retained_sha256",
            r#""e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1""#,
        )],
        &[("integrity", "/groups/1/retained_sha256")],
    ),
    (
        "group-head-short",
        &[Set("/groups/1/head", r#""bbbbbbbb""#)],
        &[("invalid-field", "/groups/1/head")],
    ),
    (
        "group-observations-wrong-type",
        &[Set("/groups/1/observations", "{}")],
        &[("invalid-field", "/groups/1/observations")],
    ),
    // A retained observation is checked by the original validators.
    (
        "group-observation-outcome-unknown",
        &[Set("/groups/0/observations/2/cell/outcome", r#""flaky""#)],
        &[
            ("observation-id-mismatch", "/groups/0/observations/2/observation_id"),
            ("observation-proof-missing", "/groups/0/observations/2/proof"),
            ("malformed-receipt", "/groups/0/observations/2/cell/outcome"),
        ],
    ),
];

/// `record` with one attachment of `observation` made unavailable.
fn unavailable(record: &Json, index: usize) -> Json {
    let at = |name: &str| format!("/attachments/{index}/{name}");
    let mut document = put(
        record,
        &tokens(&at("availability")),
        Some(&Json::string("unavailable")),
    );
    document = put(&document, &tokens(&at("blob")), None);
    put(
        &document,
        &tokens(&at("reason")),
        Some(&Json::string("the host directory no longer retains it")),
    )
}

#[test]
fn robustness_cell_record_fields() {
    let bytes = include_bytes!("../../../tests/fixtures/robustness/cell-record.json");
    let record = CellRecord::load(bytes).expect("control record");
    assert_eq!(record.to_canonical().expect("canonical").as_bytes(), bytes);
    run(&json(bytes), RECORD_CELLS, plain, document_problems::<CellRecord>);
}

#[test]
fn robustness_record_exceptions_keep_history_but_prove_nothing() {
    let bytes = include_bytes!("../../../tests/fixtures/robustness/cell-record.json");
    let record = CellRecord::load(bytes).expect("control record");
    let pass = record.groups()[0]
        .observations()
        .iter()
        .find(|observation| observation.outcome() == "pass")
        .expect("the retry chain ends in a pass")
        .id()
        .to_owned();
    assert_eq!(record.proof_blobs(&pass).map(|blobs| blobs.len()), Some(3));

    // EXCEPTION: a compacted group (no retained observation) is valid and
    // proves nothing.
    let compacted = &record.groups()[1];
    assert!(compacted.observations().is_empty());
    let original = include_bytes!("../../../tests/fixtures/parity/v-control-rig.json");
    assert_eq!(compacted.collection_bytes(), original.len() as u64);

    // EXCEPTION: an explicit unavailable attachment keeps the observation
    // and its metadata, and proves no pass.
    let report = record
        .attachments()
        .iter()
        .position(|attachment| {
            attachment.observation_id == pass && attachment.reference_kind == ReferenceKind::Report
        })
        .expect("the pass's report");
    let text = canonical::canonical(&unavailable(&json(bytes), report));
    let degraded = CellRecord::load(text.as_bytes()).expect("unavailable bytes are recordable");
    assert_eq!(degraded.proof_blobs(&pass), None);
    assert_eq!(degraded.groups(), record.groups());
    let kept = &degraded.attachments()[report];
    assert_eq!(
        (kept.original_reference.as_str(), kept.proof()),
        ("claudine-L1.xml", None)
    );

    // Recovering the bytes later supersedes the unavailable entry.
    let merged = degraded.merge(&record).expect("same header");
    assert_eq!(merged.proof_blobs(&pass).map(|blobs| blobs.len()), Some(3));
}

#[test]
fn robustness_empty_record_groups_and_collections() {
    let empty = include_bytes!("../../../tests/fixtures/parity/collection-empty.json");
    let parsed = contracts::parse_collection(empty, contracts::COLLECTION_SIZE_LIMIT)
        .expect("EXCEPTION: an empty version-3 collection is valid");
    assert_eq!(parsed.observations().len(), 0);
    let group = CollectionGroup::from_original(empty, &[]).expect("an empty group");
    let header = CellRecordHeader {
        repository_id: 1_131_837_348,
        scope: "main".to_owned(),
        cell: CellKey {
            package: "claudine".to_owned(),
            environment: "macos-latest".to_owned(),
            gate: "L1".to_owned(),
        },
        inputs: "deadbeefcafe".to_owned(),
    };
    let record = CellRecord::new(header, vec![group], Vec::new(), Vec::new())
        .expect("a record of compacted groups is valid");
    assert!(record.groups()[0].observations().is_empty());

    // EXCEPTION: a version-2 receipt with no cells is invalid.
    let receipt = json(include_bytes!(
        "../../../tests/fixtures/parity/v-receipt-control.json"
    ));
    let problems = contracts::validate_receipt(&edited(&receipt, &[Set("/cells", "[]")]));
    assert_eq!(located(&problems), expected(&[("malformed-receipt", "/cells")]));
}

// --- R2 documents: command observations ---------------------------------

const COMMAND_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "group-environment-other",
        &[Set("/command_groups/0/environment", r#""macos-latest""#)],
        &[("invalid-field", "/command_groups/0/observations")],
    ),
    (
        "group-observations-empty",
        &[Set("/command_groups/0/observations", "[]")],
        &[("invalid-field", "/command_groups/0/observations")],
    ),
    (
        "group-run-attempt-zero",
        &[Set("/command_groups/0/run/attempt", "0")],
        &[("invalid-field", "/command_groups/0/run/attempt")],
    ),
    (
        "group-head-short",
        &[Set("/command_groups/0/head", r#""bbbb""#)],
        &[("invalid-field", "/command_groups/0/head")],
    ),
    (
        "repository-id-zero",
        &[Set("/command_groups/0/observations/0/repository_id", "0")],
        &[("invalid-field", "/command_groups/0/observations/0/repository_id")],
    ),
    (
        "environment-empty",
        &[Set("/command_groups/0/observations/0/environment", r#""""#)],
        &[("invalid-field", "/command_groups/0/observations/0/environment")],
    ),
    (
        "head-wrong-type",
        &[Set("/command_groups/0/observations/0/head", "7")],
        &[("invalid-field", "/command_groups/0/observations/0/head")],
    ),
    (
        "tree-null",
        &[Set("/command_groups/0/observations/0/tree", "null")],
        &[("null-field", "/command_groups/0/observations/0/tree")],
    ),
    (
        "run-workflow-empty",
        &[Set("/command_groups/0/observations/0/run/workflow", r#""""#)],
        &[("invalid-field", "/command_groups/0/observations/0/run/workflow")],
    ),
    (
        "run-id-wrong-type",
        &[Set("/command_groups/0/observations/0/run/run_id", "500")],
        &[("invalid-field", "/command_groups/0/observations/0/run/run_id")],
    ),
    (
        "run-attempt-null",
        &[Set("/command_groups/0/observations/0/run/attempt", "null")],
        &[("null-field", "/command_groups/0/observations/0/run/attempt")],
    ),
    (
        "package-empty",
        &[Set("/command_groups/0/observations/0/package", r#""""#)],
        &[("invalid-field", "/command_groups/0/observations/0/package")],
    ),
    (
        "gate-test-tier",
        &[Set("/command_groups/0/observations/0/gate", r#""L1""#)],
        &[("invalid-field", "/command_groups/0/observations/0/gate")],
    ),
    // The original identities' `str()` coercion is not inherited here.
    (
        "gate-input-identity-integer",
        &[Set(
            "/command_groups/0/observations/0/gate_input_identity",
            "12345678",
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/gate_input_identity",
        )],
    ),
    (
        "gate-input-identity-empty",
        &[Set(
            "/command_groups/0/observations/0/gate_input_identity",
            r#""""#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/gate_input_identity",
        )],
    ),
    (
        "invocation-command-absent",
        &[Remove("/command_groups/0/observations/0/invocation/command")],
        &[(
            "missing-field",
            "/command_groups/0/observations/0/invocation/command",
        )],
    ),
    (
        "target-kinds-unsorted",
        &[Set(
            "/command_groups/0/observations/0/invocation/target_kinds",
            r#"["test","lib"]"#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/invocation/target_kinds",
        )],
    ),
    (
        "target-kinds-mixed",
        &[Set(
            "/command_groups/0/observations/0/invocation/target_kinds",
            r#"["lib",7]"#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/invocation/target_kinds/1",
        )],
    ),
    (
        "target-kinds-all-invalid",
        &[Set(
            "/command_groups/0/observations/0/invocation/target_kinds",
            r#"["",7]"#,
        )],
        &[
            (
                "invalid-field",
                "/command_groups/0/observations/0/invocation/target_kinds/0",
            ),
            (
                "invalid-field",
                "/command_groups/0/observations/0/invocation/target_kinds/1",
            ),
        ],
    ),
    // A valid shape that changes the content no longer matches its ID.
    (
        "dependents-empty",
        &[Set(
            "/command_groups/0/observations/0/invocation/dependents",
            "[]",
        )],
        &[(
            "observation-id-mismatch",
            "/command_groups/0/observations/0/observation_id",
        )],
    ),
    (
        "dependents-duplicate",
        &[Set(
            "/command_groups/0/observations/0/invocation/dependents",
            r#"["beta","beta"]"#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/invocation/dependents",
        )],
    ),
    (
        "companions-unsorted",
        &[Set(
            "/command_groups/0/observations/0/invocation/companions",
            r#"[{"name":"b","identity":"deadbeef"},{"name":"a","identity":"deadbeef"}]"#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/invocation/companions",
        )],
    ),
    (
        "companion-identity-integer",
        &[Set(
            "/command_groups/0/observations/0/invocation/companions",
            r#"[{"name":"a","identity":12345678}]"#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/invocation/companions/0/identity",
        )],
    ),
    (
        "outcome-unknown",
        &[Set("/command_groups/0/observations/0/outcome", r#""success""#)],
        &[("invalid-field", "/command_groups/0/observations/0/outcome")],
    ),
    (
        "status-reference-empty",
        &[Set(
            "/command_groups/0/observations/0/status/reference",
            r#""""#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/status/reference",
        )],
    ),
    (
        "status-bytes-string",
        &[Set("/command_groups/0/observations/0/status/bytes", r#""104""#)],
        &[("invalid-field", "/command_groups/0/observations/0/status/bytes")],
    ),
    (
        "completion-absent-on-pass",
        &[Remove("/command_groups/0/observations/0/completion")],
        &[(
            "observation-proof-missing",
            "/command_groups/0/observations/0/completion",
        )],
    ),
    (
        "completion-null",
        &[Set("/command_groups/0/observations/0/completion", "null")],
        &[("null-field", "/command_groups/0/observations/0/completion")],
    ),
    (
        "retry-of-not-an-id",
        &[Set("/command_groups/0/observations/0/retry_of", r#""abc""#)],
        &[("invalid-field", "/command_groups/0/observations/0/retry_of")],
    ),
    (
        "observation-id-absent",
        &[Remove("/command_groups/0/observations/0/observation_id")],
        &[(
            "missing-field",
            "/command_groups/0/observations/0/observation_id",
        )],
    ),
    (
        "observation-id-uppercase",
        &[Set(
            "/command_groups/0/observations/0/observation_id",
            r#""5A26EE35D3A1BA397BAE82FD06B717332FBE36AA170BFC11BDDFD6D77F509E8C""#,
        )],
        &[(
            "invalid-field",
            "/command_groups/0/observations/0/observation_id",
        )],
    ),
    (
        "kind-other",
        &[Set("/command_groups/0/observations/0/kind", r#""cell_record""#)],
        &[("wrong-kind", "/command_groups/0/observations/0/kind")],
    ),
];

#[test]
fn robustness_command_observation_fields() {
    let bytes = include_bytes!("../../../tests/fixtures/robustness/command-record.json");
    let record = CellRecord::load(bytes).expect("control command record");
    assert_eq!(record.to_canonical().expect("canonical").as_bytes(), bytes);
    let observation = &record.command_groups()[0].observations()[0];
    assert_eq!(record.proof_blobs(observation.id()).map(|blobs| blobs.len()), Some(2));
    run(&json(bytes), COMMAND_CELLS, plain, document_problems::<CellRecord>);
}

/// `status.json` edits, each checked against an observation that cites the
/// edited bytes, so only the binding is under test.
const STATUS_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("not-an-object", &[Set("", "[]")], &[("status-unreadable", "/status")]),
    (
        "package-null",
        &[Set("/package", "null")],
        &[("status-binding", "/status/package")],
    ),
    (
        "job-other",
        &[Set("/job", r#""lint""#)],
        &[("status-binding", "/status/job")],
    ),
    (
        "environment-absent",
        &[Remove("/environment")],
        &[("status-binding", "/status/environment")],
    ),
    (
        "result-null",
        &[Set("/result", "null")],
        &[("status-binding", "/status/result")],
    ),
    (
        "dependents-absent",
        &[Remove("/dependents")],
        &[("status-binding", "/status/dependents")],
    ),
    (
        "dependents-null",
        &[Set("/dependents", "null")],
        &[("status-binding", "/status/dependents")],
    ),
    (
        "dependents-wrong-type",
        &[Set("/dependents", r#""beta""#)],
        &[("status-binding", "/status/dependents")],
    ),
    (
        "dependents-mixed",
        &[Set("/dependents", r#"["beta",7]"#)],
        &[("status-binding", "/status/dependents")],
    ),
    (
        "dependents-other",
        &[Set("/dependents", r#"["gamma"]"#)],
        &[("status-binding", "/status/dependents")],
    ),
];

const COMMAND_COMPLETION_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    (
        "run-other",
        &[Set("/run", r#""501""#)],
        &[("completion-cell-unknown", "/completion/run")],
    ),
    (
        "attempt-other",
        &[Set("/attempt", "2")],
        &[("completion-cell-unknown", "/completion/attempt")],
    ),
    (
        "complete-false",
        &[Set("/complete", "false")],
        &[("completion-plan-unreadable", "/completion/complete")],
    ),
    (
        "head-other",
        &[Set("/head", r#""cccccccccccccccccccccccccccccccccccccccc""#)],
        &[("completion-cell-unknown", "/completion/head")],
    ),
];

fn artifact(reference: &str, content: &[u8]) -> ArtifactRef {
    ArtifactRef {
        reference: reference.to_owned(),
        sha256: BlobRef::of(content).sha256,
        bytes: content.len() as u64,
    }
}

#[test]
fn robustness_command_artifact_bindings() {
    let record = CellRecord::load(include_bytes!(
        "../../../tests/fixtures/robustness/command-record.json"
    ))
    .expect("control command record");
    let status = include_bytes!("../../../tests/fixtures/robustness/command-status.json");
    let completion = include_bytes!("../../../tests/fixtures/robustness/command-completion.json");
    let observation = record.command_groups()[0].observations()[0].clone();
    assert_eq!(
        contracts::command_artifact_problems(&observation, status, Some(completion)),
        Vec::new()
    );

    run(&json(status), STATUS_CELLS, plain, |document| {
        let text = canonical::canonical(document);
        let mut body = observation.body().clone();
        body.status = artifact("status.json", text.as_bytes());
        let cited = CommandObservation::new(body).expect("valid body");
        contracts::command_artifact_problems(&cited, text.as_bytes(), Some(completion))
    });
    run(&json(completion), COMMAND_COMPLETION_CELLS, plain, |document| {
        let text = canonical::canonical(document);
        let mut body = observation.body().clone();
        body.completion = Some(artifact("completion.json", text.as_bytes()));
        let cited = CommandObservation::new(body).expect("valid body");
        contracts::command_artifact_problems(&cited, status, Some(text.as_bytes()))
    });

    // A check cell that planned no dependents still needs a status that
    // lists none: a missing, null, or malformed list is not an empty one.
    let mut body = observation.body().clone();
    body.invocation.dependents.clear();
    let planned_none = |status: &str| {
        let mut body = body.clone();
        body.status = artifact("status.json", status.as_bytes());
        let cited = CommandObservation::new(body).expect("valid body");
        located(&contracts::command_artifact_problems(
            &cited,
            status.as_bytes(),
            Some(completion),
        ))
    };
    let status = |dependents: &str| {
        format!(
            r#"{{"dependents":{dependents},"environment":"ubuntu-latest","job":"check","package":"alpha","result":"success"}}"#
        )
    };
    assert_eq!(planned_none(&status("[]")), Vec::new());
    for dependents in ["null", r#""beta""#, "[7]", "{}"] {
        assert_eq!(
            planned_none(&status(dependents)),
            expected(&[("status-binding", "/status/dependents")]),
            "dependents {dependents}"
        );
    }
}

// --- References a record cannot attach ----------------------------------

/// A record of `collection`'s only observation under identity inputs, with
/// one available attachment per reference the observation spells as text.
fn rig_record(collection: &Json) -> Result<CellRecord, DocumentError> {
    let bytes = canonical::canonical(collection).into_bytes();
    let parsed = contracts::parse_collection(&bytes, contracts::COLLECTION_SIZE_LIMIT)
        .map_err(DocumentError::Invalid)?;
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let group = CollectionGroup::from_original(&bytes, &ids)?;
    let observation = &group.observations()[0];
    let available = |digest: &str, bytes: u64| {
        Availability::Available(BlobRef {
            key: contracts::blob_key(digest),
            sha256: digest.to_owned(),
            bytes,
        })
    };
    let mut attachments = Vec::new();
    for report in observation.reports() {
        if report.path.is_empty() {
            continue;
        }
        attachments.push(Attachment {
            observation_id: observation.id().to_owned(),
            reference_kind: ReferenceKind::Report,
            original_reference: report.path.clone(),
            original_digest: report.sha256.clone(),
            // A count past `u64` names no real blob; offering a zero-length
            // one shows the record itself refuses the reference.
            availability: available(&report.sha256, report.bytes.unwrap_or(0)),
        });
    }
    let proof = observation.proof().cloned().unwrap_or_default();
    for (name, kind) in [
        ("expected_listing_digest", ReferenceKind::ExpectedListing),
        ("completion_record_digest", ReferenceKind::CompletionRecord),
    ] {
        if let Some(digest) = proof.get(name).and_then(Json::as_str) {
            attachments.push(Attachment {
                observation_id: observation.id().to_owned(),
                reference_kind: kind,
                original_reference: format!("proof/{name}.json"),
                original_digest: digest.to_owned(),
                availability: available(digest, 2048),
            });
        }
    }
    let header = CellRecordHeader {
        repository_id: 1_131_837_348,
        scope: "main".to_owned(),
        cell: CellKey {
            package: "claudine".to_owned(),
            environment: "macos-latest".to_owned(),
            gate: "L1".to_owned(),
        },
        inputs: "deadbeefcafe".to_owned(),
    };
    CellRecord::new(header, vec![group], Vec::new(), attachments)
}

fn record_codes(result: Result<CellRecord, DocumentError>) -> Vec<(String, String)> {
    match result {
        Ok(_) => Vec::new(),
        Err(error) => located(error.problems()),
    }
}

#[test]
fn robustness_record_refuses_references_it_cannot_attach() {
    let control = json(include_bytes!("../../../tests/fixtures/parity/v-control-rig.json"));
    assert_eq!(record_codes(rig_record(&control)), Vec::new(), "control");
    let proven = rig_record(&control).expect("control");
    let id = proven.groups()[0].observations()[0].id().to_owned();
    assert_eq!(proven.proof_blobs(&id).map(|blobs| blobs.len()), Some(3));

    // The frozen validator accepts each edit; a record must not.
    let cells: &[Cell] = &[
        (
            "report-path-lone-surrogate",
            &[
                Set("/observations/0/reports/0/path", r#""\ud800.xml""#),
                Set("/observations/0/cell/report", r#""\ud800.xml""#),
            ],
            &[("invalid-field", "/groups/0/observations/0/reports/0/path")],
        ),
        (
            "completion-digest-lone-surrogate",
            &[Set(
                "/observations/0/proof/completion_record_digest",
                r#""\udc00""#,
            )],
            &[(
                "invalid-field",
                "/groups/0/observations/0/proof/completion_record_digest",
            )],
        ),
        (
            "report-bytes-beyond-u64",
            &[Set("/observations/0/reports/0/bytes", "18446744073709551616")],
            &[("integrity", "/attachments/0/blob")],
        ),
        (
            "test-filter-lone-surrogate-under-identity-inputs",
            &[Set("/observations/0/cell/test_filter", r#""\ud800""#)],
            &[("invalid-field", "/groups/0/observations/0/cell")],
        ),
    ];
    let mut failures = Vec::new();
    for (name, edits, want) in cells {
        let collection = rehash(&edited(&control, edits));
        assert_eq!(
            contracts::validate_collection(&collection),
            Vec::new(),
            "{name}: the frozen validator accepts it"
        );
        let found = record_codes(rig_record(&collection));
        if found != expected(want) {
            failures.push(format!("{name}: {found:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// --- Loader wiring of embedded documents --------------------------------

/// The gate-input policy (`scripts/ci/gate-input-policy.json`, embedded)
/// loads through the strict loader: the shipped bytes are the control row,
/// and each cell edits them once. Every list member shares one validator,
/// so `global_paths_all_gates` walks its shapes and each other member gets
/// one invalid shape.
#[test]
fn robustness_gate_input_policy_fields() {
    use evidence_client::git_inputs::{GateInputPolicy, POLICY_JSON};
    let control = GateInputPolicy::from_bytes(POLICY_JSON.as_bytes()).expect("the shipped policy loads");
    assert_eq!(&control, evidence_client::git_inputs::policy());
    let shipped: serde_json::Value = serde_json::from_str(POLICY_JSON).expect("JSON");
    let edited = |edit: &dyn Fn(&mut serde_json::Value)| {
        let mut document = shipped.clone();
        edit(&mut document);
        GateInputPolicy::from_bytes(serde_json::to_string(&document).expect("JSON").as_bytes())
    };
    /// A cell: its name, its one edit, and the refused pointer (`None` loads).
    type PolicyCell<'a> = (&'a str, &'a dyn Fn(&mut serde_json::Value), Option<&'a str>);
    let cells: &[PolicyCell] = &[
        ("list absent", &|d| { d.as_object_mut().unwrap().remove("global_paths_all_gates"); }, Some("/global_paths_all_gates")),
        ("list null", &|d| d["global_paths_all_gates"] = serde_json::Value::Null, Some("/global_paths_all_gates")),
        ("list wrong type", &|d| d["global_paths_all_gates"] = "Cargo.toml".into(), Some("/global_paths_all_gates")),
        ("one element wrong", &|d| d["global_paths_all_gates"] = serde_json::json!(["Cargo.toml", 7]), Some("/global_paths_all_gates/1")),
        ("every element wrong", &|d| d["global_paths_all_gates"] = serde_json::json!([7]), Some("/global_paths_all_gates/0")),
        ("list empty is a valid policy", &|d| d["global_paths_all_gates"] = serde_json::json!([]), None),
        ("prefixes wired", &|d| d["global_prefixes_all_gates"] = serde_json::Value::Null, Some("/global_prefixes_all_gates")),
        ("recipes wired", &|d| d["ci_recipes_all_gates"] = serde_json::json!([1]), Some("/ci_recipes_all_gates/0")),
        ("orchestration paths wired", &|d| d["orchestration_paths"] = 1.into(), Some("/orchestration_paths")),
        ("orchestration prefixes wired", &|d| d["orchestration_prefixes"] = serde_json::json!({}), Some("/orchestration_prefixes")),
        ("by-gate table null", &|d| d["global_paths_by_gate"] = serde_json::Value::Null, Some("/global_paths_by_gate")),
        ("by-gate list wrong", &|d| d["ci_recipes_by_gate"]["test"] = serde_json::json!([null]), Some("/ci_recipes_by_gate/test/0")),
        ("lockfile null", &|d| d["lockfile_path"] = serde_json::Value::Null, Some("/lockfile_path")),
        ("lockfile absent", &|d| { d.as_object_mut().unwrap().remove("lockfile_path"); }, Some("/lockfile_path")),
        ("version absent", &|d| { d.as_object_mut().unwrap().remove("schema_version"); }, Some("/schema_version")),
        ("version as text", &|d| d["schema_version"] = "2".into(), Some("/schema_version")),
        ("version 1", &|d| d["schema_version"] = 1.into(), Some("/schema_version")),
        ("version 3", &|d| d["schema_version"] = 3.into(), Some("/schema_version")),
        ("version as a float", &|d| d["schema_version"] = 2.0.into(), Some("/schema_version")),
        ("algorithm absent", &|d| { d.as_object_mut().unwrap().remove("identity_algorithm"); }, Some("/identity_algorithm")),
        ("algorithm null", &|d| d["identity_algorithm"] = serde_json::Value::Null, Some("/identity_algorithm")),
        ("algorithm as text", &|d| d["identity_algorithm"] = "2".into(), Some("/identity_algorithm")),
        ("algorithm 1", &|d| d["identity_algorithm"] = 1.into(), Some("/identity_algorithm")),
        ("unknown member", &|d| d["global_paths"] = serde_json::json!([]), Some("/global_paths")),
    ];
    let mut failures = Vec::new();
    for (name, edit, pointer) in cells {
        match (edited(*edit), pointer) {
            (Ok(_), None) => {}
            (Err(problem), Some(pointer)) if problem.pointer == *pointer => {}
            (outcome, _) => failures.push(format!("{name}: {outcome:?}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    // Document shapes reach the same strict loader.
    let duplicate = POLICY_JSON.replacen("{", r#"{"lockfile_path":"Other.lock","#, 1);
    assert_eq!(GateInputPolicy::from_bytes(duplicate.as_bytes()).unwrap_err().code, "duplicate-key");
    let trailing = format!("{POLICY_JSON}{{}}");
    assert_eq!(GateInputPolicy::from_bytes(trailing.as_bytes()).unwrap_err().code, "trailing-content");
}

// --- Retention documents -------------------------------------------------

const REF: &str = r#"{"bytes":329,"entries":2,"sha256":"9985219a5c076421e7f25ac2e5f188afbf20b16996aab0463768f235d28d1796"}"#;

const PAGE_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("entries-null", &[Set("/entries", "null")], &[("null-field", "/entries")]),
    ("entries-absent", &[Remove("/entries")], &[("missing-field", "/entries")]),
    ("entries-wrong-type", &[Set("/entries", r#""rb/main""#)], &[("invalid-field", "/entries")]),
    // A list with no entries has no pages, so an empty page is invalid.
    ("entries-empty", &[Set("/entries", "[]")], &[("invalid-field", "/entries")]),
    ("entries-mixed", &[Set("/entries/1", "7")], &[("invalid-field", "/entries/1")]),
    (
        "entries-all-invalid",
        &[Set("/entries/0", "7"), Set("/entries/1", r#""rb/main""#)],
        &[("invalid-field", "/entries/0"), ("invalid-field", "/entries/1")],
    ),
    (
        "entries-unsorted",
        &[Set("/entries/0/key", r#""rb/zz""#)],
        &[("invalid-field", "/entries")],
    ),
    (
        "entries-duplicate",
        &[Set("/entries/0/key", r#""rb/revisions/main/alpha/macos-latest/L1/tree-cccccccccccccccccccccccccccccccccccccccc/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.json""#)],
        &[("invalid-field", "/entries")],
    ),
    ("key-absent", &[Remove("/entries/0/key")], &[("missing-field", "/entries/0/key")]),
    ("key-empty", &[Set("/entries/0/key", r#""""#)], &[("invalid-field", "/entries/0/key")]),
    // An absent ETag records an absent object; a null one is not that.
    ("etag-absent", &[Remove("/entries/1/etag")], &[]),
    ("etag-null", &[Set("/entries/1/etag", "null")], &[("null-field", "/entries/1/etag")]),
    ("etag-empty", &[Set("/entries/1/etag", r#""""#)], &[("invalid-field", "/entries/1/etag")]),
    ("etag-number", &[Set("/entries/1/etag", "4")], &[("invalid-field", "/entries/1/etag")]),
    ("entry-unknown-field", &[Set("/entries/0/size", "4")], &[("unknown-field", "/entries/0/size")]),
    ("version-other", &[Set("/schema_version", "2")], &[("incompatible", "/schema_version")]),
];

const SWEEP_POINTER_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("sweep-not-a-digest", &[Set("/sweep", r#""latest""#)], &[("invalid-field", "/sweep")]),
    ("sweep-null", &[Set("/sweep", "null")], &[("null-field", "/sweep")]),
    ("bytes-zero", &[Set("/bytes", "0")], &[("invalid-field", "/bytes")]),
    ("bytes-over-bound", &[Set("/bytes", "1048577")], &[("invalid-field", "/bytes")]),
    ("time-absent", &[Remove("/time")], &[("missing-field", "/time")]),
    ("time-negative", &[Set("/time", "-1")], &[("invalid-field", "/time")]),
    ("time-float", &[Set("/time", "1794787200.5")], &[("invalid-field", "/time")]),
    ("time-string", &[Set("/time", r#""2026-11-16""#)], &[("invalid-field", "/time")]),
    ("unknown-field", &[Set("/etag", r#""\"m1\"""#)], &[("unknown-field", "/etag")]),
];

const SWEEP_MANIFEST_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("repository-id-zero", &[Set("/repository_id", "0")], &[("invalid-field", "/repository_id")]),
    // The first sweep compares against nothing.
    ("previous-absent", &[Remove("/previous")], &[]),
    ("previous-null", &[Set("/previous", "null")], &[("null-field", "/previous")]),
    ("previous-short", &[Set("/previous", r#""dddd""#)], &[("invalid-field", "/previous")]),
    ("certificate-absent", &[Remove("/certificate")], &[("missing-field", "/certificate")]),
    ("time-null", &[Set("/time", "null")], &[("null-field", "/time")]),
    // Page references: the shared validator's walk.
    ("unindexed-absent", &[Remove("/unindexed")], &[("missing-field", "/unindexed")]),
    ("unindexed-null", &[Set("/unindexed", "null")], &[("null-field", "/unindexed")]),
    ("unindexed-wrong-type", &[Set("/unindexed", "{}")], &[("invalid-field", "/unindexed")]),
    ("unindexed-empty", &[Set("/unindexed", "[]")], &[]),
    ("unindexed-mixed", &[Set("/unindexed/1", "7")], &[("invalid-field", "/unindexed/1")]),
    (
        "unindexed-all-invalid",
        &[Set("/unindexed/0", "7"), Set("/unindexed/1", "null")],
        &[("invalid-field", "/unindexed/0"), ("invalid-field", "/unindexed/1")],
    ),
    ("page-sha256-uppercase", &[Set("/unindexed/0/sha256", r#""9985219A5C076421E7F25AC2E5F188AFBF20B16996AAB0463768F235D28D1796""#)], &[("invalid-field", "/unindexed/0/sha256")]),
    ("page-bytes-zero", &[Set("/unindexed/0/bytes", "0")], &[("invalid-field", "/unindexed/0/bytes")]),
    ("page-bytes-over-bound", &[Set("/unindexed/0/bytes", "1048577")], &[("invalid-field", "/unindexed/0/bytes")]),
    ("page-entries-zero", &[Set("/unindexed/0/entries", "0")], &[("invalid-field", "/unindexed/0/entries")]),
    ("page-entries-absent", &[Remove("/unindexed/0/entries")], &[("missing-field", "/unindexed/0/entries")]),
    ("page-unknown-field", &[Set("/unindexed/0/key", r#""rb/x""#)], &[("unknown-field", "/unindexed/0/key")]),
    // One wiring cell for the other page list.
    ("unreferenced-null", &[Set("/unreferenced", "null")], &[("null-field", "/unreferenced")]),
];

const CERTIFICATE_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("repository-id-string", &[Set("/repository_id", r#""1131837348""#)], &[("invalid-field", "/repository_id")]),
    ("request-null", &[Set("/request", "null")], &[("null-field", "/request")]),
    ("request-kind-unknown", &[Set("/request/kind", r#""purge""#)], &[("invalid-field", "/request/kind")]),
    (
        "request-pull-request",
        &[Set("/request", r#"{"kind":"pull_request_closed","merged":false,"number":7}"#)],
        &[],
    ),
    (
        "request-pull-request-without-merged",
        &[Set("/request", r#"{"kind":"pull_request_closed","number":7}"#)],
        &[("invalid-field", "/request/kind")],
    ),
    (
        "request-merged-string",
        &[Set("/request", r#"{"kind":"pull_request_closed","merged":"false","number":7}"#)],
        &[("invalid-field", "/request/merged")],
    ),
    (
        "request-number-zero",
        &[Set("/request", r#"{"kind":"pull_request_closed","merged":true,"number":0}"#)],
        &[("invalid-field", "/request/number")],
    ),
    ("request-sweep-with-number", &[Set("/request/number", "7")], &[("invalid-field", "/request/kind")]),
    ("request-unknown-field", &[Set("/request/scope", r#""main""#)], &[("unknown-field", "/request/scope")]),
    ("rounds-zero", &[Set("/rounds", "0")], &[("invalid-field", "/rounds")]),
    ("complete-string", &[Set("/complete", r#""true""#)], &[("invalid-field", "/complete")]),
    ("complete-null", &[Set("/complete", "null")], &[("null-field", "/complete")]),
    ("complete-number", &[Set("/complete", "1")], &[("invalid-field", "/complete")]),
    (
        "incomplete-without-a-reason",
        &[Set("/complete", "false")],
        &[("invalid-field", "/cancelled")],
    ),
    (
        "incomplete-with-a-reason",
        &[Set("/complete", "false"), Set("/cancelled", r#"["a listing failed"]"#)],
        &[],
    ),
    ("cancelled-null", &[Set("/cancelled", "null")], &[("null-field", "/cancelled")]),
    ("cancelled-unsorted", &[Set("/cancelled", r#"["b","a"]"#)], &[("invalid-field", "/cancelled")]),
    ("cancelled-mixed", &[Set("/cancelled", r#"["a",""]"#)], &[("invalid-field", "/cancelled/1")]),
    (
        "cancelled-yet-deleted",
        &[Set("/cancelled", r#"["too soon"]"#), Set("/deleted/0", REF)],
        &[("invalid-field", "/deleted")],
    ),
    ("consulted-page-repeated", &[Set("/consulted/1", REF)], &[("invalid-field", "/consulted/1")]),
    // One wiring cell per other page list.
    ("consulted-absent", &[Remove("/consulted")], &[("missing-field", "/consulted")]),
    ("preserved-null", &[Set("/preserved", "null")], &[("null-field", "/preserved")]),
    ("compacted-wrong-type", &[Set("/compacted", r#""none""#)], &[("invalid-field", "/compacted")]),
    ("sealed-mixed", &[Set("/sealed/0", "7")], &[("invalid-field", "/sealed/0")]),
    ("deleted-absent", &[Remove("/deleted")], &[("missing-field", "/deleted")]),
    ("time-negative", &[Set("/time", "-5")], &[("invalid-field", "/time")]),
];

#[test]
fn robustness_retention_document_fields() {
    let page = include_bytes!("../../../tests/fixtures/robustness/inventory-page.json");
    let manifest = include_bytes!("../../../tests/fixtures/robustness/sweep-manifest.json");
    let pointer = include_bytes!("../../../tests/fixtures/robustness/sweep-pointer.json");
    let certificate = include_bytes!("../../../tests/fixtures/robustness/retention-certificate.json");
    let canonical_of = |bytes: &[u8], text: String| assert_eq!(text.as_bytes(), bytes);
    canonical_of(page, InventoryPage::load(page).expect("control").to_canonical().expect("canonical"));
    canonical_of(manifest, SweepManifest::load(manifest).expect("control").to_canonical().expect("canonical"));
    canonical_of(pointer, SweepPointer::load(pointer).expect("control").to_canonical().expect("canonical"));
    canonical_of(certificate, StoredCertificate::load(certificate).expect("control").to_canonical().expect("canonical"));
    // The controls name each other by their real digests and lengths.
    let loaded = SweepPointer::load(pointer).expect("control").verify(manifest).expect("the pointer names the manifest");
    assert_eq!(loaded.certificate, biscuit_hash::sha256_hash_bytes(certificate));
    loaded.unindexed[0].verify(page).expect("the manifest names the page");
    let other = format!("{}{{}}", std::str::from_utf8(manifest).expect("text"));
    assert!(SweepPointer::load(pointer).expect("control").verify(other.as_bytes()).is_err());
    let recount = PageRef { entries: 3, ..loaded.unindexed[0].clone() };
    assert_eq!(recount.verify(page).expect_err("count").problems()[0].code, "integrity");

    run(&json(page), PAGE_CELLS, plain, document_problems::<InventoryPage>);
    run(&json(pointer), SWEEP_POINTER_CELLS, plain, document_problems::<SweepPointer>);
    // The page lists are edited at index 1 too, so give the control a second page.
    let two_pages = edited(&json(manifest), &[Set("/unindexed/1", REF), Set("/unindexed/1/sha256", r#""dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd""#)]);
    run(&two_pages, SWEEP_MANIFEST_CELLS, plain, document_problems::<SweepManifest>);
    let with_lists = edited(
        &json(certificate),
        &[
            Set("/consulted/1", r#"{"bytes":10,"entries":1,"sha256":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"}"#),
            Set("/sealed/0", REF),
        ],
    );
    run(&with_lists, CERTIFICATE_CELLS, plain, document_problems::<StoredCertificate>);

    // The strict loader is shared: a duplicate key and trailing content are
    // refused before any field is read.
    let text = std::str::from_utf8(manifest).expect("text");
    let duplicate = text.replacen('{', r#"{"time":1,"#, 1);
    let trailing = format!("{text} {{}}");
    for (name, bytes, code) in [("duplicate", duplicate, "duplicate-key"), ("trailing", trailing, "trailing-content")] {
        let Err(DocumentError::Invalid(problems)) = SweepManifest::load(bytes.as_bytes()) else {
            panic!("{name} is refused");
        };
        assert_eq!(problems[0].code, code, "{name}: {problems:?}");
    }
}

// --- Operational state: pending bundles and host configuration ----------

const PENDING_BUNDLE_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("segment-null", &[Set("/segment", "null")], &[("null-field", "/segment")]),
    ("repository-id-zero", &[Set("/repository_id", "0")], &[("invalid-field", "/repository_id")]),
    ("scope-pr-leading-zero", &[Set("/scope", r#""prs/07""#)], &[("invalid-field", "/scope")]),
    ("scope-branch-name", &[Set("/scope", r#""branches/feature""#)], &[("invalid-field", "/scope")]),
    (
        "scope-branch-digest",
        &[Set("/scope", r#""branches/abababababababababababababababababababababababababababababababab""#)],
        &[],
    ),
    ("scope-pr", &[Set("/scope", r#""prs/152""#)], &[]),
    ("source-ref-short", &[Set("/source/ref", r#""main""#)], &[("invalid-field", "/source/ref")]),
    ("source-head-short", &[Set("/source/head", r#""1111""#)], &[("invalid-field", "/source/head")]),
    ("source-unknown-field", &[Set("/source/branch", r#""main""#)], &[("unknown-field", "/source/branch")]),
    ("collection-absent", &[Remove("/collection")], &[("missing-field", "/collection")]),
    (
        "collection-not-a-member",
        &[Set("/collection/bytes", "2049")],
        &[("missing-field", "/collection")],
    ),
    (
        "member-over-limit",
        &[Set("/members/3/bytes", "999999999999")],
        &[("document-too-large", "/members/3/bytes")],
    ),
    ("member-sha-uppercase", &[Set("/members/0/sha256", r#""AA""#)], &[("invalid-field", "/members/0/sha256")]),
    (
        "members-unsorted",
        &[
            Set("/members/0", r#"{"bytes":900,"sha256":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"}"#),
            Set("/members/3", r#"{"bytes":2048,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#),
        ],
        &[("invalid-field", "/members")],
    ),
    (
        "members-duplicate",
        &[Set("/members/4", r#"{"bytes":900,"sha256":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"}"#)],
        &[("invalid-field", "/members")],
    ),
    ("targets-empty", &[Set("/targets", "[]")], &[]),
    (
        "targets-unsorted",
        &[Set("/targets/0/cell/package", r#""gamma""#)],
        &[("invalid-field", "/targets")],
    ),
    (
        "target-environment-unknown",
        &[Set("/targets/0/cell/environment", r#""freebsd""#)],
        &[("invalid-field", "/targets/0/cell/environment")],
    ),
    (
        "target-gate-unknown",
        &[Set("/targets/1/cell/gate", r#""L9""#)],
        &[("invalid-field", "/targets/1/cell/gate")],
    ),
    ("target-inputs-latest", &[Set("/targets/0/inputs", r#""latest""#)], &[("invalid-field", "/targets/0/inputs")]),
    (
        "target-record-not-a-member",
        &[Set("/targets/1/record/bytes", "1601")],
        &[("missing-field", "/targets/1/record")],
    ),
    ("target-record-absent", &[Remove("/targets/0/record")], &[("missing-field", "/targets/0/record")]),
    ("unknown-field", &[Set("/bundle", r#""x""#)], &[("unknown-field", "/bundle")]),
];

const ACKNOWLEDGMENT_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("acknowledged-empty", &[Set("/acknowledged", "[]")], &[]),
    ("bundle-not-a-digest", &[Set("/bundle", r#""bundle-1""#)], &[("invalid-field", "/bundle")]),
    ("index-null", &[Set("/acknowledged/0/index", "null")], &[("null-field", "/acknowledged/0/index")]),
    ("etag-absent", &[Remove("/acknowledged/0/etag")], &[("missing-field", "/acknowledged/0/etag")]),
    (
        "acknowledged-duplicate",
        &[Set(
            "/acknowledged/1",
            r#"{"etag":"\"etag-2\"","index":"rb/main/alpha/ubuntu-latest/L1/tree-2222222222222222222222222222222222222222/index.json","revision":"rb/x"}"#,
        )],
        &[("invalid-field", "/acknowledged")],
    ),
];

/// Every configuration problem is located by pointer alone; that no
/// message repeats a value is `pending::an_invalid_host_file_never_quotes_its_secrets`.
const HOST_CONFIG_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("access-read-only", &[Set("/access", r#""read-only""#)], &[]),
    ("access-unknown", &[Set("/access", r#""admin""#)], &[("invalid-field", "/access")]),
    ("endpoint-http", &[Set("/endpoint", r#""http://account.r2.cloudflarestorage.com""#)], &[("invalid-field", "/endpoint")]),
    ("endpoint-path", &[Set("/endpoint", r#""https://account.r2.cloudflarestorage.com/bucket""#)], &[("invalid-field", "/endpoint")]),
    ("endpoint-port", &[Set("/endpoint", r#""https://localhost:9000""#)], &[]),
    ("bucket-uppercase", &[Set("/bucket", r#""Evidence""#)], &[("invalid-field", "/bucket")]),
    ("bucket-edge-hyphen", &[Set("/bucket", r#""-evidence""#)], &[("invalid-field", "/bucket")]),
    ("bucket-short", &[Set("/bucket", r#""ab""#)], &[("invalid-field", "/bucket")]),
    ("access-key-id-number", &[Set("/access_key_id", "7")], &[("invalid-field", "/access_key_id")]),
    ("secret-empty", &[Set("/secret_access_key", r#""""#)], &[("invalid-field", "/secret_access_key")]),
    ("secret-space", &[Set("/secret_access_key", r#""two words""#)], &[("invalid-field", "/secret_access_key")]),
    ("secret-absent", &[Remove("/secret_access_key")], &[("missing-field", "/secret_access_key")]),
    ("credential-file-field", &[Set("/credential_file", r#""~/.aws""#)], &[("unknown-field", "/credential_file")]),
];

#[test]
fn robustness_pending_state_and_host_config_fields() {
    use evidence_client::config::HostConfig;
    use evidence_client::pending::{Acknowledgments, PendingManifest};

    let manifest = include_bytes!("../../../tests/fixtures/robustness/pending-bundle.json");
    let acknowledgments = include_bytes!("../../../tests/fixtures/robustness/pending-acknowledgments.json");
    let config = include_bytes!("../../../tests/fixtures/robustness/evidence-client-config.json");
    let canonical_of = |bytes: &[u8], text: String| assert_eq!(text.as_bytes(), bytes);
    canonical_of(manifest, PendingManifest::load(manifest).expect("control").to_canonical().expect("canonical"));
    canonical_of(
        acknowledgments,
        Acknowledgments::load(acknowledgments).expect("control").to_canonical().expect("canonical"),
    );
    canonical_of(config, HostConfig::load(config).expect("control").to_canonical().expect("canonical"));

    run(&json(manifest), PENDING_BUNDLE_CELLS, plain, document_problems::<PendingManifest>);
    run(&json(acknowledgments), ACKNOWLEDGMENT_CELLS, plain, document_problems::<Acknowledgments>);
    run(&json(config), HOST_CONFIG_CELLS, plain, document_problems::<HostConfig>);

    // The strict loader is shared: a duplicate key and trailing content are
    // refused before any field is read.
    let text = std::str::from_utf8(config).expect("text");
    let duplicate = text.replacen('{', r#"{"bucket":"other","#, 1);
    let trailing = format!("{text}{{}}");
    for (name, bytes, code) in [("duplicate", duplicate, "duplicate-key"), ("trailing", trailing, "trailing-content")] {
        let Err(DocumentError::Invalid(problems)) = HostConfig::load(bytes.as_bytes()) else {
            panic!("{name} is refused");
        };
        assert_eq!(problems[0].code, code, "{name}: {problems:?}");
    }
}

// --- Promotion boundaries ------------------------------------------------

const PROMOTION_BOUNDARY_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("repository-id-zero", &[Set("/repository_id", "0")], &[("invalid-field", "/repository_id")]),
    ("head-short", &[Set("/head", r#""abc""#)], &[("invalid-field", "/head")]),
    // The first boundary has no previous one.
    ("previous-absent", &[Remove("/previous")], &[]),
    ("previous-null", &[Set("/previous", "null")], &[("null-field", "/previous")]),
    ("previous-is-head", &[Set("/previous", r#""2222222222222222222222222222222222222222""#)], &[("invalid-field", "/previous")]),
    ("plan-uppercase", &[Set("/plan_sha256", r#""EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE""#)], &[("invalid-field", "/plan_sha256")]),
    ("plan-absent", &[Remove("/plan_sha256")], &[("missing-field", "/plan_sha256")]),
    // Merged pull requests: the shared list walk.
    ("pulls-absent", &[Remove("/pull_requests")], &[("missing-field", "/pull_requests")]),
    ("pulls-null", &[Set("/pull_requests", "null")], &[("null-field", "/pull_requests")]),
    ("pulls-wrong-type", &[Set("/pull_requests", "{}")], &[("invalid-field", "/pull_requests")]),
    // A direct push covers no pull request and so reads no source.
    ("pulls-empty", &[Set("/pull_requests", "[]"), Set("/sources", "[]")], &[]),
    ("pulls-mixed", &[Set("/pull_requests/1", "7")], &[("invalid-field", "/pull_requests/1")]),
    (
        "pulls-all-invalid",
        &[Set("/pull_requests/0", "7"), Set("/pull_requests/1", r#""one""#)],
        &[("invalid-field", "/pull_requests/0"), ("invalid-field", "/pull_requests/1")],
    ),
    ("pulls-duplicate", &[Set("/pull_requests/1/number", "1")], &[("invalid-field", "/pull_requests")]),
    ("pull-number-zero", &[Set("/pull_requests/0/number", "0")], &[("invalid-field", "/pull_requests/0/number")]),
    ("pull-head-ref-empty", &[Set("/pull_requests/0/head_ref", r#""""#)], &[("invalid-field", "/pull_requests/0/head_ref")]),
    ("pull-merge-commit-absent", &[Remove("/pull_requests/0/merge_commit")], &[("missing-field", "/pull_requests/0/merge_commit")]),
    ("pull-merge-commit-null", &[Set("/pull_requests/0/merge_commit", "null")], &[("null-field", "/pull_requests/0/merge_commit")]),
    ("pull-unknown-field", &[Set("/pull_requests/0/merged_at", "1")], &[("unknown-field", "/pull_requests/0/merged_at")]),
    // Cells.
    ("cells-null", &[Set("/cells", "null")], &[("null-field", "/cells")]),
    ("cells-empty", &[Set("/cells", "[]")], &[]),
    ("cell-outcome-unknown", &[Set("/cells/0/outcome", r#""skipped""#)], &[("invalid-field", "/cells/0/outcome")]),
    ("cell-environment-unknown", &[Set("/cells/0/environment", r#""freebsd""#)], &[("invalid-field", "/cells/0/environment")]),
    ("cells-unsorted", &[Set("/cells/0/package", r#""zeta""#)], &[("invalid-field", "/cells")]),
    // Sources.
    ("sources-null", &[Set("/sources", "null")], &[("null-field", "/sources")]),
    ("sources-empty", &[Set("/sources", "[]")], &[]),
    ("sources-mixed", &[Set("/sources/1", "7")], &[("invalid-field", "/sources/1")]),
    ("source-uncovered-pull", &[Set("/sources/0/pull_request", "9")], &[("invalid-field", "/sources/0/pull_request")]),
    ("source-fork-pull", &[Set("/sources/0/pull_request", "2")], &[("invalid-field", "/sources/0/pull_request")]),
    ("source-other-scope", &[Set("/sources/0/scope", r#""prs/2""#)], &[("invalid-field", "/sources/0/scope")]),
    ("source-inputs-not-a-descriptor", &[Set("/sources/0/inputs", r#""latest""#)], &[("invalid-field", "/sources/0/inputs")]),
    ("source-revision-not-content-named", &[Set("/sources/0/revision", r#""revisions/prs/1/x.json""#)], &[("integrity", "/sources/0/revision")]),
    ("source-etag-empty", &[Set("/sources/0/etag", r#""""#)], &[("invalid-field", "/sources/0/etag")]),
    ("source-etag-absent", &[Remove("/sources/0/etag")], &[("missing-field", "/sources/0/etag")]),
    ("contexts-empty", &[Set("/sources/0/contexts", "[]")], &[("invalid-field", "/sources/0/contexts")]),
    ("contexts-duplicate", &[Set("/sources/0/contexts/1", r#"{"collection_id":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd","environment":"macos-latest","head":"1111111111111111111111111111111111111111","outcome":"promoted","tree":"cccccccccccccccccccccccccccccccccccccccc"}"#)], &[("invalid-field", "/sources/0/contexts")]),
    (
        "context-two-origins",
        &[Set("/sources/0/contexts/0/run", r#"{"attempt":1,"run_id":"7","workflow":"ci"}"#)],
        &[("invalid-field", "/sources/0/contexts/0/collection_id")],
    ),
    ("context-no-origin", &[Remove("/sources/0/contexts/0/collection_id")], &[("invalid-field", "/sources/0/contexts/0/collection_id")]),
    ("context-run-attempt-zero", &[Set("/sources/0/contexts/1/run/attempt", "0")], &[("invalid-field", "/sources/0/contexts/1/run/attempt")]),
    ("context-outcome-unknown", &[Set("/sources/0/contexts/0/outcome", r#""passed""#)], &[("invalid-field", "/sources/0/contexts/0/outcome")]),
    ("context-outcome-null", &[Set("/sources/0/contexts/0/outcome", "null")], &[("null-field", "/sources/0/contexts/0/outcome")]),
    ("version-other", &[Set("/schema_version", "2")], &[("incompatible", "/schema_version")]),
    ("unknown-field", &[Set("/covered", "[1]")], &[("unknown-field", "/covered")]),
];

#[test]
fn robustness_promotion_boundary_fields() {
    use evidence_client::contracts::{
        CellOutcome, CommandRun, ContextOrigin, ContextOutcome, MergedPullRequest, PromotedCell,
        PromotionBoundary, PromotionSource, SourceContext,
    };

    let git = |digit: char| digit.to_string().repeat(40);
    let digest = "d".repeat(64);
    let cell = |package: &str| CellKey { package: package.into(), environment: "macos-latest".into(), gate: "L1".into() };
    let pull = |number: u64, head_repository_id: u64| MergedPullRequest {
        number,
        head_repository_id,
        head_ref: format!("refs/heads/feature-{number}"),
        head_sha: git('1'),
        merge_commit: git('2'),
    };
    let context = |origin: ContextOrigin, outcome: ContextOutcome| SourceContext {
        origin,
        environment: "macos-latest".into(),
        head: git('1'),
        tree: git('c'),
        outcome,
    };
    let source = |inputs: String| PromotionSource {
        pull_request: 1,
        scope: "prs/1".into(),
        cell: cell("alpha"),
        index: format!("prs/1/alpha/macos-latest/L1/{inputs}.json"),
        revision: format!("revisions/prs/1/alpha/macos-latest/L1/{inputs}/{digest}.json"),
        inputs,
        etag: "\"m1\"".into(),
        sha256: digest.clone(),
        contexts: vec![
            context(ContextOrigin::Collection(digest.clone()), ContextOutcome::Promoted),
            context(
                ContextOrigin::Command(CommandRun { workflow: "ci".into(), run_id: "7".into(), attempt: 1 }),
                ContextOutcome::InputsDiffer,
            ),
        ],
    };
    let boundary = PromotionBoundary {
        repository_id: 1_131_837_348,
        head: git('2'),
        previous: Some(git('0')),
        plan_sha256: "e".repeat(64),
        // #2 is a fork: covered, never read.
        pull_requests: vec![pull(1, 1_131_837_348), pull(2, 4242)],
        cells: vec![
            PromotedCell { cell: cell("alpha"), outcome: CellOutcome::Promoted },
            PromotedCell { cell: cell("beta"), outcome: CellOutcome::Missing },
        ],
        sources: vec![source("a".repeat(64)), source(format!("tree-{}", git('c')))],
    };
    let text = boundary.to_canonical().expect("the control is valid");
    assert_eq!(PromotionBoundary::load(text.as_bytes()).expect("control"), boundary);

    run(&json(text.as_bytes()), PROMOTION_BOUNDARY_CELLS, plain, document_problems::<PromotionBoundary>);

    // A source branch's scope is its digest of the head repository and ref.
    let branch = boundary.pull_requests[0].branch_scope();
    assert_eq!(branch, format!("branches/{}", evidence_client::keys::branch_digest(1_131_837_348, "feature-1")));
    let mut sourced = boundary.clone();
    sourced.sources[0].scope = branch;
    sourced.sources.sort_by(|left, right| (&left.cell, &left.inputs, &left.scope).cmp(&(&right.cell, &right.inputs, &right.scope)));
    assert!(sourced.to_canonical().is_ok(), "the branch scope is a source of #1");
}

// --- Anchor envelopes -----------------------------------------------------

/// A certified `wsl2-ubuntu` certification at commit `1…1`, built as a
/// nightly builds it, with `certified` as given.
fn anchor_certification(certified: bool) -> String {
    use evidence_client::anchors::{EnvironmentPolicy, RunFacts, certification_document};

    let contract = canonical::identity("alpha/L1");
    let plan = json(
        format!(
            r#"{{"cells":[{{"environment":"wsl2-ubuntu","execution":"execute","gate":"L1","package":"alpha","reusable":true,"state":"pending"}}],
            "coverage_anchors":[{{"anchor":null,"environment":"wsl2-ubuntu","inherited_cells":[],"mode":"full","policy_delta":[],
            "reason":"bootstrap-no-run","reopened_cells":[],"required_cells":[{{"contract":"{contract}","gate":"L1","package":"alpha"}}],
            "source":{{"head":null,"kind":"none","run_id":null}}}}]}}"#
        )
        .as_bytes(),
    );
    let run = RunFacts { run_id: 21, attempt: 1, head: "1".repeat(40), tree: "a".repeat(40) };
    let policy = EnvironmentPolicy::new("wsl2-ubuntu", &["schedule", "workflow_dispatch"]);
    let document = certification_document(&plan, "wsl2-ubuntu", &run, &[policy], (1, 1), certified).expect("certifiable");
    canonical::canonical(&document)
}

fn anchor_envelope(certification: String) -> contracts::AnchorEnvelope {
    contracts::AnchorEnvelope {
        environment: "wsl2-ubuntu".to_owned(),
        head: "1".repeat(40),
        certification_sha256: biscuit_hash::sha256_hash_bytes(certification.as_bytes()),
        certification,
        plan_sha256: "e".repeat(64),
        evidence: vec![contracts::CitedEvidence {
            package: "alpha".to_owned(),
            gate: "L1".to_owned(),
            identifier: "0".repeat(64),
        }],
    }
}

/// [`plain`], with `certification_sha256` recomputed unless the cell edits
/// it, so a certification edit tests the certification.
fn resealed(control: &Json, edits: &[Edit]) -> Json {
    let document = edited(control, edits);
    let touches_digest = edits.iter().any(|edit| match edit {
        Set(pointer, _) | Remove(pointer) => pointer.starts_with("/certification_sha256"),
    });
    let text = document.as_object().and_then(|object| object.get("certification")).and_then(Json::as_str);
    match text {
        Some(text) if !touches_digest => {
            let digest = biscuit_hash::sha256_hash_bytes(text.as_bytes());
            put(&document, &tokens("/certification_sha256"), Some(&Json::string(&digest)))
        }
        _ => document,
    }
}

const ANCHOR_ENVELOPE_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("version-other", &[Set("/schema_version", "2")], &[("incompatible", "/schema_version")]),
    ("environment-absent", &[Remove("/environment")], &[("missing-field", "/environment")]),
    ("environment-null", &[Set("/environment", "null")], &[("null-field", "/environment")]),
    ("environment-unknown", &[Set("/environment", r#""freebsd""#)], &[("invalid-field", "/environment")]),
    ("environment-not-certified", &[Set("/environment", r#""windows-latest""#)], &[("invalid-field", "/certification")]),
    ("head-short", &[Set("/head", r#""1111""#)], &[("invalid-field", "/head")]),
    ("head-not-certified", &[Set("/head", r#""2222222222222222222222222222222222222222""#)], &[("invalid-field", "/head")]),
    ("certification-absent", &[Remove("/certification")], &[("missing-field", "/certification")]),
    ("certification-null", &[Set("/certification", "null")], &[("null-field", "/certification")]),
    ("certification-number", &[Set("/certification", "7")], &[("invalid-field", "/certification")]),
    ("certification-empty", &[Set("/certification", r#""""#)], &[("invalid-field", "/certification")]),
    ("certification-not-json", &[Set("/certification", r#""{\"head\":""#)], &[("invalid-certification", "/certification")]),
    (
        "certification-other-version",
        &[Set("/certification", r#""{\"schema_version\":2}""#)],
        &[("invalid-certification", "/certification")],
    ),
    ("certification-sha256-uppercase", &[Set("/certification_sha256", r#""AA""#)], &[("invalid-field", "/certification_sha256")]),
    (
        "certification-sha256-other",
        &[Set("/certification_sha256", r#""0000000000000000000000000000000000000000000000000000000000000000""#)],
        &[("integrity", "/certification_sha256")],
    ),
    ("plan-absent", &[Remove("/plan_sha256")], &[("missing-field", "/plan_sha256")]),
    ("plan-short", &[Set("/plan_sha256", r#""eeee""#)], &[("invalid-field", "/plan_sha256")]),
    ("evidence-absent", &[Remove("/evidence")], &[("missing-field", "/evidence")]),
    ("evidence-null", &[Set("/evidence", "null")], &[("null-field", "/evidence")]),
    ("evidence-wrong-type", &[Set("/evidence", r#""alpha""#)], &[("invalid-field", "/evidence")]),
    ("evidence-empty", &[Set("/evidence", "[]")], &[]),
    (
        "evidence-mixed",
        &[Set("/evidence/1", r#"{"package":"alpha"}"#)],
        &[("missing-field", "/evidence/1/gate"), ("missing-field", "/evidence/1/identifier")],
    ),
    ("evidence-all-invalid", &[Set("/evidence", "[7]")], &[("invalid-field", "/evidence/0")]),
    (
        "evidence-duplicate",
        &[Set("/evidence/1", r#"{"gate":"L1","identifier":"x","package":"alpha"}"#)],
        &[("invalid-field", "/evidence")],
    ),
    ("evidence-uncovered-cell", &[Set("/evidence/0/package", r#""beta""#)], &[("invalid-field", "/evidence")]),
    ("evidence-gate-unknown", &[Set("/evidence/0/gate", r#""L9""#)], &[("invalid-field", "/evidence/0/gate")]),
    ("evidence-identifier-empty", &[Set("/evidence/0/identifier", r#""""#)], &[("invalid-field", "/evidence/0/identifier")]),
    ("evidence-unknown-field", &[Set("/evidence/0/run", "1")], &[("unknown-field", "/evidence/0/run")]),
    ("unknown-field", &[Set("/anchor", r#""x""#)], &[("unknown-field", "/anchor")]),
];

#[test]
fn robustness_anchor_envelope_fields() {
    let control = anchor_envelope(anchor_certification(true));
    let text = control.to_canonical().expect("the control is valid");
    assert_eq!(contracts::AnchorEnvelope::load(text.as_bytes()).expect("loads"), control);
    run(&json(text.as_bytes()), ANCHOR_ENVELOPE_CELLS, resealed, document_problems::<contracts::AnchorEnvelope>);

    // A certification that is valid but not certified can never anchor.
    let uncertified = canonical::canonical(&anchor_envelope(anchor_certification(false)).to_json());
    let problems = document_problems::<contracts::AnchorEnvelope>(&json(uncertified.as_bytes()));
    assert_eq!(located(&problems), expected(&[("not-certified", "/certification")]));

    // The certification's own bytes go through the strict loader: a
    // duplicate key inside them is refused.
    let certification = anchor_certification(true).replacen('{', r#"{"head":"x","#, 1);
    let duplicate = canonical::canonical(&anchor_envelope(certification).to_json());
    let problems = document_problems::<contracts::AnchorEnvelope>(&json(duplicate.as_bytes()));
    assert_eq!(located(&problems), expected(&[("invalid-certification", "/certification")]));
    assert!(problems[0].message.contains("duplicate key"), "{problems:?}");
}

// --- Release documents ----------------------------------------------------

const RELEASE_REQUEST_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    // An empty inventory is a valid request with nothing to release.
    ("candidates-empty", &[Set("/candidates", "[]")], &[]),
    ("candidates-null", &[Set("/candidates", "null")], &[("null-field", "/candidates")]),
    ("candidates-absent", &[Remove("/candidates")], &[("missing-field", "/candidates")]),
    ("candidates-repeated", &[Set("/candidates/1", r#"{"package":"alpha","tag":"alpha-v1.0.0","version":"1.0.0"}"#)], &[("invalid-field", "/candidates")]),
    ("head-short", &[Set("/head", r#""2222""#)], &[("invalid-field", "/head")]),
    ("package-with-a-slash", &[Set("/candidates/0/package", r#""al/pha""#), Set("/candidates/0/tag", r#""al/pha-v1.0.0""#), Remove("/candidates/0/previous_tag")], &[("invalid-field", "/candidates/0/package")]),
    ("version-not-semver", &[Set("/candidates/0/version", r#""v1""#), Set("/candidates/0/tag", r#""alpha-vv1""#)], &[("invalid-field", "/candidates/0/version")]),
    ("tag-not-derived", &[Set("/candidates/0/tag", r#""alpha-1.0.0""#)], &[("invalid-field", "/candidates/0/tag")]),
    ("previous-tag-other-package", &[Set("/candidates/0/previous_tag", r#""beta-v0.9.0""#)], &[("invalid-field", "/candidates/0/previous_tag")]),
    ("previous-tag-is-the-tag", &[Set("/candidates/0/previous_tag", r#""alpha-v1.0.0""#)], &[("invalid-field", "/candidates/0/previous_tag")]),
    ("previous-tag-null", &[Set("/candidates/0/previous_tag", "null")], &[("null-field", "/candidates/0/previous_tag")]),
    // A first release has no previous tag.
    ("previous-tag-absent", &[Remove("/candidates/0/previous_tag")], &[]),
    ("candidate-unknown-field", &[Set("/candidates/0/state", r#""new""#)], &[("unknown-field", "/candidates/0/state")]),
    ("version-other", &[Set("/schema_version", "2")], &[("incompatible", "/schema_version")]),
];

const RELEASE_MANIFEST_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("batch-empty", &[Set("/batch", "[]")], &[("invalid-field", "/batch")]),
    ("batch-unsorted", &[Set("/batch/0/package", r#""zeta""#), Set("/batch/0/tag", r#""zeta-v1.0.0""#), Set("/batch/0/previous_tag", r#""zeta-v0.9.0""#), Set("/lead_tag", r#""zeta-v1.0.0""#)], &[("invalid-field", "/batch")]),
    ("lead-tag-not-first", &[Set("/lead_tag", r#""beta-v1.1.0""#)], &[("invalid-field", "/lead_tag")]),
    ("previous-target-without-tag", &[Remove("/batch/0/previous_tag")], &[("invalid-field", "/batch/0/previous_target")]),
    ("previous-target-absent", &[Remove("/batch/0/previous_target")], &[("invalid-field", "/batch/0/previous_target")]),
    ("previous-target-short", &[Set("/batch/0/previous_target", r#""1111""#)], &[("invalid-field", "/batch/0/previous_target")]),
    ("main-head-not-the-head", &[Set("/authorization/main_head", r#""3333333333333333333333333333333333333333""#)], &[("invalid-field", "/authorization/main_head")]),
    ("rounds-zero", &[Set("/authorization/rounds", "0")], &[("invalid-field", "/authorization/rounds")]),
    ("time-null", &[Set("/authorization/time", "null")], &[("null-field", "/authorization/time")]),
    ("pins-empty", &[Set("/pins", "[]")], &[("invalid-field", "/pins")]),
    ("pins-repeated", &[Set("/pins/0", REF), Set("/pins/1", REF)], &[("invalid-field", "/pins")]),
    ("required-cells-not-the-pins", &[Set("/required_cells", "3")], &[("invalid-field", "/required_cells")]),
    ("required-cells-zero", &[Set("/required_cells", "0")], &[("invalid-field", "/required_cells")]),
    ("consulted-empty", &[Set("/consulted", "[]")], &[]),
    ("plan-sha256-short", &[Set("/plan/sha256", r#""eeee""#)], &[("invalid-field", "/plan/sha256")]),
    ("plan-bytes-absent", &[Remove("/plan/bytes")], &[("missing-field", "/plan/bytes")]),
    ("policy-digest-null", &[Set("/policy_digest", "null")], &[("null-field", "/policy_digest")]),
    ("unknown-field", &[Set("/tag", r#""alpha-v1.0.0""#)], &[("unknown-field", "/tag")]),
];

const PIN_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("pins-empty", &[Set("/pins", "[]")], &[("invalid-field", "/pins")]),
    ("observation-not-hex", &[Set("/pins/0/observation", r#""not-an-id""#)], &[("invalid-field", "/pins/0/observation")]),
    ("index-etag-absent", &[Remove("/pins/0/index_etag")], &[("missing-field", "/pins/0/index_etag")]),
    ("snapshot-null", &[Set("/pins/0/snapshot", "null")], &[("null-field", "/pins/0/snapshot")]),
    ("record-bytes-zero", &[Set("/pins/0/record/bytes", "0")], &[("invalid-field", "/pins/0/record/bytes")]),
    ("blobs-repeated", &[Set("/pins/0/blobs/1", r#"{"bytes":24,"sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}"#)], &[("invalid-field", "/pins/0/blobs")]),
    ("blobs-empty", &[Set("/pins/0/blobs", "[]")], &[]),
    ("cell-gate-absent", &[Remove("/pins/0/cell/gate")], &[("missing-field", "/pins/0/cell/gate")]),
    ("pin-unknown-field", &[Set("/pins/0/etag", r#""\"m1\"""#)], &[("unknown-field", "/pins/0/etag")]),
];

const PUBLICATION_RESULT_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("entries-empty", &[Set("/entries", "[]")], &[("invalid-field", "/entries")]),
    ("state-unknown", &[Set("/entries/0/state", r#""drafted""#)], &[("invalid-field", "/entries/0/state")]),
    ("tagged-with-a-release", &[Set("/entries/0/state", r#""tagged""#)], &[("invalid-field", "/entries/0/release_id")]),
    ("published-without-a-release", &[Remove("/entries/0/release_id")], &[("invalid-field", "/entries/0/release_id")]),
    ("tag-target-elsewhere", &[Set("/entries/0/tag_target", r#""3333333333333333333333333333333333333333""#)], &[("invalid-field", "/entries/0/tag_target")]),
    ("time-out-of-order", &[Set("/entries/1", r#"{"release_id":900,"state":"published","tag_target":"2222222222222222222222222222222222222222","time":5}"#)], &[("invalid-field", "/entries")]),
    ("release-id-null", &[Set("/entries/0/release_id", "null")], &[("null-field", "/entries/0/release_id")]),
    ("manifest-absent", &[Remove("/manifest")], &[("missing-field", "/manifest")]),
];

const AUTHORIZATION_CELLS: &[Cell] = &[
    ("control", &[], &[]),
    ("outcome-unknown", &[Set("/outcome", r#""approved""#)], &[("invalid-field", "/outcome")]),
    ("basis-unknown", &[Set("/basis", r#""trusted""#)], &[("invalid-field", "/basis")]),
    ("basis-absent", &[Remove("/basis")], &[("invalid-field", "/basis")]),
    ("manifest-absent", &[Remove("/manifest")], &[("missing-field", "/manifest")]),
    ("authorized-with-reasons", &[Set("/reasons", r#"["main-advanced: 3333"]"#)], &[("invalid-field", "/reasons")]),
    ("refused-without-reasons", &[Set("/outcome", r#""main-advanced""#), Remove("/basis")], &[("invalid-field", "/reasons")]),
    ("refused-with-basis", &[Set("/outcome", r#""main-advanced""#), Set("/reasons", r#"["main-advanced: 3333"]"#)], &[("invalid-field", "/basis")]),
    ("nothing-to-release", &[Set("/outcome", r#""nothing-to-release""#), Remove("/basis"), Remove("/manifest"), Set("/candidates", "[]")], &[]),
    ("state-unknown", &[Set("/candidates/0/state", r#""queued""#)], &[("invalid-field", "/candidates/0/state")]),
    ("candidate-tag-not-derived", &[Set("/candidates/0/tag", r#""alpha""#)], &[("invalid-field", "/candidates/0/tag")]),
    ("main-tip-null", &[Set("/main_tip", "null")], &[("null-field", "/main_tip")]),
    ("reasons-mixed", &[Set("/outcome", r#""not-ready""#), Remove("/basis"), Set("/reasons", r#"["ok", 7]"#)], &[("invalid-field", "/reasons/1")]),
];

#[test]
fn robustness_release_document_fields() {
    use evidence_client::contracts::{
        AuthorizedCandidate, BatchMember, ContentRef, Pin, PinPage, PublicationEntry, PublicationResult,
        PublishedState, ReleaseAuthorization, ReleaseAuthorizationCheck, ReleaseCandidate, ReleaseManifest,
        ReleaseRequestDocument,
    };

    let git = |digit: char| digit.to_string().repeat(40);
    let content = |digit: char| ContentRef { sha256: digit.to_string().repeat(64), bytes: 24 };
    let repository_id = 1_131_837_348;
    let candidates = vec![
        ReleaseCandidate::new("alpha", "1.0.0", Some("alpha-v0.9.0")),
        ReleaseCandidate::new("beta", "1.1.0", Some("beta-v1.0.0")),
    ];
    let request = ReleaseRequestDocument { repository_id, head: git('2'), candidates: candidates.clone() };

    let pin = |package: &str| Pin {
        revision: None,
        cell: CellKey { package: package.into(), environment: "macos-latest".into(), gate: "L1".into() },
        observation: "a".repeat(64),
        index: format!("rb/main/{package}/macos-latest/L1/tree-{}.json", git('c')),
        index_etag: "\"m1\"".into(),
        snapshot: format!("rb/releases/alpha-v1%2E0%2E0/{package}/macos-latest/L1/tree-{}/{}.json", git('c'), "d".repeat(64)),
        record: content('d'),
        blobs: vec![content('b')],
    };
    let page = PinPage::new(vec![pin("alpha"), pin("beta")]).expect("a valid page");
    let page_text = page.to_canonical().expect("canonical");
    let reference = page.reference().expect("reference");
    assert_eq!(PinPage::verify(&reference, page_text.as_bytes()).expect("verifies"), page);
    let recount = PageRef { entries: 3, ..reference.clone() };
    assert!(PinPage::verify(&recount, page_text.as_bytes()).is_err(), "a page is bound to its count");

    let manifest = ReleaseManifest {
        approval: None,
        repository_id,
        head: git('2'),
        tree: git('c'),
        batch: candidates
            .iter()
            .map(|candidate| BatchMember { candidate: candidate.clone(), previous_target: Some(git('1')) })
            .collect(),
        lead_tag: "alpha-v1.0.0".into(),
        plan: content('e'),
        policy_digest: "f".repeat(64),
        required_cells: 4,
        pins: vec![PageRef { entries: 2, ..reference.clone() }, PageRef { entries: 2, sha256: "9".repeat(64), ..reference.clone() }],
        consulted: vec![PageRef { bytes: 10, entries: 1, sha256: "8".repeat(64) }],
        authorization: ReleaseAuthorizationCheck { main_head: git('2'), time: 1_800_000_000, rounds: 1 },
    };
    let manifest_ref = ContentRef::of(manifest.to_canonical().expect("canonical").as_bytes());
    let result = PublicationResult {
        repository_id,
        tag: "alpha-v1.0.0".into(),
        head: git('2'),
        manifest: manifest_ref.clone(),
        entries: vec![
            PublicationEntry { state: PublishedState::Published, tag_target: git('2'), release_id: Some(900), time: 10 },
        ],
    };
    let authorization = ReleaseAuthorization {
        repository_id,
        outcome: "authorized".into(),
        basis: Some("fresh".into()),
        head: git('2'),
        main_tip: Some(git('2')),
        manifest: Some(manifest_ref),
        candidates: candidates
            .iter()
            .map(|candidate| AuthorizedCandidate {
                candidate: candidate.clone(),
                previous_target: Some(git('1')),
                state: "new".into(),
            })
            .collect(),
        reasons: Vec::new(),
    };

    fn control<T: Document + PartialEq + std::fmt::Debug>(document: &T) -> Json {
        let text = document.to_canonical().expect("the control is valid");
        assert_eq!(&T::load(text.as_bytes()).expect("control"), document);
        json(text.as_bytes())
    }
    run(&control(&request), RELEASE_REQUEST_CELLS, plain, document_problems::<ReleaseRequestDocument>);
    run(&control(&manifest), RELEASE_MANIFEST_CELLS, plain, document_problems::<ReleaseManifest>);
    run(&control(&page), PIN_CELLS, plain, document_problems::<PinPage>);
    run(&control(&result), PUBLICATION_RESULT_CELLS, plain, document_problems::<PublicationResult>);
    run(&control(&authorization), AUTHORIZATION_CELLS, plain, document_problems::<ReleaseAuthorization>);
}
