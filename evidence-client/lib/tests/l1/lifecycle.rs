//! L1: one passing test attempt, with its version-2 attempt proof, carried
//! through every link of the evidence lifecycle by the public APIs: staging
//! and submission on a trusted host, the open inbox read, protected
//! ingestion and acknowledgment, the durable read, merged-PR promotion, and
//! release readiness and authorization. A second test rolls activation back
//! over the same durable records.
//!
//! Every stage reads what the previous one stored: one temporary Git object
//! database, one in-memory bucket, and one fake forge that is also the inbox
//! remote.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::activation::{ActivationReason, ActivationState, Capabilities, PinReading, decide};
use evidence_client::canonical::{Json, canonical, observation_identity};
use evidence_client::contracts::{
    ArchiveProof, ArchiveVerdict, Attachment, AttemptProof, CellRecord, CellRecordHeader, CollectionGroup, Document,
    ExecutionMode, FIRST_GENERATION, OriginalContext, PROOF_GENERATION, ReferenceKind, ReleaseCandidate,
    ReleaseManifest,
};
use evidence_client::git_inputs::{GixObjects, ObjectId};
use evidence_client::inbox::{InboxTransport, ValidatedSubmission, prepare_members, submit, validate};
use evidence_client::keys::{InputDescriptor, Keys, branch_digest};
use evidence_client::migration::Authority;
use evidence_client::promotion::{PromotionRequest, PullRequestFacts, PullRequestPage, ReleaseFacts};
use evidence_client::provenance::{
    Activity, ActivityKind, ActivityPage, Actor, ClosedDisposition, DiscoveryBudget, InboxForge, InboxRef,
    InboxRefPage, Permission, ProvenanceOutcome, RuleFact, VerifiedProvenance, acknowledge, closed_disposition,
    record_ingestion, verify_submission,
};
use evidence_client::qualification::{
    InboxReader, InboxRefVersion, InboxRound, InboxSnapshot, Outcome, Plan, VerifiedInbox, evaluate_sources,
    persist_inbox,
};
use evidence_client::recording::capture::ProofWrites;
use evidence_client::recording::read_record;
use evidence_client::release::{
    AuthorizationBasis, AuthorizationOutcome, ReleaseCellState, ReleaseRequest, Verdict, manifest_citations,
};
use evidence_client::storage::append::{AppendOutcome, BlobSource, append_record, append_record_within};
use evidence_client::{
    CellKey, Clock, EvidenceClient, EvidenceError, Forge, LocalBytes, RepositoryContext, Scope, Services,
    SystemClock, VerificationRequest, VerificationResult,
};
use serde_json::{Value, json};

use crate::common::memory::MemoryStore;
use crate::common::ready;
use crate::inbox::{Fixture, commit, observation_id, proven_fixture};
use crate::recording::lossless;

const ENVIRONMENT: &str = "windows-latest";
const ENVIRONMENTS: [&str; 4] = ["ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"];
const BRANCH: &str = "unpushed";
const PULL_REQUEST: u64 = 7;
const PREVIOUS_TAG: &str = "queue-v0.9.0";
const TAG: &str = "queue-v1.0.0";
const NOW: u64 = 1_800_000_000;

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn keys() -> Keys {
    Keys::new(&context())
}

fn branch() -> Scope {
    Scope::Branch { digest: branch_digest(context().repository_id, BRANCH) }
}

fn raw(id: &ObjectId) -> gix::ObjectId {
    gix::ObjectId::from_bytes_or_panic(&id.to_raw().expect("a full commit ID"))
}

/// `queue` L1 on `environments`, with the environment contracts an attempt
/// proof is qualified against: a version-11 plan, the activated contract, or
/// at `legacy` the version-10 plan the planner writes there.
pub(crate) fn plan_of(environments: &[&str], legacy: bool) -> Vec<u8> {
    let cells: Vec<Value> = environments
        .iter()
        .map(|environment| json!({"package": "queue", "environment": environment, "gate": "L1", "reusable": true}))
        .collect();
    if legacy {
        return json!({"schema_version": 10, "cells": cells, "environments": crate::execution::environments()})
            .to_string()
            .into_bytes();
    }
    let mut records = crate::execution::environments().as_array().unwrap().clone();
    records.sort_by(|left, right| left["name"].as_str().cmp(&right["name"].as_str()));
    let mut requirements: Vec<Value> = environments
        .iter()
        .map(|environment| {
            let mode = if *environment == "wsl2-ubuntu" { "archive" } else { "native-or-archive" };
            json!({
                "package": "queue", "area": "queue", "environment": environment, "gate": "L1",
                "coverage": {
                    "mode": mode, "target_kinds": [], "features": "", "companions": [], "gap": null, "profile": "test",
                    "invocation": {"check_args": "-p queue", "runner_tools": []},
                },
            })
        })
        .collect();
    requirements.sort_by(|left, right| left["environment"].as_str().cmp(&right["environment"].as_str()));
    json!({
        "schema_version": 11, "cells": cells, "environments": records.clone(), "packages": [{"package": "queue"}],
        "reporting_environments": records, "reporting_requirements": requirements, "fresh_output_guards": [],
        "rust_toolchain": crate::execution::TOOLCHAIN,
    })
    .to_string()
    .into_bytes()
}

fn plan(environments: &[&str]) -> Vec<u8> {
    plan_of(environments, false)
}

/// The inbox fixture's proof made to satisfy the native Windows contract.
pub(crate) fn qualify_on_windows(proof: &mut AttemptProof) {
    proof.execution.tools.rust = Some(crate::execution::TOOLCHAIN.to_owned());
    let platform = &mut proof.execution.platform;
    platform.os = "windows".to_owned();
    platform.wsl2 = false;
    platform.architecture = "x86_64".to_owned();
    platform.target = Some("x86_64-pc-windows-msvc".to_owned());
    let build = proof.execution.build.as_mut().expect("a Rust-bearing proof");
    build.profile = "test".to_owned();
    build.features = Vec::new();
    build.flags = Vec::new();
    build.config_sha256 = biscuit_hash::sha256_hash_bytes(b"[]");
    build.linker = "link.exe".to_owned();
    proof.coverage.backends = Vec::new();
    proof.coverage.companions = Vec::new();
}

// --- The forge, which is also the inbox remote ----------------------------------

#[derive(Default)]
struct RefState {
    created: Option<InboxRef>,
    current: Option<InboxRef>,
}

/// The source branch, a squash merge of its pull request onto `main`, the
/// previous release, and the inbox ref's lifetime.
struct Hub {
    source: ObjectId,
    merge: ObjectId,
    previous: ObjectId,
    inbox: Mutex<RefState>,
}

impl Hub {
    fn current(&self) -> Option<InboxRef> {
        self.inbox.lock().unwrap().current.clone()
    }

    fn pull(&self) -> PullRequestFacts {
        PullRequestFacts {
            number: PULL_REQUEST,
            head_repository_id: context().repository_id,
            head_ref: BRANCH.to_owned(),
            head_sha: self.source.clone(),
            merge_commit: Some(self.merge.clone()),
        }
    }
}

fn activity(id: u64, reference: &str, before: ObjectId, after: ObjectId, timestamp: &str, kind: ActivityKind) -> Activity {
    Activity {
        id, reference: reference.to_owned(), before, after, timestamp: timestamp.to_owned(), kind,
        actor: Some(Actor { id: 8, login: "fixture-admin".to_owned() }),
    }
}

#[async_trait]
impl InboxTransport for Hub {
    async fn tip(&self, reference: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.current().filter(|current| current.reference == reference).map(|current| current.commit))
    }

    async fn create(&self, reference: &str, commit: &ObjectId) -> Result<(), EvidenceError> {
        let mut state = self.inbox.lock().unwrap();
        assert!(state.created.is_none(), "an inbox ref is created once");
        let created = InboxRef { reference: reference.to_owned(), commit: commit.clone() };
        state.created = Some(created.clone());
        state.current = Some(created);
        Ok(())
    }
}

#[async_trait]
impl InboxForge for Hub {
    async fn repository_id(&self) -> Result<u64, EvidenceError> {
        Ok(context().repository_id)
    }

    async fn inbox_refs(&self, _: Option<&str>) -> Result<InboxRefPage, EvidenceError> {
        Ok(InboxRefPage { entries: self.current().into_iter().collect(), next: None })
    }

    async fn inbox_ref(&self, reference: &str) -> Result<Option<InboxRef>, EvidenceError> {
        Ok(self.current().filter(|current| current.reference == reference))
    }

    async fn activity(&self, reference: &str, _: Option<&str>) -> Result<ActivityPage, EvidenceError> {
        let state = self.inbox.lock().unwrap();
        let created = state.created.clone().expect("activity is read for a created ref");
        assert_eq!(reference, created.reference);
        let zero = ObjectId("0".repeat(40));
        let mut entries = vec![activity(9, reference, zero.clone(), created.commit.clone(), "2026-11-19T20:00:00Z", ActivityKind::Creation)];
        if state.current.is_none() {
            entries.insert(0, activity(10, reference, created.commit, zero, "2026-11-19T21:00:00Z", ActivityKind::Deletion));
        }
        Ok(ActivityPage { entries, next: None })
    }

    async fn active_rules(&self, _: &str) -> Result<Vec<RuleFact>, EvidenceError> {
        Ok(["creation", "update", "deletion"].into_iter().map(|kind| RuleFact { ruleset_id: 11, kind: kind.to_owned() }).collect())
    }

    async fn permission(&self, _: &str) -> Result<Option<Permission>, EvidenceError> {
        Ok(Some(Permission { actor_id: 8, actor_type: "User".to_owned(), role: "admin".to_owned() }))
    }
}

#[async_trait]
impl Forge for Hub {
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok((number == PULL_REQUEST).then(|| self.pull()))
    }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<PullRequestPage, EvidenceError> {
        Ok(PullRequestPage { pulls: vec![self.pull()], next: None })
    }
    async fn branch_head(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(match name {
            BRANCH => Some(self.source.clone()),
            "main" => Some(self.merge.clone()),
            _ => None,
        })
    }
    async fn tag_target(&self, tag: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok((tag == PREVIOUS_TAG).then(|| self.previous.clone()))
    }
    async fn release(&self, _: &str) -> Result<Option<ReleaseFacts>, EvidenceError> {
        Ok(None)
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
    }
}

#[async_trait]
impl LocalBytes for Fixed {
    async fn read(&self, path: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        panic!("the lifecycle read the local file {}", path.display())
    }
}

/// The open reader: lists the remote's inbox ref and verifies it from the
/// Git objects it names.
struct OpenInbox<'a> {
    hub: &'a Hub,
    git: &'a GixObjects,
}

fn version(candidate: &InboxRef) -> InboxRefVersion {
    InboxRefVersion { reference: candidate.reference.clone(), commit: candidate.commit.clone() }
}

async fn verified(hub: &Hub, git: &GixObjects, candidate: &InboxRef) -> VerifiedInbox {
    let read = validate(git, context().repository_id, &candidate.reference, &candidate.commit);
    match verify_submission(hub, context().repository_id, candidate, read).await {
        ProvenanceOutcome::Verified { provenance, submission } => VerifiedInbox { provenance: *provenance, submission },
        _ => panic!("the submitted ref does not verify"),
    }
}

#[async_trait]
impl InboxReader for OpenInbox<'_> {
    async fn discover(&self, budget: &mut DiscoveryBudget) -> InboxRound {
        let Some(candidate) = self.hub.current() else { return InboxRound::default() };
        budget.charge_ref().unwrap();
        InboxRound {
            verified: vec![verified(self.hub, self.git, &candidate).await],
            snapshot: [version(&candidate)].into(),
            ..InboxRound::default()
        }
    }

    async fn snapshot(&self, _: &mut DiscoveryBudget) -> Option<InboxSnapshot> {
        Some(InboxSnapshot::Listed(self.hub.current().iter().map(version).collect()))
    }
}

/// Blobs the producer holds, by digest.
struct Members(BTreeMap<String, Vec<u8>>);

#[async_trait]
impl BlobSource for Members {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        Ok(self.0.get(&format!("blobs/sha256/{sha256}")).map(|bytes| Bytes::copy_from_slice(bytes)))
    }
}

// --- The chain ------------------------------------------------------------------

/// What the stages hand each other.
struct Chain {
    fixture: Fixture,
    hub: Arc<Hub>,
    store: Arc<MemoryStore>,
    cell: CellKey,
    inputs: InputDescriptor,
    id: String,
    proof: AttemptProof,
    submission: ValidatedSubmission,
}

impl Chain {
    /// Qualification of the source branch's head, reading the open inbox
    /// and the bucket.
    fn evaluate(&self) -> VerificationResult {
        self.evaluate_under(false)
    }

    /// [`Self::evaluate`] under the version-10 plan at `legacy`.
    fn evaluate_under(&self, legacy: bool) -> VerificationResult {
        let plan = Plan::from_bytes(&plan_of(&[ENVIRONMENT], legacy), "plan.json").unwrap();
        let request = VerificationRequest::every_cell(context(), branch(), self.hub.source.clone(), plan).unwrap();
        let inbox = OpenInbox { hub: &self.hub, git: &self.fixture.git };
        ready(evaluate_sources(
            request.context(), &self.fixture.git, self.hub.as_ref(), Some(self.store.as_ref()), &request, Some(&inbox),
        ))
        .unwrap()
    }

    /// The cell is passed by exactly this attempt, through its proof; the
    /// locator of the credited copy.
    fn credited(&self, result: &VerificationResult) -> String {
        assert_eq!(result.outcomes.len(), 1, "{result:?}");
        assert_eq!((result.outcomes[0].outcome, result.outcomes[0].reason.as_deref()), (Outcome::Passed, None), "{:?}", result.rejections);
        assert_eq!(result.accepted_evidence.len(), 1, "{result:?}");
        let accepted = &result.accepted_evidence[0];
        assert_eq!((&accepted.cell, accepted.identifier.as_str()), (&self.cell, self.id.as_str()));
        assert_eq!(accepted.execution, Some(ExecutionMode::Native), "credited through the attempt proof");
        let locator = accepted.entry.get("evidence").and_then(Json::as_object).expect("a locator");
        locator.get("ref").and_then(Json::as_str).expect("a reference").to_owned()
    }

    fn durable(&self, scope: &Scope) -> Option<CellRecord> {
        ready(read_record(self.store.as_ref(), &keys(), scope, &self.cell, &self.inputs)).unwrap()
    }

    /// `record` holds the attempt at version 2 with the staged proof.
    fn assert_proven(&self, record: &CellRecord) {
        assert_eq!(record.generation(), PROOF_GENERATION);
        assert!(record.observation_ids().contains(self.id.as_str()), "{:?}", record.observation_ids());
        assert_eq!(record.attempt_proof(&self.id), Some(&self.proof));
        assert_eq!(record.attempt_proofs().len(), 1);
    }

    fn client(&self) -> EvidenceClient {
        let services = Services {
            store: self.store.clone(),
            git: Arc::new(GixObjects::open(self.fixture._temp.path()).unwrap()),
            forge: self.hub.clone(),
            clock: Arc::new(Fixed),
            local: Arc::new(Fixed),
        };
        EvidenceClient::new(context(), services)
    }
}

/// A new proofless pass of the staged report under `header`, as a
/// generation-1 writer records it.
fn legacy_record(fixture: &Fixture, durable: &CellRecord, header: CellRecordHeader, producer: &str) -> CellRecord {
    let member = &fixture.manifest.collections[0];
    let mut collection: Value = serde_json::from_slice(&fixture.members[&format!("collections/{}", member.sha256)]).unwrap();
    let mut observation = collection["observations"][0].clone();
    observation.as_object_mut().unwrap().remove("observation_id");
    observation["producer"]["host"]["kernel"] = json!(producer);
    let id = observation_identity(lossless(&observation).as_object().unwrap());
    observation["observation_id"] = json!(id);
    collection["environment"] = json!(header.cell.environment);
    collection["observations"] = json!([observation]);
    let bytes = canonical(&lossless(&collection)).into_bytes();
    let group = CollectionGroup::from_original(&bytes, &[id.as_str()]).unwrap();
    let reports: Vec<Attachment> = durable
        .attachments()
        .iter()
        .filter(|attachment| attachment.reference_kind == ReferenceKind::Report)
        .map(|attachment| Attachment { observation_id: id.clone(), ..attachment.clone() })
        .collect();
    assert_eq!(reports.len(), 1);
    CellRecord::new(header, vec![group], Vec::new(), reports).unwrap()
}

/// [`legacy_record`] with a truthful attempt proof of its pass on its
/// environment: `proof` rebound to the new observation and that
/// environment's platform, and the proof's listing attached as a retained
/// member.
fn proven_record(fixture: &Fixture, durable: &CellRecord, header: CellRecordHeader, producer: &str, proof: &AttemptProof) -> CellRecord {
    let proofless = legacy_record(fixture, durable, header.clone(), producer);
    let group = &proofless.groups()[0];
    let id = group.observations()[0].id().to_owned();
    let mut proof = proof.clone();
    proof.binding.cell = header.cell.clone();
    proof.binding.original = OriginalContext::Collection(group.collection_id().to_owned());
    let (os, wsl2, architecture, target, linker) = crate::execution::platform_of(&header.cell.environment);
    let platform = &mut proof.execution.platform;
    (platform.os, platform.wsl2, platform.architecture, platform.target) =
        (os.to_owned(), wsl2, architecture.to_owned(), Some(target.to_owned()));
    proof.execution.build.as_mut().unwrap().linker = linker.to_owned();
    if wsl2 {
        proof.execution.mode = ExecutionMode::Archive;
        proof.execution.archive = Some(ArchiveProof {
            verdict: ArchiveVerdict::Verified,
            build_key: "a1a1a1a1a1a1a1a1".to_owned(),
            archive_sha256: "e".repeat(64),
        });
    }
    let mut attachments = proofless.attachments().to_vec();
    attachments.extend(
        durable
            .attachments()
            .iter()
            .filter(|attachment| attachment.reference_kind == ReferenceKind::AttemptProofMember)
            .map(|attachment| Attachment { observation_id: id.clone(), ..attachment.clone() }),
    );
    CellRecord::with_attempt_proofs(header, proofless.groups().to_vec(), Vec::new(), attachments, vec![(id, proof)]).unwrap()
}

/// Stage a: a trusted host stages the passing attempt with its proof as a
/// version-2 inbox submission and pushes it; then the open read credits it
/// (stage b) and protected ingestion persists it (stage c). The inbox ref
/// is still present: acknowledging it is the caller's step.
fn ingested() -> (Chain, VerifiedProvenance, evidence_client::storage::ObjectKey) {
    let mut fixture = proven_fixture();
    let id = observation_id(&fixture);
    qualify_on_windows(fixture.manifest.attempt_proofs.as_mut().unwrap().get_mut(&id).unwrap());
    let proof = fixture.manifest.attempt_proofs.as_ref().unwrap()[&id].clone();
    let cell = fixture.manifest.cells[0].cell.clone();
    assert_eq!(cell.environment, ENVIRONMENT);
    let tree = raw(&fixture.manifest.source.tree);
    let previous = commit(&fixture.repository, tree, None, "Previous release\n");
    let merge = commit(&fixture.repository, tree, Some(raw(&previous)), "Squash merge of #7\n");
    let hub = Arc::new(Hub {
        source: fixture.manifest.source.head.clone(), merge, previous, inbox: Mutex::default(),
    });

    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let manifest: Value = serde_json::from_slice(submission.member("manifest.json").unwrap()).unwrap();
    assert_eq!(manifest["schema_version"], 2);
    assert_eq!(submission.manifest().attempt_proofs, Some(BTreeMap::from([(id.clone(), proof.clone())])));
    assert_eq!(ready(submit(hub.as_ref(), &fixture.git, &submission)).unwrap(), *submission.commit());
    let candidate = hub.current().expect("the submitted ref");
    assert_eq!((candidate.reference.as_str(), &candidate.commit), (submission.reference(), submission.commit()));

    let chain = Chain {
        inputs: InputDescriptor::Tree(fixture.manifest.source.tree.clone()),
        fixture, hub, store: Arc::new(MemoryStore::new()), cell, id, proof, submission,
    };

    // b: nothing is durable yet; the open inbox alone credits the cell.
    let open = chain.evaluate();
    let locator = chain.credited(&open);
    assert!(locator.starts_with(&format!("inbox:{}@", chain.submission.reference())), "{locator}");
    assert_eq!(open.consulted_inbox.len(), 1);
    assert!(chain.durable(&branch()).is_none());

    // c: the protected job verifies the ref's provenance again, persists the
    // submission, and writes the exact ingestion receipt.
    let ingestion = ready(verified(&chain.hub, &chain.fixture.git, &candidate));
    let cells = ready(persist_inbox(&context(), chain.store.as_ref(), &branch(), &ingestion)).unwrap();
    assert_eq!(cells, [(chain.cell.clone(), chain.inputs.clone())]);
    let receipt = ready(record_ingestion(chain.store.as_ref(), &context(), &ingestion.provenance, &cells)).unwrap();
    let durable = chain.durable(&branch()).expect("the durable record");
    chain.assert_proven(&durable);
    let listing = &chain.fixture.manifest.cells[0].expected_listing.as_ref().unwrap().sha256;
    assert!(chain.store.bytes(&keys().blob(listing).unwrap().0).is_some(), "the proof's listing is durable");
    (chain, ingestion.provenance, receipt)
}

#[test]
fn a_host_attempt_travels_from_staging_to_release_with_its_proof() {
    let (chain, provenance, receipt) = ingested();
    let reference = chain.submission.reference().to_owned();
    let durable = chain.durable(&branch()).unwrap();

    // c: acknowledgment rereads the exact receipt and only then removes the ref.
    ready(acknowledge(chain.store.as_ref(), &context(), chain.hub.as_ref(), &provenance, &receipt, |candidate| {
        let mut state = chain.hub.inbox.lock().unwrap();
        assert_eq!(state.current.as_ref(), Some(candidate));
        state.current = None;
        Ok(())
    }))
    .unwrap();
    assert!(chain.hub.current().is_none());
    match ready(closed_disposition(chain.store.as_ref(), &context(), chain.hub.as_ref(), &reference)).unwrap() {
        ClosedDisposition::Ingested(commit) => assert_eq!(&commit, chain.submission.commit()),
        ClosedDisposition::Refused => panic!("an acknowledged ref reads as refused"),
    }

    // d: with the ref gone the same attempt is credited from the durable copy.
    let read = chain.evaluate();
    let locator = chain.credited(&read);
    assert!(locator.starts_with("r2:"), "{locator}");
    assert!(read.consulted_inbox.is_empty());
    assert_eq!(chain.durable(&branch()).as_ref(), Some(&durable));

    // e: promotion of the merged pull request copies the record onto main.
    let client = chain.client();
    let release_plan = plan(&ENVIRONMENTS);
    let promotion = PromotionRequest::every_cell(context(), chain.hub.merge.clone(), &release_plan, "plan.json").unwrap();
    let boundary = ready(client.promote(&promotion)).unwrap();
    assert_eq!(boundary.covered().collect::<Vec<_>>(), [PULL_REQUEST]);
    let promoted: Vec<_> = boundary.cells.iter().filter(|cell| cell.outcome == evidence_client::contracts::CellOutcome::Promoted).map(|cell| &cell.cell).collect();
    assert_eq!(promoted, [&chain.cell]);
    let main = chain.durable(&Scope::Main).expect("main's record");
    chain.assert_proven(&main);
    assert_eq!(main.header().scope, "main");
    assert_eq!(main.groups(), durable.groups(), "the original group, its head and tree, unchanged");
    let proofs = |record: &CellRecord| serde_json::from_str::<Value>(&record.to_canonical().unwrap()).unwrap()["attempt_proofs"].clone();
    assert_eq!(proofs(&main), proofs(&durable), "the proof moves without being rewritten");

    // f: the other environments' cells first hold only proofless passes on
    // main, which the version-11 release plan leaves unproved; once each also
    // holds a truthful proof of its own pass, release readiness credits
    // this one from main's version-2 record, and authorization pins
    // exactly that record.
    let members = Members(chain.fixture.members.clone());
    let others = || ENVIRONMENTS.into_iter().filter(|environment| *environment != ENVIRONMENT);
    let header_on = |environment: &str| {
        let mut header = main.header().clone();
        header.cell.environment = environment.to_owned();
        header
    };
    for environment in others() {
        let record = legacy_record(&chain.fixture, &main, header_on(environment), environment);
        ready(append_record(chain.store.as_ref(), &keys(), &Scope::Main, &chain.inputs, &record, &members)).unwrap();
    }
    let candidates = vec![ReleaseCandidate::new("queue", "1.0.0", Some(PREVIOUS_TAG))];
    let release = ReleaseRequest::new(context(), chain.hub.merge.clone(), candidates, release_plan, "plan.json").unwrap();
    let report = ready(client.release_ready(&release)).unwrap();
    assert_eq!(report.verdict, Verdict::NotReady, "{report:?}");
    for decided in report.cells.iter().filter(|decided| decided.cell != chain.cell) {
        assert_ne!(decided.state, ReleaseCellState::Pass, "{decided:?}");
        assert!(decided.reasons.iter().any(|reason| reason.starts_with("execution-unproved: ")), "{decided:?}");
    }
    for environment in others() {
        let record = proven_record(&chain.fixture, &main, header_on(environment), &format!("{environment}-proven"), &chain.proof);
        ready(append_record(chain.store.as_ref(), &keys(), &Scope::Main, &chain.inputs, &record, &members)).unwrap();
    }
    let report = ready(client.release_ready(&release)).unwrap();
    assert_eq!(report.verdict, Verdict::Ready, "{report:?}");
    let decided = report.cells.iter().find(|decided| decided.cell == chain.cell).unwrap();
    assert_eq!(decided.state, ReleaseCellState::Pass, "{decided:?}");
    let evidence = decided.evidence.as_ref().unwrap();
    assert_eq!(evidence.observation, chain.id);
    let listing = &chain.fixture.manifest.cells[0].expected_listing.as_ref().unwrap().sha256;
    assert!(evidence.blobs.iter().any(|blob| &blob.sha256 == listing), "{:?}", evidence.blobs);

    let authorized = ready(client.authorize_release(&release)).unwrap();
    assert_eq!(authorized.outcome, AuthorizationOutcome::Authorized(AuthorizationBasis::Fresh), "{authorized:?}");
    let manifest = ReleaseManifest::load(&chain.store.bytes(&keys().release(TAG).unwrap().0).expect("the manifest")).unwrap();
    assert_eq!(manifest.head, chain.hub.merge.0);
    let citations = ready(manifest_citations(chain.store.as_ref(), &context(), &manifest)).unwrap().expect("every pin page verifies");
    let pinned: Vec<CellRecord> = citations
        .snapshots
        .iter()
        .map(|snapshot| CellRecord::load(&chain.store.bytes(&snapshot.0).unwrap()).unwrap())
        .filter(|record| record.header().cell == chain.cell)
        .collect();
    assert_eq!(pinned, [main], "the pin is main's version-2 record");
    assert!(citations.blobs.contains(listing), "the proof's listing is pinned");
}

#[test]
fn a_rollback_keeps_reading_v2_records_and_refuses_to_strip_their_proof() {
    let (chain, _, _) = ingested();
    let submitted = chain.hub.current().expect("the ingested ref is not yet acknowledged");
    let durable = chain.durable(&branch()).unwrap();

    let capable = Capabilities::runtime();
    let mut older = capable.clone();
    older.introduced.remove("attempt_proof");
    let paused = decide(Authority::Paused, &PinReading::Read(capable.clone()), &capable);
    let unpinned = decide(Authority::R2, &PinReading::Read(older), &capable);
    assert_eq!((paused.state, paused.reason), (ActivationState::Legacy, ActivationReason::AuthorityPaused));
    assert_eq!((unpinned.state, unpinned.reason), (ActivationState::Legacy, ActivationReason::PinNotCapable));
    for rollback in [&paused, &unpinned] {
        assert_eq!((rollback.proof_writes(), rollback.envelope_version()), (ProofWrites::Legacy, 1), "{rollback:?}");
        assert!(rollback.credit(), "the dual readers keep crediting");
    }

    // The version-2 record still qualifies, read once from both sources,
    // under the version-10 plan a rolled-back planner writes and the
    // version-11 one alike.
    for legacy in [true, false] {
        let result = chain.evaluate_under(legacy);
        chain.credited(&result);
        assert_eq!(result.decisions[0].candidates.len(), 1, "{:?}", result.decisions[0]);
    }

    // A generation-1-only client writes no version-2 record, and refuses to
    // replace the indexed one with its proofless append.
    let index = keys().cell_index(&branch(), &chain.cell, &chain.inputs).unwrap().0;
    let indexed = chain.store.bytes(&index);
    let members = Members(chain.fixture.members.clone());
    let legacy = legacy_record(&chain.fixture, &durable, durable.header().clone(), "legacy-writer");
    let within = |record: &CellRecord| {
        ready(append_record_within(
            chain.store.as_ref(), &keys(), &branch(), &chain.inputs, record, &members, &SystemClock, FIRST_GENERATION,
        ))
    };
    let calls = chain.store.calls().len();
    assert!(matches!(within(&durable), Err(EvidenceError::InvalidInput(_))));
    assert_eq!(chain.store.calls().len(), calls, "nothing is read or written");
    let refused = within(&legacy).expect_err("refused");
    assert!(matches!(refused, EvidenceError::IncompatibleVersion { .. }), "{refused}");
    assert_eq!(chain.store.bytes(&index), indexed);
    assert_eq!(chain.durable(&branch()).as_ref(), Some(&durable));

    // This build's legacy append merges into the record and keeps the proof.
    let receipt = ready(append_record(chain.store.as_ref(), &keys(), &branch(), &chain.inputs, &legacy, &members)).unwrap();
    assert_eq!(receipt.outcome, AppendOutcome::Merged);
    let merged = chain.durable(&branch()).unwrap();
    chain.assert_proven(&merged);
    assert_eq!(merged.observation_ids().len(), 2);
    for legacy in [true, false] {
        let after = chain.evaluate_under(legacy);
        assert_eq!(after.outcomes[0].outcome, Outcome::Passed, "{:?}", after.rejections);
        let unproved = after.rejections.iter().any(|reason| reason.starts_with("execution-unproved: "));
        assert_eq!(unproved, !legacy, "only the version-11 plan leaves the proofless append unproved: {:?}", after.rejections);
    }

    // The submitted ref is untouched and still reads as the version-2 submission.
    assert_eq!(chain.hub.current(), Some(submitted.clone()));
    let reread = ready(validate(&chain.fixture.git, context().repository_id, &submitted.reference, &submitted.commit)).unwrap();
    assert_eq!(reread.manifest(), chain.submission.manifest());
    assert_eq!(reread.manifest().attempt_proofs.as_ref().and_then(|proofs| proofs.get(&chain.id)), Some(&chain.proof));
}
