//! Diagnostics scheduling tiers and the document publish path.
//!
//! The design defines three scheduling tiers; Phase 4 ships the substrate
//! subset. Dispatch is currently synchronous (AD-3's worker pool moves
//! diagnostics off the loop thread in a later slice): the router decides when
//! to publish (`router/pending_refresh.rs`). Supersession is by document `version`: a
//! client drops a publish a newer edit has already replaced.

use crossbeam_channel::Sender;
use lsp_server::Message;
use lsp_types::{Diagnostic, Uri};

use super::publisher::DiagnosticsPublisher;

/// The three diagnostic scheduling tiers (design "Diagnostics Pipeline").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticTier {
    /// Single-document syntax / well-formedness, on `didChange`.
    Immediate,
    /// Link/anchor validity, duplicate slugs — after re-index. The Phase-4
    /// substrate diagnostics are all this tier.
    Graph,
    /// Cross-file sweeps, on demand / on save.
    Workspace,
}

/// Owns the publisher, and publishes a document's diagnostics against its
/// version.
pub struct DiagnosticsScheduler {
    publisher: DiagnosticsPublisher,
}

impl DiagnosticsScheduler {
    /// Builds the scheduler from the connection sender.
    pub fn new(sender: Sender<Message>) -> Self {
        Self {
            publisher: DiagnosticsPublisher::new(sender),
        }
    }

    /// Publishes `diagnostics` for `uri` at `version`.
    pub fn publish(&self, uri: Uri, version: Option<i32>, diagnostics: Vec<Diagnostic>) {
        self.publisher.publish(uri, version, diagnostics);
    }
}
