//! The repository blast-radius report: what a working-tree change can
//! affect, from changed declarations through the tests to run in three
//! brackets to the documents that may need an edit.
//!
//! A [`BlastRadiusProvider`] computes the whole report, coverage included,
//! for one [`BlastRadiusRequest`]. Tree Hugger supplies code facts and Sniff
//! repository facts; a host may supply the same report from elsewhere
//! through the same boundary. [`blast_radius_with`] is that boundary: it
//! hands the request to a provider and returns its report in
//! [`BlastRadiusReport::normalize`] order, so every caller serializes the
//! same bytes for the same facts.

mod report;

pub use report::{
    Bracket, BracketEntry, ChangeClass, ChangeRow, ChangeSide, CoverageReason, CoverageRecord, CoverageScope,
    CoverageStatus, DeclarationChange, DeclarationChangeKind, DocumentReason, DocumentReasonKind, DocumentRow,
    EntryReason, FileAnalysis, FileChangeStatus, NameMatch, NextestSelector, PackageRef, Proof, REPORT_VERSION,
    ReportBase, ReportVersion, RunKind, RunStatus, SeamDecision, SeamState, SeamTrigger, SeamTriggerKind, Selector,
    SourceLocation, SourceRange, Stage, TestCandidate, UnplacedReason, Witness, WitnessKind, WitnessStep,
};
pub use report::BlastRadiusReport;

use std::num::NonZeroUsize;
use std::path::PathBuf;

use serde::Serialize;
use sniff::filesystem::git::ChangedBase;

/// The reference depth searched when a caller gives none.
pub const DEFAULT_DEPTH: NonZeroUsize = NonZeroUsize::new(2).expect("2 is nonzero");

/// What a caller may choose about a report. `Default` is what both
/// `claudine blast-radius` and `blast_radius()` use with no arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlastRadiusOptions {
    /// The Git base to compare against; [`ChangedBase::DefaultBranch`] (the
    /// point the branch left the default branch) by default.
    pub base: ChangedBase,
    /// Reference steps followed from each changed declaration; 2 by default.
    pub depth: NonZeroUsize,
    /// Directories scanned for documents, as authored. `None` scans the
    /// default roots; `Some(vec![])` scans nothing; any other list replaces
    /// the defaults.
    pub document_roots: Option<Vec<String>>,
}

impl Default for BlastRadiusOptions {
    fn default() -> Self {
        Self { base: ChangedBase::DefaultBranch, depth: DEFAULT_DEPTH, document_roots: None }
    }
}

/// One report request: the admitted checkout and the caller's options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlastRadiusRequest {
    /// The checkout the report describes (its root, as a file identity).
    /// The caller has already admitted it under its read policy.
    pub checkout: PathBuf,
    /// Where an explicit relative document root (`./docs`) resolves from:
    /// the launch directory for the CLI, the composing document's directory
    /// for an expression. An implicit relative root resolves from
    /// [`Self::checkout`].
    pub relative_roots_from: PathBuf,
    pub options: BlastRadiusOptions,
}

/// Why no report was produced. A fault confined to one scope is a coverage
/// record or diagnostic in the report instead.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BlastRadiusError {
    /// No Git checkout contains the requested directory.
    #[error("no Git checkout contains {}", path.display())]
    NoCheckout { path: PathBuf },
    /// The base names no local commit.
    #[error("base `{requested}` does not select a local commit ({reason})")]
    InvalidBase { requested: String, reason: InvalidBaseReason },
    /// The working tree, index, or pinned base could not be observed.
    #[error("the Git comparison failed ({reason})")]
    GitObservationFailed { reason: GitObservationReason },
    /// An explicit document root cannot be scanned.
    #[error("document root `{root}` cannot be scanned ({reason})")]
    InvalidDocumentRoot { root: String, reason: DocumentRootReason },
}

impl BlastRadiusError {
    /// The registered event code (`blast-radius/<name>`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoCheckout { .. } => "blast-radius/no-checkout",
            Self::InvalidBase { .. } => "blast-radius/invalid-base",
            Self::GitObservationFailed { .. } => "blast-radius/git-observation-failed",
            Self::InvalidDocumentRoot { .. } => "blast-radius/invalid-document-root",
        }
    }
}

/// `as_str` and `Display` for a reason enum: the snake_case token its Serde
/// form also uses.
macro_rules! reason_tokens {
    ($name:ident { $($variant:ident => $token:literal),+ $(,)? }) => {
        impl $name {
            /// The snake_case token, as serialized.
            pub fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant => $token,)+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }
    };
}

reason_tokens!(InvalidBaseReason {
    UnresolvedReference => "unresolved_reference",
    NonCommitReference => "non_commit_reference",
    NoUpstream => "no_upstream",
    DetachedHead => "detached_head",
    UnbornHead => "unborn_head",
    MissingBaseRef => "missing_base_ref",
    BaseRefNotSymbolic => "base_ref_not_symbolic",
    NoMergeBase => "no_merge_base",
});

reason_tokens!(GitObservationReason {
    BareRepository => "bare_repository",
    MergeConflicts => "merge_conflicts",
    BaseObjectUnreadable => "base_object_unreadable",
    OwnershipUnverifiable => "ownership_unverifiable",
    Backend => "backend",
});

reason_tokens!(DocumentRootReason {
    NotFound => "not_found",
    NotADirectory => "not_a_directory",
    OutsideCheckout => "outside_checkout",
    ReadDenied => "read_denied",
});

/// Why a base selects no commit. Each maps one of Sniff's typed base
/// failures; the advice in every case is to supply an existing local ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvalidBaseReason {
    /// The token names no local object; nothing is fetched.
    UnresolvedReference,
    /// The token names a tree or blob.
    NonCommitReference,
    /// `upstream` on a branch with no configured upstream.
    NoUpstream,
    /// `upstream` needs a checked-out branch and `HEAD` is detached.
    DetachedHead,
    /// `upstream` or `default` needs a commit and `HEAD` is unborn.
    UnbornHead,
    /// The tracking ref or `refs/remotes/origin/HEAD` is missing locally.
    MissingBaseRef,
    /// `refs/remotes/origin/HEAD` names an object, not a branch.
    BaseRefNotSymbolic,
    /// `HEAD` and the selected tip share no commit.
    NoMergeBase,
}

/// Why the Git comparison could not be observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GitObservationReason {
    BareRepository,
    /// The index holds unmerged entries.
    MergeConflicts,
    /// An object of the pinned base could not be read.
    BaseObjectUnreadable,
    /// A path's membership in the checkout could not be verified.
    OwnershipUnverifiable,
    /// Any other repository backend failure.
    Backend,
}

/// Why an explicit document root cannot be scanned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentRootReason {
    NotFound,
    NotADirectory,
    OutsideCheckout,
    ReadDenied,
}

/// Computes a whole report for one request.
///
/// The in-process provider builds it from Tree Hugger and Sniff; a host may
/// supply a report it holds, with the same coverage and freshness facts.
pub trait BlastRadiusProvider {
    /// The report for `request`, in any collection order.
    ///
    /// ## Errors
    ///
    /// [`BlastRadiusError`] when no report can be produced at all.
    fn report(&self, request: &BlastRadiusRequest) -> Result<BlastRadiusReport, BlastRadiusError>;
}

/// The report `provider` produces for `request`, in report order.
///
/// ## Errors
///
/// The provider's [`BlastRadiusError`].
pub fn blast_radius_with(
    provider: &dyn BlastRadiusProvider,
    request: &BlastRadiusRequest,
) -> Result<BlastRadiusReport, BlastRadiusError> {
    provider.report(request).map(BlastRadiusReport::normalized)
}
