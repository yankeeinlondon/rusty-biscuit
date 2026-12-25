//! The operations journal: one JSON line per operator run, appended to an
//! owner-restricted file and never rewritten.
//!
//! An entry records when the run happened, the command, the resource IDs it
//! saw or created, its outcome, and its redacted result document. No entry
//! carries a secret value or the account ID; [`Journal::append`] also
//! refuses a line that contains a value it was told to keep out.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::canonical::{Json, Object, canonical};
use crate::error::EvidenceError;

use super::private;

/// The journal's directory, below the home directory.
pub const JOURNAL_DIRECTORY: &str = ".rusty-biscuit/evidence-client/operations";
pub const JOURNAL_FILE: &str = "journal.jsonl";

/// `<home>/.rusty-biscuit/evidence-client/operations/journal.jsonl`.
pub fn journal_path(home: &Path) -> PathBuf {
    JOURNAL_DIRECTORY.split('/').fold(home.to_path_buf(), |path, part| path.join(part)).join(JOURNAL_FILE)
}

/// An open, protected journal.
#[derive(Debug)]
pub struct Journal {
    path: PathBuf,
    file: std::fs::File,
}

/// One run, as journaled.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Seconds since the Unix epoch.
    pub time: u64,
    /// `operator provision apply`, `operator usage`, ...
    pub command: String,
    pub outcome: String,
    /// Bucket names, token IDs, rule IDs: what the run touched or saw.
    pub resources: Vec<String>,
    /// The run's own result document, already free of secrets.
    pub result: Json,
}

impl Journal {
    /// Opens (creating owner-only) the journal at `path`. Run this before
    /// anything that would need journaling, so a change is never made that
    /// cannot be recorded.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when the file is not protected; `Unavailable` for an
    /// I/O error.
    pub fn open(path: &Path) -> Result<Self, EvidenceError> {
        Ok(Self { path: path.to_path_buf(), file: private::open_append(path)? })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends `entry` as one line. `forbidden` lists values that must not
    /// appear in it (the API token, the account ID).
    ///
    /// # Errors
    ///
    /// `Integrity` when the line would carry a forbidden value (nothing is
    /// written); `Unavailable` for an I/O error.
    pub fn append(&mut self, entry: &Entry, forbidden: &[&str]) -> Result<(), EvidenceError> {
        let mut object = Object::new();
        object
            .insert("kind", "operator_journal_entry")
            .insert("time", Json::uint(entry.time))
            .insert("timestamp", Json::string(&timestamp(entry.time)))
            .insert("command", Json::string(&entry.command))
            .insert("outcome", Json::string(&entry.outcome))
            .insert("resources", Json::Array(entry.resources.iter().map(|id| Json::string(id)).collect()))
            .insert("result", entry.result.clone());
        let line = canonical(&Json::Object(object));
        if forbidden.iter().any(|value| !value.is_empty() && line.contains(value)) {
            return Err(EvidenceError::Integrity(format!(
                "a journal entry for {} would carry a credential; nothing was journaled",
                entry.command
            )));
        }
        self.file
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| self.file.sync_all())
            .map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", self.path.display())))
    }
}

/// `yyyy-mm-ddThh:mm:ssZ`.
pub(crate) fn timestamp(seconds: u64) -> String {
    let within = seconds % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        crate::retention::scan::date(seconds),
        within / 3600,
        within % 3600 / 60,
        within % 60
    )
}
