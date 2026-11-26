//! The process-boundary adapter: context files, lookup snapshot files,
//! resolution with its reported reason, and bound evidence application
//! from a serialized `decision` document.

use std::path::Path;

use ci_planner::adapter::{
    self, AdapterOption, BoundApply, CONTEXT_OPTIONS, CommittedFacts, ContextFlags, RESOLVE_COMMAND_OPTIONS,
    Verification, apply_bound, context_request, lookup_snapshot_text, read_context_file, read_lookup_snapshot,
    read_verification, resolve, split_options,
};
use ci_planner::context::{PreparedContext, RepositoryIdentity, Unpublishable};
use ci_planner::diff::ChangedPaths;
use ci_planner::doc::{Json, ObjectExt, canonical};
use ci_planner::error::Result;
use ci_planner::host::{Output, Tools};
use ci_planner::projection::legacy_scope_document;
use ci_planner::request::SelectRequest;
use ci_planner::validate_selection;
use evidence_client::canonical::load_strict;
use evidence_client::contracts::Document;
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::canonical_plan;
use evidence_client::plan_contract::transport::{
    Candidate, CandidateSource, ConflictingSelection, DiffKind, LookupSnapshot, PlanConflict, PlanningContext,
    Producer, ProducerKind,
};
use evidence_client::qualification::{
    BlockingEvidence, BlockingKind, DecisionBinding, EvidenceReference, Plan, decision_document,
};
use evidence_client::{CellDecision, CellKey, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};

use crate::context::{BASE, CHANGED, HEAD, Memory, TABLE, TREE, prepared, request, today};

const OTHER: &str = "9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c";
const SUBMISSION: &str = "8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b";

fn darkmatter() -> Vec<u8> {
    include_bytes!("../../../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json").to_vec()
}

fn flags() -> ContextFlags {
    ContextFlags {
        repository: RepositoryIdentity { repository_id: 1_131_837_348, integration_ref: "refs/heads/main".to_owned() },
        request_mode: None,
        whole_run_proof: None,
        partial_paths: false,
    }
}

fn changed(paths: &[&str]) -> ChangedPaths {
    ChangedPaths { changed: paths.iter().map(|path| (*path).to_owned()).collect(), ..ChangedPaths::default() }
}

/// The `pr-darkmatter-ci` case's committed facts.
fn facts() -> CommittedFacts {
    CommittedFacts { tree: ObjectId(TREE.to_owned()), changes: Some(changed(&[CHANGED])) }
}

/// The `pr-darkmatter-ci` case's pull request, as `select` flags.
fn select_request() -> SelectRequest {
    SelectRequest {
        today: Some(today()),
        base: BASE.to_owned(),
        head: HEAD.to_owned(),
        event: Some("pull_request".to_owned()),
        files: vec![CHANGED.to_owned()],
        ..SelectRequest::default()
    }
}

fn shared() -> PreparedContext {
    adapter::prepare(&select_request(), &flags(), &facts(), &Memory::new()).expect("a prepared context")
}

fn producer() -> Producer {
    Producer { kind: ProducerKind::WorkflowRun, id: "123/1".to_owned(), started_at: 1_763_510_400 }
}

fn claim_for(context: &PreparedContext, bytes: &[u8]) -> evidence_client::plan_contract::transport::SelectionClaim {
    evidence_client::plan_contract::transport::SelectionClaim {
        context: read_context_file("context", adapter::context_text(context).unwrap().as_bytes()).unwrap(),
        selection_sha256: biscuit_hash::sha256_hash_bytes(bytes),
        selection_bytes: bytes.len() as u64,
        policy_evaluated_on: context.policy_date(),
        next_policy_boundary: context.next_policy_boundary(),
        exclusion_expiries: Vec::new(),
    }
}

fn published(context: &PreparedContext, bytes: &[u8]) -> Candidate {
    Candidate {
        source: CandidateSource::Published { producer: producer() },
        claim: claim_for(context, bytes),
        selection: Some(bytes.to_vec()),
    }
}

fn keyed(context: &PreparedContext, candidates: Vec<Candidate>) -> (String, LookupSnapshot) {
    (context.sha256().expect("a shared key").to_owned(), LookupSnapshot { candidates, ..LookupSnapshot::default() })
}

/// Tools that fail the test on any call.
struct NoTools;

impl Tools for NoTools {
    fn cargo_metadata(&self, _root: &Path) -> Result<Output> {
        panic!("ran cargo metadata")
    }

    fn git_name_status(&self, _root: &Path, _base: &str, _head: &str) -> Result<Output> {
        panic!("ran git diff")
    }

    fn git(&self, _root: &Path, _args: &[&str], _stdin: &[u8]) -> Result<Output> {
        panic!("ran git")
    }

    fn run(&self, _root: &Path, program: &str, _args: &[String]) -> Result<Output> {
        panic!("ran {program}")
    }

    fn env(&self, name: &str) -> Option<String> {
        panic!("read {name}")
    }
}

/// Refuses `result`, asserting the message names `source` and `detail`.
#[track_caller]
fn refused<T: std::fmt::Debug>(result: Result<T>, detail: &str) -> ci_planner::PlanError {
    let error = result.expect_err("refused");
    assert!(error.to_string().contains(detail), "{error} lacks {detail:?}");
    error
}

/// `text` re-serialized after `edit` changes its root object.
fn edited(text: &str, edit: impl FnOnce(&mut ci_planner::doc::Object)) -> String {
    let mut value = load_strict(text.as_bytes(), usize::MAX).expect("a document");
    edit(value.as_object_mut().expect("an object"));
    canonical(&value)
}

mod arguments {
    use super::*;

    fn owned(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn adapter_options_are_taken_out_and_the_rest_kept_in_order() {
        let argv = owned(&[
            "--base", "b", "--candidates=snap.json", "--repository-id", "7", "--partial-paths", "--", "--context", "x",
        ]);
        let split = split_options(&argv, &[CONTEXT_OPTIONS, RESOLVE_COMMAND_OPTIONS]).expect("split");
        assert_eq!(split.value("--candidates"), Some("snap.json"));
        assert_eq!(split.value("--repository-id"), Some("7"));
        assert!(split.flag("--partial-paths"));
        assert_eq!(split.value("--context"), None, "nothing after -- is an option");
        assert_eq!(split.rest, owned(&["--base", "b", "--", "--context", "x"]));
    }

    #[test]
    fn a_missing_value_or_a_valued_flag_is_a_usage_error() {
        let options: &[&[AdapterOption]] = &[CONTEXT_OPTIONS];
        assert_eq!(split_options(&owned(&["--repository-id"]), options).unwrap_err().exit_code(), 2);
        assert_eq!(split_options(&owned(&["--repository-id", "--base"]), options).unwrap_err().exit_code(), 2);
        assert_eq!(split_options(&owned(&["--partial-paths=yes"]), options).unwrap_err().exit_code(), 2);
    }

    #[test]
    fn context_flags_require_a_verified_identity() {
        let read = |argv: &[&str]| ContextFlags::from_split(&split_options(&owned(argv), &[CONTEXT_OPTIONS]).unwrap());
        let good = read(&["--repository-id", "1131837348", "--integration-ref", "refs/heads/main"]).expect("flags");
        assert_eq!(good, flags());
        for (argv, detail) in [
            (&["--integration-ref", "refs/heads/main"][..], "required: --repository-id"),
            (&["--repository-id", "0", "--integration-ref", "refs/heads/main"][..], "invalid positive integer"),
            (&["--repository-id", "1131837348"][..], "required: --integration-ref"),
            (
                &["--repository-id", "1", "--integration-ref", "refs/heads/main", "--whole-run-proof", "abc"][..],
                "is not a SHA-256",
            ),
        ] {
            assert_eq!(refused(read(argv), detail).exit_code(), 2);
        }
    }
}

mod context_file {
    use super::*;

    #[test]
    fn the_derived_context_is_the_requests_and_its_file_round_trips() {
        let context = shared();
        assert_eq!(context.sha256(), prepared(&request(), &Memory::new()).sha256(), "derived from the select flags");
        let text = adapter::context_text(&context).expect("text");
        let loaded = read_context_file("ctx.json", text.as_bytes()).expect("loaded");
        assert_eq!(loaded.to_canonical().expect("canonical"), text, "write, read, write gives the same bytes");
        assert_eq!(loaded.sha256().ok().as_deref(), context.sha256());
        adapter::check_context_file(&context, &loaded, "ctx.json").expect("its own file");
        let report = adapter::context_report(&context);
        assert_eq!(
            canonical(&report),
            format!(r#"{{"context_sha256":"{}","publishable":true,"unpublishable":null}}"#, context.sha256().unwrap())
        );
    }

    #[test]
    fn a_file_for_another_request_is_refused_at_its_first_differing_member() {
        let other = adapter::prepare(
            &SelectRequest { all_environments: true, ..select_request() },
            &flags(),
            &facts(),
            &Memory::new(),
        )
        .unwrap();
        let file = read_context_file("ctx.json", adapter::context_text(&other).unwrap().as_bytes()).unwrap();
        refused(adapter::check_context_file(&shared(), &file, "ctx.json"), "ctx.json: the planning context is not this request's: all_environments differs");
    }

    #[test]
    fn the_shared_loader_refuses_an_incomplete_context_naming_the_file() {
        let error = refused(
            read_context_file("ctx.json", br#"{"kind":"ci_planning_context","schema_version":1}"#),
            "/repository_id",
        );
        assert!(error.to_string().starts_with("ctx.json: "), "{error}");
        assert_eq!(error.exit_code(), 1);
    }
}

mod derivation {
    use super::*;

    #[test]
    fn a_change_list_other_than_the_committed_diff_never_publishes() {
        let fewer = SelectRequest { files: Vec::new(), ..select_request() };
        let context = adapter::prepare(&fewer, &flags(), &facts(), &Memory::new()).unwrap();
        assert_eq!(context.unpublishable(), Some(Unpublishable::PartialPaths));
        let declared = ContextFlags { partial_paths: true, ..flags() };
        let context = adapter::prepare(&select_request(), &declared, &facts(), &Memory::new()).unwrap();
        assert_eq!(context.unpublishable(), Some(Unpublishable::PartialPaths));
    }

    #[test]
    fn the_diff_kind_follows_the_request_and_the_committed_diff() {
        let kind = |request: SelectRequest, changes: Option<ChangedPaths>| {
            let facts = CommittedFacts { tree: ObjectId(TREE.to_owned()), changes };
            let derived = context_request(&request, &flags(), &facts).expect("a context request");
            (derived.diff_kind, derived.base.map(|base| base.0))
        };
        assert_eq!(kind(select_request(), Some(changed(&[CHANGED]))), (DiffKind::Computed, Some(BASE.to_owned())));
        let empty = SelectRequest { files: Vec::new(), ..select_request() };
        assert_eq!(kind(empty, Some(ChangedPaths::default())), (DiffKind::Empty, Some(BASE.to_owned())));
        let unavailable = SelectRequest { base: ci_planner::NULL_OID.to_owned(), files: Vec::new(), ..select_request() };
        assert_eq!(kind(unavailable, None), (DiffKind::UnavailableBase, None));
        let full = SelectRequest { all: true, files: Vec::new(), ..select_request() };
        assert_eq!(kind(full, None), (DiffKind::FullWorkspace, Some(BASE.to_owned())));
    }

    #[test]
    fn anchors_are_bound_by_their_bytes() {
        let anchored = SelectRequest {
            base: ci_planner::NULL_OID.to_owned(),
            files: Vec::new(),
            event: Some("push".to_owned()),
            anchors: Some(b"{}".to_vec()),
            ..select_request()
        };
        let derived = context_request(&anchored, &flags(), &facts()).expect("a context request");
        assert_eq!(derived.post_merge_proof, Some(biscuit_hash::sha256_hash_bytes(b"{}")));
    }

    #[test]
    fn a_request_without_an_event_or_with_an_unmatched_proof_is_refused() {
        let silent = SelectRequest { event: None, ..select_request() };
        assert_eq!(refused(context_request(&silent, &flags(), &facts()), "needs --event").exit_code(), 2);
        let proven = SelectRequest { proven_event: Some("push".to_owned()), ..select_request() };
        assert_eq!(refused(context_request(&proven, &flags(), &facts()), "--whole-run-proof").exit_code(), 2);
    }
}

mod snapshot_file {
    use super::*;

    fn full_snapshot(context: &PreparedContext) -> (String, LookupSnapshot) {
        let bytes = darkmatter();
        let open = Candidate {
            source: CandidateSource::OpenSubmission { submission_id: SUBMISSION.to_owned() },
            selection: None,
            ..published(context, &bytes)
        };
        let side = |digest: &str| ConflictingSelection { selection_sha256: digest.to_owned(), producer: producer() };
        let key = context.sha256().unwrap().to_owned();
        let conflict = PlanConflict {
            context_sha256: key.clone(),
            published: side(&biscuit_hash::sha256_hash_bytes(&bytes)),
            conflicting: side(OTHER),
            recorded_at: 1_763_510_500,
        };
        let snapshot = LookupSnapshot {
            candidates: vec![published(context, &bytes), open],
            conflict: Some(conflict),
            unavailable: vec!["inbox: partial listing".to_owned()],
        };
        (key, snapshot)
    }

    #[test]
    fn a_written_snapshot_reads_back_unchanged() {
        let (key, snapshot) = full_snapshot(&shared());
        let text = lookup_snapshot_text(&key, &snapshot).expect("written");
        assert_eq!(read_lookup_snapshot("snap.json", text.as_bytes()).expect("read"), (key.clone(), snapshot));
        let empty = lookup_snapshot_text(&key, &LookupSnapshot::default()).unwrap();
        assert_eq!(read_lookup_snapshot("snap.json", empty.as_bytes()).unwrap().1, LookupSnapshot::default());
    }

    #[test]
    fn malformed_documents_and_members_are_refused_at_their_location() {
        let (key, snapshot) = full_snapshot(&shared());
        let control = lookup_snapshot_text(&key, &snapshot).unwrap();
        let first_candidate = |edit: fn(&mut ci_planner::doc::Object)| {
            edited(&control, |root| {
                let Some(Json::Array(candidates)) = root.get_mut("candidates") else { panic!("candidates") };
                edit(candidates[0].as_object_mut().expect("a candidate"));
            })
        };
        let cases = [
            (edited(&control, |root| { root.remove("candidates"); }), "/candidates is required"),
            (edited(&control, |root| { root.insert("candidates", Json::Null); }), "/candidates is null"),
            (edited(&control, |root| { root.insert("unavailable", "inbox"); }), "/unavailable must be a list"),
            (edited(&control, |root| { root.insert("context_sha256", ""); }), "/context_sha256 must be a SHA-256"),
            (edited(&control, |root| { root.insert("schema_version", 2u64); }), "version 2; this planner reads 1"),
            (edited(&control, |root| { root.insert("kind", "plan_context"); }), "/kind: is \"plan_context\""),
            (edited(&control, |root| { root.insert("extra", true); }), "/extra is not a field"),
            (first_candidate(|candidate| { candidate.insert("selection", 7u64); }), "/candidates/0/selection"),
            (
                first_candidate(|candidate| { candidate.remove("claim"); }),
                "/candidates/0/claim is required",
            ),
            (format!(r#"{{"kind":"ci_planner_lookup_snapshot",{}"#, &control[1..]), "duplicate"),
            (format!("{control} {{}}"), "(document)"),
            (String::new(), "(document)"),
        ];
        for (text, detail) in cases {
            let error = refused(read_lookup_snapshot("snap.json", text.as_bytes()), detail);
            assert!(error.to_string().starts_with("snap.json: "), "{error}");
            assert_eq!(error.exit_code(), 1);
        }
    }

    #[test]
    fn a_source_must_be_exactly_one_kind() {
        let (key, snapshot) = full_snapshot(&shared());
        let control = lookup_snapshot_text(&key, &snapshot).unwrap();
        let both = edited(&control, |root| {
            let Some(Json::Array(candidates)) = root.get_mut("candidates") else { panic!("candidates") };
            let source = candidates[0].as_object_mut().unwrap().get_mut("source").unwrap().as_object_mut().unwrap();
            source.insert("submission_id", SUBMISSION);
        });
        refused(read_lookup_snapshot("snap.json", both.as_bytes()), "/candidates/0/source/producer");
    }
}

mod resolution {
    use super::*;
    use crate::selection::scope::{BASE as SCOPE_BASE, Fixture, HEAD as SCOPE_HEAD, pair};

    #[test]
    fn a_hit_reuses_the_candidates_bytes_without_any_tool() {
        let workspace = Memory::new();
        let context = shared();
        let bytes = darkmatter();
        let snapshot = keyed(&context, vec![published(&context, &bytes)]);
        let resolved = resolve(&select_request(), &context, Some(&snapshot), &workspace, &NoTools).expect("a hit");
        assert_eq!(canonical_plan(&resolved.outcome.plan).as_bytes(), bytes.as_slice(), "the candidate's exact bytes");
        let plan = resolved.outcome.plan.as_object().unwrap();
        assert_eq!(resolved.outcome.stdout, Json::Object(legacy_scope_document(plan).unwrap()));
        assert!(resolved.outcome.diagnostics.is_empty());
        assert_eq!(resolved.claim, None, "a reused selection is not published again");
        assert_eq!(resolved.report.selection_sha256, biscuit_hash::sha256_hash_bytes(&bytes));
        assert_eq!(resolved.report.line(), "ci-planner: selection reused from the workflow_run 123/1");
        let status = resolved.report.to_json();
        let status = status.as_object().unwrap();
        assert_eq!((status.str_of("resolution"), status.get("miss")), (Some("reused"), Some(&Json::Null)));

        let printing = SelectRequest { resolved_plan: true, ..select_request() };
        let resolved = resolve(&printing, &context, Some(&snapshot), &workspace, &NoTools).expect("a hit");
        assert_eq!(resolved.outcome.stdout, resolved.outcome.plan);
    }

    #[test]
    fn a_snapshot_collected_for_another_key_is_refused() {
        let context = shared();
        let (_, snapshot) = keyed(&context, Vec::new());
        let error = refused(
            resolve(&select_request(), &context, Some(&(OTHER.to_owned(), snapshot)), &Memory::new(), &NoTools),
            &format!("collected for context {OTHER}"),
        );
        assert_eq!(error.exit_code(), 1);
    }

    /// Every miss calculates through `select` and is reported by its code,
    /// on the stderr line and in the status document; a calculated
    /// publishable selection carries the claim that a later hit reuses.
    #[test]
    fn each_miss_is_reported_and_a_published_calculation_is_reused() {
        let fixture = Fixture::new(TABLE, &pair());
        let paths = ["alpha/lib/src/lib.rs"];
        let wanted = SelectRequest {
            today: Some(today()),
            base: SCOPE_BASE.to_owned(),
            head: SCOPE_HEAD.to_owned(),
            event: Some("pull_request".to_owned()),
            files: vec![paths[0].to_owned()],
            ..SelectRequest::default()
        };
        let facts = CommittedFacts { tree: ObjectId(TREE.to_owned()), changes: Some(changed(&paths)) };
        let context = adapter::prepare(&wanted, &flags(), &facts, &fixture).expect("a context");

        let absent = resolve(&wanted, &context, None, &fixture, &fixture).expect("calculated");
        assert_eq!(absent.outcome, fixture.select(&wanted).expect("a plan"), "what select returns");
        let claim = absent.claim.clone().expect("a publishable calculation carries its claim");
        let bytes = canonical_plan(&absent.outcome.plan).into_bytes();
        assert_eq!(claim.selection_sha256, absent.report.selection_sha256);
        let candidate = Candidate {
            source: CandidateSource::Published { producer: producer() },
            claim: claim.clone(),
            selection: Some(bytes.clone()),
        };
        let reused =
            resolve(&wanted, &context, Some(&keyed(&context, vec![candidate.clone()])), &fixture, &NoTools).expect("hit");
        assert_eq!(canonical_plan(&reused.outcome.plan).into_bytes(), bytes);
        // The same document; nested members of a plan read back from its
        // canonical bytes are in code-point order, as `project` prints them.
        assert_eq!(canonical(&reused.outcome.stdout), canonical(&absent.outcome.stdout));

        let key = context.sha256().unwrap().to_owned();
        let with = |change: &dyn Fn(&mut LookupSnapshot)| {
            let mut snapshot = LookupSnapshot { candidates: vec![candidate.clone()], ..LookupSnapshot::default() };
            change(&mut snapshot);
            (key.clone(), snapshot)
        };
        let side = |digest: &str| ConflictingSelection { selection_sha256: digest.to_owned(), producer: producer() };
        let snapshots = [
            ("absent", (key.clone(), LookupSnapshot::default())),
            ("unavailable", with(&|snapshot| snapshot.unavailable.push("r2: timed out".to_owned()))),
            (
                "conflict",
                with(&|snapshot| {
                    snapshot.conflict = Some(PlanConflict {
                        context_sha256: key.clone(),
                        published: side(&claim.selection_sha256),
                        conflicting: side(OTHER),
                        recorded_at: 1_763_510_500,
                    });
                }),
            ),
            (
                "disagreement",
                with(&|snapshot| {
                    let mut other = candidate.clone();
                    other.claim.selection_sha256 = OTHER.to_owned();
                    snapshot.candidates.push(other);
                }),
            ),
            ("invalid", with(&|snapshot| snapshot.candidates[0].selection = None)),
            ("stale-policy", with(&|snapshot| snapshot.candidates[0].claim.next_policy_boundary = Some(today()))),
        ];
        for (code, snapshot) in snapshots {
            let resolved = resolve(&wanted, &context, Some(&snapshot), &fixture, &fixture).expect("calculated");
            assert_eq!(resolved.outcome, absent.outcome, "{code}: the calculated selection");
            assert_eq!(resolved.report.miss.as_ref().map(|miss| miss.code()), Some(code));
            assert!(resolved.report.line().starts_with(&format!("ci-planner: selection calculated: {code}: ")));
            let status = resolved.report.to_json();
            let miss = status.as_object().unwrap().object_of("miss").expect("a miss").clone();
            assert_eq!(miss.str_of("code"), Some(code));
            assert!(resolved.claim.is_some(), "{code}: still publishable");
        }

        let partial = ContextFlags { partial_paths: true, ..flags() };
        let unpublishable = adapter::prepare(&wanted, &partial, &facts, &fixture).unwrap();
        let resolved = resolve(&wanted, &unpublishable, Some(&with(&|_| {})), &fixture, &fixture).expect("calculated");
        assert_eq!(resolved.report.miss.as_ref().map(|miss| miss.code()), Some("unpublishable"));
        assert_eq!((resolved.claim, resolved.report.context_sha256), (None, None));

        let recheck = SelectRequest { event: Some("workflow_dispatch".to_owned()), ..wanted.clone() };
        let mode = ContextFlags { request_mode: Some("recheck".to_owned()), ..flags() };
        let post_merge = adapter::prepare(&recheck, &mode, &facts, &fixture).unwrap();
        let snapshot = (post_merge.sha256().unwrap().to_owned(), LookupSnapshot::default());
        let resolved = resolve(&recheck, &post_merge, Some(&snapshot), &fixture, &fixture).expect("calculated");
        assert_eq!(resolved.report.miss.as_ref().map(|miss| miss.code()), Some("post-merge-fresh"));
        assert!(resolved.claim.is_some(), "post-merge selection is still published");
    }
}

mod bound_apply {
    use super::*;

    fn context_document(context: &PreparedContext) -> PlanningContext {
        read_context_file("ctx.json", adapter::context_text(context).unwrap().as_bytes()).unwrap()
    }

    fn darkmatter_cell() -> CellKey {
        CellKey { package: "darkmatter".into(), environment: "ubuntu-latest".into(), gate: "L1".into() }
    }

    fn passing(cell: &CellKey) -> ci_planner::doc::Object {
        ci_planner::obj! {
            "package" => cell.package.as_str(),
            "environment" => cell.environment.as_str(),
            "gate" => cell.gate.as_str(),
            "origin" => "local",
            "outcome" => "pass",
            "measurements" => "1 passed",
        }
    }

    /// The decision `evidence-client verify` prints for the selection at
    /// `prs/7`, after `edit` changes the result: every cell rejected unless
    /// `accepted`.
    fn decision_text(accepted: Option<&CellKey>, edit: impl FnOnce(&mut VerificationResult)) -> String {
        let selection = validate_selection(&darkmatter(), today()).unwrap();
        let repository = RepositoryContext::rusty_biscuit();
        let plan = Plan::from_value(selection.plan(), "selection").unwrap();
        let request = VerificationRequest::new(
            repository.clone(),
            Scope::PullRequest(7),
            ObjectId(HEAD.to_owned()),
            plan,
            selection.cells().to_vec(),
        )
        .unwrap();
        let decisions = request
            .cells()
            .iter()
            .map(|cell| {
                let state = if Some(cell) == accepted { CellState::Accepted } else { CellState::Rejected };
                CellDecision {
                    cell: cell.clone(),
                    state,
                    reasons: Vec::new(),
                    evidence: (state == CellState::Accepted).then(|| passing(cell)),
                    blocker: None,
                    candidates: Vec::new(),
                }
            })
            .collect();
        let mut result = VerificationResult {
            decisions,
            rejections: vec!["stale-head: an older run".to_owned()],
            policy_digest: evidence_client::git_inputs::policy_digest().to_owned(),
            rounds: 1,
            head: Some(request.head().clone()),
            scope: Some(request.scope().clone()),
            ..VerificationResult::default()
        };
        edit(&mut result);
        let binding = DecisionBinding {
            plan_sha256: selection.sha256().to_owned(),
            base: Some(ObjectId(BASE.to_owned())),
            tree: ObjectId(TREE.to_owned()),
        };
        canonical(&decision_document(&repository, &request, &result, &binding))
    }

    fn verification(accepted: Option<&CellKey>) -> Verification {
        read_verification("decision.json", decision_text(accepted, |_| {}).as_bytes()).expect("a decision")
    }

    fn apply(context: &PlanningContext, verification: &Verification, scope: &Scope) -> Result<ci_planner::Outcome> {
        let bytes = darkmatter();
        apply_bound(&BoundApply {
            selection: &bytes,
            context,
            verification,
            scope,
            overlay_failures: false,
            plan_generation: None,
            resolved_plan: false,
            today: today(),
        })
    }

    fn state_of<'a>(plan: &'a Json, cell: &CellKey) -> Option<&'a str> {
        plan.as_object()?.array_of("cells")?.iter().filter_map(Json::as_object).find_map(|found| {
            (found.str_of("package") == Some(cell.package.as_str())
                && found.str_of("environment") == Some(cell.environment.as_str())
                && found.str_of("gate") == Some(cell.gate.as_str()))
            .then(|| found.str_of("state"))
            .flatten()
        })
    }

    const PR: Scope = Scope::PullRequest(7);

    #[test]
    fn an_accepted_decision_reuses_and_a_later_rejection_restores_execution() {
        let context = context_document(&shared());
        let cell = darkmatter_cell();
        let reused = apply(&context, &verification(Some(&cell)), &PR).expect("applied");
        assert_eq!(state_of(&reused.plan, &cell), Some("reused"));
        let plan = reused.plan.as_object().unwrap();
        assert_eq!(reused.stdout, Json::Object(legacy_scope_document(plan).unwrap()));
        assert_eq!(
            plan.get("evidence_rejections"),
            Some(&Json::Array(vec![Json::string("stale-head: an older run")])),
            "the verification's rejections are recorded"
        );
        let restored = apply(&context, &verification(None), &PR).expect("applied");
        assert_eq!(state_of(&restored.plan, &cell), Some("pending"), "the rejected cell executes again");
    }

    #[test]
    fn a_short_or_reordered_decision_list_is_refused() {
        let context = context_document(&shared());
        let mut short = verification(None);
        short.result.decisions.pop();
        refused(apply(&context, &short, &PR), "evidence-binding: the verifier returned");
        let mut reordered = verification(None);
        reordered.result.decisions.swap(0, 1);
        refused(apply(&context, &reordered, &PR), "evidence-binding: decision 0 is for");
    }

    #[test]
    fn another_policy_or_selection_digest_is_refused() {
        let context = context_document(&shared());
        let mut policy = verification(Some(&darkmatter_cell()));
        policy.result.policy_digest = "0".repeat(64);
        refused(apply(&context, &policy, &PR), "evidence-binding: the decisions were computed under gate-input policy");
        let mut plan = verification(Some(&darkmatter_cell()));
        plan.plan_sha256 = OTHER.to_owned();
        refused(apply(&context, &plan, &PR), &format!("evidence-binding: the verification is of plan {OTHER}"));
    }

    #[test]
    fn a_verification_for_another_context_or_scope_is_refused() {
        let context = context_document(&shared());
        let accepted = verification(Some(&darkmatter_cell()));
        let pushed = PlanningContext { event: "push".to_owned(), ..context.clone() };
        refused(apply(&pushed, &accepted, &PR), "contradicts its planning context: event");
        let moved = PlanningContext { tree: ObjectId("4d".repeat(20)), ..context.clone() };
        refused(apply(&moved, &accepted, &PR), "evidence-binding: the verification is of tree");
        let mut elsewhere = accepted.clone();
        elsewhere.head = ObjectId("a".repeat(40));
        refused(apply(&context, &elsewhere, &PR), "evidence-binding: the verification is of head");
        refused(apply(&context, &accepted, &Scope::Main), "evidence-binding: the verification read scope prs/7");
        let foreign = PlanningContext { repository_id: 7, ..context };
        refused(apply(&foreign, &accepted, &PR), "evidence-binding: the planning context is for repository 7");
    }

    #[test]
    fn a_qualified_failure_leaves_its_cell_executing() {
        let context = context_document(&shared());
        let cell = darkmatter_cell();
        let text = decision_text(None, |result| {
            let evidence = BlockingEvidence {
                kind: BlockingKind::Failure,
                reason: "known-failure: the same inputs failed".to_owned(),
                references: vec![EvidenceReference { identifier: "obs-1".to_owned(), source: "r2:obs-1".to_owned() }],
            };
            result.blocking_evidence.insert(cell.clone(), evidence);
            result.blocked.insert(cell.clone(), "known-failure: the same inputs failed".to_owned());
        });
        let failed = read_verification("decision.json", text.as_bytes()).expect("a decision");
        assert_eq!(failed.result.blocking_evidence.len(), 1, "read back");
        let applied = apply(&context, &failed, &PR).expect("applied");
        assert_eq!(state_of(&applied.plan, &cell), Some("pending"));
        let bytes = darkmatter();
        let overlaid = apply_bound(&BoundApply {
            selection: &bytes,
            context: &context,
            verification: &failed,
            scope: &PR,
            overlay_failures: true,
            plan_generation: None,
            resolved_plan: true,
            today: today(),
        });
        refused(overlaid, "--overlay-failures needs a main-scope post-merge selection");
    }

    #[test]
    fn another_plan_generation_is_refused() {
        let bytes = darkmatter();
        let context = context_document(&shared());
        let result = apply_bound(&BoundApply {
            selection: &bytes,
            context: &context,
            verification: &verification(None),
            scope: &PR,
            overlay_failures: false,
            plan_generation: Some(11),
            resolved_plan: false,
            today: today(),
        });
        refused(result, "scope-schema: the carried plan is version 10, this path requires 11");
    }

    #[test]
    fn a_read_decision_keeps_what_the_verifier_decided() {
        let cell = darkmatter_cell();
        let read = verification(Some(&cell));
        assert_eq!(read.scope, PR);
        assert_eq!((read.head.0.as_str(), read.tree.0.as_str()), (HEAD, TREE));
        assert_eq!(read.plan_sha256, biscuit_hash::sha256_hash_bytes(&darkmatter()));
        let accepted: Vec<&CellKey> =
            read.result.decisions.iter().filter(|decision| decision.state == CellState::Accepted).map(|d| &d.cell).collect();
        assert_eq!(accepted, [&cell]);
        assert_eq!(read.result.policy_digest, evidence_client::git_inputs::policy_digest());
        assert_eq!(read.result.rejections, ["stale-head: an older run"]);
    }

    #[test]
    fn malformed_decisions_are_refused_at_their_location() {
        let control = decision_text(None, |_| {});
        let cases = [
            (edited(&control, |root| { root.remove("cells"); }), "/cells is required"),
            (edited(&control, |root| { root.insert("plan_sha256", Json::Null); }), "/plan_sha256 is null"),
            (edited(&control, |root| { root.insert("cells", ci_planner::obj! {}); }), "/cells must be a list"),
            (edited(&control, |root| { root.insert("scope", ""); }), "/scope must be main"),
            (edited(&control, |root| { root.insert("schema_version", 2u64); }), "incompatible decision version 2"),
            (
                edited(&control, |root| {
                    let Some(Json::Array(cells)) = root.get_mut("cells") else { panic!("cells") };
                    cells[0].as_object_mut().unwrap().insert("state", "reused");
                }),
                "/cells/0/state",
            ),
            (
                edited(&control, |root| {
                    let Some(Json::Array(cells)) = root.get_mut("cells") else { panic!("cells") };
                    cells[0].as_object_mut().unwrap().insert(
                        "blocking_evidence",
                        ci_planner::obj! { "kind" => "conflict", "reason" => "r", "references" => Json::Array(Vec::new()) },
                    );
                }),
                "/cells/0/blocking_evidence: disagrees",
            ),
            (format!(r#"{{"kind":"decision",{}"#, &control[1..]), "duplicate"),
            (format!("{control}x"), "(document)"),
        ];
        for (text, detail) in cases {
            let error = refused(read_verification("decision.json", text.as_bytes()), detail);
            assert!(error.to_string().starts_with("decision.json: "), "{error}");
            assert_eq!(error.exit_code(), 1);
        }
    }

    #[test]
    fn scopes_parse_only_from_their_labels() {
        assert_eq!(adapter::parse_scope("main"), Some(Scope::Main));
        assert_eq!(adapter::parse_scope("prs/12"), Some(Scope::PullRequest(12)));
        assert_eq!(adapter::parse_scope(&format!("branches/{OTHER}")), Some(Scope::Branch { digest: OTHER.to_owned() }));
        for label in ["", "prs/0", "prs/012", "prs/x", "branches/abc", "Main"] {
            assert_eq!(adapter::parse_scope(label), None, "{label:?}");
        }
    }
}
