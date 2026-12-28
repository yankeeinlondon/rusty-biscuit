//! `export-notes`: the rollback path. Main records whose observations the
//! migration journal does not name were written after cutover; they are
//! written back as version-3 collections on `refs/notes/ci-local/<env>` of a
//! target repository, so restoring the note readers cannot lose a failure
//! recorded only in the bucket. Nothing in the bucket is changed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::canonical::{Json, Object, canonical};
use crate::contracts::{COLLECTION_SCHEMA_VERSION, COLLECTION_SIZE_LIMIT, Document, MigrationJournal, Observation, parse_collection};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{Keys, RepositoryContext, Scope};
use crate::recording::read_record;
use crate::storage::ObjectStore;

/// The notes of the repository an export writes to.
pub trait NoteRepository: Send + Sync {
    /// Whether `commit` is a commit of the repository.
    fn has_commit(&self, commit: &ObjectId) -> Result<bool, EvidenceError>;
    /// The note on `commit` under `reference`, exactly as stored.
    fn read(&self, reference: &str, commit: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError>;
    /// Attaches `bytes`, unchanged, as the note on `commit`, replacing any.
    fn write(&self, reference: &str, commit: &ObjectId, bytes: &[u8]) -> Result<(), EvidenceError>;
}

/// [`NoteRepository`] through the `git` program, the way the note era's
/// publisher wrote notes (`hash-object -w`, then `notes add -f -C`), so a
/// note's bytes are never reformatted.
pub struct GitNotes {
    repo: PathBuf,
}

impl GitNotes {
    /// # Errors
    ///
    /// `InvalidInput` when `repo` is not a Git repository.
    pub fn open(repo: &Path) -> Result<Self, EvidenceError> {
        let notes = Self { repo: repo.to_path_buf() };
        match notes.git(&["rev-parse", "--git-dir"], None) {
            Ok(Some(_)) => Ok(notes),
            _ => Err(EvidenceError::InvalidInput(format!("{} is not a Git repository", repo.display()))),
        }
    }

    /// The command's stdout, or `None` when it exits non-zero.
    fn git(&self, args: &[&str], input: Option<&[u8]>) -> Result<Option<Vec<u8>>, EvidenceError> {
        let failed = |error: std::io::Error| EvidenceError::Unavailable(format!("git {}: {error}", args.join(" ")));
        let mut child = Command::new("git")
            .arg("-C")
            .arg(&self.repo)
            .args(args)
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
            use std::io::Write as _;
            stdin.write_all(bytes).map_err(failed)?;
        }
        let output = child.wait_with_output().map_err(failed)?;
        Ok(output.status.success().then_some(output.stdout))
    }

    fn line(bytes: Vec<u8>) -> String {
        String::from_utf8_lossy(&bytes).trim().to_owned()
    }
}

impl NoteRepository for GitNotes {
    fn has_commit(&self, commit: &ObjectId) -> Result<bool, EvidenceError> {
        Ok(self.git(&["cat-file", "-e", &format!("{}^{{commit}}", commit.0)], None)?.is_some())
    }

    fn read(&self, reference: &str, commit: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        let Some(listed) = self.git(&["notes", "--ref", reference, "list", &commit.0], None)? else {
            return Ok(None);
        };
        let blob = Self::line(listed);
        self.git(&["cat-file", "blob", &blob], None)?
            .map(Some)
            .ok_or_else(|| EvidenceError::Unavailable(format!("note blob {blob} of {reference} cannot be read")))
    }

    fn write(&self, reference: &str, commit: &ObjectId, bytes: &[u8]) -> Result<(), EvidenceError> {
        let unwritten = || EvidenceError::Unavailable(format!("the note on {} under {reference} cannot be written", commit.0));
        let blob = Self::line(self.git(&["hash-object", "-w", "--stdin"], Some(bytes))?.ok_or_else(unwritten)?);
        self.git(&["notes", "--ref", reference, "add", "-f", "-C", &blob, &commit.0], None)?.ok_or_else(unwritten)?;
        Ok(())
    }
}

/// What happened to one exported note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportAction {
    /// The note was written (created or extended).
    Written,
    /// The note already held every observation.
    Unchanged,
    /// Nothing was written, for the reason given.
    Skipped(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedNote {
    pub reference: String,
    pub commit: ObjectId,
    /// The post-cutover observations exported to this note, sorted.
    pub observations: Vec<String>,
    pub action: ExportAction,
}

/// One note to export: the group's tree, every observation it must carry
/// (the post-cutover ones and the predecessors they retry), and the
/// post-cutover IDs alone.
struct Pending {
    tree: String,
    carried: BTreeMap<String, Observation>,
    fresh: BTreeSet<String>,
}

/// Exports every main observation the journal does not name.
///
/// # Errors
///
/// `Missing` when no migration journal exists (nothing was ever imported,
/// so there is no cutover to roll back); the store's own errors; and
/// `Unavailable` when the target repository cannot be written. A commit the
/// target does not hold, or whose note is not a version-3 collection (a
/// version-4 note's command records would be lost), is a skipped note, never
/// an overwrite.
pub async fn export_notes(
    context: &RepositoryContext,
    store: &dyn ObjectStore,
    notes: &dyn NoteRepository,
) -> Result<Vec<ExportedNote>, EvidenceError> {
    let keys = Keys::new(context);
    let journal_key = keys.migration_journal()?;
    let Some(body) = store.get(&journal_key, MigrationJournal::MAX_BYTES as u64).await? else {
        return Err(EvidenceError::Missing(journal_key.0));
    };
    let journal = MigrationJournal::load(&body.bytes().await?).map_err(|error| error.into_stored_error(&journal_key.0))?;
    let imported: BTreeSet<&str> = journal.records.iter().map(|record| record.id.as_str()).collect();

    let mut by_note: BTreeMap<(String, ObjectId), Pending> = BTreeMap::new();
    let prefix = keys.scope_prefix(&Scope::Main)?;
    let mut continuation: Option<String> = None;
    loop {
        let page = store.list_page(&prefix, continuation.as_deref()).await?;
        for meta in &page.objects {
            let Some(coordinates) = keys.parse_index(&meta.key) else { continue };
            let Some(record) = read_record(store, &keys, &coordinates.scope, &coordinates.cell, &coordinates.inputs).await? else {
                continue;
            };
            for group in record.groups() {
                let fresh: Vec<&Observation> =
                    group.observations().iter().filter(|observation| !imported.contains(observation.id())).collect();
                if fresh.is_empty() {
                    continue;
                }
                let entry = by_note
                    .entry((group.environment().to_owned(), ObjectId(group.head().to_owned())))
                    .or_insert_with(|| Pending { tree: group.tree().to_owned(), carried: BTreeMap::new(), fresh: BTreeSet::new() });
                let held: BTreeMap<&str, &Observation> =
                    group.observations().iter().map(|observation| (observation.id(), observation)).collect();
                for observation in fresh {
                    entry.fresh.insert(observation.id().to_owned());
                    let mut cursor = Some(observation);
                    while let Some(current) = cursor {
                        entry.carried.insert(current.id().to_owned(), current.clone());
                        cursor = current.retry_of().and_then(|previous| held.get(previous).copied());
                    }
                }
            }
        }
        match page.continuation {
            Some(next) => continuation = Some(next),
            None => break,
        }
    }

    let mut exported = Vec::with_capacity(by_note.len());
    for ((environment, commit), pending) in by_note {
        let reference = format!("refs/notes/ci-local/{environment}");
        let action = export_one(notes, &reference, &environment, &commit, &pending.tree, pending.carried)?;
        exported.push(ExportedNote { reference, commit, observations: pending.fresh.into_iter().collect(), action });
    }
    Ok(exported)
}

fn export_one(
    notes: &dyn NoteRepository,
    reference: &str,
    environment: &str,
    commit: &ObjectId,
    tree: &str,
    mut observations: BTreeMap<String, Observation>,
) -> Result<ExportAction, EvidenceError> {
    if !notes.has_commit(commit)? {
        return Ok(ExportAction::Skipped(format!("{} is not a commit of the target repository", commit.0)));
    }
    if let Some(existing) = notes.read(reference, commit)? {
        let Ok(parsed) = parse_collection(&existing, COLLECTION_SIZE_LIMIT) else {
            return Ok(ExportAction::Skipped(
                "the existing note is not a version-3 collection, and an export never overwrites one".to_owned(),
            ));
        };
        if parsed.environment() != environment || parsed.head() != commit.0 {
            return Ok(ExportAction::Skipped("the existing note is another environment's or commit's".to_owned()));
        }
        let mut added = false;
        let mut merged: BTreeMap<String, Observation> =
            parsed.observations().iter().map(|observation| (observation.id().to_owned(), observation.clone())).collect();
        for (id, observation) in std::mem::take(&mut observations) {
            match merged.get(&id) {
                Some(known) if known.canonical_bytes() != observation.canonical_bytes() => {
                    return Ok(ExportAction::Skipped(format!("observation {id} exists in the note with different content")));
                }
                Some(_) => {}
                None => {
                    merged.insert(id, observation);
                    added = true;
                }
            }
        }
        if !added {
            return Ok(ExportAction::Unchanged);
        }
        observations = merged;
    }
    let mut collection = Object::new();
    collection
        .insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION))
        .insert("environment", Json::string(environment))
        .insert("head", Json::string(&commit.0))
        .insert("tree", Json::string(tree))
        .insert(
            "observations",
            Json::Array(observations.into_values().map(|observation| Json::Object(observation.value().clone())).collect()),
        );
    let text = canonical(&Json::Object(collection));
    if let Err(problems) = parse_collection(text.as_bytes(), COLLECTION_SIZE_LIMIT) {
        let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
        return Ok(ExportAction::Skipped(format!("the exported collection would be invalid: {}", joined.join("; "))));
    }
    notes.write(reference, commit, text.as_bytes())?;
    Ok(ExportAction::Written)
}
