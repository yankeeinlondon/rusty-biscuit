//! L1: the pending store's durability and replay, and the protected host
//! configuration.
//!
//! Every interruption is scripted: a crash on disk is a directory or file
//! left as a dead writer would leave it, and a crash on the network is a
//! `MemoryStore` hook failing a call or losing its response. After each, the
//! test drops every handle, reopens the store from disk, and replays.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use evidence_client::canonical::{Json, load_strict};
use evidence_client::config::{self, Access, ConfigSource, READER_VARIABLES, WRITER_VARIABLES};
use evidence_client::contracts::{
    Attachment, Availability, CellIndex, CellRecord, CellRecordHeader, CollectionGroup, Document, ReferenceKind,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::pending::{self, AppendResult, BundleStatus, PendingStore, TargetState, evidence_dir};
use evidence_client::storage::append::{APPEND_ROUNDS, AppendOutcome};
use evidence_client::{EvidenceError, RepositoryContext, Scope};

use crate::common::memory::{Fault, MemoryStore, Op};
use crate::common::ready;
use crate::recording::{
    Dirs, Observed, cell, client, collection, dirs, id_of, observation, plain_plan, record, report_bytes, request,
};

const TREE: &str = crate::recording::TREE;

/// A run of two cells, `alpha` passing and `beta` failing, with both
/// reports in the run root, recorded under main.
fn two_cells(dirs: &Dirs) -> evidence_client::recording::Recorded {
    let (alpha, beta) = (report_bytes("alpha"), report_bytes("beta"));
    dirs.write("alpha-L1.xml", &alpha);
    dirs.write("beta-L1.xml", &beta);
    let observations = [observation(&Observed::new("alpha", "pass", &alpha)), observation(&Observed::new("beta", "fail", &beta))];
    record(dirs, &request(Scope::Main, plain_plan(&["alpha", "beta"]), collection(&observations), &dirs.run)).expect("recorded")
}

fn one_cell(dirs: &Dirs) -> evidence_client::recording::Recorded {
    let alpha = report_bytes("alpha");
    dirs.write("alpha-L1.xml", &alpha);
    let observations = [observation(&Observed::new("alpha", "pass", &alpha))];
    record(dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(&observations), &dirs.run)).expect("recorded")
}

fn indexed_evidence(store: &MemoryStore) -> BTreeMap<String, Vec<u8>> {
    let keys = Keys::new(&RepositoryContext::rusty_biscuit());
    store.keys().into_iter().filter_map(|key| {
        if key.starts_with("rb/blobs/") {
            return Some((key.clone(), store.bytes(&key).expect("present").to_vec()));
        }
        let coordinates = keys.parse_index(&evidence_client::storage::ObjectKey(key.clone()))?;
        let record = ready(evidence_client::recording::read_record(
            store, &keys, &coordinates.scope, &coordinates.cell, &coordinates.inputs,
        )).expect("valid indexed bytes").expect("indexed record");
        Some((key, record.to_canonical().expect("canonical record").into_bytes()))
    }).collect()
}

fn append(store: &Arc<MemoryStore>, bundle: &pending::PendingBundle) -> AppendResult {
    ready(client(store.clone()).append(bundle)).expect("append ran")
}

/// The indexed evidence and blobs from an uninterrupted publication of [`two_cells`].
fn uninterrupted() -> BTreeMap<String, Vec<u8>> {
    let dirs = dirs();
    let recorded = two_cells(&dirs);
    let store = Arc::new(MemoryStore::new());
    assert_eq!(append(&store, &recorded.bundle).status, BundleStatus::Published);
    indexed_evidence(&store)
}

/// Every record the bucket indexes holds each observation once.
fn assert_no_duplicates(store: &MemoryStore) {
    for key in store.keys().into_iter().filter(|key| key.starts_with("rb/main/")) {
        let index = CellIndex::load(&store.bytes(&key).expect("index")).expect("an index");
        let record = CellRecord::load(&store.bytes(&format!("rb/{}", index.revision)).expect("revision")).expect("a record");
        let ids: Vec<&str> = record.groups().iter().flat_map(|group| group.observations()).map(|observation| observation.id()).collect();
        let mut unique = ids.clone();
        unique.dedup();
        assert_eq!(ids.len(), 1, "{key}: {ids:?}");
        assert_eq!(unique, ids);
    }
}

/// Interrupts the first publication with `interrupt`, then drops every
/// handle and reopens the pending store. Replay must restore discoverable
/// evidence and remove the local bundle only when every target is acknowledged.
fn interrupted_then_replayed(interrupt: impl FnOnce(&MemoryStore)) -> AppendResult {
    let expected = uninterrupted();
    let dirs = dirs();
    let recorded = two_cells(&dirs);
    let store = Arc::new(MemoryStore::new());
    interrupt(&store);

    let first = append(&store, &recorded.bundle);
    let still_pending = dirs.store().bundle(recorded.bundle.id()).expect("readable");
    match first.status {
        BundleStatus::Published => assert!(still_pending.is_none(), "removed only once published: {first:?}"),
        BundleStatus::Retained => assert!(still_pending.is_some(), "kept after a failure: {first:?}"),
        BundleStatus::Busy => panic!("nothing else holds the bundle"),
    }
    drop(recorded);

    let reopened = dirs.store();
    let replayed = ready(pending::replay_all(&client(store.clone()), &reopened)).expect("listed");
    for (id, result) in &replayed {
        let result = result.as_ref().unwrap_or_else(|error| panic!("{id}: {error:?}"));
        assert_eq!(result.status, BundleStatus::Published, "{result:?}");
    }
    assert!(reopened.bundles().expect("listed").is_empty(), "nothing left pending");
    assert_eq!(indexed_evidence(&store), expected, "the indexed proof matches uninterrupted publication");
    assert_no_duplicates(&store);
    first
}

fn unavailable() -> Option<Fault> {
    Some(Fault::Fail(EvidenceError::Unavailable("connection reset".to_owned())))
}

fn failed_targets(result: &AppendResult) -> usize {
    result.targets.iter().filter(|target| matches!(target.state, TargetState::Failed(_))).count()
}

// --- Staging durability -------------------------------------------------------

#[test]
fn a_crash_before_the_staging_rename_leaves_no_bundle() {
    let dirs = dirs();
    let store = dirs.store();
    let staging = store.path().join(".staging-4242-0-0");
    std::fs::create_dir_all(staging.join("members")).expect("staging");
    std::fs::write(staging.join("members").join("a".repeat(64)), b"half a bundle").expect("member");

    let reopened = dirs.store();

    assert!(!staging.exists(), "an abandoned staging directory is removed on open");
    assert!(reopened.bundles().expect("listed").is_empty(), "no bundle is visible");
    let recorded = one_cell(&dirs);
    let directory = recorded.bundle.path();
    for file in ["manifest.json", "acknowledgments.json"] {
        assert!(directory.join(file).is_file(), "{file}");
    }
    for member in &recorded.bundle.manifest().members {
        recorded.bundle.member(member).expect("every member is complete");
    }
    assert!(recorded.bundle.acknowledgments().expect("state").acknowledged.is_empty());
}

#[test]
fn a_staging_directory_a_live_writer_holds_is_left_alone() {
    let dirs = dirs();
    let store = dirs.store();
    let staging = store.path().join(".staging-live");
    std::fs::create_dir(&staging).expect("staging");
    let lock = std::fs::File::create(store.path().join(".staging-live.lock")).expect("lock file");
    lock.try_lock().expect("this test is the live writer");

    dirs.store();

    assert!(staging.exists(), "another writer's staging directory survives an open");
}

#[test]
fn recording_the_same_run_twice_is_one_bundle() {
    let dirs = dirs();
    let first = one_cell(&dirs);
    let second = one_cell(&dirs);

    assert_eq!(first.bundle.id(), second.bundle.id());
    assert_eq!(dirs.store().bundles().expect("listed").len(), 1);
}

#[test]
fn different_bytes_under_a_bundle_id_are_an_integrity_error() {
    let dirs = dirs();
    let recorded = one_cell(&dirs);
    let report = recorded.bundle.manifest().members.iter().find(|member| member.sha256 == biscuit_hash::sha256_hash_bytes(&report_bytes("alpha"))).expect("the report member").clone();
    std::fs::write(recorded.bundle.path().join("members").join(&report.sha256), b"tampered").expect("tamper");

    let again = one_cell_result(&dirs);
    assert!(matches!(again, Err(EvidenceError::Integrity(_))), "{again:?}");
    let opened = dirs.store().bundle(recorded.bundle.id());
    assert!(matches!(opened, Err(EvidenceError::Integrity(_))), "{opened:?}");

    let dirs = self::dirs();
    let recorded = one_cell(&dirs);
    let manifest = recorded.bundle.path().join("manifest.json");
    let mut text = std::fs::read(&manifest).expect("manifest");
    text.push(b' ');
    std::fs::write(&manifest, text).expect("tamper");
    let opened = dirs.store().bundle(recorded.bundle.id());
    assert!(matches!(opened, Err(EvidenceError::Integrity(_))), "a manifest is the one its ID names: {opened:?}");
}

fn one_cell_result(dirs: &Dirs) -> Result<evidence_client::recording::Recorded, EvidenceError> {
    let alpha = report_bytes("alpha");
    let observations = [observation(&Observed::new("alpha", "pass", &alpha))];
    record(dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(&observations), &dirs.run))
}

#[test]
fn the_host_report_files_are_copied_never_moved() {
    let dirs = dirs();
    let recorded = one_cell(&dirs);
    let store = Arc::new(MemoryStore::new());
    append(&store, &recorded.bundle);
    assert_eq!(std::fs::read(dirs.run.join("alpha-L1.xml")).expect("still there"), report_bytes("alpha"));
}

// --- Replay at every acknowledgment boundary ----------------------------------

#[test]
fn replay_after_a_failure_following_the_blob_writes() {
    let first = interrupted_then_replayed(|store| store.hook(Op::PutCreate, "rb/revisions/", 1, |_| unavailable()));
    assert_eq!(failed_targets(&first), 1);
}

#[test]
fn replay_after_a_failure_following_the_revision_write() {
    let first = interrupted_then_replayed(|store| store.hook(Op::PutCreate, "rb/main/", 1, |_| unavailable()));
    assert_eq!(first.status, BundleStatus::Published, "a refused index write is retried by the append itself");
}

#[test]
fn replay_after_an_index_write_that_fails_every_round() {
    let first = interrupted_then_replayed(|store| {
        store.hook(Op::PutCreate, "rb/main/alpha/", APPEND_ROUNDS, |_| unavailable());
    });
    assert_eq!(failed_targets(&first), 1, "{first:?}");
}

#[test]
fn replay_after_an_index_write_whose_response_was_lost() {
    interrupted_then_replayed(|store| {
        store.hook(Op::PutCreate, "rb/main/", 1, |_| {
            Some(Fault::LoseResponse(EvidenceError::Unavailable("response lost".to_owned())))
        });
    });
}

#[test]
fn replay_after_a_failure_in_the_post_index_blob_check() {
    let first = interrupted_then_replayed(|store| store.hook(Op::Head, "rb/blobs/", 1, |_| unavailable()));
    assert_eq!(failed_targets(&first), 1);
}

#[test]
fn replay_after_a_crash_between_the_store_and_the_acknowledgment() {
    let expected = uninterrupted();
    let dirs = dirs();
    let recorded = two_cells(&dirs);
    let saved = tempfile::tempdir().expect("snapshot");
    copy_tree(recorded.bundle.path(), saved.path());
    let store = Arc::new(MemoryStore::new());
    assert_eq!(append(&store, &recorded.bundle).status, BundleStatus::Published);

    // The process died after the store acknowledged every write and before
    // any acknowledgment or removal reached the disk.
    copy_tree(saved.path(), recorded.bundle.path());
    let reopened = dirs.store();
    let replayed = ready(pending::replay_all(&client(store.clone()), &reopened)).expect("listed");

    let (_, result) = &replayed[0];
    let result = result.as_ref().expect("replayed");
    assert_eq!(result.status, BundleStatus::Published);
    assert!(result.targets.iter().all(|target| matches!(&target.state, TargetState::Appended(receipt) if receipt.outcome == AppendOutcome::AlreadyPresent)), "{result:?}");
    assert_eq!(indexed_evidence(&store), expected);
    assert_no_duplicates(&store);
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("readable") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copied");
        }
    }
}

#[test]
fn a_crash_between_acknowledgments_keeps_the_previous_state() {
    let expected = uninterrupted();
    let dirs = dirs();
    let recorded = two_cells(&dirs);
    let store = Arc::new(MemoryStore::new());
    store.hook(Op::PutCreate, "rb/revisions/main/beta/", 1, |_| unavailable());

    let first = append(&store, &recorded.bundle);
    assert_eq!(first.status, BundleStatus::Retained);
    let acknowledged = recorded.bundle.acknowledgments().expect("state");
    assert_eq!(acknowledged.acknowledged.len(), 1, "alpha alone was reconciled");
    // A writer of the next state died after creating its temporary file.
    std::fs::write(recorded.bundle.path().join(".acknowledgments.json.dead.tmp"), b"{\"kind\":").expect("torn");

    let reopened = dirs.store();
    let bundle = reopened.bundle(recorded.bundle.id()).expect("readable").expect("pending");
    assert_eq!(bundle.acknowledgments().expect("state"), acknowledged, "the previous complete state");
    let replayed = append(&store, &bundle);

    let states: Vec<(&str, bool)> = replayed
        .targets
        .iter()
        .map(|target| (target.cell.package.as_str(), matches!(target.state, TargetState::AlreadyAcknowledged)))
        .collect();
    assert_eq!(states, [("alpha", true), ("beta", false)], "an acknowledged target is not sent again");
    assert_eq!(replayed.status, BundleStatus::Published);
    assert_eq!(indexed_evidence(&store), expected);
}

#[test]
fn concurrent_replays_of_one_bundle_publish_it_once() {
    let dirs = dirs();
    let recorded = one_cell(&dirs);
    let store = Arc::new(MemoryStore::new());
    let second: Arc<Mutex<Option<AppendResult>>> = Arc::default();
    let (seen, bundle, inner) = (second.clone(), recorded.bundle.clone(), client(store.clone()));
    // While the first replay is writing, a second one starts on the same bundle.
    store.hook(Op::PutCreate, "rb/blobs/", 1, move |_| {
        *seen.lock().expect("lock") = Some(ready(inner.append(&bundle)).expect("the second replay ran"));
        None
    });

    let first = append(&store, &recorded.bundle);

    let second = second.lock().expect("lock").take().expect("the second replay ran during the first");
    assert_eq!(second.status, BundleStatus::Busy);
    assert!(second.targets.is_empty(), "a busy replay does nothing");
    assert_eq!(first.status, BundleStatus::Published);
    assert_eq!(store.count(Op::PutCreate), 3, "one blob, one revision, one index");
}

#[test]
fn a_merge_past_the_record_limit_keeps_the_bundle() {
    let dirs = dirs();
    let store = Arc::new(MemoryStore::new());
    let index = fill_alpha_index(&store);
    let before = store.bytes(&index).expect("index");
    let alpha = report_bytes("alpha");
    dirs.write("alpha-L1.xml", &alpha);
    // The filled record has less room left than one more run takes.
    let failing = observation(&Observed::new("alpha", "fail", &alpha));
    let recorded = record(&dirs, &request(Scope::Main, plain_plan(&["alpha"]), collection(&[failing]), &dirs.run)).expect("recorded");

    let result = append(&store, &recorded.bundle);

    assert_eq!(result.status, BundleStatus::Retained);
    let TargetState::Failed(error) = &result.targets[0].state else {
        panic!("{result:?}");
    };
    assert!(error.to_string().contains("record-too-large"), "{error}");
    assert_eq!(store.bytes(&index).expect("index"), before, "the index is left as it was");
    assert!(dirs.store().bundle(recorded.bundle.id()).expect("readable").is_some(), "the bundle stays pending");
}

/// Publishes a record at `alpha`'s tree key holding as many failing runs as
/// the record limit allows; returns the index key.
fn fill_alpha_index(store: &MemoryStore) -> String {
    let context = RepositoryContext::rusty_biscuit();
    let keys = Keys::new(&context);
    let inputs = InputDescriptor::Tree(ObjectId(TREE.to_owned()));
    let report = report_bytes("alpha");
    let build = |count: usize| {
        let mut groups = Vec::new();
        let mut attachments = Vec::new();
        for run in 0..count {
            let run = format!("filler{run}");
            let filler = observation(&Observed { run: &run, ..Observed::new("alpha", "fail", &report) });
            let bytes = collection(std::slice::from_ref(&filler));
            groups.push(CollectionGroup::from_original(&bytes, &[&id_of(&filler)]).expect("group"));
            attachments.push(Attachment {
                observation_id: id_of(&filler),
                reference_kind: ReferenceKind::Report,
                original_reference: "alpha-L1.xml".to_owned(),
                original_digest: biscuit_hash::sha256_hash_bytes(&report),
                availability: Availability::Unavailable { reason: "filler".to_owned() },
            });
        }
        let header = CellRecordHeader {
            repository_id: context.repository_id,
            scope: "main".to_owned(),
            cell: cell("alpha"),
            inputs: format!("tree-{TREE}"),
        };
        CellRecord::new(header, groups, Vec::new(), attachments)
    };
    let size = |count| build(count).expect("small").to_canonical().expect("canonical").len();
    let per_run = size(11) - size(10);
    let mut count = (evidence_client::contracts::RECORD_SIZE_LIMIT - size(1)) / per_run;
    let record = loop {
        match build(count) {
            Ok(record) => break record,
            Err(_) => count -= 1,
        }
    };
    let text = record.to_canonical().expect("canonical");
    let digest = biscuit_hash::sha256_hash_bytes(text.as_bytes());
    let revision = keys.revision(&Scope::Main, &cell("alpha"), &inputs, &digest).expect("revision");
    store.insert(&revision.0, text.clone().into_bytes());
    let index = CellIndex { revision: revision.0["rb/".len()..].to_owned(), sha256: digest, bytes: text.len() as u64 };
    let key = keys.cell_index(&Scope::Main, &cell("alpha"), &inputs).expect("index").0;
    store.insert(&key, index.to_canonical().expect("index").into_bytes());
    key
}

#[test]
fn a_blob_deleted_after_the_index_write_is_restored_from_staged_bytes() {
    let dirs = dirs();
    let recorded = one_cell(&dirs);
    let digest = biscuit_hash::sha256_hash_bytes(&report_bytes("alpha"));
    let blob = format!("rb/blobs/sha256/{digest}");
    let store = Arc::new(MemoryStore::new());
    let deleted = blob.clone();
    store.hook(Op::PutCreate, "rb/main/", 1, move |objects| {
        objects.remove(&deleted);
        None
    });

    let result = append(&store, &recorded.bundle);

    let TargetState::Appended(receipt) = &result.targets[0].state else {
        panic!("{result:?}");
    };
    assert_eq!(receipt.restored, [digest]);
    assert_eq!(store.bytes(&blob).expect("restored").to_vec(), report_bytes("alpha"));
    assert_eq!(result.status, BundleStatus::Published);
}

#[test]
fn the_evidence_directory_comes_from_an_injected_environment() {
    let home = Path::new(if cfg!(windows) { r"C:\Users\someone" } else { "/home/someone" });
    let custom = if cfg!(windows) { r"D:\evidence" } else { "/srv/evidence" };
    let unset = |_: &str| None;
    assert_eq!(evidence_dir(unset, Some(home)).expect("default"), home.join(".rusty-biscuit").join("ci-evidence"));
    let empty = |_: &str| Some(String::new());
    assert_eq!(evidence_dir(empty, Some(home)).expect("empty is unset"), home.join(".rusty-biscuit").join("ci-evidence"));
    let set = |name: &str| (name == "BISCUIT_CI_EVIDENCE_DIR").then(|| custom.to_owned());
    assert_eq!(evidence_dir(set, None).expect("set"), Path::new(custom));
    let relative = |_: &str| Some("evidence".to_owned());
    assert!(matches!(evidence_dir(relative, Some(home)), Err(EvidenceError::InvalidInput(_))));
    assert!(matches!(evidence_dir(unset, None), Err(EvidenceError::InvalidInput(_))));
    assert!(matches!(PendingStore::open(Path::new("evidence"), &RepositoryContext::rusty_biscuit()), Err(EvidenceError::InvalidInput(_))));
}

// --- Protected configuration ---------------------------------------------------

const SECRET: &str = "s3cr3t-value-never-printed";
const KEY_ID: &str = "key-id-never-printed";

fn config_text(access: &str) -> String {
    format!(
        r#"{{"access":"{access}","access_key_id":"{KEY_ID}","bucket":"rusty-biscuit-evidence","endpoint":"https://account.r2.cloudflarestorage.com","kind":"evidence_client_config","schema_version":1,"secret_access_key":"{SECRET}"}}"#
    )
}

/// An error names no configured value at all; a loaded configuration's
/// `Debug` may show the access key ID, which is an identifier, but never
/// the secret.
fn assert_secret_free(text: &str) {
    assert!(!text.contains(SECRET) && !text.contains(KEY_ID), "a configured value leaked: {text}");
}

fn assert_redacted(text: &str) {
    assert!(!text.contains(SECRET), "the secret leaked: {text}");
}

fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned())
}

#[test]
fn the_variable_families_name_a_writer_or_a_reader() {
    let values = ["https://account.r2.cloudflarestorage.com", "rusty-biscuit-evidence", KEY_ID, SECRET];
    let writer: Vec<(&str, &str)> = WRITER_VARIABLES.iter().copied().zip(values).collect();
    let reader: Vec<(&str, &str)> = READER_VARIABLES.iter().copied().zip(values).collect();

    let loaded = config::from_variables(env(&writer)).expect("valid").expect("set");
    assert_eq!((loaded.access, &loaded.source), (Access::ReadWrite, &ConfigSource::WriterVariables));
    assert_eq!(loaded.settings.secret_access_key, SECRET);
    assert_redacted(&format!("{loaded:?}"));
    let loaded = config::from_variables(env(&reader)).expect("valid").expect("set");
    assert_eq!((loaded.access, &loaded.source), (Access::ReadOnly, &ConfigSource::ReaderVariables));
    assert!(config::from_variables(env(&[])).expect("nothing set").is_none());

    let both: Vec<(&str, &str)> = writer.iter().chain(&reader).copied().collect();
    let mut partial = writer.clone();
    partial.remove(1);
    let mut empty_secret = writer.clone();
    empty_secret[3].1 = "";
    let mut plain_http = writer.clone();
    plain_http[0].1 = "http://account.r2.cloudflarestorage.com";
    let mut spaced_secret = writer.clone();
    spaced_secret[3].1 = "s3cr3t value never printed";
    type Refusal<'a> = (&'a str, Vec<(&'a str, &'a str)>, &'a str);
    let refused: [Refusal; 5] = [
        ("both families", both, "both"),
        ("a partial family", partial, "EVIDENCE_R2_BUCKET"),
        ("an empty secret", empty_secret, "EVIDENCE_R2_SECRET_ACCESS_KEY"),
        ("a plain-HTTP endpoint", plain_http, "EVIDENCE_R2_ENDPOINT"),
        ("a secret with a space", spaced_secret, "EVIDENCE_R2_SECRET_ACCESS_KEY"),
    ];
    for (name, pairs, named) in refused {
        let error = config::from_variables(env(&pairs)).expect_err(name);
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{name}: {error:?}");
        let text = format!("{error} {error:?}");
        assert!(text.contains(named), "{name}: {text}");
        assert_secret_free(&text);
        assert!(!text.contains("s3cr3t"), "{name}: {text}");
    }
}

#[test]
fn variables_outrank_the_host_file_and_an_absent_file_is_no_configuration() {
    let home = tempfile::tempdir().expect("home");
    assert!(config::load(env(&[]), Some(home.path())).expect("absent").is_none());
    let values = ["https://account.r2.cloudflarestorage.com", "rusty-biscuit-evidence", KEY_ID, SECRET];
    let reader: Vec<(&str, &str)> = READER_VARIABLES.iter().copied().zip(values).collect();
    let loaded = config::load(env(&reader), None).expect("valid").expect("set");
    assert_eq!(loaded.access, Access::ReadOnly);
    assert_eq!(
        config::config_path(home.path()),
        home.path().join(".rusty-biscuit").join("evidence-client").join("config.json")
    );
}

#[cfg(unix)]
fn private_file(home: &Path, text: &str, mode: u32) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = config::config_path(home);
    std::fs::create_dir_all(path.parent().expect("directory")).expect("directory");
    std::fs::write(&path, text).expect("written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("mode");
    path
}

#[cfg(unix)]
#[test]
fn a_host_file_readable_by_others_is_refused_and_an_owner_only_one_is_read() {
    let home = tempfile::tempdir().expect("home");
    let path = private_file(home.path(), &config_text("read-write"), 0o644);

    let error = config::load(env(&[]), Some(home.path())).expect_err("group and others can read it");
    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error:?}");
    assert!(error.to_string().contains("0644"), "{error}");
    assert_secret_free(&format!("{error} {error:?}"));

    private_file(home.path(), &config_text("read-write"), 0o600);
    assert!(config::from_file(&path).expect_err("hosts cannot hold writer configs").to_string().contains("/access"));
    private_file(home.path(), &config_text("read-only"), 0o600);
    let loaded = config::load(env(&[]), Some(home.path())).expect("private").expect("present");
    assert_eq!(loaded.access, Access::ReadOnly);
    assert_eq!(loaded.source, ConfigSource::HostFile(path.clone()));
    assert_eq!(loaded.settings.bucket, "rusty-biscuit-evidence");
    assert_redacted(&format!("{loaded:?}"));

    for mode in [0o640, 0o604, 0o620] {
        private_file(home.path(), &config_text("read-only"), mode);
        assert!(config::from_file(&path).is_err(), "{mode:o}");
    }
}

#[cfg(unix)]
fn writer_file(home: &Path, text: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let path = config::writer_path(home);
    std::fs::create_dir_all(path.parent().expect("directory")).expect("directory");
    std::fs::write(&path, text).expect("written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("mode");
}

#[cfg(unix)]
#[test]
fn a_host_writer_file_grants_direct_writes_and_never_a_protected_one() {
    let home = tempfile::tempdir().expect("home");
    let values = ["https://account.r2.cloudflarestorage.com", "rusty-biscuit-evidence", KEY_ID, SECRET];
    let text: String = WRITER_VARIABLES.iter().zip(values).map(|(name, value)| format!("{name}={value}\n")).collect();
    writer_file(home.path(), &text, 0o600);

    let direct = config::direct_writer(env(&[]), Some(home.path())).expect("this host's key");
    assert_eq!((direct.access, &direct.source), (Access::ReadWrite, &ConfigSource::WriterFile(config::writer_path(home.path()))));
    assert_redacted(&format!("{direct:?}"));
    assert_eq!(config::load(env(&[]), Some(home.path())).expect("valid").expect("present"), direct);
    assert!(config::writer(env(&[])).is_err(), "protected operations read no file");
    private_file(home.path(), &config_text("read-only"), 0o600);
    assert_eq!(config::load(env(&[]), Some(home.path())).expect("valid").expect("present").access, Access::ReadOnly, "readers use the lesser key");

    let missing_secret = text.lines().take(3).collect::<Vec<_>>().join("\n");
    for (text, mode, named) in [
        (text.as_str(), 0o644, "0644"),
        (missing_secret.as_str(), 0o600, "EVIDENCE_R2_SECRET_ACCESS_KEY"),
        (&format!("{text}{text}"), 0o600, "line 5"),
        (&format!("{text}OTHER={SECRET}\n"), 0o600, "line 5"),
        ("", 0o600, "holds no"),
    ] {
        writer_file(home.path(), text, mode);
        let error = config::direct_writer(env(&[]), Some(home.path())).expect_err(named);
        assert!(error.to_string().contains(named), "{named}: {error}");
        assert_secret_free(&format!("{error} {error:?}"));
    }
}

#[test]
fn a_host_without_a_writer_key_is_told_which_file_is_missing_and_where_to_get_it() {
    let home = tempfile::tempdir().expect("home");
    let error = config::direct_writer(env(&[]), Some(home.path())).expect_err("no key").to_string();
    for named in [&config::writer_path(home.path()).display().to_string(), "EVIDENCE_R2_*", "operations/secrets/writer.env", "Cloudflare"] {
        assert!(error.contains(named), "{named}: {error}");
    }
    let values = ["https://account.r2.cloudflarestorage.com", "rusty-biscuit-evidence", KEY_ID, SECRET];
    let reader: Vec<(&str, &str)> = READER_VARIABLES.iter().copied().zip(values).collect();
    let error = config::direct_writer(env(&reader), Some(home.path())).expect_err("a read-only job").to_string();
    assert!(error.contains("read-only"), "{error}");
}

#[cfg(unix)]
#[test]
fn a_host_file_behind_a_symbolic_link_or_not_a_file_is_refused() {
    let home = tempfile::tempdir().expect("home");
    let real = home.path().join("real.json");
    std::fs::write(&real, config_text("read-write")).expect("written");
    std::fs::set_permissions(&real, std::os::unix::fs::PermissionsExt::from_mode(0o600)).expect("mode");
    let path = config::config_path(home.path());
    std::fs::create_dir_all(path.parent().expect("directory")).expect("directory");
    std::os::unix::fs::symlink(&real, &path).expect("link");

    let error = config::from_file(&path).expect_err("a link");
    assert!(error.to_string().contains("symbolic link"), "{error}");

    std::fs::remove_file(&path).expect("unlinked");
    std::fs::create_dir(&path).expect("a directory in its place");
    let error = config::from_file(&path).expect_err("a directory");
    assert!(matches!(error, EvidenceError::InvalidInput(_) | EvidenceError::Unavailable(_)), "{error:?}");
}

#[cfg(unix)]
#[test]
fn an_invalid_host_file_never_quotes_its_secrets() {
    let home = tempfile::tempdir().expect("home");
    let cases = [
        config_text("read-write").replace(&format!("\"{SECRET}\""), &format!("\"{SECRET} x\"")),
        config_text("read-write").replace(&format!("\"{KEY_ID}\""), "7"),
        config_text("read-write").replace("\"https://", "\"http://"),
        config_text("everything"),
        config_text("read-write").replace("\"schema_version\":1", "\"schema_version\":2"),
    ];
    for text in cases {
        let path = private_file(home.path(), &text, 0o600);
        let error = config::from_file(&path).expect_err("invalid");
        assert!(matches!(error, EvidenceError::InvalidInput(_) | EvidenceError::IncompatibleVersion { .. }), "{error:?}");
        assert_secret_free(&format!("{error} {error:?}"));
    }
}

#[test]
fn drvfs_is_recognized_from_the_mount_table() {
    let table = concat!(
        "22 1 8:1 / / rw,relatime - ext4 /dev/sda1 rw\n",
        "90 22 0:62 / /mnt/c rw,noatime - 9p C:\\134 rw,aname=drvfs;path=C:\\;uid=1000;gid=1000\n",
        "91 22 0:63 / /mnt/d rw - drvfs D: rw\n",
        "92 22 0:64 / /mnt/share rw - 9p share rw,aname=other\n",
        "93 90 0:65 / /mnt/c/linux rw - ext4 /dev/sdb rw\n",
    )
    .as_bytes();
    let cases: [(&str, bool); 7] = [
        ("/home/me/.rusty-biscuit/evidence-client/config.json", false),
        ("/mnt/c/Users/me/config.json", true),
        ("/mnt/c", true),
        ("/mnt/d/config.json", true),
        ("/mnt/share/config.json", false),
        ("/mnt/c/linux/config.json", false),
        ("/mnt/cx/config.json", false),
    ];
    for (path, drvfs) in cases {
        assert_eq!(config::is_on_drvfs(table, path.as_bytes()).expect("parsed"), drvfs, "{path}");
    }
    assert!(config::is_on_drvfs(b"not a mountinfo line\n", b"/").is_err(), "a malformed line is never skipped");
}

#[cfg(windows)]
fn icacls(path: &Path, arguments: &[&str]) {
    assert!(try_icacls(path, arguments), "icacls {arguments:?} failed");
}

#[cfg(windows)]
fn try_icacls(path: &Path, arguments: &[&str]) -> bool {
    std::process::Command::new("icacls").arg(path).args(arguments).output().expect("icacls runs").status.success()
}

#[cfg(windows)]
fn current_sid() -> String {
    let output = std::process::Command::new("whoami").args(["/user", "/fo", "csv", "/nh"]).output().expect("whoami runs");
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim().rsplit(',').next().expect("a SID column").trim_matches('"').to_owned()
}

#[cfg(windows)]
#[test]
fn a_host_file_whose_acl_reaches_beyond_the_owner_is_refused() {
    let home = tempfile::tempdir().expect("home");
    let path = config::config_path(home.path());
    std::fs::create_dir_all(path.parent().expect("directory")).expect("directory");
    std::fs::write(&path, config_text("read-only")).expect("written");
    let user = format!("*{}", current_sid());
    icacls(&path, &["/inheritance:r", "/grant:r", &format!("{user}:(F)"), "*S-1-5-18:(F)", "*S-1-5-32-544:(F)"]);
    // An elevated process's new file is owned by Administrators.
    icacls(&path, &["/setowner", &user]);

    let loaded = config::from_file(&path).expect("owner, SYSTEM, and Administrators only").expect("present");
    assert_eq!(loaded.access, Access::ReadOnly);

    // Only an elevated process may give a file to Administrators; elsewhere
    // the owner stays the user and this refusal goes unexercised.
    if try_icacls(&path, &["/setowner", "*S-1-5-32-544"]) {
        let error = config::from_file(&path).expect_err("owned by Administrators");
        assert!(error.to_string().contains("is owned by S-1-5-32-544"), "{error}");
        icacls(&path, &["/setowner", &user]);
    }

    icacls(&path, &["/grant", "*S-1-1-0:(R)"]);
    let error = config::from_file(&path).expect_err("Everyone may read it");
    assert!(error.to_string().contains("S-1-1-0"), "{error}");
    assert_secret_free(&format!("{error} {error:?}"));

    icacls(&path, &["/remove:g", "*S-1-1-0", "/grant", "*S-1-5-32-545:(R)"]);
    assert!(config::from_file(&path).is_err(), "the Users group is refused too");
}

/// The default bundle layout is what `docs/recording.md` documents.
#[test]
fn a_bundle_sits_under_pending_upload_and_its_segment() {
    let dirs = dirs();
    let recorded = one_cell(&dirs);
    let expected = dirs.evidence.join("pending-upload").join("rb").join(recorded.bundle.id());
    assert_eq!(recorded.bundle.path(), expected);
    let manifest = std::fs::read(expected.join("manifest.json")).expect("manifest");
    assert_eq!(biscuit_hash::sha256_hash_bytes(&manifest), recorded.bundle.id(), "the ID is the manifest's digest");
    let loaded = load_strict(&manifest, 1 << 20).expect("strict JSON");
    assert_eq!(loaded.as_object().and_then(|object| object.get("kind")).and_then(Json::as_str), Some("pending_bundle"));
}
