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

mod brackets;
mod documents;
mod findings;
mod report;
pub(crate) mod symbols;

pub use report::{
    Bracket, BracketEntry, ChangeClass, ChangeRow, ChangeSide, CoverageReason, CoverageRecord, CoverageScope,
    CoverageStatus, DeclarationChange, DeclarationChangeKind, DocumentReason, DocumentReasonKind, DocumentRow,
    EntryReason, FileAnalysis, FileChangeStatus, NameMatch, NextestSelector, PackageRef, Proof, REPORT_VERSION,
    ReportBase, ReportVersion, RunKind, RunStatus, SeamDecision, SeamState, SeamTrigger, SeamTriggerKind, Selector,
    SourceLocation, SourceRange, Stage, TestCandidate, UnplacedReason, Witness, WitnessKind, WitnessStep,
};
pub use report::BlastRadiusReport;
pub use findings::{
    EntryFinding, EntrySide, EntrySite, MalformedReason, SymbolCandidate, UncheckableReason, entry_diagnostic,
    error_diagnostic, listing_invalid_diagnostic, symbol_error_diagnostic,
};
pub(crate) use findings::{error_detail, symbol_error_detail};
pub use symbols::{
    AnalysisPolicy, FileSelection, IndexUnavailableReason, InvalidQueryReason, NameQuery, PUBLIC_SYMBOL_CAP,
    RefreshOutcome, SymbolIndex, SymbolQueryError, SymbolReading, SymbolRecord, SymbolRefresh, SymbolRefreshKey,
    is_symbol_input, symbol_inputs,
};

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use sniff::SniffError;
use sniff::filesystem::git::ChangedBase;
use sniff::filesystem::repo::{RepoInfo, detect_repo_structure_or_root_package};
use tree_hugger::blast_radius::{
    AdmitAll, LocalProbe, LocalReadObserver, LocalReadOutcome, PackageOwner, RepositoryRequest, Transclusion,
    repository_facts,
};
use tree_hugger::cache::SymbolCache;
use tree_hugger::change::{CachePolicy, ChangeRequestError};
use tree_hugger::package::checkout::GitPath;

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
    IncompleteHistory => "incomplete_history",
    MultipleMergeBases => "multiple_merge_bases",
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
    /// A shallow clone lacks the history to find the merge base.
    IncompleteHistory,
    /// `HEAD` and the selected tip have several best common ancestors.
    MultipleMergeBases,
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

/// The report for `request` from the in-process provider with the
/// configured Tree Hugger cache, in report order.
///
/// ## Errors
///
/// [`BlastRadiusError`] when no report can be produced.
pub fn blast_radius(request: &BlastRadiusRequest) -> Result<BlastRadiusReport, BlastRadiusError> {
    blast_radius_with(&InProcessProvider::default(), request)
}

/// The report computed in this process: Sniff discovers the checkout and
/// its packages, Tree Hugger compares and searches it, and the result is
/// mapped into the version 1 report.
///
/// Every local read the report makes outside Git is put to the caller's
/// read observer ([`Self::with_observer`]) before the path is probed,
/// listed, or read; without one every read is admitted.
#[derive(Clone, Default)]
pub struct InProcessProvider {
    cache: ProviderCache,
    observer: Option<Arc<dyn LocalReadObserver + Send>>,
}

impl std::fmt::Debug for InProcessProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("InProcessProvider")
            .field("cache", &self.cache)
            .field("observer", &self.observer.is_some())
            .finish()
    }
}

/// Whether the in-process provider uses Tree Hugger's persistent cache.
#[derive(Debug, Clone, Default)]
enum ProviderCache {
    /// `TREE_HUGGER_DB`, else `~/.tree-hugger.db`, read from the process, as
    /// `hug` uses it.
    #[default]
    Configured,
    /// The cache a caller opened from its captured inputs
    /// ([`SymbolCache::configured_from`]).
    Open(Arc<SymbolCache>),
    Disabled,
}

impl InProcessProvider {
    /// A provider that analyzes in memory only, never opening a database.
    pub fn uncached() -> Self {
        Self { cache: ProviderCache::Disabled, observer: None }
    }

    /// The provider reading through the cache `snapshot` locates, as `hug`
    /// would from the same launch: its captured `TREE_HUGGER_DB` (a relative
    /// value is relative to its request directory), else
    /// `.tree-hugger.db` in its captured home. Uncached when neither names a
    /// database; the process itself is never read.
    pub fn configured_from(snapshot: &crate::markdown::compose::RequestSnapshot) -> Self {
        let variable = snapshot.env().get("TREE_HUGGER_DB").map(std::ffi::OsString::from);
        match SymbolCache::configured_from(variable, Some(snapshot.request_dir()), snapshot.home()) {
            Ok(cache) => Self::default().with_cache(Arc::new(cache)),
            Err(_) => Self::uncached(),
        }
    }

    /// The provider reading through `cache`, which the caller located from
    /// its own captured environment and home.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<SymbolCache>) -> Self {
        self.cache = ProviderCache::Open(cache);
        self
    }

    /// The provider with `observer` admitting (and observing) every local
    /// read outside Git: the caller's read policy.
    #[must_use]
    pub fn with_observer(mut self, observer: Arc<dyn LocalReadObserver + Send>) -> Self {
        self.observer = Some(observer);
        self
    }

    fn observer(&self) -> &dyn LocalReadObserver {
        match &self.observer {
            Some(observer) => observer.as_ref(),
            None => &AdmitAll,
        }
    }
}

impl BlastRadiusProvider for InProcessProvider {
    fn report(&self, request: &BlastRadiusRequest) -> Result<BlastRadiusReport, BlastRadiusError> {
        let no_checkout = || BlastRadiusError::NoCheckout { path: request.checkout.clone() };
        let root = match sniff::filesystem::git::repo_root(&request.checkout) {
            Ok(Some(root)) => root,
            Ok(None) => return Err(no_checkout()),
            Err(_) => return Err(BlastRadiusError::GitObservationFailed { reason: GitObservationReason::Backend }),
        };
        // A checkout whose packages cannot be discovered still gets a
        // file-level report: every path is then unowned.
        let catalog = detect_repo_structure_or_root_package(&root)
            .ok()
            .flatten()
            .unwrap_or_else(|| RepoInfo { root: root.clone(), ..RepoInfo::default() });
        // A cache that cannot be located leaves the analysis uncached,
        // which searches exactly as much.
        let configured;
        let cache = match &self.cache {
            ProviderCache::Configured => {
                configured = SymbolCache::configured().ok();
                configured.as_ref()
            }
            ProviderCache::Open(cache) => Some(cache.as_ref()),
            ProviderCache::Disabled => None,
        };
        let observer = self.observer();
        let transclusions = |changed: &[GitPath]| transclusion_reads(&root, changed, observer);
        let facts = repository_facts(RepositoryRequest {
            root: &request.checkout,
            base: request.options.base.clone(),
            depth: request.options.depth,
            catalog: &catalog,
            observer,
            cache: cache.map_or(CachePolicy::Disabled, CachePolicy::Use),
            transclusions: Some(&transclusions),
        })
        .map_err(|error| change_error(error, &request.options.base, &request.checkout))?;

        let launch = |owner: &PackageOwner| launch_directory(&facts.root, owner, observer);
        let text = |path: &GitPath| read_current(&facts.root, path, observer);
        let assembled = brackets::assemble(&facts, &brackets::Lookups { launch: &launch, text: &text });
        let mut report = BlastRadiusReport::new(ReportBase {
            requested: facts.base.requested.label().to_owned(),
            commit: facts.base.commit_id.clone(),
        });
        report.changes = assembled.changes;
        report.brackets = assembled.brackets;
        report.coverage = assembled.coverage;

        let found = documents::inspect_documents(&documents::DocumentScan {
            facts: &facts,
            catalog: &catalog,
            relative_roots_from: &request.relative_roots_from,
            document_roots: request.options.document_roots.as_deref(),
            observer,
        })?;
        report.documents = found.documents;
        report.coverage.extend(found.coverage);
        report.diagnostics = found.diagnostics;
        Ok(report)
    }
}

/// The documents whose static `::file` chains reach a changed path, as
/// Tree Hugger's reader scan takes them. A changed path that is not UTF-8
/// cannot be spelled in a `::file` reference, so it has no transcluders.
fn transclusion_reads(root: &Path, changed: &[GitPath], observer: &dyn LocalReadObserver) -> Vec<Transclusion> {
    let spelled: Vec<String> =
        changed.iter().filter_map(|path| std::str::from_utf8(path.as_bytes()).ok().map(str::to_owned)).collect();
    if spelled.is_empty() {
        return Vec::new();
    }
    let git_path = |text: &str| GitPath::new(text.as_bytes()).ok();
    documents::transcluding_documents(root, &spelled, observer)
        .into_iter()
        .filter_map(|read| {
            Some(Transclusion {
                document: git_path(&read.document)?,
                target: git_path(&read.target)?,
                chain: read.chain.iter().map(|step| git_path(step)).collect::<Option<_>>()?,
            })
        })
        .collect()
}

/// The fatal error a failed Git comparison becomes.
fn change_error(error: ChangeRequestError, base: &ChangedBase, checkout: &Path) -> BlastRadiusError {
    let invalid = |reason| BlastRadiusError::InvalidBase { requested: base.label().to_owned(), reason };
    let observation = |reason| BlastRadiusError::GitObservationFailed { reason };
    match error {
        ChangeRequestError::NotARepository { .. } => BlastRadiusError::NoCheckout { path: checkout.to_path_buf() },
        ChangeRequestError::Base { source, .. } | ChangeRequestError::Repository { source } => match source {
            SniffError::UnresolvedReference { .. } => invalid(InvalidBaseReason::UnresolvedReference),
            SniffError::NonCommitReference { .. } => invalid(InvalidBaseReason::NonCommitReference),
            SniffError::NoUpstream { .. } => invalid(InvalidBaseReason::NoUpstream),
            SniffError::BaseNeedsBranch { state: "detached", .. } => invalid(InvalidBaseReason::DetachedHead),
            SniffError::BaseNeedsBranch { .. } => invalid(InvalidBaseReason::UnbornHead),
            SniffError::MissingBaseRef { .. } => invalid(InvalidBaseReason::MissingBaseRef),
            SniffError::BaseRefNotSymbolic { .. } => invalid(InvalidBaseReason::BaseRefNotSymbolic),
            SniffError::NoMergeBase { .. } => invalid(InvalidBaseReason::NoMergeBase),
            SniffError::IncompleteHistory { .. } => invalid(InvalidBaseReason::IncompleteHistory),
            SniffError::MultipleMergeBases { .. } => invalid(InvalidBaseReason::MultipleMergeBases),
            SniffError::BareRepository { .. } => observation(GitObservationReason::BareRepository),
            SniffError::MergeConflicts { .. } => observation(GitObservationReason::MergeConflicts),
            _ => observation(GitObservationReason::Backend),
        },
        ChangeRequestError::Ownership { .. } => observation(GitObservationReason::OwnershipUnverifiable),
        ChangeRequestError::BaseRead { .. } => observation(GitObservationReason::BaseObjectUnreadable),
        _ => observation(GitObservationReason::Backend),
    }
}

/// The nearest directory at or above the package (inside the checkout)
/// whose `justfile` has a `test` recipe that runs through the shared local
/// L1 runner (`_test_all` or `_test_local_all`), repository-relative; `""`
/// for the root.
fn launch_directory(root: &Path, owner: &PackageOwner, observer: &dyn LocalReadObserver) -> Option<String> {
    let mut dir = owner.dir.as_str();
    loop {
        let mut justfile = root.to_path_buf();
        justfile.extend(dir.split('/').filter(|part| !part.is_empty()));
        justfile.push("justfile");
        if let Some(bytes) = observed_read(&justfile, observer)
            && runs_shared_tests(&String::from_utf8_lossy(&bytes))
        {
            return Some(dir.to_owned());
        }
        if dir.is_empty() {
            return None;
        }
        dir = dir.rsplit_once('/').map_or("", |(parent, _)| parent);
    }
}

/// Whether the `test` recipe of `justfile` calls the shared L1 runner.
fn runs_shared_tests(justfile: &str) -> bool {
    let mut lines = justfile.lines();
    while let Some(line) = lines.next() {
        let header = line.strip_prefix("test").is_some_and(|rest| rest.starts_with([' ', ':', '\t']));
        if !header {
            continue;
        }
        return lines
            .take_while(|line| line.is_empty() || line.starts_with([' ', '\t']))
            .any(|line| line.contains("_test_local_all") || line.contains("_test_all "));
    }
    false
}

/// The current bytes of `path` under `root`, read through `observer`.
fn read_current(root: &Path, path: &GitPath, observer: &dyn LocalReadObserver) -> Option<Vec<u8>> {
    observed_read(&root.join(path.to_native_path().ok()?), observer)
}

fn observed_read(path: &Path, observer: &dyn LocalReadObserver) -> Option<Vec<u8>> {
    if !observer.admit(path, LocalProbe::Path) {
        return None;
    }
    match std::fs::read(path) {
        Ok(bytes) => {
            observer.observe(path, LocalReadOutcome::Read { bytes: bytes.len() });
            Some(bytes)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            observer.observe(path, LocalReadOutcome::Missing);
            None
        }
        Err(error) => {
            observer.observe(path, LocalReadOutcome::Failed { message: &error.to_string() });
            None
        }
    }
}
