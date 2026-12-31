//! L1: protected selection publication (`plan_publication`), the shared
//! candidate collection readers use, and the inbox and hosted producers of
//! a shared selection.
//!
//! Publication runs against the conditional [`MemoryStore`], with scripted
//! hooks for failed writes, lost responses, and racing writers. Inbox
//! submissions are staged in a temporary bare repository and attributed by
//! a scripted forge through the shared `verify_submission`; hosted runs use
//! [`StubForge`].

use std::collections::BTreeMap;
use std::sync::Mutex;

use async_trait::async_trait;
use evidence_client::canonical::{canonical, load_strict};
use evidence_client::contracts::Document;
use evidence_client::git_inputs::{GixObjects, ObjectId};
use evidence_client::hosted::{IngestFailure, PRISTINE_SELECTION_CLAIM, PRISTINE_SELECTION_MEMBER, WORKFLOW_PATH};
use evidence_client::inbox::{ValidatedSubmission, prepare_selection};
use evidence_client::keys::{Keys, RepositoryContext};
use evidence_client::pending::{MemberRef, SourceContext};
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::{
    BUILD_KEY_VERSION, CandidateSource, ChangeInventory, DiffKind, PlanEnvelope, PlanningContext, Producer, ProducerKind,
    SelectionClaim,
};
use evidence_client::plan_publication::{
    PublishOutcome, check_selection, collect_candidates, collect_run_selection, publish_commit_plan, publish_selection,
    publish_submission_selection, submission_producer,
};
use evidence_client::provenance::{
    Activity, ActivityKind, ActivityPage, Actor, IngestionReceipt, InboxForge, InboxRef, InboxRefPage, Permission,
    ProvenanceOutcome, ReceiptSelection, RuleFact, acknowledge, record_selection_ingestion, verify_submission,
};
use evidence_client::qualification::VerifiedInbox;
use evidence_client::storage::plans::{get_commit_plan, get_lookup};
use evidence_client::EvidenceError;
use serde_json::{Value, json};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::stub_forge::StubForge;
use crate::common::{Commits, ready};

/// `test_schema.plan()`, the shared valid version-10 plan (see
/// `plan_contract.rs`), whose `head` each fixture replaces.
const PLAN: &str = r#"{"schema_version":10,"base":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","head":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","change_class":"package","change_inventory":{"diff_available":true,"paths":{"configuration":[],"documentation":[],"source":["claudine/lib/src/lib.rs"],"other":[]},"counts":{"configuration":0,"documentation":0,"source":1,"other":0,"total":1},"deleted":[]},"full_scope":false,"full_scope_gates":[],"areas":[{"area":"claudine","selection_reason":"source change under claudine/","packages":["claudine"],"execution_path":"rows"}],"packages":[{"package":"claudine","area":"claudine","selection_reason":"source change in claudine/lib/src/lib.rs","gates":["lint","check","L1"],"targets":["lib","test"],"tiers":["L1"],"test_args":"","check_args":"-p claudine","l2_backends":[],"runner_tools":[],"archive_includes":[],"sidecars":[],"companion_suites":[],"l1_include_slow":false,"native":{}}],"source_packages":["claudine"],"reverse_dependencies":["claudine-cli"],"environments":[{"name":"ubuntu-latest","runner":"ubuntu-latest","native_key":"ubuntu-latest","capabilities":{"tmux":true,"headless_browser":true,"node_pnpm":true,"archive_only":false}},{"name":"windows-latest","runner":"windows-latest","native_key":"windows-latest","capabilities":{"tmux":false,"headless_browser":false,"node_pnpm":false,"archive_only":false}},{"name":"macos-latest","runner":"macos-latest","native_key":"macos-latest","capabilities":{"tmux":true,"headless_browser":false,"node_pnpm":false,"archive_only":false}},{"name":"wsl2-ubuntu","runner":"windows-latest","native_key":"ubuntu-latest","capabilities":{"tmux":false,"headless_browser":false,"node_pnpm":false,"archive_only":true}}],"cells":[{"package":"claudine","area":"claudine","environment":"ubuntu-latest","gate":"L1","execution":"execute","origin":"ci","state":"pending","reusable":true,"target_kinds":["lib","test"],"compile_coverage_from":"L1","selection_reason":"source package on a required environment","build":"0123456789abcdef","profile":"ci"}],"builds":[{"key":"0123456789abcdef","package":"claudine","producer":"ubuntu-latest","artifact":"build-claudine-ubuntu-latest-0123456789abcdef","compatible_environments":["ubuntu-latest"],"compatibility_reason":"x86_64-unknown-linux-gnu archive produced on ubuntu-latest","consumers":[{"environment":"ubuntu-latest","gate":"L1"}],"identity":{"source_commit":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","lockfile":"fedcba9876543210","rust":"1.97.1","nextest":"latest","host":"x86_64-unknown-linux-gnu","target":"x86_64-unknown-linux-gnu","profile":"test","rustflags":"","cargo_config":[],"linker":"cc","archive_format":"tar.zst","package":"claudine","target_kinds":["lib","test"],"features":"","native":[],"archive_includes":[],"sidecars":[]}}],"accepted_evidence":[],"skip_policy":{"source":".github/ci/ci-baseline.toml","content_hash":"0123456789abcdef","entries":[]},"policy_gaps":[],"prohibited_cells":[],"job_estimate":3,"preflight_os":["ubuntu-latest"],"preflight_reason":"package-local change","flags":{}}"#;

const BASE: &str = "1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a";
const POLICY: &str = "5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e";
const APPROVALS: &str = "6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f";
const NOW: u64 = 1_795_000_000;

fn keys() -> Keys {
    Keys::new(&RepositoryContext::rusty_biscuit())
}

/// The canonical plan of `head`; `reason` varies the bytes for a
/// disagreeing selection.
pub(crate) fn plan(head: &str, reason: &str) -> Vec<u8> {
    let mut value: Value = serde_json::from_str(PLAN).expect("plan");
    value["head"] = json!(head);
    value["preflight_reason"] = json!(reason);
    let loaded = load_strict(value.to_string().as_bytes(), 1 << 24).expect("loads");
    canonical(&loaded).into_bytes()
}

fn context(repository_id: u64, head: &ObjectId, tree: &ObjectId, event: &str) -> PlanningContext {
    PlanningContext {
        repository_id,
        integration_ref: "refs/heads/main".to_owned(),
        base: Some(ObjectId(BASE.to_owned())),
        head: head.clone(),
        tree: tree.clone(),
        diff_kind: DiffKind::Computed,
        change_inventory_sha256: ChangeInventory::new(&["claudine/lib/src/lib.rs".to_owned()], &[], &[]).sha256(),
        event: event.to_owned(),
        request_mode: None,
        full_workspace: false,
        all_environments: false,
        environments: Vec::new(),
        whole_run_proof: None,
        planner_policy_sha256: POLICY.to_owned(),
        approval_state_sha256: APPROVALS.to_owned(),
        post_merge_proof: None,
        resolved_plan_version: 10,
        build_key_version: BUILD_KEY_VERSION,
    }
}

fn claim_of(context: PlanningContext, selection: &[u8]) -> SelectionClaim {
    let member = MemberRef::of(selection);
    SelectionClaim {
        context,
        selection_sha256: member.sha256,
        selection_bytes: member.bytes,
        policy_evaluated_on: PolicyDate::parse("2026-11-25").expect("date"),
        next_policy_boundary: None,
        exclusion_expiries: Vec::new(),
    }
}

/// A valid claim and selection for `source`, as the hook would submit it.
pub(crate) fn selection_for(source: &SourceContext) -> (SelectionClaim, Vec<u8>) {
    selection_variant(source, "package-local change")
}

fn selection_variant(source: &SourceContext, reason: &str) -> (SelectionClaim, Vec<u8>) {
    let selection = plan(&source.head.0, reason);
    let claim = claim_of(context(source.repository_id, &source.head, &source.tree, "pull_request"), &selection);
    (claim, selection)
}

fn producer(id: &str) -> Producer {
    let kind = if id.contains('/') { ProducerKind::WorkflowRun } else { ProducerKind::InboxSubmission };
    Producer { kind, id: id.to_owned(), started_at: 1_794_000_000 }
}

/// A source context naming fixed IDs, for store-only tests.
fn fixed_source() -> SourceContext {
    SourceContext {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        reference: "refs/heads/topic".to_owned(),
        head: ObjectId("2b".repeat(20)),
        tree: ObjectId("3c".repeat(20)),
    }
}

fn publish(store: &MemoryStore, claim: &SelectionClaim, selection: &[u8], id: &str) -> Result<PublishOutcome, EvidenceError> {
    ready(publish_selection(store, &keys(), claim, selection, producer(id), NOW))
}

fn lookup_key(claim: &SelectionClaim) -> String {
    keys().plan_context(&claim.context_sha256().unwrap()).unwrap().0
}

fn conflict_key(claim: &SelectionClaim) -> String {
    keys().plan_conflict(&claim.context_sha256().unwrap()).unwrap().0
}

fn plan_key(claim: &SelectionClaim) -> String {
    keys().plan(&claim.selection_sha256).unwrap().0
}

fn stored_lookup(store: &MemoryStore, claim: &SelectionClaim) -> Option<PlanEnvelope> {
    ready(get_lookup(store, &keys(), &claim.context_sha256().unwrap())).unwrap().map(|(envelope, _)| envelope)
}

const SUBMISSION_A: &str = "8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b";
const SUBMISSION_B: &str = "9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c";

mod commit_lists {
    use super::*;

    const HEAD: &str = "2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b";

    fn publish(store: &MemoryStore, list: &[u8], now: u64) -> Result<String, EvidenceError> {
        let today = PolicyDate::parse("2026-11-25").expect("date");
        ready(publish_commit_plan(store, &keys(), list, today, now)).map(|record| record.plan_sha256)
    }

    fn fetch(store: &MemoryStore) -> Option<Vec<u8>> {
        ready(get_commit_plan(store, &keys(), &ObjectId(HEAD.to_owned()))).expect("readable").map(|(_, bytes)| bytes)
    }

    #[test]
    fn a_list_is_found_by_its_commit_and_storing_it_again_changes_nothing() {
        let store = MemoryStore::new();
        let list = plan(HEAD, "package-local change");
        assert_eq!(fetch(&store), None);
        let digest = publish(&store, &list, NOW).expect("stored");
        assert_eq!(fetch(&store), Some(list.clone()));
        let record = store.bytes(&format!("rb/plans/commits/{HEAD}.json")).expect("record");
        assert_eq!(publish(&store, &list, NOW + 60).expect("stored again"), digest);
        assert_eq!(store.bytes(&format!("rb/plans/commits/{HEAD}.json")).expect("record"), record);
    }

    #[test]
    fn a_different_list_for_the_same_commit_is_refused_naming_both_and_the_first_stays() {
        let store = MemoryStore::new();
        let (first, second) = (plan(HEAD, "package-local change"), plan(HEAD, "another reason"));
        let stored = publish(&store, &first, NOW).expect("stored");
        let error = publish(&store, &second, NOW).expect_err("a second list").to_string();
        assert!(error.contains(&stored) && error.contains(&MemberRef::of(&second).sha256) && error.contains(HEAD), "{error}");
        assert_eq!(fetch(&store), Some(first));
    }

    #[test]
    fn a_list_that_already_credits_results_or_is_not_a_plan_is_refused_before_any_write() {
        let store = MemoryStore::new();
        let mut credited: Value = serde_json::from_slice(&plan(HEAD, "r")).expect("plan");
        credited["cells"][0]["state"] = json!("satisfied");
        credited["accepted_evidence"] = json!([{"package": "claudine"}]);
        let credited = canonical(&load_strict(credited.to_string().as_bytes(), 1 << 24).expect("loads")).into_bytes();
        for bytes in [credited, b"{}".to_vec()] {
            assert!(matches!(publish(&store, &bytes, NOW), Err(EvidenceError::InvalidInput(_))));
        }
        assert!(store.keys().is_empty());
    }

    #[test]
    fn a_lost_response_is_read_back_and_a_missing_list_is_never_reported_as_no_list() {
        let store = MemoryStore::new();
        let list = plan(HEAD, "package-local change");
        store.hook(Op::PutCreate, "rb/plans/commits/", 1, |_| {
            Some(Fault::LoseResponse(EvidenceError::Unavailable("response lost".to_owned())))
        });
        let digest = publish(&store, &list, NOW).expect("the write committed");
        ready(evidence_client::ObjectStore::delete(&store, &keys().plan(&digest).unwrap())).expect("deleted");
        let found = ready(get_commit_plan(&store, &keys(), &ObjectId(HEAD.to_owned())));
        assert!(matches!(found, Err(EvidenceError::Missing(_))), "{found:?}");
    }
}

mod publication {
    use super::*;

    #[test]
    fn bytes_are_stored_before_the_lookup_and_a_repeat_is_the_same_publication() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        assert_eq!(publish(&store, &claim, &selection, SUBMISSION_A).unwrap(), PublishOutcome::Published);
        let creates: Vec<String> =
            store.calls().into_iter().filter(|(op, _)| *op == Op::PutCreate).map(|(_, key)| key).collect();
        assert_eq!(creates, [plan_key(&claim), lookup_key(&claim)]);
        assert_eq!(store.bytes(&plan_key(&claim)).unwrap(), selection);
        let first = store.bytes(&lookup_key(&claim)).unwrap();
        assert_eq!(stored_lookup(&store, &claim).unwrap(), claim.clone().publish(producer(SUBMISSION_A)));

        assert_eq!(publish(&store, &claim, &selection, SUBMISSION_A).unwrap(), PublishOutcome::Published);
        assert_eq!(store.bytes(&lookup_key(&claim)).unwrap(), first);
        assert!(store.bytes(&conflict_key(&claim)).is_none());
    }

    #[test]
    fn a_failure_before_the_lookup_write_leaves_no_lookup_and_a_retry_publishes() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        store.hook(Op::PutCreate, "rb/plans/sha256/", 1, |_| {
            Some(Fault::Fail(EvidenceError::Unavailable("connection reset".to_owned())))
        });
        assert!(matches!(publish(&store, &claim, &selection, SUBMISSION_A), Err(EvidenceError::Unavailable(_))));
        assert!(store.keys().is_empty());
        assert_eq!(publish(&store, &claim, &selection, SUBMISSION_A).unwrap(), PublishOutcome::Published);
    }

    #[test]
    fn a_failure_after_the_lookup_write_is_not_success_and_a_retry_confirms_it() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        store.hook(Op::Get, "rb/plans/context/", 1, |_| Some(Fault::Fail(EvidenceError::Unavailable("timeout".to_owned()))));
        assert!(publish(&store, &claim, &selection, SUBMISSION_A).is_err());
        assert!(store.bytes(&lookup_key(&claim)).is_some());
        assert_eq!(publish(&store, &claim, &selection, SUBMISSION_A).unwrap(), PublishOutcome::Published);

        // The final reread of the selection bytes is part of success: the
        // first read reconciles the existing bytes, the second rereads them.
        store.hook(Op::Get, "rb/plans/sha256/", 1, |_| None);
        let key = plan_key(&claim);
        store.hook(Op::Get, "rb/plans/sha256/", 1, move |objects| {
            objects.remove(&key);
            None
        });
        assert!(matches!(publish(&store, &claim, &selection, SUBMISSION_A), Err(EvidenceError::Missing(_))));
    }

    #[test]
    fn lost_responses_of_the_bytes_and_the_lookup_are_read_back() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        for prefix in ["rb/plans/sha256/", "rb/plans/context/"] {
            store.hook(Op::PutCreate, prefix, 1, |_| {
                Some(Fault::LoseResponse(EvidenceError::Unavailable("response lost".to_owned())))
            });
        }
        assert_eq!(publish(&store, &claim, &selection, SUBMISSION_A).unwrap(), PublishOutcome::Published);
        assert_eq!(stored_lookup(&store, &claim).unwrap().producer, producer(SUBMISSION_A));

        // A write that failed without committing is read back as absent.
        let store = MemoryStore::new();
        store.hook(Op::PutCreate, "rb/plans/context/", 1, |_| {
            Some(Fault::Fail(EvidenceError::Unavailable("refused".to_owned())))
        });
        let error = publish(&store, &claim, &selection, SUBMISSION_A).unwrap_err();
        assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
        assert!(store.bytes(&lookup_key(&claim)).is_none());
    }

    #[test]
    fn a_concurrent_producer_of_the_same_selection_is_an_idempotent_success() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        let racer = claim.clone().publish(producer("19000000001/1")).to_canonical().unwrap();
        let key = lookup_key(&claim);
        store.hook(Op::PutCreate, "rb/plans/context/", 1, move |objects| {
            objects.insert(&key, racer.clone());
            None
        });
        assert_eq!(publish(&store, &claim, &selection, SUBMISSION_A).unwrap(), PublishOutcome::AlreadyPublished);
        assert_eq!(stored_lookup(&store, &claim).unwrap().producer, producer("19000000001/1"));
        assert!(store.bytes(&conflict_key(&claim)).is_none());
    }

    #[test]
    fn a_conflicting_selection_keeps_the_original_lookup_and_records_one_immutable_marker() {
        let store = MemoryStore::new();
        let (first, first_bytes) = selection_for(&fixed_source());
        let (second, second_bytes) = selection_variant(&fixed_source(), "a disagreeing planner");
        let (third, third_bytes) = selection_variant(&fixed_source(), "a third planner");
        assert_eq!(first.context_sha256().unwrap(), second.context_sha256().unwrap());
        assert_eq!(publish(&store, &first, &first_bytes, SUBMISSION_A).unwrap(), PublishOutcome::Published);
        let original = store.bytes(&lookup_key(&first)).unwrap();

        store.hook(Op::PutCreate, "rb/plans/conflicts/", 1, |_| {
            Some(Fault::LoseResponse(EvidenceError::Unavailable("response lost".to_owned())))
        });
        let PublishOutcome::Conflicted(marker) = publish(&store, &second, &second_bytes, SUBMISSION_B).unwrap() else {
            panic!("a different selection is a conflict");
        };
        assert_eq!(store.bytes(&lookup_key(&first)).unwrap(), original);
        assert_eq!(store.bytes(&plan_key(&second)).unwrap(), second_bytes);
        assert_eq!((marker.published.selection_sha256.as_str(), &marker.published.producer), (first.selection_sha256.as_str(), &producer(SUBMISSION_A)));
        assert_eq!((marker.conflicting.selection_sha256.as_str(), &marker.conflicting.producer), (second.selection_sha256.as_str(), &producer(SUBMISSION_B)));
        assert_eq!(marker.recorded_at, NOW);
        let recorded = store.bytes(&conflict_key(&first)).unwrap();

        // A later disagreement finds the durable marker and changes nothing.
        let Ok(PublishOutcome::Conflicted(again)) = publish(&store, &third, &third_bytes, "19000000001/2") else {
            panic!("the context stays conflicted");
        };
        assert_eq!(again, marker);
        assert_eq!(store.bytes(&conflict_key(&first)).unwrap(), recorded);
        assert_eq!(store.bytes(&lookup_key(&first)).unwrap(), original);
        // The original selection publishes as before, and the marker stands.
        assert_eq!(publish(&store, &first, &first_bytes, "19000000001/3").unwrap(), PublishOutcome::AlreadyPublished);
        assert_eq!(store.bytes(&conflict_key(&first)).unwrap(), recorded);
    }

    #[test]
    fn a_refused_write_is_an_error_and_writes_no_lookup() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        store.hook(Op::PutCreate, "rb/plans/context/", 1, |_| {
            Some(Fault::Fail(EvidenceError::Unauthorized("HTTP 403".to_owned())))
        });
        assert!(matches!(publish(&store, &claim, &selection, SUBMISSION_A), Err(EvidenceError::Unauthorized(_))));
        assert!(store.bytes(&lookup_key(&claim)).is_none());
    }

    #[test]
    fn an_invalid_scope_or_revision_is_refused_before_any_write() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        let mut other_head = claim.clone();
        other_head.context.head = ObjectId("4d".repeat(20));
        let mut other_repository = claim.clone();
        other_repository.context.repository_id += 1;
        let mut other_digest = claim.clone();
        other_digest.selection_sha256 = "7a".repeat(32);
        let mut other_version = claim.clone();
        other_version.context.resolved_plan_version = 11;
        let pretty = serde_json::to_vec_pretty(&serde_json::from_slice::<Value>(&selection).unwrap()).unwrap();
        let mut invalid: Value = serde_json::from_slice(&selection).unwrap();
        invalid.as_object_mut().unwrap().remove("cells");
        let invalid = canonical(&load_strict(invalid.to_string().as_bytes(), 1 << 24).unwrap()).into_bytes();
        for (name, claim, bytes) in [
            ("claim head is not the plan head", other_head, selection.clone()),
            ("another repository", other_repository, selection.clone()),
            ("digest mismatch", other_digest, selection.clone()),
            ("another plan generation", other_version, selection.clone()),
            ("non-canonical plan", claim_of(claim.context.clone(), &pretty), pretty),
            ("invalid plan", claim_of(claim.context.clone(), &invalid), invalid),
        ] {
            let error = publish(&store, &claim, &bytes, SUBMISSION_A).unwrap_err();
            assert!(matches!(error, EvidenceError::InvalidInput(_)), "{name}: {error}");
        }
        assert!(store.keys().is_empty());
        assert!(check_selection(&claim, &selection).is_ok());
    }
}

/// A scripted forge for one inbox ref: its current tip, one creation
/// activity, active rules, and the submitter's permission.
struct InboxFixture {
    current: Mutex<Option<InboxRef>>,
    creation: Activity,
    role: &'static str,
}

impl InboxFixture {
    fn for_submission(submission: &ValidatedSubmission, role: &'static str) -> Self {
        let candidate = InboxRef { reference: submission.reference().to_owned(), commit: submission.commit().clone() };
        Self {
            creation: Activity {
                id: 9,
                reference: candidate.reference.clone(),
                before: ObjectId("0".repeat(40)),
                after: candidate.commit.clone(),
                timestamp: "2026-11-19T20:00:00Z".to_owned(),
                kind: ActivityKind::Creation,
                actor: Some(Actor { id: 8, login: "fixture-admin".to_owned() }),
            },
            current: Mutex::new(Some(candidate)),
            role,
        }
    }

    fn set(&self, reference: Option<InboxRef>) {
        *self.current.lock().expect("lock") = reference;
    }

    fn current(&self) -> Option<InboxRef> {
        self.current.lock().expect("lock").clone()
    }

    fn verify(&self, submission: ValidatedSubmission) -> ProvenanceOutcome<ValidatedSubmission> {
        let candidate = self.current().expect("an open ref");
        ready(verify_submission(self, RepositoryContext::rusty_biscuit().repository_id, &candidate, async { Ok(submission) }))
    }

    fn verified(&self, submission: ValidatedSubmission) -> VerifiedInbox {
        match self.verify(submission) {
            ProvenanceOutcome::Verified { provenance, submission } => VerifiedInbox { provenance: *provenance, submission },
            other => panic!("expected a verified submission, got {other:?}"),
        }
    }
}

#[async_trait]
impl InboxForge for InboxFixture {
    async fn repository_id(&self) -> Result<u64, EvidenceError> {
        Ok(RepositoryContext::rusty_biscuit().repository_id)
    }
    async fn inbox_refs(&self, _: Option<&str>) -> Result<InboxRefPage, EvidenceError> {
        Ok(InboxRefPage { entries: self.current().into_iter().collect(), next: None })
    }
    async fn inbox_ref(&self, reference: &str) -> Result<Option<InboxRef>, EvidenceError> {
        Ok(self.current().filter(|current| current.reference == reference))
    }
    async fn activity(&self, _: &str, _: Option<&str>) -> Result<ActivityPage, EvidenceError> {
        Ok(ActivityPage { entries: vec![self.creation.clone()], next: None })
    }
    async fn active_rules(&self, _: &str) -> Result<Vec<RuleFact>, EvidenceError> {
        Ok(["creation", "update", "deletion"].into_iter().map(|kind| RuleFact { ruleset_id: 11, kind: kind.to_owned() }).collect())
    }
    async fn permission(&self, _: &str) -> Result<Option<Permission>, EvidenceError> {
        Ok(Some(Permission { actor_id: 8, actor_type: "User".to_owned(), role: self.role.to_owned() }))
    }
}

/// A bare repository holding one tested commit.
struct Repository {
    _temp: tempfile::TempDir,
    git: GixObjects,
    source: SourceContext,
}

impl Repository {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let repository = gix::init_bare(temp.path()).unwrap();
        let tree = repository.write_object(gix::objs::Tree::empty()).unwrap().detach();
        let head = crate::inbox::commit(&repository, tree, None, "Tested source\n");
        let source = SourceContext {
            repository_id: RepositoryContext::rusty_biscuit().repository_id,
            reference: "refs/heads/topic".to_owned(),
            head,
            tree: ObjectId(tree.to_hex().to_string()),
        };
        Self { git: GixObjects::open(temp.path()).unwrap(), _temp: temp, source }
    }

    fn stage(&self, claim: &SelectionClaim, selection: &[u8]) -> ValidatedSubmission {
        ready(prepare_selection(&self.git, &self.source, "ubuntu-latest", claim, selection)).unwrap()
    }
}

/// The acknowledgment's exact-lease delete, closing `forge`'s ref.
fn deleting(forge: &InboxFixture) -> impl FnOnce(&InboxRef) -> Result<(), EvidenceError> + '_ {
    move |candidate| {
        assert_eq!(forge.current().as_ref(), Some(candidate), "the lease names the verified commit");
        forge.set(None);
        Ok(())
    }
}

fn receipt_of(claim: &SelectionClaim) -> ReceiptSelection {
    ReceiptSelection { context_sha256: claim.context_sha256().unwrap(), selection_sha256: claim.selection_sha256.clone() }
}

mod inbox_ingestion {
    use super::*;

    #[test]
    fn an_open_trusted_selection_is_a_candidate_before_ingestion_and_the_published_one_after_acknowledgment() {
        let repository = Repository::new();
        let context = RepositoryContext::rusty_biscuit();
        let (claim, selection) = selection_for(&repository.source);
        let submission = repository.stage(&claim, &selection);
        let forge = InboxFixture::for_submission(&submission, "admin");
        let verified = forge.verified(submission);
        let digest = claim.context_sha256().unwrap();
        let submission_id = verified.provenance.candidate().content_id().unwrap().to_owned();

        let store = MemoryStore::new();
        let before = ready(collect_candidates(Some(&store), &keys(), &digest, std::slice::from_ref(&verified)));
        assert!(before.unavailable.is_empty() && before.conflict.is_none());
        assert_eq!(before.candidates.len(), 1);
        assert_eq!(before.candidates[0].source, CandidateSource::OpenSubmission { submission_id: submission_id.clone() });
        assert_eq!((&before.candidates[0].claim, before.candidates[0].selection.as_deref()), (&claim, Some(selection.as_slice())));

        let outcome = ready(publish_submission_selection(&store, &context, &forge, &verified, NOW)).unwrap();
        assert_eq!(outcome, PublishOutcome::Published);
        let key = ready(record_selection_ingestion(&store, &context, &verified.provenance, receipt_of(&claim))).unwrap();
        ready(acknowledge(&store, &context, &forge, &verified.provenance, &key, deleting(&forge))).unwrap();
        assert_eq!(forge.current(), None);

        let after = ready(collect_candidates(Some(&store), &keys(), &digest, &[]));
        assert!(after.unavailable.is_empty() && after.conflict.is_none());
        let [candidate] = after.candidates.as_slice() else { panic!("{after:?}") };
        let expected = Producer { kind: ProducerKind::InboxSubmission, id: submission_id, started_at: 1_795_118_400 };
        assert_eq!(candidate.source, CandidateSource::Published { producer: expected.clone() });
        assert_eq!(submission_producer(&context, &verified).unwrap(), expected);
        assert_eq!((&candidate.claim, candidate.selection.as_deref()), (&claim, Some(selection.as_slice())));
    }

    #[test]
    fn a_durable_conflict_is_acknowledged_and_its_marker_survives_the_branch() {
        let repository = Repository::new();
        let context = RepositoryContext::rusty_biscuit();
        let store = MemoryStore::new();
        let (published, published_bytes) = selection_for(&repository.source);
        publish(&store, &published, &published_bytes, "19000000001/1").unwrap();
        let (claim, selection) = selection_variant(&repository.source, "a disagreeing planner");
        let submission = repository.stage(&claim, &selection);
        let forge = InboxFixture::for_submission(&submission, "admin");
        let verified = forge.verified(submission);

        let PublishOutcome::Conflicted(marker) = ready(publish_submission_selection(&store, &context, &forge, &verified, NOW)).unwrap()
        else {
            panic!("a disagreeing submission is a durable conflict");
        };
        let key = ready(record_selection_ingestion(&store, &context, &verified.provenance, receipt_of(&claim))).unwrap();
        ready(acknowledge(&store, &context, &forge, &verified.provenance, &key, deleting(&forge))).unwrap();
        assert_eq!(forge.current(), None);

        let digest = claim.context_sha256().unwrap();
        let snapshot = ready(collect_candidates(Some(&store), &keys(), &digest, &[]));
        assert_eq!(snapshot.conflict, Some(marker));
        assert_eq!(snapshot.candidates[0].claim, published);
    }

    #[test]
    fn a_non_durable_publication_writes_no_receipt_and_the_branch_stays() {
        let repository = Repository::new();
        let context = RepositoryContext::rusty_biscuit();
        let (claim, selection) = selection_for(&repository.source);
        let submission = repository.stage(&claim, &selection);
        let forge = InboxFixture::for_submission(&submission, "admin");
        let verified = forge.verified(submission);
        let store = MemoryStore::new();
        store.hook(Op::PutCreate, "rb/plans/context/", 1, |_| {
            Some(Fault::Fail(EvidenceError::Unauthorized("HTTP 403: the writer credential was refused".to_owned())))
        });
        let error = ready(publish_submission_selection(&store, &context, &forge, &verified, NOW)).unwrap_err();
        assert!(matches!(error, EvidenceError::Unauthorized(_)), "{error}");
        assert!(store.keys().iter().all(|key| !key.starts_with("rb/inbox/")));
        // Ingestion acknowledges only through a stored receipt, so the ref
        // cannot be closed.
        let expected = format!("rb/inbox/ingested/{}/9.json", verified.provenance.candidate().content_id().unwrap());
        let key = evidence_client::storage::ObjectKey(expected);
        let no_delete = |_: &InboxRef| -> Result<(), EvidenceError> { panic!("a non-durable publication never deletes") };
        assert!(matches!(ready(acknowledge(&store, &context, &forge, &verified.provenance, &key, no_delete)), Err(EvidenceError::Missing(_))));
        assert!(forge.current().is_some());
    }

    #[test]
    fn a_moved_or_closed_ref_is_not_published() {
        let repository = Repository::new();
        let context = RepositoryContext::rusty_biscuit();
        let (claim, selection) = selection_for(&repository.source);
        let submission = repository.stage(&claim, &selection);
        let forge = InboxFixture::for_submission(&submission, "admin");
        let verified = forge.verified(submission);
        let store = MemoryStore::new();
        let moved = InboxRef { reference: verified.provenance.candidate().reference.clone(), commit: ObjectId("c".repeat(40)) };
        for current in [Some(moved), None] {
            forge.set(current);
            let error = ready(publish_submission_selection(&store, &context, &forge, &verified, NOW)).unwrap_err();
            assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
            assert!(store.keys().is_empty());
        }
    }

    #[test]
    fn an_untrusted_or_unbound_submission_is_never_a_candidate_or_a_conflict() {
        let repository = Repository::new();
        let context = RepositoryContext::rusty_biscuit();
        let store = MemoryStore::new();
        let (published, published_bytes) = selection_for(&repository.source);
        publish(&store, &published, &published_bytes, "19000000001/1").unwrap();
        let digest = published.context_sha256().unwrap();

        // A writer without admin permission is refused by verification, so
        // its disagreeing submission never reaches a reader or the writer.
        let (claim, selection) = selection_variant(&repository.source, "an untrusted planner");
        let untrusted = repository.stage(&claim, &selection);
        let forge = InboxFixture::for_submission(&untrusted, "write");
        assert!(matches!(forge.verify(untrusted.clone()), ProvenanceOutcome::Terminal { .. }));

        // Provenance of one submission never vouches for another's payload.
        let (trusted_claim, trusted_bytes) = selection_for(&repository.source);
        let trusted = repository.stage(&trusted_claim, &trusted_bytes);
        let trusted_forge = InboxFixture::for_submission(&trusted, "admin");
        let unbound = VerifiedInbox { provenance: trusted_forge.verified(trusted).provenance, submission: untrusted };
        let snapshot = ready(collect_candidates(Some(&store), &keys(), &digest, std::slice::from_ref(&unbound)));
        assert_eq!(snapshot.candidates.len(), 1);
        assert!(matches!(snapshot.candidates[0].source, CandidateSource::Published { .. }));
        assert!(snapshot.conflict.is_none());
        let error = ready(publish_submission_selection(&store, &context, &trusted_forge, &unbound, NOW)).unwrap_err();
        assert!(matches!(error, EvidenceError::Integrity(_)), "{error}");
        assert!(store.bytes(&conflict_key(&published)).is_none());
    }

    #[test]
    fn the_selection_receipt_binds_no_cells_and_replays() {
        let repository = Repository::new();
        let context = RepositoryContext::rusty_biscuit();
        let (claim, selection) = selection_for(&repository.source);
        let submission = repository.stage(&claim, &selection);
        let verified = InboxFixture::for_submission(&submission, "admin").verified(submission);
        let store = MemoryStore::new();
        store.hook(Op::PutCreate, "rb/inbox/ingested/", 1, |_| {
            Some(Fault::LoseResponse(EvidenceError::Unavailable("response lost".to_owned())))
        });
        let key = ready(record_selection_ingestion(&store, &context, &verified.provenance, receipt_of(&claim))).unwrap();
        assert_eq!(ready(record_selection_ingestion(&store, &context, &verified.provenance, receipt_of(&claim))).unwrap(), key);
        let bytes = store.bytes(&key.0).unwrap();
        let receipt = IngestionReceipt::load(&bytes).unwrap();
        assert_eq!(receipt.selection(), Some(&receipt_of(&claim)));
        let control: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(control["cells"], json!([]));
        let cell = json!({"cell": {"package": "queue", "environment": "ubuntu-latest", "gate": "L1"}, "inputs": format!("tree-{}", "a".repeat(40))});
        for (pointer, edit) in [
            ("/cells", Box::new(move |value: &mut Value| value["cells"] = json!([cell.clone()])) as Box<dyn Fn(&mut Value)>),
            ("/cells", Box::new(|value: &mut Value| { value.as_object_mut().unwrap().remove("selection"); })),
            ("/selection", Box::new(|value: &mut Value| value["selection"] = Value::Null)),
            ("/selection/selection_sha256", Box::new(|value: &mut Value| value["selection"]["selection_sha256"] = json!("short"))),
            ("/selection/context_sha256", Box::new(|value: &mut Value| { value["selection"].as_object_mut().unwrap().remove("context_sha256"); })),
        ] {
            let mut edited = control.clone();
            edit(&mut edited);
            let error = IngestionReceipt::load(edited.to_string().as_bytes()).unwrap_err();
            assert!(error.problems().iter().any(|problem| problem.pointer.starts_with(pointer)), "{pointer}: {error}");
        }
    }
}

mod candidates {
    use super::*;

    #[test]
    fn an_unreadable_store_is_unavailable_never_empty() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        publish(&store, &claim, &selection, SUBMISSION_A).unwrap();
        let digest = claim.context_sha256().unwrap();
        for (prefix, error) in [
            ("rb/plans/context/", EvidenceError::Unavailable("timeout".to_owned())),
            ("rb/plans/sha256/", EvidenceError::Unavailable("timeout".to_owned())),
            ("rb/plans/conflicts/", EvidenceError::Unauthorized("HTTP 403".to_owned())),
        ] {
            let fault = Mutex::new(Some(error));
            store.hook(Op::Get, prefix, 1, move |_| fault.lock().unwrap().take().map(Fault::Fail));
            let snapshot = ready(collect_candidates(Some(&store), &keys(), &digest, &[]));
            assert_eq!(snapshot.unavailable.len(), 1, "{prefix}: {snapshot:?}");
        }
        // A stored record that does not validate is unavailable too.
        store.insert(&lookup_key(&claim), "{}");
        let snapshot = ready(collect_candidates(Some(&store), &keys(), &digest, &[]));
        assert!(snapshot.candidates.is_empty() && snapshot.unavailable.len() == 1, "{snapshot:?}");
    }

    #[test]
    fn without_a_store_only_matching_open_submissions_are_candidates() {
        let repository = Repository::new();
        let (claim, selection) = selection_for(&repository.source);
        let submission = repository.stage(&claim, &selection);
        let matching = InboxFixture::for_submission(&submission, "admin").verified(submission);
        let mut other_context = claim.context.clone();
        other_context.event = "push".to_owned();
        let other = claim_of(other_context, &selection);
        let submission = repository.stage(&other, &selection);
        let elsewhere = InboxFixture::for_submission(&submission, "admin").verified(submission);
        let snapshot = ready(collect_candidates(None, &keys(), &claim.context_sha256().unwrap(), &[matching, elsewhere]));
        assert!(snapshot.unavailable.is_empty() && snapshot.conflict.is_none());
        let [candidate] = snapshot.candidates.as_slice() else { panic!("{snapshot:?}") };
        assert_eq!(candidate.claim, claim);
    }

    #[test]
    fn a_corrupt_stored_selection_reaches_the_snapshot_unverified_and_an_absent_one_is_none() {
        let store = MemoryStore::new();
        let (claim, selection) = selection_for(&fixed_source());
        publish(&store, &claim, &selection, SUBMISSION_A).unwrap();
        let digest = claim.context_sha256().unwrap();
        store.insert(&plan_key(&claim), "corrupt");
        let snapshot = ready(collect_candidates(Some(&store), &keys(), &digest, &[]));
        let bytes = snapshot.candidates[0].selection.as_deref().unwrap();
        assert_eq!(bytes, b"corrupt");
        assert_ne!(MemberRef::of(bytes).sha256, claim.selection_sha256);
        assert!(snapshot.unavailable.is_empty());

        store.with(|objects| objects.remove(&plan_key(&claim)));
        let snapshot = ready(collect_candidates(Some(&store), &keys(), &digest, &[]));
        assert_eq!(snapshot.candidates[0].selection, None);
        assert!(snapshot.unavailable.is_empty());
    }
}

mod hosted_runs {
    use super::*;

    const RUN: u64 = 19_000_000_001;
    const HEAD: &str = "4444444444444444444444444444444444444444";
    const TIP: &str = "5555555555555555555555555555555555555555";
    const OTHER: &str = "6666666666666666666666666666666666666666";

    fn tree_of(commit: &str) -> String {
        format!("e{}", &commit[1..])
    }

    fn git() -> Commits {
        Commits(BTreeMap::from([
            (HEAD.to_owned(), (tree_of(HEAD), Vec::new())),
            (TIP.to_owned(), (tree_of(TIP), vec![HEAD.to_owned()])),
            (OTHER.to_owned(), (tree_of(OTHER), Vec::new())),
        ]))
    }

    fn run(event: &str) -> Value {
        let id = RepositoryContext::rusty_biscuit().repository_id;
        json!({
            "id": RUN, "run_attempt": 1, "path": WORKFLOW_PATH, "event": event, "status": "completed", "conclusion": "success",
            "head_sha": HEAD, "head_branch": if event == "pull_request" { "topic" } else { "main" },
            "run_started_at": "2026-11-20T10:00:00Z",
            "repository": {"id": id}, "head_repository": {"id": id}, "pull_requests": [],
        })
    }

    fn claim(head: &str, event: &str) -> (SelectionClaim, Vec<u8>) {
        let selection = plan(head, "package-local change");
        let mut context = context(
            RepositoryContext::rusty_biscuit().repository_id, &ObjectId(head.to_owned()), &ObjectId(tree_of(head)), event,
        );
        if event == "workflow_dispatch" {
            context.request_mode = Some("recheck".to_owned());
        }
        (claim_of(context, &selection), selection)
    }

    fn forge(run: Value, artifact: Option<(&str, &SelectionClaim, &[u8])>) -> StubForge {
        let mut forge = StubForge::new(run).tip(TIP);
        for commit in [HEAD, TIP, OTHER] {
            forge = forge.tree(commit, &tree_of(commit));
        }
        if let Some((name, claim, selection)) = artifact {
            let claim = claim.to_canonical().unwrap().into_bytes();
            forge = forge.artifact(name, &[(PRISTINE_SELECTION_CLAIM, &claim), (PRISTINE_SELECTION_MEMBER, selection)]);
        }
        forge
    }

    fn collect(forge: &StubForge) -> Result<Option<evidence_client::plan_publication::RunSelection>, IngestFailure> {
        ready(collect_run_selection(forge, &RepositoryContext::rusty_biscuit(), &git(), RUN, 1))
    }

    fn refused(case: &str, forge: &StubForge) -> String {
        match collect(forge) {
            Err(IngestFailure::Refused(reason)) => reason,
            Ok(found) => panic!("{case}: expected a refusal, got {:?}", found.map(|found| found.producer)),
            Err(other) => panic!("{case}: expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_main_push_runs_selection_is_published_as_the_workflow_run() {
        let (claim, selection) = claim(HEAD, "push");
        let forge = forge(run("push"), Some(("ci-pristine-selection-1", &claim, &selection)));
        let found = collect(&forge).unwrap().unwrap();
        assert_eq!((&found.claim, found.selection.as_slice()), (&claim, selection.as_slice()));
        assert_eq!(found.producer, Producer { kind: ProducerKind::WorkflowRun, id: format!("{RUN}/1"), started_at: 1_795_168_800 });

        let store = MemoryStore::new();
        let outcome = ready(publish_selection(&store, &keys(), &found.claim, &found.selection, found.producer.clone(), NOW)).unwrap();
        assert_eq!(outcome, PublishOutcome::Published);
        assert_eq!(stored_lookup(&store, &claim).unwrap().producer, found.producer);

        // A run that admitted a later main tip may plan that tip.
        let (later, later_bytes) = super::hosted_runs::claim(TIP, "workflow_dispatch");
        let forge = super::hosted_runs::forge(run("workflow_dispatch"), Some(("ci-pristine-selection-1", &later, &later_bytes)));
        assert_eq!(collect(&forge).unwrap().unwrap().claim, later);
    }

    #[test]
    fn a_run_without_its_attempts_selection_has_none() {
        assert!(collect(&forge(run("push"), None)).unwrap().is_none());
        let (claim, selection) = claim(HEAD, "push");
        assert!(collect(&forge(run("push"), Some(("ci-pristine-selection-2", &claim, &selection)))).unwrap().is_none());
    }

    #[test]
    fn a_pull_request_runs_selection_is_refused_as_a_shared_source() {
        let (claim, selection) = claim(HEAD, "pull_request");
        let reason = refused("pull request", &forge(run("pull_request"), Some(("ci-pristine-selection-1", &claim, &selection))));
        assert!(reason.contains("pull-request run"), "{reason}");
    }

    #[test]
    fn a_selection_that_is_not_the_runs_is_refused() {
        let (pushed, pushed_bytes) = claim(HEAD, "push");
        let (unrelated, unrelated_bytes) = claim(OTHER, "push");
        let mut wrong_tree = pushed.clone();
        wrong_tree.context.tree = ObjectId(tree_of(OTHER));
        let mut undispatched = claim(HEAD, "workflow_dispatch").0;
        undispatched.context.request_mode = None;
        let mut other_ref = pushed.clone();
        other_ref.context.integration_ref = "refs/heads/topic".to_owned();
        let name = "ci-pristine-selection-1";
        for (case, run, claim, bytes) in [
            ("scheduled run", run("schedule"), &pushed, pushed_bytes.as_slice()),
            ("event", run("workflow_dispatch"), &pushed, pushed_bytes.as_slice()),
            ("unadmitted dispatch", run("workflow_dispatch"), &undispatched, pushed_bytes.as_slice()),
            ("unrelated head", run("push"), &unrelated, unrelated_bytes.as_slice()),
            ("tree", run("push"), &wrong_tree, pushed_bytes.as_slice()),
            ("integration ref", run("push"), &other_ref, pushed_bytes.as_slice()),
        ] {
            refused(case, &forge(run, Some((name, claim, bytes))));
        }
        let mut tampered = pushed_bytes.clone();
        tampered.push(b' ');
        let reason = refused("tampered bytes", &forge(run("push"), Some((name, &pushed, &tampered))));
        assert!(reason.contains("selection"), "{reason}");
    }
}
