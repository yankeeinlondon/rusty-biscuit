//! The evidence authority's three paths through `ci_push::run`: `notes`
//! keeps the Python Git-note helpers, `paused` reuses and uploads nothing,
//! and `r2` evaluates, records, and publishes through the real
//! `evidence-client` library into an in-memory bucket.
//!
//! The session is the orchestration suite's fake; only the store and the
//! checkout's Git objects are this module's.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::canonical::{canonical, identity, load_strict};
use evidence_client::git_inputs::{GitObjects, ObjectId, RawTreeEntry};
use evidence_client::keys::{Keys, branch_digest};
use evidence_client::storage::{ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, ObjectStore, PutOutcome};
use evidence_client::{EvidenceError, RepositoryContext};
use rstest::rstest;
use serde_json::{Value, json};

use super::orchestration::{
    BASE_TIP, ELSEWHERE, Fake, HEAD, MAIN_TIP, OTHER, WSL_EXECUTING, blocked, feature, id, main_push, push,
    record, value,
};
use crate::ci_push::{BlockReason, Diagnostic, EvidenceStore, Validation, WithholdReason};

const TREE: &str = "5555555555555555555555555555555555555555";
const THIS_REPOSITORY: &str = "git@github.com:yankeeinlondon/rusty-biscuit.git";
const REPORT: &str = r#"<testsuites tests="1" failures="0" errors="0"><testsuite name="alpha" tests="1"><testcase name="works"/></testsuite></testsuites>"#;

// ------------------------------------------------------------- fixtures --

/// Every fake commit has the same empty root tree, so every gate-input
/// identity is provable and every input path is absent.
pub(super) struct FakeGit;

fn known(commit: &ObjectId) -> bool {
    [HEAD, OTHER, MAIN_TIP, BASE_TIP].contains(&commit.0.as_str())
}

#[async_trait]
impl GitObjects for FakeGit {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(known(commit).then(|| ObjectId(TREE.to_owned())))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok((tree.0 == TREE).then(Vec::new))
    }
    async fn blob(&self, _: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(None)
    }
    async fn is_ancestor(&self, ancestor: &ObjectId, descendant: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        Ok((known(ancestor) && known(descendant)).then_some(true))
    }
}

/// The valid version-2 receipt `record-cells` prints for the staged report:
/// one passing `alpha` L1 cell, bound to the plan it was handed.
pub(super) fn receipt(args: &[String]) -> Vec<u8> {
    let plan = std::fs::read(value(args, "--plan")).unwrap();
    let scope_identity = identity(&canonical(&load_strict(&plan, usize::MAX).unwrap()));
    let receipt = json!({
        "schema_version": 2,
        "environment": value(args, "--environment"),
        "base": value(args, "--base"),
        "head": value(args, "--head"),
        "tree": TREE,
        "scope_identity": scope_identity,
        "completion": "complete",
        "host": {"os": "MacOS", "kernel": "Darwin 27.0.0", "report_dir": value(args, "--report-dir")},
        "cells": [{
            "package": "alpha",
            "gate": "L1",
            "outcome": "pass",
            "exit_code": 0,
            "completion": "complete",
            "counts": {"total": 1, "passed": 1, "failed": 0, "skipped": 0, "errored": 0},
            "duration_s": 3,
            "gate_input_identity": "deadbeefcafe",
            "backends": [],
            "report": "alpha-L1.xml",
        }],
    });
    format!("{receipt}\n").into_bytes()
}

/// An in-memory bucket that can fail its reads or writes.
#[derive(Default)]
pub(super) struct MemoryStore {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    objects: BTreeMap<String, (Bytes, u64)>,
    version: u64,
    /// Reads of every key but the cutover document fail.
    outage: bool,
    /// Every read fails, the cutover document's included.
    unreachable: bool,
    refuse_writes: bool,
    gets: Vec<String>,
    writes: Vec<String>,
}

struct Chunk(Option<Result<Bytes, EvidenceError>>);

impl futures_core::Stream for Chunk {
    type Item = Result<Bytes, EvidenceError>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.take())
    }
}

fn meta(key: &str, bytes: &Bytes, version: u64) -> ObjectMeta {
    ObjectMeta {
        key: ObjectKey(key.to_owned()),
        etag: ETag(format!("\"v{version}\"")),
        size: bytes.len() as u64,
    }
}

fn cutover_key() -> String {
    Keys::new(&RepositoryContext::rusty_biscuit()).cutover().unwrap().0
}

impl MemoryStore {
    /// A bucket whose cutover document records `state`.
    pub(super) fn with_state(state: &str) -> Arc<Self> {
        let store = Arc::new(MemoryStore::default());
        let document = format!(r#"{{"kind":"cutover_state","reason":"test","schema_version":1,"state":"{state}"}}"#);
        store.insert(&cutover_key(), document.into_bytes());
        store
    }

    fn insert(&self, key: &str, bytes: Vec<u8>) {
        let mut state = self.state.lock().unwrap();
        state.version += 1;
        let version = state.version;
        state.objects.insert(key.to_owned(), (Bytes::from(bytes), version));
    }

    fn set(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap());
    }

    fn writes(&self) -> Vec<String> {
        self.state.lock().unwrap().writes.clone()
    }

    fn gets(&self) -> Vec<String> {
        self.state.lock().unwrap().gets.clone()
    }

    fn write(&self, key: &ObjectKey, body: Bytes, expected: Option<&ETag>) -> Result<PutOutcome, EvidenceError> {
        let mut state = self.state.lock().unwrap();
        if state.refuse_writes {
            return Err(EvidenceError::Unavailable(format!("the bucket refused {}", key.0)));
        }
        let current = state.objects.get(&key.0).map(|(bytes, version)| meta(&key.0, bytes, *version).etag);
        if current.as_ref() != expected {
            return Ok(PutOutcome::ConditionFailed);
        }
        state.version += 1;
        let version = state.version;
        let etag = meta(&key.0, &body, version).etag;
        state.objects.insert(key.0.clone(), (body, version));
        state.writes.push(key.0.clone());
        Ok(PutOutcome::Written(etag))
    }
}

#[async_trait]
impl ObjectStore for MemoryStore {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        let mut state = self.state.lock().unwrap();
        state.gets.push(key.0.clone());
        if state.unreachable || (state.outage && key.0 != cutover_key()) {
            return Err(EvidenceError::Unavailable(format!("the bucket did not answer for {}", key.0)));
        }
        Ok(state.objects.get(&key.0).map(|(bytes, version)| ObjectBody {
            meta: meta(&key.0, bytes, *version),
            limit,
            chunks: Box::pin(Chunk(Some(Ok(bytes.clone())))),
        }))
    }

    async fn put_create(&self, key: &ObjectKey, body: Bytes) -> Result<PutOutcome, EvidenceError> {
        self.write(key, body, None)
    }

    async fn put_match(&self, key: &ObjectKey, expected: &ETag, body: Bytes) -> Result<PutOutcome, EvidenceError> {
        self.write(key, body, Some(expected))
    }

    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        let state = self.state.lock().unwrap();
        if state.unreachable || state.outage {
            return Err(EvidenceError::Unavailable(format!("the bucket did not answer for {}", key.0)));
        }
        Ok(state.objects.get(&key.0).map(|(bytes, version)| meta(&key.0, bytes, *version)))
    }

    async fn list_page(&self, prefix: &ObjectKey, _: Option<&str>) -> Result<ListPage, EvidenceError> {
        let state = self.state.lock().unwrap();
        let objects = state
            .objects
            .iter()
            .filter(|(key, _)| key.starts_with(&prefix.0))
            .map(|(key, (bytes, version))| meta(key, bytes, *version))
            .collect();
        Ok(ListPage { objects, continuation: None })
    }

    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        self.state.lock().unwrap().objects.remove(&key.0);
        Ok(())
    }
}

/// A fake that pushes this repository's `feature` branch with a valid
/// receipt and a countable report, against `store`.
fn bucket_fake(store: &Arc<MemoryStore>) -> Fake {
    let mut fake = Fake::new();
    fake.url = Some(THIS_REPOSITORY.to_owned());
    fake.store = EvidenceStore::Configured(Arc::clone(store) as Arc<dyn ObjectStore>);
    fake.valid_receipt = true;
    fake.gates.report = Some(("alpha-L1.xml", REPORT));
    fake
}

/// The JSON `--apply-to` was handed through `flag`.
fn applied(fake: &Fake, flag: &str) -> Value {
    serde_json::from_slice(&fake.applied[0][flag]).unwrap()
}

fn pending_bundles(fake: &Fake) -> Vec<PathBuf> {
    let directory = fake.evidence_root().join("pending-upload").join("rb");
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir() && !path.file_name().unwrap().to_string_lossy().starts_with('.'))
        .collect()
}

fn feature_digest() -> String {
    branch_digest(RepositoryContext::rusty_biscuit().repository_id, "feature")
}

fn advised(fake: &Fake, needle: &str) -> bool {
    fake.emitted.iter().any(|line| line.contains(needle))
}

// ---------------------------------------------------------------- notes --

#[rstest]
#[case::unconfigured(None)]
#[case::never_activated(Some(Arc::new(MemoryStore::default())))]
#[case::staged(Some(MemoryStore::with_state("notes")))]
fn notes_keeps_the_git_note_helpers_and_writes_nothing_to_the_bucket(#[case] store: Option<Arc<MemoryStore>>) {
    let mut fake = Fake::new();
    if let Some(store) = &store {
        fake.store = EvidenceStore::Configured(Arc::clone(store) as Arc<dyn ObjectStore>);
    }
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(fake.python_args("local_evidence.py verify").len(), 1);
    assert_eq!(fake.python_args("observation_notes.py publish-receipt").len(), 1);
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })));
    assert!(pending_bundles(&fake).is_empty());
    if let Some(store) = store {
        // One read of the cutover document is the whole of the bucket's part.
        assert_eq!(store.gets(), [cutover_key()]);
        assert!(store.writes().is_empty());
    }
}

// --------------------------------------------------------------- paused --

#[rstest]
#[case::stored(MemoryStore::with_state("paused"), "rb/control/cutover.json: test")]
#[case::unreadable(
    { let store = MemoryStore::with_state("r2"); store.set(|state| state.unreachable = true); store },
    "the cutover document cannot be read"
)]
fn paused_accepts_nothing_and_retains_a_bundle_without_uploading_it(
    #[case] store: Arc<MemoryStore>,
    #[case] why: &str,
) {
    let (outcome, fake) = push(bucket_fake(&store), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "Evidence reuse and publication are paused"), "{:#?}", fake.emitted);
    assert!(advised(&fake, why), "{:#?}", fake.emitted);
    // Nothing reused: no verifier ran, and --apply-to saw empty projections.
    assert!(fake.python_args("local_evidence.py verify").is_empty());
    assert_eq!(applied(&fake, "--accepted-cells"), json!([]));
    assert_eq!(applied(&fake, "--evidence-rejections"), json!([]));
    // Recorded locally, never uploaded, and no note was written.
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
    let bundles = pending_bundles(&fake);
    assert_eq!(bundles.len(), 1, "{bundles:?}");
    let report_dir = fake.evidence_root().join(HEAD).join("macos-latest");
    assert_eq!(
        outcome.validation,
        Some(Validation::Paused {
            environment: "macos-latest".to_owned(),
            report_dir: report_dir.clone(),
            bundle: bundles[0].clone(),
        })
    );
    assert!(report_dir.join("alpha-L1.xml").is_file());
    assert!(store.writes().is_empty());
    assert!(advised(&fake, "are retained locally as pending bundle"));
}

#[test]
fn an_unusable_store_configuration_reads_as_paused() {
    let mut fake = bucket_fake(&MemoryStore::with_state("r2"));
    fake.store = EvidenceStore::Invalid("EVIDENCE_R2_BUCKET is unset".to_owned());
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(advised(&fake, "EVIDENCE_R2_BUCKET is unset"), "{:#?}", fake.emitted);
    assert!(matches!(outcome.validation, Some(Validation::Paused { .. })));
}

// ------------------------------------------------------------------- r2 --

#[test]
fn r2_publishes_to_the_pushed_branch_and_a_later_push_reuses_it_through_apply_to() {
    let store = MemoryStore::with_state("r2");
    let (outcome, fake) = push(bucket_fake(&store), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let report_dir = fake.evidence_root().join(HEAD).join("macos-latest");
    assert_eq!(
        outcome.validation,
        Some(Validation::Published {
            environment: "macos-latest".to_owned(),
            cells: Some(1),
            report_dir,
        })
    );
    // Nothing touched the notes path, and the uploaded bundle is gone.
    assert!(fake.python_args("local_evidence.py verify").is_empty());
    assert!(fake.python_args("observation_notes.py publish-receipt").is_empty());
    assert!(pending_bundles(&fake).is_empty());
    assert_eq!(applied(&fake, "--accepted-cells"), json!([]));

    // Every record and revision is under the branch's digest; main is
    // never written.
    let branch = format!("rb/branches/{}/", feature_digest());
    let revisions = format!("rb/revisions/branches/{}/", feature_digest());
    let writes = store.writes();
    assert!(writes.iter().any(|key| key.starts_with(&branch)), "{writes:?}");
    assert!(writes.iter().any(|key| key.starts_with(&revisions)), "{writes:?}");
    assert!(
        writes
            .iter()
            .all(|key| key.starts_with(&branch) || key.starts_with(&revisions) || key.starts_with("rb/blobs/")),
        "{writes:?}"
    );

    let (outcome, fake) = push(bucket_fake(&store), "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    // Compact, newline-terminated: the bytes `verify --cells` printed.
    let raw = &fake.applied[0]["--accepted-cells"];
    assert!(raw.starts_with(b"[{\"") && raw.ends_with(b"}]\n"), "{}", String::from_utf8_lossy(raw));
    let accepted = applied(&fake, "--accepted-cells");
    let entries = accepted.as_array().expect("an array, as verify --cells printed");
    assert_eq!(entries.len(), 1, "{accepted}");
    assert_eq!(
        (&entries[0]["package"], &entries[0]["environment"], &entries[0]["gate"]),
        (&json!("alpha"), &json!("macos-latest"), &json!("L1"))
    );
    assert!(applied(&fake, "--evidence-rejections").is_array());
    assert!(advised(&fake, "covers 1 of the 1 planned cell(s)"), "{:#?}", fake.emitted);
}

#[test]
fn r2_withholds_a_push_to_main_and_writes_nothing() {
    let store = MemoryStore::with_state("r2");
    let (outcome, fake) = push(bucket_fake(&store), "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::MainDestination)));
    assert!(fake.python_args("local_evidence.py record-cells").is_empty());
    assert!(pending_bundles(&fake).is_empty());
    assert!(store.writes().is_empty());
    // A push to main reads main's scope only.
    let digest = feature_digest();
    assert!(store.gets().iter().all(|key| !key.contains(&digest)));
}

#[test]
fn r2_withholds_a_push_to_another_repository() {
    let store = MemoryStore::with_state("r2");
    let mut fake = bucket_fake(&store);
    fake.url = Some(ELSEWHERE.to_owned());
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::UnverifiedDestination)));
    assert!(pending_bundles(&fake).is_empty());
    assert!(store.writes().is_empty());
}

#[rstest]
#[case::bucket_refuses_writes(true, true, "RecordedLocally", 1)]
#[case::receipt_unreadable(false, false, "RecordFailed", 0)]
fn r2_publication_failures_are_advisory_and_keep_the_reports(
    #[case] refuse_writes: bool,
    #[case] valid_receipt: bool,
    #[case] expected: &str,
    #[case] bundles: usize,
) {
    let store = MemoryStore::with_state("r2");
    store.set(|state| state.refuse_writes = refuse_writes);
    let mut fake = bucket_fake(&store);
    fake.valid_receipt = valid_receipt;
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let validation = format!("{:?}", outcome.validation.unwrap());
    assert!(validation.starts_with(expected), "{validation}");
    assert_eq!(pending_bundles(&fake).len(), bundles);
    assert!(fake.evidence_root().join(HEAD).join("macos-latest").join("alpha-L1.xml").is_file());
    assert!(store.writes().is_empty());
}

#[test]
fn an_r2_outage_schedules_every_cell_and_local_constraints_still_refuse() {
    let store = MemoryStore::with_state("r2");
    store.set(|state| state.outage = true);
    let mut fake = bucket_fake(&store);
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", ""));
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 1, "{:#?}", outcome.diagnostics);
    assert!(matches!(blocked(&outcome), BlockReason::Constraint { .. }));
    assert!(advised(&fake, "Evidence could not be read from the bucket"), "{:#?}", fake.emitted);
    assert_eq!(applied(&fake, "--accepted-cells"), json!([]));
    assert!(fake.gate_calls().is_empty());
    assert!(store.writes().is_empty());
    assert!(!outcome.diagnostics.iter().any(|diagnostic| matches!(diagnostic, Diagnostic::Blocked(BlockReason::Review { .. }))));
}

#[test]
fn r2_reads_the_pushed_branch_scope_and_no_environment_note() {
    let store = MemoryStore::with_state("r2");
    let (_, fake) = push(bucket_fake(&store), "scope-only", None, &feature(HEAD));
    let gets = store.gets();
    assert!(gets.iter().any(|key| key.contains(&feature_digest())), "{gets:?}");
    assert!(gets.iter().any(|key| key.starts_with("rb/main/")), "{gets:?}");
    assert!(fake.python_args("local_evidence.py verify").is_empty());
}
