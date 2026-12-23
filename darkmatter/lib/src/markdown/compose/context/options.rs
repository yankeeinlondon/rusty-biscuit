//! Compose pipeline configuration (`ComposeOptions`), its source context
//! (`ComposeSource`), and the internal `TransclusionOptions` view.

use super::super::cache::{CacheAccessMode, FileStore};
use super::super::pipeline::operations::{ComposeOperation, ComposeOperationSet};
use super::super::preflight::PreflightGraphNode;
use super::super::remote::{RemoteFreshnessMode, RemoteReadConfig};
use super::super::remote_fetch::RemoteFetchRuntime;
use super::super::shell_expansion::types::ShellTimeoutBehavior;
use super::super::remote_fetch::RemoteFetchWeakId;
use super::super::shell_expansion::ShellApprovalHandler;
use super::runtime::ComposeContext;
use biscuit_hash::{xx_hash, xx_hash_bytes};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;
use url::Url;

/// The operations [`ComposeOptions::only_frontmatter_surface`] may keep enabled.
const FRONTMATTER_SURFACE_OPERATIONS: [ComposeOperation; 2] = [
    ComposeOperation::FrontmatterInterpolation,
    ComposeOperation::FrontmatterShellExpansion,
];

/// One immutable caller override paired with the context that authored it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallerInputRecord {
    raw: serde_json::Value,
    origin: biscuit_file::FileResolutionContext,
    explicit: bool,
    files: crate::markdown::compose::FileValueBindings,
}

impl CallerInputRecord {
    /// Pair an unmodified caller value with its captured resolution context.
    pub fn new(
        raw: serde_json::Value,
        origin: biscuit_file::FileResolutionContext,
    ) -> Self {
        Self { raw, origin, explicit: false, files: Default::default() }
    }

    /// This record with `files`, keyed from [`Self::raw`]'s root, as the
    /// files its leaves are already bound to: a value the caller copied from
    /// one its own schema selected. A bound leaf keeps that selected entry in
    /// the receiving document instead of being looked up again from
    /// [`Self::origin`], and the receiving schema still applies its own
    /// checks to it (an eager file must still be a regular file).
    #[must_use]
    pub fn with_file_values(mut self, files: crate::markdown::compose::FileValueBindings) -> Self {
        self.files = files;
        self
    }

    /// The files [`Self::with_file_values`] bound, keyed from the raw value's
    /// root; empty for a value no schema selected.
    pub fn file_values(&self) -> &crate::markdown::compose::FileValueBindings {
        &self.files
    }

    /// The raw value as a file operand: each bound string leaf replaced by its
    /// selected entry's absolute path, which every context resolves to that
    /// entry. Borrowed when nothing is bound.
    pub(crate) fn operand(&self) -> std::borrow::Cow<'_, serde_json::Value> {
        operand_of(&self.raw, &self.files)
    }

    /// Marks a value supplied explicitly for this call, independent of the
    /// effective value a later runtime write places in frontmatter.
    pub fn explicit(mut self) -> Self {
        self.explicit = true;
        self
    }

    /// Whether the caller explicitly set this input.
    pub fn is_explicit(&self) -> bool {
        self.explicit
    }

    /// The unmodified value supplied by the caller.
    pub fn raw(&self) -> &serde_json::Value {
        &self.raw
    }

    /// The immutable context in which the caller authored the value.
    pub fn origin(&self) -> &biscuit_file::FileResolutionContext {
        &self.origin
    }
}

/// `raw` with each string leaf `files` binds replaced by its selected entry's
/// absolute path; see [`CallerInputRecord::operand`].
pub(crate) fn operand_of<'a>(
    raw: &'a serde_json::Value,
    files: &crate::markdown::compose::FileValueBindings,
) -> std::borrow::Cow<'a, serde_json::Value> {
    if files.is_empty() {
        return std::borrow::Cow::Borrowed(raw);
    }
    let mut operand = raw.clone();
    for (path, file) in files.iter() {
        let mut slot = Some(&mut operand);
        for segment in path {
            slot = match (slot, segment) {
                (Some(serde_json::Value::Object(map)), crate::markdown::compose::ValuePathSegment::Key(key)) => map.get_mut(key),
                (Some(serde_json::Value::Array(items)), crate::markdown::compose::ValuePathSegment::Index(index)) => items.get_mut(*index),
                _ => None,
            };
        }
        if let Some(slot @ serde_json::Value::String(_)) = slot {
            *slot = serde_json::Value::String(
                biscuit_file::faithful_path_text(file.path())
                    .unwrap_or_else(|| file.path().to_string_lossy().into_owned()),
            );
        }
    }
    std::borrow::Cow::Owned(operand)
}

/// Immutable caller overrides keyed by the winning top-level property.
pub type CallerInputRecords = std::collections::BTreeMap<String, CallerInputRecord>;

/// The caller records of `overrides` (a JSON object of top-level values) when
/// no explicit records were captured: every value is a caller's, supplied in
/// the launch area, which is `launch_area` when one is recorded and else the
/// request directory of `context`. Composition uses this rule for options
/// without [`ComposeOptions::with_caller_input_records`]; a host that validates
/// the same overrides itself uses it to agree with composition.
pub fn caller_input_records_for_overrides<'a>(
    overrides: impl IntoIterator<Item = &'a serde_json::Value>,
    context: &biscuit_file::FileResolutionContext,
    launch_area: Option<&std::path::Path>,
) -> CallerInputRecords {
    let origin = caller_origin(context, launch_area);
    overrides
        .into_iter()
        .filter_map(serde_json::Value::as_object)
        .flatten()
        .map(|(key, value)| (key.clone(), CallerInputRecord::new(value.clone(), origin.clone())))
        .collect()
}

/// The context a caller's value was authored in: the launch area when one is
/// recorded, and else the request directory of `context`.
pub(crate) fn caller_origin(
    context: &biscuit_file::FileResolutionContext,
    launch_area: Option<&std::path::Path>,
) -> biscuit_file::FileResolutionContext {
    context.for_trusted_external_cwd(launch_area.unwrap_or_else(|| context.request_cwd()))
}

/// Whether a document's prose `{{ … }}` expressions are evaluated.
///
/// Only an `interpolate=false` transclusion folds a child to
/// [`DisabledByInclusion`](Self::DisabledByInclusion), and every Markdown
/// descendant of that inclusion inherits it; a root request is always
/// [`Enabled`](Self::Enabled), and no frontmatter key or public builder can
/// change it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ProseInterpolation {
    #[default]
    Enabled,
    DisabledByInclusion,
}

/// How a file source's context is derived from the request's context.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum SourceDerivation {
    /// Derived from the request's context, inside the request's tree.
    #[default]
    Ordinary,
    /// Derived from the request's context across an accepted trust boundary:
    /// the source lies outside the request's tree and in no repository the
    /// request has not captured.
    TrustedExternal,
    /// The source's nearest Git checkout (a nested one included) is a
    /// repository the request's context does not name. Its context was built at its own directory when it was admitted
    /// ([`super::request::SourceRepositories`]) and is used as is, whatever
    /// request context a consumer passes: its own repository decides `&`,
    /// `^`, the package anchors, and its schema roots, while `@` keeps the
    /// request's launch scope.
    OwnRepository(Arc<biscuit_file::FileResolutionContext>),
}

/// The reference that opened a file source, and the path the opening
/// document's context resolved it to.
///
/// [`ComposeSource::File`] holds the canonical path, which is the source's
/// identity (cycle detection, caches, the pre-flight graph). The source's
/// [`FileResolutionContext`](biscuit_file::FileResolutionContext) is derived
/// from this record instead, so a `~` or `{{VAR}}` anchor survives as the tree
/// root and the source keeps the spelling of the tree it was resolved in
/// (macOS `/var` versus `/private/var`).
#[derive(Debug, Clone)]
pub(crate) struct SourceOpening {
    pub(crate) reference: biscuit_file::FileReference,
    pub(crate) resolved: PathBuf,
}

// `FileReference` has no `PartialEq`; equal raw text parses to an equal
// reference.
impl PartialEq for SourceOpening {
    fn eq(&self, other: &Self) -> bool {
        self.reference.raw() == other.reference.raw() && self.resolved == other.resolved
    }
}

impl Eq for SourceOpening {}

/// Derives a file source's context from the request snapshot.
///
/// The one derivation rule for every Darkmatter surface that resolves a file
/// source's references. With an opening record the source keeps its opening
/// anchor and resolved spelling; without one (a root document given as a
/// path) it is derived from `path`.
pub(crate) fn source_file_context(
    snapshot: &biscuit_file::FileResolutionContext,
    path: &Path,
    derivation: &SourceDerivation,
    opening: Option<&SourceOpening>,
) -> biscuit_file::FileResolutionContext {
    match (opening, derivation) {
        (_, SourceDerivation::OwnRepository(context)) => context.as_ref().clone(),
        (Some(opening), SourceDerivation::Ordinary) => {
            snapshot.for_source_reference(&opening.reference, &opening.resolved)
        }
        (Some(opening), SourceDerivation::TrustedExternal) => {
            snapshot.for_trusted_external_source_reference(&opening.reference, &opening.resolved)
        }
        (None, SourceDerivation::Ordinary) => snapshot.for_source(path),
        (None, SourceDerivation::TrustedExternal) => snapshot.for_trusted_external_source(path),
    }
}

/// The derivation a file source at `path` resolves under.
///
/// `OwnRepository` when the source's nearest Git checkout (its directory's
/// closest `.git` directory or file, a checkout nested in the request's tree
/// included) is not the repository the request's context names;
/// `repositories` answers that once per directory and discovers each such
/// repository once for the whole request. Otherwise `TrustedExternal` when
/// only that derivation of `context` admits the source (it lies outside the
/// request's tree), else `Ordinary`.
pub(crate) fn source_derivation_for(
    context: &biscuit_file::FileResolutionContext,
    path: &Path,
    opening: Option<&SourceOpening>,
    repositories: &super::request::SourceRepositories,
) -> SourceDerivation {
    let pair = opening.map(|opening| (&opening.reference, opening.resolved.as_path()));
    if let Some(own) = repositories.own_repository_derivation(context, path, pair) {
        return own;
    }
    let derive = |derivation: &SourceDerivation| source_file_context(context, path, derivation, opening);
    if derive(&SourceDerivation::Ordinary).validate().is_err()
        && derive(&SourceDerivation::TrustedExternal).validate().is_ok()
    {
        SourceDerivation::TrustedExternal
    } else {
        SourceDerivation::Ordinary
    }
}

/// Which reader prepares a document's body inclusions (`::file`, `::code`,
/// `::url`), and so how a guarded inclusion's target is reached.
///
/// A reader that narrows the inline operations keeps the operation set the
/// document is composed with, so the authored guards around an inclusion are
/// the ones composition would evaluate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BodyInclusionMode {
    /// Composition and the dry-run preview: a guard decides whether its
    /// inclusion is reached.
    Compose,
    /// Reference-graph preparation, which walks the inclusions itself.
    References {
        /// The operations the referencing request enabled before narrowing.
        operations: ComposeOperationSet,
    },
    /// Approval discovery, which inspects every candidate child.
    Discovery {
        /// The operations the composing request enabled.
        operations: ComposeOperationSet,
    },
}

/// The settings a request's remote-fetch runtime was built under, captured
/// before a caller changes the request's options
/// ([`ComposeOptions::refresh_remote_fetch`]).
pub(crate) struct RemoteFetchSettings {
    runtime: Option<RemoteFetchWeakId>,
    config: RemoteReadConfig,
    cache_root: Option<PathBuf>,
    cache_namespace: Option<String>,
}

/// Configuration for the compose pipeline.
///
/// Controls which operations run, how transclusion resolves references,
/// and provides external state for interpolation and replacement.
///
/// ## Construction
///
/// Always use `ComposeOptions::new()` to construct, which captures
/// runtime context (current time, environment variables) at creation.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::compose::{ComposeOptions, ComposeOperation};
///
/// // Default: all operations enabled
/// let options = ComposeOptions::new();
///
/// // Disable cleanup and normalization
/// let options = ComposeOptions::new()
///     .disable(ComposeOperation::Cleanup)
///     .disable(ComposeOperation::Normalization);
///
/// // Only run specific operations
/// let options = ComposeOptions::new()
///     .only(&[ComposeOperation::TextReplacement, ComposeOperation::Interpolation]);
/// ```
#[derive(Clone)]
pub struct ComposeOptions {
    // ── Operation control ──────────────────────────────────────────
    /// Set of operations to execute.
    ///
    /// Defaults to all operations. Use `disable()` or `only()` to
    /// restrict which operations run.
    pub(crate) enabled_operations: ComposeOperationSet,

    // ── Error handling ─────────────────────────────────────────────
    /// When `true`, the pipeline returns an error on the first failure.
    /// When `false` (default), recoverable failures in stages such as TOC
    /// linking and non-structural transclusion are recorded as warnings and
    /// the pipeline continues. An expression that cannot be parsed or
    /// evaluated is never recoverable: it fails the document either way.
    pub(crate) fail_fast: bool,

    // ── Context override ──────────────────────────────────────────
    /// When `true`, non-object `ctx` frontmatter is downgraded from an error
    /// to a warning and the runtime context is used instead.
    pub(crate) allow_ctx_override: bool,

    // ── Transclusion set-override permissive flags ─────────────────
    /// When `true`, a `::file` directive whose `set=<value>` RHS fails
    /// to parse as a JSON5 object is downgraded from `InvalidFrontmatterAssignment`
    /// to a `ComposeWarning`; sibling valid set clauses still apply.
    pub(crate) allow_invalid_frontmatter_assignment: bool,

    /// When `true`, a `::file` directive that reassigns the same set
    /// property (or duplicates the object form) is downgraded from
    /// `InvalidReassignedFrontmatterProperty` to a `ComposeWarning`; the
    /// rightmost assignment wins.
    pub(crate) allow_reassigned_frontmatter_property: bool,

    // ── Source context ─────────────────────────────────────────────
    /// Source location of the document being composed.
    ///
    /// Required for transclusion to resolve relative `::file` paths.
    /// Set via `with_source_file()` or `with_source_url()`.
    pub(crate) source: ComposeSource,

    // ── State and data ─────────────────────────────────────────────
    /// External state merged with frontmatter for interpolation and
    /// replacement. Missing or null frontmatter keys are filled from
    /// this value using deep-merge semantics.
    pub(crate) external_state: Option<serde_json::Value>,

    /// Override values that unconditionally overwrite frontmatter keys.
    ///
    /// Unlike `external_state` which only fills missing/null keys,
    /// these values always win regardless of what the frontmatter says.
    pub(crate) set_overrides: Option<serde_json::Value>,

    /// Override values that overwrite frontmatter keys as **data**: never
    /// scanned for `{{ … }}`, `{{{ … }}}`, or whole-value `$( … )`. Applied
    /// after [`set_overrides`](Self::set_overrides), so a key present in both
    /// is data.
    pub(crate) data_overrides: Option<serde_json::Value>,

    /// Who supplied each override key, when the caller names it
    /// ([`with_value_suppliers`](Self::with_value_suppliers)). Diagnostic
    /// only: it changes no composed value, so no cache key holds it.
    pub(crate) value_suppliers: std::collections::HashMap<String, super::super::value_origin::Supplier>,

    /// The tier each override key ranks at, when the caller names it
    /// ([`with_value_tiers`](Self::with_value_tiers)). Like
    /// `value_suppliers`, it changes no composed value.
    pub(crate) value_tiers: std::collections::HashMap<String, super::super::value_origin::SourceTier>,

    /// A caller's live state, merged beneath the document's own frontmatter
    /// ([`with_inherited_frontmatter`](Self::with_inherited_frontmatter)).
    /// Never propagated to a transcluded child, which inherits this
    /// document's composed state instead.
    pub(crate) inherited_frontmatter: Option<super::super::value_origin::InheritedFrontmatter>,

    /// The inherited strings the current document took from another file's
    /// context. Derived per document, as `setter_bindings` is, so no cache
    /// key holds it.
    pub(crate) inherited_leaves: Arc<Vec<super::super::value_origin::InheritedLeaf>>,

    /// Origin of the values this document receives from the document that
    /// transcludes it. Never propagated to grandchildren.
    pub(crate) inherited_origin: InheritedOrigin,

    /// The command line's `key=value` setters, applied per document after
    /// `set_overrides`. A key `data_overrides` names keeps that value.
    pub(crate) setters: crate::markdown::compose::setters::SetterPlan,

    /// What `setters` wrote into the current document, as caller input. Derived
    /// per document from `setters`, so no cache key holds it.
    pub(crate) setter_bindings: crate::markdown::compose::setters::SetterBindings,

    /// Raw caller overrides and their per-property authoring contexts.
    pub(crate) caller_input_records: CallerInputRecords,

    /// Fallback values for top-level keys, each with the context that
    /// authored it ([`ComposeOptions::with_data_defaults`]).
    pub(crate) data_defaults: CallerInputRecords,

    /// The [`Self::data_defaults`] the current document took: the keys it
    /// left absent or `null` after every defined input applied. Derived per
    /// document, as `setter_bindings` is, so no cache key holds it.
    pub(crate) data_default_winners: CallerInputRecords,

    /// The files the document's schema selected for its frontmatter, keyed
    /// from the frontmatter root. Derived per document by composition.
    pub(crate) file_values: crate::markdown::compose::FileValueBindings,

    /// The files bound to the state the including document passed down
    /// ([`Self::external_state`]), keyed from the frontmatter root, less the
    /// including document's isolated keys. The document binds one where it
    /// took the inherited value ([`Self::adopt_inherited_file_values`]).
    pub(crate) inherited_file_values: crate::markdown::compose::FileValueBindings,

    /// The files bound to the values the including directive's `set` option
    /// copied ([`BlockOptions::set_files`](crate::markdown::compose::transclusion::BlockOptions)),
    /// keyed from the frontmatter root. The document binds one where that
    /// setter's value won the key ([`Self::adopt_inherited_file_values`]).
    pub(crate) directive_file_values: crate::markdown::compose::FileValueBindings,

    // ── Transclusion ───────────────────────────────────────────────
    /// Maximum recursive transclusion depth before the pipeline
    /// returns an error. Prevents infinite `::file` chains.
    /// Default: 16.
    pub(crate) max_transclusion_depth: usize,

    /// Whether URL targets of `::file`/`::code` and of frontmatter
    /// `prologue`/`epilogue` may be transcluded.
    ///
    /// Off by default; such a target then fails as disabled. On, each fetch
    /// is still decided by the request's network policy (`network` and the
    /// run's allowed hosts).
    pub(crate) allow_remote_transclusion: bool,

    /// Whether `::file` can include local markdown documents.
    /// Default: true.
    pub(crate) allow_local_markdown: bool,

    /// Whether `::code` can include local text files as code blocks.
    /// Default: true.
    pub(crate) allow_local_code: bool,

    /// Language tag applied to `::code` blocks when the file extension
    /// is unknown or unmapped. Default: `"txt"`.
    pub(crate) code_fallback_language: String,

    /// Overrides the default behavior for invalid transclusion references.
    ///
    /// - `None`: use the document's frontmatter `ignore_invalid` setting
    /// - `Some(true)`: silently skip invalid references
    /// - `Some(false)`: treat invalid references as errors
    pub(crate) ignore_invalid_references: Option<bool>,

    /// When `true`, a transclusion whose target does not exist is removed
    /// with a warning instead of failing the document. Narrower than
    /// [`Self::ignore_invalid_references`]: every other failure still fails.
    pub(crate) allow_missing_transclusions: bool,

    /// The passive session of a dry run ([`Self::with_dry_run`]); `None` for
    /// an ordinary composition. Shared by every clone, so children, slots,
    /// and callbacks defer into one record.
    pub(crate) passive: Option<crate::markdown::compose::passive::PassiveSession>,

    /// When `true`, a `::map` source with no iterable declaration is a
    /// warning instead of an error. Waives only the static source-typing
    /// requirement.
    pub(crate) allow_untyped_map_variables: bool,

    /// [`Self::allow_untyped_map_variables`] for `::filter` sources.
    pub(crate) allow_untyped_filter_variables: bool,

    /// Request-wide allowances for collection expansion: source items visited
    /// and bytes materialized. Shared by nested collections, child
    /// compositions, and explicit nested composition.
    pub(crate) iteration_limits: super::super::expression::iteration::IterationLimits,

    /// Installed by the pipeline and shared with every expression context.
    pub(crate) iteration_budget: Option<super::super::expression::iteration::IterationBudget>,

    /// Whether `@`-prefixed paths resolve to the git repository root.
    /// Default: true.
    pub(crate) resolve_repo_root: bool,

    /// How the current file source entered this compose run.
    pub(crate) source_derivation: SourceDerivation,

    /// The reference that opened the current file source, when a parent
    /// document resolved it. Cleared whenever `source` is replaced.
    pub(crate) source_opening: Option<SourceOpening>,

    // ── Shell expansion ────────────────────────────────────────────
    /// Maximum execution time for a single `::shell` command.
    /// Default: 10 seconds.
    pub(crate) shell_timeout: std::time::Duration,

    /// What happens when a shell command exceeds its timeout.
    /// Default: `Error` (abort compose).
    pub(crate) shell_timeout_behavior: ShellTimeoutBehavior,

    /// Working directory for `::shell` command execution.
    ///
    /// When `None`, commands run in the directory of the source file
    /// (if known) or the current working directory.
    pub(crate) shell_working_directory: Option<PathBuf>,

    /// The environment `::shell` and frontmatter `$( … )` children start from.
    ///
    /// When `None`, they inherit this process's environment.
    pub(crate) shell_child_environment: Option<super::super::shell_expansion::ShellChildEnvironment>,

    /// Callback for interactive shell command approval.
    ///
    /// When set, commands that require approval call this handler
    /// before execution. When `None`, unapproved commands are skipped.
    pub(crate) shell_approval_handler:
        Option<std::sync::Arc<dyn super::super::shell_expansion::ShellApprovalHandler>>,

    /// Pre-approved shell commands (normalized forms).
    ///
    /// When set, the shell expansion stage skips the entire approval flow
    /// (no whitelist check, no blacklist check, no approval handler).
    /// Each directive must prove membership: its resolved bytes in the exact
    /// set, or its authored shape in the template set (see
    /// [`ShellPreApprovals`](crate::markdown::compose::shell_expansion::template::ShellPreApprovals)).
    /// - Found: execute (still subject to timeout)
    /// - Not found: immediate `NotPreApproved` error
    ///
    /// Mutually exclusive with `shell_approval_handler`. When this field
    /// is `Some`, the approval handler is ignored.
    pub(crate) pre_approved_commands:
        Option<crate::markdown::compose::shell_expansion::template::ShellPreApprovals>,

    /// Whether to strip ANSI escape codes and set `NO_COLOR=1` for shell commands.
    /// Default: true.
    pub shell_strip_ansi: bool,

    // ── Cleanup ────────────────────────────────────────────────────
    /// The cleanup stage's `list-item-padding` (blank lines between sibling
    /// list items). Default: `Preserve`.
    pub(crate) list_spacing: crate::markdown::cleanup::rules::ListItemPadding,

    /// Controls whether cleanup joins incidental single newlines in prose
    /// (the `unwrap` rule). Default: `Strip`.
    pub(crate) incidental_newline_mode: crate::markdown::cleanup::IncidentalNewlineMode,

    /// Optional fixed column width for cleanup reflow. Default: `None`.
    pub(crate) fixed_width: Option<usize>,

    /// The explicit `--width` of the composed output, which outranks both
    /// [`fixed_width`](Self::fixed_width) and the unwrap rule. Default: `None`.
    pub(crate) output_width: Option<renderable::output::Width>,

    /// The cleanup stage's nested-list `indentation`. Default: `Four`.
    pub(crate) indentation: crate::markdown::cleanup::rules::Indentation,

    // ── Caching ───────────────────────────────────────────────────
    /// Controls the run-local, in-memory compose cache (never persisted).
    /// Default: `ReadWrite` (full caching with single-flight dedup).
    pub(crate) cache_access_mode: CacheAccessMode,

    /// Root of the remote transport cache, at
    /// `<cache_root>/.darkmatter/cache/v1[/<namespace>]/`. Raw remote URL
    /// response bodies are the only artifact written here; no semantic result
    /// (composed document, `::file` child, operation result, snapshot) ever is.
    /// When `None`, nothing is persisted.
    pub(crate) cache_root: Option<PathBuf>,

    /// Namespace (e.g., branch name, profile) appended to the remote
    /// transport-cache root, isolating one context's fetched bodies from
    /// another's.
    pub(crate) cache_namespace: Option<String>,

    // ── Performance ─────────────────────────────────────────────────
    /// When `true`, the pipeline collects per-stage timing metrics
    /// and populates `ComposeReport::perf`. Default: `false`.
    pub(crate) perf_enabled: bool,

    // ── Blocking ───────────────────────────────────────────────────
    /// Which reported warnings fail the document. Default: none. Shared
    /// rather than inline: the options are held by value in every nested
    /// composition frame, which the self-composition depth limit multiplies.
    pub(crate) blocking_policy: std::sync::Arc<crate::markdown::compose::policy::BlockingPolicy>,

    // ── Internal (crate-private) ───────────────────────────────────
    /// Runtime context captured at construction time (timestamps,
    /// environment variables).
    context: ComposeContext,

    /// Whether composition may grow [`context`](Self::context) when a source
    /// names a `ctx.*` group it has not captured.
    ///
    /// The root document and every transcluded source are extended through
    /// this authority before their first expression stage. A frozen
    /// (`CallerSupplied`) context is never augmented: a pinned test snapshot or
    /// an evidence-backed capture must fail rather than consult the host.
    context_authority: super::authority::ContextAuthority,

    /// When true, external `replace` keys override document `replace`
    /// keys (used during recursive transclusion to inherit parent
    /// replacements).
    pub(crate) replace_parent_wins: bool,

    /// One-off replace map applied only to this document's replacement
    /// stage, never propagated to children.
    pub(crate) one_off_replace: Option<serde_json::Map<String, serde_json::Value>>,

    // ── Interpolation ─────────────────────────────────────────────
    /// When `true`, body interpolation processes `{{ }}` expressions
    /// inside fenced and indented code blocks.
    ///
    /// Inline code spans (single-backticks) are always interpolated —
    /// this flag only governs fenced/indented code blocks, which by
    /// default (`false`) are skipped to preserve literal code examples.
    ///
    /// Can also be set via frontmatter: `interpolate_code_blocks: true`.
    pub(crate) interpolate_code_blocks: bool,

    /// Whether this document's prose interpolation is evaluated; folded per
    /// child by `transclusion::effective_prose_interpolation`.
    pub(crate) prose_interpolation: ProseInterpolation,

    // ── Schema ────────────────────────────────────────────────────
    /// Optional baseline schema merged with any document `$schema`
    /// before validation runs. When both baseline and document declare
    /// the same property, the document wins.
    pub(crate) baseline_schema: Option<simplified_schema::SchemaRoot>,

    /// The stored definitions `baseline_schema`'s references point into:
    /// the shipped baseline's shared types, or empty for a caller-supplied
    /// baseline.
    pub(crate) baseline_definitions: std::sync::Arc<simplified_schema::DefinitionTable>,

    /// Whether `baseline_schema` is the authored Darkmatter baseline (set via
    /// [`ComposeOptions::with_darkmatter_baseline_schema`]). When true, schema
    /// validation shares the process-cached compiled JSON Schema instead of
    /// re-converting or cloning it per compose (F8/F9).
    pub(crate) baseline_is_darkmatter_default: bool,

    /// Whether file-backed compose validation discovers trigger schemas from
    /// the source file up through its repository boundary.
    pub(crate) trigger_schemas: bool,

    // ── Remote reads ────────────────────────────────────────────
    /// Configuration for remote URL reads: allowed hosts, concurrency,
    /// TTL, freshness mode, and refresh behavior.
    ///
    /// Defaults to deny-all. Wired into eager prefetch, read-side expression
    /// resolution (`frontmatter(url)`, …), and the remote transport cache.
    pub(crate) remote_read_config: RemoteReadConfig,

    // ── Schema validation ──────────────────────────────────────────
    /// When `true`, the schema-validation stage defers problems on frontmatter
    /// values still holding a `$(...)` shell expression even though
    /// `FrontmatterShellExpansion` is not in the enabled set. Used by the
    /// shell-command discovery pass: it strips shell expansion (to avoid running
    /// commands) but a *later* terminal compose pass re-validates the resolved
    /// frontmatter, so a still-literal `$(...)` value is not yet a final
    /// violation — while a genuinely-bad non-`$(...)` value (e.g. an empty
    /// required string) must still fail fast here. Default: `false`.
    pub(crate) defer_shell_pending_schema_problems: bool,

    /// Pending shell values inherited by a reference or approval walk.
    /// An empty set opts the current document into dependency tracking.
    pub(crate) pending_shell_inputs: Option<std::collections::HashSet<String>>,

    /// When `true`, the schema-validation stage still coerces frontmatter to
    /// the declared types but reports no problems: this pass is not the one
    /// that owns the document's schema verdict.
    ///
    /// Two callers need it. A shell-discovery pass composes only to find
    /// commands. And a pre-`initialize` bootstrap read composes a document whose
    /// own `initialize` may still add or repair a schema property — judging it
    /// here would fail the document for a violation the very next stage is about
    /// to fix. In both cases a later terminal pass composes the settled document
    /// and reports the verdict. Default: `false`.
    pub(crate) defer_schema_verdict: bool,

    /// When `true`, the caller re-validates the post-shell frontmatter against
    /// the document and baseline schema itself (and may scrub invalid optional
    /// values), so compose judges only what that caller cannot: values a shell
    /// result suffix typed, and trigger schemas. Default: `false`, so compose
    /// owns the verdict on shell-resolved values.
    pub(crate) caller_owns_post_shell_verdict: bool,

    /// When `true`, body interpolation renders a `ctx.*` variable whose group
    /// the request never captured as `null` instead of failing. Used only by
    /// the shell-command discovery pass, which composes without page blocks:
    /// it would otherwise evaluate content a false `::block` removes before
    /// the terminal pass, which owns the missing-capture verdict. Default:
    /// `false`.
    pub(crate) defer_missing_runtime_context: bool,

    /// When `true`, a body or mixed-text frontmatter expression that cannot be
    /// parsed or evaluated warns and keeps its span instead of failing the
    /// document, and a reference graph skips a directive whose `when=`
    /// condition fails instead of failing. Used by the shell-command discovery
    /// pass, which composes without page blocks and so evaluates content a
    /// false `::block` removes, and by
    /// [`for_reference_check`](Self::for_reference_check); the terminal pass
    /// owns the verdict and is always strict. Default: `false`.
    pub(crate) defer_expression_failures: bool,

    /// When `true`, a reference graph leaves out an inclusion whose parser
    /// fails (a body `::file`/`::code`/`::url`, `::toc-linking`,
    /// `::file-links`, or `prologue`/`epilogue`) or whose existing target
    /// cannot be loaded (unreadable, or frontmatter that does not parse),
    /// instead of failing. Set only by
    /// [`for_reference_check`](Self::for_reference_check): composition owns
    /// that verdict, rejecting a parse failure in the root and tolerating a
    /// child's, and an unloadable target, as a warning. Default: `false`, so
    /// `md validate refs` and `md graph` refuse a document they could not
    /// read.
    pub(crate) defer_inclusion_parse_failures: bool,

    /// The operations whose surfaces the passive call check covers, when they
    /// differ from [`Self::enabled_operations`]. Set only by the shell-command
    /// discovery pass, which composes a narrowed surface but must reject (and
    /// report the warnings before) the same call the terminal pass would.
    /// Default: `None`, the enabled operations.
    pub(crate) call_check_operations: Option<ComposeOperationSet>,

    /// Which reader prepares this document's body inclusions. Default:
    /// [`BodyInclusionMode::Compose`].
    pub(crate) body_inclusion_mode: BodyInclusionMode,

    /// The warnings a failed discovery-pass document had reported before its
    /// failure, shared by every clone of the request; see
    /// [`Self::take_preflight_failure_warnings`].
    pub(crate) preflight_failure_warnings: crate::markdown::compose::preflight::PreflightFailureWarnings,

    /// When `true`, `has_alias`, `has_builtin_function`, `has_user_function`,
    /// and the shell half of `can_execute` answer `false` without launching the
    /// login shell. Set only by the shell-command discovery pass, which R8
    /// forbids from running a profile; the terminal pass probes. Default:
    /// `false`.
    pub(crate) suppress_shell_probes: bool,

    /// What `as_markdown` does on this request's expression surfaces. The
    /// pipeline installs [`NestedComposeSlot::Active`] per document; the
    /// shell-command discovery pass sets [`NestedComposeSlot::Discover`] so
    /// preflight never composes nested content. Default: `Unavailable`.
    ///
    /// [`NestedComposeSlot::Active`]: crate::markdown::compose::nested::NestedComposeSlot::Active
    /// [`NestedComposeSlot::Discover`]: crate::markdown::compose::nested::NestedComposeSlot::Discover
    pub(crate) nested_compose: crate::markdown::compose::nested::NestedComposeSlot,

    /// The request's ICMP effect authority behind `ping` and `ping_under`
    /// (R6). It owns the request's denial-warning sink, its transport, and —
    /// during shell-command discovery — the planned-probe sink that lets
    /// preflight report an ICMP effect without sending a packet. The grants
    /// themselves are derived from `remote_read_config.allowed_hosts` each time
    /// the authority is projected, so `--allow host=HOST` stays the single entry
    /// point. Default: no grants, which denies every target.
    pub(crate) icmp: crate::markdown::compose::icmp::IcmpAuthority,

    /// Where `find_files()` records the file symlinks its glob listings
    /// skipped. Shared by every child of the request and drained into the
    /// root report.
    pub(crate) glob_warnings: crate::markdown::compose::glob_listing::GlobWarningSink,

    /// The run's shell-alias lookups, shared by every clone so preflight,
    /// pre-approval, and execution start the login shell at most once per
    /// name. A memo, never an input: it is outside every options identity, and
    /// each new `ComposeOptions` starts empty so a long-lived host sees alias
    /// edits.
    pub(crate) alias_resolutions: crate::markdown::compose::shell_expansion::alias::AliasResolutions,

    /// The request's refresh authority behind the lazy `current` root (R30).
    /// It owns the invocation's capability to observe one mutable fact now and
    /// the sink its fail-closed `PartialRuntimeCapture` diagnostics land in.
    /// [`ComposeOptions::new`] installs an anchored ambient refresh; a caller
    /// holding its own launch evidence installs one with
    /// [`with_current_provider`](Self::with_current_provider). Default: no
    /// capability, so every `current.<key>` read fails closed.
    pub(crate) current: crate::markdown::compose::context::CurrentAuthority,

    /// The runtime schema phase the compose-time verdict is judged at, when the
    /// caller is preparing a launch rather than validating an authored
    /// document. `None` keeps the unphased authoring verdict. Default: `None`.
    pub(crate) schema_phase: Option<simplified_schema::SchemaPhase>,

    /// Whether the root document's launch verdict is an agent prompt's
    /// ([`with_prompt_launch_validation`](Self::with_prompt_launch_validation)).
    /// Never inherited by a child request. Default: `false`.
    pub(crate) prompt_launch_validation: bool,

    // ── Deferred frontmatter keys (DM1) ────────────────────────────
    /// Top-level frontmatter keys deferred from every compose-time value
    /// resolution pass (`{{ }}` interpolation, whole-value expansion,
    /// `$(...)` shell expansion, and schema value interpolation).
    ///
    /// A deferred key survives in `effective_frontmatter` with its authored
    /// `{{ }}` / structure intact — its JSON type and shape are preserved,
    /// only resolution is skipped. The caller owns event-time interpolation
    /// of these subtrees. Default: empty (no behavior change for any caller).
    pub(crate) exclude_keys: std::collections::HashSet<String>,

    /// Globals the host declares for this composition and every transcluded
    /// child. Default: `None` (no globals; every root outside the reserved
    /// namespaces is a document property).
    pub(crate) host_globals: Option<crate::markdown::compose::expression::HostGlobals>,

    /// Roots the host declares late for shell approval: a placeholder reading
    /// one is not evaluated by discovery and its command can be approved only
    /// as a template. Default: empty.
    pub(crate) deferred_shell_roots: crate::markdown::compose::shell_expansion::template::DeferredShellRoots,
    /// Passive step-entry discovery validates deferred holes against current values.
    pub(crate) validate_deferred_shell_values: bool,
    /// Per-task deferred values checked at the host barrier.
    pub(crate) document_shell_values: Option<crate::markdown::compose::shell_expansion::template::DocumentShellValues>,

    // ── Named-object string coercion (Sequence Plus) ───────────────
    /// Frontmatter keys whose OBJECT values render their `name` string field
    /// when interpolated in inline string context (`{{key}}`). Whole-value
    /// spans, dotted paths (`{{key.x}}`), and typed `get()` lookups are
    /// unaffected. Empty by default; Claudine sets `["state","previous","next"]`
    /// for sequence steps.
    pub(crate) name_coercion_keys: Vec<String>,

    // ── Link normalization ────────────────────────────────────────
    /// Variable names Link Normalization may write as a `{{VAR}}/…` anchor,
    /// in addition to those the request environment's
    /// `PORTABLE_ENV_VARIABLES` declares. There is no built-in set.
    pub(crate) portable_env: std::collections::BTreeSet<String>,
    /// Whether Link Normalization warns when a destination keeps its
    /// absolute fallback. On by default.
    pub(crate) absolute_fallback_warning: bool,

    // ── Pre-flight graph reuse ────────────────────────────────────
    /// Optional pre-computed preflight graph to seed block transclusion.
    ///
    /// When the caller has already collected a
    /// [`PreflightGraphNode`](super::super::preflight::PreflightGraphNode) via
    /// [`Markdown::compose_preflight`](crate::markdown::Markdown::compose_preflight),
    /// the transclusion engine can use it to skip its own directive parse and
    /// target-resolution passes for body `::file` / `::url` directives. This
    /// removes the duplicated discovery walk the v2 design calls for.
    ///
    /// Wrapped in `Arc` because `ComposeOptions` is cloned through recursive
    /// child pipelines and the graph may be large.
    pub(crate) preflight_graph: Option<Arc<PreflightGraphNode>>,

    // ── Shared remote-fetch runtime ───────────────────────────────
    /// Optional remote-fetch runtime shared across the pre-flight collection
    /// walk and the terminal compose pass.
    ///
    /// When a caller (e.g. the CLI) runs `compose_preflight` before
    /// `compose_with`, both stages otherwise build their own runtime and fetch
    /// each remote URL twice. The runtime is single-flight (keyed by URL), so
    /// sharing one instance collapses pre-flight + compose into a single network
    /// request per URL. `None` means each stage builds its own.
    pub(crate) remote_fetch: Option<RemoteFetchRuntime>,

    // ── Shared `load_data` runtime and read set ───────────────────
    /// The command-wide data memo and read set, shared by every pass that
    /// clones these options (reference check, pre-flight, lifecycle,
    /// composition, nested documents). `None` means each root composition
    /// builds its own, so separate compositions never share results.
    pub(crate) data_runtime: Option<crate::markdown::compose::DataRuntime>,

    // ── Shared schema-slot session ────────────────────────────────
    /// The command's schema-slot session: its grants, pinned snapshots, and
    /// resolution stack, shared by every pass that clones these options.
    /// `None` means each root composition builds its own from the request.
    pub(crate) slot_session: Option<Arc<crate::markdown::schemas::slots::SlotSession>>,

    // ── File-reference launch-area anchor (diagnostic only) ────────
    /// The captured launch-area directory a top-level caller (Claudine) was
    /// invoked from.
    ///
    /// Per D2 the launch directory is a base for **top-level** references only;
    /// it is **not** a resolution fallback for references authored inside a
    /// nested document. Darkmatter's document-backed resolution is
    /// document-first then repository-relative and never consults this directory,
    /// so it is retained solely as a diagnostic facet (the `fallback_dir` field
    /// of a file-reference diagnostic) and as an authored `ComposeOptions`
    /// identity input. It participates in neither the resolution candidate order
    /// nor the compiled-validator resolution.
    ///
    /// [`expression_resolution_context`]: Self::expression_resolution_context
    /// [`frontmatter_resolution_context`]: Self::frontmatter_resolution_context
    pub(crate) file_ref_fallback_dir: Option<PathBuf>,

    // ── Configuration ─────────────────────────────────────────────
    /// The configuration snapshot the request was captured with. A
    /// [`ComposeRequest`](super::request::ComposeRequest) always holds one:
    /// supplied here, or loaded passively when the request is prepared. Every
    /// clone and derivation shares the one `Arc`.
    pub(crate) config_snapshot: Option<Arc<crate::config::load::ConfigSnapshot>>,
    /// The request's registered hosts, loaded once from the configuration
    /// snapshot by the caller. A host that identifies a document layers its
    /// triggers into the document's schema; without them (Claudine's
    /// embedded runtime) composition analyzes no registered host.
    pub(crate) registered_hosts: Option<Arc<crate::config::registration::RegisteredHosts>>,
    /// Registered hosts whose list kinds `load_data` renders, loaded on
    /// first need and taking no part in host selection
    /// ([`Self::with_list_hosts`]). When absent, [`Self::registered_hosts`]
    /// supply the list kinds.
    pub(crate) list_hosts: Option<crate::markdown::lists::ListHosts>,
    /// The top-level keys the document's effective schema isolates, once
    /// its schemas are prepared: a list its expressions read never inherits
    /// them. Derived from the document, so it is no identity input.
    pub(crate) list_isolated_keys: Option<crate::markdown::lists::IsolatedKeys>,
    /// Declaration facts a caller already holds for the document's
    /// uncontracted `load_data` reads of lists ([`Self::with_list_facts`]).
    pub(crate) list_facts: Option<Arc<crate::markdown::lists::ListFacts>>,
    /// The request's source-admission memo
    /// ([`super::request::SourceRepositories`]), installed when a request is
    /// assembled, so a list its expressions read is admitted in its own
    /// checkout as a transcluded child is.
    pub(crate) source_repositories: Option<Arc<super::request::SourceRepositories>>,
    /// The registered host the root document belongs to, when a caller that
    /// is not that host composes it ([`Self::with_selected_host`]). Its
    /// analysis globals are [`Self::host_globals`]; unlike a caller's own
    /// globals they keep the registered layer applied.
    pub(crate) selected_host: Option<Arc<crate::config::registration::RegisteredHostProfile>>,
}

impl std::fmt::Debug for ComposeOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComposeOptions")
            .field("enabled_operations", &self.enabled_operations)
            .field("fail_fast", &self.fail_fast)
            .field("source", &self.source)
            .field("external_state", &self.external_state)
            .field("set_overrides", &self.set_overrides)
            .field("data_overrides", &self.data_overrides)
            // Keys only: inherited values are another document's data.
            .field("inherited_frontmatter", &self.inherited_frontmatter.as_ref().map(|inherited| inherited.values.keys().collect::<Vec<_>>()))
            .field("inherited_origin", &self.inherited_origin)
            .field("setters", &self.setters)
            .field("caller_input_records", &self.caller_input_records)
            .field("data_defaults", &self.data_defaults)
            .field("max_transclusion_depth", &self.max_transclusion_depth)
            .field("allow_remote_transclusion", &self.allow_remote_transclusion)
            .field("allow_local_markdown", &self.allow_local_markdown)
            .field("allow_local_code", &self.allow_local_code)
            .field("code_fallback_language", &self.code_fallback_language)
            .field("ignore_invalid_references", &self.ignore_invalid_references)
            .field("allow_missing_transclusions", &self.allow_missing_transclusions)
            .field("dry_run", &self.passive.is_some())
            .field("allow_untyped_map_variables", &self.allow_untyped_map_variables)
            .field("allow_untyped_filter_variables", &self.allow_untyped_filter_variables)
            .field("iteration_limits", &self.iteration_limits)
            .field("resolve_repo_root", &self.resolve_repo_root)
            .field("shell_timeout", &self.shell_timeout)
            .field("shell_working_directory", &self.shell_working_directory)
            .field("shell_child_environment", &self.shell_child_environment.is_some())
            .field(
                "shell_approval_handler",
                if self.shell_approval_handler.is_some() {
                    &"Some(..)"
                } else {
                    &"None"
                },
            )
            .field(
                "pre_approved_commands",
                &self
                    .pre_approved_commands
                    .as_ref()
                    .map(|s| format!("{} commands", s.len())),
            )
            .field("list_spacing", &self.list_spacing)
            .field("incidental_newline_mode", &self.incidental_newline_mode)
            .field("fixed_width", &self.fixed_width)
            .field("output_width", &self.output_width)
            .field("indentation", &self.indentation)
            .field("cache_access_mode", &self.cache_access_mode)
            .field("cache_root", &self.cache_root)
            .field("cache_namespace", &self.cache_namespace)
            .field("perf_enabled", &self.perf_enabled)
            .field("blocking_policy", &self.blocking_policy)
            .field("replace_parent_wins", &self.replace_parent_wins)
            .field("one_off_replace", &self.one_off_replace)
            .field("interpolate_code_blocks", &self.interpolate_code_blocks)
            .field("prose_interpolation", &self.prose_interpolation)
            .field(
                "baseline_schema",
                if self.baseline_schema.is_some() {
                    &"Some(..)"
                } else {
                    &"None"
                },
            )
            .field("portable_env", &self.portable_env)
            .field("absolute_fallback_warning", &self.absolute_fallback_warning)
            .field(
                "allow_invalid_frontmatter_assignment",
                &self.allow_invalid_frontmatter_assignment,
            )
            .field(
                "allow_reassigned_frontmatter_property",
                &self.allow_reassigned_frontmatter_property,
            )
            .field("context", &self.context)
            .field("remote_read_config", &self.remote_read_config)
            .field("exclude_keys", &self.exclude_keys)
            .field("host_globals", &self.host_globals)
            .field("selected_host", &self.selected_host.as_ref().map(|profile| profile.host()))
            .field("name_coercion_keys", &self.name_coercion_keys)
            .field("file_ref_fallback_dir", &self.file_ref_fallback_dir)
            .finish()
    }
}

impl ComposeOptions {
    /// Creates new compose options with all operations enabled and captured context.
    ///
    /// Captures only the zero-discovery runtime context — date/time and the
    /// environment snapshot. A constructor has no document to consult, so
    /// eagerly probing Git, repository topology, working-tree changes,
    /// languages, documents, OS, hardware, and GPU would be speculative: it
    /// walks the whole working tree once per call (~2s inside this monorepo on
    /// Windows) for values most callers never read. Composition instead
    /// captures the groups the root document names before its first stage;
    /// a `ctx.*` key from any other group fails with
    /// [`ExpressionError::ContextNotCaptured`](crate::markdown::compose::expression::ExpressionError::ContextNotCaptured).
    ///
    /// When the document is already available, prefer
    /// [`for_document`](Self::for_document) — it captures exactly the groups
    /// the document names, which also folds them into the compose cache key,
    /// and fixes the request's repository observation at creation.
    /// [`ComposeContext::capture_for_dir`] remains available for callers that
    /// genuinely want the full snapshot of a directory.
    pub fn new() -> Self {
        Self::new_with_context(ComposeContext::capture_minimal())
            .with_context_authority(super::authority::ContextAuthority::DarkmatterOwned)
    }

    /// Creates the Darkmatter-owned request for `document`, anchored at
    /// `anchor` — the request boundary of decision D3.
    ///
    /// One call captures the runtime context the document names
    /// ([`ComposeContext::capture_for_document`]), lets Darkmatter grow that
    /// context for transcluded sources
    /// ([`DarkmatterOwned`](super::authority::ContextAuthority::DarkmatterOwned)),
    /// and fixes the request's repository observation: the eager `Repo`
    /// capture when the document names one, otherwise one discovery at
    /// `anchor`. Every later phase run with these options — reference
    /// validation, pre-flight, compose, every transcluded child, every
    /// `current.repo*` read — answers from that observation, so a repository
    /// change after this call is invisible to the request. `md compose`
    /// builds its request here.
    ///
    /// The discovery replaces, rather than adds to, the one the root pipeline
    /// entry would otherwise make for the file-resolution snapshot, which
    /// projects the request's observation instead.
    ///
    /// A caller holding its own launch evidence keeps
    /// [`new_with_context`](Self::new_with_context) and
    /// [`with_current_provider`](Self::with_current_provider) instead.
    pub fn for_document(anchor: &Path, document: &crate::markdown::Markdown) -> Self {
        let options = Self::new_with_context(ComposeContext::capture_for_document(anchor, document))
            .with_context_authority(super::authority::ContextAuthority::DarkmatterOwned);
        options.establish_request_repository();
        options
    }

    /// Installs a source's request-epoch context, keeping the authority.
    pub(crate) fn with_request_context(mut self, context: ComposeContext) -> Self {
        self.context = context;
        self
    }

    /// Sets who may grow this request's runtime context.
    ///
    /// [`new_with_context`](Self::new_with_context) freezes the supplied
    /// context. A caller whose context was itself captured from the host (for
    /// example [`ComposeContext::capture_for_document`]) and that accepts the
    /// same discovery for transcluded sources passes
    /// [`ContextAuthority::DarkmatterOwned`](super::authority::ContextAuthority::DarkmatterOwned);
    /// a caller holding its own retained evidence passes
    /// [`ContextAuthority::CallerExtended`](super::authority::ContextAuthority::CallerExtended).
    pub fn with_context_authority(mut self, authority: super::authority::ContextAuthority) -> Self {
        self.context_authority = authority;
        self
    }

    /// Who may grow this request's runtime context.
    pub fn context_authority(&self) -> &super::authority::ContextAuthority {
        &self.context_authority
    }

    /// Extends the context with the groups `document` names, when the context
    /// authority permits.
    ///
    /// A document that names only groups already captured, or options whose
    /// context is frozen, pay nothing and keep what they have.
    pub(crate) fn extend_context_for(&mut self, document: &crate::markdown::Markdown) {
        if !self.context_authority.is_extendable() {
            return;
        }
        // The first document composed under a growable context is the
        // request's root, unless the caller captured the context for one.
        self.context.attach_root_document(document);
        let requirements = super::capture::ContextRequirements::for_document_with(document, self.prose_enabled());
        self.context_authority.extend(&mut self.context, &requirements);
    }

    /// Whether [`extend_context_for`](Self::extend_context_for) would capture
    /// a group `document` names that these options lack.
    pub(crate) fn needs_extension_for(&self, document: &crate::markdown::Markdown) -> bool {
        let requirements = super::capture::ContextRequirements::for_document_with(document, self.prose_enabled());
        self.context_authority.is_extendable()
            && self
                .context
                .missing_requirements(&requirements)
                .iter()
                .next()
                .is_some()
    }

    /// Fixes the request's repository observation (decision D3).
    ///
    /// Only a [`DarkmatterOwned`] request without an embedder-supplied
    /// refresh provider observes the repository itself; see
    /// [`CurrentAuthority::establish_ambient_repository`]. It runs when a
    /// request is created ([`for_document`](Self::for_document) and
    /// [`ComposeRequest`](super::request::ComposeRequest)) and is a no-op once
    /// established. A child pipeline never calls it: a descendant must find
    /// the observation already fixed, never establish it late.
    ///
    /// [`CurrentAuthority::establish_ambient_repository`]: crate::markdown::compose::context::CurrentAuthority::establish_ambient_repository
    /// [`DarkmatterOwned`]: super::authority::ContextAuthority::DarkmatterOwned
    pub(super) fn establish_request_repository(&self) {
        if !self.observes_its_own_repository() {
            return;
        }
        self.current.establish_ambient_repository(&self.context);
    }

    fn observes_its_own_repository(&self) -> bool {
        !self.current.has_provider()
            && matches!(self.context_authority, super::authority::ContextAuthority::DarkmatterOwned)
    }

    /// The request's one repository observation, when it holds one: the
    /// ambient observation established for `current.*`, else the eager
    /// `Repo` capture of the context.
    fn request_repository(&self) -> Option<&std::sync::Arc<super::repository_scope::RepositoryObservation>> {
        self.current
            .ambient_repository()
            .and_then(|repository| repository.observation())
            .or_else(|| self.context.observations().repository())
    }

    /// Whether the request's repository observation describes the checkout
    /// `context` resolves in (the one its repository root names, or none),
    /// so a schema slot may read it; `true` when the request holds none.
    ///
    /// `false` for options captured in a parent checkout composing a request
    /// whose directory is in a checkout nested in it: the observation
    /// describes the wider parent tree, not the request's own repository.
    pub(crate) fn slot_repository_describes(&self, context: &biscuit_file::FileResolutionContext) -> bool {
        let Some(repository) = self.request_repository() else {
            return true;
        };
        match context.repository_root() {
            Some(root) => !super::request::names_another_repository(root, repository.root.as_deref()),
            None => repository.root.is_none(),
        }
    }

    /// The root of the request's one repository observation, which keys a
    /// schema slot's cached resolution; `None` when the request found no
    /// repository (never a new discovery). Used only when
    /// [`slot_repository_describes`](Self::slot_repository_describes) the
    /// request's context.
    pub(crate) fn slot_repository_root(&self) -> Option<std::path::PathBuf> {
        self.request_repository().and_then(|repository| repository.root.clone())
    }

    /// The request's one repository observation, which a schema slot's
    /// `package()`/`package_area()` read; `None` when the request holds none
    /// (never a new discovery). Used only when
    /// [`slot_repository_describes`](Self::slot_repository_describes) the
    /// request's context.
    pub(crate) fn slot_repository(&self) -> Option<std::sync::Arc<super::repository_scope::RepositoryObservation>> {
        self.request_repository().cloned()
    }

    /// The request's repository observation when it observed `dir`'s own
    /// checkout, so the context builder can project it instead of
    /// discovering the repository a second time.
    ///
    /// The checkout is `dir`'s nearest one
    /// ([`nearest_repository_root`](super::request::nearest_repository_root)),
    /// never one that merely contains `dir`: options captured in a parent
    /// checkout do not answer for a request in a checkout nested in it.
    pub(super) fn request_repository_for(
        &self,
        dir: &Path,
    ) -> Option<std::sync::Arc<super::repository_scope::RepositoryObservation>> {
        let repository = self.request_repository().filter(|repository| repository.contains(dir))?;
        let nearest = super::request::nearest_repository_root(dir)?;
        (!super::request::names_another_repository(&nearest, repository.root.as_deref())).then(|| repository.clone())
    }

    /// Makes the context builder's discovery at `dir` the request's
    /// repository observation, when this request observes its own repository
    /// from that same directory and has not yet established one.
    pub(super) fn adopt_request_repository(
        &self,
        dir: &Path,
        discovery: super::request::RepositoryDiscovery,
    ) {
        if self.observes_its_own_repository()
            && self.context.anchor() == dir
            && !self.context.capture_requirements().contains(super::capture::ContextGroup::Repo)
        {
            self.current.adopt_ambient_repository(discovery.values, discovery.observation);
        }
    }

    /// Re-anchors a Darkmatter-owned context on the request directory when it
    /// has captured nothing that depends on its anchor.
    ///
    /// [`new`](Self::new) captures only date and time, so its anchor is a
    /// placeholder; a later capture (`ctx.cwd`, the `Repo` group) then
    /// describes the request directory rather than the process directory.
    pub(super) fn anchor_unanchored_context(&mut self, dir: &Path) {
        if matches!(self.context_authority, super::authority::ContextAuthority::DarkmatterOwned)
            && self.context.anchor() != dir
            && self
                .context
                .capture_requirements()
                .iter()
                .all(|group| group == super::capture::ContextGroup::DateTime)
        {
            self.context = self.context.clone().with_anchor(dir);
        }
    }

    /// Makes `ctx.env` (and the `AGENT`/`MODEL` values derived from it) the
    /// request context's environment.
    pub(super) fn align_context_environment(&mut self, env: &std::collections::HashMap<String, String>) {
        if self.context.env() != env {
            *self.context.env_mut() = env.clone();
        }
    }

    /// Creates new compose options using a pre-captured context.
    ///
    /// Use this when you have already captured a `ComposeContext` (e.g.,
    /// via `ComposeContext::capture_for_content`) and want to avoid
    /// the cost of a redundant capture. The context authority starts as
    /// caller-supplied; a request Darkmatter should own for a document it
    /// has in hand is [`for_document`](Self::for_document), which also fixes
    /// the repository observation at creation rather than at the root
    /// pipeline entry.
    pub fn new_with_context(context: ComposeContext) -> Self {
        Self {
            enabled_operations: ComposeOperation::all(),
            fail_fast: false,
            allow_ctx_override: false,
            allow_invalid_frontmatter_assignment: false,
            allow_reassigned_frontmatter_property: false,
            source: ComposeSource::Unknown,
            external_state: None,
            set_overrides: None,
            data_overrides: None,
            value_suppliers: std::collections::HashMap::new(),
            value_tiers: std::collections::HashMap::new(),
            inherited_frontmatter: None,
            inherited_leaves: Arc::default(),
            inherited_origin: InheritedOrigin::default(),
            setters: crate::markdown::compose::setters::SetterPlan::default(),
            setter_bindings: crate::markdown::compose::setters::SetterBindings::default(),
            caller_input_records: CallerInputRecords::new(),
            data_defaults: CallerInputRecords::new(),
            data_default_winners: CallerInputRecords::new(),
            file_values: Default::default(),
            inherited_file_values: Default::default(),
            directive_file_values: Default::default(),
            max_transclusion_depth: 16,
            allow_remote_transclusion: false,
            allow_local_markdown: true,
            allow_local_code: true,
            code_fallback_language: "txt".to_string(),
            ignore_invalid_references: None,
            allow_missing_transclusions: false,
            passive: None,
            allow_untyped_map_variables: false,
            allow_untyped_filter_variables: false,
            iteration_limits: Default::default(),
            iteration_budget: None,
            resolve_repo_root: true,
            source_derivation: SourceDerivation::Ordinary,
            source_opening: None,
            shell_timeout: std::time::Duration::from_secs(10),
            shell_timeout_behavior: ShellTimeoutBehavior::Error,
            shell_working_directory: None,
            shell_child_environment: None,
            shell_approval_handler: None,
            pre_approved_commands: None,
            list_spacing: crate::markdown::cleanup::rules::ListItemPadding::Preserve,
            incidental_newline_mode: crate::markdown::cleanup::IncidentalNewlineMode::Strip,
            fixed_width: None,
            output_width: None,
            indentation: crate::markdown::cleanup::rules::Indentation::Four,
            cache_access_mode: CacheAccessMode::default(),
            cache_root: None,
            cache_namespace: None,
            perf_enabled: false,
            blocking_policy: std::sync::Arc::default(),
            context,
            context_authority: super::authority::ContextAuthority::CallerSupplied,
            replace_parent_wins: false,
            one_off_replace: None,
            interpolate_code_blocks: false,
            prose_interpolation: ProseInterpolation::Enabled,
            shell_strip_ansi: true,
            portable_env: std::collections::BTreeSet::new(),
            absolute_fallback_warning: true,
            baseline_schema: None,
            baseline_definitions: std::sync::Arc::default(),
            baseline_is_darkmatter_default: false,
            trigger_schemas: false,
            remote_read_config: RemoteReadConfig::default(),
            defer_shell_pending_schema_problems: false,
            pending_shell_inputs: None,
            defer_schema_verdict: false,
            caller_owns_post_shell_verdict: false,
            defer_missing_runtime_context: false,
            defer_expression_failures: false,
            defer_inclusion_parse_failures: false,
            call_check_operations: None,
            body_inclusion_mode: BodyInclusionMode::Compose,
            preflight_failure_warnings: Default::default(),
            suppress_shell_probes: false,
            nested_compose: Default::default(),
            icmp: Default::default(),
            glob_warnings: Default::default(),
            alias_resolutions: Default::default(),
            current: Default::default(),
            schema_phase: None,
            prompt_launch_validation: false,
            preflight_graph: None,
            remote_fetch: None,
            data_runtime: None,
            slot_session: None,
            config_snapshot: None,
            registered_hosts: None,
            list_hosts: None,
            list_isolated_keys: None,
            list_facts: None,
            source_repositories: None,
            selected_host: None,
            exclude_keys: std::collections::HashSet::new(),
            host_globals: None,
            deferred_shell_roots: Default::default(),
            validate_deferred_shell_values: false,
            document_shell_values: None,
            name_coercion_keys: Vec::new(),
            file_ref_fallback_dir: None,
        }
    }

    /// Returns a reference to the captured runtime context.
    pub fn context(&self) -> &ComposeContext {
        &self.context
    }

    /// The captured runtime context, for a stage that changes it mid-run.
    pub(crate) fn context_mut(&mut self) -> &mut ComposeContext {
        &mut self.context
    }

    /// Disables a single operation.
    #[must_use]
    pub fn disable(mut self, op: ComposeOperation) -> Self {
        self.enabled_operations.remove(op);
        self
    }

    /// Enables only the specified operations, disabling everything else.
    #[must_use]
    pub fn only(mut self, ops: &[ComposeOperation]) -> Self {
        self.enabled_operations = ops.iter().copied().collect();
        self
    }

    /// Returns true if the given operation is enabled.
    ///
    /// A dry run ([`Self::with_dry_run`]) never runs the body's commands, so
    /// [`ComposeOperation::ShellExpansion`] and
    /// [`ComposeOperation::ShellBlocks`] read as disabled under one: their
    /// directives stay as written and are recorded as deferrals.
    pub fn is_enabled(&self, op: ComposeOperation) -> bool {
        self.enabled_operations.contains(op)
            && !(self.passive.is_some() && matches!(op, ComposeOperation::ShellExpansion | ComposeOperation::ShellBlocks))
    }

    /// The operations whose regions guard a body inclusion: the composing
    /// request's, even when this reader narrowed its own.
    pub(crate) fn inclusion_operations(&self) -> ComposeOperationSet {
        match self.body_inclusion_mode {
            BodyInclusionMode::Compose => self.enabled_operations,
            BodyInclusionMode::References { operations } | BodyInclusionMode::Discovery { operations } => operations,
        }
    }

    /// Whether the passive call check covers `op`'s surface: an enabled
    /// operation, unless the discovery pass widened the check to the
    /// terminal pass's operations.
    pub(crate) fn call_check_covers(&self, op: ComposeOperation) -> bool {
        match &self.call_check_operations {
            Some(operations) => operations.contains(op),
            None => self.is_enabled(op),
        }
    }

    /// Drains the warnings a failed
    /// [`compose_preflight`](crate::markdown::Markdown::compose_preflight) or
    /// [`compose_preflight_approvals`](crate::markdown::Markdown::compose_preflight_approvals)
    /// run under these options (or any clone of them) had reported before
    /// its failure, in report order, each skipped trigger once: what
    /// [`ComposeFailure::warnings`](crate::markdown::compose::ComposeFailure::warnings)
    /// holds for a failed composition, plus the skipped triggers of documents
    /// the walk finished before the one that failed. An approval run that
    /// fails on policy after a successful walk leaves that walk's
    /// skipped-trigger warnings. A reference validation that could not build
    /// its graph leaves the warnings of the documents it prepared. Empty after
    /// a successful run.
    pub fn take_preflight_failure_warnings(&self) -> Vec<crate::markdown::compose::ComposeWarning> {
        self.preflight_failure_warnings.take()
    }

    /// The options of a reference check that runs ahead of composition and
    /// never instead of it.
    ///
    /// Body `::shell` directives stay unexpanded. Like the shell-approval
    /// walk, the check does not hold the values a later stage produces, so a
    /// value still waiting on a command and an expression it cannot finish are
    /// left to the composition that owns their verdict. So are a `when=`
    /// condition that fails, an inclusion whose parser fails (composition
    /// rejects it in the root and tolerates it in a child), and an included
    /// file that exists but cannot be loaded (composition tolerates it). A
    /// failure the check can prove on its own (a rejected call, a schema
    /// violation, an invalid file reference) still fails it.
    #[must_use]
    pub fn for_reference_check(mut self) -> Self {
        self.enabled_operations.remove(ComposeOperation::ShellExpansion);
        if self.is_enabled(ComposeOperation::FrontmatterShellExpansion) {
            self.pending_shell_inputs = Some(std::collections::HashSet::new());
        }
        self.defer_shell_pending_schema_problems = true;
        self.defer_missing_runtime_context = true;
        self.defer_expression_failures = true;
        self.defer_inclusion_parse_failures = true;
        self
    }

    /// Leaves out the passive call check on every surface, for a reference
    /// check that must still list a document's references after the call
    /// check refused it.
    ///
    /// Only `md compose` sets it, beside
    /// [`for_reference_check`](Self::for_reference_check), which leaves a
    /// call that then fails to evaluate to the composition that owns its
    /// verdict, and a dry run ([`Self::with_dry_run`]); the call check's own
    /// rejection is reported from the first, unchanged check. Never set it on
    /// a composition that delivers a document.
    #[must_use]
    pub fn without_call_check(mut self) -> Self {
        self.call_check_operations = Some(ComposeOperationSet::empty());
        self
    }

    /// Restricts composition to the effective frontmatter surface: frontmatter
    /// interpolation and frontmatter `$(...)` expansion, and nothing that reads
    /// the body.
    ///
    /// The result keeps every other option (caller inputs, exclusions, schema
    /// deferral, file resolution, pre-approved commands) and only narrows the
    /// operation set, intersecting with what is already enabled — a frontmatter
    /// operation the caller disabled stays disabled.
    ///
    /// The composed document's body is the unchanged input body: no
    /// transclusion is dereferenced, no body directive or `::block` condition is
    /// evaluated, and no remote transclusion is prefetched. Keys the caller
    /// excluded (for example a deferred lifecycle subtree) keep their `{{ }}`
    /// spans. Its up-front pre-approval check covers frontmatter commands only
    /// (see [`collect_frontmatter_shell_commands`]).
    ///
    /// It exists so a staged run can read the frontmatter that drives an
    /// initialization step before that step creates the files the body
    /// includes; the projected content must never be used as a prompt.
    ///
    /// [`collect_frontmatter_shell_commands`]: crate::markdown::compose::preflight::collect::collect_frontmatter_shell_commands
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, RequestSnapshot};
    ///
    /// let md: Markdown = "---\nname: \"{{ 'x' }}\"\n---\n::file ./missing.md\n".into();
    /// let options = ComposeOptions::new().only_frontmatter_surface();
    /// assert!(options.is_frontmatter_surface_only());
    ///
    /// let request = ComposeRequest::prepare(options, &RequestSnapshot::new(std::env::temp_dir())).unwrap();
    /// let (projected, _report) = md.compose_with(&request).unwrap();
    /// assert_eq!(projected.frontmatter().as_map()["name"], "x");
    /// assert!(projected.content().contains("::file ./missing.md"));
    /// ```
    #[must_use]
    pub fn only_frontmatter_surface(mut self) -> Self {
        self.enabled_operations = FRONTMATTER_SURFACE_OPERATIONS
            .iter()
            .copied()
            .filter(|op| self.enabled_operations.contains(*op))
            .collect();
        self
    }

    /// Returns true when no enabled operation reads the document body.
    pub fn is_frontmatter_surface_only(&self) -> bool {
        self.enabled_operations
            .iter()
            .all(|op| FRONTMATTER_SURFACE_OPERATIONS.contains(&op))
    }

    /// Sets the compose source as a file path.
    ///
    /// A relative path names the file under the request directory of the
    /// [`ComposeRequest`](super::request::ComposeRequest) these options are
    /// prepared into, never the process directory.
    #[must_use]
    pub fn with_source_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.source = ComposeSource::File(path.into());
        self.source_derivation = SourceDerivation::Ordinary;
        self.source_opening = None;
        self
    }

    /// Sets a child source that has already passed file-reference resolution.
    ///
    /// `opening` is the reference that resolved to `path` and the path it
    /// resolved to, when the caller has them; the child's context is then
    /// derived from it (see [`SourceOpening`]).
    /// A source outside the request's tree that only a trusted-external
    /// derivation of `context` admits is marked `TrustedExternal`. A source
    /// in a Git repository `context` does not name gets a context built in
    /// that repository, decided here once ([`SourceDerivation::OwnRepository`]).
    #[must_use]
    pub(crate) fn with_accepted_source_file_in(
        mut self,
        path: impl Into<PathBuf>,
        opening: Option<SourceOpening>,
        context: &biscuit_file::FileResolutionContext,
        repositories: &super::request::SourceRepositories,
    ) -> Self {
        let path = path.into();
        self.source_derivation = source_derivation_for(context, &path, opening.as_ref(), repositories);
        self.source = ComposeSource::File(path);
        self.source_opening = opening;
        self
    }

    /// Admits the root file source the way a child source is admitted
    /// ([`Self::with_accepted_source_file_in`]): a source outside the
    /// request's tree that only a trusted-external derivation of `context`
    /// admits is marked `TrustedExternal`, and one in a repository `context`
    /// does not name is derived in that repository.
    ///
    /// A relative source path names a file under `context`'s request
    /// directory and is made absolute there first, so `vendor/review.md`
    /// and its absolute spelling are one source with one checkout.
    pub(crate) fn admit_source_in(
        &mut self,
        context: &biscuit_file::FileResolutionContext,
        repositories: &super::request::SourceRepositories,
    ) {
        if let ComposeSource::File(path) = &mut self.source {
            if path.is_relative() {
                *path = context.request_cwd().join(&*path);
            }
            self.source_derivation = source_derivation_for(context, path, self.source_opening.as_ref(), repositories);
        }
    }

    /// Sets the compose source as a URL.
    #[must_use]
    pub fn with_source_url(mut self, url: Url) -> Self {
        self.source = ComposeSource::Url(url);
        self.source_opening = None;
        self
    }

    /// Sets the external state for interpolation/replacement.
    #[must_use]
    pub fn with_external_state(mut self, state: serde_json::Value) -> Self {
        self.external_state = Some(state);
        self
    }

    /// Sets override values that overwrite existing frontmatter keys.
    ///
    /// These values are **authored**: a person wrote them, so they are
    /// templates exactly like the document's own frontmatter. Use
    /// [`with_data_overrides`](Self::with_data_overrides) for values an
    /// operation produced.
    #[must_use]
    pub fn with_set_overrides(mut self, overrides: serde_json::Value) -> Self {
        self.set_overrides = Some(overrides);
        self
    }

    /// Sets the command line's `key=value` setters.
    ///
    /// A setter is applied to each document after [`with_set_overrides`](Self::with_set_overrides)
    /// and read through that document's schema, so it reaches a transcluded child
    /// as a value of the child's declared type. A nested setter keeps its
    /// siblings. Its value is authored, like a `--set` value.
    #[must_use]
    pub fn with_setters(mut self, setters: crate::markdown::compose::setters::SetterPlan) -> Self {
        self.setter_bindings = setters.provisional_bindings();
        self.setters = setters;
        self
    }

    /// Sets override values that overwrite existing frontmatter keys as
    /// **data**.
    ///
    /// A data value is inserted verbatim and never scanned: its `{{ … }}` is
    /// not evaluated, its `{{{ … }}}` is not converted, and a whole-value
    /// `$( … )` is not a shell command. Data overrides apply after
    /// [`with_set_overrides`](Self::with_set_overrides), so a key present in
    /// both is data.
    #[must_use]
    pub fn with_data_overrides(mut self, overrides: serde_json::Value) -> Self {
        self.data_overrides = Some(overrides);
        self
    }

    /// The value the override layers give top-level `key`, if they set it: a
    /// data override wins over a set override.
    #[must_use]
    pub fn override_value(&self, key: &str) -> Option<&serde_json::Value> {
        [&self.data_overrides, &self.set_overrides]
            .into_iter()
            .flatten()
            .find_map(|overrides| overrides.get(key))
    }

    /// Sets top-level overrides from ordered, origin-tagged layers.
    ///
    /// A later layer's key replaces an earlier layer's key, and each key takes
    /// the origin of the layer that supplied it. Replaces any overrides set
    /// earlier by [`with_set_overrides`](Self::with_set_overrides) or
    /// [`with_data_overrides`](Self::with_data_overrides).
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::Markdown;
    /// use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, OverrideLayer, RequestSnapshot};
    /// use serde_json::json;
    ///
    /// let md: Markdown = "---\ntitle: t\n---\n{{ user }} / {{ output }}\n".into();
    /// let options = ComposeOptions::new().with_override_layers([
    ///     OverrideLayer::authored(json!({ "user": "{{ title }}" })),
    ///     OverrideLayer::data(json!({ "output": "{{ title }}" })),
    /// ]);
    /// let request = ComposeRequest::prepare(options, &RequestSnapshot::new(std::env::temp_dir())).unwrap();
    /// let (composed, _) = md.compose_with(&request).unwrap();
    /// assert_eq!(composed.content().trim(), "t / {{ title }}");
    /// ```
    #[must_use]
    pub fn with_override_layers(
        mut self,
        layers: impl IntoIterator<Item = super::super::value_origin::OverrideLayer>,
    ) -> Self {
        use super::super::value_origin::OverrideOrigin;
        let mut authored = serde_json::Map::new();
        let mut data = serde_json::Map::new();
        for layer in layers {
            let Some(values) = layer.values.as_object() else {
                continue;
            };
            for (key, value) in values {
                authored.remove(key);
                data.remove(key);
                match layer.origin {
                    OverrideOrigin::Authored => authored.insert(key.clone(), value.clone()),
                    OverrideOrigin::Data => data.insert(key.clone(), value.clone()),
                };
            }
        }
        self.set_overrides = Some(serde_json::Value::Object(authored));
        self.data_overrides = Some(serde_json::Value::Object(data));
        self
    }

    /// Names who supplied each top-level override key, so a finding about the
    /// key's value names that supplier instead of the document's displaced
    /// value. A key with no entry gets the default for its layer
    /// (``a command-line override (`--set`)`` for an authored override, a
    /// caller's data for a data override). A named key that no override
    /// sets names nothing.
    #[must_use]
    pub fn with_value_suppliers(
        mut self,
        suppliers: impl IntoIterator<Item = (String, super::super::value_origin::Supplier)>,
    ) -> Self {
        self.value_suppliers.extend(suppliers);
        self
    }

    /// Installs immutable raw caller values with their per-property origins.
    #[must_use]
    pub fn with_caller_input_records(mut self, records: CallerInputRecords) -> Self {
        self.caller_input_records = records;
        self
    }

    /// Immutable caller values retained independently from effective overrides.
    pub fn caller_input_records(&self) -> &CallerInputRecords {
        &self.caller_input_records
    }

    /// Installs fallback values for top-level keys: a document takes a
    /// default only for a key it, and every defined input of the request
    /// (external state, overrides, setters), leaves absent or `null`, and
    /// before its schema's own defaults apply.
    ///
    /// A default is the caller's data, never the document's text: a taken
    /// value is not interpolated, and a file reference the schema selects in
    /// it resolves from the record's context, the file that authored the
    /// default, while a value the document wrote itself still resolves from
    /// the document. Defaults are not passed to an included child; the
    /// child inherits the value its parent took, as it inherits any other
    /// state.
    #[must_use]
    pub fn with_data_defaults(mut self, defaults: CallerInputRecords) -> Self {
        self.data_defaults = defaults;
        self
    }

    /// Merges a caller's live state beneath the document's own frontmatter.
    ///
    /// The document's values win. A key it leaves absent or `null` takes the
    /// inherited value, at any depth of a mapping both hold; a scalar or list
    /// the document wrote replaces the inherited value whole. The document's
    /// keys keep their order and inherited-only keys follow in `values`'
    /// order. An inherited value is data: it is never scanned for `{{ … }}`
    /// or `$( … )`.
    ///
    /// `sources` says where each inherited value came from, by path; its
    /// entry at the empty path covers every value no deeper entry names. A
    /// string the document's schema selects as a file reference resolves from
    /// its source's context, and the report's
    /// [`value_winners`](crate::markdown::compose::ComposeReport::value_winners)
    /// carry each source on, ranked
    /// [`SourceTier::Inherited`](crate::markdown::compose::SourceTier::Inherited).
    ///
    /// Overrides, setters, and data defaults apply as they do without it. An
    /// included child receives none of this directly: it inherits the state
    /// this document composed, in which an inherited string keeps its
    /// source, and an HTTP child inherits nothing.
    #[must_use]
    pub fn with_inherited_frontmatter(
        mut self,
        values: Arc<serde_json::Map<String, serde_json::Value>>,
        sources: Arc<crate::markdown::compose::ValueSources>,
    ) -> Self {
        self.inherited_frontmatter = Some(super::super::value_origin::InheritedFrontmatter { values, sources });
        self
    }

    /// The files the sender's state ([`Self::with_inherited_frontmatter`]) is
    /// bound to, keyed from the frontmatter root, less the keys the sender
    /// isolates. An inherited leaf the document takes keeps its sender's
    /// selected entry rather than being looked up again beside this document.
    #[must_use]
    pub fn with_inherited_file_values(mut self, files: crate::markdown::compose::FileValueBindings) -> Self {
        self.inherited_file_values = files;
        self
    }

    /// Names the tier each override key ranks at in the report's
    /// [`value_winners`](crate::markdown::compose::ComposeReport::value_winners).
    /// An unnamed `--set` key is the invocation's and an unnamed data
    /// override is an input of this call.
    #[must_use]
    pub fn with_value_tiers(
        mut self,
        tiers: impl IntoIterator<Item = (String, crate::markdown::compose::SourceTier)>,
    ) -> Self {
        self.value_tiers.extend(tiers);
        self
    }

    /// The fallback values [`Self::with_data_defaults`] installed.
    pub fn data_defaults(&self) -> &CallerInputRecords {
        &self.data_defaults
    }

    /// Sets the cleanup stage's `list-item-padding`.
    #[must_use]
    pub fn with_list_spacing(mut self, mode: crate::markdown::cleanup::rules::ListItemPadding) -> Self {
        self.list_spacing = mode;
        self
    }

    /// Sets whether cleanup joins incidental single newlines in prose.
    #[must_use]
    pub fn with_incidental_newline_mode(
        mut self,
        mode: crate::markdown::cleanup::IncidentalNewlineMode,
    ) -> Self {
        self.incidental_newline_mode = mode;
        self
    }

    /// Sets the fixed column width for cleanup reflow.
    #[must_use]
    pub fn with_fixed_width(mut self, width: usize) -> Self {
        self.fixed_width = Some(width.max(1));
        self
    }

    /// Sets the explicit output width of the composed document.
    ///
    /// It decides the cleanup stage's unwrap and fixed-width rules, winning
    /// over [`with_fixed_width`](Self::with_fixed_width) and
    /// [`with_incidental_newline_mode`](Self::with_incidental_newline_mode):
    ///
    /// | Width | Prose |
    /// |---|---|
    /// | `Columns(n)` | as [`with_fixed_width`](Self::with_fixed_width)`(n)` |
    /// | `Unlimited` | unwrapped, no fixed width |
    /// | `Source` | line breaks kept as authored |
    #[must_use]
    pub fn with_output_width(mut self, width: renderable::output::Width) -> Self {
        self.output_width = Some(width);
        self
    }

    /// Sets the cleanup stage's nested-list `indentation`.
    #[must_use]
    pub fn with_indentation(mut self, indentation: crate::markdown::cleanup::rules::Indentation) -> Self {
        self.indentation = indentation;
        self
    }

    /// Sets the run-local cache access mode. It governs in-memory reuse within
    /// one compose run only; nothing it selects is written to disk.
    #[must_use]
    pub fn with_cache_access_mode(mut self, mode: CacheAccessMode) -> Self {
        self.cache_access_mode = mode;
        self
    }

    /// Sets the root of the remote transport cache.
    ///
    /// Raw remote URL response bodies (transport artifacts) are the only
    /// class it can persist. Semantic results — composed documents, `::file`
    /// children, `::code` / `::toc-linking` results, and document snapshots —
    /// are never persisted until a `ContentPolicy` exists.
    ///
    /// ## Notes
    ///
    /// - Setting a root touches nothing on disk; directories appear only when
    ///   a storable remote response is written.
    /// - `Cache-Control` outranks [`RemoteReadConfig`] freshness settings: a
    ///   `no-store` response is never written and a `no-cache` one is
    ///   revalidated before every reuse.
    /// - A cache root never authorizes a host; the host policy is checked
    ///   before any cache read.
    #[must_use]
    pub fn with_cache_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.cache_root = Some(root.into());
        self
    }

    /// Sets the namespace appended to the remote transport-cache root.
    #[must_use]
    pub fn with_cache_namespace(mut self, namespace: impl Into<String>) -> Self {
        self.cache_namespace = Some(namespace.into());
        self
    }

    /// Sets fail-fast mode for recoverable stages.
    ///
    /// With `false` (the default), failures in recoverable stages such as TOC
    /// linking and non-structural transclusion become warnings. It does not
    /// cover expressions: a body or frontmatter `{{ … }}` that cannot be parsed
    /// or evaluated fails composition whatever this is set to.
    #[must_use]
    pub fn with_fail_fast(mut self, fail_fast: bool) -> Self {
        self.fail_fast = fail_fast;
        self
    }

    /// The expression-failure policy for this request's body and frontmatter
    /// interpolation: strict, except in the shell-command discovery pass.
    pub(crate) fn expression_failure_policy(
        &self,
    ) -> crate::markdown::compose::interpolation::ExpressionFailurePolicy {
        use crate::markdown::compose::interpolation::ExpressionFailurePolicy;
        if self.defer_expression_failures {
            ExpressionFailurePolicy::Lenient
        } else {
            ExpressionFailurePolicy::Strict
        }
    }

    /// Allow non-object ctx frontmatter (downgrade error to warning).
    #[must_use]
    pub fn with_allow_ctx_override(mut self, allow: bool) -> Self {
        self.allow_ctx_override = allow;
        self
    }

    /// Downgrades `InvalidFrontmatterAssignment` to a compose warning.
    ///
    /// When `true`, a `::file` directive whose `set=<value>` RHS is not
    /// a JSON5 object is dropped with a warning instead of failing the
    /// pipeline. Sibling `set.NAME=<value>` clauses on the same directive
    /// line are unaffected and still apply.
    #[must_use]
    pub fn with_allow_invalid_frontmatter_assignment(mut self, allow: bool) -> Self {
        self.allow_invalid_frontmatter_assignment = allow;
        self
    }

    /// Downgrades `InvalidReassignedFrontmatterProperty` to a compose warning.
    ///
    /// When `true`, a duplicate `set.NAME=` assignment (or duplicate
    /// `set=<object>`) on the same `::file` directive emits a warning
    /// instead of failing the pipeline. The rightmost assignment wins.
    #[must_use]
    pub fn with_allow_reassigned_frontmatter_property(mut self, allow: bool) -> Self {
        self.allow_reassigned_frontmatter_property = allow;
        self
    }

    /// Enables interpolation inside fenced and indented code blocks.
    ///
    /// Inline code spans (single-backticks) are always interpolated —
    /// this option only opts fenced/indented code blocks into the
    /// interpolation scan, which is otherwise skipped to preserve
    /// literal code examples.
    #[must_use]
    pub fn with_interpolate_code_blocks(mut self, enabled: bool) -> Self {
        self.interpolate_code_blocks = enabled;
        self
    }

    /// Declares environment variables whose value Link Normalization may
    /// write as a `{{VAR}}/…` anchor, forwarded to
    /// [`biscuit_file::PortablePath::with_portable_env`].
    ///
    /// Names accumulate across calls and are deduplicated; they join the names
    /// the request environment's `PORTABLE_ENV_VARIABLES` declares. Values
    /// always come from the request's captured environment. A name that is
    /// not a valid `{{VAR}}` name is skipped and reported as a warning.
    #[must_use]
    pub fn with_portable_env<I, S>(mut self, names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.portable_env.extend(names.into_iter().map(Into::into));
        self
    }

    /// The names declared through [`with_portable_env`](Self::with_portable_env).
    pub fn portable_env(&self) -> &std::collections::BTreeSet<String> {
        &self.portable_env
    }

    /// Controls the warning Link Normalization reports when no portable
    /// reference reaches a destination and it keeps its absolute path.
    ///
    /// On by default: such a destination leaves the composed document with a
    /// link tied to this host. Pass `false` when host-specific links are
    /// expected; the destination is kept either way.
    #[must_use]
    pub fn with_absolute_fallback_warning(mut self, enabled: bool) -> Self {
        self.absolute_fallback_warning = enabled;
        self
    }

    /// Whether Link Normalization warns about an absolute fallback; see
    /// [`with_absolute_fallback_warning`](Self::with_absolute_fallback_warning).
    pub fn absolute_fallback_warning(&self) -> bool {
        self.absolute_fallback_warning
    }

    /// Sets shell expansion options from a `ShellExpansionOptions` struct.
    #[must_use]
    pub fn with_shell(mut self, shell: super::super::shell_expansion::ShellExpansionOptions) -> Self {
        self.shell_timeout = shell.timeout;
        self.shell_timeout_behavior = shell.timeout_behavior;
        self.shell_working_directory = shell.working_directory;
        self.shell_approval_handler = shell.approval_handler;
        self.shell_strip_ansi = shell.strip_ansi;
        self
    }

    /// Sets the shell command timeout directly on flat compose options.
    #[must_use]
    pub fn with_shell_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.shell_timeout = timeout;
        self
    }

    /// Sets the shell timeout behavior directly on flat compose options.
    #[must_use]
    pub fn with_shell_timeout_behavior(mut self, behavior: ShellTimeoutBehavior) -> Self {
        self.shell_timeout_behavior = behavior;
        self
    }

    /// Sets whether to allow shell commands to timeout without aborting compose.
    ///
    /// When `true`, sets `shell_timeout_behavior` to `EmptyString`.
    /// When `false`, sets it to `Error` (default).
    #[must_use]
    pub fn with_allow_shell_timeout(mut self, allow: bool) -> Self {
        self.shell_timeout_behavior = if allow {
            ShellTimeoutBehavior::EmptyString
        } else {
            ShellTimeoutBehavior::Error
        };
        self
    }

    /// Sets the shell working directory directly on flat compose options.
    #[must_use]
    pub fn with_shell_working_directory(mut self, path: impl Into<PathBuf>) -> Self {
        self.shell_working_directory = Some(path.into());
        self
    }

    /// Start every shell child from `environment` instead of this process's.
    #[must_use]
    pub fn with_shell_child_environment(
        mut self,
        environment: super::super::shell_expansion::ShellChildEnvironment,
    ) -> Self {
        self.shell_child_environment = Some(environment);
        self
    }

    /// The environment shell children start from; `None` inherits this
    /// process's.
    pub(crate) fn shell_child_environment(
        &self,
    ) -> Option<&super::super::shell_expansion::ShellChildEnvironment> {
        self.shell_child_environment.as_ref()
    }

    /// Sets the shell approval handler directly on flat compose options.
    #[must_use]
    pub fn with_shell_approval_handler(
        mut self,
        handler: std::sync::Arc<dyn super::super::shell_expansion::ShellApprovalHandler>,
    ) -> Self {
        self.shell_approval_handler = Some(handler);
        self
    }

    /// Sets the pre-approved shell commands: resolved-byte and template
    /// approvals. A `HashSet<String>` of normalized commands converts to
    /// resolved-byte approvals only.
    #[must_use]
    pub fn with_pre_approved_commands(
        mut self,
        commands: impl Into<crate::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    ) -> Self {
        self.pre_approved_commands = Some(commands.into());
        self
    }

    /// Declares roots whose values the run produces after shell approval.
    ///
    /// Discovery leaves a placeholder that reads one (directly or through a
    /// frontmatter value derived from one) unevaluated and requires its
    /// command to be approved as a template. This does not make the root
    /// readable: availability stays with [`Self::with_host_globals`].
    ///
    /// Default: none.
    #[must_use]
    pub fn with_deferred_shell_roots(
        mut self,
        roots: crate::markdown::compose::shell_expansion::template::DeferredShellRoots,
    ) -> Self {
        self.deferred_shell_roots = roots;
        self
    }

    /// Carry one task's late-value snapshot from passive discovery into execution.
    #[must_use]
    pub fn with_document_shell_values(mut self, values: crate::markdown::compose::shell_expansion::template::DocumentShellValues) -> Self {
        self.document_shell_values = Some(values);
        self
    }

    /// Validate late holes during passive discovery, before a host runs task setup.
    #[must_use]
    pub fn with_deferred_shell_value_validation(mut self, enabled: bool) -> Self {
        self.validate_deferred_shell_values = enabled;
        self
    }

    /// The roots declared by [`Self::with_deferred_shell_roots`].
    pub fn deferred_shell_roots(&self) -> &crate::markdown::compose::shell_expansion::template::DeferredShellRoots {
        &self.deferred_shell_roots
    }

    /// Sets whether remote transclusion is allowed.
    #[must_use]
    pub fn with_allow_remote_transclusion(mut self, allow: bool) -> Self {
        self.allow_remote_transclusion = allow;
        self
    }

    /// Sets whether local markdown transclusion is allowed.
    #[must_use]
    pub fn with_allow_local_markdown(mut self, allow: bool) -> Self {
        self.allow_local_markdown = allow;
        self
    }

    /// Sets whether local code transclusion is allowed.
    #[must_use]
    pub fn with_allow_local_code(mut self, allow: bool) -> Self {
        self.allow_local_code = allow;
        self
    }

    /// Sets the maximum recursive transclusion depth.
    #[must_use]
    pub fn with_max_transclusion_depth(mut self, max_depth: usize) -> Self {
        self.max_transclusion_depth = max_depth.max(1);
        self
    }

    /// Reports a `::map` source with no iterable declaration as a warning
    /// instead of an error.
    ///
    /// The recovery waives only the static source-typing requirement: a
    /// source whose declaration is known to be unsuitable still fails, and
    /// runtime shape checks, expression errors, and shell authorization still
    /// apply. Default: `false`.
    #[must_use]
    pub fn with_allow_untyped_map_variables(mut self, allow: bool) -> Self {
        self.allow_untyped_map_variables = allow;
        self
    }

    /// [`Self::with_allow_untyped_map_variables`] for `::filter` sources.
    /// Default: `false`.
    #[must_use]
    pub fn with_allow_untyped_filter_variables(mut self, allow: bool) -> Self {
        self.allow_untyped_filter_variables = allow;
        self
    }

    /// Sets how many source items one request may visit across every
    /// `::map` / `::filter`, nested directive, and child composition.
    /// Rejected items count; exhaustion fails the request. Default: 100,000.
    #[must_use]
    pub fn with_max_iteration_visits(mut self, visits: std::num::NonZeroU64) -> Self {
        self.iteration_limits = self.iteration_limits.with_max_visits(visits);
        self
    }

    /// Sets how many bytes of collection expansion one request may
    /// materialize, nested copies included. Exhaustion fails the request.
    /// Default: 16,777,216 (16 MiB).
    #[must_use]
    pub fn with_max_expansion_bytes(mut self, bytes: std::num::NonZeroU64) -> Self {
        self.iteration_limits = self.iteration_limits.with_max_expansion_bytes(bytes);
        self
    }

    /// Makes this composition a passive dry run with a new
    /// [`PassiveSession`](crate::markdown::compose::passive::PassiveSession).
    ///
    /// Nothing with an effect happens: no frontmatter `$( … )` value, body
    /// `::shell` directive, or `::shell-block` runs, no approval is asked
    /// for, no login shell is probed, no ICMP packet is sent, and no compose,
    /// shell, or remote cache is read or written. Each skipped piece of work
    /// keeps its authored text and is recorded in the session as a
    /// [`Deferral`](crate::markdown::compose::passive::Deferral); everything
    /// that does not depend on it still composes. Remote reads follow the
    /// captured `network` permission: allowed hosts are fetched with no
    /// persistent cache, and a denied host keeps its typed refusal. The
    /// built-in shell blacklist still refuses a blacklisted command as
    /// authored; an alias is not expanded, since that starts the login
    /// shell. The session survives every child, transclusion,
    /// slot, and callback composition that inherits these options.
    #[must_use]
    pub fn with_dry_run(self) -> Self {
        self.with_passive_session(crate::markdown::compose::passive::PassiveSession::new())
    }

    /// [`Self::with_dry_run`] recording into an existing `session`, so a
    /// host composing several documents of one invocation shares one
    /// record.
    ///
    /// Reads go through the session's
    /// [`PassiveObservations`](crate::markdown::compose::passive::PassiveObservations):
    /// its `load_data` memo unless a data runtime is already attached, and
    /// its remote-fetch runtime for this composition's fetch policy. An
    /// attached remote runtime becomes that runtime when the session holds
    /// none for the policy yet, so the dry run shares its fetches without
    /// persisting any of its own. Every composition attached to a session
    /// sharing them observes a source once.
    #[must_use]
    pub fn with_passive_session(mut self, session: crate::markdown::compose::passive::PassiveSession) -> Self {
        if self.data_runtime.is_none() {
            self.data_runtime = Some(session.observations().data());
        }
        // An attached runtime keeps its fetches; what the dry run fetches
        // through it is not persisted. A request prepared before its session
        // was attached already holds one, so it joins the session's runtime
        // for the same decision rather than fetch apart from the other passes.
        self.remote_fetch =
            self.remote_fetch.as_ref().map(|runtime| session.observations().remote(runtime.without_store()));
        self.passive = Some(session);
        self.cache_access_mode = crate::markdown::compose::CacheAccessMode::Off;
        // Alias lookup starts the login shell, an effect a dry run never has.
        self.alias_resolutions = crate::markdown::compose::shell_expansion::alias::AliasResolutions::passive();
        self
    }

    /// Whether this composition is a passive dry run ([`Self::with_dry_run`]).
    pub fn is_dry_run(&self) -> bool {
        self.passive.is_some()
    }

    /// The dry run's passive session, when this is one.
    pub fn passive_session(&self) -> Option<&crate::markdown::compose::passive::PassiveSession> {
        self.passive.as_ref()
    }

    /// Removes a transclusion whose target does not exist, with a warning,
    /// instead of failing the document: a `::file` or `::code` directive, or
    /// one `prologue`/`epilogue` entry (the others are still included). Pre-flight skips the same targets. Only an absent target
    /// (failure class `NoMatch`) is removed; a malformed, unreadable, or
    /// unsupported one still fails.
    #[must_use]
    pub fn with_allow_missing_transclusions(mut self, allow: bool) -> Self {
        self.allow_missing_transclusions = allow;
        self
    }

    /// Sets how invalid transclusion references are handled.
    #[must_use]
    pub fn with_ignore_invalid_references(mut self, ignore: Option<bool>) -> Self {
        self.ignore_invalid_references = ignore;
        self
    }

    /// Sets whether `@` paths resolve relative to the repository root.
    #[must_use]
    pub fn with_resolve_repo_root(mut self, enabled: bool) -> Self {
        self.resolve_repo_root = enabled;
        self
    }

    /// The document these options compose.
    pub fn source(&self) -> &ComposeSource {
        &self.source
    }

    /// Sets the fallback language for code transclusion.
    #[must_use]
    pub fn with_code_fallback_language(mut self, language: impl Into<String>) -> Self {
        self.code_fallback_language = language.into();
        self
    }

    /// Returns a `TransclusionOptions` view of the transclusion-related fields,
    /// resolving through the request's `context`.
    ///
    /// Used internally to pass transclusion config to resolver and TOC linking
    /// functions without coupling them to the full `ComposeOptions` type.
    pub(crate) fn transclusion_options_in(
        &self,
        context: &biscuit_file::FileResolutionContext,
    ) -> TransclusionOptions {
        TransclusionOptions {
            source: self.source.clone(),
            max_depth: self.max_transclusion_depth,
            allow_remote: self.allow_remote_transclusion,
            allow_local_markdown: self.allow_local_markdown,
            allow_local_code_text: self.allow_local_code,
            code_fallback_language: self.code_fallback_language.clone(),
            ignore_invalid: self.ignore_invalid_references,
            resolve_repo_root: self.resolve_repo_root,
            file_resolution_context: context.clone(),
            source_derivation: self.source_derivation.clone(),
            source_opening: self.source_opening.clone(),
        }
    }

    /// The current source's context, derived from the request's `context` by
    /// [`source_file_context`].
    ///
    /// A source with no path (a string, stdin, or URL) has no directory of its
    /// own, so it uses the request's context unchanged: its `cwd` is the
    /// request's. Deriving it to `.` would make it depend on the process
    /// directory and put it outside the request's tree.
    pub(crate) fn source_file_resolution_context_in(
        &self,
        context: &biscuit_file::FileResolutionContext,
    ) -> biscuit_file::FileResolutionContext {
        match &self.source {
            ComposeSource::File(path) => {
                source_file_context(context, path, &self.source_derivation, self.source_opening.as_ref())
            }
            _ => context.clone(),
        }
    }

    /// Builds the [`ResolutionContext`] used by read-side expression functions
    /// during interpolation.
    ///
    /// Carries the document's directory (so relative/`@` references
    /// resolve where the source lives), the configured magic search paths, and
    /// — only when remote reads are enabled — the run's remote-fetch runtime so
    /// HTTP(S) URL arguments read from the fetch cache rather than disk.
    ///
    /// [`ResolutionContext`]: super::super::expression::ResolutionContext
    pub(crate) fn expression_resolution_context_in(
        &self,
        request_context: &biscuit_file::FileResolutionContext,
        remote_fetch: &super::super::remote_fetch::RemoteFetchRuntime,
    ) -> super::super::expression::ResolutionContext {
        // The derived context decides `cwd`, so expression helpers that compare
        // it with their own `cwd` see the same spelling.
        let mut context = super::super::expression::ResolutionContext::new(
            self.source_file_resolution_context_in(request_context),
        );
        context.file_ref_fallback_dir = self.file_ref_fallback_dir.clone();
        context.remote_fetch = self.remote_reads_enabled().then(|| remote_fetch.clone());
        context.data = self.data_runtime();
        context.ctx_values = self.context_values_for_resolution();
        context.observations = self.context.observations().clone();
        if !self.suppress_shell_probes {
            context.shell_probe =
                crate::markdown::compose::shell_expansion::probe::ShellProbe::from_environment(self.context.env());
        }
        context.icmp = self.icmp_authority();
        context.glob_warnings = self.glob_warnings.clone();
        context.alias_resolutions = self.alias_resolutions.clone();
        context.current = self.current_authority();
        context.file_values = self.file_values.clone();
        context.nested_compose = self.nested_compose.clone();
        context.host_globals = self.host_globals.clone();
        context.iteration = self.expression_iteration_budget();
        context.passive = self.passive.clone();
        context.lists = self.list_authority();
        context.slot_session = self.slot_session.clone();
        context
    }

    /// Builds the [`ResolutionContext`] used by frontmatter interpolation and
    /// `$()` evaluation. Authorized remote reads share the compose run's same
    /// single-flight runtime as body interpolation.
    ///
    /// [`expression_resolution_context`]: Self::expression_resolution_context
    /// [`ResolutionContext`]: super::super::expression::ResolutionContext
    pub(crate) fn frontmatter_resolution_context_in(
        &self,
        request_context: &biscuit_file::FileResolutionContext,
    ) -> super::super::expression::ResolutionContext {
        let mut context = self.local_expression_resolution_context_in(request_context);
        context.remote_fetch = self.remote_reads_enabled().then(|| self.remote_fetch_runtime());
        context.nested_compose = self.nested_compose.clone();
        context
    }

    /// Builds the local-only expression context for the configured source.
    ///
    /// Hosts that evaluate document-authored expressions outside the main
    /// compose pipeline use this adapter so they retain the same immutable
    /// file-resolution snapshot, source derivation, and magic roots.
    pub(crate) fn local_expression_resolution_context_in(
        &self,
        request_context: &biscuit_file::FileResolutionContext,
    ) -> super::super::expression::ResolutionContext {
        // The derived context decides `cwd`, so expression helpers that compare
        // it with their own `cwd` see the same spelling.
        let mut context = super::super::expression::ResolutionContext::new(
            self.source_file_resolution_context_in(request_context),
        );
        context.file_ref_fallback_dir = self.file_ref_fallback_dir.clone();
        context.data = self.data_runtime();
        context.ctx_values = self.context_values_for_resolution();
        context.observations = self.context.observations().clone();
        if !self.suppress_shell_probes {
            context.shell_probe =
                crate::markdown::compose::shell_expansion::probe::ShellProbe::from_environment(self.context.env());
        }
        context.icmp = self.icmp_authority();
        context.glob_warnings = self.glob_warnings.clone();
        context.alias_resolutions = self.alias_resolutions.clone();
        context.current = self.current_authority();
        context.file_values = self.file_values.clone();
        context.host_globals = self.host_globals.clone();
        context.iteration = self.expression_iteration_budget();
        context.passive = self.passive.clone();
        context.lists = self.list_authority();
        context.slot_session = self.slot_session.clone();
        context
    }

    /// Types the document's uncontracted `load_data` reads of lists by
    /// `facts` in the passive call check, as an editor that already observed
    /// their declarations does. The check reads `facts` as supplied and opens
    /// nothing; composition still renders and validates every list it reads.
    #[must_use]
    pub fn with_list_facts(mut self, facts: Arc<crate::markdown::lists::ListFacts>) -> Self {
        self.list_facts = Some(facts);
        self
    }

    /// The declaration facts [`Self::with_list_facts`] supplied.
    pub(crate) fn list_facts(&self) -> Option<&crate::markdown::lists::ListFacts> {
        self.list_facts.as_deref()
    }

    /// The list authority every expression context of this request starts
    /// with: the request's list hosts, else its registered hosts, whichever
    /// host (if any) the document belongs to, so a host's list kind is
    /// recognized under any trigger selection.
    pub(crate) fn list_authority(&self) -> crate::markdown::lists::ListAuthority {
        crate::markdown::lists::ListAuthority::default()
            .with_registered_hosts(self.registered_hosts.clone().filter(|_| self.list_hosts.is_none()))
            .with_list_hosts(self.list_hosts.clone())
            .with_isolated_keys(self.list_isolated_keys.clone())
            .with_source_repositories(self.source_repositories.clone())
    }

    fn expression_iteration_budget(&self) -> super::super::expression::iteration::IterationBudget {
        if self.nested_compose.is_discovery() {
            super::super::expression::iteration::IterationBudget::discovery(self.iteration_limits)
        } else {
            self.iteration_budget.clone().unwrap_or_else(|| {
                super::super::expression::iteration::IterationBudget::new(self.iteration_limits)
            })
        }
    }

    fn context_values_for_resolution(&self) -> serde_json::Map<String, serde_json::Value> {
        match self.context.as_object() {
            serde_json::Value::Object(values) => values,
            _ => serde_json::Map::new(),
        }
    }

    /// Returns a `ShellExpansionOptions` view of the shell-related fields.
    ///
    /// Used internally to pass shell config to executor and policy functions
    /// without coupling them to the full `ComposeOptions` type.
    pub(crate) fn shell_options(&self) -> super::super::shell_expansion::ShellExpansionOptions {
        super::super::shell_expansion::ShellExpansionOptions {
            timeout: self.shell_timeout,
            timeout_behavior: self.shell_timeout_behavior,
            working_directory: self.shell_working_directory.clone(),
            approval_handler: self.shell_approval_handler.clone(),
            strip_ansi: self.shell_strip_ansi,
        }
    }

    /// Sets whether to strip ANSI escape codes for shell commands.
    #[must_use]
    pub fn with_shell_strip_ansi(mut self, enabled: bool) -> Self {
        self.shell_strip_ansi = enabled;
        self
    }

    /// Attach a baseline `SchemaRoot` that is merged with any
    /// `$schema` declared in the document before validation runs.
    ///
    /// Callers (e.g. claudine) can register a workspace-wide schema
    /// without editing every prompt file. When both baseline and
    /// document `$schema` declare the same property, the document
    /// side wins — matching the existing `schemas::resolve::merge`
    /// rule.
    #[must_use]
    pub fn with_baseline_schema(
        mut self,
        schema: simplified_schema::SchemaRoot,
    ) -> Self {
        self.baseline_schema = Some(schema);
        self.baseline_definitions = std::sync::Arc::default();
        // A caller-supplied baseline is not the cached Darkmatter default, even
        // if it happens to be structurally equal; clear the fast-path marker.
        self.baseline_is_darkmatter_default = false;
        self
    }

    /// [`Self::with_baseline_schema`] for a schema whose stored named types
    /// are references into `definitions`.
    #[must_use]
    pub(crate) fn with_baseline_schema_and_definitions(
        self,
        schema: simplified_schema::SchemaRoot,
        definitions: std::sync::Arc<simplified_schema::DefinitionTable>,
    ) -> Self {
        let mut opts = self.with_baseline_schema(schema);
        opts.baseline_definitions = definitions;
        opts
    }

    /// Attaches the Darkmatter baseline frontmatter schema as the baseline.
    ///
    /// This attaches the compiled-in baseline
    /// ([`darkmatter_base_schema`](crate::markdown::schemas::darkmatter_base_schema)),
    /// whose imports resolve without reading the disk, in the form that
    /// stores its shared types once, as
    /// [`darkmatter_base_json_schema`](crate::markdown::schemas::darkmatter_base_json_schema)
    /// lowers it. When both
    /// the baseline and the document `$schema` declare the same property, the
    /// document side wins.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::compose::ComposeOptions;
    ///
    /// let options = ComposeOptions::new().with_darkmatter_baseline_schema();
    /// ```
    #[must_use]
    pub fn with_darkmatter_baseline_schema(self) -> Self {
        let (schema, definitions) = crate::markdown::schemas::darkmatter_shared_baseline();
        let mut opts = self.with_baseline_schema_and_definitions(schema.clone(), std::sync::Arc::clone(definitions));
        // Mark the fast path: schema validation reuses the process-cached
        // compiled JSON Schema instead of re-converting per compose (F9).
        opts.baseline_is_darkmatter_default = true;
        opts
    }

    /// Enables repository-scoped schema-trigger discovery for file sources.
    ///
    /// This is opt-in for library hosts. The `md compose` CLI enables it by
    /// default; stdin, URL, and in-memory sources remain discovery-free.
    #[must_use]
    pub fn with_trigger_schemas(mut self, enabled: bool) -> Self {
        self.trigger_schemas = enabled;
        self
    }

    /// Whether this document's body prose interpolates (it does unless an
    /// `interpolate=false` inclusion disabled it).
    pub(crate) fn prose_enabled(&self) -> bool {
        self.prose_interpolation == ProseInterpolation::Enabled
    }

    /// Internal builder: sets whether prose interpolation is evaluated.
    #[must_use]
    pub(crate) fn with_prose_interpolation(mut self, setting: ProseInterpolation) -> Self {
        self.prose_interpolation = setting;
        self
    }

    /// Internal builder: toggles parent-wins behavior for the `replace` map.
    #[must_use]
    pub(crate) fn with_replace_parent_wins(mut self, enabled: bool) -> Self {
        self.replace_parent_wins = enabled;
        self
    }

    /// Sets the remote read configuration.
    #[must_use]
    pub fn with_remote_read_config(mut self, config: RemoteReadConfig) -> Self {
        self.remote_read_config = config;
        self
    }

    /// Whether the remote-fetch capability is enabled for this run.
    ///
    /// Read-side expression URL reads (`markdown_title(url)`, `frontmatter(url)`,
    /// …) are a separate capability from `::file`/`::code` block transclusion: a
    /// caller that configures an allowed host via [`with_remote_read_config`],
    /// or whose configuration says `network: allow`, enables them without
    /// also opting into remote transclusion. Block transclusion keeps its own
    /// explicit [`with_allow_remote_transclusion`] gate. A configured
    /// `network: ask` enables them too, so a URL read reports the approval
    /// it needs. An empty allowlist and a denied `network` with the
    /// transclusion flag unset mean remote reads stay fully disabled,
    /// preserving the deny-all default.
    ///
    /// [`with_remote_read_config`]: Self::with_remote_read_config
    /// [`with_allow_remote_transclusion`]: Self::with_allow_remote_transclusion
    pub(crate) fn remote_reads_enabled(&self) -> bool {
        let network = self.network_permission();
        self.allow_remote_transclusion
            || self.remote_read_config.http_hosts().next().is_some()
            || network.allows_every_host()
            || network.requires_approval()
    }

    /// The request's ICMP authority with its grants derived from the
    /// `--allow host=HOST` allowlist.
    ///
    /// Sharing one entry point with HTTP is deliberate (R6), but the two
    /// policies stay disjoint: a CIDR entry grants ICMP and nothing else, and a
    /// hostname or wildcard grants HTTP and nothing else.
    pub(crate) fn icmp_authority(&self) -> crate::markdown::compose::icmp::IcmpAuthority {
        self.icmp.with_grants(&self.remote_read_config.allowed_hosts)
    }

    /// Installs the invocation's refresh capability for the lazy `current` root.
    ///
    /// A caller holding its own launch evidence — Claudine's invocation
    /// authority, or a test's scripted provider — passes one here so
    /// `current.<key>` observes that evidence instead of the host. Without one,
    /// a caller-supplied request fails closed and a Darkmatter-owned request
    /// refreshes at the context's retained anchor.
    #[must_use]
    pub fn with_current_provider(
        mut self,
        provider: std::sync::Arc<dyn crate::markdown::compose::context::CurrentProvider>,
    ) -> Self {
        self.current = self.current.with_provider(provider);
        self
    }

    /// The request's effective refresh authority for the lazy `current` root.
    ///
    /// An explicitly installed provider always wins. Otherwise a
    /// [`DarkmatterOwned`] request — the one authority that already permits
    /// host discovery at the retained anchor — gets the anchored ambient
    /// refresh, and a caller-supplied or caller-extended request gets nothing,
    /// so its unsupplied capabilities fail closed (decision D5).
    ///
    /// [`DarkmatterOwned`]: super::authority::ContextAuthority::DarkmatterOwned
    ///
    /// The authority admits the members the selected catalog adds to
    /// `current` ([`Self::global_catalog`]).
    pub(crate) fn current_authority(&self) -> crate::markdown::compose::context::CurrentAuthority {
        let authority = match self.selected_catalog() {
            Some(catalog) => self.current.with_catalog(catalog),
            None => self.current.clone(),
        };
        if authority.has_provider() {
            return authority;
        }
        match self.context_authority {
            super::authority::ContextAuthority::DarkmatterOwned => authority.with_ambient_refresh(&self.context),
            _ => authority,
        }
    }

    /// Selects `catalog` as the host catalog of this composition and every
    /// transcluded child: the catalog that types the host's globals for the
    /// call check and whose extension of the reserved `current` root
    /// ([`GlobalCatalog::current_extension`](crate::markdown::schemas::catalog::GlobalCatalog::current_extension))
    /// the runtime admits and the checker types. An executable host
    /// (Claudine) selects its compiled catalog here; a registered host chosen
    /// with [`Self::with_selected_host`] supplies its own, which wins.
    ///
    /// Default: none, so `current` has only Darkmatter's built-in members.
    #[must_use]
    pub fn with_global_catalog(mut self, catalog: crate::markdown::schemas::catalog::CatalogHandle) -> Self {
        self.current = self.current.with_catalog(catalog);
        self
    }

    /// The host catalog this composition is analyzed and evaluated under:
    /// the selected registered host's ([`Self::with_selected_host`]), else
    /// the one [`Self::with_global_catalog`] selected.
    pub fn global_catalog(&self) -> Option<&crate::markdown::schemas::catalog::GlobalCatalog> {
        match &self.selected_host {
            Some(profile) => Some(profile.globals().as_ref()),
            None => self.current.catalog(),
        }
    }

    /// [`Self::global_catalog`] as a handle the request's authority holds.
    fn selected_catalog(&self) -> Option<crate::markdown::schemas::catalog::CatalogHandle> {
        self.selected_host.as_ref().map(|profile| Arc::clone(profile.globals()).into())
    }

    /// Adds a single allowed host for remote URL reads.
    ///
    /// Convenience wrapper that appends to the existing allowlist.
    #[must_use]
    pub fn with_allowed_host(mut self, host: impl Into<String>) -> Self {
        self.remote_read_config.allowed_hosts.push(host.into());
        self
    }

    /// Sets the maximum number of concurrent remote fetches.
    #[must_use]
    pub fn with_remote_concurrency(mut self, cap: usize) -> Self {
        self.remote_read_config.remote_concurrency = cap.max(1);
        self
    }

    /// Sets the remote artifact TTL override.
    ///
    /// When `None` (default), server-provided cache headers are used.
    #[must_use]
    pub fn with_remote_ttl(mut self, ttl: Option<Duration>) -> Self {
        self.remote_read_config.remote_ttl = ttl;
        self
    }

    /// Forces revalidation of remote artifacts even when cached content
    /// is otherwise fresh.
    #[must_use]
    pub fn with_remote_refresh(mut self, refresh: bool) -> Self {
        self.remote_read_config.refresh = refresh;
        self
    }

    /// Sets the freshness mode for remote cache artifacts.
    #[must_use]
    pub fn with_remote_freshness_mode(mut self, mode: RemoteFreshnessMode) -> Self {
        self.remote_read_config.freshness_mode = mode;
        self
    }

    /// Returns a reference to the remote read configuration.
    pub fn remote_read_config(&self) -> &RemoteReadConfig {
        &self.remote_read_config
    }

    /// Internal builder: sets a one-off replace map for this document only.
    #[must_use]
    pub(crate) fn with_one_off_replace(
        mut self,
        replace: Option<serde_json::Map<String, serde_json::Value>>,
    ) -> Self {
        self.one_off_replace = replace;
        self
    }

    /// Replaces the captured runtime context.
    ///
    /// Use this to share a single captured context between validation
    /// and compose, avoiding redundant capture work. The supplied context is
    /// frozen, as with [`new_with_context`](Self::new_with_context); call
    /// [`with_context_authority`](Self::with_context_authority) afterwards to
    /// let composition grow it.
    pub fn with_context(mut self, context: ComposeContext) -> Self {
        self.context = context;
        self.context_authority = super::authority::ContextAuthority::CallerSupplied;
        self
    }

    /// Fails the document on every reported warning `policy` blocks. A
    /// warning found by the passive call check blocks before any expression
    /// or shell of that document runs.
    #[must_use]
    pub fn with_blocking_policy(mut self, policy: crate::markdown::compose::policy::BlockingPolicy) -> Self {
        self.blocking_policy = std::sync::Arc::new(policy);
        self
    }

    /// The policy that decides which reported warnings fail the document.
    pub fn blocking_policy(&self) -> &crate::markdown::compose::policy::BlockingPolicy {
        &self.blocking_policy
    }

    /// Enables or disables performance metric collection.
    #[must_use]
    pub fn with_perf(mut self, enabled: bool) -> Self {
        self.perf_enabled = enabled;
        self
    }

    /// Attaches a pre-computed preflight graph to seed block transclusion.
    ///
    /// When set, the transclusion engine reuses the graph's
    /// [`PreflightGraphEdge`](super::super::preflight::PreflightGraphEdge)
    /// resolved targets as a resolution cache, skipping a second
    /// target-resolution pass for `::file` / `::url` directives the preflight
    /// walk already resolved. Directives are still parsed from the current
    /// content so replacement spans are never reused from the preflight walk
    /// (which runs before frontmatter shell expansion and other offset-shifting
    /// stages). The typical flow is:
    ///
    /// 1. Call `Markdown::compose_preflight(&request)` to collect the
    ///    approval set and the graph.
    /// 2. Authorize the approval set with the caller's policy/prompt.
    /// 3. Compose with
    ///    `request.map_options(|o| o.with_pre_approved_commands(...).with_preflight_graph(report.preflight_graph))`.
    ///
    /// `None` (the default) preserves the legacy behavior: the transclusion
    /// engine parses directives and resolves targets itself.
    #[must_use]
    pub fn with_preflight_graph(mut self, graph: PreflightGraphNode) -> Self {
        self.preflight_graph = Some(Arc::new(graph));
        self
    }

    /// Returns a reference to the attached preflight graph, if any.
    pub fn preflight_graph(&self) -> Option<&PreflightGraphNode> {
        self.preflight_graph.as_deref()
    }

    /// Defers the named top-level frontmatter keys from every compose-time
    /// value-resolution pass (`{{ }}` interpolation, whole-value expansion,
    /// `$(...)` shell expansion, and schema value interpolation).
    ///
    /// A deferred key survives in `effective_frontmatter` with its authored
    /// `{{ }}` / structure intact, preserving its JSON type and shape. The
    /// caller owns event-time interpolation of deferred subtrees. A compose-time
    /// (non-deferred) key that *references* a deferred key is rejected during
    /// dependency analysis so a raw lifecycle subtree cannot leak into an
    /// early-bound value.
    ///
    /// Schema problems on a deferred key are left to the caller, which
    /// judges them when it runs the events. Under
    /// [`with_selected_host`](Self::with_selected_host) no caller runs the
    /// host's events, so the composition verdict keeps them.
    ///
    /// Default: empty (no behavior change).
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::compose::ComposeOptions;
    ///
    /// let options = ComposeOptions::new()
    ///     .with_exclude_keys(["failure", "start"]);
    /// ```
    #[must_use]
    pub fn with_exclude_keys(
        mut self,
        keys: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.exclude_keys = keys.into_iter().map(|k| k.into()).collect();
        self
    }

    /// Returns the set of top-level frontmatter keys deferred from
    /// compose-time resolution.
    pub fn exclude_keys(&self) -> &std::collections::HashSet<String> {
        &self.exclude_keys
    }

    /// Declares host globals for this composition and every transcluded child.
    ///
    /// A variable root is classified as a reserved namespace, then a declared
    /// global, then a document property, so a declared global wins over a
    /// same-named frontmatter key for bare, dotted, and bracket reads in
    /// frontmatter and body interpolation, `when=` conditions, and page
    /// blocks, while `fm.<name>` still reads the key. A compose-time
    /// frontmatter value may read a declared global even when a deferred key
    /// ([`with_exclude_keys`](Self::with_exclude_keys)) has the same name.
    /// Reading a global declared unavailable fails with
    /// [`BindingError::Unavailable`](crate::markdown::compose::expression::BindingError::Unavailable).
    ///
    /// Default: none.
    #[must_use]
    pub fn with_host_globals(
        mut self,
        globals: crate::markdown::compose::expression::HostGlobals,
    ) -> Self {
        self.host_globals = Some(globals);
        // A caller's own globals are executable host options: they replace a
        // selected registered host's analysis view.
        self.selected_host = None;
        self
    }

    /// Sets the frontmatter keys whose OBJECT values render their `name` string
    /// field when interpolated in inline string context (`{{key}}`).
    ///
    /// Whole-value spans, dotted paths (`{{key.x}}`), and typed `get()` lookups
    /// are unaffected. Empty by default; Claudine sets
    /// `["state","previous","next"]` for sequence steps.
    #[must_use]
    pub fn with_name_coercion_keys(mut self, keys: Vec<String>) -> Self {
        self.name_coercion_keys = keys;
        self
    }

    /// Composes without owning the document's schema verdict: frontmatter is
    /// still coerced to the declared types, but no schema problem is reported.
    ///
    /// Set it only when a later terminal pass composes the settled document and
    /// reports the verdict — a shell-discovery pass, or a read taken before an
    /// `initialize` stage that may still add or repair the offending property.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::compose::ComposeOptions;
    ///
    /// let options = ComposeOptions::new().with_deferred_schema_verdict(true);
    /// ```
    #[must_use]
    pub fn with_deferred_schema_verdict(mut self, deferred: bool) -> Self {
        self.defer_schema_verdict = deferred;
        self
    }

    /// Leaves the document and baseline verdict on shell-resolved frontmatter
    /// to the caller, which re-validates the composed frontmatter itself.
    ///
    /// Compose still judges values a shell result suffix (`::ok`,
    /// `::exit-code`, `::result`) typed, and runs its full post-shell pass
    /// when trigger schemas are enabled, since the caller does not see
    /// trigger schemas. Leave it unset unless the caller validates the
    /// post-shell frontmatter; otherwise a `$(...)` that prints an invalid
    /// value is accepted.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::compose::ComposeOptions;
    ///
    /// let options = ComposeOptions::new().with_caller_owned_post_shell_verdict(true);
    /// ```
    #[must_use]
    pub fn with_caller_owned_post_shell_verdict(mut self, caller_owned: bool) -> Self {
        self.caller_owns_post_shell_verdict = caller_owned;
        self
    }

    /// Judges the compose-time schema verdict at a runtime phase instead of
    /// the unphased authoring contract.
    ///
    /// `Some(SchemaPhase::Launch)` lets a required-but-not-eager property stay
    /// absent (a later actor is expected to supply it) while still requiring
    /// every `required; eager` property and type-checking every present value.
    /// An eager-only property stays optional: `eager` decides when a supplied
    /// value is validated, not whether it must exist. `None` (the default)
    /// keeps the existing unphased verdict.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::compose::ComposeOptions;
    /// use simplified_schema::SchemaPhase;
    ///
    /// let options = ComposeOptions::new().with_schema_phase(Some(SchemaPhase::Launch));
    /// ```
    #[must_use]
    pub fn with_schema_phase(
        mut self,
        phase: Option<simplified_schema::SchemaPhase>,
    ) -> Self {
        self.schema_phase = phase;
        self
    }

    /// The runtime schema phase the compose-time verdict is judged at, if any.
    pub fn schema_phase(&self) -> Option<simplified_schema::SchemaPhase> {
        self.schema_phase
    }

    /// Judges the root document's [`SchemaPhase::Launch`](simplified_schema::SchemaPhase::Launch)
    /// verdict as an agent prompt's launch, for a host about to start a
    /// provider with this document. Has no effect unless
    /// [`with_schema_phase`](Self::with_schema_phase) selects the launch phase.
    ///
    /// With it, a top-level `null` the document itself wrote for a required
    /// SimplifiedSchema property whose type rejects `null` is a launch
    /// placeholder
    /// ([`EffectiveSchema::prompt_launch_instance`](crate::markdown::schemas::EffectiveSchema::prompt_launch_instance)):
    /// the verdict and its type conversion treat it as absent, so a deferred
    /// property passes and an eager one is reported missing. A `null` a
    /// caller, inherited state, or a default supplied keeps its type check,
    /// and an eager `file` value must still name an existing file. The
    /// composed frontmatter keeps the `null` as written.
    ///
    /// A transcluded or nested child is composed without it: a fragment is
    /// not the prompt being launched. `md compose` never sets it.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::compose::ComposeOptions;
    /// use simplified_schema::SchemaPhase;
    ///
    /// let options = ComposeOptions::new()
    ///     .with_schema_phase(Some(SchemaPhase::Launch))
    ///     .with_prompt_launch_validation(true);
    /// assert!(options.prompt_launch_validation());
    /// ```
    #[must_use]
    pub fn with_prompt_launch_validation(mut self, enabled: bool) -> Self {
        self.prompt_launch_validation = enabled;
        self
    }

    #[allow(missing_docs)]
    pub fn prompt_launch_validation(&self) -> bool {
        self.prompt_launch_validation
    }

    /// Sets the explicit fallback directory for caller-supplied file references
    /// (typically the captured launch area).
    ///
    /// Propagated into both [`expression_resolution_context`] and
    /// [`frontmatter_resolution_context`] as
    /// [`ResolutionContext::file_ref_fallback_dir`], and into the
    /// [`DarkmatterSchemas`] builder used by the compose-stage schema
    /// validation. Resolution still tries `base_dir` (the document directory)
    /// first; only when that misses does it consult the fallback.
    ///
    /// [`expression_resolution_context`]: Self::expression_resolution_context
    /// [`frontmatter_resolution_context`]: Self::frontmatter_resolution_context
    /// [`ResolutionContext::file_ref_fallback_dir`]: super::super::expression::ResolutionContext::file_ref_fallback_dir
    /// [`DarkmatterSchemas`]: crate::markdown::schemas::DarkmatterSchemas
    #[must_use]
    pub fn with_file_ref_fallback_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.file_ref_fallback_dir = Some(dir.into());
        self
    }

    /// Attaches a single remote-fetch runtime shared by `compose_preflight` and
    /// the subsequent `compose_with` pass.
    ///
    /// Callers that run pre-flight collection before composing (the CLI's
    /// approval lifecycle) should call this once so both stages fetch each
    /// remote URL exactly once instead of twice. The runtime is built with the
    /// same transport-cache resolution `compose_with` uses, honoring
    /// `cache_root` / `cache_namespace`, and with the `network` permission
    /// of the configuration snapshot attached so far; attach the snapshot
    /// ([`Self::with_config_snapshot`]) first. A request whose snapshot decides
    /// `network` differently replaces the runtime rather than fetch under a
    /// stale decision.
    #[must_use]
    pub fn with_shared_remote_fetch(mut self) -> Self {
        self.remote_fetch = Some(self.build_remote_fetch_runtime());
        self
    }

    /// [`Self::with_shared_remote_fetch`] with `config`'s hosts, concurrency,
    /// and freshness in place of the attached remote-read configuration,
    /// which is left as it is. A command attaches the runtime its
    /// composition fetches with before an earlier pass that must not take
    /// the configuration's other grants (`md compose`'s reference check
    /// takes no ICMP grant), so both passes fetch each URL once.
    #[must_use]
    pub fn with_shared_remote_fetch_under(mut self, config: &crate::markdown::compose::remote::RemoteReadConfig) -> Self {
        let attached = std::mem::replace(&mut self.remote_read_config, config.clone());
        self.remote_fetch = Some(self.build_remote_fetch_runtime());
        self.remote_read_config = attached;
        self
    }

    /// Attaches a fresh `load_data` runtime that every pass cloned from these
    /// options shares: one memo and one read set for the whole command.
    ///
    /// A command that runs several passes (a reference check, pre-flight,
    /// lifecycle events, then composition) calls this once before building
    /// its first request, so a file is read once across them and the read set
    /// lists every pass's reads. A root composition with none attached builds
    /// its own.
    ///
    /// ## Examples
    ///
    /// ```
    /// use darkmatter::markdown::compose::ComposeOptions;
    ///
    /// let options = ComposeOptions::new().with_shared_data_runtime();
    /// let check = options.clone();
    /// assert!(check.data_runtime_handle().unwrap().same_instance(options.data_runtime_handle().unwrap()));
    /// ```
    #[must_use]
    pub fn with_shared_data_runtime(mut self) -> Self {
        self.data_runtime = Some(crate::markdown::compose::DataRuntime::new());
        self
    }

    /// Attaches `runtime` as the shared `load_data` runtime, so the caller
    /// keeps a handle to its read set and counters.
    #[must_use]
    pub fn with_data_runtime(mut self, runtime: crate::markdown::compose::DataRuntime) -> Self {
        self.data_runtime = Some(runtime);
        self
    }

    /// Resolves schema templates (schemas holding `{{ … }}` slots) through
    /// `session` in every pass cloned from these options, so the command's
    /// grants are decided once and each template is pinned to one snapshot.
    /// Without one a root composition builds its own session from the
    /// request (its data runtime, repository, `--allow host=HOST` values,
    /// home, and approval handler).
    #[must_use]
    pub fn with_slot_session(mut self, session: Arc<crate::markdown::schemas::slots::SlotSession>) -> Self {
        self.slot_session = Some(session);
        self
    }

    /// The attached schema-slot session, if any.
    pub fn slot_session(&self) -> Option<&Arc<crate::markdown::schemas::slots::SlotSession>> {
        self.slot_session.as_ref()
    }

    /// Supplies the configuration snapshot the caller captured for the
    /// request's repository, so preparing the request loads nothing.
    ///
    /// Required by [`ComposeRequest::with_context`](super::request::ComposeRequest::with_context)
    /// when its context names a repository. The snapshot must be the
    /// projection of the repository that context names
    /// ([`ConfigSnapshot::with_repository_projection`](crate::config::load::ConfigSnapshot::with_repository_projection)
    /// for a source in another repository).
    #[must_use]
    pub fn with_config_snapshot(mut self, snapshot: Arc<crate::config::load::ConfigSnapshot>) -> Self {
        self.config_snapshot = Some(snapshot);
        self.align_remote_network();
        self
    }

    /// The `network` permission of the attached configuration snapshot;
    /// deny without one. Composition and schema-slot URL reads both take
    /// their host consent from it.
    pub(crate) fn network_permission(&self) -> crate::config::network::NetworkPermission {
        crate::config::network::NetworkPermission::from_snapshot(self.config_snapshot.as_deref())
    }

    /// Replaces an attached remote-fetch runtime built under another
    /// `network` decision than the attached snapshot's. A runtime that
    /// already agrees is kept, so the passes sharing it still fetch each URL
    /// once.
    pub(crate) fn align_remote_network(&mut self) {
        if let Some(runtime) = &self.remote_fetch
            && *runtime.network() != self.network_permission()
        {
            self.remote_fetch = Some(self.build_remote_fetch_runtime());
        }
    }

    /// Attaches a remote-fetch runtime to a request that can read remote
    /// content and has none, so every pass of the request (approval
    /// discovery, a reference check, composition) fetches each URL once. A
    /// dry run attaches its session's runtime, which persists nothing.
    pub(crate) fn attach_remote_fetch(&mut self) {
        if self.remote_fetch.is_none() && self.remote_reads_enabled() {
            self.remote_fetch = Some(self.build_remote_fetch_runtime());
        }
    }

    /// What an attached remote-fetch runtime was built from besides the
    /// `network` permission, which [`Self::align_remote_network`] follows.
    pub(crate) fn remote_fetch_settings(&self) -> RemoteFetchSettings {
        RemoteFetchSettings {
            runtime: self.remote_fetch.as_ref().map(RemoteFetchRuntime::weak_id),
            config: self.remote_read_config.clone(),
            cache_root: self.cache_root.clone(),
            cache_namespace: self.cache_namespace.clone(),
        }
    }

    /// Rebuilds the attached runtime when a change since `before` kept it
    /// but changed the hosts, concurrency, freshness, or transport cache it
    /// fetches under. A runtime the change supplied itself is kept, and so is
    /// the session's runtime a dry run switched to
    /// ([`Self::with_passive_session`]).
    pub(crate) fn refresh_remote_fetch(&mut self, before: &RemoteFetchSettings) {
        let (Some(runtime), Some(previous)) = (&self.remote_fetch, &before.runtime) else {
            return;
        };
        let now = self.remote_fetch_settings();
        if runtime.weak_id().same_instance(previous)
            && (now.config != before.config
                || now.cache_root != before.cache_root
                || now.cache_namespace != before.cache_namespace)
        {
            self.remote_fetch = Some(self.build_remote_fetch_runtime());
        }
    }

    /// Attaches the request's registered hosts, loaded once per request from
    /// its configuration snapshot
    /// ([`RegisteredHosts::load`](crate::config::registration::RegisteredHosts::load)).
    /// The host that identifies a document then layers its matching triggers
    /// into the document's schema, and [`Self::host_selection_for`] names it.
    ///
    /// Options carrying a caller's own host globals
    /// ([`Self::with_host_globals`]) keep them: registration never replaces
    /// an executable host's options, and no registered layer is added.
    #[must_use]
    pub fn with_registered_hosts(mut self, hosts: Arc<crate::config::registration::RegisteredHosts>) -> Self {
        self.registered_hosts = Some(hosts);
        self
    }

    /// Attaches registered hosts for their list kinds alone: `load_data`
    /// renders a file of a kind they declare list metadata for, while
    /// host selection, schema layering, and [`Self::registered_hosts`] are
    /// unchanged. They load only when a read meets a candidate kind, and
    /// their identity, not their content, enters the composition identity.
    /// An executable host whose own registration is compiled in (Claudine)
    /// passes it here, so its compositions read its list kinds as `md`
    /// reads the installed registration. Takes precedence over
    /// [`Self::with_registered_hosts`] for list kinds.
    #[must_use]
    pub fn with_list_hosts(mut self, hosts: crate::markdown::lists::ListHosts) -> Self {
        self.list_hosts = Some(hosts);
        self
    }

    /// The attached registered hosts.
    pub fn registered_hosts(&self) -> Option<&Arc<crate::config::registration::RegisteredHosts>> {
        self.registered_hosts.as_ref()
    }

    /// The registered hosts that apply to this request's documents: `None`
    /// when none are attached or the caller supplied its own host globals.
    pub(crate) fn applied_registered_hosts(&self) -> Option<&Arc<crate::config::registration::RegisteredHosts>> {
        self.registered_hosts.as_ref().filter(|_| !self.has_caller_host_globals())
    }

    /// Whether the caller supplied its own host globals
    /// ([`Self::with_host_globals`]), which opts out of registration.
    fn has_caller_host_globals(&self) -> bool {
        self.host_globals.is_some() && self.selected_host.is_none()
    }

    /// Composes with `profile`'s passive view: the root document is one the
    /// registered host `profile` identifies, composed by a caller that is not
    /// that host (`md compose`). The host's globals are declared for analysis
    /// and typing ([`RegisteredHostProfile::analysis_globals`](crate::config::registration::RegisteredHostProfile::analysis_globals)),
    /// so a read of one is no undeclared property, and fail as unavailable
    /// when read; the registered layer keeps applying. Registration supplies
    /// types, never values or handlers. Keys deferred with
    /// [`with_exclude_keys`](Self::with_exclude_keys) are still never
    /// rendered, but their schema problems stay in this composition's
    /// verdict, as `md schema validate` reports them: nothing later judges a
    /// host event `md` does not run.
    ///
    /// Options that already carry a caller's own host globals
    /// ([`Self::with_host_globals`], Claudine's executable host) are returned
    /// unchanged: registration never replaces runtime authority.
    #[must_use]
    pub fn with_selected_host(mut self, profile: Arc<crate::config::registration::RegisteredHostProfile>) -> Self {
        if self.has_caller_host_globals() {
            return self;
        }
        self.host_globals = profile.analysis_globals();
        self.selected_host = Some(profile);
        self
    }

    /// The registered host [`Self::with_selected_host`] attached.
    pub fn selected_host(&self) -> Option<&Arc<crate::config::registration::RegisteredHostProfile>> {
        self.selected_host.as_ref()
    }

    /// The host `source` is analyzed as, judged in `context` (the source's
    /// own context): [`select`](crate::config::registration::select) over the
    /// attached registered hosts. [`HostSelection::Md`](crate::config::registration::HostSelection::Md)
    /// when the caller supplied its own host globals. Passive; the selection's
    /// warnings are returned with it.
    pub fn host_selection_for(
        &self,
        source: &crate::markdown::Markdown,
        context: &biscuit_file::FileResolutionContext,
    ) -> crate::config::registration::Selected {
        if self.has_caller_host_globals() {
            return crate::config::registration::Selected::md();
        }
        let document = match source.source() {
            Some(crate::markdown::compose::ComposeSource::File(path)) => Some(path.as_path()),
            _ => None,
        };
        crate::config::registration::select(
            self.registered_hosts.as_deref(),
            &crate::markdown::schemas::frontmatter_as_json(source),
            document,
            context,
        )
    }

    /// The supplied (or, once a request holds these options, captured)
    /// configuration snapshot.
    pub fn config_snapshot(&self) -> Option<&Arc<crate::config::load::ConfigSnapshot>> {
        self.config_snapshot.as_ref()
    }

    /// The attached `load_data` runtime, if any.
    pub fn data_runtime_handle(&self) -> Option<&crate::markdown::compose::DataRuntime> {
        self.data_runtime.as_ref()
    }

    /// Returns the attached `load_data` runtime, otherwise a fresh one that
    /// shares nothing.
    pub(crate) fn data_runtime(&self) -> crate::markdown::compose::DataRuntime {
        self.data_runtime.clone().unwrap_or_default()
    }

    /// Empties the attached runtime's memo after a command or a lifecycle
    /// side effect ran. With none attached there is no memo anyone else could read.
    pub(crate) fn invalidate_data_memo(&self) {
        if let Some(runtime) = &self.data_runtime {
            runtime.invalidate_memo();
        }
    }

    /// Returns the shared remote-fetch runtime when one is attached, otherwise
    /// builds a fresh one with the transport cache resolved from `cache_root`.
    pub(crate) fn remote_fetch_runtime(&self) -> RemoteFetchRuntime {
        self.remote_fetch
            .clone()
            .unwrap_or_else(|| self.build_remote_fetch_runtime())
    }

    /// Builds a remote-fetch runtime with the transport cache resolved from
    /// `cache_root` / `cache_namespace` (absent → network-only, no cross-run
    /// cache). Performs no filesystem I/O: the store creates its directories
    /// on the first remote body it writes.
    fn build_remote_fetch_runtime(&self) -> RemoteFetchRuntime {
        // A dry run fetches what the policy allows but persists nothing.
        let remote_store = self.cache_root.as_ref().filter(|_| self.passive.is_none()).map(|root| {
            Arc::new(FileStore::at(FileStore::resolve_cache_root(
                root,
                self.cache_namespace.as_deref(),
            )))
        });
        let runtime =
            RemoteFetchRuntime::with_store_and_network(&self.remote_read_config, remote_store, self.network_permission());
        // A dry run's passes share one runtime per fetch policy, so a URL
        // they all read is fetched once.
        match &self.passive {
            Some(session) => session.observations().remote(runtime),
            None => runtime,
        }
    }

    // ── Getters ────────────────────────────────────────────────────

    /// Returns the maximum transclusion depth.
    #[must_use]
    pub fn max_transclusion_depth(&self) -> usize {
        self.max_transclusion_depth
    }

    /// Whether an untyped `::map` source is a warning rather than an error.
    #[must_use]
    pub fn allow_untyped_map_variables(&self) -> bool {
        self.allow_untyped_map_variables
    }

    /// Whether an untyped `::filter` source is a warning rather than an error.
    #[must_use]
    pub fn allow_untyped_filter_variables(&self) -> bool {
        self.allow_untyped_filter_variables
    }

    /// The request-wide visit and expansion-byte allowances.
    #[must_use]
    pub fn iteration_limits(&self) -> super::super::expression::iteration::IterationLimits {
        self.iteration_limits
    }
}

impl Default for ComposeOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// Source context for compose execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposeSource {
    /// Source is unknown (e.g., in-memory string).
    Unknown,
    /// Source is a local file.
    File(PathBuf),
    /// Source is a URL.
    Url(Url),
}

impl serde::Serialize for ComposeSource {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Unknown => serializer.serialize_none(),
            Self::File(path) => serializer.serialize_str(&path.display().to_string()),
            Self::Url(url) => serializer.serialize_str(url.as_str()),
        }
    }
}

impl ComposeSource {
    /// Creates a file source from a path reference.
    pub fn infer_from_path(path: impl AsRef<Path>) -> Self {
        Self::File(path.as_ref().to_path_buf())
    }

    /// The file or URL a diagnostic names for this source; `None` for input
    /// with no named origin.
    pub fn document_path(&self) -> Option<PathBuf> {
        match self {
            Self::File(path) => Some(path.clone()),
            Self::Url(url) => Some(url.as_str().into()),
            Self::Unknown => None,
        }
    }

    /// Returns a human-readable form of the source.
    ///
    /// - `File` → the path's lossy string form.
    /// - `Url`  → the URL's string form.
    /// - `Unknown` → `<stdin>`.
    ///
    /// Use this when surfacing the source in diagnostics or logs so callers
    /// don't have to special-case the URL/Unknown arms.
    pub fn display(&self) -> std::borrow::Cow<'_, str> {
        match self {
            Self::File(path) => path.to_string_lossy(),
            Self::Url(url) => std::borrow::Cow::Borrowed(url.as_str()),
            Self::Unknown => std::borrow::Cow::Borrowed("<stdin>"),
        }
    }
}

/// Transclusion-specific options (internal convenience type).
///
/// These fields are mirrored on `ComposeOptions` for the public API.
/// This struct exists so internal functions (resolver, toc_linking) can
/// receive only the transclusion-related fields without coupling to
/// the full `ComposeOptions` type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TransclusionOptions {
    /// Source context of the document being composed.
    pub source: ComposeSource,

    /// Maximum recursive include depth.
    pub max_depth: usize,

    /// Whether remote transclusion is allowed.
    pub allow_remote: bool,

    /// Whether local markdown files can be included with `::file`.
    pub allow_local_markdown: bool,

    /// Whether local text files can be included with `::code`.
    pub allow_local_code_text: bool,

    /// Fallback code language for unknown extensions.
    pub code_fallback_language: String,

    /// Explicit override for invalid-reference behavior.
    pub ignore_invalid: Option<bool>,

    /// Whether repo-root (`@`) resolution is enabled.
    pub resolve_repo_root: bool,

    /// The request's context, inherited by every nested document.
    pub file_resolution_context: biscuit_file::FileResolutionContext,

    /// How the current file source entered the traversal.
    pub(crate) source_derivation: SourceDerivation,

    /// The reference that opened the current file source, if known.
    pub(crate) source_opening: Option<SourceOpening>,
}

/// Unit tests that never resolve a file anchor the context at the system
/// temporary directory.
#[cfg(test)]
impl Default for TransclusionOptions {
    fn default() -> Self {
        Self {
            source: ComposeSource::Unknown,
            max_depth: 16,
            allow_remote: false,
            allow_local_markdown: true,
            allow_local_code_text: true,
            code_fallback_language: "txt".to_string(),
            ignore_invalid: None,
            resolve_repo_root: true,
            file_resolution_context: biscuit_file::FileResolutionContext::new(std::env::temp_dir()),
            source_derivation: SourceDerivation::Ordinary,
            source_opening: None,
        }
    }
}

// ── Shared options field-classification authority ──────────────────
//
// One crate-private, exhaustive classification of every `ComposeOptions`
// field. It destructures `ComposeOptions` **without `..`** so a newly added
// field is a compile error here until its identity treatment is chosen. Two
// purpose-specific products are derived from this single inventory:
//
//   * `ReferenceGraphOptionsIdentity::capture` — conservative, fail-closed
//     graph identity covering every field (value fingerprint + weak instance
//     handles for the three stateful `Arc`-backed fields).
//   * `ComposeOptions::compose_cache_fingerprint` — the compose-cache value
//     fingerprint over only the output-affecting subset. `options_hash`
//     delegates to it; there is no third parallel field inventory.
//
// The versioned domain marker prevents collisions with unrelated hashed
// content and lets the encoding evolve deliberately.
const OPTIONS_IDENTITY_DOMAIN: &str = "dm.compose-options.v2";

/// Versioned domain marker for the compose-cache options fingerprint.
///
/// Distinct from [`OPTIONS_IDENTITY_DOMAIN`] (the graph identity) so the two
/// products of the single classification never collide, and distinct from the
/// historical `options_hash` string-join encoding this replaced. Compose-cache
/// keys are run-local, so bumping the version invalidates nothing on disk.
const CACHE_OPTIONS_DOMAIN: &str = "dm.compose-cache-options.v1";

/// Versioned domain marker for the reference-graph's complete runtime-context
/// encoding. Kept distinct from the compose-cache `context_hash` product so
/// the two encodings can evolve independently.
const GRAPH_CONTEXT_DOMAIN: &str = "dm.compose-graph-context.v1";

/// Versioned domain marker for [`file_resolution_context_identity`].
const FILE_RESOLUTION_CONTEXT_DOMAIN: &str = "dm.file-resolution-context.v1";

/// A run-local identity of everything in `context` that can change how a
/// reference, glob, schema root, or trigger resolves: source path, `cwd`,
/// request directory, repository, package and area roots, home, launch `@`
/// scope, environment, magic and vault roots, and the tree root with its
/// origin.
///
/// Two contexts with the same identity resolve every reference alike, so a
/// cache of context-dependent results (DMLS's effective schemas) may key on
/// it. The value is an xxHash and is not stable across Darkmatter versions;
/// never persist it.
pub fn file_resolution_context_identity(context: &biscuit_file::FileResolutionContext) -> u64 {
    let mut enc = GraphIdentityEncoder::new(FILE_RESOLUTION_CONTEXT_DOMAIN);
    encode_file_resolution_context(&mut enc, context);
    enc.finish()
}

/// Platform tags for [`GraphIdentityEncoder::path`]. Every path encode writes
/// exactly one of these before its length-prefixed payload, so a Unix byte
/// sequence and a Windows wide-unit sequence can never hash alike. The values
/// are stable wire bytes: change them only alongside a domain-marker bump.
#[cfg(unix)]
const PATH_ENCODING_UNIX_BYTES: u8 = 1;
#[cfg(windows)]
const PATH_ENCODING_WINDOWS_WIDE: u8 = 2;
#[cfg(not(any(unix, windows)))]
const PATH_ENCODING_LOSSY_FALLBACK: u8 = 3;

/// Complete fingerprint of the captured runtime context for the reference-graph
/// identity.
///
/// Unlike the compose-cache `context_hash` — which deliberately drops
/// volatile per-second fields (`now`, `timestamp`, ...) and system-state fields
/// (`memory_used`, `memory_avail`) so a stable document is not re-cached every
/// second — the graph identity must be complete and fail-closed: graph
/// construction interpolates `{{ ctx.* }}` into link/transclusion targets and
/// evaluates transclusion `when=` conditions against these same values, so two
/// contexts differing only in an otherwise-volatile value can yield different
/// references and must not share a graph identity.
///
/// Hashes every entry of the full normalized values map plus every environment
/// value; `canonical_json` sorts object keys recursively and env pairs
/// are sorted explicitly, so the fingerprint is deterministic. The context is
/// captured once and cloned into every `ComposeOptions::clone`, so it is also
/// clone-stable.
fn graph_context_fingerprint(ctx: &ComposeContext) -> u64 {
    use serde_json::Value;

    let values_canonical = crate::markdown::compose::cache::hashing::ordered_canonical(&Value::Object(ctx.values().clone()));
    let mut parts = vec![GRAPH_CONTEXT_DOMAIN.to_string(), values_canonical];
    if let Some(model) = ctx.model_identity() {
        parts.push(serde_json::json!({"model_identity": model}).to_string());
    }

    let mut env_pairs: Vec<_> = ctx.env().iter().collect();
    env_pairs.sort_by_key(|(k, _)| *k);
    for (k, v) in env_pairs {
        parts.push(format!("env.{k}={v}"));
    }

    xx_hash(&parts.join("\0"))
}

/// Unambiguous, length-prefixed canonical byte encoder for the reference-graph
/// options value fingerprint.
///
/// Every variable-length segment is written as an 8-byte little-endian length
/// prefix followed by its bytes, and every collection as an element count
/// followed by each element, so segment and element boundaries always survive.
/// The historical comma/NUL string join lost them, letting
/// `pre_approved_commands = {"a,b"}` and `{"a", "b"}` hash identically even
/// though the values are not equivalent. Enum discriminants are explicit stable
/// bytes here, never `Debug` output (which the spec prohibits as a canonical
/// encoding). The buffer is xxHashed via `biscuit-hash`.
/// Origin of the values a transcluded document receives from its parent.
///
/// A root compose leaves every field at its default: `--state` is authored,
/// and the document's frontmatter is its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct InheritedOrigin {
    /// Origin of [`ComposeOptions::external_state`]. A parent's composed
    /// values are data in its children.
    pub(crate) external_state: super::super::value_origin::OverrideOrigin,
    /// Origin of [`ComposeOptions::one_off_replace`].
    pub(crate) one_off_replace: super::super::value_origin::OverrideOrigin,
    /// Frontmatter leaves a directive `set` overlay wrote as data before this
    /// document was composed.
    pub(crate) frontmatter_data: super::super::value_origin::DataPaths,
}

impl InheritedOrigin {
    fn encode(&self, enc: &mut GraphIdentityEncoder) {
        use super::super::value_origin::{OverrideOrigin, ValuePathSegment};
        let tag = |origin: OverrideOrigin| match origin {
            OverrideOrigin::Authored => 0,
            OverrideOrigin::Data => 1,
        };
        enc.tag(tag(self.external_state));
        enc.tag(tag(self.one_off_replace));
        let paths = self.frontmatter_data.paths();
        enc.count(paths.len());
        for path in paths {
            enc.count(path.len());
            for segment in path {
                match segment {
                    ValuePathSegment::Key(key) => {
                        enc.tag(0);
                        enc.str(key);
                    }
                    ValuePathSegment::Index(index) => {
                        enc.tag(1);
                        enc.u64(*index as u64);
                    }
                }
            }
        }
    }
}

struct GraphIdentityEncoder {
    buf: Vec<u8>,
}

impl GraphIdentityEncoder {
    /// Starts a buffer seeded with the versioned domain marker.
    fn new(domain: &str) -> Self {
        let mut enc = Self { buf: Vec::new() };
        enc.segment(domain.as_bytes());
        enc
    }

    /// Writes a length-prefixed byte segment.
    fn segment(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(&(data.len() as u64).to_le_bytes());
        self.buf.extend_from_slice(data);
    }

    /// Writes a stable field label so two fields whose values encode to the
    /// same bytes stay distinct.
    fn field(&mut self, name: &str) {
        self.segment(name.as_bytes());
    }

    /// Writes a length-prefixed UTF-8 value.
    fn str(&mut self, value: &str) {
        self.segment(value.as_bytes());
    }

    /// Writes native path data exactly, with no UTF-8 presentation conversion.
    ///
    /// `Path::display()` must never reach an identity product: it is lossy. On
    /// Unix an `OsStr` may hold arbitrary non-UTF-8 bytes, and distinct invalid
    /// sequences all collapse to U+FFFD, so two paths that select different
    /// files would share a fingerprint — a false-match that lets prebuilt-graph
    /// validation accept a graph built from different resolution inputs, and
    /// lets the compose cache select an unrelated entry.
    ///
    /// The leading platform tag keeps the Unix byte encoding and the Windows
    /// wide-unit encoding in disjoint spaces, so the same fingerprint can never
    /// be produced by two different platform representations.
    fn path(&mut self, value: &Path) {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            self.tag(PATH_ENCODING_UNIX_BYTES);
            self.segment(value.as_os_str().as_bytes());
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            self.tag(PATH_ENCODING_WINDOWS_WIDE);
            // Fixed-width little-endian u16 units: exact and self-delimiting
            // inside the length-prefixed segment.
            let mut units = Vec::new();
            for unit in value.as_os_str().encode_wide() {
                units.extend_from_slice(&unit.to_le_bytes());
            }
            self.segment(&units);
        }
        #[cfg(not(any(unix, windows)))]
        {
            // No target in this workspace lacks both `OsStrExt`s; this arm only
            // keeps the encoder compiling on exotic targets. It is the one
            // lossy representation, so it carries its own tag and can never be
            // mistaken for an exact one.
            self.tag(PATH_ENCODING_LOSSY_FALLBACK);
            self.segment(value.as_os_str().to_string_lossy().as_bytes());
        }
    }

    /// Writes an explicit stable enum discriminant byte.
    fn tag(&mut self, discriminant: u8) {
        self.buf.push(discriminant);
    }

    fn bool(&mut self, value: bool) {
        self.buf.push(u8::from(value));
    }

    fn u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    fn u128(&mut self, value: u128) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// Writes a collection element count; each element follows via `str`.
    fn count(&mut self, n: usize) {
        self.u64(n as u64);
    }

    fn finish(self) -> u64 {
        xx_hash_bytes(&self.buf)
    }
}

/// Result of the single exhaustive `ComposeOptions` field classification.
///
/// The two fingerprints and the weak handles are the raw material of the two
/// derived products: `ReferenceGraphOptionsIdentity::capture` reads
/// `graph_value_fingerprint` plus the weak handles; `compose_cache_fingerprint`
/// reads `cache_value_fingerprint`.
struct ComposeOptionsClassification {
    /// Canonical, versioned value fingerprint over every value-representable
    /// field — the conservative reference-graph identity input. Built by
    /// [`GraphIdentityEncoder`] so element and field boundaries are
    /// unambiguous.
    graph_value_fingerprint: u64,
    /// Typed, length-delimited fingerprint over the output-affecting field
    /// subset — the compose-cache identity input. Built by the same
    /// [`GraphIdentityEncoder`] under the distinct [`CACHE_OPTIONS_DOMAIN`]
    /// marker, so it carries no `Debug`-based encoding and never equals a value
    /// of the historical string-join `options_hash` (the domain and value both
    /// differ).
    cache_value_fingerprint: u64,
    /// Weak instance handle for the shell approval handler (stateful; not
    /// value-representable).
    shell_approval_handler: Option<Weak<dyn ShellApprovalHandler>>,
    /// Weak instance handle for the shared preflight graph.
    preflight_graph: Option<Weak<PreflightGraphNode>>,
    /// Weak instance handle for the shared remote-fetch runtime.
    remote_fetch: Option<RemoteFetchWeakId>,
}

/// Process cache for the Darkmatter default baseline schema's canonical JSON.
static DEFAULT_BASELINE_CANONICAL_JSON: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Canonical JSON encoding of a baseline schema, for identity fingerprinting.
///
/// `is_darkmatter_default` selects a process-cached encoding derived from the
/// process-cached compiled baseline (`schemas::darkmatter_base_json_schema_ref`)
/// rather than re-running the conversion, which dominates this whole
/// classification (~534 µs, vs ~74 µs to canonicalize and ~2 µs for every other
/// option field combined). Compose already populates that cache for the default
/// baseline via `schema_validation`'s F9 fast path, so the marked arm adds no
/// conversion at all.
///
/// The marker is only ever set by `with_darkmatter_baseline_schema`, which
/// assigns the shipped baseline and its shared definitions
/// (`schemas::darkmatter_shared_baseline()`) in the same call;
/// `with_baseline_schema` clears it unconditionally. So the marker implies the
/// schema *is* the default, and the cached bytes are exactly what converting it
/// with `definitions` would produce — hence the same fingerprint.
///
/// ## Notes
///
/// A caller-supplied schema and table equal to the default take the uncached
/// arm and still fingerprint identically; the marker is a fast path, never a
/// semantic distinction. The definition-free `schemas::darkmatter_base_schema()`
/// lowers to different bytes, so it fingerprints as a different baseline.
fn baseline_canonical_json(
    schema: &simplified_schema::SchemaRoot,
    definitions: &simplified_schema::DefinitionTable,
    is_darkmatter_default: bool,
) -> std::borrow::Cow<'static, str> {
    use biscuit_hash::canonical_json;

    if is_darkmatter_default {
        return std::borrow::Cow::Borrowed(DEFAULT_BASELINE_CANONICAL_JSON.get_or_init(|| {
            canonical_json(crate::markdown::schemas::darkmatter_base_json_schema_ref())
        }));
    }

    let json = simplified_schema::to_json_schema_with_definitions(schema, definitions)
        .unwrap_or_else(|_| serde_json::json!({"baseline_schema_error": true}));
    std::borrow::Cow::Owned(canonical_json(&json))
}

/// Encodes every file-resolution input that can change candidate construction.
///
/// Besides the authoring anchors, this covers the three inputs that can change
/// the winning `@` candidate without touching any other field: `package_root`
/// (an intrinsic local-tier root), the captured launch `@` scope (which anchors
/// the whole `@` chain independently of the source anchors), and each
/// configured magic root's tier policy (a `User` override reorders the chain
/// even when the root path is unchanged).
/// Inherited values in their own order, then the context each path's source
/// resolves in. Who supplied a value and how it ranked change no composed
/// byte, so neither is encoded.
fn encode_inherited_frontmatter(
    enc: &mut GraphIdentityEncoder,
    inherited: Option<&super::super::value_origin::InheritedFrontmatter>,
) {
    use super::super::value_origin::ValuePathSegment;
    let Some(inherited) = inherited else {
        enc.tag(0);
        return;
    };
    enc.tag(1);
    enc.count(inherited.values.len());
    for (key, value) in inherited.values.iter() {
        enc.str(key);
        enc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(value));
    }
    let sources: Vec<_> = inherited.sources.iter().collect();
    enc.count(sources.len());
    for (path, source) in sources {
        enc.count(path.len());
        for segment in path {
            match segment {
                ValuePathSegment::Key(key) => {
                    enc.tag(0);
                    enc.str(key);
                }
                ValuePathSegment::Index(index) => {
                    enc.tag(1);
                    enc.count(*index);
                }
            }
        }
        encode_file_resolution_context(enc, source.context());
    }
}

/// Encodes each binding of `bindings` with its selected entry and the
/// context and reference that selected it, under `field`.
fn encode_file_values(
    enc: &mut GraphIdentityEncoder,
    field: &str,
    bindings: &crate::markdown::compose::FileValueBindings,
) {
    enc.field(field);
    enc.count(bindings.len());
    for (pointer, file) in bindings.pointers() {
        enc.str(&pointer);
        enc.str(&super::super::file_values::pointer_of(file.property()));
        enc.str(file.reference());
        encode_file_resolution_context(enc, file.context());
        enc.path(file.path());
        enc.tag(match file.target().provenance() {
            biscuit_file::RootProvenance::Repository => 0,
            biscuit_file::RootProvenance::Source => 1,
            biscuit_file::RootProvenance::PackageRoot => 2,
            biscuit_file::RootProvenance::PackageArea => 7,
            biscuit_file::RootProvenance::Home => 3,
            biscuit_file::RootProvenance::Magic => 4,
            biscuit_file::RootProvenance::Vault => 5,
            biscuit_file::RootProvenance::Absolute => 6,
            // Appended after the historical codes; never renumber them —
            // the codes are persisted with graph identities.
            biscuit_file::RootProvenance::LocalRoot => 8,
        });
        enc.tag(match file.mode() {
            crate::markdown::compose::FileValueMode::Eager => 0,
            crate::markdown::compose::FileValueMode::PlannedLazy => 1,
        });
    }
}

fn encode_file_resolution_context(
    enc: &mut GraphIdentityEncoder,
    context: &biscuit_file::FileResolutionContext,
) {
    for path in [
        context.source_path(),
        Some(context.cwd()),
        Some(context.request_cwd()),
        context.repository_root(),
        context.package_root(),
        context.package_area(),
        context.home_dir(),
    ] {
        match path {
            Some(path) => {
                enc.tag(1);
                enc.path(path);
            }
            None => enc.tag(0),
        }
    }
    enc.bool(context.is_trusted_external_authoring_cwd());

    let scope = context.launch_scope();
    enc.field("launch_scope");
    for path in [
        Some(scope.request_dir()),
        scope.repository_root(),
        scope.package_root(),
        scope.package_area(),
    ] {
        match path {
            Some(path) => {
                enc.tag(1);
                enc.path(path);
            }
            None => enc.tag(0),
        }
    }

    let mut env: Vec<(&str, &str)> = context
        .env()
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    env.sort_unstable();
    enc.count(env.len());
    for (key, value) in env {
        enc.str(key);
        enc.str(value);
    }

    // Tier-aware registrations: position alone no longer fixes where a root
    // sits in the chain, so the tier policy is part of the identity.
    enc.field("magic_path_registrations");
    let registrations = context.magic_path_registrations();
    enc.count(registrations.len());
    for registration in &registrations {
        enc.path(registration.path());
        enc.tag(match registration.position() {
            biscuit_file::PathPosition::Start => 0,
            biscuit_file::PathPosition::End => 1,
        });
        enc.tag(match registration.tier() {
            biscuit_file::MagicPathTier::Inferred => 0,
            biscuit_file::MagicPathTier::User => 1,
        });
    }

    enc.field("vault_roots");
    enc.count(context.vault_roots().len());
    for path in context.vault_roots() {
        enc.path(path);
    }

    // The tree root bounds relative references, so two snapshots that differ
    // only in it resolve differently.
    enc.field("base_dir");
    enc.path(context.base_dir());
    match context.base_dir_origin() {
        biscuit_file::BaseDirOrigin::Repository => enc.tag(0),
        biscuit_file::BaseDirOrigin::Explicit => enc.tag(1),
        biscuit_file::BaseDirOrigin::Vault => enc.tag(2),
        biscuit_file::BaseDirOrigin::Home => enc.tag(3),
        biscuit_file::BaseDirOrigin::Environment { name } => {
            enc.tag(4);
            enc.str(name);
        }
        biscuit_file::BaseDirOrigin::Fallback => enc.tag(5),
    }
    enc.bool(context.external_relative_allowed());
}

/// An own-repository source context decides what the source's references
/// resolve to, so the whole context is identity.
fn encode_source_derivation(enc: &mut GraphIdentityEncoder, derivation: &SourceDerivation) {
    match derivation {
        SourceDerivation::Ordinary => enc.tag(0),
        SourceDerivation::TrustedExternal => enc.tag(1),
        SourceDerivation::OwnRepository(context) => {
            enc.tag(2);
            encode_file_resolution_context(enc, context);
        }
    }
}

fn encode_source_opening(enc: &mut GraphIdentityEncoder, opening: &Option<SourceOpening>) {
    match opening {
        Some(opening) => {
            enc.tag(1);
            enc.str(opening.reference.raw());
            enc.path(&opening.resolved);
        }
        None => enc.tag(0),
    }
}

/// Encodes the configured `network` decision; an invalid configuration
/// keeps its message, since a refused read reports it.
/// The registered hosts decide which host schemas judge a document: each
/// loaded profile's host, manifest, and content revision, in entry order.
fn encode_registered_hosts(enc: &mut GraphIdentityEncoder, hosts: Option<&crate::config::registration::RegisteredHosts>) {
    match hosts {
        Some(hosts) => {
            enc.tag(1);
            enc.count(hosts.loaded().profiles.len());
            for profile in &hosts.loaded().profiles {
                enc.str(profile.host());
                enc.path(&profile.manifest().path);
                enc.str(profile.revision());
            }
        }
        None => enc.tag(0),
    }
}

fn encode_network_permission(enc: &mut GraphIdentityEncoder, network: &crate::config::network::NetworkPermission) {
    use crate::config::network::NetworkPermission;
    match network {
        NetworkPermission::Deny => enc.tag(0),
        NetworkPermission::Allow => enc.tag(1),
        NetworkPermission::Ask => enc.tag(3),
        NetworkPermission::Invalid(error) => {
            enc.tag(2);
            enc.str(&error.to_string());
        }
    }
}

/// The `shell-commands` rules of every layer `snapshot` captured that has
/// any, in layer order with allows before exclusions; an invalid block keeps
/// its message, since every command then fails with it. No snapshot, and a
/// snapshot with no rules, are the same empty policy.
fn shell_permissions_identity(snapshot: Option<&crate::config::load::ConfigSnapshot>) -> String {
    use std::fmt::Write as _;
    let Some(snapshot) = snapshot else {
        return String::new();
    };
    let policy = match snapshot.policy() {
        Ok(policy) => policy,
        Err(error) => return format!("invalid\u{0}{error}"),
    };
    let mut identity = String::new();
    for layer in policy.layers() {
        if layer.shell_allows().entries.is_empty() && layer.shell_exclusions().entries.is_empty() {
            continue;
        }
        let _ = write!(identity, "{:?}\u{0}", layer.revision());
        for (tag, rules) in [("+", layer.shell_allows()), ("!", layer.shell_exclusions())] {
            for rule in &rules.entries {
                let text = crate::config::permissions::shell_rule_text(rule);
                let _ = write!(identity, "{tag}{}:{text}\u{0}", text.len());
            }
        }
    }
    identity
}

impl ComposeOptions {
    /// Binds each file the including directive's setter copied
    /// ([`Self::directive_file_values`]) where that setter won the key, and
    /// each file the including document passed down
    /// ([`Self::inherited_file_values`]) where `markdown` holds the very value
    /// it was bound to: the leaf's recorded source is the inherited tier, or
    /// it is the invocation tier and a caller supplied the including
    /// document's value (a request's `--set` and setters reach every child
    /// alike, so both hold the same input there). A value the document wrote
    /// itself, or that a setter or the including directive's `set` replaced,
    /// keeps its own binding or none, even when its text is equal.
    ///
    /// Runs after the document's own file projection. An inherited leaf's
    /// file was selected where the including document's value was resolved,
    /// not beside this document, so it replaces any binding the projection
    /// made for that leaf; an invocation input is bound the same way here as
    /// there, so a binding the projection made stays.
    pub(crate) fn adopt_inherited_file_values(&mut self, markdown: &crate::markdown::Markdown) {
        use crate::markdown::compose::value_origin::{SourceTier, SupplySite};
        if self.inherited_file_values.is_empty() && self.directive_file_values.is_empty() {
            return;
        }
        let Some(sources) = markdown.value_sources() else {
            return;
        };
        // A value the including directive's setter copied, where that setter
        // won the key, keeps the file the copied value selected.
        for (path, file) in self.directive_file_values.iter() {
            if sources.source_at(path).is_some_and(|source| {
                source.tier() == SourceTier::Input && source.supplier().site() == SupplySite::DirectiveSet
            }) {
                self.file_values.insert(path.to_vec(), file.clone());
            }
        }
        for (path, file) in self.inherited_file_values.iter() {
            let Some(source) = sources.source_at(path) else {
                continue;
            };
            match source.tier() {
                SourceTier::Inherited => self.file_values.insert(path.to_vec(), file.clone()),
                SourceTier::Invocation
                    if file.supplier().is_some() && self.file_values.get(path).is_none() =>
                {
                    self.file_values.insert(path.to_vec(), file.clone());
                }
                _ => {}
            }
        }
    }
}

impl ComposeOptions {
    /// Binds each file a caller record carries ([`CallerInputRecord::with_file_values`])
    /// that the document's schema did not select there, where `markdown` still
    /// holds the record's value: a file passed to a document that treats it as
    /// plain data keeps the entry its supplier selected, so a file operand of it
    /// reads that entry. A leaf the schema selected keeps the projection's
    /// binding, which already started from the record's.
    pub(crate) fn adopt_caller_file_values(&mut self, markdown: &crate::markdown::Markdown) {
        fn value_at<'v>(value: &'v serde_json::Value, path: &[crate::markdown::compose::ValuePathSegment]) -> Option<&'v serde_json::Value> {
            path.iter().try_fold(value, |value, segment| match (value, segment) {
                (serde_json::Value::Object(map), crate::markdown::compose::ValuePathSegment::Key(key)) => map.get(key),
                (serde_json::Value::Array(items), crate::markdown::compose::ValuePathSegment::Index(index)) => items.get(*index),
                _ => None,
            })
        }
        let frontmatter = markdown.frontmatter().as_map();
        let mut adopted = Vec::new();
        for (key, record) in &self.caller_input_records {
            if self.exclude_keys.contains(key) {
                continue;
            }
            let Some(value) = frontmatter.get(key) else {
                continue;
            };
            for (path, file) in record.file_values().iter() {
                let full: Vec<_> = std::iter::once(crate::markdown::compose::ValuePathSegment::Key(key.clone()))
                    .chain(path.iter().cloned())
                    .collect();
                let held = value_at(value, path);
                if self.file_values.get(&full).is_none()
                    && held.is_some_and(serde_json::Value::is_string)
                    && held == value_at(record.raw(), path)
                {
                    adopted.push((full, file.clone()));
                }
            }
        }
        for (path, file) in adopted {
            self.file_values.insert(path, file);
        }
    }

    /// Exhaustively classifies every field into the two identity products.
    ///
    /// The no-`..` destructure is the compile-time maintenance guard: adding a
    /// field to `ComposeOptions` fails to compile here until its graph- and
    /// cache-identity treatment is chosen. The request's `file_resolution_context`
    /// is encoded beside the fields, since a request holds it outside the
    /// options.
    fn classify_options(
        &self,
        file_resolution_context: &biscuit_file::FileResolutionContext,
    ) -> ComposeOptionsClassification {
        let ComposeOptions {
            enabled_operations,
            fail_fast,
            allow_ctx_override,
            allow_invalid_frontmatter_assignment,
            allow_reassigned_frontmatter_property,
            source,
            external_state,
            set_overrides,
            data_overrides,
            value_suppliers: _,
            value_tiers: _,
            inherited_frontmatter,
            // Derived per document from `inherited_frontmatter`.
            inherited_leaves: _,
            inherited_origin,
            setters,
            setter_bindings: _,
            caller_input_records,
            data_defaults,
            // Derived per document from `data_defaults`.
            data_default_winners: _,
            file_values,
            inherited_file_values,
            directive_file_values,
            max_transclusion_depth,
            allow_remote_transclusion,
            allow_local_markdown,
            allow_local_code,
            code_fallback_language,
            ignore_invalid_references,
            allow_missing_transclusions,
            passive,
            allow_untyped_map_variables,
            allow_untyped_filter_variables,
            iteration_limits,
            // Runtime counters are execution state; their limits are identity above.
            iteration_budget: _,
            resolve_repo_root,
            source_derivation,
            source_opening,
            shell_timeout,
            shell_timeout_behavior,
            shell_working_directory,
            shell_child_environment,
            shell_approval_handler,
            pre_approved_commands,
            shell_strip_ansi,
            list_spacing,
            incidental_newline_mode,
            fixed_width,
            output_width,
            indentation,
            cache_access_mode,
            cache_root,
            cache_namespace,
            perf_enabled,
            blocking_policy,
            context,
            context_authority,
            replace_parent_wins,
            one_off_replace,
            interpolate_code_blocks,
            prose_interpolation,
            baseline_schema,
            baseline_definitions,
            baseline_is_darkmatter_default,
            trigger_schemas,
            remote_read_config,
            defer_shell_pending_schema_problems,
            pending_shell_inputs,
            defer_schema_verdict,
            caller_owns_post_shell_verdict,
            defer_missing_runtime_context,
            defer_expression_failures,
            defer_inclusion_parse_failures,
            call_check_operations,
            body_inclusion_mode,
            // A warning sink: it changes the report, never a composed result.
            preflight_failure_warnings: _,
            suppress_shell_probes,
            nested_compose,
            icmp,
            // A warning sink: it changes the report, never a composed result.
            glob_warnings: _,
            // A lookup memo: it changes how often the shell starts, never a
            // composed result.
            alias_resolutions: _,
            current,
            schema_phase,
            prompt_launch_validation,
            exclude_keys,
            host_globals,
            deferred_shell_roots,
            validate_deferred_shell_values,
            document_shell_values,
            name_coercion_keys,
            portable_env,
            absolute_fallback_warning,
            preflight_graph,
            remote_fetch,
            // A memo and read-set sink: it changes how often a file is read
            // and what the report lists, never a composed result.
            data_runtime: _,
            // Grants and pinned snapshots: they decide whether a template
            // resolves, and the resolved schema is judged by its content.
            slot_session: _,
            list_isolated_keys: _,
            // Passive typing facts: they change which advisory warnings the
            // call check finds, never a composed result.
            list_facts: _,
            // A lookup memo: it changes how often a checkout is discovered,
            // never which one a source belongs to.
            source_repositories: _,
            // Its `network` decision and its `shell-commands` rules shape a
            // composed result (encoded as `network_permission` and
            // `shell_permissions` below): one decides which URLs a run
            // reads, the other whether a command runs or needs approval.
            // Permission enforcement must add each further policy it reads.
            config_snapshot,
            registered_hosts,
            list_hosts,
            selected_host,
            file_ref_fallback_dir,
        } = self;

        use serde_json::Value;

        // The configured `network` decision decides which URLs a run reads.
        let network_permission =
            crate::config::network::NetworkPermission::from_snapshot(config_snapshot.as_deref());
        let shell_permissions = shell_permissions_identity(config_snapshot.as_deref());

        // Both identity domains below encode the baseline schema, and the
        // conversion-plus-canonicalization dominates this whole function
        // (~600 µs vs ~2 µs for every other field combined). Compute it once
        // here and lend it to both encoders rather than paying it per domain.
        let baseline_canonical: Option<std::borrow::Cow<'static, str>> = baseline_schema
            .as_ref()
            .map(|schema| baseline_canonical_json(schema, baseline_definitions, *baseline_is_darkmatter_default));

        // ── Graph identity: conservative, covers every value-representable
        //    field (stateful fields are handled by weak instance handles).
        //
        //    Encoded as a length-prefixed, tagged byte buffer so element and
        //    field boundaries are unambiguous and every enum contributes an
        //    explicit stable discriminant rather than `Debug` output.
        let mut enc = GraphIdentityEncoder::new(OPTIONS_IDENTITY_DOMAIN);

        // Bounded operation set: encode the canonical-order index of each
        // enabled operation (never the `Debug` name).
        enc.field("enabled_operations");
        let enabled_indices: Vec<usize> = enabled_operations.iter().map(|op| op.index()).collect();
        enc.count(enabled_indices.len());
        for index in enabled_indices {
            enc.u64(index as u64);
        }

        enc.field("fail_fast");
        enc.bool(*fail_fast);
        enc.field("allow_ctx_override");
        enc.bool(*allow_ctx_override);
        enc.field("allow_invalid_frontmatter_assignment");
        enc.bool(*allow_invalid_frontmatter_assignment);
        enc.field("allow_reassigned_frontmatter_property");
        enc.bool(*allow_reassigned_frontmatter_property);

        enc.field("source");
        match source {
            ComposeSource::Unknown => enc.tag(0),
            ComposeSource::File(p) => {
                enc.tag(1);
                enc.path(p);
            }
            ComposeSource::Url(u) => {
                enc.tag(2);
                enc.str(u.as_str());
            }
        }

        enc.field("external_state");
        match external_state {
            Some(v) => {
                enc.tag(1);
                enc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(v));
            }
            None => enc.tag(0),
        }
        enc.field("set_overrides");
        match set_overrides {
            Some(v) => {
                enc.tag(1);
                enc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(v));
            }
            None => enc.tag(0),
        }
        enc.field("data_overrides");
        match data_overrides {
            Some(v) => {
                enc.tag(1);
                enc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(v));
            }
            None => enc.tag(0),
        }
        enc.field("inherited_frontmatter");
        encode_inherited_frontmatter(&mut enc, inherited_frontmatter.as_ref());
        enc.field("inherited_origin");
        inherited_origin.encode(&mut enc);
        enc.field("setters");
        enc.count(setters.arguments().len());
        for argument in setters.arguments() {
            enc.str(argument);
        }
        enc.field("caller_input_records");
        enc.count(caller_input_records.len());
        for (property, record) in caller_input_records {
            enc.str(property);
            enc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(record.raw()));
            encode_file_resolution_context(&mut enc, record.origin());
            // Encoded only when present, so an unbound record keeps the
            // identity it had before records carried files.
            if !record.file_values().is_empty() {
                encode_file_values(&mut enc, "record_file_values", record.file_values());
            }
        }
        enc.field("data_defaults");
        enc.count(data_defaults.len());
        for (property, record) in data_defaults {
            enc.str(property);
            enc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(record.raw()));
            encode_file_resolution_context(&mut enc, record.origin());
        }
        encode_file_values(&mut enc, "file_values", file_values);
        // Two children whose inherited state has the same text can read
        // different files, so the inherited bindings partition their reuse.
        // Encoded only when present, so a request without them keeps the
        // identity it had before they existed.
        if !inherited_file_values.is_empty() {
            encode_file_values(&mut enc, "inherited_file_values", inherited_file_values);
        }
        if !directive_file_values.is_empty() {
            encode_file_values(&mut enc, "directive_file_values", directive_file_values);
        }

        enc.field("max_transclusion_depth");
        enc.u64(*max_transclusion_depth as u64);
        enc.field("allow_remote_transclusion");
        enc.bool(*allow_remote_transclusion);
        enc.field("allow_local_markdown");
        enc.bool(*allow_local_markdown);
        enc.field("allow_local_code");
        enc.bool(*allow_local_code);
        enc.field("code_fallback_language");
        enc.str(code_fallback_language);

        enc.field("ignore_invalid_references");
        match ignore_invalid_references {
            None => enc.tag(0),
            Some(false) => enc.tag(1),
            Some(true) => enc.tag(2),
        }

        enc.field("allow_missing_transclusions");
        enc.bool(*allow_missing_transclusions);
        enc.field("dry_run");
        enc.bool(passive.is_some());
        enc.field("allow_untyped_map_variables");
        enc.bool(*allow_untyped_map_variables);
        enc.field("allow_untyped_filter_variables");
        enc.bool(*allow_untyped_filter_variables);
        enc.field("max_iteration_visits");
        enc.u64(iteration_limits.max_visits().get());
        enc.field("max_expansion_bytes");
        enc.u64(iteration_limits.max_expansion_bytes().get());

        enc.field("resolve_repo_root");
        enc.bool(*resolve_repo_root);

        enc.field("file_resolution_context");
        encode_file_resolution_context(&mut enc, file_resolution_context);
        enc.field("source_derivation");
        encode_source_derivation(&mut enc, source_derivation);
        enc.field("source_opening");
        encode_source_opening(&mut enc, source_opening);

        enc.field("shell_timeout_ns");
        enc.u128(shell_timeout.as_nanos());
        enc.field("shell_timeout_behavior");
        enc.tag(match shell_timeout_behavior {
            ShellTimeoutBehavior::Error => 0,
            ShellTimeoutBehavior::EmptyString => 1,
        });
        enc.field("shell_permissions");
        enc.str(&shell_permissions);
        enc.field("shell_working_directory");
        match shell_working_directory {
            Some(p) => {
                enc.tag(1);
                enc.path(p);
            }
            None => enc.tag(0),
        }
        enc.field("shell_child_environment");
        match shell_child_environment {
            Some(environment) => {
                enc.tag(1);
                // Raw OS strings, through the exact native encoding paths use.
                let mut entries: Vec<_> = environment.iter().collect();
                entries.sort_unstable();
                enc.count(entries.len());
                for (name, value) in entries {
                    enc.path(Path::new(name));
                    enc.path(Path::new(value));
                }
            }
            None => enc.tag(0),
        }

        // Unordered set: sort for canonical order.
        enc.field("pre_approved_commands");
        match pre_approved_commands {
            Some(set) => {
                enc.tag(1);
                let mut entries: Vec<&str> = set.exact().map(String::as_str).collect();
                entries.sort_unstable();
                enc.count(entries.len());
                for entry in entries {
                    enc.str(entry);
                }
                // Encoded only when present, so a resolved-byte-only set keeps
                // its historical fingerprint.
                let mut shapes: Vec<String> = set.templates().map(|shape| shape.canonical_text()).collect();
                if !shapes.is_empty() {
                    shapes.sort_unstable();
                    enc.field("pre_approved_templates");
                    enc.count(shapes.len());
                    for shape in &shapes {
                        enc.str(shape);
                    }
                }
            }
            None => enc.tag(0),
        }

        enc.field("shell_strip_ansi");
        enc.bool(*shell_strip_ansi);

        enc.field("list_spacing");
        enc.tag(match list_spacing {
            crate::markdown::cleanup::rules::ListItemPadding::Preserve => 0,
            crate::markdown::cleanup::rules::ListItemPadding::None => 1,
            crate::markdown::cleanup::rules::ListItemPadding::One => 2,
        });
        enc.field("incidental_newline_mode");
        enc.tag(match incidental_newline_mode {
            crate::markdown::cleanup::IncidentalNewlineMode::Strip => 0,
            crate::markdown::cleanup::IncidentalNewlineMode::Preserve => 1,
        });
        enc.field("fixed_width");
        match fixed_width {
            Some(width) => {
                enc.tag(1);
                enc.u64(*width as u64);
            }
            None => enc.tag(0),
        }
        enc.field("output_width");
        match output_width {
            None => enc.tag(0),
            Some(renderable::output::Width::Columns(columns)) => {
                enc.tag(1);
                enc.u64(u64::from(*columns));
            }
            Some(renderable::output::Width::Unlimited) => enc.tag(2),
            Some(renderable::output::Width::Source) => enc.tag(3),
        }
        enc.field("indent_size");
        enc.u64(indentation.spaces().unwrap_or(0) as u64);

        enc.field("cache_access_mode");
        enc.tag(match cache_access_mode {
            CacheAccessMode::Off => 0,
            CacheAccessMode::ReadOnly => 1,
            CacheAccessMode::ReadWrite => 2,
            CacheAccessMode::Refresh => 3,
        });
        enc.field("cache_root");
        match cache_root {
            Some(p) => {
                enc.tag(1);
                enc.path(p);
            }
            None => enc.tag(0),
        }
        enc.field("cache_namespace");
        match cache_namespace {
            Some(n) => {
                enc.tag(1);
                enc.str(n);
            }
            None => enc.tag(0),
        }

        enc.field("perf_enabled");
        enc.bool(*perf_enabled);
        enc.field("blocking_policy");
        enc.str(&blocking_policy.identity());

        // Runtime context: complete encoding of every captured value and env
        // entry — including the volatile per-second and system-state fields the
        // compose-cache `context_hash` drops. Graph construction interpolates
        // `{{ ctx.* }}` into link/transclusion targets and evaluates `when=`
        // conditions against these values, so the graph identity must be
        // complete and fail closed rather than reuse the cache product.
        enc.field("context");
        enc.u64(graph_context_fingerprint(context));

        // Who may grow `context` above. Encoded because graph identity is
        // conservative and fails closed: an extendable context can gain groups
        // once composed, so two option sets whose contexts compare equal today
        // can still diverge.
        enc.field("context_authority");
        enc.tag(context_authority.fingerprint_tag());

        enc.field("replace_parent_wins");
        enc.bool(*replace_parent_wins);
        enc.field("one_off_replace");
        match one_off_replace {
            Some(m) => {
                enc.tag(1);
                enc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(&Value::Object(m.clone())));
            }
            None => enc.tag(0),
        }
        enc.field("interpolate_code_blocks");
        enc.bool(*interpolate_code_blocks);
        enc.field("prose_interpolation");
        enc.tag(prose_interpolation_tag(*prose_interpolation));

        enc.field("baseline_schema");
        match &baseline_canonical {
            Some(canonical) => {
                enc.tag(1);
                enc.str(canonical);
            }
            None => enc.tag(0),
        }
        enc.field("baseline_is_darkmatter_default");
        enc.bool(*baseline_is_darkmatter_default);
        enc.field("trigger_schemas");
        enc.bool(*trigger_schemas);

        // Remote read config: allowed_hosts is an unordered allowlist → sort.
        enc.field("remote_read_config.allowed_hosts");
        {
            let mut hosts: Vec<&str> = remote_read_config
                .allowed_hosts
                .iter()
                .map(String::as_str)
                .collect();
            hosts.sort_unstable();
            enc.count(hosts.len());
            for host in hosts {
                enc.str(host);
            }
        }
        enc.field("remote_read_config.remote_concurrency");
        enc.u64(remote_read_config.remote_concurrency as u64);
        enc.field("remote_read_config.remote_ttl");
        match remote_read_config.remote_ttl {
            Some(ttl) => {
                enc.tag(1);
                enc.u128(ttl.as_nanos());
            }
            None => enc.tag(0),
        }
        enc.field("remote_read_config.refresh");
        enc.bool(remote_read_config.refresh);
        enc.field("remote_read_config.freshness_mode");
        enc.tag(match remote_read_config.freshness_mode {
            RemoteFreshnessMode::Optimistic => 0,
            RemoteFreshnessMode::Strict => 1,
            RemoteFreshnessMode::Fallback => 2,
        });
        enc.field("network_permission");
        encode_network_permission(&mut enc, &network_permission);
        enc.field("registered_hosts");
        encode_registered_hosts(&mut enc, registered_hosts.as_deref());
        // Encoded only when present, so an option set without them keeps
        // its historical fingerprint.
        if let Some(hosts) = list_hosts {
            enc.field("list_hosts");
            enc.str(hosts.identity());
        }
        // Encoded only when present, so an option set without one keeps its
        // historical fingerprint.
        if let Some(profile) = selected_host {
            enc.field("selected_host");
            enc.str(profile.host());
            enc.str(profile.revision());
        }

        enc.field("defer_shell_pending_schema_problems");
        enc.bool(*defer_shell_pending_schema_problems);
        if let Some(pending) = pending_shell_inputs {
            let mut keys: Vec<_> = pending.iter().collect();
            keys.sort_unstable();
            enc.field("pending_shell_inputs");
            enc.count(keys.len());
            for key in keys {
                enc.str(key);
            }
        }
        enc.field("defer_schema_verdict");
        enc.bool(*defer_schema_verdict);
        enc.field("caller_owns_post_shell_verdict");
        enc.bool(*caller_owns_post_shell_verdict);
        enc.field("defer_missing_runtime_context");
        enc.bool(*defer_missing_runtime_context);
        enc.field("defer_expression_failures");
        enc.bool(*defer_expression_failures);
        enc.field("defer_inclusion_parse_failures");
        enc.bool(*defer_inclusion_parse_failures);
        enc.field("call_check_operations");
        match call_check_operations {
            Some(operations) => {
                enc.tag(1);
                let indices: Vec<usize> = operations.iter().map(|op| op.index()).collect();
                enc.count(indices.len());
                for index in indices {
                    enc.u64(index as u64);
                }
            }
            None => enc.tag(0),
        }
        enc.field("body_inclusion_mode");
        let (tag, operations) = match body_inclusion_mode {
            BodyInclusionMode::Compose => (0, None),
            BodyInclusionMode::References { operations } => (1, Some(operations)),
            BodyInclusionMode::Discovery { operations } => (2, Some(operations)),
        };
        enc.tag(tag);
        if let Some(operations) = operations {
            let indices: Vec<usize> = operations.iter().map(|op| op.index()).collect();
            enc.count(indices.len());
            for index in indices {
                enc.u64(index as u64);
            }
        }
        enc.field("suppress_shell_probes");
        enc.bool(*suppress_shell_probes);
        // An installed `Active` handle is per-document pipeline state, never
        // caller configuration; only the discovery mode changes what
        // evaluation produces.
        enc.field("nested_compose_discovery");
        enc.bool(nested_compose.is_discovery());
        // The grants are already encoded through `remote_read_config`; what is
        // left is whether this surface sends at all and through whose
        // transport.
        enc.field("icmp_discovery");
        enc.bool(icmp.is_discovery());
        enc.field("icmp_injected_transport");
        enc.bool(icmp.has_injected_transport());
        // The lazy root is evaluated per expression and never cached, so only
        // whether a refresh capability exists can change a composed result.
        enc.field("current_provider");
        enc.bool(current.has_provider());
        // Encoded only when present, so an option set without one keeps its
        // historical fingerprint. The members it adds change what a
        // `current.*` read admits.
        if let Some(extension) = current.catalog().and_then(|catalog| catalog.current_extension()) {
            enc.field("current_extension");
            for member in extension.shape().into_iter().flat_map(|shape| shape.properties.keys()) {
                enc.str(member);
            }
        }
        enc.field("schema_phase");
        enc.tag(schema_phase_tag(*schema_phase));
        // Encoded only when set, so an option set without it keeps its
        // historical fingerprint.
        if *prompt_launch_validation {
            enc.field("prompt_launch_validation");
            enc.bool(true);
        }

        // Unordered set: sort for canonical order.
        enc.field("exclude_keys");
        {
            let mut keys: Vec<&str> = exclude_keys.iter().map(String::as_str).collect();
            keys.sort_unstable();
            enc.count(keys.len());
            for key in keys {
                enc.str(key);
            }
        }
        // Encoded only when present, so an option set without globals keeps
        // its historical fingerprint.
        if let Some(globals) = host_globals {
            enc.field("host_globals");
            enc.str(&globals.identity());
        }
        if !deferred_shell_roots.is_empty() {
            enc.field("deferred_shell_roots");
            let roots: Vec<&str> = deferred_shell_roots.iter().collect();
            enc.count(roots.len());
            for root in roots {
                enc.str(root);
            }
        }
        if deferred_shell_roots.placeholders_template_required() {
            enc.field("placeholders_template_required");
        }
        if let Some(values) = document_shell_values {
            enc.field("document_shell_values");
            enc.str(&values.identity());
        }
        if *validate_deferred_shell_values {
            enc.field("validate_deferred_shell_values");
        }
        // Ordered vector: preserve the caller's coercion precedence.
        enc.field("name_coercion_keys");
        enc.count(name_coercion_keys.len());
        for key in name_coercion_keys {
            enc.str(key);
        }
        // Ordered set: iteration is already canonical.
        enc.field("portable_env");
        enc.count(portable_env.len());
        for name in portable_env {
            enc.str(name);
        }
        enc.field("absolute_fallback_warning");
        enc.bool(*absolute_fallback_warning);

        enc.field("file_ref_fallback_dir");
        match file_ref_fallback_dir {
            Some(dir) => {
                enc.tag(1);
                enc.path(dir);
            }
            None => enc.tag(0),
        }

        let graph_value_fingerprint = enc.finish();

        // ── Compose-cache fingerprint: output-affecting subset only, encoded by
        //    the same typed, length-delimited [`GraphIdentityEncoder`] under the
        //    distinct [`CACHE_OPTIONS_DOMAIN`]. This drops the historical
        //    `Debug`/string-join encoding entirely (no `{:?}`, no `,`/NUL joins)
        //    so element and field boundaries are unambiguous, and the domain
        //    marker keeps its values disjoint from the old encoding's.
        //    Same field subset as the historical hash → cache-reuse semantics
        //    are preserved (equal options still share a key); only the encoding
        //    and value changed.
        let mut cenc = GraphIdentityEncoder::new(CACHE_OPTIONS_DOMAIN);
        if let Some(model) = context.model_identity() {
            cenc.field("model_identity");
            cenc.str(model);
        }

        cenc.field("enabled_operations");
        let cache_op_indices: Vec<usize> = enabled_operations.iter().map(|op| op.index()).collect();
        cenc.count(cache_op_indices.len());
        for index in cache_op_indices {
            cenc.u64(index as u64);
        }

        cenc.field("fail_fast");
        cenc.bool(*fail_fast);
        cenc.field("max_transclusion_depth");
        cenc.u64(*max_transclusion_depth as u64);
        cenc.field("allow_remote_transclusion");
        cenc.bool(*allow_remote_transclusion);
        cenc.field("network_permission");
        encode_network_permission(&mut cenc, &network_permission);
        cenc.field("registered_hosts");
        encode_registered_hosts(&mut cenc, registered_hosts.as_deref());
        if let Some(hosts) = list_hosts {
            cenc.field("list_hosts");
            cenc.str(hosts.identity());
        }
        if let Some(profile) = selected_host {
            cenc.field("selected_host");
            cenc.str(profile.host());
            cenc.str(profile.revision());
        }
        cenc.field("shell_permissions");
        cenc.str(&shell_permissions);
        cenc.field("allow_local_markdown");
        cenc.bool(*allow_local_markdown);
        cenc.field("allow_local_code");
        cenc.bool(*allow_local_code);
        cenc.field("code_fallback_language");
        cenc.str(code_fallback_language);

        cenc.field("ignore_invalid_references");
        match ignore_invalid_references {
            None => cenc.tag(0),
            Some(false) => cenc.tag(1),
            Some(true) => cenc.tag(2),
        }

        cenc.field("allow_missing_transclusions");
        cenc.bool(*allow_missing_transclusions);
        cenc.field("dry_run");
        cenc.bool(passive.is_some());
        cenc.field("allow_untyped_map_variables");
        cenc.bool(*allow_untyped_map_variables);
        cenc.field("allow_untyped_filter_variables");
        cenc.bool(*allow_untyped_filter_variables);
        cenc.field("max_iteration_visits");
        cenc.u64(iteration_limits.max_visits().get());
        cenc.field("max_expansion_bytes");
        cenc.u64(iteration_limits.max_expansion_bytes().get());
        // A cached result composed under a weaker policy must not stand in
        // for one whose warnings would block.
        cenc.field("blocking_policy");
        cenc.str(&blocking_policy.identity());

        cenc.field("resolve_repo_root");
        cenc.bool(*resolve_repo_root);

        cenc.field("file_resolution_context");
        encode_file_resolution_context(&mut cenc, file_resolution_context);
        cenc.field("source_derivation");
        encode_source_derivation(&mut cenc, source_derivation);
        // The opening anchor can change the source's tree root, and with it
        // what the source's relative references resolve to.
        cenc.field("source_opening");
        encode_source_opening(&mut cenc, source_opening);

        cenc.field("list_spacing");
        cenc.tag(match list_spacing {
            crate::markdown::cleanup::rules::ListItemPadding::Preserve => 0,
            crate::markdown::cleanup::rules::ListItemPadding::None => 1,
            crate::markdown::cleanup::rules::ListItemPadding::One => 2,
        });
        cenc.field("indent_size");
        cenc.u64(indentation.spaces().unwrap_or(0) as u64);
        cenc.field("replace_parent_wins");
        cenc.bool(*replace_parent_wins);
        // A child composed with its prose suppressed must never stand in for
        // the same file composed normally.
        cenc.field("prose_interpolation");
        cenc.tag(prose_interpolation_tag(*prose_interpolation));

        cenc.field("one_off_replace");
        match one_off_replace {
            Some(m) => {
                cenc.tag(1);
                cenc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(&Value::Object(m.clone())));
            }
            None => cenc.tag(0),
        }
        cenc.field("external_state");
        match external_state {
            Some(v) => {
                cenc.tag(1);
                cenc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(v));
            }
            None => cenc.tag(0),
        }
        cenc.field("set_overrides");
        match set_overrides {
            Some(v) => {
                cenc.tag(1);
                cenc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(v));
            }
            None => cenc.tag(0),
        }
        cenc.field("data_overrides");
        match data_overrides {
            Some(v) => {
                cenc.tag(1);
                cenc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(v));
            }
            None => cenc.tag(0),
        }
        cenc.field("inherited_frontmatter");
        encode_inherited_frontmatter(&mut cenc, inherited_frontmatter.as_ref());
        cenc.field("inherited_origin");
        inherited_origin.encode(&mut cenc);
        cenc.field("setters");
        cenc.count(setters.arguments().len());
        for argument in setters.arguments() {
            cenc.str(argument);
        }
        cenc.field("caller_input_records");
        cenc.count(caller_input_records.len());
        for (property, record) in caller_input_records {
            cenc.str(property);
            cenc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(record.raw()));
            encode_file_resolution_context(&mut cenc, record.origin());
            if !record.file_values().is_empty() {
                encode_file_values(&mut cenc, "record_file_values", record.file_values());
            }
        }
        cenc.field("data_defaults");
        cenc.count(data_defaults.len());
        for (property, record) in data_defaults {
            cenc.str(property);
            cenc.str(&crate::markdown::compose::cache::hashing::ordered_canonical(record.raw()));
            encode_file_resolution_context(&mut cenc, record.origin());
        }
        // Two inclusions whose setters, or whose including documents' state,
        // hold the same text can hand their children different files. Encoded
        // only when present, so a request without them keeps the identity it
        // had before they existed.
        if !inherited_file_values.is_empty() {
            encode_file_values(&mut cenc, "inherited_file_values", inherited_file_values);
        }
        if !directive_file_values.is_empty() {
            encode_file_values(&mut cenc, "directive_file_values", directive_file_values);
        }
        cenc.field("baseline_schema");
        match &baseline_canonical {
            Some(canonical) => {
                cenc.tag(1);
                cenc.str(canonical);
            }
            None => cenc.tag(0),
        }
        cenc.field("trigger_schemas");
        cenc.bool(*trigger_schemas);
        cenc.field("defer_schema_verdict");
        cenc.bool(*defer_schema_verdict);
        cenc.field("caller_owns_post_shell_verdict");
        cenc.bool(*caller_owns_post_shell_verdict);
        cenc.field("schema_phase");
        cenc.tag(schema_phase_tag(*schema_phase));
        if *prompt_launch_validation {
            cenc.field("prompt_launch_validation");
            cenc.bool(true);
        }
        if let Some(globals) = host_globals {
            cenc.field("host_globals");
            cenc.str(&globals.identity());
        }
        if !deferred_shell_roots.is_empty() {
            cenc.field("deferred_shell_roots");
            let roots: Vec<&str> = deferred_shell_roots.iter().collect();
            cenc.count(roots.len());
            for root in roots {
                cenc.str(root);
            }
        }
        if deferred_shell_roots.placeholders_template_required() {
            cenc.field("placeholders_template_required");
        }
        if let Some(values) = document_shell_values {
            cenc.field("document_shell_values");
            cenc.str(&values.identity());
        }
        if *validate_deferred_shell_values {
            cenc.field("validate_deferred_shell_values");
        }
        cenc.field("name_coercion_keys");
        cenc.count(name_coercion_keys.len());
        for key in name_coercion_keys {
            cenc.str(key);
        }

        cenc.field("file_ref_fallback_dir");
        match file_ref_fallback_dir {
            Some(dir) => {
                cenc.tag(1);
                cenc.path(dir);
            }
            None => cenc.tag(0),
        }

        let cache_value_fingerprint = cenc.finish();

        ComposeOptionsClassification {
            graph_value_fingerprint,
            cache_value_fingerprint,
            shell_approval_handler: shell_approval_handler.as_ref().map(Arc::downgrade),
            preflight_graph: preflight_graph.as_ref().map(Arc::downgrade),
            remote_fetch: remote_fetch.as_ref().map(RemoteFetchRuntime::weak_id),
        }
    }

    /// Compose-cache value fingerprint over the output-affecting option subset.
    ///
    /// Derived from the single [`classify_options`](Self::classify_options)
    /// inventory — the same field authority the reference-graph identity uses,
    /// so there is no parallel field list. `options_hash` delegates here.
    /// Encoded by the typed, length-delimited [`GraphIdentityEncoder`] under
    /// [`CACHE_OPTIONS_DOMAIN`]; it carries no `Debug` encoding and is not
    /// value-compatible with the historical string-join hash.
    pub(crate) fn compose_cache_fingerprint(
        &self,
        context: &biscuit_file::FileResolutionContext,
    ) -> u64 {
        self.classify_options(context).cache_value_fingerprint
    }
}

/// Conservative, fail-closed identity of the graph-affecting compose options.
///
/// Covers **every** `ComposeOptions` field via the shared classification: a
/// compact value fingerprint over all value-representable fields plus weak
/// instance handles for the three stateful `Arc`-backed fields. Equality is
/// clone-stable — a clone shares each `Arc`, so weak handles compare equal —
/// and fails closed: a dropped or independently constructed stateful instance
/// is never equivalent even when the visible configuration matches. This is an
/// in-process correctness guard, **not** a cryptographically unforgeable token.
///
/// Consumed by the reference-graph provenance: `from_build` captures it and
/// prebuilt-graph validation compares it.
#[derive(Clone)]
pub(crate) struct ReferenceGraphOptionsIdentity {
    value_fingerprint: u64,
    shell_approval_handler: Option<Weak<dyn ShellApprovalHandler>>,
    preflight_graph: Option<Weak<PreflightGraphNode>>,
    remote_fetch: Option<RemoteFetchWeakId>,
}

impl ReferenceGraphOptionsIdentity {
    /// Captures the identity of `request`'s graph-affecting configuration.
    pub(crate) fn capture(request: &super::request::ComposeRequest) -> Self {
        let classification = request.options().classify_options(request.resolution_context());
        Self {
            value_fingerprint: classification.graph_value_fingerprint,
            shell_approval_handler: classification.shell_approval_handler,
            preflight_graph: classification.preflight_graph,
            remote_fetch: classification.remote_fetch,
        }
    }
}

impl std::fmt::Debug for ReferenceGraphOptionsIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Only the value fingerprint is reported; the retained weak handles are
        // never presented so provenance cannot leak stateful identity.
        f.debug_struct("ReferenceGraphOptionsIdentity")
            .field("value_fingerprint", &format_args!("{:016x}", self.value_fingerprint))
            .finish_non_exhaustive()
    }
}

impl PartialEq for ReferenceGraphOptionsIdentity {
    fn eq(&self, other: &Self) -> bool {
        self.value_fingerprint == other.value_fingerprint
            && weak_opt_same_instance(&self.shell_approval_handler, &other.shell_approval_handler)
            && weak_opt_same_instance(&self.preflight_graph, &other.preflight_graph)
            && remote_fetch_opt_same_instance(&self.remote_fetch, &other.remote_fetch)
    }
}

impl Eq for ReferenceGraphOptionsIdentity {}

/// Compares two optional weak handles by live allocation identity.
///
/// `None`/`None` is equal; `Some`/`Some` is equal only while both weak handles
/// still upgrade to the same allocation (a dropped instance is never equal);
/// `Some`/`None` is never equal.
#[allow(dead_code)]
fn weak_opt_same_instance<T: ?Sized>(a: &Option<Weak<T>>, b: &Option<Weak<T>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => match (a.upgrade(), b.upgrade()) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a, &b),
            _ => false,
        },
        _ => false,
    }
}

#[allow(dead_code)]
fn remote_fetch_opt_same_instance(
    a: &Option<RemoteFetchWeakId>,
    b: &Option<RemoteFetchWeakId>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_instance(b),
        _ => false,
    }
}

/// Stable identity tag for the compose-time schema phase: `0` unphased,
/// `1` launch, `2` completion.
fn schema_phase_tag(phase: Option<simplified_schema::SchemaPhase>) -> u8 {
    match phase {
        None => 0,
        Some(simplified_schema::SchemaPhase::Launch) => 1,
        Some(simplified_schema::SchemaPhase::Completion) => 2,
    }
}

/// Stable identity tag for the prose-interpolation setting: `0` enabled,
/// `1` disabled by an inclusion.
fn prose_interpolation_tag(setting: ProseInterpolation) -> u8 {
    match setting {
        ProseInterpolation::Enabled => 0,
        ProseInterpolation::DisabledByInclusion => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::network::NetworkPermission;
    use crate::markdown::compose::{test_request, test_request_in, ComposeRequest};
    use std::path::PathBuf;

    /// `ComposeOptions::new()` must not perform host or repository discovery.
    ///
    /// A constructor has no document to justify probing Git, repository
    /// topology, working-tree changes, languages, documents, OS, hardware, or
    /// GPU. Reintroducing that capture is not a visible failure — every test
    /// still passes, the suite just silently gets a working-tree walk per
    /// construction (~2s inside this monorepo on Windows, across ~400 call
    /// sites). That is precisely the regression this asserts against, so it is
    /// pinned on the group identity rather than on a duration, which would be
    /// flaky and would not say what broke.
    ///
    /// The groups stay reachable: composition extends the request context with
    /// the groups a document names before that document's first expression
    /// stage, never during evaluation.
    #[test]
    fn new_captures_no_discovery_derived_group() {
        use crate::markdown::compose::context::capture::ContextGroup;

        let options = ComposeOptions::new();

        let discovered: Vec<(&String, ContextGroup)> = options
            .context
            .values()
            .iter()
            .filter_map(|(key, _)| {
                ContextGroup::for_key(key)
                    .filter(|group| *group != ContextGroup::DateTime)
                    .map(|group| (key, group))
            })
            .collect();

        assert!(
            discovered.is_empty(),
            "ComposeOptions::new() captured discovery-derived keys: {discovered:?}. \
             Construct with `new_with_context(ComposeContext::capture_for_document(..))` \
             when a document is in hand, or `ComposeContext::capture_for_dir(..)` for a deliberate \
             full snapshot.",
        );
    }

    /// A request prepared at the launch directory anchors the unanchored
    /// default context there; a later source elsewhere does not move it.
    #[test]
    fn request_context_upgrade_keeps_the_request_launch_anchor() {
        let launch = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let expected = launch.path().to_path_buf();
        let mut request = ComposeRequest::prepare(
            ComposeOptions::new(),
            &super::super::request::RequestSnapshot::new(&expected),
        )
        .unwrap();

        request.source = ComposeSource::File(target.path().join("prompt.md"));
        let document: crate::markdown::Markdown = "{{ ctx.cwd }}".into();
        request.extend_context_for(&document);

        assert_eq!(request.context.anchor(), expected);
        assert_eq!(
            request.context.get("cwd"),
            Some(&serde_json::json!(biscuit_file::to_forward_slash_string(&expected))),
        );
    }

    #[test]
    fn file_ref_fallback_dir_defaults_to_none() {
        let options = ComposeOptions::new();
        assert!(options.file_ref_fallback_dir.is_none());
    }

    #[test]
    fn with_file_ref_fallback_dir_sets_the_field() {
        let options = ComposeOptions::new().with_file_ref_fallback_dir("/tmp/launch");
        assert_eq!(
            options.file_ref_fallback_dir.as_deref(),
            Some(std::path::Path::new("/tmp/launch")),
        );
    }

    /// A `ComposeOptions` with a fallback produces a `ResolutionContext`
    /// carrying it — verifying the builder threads through to both resolution
    /// contexts (Phase 2 Track A verification goal).
    #[test]
    fn frontmatter_resolution_context_carries_fallback() {
        let options = test_request(ComposeOptions::new().with_file_ref_fallback_dir("/tmp/launch"));
        let ctx = options.frontmatter_resolution_context();
        assert_eq!(
            ctx.file_ref_fallback_dir.as_deref(),
            Some(std::path::Path::new("/tmp/launch")),
        );
    }

    /// Without a fallback set, the resolution context leaves the field as
    /// `None` — preserving the legacy document-only resolution behavior.
    #[test]
    fn callback_context_adapters_share_request_budget_and_discovery_is_free() {
        use super::super::super::expression::iteration::{IterationBudget, IterationLimits, IterationPath};
        use std::num::NonZeroU64;

        let directory = tempfile::tempdir().unwrap();
        let context = biscuit_file::FileResolutionContext::new(directory.path());
        let mut request = test_request_in(ComposeOptions::new(), context);
        let limits = IterationLimits::default().with_max_visits(NonZeroU64::new(1).unwrap());
        let budget = IterationBudget::new(limits);
        request.iteration_budget = Some(budget.clone());
        request.iteration_limits = limits;
        let body = request.expression_resolution_context(&request.remote_fetch_runtime());
        let frontmatter = request.frontmatter_resolution_context();
        let path = IterationPath::empty();
        body.iteration.reserve_visit(&path).unwrap();
        assert_eq!(frontmatter.iteration.usage().visits, 1);
        assert_eq!(budget.usage().visits, 1);

        request.nested_compose = super::super::super::nested::NestedComposeSlot::discover();
        let discovery = request.frontmatter_resolution_context();
        discovery.iteration.reserve_visit(&path).unwrap();
        discovery.iteration.reserve_visit(&path).unwrap();
        assert_eq!(budget.usage().visits, 1, "preflight does not consume execution visits");
        assert!(frontmatter.iteration.reserve_visit(&path).is_err());
    }

    #[test]
    fn frontmatter_resolution_context_without_fallback_is_none() {
        let options = test_request(ComposeOptions::new());
        let ctx = options.frontmatter_resolution_context();
        assert!(ctx.file_ref_fallback_dir.is_none());
    }

    #[test]
    #[serial_test::serial(darkmatter_file_cwd)]
    fn expression_and_frontmatter_adapters_reuse_the_request_snapshot() {
        use biscuit_file::file_reference::fetch::FetchPolicy;
        use biscuit_file::FileReference;

        let request_root = tempfile::tempdir().unwrap();
        let nested = request_root.path().join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let target = request_root.path().join("captured.md");
        std::fs::write(&target, "captured").unwrap();
        let ambient = tempfile::tempdir().unwrap();
        let prior = std::env::var_os("DARKMATTER_SNAPSHOT_ROOT");

        let mut env = std::collections::HashMap::new();
        env.insert(
            "DARKMATTER_SNAPSHOT_ROOT".to_string(),
            request_root.path().display().to_string(),
        );
        let snapshot = biscuit_file::FileResolutionContext::new(request_root.path()).with_env(env);
        let options = test_request_in(ComposeOptions::new().with_source_file(nested.join("child.md")), snapshot);

        // SAFETY: this test is serialized while mutating process-global state.
        unsafe { std::env::set_var("DARKMATTER_SNAPSHOT_ROOT", ambient.path()) };
        let remote_fetch = crate::markdown::compose::remote_fetch::RemoteFetchRuntime::with_policy(
            FetchPolicy::deny_all(),
        );
        let expression = options.expression_resolution_context(&remote_fetch);
        let frontmatter = options.frontmatter_resolution_context();
        let file_ref = FileReference::new("{{DARKMATTER_SNAPSHOT_ROOT}}/captured.md").unwrap();
        let resolved = [&expression, &frontmatter].map(|ctx| {
            crate::markdown::compose::expression::resolve_ctx::resolve_document_file_ref(
                &file_ref,
                &ctx.cwd,
                &ctx.file_resolution_context,
            )
            .unwrap()
        });
        match prior {
            Some(value) => unsafe { std::env::set_var("DARKMATTER_SNAPSHOT_ROOT", value) },
            None => unsafe { std::env::remove_var("DARKMATTER_SNAPSHOT_ROOT") },
        }

        assert_eq!(expression.cwd, nested);
        assert_eq!(frontmatter.cwd, nested);
        for path in resolved {
            assert_eq!(path.as_deref(), Some(target.as_path()));
        }
    }

    /// The fallback appears in the `Debug` output so diagnostics surface it.
    #[test]
    fn debug_impl_includes_file_ref_fallback_dir() {
        let options = ComposeOptions::new().with_file_ref_fallback_dir("/tmp/launch");
        let debug = format!("{options:?}");
        assert!(
            debug.contains("file_ref_fallback_dir"),
            "expected Debug to include file_ref_fallback_dir, got: {debug}",
        );
        assert!(
            debug.contains("/tmp/launch"),
            "expected Debug to include the path, got: {debug}",
        );
    }

    /// `PathBuf` type assertion — the field accepts any `Into<PathBuf>`.
    #[test]
    #[allow(dead_code)]
    fn file_ref_fallback_dir_accepts_pathbuf() {
        let _: PathBuf = PathBuf::from("/tmp/x");
    }

    /// `with_darkmatter_baseline_schema()` injects the authored baseline schema
    /// into the compose options (Phase 4).
    #[test]
    fn with_darkmatter_baseline_schema_injects_baseline() {
        let options = ComposeOptions::new().with_darkmatter_baseline_schema();
        assert!(
            options.baseline_schema.is_some(),
            "baseline schema must be injected"
        );
    }

    /// The baseline-injected options still allow unknown user frontmatter keys
    /// (Non-Goal 1; spec testing requirement 5) and preserve document `$schema`
    /// precedence (Non-Goal 5; spec testing requirement 6).
    #[test]
    fn darkmatter_baseline_compose_allows_unknown_keys_and_preserves_document_schema() {
        use crate::markdown::schemas::DarkmatterSchemas;
        use crate::markdown::Markdown;

        let options = ComposeOptions::new().with_darkmatter_baseline_schema();
        let baseline = options
            .baseline_schema
            .as_ref()
            .expect("baseline schema must be set");
        let api = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(std::env::temp_dir()))
            .with_baseline_and_definitions(baseline, &options.baseline_definitions)
            .expect("baseline must convert");

        // Unknown keys are allowed by the baseline.
        let md_unknown: Markdown = "---\ncustom_key: 42\n---\nbody\n".into();
        let report = api.validate(&md_unknown).expect("validate");
        assert!(
            report.valid,
            "unknown user keys must remain accepted: {:?}",
            report.problems
        );

        // Document `$schema` wins over baseline.
        let md_override: Markdown = "---\n$schema:\n  title: number\ntitle: 42\n---\nbody\n".into();
        let report = api.validate(&md_override).expect("validate");
        assert!(
            report.valid,
            "document schema should override baseline title type: {:?}",
            report.problems
        );
    }

    // ── Reference-graph options identity (Phase 1) ─────────────────────

    use super::super::super::shell_expansion::types::{
        ShellApprovalDecision, ShellApprovalHandler as ShellApprovalHandlerTrait,
        ShellApprovalRequest,
    };
    use crate::markdown::compose::ShellExpansionError;
    use std::sync::Arc;

    struct DummyApproval;
    impl ShellApprovalHandlerTrait for DummyApproval {
        fn approve(
            &self,
            _request: ShellApprovalRequest,
        ) -> Result<ShellApprovalDecision, ShellExpansionError> {
            Ok(ShellApprovalDecision::Deny)
        }
    }

    /// A process-independent request context for the identity fixtures, so
    /// two options built alike compare only their own fields.
    fn neutral_context() -> biscuit_file::FileResolutionContext {
        biscuit_file::FileResolutionContext::from_snapshot(
            fixture_root(""),
            None,
            std::collections::HashMap::new(),
        )
    }

    /// An absolute fixture path under a fixed root on every OS.
    fn fixture_root(relative: &str) -> PathBuf {
        let root = std::env::temp_dir().join("identity-fixture");
        if relative.is_empty() { root } else { root.join(relative) }
    }

    fn req(options: ComposeOptions) -> ComposeRequest {
        test_request_in(options, neutral_context())
    }

    fn req_in(options: ComposeOptions, context: biscuit_file::FileResolutionContext) -> ComposeRequest {
        test_request_in(options, context)
    }

    /// The graph identity of `options` under the neutral context.
    fn id(options: &ComposeOptions) -> ReferenceGraphOptionsIdentity {
        rid(&req(options.clone()))
    }

    fn rid(request: &ComposeRequest) -> ReferenceGraphOptionsIdentity {
        ReferenceGraphOptionsIdentity::capture(request)
    }

    /// The compose-cache fingerprint of `options` under the neutral context.
    fn fp(options: &ComposeOptions) -> u64 {
        options.compose_cache_fingerprint(&neutral_context())
    }

    #[test]
    fn prose_interpolation_is_in_both_identity_products() {
        let enabled = ComposeOptions::new();
        let disabled = ComposeOptions::new().with_prose_interpolation(ProseInterpolation::DisabledByInclusion);
        assert_eq!(enabled.prose_interpolation, ProseInterpolation::Enabled, "a root request is enabled");
        let enabled_ids = enabled.classify_options(&neutral_context());
        let disabled_ids = disabled.classify_options(&neutral_context());
        assert_ne!(enabled_ids.graph_value_fingerprint, disabled_ids.graph_value_fingerprint);
        assert_ne!(enabled_ids.cache_value_fingerprint, disabled_ids.cache_value_fingerprint);
        assert_ne!(fp(&enabled), fp(&disabled));
        // Folding back to enabled restores the default identity.
        let restored = disabled.with_prose_interpolation(ProseInterpolation::Enabled);
        assert_eq!(fp(&enabled), fp(&restored));
    }

    #[test]
    fn every_output_width_has_its_own_options_fingerprint() {
        use renderable::output::Width;

        let mut fingerprints: Vec<u64> = [
            ComposeOptions::new(),
            ComposeOptions::new().with_output_width(Width::Columns(40)),
            ComposeOptions::new().with_output_width(Width::Columns(80)),
            ComposeOptions::new().with_output_width(Width::Unlimited),
            ComposeOptions::new().with_output_width(Width::Source),
        ]
        .iter()
        .map(|options| options.classify_options(&neutral_context()).graph_value_fingerprint)
        .collect();
        fingerprints.sort_unstable();
        fingerprints.dedup();
        assert_eq!(fingerprints.len(), 5);
    }

    /// Options over a deterministic fixed context.
    ///
    /// The graph identity folds in the complete runtime context (including
    /// volatile `now`/`timestamp`/`memory_*`), so comparing options built from
    /// two independent `ComposeContext::capture_for_dir(..)` calls would differ on that
    /// capture drift alone. A shared fixed context isolates the option field
    /// each identity test actually targets.
    fn fixed_opts() -> ComposeOptions {
        ComposeOptions::new_with_context(ComposeContext::fixed_for_testing())
    }

    #[test]
    fn options_identity_ignores_unordered_set_insertion_order() {
        // `exclude_keys` (HashSet) and `pre_approved_commands` (HashSet) are
        // genuinely unordered: identity must be insensitive to insertion order.
        let a = fixed_opts()
            .with_exclude_keys(["alpha", "beta", "gamma"])
            .with_pre_approved_commands(
                ["ls", "cat", "echo"].iter().map(|s| s.to_string()).collect::<crate::markdown::compose::shell_expansion::template::ShellPreApprovals>(),
            );
        let b = fixed_opts()
            .with_exclude_keys(["gamma", "alpha", "beta"])
            .with_pre_approved_commands(
                ["echo", "ls", "cat"].iter().map(|s| s.to_string()).collect::<crate::markdown::compose::shell_expansion::template::ShellPreApprovals>(),
            );
        assert_eq!(id(&a), id(&b));

        // `portable_env` is a set too: declaration order and repeats are not
        // behavior, but a name is.
        let c = fixed_opts().with_portable_env(["A", "B"]);
        let d = fixed_opts().with_portable_env(["B", "A", "B"]);
        assert_eq!(id(&c), id(&d));
        assert_ne!(id(&c), id(&fixed_opts().with_portable_env(["A"])));
        // Suppressing the absolute-fallback warning changes the report.
        assert_ne!(
            id(&fixed_opts()),
            id(&fixed_opts().with_absolute_fallback_warning(false))
        );
    }

    /// The snapshot's tree root and reader opt-in, and the reference that
    /// opened the source, decide what relative references resolve to, so
    /// options that differ only in one of them share neither identity.
    #[test]
    fn file_tree_and_source_opening_participate_in_graph_and_cache_identity() {
        let temp = tempfile::tempdir().unwrap();
        let snapshot = || {
            biscuit_file::FileResolutionContext::from_snapshot(
                temp.path().join("docs"),
                None,
                std::collections::HashMap::new(),
            )
        };
        let base = req_in(fixed_opts(), snapshot());
        let variants = [
            req_in(fixed_opts(), snapshot().with_base_dir(temp.path())),
            req_in(fixed_opts(), snapshot().allow_external_relative()),
            base.clone().with_accepted_source_file(
                temp.path().join("docs/a.md"),
                Some(SourceOpening {
                    reference: biscuit_file::FileReference::new("./a.md").unwrap(),
                    resolved: temp.path().join("docs/a.md"),
                }),
            ),
        ];
        let unopened = base.clone().with_accepted_source_file(temp.path().join("docs/a.md"), None);
        for variant in &variants {
            assert_ne!(rid(&base), rid(variant));
            assert_ne!(base.compose_cache_fingerprint(), variant.compose_cache_fingerprint());
        }
        assert_ne!(rid(&unopened), rid(&variants[2]));
        assert_ne!(unopened.compose_cache_fingerprint(), variants[2].compose_cache_fingerprint());
    }

    #[test]
    fn setters_participate_in_graph_and_cache_identity() {
        use crate::markdown::compose::setters::{SetterPlan, TokenClass, classify_token};
        let plan = |token: &str| {
            let TokenClass::Setter(setter) = classify_token(token) else {
                panic!("`{token}` is a setter");
            };
            SetterPlan::new([setter]).unwrap()
        };
        let a = fixed_opts().with_setters(plan("a.b=1"));
        let b = fixed_opts().with_setters(plan("a.b=1.0"));
        assert_ne!(id(&a), id(&b));
        assert_ne!(fp(&a), fp(&b));
        assert_ne!(id(&a), id(&fixed_opts()));
        assert_eq!(id(&a), id(&a.clone()));
        assert_eq!(fp(&a), fp(&a.clone()));
    }

    #[test]
    fn prompt_launch_validation_participates_in_graph_and_cache_identity() {
        let launch = || fixed_opts().with_schema_phase(Some(simplified_schema::SchemaPhase::Launch));
        let prompt = launch().with_prompt_launch_validation(true);
        assert_ne!(id(&launch()), id(&prompt));
        assert_ne!(fp(&launch()), fp(&prompt));
        assert_eq!(id(&launch()), id(&launch().with_prompt_launch_validation(false)), "off keeps the fingerprint");
    }

    #[test]
    fn caller_input_origin_participates_in_graph_and_cache_identity() {
        let records = |base: &str| {
            [(
                "spec".to_string(),
                CallerInputRecord::new(
                    serde_json::json!("fixes/case/spec.md"),
                    biscuit_file::FileResolutionContext::from_snapshot(
                        fixture_root(base),
                        None,
                        std::collections::HashMap::new(),
                    ),
                ),
            )]
            .into_iter()
            .collect()
        };
        let a = fixed_opts().with_caller_input_records(records("repo/one"));
        let b = fixed_opts().with_caller_input_records(records("repo/two"));
        let cloned = a.clone();

        assert_ne!(id(&a), id(&b));
        assert_ne!(fp(&a), fp(&b));
        assert_eq!(id(&a), id(&cloned));
        assert_eq!(fp(&a), fp(&cloned));
        assert_eq!(
            a.caller_input_records()["spec"].raw(),
            &serde_json::json!("fixes/case/spec.md")
        );
    }

    #[test]
    fn inherited_frontmatter_and_its_origins_participate_in_graph_and_cache_identity() {
        use crate::markdown::compose::{SourceTier, Supplier, ValueSource, ValueSources};
        let inherited = |base: &str, topic: &str, supplier: &str| {
            let context = biscuit_file::FileResolutionContext::from_snapshot(
                fixture_root(base),
                None,
                std::collections::HashMap::new(),
            );
            let mut sources = ValueSources::new();
            sources.record(Vec::new(), ValueSource::new(SourceTier::Document, Supplier::new(supplier), context));
            let values = serde_json::json!({ "topic": topic }).as_object().unwrap().clone();
            fixed_opts().with_inherited_frontmatter(Arc::new(values), Arc::new(sources))
        };
        let a = inherited("repo/one", "auth", "the caller");
        // The same content under another origin, and a shared child prepared
        // with another inherited value.
        for other in [inherited("repo/two", "auth", "the caller"), inherited("repo/one", "billing", "the caller")] {
            assert_ne!(id(&a), id(&other));
            assert_ne!(fp(&a), fp(&other));
        }
        assert_ne!(id(&a), id(&fixed_opts()));
        assert_ne!(fp(&a), fp(&fixed_opts()));
        // Who supplied a value changes no composed byte.
        let renamed = inherited("repo/one", "auth", "another phrase");
        assert_eq!(id(&a), id(&renamed));
        assert_eq!(fp(&a), fp(&renamed));
        assert!(!format!("{a:?}").contains("auth"), "debug output names inherited keys only");
    }

    #[test]
    fn data_default_origin_participates_in_graph_and_cache_identity() {
        let defaults = |base: &str| {
            [(
                "spec".to_string(),
                CallerInputRecord::new(
                    serde_json::json!("fixes/case/spec.md"),
                    biscuit_file::FileResolutionContext::from_snapshot(
                        fixture_root(base),
                        None,
                        std::collections::HashMap::new(),
                    ),
                ),
            )]
            .into_iter()
            .collect::<CallerInputRecords>()
        };
        let a = fixed_opts().with_data_defaults(defaults("repo/one"));
        let b = fixed_opts().with_data_defaults(defaults("repo/two"));
        assert_ne!(id(&a), id(&b));
        assert_ne!(fp(&a), fp(&b));
        assert_ne!(id(&a), id(&fixed_opts()));
        assert_eq!(id(&a), id(&a.clone()));
        assert_eq!(fp(&a), fp(&a.clone()));
        // A default is not a defined input: the same record as one is
        // another request.
        let defined = fixed_opts().with_caller_input_records(defaults("repo/one"));
        assert_ne!(id(&a), id(&defined));
        assert_ne!(fp(&a), fp(&defined));
    }

    /// A bare source context for the identity fixtures below.
    /// Fixed options whose context registers `roots` as start-position `@`
    /// roots, in order.
    fn with_magic_roots(roots: &[&str]) -> ComposeRequest {
        let context = roots.iter().fold(identity_source_context(), |context, root| {
            context.add_magic_path(*root, biscuit_file::PathPosition::Start)
        });
        req_in(fixed_opts(), context)
    }

    fn identity_source_context() -> biscuit_file::FileResolutionContext {
        biscuit_file::FileResolutionContext::from_snapshot(
            fixture_root("repo/docs"),
            Some(fixture_root("repo")),
            std::collections::HashMap::new(),
        )
        .with_repository_root(fixture_root("repo"))
    }

    /// The captured launch `@` scope anchors the whole `@` chain independently
    /// of the source anchors: two otherwise-identical options whose contexts
    /// differ only in that scope can resolve the same `@` reference to
    /// different files, so both identity products must distinguish them.
    #[test]
    fn identities_distinguish_launch_scope() {
        let launch_a = biscuit_file::FileResolutionContext::from_snapshot(
            fixture_root("repo/area-a"),
            None,
            std::collections::HashMap::new(),
        )
        .with_repository_root(fixture_root("repo"));
        let launch_b = biscuit_file::FileResolutionContext::from_snapshot(
            fixture_root("repo/area-b"),
            None,
            std::collections::HashMap::new(),
        )
        .with_repository_root(fixture_root("repo"));
        assert_ne!(
            launch_a.launch_scope(),
            launch_b.launch_scope(),
            "fixture must vary only the launch scope"
        );

        let source = identity_source_context();
        let a = req_in(
            fixed_opts(),
            source
                .clone()
                .with_launch_scope(launch_a.launch_scope().clone()),
        );
        let b = req_in(
            fixed_opts(),
            source
                .clone()
                .with_launch_scope(launch_b.launch_scope().clone()),
        );

        assert_ne!(rid(&a), rid(&b));
        assert_ne!(
            a.compose_cache_fingerprint(),
            b.compose_cache_fingerprint()
        );
    }

    /// A configured magic root's tier policy can reorder the `@` chain without
    /// changing the root path, its position, or any other field — a `User`
    /// override moves a local-looking root behind every local-tier candidate.
    #[test]
    fn identities_distinguish_magic_tier_override() {
        let base = identity_source_context();
        let inferred = req_in(
            fixed_opts(),
            base.clone()
                .add_magic_path(fixture_root("repo/configs"), biscuit_file::PathPosition::Start),
        );
        let user = req_in(
            fixed_opts(),
            base.add_magic_path_with_tier(
                fixture_root("repo/configs"),
                biscuit_file::PathPosition::Start,
                biscuit_file::MagicPathTier::User,
            ),
        );

        assert_ne!(rid(&inferred), rid(&user));
        assert_ne!(
            inferred.compose_cache_fingerprint(),
            user.compose_cache_fingerprint()
        );
    }

    /// `package_root` is an intrinsic local-tier `@` root; a context that
    /// supplies it resolves `@x.md` differently from one that does not, so the
    /// field participates in both identity products.
    #[test]
    fn identities_distinguish_context_package_root() {
        let without = req_in(fixed_opts(), identity_source_context());
        let with = req_in(
            fixed_opts(),
            identity_source_context().with_package_root(fixture_root("repo/darkmatter/lib")),
        );

        assert_ne!(rid(&without), rid(&with));
        assert_ne!(
            without.compose_cache_fingerprint(),
            with.compose_cache_fingerprint()
        );
    }

    #[test]
    fn caller_file_occurrences_each_participate_in_request_identity() {
        use crate::markdown::compose::value_origin::ValuePathSegment;
        let origin = biscuit_file::FileResolutionContext::from_snapshot(
            fixture_root("repo/launch"),
            Some(fixture_root("repo")),
            std::collections::HashMap::new(),
        );
        let file = |property: &str, reference: &str| {
            let target = biscuit_file::FileReference::new(reference).unwrap().plan_local_target(&origin).unwrap();
            crate::markdown::compose::FileValue::new(
                target,
                origin.clone(),
                vec![ValuePathSegment::Key(property.to_string())],
                None,
                crate::markdown::compose::FileValueMode::PlannedLazy,
            )
        };
        let mut complete = fixed_opts();
        complete.file_values.insert(vec![ValuePathSegment::Key("first".into())], file("first", "missing.md"));
        complete.file_values.insert(vec![ValuePathSegment::Key("second".into())], file("second", "./missing.md"));
        let mut collapsed = complete.clone();
        collapsed.file_values.remove_subtree(&[ValuePathSegment::Key("first".into())]);

        let first = complete.file_values.get(&[ValuePathSegment::Key("first".into())]).unwrap();
        let second = complete.file_values.get(&[ValuePathSegment::Key("second".into())]).unwrap();
        assert_eq!(complete.file_values.len(), 2);
        assert_eq!(first.path(), second.path());
        assert_ne!(id(&complete), id(&collapsed));
    }

    #[test]
    fn inherited_file_values_partition_identity_by_selected_entry() {
        use crate::markdown::compose::value_origin::ValuePathSegment;
        let bound = |cwd: &str| {
            let origin = biscuit_file::FileResolutionContext::from_snapshot(
                fixture_root(cwd),
                Some(fixture_root("repo")),
                std::collections::HashMap::new(),
            );
            let target = biscuit_file::FileReference::new("sub/mod.md").unwrap().plan_local_target(&origin).unwrap();
            crate::markdown::compose::FileValue::new(
                target,
                origin,
                vec![ValuePathSegment::Key("spec".into())],
                None,
                crate::markdown::compose::FileValueMode::PlannedLazy,
            )
        };
        let spec = vec![ValuePathSegment::Key("spec".into())];
        let plain = fixed_opts();
        let mut at_root = fixed_opts();
        at_root.inherited_file_values.insert(spec.clone(), bound("repo"));
        let mut in_docs = fixed_opts();
        in_docs.inherited_file_values.insert(spec, bound("repo/docs"));

        // The same inherited text selecting another entry is another child,
        // to the reference graph and to the composed-child cache alike.
        assert_ne!(id(&at_root), id(&in_docs));
        assert_ne!(id(&plain), id(&at_root));
        assert_eq!(id(&at_root), id(&at_root.clone()));
        assert_ne!(fp(&at_root), fp(&in_docs));
        assert_ne!(fp(&plain), fp(&at_root));
        assert_eq!(fp(&plain), fp(&fixed_opts()));
    }

    #[test]
    fn options_identity_sensitive_to_ordered_vector_reorder() {
        // Magic-root order is behavioral (search-root precedence); reordering
        // must change identity.
        let a = with_magic_roots(&["/one", "/two"]);
        let b = with_magic_roots(&["/two", "/one"]);
        assert_ne!(rid(&a), rid(&b));
    }

    /// The length-prefixed encoding keeps set-element boundaries: a single
    /// element that embeds the historical `,` delimiter must not collide with
    /// two separate elements. The old comma/NUL join collapsed both to the same
    /// fingerprint even though the values are not equivalent (they change which
    /// commands are pre-approved).
    #[test]
    fn options_identity_pre_approved_commands_element_boundaries_are_injective() {
        let merged = fixed_opts()
            .with_pre_approved_commands(["a,b"].iter().map(|s| s.to_string()).collect::<crate::markdown::compose::shell_expansion::template::ShellPreApprovals>());
        let split = fixed_opts()
            .with_pre_approved_commands(["a", "b"].iter().map(|s| s.to_string()).collect::<crate::markdown::compose::shell_expansion::template::ShellPreApprovals>());
        assert_ne!(id(&merged), id(&split));
    }

    /// Same boundary guarantee for the `exclude_keys` set.
    #[test]
    fn options_identity_exclude_keys_element_boundaries_are_injective() {
        let merged = fixed_opts().with_exclude_keys(["a,b"]);
        let split = fixed_opts().with_exclude_keys(["a", "b"]);
        assert_ne!(id(&merged), id(&split));
    }

    /// Same boundary guarantee for the `portable_env` set and
    /// the sorted `allowed_hosts` allowlist: a delimiter embedded in one element
    /// stays distinct from that delimiter splitting two elements.
    #[test]
    fn options_identity_portable_env_and_host_element_boundaries_are_injective() {
        let merged_env = fixed_opts().with_portable_env(["A,B"]);
        let split_env = fixed_opts().with_portable_env(["A", "B"]);
        assert_ne!(id(&merged_env), id(&split_env));

        let merged_host = fixed_opts().with_allowed_host("a.example,b.example");
        let split_host = fixed_opts()
            .with_allowed_host("a.example")
            .with_allowed_host("b.example");
        assert_ne!(id(&merged_host), id(&split_host));
    }

    /// The typed encoder distinguishes an absent optional field from a present
    /// but empty one: `None` writes a `0` tag while `Some(<empty>)` writes a `1`
    /// tag plus a zero count, so a dropped value and an empty value never share
    /// a graph identity.
    #[test]
    fn options_identity_distinguishes_none_from_empty_collection() {
        let base = fixed_opts();

        // `pre_approved_commands: Option<HashSet>` — None vs Some(empty set).
        let empty_pre_approved =
            fixed_opts().with_pre_approved_commands(std::collections::HashSet::new());
        assert_ne!(id(&base), id(&empty_pre_approved));

        // `external_state: Option<Value>` — None vs Some(empty object).
        let empty_state = fixed_opts().with_external_state(serde_json::json!({}));
        assert_ne!(id(&base), id(&empty_state));
    }

    /// Two non-UTF-8 Unix paths that `Path::display()` renders identically must
    /// not share a graph identity. `display()` maps every distinct invalid byte
    /// sequence to the same U+FFFD, so encoding paths through it let unequal
    /// `PathBuf`s — which select different files — produce one fingerprint, and
    /// prebuilt-graph validation would then accept a graph built from different
    /// resolution inputs.
    #[cfg(unix)]
    #[test]
    fn options_identity_distinguishes_non_utf8_paths_that_display_identically() {
        let (a, b) = lossy_twin_paths();

        for (label, build) in path_field_builders() {
            assert_ne!(
                rid(&build(a.clone())),
                rid(&build(b.clone())),
                "graph identity collided on non-UTF-8 `{label}` paths"
            );
        }
    }

    /// The same guarantee for the compose-cache product: a collision there
    /// reuses an unrelated run-local entry. Only the path fields the cache
    /// fingerprint actually covers are asserted.
    #[cfg(unix)]
    #[test]
    fn cache_fingerprint_distinguishes_non_utf8_paths_that_display_identically() {
        let (a, b) = lossy_twin_paths();

        let magic = |p: PathBuf| {
            req_in(
                fixed_opts(),
                identity_source_context().add_magic_path(p, biscuit_file::PathPosition::Start),
            )
        };
        assert_ne!(
            magic(a.clone()).compose_cache_fingerprint(),
            magic(b.clone()).compose_cache_fingerprint()
        );

        let fallback = |p: PathBuf| fixed_opts().with_file_ref_fallback_dir(p);
        assert_ne!(fp(&fallback(a)), fp(&fallback(b)));
    }

    /// Two `PathBuf`s whose `OsStr` bytes differ only in an invalid continuation
    /// byte. Both render as `"f\u{FFFD}"`, which is exactly the collision the
    /// exact encoder exists to prevent.
    #[cfg(unix)]
    fn lossy_twin_paths() -> (PathBuf, PathBuf) {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let a = PathBuf::from(OsStr::from_bytes(&[0x66, 0x80]));
        let b = PathBuf::from(OsStr::from_bytes(&[0x66, 0x81]));

        assert_ne!(a, b, "the two paths must be genuinely unequal");
        assert_eq!(
            a.display().to_string(),
            b.display().to_string(),
            "precondition: `display()` must render both identically, otherwise \
             this fixture no longer exercises the lossy-encoding collision"
        );
        (a, b)
    }

    /// Every path-valued field that feeds the graph identity, as a builder from
    /// a path to the options carrying it.
    #[cfg(unix)]
    #[allow(clippy::type_complexity)]
    fn path_field_builders() -> Vec<(&'static str, Box<dyn Fn(PathBuf) -> ComposeRequest>)> {
        vec![
            (
                "magic_paths",
                Box::new(|p| {
                    req_in(
                        fixed_opts(),
                        identity_source_context().add_magic_path(p, biscuit_file::PathPosition::Start),
                    )
                }) as Box<dyn Fn(PathBuf) -> ComposeRequest>,
            ),
            (
                "shell_working_directory",
                Box::new(|p| req(fixed_opts().with_shell_working_directory(p))),
            ),
            ("cache_root", Box::new(|p| req(fixed_opts().with_cache_root(p)))),
            (
                "file_ref_fallback_dir",
                Box::new(|p| req(fixed_opts().with_file_ref_fallback_dir(p))),
            ),
            (
                "source_file",
                Box::new(|p| req(fixed_opts().with_source_file(p))),
            ),
        ]
    }

    /// Portable separator case: a separator inside one collection element must
    /// not collide with that separator splitting two elements. The path encoder
    /// keeps its payload length-prefixed, so element boundaries survive on every
    /// platform — a naive concatenation would fold both shapes into `a/b`.
    #[test]
    fn options_identity_magic_path_separator_does_not_cross_element_boundary() {
        let merged = with_magic_roots(&["a/b"]);
        let split = with_magic_roots(&["a", "b"]);

        assert_ne!(rid(&merged), rid(&split));
        assert_ne!(
            merged.compose_cache_fingerprint(),
            split.compose_cache_fingerprint()
        );
    }

    /// The same guarantee across a *field* boundary: one path spanning a
    /// separator must not collide with its halves landing in two adjacent
    /// path-valued fields.
    #[test]
    fn options_identity_separator_does_not_cross_path_field_boundary() {
        let merged = fixed_opts().with_shell_working_directory("a/b");
        let split = fixed_opts().with_shell_working_directory("a").with_file_ref_fallback_dir("b");
        assert_ne!(id(&merged), id(&split));
    }

    /// Path encoding is deterministic, so the Finding 18 reuse guard — which
    /// validates a graph built from `options.clone()` against `options` — keeps
    /// matching for path-bearing options.
    #[test]
    fn options_identity_path_encoding_is_clone_stable() {
        let opts = with_magic_roots(&["/one"]).derive(|options| {
            options
                .with_shell_working_directory("/work")
                .with_cache_root("/cache")
                .with_file_ref_fallback_dir("/fallback")
                .with_source_file("/doc.md")
        });

        assert_eq!(rid(&opts), rid(&opts.clone()));
        assert_eq!(
            opts.compose_cache_fingerprint(),
            opts.clone().compose_cache_fingerprint()
        );
    }

    #[test]
    fn options_identity_sensitive_across_representative_families() {
        let base = fixed_opts();
        // scalar
        assert_ne!(id(&base), id(&fixed_opts().with_max_transclusion_depth(3)));
        // collection
        assert_ne!(id(&base), id(&fixed_opts().with_exclude_keys(["k"])));
        // transclusion
        assert_ne!(id(&base), id(&fixed_opts().with_allow_local_markdown(false)));
        // remote
        assert_ne!(id(&base), id(&fixed_opts().with_allowed_host("example.com")));
        // shell
        assert_ne!(id(&base), id(&fixed_opts().with_shell_strip_ansi(false)));
        // schema
        assert_ne!(id(&base), id(&fixed_opts().with_darkmatter_baseline_schema()));
    }

    #[test]
    fn options_identity_sensitive_to_volatile_context_value() {
        use super::super::super::cache::hashing::context_hash;

        // Two contexts identical except for `timestamp` — a field the
        // compose-cache `context_hash` deliberately drops. Graph
        // construction interpolates `{{ ctx.timestamp }}` into link and
        // transclusion targets, so distinct timestamps can yield distinct
        // references and must not share a graph identity.
        let ctx_a =
            ComposeContext::fixed_for_testing_with([("timestamp", serde_json::json!("1000"))]);
        let ctx_b =
            ComposeContext::fixed_for_testing_with([("timestamp", serde_json::json!("2000"))]);

        // Precondition: the cache product genuinely collides here (this is why
        // reusing it for the graph identity was unsound).
        assert_eq!(
            context_hash(&ctx_a),
            context_hash(&ctx_b),
            "cache context_hash is expected to drop the volatile timestamp"
        );

        let a = ComposeOptions::new_with_context(ctx_a);
        let b = ComposeOptions::new_with_context(ctx_b);
        assert_ne!(
            id(&a),
            id(&b),
            "graph identity must distinguish contexts differing only in a volatile value"
        );
    }

    #[test]
    fn options_identity_sensitive_to_volatile_system_state() {
        // A `when=` transclusion condition can reference volatile system-state
        // values such as `memory_used`, which `context_hash` also drops. The
        // graph identity must still separate them so a prebuilt graph is not
        // reused across a changed condition outcome.
        let ctx_a =
            ComposeContext::fixed_for_testing_with([("memory_used", serde_json::json!(1024))]);
        let ctx_b =
            ComposeContext::fixed_for_testing_with([("memory_used", serde_json::json!(2048))]);
        let a = ComposeOptions::new_with_context(ctx_a);
        let b = ComposeOptions::new_with_context(ctx_b);
        assert_ne!(id(&a), id(&b));
    }

    #[test]
    fn options_identity_clone_stable_across_volatile_context() {
        // Invariant: the context is captured once and cloned into every
        // `ComposeOptions::clone`, so a complete encoding stays clone-stable
        // even though it now includes volatile fields.
        let ctx =
            ComposeContext::fixed_for_testing_with([("timestamp", serde_json::json!("1000"))]);
        let opts = ComposeOptions::new_with_context(ctx);
        assert_eq!(id(&opts), id(&opts.clone()));
    }

    #[test]
    fn options_identity_clone_stable_including_shared_stateful_arc() {
        let handler: Arc<dyn ShellApprovalHandlerTrait> = Arc::new(DummyApproval);
        let opts = fixed_opts().with_shell_approval_handler(handler);
        // A clone shares the same `Arc`, so identity is stable.
        assert_eq!(id(&opts), id(&opts.clone()));
    }

    #[test]
    fn options_identity_unequal_for_fresh_stateful_instance() {
        let handler_a: Arc<dyn ShellApprovalHandlerTrait> = Arc::new(DummyApproval);
        let handler_b: Arc<dyn ShellApprovalHandlerTrait> = Arc::new(DummyApproval);
        let a = fixed_opts().with_shell_approval_handler(handler_a);
        let b = fixed_opts().with_shell_approval_handler(handler_b);
        // Distinct instances with identical visible configuration are not equal.
        assert_ne!(id(&a), id(&b));
    }

    #[test]
    fn options_identity_rejects_dropped_then_recreated_instance() {
        let captured = {
            let handler: Arc<dyn ShellApprovalHandlerTrait> = Arc::new(DummyApproval);
            let opts = fixed_opts().with_shell_approval_handler(Arc::clone(&handler));
            let strong_before = Arc::strong_count(&handler);
            let identity = id(&opts);
            // Identity capture and graph ownership do not add strong references.
            assert_eq!(Arc::strong_count(&handler), strong_before);
            identity
            // `opts` and `handler` drop here.
        };

        // Allocator churn, then a fresh instance with identical configuration.
        let _churn: Vec<Box<[u8]>> = (0..64).map(|_| vec![0u8; 128].into_boxed_slice()).collect();
        let fresh: Arc<dyn ShellApprovalHandlerTrait> = Arc::new(DummyApproval);
        let fresh_opts = fixed_opts().with_shell_approval_handler(fresh);
        assert_ne!(captured, id(&fresh_opts));
    }

    /// A configuration snapshot of a temp home whose user file says
    /// `network: <network>`, outside any repository.
    fn network_snapshot(home: &std::path::Path, network: &str) -> Arc<crate::config::load::ConfigSnapshot> {
        std::fs::write(home.join(".darkmatter.yaml"), format!("permissions:\n  network: {network}\n")).unwrap();
        let context = biscuit_file::FileResolutionContext::from_snapshot(
            home,
            Some(home.to_path_buf()),
            std::collections::HashMap::new(),
        );
        Arc::new(
            crate::config::load::ConfigSnapshot::load(&context, None, crate::config::load::ConfigLoadMode::Passive)
                .unwrap(),
        )
    }

    #[test]
    fn identities_include_the_configured_network_decision() {
        let allow_home = tempfile::tempdir().unwrap();
        let deny_home = tempfile::tempdir().unwrap();
        let allow = fixed_opts().with_config_snapshot(network_snapshot(allow_home.path(), "allow"));
        let deny = fixed_opts().with_config_snapshot(network_snapshot(deny_home.path(), "deny"));

        assert_ne!(fp(&allow), fp(&deny), "a cached result composed under `allow` never serves `deny`");
        assert_eq!(fp(&deny), fp(&fixed_opts()), "no snapshot decides as `deny` does");
        let classify = |options: &ComposeOptions| options.classify_options(&neutral_context()).graph_value_fingerprint;
        assert_ne!(classify(&allow), classify(&deny));
    }

    fn shell_snapshot(home: &std::path::Path, rules: &str) -> Arc<crate::config::load::ConfigSnapshot> {
        std::fs::write(home.join(".darkmatter.yaml"), format!("permissions:\n  shell-commands: [{rules}]\n")).unwrap();
        let context = biscuit_file::FileResolutionContext::from_snapshot(
            home,
            Some(home.to_path_buf()),
            std::collections::HashMap::new(),
        );
        Arc::new(
            crate::config::load::ConfigSnapshot::load(&context, None, crate::config::load::ConfigLoadMode::Passive)
                .unwrap(),
        )
    }

    /// A shell result composed where a rule allowed its command never serves
    /// a request whose policy asks about it (or refuses every command).
    #[test]
    fn identities_include_the_configured_shell_commands() {
        let homes: Vec<_> = (0..4).map(|_| tempfile::tempdir().unwrap()).collect();
        let allow = fixed_opts().with_config_snapshot(shell_snapshot(homes[0].path(), "\"prefix ls\""));
        let exclude = fixed_opts().with_config_snapshot(shell_snapshot(homes[1].path(), "\"prefix ls\", \"!prefix ls\""));
        let invalid = fixed_opts().with_config_snapshot(shell_snapshot(homes[2].path(), "\"prefix\""));
        let none = fixed_opts().with_config_snapshot(shell_snapshot(homes[3].path(), ""));

        let fingerprints = [fp(&allow), fp(&exclude), fp(&invalid), fp(&none)];
        for (index, first) in fingerprints.iter().enumerate() {
            for second in &fingerprints[index + 1..] {
                assert_ne!(first, second);
            }
        }
        assert_eq!(fp(&none), fp(&fixed_opts()), "no rules decide as no snapshot does");
        let classify = |options: &ComposeOptions| options.classify_options(&neutral_context()).graph_value_fingerprint;
        assert_ne!(classify(&allow), classify(&exclude));
    }

    #[test]
    fn attaching_a_snapshot_aligns_a_shared_runtime_with_its_network_decision() {
        let home = tempfile::tempdir().unwrap();
        let shared_first = fixed_opts().with_shared_remote_fetch();
        assert_eq!(*shared_first.remote_fetch.as_ref().unwrap().network(), NetworkPermission::Deny);

        let aligned = shared_first.with_config_snapshot(network_snapshot(home.path(), "allow"));
        assert_eq!(*aligned.remote_fetch.as_ref().unwrap().network(), NetworkPermission::Allow);
        assert!(aligned.remote_reads_enabled());

        let kept = aligned.remote_fetch.clone().unwrap();
        let realigned = aligned.with_config_snapshot(network_snapshot(home.path(), "allow"));
        assert!(
            kept.weak_id().same_instance(&realigned.remote_fetch.unwrap().weak_id()),
            "an agreeing runtime is kept, so passes still share it"
        );
    }

    #[test]
    fn options_identity_clone_stable_with_shared_remote_fetch_runtime() {
        let opts = fixed_opts().with_shared_remote_fetch();
        // A clone shares the same runtime `Arc`, so identity is stable; a
        // separately built runtime would not be.
        assert_eq!(id(&opts), id(&opts.clone()));
        let other = fixed_opts().with_shared_remote_fetch();
        assert_ne!(id(&opts), id(&other));
    }

    /// Unlike the shared runtime above, the alias lookup record is a memo: two
    /// requests with separate records compose and cache identically.
    #[test]
    fn options_identity_ignores_the_alias_lookup_record() {
        let opts = fixed_opts();
        let other = fixed_opts();
        assert_eq!(id(&opts), id(&other));
        assert_eq!(fp(&opts), fp(&other));
    }

    #[test]
    fn options_identity_preflight_weak_does_not_extend_lifetime() {
        use super::super::super::preflight::PreflightGraphNode;

        // Own the preflight `Arc` externally so its strong count is observable
        // (the public `with_preflight_graph` builder wraps a private `Arc`).
        let preflight = Arc::new(PreflightGraphNode::default());
        let strong_before = Arc::strong_count(&preflight);
        let mut opts = fixed_opts();
        opts.preflight_graph = Some(Arc::clone(&preflight));
        let strong_with_opts = Arc::strong_count(&preflight);

        let captured = id(&opts);
        // Identity capture downgrades the preflight `Arc` → no new strong ref.
        assert_eq!(Arc::strong_count(&preflight), strong_with_opts);

        drop(opts);
        // The captured identity holds only a `Weak`, so releasing the owning
        // options returns the strong count to baseline — graph provenance never
        // pins the preflight instance alive.
        assert_eq!(Arc::strong_count(&preflight), strong_before);

        // The now-dead weak can never match a fresh preflight (fail-closed).
        let mut fresh = fixed_opts();
        fresh.preflight_graph = Some(Arc::new(PreflightGraphNode::default()));
        assert_ne!(captured, id(&fresh));
    }

    #[test]
    fn options_identity_rejects_dropped_then_recreated_remote_fetch() {
        let captured = {
            let opts = fixed_opts().with_shared_remote_fetch();
            id(&opts)
            // `opts`, the sole owner of the runtime, drops here — expiring the
            // captured weak identity handle.
        };
        // Allocator churn, then a fresh runtime with identical configuration.
        let _churn: Vec<Box<[u8]>> = (0..64).map(|_| vec![0u8; 128].into_boxed_slice()).collect();
        let fresh = fixed_opts().with_shared_remote_fetch();
        // A fresh runtime built after the build-time one dropped can never match
        // the expired handle, exercising the drop path the two-live-instances
        // test does not.
        assert_ne!(captured, id(&fresh));
    }

    #[test]
    fn cache_fingerprint_shares_classification_and_matches_options_hash() {
        // Value-equivalent options (unordered-set order aside) share the cache
        // fingerprint, and the fingerprint is exactly what `options_hash`
        // delegates to.
        let a = ComposeOptions::new().with_exclude_keys(["x", "y"]);
        let b = ComposeOptions::new().with_exclude_keys(["y", "x"]);
        // `exclude_keys` is not part of the cache fingerprint, so both match.
        assert_eq!(fp(&a), fp(&b));
        assert_eq!(fp(&a), super::super::super::cache::hashing::options_hash(&req(a)));
    }

    /// The cached-default fast path must be a pure speedup: an identical schema
    /// supplied by hand (marker cleared, uncached arm) must fingerprint exactly
    /// as the marked default does. If `with_darkmatter_baseline_schema` ever
    /// stops assigning the shipped baseline and its shared definitions, the
    /// marker would start lying about which schema is encoded and this fails.
    #[test]
    fn default_baseline_fast_path_fingerprints_as_the_uncached_schema() {
        let (schema, definitions) = crate::markdown::schemas::darkmatter_shared_baseline();
        let marked = fixed_opts().with_darkmatter_baseline_schema();
        let by_hand = fixed_opts().with_baseline_schema_and_definitions(schema.clone(), Arc::clone(definitions));

        assert!(marked.baseline_is_darkmatter_default);
        assert!(!by_hand.baseline_is_darkmatter_default);

        // The marker itself is encoded into the graph identity, so only the
        // cache fingerprint (which omits it) can compare the schema encoding.
        assert_eq!(
            fp(&marked),
            fp(&by_hand),
            "cached default encoding must equal the freshly converted one"
        );
        assert_eq!(
            baseline_canonical_json(schema, definitions, true),
            baseline_canonical_json(schema, definitions, false),
            "cached and uncached arms must produce identical canonical bytes"
        );
    }

    /// A non-default baseline must not collide with the cached default.
    #[test]
    fn non_default_baseline_does_not_read_the_default_cache() {
        let default = fixed_opts().with_darkmatter_baseline_schema();
        let custom = fixed_opts().with_baseline_schema(
            simplified_schema::parse_yaml_schema(
                &serde_yaml_ng::from_str::<serde_yaml_ng::Value>("zzz_probe: string").unwrap(),
            )
            .unwrap(),
        );
        assert_ne!(fp(&default), fp(&custom));
    }
}
