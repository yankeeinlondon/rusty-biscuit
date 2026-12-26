use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use evidence_client::git_inputs::ObjectId;
use evidence_client::provenance::{
    Activity, ActivityKind, ActivityPage, Actor, DiscoveryBudget, INBOX_BYTE_LIMIT,
    InboxForge, InboxRef, InboxRefPage, Permission, ProvenanceOutcome, RuleFact, verify_submission,
};
use evidence_client::EvidenceError;

const REPOSITORY: u64 = 1_131_837_348;

fn candidate() -> InboxRef {
    InboxRef {
        reference: format!("refs/heads/evidence/inbox/{}", "a".repeat(64)),
        commit: ObjectId("b".repeat(40)),
    }
}

fn creation(id: u64) -> Activity {
    Activity {
        id,
        reference: candidate().reference,
        before: ObjectId("0".repeat(40)),
        after: candidate().commit,
        timestamp: "2026-11-19T20:00:00Z".to_owned(),
        kind: ActivityKind::Creation,
        actor: Some(Actor { id: 8, login: "fixture-admin".to_owned() }),
    }
}

fn deletion(id: u64) -> Activity {
    let mut entry = creation(id);
    std::mem::swap(&mut entry.before, &mut entry.after);
    entry.kind = ActivityKind::Deletion;
    entry
}

struct Fixture {
    candidate: InboxRef,
    repository: u64,
    activity: Vec<ActivityPage>,
    permission: Option<Permission>,
    rules: Vec<RuleFact>,
    last_ref: Option<InboxRef>,
    last_creation: Option<Activity>,
    reads: AtomicUsize,
}

impl Fixture {
    fn new() -> Self {
        Self {
            candidate: candidate(),
            repository: REPOSITORY,
            activity: vec![
                ActivityPage { entries: vec![creation(9)], next: Some("older".to_owned()) },
                ActivityPage { entries: Vec::new(), next: None },
            ],
            permission: Some(Permission { actor_id: 8, actor_type: "User".to_owned(), role: "admin".to_owned() }),
            rules: ["creation", "update", "deletion"].into_iter()
                .map(|kind| RuleFact { ruleset_id: 11, kind: kind.to_owned() }).collect(),
            last_ref: Some(candidate()),
            last_creation: None,
            reads: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl InboxForge for Fixture {
    async fn repository_id(&self) -> Result<u64, EvidenceError> {
        Ok(self.repository)
    }

    async fn inbox_refs(&self, _: Option<&str>) -> Result<InboxRefPage, EvidenceError> {
        Ok(InboxRefPage { entries: vec![self.candidate.clone()], next: None })
    }

    async fn inbox_ref(&self, reference: &str) -> Result<Option<InboxRef>, EvidenceError> {
        assert_eq!(reference, self.candidate.reference);
        let first = self.reads.fetch_add(1, Ordering::SeqCst) == 0;
        Ok(if first { Some(self.candidate.clone()) } else { self.last_ref.clone() })
    }

    async fn activity(&self, reference: &str, cursor: Option<&str>) -> Result<ActivityPage, EvidenceError> {
        assert_eq!(reference, self.candidate.reference);
        if cursor == Some("older") {
            return Ok(self.activity[1].clone());
        }
        assert_eq!(cursor, None);
        let mut data = self.activity[0].clone();
        if self.reads.load(Ordering::SeqCst) >= 2 && let Some(entry) = &self.last_creation {
            data.entries[0] = entry.clone();
        }
        Ok(data)
    }

    async fn active_rules(&self, reference: &str) -> Result<Vec<RuleFact>, EvidenceError> {
        assert_eq!(reference, self.candidate.reference);
        Ok(self.rules.clone())
    }

    async fn permission(&self, login: &str) -> Result<Option<Permission>, EvidenceError> {
        assert_eq!(login, "fixture-admin");
        Ok(self.permission.clone())
    }
}

pub(super) fn verify_fixture_inbox(
    submission: evidence_client::inbox::ValidatedSubmission,
) -> evidence_client::qualification::VerifiedInbox {
    let candidate = InboxRef { reference: submission.reference().to_owned(), commit: submission.commit().clone() };
    let mut fixture = Fixture::new();
    fixture.candidate = candidate.clone();
    fixture.last_ref = Some(candidate.clone());
    fixture.activity[0].entries[0].reference.clone_from(&candidate.reference);
    fixture.activity[0].entries[0].after.clone_from(&candidate.commit);
    let outcome = crate::common::ready(verify_submission(&fixture, REPOSITORY, &candidate, async { Ok(submission) }));
    let ProvenanceOutcome::Verified { provenance, submission } = outcome else { panic!("{outcome:?}") };
    evidence_client::qualification::VerifiedInbox { provenance: *provenance, submission }
}

fn validate(fixture: &Fixture) -> ProvenanceOutcome<u8> {
    crate::common::ready(verify_submission(fixture, REPOSITORY, &candidate(), async { Ok(21) }))
}

#[test]
fn provenance_confirms_the_exact_creation_and_capabilities() {
    let ProvenanceOutcome::Verified { provenance, submission } = validate(&Fixture::new()) else {
        panic!("an admin should establish this candidate's provenance");
    };
    assert_eq!(provenance.candidate(), &candidate());
    assert_eq!(provenance.creation().id, 9);
    assert_eq!(provenance.actor_id(), 8);
    assert_eq!(provenance.rules().len(), 3);
    assert_eq!(submission, 21);
}

#[test]
fn provenance_refuses_a_confirmed_revoked_role() {
    let mut fixture = Fixture::new();
    fixture.permission.as_mut().unwrap().role = "write".to_owned();
    let outcome = crate::common::ready(verify_submission(&fixture, REPOSITORY, &candidate(), async {
        panic!("a revoked role must never open a payload");
        #[allow(unreachable_code)]
        Ok(0_u8)
    }));
    assert!(matches!(outcome, ProvenanceOutcome::Terminal { reason, .. } if reason.contains("admin")));
}

#[test]
fn provenance_distinguishes_unavailable_and_conflicting_permissions() {
    let mut fixture = Fixture::new();
    fixture.permission = None;
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Unavailable(reason) if reason.contains("permission")));
    fixture.reads.store(0, Ordering::SeqCst);
    fixture.permission = Some(Permission { actor_id: 99, actor_type: "User".to_owned(), role: "admin".to_owned() });
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Unavailable(reason) if reason.contains("actor")));
}

#[test]
fn provenance_refuses_to_use_conflicting_creation_facts() {
    let mut fixture = Fixture::new();
    fixture.activity[1].entries = vec![creation(8)];
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Unavailable(reason) if reason.contains("ambiguous")));
    fixture.reads.store(0, Ordering::SeqCst);
    let mut update = creation(10);
    update.kind = ActivityKind::Update;
    fixture.activity[0].entries.insert(0, update);
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Unavailable(reason) if reason.contains("update")));
}

#[test]
fn provenance_uses_the_latest_lifetime_and_detects_same_commit_recreation() {
    let mut fixture = Fixture::new();
    fixture.activity[1].entries = vec![deletion(8), creation(7)];
    let ProvenanceOutcome::Verified { provenance, .. } = validate(&fixture) else {
        panic!("deletion unambiguously delimits the old lifetime");
    };
    assert_eq!(provenance.creation().id, 9);
    fixture.reads.store(0, Ordering::SeqCst);
    fixture.last_creation = Some(creation(10));
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Changed(_)));
}

#[test]
fn provenance_rechecks_a_ref_after_payload_validation() {
    let mut fixture = Fixture::new();
    fixture.last_ref.as_mut().unwrap().commit = ObjectId("c".repeat(40));
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Changed(_)));
    fixture.reads.store(0, Ordering::SeqCst);
    fixture.last_ref = None;
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Changed(_)));
}

#[test]
fn provenance_requires_canonical_repository_and_branch_restrictions() {
    let mut fixture = Fixture::new();
    fixture.repository = 27;
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Unavailable(reason) if reason.contains("repository")));
    fixture.repository = REPOSITORY;
    fixture.rules.pop();
    assert!(matches!(validate(&fixture), ProvenanceOutcome::Unavailable(reason) if reason.contains("deletion")));
}

#[test]
fn provenance_shares_retry_round_ref_and_byte_budgets() {
    let mut budget = DiscoveryBudget::default();
    budget.begin_round().unwrap();
    for _ in 0..99 {
        budget.charge_ref().unwrap();
    }
    budget.charge_bytes(INBOX_BYTE_LIMIT - 1).unwrap();
    budget.begin_round().unwrap();
    budget.charge_ref().unwrap();
    budget.charge_bytes(1).unwrap();
    assert!(budget.charge_ref().is_err());
    assert!(budget.charge_bytes(1).is_err());
    budget.begin_round().unwrap();
    assert!(budget.begin_round().is_err());
    assert_eq!(budget.remaining_bytes(), 0);
}

#[test]
fn provenance_inspects_setup_policy_separately_from_runtime_attribution() {
    use evidence_client::provenance::check_setup_policy;

    let bypass = serde_json::json!({"actor_type":"RepositoryRole","actor_id":5,"bypass_mode":"always"});
    let mut inbox = serde_json::json!({
        "id":11, "name":"evidence-inbox", "source_type":"Repository", "source":"fixture/test",
        "target":"branch", "enforcement":"active",
        "conditions":{"ref_name":{"include":["refs/heads/evidence/inbox/**"], "exclude":[]}},
        "bypass_actors":[bypass.clone()],
        "rules":[{"type":"creation"},{"type":"update"},{"type":"deletion"}]
    });
    let mut main = serde_json::json!({
        "id":12, "name":"protect-main", "source_type":"Repository", "source":"fixture/test",
        "target":"branch", "enforcement":"active",
        "conditions":{"ref_name":{"include":["~DEFAULT_BRANCH"], "exclude":[]}},
        "bypass_actors":[bypass],
        "rules":[{"type":"required_status_checks"}]
    });
    main["bypass_actors"][0]["bypass_mode"] = serde_json::json!("pull_request");
    let check = |inbox: &serde_json::Value, main: &serde_json::Value| {
        let parse = |value: &serde_json::Value| {
            evidence_client::canonical::load_strict(value.to_string().as_bytes(), 4096).unwrap()
        };
        check_setup_policy("fixture/test", &parse(inbox), &parse(main))
    };
    assert_eq!(check(&inbox, &main).unwrap().main_ruleset_id, 12);

    let original = inbox.clone();
    for (pointer, invalid) in [
        ("/enforcement", serde_json::json!("evaluate")),
        ("/conditions/ref_name/include", serde_json::json!(["~ALL"])),
        ("/conditions/ref_name/exclude", serde_json::json!(["refs/heads/evidence/inbox/bypass"])),
        ("/bypass_actors/0/actor_id", serde_json::json!(4)),
        ("/bypass_actors/0/bypass_mode", serde_json::json!("pull_request")),
        ("/rules", serde_json::json!([{"type":"update"}, {"type":"deletion"}])),
    ] {
        *inbox.pointer_mut(pointer).unwrap() = invalid;
        assert!(check(&inbox, &main).is_err(), "{pointer} failed to alter eligibility");
        inbox.clone_from(&original);
    }
    inbox["bypass_actors"].as_array_mut().unwrap().push(
        serde_json::json!({"actor_type":"Team","actor_id":10,"bypass_mode":"always"}),
    );
    assert!(check(&inbox, &main).is_err());
    main["bypass_actors"] = serde_json::json!([]);
    assert!(check(&original, &main).is_err());
}

#[test]
fn provenance_ingestion_receipt_replays_and_refuses_conflicting_bytes() {
    use evidence_client::contracts::Document;
    use evidence_client::keys::InputDescriptor;
    use evidence_client::provenance::{IngestionReceipt, record_ingestion};
    use evidence_client::{CellKey, RepositoryContext};

    use crate::common::memory::{Fault, MemoryStore, Op};
    use crate::common::ready;
    let ProvenanceOutcome::Verified { provenance, .. } = validate(&Fixture::new()) else {
        panic!("admin control must verify");
    };
    let store = MemoryStore::default();
    let repository = RepositoryContext::rusty_biscuit();
    let cell = CellKey { package: "alpha".to_owned(), environment: "ubuntu-latest".to_owned(), gate: "L1".to_owned() };
    let cells = [(cell, InputDescriptor::Tree(ObjectId("d".repeat(40))))];

    store.hook(Op::PutCreate, "rb/inbox/ingested/", 1, |_| {
        Some(Fault::LoseResponse(EvidenceError::Unavailable("lost acknowledgment receipt response".to_owned())))
    });
    let key = ready(record_ingestion(&store, &repository, &provenance, &cells)).unwrap();
    assert_eq!(key.0, format!("rb/inbox/ingested/{}/9.json", "a".repeat(64)));
    let first = store.bytes(&key.0).unwrap();
    let decoded = IngestionReceipt::load(&first).unwrap();
    assert_eq!(decoded.actor_id(), 8);
    assert_eq!(decoded.commit(), &candidate().commit);
    assert_eq!(decoded.creation_activity_id(), 9);
    assert_eq!(decoded.to_canonical().unwrap().as_bytes(), first);
    let control: serde_json::Value = serde_json::from_slice(&first).unwrap();
    let first_cell = control["cells"][0].clone();
    let assert_problem = |value: &serde_json::Value, pointer: &str| {
        let error = IngestionReceipt::load(value.to_string().as_bytes()).unwrap_err();
        assert!(error.problems().iter().any(|problem| problem.pointer.starts_with(pointer)), "{error}");
    };
    let mut absent = control.clone();
    absent.as_object_mut().unwrap().remove("cells");
    assert_problem(&absent, "/cells");
    for invalid in [
        serde_json::Value::Null,
        serde_json::json!(1),
        serde_json::json!([]),
        serde_json::json!([first_cell, false]),
        serde_json::json!([false]),
    ] {
        let mut edited = control.clone();
        edited["cells"] = invalid;
        assert_problem(&edited, "/cells");
    }
    for (pointer, invalid) in [
        ("/provenance/actor_id", serde_json::json!("8")),
        ("/provenance/repository_id", serde_json::json!(null)),
        ("/provenance/created_at", serde_json::json!("2026-02-31T20:00:00Z")),
        ("/provenance/rules/0/ruleset_id", serde_json::json!(0)),
        ("/provenance/rules/1/type", serde_json::json!("unknown")),
        ("/lifetime/ref", serde_json::json!("refs/heads/topic")),
        ("/lifetime/commit", serde_json::json!("abc")),
        ("/lifetime/creation_activity_id", serde_json::json!(0)),
        ("/cells/0/inputs", serde_json::json!("tree-abc")),
    ] {
        let mut edited = control.clone();
        *edited.pointer_mut(pointer).unwrap() = invalid;
        assert_problem(&edited, pointer);
    }
    let source = std::str::from_utf8(&first).unwrap();
    assert!(IngestionReceipt::load(format!("{source} trailing").as_bytes()).is_err());
    assert!(IngestionReceipt::load(format!("{{\"kind\":\"inbox_ingestion\",{}", &source[1..]).as_bytes()).is_err());

    assert_eq!(ready(record_ingestion(&store, &repository, &provenance, &cells)).unwrap(), key);
    assert_eq!(IngestionReceipt::load(&store.bytes(&key.0).unwrap()).unwrap(), decoded);

    store.insert(&key.0, "conflict");
    assert!(matches!(ready(record_ingestion(&store, &repository, &provenance, &cells)), Err(EvidenceError::Integrity(_))));
    assert_eq!(store.bytes(&key.0).unwrap(), "conflict");
}

#[test]
fn refusal_expiry_is_inclusive_and_each_creation_gets_its_own_receipt() {
    use crate::common::{memory::MemoryStore, ready};
    use evidence_client::contracts::Document;
    use evidence_client::provenance::{RefusalReceipt, record_refusal};

    let mut fixture = Fixture::new();
    let store = MemoryStore::new();
    let repository = evidence_client::RepositoryContext::rusty_biscuit();
    let first = match validate(&fixture) {
        ProvenanceOutcome::Verified { provenance, .. } => provenance,
        other => panic!("{other:?}"),
    };
    let boundary = 1_796_328_000;
    let refuse = |lifetime, now| ready(record_refusal(&store, &repository, lifetime, now, "permanent"));
    assert!(refuse(&first, boundary - 1).is_err());
    assert!(store.keys().is_empty());
    let key = refuse(&first, boundary).unwrap();
    let bytes = store.bytes(&key.0).unwrap();
    assert_eq!(refuse(&first, boundary + 1).unwrap(), key);
    assert_eq!(store.bytes(&key.0).unwrap(), bytes);
    assert!(RefusalReceipt::load(&bytes).unwrap().matches_creation(&repository, &candidate(), 9));

    fixture.activity[0].entries[0] = creation(19);
    let fresh = match validate(&fixture) {
        ProvenanceOutcome::Verified { provenance, .. } => provenance,
        other => panic!("{other:?}"),
    };
    let next = refuse(&fresh, boundary).unwrap();
    assert_ne!(key, next);
    assert!(RefusalReceipt::load(&store.bytes(&next.0).unwrap()).unwrap().matches_creation(&repository, &candidate(), 19));
}

#[test]
fn acknowledgment_retains_a_moved_ref_and_a_ref_whose_receipt_cannot_be_read() {
    use crate::common::{memory::MemoryStore, ready};
    use evidence_client::keys::{CellKey, InputDescriptor};
    use evidence_client::provenance::{acknowledge, record_ingestion};

    let mut fixture = Fixture::new();
    let lifetime = match validate(&fixture) {
        ProvenanceOutcome::Verified { provenance, .. } => provenance,
        other => panic!("{other:?}"),
    };
    let store = MemoryStore::new();
    let repository = evidence_client::RepositoryContext::rusty_biscuit();
    let cell = CellKey { package: "queue".to_owned(), environment: "windows-latest".to_owned(), gate: "L1".to_owned() };
    let key = ready(record_ingestion(&store, &repository, &lifetime, &[(cell, InputDescriptor::Tree(ObjectId("a".repeat(40))))])).unwrap();

    let no_delete = |_: &InboxRef| panic!("a stale or unreadable acknowledgment must never delete");
    fixture.last_ref.as_mut().unwrap().commit = ObjectId("c".repeat(40));
    assert!(ready(acknowledge(&store, &repository, &fixture, &lifetime, &key, no_delete)).is_err());
    fixture.last_ref = Some(candidate());
    fixture.last_creation = Some(creation(10));
    assert!(ready(acknowledge(&store, &repository, &fixture, &lifetime, &key, no_delete)).is_err());
    store.with(|objects| objects.remove(&key.0));
    assert!(matches!(ready(acknowledge(&store, &repository, &fixture, &lifetime, &key, no_delete)), Err(EvidenceError::Missing(_))));
}

#[test]
fn a_closed_ref_retries_only_after_a_durable_refusal_of_its_last_creation() {
    use crate::common::{memory::MemoryStore, ready};
    use evidence_client::provenance::{ClosedDisposition, closed_disposition, record_refusal};

    let mut fixture = Fixture::new();
    let lifetime = match validate(&fixture) {
        ProvenanceOutcome::Verified { provenance, .. } => provenance,
        other => panic!("{other:?}"),
    };
    let store = MemoryStore::new();
    let repository = evidence_client::RepositoryContext::rusty_biscuit();
    fixture.last_ref = None;
    fixture.activity[0].entries = vec![deletion(10), creation(9)];
    let closed = |fixture: &Fixture| ready(closed_disposition(&store, &repository, fixture, &candidate().reference));
    assert!(closed(&fixture).is_err());
    ready(record_refusal(&store, &repository, &lifetime, 1_796_328_000, "invalid payload")).unwrap();
    assert!(matches!(closed(&fixture), Ok(ClosedDisposition::Refused)));
    fixture.activity[0].entries = vec![deletion(20), creation(19)];
    assert!(closed(&fixture).is_err(), "an earlier lifetime cannot authorize a retry");
}
