//! L1 coverage of the public proof and immutable Git inbox boundaries.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};

use async_trait::async_trait;
use evidence_client::canonical::{canonical, observation_identity};
use evidence_client::contracts::{Document, MEMBER_LIMIT, ProofCell};
use evidence_client::git_inputs::{GixObjects, ObjectId};
use evidence_client::inbox::{
    InboxCell, InboxManifest, InboxSelection, InboxTransport, prepare_members, prepare_selection, submit, validate, validate_with_budget,
};
use evidence_client::pending::{MemberRef, SourceContext};
use evidence_client::recording::staged::{junit_counts, project_public_completion, project_public_junit, project_public_listing};
use evidence_client::{CellKey, EvidenceError, GitObjects, RepositoryContext};
use serde_json::{Value, json};

use crate::common::ready;
use crate::recording::{Observed, lossless, observation};

const ENVIRONMENT: &str = "windows-latest";

fn proof_cell() -> ProofCell {
    ProofCell {
        package: "queue".to_owned(), gate: "L1".to_owned(), environment: ENVIRONMENT.to_owned(),
        head: "c26823f69310efb3ef13ad6d9ffa92da6dda7e2f".to_owned(), target: "x86_64-pc-windows-msvc".to_owned(),
        producer_kind: "hosted".to_owned(), run_id: Some("43053316051".to_owned()), attempt: Some(1),
    }
}

#[test]
fn public_proof_projects_shipped_nextest_listing_junit_and_completion() {
    let original_listing = include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json");
    let original_report = include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml");
    let original_completion = include_bytes!("../../../tests/fixtures/hosted-cell/completion/completion.json");
    let cell = proof_cell();
    let listing = project_public_listing(original_listing, &cell).unwrap();
    let report = project_public_junit(original_report, &listing, &cell.package).unwrap();
    let completion = project_public_completion(original_completion, &cell).unwrap();
    assert!(String::from_utf8_lossy(original_listing).contains("D:/a/"));
    for bytes in [&report, &listing, &completion] {
        assert!(!String::from_utf8_lossy(bytes).contains("D:/a/"));
    }
    assert_eq!(project_public_listing(&listing, &cell).unwrap(), listing);
    assert_eq!(project_public_junit(&report, &listing, &cell.package).unwrap(), report);
    assert_eq!(project_public_completion(&completion, &cell).unwrap(), completion);
    assert_eq!(junit_counts(&report), junit_counts(original_report));
}

#[test]
fn public_proof_rejects_unlisted_cases_and_strips_private_output_without_changing_failures() {
    let listing = br#"{"packages":{"queue":{"tests":["queue::worker::failure"]}}}"#;
    let input = br#"<testsuite name="queue" tests="1" failures="1" path="/private/data">
        <testcase name="worker::failure" classname="/private/class"><failure message="credential-shaped-fixture">
        private failure</failure><system-out>credential-shaped-fixture</system-out></testcase>
        <properties><property name="fixture" value="credential-shaped-fixture"/></properties>
    </testsuite>"#;
    let report = project_public_junit(input, listing, "queue").unwrap();
    let text = std::str::from_utf8(&report).unwrap();
    assert!(!text.contains("private") && !text.contains("credential-shaped") && !text.contains("properties"));
    let counts = junit_counts(&report).unwrap();
    assert_eq!((counts.total, counts.failed, counts.passed), (1, 1, 0));
    assert_eq!(counts.failing, ["queue::worker::failure"]);
    let unsafe_xml = std::str::from_utf8(input).unwrap().replace("worker::failure", "../private");
    assert!(project_public_junit(unsafe_xml.as_bytes(), listing, "queue").is_err());
    let wrong_name = std::str::from_utf8(input).unwrap().replace("worker::failure", "worker::another");
    assert!(project_public_junit(wrong_name.as_bytes(), listing, "queue").is_err());
}

pub(crate) fn commit(repository: &gix::Repository, tree: gix::ObjectId, parent: Option<gix::ObjectId>, msg: &str) -> ObjectId {
    let signature = gix::actor::Signature {
        name: "Fixture".into(), email: "fixture@invalid".into(), ..Default::default()
    };
    let id = repository.write_object(gix::objs::Commit {
        tree, parents: parent.into_iter().collect(), author: signature.clone(), committer: signature,
        encoding: None, message: msg.into(), extra_headers: Vec::new(),
    }).unwrap().detach();
    ObjectId(id.to_hex().to_string())
}

pub(crate) struct Fixture {
    pub(crate) _temp: tempfile::TempDir,
    pub(crate) repository: gix::Repository,
    pub(crate) git: GixObjects,
    pub(crate) manifest: InboxManifest,
    pub(crate) members: BTreeMap<String, Vec<u8>>,
}

impl Fixture {
    fn new() -> Self {
        Self::in_environment(ENVIRONMENT)
    }

    pub(crate) fn in_environment(environment: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let repository = gix::init_bare(temp.path()).unwrap();
        let tree = repository.write_object(gix::objs::Tree::empty()).unwrap().detach();
        let head = commit(&repository, tree, None, "Unpushed source\n");
        let tree = ObjectId(tree.to_hex().to_string());
        let git = GixObjects::open(temp.path()).unwrap();
        let source = SourceContext {
            repository_id: RepositoryContext::rusty_biscuit().repository_id,
            reference: "refs/heads/unpushed".to_owned(), head, tree,
        };
        let environment = environment.to_owned();
        let cell = CellKey { package: "queue".to_owned(), environment: environment.clone(), gate: "L1".to_owned() };
        Self { _temp: temp, repository, git, manifest: InboxManifest {
            source: source.clone(), environment, collections: Vec::new(), attachments: Vec::new(),
            cells: vec![InboxCell { cell, inputs: format!("tree-{}", source.tree.0), expected_listing: None, case_listing: None }],
            attempt_proofs: None, selection: None,
        }, members: BTreeMap::new() }
    }

    fn add_proof(&mut self, original_report: &[u8], original_listing: &[u8]) -> Vec<u8> {
        let listing = project_public_listing(original_listing, &proof_cell()).unwrap();
        let public = project_public_junit(original_report, &listing, "queue").unwrap();
        let listing_ref = MemberRef::of(&listing);
        let report_ref = MemberRef::of(&public);
        let mut recorded = observation(&Observed::new("queue", "pass", &public));
        recorded["producer"]["host"] = json!({"os": "Windows", "kernel": "public-inbox", "report_dir": "reports"});
        recorded["cell"]["counts"] = json!({"total": 82, "passed": 82, "failed": 0, "skipped": 0, "errored": 0});
        self.replace_collection(recorded);
        self.members.insert(format!("blobs/sha256/{}", listing_ref.sha256), listing);
        self.members.insert(format!("blobs/sha256/{}", report_ref.sha256), public.clone());
        self.manifest.attachments = vec![listing_ref.clone(), report_ref];
        self.manifest.attachments.sort();
        self.manifest.cells[0].expected_listing = Some(listing_ref);
        public
    }

    /// A selection-only submission of the fixture's source, as
    /// `inbox::prepare_selection` stages it.
    pub(crate) fn selection_only() -> Self {
        let source = Self::new().manifest.source;
        let (claim, selection) = crate::plan_publication::selection_for(&source);
        Self::with_selection(source, claim.to_canonical().unwrap().into_bytes(), selection)
    }

    /// A selection-only submission of exactly these claim and selection
    /// bytes, for one-member mutations.
    fn with_selection(source: SourceContext, claim: Vec<u8>, selection: Vec<u8>) -> Self {
        let mut fixture = Self::new();
        assert_eq!(fixture.manifest.source.tree, source.tree, "the fixture's empty tree is shared");
        fixture.manifest.source = source;
        let (claim_ref, selection_ref) = (MemberRef::of(&claim), MemberRef::of(&selection));
        let mut attachments = vec![claim_ref.clone(), selection_ref.clone()];
        attachments.sort();
        fixture.manifest.cells.clear();
        fixture.manifest.attachments = attachments;
        fixture.manifest.selection = Some(InboxSelection { claim: claim_ref.clone(), selection: selection_ref.clone() });
        fixture.members = BTreeMap::from([
            (format!("blobs/sha256/{}", claim_ref.sha256), claim),
            (format!("blobs/sha256/{}", selection_ref.sha256), selection),
        ]);
        fixture
    }

    fn replace_collection(&mut self, mut observation: Value) {
        let id = observation_identity(lossless(&observation).as_object().unwrap());
        observation["observation_id"] = id.into();
        let value = json!({
            "schema_version": 3, "environment": ENVIRONMENT, "head": self.manifest.source.head.0,
            "tree": self.manifest.source.tree.0, "observations": [observation],
        });
        let bytes = canonical(&lossless(&value)).into_bytes();
        let reference = MemberRef::of(&bytes);
        self.members.retain(|path, _| !path.starts_with("collections/"));
        self.members.insert(format!("collections/{}", reference.sha256), bytes);
        self.manifest.collections = vec![reference];
    }
}

#[test]
fn inbox_shipped_proof_round_trips_and_keeps_the_tested_commit_reachable() {
    let mut fixture = Fixture::new();
    let public = fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let first = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let second = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    assert_eq!(first.reference(), second.reference());
    assert_eq!(first.commit(), second.commit());
    assert_eq!(ready(fixture.git.is_ancestor(&fixture.manifest.source.head, first.commit())).unwrap(), Some(true));
    assert_eq!(first.attachment(&MemberRef::of(&public).sha256), Some(public.as_slice()));
    assert!(fixture.git.resolve(&fixture.manifest.source.reference).unwrap().is_none());
    let bytes = first.member("manifest.json").unwrap();
    let loaded = InboxManifest::load(bytes).unwrap();
    assert_eq!(loaded, fixture.manifest);
    let rewritten = loaded.to_canonical().unwrap();
    assert_eq!(InboxManifest::load(rewritten.as_bytes()).unwrap().to_canonical().unwrap(), rewritten);

    let mut charged = 0;
    let result = ready(validate_with_budget(&fixture.git, loaded.source.repository_id, first.reference(), first.commit(), |amount| {
        charged += amount;
        Err(EvidenceError::Unavailable("budget exhausted".to_owned()))
    }));
    assert!(matches!(result, Err(EvidenceError::Unavailable(_))) && charged > 0);
}

#[test]
fn inbox_manifest_rejects_invalid_shapes_at_their_pointer() {
    let mut fixture = Fixture::new();
    fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let text = fixture.manifest.to_canonical().unwrap();
    let good: Value = serde_json::from_str(&text).unwrap();
    assert!(InboxManifest::load(text.as_bytes()).is_ok());
    for (pointer, bad) in [
        ("/repository_id", Value::Null), ("/repository_id", json!("1131837348")),
        ("/repository_id", json!(0)), ("/collections", Value::Null), ("/collections", json!([])),
        ("/cells", json!({})), ("/cells", json!([])), ("/cells/0/expected_listing", Value::Null),
        ("/attachments", json!(5)), ("/attachments", json!([{}])), ("/attachments", json!([5])),
        ("/attachments/0/bytes", json!(0)), ("/attachments/0/bytes", json!(MEMBER_LIMIT as u64 + 1)),
        ("/cells/0/inputs", json!("tree-short")),
    ] {
        let mut candidate = good.clone();
        *candidate.pointer_mut(pointer).unwrap() = bad;
        let error = InboxManifest::load(candidate.to_string().as_bytes()).unwrap_err().to_string();
        assert!(error.contains(pointer), "{pointer}: {error}");
    }
    for field in ["repository_id", "tested_ref", "head", "tree", "environment", "collections", "cells", "attachments"] {
        let mut candidate = good.clone();
        candidate.as_object_mut().unwrap().remove(field);
        assert!(InboxManifest::load(candidate.to_string().as_bytes()).unwrap_err().to_string().contains(field));
    }
    let duplicate = format!("{{\"kind\":\"inbox_submission\",{}", &text[1..]);
    assert!(InboxManifest::load(duplicate.as_bytes()).unwrap_err().to_string().contains("duplicate"));
    assert!(InboxManifest::load(format!("{text}x").as_bytes()).is_err());
}

#[test]
fn inbox_rejects_original_report_or_count_bindings_that_do_not_match_the_projection() {
    let mut fixture = Fixture::new();
    let original = include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml");
    let projected = fixture.add_proof(original,
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"));
    let mut recorded = observation(&Observed::new("queue", "pass", &projected));
    recorded["producer"]["host"] = json!({"os": "Windows", "kernel": "public-inbox", "report_dir": "reports"});
    fixture.replace_collection(recorded.clone());
    let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap_err();
    assert!(error.to_string().contains("counts do not match"));
    let existing = MemberRef::of(&projected);
    let raw = MemberRef::of(original);
    fixture.members.remove(&format!("blobs/sha256/{}", existing.sha256));
    fixture.members.insert(format!("blobs/sha256/{}", raw.sha256), original.to_vec());
    fixture.manifest.attachments.retain(|item| item != &existing);
    fixture.manifest.attachments.push(raw.clone());
    fixture.manifest.attachments.sort();
    recorded["reports"][0]["sha256"] = raw.sha256.into();
    recorded["reports"][0]["bytes"] = raw.bytes.into();
    fixture.replace_collection(recorded);
    let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members)).unwrap_err();
    assert!(error.to_string().contains("outside its public projection"));
}

/// A hosted run's producer identity orders its attempts in qualification, so
/// a submission may never claim one, however well-formed.
#[test]
fn inbox_refuses_a_test_observation_claiming_a_hosted_producer() {
    let mut fixture = Fixture::new();
    let projected = fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    assert!(ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).is_ok(), "control: the hook submission is admitted");
    let mut recorded = observation(&Observed::new("queue", "pass", &projected));
    recorded["producer"] = json!({
        "kind": "hosted", "workflow": evidence_client::hosted::WORKFLOW_PATH, "run_id": "900", "attempt": 2,
        "host": {"os": "Windows", "kernel": "public-inbox", "report_dir": "reports"},
    });
    let digest = "a".repeat(64);
    recorded["proof"] = json!({
        "nextest_version": "0.9.100", "target": "x86_64-pc-windows-msvc",
        "expected_listing_digest": digest, "completion_record_digest": digest,
    });
    recorded["cell"]["counts"] = json!({"total": 82, "passed": 82, "failed": 0, "skipped": 0, "errored": 0});
    fixture.replace_collection(recorded);
    let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members)).unwrap_err();
    assert!(error.to_string().contains("observation metadata contains a private or malformed field"), "{error}");
}

#[test]
fn inbox_rejects_a_traversal_tree_and_requires_a_single_exact_parent() {
    let mut proof = Fixture::new();
    proof.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    for fixture in [proof, Fixture::selection_only()] {
        traversal_and_parent_are_refused(&fixture);
    }
}

fn traversal_and_parent_are_refused(fixture: &Fixture) {
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let tree = ready(fixture.git.commit_tree(submission.commit())).unwrap().unwrap();
    let raw = gix::ObjectId::from_bytes_or_panic(&tree.to_raw().unwrap());
    let forged = commit(&fixture.repository, raw, None, "No parent\n");
    let result = ready(validate(&fixture.git, fixture.manifest.source.repository_id, submission.reference(), &forged));
    assert!(result.unwrap_err().to_string().contains("sole parent"));

    let blob = fixture.repository.write_blob(b"private bytes").unwrap().detach();
    let tree = fixture.repository.write_object(gix::objs::Tree {
        entries: vec![gix::objs::tree::Entry { mode: gix::objs::tree::EntryKind::Blob.into(), filename: "..".into(), oid: blob }],
    }).unwrap().detach();
    let parent = gix::ObjectId::from_bytes_or_panic(&fixture.manifest.source.head.to_raw().unwrap());
    let forged = commit(&fixture.repository, tree, Some(parent), "Traversal\n");
    let result = ready(validate(&fixture.git, fixture.manifest.source.repository_id, submission.reference(), &forged));
    assert!(result.unwrap_err().to_string().contains("forbidden member path"));
}

struct Transport {
    tip: Mutex<Option<ObjectId>>,
    creates: AtomicUsize,
    response_lost: bool,
}

#[async_trait]
impl InboxTransport for Transport {
    async fn tip(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.tip.lock().unwrap().clone())
    }

    async fn create(&self, reference: &str, commit: &ObjectId) -> Result<(), EvidenceError> {
        assert!(reference.starts_with(evidence_client::inbox::REF_PREFIX));
        self.creates.fetch_add(1, Ordering::Relaxed);
        let mut tip = self.tip.lock().unwrap();
        assert!(tip.is_none(), "attempted to replace an immutable ref");
        *tip = Some(commit.clone());
        if self.response_lost {
            return Err(EvidenceError::Unavailable("create response lost".to_owned()));
        }
        Ok(())
    }
}

#[test]
fn inbox_reconciles_lost_create_and_matching_replay_without_replacement() {
    let mut fixture = Fixture::new();
    fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members)).unwrap();
    let transport = Transport { tip: Mutex::new(None), creates: AtomicUsize::new(0), response_lost: true };
    for _ in 0..2 {
        assert_eq!(ready(submit(&transport, &fixture.git, &submission)).unwrap(), *submission.commit());
    }
    assert_eq!(transport.creates.load(Ordering::Relaxed), 1);
    *transport.tip.lock().unwrap() = Some(fixture.manifest.source.head.clone());
    assert!(ready(submit(&transport, &fixture.git, &submission)).is_err());
    assert_eq!(transport.creates.load(Ordering::Relaxed), 1);
}

#[test]
fn public_proof_command_projection_binds_status_to_fixed_invocation_without_retaining_process_data() {
    use evidence_client::contracts::{ArtifactRef, CommandObservation, CommandObservationBody, CommandRun, Invocation};
    use evidence_client::recording::staged::{LOCAL_COMMAND_WORKFLOW, project_public_command};

    let status = br#"{"package":"queue","job":"check","environment":"windows-latest","result":"failure","dependents":["claudine"],"argv":["/private/worktree"],"output":"credential-shaped-fixture"}"#;
    let value = |bytes: &[u8]| ArtifactRef {
        reference: "/private/status.json".to_owned(),
        sha256: biscuit_hash::sha256_hash_bytes(bytes),
        bytes: bytes.len() as u64,
    };
    let body = CommandObservationBody {
        repository_id: RepositoryContext::rusty_biscuit().repository_id, environment: ENVIRONMENT.to_owned(),
        head: "1".repeat(40), tree: "2".repeat(40),
        run: CommandRun { workflow: LOCAL_COMMAND_WORKFLOW.to_owned(), run_id: "123".to_owned(), attempt: 1 },
        package: "queue".to_owned(), gate: "check".to_owned(), gate_input_identity: "a".repeat(64),
        invocation: Invocation { command: "check".to_owned(), target_kinds: vec!["lib".to_owned()],
            dependents: vec!["claudine".to_owned()], companions: Vec::new() },
        outcome: "fail".to_owned(), status: value(status), completion: None, retry_of: None,
    };
    let original = CommandObservation::new(body.clone()).unwrap();
    let staged = project_public_command(&original, status, None).unwrap();
    assert_ne!(original.id(), staged.observation.id());
    assert_eq!(staged.observation.body().status.reference, "status-queue-check-windows-latest/status.json");
    assert_eq!(staged.observation.body().status.sha256, biscuit_hash::sha256_hash_bytes(&staged.status));
    assert_eq!(staged.observation.body().invocation, body.invocation);
    assert_eq!(serde_json::from_slice::<Value>(&staged.status).unwrap(), json!({
        "package":"queue", "job":"check", "environment":ENVIRONMENT, "result":"failure", "dependents":["claudine"]
    }));
    let replay = project_public_command(&staged.observation, &staged.status, None).unwrap();
    assert_eq!(replay.observation, staged.observation);
    assert_eq!(replay.status, staged.status);
    let changed = br#"{"package":"queue","job":"check","environment":"windows-latest","result":"failure","dependents":["other"]}"#;
    let wrong = CommandObservation::new(CommandObservationBody { status: value(changed), ..body.clone() }).unwrap();
    assert!(project_public_command(&wrong, changed, None).unwrap_err().to_string().contains("dependents"));
    // A host's command can never claim a hosted run: the public inbox admits
    // only the capture-session identity.
    for workflow in [".github/workflows/ci.yml", "owner/repo/.github/workflows/ci.yml@refs/heads/main"] {
        let forged = CommandObservation::new(CommandObservationBody {
            run: CommandRun { workflow: workflow.to_owned(), run_id: "123".to_owned(), attempt: 1 },
            ..body.clone()
        })
        .unwrap();
        let refused = project_public_command(&forged, status, None).unwrap_err().to_string();
        assert!(refused.contains("non-public invocation metadata"), "{workflow}: {refused}");
    }
}

#[test]
fn inbox_pending_replay_uses_exact_staged_bytes_and_refuses_replaced_members() {
    use evidence_client::inbox::prepare_with_listings;
    use evidence_client::keys::branch_digest;
    use evidence_client::pending::PendingStore;
    use evidence_client::recording::{NativeFiles, RecordingRequest, record};
    use evidence_client::Scope;

    let mut fixture = Fixture::new();
    let public = fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let dirs = crate::recording::dirs();
    std::fs::write(dirs.run.join("queue-L1.xml"), &public).unwrap();
    let context = RepositoryContext::rusty_biscuit();
    let pending = PendingStore::open(&dirs.evidence, &context).unwrap();
    let original = &fixture.manifest.collections[0];
    let listing = fixture.manifest.cells[0].expected_listing.as_ref().unwrap();
    let cell = &fixture.manifest.cells[0].cell;
    let request = RecordingRequest {
        context, source: fixture.manifest.source.clone(),
        scope: Scope::Branch { digest: branch_digest(fixture.manifest.source.repository_id, "unpushed") },
        plan: crate::recording::plan(json!({"cells":[{"package":"queue","environment":ENVIRONMENT,"gate":"L1","reusable":true}]})),
        collection: fixture.members[&format!("collections/{}", original.sha256)].clone(),
        run_root: dirs.run,
    };
    let recorded = ready(record(&request, &fixture.git, &NativeFiles, &pending)).unwrap();
    let extra = evidence_client::recording::public_staging::PublicListings {
        selected: BTreeMap::from([(cell.clone(), fixture.members[&format!("blobs/sha256/{}", listing.sha256)].clone())]),
        ..Default::default()
    };
    let staged = ready(prepare_with_listings(&fixture.git, &recorded.bundle, &extra)).unwrap();
    assert_eq!(staged.manifest(), &fixture.manifest);
    assert_eq!(staged.collection(&original.sha256), Some(request.collection.as_slice()));
    assert_eq!(staged.attachment(&MemberRef::of(&public).sha256), Some(public.as_slice()));

    use evidence_client::inbox_transport::submit_saved;
    use evidence_client::recording::public_staging::save_listings;
    let bare = tempfile::tempdir().unwrap();
    gix::init_bare(bare.path()).unwrap();
    save_listings(recorded.bundle.path(), &extra).unwrap();
    let remote = bare.path().to_str().unwrap();
    let repo = fixture._temp.path();
    let accepted = ready(submit_saved(repo, remote, &recorded.bundle)).unwrap();
    assert_eq!(accepted.reference, staged.reference());
    assert_eq!(accepted.state, evidence_client::inbox::SubmissionState::Submitted);
    assert!(recorded.bundle.path().join("inbox-created").exists());
    assert_eq!(ready(submit_saved(repo, remote, &recorded.bundle)).unwrap(), accepted);
    let deletion = std::process::Command::new("git").current_dir(bare.path())
        .args(["update-ref", "-d", &accepted.reference, &accepted.commit.0]).output().unwrap();
    assert!(deletion.status.success(), "{:?}", deletion.stderr);
    let absent = ready(submit_saved(repo, remote, &recorded.bundle)).unwrap_err();
    assert!(absent.to_string().contains("durable lifetime acknowledgment"), "{absent}");
    assert!(GixObjects::open(bare.path()).unwrap().resolve(&accepted.reference).unwrap().is_none());

    let path = recorded.bundle.path().join("members").join(&original.sha256);
    std::fs::write(path, b"replaced after staging").unwrap();
    let refused = ready(prepare_with_listings(&fixture.git, &recorded.bundle, &extra)).unwrap_err();
    assert!(refused.to_string().contains("declared size"));
}

/// One recorded bundle with saved listings, an empty bare remote, and the
/// submission the bundle prepares.
struct Saved {
    fixture: Fixture,
    _dirs: crate::recording::Dirs,
    bundle: evidence_client::pending::PendingBundle,
    staged: evidence_client::inbox::ValidatedSubmission,
    bare: tempfile::TempDir,
}

impl Saved {
    fn new() -> Self {
        use evidence_client::inbox::prepare_with_listings;
        use evidence_client::keys::branch_digest;
        use evidence_client::pending::PendingStore;
        use evidence_client::recording::public_staging::save_listings;
        use evidence_client::recording::{NativeFiles, RecordingRequest, record};
        use evidence_client::Scope;

        let mut fixture = Fixture::new();
        let public = fixture.add_proof(
            include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
            include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
        );
        let dirs = crate::recording::dirs();
        std::fs::write(dirs.run.join("queue-L1.xml"), &public).unwrap();
        let context = RepositoryContext::rusty_biscuit();
        let pending = PendingStore::open(&dirs.evidence, &context).unwrap();
        let listing = fixture.manifest.cells[0].expected_listing.as_ref().unwrap();
        let cell = fixture.manifest.cells[0].cell.clone();
        let request = RecordingRequest {
            context, source: fixture.manifest.source.clone(),
            scope: Scope::Branch { digest: branch_digest(fixture.manifest.source.repository_id, "unpushed") },
            plan: crate::recording::plan(json!({"cells":[{"package":"queue","environment":ENVIRONMENT,"gate":"L1","reusable":true}]})),
            collection: fixture.members[&format!("collections/{}", fixture.manifest.collections[0].sha256)].clone(),
            run_root: dirs.run.clone(),
        };
        let bundle = ready(record(&request, &fixture.git, &NativeFiles, &pending)).unwrap().bundle;
        let extra = evidence_client::recording::public_staging::PublicListings {
            selected: BTreeMap::from([(cell, fixture.members[&format!("blobs/sha256/{}", listing.sha256)].clone())]),
            ..Default::default()
        };
        save_listings(bundle.path(), &extra).unwrap();
        let staged = ready(prepare_with_listings(&fixture.git, &bundle, &extra)).unwrap();
        let bare = tempfile::tempdir().unwrap();
        gix::init_bare(bare.path()).unwrap();
        Self { fixture, _dirs: dirs, bundle, staged, bare }
    }

    fn submit(&self, recovery: Option<evidence_client::inbox_transport::InboxRecovery<'_>>)
        -> Result<evidence_client::inbox::SubmitReceipt, EvidenceError>
    {
        let remote = self.bare.path().to_str().unwrap();
        ready(evidence_client::inbox_transport::submit_saved_with_recovery(
            self.fixture._temp.path(), remote, &self.bundle, recovery,
        ))
    }

    fn remote_tip(&self) -> Option<String> {
        GixObjects::open(self.bare.path()).unwrap().resolve(self.staged.reference()).unwrap().map(|id| id.0)
    }

    fn state(&self, name: &str) -> bool {
        self.bundle.path().join(name).exists()
    }

    /// A pre-receive hook that refuses every update, or none. Git for
    /// Windows runs hooks through its bundled `sh`.
    fn refuse_pushes(&self, refuse: bool) {
        let hook = self.bare.path().join("hooks").join("pre-receive");
        if !refuse {
            std::fs::remove_file(hook).unwrap();
            return;
        }
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, "#!/bin/sh\necho 'inbox closed for the fixture' >&2\nexit 1\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}

/// The forge after the protected ingester closed one lifetime of the ref:
/// creation 9 (the lifetime `verify_fixture_inbox` verifies), then deletion.
struct ClosedForge {
    reference: String,
    commit: ObjectId,
    lifetimes: bool,
}

#[async_trait]
impl evidence_client::provenance::InboxForge for ClosedForge {
    async fn repository_id(&self) -> Result<u64, EvidenceError> {
        Ok(RepositoryContext::rusty_biscuit().repository_id)
    }
    async fn inbox_refs(&self, _: Option<&str>) -> Result<evidence_client::provenance::InboxRefPage, EvidenceError> {
        unreachable!("recovery reads one exact ref")
    }
    async fn inbox_ref(&self, reference: &str) -> Result<Option<evidence_client::provenance::InboxRef>, EvidenceError> {
        assert_eq!(reference, self.reference);
        Ok(None)
    }
    async fn activity(&self, reference: &str, _: Option<&str>) -> Result<evidence_client::provenance::ActivityPage, EvidenceError> {
        use evidence_client::provenance::{Activity, ActivityKind, ActivityPage, Actor};
        assert_eq!(reference, self.reference);
        let entry = |id, kind, timestamp: &str| {
            let (before, after) = match kind {
                ActivityKind::Creation => (ObjectId("0".repeat(40)), self.commit.clone()),
                _ => (self.commit.clone(), ObjectId("0".repeat(40))),
            };
            Activity { id, reference: reference.to_owned(), before, after, timestamp: timestamp.to_owned(), kind,
                actor: Some(Actor { id: 8, login: "fixture-admin".to_owned() }) }
        };
        let entries = if self.lifetimes {
            vec![entry(10, ActivityKind::Deletion, "2026-11-19T21:00:00Z"), entry(9, ActivityKind::Creation, "2026-11-19T20:00:00Z")]
        } else {
            Vec::new()
        };
        Ok(ActivityPage { entries, next: None })
    }
    async fn active_rules(&self, _: &str) -> Result<Vec<evidence_client::provenance::RuleFact>, EvidenceError> {
        unreachable!("recovery reads no rules")
    }
    async fn permission(&self, _: &str) -> Result<Option<evidence_client::provenance::Permission>, EvidenceError> {
        unreachable!("recovery reads no permission")
    }
}

#[test]
fn a_saved_submission_rejected_before_creating_its_ref_retries_once_the_remote_accepts() {
    let saved = Saved::new();
    saved.refuse_pushes(true);
    let rejected = saved.submit(None).unwrap_err().to_string();
    assert!(rejected.contains("[remote rejected]"), "{rejected}");
    assert!(saved.remote_tip().is_none());
    assert!(!saved.state("inbox-create-attempt"), "a rejected push proves it created nothing");
    assert!(!saved.state("inbox-created"));

    saved.refuse_pushes(false);
    let accepted = saved.submit(None).unwrap();
    assert_eq!(accepted.reference, saved.staged.reference());
    assert_eq!(&accepted.commit, saved.staged.commit());
    assert_eq!(accepted.state, evidence_client::inbox::SubmissionState::Submitted);
    assert_eq!(saved.remote_tip(), Some(accepted.commit.0.clone()));
    assert!(saved.state("inbox-created"));
}

#[test]
fn an_accepted_saved_submission_replays_against_its_identical_ref_without_pushing() {
    let saved = Saved::new();
    let accepted = saved.submit(None).unwrap();
    // A remote refusing every push proves the replay pushes nothing.
    saved.refuse_pushes(true);
    assert_eq!(saved.submit(None).unwrap(), accepted);
}

#[test]
fn a_saved_push_with_no_remote_status_stays_refused_until_its_lifetime_is_known() {
    use crate::common::memory::MemoryStore;
    use evidence_client::inbox_transport::InboxRecovery;

    let saved = Saved::new();
    // A push that crashed or lost its connection after the marker was
    // written leaves only the marker.
    std::fs::write(saved.bundle.path().join("inbox-create-attempt"), saved.staged.reference()).unwrap();
    let refused = saved.submit(None).unwrap_err().to_string();
    assert!(refused.contains("ended without a status from the remote"), "{refused}");
    assert!(refused.contains("durable lifetime acknowledgment"), "{refused}");
    assert!(saved.remote_tip().is_none(), "an uncertain attempt is never pushed again blindly");

    let context = RepositoryContext::rusty_biscuit();
    let store = MemoryStore::new();
    let forge = ClosedForge { reference: saved.staged.reference().to_owned(), commit: saved.staged.commit().clone(), lifetimes: false };
    let recovery = InboxRecovery { context: &context, forge: &forge, store: &store };
    let unknown = saved.submit(Some(recovery)).unwrap_err().to_string();
    assert!(unknown.contains("ended without a status from the remote"), "{unknown}");
    assert!(unknown.contains("cannot verify the last closed inbox lifetime"), "{unknown}");
    assert!(saved.remote_tip().is_none());
}

fn closed_forge(accepted: &evidence_client::inbox::SubmitReceipt) -> ClosedForge {
    ClosedForge { reference: accepted.reference.clone(), commit: accepted.commit.clone(), lifetimes: true }
}

/// A saved submission in the state a real create push followed by the
/// remote's deletion leaves (the bundle's `inbox-created` record, no ref on
/// the remote), with that push's receipt. The real round trip is
/// `a_saved_ref_closed_after_creation_is_refused_without_durable_recovery`;
/// the disposition tests start from its outcome rather than repeating it,
/// because each real push costs several Git processes, which made the single
/// test that held every disposition exceed the L1 budget on Windows.
fn closed_saved_ref() -> (Saved, evidence_client::inbox::SubmitReceipt) {
    let saved = Saved::new();
    std::fs::write(saved.bundle.path().join("inbox-created"), saved.staged.reference()).unwrap();
    let accepted = evidence_client::inbox::SubmitReceipt {
        reference: saved.staged.reference().to_owned(),
        commit: saved.staged.commit().clone(),
        state: evidence_client::inbox::SubmissionState::Submitted,
    };
    (saved, accepted)
}

#[test]
fn a_saved_ref_closed_after_creation_is_refused_without_durable_recovery() {
    let saved = Saved::new();
    let accepted = saved.submit(None).unwrap();
    let deletion = std::process::Command::new("git").current_dir(saved.bare.path())
        .args(["update-ref", "-d", &accepted.reference, &accepted.commit.0]).output().unwrap();
    assert!(deletion.status.success(), "{:?}", deletion.stderr);
    let closed = saved.submit(None).unwrap_err().to_string();
    assert!(closed.contains("was created by an earlier submission"), "{closed}");
    assert!(closed.contains("durable lifetime acknowledgment"), "{closed}");

    // The state the disposition tests start from.
    let (seam, receipt) = closed_saved_ref();
    assert_eq!(receipt, accepted);
    assert_eq!(std::fs::read(seam.bundle.path().join("inbox-created")).unwrap(), std::fs::read(saved.bundle.path().join("inbox-created")).unwrap());
    assert_eq!(saved.remote_tip(), None);
}

#[test]
fn a_saved_ref_closed_after_creation_stays_refused_without_a_durable_disposition() {
    use crate::common::memory::MemoryStore;
    use evidence_client::inbox_transport::InboxRecovery;

    let (saved, accepted) = closed_saved_ref();
    let context = RepositoryContext::rusty_biscuit();
    let forge = closed_forge(&accepted);
    let empty = MemoryStore::new();
    let pending = saved.submit(Some(InboxRecovery { context: &context, forge: &forge, store: &empty })).unwrap_err();
    assert!(pending.to_string().contains("no unambiguous durable inbox disposition"), "{pending}");
}

#[test]
fn a_saved_ref_closed_after_ingestion_is_stored_and_never_recreated() {
    use crate::common::memory::MemoryStore;
    use evidence_client::inbox::SubmissionState;
    use evidence_client::inbox_transport::InboxRecovery;
    use evidence_client::keys::InputDescriptor;
    use evidence_client::provenance::record_ingestion;

    let (saved, accepted) = closed_saved_ref();
    let context = RepositoryContext::rusty_biscuit();
    let lifetime = crate::provenance::verify_fixture_inbox(saved.staged.clone()).provenance;
    let forge = closed_forge(&accepted);
    let ingested = MemoryStore::new();
    let cell = saved.fixture.manifest.cells[0].cell.clone();
    ready(record_ingestion(&ingested, &context, &lifetime, &[(cell, InputDescriptor::Tree(ObjectId("a".repeat(40))))])).unwrap();
    let stored = saved.submit(Some(InboxRecovery { context: &context, forge: &forge, store: &ingested })).unwrap();
    assert_eq!(stored.state, SubmissionState::Stored);
    assert_eq!(stored.commit, accepted.commit);
    assert!(saved.remote_tip().is_none(), "an ingested lifetime is never recreated");
}

#[test]
fn a_saved_ref_closed_after_refusal_is_recreated() {
    use crate::common::memory::MemoryStore;
    use evidence_client::inbox_transport::InboxRecovery;
    use evidence_client::provenance::record_refusal;

    let (saved, accepted) = closed_saved_ref();
    let context = RepositoryContext::rusty_biscuit();
    let lifetime = crate::provenance::verify_fixture_inbox(saved.staged.clone()).provenance;
    let forge = closed_forge(&accepted);
    let refused = MemoryStore::new();
    ready(record_refusal(&refused, &context, &lifetime, 1_796_328_000, "invalid payload")).unwrap();
    let retried = saved.submit(Some(InboxRecovery { context: &context, forge: &forge, store: &refused })).unwrap();
    assert_eq!(retried, accepted);
    assert_eq!(saved.remote_tip(), Some(accepted.commit.0.clone()));
}

/// The forge as an inbox reader sees it: the source branch's tip, `main`'s
/// tip, and the merged pull requests into `main`.
#[derive(Default)]
struct SourceForge {
    branch: Option<ObjectId>,
    main: Option<ObjectId>,
    merged: Vec<evidence_client::promotion::PullRequestFacts>,
}

impl SourceForge {
    /// Only the source branch, at `branch`; `main` holds no such commit.
    fn at(branch: Option<ObjectId>) -> Self {
        Self { branch, ..Self::default() }
    }
}

#[async_trait]
impl evidence_client::Forge for SourceForge {
    async fn pull_request(&self, _: u64) -> Result<Option<evidence_client::promotion::PullRequestFacts>, EvidenceError> { Ok(None) }
    async fn merged_pull_requests(&self, _: Option<&str>) -> Result<evidence_client::promotion::PullRequestPage, EvidenceError> {
        Ok(evidence_client::promotion::PullRequestPage { pulls: self.merged.clone(), next: None })
    }
    async fn branch_head(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError> {
        match name {
            "unpushed" => Ok(self.branch.clone()),
            "main" => Ok(self.main.clone()),
            other => panic!("no branch {other} in this fixture"),
        }
    }
    async fn tag_target(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> { Ok(None) }
    async fn release(&self, _: &str) -> Result<Option<evidence_client::promotion::ReleaseFacts>, EvidenceError> { Ok(None) }
}

struct InboxRounds(Mutex<std::collections::VecDeque<evidence_client::qualification::InboxRound>>);

#[async_trait]
impl evidence_client::qualification::InboxReader for InboxRounds {
    async fn discover(
        &self, budget: &mut evidence_client::provenance::DiscoveryBudget,
    ) -> evidence_client::qualification::InboxRound {
        budget.charge_ref().unwrap();
        self.0.lock().unwrap().pop_front().expect("a scripted discovery round")
    }
}

fn decision_request(head: ObjectId, filter: Option<&str>) -> evidence_client::VerificationRequest {
    let repository = RepositoryContext::rusty_biscuit();
    let scope = evidence_client::Scope::Branch { digest: evidence_client::keys::branch_digest(repository.repository_id, "unpushed") };
    decision_request_in(scope, head, filter)
}

fn decision_request_in(scope: evidence_client::Scope, head: ObjectId, filter: Option<&str>) -> evidence_client::VerificationRequest {
    let repository = RepositoryContext::rusty_biscuit();
    let mut cell = json!({ "package": "queue", "environment": ENVIRONMENT, "gate": "L1", "reusable": true });
    if let Some(filter) = filter {
        cell["test_filter"] = json!(filter);
    }
    let plan = evidence_client::qualification::Plan::from_bytes(json!({"schema_version": 10, "cells":[cell]}).to_string().as_bytes(), "plan").unwrap();
    evidence_client::VerificationRequest::every_cell(repository, scope, head, plan).unwrap()
}

#[test]
fn inbox_pass_waits_for_the_source_push_and_a_readable_durable_lane() {
    use evidence_client::qualification::{InboxRound, evaluate_sources};
    let mut fixture = Fixture::new();
    fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let request = decision_request(fixture.manifest.source.head.clone(), None);
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members)).unwrap();
    let store = crate::common::memory::MemoryStore::new();
    for (landed, readable, expected) in [(false, true, 0), (true, false, 0), (true, true, 1)] {
        let forge = SourceForge::at(landed.then(|| fixture.manifest.source.head.clone()));
        let batch = InboxRound {
            verified: vec![crate::provenance::verify_fixture_inbox(submission.clone())],
            ..InboxRound::default()
        };
        let inbox = InboxRounds(Mutex::new([batch].into()));
        let result = ready(evaluate_sources(
            request.context(), &fixture.git, &forge, readable.then_some(&store as &dyn evidence_client::ObjectStore),
            &request, Some(&inbox),
        )).unwrap();
        assert_eq!(result.accepted().count(), expected, "{result:?}");
        if !landed {
            assert!(result.rejections.iter().any(|reason| reason.contains("inbox-pending")));
        } else if !readable {
            assert!(result.rejections.iter().any(|reason| reason.contains("durable-evidence-unavailable")));
        } else {
            let proof = &result.accepted_evidence[0].entry;
            let locator = proof.get("evidence").and_then(evidence_client::canonical::Json::as_object).unwrap();
            assert_eq!(locator.get("inbox_ref").and_then(evidence_client::canonical::Json::as_str), Some(submission.reference()));
        }
    }
}

/// How many cells an open-inbox read under `scope` at `head` credits from
/// `verified` alone, over a readable empty store, and its rejections.
fn inbox_read(
    fixture: &Fixture, forge: &SourceForge, scope: evidence_client::Scope, head: &ObjectId,
    verified: evidence_client::qualification::VerifiedInbox,
) -> (usize, Vec<String>) {
    use evidence_client::qualification::{InboxRound, evaluate_sources};
    let request = decision_request_in(scope, head.clone(), None);
    let store = crate::common::memory::MemoryStore::new();
    let inbox = InboxRounds(Mutex::new([InboxRound { verified: vec![verified], ..InboxRound::default() }].into()));
    let result = ready(evaluate_sources(
        request.context(), &fixture.git, forge, Some(&store as &dyn evidence_client::ObjectStore), &request, Some(&inbox),
    )).unwrap();
    (result.accepted().count(), result.rejections.clone())
}

/// A branch submission whose tested commit `main` already reaches is main
/// evidence: ingestion lands it on `main` and a main reader takes it from
/// the open inbox, with no merged pull request, whether `main` is at the
/// commit or past it. With `main` elsewhere (an unmerged branch head) it
/// stays branch evidence that only the branch's own readers take.
#[test]
fn a_branch_submission_main_already_reaches_is_main_evidence_and_an_unmerged_one_is_its_branch_s() {
    let mut fixture = Fixture::new();
    fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let repository = RepositoryContext::rusty_biscuit();
    let head = fixture.manifest.source.head.clone();
    let raw = |id: &ObjectId| gix::ObjectId::from_bytes_or_panic(&id.to_raw().unwrap());
    let tree = raw(&fixture.manifest.source.tree);
    let past = commit(&fixture.repository, tree, Some(raw(&head)), "Merge of the tested commit\n");
    let elsewhere = commit(&fixture.repository, tree, None, "Unrelated main\n");
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let verified = || crate::provenance::verify_fixture_inbox(submission.clone());
    let branch = evidence_client::Scope::Branch { digest: evidence_client::keys::branch_digest(repository.repository_id, "unpushed") };
    assert_eq!(submission.manifest().source.reference, "refs/heads/unpushed", "a branch spelling, not main's");

    for main in [head.clone(), past] {
        let forge = SourceForge { branch: Some(head.clone()), main: Some(main.clone()), ..SourceForge::default() };
        assert_eq!(ready(verified().landed_scope(&repository, &forge, &fixture.git)).unwrap(), Some(evidence_client::Scope::Main));
        assert_eq!(inbox_read(&fixture, &forge, evidence_client::Scope::Main, &head, verified()).0, 1, "main at {}", main.0);
        assert_eq!(inbox_read(&fixture, &forge, branch.clone(), &head, verified()).0, 1);
    }

    let forge = SourceForge { branch: Some(head.clone()), main: Some(elsewhere), ..SourceForge::default() };
    assert_eq!(ready(verified().landed_scope(&repository, &forge, &fixture.git)).unwrap(), Some(branch.clone()));
    let (main_credits, rejections) = inbox_read(&fixture, &forge, evidence_client::Scope::Main, &head, verified());
    assert_eq!(main_credits, 0);
    assert!(rejections.iter().any(|reason| reason.contains("outside the eligible landed scope")), "{rejections:?}");
    assert_eq!(inbox_read(&fixture, &forge, branch, &head, verified()).0, 1, "the branch reader takes its own head");
}

/// A tested commit a squash merge left off `main` reaches a main reader
/// only through a merged same-repository pull request that carried it, and
/// ingestion keeps it on its branch, for promotion to move with its own
/// merge and input checks. Without a merge, or from another repository's
/// pull request, it is not main's.
#[test]
fn a_squash_merged_head_reaches_main_readers_only_through_its_merged_same_repository_pull_request() {
    use evidence_client::promotion::PullRequestFacts;
    let mut fixture = Fixture::new();
    fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let repository = RepositoryContext::rusty_biscuit();
    let head = fixture.manifest.source.head.clone();
    let tree = gix::ObjectId::from_bytes_or_panic(&fixture.manifest.source.tree.to_raw().unwrap());
    let squash = commit(&fixture.repository, tree, None, "Squash merge of #7\n");
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let verified = || crate::provenance::verify_fixture_inbox(submission.clone());
    let pull = |repository_id: u64| PullRequestFacts {
        number: 7, head_repository_id: repository_id, head_ref: "refs/heads/unpushed".to_owned(),
        head_sha: head.clone(), merge_commit: Some(squash.clone()),
    };
    let branch = evidence_client::Scope::Branch { digest: evidence_client::keys::branch_digest(repository.repository_id, "unpushed") };

    let cases = [
        (Vec::new(), None, 0),
        (vec![pull(repository.repository_id + 1)], None, 0),
        (vec![pull(repository.repository_id)], Some(branch), 1),
    ];
    for (merged, landed, credited) in cases {
        let forge = SourceForge { branch: None, main: Some(squash.clone()), merged };
        assert_eq!(ready(verified().landed_scope(&repository, &forge, &fixture.git)).unwrap(), landed);
        assert_eq!(inbox_read(&fixture, &forge, evidence_client::Scope::Main, &squash, verified()).0, credited);
    }
}

#[test]
fn acknowledged_inbox_race_uses_the_durable_revision_and_keeps_narrowed_reuse_scoped() {
    use evidence_client::qualification::{InboxRound, evaluate_sources, persist_inbox};
    let mut fixture = Fixture::new();
    let report = fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let filter = "test(=something)";
    let mut item = observation(&Observed::new("queue", "pass", &report));
    item["producer"]["host"] = json!({"os":"Windows","kernel":"public-inbox","report_dir":"reports"});
    item["cell"]["counts"] = json!({"total":82,"passed":82,"failed":0,"skipped":0,"errored":0});
    item["cell"]["test_filter"] = json!(filter);
    fixture.replace_collection(item);
    let head = fixture.manifest.source.head.clone();
    fixture.manifest.cells[0].inputs = evidence_client::keys::InputDescriptor::narrowed(&crate::common::test_input(filter), fixture.manifest.source.tree.clone())
        .segments().unwrap().join("/");
    let request = decision_request(head.clone(), Some(filter));
    let wrong = decision_request(head.clone(), Some("test(=another)"));
    let forge = SourceForge::at(Some(head));
    let store = crate::common::memory::MemoryStore::new();
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members)).unwrap();
    let verified = crate::provenance::verify_fixture_inbox(submission);
    ready(persist_inbox(request.context(), &store, request.scope(), &verified)).unwrap();
    let inbox = InboxRounds(Mutex::new([InboxRound { changed: true, ..InboxRound::default() }, InboxRound::default()].into()));
    let result = ready(evaluate_sources(request.context(), &fixture.git, &forge, Some(&store), &request, Some(&inbox))).unwrap();
    assert_eq!(result.rounds, 2);
    assert_eq!(result.accepted().count(), 1, "{result:?}");
    assert!(canonical(&evidence_client::qualification::accepted_json(&result)).contains("revision"));
    let absent = ready(evaluate_sources(wrong.context(), &fixture.git, &forge, Some(&store), &wrong, None)).unwrap();
    assert_eq!(absent.accepted().count(), 0);
}

#[test]
fn inbox_pass_cannot_hide_a_newer_durable_failure_and_pending_failures_stay_visible() {
    use evidence_client::qualification::{InboxRound, evaluate_sources, persist_inbox};
    let mut fixture = Fixture::new();
    let expected = include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json");
    fixture.add_proof(include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"), expected);
    let previous = fixture.manifest.source.head.clone();
    let pass = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();

    let tree = gix::ObjectId::from_bytes_or_panic(&fixture.manifest.source.tree.to_raw().unwrap());
    let parent = gix::ObjectId::from_bytes_or_panic(&previous.to_raw().unwrap());
    let head = commit(&fixture.repository, tree, Some(parent), "New source\n");
    fixture.manifest.source.head = head.clone();
    fixture.members.clear();
    let mut listing: Value = serde_json::from_slice(expected).unwrap();
    listing["packages"]["queue"]["tests"] = json!(["queue::worker::failure"]);
    let failure = fixture.add_proof(
        br#"<testsuite name="queue" tests="1" failures="1"><testcase name="worker::failure"><failure/></testcase></testsuite>"#,
        listing.to_string().as_bytes(),
    );
    let mut item = observation(&Observed::new("queue", "fail", &failure));
    item["producer"]["host"] = json!({"os":"Windows","kernel":"public-inbox","report_dir":"reports"});
    item["cell"]["counts"] = json!({"total":1,"passed":0,"failed":1,"skipped":0,"errored":0});
    item["cell"]["failed_tests"] = json!(["queue::worker::failure"]);
    fixture.replace_collection(item);
    let failed = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();

    let request = decision_request(head.clone(), None);
    let forge = SourceForge::at(Some(head));
    let store = crate::common::memory::MemoryStore::new();
    let verified = crate::provenance::verify_fixture_inbox(failed.clone());
    ready(persist_inbox(request.context(), &store, request.scope(), &verified)).unwrap();

    for (item, storage) in [(pass, Some(&store as &dyn evidence_client::ObjectStore)), (failed, None)] {
        let inbox = InboxRounds(Mutex::new([InboxRound {
            verified: vec![crate::provenance::verify_fixture_inbox(item)],
            ..InboxRound::default()
        }].into()));
        let result = ready(evaluate_sources(request.context(), &fixture.git, &forge, storage, &request, Some(&inbox))).unwrap();
        assert_eq!(result.accepted().count(), 0, "{result:?}");
        assert!(result.blocked.values().any(|reason| reason.contains("fail")), "{result:?}");
        let evidence = result.known_failures.values().next().expect("verified unresolved failure");
        assert_eq!(evidence.get("outcome").and_then(evidence_client::canonical::Json::as_str), Some("fail"));
        let locator = evidence.get("evidence").and_then(evidence_client::canonical::Json::as_object).unwrap();
        let reference = locator.get("ref").and_then(evidence_client::canonical::Json::as_str).unwrap();
        assert!(reference.starts_with(if storage.is_some() { "r2:" } else { "inbox:" }), "{reference}");
        let (cell, blocking) = result.blocking_evidence.iter().next().expect("typed blocking evidence");
        assert_eq!(blocking.kind, evidence_client::qualification::BlockingKind::Failure);
        assert_eq!(Some(&blocking.reason), result.blocked.get(cell));
        let observation = locator.get("observation").and_then(evidence_client::canonical::Json::as_str).unwrap();
        let cited: Vec<(&str, &str)> =
            blocking.references.iter().map(|cited| (cited.identifier.as_str(), cited.source.as_str())).collect();
        assert_eq!(cited, [(observation, reference)], "the source is the accepted-entry locator");
    }
}

#[test]
fn inbox_acknowledgment_waits_for_durable_hook_listing_bytes() {
    use crate::common::memory::{Fault, MemoryStore, Op};
    use evidence_client::qualification::persist_inbox;

    let mut fixture = Fixture::new();
    fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let listing = fixture.manifest.cells[0].expected_listing.as_ref().unwrap().sha256.clone();
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members)).unwrap();
    let verified = crate::provenance::verify_fixture_inbox(submission);
    let store = MemoryStore::new();
    let repository = evidence_client::RepositoryContext::rusty_biscuit();
    let listing_key = evidence_client::keys::Keys::new(&repository).blob(&listing).unwrap();
    store.hook(Op::Get, &listing_key.0, 1, |_| {
        Some(Fault::Fail(EvidenceError::Unavailable("durable listing read lost".to_owned())))
    });
    let write = || ready(persist_inbox(&repository, &store, &evidence_client::Scope::Main, &verified));
    assert!(matches!(write(), Err(EvidenceError::Unavailable(reason)) if reason == "durable listing read lost"));
    assert!(!store.keys().iter().any(|key| key.contains("/inbox/ingested/")));
    assert!(!write().unwrap().is_empty());
    assert!(store.bytes(&listing_key.0).is_some());
}

/// Scripted discovery rounds and the relisting that follows each one.
struct Relisting {
    rounds: Mutex<std::collections::VecDeque<evidence_client::qualification::InboxRound>>,
    relists: Mutex<std::collections::VecDeque<evidence_client::qualification::InboxSnapshot>>,
}

#[async_trait]
impl evidence_client::qualification::InboxReader for Relisting {
    async fn discover(
        &self, budget: &mut evidence_client::provenance::DiscoveryBudget,
    ) -> evidence_client::qualification::InboxRound {
        budget.charge_ref().unwrap();
        self.rounds.lock().unwrap().pop_front().expect("a scripted discovery round")
    }

    async fn snapshot(
        &self, _: &mut evidence_client::provenance::DiscoveryBudget,
    ) -> Option<evidence_client::qualification::InboxSnapshot> {
        Some(self.relists.lock().unwrap().pop_front().expect("a scripted relisting"))
    }
}

fn version(submission: &evidence_client::inbox::ValidatedSubmission, commit: &ObjectId) -> evidence_client::qualification::InboxRefVersion {
    evidence_client::qualification::InboxRefVersion { reference: submission.reference().to_owned(), commit: commit.clone() }
}

fn listed(versions: &[&evidence_client::qualification::InboxRefVersion]) -> evidence_client::qualification::InboxSnapshot {
    evidence_client::qualification::InboxSnapshot::Listed(versions.iter().map(|version| (*version).clone()).collect())
}

fn round(
    submissions: &[&evidence_client::inbox::ValidatedSubmission],
    versions: &[&evidence_client::qualification::InboxRefVersion],
) -> evidence_client::qualification::InboxRound {
    evidence_client::qualification::InboxRound {
        verified: submissions.iter().map(|submission| crate::provenance::verify_fixture_inbox((*submission).clone())).collect(),
        snapshot: versions.iter().map(|version| (*version).clone()).collect(),
        ..Default::default()
    }
}

/// A passing and a failing submission of the same cell at the same head.
fn pass_and_failure() -> (Fixture, evidence_client::inbox::ValidatedSubmission, evidence_client::inbox::ValidatedSubmission) {
    let mut fixture = Fixture::new();
    let expected = include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json");
    fixture.add_proof(include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"), expected);
    let pass = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    fixture.members.clear();
    let mut listing: Value = serde_json::from_slice(expected).unwrap();
    listing["packages"]["queue"]["tests"] = json!(["queue::worker::failure"]);
    let report = fixture.add_proof(
        br#"<testsuite name="queue" tests="1" failures="1"><testcase name="worker::failure"><failure/></testcase></testsuite>"#,
        listing.to_string().as_bytes(),
    );
    let mut item = observation(&Observed::new("queue", "fail", &report));
    item["producer"]["host"] = json!({"os":"Windows","kernel":"public-inbox","report_dir":"reports"});
    item["cell"]["counts"] = json!({"total":1,"passed":0,"failed":1,"skipped":0,"errored":0});
    item["cell"]["failed_tests"] = json!(["queue::worker::failure"]);
    fixture.replace_collection(item);
    let failure = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    (fixture, pass, failure)
}

fn evaluate_with(
    fixture: &Fixture, store: &crate::common::memory::MemoryStore, inbox: &Relisting,
) -> evidence_client::VerificationResult {
    let request = decision_request(fixture.manifest.source.head.clone(), None);
    let forge = SourceForge::at(Some(fixture.manifest.source.head.clone()));
    ready(evidence_client::qualification::evaluate_sources(
        request.context(), &fixture.git, &forge, Some(store as &dyn evidence_client::ObjectStore), &request, Some(inbox),
    )).unwrap()
}

fn outcome(result: &evidence_client::VerificationResult) -> (evidence_client::qualification::Outcome, Option<&str>) {
    assert_eq!(result.outcomes.len(), 1, "{result:?}");
    (result.outcomes[0].outcome, result.outcomes[0].reason.as_deref())
}

#[test]
fn an_inbox_failure_added_during_evaluation_is_read_before_the_pass_is_credited() {
    use evidence_client::qualification::Outcome;
    let (fixture, pass, failure) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let (first, second) = (version(&pass, &head), version(&failure, &head));
    let inbox = Relisting {
        rounds: Mutex::new([round(&[&pass], &[&first]), round(&[&pass, &failure], &[&first, &second])].into()),
        relists: Mutex::new([listed(&[&first, &second]), listed(&[&first, &second])].into()),
    };
    let result = evaluate_with(&fixture, &crate::common::memory::MemoryStore::new(), &inbox);
    assert_eq!(result.rounds, 2);
    assert_eq!(result.accepted().count(), 0, "{result:?}");
    assert!(matches!(outcome(&result).0, Outcome::Failed | Outcome::Conflict), "{:?}", result.outcomes);
    assert_eq!(result.consulted_inbox.len(), 2);
}

#[test]
fn an_inbox_ref_removed_after_ingestion_is_credited_from_the_durable_copy() {
    use evidence_client::qualification::{Outcome, persist_inbox};
    let (fixture, pass, _) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let store = crate::common::memory::MemoryStore::new();
    let request = decision_request(head.clone(), None);
    ready(persist_inbox(request.context(), &store, request.scope(), &crate::provenance::verify_fixture_inbox(pass.clone()))).unwrap();
    let listed_ref = version(&pass, &head);
    let inbox = Relisting {
        rounds: Mutex::new([round(&[&pass], &[&listed_ref]), round(&[], &[])].into()),
        relists: Mutex::new([listed(&[]), listed(&[])].into()),
    };
    let result = evaluate_with(&fixture, &store, &inbox);
    assert_eq!(result.rounds, 2);
    assert_eq!(outcome(&result), (Outcome::Passed, None));
    assert!(result.consulted_inbox.is_empty());
    assert!(canonical(&evidence_client::qualification::accepted_json(&result)).contains("revision"));
}

#[test]
fn an_attempt_in_both_the_inbox_and_the_bucket_is_one_candidate() {
    use evidence_client::qualification::{Outcome, persist_inbox};
    let (fixture, pass, _) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let store = crate::common::memory::MemoryStore::new();
    let request = decision_request(head.clone(), None);
    ready(persist_inbox(request.context(), &store, request.scope(), &crate::provenance::verify_fixture_inbox(pass.clone()))).unwrap();
    let listed_ref = version(&pass, &head);
    let inbox = Relisting {
        rounds: Mutex::new([round(&[&pass], &[&listed_ref])].into()),
        relists: Mutex::new([listed(&[&listed_ref])].into()),
    };
    let result = evaluate_with(&fixture, &store, &inbox);
    assert_eq!(result.rounds, 1);
    assert_eq!(outcome(&result), (Outcome::Passed, None));
    assert_eq!(result.accepted_evidence.len(), 1);
    assert_eq!(result.decisions[0].candidates.len(), 1, "{:?}", result.decisions[0]);
}

#[test]
fn an_inbox_ref_that_moves_during_evaluation_is_read_again_at_its_new_commit() {
    use evidence_client::qualification::Outcome;
    let (fixture, pass, _) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let before = version(&pass, &head);
    let after = version(&pass, &ObjectId("b".repeat(40)));
    let inbox = Relisting {
        rounds: Mutex::new([round(&[&pass], &[&before]), round(&[&pass], &[&after])].into()),
        relists: Mutex::new([listed(&[&after]), listed(&[&after])].into()),
    };
    let result = evaluate_with(&fixture, &crate::common::memory::MemoryStore::new(), &inbox);
    assert_eq!(result.rounds, 2);
    assert_eq!(outcome(&result).0, Outcome::Passed, "{result:?}");
    assert_eq!(result.consulted_inbox[0].commit, after.commit);
}

#[test]
fn an_inbox_that_changes_every_round_leaves_the_cell_unavailable() {
    use evidence_client::qualification::{FRESHNESS_ROUNDS, Outcome, SourceOutage, SourceState};
    let (fixture, pass, _) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let listed_ref = version(&pass, &head);
    let rounds = FRESHNESS_ROUNDS as usize;
    let inbox = Relisting {
        rounds: Mutex::new(std::iter::repeat_with(|| round(&[&pass], &[&listed_ref])).take(rounds).collect()),
        relists: Mutex::new(std::iter::repeat_with(|| listed(&[])).take(rounds).collect()),
    };
    let result = evaluate_with(&fixture, &crate::common::memory::MemoryStore::new(), &inbox);
    assert_eq!(result.rounds, FRESHNESS_ROUNDS);
    assert_eq!(result.accepted().count(), 0);
    assert_eq!(outcome(&result), (Outcome::Unavailable, Some("freshness-exhausted")));
    assert_eq!(result.availability.inbox, SourceState::Unavailable(SourceOutage::ChangedEveryRound));
}

#[test]
fn a_failure_in_an_inbox_that_changes_every_round_is_unavailable_and_blocks_nothing_typed() {
    use evidence_client::qualification::{FRESHNESS_ROUNDS, Outcome};
    let (fixture, _, failure) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let listed_ref = version(&failure, &head);
    let rounds = FRESHNESS_ROUNDS as usize;
    let inbox = Relisting {
        rounds: Mutex::new(std::iter::repeat_with(|| round(&[&failure], &[&listed_ref])).take(rounds).collect()),
        relists: Mutex::new(std::iter::repeat_with(|| listed(&[])).take(rounds).collect()),
    };
    let result = evaluate_with(&fixture, &crate::common::memory::MemoryStore::new(), &inbox);
    assert_eq!(outcome(&result), (Outcome::Unavailable, Some("freshness-exhausted")));
    assert!(!result.blocked.is_empty(), "the cell still executes");
    assert!(result.blocking_evidence.is_empty(), "{:?}", result.blocking_evidence);
}

#[test]
fn an_unreadable_inbox_keeps_a_stable_durable_failure_without_its_proof() {
    use evidence_client::qualification::{InboxRound, Outcome, SourceOutage, SourceState, persist_inbox};
    let (fixture, _, failure) = pass_and_failure();
    let store = crate::common::memory::MemoryStore::new();
    let request = decision_request(fixture.manifest.source.head.clone(), None);
    ready(persist_inbox(request.context(), &store, request.scope(), &crate::provenance::verify_fixture_inbox(failure))).unwrap();
    let unreadable = || InboxRound { unavailable: Some(SourceOutage::ReadFailed), ..InboxRound::default() };
    let inbox = Relisting {
        rounds: Mutex::new(std::iter::repeat_with(unreadable).take(evidence_client::qualification::FRESHNESS_ROUNDS as usize).collect()),
        relists: Mutex::new(Default::default()),
    };
    let result = evaluate_with(&fixture, &store, &inbox);
    assert_eq!(result.accepted().count(), 0);
    assert_eq!(outcome(&result).0, Outcome::Failed, "{result:?}");
    assert_eq!(result.blocking_evidence.len(), 1, "a stable failure keeps its blocking evidence");
    assert_eq!(result.availability.inbox, SourceState::Unavailable(SourceOutage::ReadFailed));
    assert_eq!(result.availability.durable, SourceState::Available);
}

/// The version-11 fixture plan at `head`, read as a verification request.
fn v11_request(head: &ObjectId, edit: impl FnOnce(&mut Value)) -> (evidence_client::VerificationRequest, evidence_client::qualification::Plan) {
    let mut plan: Value = serde_json::from_str(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"
    )).unwrap();
    plan["head"] = json!(head.0);
    edit(&mut plan);
    let read = |bytes: &[u8]| evidence_client::qualification::Plan::from_bytes(bytes, "plan.json").unwrap();
    let bytes = plan.to_string().into_bytes();
    let request = evidence_client::VerificationRequest::every_cell(
        RepositoryContext::rusty_biscuit(), evidence_client::Scope::Main, head.clone(), read(&bytes),
    ).unwrap();
    (request, read(&bytes))
}

#[test]
fn a_version_11_plan_gets_one_typed_outcome_per_requirement_while_its_sources_change() {
    use evidence_client::qualification::{Outcome, Requirement, evaluate_sources};
    let (fixture, pass, failure) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let (request, plan) = v11_request(&head, |_| {});
    let (first, second) = (version(&pass, &head), version(&failure, &head));
    let inbox = Relisting {
        rounds: Mutex::new([round(&[&pass], &[&first]), round(&[&pass, &failure], &[&first, &second])].into()),
        relists: Mutex::new([listed(&[&first, &second]), listed(&[&first, &second])].into()),
    };
    let forge = SourceForge::at(Some(head.clone()));
    let store = crate::common::memory::MemoryStore::new();
    let result = ready(evaluate_sources(
        request.context(), &fixture.git, &forge, Some(&store as &dyn evidence_client::ObjectStore), &request, Some(&inbox),
    )).unwrap();
    assert_eq!(result.rounds, 2);

    let evidence_client::qualification::ReportingFacts::Known(reporting) = plan.reporting() else {
        panic!("version 11 carries reporting facts");
    };
    let mut wanted: Vec<(String, String, String)> = reporting
        .requirements()
        .iter()
        .map(|Requirement { cell, .. }| (cell.package.clone(), cell.environment.clone(), cell.gate.clone()))
        .collect();
    for planned in plan.cells() {
        let key = (planned.cell.package.clone(), planned.cell.environment.clone(), planned.cell.gate.clone());
        if !wanted.contains(&key) {
            wanted.push(key);
        }
    }
    let mut got: Vec<(String, String, String)> = result
        .outcomes
        .iter()
        .map(|outcome| (outcome.cell.package.clone(), outcome.cell.environment.clone(), outcome.cell.gate.clone()))
        .collect();
    wanted.sort();
    got.sort();
    assert_eq!(got, wanted, "exactly one outcome per requirement and dispatch cell");
    for outcome in &result.outcomes {
        assert_eq!(outcome.dispatch, plan.cell(&outcome.cell).is_some(), "{outcome:?}");
        assert_ne!(outcome.outcome, Outcome::Passed, "nothing in either source proves {outcome:?}");
    }
    let gap = result.outcomes.iter().find(|outcome| outcome.cell.package == "gamma" && outcome.cell.environment == "macos-latest").unwrap();
    assert_eq!((gap.outcome, gap.reason.as_deref()), (Outcome::AcceptedGap, Some("accepted-gap")));
    let lint = result.outcomes.iter().find(|outcome| outcome.cell.gate == "lint").unwrap();
    assert_eq!((lint.outcome, lint.reason.as_deref()), (Outcome::Unproved, Some("missing-receipt")), "no lint was recorded, so even its Clippy is unproved");
    assert!(result.accepted_evidence.is_empty());
    assert!(
        result.decisions.iter().all(|decision| plan.cell(&decision.cell).is_some()),
        "a reporting-only requirement never becomes a dispatch decision"
    );
}

#[test]
fn a_version_11_check_that_compiles_dependents_is_never_reused() {
    use evidence_client::qualification::{Outcome, evaluate_sources};
    let (fixture, _, _) = pass_and_failure();
    let head = fixture.manifest.source.head.clone();
    let (request, _) = v11_request(&head, |plan| {
        for list in ["cells", "reporting_requirements"] {
            for row in plan[list].as_array_mut().unwrap() {
                if row["package"] == "alpha" && row["environment"] == "ubuntu-latest" && row["gate"] == "check" {
                    let dependents = if list == "cells" { &mut row["dependents"] } else { &mut row["coverage"]["dependents"] };
                    *dependents = json!(["beta"]);
                    if list == "cells" {
                        row["reusable"] = json!(false);
                    }
                }
            }
        }
    });
    let inbox = Relisting { rounds: Mutex::new([round(&[], &[])].into()), relists: Mutex::new([listed(&[])].into()) };
    let forge = SourceForge::at(Some(head));
    let store = crate::common::memory::MemoryStore::new();
    let result = ready(evaluate_sources(
        request.context(), &fixture.git, &forge, Some(&store as &dyn evidence_client::ObjectStore), &request, Some(&inbox),
    )).unwrap();
    let check = result
        .outcomes
        .iter()
        .find(|outcome| outcome.cell.environment == "ubuntu-latest" && outcome.cell.gate == "check")
        .unwrap();
    assert_eq!((check.outcome, check.reason.as_deref(), check.dispatch), (Outcome::Unproved, Some("not-reusable"), true));
}

// --- version 2: attempt proofs through the public inbox ------------------------

/// The only observation of `fixture`'s test collection.
pub(crate) fn observation_id(fixture: &Fixture) -> String {
    let member = &fixture.manifest.collections[0];
    let collection: Value = serde_json::from_slice(&fixture.members[&format!("collections/{}", member.sha256)]).unwrap();
    collection["observations"][0]["observation_id"].as_str().unwrap().to_owned()
}

/// A proof of `fixture`'s test observation citing the selected listing the
/// observation already carries.
fn listing_proof(fixture: &Fixture) -> evidence_client::contracts::AttemptProof {
    use evidence_client::contracts::{OriginalContext, Selection, SupplementalRef};
    let listing = fixture.manifest.cells[0].expected_listing.clone().unwrap();
    let source = &fixture.manifest.source;
    let mut proof = crate::attempt_proofs::sample_proof();
    proof.binding.cell = fixture.manifest.cells[0].cell.clone();
    proof.binding.head = source.head.0.clone();
    proof.binding.tree = source.tree.0.clone();
    proof.binding.original = OriginalContext::Collection(fixture.manifest.collections[0].sha256.clone());
    proof.coverage.selection = Selection::Tests { filter: None, listing: "expected-L1.json".to_owned() };
    proof.coverage.companions = Vec::new();
    proof.coverage.references = vec![SupplementalRef { name: "expected-L1.json".to_owned(), sha256: listing.sha256, bytes: listing.bytes }];
    proof
}

/// The passing hook fixture at version 2 with `proof` keyed by its
/// observation.
pub(crate) fn proven_fixture() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.add_proof(
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
        include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
    );
    let proof = listing_proof(&fixture);
    fixture.manifest.attempt_proofs = Some(BTreeMap::from([(observation_id(&fixture), proof)]));
    fixture
}

#[test]
fn a_version_2_submission_round_trips_and_a_version_1_manifest_is_unchanged() {
    let mut fixture = proven_fixture();
    let proofs = fixture.manifest.attempt_proofs.take();
    let v1: Value = serde_json::from_str(&fixture.manifest.to_canonical().unwrap()).unwrap();
    assert_eq!(v1["schema_version"], 1);
    assert!(v1.get("attempt_proofs").is_none());

    fixture.manifest.attempt_proofs = proofs;
    let first = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let second = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    assert_eq!((first.reference(), first.commit()), (second.reference(), second.commit()));
    let read = ready(validate(&fixture.git, fixture.manifest.source.repository_id, first.reference(), first.commit())).unwrap();
    assert_eq!(read.manifest(), &fixture.manifest);
    let bytes = read.member("manifest.json").unwrap();
    assert_eq!(bytes, fixture.manifest.to_canonical().unwrap().as_bytes());
    assert_eq!(InboxManifest::load(bytes).unwrap().to_canonical().unwrap().as_bytes(), bytes);
    let v2: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(v2["schema_version"], 2);
    assert_eq!(v2["attempt_proofs"].as_object().unwrap().len(), 1);

    fixture.manifest.attempt_proofs = Some(BTreeMap::new());
    let empty = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members)).unwrap();
    assert_ne!(empty.reference(), first.reference());
    assert_eq!(empty.manifest().attempt_proofs, Some(BTreeMap::new()));
}

/// A case name, the pointer its error names, and its one edit to a manifest.
type ManifestCase = (&'static str, &'static str, Box<dyn Fn(&mut Value)>);

#[test]
fn inbox_proof_map_shapes_are_refused_at_their_pointer() {
    let fixture = proven_fixture();
    let good: Value = serde_json::from_str(&fixture.manifest.to_canonical().unwrap()).unwrap();
    let id = observation_id(&fixture);
    let entry = good["attempt_proofs"][&id].clone();
    let load = |edit: &dyn Fn(&mut Value)| {
        let mut candidate = good.clone();
        edit(&mut candidate);
        InboxManifest::load(candidate.to_string().as_bytes()).map_err(|error| error.to_string())
    };
    assert!(load(&|_| {}).is_ok());
    let cases: [ManifestCase; 7] = [
        ("null map", "/attempt_proofs", Box::new(|value| value["attempt_proofs"] = Value::Null)),
        ("missing map", "attempt_proofs", Box::new(|value| { value.as_object_mut().unwrap().remove("attempt_proofs"); })),
        ("array map", "/attempt_proofs", Box::new(|value| value["attempt_proofs"] = json!([]))),
        ("map on version 1", "/attempt_proofs", Box::new(|value| value["schema_version"] = json!(1))),
        ("malformed ID", "/attempt_proofs/ABC", Box::new(move |value| value["attempt_proofs"] = json!({"ABC": entry.clone()}))),
        ("unknown proof field", "extra", Box::new(|value| {
            let key = value["attempt_proofs"].as_object().unwrap().keys().next().unwrap().clone();
            value["attempt_proofs"][&key]["extra"] = json!(1);
        })),
        ("null proof", "/attempt_proofs/", Box::new(|value| {
            let key = value["attempt_proofs"].as_object().unwrap().keys().next().unwrap().clone();
            value["attempt_proofs"][&key] = Value::Null;
        })),
    ];
    for (name, pointer, edit) in &cases {
        let error = load(edit.as_ref()).expect_err(name);
        assert!(error.contains(pointer), "{name}: {error}");
    }
}

#[test]
fn an_inbox_proof_must_supplement_an_observation_and_carry_only_public_values() {
    use evidence_client::contracts::{OriginalContext, SupplementalRef};
    let fixture = proven_fixture();
    let id = observation_id(&fixture);
    let refuse = |edit: &dyn Fn(&mut BTreeMap<String, evidence_client::contracts::AttemptProof>)| {
        let mut manifest = fixture.manifest.clone();
        edit(manifest.attempt_proofs.as_mut().unwrap());
        ready(prepare_members(&fixture.git, &manifest, fixture.members.clone())).unwrap_err().to_string()
    };
    let edit_proof = |change: fn(&mut evidence_client::contracts::AttemptProof)| {
        let id = id.clone();
        move |proofs: &mut BTreeMap<String, evidence_client::contracts::AttemptProof>| change(proofs.get_mut(&id).unwrap())
    };
    let orphan = refuse(&|proofs| {
        let proof = proofs.remove(&id).unwrap();
        proofs.insert("e".repeat(64), proof);
    });
    assert!(orphan.contains("does not retain"), "{orphan}");
    let binding = refuse(&edit_proof(|proof| proof.binding.original = OriginalContext::Collection("f".repeat(64))));
    assert!(binding.contains("/binding"), "{binding}");
    let unretained = refuse(&edit_proof(|proof| {
        proof.coverage.references[0] = SupplementalRef { name: "expected-L1.json".to_owned(), sha256: "d".repeat(64), bytes: 4 };
    }));
    assert!(unretained.contains("not a member its observation carries"), "{unretained}");
    let tampered = refuse(&edit_proof(|proof| proof.coverage.references[0].bytes += 1));
    assert!(tampered.contains("not a member its observation carries"), "{tampered}");
    for private in [
        edit_proof(|proof| proof.execution.build.as_mut().unwrap().linker = "/usr/bin/cc".to_owned()),
        edit_proof(|proof| proof.execution.build.as_mut().unwrap().flags = vec!["-L/home/someone/lib".to_owned()]),
        edit_proof(|proof| proof.execution.tools.rust = Some("$HOME".to_owned())),
        edit_proof(|proof| proof.execution.build.as_mut().unwrap().flags = vec!["GITHUB_TOKEN=credential-shaped-fixture".to_owned()]),
        edit_proof(|proof| proof.execution.platform.target = Some("C:\\Users\\someone".to_owned())),
    ] {
        let error = refuse(&private);
        assert!(error.contains("outside its public projection"), "{error}");
    }
}

#[test]
fn the_read_path_refuses_a_version_2_submission_that_prepare_would_refuse() {
    let mut fixture = proven_fixture();
    let valid = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    // A submission built without the producer's checks: the same members and
    // a manifest whose proof names no observation of the submission.
    let proofs = fixture.manifest.attempt_proofs.as_mut().unwrap();
    let proof = proofs.pop_first().unwrap().1;
    proofs.insert("e".repeat(64), proof);
    let manifest = fixture.manifest.to_canonical().unwrap();
    let reference = fixture.manifest.reference().unwrap();
    let blob = |bytes: &[u8]| fixture.repository.write_blob(bytes).unwrap().detach();
    let entry = |name: &str, mode: gix::objs::tree::EntryKind, oid| gix::objs::tree::Entry { mode: mode.into(), filename: name.into(), oid };
    let tree = |mut entries: Vec<gix::objs::tree::Entry>| {
        entries.sort_by(|left, right| left.filename.cmp(&right.filename));
        fixture.repository.write_object(gix::objs::Tree { entries }).unwrap().detach()
    };
    let members = |prefix: &str| fixture.members.iter().filter_map(|(path, bytes)| {
        path.strip_prefix(prefix).map(|name| entry(name, gix::objs::tree::EntryKind::Blob, blob(bytes)))
    }).collect::<Vec<_>>();
    let sha256 = tree(vec![entry("sha256", gix::objs::tree::EntryKind::Tree, tree(members("blobs/sha256/")))]);
    let root = tree(vec![
        entry("blobs", gix::objs::tree::EntryKind::Tree, sha256),
        entry("collections", gix::objs::tree::EntryKind::Tree, tree(members("collections/"))),
        entry("manifest.json", gix::objs::tree::EntryKind::Blob, blob(manifest.as_bytes())),
    ]);
    let parent = gix::ObjectId::from_bytes_or_panic(&fixture.manifest.source.head.to_raw().unwrap());
    let forged = commit(&fixture.repository, root, Some(parent), "Forged proof\n");
    assert_ne!(reference, valid.reference());
    let error = ready(validate(&fixture.git, fixture.manifest.source.repository_id, &reference, &forged)).unwrap_err();
    assert!(error.to_string().contains("does not retain"), "{error}");
}

#[test]
fn the_public_inbox_admits_only_protocol_member_paths() {
    for fixture in [proven_fixture(), Fixture::selection_only()] {
        only_protocol_member_paths(&fixture);
    }
}

fn only_protocol_member_paths(fixture: &Fixture) {
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let tree = ready(fixture.git.commit_tree(submission.commit())).unwrap().unwrap();
    let entries = ready(fixture.git.tree(&tree)).unwrap().unwrap();
    let parent = gix::ObjectId::from_bytes_or_panic(&fixture.manifest.source.head.to_raw().unwrap());
    let blob = fixture.repository.write_blob(b"credential-shaped-fixture").unwrap().detach();
    for (name, extra) in [("src", true), (".env", false), ("home", true), ("credentials.json", false)] {
        let mut listed: Vec<gix::objs::tree::Entry> = entries.iter().map(|entry| gix::objs::tree::Entry {
            mode: gix::objs::tree::EntryMode::try_from(entry.mode).unwrap(), filename: entry.name.as_slice().into(),
            oid: gix::ObjectId::from_bytes_or_panic(&entry.id.to_raw().unwrap()),
        }).collect();
        let oid = if extra {
            fixture.repository.write_object(gix::objs::Tree { entries: vec![gix::objs::tree::Entry {
                mode: gix::objs::tree::EntryKind::Blob.into(), filename: "lib.rs".into(), oid: blob,
            }] }).unwrap().detach()
        } else {
            blob
        };
        let mode = if extra { gix::objs::tree::EntryKind::Tree } else { gix::objs::tree::EntryKind::Blob };
        listed.push(gix::objs::tree::Entry { mode: mode.into(), filename: name.into(), oid });
        listed.sort_by(|left, right| left.filename.cmp(&right.filename));
        let root = fixture.repository.write_object(gix::objs::Tree { entries: listed }).unwrap().detach();
        let forged = commit(&fixture.repository, root, Some(parent), "Private member\n");
        let error = ready(validate(&fixture.git, fixture.manifest.source.repository_id, submission.reference(), &forged)).unwrap_err();
        assert!(error.to_string().contains("forbidden member path"), "{name}: {error}");
    }
    let mut extra = fixture.members.clone();
    extra.insert(format!("blobs/sha256/{}", MemberRef::of(b"credential-shaped-fixture").sha256), b"credential-shaped-fixture".to_vec());
    let error = ready(prepare_members(&fixture.git, &fixture.manifest, extra)).unwrap_err();
    assert!(error.to_string().contains("member set differs"), "{error}");
}

#[test]
fn an_inbox_test_proof_reaches_the_execution_qualifier() {
    use evidence_client::qualification::{InboxRound, evaluate_sources};
    let mut fixture = proven_fixture();
    let request = decision_request(fixture.manifest.source.head.clone(), None);
    let forge = SourceForge::at(Some(fixture.manifest.source.head.clone()));
    let store = crate::common::memory::MemoryStore::new();
    let mut accepted = Vec::new();
    for proofs in [None, fixture.manifest.attempt_proofs.take()] {
        fixture.manifest.attempt_proofs = proofs;
        let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
        let inbox = InboxRounds(Mutex::new([InboxRound {
            verified: vec![crate::provenance::verify_fixture_inbox(submission)],
            ..InboxRound::default()
        }].into()));
        let result = ready(evaluate_sources(
            request.context(), &fixture.git, &forge, Some(&store as &dyn evidence_client::ObjectStore), &request, Some(&inbox),
        )).unwrap();
        accepted.push((result.accepted().count(), result.rejections.iter().any(|reason| reason.starts_with("execution-"))));
    }
    // Without proof the legacy pass stands; with it the plan, which names no
    // environment contract, cannot credit it.
    assert_eq!(accepted, [(1, false), (0, true)]);
}

#[test]
fn a_version_11_plan_leaves_a_proofless_pass_unproved_in_the_inbox_and_in_its_durable_copy() {
    use evidence_client::qualification::{InboxRound, Outcome, evaluate_sources, persist_inbox};
    let mut fixture = proven_fixture();
    let id = observation_id(&fixture);
    crate::lifecycle::qualify_on_windows(fixture.manifest.attempt_proofs.as_mut().unwrap().get_mut(&id).unwrap());
    let head = fixture.manifest.source.head.clone();
    let plan = evidence_client::qualification::Plan::from_bytes(&crate::lifecycle::plan_of(&[ENVIRONMENT], false), "plan").unwrap();
    let legacy = decision_request(head.clone(), None);
    let request =
        evidence_client::VerificationRequest::every_cell(legacy.context().clone(), legacy.scope().clone(), head.clone(), plan).unwrap();
    let forge = SourceForge::at(Some(head));
    let proven = fixture.manifest.attempt_proofs.take();
    for proofs in [None, proven] {
        let expected = if proofs.is_some() { (Outcome::Passed, None) } else { (Outcome::Unproved, Some("execution-unproved")) };
        fixture.manifest.attempt_proofs = proofs;
        let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
        let store = crate::common::memory::MemoryStore::new();
        let open = InboxRounds(Mutex::new([InboxRound {
            verified: vec![crate::provenance::verify_fixture_inbox(submission.clone())],
            ..InboxRound::default()
        }].into()));
        let evaluate = |inbox: &InboxRounds| {
            ready(evaluate_sources(
                request.context(), &fixture.git, &forge, Some(&store as &dyn evidence_client::ObjectStore), &request, Some(inbox),
            ))
            .unwrap()
        };
        let read = evaluate(&open);
        assert_eq!(outcome(&read), expected, "the open inbox: {:?}", read.rejections);
        assert_eq!(read.accepted().count(), usize::from(expected.0 == Outcome::Passed));

        ready(persist_inbox(request.context(), &store, request.scope(), &crate::provenance::verify_fixture_inbox(submission))).unwrap();
        let durable = evaluate(&InboxRounds(Mutex::new([InboxRound::default()].into())));
        assert!(durable.consulted_inbox.is_empty());
        assert_eq!(outcome(&durable), expected, "the durable copy: {:?}", durable.rejections);
    }
}

/// A submission of `alpha`'s passing `check` on `ubuntu-latest`, with an
/// attempt proof when `proven`; its command observation ID.
/// A hook test proof whose companion activity cites the cell's public
/// companion record: the record is admitted as a member only while it is
/// its own projection and records the activity's outcome.
#[test]
fn an_inbox_test_proof_may_cite_its_public_companion_record_and_nothing_else() {
    use evidence_client::contracts::{CompanionActivity, SupplementalRef};
    use evidence_client::recording::staged::{companion_record_name, project_public_companions};
    let submit = |record: &[u8], outcome: &str| {
        let mut fixture = proven_fixture();
        let id = observation_id(&fixture);
        let cell = fixture.manifest.cells[0].cell.clone();
        let name = companion_record_name(&cell.package, &cell.gate, &cell.environment);
        let reference = MemberRef::of(record);
        fixture.members.insert(format!("blobs/sha256/{}", reference.sha256), record.to_vec());
        fixture.manifest.attachments.push(reference.clone());
        fixture.manifest.attachments.sort();
        let proof = fixture.manifest.attempt_proofs.as_mut().unwrap().get_mut(&id).unwrap();
        proof.coverage.companions = vec![CompanionActivity { name: "frontend".to_owned(), outcome: outcome.to_owned(), references: vec![name.clone()] }];
        proof.coverage.references.push(SupplementalRef { name, sha256: reference.sha256, bytes: reference.bytes });
        proof.coverage.references.sort_by(|left, right| left.name.cmp(&right.name));
        ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).map_err(|error| error.to_string())
    };
    let public = project_public_companions(br#"{"frontend":{"outcome":"success","duration_s":2,"counts":null}}"#).unwrap();
    assert_eq!(public, br#"{"frontend":{"outcome":"success"}}"#, "only the outcome survives the projection");
    submit(&public, "pass").expect("the record of its own activity is admitted");

    let refused = |record: &[u8], outcome: &str, why: &str| {
        let error = submit(record, outcome).expect_err(why);
        assert!(error.contains("public companion record"), "{why}: {error}");
    };
    refused(&public, "fail", "a record whose outcome disagrees with the activity");
    refused(br#"{"frontend":{"outcome":"success","duration_s":2}}"#, "pass", "a record that is not its own projection");
    refused(br#"{"other":{"outcome":"success"}}"#, "pass", "a record of another suite");
}

/// A local producer that claims a CI workflow run for its command
/// observation is refused, though every byte it cites is intact: only the
/// local capture identity is a local command run.
#[test]
fn an_inbox_command_observation_claiming_a_ci_workflow_run_is_refused() {
    use evidence_client::contracts::{ArtifactRef, CommandObservation, CommandObservationBody, CommandRun, Invocation};
    let mut fixture = Fixture::in_environment("ubuntu-latest");
    let source = fixture.manifest.source.clone();
    let status = br#"{"package":"alpha","job":"check","environment":"ubuntu-latest","result":"failure","dependents":[]}"#.to_vec();
    let artifact = |reference: &str, bytes: &[u8]| ArtifactRef {
        reference: reference.to_owned(), sha256: biscuit_hash::sha256_hash_bytes(bytes), bytes: bytes.len() as u64,
    };
    for workflow in [".github/workflows/ci.yml", "owner/repo/.github/workflows/ci.yml@refs/heads/main"] {
        let forged = CommandObservation::new(CommandObservationBody {
            repository_id: source.repository_id, environment: "ubuntu-latest".to_owned(),
            head: source.head.0.clone(), tree: source.tree.0.clone(),
            run: CommandRun { workflow: workflow.to_owned(), run_id: "500".to_owned(), attempt: 1 },
            package: "alpha".to_owned(), gate: "check".to_owned(), gate_input_identity: "a".repeat(64),
            invocation: Invocation { command: "check".to_owned(), target_kinds: vec!["lib".to_owned(), "test".to_owned()],
                dependents: Vec::new(), companions: Vec::new() },
            outcome: "fail".to_owned(), status: artifact("status-alpha-check-ubuntu-latest/status.json", &status),
            completion: None, retry_of: None,
        }).unwrap();
        let collection = forged.canonical().into_bytes();
        fixture.members = BTreeMap::from([
            (format!("collections/{}", MemberRef::of(&collection).sha256), collection.clone()),
            (format!("blobs/sha256/{}", MemberRef::of(&status).sha256), status.clone()),
        ]);
        fixture.manifest.cells = vec![InboxCell {
            cell: CellKey { package: "alpha".to_owned(), environment: "ubuntu-latest".to_owned(), gate: "check".to_owned() },
            inputs: format!("tree-{}", source.tree.0), expected_listing: None, case_listing: None,
        }];
        fixture.manifest.collections = vec![MemberRef::of(&collection)];
        fixture.manifest.attachments = vec![MemberRef::of(&status)];
        fixture.manifest.attempt_proofs = None;
        let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap_err().to_string();
        assert!(error.contains("non-public invocation metadata"), "{workflow}: {error}");
    }
}

fn command_submission(fixture: &mut Fixture, proven: bool) -> (evidence_client::inbox::ValidatedSubmission, String) {
    use evidence_client::contracts::{ArtifactRef, CommandObservation, CommandObservationBody, CommandRun, Invocation, OriginalContext};
    use evidence_client::recording::staged::project_public_command;
    let source = fixture.manifest.source.clone();
    let status = br#"{"package":"alpha","job":"check","environment":"ubuntu-latest","result":"success","dependents":[]}"#;
    let completion = format!(
        r#"{{"schema_version":1,"package":"alpha","environment":"ubuntu-latest","gate":"check","complete":true,"head":"{}","run":"500","attempt":1,"reports":[]}}"#,
        source.head.0
    );
    let artifact = |reference: &str, bytes: &[u8]| ArtifactRef {
        reference: reference.to_owned(), sha256: biscuit_hash::sha256_hash_bytes(bytes), bytes: bytes.len() as u64,
    };
    let run = CommandRun { workflow: evidence_client::recording::staged::LOCAL_COMMAND_WORKFLOW.to_owned(), run_id: "500".to_owned(), attempt: 1 };
    let original = CommandObservation::new(CommandObservationBody {
        repository_id: source.repository_id, environment: "ubuntu-latest".to_owned(),
        head: source.head.0.clone(), tree: source.tree.0.clone(), run: run.clone(),
        package: "alpha".to_owned(), gate: "check".to_owned(), gate_input_identity: "a".repeat(64),
        invocation: Invocation { command: "check".to_owned(), target_kinds: vec!["lib".to_owned(), "test".to_owned()],
            dependents: Vec::new(), companions: Vec::new() },
        outcome: "pass".to_owned(), status: artifact("status.json", status),
        completion: Some(artifact("completion.json", completion.as_bytes())), retry_of: None,
    }).unwrap();
    let staged = project_public_command(&original, status, Some(completion.as_bytes())).unwrap();
    let id = staged.observation.id().to_owned();
    let collection = staged.observation.canonical().into_bytes();
    let completion = staged.completion.unwrap();
    let cell = CellKey { package: "alpha".to_owned(), environment: "ubuntu-latest".to_owned(), gate: "check".to_owned() };
    let mut attachments = vec![MemberRef::of(&staged.status), MemberRef::of(&completion)];
    attachments.sort();
    fixture.members = BTreeMap::from([
        (format!("collections/{}", MemberRef::of(&collection).sha256), collection.clone()),
        (format!("blobs/sha256/{}", MemberRef::of(&staged.status).sha256), staged.status.clone()),
        (format!("blobs/sha256/{}", MemberRef::of(&completion).sha256), completion.clone()),
    ]);
    fixture.manifest.cells = vec![InboxCell { cell: cell.clone(), inputs: format!("tree-{}", source.tree.0), expected_listing: None, case_listing: None }];
    fixture.manifest.collections = vec![MemberRef::of(&collection)];
    fixture.manifest.attachments = attachments;
    fixture.manifest.attempt_proofs = proven.then(|| {
        let mut proof = crate::execution::command_proof(&cell, &["lib", "test"]);
        proof.binding.head = source.head.0.clone();
        proof.binding.tree = source.tree.0.clone();
        proof.binding.original = OriginalContext::Run(run);
        BTreeMap::from([(id.clone(), proof)])
    });
    (ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap(), id)
}

fn proven_manifest_proof<'a>(fixture: &'a Fixture, id: &str) -> Option<&'a evidence_client::contracts::AttemptProof> {
    fixture.manifest.attempt_proofs.as_ref().and_then(|proofs| proofs.get(id))
}

/// The version-11 fixture plan at `head` with the environment contracts the
/// execution qualifier compares a proof with.
fn contracted_v11_request(head: &ObjectId) -> evidence_client::VerificationRequest {
    let (request, _) = v11_request(head, |plan| {
        let settings = crate::execution::environments();
        for list in ["environments", "reporting_environments"] {
            for record in plan[list].as_array_mut().unwrap() {
                let full = settings.as_array().unwrap().iter().find(|full| full["name"] == record["name"]).unwrap();
                record["build"] = full["build"].clone();
            }
        }
    });
    let digest = evidence_client::keys::branch_digest(RepositoryContext::rusty_biscuit().repository_id, "unpushed");
    evidence_client::VerificationRequest::every_cell(
        RepositoryContext::rusty_biscuit(), evidence_client::Scope::Branch { digest }, head.clone(), request.plan().clone(),
    ).unwrap()
}

#[test]
fn an_inbox_command_observation_qualifies_through_the_shared_resolver_before_and_after_ingestion() {
    use evidence_client::qualification::{InboxRound, Outcome, evaluate_sources, persist_inbox};
    let check = CellKey { package: "alpha".to_owned(), environment: "ubuntu-latest".to_owned(), gate: "check".to_owned() };
    let mut fixture = Fixture::in_environment("ubuntu-latest");
    let head = fixture.manifest.source.head.clone();
    let request = contracted_v11_request(&head);
    let forge = SourceForge::at(Some(head.clone()));
    let (unproven, _) = command_submission(&mut fixture, false);
    let (proven, id) = command_submission(&mut fixture, true);
    let evaluate = |store: &crate::common::memory::MemoryStore, submissions: Vec<evidence_client::inbox::ValidatedSubmission>| {
        let inbox = InboxRounds(Mutex::new([InboxRound {
            verified: submissions.into_iter().map(crate::provenance::verify_fixture_inbox).collect(),
            ..InboxRound::default()
        }].into()));
        ready(evaluate_sources(
            request.context(), &fixture.git, &forge, Some(store as &dyn evidence_client::ObjectStore), &request, Some(&inbox),
        )).unwrap()
    };
    let decided = |result: &evidence_client::VerificationResult| {
        result.outcomes.iter().find(|outcome| outcome.cell == check).map(|outcome| outcome.outcome).unwrap()
    };

    let result = evaluate(&crate::common::memory::MemoryStore::new(), vec![unproven]);
    assert_ne!(decided(&result), Outcome::Passed, "{result:?}");
    assert!(result.rejections.iter().any(|reason| reason.starts_with("execution-unproved")), "{:?}", result.rejections);

    let store = crate::common::memory::MemoryStore::new();
    let result = evaluate(&store, vec![proven.clone()]);
    assert_eq!(decided(&result), Outcome::Passed, "{:?}", result.rejections);
    let accepted = canonical(&evidence_client::qualification::accepted_json(&result));
    assert!(accepted.contains(&format!("inbox:{}@", proven.reference())) && accepted.contains(&id), "{accepted}");

    ready(persist_inbox(request.context(), &store, request.scope(), &crate::provenance::verify_fixture_inbox(proven))).unwrap();
    let keys = evidence_client::keys::Keys::new(request.context());
    let inputs = evidence_client::keys::InputDescriptor::Tree(fixture.manifest.source.tree.clone());
    let stored = ready(evidence_client::recording::read_record(&store, &keys, request.scope(), &check, &inputs)).unwrap().unwrap();
    assert_eq!(stored.generation(), evidence_client::contracts::PROOF_GENERATION);
    assert_eq!(stored.attempt_proof(&id), proven_manifest_proof(&fixture, &id));
    let result = evaluate(&store, Vec::new());
    assert_eq!(decided(&result), Outcome::Passed, "{:?}", result.rejections);
    assert!(canonical(&evidence_client::qualification::accepted_json(&result)).contains("r2:"));
}

/// A transport whose create reaches the remote or not, and then loses its
/// acknowledgment either way.
struct LostAcknowledgment {
    tip: Mutex<Option<ObjectId>>,
    reaches_remote: bool,
}

#[async_trait]
impl InboxTransport for LostAcknowledgment {
    async fn tip(&self, _: &str) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.tip.lock().unwrap().clone())
    }

    async fn create(&self, _: &str, commit: &ObjectId) -> Result<(), EvidenceError> {
        if self.reaches_remote {
            *self.tip.lock().unwrap() = Some(commit.clone());
        }
        Err(EvidenceError::Unavailable("push acknowledgment lost".to_owned()))
    }
}

#[test]
fn a_lost_push_acknowledgment_is_submitted_only_when_the_ref_holds_the_same_submission() {
    let fixture = proven_fixture();
    let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    let absent = LostAcknowledgment { tip: Mutex::new(None), reaches_remote: false };
    let error = ready(submit(&absent, &fixture.git, &submission)).unwrap_err();
    assert!(matches!(error, EvidenceError::Unavailable(ref reason) if reason == "push acknowledgment lost"), "{error}");

    let retry = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
    assert_eq!((retry.reference(), retry.commit()), (submission.reference(), submission.commit()));
    assert_eq!(retry.member("manifest.json"), submission.member("manifest.json"));
    let reached = LostAcknowledgment { tip: Mutex::new(None), reaches_remote: true };
    assert_eq!(ready(submit(&reached, &fixture.git, &retry)).unwrap(), *submission.commit());
}

#[test]
fn a_selection_only_submission_round_trips_and_a_result_manifest_is_unchanged() {
    let fixture = Fixture::selection_only();
    let (claim, selection) = crate::plan_publication::selection_for(&fixture.manifest.source);
    let staged = ready(prepare_selection(&fixture.git, &fixture.manifest.source, ENVIRONMENT, &claim, &selection)).unwrap();
    assert_eq!(staged.manifest(), &fixture.manifest);
    let read = ready(validate(&fixture.git, fixture.manifest.source.repository_id, staged.reference(), staged.commit())).unwrap();
    assert_eq!(read.selection_claim(), Some((&claim, selection.as_slice())));
    let bytes = read.member("manifest.json").unwrap();
    let wire: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!((wire["schema_version"].clone(), wire["cells"].clone(), wire["collections"].clone()), (json!(1), json!([]), json!([])));
    assert_eq!(InboxManifest::load(bytes).unwrap().to_canonical().unwrap().as_bytes(), bytes);

    // A result submission names no selection member, so its bytes and ID
    // are what they were before selections existed.
    let result = proven_fixture();
    let text = result.manifest.to_canonical().unwrap();
    assert!(serde_json::from_str::<Value>(&text).unwrap().get("selection").is_none(), "{text}");
    let submission = ready(prepare_members(&result.git, &result.manifest, result.members.clone())).unwrap();
    assert_eq!(submission.selection_claim(), None);
}

#[test]
fn selection_manifest_shapes_are_refused_at_their_pointer() {
    let fixture = Fixture::selection_only();
    let good: Value = serde_json::from_str(&fixture.manifest.to_canonical().unwrap()).unwrap();
    let load = |edit: &dyn Fn(&mut Value)| {
        let mut candidate = good.clone();
        edit(&mut candidate);
        InboxManifest::load(candidate.to_string().as_bytes()).map_err(|error| error.to_string())
    };
    assert!(load(&|_| {}).is_ok());
    assert!(load(&|value| { value["schema_version"] = json!(2); value["attempt_proofs"] = json!({}); }).is_ok(), "version 2 reads a selection");
    let cell = json!({"cell": {"package": "queue", "environment": ENVIRONMENT, "gate": "L1"}, "inputs": format!("tree-{}", fixture.manifest.source.tree.0)});
    let collection = good["attachments"][0].clone();
    let unlisted = json!({"sha256": "7a".repeat(32), "bytes": 10});
    let cases: [ManifestCase; 11] = [
        ("null selection", "/selection", Box::new(|value| value["selection"] = Value::Null)),
        ("selection of the wrong type", "/selection", Box::new(|value| value["selection"] = json!(5))),
        ("absent selection", "/cells", Box::new(|value| { value.as_object_mut().unwrap().remove("selection"); })),
        ("null claim", "/selection/claim", Box::new(|value| value["selection"]["claim"] = Value::Null)),
        ("absent selection member", "/selection/selection", Box::new(|value| { value["selection"].as_object_mut().unwrap().remove("selection"); })),
        ("unknown member", "/selection/extra", Box::new(|value| value["selection"]["extra"] = json!(1))),
        ("claim not attached", "/selection/claim", Box::new(move |value| value["selection"]["claim"] = unlisted.clone())),
        ("empty selection bytes", "/selection/selection/bytes", Box::new(|value| value["selection"]["selection"]["bytes"] = json!(0))),
        ("claim is the selection", "/selection/selection", Box::new(|value| value["selection"]["claim"] = value["selection"]["selection"].clone())),
        ("cells beside a selection", "/cells", Box::new(move |value| value["cells"] = json!([cell.clone()]))),
        ("collections beside a selection", "/collections", Box::new(move |value| value["collections"] = json!([collection.clone()]))),
    ];
    for (name, pointer, edit) in &cases {
        let error = load(edit.as_ref()).expect_err(name);
        assert!(error.contains(pointer), "{name}: {error}");
    }
}

#[test]
fn selection_payloads_that_do_not_match_their_submission_are_refused_before_transport() {
    use evidence_client::plan_contract::transport::SelectionClaim;
    let source = Fixture::new().manifest.source;
    let (claim, selection) = crate::plan_publication::selection_for(&source);
    let canonical_claim = |claim: &SelectionClaim| claim.to_canonical().unwrap().into_bytes();
    let renamed = |claim: &SelectionClaim, bytes: &[u8]| {
        let mut claim = claim.clone();
        let member = MemberRef::of(bytes);
        (claim.selection_sha256, claim.selection_bytes) = (member.sha256, member.bytes);
        claim
    };
    let plan_of = |edit: &dyn Fn(&mut Value)| {
        let mut plan: Value = serde_json::from_slice(&selection).unwrap();
        edit(&mut plan);
        plan
    };
    let canonical_plan = |plan: &Value| canonical(&lossless(plan)).into_bytes();
    let other = ObjectId("4d".repeat(20));
    let mut other_head = claim.clone();
    other_head.context.head = other.clone();
    let other_head_plan = canonical_plan(&plan_of(&|plan| plan["head"] = json!(other.0)));
    let other_head = renamed(&other_head, &other_head_plan);
    let mut other_tree = claim.clone();
    other_tree.context.tree = other.clone();
    let mut other_repository = claim.clone();
    other_repository.context.repository_id += 1;
    let variant = canonical_plan(&plan_of(&|plan| plan["preflight_reason"] = json!("another planner")));
    let pretty = serde_json::to_vec_pretty(&plan_of(&|_| {})).unwrap();
    let invalid = canonical_plan(&plan_of(&|plan| { plan.as_object_mut().unwrap().remove("cells"); }));
    let pretty_claim = serde_json::to_vec_pretty(&serde_json::from_slice::<Value>(&canonical_claim(&claim)).unwrap()).unwrap();
    for (name, claim_bytes, selection_bytes, expected) in [
        ("claim head is not the tested head", canonical_claim(&other_head), other_head_plan.clone(), "another repository, head, or tree"),
        ("claim tree is not the tested tree", canonical_claim(&other_tree), selection.clone(), "another repository, head, or tree"),
        ("claim repository is not the source's", canonical_claim(&other_repository), selection.clone(), "another repository, head, or tree"),
        ("claim names other selection bytes", canonical_claim(&renamed(&claim, &variant)), selection.clone(), "names other bytes"),
        ("non-canonical plan bytes", canonical_claim(&renamed(&claim, &pretty)), pretty.clone(), "canonical text"),
        ("invalid plan", canonical_claim(&renamed(&claim, &invalid)), invalid.clone(), "selection"),
        ("non-canonical claim bytes", pretty_claim.clone(), selection.clone(), "canonical bytes"),
        ("claim of the wrong kind", selection.clone(), variant.clone(), "kind"),
    ] {
        let fixture = Fixture::with_selection(source.clone(), claim_bytes, selection_bytes);
        let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap_err();
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{name}: {error}");
        assert!(error.to_string().contains(expected), "{name}: {error}");
    }
    // The producer helper refuses the same claim before writing anything.
    let fixture = Fixture::new();
    let error = ready(prepare_selection(&fixture.git, &source, ENVIRONMENT, &other_tree, &selection)).unwrap_err();
    assert!(error.to_string().contains("another repository, head, or tree"), "{error}");

    // An extra attachment no selection names is unused.
    let mut fixture = Fixture::selection_only();
    let extra = b"unreferenced".to_vec();
    fixture.manifest.attachments.push(MemberRef::of(&extra));
    fixture.manifest.attachments.sort();
    fixture.members.insert(format!("blobs/sha256/{}", MemberRef::of(&extra).sha256), extra);
    let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap_err();
    assert!(error.to_string().contains("no observation uses"), "{error}");
}

/// Maintenance-bearing hook submissions: a cell's staged case listing and
/// case results travel unchanged as public members, read by the strict
/// maintenance readers and bound to the observation and its attempt proof
/// (version 2) or its manifest cell (version 1).
mod maintenance {
    use super::*;
    use evidence_client::contracts::{AttemptProof, CompanionActivity, ExecutionMode, OriginalContext, Selection, SupplementalRef};
    use evidence_client::qualification::maintenance::{listing_path, results_path};
    use evidence_client::recording::public_staging::project_hook;
    use evidence_client::recording::staged::{companion_record_name, project_public_companions};

    const UBUNTU: &str = "ubuntu-latest";
    const CASES: [&str; 2] = ["one", "two"];

    fn sweep_record(environment: &str) -> Value {
        json!({
            "name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": environment, "counts": null,
            "counts_reason": "a maintenance suite reports one result per listed case",
            "maintenance": {"cases": CASES, "inputs": ["scripts/sweep.sh"]},
        })
    }

    /// A version-13 plan whose only cell is queue's companion-only L1 on
    /// `environment`, as the planner writes a sweep-only change.
    fn plan_on(environment: &str, head: &ObjectId) -> evidence_client::qualification::Plan {
        let mut environments = crate::execution::environments().as_array().unwrap().clone();
        environments.sort_by(|left, right| left["name"].as_str().cmp(&right["name"].as_str()));
        let plan = json!({
            "schema_version": 13, "head": head.0, "base": "a".repeat(40), "packages": [{"package": "queue"}],
            "cells": [{
                "package": "queue", "environment": environment, "gate": "L1", "reusable": true, "execution": "execute",
                "companions_only": true, "target_kinds": [], "companions": [sweep_record(environment)],
            }],
            "environments": environments.clone(), "reporting_environments": environments,
            "reporting_requirements": [{
                "package": "queue", "area": "queue", "environment": environment, "gate": "L1",
                "coverage": {
                    "mode": "native", "target_kinds": [], "features": "", "companions": ["sweep"], "gap": null,
                    "companions_only": true, "invocation": {"check_args": "-p queue", "runner_tools": []},
                },
            }],
            "fresh_output_guards": [], "rust_toolchain": crate::execution::TOOLCHAIN,
        });
        evidence_client::qualification::Plan::from_bytes(plan.to_string().as_bytes(), "plan").unwrap()
    }

    /// The staged case listing and results the companion runner writes for
    /// `cell`, whose suite record has `identity`.
    fn case_files(cell: &CellKey, identity: &str) -> (Vec<u8>, Vec<u8>) {
        let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
        let listing = json!({"cell": label, "suites": {"sweep": {"identity": identity, "recipe": "bash scripts/sweep-tests.sh", "cases": CASES}}});
        let results = json!({"sweep": {
            "cell": label, "identity": identity, "outcome": "success", "duration_s": 0.5,
            "counts": {"total": 2, "passed": 2, "failed": 0, "skipped": 0, "errored": 0},
            "cases": {"one": {"outcome": "pass", "duration_s": 0.25}, "two": {"outcome": "pass", "duration_s": 0.25}},
        }});
        (format!("{listing}\n").into_bytes(), serde_json::to_vec_pretty(&results).unwrap())
    }

    /// The bytes `project_hook` publishes for a companion-only cell whose
    /// runner staged `listing` and `results`.
    fn hook_projection(listing: &[u8], results: &[u8], head: &ObjectId) -> (Vec<u8>, Vec<u8>) {
        let temp = tempfile::tempdir().unwrap();
        let (private, public) = (temp.path().join("private"), temp.path().join("public"));
        for (member, bytes) in [(listing_path("queue", "L1"), listing), (results_path("queue", "L1"), results)] {
            std::fs::create_dir_all(private.join(&member).parent().unwrap()).unwrap();
            std::fs::write(private.join(&member), bytes).unwrap();
        }
        let receipt = lossless(&json!({"environment": UBUNTU, "head": head.0, "cells": [
            {"package": "queue", "gate": "L1", "completion": "complete", "report": results_path("queue", "L1")},
        ]}));
        let (_, listings) = project_hook(&receipt, &private, &public).unwrap();
        assert!(listings.selected.is_empty(), "a companion-only cell has no nextest listing");
        let read = |member: String| std::fs::read(public.join(member)).unwrap();
        (read(listing_path("queue", "L1")), read(results_path("queue", "L1")))
    }

    /// What a maintenance submission is built from; each refusal test
    /// changes one part and rebuilds every digest from it.
    struct Parts {
        listing: Vec<u8>,
        results: Vec<u8>,
        /// The Cargo half of a mixed cell: its projected JUnit report and
        /// selected listing.
        cargo: Option<(Vec<u8>, Vec<u8>)>,
        /// The case results path the observation cites.
        results_path: String,
        /// The observation cites its case results.
        cite_results: bool,
        /// The attempt proof (or, assembled as version 1, the manifest
        /// cell) cites the case listing.
        cite_listing: bool,
        /// The observation's `cell.report`, when not its case results.
        report: Option<String>,
        identity: String,
        /// A last edit to the recorded observation, before its ID.
        observe: fn(&mut Value),
    }

    fn submission_parts(fixture: &Fixture, mixed: bool) -> Parts {
        let head = fixture.manifest.source.head.clone();
        let plan = plan_on(UBUNTU, &head);
        let planned = plan.cell(&fixture.manifest.cells[0].cell).unwrap();
        let identity = match ready(evidence_client::qualification::maintenance_gate_identity(&fixture.git, &plan, planned, &head)).unwrap() {
            Some(evidence_client::git_inputs::InputIdentity::Proved(identity)) => identity,
            other => panic!("the fixture's maintenance identity: {other:?}"),
        };
        let (listing, results) = case_files(&fixture.manifest.cells[0].cell, &planned.companions[0].identity);
        let (listing, results) = hook_projection(&listing, &results, &head);
        let cargo = mixed.then(|| {
            let mut raw: Value = serde_json::from_slice(include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json")).unwrap();
            raw["environment"] = json!(UBUNTU);
            raw["target"] = json!("x86_64-unknown-linux-gnu");
            let binding = ProofCell {
                environment: UBUNTU.to_owned(), head: head.0.clone(), target: "x86_64-unknown-linux-gnu".to_owned(),
                producer_kind: "hook".to_owned(), run_id: None, attempt: None, ..proof_cell()
            };
            let listing = project_public_listing(&serde_json::to_vec(&raw).unwrap(), &binding).unwrap();
            let report = project_public_junit(include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"), &listing, "queue").unwrap();
            (report, listing)
        });
        Parts { listing, results, cargo, results_path: results_path("queue", "L1"), cite_results: true, cite_listing: true, report: None, identity, observe: |_| {} }
    }

    fn fixture() -> Fixture {
        Fixture::in_environment(UBUNTU)
    }

    /// `fixture` as a version-2 submission of `parts`: one hook observation
    /// of queue's L1 and its toolchain-free (companion-only) or Rust
    /// (mixed) attempt proof.
    fn assemble(fixture: &mut Fixture, parts: &Parts) {
        let member = |fixture: &mut Fixture, bytes: &[u8]| {
            let reference = MemberRef::of(bytes);
            fixture.members.insert(format!("blobs/sha256/{}", reference.sha256), bytes.to_vec());
            fixture.manifest.attachments.push(reference.clone());
            reference
        };
        fixture.manifest.attachments.clear();
        fixture.members.retain(|path, _| !path.starts_with("blobs/"));
        let mut reports = Vec::new();
        let (mut total, mut passed) = (0, 0);
        if let Some((report, listing)) = &parts.cargo {
            let reference = member(fixture, report);
            reports.push(json!({"bytes": reference.bytes, "path": "queue-L1.xml", "sha256": reference.sha256, "store": "host-dir"}));
            let listing = member(fixture, listing);
            fixture.manifest.cells[0].expected_listing = Some(listing);
            (total, passed) = (82, 82);
        } else {
            fixture.manifest.cells[0].expected_listing = None;
        }
        if parts.cite_results {
            let reference = member(fixture, &parts.results);
            reports.push(json!({"bytes": reference.bytes, "path": parts.results_path, "sha256": reference.sha256, "store": "host-dir"}));
            (total, passed) = (total + 2, passed + 2);
        }
        let listing = member(fixture, &parts.listing);
        let companion_name = companion_record_name("queue", "L1", UBUNTU);
        let companion = project_public_companions(br#"{"sweep":{"outcome":"success","duration_s":2}}"#).unwrap();
        let companion_ref = member(fixture, &companion);
        fixture.manifest.attachments.sort();
        fixture.manifest.attachments.dedup();

        let mut recorded = observation(&Observed { path: &parts.results_path, identity: &parts.identity, ..Observed::new("queue", "pass", b"") });
        recorded["producer"]["host"] = json!({"os": "Linux", "kernel": "public-inbox", "report_dir": "reports"});
        recorded["cell"]["counts"] = json!({"total": total, "passed": passed, "failed": 0, "skipped": 0, "errored": 0});
        recorded["reports"] = Value::Array(reports);
        if let Some(report) = &parts.report {
            recorded["cell"]["report"] = json!(report);
        }
        (parts.observe)(&mut recorded);
        let id = observation_identity(lossless(&recorded).as_object().unwrap());
        recorded["observation_id"] = id.clone().into();
        let collection = json!({
            "schema_version": 3, "environment": UBUNTU, "head": fixture.manifest.source.head.0,
            "tree": fixture.manifest.source.tree.0, "observations": [recorded],
        });
        let bytes = canonical(&lossless(&collection)).into_bytes();
        let collection_ref = MemberRef::of(&bytes);
        fixture.members.retain(|path, _| !path.starts_with("collections/"));
        fixture.members.insert(format!("collections/{}", collection_ref.sha256), bytes);
        fixture.manifest.collections = vec![collection_ref.clone()];

        let source = &fixture.manifest.source;
        let mut proof = crate::attempt_proofs::sample_proof();
        proof.binding.cell = fixture.manifest.cells[0].cell.clone();
        proof.binding.head = source.head.0.clone();
        proof.binding.tree = source.tree.0.clone();
        proof.binding.original = OriginalContext::Collection(collection_ref.sha256);
        let mut references = vec![SupplementalRef { name: companion_name.clone(), sha256: companion_ref.sha256, bytes: companion_ref.bytes }];
        if parts.cite_listing {
            references.push(SupplementalRef { name: listing_path("queue", "L1"), sha256: listing.sha256, bytes: listing.bytes });
        }
        let selected = match &fixture.manifest.cells[0].expected_listing {
            Some(selected) => {
                references.push(SupplementalRef { name: "expected-L1.json".to_owned(), sha256: selected.sha256.clone(), bytes: selected.bytes });
                "expected-L1.json".to_owned()
            }
            None => {
                let execution = &mut proof.execution;
                (execution.tools.rust, execution.tools.nextest, execution.platform.target, execution.build) = (None, None, None, None);
                listing_path("queue", "L1")
            }
        };
        let execution = &mut proof.execution;
        execution.mode = ExecutionMode::Native;
        execution.archive = None;
        (execution.platform.os, execution.platform.wsl2, execution.platform.architecture) = ("linux".to_owned(), false, "x86_64".to_owned());
        references.sort_by(|left, right| left.name.cmp(&right.name));
        proof.coverage.selection = Selection::Tests { filter: None, listing: selected };
        proof.coverage.backends = Vec::new();
        proof.coverage.companions = vec![CompanionActivity { name: "sweep".to_owned(), outcome: "pass".to_owned(), references: vec![companion_name] }];
        proof.coverage.references = references;
        fixture.manifest.attempt_proofs = Some(BTreeMap::from([(id, proof)]));
    }

    /// `fixture` as the version-1 submission a legacy hook run writes of
    /// `parts`: no attempt proof, so the manifest cell names the case
    /// listing (when `parts.cite_listing`), and only the members the
    /// observation and its cell bind remain.
    fn assemble_legacy(fixture: &mut Fixture, parts: &Parts) {
        assemble(fixture, parts);
        fixture.manifest.attempt_proofs = None;
        let listing = MemberRef::of(&parts.listing);
        let collection: Value = serde_json::from_slice(&fixture.members[&format!("collections/{}", fixture.manifest.collections[0].sha256)]).unwrap();
        let mut kept: BTreeSet<String> = collection["observations"][0]["reports"].as_array().unwrap().iter()
            .map(|report| report["sha256"].as_str().unwrap().to_owned()).collect();
        kept.extend(fixture.manifest.cells[0].expected_listing.iter().map(|member| member.sha256.clone()));
        if parts.cite_listing {
            kept.insert(listing.sha256.clone());
            fixture.manifest.cells[0].case_listing = Some(listing);
        }
        fixture.manifest.attachments.retain(|member| kept.contains(&member.sha256));
        fixture.members.retain(|path, _| path.strip_prefix("blobs/sha256/").is_none_or(|digest| kept.contains(digest)));
    }

    fn submit_legacy(fixture: &mut Fixture, parts: &Parts) -> Result<evidence_client::inbox::ValidatedSubmission, String> {
        assemble_legacy(fixture, parts);
        ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).map_err(|error| error.to_string())
    }

    /// The manifest cell's `case_listing` is read strictly: absent is the
    /// only optional form, and every other shape is refused at its pointer.
    #[test]
    fn a_legacy_case_listing_member_of_the_wrong_shape_is_refused_at_its_pointer() {
        let parts = submission_parts(&fixture(), false);
        let mut fixture = fixture();
        let submission = submit_legacy(&mut fixture, &parts).expect("control: a legacy companion-only submission");
        let read = ready(validate(&fixture.git, fixture.manifest.source.repository_id, submission.reference(), submission.commit())).unwrap();
        assert_eq!(read.manifest(), &fixture.manifest, "the case listing reads back through the inbox's own reader");
        let good: Value = serde_json::from_slice(read.member("manifest.json").unwrap()).unwrap();
        assert_eq!(good["schema_version"], 1);
        let load = |edit: &dyn Fn(&mut Value)| {
            let mut candidate = good.clone();
            edit(&mut candidate);
            InboxManifest::load(candidate.to_string().as_bytes()).map_err(|error| error.to_string())
        };
        assert!(load(&|_| {}).is_ok());
        assert!(load(&|value| { value["cells"][0].as_object_mut().unwrap().remove("case_listing"); }).is_ok(), "absent reads");
        let at = "/cells/0/case_listing";
        let cases: [ManifestCase; 8] = [
            ("null", at, Box::new(|value| value["cells"][0]["case_listing"] = Value::Null)),
            ("a string", at, Box::new(|value| value["cells"][0]["case_listing"] = json!("companions-expected.json"))),
            ("an array", at, Box::new(|value| value["cells"][0]["case_listing"] = json!([]))),
            ("a missing digest", "/cells/0/case_listing/sha256", Box::new(|value| {
                value["cells"][0]["case_listing"].as_object_mut().unwrap().remove("sha256");
            })),
            ("a string size", "/cells/0/case_listing/bytes", Box::new(|value| value["cells"][0]["case_listing"]["bytes"] = json!("12"))),
            ("an unknown field", "name", Box::new(|value| value["cells"][0]["case_listing"]["name"] = json!("companions-expected.json"))),
            ("a member that is not an attachment", at, Box::new(|value| {
                value["cells"][0]["case_listing"] = json!({"sha256": "b".repeat(64), "bytes": 12});
            })),
            ("a version-2 submission", at, Box::new(|value| {
                (value["schema_version"], value["attempt_proofs"]) = (json!(2), json!({}));
            })),
        ];
        for (name, pointer, edit) in &cases {
            let error = load(edit.as_ref()).expect_err(name);
            assert!(error.contains(pointer), "{name}: {error}");
        }
    }

    /// A manifest case listing binds exactly a legacy hook observation's own
    /// case results; every other use refuses the whole submission.
    #[test]
    fn a_legacy_case_listing_outside_its_binding_is_refused() {
        let good = || submission_parts(&fixture(), false);
        submit_legacy(&mut fixture(), &submission_parts(&fixture(), true)).expect("control: a legacy mixed submission");
        let cases: Vec<(&str, Parts, &str)> = vec![
            ("an absent case listing", Parts { cite_listing: false, ..good() }, "named by its manifest cell"),
            // A producer other than the hook must carry a proof, which binds
            // its own listing.
            ("a case listing of a proving producer", Parts { observe: |value| {
                value["producer"]["kind"] = json!("rig");
                value["proof"] = json!({"expected_listing_digest": "a".repeat(64), "completion_record_digest": "a".repeat(64)});
            }, ..good() }, "only a hook observation uses a manifest case listing"),
            ("the case results named as the case listing", Parts { listing: good().results, ..good() }, "companions-expected.json"),
        ];
        for (why, parts, expected) in cases {
            let error = submit_legacy(&mut fixture(), &parts).err().unwrap_or_else(|| panic!("{why}: admitted"));
            assert!(error.contains(expected), "{why}: {error}");
        }

        // The selected listing named again as the case listing.
        let mut mixed = fixture();
        assemble_legacy(&mut mixed, &submission_parts(&fixture(), true));
        mixed.manifest.cells[0].case_listing = mixed.manifest.cells[0].expected_listing.clone();
        let error = ready(prepare_members(&mixed.git, &mixed.manifest, mixed.members.clone())).unwrap_err().to_string();
        assert!(error.contains("must differ from the selected listing"), "{error}");

        // A plain Cargo cell naming a case listing.
        let mut plain = Fixture::new();
        plain.add_proof(
            include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml"),
            include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json"),
        );
        let listing = MemberRef::of(&good_listing());
        plain.members.insert(format!("blobs/sha256/{}", listing.sha256), good_listing());
        plain.manifest.attachments.push(listing.clone());
        plain.manifest.attachments.sort();
        plain.manifest.cells[0].case_listing = Some(listing);
        let error = ready(prepare_members(&plain.git, &plain.manifest, plain.members.clone())).unwrap_err().to_string();
        assert!(error.contains("cites its maintenance case results"), "{error}");
    }

    fn submit(parts: &Parts) -> Result<(Fixture, evidence_client::inbox::ValidatedSubmission), String> {
        let mut fixture = fixture();
        assemble(&mut fixture, parts);
        let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).map_err(|error| error.to_string())?;
        Ok((fixture, submission))
    }

    fn proof_mut(fixture: &mut Fixture) -> &mut AttemptProof {
        fixture.manifest.attempt_proofs.as_mut().unwrap().values_mut().next().unwrap()
    }

    #[test]
    fn a_companion_only_hook_submission_carries_its_case_files_and_reads_back() {
        let parts = submission_parts(&fixture(), false);
        let (fixture, submission) = submit(&parts).expect("a companion-only cell's case files are public members");
        let read = ready(validate(&fixture.git, fixture.manifest.source.repository_id, submission.reference(), submission.commit())).unwrap();
        assert_eq!(read.attachment(&MemberRef::of(&parts.results).sha256), Some(parts.results.as_slice()), "copied byte for byte");
        assert_eq!(read.attachment(&MemberRef::of(&parts.listing).sha256), Some(parts.listing.as_slice()));
    }

    #[test]
    fn a_mixed_hook_submission_carries_its_junit_report_and_its_case_files() {
        let parts = submission_parts(&fixture(), true);
        submit(&parts).expect("each report is read by its own reader");

        // The Cargo half is still judged as a Cargo report: without its
        // JUnit report the pass does not report its selected listing.
        let hook_shaped = Parts { cargo: parts.cargo.clone().map(|(_, listing)| (Vec::new(), listing)), ..submission_parts(&fixture(), true) };
        let mut fixture = fixture();
        assemble(&mut fixture, &hook_shaped);
        let collection = fixture.manifest.collections[0].sha256.clone();
        let mut document: Value = serde_json::from_slice(&fixture.members[&format!("collections/{collection}")]).unwrap();
        let observation = &mut document["observations"][0];
        observation["reports"].as_array_mut().unwrap().remove(0);
        observation["cell"]["counts"] = json!({"total": 84, "passed": 84, "failed": 0, "skipped": 0, "errored": 0});
        let body = lossless(observation).as_object().unwrap().clone();
        let id = observation_identity(&body);
        observation["observation_id"] = id.clone().into();
        let bytes = canonical(&lossless(&document)).into_bytes();
        let reference = MemberRef::of(&bytes);
        fixture.members.retain(|path, _| !path.starts_with("collections/"));
        fixture.members.insert(format!("collections/{}", reference.sha256), bytes);
        fixture.manifest.collections = vec![reference.clone()];
        let empty = MemberRef::of(b"");
        fixture.manifest.attachments.retain(|member| member != &empty);
        fixture.members.remove(&format!("blobs/sha256/{}", empty.sha256));
        let mut proof = fixture.manifest.attempt_proofs.take().unwrap().into_values().next().unwrap();
        proof.binding.original = OriginalContext::Collection(reference.sha256);
        fixture.manifest.attempt_proofs = Some(BTreeMap::from([(id, proof)]));
        let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap_err().to_string();
        assert!(error.contains("observation counts do not match") || error.contains("entire selected test listing"), "{error}");
    }

    /// Every way a maintenance member leaves its contract refuses the whole
    /// submission before any object is written.
    #[test]
    fn maintenance_members_outside_their_contract_are_refused() {
        let good = || submission_parts(&fixture(), false);
        let edit_results = |edit: &dyn Fn(&mut Value)| {
            let mut parts = good();
            let mut value: Value = serde_json::from_slice(&parts.results).unwrap();
            edit(&mut value);
            parts.results = serde_json::to_vec(&value).unwrap();
            parts
        };
        let with_results = |text: &str| Parts { results: text.as_bytes().to_vec(), ..good() };
        let duplicated = String::from_utf8(good().results).unwrap().replacen("\"sweep\": {", "\"sweep\": {\n    \"outcome\": \"success\",", 1);
        let trailing = format!("{}\n{{}}", String::from_utf8(good().results).unwrap());
        let cases: Vec<(&str, Parts, &str)> = vec![
            ("an extra field in a case result", edit_results(&|value| value["sweep"]["cases"]["one"]["host"] = json!("builder-7")), "is not a field of a case result"),
            ("an extra field in a suite result", edit_results(&|value| value["sweep"]["log"] = json!("/home/me/run.log")), "is not a field of a maintenance result"),
            ("a case the listing does not name", edit_results(&|value| value["sweep"]["cases"]["three"] = json!({"outcome": "pass", "duration_s": 0})), "is not a case the plan lists"),
            ("a suite the listing does not attach", edit_results(&|value| value["other"] = json!({"outcome": "failure", "reason": "/home/me"})), "is not a maintenance suite the case listing attaches"),
            ("a duplicate key", with_results(&duplicated), "is not strict JSON"),
            ("trailing content", with_results(&trailing), "is not strict JSON"),
            ("a JUnit report in place of the case results", with_results("<testsuites/>"), "is not strict JSON"),
            ("a mixed cell's missing case listing", Parts { cite_listing: false, ..submission_parts(&fixture(), true) }, "need the case listing"),
            ("a nextest listing in place of the case listing", Parts {
                listing: include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json").to_vec(), ..good()
            }, "must be an object with exactly cell and suites"),
            ("a case listing of another cell", Parts {
                listing: String::from_utf8(good().listing).unwrap().replace("queue/ubuntu-latest/L1", "queue/macos-latest/L1").into_bytes(), ..good()
            }, "/cell must be"),
            ("a private recipe", Parts {
                listing: String::from_utf8(good().listing).unwrap().replace("bash scripts/sweep-tests.sh", "bash $HOME/sweep-tests.sh").into_bytes(), ..good()
            }, "outside its public form"),
            ("another cell's case results", Parts { results_path: results_path("other", "L1"), ..good() }, "not its own cell's"),
        ];
        for (why, parts, expected) in cases {
            let error = submit(&parts).err().unwrap_or_else(|| panic!("{why}: admitted"));
            assert!(error.contains(expected), "{why}: {error}");
        }

        // Bytes changed after the manifest digested them.
        let mut fixture = fixture();
        assemble(&mut fixture, &good());
        let path = format!("blobs/sha256/{}", MemberRef::of(&good().results).sha256);
        fixture.members.get_mut(&path).unwrap()[0] ^= 1;
        let error = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap_err().to_string();
        assert!(error.contains("does not match its digest"), "{error}");
    }

    /// A case listing cited by the proof of a cell whose observation cites
    /// no case results is not a member its observation carries.
    #[test]
    fn a_case_file_on_a_cell_without_case_results_is_refused() {
        // A mixed cell whose observation names its JUnit report as its
        // report, yet also cites case results.
        let parts = Parts { report: Some("queue-L1.xml".to_owned()), ..submission_parts(&fixture(), true) };
        let error = submit(&parts).err().expect("refused");
        assert!(error.contains("not its own cell's"), "{error}");

        // A plain JUnit cell whose proof also cites a case listing.
        let mut plain = proven_fixture();
        let listing = MemberRef::of(&good_listing());
        plain.members.insert(format!("blobs/sha256/{}", listing.sha256), good_listing());
        plain.manifest.attachments.push(listing.clone());
        plain.manifest.attachments.sort();
        let proof = proof_mut(&mut plain);
        proof.coverage.references.push(SupplementalRef { name: listing_path("queue", "L1"), sha256: listing.sha256, bytes: listing.bytes });
        proof.coverage.references.sort_by(|left, right| left.name.cmp(&right.name));
        let error = ready(prepare_members(&plain.git, &plain.manifest, plain.members.clone())).unwrap_err().to_string();
        assert!(error.contains("not a member its observation carries"), "{error}");
    }

    fn good_listing() -> Vec<u8> {
        submission_parts(&fixture(), false).listing
    }

    /// The admitted companion-only submission qualifies through the shared
    /// verifier on its own environment, and nowhere else.
    #[test]
    fn an_admitted_companion_only_submission_qualifies_only_on_its_own_environment() {
        use evidence_client::qualification::{InboxRound, Outcome, evaluate_sources};
        let decide = |fixture: &Fixture, submission: evidence_client::inbox::ValidatedSubmission, environment: &str| {
            let head = fixture.manifest.source.head.clone();
            let legacy = decision_request(head.clone(), None);
            let request = evidence_client::VerificationRequest::every_cell(
                legacy.context().clone(), legacy.scope().clone(), head.clone(), plan_on(environment, &head),
            ).unwrap();
            let store = crate::common::memory::MemoryStore::new();
            let inbox = InboxRounds(Mutex::new([InboxRound {
                verified: vec![crate::provenance::verify_fixture_inbox(submission)], ..InboxRound::default()
            }].into()));
            ready(evaluate_sources(
                request.context(), &fixture.git, &SourceForge::at(Some(head)), Some(&store as &dyn evidence_client::ObjectStore),
                &request, Some(&inbox),
            )).unwrap()
        };
        let (fixture, submission) = submit(&submission_parts(&fixture(), false)).unwrap();
        let read = decide(&fixture, submission.clone(), UBUNTU);
        assert_eq!(outcome(&read), (Outcome::Passed, None), "{:?}", read.rejections);
        assert_eq!(read.accepted().count(), 1);
        let elsewhere = decide(&fixture, submission, "macos-latest");
        assert_eq!(elsewhere.accepted().count(), 0, "{:?}", elsewhere.rejections);

        // A proof of another platform is refused by the execution verifier.
        let mut fixture = Fixture::in_environment(UBUNTU);
        assemble(&mut fixture, &submission_parts(&Fixture::in_environment(UBUNTU), false));
        proof_mut(&mut fixture).execution.platform.os = "macos".to_owned();
        proof_mut(&mut fixture).execution.platform.architecture = "aarch64".to_owned();
        let submission = ready(prepare_members(&fixture.git, &fixture.manifest, fixture.members.clone())).unwrap();
        let refused = decide(&fixture, submission, UBUNTU);
        assert_eq!(refused.accepted().count(), 0);
        assert!(refused.rejections.iter().any(|reason| reason.contains("execution-platform")), "{:?}", refused.rejections);
    }

    // --- A hook run end to end ---------------------------------------------------

    /// The plan and capture generation a hook run writes: an active client's
    /// version-13 plan with attempt proofs, or the supported legacy
    /// version-12 plan with version-1 cell records.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Writes {
        Active,
        Legacy,
    }

    /// The planned shape of the hook's queue L1 cell.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Shape {
        /// An ordinary Cargo cell: a whole-tier nextest selection and no
        /// maintenance attachment.
        Cargo,
        CompanionOnly,
        /// A whole-tier nextest selection beside the maintenance attachment.
        Mixed,
        /// A narrowed reader (a changed test input) beside the attachment.
        NarrowedMixed,
    }

    impl Shape {
        fn cargo(self) -> bool {
            self != Shape::CompanionOnly
        }

        fn filter(self) -> Option<&'static str> {
            (self == Shape::NarrowedMixed).then_some("binary_id(queue::l1)")
        }
    }

    /// A version-13 plan whose only cell is queue's L1 on `environment`, of
    /// `shape`.
    fn hook_plan(environment: &str, head: &ObjectId, shape: Shape, writes: Writes) -> Value {
        let mut environments = crate::execution::environments().as_array().unwrap().clone();
        environments.sort_by(|left, right| left["name"].as_str().cmp(&right["name"].as_str()));
        let (mut cell, mut coverage) = (
            json!({
                "package": "queue", "environment": environment, "gate": "L1", "reusable": true, "execution": "execute",
                "companions": if shape == Shape::Cargo { json!([]) } else { json!([sweep_record(environment)]) },
            }),
            json!({
                "mode": "native", "features": "", "companions": if shape == Shape::Cargo { json!([]) } else { json!(["sweep"]) },
                "gap": null, "invocation": {"check_args": "-p queue", "runner_tools": []},
            }),
        );
        if shape.cargo() {
            (cell["target_kinds"], cell["profile"]) = (json!(["lib", "test"]), json!("ci"));
            (coverage["target_kinds"], coverage["profile"], coverage["mode"]) = (json!(["lib", "test"]), json!("ci"), json!("native-or-archive"));
            if let Some(filter) = shape.filter() {
                (cell["test_filter"], coverage["test_filter"]) = (json!(filter), json!(filter));
            }
        } else {
            (cell["target_kinds"], cell["companions_only"]) = (json!([]), json!(true));
            (coverage["target_kinds"], coverage["companions_only"]) = (json!([]), json!(true));
        }
        let mut plan = json!({
            "schema_version": 13, "head": head.0, "base": "a".repeat(40), "packages": [{"package": "queue"}],
            "cells": [cell], "environments": environments.clone(), "reporting_environments": environments,
            "reporting_requirements": [{"package": "queue", "area": "queue", "environment": environment, "gate": "L1", "coverage": coverage}],
            "fresh_output_guards": [], "rust_toolchain": crate::execution::TOOLCHAIN,
        });
        if writes == Writes::Legacy {
            let plan = plan.as_object_mut().unwrap();
            plan.insert("schema_version".into(), json!(12));
            for reporting in ["reporting_environments", "reporting_requirements", "fresh_output_guards"] {
                plan.remove(reporting);
            }
        }
        plan
    }

    /// The fixture's clean checkout of its source commit.
    struct Clean(ObjectId, ObjectId);

    impl evidence_client::recording::capture::CheckoutInspector for Clean {
        fn inspect(&self, _: &std::path::Path, _: &ObjectId) -> Result<evidence_client::recording::capture::CheckoutFacts, EvidenceError> {
            Ok(evidence_client::recording::capture::CheckoutFacts {
                head: Some(self.0.clone()), tree: Some(self.1.clone()), expected_tree: Some(self.1.clone()), linked: true,
                ..Default::default()
            })
        }
    }

    struct Linux;

    impl evidence_client::recording::capture::HostFacts for Linux {
        fn platform(&self) -> Result<evidence_client::recording::capture::HostPlatform, EvidenceError> {
            evidence_client::recording::capture::HostPlatform::new("linux", false, "x86_64")
        }
    }

    /// The shipped 82-test nextest report of queue's L1, with the successful
    /// `@setup-script:exec-preflight` suite every macOS run now writes
    /// (`.config/nextest.toml`) when `setup`, in nextest's own shape: the
    /// root's `tests` counts it, as `target/nextest/*/test-results.xml` do.
    fn queue_report(setup: bool) -> Vec<u8> {
        let report = std::str::from_utf8(include_bytes!("../../../tests/fixtures/hosted-cell/junit/L1/queue.xml")).unwrap();
        if !setup {
            return report.as_bytes().to_vec();
        }
        let root = "<testsuites name=\"nextest-run\" tests=\"82\"";
        assert!(report.contains(root), "the fixture's root counts 82 tests");
        let suite = r#"<testsuite name="queue" "#;
        let preflight = concat!(
            r#"<testsuite name="@setup-script:exec-preflight" tests="1" skipped="0" errors="0" failures="0">"#,
            "\n        <properties>\n",
            r#"            <property name="command" value="sh"/>"#,
            "\n        </properties>\n",
            r#"        <testcase name="exec-preflight" classname="@setup-script:exec-preflight" timestamp="2026-11-27T06:45:26.780-08:00" time="0.150">"#,
            "\n            <system-out>(stdout not captured)</system-out>\n            <system-err>(stderr not captured)</system-err>\n",
            "        </testcase>\n    </testsuite>\n    ",
        );
        report.replacen(root, "<testsuites name=\"nextest-run\" tests=\"83\"", 1)
            .replacen(suite, &format!("{preflight}{suite}"), 1)
            .into_bytes()
    }

    /// One `ci-push` run of queue's L1 on ubuntu, through every producer
    /// step the hook takes: `record_cells` over the staged reports,
    /// `project_hook`, the receipt adapter, and the capture's `finish`, whose
    /// pending bundle the inbox then prepares and validates. With `setup`,
    /// the nextest report carries a setup suite.
    fn hook_submission(shape: Shape, writes: Writes, setup: bool) -> (Fixture, evidence_client::inbox::ValidatedSubmission, Value) {
        use evidence_client::contracts::{AdapterOptions, Isolation, Tools, adapt_receipt_with};
        use evidence_client::inbox::prepare_with_listings;
        use evidence_client::keys::branch_digest;
        use evidence_client::pending::PendingStore;
        use evidence_client::qualification::{Plan, ProofFile};
        use evidence_client::recording::capture::{self, ActualBuild, AttemptOutcome, BeginRequest, FinishRequest, ProofWrites};
        use evidence_client::recording::public_staging::{PublicReports, listing_path as staged_listing, load_listings, save_listings};
        use evidence_client::recording::staged::{ReceiptContext, ReceiptHost, record_cells};
        use evidence_client::recording::NativeFiles;

        let fixture = fixture();
        let (head, tree) = (fixture.manifest.source.head.clone(), fixture.manifest.source.tree.clone());
        let plan_value = hook_plan(UBUNTU, &head, shape, writes);
        let plan_bytes = serde_json::to_vec(&plan_value).unwrap();
        let plan = Plan::from_bytes(&plan_bytes, "plan").unwrap();
        let cell = fixture.manifest.cells[0].cell.clone();
        let temp = tempfile::tempdir().unwrap();
        let write = |path: std::path::PathBuf, bytes: &[u8]| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        // The reports the gates staged, already retained where the receipt
        // names them.
        let private = temp.path().join("reports");
        let listing = (shape != Shape::Cargo).then(|| {
            let (listing, results) = case_files(&cell, &plan.cell(&cell).unwrap().companions[0].identity);
            write(private.join(listing_path("queue", "L1")), &listing);
            write(private.join(results_path("queue", "L1")), &results);
            listing
        });
        if shape.cargo() {
            let mut selected: Value = serde_json::from_slice(include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json")).unwrap();
            (selected["environment"], selected["target"]) = (json!(UBUNTU), json!("x86_64-unknown-linux-gnu"));
            write(staged_listing(&private, &cell).unwrap(), &serde_json::to_vec(&selected).unwrap());
            write(private.join("L1/queue.xml"), &queue_report(setup));
            let record = json!({"tier": "L1", "package": "queue", "xml": "L1/queue.xml", "exit_code": 0, "environment": UBUNTU, "duration_s": 2});
            // The archive-path guard stages a package no plan holds.
            let guard = json!({"tier": "L1", "package": "archive-portability", "xml": "L1/archive-portability.xml", "exit_code": 0, "environment": UBUNTU, "duration_s": 1});
            write(private.join("manifest.jsonl"), format!("{record}\n{guard}\n").as_bytes());
        }

        let value = lossless(&plan_value);
        let base = ObjectId("a".repeat(40));
        let context = ReceiptContext {
            plan_value: &value, plan: &plan, environment: UBUNTU, base: &base, head: &head, tree: &tree, completion: "complete",
        };
        let host = ReceiptHost { os: "Linux".to_owned(), kernel: "Linux 6.8".to_owned(), report_dir: private.display().to_string() };
        let receipt = ready(record_cells(&fixture.git, &context, &host, &private, None)).unwrap();
        let receipt_value: Value = serde_json::from_str(&canonical(&receipt)).unwrap();

        let public = temp.path().join("public");
        let (projected, listings) = evidence_client::recording::public_staging::project_hook(&receipt, &private, &public).unwrap();
        for (listed, bytes) in &listings.selected {
            write(public.join(ProofFile::ExpectedListing.name(&listed.package, &listed.gate)), bytes);
        }
        let adapted = adapt_receipt_with(&projected, &PublicReports(public.clone()), &AdapterOptions::default()).unwrap();

        let checkout = Clean(head.clone(), tree.clone());
        let begin = BeginRequest {
            plan: plan_bytes, native_environment: None, cells: vec![cell.clone()], mode: evidence_client::contracts::ExecutionMode::Native,
            checkout: temp.path().join("checkout"), isolation: Isolation::DisposableCheckout, predecessors: Vec::new(),
            // As the hook does: each cell's planned filter, from the plan
            // the gates ran.
            filters: plan.cell(&cell).unwrap().test_filter.clone().map(|filter| (cell.clone(), filter.expression)).into_iter().collect(),
            features: None, outputs: vec!["target".into()], staging: temp.path().join("staging"),
        };
        std::fs::create_dir_all(&begin.checkout).unwrap();
        let session = capture::begin(&begin, &checkout, &Linux).unwrap();
        let companions = if shape == Shape::Cargo {
            Vec::new()
        } else {
            let (companions, (name, record)) =
                capture::local_companions(&session, &cell, br#"{"sweep":{"outcome":"success","duration_s":2}}"#).unwrap();
            write(public.join(name), &record);
            companions
        };
        let request = FinishRequest {
            staging: session.staging().to_path_buf(), session: session.id().to_owned(), context: RepositoryContext::rusty_biscuit(),
            scope: evidence_client::Scope::Branch { digest: branch_digest(fixture.manifest.source.repository_id, "unpushed") },
            reference: "refs/heads/unpushed".to_owned(), collection: Some(adapted.canonical.into_bytes()), commands: Vec::new(),
            run_root: public, outcome: AttemptOutcome::Completed,
            tools: Tools { rust: Some(crate::execution::TOOLCHAIN.to_owned()), nextest: Some("0.9.100".to_owned()), others: Vec::new() },
            build: ActualBuild {
                target: "x86_64-unknown-linux-gnu".into(), profile: "test".into(), flags: Vec::new(),
                config_sha256: capture::cargo_config_identity(&evidence_client::canonical::Json::Array(Vec::new())).unwrap(),
                linker: "cc".into(),
            },
            archive: None, companions, retried: Vec::new(),
            writes: match writes { Writes::Active => ProofWrites::AttemptProof, Writes::Legacy => ProofWrites::Legacy },
        };
        let pending = PendingStore::open(&temp.path().join("evidence"), &RepositoryContext::rusty_biscuit()).unwrap();
        let finished = ready(capture::finish(&request, &checkout, &fixture.git, &NativeFiles, &pending)).unwrap();
        assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);
        assert_eq!(finished.outside_plan.iter().map(|cell| cell.package.as_str()).collect::<Vec<_>>(), if shape.cargo() { vec!["archive-portability"] } else { Vec::new() });
        save_listings(finished.bundle.path(), &listings).unwrap();
        // `inbox submit` prepares from what the bundle kept, not from memory.
        let kept = load_listings(&finished.bundle).unwrap();
        assert_eq!(kept, listings);
        assert_eq!(kept.cases.keys().collect::<Vec<_>>(), listing.iter().map(|_| &cell).collect::<Vec<_>>(), "the bundle keeps the case listing");
        let submission = ready(prepare_with_listings(&fixture.git, &finished.bundle, &kept)).expect("the inbox admits the hook's bundle");
        let bound = &submission.manifest().cells[0];
        match writes {
            Writes::Active => {
                assert!(submission.manifest().attempt_proofs.is_some() && bound.case_listing.is_none(), "the attempt proof cites the case listing");
            }
            Writes::Legacy => {
                assert!(submission.manifest().attempt_proofs.is_none(), "a legacy submission is version 1");
                assert_eq!(bound.case_listing, listing.as_deref().map(MemberRef::of), "its manifest cell names the case listing");
            }
        }
        (fixture, submission, receipt_value)
    }

    /// `evaluate_sources` over the open inbox holding `submission`, for the
    /// plan's queue L1 cell on `environment`.
    fn evaluate_hook(
        fixture: &Fixture, submission: evidence_client::inbox::ValidatedSubmission, environment: &str, shape: Shape, writes: Writes,
    )
        -> evidence_client::VerificationResult
    {
        use evidence_client::qualification::{InboxRound, Plan, evaluate_sources};
        let head = fixture.manifest.source.head.clone();
        let legacy = decision_request(head.clone(), None);
        let plan = Plan::from_bytes(&serde_json::to_vec(&hook_plan(environment, &head, shape, writes)).unwrap(), "plan").unwrap();
        let request = evidence_client::VerificationRequest::every_cell(legacy.context().clone(), legacy.scope().clone(), head.clone(), plan).unwrap();
        let store = crate::common::memory::MemoryStore::new();
        let inbox = InboxRounds(Mutex::new([InboxRound {
            verified: vec![crate::provenance::verify_fixture_inbox(submission)], ..InboxRound::default()
        }].into()));
        ready(evaluate_sources(
            request.context(), &fixture.git, &SourceForge::at(Some(head)), Some(&store as &dyn evidence_client::ObjectStore),
            &request, Some(&inbox),
        )).unwrap()
    }

    /// Protected ingestion of `submission` into a durable store, whose
    /// record then qualifies the plan's queue L1 cell on its own environment
    /// with no open inbox.
    fn ingested_qualifies(fixture: &Fixture, submission: evidence_client::inbox::ValidatedSubmission, shape: Shape, writes: Writes) {
        use evidence_client::qualification::{Outcome, Plan, evaluate_sources, persist_inbox};
        let head = fixture.manifest.source.head.clone();
        let legacy = decision_request(head.clone(), None);
        let store = crate::common::memory::MemoryStore::new();
        ready(persist_inbox(legacy.context(), &store, legacy.scope(), &crate::provenance::verify_fixture_inbox(submission)))
            .expect("ingestion stores every bound member");
        for (environment, accepted) in [(UBUNTU, 1), ("macos-latest", 0)] {
            let plan = Plan::from_bytes(&serde_json::to_vec(&hook_plan(environment, &head, shape, writes)).unwrap(), "plan").unwrap();
            let request = evidence_client::VerificationRequest::every_cell(legacy.context().clone(), legacy.scope().clone(), head.clone(), plan).unwrap();
            let result = ready(evaluate_sources(
                request.context(), &fixture.git, &SourceForge::at(Some(head.clone())), Some(&store as &dyn evidence_client::ObjectStore),
                &request, None,
            )).unwrap();
            assert_eq!(result.accepted().count(), accepted, "{environment}: {:?}", result.rejections);
            if accepted == 1 {
                assert_eq!(outcome(&result), (Outcome::Passed, None));
            }
        }
    }

    /// What the hook records for a companion-only cell under `writes` is
    /// admitted by the inbox and qualifies on its own environment only.
    fn companion_only_cell_qualifies_on_its_environment(writes: Writes) {
        use evidence_client::qualification::Outcome;
        let (fixture, submission, receipt) = hook_submission(Shape::CompanionOnly, writes, false);
        assert_eq!(receipt["cells"][0]["report"], results_path("queue", "L1"));
        assert!(receipt["cells"][0].get("cargo_reports").is_none());
        let read = ready(validate(&fixture.git, fixture.manifest.source.repository_id, submission.reference(), submission.commit())).unwrap();
        assert!(read.manifest().cells.iter().all(|cell| cell.cell.package == "queue" && cell.cell.environment == UBUNTU), "{:?}", read.manifest().cells);
        let qualified = evaluate_hook(&fixture, submission.clone(), UBUNTU, Shape::CompanionOnly, writes);
        assert_eq!(outcome(&qualified), (Outcome::Passed, None), "{:?}", qualified.rejections);
        assert_eq!(qualified.accepted().count(), 1);
        let elsewhere = evaluate_hook(&fixture, submission.clone(), "macos-latest", Shape::CompanionOnly, writes);
        assert_eq!(elsewhere.accepted().count(), 0, "{:?}", elsewhere.rejections);
        ingested_qualifies(&fixture, submission, Shape::CompanionOnly, writes);
    }

    /// A hook run whose only work was a lint: the bundle holds an empty
    /// collection and one command, the inbox admits it as retry reads it back
    /// from disk, and ingestion stores a record that satisfies the lint.
    #[test]
    fn a_bundle_of_a_lint_alone_is_submitted_ingested_and_qualifies() {
        use evidence_client::contracts::{ExecutionMode, Isolation, Tools};
        use evidence_client::inbox::prepare_with_listings;
        use evidence_client::keys::branch_digest;
        use evidence_client::pending::PendingStore;
        use evidence_client::qualification::{Plan, evaluate_sources, persist_inbox};
        use evidence_client::recording::NativeFiles;
        use evidence_client::recording::capture::{self, ActualBuild, AttemptOutcome, BeginRequest, FinishRequest, ProofWrites};
        use evidence_client::recording::public_staging::{PublicListings, load_listings};

        let fixture = fixture();
        let (head, tree) = (fixture.manifest.source.head.clone(), fixture.manifest.source.tree.clone());
        let context = RepositoryContext::rusty_biscuit();
        let cell = CellKey { gate: "lint".to_owned(), ..fixture.manifest.cells[0].cell.clone() };
        let mut plan = hook_plan(UBUNTU, &head, Shape::Cargo, Writes::Active);
        for pointer in ["/cells/0", "/reporting_requirements/0"] {
            plan.pointer_mut(pointer).unwrap()["gate"] = json!("lint");
        }
        plan["cells"][0].as_object_mut().unwrap().remove("profile");
        let coverage = &mut plan["reporting_requirements"][0]["coverage"];
        coverage["mode"] = json!("native");
        coverage.as_object_mut().unwrap().remove("profile");
        let plan_bytes = serde_json::to_vec(&plan).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let checkout = Clean(head.clone(), tree);
        let begin = BeginRequest {
            plan: plan_bytes.clone(), native_environment: None, cells: vec![cell.clone()], mode: ExecutionMode::Native,
            checkout: temp.path().join("checkout"), isolation: Isolation::DisposableCheckout, predecessors: Vec::new(),
            filters: BTreeMap::new(), features: None, outputs: vec!["target".into()], staging: temp.path().join("staging"),
        };
        std::fs::create_dir_all(&begin.checkout).unwrap();
        let session = capture::begin(&begin, &checkout, &Linux).unwrap();
        let status = json!({"package": "queue", "job": "lint", "environment": UBUNTU, "result": "success"}).to_string();
        let completion = json!({
            "schema_version": 1, "package": "queue", "environment": UBUNTU, "gate": "lint", "complete": true,
            "head": head.0, "run": session.id(), "attempt": 1, "reports": [],
        }).to_string();
        let build = ActualBuild {
            target: "x86_64-unknown-linux-gnu".into(), profile: "dev".into(), flags: vec!["-D".into(), "warnings".into()],
            config_sha256: capture::cargo_config_identity(&evidence_client::canonical::Json::Array(Vec::new())).unwrap(),
            linker: "cc".into(),
        };
        let local = ready(capture::local_command(
            &session, &context, &fixture.git, &cell, status.as_bytes(), Some(completion.as_bytes()),
            crate::execution::planned_argv(&cell), Some(build.clone()),
        )).unwrap();
        let run_root = temp.path().join("public");
        for (name, bytes) in &local.members {
            let path = run_root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let request = FinishRequest {
            staging: session.staging().to_path_buf(), session: session.id().to_owned(), context: context.clone(),
            scope: evidence_client::Scope::Branch { digest: branch_digest(fixture.manifest.source.repository_id, "unpushed") },
            reference: "refs/heads/unpushed".to_owned(), collection: None, commands: vec![local.capture], run_root,
            outcome: AttemptOutcome::Completed,
            // The host has no nextest.
            tools: Tools { rust: Some(crate::execution::TOOLCHAIN.to_owned()), nextest: None, others: Vec::new() },
            build, archive: None, companions: Vec::new(), retried: Vec::new(), writes: ProofWrites::AttemptProof,
        };
        let pending = PendingStore::open(&temp.path().join("evidence"), &context).unwrap();
        let finish = || ready(capture::finish(&request, &checkout, &fixture.git, &NativeFiles, &pending)).unwrap();
        let finished = finish();
        assert!(finished.reusable, "{:?}", finished.unproved);
        assert_eq!(finish().bundle.id(), finished.bundle.id(), "a session may be finished again");

        let [bundle] = pending.bundles().unwrap().try_into().expect("one bundle, as `inbox submit` finds it");
        let listings = load_listings(&bundle).unwrap();
        assert_eq!(listings, PublicListings::default());
        let submission = ready(prepare_with_listings(&fixture.git, &bundle, &listings)).expect("the inbox admits a lint alone");
        assert!(submission.manifest().cells.iter().all(|bound| bound.cell == cell), "{:?}", submission.manifest().cells);

        let legacy = decision_request(head.clone(), None);
        let store = crate::common::memory::MemoryStore::new();
        ready(persist_inbox(legacy.context(), &store, legacy.scope(), &crate::provenance::verify_fixture_inbox(submission)))
            .expect("ingestion stores the command");
        let request = evidence_client::VerificationRequest::every_cell(
            legacy.context().clone(), legacy.scope().clone(), head.clone(), Plan::from_bytes(&plan_bytes, "plan").unwrap(),
        ).unwrap();
        let result = ready(evaluate_sources(
            request.context(), &fixture.git, &SourceForge::at(Some(head)), Some(&store as &dyn evidence_client::ObjectStore), &request, None,
        )).unwrap();
        let accepted: Vec<_> = result.accepted().map(|decision| decision.cell.clone()).collect();
        assert_eq!(accepted, [cell], "{result:#?}");
    }

    /// The submission's only observation.
    fn hook_observation(submission: &evidence_client::inbox::ValidatedSubmission) -> Value {
        let manifest = submission.manifest();
        let collection: Value = serde_json::from_slice(submission.collection(&manifest.collections[0].sha256).unwrap()).unwrap();
        collection["observations"][0].clone()
    }

    /// The counts a passing observation of `total` tests and cases records.
    fn passing_counts(total: u64) -> Value {
        json!({"total": total, "passed": total, "failed": 0, "skipped": 0, "errored": 0})
    }

    /// An ordinary Cargo cell's hook run under `writes`: with `setup`, its
    /// private receipt counts the setup suite as nextest reported it, while
    /// its public observation counts exactly the 82 tests its public report
    /// carries, so the inbox admits the pass and it qualifies on its own
    /// environment only.
    fn cargo_cell_counts_its_public_report_and_qualifies(writes: Writes, setup: bool) {
        use evidence_client::qualification::Outcome;
        let (fixture, submission, receipt) = hook_submission(Shape::Cargo, writes, setup);
        let cell = &receipt["cells"][0];
        assert_eq!(cell["report"], "L1/queue.xml");
        assert_eq!(cell["counts"], passing_counts(82 + u64::from(setup)), "the private receipt counts the original report");
        let observation = hook_observation(&submission);
        assert_eq!(observation["cell"]["counts"], passing_counts(82), "the public cell counts its public report");
        let cited: Vec<&str> = observation["reports"].as_array().unwrap().iter().map(|report| report["path"].as_str().unwrap()).collect();
        assert_eq!(cited, ["L1/queue.xml"]);
        let qualified = evaluate_hook(&fixture, submission.clone(), UBUNTU, Shape::Cargo, writes);
        assert_eq!(outcome(&qualified), (Outcome::Passed, None), "{:?}", qualified.rejections);
        assert_eq!(qualified.accepted().count(), 1);
        let elsewhere = evaluate_hook(&fixture, submission.clone(), "macos-latest", Shape::Cargo, writes);
        assert_eq!(elsewhere.accepted().count(), 0, "{:?}", elsewhere.rejections);
        ingested_qualifies(&fixture, submission, Shape::Cargo, writes);
    }

    /// A mixed cell's receipt names its nextest report beside its case
    /// results; under `writes` its observation cites both, as a hosted one
    /// does, so the inbox admits its pass and it qualifies on its own
    /// environment only. A narrowed one carries its planned filter. With
    /// `setup`, the private receipt counts the setup suite and the public
    /// observation counts the 82 public tests and 2 cases once each.
    fn mixed_cell_cites_both_reports_and_qualifies_on_its_environment(shape: Shape, writes: Writes, setup: bool) {
        use evidence_client::qualification::Outcome;
        let (fixture, submission, receipt) = hook_submission(shape, writes, setup);
        let cell = &receipt["cells"][0];
        assert_eq!(cell["report"], results_path("queue", "L1"));
        assert_eq!(cell["cargo_reports"], json!(["L1/queue.xml"]));
        assert_eq!(cell["counts"]["total"], 84 + u64::from(setup), "82 nextest tests, 2 cases, and any setup suite");
        let observation = &hook_observation(&submission);
        assert_eq!(observation["cell"]["counts"], passing_counts(84), "82 public tests and 2 cases");
        let cited: Vec<&str> = observation["reports"].as_array().unwrap().iter().map(|report| report["path"].as_str().unwrap()).collect();
        assert_eq!(cited, ["L1/queue.xml", results_path("queue", "L1").as_str()]);
        assert!(observation["cell"].get("cargo_reports").is_none(), "the observation's cell is a hosted cell's shape");
        assert_eq!(observation["cell"].get("test_filter").and_then(Value::as_str), shape.filter());
        let qualified = evaluate_hook(&fixture, submission.clone(), UBUNTU, shape, writes);
        assert_eq!(outcome(&qualified), (Outcome::Passed, None), "{:?}", qualified.rejections);
        assert_eq!(qualified.accepted().count(), 1);
        let elsewhere = evaluate_hook(&fixture, submission.clone(), "macos-latest", shape, writes);
        assert_eq!(elsewhere.accepted().count(), 0, "{:?}", elsewhere.rejections);
        ingested_qualifies(&fixture, submission, shape, writes);
    }

    #[test]
    fn a_hook_recorded_companion_only_cell_is_admitted_and_qualifies_on_its_environment() {
        companion_only_cell_qualifies_on_its_environment(Writes::Active);
    }

    #[test]
    fn a_hook_recorded_mixed_cell_cites_both_reports_and_qualifies_on_its_environment() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::Mixed, Writes::Active, false);
    }

    /// A narrowed reader beside the attachment: the hook binds the cell's
    /// planned filter, so its proof states that selection and qualifies.
    #[test]
    fn a_hook_recorded_narrowed_mixed_cell_carries_its_filter_and_qualifies_on_its_environment() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::NarrowedMixed, Writes::Active, false);
    }

    /// A version-12 plan's hook run writes version-1 records with no attempt
    /// proof, so its manifest cell names the case listing itself.
    #[test]
    fn a_legacy_hook_recorded_companion_only_cell_is_admitted_and_qualifies_on_its_environment() {
        companion_only_cell_qualifies_on_its_environment(Writes::Legacy);
    }

    #[test]
    fn a_legacy_hook_recorded_mixed_cell_cites_both_reports_and_qualifies_on_its_environment() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::Mixed, Writes::Legacy, false);
    }

    #[test]
    fn a_legacy_hook_recorded_narrowed_mixed_cell_carries_its_filter_and_qualifies_on_its_environment() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::NarrowedMixed, Writes::Legacy, false);
    }

    // --- A setup-bearing nextest report ------------------------------------------
    //
    // Every macOS run's report carries a successful setup suite, which the
    // public projection drops; each public cell counts what it publishes.
    // `hook_submission` asserts the legacy runs write version-1 records with
    // no attempt proof.

    #[test]
    fn a_hook_recorded_cargo_cell_is_admitted_and_qualifies_on_its_environment() {
        cargo_cell_counts_its_public_report_and_qualifies(Writes::Active, false);
    }

    #[test]
    fn a_hook_recorded_cargo_cell_with_a_setup_suite_counts_its_public_report() {
        cargo_cell_counts_its_public_report_and_qualifies(Writes::Active, true);
    }

    #[test]
    fn a_legacy_hook_recorded_cargo_cell_with_a_setup_suite_counts_its_public_report() {
        cargo_cell_counts_its_public_report_and_qualifies(Writes::Legacy, true);
    }

    #[test]
    fn a_hook_recorded_mixed_cell_with_a_setup_suite_counts_its_public_reports() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::Mixed, Writes::Active, true);
    }

    #[test]
    fn a_hook_recorded_narrowed_mixed_cell_with_a_setup_suite_counts_its_public_reports() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::NarrowedMixed, Writes::Active, true);
    }

    #[test]
    fn a_legacy_hook_recorded_mixed_cell_with_a_setup_suite_counts_its_public_reports() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::Mixed, Writes::Legacy, true);
    }

    #[test]
    fn a_legacy_hook_recorded_narrowed_mixed_cell_with_a_setup_suite_counts_its_public_reports() {
        mixed_cell_cites_both_reports_and_qualifies_on_its_environment(Shape::NarrowedMixed, Writes::Legacy, true);
    }

    /// `project_hook` over queue's L1 staged with `report` as its nextest
    /// report and a receipt cell `cell`; a cell whose `report` is its case
    /// results also has them and its case listing staged. Returns the
    /// projected receipt cell and the published report.
    fn project_queue(report: &[u8], cell: Value) -> Result<(Value, Vec<u8>), EvidenceError> {
        use evidence_client::recording::public_staging::listing_path as staged_listing;
        let temp = tempfile::tempdir().unwrap();
        let (private, public) = (temp.path().join("private"), temp.path().join("public"));
        let write = |path: std::path::PathBuf, bytes: &[u8]| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        let key = CellKey { package: "queue".to_owned(), environment: UBUNTU.to_owned(), gate: "L1".to_owned() };
        let (listing, results) = case_files(&key, &"b".repeat(64));
        write(private.join(listing_path("queue", "L1")), &listing);
        write(private.join(results_path("queue", "L1")), &results);
        let mut selected: Value = serde_json::from_slice(include_bytes!("../../../tests/fixtures/hosted-cell/junit/expected-L1.json")).unwrap();
        (selected["environment"], selected["target"]) = (json!(UBUNTU), json!("x86_64-unknown-linux-gnu"));
        write(staged_listing(&private, &key).unwrap(), &serde_json::to_vec(&selected).unwrap());
        write(private.join("L1/queue.xml"), report);
        let receipt = lossless(&json!({"environment": UBUNTU, "head": "c".repeat(40), "cells": [cell]}));
        let (projected, _) = project_hook(&receipt, &private, &public)?;
        let projected: Value = serde_json::from_str(&canonical(&projected)).unwrap();
        Ok((projected["cells"][0].clone(), std::fs::read(public.join("L1/queue.xml")).unwrap()))
    }

    /// A complete mixed receipt cell of queue's L1 naming `cargo_reports`
    /// (absent when `None`), counted from the private report.
    fn mixed_cell(cargo_reports: Option<Value>) -> Value {
        let mut cell = json!({
            "package": "queue", "gate": "L1", "completion": "complete", "outcome": "pass",
            "report": results_path("queue", "L1"), "counts": passing_counts(85),
        });
        if let Some(reports) = cargo_reports {
            cell["cargo_reports"] = reports;
        }
        cell
    }

    /// The public cell's counts and failing names are the inbox's tally of
    /// its public reports, never the private receipt's.
    fn assert_counts_its_public_reports(cell: &Value, report: &[u8], cases: u64) {
        let measured = junit_counts(report).expect("a public report");
        let total = u64::try_from(measured.total).unwrap() + cases;
        assert_eq!(cell["counts"]["total"], total, "{cell}");
        assert_eq!(cell["counts"]["failed"], u64::try_from(measured.failed).unwrap(), "{cell}");
        let failing: Vec<&str> = cell.get("failed_tests").and_then(Value::as_array).map_or_else(Vec::new, |names| {
            names.iter().map(|name| name.as_str().unwrap()).collect()
        });
        assert_eq!(failing, measured.failing, "{cell}");
    }

    #[test]
    fn a_hook_projection_recounts_a_mixed_cell_from_its_public_reports() {
        let (cell, report) = project_queue(&queue_report(true), mixed_cell(Some(json!(["L1/queue.xml"])))).unwrap();
        assert_eq!(cell["counts"], passing_counts(84), "82 public tests and 2 cases, each once");
        assert_counts_its_public_reports(&cell, &report, 2);
        assert!(!String::from_utf8(report).unwrap().contains("@setup-script"), "setup output stays private");
    }

    /// `cargo_reports` is load-bearing: absent is a companion-only cell, but a
    /// present field that is not a list of report paths is refused where it
    /// is, never read as empty or shortened.
    #[test]
    fn a_hook_projection_refuses_cargo_reports_that_are_not_a_list_of_report_paths() {
        let report = queue_report(true);
        for (reports, refusal) in [
            (json!("L1/queue.xml"), "/cells/0/cargo_reports must be a list of report paths"),
            (json!(["L1/queue.xml", 7]), "/cells/0/cargo_reports/1 must be a nonblank report path"),
            (json!([]), "/cells/0/cargo_reports must name at least one report"),
        ] {
            let error = project_queue(&report, mixed_cell(Some(reports.clone()))).unwrap_err();
            assert!(matches!(error, EvidenceError::InvalidInput(_)) && error.to_string().contains(refusal), "{reports}: {error}");
        }
    }

    /// A failing case is named from the public report, and a setup suite's
    /// failure, which the public report drops, is never named; a failing cell
    /// whose only failure was its setup script cannot be published.
    #[test]
    fn a_hook_projection_names_only_public_failures() {
        let failed_setup = String::from_utf8(queue_report(true)).unwrap()
            .replacen(r#"tests="1" skipped="0" errors="0" failures="0""#, r#"tests="1" skipped="0" errors="0" failures="1""#, 1)
            .replacen("<system-out>(stdout not captured)</system-out>", r#"<failure type="setup script failure"/>"#, 1);
        let cargo = |outcome: &str, failed_tests: &[&str]| json!({
            "package": "queue", "gate": "L1", "completion": "complete", "outcome": outcome, "report": "L1/queue.xml",
            "counts": {"total": 83, "passed": 82, "failed": 1, "skipped": 0, "errored": 0}, "failed_tests": failed_tests,
        });
        let setup_name = "@setup-script:exec-preflight::exec-preflight";
        let error = project_queue(failed_setup.as_bytes(), cargo("fail", &[setup_name])).unwrap_err();
        assert!(error.to_string().contains("public reports name no failing test"), "{error}");

        let case = r#"<testcase name="executor::tests::executor_can_clear_task_pane_id" classname="queue" timestamp="2026-11-11T19:36:05.158+00:00" time="0.021"/>"#;
        let failing = failed_setup
            .replacen(r#"<testsuite name="queue" tests="78" skipped="0" errors="0" failures="0">"#, r#"<testsuite name="queue" tests="78" skipped="0" errors="0" failures="1">"#, 1)
            .replacen(case, &case.replace("/>", "><failure/></testcase>"), 1);
        let (cell, report) = project_queue(failing.as_bytes(), cargo("fail", &[setup_name, "queue::executor::tests::executor_can_clear_task_pane_id"])).unwrap();
        assert_eq!(cell["counts"], json!({"total": 82, "passed": 81, "failed": 1, "skipped": 0, "errored": 0}));
        assert_eq!(cell["failed_tests"], json!(["queue::executor::tests::executor_can_clear_task_pane_id"]));
        assert_counts_its_public_reports(&cell, &report, 0);
    }
}
