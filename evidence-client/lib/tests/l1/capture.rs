//! L1: capture at the runner (`recording::capture`). Host facts are
//! injected; checkouts are either injected facts or a real Git repository
//! in a temporary directory, never the current directory.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use async_trait::async_trait;
use evidence_client::canonical::Json;
use evidence_client::contracts::{
    ArchiveProof, ArchiveVerdict, ArtifactRef, Availability, CellRecord, CheckOutcome, CommandObservation,
    CommandObservationBody, CommandRun, ExecutionMode, Invocation, Isolation, OriginalContext, ReferenceKind, Selection,
    Tools,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::pending::PendingStore;
use evidence_client::recording::capture::{
    self, ActualBuild, AttemptOutcome, BeginRequest, CheckoutFacts, CheckoutInspector, CommandCapture,
    CompanionOutcome, FinishRequest, Finished, GitCheckout, HostFacts, HostPlatform, ProofWrites, SessionDocument,
    Session, SmokeCode,
};
use evidence_client::recording::{self, NativeFiles, TestOutcome};
use evidence_client::{CellKey, EvidenceError, LocalBytes, RepositoryContext, Scope};
use serde_json::{Value, json};

use crate::common::{plan_sample, ready};
use crate::recording::{ENVIRONMENT, EmptyTree, HEAD, Observed, TREE, id_of, observation, report_bytes};

// --- Fixtures ----------------------------------------------------------------

struct Linux;

impl HostFacts for Linux {
    fn platform(&self) -> Result<HostPlatform, EvidenceError> {
        HostPlatform::new("linux", false, "amd64")
    }
}

/// Answers each inspection with the next scripted facts, repeating the last.
struct Scripted(Mutex<Vec<CheckoutFacts>>);

impl Scripted {
    fn new(facts: &[CheckoutFacts]) -> Self {
        Self(Mutex::new(facts.iter().rev().cloned().collect()))
    }
}

impl CheckoutInspector for Scripted {
    fn inspect(&self, _: &Path, _: &ObjectId) -> Result<CheckoutFacts, EvidenceError> {
        let mut facts = self.0.lock().expect("facts");
        Ok(if facts.len() > 1 { facts.pop() } else { facts.last().cloned() }.expect("scripted facts"))
    }
}

fn clean() -> CheckoutFacts {
    CheckoutFacts {
        head: Some(ObjectId(HEAD.into())),
        tree: Some(ObjectId(TREE.into())),
        expected_tree: Some(ObjectId(TREE.into())),
        linked: true,
        ..CheckoutFacts::default()
    }
}

fn environments() -> Value {
    let build = json!({
        "host": "x86_64-unknown-linux-gnu", "target": "x86_64-unknown-linux-gnu", "profile": "test", "rustflags": "",
        "cargo_config": [], "linker": "cc", "nextest": "latest", "runtime": {"arch": "x86_64"},
    });
    json!([
        {"name": "ubuntu-latest", "native_key": "ubuntu-latest", "capabilities": {"archive_only": false}, "build": build},
        {"name": "wsl2-ubuntu", "native_key": "ubuntu-latest", "capabilities": {"archive_only": true},
         "build": {"nextest": "latest", "runtime": {"arch": "x86_64"}}},
    ])
}

const NARROWED: &str = "test(=reads_the_fixture)";

fn plan_bytes(head: &str) -> Vec<u8> {
    let plan = plan_sample(json!({
        "head": head,
        "environments": environments(),
        "cells": [
            {"package": "alpha", "environment": ENVIRONMENT, "gate": "L1", "reusable": true},
            {"package": "alpha", "environment": ENVIRONMENT, "gate": "lint", "reusable": false},
            {"package": "beta", "environment": ENVIRONMENT, "gate": "L1", "reusable": true, "test_filter": NARROWED},
            {"package": "alpha", "environment": "wsl2-ubuntu", "gate": "L1", "reusable": true},
        ],
    }));
    serde_json::to_vec(&plan).expect("plan bytes")
}

fn cell(package: &str, environment: &str, gate: &str) -> CellKey {
    CellKey { package: package.into(), environment: environment.into(), gate: gate.into() }
}

struct Dirs {
    temp: tempfile::TempDir,
}

impl Dirs {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp");
        for name in ["checkout", "run", "evidence"] {
            std::fs::create_dir_all(temp.path().join(name)).expect("dir");
        }
        Self { temp }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.temp.path().join(name)
    }

    fn write_run(&self, relative: &str, bytes: &[u8]) {
        std::fs::write(self.path("run").join(relative), bytes).expect("run file");
    }

    fn store(&self) -> PendingStore {
        PendingStore::open(&self.path("evidence"), &RepositoryContext::rusty_biscuit()).expect("pending")
    }
}

fn begin_request(dirs: &Dirs, head: &str, cells: Vec<CellKey>) -> BeginRequest {
    BeginRequest {
        plan: plan_bytes(head),
        cells,
        mode: ExecutionMode::Native,
        checkout: dirs.path("checkout"),
        isolation: Isolation::DisposableCheckout,
        predecessors: Vec::new(),
        filter: None,
        features: None,
        outputs: vec!["target".into()],
        staging: dirs.path("staging"),
    }
}

fn alpha() -> Vec<CellKey> {
    vec![cell("alpha", ENVIRONMENT, "L1")]
}

fn tools() -> Tools {
    Tools { rust: "1.97.1".into(), nextest: Some("0.9.100".into()), others: Vec::new() }
}

fn build() -> ActualBuild {
    ActualBuild {
        target: "x86_64-unknown-linux-gnu".into(),
        profile: "test".into(),
        flags: Vec::new(),
        config_sha256: capture::cargo_config_identity(&Json::Array(Vec::new())).expect("identity"),
        linker: "cc".into(),
    }
}

fn finish_request(dirs: &Dirs, session: &Session, collection: Option<Vec<u8>>) -> FinishRequest {
    FinishRequest {
        staging: session.staging().to_path_buf(),
        session: session.id().to_owned(),
        context: RepositoryContext::rusty_biscuit(),
        scope: Scope::PullRequest(7),
        reference: "refs/heads/feature".into(),
        collection,
        commands: Vec::new(),
        run_root: dirs.path("run"),
        outcome: AttemptOutcome::Completed,
        tools: tools(),
        build: build(),
        archive: None,
        companions: Vec::new(),
        writes: ProofWrites::AttemptProof,
    }
}

fn collection_at(head: &str, tree: &str, observations: &[Value]) -> Vec<u8> {
    let mut observations = observations.to_vec();
    observations.sort_by_key(id_of);
    json!({"schema_version": 3, "environment": ENVIRONMENT, "head": head, "tree": tree, "observations": observations})
        .to_string()
        .into_bytes()
}

/// A passing `alpha` L1 run whose report and expected listing sit in the
/// run root.
fn passing_run(dirs: &Dirs, head: &str, tree: &str) -> (Value, Vec<u8>) {
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", br#"{"tests":["alpha::works"]}"#);
    let observed = observation(&Observed::new("alpha", "pass", &report));
    let bytes = collection_at(head, tree, std::slice::from_ref(&observed));
    (observed, bytes)
}

fn finish_with(request: &FinishRequest, inspector: &dyn CheckoutInspector, dirs: &Dirs) -> Result<Finished, EvidenceError> {
    ready(capture::finish(request, inspector, &EmptyTree, &NativeFiles, &dirs.store()))
}

fn only_record(finished: &Finished) -> CellRecord {
    let targets = &finished.bundle.manifest().targets;
    assert_eq!(targets.len(), 1, "one target: {targets:?}");
    finished.bundle.record(&targets[0]).expect("staged record")
}

fn codes(session: &Session) -> Vec<SmokeCode> {
    session.document().smoke.iter().map(|reason| reason.code).collect()
}

/// A one-commit repository with an ignore file, in `root`.
fn repository(root: &Path) -> String {
    std::fs::create_dir_all(root).expect("repo dir");
    std::fs::write(root.join("source.txt"), "committed\n").expect("source");
    std::fs::write(root.join(".gitignore"), "target/\n*.log\n").expect("ignore");
    git(root, &["init", "-q"]);
    // A host-wide `core.autocrlf` (the Windows default) would check the
    // snapshot out with CRLF, so its bytes would differ from the commit's.
    let mut config = std::fs::OpenOptions::new().append(true).open(root.join(".git/config")).expect("repo config");
    std::io::Write::write_all(&mut config, b"[core]\n\tautocrlf = false\n").expect("pin line endings");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "one"]);
    git(root, &["rev-parse", "HEAD"])
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

// --- begin -------------------------------------------------------------------

#[test]
fn begin_prints_the_cells_the_mode_and_reusable_and_writes_a_private_session() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");

    assert_eq!(session.preflight(), ["capture: cells alpha/ubuntu-latest/L1", "capture: mode native", "capture: reusable"]);
    assert!(session.reusable());
    assert_eq!(session.document().host.architecture, "x86_64", "the plan's spelling of amd64");
    let bytes = std::fs::read(dirs.path("staging").join(capture::SESSION_FILE)).expect("session file");
    assert_eq!(biscuit_hash::sha256_hash_bytes(&bytes), session.id());
    assert_eq!(SessionDocument::load(&bytes).expect("reads back"), *session.document());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| std::fs::metadata(path).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode(&dirs.path("staging")), 0o700);
        assert_eq!(mode(&dirs.path("staging").join(capture::SESSION_FILE)), 0o600);
    }
}

#[test]
fn each_known_smoke_reason_is_named_before_launch() {
    type Change = Box<dyn Fn(&mut BeginRequest, &mut CheckoutFacts)>;
    let cases: Vec<(&str, Change, SmokeCode)> = vec![
        ("dirty tree", Box::new(|_, facts| facts.modified = vec!["source.txt".into()]), SmokeCode::DirtyCheckout),
        ("shared checkout", Box::new(|request, _| request.isolation = Isolation::Shared), SmokeCode::SharedCheckout),
        (
            "a snapshot that is not one",
            Box::new(|request, facts| {
                request.isolation = Isolation::PrivateSnapshot;
                facts.linked = false;
            }),
            SmokeCode::IsolationUnavailable,
        ),
        ("manual filter", Box::new(|request, _| request.filter = Some("test(=one)".into())), SmokeCode::FilterMismatch),
        (
            "another filter than the narrowed one",
            Box::new(|request, _| {
                request.cells = vec![cell("beta", ENVIRONMENT, "L1")];
                request.filter = Some("test(=other)".into());
            }),
            SmokeCode::FilterMismatch,
        ),
        ("feature override", Box::new(|request, _| request.features = Some("--features extra".into())), SmokeCode::FeatureOverride),
        (
            "native on an archive-only environment",
            Box::new(|request, _| request.cells = vec![cell("alpha", "wsl2-ubuntu", "L1")]),
            SmokeCode::NativeOnArchiveOnly,
        ),
    ];
    for (name, change, code) in cases {
        let dirs = Dirs::new();
        let mut request = begin_request(&dirs, HEAD, alpha());
        let mut facts = clean();
        change(&mut request, &mut facts);
        let session = capture::begin(&request, &Scripted::new(&[facts]), &Linux).expect(name);
        assert!(codes(&session).contains(&code), "{name}: {:?}", session.document().smoke);
        assert!(!session.reusable(), "{name}");
        let preflight = session.preflight();
        assert!(preflight.iter().any(|line| line.starts_with(&format!("capture: smoke: {}: ", code.as_str()))), "{name}: {preflight:?}");
        assert!(!preflight.contains(&"capture: reusable".to_owned()), "{name}");
    }

    let dirs = Dirs::new();
    let mut request = begin_request(&dirs, HEAD, vec![cell("beta", ENVIRONMENT, "L1")]);
    request.filter = Some(NARROWED.into());
    let session = capture::begin(&request, &Scripted::new(&[clean()]), &Linux).expect("narrowed");
    assert!(session.reusable(), "the exact planner-narrowed filter is not smoke: {:?}", session.document().smoke);
}

#[test]
fn begin_refuses_usage_errors_before_writing_anything() {
    type Change = Box<dyn Fn(&mut BeginRequest, &Dirs)>;
    let cases: Vec<(&str, Change)> = vec![
        ("a cell the plan lacks", Box::new(|request, _| request.cells = vec![cell("gamma", ENVIRONMENT, "L1")])),
        ("no cells", Box::new(|request, _| request.cells.clear())),
        (
            "two environments",
            Box::new(|request, _| request.cells.push(cell("alpha", "wsl2-ubuntu", "L1"))),
        ),
        (
            "an archive lint",
            Box::new(|request, _| {
                request.mode = ExecutionMode::Archive;
                request.cells = vec![cell("alpha", ENVIRONMENT, "lint")];
            }),
        ),
        (
            "an archive feature override",
            Box::new(|request, _| {
                request.mode = ExecutionMode::Archive;
                request.features = Some("--features x".into());
            }),
        ),
        ("an escaping output", Box::new(|request, _| request.outputs = vec!["../target".into()])),
        ("a broad output", Box::new(|request, _| request.outputs = vec![".".into()])),
        ("a malformed predecessor", Box::new(|request, _| request.predecessors = vec!["abc".into()])),
        ("staging inside the checkout", Box::new(|request, dirs| request.staging = dirs.path("checkout").join("staging"))),
        ("a relative checkout", Box::new(|request, _| request.checkout = PathBuf::from("checkout"))),
    ];
    for (name, change) in cases {
        let dirs = Dirs::new();
        let mut request = begin_request(&dirs, HEAD, alpha());
        change(&mut request, &dirs);
        let error = capture::begin(&request, &Scripted::new(&[clean()]), &Linux).expect_err(name);
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{name}: {error}");
        assert_eq!(error.exit_code(), 2, "{name}");
        assert!(!request.staging.exists(), "{name}: nothing is written");
    }
    let dirs = Dirs::new();
    std::fs::create_dir(dirs.path("staging")).expect("existing");
    let error = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect_err("exists");
    assert!(error.to_string().contains("must not exist yet"), "{error}");
}

// --- checkout isolation (real Git) -------------------------------------------

#[test]
fn a_snapshot_keeps_the_run_reusable_while_the_developer_checkout_changes_and_restores() {
    let dirs = Dirs::new();
    let developer = dirs.path("developer");
    let head = repository(&developer);
    let tree = git(&developer, &["rev-parse", "HEAD^{tree}"]);
    let snapshot = capture::snapshot(&developer, &ObjectId(head.clone()), &dirs.path("snapshot")).expect("snapshot");
    let mut request = begin_request(&dirs, &head, alpha());
    request.checkout = snapshot.path().to_path_buf();
    request.isolation = Isolation::PrivateSnapshot;
    let session = capture::begin(&request, &GitCheckout, &Linux).expect("begun");
    assert!(session.reusable(), "a clean linked snapshot: {:?}", session.document().smoke);

    std::fs::write(developer.join("source.txt"), "edited mid-run\n").expect("edit");
    let read = std::fs::read_to_string(snapshot.path().join("source.txt")).expect("the run reads its snapshot");
    std::fs::write(developer.join("source.txt"), "committed\n").expect("restore");
    std::fs::create_dir_all(snapshot.path().join("target/debug")).expect("build output");
    std::fs::write(snapshot.path().join("target/debug/alpha"), b"binary").expect("build output");

    let (observed, collection) = passing_run(&dirs, &head, &tree);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &GitCheckout, &dirs).expect("finished");
    assert_eq!(read, "committed\n", "the developer's edit never reached the snapshot");
    assert!(finished.reusable, "{:?}", finished.after_failures);
    assert!(finished.proofs[&id_of(&observed)].checkout.admits_pass());
    snapshot.remove().expect("removed");
    assert!(!dirs.path("snapshot").exists());
}

#[test]
fn an_edit_inside_the_snapshot_is_caught_after_the_run_and_retained_without_a_passing_proof() {
    let dirs = Dirs::new();
    let developer = dirs.path("developer");
    let head = repository(&developer);
    let tree = git(&developer, &["rev-parse", "HEAD^{tree}"]);
    let snapshot = capture::snapshot(&developer, &ObjectId(head.clone()), &dirs.path("snapshot")).expect("snapshot");
    let mut request = begin_request(&dirs, &head, alpha());
    request.checkout = snapshot.path().to_path_buf();
    request.isolation = Isolation::PrivateSnapshot;
    let session = capture::begin(&request, &GitCheckout, &Linux).expect("begun");
    assert!(session.reusable());

    std::fs::write(snapshot.path().join("source.txt"), "changed by the run\n").expect("contaminate");
    let (observed, collection) = passing_run(&dirs, &head, &tree);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &GitCheckout, &dirs).expect("finished");

    assert!(!finished.reusable);
    assert_eq!(finished.after.tracked, CheckOutcome::Fail);
    assert!(finished.after_failures.iter().any(|line| line.contains("source.txt")), "{:?}", finished.after_failures);
    let record = only_record(&finished);
    let proof = record.attempt_proof(&id_of(&observed)).expect("the attempt is retained with its proof");
    assert!(!proof.checkout.admits_pass());
    assert_eq!(finished.test, TestOutcome::Passed, "the tests passed; the proof is what refuses it");
}

#[test]
fn an_accidental_ignored_input_is_refused_and_a_declared_build_output_accepted() {
    let dirs = Dirs::new();
    let checkout = dirs.path("repo");
    let head = repository(&checkout);
    std::fs::create_dir_all(checkout.join("target/debug")).expect("target");
    std::fs::write(checkout.join("target/debug/alpha"), b"binary").expect("target");
    let mut request = begin_request(&dirs, &head, alpha());
    request.checkout = checkout.clone();
    let declared = capture::begin(&request, &GitCheckout, &Linux).expect("declared output");
    assert!(declared.reusable(), "target/ is declared: {:?}", declared.document().smoke);

    std::fs::write(checkout.join("generated.log"), b"stray input").expect("stray");
    request.staging = dirs.path("staging-2");
    let stray = capture::begin(&request, &GitCheckout, &Linux).expect("smoke");
    assert_eq!(stray.document().before.ignored, CheckOutcome::Fail);
    assert_eq!(codes(&stray), [SmokeCode::DirtyCheckout]);
    assert!(stray.document().smoke[0].detail.contains("generated.log"), "{:?}", stray.document().smoke);

    request.outputs = Vec::new();
    request.staging = dirs.path("staging-3");
    std::fs::remove_file(checkout.join("generated.log")).expect("cleanup");
    let undeclared = capture::begin(&request, &GitCheckout, &Linux).expect("smoke");
    assert_eq!(undeclared.document().before.ignored, CheckOutcome::Fail, "an undeclared target/ is contamination");
}

// --- finish ------------------------------------------------------------------

#[test]
fn a_changed_session_document_is_refused() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let path = dirs.path("staging").join(capture::SESSION_FILE);
    let original = std::fs::read_to_string(&path).expect("session");
    std::fs::write(&path, original.replace("\"mode\":\"native\"", "\"mode\":\"archive\"")).expect("tamper");

    let error = finish_with(&finish_request(&dirs, &session, Some(collection.clone())), &Scripted::new(&[clean()]), &dirs)
        .expect_err("refused");
    assert!(error.to_string().contains("changed after capture begin"), "{error}");
    std::fs::write(&path, original).expect("restore");
    let mut request = finish_request(&dirs, &session, Some(collection));
    request.session = "0".repeat(64);
    assert!(finish_with(&request, &Scripted::new(&[clean()]), &dirs).is_err(), "another session's identity");
}

/// Reads a file, then rewrites it as a concurrent writer would.
struct TamperAfterRead;

#[async_trait]
impl LocalBytes for TamperAfterRead {
    async fn read(&self, path: &Path, limit: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        let bytes = NativeFiles.read(path, limit).await?;
        if bytes.is_some() {
            std::fs::write(path, b"<testsuites tampered=\"after the copy\"/>").expect("tamper");
        }
        Ok(bytes)
    }
}

#[test]
fn a_member_changed_after_its_copy_is_never_read_again_and_a_mismatched_one_is_unavailable() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    let report = report_bytes("alpha");
    let finished = ready(capture::finish(
        &finish_request(&dirs, &session, Some(collection)),
        &Scripted::new(&[clean()]),
        &EmptyTree,
        &TamperAfterRead,
        &dirs.store(),
    ))
    .expect("finished");
    assert_ne!(std::fs::read(dirs.path("run/alpha-L1.xml")).expect("source"), report, "the source was rewritten");
    let record = only_record(&finished);
    let id = id_of(&observed);
    let attachment = record
        .attachments_of(&id)
        .into_iter()
        .find(|attachment| attachment.reference_kind == ReferenceKind::Report)
        .expect("report attachment");
    let Availability::Available(blob) = &attachment.availability else {
        panic!("the validated copy is the one recorded: {attachment:?}");
    };
    assert!(blob.matches(&report));
    assert_eq!(finished.bundle.member(&evidence_client::pending::MemberRef::of(&report)).expect("member"), report);

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    dirs.write_run("alpha-L1.xml", b"<testsuites other=\"bytes\"/>");
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &Scripted::new(&[clean()]), &dirs).expect("finished");
    let record = only_record(&finished);
    let id = id_of(&observed);
    let attachment = record
        .attachments_of(&id)
        .into_iter()
        .find(|attachment| attachment.reference_kind == ReferenceKind::Report)
        .expect("report attachment");
    assert!(matches!(attachment.availability, Availability::Unavailable { .. }), "{attachment:?}");
    assert!(record.proof_blobs(&id_of(&observed)).is_none(), "a pass without its report bytes proves nothing");
}

fn failing_lint(head: &str, tree: &str) -> (CommandObservation, Vec<u8>) {
    let status = format!(r#"{{"package":"alpha","job":"lint","environment":"{ENVIRONMENT}","result":"failure"}}"#).into_bytes();
    let body = CommandObservationBody {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        environment: ENVIRONMENT.into(),
        head: head.into(),
        tree: tree.into(),
        run: CommandRun { workflow: "local".into(), run_id: "capture-1".into(), attempt: 1 },
        package: "alpha".into(),
        gate: "lint".into(),
        gate_input_identity: "a".repeat(64),
        invocation: Invocation { command: "lint".into(), target_kinds: Vec::new(), dependents: Vec::new(), companions: Vec::new() },
        outcome: "fail".into(),
        status: ArtifactRef { reference: "lint-status.json".into(), sha256: biscuit_hash::sha256_hash_bytes(&status), bytes: status.len() as u64 },
        completion: None,
        retry_of: None,
    };
    (CommandObservation::new(body).expect("observation"), status)
}

#[test]
fn failed_cancelled_and_incomplete_attempts_are_retained_and_never_pass() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", b"{}");
    let failed = observation(&Observed::new("alpha", "fail", &report));
    let mut request = finish_request(&dirs, &session, Some(collection_at(HEAD, TREE, &[failed])));
    request.outcome = AttemptOutcome::Failed;
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("a failure is recorded");
    assert_eq!(finished.test, TestOutcome::Failed);
    assert!(!finished.reusable);
    assert!(dirs.store().bundle(finished.bundle.id()).expect("readable").is_some(), "retained for replay");

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    let mut request = finish_request(&dirs, &session, Some(collection));
    request.outcome = AttemptOutcome::Cancelled;
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("a cancelled run is recorded");
    assert_eq!(finished.test, TestOutcome::Incomplete, "a cancelled run never reports a pass");
    assert!(!finished.reusable);
    assert_eq!(finished.after.head, CheckOutcome::Unchecked);
    assert!(!only_record(&finished).attempt_proof(&id_of(&observed)).expect("proof").checkout.admits_pass());

    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, vec![cell("alpha", ENVIRONMENT, "lint")]);
    begin.outputs = Vec::new();
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (lint, status) = failing_lint(HEAD, TREE);
    dirs.write_run("lint-status.json", &status);
    let mut request = finish_request(&dirs, &session, None);
    request.commands = vec![CommandCapture { observation: lint.canonical().into_bytes(), argv: vec!["just".into(), "lint".into()] }];
    request.outcome = AttemptOutcome::Failed;
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("a lint with no completion is recorded");
    let record = only_record(&finished);
    assert_eq!(record.command_groups()[0].observations()[0].body().completion, None);
    let proof = record.attempt_proof(lint.id()).expect("the command attempt's proof");
    assert_eq!(proof.binding.original, OriginalContext::Run(lint.body().run.clone()));
    assert_eq!(proof.coverage.selection, Selection::Command { argv: vec!["just".into(), "lint".into()], target_kinds: Vec::new() });
    assert_eq!(proof.execution.tools.nextest, None);
}

#[test]
fn legacy_writes_stage_exactly_what_recording_stages_today() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let mut request = finish_request(&dirs, &session, Some(collection.clone()));
    request.writes = ProofWrites::default();
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
    assert_eq!(finished.writes, ProofWrites::Legacy, "legacy is the default");

    let direct = Dirs::new();
    let plan = session.plan().clone();
    let today = recording::RecordingRequest {
        context: RepositoryContext::rusty_biscuit(),
        scope: Scope::PullRequest(7),
        source: crate::recording::source(),
        plan,
        collection,
        run_root: dirs.path("run"),
    };
    let recorded = ready(recording::record(&today, &EmptyTree, &NativeFiles, &direct.store())).expect("recorded");
    assert_eq!(finished.bundle.id(), recorded.bundle.id(), "the same manifest, byte for byte");
    assert_eq!(finished.bundle.manifest(), recorded.bundle.manifest());
    for member in &recorded.bundle.manifest().members {
        assert_eq!(finished.bundle.member(member).expect("member"), recorded.bundle.member(member).expect("member"));
    }
    assert_eq!(only_record(&finished).generation(), 1);
}

#[test]
fn attempt_proof_writes_key_each_proof_by_its_original_id_and_bind_the_original_context() {
    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, alpha());
    begin.predecessors = vec!["e".repeat(64)];
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    dirs.write_run("browser.json", br#"{"suite":"alpha-browser","passed":true}"#);
    let mut request = finish_request(&dirs, &session, Some(collection.clone()));
    request.companions = vec![CompanionOutcome {
        package: "alpha".into(),
        gate: "L1".into(),
        name: "browser".into(),
        outcome: "pass".into(),
        reports: vec!["browser.json".into()],
    }];
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");

    let record = only_record(&finished);
    let id = id_of(&observed);
    assert_eq!(record.generation(), 2);
    assert_eq!(record.attempt_proofs().keys().collect::<Vec<_>>(), [&id]);
    let proof = record.attempt_proof(&id).expect("proof");
    let collection_id = record.groups()[0].collection_id().to_owned();
    assert_eq!(proof.binding.cell, cell("alpha", ENVIRONMENT, "L1"));
    assert_eq!((proof.binding.head.as_str(), proof.binding.tree.as_str()), (HEAD, TREE));
    assert_eq!(proof.binding.original, OriginalContext::Collection(collection_id));
    assert!(proof.checkout.admits_pass());
    assert_eq!(proof.execution.platform.target, "x86_64-unknown-linux-gnu");
    assert_eq!(proof.execution.build.features, Vec::<String>::new());
    assert_eq!(proof.coverage.selection, Selection::Tests { filter: None, listing: "alpha-L1.expected.json".into() });
    assert_eq!(proof.coverage.companions[0].references, ["browser.json"]);
    let blobs = record.supplemental_blobs(&id).expect("every proof member is retrievable");
    assert_eq!(blobs.len(), 2, "the listing and the companion report");
    for blob in blobs {
        let member = evidence_client::pending::MemberRef { sha256: blob.sha256.clone(), bytes: blob.bytes };
        assert!(finished.bundle.member(&member).is_ok(), "{} is staged", blob.sha256);
    }
    assert_eq!(finished.proofs[&id], *proof, "what is returned is what is staged");

    let predecessor = "e".repeat(64);
    let (lint, status) = failing_lint(HEAD, TREE);
    let retrying = CommandObservation::new(CommandObservationBody { retry_of: Some(predecessor.clone()), ..lint.body().clone() })
        .expect("a retry");
    for bound in [false, true] {
        let dirs = Dirs::new();
        let mut begin = begin_request(&dirs, HEAD, vec![cell("alpha", ENVIRONMENT, "lint")]);
        if bound {
            begin.predecessors = vec![predecessor.clone()];
        }
        let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
        dirs.write_run("lint-status.json", &status);
        let mut request = finish_request(&dirs, &session, None);
        request.commands = vec![CommandCapture { observation: retrying.canonical().into_bytes(), argv: vec!["just".into(), "lint".into()] }];
        let error = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect_err("not recordable");
        assert_eq!(
            error.to_string().contains("did not bind before launch"),
            !bound,
            "a bound predecessor passes capture and is left to the record's own retry rules: {error}"
        );
    }

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", b"{}");
    let first = observation(&Observed::new("alpha", "fail", &report));
    let mut retry = observation(&Observed { run: "run2", ..Observed::new("alpha", "pass", &report) });
    retry["retry_of"] = json!(id_of(&first));
    retry.as_object_mut().expect("object").remove("observation_id");
    let body = crate::recording::lossless(&retry).as_object().expect("object").clone();
    retry["observation_id"] = evidence_client::canonical::observation_identity(&body).into();
    let collection = collection_at(HEAD, TREE, &[first.clone(), retry.clone()]);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &Scripted::new(&[clean()]), &dirs)
        .expect("a retry within the run needs no declared predecessor");
    let record = only_record(&finished);
    assert!(record.attempt_proof(&id_of(&first)).is_some() && record.attempt_proof(&id_of(&retry)).is_some());
}

#[test]
fn an_archive_capture_records_its_verdict_and_a_native_one_refuses_any() {
    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, vec![cell("alpha", "wsl2-ubuntu", "L1")]);
    begin.mode = ExecutionMode::Archive;
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Wsl2).expect("begun");
    assert!(session.reusable(), "{:?}", session.document().smoke);
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", b"{}");
    let observed = observation(&Observed::new("alpha", "pass", &report));
    let text = String::from_utf8(collection_at(HEAD, TREE, std::slice::from_ref(&observed))).expect("text");
    let collection = text.replace(&format!("\"environment\":\"{ENVIRONMENT}\""), "\"environment\":\"wsl2-ubuntu\"").into_bytes();
    let mut request = finish_request(&dirs, &session, Some(collection.clone()));
    let error = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect_err("no verdict");
    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    request.archive = Some(ArchiveProof { verdict: ArchiveVerdict::Verified, build_key: "a1b2".into(), archive_sha256: "f".repeat(64) });
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
    let proof = finished.proofs.values().next().expect("proof");
    assert_eq!(proof.execution.archive.as_ref().map(|archive| archive.verdict), Some(ArchiveVerdict::Verified));
    assert!(proof.execution.platform.wsl2);

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let mut request = finish_request(&dirs, &session, Some(collection));
    request.archive = Some(ArchiveProof { verdict: ArchiveVerdict::Verified, build_key: "a1b2".into(), archive_sha256: "f".repeat(64) });
    assert!(matches!(finish_with(&request, &Scripted::new(&[clean()]), &dirs), Err(EvidenceError::InvalidInput(_))));
}

struct Wsl2;

impl HostFacts for Wsl2 {
    fn platform(&self) -> Result<HostPlatform, EvidenceError> {
        HostPlatform::new("linux", true, "x86_64")
    }
}

#[test]
fn no_home_path_environment_variable_or_credential_reaches_a_proof_or_a_staged_member() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &Scripted::new(&[clean()]), &dirs).expect("finished");

    let mut forbidden: Vec<String> = vec![dirs.temp.path().display().to_string()];
    if let Ok(real) = std::fs::canonicalize(dirs.temp.path()) {
        forbidden.push(real.display().to_string());
    }
    if let Some(home) = std::env::home_dir() {
        forbidden.push(home.display().to_string());
    }
    forbidden.extend(["GITHUB_TOKEN", "AWS_", "EVIDENCE_", "BISCUIT_CI_", "secret_access_key"].map(str::to_owned));
    let mut staged = Vec::new();
    for member in &finished.bundle.manifest().members {
        staged.push(String::from_utf8_lossy(&finished.bundle.member(member).expect("member")).into_owned());
    }
    for text in &staged {
        for needle in &forbidden {
            assert!(!text.contains(needle.as_str()), "a staged member names {needle:?}: {text}");
        }
    }
    assert!(staged.iter().any(|text| text.contains("\"attempt_proofs\"")), "the proofs are among the members checked");
}

// --- session document robustness ---------------------------------------------

#[test]
fn the_session_reader_refuses_absent_null_wrong_type_and_empty_load_bearing_fields() {
    let dirs = Dirs::new();
    capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let bytes = std::fs::read(dirs.path("staging").join(capture::SESSION_FILE)).expect("session");
    let valid: Value = serde_json::from_slice(&bytes).expect("json");
    assert!(SessionDocument::load(&bytes).is_ok());

    let load = |value: &Value| SessionDocument::load(value.to_string().as_bytes());
    let required = [
        "kind", "schema_version", "plan_sha256", "head", "tree", "cells", "mode", "predecessors", "isolation", "checkout",
        "outputs", "before", "host", "smoke",
    ];
    for field in required {
        let mut absent = valid.clone();
        absent.as_object_mut().expect("object").remove(field);
        assert!(load(&absent).is_err(), "absent {field}");
        let mut null = valid.clone();
        null[field] = Value::Null;
        assert!(load(&null).is_err(), "null {field}");
        let mut wrong = valid.clone();
        wrong[field] = if valid[field].is_number() { json!("7") } else { json!(7) };
        assert!(load(&wrong).is_err(), "wrong type {field}");
    }
    for (field, empty) in [
        ("plan_sha256", json!("")),
        ("head", json!("")),
        ("tree", json!("")),
        ("cells", json!([])),
        ("mode", json!("")),
        ("isolation", json!("")),
        ("checkout", json!("")),
        ("before", json!({})),
        ("host", json!({})),
    ] {
        let mut changed = valid.clone();
        changed[field] = empty;
        assert!(load(&changed).is_err(), "empty {field}");
    }
    for (field, value) in [("filter", json!(null)), ("filter", json!("")), ("features", json!(1)), ("unknown", json!(true))] {
        let mut changed = valid.clone();
        changed[field] = value.clone();
        assert!(load(&changed).is_err(), "{field} = {value}");
    }
    let mut later = valid.clone();
    later["schema_version"] = json!(2);
    assert!(matches!(load(&later), Err(evidence_client::contracts::DocumentError::Incompatible { .. })));

    let text = String::from_utf8(bytes.clone()).expect("text");
    let duplicate = text.replacen("{", &format!("{{\"head\":\"{HEAD}\","), 1);
    assert!(SessionDocument::load(duplicate.as_bytes()).is_err(), "a duplicate key");
    let trailing = format!("{text} {{}}");
    assert!(SessionDocument::load(trailing.as_bytes()).is_err(), "trailing content");
}
