//! L1: the `ci-evidence-advisory` writer and its strict reader. Each reader
//! case is one edit to a valid document, refused at its own location.

use std::collections::BTreeMap;

use evidence_client::canonical::{Json, canonical, load_strict};
use evidence_client::git_inputs::ObjectId;
use evidence_client::qualification::{
    Advisory, AdvisoryBinding, CommandCandidates, ConsultedInboxRef, ConsultedVersion, Outcome, Plan, SourceOutage,
    SourceState, advisory_document, decide_with,
};
use evidence_client::storage::{ETag, ObjectKey};
use evidence_client::{EvidenceError, RepositoryContext, Scope, VerificationRequest, VerificationResult};
use serde_json::{Value, json};

use crate::common::{Commits, ready};

const HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const SOURCE: &str = "advisory.json";

fn plan() -> Plan {
    Plan::from_bytes(
        include_bytes!("../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"),
        "plan.json",
    )
    .expect("a valid plan")
}

fn binding() -> AdvisoryBinding {
    AdvisoryBinding { plan_sha256: "a".repeat(64), head: ObjectId(HEAD.to_owned()) }
}

/// An evaluation of every requirement of the fixture plan with no evidence,
/// after reading one present and one absent index and one inbox ref.
fn result() -> VerificationResult {
    let request = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, ObjectId(HEAD.to_owned()), plan())
        .expect("request");
    let git = Commits(BTreeMap::from([(HEAD.to_owned(), ("c".repeat(40), Vec::new()))]));
    let mut result = ready(decide_with(&request, &[], &CommandCandidates::default(), &git, &crate::qualification::NoteAvailabilityNone))
        .expect("decides");
    result.rounds = 2;
    result.consulted = vec![
        ConsultedVersion { key: ObjectKey("rb/main/alpha/a.json".into()), etag: Some(ETag("\"v2\"".into())) },
        ConsultedVersion { key: ObjectKey("rb/main/alpha/b.json".into()), etag: None },
    ];
    result.consulted_inbox =
        vec![ConsultedInboxRef { reference: "refs/ci-inbox/branch/x".into(), commit: ObjectId("d".repeat(40)) }];
    result.availability.durable = SourceState::Unavailable(SourceOutage::ReadFailed);
    result
}

fn document() -> Value {
    let written = advisory_document(&result(), &plan(), binding()).expect("writes");
    serde_json::from_str(&canonical(&written)).expect("JSON")
}

fn read(bytes: &[u8]) -> Result<Advisory, EvidenceError> {
    Advisory::from_bytes(bytes, SOURCE, &plan(), &binding())
}

fn refused(document: &Value, pointer: &str) -> String {
    match read(document.to_string().as_bytes()) {
        Err(EvidenceError::InvalidInput(message)) => {
            assert!(message.starts_with(&format!("{SOURCE}: ")), "{message}");
            assert!(message.contains(&format!("{pointer}: invalid-advisory: ")), "{pointer}: {message}");
            message
        }
        other => panic!("expected {pointer} to be refused, got {other:?}"),
    }
}

fn edited(edit: impl FnOnce(&mut Value)) -> Value {
    let mut document = document();
    edit(&mut document);
    document
}

#[test]
fn an_advisory_round_trips_with_one_typed_outcome_per_requirement() {
    let document = document();
    assert_eq!(document["kind"], "ci-evidence-advisory");
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["sources"]["durable"], json!({"state": "unavailable", "reason": "read-failed"}));
    assert_eq!(document["sources"]["inbox"], json!({"state": "available", "reason": null}));
    assert_eq!(document["consulted"]["indexes"][1], json!({"key": "rb/main/alpha/b.json", "etag": null}));
    let outcomes = document["outcomes"].as_array().unwrap();
    let read_plan = plan();
    let evidence_client::qualification::ReportingFacts::Known(reporting) = read_plan.reporting() else { panic!("version 11") };
    let reporting_only = reporting.requirements().iter().filter(|row| read_plan.cell(&row.cell).is_none()).count();
    assert_eq!(outcomes.len(), read_plan.cells().len() + reporting_only, "{outcomes:?}");
    assert!(outcomes.iter().any(|outcome| outcome["dispatch"] == false), "reporting-only requirements are reported");
    let advisory = read(document.to_string().as_bytes()).expect("reads its own output");
    assert_eq!(advisory, Advisory::from_result(&result(), &plan(), binding()).unwrap());
    assert!(advisory.outcomes.iter().all(|outcome| outcome.outcome != Outcome::Passed));
}

#[test]
fn empty_consulted_lists_are_a_statement() {
    let document = edited(|document| {
        document["consulted"] = json!({"indexes": [], "inbox": []});
    });
    let advisory = read(document.to_string().as_bytes()).expect("reads");
    assert!(advisory.consulted.is_empty() && advisory.consulted_inbox.is_empty());
}

#[test]
fn every_root_field_is_required_and_no_other_is_admitted() {
    for field in ["kind", "schema_version", "plan_sha256", "head", "scope", "rounds", "sources", "consulted", "outcomes"] {
        refused(&edited(|document| { document.as_object_mut().unwrap().remove(field); }), &format!("/{field}"));
    }
    let message = refused(&edited(|document| document["extra"] = json!(1)), "");
    assert!(message.contains("unknown field \"extra\""), "{message}");
}

#[test]
fn an_advisory_is_bound_to_its_plan_bytes_and_head() {
    refused(&edited(|document| document["head"] = json!("e".repeat(40))), "/head");
    refused(&edited(|document| document["plan_sha256"] = json!("f".repeat(64))), "/plan_sha256");
    refused(&edited(|document| document["kind"] = json!("ci-evidence-decision")), "/kind");
    refused(&edited(|document| document["schema_version"] = json!("1")), "/schema_version");
    refused(&edited(|document| document["scope"] = json!("prs/007")), "/scope");
    refused(&edited(|document| document["rounds"] = json!(4)), "/rounds");
}

#[test]
fn a_source_state_and_its_reason_agree() {
    refused(&edited(|document| document["sources"]["durable"]["reason"] = Value::Null), "/sources/durable/reason");
    refused(&edited(|document| document["sources"]["durable"]["reason"] = json!("disk on fire")), "/sources/durable/reason");
    refused(&edited(|document| document["sources"]["inbox"]["reason"] = json!("read-failed")), "/sources/inbox/reason");
    refused(&edited(|document| document["sources"]["inbox"]["state"] = json!("maybe")), "/sources/inbox/state");
    refused(&edited(|document| { document["sources"].as_object_mut().unwrap().remove("inbox"); }), "/sources/inbox");
    refused(&edited(|document| document["sources"]["inbox"] = Value::Null), "/sources/inbox");
}

#[test]
fn a_missing_index_is_an_explicit_null_etag() {
    refused(&edited(|document| { document["consulted"]["indexes"][1].as_object_mut().unwrap().remove("etag"); }), "/consulted/indexes/1/etag");
    refused(&edited(|document| document["consulted"]["indexes"][1]["etag"] = json!(7)), "/consulted/indexes/1/etag");
    refused(&edited(|document| document["consulted"]["indexes"][0]["etag"] = json!("\"v2\" ; x")), "/consulted/indexes/0/etag");
    refused(&edited(|document| document["consulted"]["indexes"][0]["key"] = json!("rb/../secret")), "/consulted/indexes/0/key");
}

#[test]
fn consulted_keys_and_refs_are_sorted_and_unique() {
    let duplicate = edited(|document| {
        let first = document["consulted"]["indexes"][0].clone();
        document["consulted"]["indexes"][1] = first;
    });
    assert!(refused(&duplicate, "/consulted/indexes").contains("twice"));
    let reversed = edited(|document| {
        let indexes = document["consulted"]["indexes"].as_array_mut().unwrap();
        indexes.reverse();
    });
    assert!(refused(&reversed, "/consulted/indexes").contains("sorted"));
    let duplicate = edited(|document| {
        let first = document["consulted"]["inbox"][0].clone();
        document["consulted"]["inbox"].as_array_mut().unwrap().push(first);
    });
    assert!(refused(&duplicate, "/consulted/inbox").contains("twice"));
    refused(&edited(|document| document["consulted"]["inbox"][0]["ref"] = json!("heads/x")), "/consulted/inbox/0/ref");
    refused(&edited(|document| document["consulted"]["inbox"][0]["commit"] = json!("D".repeat(40))), "/consulted/inbox/0/commit");
}

#[test]
fn each_list_refuses_absence_null_a_wrong_type_and_wrong_members() {
    for (parent, name) in [("consulted", "indexes"), ("consulted", "inbox"), ("", "outcomes")] {
        let at = if parent.is_empty() { format!("/{name}") } else { format!("/{parent}/{name}") };
        fn list<'a>(document: &'a mut Value, parent: &str, name: &str) -> &'a mut Value {
            if parent.is_empty() { &mut document[name] } else { &mut document[parent][name] }
        }
        refused(&edited(|document| {
            let owner = if parent.is_empty() { document.as_object_mut() } else { document[parent].as_object_mut() };
            owner.unwrap().remove(name);
        }), &at);
        refused(&edited(|document| *list(document, parent, name) = Value::Null), &at);
        refused(&edited(|document| *list(document, parent, name) = json!("all of them")), &at);
        refused(&edited(|document| list(document, parent, name)[0] = json!(1)), &format!("{at}/0"));
        let all_wrong = edited(|document| {
            let length = list(document, parent, name).as_array().unwrap().len();
            *list(document, parent, name) = json!(vec![1; length.max(2)]);
        });
        let message = refused(&all_wrong, &format!("{at}/0"));
        assert!(message.contains(&format!("{at}/1: ")), "every wrong member is located: {message}");
    }
    let message = refused(&edited(|document| document["outcomes"] = json!([])), "/outcomes");
    assert!(message.contains("omits the requirement"), "{message}");
}

#[test]
fn outcomes_are_exactly_the_plans_requirements_in_order() {
    let omitted = edited(|document| { document["outcomes"].as_array_mut().unwrap().pop(); });
    assert!(refused(&omitted, "/outcomes").contains("omits the requirement"));
    let unexpected = edited(|document| document["outcomes"][0]["package"] = json!("zeta"));
    assert!(refused(&unexpected, "/outcomes/0").contains("no requirement of the plan"));
    let duplicate = edited(|document| {
        let first = document["outcomes"][0].clone();
        document["outcomes"][1] = first;
    });
    assert!(refused(&duplicate, "/outcomes/1").contains("twice"));
    refused(&edited(|document| document["outcomes"][0]["dispatch"] = json!(false)), "/outcomes/0/dispatch");
    refused(&edited(|document| document["outcomes"][0]["dispatch"] = json!("yes")), "/outcomes/0/dispatch");
    let swapped = edited(|document| document["outcomes"].as_array_mut().unwrap().swap(0, 1));
    assert!(refused(&swapped, "/outcomes").contains("plan order"));
    refused(&edited(|document| document["outcomes"][0]["outcome"] = json!("skipped")), "/outcomes/0/outcome");
    refused(&edited(|document| document["outcomes"][0]["environment"] = json!("plan9")), "/outcomes/0/environment");
    refused(&edited(|document| document["outcomes"][0]["reason"] = Value::Null), "/outcomes/0/reason");
    refused(&edited(|document| document["outcomes"][0]["reason"] = json!("Some prose: /Users/x")), "/outcomes/0/reason");
    let passed = edited(|document| {
        document["outcomes"][0]["outcome"] = json!("passed");
    });
    refused(&passed, "/outcomes/0/reason");
    refused(&edited(|document| { document["outcomes"][0].as_object_mut().unwrap().remove("reason"); }), "/outcomes/0/reason");
}

#[test]
fn the_reader_is_strict_json() {
    let text = document().to_string();
    let duplicated = text.replacen("{", r#"{"rounds":2,"#, 1);
    assert!(matches!(read(duplicated.as_bytes()), Err(EvidenceError::InvalidInput(message)) if message.starts_with(SOURCE)));
    assert!(read(format!("{text} {{}}").as_bytes()).is_err());
    assert!(read(text.replace("\"rounds\":2", "\"rounds\":2.0").as_bytes()).is_err());
    assert!(load_strict(text.as_bytes(), usize::MAX).is_ok());
}

#[test]
fn only_a_version_11_evaluation_of_the_bound_head_is_written() {
    let mut other = result();
    other.head = Some(ObjectId("e".repeat(40)));
    assert!(matches!(advisory_document(&other, &plan(), binding()), Err(EvidenceError::InvalidInput(_))));
    let mut partial = result();
    partial.outcomes.pop();
    assert!(matches!(advisory_document(&partial, &plan(), binding()), Err(EvidenceError::InvalidInput(_))));
    let mut unsafe_ref = result();
    unsafe_ref.consulted_inbox[0].reference = "refs/../x".into();
    assert!(matches!(advisory_document(&unsafe_ref, &plan(), binding()), Err(EvidenceError::InvalidInput(_))));
    let v10 = Plan::from_bytes(json!({"schema_version": 10, "cells": []}).to_string().as_bytes(), "plan.json").expect("plan");
    assert!(matches!(advisory_document(&result(), &v10, binding()), Err(EvidenceError::InvalidInput(_))));
    let _: Json = advisory_document(&result(), &plan(), binding()).expect("the control writes");
}

/// `ci-rollup summarize` reads advisories with its own loader; both readers
/// accept this one shared fixture, bound to the plan bytes it names, so their
/// contracts cannot drift apart.
#[test]
fn the_shared_rollup_fixture_reads_against_its_plan() {
    const PLAN: &[u8] = include_bytes!("../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json");
    const FIXTURE: &[u8] =
        include_bytes!("../../../../scripts/ci/fixtures/ci-evidence-advisory/advisory-v11-reporting.json");
    let bound = AdvisoryBinding { plan_sha256: biscuit_hash::sha256_hash_bytes(PLAN), head: ObjectId(HEAD.to_owned()) };
    let advisory = Advisory::from_bytes(FIXTURE, SOURCE, &plan(), &bound).expect("the shared fixture reads");
    let outcomes: Vec<Outcome> = advisory.outcomes.iter().map(|outcome| outcome.outcome).collect();
    for expected in
        [Outcome::Passed, Outcome::Failed, Outcome::Conflict, Outcome::Unproved, Outcome::Unavailable, Outcome::AcceptedGap]
    {
        assert!(outcomes.contains(&expected), "the fixture exercises {expected:?}");
    }
    assert_eq!(advisory.availability.inbox, SourceState::Unavailable(SourceOutage::ReadFailed));
}
