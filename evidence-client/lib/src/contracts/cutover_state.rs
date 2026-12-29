//! `cutover_state` (version 1): which evidence authority producers and
//! readers use, committed at `.github/ci/evidence-authority.json` on main.
//!
//! `paused` refuses reuse and publication while retaining work, and `r2`
//! selects the bucket. `notes`, the retired Git-note path, still parses and
//! means `paused`. Protected merges change it; every caller reads it before it
//! publishes or reuses. See `evidence-client/docs/cutover.md`.

use crate::canonical::{Json, Object};

use super::document::{CONTROL_DOCUMENT_LIMIT, Document, Fields, one_of, string};

/// The three states, in the only order the operator may move through them.
pub const CUTOVER_STATES: &[&str] = &["notes", "paused", "r2"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutoverState {
    /// One of [`CUTOVER_STATES`].
    pub state: String,
    /// Why the operator set this state, for the journal and diagnostics.
    pub reason: String,
}

impl Document for CutoverState {
    const KIND: &'static str = "cutover_state";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let state = fields.required("state", one_of(CUTOVER_STATES));
        let reason = fields.required("reason", string);
        Some(Self { state: state?, reason: reason? })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object.insert("state", Json::string(&self.state)).insert("reason", Json::string(&self.reason));
        object
    }
}
