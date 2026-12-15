//! The two-stage proxy handoff: an evaluated request, then a resolved,
//! hop-approved commitment.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::composition::CallerInputLayers;

use crate::composition::lifecycle::LifecycleSignal;

pub use darkmatter::lifecycle::executor::ActionLocation;

/// Everything a diagnostic needs to attribute a proxy back to the exact
/// property that requested it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyProvenance {
    source_path: PathBuf,
    location: ActionLocation,
    chain: Vec<PathBuf>,
}

impl ProxyProvenance {
    /// `chain` is the invocation-wide proxy chain as it stood when the action
    /// fired, ordered oldest-first and including the originating document.
    pub fn new(source_path: PathBuf, location: ActionLocation, chain: Vec<PathBuf>) -> Self {
        Self {
            source_path,
            location,
            chain,
        }
    }

    /// The document whose lifecycle authored the proxy.
    pub fn source_path(&self) -> &Path {
        &self.source_path
    }

    #[allow(missing_docs)]
    pub fn location(&self) -> &ActionLocation {
        &self.location
    }

    /// The lifecycle signal that fired the proxy.
    pub fn signal(&self) -> LifecycleSignal {
        self.location.signal()
    }

    #[allow(missing_docs)]
    pub fn chain(&self) -> &[PathBuf] {
        &self.chain
    }
}

/// A proxy request whose target reference is fully evaluated and whose
/// inputs are captured, but whose target has not been resolved to a file.
///
/// This is the most a lifecycle evaluation may produce: evaluation is
/// provider-neutral and does not consult the filesystem, so it cannot know
/// whether `target` names a real document. Turning one into a committable
/// [`ProxyHandoff`] requires a [`ResolvedProxyTarget`] from the shared
/// file-resolution authority plus a hop/cycle approval from the coordinator's
/// run ledger.
///
/// The inputs are what the target receives, captured from the source's state
/// when the directive fired
/// ([`StackExecutionContext::proxy_request`][crate::composition::lifecycle::executor::StackExecutionContext::proxy_request]),
/// before the source is reset. Two requests are equal when they share them.
#[derive(Clone)]
pub struct EvaluatedProxyRequest {
    target: String,
    target_file: Option<darkmatter::markdown::compose::FileValue>,
    inputs: Arc<CallerInputLayers>,
    provenance: ProxyProvenance,
}

impl PartialEq for EvaluatedProxyRequest {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target
            && self.target_file == other.target_file
            && self.provenance == other.provenance
            && Arc::ptr_eq(&self.inputs, &other.inputs)
    }
}

impl fmt::Debug for EvaluatedProxyRequest {
    /// The inputs print their property names only: a value may be a secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EvaluatedProxyRequest")
            .field("target", &self.target)
            .field("inputs", &self.inputs)
            .field("provenance", &self.provenance)
            .finish()
    }
}

impl EvaluatedProxyRequest {
    /// `target` is the authored reference exactly as it was evaluated (e.g.
    /// `@prompts/foo.md`); `inputs` is what the target receives.
    pub fn new(target: String, inputs: Arc<CallerInputLayers>, provenance: ProxyProvenance) -> Self {
        Self { target, target_file: None, inputs, provenance }
    }

    /// This request with `file` as the selected file the target expression
    /// copied whole: the handoff opens that entry rather than resolving the
    /// target's text beside the calling document.
    #[must_use]
    pub fn with_target_file(mut self, file: Option<darkmatter::markdown::compose::FileValue>) -> Self {
        self.target_file = file;
        self
    }

    /// The selected file the target is bound to; see [`Self::with_target_file`].
    pub fn target_file(&self) -> Option<&darkmatter::markdown::compose::FileValue> {
        self.target_file.as_ref()
    }

    /// The authored, unresolved target reference.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The inputs the target receives, captured when the directive fired.
    pub fn inputs(&self) -> &Arc<CallerInputLayers> {
        &self.inputs
    }

    #[allow(missing_docs)]
    pub fn provenance(&self) -> &ProxyProvenance {
        &self.provenance
    }
}

/// A proxy target that the shared file-resolution authority has resolved to an
/// existing document.
///
/// Only this crate can mint one, and it does so only from the resolver. That
/// is what makes [`ProxyHandoff`] unconstructable without a resolution step:
/// no caller outside `claudine` — including `claudine-cli`, which drives the
/// coordinator — can fabricate a resolved target from a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedProxyTarget {
    path: PathBuf,
}

impl ResolvedProxyTarget {
    /// Mint a resolved target. Reserved for the shared file-resolution
    /// authority — today [`resolve_proxy_target`][crate::composition::resolve_proxy_target],
    /// which the file-resolution feature will replace in place. Its one caller
    /// is [`commit_proxy`][super::commit_proxy].
    pub(crate) fn from_resolver(path: PathBuf) -> Self {
        Self { path }
    }

    #[allow(missing_docs)]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Proof that the run ledger accepted a hop to the carried target.
///
/// Minted only by [`LedgerMut::approve_hop`][super::LedgerMut::approve_hop],
/// which owns the invocation-wide chain and is therefore the only thing that
/// can answer the cycle and hop-limit questions. It carries the approved
/// target rather than merely attesting to one, so a handoff cannot be
/// committed for a document other than the one that was approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HopApproval {
    target: ResolvedProxyTarget,
}

impl HopApproval {
    pub(super) fn new(target: ResolvedProxyTarget) -> Self {
        Self { target }
    }

    #[allow(missing_docs)]
    pub fn target(&self) -> &ResolvedProxyTarget {
        &self.target
    }
}

/// A committable handoff: a resolved target, the inputs it receives, and the
/// provenance that produced it.
///
/// Downstream preparation accepts this by value and has no string-target
/// resolver entry point, so a target is resolved exactly once per hop.
///
/// A handoff cannot be assembled from a bare string — [`commit`](Self::commit)
/// consumes a [`HopApproval`], which in turn consumes a
/// [`ResolvedProxyTarget`] that only the resolver can mint:
///
/// ```compile_fail
/// use claudine::composition::ProxyHandoff;
/// // No such constructor exists: a handoff needs a resolved, approved target.
/// let _ = ProxyHandoff::new("@prompts/foo.md");
/// ```
#[derive(Clone)]
pub struct ProxyHandoff {
    authored_target: String,
    resolved_target: PathBuf,
    inputs: Arc<CallerInputLayers>,
    provenance: ProxyProvenance,
}

impl PartialEq for ProxyHandoff {
    fn eq(&self, other: &Self) -> bool {
        self.authored_target == other.authored_target
            && self.resolved_target == other.resolved_target
            && self.provenance == other.provenance
            && Arc::ptr_eq(&self.inputs, &other.inputs)
    }
}

impl fmt::Debug for ProxyHandoff {
    /// The inputs print their property names only: a value may be a secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyHandoff")
            .field("authored_target", &self.authored_target)
            .field("resolved_target", &self.resolved_target)
            .field("inputs", &self.inputs)
            .field("provenance", &self.provenance)
            .finish()
    }
}

impl ProxyHandoff {
    /// Commit `request` against the target `approval` accepted.
    ///
    /// The request's own `target` is retained as `authored_target` for
    /// diagnostics; the resolved path comes from the approval, never from the
    /// request.
    pub fn commit(request: EvaluatedProxyRequest, approval: HopApproval) -> Self {
        let EvaluatedProxyRequest { target, inputs, provenance, .. } = request;
        Self {
            authored_target: target,
            resolved_target: approval.target.path.clone(),
            inputs,
            provenance,
        }
    }

    /// The reference as the source document authored it.
    pub fn authored_target(&self) -> &str {
        &self.authored_target
    }

    #[allow(missing_docs)]
    pub fn resolved_target(&self) -> &Path {
        &self.resolved_target
    }

    /// The inputs the target receives: the ones the request captured.
    pub fn inputs(&self) -> &Arc<CallerInputLayers> {
        &self.inputs
    }

    #[allow(missing_docs)]
    pub fn provenance(&self) -> &ProxyProvenance {
        &self.provenance
    }
}

/// A proxy handoff surfaced to the command-owned active-document loop.
///
/// Every proxy producer — `initialize` stacks, per-iteration terminal stacks,
/// and the document-loop gate — returns this one shape to its caller; none of
/// them swaps its own active document. The two variants distinguish *who*
/// commits the request against the invocation-wide [`RunLedger`], because a
/// commit failure routes differently per route (spec "Atomic handoff"):
///
/// [`RunLedger`]: super::invocation::RunLedger
#[derive(Debug, Clone, PartialEq)]
pub enum SurfacedHandoff {
    /// An evaluated request awaiting commit by the command-level ledger.
    ///
    /// Produced by the loop engine's `initialize` route, whose
    /// commit failures follow the setup-error route — the same typed
    /// diagnostic a direct invocation's `initialize` failure produces, with
    /// no catch events owed yet.
    Request(EvaluatedProxyRequest),
    /// A handoff the provider harness already committed against the shared
    /// invocation ledger. Terminal routes (`success`/`failure`/`finalize`/
    /// `start` stacks) commit while the source document's stacks are still
    /// live so a refused hop routes through the source's `failure`/`finalize`
    /// with the concrete `err`; a committed handoff then ends the source
    /// cleanly. The consumer re-prepares the resolved target directly —
    /// nothing resolves the target again.
    Committed(Box<ProxyHandoff>),
}

impl SurfacedHandoff {
    /// The inputs this handoff's target receives, whichever variant it is.
    pub fn inputs(&self) -> &Arc<CallerInputLayers> {
        match self {
            Self::Request(request) => request.inputs(),
            Self::Committed(handoff) => handoff.inputs(),
        }
    }

    /// How the document that requested this handoff reached it, whichever
    /// variant it is.
    pub fn provenance(&self) -> &ProxyProvenance {
        match self {
            Self::Request(request) => request.provenance(),
            Self::Committed(handoff) => handoff.provenance(),
        }
    }
}
