//! L1: durable coverage certifications. An advance keeps each certification
//! it publishes or replaces under its digests, and a plan's citation is
//! verified against that claim after the anchor pointer moves. Built on the
//! `anchors` world (conditional in-memory store, scripted Git history).

use std::sync::Arc;

use evidence_client::anchors::{
    AdvanceOutcome, AdvanceReport, AdvanceRefusal, AnchorAdvance, CitationSource, CitationUnverified,
    CitedCertification, CoverageCitation, EnvironmentPolicy, InterruptionKind, RunFacts, VerifiedCitation,
    certification_document,
};
use evidence_client::canonical::{canonical, identity, load_strict};
use evidence_client::contracts::{AnchorEnvelope, Document};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::Keys;
use evidence_client::{EvidenceError, EvidenceClient};
use serde_json::json;

use crate::anchors::{
    ANCHOR_KEY, ENV, World, certified_run, commit, context, history, id, lossless, policy, sha256, tree, world,
    world_over,
};
use crate::common::memory::{Fault, Op};
use crate::common::ready;

const HISTORY_PREFIX: &str = "rb/runs/anchor-certifications/";

fn advance(world: &World, request: &AnchorAdvance) -> Result<AdvanceReport, EvidenceError> {
    ready(world.client.advance_anchor(request))
}

/// The `(certification_sha256, plan_sha256)` the run's envelope would carry.
fn digests(request: &AnchorAdvance) -> (String, String) {
    (sha256(&request.certification), sha256(&request.plan))
}

fn history_key(certification_sha256: &str, plan_sha256: &str) -> String {
    Keys::new(&context()).anchor_certification(ENV, certification_sha256, plan_sha256).expect("a key").0
}

fn plan_key(plan_sha256: &str) -> String {
    Keys::new(&context()).plan(plan_sha256).expect("a key").0
}

/// A plan's citation of `(certification_sha256, plan_sha256)` for [`ENV`].
fn citation(certification_sha256: &str, plan_sha256: &str) -> CoverageCitation {
    let plan = lossless(&json!({"coverage_anchors": [{
        "environment": ENV, "mode": "incremental",
        "source": {"kind": "nightly-certified", "certification_sha256": certification_sha256, "plan_sha256": plan_sha256},
    }]}));
    CoverageCitation::from_plan(&plan, ENV).expect("valid").expect("a citation")
}

fn cite(client: &EvidenceClient, citation: &CoverageCitation, head: u8) -> CitedCertification {
    ready(client.cited_certification(citation, &policy(), &id(head)))
}

fn verified(result: CitedCertification) -> VerifiedCitation {
    match result {
        CitedCertification::Verified(verified) => *verified,
        other => panic!("not verified: {other:?}"),
    }
}

fn unverified(result: CitedCertification) -> CitationUnverified {
    match result {
        CitedCertification::Unverified(reason) => reason,
        other => panic!("not unverified: {other:?}"),
    }
}

// --- Writing ----------------------------------------------------------------

#[test]
fn moving_the_pointer_keeps_every_certification_verifiable() {
    let world = world();
    let first = certified_run(&world, 1);
    let second = certified_run(&world, 2);
    let report = advance(&world, &first).expect("advances");
    assert!(matches!(report.outcome, AdvanceOutcome::Created { .. }));
    assert_eq!(report.history, Vec::new());
    let report = advance(&world, &second).expect("advances");
    assert!(matches!(report.outcome, AdvanceOutcome::Advanced { previous: Some(_), .. }));
    assert_eq!(report.history, Vec::new());

    let (first_cert, first_plan) = digests(&first);
    let (second_cert, second_plan) = digests(&second);
    assert_eq!(world.store.bytes(&history_key(&first_cert, &first_plan)).as_deref(), Some(&first.certification[..]));
    assert_eq!(world.store.bytes(&history_key(&second_cert, &second_plan)).as_deref(), Some(&second.certification[..]));

    let found = verified(cite(&world.client, &citation(&first_cert, &first_plan), 3));
    assert_eq!(found.source, CitationSource::Durable);
    assert_eq!(found.certification.head, commit(1));
    assert_eq!(found.covered_cells().len(), 1);
    assert_eq!(found.covered_cells()[0].package, "alpha");
}

#[test]
fn a_replaced_pointer_without_history_is_preserved_before_the_write() {
    // An anchor written before history was kept: only the pointer holds c1.
    let world = world();
    let first = certified_run(&world, 1);
    advance(&world, &first).expect("advances");
    let (first_cert, first_plan) = digests(&first);
    world.store.with(|objects| objects.remove(&history_key(&first_cert, &first_plan)));

    let second = certified_run(&world, 2);
    let report = advance(&world, &second).expect("advances");
    assert!(matches!(report.outcome, AdvanceOutcome::Advanced { .. }));
    assert_eq!(world.store.bytes(&history_key(&first_cert, &first_plan)).as_deref(), Some(&first.certification[..]));
    let calls = world.store.calls();
    let preserved = calls.iter().position(|(op, key)| *op == Op::PutCreate && *key == history_key(&first_cert, &first_plan));
    let replaced = calls.iter().position(|(op, key)| *op == Op::PutMatch && key == ANCHOR_KEY);
    assert!(preserved.expect("preserved") < replaced.expect("replaced"), "kept before the conditional write");
}

#[test]
fn a_failed_pointer_write_leaves_history_and_a_retry_is_idempotent() {
    let world = world();
    let run = certified_run(&world, 1);
    world.store.hook(Op::PutCreate, ANCHOR_KEY, 1, |_| {
        Some(Fault::Fail(EvidenceError::Unauthorized("rb/anchors/".to_owned())))
    });
    assert!(matches!(advance(&world, &run), Err(EvidenceError::Unauthorized(_))));
    assert!(world.store.bytes(ANCHOR_KEY).is_none(), "the pointer is unchanged");
    let (cert, plan) = digests(&run);
    assert_eq!(world.store.bytes(&history_key(&cert, &plan)).as_deref(), Some(&run.certification[..]));

    let report = advance(&world, &run).expect("advances");
    assert!(matches!(report.outcome, AdvanceOutcome::Created { .. }));
    assert_eq!(report.history, Vec::new(), "the same bytes again are the same write");
}

#[test]
fn a_lost_race_decides_as_before_with_history_written() {
    let world = world();
    let older = certified_run(&world, 1);
    let newer = certified_run(&world, 2);
    let fork = world_over(Arc::new(world.store.fork()), history());
    advance(&fork, &newer).expect("advances on the fork");
    let winner = fork.store.bytes(ANCHOR_KEY).expect("the winner's anchor");
    world.store.hook(Op::PutCreate, ANCHOR_KEY, 1, move |objects| {
        objects.insert(ANCHOR_KEY, winner.clone());
        None
    });
    let report = advance(&world, &older).expect("decides");
    assert_eq!(report.outcome, AdvanceOutcome::Refused(AdvanceRefusal::OlderHead { current: id(2) }));
    assert_eq!(report.history, Vec::new());
    let (cert, plan) = digests(&older);
    assert!(world.store.bytes(&history_key(&cert, &plan)).is_some());
}

#[test]
fn different_bytes_at_the_history_key_interrupt_reporting_only() {
    let world = world();
    let run = certified_run(&world, 1);
    let (cert, plan) = digests(&run);
    world.store.insert(&history_key(&cert, &plan), "something else");

    let report = advance(&world, &run).expect("advances");
    assert!(matches!(report.outcome, AdvanceOutcome::Created { .. }), "the pointer still advances");
    assert_eq!(report.history.len(), 1);
    assert_eq!(report.history[0].kind, InterruptionKind::Conflict);
    assert_eq!(report.history[0].key, history_key(&cert, &plan));
    assert!(report.history[0].to_string().contains(&history_key(&cert, &plan)));
    assert_eq!(stored_head(&world), commit(1));
}

#[test]
fn a_store_outage_while_writing_history_interrupts_reporting_only() {
    let world = world();
    let run = certified_run(&world, 1);
    world.store.hook(Op::PutCreate, HISTORY_PREFIX, 10, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("the store is down".to_owned())))
    });
    let report = advance(&world, &run).expect("advances");
    assert!(matches!(report.outcome, AdvanceOutcome::Created { .. }));
    assert_eq!(report.history.len(), 1);
    assert_eq!(report.history[0].kind, InterruptionKind::Unavailable);
    assert_eq!(stored_head(&world), commit(1));
}

fn stored_head(world: &World) -> String {
    AnchorEnvelope::load(&world.store.bytes(ANCHOR_KEY).expect("an anchor")).expect("valid").head
}

// --- Reading ------------------------------------------------------------------

/// c1 then c2 advanced; returns both runs.
fn two_advances(world: &World) -> (AnchorAdvance, AnchorAdvance) {
    let first = certified_run(world, 1);
    let second = certified_run(world, 2);
    advance(world, &first).expect("advances");
    advance(world, &second).expect("advances");
    (first, second)
}

#[test]
fn a_moved_pointer_without_a_durable_certification_is_unverified() {
    let world = world();
    let (first, second) = two_advances(&world);
    let (cert, plan) = digests(&first);
    world.store.with(|objects| objects.remove(&history_key(&cert, &plan)));
    let (second_cert, second_plan) = digests(&second);
    assert_eq!(
        unverified(cite(&world.client, &citation(&cert, &plan), 3)),
        CitationUnverified::Moved { current_certification_sha256: second_cert, current_plan_sha256: second_plan }
    );
}

#[test]
fn nothing_stored_is_absent() {
    let world = world();
    let run = certified_run(&world, 1);
    let (cert, plan) = digests(&run);
    assert_eq!(unverified(cite(&world.client, &citation(&cert, &plan), 1)), CitationUnverified::Absent);
}

#[test]
fn the_current_pointer_is_a_legacy_source_for_exactly_its_digests() {
    let world = world();
    let run = certified_run(&world, 1);
    advance(&world, &run).expect("advances");
    let (cert, plan) = digests(&run);
    world.store.with(|objects| objects.remove(&history_key(&cert, &plan)));

    let found = verified(cite(&world.client, &citation(&cert, &plan), 2));
    assert_eq!(found.source, CitationSource::CurrentPointer);
    assert_eq!(found.key.0, ANCHOR_KEY);
    assert_eq!(found.certification.head, commit(1));

    // The same certification under another plan digest is not the pointer's.
    let other_plan = "0".repeat(64);
    assert!(matches!(
        unverified(cite(&world.client, &citation(&cert, &other_plan), 2)),
        CitationUnverified::Moved { .. }
    ));
}

#[test]
fn bytes_that_do_not_hash_to_the_cited_digest_are_refused() {
    let world = world();
    let (first, second) = two_advances(&world);
    let (cert, plan) = digests(&first);
    world.store.insert(&history_key(&cert, &plan), second.certification.clone());
    assert_eq!(unverified(cite(&world.client, &citation(&cert, &plan), 3)), CitationUnverified::DigestMismatch);
}

#[test]
fn a_swapped_plan_digest_or_a_tampered_plan_is_refused() {
    let world = world();
    let (first, second) = two_advances(&world);
    let (cert, _) = digests(&first);
    let (_, second_plan) = digests(&second);
    // The first certification copied under the second run's plan digest.
    world.store.insert(&history_key(&cert, &second_plan), first.certification.clone());
    assert_eq!(unverified(cite(&world.client, &citation(&cert, &second_plan), 3)), CitationUnverified::PlanMismatch);

    let (_, first_plan) = digests(&first);
    world.store.insert(&plan_key(&first_plan), second.plan.clone());
    assert!(matches!(
        unverified(cite(&world.client, &citation(&cert, &first_plan), 3)),
        CitationUnverified::Invalid(_)
    ));
    world.store.with(|objects| objects.remove(&plan_key(&first_plan)));
    assert_eq!(unverified(cite(&world.client, &citation(&cert, &first_plan), 3)), CitationUnverified::PlanMissing);
}

#[test]
fn another_environments_certification_under_this_environment_is_refused() {
    let world = world();
    let other = "windows-latest";
    let plan = json!({
        "schema_version": 10, "head": commit(1),
        "cells": [{"package": "alpha", "environment": other, "gate": "L1", "execution": "execute", "state": "pending", "reusable": true}],
        "coverage_anchors": [{
            "environment": other, "mode": "full", "anchor": null, "reason": "bootstrap-no-run",
            "source": {"kind": "none", "run_id": null, "head": null},
            "policy_delta": [], "inherited_cells": [], "reopened_cells": [],
            "required_cells": [{"package": "alpha", "gate": "L1", "contract": identity("alpha/L1")}],
        }],
    })
    .to_string()
    .into_bytes();
    let run = RunFacts { run_id: 21, attempt: 1, head: commit(1), tree: tree(1) };
    let value = load_strict(&plan, usize::MAX).expect("plan");
    let policies = [EnvironmentPolicy::new(other, &["schedule", "workflow_dispatch"])];
    let bytes = canonical(&certification_document(&value, other, &run, &policies, (1, 1), true).expect("certifiable"))
        .into_bytes();
    world.store.insert(&plan_key(&sha256(&plan)), plan.clone());
    world.store.insert(&history_key(&sha256(&bytes), &sha256(&plan)), bytes.clone());

    let CitationUnverified::Binding(problems) =
        unverified(cite(&world.client, &citation(&sha256(&bytes), &sha256(&plan)), 1))
    else {
        panic!("not a binding refusal")
    };
    assert!(problems.iter().any(|problem| problem.contains(other)), "{problems:?}");
}

#[test]
fn ancestry_decides_whether_the_certification_applies() {
    let world = world();
    let (_, second) = two_advances(&world);
    let (cert, plan) = digests(&second);
    let cited = citation(&cert, &plan);
    assert!(matches!(cite(&world.client, &cited, 2), CitedCertification::Verified(_)), "an equal head");
    assert_eq!(
        unverified(cite(&world.client, &cited, 4)),
        CitationUnverified::NotAncestor { certified: id(2) },
        "c4 branches from c1"
    );
    let unknown = ObjectId("9".repeat(40));
    assert_eq!(
        unverified(ready(world.client.cited_certification(&cited, &policy(), &unknown))),
        CitationUnverified::AncestryUnknown { certified: id(2) }
    );
}

#[test]
fn a_store_outage_while_reading_is_unavailable_not_absent() {
    let world = world();
    let run = certified_run(&world, 1);
    let (cert, plan) = digests(&run);
    world.store.hook(Op::Get, HISTORY_PREFIX, 1, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("timeout".to_owned())))
    });
    assert!(matches!(cite(&world.client, &citation(&cert, &plan), 1), CitedCertification::Unavailable(_)));
}

#[test]
fn a_citation_comes_only_from_the_plans_row() {
    let full = lossless(&json!({"coverage_anchors": [{"environment": ENV, "source": {"certification_sha256": null, "plan_sha256": null}}]}));
    assert_eq!(CoverageCitation::from_plan(&full, ENV), Ok(None));
    let half = lossless(&json!({"coverage_anchors": [{"environment": ENV, "source": {"certification_sha256": "a".repeat(64)}}]}));
    assert!(CoverageCitation::from_plan(&half, ENV).is_err());
    let none = lossless(&json!({"coverage_anchors": []}));
    assert!(CoverageCitation::from_plan(&none, ENV).is_err());
}
