//! The prepared-document layer: one active document's canonical preparation
//! output, plus the inputs it was handed and the provenance that produced it.
//!
//! Phase 5 of `features/2026-07-13-proxy-with` builds the canonical
//! preparation service that fills [`PreparedDocument`] and adds the stored
//! `ComposeContext`; Phase 9 adds the target-rebuilt launch plan. This layer
//! defines the ownership boundary those phases fill in — see
//! `notes/state-migration.md`.

use std::sync::Arc;

use crate::composition::CallerInputLayers;
use crate::composition::types::PreparedComposition;

use super::handoff::{ProxyHandoff, ProxyProvenance};

/// One active document, canonically prepared.
///
/// Direct and transitioned documents share this representation: that identity
/// is what makes "proxying to a document behaves like invoking it directly"
/// checkable rather than aspirational.
#[derive(Debug, Clone)]
pub struct PreparedDocument {
    composition: PreparedComposition,
    handed: Option<Arc<CallerInputLayers>>,
    provenance: Option<ProxyProvenance>,
}

impl PreparedDocument {
    /// A document the caller named directly: no handed inputs, no proxy
    /// provenance.
    pub fn direct(composition: PreparedComposition) -> Self {
        Self {
            composition,
            handed: None,
            provenance: None,
        }
    }

    /// A document adopted from `handoff`, carrying that handoff's captured
    /// inputs and provenance.
    pub fn from_handoff(handoff: ProxyHandoff, composition: PreparedComposition) -> Self {
        Self {
            composition,
            handed: Some(Arc::clone(handoff.inputs())),
            provenance: Some(handoff.provenance().clone()),
        }
    }

    /// The canonical composition: resolved source, repo root, prompt,
    /// effective frontmatter, selection hints, closure plan, lifecycle config,
    /// warnings, and dropped optionals.
    pub fn composition(&self) -> &PreparedComposition {
        &self.composition
    }

    /// The inputs the handoff that reached this document captured; `None`
    /// for a document the caller named directly.
    pub fn handed_inputs(&self) -> Option<&Arc<CallerInputLayers>> {
        self.handed.as_ref()
    }

    /// How this document was reached, when it was proxied to.
    pub fn provenance(&self) -> Option<&ProxyProvenance> {
        self.provenance.as_ref()
    }

    /// Replace the composition after a canonical refresh (retry, resume, or a
    /// loop iteration), retaining the handed inputs and provenance.
    ///
    /// The handed inputs outlive every refresh of the same document and are
    /// reapplied unchanged; only a handoff to another document replaces
    /// them.
    pub fn refreshed(self, composition: PreparedComposition) -> Self {
        Self {
            composition,
            ..self
        }
    }
}
