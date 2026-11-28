//! Rules 8 and 10: lookup admission, its named misses, and reuse without
//! Cargo.

use std::path::Path;

use ci_planner::admission::{Admission, Miss, Resolution, admit, check_plan_against_context, resolve_selection};
use ci_planner::context::{ContextRequest, PreparedContext, Unpublishable, prepare_context};
use ci_planner::doc::{Json, ObjectExt};
use ci_planner::error::Result;
use ci_planner::host::{Output, Tools};
use ci_planner::request::SelectRequest;
use ci_planner::{apply_evidence, verify_selection};
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::transport::{
    Candidate, CandidateSource, ConflictingSelection, DiffKind, ExclusionExpiry, LookupSnapshot, PlanConflict,
    Producer, ProducerKind, SelectionClaim, StalePolicy,
};
use evidence_client::{CellDecision, CellKey, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};

use crate::context::{BASE, CHANGED, HEAD, Memory, date, prepared, request, today};

const SUBMISSION: &str = "8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b";
const OTHER: &str = "9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c";

fn darkmatter() -> Vec<u8> {
    include_bytes!("../../../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json").to_vec()
}

fn shared() -> PreparedContext {
    prepared(&request(), &Memory::new())
}

fn claim(context: &PreparedContext, bytes: &[u8]) -> SelectionClaim {
    SelectionClaim {
        context: context.context().expect("a shared context").clone(),
        selection_sha256: biscuit_hash::sha256_hash_bytes(bytes),
        selection_bytes: bytes.len() as u64,
        policy_evaluated_on: context.policy_date(),
        next_policy_boundary: context.next_policy_boundary(),
        exclusion_expiries: Vec::new(),
    }
}

fn producer() -> Producer {
    Producer { kind: ProducerKind::WorkflowRun, id: "123/1".to_owned(), started_at: 1_763_510_400 }
}

fn published(context: &PreparedContext, bytes: &[u8]) -> Candidate {
    Candidate {
        source: CandidateSource::Published { producer: producer() },
        claim: claim(context, bytes),
        selection: Some(bytes.to_vec()),
    }
}

fn open(context: &PreparedContext, bytes: &[u8]) -> Candidate {
    Candidate {
        source: CandidateSource::OpenSubmission { submission_id: SUBMISSION.to_owned() },
        claim: claim(context, bytes),
        selection: Some(bytes.to_vec()),
    }
}

fn snapshot(candidates: Vec<Candidate>) -> LookupSnapshot {
    LookupSnapshot { candidates, ..LookupSnapshot::default() }
}

fn miss(admission: Admission) -> Miss {
    match admission {
        Admission::Miss(miss) => miss,
        Admission::Hit { source, .. } => panic!("an unexpected hit from {source:?}"),
    }
}

#[track_caller]
fn invalid(admission: Admission, reason: &str) {
    match miss(admission) {
        Miss::Invalid { reason: found, .. } => assert!(found.contains(reason), "{found}"),
        other => panic!("{other:?} is not an invalid candidate"),
    }
}

mod hits {
    use super::*;

    #[test]
    fn a_published_selection_is_admitted() {
        let context = shared();
        let bytes = darkmatter();
        let Admission::Hit { selection, source } = admit(&context, &snapshot(vec![published(&context, &bytes)]), today())
        else {
            panic!("a hit");
        };
        assert_eq!(selection.bytes(), bytes.as_slice());
        assert_eq!(source, CandidateSource::Published { producer: producer() });
    }

    #[test]
    fn an_open_submission_is_admitted_and_a_published_one_preferred() {
        let context = shared();
        let bytes = darkmatter();
        let Admission::Hit { source, .. } = admit(&context, &snapshot(vec![open(&context, &bytes)]), today()) else {
            panic!("a hit");
        };
        assert_eq!(source, CandidateSource::OpenSubmission { submission_id: SUBMISSION.to_owned() });
        let both = snapshot(vec![open(&context, &bytes), published(&context, &bytes)]);
        let Admission::Hit { source, .. } = admit(&context, &both, today()) else { panic!("a hit") };
        assert!(matches!(source, CandidateSource::Published { .. }));
    }
}

mod misses {
    use super::*;

    #[test]
    fn a_changed_request_or_policy_has_another_key_and_finds_nothing() {
        let original = shared();
        let bytes = darkmatter();
        let old = published(&original, &bytes);
        for changed in [
            prepared(&ContextRequest { base: Some(ObjectId("a".repeat(40))), ..request() }, &Memory::new()),
            prepared(&ContextRequest { event: "workflow_dispatch".to_owned(), ..request() }, &Memory::new()),
            prepared(&ContextRequest { all_environments: true, ..request() }, &Memory::new()),
            prepared(&request(), &Memory::new().with(".github/ci/sidecars.json", "{}")),
        ] {
            assert_ne!(changed.sha256(), original.sha256());
            assert_eq!(miss(admit(&changed, &LookupSnapshot::default(), today())), Miss::Absent);
            invalid(admit(&changed, &snapshot(vec![old.clone()]), today()), "claims another planning context");
        }
    }

    #[test]
    fn post_merge_selection_is_always_fresh() {
        let bytes = darkmatter();
        for changed in [
            ContextRequest { event: "push".to_owned(), ..request() },
            ContextRequest { event: "workflow_dispatch".to_owned(), request_mode: Some("recheck".to_owned()), ..request() },
        ] {
            let context = prepared(&changed, &Memory::new());
            assert!(context.context().is_some(), "post-merge selection still publishes");
            let found = snapshot(vec![published(&context, &bytes)]);
            assert_eq!(miss(admit(&context, &found, today())), Miss::PostMergeFresh);
        }
    }

    #[test]
    fn an_unpublishable_request_never_looks_up() {
        let context = prepared(&ContextRequest { repository: None, ..request() }, &Memory::new());
        assert_eq!(
            miss(admit(&context, &LookupSnapshot::default(), today())),
            Miss::Unpublishable(Unpublishable::Anonymous)
        );
    }

    #[test]
    fn missing_corrupted_and_mislengthened_bytes_are_invalid() {
        let context = shared();
        let bytes = darkmatter();
        let mut missing = published(&context, &bytes);
        missing.selection = None;
        invalid(admit(&context, &snapshot(vec![missing]), today()), "bytes are missing");

        let mut corrupted = published(&context, &bytes);
        let mut flipped = bytes.clone();
        let last = flipped.len() - 2;
        flipped[last] ^= 0x01;
        corrupted.selection = Some(flipped);
        invalid(admit(&context, &snapshot(vec![corrupted]), today()), "its claim names");

        let mut long = published(&context, &bytes);
        long.claim.selection_bytes += 1;
        invalid(admit(&context, &snapshot(vec![long]), today()), "selection bytes; its claim names");
    }

    #[test]
    fn an_invalid_plan_is_refused() {
        let context = shared();
        let not_a_plan = br#"{"kind":"resolved_plan"}"#;
        invalid(admit(&context, &snapshot(vec![published(&context, not_a_plan)]), today()), "the selection is invalid");
    }

    #[test]
    fn a_plan_contradicting_its_context_is_refused() {
        let bytes = darkmatter();
        let elsewhere = prepared(&ContextRequest { base: Some(ObjectId("a".repeat(40))), ..request() }, &Memory::new());
        invalid(admit(&elsewhere, &snapshot(vec![published(&elsewhere, &bytes)]), today()), "base is cd5defd9");
        let full = prepared(
            &ContextRequest { diff_kind: DiffKind::FullWorkspace, full_workspace: true, changed: Vec::new(), ..request() },
            &Memory::new(),
        );
        invalid(admit(&full, &snapshot(vec![published(&full, &bytes)]), today()), "full_scope is not true");
        let generation = prepared(&ContextRequest { resolved_plan_version: 11, ..request() }, &Memory::new());
        invalid(admit(&generation, &snapshot(vec![published(&generation, &bytes)]), today()), "schema_version is 10");
    }

    #[test]
    fn a_passed_policy_boundary_or_exclusion_is_stale() {
        let context = shared();
        let bytes = darkmatter();
        let mut bounded = published(&context, &bytes);
        bounded.claim.next_policy_boundary = Some(today());
        assert_eq!(
            miss(admit(&context, &snapshot(vec![bounded]), today())),
            Miss::StalePolicy(StalePolicy::Boundary { boundary: today() })
        );
        let mut excluded = published(&context, &bytes);
        excluded.claim.exclusion_expiries =
            vec![ExclusionExpiry { package: "gamma-tool".to_owned(), expiry: date("2026-11-24") }];
        assert!(matches!(
            miss(admit(&context, &snapshot(vec![excluded]), today())),
            Miss::StalePolicy(StalePolicy::Exclusion { .. })
        ));
        // The same record is reused on every later day before its boundary
        // and refused from the boundary on.
        let boundary = context.next_policy_boundary().expect("the fixture's approvals expire");
        let fresh = published(&context, &bytes);
        let mut eve = today();
        while let Some(next) = eve.next_day().filter(|next| *next < boundary) {
            eve = next;
        }
        assert!(matches!(admit(&context, &snapshot(vec![fresh.clone()]), eve), Admission::Hit { .. }), "{eve}");
        assert_eq!(
            miss(admit(&context, &snapshot(vec![fresh]), boundary)),
            Miss::StalePolicy(StalePolicy::Boundary { boundary })
        );
    }

    #[test]
    fn a_conflict_marker_disables_reuse() {
        let context = shared();
        let bytes = darkmatter();
        let side = |digest: &str| ConflictingSelection { selection_sha256: digest.to_owned(), producer: producer() };
        let marked = LookupSnapshot {
            candidates: vec![published(&context, &bytes)],
            conflict: Some(PlanConflict {
                context_sha256: context.sha256().unwrap().to_owned(),
                published: side(&biscuit_hash::sha256_hash_bytes(&bytes)),
                conflicting: side(OTHER),
                recorded_at: 1_763_510_500,
            }),
            unavailable: Vec::new(),
        };
        assert_eq!(miss(admit(&context, &marked, today())), Miss::Conflict);
    }

    #[test]
    fn disagreeing_candidates_are_a_miss() {
        let context = shared();
        let bytes = darkmatter();
        let mut other = open(&context, &bytes);
        other.claim.selection_sha256 = OTHER.to_owned();
        let open_pair = snapshot(vec![open(&context, &bytes), other.clone()]);
        assert!(matches!(miss(admit(&context, &open_pair, today())), Miss::Disagreement(digests) if digests.len() == 2));
        let against_published = snapshot(vec![published(&context, &bytes), other]);
        assert_eq!(miss(admit(&context, &against_published, today())).code(), "disagreement");
    }

    #[test]
    fn an_unavailable_source_forces_recalculation() {
        let context = shared();
        let bytes = darkmatter();
        let partial = LookupSnapshot {
            candidates: vec![published(&context, &bytes)],
            conflict: None,
            unavailable: vec!["inbox: partial listing".to_owned()],
        };
        assert_eq!(miss(admit(&context, &partial, today())), Miss::Unavailable(vec!["inbox: partial listing".to_owned()]));
    }

    #[test]
    fn every_miss_has_a_distinct_code_that_leads_its_message() {
        let misses = [
            Miss::Unpublishable(Unpublishable::Release),
            Miss::PostMergeFresh,
            Miss::Absent,
            Miss::Unavailable(vec!["r2".to_owned()]),
            Miss::Conflict,
            Miss::Disagreement(vec![OTHER.to_owned()]),
            Miss::Invalid { source: "x".to_owned(), reason: "y".to_owned() },
            Miss::StalePolicy(StalePolicy::Boundary { boundary: today() }),
        ];
        let codes: std::collections::BTreeSet<&str> = misses.iter().map(Miss::code).collect();
        assert_eq!(codes.len(), misses.len());
        for miss in &misses {
            assert!(miss.to_string().starts_with(&format!("{}: ", miss.code())), "{miss}");
        }
    }
}

/// Tools that fail the test on any call: a hit runs no Cargo, Git, or
/// verifier process.
struct Untouchable;

impl Tools for Untouchable {
    fn cargo_metadata(&self, _root: &Path) -> Result<Output> {
        panic!("a hit ran cargo metadata")
    }

    fn git_name_status(&self, _root: &Path, _base: &str, _head: &str) -> Result<Output> {
        panic!("a hit ran git diff")
    }

    fn git(&self, _root: &Path, _args: &[&str], _stdin: &[u8]) -> Result<Output> {
        panic!("a hit ran git")
    }

    fn run(&self, _root: &Path, program: &str, _args: &[String]) -> Result<Output> {
        panic!("a hit ran {program}")
    }

    fn env(&self, name: &str) -> Option<String> {
        panic!("a hit read {name}")
    }
}

fn select_request() -> SelectRequest {
    SelectRequest {
        today: Some(today()),
        base: BASE.to_owned(),
        head: HEAD.to_owned(),
        event: Some("pull_request".to_owned()),
        files: vec![CHANGED.to_owned()],
        // The generation the corpus case's frozen plan was written at.
        plan_generation: Some(evidence_client::plan_contract::PREDECESSOR_PLAN_SCHEMA_VERSION),
        ..SelectRequest::default()
    }
}

/// Every cell missing except `accepted`, which carries a passing record.
fn answer(request: &VerificationRequest, accepted: Option<&CellKey>) -> VerificationResult {
    let decisions = request
        .cells()
        .iter()
        .map(|cell| {
            let state = if Some(cell) == accepted { CellState::Accepted } else { CellState::Rejected };
            CellDecision {
                cell: cell.clone(),
                state,
                reasons: Vec::new(),
                evidence: (state == CellState::Accepted).then(|| {
                    ci_planner::obj! {
                        "package" => cell.package.as_str(),
                        "environment" => cell.environment.as_str(),
                        "gate" => cell.gate.as_str(),
                        "origin" => "local",
                        "outcome" => "pass",
                        "measurements" => "1 passed",
                    }
                }),
                blocker: None,
                candidates: Vec::new(),
            }
        })
        .collect();
    VerificationResult {
        decisions,
        policy_digest: evidence_client::git_inputs::policy_digest().to_owned(),
        head: Some(request.head().clone()),
        scope: Some(request.scope().clone()),
        ..VerificationResult::default()
    }
}

fn state<'a>(plan: &'a Json, cell: &CellKey) -> Option<&'a str> {
    plan.as_object()?.array_of("cells")?.iter().filter_map(Json::as_object).find_map(|found| {
        (found.str_of("package") == Some(cell.package.as_str())
            && found.str_of("environment") == Some(cell.environment.as_str())
            && found.str_of("gate") == Some(cell.gate.as_str()))
        .then(|| found.str_of("state"))
        .flatten()
    })
}

mod resolution {
    use super::*;

    #[test]
    fn a_hit_runs_no_tool_and_current_evidence_restores_execution() {
        let workspace = Memory::new();
        let context = prepared(&request(), &workspace);
        let bytes = darkmatter();
        let found = snapshot(vec![published(&context, &bytes)]);
        let Resolution::Reused { selection, .. } =
            resolve_selection(&select_request(), &context, &found, &workspace, &Untouchable).expect("resolved")
        else {
            panic!("a hit");
        };
        assert_eq!(selection.bytes(), bytes.as_slice());

        let cell = CellKey { package: "darkmatter".into(), environment: "ubuntu-latest".into(), gate: "L1".into() };
        let verification = context.verification_context(RepositoryContext::rusty_biscuit(), Scope::PullRequest(7));
        assert_eq!(verification.context_digest, context.sha256().unwrap(), "recomputed, never carried");
        let earlier = verify_selection(&selection, &verification, &|request| Ok(answer(request, Some(&cell)))).unwrap();
        let reused = apply_evidence(&selection, &verification, &earlier, today()).expect("applies").plan;
        assert_eq!(state(&reused, &cell), Some("reused"));
        let current = verify_selection(&selection, &verification, &|request| Ok(answer(request, None))).unwrap();
        let restored = apply_evidence(&selection, &verification, &current, today()).expect("applies").plan;
        assert_eq!(state(&restored, &cell), Some("pending"), "the rejected cell executes again");
    }

    #[test]
    fn a_miss_calculates_through_select_and_names_its_reason() {
        use crate::selection::scope::{BASE as SCOPE_BASE, Fixture, HEAD as SCOPE_HEAD, pair, read, request as scope_request};
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let wanted = scope_request(&["alpha/lib/src/lib.rs"], Some("pull_request"));
        let context = prepare_context(
            &ContextRequest {
                base: Some(ObjectId(SCOPE_BASE.to_owned())),
                head: ObjectId(SCOPE_HEAD.to_owned()),
                changed: vec!["alpha/lib/src/lib.rs".to_owned()],
                // A fresh selection, at the generation the planner writes.
                resolved_plan_version: evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION,
                ..request()
            },
            &fixture,
        )
        .expect("a context");
        let Resolution::Calculated { outcome, miss } =
            resolve_selection(&wanted, &context, &LookupSnapshot::default(), &fixture, &fixture).expect("resolved")
        else {
            panic!("a miss");
        };
        assert_eq!(miss, Miss::Absent);
        assert_eq!(outcome, fixture.select(&wanted).expect("a plan"));
        check_plan_against_context(&outcome.plan, context.context().unwrap()).expect("the plan matches its context");
    }

    #[test]
    fn a_request_unlike_its_context_is_refused() {
        let workspace = Memory::new();
        let context = prepared(&request(), &workspace);
        for (changed, field) in [
            (SelectRequest { head: "a".repeat(40), ..select_request() }, "head"),
            (SelectRequest { event: Some("push".to_owned()), ..select_request() }, "event"),
            (SelectRequest { files: vec!["other.rs".to_owned()], ..select_request() }, "change inventory"),
            (SelectRequest { accepted_environments: vec!["ubuntu-latest".to_owned()], ..select_request() }, "evidence"),
        ] {
            let error = resolve_selection(&changed, &context, &LookupSnapshot::default(), &workspace, &Untouchable)
                .expect_err("refused");
            assert_eq!(error.exit_code(), 2);
            assert!(error.to_string().contains(field), "{error}");
        }
    }
}
