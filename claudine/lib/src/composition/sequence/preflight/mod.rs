//! Sequence Plus static preflight: the recursive task graph.
//!
//! Preflight answers one question before anything is launched: *what could this
//! sequence possibly execute?* It walks every step, expands every external
//! reference — `kind: task` files, `kind: group` files, `kind: group-catalog`
//! entries, and `prompt:` documents — and returns an immutable
//! [`PreflightGraph`] describing all potentially executable work.
//!
//! Three properties make the walk trustworthy:
//!
//! - **Condition-blind.** Conditional branches are traversed as *potential*
//!   work. A lifecycle action guarded by a `when:` that is false today still
//!   contributes its shell command, because the guard may read differently at
//!   its turn.
//! - **Origin-relative.** Every reference resolves from the directory of the
//!   document that supplies its resolution scope. A selected row carries
//!   its data address separately from the scope its sequence gives it.
//! - **Positioned.** Every task records whether it is the sequence's first
//!   ([`TaskPosition`]). The first task's commands whose values all exist now
//!   are resolved once here against an early-binding-only lookup and may be
//!   approved as those bytes or by their typed shape. Every other command with a
//!   placeholder — any in a later task, and any reading a late value
//!   (`seq.outputs`, `loop`, `group`) — is approved only by its typed shape and
//!   filled when it runs ([`PreparedShellSite`]).
//!
//! Every failure raised here is abort-all: `fail_fast` governs *execution*
//! outcomes, and preflight happens before execution exists. `--dry-run` runs
//! its recovering form (`check.rs`), which reports every problem.
//!
//! See `claudine/features/2026-07-11-sequence-plus/spec.md` → *Phase 1 — Static
//! Preflight*.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::markdown::Markdown;

use super::super::lifecycle::bindings::{
    LifecycleScope, approval_diagnostics_prepared, unavailable_root,
};
use darkmatter::markdown::compose::{ComposeContext, EffectiveState, SharedFrontmatter};
use serde_json::{Map, Value};

use super::super::authored_order::AuthoredOrder;
use super::super::error::{CompositionError, SequenceSite};
use super::super::lifecycle::{parse_lifecycle_config, validate_no_nested_spans_in_literals};
use super::super::json_util::json_type_name;
use super::super::types::ResolvedCompositionSource;
use super::declarations::PreparedSequenceSchema;
use super::model::{ExecutableField, SequencePlan, StepExecutable};
use super::task::TaskStage;
use super::{reserved, source as source_resolution};
use crate::invocation_context::{InvocationContext, SourceContext};

mod check;
mod completion;
mod inputs;
mod reapproval;
mod shape;
mod task_source;
mod containers;
pub mod providers;

pub use inputs::{
    FailedOwner, InlineContainer, InputDiscoveryOptions, InputOwner, InputOwnerRole, InputPrompt, PendingReference,
    SequenceInputInventory, discover_sequence_inputs,
};
pub use check::{
    CheckFailure, CheckedSource, CheckedTask, LAUNCH_TIME_SEQ_MEMBERS, LoadedDocument, OwnerFailure, RootList, SequenceCheck, SequenceCheckRequest, SiteFrame, TaskSite, check_sequence_tree,
};
pub use completion::{CheckedCompletion, CompletionCheck, RouteReach, initialize_route};
pub use reapproval::PreflightApproval;
pub use task_source::AuthoredTask;
pub use shape::{
    ApprovedCommand, ApprovedSetValue, CommandSiteId, GroupExecution, PreflightAction,
    PreflightGroup, PreflightLoop, PreflightSequence, PreflightStep, PreflightTask, PreparedShellSite, ShellSiteKind, SiteMode,
    TaskDiagnosticProvenance, TaskIdentity, TaskPosition,
};

use darkmatter::markdown::compose::shell_expansion::template::{
    CommandSite, CommandTemplate, DeferredShellRoots, HoleError, HoleEvaluator, HoleTiming,
    LateValues, ModeRequirement, ShellCandidate, TemplateGrammarError, derived_deferred_keys,
    parse_authored_prepared,
};
use darkmatter::markdown::compose::expression::{
    DeclaredTypes, GuardOrigin, Polarity, PreparedInterpolation, PreparedInterpolationView, TypeScope,
};
use super::super::schema::globals::claudine_globals;
use super::super::lifecycle::shell_template::{placeholder_guard, placeholder_guard_expr, retime_guarded};
use darkmatter::markdown::compose::{ShellCommandOrigin, ShellExpansionError};
use std::collections::HashSet;

/// The roots whose values a sequence run produces: the outputs accumulator, the
/// innermost loop's values, and the enclosing group's variables. A placeholder
/// that reads one — directly or through a value derived from one — is late: it
/// is not evaluated at approval, and its command is approved only as a
/// template. `err`, `timing`, and `current` are not late values; a shell
/// command reading them stays refused.
pub const SEQUENCE_LATE_ROOTS: [&str; 3] = [
    "seq",
    crate::composition::reserved::LOOP_ROOT,
    "group",
];

/// [`SEQUENCE_LATE_ROOTS`] as Darkmatter's discovery declaration.
pub fn sequence_deferred_roots() -> DeferredShellRoots {
    DeferredShellRoots::new(SEQUENCE_LATE_ROOTS)
}

/// `view` (a sequence document's authored values under the caller's) with
/// the document's `prepared` values over it, for early binding: a schema
/// default fills a key `view` leaves unset (or `null`), a converted value
/// replaces the literal it was converted from, and a value derived from
/// other document values (`greeting: "hi {{ name }}"`) replaces its
/// expression text, so a shell command reads them as the composed state it
/// runs in does. Early binding never evaluates a value's own expressions, so
/// a key left authored is read as its text.
///
/// A key whose authored value holds a template keeps that text when its
/// launch-time value could differ from the one it runs with: it reads,
/// directly or through another such key, a late root (`seq`, `loop`,
/// `group`), `env` (each task captures its own), the launching target's
/// identity (`ctx.agent`, `ctx.model`), a `$( … )` value, a
/// provider hint (`agent`, `model`), or a key in `written` (one a lifecycle
/// or side effect may `set` at runtime). Kept authored, a late read stays
/// late. A replaced key's authored value is returned beside the view
/// ([`LayeredView::replaced`]), so a provider prediction's dependency
/// closure can follow its reads in that view's owner.
fn layer_prepared_values(
    mut view: Map<String, Value>,
    prepared: &super::document::OwnerValues,
    written: &HashSet<String>,
) -> LayeredView {
    let (prepared, prepared_files) = (&prepared.values, &prepared.file_values);
    fn holds_template(value: &Value) -> bool {
        match value {
            Value::String(text) => text.contains("{{") || text.contains("$("),
            Value::Array(items) => items.iter().any(holds_template),
            Value::Object(entries) => entries.values().any(holds_template),
            _ => false,
        }
    }
    fn holds_shell(value: &Value) -> bool {
        match value {
            Value::String(text) => text.contains("$("),
            Value::Array(items) => items.iter().any(holds_shell),
            Value::Object(entries) => entries.values().any(holds_shell),
            _ => false,
        }
    }
    fn reads_target_identity(value: &Value) -> bool {
        match value {
            Value::String(text) => shape::first_target_identity_root(text).is_some(),
            Value::Array(items) => items.iter().any(reads_target_identity),
            Value::Object(entries) => entries.values().any(reads_target_identity),
            _ => false,
        }
    }
    crate::note_work!(PreflightStepFrontmatterNodes, crate::work_counters::value_nodes(prepared.iter()));
    // Only a templated key the preparation changed needs a decision; the
    // scan for unstable reads is paid only when there is one.
    let templated: Map<String, Value> = view.iter()
        .filter(|(key, value)| holds_template(value) && prepared.get(*key).is_some_and(|prepared| prepared != *value))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let kept_authored = if templated.is_empty() {
        HashSet::new()
    } else {
        let mut unstable: HashSet<String> = written.clone();
        unstable.extend(providers::SELECTION_KEYS.iter().map(|key| (*key).to_string()));
        unstable.extend(view.iter().filter(|(_, value)| holds_shell(value)).map(|(key, _)| key.clone()));
        // A read of the launching target's identity (`ctx.agent`, …) takes
        // the task's own target, so its prepared literal would hide the
        // circular provider read the prediction must report.
        unstable.extend(view.iter()
            .filter(|(_, value)| holds_template(value) && reads_target_identity(value))
            .map(|(key, _)| key.clone()));
        let roots = DeferredShellRoots::new(SEQUENCE_LATE_ROOTS.iter().copied().chain(["env"]));
        // Every key of the whole view is scanned, so a read through a key
        // with no template of its own is followed too.
        derived_deferred_keys(view.iter(), &roots, &unstable)
    };
    let mut files = darkmatter::markdown::compose::FileValueBindings::default();
    for (key, value) in prepared {
        let keep = view.get(key).is_some_and(|authored| holds_template(authored) && kept_authored.contains(key));
        if !keep {
            view.insert(key.clone(), value.clone());
            let path = [darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())];
            files.replace(&path, prepared_files.select(&path));
        }
    }
    let (kept, replaced): (Map<String, Value>, Map<String, Value>) =
        templated.into_iter().partition(|(key, _)| kept_authored.contains(key));
    let late = kept.into_iter().filter(|(_, value)| !holds_shell(value)).map(|(key, _)| key).collect();
    LayeredView { values: SharedFrontmatter::from(view).with_bindings(files), late, replaced }
}

/// What [`layer_prepared_values`] produced.
struct LayeredView {
    /// The layered view, each prepared value bound to the file its
    /// preparation selected.
    values: SharedFrontmatter,
    /// The keys kept authored whose `{{ … }}` text early binding would
    /// otherwise read as their value: the caller adds them to the view's late
    /// keys, so a command reading one is approved by its shape and filled
    /// with the value it runs with. A `$( … )` value is not among them; a
    /// shell command reads it as its text, as before.
    late: HashSet<String>,
    /// The templated keys replaced by their prepared value, as authored.
    replaced: Map<String, Value>,
}

/// The globals a sequence shell placeholder may name without being a document
/// property, so its template type falls back to `string`.
const SEQUENCE_HOST_GLOBALS: [&str; 5] = ["seq", "loop", "group", "err", "timing"];

/// The root's events that run before task one.
const ROOT_ENTRY_SIGNALS: [crate::composition::lifecycle::LifecycleSignal; 2] =
    [crate::composition::lifecycle::LifecycleSignal::Initialize, crate::composition::lifecycle::LifecycleSignal::Start];

/// A shell command discovered during preflight that may run as resolved bytes,
/// with the location that contributed it. The `command` is the resolved byte
/// string approval sees and execution runs — never the authored template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredCommand {
    /// The resolved command bytes.
    pub command: String,
    /// The document that authored it.
    pub source_file: PathBuf,
    /// A human label locating the command within that document.
    pub origin: String,
    /// The task field for a passive finding. A live approval uses the
    /// command's ordinary audit location.
    pub property: Option<String>,
    /// A `shell` call's bytes, which run only as an exact approval of them:
    /// a site's shape resolving to the same text never accounts for them.
    pub exact_call: bool,
}

/// One occurrence's `shell` call bytes, as `(bytes, property)`.
type CallStamps = Vec<(String, String)>;

/// A `prompt:` document reached from the task graph.
#[derive(Debug, Clone)]
pub struct PromptDocument {
    /// Canonical path to the document.
    pub path: PathBuf,
    /// The parsed document, retained so approval and JIT composition never
    /// re-read it during this preflight.
    pub markdown: Markdown,
    /// `true` when the document's own frontmatter carries a string `prompt:`,
    /// which makes composing it an inline-compose run that rewrites its body.
    pub inline_compose: bool,
    /// `true` when the document declares a `$schema`, so its required-property
    /// gaps join this run's aggregated collection pass.
    pub has_schema: bool,
}

impl PromptDocument {
    pub(crate) fn mode(&self) -> crate::composition::CompositionMode {
        use crate::composition::CompositionMode;

        if self.inline_compose {
            CompositionMode::InlineFrontmatterPrompt
        } else {
            CompositionMode::ChainedDocument
        }
    }
}

/// The approvals the graph audit granted, with the captured permissions they
/// were decided under (a filled template meets their `!` entries).
type GraphShellAuthorization = Option<(darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals, crate::harness::CapturedPermissions)>;

/// The complete statically-knowable picture of one sequence invocation.
#[derive(Debug, Clone, Default)]
pub struct PreflightGraph {
    authored_sources: HashMap<PathBuf, Option<Vec<u8>>>,
    container_lifecycles: Vec<crate::composition::LifecycleConfig>,
    /// Audited root container events, installed after approval succeeds.
    pub root_lifecycle: Option<crate::composition::LifecycleConfig>,
    /// Authorization granted by the graph audit, separate from discovery.
    shell_authorization: std::sync::Arc<std::sync::Mutex<GraphShellAuthorization>>,
    /// The `shell` call bytes the graph audit resolved for each
    /// [`Self::prompt_references`] occurrence, by its position there.
    call_stamps: std::sync::Arc<std::sync::Mutex<HashMap<usize, CallStamps>>>,
    /// The invocation's parses of container sources and referenced data
    /// documents, shared by every nested preparation that runs under this
    /// graph.
    nested_sources: NestedSources,
    /// One node per step, in sequence order.
    pub steps: Vec<PreflightStep>,
    /// Every prompt document reachable from the graph, deduplicated by
    /// canonical path in first-encounter order. Only the walk appends to it,
    /// so [`Self::prompt_document`]'s index stays in step with it.
    pub prompt_documents: Vec<PromptDocument>,
    /// Every task command reachable from the graph that is approved as
    /// resolved bytes, in discovery order. Only the walk appends to it.
    pub shell_commands: Vec<DiscoveredCommand>,
    /// Every task command with placeholders, including resolved-byte sites
    /// without a valid template shape, in discovery order: one per site, never merged.
    /// Only the walk appends to it.
    pub template_candidates: Vec<ShellCandidate>,
    /// [`Self::prompt_documents`] positions by path.
    prompt_index: HashMap<PathBuf, usize>,
    /// The command text of every [`Self::shell_commands`] entry.
    command_index: HashSet<String>,
    /// [`Self::template_candidates`] positions, in discovery order, by
    /// [`ShellCandidate::authored`] (`None` for a site whose template grammar
    /// failed).
    candidate_index: HashMap<Option<String>, Vec<usize>>,
    /// Every reference to a prompt document, with what its discovery needs:
    /// the referencing task's position and its parameters. A document
    /// referenced from two positions is discovered once for each.
    pub prompt_references: Vec<PromptReference>,
    /// The invocation's caller inputs, with their recorded origins, when the
    /// graph was built under them: a whole referenced document is prepared
    /// at run time under the same layers its discovery used.
    caller_layers: Option<Arc<crate::composition::CallerInputLayers>>,
}

/// A prompt task's `with`, as preflight evaluated it against the step's
/// early-binding values.
#[derive(Default)]
struct PreparedWith {
    /// The entries that evaluated.
    evaluated: Map<String, Value>,
    /// The files an entry that copied a bound value whole carries, keyed
    /// from the root of `evaluated`, as the run's own call carries them.
    evaluated_files: darkmatter::markdown::compose::FileValueBindings,
    /// The entries the document's shell discovery treats as late: those that
    /// read a late value, and every key of `failed`. Sorted.
    deferred: Vec<String>,
    /// The entries whose evaluation failed, with the cause.
    failed: HashMap<String, crate::composition::lifecycle_context::LifecycleCause>,
}

/// Approval-time projection of the caller fold for a prompt document.
#[derive(Debug, Clone, PartialEq)]
pub struct PromptCallInputs {
    /// Values that override the document's authored frontmatter.
    pub overrides: crate::composition::LayeredOverrides,
    /// Authoring context of each supplied value.
    pub records: darkmatter::markdown::compose::CallerInputRecords,
    /// Authored and inherited fallbacks.
    pub defaults: darkmatter::markdown::compose::CallerInputRecords,
    /// The calling scope's live state, beneath the document's own values.
    pub inherited: Option<crate::composition::InheritedInputs>,
    /// The tier of each key of [`Self::overrides`].
    pub tiers: std::collections::BTreeMap<String, darkmatter::markdown::compose::SourceTier>,
}

impl PromptCallInputs {
    /// The values the called document holds before it runs: `authored` over
    /// the inherited state, under these inputs, fallbacks filling the rest.
    pub fn folded_values(&self, authored: &Map<String, Value>) -> Map<String, Value> {
        crate::composition::types::fold_child_values(Some(authored), self.inherited.as_ref(), Some(self.overrides.values()), &self.defaults)
    }

    /// These inputs as the layers a preparation applies, resolving through
    /// `context`.
    pub fn to_layers(&self, context: biscuit_file::FileResolutionContext) -> crate::composition::CallerInputLayers {
        let mut layers = crate::composition::CallerInputLayers::new(context);
        layers.set_layered_overrides(self.overrides.clone());
        layers.caller_input_records.clone_from(&self.records);
        layers.data_defaults.clone_from(&self.defaults);
        layers.inherited.clone_from(&self.inherited);
        layers.value_tiers.clone_from(&self.tiers);
        layers
    }
}

impl From<&crate::composition::CallerInputLayers> for PromptCallInputs {
    fn from(layers: &crate::composition::CallerInputLayers) -> Self {
        Self {
            overrides: layers.layered_overrides(),
            records: layers.caller_input_records.clone(),
            defaults: layers.data_defaults.clone(),
            inherited: layers.inherited.clone(),
            tiers: layers.value_tiers.clone(),
        }
    }
}

/// One task's reference to a prompt document, as its shell discovery needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct PromptReference {
    /// Whether the reference belongs to a lexically established group.
    pub in_group: bool,
    /// The canonical document path.
    pub path: PathBuf,
    /// The referencing task's position.
    pub position: TaskPosition,
    /// The task's `with` entries whose values exist at approval, evaluated against
    /// the step's early-binding state. The document reads them as data.
    pub with: Map<String, Value>,
    /// The file that authored the task's `with`, from which its relative
    /// file values resolve, as they do when the task runs.
    pub with_origin: PathBuf,
    /// The task's `with` keys whose values read a late root, which the document's
    /// discovery treats as late roots themselves. Sorted.
    pub deferred_with: Vec<String>,
    /// The caller fold used to discover commands for this occurrence.
    pub call: Option<PromptCallInputs>,
}

impl PromptReference {
    /// Treat explicit inputs that bind at the task's turn as unknown during
    /// approval, even if the caller already has a value of the same name.
    pub fn defer_approval_inputs(&self, session: &darkmatter::markdown::compose::passive::PassiveSession) {
        use darkmatter::markdown::compose::passive::DeferralReason;

        for key in &self.deferred_with {
            session.defer_written(key, DeferralReason::WrittenAtLaunch { name: key.clone() });
        }
    }

    /// The late roots the document's discovery declares. A later task's
    /// document has every command with a placeholder approved as a template.
    pub fn deferred_shell_roots(&self) -> DeferredShellRoots {
        let roots = DeferredShellRoots::new(
            SEQUENCE_LATE_ROOTS
                .iter()
                .filter(|root| **root != "group" || self.in_group)
                .map(|root| (*root).to_string())
                .chain(self.deferred_with.iter().cloned()),
        );
        match self.position {
            TaskPosition::First => roots,
            TaskPosition::Later => roots.with_placeholders_template_required(),
        }
    }
}

/// Resolve and validate every late value `task`'s command sites read, before
/// any of its commands runs: the step barrier.
///
/// `evaluator` reads the run state as it stands now (`outputs`, `loop`,
/// `group`). Only late placeholders are read; every other placeholder is read
/// when its own command runs, against the state current then.
///
/// ## Errors
///
/// [`CompositionError::SequenceShellLateValue`] for the first site, in authored
/// order, whose late value is missing, is not a scalar, or fails its declared
/// type. The error never contains the value.
pub fn resolve_task_late_values(
    task: &PreflightTask,
    evaluator: &dyn HoleEvaluator,
) -> Result<LateValues, CompositionError> {
    darkmatter::markdown::compose::shell_expansion::template::resolve_late_values(
        task.late_sites(),
        evaluator,
    )
    .map_err(|failure| {
        let site = task
            .shell_sites
            .iter()
            .find(|site| site.id == failure.site)
            .expect("a late-value failure names one of the task's sites");
        late_value_failure(site, failure.error)
    })
}

/// The typed step failure for one late value.
fn late_value_failure(site: &PreparedShellSite, error: HoleError) -> CompositionError {
    let message = error.to_string();
    let shell_error = error.into_shell_error(
        &site_source_context(site),
        &site.authored,
        &site_origin(&site.property),
    );
    CompositionError::SequenceShellLateValue {
        command: site.authored.clone(),
        task: site.label.clone(),
        site: Box::new(SequenceSite { property: Some(site.property.clone()), task: Some(site.label.clone()), ..SequenceSite::unlocated() }),
        message,
        source: Box::new(darkmatter::markdown::MarkdownError::ShellExpansion(Box::new(
            shell_error,
        ))),
    }
}

fn site_origin(property: &str) -> ShellCommandOrigin {
    ShellCommandOrigin::Frontmatter {
        key: property.to_string(),
        line: None,
    }
}

fn site_source_context(site: &PreparedShellSite) -> biscuit_terminal::errors::SourceContext {
    biscuit_terminal::errors::SourceContext::new(
        site.source_file.clone(),
        site.source_file.clone(),
        site.authored.clone(),
    )
}

impl PreflightGraph {
    /// Captures `path`'s bytes as the walk reads them: in a check, from the
    /// observation of local files every reader of the check shares.
    fn capture_source(&mut self, path: &Path) {
        self.authored_sources.entry(path.to_path_buf())
            .or_insert_with(|| crate::composition::read_local_source(path).ok().map(|read| read.bytes.to_vec()));
    }

    /// The text of `path` as this graph's walk captured it; `None` for a
    /// file the walk did not capture or could not read as text.
    pub(crate) fn captured_text(&self, path: &Path) -> Option<&str> {
        std::str::from_utf8(self.authored_sources.get(path)?.as_deref()?).ok()
    }

    /// Whether every file in `paths` still holds the bytes this graph's walk
    /// captured: a container whose own sources ([`PreflightGroup::sources`])
    /// are unchanged retains its audited node, and live variables still
    /// resolve at each container preparation boundary. The sources include
    /// the schema files that type the container's shell placeholders, so an
    /// edit to one of them alone is a change.
    ///
    /// Reads only `paths`. `false` when `paths` is empty, or when one of them
    /// was never captured, was unreadable when captured, or cannot be read now.
    pub(crate) fn sources_unchanged(&self, paths: &[PathBuf]) -> bool {
        !paths.is_empty() && paths.iter().all(|path| {
            let Some(Some(original)) = self.authored_sources.get(path) else { return false };
            crate::note_work!(FreshnessSourceReads, 1);
            std::fs::read(path).is_ok_and(|current| original == &current)
        })
    }

    fn push_prompt_document(&mut self, document: PromptDocument) {
        self.prompt_index.insert(document.path.clone(), self.prompt_documents.len());
        self.prompt_documents.push(document);
    }

    fn push_shell_command(&mut self, command: DiscoveredCommand) {
        self.command_index.insert(command.command.clone());
        self.shell_commands.push(command);
    }

    fn push_template_candidate(&mut self, candidate: ShellCandidate) {
        self.candidate_index.entry(candidate.authored().map(str::to_owned)).or_default()
            .push(self.template_candidates.len());
        self.template_candidates.push(candidate);
    }

    /// Whether some [`Self::shell_commands`] entry is exactly `command`.
    pub(crate) fn contains_shell_command(&self, command: &str) -> bool {
        self.command_index.contains(command)
    }

    /// The [`Self::template_candidates`] whose [`ShellCandidate::authored`]
    /// is `authored`, in discovery order.
    pub(crate) fn candidates_authored(&self, authored: Option<&str>) -> impl Iterator<Item = &ShellCandidate> {
        self.candidate_index.get(&authored.map(str::to_owned)).into_iter().flatten()
            .map(|&index| &self.template_candidates[index])
    }

    /// The run's schema-slot session its list renders resolve through, when
    /// the caller supplied one.
    pub fn slot_session(&self) -> Option<&Arc<darkmatter::markdown::schemas::slots::SlotSession>> {
        self.nested_sources.slot_session.as_ref()
    }

    pub(crate) fn nested_sources(&self) -> &NestedSources {
        &self.nested_sources
    }

    /// The invocation's caller inputs the graph was built under, when its
    /// builder had them ([`build_preflight_graph_after_discovery`]).
    #[must_use]
    pub fn caller_layers(&self) -> Option<&crate::composition::CallerInputLayers> {
        self.caller_layers.as_deref()
    }

    /// Prepare the whole sequence document at `path` as it reads now, under
    /// `options`: the boundary where a referenced owner's schema meets the
    /// values of this moment (its own properties, then the caller's setters,
    /// then every runtime write `options` carries).
    ///
    /// The file is read again; an unchanged text reuses the invocation's
    /// parse. With `invocation`, the document's authored values resolve from
    /// its own folder, through the context the invocation derives for it, as
    /// discovery prepared them; the caller's values keep their recorded
    /// origins. Nothing runs: frontmatter `$( … )` expansion is disabled and
    /// the body is never read.
    ///
    /// ## Errors
    ///
    /// The document's load error, and the preparation's errors
    /// ([`super::document::prepare_sequence_document_values`]): with the
    /// verdict enabled, [`CompositionError::SchemaValidation`] or
    /// [`CompositionError::MissingProperties`] naming the document.
    pub fn prepare_whole_document(
        &self, path: &Path, options: crate::composition::PrepareOptions, invocation: Option<&InvocationContext>,
    ) -> Result<super::document::SequenceDocumentPreparation, CompositionError> {
        let read = crate::composition::read_local_source(path).ok().map(|read| read.bytes.to_vec());
        let document = self.nested_sources.document(path, read.as_deref())?;
        let root = expect_object(&document.value, "sequence document", path)?;
        let source = source_resolution::whole_document_source(path, root, &document.orders)?;
        let options = match invocation {
            Some(invocation) => options.resolving_document_from(super::document::owner_resolution(invocation, path)?),
            None => options,
        };
        super::document::prepare_sequence_document_values(&source, options, crate::composition::CompositionMode::ChainedDocument)
    }

    pub(crate) fn settle_container_events(
        &self, approved: &darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
    ) {
        for lifecycle in &self.container_lifecycles {
            super::super::preflight::settle_lifecycle_shell_modes(lifecycle,
                &crate::composition::LifecycleSignal::ALL, approved);
        }
    }

    pub(crate) fn record_shell_authorization(
        &self,
        approved: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
        permissions: crate::harness::CapturedPermissions,
    ) {
        self.settle_container_events(&approved);
        if let Ok(mut authorization) = self.shell_authorization.lock() {
            *authorization = Some((approved, permissions));
        }
    }

    /// Retain the `shell` call bytes approval resolved for the prompt
    /// reference at `index`, as `(bytes, property)`.
    pub(crate) fn record_call_stamps(&self, index: usize, stamps: Vec<(String, String)>) {
        if let Ok(mut recorded) = self.call_stamps.lock() {
            recorded.insert(index, stamps);
        }
    }

    /// The `shell` call bytes approval resolved for the reference to `path`
    /// at `position` whose approval-time `with` is `with` (else the first
    /// reference to `path` there); `None` before approval.
    pub fn call_stamps_for(&self, path: &Path, position: TaskPosition, with: &Map<String, Value>) -> Option<Vec<(String, String)>> {
        let at = |candidate: &PromptReference| candidate.path == path && candidate.position == position;
        let index = self.prompt_references.iter().position(|candidate| at(candidate) && candidate.with == *with)
            .or_else(|| self.prompt_references.iter().position(at))?;
        self.call_stamps.lock().ok()?.get(&index).cloned()
    }

    pub(crate) fn shell_authorization(&self) -> Option<(darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals, crate::harness::CapturedPermissions)> {
        self.shell_authorization.lock().ok()?.clone()
    }

    /// The permissions the audit decided under, when it approved `template`'s
    /// shape.
    /// The approved shell values for this graph, including a graph admitted
    /// after a deferred target resolved.
    pub fn approved_shell_commands(&self) -> Option<darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals> {
        self.shell_authorization().map(|(approved, _)| approved)
    }

    pub(crate) fn template_authorization(&self, template: &CommandTemplate) -> Option<crate::harness::CapturedPermissions> {
        let authorization = self.shell_authorization.lock().ok()?;
        let (approved, permissions) = authorization.as_ref()?;
        approved.contains_template(&darkmatter::markdown::compose::shell_expansion::template::TemplateShape::from_template(template))
            .then(|| permissions.clone())
    }
    /// Settle either-mode task sites against the audited membership before
    /// stack stamping or reapproval can turn their authored text into bytes.
    pub(crate) fn settle_task_shell_modes(&self, task: &mut PreflightTask) {
        let Ok(authorization) = self.shell_authorization.lock() else { return };
        let Some((approved, _)) = authorization.as_ref() else { return };
        for site in &mut task.shell_sites {
            if site.mode == SiteMode::Template { continue; }
            let candidate = self.candidates_authored(Some(site.authored.as_str())).find(|candidate| {
                candidate.site.source_file == site.source_file
                    && candidate.site.origin == site_origin(&site.property)
            });
            let Some(candidate) = candidate else { continue };
            let exact = candidate.resolved.as_ref().is_some_and(|keys| {
                keys.iter().all(|key| approved.contains_exact(key))
            });
            if !exact && candidate.shape().is_some_and(|shape| approved.contains_template(&shape)) {
                site.mode = SiteMode::Template;
                task.preflight_approvals.retain(|record| {
                    record.stage() != site.stage || record.authored() != site.authored
                        && record.authored() != format!("$({})", site.authored)
                });
                task.approved_stack_commands.retain(|record| {
                    record.site().stage() != site.stage || record.site().authored() != site.authored
                });
            }
        }
    }

    /// The prompt document at `path`, if the graph reached one.
    /// [`CompositionError::locate_refused_command`] for a command the graph
    /// audit refused in a prompt document this graph loaded, from the text
    /// that document was loaded from. `supplied` names the caller's keys;
    /// the `with` and call inputs of every task that references the document
    /// are added to them.
    #[must_use]
    pub fn locate_refused_prompt_command(&self, error: CompositionError, supplied: &std::collections::BTreeSet<String>) -> CompositionError {
        let (CompositionError::ShellApprovalUnavailable { source_file, .. } | CompositionError::ShellCommandDenied { source_file, .. }) = error.presented() else {
            return error;
        };
        let Some(document) = self.prompt_document(source_file) else {
            return error;
        };
        let Some(text) = document.markdown.loaded_text() else {
            return error;
        };
        let mut supplied = supplied.clone();
        for reference in self.prompt_references.iter().filter(|reference| reference.path == document.path) {
            supplied.extend(reference.with.keys().cloned());
            supplied.extend(reference.deferred_with.iter().cloned());
            if let Some(call) = &reference.call {
                supplied.extend(call.overrides.values().keys().cloned());
            }
        }
        let source = crate::composition::ResolvedCompositionSource {
            original_ref: document.path.display().to_string(),
            resolved_path: document.path.clone(),
            original_text: text.to_string(),
            markdown: document.markdown.clone(),
        };
        error.locate_refused_command(&source, &supplied)
    }

    pub fn prompt_document(&self, path: &Path) -> Option<&PromptDocument> {
        self.prompt_index.get(path).map(|&index| &self.prompt_documents[index])
    }

    /// The mode of a task's prompt at its turn. Body steps can share a
    /// document registered by an explicit prompt task anywhere in the graph.
    pub fn prompt_mode(&self, path: &Path) -> crate::composition::CompositionMode {
        use crate::composition::CompositionMode;

        self.prompt_document(path).map_or(CompositionMode::ChainedDocument, PromptDocument::mode)
    }

    /// Reject a nested `{{ … }}` span inside a single-pass lifecycle literal in
    /// any referenced prompt document, before the first step runs.
    ///
    /// Passive: it reads each document's authored frontmatter as the graph
    /// already resolved and parsed it — no compose, shell, remote fetch, or
    /// prompt. A document whose lifecycle block does not parse is left to its
    /// own turn, where canonical preparation reports that error and runs this
    /// same validator. The sequence document itself is covered by Phase 1c,
    /// which prepares every step through the same validator.
    ///
    /// ## Errors
    ///
    /// The first [`CompositionError::LifecycleNestedSpanInLiteral`], in
    /// first-encounter document order.
    pub fn validate_prompt_lifecycle_literals(&self) -> Result<(), CompositionError> {
        self.prompt_documents
            .iter()
            .try_for_each(|document| validate_lifecycle_literals(&document.markdown, &document.path))
    }
}

/// [`PreflightGraph::validate_prompt_lifecycle_literals`] for one document:
/// a nested `{{ … }}` span inside one of its single-pass lifecycle literals.
/// A lifecycle block that does not parse is left to its own turn.
///
/// ## Errors
///
/// [`CompositionError::LifecycleNestedSpanInLiteral`].
pub fn validate_lifecycle_literals(markdown: &Markdown, path: &Path) -> Result<(), CompositionError> {
    let frontmatter = Value::Object(
        markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
    );
    let Ok(lifecycle) = parse_lifecycle_config(&frontmatter, path) else {
        return Ok(());
    };
    validate_no_nested_spans_in_literals(&frontmatter, &lifecycle, path)
}


/// Reject invoking a non-sequence document kind directly.
///
/// `kind: group` documents in particular are never directly executable — a
/// group runs only as a sequence task (spec → *Groups*). Catching this at the
/// entry point produces an actionable error instead of "does not define a
/// `sequence` frontmatter property".
///
/// ## Errors
///
/// Returns [`CompositionError::SequenceUnsupportedConstruct`] when the source's
/// `kind:` is `group`, `group-catalog`, or `task`.
pub fn reject_non_sequence_kind(source: &ResolvedCompositionSource) -> Result<(), CompositionError> {
    let Some(Value::String(kind)) = source.markdown.frontmatter().as_map().get("kind") else {
        return Ok(());
    };
    let (rule, detail) = match kind.as_str() {
        "group" | "group-catalog" => {
            (crate::composition::error::SequenceRule::DirectGroup, "a group executes only as a sequence task; reference it from a step's `group:`")
        }
        "list" => return Err(source_resolution::list_not_runnable(&source.resolved_path, Some(&source.original_text), None)),
        "task" => (crate::composition::error::SequenceRule::DirectTask, "a task executes only inside a sequence or a group; reference it with `task:`"),
        _ => return Ok(()),
    };
    Err(CompositionError::SequenceUnsupportedConstruct {
        construct: format!("running a `kind: {kind}` document directly"),
        detail: detail.to_string(),
        fault: crate::composition::error::Fault::of(rule).subject(kind.clone()),
        site: Box::new(SequenceSite::at(&source.resolved_path, "kind")),
    })
}

/// Walk `plan` and build the complete preflight graph.
///
/// ## Errors
///
/// Every construct rejection, reference failure, cycle, collision, and shell
/// late-binding violation surfaces as its typed [`CompositionError`] variant.
/// All of them are abort-all: preflight never degrades to best-effort.
pub fn build_preflight_graph(
    plan: &SequencePlan,
    source: &ResolvedCompositionSource,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Result<PreflightGraph, CompositionError> {
    let anchor = source.resolved_path.parent().unwrap_or_else(|| file_resolution_context.cwd());
    let context = ComposeContext::capture_for_document(anchor, &source.markdown);
    build_preflight_graph_with_context(plan, source, context, file_resolution_context)
}

/// [`build_preflight_graph`] against a caller-supplied `ctx.*`/`env.*` snapshot.
///
/// A caller that already captured a context for this composition passes it here
/// so shell early-binding resolves against the *same* snapshot the body and the
/// lifecycle stacks see — the divergence
/// [`StackExecutionContext::prepared_context`][ctx] exists to prevent — instead
/// of re-probing the environment a second time.
///
/// ## Errors
///
/// As [`build_preflight_graph`].
///
/// [ctx]: super::super::lifecycle::executor::StackExecutionContext::prepared_context
pub fn build_preflight_graph_with_context(
    plan: &SequencePlan,
    source: &ResolvedCompositionSource,
    context: ComposeContext,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Result<PreflightGraph, CompositionError> {
    let mut loader = Loader::new(source, context, file_resolution_context.clone());
    loader.walk_plan(plan)?;
    Ok(loader.finish())
}

/// Build preflight from one invocation's retained repository observations.
///
/// Every referenced document derives its own [`SourceContext`], so nested
/// references and early-bound `ctx.*` values follow the repository that owns
/// the authoring document rather than inheriting the top-level sequence roots.
/// `caller_setters` are the invocation's `key=value`/`--set` values, which a
/// shell command reads at approval exactly as it does at its turn.
pub fn build_preflight_graph_with_invocation(
    plan: &SequencePlan,
    source: &ResolvedCompositionSource,
    context: ComposeContext,
    invocation: &InvocationContext,
    source_context: &SourceContext,
    caller_setters: Option<&Value>,
) -> Result<PreflightGraph, CompositionError> {
    let mut loader = Loader::new_with_invocation(
        source,
        context,
        invocation,
        source_context.clone(),
    );
    loader.caller_setters = caller_setters.and_then(Value::as_object).cloned().unwrap_or_default();
    loader.walk_plan(plan)?;
    Ok(loader.finish())
}

/// [`build_preflight_graph_with_invocation`] for a root retry's approval
/// check: the retry runs the first attempt's graph, so this walk only finds
/// commands. Nested containers are read as a nested reread reads them (their
/// declarations judged again, their rows as authored: no template fill, no
/// `$state`), so a declaration edited on disk since the first attempt never
/// retypes rows the first attempt planned. A referenced list's slots
/// resolve through `slot_session`, the first attempt's.
///
/// ## Errors
///
/// As [`build_preflight_graph`].
pub fn reread_preflight_graph_with_invocation(
    plan: &SequencePlan,
    source: &ResolvedCompositionSource,
    context: ComposeContext,
    invocation: &InvocationContext,
    source_context: &SourceContext,
    caller_setters: Option<&Value>,
    slot_session: Option<&Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
) -> Result<PreflightGraph, CompositionError> {
    let mut loader = Loader::new_with_invocation(source, context, invocation, source_context.clone());
    loader.caller_setters = caller_setters.and_then(Value::as_object).cloned().unwrap_or_default();
    loader.graph.nested_sources.slot_session = slot_session.cloned();
    loader.refresh = true;
    loader.walk_plan(plan)?;
    Ok(loader.finish())
}

/// [`build_preflight_graph_with_invocation`] after input discovery: the walk
/// reuses every parse `inventory`'s discovery made of a file whose bytes are
/// unchanged, so a referenced document is parsed once for both passes.
///
/// `caller_layers` are the invocation's caller inputs (setters with their
/// recorded origins), the same ones discovery prepared owners under. The
/// walk renders lists through the slot session discovery was given
/// ([`InputDiscoveryOptions::with_slot_session`]).
///
/// ## Errors
///
/// As [`build_preflight_graph`].
pub fn build_preflight_graph_after_discovery(
    plan: &SequencePlan,
    source: &ResolvedCompositionSource,
    context: ComposeContext,
    invocation: &InvocationContext,
    source_context: &SourceContext,
    caller_layers: Option<&crate::composition::CallerInputLayers>,
    inventory: &SequenceInputInventory,
) -> Result<PreflightGraph, CompositionError> {
    let mut loader = Loader::new_with_invocation(source, context, invocation, source_context.clone());
    loader.graph.nested_sources = inventory.sources.clone();
    loader.caller_setters = caller_layers.and_then(|layers| layers.set_overrides.as_ref())
        .and_then(Value::as_object).cloned().unwrap_or_default();
    loader.caller_layers = caller_layers.cloned();
    // Discovery prepared every owner under these same layers.
    loader.owner_values = inventory.owners.iter()
        .map(|owner| (canonical(&owner.path), Arc::clone(&owner.values)))
        .collect();
    loader.walk_plan(plan)?;
    Ok(loader.finish())
}

/// A container's authoring document as one nested preparation read it: the
/// Markdown view its reread [`Loader`] walks, and the same parse in the common
/// value model, where the container's pointer finds its authored task.
#[derive(Debug)]
pub(crate) struct NestedSource {
    source: ResolvedCompositionSource,
    document: Value,
}

/// The latest parse of each authoring document nested preparation has read
/// during one invocation, and of each referenced data document any walk has
/// read, by canonical path. Clones share the entries.
///
/// Every preparation still reads the file; an entry is reused only when its
/// text equals what was just read, so a document a task changed on disk is
/// parsed again and seen exactly as a fresh read would see it. Only a
/// successful parse is kept, so a broken document fails again with its own
/// error at every preparation that reads it.
#[derive(Clone, Default)]
pub(crate) struct NestedSources {
    sources: Arc<std::sync::Mutex<HashMap<PathBuf, Arc<NestedSource>>>>,
    documents: Arc<std::sync::Mutex<HashMap<PathBuf, Arc<ReferencedDocument>>>>,
    /// Prepared inline-container `$schema` checks by declaring file and
    /// authored property. A `$state` is prepared by each render of its list.
    schemas: Arc<std::sync::Mutex<HashMap<DeclarationKey, Arc<PreparedDeclaration>>>>,
    /// The run's schema-slot session, which every list a walk under these
    /// sources renders resolves its `$state`/`$schema` slots through
    /// (discovery, the graph, and each nested reread), so an approval given
    /// once holds for the run. `None` leaves it to Darkmatter's own session,
    /// which asks nothing.
    slot_session: Option<Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
}

/// A declaration's authored position and the document that resolves it.
type DeclarationKey = (PathBuf, String, PathBuf);

/// One prepared declaration and what it was prepared from: reused while the
/// authored declaration and every schema file it read are unchanged.
struct PreparedDeclaration {
    declaration: Value,
    schema: PreparedSequenceSchema,
    /// Each schema file the preparation read, with its bytes then.
    dependencies: Vec<(PathBuf, Option<Vec<u8>>)>,
}

impl PreparedDeclaration {
    fn current(&self, declaration: &Value) -> bool {
        self.declaration == *declaration
            && self.dependencies.iter().all(|(path, bytes)| std::fs::read(path).ok() == *bytes)
    }
}

impl std::fmt::Debug for NestedSources {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("NestedSources").finish_non_exhaustive()
    }
}

impl NestedSources {
    fn load(&self, path: &Path) -> Result<Arc<NestedSource>, CompositionError> {
        let text = crate::composition::read_local_text(path).map_err(|source| CompositionError::MarkdownLoad {
            path: path.to_path_buf(), source: super::super::error::MarkdownLoadCause::Read(source),
        })?;
        let key = canonical(path);
        let cached = self.sources.lock().ok()
            .and_then(|entries| entries.get(&key).filter(|entry| entry.source.original_text == text).cloned());
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let parsed = Arc::new(parse_nested_source(path, text)?);
        if let Ok(mut entries) = self.sources.lock() {
            entries.insert(key, Arc::clone(&parsed));
        }
        Ok(parsed)
    }

    fn reread_data(&self, path: &Path) -> Result<Arc<ReferencedDocument>, CompositionError> {
        let read = crate::composition::read_local_source(path).ok();
        self.document(path, read.as_ref().map(|read| read.bytes.as_ref()))
    }

    fn reread_selection(&self, task: &PreflightTask) -> Result<Option<Arc<ReferencedDocument>>, CompositionError> {
        task.authored.selected_path()
            .filter(|path| *path != task.origin_path)
            .map(|path| self.reread_data(path))
            .transpose()
    }

    /// `declaration` at `source_path` and `property` is prepared once per
    /// revision in its resolution scope. A selected row can use a different
    /// scope from its data file's.
    ///
    /// ## Errors
    ///
    /// As [`PreparedSequenceSchema::prepare`]; a failure is never kept.
    fn prepared_schema(
        &self, declaration: &Value, source_path: &Path, property: &str,
        resolution_source: &Path,
        resolution: &biscuit_file::FileResolutionContext,
    ) -> Result<PreparedSequenceSchema, CompositionError> {
        let source = canonical(source_path);
        let scope = if source_path == resolution_source { source.clone() } else { canonical(resolution_source) };
        let key = (source, property.to_string(), scope);
        let cached = self.schemas.lock().ok()
            .and_then(|entries| entries.get(&key).filter(|entry| entry.current(declaration)).cloned());
        if let Some(cached) = cached {
            return Ok(cached.schema.clone());
        }
        let schema = PreparedSequenceSchema::prepare_in_context(declaration, source_path, property, resolution.for_source(resolution_source))?;
        let dependencies = schema.dependencies().iter()
            .map(|path| (path.clone(), crate::composition::read_local_source(path).ok().map(|read| read.bytes.to_vec())))
            .collect();
        if let Ok(mut entries) = self.schemas.lock() {
            entries.insert(key, Arc::new(PreparedDeclaration {
                declaration: declaration.clone(), schema: schema.clone(), dependencies,
            }));
        }
        Ok(schema)
    }

    fn prepared_task_schema(
        &self, declaration: &Value, task: &AuthoredTask, origin: &Path, property: &str,
        resolution: &biscuit_file::FileResolutionContext,
    ) -> Result<PreparedSequenceSchema, CompositionError> {
        let key = super::declarations::CHECK_KEY;
        let field = task.child(key);
        let (source, property) = field.selected_location().unwrap_or_else(|| (origin, property_child(property, key)));
        self.prepared_schema(declaration, source, &property, origin, resolution)
    }

    /// The parse of the referenced data document at `path` whose bytes are
    /// `read`, the walk's own read of the file.
    ///
    /// A data format parses `read` itself, so the entry's key is exactly the
    /// bytes it parsed. A Markdown document is parsed by Darkmatter's own
    /// read and keyed by the text that read parsed. An unreadable or
    /// non-UTF-8 data file (`read` is `None`, or not text) is handed to
    /// [`super::data::load_document`] unmemoized, so its error is exactly the
    /// one a parse reports.
    pub(super) fn captured_document(&self, path: &Path) -> Result<Arc<ReferencedDocument>, CompositionError> {
        if let Some(document) = self.documents.lock().ok().and_then(|entries| entries.get(&canonical(path)).cloned()) {
            return Ok(document);
        }
        let read = crate::composition::read_local_source(path).ok();
        self.document(path, read.as_ref().map(|read| read.bytes.as_ref()))
    }

    fn document(&self, path: &Path, read: Option<&[u8]>) -> Result<Arc<ReferencedDocument>, CompositionError> {
        let key = canonical(path);
        if let Some(read) = read {
            let cached = self.documents.lock().ok()
                .and_then(|entries| entries.get(&key).filter(|entry| entry.text == read).cloned());
            if let Some(cached) = cached {
                return Ok(cached);
            }
        }
        let (loaded, parsed, markdown, yaml, json_lines) = if super::data::is_markdown(path) {
            let (loaded, markdown) = super::data::load_markdown_document(path)?;
            let parsed = markdown.loaded_text().map(|text| text.as_bytes().to_vec());
            (loaded, parsed, Some(markdown), None, None)
        } else if let Some(text) = read.and_then(|read| std::str::from_utf8(read).ok()) {
            use super::data::SourceFormat;
            let (loaded, yaml, json_lines) = match SourceFormat::for_path(path) {
                SourceFormat::Yaml => {
                    let (loaded, yaml) = super::data::load_yaml_data(path, text)?;
                    (loaded, Some(Arc::new(yaml.value().clone())), None)
                }
                SourceFormat::LineDelimited => {
                    let (value, offsets) = super::data::load_line_delimited(path, text)?;
                    let loaded = super::data::LoadedDocument { value, orders: Default::default() };
                    (loaded, None, Some(Arc::from(offsets)))
                }
                _ => (super::data::load_document_from_text(path, text)?, None, None),
            };
            (loaded, Some(text.as_bytes().to_vec()), None, yaml, json_lines)
        } else {
            (super::data::load_document(path)?, None, None, None, None)
        };
        crate::note_work!(ReferencedDocumentParse, 1);
        crate::note_work!(ReferencedDocumentNodes, crate::work_counters::nodes(&loaded.value));
        let memoized = parsed.is_some();
        let document = Arc::new(ReferencedDocument {
            text: parsed.unwrap_or_default(),
            value: loaded.value,
            orders: Arc::new(loaded.orders),
            markdown,
            yaml,
            json_lines,
            checked: std::sync::Mutex::new(Vec::new()),
            catalog_index: std::sync::OnceLock::new(),
        });
        if memoized && let Ok(mut entries) = self.documents.lock() {
            entries.insert(key, Arc::clone(&document));
        }
        Ok(document)
    }
}

/// A referenced data document (`kind: task`/`group`/`group-catalog`, or a
/// referenced sequence file) as one parse read it. Every reference borrows
/// it; a reference takes only the entry it names.
#[derive(Debug)]
pub(crate) struct ReferencedDocument {
    /// The bytes the parse was keyed by.
    text: Vec<u8>,
    pub(super) value: Value,
    pub(super) orders: Arc<darkmatter::markdown::MappingOrders>,
    markdown: Option<Markdown>,
    yaml: Option<Arc<serde_yaml_ng::Value>>,
    json_lines: Option<Arc<[biscuit_file::json_lines::JsonLineRecord]>>,
    /// The retired-name presence sets
    /// ([`retired_names_present`](crate::composition::lifecycle::bindings::retired_names_present))
    /// of caller values the document's retired-read check has passed under:
    /// the check reads nothing else, so it cannot fail under one of them.
    checked: std::sync::Mutex<Vec<u16>>,
    /// A catalog's `groups:` positions by entry name, built on first
    /// selection, so selecting one entry does not scan the others.
    catalog_index: std::sync::OnceLock<HashMap<String, Vec<usize>>>,
}

impl ReferencedDocument {
    pub(super) fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.text).ok()
    }

    pub(super) fn markdown_source(&self, path: &Path) -> Option<ResolvedCompositionSource> {
        let markdown = self.markdown.clone()?;
        Some(ResolvedCompositionSource {
            original_ref: biscuit_file::to_forward_slash_string(path),
            resolved_path: path.to_path_buf(),
            original_text: markdown.loaded_text().unwrap_or_default().to_owned(),
            markdown,
        })
    }

    fn checked_under(&self, present: u16) -> bool {
        self.checked.lock().is_ok_and(|checked| checked.contains(&present))
    }

    fn record_checked(&self, present: u16) {
        if let Ok(mut checked) = self.checked.lock() && !checked.contains(&present) {
            checked.push(present);
        }
    }
}

/// Parse a container's authoring document once for both views
/// [`NestedSource`] holds. `text` is what the caller read, and a data format
/// parses exactly it; a Markdown document keeps the text its own parse read
/// instead. Either way the memo key is the parsed revision.
fn parse_nested_source(path: &Path, text: String) -> Result<NestedSource, CompositionError> {
    crate::note_work!(NestedSourceParse, 1);
    let (markdown, original_text, document) = if super::data::is_markdown(path) {
        let markdown = Markdown::try_from(path).map_err(|source| CompositionError::MarkdownLoad {
            path: path.to_path_buf(), source: super::super::error::MarkdownLoadCause::Parse(Box::new(source)),
        })?;
        let original_text = markdown.loaded_text().map_or(text, str::to_owned);
        let document = crate::composition::prepare::frontmatter_to_value(markdown.frontmatter());
        (markdown, original_text, document)
    } else {
        let loaded = super::data::load_document_from_text(path, &text)?;
        let projection;
        let root = if let Some(root) = loaded.value.as_object() { root } else if loaded.value.is_array() {
            projection = Map::from_iter([("sequence".into(), loaded.value.clone())]);
            &projection
        } else {
            return Err(CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ContainerSourceType), "container source must be a mapping or array", SequenceSite::file(path)));
        };
        let mut frontmatter = darkmatter::markdown::Frontmatter::new();
        for (key, value) in root {
            frontmatter.insert(key, value).map_err(|source| CompositionError::MarkdownLoad {
                path: path.to_path_buf(), source: super::super::error::MarkdownLoadCause::Parse(Box::new(source)),
            })?;
        }
        let markdown = Markdown::with_frontmatter(frontmatter.with_mapping_orders(loaded.orders), "");
        (markdown, text, loaded.value)
    };
    Ok(NestedSource {
        source: ResolvedCompositionSource {
            original_ref: path.to_string_lossy().into_owned(), resolved_path: path.to_path_buf(), original_text, markdown,
        },
        document,
    })
}

/// Re-read a nested container at its preparation boundary while retaining the
/// original approval graph as the authority for every executable command.
///
/// The returned container takes its own events, its declarations, and its
/// inline `$schema` check from the reread source but keeps `frozen`'s plan,
/// children, and their order: the discovered task graph is fixed for the
/// invocation, so a child an earlier task added to the source never runs,
/// even when its command is already approved, and a changed `template:` or
/// `$state` is judged for its syntax but neither refills nor retypes a row.
/// The returned graph is the walk of the reread's rows as authored, for
/// refusing commands approval never saw.
///
/// `state` is the caller view the walk folds into the child. `supplied` carries
/// invocation writes for authored-source validation during that walk.
///
/// The source is read from disk every time, and parsed only when its text
/// differs from the last parse `sources` holds for it (the invocation graph's
/// [`PreflightGraph::nested_sources`]), so sibling containers authored in one
/// unchanged file share one parse. Referenced data documents (a group file or
/// catalog, a `kind: task` file, a referenced sequence file) are reread the
/// same way and share that memo.
///
/// With `invocation`, each file the reread reaches resolves its references
/// in its own derived context, as the invocation's graph walk resolved them;
/// without one, everything resolves in `resolution`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_nested_sequence(
    task: &PreflightTask, frozen: &PreflightSequence, state: &EffectiveState, supplied: Map<String, Value>,
    context: ComposeContext, resolution: &biscuit_file::FileResolutionContext, in_group: bool,
    sources: &NestedSources, invocation: Option<&InvocationContext>,
) -> Result<(PreflightSequence, PreflightGraph), CompositionError> {
    let nested = sources.load(&task.origin_path)?;
    // A container proxy runs a whole document as its task: the task is the
    // document itself, not an entry that names it. Its root list is that
    // document's, read as a reference is, so its root `$schema` stays its
    // document schema rather than becoming an inline container's check.
    let whole_document = frozen.frontmatter.is_some() && canonical(&task.origin_path) == canonical(&frozen.origin_path);
    let empty = Map::new();
    let selection = sources.reread_selection(task)?;
    let authored_document = selection.as_ref().map_or(&nested.document, |data| &data.value);
    let (spec, raw_task) = if whole_document {
        let name = task.origin_path.file_name().map(|name| name.to_string_lossy().into_owned()).ok_or_else(|| {
            CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::DocumentWithoutFileName), "a whole sequence document has no file name", task.error_site())
        })?;
        let reference = super::grammar::SequenceReference { reference: format!("./{name}"), offset: None, operator: None };
        (super::grammar::SequenceSourceSpec::Reference(reference), std::borrow::Cow::Borrowed(&empty))
    } else {
        let raw_task = task.authored.object(authored_document)?
            .ok_or_else(|| CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ChangedBeforePreparation).subject("sequence"), "nested sequence disappeared before preparation", task.error_site()))?;
        let key = if raw_task.contains_key("prompt") { "prompt" } else { "sequence" };
        let value = raw_task.get(key).ok_or_else(|| CompositionError::sequence_invalid(
            crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ChangedBeforePreparation).subject(key),
            "nested sequence executable changed before preparation",
            task.executable_error_site(task.diagnostic.action_property.rsplit('.').next().unwrap_or(key)),
        ))?;
        let spec = if value.as_str().is_some_and(|value| value.contains("{{")) {
            frozen.resolved_reference.clone().map(super::SequenceSourceSpec::Reference)
                .ok_or_else(|| CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::NestedReferenceUnresolved), "the nested sequence has no resolved reference", task.error_site()))?
        } else {
            super::grammar::classify_source(value)?
        };
        (spec, raw_task)
    };
    let mut loader = Loader::new(&nested.source, context, resolution.clone());
    if !whole_document {
        loader.restore_task_owner(task);
    }
    loader.with_reread_invocation(invocation, &task.origin_path);
    loader.graph.nested_sources = sources.clone();
    loader.step_frontmatter = state.data().clone();
    crate::note_work!(PreflightStepFrontmatterNodes, crate::work_counters::value_nodes(loader.step_frontmatter.owned()));
    loader.caller_setters = supplied;
    loader.refresh = true;
    // The document is entered by its own reference, which must not read as
    // a cycle through itself.
    if !whole_document {
        loader.ancestry.push((canonical(&task.origin_path), None));
    }
    let mut sequence = loader.load_sequence_with(
        spec, if raw_task.contains_key("prompt") { ExecutableField::Prompt } else { ExecutableField::Sequence },
        &raw_task, &task.origin_path, &task.label, &task.diagnostic.task_property,
        &task.authored, state,
        Placement { position: task.position, in_group },
        true,
    )?;
    sequence.plan = frozen.plan.clone();
    sequence.steps = frozen.steps.clone();
    // The loop's controls are frozen for the invocation; its gate is an
    // event and rereads with the others.
    sequence.loop_config = frozen.loop_config.clone();
    Ok((sequence, loader.graph))
}

/// Enter a resolved deferred call through the same loader used for static
/// targets. Its active ancestry includes the files crossed before deferral.
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare_deferred_target(
    task: &PreflightTask, target: &shape::DeferredTarget, value: &Value, state: &EffectiveState,
    graph: &PreflightGraph, resolution: &biscuit_file::FileResolutionContext,
    invocation: Option<&InvocationContext>, in_group: bool,
) -> Result<(PreflightTask, PreflightGraph), CompositionError> {
    let nested = graph.nested_sources.load(&task.origin_path)?;
    let mut loader = Loader::new(&nested.source, state.context().clone(), resolution.clone());
    loader.restore_task_owner(task);
    loader.with_reread_invocation(invocation, &task.origin_path);
    loader.graph.nested_sources = graph.nested_sources.clone();
    loader.ancestry.clone_from(&target.ancestry);
    loader.step_frontmatter = state.data().clone();
    loader.caller_layers = task.caller_layers.clone();
    let mut resolved = loader.load_task(
        target.field, value, &target.options, &task.origin_path, &task.label, &task.diagnostic.task_property,
        &task.authored, state, target.group_defaults.as_ref(), Placement { position: task.position, in_group },
    )?;
    if matches!(resolved.action, PreflightAction::Deferred(_)) {
        return Err(CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TargetUnresolved), "task target is still unresolved", task.error_site()));
    }
    Loader::assign_task_identity(&mut resolved, task.identity.clone(), &loader.runtime_written_keys());
    loader.graph.caller_layers = graph.caller_layers.clone();
    Ok((resolved, loader.graph))
}

/// Re-read a group's authored executable, including external and catalog references.
///
/// As [`prepare_nested_sequence`]: the legs and their order stay `frozen`'s;
/// everything else, including events and `variables`, comes from the reread.
pub(crate) fn prepare_nested_group(
    task: &PreflightTask, frozen: &PreflightGroup, state: &EffectiveState, context: ComposeContext,
    resolution: &biscuit_file::FileResolutionContext, sources: &NestedSources,
    invocation: Option<&InvocationContext>,
) -> Result<(PreflightGroup, PreflightGraph), CompositionError> {
    let nested = sources.load(&task.origin_path)?;
    let selection = sources.reread_selection(task)?;
    let authored_document = selection.as_ref().map_or(&nested.document, |data| &data.value);
    let raw_task = task.authored.object(authored_document)?
        .ok_or_else(|| CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ChangedBeforePreparation).subject("group"), "group disappeared before preparation", task.error_site()))?;
    let value = raw_task.get("group").ok_or_else(|| CompositionError::sequence_invalid(
        crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ChangedBeforePreparation).subject("group"),
        "group executable changed before preparation", task.executable_error_site("group")))?;
    let mut loader = Loader::new(&nested.source, context, resolution.clone());
    loader.restore_task_owner(task);
    loader.with_reread_invocation(invocation, &task.origin_path);
    loader.graph.nested_sources = sources.clone();
    loader.step_frontmatter = state.data().clone();
    crate::note_work!(PreflightStepFrontmatterNodes, crate::work_counters::value_nodes(loader.step_frontmatter.owned()));
    loader.refresh = true;
    loader.ancestry.push((canonical(&task.origin_path), None));
    let mut group = loader.load_group(
        value, &task.origin_path, &task.label, &property_child(&task.diagnostic.task_property, "group"),
        &task.authored.child("group"), state, task.position,
    )?;
    group.tasks = frozen.tasks.clone();
    group.loop_config = frozen.loop_config.clone();
    group.sources = frozen.sources.clone();
    Ok((group, loader.graph))
}

/// The inline `$schema` check of `task`'s container as its declaring file
/// reads now, for admission: an earlier task may have edited it since the
/// graph froze, and a container must not open against a stale check.
///
/// Only the task's own declarations are read: no event, child, `$state`, or
/// template is prepared, and nothing is approved. The file is read every
/// time and parsed, and the declaration prepared, only when its bytes (or a
/// schema file it reads) changed, through the invocation's `sources`. A task
/// whose authored `sequence:` is no longer an inline list keeps `frozen`'s
/// check; the container's `start` reread reports that change.
///
/// ## Errors
///
/// The declaring file's load error, and
/// [`CompositionError::SequenceDeclarationShape`] or
/// [`CompositionError::SequenceDeclarationLoad`] for an edited declaration
/// that no longer reads.
pub(crate) fn reread_inline_check(
    task: &PreflightTask, frozen: &PreflightSequence, resolution: &biscuit_file::FileResolutionContext,
    sources: &NestedSources, invocation: Option<&InvocationContext>,
) -> Result<Option<PreparedSequenceSchema>, CompositionError> {
    // Only an inline list declares a check; a referenced document's own
    // `$schema` is its document schema, judged at its `start`.
    if !matches!(frozen.plan.source, super::model::SequenceSource::Inline) {
        return Ok(frozen.inline_schema.clone());
    }
    let selected = sources.reread_selection(task)?;
    let nested;
    let authored_document = if let Some(selected) = &selected {
        &selected.value
    } else {
        nested = sources.load(&task.origin_path)?;
        &nested.document
    };
    let Some(raw_task) = task.authored.object(authored_document)?
        .filter(|raw| matches!(raw.get("sequence"), Some(Value::Array(_))))
    else {
        return Ok(frozen.inline_schema.clone());
    };
    let selected = task.authored.selected_location();
    let (source_path, property) = selected.as_ref().map_or(
        (task.origin_path.as_path(), task.diagnostic.task_property.as_str()),
        |(path, property)| (*path, property.as_str()),
    );
    let declarations = super::declarations::inline_container_declarations(&raw_task, source_path, property)?;
    let Some(check) = declarations.check else { return Ok(None) };
    // The declaring file's own context, as the launch walk resolved it.
    let derived = invocation.and_then(|invocation| invocation.derive_source(&task.origin_path).ok());
    let resolution = derived.as_ref().map_or(resolution, SourceContext::file_resolution_context);
    sources.prepared_task_schema(check, &task.authored, &task.origin_path, &task.diagnostic.task_property, resolution).map(Some)
}

/// Walk state: the graph under construction plus the ancestry stack and the
/// parsed-document cache shared by independent branches.
struct Loader<'a> {
    graph: PreflightGraph,
    /// Active canonical paths and selected catalog entries, innermost last.
    ancestry: Vec<(PathBuf, Option<String>)>,
    /// Immutable parsed data files and their authored key order, reusable
    /// across independent branches (spec → *Task Resolution*: sharing parsed
    /// data is allowed; effective parameters and runtime state stay
    /// invocation-local). The first read of a file in this walk decides its
    /// revision for the rest of the walk.
    documents: HashMap<PathBuf, Arc<ReferencedDocument>>,
    source: &'a ResolvedCompositionSource,
    /// The invoking document's canonical path, used for write-back collisions.
    source_path: PathBuf,
    /// Candidate collisions in graph walk order, one per group and target.
    pending_write_back: Vec<WriteBackCollision>,
    /// Captured once: rebuilding it per shell command would re-probe the
    /// environment for every string in the graph.
    context: ComposeContext,
    file_resolution_context: biscuit_file::FileResolutionContext,
    invocation: Option<&'a InvocationContext>,
    source_contexts: HashMap<PathBuf, SourceContext>,
    /// The frontmatter the current step's early-binding state was built
    /// from, kept on each approval so a task can re-resolve it. A root step's
    /// view shares [`Self::step_seed`] under the step's own overlay.
    step_frontmatter: SharedFrontmatter,
    /// The keys of [`Self::step_frontmatter`] whose value reads a late root,
    /// directly or through another such key.
    step_derived: HashSet<String>,
    /// The authored values of the keys [`Self::step_frontmatter`] holds as
    /// prepared values ([`LayeredView::replaced`] of the view's owner): a
    /// provider prediction's dependency closure follows these in their place.
    /// Installed, swapped, and restored with the view it belongs to.
    step_authored: Arc<Map<String, Value>>,
    /// The root steps' common frontmatter, decoded once per walk: the
    /// prepared values of the document declaring the rows under the caller's
    /// values ([`Self::seed_steps`]). Each step's view clones it, which shares
    /// its values, `sequence:` included.
    step_seed: SharedFrontmatter,
    /// The keys of [`Self::step_seed`] whose value reads a late root, scanned
    /// once per walk.
    seed_derived: HashSet<String>,
    /// [`Self::step_authored`] for [`Self::step_seed`].
    seed_authored: Arc<Map<String, Value>>,
    /// Owner documents whose frontmatter a group has already checked for
    /// retired sequence names. The check reads only the document and the
    /// fixed caller values, so it cannot fail a second time.
    checked_group_owners: HashSet<PathBuf>,
    /// Where each recorded prompt reference sits in
    /// `graph.prompt_references`, by its document, position, and group
    /// membership: a new reference is compared only with those it could equal.
    prompt_reference_index: HashMap<(PathBuf, TaskPosition, bool), Vec<usize>>,
    /// The canonical path of the sequence document whose `$schema` types the
    /// shell placeholders the walk is reading: the invoking document, or the
    /// whole sequence document it has entered. Inline lists, inline groups,
    /// and rows selected as data keep the enclosing document's; `None`
    /// inside a `kind: task` file, a group file, or a catalog entry, which
    /// belong to no sequence document.
    ///
    /// Kept apart from [`Self::owner`], which follows the document whose
    /// prepared values a call reads and so also names a file that only
    /// supplies rows.
    shell_schema_owner: Option<PathBuf>,
    /// Each [`Self::shell_schema_owner`]'s declaration as this walk first
    /// read it, absent and unresolved ones included: one preparation per
    /// document per walk, so every site of the walk is typed by one revision.
    owner_schemas: HashMap<PathBuf, OwnerSchema>,
    /// The invocation's caller values, above the document and below the
    /// step's reserved overlay. A nested preparation also carries the runtime
    /// writes so far, which a referenced sequence document reads above its
    /// own properties.
    caller_setters: Map<String, Value>,
    /// The invocation's caller inputs with their recorded origins, when the
    /// caller supplied them: a referenced document's template then reads a
    /// caller's file value from the caller's own context, not the referrer's.
    caller_layers: Option<crate::composition::CallerInputLayers>,
    /// Keys an inline container event of the graph may write, collected as
    /// the walk reads them; [`Self::finish`] adds every retained stack's.
    written_keys: HashSet<String>,
    /// In a check, every key the root's `initialize` writes, which the
    /// walk's session declares written for every pass.
    root_initialize_writes: HashSet<String>,
    /// In a check, the keys the root writes on entry
    /// ([`Self::root_entry_keys`]) that the current step's document decides
    /// itself ([`Self::root_writes_decided`]). Installed, swapped, and
    /// restored with [`Self::step_frontmatter`].
    root_writes_decided: Arc<HashSet<String>>,
    runtime_agent: Option<providers::HintSource>,
    target_writes: HashSet<String>,
    /// The `when:` of a `task:` reference, with its authored location, for
    /// the task its file declares: the reference's guard decides whether that
    /// task runs, above one the file declares. Taken by the next task loaded.
    guard_override: Option<(String, String)>,
    /// Every path this walk referenced, in order, one entry per reference:
    /// a group takes the slice its own load appended as its
    /// [`PreflightGroup::sources`].
    capture_log: Vec<PathBuf>,
    /// Whether this walk is a nested reread. Its caller keeps the frozen
    /// children of the whole subtree, so every container the walk loads, at
    /// any depth, reads its rows as authored: a changed `$state` or
    /// `template:` never retypes or refills a frozen row.
    refresh: bool,
    /// The canonical path of the owning document the walk is inside: the
    /// invoking document, or the whole referenced sequence document whose
    /// rows are being read. Task and group files are not owners.
    owner: PathBuf,
    /// Each owning document's prepared values ([`document::owner_values`]),
    /// by canonical path: what an inline container's `template:` reads, and
    /// what its rows' and events' early binding reads
    /// ([`Self::prepared_view`]). They are taken from input discovery when
    /// the walk follows it, and otherwise prepared on first use, once per
    /// owner.
    ///
    /// [`document::owner_values`]: super::document::owner_values
    owner_values: HashMap<PathBuf, Arc<super::document::OwnerValues>>,
    /// A synthetic inline/selected owner can have a different schema from
    /// the document that supplies its rows.
    owner_isolation: Option<Arc<std::collections::BTreeSet<String>>>,
    call_isolation: HashMap<PathBuf, Arc<std::collections::BTreeSet<String>>>,
    /// Set for a check ([`check_sequence_tree`]): each task's failure is
    /// recorded at it and the walk continues with its siblings. `None` for
    /// the live graph, where only the first failure determines the stop point.
    check: Option<Box<check::CheckState>>,
    /// A failed live walk can settle earlier provisional conflicts in a
    /// recovering walk of the same plan, without changing its stop point.
    recovering_write_back: bool,
    /// Prompt tasks that reached graph admission with inline write-back.
    inline_registrations: HashSet<PathBuf>,
    /// Dry-run diagnostics can inspect children after their container's
    /// event preparation refused admission.
    write_back_suppressed: bool,
    /// Cached prompt parses shared by check discovery and graph walks,
    /// and supplied to live lookahead by the strict graph.
    prompt_memo: Option<PromptMemo>,
}

/// A sequence document's shell declaration as one walk prepared it.
struct OwnerSchema {
    /// `None` when the document declares no `$schema`, or it did not load.
    schema: Option<Arc<darkmatter::markdown::schemas::EffectiveSchema>>,
    /// The document and every schema file the preparation read: what a
    /// group typed by this declaration adds to its
    /// [`PreflightGroup::sources`].
    sources: Vec<PathBuf>,
}

/// The prompt documents one check has read, by canonical path.
pub(crate) type PromptMemo = Arc<std::sync::Mutex<HashMap<PathBuf, PromptDocument>>>;

struct WriteBackCollision {
    slot: Option<usize>,
    target: PathBuf,
    group: String,
    site: SequenceSite,
    first: String,
    second: String,
}

/// Where in the sequence a task being loaded sits.
#[derive(Clone, Copy)]
struct Placement {
    position: TaskPosition,
    /// Whether the task is a member of a group, the only place `group.*` is
    /// readable.
    in_group: bool,
}

impl<'a> Loader<'a> {
    fn new(
        source: &'a ResolvedCompositionSource,
        context: ComposeContext,
        file_resolution_context: biscuit_file::FileResolutionContext,
    ) -> Self {
        Self {
            graph: PreflightGraph::default(),
            ancestry: Vec::new(),
            documents: HashMap::new(),
            source,
            source_path: canonical(&source.resolved_path),
            pending_write_back: Vec::new(),
            owner: canonical(&source.resolved_path),
            context,
            file_resolution_context,
            invocation: None,
            source_contexts: HashMap::new(),
            step_frontmatter: SharedFrontmatter::default(),
            step_derived: HashSet::new(),
            step_authored: Arc::default(),
            step_seed: SharedFrontmatter::default(),
            seed_derived: HashSet::new(),
            seed_authored: Arc::default(),
            checked_group_owners: HashSet::new(),
            prompt_reference_index: HashMap::new(),
            shell_schema_owner: Some(canonical(&source.resolved_path)),
            owner_schemas: HashMap::new(),
            caller_setters: Map::new(),
            caller_layers: None,
            written_keys: HashSet::new(),
            root_initialize_writes: HashSet::new(),
            root_writes_decided: Arc::default(),
            runtime_agent: None,
            target_writes: HashSet::new(),
            guard_override: None,
            capture_log: Vec::new(),
            refresh: false,
            owner_values: HashMap::new(),
            owner_isolation: None,
            call_isolation: HashMap::new(),
            check: None,
            recovering_write_back: false,
            inline_registrations: HashSet::new(),
            write_back_suppressed: false,
            prompt_memo: None,
        }
    }

    /// Resolve a reread's files through `invocation`, as the graph walk did:
    /// the task's own file in the context its task was run in, spelled as the
    /// walk spelled it, and every file it reaches in its own derived context.
    fn with_reread_invocation(&mut self, invocation: Option<&'a InvocationContext>, origin: &Path) {
        let Some(invocation) = invocation else { return };
        self.invocation = Some(invocation);
        if let Ok(context) = invocation.derive_source(origin) {
            self.source_contexts.insert(canonical(origin), context);
        }
    }

    fn new_with_invocation(
        source: &'a ResolvedCompositionSource,
        context: ComposeContext,
        invocation: &'a InvocationContext,
        source_context: SourceContext,
    ) -> Self {
        let source_path = canonical(&source.resolved_path);
        Self {
            graph: PreflightGraph::default(),
            ancestry: Vec::new(),
            documents: HashMap::new(),
            source,
            source_path: source_path.clone(),
            pending_write_back: Vec::new(),
            owner: source_path.clone(),
            context,
            file_resolution_context: source_context.file_resolution_context().clone(),
            invocation: Some(invocation),
            source_contexts: HashMap::from([(source_path, source_context)]),
            step_frontmatter: SharedFrontmatter::default(),
            step_derived: HashSet::new(),
            step_authored: Arc::default(),
            step_seed: SharedFrontmatter::default(),
            seed_derived: HashSet::new(),
            seed_authored: Arc::default(),
            checked_group_owners: HashSet::new(),
            prompt_reference_index: HashMap::new(),
            shell_schema_owner: Some(canonical(&source.resolved_path)),
            owner_schemas: HashMap::new(),
            caller_setters: Map::new(),
            caller_layers: None,
            written_keys: HashSet::new(),
            root_initialize_writes: HashSet::new(),
            root_writes_decided: Arc::default(),
            runtime_agent: None,
            target_writes: HashSet::new(),
            guard_override: None,
            capture_log: Vec::new(),
            refresh: false,
            owner_values: HashMap::new(),
            owner_isolation: None,
            call_isolation: HashMap::new(),
            check: None,
            recovering_write_back: false,
            inline_registrations: HashSet::new(),
            write_back_suppressed: false,
            prompt_memo: None,
        }
    }

    fn walk_plan(&mut self, plan: &SequencePlan) -> Result<(), CompositionError> {
        let walked = self.walk_plan_inner(plan);
        if walked.is_err() && !self.checking() && self.pending_write_back.iter()
            .find(|candidate| self.inline_registrations.contains(&candidate.target)
                || self.graph.prompt_document(&candidate.target)
                    .is_none_or(|document| document.inline_compose))
            .is_some_and(|candidate| !self.inline_registrations.contains(&candidate.target))
        {
            let registrations = self.recover_inline_registrations(plan);
            self.inline_registrations.extend(registrations);
        }
        self.finish_write_back_checks()?;
        walked.map_err(|error| located_call_failure(error, |file| self.graph.captured_text(file)))
    }

    /// Only a registered inline prompt can settle a provisional body-step
    /// conflict. A graph refusal may precede the task that registers it.
    /// Recover eligible occurrences from the same resolved rows and caches;
    /// only the original walk supplies candidates and their order.
    fn recover_inline_registrations(&self, plan: &SequencePlan) -> HashSet<PathBuf> {
        let mut recovery = Loader::new(self.source, self.context.clone(), self.file_resolution_context.clone());
        recovery.invocation = self.invocation;
        recovery.source_contexts = self.source_contexts.clone();
        recovery.caller_setters = self.caller_setters.clone();
        recovery.caller_layers = self.caller_layers.clone();
        recovery.owner_values = self.owner_values.clone();
        recovery.graph.nested_sources = self.graph.nested_sources.clone();
        recovery.graph.authored_sources = self.graph.authored_sources.clone();
        recovery.documents = self.documents.clone();
        recovery.checked_group_owners = self.checked_group_owners.clone();
        recovery.prompt_memo = Some(Arc::new(std::sync::Mutex::new(self.graph.prompt_documents.iter()
            .map(|document| (document.path.clone(), document.clone())).collect())));
        recovery.recovering_write_back = true;
        // Lookahead may prepare expressions past the live stop point, but
        // cannot dispatch effects or open approvals for those tasks.
        let _passive = crate::composition::passive_scope::enter(
            darkmatter::markdown::compose::passive::PassiveSession::new(),
        );
        let _ = recovery.walk_plan_inner(plan);
        recovery.inline_registrations
    }

    fn recovering_rows(&self) -> bool {
        self.checking() || self.recovering_write_back
    }

    fn walk_plan_inner(&mut self, plan: &SequencePlan) -> Result<(), CompositionError> {
        let source_path = self.source.resolved_path.clone();
        self.capture_source(&source_path);
        let mut authored = crate::composition::prepare::frontmatter_to_value(self.source.markdown.frontmatter());
        if let Value::Object(values) = &mut authored {
            // The plan owns the already-resolved sequence configuration.
            values.extend(self.caller_setters.iter().filter(|(key, _)| key.as_str() != "sequence")
                .map(|(key, value)| (key.clone(), value.clone())));
        }
        let removed_reads = crate::composition::lifecycle::bindings::reject_removed_sequence_reads(
            &source_path, crate::composition::lifecycle::bindings::AuthoredDocument {
                frontmatter: &authored,
                body: self.source.markdown.content(), body_line_offset: self.source.markdown.frontmatter_line_count(),
            }, Some(&Value::Object(self.caller_setters.clone())), None,
        );
        // A check reports these with the root's other refusals, before any
        // list is read.
        if !self.checking() {
            removed_reads?;
        }
        // The invoking document roots the ancestry, so a task or prompt that
        // references the sequence source itself closes a cycle rather than
        // recursing forever.
        self.ancestry.push((self.source_path.clone(), None));
        // The root's events read its prepared values, as they do when it runs.
        let root_view = authored.as_object().cloned().unwrap_or_default();
        let source_owner = self.source_path.clone();
        let (root_view, root_late, root_authored) = self.prepared_view(&source_owner, root_view);
        self.step_frontmatter = root_view;
        self.step_authored = Arc::new(root_authored);
        crate::note_work!(PreflightStepFrontmatterNodes, crate::work_counters::value_nodes(self.step_frontmatter.iter()));
        crate::note_work!(PreflightDeferredScanNodes, crate::work_counters::value_nodes(self.step_frontmatter.iter()));
        self.step_derived = derived_deferred_keys(self.step_frontmatter.iter(), &sequence_deferred_roots(), &root_late);
        // An earlier candidate proves the live walk passed this boundary.
        // Lookahead proceeds directly to the resolved rows.
        if !self.recovering_write_back {
            let state = reapproval::early_binding_state(&self.step_frontmatter, self.context.clone())?;
            let mut lifecycle = match parse_lifecycle_config(&authored, &source_path) {
                Ok(lifecycle) => lifecycle,
                // A check reported it before reading the list.
                Err(_) if self.checking() => crate::composition::LifecycleConfig::default(),
                Err(error) => return Err(error),
            };
            let events = self.prepare_container_events(&mut lifecycle, None, &source_path, "root sequence", &state,
                Placement { position: TaskPosition::First, in_group: false });
            self.recover_root(events)?;
            // The root's `start` fires after preflight and before task one.
            self.note_container_entry_writes(&lifecycle, &[crate::composition::lifecycle::LifecycleSignal::Start], &source_path);
            self.runtime_agent = providers::initializer_agent(&lifecycle.stacks.initialize, None, &source_path);
            providers::collect_written_keys(&lifecycle.stacks.initialize, &mut self.target_writes);
            self.graph.root_lifecycle = Some(lifecycle);
        }
        // A whole document's rows resolve their references from the file that
        // declares them, which a root `sequence:` reference makes a file other
        // than the source. A plain list or a selection of data rows has no
        // document of its own: its rows read the source's state, and resolve
        // the explicit relative paths written in them from the data file.
        // Spelled canonically, as every referenced file is, so its context
        // agrees with the tree it resolves in (macOS `/var`, `/private/var`).
        let declaring = plan.document_scope.as_ref().map(|scope| canonical(&scope.declaring_path))
            .filter(|declaring| *declaring != self.source_path);
        let entered = declaring.is_some();
        let rows_origin = declaring.unwrap_or_else(|| match &plan.source {
            super::model::SequenceSource::DataFile { path, .. } => canonical(path),
            _ => source_path.clone(),
        });
        // The referenced document's rows run under the layers the reference
        // hands it, as a called sequence's do. They are built here, from the
        // walk's own inputs: the plan may have been resolved without them.
        let received = if entered { Some(self.whole_reference_call(&source_path)?) } else { None };
        if entered {
            self.capture_source(&rows_origin);
            self.enter(&rows_origin)?;
            self.owner = rows_origin.clone();
        }
        let enclosing = entered.then(|| self.shell_schema_owner.replace(rows_origin.clone()));
        let invoking = received.map(|received| self.caller_layers.replace(received));
        let walked = self.walk_root_steps(plan, &rows_origin, entered);
        if let Some(invoking) = invoking {
            self.caller_layers = invoking;
        }
        if let Some(enclosing) = enclosing {
            self.shell_schema_owner = enclosing;
        }
        walked?;
        if entered { self.leave(); }
        Ok(())
    }

    /// The layers the root's whole `sequence:` reference hands the document
    /// it names: a call the invoking document makes from its prepared state,
    /// with no `with:` of its own.
    fn whole_reference_call(&mut self, source_path: &Path) -> Result<crate::composition::CallerInputLayers, CompositionError> {
        let resolution = self.source_context_for(source_path)
            .map_or_else(|| self.file_resolution_context.clone(), |context| context.file_resolution_context().clone());
        let state = reapproval::early_binding_state(&self.step_frontmatter, self.context.clone())?;
        let parent = self.supplied_layers(&resolution);
        let defaults = self.call_defaults(&state, &Map::new(), &resolution);
        let isolation = self.owner_isolation();
        let sender_context = resolution.for_source(&self.owner);
        let owner_authored = self.owner_authored();
        let sender = super::caller_values::Sender { isolation: &isolation, context: &sender_context, received: parent.as_ref(), authored: owner_authored.as_deref() };
        let snapshot = sender.bound_snapshot(state.data());
        Ok(sender.call(&snapshot, &Map::new(), &Default::default(), &defaults, &resolution))
    }

    /// Load the root list's steps, authored in `rows_origin`.
    fn walk_root_steps(&mut self, plan: &SequencePlan, rows_origin: &Path, entered: bool) -> Result<(), CompositionError> {
        self.seed_steps(entered)?;
        self.record_root_item_failures(rows_origin, plan);
        let authored_list = AuthoredTask::from(plan.authored.clone());
        for (index, step) in plan.steps.iter().enumerate() {
            // A check that set unreadable items aside names each step by its
            // authored position, and its tasks by their authored paths.
            let ordinal = self.root_ordinal(index);
            let label = format!("step {} (`{}`)", ordinal + 1, step.state.id);
            let property = if self.checking() { format!("sequence[{ordinal}]") } else { format!("tasks[{index}]") };
            self.enter_step(plan, index);
            // The root sequence is first, so its first step is; a nested
            // sequence would apply the same rule to its own children.
            let placement = Placement {
                position: TaskPosition::First.child(ordinal),
                in_group: false,
            };
            let seed = check::SiteSeed {
                slot: check::Slot::Root(ordinal), name: step.name.clone(), file: rows_origin,
                property: format!("sequence[{ordinal}]"), item: &step.raw_state,
                executable: step.executable.as_ref().map(|executable| executable.field),
                seq: self.step_frontmatter.get("seq").cloned(),
                row: plan.source.data_row(ordinal),
                data_source: Some(&plan.source),
                authored_list: (!plan.source.is_dynamic()).then_some((&plan.authored, ordinal)),
            };
            let task = self.check_task(seed, |loader| {
                let state = reapproval::early_binding_state(&loader.step_frontmatter, loader.context.clone())?;
                step.executable.as_ref().map(|executable| loader.load_step_task(
                    executable,
                    rows_origin,
                    &label,
                    &property,
                    &authored_list.sequence_row(&plan.source, ordinal, &step.raw_state),
                    &state,
                    None,
                    placement,
                )).transpose()
            })?;

            if let Some(task) = &task {
                self.note_target_writes(task);
            }
            self.graph.steps.push(PreflightStep {
                index,
                id: step.state.id.clone(),
                name: step.name.clone(),
                task,
                body_provider: None,
                body_agent_advisory: None,
            });
        }
        Ok(())
    }

    /// Decode the root steps' common frontmatter ([`Self::step_seed`]) and
    /// scan it for late reads, once for the whole walk.
    ///
    /// The seed is the prepared values ([`Self::prepared_view`]) of the
    /// document that declares the rows ([`Self::owner`]): the invoking
    /// document, or with `entered` the whole document a root `sequence:`
    /// reference names, whose own values lie over the ones the reference
    /// hands it, as a nested document's do. An invoking document a `prep`
    /// called reads the state that call handed it the same way.
    fn seed_steps(&mut self, entered: bool) -> Result<(), CompositionError> {
        let owner = self.owner.clone();
        let authored: Map<String, Value> = if entered {
            let document = self.entered_document(&owner)?;
            expect_object(&document.value, "sequence document", &owner)?.clone()
        } else {
            self.source.markdown.frontmatter().as_map().iter().map(|(k, v)| (k.clone(), v.clone())).collect()
        };
        let mut seed: Map<String, Value> = authored
            .iter()
            // Composition reads a stored literal token as its text.
            .map(|(k, v)| (k.clone(), crate::composition::closure::stored_text(v)))
            .collect();
        // The invoking document reads a command's setters and its own runtime
        // writes, laid on below. One a `prep` called is a child like the
        // referenced document: its own values lie over the state the call
        // handed it. The referenced document's layers already carry the
        // setters; the root's writes reach it beneath its own values.
        if let Some(received) = self.caller_layers.as_ref().filter(|received| entered || received.inherited.is_some()) {
            seed = received.folded_values(Some(&seed));
        }
        if !entered {
            seed.extend(self.caller_setters.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        crate::note_work!(PreflightStepFrontmatterNodes, crate::work_counters::value_nodes(seed.iter()));
        crate::note_work!(PreflightDeferredScanNodes, crate::work_counters::value_nodes(seed.iter()));
        let mut seed_derived = derived_deferred_keys(seed.iter(), &sequence_deferred_roots(), &HashSet::new());
        self.root_writes_decided = if entered {
            self.root_writes_decided(Some(&authored), self.caller_layers.as_ref())
        } else {
            Arc::default()
        };
        let (seed, seed_late, seed_authored) = self.prepared_view(&owner, seed);
        seed_derived.extend(seed_late);
        self.seed_derived = seed_derived;
        self.step_seed = seed;
        self.seed_authored = Arc::new(seed_authored);
        Ok(())
    }

    /// Make root step `index` current: its early-binding frontmatter
    /// ([`Self::step_frontmatter`]) and late keys ([`Self::step_derived`]).
    ///
    /// The frontmatter is the seed (the declaring document's prepared values
    /// under the caller's), under this step's reserved overlay: exactly the
    /// state a shell command sees at its turn, minus the runtime mutation
    /// layer — which is why a
    /// later task's command is approved only as a template, read again when
    /// it runs. It shares [`Self::step_seed`] and owns only the overlay.
    fn enter_step(&mut self, plan: &SequencePlan, index: usize) {
        let Value::Object(overlay) = super::build_step_overlay(plan, index).as_set_overrides(None) else {
            unreachable!("a step overlay is a mapping");
        };
        crate::note_work!(PreflightStepFrontmatterNodes, crate::work_counters::value_nodes(overlay.iter()));
        let mut frontmatter = self.step_seed.clone();
        frontmatter.extend(overlay.iter().map(|(key, value)| (key.clone(), value.clone())));
        self.step_derived = overlay_derived(&self.step_seed, &self.seed_derived, &overlay, &frontmatter);
        self.step_frontmatter = frontmatter;
        // An overlay key replaces the seed's value, so the owner's authored
        // reads no longer describe it.
        self.step_authored = if overlay.keys().any(|key| self.seed_authored.contains_key(key)) {
            let mut authored = (*self.seed_authored).clone();
            authored.retain(|key, _| !overlay.contains_key(key));
            Arc::new(authored)
        } else {
            Arc::clone(&self.seed_authored)
        };
    }

    /// Expand a step's declared executable into a task node.
    #[allow(clippy::too_many_arguments)]
    fn load_step_task(
        &mut self,
        executable: &StepExecutable,
        origin: &Path,
        label: &str,
        property: &str,
        authored: &AuthoredTask,
        state: &EffectiveState,
        group_defaults: Option<&GroupDefaults>,
        placement: Placement,
    ) -> Result<PreflightTask, CompositionError> {
        self.load_task(
            executable.field,
            &executable.value,
            &executable.options,
            origin,
            label,
            property,
            authored,
            state,
            group_defaults,
            placement,
        )
    }

    /// Expand one executable field plus its options into a task node.
    ///
    /// `property` describes the task in its execution scope. `authored` carries
    /// its declaration address through inline containers; a document reference
    /// starts a new address.
    ///
    /// ## Errors
    ///
    /// Every failure of the task's expansion. One raised without a site
    /// (an unresolved reference, a cycle, a catalog miss) is located at the
    /// task's executable field ([`CompositionError::locate_sequence`]); a
    /// failure inside a referenced file keeps that file's site.
    #[allow(clippy::too_many_arguments)]
    fn load_task(
        &mut self,
        field: ExecutableField,
        value: &Value,
        options: &Map<String, Value>,
        origin: &Path,
        label: &str,
        property: &str,
        authored: &AuthoredTask,
        state: &EffectiveState,
        group_defaults: Option<&GroupDefaults>,
        placement: Placement,
    ) -> Result<PreflightTask, CompositionError> {
        let evidence = self.runtime_agent.clone();
        let writes = self.target_writes.clone();
        let result = self.load_task_unlocated(field, value, options, origin, label, property, authored, state, group_defaults, placement);
        self.runtime_agent = evidence;
        self.target_writes = writes;
        result.map_err(|error| error.locate_sequence(origin, &property_child(property, field.key()), Some(label)))
    }

    #[allow(clippy::too_many_arguments)]
    fn load_task_unlocated(
        &mut self,
        field: ExecutableField,
        value: &Value,
        options: &Map<String, Value>,
        origin: &Path,
        label: &str,
        property: &str,
        authored: &AuthoredTask,
        state: &EffectiveState,
        group_defaults: Option<&GroupDefaults>,
        placement: Placement,
    ) -> Result<PreflightTask, CompositionError> {
        let origin_dir = origin
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let (when, when_property) = match self.guard_override.take() {
            Some(reference) => reference,
            None => (option_string(options, "when").unwrap_or_default(), property_child(property, "when")),
        };
        let guard = TaskGuard::parse(&when, when_property.clone());

        let with = option_map(options, "with");
        let resolution = self.source_context_for(origin)
            .map_or_else(|| self.file_resolution_context.for_source(origin), |context| context.file_resolution_context().clone());
        let mut defaults = self.call_defaults(state, options, &resolution);
        let mut isolated = std::collections::BTreeSet::new();
        let mut preflight_approvals = Vec::new();
        let mut shell_sites = Vec::new();
        let mut provider = None;
        let mut resolved_target = None;
        let mut deferred = None;
        if (field.runs_prompt() || field == ExecutableField::Sequence)
            && let Some(raw) = value.as_str().filter(|raw| raw.contains("{{"))
        {
            if field.runs_prompt() {
                expect_reference(value, field, label, origin, &property_child(property, field.key()))?;
            }
            match self.resolve_target_value(value, state, origin)? {
                Some(resolved) if resolved.is_string() => resolved_target = Some(resolved),
                Some(_) => return Err(CompositionError::SequenceReferenceInvalid {
                    context: field.key().into(), path: origin.to_path_buf(),
                    problem: "a task target expression must produce a file reference string".into(),
                    fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TargetNotString),
                    site: Box::new(SequenceSite::at(origin, &property_child(property, field.key()))),
                }),
                None => {
                    self.note_deferred_target(origin, &property_child(property, field.key()), raw);
                    deferred = Some(PreflightAction::Deferred(Box::new(shape::DeferredTarget {
                        field, authored: value.clone(), options: options.clone(),
                        ancestry: self.ancestry.clone(), group_defaults: group_defaults.cloned(),
                    })));
                }
            }
        }
        let value = resolved_target.as_ref().unwrap_or(value);
        let mut prewarm_prompt_call = None;
        let action = if let Some(action) = deferred {
            action
        } else { match field {
            ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt => {
                let action_property = property_child(property, field.key());
                let reference = expect_reference(value, field, label, origin, &action_property)?;
                let path = self.resolve_reference(&reference, origin, field)?;
                let dispatch_property = Self::dispatch_property(authored, property, field);
                let called = self.called_markdown(&path, field, origin, &dispatch_property)?;
                if let Some(source) = called {
                    reject_prompt_sequence_options(options, origin, property)?;
                    let prepared = self.record_prompt_reference(&path, &with, origin, state, placement, guard.as_ref());
                    PreflightAction::Sequence(Box::new(self.load_markdown_sequence(
                        source, origin, label, property, state, placement, &prepared.evaluated, &prepared.evaluated_files, defaults.clone(),
                    )?))
                } else if field == ExecutableField::Prompt
                    && crate::composition::classify_document(&path, None) == Some(crate::composition::DocumentClass::DataSequence)
                {
                    reject_prompt_sequence_options(options, origin, property)?;
                    let spec = super::grammar::SequenceSourceSpec::Reference(super::SequenceReference {
                        reference, offset: None, operator: None,
                    });
                    PreflightAction::Sequence(Box::new(self.load_sequence_with(
                        spec, field, options, origin, label, property, authored, state, placement, self.refresh,
                    )?))
                } else {
                    let document = self.load_prompt(&reference, path, field)?;
                    let prepared = self.record_prompt_reference(&document, &with, origin, state, placement, guard.as_ref());
                    let owner_isolation = self.owner_isolation();
                    isolated = owner_isolation.as_ref().clone();
                    defaults.retain(|key, _| !isolated.contains(key));
                    let parent = self.supplied_layers(&resolution);
                    let sender_context = resolution.for_source(&self.owner);
                    let owner_authored = self.owner_authored();
                    let sender = super::caller_values::Sender {
                        isolation: &owner_isolation, context: &sender_context, received: parent.as_ref(), authored: owner_authored.as_deref(),
                    };
                    let snapshot = sender.bound_snapshot(state.data());
                    let layers = sender.call(&snapshot, &Map::new(), &Default::default(), &defaults, &resolution);
                    provider = Some(self.predict_provider(&document, &with, &prepared, origin, property, &layers)?);
                    let effective = sender.call(&snapshot, &prepared.evaluated, &prepared.evaluated_files, &defaults, &resolution);
                    prewarm_prompt_call = self.record_call_inputs(&document, placement, &effective);
                    PreflightAction::Prompt { path: document, reference }
                }
            }
            ExecutableField::Shell => {
                let site = SiteScope {
                    origin,
                    label,
                    property: property_child(property, field.key()),
                    state,
                    placement,
                    guard: guard.as_ref(),
                };
                let (commands, approvals, sites) = self.resolve_shell_commands(value, &site)?;
                preflight_approvals = approvals;
                shell_sites = sites;
                PreflightAction::Shell { commands }
            }
            ExecutableField::SideEffect => PreflightAction::SideEffect {
                action: value.clone(),
                authored_set_order: authored
                    .child(field.key())
                    .child("set")
                    .order()
                    .owned_key_order(),
            },
            ExecutableField::Group => {
                let group = self.load_group(
                    value,
                    origin,
                    label,
                    &property_child(property, field.key()),
                    &authored.child(field.key()),
                    state,
                    placement.position,
                )?;
                PreflightAction::Group(group)
            }
            ExecutableField::Sequence => {
                PreflightAction::Sequence(Box::new(self.load_sequence(
                    value, options, origin, label, property, authored, state, placement,
                )?))
            }
            ExecutableField::Task => {
                let reference = expect_reference(value, field, label, origin, &property_child(property, field.key()))?;
                self.guard_override = (!when.is_empty()).then(|| (when.clone(), when_property.clone()));
                let mut task = self.load_external_task(
                    &reference,
                    origin,
                    label,
                    &Self::dispatch_property(authored, property, field),
                    state,
                    group_defaults,
                    placement,
                )?;
                // The referencing site's guard decides whether the reference
                // runs at all, so it stands above one the task file declares.
                if let Some(when) = option_string(options, "when") {
                    task.when = Some(when);
                }
                return Ok(task);
            }
        }};

        let mut agent_advisory = None;
        match &action {
            PreflightAction::Prompt { path, .. } => {
                if let Some(prediction) = &mut provider
                    && prediction.class() == providers::TaskProviderClass::Missing
                {
                    let mut evidence = self.runtime_agent.clone().filter(|_| !isolated.contains("agent"));
                    if let Some(document) = self.graph.prompt_document(path)
                        && let Some(initialize) = document.markdown.frontmatter().as_map().get("initialize")
                    {
                        let event = serde_json::json!({ "initialize": initialize });
                        if let Ok(lifecycle) = parse_lifecycle_config(&event, path) {
                            evidence = providers::initializer_agent(&lifecycle.stacks.initialize, evidence, path);
                        }
                    }
                    agent_advisory = providers::apply_agent_evidence(prediction, evidence);
                }
            }
            PreflightAction::Deferred(_) => {
                // The sender's isolation withholds its `agent` (live, fallback,
                // or runtime-written) from the target, as for a `prompt:` task.
                let withheld = self.owner_isolation().contains("agent");
                let defined = with.get("agent")
                    .or_else(|| state.data().get("agent").filter(|_| !withheld))
                    .filter(|value| !value.is_null());
                let fallback = defaults.get("agent").filter(|_| !withheld).map(|record| record.raw());
                if !defined.or(fallback).is_some_and(crate::composition::hints::agent_value_names_a_hint) {
                    agent_advisory = Some(if self.runtime_agent.is_some() && !withheld {
                        providers::AgentAdvisory::ConditionalSet
                    } else {
                        providers::AgentAdvisory::UnverifiableTarget
                    });
                }
            }
            _ => {}
        }

        // Group defaults apply to the resolved prompt action. A `prompt:`
        // that resolves to a child sequence leaves both defaults unused.
        let prompt_task = matches!(action, PreflightAction::Prompt { .. });
        let declared_operation = option_string(options, "operation");
        if prompt_task && let Some(operation) = &declared_operation {
            self.note_declared_operation(operation);
        }
        let operation = declared_operation.or_else(|| prompt_task.then(|| group_defaults.and_then(|d| d.operation.clone())).flatten());
        let flow = option_string(options, "flow")
            .or_else(|| prompt_task.then(|| group_defaults.and_then(|d| d.flow.clone())).flatten());

        let mut task = PreflightTask {
            name: option_string(options, "name"),
            label: label.to_string(),
            action,
            with,
            prewarm_prompt_call,
            data_defaults: defaults,
            caller_layers: self.supplied_layers(&resolution),
            isolated_call_keys: isolated,
            caller_isolation: self.owner_isolation(),
            sender_authored: self.owner_authored(),
            timeout: options.get("timeout").cloned(),
            when: option_string(options, "when"),
            operation,
            flow,
            setup: options.get("setup").cloned(),
            teardown: options.get("teardown").cloned(),
            origin_dir,
            origin_path: origin.to_path_buf(),
            caller_owner: self.owner.clone(),
            shell_schema_owner: self.shell_schema_owner.clone(),
            authored: authored.clone(),
            diagnostic: TaskDiagnosticProvenance {
                source_path: origin.to_path_buf(),
                action_property: property_child(property, field.key()),
                task_property: property.to_string(),
            },
            approved_stack_commands: Vec::new(),
            preflight_approvals,
            position: placement.position,
            shell_sites,
            approved_set_values: Vec::new(),
            // Assigned once the whole graph is walked.
            identity: TaskIdentity::default(),
            provider,
            agent_advisory,
        };

        let site = SiteScope {
            origin,
            label,
            property: property.to_string(),
            state,
            placement,
            guard: None,
        };
        self.collect_lifecycle_shell(&mut task, &site)?;
        if !self.write_back_suppressed {
            match &task.action {
                PreflightAction::Prompt { path, .. }
                    if self.graph.prompt_document(path).is_some_and(|document| document.inline_compose) =>
                {
                    self.inline_registrations.insert(path.clone());
                }
                PreflightAction::Sequence(sequence)
                    if sequence.markdown_action == Some(crate::composition::CompositionMode::InlineFrontmatterPrompt) =>
                {
                    self.inline_registrations.insert(sequence.origin_path.clone());
                }
                _ => {}
            }
        }
        Ok(task)
    }

    #[allow(clippy::too_many_arguments)]
    fn load_sequence(
        &mut self, value: &Value, options: &Map<String, Value>, origin: &Path,
        label: &str, property: &str, authored: &AuthoredTask,
        state: &EffectiveState, placement: Placement,
    ) -> Result<PreflightSequence, CompositionError> {
        let refresh = self.refresh;
        let spec = super::grammar::classify_source(value)?;
        self.load_sequence_with(spec, ExecutableField::Sequence, options, origin, label, property, authored, state, placement, refresh)
    }

    /// Load a nested `sequence:` task. With `refresh` (a nested reread), the
    /// container's declarations, check, and events are read again from the
    /// current source, and its rows are read as authored only so their
    /// commands are discovered for the approval check: no template is filled
    /// and no `$state` judges them. The caller keeps its frozen plan.
    #[allow(clippy::too_many_arguments)]
    fn load_sequence_with(
        &mut self, spec: super::grammar::SequenceSourceSpec, field: ExecutableField, options: &Map<String, Value>, origin: &Path,
        label: &str, property: &str, authored: &AuthoredTask,
        state: &EffectiveState, placement: Placement, refresh: bool,
    ) -> Result<PreflightSequence, CompositionError> {
        use super::grammar::SequenceSourceSpec;
        let resolution = self.source_context_for(origin)
            .map_or_else(|| self.file_resolution_context.clone(), |context| context.file_resolution_context().clone());
        // A check's list (inline or referenced) sets unreadable items aside: their authored
        // positions and failures.
        let with = option_map(options, "with");
        let parent = self.supplied_layers(&resolution);
        let defaults = self.call_defaults(state, options, &resolution);
        let owner_isolation = self.owner_isolation();
        let sender_context = resolution.for_source(&self.owner);
        let owner_authored = self.owner_authored();
        let sender = super::caller_values::Sender { isolation: &owner_isolation, context: &sender_context, received: parent.as_ref(), authored: owner_authored.as_deref() };
        let snapshot = sender.bound_snapshot(state.data());
        let mut resolved_reference = None;
        let isolated_call_keys = owner_isolation.as_ref().clone();
        let called;
        let mut recovered_items = None;
        let (plan, child_origin, child_authored, events, entered, frontmatter, inline_schema, child_isolation) = match spec {
            SequenceSourceSpec::Inline(items) => {
                let list_property = property_child(property, "sequence");
                // The task's own declarations, judged on every read (a reread
                // included) whatever its guard says.
                let selected = authored.selected_location();
                let (source_path, source_property) = selected.as_ref().map_or(
                    (origin, property), |(path, property)| (*path, property.as_str()),
                );
                let declarations = super::declarations::inline_container_declarations(options, source_path, source_property)?;
                let inline_schema = declarations.check
                    .map(|check| self.graph.nested_sources.prepared_task_schema(
                        check, authored, origin, property, &resolution,
                    ))
                    .transpose()?;
                let child_isolation = super::caller_values::inline_isolation(inline_schema.as_ref());
                let recorded = !with.is_empty();
                let explicit = if recorded {
                    self.record_prompt_reference(origin, &with, origin, state, placement, None)
                } else {
                    PreparedWith { evaluated: with, ..PreparedWith::default() }
                };
                let layers = sender.call(&snapshot, &explicit.evaluated, &explicit.evaluated_files, &defaults, &resolution);
                // The reference carries the call's layers, bindings included,
                // so approval composes it as the run does rather than
                // rebuilding its `with:` from text.
                if recorded {
                    let _ = self.record_call_inputs(origin, placement, &layers);
                }
                called = Some(layers);
                let mut plan = match refresh {
                    // The reread rows as authored, for discovering their
                    // commands only: no template fill, no `$state`.
                    true => super::normalize::normalize_plan_at(
                        &items, super::model::SequenceSource::Inline, origin, true, &list_property,
                    )?,
                    false => {
                        // An inline list fills its template from its enclosing
                        // owner's prepared values, never the step view's
                        // authored ones: defaults, derived values, and
                        // coercion apply as they do for a root template.
                        let keys = super::formal::FormalKeys { template: declarations.template, state_schema: declarations.state };
                        let mut values = (*self.owner_template_values(&keys)?).clone();
                        // The list has no frontmatter of its own: beside the
                        // owner's prepared values, its template reads what the
                        // call hands it.
                        if let Some(layers) = &called {
                            values.values.retain(|key, _| !isolated_call_keys.contains(key));
                            for (key, value) in layers.inherited.iter().flat_map(|inherited| inherited.values.iter()) {
                                if values.values.get(key).is_none_or(Value::is_null) {
                                    values.values.insert(key.clone(), value.clone());
                                }
                            }
                            values.values.extend(layers.layered_overrides().values().clone());
                            for (key, record) in &layers.data_defaults {
                                if values.values.get(key).is_none_or(Value::is_null) {
                                    values.values.insert(key.clone(), record.raw().clone());
                                }
                            }
                        }
                        let owner = super::formal::FormalOwner {
                            keys, declaring_path: origin, list_property: &list_property, values: &values,
                        };
                        let render = super::formal::FormalRender {
                            file_resolution_context: &resolution,
                            compose_context: Some(&self.context),
                            recover: self.recovering_rows(),
                            slot_session: self.graph.nested_sources.slot_session.as_ref(),
                        };
                        let recovered = super::formal::render_formal_plan(
                            items.clone(), owner, super::model::SequenceSource::Inline, origin, true, render,
                        )?;
                        if render.recover {
                            let failures = recovered.failures.into_iter()
                                .map(|failure| (failure.index, items.get(failure.index).cloned().unwrap_or(Value::Null), failure.error))
                                .collect::<Vec<_>>();
                            recovered_items = Some((recovered.ordinals, failures));
                        }
                        recovered.plan
                    }
                };
                // A body step composes the list's own document, so approval
                // discovers that document under the call's layers, as a
                // `prompt:` task calling it would be discovered.
                if plan.steps.iter().any(|step| step.executable.is_none())
                    && self.register_body_document(origin)?
                    && !recorded
                    && let Some(layers) = &called
                {
                    self.record_prompt_reference(origin, &Map::new(), origin, state, placement, None);
                    let _ = self.record_call_inputs(origin, placement, layers);
                }
                let child_authored = authored.child("sequence");
                plan.authored = child_authored.order().clone();
                (plan, origin.to_path_buf(), child_authored, options.clone(), false, None, inline_schema, child_isolation)
            }
            SequenceSourceSpec::Reference(reference) => {
                let path = self.resolve_reference(&reference.reference, origin, field)?;
                resolved_reference = Some(super::SequenceReference {
                    reference: biscuit_file::to_forward_slash_string(&path),
                    ..reference.clone()
                });
                self.enter(&path)?;
                let unread_owner = self.checking().then_some(&reference);
                let (document, order) = self.load_data_document(&path, field, unread_owner)?;
                if source_resolution::is_whole_reference(&reference) {
                    source_resolution::reject_list_dispatch(&document.value, &path, document.text(), origin, &Self::dispatch_property(authored, property, field))?;
                    if let Some(source) = document.markdown_source(&path) {
                        let class = crate::composition::classify_document(&path, Some(source.markdown.frontmatter()));
                        if !matches!(class, Some(crate::composition::DocumentClass::ComposeSequence | crate::composition::DocumentClass::InlineSequence))
                            && !(self.checking() && document.value.get("sequence").is_some())
                        {
                            return Err(CompositionError::SequenceOperationMismatch {
                                executable: field, reference: reference.reference, target: path, class,
                                site: Box::new(SequenceSite::unlocated()),
                            });
                        }
                        self.leave();
                        let prepared = self.record_prompt_reference(&path, &with, origin, state, placement, None);
                        let defaults = self.call_defaults(state, options, &resolution);
                        return self.load_markdown_sequence(source, origin, label, property, state, placement, &prepared.evaluated, &prepared.evaluated_files, defaults);
                    }
                }
                let child_isolation = if source_resolution::is_whole_reference(&reference) && let Some(root) = document.value.as_object() {
                    let source = source_resolution::whole_document_source(&path, root, &document.orders)?;
                    crate::composition::schema::document_isolated_keys(
                        &source.markdown, &source.resolved_path, &resolution.for_source(&source.resolved_path),
                    )
                } else {
                    super::caller_values::inline_isolation(None)
                };
                let explicit = self.record_prompt_reference(&path, &with, origin, state, placement, None);
                let layers = sender.call(&snapshot, &explicit.evaluated, &explicit.evaluated_files, &defaults, &resolution);
                let _ = self.record_call_inputs(&path, placement, &layers);
                called = Some(layers);
                let formal = source_resolution::is_formal_sequence(&document.value, &reference);
                // A list document is data its rows are read from, never a
                // whole document with events and values of its own.
                let list = source_resolution::is_list_document(&document.value, &reference, &path);
                let whole = reference.offset.is_none() && reference.operator.is_none() && !list;
                let formal_root = document.value.as_object().filter(|_| formal);
                if !formal {
                    self.note_loaded_part(&path, None);
                }
                let plan = match (refresh, formal_root) {
                    // A reread whole document's declarations are judged
                    // again, and its rows are read as authored, for
                    // discovering their commands only.
                    (true, Some(root)) => {
                        super::grammar::validate_sequence_root(root, &path)?;
                        super::formal::formal_keys(root, &path)?;
                        let items = source_resolution::formal_sequence_items(root, &path)?;
                        super::normalize::normalize_plan_at(
                            items, super::model::SequenceSource::External { path: path.clone() }, origin, true, "sequence",
                        )?
                    }
                    _ => {
                        if self.checking() {
                            let authored = crate::composition::lifecycle::bindings::AuthoredDocument {
                                frontmatter: &document.value,
                                body: document.markdown.as_ref().map_or("", Markdown::content),
                                body_line_offset: document.markdown.as_ref().map_or(0, Markdown::frontmatter_line_count),
                            };
                            for error in check::unread_referenced_root_failures(&reference, &path, authored, &self.caller_setters) {
                                self.recover_in_task(Err(error))?;
                            }
                        }
                        // A whole referenced document's template reads its
                        // prepared frontmatter under the folded caller inputs.
                        // A list document's templates read the prepared values
                        // of the owner the walk is inside, as the run reads
                        // them; a data operator reads the step's view.
                        let list_values = match list {
                            true => Some(self.prepared_owner_values(&self.owner.clone())?),
                            false => None,
                        };
                        // With the walk's captured context, a template
                        // expression reads the document's prepared values.
                        let mut options = super::SequenceSourceOptions::new(&resolution).with_compose_context(&self.context);
                        if let Some(supplied) = &called { options = options.with_caller_layers(supplied); }
                        if let Some(invocation) = self.invocation { options = options.with_invocation(invocation); }
                        if let Some(session) = &self.graph.nested_sources.slot_session { options = options.with_slot_session(session); }
                        let caller: &dyn super::expr::DocumentFrontmatter = match &list_values {
                            Some(values) => &**values,
                            None => &self.step_frontmatter,
                        };
                        if self.recovering_rows() {
                            let (recovered, items) = source_resolution::plan_referenced_sequence_recovering(
                                &reference, &path, &document.value, Arc::clone(&document.orders),
                                origin, caller, true, &options, &mut Vec::new(),
                            )?;
                            let failures = recovered.failures.into_iter()
                                .map(|failure| (failure.index, items.get(failure.index).cloned().unwrap_or(Value::Null), failure.error))
                                .collect::<Vec<_>>();
                            recovered_items = Some((recovered.ordinals, failures));
                            recovered.plan
                        } else {
                            source_resolution::plan_referenced_sequence(
                                &reference, &path, &document.value, Arc::clone(&document.orders),
                                origin, caller, true, &options,
                            )?
                        }
                    }
                };
                // A reference to a whole sequence document brings the
                // document's events and its authored properties; an offset or
                // operator selects a list of steps, which has neither.
                let frontmatter = whole.then(|| document.value.as_object().cloned()).flatten();
                crate::note_work!(ReferencedDocumentNodes, frontmatter.as_ref().map_or(0, crate::work_counters::value_nodes));
                let events = frontmatter.clone().unwrap_or_default();
                let child_authored = if let Some(offset) = &reference.offset {
                    offset.split('.').fold(order, |cursor, segment| cursor.child(segment))
                } else if document.value.is_array() {
                    order
                } else if list {
                    order.child(darkmatter::markdown::lists::policy::BUILTIN_ROWS_PROPERTY)
                } else {
                    order.child("sequence")
                };
                (plan, path, AuthoredTask::from(child_authored), events, true, frontmatter, None, child_isolation)
            }
            _ => return Err(CompositionError::sequence_invalid(
                crate::composition::error::Fault::of(crate::composition::error::SequenceRule::NestedSourceType),
                "a nested `sequence:` must be a list or file reference",
                SequenceSite::at(origin, &property_child(property, "sequence")).in_task(label),
            )),
        };
        let mut event_root = Map::new();
        for key in super::grammar::CONTAINER_EVENT_KEYS {
            if let Some(value) = events.get(*key) { event_root.insert((*key).into(), value.clone()); }
        }
        let events_owner = if entered { "" } else { property };
        let mut lifecycle = parse_lifecycle_config(&Value::Object(event_root), &child_origin)
            .map_err(|error| call_failure_in_container(error, events_owner))?;
        // An inline list's loop sits on its task entry; a whole referenced
        // document's at its root. A selection of steps has no loop.
        let loop_location = if entered {
            crate::composition::LoopLocation::document_root(&child_origin)
        } else {
            crate::composition::LoopLocation { source_path: origin.to_path_buf(), property: property_child(property, "loop") }
        };
        let loop_config = super::grammar::container_loop(&events, crate::composition::LoopOwner::Sequence, &loop_location)?
            .map(|block| {
                lifecycle.stacks.loop_gate = block.gate;
                PreflightLoop { config: block.config, location: loop_location }
            });
        providers::collect_config_written_keys(&lifecycle, &crate::composition::lifecycle::LifecycleSignal::ALL, &mut self.written_keys);
        providers::collect_rows_written_keys(&events, &child_origin, &mut self.written_keys);
        providers::collect_written_keys(&lifecycle.stacks.initialize, &mut self.target_writes);
        // An inline list's events sit on its task; a whole document's at its
        // root.
        let events_authored = if entered { AuthoredTask::default() } else { authored.clone() };
        let parent_layers = self.caller_layers.clone();
        if let Some(layers) = &called {
            self.caller_layers = Some(layers.clone());
        }
        let child_key = canonical(&child_origin);
        // Each call can prepare a different document state even when it
        // uses the same parsed file.
        let previous_owner_values = if frontmatter.is_some() {
            self.owner_values.remove(&child_key)
        } else { None };
        let enclosing = called.as_ref().map(|layers| {
            let authored: Option<Map<String, Value>> = frontmatter.as_ref().map(|frontmatter| frontmatter.iter()
                .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value))).collect());
            let decided = self.root_writes_decided(authored.as_ref(), Some(layers));
            let mut values = layers.folded_values(authored.as_ref());
            // An inline list or selection is its lexical caller's scope, so
            // it keeps the caller's own fallback declaration for its calls,
            // under the nearer entries its own task declares.
            if frontmatter.is_none() {
                let mut local = state.data().get("default-values").cloned();
                let own: Map<String, Value> = option_map(options, "default-values").into_iter().filter(|(_, value)| !value.is_null()).collect();
                if !own.is_empty() {
                    let mut merged = local.as_ref().and_then(Value::as_object).cloned().unwrap_or_default();
                    merged.extend(own);
                    local = Some(Value::Object(merged));
                }
                if let Some(local) = local {
                    values.insert("default-values".into(), local);
                }
            }
            crate::note_work!(PreflightStepFrontmatterNodes, crate::work_counters::value_nodes(values.iter()));
            crate::note_work!(PreflightDeferredScanNodes, crate::work_counters::value_nodes(values.iter()));
            let mut derived = derived_deferred_keys(values.iter(), &sequence_deferred_roots(), &HashSet::new());
            let (values, authored) = if frontmatter.is_some() {
                let (values, late, authored) = self.prepared_view(&child_origin, values);
                derived.extend(late);
                (values, Arc::new(authored))
            } else {
                let values = SharedFrontmatter::from(values).with_bindings(layers.folded_files());
                let inherited = |key: &String| values.contains_key(key) && !layers.caller_input_records.get(key)
                    .is_some_and(|record| record.is_explicit());
                derived.extend(self.step_derived.iter().filter(|key| inherited(key)).cloned());
                let authored = self.step_authored.iter().filter(|(key, _)| inherited(key))
                    .map(|(key, value)| (key.clone(), value.clone())).collect();
                (values, Arc::new(authored))
            };
            (std::mem::replace(&mut self.step_frontmatter, values),
             std::mem::replace(&mut self.step_derived, derived),
             std::mem::replace(&mut self.step_authored, authored),
             std::mem::replace(&mut self.owner, child_key.clone()),
             std::mem::replace(&mut self.root_writes_decided, decided))
        });
        let prewarm_frontmatter = self.step_frontmatter.clone();
        let prewarm_late = self.step_derived.clone();
        self.filter_agent_evidence(&isolated_call_keys);
        let parent_isolation = self.owner_isolation.replace(Arc::clone(&child_isolation));
        // A whole document types its own rows and events; an inline list and
        // rows selected as data stay under the enclosing declaration.
        let parent_shell_owner = frontmatter.is_some().then(|| self.shell_schema_owner.replace(child_key.clone()));
        let result = self.load_sequence_children(
            &plan, &mut lifecycle, containers::ContainerOwner { values: &events, authored: &events_authored }, &child_origin, &child_authored, label, property, entered,
            state, enclosing.is_some(), placement, recovered_items, false,
        );
        if let Some(parent_shell_owner) = parent_shell_owner {
            self.shell_schema_owner = parent_shell_owner;
        }
        self.owner_isolation = parent_isolation;
        if let Some((step_frontmatter, step_derived, step_authored, owner, decided)) = enclosing {
            self.step_frontmatter = step_frontmatter;
            self.step_derived = step_derived;
            self.step_authored = step_authored;
            self.owner = owner;
            self.root_writes_decided = decided;
        }
        if frontmatter.is_some() {
            self.owner_values.remove(&child_key);
            if let Some(values) = previous_owner_values {
                self.owner_values.insert(child_key, values);
            }
        }
        self.caller_layers = parent_layers;
        if entered { self.leave(); }
        Ok(PreflightSequence {
            steps: result?, plan, lifecycle: Box::new(lifecycle), origin_path: child_origin, frontmatter, loop_config, inline_schema,
            markdown_action: None, markdown_source: None, isolated_call_keys, own_isolation: child_isolation, resolved_reference,
            prewarm_frontmatter, prewarm_late,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn load_markdown_sequence(
        &mut self, source: ResolvedCompositionSource, origin: &Path, label: &str, property: &str,
        state: &EffectiveState, placement: Placement, explicit: &Map<String, Value>,
        explicit_files: &darkmatter::markdown::compose::FileValueBindings,
        defaults: darkmatter::markdown::compose::CallerInputRecords,
    ) -> Result<PreflightSequence, CompositionError> {
        let path = &source.resolved_path;
        let spec = if self.checking() {
            let root = source.markdown.frontmatter().as_map();
            let value = root.get("sequence").ok_or_else(|| CompositionError::sequence_undefined(path))?;
            super::grammar::classify_source(value).map_err(|error| error.locate_sequence(path, "sequence", None))?
        } else {
            super::admit_authored_sequence(&source)?
        };
        let markdown_action = super::states::markdown_action(&source);
        let authored = crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter());
        let mut lifecycle = parse_lifecycle_config(&authored, path)?;
        let loop_location = crate::composition::LoopLocation::document_root(path);
        let events = authored.as_object().expect("frontmatter is an object");
        let loop_config = super::grammar::container_loop(events, crate::composition::LoopOwner::Sequence, &loop_location)?
            .map(|block| {
                lifecycle.stacks.loop_gate = block.gate;
                PreflightLoop { config: block.config, location: loop_location }
            });
        let resolution = self.source_context_for(path)
            .map_or_else(|| self.file_resolution_context.for_source(path), |context| context.file_resolution_context().clone());
        let parent = self.source_context_for(origin)
            .map_or_else(|| self.file_resolution_context.for_source(origin), |context| context.file_resolution_context().clone());
        let own_isolation = crate::composition::schema::document_isolated_keys(&source.markdown, path, &resolution);
        let owner_isolation = self.owner_isolation();
        let isolated_call_keys = owner_isolation.as_ref().clone();
        let supplied = self.supplied_layers(&parent);
        let sender_context = parent.for_source(&self.owner);
        let owner_authored = self.owner_authored();
        let sender = super::caller_values::Sender { isolation: &owner_isolation, context: &sender_context, received: supplied.as_ref(), authored: owner_authored.as_deref() };
        let snapshot = sender.bound_snapshot(state.data());
        let layers = sender.call(&snapshot, explicit, explicit_files, &defaults, &parent);

        self.enter(path)?;
        self.graph.authored_sources.entry(path.clone()).or_insert_with(|| Some(source.original_text.as_bytes().to_vec()));
        self.capture_log.push(path.clone());
        let _ = self.record_call_inputs(path, placement, &layers);
        if self.graph.prompt_document(path).is_none() {
            self.graph.push_prompt_document(PromptDocument {
                path: path.clone(), markdown: source.markdown.clone(),
                inline_compose: markdown_action == Some(crate::composition::CompositionMode::InlineFrontmatterPrompt),
                has_schema: events.contains_key("$schema"),
            });
        }
        let session = crate::composition::passive_scope::current().map_or_else(
            darkmatter::markdown::compose::passive::PassiveSession::new,
            |session| session.forking_declarations(),
        );
        if let Ok(mutation_root) = crate::invocation_context::lifecycle_mutation_root(self.invocation, &resolution) {
            let writes = darkmatter::lifecycle::created_files(&lifecycle.stacks.initialize);
            crate::composition::initializer_writes::declare_writes(&session, &writes, path, &resolution, mutation_root);
        }
        let mut written = HashSet::new();
        providers::collect_written_keys(&lifecycle.stacks.initialize, &mut written);
        for key in written {
            session.defer_written(&key, darkmatter::markdown::compose::passive::DeferralReason::WrittenAtLaunch { name: key.clone() });
        }
        let scope = crate::composition::passive_scope::enter(session);
        let deferred_reference = matches!(&spec, super::SequenceSourceSpec::Reference(reference) if
            match source_resolution::resolve_sequence_reference(&reference.reference, ExecutableField::Sequence, path, &resolution) {
                Ok(path) => source_resolution::changed_reference(&path).is_some(),
                Err(_) => source_resolution::created_reference(&reference.reference, path, &resolution).is_some(),
            });
        let dynamic = match &spec {
            super::SequenceSourceSpec::Shell(command) => {
                if let Some(refusal) = crate::composition::preflight::shell_source_blacklist_refusal(command, path) { return Err(refusal); }
                // Recorded as the key the runner looks up when it runs the
                // source, so spacing or quoting cannot miss the approval.
                let command = crate::harness::shell::normalized_command_key(command).unwrap_or_else(|| command.clone());
                self.graph.push_shell_command(DiscoveredCommand {
                    command, source_file: path.clone(), origin: format!("{label} → sequence source"),
                    property: Some("sequence".into()), exact_call: false,
                });
                true
            }
            _ => false,
        };
        let options = super::SequenceSourceOptions::new(&resolution).with_compose_context(&self.context)
            .with_caller_layers(&layers).with_admitted_source(&spec).with_nested_sources(&self.graph.nested_sources);
        let options = if let Some(slots) = &self.graph.nested_sources.slot_session { options.with_slot_session(slots) } else { options };
        let (planned, recovered) = if let Some(check) = self.check.as_mut() {
            match check.recover_markdown_owner(&source, &self.caller_setters, &options) {
                Some((plan, recovered)) => (Ok(Some(plan)), Some(recovered)),
                None => (Ok(None), None),
            }
        } else if dynamic || deferred_reference {
            (Ok(None), None)
        } else {
            (super::resolve_sequence_plan_with(&source, options), None)
        };
        drop(scope);
        let plan = match planned {
            Ok(Some(plan)) => plan,
            Err(error) if error.deferral_reason().is_none() => return Err(error),
            _ => super::normalize::normalize_plan(&[], super::SequenceSource::Inline, path, true)?,
        };
        let child_authored = AuthoredTask::from(AuthoredOrder::new(Arc::new(source.markdown.frontmatter().mapping_orders().clone()), "/sequence"));
        let mut prepare = layers.apply_to(crate::composition::PrepareOptions::new(resolution.clone()))
            .resolving_document_from(resolution);
        prepare.prepared_context = Some(self.context.clone());
        prepare.defer_schema_verdict = true;
        let prepared = super::document::prepare_sequence_document_values(
            &source, prepare, markdown_action.unwrap_or(crate::composition::CompositionMode::ChainedDocument),
        )?;
        let prewarm_frontmatter = SharedFrontmatter::from(prepared.values).with_bindings(prepared.file_values);
        let parent_values = std::mem::replace(&mut self.step_frontmatter, prewarm_frontmatter.clone());
        let parent_owner = std::mem::replace(&mut self.owner, canonical(path));
        let parent_shell_owner = self.shell_schema_owner.replace(canonical(path));
        let parent_layers = self.caller_layers.replace(layers);
        let parent_isolation = self.owner_isolation.replace(Arc::clone(&own_isolation));
        self.filter_agent_evidence(&isolated_call_keys);
        let steps = self.load_sequence_children(
            &plan, &mut lifecycle, containers::ContainerOwner { values: events, authored: &AuthoredTask::default() }, path, &child_authored, label, property, true, state, true, placement, recovered, markdown_action.is_some(),
        );
        self.step_frontmatter = parent_values;
        self.owner = parent_owner;
        self.shell_schema_owner = parent_shell_owner;
        self.caller_layers = parent_layers;
        self.owner_isolation = parent_isolation;
        self.leave();
        let steps = steps?;
        Ok(PreflightSequence {
            steps, plan, lifecycle: Box::new(lifecycle), origin_path: path.clone(),
            frontmatter: Some(events.clone()), loop_config, inline_schema: None, markdown_action,
            markdown_source: Some(source), isolated_call_keys, own_isolation, resolved_reference: None,
            prewarm_frontmatter, prewarm_late: HashSet::new(),
        })
    }

    /// Prepare a nested sequence's events and children. With `own_state`
    /// they read the referenced document's state that
    /// [`Self::load_sequence`] installed as the step frontmatter; otherwise
    /// the enclosing scope's `state`.
    #[allow(clippy::too_many_arguments)]
    fn load_sequence_children(
        &mut self, plan: &SequencePlan, lifecycle: &mut crate::composition::LifecycleConfig,
        events: containers::ContainerOwner<'_>, child_origin: &Path,
        child_authored: &AuthoredTask, label: &str, property: &str, entered: bool,
        state: &EffectiveState, own_state: bool, placement: Placement,
        recovered_items: Option<RecoveredItems>, called_body: bool,
    ) -> Result<Vec<PreflightStep>, CompositionError> {
        let referenced_state;
        let state = if own_state {
            referenced_state = reapproval::early_binding_state(&self.step_frontmatter, state.context().clone())?;
            &referenced_state
        } else { state };
        // A check records a failed event at the container's task and still
        // reads its children.
        self.runtime_agent = providers::initializer_agent(
            &lifecycle.stacks.initialize, self.runtime_agent.take(), child_origin,
        );
        let events = self.prepare_container_events(lifecycle, Some(events), child_origin, label, state, placement);
        self.recover_container_events(events)?;
        self.note_container_entry_writes(lifecycle, &check::CONTAINER_ENTRY, child_origin);
        self.note_container_children();
        let child_property = |index: usize| if entered { format!("sequence[{index}]") }
            else { property_child(property, &format!("sequence[{index}]")) };
        let (ordinals, failures) = recovered_items.unzip();
        // A check's unreadable items are recorded in authored order among
        // the readable ones.
        let mut failures = failures.unwrap_or_default().into_iter().peekable();
        let mut steps = Vec::with_capacity(plan.steps.len());
        for (index, step) in plan.steps.iter().enumerate() {
            let ordinal = ordinals.as_ref().and_then(|ordinals| ordinals.get(index).copied()).unwrap_or(index);
            while let Some((failed, item, error)) = failures.next_if(|(failed, ..)| *failed < ordinal) {
                self.record_child_item_failure(failed, &item, error, child_origin, &child_property, plan);
            }
            let child_label = format!("{label} → step {} (`{}`)", ordinal + 1, step.state.id);
            let child_property = child_property(ordinal);
            let seed = check::SiteSeed {
                slot: check::Slot::SequenceChild(ordinal), name: step.name.clone(), file: child_origin,
                property: child_property.clone(), item: &step.raw_state,
                executable: step.executable.as_ref().map(|executable| executable.field),
                seq: self.checking().then(|| super::build_step_overlay(plan, index).as_set_overrides(None)
                    .get("seq").cloned()).flatten(),
                row: plan.source.data_row(ordinal),
                data_source: Some(&plan.source),
                authored_list: (!plan.source.is_dynamic()).then_some((child_authored.order(), ordinal)),
            };
            let mut body_provider = None;
            let mut body_agent_advisory = None;
            let task = self.check_task(seed, |loader| {
                if let Some(executable) = &step.executable {
                    return loader.load_step_task(executable, child_origin, &child_label, &child_property,
                        &child_authored.sequence_row(&plan.source, ordinal, &step.raw_state), state, None,
                        Placement { position: placement.position.child(ordinal), in_group: placement.in_group }).map(Some);
                }
                if loader.checking() && let Some(layers) = loader.caller_layers.clone() {
                    loader.record_body_call(&layers);
                }
                if called_body && let Some(layers) = loader.caller_layers.clone() {
                    let mut prediction = loader.predict_provider(child_origin, &Map::new(), &PreparedWith::default(),
                        child_origin, &child_property, &layers)?;
                    body_agent_advisory = providers::apply_agent_evidence(&mut prediction, loader.runtime_agent.clone());
                    loader.record_body_provider(prediction.clone(), body_agent_advisory, child_origin, &layers,
                        Placement { position: placement.position.child(ordinal), in_group: placement.in_group });
                    body_provider = Some(prediction);
                }
                Ok(None)
            })?;
            if let Some(task) = &task {
                self.note_target_writes(task);
            }
            steps.push(PreflightStep { index, id: step.state.id.clone(), name: step.name.clone(), task, body_provider, body_agent_advisory });
        }
        for (failed, item, error) in failures {
            self.record_child_item_failure(failed, &item, error, child_origin, &child_property, plan);
        }
        Ok(steps)
    }

    /// Record the unreadable item at `index` of a nested list.
    fn record_child_item_failure(
        &mut self, index: usize, item: &Value, error: CompositionError, origin: &Path,
        property: &dyn Fn(usize) -> String,
        plan: &SequencePlan,
    ) {
        let seed = check::SiteSeed {
            slot: check::Slot::SequenceChild(index), name: check::item_name(item, index), file: origin,
            property: property(index), item, executable: check::item_executable(item),
            seq: None, row: plan.source.data_row(index), data_source: Some(&plan.source),
            authored_list: (!plan.source.is_dynamic()).then_some((&plan.authored, index)),
        };
        self.record_item_failure(seed, error);
    }

    /// Expand a `task: <file-ref>` reference into the task it names.
    ///
    /// The reference is exclusive and immutable at the referencing site: the
    /// referenced file supplies the executable *and* every option, so nothing
    /// from the referencing step is merged in.
    #[allow(clippy::too_many_arguments)]
    fn load_external_task(
        &mut self,
        reference: &str,
        origin: &Path,
        label: &str,
        dispatch_property: &str,
        state: &EffectiveState,
        group_defaults: Option<&GroupDefaults>,
        placement: Placement,
    ) -> Result<PreflightTask, CompositionError> {
        let path = self.resolve_reference(reference, origin, ExecutableField::Task)?;
        let (document, authored) = self.load_data_document(&path, ExecutableField::Task, None)?;
        source_resolution::reject_list_dispatch(&document.value, &path, document.text(), origin, dispatch_property)?;
        let root = expect_object(&document.value, "task file", &path)?;

        expect_kind(root, "task", &path)?;
        if self.checking() && let Some(field) = check::object_executable(root) {
            self.note_referenced_task(field, &path);
        }
        let (field, value, options) = parse_task_object(root, &path, "", self.checking())?;

        let nested_label = format!(
            "{label} → task `{}`",
            biscuit_file::to_forward_slash_string(&path)
        );
        self.enter(&path)?;
        // A task file belongs to no sequence document: its shell sites are
        // untyped unless it enters a whole sequence document itself.
        let enclosing = self.shell_schema_owner.take();
        let result = self.load_task(
            field,
            &value,
            &options,
            &path,
            &nested_label,
            "",
            &AuthoredTask::from(authored),
            state,
            group_defaults,
            placement,
        );
        self.shell_schema_owner = enclosing;
        self.leave();
        result
    }

    /// Capture `path`'s bytes for the graph (first reference only) and log
    /// the reference for the groups being loaded.
    fn capture_source(&mut self, path: &Path) {
        self.graph.capture_source(path);
        self.capture_log.push(path.to_path_buf());
    }

    /// Resolve a `group:` value authored in `origin` into a group node, recording the files
    /// its preparation reads ([`PreflightGroup::sources`]): `origin` and every
    /// file the group's own load referenced.
    #[allow(clippy::too_many_arguments)]
    fn load_group(
        &mut self,
        value: &Value,
        origin: &Path,
        label: &str,
        property: &str,
        authored: &AuthoredTask,
        state: &EffectiveState,
        position: TaskPosition,
    ) -> Result<PreflightGroup, CompositionError> {
        let start = self.capture_log.len();
        // Logged, not captured: the walk captured the authoring document
        // before it reached the group, and a reread must not read it again.
        self.capture_log.push(origin.to_path_buf());
        if let Some(path) = authored.selected_path() {
            self.capture_source(path);
        }
        let mut group = self.load_group_unrecorded(value, origin, label, property, authored, state, position)?;
        // A reread retains the audited legs and prompt registrations.
        if !self.refresh && !self.recovering_write_back && !self.write_back_suppressed {
            self.collect_write_back_collisions(&group, label);
        }
        let mut seen = HashSet::new();
        group.sources = self.capture_log[start..].iter()
            .filter(|path| seen.insert(path.as_path())).cloned().collect();
        Ok(group)
    }

    #[allow(clippy::too_many_arguments)]
    fn load_group_unrecorded(
        &mut self,
        value: &Value,
        origin: &Path,
        label: &str,
        property: &str,
        authored: &AuthoredTask,
        state: &EffectiveState,
        position: TaskPosition,
    ) -> Result<PreflightGroup, CompositionError> {
        match value {
            Value::Object(map) => {
                self.build_group(map, origin, label, property, authored, state, position, true)
            }
            Value::String(raw) => {
                let (name, reference) = split_catalog_reference(raw);
                let path = self.resolve_reference(&reference, origin, ExecutableField::Group)?;
                let (document, document_authored) = self.load_data_document(&path, ExecutableField::Group, None)?;
                source_resolution::reject_list_dispatch(&document.value, &path, document.text(), origin, &if authored.pointer().is_empty() {
                    property.to_owned()
                } else {
                    source_resolution::pointer_property(authored.pointer())
                })?;
                let root = expect_object(&document.value, "group file", &path)?;

                // A catalog selects one named entry, so the group's authored
                // root is that entry's pointer, not the file root.
                let selected_entry = name.clone();
                let (group_map, group_authored, group_property) = match name {
                    Some(name) => {
                        self.note_loaded_part(&path, None);
                        let (index, map) = select_catalog_group(&document, root, &name, &path)?;
                        self.note_loaded_part(&path, Some(format!("groups[{index}]")));
                        (map, document_authored.child("groups").at(index), format!("groups[{index}]"))
                    }
                    None => {
                        expect_kind(root, "group", &path)?;
                        (root, document_authored, String::new())
                    }
                };

                let nested_label = format!(
                    "{label} → group `{}`",
                    biscuit_file::to_forward_slash_string(&path)
                );
                self.enter_reference(&path, selected_entry)?;
                // As a task file: a group file or catalog entry is typed by
                // no sequence document.
                let enclosing = self.shell_schema_owner.take();
                let result = self.build_group(
                    group_map,
                    &path,
                    &nested_label,
                    &group_property,
                    &AuthoredTask::from(group_authored),
                    state,
                    position,
                    false,
                );
                self.shell_schema_owner = enclosing;
                self.leave();
                result
            }
            other => Err(CompositionError::SequenceGroupInvalid {
                group: "<inline>".to_string(),
                origin: origin.to_path_buf(),
                problem: format!(
                    "`group:` must be an inline group object or a file reference, got {}",
                    json_type_name(other)
                ),
                fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupSourceType).actual_type(json_type_name(other)),
                site: Box::new(SequenceSite::at(origin, property).in_task(label)),
            }),
        }
    }

    /// Validate a group definition and expand its tasks. `inline` is a
    /// group object written in its task, whose legs' grammar the task's
    /// grammar judged.
    #[allow(clippy::too_many_arguments)]
    fn build_group(
        &mut self,
        map: &Map<String, Value>,
        origin: &Path,
        label: &str,
        property: &str,
        authored: &AuthoredTask,
        state: &EffectiveState,
        position: TaskPosition,
        inline: bool,
    ) -> Result<PreflightGroup, CompositionError> {
        let name = match map.get("name") {
            Some(Value::String(s)) => s.clone(),
            _ => "<inline>".to_string(),
        };
        let invalid = |field: &str, fault: crate::composition::error::Fault<crate::composition::error::SequenceRule>, problem: String| {
            let property = if field.is_empty() { property.to_string() } else { property_child(property, field) };
            CompositionError::SequenceGroupInvalid {
                group: name.clone(),
                origin: origin.to_path_buf(),
                problem,
                fault,
                site: Box::new(SequenceSite::at(origin, &property).in_task(label)),
            }
        };

        // A group file or catalog entry reaches the group grammar only here;
        // an inline group was already checked with its task.
        super::grammar::group_object_grammar(map, origin, property)?;

        if let Some(value) = map.get("execution") {
            return Err(super::removed::removed_key_at(super::removed::RemovedOwner::Group, "execution", value, origin, property));
        }
        let fail_fast = match map.get("fail_fast") {
            None => true,
            Some(Value::Bool(value)) => *value,
            Some(_) => return Err(invalid("fail_fast", crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupFailFastType).actual_type(json_type_name(&map["fail_fast"])), "`fail_fast` must be a boolean".into())),
        };
        let execution = GroupExecution::Parallel;
        let mut event_root = Map::new();
        for key in super::grammar::CONTAINER_EVENT_KEYS {
            if let Some(value) = map.get(*key) { event_root.insert((*key).into(), value.clone()); }
        }
        let mut lifecycle = parse_lifecycle_config(&Value::Object(event_root), origin)
            .map_err(|error| call_failure_in_container(error, property))?;
        let loop_location = crate::composition::LoopLocation { source_path: origin.to_path_buf(), property: property_child(property, "loop") };
        let loop_config = super::grammar::container_loop(map, crate::composition::LoopOwner::Group, &loop_location)?
            .map(|block| {
                lifecycle.stacks.loop_gate = block.gate;
                Box::new(PreflightLoop { config: block.config, location: loop_location })
            });
        providers::collect_config_written_keys(&lifecycle, &crate::composition::lifecycle::LifecycleSignal::ALL, &mut self.written_keys);
        providers::collect_rows_written_keys(map, origin, &mut self.written_keys);
        self.runtime_agent = providers::initializer_agent(
            &lifecycle.stacks.initialize, self.runtime_agent.take(), origin,
        );
        providers::collect_written_keys(&lifecycle.stacks.initialize, &mut self.target_writes);
        let events = self.prepare_container_events(
            &mut lifecycle, Some(containers::ContainerOwner { values: map, authored }), origin, label, state,
            Placement { position, in_group: true },
        );
        self.recover_container_events(events)?;
        self.note_container_entry_writes(&lifecycle, &check::CONTAINER_ENTRY, origin);
        let source_owner;
        let referenced_owner = self.documents.get(origin).cloned();
        let owner = match &referenced_owner {
            Some(document) => &document.value,
            None => {
                source_owner = crate::composition::prepare::frontmatter_to_value(self.source.markdown.frontmatter());
                &source_owner
            }
        };
        let supplied = Value::Object(self.caller_setters.clone());
        let document = crate::composition::lifecycle::bindings::AuthoredDocument {
            frontmatter: owner, body: "", body_line_offset: 0,
        };
        // The owner's frontmatter is scanned once per walk; every group still
        // checks its own events.
        if self.checked_group_owners.insert(canonical(origin)) {
            crate::composition::lifecycle::bindings::reject_removed_sequence_reads(
                origin, document, Some(&supplied), Some(&lifecycle),
            )?;
        } else {
            crate::composition::lifecycle::bindings::reject_removed_lifecycle_reads(
                origin, owner, Some(&supplied), &lifecycle,
            )?;
        }

        let max_parallel = match map.get("max_parallel") {
            None | Some(Value::Null) => None,
            Some(value) => {
                let cap = value.as_u64().filter(|n| *n >= 1).ok_or_else(|| {
                    invalid("max_parallel", crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupMaxParallel).value(render_scalar(value)), format!(
                        "`max_parallel` must be an integer >= 1, got {}",
                        render_scalar(value)
                    ))
                })?;
                Some(cap as usize)
            }
        };

        let variables = match map.get("variables") {
            None => Map::new(),
            Some(Value::Object(map)) => map.clone(),
            Some(_) => return Err(invalid("variables", crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupVariablesType).actual_type(json_type_name(&map["variables"])), "`variables` must be an object".into())),
        };
        for key in ["legs", "succeeded", "failed", "cancelled"] {
            if variables.contains_key(key) { return Err(invalid(&format!("variables.{key}"), crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupVariableReserved).subject(key), format!("`variables.{key}` is reserved for group outcomes; choose another variable name"))); }
        }
        let defaults = GroupDefaults {
            operation: option_string(map, "operation"),
            flow: option_string(map, "flow"),
        };

        let raw_tasks = match map.get("tasks") {
            Some(Value::Array(items)) if !items.is_empty() => items.clone(),
            Some(Value::Array(_)) => {
                return Err(invalid("tasks", crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupTasksEmpty), "`tasks` must declare at least one task".to_string()));
            }
            None => {
                return Err(invalid("", crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupTasksEmpty), "`tasks` must declare at least one task".to_string()));
            }
            Some(other) => {
                return Err(invalid("tasks", crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupTasksType).actual_type(json_type_name(other)), format!(
                    "`tasks` must be a list, got {}",
                    json_type_name(other)
                )));
            }
        };
        self.note_container_children();

        let mut tasks = Vec::with_capacity(raw_tasks.len());
        let mut leg_names = std::collections::HashSet::new();
        for (index, raw) in raw_tasks.iter().enumerate() {
            let task_property = property_child(property, &format!("tasks[{index}]"));
            let seed = check::SiteSeed {
                slot: check::Slot::Leg(index), name: check::item_name(raw, index), file: origin,
                property: task_property.clone(), item: raw, executable: check::item_executable(raw),
                seq: None, row: None, data_source: None, authored_list: None,
            };
            // A check records a bad leg at the leg and reads its siblings.
            let leg = self.check_task(seed, |loader| {
                let task_map = raw.as_object().ok_or_else(|| {
                    invalid(&format!("tasks[{index}]"), crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupLegType).item(index + 1).actual_type(json_type_name(raw)), format!("task {} must be an object, got {}", index + 1, json_type_name(raw)))
                })?;
                let leg_name = task_map.get("name").and_then(Value::as_str)
                    .filter(|name| !name.trim().is_empty())
                    .ok_or_else(|| invalid(&format!("tasks[{index}].name"), crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupLegNameMissing).item(index + 1), format!("tasks[{index}].name must be a non-empty string; every leg needs a name")))?;
                if !leg_names.insert(leg_name.to_string()) { return Err(invalid(&format!("tasks[{index}].name"), crate::composition::error::Fault::of(crate::composition::error::SequenceRule::GroupLegNameDuplicate).item(index + 1).value(leg_name), format!("duplicate leg name `{leg_name}` at tasks[{index}]; use unique names"))); }
                // The strict plan judged an inline group's legs with the
                // enclosing task. Recovery judges each leg at its boundary.
                if inline && loader.recovering_write_back {
                    super::grammar::validate_task_grammar_shallow(task_map, origin, &task_property)?;
                }
                let (field, value, options) = parse_task_object(task_map, origin, &task_property, loader.checking())?;
                let task_label = format!("{label} → task {} of group `{name}`", index + 1);
                let mut leg = loader.load_task(
                    field,
                    &value,
                    &options,
                    origin,
                    &task_label,
                    &task_property,
                    &authored.child("tasks").at(index),
                    state,
                    Some(&defaults),
                    // Legs are not ordered: every leg of a first group is first.
                    Placement {
                        position,
                        in_group: true,
                    },
                )?;
                leg.name = Some(leg_name.to_string());
                Ok(Some(leg))
            })?;
            tasks.extend(leg);
        }

        Ok(PreflightGroup {
            name,
            execution,
            fail_fast,
            lifecycle: Box::new(lifecycle),
            max_parallel,
            variables,
            tasks,
            origin_path: origin.to_path_buf(),
            loop_config,
            sources: Vec::new(),
        })
    }

    /// An implicit body step names an executable document either way, but
    /// can only claim write-back once its document is explicitly registered.
    fn collect_write_back_collisions(&mut self, group: &PreflightGroup, label: &str) {
        use crate::composition::CompositionMode;

        if group.execution != GroupExecution::Parallel {
            return;
        }
        let mut claimed = HashMap::<&Path, &str>::new();
        if self.source.markdown.frontmatter().as_map().get("prompt").is_some_and(Value::is_string) {
            claimed.insert(&self.source_path, "the sequence source");
        }
        let mut collided = HashSet::new();
        let slot = self.check.as_ref().and_then(|check| check.open.last().copied());
        for leg in &group.tasks {
            let owner = leg.name.as_deref().unwrap_or(&leg.label);
            let mut remaining = vec![leg];
            let mut targets = std::collections::BTreeSet::new();
            while let Some(task) = remaining.pop() {
                match &task.action {
                    PreflightAction::Prompt { path, .. } => {
                        if self.graph.prompt_mode(path) == CompositionMode::InlineFrontmatterPrompt {
                            targets.insert(path.as_path());
                        }
                    }
                    PreflightAction::Group(nested) => remaining.extend(&nested.tasks),
                    PreflightAction::Sequence(nested) => {
                        remaining.extend(nested.steps.iter().filter_map(|step| step.task.as_ref()));
                        // The recovering walk also leaves a failed explicit task
                        // without a graph node. Its plan still names that executable.
                        if nested.plan.steps.iter().any(|step| step.executable.is_none())
                            && self.graph.prompt_document(&nested.origin_path)
                                .is_none_or(|document| document.mode() == CompositionMode::InlineFrontmatterPrompt)
                        {
                            targets.insert(nested.origin_path.as_path());
                        }
                    }
                    PreflightAction::Shell { .. } | PreflightAction::SideEffect { .. } | PreflightAction::Deferred(_) => {}
                }
            }
            for path in targets {
                if let Some(first) = claimed.get(path) {
                    if collided.insert(path) {
                        self.pending_write_back.push(WriteBackCollision {
                            slot,
                            group: group.name.clone(), target: path.to_path_buf(),
                            first: first.to_string(), second: owner.to_string(),
                            site: SequenceSite::file(&group.origin_path).in_task(label),
                        });
                    }
                } else {
                    claimed.insert(path, owner);
                }
            }
        }
    }

    fn finish_write_back_checks(&mut self) -> Result<(), CompositionError> {
        for candidate in std::mem::take(&mut self.pending_write_back) {
            if self.inline_registrations.contains(&candidate.target) {
                self.record_preflight_failure(candidate.slot, CompositionError::SequenceWriteBackCollision {
                    group: candidate.group, target: candidate.target, first: candidate.first, second: candidate.second,
                    site: Box::new(candidate.site),
                })?;
            }
        }
        Ok(())
    }

    fn dispatch_property(authored: &AuthoredTask, property: &str, field: ExecutableField) -> String {
        if authored.pointer().is_empty() && !property.is_empty() {
            return property_child(property, field.key());
        }
        source_resolution::pointer_property(authored.child(field.key()).pointer())
    }

    /// Classify the resolved call before entering a loader that knows only
    /// its own grammar. A generic prompt can call a whole Markdown sequence.
    fn called_markdown(
        &mut self, path: &Path, field: ExecutableField, origin: &Path, property: &str,
    ) -> Result<Option<ResolvedCompositionSource>, CompositionError> {
        if crate::composition::classify_document(path, None).is_none()
            || super::data::SourceFormat::for_path(path).is_line_delimited()
        {
            return Ok(None);
        }
        let document = self.graph.nested_sources.captured_document(path)?;
        source_resolution::reject_list_dispatch(&document.value, path, document.text(), origin, property)?;
        if field == ExecutableField::Prompt && let Some(source) = document.markdown_source(path)
            && matches!(crate::composition::classify_document(path, Some(source.markdown.frontmatter())),
                Some(crate::composition::DocumentClass::ComposeSequence | crate::composition::DocumentClass::InlineSequence))
        {
            return Ok(Some(source));
        }
        Ok(None)
    }

    /// Load a single-prompt leaf. The caller has already classified sequences.
    fn load_prompt(&mut self, reference: &str, path: PathBuf, field: ExecutableField) -> Result<PathBuf, CompositionError> {
        let mismatch = |class| CompositionError::SequenceOperationMismatch {
            executable: field, reference: reference.to_string(), target: path.clone(), class,
            site: Box::new(SequenceSite::unlocated()),
        };
        let class = crate::composition::classify_document(&path, None);
        if matches!(class, None | Some(crate::composition::DocumentClass::DataSequence)) {
            return Err(mismatch(class));
        }
        self.check_cycle(&path)?;
        if self.graph.prompt_document(&path).is_none()
            && let Some(document) = self.memoized_prompt(&path)
        {
            // Another pass of this check read it: its bytes are the
            // captured source, and its parse the graph's document.
            if let Some(text) = document.markdown.loaded_text() {
                self.graph.authored_sources.entry(path.clone()).or_insert_with(|| Some(text.as_bytes().to_vec()));
            }
            self.graph.push_prompt_document(document);
        }
        if let Some(document) = self.graph.prompt_document(&path) {
            Self::judge_prompt_class(field, document, reference, &path)?;
            self.capture_source(&path);
            return Ok(path);
        }
        // One read is both the captured source and the parsed document, so
        // the graph never pairs one revision's bytes with another's parse.
        let markdown = if super::data::is_markdown(&path) {
            let loaded = self.graph.nested_sources.captured_document(&path)?;
            self.graph.authored_sources.entry(path.clone()).or_insert_with(|| Some(loaded.text.clone()));
            loaded.markdown.clone().expect("a Markdown source retains its document")
        } else {
            Markdown::try_from(path.as_path()).map_err(|source| CompositionError::MarkdownLoad {
                path: path.clone(),
                source: super::super::error::MarkdownLoadCause::Parse(Box::new(source)),
            })?
        };
        self.capture_log.push(path.clone());
        let frontmatter = markdown.frontmatter();
        let inline_compose = field == ExecutableField::InlineCompose || frontmatter.as_map().get("prompt").is_some_and(Value::is_string);
        let has_schema = frontmatter.as_map().contains_key("$schema");

        let document = PromptDocument { path: path.clone(), markdown, inline_compose, has_schema };
        Self::judge_prompt_class(field, &document, reference, &path)?;
        if let Some(memo) = &self.prompt_memo {
            memo.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(path.clone(), document.clone());
        }
        self.graph.push_prompt_document(document);
        Ok(path)
    }

    /// Register `path`, a Markdown document holding an inline list with a
    /// body step (a `kind: task`, group, or catalog file), as the prompt
    /// document that body step composes. `false` for the invocation's own
    /// source, whose body steps the root's approval covers, and for a data
    /// file, which has no body.
    fn register_body_document(&mut self, path: &Path) -> Result<bool, CompositionError> {
        if path == self.source_path || !super::data::is_markdown(path) {
            return Ok(false);
        }
        if self.graph.prompt_document(path).is_some() {
            return Ok(true);
        }
        let document = match self.memoized_prompt(path) {
            Some(document) => document,
            None => {
                let loaded = self.graph.nested_sources.captured_document(path)?;
                self.graph.authored_sources.entry(path.to_path_buf()).or_insert_with(|| Some(loaded.text.clone()));
                let markdown = loaded.markdown.clone().expect("a Markdown source retains its document");
                let frontmatter = markdown.frontmatter().as_map();
                let inline_compose = frontmatter.get("prompt").is_some_and(Value::is_string);
                let has_schema = frontmatter.contains_key("$schema");
                PromptDocument { path: path.to_path_buf(), markdown, inline_compose, has_schema }
            }
        };
        if let Some(memo) = &self.prompt_memo {
            memo.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(path.to_path_buf(), document.clone());
        }
        self.capture_log.push(path.to_path_buf());
        self.graph.push_prompt_document(document);
        Ok(true)
    }

    /// Refuse a loaded document whose class an explicit `compose:` or
    /// `inline-compose:` does not run; `prompt:` takes any prompt document.
    fn judge_prompt_class(field: ExecutableField, document: &PromptDocument, reference: &str, path: &Path) -> Result<(), CompositionError> {
        use crate::composition::DocumentClass;

        let expected = match field {
            ExecutableField::Compose => DocumentClass::Compose,
            ExecutableField::InlineCompose => DocumentClass::InlineCompose,
            _ => return Ok(()),
        };
        let class = crate::composition::classify_document(path, Some(document.markdown.frontmatter()));
        if class == Some(expected) {
            return Ok(());
        }
        Err(CompositionError::SequenceOperationMismatch {
            executable: field, reference: reference.to_string(), target: path.to_path_buf(), class,
            site: Box::new(SequenceSite::unlocated()),
        })
    }

    /// The prompt document at `path` another pass of this check read.
    fn memoized_prompt(&self, path: &Path) -> Option<PromptDocument> {
        let memo = self.prompt_memo.as_ref()?;
        memo.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(path).cloned()
    }

    /// Prepare a task's `shell:` value: one site per command, with the bytes
    /// a resolved-byte (or approval-time-only) command runs and an approval
    /// record for each one that interpolates.
    fn resolve_shell_commands(
        &mut self,
        value: &Value,
        scope: &SiteScope<'_>,
    ) -> Result<PreparedCommands, CompositionError> {
        let label = scope.label;
        let origin = scope.origin;
        let raw: Vec<String> = match value {
            Value::String(s) => vec![s.clone()],
            Value::Array(items) => items
                .iter()
                .map(|item| match item {
                    Value::String(s) => Ok(s.clone()),
                    other => Err(CompositionError::SequenceReferenceInvalid {
                        context: format!("shell task in {label}"),
                        path: origin.to_path_buf(),
                        problem: format!(
                            "every `shell` entry must be a string, got {}",
                            json_type_name(other)
                        ),
                        fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ShellEntryType).actual_type(json_type_name(other)),
                        site: Box::new(scope.error_site()),
                    }),
                })
                .collect::<Result<_, _>>()?,
            other => {
                return Err(CompositionError::SequenceReferenceInvalid {
                    context: format!("shell task in {label}"),
                    path: origin.to_path_buf(),
                    problem: format!(
                        "`shell` must be a string or a list of strings, got {}",
                        json_type_name(other)
                    ),
                    fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::ShellType).actual_type(json_type_name(other)),
                    site: Box::new(scope.error_site()),
                });
            }
        };

        let mut commands = Vec::with_capacity(raw.len());
        let mut approvals = Vec::new();
        let mut sites = Vec::with_capacity(raw.len());
        for (index, command) in raw.into_iter().enumerate() {
            let indexed_scope;
            let scope = if self.checking() && value.is_array() {
                indexed_scope = SiteScope { property: format!("{}[{index}]", scope.property), ..*scope };
                &indexed_scope
            } else {
                scope
            };
            let prepared = self.prepare_site(
                &command,
                ShellSiteKind::Command,
                TaskStage::Primary,
                &format!("{}[{index}]", TaskStage::Primary.key()),
                scope,
            )?;
            // A command with a late value has no bytes; its authored text
            // stands in, and its site's template mode is what runs.
            commands.push(prepared.bytes.clone().unwrap_or(command));
            approvals.extend(prepared.approval);
            sites.push(prepared.site);
        }
        Ok((commands, approvals, sites))
    }

    /// Prepare every shell site of a task's `setup:`/`teardown:` stacks: each
    /// `shell` action's `command` and `on_error`, and each `set` value written
    /// as a whole-value `$( … )`. A site with resolved bytes is recorded on the
    /// task so execution runs exactly those bytes.
    ///
    /// Traversal is condition-blind: a `when:`-guarded action contributes its
    /// command regardless of the guard, because the guard may read differently
    /// at the task's turn.
    fn collect_lifecycle_shell(
        &mut self,
        task: &mut PreflightTask,
        scope: &SiteScope<'_>,
    ) -> Result<(), CompositionError> {
        for (stage, stack) in [
            (TaskStage::Setup, task.setup.clone()),
            (TaskStage::Teardown, task.teardown.clone()),
        ] {
            let Some(stack) = stack else { continue };
            let stage_label = format!("{} `{}`", scope.label, stage.key());
            let stage_scope = SiteScope {
                label: &stage_label,
                property: property_child(&scope.property, stage.key()),
                // A task's guard narrows only what the sequence evaluates for
                // it; its stacks are typed unguarded.
                guard: None,
                ..*scope
            };
            for (index, (kind, raw)) in shape::collect_stack_shell_sites(&stack).into_iter().enumerate() {
                let id = format!("{}[{index}]", stage.key());
                let prepared = self.prepare_site(&raw, kind.clone(), stage, &id, &stage_scope)?;
                task.preflight_approvals.extend(prepared.approval);
                match (&kind, prepared.bytes, prepared.set_value) {
                    (ShellSiteKind::SetValue { key }, _, Some(value)) => {
                        task.approved_set_values.push(ApprovedSetValue {
                            site: CommandSiteId::new(stage, raw.clone()),
                            key: key.clone(),
                            value,
                        });
                    }
                    (ShellSiteKind::Command, Some(bytes), _) => {
                        task.approved_stack_commands
                            .push(ApprovedCommand::new(CommandSiteId::new(stage, raw.clone()), bytes));
                    }
                    _ => {}
                }
                task.shell_sites.push(prepared.site);
            }
        }
        Ok(())
    }

    /// Prepare one shell site: decide how it is approved, check every value
    /// it reads at approval, and record it for approval.
    ///
    /// A command with no placeholder is approved and runs as its literal
    /// bytes. A command with a placeholder is approved as resolved bytes only
    /// in the first task and only when every value it reads exists now;
    /// otherwise — a later task, or a late value (`outputs`, `loop`, `group`,
    /// or a step value derived from one) — it is approved only by its typed
    /// shape. Either way every approval-time value is resolved here, and a
    /// missing one (`null`) fails preflight before any step runs, unless the
    /// task's `when:` guard ([`SiteScope::guard`]) proves that placeholder
    /// present: then the command is approved only by its shape and reads the
    /// value once the guard selects the task. A late value the guard proves
    /// present is read then too, not at the step barrier.
    ///
    /// A first-task command's resolved bytes are what it runs: a target-identity
    /// root (`ctx.agent`, `ctx.model`, `env.AGENT`, `env.MODEL`) is rejected
    /// rather than expanded, because this graph phase runs before per-task
    /// target selection. Per-task and JIT audits — where the selected target's
    /// environment is available — continue to permit those roots.
    fn prepare_site(
        &mut self,
        raw: &str,
        kind: ShellSiteKind,
        stage: TaskStage,
        id: &str,
        scope: &SiteScope<'_>,
    ) -> Result<PreparedSite, CompositionError> {
        let label = scope.label;
        let origin = scope.origin;
        let site = |authored: &str, template, mode| PreparedShellSite {
            id: id.to_string(),
            stage,
            kind: kind.clone(),
            authored: authored.to_string(),
            template,
            mode,
            position: scope.placement.position,
            source_file: origin.to_path_buf(),
            property: scope.property.clone(),
            label: label.to_string(),
        };

        // The command a set value runs is the one inside `$( … )`; `span`
        // places it in `raw`, and a conditional is never a template.
        let (authored, span, conditional) = match &kind {
            ShellSiteKind::Command => (raw.to_string(), 0..raw.len(), false),
            ShellSiteKind::SetValue { key } => {
                let ctx = biscuit_terminal::errors::SourceContext::new(
                    origin.to_path_buf(),
                    origin.to_path_buf(),
                    raw.to_string(),
                );
                let command = darkmatter::markdown::compose::authored_shell_command(raw, key, &ctx).ok_or_else(
                    || CompositionError::SequenceShellResolution {
                        command: raw.to_string(),
                        task: label.to_string(),
                        approval_closed: false, message: "a `set` value starting with `$(` must be a whole-value `$( … )` \
                                  command"
                            .to_string(),
                        source: None,
                        site: Box::new(scope.error_site()),
                    },
                )?;
                (command.command.to_string(), command.span, command.conditional)
            }
        };

        if !raw.contains("{{") {
            let (bytes, set_value) = self.record_resolved_bytes(raw, raw, &kind, scope)?;
            return Ok(PreparedSite {
                site: site(&authored, None, SiteMode::ResolvedBytes { bytes: bytes.clone() }),
                bytes: Some(bytes),
                approval: None,
                set_value,
            });
        }

        // Every occurrence is parsed here, once; each static analysis below
        // reads this collection and the whole of it is dropped on return.
        let prepared = PreparedInterpolation::new(raw);
        let raw_view = prepared.view(0..raw.len());
        let authored_view = prepared.view(span);

        self.refuse_unapprovable_reads(raw, &prepared, scope)?;

        // Type each placeholder against the owning sequence document's schema
        // and mark the ones that read a late value.
        // A `shell:` command is typed on the true side of its task's guard:
        // the guard selected the task before the command runs.
        let roots = sequence_deferred_roots();
        let schema = self.owner_schema();
        let declared = DeclaredTypes::for_schema(schema.as_deref())
            .with_host_globals(&SEQUENCE_HOST_GLOBALS)
            .with_global_catalog(claudine_globals());
        let types = site_types(&declared, scope.guard);
        let parsed = if conditional {
            Err(TemplateGrammarError::Conditional)
        } else {
            parse_authored_prepared(authored_view.clone())
        };
        let parsed = parsed.map(|mut template| {
            template.project_types_prepared(authored_view.clone(), &types);
            mark_late_holes(&mut template, &authored_view, &roots, &self.step_derived);
            // A late value the guard proves present is read by the command
            // once the guard selects the task, never by the step barrier.
            for placeholder in template.placeholders_mut() {
                if let HoleTiming::Deferred { roots } = &placeholder.timing
                    && let Some(guard) = authored_view
                        .placeholder_at(&placeholder.span)
                        .and_then(|occurrence| occurrence.expr())
                        .and_then(|expr| placeholder_guard_expr(expr, &types))
                {
                    placeholder.timing = HoleTiming::Guarded { guard, roots: roots.clone() };
                }
            }
            template
        });
        let holes: Vec<(String, bool)> = match &parsed {
            Ok(template) => template
                .placeholders()
                .map(|hole| (hole.expression.clone(), hole.timing.is_late()))
                .collect(),
            Err(_) => raw_view
                .placeholders()
                .map(|occurrence| {
                    let late = occurrence
                        .expr()
                        .is_some_and(|expr| roots.late_roots_of_expr(expr, &self.step_derived).is_some());
                    (occurrence.text().to_string(), late)
                })
                .collect(),
        };
        let any_late = holes.iter().any(|(_, late)| *late);
        let template_required = any_late || scope.placement.position == TaskPosition::Later;
        let template_result = parsed.clone();
        let mut parsed = match parsed {
            Ok(template) => Some(template),
            Err(reason) if template_required => return Err(self.grammar_failure(raw, &authored, scope, reason)),
            Err(_) => None,
        };

        // Every approval-time value, and the command's bytes when no value is
        // late, resolve in one pass so the placeholders keep their types: a
        // `null` refuses the command, while an empty string, zero, and
        // `false` are present.
        let approval_time: Vec<&str> = holes
            .iter()
            .filter(|(_, late)| !late)
            .map(|(expression, _)| expression.as_str())
            .collect();
        let resolved = self.resolve_approval_time(raw, !any_late, &approval_time, scope)?;
        // A missing value fails preflight unless the task's guard proves that
        // very placeholder present; then the command reads it when it runs.
        let mut guarded = Vec::new();
        for expression in &resolved.missing {
            // The first raw occurrence with this text; equal text has equal
            // syntax, so its retained expression stands for them all.
            let guard = raw_view
                .placeholders()
                .find(|occurrence| occurrence.text() == *expression)
                .and_then(|occurrence| occurrence.expr())
                .and_then(|expr| placeholder_guard_expr(expr, &types));
            let Some(guard) = guard else {
                return Err(self.site_failure(
                    raw,
                    scope,
                    ShellExpansionError::MissingValue {
                        ctx: Box::new(self.authored_context(origin, &authored)),
                        command: authored.clone(),
                        expression: expression.to_string(),
                        origin: site_origin(&scope.property),
                    },
                    format!(
                        "it reads `{expression}`, which is missing; a shell command never runs with a \
                         missing value"
                    ),
                ));
            };
            guarded.push((expression.to_string(), guard));
        }
        let template_required = template_required || !guarded.is_empty();
        match (&mut parsed, &template_result) {
            (Some(template), _) => retime_guarded(template, &guarded),
            (None, Err(reason)) if template_required => {
                return Err(self.grammar_failure(raw, &authored, scope, reason.clone()));
            }
            (None, _) => {}
        }

        if !template_required {
            let bytes = resolved.bytes.expect("a site with no late value resolves its bytes");
            let command_start = self.graph.shell_commands.len();
            let (bytes, set_value) = self.record_resolved_bytes(raw, &bytes, &kind, scope)?;
            self.graph.push_template_candidate(ShellCandidate {
                authored_command: authored.clone(),
                site: CommandSite {
                    source_file: origin.to_path_buf(),
                    origin: site_origin(&scope.property),
                    owner: Some(canonical(origin).to_string_lossy().into_owned()),
                },
                template: template_result,
                resolved: Some(self.graph.shell_commands[command_start..].iter()
                    .map(|command| command.command.clone()).collect()),
                requirement: ModeRequirement::AnyMode,
            });
            return Ok(PreparedSite {
                site: site(&authored, parsed, SiteMode::ResolvedBytes { bytes: bytes.clone() }),
                bytes: Some(bytes),
                approval: resolved.approval.map(|record| record.into_approval(stage)),
                set_value,
            });
        }

        let template = parsed.expect("a template-required site parsed or failed above");
        self.graph.push_template_candidate(ShellCandidate {
            authored_command: authored.clone(),
            site: CommandSite {
                source_file: origin.to_path_buf(),
                origin: site_origin(&scope.property),
                owner: Some(canonical(origin).to_string_lossy().into_owned()),
            },
            template: Ok(template.clone()),
            resolved: None,
            requirement: ModeRequirement::TemplateRequired,
        });
        Ok(PreparedSite {
            site: site(&authored, Some(template), SiteMode::Template),
            bytes: None,
            approval: None,
            set_value: None,
        })
    }

    /// Refuse a shell command that reads a value no approval can cover: `err`,
    /// `timing`, or `current` (even beside a late root), `group` outside a
    /// group, a target-identity root, or an unknown function.
    fn refuse_unapprovable_reads(
        &self,
        raw: &str,
        prepared: &PreparedInterpolation,
        scope: &SiteScope<'_>,
    ) -> Result<(), CompositionError> {
        let label = scope.label;
        // The sequence approval scope declares every value that does not exist
        // yet unavailable, and `current` is refused with them, in any branch.
        // The late roots are approved as templates instead; every other refusal
        // stands. A parse failure is left to the resolution below, which
        // reports it typed.
        let scope_id = LifecycleScope::SequenceShellApproval;
        if let Ok(diagnostics) = approval_diagnostics_prepared(prepared, scope_id) {
            for diagnostic in diagnostics {
                let root = unavailable_root(&diagnostic.error).map(str::to_string);
                let late = match root.as_deref() {
                    Some("group") => scope.placement.in_group,
                    Some(root) => SEQUENCE_LATE_ROOTS.contains(&root),
                    None => false,
                };
                if late {
                    continue;
                }
                return Err(match root {
                    Some(root) => CompositionError::SequenceShellLateBinding {
                        command: raw.to_string(),
                        root,
                        task: label.to_string(),
                        source: Some(Box::new(diagnostic.error)),
                        site: Box::new(scope.error_site()),
                    },
                    None => CompositionError::SequenceShellResolution {
                        command: raw.to_string(),
                        task: label.to_string(),
                        approval_closed: false, message: diagnostic.error.to_string(),
                        source: Some(Box::new(super::super::preflight::approval_failure(
                            raw,
                            diagnostic.error,
                        ))),
                        site: Box::new(scope.error_site()),
                    },
                });
            }
        }
        if let Some(root) = shape::first_target_identity_root_prepared(prepared) {
            return Err(CompositionError::SequenceShellTargetIdentity {
                command: raw.to_string(),
                root,
                task: label.to_string(),
                site: Box::new(scope.error_site()),
            });
        }
        Ok(())
    }

    /// Resolve the approval-time placeholders of `raw` — and, when
    /// `with_bytes`, `raw` itself — against the step's early-binding values.
    fn resolve_approval_time<'h>(
        &mut self,
        raw: &str,
        with_bytes: bool,
        holes: &[&'h str],
        scope: &SiteScope<'_>,
    ) -> Result<ApprovalTimeValues<'h>, CompositionError> {
        // Runtime values come from the graph's launch context — the caller's
        // launch repository and package area — extended in place with any
        // group this command needs. Each origin document's own
        // `SourceContext` still supplies file resolution; it never supplies
        // launch-facing `ctx.*`.
        let source_context = self.source_context_for(scope.origin);
        let file_resolution_context = source_context
            .as_ref()
            .map(SourceContext::file_resolution_context)
            .unwrap_or(&self.file_resolution_context)
            .clone();
        if let Some(invocation) = self.invocation {
            let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(raw);
            invocation.extend_launch_context(&mut self.context, &requirements);
        }
        let runtime_context = self.context.clone();
        let value = Value::Array(
            with_bytes
                .then(|| Value::String(raw.to_string()))
                .into_iter()
                .chain(holes.iter().map(|hole| Value::String(format!("{{{{ {hole} }}}}"))))
                .collect(),
        );
        let composed = reapproval::compose_approval_value(
            &value,
            scope.origin,
            scope.state,
            &runtime_context,
            &file_resolution_context,
        )?
        .map_err(|error| reapproval::shell_resolution_failure(raw, scope.label, error))?;
        let Value::Array(mut composed) = composed else {
            unreachable!("an array subtree composes to an array");
        };
        let reads = composed.split_off(usize::from(with_bytes));
        let mut missing: Vec<&'h str> = Vec::new();
        for (hole, read) in holes.iter().zip(&reads) {
            if read.is_null() && !missing.contains(hole) {
                missing.push(hole);
            }
        }
        let bytes = composed.pop().map(|resolved| match resolved {
            Value::String(text) => text,
            other => other.to_string(),
        });
        let approval = bytes.as_ref().map(|bytes| reapproval::ApprovalRecordOwned {
            authored: raw.to_string(),
            approved: bytes.clone(),
            origin: scope.origin.to_path_buf(),
            label: scope.label.to_string(),
            frontmatter: self.step_frontmatter.clone(),
            state_context: scope.state.context().clone(),
            runtime_context: runtime_context.clone(),
            file_resolution_context: file_resolution_context.clone(),
        });
        Ok(ApprovalTimeValues {
            bytes,
            missing,
            approval,
        })
    }

    /// Record a site approved as resolved bytes: the command, or for a `set`
    /// value every command it can run. Returns the command text the site runs
    /// and, for a `set` value, its fixed value.
    fn record_resolved_bytes(
        &mut self,
        raw: &str,
        resolved: &str,
        kind: &ShellSiteKind,
        scope: &SiteScope<'_>,
    ) -> Result<(String, Option<darkmatter::markdown::compose::ResolvedShellValue>), CompositionError> {
        let ShellSiteKind::SetValue { key } = kind else {
            self.graph.push_shell_command(DiscoveredCommand {
                command: resolved.to_string(),
                source_file: scope.origin.to_path_buf(),
                origin: scope.label.to_string(),
                property: self.checking().then(|| scope.property.clone()),
                exact_call: false,
            });
            return Ok((resolved.to_string(), None));
        };
        let source_context = self.source_context_for(scope.origin);
        let file_resolution_context = source_context
            .as_ref()
            .map(SourceContext::file_resolution_context)
            .unwrap_or(&self.file_resolution_context)
            .clone();
        let resolution = super::super::document_expression_resolution_context(
            scope.origin,
            Some(&self.context),
            &file_resolution_context,
            None,
        )?
        .with_file_values(self.step_frontmatter.bindings());
        // The authored value supplies the structure; the resolved one only its
        // bytes, so interpolation cannot change an executable or add a command.
        let value = darkmatter::markdown::compose::ResolvedShellValue::resolve(
            key,
            raw,
            resolved,
            || {
                crate::note_work!(ShellValueStateNodes, crate::work_counters::value_nodes(self.step_frontmatter.owned()));
                self.step_frontmatter.clone()
            },
            &self.context,
            resolution,
        )
        .map_err(|error| CompositionError::SequenceShellResolution {
            command: raw.to_string(),
            task: scope.label.to_string(),
            approval_closed: false, message: crate::composition::lifecycle::actions::shell_value_error_message(&error),
            source: Some(Box::new(darkmatter::markdown::MarkdownError::ShellExpansion(Box::new(error)))),
            site: Box::new(scope.error_site()),
        })?;
        for command in value.commands() {
            self.graph.push_shell_command(DiscoveredCommand {
                command,
                source_file: scope.origin.to_path_buf(),
                origin: format!("{} `set.{key}`", scope.label),
                property: self.checking().then(|| scope.property.clone()),
                exact_call: false,
            });
        }
        Ok((resolved.to_string(), Some(value)))
    }

    /// The failure of a site that must run as its template but whose
    /// command `authored` is not a valid one.
    fn grammar_failure(
        &self,
        raw: &str,
        authored: &str,
        scope: &SiteScope<'_>,
        reason: darkmatter::markdown::compose::shell_expansion::template::TemplateGrammarError,
    ) -> CompositionError {
        self.site_failure(
            raw,
            scope,
            ShellExpansionError::TemplateGrammar {
                ctx: Box::new(self.authored_context(scope.origin, authored)),
                command: authored.to_string(),
                reason,
                origin: site_origin(&scope.property),
            },
            "it must run as a template, but it is not a valid template".to_string(),
        )
    }

    /// A typed site failure carrying Darkmatter's shell error as its cause.
    fn site_failure(
        &self,
        raw: &str,
        scope: &SiteScope<'_>,
        error: ShellExpansionError,
        message: String,
    ) -> CompositionError {
        CompositionError::SequenceShellResolution {
            command: raw.to_string(),
            task: scope.label.to_string(),
            approval_closed: false, message,
            source: Some(Box::new(darkmatter::markdown::MarkdownError::ShellExpansion(Box::new(error)))),
            site: Box::new(scope.error_site()),
        }
    }

    fn authored_context(&self, origin: &Path, authored: &str) -> biscuit_terminal::errors::SourceContext {
        biscuit_terminal::errors::SourceContext::new(
            origin.to_path_buf(),
            origin.to_path_buf(),
            authored.to_string(),
        )
    }

    /// The effective schema that types the shell placeholders the walk is
    /// reading: the authored `$schema` of [`Self::shell_schema_owner`], with
    /// its recursive definitions. `None` types every placeholder `string`:
    /// outside a sequence document (a `kind: task`/`kind: group` file), and
    /// for a document that declares no schema or whose schema does not load.
    ///
    /// The launch walk, a dry run, and every reread type a site through
    /// here, whichever file the walk started from, so an unchanged command
    /// records one shape on every pass.
    ///
    /// Each use logs the document and the schema files its declaration read,
    /// so a group being loaded takes them as sources
    /// ([`PreflightGroup::sources`]) even when an earlier site prepared the
    /// declaration.
    fn owner_schema(&mut self) -> Option<Arc<darkmatter::markdown::schemas::EffectiveSchema>> {
        let owner = self.shell_schema_owner.clone()?;
        if !self.owner_schemas.contains_key(&owner) {
            let prepared = self.prepare_owner_schema(&owner);
            self.owner_schemas.insert(owner.clone(), prepared);
        }
        let prepared = &self.owner_schemas[&owner];
        self.capture_log.extend(prepared.sources.iter().cloned());
        prepared.schema.clone()
    }

    /// Read `owner`'s authored `$schema` and capture the bytes of every
    /// schema file it read, transitive imports included, as the graph's
    /// record of them ([`PreflightGraph::sources_unchanged`]).
    fn prepare_owner_schema(&mut self, owner: &Path) -> OwnerSchema {
        let resolution = self.source_context_for(owner).map_or_else(
            || self.file_resolution_context.for_source(owner), |context| context.file_resolution_context().clone(),
        );
        // A schema that does not load is reported by the document's own
        // admission; here it only means no declared types.
        let (loaded, read) = simplified_schema::resolve::buffers::recording(|| {
            let source = self.owner_schema_source(owner)?;
            crate::composition::schema::load_authored_schema_types(
                &source, None, &resolution, &darkmatter::markdown::compose::CallerInputRecords::default(),
            )
        });
        let schema = loaded.ok().flatten().map(Arc::new);
        let mut sources = vec![owner.to_path_buf()];
        for (path, text) in read {
            self.graph.authored_sources.entry(path.clone()).or_insert_with(|| Some(text.as_bytes().to_vec()));
            if !sources.contains(&path) { sources.push(path); }
        }
        for path in schema.iter().flat_map(|schema| schema.dependencies()) {
            if sources.contains(path) { continue }
            // A dry run shares one observation of each file. A live walk
            // that holds no bytes for a dependency records it as unread, so
            // a group typed by it is prepared again at its start.
            let observed = self.checking()
                .then(|| crate::composition::read_local_source(path).ok().map(|read| read.bytes.to_vec()))
                .flatten();
            self.graph.authored_sources.entry(path.clone()).or_insert(observed);
            sources.push(path.clone());
        }
        OwnerSchema { schema, sources }
    }

    /// `owner` as the document its `$schema` is read from: the walk's own
    /// source, the parse the walk captured when it entered `owner`, or, for
    /// an owner a reread restored without entering it, the current file.
    ///
    /// A data document has no Markdown source of its own, so the view names
    /// `owner` as its file: a relative `$schema` reference and a local named
    /// type then resolve beside the declaring document.
    fn owner_schema_source(&self, owner: &Path) -> Result<std::borrow::Cow<'a, ResolvedCompositionSource>, CompositionError> {
        use darkmatter::markdown::compose::ComposeSource;
        use std::borrow::Cow;
        let filed = |mut source: ResolvedCompositionSource| {
            if !matches!(source.markdown.source(), Some(ComposeSource::File(_))) {
                source.markdown = source.markdown.with_source(ComposeSource::File(owner.to_path_buf()));
            }
            Cow::Owned(source)
        };
        if owner == self.source_path {
            return Ok(match self.source.markdown.source() {
                Some(ComposeSource::File(_)) => Cow::Borrowed(self.source),
                _ => filed(self.source.clone()),
            });
        }
        if let Some(document) = self.walked_document(owner) {
            if let Some(source) = document.markdown_source(owner) {
                return Ok(filed(source));
            }
            if let Some(root) = document.value.as_object() {
                return source_resolution::whole_document_source(owner, root, &document.orders).map(filed);
            }
        }
        self.graph.nested_sources.load(owner).map(|nested| filed(nested.source.clone()))
    }

    /// Record a prompt task's reference to its document, with the position
    /// and `with` inputs its discovery needs.
    ///
    /// A `with` entry whose value reads a late root (directly or through a step
    /// value derived from one) is late inside the document too. Every other
    /// entry is evaluated now, against the step's early-binding values, so
    /// the document's commands see it as they will at the task's turn.
    ///
    /// `guard` is the task's `when:`, read with the step's bindings before any
    /// `with` value binds. A whole `{{ … }}` value it proves present but that
    /// is `null` now is late too, so the document reads it when the guard has
    /// selected the task, and its own barrier checks it then. The guard never
    /// narrows the document itself.
    ///
    /// An entry whose evaluation fails is late for shell discovery, because
    /// `with` otherwise binds only at the task's turn, but [`PreparedWith`]
    /// keeps its cause so provider prediction can fail a selection input that
    /// reads it instead of mistaking it for a late value.
    ///
    /// In a check, an entry whose evaluation left something as written is
    /// late too: under the invocation's session for approval (a root
    /// `initialize` write), and again under the task's turn writes for
    /// [`CheckedTask::with_late`](check::CheckedTask::with_late) only. Each
    /// evaluation is judged by its own
    /// [`recording_scope`](darkmatter::markdown::compose::passive::PassiveSession::recording_scope),
    /// so a value repeating an expression another binding already deferred
    /// is late as well.
    fn record_prompt_reference(
        &mut self,
        path: &Path,
        with: &Map<String, Value>,
        origin: &Path,
        state: &EffectiveState,
        placement: Placement,
        guard: Option<&TaskGuard>,
    ) -> PreparedWith {
        let schema = guard.and_then(|_| self.owner_schema());
        let declared = DeclaredTypes::for_schema(schema.as_deref())
            .with_host_globals(&SEQUENCE_HOST_GLOBALS)
            .with_global_catalog(claudine_globals());
        let types = site_types(&declared, guard);
        let mut deferred: Vec<String> =
            derived_deferred_keys(with.iter(), &sequence_deferred_roots(), &self.step_derived)
                .into_iter()
                .filter(|key| with.contains_key(key))
                .collect();
        let mut evaluated = Map::new();
        let mut evaluated_files = darkmatter::markdown::compose::FileValueBindings::default();
        let mut failed = HashMap::new();
        // A check reads each value again with the files earlier tasks write
        // declared (`CheckedTask::turn_writes`): one that meets such a file
        // is known only at the task's turn, though approval reads it now.
        let turn = self.check.as_ref().and_then(|check| check.turn.clone());
        // A key the root's `initialize` writes that this step's document
        // decides itself reads as that document holds it.
        let lifted = self.lifted_root_writes();
        let lift = |session: darkmatter::markdown::compose::passive::PassiveSession| {
            if lifted.is_empty() { session } else { session.lifting_written(&lifted) }
        };
        let walk = crate::composition::passive_scope::current().map(lift);
        let turn = turn.map(lift);
        let mut turn_late = Vec::new();
        // The check's entries that fail wherever they are evaluated, once no
        // later write is known to change what they read.
        let mut defective = Vec::new();
        for (key, value) in with {
            if deferred.contains(key) {
                continue;
            }
            let source_context = self.source_context_for(origin);
            let file_resolution_context = source_context
                .as_ref()
                .map(SourceContext::file_resolution_context)
                .unwrap_or(&self.file_resolution_context)
                .clone();
            // A check's value that left something as written (a read of a
            // missing input, a skipped command, a file the root's
            // `initialize` writes) is known only at the task's turn. Each
            // evaluation reads its own record: the session's list holds a
            // deferral another value already made only once.
            let _lifted = walk.as_ref().filter(|_| !lifted.is_empty())
                .map(|walk| crate::composition::passive_scope::enter(walk.clone()));
            let recording = walk.as_ref().map(darkmatter::markdown::compose::passive::PassiveSession::recording_scope);
            let initial =
                reapproval::compose_approval_value_tracked(value, origin, state, &self.context, &file_resolution_context)
                    .map(|result| result.map(|evaluated| {
                        let (value, bound) = evaluated.into_parts();
                        evaluated_files.replace(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())], bound);
                        value
                    }));
            let initial_deferred = recording.is_some_and(|recording| recording.deferred());
            match initial {
                // A whole value the task's guard proves present, but missing
                // now, binds at the task's turn: the document treats it as late
                // rather than as a `null` it would refuse.
                Ok(Ok(Value::Null)) if guard_proves_whole_value(value, &types) => deferred.push(key.clone()),
                Ok(Ok(_)) if initial_deferred => deferred.push(key.clone()),
                Ok(Ok(resolved)) => {
                    if let Some(turn) = &turn
                        && providers::reads_expression(value)
                    {
                        let _turn = crate::composition::passive_scope::enter(turn.clone());
                        let recording = turn.recording_scope();
                        let _ = reapproval::compose_approval_value(value, origin, state, &self.context, &file_resolution_context);
                        if recording.deferred() {
                            turn_late.push(key.clone());
                        }
                    }
                    evaluated.insert(key.clone(), resolved);
                }
                Ok(Err(error)) => {
                    let mut is_defect = false;
                    if self.check.is_some() && guard.is_none() && !initial_deferred && check::fails_whatever_it_reads(&error) {
                        let deferred_at_turn = turn.as_ref().is_some_and(|turn| {
                            let _turn = crate::composition::passive_scope::enter(turn.clone());
                            let recording = turn.recording_scope();
                            let _ = reapproval::compose_approval_value(value, origin, state, &self.context, &file_resolution_context);
                            recording.deferred()
                        });
                        is_defect = !deferred_at_turn;
                    }
                    let cause = crate::composition::lifecycle_context::LifecycleCause::new(Box::new(error).into());
                    if is_defect { defective.push((key.clone(), cause.clone())); }
                    failed.insert(key.clone(), cause);
                    deferred.push(key.clone());
                }
                // The resolution context itself could not be built; the
                // document's own evaluation reports that.
                Err(_) => deferred.push(key.clone()),
            }
        }
        deferred.sort();
        let reference = PromptReference {
            in_group: placement.in_group,
            path: path.to_path_buf(),
            position: placement.position,
            with: evaluated.clone(),
            with_origin: origin.to_path_buf(),
            deferred_with: deferred.clone(),
            call: None,
        };
        self.note_prepared_with(with, &reference, &deferred, &turn_late);
        self.note_defective_with(with, defective);
        let bucket = self.prompt_reference_index
            .entry((reference.path.clone(), reference.position, reference.in_group))
            .or_default();
        crate::note_work!(PromptReferenceCompare, bucket.len());
        if !bucket.iter().any(|index| {
            let known = &self.graph.prompt_references[*index];
            known.with == reference.with && known.with_origin == reference.with_origin
                && known.deferred_with == reference.deferred_with && known.call.is_none()
        }) {
            bucket.push(self.graph.prompt_references.len());
            self.graph.prompt_references.push(reference);
        }
        // Only an entry that evaluated keeps its files.
        evaluated_files.retain(|path, _| matches!(path.first(), Some(darkmatter::markdown::compose::ValuePathSegment::Key(key)) if evaluated.contains_key(key)));
        PreparedWith { evaluated, evaluated_files, deferred, failed }
    }

    fn record_call_inputs(&mut self, path: &Path, placement: Placement, layers: &crate::composition::CallerInputLayers) -> Option<usize> {
        let bucket = self.prompt_reference_index.get(&(path.to_path_buf(), placement.position, placement.in_group))?;
        let &last = bucket.last()?;
        let call = PromptCallInputs::from(layers);
        self.graph.prompt_references[last].call = Some(call.clone());
        let duplicate = if last + 1 == self.graph.prompt_references.len() {
            bucket[..bucket.len() - 1].iter().copied().find(|index| {
                self.graph.prompt_references[*index] == self.graph.prompt_references[last]
            })
        } else {
            None
        };
        let index = if let Some(index) = duplicate {
            self.graph.prompt_references.pop();
            self.prompt_reference_index.get_mut(&(path.to_path_buf(), placement.position, placement.in_group))
                .expect("bucket exists").pop();
            index
        } else {
            last
        };
        self.note_prompt_call_inputs(call);
        Some(index)
    }

    /// Predict a prompt task's provider from its document, its `with`, and the
    /// caller's setters (see [`providers`]). Read-only: a document value is
    /// evaluated against early-binding state, and nothing else runs.
    ///
    /// The document's frontmatter and the step state are borrowed, not
    /// copied; [`providers::predict`] builds state only for a hint that reads
    /// an expression.
    fn predict_provider(
        &mut self,
        document: &Path,
        with: &Map<String, Value>,
        prepared: &PreparedWith,
        origin: &Path,
        task_property: &str,
        call: &crate::composition::CallerInputLayers,
    ) -> Result<providers::ProviderPrediction, CompositionError> {
        let file_resolution_context = self
            .source_context_for(document)
            .map(|context| context.file_resolution_context().clone())
            .unwrap_or_else(|| self.file_resolution_context.clone());
        let no_frontmatter = darkmatter::markdown::FrontmatterMap::new();
        let frontmatter = self
            .graph
            .prompt_document(document)
            .map_or(&no_frontmatter, |loaded| loaded.markdown.frontmatter().as_map());
        // The document's preparation refuses a malformed declaration; the
        // prediction refuses it too rather than read it as no fallback.
        super::grammar::validate_default_values(frontmatter.get("default-values"), document, "default-values")?;
        let context = &self.context;
        // `call` carries no `with:` here, so its overrides are the
        // invocation's setters alone.
        let setters = call.set_overrides.as_ref().and_then(Value::as_object).cloned().unwrap_or_default();
        let no_state = Map::new();
        let inherited = call.inherited.as_ref().map_or(&no_state, |inherited| inherited.values.as_ref());
        let layers = providers::HintLayers {
            document: frontmatter,
            document_path: document,
            with,
            with_evaluated: &prepared.evaluated,
            with_deferred: &prepared.deferred,
            with_failed: &prepared.failed,
            with_origin: origin,
            task_property,
            step_frontmatter: &self.step_frontmatter,
            step_authored: &self.step_authored,
            caller_setters: &setters,
            caller_tiers: Some(&call.value_tiers),
            inherited,
            inherited_sources: call.inherited.as_ref().map(|inherited| inherited.sources.as_ref()),
            sequence_path: &self.owner,
        };
        let mut evaluate = |value: &Value, values: &Map<String, Value>| {
            // A copy of the prompt document's state, which does not grow with
            // the sequence.
            crate::note_work!(EarlyBindingStateNodes, crate::work_counters::value_nodes(values.iter()));
            let state = reapproval::early_binding_state(&values.clone().into(), context.clone())?;
            // The value's own record decides whether it is known now, as for
            // a `with:` value ([`Self::record_prompt_reference`]).
            let recording = crate::composition::passive_scope::current().map(|session| session.recording_scope());
            let evaluated = reapproval::compose_approval_value(value, document, &state, context, &file_resolution_context)?;
            let deferred = recording.is_some_and(|recording| recording.deferred());
            Ok(evaluated
                .map(|value| (!deferred).then_some(value))
                .map_err(|error| crate::composition::lifecycle_context::LifecycleCause::new(Box::new(error).into())))
        };
        let mut prediction = providers::predict(&layers, &mut evaluate)?;
        for (key, hint) in [("agent", &mut prediction.agent), ("model", &mut prediction.model)] {
            if matches!(hint, providers::HintState::Absent | providers::HintState::Static { value: Value::Null, .. }) {
                let local = frontmatter.get("default-values").and_then(Value::as_object).and_then(|defaults| defaults.get(key))
                    .filter(|value| !value.is_null());
                let fallback = call.data_defaults.get(key).map(|record| (record.raw(), record.origin().source_path().unwrap_or(document)))
                    .or_else(|| local.map(|value| (value, document)));
                if let Some((value, source)) = fallback {
                    *hint = providers::HintState::Static {
                        value: value.clone(),
                        source: providers::HintSource {
                            layer: providers::HintLayer::Document, source_path: source.to_path_buf(),
                            property: format!("default-values.{key}"),
                        },
                    };
                }
            }
        }
        prediction.defer_runtime_written(&self.target_writes);
        Ok(prediction)
    }

    fn assign_task_identity(task: &mut PreflightTask, identity: TaskIdentity, written: &HashSet<String>) {
            task.identity = identity.clone();
            if let Some(prediction) = &mut task.provider {
                prediction.defer_runtime_written(written);
            }
            match &mut task.action {
                PreflightAction::Sequence(sequence) => {
                    for (index, step) in sequence.steps.iter_mut().enumerate() {
                        if let Some(child) = &mut step.task {
                            Self::assign_task_identity(child, identity.sequence_child(index), written);
                        }
                    }
                }
                PreflightAction::Group(group) => {
                    for (index, leg) in group.tasks.iter_mut().enumerate() {
                        Self::assign_task_identity(leg, identity.group_leg(index), written);
                    }
                }
                _ => {}
            }
        }

    /// Finish the walk: give every task its graph identity and move each
    /// prediction that reads a key the graph's lifecycle may write to the
    /// launch.
    fn finish(mut self) -> PreflightGraph {
        let mut written = self.runtime_written_keys();
        written.remove("agent");
        for (index, step) in self.graph.steps.iter_mut().enumerate() {
            if let Some(task) = &mut step.task {
                Self::assign_task_identity(task, TaskIdentity::root(index), &written);
            }
        }
        self.graph.caller_layers = self.caller_layers.take().map(Arc::new);
        self.graph
    }

    /// Every key the walked graph's lifecycle may write before a task
    /// launches: the destinations of the parsed `set` actions, mapping and
    /// call alike, in the root's and every prompt document's events, the
    /// container events and rows the walk met, and each task's stacks,
    /// `side_effect:` action, and nested sequence or group. A data property
    /// merely named `set` writes nothing. A prediction that reads one is
    /// decided at launch ([`ProviderPrediction::defer_runtime_written`]), in a
    /// real run's graph and a check's records alike.
    ///
    /// [`ProviderPrediction::defer_runtime_written`]: providers::ProviderPrediction::defer_runtime_written
    pub(super) fn runtime_written_keys(&self) -> HashSet<String> {
        self.runtime_written_keys_with(true)
    }

    /// [`Self::runtime_written_keys`] without the writes the root makes on
    /// entry ([`Self::root_entry_keys`]), unless something else writes the
    /// same key.
    pub(super) fn runtime_written_beyond_root_entry(&self) -> HashSet<String> {
        self.runtime_written_keys_with(false)
    }

    /// The keys the root's `initialize` and `start` stacks write. Both run
    /// before task one, and a document the root calls receives what they
    /// write as inherited state, beneath its own values.
    fn root_entry_keys(&self) -> HashSet<String> {
        let mut keys = HashSet::new();
        let root = crate::composition::prepare::frontmatter_to_value(self.source.markdown.frontmatter());
        if let Value::Object(root) = &root {
            providers::collect_events_written_keys(root, &self.source_path, &ROOT_ENTRY_SIGNALS, &mut keys);
        }
        keys
    }

    /// In a check, the keys of [`Self::root_entry_keys`] that a document
    /// called with `layers` decides at check time, so the root's write never
    /// reaches what it reads: a setter or `with:` value it receives, its own
    /// (`own`) non-null value that is not a mapping (a mapping is still
    /// filled by the written one), or an inherited value another document
    /// wrote. A list with no frontmatter (`own` is `None`) is its lexical
    /// caller's scope and keeps what that scope decided.
    fn root_writes_decided(&self, own: Option<&Map<String, Value>>, layers: Option<&crate::composition::CallerInputLayers>) -> Arc<HashSet<String>> {
        if !self.checking() {
            return Arc::default();
        }
        let decides = |value: &Value| !value.is_null() && !value.is_object();
        let folded = layers.map(|layers| layers.folded_values(own));
        let decided = self.root_entry_keys().into_iter().filter(|key| {
            let value = folded.as_ref().map_or_else(|| own.and_then(|own| own.get(key)), |folded| folded.get(key));
            if !value.is_some_and(decides) {
                return false;
            }
            if own.is_none() && self.root_writes_decided.contains(key) {
                return true;
            }
            if own.and_then(|own| own.get(key)).is_some_and(decides) {
                return true;
            }
            let Some(layers) = layers else { return false };
            layers.value_tiers.contains_key(key)
                || layers.inherited.as_ref().is_some_and(|inherited| {
                    inherited.values.get(key).is_some_and(decides)
                        && inherited.sources.source_of(key).and_then(|source| source.context().source_path())
                            .is_some_and(|writer| canonical(writer) != self.source_path)
                })
        }).collect();
        Arc::new(decided)
    }

    /// The keys a `with:` value evaluated in the current step reads as the
    /// step's document holds them, though the walk's session declares the
    /// root's `initialize` writes them ([`Self::root_writes_decided`]).
    fn lifted_root_writes(&self) -> Vec<String> {
        let mut lifted: Vec<String> = self.root_writes_decided.iter()
            .filter(|key| self.root_initialize_writes.contains(*key) && !self.written_keys.contains(*key))
            .cloned()
            .collect();
        lifted.sort();
        lifted
    }

    fn runtime_written_keys_with(&self, root_entry: bool) -> HashSet<String> {
        use crate::composition::lifecycle::LifecycleSignal;
        let mut written = self.written_keys.clone();
        let root_signals: Vec<LifecycleSignal> = LifecycleSignal::ALL.into_iter()
            .filter(|signal| root_entry || !ROOT_ENTRY_SIGNALS.contains(signal))
            .collect();
        if let Value::Object(root) = crate::composition::prepare::frontmatter_to_value(self.source.markdown.frontmatter()) {
            providers::collect_events_written_keys(&root, &self.source_path, &root_signals, &mut written);
            providers::collect_rows_written_keys(&root, &self.source_path, &mut written);
        }
        for document in &self.graph.prompt_documents {
            if let Value::Object(frontmatter) = crate::composition::prepare::frontmatter_to_value(document.markdown.frontmatter()) {
                providers::collect_events_written_keys(&frontmatter, &document.path, &LifecycleSignal::ALL, &mut written);
            }
        }
        fn visit(task: &PreflightTask, written: &mut HashSet<String>) {
            for (stack, signal) in [(&task.setup, LifecycleSignal::Start), (&task.teardown, LifecycleSignal::Finalize)] {
                if let Some(stack) = stack
                    && let Ok(nodes) = crate::composition::lifecycle::parse_task_action_stack(signal, stack, &task.origin_path, "setup")
                {
                    providers::collect_written_keys(&nodes, written);
                }
            }
            match &task.action {
                PreflightAction::SideEffect { action, .. } => providers::collect_side_effect_written_keys(action, &task.origin_path, written),
                PreflightAction::Sequence(sequence) => {
                    providers::collect_config_written_keys(&sequence.lifecycle, &LifecycleSignal::ALL, written);
                    for child in sequence.steps.iter().filter_map(|step| step.task.as_ref()) {
                        visit(child, written);
                    }
                }
                PreflightAction::Group(group) => {
                    providers::collect_config_written_keys(&group.lifecycle, &LifecycleSignal::ALL, written);
                    group.tasks.iter().for_each(|leg| visit(leg, written));
                }
                _ => {}
            }
        }
        for task in self.graph.steps.iter().filter_map(|step| step.task.as_ref()) {
            visit(task, &mut written);
        }
        written
    }

    /// Resolve a reference authored inside `origin` to an absolute path.
    ///
    /// A check notes the reference finding for a failure, which the task
    /// that authored `field` then reports.
    fn resolve_reference(
        &mut self,
        reference: &str,
        origin: &Path,
        field: ExecutableField,
    ) -> Result<PathBuf, CompositionError> {
        let source_context = self.source_context_for(origin);
        let file_resolution_context = source_context
            .as_ref()
            .map(SourceContext::file_resolution_context)
            .unwrap_or(&self.file_resolution_context);
        let resolved = source_resolution::resolve_sequence_reference(reference, field, origin, file_resolution_context)
            .map(|p| canonical(&p));
        if resolved.is_err() && self.checking() {
            self.note_unresolved_reference(reference, origin, field);
        }
        // A file the run's initializer appends to holds other text by the
        // time the run reads it: the task is not checked.
        if let Ok(path) = &resolved
            && self.checking()
            && let Some(reason) = source_resolution::changed_reference(path)
        {
            self.note_changed_reference(reason);
            return Err(source_resolution::changed_reference_failure(path));
        }
        resolved
    }

    fn restore_task_owner(&mut self, task: &PreflightTask) {
        self.owner.clone_from(&task.caller_owner);
        self.shell_schema_owner.clone_from(&task.shell_schema_owner);
        self.owner_isolation = Some(Arc::clone(&task.caller_isolation));
        self.caller_layers.clone_from(&task.caller_layers);
    }

    fn owner_isolation(&mut self) -> Arc<std::collections::BTreeSet<String>> {
        match &self.owner_isolation {
            Some(keys) => Arc::clone(keys),
            None => self.call_isolation(&self.owner.clone()),
        }
    }

    fn call_isolation(&mut self, path: &Path) -> Arc<std::collections::BTreeSet<String>> {
        if let Some(keys) = self.call_isolation.get(path) {
            return Arc::clone(keys);
        }
        let resolution = self.file_resolution_context.for_source(path);
        let keys = if path == self.source_path {
            crate::composition::schema::document_isolated_keys(&self.source.markdown, path, &resolution)
        } else if let Some(prompt) = self.graph.prompt_document(path) {
            crate::composition::schema::document_isolated_keys(&prompt.markdown, path, &resolution)
        } else {
            source_resolution::caller_isolated_keys(path, &resolution)
        };
        self.call_isolation.insert(path.to_path_buf(), Arc::clone(&keys));
        keys
    }

    fn note_target_writes(&mut self, task: &PreflightTask) {
        if let PreflightAction::SideEffect { action, .. } = &task.action
            && let Some(action) = providers::side_effect_action(action, &task.origin_path)
        {
            // Whether the action sets `agent`, and to a value other than `null`.
            let sets_agent = match &action.kind {
                darkmatter::lifecycle::actions::LifecycleActionKind::RuntimeSet(set) => {
                    set.get("agent").map(|value| !matches!(value, darkmatter::lifecycle::actions::WithValue::Null))
                }
                _ => None,
            };
            providers::collect_written_keys(&[darkmatter::lifecycle::actions::LifecycleNode::Action(action)], &mut self.target_writes);
            if let Some(names_agent) = sets_agent {
                if names_agent {
                    self.runtime_agent = Some(providers::HintSource {
                        layer: providers::HintLayer::Document, source_path: task.origin_path.clone(),
                        property: property_child(&task.diagnostic.action_property, "set.agent"),
                    });
                } else if task.when.is_none() {
                    self.runtime_agent = None;
                }
            }
        }
    }

    fn filter_agent_evidence(&mut self, isolated: &std::collections::BTreeSet<String>) {
        if isolated.contains("agent") {
            self.runtime_agent = None;
            self.target_writes.remove("agent");
        }
    }

    fn resolve_target_value(
        &mut self, value: &Value, state: &EffectiveState, origin: &Path,
    ) -> Result<Option<Value>, CompositionError> {
        Ok(self.resolve_target_value_tracked(value, state, origin)?.map(darkmatter::markdown::compose::EvaluatedValue::into_value))
    }

    /// [`Self::resolve_target_value`], keeping the files a whole-value span
    /// copies (a `with:` entry `'{{ spec }}'`) at their position in the
    /// result, as the run's own evaluation does.
    pub(super) fn resolve_target_value_tracked(
        &mut self, value: &Value, state: &EffectiveState, origin: &Path,
    ) -> Result<Option<darkmatter::markdown::compose::EvaluatedValue>, CompositionError> {
        use darkmatter::markdown::compose::EvaluatedValue;
        if let Some(text) = value.as_str()
            && let Ok(reference) = biscuit_file::FileReference::new(text)
        {
            let variables = reference.env_variables();
            if !variables.is_empty() && variables.iter().all(|name| self.file_resolution_context.env().contains_key(*name))
                && simplified_schema::expression::scan::scan_plain(text).expressions.len() == variables.len()
            {
                return Ok(Some(EvaluatedValue::plain(value.clone())));
            }
        }
        let probe = Map::from_iter([("\0target".to_string(), value.clone())]);
        let mut late = self.step_derived.clone();
        late.extend(self.target_writes.iter().cloned());
        if derived_deferred_keys(probe.iter(), &sequence_deferred_roots(), &late).contains("\0target")
            || value.as_str().is_some_and(|raw| raw.contains("$("))
        {
            return Ok(None);
        }
        let resolution = self.source_context_for(origin).map_or_else(
            || self.file_resolution_context.for_source(origin), |source| source.file_resolution_context().clone(),
        );
        let recording = crate::composition::passive_scope::current().map(|session| session.recording_scope());
        let result = reapproval::compose_approval_value_tracked(value, origin, state, &self.context, &resolution)?;
        if recording.is_some_and(|recording| recording.deferred()) {
            return Ok(None);
        }
        match result {
            Ok(value) if value.value().is_null() => Ok(None),
            Ok(value) => Ok(Some(value)),
            Err(error) if check::fails_whatever_it_reads(&error) => Err(CompositionError::SequenceTaskValueResolution {
                task: "sequence task".into(), field: "target".into(),
                message: "the target expression failed".into(),
                cause: crate::composition::lifecycle_context::LifecycleCause::new(Box::new(error).into()),
                site: Box::new(SequenceSite::file(origin)),
            }),
            Err(_) => Ok(None),
        }
    }

    fn call_defaults(
        &self, state: &EffectiveState, options: &Map<String, Value>, origin: &biscuit_file::FileResolutionContext,
    ) -> darkmatter::markdown::compose::CallerInputRecords {
        let mut defaults = self.caller_layers.as_ref().map(|layers| layers.data_defaults.clone()).unwrap_or_default();
        defaults.extend(super::caller_values::defaults_at(
            state.data().get("default-values"), &self.file_resolution_context.for_source(&self.owner),
        ));
        defaults.extend(super::caller_values::defaults_at(options.get("default-values"), origin));
        defaults
    }

    /// The frontmatter the current scope's own document wrote, as authored.
    fn owner_authored(&self) -> Option<std::sync::Arc<Map<String, Value>>> {
        let markdown = if self.owner == self.source_path {
            Some(&self.source.markdown)
        } else {
            self.graph.prompt_document(&self.owner).map(|prompt| &prompt.markdown)
        };
        let authored = match markdown {
            Some(markdown) => markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
            None => self.entered_document(&self.owner).ok()?.value.as_object()?.clone(),
        };
        Some(std::sync::Arc::new(authored))
    }

    /// The invocation's caller inputs with their recorded origins, or the
    /// bare setters resolving from `resolution` when none were recorded.
    fn supplied_layers(&self, resolution: &biscuit_file::FileResolutionContext) -> Option<crate::composition::CallerInputLayers> {
        self.caller_layers.clone().or_else(|| (!self.caller_setters.is_empty()).then(|| crate::composition::CallerInputLayers::from_caller_overrides(
            Some(Value::Object(self.caller_setters.clone())), resolution.clone(),
        )))
    }

    /// The values an inline container's `template:` reads below each item's
    /// fields: the prepared values of the owner the walk is inside
    /// ([`Self::owner`]), under the caller's inputs. Nothing is prepared for
    /// a template with no expression to fill.
    ///
    /// ## Errors
    ///
    /// The owner's load error and its preparation's composition errors.
    fn owner_template_values(&mut self, keys: &super::formal::FormalKeys<'_>) -> Result<Arc<super::document::OwnerValues>, CompositionError> {
        if !super::formal::template_reads_values(keys) {
            return Ok(Arc::default());
        }
        let owner = self.owner.clone();
        self.prepared_owner_values(&owner)
    }

    /// `owner`'s prepared values ([`document::prepared_owner_values`]) under
    /// the caller's inputs: taken from input discovery when the walk follows
    /// it, otherwise prepared on first use, once per owner.
    ///
    /// ## Errors
    ///
    /// The owner's load error and its preparation's composition errors.
    ///
    /// [`document::prepared_owner_values`]: super::document::prepared_owner_values
    fn prepared_owner_values(&mut self, owner: &Path) -> Result<Arc<super::document::OwnerValues>, CompositionError> {
        let owner = canonical(owner);
        if let Some(values) = self.owner_values.get(&owner) {
            return Ok(Arc::clone(values));
        }
        let document = match owner == self.source_path {
            true => None,
            false => Some(self.entered_document(&owner)?),
        };
        let resolution = self.source_context_for(&owner)
            .map_or_else(|| self.file_resolution_context.clone(), |context| context.file_resolution_context().clone());
        let supplied = self.supplied_layers(&resolution);
        let mut options = super::SequenceSourceOptions::new(&resolution).with_compose_context(&self.context);
        if let Some(supplied) = &supplied { options = options.with_caller_layers(supplied); }
        if let Some(invocation) = self.invocation { options = options.with_invocation(invocation); }
        if let Some(session) = &self.graph.nested_sources.slot_session { options = options.with_slot_session(session); }
        let values = match &document {
            None => {
                let source = self.source;
                super::document::prepared_owner_values(&options, None, || Ok(std::borrow::Cow::Borrowed(source)))?
            }
            Some(document) => {
                let root = expect_object(&document.value, "sequence document", &owner)?;
                super::document::prepared_owner_values(&options, Some(&owner), || {
                    source_resolution::whole_document_source(&owner, root, &document.orders).map(std::borrow::Cow::Owned)
                })?
            }
        };
        let values = Arc::new(values.unwrap_or_default());
        self.owner_values.insert(owner, Arc::clone(&values));
        Ok(values)
    }

    /// The parse of `owner`, a document the walk has entered: its parse is
    /// known, so reading it here is no new reference of the walk.
    fn entered_document(&self, owner: &Path) -> Result<Arc<ReferencedDocument>, CompositionError> {
        match self.walked_document(owner) {
            Some(document) => Ok(document),
            None => {
                let read = self.graph.authored_sources.get(owner).and_then(Option::as_deref);
                self.graph.nested_sources.document(owner, read)
            }
        }
    }

    /// The parse this walk holds for the canonical path `owner`, if it has
    /// loaded that document.
    fn walked_document(&self, owner: &Path) -> Option<Arc<ReferencedDocument>> {
        self.documents.get(owner)
            .or_else(|| self.documents.iter().find(|(path, _)| canonical(path) == owner).map(|(_, document)| document))
            .cloned()
    }

    /// The early-binding view of `owner`'s rows and events
    /// ([`layer_prepared_values`] of `view` and the owner's prepared values),
    /// so a shell command reads a schema default or a converted value
    /// exactly as the composed state it runs in does. An owner whose values
    /// do not prepare keeps `view`; its own preparation reports why.
    ///
    /// ## Returns
    ///
    /// The view, its late keys ([`LayeredView::late`]), and the authored
    /// values of the keys it replaced ([`LayeredView::replaced`]), which the
    /// caller installs with the view as [`Self::step_authored`].
    fn prepared_view(
        &mut self, owner: &Path, view: Map<String, Value>,
    ) -> (SharedFrontmatter, HashSet<String>, Map<String, Value>) {
        let prepared = match self.prepared_owner_values(owner) {
            Ok(prepared) => prepared,
            Err(_) => return (view.into(), HashSet::new(), Map::new()),
        };
        // The keys a runtime `set` may write before a command runs: any the
        // owner's own events and rows write, any the invoking document's
        // do, and any the walk has met so far.
        let mut written = self.written_keys.clone();
        let signals = crate::composition::lifecycle::LifecycleSignal::ALL;
        providers::collect_events_written_keys(&view, owner, &signals, &mut written);
        providers::collect_rows_written_keys(&view, owner, &mut written);
        if let Value::Object(root) = crate::composition::prepare::frontmatter_to_value(self.source.markdown.frontmatter()) {
            providers::collect_events_written_keys(&root, &self.source_path, &signals, &mut written);
            providers::collect_rows_written_keys(&root, &self.source_path, &mut written);
        }
        let layered = layer_prepared_values(view, &prepared, &written);
        (layered.values, layered.late, layered.replaced)
    }

    fn source_context_for(&mut self, origin: &Path) -> Option<SourceContext> {
        let invocation = self.invocation?;
        let key = canonical(origin);
        if let Some(context) = self.source_contexts.get(&key) {
            return Some(context.clone());
        }
        let context = invocation
            .derive_source(&key)
            .expect("resolved sequence document always has a parent directory");
        self.source_contexts.insert(key, context.clone());
        Some(context)
    }

    /// Load and cache a data document (`kind: task`/`group`/`group-catalog`,
    /// or a referenced sequence file), shared rather than copied: a reference
    /// borrows the document and takes only what it names.
    ///
    /// The first load in a walk reads the file and reuses the invocation's
    /// parse ([`NestedSources`]) when the bytes are unchanged, so a nested
    /// preparation sees a rewritten file but does not parse an unchanged one
    /// again. The retired-read check runs once per document and distinct
    /// set of retired names the caller values declare.
    ///
    /// The returned cursor is rooted at that document, not at the referencing
    /// one: crossing a file boundary replaces both the order source and the
    /// pointer, exactly as it already resets the semantic `property` path.
    ///
    /// `field` is the executable that referenced `path`; a read or parse
    /// failure names its construct.
    fn load_data_document(
        &mut self,
        path: &Path,
        field: ExecutableField,
        unread_owner: Option<&super::grammar::SequenceReference>,
    ) -> Result<(Arc<ReferencedDocument>, AuthoredOrder), CompositionError> {
        self.capture_source(path);
        self.note_loaded_file(path);
        if let Some(document) = self.documents.get(path).cloned() {
            self.note_observed_document(path, &document);
            let orders = Arc::clone(&document.orders);
            return Ok((document, AuthoredOrder::at_root(orders)));
        }
        let read = self.graph.authored_sources.get(path).and_then(Option::as_deref);
        let document = self.graph.nested_sources.document(path, read).map_err(|error| error.referenced_as(field))?;
        self.note_observed_document(path, &document);
        // The unread-list path records independent authoring errors and the
        // list failure under the task. The fail-fast check below would hide
        // both the malformed list and later authoring errors from that path.
        if source_resolution::declares_list_kind(&document.value)
            || unread_owner.is_some_and(|reference| check::malformed_referenced_root(reference, path, &document.value))
        {
            let orders = Arc::clone(&document.orders);
            return Ok((document, AuthoredOrder::at_root(orders)));
        }
        let present = crate::composition::lifecycle::bindings::retired_names_present(&self.caller_setters);
        if !document.checked_under(present) {
            crate::note_work!(ReferencedDocumentNodes, crate::work_counters::nodes(&document.value));
            crate::composition::lifecycle::bindings::reject_removed_sequence_reads(
                path, crate::composition::lifecycle::bindings::AuthoredDocument {
                    frontmatter: &document.value, body: "", body_line_offset: 0,
                }, Some(&Value::Object(self.caller_setters.clone())), None,
            )?;
            document.record_checked(present);
        }
        // That check is the frontmatter half of a group owner's check
        // (`build_group`), under the same caller values.
        self.checked_group_owners.insert(canonical(path));
        self.documents.insert(path.to_path_buf(), Arc::clone(&document));
        let orders = Arc::clone(&document.orders);
        Ok((document, AuthoredOrder::at_root(orders)))
    }

    fn check_cycle(&self, path: &Path) -> Result<(), CompositionError> {
        self.check_reference_cycle(path, None)
    }

    fn check_reference_cycle(&self, path: &Path, entry: Option<&str>) -> Result<(), CompositionError> {
        if self.ancestry.iter().any(|(active, selected)| active == path && selected.as_deref() == entry) {
            let mut chain: Vec<PathBuf> = self.ancestry.iter().map(|(path, entry)| {
                entry.as_ref().map_or_else(|| path.clone(), |entry| PathBuf::from(format!("{}#{entry}", path.display())))
            }).collect();
            chain.push(entry.map_or_else(|| path.to_path_buf(), |entry| PathBuf::from(format!("{}#{entry}", path.display()))));
            return Err(CompositionError::SequenceReferenceCycle { chain, site: Box::new(SequenceSite::unlocated()) });
        }
        Ok(())
    }

    fn enter(&mut self, path: &Path) -> Result<(), CompositionError> {
        self.enter_reference(path, None)
    }

    fn enter_reference(&mut self, path: &Path, entry: Option<String>) -> Result<(), CompositionError> {
        self.check_reference_cycle(path, entry.as_deref())?;
        self.ancestry.push((path.to_path_buf(), entry));
        Ok(())
    }

    fn leave(&mut self) {
        self.ancestry.pop();
    }
}

/// A call failure the container events held at `owner` raised, named as the
/// container's file writes it (`sequence[0].group.failure[0]`): their parse
/// reads the events on their own, so it names each event from its root.
fn call_failure_in_container(error: CompositionError, owner: &str) -> CompositionError {
    match error {
        CompositionError::LifecycleCall(mut failure) if !owner.is_empty() => {
            failure.property = property_child(owner, &failure.property);
            CompositionError::LifecycleCall(failure)
        }
        other => other,
    }
}

/// A lifecycle call failure located in `text(file)`, the text the walk
/// captured of the file that wrote the call: its action's property there,
/// with a caret inside the call scalar where that text proves one. Any other
/// error, an already located one, and a call in a file the walk holds no
/// text for are returned unchanged.
fn located_call_failure<'t>(error: CompositionError, text: impl FnOnce(&Path) -> Option<&'t str>) -> CompositionError {
    let CompositionError::LifecycleCall(failure) = &error else { return error };
    let file = failure.source_path.clone();
    match text(&file) {
        Some(text) => error.enrich_document_text(text, &file, false),
        None => error,
    }
}

/// Join a source-rooted property to one of its children, treating the empty
/// parent as the document root rather than producing a leading dot.
pub(crate) fn property_child(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        child.to_string()
    } else {
        format!("{parent}.{child}")
    }
}

/// A `shell:` task's commands as the runner receives them, the approval
/// records of those resolved to bytes, and one site per command.
type PreparedCommands = (Vec<String>, Vec<PreflightApproval>, Vec<PreparedShellSite>);

/// Where the shell sites of one task are being prepared.
struct SiteScope<'s> {
    origin: &'s Path,
    label: &'s str,
    /// The source-rooted property of the site's field.
    property: String,
    state: &'s EffectiveState,
    placement: Placement,
    /// The task's `when:` guard, for a site the sequence evaluates for the
    /// task (its `shell:` command); `None` for its `setup:`/`teardown:` stacks
    /// and for a container's events.
    guard: Option<&'s TaskGuard>,
}

impl SiteScope<'_> {
    /// The site of an error in this command: its field, in its task.
    fn error_site(&self) -> SequenceSite {
        SequenceSite::at(self.origin, &self.property).in_task(self.label)
    }
}

/// A task's `when:` guard, parsed passively, as the values the sequence
/// evaluates for that task are checked under it.
struct TaskGuard {
    when: darkmatter::markdown::compose::expression::Expr,
    /// The guard's authored location, `tasks[2].when`.
    origin: GuardOrigin,
}

impl TaskGuard {
    /// The guard authored as `when` at `property`, or `None` when there is
    /// none or it does not parse: a malformed guard fails when the task
    /// evaluates it, as before, and proves nothing here.
    fn parse(when: &str, property: String) -> Option<Self> {
        if when.is_empty() {
            return None;
        }
        let when = darkmatter::markdown::compose::expression::parse(when).ok()?;
        Some(Self { when, origin: GuardOrigin::new(property) })
    }
}

/// The type scope of a site whose declared layer is `declared`: unguarded, or
/// narrowed by `guard`.
fn site_types<'d>(declared: &'d DeclaredTypes<'d>, guard: Option<&TaskGuard>) -> TypeScope<'d> {
    let site = TypeScope::unguarded(declared);
    match guard {
        Some(guard) => site.assume_at(&guard.when, Polarity::True, guard.origin.clone()),
        None => site,
    }
}

/// One prepared site and what its task records about it.
struct PreparedSite {
    site: PreparedShellSite,
    /// The bytes the task's runner runs today: a resolved-byte site's
    /// approved bytes, or a later command's approval-time bytes until
    /// template-mode dispatch replaces them.
    bytes: Option<String>,
    approval: Option<PreflightApproval>,
    set_value: Option<darkmatter::markdown::compose::ResolvedShellValue>,
}

/// The approval-time reads of one site.
struct ApprovalTimeValues<'h> {
    bytes: Option<String>,
    /// Every approval-time placeholder that read `null`, in authored order.
    missing: Vec<&'h str>,
    approval: Option<reapproval::ApprovalRecordOwned>,
}

/// Whether `value` is one whole-value `{{ … }}` span whose expression a guard
/// in `types` proves present.
fn guard_proves_whole_value(value: &Value, types: &TypeScope<'_>) -> bool {
    let Value::String(text) = value else { return false };
    if !darkmatter::markdown::compose::expression::is_whole_value_span(text) {
        return false;
    }
    let found = darkmatter::markdown::compose::expression::ExpressionFinder::scan_plain(text);
    found.expressions.first().is_some_and(|location| placeholder_guard(&location.expression, types).is_some())
}

/// The late keys of a step view: `seed`'s, which `seed_derived` holds, under
/// `overlay`.
///
/// Only the overlay is scanned when it cannot change what the seed derives:
/// it shadows no seed key, and none of its own keys reads a late value. A
/// seed key can then only read an overlay key that is not late, so the seed's
/// keys are what a scan of the whole view would find. Otherwise the whole view
/// is scanned, so transitive reads stay exact.
fn overlay_derived(
    seed: &SharedFrontmatter,
    seed_derived: &HashSet<String>,
    overlay: &Map<String, Value>,
    view: &SharedFrontmatter,
) -> HashSet<String> {
    crate::note_work!(PreflightDeferredScanNodes, crate::work_counters::value_nodes(overlay.iter()));
    let derived = derived_deferred_keys(overlay.iter(), &sequence_deferred_roots(), seed_derived);
    if derived.len() == seed_derived.len() && !overlay.keys().any(|key| seed.contains_key(key)) {
        return derived;
    }
    crate::note_work!(PreflightDeferredScanNodes, crate::work_counters::value_nodes(view.iter()));
    derived_deferred_keys(view.iter(), &sequence_deferred_roots(), &HashSet::new())
}

/// Mark each placeholder of `template` that reads a late root, directly or
/// through a step value derived from one. Each hole's syntax is the retained
/// occurrence at its span in `view`; a hole whose expression did not parse
/// reads nothing.
fn mark_late_holes(
    template: &mut CommandTemplate,
    view: &PreparedInterpolationView<'_>,
    roots: &DeferredShellRoots,
    derived: &HashSet<String>,
) {
    for hole in template.placeholders_mut() {
        if let Some(late) = view
            .placeholder_at(&hole.span)
            .and_then(|occurrence| occurrence.expr())
            .and_then(|expr| roots.late_roots_of_expr(expr, derived))
        {
            hole.timing = HoleTiming::Deferred { roots: late };
        }
    }
}

/// Group-level `operation`/`flow` defaults for legs that run composition documents.
#[derive(Debug, Clone)]
struct GroupDefaults {
    operation: Option<String>,
    flow: Option<String>,
}

/// Split `{group-name}@{file-ref}` into its parts.
///
/// The split is on the *first* `@`, so `build-group@@catalogs/all.yaml` names
/// group `build-group` in the magic reference `@catalogs/all.yaml`. A leading
/// `@` is a magic file reference with no group name, and a string with no `@`
/// at all is a plain `kind: group` file reference.
fn split_catalog_reference(raw: &str) -> (Option<String>, String) {
    let trimmed = raw.trim();
    match trimmed.find('@') {
        Some(0) | None => (None, trimmed.to_string()),
        Some(at) => (
            Some(trimmed[..at].trim().to_string()),
            trimmed[at + 1..].trim().to_string(),
        ),
    }
}

/// Find the one group named `name` in a `kind: group-catalog` document.
///
/// ## Returns
///
/// The group's position in the catalog's `groups:` list — which is what anchors
/// its authored-order pointer — and the group itself, borrowed from `root`,
/// which is `document`'s root object.
fn select_catalog_group<'a>(
    document: &ReferencedDocument,
    root: &'a Map<String, Value>,
    name: &str,
    path: &Path,
) -> Result<(usize, &'a Map<String, Value>), CompositionError> {
    expect_kind(root, "group-catalog", path)?;

    let groups = match root.get("groups") {
        Some(Value::Array(items)) => items,
        other => {
            return Err(CompositionError::SequenceReferenceInvalid {
                context: "group catalog".to_string(),
                path: path.to_path_buf(),
                problem: format!(
                    "a `kind: group-catalog` document must declare a `groups:` list, got {}",
                    other.map_or("nothing", json_type_name)
                ),
                fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::CatalogGroupsType).actual_type(other.map_or("nothing", json_type_name)),
                site: Box::new(SequenceSite::at(path, "groups")),
            });
        }
    };

    let index = document.catalog_index.get_or_init(|| {
        let mut index: HashMap<String, Vec<usize>> = HashMap::new();
        for (position, group) in groups.iter().enumerate() {
            if let Some(name) = group.get("name").and_then(Value::as_str) {
                index.entry(name.to_string()).or_default().push(position);
            }
        }
        index
    });

    let lookup_failure = |failure: crate::composition::error::GroupCatalogFailure| CompositionError::SequenceGroupCatalogLookup {
        name: name.to_string(),
        path: path.to_path_buf(),
        site: Box::new(SequenceSite::unlocated()),
        problem: failure.phrase().to_string(),
        failure,
        available: groups
            .iter()
            .filter_map(|g| g.get("name").and_then(Value::as_str))
            .map(str::to_string)
            .collect(),
    };

    match index.get(name).map(Vec::as_slice).unwrap_or_default() {
        [only] => groups[*only]
            .as_object()
            .map(|group| (*only, group))
            .ok_or_else(|| lookup_failure(crate::composition::error::GroupCatalogFailure::NotObject)),
        [] => Err(lookup_failure(crate::composition::error::GroupCatalogFailure::Missing)),
        _ => Err(lookup_failure(crate::composition::error::GroupCatalogFailure::Duplicate)),
    }
}

/// Parse a task object into its single executable field, that field's value,
/// and its validated option map. `property` is the task's authored path in
/// `origin` (empty for a `kind: task` file, whose root is the task).
/// A recovering walk judges each descendant at its own boundary.
///
/// ## Errors
///
/// The task grammar's errors, [`CompositionError::SequenceReferenceInvalid`]
/// at the task for a missing or second executable, and
/// [`CompositionError::SequenceUnknownTaskField`] at the key for one the
/// executable's task does not accept, with the nearest field it does.
fn parse_task_object(
    map: &Map<String, Value>,
    origin: &Path,
    property: &str,
    recover: bool,
) -> Result<(ExecutableField, Value, Map<String, Value>), CompositionError> {
    let invalid = |fault: crate::composition::error::Fault<crate::composition::error::SequenceRule>, problem: String| CompositionError::SequenceReferenceInvalid {
        context: "task".to_string(),
        path: origin.to_path_buf(),
        problem,
        fault,
        site: Box::new(SequenceSite::at(origin, property)),
    };

    if recover {
        super::grammar::validate_task_grammar_shallow(map, origin, property)?;
    } else {
        super::grammar::validate_task_grammar(map, origin, property)?;
    }
    let executables: Vec<&str> = map
        .keys()
        .map(String::as_str)
        .filter(|k| reserved::is_executable_key(k))
        .collect();
    let field = match executables.as_slice() {
        [only] => ExecutableField::from_key(only).expect("filtered to executable keys"),
        [] => {
            return Err(invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TaskWithoutExecutable).allowed(reserved::EXECUTABLE_KEYS.iter().copied()), format!(
                "a task must declare exactly one of {}",
                reserved::EXECUTABLE_KEYS.join(", ")
            )));
        }
        many => {
            return Err(invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TaskManyExecutables).allowed(many.iter().map(|key| key.to_string())), format!(
                "a task declares exactly one executable; found {}",
                many.join(", ")
            )));
        }
    };

    let payload = &map[field.key()];
    let mut options = Map::new();
    for (key, value) in map {
        if reserved::is_executable_key(key) || key == "kind" {
            continue;
        }
        if !reserved::is_task_option_key(key) {
            let allowed: Vec<String> = reserved::allowed_task_options(field).iter().copied()
                .filter(|option| !map.contains_key(*option) && reserved::allows_task_option(field, payload, option))
                .map(str::to_string).collect();
            let suggestion = simplified_schema::validation::suggest::nearest(
                key, reserved::TASK_OPTION_KEYS.iter().chain(reserved::EXECUTABLE_KEYS).copied(),
            ).filter(|option| !map.contains_key(*option) && reserved::allows_task_option(field, payload, option))
                .map(str::to_string);
            return Err(CompositionError::SequenceUnknownTaskField {
                key: key.clone(),
                executable: field,
                allowed,
                suggestion,
                site: Box::new(SequenceSite::at(origin, &property_child(property, key))),
            });
        }
        // The task grammar already refused an option this executable and
        // its authored form do not take.
        options.insert(key.clone(), value.clone());
    }

    Ok((field, map[field.key()].clone(), options))
}

/// Require a document's `kind:` to be `expected`.
fn expect_kind(
    root: &Map<String, Value>,
    expected: &str,
    path: &Path,
) -> Result<(), CompositionError> {
    match root.get("kind") {
        Some(Value::String(kind)) if kind == expected => Ok(()),
        other => Err(CompositionError::SequenceReferenceInvalid {
            context: format!("`kind: {expected}` document"),
            path: path.to_path_buf(),
            site: Box::new(SequenceSite::at(path, "kind")),
            fault: match other {
                Some(Value::String(kind)) => crate::composition::error::Fault::of(crate::composition::error::SequenceRule::KindMismatch).value(kind.clone()).other(expected),
                Some(other) => crate::composition::error::Fault::of(crate::composition::error::SequenceRule::KindType).actual_type(json_type_name(other)).other(expected),
                None => crate::composition::error::Fault::of(crate::composition::error::SequenceRule::KindMissing).other(expected),
            },
            problem: match other {
                Some(Value::String(kind)) => format!("declares `kind: {kind}`"),
                Some(other) => format!("`kind` must be a string, got {}", json_type_name(other)),
                None => format!("does not declare `kind: {expected}`"),
            },
        }),
    }
}

fn expect_object<'a>(
    document: &'a Value,
    context: &str,
    path: &Path,
) -> Result<&'a Map<String, Value>, CompositionError> {
    document
        .as_object()
        .ok_or_else(|| CompositionError::SequenceReferenceInvalid {
            context: context.to_string(),
            path: path.to_path_buf(),
            problem: format!("root must be an object, got {}", json_type_name(document)),
            fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::RootType).actual_type(json_type_name(document)),
            site: Box::new(SequenceSite::file(path)),
        })
}

/// `value` as the file reference `field` authors at `property` of
/// `origin`, in the task labeled `label`.
///
/// ## Errors
///
/// [`CompositionError::SequenceReferenceInvalid`] at that property when the
/// value is not a non-empty string.
fn expect_reference(
    value: &Value,
    field: ExecutableField,
    label: &str,
    origin: &Path,
    property: &str,
) -> Result<String, CompositionError> {
    match value {
        // A prompt target's resolved text is judged as its authored text is.
        Value::String(s) if !s.trim().is_empty() && field.runs_prompt() => {
            super::grammar::plain_target(field, value, origin, property).map_err(|error| error.locate_sequence(origin, property, Some(label)))
        }
        Value::String(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        other => Err(CompositionError::SequenceReferenceInvalid {
            context: format!("`{}:` in {label}", field.key()),
            path: origin.to_path_buf(),
            problem: format!(
                "must be a non-empty file reference, got {}",
                json_type_name(other)
            ),
            fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TargetType).actual_type(json_type_name(other)),
            site: Box::new(SequenceSite::at(origin, property).in_task(label)),
        }),
    }
}

fn reject_prompt_sequence_options(
    options: &Map<String, Value>, origin: &Path, property: &str,
) -> Result<(), CompositionError> {
    for option in ["operation", "flow"] {
        if options.contains_key(option) {
            return Err(CompositionError::SequenceTaskOptionInvalid {
                option: option.into(), executable: Some(ExecutableField::Prompt), inline: false,
                hint: "this option applies to a prompt that calls a single document".into(),
                fault: crate::composition::error::Fault::of(crate::composition::error::SequenceRule::OptionOnSequenceCall),
                site: Box::new(SequenceSite::at(origin, &property_child(property, option))),
            });
        }
    }
    Ok(())
}

fn option_string(map: &Map<String, Value>, key: &str) -> Option<String> {
    match map.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

fn option_map(map: &Map<String, Value>, key: &str) -> Map<String, Value> {
    match map.get(key) {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    }
}

/// Render a scalar for an error message without the quoting `Display` on
/// `Value` would add for strings.
fn render_scalar(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Canonicalize when the filesystem allows it, so two spellings of one file
/// compare equal in the ancestry stack and the collision map.
///
/// Legacy-spelling canonicalization is load-bearing: `source_path` later
/// re-enters reference resolution, and the grammar rejects a verbatim
/// `\\?\` spelling as a device-prefix path.
fn canonical(path: &Path) -> PathBuf {
    biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf())
}


/// A check's list items set aside: the read items' authored positions, and
/// each unreadable item's position, value, and failure.
type RecoveredItems = (Vec<usize>, Vec<(usize, Value, CompositionError)>);

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod runtime_fixture;

#[cfg(test)]
#[path = "tests/scaling.rs"]
mod scaling_tests;

#[cfg(test)]
#[path = "tests/scoped_graph.rs"]
mod scoped_graph_tests;

#[cfg(test)]
#[path = "tests/template_owner_values.rs"]
mod template_owner_values_tests;

#[cfg(test)]
#[path = "tests/prepared_shell_values.rs"]
mod prepared_shell_values_tests;

#[cfg(test)]
#[path = "tests/provider_dependencies.rs"]
mod provider_dependencies_tests;

#[cfg(test)]
#[path = "tests/check_tree.rs"]
mod check_tree_tests;

#[cfg(test)]
#[path = "tests/declaration_shapes.rs"]
mod declaration_shapes_tests;

#[cfg(test)]
#[path = "tests/container_calls.rs"]
mod container_calls_tests;

#[cfg(test)]
#[path = "tests/lifecycle_call_form_sites.rs"]
mod lifecycle_call_form_sites_tests;

#[cfg(test)]
#[path = "tests/lifecycle_call_form_shell.rs"]
mod lifecycle_call_form_shell_tests;

#[cfg(test)]
#[path = "tests/required_property.rs"]
mod required_property_tests;
