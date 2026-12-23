//! The work dispatch owes the open documents and has put off: indexing
//! edited buffers, and publishing diagnostics.

use std::time::{Duration, Instant};

use lsp_types::Uri;

/// The longest a pending refresh waits for the inbox to drain.
pub(super) const MAX_PENDING_REFRESH_WAIT: Duration = Duration::from_millis(500);

/// The open documents to refresh, and the edits not yet indexed.
///
/// An unindexed edit always has a pending refresh beside it, so the flush
/// that publishes also indexes whatever no message needed sooner.
#[derive(Debug, Default)]
pub(super) struct PendingRefresh {
    all: bool,
    /// In the order they were first asked for.
    documents: Vec<Uri>,
    /// When the oldest request was made.
    since: Option<Instant>,
    unindexed: Vec<Uri>,
    /// Time already spent indexing these edits outside any message, which
    /// the flush reports.
    indexing: Option<Duration>,
}

/// Which open documents a flush refreshes.
pub(super) enum Refresh {
    All,
    Documents(Vec<Uri>),
}

impl PendingRefresh {
    pub fn request(&mut self, uri: &Uri, now: Instant) {
        self.since.get_or_insert(now);
        push_unique(&mut self.documents, uri);
    }

    pub fn request_all(&mut self, now: Instant) {
        self.since.get_or_insert(now);
        self.all = true;
    }

    /// Records that `uri` was edited since it was last indexed, and asks for
    /// its refresh.
    pub fn edited(&mut self, uri: &Uri, now: Instant) {
        push_unique(&mut self.unindexed, uri);
        self.request(uri, now);
    }

    pub fn take_unindexed(&mut self) -> Vec<Uri> {
        std::mem::take(&mut self.unindexed)
    }

    pub fn has_unindexed(&self) -> bool {
        !self.unindexed.is_empty()
    }

    pub fn add_indexing(&mut self, elapsed: Option<Duration>) {
        if let Some(elapsed) = elapsed {
            *self.indexing.get_or_insert_default() += elapsed;
        }
    }

    pub fn take_indexing(&mut self) -> Option<Duration> {
        self.indexing.take()
    }

    /// Drops the refresh of a document that closed.
    pub fn closed(&mut self, uri: &Uri) {
        self.unindexed.retain(|pending| pending != uri);
        self.documents.retain(|pending| pending != uri);
        if self.is_empty() {
            self.since = None;
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.all && self.documents.is_empty()
    }

    /// Whether every open document is to be refreshed already.
    pub fn covers_all(&self) -> bool {
        self.all
    }

    pub fn is_overdue(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now.saturating_duration_since(since) >= MAX_PENDING_REFRESH_WAIT)
    }

    /// Takes the refresh asked for, or `None` when there is none.
    pub fn take(&mut self) -> Option<Refresh> {
        if self.is_empty() {
            return None;
        }
        self.since = None;
        let documents = std::mem::take(&mut self.documents);
        Some(if std::mem::take(&mut self.all) { Refresh::All } else { Refresh::Documents(documents) })
    }
}

fn push_unique(uris: &mut Vec<Uri>, uri: &Uri) {
    if !uris.contains(uri) {
        uris.push(uri.clone());
    }
}
