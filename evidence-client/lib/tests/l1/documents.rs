//! The strict loader's input-robustness rows and the version-1 storage
//! documents (`cell_record` with its command observations and attachments,
//! `cell_index`, `main_pointer`, `attachment_manifest`), through the public
//! API only.

use std::path::Path;

use evidence_client::EvidenceError;
use evidence_client::anchors::WORKFLOW_PATH;
use evidence_client::canonical::{self, Json, Object};
use evidence_client::contracts::{
    self, ArtifactRef, Attachment, AttachmentManifest, Availability, BlobRef, CellIndex,
    CellRecord, CellRecordHeader, CollectionGroup, CommandGroup, CommandObservation,
    CommandObservationBody, CommandRun, Document, DocumentError, InventoryEntry, InventoryPage,
    Invocation, MainPointer, PageRef, ProofCell, ProofKind, ReferenceKind,
};
use evidence_client::keys::CellKey;

const LIMIT: usize = 1 << 20;
const REPOSITORY: u64 = 1_131_837_348;

fn load(text: &str) -> Result<Json, canonical::Problem> {
    canonical::load_strict(text.as_bytes(), LIMIT)
}

fn refusal(bytes: &[u8]) -> (String, String) {
    let problem = canonical::load_strict(bytes, LIMIT).expect_err("refused");
    (problem.code, problem.pointer)
}

fn codes(error: &DocumentError) -> Vec<&str> {
    error
        .problems()
        .iter()
        .map(|problem| problem.code.as_str())
        .collect()
}

fn digest(text: &str) -> String {
    canonical::identity(text)
}

fn sha(bytes: &[u8]) -> String {
    BlobRef::of(bytes).sha256
}

// --- Strict loader --------------------------------------------------------

#[test]
fn loader_refuses_duplicate_keys_at_root_and_nested_depth() {
    assert_eq!(
        refusal(br#"{"a":1,"b":2,"a":1}"#),
        ("duplicate-key".into(), "/a".into())
    );
    assert_eq!(
        refusal(br#"{"x":[{"k":1},{"k":1,"k":2}]}"#),
        ("duplicate-key".into(), "/x/1/k".into())
    );
    // The first repeated pair in document order is the one reported.
    let problem =
        canonical::load_strict(br#"{"b":1,"a":1,"b":2,"a":2}"#, LIMIT).expect_err("duplicate");
    assert_eq!(problem.message, "duplicate key 'b'");
}

#[test]
fn loader_refuses_trailing_and_concatenated_documents() {
    for input in [
        &br#"{"a":1} x"#[..],
        br#"{"a":1}{"b":2}"#,
        b"{\"a\":1}\n{\"b\":2}\n",
        b"1 2",
        b"[] ]",
    ] {
        assert_eq!(
            refusal(input).0,
            "trailing-content",
            "{}",
            String::from_utf8_lossy(input)
        );
    }
    assert!(load("{\"a\":1}\n \t\r\n").is_ok());
}

#[test]
fn loader_refuses_malformed_utf8_bom_and_empty_input() {
    for input in [
        &b"{\"a\":\"\xff\"}"[..],
        b"{\"a\":\"\xc0\xaf\"}",
        b"{\"a\":\"\xed\xa0\x80\"}",
        b"{\"a\":\"\xe6\x97\"}",
    ] {
        assert_eq!(refusal(input).0, "invalid-utf8");
    }
    assert_eq!(refusal(b"\xef\xbb\xbf{}").0, "byte-order-mark");
    assert_eq!(refusal(b"").0, "empty-document");
    assert_eq!(refusal(b" \n\t ").0, "empty-document");
}

#[test]
fn loader_refuses_raw_control_characters_and_bad_escapes() {
    assert_eq!(
        refusal(b"{\"a\":\"x\x01\"}"),
        ("syntax".into(), "/a".into())
    );
    assert_eq!(refusal(b"[\"\n\"]").0, "syntax");
    for input in [
        r#"{"a":"\x41"}"#,
        r#"{"a":"\u12"}"#,
        r#"{"a":"\u12g4"}"#,
        r#"{"a":"\"#,
        r#"{"a":"\'"}"#,
    ] {
        assert_eq!(refusal(input.as_bytes()).0, "syntax", "{input}");
    }
    // DEL and U+2028 are not control characters to JSON.
    let value = load("{\"a\":\"\u{7f}\u{2028}\"}").expect("raw DEL and U+2028");
    assert_eq!(canonical::canonical(&value), r#"{"a":"\u007f\u2028"}"#);
}

#[test]
fn loader_refuses_nonfinite_and_overflowing_numbers() {
    for (input, pointer) in [
        (r#"{"a":NaN}"#, "/a"),
        (r#"{"a":[1,Infinity]}"#, "/a/1"),
        (r#"{"a":-Infinity}"#, "/a"),
        (r#"{"a":1e400}"#, "/a"),
        (r#"[-1.5e999]"#, "/0"),
    ] {
        assert_eq!(
            refusal(input.as_bytes()),
            ("nonfinite-number".into(), pointer.into()),
            "{input}"
        );
    }
    // Underflow is not overflow: it loads, and keeps its sign.
    assert_eq!(
        canonical::canonical(&load("-1e-400").expect("underflow")),
        "-0.0"
    );
    let largest = "9".repeat(canonical::MAX_INTEGER_DIGITS);
    assert_eq!(
        canonical::canonical(&load(&largest).expect("4300 digits")),
        largest
    );
    assert_eq!(refusal(format!("-{largest}9").as_bytes()).0, "syntax");
    for malformed in ["01", "+1", ".5", "1.", "1e", "-", "0x10"] {
        let (code, _) = refusal(format!("[{malformed}]").as_bytes());
        assert_eq!(code, "syntax", "{malformed}");
    }
}

#[test]
fn loader_keeps_the_integer_float_distinction() {
    let value =
        load(r#"{"i":1,"f":1.0,"e":1e0,"z":-0,"big":18446744073709551617,"p":9007199254740993.0}"#)
            .expect("numbers");
    assert_eq!(
        canonical::canonical(&value),
        r#"{"big":18446744073709551617,"e":1.0,"f":1.0,"i":1,"p":9007199254740992.0,"z":0}"#
    );
    let object = value.as_object().expect("object");
    assert!(
        object
            .get("i")
            .and_then(Json::as_number)
            .is_some_and(canonical::Number::is_integer)
    );
    assert!(
        !object
            .get("f")
            .and_then(Json::as_number)
            .is_some_and(canonical::Number::is_integer)
    );
    assert_eq!(
        object.get("f").and_then(Json::as_u64),
        None,
        "a float is never read as a count"
    );
    assert_eq!(
        object
            .get("big")
            .and_then(Json::as_number)
            .map(canonical::Number::lexeme),
        Some("18446744073709551617")
    );
}

#[test]
fn loader_keeps_lone_surrogate_escapes_and_joins_pairs() {
    let value =
        load(r#"["\ud800","\udc00x","\ud83d\ude00","😀","\ud800\u0041"]"#).expect("surrogates");
    assert_eq!(
        canonical::canonical(&value),
        r#"["\ud800","\udc00x","\ud83d\ude00","\ud83d\ude00","\ud800A"]"#
    );
    let items = value.as_array().expect("array");
    assert_eq!(
        items[0].as_str(),
        None,
        "a lone surrogate is not a Rust str"
    );
    assert_eq!(
        items[2], items[3],
        "an escaped pair is the code point it encodes"
    );
    // Keys sort by code point: U+D800 < U+E000 < U+10000.
    let keys = load(r#"{"\ud83d\ude00":1,"\ue000":2,"\ud800":3}"#).expect("keys");
    assert_eq!(
        canonical::canonical(&keys),
        r#"{"\ud800":3,"\ue000":2,"\ud83d\ude00":1}"#
    );
}

#[test]
fn loader_enforces_the_nesting_limit_without_recursion() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    assert!(load(&nested(canonical::MAX_DEPTH)).is_ok());
    assert_eq!(
        refusal(nested(canonical::MAX_DEPTH + 1).as_bytes()).0,
        "syntax"
    );
    let objects = format!(
        "{}1{}",
        r#"{"a":"#.repeat(canonical::MAX_DEPTH + 1),
        "}".repeat(canonical::MAX_DEPTH + 1)
    );
    assert_eq!(refusal(objects.as_bytes()).0, "syntax");
    // Far past the limit the parser refuses rather than exhausting the stack.
    assert_eq!(refusal("[".repeat(200_000).as_bytes()).0, "syntax");
}

#[test]
fn loader_enforces_the_caller_byte_limit_before_parsing() {
    let text = r#"{"a":[1,2,3]}"#;
    assert!(canonical::load_strict(text.as_bytes(), text.len()).is_ok());
    let problem =
        canonical::load_strict(text.as_bytes(), text.len() - 1).expect_err("over the limit");
    assert_eq!(problem.code, "document-too-large");
    // The bound applies even to bytes that would not parse.
    assert_eq!(
        canonical::load_strict(&[0xff; 64], 8)
            .expect_err("too large")
            .code,
        "document-too-large"
    );
}

#[test]
fn loader_refuses_comments_and_trailing_commas() {
    assert_eq!(
        refusal(b"{\"a\":1} // c").0,
        "trailing-content",
        "Python reads a comment after a document as extra data"
    );
    for input in [
        r#"{"a":1 /* c */}"#,
        r#"{"a":1,}"#,
        "[1,2,]",
        "[,1]",
        "{'a':1}",
        "a: 1",
    ] {
        assert_eq!(refusal(input.as_bytes()).0, "syntax", "{input}");
    }
}

#[test]
fn every_new_document_loader_reports_loader_problems() {
    let error =
        CellIndex::load(br#"{"kind":"cell_index","kind":"cell_index"}"#).expect_err("duplicate");
    assert_eq!(codes(&error), ["duplicate-key"]);
    let error = CellRecord::load(b"\xef\xbb\xbf{}").expect_err("bom");
    assert_eq!(codes(&error), ["byte-order-mark"]);
    let error = MainPointer::load(br#"{"kind":"main_pointer","schema_version":1} {}"#)
        .expect_err("trailing");
    assert_eq!(codes(&error), ["trailing-content"]);
}

// --- Shared document machinery -------------------------------------------

fn index() -> CellIndex {
    let sha256 = "a".repeat(64);
    CellIndex {
        revision: format!("revisions/main/alpha/ubuntu-latest/L1/deadbeefcafe/{sha256}.json"),
        sha256,
        bytes: 1234,
    }
}

#[test]
fn cell_index_and_main_pointer_round_trip_byte_for_byte() {
    let index = index();
    let text = index.to_canonical().expect("valid index");
    assert_eq!(CellIndex::load(text.as_bytes()).expect("loads"), index);
    assert!(
        text.starts_with(r#"{"bytes":1234,"kind":"cell_index","#),
        "{text}"
    );

    let pointer = MainPointer {
        head: "b".repeat(40),
        inputs: "deadbeefcafe".to_owned(),
        revision: index.revision.clone(),
        sha256: index.sha256.clone(),
        bytes: index.bytes,
    };
    let text = pointer.to_canonical().expect("valid pointer");
    let reloaded = MainPointer::load(text.as_bytes()).expect("loads");
    assert_eq!(reloaded, pointer);
    assert_eq!(reloaded.to_canonical().expect("valid"), text);
}

#[test]
fn pointers_round_trip_attempt_keys_with_independent_content_digests() {
    let mut index = index();
    let uuid = "0123456789ab4def8123456789abcdef";
    index.revision = format!("revisions/main/alpha/ubuntu-latest/L1/deadbeefcafe/{uuid}.json");
    let canonical = index.to_canonical().expect("version 2 index");
    assert!(canonical.contains("\"schema_version\":2"));
    let reloaded = CellIndex::load(canonical.as_bytes()).expect("reads");
    assert_eq!(reloaded.to_canonical().expect("rewrites"), canonical);
    for malformed in [
        canonical.replace("\"schema_version\":2", "\"schema_version\":1"),
        canonical.replace(uuid, "0123456789ab5def8123456789abcdef"),
        canonical.replace(uuid, "0123456789ab4def7123456789abcdef"),
        canonical.replace(uuid, &uuid.to_uppercase()),
        canonical.replace("revisions/main", "revisions/../main"),
    ] {
        let error = CellIndex::load(malformed.as_bytes()).expect_err("revision is invalid");
        assert_eq!(error.problems()[0].pointer, "/revision");
    }
    let mut pointer = MainPointer {
        head: "b".repeat(40),
        inputs: "deadbeefcafe".to_owned(),
        revision: index.revision,
        sha256: index.sha256,
        bytes: index.bytes,
    };
    let encoded = pointer.to_canonical().expect("version 2 pointer");
    assert!(encoded.contains("\"schema_version\":2"));
    assert_eq!(MainPointer::load(encoded.as_bytes()).expect("reads").to_canonical().expect("writes"), encoded);
    pointer.inputs = "feedbabe".to_owned();
    assert_eq!(pointer.to_canonical().expect_err("mismatched inputs").problems()[0].pointer, "/revision");
}

#[test]
fn an_index_verifies_the_revision_it_names() {
    let content = br#"{"some":"revision"}"#;
    let sha256 = sha(content);
    let index = CellIndex {
        revision: format!("revisions/main/a/ubuntu-latest/L1/deadbeefcafe/{sha256}.json"),
        sha256,
        bytes: content.len() as u64,
    };
    assert!(index.verify(content).is_ok());
    assert_eq!(
        codes(
            &index
                .verify(br#"{"some":"other"}"#)
                .expect_err("different bytes")
        ),
        ["integrity"]
    );
    let renamed = CellIndex {
        revision: "revisions/main/a/ubuntu-latest/L1/deadbeefcafe/other.json".to_owned(),
        ..index
    };
    assert_eq!(
        codes(&renamed.to_canonical().expect_err("not content-named")),
        ["integrity"]
    );
}

#[test]
fn documents_read_their_version_before_any_field() {
    for version in ["3", "0", "1.0", "\"1\"", "true", "null"] {
        let text = format!(
            r#"{{"kind":"cell_index","schema_version":{version},"unknown":1,"revision":7}}"#
        );
        match CellIndex::load(text.as_bytes()) {
            Err(DocumentError::Incompatible {
                kind,
                found,
                supported,
            }) => {
                assert_eq!(
                    (kind.as_str(), found.as_str(), supported),
                    ("cell_index", version, 2)
                );
            }
            other => panic!("version {version}: {other:?}"),
        }
    }
    let error =
        CellIndex::load(br#"{"kind":"cell_index","schema_version":3}"#).expect_err("incompatible");
    let error = error.into_input_error("index.json");
    assert!(matches!(error, EvidenceError::IncompatibleVersion { .. }));
    assert_eq!(
        error.exit_code(),
        evidence_client::error::EXIT_INCOMPATIBLE_VERSION
    );

    let missing =
        CellIndex::load(br#"{"kind":"cell_index","revision":7}"#).expect_err("no version");
    assert_eq!(codes(&missing), ["missing-field"]);
    let wrong =
        CellIndex::load(br#"{"kind":"main_pointer","schema_version":1}"#).expect_err("other kind");
    assert_eq!(codes(&wrong), ["wrong-kind"]);
    assert_eq!(
        codes(&CellIndex::load(b"[]").expect_err("not an object")),
        ["invalid-field"]
    );
}

#[test]
fn documents_refuse_unknown_fields() {
    let mut json = index().to_json();
    if let Json::Object(object) = &mut json {
        object.insert("etag", "\"x\"");
    }
    let error = CellIndex::from_value(&json).expect_err("unknown field");
    assert_eq!(codes(&error), ["unknown-field"]);
    assert_eq!(error.problems()[0].pointer, "/etag");
    let error = error.into_stored_error("rb/main/alpha/ubuntu-latest/L1/deadbeefcafe.json");
    assert!(
        matches!(&error, EvidenceError::Malformed { key, reason } if key.ends_with(".json") && reason.contains("/etag"))
    );
}

#[test]
fn documents_distinguish_absent_from_null() {
    let text = |extra: &str| {
        format!(
            r#"{{"kind":"attachment_manifest","schema_version":1,"attachments":[{{"observation_id":"{id}","reference_kind":"report","original_reference":"r.xml","original_digest":"{id}","availability":"unavailable"{extra}}}]}}"#,
            id = "d".repeat(64)
        )
    };
    assert!(AttachmentManifest::load(text(r#","reason":"artifact expired""#).as_bytes()).is_ok());
    let absent = AttachmentManifest::load(text("").as_bytes()).expect_err("no reason");
    assert_eq!(codes(&absent), ["invalid-field"]);
    assert!(absent.problems()[0].pointer.ends_with("/reason"));
    let null =
        AttachmentManifest::load(text(r#","reason":null"#).as_bytes()).expect_err("null reason");
    assert_eq!(codes(&null), ["null-field"]);
    let blob_null = AttachmentManifest::load(text(r#","reason":"gone","blob":null"#).as_bytes())
        .expect_err("null blob");
    assert_eq!(codes(&blob_null), ["null-field"]);

    let required_null = CellIndex::load(
        br#"{"kind":"cell_index","schema_version":1,"revision":null,"sha256":null,"bytes":1}"#,
    )
    .expect_err("null required");
    assert_eq!(codes(&required_null), ["null-field", "null-field"]);
    let required_absent = CellIndex::load(br#"{"kind":"cell_index","schema_version":1,"bytes":1}"#)
        .expect_err("absent");
    assert_eq!(codes(&required_absent), ["missing-field", "missing-field"]);
}

#[test]
fn wrapper_digests_are_strict_sha256_strings() {
    let lower = "a".repeat(64);
    for bad in [
        format!("\"{}\"", "A".repeat(64)),
        format!("\"{}\"", "a".repeat(63)),
        format!("\"{}\"", "a".repeat(65)),
        format!("\"{}g\"", "a".repeat(63)),
        "1234567890".to_owned(),
        "\"\"".to_owned(),
    ] {
        let text = format!(
            r#"{{"kind":"cell_index","schema_version":1,"revision":"r/{lower}.json","sha256":{bad},"bytes":1}}"#
        );
        let error = CellIndex::load(text.as_bytes()).expect_err(&bad);
        assert_eq!(codes(&error), ["invalid-field"], "{bad}");
        assert_eq!(error.problems()[0].pointer, "/sha256");
    }
    for bad_count in ["-1", "1.0", "true", "\"1\"", "18446744073709551616"] {
        let text = format!(
            r#"{{"kind":"cell_index","schema_version":1,"revision":"r/{lower}.json","sha256":"{lower}","bytes":{bad_count}}}"#
        );
        assert_eq!(
            codes(&CellIndex::load(text.as_bytes()).expect_err(bad_count)),
            ["invalid-field"],
            "{bad_count}"
        );
    }
}

// --- Cell records --------------------------------------------------------

fn header(package: &str, environment: &str, gate: &str, inputs: &str) -> CellRecordHeader {
    CellRecordHeader {
        repository_id: REPOSITORY,
        scope: "main".to_owned(),
        cell: CellKey {
            package: package.to_owned(),
            environment: environment.to_owned(),
            gate: gate.to_owned(),
        },
        inputs: inputs.to_owned(),
    }
}

fn retry_header() -> CellRecordHeader {
    header("claudine", "macos-latest", "L1", "deadbeefcafe")
}

/// One attachment per reference of every retained observation; reports are
/// unavailable when `reports_available` is false.
fn attachments(groups: &[&CollectionGroup], reports_available: bool) -> Vec<Attachment> {
    let mut attachments = Vec::new();
    for observation in groups.iter().flat_map(|group| group.observations()) {
        let available = |digest: &str, bytes: u64| {
            Availability::Available(BlobRef {
                key: contracts::blob_key(digest),
                sha256: digest.to_owned(),
                bytes,
            })
        };
        for report in observation.reports() {
            let availability = if reports_available {
                available(&report.sha256, report.bytes.expect("a valid byte count"))
            } else {
                Availability::Unavailable {
                    reason: "the host directory no longer retains it".to_owned(),
                }
            };
            attachments.push(Attachment {
                observation_id: observation.id().to_owned(),
                reference_kind: ReferenceKind::Report,
                original_reference: report.path.clone(),
                original_digest: report.sha256.clone(),
                availability,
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
                    original_reference: format!(
                        "{}-{}.{name}",
                        observation.package(),
                        observation.gate()
                    ),
                    original_digest: digest.to_owned(),
                    availability: available(digest, 100),
                });
            }
        }
    }
    attachments
}

fn retry_chain(root: &Path) -> Vec<u8> {
    std::fs::read(root.join("collection-retry-chain.json")).expect("retry chain fixture")
}

const RETRY_PASS: &str = "c56631ddc341";
const RETRY_FIRST: &str = "d967835d0483";

fn full_id(group: &CollectionGroup, prefix: &str) -> String {
    group
        .observations()
        .iter()
        .map(|observation| observation.id())
        .find(|id| id.starts_with(prefix))
        .expect("id")
        .to_owned()
}

#[test]
fn cell_record_round_trips_byte_for_byte() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let group = CollectionGroup::from_original(&original, &ids).expect("whole collection");
    let record = CellRecord::new(
        retry_header(),
        vec![group.clone()],
        Vec::new(),
        attachments(&[&group], true),
    )
    .expect("valid record");

    let text = record.to_canonical().expect("canonical");
    let reloaded = CellRecord::load(text.as_bytes()).expect("reloads");
    assert_eq!(reloaded, record);
    assert_eq!(reloaded.to_canonical().expect("canonical"), text);
    assert_eq!(
        canonical::canonical(&canonical::load_strict(text.as_bytes(), LIMIT).expect("strict JSON")),
        text
    );
    let (sha256, bytes) = record.digest().expect("digest");
    assert_eq!((sha256, bytes), (digest(&text), text.len()));

    // Retained observations keep their original bytes and IDs.
    let group = &reloaded.groups()[0];
    for (kept, source) in group.observations().iter().zip(parsed.observations()) {
        assert_eq!(kept.canonical_bytes(), source.canonical_bytes());
        assert_eq!(canonical::observation_identity(kept.value()), kept.id());
    }
}

#[test]
fn cell_record_keeps_the_original_collection_identity_apart_from_its_subset() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let whole = CollectionGroup::from_original(&original, &[]).expect("compacted group");
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    assert_eq!(whole.collection_id(), parsed.collection_id());
    assert_eq!(whole.collection_sha256(), sha(&original));
    assert_ne!(
        whole.collection_sha256(),
        whole.collection_id(),
        "the fixture is not canonical bytes"
    );
    assert_eq!(whole.collection_bytes(), original.len() as u64);
    assert!(
        whole.observations().is_empty(),
        "an empty compacted group is a valid no-proof result"
    );

    let first = parsed
        .observation_ids()
        .find(|id| id.starts_with(RETRY_FIRST))
        .expect("first attempt");
    let subset = CollectionGroup::from_original(&original, &[first]).expect("root of the chain");
    assert_eq!(subset.collection_id(), whole.collection_id());
    assert_ne!(subset.retained_sha256(), subset.collection_id());
    assert_eq!(
        (subset.environment(), subset.head(), subset.tree()),
        (parsed.environment(), parsed.head(), parsed.tree())
    );
}

#[test]
fn retry_predecessors_stay_in_their_original_group() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let pass = parsed
        .observation_ids()
        .find(|id| id.starts_with(RETRY_PASS))
        .expect("pass");
    let error = CollectionGroup::from_original(&original, &[pass])
        .expect_err("pass without its predecessor");
    assert_eq!(codes(&error), ["observation-link-invalid"]);

    // A second collection with the same inputs holding only the retry cannot
    // borrow the first collection's predecessor: equal inputs do not join
    // retry graphs.
    let mut other = canonical::load_strict(&original, LIMIT).expect("loads");
    if let Json::Object(collection) = &mut other {
        let observations: Vec<Json> = collection
            .get("observations")
            .and_then(Json::as_array)
            .expect("observations")
            .iter()
            .filter(|observation| {
                observation
                    .as_object()
                    .and_then(|o| o.get("observation_id"))
                    .and_then(Json::as_str)
                    == Some(pass)
            })
            .cloned()
            .collect();
        collection
            .insert("head", Json::string(&"d".repeat(40)))
            .insert("observations", Json::Array(observations));
    }
    let error = CollectionGroup::from_original(canonical::canonical(&other).as_bytes(), &[pass])
        .expect_err("orphan retry");
    assert_eq!(codes(&error), ["observation-link-invalid"]);

    let ids: Vec<&str> = parsed.observation_ids().collect();
    let first = CollectionGroup::from_original(&original, &ids).expect("whole");
    let mut second_source = canonical::load_strict(&original, LIMIT).expect("loads");
    if let Json::Object(collection) = &mut second_source {
        collection.insert("head", Json::string(&"d".repeat(40)));
    }
    let second =
        CollectionGroup::from_original(canonical::canonical(&second_source).as_bytes(), &ids)
            .expect("whole");
    let groups = [&first, &second];
    let record = CellRecord::new(
        retry_header(),
        vec![second.clone(), first.clone()],
        Vec::new(),
        attachments(&groups, true),
    )
    .expect("two collections at one input key");
    assert_eq!(
        record.groups().len(),
        2,
        "equal-input collections stay separate groups"
    );
    assert!(record.groups()[0].collection_id() < record.groups()[1].collection_id());
}

#[test]
fn retaining_a_subset_keeps_the_original_identity_and_validates_the_retry_graph() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let whole = CollectionGroup::from_original(&original, &ids).expect("whole");
    let first = full_id(&whole, RETRY_FIRST);
    let pass = full_id(&whole, RETRY_PASS);

    // Retaining without the original bytes gives what retaining from them does.
    let kept = whole.retain(&[first.as_str()].into()).expect("the chain's root");
    assert_eq!(kept, CollectionGroup::from_original(&original, &[first.as_str()]).expect("subset"));
    assert_eq!(
        (kept.collection_id(), kept.collection_sha256(), kept.collection_bytes()),
        (whole.collection_id(), whole.collection_sha256(), whole.collection_bytes())
    );
    let error = whole.retain(&[pass.as_str()].into()).expect_err("a retry without its predecessor");
    assert_eq!(codes(&error), ["observation-link-invalid"]);
    assert!(whole.retain(&Default::default()).expect("compacted").observations().is_empty());

    // A record drops the groups and attachments of what it no longer holds.
    let record = CellRecord::new(retry_header(), vec![whole.clone()], Vec::new(), attachments(&[&whole], true))
        .expect("valid record");
    let all: std::collections::BTreeSet<&str> = record.observation_ids();
    assert_eq!(all.len(), ids.len());
    assert_eq!(record.retain(&all).expect("everything"), record);
    let empty = record.retain(&Default::default()).expect("compacted to nothing");
    assert!(empty.groups().is_empty() && empty.attachments().is_empty());
    assert_eq!(CellRecord::load(empty.to_canonical().expect("canonical").as_bytes()).expect("reloads"), empty);
    let root_only = record.retain(&[first.as_str()].into()).expect("subset");
    assert!(root_only.attachments().iter().all(|attachment| attachment.observation_id == first));
    assert_eq!(root_only.observation_ids(), [first.as_str()].into());
}

#[test]
fn inventory_pages_partition_a_list_within_the_bound() {
    let entries: Vec<InventoryEntry> = (0..12_000)
        .map(|index| InventoryEntry {
            key: format!("rb/blobs/sha256/{index:064}"),
            etag: (index % 2 == 0).then(|| format!("\"m{index}\"")),
        })
        .collect();
    let pages = InventoryPage::paginate(&entries).expect("pages");
    assert!(pages.len() > 1, "{} entries fit one page", entries.len());
    let rejoined: Vec<InventoryEntry> = pages.iter().flat_map(|page| page.entries().to_vec()).collect();
    assert_eq!(rejoined, entries);
    for page in &pages {
        let text = page.to_canonical().expect("within the bound");
        assert!(text.len() <= contracts::CONTROL_DOCUMENT_LIMIT);
        let reference = PageRef::of(page).expect("reference");
        assert_eq!(&reference.verify(text.as_bytes()).expect("verifies"), page);
    }
    assert!(InventoryPage::paginate(&[]).expect("nothing").is_empty());
    let mut unsorted = entries[..2].to_vec();
    unsorted.reverse();
    assert_eq!(codes(&InventoryPage::paginate(&unsorted).expect_err("unsorted")), ["invalid-field"]);
}

#[test]
fn cell_record_sorts_and_deduplicates_deterministically() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let whole = CollectionGroup::from_original(&original, &ids).expect("whole");
    let first =
        CollectionGroup::from_original(&original, &ids[2..]).expect("the chain's root alone");
    let rest = CollectionGroup::from_original(&original, &ids).expect("again");

    let mut shuffled = attachments(&[&whole], true);
    shuffled.reverse();
    shuffled.extend(attachments(&[&whole], true));
    let merged = CellRecord::new(
        retry_header(),
        vec![rest, first, whole.clone()],
        Vec::new(),
        shuffled,
    )
    .expect("merges");
    let ordered = CellRecord::new(
        retry_header(),
        vec![whole.clone()],
        Vec::new(),
        attachments(&[&whole], true),
    )
    .expect("ordered");
    assert_eq!(
        merged.to_canonical().expect("canonical"),
        ordered.to_canonical().expect("canonical")
    );
    assert_eq!(merged.groups().len(), 1);
    assert_eq!(
        merged.attachments().len(),
        attachments(&[&whole], true).len()
    );

    // Appending the same revision again is a no-op.
    assert_eq!(merged.merge(&ordered).expect("idempotent"), ordered);
    // An attachment recovered later supersedes its unavailable entry.
    let unavailable = CellRecord::new(
        retry_header(),
        vec![whole.clone()],
        Vec::new(),
        attachments(&[&whole], false),
    )
    .expect("valid");
    assert_eq!(unavailable.merge(&ordered).expect("recovered"), ordered);
    let malformed = CellRecord::new(
        header("claudine", "macos-latest", "L1", "tree-"),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    assert!(
        malformed.is_err(),
        "tree- without a tree is not an input key"
    );
    // A record of another scope is never merged in.
    let main =
        CellRecord::new(retry_header(), Vec::new(), Vec::new(), Vec::new()).expect("empty record");
    let pr = CellRecord::new(
        CellRecordHeader {
            scope: "prs/12".to_owned(),
            ..retry_header()
        },
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
    .expect("empty PR record");
    assert_eq!(
        codes(&main.merge(&pr).expect_err("different scope")),
        ["conflict"]
    );
}

#[test]
fn cell_record_refuses_conflicting_duplicates() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let pretty = CollectionGroup::from_original(&original, &ids).expect("pretty bytes");
    let canonical_bytes = CollectionGroup::from_original(parsed.canonical().as_bytes(), &ids)
        .expect("canonical bytes");
    assert_eq!(pretty.collection_id(), canonical_bytes.collection_id());
    let error = CellRecord::new(
        retry_header(),
        vec![pretty.clone(), canonical_bytes],
        Vec::new(),
        attachments(&[&pretty], true),
    )
    .expect_err("same collection, different provenance");
    assert_eq!(codes(&error), ["conflict"]);

    let mut twice = attachments(&[&pretty], true);
    let mut changed = twice[0].clone();
    if let Availability::Available(blob) = &mut changed.availability {
        blob.bytes += 1;
    }
    twice.push(changed);
    let error = CellRecord::new(retry_header(), vec![pretty], Vec::new(), twice)
        .expect_err("two blobs for one reference");
    assert_eq!(codes(&error), ["conflict"]);
}

#[test]
fn cell_record_binds_its_groups_to_the_cell_and_inputs() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let group = CollectionGroup::from_original(&original, &ids).expect("whole");
    let build = |header: CellRecordHeader| {
        CellRecord::new(
            header,
            vec![group.clone()],
            Vec::new(),
            attachments(&[&group], true),
        )
    };
    assert!(
        build(header(
            "claudine",
            "macos-latest",
            "L1",
            &format!("tree-{}", parsed.tree())
        ))
        .is_ok()
    );
    for wrong in [
        header("claudine", "ubuntu-latest", "L1", "deadbeefcafe"),
        header("other", "macos-latest", "L1", "deadbeefcafe"),
        header("claudine", "macos-latest", "L1", "0123456789abcdef"),
        header(
            "claudine",
            "macos-latest",
            "L1",
            &format!("tree-{}", "e".repeat(40)),
        ),
        header(
            "claudine",
            "macos-latest",
            "L1",
            &format!("narrowed/{}/tree-{}", digest("test(x)"), parsed.tree()),
        ),
    ] {
        let inputs = wrong.inputs.clone();
        let error = build(wrong).expect_err(&inputs);
        assert!(
            codes(&error).iter().all(|code| *code == "invalid-field"),
            "{inputs}: {error}"
        );
    }
    for scope in ["prs/0", "prs/012", "branches/abc", "pr/12", ""] {
        let error = build(CellRecordHeader {
            scope: scope.to_owned(),
            ..retry_header()
        })
        .expect_err(scope);
        assert_eq!(codes(&error), ["invalid-field"], "{scope}");
    }
}

/// A collection of `count` distinct failing rig observations, built from the
/// retry chain's first attempt, which cites no report or proof.
fn padded_collection(root: &Path, head: char, count: usize) -> Vec<u8> {
    let chain = canonical::load_strict(&retry_chain(root), LIMIT).expect("loads");
    let template = chain
        .as_object()
        .and_then(|chain| chain.get("observations"))
        .and_then(Json::as_array)
        .expect("observations")[2]
        .as_object()
        .expect("observation")
        .without("observation_id");
    let mut observations: Vec<Object> = (0..count)
        .map(|index| {
            let mut body = template.clone();
            let mut cell = body
                .get("cell")
                .and_then(Json::as_object)
                .expect("cell")
                .clone();
            cell.insert("duration_s", Json::uint(index as u64));
            body.insert("cell", cell);
            let mut observation = Object::new();
            observation.insert(
                "observation_id",
                Json::string(&canonical::observation_identity(&body)),
            );
            for (key, value) in body.iter() {
                observation.insert(key.as_str().expect("key"), value.clone());
            }
            observation
        })
        .collect();
    observations.sort_by_key(|observation| {
        observation
            .get("observation_id")
            .and_then(Json::as_str)
            .map(str::to_owned)
    });
    let mut collection = chain.as_object().expect("collection").clone();
    collection
        .insert("head", Json::string(&head.to_string().repeat(40)))
        .insert(
            "observations",
            Json::Array(observations.into_iter().map(Json::Object).collect()),
        );
    canonical::canonical(&Json::Object(collection)).into_bytes()
}

#[test]
fn cell_record_bounds_are_errors_never_splits() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let mut oversized = original.clone();
    oversized.resize(contracts::COLLECTION_SIZE_LIMIT + 1, b' ');
    let error =
        CollectionGroup::from_original(&oversized, &[]).expect_err("original over the bound");
    assert_eq!(codes(&error), ["document-too-large"]);

    let group = |head: char| {
        let bytes = padded_collection(&root, head, 250);
        assert!(
            bytes.len() <= contracts::COLLECTION_SIZE_LIMIT,
            "{} bytes",
            bytes.len()
        );
        let parsed = contracts::parse_collection(&bytes, contracts::COLLECTION_SIZE_LIMIT)
            .expect("valid padded collection");
        let ids: Vec<&str> = parsed.observation_ids().collect();
        CollectionGroup::from_original(&bytes, &ids).expect("group")
    };
    let (first, second) = (group('1'), group('2'));
    let one = CellRecord::new(retry_header(), vec![first.clone()], Vec::new(), Vec::new())
        .expect("one group fits");
    let two = CellRecord::new(retry_header(), vec![second.clone()], Vec::new(), Vec::new())
        .expect("one group fits");
    let error = one
        .merge(&two)
        .expect_err("the union is over the revision bound");
    assert_eq!(codes(&error), ["document-too-large"]);
    let error = CellRecord::new(retry_header(), vec![first, second], Vec::new(), Vec::new())
        .expect_err("too large");
    assert_eq!(codes(&error), ["document-too-large"]);

    let mut padded = one.to_canonical().expect("canonical").into_bytes();
    padded.resize(contracts::RECORD_SIZE_LIMIT + 1, b' ');
    assert_eq!(
        codes(&CellRecord::load(&padded).expect_err("revision over the bound")),
        ["document-too-large"]
    );
}

#[test]
fn an_unavailable_attachment_keeps_its_metadata_but_proves_no_pass() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let group = CollectionGroup::from_original(&original, &ids).expect("whole");
    let pass = full_id(&group, RETRY_PASS);

    let available = CellRecord::new(
        retry_header(),
        vec![group.clone()],
        Vec::new(),
        attachments(&[&group], true),
    )
    .expect("valid");
    let blobs = available
        .proof_blobs(&pass)
        .expect("every reference available");
    assert_eq!(
        blobs.len(),
        3,
        "report, expected listing, and completion record"
    );

    let record = CellRecord::new(
        retry_header(),
        vec![group.clone()],
        Vec::new(),
        attachments(&[&group], false),
    )
    .expect("valid");
    let reloaded =
        CellRecord::load(record.to_canonical().expect("canonical").as_bytes()).expect("reloads");
    assert_eq!(reloaded.proof_blobs(&pass), None);
    let report = reloaded
        .attachments_of(&pass)
        .find(|attachment| attachment.reference_kind == ReferenceKind::Report)
        .expect("the report's audit metadata survives");
    assert_eq!(report.proof(), None);
    assert_eq!(report.original_reference, "claudine-L1.xml");
    assert!(
        matches!(&report.availability, Availability::Unavailable { reason } if !reason.is_empty())
    );
    // The failure is still there to see.
    assert!(
        reloaded.groups()[0]
            .observations()
            .iter()
            .any(|observation| observation.outcome() == "fail")
    );
    // An observation with no references proves nothing either.
    assert_eq!(reloaded.proof_blobs(&full_id(&group, RETRY_FIRST)), None);
}

#[test]
fn attachments_cover_exactly_the_cited_references() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/parity");
    let original = retry_chain(&root);
    let parsed = contracts::parse_collection(&original, contracts::COLLECTION_SIZE_LIMIT)
        .expect("valid collection");
    let ids: Vec<&str> = parsed.observation_ids().collect();
    let group = CollectionGroup::from_original(&original, &ids).expect("whole");
    let build =
        |attachments| CellRecord::new(retry_header(), vec![group.clone()], Vec::new(), attachments);

    let mut missing = attachments(&[&group], true);
    missing.pop();
    assert_eq!(
        codes(&build(missing).expect_err("a reference without an attachment")),
        ["missing-field"]
    );

    let mut stray = attachments(&[&group], true);
    stray[0].original_reference = "another.xml".to_owned();
    let error = build(stray).expect_err("an attachment for nothing");
    assert!(codes(&error).contains(&"invalid-field"), "{error}");

    let mut wrong_length = attachments(&[&group], true);
    let report = wrong_length
        .iter_mut()
        .find(|attachment| attachment.reference_kind == ReferenceKind::Report)
        .expect("report");
    if let Availability::Available(blob) = &mut report.availability {
        blob.bytes += 1;
    }
    assert_eq!(
        codes(&build(wrong_length).expect_err("length mismatch")),
        ["integrity"]
    );

    let text = build(attachments(&[&group], true))
        .expect("valid")
        .to_canonical()
        .expect("canonical");
    let forged = text.replacen(
        &contracts::blob_key(&"e1".repeat(32)),
        &contracts::blob_key(&"e2".repeat(32)),
        1,
    );
    assert_ne!(forged, text);
    assert_eq!(
        codes(&CellRecord::load(forged.as_bytes()).expect_err("key not named by digest")),
        ["integrity"]
    );
    let swapped = text.replacen(
        &format!("\"sha256\":\"{}\"", "e1".repeat(32)),
        &format!("\"sha256\":\"{}\"", "e2".repeat(32)),
        1,
    );
    assert!(
        CellRecord::load(swapped.as_bytes()).is_err(),
        "a blob digest other than the original digest proves nothing"
    );
}

#[test]
fn hosted_proof_documents_bind_to_their_observation() {
    let root = biscuit_test_harness::manifest_dir!()
        .parent()
        .expect("area directory")
        .join("tests/fixtures/hosted-cell");
    let read = |name: &str| std::fs::read(root.join(name)).expect("hosted fixture");
    let envelope =
        canonical::load_strict(&read("observation/observation.json"), LIMIT).expect("loads");
    let envelope = envelope.as_object().expect("object");
    let observation = envelope
        .get("observation")
        .and_then(Json::as_object)
        .expect("observation");
    let environment = envelope
        .get("environment")
        .and_then(Json::as_str)
        .expect("environment");
    let head = envelope.get("head").and_then(Json::as_str).expect("head");
    assert_eq!(
        contracts::validate_observation(
            &Json::Object(observation.clone()),
            &Json::string(environment),
            ""
        ),
        Vec::new()
    );

    let cell = ProofCell::of(observation, environment, head);
    let completion = read("completion/completion.json");
    let listing = read("junit/expected-L1.json");
    assert_eq!(
        contracts::proof_problems(ProofKind::CompletionRecord, &completion, &cell),
        Vec::new()
    );
    assert_eq!(
        contracts::proof_problems(ProofKind::ExpectedListing, &listing, &cell),
        Vec::new()
    );
    let proof = observation
        .get("proof")
        .and_then(Json::as_object)
        .expect("proof");
    assert_eq!(
        proof.get("completion_record_digest").and_then(Json::as_str),
        Some(BlobRef::of(&completion).sha256.as_str())
    );
    assert!(BlobRef::of(&listing).matches(&listing));

    let other_run = ProofCell {
        run_id: Some("1".to_owned()),
        ..cell.clone()
    };
    let problems = contracts::proof_problems(ProofKind::CompletionRecord, &completion, &other_run);
    assert_eq!(problems.len(), 1);
    assert_eq!(
        problems[0].message,
        "completion-cell-unknown: the completion record's run is '43053316051', this cell's is '1'; a record from another cell or run proves nothing here"
    );
    let other_target = ProofCell {
        target: "aarch64-apple-darwin".to_owned(),
        ..cell
    };
    let problems = contracts::proof_problems(ProofKind::ExpectedListing, &listing, &other_target);
    assert_eq!(
        problems
            .iter()
            .map(|problem| problem.code.as_str())
            .collect::<Vec<_>>(),
        ["completion-manifest-target"]
    );
}

#[test]
fn completion_records_validate_as_schema_py_does() {
    let record = |extra: &str| {
        let text = format!(
            r#"{{"schema_version":1,"package":"alpha","environment":"ubuntu-latest","gate":"check","complete":true,"head":"{}","run":"5","attempt":1,"reports":[]{extra}}}"#,
            "b".repeat(40)
        );
        canonical::load_strict(text.as_bytes(), LIMIT).expect("loads")
    };
    assert_eq!(
        contracts::validate_completion_record(&record("")),
        Vec::new()
    );
    let messages = |value: &Json| {
        contracts::validate_completion_record(value)
            .into_iter()
            .map(|problem| problem.message)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        messages(&record(r#","extra":1"#)),
        ["completion-plan-unreadable: completion record has unknown field 'extra'"]
    );
    let version =
        canonical::load_strict(br#"{"schema_version":true,"bogus":1}"#, LIMIT).expect("loads");
    assert_eq!(
        messages(&version),
        ["completion-manifest-schema: completion record is version True, this tool reads 1"]
    );
}

// --- Command observations ------------------------------------------------

const STATUS: &str = r#"{"package":"alpha","job":"check","environment":"ubuntu-latest","result":"success","dependents":["beta"]}"#;

fn completion_record(run: &str) -> String {
    format!(
        r#"{{"schema_version":1,"package":"alpha","environment":"ubuntu-latest","gate":"check","complete":true,"head":"{}","run":"{run}","attempt":1,"reports":[]}}"#,
        "b".repeat(40)
    )
}

fn artifact(reference: &str, content: &str) -> ArtifactRef {
    ArtifactRef {
        reference: reference.to_owned(),
        sha256: digest(content),
        bytes: content.len() as u64,
    }
}

fn command_body(outcome: &str, attempt: u64) -> CommandObservationBody {
    CommandObservationBody {
        repository_id: REPOSITORY,
        environment: "ubuntu-latest".to_owned(),
        head: "b".repeat(40),
        tree: "c".repeat(40),
        run: CommandRun {
            workflow: WORKFLOW_PATH.to_owned(),
            run_id: "500".to_owned(),
            attempt,
        },
        package: "alpha".to_owned(),
        gate: "check".to_owned(),
        gate_input_identity: "deadbeefcafe".to_owned(),
        invocation: Invocation {
            command: "just check".to_owned(),
            target_kinds: vec!["lib".to_owned(), "test".to_owned()],
            dependents: vec!["beta".to_owned()],
            companions: Vec::new(),
        },
        outcome: outcome.to_owned(),
        status: artifact("status-alpha-check-ubuntu-latest/status.json", STATUS),
        completion: Some(artifact(
            "completion-alpha-check-ubuntu-latest/completion.json",
            &completion_record("500"),
        )),
        retry_of: None,
    }
}

fn command_attachments(observation: &CommandObservation, available: bool) -> Vec<Attachment> {
    let body = observation.body();
    [
        (ReferenceKind::CommandStatus, Some(&body.status)),
        (ReferenceKind::CommandCompletion, body.completion.as_ref()),
    ]
    .into_iter()
    .filter_map(|(kind, artifact)| artifact.map(|artifact| (kind, artifact)))
    .map(|(kind, artifact)| Attachment {
        observation_id: observation.id().to_owned(),
        reference_kind: kind,
        original_reference: artifact.reference.clone(),
        original_digest: artifact.sha256.clone(),
        availability: if available {
            Availability::Available(BlobRef {
                key: contracts::blob_key(&artifact.sha256),
                sha256: artifact.sha256.clone(),
                bytes: artifact.bytes,
            })
        } else {
            Availability::Unavailable {
                reason: "the artifact expired".to_owned(),
            }
        },
    })
    .collect()
}

fn command_record(
    observations: Vec<CommandObservation>,
    available: bool,
) -> Result<CellRecord, DocumentError> {
    let attachments = observations
        .iter()
        .flat_map(|observation| command_attachments(observation, available))
        .collect();
    let mut groups: Vec<CommandGroup> = Vec::new();
    for observation in observations {
        groups.push(CommandGroup::new(vec![observation])?);
    }
    CellRecord::new(
        header("alpha", "ubuntu-latest", "check", "deadbeefcafe"),
        Vec::new(),
        groups,
        attachments,
    )
}

#[test]
fn command_observation_id_binds_its_content() {
    let observation = CommandObservation::new(command_body("pass", 1)).expect("valid");
    assert_eq!(observation.id().len(), 64);
    assert_eq!(
        CommandObservation::new(command_body("pass", 1))
            .expect("valid")
            .id(),
        observation.id(),
        "deterministic"
    );
    let mut other = command_body("pass", 1);
    other.invocation.dependents.clear();
    other.status = artifact(
        "status.json",
        r#"{"package":"alpha","job":"check","environment":"ubuntu-latest","result":"success","dependents":[]}"#,
    );
    assert_ne!(
        CommandObservation::new(other).expect("valid").id(),
        observation.id()
    );

    let record = command_record(vec![observation.clone()], true).expect("valid record");
    let text = record.to_canonical().expect("canonical");
    let reloaded = CellRecord::load(text.as_bytes()).expect("reloads");
    assert_eq!(reloaded, record);
    assert_eq!(
        reloaded.command_groups()[0].observations()[0].id(),
        observation.id()
    );
    assert_eq!(
        reloaded
            .proof_blobs(observation.id())
            .map(|blobs| blobs.len()),
        Some(2)
    );
    assert!(
        !text.contains("counts"),
        "a command observation never carries test counts"
    );

    let tampered = text.replacen("\"just check\"", "\"just check --all\"", 1);
    let error = CellRecord::load(tampered.as_bytes()).expect_err("content changed under its ID");
    assert_eq!(codes(&error), ["observation-id-mismatch"]);
}

#[test]
fn command_artifacts_bind_status_and_completion_bytes() {
    let observation = CommandObservation::new(command_body("pass", 1)).expect("valid");
    let completion = completion_record("500");
    assert_eq!(
        contracts::command_artifact_problems(
            &observation,
            STATUS.as_bytes(),
            Some(completion.as_bytes())
        ),
        Vec::new()
    );

    let altered = STATUS.replace("success", "failure");
    let problems = contracts::command_artifact_problems(
        &observation,
        altered.as_bytes(),
        Some(completion.as_bytes()),
    );
    assert_eq!(
        problems
            .iter()
            .map(|problem| problem.code.as_str())
            .collect::<Vec<_>>(),
        ["integrity"]
    );
    let missing = contracts::command_artifact_problems(&observation, STATUS.as_bytes(), None);
    assert_eq!(
        missing
            .iter()
            .map(|problem| problem.code.as_str())
            .collect::<Vec<_>>(),
        ["integrity"]
    );

    // Intact bytes that bind to another run or another dependent list.
    let other_run = completion_record("501");
    let mut body = command_body("pass", 1);
    body.completion = Some(artifact("completion.json", &other_run));
    let observation = CommandObservation::new(body).expect("valid");
    let problems = contracts::command_artifact_problems(
        &observation,
        STATUS.as_bytes(),
        Some(other_run.as_bytes()),
    );
    assert_eq!(
        problems
            .iter()
            .map(|problem| problem.code.as_str())
            .collect::<Vec<_>>(),
        ["completion-cell-unknown"]
    );
    assert_eq!(problems[0].pointer, "/completion/run");

    let narrower = r#"{"package":"alpha","job":"check","environment":"ubuntu-latest","result":"failure","dependents":[]}"#;
    let mut body = command_body("pass", 1);
    body.status = artifact("status.json", narrower);
    let observation = CommandObservation::new(body).expect("valid");
    let problems = contracts::command_artifact_problems(
        &observation,
        narrower.as_bytes(),
        Some(completion.as_bytes()),
    );
    let pointers: Vec<&str> = problems
        .iter()
        .map(|problem| problem.pointer.as_str())
        .collect();
    assert_eq!(pointers, ["/status/result", "/status/dependents"]);
}

#[test]
fn a_command_pass_needs_its_completion_and_its_attachments() {
    let mut body = command_body("pass", 1);
    body.completion = None;
    assert_eq!(
        codes(&CommandObservation::new(body).expect_err("unproven pass")),
        ["observation-proof-missing"]
    );
    let mut failure = command_body("fail", 1);
    failure.completion = None;
    let failure = CommandObservation::new(failure).expect("a failure may lack a completion record");

    let pass = CommandObservation::new(command_body("pass", 2)).expect("valid");
    let record = command_record(vec![pass.clone(), failure.clone()], false)
        .expect("unavailable artifacts are recordable");
    assert_eq!(
        record.command_groups().len(),
        2,
        "one group per original run attempt"
    );
    assert_eq!(
        record.proof_blobs(pass.id()),
        None,
        "an unavailable completion record proves no pass"
    );
    assert_eq!(
        record.attachments_of(failure.id()).count(),
        1,
        "the failure's status metadata is retained"
    );

    let mut test_gate = command_body("pass", 1);
    test_gate.gate = "L1".to_owned();
    let error = CommandObservation::new(test_gate).expect_err("test gate");
    assert!(
        codes(&error).iter().all(|code| *code == "invalid-field"),
        "{error}"
    );
    let mut lint = command_body("pass", 1);
    lint.gate = "lint".to_owned();
    assert_eq!(
        codes(&CommandObservation::new(lint).expect_err("lint has no dependents")),
        ["invalid-field"]
    );
}

#[test]
fn command_groups_keep_runs_apart_and_retry_links_resolve() {
    let first = CommandObservation::new(command_body("fail", 1)).expect("valid");
    let mut rerun = command_body("pass", 2);
    rerun.retry_of = Some(first.id().to_owned());
    let rerun = CommandObservation::new(rerun).expect("valid");
    assert_eq!(
        codes(&CommandGroup::new(vec![first.clone(), rerun.clone()]).expect_err("two attempts")),
        ["invalid-field"]
    );

    let record = command_record(vec![rerun.clone(), first.clone()], true).expect("linked retry");
    let attempts: Vec<u64> = record
        .command_groups()
        .iter()
        .map(|group| group.context().3.attempt)
        .collect();
    assert_eq!(attempts, [1, 2]);
    let error = command_record(vec![rerun], true).expect_err("predecessor not retained");
    assert_eq!(codes(&error), ["observation-link-invalid"]);
}

#[test]
fn a_command_member_reads_its_own_version_first() {
    let observation = CommandObservation::new(command_body("pass", 1)).expect("valid");
    let text = command_record(vec![observation], true)
        .expect("valid")
        .to_canonical()
        .expect("canonical");
    let future = text.replacen(
        r#""kind":"command_observation","#,
        r#""kind":"command_observation","new_field":1,"#,
        1,
    );
    assert_ne!(future, text);
    let future = future.replacen(
        r#""schema_version":1,"status""#,
        r#""schema_version":2,"status""#,
        1,
    );
    let error = CellRecord::load(future.as_bytes()).expect_err("unsupported member version");
    assert_eq!(codes(&error), ["incompatible-version"], "{error}");

    let null_retry = text.replacen(
        r#""repository_id""#,
        r#""retry_of":null,"repository_id""#,
        1,
    );
    assert_eq!(
        codes(&CellRecord::load(null_retry.as_bytes()).expect_err("null retry link")),
        ["null-field"]
    );
}
