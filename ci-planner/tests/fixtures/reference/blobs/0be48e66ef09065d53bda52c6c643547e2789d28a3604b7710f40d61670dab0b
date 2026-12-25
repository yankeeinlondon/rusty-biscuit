//! The run-record contracts (`evidence_client::run_records::contracts`) and
//! their keys: both frozen post-merge record generations, the producer's
//! build classification, the stored set and its index, and the ingestion
//! receipts. Each invalid case edits one field of a frozen or built fixture,
//! so the unedited control proves every edit is load-bearing.

use evidence_client::contracts::{Document, DocumentError};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{Keys, RepositoryContext};
use evidence_client::run_records::contracts::{
    BuildClassification, IngestionSource, PostMergeRecord, RunRecordManifest, RunRecordReceipt, RunRecordReference,
    RunRecordStart, is_bounded_text,
};
use evidence_client::run_records::fixtures;
use evidence_client::storage::ObjectKey;
use serde_json::{Value, json};

const REPOSITORY_ID: u64 = 1_131_837_348;

type RowEdit = Box<dyn Fn(&mut Value)>;

fn record_v1() -> Vec<u8> {
    std::fs::read(biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/post-merge-record-v1.json"))
        .expect("the v1 record fixture")
}

fn record_v2() -> Vec<u8> {
    std::fs::read(biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/run-records/post-merge-record-v2.json"))
        .expect("the v2 record fixture")
}

fn edited(bytes: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(bytes).expect("a JSON fixture");
    edit(&mut value);
    serde_json::to_vec(&value).expect("serializable")
}

fn refused(bytes: &[u8]) -> String {
    PostMergeRecord::parse(bytes, "post-merge-record.json").expect_err("the edit must be refused")
}

// --- the post-merge record, both generations ---------------------------------------

#[test]
fn both_frozen_generations_load_and_round_trip_canonically() {
    for (bytes, generation) in [(record_v1(), 1), (record_v2(), 2)] {
        let record = PostMergeRecord::parse(&bytes, "fixture").expect("the frozen record validates");
        assert_eq!(record.generation, generation);
        assert_eq!(record.schema_version(), generation);
        // The Python writer's canonical form is this reader's canonical form.
        let text = record.to_canonical().expect("canonical");
        assert_eq!(format!("{text}\n").as_bytes(), bytes.as_slice(), "generation {generation} rewrites byte for byte");
        assert_eq!(PostMergeRecord::parse(text.as_bytes(), "again").expect("reloads"), record);
    }
}

#[test]
fn a_version_one_build_row_never_proves_a_build_or_a_compile_failure() {
    let v1 = PostMergeRecord::parse(&record_v1(), "v1").expect("v1");
    assert!(v1.builds.iter().all(|row| row.classification.is_none()));
    assert!(v1.builds.iter().all(|row| !row.proves_build() && row.compile_failure().is_none()));
    // Even a failed `compile` label is only an interrupted build.
    let failed = edited(&record_v1(), |value| {
        value["builds"][0]["result"] = json!("failure");
        value["builds"][0]["stage"] = json!("compile");
    });
    let failed = PostMergeRecord::parse(&failed, "v1").expect("v1");
    assert!(failed.builds[0].interrupted());
    assert!(failed.builds[0].compile_failure().is_none());

    let v2 = PostMergeRecord::parse(&record_v2(), "v2").expect("v2");
    assert!(v2.builds.iter().all(|row| row.proves_build() && !row.interrupted()));
}

#[test]
fn a_linux_compile_failure_is_attributed_to_the_wsl2_cells_it_blocked() {
    let diagnostic = fixtures::compiler_error("E0308", "error[E0308]: mismatched types");
    let record = fixtures::with_linux_compile_failure(fixtures::record_v2(), "alpha", diagnostic.clone());
    let bytes = record.to_canonical().expect("a valid record");
    let record = PostMergeRecord::parse(bytes.as_bytes(), "built").expect("reloads");
    let wsl2: Vec<_> = record.builds_for("wsl2-ubuntu").filter(|row| row.package == "alpha").collect();
    assert_eq!(wsl2.len(), 1, "one build finding names the actual Linux producer");
    assert_eq!(wsl2[0].producer, "ubuntu-latest");
    assert_eq!(wsl2[0].compile_failure(), Some(&diagnostic));
    assert!(record.builds_for("windows-latest").all(|row| row.compile_failure().is_none()), "Windows was not blocked");
}

#[test]
fn an_unknown_record_version_is_refused_before_any_field() {
    for version in [json!(3), json!(0), json!("2")] {
        let bytes = edited(&record_v2(), |value| {
            value["schema_version"] = version.clone();
            value["cells"] = json!("not even a list");
        });
        let error = PostMergeRecord::load(&bytes).expect_err("refused");
        assert!(matches!(error, DocumentError::Incompatible { .. }), "{version}: {error}");
    }
}

#[test]
fn the_strict_loader_refuses_duplicate_keys_and_trailing_content() {
    let text = String::from_utf8(record_v2()).expect("UTF-8");
    let duplicate = text.replacen("{\"admission\":", "{\"schema_version\":2,\"admission\":", 1);
    assert!(refused(duplicate.as_bytes()).contains("duplicate"), "{}", refused(duplicate.as_bytes()));
    let trailing = format!("{}{{}}", text.trim_end());
    assert!(PostMergeRecord::parse(trailing.as_bytes(), "trailing").is_err());
}

/// Each version-2 build field, one edit per shape. Absent and `null` stay
/// distinct: a nullable field may be `null` but never omitted.
#[test]
fn every_version_two_build_field_is_load_bearing() {
    let cases: Vec<(&str, RowEdit)> = vec![
        ("outcome absent", Box::new(|row| { row.as_object_mut().unwrap().remove("outcome"); })),
        ("outcome null", Box::new(|row| row["outcome"] = Value::Null)),
        ("outcome wrong type", Box::new(|row| row["outcome"] = json!(1))),
        ("outcome unknown", Box::new(|row| row["outcome"] = json!("compiled"))),
        ("outcome empty", Box::new(|row| row["outcome"] = json!(""))),
        ("job_id absent", Box::new(|row| { row.as_object_mut().unwrap().remove("job_id"); })),
        ("job_id zero", Box::new(|row| row["job_id"] = json!(0))),
        ("stages absent", Box::new(|row| { row.as_object_mut().unwrap().remove("completed_stages"); })),
        ("stages null", Box::new(|row| row["completed_stages"] = Value::Null)),
        ("stages wrong type", Box::new(|row| row["completed_stages"] = json!("compile"))),
        ("stages one bad element", Box::new(|row| row["completed_stages"] = json!(["compile", 7]))),
        ("stages every element bad", Box::new(|row| row["completed_stages"] = json!([7]))),
        ("stages out of order", Box::new(|row| row["completed_stages"] = json!(["compile", "preflight"]))),
        ("stages repeated", Box::new(|row| row["completed_stages"] = json!(["compile", "compile"]))),
        ("built without compile", Box::new(|row| row["completed_stages"] = json!([]))),
        ("archive absent", Box::new(|row| { row.as_object_mut().unwrap().remove("archive"); })),
        ("built without archive", Box::new(|row| row["archive"] = Value::Null)),
        ("archive empty", Box::new(|row| row["archive"] = json!({}))),
        ("archive digest short", Box::new(|row| row["archive"]["realized_digest"] = json!("abc"))),
        ("diagnostic absent", Box::new(|row| { row.as_object_mut().unwrap().remove("diagnostic"); })),
        ("built with a diagnostic", Box::new(|row| row["diagnostic"] = json!({"failure_class": "compiler-error", "compiler_code": null, "text": null}))),
        ("compile failure without diagnostic", Box::new(|row| {
            row["outcome"] = json!("compile-failed");
            row["archive"] = Value::Null;
            row["completed_stages"] = json!(["preflight"]);
        })),
        ("compile failure without a compiler message", Box::new(|row| {
            row["outcome"] = json!("compile-failed");
            row["archive"] = Value::Null;
            row["completed_stages"] = json!(["preflight"]);
            row["diagnostic"] = json!({"failure_class": "build-interrupted", "compiler_code": null, "text": null});
        })),
        ("infrastructure with a compiler error", Box::new(|row| {
            row["outcome"] = json!("infrastructure");
            row["archive"] = Value::Null;
            row["diagnostic"] = json!({"failure_class": "linker-error", "compiler_code": null, "text": null});
        })),
        ("diagnostic text with a terminal sequence", Box::new(|row| {
            row["outcome"] = json!("compile-failed");
            row["archive"] = Value::Null;
            row["completed_stages"] = json!(["preflight"]);
            row["diagnostic"] = json!({"failure_class": "compiler-error", "compiler_code": "E0308", "text": "\u{1b}[31merror"});
        })),
        ("compiler code malformed", Box::new(|row| {
            row["outcome"] = json!("compile-failed");
            row["archive"] = Value::Null;
            row["completed_stages"] = json!(["preflight"]);
            row["diagnostic"] = json!({"failure_class": "compiler-error", "compiler_code": "e0308 ", "text": null});
        })),
    ];
    // The control: the unedited row loads.
    PostMergeRecord::parse(&record_v2(), "control").expect("the control validates");
    for (name, edit) in cases {
        let bytes = edited(&record_v2(), |value| edit(&mut value["builds"][0]));
        let error = refused(&bytes);
        assert!(error.contains("/builds/0"), "{name}: {error}");
    }
}

#[test]
fn a_version_one_row_refuses_version_two_fields() {
    let bytes = edited(&record_v1(), |value| value["builds"][0]["outcome"] = json!("built"));
    assert!(refused(&bytes).contains("unknown-field"), "{}", refused(&bytes));
    // And a version-2 record lacking them is refused, not read as version 1.
    let bytes = edited(&record_v1(), |value| value["schema_version"] = json!(2));
    assert!(refused(&bytes).contains("/builds/0/outcome"), "{}", refused(&bytes));
}

#[test]
fn the_plan_fields_are_all_present_or_all_null_with_a_reason() {
    let without_reason = edited(&record_v2(), |value| {
        value["plan_sha256"] = Value::Null;
        value["scope_attempt"] = Value::Null;
    });
    assert!(refused(&without_reason).contains("/plan_unavailable_reason"));
    let both = edited(&record_v2(), |value| value["plan_unavailable_reason"] = json!("scope-failed"));
    assert!(refused(&both).contains("/plan_unavailable_reason"));
    let absent = edited(&record_v2(), |value| {
        value.as_object_mut().unwrap().remove("plan_sha256");
    });
    assert!(refused(&absent).contains("/plan_sha256"));
    // A pre-planning failure: no plan, a located reason, and nothing observed.
    let admission = fixtures::admission();
    let record = fixtures::record_for(&admission, None);
    let text = record.to_canonical().expect("a no-plan record is valid");
    let loaded = PostMergeRecord::parse(text.as_bytes(), "no-plan").expect("reloads");
    assert_eq!(loaded.plan_unavailable_reason.as_deref(), Some("scope-failed"));
    assert!(loaded.cells.is_empty() && loaded.builds.is_empty());
    // A no-plan record that still claims cells is refused.
    let claims = edited(text.as_bytes(), |value| value["cells"] = edited_cells());
    assert!(refused(&claims).contains("/cells"), "{}", refused(&claims));
}

fn edited_cells() -> Value {
    let record: Value = serde_json::from_slice(&record_v2()).unwrap();
    record["cells"].clone()
}

#[test]
fn a_cell_named_twice_or_an_empty_failed_test_list_is_refused() {
    let twice = edited(&record_v2(), |value| {
        let first = value["cells"][0].clone();
        value["cells"].as_array_mut().unwrap().push(first);
    });
    assert!(refused(&twice).contains("more than once"));
    let empty = edited(&record_v2(), |value| value["cells"][0]["failed_tests"] = json!([]));
    assert!(refused(&empty).contains("/cells/0/failed_tests"));
    let mixed = edited(&record_v2(), |value| value["cells"][0]["failed_tests"] = json!(["alpha::ok", 3]));
    assert!(refused(&mixed).contains("/cells/0/failed_tests/1"));
}

// --- build-classification.json ------------------------------------------------------

#[test]
fn a_build_classification_round_trips_and_binds_its_outcome() {
    let built = fixtures::classification_built("alpha", "14cb953530ea2927", "ubuntu-latest", "build-alpha");
    let failed = fixtures::classification_compile_failed(
        "alpha",
        "14cb953530ea2927",
        "ubuntu-latest",
        "build-alpha",
        fixtures::compiler_error("E0425", "error[E0425]: cannot find value `x`"),
    );
    for classification in [&built, &failed] {
        let text = classification.to_canonical().expect("valid");
        assert_eq!(&BuildClassification::parse(text.as_bytes(), "c").expect("reloads"), classification);
    }
    let bad = [
        BuildClassification { stage: Some("compile".to_owned()), ..built.clone() },
        BuildClassification { archive: None, ..built.clone() },
        BuildClassification { outcome: "compatible-reuse".to_owned(), ..built.clone() },
        BuildClassification { stage: None, ..failed.clone() },
        BuildClassification { diagnostic: None, ..failed.clone() },
        BuildClassification { stage: Some("setup".to_owned()), ..failed.clone() },
    ];
    for (index, classification) in bad.iter().enumerate() {
        let value = classification.to_json();
        assert!(BuildClassification::from_value(&value).is_err(), "case {index} must be refused");
    }
}

#[test]
fn bounded_diagnostic_text_allows_only_newlines_and_tabs() {
    assert!(is_bounded_text("error: one\n\tnote: two"));
    assert!(!is_bounded_text(""));
    assert!(!is_bounded_text("a\u{1b}]8;;https://x\u{7}b"));
    assert!(!is_bounded_text("a\rb"));
    assert!(!is_bounded_text("\u{9b}31m"));
    assert!(!is_bounded_text(&"line\n".repeat(20)), "21 lines");
    assert!(is_bounded_text(&"line\n".repeat(19)));
    assert!(!is_bounded_text(&"x".repeat(4097)));
    assert!(is_bounded_text(&"é".repeat(2048)), "exactly 4096 bytes");
}

// --- the stored set and its index ---------------------------------------------------

#[test]
fn the_stored_set_round_trips_and_binds_the_admission_bytes() {
    let admission = fixtures::admission();
    let record = fixtures::record_for(&admission, Some(&"a".repeat(64)));
    let record_bytes = record.to_canonical().expect("valid").into_bytes();
    let manifest = fixtures::manifest(REPOSITORY_ID, &admission, fixtures::ADMISSION_V1, &record, &record_bytes);
    let manifest_bytes = manifest.to_canonical().expect("valid").into_bytes();
    assert_eq!(RunRecordManifest::load(&manifest_bytes).expect("reloads"), manifest);
    let start = fixtures::start(&manifest.binding);
    assert_eq!(RunRecordStart::load(start.to_canonical().unwrap().as_bytes()).unwrap(), start);
    let reference = fixtures::reference(&manifest.binding, &manifest_bytes);
    assert_eq!(RunRecordReference::load(reference.to_canonical().unwrap().as_bytes()).unwrap(), reference);
    assert_eq!(reference.manifest_sha256, biscuit_hash::sha256_hash_bytes(&manifest_bytes));

    // The admission member must be the binding's bytes, and a no-plan
    // manifest must say why.
    let mismatched = RunRecordManifest { admission: fixtures::manifest(REPOSITORY_ID, &admission, b"other", &record, &record_bytes).admission, ..manifest.clone() };
    assert!(RunRecordManifest::from_value(&mismatched.to_json()).is_err());
    let no_reason = RunRecordManifest { plan_sha256: None, ..manifest.clone() };
    assert!(RunRecordManifest::from_value(&no_reason.to_json()).is_err());
    let mut absent = manifest.to_json();
    if let evidence_client::canonical::Json::Object(object) = &mut absent {
        *object = object.without("plan_sha256");
    }
    assert!(RunRecordManifest::from_value(&absent).is_err(), "absent is not null");
}

#[test]
fn run_record_keys_are_exact_and_reject_ambiguous_segments() {
    let keys = Keys::new(&RepositoryContext::rusty_biscuit());
    let head = ObjectId("2".repeat(40));
    assert_eq!(keys.run_member(900, 1, "admission.json").unwrap().0, "rb/runs/900/1/admission.json");
    assert_eq!(keys.run_member(900, 2, "manifest.json").unwrap().0, "rb/runs/900/2/manifest.json");
    let entry = keys.run_index(&head, 900, 1, "ref.json").unwrap();
    assert_eq!(entry.0, format!("rb/runs/by-head/{}/900/1/ref.json", head.0));
    assert_eq!(keys.parse_run_index(&entry), Some((head.clone(), 900, 1, "ref.json".to_owned())));
    assert_eq!(keys.run_index_prefix(None).unwrap().0, "rb/runs/by-head/");
    assert_eq!(keys.run_index_prefix(Some(&head)).unwrap().0, format!("rb/runs/by-head/{}/", head.0));
    assert_eq!(
        keys.anchor_certification("wsl2-ubuntu", &"c".repeat(64), &"d".repeat(64)).unwrap().0,
        format!("rb/runs/anchor-certifications/wsl2-ubuntu/{}/{}.json", "c".repeat(64), "d".repeat(64))
    );
    assert!(keys.run_member(0, 1, "admission.json").is_err());
    assert!(keys.run_member(900, 0, "admission.json").is_err());
    assert!(keys.run_member(900, 1, "binding.json").is_err());
    assert!(keys.run_index(&ObjectId("2".repeat(12)), 900, 1, "ref.json").is_err());
    assert!(keys.run_index(&head, 900, 1, "manifest.json").is_err());
    assert!(keys.anchor_certification("wsl2-ubuntu", "short", &"d".repeat(64)).is_err());
    for spelled in [
        format!("rb/runs/by-head/{}/0900/1/ref.json", head.0),
        format!("rb/runs/by-head/{}/900/1/ref.json/extra", head.0),
        format!("rb/runs/by-head/{}/900/1/other.json", head.0),
        "rb/runs/900/1/audit/x.json".to_owned(),
        format!("other/runs/by-head/{}/900/1/ref.json", head.0),
    ] {
        assert_eq!(keys.parse_run_index(&ObjectKey(spelled.clone())), None, "{spelled}");
    }
}

// --- receipts -----------------------------------------------------------------------

#[test]
fn a_run_record_receipt_states_exactly_what_was_stored() {
    let admission = fixtures::admission();
    let complete = fixtures::receipt_complete(REPOSITORY_ID, &admission, &"e".repeat(64));
    assert_eq!(RunRecordReceipt::load(complete.to_canonical().unwrap().as_bytes()).unwrap(), complete);

    let mut incomplete = complete.clone();
    incomplete.state = "incomplete".to_owned();
    incomplete.members[5].state = "missing".to_owned();
    incomplete.members[5].sha256 = None;
    incomplete.members[5].reason = Some("the write was refused".to_owned());
    RunRecordReceipt::from_value(&incomplete.to_json()).expect("an incomplete receipt is valid");
    // Complete while a member is missing, or incomplete with nothing missing.
    assert!(RunRecordReceipt::from_value(&RunRecordReceipt { state: "complete".to_owned(), ..incomplete.clone() }.to_json()).is_err());
    assert!(RunRecordReceipt::from_value(&RunRecordReceipt { state: "incomplete".to_owned(), ..complete.clone() }.to_json()).is_err());
    // Only the plan may be absent, and members are accounted for in order.
    let mut absent = complete.clone();
    absent.members[1].state = "absent".to_owned();
    absent.members[1].sha256 = None;
    absent.members[1].reason = Some("x".to_owned());
    assert!(RunRecordReceipt::from_value(&absent.to_json()).is_err());
    let mut reordered = complete.clone();
    reordered.members.swap(0, 1);
    assert!(RunRecordReceipt::from_value(&reordered.to_json()).is_err());
    // A cancellation before admission: no head, and a reason.
    let not_admitted = RunRecordReceipt {
        state: "not-admitted".to_owned(),
        admitted_head: None,
        reasons: vec!["the run uploaded no admission".to_owned()],
        members: complete
            .members
            .iter()
            .map(|member| evidence_client::run_records::contracts::MemberReceipt {
                state: "missing".to_owned(),
                sha256: None,
                reason: Some("nothing was admitted".to_owned()),
                ..member.clone()
            })
            .collect(),
        ..complete.clone()
    };
    RunRecordReceipt::from_value(&not_admitted.to_json()).expect("a not-admitted receipt is valid");
    assert!(RunRecordReceipt::from_value(&RunRecordReceipt { reasons: Vec::new(), ..not_admitted }.to_json()).is_err());
}

#[test]
fn an_ingestion_source_attributes_only_its_own_main_scoped_run() {
    let admission = fixtures::admission();
    let source = fixtures::ingestion_source(REPOSITORY_ID, &admission, 5_000);
    let loaded = IngestionSource::load(source.to_canonical().unwrap().as_bytes()).expect("valid");
    assert_eq!(loaded, source);
    loaded.attribute(REPOSITORY_ID, 5_000, 1).expect("attributed");

    assert!(source.attribute(REPOSITORY_ID + 1, 5_000, 1).is_err(), "another repository");
    assert!(source.attribute(REPOSITORY_ID, 5_001, 1).is_err(), "another ingestion run");
    assert!(source.attribute(REPOSITORY_ID, 5_000, 2).is_err(), "another ingestion attempt");
    let branch = IngestionSource { source: evidence_client::run_records::contracts::SourceRun { head_branch: "feature".to_owned(), ..source.source.clone() }, ..source.clone() };
    assert!(branch.attribute(REPOSITORY_ID, 5_000, 1).is_err(), "not main");
    let unknown = IngestionSource { mode: "unknown".to_owned(), mode_proof: None, ..source.clone() };
    IngestionSource::from_value(&unknown.to_json()).expect("an unknown mode is a valid receipt");
    assert!(unknown.attribute(REPOSITORY_ID, 5_000, 1).is_err(), "an unproved mode is unattributed");

    // The mode's proof is null exactly when the mode is unknown, and pairs with the event.
    assert!(IngestionSource::from_value(&IngestionSource { mode_proof: None, ..source.clone() }.to_json()).is_err());
    assert!(IngestionSource::from_value(&IngestionSource { mode: "recheck".to_owned(), ..source.clone() }.to_json()).is_err());
    assert!(
        IngestionSource::from_value(&IngestionSource { admission_state: "absent".to_owned(), admitted_head: None, ..source.clone() }.to_json()).is_err(),
        "an absent admission cannot prove the mode"
    );
}
