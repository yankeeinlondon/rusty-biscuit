//! The recovering walk behind a sequence dry run.
//!
//! [`check_sequence_tree`] reads a sequence the way a real run's preflight
//! does — the same root plan pipeline, the same input discovery, and the same
//! graph [`Loader`] — but where a real run stops at its first failure, the
//! check records the failure at the task or group leg it belongs to and goes
//! on with that task's siblings. A bad item keeps its authored position; a
//! malformed, command-backed, or effect-dependent root list leaves its tasks
//! unread; a bad file blocks only the subtree that references it.
//!
//! The walk holds a passive session for its thread
//! ([`passive_scope`](crate::composition::passive_scope)): an expression it
//! evaluates (a source, an operator, a `template:` default, a `with:` value)
//! that calls an effectful function fails as unavailable instead of running.
//!
//! Every task the walk reaches is a [`CheckedTask`], in authored order (a
//! container before its children), identified by the same [`TaskIdentity`]
//! the graph gives it. A real run keeps calling the fail-fast entry points,
//! whose behavior and error order this module does not change.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::yaml::YamlPathSegment;
use darkmatter::findings::reference::{DocumentConstruct, ListingMemo};
use darkmatter::markdown::compose::expression::ExpressionError;
use darkmatter::markdown::compose::ComposeContext;
use darkmatter::markdown::compose::shell_expansion::template::{DeferredShellRoots, derived_deferred_keys};
use std::collections::HashSet;
use serde_json::{Map, Value};

use super::super::grammar::{self, SequenceSourceSpec};
use super::super::model::{ExecutableField, SequencePlan, SequenceSource};
use super::super::normalize::ItemFailure;
use super::super::{SequenceSourceOptions, document, formal, removed};
use super::{InputDiscoveryOptions, Loader, PreflightAction, PreflightTask, SequenceInputInventory, TaskIdentity};
use super::inputs::{RootDiscovery, discover_inputs};
use crate::composition::error::CompositionError;
use crate::composition::lifecycle::bindings::AuthoredDocument;
use crate::composition::types::{CallerInputLayers, ResolvedCompositionSource};
use crate::invocation_context::{InvocationContext, SourceContext};

/// What [`check_sequence_tree`] reads a sequence under.
pub struct SequenceCheckRequest<'a> {
    /// The root document as authored.
    pub source: &'a ResolvedCompositionSource,
    /// The invocation's captured launch context, which owners prepare under.
    pub compose_context: ComposeContext,
    /// The invocation every reference resolves through.
    pub invocation: &'a InvocationContext,
    /// The root's own source context.
    pub source_context: &'a SourceContext,
    /// The caller's setters with their origins, when any were given.
    pub caller_layers: Option<&'a CallerInputLayers>,
    /// Where the command was run: a reference finding's hint names paths
    /// relative to it.
    pub launch_dir: Option<&'a Path>,
    /// The dry run's session, whose observations of external sources the
    /// walk reads through so the host's later passes reuse them; `None`
    /// gives the walk observations of its own.
    pub session: Option<&'a darkmatter::markdown::compose::passive::PassiveSession>,
    /// How much of each prompt occurrence's completion analysis to attach
    /// ([`CheckedTask::completion`]). Findings prepare each prompt's schema
    /// under the call's inputs, so only a caller that reads them asks.
    pub completion: super::CompletionCheck,
    /// The root's `initialize` already ran: a live run's barrier, or the
    /// report of a run that stopped at preflight. `false` for a dry run,
    /// where a control of that event may still leave the run before any
    /// task, so no completion finding is certain past one that may.
    pub root_initialize_ran: bool,
}

/// How the root's `sequence` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootList {
    /// A list that was read (inline, referenced, or a `{{ … }}` value).
    Read,
    /// A `$( … )` list, known only once its command runs.
    Command,
    /// A list whose source expression needs an effect a dry run does not
    /// have (`has_alias`, a deferred value); its root failure carries the
    /// reason ([`CompositionError::deferral_reason`]).
    Deferred,
    /// A list that could not be read; its failure is a root failure.
    Unread,
}

/// The members of a sequence step's `seq` binding a check cannot know
/// before the run: the outputs earlier tasks produce (none before a first
/// step outside any loop) and the run's token. The rest (`index`, `name`,
/// `count`, `previous`, `next`, authored step fields) is fixed by the plan
/// and reads as it will at the step's turn.
pub const LAUNCH_TIME_SEQ_MEMBERS: &[&str] = &["seq.outputs", "seq.run_id"];

/// A `with:` entry of a checked task that failed with an expression defect,
/// held until the whole graph is known.
#[derive(Debug)]
struct DefectiveWith {
    slot: usize,
    key: String,
    cause: crate::composition::lifecycle_context::LifecycleCause,
    scope: super::providers::DependencyScope,
}

/// Whether `error` is a failure of the expression over its values (an unknown
/// function, a call that cannot bind, an operation its operands refuse),
/// which a later part of the run cannot cure unless it changes those values.
/// A failure to read a file or a remote is not one: the run may create it
/// first.
pub(super) fn fails_whatever_it_reads(error: &darkmatter::markdown::MarkdownError) -> bool {
    matches!(error, darkmatter::markdown::MarkdownError::Interpolation { cause, .. } if is_expression_defect(cause))
}

fn is_expression_defect(error: &ExpressionError) -> bool {
    match error {
        ExpressionError::Callback { source, .. } => is_expression_defect(source),
        ExpressionError::UnknownFunction { .. }
        | ExpressionError::Parse(_)
        | ExpressionError::InvalidCallback { .. }
        | ExpressionError::Arithmetic { .. }
        | ExpressionError::InvalidSpreadOperand { .. }
        | ExpressionError::ContractViolation { .. }
        | ExpressionError::ReservedRootPathUnknown { .. }
        | ExpressionError::Call(_)
        | ExpressionError::CallCheck(_)
        | ExpressionError::MalformedLiteralToken(_)
        // A function refusing its operands (a division by zero, say).
        | ExpressionError::Other { .. } => true,
        _ => false,
    }
}

/// A failure, with the finding a check reports in place of the typed error
/// when one describes it better (a reference with no match).
#[derive(Debug)]
pub struct CheckFailure {
    /// The failure as a real run would raise it.
    pub error: CompositionError,
    /// The reference finding for it, when the failure is a reference with
    /// no match.
    pub finding: Option<darkmatter::findings::reference::UnidentifiedReference>,
    /// Why the failure is not a defect but not checked, when the reference
    /// names a file the run creates before this point (a root `initialize`
    /// `ensure_file`): the task and what depends on it are not checked.
    pub pending: Option<darkmatter::markdown::compose::passive::DeferralReason>,
}

/// An enclosing task of a [`TaskSite`]: the group or sequence a task sits in.
#[derive(Debug, Clone)]
pub struct SiteFrame {
    /// The enclosing task's identity.
    pub identity: TaskIdentity,
    /// The executable declared at the enclosing occurrence.
    pub executable: Option<ExecutableField>,
    /// The executable reached through the occurrence, including task files.
    pub terminal_executable: Option<ExecutableField>,
    /// Its display name.
    pub name: String,
    /// Its authored property path.
    pub property: String,
    /// The file containing its authored property.
    pub file: PathBuf,
}

/// Where a checked task sits.
#[derive(Debug, Clone)]
pub struct TaskSite {
    /// The task's identity in the graph.
    pub identity: TaskIdentity,
    /// Its display name: the authored `name`, else `step-<n>`.
    pub name: String,
    /// The file whose sequence plan contains this occurrence.
    pub file: PathBuf,
    /// Its property path in that plan. A data selection supplies its own
    /// authored address through [`Self::row`].
    pub property: String,
    /// The enclosing tasks, outermost first.
    pub frames: Vec<SiteFrame>,
    /// The source address when the plan's address was generated: a selected
    /// or template-supplied row, or the list declaration when an expression
    /// supplied rows with no individually authored address.
    pub row: Option<(PathBuf, String)>,
    /// The decoded pointer to a selected or template-supplied row. An offset
    /// segment is a literal mapping key even when it uses brackets.
    pub row_pointer: Option<Vec<YamlPathSegment>>,
}

impl TaskSite {
    /// The file that wrote the task and its property there: the data row
    /// ([`Self::row`]) when it was selected from one.
    #[must_use]
    pub fn authored(&self) -> (&Path, &str) {
        match &self.row {
            Some((file, property)) => (file, property),
            None => (&self.file, &self.property),
        }
    }

    /// Display a typed property path without losing the authored key spelling.
    #[must_use]
    pub fn display_property(path: &[YamlPathSegment]) -> String {
        use std::fmt::Write;

        let mut property = String::new();
        for segment in path {
            match segment {
                YamlPathSegment::Key(key) => {
                    if !property.is_empty() {
                        property.push('.');
                    }
                    property.push_str(key);
                }
                YamlPathSegment::Index(index) => {
                    let _ = write!(property, "[{index}]");
                }
            }
        }
        property
    }
}

/// A sequence document's own preparation failure, and the task it belongs
/// to.
#[derive(Debug)]
pub struct OwnerFailure {
    /// The sequence document.
    pub document: PathBuf,
    /// The `sequence:` task that references it; `None` for the root (and a
    /// root `sequence:` reference), whose tasks all read its values.
    pub task: Option<TaskIdentity>,
    /// The failure, as a real run raises it.
    pub failure: CheckFailure,
}

/// One task the check reached.
#[derive(Debug)]
pub struct CheckedTask {
    /// Where it sits.
    pub site: TaskSite,
    /// The item after the owning list's template fills missing keys.
    pub item: Value,
    /// The authored path to the template and the step keys it supplies.
    pub template_source: Option<(Vec<YamlPathSegment>, Vec<String>)>,
    /// The operator applied to this selected row before step normalization.
    pub data_operator: Option<super::super::grammar::SourceOperator>,
    /// Whether this occurrence is the top of a file-backed data selection.
    pub selected_row: bool,
    /// The executable it declares; `None` composes its document's body.
    pub executable: Option<ExecutableField>,
    /// The unique executable named by a loaded standalone task and the
    /// file that declares it, even if another field prevents admission.
    pub referenced_task: Option<(ExecutableField, PathBuf)>,
    /// The prompt document a `prompt:` task (or the task a `task:` file
    /// declares) composes, once resolved.
    pub prompt: Option<PathBuf>,
    /// The graph-backed composition mode of an explicit prompt or nested
    /// body step. The root's body and probes use the invocation's mode.
    pub prompt_mode: Option<crate::composition::CompositionMode>,
    /// A prompt task's own `operation`, before a group's default applies.
    pub declared_operation: Option<String>,
    /// The task's `with:` inputs, as authored.
    pub with: Map<String, Value>,
    /// The `with:` values known before the run, evaluated against the
    /// step's early-binding values as the task's turn will see them; the
    /// document reads them as data. A key absent here is in
    /// [`Self::with_late`] or failed to evaluate.
    pub with_evaluated: Map<String, Value>,
    /// The `with:` keys whose values read a value known only at the task's
    /// turn (a prior task's output, `seq.*`, a key some lifecycle `set` in
    /// the graph may write, …), sorted.
    pub with_late: Vec<String>,
    /// A `prompt:` task's reference as the real run's approval discovery
    /// walks its document ([`super::PromptReference`]); `None` for any other
    /// task.
    pub reference: Option<super::PromptReference>,
    /// The inputs a nested body step's container hands the document the
    /// step composes (an inline list's call layers included), as the
    /// step's turn folds them; `None` for any other task and a body step
    /// whose call the walk did not record.
    pub body_call: Option<super::PromptCallInputs>,
    /// A `prompt:` task's provider prediction, as the real run's selector
    /// reads it.
    pub provider: Option<super::providers::ProviderPrediction>,
    /// Availability advisory from the graph walk.
    pub agent_advisory: Option<super::providers::AgentAdvisory>,
    /// Whether the task's target is first read at its turn.
    pub deferred_target: bool,
    /// A `sequence:` task's sequence document and its frontmatter, whose
    /// `agent` its children fall back to; `None` for an inline list.
    pub sequence_document: Option<(PathBuf, Map<String, Value>)>,
    /// The `seq` binding a sequence step's document reads at its turn
    /// (position, neighbors, `run_id`; outputs empty); `None` for a group leg.
    pub seq: Option<Value>,
    /// Refusals established at this occurrence, including checks that did
    /// not stop the walk.
    pub failures: Vec<CheckFailure>,
    /// The call warnings of the task's own sequence or group events
    /// ([`crate::composition::lifecycle::reject_incompatible_calls`]).
    pub warnings: Vec<darkmatter::markdown::compose::ComposeWarning>,
    /// Index in `failures` of the refusal that stopped task admission.
    pub admission_failure: Option<usize>,
    /// The walk reached this container's child list, even if it was empty
    /// or its children had their own failures.
    pub children_reached: bool,
    /// The task, group, catalog, and sequence files this task's own
    /// reference read, in read order: what a verdict on such a file that no
    /// task inside it owns belongs to.
    pub loaded: Vec<LoadedDocument>,
    /// The check's observations with the files written before this task's
    /// turn declared too (an earlier `side_effect:`, an earlier prompt
    /// document's lifecycle events, an earlier group's or nested sequence's
    /// events, the entry events (`initialize`, `start`) of each container
    /// enclosing this task, and the root's `start`), for the checks a real
    /// run makes only at this task's turn: its `with:` binding, inputs,
    /// preview, and the nested body reference walk. Earlier passes keep the
    /// invocation's own observations, since they read before those writes.
    /// `None` when nothing before the turn writes a file. Walk order is run
    /// order, except that a group's legs run together, so a leg reads the
    /// legs before it as possible writes (whether one landed first is the
    /// run's to know), and a looping container's later tasks write before
    /// its earlier ones on the next pass, which is not counted.
    pub turn_writes: Option<darkmatter::markdown::compose::passive::PassiveSession>,
    /// The completion analysis of a prompt occurrence (an explicit prompt
    /// task, the prompt a `task:` file names, or a body step); `None` for
    /// any other task, a nested body step whose call the walk did not record
    /// or whose document is not Markdown, and a prompt whose schema the
    /// walk could not prepare, or when the request did not ask for completion
    /// ([`SequenceCheckRequest::completion`]). Under
    /// [`CompletionCheck::Facts`](super::CompletionCheck::Facts) it is the
    /// occurrence's facts alone, for every prompt occurrence.
    pub completion: Option<super::CheckedCompletion>,
    /// The completion analysis of each Markdown prompt a `prep` or `proxy`
    /// at the top of this task's entry stacks calls with a literal target
    /// (an explicit prompt's own `initialize` and `start`, a nested
    /// sequence's), and of each such call of those targets' own, in run
    /// order; empty when the request asked for no completion. Its findings
    /// are judged in either [`CompletionCheck`](super::CompletionCheck) mode.
    pub handoffs: Vec<super::CheckedCompletion>,
}

impl CheckedTask {
    /// What work this occurrence names, following standalone task files
    /// when they supplied a unique executable.
    pub fn terminal_executable(&self) -> Option<ExecutableField> {
        self.referenced_task.as_ref().map(|(field, _)| *field).or(self.executable)
    }

    /// Whether the task runs inside a lexically established group (a leg,
    /// at any depth below one, whatever file declared the group), so its
    /// document reads `group` at its turn: the graph's own placement for a
    /// `prompt:` task ([`super::PromptReference::in_group`]), else an
    /// enclosing `group:` task.
    pub fn in_group(&self) -> bool {
        self.reference.as_ref().map_or_else(
            || self.site.frames.iter().any(|frame| frame.terminal_executable == Some(ExecutableField::Group)),
            |reference| reference.in_group,
        )
    }
}

/// A data file a task's reference read, and the part of it the task uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedDocument {
    /// The file as resolved.
    pub path: PathBuf,
    /// The authored property of the object the task uses (`groups[1]` for a
    /// catalog entry), or the empty path for a whole file. A sequence data
    /// selection or an unresolved entry has no document-level object.
    pub property: Option<String>,
}

/// The authored bytes and value the check read for one referenced file.
pub struct CheckedSource<'a> {
    /// The parsed data or Markdown frontmatter.
    pub value: &'a Value,
    /// The original text, used to locate authored diagnostic keys.
    pub text: &'a str,
    /// The Markdown parse, when the file authored frontmatter.
    pub markdown: Option<&'a darkmatter::markdown::Markdown>,
    /// The YAML parse before conversion to the sequence value model.
    pub yaml: Option<&'a Arc<serde_yaml_ng::Value>>,
    /// Record offsets admitted by the line-delimited sequence source reader.
    pub json_lines: Option<&'a Arc<[biscuit_file::json_lines::JsonLineRecord]>>,
    /// Authored key order, used in YAML source projection.
    pub orders: &'a darkmatter::markdown::MappingOrders,
}

/// Everything [`check_sequence_tree`] found.
#[derive(Debug)]
pub struct SequenceCheck {
    /// How the root's list reads.
    pub list: RootList,
    /// Failures that belong to the root rather than to one task. An unread
    /// list's blocking failure follows the independent root failures.
    pub root_failures: Vec<CheckFailure>,
    /// Every task reached, in authored order.
    pub tasks: Vec<CheckedTask>,
    /// The inventory of owners' inputs, or why discovery failed.
    pub inventory: Result<SequenceInputInventory, CompositionError>,
    /// Every task, group, catalog, and sequence file the walk read or
    /// attempted to read, in first-read order.
    pub files: Vec<PathBuf>,
    documents: std::collections::HashMap<PathBuf, Arc<super::ReferencedDocument>>,
    /// Each sequence document whose own preparation failed for a reason
    /// other than a missing input (a value its `$schema` refuses): a real run
    /// stops there, after the graph and provider checks and before any task.
    pub owner_failures: Vec<OwnerFailure>,
    /// Every key the walked graph's lifecycle may write before a task
    /// launches, sorted: the graph's own rule
    /// (`Loader::runtime_written_keys`), which also moves a provider
    /// prediction and a `with:` value reading one to launch. A prompt's
    /// preview reads each as known only at launch. Empty when no task list
    /// was walked.
    pub runtime_written: Vec<String>,
    /// [`Self::runtime_written`] less each key only the root's own
    /// `initialize` or `start` writes, sorted. A document the root calls
    /// inherits such a write beneath its own values, so whether its reads
    /// wait for launch depends on what that document holds.
    pub written_beyond_root_entry: Vec<String>,
    /// Each prompt document the walk loaded, by its resolved path, as it
    /// read it: every task composing that prompt is checked against this
    /// one read, never a reread of the file.
    pub prompts: std::collections::HashMap<PathBuf, ResolvedCompositionSource>,
    /// [`CheckedTask::handoffs`] for the root's own `start`, which fires
    /// before the first task.
    pub root_handoffs: Vec<super::CheckedCompletion>,
    /// The walked graph's template candidates, in discovery order: how the
    /// passive walk typed each site's placeholders.
    #[cfg(test)]
    pub(super) template_candidates: Vec<darkmatter::markdown::compose::shell_expansion::template::ShellCandidate>,
}

impl SequenceCheck {
    /// The observed parse of `path`, if the walk loaded it successfully.
    #[must_use]
    pub fn document(&self, path: &Path) -> Option<CheckedSource<'_>> {
        let document = self.documents.get(path)?;
        Some(CheckedSource {
            value: &document.value,
            text: std::str::from_utf8(&document.text).ok()?,
            markdown: document.markdown.as_ref(),
            yaml: document.yaml.as_ref(),
            json_lines: document.json_lines.as_ref(),
            orders: &document.orders,
        })
    }

    /// The sequence-wide required-property barrier: the first occurrence (a
    /// prompt, or a handoff target, [`Self::root_handoffs`] first), in
    /// run order, whose [`CheckedCompletion::decisive`](super::CheckedCompletion::decisive)
    /// analysis refuses, as [`CompositionError::RequiredProperty`]. `None`
    /// leaves every prompt to its own admission check. Warnings are not the
    /// barrier's: each attempt reports its own.
    #[must_use]
    pub fn completion_refusal(&self) -> Option<CompositionError> {
        // A prompt's own check comes before its `start`, a container's
        // entry events before its first child.
        self.root_handoffs.iter()
            .chain(self.tasks.iter().flat_map(|task| task.completion.iter().chain(&task.handoffs)))
            .find_map(|completion| {
                if !completion.decisive {
                    return None;
                }
                let finding = completion.findings.iter().find(|finding| finding.severity == darkmatter::findings::Severity::Error)?;
                Some(CompositionError::RequiredProperty {
                    source_path: completion.document.clone(),
                    finding: Box::new(finding.clone()),
                })
            })
    }
}

/// The walk's record while a [`Loader`] reads in check mode.
pub(super) struct CheckState {
    tasks: Vec<CheckedTask>,
    root_failures: Vec<CheckFailure>,
    frames: Vec<SiteFrame>,
    /// The index in [`Self::tasks`] of each frame's task.
    pub(super) open: Vec<usize>,
    files: Vec<PathBuf>,
    documents: std::collections::HashMap<PathBuf, Arc<super::ReferencedDocument>>,
    /// A whole-document root reference loaded before its list was refused.
    unread_root_owner: Option<ResolvedCompositionSource>,
    memo: ListingMemo,
    pending_finding: Option<darkmatter::findings::reference::UnidentifiedReference>,
    /// Why the reference that failed last names a file the run creates
    /// first ([`CheckFailure::pending`]).
    pending_created: Option<darkmatter::markdown::compose::passive::DeferralReason>,
    launch_dir: Option<PathBuf>,
    /// `root_ordinals[i]` is the authored position of the root plan's step
    /// `i`.
    pub(super) root_ordinals: Vec<usize>,
    /// The root items the plan set aside: position, item, and failure.
    pub(super) root_item_failures: Vec<(usize, Value, CompositionError)>,
    /// For the task at each index of [`Self::tasks`], the read closure of
    /// each evaluated `with:` value that reads the step's state.
    with_scopes: std::collections::HashMap<usize, Vec<(String, super::providers::DependencyScope)>>,
    /// For the task at each index of [`Self::tasks`], the keys the root
    /// writes on entry that the document its `with:` values read decides
    /// itself (`Loader::root_writes_decided`).
    root_writes_decided: std::collections::HashMap<usize, Arc<HashSet<String>>>,
    /// Failed `with:` entries awaiting the graph's runtime-written keys.
    defective_with: Vec<DefectiveWith>,
    /// For the nested body step at each index of [`Self::tasks`], the
    /// inputs its container hands the document it composes.
    body_calls: std::collections::HashMap<usize, super::PromptCallInputs>,
    /// The walk's session with every file the tasks and container events
    /// walked so far write declared ([`CheckedTask::turn_writes`]): a fork
    /// of the walk's own, made at the first such write, so the invocation's
    /// observations never see them.
    pub(super) turn: Option<darkmatter::markdown::compose::passive::PassiveSession>,
    /// How many of the graph's resolved-byte commands and template
    /// candidates have been judged against the built-in blacklist and
    /// attributed to a task or the root ([`Loader::judge_blacklist`]).
    shell_judged: (usize, usize),
    /// The files and pointers of the container events whose warnings are
    /// recorded: a container reached twice reports them once.
    warned_containers: HashSet<(PathBuf, String)>,
}

/// Where a task sits relative to the walk's innermost frame.
#[derive(Debug, Clone, Copy)]
pub(super) enum Slot {
    /// Root step at this authored position.
    Root(usize),
    /// Child at this authored position of the innermost nested sequence.
    SequenceChild(usize),
    /// Leg at this position of the innermost group.
    Leg(usize),
}

/// What a check site records about the task it is about to read.
pub(super) struct SiteSeed<'s> {
    pub(super) slot: Slot,
    pub(super) name: String,
    pub(super) file: &'s Path,
    pub(super) property: String,
    pub(super) item: &'s Value,
    pub(super) executable: Option<ExecutableField>,
    pub(super) seq: Option<Value>,
    /// Where a selected data row was written ([`TaskSite::row`]).
    pub(super) row: Option<(PathBuf, String)>,
    pub(super) data_source: Option<&'s super::super::model::SequenceSource>,
    /// The cursor and original ordinal of a row in an authored sequence list.
    pub(super) authored_list: Option<(&'s super::AuthoredOrder, usize)>,
}

impl SiteSeed<'_> {
    fn template_source(&self) -> Option<(Vec<YamlPathSegment>, Vec<String>)> {
        use simplified_schema::validation::JsonPointer;

        let (list, index) = self.authored_list?;
        self.item.as_object()?;
        let owner = list.parent()?;
        // A default can supply a nested list too. Only use this cursor if
        // the containing object actually wrote the list we walked.
        if !owner.key_order()?.iter().any(|key| key == "sequence") {
            return None;
        }
        let template = owner.child(super::super::declarations::TEMPLATE_KEY);
        let row = list.at(index);
        let authored = row.key_order().unwrap_or_default();
        let keys: Vec<_> = template.key_order()?.iter()
            .filter(|key| !authored.contains(key))
            .cloned()
            .collect();
        let path = JsonPointer::parse(template.pointer()).segments().iter()
            .map(|segment| segment.parse().map_or_else(|_| YamlPathSegment::Key(segment.clone()), YamlPathSegment::Index))
            .collect();
        (!keys.is_empty()).then_some((path, keys))
    }
}

impl CheckState {
    fn new(launch_dir: Option<&Path>) -> Self {
        Self {
            tasks: Vec::new(),
            root_failures: Vec::new(),
            frames: Vec::new(),
            open: Vec::new(),
            files: Vec::new(),
            documents: std::collections::HashMap::new(),
            unread_root_owner: None,
            memo: ListingMemo::new(),
            pending_finding: None,
            pending_created: None,
            launch_dir: launch_dir.map(Path::to_path_buf),
            root_ordinals: Vec::new(),
            root_item_failures: Vec::new(),
            with_scopes: std::collections::HashMap::new(),
            root_writes_decided: std::collections::HashMap::new(),
            defective_with: Vec::new(),
            body_calls: std::collections::HashMap::new(),
            turn: None,
            shell_judged: (0, 0),
            warned_containers: HashSet::new(),
        }
    }

    fn identity(&self, slot: Slot) -> TaskIdentity {
        match (slot, self.frames.last()) {
            (Slot::Root(index), _) | (Slot::SequenceChild(index) | Slot::Leg(index), None) => TaskIdentity::root(index),
            (Slot::SequenceChild(index), Some(frame)) => frame.identity.sequence_child(index),
            (Slot::Leg(index), Some(frame)) => frame.identity.group_leg(index),
        }
    }

    fn failure(&mut self, error: CompositionError) -> CheckFailure {
        CheckFailure { error, finding: self.pending_finding.take(), pending: self.pending_created.take() }
    }

    pub(super) fn recover_markdown_owner(
        &mut self,
        source: &ResolvedCompositionSource,
        setters: &Map<String, Value>,
        options: &SequenceSourceOptions<'_>,
    ) -> Option<(SequencePlan, super::RecoveredItems)> {
        let mut local = CheckState::new(self.launch_dir.as_deref());
        let (_, plan) = root_plan(source, setters, options, &mut local, || {});
        for path in local.files {
            self.note_file(&path);
        }
        self.documents.extend(local.documents);
        if let Some(&slot) = self.open.last() {
            self.tasks[slot].failures.extend(local.root_failures);
        }
        plan.map(|(plan, ordinals, failures)| (plan, (ordinals, failures)))
    }

    pub(super) fn note_container_warnings(
        &mut self, path: &Path, pointer: &str, warnings: Vec<darkmatter::markdown::compose::ComposeWarning>,
    ) {
        if !warnings.is_empty()
            && let Some(&slot) = self.open.last()
            && self.warned_containers.insert((path.to_path_buf(), pointer.to_string()))
        {
            self.tasks[slot].warnings.extend(crate::diagnostics::user_events::attributed_warnings(warnings));
        }
    }

    fn note_file(&mut self, path: &Path) {
        if !self.files.iter().any(|file| file == path) {
            self.files.push(path.to_path_buf());
        }
    }

    fn note_document(&mut self, path: &Path, document: &Arc<super::ReferencedDocument>) {
        self.documents.entry(path.to_path_buf()).or_insert_with(|| Arc::clone(document));
    }

    fn inline_parent(&self, seed: &SiteSeed<'_>) -> Option<&CheckedTask> {
        let task = &self.tasks[*self.open.last()?];
        seed.property.strip_prefix(&task.site.property)?.strip_prefix('.')?;
        (task.site.file == seed.file).then_some(task)
    }

    fn enclosing_data_row(&self, seed: &SiteSeed<'_>) -> Option<((PathBuf, String), Vec<YamlPathSegment>)> {
        let parent = self.inline_parent(seed)?;
        let (field, index) = match seed.slot {
            Slot::SequenceChild(index) => ("sequence", index),
            Slot::Leg(index) => ("group", index),
            Slot::Root(_) => return None,
        };
        let (mut pointer, authored) = if let Some((path, supplied)) = &parent.template_source
            && supplied.iter().any(|key| key == field)
        {
            (path.clone(), field)
        } else {
            let authored = match &parent.data_operator {
                Some(operator) => operator.source_field(field)?,
                None => field,
            };
            (parent.site.row_pointer.clone()?, authored)
        };
        pointer.push(YamlPathSegment::Key(authored.into()));
        if matches!(seed.slot, Slot::Leg(_)) {
            pointer.push(YamlPathSegment::Key("tasks".into()));
        }
        pointer.push(YamlPathSegment::Index(index));
        let path = parent.site.authored().0;
        Some(((path.to_path_buf(), TaskSite::display_property(&pointer)), pointer))
    }

    fn computed_list(&self, seed: &SiteSeed<'_>) -> Option<(PathBuf, String)> {
        if matches!(seed.data_source, Some(SequenceSource::Expression)) {
            let (declaration, _) = seed.property.rsplit_once('[')?;
            return Some((seed.file.to_path_buf(), declaration.to_owned()));
        }
        let parent = &self.inline_parent(seed)?.site;
        if parent.row_pointer.is_some() {
            return None;
        }
        parent.row.clone()
    }

    /// An operator can move a container without rewriting the template the
    /// container declares. Its admitted data still identifies the template
    /// keys that were absent from this child's original object.
    fn selected_template_source(
        &self, file: &Path, row: &[YamlPathSegment],
    ) -> Option<(Vec<YamlPathSegment>, Vec<String>)> {
        let [owner @ .., YamlPathSegment::Key(_), YamlPathSegment::Index(_)] = row else { return None };
        let parent = &self.tasks[*self.open.last()?];
        let mut path = owner.to_vec();
        let key = super::super::declarations::TEMPLATE_KEY;
        let authored = match &parent.data_operator {
            Some(operator) => operator.source_field(key)?,
            None => key,
        };
        path.push(YamlPathSegment::Key(authored.into()));
        let document = &self.documents.get(file)?.value;
        let read = |path: &[YamlPathSegment]| {
            path.iter().try_fold(document, |value, segment| match segment {
                YamlPathSegment::Key(key) => value.get(key),
                YamlPathSegment::Index(index) => value.get(*index),
            })
        };
        let original = read(row)?.as_object()?;
        let template = read(&path)?.as_object()?;
        let keys: Vec<_> = template.keys().filter(|key| !original.contains_key(*key)).cloned().collect();
        (!keys.is_empty()).then_some((path, keys))
    }

    fn push(&mut self, mut seed: SiteSeed<'_>) -> usize {
        use super::super::model::SequenceSource;
        let selected_row = seed.row.is_some();
        let mut data_operator = None;
        let (row, row_pointer) = if let Some(row) = seed.row.take() {
            let index = match seed.slot {
                Slot::Root(index) | Slot::SequenceChild(index) | Slot::Leg(index) => index,
            };
            let mut pointer = match seed.data_source {
                Some(SequenceSource::DataFile { list, operator, .. }) => {
                    data_operator = operator.clone();
                    if list.is_empty() { Vec::new() } else { list.split('.').map(|key| YamlPathSegment::Key(key.into())).collect() }
                }
                _ => Vec::new(),
            };
            pointer.push(YamlPathSegment::Index(index));
            (Some(row), Some(pointer))
        } else if let Some((row, pointer)) = self.enclosing_data_row(&seed) {
            (Some(row), Some(pointer))
        } else {
            (self.computed_list(&seed), None)
        };
        let template_source = match (&row, &row_pointer) {
            (Some((file, _)), Some(pointer)) if !selected_row && matches!(seed.slot, Slot::SequenceChild(_)) => {
                self.selected_template_source(file, pointer)
            }
            (None, _) => seed.template_source(),
            _ => None,
        };
        let site = TaskSite {
            identity: self.identity(seed.slot),
            name: seed.name,
            file: seed.file.to_path_buf(),
            property: seed.property,
            frames: self.frames.clone(),
            row,
            row_pointer,
        };
        self.tasks.push(CheckedTask {
            site,
            item: seed.item.clone(),
            template_source,
            data_operator,
            selected_row,
            executable: seed.executable,
            referenced_task: None,
            prompt: None,
            prompt_mode: None,
            declared_operation: None,
            with: Map::new(),
            with_evaluated: Map::new(),
            with_late: Vec::new(),
            reference: None,
            body_call: None,
            provider: None,
            agent_advisory: None,
            deferred_target: false,
            sequence_document: None,
            seq: seed.seq,
            failures: Vec::new(),
            warnings: Vec::new(),
            admission_failure: None,
            children_reached: false,
            loaded: Vec::new(),
            // A copy: what a later task writes is not this one's.
            turn_writes: self.turn.as_ref().map(darkmatter::markdown::compose::passive::PassiveSession::forking_declarations),
            completion: None,
            handoffs: Vec::new(),
        });
        self.tasks.len() - 1
    }
}

impl Loader<'_> {
    /// Whether this walk records failures instead of returning them.
    pub(super) fn checking(&self) -> bool {
        self.check.is_some()
    }

    /// In check mode, records the open task's evaluated and late `with:`
    /// values.
    ///
    /// Each evaluated value that reads the step's state keeps what it read
    /// (its closure over the step view), so one that reaches a key the run
    /// writes before the task's turn moves to [`CheckedTask::with_late`] once
    /// the whole graph is known.
    ///
    /// `turn_late` names the evaluated values that read a file an earlier
    /// task writes ([`CheckedTask::turn_writes`]): the reference keeps them,
    /// as the real run's approval reads them before that task, but the
    /// task's turn reads them only once it is written.
    pub(super) fn note_prepared_with(
        &mut self,
        with: &Map<String, Value>,
        reference: &super::PromptReference,
        late: &[String],
        turn_late: &[String],
    ) {
        let mut evaluated = reference.with.clone();
        evaluated.retain(|key, _| !turn_late.contains(key));
        let mut late = late.to_vec();
        late.extend(turn_late.iter().cloned());
        late.sort();
        late.dedup();
        let evaluated = &evaluated;
        let Some(check) = self.check.as_ref() else { return };
        let Some(&slot) = check.open.last() else { return };
        let scopes: Vec<(String, super::providers::DependencyScope)> = evaluated
            .keys()
            .filter_map(|key| {
                let value = with.get(key).filter(|value| super::providers::reads_expression(value))?;
                Some((key.clone(), super::providers::with_value_scope(key, value, &self.step_authored, &self.step_frontmatter, None)))
            })
            .collect();
        let check = self.check.as_mut().expect("checked above");
        check.tasks[slot].with_evaluated = evaluated.clone();
        check.tasks[slot].with_late = late;
        check.tasks[slot].reference = Some(reference.clone());
        check.with_scopes.insert(slot, scopes);
        check.root_writes_decided.insert(slot, Arc::clone(&self.root_writes_decided));
    }

    pub(super) fn note_prompt_call_inputs(&mut self, call: super::PromptCallInputs) {
        let Some(check) = self.check.as_mut() else { return };
        let Some(slot) = check.open.last().copied() else { return };
        if let Some(reference) = &mut check.tasks[slot].reference {
            reference.call = Some(call);
        }
    }

    /// In check mode, records the open task's `with:` entries that failed
    /// with an expression defect ([`fails_whatever_it_reads`]), each with its
    /// typed cause. Once the whole graph is known, one whose value reads nothing
    /// the run writes or captures at the task's turn is reported as the
    /// failure the task's turn raises.
    pub(super) fn note_defective_with(&mut self, with: &Map<String, Value>, defective: Vec<(String, crate::composition::lifecycle_context::LifecycleCause)>) {
        let Some(check) = self.check.as_ref() else { return };
        let Some(&slot) = check.open.last() else { return };
        let defective: Vec<DefectiveWith> = defective
            .into_iter()
            .filter_map(|(key, cause)| {
                let value = with.get(&key)?;
                let scope = super::providers::with_value_scope(&key, value, &self.step_authored, &self.step_frontmatter, None);
                // `env` and `ctx` are captured again at the task's turn.
                let captured = DeferredShellRoots::new(["env", "ctx"]);
                derived_deferred_keys(std::iter::once((&key, value)), &captured, &HashSet::new())
                    .is_empty()
                    .then_some(DefectiveWith { slot, key, cause, scope })
            })
            .collect();
        self.check.as_mut().expect("checked above").defective_with.extend(defective);
    }

    /// In check mode, declares on [`CheckState::turn`] each file `task`
    /// writes when it runs, for the tasks walked after it: a
    /// `side_effect:`'s, every lifecycle event's of a `prompt:` task's
    /// document, and a group's or nested sequence's completion events
    /// ([`CONTAINER_COMPLETION`]; its entry events were declared before its
    /// children, [`Self::note_container_entry_writes`]). Only declared files
    /// are: a `shell:` task, or a stack's command, `edit`, `prep`, or
    /// `proxy`, writes what no declaration names, and the completion walk
    /// counts it as an unknown writer for everything after it instead
    /// ([`super::completion`]), so no later prompt is refused before its
    /// turn reads the file as it then is.
    fn note_task_writes(&mut self, task: &super::PreflightTask) {
        use crate::composition::lifecycle::{LifecycleSignal, parse_lifecycle_config, parse_single_action};
        let (created, source) = match &task.action {
            super::PreflightAction::SideEffect { action, .. } => {
                let Ok(action) = parse_single_action(LifecycleSignal::Start, action, &task.origin_path, "side_effect") else { return };
                (darkmatter::lifecycle::created_files(&[darkmatter::lifecycle::actions::LifecycleNode::Action(action)]), task.origin_path.clone())
            }
            super::PreflightAction::Prompt { path, .. } => {
                let Some(document) = self.graph.prompt_document(path) else { return };
                let frontmatter = crate::composition::prepare::frontmatter_to_value(document.markdown.frontmatter());
                let Ok(config) = parse_lifecycle_config(&frontmatter, path) else { return };
                (stack_writes(&config, &LifecycleSignal::ALL), path.clone())
            }
            super::PreflightAction::Group(group) => (stack_writes(&group.lifecycle, &CONTAINER_COMPLETION), group.origin_path.clone()),
            super::PreflightAction::Sequence(sequence) => {
                (stack_writes(&sequence.lifecycle, &CONTAINER_COMPLETION), sequence.origin_path.clone())
            }
            super::PreflightAction::Shell { .. } | super::PreflightAction::Deferred(_) => return,
        };
        self.declare_turn_writes(&created, &source);
    }

    /// In check mode, declares on [`CheckState::turn`] each file a
    /// container's `signals` events (authored in `origin`) write, before its
    /// children are walked: a group's or nested sequence's entry events
    /// ([`CONTAINER_ENTRY`]) reach every child and every later task, and
    /// the root's `start` reaches every task. The root's `initialize` is the
    /// invocation's own observation, declared before any read.
    pub(super) fn note_container_entry_writes(
        &mut self, lifecycle: &crate::composition::LifecycleConfig, signals: &[crate::composition::lifecycle::LifecycleSignal], origin: &Path,
    ) {
        if !self.checking() {
            return;
        }
        self.declare_turn_writes(&stack_writes(lifecycle, signals), origin);
    }

    fn declare_turn_writes(&mut self, created: &[darkmatter::lifecycle::CreatedFile], source: &Path) {
        if created.is_empty() || !self.checking() {
            return;
        }
        let Some(context) = self.source_context_for(source) else { return };
        let context = context.file_resolution_context();
        let Ok(mutation_root) = crate::invocation_context::lifecycle_mutation_root(self.invocation, context) else { return };
        let Some(check) = self.check.as_mut() else { return };
        if check.turn.is_none() {
            check.turn = crate::composition::passive_scope::current().map(|walk| walk.forking_declarations());
        }
        let Some(turn) = &check.turn else { return };
        crate::composition::initializer_writes::declare_writes(turn, created, source, context, mutation_root);
    }

    /// In check mode, record `error` as the root's and continue; otherwise
    /// return it.
    pub(super) fn recover_root(&mut self, result: Result<(), CompositionError>) -> Result<(), CompositionError> {
        match (result, self.check.as_mut()) {
            (Err(error), Some(check)) => {
                let failure = check.failure(error);
                check.root_failures.push(failure);
                Ok(())
            }
            (result, _) => result,
        }
    }

    /// Note a reference `raw` (authored in `origin` as `field`) that failed
    /// to resolve, so the failure the walk records next carries its finding.
    pub(super) fn note_unresolved_reference(&mut self, raw: &str, origin: &Path, field: ExecutableField) {
        let resolution = self.source_context_for(origin)
            .map_or_else(|| self.file_resolution_context.clone(), |context| context.file_resolution_context().clone());
        let Some(check) = self.check.as_mut() else { return };
        // A file the run creates before reading it is not missing: the task
        // is not checked.
        if let Some(reason) = super::super::source::created_reference(raw, origin, &resolution) {
            check.pending_finding = None;
            check.pending_created = Some(reason);
            return;
        }
        let launch_dir = check.launch_dir.clone();
        let construct = DocumentConstruct { host: field.construct(), launch_dir: launch_dir.as_deref() };
        check.pending_finding =
            super::super::source::reference_finding(raw, origin, &resolution, construct, &mut check.memo);
    }

    /// Note that the reference resolved last names a file the run's
    /// initializer changes first, so the failure the walk records next is
    /// not checked.
    pub(super) fn note_changed_reference(&mut self, reason: darkmatter::markdown::compose::passive::DeferralReason) {
        let Some(check) = self.check.as_mut() else { return };
        check.pending_finding = None;
        check.pending_created = Some(reason);
    }

    pub(super) fn note_deferred_target(&mut self, origin: &Path, property: &str, raw: &str) {
        use darkmatter::markdown::compose::passive::DeferralReason;
        let Some(check) = self.check.as_mut() else { return };
        let Some(slot) = check.open.last().copied() else { return };
        check.tasks[slot].failures.push(CheckFailure {
            error: CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TargetResolvedAtTurn), "task target is resolved at its turn", crate::composition::SequenceSite::at(origin, property)),
            finding: None,
            pending: Some(DeferralReason::DependsOn { name: raw.into() }),
        });
    }

    /// In check mode, record `error` at the task being read and continue;
    /// otherwise (or outside every task) return it.
    pub(super) fn recover_in_task(&mut self, result: Result<(), CompositionError>) -> Result<(), CompositionError> {
        match (result, self.check.as_mut()) {
            (Err(error), Some(check)) if !check.open.is_empty() => {
                let slot = *check.open.last().expect("checked above");
                let failure = check.failure(error);
                check.tasks[slot].failures.push(failure);
                Ok(())
            }
            (result, _) => result,
        }
    }

    /// Keep checking a refused container's children without registering
    /// their write-back targets. The task boundary restores eligibility.
    pub(super) fn recover_container_events(&mut self, result: Result<(), CompositionError>) -> Result<(), CompositionError> {
        if result.is_err() && self.checking() {
            self.write_back_suppressed = true;
        }
        self.recover_in_task(result)
    }

    /// Preserve the terminal task file's placement even when a later check of
    /// its prompt, group, or command fails.
    pub(super) fn note_referenced_task(&mut self, field: ExecutableField, path: &Path) {
        if field != ExecutableField::Task
            && let Some(check) = self.check.as_mut()
            && let Some(slot) = check.open.last().copied()
        {
            check.tasks[slot].referenced_task = Some((field, path.to_path_buf()));
            check.frames.last_mut().expect("an open task has a frame").terminal_executable = Some(field);
        }
    }

    pub(super) fn note_declared_operation(&mut self, operation: &str) {
        if let Some(check) = self.check.as_mut()
            && let Some(slot) = check.open.last().copied()
        {
            check.tasks[slot].declared_operation = Some(operation.to_string());
        }
    }

    pub(super) fn note_container_children(&mut self) {
        if let Some(check) = self.check.as_mut()
            && let Some(slot) = check.open.last().copied()
        {
            check.tasks[slot].children_reached = true;
        }
    }

    /// In check mode, note that the walk read the data file `path`, for the
    /// open task when there is one.
    pub(super) fn note_loaded_file(&mut self, path: &Path) {
        let Some(check) = self.check.as_mut() else { return };
        check.note_file(path);
        if let Some(&slot) = check.open.last() {
            check.tasks[slot].loaded.push(LoadedDocument {
                path: path.to_path_buf(), property: Some(String::new()),
            });
        }
    }

    pub(super) fn note_observed_document(&mut self, path: &Path, document: &Arc<super::ReferencedDocument>) {
        if let Some(check) = &mut self.check {
            check.note_document(path, document);
        }
    }

    /// In check mode, narrow the open task's last read of `path` to the
    /// object it reached, if it reached one.
    pub(super) fn note_loaded_part(&mut self, path: &Path, property: Option<String>) {
        let Some(check) = self.check.as_mut() else { return };
        let Some(&slot) = check.open.last() else { return };
        if let Some(loaded) = check.tasks[slot].loaded.iter_mut().rev().find(|loaded| loaded.path == path) {
            loaded.property = property;
        }
    }

    /// In check mode, the authored position of root plan step `index`.
    pub(super) fn root_ordinal(&self, index: usize) -> usize {
        self.check.as_ref().and_then(|check| check.root_ordinals.get(index).copied()).unwrap_or(index)
    }

    /// In check mode, record the root items the plan set aside, located in
    /// `origin` (and, for a data selection, at their rows of `source`).
    pub(super) fn record_root_item_failures(&mut self, origin: &Path, plan: &SequencePlan) {
        let Some(check) = self.check.as_mut() else { return };
        for (index, item, error) in std::mem::take(&mut check.root_item_failures) {
            let seed = SiteSeed {
                slot: Slot::Root(index), name: item_name(&item, index), file: origin,
                property: format!("sequence[{index}]"), item: &item, executable: item_executable(&item),
                seq: None, row: plan.source.data_row(index), data_source: Some(&plan.source),
                authored_list: (!plan.source.is_dynamic()).then_some((&plan.authored, index)),
            };
            self.record_item_failure(seed, error);
        }
    }

    /// Record an item that failed before it became a task.
    pub(super) fn record_item_failure(&mut self, seed: SiteSeed<'_>, error: CompositionError) {
        let Some(check) = self.check.as_mut() else { return };
        check.pending_finding = None;
        check.pending_created = None;
        let identity = check.identity(seed.slot);
        let slot = match check.tasks.last() {
            Some(task) if task.site.identity == identity && task.admission_failure.is_some() => check.tasks.len() - 1,
            _ => check.push(seed),
        };
        let failure = check.failure(error);
        let task = &mut check.tasks[slot];
        task.admission_failure = Some(0);
        if failure.error.sequence_state_finding().is_some_and(|identity| {
            task.failures.iter().any(|prior| prior.error.sequence_state_finding().as_ref() == Some(&identity))
        }) {
            return;
        }
        task.failures.push(failure);
    }

    /// Judge every graph command discovered since the last call against the
    /// built-in blacklist, the refusal a real run's approval makes before it
    /// asks anything, and record each refusal at the task at `slot`, or at
    /// the root. A command is the innermost task's that was open when the
    /// walk discovered it: a container's events are the container's, a
    /// root event's the root's.
    pub(super) fn judge_blacklist(&mut self, slot: Option<usize>) {
        let Some(check) = self.check.as_mut() else { return };
        let (commands, candidates) = check.shell_judged;
        let refusals = crate::composition::preflight::graph_blacklist_refusals(
            &self.graph.shell_commands[commands..],
            &self.graph.template_candidates[candidates..],
        );
        check.shell_judged = (self.graph.shell_commands.len(), self.graph.template_candidates.len());
        for error in refusals {
            let failure = CheckFailure { error, finding: None, pending: None };
            match slot {
                Some(slot) => check.tasks[slot].failures.push(failure),
                None => check.root_failures.push(failure),
            }
        }
    }

    pub(super) fn record_preflight_failure(&mut self, slot: Option<usize>, error: CompositionError) -> Result<(), CompositionError> {
        let Some(check) = self.check.as_mut() else { return Err(error) };
        let failure = CheckFailure { error, finding: None, pending: None };
        match slot {
            Some(slot) => check.tasks[slot].failures.push(failure),
            None => check.root_failures.push(failure),
        }
        Ok(())
    }

    /// Run one task at its admission boundary. The strict walk stops on
    /// failure. A recovering walk sets aside a failed task and keeps its
    /// siblings reachable, and a check also records the failure's trail.
    pub(super) fn check_task(
        &mut self,
        seed: SiteSeed<'_>,
        run: impl FnOnce(&mut Self) -> Result<Option<PreflightTask>, CompositionError>,
    ) -> Result<Option<PreflightTask>, CompositionError> {
        if !self.recovering_rows() {
            return run(self);
        }
        let Some(check) = self.check.as_ref() else {
            let depth = self.ancestry.len();
            let task = run(self);
            self.ancestry.truncate(depth);
            self.guard_override = None;
            return Ok(task.unwrap_or(None));
        };
        // What the walk found before this task is the enclosing task's.
        let enclosing = check.open.last().copied();
        self.judge_blacklist(enclosing);
        let check = self.check.as_mut().expect("check mode, tested above");
        check.pending_finding = None;
        check.pending_created = None;
        let slot = check.push(seed);
        let frame = {
            let site = &check.tasks[slot].site;
            let (file, property) = site.authored();
            SiteFrame {
                identity: site.identity.clone(),
                executable: check.tasks[slot].executable,
                terminal_executable: check.tasks[slot].executable,
                name: site.name.clone(),
                property: property.to_owned(),
                file: file.to_path_buf(),
            }
        };
        check.frames.push(frame);
        check.open.push(slot);
        let depth = self.ancestry.len();
        let was_suppressed = self.write_back_suppressed;
        let result = run(self);
        let refused_container = self.write_back_suppressed && !was_suppressed;
        self.write_back_suppressed = was_suppressed;
        // A failure that returned between entering a file and leaving it
        // would otherwise leave the file on the chain, and the next task
        // referencing it would read as a cycle.
        self.ancestry.truncate(depth);
        self.guard_override = None;
        if let Ok(Some(task)) = &result {
            self.note_task_writes(task);
        }
        self.judge_blacklist(Some(slot));
        let check = self.check.as_mut().expect("check mode does not change during a walk");
        check.frames.pop();
        check.open.pop();
        match result {
            Ok(task) => {
                if let Some(task) = &task {
                    let record = &mut check.tasks[slot];
                    match &task.action {
                        PreflightAction::Prompt { path, .. } => record.prompt = Some(path.clone()),
                        PreflightAction::Sequence(sequence) => {
                            record.sequence_document = sequence.frontmatter.clone()
                                .map(|frontmatter| (sequence.origin_path.clone(), frontmatter));
                        }
                        _ => {}
                    }
                    record.provider = task.provider.clone();
                    record.agent_advisory = task.agent_advisory;
                    record.deferred_target = matches!(task.action, PreflightAction::Deferred(_));
                    record.with = task.with.clone();
                }
                Ok(if refused_container { None } else { task })
            }
            Err(error) => {
                let failure = check.failure(error);
                let task = &mut check.tasks[slot];
                task.admission_failure = Some(task.failures.len());
                task.failures.push(failure);
                Ok(None)
            }
        }
    }

    /// Record the inputs the open nested body step's container hands the
    /// document it composes.
    pub(super) fn record_body_call(&mut self, layers: &crate::composition::CallerInputLayers) {
        if let Some(check) = &mut self.check && let Some(&slot) = check.open.last() {
            check.body_calls.insert(slot, layers.into());
        }
    }

    pub(super) fn record_body_provider(
        &mut self, provider: super::providers::ProviderPrediction,
        advisory: Option<super::providers::AgentAdvisory>,
        path: &Path, layers: &crate::composition::CallerInputLayers, placement: super::Placement,
    ) {
        if let Some(check) = &mut self.check && let Some(slot) = check.open.last() {
            let task = &mut check.tasks[*slot];
            task.provider = Some(provider);
            task.agent_advisory = advisory;
            task.reference = Some(super::PromptReference {
                in_group: placement.in_group, path: path.to_path_buf(), position: placement.position,
                with: Map::new(), with_origin: path.to_path_buf(), deferred_with: Vec::new(),
                call: Some(layers.into()),
            });
        }
    }
}

/// The display name of an authored item at `index`: its `name`, else
/// `step-<n>`.
pub(super) fn item_name(item: &Value, index: usize) -> String {
    match item {
        Value::String(name) if !name.trim().is_empty() => name.clone(),
        Value::Object(map) => map.get("name").and_then(Value::as_str).filter(|name| !name.trim().is_empty())
            .map_or_else(|| format!("step-{}", index + 1), str::to_string),
        _ => format!("step-{}", index + 1),
    }
}

/// The executable an authored item declares, when it names exactly one.
pub(super) fn item_executable(item: &Value) -> Option<ExecutableField> {
    object_executable(item.as_object()?)
}

pub(super) fn object_executable(map: &Map<String, Value>) -> Option<ExecutableField> {
    let mut fields = map.keys().filter_map(|key| ExecutableField::from_key(key));
    let field = fields.next()?;
    fields.next().is_none().then_some(field)
}

/// A container's events that fire before its children: a child's turn and
/// every later task's read their writes.
pub(super) const CONTAINER_ENTRY: [crate::composition::lifecycle::LifecycleSignal; 2] =
    [crate::composition::lifecycle::LifecycleSignal::Initialize, crate::composition::lifecycle::LifecycleSignal::Start];

/// A container's events that may fire once its children are done (its
/// outcome, its `loop` gate, `cancelled`, `finalize`): only the tasks after
/// it read their writes. Like a prompt document's events, each counts as a
/// possible write whichever outcome the run takes.
const CONTAINER_COMPLETION: [crate::composition::lifecycle::LifecycleSignal; 6] = {
    use crate::composition::lifecycle::LifecycleSignal;
    [LifecycleSignal::Success, LifecycleSignal::Blocked, LifecycleSignal::Failure, LifecycleSignal::Finalize, LifecycleSignal::Loop, LifecycleSignal::Cancelled]
};

/// The files `lifecycle`'s `signals` stacks write.
fn stack_writes(
    lifecycle: &crate::composition::LifecycleConfig, signals: &[crate::composition::lifecycle::LifecycleSignal],
) -> Vec<darkmatter::lifecycle::CreatedFile> {
    signals.iter().flat_map(|signal| darkmatter::lifecycle::created_files(lifecycle.stack(*signal))).collect()
}

/// Read the sequence `request.source` as its real run's preflight does,
/// recording every failure at the task it belongs to instead of stopping.
///
/// Nothing runs: no lifecycle event, command, provider, approval, or
/// effectful expression function. A `$( … )` list is not expanded
/// ([`RootList::Command`]), and a `{{ … }}` list that calls such a function
/// is not decided ([`RootList::Deferred`]).
#[must_use]
pub fn check_sequence_tree(request: SequenceCheckRequest<'_>) -> SequenceCheck {
    let SequenceCheckRequest { source, compose_context, invocation, source_context, caller_layers, launch_dir, session, completion, root_initialize_ran } = request;
    // Every evaluator the walk reaches builds its expression context under
    // this session, so an effectful function is refused, not called.
    let request_needs_initializer_observations = session.is_none();
    let session = session.map_or_else(
        darkmatter::markdown::compose::passive::PassiveSession::new,
        darkmatter::markdown::compose::passive::PassiveSession::sharing_observations,
    );
    let _passive = crate::composition::passive_scope::enter(session.clone());
    let mut state = CheckState::new(launch_dir);
    let fail = |state: &mut CheckState, error: CompositionError| {
        let failure = state.failure(error);
        state.root_failures.push(failure);
    };

    if let Err(error) = super::reject_non_sequence_kind(source) {
        fail(&mut state, error);
        return finish(state, RootList::Unread, Err(no_discovery(&source.resolved_path)), &|path| root_text(source, path));
    }
    let resolution = source_context.file_resolution_context();
    let mut initialize_writes = HashSet::new();
    // The root's `initialize` rewrites keys of the root known only when it
    // runs: every value of the root may change.
    let mut initialize_unknown = false;
    if source.markdown.frontmatter().as_map().contains_key("initialize")
        && let Ok(lifecycle) = crate::composition::parse_lifecycle_config(
            &crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter()), &source.resolved_path,
        )
    {
        let initialize = lifecycle.stack(crate::composition::LifecycleSignal::Initialize);
        super::providers::collect_written_keys(initialize, &mut initialize_writes);
        if let Ok(mutation_root) = crate::invocation_context::lifecycle_mutation_root(Some(invocation), resolution) {
            let created = darkmatter::lifecycle::created_files(initialize);
            let rewrites = crate::composition::initializer_writes::writes_to_document(
                &created, &source.resolved_path, resolution, mutation_root,
            );
            initialize_unknown = rewrites.unknown_keys;
            if request_needs_initializer_observations {
                crate::composition::initializer_writes::declare_writes(
                    &session, &created, &source.resolved_path, resolution, mutation_root,
                );
                initialize_writes.extend(rewrites.keys);
            }
        }
    }
    let mut options = SequenceSourceOptions::new(resolution).with_compose_context(&compose_context).with_invocation(invocation);
    if let Some(layers) = caller_layers {
        options = options.with_caller_layers(layers);
    }
    let setters = caller_layers.and_then(|layers| layers.set_overrides.as_ref())
        .and_then(Value::as_object).cloned().unwrap_or_default();
    let path = &source.resolved_path;
    for key in setters.keys() {
        if let Err(error) = super::super::declarations::reject_declaration_write(key, path, "a setter") {
            fail(&mut state, error);
        }
    }
    let authored = crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter());
    let mut effective = authored.as_object().expect("frontmatter is an object").clone();
    effective.extend(setters.clone());
    let document = AuthoredDocument {
        frontmatter: &authored,
        body: source.markdown.content(),
        body_line_offset: source.markdown.frontmatter_line_count(),
    };
    for error in root_authoring_failures(path, document, &Value::Object(effective), None) {
        fail(&mut state, error);
    }
    let defer_initialize_writes = || {
        for name in &initialize_writes {
            session.defer_written(name, darkmatter::markdown::compose::passive::DeferralReason::WrittenAtLaunch { name: name.clone() });
        }
    };
    let (list, recovered) = root_plan(source, &setters, &options, &mut state, defer_initialize_writes);

    // Discovery prepares every owner passively, and its parses are reused by
    // the walk. A failed discovery leaves only the inputs unchecked: the walk
    // reports the failure at its task.
    // Discovery and the walk read each prompt once between them.
    let prompt_memo = super::PromptMemo::default();
    let mut discovery = InputDiscoveryOptions::new(resolution, &compose_context)
        .with_invocation(invocation, source_context)
        .leaving_verdicts()
        .recovering()
        .with_prompt_memo(&prompt_memo);
    if let Some(layers) = caller_layers {
        discovery = discovery.with_caller_layers(layers);
    }
    let root_discovery = match list {
        RootList::Read => RootDiscovery::Walk,
        _ => RootDiscovery::OwnersOnly(state.unread_root_owner.as_ref()),
    };
    let mut inventory = discover_inputs(source, discovery, root_discovery);
    // A missing input has no value until the real run asks for it, and then
    // every owner and task reads the answer. Discovery runs again with each
    // one unavailable, so a value derived from it (an owner's
    // `plan: "{{ spec }}-plan"`, a `with:` reading that) is left as written
    // rather than computed from nothing; the missing entries are the same.
    let missing: Vec<String> = match &inventory {
        Ok(found) => found
            .owners
            .iter()
            .filter_map(|owner| owner.missing.as_ref())
            .flat_map(|entry| entry.missing.iter().map(|property| property.name.clone()))
            .collect(),
        Err(_) => Vec::new(),
    };
    if !missing.is_empty() {
        for name in missing {
            session.defer_absent(&name, darkmatter::markdown::compose::passive::DeferralReason::MissingInput { name: name.clone() });
        }
        inventory = discover_inputs(source, discovery, root_discovery);
    }

    let Some((plan, ordinals, item_failures)) = recovered else {
        return finish(state, list, inventory, &|path| root_text(source, path));
    };
    let mut loader = Loader::new_with_invocation(source, compose_context.clone(), invocation, source_context.clone());
    let mut state = state;
    if let Ok(inventory) = &inventory {
        loader.graph.nested_sources = inventory.sources.clone();
        loader.owner_values = inventory.owners.iter()
            .map(|owner| (super::canonical(&owner.path), Arc::clone(&owner.values)))
            .collect();
    }
    loader.caller_setters = setters;
    loader.caller_layers = caller_layers.cloned();
    loader.root_initialize_writes = initialize_writes;
    loader.prompt_memo = Some(Arc::clone(&prompt_memo));
    state.root_ordinals = ordinals;
    state.root_item_failures = item_failures;
    loader.check = Some(Box::new(state));
    let walked = loader.walk_plan(&plan);
    loader.judge_blacklist(None);
    let mut state = *loader.check.take().expect("the walk stays in check mode");
    if let Err(error) = walked {
        fail(&mut state, error);
    }
    // The real graph's `finish`: a prediction reading a key some lifecycle
    // may write before the task launches is decided at launch, not now.
    let written = loader.runtime_written_keys();
    let mut dependencies = written.clone();
    dependencies.remove("agent");
    dependencies.remove("model");
    for prediction in state.tasks.iter_mut().filter_map(|task| task.provider.as_mut()) {
        prediction.defer_runtime_written(&dependencies);
    }
    // The same rule for the values a task's prompt reads: a `with:` value
    // evaluated from such a key is the value before the write, so it is
    // known only at the task's turn, and the prompt's own reads of a written
    // key are the preview's to leave unchecked (`SequenceCheck::runtime_written`).
    // A key only the root writes on entry is read as the document holds it
    // where that document decides it (`Loader::root_writes_decided`).
    let beyond_root_entry = loader.runtime_written_beyond_root_entry();
    let decided = std::mem::take(&mut state.root_writes_decided);
    let written_at = |decided: &std::collections::HashMap<usize, Arc<HashSet<String>>>, slot: usize| -> std::borrow::Cow<'_, HashSet<String>> {
        match decided.get(&slot).filter(|decided| !decided.is_empty()) {
            Some(decided) => std::borrow::Cow::Owned(written.iter()
                .filter(|key| !decided.contains(*key) || beyond_root_entry.contains(*key))
                .cloned()
                .collect()),
            None => std::borrow::Cow::Borrowed(&written),
        }
    };
    for (index, scopes) in std::mem::take(&mut state.with_scopes) {
        let written = written_at(&decided, index);
        let task = &mut state.tasks[index];
        for (key, scope) in scopes {
            if scope.reaches(&written) && task.with_evaluated.remove(&key).is_some() {
                task.with_late.push(key);
            }
        }
        task.with_late.sort();
        task.with_late.dedup();
    }
    for defect in std::mem::take(&mut state.defective_with) {
        if defect.scope.reaches(&written_at(&decided, defect.slot)) {
            continue;
        }
        let task = &mut state.tasks[defect.slot];
        let error = CompositionError::LifecycleWithEvaluationFailed {
            source_path: task.site.file.clone(),
            property: task.site.property.clone(),
            path: format!("with.{}", defect.key),
            target: task.reference.as_ref().map_or_else(|| task.site.name.clone(), |reference| reference.path.display().to_string()),
            message: defect.cause.to_string(),
            cause: Some(defect.cause),
        };
        task.failures.push(CheckFailure { error, finding: None, pending: None });
    }
    let mut runtime_written: Vec<String> = written.into_iter().collect();
    runtime_written.sort();
    // Registration is complete. A later explicit task can select the mode
    // of an earlier nested body step.
    for task in &mut state.tasks {
        let nested_body = task.executable.is_none() && !task.site.frames.is_empty();
        task.prompt_mode = task.prompt.as_deref().map(|path| loader.graph.prompt_mode(path))
            .or_else(|| nested_body.then(|| {
                if loader.inline_registrations.contains(&task.site.file) {
                    crate::composition::CompositionMode::InlineFrontmatterPrompt
                } else {
                    crate::composition::CompositionMode::ChainedDocument
                }
            }));
        // Project the invocation's early lifecycle check onto each explicit
        // reference to the document it refuses.
        let Some(document) = task.prompt.as_deref().and_then(|path| loader.graph.prompt_document(path)) else { continue };
        if let Err(error) = super::validate_lifecycle_literals(&document.markdown, &document.path) {
            task.failures.push(CheckFailure { error, finding: None, pending: None });
        }
    }
    let clean = list == RootList::Read
        && state.root_failures.is_empty()
        && state.tasks.iter().all(|task| task.failures.is_empty())
        && inventory.as_ref().is_ok_and(|inventory| inventory.failed_owners.is_empty() && inventory.pending.is_empty());
    // A root `sequence:` reference's rows run under the named document's
    // values, which the walk already handed each call; its events are the
    // completion walk's to weigh.
    let referenced_root = plan.document_scope.as_ref()
        .filter(|scope| super::canonical(&scope.declaring_path) != super::canonical(&source.resolved_path))
        .map(|scope| {
            let events: Map<String, Value> = scope.authored.iter()
                .filter(|(key, _)| super::super::grammar::CONTAINER_EVENT_KEYS.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            super::completion::ReferencedRoot {
                lifecycle: crate::composition::parse_lifecycle_config(&Value::Object(events), &scope.declaring_path).ok(),
                looping: scope.authored.contains_key("loop"),
            }
        });
    // A missing owner input is asked for before the first task, and then
    // every task reads the answer. The root's own are left to its per-step
    // probes, which ask only for what a prompt needs at launch.
    let missing_inputs = inventory.as_ref().map_or_else(|_| Default::default(), |inventory| {
        inventory.owners.iter()
            .filter(|owner| owner.role != super::InputOwnerRole::Root)
            .filter_map(|owner| owner.missing.as_ref())
            .flat_map(|entry| entry.missing.iter().map(|property| property.name.clone()))
            .collect()
    });
    let root_ordinals = std::mem::take(&mut state.root_ordinals);
    let body_calls = std::mem::take(&mut state.body_calls);
    let mut handoffs = super::completion::Handoffs::default();
    if completion != super::CompletionCheck::Off { handoffs = super::completion::attach_completion(&mut state.tasks, &super::completion::CompletionFacts {
        graph: &loader.graph,
        root: source,
        resolution,
        caller_layers,
        root_initialize_writes: &loader.root_initialize_writes,
        root_initialize_unknown: initialize_unknown,
        root_initialize_pending: !root_initialize_ran,
        mutation_root: crate::invocation_context::lifecycle_mutation_root(Some(invocation), resolution).ok(),
        missing_inputs,
        root_ordinals: &root_ordinals,
        body_calls: &body_calls,
        referenced_root,
        clean,
        findings: completion == super::CompletionCheck::Findings,
    }); }
    state.root_ordinals = root_ordinals;
    for (slot, call) in body_calls {
        state.tasks[slot].body_call = Some(call);
    }
    let mut check = finish(state, list, inventory, &|path| {
        root_text(source, path).or_else(|| loader.graph.captured_text(path))
    });
    check.runtime_written = runtime_written;
    let mut written_beyond_root_entry: Vec<String> = beyond_root_entry.into_iter().collect();
    written_beyond_root_entry.sort();
    check.written_beyond_root_entry = written_beyond_root_entry;
    check.prompts = loader
        .graph
        .prompt_documents
        .iter()
        .map(|document| (document.path.clone(), prompt_source(document)))
        .collect();
    // A handoff target's refusal is placed in the text the barrier read.
    for (path, source) in handoffs.sources {
        check.prompts.entry(path).or_insert(source);
    }
    check.root_handoffs = handoffs.root;
    #[cfg(test)]
    {
        check.template_candidates = std::mem::take(&mut loader.graph.template_candidates);
    }
    check
}

/// `document` as the source a composition of it reads, from the walk's own
/// read.
pub(super) fn prompt_source(document: &super::PromptDocument) -> ResolvedCompositionSource {
    ResolvedCompositionSource {
        original_ref: document.path.to_string_lossy().into_owned(),
        resolved_path: document.path.clone(),
        original_text: document.markdown.loaded_text().unwrap_or_default().to_string(),
        markdown: document
            .markdown
            .clone()
            .with_source(darkmatter::markdown::compose::ComposeSource::File(document.path.clone())),
    }
}

/// The root refusals a real run makes before it reads any task list
/// (`commands/sequence.rs`), whatever the list turns out to be: root
/// grammar, lifecycle, and a read of removed sequence state.
fn root_authoring_failures(
    path: &Path,
    document: AuthoredDocument<'_>,
    effective: &Value,
    supplied: Option<&Value>,
) -> Vec<CompositionError> {
    let mut failures = Vec::new();
    let authored = document.frontmatter.as_object().expect("a sequence root is an object");
    if let Some(value) = authored.get("fail_fast") {
        failures.push(removed::removed_key(removed::RemovedOwner::Root, "fail_fast", value, path));
    }
    let _ = grammar::visit_sequence_root(authored, path, &mut |error| {
        failures.push(error);
        Ok(())
    });
    let (lifecycle, lifecycle_failures) = root_lifecycle(effective, path);
    for error in lifecycle_failures {
        // The container grammar owns the shape of the same authored loop.
        let same_loop_shape = matches!(&error, CompositionError::LifecycleInvalid { property, .. } if property == "loop")
            && authored.get("loop") == effective.get("loop")
            && failures.iter().any(|failure| matches!(failure, CompositionError::LoopInvalid { property, .. } if property == "loop"));
        if !same_loop_shape {
            failures.push(error);
        }
    }
    let document = AuthoredDocument { frontmatter: effective, ..document };
    failures.extend(
        crate::composition::lifecycle::bindings::removed_sequence_reads(path, document, supplied, Some(&lifecycle)),
    );
    failures
}

/// Recover each event through the launch's parser after its aggregate verdict
/// fails, so one malformed event cannot hide another event's authored checks.
fn root_lifecycle(frontmatter: &Value, path: &Path) -> (crate::composition::LifecycleConfig, Vec<CompositionError>) {
    use crate::composition::{LifecycleConfig, LifecycleSignal, lifecycle};
    use darkmatter::lifecycle::registry::{CoreEvent, KeyResolution};

    if let Ok(config) = lifecycle::parse_lifecycle_config(frontmatter, path) {
        return (config, Vec::new());
    }

    let registry = lifecycle::registry::claudine_registry();
    let renamed = CoreEvent::ALL.into_iter().map(CoreEvent::darkmatter_name)
        .filter(|key| matches!(registry.resolve_key(key), KeyResolution::Renamed { .. }))
        .map(|key| (None, key));
    let active = LifecycleSignal::ALL.into_iter().filter(|signal| *signal != LifecycleSignal::Loop)
        .chain([LifecycleSignal::Loop])
        .filter_map(|signal| registry.name_of(signal).map(|key| (Some(signal), key)));
    let mut config = LifecycleConfig::default();
    let mut failures = Vec::new();
    for (signal, key) in renamed.chain(active) {
        let Some(value) = frontmatter.get(key) else { continue };
        let event = Value::Object(Map::from_iter([(key.to_owned(), value.clone())]));
        match lifecycle::parse_lifecycle_config(&event, path) {
            Ok(mut parsed) => {
                if let Some(signal) = signal {
                    *config.stack_mut(signal) = std::mem::take(parsed.stack_mut(signal));
                    config.cancelled_declared |= parsed.cancelled_declared;
                }
            }
            Err(error) => failures.push(error),
        }
    }
    (config, failures)
}

/// A whole referenced sequence's authored checks survive an unreadable
/// `sequence:` list. An offset or operator selects data and has no owner
/// document to judge.
pub(super) fn unread_referenced_root_failures(
    reference: &grammar::SequenceReference,
    path: &Path,
    document: AuthoredDocument<'_>,
    supplied: &Map<String, Value>,
) -> Vec<CompositionError> {
    if malformed_referenced_root(reference, path, document.frontmatter) {
        let supplied = Value::Object(supplied.clone());
        root_authoring_failures(path, document, document.frontmatter, Some(&supplied))
    } else {
        Vec::new()
    }
}

pub(super) fn malformed_referenced_root(
    reference: &grammar::SequenceReference,
    path: &Path,
    document: &Value,
) -> bool {
    if !super::super::source::is_formal_sequence(document, reference) {
        return false;
    }
    let root = document.as_object().expect("a formal sequence has an object root");
    super::super::source::formal_sequence_items(root, path).is_err()
}

/// The error a check records in place of an inventory it did not discover;
/// the root's `sequence` list is what could not be read.
fn no_discovery(root: &Path) -> CompositionError {
    CompositionError::sequence_invalid(crate::composition::error::Fault::of(crate::composition::error::SequenceRule::TaskListUnreadable), "the task list could not be read", crate::composition::SequenceSite::at(root, "sequence"))
}

/// `source`'s text, when `path` is the root document.
fn root_text<'s>(source: &'s ResolvedCompositionSource, path: &Path) -> Option<&'s str> {
    (path == source.resolved_path).then_some(source.original_text.as_str())
}

/// `captured` reads the text the walk held for a file it did not record as
/// a referenced document; failures in a file neither holds stay file-only.
fn finish<'c>(
    mut state: CheckState,
    list: RootList,
    inventory: Result<SequenceInputInventory, CompositionError>,
    captured: &dyn Fn(&Path) -> Option<&'c str>,
) -> SequenceCheck {
    // A recovered lifecycle call failure is located in the file that wrote
    // it, as the escaping error of a real run's walk is: a report reads the
    // position from the failure and never reopens the file.
    let documents = &state.documents;
    let locate = |failures: Vec<CheckFailure>| -> Vec<CheckFailure> {
        failures.into_iter().map(|mut failure| {
            failure.error = super::located_call_failure(failure.error, |path| {
                documents.get(path).and_then(|document| document.text()).or_else(|| captured(path))
            });
            failure
        }).collect()
    };
    let root_failures = locate(std::mem::take(&mut state.root_failures));
    let mut tasks = std::mem::take(&mut state.tasks);
    for task in &mut tasks {
        task.failures = locate(std::mem::take(&mut task.failures));
    }
    state.root_failures = root_failures;
    state.tasks = tasks;
    // Root steps were recorded as the walk reached them and failed items as
    // the plan was read; authored order is the identities' order.
    state.tasks.sort_by_key(|task| identity_order(&task.site.identity));
    let mut check = SequenceCheck {
        list, root_failures: state.root_failures, tasks: state.tasks, inventory, files: state.files,
        documents: state.documents,
        owner_failures: Vec::new(), runtime_written: Vec::new(), written_beyond_root_entry: Vec::new(), prompts: std::collections::HashMap::new(),
        root_handoffs: Vec::new(),
        #[cfg(test)]
        template_candidates: Vec::new(),
    };
    check.owner_failures = owner_failures(&mut check);
    check
}

/// The owner failures discovery recorded, each at the task whose
/// `sequence:` reference reached the owner: the n-th owner reached from one
/// file and property belongs to the n-th task there.
fn owner_failures(check: &mut SequenceCheck) -> Vec<OwnerFailure> {
    let Ok(inventory) = &mut check.inventory else { return Vec::new() };
    let mut seen: std::collections::HashMap<(PathBuf, String), usize> = std::collections::HashMap::new();
    let occurrence: Vec<usize> = inventory.owners.iter().map(|owner| {
        let count = seen.entry((owner.referenced_from.clone().unwrap_or_default(), owner.property.clone())).or_default();
        *count += 1;
        *count - 1
    }).collect();
    // The report reconciles individual schema violations with graph
    // verdicts at the same authored occurrence. A graph failure elsewhere
    // says nothing about this owner's schema.
    std::mem::take(&mut inventory.failed_owners).into_iter()
        .map(|failed| {
        let owner = &inventory.owners[failed.owner];
        let task = match (owner.role, owner.referenced_from.as_deref()) {
            (super::InputOwnerRole::Nested, Some(from)) => check.tasks.iter()
                .filter(|task| task.site.file == from && format!("{}.sequence", task.site.property) == owner.property)
                .nth(occurrence[failed.owner]),
            _ => None,
        };
        let task = task.map(|task| task.site.identity.clone());
        OwnerFailure {
            document: owner.path.clone(), task, failure: CheckFailure { error: failed.error, finding: None, pending: None },
        }
    }).collect()
}

/// The root ordinal of `identity` (`tasks[3]…` → 3): every task under one root
/// step shares it, and the walk records those in authored order already.
fn identity_order(identity: &TaskIdentity) -> usize {
    identity.as_str().strip_prefix("tasks[")
        .and_then(|rest| rest.split(']').next())
        .and_then(|index| index.parse().ok())
        .unwrap_or(usize::MAX)
}

/// The root's plan, read as [`super::super::resolve_sequence_plan_with`]
/// reads it but setting unreadable items aside: the plan of readable items,
/// their authored positions, and the items that failed.
#[allow(clippy::type_complexity)]
fn root_plan(
    source: &ResolvedCompositionSource,
    setters: &Map<String, Value>,
    options: &SequenceSourceOptions<'_>,
    state: &mut CheckState,
    defer_initialize_writes: impl Fn(),
) -> (RootList, Option<(SequencePlan, Vec<usize>, Vec<(usize, Value, CompositionError)>)>) {
    let fail = |state: &mut CheckState, error: CompositionError| {
        let failure = state.failure(error);
        state.root_failures.push(failure);
    };
    // As `resolve_sequence_plan_with`: a failure the source layers raised
    // without knowing the file is the root's `sequence` value's.
    let located = |error: CompositionError| error.locate_sequence(&source.resolved_path, "sequence", None);
    let frontmatter: Map<String, Value> = source.markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value)))
        .collect();
    if super::super::source::declares_list_kind(&Value::Object(frontmatter.clone())) {
        fail(state, super::super::source::list_not_runnable(&source.resolved_path, Some(&source.original_text), None));
        return (RootList::Unread, None);
    }
    let markdown_states = super::super::data::is_markdown(&source.resolved_path);
    let options = &options.for_owner(source);
    // A real run refuses a file with no `sequence` once it reads the plan
    // (`phase1c.rs`), so nothing beneath the root is read; a `kind: sequence`
    // file whose rows are under the retired `list:` key gets its migration
    // advice instead, as the run's plan does.
    let Some(sequence) = frontmatter.get("sequence").cloned() else {
        let error = super::super::retired_list_shape(source)
            .unwrap_or_else(|| CompositionError::sequence_undefined(&source.resolved_path));
        fail(state, error);
        return (RootList::Unread, None);
    };
    let spec = match grammar::classify_source(&sequence) {
        Ok(spec) => spec,
        Err(error) => {
            fail(state, located(error));
            return (RootList::Unread, None);
        }
    };
    let action_missing = match super::super::states::check_action(source, &spec) {
        Ok(()) => false,
        Err(error) => {
            fail(state, error);
            true
        }
    };
    if !matches!(spec, SequenceSourceSpec::Reference(_)) {
        defer_initialize_writes();
    }
    match spec {
        SequenceSourceSpec::Inline(items) if super::super::bare_data_root(source) => {
            let path = &source.resolved_path;
            let data = super::super::bare_data_source(path);
            let mut recovered = super::super::normalize::normalize_plan_recovering_at(&items, data, path, true, "");
            recovered.plan.authored = super::super::super::authored_order::AuthoredOrder::at_root(
                Arc::new(source.markdown.frontmatter().mapping_orders().clone()),
            );
            let failures = recovered.failures.into_iter()
                .map(|ItemFailure { index, error }| (index, items.get(index).cloned().unwrap_or(Value::Null), error))
                .collect();
            (RootList::Read, Some((recovered.plan, recovered.ordinals, failures)))
        }
        SequenceSourceSpec::Inline(items) => {
            let mut state_failures = Vec::new();
            if markdown_states {
                let (template, rows) = super::super::states::inline_keys(source, &items);
                let blocked = action_missing || !template.is_empty();
                for error in template {
                    fail(state, error);
                }
                if blocked {
                    for failure in rows {
                        fail(state, failure.error);
                    }
                    return (RootList::Unread, None);
                }
                state_failures = rows;
            }
            let authored = Arc::new(frontmatter.clone());
            let recovered = formal::formal_keys(&authored, &source.resolved_path).and_then(|keys| {
                let values = Arc::new(document::owner_values(&authored, &keys, options, None, || {
                    Ok(std::borrow::Cow::Borrowed(source))
                })?);
                let mut recovered = formal::render_formal_plan_with_refusals(
                    items.clone(),
                    formal::FormalOwner { keys, declaring_path: &source.resolved_path, list_property: "sequence", values: &*values },
                    SequenceSource::Inline, &source.resolved_path, true, options.formal_render(true), &mut state_failures,
                )?;
                recovered.plan.document_scope = Some(Arc::new(document::SequenceDocumentScope {
                    declaring_path: source.resolved_path.clone(),
                    property: "sequence".into(),
                    authored: Arc::clone(&authored),
                    values,
                }));
                Ok(recovered)
            });
            let mut recovered = match recovered {
                Ok(recovered) => recovered,
                Err(error) => {
                    let list = if error.deferral_reason().is_some() { RootList::Deferred } else { RootList::Unread };
                    for failure in state_failures {
                        fail(state, failure.error);
                    }
                    fail(state, error);
                    return (list, None);
                }
            };
            if let Err(error) = super::super::validate_formal_sequence_file(source, options.file_resolution_context()) {
                fail(state, error);
            }
            recovered.plan.authored = super::super::super::authored_order::AuthoredOrder::new(
                Arc::new(source.markdown.frontmatter().mapping_orders().clone()), "/sequence",
            );
            let failures = recovered.failures.into_iter()
                .map(|ItemFailure { index, error }| (index, items.get(index).cloned().unwrap_or(Value::Null), error))
                .collect();
            (RootList::Read, Some((recovered.plan, recovered.ordinals, failures)))
        }
        _ if action_missing => (RootList::Unread, None),
        SequenceSourceSpec::Shell(command) => {
            // The run refuses a blacklisted command before it could run, so
            // the check does too; any other command is not run.
            if let Some(refusal) = crate::composition::preflight::shell_source_blacklist_refusal(&command, &source.resolved_path) {
                fail(state, refusal);
            }
            (RootList::Command, None)
        }
        // A real run reads these lists through `resolve_sequence_plan_with`,
        // which fails the whole list at its first bad item; the check reads
        // the same selected items one by one.
        SequenceSourceSpec::Expression(expression) => {
            let prepared = if markdown_states {
                super::super::list_caller_values(source, &frontmatter, options).ok().flatten()
            } else { None };
            let values: &dyn super::super::expr::DocumentFrontmatter = prepared.as_ref().map_or(&frontmatter, |values| values);
            let items = super::super::expression_source_items(&expression, values, &source.resolved_path, options);
            let items = match items {
                Ok(items) => items,
                Err(error) => return unread_list(state, located(error)),
            };
            let failures = if markdown_states { super::super::expression_row_failures(&items, source) } else { Vec::new() };
            let recovered = super::super::normalize::normalize_plan_with_refusals(
                &items, SequenceSource::Expression, &source.resolved_path, true, "sequence", failures,
            );
            read_list(recovered, &items)
        }
        SequenceSourceSpec::Reference(reference) => {
            let path = match super::super::source::resolve_sequence_reference(
                &reference.reference, ExecutableField::Sequence, &source.resolved_path, options.file_resolution_context(),
            ) {
                // A list file the run's initializer appends to has other
                // rows by then: the task list is not checked.
                Ok(path) if let Some(reason) = super::super::source::changed_reference(&path) => {
                    state.pending_created = Some(reason);
                    return unread_list(state, super::super::source::changed_reference_failure(&path));
                }
                Ok(path) => path,
                Err(error) => {
                    if let Some(reason) = super::super::source::created_reference(
                        &reference.reference, &source.resolved_path, options.file_resolution_context(),
                    ) {
                        state.pending_created = Some(reason);
                        return unread_list(state, located(error));
                    }
                    let mut memo = std::mem::take(&mut state.memo);
                    let launch_dir = state.launch_dir.clone();
                    state.pending_finding = super::super::source::reference_finding(
                        &reference.reference, &source.resolved_path, options.file_resolution_context(),
                        DocumentConstruct { host: ExecutableField::Sequence.construct(), launch_dir: launch_dir.as_deref() },
                        &mut memo,
                    );
                    state.memo = memo;
                    return unread_list(state, located(error));
                }
            };
            // A file that does not parse has no row boundaries to recover;
            // offsets and operators apply before any row is read.
            state.note_file(&path);
            let bytes = crate::composition::read_local_source(&path).ok();
            let nested = super::NestedSources::default();
            let planned = nested.document(&path, bytes.as_ref().map(|read| read.bytes.as_ref())).and_then(|loaded| {
                // Whole YAML workflows keep their executable preview with the
                // supplied inputs, even when the Markdown caller sets them at launch.
                let role = super::super::source::SequenceSourceRole::for_path(&source.resolved_path);
                if !markdown_states || !role.formal(&loaded.value, &reference) {
                    defer_initialize_writes();
                }
                state.note_document(&path, &loaded);
                let markdown = loaded.markdown.as_ref();
                let document = AuthoredDocument {
                    frontmatter: &loaded.value,
                    body: markdown.as_ref().map_or("", |parsed| parsed.content()),
                    body_line_offset: markdown.as_ref().map_or(0, |parsed| parsed.frontmatter_line_count()),
                };
                for error in unread_referenced_root_failures(&reference, &path, document, setters) {
                    fail(state, error);
                }
                let orders = Arc::clone(&loaded.orders);
                // As the run reads it: a list document's templates read the
                // root's prepared values, a data operator its authored
                // frontmatter. A root whose values do not prepare is its
                // owner row's failure; its list then reads it as authored.
                let list_caller = match markdown_states && reference.operator.is_some() {
                    true => super::super::list_caller_values(source, &frontmatter, options).ok().flatten(),
                    false => None,
                };
                let caller: &dyn super::super::expr::DocumentFrontmatter =
                    list_caller.as_ref().map_or(&frontmatter, |caller| caller);
                let options = SequenceSourceOptions { reference_text: loaded.text(), ..*options };
                let mut independent = Vec::new();
                let plan = super::super::source::plan_referenced_sequence_recovering(
                    &reference, &path, &loaded.value, Arc::clone(&orders), &source.resolved_path,
                    caller, true, &options, &mut independent,
                );
                for error in independent {
                    fail(state, error);
                }
                if plan.is_err() && super::super::source::is_formal_sequence(&loaded.value, &reference) {
                    state.unread_root_owner = match markdown {
                        Some(markdown) => Some(ResolvedCompositionSource {
                            original_ref: reference.reference.clone(),
                            resolved_path: path.clone(),
                            original_text: markdown.loaded_text().map(str::to_owned).unwrap_or_default(),
                            markdown: markdown.clone(),
                        }),
                        None => super::super::source::whole_document_source(
                            &path, loaded.value.as_object().expect("a formal sequence has an object root"), &orders,
                        ).ok(),
                    };
                }
                plan
            });
            match planned {
                Ok((recovered, items)) => read_list(recovered, &items),
                Err(error) => unread_list(state, located(error)),
            }
        }
    }
}

/// A recovered root list read from `items`, the selected items as authored,
/// which the failures index.
#[allow(clippy::type_complexity)]
fn read_list(
    recovered: super::super::normalize::RecoveredPlan,
    items: &[Value],
) -> (RootList, Option<(SequencePlan, Vec<usize>, Vec<(usize, Value, CompositionError)>)>) {
    let failures = recovered.failures.into_iter()
        .map(|ItemFailure { index, error }| (index, items.get(index).cloned().unwrap_or(Value::Null), error))
        .collect();
    (RootList::Read, Some((recovered.plan, recovered.ordinals, failures)))
}

/// A root list that could not be read: `error` is its root failure.
#[allow(clippy::type_complexity)]
fn unread_list(
    state: &mut CheckState,
    error: CompositionError,
) -> (RootList, Option<(SequencePlan, Vec<usize>, Vec<(usize, Value, CompositionError)>)>) {
    let failure = state.failure(error);
    let list =
        if failure.error.deferral_reason().is_some() || failure.pending.is_some() { RootList::Deferred } else { RootList::Unread };
    state.root_failures.push(failure);
    (list, None)
}
