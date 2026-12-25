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

mod authority;
mod export;
mod import;
mod notes;
mod originals;

pub use authority::*;
pub use export::{ExportAction, ExportedNote, GitNotes, NoteRepository, export_notes};
pub use import::{ImportMode, ImportOutcome, ImportRequest, ImportSources, import_notes};
pub use notes::Revisions;
pub use originals::{ArtifactReader, HostedArtifacts, NoArtifacts};
