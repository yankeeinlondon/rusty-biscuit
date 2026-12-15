//! File reference parsing and resolution.
//!
//! A file reference is a compact string descriptor (e.g. `@docs/spec.md`,
//! `&README.md`, `^docs/plan.md`) that can be resolved lazily against
//! runtime context such as the working directory, a caller-supplied repository
//! scope catalog, and configured paths.
//!
//! ## Examples
//!
//! ```rust,no_run
//! use biscuit_file::FileReference;
//!
//! // Magic reference -- searches the local tree (package, package area,
//! // repository root or launch directory) before home-based roots
//! let file_ref = FileReference::new("@docs/spec.md")?;
//! let resolved = file_ref.resolve()?;
//! if let Some(path) = resolved {
//!     println!("Found: {}", path.display());
//! }
//! # Ok::<(), biscuit_file::FileReferenceError>(())
//! ```

mod context;
pub mod error;
#[cfg(feature = "fetch")]
pub mod fetch;
mod glob;
mod lexical;
mod parse;
mod portable;
#[cfg(feature = "file-reference")]
mod resolve;

use std::path::{Path, PathBuf};

pub use error::FileReferenceError;
pub use glob::{GlobReference, GlobReferenceError};
#[cfg(feature = "file-reference")]
pub use glob::{GlobListing, PreparedGlobReference, SkippedEntry};
pub use portable::{IntentForms, PathIdentity, PortabilityPreference, RelativeRoute};
#[cfg(feature = "file-reference")]
pub use portable::{
    Attempt, AttemptOutcome, ConfigurationProblem, EnvAnchorProblem, FilterProblem, Finding, FsShadowProbe,
    InvalidTarget, NotApplicable, PORTABLE_ENV_VARIABLES, PortablePath, PortablePathError,
    PortableReference, ProbeError, ResolutionProblem, ShadowCache, ShadowProbe, SpellingProblem,
    StoredReferenceError, reference_for_stored_file,
};

#[cfg(feature = "fetch")]
pub use error::FetchError;

/// Pure path-discovery helpers shared by magic (`@`) resolution. Exposed so
/// callers can register convention magic search roots (e.g. a tool's
/// `prompts/` directories) around the resolver's intrinsic scope roots.
pub use context::{
    BaseDirOrigin, ContextAnchor, FileResolutionContext, ImplicitBases, LaunchScope, MagicPathRegistration, PackageAreaFallback,
    RepositoryScope, RepositoryScopeCatalog, RepositoryScopeCatalogError, capture_env,
    home_dir, user_cache_dir, user_cache_dir_from,
};
#[cfg(feature = "file-reference")]
pub use context::find_git_root;

/// The classified kind of a file reference.
///
/// Exposed publicly so callers can branch on reference semantics without
/// re-deriving the grammar with prefix checks such as `starts_with('@')`.
/// The recursive (`%`) modifier is carried separately by
/// [`FileReferenceClass`] because it modifies a kind rather than competing
/// with one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileReferenceKind {
    /// `./foo`, `../foo` (and their `.\`/`..\` spellings). Pinned to `cwd`.
    ExplicitRelative,
    /// A relative path without a prefix, such as `foo` or `path/to/foo`.
    ImplicitRelative,
    /// A platform-native absolute path.
    Absolute,
    /// `@foo` -- magic-root search.
    Magic,
    /// `&foo` -- repository-root resolution.
    RepositoryRoot,
    /// `^foo` -- repository-scoped, most-specific-first resolution.
    RepositoryScoped,
    /// `~`, `~/foo` (and the Windows `~\foo` spelling) -- pinned to the user's
    /// home directory. `~user` is unsupported.
    Home,
    /// `vault:foo` -- configured-vault resolution.
    Vault,
    /// `http://...` / `https://...` -- a remote URL, never a local path.
    Url,
}

/// A file reference's public classification: its [`FileReferenceKind`] plus
/// the recursive (`%`) modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileReferenceClass {
    /// The reference kind.
    pub kind: FileReferenceKind,
    /// Whether the reference carried the recursive (`%`) prefix.
    pub recursive: bool,
}

/// The provenance of the root a resolution candidate was built from.
///
/// Provenance is carried as data alongside every candidate so diagnostics and
/// completion never infer a candidate's origin from string prefixes. `Absolute`
/// marks a candidate that is the authored absolute path itself, with no joined
/// root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootProvenance {
    /// The repository (worktree) root.
    Repository,
    /// The source document's directory (`cwd`).
    Source,
    /// The package root containing `cwd`.
    PackageRoot,
    /// The package-area root containing `cwd`.
    PackageArea,
    /// The user's home directory.
    Home,
    /// A configured magic (`@`) search root.
    Magic,
    /// A configured vault root.
    Vault,
    /// The authored absolute path (no joined root).
    Absolute,
    /// The launch directory for implicit launch lookup or for an `@` chain
    /// that has no repository.
    ///
    /// Distinct from [`RootProvenance::Source`], which remains the authoring
    /// `cwd` for authoring and explicit-relative references: reusing `Source` here
    /// would let `CandidatePlanOrder::AuthoringBaseFirst` boost the wrong
    /// `@` candidate.
    LocalRoot,
}

/// Tier policy for a configured magic (`@`) root.
///
/// The tier decides where a configured root sits in the `@` chain relative to
/// the intrinsic local roots (package, package area, local root) and the home
/// directory. By default it is inferred from normalized lexical containment
/// in the local root; a caller that knows a root is a user convention (for
/// example a tool's `~/.config-tool` prompt directory) overrides it with
/// [`User`](Self::User) so the root stays in the user tier even when the
/// local tree *is* `$HOME` and containment alone cannot tell the two apart.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MagicPathTier {
    /// Infer the tier: local when the root lexically lies inside the local
    /// root (after `.`/`..` and Windows verbatim normalization), user
    /// otherwise.
    #[default]
    Inferred,
    /// Force the user tier; wins over containment inference in every layout.
    User,
}

/// One ordered `@` search root, with the provenance of where it came from.
///
/// Exposed by [`FileResolutionContext::magic_search_roots`] so diagnostics
/// can render the directories an `@` reference searches in priority order
/// without re-deriving the chain. A configured root carries
/// [`RootProvenance::Magic`]; the intrinsic roots carry their kind
/// provenances.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagicSearchRoot {
    path: PathBuf,
    provenance: RootProvenance,
}

#[cfg(feature = "file-reference")]
impl MagicSearchRoot {
    /// The normalized, absolute root directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The provenance of this root.
    pub fn provenance(&self) -> RootProvenance {
        self.provenance
    }
}

#[cfg(feature = "file-reference")]
pub(crate) fn make_magic_search_root(
    path: PathBuf,
    provenance: RootProvenance,
) -> MagicSearchRoot {
    MagicSearchRoot { path, provenance }
}

/// Ordering policy for an unprobed candidate plan.
#[cfg(feature = "file-reference")]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CandidatePlanOrder {
    /// Preserve the reference kind's normal resolution order.
    #[default]
    Resolution,
    /// Prefer candidates rooted at the authoring `cwd`
    /// ([`RootProvenance::Source`]), preserving the relative order of all
    /// source and non-source candidates. Unrelated to the tree root
    /// (`base_dir`).
    AuthoringBaseFirst,
}

/// One ordered resolution candidate: a concrete path plus the provenance of the
/// root it was derived from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionCandidate {
    path: PathBuf,
    provenance: RootProvenance,
}

impl ResolutionCandidate {
    /// The candidate path (not yet normalized to absolute).
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The provenance of the root this candidate was built from.
    pub fn provenance(&self) -> RootProvenance {
        self.provenance
    }
}

#[cfg(feature = "file-reference")]
pub(crate) fn make_candidate(path: PathBuf, provenance: RootProvenance) -> ResolutionCandidate {
    ResolutionCandidate { path, provenance }
}

/// The filesystem entry a direct reference should match.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
}

/// A selected or planned local target.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedTarget {
    pub path: PathBuf,
    pub provenance: RootProvenance,
    /// Whether the selected path matched the requested entry kind.
    pub existed: bool,
}

/// The outcome of probing a single candidate path.
///
/// A `Missing` or `NonFile` candidate advances the ordered search; an `Io`
/// disposition stops it (the underlying error is retained on the
/// [`DetailedResolution`]). `SearchRoot` marks a recursive search root rather
/// than a directly probed file.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeDisposition {
    /// The path does not exist.
    Missing,
    /// The path exists but has the wrong entry kind.
    NonFile,
    /// The path has the requested entry kind, or is a missing location
    /// the caller declared present
    /// ([`FileReference::resolve_detailed_with_presence`]) -- the winner.
    Matched,
    /// Probing failed with an I/O error other than not-found; the search stops.
    Io(std::io::ErrorKind),
    /// A recursive search root walked for matches, not a direct file probe.
    SearchRoot,
}

/// One attempted candidate paired with its probe disposition.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedCandidate {
    candidate: ResolutionCandidate,
    disposition: ProbeDisposition,
}

#[cfg(feature = "file-reference")]
impl ProbedCandidate {
    /// The candidate that was probed.
    pub fn candidate(&self) -> &ResolutionCandidate {
        &self.candidate
    }

    /// The disposition of the probe.
    pub fn disposition(&self) -> ProbeDisposition {
        self.disposition
    }
}

#[cfg(feature = "file-reference")]
pub(crate) fn make_probed(
    candidate: ResolutionCandidate,
    disposition: ProbeDisposition,
) -> ProbedCandidate {
    ProbedCandidate {
        candidate,
        disposition,
    }
}

/// The typed classification of a resolution that did not match.
///
/// This is the failure taxonomy the error-propagation pipeline projects into
/// `err.detail.failure`; it must not be re-derived from [`FileReferenceKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionFailure {
    /// The reference syntax or an anchoring invariant was invalid (e.g. an
    /// interpolated absolute reference that did not expand to an absolute path).
    InvalidReference,
    /// A required context anchor was absent (home, vault, repository, package,
    /// or an interpolation variable).
    MissingContext,
    /// No candidate resolved to a regular file.
    NoMatch,
    /// A candidate probe hit a permission or other I/O failure.
    Io,
    /// A remote URL reference has no local filesystem candidate.
    UnsupportedRemote,
}

impl ResolutionFailure {
    /// The hint a failure of this class carries for the reference spelled
    /// `reference`: present only for a [`NoMatch`](Self::NoMatch) whose text
    /// contains `*`, `?`, or `[`.
    ///
    /// A file reference never reads glob syntax, so `docs/*.md` names a file
    /// called `*.md`. Every consumer that reports a single-file miss appends
    /// this hint to its message, so the literal reading is explained in one
    /// wording everywhere and no consumer tests for wildcards itself.
    ///
    /// ## Examples
    ///
    /// ```
    /// use biscuit_file::ResolutionFailure;
    ///
    /// assert!(ResolutionFailure::NoMatch.glob_hint("docs/*.md").is_some());
    /// assert!(ResolutionFailure::NoMatch.glob_hint("docs/missing.md").is_none());
    /// assert!(ResolutionFailure::Io.glob_hint("docs/*.md").is_none());
    /// ```
    pub fn glob_hint(self, reference: &str) -> Option<&'static str> {
        (self == Self::NoMatch && reference.contains(['*', '?', '['])).then_some(GLOB_HINT)
    }
}

/// The terminal outcome of a detailed resolution.
#[cfg(feature = "file-reference")]
#[derive(Debug)]
pub enum DetailedOutcome {
    /// A candidate matched; carries the resolved absolute path.
    Matched(PathBuf),
    /// Resolution did not produce a match, with a typed classification.
    Failed(ResolutionFailure),
}

/// The detailed outcome of resolving a reference against a
/// [`FileResolutionContext`].
///
/// Retains everything the typed error-propagation pipeline needs to render an
/// ordered, candidate-aware diagnostic without parsing prose: the raw authored
/// reference, its parsed class, the `cwd`/source anchors, the repository root the
/// search anchored on (when a root was used), every attempted candidate with its
/// probe disposition, and the underlying [`FileReferenceError`] when one exists.
///
/// A no-match is a typed [`DetailedOutcome::Failed`] carrying
/// [`ResolutionFailure::NoMatch`], never a silent `Ok(None)`.
#[cfg(feature = "file-reference")]
#[derive(Debug)]
pub struct DetailedResolution {
    raw: String,
    class: FileReferenceClass,
    effective_kind: FileReferenceKind,
    cwd: PathBuf,
    source_path: Option<PathBuf>,
    repository_root: Option<PathBuf>,
    candidates: Vec<ProbedCandidate>,
    search_roots: Vec<PathBuf>,
    boundary: Option<resolve::SelectionBoundary>,
    outcome: DetailedOutcome,
    error: Option<FileReferenceError>,
}

#[cfg(feature = "file-reference")]
impl DetailedResolution {
    /// The raw authored reference string.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// The parsed classification of the reference.
    pub fn class(&self) -> FileReferenceClass {
        self.class
    }

    /// The filesystem-anchoring kind that actually drove resolution.
    ///
    /// Equal to `class().kind` for most references. It differs only when
    /// environment interpolation reclassified a local anchoring reference: an
    /// implicit `{{DIR}}/x.md` whose `DIR` expanded to an absolute path is
    /// authored [`FileReferenceKind::ImplicitRelative`] yet resolves as
    /// [`FileReferenceKind::Absolute`]. Diagnostics expose both so the effective
    /// behavior is honest without hiding the authored intent.
    pub fn effective_kind(&self) -> FileReferenceKind {
        self.effective_kind
    }

    /// The working directory relative references resolved against.
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// The source document/file, when one was supplied on the context.
    pub fn source_path(&self) -> Option<&Path> {
        self.source_path.as_deref()
    }

    /// The repository root the search anchored on, when a root was used or
    /// supplied.
    pub fn repository_root(&self) -> Option<&Path> {
        self.repository_root.as_deref()
    }

    /// The ordered candidates attempted, each with its probe disposition.
    ///
    /// For a recursive reference these are the search roots
    /// ([`ProbeDisposition::SearchRoot`]) rather than direct file probes.
    pub fn candidates(&self) -> &[ProbedCandidate] {
        &self.candidates
    }

    /// The location of every candidate probed as a file, in probe order, up to
    /// and including the one that matched or stopped the search.
    ///
    /// Each path is absolute and normalized by the same lexical rule as
    /// [`matched_path`](Self::matched_path), never canonicalized, so a missing
    /// candidate still has a stable spelling. Recursive search roots
    /// ([`ProbeDisposition::SearchRoot`]) are not file probes and are omitted.
    pub fn probed_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.candidates
            .iter()
            .filter(|probed| probed.disposition != ProbeDisposition::SearchRoot)
            .map(|probed| resolve::normalize_absolute(probed.candidate.path(), &self.cwd))
    }

    /// The folders a recursive reference searched, in search order, spelled
    /// as [`probed_paths`](Self::probed_paths) spells files. A file created
    /// below one may become the match. Empty for any other reference.
    ///
    /// Leading `../` hops and an absolute reference's own folder are applied,
    /// so for `%../x.md` this is the parent of the [`candidates`](Self::candidates)
    /// root. A search that failed still reports those it is allowed to search,
    /// so that a caller can notice what would let it succeed.
    pub fn search_roots(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.search_roots.iter().cloned()
    }

    /// The terminal outcome.
    pub fn outcome(&self) -> &DetailedOutcome {
        &self.outcome
    }

    /// The underlying [`FileReferenceError`], present for every failure except
    /// [`ResolutionFailure::NoMatch`].
    pub fn error(&self) -> Option<&FileReferenceError> {
        self.error.as_ref()
    }

    /// The resolved absolute path when the reference matched.
    pub fn matched_path(&self) -> Option<&Path> {
        match &self.outcome {
            DetailedOutcome::Matched(p) => Some(p),
            DetailedOutcome::Failed(_) => None,
        }
    }

    /// The matched entry as a [`SelectedLocalTarget`], which keeps the
    /// containment rule this resolution applied so a later use can check the
    /// same rule again; `None` when nothing matched.
    ///
    /// For a recursive (`%`) reference the provenance is that of the search
    /// root holding the match.
    pub fn selected_local_target(&self) -> Option<SelectedLocalTarget> {
        let path = self.matched_path()?;
        let identity = PathIdentity::new(path);
        let provenance = self
            .candidates
            .iter()
            .rev()
            .find(|probed| match probed.disposition {
                ProbeDisposition::Matched => true,
                ProbeDisposition::SearchRoot => identity.starts_with(&PathIdentity::new(
                    &resolve::normalize_absolute(probed.candidate.path(), &self.cwd),
                )),
                _ => false,
            })
            .map_or(RootProvenance::Absolute, |probed| probed.candidate.provenance);
        Some(SelectedLocalTarget {
            path: path.to_path_buf(),
            provenance,
            reference: self.raw.clone(),
            boundary: self.boundary.clone(),
        })
    }

    /// [`ResolutionFailure::glob_hint`] for this outcome and reference:
    /// `None` for a match, any other failure, or text without `*`, `?`, or
    /// `[`.
    pub fn glob_hint(&self) -> Option<&'static str> {
        match self.outcome {
            DetailedOutcome::Failed(failure) => failure.glob_hint(&self.raw),
            DetailedOutcome::Matched(_) => None,
        }
    }

    /// Project the detailed outcome onto the legacy convenience shape.
    ///
    /// A match yields `Ok(Some(path))`, a no-match yields `Ok(None)`, and every
    /// other failure yields its underlying `Err`. The ordered candidate plan is
    /// discarded; callers needing it must hold the [`DetailedResolution`].
    pub fn into_convenience(self) -> Result<Option<PathBuf>, FileReferenceError> {
        match self.outcome {
            DetailedOutcome::Matched(p) => Ok(Some(p)),
            DetailedOutcome::Failed(ResolutionFailure::NoMatch) => Ok(None),
            // A non-`NoMatch` failure always carries its underlying error; the
            // `raw`-based fallback only guards against an internally
            // inconsistent construction.
            DetailedOutcome::Failed(_) => {
                Err(self.error.unwrap_or(FileReferenceError::InvalidSyntax(self.raw)))
            }
        }
    }
}

/// The local entry a reference selected, held apart from any text that
/// describes it.
///
/// The [`path`](Self::path) is absolute and lexically normalized, never
/// canonicalized: a symbolic link keeps its own name. The selection keeps the
/// reference as written and the containment rule the selecting context
/// applied, so [`check_containment`](Self::check_containment) and
/// [`probe_file`](Self::probe_file) judge a later use by the rule of the site
/// that selected it rather than the site that uses it. Holding a selection
/// grants no access by itself.
///
/// Produced by [`DetailedResolution::selected_local_target`] for an entry
/// found on disk and by [`FileReference::plan_local_target`] for one that may
/// not exist yet.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedLocalTarget {
    path: PathBuf,
    provenance: RootProvenance,
    reference: String,
    boundary: Option<resolve::SelectionBoundary>,
}

#[cfg(feature = "file-reference")]
impl SelectedLocalTarget {
    /// The selected entry: absolute, lexically normalized, not canonicalized.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The provenance of the root the entry was selected under.
    pub fn provenance(&self) -> RootProvenance {
        self.provenance
    }

    /// The reference as written, for diagnostics.
    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// Check the entry against the selecting context's containment rule as
    /// the filesystem is now: lexically, and where its deepest existing
    /// ancestor really leads, so a link retargeted since selection is caught.
    /// A selection made with no rule (an absolute reference) always passes.
    ///
    /// ## Errors
    ///
    /// The escape error the resolver reports for that rule
    /// ([`FileReferenceError::RelativeTreeEscape`] or
    /// [`FileReferenceError::RepositoryEscape`]), or
    /// [`FileReferenceError::Io`] when an ancestor cannot be inspected.
    pub fn check_containment(&self) -> Result<(), FileReferenceError> {
        match &self.boundary {
            Some(boundary) => resolve::validate_containment(boundary.as_boundary(), &self.reference, &self.path),
            None => Ok(()),
        }
    }

    /// Check containment, then probe the entry for a regular file, following
    /// links as resolution does.
    ///
    /// Returns [`ProbeDisposition::Matched`] for a regular file,
    /// [`ProbeDisposition::Missing`] for nothing there, and
    /// [`ProbeDisposition::NonFile`] for another kind of entry; no other
    /// disposition is produced.
    ///
    /// ## Errors
    ///
    /// The errors of [`check_containment`](Self::check_containment), and
    /// [`FileReferenceError::Io`] for a probe that fails for another reason
    /// than absence.
    pub fn probe_file(&self) -> Result<ProbeDisposition, FileReferenceError> {
        self.check_containment()?;
        resolve::probe_selected_file(&self.path)
    }
}

/// The text [`ResolutionFailure::glob_hint`] returns.
const GLOB_HINT: &str = "`*`, `?`, and `[` are literal in a file reference; \
    to match a set of files, use a form that accepts a glob reference (for example `::file-links`)";

/// Entry form for a partial completion token.
///
/// Corresponds to the subset of [`FileReferenceKind`] variants that
/// [`FileReference::complete_partial`] supports.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionEntryForm {
    /// `@`-prefixed magic path. Roots follow the `@` chain's tier order:
    /// local configured prepends, the package root, the package-area root,
    /// the local root (repository root, or the request directory when there
    /// is none), local configured appends, user configured prepends, the
    /// user's home directory, then user configured appends.
    Magic,
    /// `&`-prefixed path rooted at the repository.
    RepositoryRoot,
    /// `^`-prefixed path searched through package, area, and repository roots.
    RepositoryScoped,
    /// Implicit relative path. Roots follow the context's [lookup policy](ImplicitBases).
    ImplicitRelative,
}

/// Expansion of a partial completion token.
///
/// Returned by [`FileReference::complete_partial`] for supported tokens.
/// Exposes the absolute directories a completion
/// consumer should enumerate, the partial filename being matched, and the
/// prefix the shell will re-insert in front of each emitted candidate.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone)]
pub struct PartialCompletion {
    entry_form: CompletionEntryForm,
    roots: Vec<PathBuf>,
    active_segment: String,
    rendered_prefix: String,
}

#[cfg(feature = "file-reference")]
impl PartialCompletion {
    /// The classified entry form of the token.
    pub fn entry_form(&self) -> CompletionEntryForm {
        self.entry_form
    }

    /// Absolute directories the caller should enumerate candidates from.
    ///
    /// Each root already has the scope (everything before the active
    /// segment) appended. Callers should not assume these directories
    /// exist on the filesystem; non-existent roots should simply yield
    /// no candidates.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// The partial filename after the last `/` in the token.
    ///
    /// Empty for tokens that end with `/` or for the bare-sigil token `@`.
    pub fn active_segment(&self) -> &str {
        &self.active_segment
    }

    /// The string to render before each matched filename in the emitted
    /// completion candidate.
    ///
    /// For `Magic` tokens this preserves the leading `@` and the scope
    /// (e.g. `@prompts/`); for `ImplicitRelative` tokens it is just the
    /// scope (e.g. `prompts/`), and may be empty when the user has typed
    /// no `/`.
    pub fn rendered_prefix(&self) -> &str {
        &self.rendered_prefix
    }
}

#[cfg(feature = "file-reference")]
pub(crate) fn make_partial_completion(
    entry_form: CompletionEntryForm,
    roots: Vec<PathBuf>,
    active_segment: String,
    rendered_prefix: String,
) -> PartialCompletion {
    PartialCompletion {
        entry_form,
        roots,
        active_segment,
        rendered_prefix,
    }
}

/// The resolved target of a file reference.
///
/// Distinguishes between local filesystem paths and remote URLs so callers
/// can handle each appropriately.
#[cfg(feature = "file-reference")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// A local filesystem path.
    Local(PathBuf),
    /// A remote HTTP(S) URL.
    #[cfg(feature = "url")]
    Remote(::url::Url),
}

/// Position for magic path insertion.
///
/// Positions are resolved within a tier: a `Start` root precedes and an
/// `End` root follows that tier's intrinsic roots. Which tier a root lands
/// in — local (before all home-based roots) or user (after the local tier) —
/// follows from [`MagicPathTier`] and the launch local root, not from this
/// position.
///
/// ## Examples
///
/// ```rust,no_run
/// use biscuit_file::{FileReference, PathPosition};
///
/// let file_ref = FileReference::new("@config.toml")?
///     .add_magic_path("/opt/configs", PathPosition::Start)
///     .add_magic_path("/etc/defaults", PathPosition::End);
/// # Ok::<(), biscuit_file::FileReferenceError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathPosition {
    /// Insert before that tier's default search roots.
    Start,
    /// Insert after that tier's default search roots.
    End,
}

/// A parsed file reference with lazy resolution.
///
/// Construction parses the reference string syntactically. Resolution is
/// deferred to the `resolve()` or `resolve_relative()` methods, which
/// inspect the filesystem and environment at call time.
///
/// ## Examples
///
/// ```rust,no_run
/// use biscuit_file::FileReference;
///
/// // Relative path
/// let file_ref = FileReference::new("./README.md")?;
/// assert_eq!(file_ref.raw(), "./README.md");
///
/// // Magic reference with vault
/// let file_ref = FileReference::new("vault:notes/today.md")?
///     .add_vault("/path/to/vault");
/// let resolved = file_ref.resolve()?;
/// # Ok::<(), biscuit_file::FileReferenceError>(())
/// ```
#[derive(Debug, Clone)]
pub struct FileReference {
    raw: String,
    parsed: ParsedReference,
    // Only resolution reads the configured roots.
    #[cfg_attr(not(feature = "file-reference"), allow(dead_code))]
    magic_paths: MagicPathList,
    #[cfg_attr(not(feature = "file-reference"), allow(dead_code))]
    vault_roots: Vec<PathBuf>,
}

impl FileReference {
    /// Parse a file reference string.
    ///
    /// This is the passive structural validator for every reference kind: it
    /// reads no filesystem, environment, configuration, or network, and its
    /// verdict is the same on every host OS. `Ok` means the string is
    /// well-formed, not that it resolves (a Windows path parses on macOS, and
    /// an unset `{{NAME}}` variable fails only at resolution).
    ///
    /// ## Errors
    ///
    /// Returns `FileReferenceError::InvalidSyntax` for malformed syntax: an
    /// empty string, a NUL character, a malformed sigil or template, a URL
    /// without a host (`https://`), a recursive URL (`%https://…`), or an
    /// empty or rooted vault path (`vault:`, `vault:/etc/hosts`).
    /// `UnsupportedScheme` and `UnsupportedUserHome` reject the other
    /// unsupported forms.
    pub fn new(raw: &str) -> Result<Self, FileReferenceError> {
        let parsed = parse::parse(raw)?;
        Ok(Self {
            raw: raw.to_string(),
            parsed,
            magic_paths: MagicPathList::default(),
            vault_roots: Vec::new(),
        })
    }

    /// The original reference string.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// The public classification of this reference.
    ///
    /// Callers must use this rather than re-parsing the raw string with prefix
    /// checks; `FileReference` is the single grammar authority.
    pub fn class(&self) -> FileReferenceClass {
        FileReferenceClass {
            kind: self.parsed.kind.public_kind(),
            recursive: self.parsed.recursive,
        }
    }

    /// The authored payload: the reference text after the recursive (`%`)
    /// modifier, the kind's sigil (`@`, `&`, `^`, `~`, `vault:`), and the
    /// separator the grammar accepts after that sigil.
    ///
    /// `@missing.md`, `@/missing.md`, and `%@/missing.md` all have the payload
    /// `missing.md`; `@@name.md` has the payload `@name.md`. A kind without a
    /// sigil (explicit or implicit relative, absolute, URL) keeps its whole
    /// text. Environment templates are returned unexpanded.
    ///
    /// ## Examples
    ///
    /// ```
    /// use biscuit_file::FileReference;
    ///
    /// assert_eq!(FileReference::new("%@/prompts/x.md")?.payload(), "prompts/x.md");
    /// assert_eq!(FileReference::new("@@name.md")?.payload(), "@name.md");
    /// # Ok::<(), biscuit_file::FileReferenceError>(())
    /// ```
    pub fn payload(&self) -> &str {
        &self.parsed.authored[self.parsed.payload_offset..]
    }

    /// The names of the `{{NAME}}` environment variables the reference
    /// interpolates, in authored order, each as often as it is written.
    ///
    /// ## Examples
    ///
    /// ```
    /// use biscuit_file::FileReference;
    ///
    /// assert_eq!(FileReference::new("{{VAULT}}/notes/{{DAY}}.md")?.env_variables(), ["VAULT", "DAY"]);
    /// assert!(FileReference::new("./notes.md")?.env_variables().is_empty());
    /// # Ok::<(), biscuit_file::FileReferenceError>(())
    /// ```
    pub fn env_variables(&self) -> Vec<&str> {
        self.parsed
            .kind
            .template()
            .segments
            .iter()
            .filter_map(|segment| match segment {
                TemplateSegment::EnvVar(name) => Some(name.as_str()),
                TemplateSegment::Literal(_) => None,
            })
            .collect()
    }

    /// Add a custom search path for magic (`@`) references, with its tier
    /// inferred from containment in the local root.
    ///
    /// For the ambient [`resolve`](Self::resolve) form a relative root is
    /// interpreted against the process working directory; for
    /// [`resolve_from`](Self::resolve_from) it is interpreted against `cwd`
    /// rather than the process working directory. See
    /// [`FileResolutionContext::add_magic_path`] for the full tier contract.
    pub fn add_magic_path(mut self, path: impl Into<PathBuf>, position: PathPosition) -> Self {
        let entry = (path.into(), MagicPathTier::Inferred);
        match position {
            PathPosition::Start => self.magic_paths.prepend.push(entry),
            PathPosition::End => self.magic_paths.append.push(entry),
        }
        self
    }

    /// Add a vault root for `vault:` references.
    pub fn add_vault(mut self, path: impl Into<PathBuf>) -> Self {
        self.vault_roots.push(path.into());
        self
    }
}

#[cfg(feature = "file-reference")]
impl FileReference {
    /// Resolve the reference to an absolute filesystem path.
    ///
    /// Uses the ambient process working directory for relative, `@`, `&`, and
    /// `^` lookups. When the reference comes from a document or file whose
    /// own location should drive resolution, prefer [`resolve_from`].
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(path))` -- the reference resolved to an existing file
    /// - `Ok(None)` -- the reference is well-formed but no matching file was found
    ///
    /// ## Errors
    ///
    /// Returns an error if resolution requires state that cannot be determined
    /// (e.g. missing environment variable, vault not configured).
    ///
    /// [`resolve_from`]: Self::resolve_from
    pub fn resolve(&self) -> Result<Option<PathBuf>, FileReferenceError> {
        let ctx = context::ResolutionContext::from_ambient()?;
        resolve::resolve(&self.parsed, &self.magic_paths, &self.vault_roots, &ctx)
    }

    /// Resolve the reference treating `cwd` as the working directory.
    ///
    /// This overrides the ambient process CWD used for relative, `@` (magic),
    /// `&` (repository-root), and `^` (repository-scoped) lookups. Use this
    /// when a reference
    /// appears inside a document or file and should be resolved relative
    /// to *that file's* location rather than wherever the current process
    /// happens to be running.
    ///
    /// HOME and environment variables are still read from the live
    /// process state.
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(path))` -- the reference resolved to an existing file
    /// - `Ok(None)` -- the reference is well-formed but no matching file was found
    ///
    /// ## Errors
    ///
    /// Returns an error if resolution requires state that cannot be
    /// determined (e.g. missing environment variable, vault not configured).
    pub fn resolve_from(&self, cwd: &Path) -> Result<Option<PathBuf>, FileReferenceError> {
        let ctx = context::ResolutionContext::from_cwd(cwd)?;
        resolve::resolve(&self.parsed, &self.magic_paths, &self.vault_roots, &ctx)
    }

    /// Resolve the reference against an explicit [`FileResolutionContext`].
    ///
    /// Unlike [`resolve`] and [`resolve_from`], this reads **no** ambient
    /// process state during candidate construction: the working directory, home
    /// directory, environment snapshot, repository root, and magic/vault roots
    /// all come from the context. This is the document-backed resolution entry
    /// point that Claudine and Darkmatter drive with a `sniff`-discovered
    /// worktree root.
    ///
    /// The context's magic and vault roots are authoritative here; any roots
    /// configured on the `FileReference` itself (via [`add_magic_path`] /
    /// [`add_vault`]) apply only to the ambient [`resolve`]/[`resolve_from`]
    /// paths.
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(path))` -- the reference resolved to an existing file
    /// - `Ok(None)` -- the reference is well-formed but no matching file was found
    ///
    /// ## Errors
    ///
    /// Returns [`FileReferenceError::RepositoryRootNotContainingSource`] when a
    /// caller-supplied repository root does not contain the `cwd`, and typed
    /// missing-context errors (e.g. [`FileReferenceError::MissingHomeContext`])
    /// when a required anchor is absent.
    ///
    /// [`resolve`]: Self::resolve
    /// [`resolve_from`]: Self::resolve_from
    /// [`add_magic_path`]: Self::add_magic_path
    /// [`add_vault`]: Self::add_vault
    pub fn resolve_in_context(
        &self,
        ctx: &FileResolutionContext,
    ) -> Result<Option<PathBuf>, FileReferenceError> {
        self.resolve_detailed(ctx).into_convenience()
    }

    /// Resolve against an explicit context, returning the full detailed outcome.
    ///
    /// This is the context-aware detailed operation: it retains the parsed
    /// class, the ordered candidate plan with per-candidate probe dispositions,
    /// the repository root the search anchored on, and the underlying typed
    /// error. Diagnostics and completion consume this rather than the
    /// `Ok(None)`-collapsing convenience methods, which discard the candidate
    /// plan D8 requires.
    ///
    /// Unlike [`resolve_in_context`], this never returns `Err`: every failure --
    /// including an invalid context, a missing anchor, or an I/O probe failure --
    /// is a typed [`DetailedOutcome::Failed`] with the underlying error attached.
    ///
    /// [`resolve_in_context`]: Self::resolve_in_context
    pub fn resolve_detailed(&self, ctx: &FileResolutionContext) -> DetailedResolution {
        self.resolve_detailed_as(ctx, EntryKind::File)
    }

    /// Resolve a reference against the requested entry kind. Recursive
    /// references search for files only.
    pub fn resolve_detailed_as(&self, ctx: &FileResolutionContext, kind: EntryKind) -> DetailedResolution {
        self.resolve_detailed_inner(ctx, kind, &mut |_| true, &mut |_| false)
    }

    /// Select a local target, including one that does not exist yet. On a
    /// launch-relative miss, use the first candidate with an existing parent
    /// directory. If no parent exists, use the first candidate.
    ///
    /// ## Errors
    ///
    /// Returns a typed resolution failure for invalid references, recursive
    /// references, and filesystem errors.
    pub fn plan_target(
        &self,
        ctx: &FileResolutionContext,
        kind: EntryKind,
    ) -> Result<PlannedTarget, FileReferenceError> {
        if self.class().recursive {
            return Err(FileReferenceError::InvalidSyntax(format!(
                "recursive reference `{}` has no single planned target", self.raw
            )));
        }
        let detailed = self.resolve_detailed_as(ctx, kind);
        if let Some(error) = detailed.error {
            return Err(error);
        }
        if let DetailedOutcome::Matched(path) = detailed.outcome
            && let Some(matched) = detailed.candidates.last()
        {
            return Ok(PlannedTarget {
                path,
                provenance: matched.candidate().provenance(),
                existed: true,
            });
        }
        let mut candidates = detailed.candidates.iter().map(ProbedCandidate::candidate);
        let first = candidates.next().ok_or_else(|| FileReferenceError::InvalidSyntax(
            format!("reference `{}` has no local target", self.raw),
        ))?;
        let mut selected = first;
        if ctx.implicit_bases() == ImplicitBases::Launch
            && detailed.effective_kind == FileReferenceKind::ImplicitRelative
        {
            for candidate in std::iter::once(first).chain(candidates) {
                let path = resolve::normalize_components(candidate.path());
                if let Some(parent) = path.parent() && resolve::parent_directory_exists(parent)? {
                    selected = candidate;
                    break;
                }
            }
        }
        Ok(PlannedTarget {
            path: resolve::normalize_components(selected.path()),
            provenance: selected.provenance(),
            existed: false,
        })
    }

    /// Select the local file this reference names without probing for it:
    /// the first candidate of its plan with the authoring `cwd`'s candidates
    /// first ([`CandidatePlanOrder::AuthoringBaseFirst`]).
    ///
    /// Only the lexical containment check runs, so a selection through a link
    /// that leads out is caught when the target is used
    /// ([`SelectedLocalTarget::check_containment`]). Unlike
    /// [`plan_target`](Self::plan_target), nothing on disk changes the choice.
    ///
    /// ## Errors
    ///
    /// [`FileReferenceError::InvalidSyntax`] for a recursive (`%`) reference,
    /// which needs a search to select anything;
    /// [`FileReferenceError::RemoteNotLocal`] for a URL; otherwise the typed
    /// errors of [`candidate_plan`](Self::candidate_plan), including a
    /// candidate that escapes its boundary as written.
    pub fn plan_local_target(&self, ctx: &FileResolutionContext) -> Result<SelectedLocalTarget, FileReferenceError> {
        if self.class().recursive {
            return Err(FileReferenceError::InvalidSyntax(format!(
                "recursive reference `{}` needs a search to select a file", self.raw
            )));
        }
        if self.class().kind == FileReferenceKind::Url {
            return Err(FileReferenceError::RemoteNotLocal(self.raw.clone()));
        }
        ctx.validate()?;
        let internal = context::ResolutionContext::from_context(ctx);
        let (candidates, boundary) =
            resolve::candidate_plan_with_boundary(&self.parsed, ctx.magic_paths(), ctx.vault_roots(), &internal)?;
        let selected = candidates
            .iter()
            .find(|candidate| candidate.provenance() == RootProvenance::Source)
            .or_else(|| candidates.first())
            .ok_or_else(|| FileReferenceError::InvalidSyntax(format!("reference `{}` has no local target", self.raw)))?;
        Ok(SelectedLocalTarget {
            path: resolve::normalize_absolute(selected.path(), ctx.cwd()),
            provenance: selected.provenance(),
            reference: self.raw.clone(),
            boundary,
        })
    }

    /// [`resolve_detailed`](Self::resolve_detailed), asking `admit` about each
    /// location immediately before it is touched, so a caller that must
    /// approve every filesystem access is asked only about the locations the
    /// ordered search actually reaches.
    ///
    /// A direct candidate is admitted before its containment check and its
    /// probe; the search stops at the first match, so a later candidate is
    /// never asked about. A recursive (`%`) reference lists every search root
    /// before choosing, so each root is admitted before the walk starts. Each
    /// path is spelled as [`DetailedResolution::probed_paths`] reports it.
    ///
    /// ## Errors
    ///
    /// The first error `admit` returns; nothing further is probed and the
    /// partial resolution is discarded.
    pub fn resolve_detailed_admitted<E>(
        &self,
        ctx: &FileResolutionContext,
        admit: impl FnMut(&Path) -> Result<(), E>,
    ) -> Result<DetailedResolution, E> {
        self.resolve_detailed_with_presence(ctx, admit, |_| false)
    }

    /// [`resolve_detailed_admitted`](Self::resolve_detailed_admitted), also
    /// asking `present` about each direct candidate that holds nothing on
    /// disk, so a caller holding files that are not saved yet (an editor's
    /// open buffers) has them found where they would be once saved.
    ///
    /// `present` is asked only after the candidate was admitted, passed its
    /// containment check, and was probed missing, never about a candidate
    /// that holds a directory, so a file on disk still wins at its own
    /// candidate and a location outside the reference's boundary is never
    /// offered. `true` ends the search there: the candidate is recorded as
    /// [`ProbeDisposition::Matched`] and is the
    /// [`matched_path`](DetailedResolution::matched_path), and no later
    /// candidate is admitted or probed. A recursive (`%`) reference walks
    /// only the disk and never asks `present`. Each path is spelled as
    /// [`DetailedResolution::probed_paths`] reports it.
    ///
    /// ## Errors
    ///
    /// The first error `admit` returns; nothing further is probed and the
    /// partial resolution is discarded.
    pub fn resolve_detailed_with_presence<E>(
        &self,
        ctx: &FileResolutionContext,
        mut admit: impl FnMut(&Path) -> Result<(), E>,
        mut present: impl FnMut(&Path) -> bool,
    ) -> Result<DetailedResolution, E> {
        let mut refusal = None;
        let detailed = self.resolve_detailed_inner(
            ctx,
            EntryKind::File,
            &mut |path| match admit(path) {
                Ok(()) => true,
                Err(error) => {
                    refusal = Some(error);
                    false
                }
            },
            &mut present,
        );
        match refusal {
            Some(error) => Err(error),
            None => Ok(detailed),
        }
    }

    fn resolve_detailed_inner(
        &self,
        ctx: &FileResolutionContext,
        kind: EntryKind,
        admit: &mut dyn FnMut(&Path) -> bool,
        present: &mut dyn FnMut(&Path) -> bool,
    ) -> DetailedResolution {
        let class = self.class();
        let cwd = ctx.cwd().to_path_buf();
        let source_path = ctx.source_path().map(Path::to_path_buf);

        if let Err(error) = ctx.validate() {
            return DetailedResolution {
                raw: self.raw.clone(),
                class,
                // Validation fails before any interpolation, so the authored
                // kind is the effective kind.
                effective_kind: class.kind,
                cwd,
                source_path,
                repository_root: ctx.repository_root().map(Path::to_path_buf),
                candidates: Vec::new(),
                search_roots: Vec::new(),
                boundary: None,
                outcome: DetailedOutcome::Failed(ResolutionFailure::MissingContext),
                error: Some(error),
            };
        }

        let internal = context::ResolutionContext::from_context(ctx);
        let core = resolve::resolve_core(
            &self.parsed,
            ctx.magic_paths(),
            ctx.vault_roots(),
            &internal,
            kind,
            admit,
            present,
        );

        let effective_kind = core.effective_kind.unwrap_or(class.kind);
        let (outcome, error) = core.outcome.into_parts();
        DetailedResolution {
            raw: self.raw.clone(),
            class,
            effective_kind,
            cwd,
            source_path,
            repository_root: core.repository_root,
            candidates: core.candidates,
            search_roots: core.search_roots,
            boundary: core.boundary,
            outcome,
            error,
        }
    }

    /// Build the ordered candidate plan for this reference without probing the
    /// filesystem.
    ///
    /// Exposes the exact candidates (or, for a recursive reference, the search
    /// roots) that resolution would attempt, each carrying its
    /// [`RootProvenance`]. This is the separable builder diagnostics,
    /// completion, and tests inspect without reimplementing the algorithm.
    ///
    /// ## Errors
    ///
    /// Returns the typed error when the context is invalid or a required anchor
    /// (interpolation variable, vault, home, repository) cannot be established.
    pub fn candidate_plan(
        &self,
        ctx: &FileResolutionContext,
    ) -> Result<Vec<ResolutionCandidate>, FileReferenceError> {
        ctx.validate()?;
        let internal = context::ResolutionContext::from_context(ctx);
        resolve::candidate_plan(
            &self.parsed,
            ctx.magic_paths(),
            ctx.vault_roots(),
            &internal,
        )
    }

    /// The [`payload`](Self::payload) with its `{{VAR}}` placeholders expanded
    /// from `ctx`'s environment snapshot: the text resolution itself searches
    /// for, read without touching the filesystem.
    ///
    /// A caller that judges a reference by its filename or extension before
    /// resolving it (or after it resolves to nothing) reads this rather than
    /// the authored text, whose placeholders may supply either. For a
    /// recursive (`%`) reference it is the relative path every match ends in.
    ///
    /// ## Examples
    ///
    /// ```
    /// use std::collections::HashMap;
    /// use biscuit_file::{FileReference, FileResolutionContext};
    ///
    /// let env = HashMap::from([("DATA_EXT".to_string(), "yaml".to_string())]);
    /// let ctx = FileResolutionContext::from_snapshot("/work", None, env);
    /// let reference = FileReference::new("%data/optional.{{DATA_EXT}}")?;
    /// assert_eq!(reference.interpolated_payload(&ctx)?, "data/optional.yaml");
    /// # Ok::<(), biscuit_file::FileReferenceError>(())
    /// ```
    ///
    /// ## Errors
    ///
    /// `MissingEnvironmentVariable` when a placeholder names a variable the
    /// snapshot lacks, as resolution would report it. A URL keeps such a
    /// placeholder verbatim instead, as its resolution does.
    pub fn interpolated_payload(&self, ctx: &FileResolutionContext) -> Result<String, FileReferenceError> {
        let internal = context::ResolutionContext::from_context(ctx);
        resolve::interpolated_payload(&self.parsed.kind, &internal)
    }

    /// Build an unprobed candidate plan with an explicit ordering policy.
    ///
    /// [`CandidatePlanOrder::AuthoringBaseFirst`] is intended for callers that
    /// bind a lazy reference to the context that authored it. It changes only
    /// the order of candidates carrying [`RootProvenance::Source`]; reference
    /// parsing, root construction, normalization, and containment checks remain
    /// owned by `FileReference`.
    ///
    /// ## Errors
    ///
    /// Returns the same typed errors as [`candidate_plan`](Self::candidate_plan).
    pub fn candidate_plan_with_order(
        &self,
        ctx: &FileResolutionContext,
        order: CandidatePlanOrder,
    ) -> Result<Vec<ResolutionCandidate>, FileReferenceError> {
        let mut candidates = self.candidate_plan(ctx)?;
        if order == CandidatePlanOrder::AuthoringBaseFirst {
            candidates.sort_by_key(|candidate| {
                candidate.provenance() != RootProvenance::Source
            });
        }
        // A bound identity is compared and displayed natively, so it must not
        // keep the authored separator mix (`root\a/b` on Windows).
        for candidate in &mut candidates {
            candidate.path = resolve::normalize_components(&candidate.path);
        }
        Ok(candidates)
    }

    /// Validate an unprobed `&` or `^` candidate against its repository root.
    pub fn validate_repository_candidate(
        &self,
        candidate: &Path,
        repository_root: &Path,
    ) -> Result<(), FileReferenceError> {
        let Some(sigil) = resolve::repository_sigil(&self.parsed.kind) else {
            return Ok(());
        };
        resolve::validate_repository_containment(
            sigil,
            &self.raw,
            candidate,
            repository_root,
        )
    }

    /// Validate an unprobed candidate of any kind against a caller-chosen
    /// boundary directory, such as the repository root for a relative
    /// reference.
    ///
    /// The candidate must lie inside `boundary` lexically (after `.` and `..`
    /// collapse) and, for the deepest ancestor whose target exists, after
    /// following symlinks. A missing candidate, a broken symlink included, is
    /// judged by the directory that would hold it.
    ///
    /// ## Errors
    ///
    /// Returns [`FileReferenceError::BoundaryEscape`] for a candidate outside
    /// the boundary, and [`FileReferenceError::Io`] when the boundary or an
    /// ancestor cannot be inspected.
    pub fn validate_contained_candidate(
        &self,
        candidate: &Path,
        boundary: &Path,
    ) -> Result<(), FileReferenceError> {
        resolve::validate_boundary_containment(&self.raw, candidate, boundary)
    }

    /// Expand a partial completion token into its implied roots and segments.
    ///
    /// Given a (possibly incomplete) reference string like `@prompts/p` and
    /// a working directory, returns the absolute roots a completion consumer
    /// should enumerate, the active segment (partial filename after the
    /// last `/`), and the prefix the shell will insert in front of each
    /// candidate.
    ///
    /// Four entry forms are supported: `@`-prefixed magic paths, `&` repository
    /// paths, `^` repository-scoped paths, and implicit-relative paths. Other
    /// valid forms return `Ok(None)` so callers can cleanly opt out rather than
    /// silently re-interpret them. Malformed forms retain their parse errors.
    ///
    /// Resolution rules:
    ///
    /// - Path-separator reset: the active segment is the portion after the
    ///   last `/`. Everything up to and including that `/` is the
    ///   "scope", which is appended to each implied root.
    /// - Magic form: local configured prepends, package root, package-area
    ///   root, local root (repository root, or the working directory when there
    ///   is no repository), local configured appends, user configured
    ///   prepends, home, then user configured appends.
    /// - Repository root: the repository root only.
    /// - Repository scoped: package root, package-area root, then repository
    ///   root.
    /// - Implicit relative: `cwd` first, then repository root.
    ///
    /// Markdown filtering, ranking, and typed-length policy are not
    /// applied here -- they are the caller's responsibility.
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(completion))` -- the token is completable
    /// - `Ok(None)` -- the token uses an unsupported entry form
    ///
    /// ## Errors
    ///
    /// Returns [`FileReferenceError::InvalidSyntax`] when a direct or recursive
    /// magic token remains rooted after the documented `@` or `@/` sigil.
    /// Also returns an error if the caller passes a relative `cwd` and the
    /// ambient CWD cannot be read, or if git discovery itself fails. A missing
    /// git repository is **not** an error.
    pub fn complete_partial(
        token: &str,
        cwd: &Path,
    ) -> Result<Option<PartialCompletion>, FileReferenceError> {
        resolve::complete_partial(token, cwd)
    }

    /// Expand a partial completion token against an explicit
    /// [`FileResolutionContext`], reading no ambient process state.
    ///
    /// Uses the captured roots, including configured magic roots and the
    /// [implicit lookup policy](ImplicitBases). Completion enumerates those
    /// roots in the order [`resolve_detailed`] probes them.
    ///
    /// The supported entry forms and the returned shape are identical to
    /// [`complete_partial`].
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(completion))` -- the token is completable
    /// - `Ok(None)` -- the token uses an unsupported entry form
    ///
    /// ## Errors
    ///
    /// Returns [`FileReferenceError::RepositoryRootNotContainingSource`] when the
    /// context's repository root does not contain its `cwd`.
    /// Returns [`FileReferenceError::InvalidSyntax`] when a direct or recursive
    /// magic token remains rooted after the documented `@` or `@/` sigil.
    ///
    /// [`complete_partial`]: Self::complete_partial
    /// [`resolve_detailed`]: Self::resolve_detailed
    pub fn complete_partial_in_context(
        token: &str,
        ctx: &FileResolutionContext,
    ) -> Result<Option<PartialCompletion>, FileReferenceError> {
        resolve::complete_partial_in_context(token, ctx)
    }

    /// Resolve the reference and return a path relative to `base`.
    ///
    /// If `base` is `None`, the current working directory is used.
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(path))` -- the relative path to the resolved file
    /// - `Ok(None)` -- no matching file was found
    ///
    /// ## Errors
    ///
    /// Returns an error if resolution fails or if a relative path cannot
    /// be computed between the two locations.
    pub fn resolve_relative(
        &self,
        base: Option<&Path>,
    ) -> Result<Option<PathBuf>, FileReferenceError> {
        let resolved = self.resolve()?;

        let resolved = match resolved {
            Some(p) => p,
            None => return Ok(None),
        };

        let from_dir = match base {
            Some(b) => b.to_path_buf(),
            None => std::env::current_dir().map_err(FileReferenceError::CurrentDirectory)?,
        };

        let relative = resolve::diff_paths(&resolved, &from_dir).ok_or_else(|| {
            FileReferenceError::RelativePath {
                from: from_dir,
                to: resolved.clone(),
            }
        })?;

        Ok(Some(relative))
    }

    /// Resolve the reference to a typed target.
    ///
    /// Unlike [`resolve()`], which only returns local filesystem paths,
    /// this returns a [`Resolved`] that distinguishes between local paths
    /// and remote URLs.
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(Resolved::Local(path)))` -- a local file was found
    /// - `Ok(Some(Resolved::Remote(url)))` -- a remote URL was classified
    /// - `Ok(None)` -- the reference is well-formed but no local file was found
    ///
    /// ## Errors
    ///
    /// Returns an error if the URL is malformed or if resolution requires
    /// state that cannot be determined.
    ///
    /// [`resolve()`]: Self::resolve
    #[cfg(feature = "url")]
    pub fn resolve_target(&self) -> Result<Option<Resolved>, FileReferenceError> {
        let ctx = context::ResolutionContext::from_ambient()?;
        resolve::resolve_target(&self.parsed, &self.magic_paths, &self.vault_roots, &ctx)
    }

    /// Resolve the reference to a typed target against an explicit context.
    ///
    /// The context-bound twin of [`resolve_target()`]: the working directory,
    /// home, environment (including `{{VAR}}` segments of a URL), and magic
    /// and vault roots all come from `ctx`, and no process state is read.
    ///
    /// ## Errors
    ///
    /// Returns the context's validation error when `ctx` is invalid, and
    /// otherwise the same errors as [`resolve_target()`].
    ///
    /// [`resolve_target()`]: Self::resolve_target
    #[cfg(feature = "url")]
    pub fn resolve_target_in_context(
        &self,
        ctx: &FileResolutionContext,
    ) -> Result<Option<Resolved>, FileReferenceError> {
        ctx.validate()?;
        let internal = context::ResolutionContext::from_context(ctx);
        resolve::resolve_target(&self.parsed, ctx.magic_paths(), ctx.vault_roots(), &internal)
    }
}

// --- Internal types ---

#[derive(Debug, Clone)]
pub(crate) struct ParsedReference {
    pub authored: String,
    /// Byte offset of the payload within `authored`.
    pub payload_offset: usize,
    pub recursive: bool,
    pub kind: ReferenceKind,
}

#[derive(Debug, Clone)]
pub(crate) enum ReferenceKind {
    Relative(PathTemplate),
    ImplicitRelative(PathTemplate),
    Absolute(PathTemplate),
    Magic(PathTemplate),
    RepositoryRoot(PathTemplate),
    RepositoryScoped(PathTemplate),
    #[allow(dead_code)]
    Home(PathTemplate),
    Vault(PathTemplate),
    Url(PathTemplate),
}

impl ReferenceKind {
    pub(crate) fn template(&self) -> &PathTemplate {
        match self {
            Self::Relative(t)
            | Self::ImplicitRelative(t)
            | Self::Absolute(t)
            | Self::Magic(t)
            | Self::RepositoryRoot(t)
            | Self::RepositoryScoped(t)
            | Self::Home(t)
            | Self::Vault(t)
            | Self::Url(t) => t,
        }
    }

    /// Project the internal kind onto the public [`FileReferenceKind`].
    pub(crate) fn public_kind(&self) -> FileReferenceKind {
        match self {
            Self::Relative(_) => FileReferenceKind::ExplicitRelative,
            Self::ImplicitRelative(_) => FileReferenceKind::ImplicitRelative,
            Self::Absolute(_) => FileReferenceKind::Absolute,
            Self::Magic(_) => FileReferenceKind::Magic,
            Self::RepositoryRoot(_) => FileReferenceKind::RepositoryRoot,
            Self::RepositoryScoped(_) => FileReferenceKind::RepositoryScoped,
            Self::Home(_) => FileReferenceKind::Home,
            Self::Vault(_) => FileReferenceKind::Vault,
            Self::Url(_) => FileReferenceKind::Url,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct PathTemplate {
    pub segments: Vec<TemplateSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TemplateSegment {
    Literal(String),
    EnvVar(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MagicPathList {
    pub prepend: Vec<(PathBuf, MagicPathTier)>,
    pub append: Vec<(PathBuf, MagicPathTier)>,
}

impl MagicPathList {
    /// Registered paths at the Start position, in registration order.
    pub(crate) fn prepend_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.prepend.iter().map(|(path, _tier)| path.clone())
    }

    /// Registered paths at the End position, in registration order.
    pub(crate) fn append_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.append.iter().map(|(path, _tier)| path.clone())
    }
}
