//! Core types for composition workflows.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposePerfReport, ComposeWarning};
use darkmatter::markdown::hash::ComputedHash;

use super::launch_workspace::LaunchWorkspaceContext;
use super::lifecycle::LifecycleConfig;
use crate::diagnostics::DiagnosticSnapshot;
use crate::harness::shell::CachedApprovalDecision;
use darkmatter::markdown::compose::shell_expansion::template::{ApprovalKey, ShellPreApprovals};
use crate::provider::Provider;

/// Shared approval cache that can be reused across composition runs
/// (e.g. steps of one sequence) so that previously approved commands
/// do not prompt again. Keys are tagged with their execution mode and
/// policy root.
pub type SharedApprovalCache = Arc<Mutex<HashMap<ApprovalKey, CachedApprovalDecision>>>;

/// Which composition mode to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositionMode {
    /// Use the frontmatter `prompt` property as input; replace body with output.
    InlineFrontmatterPrompt,
    /// Compose the full document and send as prompt; no file mutation.
    ChainedDocument,
}

/// A resolved and loaded composition source document.
#[derive(Debug, Clone)]
pub struct ResolvedCompositionSource {
    /// The original file reference string.
    pub original_ref: String,
    /// The resolved absolute path.
    pub resolved_path: PathBuf,
    /// The original on-disk document text.
    pub original_text: String,
    /// The parsed Markdown document.
    pub markdown: Markdown,
}

/// Validated loop configuration parsed from a prompt's `loop` frontmatter.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopConfig {
    /// The condition that decides whether loop execution continues.
    pub condition: LoopCondition,
    /// Actions applied to frontmatter after each completed iteration.
    pub actions: Vec<LoopAction>,
    /// The authored positive iteration cap, once known.
    ///
    /// `None` while [`Self::max_template`] still waits for resolution, and
    /// when `max` is absent.
    pub max_iterations: Option<usize>,
    /// A templated `max` (`"{{ cap }}"`) as authored, awaiting its one
    /// resolution before the loop starts
    /// ([`super::looping::resolve_templated_loop_max`]). The engine refuses a
    /// configuration that still carries one, so an unresolved cap never falls
    /// back to the default.
    pub max_template: Option<String>,
    /// Optional per-document policy for what to do when a completed iteration
    /// reports a provider rate-limit signal. `None` falls back to
    /// [`OnRateLimit::Pause`]. Accepted only on a [`LoopOwner::Document`]
    /// loop.
    pub on_rate_limit: Option<OnRateLimit>,
}

/// The primitive that owns a `loop:` block.
///
/// The owner decides which keys the block accepts: `on_rate_limit` reads a
/// provider's rate-limit signal, so only a document loop has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopOwner {
    /// A Markdown document's frontmatter `loop:`.
    Document,
    /// A group object's `loop:`, beside `tasks:`.
    Group,
    /// A sequence document's root `loop:` or an inline nested sequence's task
    /// entry `loop:`.
    Sequence,
}

impl LoopOwner {
    /// The owner's name as diagnostics spell it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Group => "group",
            Self::Sequence => "sequence",
        }
    }
}

impl fmt::Display for LoopOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where a `loop:` block was authored: its file and the authored path of the
/// block itself (`loop` at a document or sequence root, `tasks[2].loop` on a
/// task entry). Every loop configuration error names both, and key paths in
/// its message are rooted at `property`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopLocation {
    /// The file that holds the block.
    pub source_path: PathBuf,
    /// The authored path of the `loop:` block.
    pub property: String,
}

impl LoopLocation {
    /// The `loop:` block at the root of `source_path`'s frontmatter.
    pub fn document_root(source_path: impl Into<PathBuf>) -> Self {
        Self {
            source_path: source_path.into(),
            property: "loop".to_string(),
        }
    }

    /// The authored path of `key` inside this block (`tasks[2].loop.max`).
    pub fn key(&self, key: &str) -> String {
        format!("{}.{key}", self.property)
    }
}

/// Policy for how the loop engine reacts to a rate-limit signal observed on
/// a completed iteration.
///
/// The signal is read from [`crate::stream::summary::RateLimitInfo`] when
/// `is_throttled == Some(true)`. The policy is resolved from
/// `LoopExecutionOptions.on_rate_limit` (CLI) > `LoopConfig.on_rate_limit`
/// (frontmatter) > [`OnRateLimit::Pause`] (default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnRateLimit {
    /// Sleep until `reset_at` + a small safety margin, then proceed to the
    /// next iteration. If `reset_at` is missing or already past, behave as
    /// [`OnRateLimit::Abort`] (no unbounded sleep).
    #[default]
    Pause,
    /// Halt the loop with a structured [`super::error::CompositionError::LoopRateLimited`].
    Abort,
    /// Proceed to the next iteration without pausing. Reserved for soft
    /// per-request limits that won't recur; not recommended.
    Continue,
}

impl OnRateLimit {
    /// Parse from the frontmatter string form.
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "pause" => Ok(Self::Pause),
            "abort" => Ok(Self::Abort),
            "continue" => Ok(Self::Continue),
            other => Err(format!(
                "must be one of `pause`, `abort`, `continue`, got `{other}`"
            )),
        }
    }

    /// Return the canonical string form (matches the frontmatter accepted form).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Abort => "abort",
            Self::Continue => "continue",
        }
    }
}

/// A loop condition. `while` continues while truthy; `until` continues until truthy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopCondition {
    /// Continue while this expression evaluates to true.
    While(String),
    /// Continue until this expression evaluates to true.
    Until(String),
}

/// A frontmatter mutation action executed between loop iterations.
#[derive(Debug, Clone, PartialEq)]
pub enum LoopAction {
    /// Increment a numeric property by one.
    Increment(String),
    /// Decrement a numeric property by one.
    Decrement(String),
    /// Set a property to the provided value.
    Set {
        /// Frontmatter property to update.
        prop: String,
        /// New value.
        value: serde_json::Value,
    },
    /// Append a value to a property.
    Append {
        /// Frontmatter property to update.
        prop: String,
        /// Value to append.
        value: serde_json::Value,
    },
    /// Prepend a value to a property.
    Prepend {
        /// Frontmatter property to update.
        prop: String,
        /// Value to prepend.
        value: serde_json::Value,
    },
    /// Shallow-merge an object into a property.
    Merge {
        /// Frontmatter property to update.
        prop: String,
        /// Object value to merge.
        value: serde_json::Value,
    },
}

impl LoopAction {
    /// The top-level property the action writes.
    pub fn property(&self) -> &str {
        match self {
            Self::Increment(prop) | Self::Decrement(prop) => prop,
            Self::Set { prop, .. } | Self::Append { prop, .. } | Self::Prepend { prop, .. } | Self::Merge { prop, .. } => prop,
        }
    }
}

/// The members of the `loop` global, the values each loop iteration exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientVariable {
    /// 1-based loop iteration number (`loop.count`).
    Iteration,
    /// Whether the current iteration is the first (`loop.is_first`).
    IsFirst,
    /// Whether the current iteration is expected to be the last (`loop.is_last`).
    IsLast,
    /// Captured output from the previous iteration (`loop.last_output`).
    LastOutput,
    /// Exit code from the previous iteration (`loop.last_exit_code`).
    LastExitCode,
}

impl AmbientVariable {
    /// Every member, in the order the `loop` object lists them.
    pub const ALL: [Self; 5] = [
        Self::Iteration,
        Self::IsFirst,
        Self::IsLast,
        Self::LastOutput,
        Self::LastExitCode,
    ];

    /// The root every member is read through.
    pub const ROOT: &str = super::reserved::LOOP_ROOT;

    /// The member's name under [`Self::ROOT`].
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Iteration => "count",
            Self::IsFirst => "is_first",
            Self::IsLast => "is_last",
            Self::LastOutput => "last_output",
            Self::LastExitCode => "last_exit_code",
        }
    }
}

/// Why a particular provider was selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionReason {
    /// The caller explicitly specified the provider (wrapper subcommand).
    ExplicitProvider,
    /// The source document's `agent` frontmatter selected the provider.
    FrontmatterHint,
    /// The user's config favorite (`settings.linking.preference[0]`).
    ConfigFavorite,
    /// The user chose interactively.
    InteractiveChoice,
}

/// A provider selected for composition execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedProvider {
    /// The selected provider.
    pub provider: Provider,
    /// Why this provider was selected.
    pub reason: SelectionReason,
}

/// Whether the current session is interactive (TTY) or non-interactive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionMode {
    /// Interactive terminal session — picker may be shown.
    Tty,
    /// Non-interactive session — picker is forbidden; only resolving signals.
    NonTty,
}

impl fmt::Display for ResolutionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tty => write!(f, "TTY"),
            Self::NonTty => write!(f, "non-TTY"),
        }
    }
}

/// Why a composition session is interactive or non-interactive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionInteractivitySource {
    /// The `--no-interactive` CLI flag was provided.
    NoInteractiveFlag,
    /// The `-i` / `--interactive` CLI flag was provided.
    InteractiveFlag,
    /// The source document's `interactive` frontmatter property set the mode.
    Frontmatter,
    /// The default non-interactive session mode was used.
    Default,
}

impl fmt::Display for SessionInteractivitySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoInteractiveFlag => write!(f, "--no-interactive"),
            Self::InteractiveFlag => write!(f, "--interactive"),
            Self::Frontmatter => write!(f, "frontmatter"),
            Self::Default => write!(f, "default"),
        }
    }
}

/// Resolved interactivity for a composition session, including its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedSessionInteractivity {
    /// Whether the session should be interactive.
    pub value: bool,
    /// Why `value` was chosen.
    pub source: SessionInteractivitySource,
}

/// Snapshot of installed providers at command start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledProviderSnapshot {
    /// Providers that are installed and not excluded.
    pub runnable: Vec<Provider>,
    /// Providers explicitly excluded by `--exclude`.
    pub excluded: BTreeSet<Provider>,
    /// All installed providers (including excluded ones).
    pub all_installed: Vec<Provider>,
    /// Resolved binary paths for each installed provider.
    pub binary_paths: BTreeMap<Provider, PathBuf>,
}

impl InstalledProviderSnapshot {
    /// Return the resolved binary path for a provider, if known.
    pub fn binary_path(&self, provider: Provider) -> Option<&std::path::Path> {
        self.binary_paths.get(&provider).map(|p| p.as_path())
    }
}

/// Why a provider was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderResolutionReason {
    /// Explicit `--<provider>` CLI flag.
    ExplicitFlag,
    /// Single frontmatter `agent` value resolved directly.
    FrontmatterSingle,
    /// Frontmatter `agent` list resolved to first installed match.
    FrontmatterList,
    /// Configured favorite agent resolved directly.
    FavoriteAgent,
    /// User confirmed via interactive picker.
    InteractivePicker,
    /// User confirmed via sequence review screen.
    SequenceReview,
}

/// Why a model was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelResolutionReason {
    /// A model explicitly supplied by the caller.
    ExplicitCli,
    /// A task's explicit `with.model`.
    TaskWith,
    /// Provider-specific environment variable (e.g. `OPENCODE_MODEL`).
    ProviderEnv(&'static str),
    /// Generic `MODEL` environment variable.
    GenericEnv,
    /// Single frontmatter `model` value, forwarded as declared.
    FrontmatterSingle,
    /// Frontmatter `model` list resolved to its first catalog-recognized
    /// entry, else its first entry.
    FrontmatterList,
    /// A data fallback or a schema default.
    DefaultValue,
    /// The provider's configured default and its native source.
    ConfiguredDefault(crate::provider::DefaultModelSource),
    /// Provider's built-in default (no explicit model chosen).
    ProviderDefault,
    /// User confirmed via sequence review screen.
    SequenceReview,
}

impl ModelResolutionReason {
    /// The native configuration source, when the provider's default was selected.
    pub fn configured_source(&self) -> Option<&crate::provider::DefaultModelSource> {
        match self {
            Self::ConfiguredDefault(source) => Some(source),
            _ => None,
        }
    }

    /// Human-readable selection provenance.
    pub fn provenance(&self) -> String {
        match self {
            Self::ExplicitCli => "Tier 1, caller input".into(),
            Self::TaskWith => "Tier 1, with.model".into(),
            Self::ProviderEnv(var) => format!("Tier 2, ${var}"),
            Self::GenericEnv => "Tier 3, $MODEL".into(),
            Self::FrontmatterSingle | Self::FrontmatterList => "Tier 4, frontmatter".into(),
            Self::DefaultValue => "Tier 5, default value".into(),
            Self::ConfiguredDefault(source) => format!("Tier 6, {source}"),
            Self::ProviderDefault => "provider default".into(),
            Self::SequenceReview => "sequence review".into(),
        }
    }
}

/// Fully resolved provider and model for a composition run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedExecutionTarget {
    /// The selected provider.
    pub provider: Provider,
    /// Why this provider was selected.
    pub provider_reason: ProviderResolutionReason,
    /// The selected model, if any (`None` means use provider default).
    pub model: Option<String>,
    /// Why this model was selected.
    pub model_reason: ModelResolutionReason,
}

/// What influenced a picker's default or ordering for a given option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerInfluence {
    /// This option matches a singular frontmatter `agent` hint.
    FrontmatterSingle,
    /// This option appears in a list-valued frontmatter `agent` hint.
    FrontmatterList,
    /// This option matches the configured favorite agent.
    FavoriteAgent,
}

/// One row in the provider picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderPickerOption {
    /// The provider for this row.
    pub provider: Provider,
    /// What signal caused this provider to be ranked here, if any.
    pub rank_reason: Option<PickerInfluence>,
}

/// A plan for showing the one-shot provider picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderPickerPlan {
    /// Options in display order (installed providers, reordered by frontmatter).
    pub options: Vec<ProviderPickerOption>,
    /// Index of the initially-highlighted option.
    pub default_index: usize,
}

/// One row of the sequence review: a provider-launching task.
///
/// Shell and side-effect tasks launch no provider and have no draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceStepDraft {
    /// Zero-based index of the task's root step in the whole sequence, which
    /// labels the row. Several tasks of one step share it, so reviewed choices
    /// are mapped back by row order, never by this index or by name.
    pub step_index: usize,
    /// Display name for the step.
    pub step_name: String,
    /// Provider picker plan for this step.
    pub provider_plan: ProviderPickerPlan,
    /// Proposed model for this step (may be `None`).
    pub proposed_model: Option<String>,
    /// Why the proposed model was chosen.
    pub model_reason: ModelResolutionReason,
    /// Whether the provider is locked by an explicit CLI flag.
    pub provider_locked: bool,
    /// Whether the model is locked by an explicit CLI flag.
    pub model_locked: bool,
    /// The provisional provider: the explicit flag, the auto-selected agent,
    /// or the picker plan's default. `None` when the plan has no options.
    pub resolved_provider: Option<Provider>,
    /// Set for a row that is shown but never edited, because the task already
    /// names its provider: the text its provider cell shows (`Codex`,
    /// `decided at launch`). The review returns no target for such a row.
    pub read_only: Option<String>,
}

/// A typed hint for which agent(s) to use, parsed from frontmatter `agent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentHint {
    /// A single provider.
    Single(Provider),
    /// An ordered list of providers (author preference order).
    List(Vec<Provider>),
}

/// Classified outcome of resolving a frontmatter `agent` value against the
/// known provider catalog and the installed-provider snapshot.
///
/// This is the data model for both the dry-run check and the live execution
/// path: every variant corresponds to a specific user-facing
/// message and a specific TTY/no-TTY behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentResolutionState {
    /// No `agent` hint was provided by the caller or the document.
    NoAgent,
    /// A single valid, installed provider was selected.
    Selected {
        /// The provider that will run the composition.
        provider: Provider,
    },
    /// A single value was given but it does not match any known provider.
    SingleInvalid {
        /// The invalid value exactly as it appeared in frontmatter.
        hint: String,
    },
    /// A single known provider was requested but is not installed on this host.
    SingleNotInstalled {
        /// The requested provider.
        provider: Provider,
    },
    /// A list-valued hint resolved to two or more installed providers.
    ListMultipleInstalled {
        /// Installed providers from the suggestion list, in declaration order.
        installed: Vec<Provider>,
        /// Known-but-not-installed providers from the list, in declaration order.
        not_installed: Vec<Provider>,
        /// Values that did not match the provider catalog, in declaration order.
        invalid: Vec<String>,
    },
    /// A list-valued hint resolved to exactly one installed provider.
    ListOneInstalled {
        /// The single installed provider that will be auto-selected.
        selected: Provider,
        /// Known-but-not-installed providers from the list, in declaration order.
        not_installed: Vec<Provider>,
        /// Values that did not match the provider catalog, in declaration order.
        invalid: Vec<String>,
    },
    /// A list-valued hint resolved to zero installed providers (all invalid,
    /// all not-installed, or a mix with nothing runnable).
    ZeroInstalledList {
        /// Known-but-not-installed providers from the list, in declaration order.
        not_installed: Vec<Provider>,
        /// Values that did not match the provider catalog, in declaration order.
        invalid: Vec<String>,
    },
}

/// A typed hint for which model(s) to use, parsed from frontmatter `model`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelHint {
    /// A single model identifier.
    Single(String),
    /// An ordered list of model identifiers (author preference order).
    List(Vec<String>),
}

/// The source of a model hint in effective frontmatter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModelInput {
    /// A CLI input or a caller's explicit value.
    Caller,
    /// An explicit task input.
    With,
    /// A defined document or runtime value.
    #[default]
    Defined,
    /// A data or schema fallback.
    Default,
}

/// Typed selection hints parsed from effective frontmatter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EffectiveSelectionHints {
    /// Parsed `agent` frontmatter property.
    pub agent: Option<AgentHint>,
    /// Parsed `model` frontmatter property.
    pub model: Option<ModelHint>,
    /// Provenance of a model when it came from outside the document.
    pub model_input: ModelInput,
    /// Parsed `interactive` frontmatter property.
    ///
    /// `None` means absent or explicitly `null`, preserving today's default
    /// non-interactive behavior.
    pub interactive: Option<bool>,
    /// Provider permission bypass requested by this document.
    pub yolo: Option<bool>,
    /// `agent` strings that did not match the known provider catalog.
    ///
    /// Kept separate from [`Self::agent`] so existing resolution code can
    /// continue to operate on valid providers only while the new rendering
    /// and live-path code surfaces invalid values as styled non-fatal state.
    pub agent_invalid: Vec<String>,
    /// Whether the source `agent` frontmatter value was an array.
    ///
    /// Preserved independently of [`Self::agent`] because a list whose only
    /// entries are invalid produces `agent: None`, which would otherwise be
    /// indistinguishable from a single invalid scalar. Classification needs
    /// this to route a single-entry all-invalid list to the zero-installed
    /// list state rather than the single-invalid state.
    pub agent_was_list: bool,
}

impl EffectiveSelectionHints {
    /// Whether the parsed `agent` is a hint: a provider or an invalid name.
    /// An absent, null, or empty-list `agent` is not.
    #[must_use]
    pub fn names_agent(&self) -> bool {
        self.agent.is_some() || !self.agent_invalid.is_empty()
    }

    /// Explicit CLI/environment intent wins over the document's default.
    pub fn yolo_enabled(&self, cli_yolo: bool) -> bool {
        cli_yolo || self.yolo.unwrap_or(false)
    }
}

/// A prompt's evaluated `retry.with` as the retried attempt receives it.
///
/// It is layered over the document for the reads of exactly one attempt and
/// is never the document's live state: a document the attempt calls inherits
/// nothing from it. A relative file value resolves from the file that
/// authored the `retry`, so each value keeps that file's context. A `null`
/// value clears the key for the attempt and carries no origin.
///
/// Preparation ranks it above the inputs the document was called with and
/// below an invocation setter ([`PrepareOptions`](super::PrepareOptions)).
#[derive(Clone, Default, PartialEq)]
pub struct RetryOverlay {
    values: indexmap::IndexMap<String, serde_json::Value>,
    origins: BTreeMap<String, biscuit_file::FileResolutionContext>,
    files: darkmatter::markdown::compose::FileValueBindings,
}

impl fmt::Debug for RetryOverlay {
    /// Names the properties, never the values: an overlay may carry secrets.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.values.keys()).finish()
    }
}

impl RetryOverlay {
    /// `values`, every one authored in the file `origin` resolves from.
    pub fn new(
        values: indexmap::IndexMap<String, serde_json::Value>,
        origin: &biscuit_file::FileResolutionContext,
    ) -> Self {
        let origins = values
            .iter()
            .filter(|(_, value)| !value.is_null())
            .map(|(key, _)| (key.clone(), origin.clone()))
            .collect();
        Self { values, origins, files: Default::default() }
    }

    /// This overlay with `files`, keyed from its root, as the files its
    /// values copied whole (`retry: { with: { spec: "{{ spec }}" } }`): the
    /// fresh read keeps each selected entry.
    #[must_use]
    pub fn with_file_values(mut self, files: darkmatter::markdown::compose::FileValueBindings) -> Self {
        self.files = files;
        self
    }

    /// Who supplied `key`'s value, as a finding about the value names it.
    /// `None` for a key the overlay does not set.
    pub fn supplier(&self, key: &str) -> Option<darkmatter::markdown::compose::Supplier> {
        self.values.get(key)?;
        Some(darkmatter::markdown::compose::Supplier::lifecycle_action("retry", key))
    }

    #[allow(missing_docs)]
    pub fn values(&self) -> &indexmap::IndexMap<String, serde_json::Value> {
        &self.values
    }

    #[allow(missing_docs)]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// `key`'s non-null value paired with the context of the file that
    /// authored it, as the caller-input record Darkmatter materializes a file
    /// value by.
    pub fn input_record(&self, key: &str) -> Option<darkmatter::markdown::compose::CallerInputRecord> {
        let origin = self.origins.get(key)?;
        let files = self.files.select(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.to_string())]);
        Some(darkmatter::markdown::compose::CallerInputRecord::new(self.values.get(key)?.clone(), origin.clone()).with_file_values(files))
    }
}

/// The caller's input layers, reapplied at every canonical preparation of
/// every document in one invocation.
///
/// These are invocation-scoped, not document-scoped: the caller stays
/// authoritative at every document, so a proxy target, a retry, and a loop
/// refresh all prepare with the same layers the caller supplied. Drop them and
/// a re-prepared document loses the `--set` params, the launch-area file-ref
/// anchor, and the approved shell set — so a `$schema`-bearing proxy target
/// validates against inputs it was never handed.
///
/// This is an **input** of the canonical preparation service
/// ([`prepare_document`][super::prepare_document]), and only these four layers.
/// A source-specific value does not belong here: it belongs to the prepared
/// document, which is rebuilt per target.
#[derive(Clone)]
pub struct CallerInputLayers {
    /// Frontmatter `--set` overrides (JSON object) the caller supplied.
    pub set_overrides: Option<serde_json::Value>,
    /// Top-level keys of [`set_overrides`](Self::set_overrides) that are data
    /// (see [`PrepareOptions::data_override_keys`][super::PrepareOptions]).
    pub data_override_keys: std::collections::BTreeSet<String>,
    /// Who supplied keys of [`set_overrides`](Self::set_overrides)
    /// (see [`PrepareOptions::value_suppliers`][super::PrepareOptions]).
    pub value_suppliers: std::collections::BTreeMap<String, darkmatter::markdown::compose::Supplier>,
    /// Complete lexical sequence root, carried outside frontmatter.
    pub sequence_binding: Option<serde_json::Value>,
    /// The files values of [`set_overrides`](Self::set_overrides) copied
    /// whole ([`PrepareOptions::override_files`][super::PrepareOptions]).
    pub override_files: darkmatter::markdown::compose::FileValueBindings,
    /// Immutable raw caller overrides paired with their launch-time origins.
    pub caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    /// The sender's live state, merged beneath the receiving document's own
    /// frontmatter ([`PrepareOptions::inherited`][super::PrepareOptions]).
    pub inherited: Option<InheritedInputs>,
    /// The tier of each key of [`set_overrides`](Self::set_overrides)
    /// ([`PrepareOptions::value_tiers`][super::PrepareOptions]).
    pub value_tiers: BTreeMap<String, darkmatter::markdown::compose::SourceTier>,
    /// The invocation's setters as the command captured them, when these
    /// layers also hold values written since (a runtime write shares
    /// [`set_overrides`](Self::set_overrides) with the setter it replaced for
    /// this document). Every document these layers' holder calls takes its
    /// setters from here.
    pub invocation: Option<super::InvocationInputLayers>,
    /// Fallback data paired with the files that supplied it.
    pub data_defaults: darkmatter::markdown::compose::CallerInputRecords,
    /// Launch-area directory that anchors caller-supplied file references.
    pub file_ref_fallback_dir: Option<PathBuf>,
    /// The request's file-resolution context, captured before the first
    /// source is resolved.
    pub file_resolution_context: biscuit_file::FileResolutionContext,
    /// Shell commands approved so far in this invocation: resolved bytes and
    /// template shapes.
    ///
    /// Grows as a fresh document's own pre-flight approves its own commands
    /// (see [`add_approved_commands`][Self::add_approved_commands]); an
    /// already-approved command or shape never re-prompts.
    pub pre_approved_commands: Option<ShellPreApprovals>,
    /// Composition env overrides (e.g. `AGENT`, `MODEL`, `YOLO`) injected into
    /// the [`ComposeContext`][darkmatter::markdown::compose::ComposeContext] for
    /// the run.
    ///
    /// The environment also provides the legacy defaults for `ctx.agent`
    /// and `ctx.model`. Preparation can supply an explicit model identity
    /// through its context.
    pub env_overrides: BTreeMap<String, String>,
    /// The `loop` global of the loop iteration these layers prepare
    /// ([`PrepareOptions::loop_values`][super::PrepareOptions]).
    ///
    /// Not caller input: carried here so every re-preparation of one
    /// iteration (stabilized reread, retry, resume) composes with the same
    /// values. A `proxy` target is not an iteration and clears it.
    pub loop_values: Option<super::looping::LoopAmbient>,
}

/// [`CallerInputLayers::folded_values`] over the layers' parts.
pub(crate) fn fold_child_values(
    authored: Option<&serde_json::Map<String, serde_json::Value>>,
    inherited: Option<&InheritedInputs>,
    supplied: Option<&serde_json::Map<String, serde_json::Value>>,
    fallbacks: &darkmatter::markdown::compose::CallerInputRecords,
) -> serde_json::Map<String, serde_json::Value> {
    use serde_json::Value;
    let child = Value::Object(authored.cloned().unwrap_or_default());
    let mut values = match inherited {
        Some(inherited) => match darkmatter::markdown::compose::inherit_beneath(&child, &Value::Object(inherited.values.as_ref().clone())) {
            Value::Object(values) => values,
            _ => unreachable!("two mappings merge into a mapping"),
        },
        None => authored.cloned().unwrap_or_default(),
    };
    values.extend(supplied.into_iter().flatten().map(|(key, value)| (key.clone(), value.clone())));
    for (key, fallback) in fallbacks {
        if values.get(key).is_none_or(Value::is_null) {
            values.insert(key.clone(), fallback.raw().clone());
        }
    }
    values
}

/// A sender's live values with the source of each, as a child inherits them.
#[derive(Clone, PartialEq)]
pub struct InheritedInputs {
    /// The values, in the sender's key order.
    pub values: std::sync::Arc<serde_json::Map<String, serde_json::Value>>,
    /// Who wrote each value and where, by path.
    pub sources: std::sync::Arc<darkmatter::markdown::compose::ValueSources>,
    /// The files the values are bound to, keyed from the frontmatter root:
    /// the entries the sender's own preparation or writes selected, which a
    /// receiving document keeps rather than looking each spelling up again.
    pub files: std::sync::Arc<darkmatter::markdown::compose::FileValueBindings>,
}

impl fmt::Debug for InheritedInputs {
    /// Names the properties, never the values: inherited state may carry
    /// secrets.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.values.keys()).finish()
    }
}

impl fmt::Debug for CallerInputLayers {
    /// Names the properties of every value-bearing layer, never the values:
    /// a supplied value may be a secret, and a supplier's phrase can quote
    /// one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys = |value: Option<&serde_json::Value>| -> Vec<String> {
            value.and_then(serde_json::Value::as_object).into_iter().flat_map(|map| map.keys().cloned()).collect()
        };
        f.debug_struct("CallerInputLayers")
            .field("set_overrides", &keys(self.set_overrides.as_ref()))
            .field("data_override_keys", &self.data_override_keys)
            .field("value_tiers", &self.value_tiers)
            .field("sequence_binding", &self.sequence_binding.is_some())
            .field("caller_input_records", &self.caller_input_records.keys().collect::<Vec<_>>())
            .field("inherited", &self.inherited)
            .field("invocation", &self.invocation)
            .field("data_defaults", &self.data_defaults.keys().collect::<Vec<_>>())
            .field("file_ref_fallback_dir", &self.file_ref_fallback_dir)
            .field("pre_approved_commands", &self.pre_approved_commands.is_some())
            .field("env_overrides", &self.env_overrides.keys().collect::<Vec<_>>())
            .field("loop_values", &self.loop_values.is_some())
            .finish_non_exhaustive()
    }
}

impl CallerInputLayers {
    /// Empty layers resolving through `file_resolution_context`.
    pub fn new(file_resolution_context: biscuit_file::FileResolutionContext) -> Self {
        Self {
            set_overrides: None,
            data_override_keys: Default::default(),
            value_suppliers: Default::default(),
            sequence_binding: None,
            override_files: Default::default(),
            caller_input_records: Default::default(),
            inherited: None,
            value_tiers: Default::default(),
            invocation: None,
            data_defaults: Default::default(),
            file_ref_fallback_dir: None,
            file_resolution_context,
            pre_approved_commands: None,
            env_overrides: BTreeMap::new(),
            loop_values: None,
        }
    }

    /// Capture explicit caller overrides without materializing or re-anchoring
    /// their raw values. `origin` is the request context they were supplied
    /// in, and becomes the layers' context.
    pub fn from_caller_overrides(
        set_overrides: Option<serde_json::Value>,
        origin: biscuit_file::FileResolutionContext,
    ) -> Self {
        let caller_input_records = set_overrides
            .as_ref()
            .and_then(serde_json::Value::as_object)
            .map(|values| {
                values
                    .iter()
                    .map(|(property, raw)| {
                        (
                            property.clone(),
                            darkmatter::markdown::compose::CallerInputRecord::new(
                                raw.clone(),
                                origin.clone(),
                            ).explicit(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            set_overrides,
            caller_input_records,
            ..Self::new(origin)
        }
    }

    /// The layers `options` carries, retained so a later canonical preparation
    /// reapplies exactly them.
    pub fn from_options(options: &super::PrepareOptions) -> Self {
        Self {
            set_overrides: options.set_overrides.clone(),
            data_override_keys: options.data_override_keys.clone(),
            value_suppliers: options.value_suppliers.clone(),
            sequence_binding: options.sequence_binding.clone(),
            override_files: options.override_files.clone(),
            caller_input_records: options.caller_input_records.clone(),
            inherited: options.inherited.clone(),
            value_tiers: options.value_tiers.clone(),
            // Options carry each setter named by its tier, which is enough
            // to recover the invocation.
            invocation: None,
            data_defaults: options.data_defaults.clone(),
            file_ref_fallback_dir: options.file_ref_fallback_dir.clone(),
            file_resolution_context: options.file_resolution_context.clone(),
            pre_approved_commands: options.pre_approved_commands.clone(),
            env_overrides: options.env_overrides.clone(),
            loop_values: options.loop_values.clone(),
        }
    }

    /// The top-level keys the caller's layers supply, whose values the
    /// document did not write.
    pub fn supplied_keys(&self) -> std::collections::BTreeSet<String> {
        let layered = self.set_overrides.as_ref().and_then(serde_json::Value::as_object);
        layered.into_iter().flat_map(|layered| layered.keys().cloned()).collect()
    }

    /// The overrides with the origin of each key.
    pub fn layered_overrides(&self) -> super::LayeredOverrides {
        super::LayeredOverrides::from_parts(self.set_overrides.as_ref(), &self.data_override_keys)
            .with_suppliers(&self.value_suppliers)
            .with_sequence_value(self.sequence_binding.clone())
            .with_files(self.override_files.clone())
    }

    /// The values a document called with these layers holds before it runs,
    /// by top-level key: `authored` (its own frontmatter, absent for an
    /// inline list) over the inherited state, under the call's inputs and the
    /// invocation's setters, with a fallback filling each key still unset.
    ///
    /// A list with no frontmatter has no schema to resolve a setter's raw
    /// value, and it is its sender's own lexical scope: for a key the sender
    /// holds, it reads the sender's value, which the sender's preparation
    /// already resolved from that setter.
    ///
    /// A reader that needs a child's values without composing it. The merge
    /// is Darkmatter's; composition applies the same one.
    pub fn folded_values(&self, authored: Option<&serde_json::Map<String, serde_json::Value>>) -> serde_json::Map<String, serde_json::Value> {
        let supplied = self.set_overrides.as_ref().and_then(serde_json::Value::as_object);
        let held = self.inherited.as_ref().filter(|_| authored.is_none());
        let lexical: Option<serde_json::Map<String, serde_json::Value>> = held.zip(supplied).map(|(held, supplied)| {
            supplied.iter()
                .filter(|(key, _)| {
                    self.value_tiers.get(*key) != Some(&darkmatter::markdown::compose::SourceTier::Invocation)
                        || !held.values.contains_key(*key)
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        });
        fold_child_values(authored, self.inherited.as_ref(), lexical.as_ref().or(supplied), &self.data_defaults)
    }

    /// The files bound to [`Self::folded_values`]`(None)`, keyed from the
    /// frontmatter root: each value keeps the binding of the layer it won
    /// from, so a list with no frontmatter of its own reads the entries its
    /// sender, the call, or a fallback selected.
    pub fn folded_files(&self) -> darkmatter::markdown::compose::FileValueBindings {
        use darkmatter::markdown::compose::ValuePathSegment;
        let mut files = self.inherited.as_ref().map(|inherited| inherited.files.as_ref().clone()).unwrap_or_default();
        let held = self.inherited.as_ref();
        let supplied = self.set_overrides.as_ref().and_then(serde_json::Value::as_object);
        for key in supplied.into_iter().flatten().map(|(key, _)| key) {
            let lexical = held.is_some_and(|held| held.values.contains_key(key))
                && self.value_tiers.get(key) == Some(&darkmatter::markdown::compose::SourceTier::Invocation);
            if lexical {
                continue;
            }
            let path = [ValuePathSegment::Key(key.clone())];
            let mut bound = self.override_files.select(&path);
            if bound.is_empty() {
                bound = self.caller_input_records.get(key).map(|record| record.file_values().clone()).unwrap_or_default();
            }
            files.replace(&path, bound);
        }
        let values = self.folded_values(None);
        for (key, fallback) in &self.data_defaults {
            let filled = values.get(key) == Some(fallback.raw())
                && !fallback.raw().is_null()
                && supplied.is_none_or(|supplied| !supplied.contains_key(key))
                && held.is_none_or(|held| held.values.get(key).is_none_or(serde_json::Value::is_null));
            if filled {
                files.replace(&[ValuePathSegment::Key(key.clone())], fallback.file_values().clone());
            }
        }
        files
    }

    /// Replace the overrides and their origins together.
    pub fn set_layered_overrides(&mut self, overrides: super::LayeredOverrides) {
        self.override_files = overrides.files().clone();
        self.sequence_binding = overrides.sequence_value().cloned();
        self.data_override_keys = overrides.data_keys().clone();
        self.value_suppliers = overrides.suppliers().clone();
        self.set_overrides = Some(overrides.to_value());
    }

    /// The layers the target of a handoff prepares with: `handed`, the inputs
    /// the handoff captured, resolving the target's own references through
    /// `target`. What belongs to the run rather than to a document carries
    /// over from these layers: the approved shell set, the composition
    /// environment, the launch-area anchor, and the lexical sequence
    /// position. The target is a fresh run, never a loop iteration.
    #[must_use]
    pub fn adopting(&self, handed: &Self, target: biscuit_file::FileResolutionContext) -> Self {
        Self {
            sequence_binding: self.sequence_binding.clone(),
            file_ref_fallback_dir: self.file_ref_fallback_dir.clone().or_else(|| handed.file_ref_fallback_dir.clone()),
            file_resolution_context: target,
            pre_approved_commands: self.pre_approved_commands.clone(),
            env_overrides: self.env_overrides.clone(),
            loop_values: None,
            ..handed.clone()
        }
    }

    /// These layers, built from a command's setter values, for a document a
    /// lifecycle `prep` called with `handed`: the caller's state and fallbacks
    /// sit beneath the document as the call captured them, and each value
    /// the call supplied keeps the tier and supplier it was captured with.
    #[must_use]
    pub fn called_with(mut self, handed: Option<&Self>) -> Self {
        let Some(handed) = handed else { return self };
        let supplied = self.supplied_keys();
        self.inherited.clone_from(&handed.inherited);
        self.data_defaults.clone_from(&handed.data_defaults);
        self.invocation.clone_from(&handed.invocation);
        for key in &supplied {
            if handed.data_override_keys.contains(key) {
                self.data_override_keys.insert(key.clone());
            }
            if let Some(supplier) = handed.value_suppliers.get(key) {
                self.value_suppliers.insert(key.clone(), supplier.clone());
            }
            if let Some(tier) = handed.value_tiers.get(key) {
                self.value_tiers.insert(key.clone(), *tier);
            }
        }
        self
    }

    /// Apply these layers onto `options` — the one assembly point every
    /// canonical preparation goes through.
    pub fn apply_to(&self, mut options: super::PrepareOptions) -> super::PrepareOptions {
        options.set_overrides = self.set_overrides.clone();
        options.data_override_keys = self.data_override_keys.clone();
        options.value_suppliers = self.value_suppliers.clone();
        options.sequence_binding = self.sequence_binding.clone();
        options.override_files = self.override_files.clone();
        options.caller_input_records = self.caller_input_records.clone();
        options.inherited = self.inherited.clone();
        options.value_tiers = self.value_tiers.clone();
        options.data_defaults = self.data_defaults.clone();
        options.file_ref_fallback_dir = self.file_ref_fallback_dir.clone();
        options.file_resolution_context = self.file_resolution_context.clone();
        options.pre_approved_commands = self.pre_approved_commands.clone();
        options.env_overrides = self.env_overrides.clone();
        options.loop_values = self.loop_values.clone();
        options
    }

    /// Fold approvals a document's own pre-flight just granted into the
    /// invocation-wide approved set.
    pub fn add_approved_commands(&mut self, commands: ShellPreApprovals) {
        if commands.is_empty() {
            return;
        }
        self.pre_approved_commands
            .get_or_insert_with(ShellPreApprovals::new)
            .extend(commands);
    }
}

/// A composition prepared with effective (composed) frontmatter.
///
/// This struct carries the full effective frontmatter after Darkmatter
/// composition. All downstream code (harness, MCP, provider selection)
/// must read from `effective_frontmatter`, never from raw source state.
#[derive(Debug, Clone)]
pub struct PreparedComposition {
    /// Which composition mode produced this.
    pub mode: CompositionMode,
    /// Why this document entered preparation — the row of the stage matrix
    /// this document's surrounding stages follow.
    ///
    /// Recorded by the canonical service so no downstream layer re-derives it.
    /// Preparing a document outside the service leaves this
    /// [`Direct`][super::DocumentEntryReason::Direct].
    pub entry: super::DocumentEntryReason,
    /// Whether this preparation withheld the document's schema verdict.
    ///
    /// `true` means the read ran before the document's own `initialize` (R4),
    /// so someone downstream still owes the stabilized reread that judges it.
    /// Nothing may treat such a preparation as validated.
    pub schema_verdict_deferred: bool,
    /// Resolved absolute path to the source file.
    pub resolved_path: PathBuf,
    /// Git repo root derived from the source document's location.
    ///
    /// Used for favorite-provider lookup, guardrails, MCP defaults,
    /// and harness path resolution. `None` when the source document
    /// is not inside a git repository.
    pub source_repo_root: Option<PathBuf>,
    /// The composed prompt text.
    pub prompt: String,
    /// Full frontmatter after Darkmatter composition.
    pub effective_frontmatter: serde_json::Value,
    /// Typed selection hints parsed from effective frontmatter.
    pub selection_hints: EffectiveSelectionHints,
    /// Closure plan for post-execution file updates.
    pub closure: CompositionClosurePlan,
    /// The document's `$schema`, resolved once at stabilized launch and
    /// retained for the completion verdict.
    ///
    /// `None` when the document declares no `$schema`, when the schema is raw
    /// JSON Schema with no SimplifiedSchema projection is still carried
    /// (`simplified: None`), or when a deferred-verdict read could not prepare
    /// it. Completion validation reuses this value passively: it never
    /// re-resolves the declaration, so a run cannot weaken its own contract by
    /// editing `$schema` mid-run.
    pub launch_schema: Option<LaunchSchema>,
    /// Parsed lifecycle stacks from effective frontmatter.
    pub lifecycle: LifecycleConfig,
    /// Darkmatter composition performance report, when enabled.
    pub compose_perf: Option<ComposePerfReport>,
    /// Optional schema properties whose effective value failed validation
    /// and were elided during prepare (pre-validation, drop-and-retry, or
    /// post-shell re-validation). The CLI renders one user-visible warning
    /// per entry so silently dropped values are surfaced before launch.
    pub dropped_optionals: Vec<super::error::DroppedOptional>,
    /// Non-fatal warnings emitted by Darkmatter during composition,
    /// including parser-aware `ctx.*` typo diagnostics.
    pub warnings: Vec<ComposeWarning>,
    /// The caller's input layers, retained so a later canonical preparation of
    /// this or a proxied document reapplies exactly them.
    pub input_layers: CallerInputLayers,
    /// The exact early-binding snapshot this document was composed against
    /// (R5).
    ///
    /// Body interpolation, effective frontmatter, lifecycle DM2 lookup,
    /// schema/file evaluation, and shell preflight all read this one snapshot.
    /// Storing it is what makes that checkable: a consumer that re-captured
    /// instead would silently answer `ctx.area` from wherever the process CWD
    /// had drifted to by the time it asked.
    pub compose_context: darkmatter::markdown::compose::ComposeContext,
    /// The files bound to [`Self::effective_frontmatter`]'s values, so an
    /// expression read outside composition (a sequence `template:`) reads the
    /// file each one selected, and names the caller's reference when it fails.
    pub file_values: darkmatter::markdown::compose::FileValueBindings,
    /// The source of each value of [`Self::effective_frontmatter`] the
    /// document did not write, as composition recorded where each winner was
    /// chosen: its tier, its supplier, and the file context it resolves in.
    pub value_winners: std::sync::Arc<darkmatter::markdown::compose::ValueSources>,
    /// The top-level keys this document never passes to a document it calls:
    /// those its effective schema, a registered trigger, or Darkmatter's
    /// baseline marks `isolated`.
    pub isolated_keys: std::sync::Arc<std::collections::BTreeSet<String>>,
    /// Claudine-local recorder that attributes work to this exact epoch.
    ///
    /// This remains outside Darkmatter's context value: it observes Claudine
    /// ownership and consumer wiring without adding runtime identity plumbing.
    pub document_epoch: Option<crate::invocation_context::DocumentEpoch>,
    /// The provider attempt this preparation composed for
    /// ([`PrepareOptions::attempt_pid`](super::PrepareOptions::attempt_pid)),
    /// handed on so the attempt's events and spawn share its cell.
    pub attempt_pid: Option<crate::invocation_context::AttemptPid>,
}

/// How the composition result should be applied after provider execution.
#[derive(Debug, Clone)]
pub enum CompositionClosurePlan {
    /// No file mutation; provider output goes to stdout.
    Direct,
    /// Rewrite the source file with the provider's body output.
    Inline(InlineClosurePlan),
}

/// The launch-resolved schema and its launch verdict, carried on a
/// [`PreparedComposition`] so completion never resolves the schema again.
#[derive(Clone)]
pub struct LaunchSchema {
    /// The effective schema resolved during stabilized launch preparation.
    pub effective: darkmatter::markdown::schemas::EffectiveSchema,
    /// What the verdict was judged for, which decides its phase
    /// ([`Self::phase`]): an agent prompt at `Launch`, where
    /// required-but-not-eager properties may still be absent, or a container
    /// by the unphased authoring contract.
    pub schema_use: super::schema::SchemaUse,
    /// The per-property launch status the preparation reached, in schema
    /// declaration order. `None` for a raw JSON Schema or a root union, whose
    /// property table is not modelled.
    pub report: Option<super::schema::SchemaStatusReport>,
    /// The launch placeholders the prompt verdict set aside: top-level keys
    /// whose document-authored `null` stands for a value a later actor
    /// supplies. Empty for a container.
    pub placeholders: std::collections::BTreeSet<String>,
}

impl LaunchSchema {
    /// The runtime phase the launch verdict was judged at.
    #[must_use]
    pub const fn phase(&self) -> Option<simplified_schema::SchemaPhase> {
        self.schema_use.phase()
    }
}

impl std::fmt::Debug for LaunchSchema {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaunchSchema")
            .field("schema_use", &self.schema_use)
            .field("simplified", &self.effective.simplified.is_some())
            .field("report", &self.report)
            .finish()
    }
}

/// State captured before inline composition for deterministic closure.
///
/// This is the inline guard: the document exactly as it stood when the active
/// document was invoked or adopted, plus the native absolute path the agent is
/// told to edit. Both travel with the prepared composition into runtime state.
#[derive(Debug, Clone)]
pub struct InlineClosurePlan {
    /// Native absolute path of the active document the agent edits. Identical
    /// to the delivered prompt header's path, so the closure and the agent
    /// cannot disagree about which file is the deliverable.
    pub document_path: PathBuf,
    /// The original on-disk document text (frontmatter + body).
    pub original_document_text: String,
    /// Full pre-run hash of the document, always [`MdHashKind::Simple`].
    ///
    /// Computed with `hash` and `last_updated` excluded via
    /// [`inline_hash_options`][crate::composition::closure::inline_hash_options],
    /// so the managed properties cannot influence the unchanged-body check.
    pub original_hash: ComputedHash,
}

/// The providers a run's attempts actually spawned, in order, shared by every
/// document the run executes (retries, resumes, and proxy targets included).
///
/// A run that spawned nothing (skipped, blocked, or failed before launch)
/// leaves it empty, so it never reports a provider it only planned.
#[derive(Debug, Clone, Default)]
pub struct LaunchLog(std::sync::Arc<std::sync::Mutex<Vec<Provider>>>);

impl LaunchLog {
    /// Record one spawned attempt.
    pub fn record(&self, provider: Provider) {
        self.0.lock().expect("launch log poisoned").push(provider);
    }

    /// Every spawned attempt's provider, in launch order.
    #[must_use]
    pub fn attempts(&self) -> Vec<Provider> {
        self.0.lock().expect("launch log poisoned").clone()
    }

    /// The final spawned attempt's provider.
    #[must_use]
    pub fn last(&self) -> Option<Provider> {
        self.0.lock().expect("launch log poisoned").last().copied()
    }
}

/// A fully-specified request to execute a composition through the
/// wrapper-grade pipeline.
#[derive(Debug, Clone)]
pub struct CompositionExecutionRequest {
    /// Which composition mode.
    pub mode: CompositionMode,
    /// The raw file reference string (for display/logging).
    pub file_ref: String,
    /// The prepared composition with effective frontmatter.
    pub prepared: PreparedComposition,
    /// Resolved provider and model, when pre-computed (e.g. by sequence
    /// review or non-TTY resolution). When `Some`, the executor skips
    /// resolution and uses this target directly.
    pub resolved_target: Option<ResolvedExecutionTarget>,
    /// Providers to exclude from automatic selection.
    pub excluded: BTreeSet<Provider>,
    /// CLI/environment YOLO intent; document defaults are resolved separately.
    pub yolo: bool,
    /// Preserve these env vars even when they match sensitive-name filters.
    pub include: Vec<String>,
    /// Parsed system prompt CLI args for the session.
    pub system_prompt_args: crate::system_prompt::SystemPromptArgs,
    /// Wall-clock timeout as a duration string (e.g. `30s`, `5m`, `2h`).
    /// Parsed by the composition executor. Only valid in non-interactive mode.
    pub timeout: Option<String>,
    /// Step-silence timeout as a duration string (e.g. `30s`, `5m`).
    ///
    /// Resets on every stream event; when silence exceeds this budget the
    /// child is killed with `TimedOut`. Ignored in capture and passthrough
    /// modes (warning emitted). `None` means no silence deadline is applied.
    pub step_timeout: Option<String>,
    /// OpenCode stalled-generation backstop budget as a duration string
    /// (e.g. `10m`). Honored only by the OpenCode bridge in structured-stream
    /// mode; provider-neutral so portable prompt files may carry it. `None`
    /// falls through to the built-in `10m` default during resolution; a `0s`
    /// literal disables the backstop.
    pub stall_timeout: Option<String>,
    /// OPERATION env var value for the composed session.
    pub operation: Option<String>,
    /// Enable provider-specific sandboxing.
    pub sandbox: bool,
    /// Use only repo-scoped resources via a provider overlay.
    pub repo: bool,
    /// Enable Claudine-managed MCP session composition.
    pub mcp: bool,
    /// Explicit MCP server IDs or aliases to activate.
    pub mcp_use: Vec<String>,
    /// Treat unresolved or ambiguous MCP tags as hard errors.
    pub strict: bool,
    /// Whether the provider session should be interactive (`-i`).
    pub session_interactive: bool,
    /// Why the session is interactive or non-interactive.
    pub session_interactive_source: SessionInteractivitySource,
    /// Show only header; suppress env details and info.
    pub quiet: bool,
    /// Suppress all preflight output.
    pub silent: bool,
    /// Extra environment variables to inject into both the composition
    /// context (used for preflight and prompt interpolation) and the
    /// spawned child process. Currently used by sequence execution to
    /// propagate `FAIL_FAST`.
    pub env_overrides: BTreeMap<String, String>,
    /// Optional shared shell-approval cache. When provided, harness
    /// shell preflight reuses previously approved commands from this
    /// cache instead of prompting again. Used by sequence execution to
    /// honour "allow once" for the whole run, not just one step.
    pub shared_approval_cache: Option<SharedApprovalCache>,
    /// Sequence invocation approvals; descendants may reuse membership but never extend it.
    pub closed_shell_approvals: Option<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    /// Whether this request is part of a sequence run. When `true`, the
    /// execution header shows a `Sequence` badge.
    pub sequence: bool,
    /// Pre-computed installed-provider snapshot, supplied by callers that
    /// already ran host detection during prep (e.g. `CompositionPrepContext`).
    /// When `Some`, the executor skips the `InstalledAiClients::new()` scan
    /// and uses this snapshot for both provider selection and binary path
    /// resolution.
    pub installed_snapshot: Option<InstalledProviderSnapshot>,
    /// Request owner retained across preparation, execution, and re-entry.
    pub invocation_context: Option<crate::invocation_context::InvocationContext>,
    /// Definitive repository and file-resolution context for this source.
    pub source_context: Option<crate::invocation_context::SourceContext>,
    /// Launch-CWD `LaunchWorkspaceContext` projected from request-owned
    /// repository evidence. When `Some`, the executor reuses it
    /// instead of calling `resolve_launch_workspace_context` again for both
    /// the header env plan and the child env build.
    pub prep_launch_workspace: Option<LaunchWorkspaceContext>,
    /// Launch-CWD `LaunchContext` projected from the request owner. When
    /// `Some`, the executor reuses
    /// it instead of calling `LaunchContext::from_cwd` again.
    pub prep_launch_context: Option<crate::system_prompt::LaunchContext>,
    /// Launch-CWD `EnvironmentContext` projected from captured evidence.
    pub prep_env_context: Option<crate::events::EnvironmentContext>,
    /// The request owner's captured launch failure and original public occurrence.
    pub prep_launch_detection_error: Option<crate::diagnostics::RestoredDiagnostic>,
    /// Whether the caller already emitted the execution header up front.
    ///
    /// `compose` / `inline-compose` resolve the agent eagerly (prompting
    /// when ambiguous) and render the execution line *before* the
    /// expensive prepare/compose work, so the user sees it immediately.
    /// When `true`, the executor must not re-emit the header. When
    /// `false` (sequence steps) the
    /// executor emits it after resolving the target itself.
    pub header_emitted: bool,

    /// Provider-argument tail forwarded verbatim to the underlying agent, as
    /// type-aware ownership ([`super::own_arguments`]) decided it, with each
    /// implicit switch's value assignment. Seeds the child
    /// argv at the same stage as direct-wrapper passthrough, ahead of
    /// Claudine's entrypoint / model / transport / prompt-delivery
    /// injections. Distinct from MCP arguments. Empty when no tail was given.
    pub provider_tail: super::ProviderTail,

    /// The command-scoped record of forwarding notices already shown, shared
    /// by every attempt and `sequence` task of one top-level command.
    pub provider_tail_notices: super::ProviderTailNotices,


    /// The invocation-wide run ledger, shared with the provider harness so a
    /// terminal-event proxy can be committed against the one chain while the
    /// source document's stacks are still live to catch a refused hop.
    /// `None` for callers with no active-document coordinator (the direct
    /// wrapper passthrough, whose empty lifecycle can never select a proxy).
    pub handoff_ledger: Option<crate::composition::SharedRunLedger>,

    /// The already-committed proxy handoff this request re-prepares, when the
    /// document was reached through a proxy. `Some` marks an *adopted target*:
    /// the command coordinator has already committed the hop against the shared
    /// [`handoff_ledger`][Self::handoff_ledger], so the executor must **not**
    /// route the target's `initialize` a second time through the setup pipeline.
    /// Instead the harness loop's staged bootstrap (shell-free bootstrap validation
    /// → the target's own `initialize` → stabilized reread → full audit) owns the
    /// target's `initialize`, exactly as an in-harness adoption does — the one
    /// canonical R4 staging for every route. `None` for a directly-invoked
    /// document and for the caller's first document.
    pub adopted_handoff: Option<Box<crate::composition::ProxyHandoff>>,

    /// Where every attempt this request runs records the provider it spawned,
    /// shared with the caller that reports them (a sequence step or task).
    /// `None` records nothing.
    pub launch_log: Option<LaunchLog>,

    /// The invocation-local runtime state cell shared with the caller.
    ///
    /// Supplied by callers that execute more than one composition in one
    /// logical run — the `--loop` engine across iterations, and sequence
    /// execution across steps — so accumulated `set` mutations and the
    /// `outputs` array survive from one execution to the next. `None` makes the
    /// executor mint a fresh cell, which is the correct lifetime for a
    /// standalone `compose` / `inline-compose`.
    pub runtime_state: Option<std::sync::Arc<super::runtime_state::RuntimeState>>,

    /// Suppress this execution's own commit to `outputs`.
    ///
    /// Set by a caller that owns output timing itself — the sequence task
    /// executor, which must not publish an entry until `teardown` has completed
    /// (a failing teardown converts the task to failure and owes no output).
    /// The captured text still reaches the caller through
    /// `SingleCompositionOutcome::final_output`.
    pub suppress_output_commit: bool,
    /// Frames this run's live provider stdout under one task's bar.
    ///
    /// Set by the sequence task executor so a group member's assistant text is
    /// attributed line by line, the same way its shell output is. `None` — every
    /// non-sequence run — leaves the stream undecorated.
    ///
    /// Owned rather than borrowed because the stdout reader runs on its own
    /// thread; owned rather than a handle on the process-wide coordinator
    /// because attribution is per task and several sessions share that
    /// coordinator at once.
    pub task_frame_writer: Option<crate::render::TaskFrameWriter>,
}

/// Options for sequence execution at the CLI level.
#[derive(Debug, Clone)]
pub struct SequenceExecutionOptions {
    /// Internal execution override; the CLI no longer accepts `--fail-fast`.
    pub fail_fast_override: Option<bool>,
}

/// Summary of a completed sequence run.
#[derive(Debug, Clone)]
pub struct SequenceRunSummary {
    /// Total steps in the sequence.
    pub total_steps: usize,
    /// Number of steps that succeeded.
    pub succeeded: usize,
    /// Number of steps that failed.
    pub failed: usize,
    /// Per-step results.
    pub steps: Vec<SequenceStepResult>,
}

/// Result of a single sequence step.
#[derive(Debug, Clone)]
pub struct SequenceStepResult {
    /// 1-based step number.
    pub step: usize,
    /// Display name of the step.
    pub name: String,
    /// Whether the step succeeded (exit code 0).
    pub success: bool,
    /// Error message if the step failed.
    ///
    /// Load-bearing beyond display: `run_sequence_steps` compares it against
    /// the `interrupted by SIGINT` sentinel to select exit code 130, so its
    /// text is a contract, not prose.
    pub error: Option<String>,
    /// The failure's diagnostic identity, when the step's error chain carried
    /// one.
    ///
    /// Beside [`error`](Self::error) rather than replacing it: the prose is
    /// matched for the interrupt sentinel and rendered verbatim, while this
    /// carries the `code`, `category`, `detail`, and one-level cause the
    /// string discards (spec §D9). `None` for an interrupt, a success, or a
    /// chain that held only prose.
    /// Boxed to match the `StepOutcome` variant it is moved from.
    pub error_snapshot: Option<Box<DiagnosticSnapshot>>,
    /// The original classified occurrence, retained for the root failure handler.
    pub error_event: darkmatter::user_events::catalog::EventAttachment,
    /// Wall-clock duration of the step.
    pub duration: std::time::Duration,
    /// When the step ran a group, one entry per member task that ran, in
    /// declaration order. Empty for every other step.
    pub tasks: Vec<SequenceTaskResult>,
    /// Whether the step's `when:` guard was false, so nothing ran. A skipped
    /// step counts as succeeded.
    pub skipped: bool,
}

/// One group member task's contribution to a step summary.
///
/// Deliberately name + outcome + timing only: the removed group `output` and
/// task `passthrough` fields are not reintroduced here — `outputs` is the only
/// output accumulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceTaskResult {
    /// The task's authored `name:`, or its generated label.
    pub name: String,
    /// Whether the task succeeded.
    pub success: bool,
    /// Whether the task was interrupted rather than failed.
    pub interrupted: bool,
    /// Whether the task's `when:` guard was false, so nothing ran.
    pub skipped: bool,
    /// Wall-clock duration of the task.
    pub duration: std::time::Duration,
}

impl CompositionExecutionRequest {
    /// Provider bypass intent, including the active document's default.
    pub fn provider_yolo(&self) -> bool {
        self.prepared.selection_hints.yolo_enabled(self.yolo)
    }
}
