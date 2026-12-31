//! Locally retained bundles awaiting upload, and their replay.
//!
//! A bundle is persisted before any byte is sent, so an interrupted upload is
//! resumed from local bytes rather than reconstructed, and a failed upload
//! never deletes local proof. The layout, lifecycle, and crash guarantees are
//! in `evidence-client/docs/recording.md`.
//!
//! ```text
//! <evidence dir>/pending-upload/<segment>/
//!   <bundle-id>/                 one complete bundle (never partially visible)
//!     manifest.json              pending_bundle; its canonical SHA-256 is <bundle-id>
//!     acknowledgments.json       pending_acknowledgments; replaced atomically
//!     members/<sha256>           every staged byte, named by its digest
//!   <bundle-id>.lock             held while a replay publishes the bundle
//!   .staging-<nonce>/            a bundle being written; renamed into place
//!   .removing-<nonce>/           a published bundle being deleted
//! ```

mod manifest;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use bytes::Bytes;

pub use manifest::{
    Acknowledgment, Acknowledgments, BundleTarget, MemberRef, PendingManifest, SourceContext,
};

use crate::contracts::{Availability, CONTROL_DOCUMENT_LIMIT, CellRecord, Document, MEMBER_LIMIT, RECORD_SIZE_LIMIT};
use crate::error::EvidenceError;
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope, encode_segment};
use crate::storage::ObjectKey;
use crate::storage::ObjectStore;
use crate::storage::append::{AppendReceipt, BlobSource, append_record};

/// The variable naming the evidence directory, as the hooks and rigs set it.
pub const EVIDENCE_DIR_VARIABLE: &str = "BISCUIT_CI_EVIDENCE_DIR";

const PENDING_DIRECTORY: &str = "pending-upload";
const MANIFEST: &str = "manifest.json";
const ACKNOWLEDGMENTS: &str = "acknowledgments.json";
const MEMBERS: &str = "members";
const STAGING_PREFIX: &str = ".staging-";
const REMOVING_PREFIX: &str = ".removing-";

/// `${BISCUIT_CI_EVIDENCE_DIR:-<home>/.rusty-biscuit/ci-evidence}`, from an
/// injected environment lookup and home directory.
///
/// As with the shell's `:-`, an empty variable counts as unset.
///
/// # Errors
///
/// `InvalidInput` for a relative directory (it would depend on the current
/// directory) or when the default is needed and there is no home.
pub fn evidence_dir(
    env: impl Fn(&str) -> Option<String>,
    home: Option<&Path>,
) -> Result<PathBuf, EvidenceError> {
    let directory = match env(EVIDENCE_DIR_VARIABLE).filter(|value| !value.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => match home {
            Some(home) => home.join(".rusty-biscuit").join("ci-evidence"),
            None => {
                return Err(EvidenceError::InvalidInput(format!(
                    "{EVIDENCE_DIR_VARIABLE} is unset and there is no home directory for its default"
                )));
            }
        },
    };
    if directory.is_absolute() {
        Ok(directory)
    } else {
        Err(EvidenceError::InvalidInput(format!(
            "the evidence directory {} is not absolute",
            directory.display()
        )))
    }
}

/// `main`, `prs/{number}`, or `branches/{digest}`: the scope as key prefixes
/// and record headers spell it.
pub(crate) fn scope_text(scope: &Scope) -> String {
    match scope {
        Scope::Main => "main".to_owned(),
        Scope::PullRequest(number) => format!("prs/{number}"),
        Scope::Branch { digest } => format!("branches/{digest}"),
    }
}

fn parse_scope(text: &str) -> Option<Scope> {
    if !manifest::is_scope(text) {
        return None;
    }
    if text == "main" {
        return Some(Scope::Main);
    }
    if let Some(number) = text.strip_prefix("prs/") {
        return number.parse().ok().map(Scope::PullRequest);
    }
    text.strip_prefix("branches/").map(|digest| Scope::Branch { digest: digest.to_owned() })
}

fn disk(path: &Path, error: io::Error) -> EvidenceError {
    EvidenceError::Unavailable(format!("the pending store at {}: {error}", path.display()))
}

fn integrity(path: &Path, detail: impl std::fmt::Display) -> EvidenceError {
    EvidenceError::Integrity(format!("{}: {detail}", path.display()))
}

/// A name no other writer of this process or another uses at the same time.
fn nonce() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_nanos());
    format!("{}-{nanos}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// Writes a new file and, when `flush` is set, flushes it to stable storage
/// before returning.
fn write_durable(flush: bool, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    if flush { file.sync_all() } else { Ok(()) }
}

/// Flushes a directory's entries, so a rename or creation inside it survives
/// a crash.
fn sync_dir(flush: bool, path: &Path) -> io::Result<()> {
    if !flush {
        return Ok(());
    }
    #[cfg(unix)]
    {
        File::open(path)?.sync_all()
    }
    // Windows cannot flush a directory handle opened read-only, and NTFS
    // journals the metadata of a completed rename; there is nothing to flush.
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// An advisory lock on a lock file, released when dropped. Replay is
/// idempotent, so the lock only keeps two replays from doing the same work;
/// correctness never depends on it.
struct Lock {
    _file: File,
}

/// `None` when another process (or another handle in this one) holds it.
fn try_lock(path: &Path) -> Result<Option<Lock>, EvidenceError> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|error| disk(path, error))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Lock { _file: file })),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(disk(path, error)),
    }
}

fn is_bundle_id(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The pending bundles of one repository segment, rooted at an explicit
/// evidence directory.
#[derive(Debug, Clone)]
pub struct PendingStore {
    directory: PathBuf,
    segment: String,
    flush: bool,
    /// Whether a publish records each target's acknowledgment on disk.
    acknowledge: bool,
}

impl PendingStore {
    /// Opens (creating it when absent) `<evidence_dir>/pending-upload/<segment>/`
    /// and removes what an interrupted writer left behind: staging and
    /// removal directories no live writer holds.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for a relative `evidence_dir`; `Unavailable` when the
    /// directory cannot be created or read.
    pub fn open(evidence_dir: &Path, context: &RepositoryContext) -> Result<Self, EvidenceError> {
        Self::open_with(evidence_dir, context, true, true)
    }

    /// [`PendingStore::open`] without flushes to stable storage. A test that
    /// stages many bundles for something other than their durability would
    /// otherwise spend most of its time in macOS's full drive flushes.
    ///
    /// # Errors
    ///
    /// As [`PendingStore::open`].
    #[cfg(feature = "test-fixtures")]
    pub fn open_unflushed(evidence_dir: &Path, context: &RepositoryContext) -> Result<Self, EvidenceError> {
        Self::open_with(evidence_dir, context, false, true)
    }

    /// [`PendingStore::open_unflushed`] that also records no acknowledgment
    /// on disk: a publish reports each target's receipt only in its result,
    /// so a bundle it retains republishes every target next time. For a test
    /// whose subject is what an uninterrupted import or publish writes to the
    /// bucket, not staging's crash recovery: each recorded acknowledgment is
    /// a new file, which a Windows host with real-time scanning inspects.
    ///
    /// # Errors
    ///
    /// As [`PendingStore::open`].
    #[cfg(feature = "test-fixtures")]
    pub fn open_unrecoverable(evidence_dir: &Path, context: &RepositoryContext) -> Result<Self, EvidenceError> {
        Self::open_with(evidence_dir, context, false, false)
    }

    fn open_with(
        evidence_dir: &Path,
        context: &RepositoryContext,
        flush: bool,
        acknowledge: bool,
    ) -> Result<Self, EvidenceError> {
        if !evidence_dir.is_absolute() {
            return Err(EvidenceError::InvalidInput(format!(
                "the evidence directory {} is not absolute",
                evidence_dir.display()
            )));
        }
        let directory = evidence_dir.join(PENDING_DIRECTORY).join(encode_segment(&context.segment)?);
        fs::create_dir_all(&directory).map_err(|error| disk(&directory, error))?;
        let store = Self { directory, segment: context.segment.clone(), flush, acknowledge };
        store.clean()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.directory
    }

    fn clean(&self) -> Result<(), EvidenceError> {
        let entries = fs::read_dir(&self.directory).map_err(|error| disk(&self.directory, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| disk(&self.directory, error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if name.ends_with(".lock") {
                continue;
            }
            if name.starts_with(STAGING_PREFIX) {
                // A live writer holds its staging lock until the rename.
                let lock = self.directory.join(format!("{name}.lock"));
                if let Some(held) = try_lock(&lock)? {
                    fs::remove_dir_all(&path).or_else(ignore_absent).map_err(|error| disk(&path, error))?;
                    drop(held);
                    fs::remove_file(&lock).or_else(ignore_absent).map_err(|error| disk(&lock, error))?;
                }
            } else if name.starts_with(REMOVING_PREFIX) {
                // Renamed out of the bundle namespace before deletion began,
                // so no reader can mistake it for a bundle.
                fs::remove_dir_all(&path).or_else(ignore_absent).map_err(|error| disk(&path, error))?;
            }
        }
        Ok(())
    }

    /// Every complete bundle, by ID.
    ///
    /// # Errors
    ///
    /// `Unavailable` when the directory cannot be read; `Integrity` or
    /// `Malformed` for a bundle whose files are not what its ID names.
    pub fn bundles(&self) -> Result<Vec<PendingBundle>, EvidenceError> {
        Ok(self.bundles_with_acknowledgments()?.into_iter().map(|(bundle, _)| bundle).collect())
    }

    /// [`Self::bundles`], each with its [`PendingBundle::acknowledgments`]
    /// from the same read of the bundle.
    ///
    /// # Errors
    ///
    /// As [`Self::bundles`].
    pub(crate) fn bundles_with_acknowledgments(&self) -> Result<Vec<(PendingBundle, Acknowledgments)>, EvidenceError> {
        let mut ids = Vec::new();
        let entries = fs::read_dir(&self.directory).map_err(|error| disk(&self.directory, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| disk(&self.directory, error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_bundle_id(&name) && entry.path().is_dir() {
                ids.push(name);
            }
        }
        ids.sort();
        let mut bundles = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(loaded) = self.bundle_with_acknowledgments(&id)? {
                bundles.push(loaded);
            }
        }
        Ok(bundles)
    }

    /// The bundle `id`, or `None` when it is not (or no longer) pending.
    ///
    /// # Errors
    ///
    /// As [`Self::bundles`], for this bundle.
    pub fn bundle(&self, id: &str) -> Result<Option<PendingBundle>, EvidenceError> {
        Ok(self.bundle_with_acknowledgments(id)?.map(|(bundle, _)| bundle))
    }

    /// [`Self::bundle`] and its [`PendingBundle::acknowledgments`] from one
    /// read of the bundle, which verifies every member.
    ///
    /// # Errors
    ///
    /// As [`Self::bundle`].
    pub(crate) fn bundle_with_acknowledgments(
        &self,
        id: &str,
    ) -> Result<Option<(PendingBundle, Acknowledgments)>, EvidenceError> {
        if !is_bundle_id(id) {
            return Err(EvidenceError::InvalidInput(format!("{id:?} is not a bundle ID")));
        }
        let handle = self.handle(id);
        Ok(handle
            .load()?
            .map(|(manifest, acknowledgments)| (PendingBundle { manifest: Some(manifest), ..handle }, acknowledgments)))
    }

    fn handle(&self, id: &str) -> PendingBundle {
        PendingBundle {
            id: id.to_owned(),
            directory: self.directory.join(id),
            lock: self.directory.join(format!("{id}.lock")),
            manifest: None,
            flush: self.flush,
            acknowledge: self.acknowledge,
        }
    }

    /// Persists `manifest` and its `members` as one bundle, durably, before
    /// anything is sent. Staging the same run again returns the existing
    /// bundle; nothing is rewritten.
    ///
    /// The bundle is written in a staging directory, flushed, and renamed
    /// into place, so a crash leaves either no bundle or a complete one.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when `members` are not exactly the manifest's, a
    /// record does not match its target, or the manifest is for another
    /// repository segment; `Integrity` when different bytes already sit
    /// under this bundle's ID; `Unavailable` for a disk failure.
    pub fn stage(&self, manifest: PendingManifest, members: &[Vec<u8>]) -> Result<PendingBundle, EvidenceError> {
        if manifest.segment != self.segment {
            return Err(EvidenceError::InvalidInput(format!(
                "the bundle is for repository segment {}, and this store holds {}",
                manifest.segment, self.segment
            )));
        }
        let text = manifest.to_canonical().map_err(|error| error.into_input_error("the pending bundle"))?;
        let mut by_digest: BTreeMap<String, &[u8]> = BTreeMap::new();
        let mut listed: BTreeMap<String, MemberRef> = BTreeMap::new();
        for member in members {
            let reference = MemberRef::of(member);
            by_digest.insert(reference.sha256.clone(), member);
            listed.insert(reference.sha256.clone(), reference);
        }
        let listed: Vec<MemberRef> = listed.into_values().collect();
        if listed != manifest.members {
            return Err(EvidenceError::InvalidInput(
                "the staged members are not exactly the ones the bundle manifest lists".to_owned(),
            ));
        }
        verify_records(&manifest, |member| Ok(by_digest[&member.sha256].to_vec()))
            .map_err(|error| match error {
                EvidenceError::Integrity(detail) | EvidenceError::Malformed { reason: detail, .. } => {
                    EvidenceError::InvalidInput(detail)
                }
                other => other,
            })?;
        let id = biscuit_hash::sha256_hash_bytes(text.as_bytes());
        let handle = self.handle(&id);
        if let Some(existing) = self.existing(&handle, &text)? {
            return Ok(existing);
        }

        let staging_name = format!("{STAGING_PREFIX}{}", nonce());
        let staging = self.directory.join(&staging_name);
        let staging_lock = self.directory.join(format!("{staging_name}.lock"));
        let held = try_lock(&staging_lock)?;
        let written = (|| -> io::Result<()> {
            fs::create_dir(&staging)?;
            let members_dir = staging.join(MEMBERS);
            fs::create_dir(&members_dir)?;
            for (digest, member) in &by_digest {
                write_durable(self.flush, &members_dir.join(digest), member)?;
            }
            sync_dir(self.flush, &members_dir)?;
            write_durable(self.flush, &staging.join(MANIFEST), text.as_bytes())?;
            let empty = Acknowledgments { bundle: id.clone(), acknowledged: Vec::new() };
            let empty = empty.to_canonical().map_err(io::Error::other)?;
            write_durable(self.flush, &staging.join(ACKNOWLEDGMENTS), empty.as_bytes())?;
            sync_dir(self.flush, &staging)
        })();
        let renamed = written.and_then(|()| fs::rename(&staging, &handle.directory));
        let result = match renamed {
            Ok(()) => sync_dir(self.flush, &self.directory).map(|()| true).map_err(|error| disk(&self.directory, error)),
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                // Another writer may have staged the same bundle first.
                if handle.directory.exists() {
                    Ok(false)
                } else {
                    Err(disk(&staging, error))
                }
            }
        };
        drop(held);
        let _ = fs::remove_file(&staging_lock);
        // The bytes this call renamed into place are the ones verified above,
        // and every publication rereads and reverifies them under the lock;
        // only another writer's bundle is read back here.
        if result? {
            return Ok(PendingBundle { manifest: Some(manifest), ..handle });
        }
        match self.existing(&handle, &text)? {
            Some(bundle) => Ok(bundle),
            None => Err(disk(&handle.directory, io::Error::other("the staged bundle vanished"))),
        }
    }

    /// The bundle already under `handle`'s ID, verified; `Integrity` when its
    /// bytes are not `text`'s.
    fn existing(&self, handle: &PendingBundle, text: &str) -> Result<Option<PendingBundle>, EvidenceError> {
        if !handle.directory.exists() {
            return Ok(None);
        }
        let manifest_path = handle.directory.join(MANIFEST);
        let found = fs::read(&manifest_path).map_err(|error| disk(&manifest_path, error))?;
        if found != text.as_bytes() {
            return Err(integrity(&handle.directory, "holds a different manifest under this bundle ID"));
        }
        match handle.load()? {
            Some((manifest, _)) => Ok(Some(PendingBundle { manifest: Some(manifest), ..handle.clone() })),
            None => Ok(None),
        }
    }
}

fn ignore_absent(error: io::Error) -> io::Result<()> {
    if error.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(error) }
}

/// Checks every target's record member against the manifest: it loads as a
/// cell record of the manifest's repository, scope, cell, and inputs; its
/// groups come from the manifest's collection; and every blob an available
/// attachment cites is a member.
fn verify_records(
    manifest: &PendingManifest,
    member: impl Fn(&MemberRef) -> Result<Vec<u8>, EvidenceError>,
) -> Result<Vec<CellRecord>, EvidenceError> {
    let mut records = Vec::with_capacity(manifest.targets.len());
    for target in &manifest.targets {
        let place = format!(
            "the record of {}/{}/{} at {}",
            target.cell.package, target.cell.environment, target.cell.gate, target.inputs
        );
        if target.record.bytes > RECORD_SIZE_LIMIT as u64 {
            return Err(EvidenceError::Integrity(format!("{place} is over the record size limit")));
        }
        let record = CellRecord::load(&member(&target.record)?)
            .map_err(|error| error.into_stored_error(&place))?;
        let header = record.header();
        if header.repository_id != manifest.repository_id
            || header.scope != manifest.scope
            || header.cell != target.cell
            || header.inputs != target.inputs
        {
            return Err(EvidenceError::Integrity(format!(
                "{place} describes another repository, scope, cell, or input key"
            )));
        }
        if record.groups().iter().any(|group| group.collection_sha256() != manifest.collection.sha256) {
            return Err(EvidenceError::Integrity(format!("{place} retains a collection other than the bundle's")));
        }
        for attachment in record.attachments() {
            if let Availability::Available(blob) = &attachment.availability {
                let staged = MemberRef { sha256: blob.sha256.clone(), bytes: blob.bytes };
                if manifest.member(&blob.sha256) != Some(&staged) {
                    return Err(EvidenceError::Integrity(format!(
                        "{place} cites blob {}, which the bundle does not hold",
                        blob.sha256
                    )));
                }
            }
        }
        records.push(record);
    }
    Ok(records)
}

/// The index key of every target, as the bundle's own segment spells it.
fn target_indexes(manifest: &PendingManifest) -> Result<Vec<String>, EvidenceError> {
    let unreadable = || EvidenceError::Integrity("a pending manifest names an unreadable scope or input key".to_owned());
    let keys = Keys::new(&RepositoryContext {
        segment: manifest.segment.clone(),
        repository_id: manifest.repository_id,
        full_name: String::new(),
    });
    let scope = parse_scope(&manifest.scope).ok_or_else(unreadable)?;
    manifest
        .targets
        .iter()
        .map(|target| {
            let inputs = InputDescriptor::parse(&target.inputs).ok_or_else(unreadable)?;
            Ok(keys.cell_index(&scope, &target.cell, &inputs)?.0)
        })
        .collect()
}

/// One complete, staged bundle.
///
/// A handle names the bundle by its directory and ID; every operation that
/// publishes rereads and reverifies the bundle from disk under its lock,
/// so a handle that outlived the bundle's publication does nothing.
#[derive(Debug, Clone)]
pub struct PendingBundle {
    id: String,
    directory: PathBuf,
    lock: PathBuf,
    manifest: Option<PendingManifest>,
    flush: bool,
    acknowledge: bool,
}

impl PendingBundle {
    /// The SHA-256 of the canonical manifest.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn path(&self) -> &Path {
        &self.directory
    }

    /// The manifest as verified when this handle was made.
    pub fn manifest(&self) -> &PendingManifest {
        self.manifest.as_ref().expect("a handle given out carries its verified manifest")
    }

    /// The staged record of `target`, verified against its member digest.
    ///
    /// # Errors
    ///
    /// `Integrity` when the member is missing or differs from its digest,
    /// `Malformed` when it is not a valid record.
    pub fn record(&self, target: &BundleTarget) -> Result<CellRecord, EvidenceError> {
        let bytes = self.member(&target.record)?;
        CellRecord::load(&bytes).map_err(|error| error.into_stored_error(&self.directory.display().to_string()))
    }

    /// The bytes of staged member `member`, verified against its digest.
    ///
    /// # Errors
    ///
    /// `Integrity` when the member is missing or differs from its digest.
    pub fn member(&self, member: &MemberRef) -> Result<Vec<u8>, EvidenceError> {
        if member.sha256.len() != 64
            || !member.sha256.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            || member.bytes > MEMBER_LIMIT as u64
        {
            return Err(EvidenceError::InvalidInput("a staged member needs a SHA-256 digest and bounded byte count".to_owned()));
        }
        let path = self.directory.join(MEMBERS).join(&member.sha256);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(integrity(&path, "a staged member is missing"));
            }
            Err(error) => return Err(disk(&path, error)),
        };
        let metadata = file.metadata().map_err(|error| disk(&path, error))?;
        if !metadata.is_file() || metadata.len() != member.bytes {
            return Err(integrity(&path, "a staged member differs from its declared size"));
        }
        let mut bytes = Vec::new();
        file.take(member.bytes + 1).read_to_end(&mut bytes).map_err(|error| disk(&path, error))?;
        if MemberRef::of(&bytes) != *member {
            return Err(integrity(&path, "a staged member differs from its digest"));
        }
        Ok(bytes)
    }

    /// The acknowledgment state as it is on disk now.
    ///
    /// # Errors
    ///
    /// As [`PendingStore::bundle`].
    pub fn acknowledgments(&self) -> Result<Acknowledgments, EvidenceError> {
        match self.load()? {
            Some((_, acknowledgments)) => Ok(acknowledgments),
            None => Ok(Acknowledgments { bundle: self.id.clone(), acknowledged: Vec::new() }),
        }
    }

    /// Reads and verifies the bundle's files; `None` when the bundle is gone.
    fn load(&self) -> Result<Option<(PendingManifest, Acknowledgments)>, EvidenceError> {
        let manifest_path = self.directory.join(MANIFEST);
        let text = match read_bounded(&manifest_path)? {
            Some(text) => text,
            None if !self.directory.exists() => return Ok(None),
            None => return Err(integrity(&manifest_path, "the bundle has no manifest")),
        };
        if biscuit_hash::sha256_hash_bytes(&text) != self.id {
            return Err(integrity(&manifest_path, "the manifest is not the one the bundle ID names"));
        }
        let manifest = PendingManifest::load(&text)
            .map_err(|error| error.into_stored_error(&manifest_path.display().to_string()))?;
        // Each member is read and verified once: records are members too, and
        // an import loads every bundle several times.
        let wanted: BTreeSet<&MemberRef> = manifest.targets.iter().map(|target| &target.record).collect();
        let mut records: BTreeMap<&MemberRef, Vec<u8>> = BTreeMap::new();
        for member in &manifest.members {
            let bytes = self.member(member)?;
            if wanted.contains(member) {
                records.insert(member, bytes);
            }
        }
        verify_records(&manifest, |member| match records.get(member) {
            Some(bytes) => Ok(bytes.clone()),
            None => self.member(member),
        })?;
        let acknowledgments_path = self.directory.join(ACKNOWLEDGMENTS);
        let Some(bytes) = read_bounded(&acknowledgments_path)? else {
            return Err(integrity(&acknowledgments_path, "the bundle has no acknowledgment state"));
        };
        let acknowledgments = Acknowledgments::load(&bytes)
            .map_err(|error| error.into_stored_error(&acknowledgments_path.display().to_string()))?;
        if acknowledgments.bundle != self.id {
            return Err(integrity(&acknowledgments_path, "the acknowledgment state belongs to another bundle"));
        }
        let indexes = target_indexes(&manifest)?;
        if let Some(stray) = acknowledgments.acknowledged.iter().find(|known| !indexes.contains(&known.index)) {
            return Err(integrity(
                &acknowledgments_path,
                format_args!("acknowledges {}, which is not a target of the bundle", stray.index),
            ));
        }
        Ok(Some((manifest, acknowledgments)))
    }

    /// Replaces the acknowledgment state: a new file, flushed, renamed over
    /// the old one, and the directory flushed. A crash at any point leaves
    /// either the previous state or this one.
    fn write_acknowledgments(&self, acknowledgments: &Acknowledgments) -> Result<(), EvidenceError> {
        let text = acknowledgments.to_canonical().map_err(|error| error.into_input_error("acknowledgments"))?;
        let temporary = self.directory.join(format!(".{ACKNOWLEDGMENTS}.{}.tmp", nonce()));
        let target = self.directory.join(ACKNOWLEDGMENTS);
        write_durable(self.flush, &temporary, text.as_bytes())
            .and_then(|()| fs::rename(&temporary, &target))
            .and_then(|()| sync_dir(self.flush, &self.directory))
            .map_err(|error| {
                let _ = fs::remove_file(&temporary);
                disk(&target, error)
            })
    }

    /// Takes the bundle out of the bundle namespace with one rename, then
    /// deletes it; a crash part-way leaves a `.removing-` directory that the
    /// next open deletes, never a damaged bundle.
    fn remove(&self) -> Result<(), EvidenceError> {
        let parent = self.directory.parent().unwrap_or(&self.directory);
        let removing = parent.join(format!("{REMOVING_PREFIX}{}", nonce()));
        fs::rename(&self.directory, &removing).map_err(|error| disk(&self.directory, error))?;
        sync_dir(self.flush, parent).map_err(|error| disk(parent, error))?;
        fs::remove_dir_all(&removing).map_err(|error| disk(&removing, error))
    }
}

fn read_bounded(path: &Path) -> Result<Option<Vec<u8>>, EvidenceError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.len() > CONTROL_DOCUMENT_LIMIT as u64 => {
            Err(integrity(path, format_args!("is over the {CONTROL_DOCUMENT_LIMIT}-byte limit")))
        }
        Ok(_) => fs::read(path).map(Some).map_err(|error| disk(path, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(disk(path, error)),
    }
}

/// The staged bytes of a bundle, as the append protocol asks for them.
struct StagedBlobs<'a> {
    bundle: &'a PendingBundle,
    manifest: &'a PendingManifest,
}

#[async_trait]
impl BlobSource for StagedBlobs<'_> {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        match self.manifest.member(sha256) {
            Some(member) => Ok(Some(Bytes::from(self.bundle.member(member)?))),
            None => Ok(None),
        }
    }
}

/// What happened to one bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleStatus {
    /// Every target is acknowledged and the bundle is removed (or another
    /// replay already removed it).
    Published,
    /// At least one target is not acknowledged; the bundle stays pending.
    Retained,
    /// Another replay holds the bundle's lock; nothing was done.
    Busy,
}

/// What happened to one target of a bundle.
#[derive(Debug)]
pub enum TargetState {
    /// Published by this call: the reconciled append's receipt.
    Appended(AppendReceipt),
    /// Acknowledged by an earlier replay; not sent again.
    AlreadyAcknowledged,
    /// Not acknowledged; the error keeps its class (missing, unauthorized,
    /// malformed, incompatible, integrity, unavailable).
    Failed(EvidenceError),
}

#[derive(Debug)]
pub struct TargetOutcome {
    pub cell: CellKey,
    pub inputs: String,
    pub index: ObjectKey,
    pub state: TargetState,
}

/// What [`crate::EvidenceClient::append`] did with one bundle. It reports
/// publication only; a run's test result is never part of it.
#[derive(Debug)]
pub struct AppendResult {
    pub bundle_id: String,
    pub status: BundleStatus,
    /// One per target, in manifest order; empty when busy or already gone.
    pub targets: Vec<TargetOutcome>,
}

/// Publishes every unacknowledged target of `bundle` and acknowledges each
/// one only after its append returned, which includes the append's own
/// check that every cited blob exists after the index write. The bundle is
/// removed once every target is acknowledged and kept otherwise.
pub(crate) async fn publish(
    context: &RepositoryContext,
    store: &dyn ObjectStore,
    bundle: &PendingBundle,
) -> Result<AppendResult, EvidenceError> {
    let result = |status, targets| AppendResult { bundle_id: bundle.id.clone(), status, targets };
    let Some(_lock) = try_lock(&bundle.lock)? else {
        return Ok(result(BundleStatus::Busy, Vec::new()));
    };
    let Some((manifest, mut acknowledgments)) = bundle.load()? else {
        return Ok(result(BundleStatus::Published, Vec::new()));
    };
    if manifest.segment != context.segment || manifest.repository_id != context.repository_id {
        return Err(EvidenceError::InvalidInput(format!(
            "bundle {} is for repository {} ({}), and this client writes {} ({})",
            bundle.id, manifest.segment, manifest.repository_id, context.segment, context.repository_id
        )));
    }
    let scope = parse_scope(&manifest.scope)
        .ok_or_else(|| integrity(&bundle.directory, "the manifest names an unreadable scope"))?;
    let keys = Keys::new(context);
    let blobs = StagedBlobs { bundle, manifest: &manifest };
    let mut targets = Vec::with_capacity(manifest.targets.len());
    for target in &manifest.targets {
        let inputs = InputDescriptor::parse(&target.inputs)
            .ok_or_else(|| integrity(&bundle.directory, "a target names an unreadable input key"))?;
        let index = keys.cell_index(&scope, &target.cell, &inputs)?;
        let state = if acknowledgments.contains(&index.0) {
            TargetState::AlreadyAcknowledged
        } else {
            let record = bundle.record(target)?;
            match append_record(store, &keys, &scope, &inputs, &record, &blobs).await {
                Ok(receipt) => {
                    acknowledgments.insert(Acknowledgment {
                        index: receipt.index.0.clone(),
                        revision: receipt.revision.0.clone(),
                        etag: receipt.etag.0.clone(),
                    });
                    if bundle.acknowledge {
                        bundle.write_acknowledgments(&acknowledgments)?;
                    }
                    TargetState::Appended(receipt)
                }
                Err(error) => TargetState::Failed(error),
            }
        };
        targets.push(TargetOutcome { cell: target.cell.clone(), inputs: target.inputs.clone(), index, state });
    }
    let done = targets.iter().all(|target| !matches!(target.state, TargetState::Failed(_)));
    if done {
        bundle.remove()?;
        Ok(result(BundleStatus::Published, targets))
    } else {
        Ok(result(BundleStatus::Retained, targets))
    }
}

/// Stores every result of `bundle` with the writer key behind `store`, for a
/// caller to which anything less is a failure.
///
/// # Errors
///
/// `InvalidInput` for a bundle that holds no result of a listed test, or one
/// of another repository; `Unavailable` when another process is storing it or
/// a result was refused, naming each one; otherwise as
/// [`crate::EvidenceClient::append`]. The bundle stays pending on any error.
pub async fn store_directly(
    context: &RepositoryContext,
    store: &dyn ObjectStore,
    bundle: &PendingBundle,
) -> Result<AppendResult, EvidenceError> {
    if bundle.manifest().targets.is_empty() {
        return Err(EvidenceError::InvalidInput(format!(
            "bundle {} holds no result of a listed test, so there is nothing to store",
            bundle.id
        )));
    }
    let result = publish(context, store, bundle).await?;
    match result.status {
        BundleStatus::Published => Ok(result),
        BundleStatus::Busy => Err(EvidenceError::Unavailable(format!("another process is storing bundle {}", bundle.id))),
        BundleStatus::Retained => {
            let refused = |target: &TargetOutcome| match &target.state {
                TargetState::Failed(error) => {
                    Some(format!("{}/{}/{}: {error}", target.cell.package, target.cell.environment, target.cell.gate))
                }
                _ => None,
            };
            let failures: Vec<String> = result.targets.iter().filter_map(refused).collect();
            Err(EvidenceError::Unavailable(format!("not every result was stored: {}", failures.join("; "))))
        }
    }
}

/// Replays every pending bundle of `pending` through `client`, oldest ID
/// first. One bundle's failure never stops the others.
///
/// # Errors
///
/// Only when the pending directory itself cannot be listed; each bundle's
/// own result (including a damaged bundle's error) is in the list.
pub async fn replay_all(
    client: &crate::EvidenceClient,
    pending: &PendingStore,
) -> Result<Vec<(String, Result<AppendResult, EvidenceError>)>, EvidenceError> {
    let entries = fs::read_dir(&pending.directory).map_err(|error| disk(&pending.directory, error))?;
    let mut ids = Vec::new();
    for entry in entries {
        let name = entry.map_err(|error| disk(&pending.directory, error))?.file_name();
        let name = name.to_string_lossy();
        if is_bundle_id(&name) {
            ids.push(name.into_owned());
        }
    }
    ids.sort();
    let mut results = Vec::with_capacity(ids.len());
    for id in ids {
        let outcome = match pending.bundle(&id) {
            Ok(Some(bundle)) => client.append(&bundle).await,
            Ok(None) => continue,
            Err(error) => Err(error),
        };
        results.push((id, outcome));
    }
    Ok(results)
}
