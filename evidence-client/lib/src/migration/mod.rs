//! The cutover from Git notes: the evidence authority every caller reads,
//! the one-way import of the per-environment notes, and the export that
//! rolls post-cutover records back to notes.
//!
//! - [`read_authority`], which every producer and reader calls before it
//!   publishes or reuses, so callers staged on the R2 path stay on the
//!   Git-note path until the operator activates the bucket.
//! - [`import_notes`]: plans every note on main's history into main records
//!   and writes them through the recording and append paths, journaled in
//!   `rb/control/migration.json` and resumable without repeating an effect.
//! - [`export_notes`]: writes main observations the journal does not name
//!   back to notes in a target repository.
//!
//! See `evidence-client/docs/cutover.md`.

mod export;
mod import;
mod notes;
mod originals;

pub use export::{ExportAction, ExportedNote, GitNotes, NoteRepository, export_notes};
pub use import::{ImportMode, ImportOutcome, ImportRequest, ImportSources, import_notes};
pub use originals::{ArtifactReader, HostedArtifacts, NoArtifacts};

use crate::canonical::{Json, Object};
use crate::contracts::{CutoverState, Document};
use crate::error::EvidenceError;
use crate::keys::Keys;
use crate::storage::ObjectStore;

/// Which evidence path a caller takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    /// The frozen Git-note path stays authoritative.
    Notes,
    /// Neither path may reuse or publish; work stays scheduled and produced
    /// evidence stays retained locally.
    Paused,
    /// The bucket is the only authority.
    R2,
}

impl Authority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notes => "notes",
            Self::Paused => "paused",
            Self::R2 => "r2",
        }
    }
}

/// Why the authority is what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoritySource {
    /// No storage configuration exists, so the bucket cannot be authoritative.
    Unconfigured,
    /// The bucket answered and holds no cutover document.
    Absent,
    /// The stored cutover document.
    Stored(CutoverState),
    /// The cutover document could not be read or validated. Reading it as
    /// `paused` keeps every caller conservative: nothing is reused or
    /// published on either path until it can be read again.
    Unreadable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorityReading {
    pub authority: Authority,
    pub source: AuthoritySource,
}

impl AuthorityReading {
    pub fn unconfigured() -> Self {
        Self { authority: Authority::Notes, source: AuthoritySource::Unconfigured }
    }

    /// The source as `evidence-client operator cutover` names it.
    pub fn source_name(&self) -> &'static str {
        match &self.source {
            AuthoritySource::Unconfigured => "unconfigured",
            AuthoritySource::Absent => "absent",
            AuthoritySource::Stored(_) => "stored",
            AuthoritySource::Unreadable(_) => "unreadable",
        }
    }

    /// The `cutover_reading` document `evidence-client operator cutover`
    /// prints; `state` and `reason` are `null` when nothing was stored.
    pub fn to_json(&self) -> Json {
        let (state, reason) = match &self.source {
            AuthoritySource::Stored(stored) => (Json::string(&stored.state), Json::string(&stored.reason)),
            AuthoritySource::Unreadable(why) => (Json::Null, Json::string(why)),
            AuthoritySource::Unconfigured | AuthoritySource::Absent => (Json::Null, Json::Null),
        };
        let mut object = Object::new();
        object
            .insert("kind", Json::string("cutover_reading"))
            .insert("authority", Json::string(self.authority.as_str()))
            .insert("source", Json::string(self.source_name()))
            .insert("state", state)
            .insert("reason", reason);
        Json::Object(object)
    }
}

/// The authority `store` records; `None` (no storage configured) is
/// [`Authority::Notes`].
///
/// An absent document is `notes`: the bucket exists but was never
/// activated. Any read or validation failure is `paused`, never `notes`
/// or `r2`, so an outage can neither reactivate the old path after cutover
/// nor let staged R2 code act before it. Never an error.
pub async fn read_authority(store: Option<&dyn ObjectStore>, keys: &Keys) -> AuthorityReading {
    let Some(store) = store else {
        return AuthorityReading::unconfigured();
    };
    let paused = |why: String| AuthorityReading { authority: Authority::Paused, source: AuthoritySource::Unreadable(why) };
    let key = match keys.cutover() {
        Ok(key) => key,
        Err(error) => return paused(error.to_string()),
    };
    let body = match store.get(&key, CutoverState::MAX_BYTES as u64).await {
        Ok(None) => return AuthorityReading { authority: Authority::Notes, source: AuthoritySource::Absent },
        Ok(Some(body)) => body,
        Err(error) => return paused(error.to_string()),
    };
    let bytes = match body.bytes().await {
        Ok(bytes) => bytes,
        Err(error) => return paused(error.to_string()),
    };
    match CutoverState::load(&bytes) {
        Ok(stored) => {
            let authority = match stored.state.as_str() {
                "notes" => Authority::Notes,
                "r2" => Authority::R2,
                _ => Authority::Paused,
            };
            AuthorityReading { authority, source: AuthoritySource::Stored(stored) }
        }
        Err(error) => paused(format!("{}: {error}", key.0)),
    }
}

/// The error a staged R2 command returns when the authority is not `r2`.
pub fn not_authoritative(reading: &AuthorityReading, operation: &str) -> EvidenceError {
    EvidenceError::Unavailable(format!(
        "{operation} refused: the evidence authority is {} ({}), not r2",
        reading.authority.as_str(),
        reading.source_name()
    ))
}
