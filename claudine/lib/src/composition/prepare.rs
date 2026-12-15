//! Prompt preparation for composition workflows.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest};
use darkmatter::markdown::compose::passive::DeferralScope;
use darkmatter::markdown::hash::MdHashKind;
use darkmatter::markdown::{Markdown, MarkdownError};

use super::json_util::json_type_name;

/// Convert a `MarkdownError` into a `CompositionError`, preserving the
/// structured `ShellExpansion` variant so the CLI can render rich errors.
///
/// Shell errors route to the `ShellExpansionFailed` variant so the CLI's
/// renderer has the composing file's path available alongside the structured
/// error. All other `MarkdownError` variants ride through `ComposeFailed`
/// while retaining their typed source in the error chain (via `#[source]`)
/// so the top-level `as_block_error` walker can still produce a rich
/// `BlockError` report.
fn map_compose_error(source_path: &std::path::Path, err: MarkdownError) -> CompositionError {
    if let Some(removed) =
        super::lifecycle::bindings::removed_loop_read_in_composition(source_path, &err)
    {
        return removed;
    }
    match err {
        MarkdownError::ShellExpansion(shell_err) => CompositionError::ShellExpansionFailed {
            source_path: source_path.to_path_buf(),
            error: shell_err,
        },
        other => CompositionError::ComposeFailed(other),
    }
}

/// Bind the agent's workspace onto compose options: the source file (for
/// `::file` transclusion and diagnostic spans) and, when known, the directory
/// the dispatched agent will run in.
///
/// Without `shell_cwd`, Darkmatter defaults `::shell` execution to the source
/// file's parent directory — wrong for `@`-resolved prompts that physically
/// live under `~/.claudine/prompts/` but reason about the repo the agent runs
/// in. Pinning the working directory keeps compose-time shell and the agent on
/// the same root.
pub fn bind_agent_workspace(
    opts: ComposeOptions,
    source_path: &Path,
    shell_cwd: Option<&Path>,
) -> ComposeOptions {
    let opts = opts.with_source_file(source_path);
    match shell_cwd {
        Some(cwd) => opts.with_shell_working_directory(cwd),
        None => opts,
    }
}

mod bootstrap;
mod entry;
mod service;

pub use bootstrap::BootstrapPreparation;
pub use entry::{DocumentEntryReason, LoopOwnership, PreparationStages, SourceBasis};
pub use service::{
    BootstrapRequest, DocumentPreparation, PromptSource, SchemaStage, prepare_bootstrap,
    prepare_document, prepare_document_selecting,
};

/// Options for composition preparation.
///
/// Built with [`PrepareOptions::new`], which takes the request's required
/// file-resolution context; every other field starts empty.
#[derive(Debug, Clone)]
pub struct PrepareOptions {
    /// Request owner used for invocation-local composition work accounting.
    ///
    /// Canonical command paths supply this alongside `prepared_context`.
    /// Compatibility callers may omit it without changing composition
    /// behavior.
    pub invocation_context: Option<crate::invocation_context::InvocationContext>,
    /// Intrinsically attributable work recorder for this document epoch.
    ///
    /// Canonical command paths supply this with `prepared_context`; library
    /// compatibility callers may omit both.
    pub document_epoch: Option<crate::invocation_context::DocumentEpoch>,
    /// Effective frontmatter overrides (JSON object): `--set` plus any runtime
    /// layers folded on top.
    pub set_overrides: Option<serde_json::Value>,
    /// Top-level keys of [`set_overrides`](Self::set_overrides) whose values
    /// are data, never templates. Set both through
    /// [`set_layered_overrides`](Self::set_layered_overrides).
    pub data_override_keys: std::collections::BTreeSet<String>,
    /// Who supplied keys of [`set_overrides`](Self::set_overrides), where a
    /// layer named them; set through
    /// [`set_layered_overrides`](Self::set_layered_overrides).
    pub value_suppliers: std::collections::BTreeMap<String, darkmatter::markdown::compose::Supplier>,
    /// Complete lexical sequence root, carried outside frontmatter.
    pub sequence_binding: Option<serde_json::Value>,
    /// The files values of [`set_overrides`](Self::set_overrides) copied
    /// whole (a runtime write of a selected file), keyed from the frontmatter
    /// root; set through [`set_layered_overrides`](Self::set_layered_overrides).
    pub override_files: darkmatter::markdown::compose::FileValueBindings,
    /// A pending `retry.with:` overlay of the attempt this preparation
    /// composes for (empty otherwise).
    ///
    /// Its values were evaluated in the document that authored the `retry`,
    /// so compose receives them as **data**: above the inputs the document
    /// was called with and below an invocation setter or a runtime write
    /// ([`overrides_with_retry`](Self::overrides_with_retry)), a
    /// schema-selected file value resolving from the file that authored it
    /// ([`compose_caller_records`](Self::compose_caller_records)). It belongs
    /// to one attempt and is never part of [`CallerInputLayers`](super::CallerInputLayers).
    pub retry_overlay: super::RetryOverlay,
    /// Immutable raw caller overrides paired with their launch-time origins.
    pub caller_input_records: darkmatter::markdown::compose::CallerInputRecords,
    /// The sender's live state this document inherits beneath its own
    /// frontmatter, as [`build_child_inputs`](super::build_child_inputs)
    /// captured it.
    pub inherited: Option<super::InheritedInputs>,
    /// The tier of each key of [`set_overrides`](Self::set_overrides) a layer
    /// named: an immediate `with:` input, an invocation setter, a runtime
    /// write. An unnamed authored key is the invocation's and an unnamed data
    /// key is an input of this call.
    pub value_tiers: std::collections::BTreeMap<String, darkmatter::markdown::compose::SourceTier>,
    /// Fallback data paired with the files that supplied it.
    pub data_defaults: darkmatter::markdown::compose::CallerInputRecords,
    /// Commands pre-approved during pre-flight shell discovery: resolved
    /// bytes and template shapes.
    pub pre_approved_commands:
        Option<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals>,
    /// Lexical group variables of a referenced sequence prompt.
    pub lifecycle_group: Option<serde_json::Map<String, serde_json::Value>>,
    /// Static sequence position and late inputs retained from discovery.
    pub deferred_shell_roots: darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots,
    /// Validate late inputs passively before task setup.
    pub validate_deferred_shell_values: bool,
    /// The current task's validated document late inputs.
    pub document_shell_values: Option<darkmatter::markdown::compose::shell_expansion::template::DocumentShellValues>,
    /// The bytes sequence approval resolved for this occurrence's lifecycle
    /// `shell` calls, as `(bytes, property)`; `None` outside a sequence's
    /// approved graph, where each call resolves when the document prepares.
    pub shell_call_stamps: Option<Vec<(String, String)>>,
    /// Extra environment variables to inject into the composition context.
    pub env_overrides: BTreeMap<String, String>,
    /// Enable Darkmatter composition performance collection.
    pub perf_enabled: bool,
    /// Pre-computed source repo root.
    ///
    /// When `Some`, [`prepare_direct`] and [`prepare_inline`] use this value
    /// instead of walking up from the source path. CLI callers populate this
    /// from a shared `CompositionPrepContext` so the same repo-root value is
    /// reused across eager target resolution, shell preflight, and
    /// composition preparation. When `None`, the fallback walk
    /// (`find_git_root_from_path`) preserves the original behavior for
    /// library-only callers and tests.
    pub source_repo_root: Option<PathBuf>,
    /// Directory the dispatched agent will run in.
    ///
    /// When `Some`, `::shell` directives execute here instead of the prompt
    /// file's parent, keeping compose-time shell expansion and the agent on
    /// one working directory. CLI callers populate this from
    /// `CompositionPrepContext::launch_workspace.child_cwd`. `None` (the
    /// default) preserves Darkmatter's source-relative fallback for
    /// library-only callers and tests.
    pub shell_working_directory: Option<PathBuf>,
    /// Pre-captured early-binding context snapshot.
    ///
    /// When `Some`, [`prepare_direct`]/[`prepare_inline`] compose and run shell
    /// preflight against this exact snapshot, so the body and the lifecycle
    /// reuse one `ctx.*`/`env.*` capture rooted at the launch area.
    /// `env_overrides` are still applied to it. When `None`,
    /// [`derive_compose_context`] captures one anchored on the launch area (or
    /// the document's own directory) — never on the process CWD, which the
    /// wrapper deliberately mutates to the repo root before any prepared path
    /// runs.
    ///
    /// Whichever way it is obtained, the exact snapshot used is stored on
    /// [`PreparedComposition::compose_context`] (R5).
    pub prepared_context: Option<ComposeContext>,
    /// Explicit fallback directory for caller-supplied file references.
    ///
    /// When `Some`, body interpolation and schema validation resolve
    /// caller-supplied paths (e.g. a CLI-supplied `spec`) against this
    /// directory after the document dir misses, so prepare-time resolution
    /// is independent of the ambient process CWD and agrees with event-time
    /// resolution. CLI callers populate this from
    /// `CompositionPrepContext::launch_workspace.launch_cwd`. `None` (the
    /// default) preserves the legacy ambient-CWD behavior for library-only
    /// callers and tests.
    pub file_ref_fallback_dir: Option<PathBuf>,
    /// The request's file-resolution context, shared with Darkmatter and
    /// retained across harness re-materialization.
    pub file_resolution_context: biscuit_file::FileResolutionContext,
    /// Darkmatter's configuration for [`Self::file_resolution_context`], as
    /// the caller captured it. Without it, the configuration comes from the
    /// captured `ctx`'s invocation capture or from
    /// [`Self::invocation_context`]; a context that names a repository with
    /// none of the three fails preparation with a typed context error.
    pub config_snapshot: Option<std::sync::Arc<darkmatter::config::load::ConfigSnapshot>>,
    /// Frontmatter keys whose object values render their `name` field in inline
    /// string context. Preparation also includes the lexical sequence paths
    /// (`seq`, `seq.previous`, `seq.next`) so these render their names in text
    /// while whole-value expressions retain native objects.
    pub name_coercion_keys: Vec<String>,
    /// Accept a composition whose body is empty instead of raising
    /// [`CompositionError::ComposedBodyEmpty`].
    ///
    /// Set only by a sequence step that declares an executable field: such a
    /// step runs its task *instead of* the document body, and a directly
    /// invoked `kind: sequence` YAML file has no body at all. Every other
    /// caller leaves this `false`, because an empty prompt reaching a provider
    /// is otherwise a bug the provider would report far less usefully.
    pub allow_empty_body: bool,
    /// Prepare as a passive dry run recording into this session: no command
    /// runs, no approval is asked for, no cache or guardrails file is
    /// written, and work that needs an effect keeps its authored text (see
    /// [`darkmatter::markdown::compose::passive`]). `None` for a real
    /// preparation.
    pub passive: Option<darkmatter::markdown::compose::passive::PassiveSession>,
    /// Remove a transclusion whose target does not exist, with a warning,
    /// instead of failing (Darkmatter's
    /// `ComposeOptions::with_allow_missing_transclusions`).
    ///
    /// Set only by a dry-run preview that already reported the missing
    /// target, so the content beside it is still previewed; a real
    /// preparation never sets it, since a real run refuses the target.
    pub allow_missing_transclusions: bool,
    /// Compose without reaching this document's schema verdict.
    ///
    /// Set by the stages that read a document they do not judge: the
    /// shell-discovery pre-flight, and the bootstrap read taken *before* a
    /// document's own `initialize` runs. `initialize` may add or repair a
    /// schema property, so a verdict reached before it would fail the document
    /// for a violation the next stage is about to fix (R4). Frontmatter is
    /// still coerced to the declared types; only the verdict is withheld, and
    /// the post-`initialize` stabilized reread reports it.
    pub defer_schema_verdict: bool,
    /// The `loop` global of the loop iteration this preparation composes.
    ///
    /// Not frontmatter: composition declares it as a host global, so bare,
    /// dotted, and bracket reads of `loop` in the body and in compose-time
    /// frontmatter values read it, while `fm.loop` reads the `loop:`
    /// configuration. `None` outside an iteration.
    pub loop_values: Option<super::looping::LoopAmbient>,
    /// The schema-slot session this preparation resolves `$schema` templates
    /// through: the one the launch's pre-validation resolved with
    /// ([`super::launch_slot_session`]), so the composition judges by the
    /// snapshot (and the approvals) that check pinned instead of fetching
    /// again. `None` builds one for this preparation's request.
    pub slot_session: Option<std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
    /// The provider attempt this preparation composes for: where
    /// `current.agent_pid` reads the attempt's child. A preparation always
    /// runs before its attempt spawns, so the composition itself reads
    /// `null`; the cell travels on so the attempt's events read the same
    /// one. `None` (a dry run, a provider-free scope) reads `null` too.
    pub attempt_pid: Option<crate::invocation_context::AttemptPid>,
}

impl PrepareOptions {
    /// The refresh authority for the lazy `current` root of this
    /// preparation's document and attempt: its epoch's invocation, else its
    /// invocation, with `current.agent_pid` read from
    /// [`Self::attempt_pid`]. The composition and the events of the same
    /// attempt read through it.
    pub fn current_authority(&self) -> darkmatter::markdown::compose::CurrentAuthority {
        crate::invocation_context::claudine_current_authority(self.current_invocation(), self.attempt_pid.as_ref())
    }

    /// The invocation `current` refreshes against: the epoch's, else the
    /// options'.
    fn current_invocation(&self) -> Option<&crate::invocation_context::InvocationContext> {
        self.document_epoch
            .as_ref()
            .map(crate::invocation_context::DocumentEpoch::invocation)
            .or(self.invocation_context.as_ref())
    }

    /// The top-level keys these options layer over the document (caller
    /// overrides and a pending `retry.with` overlay), whose values the
    /// document did not write.
    pub fn supplied_keys(&self) -> std::collections::BTreeSet<String> {
        let layered = self.set_overrides.as_ref().and_then(serde_json::Value::as_object);
        layered
            .into_iter()
            .flat_map(|layered| layered.keys().cloned())
            .chain(self.retry_overlay.values().keys().cloned())
            .collect()
    }

    /// Whether a pending `retry.with` supplies `key` for this attempt: it
    /// does unless an override other than an input of the call that reached
    /// this document (an invocation setter, a runtime write) names the key.
    fn retry_supplies(&self, key: &str) -> bool {
        let named = self.set_overrides.as_ref().and_then(serde_json::Value::as_object).is_some_and(|above| above.contains_key(key));
        !named || self.value_tiers.get(key) == Some(&darkmatter::markdown::compose::SourceTier::Input)
    }

    /// The overrides composition applies: the layered ones, with a pending
    /// `retry.with` replacing each key it [supplies](Self::retry_supplies). A
    /// `null` retry value clears the key for the attempt.
    pub(crate) fn overrides_with_retry(&self) -> super::runtime_state::LayeredOverrides {
        let mut overrides = self.layered_overrides();
        for (key, value) in self.retry_overlay.values() {
            if let Some(supplier) = self.retry_overlay.supplier(key).filter(|_| self.retry_supplies(key)) {
                overrides.insert_supplied(darkmatter::markdown::compose::OverrideOrigin::Data, key.clone(), value.clone(), supplier);
            }
        }
        overrides
    }

    /// Where this preparation records the schema triggers discovery skipped:
    /// the invocation's record, or a record of this call alone without one.
    pub(crate) fn trigger_findings(&self) -> super::TriggerFindings {
        self.invocation_context
            .as_ref()
            .map(|invocation| invocation.trigger_findings().clone())
            .unwrap_or_default()
    }

    /// The caller records the schema stage judges `match()` globs by: the
    /// captured records, else every override supplied in the launch area,
    /// as composition derives them.
    ///
    /// A pending `retry.with` replaces the record of each key it supplies
    /// with its own: the value resolves from the file that authored the
    /// `retry`.
    pub(crate) fn schema_caller_records(&self) -> darkmatter::markdown::compose::CallerInputRecords {
        let mut records = if self.caller_input_records.is_empty() {
            darkmatter::markdown::compose::caller_input_records_for_overrides(
                self.set_overrides.as_ref(),
                &self.file_resolution_context,
                self.file_ref_fallback_dir.as_deref(),
            )
        } else {
            self.caller_input_records.clone()
        };
        // A value that copied a selected file whole (a runtime write of one)
        // is that entry, whatever its text would select from any origin.
        let overrides = self.set_overrides.as_ref().and_then(serde_json::Value::as_object);
        for (key, value) in overrides.into_iter().flatten() {
            let bound = self.override_files.select(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())]);
            if !bound.is_empty() {
                records.insert(
                    key.clone(),
                    darkmatter::markdown::compose::CallerInputRecord::new(value.clone(), self.file_resolution_context.clone())
                        .with_file_values(bound),
                );
            }
        }
        for key in self.retry_overlay.values().keys().filter(|key| self.retry_supplies(key)) {
            match self.retry_overlay.input_record(key) {
                Some(record) => records.insert(key.clone(), record),
                None => records.remove(key),
            };
        }
        records
    }

    /// The caller records composition receives.
    ///
    /// With no retry overlay these are exactly the captured records, and
    /// Darkmatter derives its own launch-area records when there are none.
    /// A retry overlay needs explicit records so its values keep their
    /// authoring origin, and a bound override so it keeps its file; both are
    /// then the [`schema_caller_records`](Self::schema_caller_records).
    pub(crate) fn compose_caller_records(&self) -> darkmatter::markdown::compose::CallerInputRecords {
        if self.retry_overlay.is_empty() && self.override_files.is_empty() {
            return self.caller_input_records.clone();
        }
        self.schema_caller_records()
    }

    /// Resolve the document's own authored values through `document`, the
    /// declaring document's context, while every caller value keeps the
    /// origin it was supplied under.
    ///
    /// Without captured records, a setter's origin is derived from the
    /// context these options held until now, so it is fixed here, before
    /// that context is replaced.
    #[must_use]
    pub(crate) fn resolving_document_from(mut self, document: biscuit_file::FileResolutionContext) -> Self {
        if self.caller_input_records.is_empty() {
            self.caller_input_records = darkmatter::markdown::compose::caller_input_records_for_overrides(
                self.set_overrides.as_ref(),
                &self.file_resolution_context,
                self.file_ref_fallback_dir.as_deref(),
            );
        }
        self.file_resolution_context = document;
        self
    }

    /// Options that prepare against `file_resolution_context`, with every
    /// other setting empty.
    pub fn new(file_resolution_context: biscuit_file::FileResolutionContext) -> Self {
        Self {
            invocation_context: None,
            document_epoch: None,
            set_overrides: None,
            data_override_keys: Default::default(),
            value_suppliers: Default::default(),
            sequence_binding: None,
            override_files: Default::default(),
            retry_overlay: Default::default(),
            caller_input_records: Default::default(),
            inherited: None,
            value_tiers: Default::default(),
            data_defaults: Default::default(),
            pre_approved_commands: None,
            lifecycle_group: None,
            deferred_shell_roots: Default::default(),
            validate_deferred_shell_values: false,
            document_shell_values: None,
            shell_call_stamps: None,
            env_overrides: BTreeMap::new(),
            perf_enabled: false,
            source_repo_root: None,
            shell_working_directory: None,
            prepared_context: None,
            file_ref_fallback_dir: None,
            file_resolution_context,
            config_snapshot: None,
            name_coercion_keys: Vec::new(),
            allow_empty_body: false,
            passive: None,
            allow_missing_transclusions: false,
            defer_schema_verdict: false,
            loop_values: None,
            slot_session: None,
            attempt_pid: None,
        }
    }

    /// What this preparation knows about its enclosing loop: the iteration's
    /// [`loop_values`](Self::loop_values), else pending for a loop document
    /// and outside for any other.
    pub(crate) fn enclosing_loop(
        &self,
        loop_document: bool,
    ) -> super::lifecycle::bindings::EnclosingLoop<'_> {
        super::lifecycle::bindings::EnclosingLoop::of(self.loop_values.as_ref(), loop_document)
    }

    /// The overrides with the origin of each key.
    pub fn layered_overrides(&self) -> super::runtime_state::LayeredOverrides {
        super::runtime_state::LayeredOverrides::from_parts(
            self.set_overrides.as_ref(),
            &self.data_override_keys,
        )
        .with_suppliers(&self.value_suppliers)
        .with_sequence_value(self.sequence_binding.clone())
        .with_files(self.override_files.clone())
    }

    /// Replace the overrides and their origins together.
    pub fn set_layered_overrides(&mut self, overrides: super::runtime_state::LayeredOverrides) {
        self.override_files = overrides.files().clone();
        self.sequence_binding = overrides.sequence_value().cloned();
        self.data_override_keys = overrides.data_keys().clone();
        self.value_suppliers = overrides.suppliers().clone();
        self.set_overrides = Some(overrides.to_value());
    }

    /// [`set_layered_overrides`](Self::set_layered_overrides) as a builder.
    #[must_use]
    pub fn with_layered_overrides(mut self, overrides: super::runtime_state::LayeredOverrides) -> Self {
        self.set_layered_overrides(overrides);
        self
    }
}

/// The early-binding snapshot a canonical preparation composes against.
///
/// Returns the caller's snapshot when it supplied one; otherwise captures a
/// fresh one anchored on the caller's launch area, falling back to the
/// document's own directory.
///
/// Canonical command paths always supply the invocation-owned snapshot. The
/// capture branch preserves compatibility for library callers.
///
/// The anchor is never the process CWD. The wrapper changes the parent CWD to
/// the repo root before dispatch by design, so an ambient capture on a prepared
/// path would resolve `ctx.area` against whatever the process was last pointed
/// at rather than where the caller launched — and would answer differently
/// depending on *when* it ran. Anchoring on immutable launch inputs plus the
/// target's own location makes the snapshot a function of its arguments.
fn derive_compose_context(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
) -> ComposeContext {
    if let Some(prepared) = options.prepared_context.clone() {
        return prepared;
    }
    if let Some(invocation) = options.invocation_context.as_ref() {
        if let Some(epoch) = options.document_epoch.as_ref() {
            epoch.record_ambient_fallback();
        } else {
            invocation.record_ambient_fallback();
        }
    }
    let anchor = options
        .file_ref_fallback_dir
        .clone()
        .or_else(|| source.resolved_path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    // Demand-driven over this document's frontmatter and body, so a document
    // that never mentions `ctx.*` pays for no host scan.
    ComposeContext::capture_for_document(&anchor, &source.markdown)
}

fn observe_prepared_context(
    options: &PrepareOptions,
    consumer: crate::invocation_context::PreparedContextConsumer,
) {
    if options.prepared_context.is_some() {
        if let Some(epoch) = options.document_epoch.as_ref() {
            epoch.record_prepared_context_consumer(consumer);
        } else if let Some(invocation) = options.invocation_context.as_ref() {
            invocation.record_prepared_context_consumer(consumer);
        }
    }
}

/// Whether `source` authors a `loop:` block.
fn is_loop_document(source: &ResolvedCompositionSource) -> bool {
    source
        .markdown
        .frontmatter()
        .as_map()
        .contains_key(super::reserved::LOOP_ROOT)
}

/// The one `ComposeOptions` shape every canonical preparation stage composes
/// with.
///
/// Body preparation, inline preparation, the initialize-bootstrap read, and
/// every document-level pre-flight shell audit ([`approve_document_shell`]:
/// a directly invoked document, a proxy target, a retry or resume, a loop
/// iteration) all build their options here. They used to build them
/// separately, and the copies disagreed — the audit discovered commands
/// against one option set while the compose that executed them used another.
///
/// ## Errors
///
/// [`CompositionError::SequenceDefaultValuesInvalid`] when the document's own
/// `default-values` is not a mapping or names a reserved key: every
/// preparation stage refuses it before anything composes.
fn canonical_compose_options(
    source: &ResolvedCompositionSource,
    ctx: &ComposeContext,
    options: &PrepareOptions,
    schema_use: SchemaUse,
) -> Result<ComposeOptions, CompositionError> {
    let local = admitted_default_values(source)?;
    // A transcluded source may name a group the root did not. The snapshot
    // grows from the evidence that produced it: the invocation's launch
    // evidence for a prepared snapshot, host discovery for the ambient fallback
    // `derive_compose_context` captured.
    let authority = match (
        options.prepared_context.is_some(),
        options.document_epoch.as_ref(),
        options.invocation_context.as_ref(),
    ) {
        (false, _, _) => darkmatter::markdown::compose::ContextAuthority::DarkmatterOwned,
        (true, Some(epoch), _) => epoch.compose_context_authority(),
        (true, None, Some(invocation)) => invocation.compose_context_authority(),
        (true, None, None) => darkmatter::markdown::compose::ContextAuthority::CallerSupplied,
    };
    // A shell child of this document starts from the document's environment,
    // not from whatever this process holds now: two documents of one
    // invocation can have captured different maps.
    let child_environment = match (
        options.document_epoch.as_ref(),
        options.invocation_context.as_ref(),
    ) {
        (Some(epoch), _) => Some(epoch.env_baseline()),
        (None, Some(invocation)) => Some(invocation.env_baseline()),
        (None, None) => None,
    };
    let source_path = source.resolved_path.as_path();
    let loop_document = is_loop_document(source);
    let mut compose_opts = bind_agent_workspace(
        // Claudine never takes Darkmatter's ambient anchored refresh for the
        // lazy `current` root: an invocation owns its launch evidence, and
        // rediscovering the host from the process CWD is exactly what the
        // launch anchor forbids. Without an invocation there is no evidence at
        // all, so every built-in `current.*` read fails closed rather than
        // probing (spec R30–R33, decision D5); Claudine's own members still
        // answer.
        super::with_claudine_current(
            super::compose_options_with_context(ctx.clone()),
            options.current_invocation(),
            options.attempt_pid.as_ref(),
        )
            .with_context_authority(authority)
            .with_host_globals(super::lifecycle::bindings::composition_host_globals(
                options.enclosing_loop(loop_document),
                options.sequence_binding.clone().unwrap_or_else(||
                    super::lifecycle::bindings::SequenceBinding::standalone(Vec::new()).to_value()),
                options.lifecycle_group.as_ref(),
            )),
        source_path,
        options.shell_working_directory.as_deref(),
    );
    if let Some(baseline) = child_environment {
        compose_opts = compose_opts.with_shell_child_environment(baseline.shell_child_environment());
    }
    compose_opts = compose_opts
        .with_perf(options.perf_enabled)
        // Defer the seven lifecycle event subtrees so their authored `{{ }}`
        // spans survive raw in `effective_frontmatter` for event-time
        // interpolation (C1). Non-lifecycle keys compose as today, so
        // variable *values* (`phase`, `pass_icon`, …) are composed before
        // launch and may still be mutated by lifecycle/loop side effects
        // during the run.
        .with_exclude_keys(claudine_registry().authored_event_keys().into_iter().chain(["sequence"]))
        // The composed body is delivered verbatim to the agent and reported as the
        // user prompt. Darkmatter's default strips incidental single newlines, which
        // would collapse an author's line-structured prompt into one paragraph —
        // altering the delivered text and defeating line-count-based report
        // truncation. Preserve the source line breaks for prompt delivery.
        .with_incidental_newline_mode(darkmatter::markdown::cleanup::IncidentalNewlineMode::Preserve);
    let mut overrides = options.overrides_with_retry();
    overrides.initialize_outputs();
    compose_opts = overrides.apply_to(compose_opts).with_value_tiers(options.value_tiers.clone());
    if let Some(inherited) = &options.inherited {
        compose_opts = compose_opts.with_inherited_frontmatter(
            std::sync::Arc::clone(&inherited.values), std::sync::Arc::clone(&inherited.sources),
        ).with_inherited_file_values(inherited.files.as_ref().clone());
    }
    let mut defaults = options.data_defaults.clone();
    for (key, value) in local.iter().flat_map(|local| local.iter()).filter(|(_, value)| !value.is_null()) {
        defaults.entry(key.clone()).or_insert_with(|| darkmatter::markdown::compose::CallerInputRecord::new(
            value.clone(), options.file_resolution_context.for_source(&source.resolved_path),
        ));
    }
    compose_opts = compose_opts.with_caller_input_records(options.compose_caller_records()).with_data_defaults(defaults);
    let mut coercion_keys = options.name_coercion_keys.clone();
    coercion_keys.extend(super::sequence::reserved::NAME_COERCION_KEYS.iter().map(|key| key.to_string()));
    compose_opts = compose_opts.with_name_coercion_keys(coercion_keys);
    if let Some(values) = &options.document_shell_values {
        compose_opts = compose_opts.with_document_shell_values(values.clone());
    }
    if let Some(approved) = options.pre_approved_commands.clone() {
        compose_opts = compose_opts.with_pre_approved_commands(approved);
    }
    if let Some(fallback) = options.file_ref_fallback_dir.clone() {
        compose_opts = compose_opts.with_file_ref_fallback_dir(fallback);
    }
    // A sequence check's owner preparations set no session of their own
    // and run under the check's (`passive_scope`).
    if let Some(session) = options.passive.clone().or_else(super::passive_scope::current) {
        compose_opts = compose_opts.with_passive_session(session);
    }
    if options.allow_missing_transclusions {
        compose_opts = compose_opts.with_allow_missing_transclusions(true);
    }
    Ok(compose_opts
        .with_deferred_shell_roots(options.deferred_shell_roots.clone())
        .with_deferred_shell_value_validation(options.validate_deferred_shell_values)
        .with_deferred_schema_verdict(options.defer_schema_verdict)
        .with_schema_phase(schema_use.phase())
        // A prompt's compose-time verdict treats the document's own `null`
        // for a required property as a placeholder, as its launch verdict
        // does; a container's keeps the authored contract.
        .with_prompt_launch_validation(schema_use == SchemaUse::Prompt)
        // `prepare_*_with_schema` re-validates the post-shell frontmatter and
        // drops invalid optional values rather than failing on them.
        .with_caller_owned_post_shell_verdict(true))
}

/// The document's own `default-values` as admitted by the shared declaration
/// check ([`super::sequence::grammar::validate_default_values`]): `None` when
/// absent, else the mapping.
///
/// A sequence document's declaration is the sequence grammar's to refuse,
/// which every sequence route runs before this preparation (and a dry run
/// reports once, as the root's or the referencing task's failure); here it
/// is only read.
///
/// ## Errors
///
/// [`CompositionError::SequenceDefaultValuesInvalid`] at `default-values`,
/// or at the reserved key inside it.
fn admitted_default_values(
    source: &ResolvedCompositionSource,
) -> Result<Option<serde_json::Map<String, serde_json::Value>>, CompositionError> {
    use super::DocumentClass;
    let declared = source.markdown.frontmatter().as_map().get("default-values").cloned();
    let sequence = matches!(
        super::classify_document(&source.resolved_path, Some(source.markdown.frontmatter())),
        Some(DocumentClass::ComposeSequence | DocumentClass::InlineSequence | DocumentClass::DataSequence),
    );
    if !sequence {
        super::sequence::grammar::validate_default_values(declared.as_ref(), &source.resolved_path, "default-values")
            // The entry places the site itself; the TTY-gated appendix is
            // never drawn for it.
            .map_err(|error| error.locate_sequence_refusal(source, &std::collections::BTreeSet::new(), false))?;
    }
    Ok(declared.and_then(|declared| match declared {
        serde_json::Value::Object(map) => Some(map),
        _ => None,
    }))
}

/// `compose_opts` prepared against the options' file-resolution context.
fn prepared_request(
    compose_opts: ComposeOptions,
    options: &PrepareOptions,
) -> Result<ComposeRequest, CompositionError> {
    let compose_opts = match &options.config_snapshot {
        Some(snapshot) if compose_opts.config_snapshot().is_none() => {
            compose_opts.with_config_snapshot(std::sync::Arc::clone(snapshot))
        }
        _ => compose_opts,
    };
    let compose_opts = super::with_invocation_config(
        compose_opts,
        options.invocation_context.as_ref(),
        &options.file_resolution_context,
    )?;
    let request = super::compose_request(compose_opts, options.file_resolution_context.clone())?;
    if request.options().slot_session().is_some() {
        return Ok(request);
    }
    if let Some(session) = &options.slot_session {
        let session = std::sync::Arc::clone(session);
        return Ok(request.map_options(|compose_opts| compose_opts.with_slot_session(session)));
    }
    // One schema-slot session for the composition and the launch schema
    // after it, so a template resolved (and approved) while composing is the
    // one the verdict judges by. It reads through the request's data runtime,
    // attached first so the slots' reads reach the request's read set.
    let request = request.map_options(|compose_opts| {
        let data = compose_opts.data_runtime_handle().cloned().unwrap_or_default();
        compose_opts.with_data_runtime(data)
    });
    let session = std::sync::Arc::new(darkmatter::markdown::schemas::slots::SlotSession::for_request(&request));
    Ok(request.map_options(|compose_opts| compose_opts.with_slot_session(session)))
}

/// Resolve the document's effective schema (its matching trigger schemas
/// under its `$schema`) once for this preparation so it can be retained on
/// the prepared composition; triggers match the composed `effective_frontmatter`
/// the verdict judges.
///
/// A deferred-verdict read tolerates a schema that cannot be prepared (the
/// stabilized reread reports it); every other read surfaces the typed
/// [`CompositionError::SchemaLoad`] / [`CompositionError::SchemaParse`].
///
/// `recording` is the dry run's record of this preparation's deferrals
/// ([`preparation_record`]).
fn resolve_launch_schema(
    source: &ResolvedCompositionSource,
    effective_frontmatter: &serde_json::Value,
    options: &PrepareOptions,
    schema_use: SchemaUse,
    request: &ComposeRequest,
    recording: Option<&DeferralScope>,
) -> Result<Option<LaunchSchema>, CompositionError> {
    match super::schema::load_effective_schema(
        source,
        Some(effective_frontmatter),
        options.file_ref_fallback_dir.as_deref(),
        &options.file_resolution_context,
        &options.schema_caller_records(),
        &options.trigger_findings(),
        request.options().slot_session(),
    ) {
        Ok(effective) => Ok(effective.map(|effective| LaunchSchema {
            effective,
            schema_use,
            report: None,
            placeholders: Default::default(),
        })),
        Err(_) if options.defer_schema_verdict => Ok(None),
        // A dry run left a template it could not resolve without asking
        // unchecked, and this preparation's record says so; judging it again
        // here would report the same deferral as an unresolved-schema error.
        Err(_) if dry_run_deferred_schema(recording) => Ok(None),
        Err(err) => Err(err),
    }
}

/// Whether a dry run's preparation, whose deferrals `recording` holds, left
/// its `$schema` template unchecked (a slot read it would have had to ask
/// for).
fn dry_run_deferred_schema(recording: Option<&DeferralScope>) -> bool {
    use darkmatter::markdown::compose::passive::DeferredConstruct;
    recording.is_some_and(|recording| {
        recording.deferrals().iter().any(|deferral| deferral.construct == DeferredConstruct::SchemaTemplate)
    })
}

/// The record of the deferrals one preparation under `request` makes, for
/// a dry run. The session can be shared with other preparations (a
/// sequence check's walk holds one for every owner), so what it holds
/// already says nothing about this one.
fn preparation_record(request: &ComposeRequest) -> Option<DeferralScope> {
    request.options().passive_session().map(darkmatter::markdown::compose::passive::PassiveSession::recording_scope)
}

/// The `prompt` an inline run delivers.
///
/// The caller's overlay (`--set`, a positional setter, or a value collected
/// interactively for an eager `prompt`) wins over the authored value, so a
/// transient prompt can satisfy the launch gate that asked for it without
/// ever being written to the file.
fn inline_prompt_text(
    fm: &darkmatter::markdown::Frontmatter,
    set_overrides: Option<&serde_json::Value>,
) -> Result<String, CompositionError> {
    let value = inline_prompt_override(set_overrides)
        .or_else(|| fm.as_map().get("prompt"))
        .ok_or(CompositionError::PromptPropertyMissing)?;
    match value {
        serde_json::Value::String(text) => Ok(text.clone()),
        other => Err(CompositionError::PromptPropertyWrongType(
            json_type_name(other).to_string(),
        )),
    }
}

fn inline_prompt_override(set_overrides: Option<&serde_json::Value>) -> Option<&serde_json::Value> {
    set_overrides?.as_object()?.get("prompt").filter(|value| !value.is_null())
}

/// Why the `prompt` an inline run of the document at `path` delivers is
/// known only at launch: a dry run's `passive` session declares that
/// field of the document rewritten before it composes
/// ([`PassiveSession::rewritten_field`](darkmatter::markdown::compose::passive::PassiveSession::rewritten_field)),
/// and no caller's `prompt` (which wins over the file's) replaces it.
pub(super) fn rewritten_prompt(
    passive: Option<&darkmatter::markdown::compose::passive::PassiveSession>,
    path: &Path,
    set_overrides: Option<&serde_json::Value>,
) -> Option<darkmatter::markdown::compose::passive::DeferralReason> {
    if inline_prompt_override(set_overrides).is_some() {
        return None;
    }
    passive?.rewritten_field(path, "prompt")
}

/// Discover and approve one document's own compose-time shell surfaces, ahead
/// of preparing it.
///
/// A `proxy` hand-off is a fresh prompt run, pre-flight included: the target's
/// frontmatter `$(...)` and template `::shell` commands are the target's own,
/// and the source's pre-flight never saw them. Without this the target's
/// preparation expands those commands against the source's approved set and
/// fails `NotPreApproved` — even for commands the audit would auto-approve.
///
/// Returns the commands the audit approved, for the caller to fold into the
/// input layers it will prepare with.
///
/// ## Errors
///
/// Propagates a shell-audit denial (blacklisted command, denied approval, or —
/// once the approval handler is frozen — an un-whitelisted, un-cached command).
/// A discovery-walk failure is **not** a denial: there are no commands to
/// approve, and the preparation that follows surfaces the authoritative typed
/// error (e.g. a styled `TransclusionError`), so it returns an empty set rather
/// than preempting with a coarser one. An inline run's directive failure,
/// which discovery reports at the `prompt` property, is one too.
pub fn preflight_document_shell(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    approval_options: &crate::harness::ShellApprovalOptions,
    mode: CompositionMode,
) -> Result<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals, CompositionError> {
    match approve_document_shell(source, options, approval_options, mode) {
        Ok(result) => Ok(result.approved_commands),
        Err(CompositionError::PreFlightDiscoveryFailed(_) | CompositionError::InlinePromptDirectiveFailed { .. }) => {
            Ok(Default::default())
        }
        Err(e) => Err(e),
    }
}

/// Discover and approve a document's template shell surface (frontmatter
/// `$(...)`, the composed text's `::shell`/`::shell-block`, and every
/// transcluded child) with the exact options its preparation composes with.
///
/// This is the one resolver for approved bytes: the discovery walk and the
/// compose that executes run on [`canonical_compose_options`] built from the
/// same `options`, over the same document ([`document_for_mode`]: the body for
/// a chained run, the delivered `prompt` for an inline one), so both see the
/// same text, target defaults, `proxy.with:` overlay, caller and runtime
/// layers, reserved sequence inputs, snapshot, and source-relative base
/// directory. An inline run's commands are reported at the source's `prompt`
/// property, with no line.
///
/// ## Errors
///
/// [`CompositionError::RemovedGrammar`] for a retired `_loop_*` read in the
/// authored document, a discovery-walk failure (`PreFlightDiscoveryFailed`),
/// or any approval failure
/// [`resolve_shell_approvals`](super::resolve_shell_approvals) returns.
pub fn approve_document_shell(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    approval_options: &crate::harness::ShellApprovalOptions,
    mode: CompositionMode,
) -> Result<super::PreFlightResult, CompositionError> {
    observe_prepared_context(
        options,
        crate::invocation_context::PreparedContextConsumer::Preflight,
    );
    // The audit composes the document, so a retired read is reported as
    // removed grammar here, before composition would meet it.
    reject_removed_loop_reads_in_source(source)?;
    reject_removed_sequence_reads_in_source(source, options, None)?;
    // An inline document without a string `prompt` composes nothing; its
    // preparation reports the typed error.
    let Ok(document) = document_for_mode(&source.markdown, &source.resolved_path, mode, options.set_overrides.as_ref(), options.passive.as_ref()) else {
        return super::resolve_shell_approvals(None, None, approval_options, None, None);
    };
    let ctx = derive_compose_context(source, options);
    let compose_request = prepared_request(
        canonical_compose_options(source, &ctx, options, SchemaUse::Prompt)?,
        options,
    )?;
    super::preflight::resolve_document_shell_approvals(
        &document,
        &compose_request,
        approval_options,
        PromptOrigin::for_mode(mode, &source.resolved_path, &source.original_text).as_ref(),
        options.invocation_context.as_ref().map(|invocation| super::preflight::PerSourcePolicy {
            invocation,
            owner: &source.resolved_path,
        }),
    )
    .map_err(|error| {
        let supplied = options.overrides_with_retry();
        error.locate_refused_command(source, &supplied.values().keys().cloned().collect())
    })
}

/// The approval discovery [`approve_document_shell`] makes of the document a
/// preparation in `mode` composes, without approving anything: the same
/// request and text, walked condition-blind. What it refuses (a command or
/// directive target whose shape depends on a value discovery does not
/// evaluate, for one) stops a real run before it composes, whatever the
/// value. A dry run makes the walk under a passive request. The schema
/// verdict is deferred: a real route judges it, and drops an invalid
/// optional, before this walk, and the preparation reports it.
///
/// ## Errors
///
/// As [`approve_document_shell`], less the approval failures.
pub fn discover_document_shell(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    mode: CompositionMode,
) -> Result<(), CompositionError> {
    document_shell_blacklist(source, options, mode).map(drop)
}

/// [`discover_document_shell`], and the refusals the built-in blacklist
/// makes of the commands it found (a body `::shell`, a `::shell-block`
/// command), which no approval can grant: a real run stops at the first.
/// A frontmatter `$(…)` value is left to the composition, which refuses it
/// itself. Nothing runs.
///
/// ## Errors
///
/// As [`discover_document_shell`].
pub fn document_shell_blacklist(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    mode: CompositionMode,
) -> Result<Vec<CompositionError>, CompositionError> {
    let Ok(document) = document_for_mode(&source.markdown, &source.resolved_path, mode, options.set_overrides.as_ref(), options.passive.as_ref()) else {
        return Ok(Vec::new());
    };
    let ctx = derive_compose_context(source, options);
    let request = prepared_request(
        canonical_compose_options(source, &ctx, options, SchemaUse::Prompt)?.with_deferred_schema_verdict(true),
        options,
    )?;
    let prompt = PromptOrigin::for_mode(mode, &source.resolved_path, &source.original_text);
    let report = super::preflight::discover_document_surface(&document, &request, Some(&source.resolved_path), prompt.as_ref())?;
    Ok(super::preflight::report_blacklist_refusals(report, prompt.as_ref()))
}

/// The inclusion references of the document a preparation in `mode` composes
/// (body `::file`/`::code`, `prologue:`/`epilogue:`, and every child they
/// reach) that fail to resolve. The walk follows the guards composition
/// follows, as `md validate refs` does: an inclusion a false `when=` (its own
/// or an enclosing `::block`/`::map`/`::filter`'s) leaves out is not read, so
/// it is not reported, and one whose guard the dry run cannot decide is left
/// to that guard's `not checked` row.
///
/// The walk never runs a command and never judges what the preparation
/// judges (calls, the schema verdict, an expression it cannot finish), so
/// its findings stand whether or not the preparation itself succeeds. An
/// inclusion is left out when the document that writes it tolerates invalid
/// references (its own `ignore_invalid`, its parent's passed down, or
/// `IGNORE_INVALID` in its environment), as composition decides for that
/// document. A passive pass whose policy is being rewritten keeps those
/// issues so the host can report the verdict as unchecked.
///
/// ## Errors
///
/// The walk's own failure (a graph that could not be built), which the
/// preparation reports in its own terms.
pub fn unresolved_inclusions(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    mode: CompositionMode,
) -> Result<Vec<darkmatter::markdown::reference::validate::ReferenceIssue>, CompositionError> {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::types::ReferenceKind;
    use darkmatter::markdown::reference::validate::{ReferenceSeverity, ReferenceValidationOptions};

    let document = match document_for_mode(&source.markdown, &source.resolved_path, mode, options.set_overrides.as_ref(), options.passive.as_ref()) {
        Ok(document) => document,
        // An unusable inline prompt supplies no body references. Its own
        // prologue and epilogue still have independently authored targets.
        Err(CompositionError::PromptPropertyMissing | CompositionError::PromptPropertyWrongType(_)) => {
            std::borrow::Cow::Owned(inline_document(&source.markdown, &source.resolved_path, String::new()))
        }
        Err(error) => return Err(error),
    };
    // An inline run's generated body has no file; its references resolve
    // from the source's folder, as its composition resolves them, and carry
    // no line, since no line of the file is proven to be theirs.
    let document = match mode {
        CompositionMode::ChainedDocument => document,
        CompositionMode::InlineFrontmatterPrompt => std::borrow::Cow::Owned(
            document
                .into_owned()
                .with_source(darkmatter::markdown::compose::ComposeSource::File(source.resolved_path.clone())),
        ),
    };
    let ctx = derive_compose_context(source, options);
    let request = prepared_request(canonical_compose_options(source, &ctx, options, SchemaUse::Prompt)?, options)?
        .map_options(|compose_opts| {
            compose_opts
                .for_reference_check()
                .without_call_check()
                .with_deferred_schema_verdict(true)
        });
    let report = document
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .map_err(CompositionError::ComposeFailed)?;
    let policy_rewritten = options.passive.as_ref()
        .is_some_and(|session| session.rewritten_field(&source.resolved_path, "ignore_invalid").is_some());
    // Composition asks the document that writes an inclusion whether a
    // failing target is removed, so a child's own `ignore_invalid` decides
    // for its inclusions as the prompt's decides for the prompt's.
    let tolerated = |issue: &darkmatter::markdown::reference::validate::ReferenceIssue| {
        report.documents.iter().any(|written_in| {
            written_in.tolerates_invalid_references
                && written_in.included_via == issue.included_via
                && written_in.source == issue.origin.source
        })
    };
    Ok(report
        .issues
        .iter()
        .filter(|issue| {
            issue.kind == ReferenceKind::Transclusion && issue.severity == ReferenceSeverity::Error
                && (policy_rewritten || !tolerated(issue))
        })
        .cloned()
        .collect())
}

/// The document a preparation in `mode` composes, and so the only text its
/// pre-flight discovery may walk: the source itself for a chained run; for an
/// inline run, the source's frontmatter with the delivered `prompt` (see
/// [`inline_prompt_text`]) as its body. An inline run never composes the
/// source's body, so discovering there approves commands that never run and
/// misses the ones that do.
///
/// The generated document carries the context identity [`PromptOrigin`]
/// recognizes, so its body's failures can be reported at `path`'s `prompt`,
/// and names `path`'s text as its frontmatter's, so a `prologue:`/`epilogue:`
/// failure is the section's, at its authored value.
///
/// In a dry run whose session declares the document's own `prompt`
/// rewritten before it composes ([`rewritten_prompt`]), the prompt the run
/// delivers is known only at launch: the body is empty, so no pass walks
/// or judges the stale text, and the preparation does not call it empty.
///
/// ## Errors
///
/// `PromptPropertyMissing` or `PromptPropertyWrongType` for an inline run
/// without a string `prompt`.
pub(super) fn document_for_mode<'a>(
    markdown: &'a Markdown,
    path: &Path,
    mode: CompositionMode,
    set_overrides: Option<&serde_json::Value>,
    passive: Option<&darkmatter::markdown::compose::passive::PassiveSession>,
) -> Result<std::borrow::Cow<'a, Markdown>, CompositionError> {
    match mode {
        CompositionMode::ChainedDocument => Ok(std::borrow::Cow::Borrowed(markdown)),
        CompositionMode::InlineFrontmatterPrompt => {
            let frontmatter = markdown.frontmatter();
            let prompt = if rewritten_prompt(passive, path, set_overrides).is_some() {
                String::new()
            } else {
                inline_prompt_text(frontmatter, set_overrides)?
            };
            Ok(std::borrow::Cow::Owned(inline_document(markdown, path, prompt)))
        }
    }
}

fn inline_document(markdown: &Markdown, path: &Path, prompt: String) -> Markdown {
    let generated = Markdown::with_frontmatter(markdown.frontmatter().clone(), prompt)
        .with_context_identity(PromptOrigin::context_identity(path));
    // Sections retain their authored value positions in the original file.
    match markdown.source_text() {
        Some(text) => generated.with_frontmatter_authored_in(path, text),
        None => generated,
    }
}

/// The authored home of the body [`document_for_mode`] generates for an
/// inline run: the source file's `prompt` property.
///
/// That body has no file of its own, so Darkmatter numbers its commands and
/// directives from the generated document (frontmatter included, or the
/// body after earlier stages rewrote it) and reports their failures against
/// a context showing generated text. Neither is a position in the file, and
/// no line of the YAML text is proven to be the directive's, so a published
/// origin of the generated body is moved to the source file's `prompt`
/// property with no line or excerpt.
///
/// A failure is the generated body's when its context carries the identity
/// [`document_for_mode`] gave that document (Darkmatter keeps it through
/// interpolation, block removal, and every other rewrite), or, for a
/// `::shell-block` error, when it names the source file, which an inline run
/// composes only as that body. A transcluded child keeps its own: a local
/// child names its file, a remote one is file-less without the identity.
/// Commands of frontmatter `$(...)` values keep their own origins too.
///
/// Covered: every location-bearing shell-expansion failure (`::shell`, and a
/// `::shell-block` command's cause), `::shell-block` option, parse, and
/// command errors, page-block (`::block`, block pairing, `when=`) errors,
/// transclusion directive errors that name a generated line, `::map` /
/// `::filter` failures (Darkmatter names their site by the same identity),
/// `::toc-linking` and `::file-links` failures (Darkmatter names their
/// document by it), and the site of a failure inside a repeated copy, whose
/// wrapped failure is translated by the same rules. A block-pairing reason
/// is published without the secondary line Darkmatter keeps beside it.
///
/// Only published copies move. Darkmatter's discovery and execution still
/// compare the generated body with itself, so the guard that refuses a command
/// discovery never saw is untouched.
pub(crate) struct PromptOrigin<'a> {
    path: &'a Path,
    text: &'a str,
}

impl<'a> PromptOrigin<'a> {
    /// The prompt origin of an inline run of `source`; `None` for a chained
    /// run, whose body is the file's own.
    pub(crate) fn for_mode(mode: CompositionMode, path: &'a Path, text: &'a str) -> Option<Self> {
        matches!(mode, CompositionMode::InlineFrontmatterPrompt).then_some(Self { path, text })
    }

    /// The context identity of the body generated from `path`'s `prompt`.
    fn context_identity(path: &Path) -> PathBuf {
        PathBuf::from(format!("<prompt of {}>", biscuit_file::to_forward_slash_string(path)))
    }

    const PROPERTY: &'static str = "prompt";

    fn origin() -> darkmatter::markdown::compose::ShellCommandOrigin {
        darkmatter::markdown::compose::ShellCommandOrigin::Frontmatter { key: Self::PROPERTY.to_string(), line: None }
    }

    fn is_source(&self, file: &Path) -> bool {
        file == self.path
            || matches!(
                (biscuit_file::canonicalize_simplified(file), biscuit_file::canonicalize_simplified(self.path)),
                (Ok(left), Ok(right)) if left == right
            )
    }

    /// Whether `ctx` is the generated document's: it carries the generated
    /// document's identity, or names this file while showing text that is
    /// not the file's (a context built from the request's source path).
    fn is_generated(&self, ctx: &biscuit_terminal::errors::SourceContext) -> bool {
        self.is_identity(&ctx.absolute) || (self.is_source(&ctx.absolute) && &*ctx.content != self.text)
    }

    /// Whether `document` is the generated document's identity. Unlike the
    /// source file, which a `::file` of the source names too, only the
    /// generated document carries it.
    fn is_identity(&self, document: &Path) -> bool {
        document == Self::context_identity(self.path)
    }

    /// Move a discovered site of the generated body to the `prompt` property.
    pub(crate) fn site(&self, source_file: &Path, origin: &mut darkmatter::markdown::compose::ShellCommandOrigin) {
        if self.is_source(source_file) && origin.is_body() {
            *origin = Self::origin();
        }
    }

    /// Report a shell failure of the generated document against the source
    /// file, and one of its generated body against the `prompt` property.
    /// Whether it moved.
    fn shell_error(&self, error: &mut darkmatter::markdown::compose::ShellExpansionError) -> bool {
        let Some((ctx, origin)) = error.location_mut() else {
            return false;
        };
        if !self.is_generated(ctx) {
            return false;
        }
        let absolute = biscuit_file::canonicalize_simplified(self.path).unwrap_or_else(|_| self.path.to_path_buf());
        *ctx = biscuit_terminal::errors::SourceContext::new(absolute, self.path.to_path_buf(), self.text);
        if origin.is_body() {
            *origin = Self::origin();
        }
        true
    }

    /// Drop the line of a warning the generated document reported: it counts
    /// the generated document, not the file. A child's warning keeps its own.
    fn warning(&self, warning: &mut darkmatter::markdown::compose::ComposeWarning) {
        if warning.document().is_none_or(|document| self.is_source(document)) {
            warning.line_number = None;
        }
    }

    /// `error` with every published location of the generated body moved to
    /// the source's `prompt` property (see [`PromptOrigin`]).
    pub(crate) fn composition_error(&self, error: CompositionError) -> CompositionError {
        match error {
            CompositionError::ComposeFailed(markdown) => self.markdown_error(markdown, CompositionError::ComposeFailed),
            CompositionError::PreFlightDiscoveryFailed(markdown) => {
                self.markdown_error(markdown, CompositionError::PreFlightDiscoveryFailed)
            }
            CompositionError::ShellExpansionFailed { source_path, mut error } => {
                self.shell_error(&mut error);
                CompositionError::ShellExpansionFailed { source_path, error }
            }
            other => other,
        }
    }

    /// [`Self::composition_error`] for a Darkmatter error `wrap` reports.
    fn markdown_error(&self, error: MarkdownError, wrap: fn(MarkdownError) -> CompositionError) -> CompositionError {
        self.translate(error).map_or_else(|directive| directive, wrap)
    }

    /// `error` with its published locations of the generated body moved to
    /// the `prompt` property, or, for a directive failure Darkmatter located
    /// only in that body, the [`CompositionError::InlinePromptDirectiveFailed`]
    /// it is published as.
    fn translate(&self, error: MarkdownError) -> Result<MarkdownError, CompositionError> {
        let facts = directive_facts(&error);
        self.translate_located(error).map_err(|directive| directive.with_directive_facts(facts))
    }

    fn translate_located(&self, error: MarkdownError) -> Result<MarkdownError, CompositionError> {
        match error {
            MarkdownError::ShellExpansion(mut shell) => {
                self.shell_error(&mut shell);
                Ok(MarkdownError::ShellExpansion(shell))
            }
            MarkdownError::ShellBlock(block) if self.owns_block(&block) => {
                use darkmatter::markdown::compose::ShellBlockError;
                let (message, remedy, command) = match *block {
                    ShellBlockError::Parse { message, .. } => {
                        (message, "write the block's parameters as `key=\"value\"`, not `--flag`".to_string(), None)
                    }
                    ShellBlockError::Unterminated { opening_text, .. } => {
                        (unclosed(&opening_text), "close the block with `::end-block`".to_string(), None)
                    }
                    ShellBlockError::Command { mut source, .. } => {
                        self.shell_error(&mut source);
                        (source.to_string(), "correct the block's command".to_string(), Some(source))
                    }
                };
                Err(self.directive_error(message, remedy, command))
            }
            MarkdownError::Collection(collection)
                if collection.site().is_some_and(|site| self.is_generated_source(&site.source)) =>
            {
                let path = collection.iteration_path();
                let reason = match &*collection {
                    darkmatter::markdown::compose::collection_blocks::CollectionError::Malformed { message, .. } => {
                        message.clone()
                    }
                    other => other.to_string(),
                };
                Err(self.directive_error(
                    with_iteration(reason, &path),
                    "correct the `::map`/`::filter` block".to_string(),
                    None,
                ))
            }
            MarkdownError::TocLinking(toc) if toc.document().is_some_and(|document| self.is_identity(document)) => {
                use darkmatter::markdown::compose::TocLinkingError;
                let error = self.directive_error(toc.reason(), toc.remedy(), None);
                // The generated body's line and identity stay out of the
                // kept cause, as they stay out of `message`.
                Err(match toc {
                    TocLinkingError::Unresolved { targets, failure, glob_hint, .. } => {
                        error.with_directive_cause(MarkdownError::TocLinking(TocLinkingError::Unresolved {
                            targets,
                            line: 0,
                            failure,
                            glob_hint,
                            document: None,
                            authored: None,
                        }))
                    }
                    _ => error,
                })
            }
            MarkdownError::FileLinks(links) if links.document().is_some_and(|document| self.is_identity(document)) => {
                Err(self.directive_error(links.reason(), links.remedy(), None))
            }
            MarkdownError::InIteration(mut failure) => {
                if failure.location.as_deref().is_some_and(|location| self.is_generated_source(location)) {
                    failure.location = None;
                }
                match self.translate(*failure.error) {
                    Ok(inner) => {
                        failure.error = Box::new(inner);
                        Ok(MarkdownError::InIteration(failure))
                    }
                    Err(CompositionError::InlinePromptDirectiveFailed { source_path, property, message, remedy, command, cause, facts }) => {
                        Err(CompositionError::InlinePromptDirectiveFailed {
                            source_path,
                            property,
                            message: with_iteration(message, &failure.iteration_path),
                            remedy,
                            command,
                            cause,
                            facts,
                        })
                    }
                    Err(other) => Err(other),
                }
            }
            error => match self.directive_reason(&error) {
                Some(message) => Err(self.directive_error(message, directive_remedy(&error), None)),
                None => Ok(error),
            },
        }
    }

    /// Whether a Darkmatter location is in the generated body.
    fn is_generated_source(&self, source: &darkmatter::markdown::SourceRef) -> bool {
        use darkmatter::markdown::SourceRef;
        match source {
            SourceRef::OnDisk(ctx) | SourceRef::OnDiskSpan { context: ctx, .. } => self.is_generated(ctx),
            SourceRef::Supplied { .. } | SourceRef::Effective { .. } => false,
        }
    }

    fn directive_error(
        &self,
        message: String,
        remedy: String,
        command: Option<Box<darkmatter::markdown::compose::ShellExpansionError>>,
    ) -> CompositionError {
        CompositionError::InlinePromptDirectiveFailed {
            source_path: self.path.to_path_buf(),
            property: Self::PROPERTY.to_string(),
            message,
            remedy,
            command,
            cause: None,
            facts: None,
        }
    }

    /// Whether a `::shell-block` error is the generated body's: Darkmatter
    /// names the composed document's file on every one, and an inline run
    /// composes this file only as that body: the generated document enters
    /// the transclusion ancestry as this file, so a `::file` of it is a cycle.
    fn owns_block(&self, error: &darkmatter::markdown::compose::ShellBlockError) -> bool {
        use darkmatter::markdown::compose::ShellBlockError;
        let (ShellBlockError::Parse { source_file, .. }
        | ShellBlockError::Unterminated { source_file, .. }
        | ShellBlockError::Command { source_file, .. }) = error;
        source_file.as_deref().is_some_and(|file| self.is_source(file))
    }

    /// The position-free reason of a page-block or transclusion directive
    /// failure of the generated body; `None` for any other error, or a
    /// child's.
    fn directive_reason(&self, error: &MarkdownError) -> Option<String> {
        use darkmatter::markdown::compose::TransclusionError;
        use darkmatter::markdown::compose::conditions::ConditionError;
        use darkmatter::markdown::compose::page_blocks::PageBlockError;
        let condition = |expr: &str, reason: &dyn std::fmt::Display| format!("condition `{expr}` failed: {reason}");
        match error {
            MarkdownError::PageBlock(block) => match block.as_ref() {
                PageBlockError::ParseDirective { ctx, message, .. } if self.is_generated(ctx) => Some(message.clone()),
                PageBlockError::UnmatchedEnd { ctx, .. } if self.is_generated(ctx) => {
                    Some("`::end-block` has no block to close".to_string())
                }
                PageBlockError::UnterminatedBlock { ctx, opening_text, .. } if self.is_generated(ctx) => {
                    Some(unclosed(opening_text))
                }
                PageBlockError::Condition(failure) => match failure.as_ref() {
                    ConditionError::Parse { ctx, expr, message, .. } if self.is_generated(ctx) => {
                        Some(condition(expr, message))
                    }
                    ConditionError::Eval { ctx, expr, cause, .. } if self.is_generated(ctx) => Some(condition(expr, cause)),
                    _ => None,
                },
                _ => None,
            },
            MarkdownError::Transclusion(transclusion) => match transclusion.as_ref() {
                TransclusionError::ParseDirective { ctx, message, .. } if self.is_generated(ctx) => Some(message.clone()),
                TransclusionError::InvalidReference { ctx, reference, directive_kind, .. } if self.is_generated(ctx) => {
                    Some(format!("invalid {} reference `{reference}`", directive_kind.as_str()))
                }
                TransclusionError::ConditionParse { ctx, expr, message, .. } if self.is_generated(ctx) => {
                    Some(condition(expr, message))
                }
                TransclusionError::ConditionEval { ctx, expr, cause, .. } if self.is_generated(ctx) => {
                    Some(condition(expr, cause))
                }
                TransclusionError::InvalidFrontmatterAssignment { ctx, raw, reason, .. } if self.is_generated(ctx) => {
                    Some(format!("invalid frontmatter assignment on `::file`: {reason} (value: {raw})"))
                }
                TransclusionError::InvalidReassignedFrontmatterProperty { ctx, name, .. } if self.is_generated(ctx) => {
                    Some(format!("invalid reassigned frontmatter property `{name}` on `::file`"))
                }
                _ => None,
            },
            _ => None,
        }
    }
}

/// The grammar rule and operands of Darkmatter's own `directive/malformed`
/// event for `error`, without its reason, position, or parser words; `None`
/// when Darkmatter classifies the failure in another family.
fn directive_facts(error: &MarkdownError) -> Option<Box<serde_json::Map<String, serde_json::Value>>> {
    let records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error);
    let occurrence = records.iter().find_map(|record| record.event.occurrence())?;
    if occurrence.facts().classification.as_str() != "directive/malformed" {
        return None;
    }
    let kept: serde_json::Map<String, serde_json::Value> = occurrence.facts().detail().as_object()?.iter()
        .filter(|(field, _)| matches!(field.as_str(), "directive" | "failure" | "option" | "other_option" | "expected" | "found" | "syntax" | "text"))
        .map(|(field, value)| (field.clone(), value.clone()))
        .collect();
    (!kept.is_empty()).then(|| Box::new(kept))
}

/// The remedy of a page-block or transclusion directive failure
/// [`PromptOrigin::directive_reason`] reads: Darkmatter's own, the one its
/// block and record show, so the inline prompt's report keeps the fix.
fn directive_remedy(error: &MarkdownError) -> String {
    error.remedy().into_fix().unwrap_or_else(|| "correct the directive".to_string())
}

/// The reason an unclosed block reports, without its line.
fn unclosed(opener: &str) -> String {
    format!("`{opener}` is never closed with `::end-block`")
}

/// `message` with the original items of the `::map` / `::filter` copy it
/// failed in, which are positions in the data, not in any text.
fn with_iteration(message: String, path: &darkmatter::markdown::compose::expression::iteration::IterationPath) -> String {
    if path.is_empty() { message } else { format!("{message} at {path}") }
}

use super::error::{CompositionError, InlinePromptInput};
use super::guardrails::{load_or_create_guardrails, retired_custom_guardrails_path};
use super::lifecycle::{
    claudine_registry, validate_no_err_in_no_error_events,
    validate_no_nested_spans_in_literals,
};
use super::hints::{ParsedAgentHint, parse_agent_hint_full, parse_interactive_hint, parse_model_hint, parse_yolo_hint};
use super::guardrails::render_guardrails;
use super::types::{
    CompositionClosurePlan, CompositionMode, EffectiveSelectionHints, InlineClosurePlan,
    LaunchSchema, PreparedComposition, ResolvedCompositionSource,
};
use super::schema::SchemaUse;

/// Whether a dry run's preparation (`options.passive`), whose deferrals
/// `recording` holds, left a `prologue:` or `epilogue:` unread because the
/// field or its target is unavailable. The section adds nothing to
/// the passive composition, though the real run includes whatever it
/// names, so an empty result there proves no empty prompt.
fn section_deferred(options: &PrepareOptions, recording: Option<&DeferralScope>) -> bool {
    use darkmatter::markdown::compose::passive::DeferredConstruct;
    options.passive.is_some() && recording.is_some_and(|recording| {
        recording.deferrals().iter().any(|deferral| {
            deferral.construct == DeferredConstruct::Transclusion
                && matches!(deferral.key.as_deref(), Some("prologue" | "epilogue"))
        })
    })
}

/// Why a composed prompt is empty, using the composer's evidence.
fn empty_body_cause(
    authored: &str,
    rendered: &str,
    report: &darkmatter::markdown::compose::ComposeReport,
) -> darkmatter::findings::EmptyBodyCause {
    darkmatter::findings::EmptyBodyCause::classify_composed(authored, rendered, report)
        .unwrap_or(darkmatter::findings::EmptyBodyCause::EmptyRendered)
}

fn empty_inline_input(source: &ResolvedCompositionSource, options: &PrepareOptions) -> InlinePromptInput {
    if inline_prompt_override(options.set_overrides.as_ref()).is_some() {
        let lifecycle = options.value_suppliers.get("prompt")
            .is_some_and(|supplier| supplier.site() == darkmatter::markdown::compose::SupplySite::LifecycleAction);
        return if lifecycle {
            InlinePromptInput::LifecycleOverlay
        } else if options.data_override_keys.contains("prompt") {
            InlinePromptInput::Overlay
        } else {
            InlinePromptInput::Caller
        };
    }
    if options.retry_overlay.values().get("prompt").is_some_and(serde_json::Value::is_string) {
        return InlinePromptInput::LifecycleOverlay;
    }
    InlinePromptInput::Frontmatter { position: authored_prompt_position(source) }
}

fn authored_prompt_position(source: &ResolvedCompositionSource) -> Option<(usize, usize)> {
    use biscuit_file::yaml::{YamlPathSegment, locate_yaml_key, locate_yaml_value};

    let text = source.original_text.strip_prefix('\u{feff}').unwrap_or(&source.original_text);
    let (yaml, first_line) = if super::is_yaml_source(&source.resolved_path) {
        (text, 1)
    } else {
        let frontmatter = biscuit_file::frontmatter::extract_frontmatter_block(text).ok()??;
        (frontmatter.yaml, frontmatter.yaml_base_line)
    };
    let key = [YamlPathSegment::Key("prompt".into())];
    let offset = locate_yaml_value(yaml, &key).map(|value| value.span.start)
        .or_else(|| locate_yaml_key(yaml, &key).map(|span| span.start))?;
    biscuit_file::source_position(yaml, offset).map(|(line, column)| (line + first_line - 1, column))
}

/// Prepare a direct (chained) composition with effective frontmatter.
///
/// Composes the entire document through Darkmatter and extracts the
/// effective frontmatter from the composed state. The prompt exports plain
/// Markdown, retaining component fallbacks without internal render metadata.
/// The closure is [`CompositionClosurePlan::Direct`] — no file mutation occurs.
pub fn prepare_direct(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
) -> Result<PreparedComposition, CompositionError> {
    prepare_direct_with_prompt(source, options, PromptSource::ComposedBody)
}

/// [`prepare_direct`] with an explicit prompt-source stage.
///
/// Split out for the canonical service's passthrough entry, where the document
/// is composed for its effective frontmatter but the prompt came from argv or
/// stdin.
pub(super) fn prepare_direct_with_prompt(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    prompt_source: PromptSource,
) -> Result<PreparedComposition, CompositionError> {
    prepare_direct_on(source, options, prompt_source, BodyCommands::Run, None, false)
}

/// [`prepare_direct_with_prompt`] with an optional [`ResolvedIdentitySelector`].
pub(super) fn prepare_direct_with_prompt_selecting(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    prompt_source: PromptSource,
    select: Option<&ResolvedIdentitySelector<'_>>,
) -> Result<PreparedComposition, CompositionError> {
    prepare_direct_on(source, options, prompt_source, BodyCommands::Run, select, false)
}

/// Chooses the launch identity a document's body renders with, from the
/// selection hints of its resolved frontmatter.
///
/// Called once per compose, after every frontmatter value is resolved (a
/// frontmatter `$( … )` included) and before the body renders. It returns the
/// context identity and environment overrides for the body and later
/// re-preparations. The model identity supplies `ctx.model` without
/// modifying the captured model environment. Frontmatter values that read
/// `env.AGENT`/`env.MODEL` have already resolved. Hints the frontmatter cannot
/// parse skip the call; the preparation then reports them. An error ends the
/// preparation before the body renders.
pub type ResolvedIdentitySelector<'s> = dyn Fn(&EffectiveSelectionHints) -> Result<ResolvedIdentity, CompositionError>
    + 's;

/// The context identity and environment overrides selected for a document.
pub struct ResolvedIdentity {
    /// Values exposed through the composition environment.
    pub env: BTreeMap<String, String>,
    /// The display identity of the resolved model.
    pub model: Option<String>,
}

impl ResolvedIdentity {
    /// Install only this identity's overrides, restoring removed environment
    /// keys from the document's capture.
    pub fn install(
        &self, context: &mut ComposeContext, prior: &BTreeMap<String, String>,
        captured: Option<&crate::invocation_context::DocumentEnvironment>,
    ) {
        replace_env_overrides(context.env_mut(), prior, &self.env, captured);
        context.set_model_identity(self.model.clone());
    }
}

/// Replace the `installed` composition overrides in `env` with `overrides`: a
/// key only `installed` set returns to its `captured` value, or is unset.
pub fn replace_env_overrides(
    env: &mut std::collections::HashMap<String, String>,
    installed: &BTreeMap<String, String>,
    overrides: &BTreeMap<String, String>,
    captured: Option<&crate::invocation_context::DocumentEnvironment>,
) {
    for key in installed.keys().filter(|key| !overrides.contains_key(*key)) {
        match captured.and_then(|captured| captured.get(key)) {
            Some(value) => {
                env.insert(key.clone(), value.to_string());
            }
            None => {
                env.remove(key);
            }
        }
    }
    env.extend(overrides.iter().map(|(key, value)| (key.clone(), value.clone())));
}

/// What [`ResolvedIdentitySelector`] chose inside one compose: the
/// environment the body rendered with and the overrides that produced it.
struct SelectedIdentity {
    context: ComposeContext,
    overrides: BTreeMap<String, String>,
}

/// Composes `markdown` for `request`, running `select` between its resolved
/// frontmatter and its body.
fn compose_selecting(
    markdown: &Markdown,
    request: &ComposeRequest,
    source_path: &std::path::Path,
    options: &PrepareOptions,
    select: Option<&ResolvedIdentitySelector<'_>>,
) -> Result<(Markdown, darkmatter::markdown::compose::ComposeReport, Option<SelectedIdentity>), CompositionError> {
    let Some(select) = select else {
        let (composed, report) = recording_triggers(markdown.compose_with_warnings(request), source_path, options)?;
        return Ok((composed, report, None));
    };
    let captured = options
        .invocation_context
        .as_ref()
        .map(crate::invocation_context::InvocationContext::document_environment);
    let mut failure = None;
    let mut selected = None;
    let result = markdown.compose_with_context_hook(request, &mut |frontmatter, context| {
        let Ok(mut hints) = super::parse_selection_hints_from_frontmatter(frontmatter) else {
            return Ok(());
        };
        if let Err(error) = apply_model_input(&mut hints, markdown.frontmatter(), options) {
            failure = Some(error);
            return Err(MarkdownError::Transform("launch model selection failed".to_string()));
        }
        match select(&hints) {
            Ok(identity) => {
                identity.install(context, &options.env_overrides, captured);
                selected = Some(SelectedIdentity { context: context.clone(), overrides: identity.env });
                Ok(())
            }
            Err(error) => {
                failure = Some(error);
                Err(MarkdownError::Transform("launch identity selection failed".to_string()))
            }
        }
    });
    if let Some(error) = failure {
        return Err(error);
    }
    let (composed, report) = result.map_err(|e| map_compose_error(source_path, e))?;
    options.trigger_findings().record_compose_warnings(&report.warnings);
    Ok((composed, report, selected))
}

/// A composition's outcome, after recording the invalid schema triggers it
/// reported (a transcluded child's included) in the preparation's trigger
/// record, also when the composition failed.
fn recording_triggers(
    outcome: Result<(Markdown, darkmatter::markdown::compose::ComposeReport), Box<darkmatter::markdown::compose::ComposeFailure>>,
    source_path: &std::path::Path,
    options: &PrepareOptions,
) -> Result<(Markdown, darkmatter::markdown::compose::ComposeReport), CompositionError> {
    match outcome {
        Ok((composed, report)) => {
            options.trigger_findings().record_compose_warnings(&report.warnings);
            Ok((composed, report))
        }
        Err(failure) => {
            options.trigger_findings().record_compose_warnings(&failure.warnings);
            Err(map_compose_error(source_path, failure.error))
        }
    }
}

/// Whether a preparation runs the body's `::shell` and `::shell-block`
/// commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BodyCommands {
    Run,
    /// Sequence validation observes the document without running any shell.
    Probe,
    /// The loop seed's read: before the first iteration the `loop` global has
    /// no value, so a body command reading it cannot run yet. Each iteration
    /// runs the body's commands with its own values.
    Defer,
}

impl BodyCommands {
    fn apply(self, options: ComposeOptions) -> ComposeOptions {
        match self {
            Self::Run => options,
            Self::Probe => options
                .disable(darkmatter::markdown::compose::ComposeOperation::FrontmatterShellExpansion)
                .disable(darkmatter::markdown::compose::ComposeOperation::ShellExpansion)
                .disable(darkmatter::markdown::compose::ComposeOperation::ShellBlocks),
            Self::Defer => options
                .disable(darkmatter::markdown::compose::ComposeOperation::ShellExpansion)
                .disable(darkmatter::markdown::compose::ComposeOperation::ShellBlocks),
        }
    }
}

/// Prepare a loop document's seed read: its effective frontmatter and
/// lifecycle before the first iteration, with the body's commands left to
/// the iterations.
///
/// ## Errors
///
/// As [`prepare_direct`] or [`prepare_inline`] for `mode`.
pub fn prepare_loop_seed(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
) -> Result<PreparedComposition, CompositionError> {
    match mode {
        CompositionMode::ChainedDocument => {
            prepare_direct_on(source, options, PromptSource::ComposedBody, BodyCommands::Defer, None, false)
        }
        CompositionMode::InlineFrontmatterPrompt => prepare_inline_on(source, options, BodyCommands::Defer, None, None),
    }
}

/// Prepare a sequence validation probe without executing document shell sites.
/// Schema inputs are prevalidated by the caller; shell-produced values wait for execution.
///
/// ## Errors
/// Returns the same document errors as the corresponding direct or inline preparation.
pub fn prepare_sequence_probe(
    source: &ResolvedCompositionSource,
    mut options: PrepareOptions,
    mode: CompositionMode,
) -> Result<PreparedComposition, CompositionError> {
    options.defer_schema_verdict = true;
    match mode {
        CompositionMode::ChainedDocument => prepare_direct_on(source, options, PromptSource::ComposedBody, BodyCommands::Probe, None, false),
        CompositionMode::InlineFrontmatterPrompt => prepare_inline_on(source, options, BodyCommands::Probe, None, None),
    }
}

/// The selection hints `source`'s effective frontmatter names under
/// `options`, read before it composes so the identity the launch selects from
/// them can be installed in the environment its frontmatter resolves with.
/// The body's environment is chosen inside the full preparation instead (see
/// [`ResolvedIdentitySelector`]), where a frontmatter `$( … )` has run.
///
/// Composes the frontmatter surface only, with frontmatter `$(...)`
/// expansion disabled: no shell, no transclusion, and no body directive runs,
/// so the full preparation that follows is the only one with effects. Records
/// no compose operation and no prepared-context consumer.
///
/// ## Returns
///
/// `None` when the read cannot decide the hints the full preparation will
/// see: an `agent` or `model` still carries a shell substitution only that
/// preparation runs, or the read fails (the full preparation reports the
/// error with its own diagnostic).
#[must_use]
pub fn read_selection_hints(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
) -> Option<EffectiveSelectionHints> {
    let mut ctx = derive_compose_context(source, options);
    for (key, value) in &options.env_overrides {
        ctx.env_mut().insert(key.clone(), value.clone());
    }
    let compose_opts = canonical_compose_options(source, &ctx, options, SchemaUse::Prompt).ok()?
        .with_deferred_schema_verdict(true)
        .only_frontmatter_surface()
        .disable(darkmatter::markdown::compose::ComposeOperation::FrontmatterShellExpansion)
        .with_pre_approved_commands(
            darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals::new(),
        );
    let request = prepared_request(compose_opts, options).ok()?;
    let (composed, _report) = source.markdown.compose_with(&request).ok()?;
    let frontmatter = composed.frontmatter();
    let shell_dependent = ["agent", "model"].iter().any(|key| {
        frontmatter
            .as_map()
            .get(*key)
            .is_some_and(|value| value.to_string().contains("$("))
    });
    if shell_dependent {
        return None;
    }
    let mut hints = super::parse_selection_hints_from_frontmatter(frontmatter).ok()?;
    apply_model_input(&mut hints, source.markdown.frontmatter(), options).ok()?;
    Some(hints)
}

/// Compose `source`'s document values alone, for a sequence document's
/// owner preparation ([`crate::composition::sequence::document`]).
///
/// The canonical assembly narrowed to the frontmatter surface, with frontmatter
/// `$( … )` expansion disabled, so nothing runs and the body is never read: a
/// value that a shell produces keeps its authored text. Caller layers, schema
/// coercion and defaults, and interpolation apply as they would to the
/// document's full preparation. The returned composition carries no prompt,
/// lifecycle, or selection hints and is never launched; the schema layer
/// ([`crate::composition::schema`]) judges it like any other.
pub(super) fn prepare_values_on(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
    schema_use: SchemaUse,
) -> Result<PreparedComposition, CompositionError> {
    observe_prepared_context(
        &options,
        crate::invocation_context::PreparedContextConsumer::EffectiveFrontmatter,
    );
    let mut ctx = derive_compose_context(source, &options);
    for (key, value) in &options.env_overrides {
        ctx.env_mut().insert(key.clone(), value.clone());
    }
    let compose_opts = canonical_compose_options(source, &ctx, &options, schema_use)?
        .only_frontmatter_surface()
        .disable(darkmatter::markdown::compose::ComposeOperation::FrontmatterShellExpansion)
        .with_pre_approved_commands(
            darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals::new(),
        );
    let request = prepared_request(compose_opts, &options)?;
    let recording = preparation_record(&request);
    let input_layers = super::CallerInputLayers::from_options(&options);
    let (composed, report) =
        recording_triggers(source.markdown.compose_with_warnings(&request), &source.resolved_path, &options)?;
    let effective_frontmatter = frontmatter_to_value(composed.frontmatter());
    let launch_schema =
        resolve_launch_schema(source, &effective_frontmatter, &options, schema_use, &request, recording.as_ref())?;
    let (value_winners, isolated_keys) = super::child_inputs::sender_authority(&report, source, &options.file_resolution_context);
    Ok(PreparedComposition {
        mode,
        entry: DocumentEntryReason::Direct,
        schema_verdict_deferred: options.defer_schema_verdict,
        resolved_path: source.resolved_path.clone(),
        source_repo_root: options.source_repo_root.clone(),
        prompt: String::new(),
        effective_frontmatter,
        selection_hints: EffectiveSelectionHints::default(),
        closure: CompositionClosurePlan::Direct,
        launch_schema,
        lifecycle: super::lifecycle::LifecycleConfig::default(),
        compose_perf: report.perf,
        dropped_optionals: Vec::new(),
        warnings: crate::diagnostics::user_events::attributed_warnings(report.warnings.clone()),
        input_layers,
        compose_context: ctx,
        file_values: report.file_values,
        value_winners,
        isolated_keys,
        attempt_pid: options.attempt_pid.clone(),
        document_epoch: options.document_epoch,
    })
}

/// Prepare an ordinary later pass of a document loop from its retained source,
/// reaching no launch verdict ([`super::SchemaStage::SkipLaunchVerdict`]).
///
/// An inline pass reads the deliverable once, here, before any composition
/// effect: those bytes are the pass's reconciliation baseline (what the
/// provider must change), while the prompt, lifecycle, provenance, and schema
/// come from the retained `source`.
///
/// ## Errors
///
/// [`CompositionError::InlineArtifactUnreadable`] when the inline deliverable
/// cannot be read, and otherwise the errors of the mode's preparer.
pub(super) fn prepare_loop_iteration(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
    prompt_source: PromptSource,
    select: Option<&ResolvedIdentitySelector<'_>>,
) -> Result<PreparedComposition, CompositionError> {
    match mode {
        CompositionMode::ChainedDocument => {
            prepare_direct_on(source, options, prompt_source, BodyCommands::Run, select, true)
        }
        CompositionMode::InlineFrontmatterPrompt => {
            let baseline = std::fs::read_to_string(&source.resolved_path).map_err(|error| {
                CompositionError::InlineArtifactUnreadable {
                    path: source.resolved_path.clone(),
                    source: error,
                }
            })?;
            prepare_inline_on(source, options, BodyCommands::Run, select, Some(&baseline))
        }
    }
}

fn prepare_direct_on(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    prompt_source: PromptSource,
    body_commands: BodyCommands,
    select: Option<&ResolvedIdentitySelector<'_>>,
    // An ordinary later loop pass: Darkmatter applies defaults and coercion
    // but reaches no verdict, without marking one pending.
    skip_launch_verdict: bool,
) -> Result<PreparedComposition, CompositionError> {
    let override_keys = top_level_override_keys(options.set_overrides.as_ref());
    if let Some((key, replacement)) =
        super::lifecycle::scan_removed_validation_keys(&frontmatter_to_value(source.markdown.frontmatter()))
    {
        return Err(CompositionError::RemovedValidationKey {
            source_path: source.resolved_path.clone(),
            key,
            replacement: replacement.to_string(),
        });
    }
    reject_removed_loop_reads_in_source(source)?;
    reject_removed_sequence_reads_in_source(source, &options, None)?;
    if matches!(&prompt_source, PromptSource::ComposedBody) {
        observe_prepared_context(
            &options,
            crate::invocation_context::PreparedContextConsumer::Body,
        );
    }
    observe_prepared_context(
        &options,
        crate::invocation_context::PreparedContextConsumer::EffectiveFrontmatter,
    );
    // Reuse the single composition-start snapshot when the caller supplied one
    // (so body, preflight, and lifecycle share one `ctx.*`/`env.*` capture);
    // otherwise derive one from the launch anchor.
    let mut ctx = derive_compose_context(source, &options);
    for (key, value) in &options.env_overrides {
        ctx.env_mut().insert(key.clone(), value.clone());
    }
    let compose_request = prepared_request(
        body_commands
            .apply(canonical_compose_options(source, &ctx, &options, SchemaUse::Prompt)?)
            .with_deferred_schema_verdict(options.defer_schema_verdict || skip_launch_verdict),
        &options,
    )?;
    // Retain the caller's inputs so a later canonical preparation of this or a
    // proxied document re-applies exactly them.
    let recording = preparation_record(&compose_request);
    let mut input_layers = super::CallerInputLayers::from_options(&options);
    if let Some(invocation) = options.invocation_context.as_ref() {
        invocation.record_compose_operation();
    }
    let (composed, report, selected) =
        compose_selecting(&source.markdown, &compose_request, &source.resolved_path, &options, select)?;
    if let Some(selected) = selected {
        ctx = selected.context;
        input_layers.env_overrides = selected.overrides;
    }

    let prompt = match prompt_source {
        PromptSource::ComposedBody => {
            let prompt = darkmatter::markdown::render_tree::embedded::without_embedded_metadata(
                composed.content(),
            );
            if prompt.trim().is_empty() && !options.allow_empty_body && !section_deferred(&options, recording.as_ref()) {
                return Err(CompositionError::ComposedBodyEmpty {
                    source_path: source.resolved_path.clone(),
                    mode: CompositionMode::ChainedDocument,
                    inline_input: None,
                    provided_overrides: override_keys,
                    cause: empty_body_cause(source.markdown.content(), &prompt, &report),
                });
            }
            prompt
        }
        // The composed body is not the prompt here, so its emptiness says
        // nothing about whether the caller supplied a request.
        PromptSource::Supplied(prompt) => prompt,
    };

    let effective_frontmatter = frontmatter_to_value(composed.frontmatter());
    let (selection_hints, lifecycle) =
        effective_surface(&composed, &effective_frontmatter, &report.file_values, &ctx, source, &options)?;

    // Resolved after a successful compose so a schema that cannot be prepared
    // keeps surfacing through the composer's own typed failure.
    let launch_schema =
        resolve_launch_schema(source, &effective_frontmatter, &options, SchemaUse::Prompt, &compose_request, recording.as_ref())?;
    let lifecycle_warnings = super::lifecycle::reject_incompatible_calls(
        &effective_frontmatter,
        &lifecycle,
        &source.resolved_path,
        Some(&source.original_text),
        launch_schema.as_ref().map(|schema| &schema.effective),
    )?;
    let source_repo_root = options.source_repo_root.clone();

    let (value_winners, isolated_keys) = super::child_inputs::sender_authority(&report, source, &options.file_resolution_context);
    Ok(PreparedComposition {
        mode: CompositionMode::ChainedDocument,
        entry: DocumentEntryReason::Direct,
        schema_verdict_deferred: options.defer_schema_verdict,
        resolved_path: source.resolved_path.clone(),
        source_repo_root,
        prompt,
        effective_frontmatter,
        selection_hints,
        closure: CompositionClosurePlan::Direct,
        launch_schema,
        lifecycle,
        compose_perf: report.perf,
        dropped_optionals: Vec::new(),
        warnings: crate::diagnostics::user_events::attributed_warnings(lifecycle_warnings.into_iter().chain(report.warnings.iter().cloned()).collect()),
        input_layers,
        compose_context: ctx,
        file_values: report.file_values,
        value_winners,
        isolated_keys,
        attempt_pid: options.attempt_pid.clone(),
        document_epoch: options.document_epoch,
    })
}

/// Prepare an inline composition with effective frontmatter.
///
/// The delivered `prompt` is read from the effective input layer (caller
/// overlay over authored frontmatter), composed as the body of a temporary
/// document so it interpolates against the same frontmatter, and wrapped in
/// the file-aware header and guardrails. Component fallbacks are exported as
/// plain Markdown without internal render metadata. The schema verdict is judged
/// at [`simplified_schema::SchemaPhase::Launch`], as for every agent prompt
/// ([`SchemaUse::Prompt`]): a `required; eager` property must be present and
/// valid, while an eager-only or required-but-not-eager property may stay
/// absent for the agent to supply.
pub fn prepare_inline(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
) -> Result<PreparedComposition, CompositionError> {
    prepare_inline_on(source, options, BodyCommands::Run, None, None)
}

/// [`prepare_inline`] with an optional [`ResolvedIdentitySelector`].
pub(super) fn prepare_inline_selecting(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    select: Option<&ResolvedIdentitySelector<'_>>,
) -> Result<PreparedComposition, CompositionError> {
    prepare_inline_on(source, options, BodyCommands::Run, select, None)
}

fn prepare_inline_on(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    body_commands: BodyCommands,
    select: Option<&ResolvedIdentitySelector<'_>>,
    // An ordinary later loop pass's live deliverable bytes
    // ([`prepare_loop_iteration`]); `None` takes the baseline from `source`.
    // `Some` also skips the launch verdict, as `prepare_direct_on`'s flag does.
    live_baseline: Option<&str>,
) -> Result<PreparedComposition, CompositionError> {
    let skip_launch_verdict = live_baseline.is_some();
    let baseline_text = live_baseline.unwrap_or(&source.original_text);
    let override_keys = top_level_override_keys(options.set_overrides.as_ref());
    let fm = source.markdown.frontmatter();
    if let Some((key, replacement)) =
        super::lifecycle::scan_removed_validation_keys(&frontmatter_to_value(fm))
    {
        return Err(CompositionError::RemovedValidationKey {
            source_path: source.resolved_path.clone(),
            key,
            replacement: replacement.to_string(),
        });
    }
    reject_removed_loop_reads_in_source(source)?;
    reject_removed_sequence_reads_in_source(source, &options, None)?;
    // Before composition (which runs frontmatter `$(…)`) and the guardrail
    // write: a baseline the closure could never stamp must not reach a launch
    // or a preview. Passing says nothing about the document after the agent
    // edits it; the closure still validates and rolls back.
    super::closure::rehearse_inline_baseline(&source.resolved_path, baseline_text, chrono::Utc::now()).map_err(
        |source_error| CompositionError::InlineBaselineUnstampable {
            path: source.resolved_path.clone(),
            source: Box::new(source_error),
        },
    )?;

    let temp_md = document_for_mode(
        &source.markdown,
        &source.resolved_path,
        CompositionMode::InlineFrontmatterPrompt,
        options.set_overrides.as_ref(),
        options.passive.as_ref(),
    )?;

    observe_prepared_context(
        &options,
        crate::invocation_context::PreparedContextConsumer::Body,
    );
    observe_prepared_context(
        &options,
        crate::invocation_context::PreparedContextConsumer::EffectiveFrontmatter,
    );
    // Reuse the single composition-start snapshot when supplied; see
    // `prepare_direct`.
    let mut ctx = derive_compose_context(source, &options);
    for (key, value) in &options.env_overrides {
        ctx.env_mut().insert(key.clone(), value.clone());
    }
    // Retain the composed context so pre-flight shell resolution (C3) can build
    // an early-binding lookup over the same `ctx.*`/`env.*` state main compose saw.
    let compose_request = prepared_request(
        body_commands
            .apply(canonical_compose_options(source, &ctx, &options, SchemaUse::Prompt)?)
            .with_deferred_schema_verdict(options.defer_schema_verdict || skip_launch_verdict),
        &options,
    )?;
    let recording = preparation_record(&compose_request);
    let mut input_layers = super::CallerInputLayers::from_options(&options);
    if let Some(invocation) = options.invocation_context.as_ref() {
        invocation.record_compose_operation();
    }
    let prompt_origin = PromptOrigin { path: &source.resolved_path, text: &source.original_text };
    let (composed, report, selected) =
        compose_selecting(&temp_md, &compose_request, &source.resolved_path, &options, select)
            .map_err(|error| prompt_origin.composition_error(error))?;
    if let Some(selected) = selected {
        ctx = selected.context;
        input_layers.env_overrides = selected.overrides;
    }

    let effective_frontmatter = frontmatter_to_value(composed.frontmatter());
    let (selection_hints, lifecycle) =
        effective_surface(&composed, &effective_frontmatter, &report.file_values, &ctx, source, &options)?;

    let body = darkmatter::markdown::render_tree::embedded::without_embedded_metadata(
        composed.content(),
    );
    // A prompt the document's own `initialize` rewrites is the run's to
    // know: its stale text is not composed, and nothing proves it empty.
    let prompt_rewritten = rewritten_prompt(options.passive.as_ref(), &source.resolved_path, options.set_overrides.as_ref());
    if let (Some(reason), Some(session)) = (&prompt_rewritten, options.passive.as_ref()) {
        session.record(darkmatter::markdown::compose::passive::Deferral {
            construct: darkmatter::markdown::compose::passive::DeferredConstruct::FrontmatterValue,
            reason: reason.clone(),
            authored: match source.markdown.frontmatter().as_map().get("prompt") {
                Some(serde_json::Value::String(text)) => text.clone(),
                _ => String::new(),
            },
            key: Some("prompt".to_string()),
            line: None,
        });
    }
    if body.trim().is_empty()
        && !options.allow_empty_body
        && prompt_rewritten.is_none()
        && !section_deferred(&options, recording.as_ref())
    {
        // The prompt is the body here: its own text is what was authored.
        return Err(CompositionError::ComposedBodyEmpty {
            source_path: source.resolved_path.clone(),
            mode: CompositionMode::InlineFrontmatterPrompt,
            inline_input: Some(empty_inline_input(source, &options)),
            provided_overrides: override_keys,
            cause: empty_body_cause(temp_md.content(), &body, &report),
        });
    }

    let launch_schema =
        resolve_launch_schema(
            source,
            &effective_frontmatter,
            &options,
            SchemaUse::Prompt,
            &compose_request,
            recording.as_ref(),
        )?;
    let lifecycle_warnings = super::lifecycle::reject_incompatible_calls(
        &effective_frontmatter,
        &lifecycle,
        &source.resolved_path,
        Some(&source.original_text),
        launch_schema.as_ref().map(|schema| &schema.effective),
    )?;
    let source_repo_root = options.source_repo_root.clone();

    // The agent works on the file: it is told which file, what the schema
    // expects of it, and what it must not touch.
    let header = super::inline_prompt::build_inline_prompt_header(
        &source.resolved_path,
        launch_schema.as_ref(),
        &effective_frontmatter,
    );
    // A dry run reads the guardrails but never creates or migrates the file.
    let guardrails_template = if options.passive.is_some() {
        super::guardrails::load_guardrails_passively(source_repo_root.as_deref())
    } else {
        load_or_create_guardrails(source_repo_root.as_deref())
    };
    let retired_guardrails =
        retired_custom_guardrails_path(source_repo_root.as_deref(), &guardrails_template);
    let guardrails = render_guardrails(&guardrails_template, &source.resolved_path);
    let prompt = format!("{header}\n\n{body}\n\n{guardrails}");

    // Capture pre-execution hash for closure
    let original_hash = match live_baseline {
        None => source.markdown.compute_hash(MdHashKind::Simple, &super::closure::inline_hash_options()),
        Some(text) => Markdown::from(text)
            .compute_hash(MdHashKind::Simple, &super::closure::inline_hash_options()),
    };

    let mut warnings = lifecycle_warnings;
    warnings.extend(report.warnings.iter().cloned().map(|mut warning| {
        prompt_origin.warning(&mut warning);
        warning
    }));
    if let Some(path) = retired_guardrails {
        warnings.push(super::guardrails::retired_guardrails_warning(path));
    }

    let (value_winners, isolated_keys) = super::child_inputs::sender_authority(&report, source, &options.file_resolution_context);
    Ok(PreparedComposition {
        mode: CompositionMode::InlineFrontmatterPrompt,
        entry: DocumentEntryReason::Direct,
        schema_verdict_deferred: options.defer_schema_verdict,
        resolved_path: source.resolved_path.clone(),
        source_repo_root,
        prompt,
        effective_frontmatter,
        selection_hints,
        closure: CompositionClosurePlan::Inline(InlineClosurePlan {
            document_path: source.resolved_path.clone(),
            original_document_text: baseline_text.to_string(),
            original_hash,
        }),
        launch_schema,
        lifecycle,
        compose_perf: report.perf,
        dropped_optionals: Vec::new(),
        warnings: crate::diagnostics::user_events::attributed_warnings(warnings),
        input_layers,
        compose_context: ctx,
        file_values: report.file_values,
        value_winners,
        isolated_keys,
        attempt_pid: options.attempt_pid.clone(),
        document_epoch: options.document_epoch,
    })
}

fn apply_model_input(
    hints: &mut EffectiveSelectionHints,
    authored: &darkmatter::markdown::Frontmatter,
    options: &PrepareOptions,
) -> Result<(), CompositionError> {
    use super::ModelInput;
    let overrides = options.overrides_with_retry();
    let defined = overrides.values().get("model");
    if let Some(record) = options.caller_input_records.get("model")
        .filter(|record| record.is_explicit() && !record.raw().is_null())
    {
        if defined != Some(record.raw()) {
            hints.model = parse_model_hint(record.raw())?;
        }
        if hints.model.is_some() {
            hints.model_input = if record.origin().source_path().is_some() { ModelInput::With } else { ModelInput::Caller };
            return Ok(());
        }
    }
    // An explicit `null` clears the key, leaving only a fallback. Otherwise
    // the document's own value, or the live value it inherits, is defined.
    let set = |value: &&serde_json::Value| !value.is_null();
    let cleared = defined.is_some_and(serde_json::Value::is_null);
    let live = defined.filter(set)
        .or_else(|| authored.as_map().get("model").filter(set))
        .or_else(|| options.inherited.as_ref().and_then(|inherited| inherited.values.get("model")).filter(set));
    if cleared || live.is_none() {
        hints.model_input = ModelInput::Default;
        return Ok(());
    }
    // A defined but empty winner (`''`, `[]`) names no model; it still
    // replaced the inherited one, so the ordinary fallback tiers decide.
    Ok(())
}

/// The selection hints and C3-resolved lifecycle surface of one composed
/// frontmatter — the post-compose steps every canonical read shares, so a
/// bootstrap read and a full read of the same frontmatter agree on both.
fn effective_surface(
    composed: &Markdown,
    effective_frontmatter: &serde_json::Value,
    file_values: &darkmatter::markdown::compose::FileValueBindings,
    ctx: &ComposeContext,
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
) -> Result<(EffectiveSelectionHints, super::lifecycle::LifecycleConfig), CompositionError> {
    if let Some((key, replacement)) =
        super::lifecycle::scan_removed_validation_keys(effective_frontmatter)
    {
        return Err(CompositionError::RemovedValidationKey {
            source_path: source.resolved_path.clone(),
            key,
            replacement: replacement.to_string(),
        });
    }
    let agent_full = composed
        .frontmatter()
        .as_map()
        .get("agent")
        .map_or(Ok(ParsedAgentHint::default()), parse_agent_hint_full)?;
    let agent_hint = agent_full.to_agent_hint();
    let model_hint = composed
        .frontmatter()
        .as_map()
        .get("model")
        .map_or(Ok(None), parse_model_hint)?;
    let interactive_hint = composed
        .frontmatter()
        .as_map()
        .get("interactive")
        .map_or(Ok(None), parse_interactive_hint)?;
    let mut selection_hints = EffectiveSelectionHints {
        agent: agent_hint,
        model: model_hint,
        model_input: super::ModelInput::Defined,
        interactive: interactive_hint,
        yolo: composed.frontmatter().as_map().get("yolo").map_or(Ok(None), parse_yolo_hint)?,
        agent_invalid: agent_full.invalid,
        agent_was_list: agent_full.is_list,
    };
    apply_model_input(&mut selection_hints, source.markdown.frontmatter(), options)?;
    // The schema completed `effective_frontmatter` (a `loop:` block's
    // `no_error` defaults); its authored values tell the parser which flags
    // were written.
    let authored_values = authored_lifecycle_values(source, options);
    let mut lifecycle = super::lifecycle::parse_lifecycle_config_with_orders(
        effective_frontmatter,
        &source.resolved_path,
        Some(composed.frontmatter()),
        Some(&authored_values),
    )?;
    // A nested span in a single-pass lifecycle literal can never interpolate;
    // reject it here, before any provider or lifecycle event runs.
    validate_no_nested_spans_in_literals(effective_frontmatter, &lifecycle, &source.resolved_path)?;
    // A read of a retired `_loop_*` name is removed grammar. Checked before
    // pre-flight stamps resolved shell bytes over the authored spans.
    super::lifecycle::bindings::reject_removed_loop_reads_in_lifecycle(
        &source.resolved_path,
        &lifecycle,
    )?;
    reject_removed_sequence_reads_in_source(source, options, Some(&lifecycle))?;
    // Pre-flight shell resolution (C3): resolve each shell command in the
    // deferred lifecycle subtree via DM2 with an early-binding-only lookup
    // and stamp the resolved bytes back so the approved command equals the
    // executed command. Late-binding references (`err`/`timing`/`current`)
    // are rejected with a typed error.
    // A shell command or `set` value with a placeholder is also kept as its
    // authored template, typed by the document's own schema, so approval by
    // shape can run it as one. The schema is read only when one exists.
    let owner_schema = super::lifecycle::shell_template::lifecycle_shell_has_placeholders(&lifecycle)
        .then(|| {
            super::schema::load_authored_schema(
                source,
                options.file_ref_fallback_dir.as_deref(),
                &options.file_resolution_context,
                &options.compose_caller_records(),
            )
            .ok()
            .flatten()
        })
        .flatten();
    let mut lifecycle_options = options.clone();
    lifecycle_options.deferred_shell_roots = super::preflight::lifecycle_document_roots(&source.markdown, &options.deferred_shell_roots);
    super::preflight::resolve_lifecycle_shell_commands_in_sequence(
        &mut lifecycle,
        effective_frontmatter,
        ctx,
        &source.resolved_path,
        &options.file_resolution_context,
        options.file_ref_fallback_dir.as_deref(),
        options.enclosing_loop(is_loop_document(source)),
        owner_schema.as_ref(),
        Some(&lifecycle_options),
        file_values,
    )?;
    // Lifecycle communication/action strings are deferred by design (C1): they
    // keep their `{{ }}` spans through prepare and resolve at event time, where
    // an absent document property is `null`. A read of a global the event
    // declares unavailable is a definite scope violation, so Darkmatter's
    // passive validation rejects it here, in every branch, before any event.
    validate_no_err_in_no_error_events(effective_frontmatter, &lifecycle, &source.resolved_path)?;
    Ok((selection_hints, lifecycle))
}

/// The bootstrap read's context and compose options: the canonical assembly,
/// with the verdict withheld, narrowed to the frontmatter surface.
///
/// Shell expansion is forbidden even when the caller supplied approvals.
fn bootstrap_compose_options(
    source: &ResolvedCompositionSource,
    schema_use: SchemaUse,
    options: &PrepareOptions,
) -> Result<(ComposeContext, ComposeRequest), CompositionError> {
    let mut ctx = derive_compose_context(source, options);
    for (key, value) in &options.env_overrides {
        ctx.env_mut().insert(key.clone(), value.clone());
    }
    let compose_opts =
        canonical_compose_options(source, &ctx, options, schema_use)?
            .with_deferred_schema_verdict(true)
            .only_frontmatter_surface()
            .with_pre_approved_commands(
                darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals::new(),
            );
    Ok((ctx, prepared_request(compose_opts, options)?))
}

/// Reject frontmatter `$(...)` commands before initialization, without reading
/// the body or consulting shell approvals.
///
/// The returned set is empty. Body commands and transclusions remain for the
/// post-initialization audit. The bootstrap composer also enforces an empty
/// command set, so malformed or dynamically shaped expansions fail closed.
///
/// ## Errors
///
/// A discovered command is a lifecycle contract error, not an approval request.
/// Collection failures are diagnosed by the bootstrap composer.
pub fn preflight_bootstrap_shell(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    _approval_options: &crate::harness::ShellApprovalOptions,
) -> Result<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals, CompositionError> {
    observe_prepared_context(
        options,
        crate::invocation_context::PreparedContextConsumer::Preflight,
    );
    let (_ctx, compose_opts) = bootstrap_compose_options(source, SchemaUse::Prompt, options)?;
    let Ok(entries) = darkmatter::markdown::compose::collect_frontmatter_shell_commands(
        &source.markdown,
        &compose_opts,
    ) else {
        return Ok(Default::default());
    };
    if let Some(entry) = entries.first() {
        return Err(CompositionError::LifecycleInvalid {
            property: "initialize".to_string(),
            message: format!("shell expansion `{}` is forbidden in bootstrap frontmatter before initialize; move the command to start or a later event", entry.normalized),
            source_file: source.resolved_path.clone(),
            unknown_field: None,
            expected_fields: Vec::new(),
            fault: super::error::ShapeFault::of(super::error::ShapeRule::BootstrapShell).value(entry.normalized.clone()),
        });
    }
    Ok(Default::default())
}

/// Compose the bootstrap read of one document: effective frontmatter and
/// lifecycle surface, no body. See [`prepare_bootstrap`](super::prepare_bootstrap).
pub(super) fn compose_bootstrap(
    entry: DocumentEntryReason,
    mode: CompositionMode,
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
) -> Result<BootstrapPreparation, CompositionError> {
    if let Some((key, replacement)) =
        super::lifecycle::scan_removed_validation_keys(&frontmatter_to_value(source.markdown.frontmatter()))
    {
        return Err(CompositionError::RemovedValidationKey {
            source_path: source.resolved_path.clone(),
            key,
            replacement: replacement.to_string(),
        });
    }
    reject_removed_loop_reads_in_source(source)?;
    reject_removed_sequence_reads_in_source(source, &options, None)?;
    // The bootstrap composes frontmatter only; recording `Body` would claim a
    // read this stage never performs.
    observe_prepared_context(
        &options,
        crate::invocation_context::PreparedContextConsumer::EffectiveFrontmatter,
    );
    let (ctx, compose_request) = bootstrap_compose_options(source, SchemaUse::Prompt, &options)?;
    let input_layers = super::CallerInputLayers::from_options(&options);
    if let Some(invocation) = options.invocation_context.as_ref() {
        invocation.record_compose_operation();
    }
    let (composed, report) =
        recording_triggers(source.markdown.compose_with_warnings(&compose_request), &source.resolved_path, &options)?;
    let effective_frontmatter = frontmatter_to_value(composed.frontmatter());
    let (selection_hints, lifecycle) =
        effective_surface(&composed, &effective_frontmatter, &report.file_values, &ctx, source, &options)?;
    let source_repo_root = options.source_repo_root.clone();
    let (value_winners, isolated_keys) = super::child_inputs::sender_authority(&report, source, &options.file_resolution_context);
    Ok(BootstrapPreparation {
        file_values: report.file_values,
        value_winners,
        isolated_keys,
        mode,
        entry,
        resolved_path: source.resolved_path.clone(),
        source_repo_root,
        input_layers,
        effective_frontmatter,
        selection_hints,
        lifecycle,
        compose_context: ctx,
        attempt_pid: options.attempt_pid.clone(),
        document_epoch: options.document_epoch,
    })
}

/// A read of a retired `_loop_*` name in the authored frontmatter or body is
/// removed grammar, found before the document composes.
fn reject_removed_loop_reads_in_source(
    source: &ResolvedCompositionSource,
) -> Result<(), CompositionError> {
    super::lifecycle::bindings::reject_removed_loop_reads_in_document(
        &source.resolved_path,
        super::lifecycle::bindings::AuthoredDocument {
            frontmatter: &frontmatter_to_value(source.markdown.frontmatter()),
            body: source.markdown.content(),
            body_line_offset: source.markdown.frontmatter_line_count(),
        },
    )
}

fn reject_removed_sequence_reads_in_source(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    lifecycle: Option<&super::lifecycle::LifecycleConfig>,
) -> Result<(), CompositionError> {
    let supplied = options.overrides_with_retry();
    let mut authored = frontmatter_to_value(source.markdown.frontmatter());
    if let serde_json::Value::Object(values) = &mut authored {
        for (key, value) in supplied.values() {
            let value = if supplied.origin_of(key) == darkmatter::markdown::compose::OverrideOrigin::Authored {
                value.clone()
            } else { serde_json::Value::Null };
            values.insert(key.clone(), value);
        }
    }
    super::lifecycle::bindings::reject_removed_sequence_reads(
        &source.resolved_path,
        super::lifecycle::bindings::AuthoredDocument {
            frontmatter: &authored,
            body: source.markdown.content(),
            body_line_offset: source.markdown.frontmatter_line_count(),
        }, Some(&supplied.to_value()), lifecycle,
    )
    .map_err(|error| error.locate_removed_read(source, &supplied.values().keys().cloned().collect()))
}

/// Convert a `Frontmatter` to a `serde_json::Value::Object`.
/// The values a composition's lifecycle was written with: the source
/// document's frontmatter with the retry overlay and layered overrides
/// applied, as they stand before the schema completes them. It is
/// the authored source of every lifecycle parse of the completed frontmatter
/// ([`darkmatter::lifecycle::LifecycleParseOptions::authored_values`]): a
/// `no_error` the completion filled is not in it.
pub(super) fn authored_lifecycle_values(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
) -> serde_json::Value {
    let mut authored_values = frontmatter_to_value(source.markdown.frontmatter());
    if let serde_json::Value::Object(values) = &mut authored_values {
        let overrides = options.overrides_with_retry();
        values.extend(overrides.values().clone());
    }
    authored_values
}

pub(super) fn frontmatter_to_value(fm: &darkmatter::markdown::Frontmatter) -> serde_json::Value {
    serde_json::Value::Object(
        fm.as_map()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}

/// Extract the top-level keys from a `set_overrides` JSON object, in the
/// underlying `serde_json::Map` iteration order (alphabetical without the
/// `preserve_order` feature). Returns an empty `Vec` when overrides are
/// absent or the value is not an object. Used to surface "what the user
/// provided" in the `ComposedBodyEmpty` error so the diagnostic can name
/// the variables that were visible to `::block when=…` conditions.
fn top_level_override_keys(overrides: Option<&serde_json::Value>) -> Vec<String> {
    match overrides {
        Some(serde_json::Value::Object(map)) => map.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;

/// Check a prompt document's deferred shell values before its task runs setup.
/// This discovery walk is passive, including transcluded documents, and walks
/// the text `mode` composes ([`document_for_mode`]).
///
/// ## Errors
/// Returns the owner's typed shell input or discovery error without executing
/// commands; an inline run's is reported at the source's `prompt` property,
/// with no line.
pub fn validate_document_shell_late_values(
    source: &ResolvedCompositionSource,
    options: &PrepareOptions,
    mode: CompositionMode,
) -> Result<super::lifecycle::LifecycleConfig, CompositionError> {
    observe_prepared_context(options, crate::invocation_context::PreparedContextConsumer::Preflight);
    let ctx = derive_compose_context(source, options);
    let request = prepared_request(
        canonical_compose_options(source, &ctx, options, SchemaUse::Prompt)?
            .with_deferred_shell_value_validation(true),
        options,
    )?;
    let document = document_for_mode(&source.markdown, &source.resolved_path, mode, options.set_overrides.as_ref(), options.passive.as_ref())?;
    document
        .compose_preflight(&request)
        .map_err(|error| {
            let error = map_compose_error(&source.resolved_path, error);
            match PromptOrigin::for_mode(mode, &source.resolved_path, &source.original_text) {
                Some(origin) => origin.composition_error(error),
                None => error,
            }
        })?;
    let authored_values = authored_lifecycle_values(source, options);
    let authored = super::lifecycle::parse_lifecycle_config_with_orders(
        &authored_values,
        &source.resolved_path,
        Some(source.markdown.frontmatter()),
        None,
    )?;
    let mut has_shell = false;
    for signal in super::lifecycle::LifecycleSignal::ALL {
        super::lifecycle::actions::for_each_action(authored.stack(signal), &mut |action| {
            has_shell |= match &action.kind {
                super::lifecycle::actions::LifecycleActionKind::Shell(_) => true,
                super::lifecycle::actions::LifecycleActionKind::RuntimeSet(set) => set.shell_values().next().is_some(),
                _ => false,
            };
        });
    }
    if !has_shell {
        return Ok(authored);
    }
    let mut probe = options.clone();
    probe.validate_deferred_shell_values = true;
    let prepared = prepare_sequence_probe(source, probe, mode)?;
    Ok(prepared.lifecycle)
}
