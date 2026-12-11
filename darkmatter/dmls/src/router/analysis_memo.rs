//! Each open document's overlay and provider diagnostics, kept until
//! something they were computed from can have changed.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use lsp_types::{Diagnostic, Uri};

use crate::graph::WorkspaceGraph;
use crate::overlay::{DocumentOverlay, InstalledStamp};
use crate::validation_timing::CarriedWork;

/// What an overlay was built from: equal inputs mean it still holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct AnalysisInputs {
    /// The server's state counter, which covers everything only dispatch
    /// changes, the document's text included.
    pub epoch: u64,
    /// What background workers installed, which dispatch may not have
    /// heard of yet.
    pub installed: InstalledStamp,
    /// [`DocumentResolution::generation`](crate::context::DocumentResolution::generation)
    /// of the document's context.
    pub context: u64,
}

impl AnalysisInputs {
    /// Whether these differ from `other` in host presentations at most.
    fn analyze_like(&self, other: &Self) -> bool {
        self.installed.analyzes_like(other.installed) && *self == Self { installed: self.installed, ..*other }
    }
}

struct Entry {
    inputs: AnalysisInputs,
    /// `None` for a document that has no overlay.
    overlay: Option<Arc<DocumentOverlay>>,
    diagnostics: Option<ProviderDiagnostics>,
    /// The schema work requests did for these, which no refresh has logged.
    unlogged: Option<CarriedWork>,
}

/// Findings of the provider chain alone: what publication adds to them
/// changes on its own schedule.
struct ProviderDiagnostics {
    /// WHY weak: it keeps the graph's address from being reused, which is
    /// what identifies it, without keeping a replaced graph's contents.
    graph: Weak<WorkspaceGraph>,
    findings: Rc<[Diagnostic]>,
}

#[derive(Default)]
pub(super) struct AnalysisMemo {
    entries: RefCell<HashMap<Uri, Entry>>,
}

impl AnalysisMemo {
    /// The overlay kept for `uri`, when it was built from `inputs`.
    pub fn overlay(&self, uri: &Uri, inputs: &AnalysisInputs) -> Option<Option<Arc<DocumentOverlay>>> {
        let entries = self.entries.borrow();
        entries.get(uri).filter(|entry| entry.inputs == *inputs).map(|entry| entry.overlay.clone())
    }

    /// The overlay kept for `uri`, when only a host presentation was
    /// installed since it was built for the rest of `inputs`.
    pub fn outdated_presentation(&self, uri: &Uri, inputs: &AnalysisInputs) -> Option<Option<Arc<DocumentOverlay>>> {
        let entries = self.entries.borrow();
        entries.get(uri).filter(|entry| entry.inputs.analyze_like(inputs)).map(|entry| entry.overlay.clone())
    }

    /// Keeps `overlay`, `uri`'s kept one presented again, with the
    /// diagnostics computed over it: they read no presentation.
    pub fn keep_presentation(&self, uri: &Uri, inputs: AnalysisInputs, overlay: Option<Arc<DocumentOverlay>>) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(uri) {
            entry.inputs = inputs;
            entry.overlay = overlay;
        }
    }

    /// Keeps `uri`'s `overlay`, dropping the diagnostics computed over the
    /// one it replaces.
    pub fn keep_overlay(
        &self,
        uri: &Uri,
        inputs: AnalysisInputs,
        overlay: Option<Arc<DocumentOverlay>>,
        unlogged: Option<CarriedWork>,
    ) {
        self.entries.borrow_mut().insert(uri.clone(), Entry { inputs, overlay, diagnostics: None, unlogged });
    }

    /// The findings computed over `uri`'s kept overlay and `graph`.
    pub fn diagnostics(&self, uri: &Uri, graph: &Arc<WorkspaceGraph>) -> Option<Rc<[Diagnostic]>> {
        let entries = self.entries.borrow();
        let kept = entries.get(uri)?.diagnostics.as_ref()?;
        std::ptr::eq(kept.graph.as_ptr(), Arc::as_ptr(graph)).then(|| Rc::clone(&kept.findings))
    }

    /// Keeps the findings computed over `uri`'s kept overlay and `graph`.
    pub fn keep_diagnostics(
        &self,
        uri: &Uri,
        graph: &Arc<WorkspaceGraph>,
        findings: Rc<[Diagnostic]>,
        unlogged: Option<CarriedWork>,
    ) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(uri) {
            entry.diagnostics = Some(ProviderDiagnostics { graph: Arc::downgrade(graph), findings });
            match (&mut entry.unlogged, unlogged) {
                (Some(kept), Some(more)) => kept.extend(more),
                (kept, more) => *kept = kept.take().or(more),
            }
        }
    }

    /// Takes the schema work no refresh has logged.
    pub fn take_unlogged(&self, uri: &Uri) -> Option<CarriedWork> {
        self.entries.borrow_mut().get_mut(uri)?.unlogged.take()
    }

    pub fn forget(&self, uri: &Uri) {
        self.entries.borrow_mut().remove(uri);
    }
}
