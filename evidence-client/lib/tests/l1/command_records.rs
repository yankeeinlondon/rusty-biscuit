//! L1: the version-4 note collection and its command records
//! (`contracts::parse_note_collection`, `CommandRecord`), one edit of a valid
//! note per case. `scripts/ci/test_schema.py` covers the same list shapes for
//! the Python reader.

use evidence_client::canonical::Json;
use evidence_client::contracts::{
    COLLECTION_SIZE_LIMIT, COMMAND_COLLECTION_SCHEMA_VERSION, COMMAND_COLLECTION_SIZE_LIMIT, CellRecord,
    CommandObservation, CommandObservationBody, CommandRecord, Document, parse_collection, parse_note_collection,
};
use serde_json::{Value, json};

use crate::attempt_proofs::proof_of;

const RECORD: &[u8] = include_bytes!("../../../tests/fixtures/robustness/command-record.json");
const MEMBER: &str = "status.json";

/// A valid record: the frozen command observation of `package`, its proof,
/// and one member.
pub(crate) fn record_with(edit: impl FnOnce(&mut CommandObservationBody)) -> CommandRecord {
    let held = CellRecord::load(RECORD).expect("the frozen command record");
    let original = &held.command_groups()[0].observations()[0];
    let mut proof = proof_of(&held, original.id());
    let mut body = original.body().clone();
    edit(&mut body);
    proof.binding.cell.package.clone_from(&body.package);
    proof.binding.cell.environment.clone_from(&body.environment);
    proof.binding.head.clone_from(&body.head);
    proof.binding.tree.clone_from(&body.tree);
    CommandRecord {
        observation: CommandObservation::new(body).expect("a valid observation"),
        proof,
        members: [(MEMBER.to_owned(), "{\"result\": \"success\"}\n".to_owned())].into(),
    }
}

fn value(json: &Json) -> Value {
    serde_json::from_str(&evidence_client::canonical::canonical(json)).expect("JSON")
}

/// Three records of one head, in ID order, in a note with no test
/// observation.
fn note() -> Value {
    let mut records: Vec<CommandRecord> =
        ["alpha", "beta", "gamma"].map(|package| record_with(|body| body.package = package.to_owned())).into();
    records.sort_by(|left, right| left.observation.id().cmp(right.observation.id()));
    let body = records[0].observation.body().clone();
    json!({
        "schema_version": 4, "environment": body.environment, "head": body.head, "tree": body.tree,
        "observations": [],
        "commands": records.iter().map(|record| value(&record.to_json())).collect::<Vec<_>>(),
    })
}

fn located(bytes: &[u8]) -> Vec<(String, String)> {
    parse_note_collection(bytes, COMMAND_COLLECTION_SIZE_LIMIT)
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|problem| (problem.code, problem.pointer))
        .collect()
}

#[track_caller]
fn refused(edit: impl FnOnce(&mut Value), expected: &[(&str, &str)]) {
    let mut edited = note();
    edit(&mut edited);
    let expected: Vec<(String, String)> =
        expected.iter().map(|(code, pointer)| ((*code).to_owned(), (*pointer).to_owned())).collect();
    assert_eq!(located(edited.to_string().as_bytes()), expected);
}

#[test]
fn a_note_reads_as_its_version_3_collection_and_its_records() {
    let note = note();
    let (collection, commands) =
        parse_note_collection(note.to_string().as_bytes(), COMMAND_COLLECTION_SIZE_LIMIT).expect("the control");
    let mut plain = note.clone();
    plain.as_object_mut().expect("object").remove("commands");
    plain["schema_version"] = json!(3);
    let plain = parse_collection(plain.to_string().as_bytes(), COLLECTION_SIZE_LIMIT).expect("a version-3 collection");
    assert_eq!(collection.canonical(), plain.canonical());
    assert_eq!(collection.collection_id(), plain.collection_id());
    let written: Vec<Value> = commands.iter().map(|record| value(&record.to_json())).collect();
    assert_eq!(json!(written), note["commands"], "a record is written as it was read");
}

#[test]
fn a_note_may_hold_no_command() {
    let mut empty = note();
    empty["commands"] = json!([]);
    let (_, commands) =
        parse_note_collection(empty.to_string().as_bytes(), COMMAND_COLLECTION_SIZE_LIMIT).expect("an empty list is valid");
    assert!(commands.is_empty());
}

#[test]
fn commands_that_are_not_a_list_are_refused() {
    refused(|note| drop(note.as_object_mut().unwrap().remove("commands")), &[("malformed-receipt", "/commands")]);
    for bad in [json!(null), json!({}), json!("commands"), json!(7)] {
        refused(|note| note["commands"] = bad, &[("malformed-receipt", "/commands")]);
    }
}

#[test]
fn a_bad_record_is_refused_at_its_own_location() {
    refused(|note| note["commands"][1] = json!(null), &[("invalid-field", "/commands/1")]);
    refused(
        |note| note["commands"] = json!([null, 7]),
        &[("invalid-field", "/commands/0"), ("invalid-field", "/commands/1")],
    );
    refused(|note| note["commands"][2]["note"] = json!("x"), &[("unknown-field", "/commands/2/note")]);
    for member in ["observation", "proof", "members"] {
        let at = format!("/commands/1/{member}");
        refused(
            |note| drop(note["commands"][1].as_object_mut().unwrap().remove(member)),
            &[("missing-field", at.as_str())],
        );
        refused(|note| note["commands"][1][member] = json!(null), &[("null-field", at.as_str())]);
        refused(|note| note["commands"][1][member] = json!([]), &[("invalid-field", at.as_str())]);
    }
    refused(|note| note["commands"][1]["members"] = json!({}), &[("invalid-field", "/commands/1/members")]);
    refused(|note| note["commands"][1]["members"]["b"] = json!(7), &[("invalid-field", "/commands/1/members/b")]);
    refused(|note| note["commands"][1]["members"][""] = json!("x"), &[("invalid-field", "/commands/1/members/")]);
}

#[test]
fn a_problem_inside_a_document_of_a_record_is_located_through_it() {
    refused(
        |note| note["commands"][2]["observation"]["schema_version"] = json!(9),
        &[("incompatible-version", "/commands/2/observation/schema_version")],
    );
    refused(
        |note| note["commands"][2]["observation"]["outcome"] = json!("fail"),
        &[("observation-id-mismatch", "/commands/2/observation/observation_id")],
    );
    refused(
        |note| note["commands"][2]["observation"]["repository_id"] = json!(1.0),
        &[("invalid-field", "/commands/2/observation/repository_id")],
    );
    refused(
        |note| note["commands"][2]["proof"]["checkout"]["isolation"] = json!("none"),
        &[("invalid-field", "/commands/2/proof/checkout/isolation")],
    );
}

#[test]
fn a_record_belongs_to_its_note_and_its_proof_to_its_observation() {
    let other = "9".repeat(40);
    for name in ["environment", "head", "tree"] {
        let changed = if name == "environment" { "windows-latest".to_owned() } else { other.clone() };
        let at: Vec<String> = (0..3).map(|index| format!("/commands/{index}/observation/{name}")).collect();
        let expected: Vec<(&str, &str)> = at.iter().map(|at| ("invalid-field", at.as_str())).collect();
        refused(|note| note[name] = json!(changed), &expected);
    }
    for (pointer, changed) in [
        ("/commands/1/proof/binding/cell/package", json!("delta")),
        ("/commands/1/proof/binding/cell/environment", json!("windows-latest")),
        ("/commands/1/proof/binding/cell/gate", json!("L1")),
        ("/commands/1/proof/binding/head", json!(other)),
        ("/commands/1/proof/binding/tree", json!(other)),
        ("/commands/1/proof/binding/original/run/run_id", json!("another-run")),
    ] {
        refused(
            |note| *note.pointer_mut(pointer).expect("the fixture has it") = changed,
            &[("invalid-field", "/commands/1/proof/binding")],
        );
    }
}

#[test]
fn records_are_in_id_order_and_unique() {
    refused(
        |note| note["commands"].as_array_mut().unwrap().swap(0, 1),
        &[("malformed-receipt", "/commands/1/observation/observation_id")],
    );
    refused(
        |note| {
            let commands = note["commands"].as_array_mut().unwrap();
            commands[1] = commands[0].clone();
        },
        &[("malformed-receipt", "/commands/1/observation/observation_id")],
    );
}

#[test]
fn the_collection_around_the_records_is_held_to_version_3() {
    refused(|note| note["observations"] = json!(null), &[("malformed-receipt", "/observations")]);
    refused(|note| note["notes"] = json!([]), &[("malformed-receipt", "/notes")]);
    refused(
        |note| {
            note["observations"] = json!([7]);
            note["commands"][0] = json!(null);
        },
        &[("malformed-receipt", "/observations/0"), ("invalid-field", "/commands/0")],
    );
}

#[test]
fn neither_generation_reads_the_other() {
    for version in [json!(3), json!(5), json!(4.0), json!("4"), json!(true), json!(null)] {
        refused(|note| note["schema_version"] = version, &[("unknown-schema-version", "/schema_version")]);
    }
    refused(
        |note| drop(note.as_object_mut().unwrap().remove("schema_version")),
        &[("malformed-receipt", "/schema_version")],
    );
    let problems = parse_collection(note().to_string().as_bytes(), COMMAND_COLLECTION_SIZE_LIMIT).expect_err("version 4");
    assert_eq!(problems[0].message, "unknown-schema-version: collection is version 4, this tool reads 3");
}

#[test]
fn a_note_is_loaded_strictly_and_within_its_limit() {
    let text = note().to_string();
    assert_eq!(located(text.as_bytes()), []);
    let member = r#"{\"result\": \"success\"}\n"#;
    assert!(text.contains(member), "{text}");
    let cases: [(&str, Vec<u8>, &str, &str); 7] = [
        ("duplicate key", format!("{},\"commands\":[]}}", &text[..text.len() - 1]).into(), "duplicate-key", "/commands"),
        ("trailing content", format!("{text}{{}}").into(), "trailing-content", ""),
        ("not an object", b"[]".to_vec(), "malformed-receipt", ""),
        ("NaN", text.replacen("\"schema_version\":4", "\"schema_version\":NaN", 1).into(), "nonfinite-number", "/schema_version"),
        ("lone surrogate", text.replacen(member, "\\ud800", 1).into(), "invalid-field", "/commands/0/members/status.json"),
        ("not UTF-8", [&b"{\"schema_version\":4,\"\xff\":1}"[..]].concat(), "invalid-utf8", ""),
        ("over the limit", [text.as_bytes(), &vec![b' '; COMMAND_COLLECTION_SIZE_LIMIT]].concat(), "document-too-large", ""),
    ];
    for (name, bytes, code, pointer) in cases {
        assert_eq!(located(&bytes), [(code.to_owned(), pointer.to_owned())], "{name}");
    }
}

#[test]
fn the_generation_and_its_limit_are_the_contract_artifacts() {
    let contract: Value =
        serde_json::from_str(include_str!("../../../../.github/ci/schemas/contract.json")).expect("JSON");
    let shipped = &contract["receipt"]["command_collection"];
    assert_eq!(shipped["schema_version"], json!(COMMAND_COLLECTION_SCHEMA_VERSION));
    assert_eq!(shipped["size_limit"], json!(COMMAND_COLLECTION_SIZE_LIMIT));
    let keys = |value: &Value| value.as_object().expect("object").keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&shipped["document"]), keys(&note()));
    assert_eq!(keys(&shipped["record"]), keys(&note()["commands"][0]));
}
