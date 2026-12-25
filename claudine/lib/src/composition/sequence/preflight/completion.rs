//! Completion findings for each checked prompt occurrence, and the
//! sequence-wide barrier that reads them before the first task runs.
//!
//! A required property that is not `eager` is due at the provider's
//! completion check. [`attach_completion`] runs Darkmatter's shared passive
//! analysis ([`analyze_completion`]) once per prompt occurrence of a
//! [`check_sequence_tree`](super::check_sequence_tree) walk, with what the
//! walk already loaded: the document as it read it, the call's folded inputs
//! ([`super::PromptCallInputs`]), the `with:` values known only at the task's
//! turn, and the keys an earlier task or an enclosing container may write
//! first. It runs nothing, and reads no file the walk did not read except
//! the Markdown target of a `prep` or `proxy` written as a literal at the
//! top of an entry stack that its route reaches ([`entry_handoffs`]), which
//! it judges as the prompt that call runs, and in turn each such call of
//! that target's own. An occurrence whose own `initialize` (or, before it
//! runs, the root's) always leaves its route before the check has no finding
//! ([`initialize_route`]), and a key its own `initialize` rewrites in its
//! document on disk is pending: the run rereads the document after that
//! event and before the check.
//! Under [`CompletionCheck::Facts`] it keeps those facts and prepares no
//! schema for a task's own occurrence: a dry run judges them with
//! [`CheckedCompletion::analyze`] against the launch schema its own preview
//! already prepared. A handoff target, which no preview composes, is judged
//! here in either mode.
//!
//! [`SequenceCheck::completion_refusal`](super::SequenceCheck::completion_refusal)
//! is the barrier: it refuses only an occurrence whose
//! [`CheckedCompletion::decisive`] holds, so that no earlier step, guard,
//! enclosing hook, or recovery can avert the failure. Everything else is
//! left to the live per-attempt check at the task's own admission point.
//!
//! ```mermaid
//! flowchart LR
//!     Pre["root initialize<br/>+ caller inputs"] --> Walk["checked walk"]
//!     Walk --> Occ["each prompt occurrence:<br/>findings + decisive"]
//!     Occ -->|decisive error| Blocked["root blocked<br/>(before any task)"]
//!     Occ -->|otherwise| Live["live check at the task's turn"]
//! ```

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use darkmatter::findings::Severity;
use darkmatter::lifecycle::actions::{LifecycleAction, LifecycleActionKind, LifecycleControlAction, LifecycleNode, for_each_action};
use darkmatter::lifecycle::prompt_completion::{
    CompletionInputs, InvocationKnowledge, PromptMode, RecoveryAvailability, RequiredPropertyCertainty,
    RequiredPropertyFinding, analyze_completion, pending_keys, static_guard,
};
use darkmatter::markdown::schemas::EffectiveSchema;
use serde_json::{Map, Value};

use super::check::CheckedTask;
use super::{GroupExecution, PreflightAction, PreflightGraph, PreflightSequence, PreflightStep, PreflightTask, TaskIdentity};
use crate::composition::lifecycle::LifecycleSignal;
use crate::composition::initializer_writes::DocumentWrites;
use crate::composition::types::{CallerInputLayers, ResolvedCompositionSource};
use crate::composition::{CLOSURE_OWNED_PROPERTIES, CompositionMode, LifecycleConfig};

/// How much of each prompt occurrence's completion analysis
/// [`check_sequence_tree`](super::check_sequence_tree) attaches
/// ([`CheckedTask::completion`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompletionCheck {
    /// None.
    #[default]
    Off,
    /// Each occurrence's facts, judged later by [`CheckedCompletion::analyze`]
    /// against a schema the caller already prepared; no schema is prepared
    /// for it and [`CheckedCompletion::findings`] stays empty. A handoff
    /// target ([`CheckedTask::handoffs`]) is judged as under
    /// [`Self::Findings`]: the caller previews none.
    Facts,
    /// The facts and their findings, each prompt's schema prepared under the
    /// call's inputs.
    Findings,
}

/// The completion analysis of one checked prompt occurrence: an explicit
/// prompt task (or the prompt a `task:` file names), or a body step.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CheckedCompletion {
    /// The prompt whose completion is judged: the task's document, or for a
    /// body step the document it composes (the root's, or a nested
    /// sequence's own).
    pub document: std::path::PathBuf,
    /// [`Self::analyze`] against the schema the walk prepared for the
    /// occurrence ([`CompletionCheck::Findings`], and for a handoff target in
    /// either mode); empty under [`CompletionCheck::Facts`] otherwise, and
    /// whenever its own or the root's `initialize` always leaves its route
    /// first. An [`Severity::Error`] finding is a
    /// refusal at the task's own admission point, once its turn comes with
    /// these facts.
    pub findings: Vec<RequiredPropertyFinding>,
    /// Whether an error finding refuses the whole run before its first
    /// task: the visit is guaranteed (no `when:` on it or an enclosing
    /// container, no loop, nothing before it with an unknown effect, no
    /// control of its own still-pending `initialize` or the root's that may
    /// leave first), and no enclosing container's hook can skip, hand off,
    /// retry, or stop first.
    pub decisive: bool,
    facts: OccurrenceFacts,
}

impl CheckedCompletion {
    /// [`analyze_completion`] for this occurrence as a run's attempt
    /// ([`InvocationKnowledge::Run`]) in the target's mode against `schema`,
    /// the prompt's effective launch schema, with every key an earlier task,
    /// an enclosing container's entry event, a late `with:`, or the
    /// document's own `initialize` (rewriting the file) may supply counted as
    /// pending. Nothing when a pending `initialize` always leaves
    /// the occurrence's route first, and only possible findings when one may.
    #[must_use]
    pub fn analyze(&self, schema: &EffectiveSchema) -> Vec<RequiredPropertyFinding> {
        self.facts.analyze(schema)
    }
}

/// What one occurrence's analysis reads besides its schema.
#[derive(Debug, Clone)]
struct OccurrenceFacts {
    values: Value,
    authored_keys: BTreeSet<String>,
    lifecycle: LifecycleConfig,
    mode: CompositionMode,
    /// The authored inline `prompt`, never a caller's replacement.
    authored_prompt: Option<String>,
    runs_start: bool,
    recovery: RecoveryAvailability,
    pending: BTreeSet<String>,
    /// An earlier step writes what the walk cannot know.
    unknown: bool,
    /// Whether the occurrence's route reaches its check past every control
    /// that runs first, its own still-pending `initialize` included, which
    /// the shared analysis ([`InvocationKnowledge::Run`]) takes as settled.
    route: RouteReach,
}

impl OccurrenceFacts {
    fn analyze(&self, schema: &EffectiveSchema) -> Vec<RequiredPropertyFinding> {
        if self.route == RouteReach::Never {
            return Vec::new();
        }
        let placeholders = schema.prompt_launch_instance(&self.values, &self.authored_keys).placeholders;
        let (mode, producers, prompt_text) = match self.mode {
            CompositionMode::ChainedDocument => (PromptMode::Compose, Vec::new(), None),
            // A successful inline closure stamps its owned properties; it
            // restores `prompt` rather than producing it.
            CompositionMode::InlineFrontmatterPrompt => (
                PromptMode::Inline,
                CLOSURE_OWNED_PROPERTIES.iter().filter(|key| **key != "prompt").map(|key| (*key).to_string()).collect(),
                self.authored_prompt.as_deref(),
            ),
        };
        let mut findings = analyze_completion(
            CompletionInputs::new(schema, &self.values, &self.lifecycle, mode, InvocationKnowledge::Run)
                .with_prompt_text(prompt_text)
                .with_pending(self.pending.iter().cloned())
                .with_placeholders(placeholders)
                .with_producers(producers)
                .with_start(self.runs_start)
                .with_recovery(self.recovery),
        );
        // An earlier step whose writes the walk cannot know may supply any
        // key, and a control that may leave first may bypass the check:
        // nothing is certain past either.
        if self.unknown || self.route == RouteReach::Maybe {
            for finding in &mut findings {
                finding.severity = Severity::Warning;
                finding.detail.certainty = RequiredPropertyCertainty::Possible;
            }
        }
        findings
    }
}

/// What the walk already holds that the analysis reads.
pub(super) struct CompletionFacts<'a> {
    pub(super) graph: &'a PreflightGraph,
    pub(super) root: &'a ResolvedCompositionSource,
    pub(super) resolution: &'a biscuit_file::FileResolutionContext,
    pub(super) caller_layers: Option<&'a CallerInputLayers>,
    /// Keys the root's `initialize` writes.
    pub(super) root_initialize_writes: &'a HashSet<String>,
    /// The root's `initialize` rewrites keys of the root document known only
    /// when it runs ([`DocumentWrites::unknown_keys`](crate::composition::initializer_writes::DocumentWrites::unknown_keys)).
    pub(super) root_initialize_unknown: bool,
    /// The root's `initialize` has not run yet (a dry run), so a control in
    /// it may still leave the run before any task. A live barrier runs only
    /// once that event fell through, and its route no longer bears on a task.
    pub(super) root_initialize_pending: bool,
    /// Where a lifecycle file effect may write
    /// ([`crate::invocation_context::lifecycle_mutation_root`]); `None` when
    /// the launch could not be observed, and no file effect runs.
    pub(super) mutation_root: Option<&'a Path>,
    /// Owner inputs the run still asks for.
    pub(super) missing_inputs: BTreeSet<String>,
    /// `root_ordinals[i]` is root plan step `i`'s authored position.
    pub(super) root_ordinals: &'a [usize],
    /// The inputs the container hands each nested body step, by its index
    /// in the walk's tasks.
    pub(super) body_calls: &'a HashMap<usize, super::PromptCallInputs>,
    /// The whole document a root `sequence: child.yaml` names, whose rows
    /// the root's steps are; `None` for the root's own list and a selection.
    pub(super) referenced_root: Option<ReferencedRoot>,
    /// The walk read the whole graph and recorded no failure: anything less
    /// and no occurrence is decisive.
    pub(super) clean: bool,
    /// Whether to prepare each prompt's schema and judge it here
    /// ([`CompletionCheck::Findings`]) or only keep the facts.
    pub(super) findings: bool,
}

/// The whole document a root `sequence:` reference names.
///
/// A run reads its rows under its prepared values and fires none of its
/// events, nor its `loop:`. Its events are still counted as a container's
/// would be ([`container_reach`]): a document read as its own sequence may
/// run them, and counting them only leaves a later prompt to its turn.
pub(super) struct ReferencedRoot {
    /// Its events; `None` when they do not parse.
    pub(super) lifecycle: Option<LifecycleConfig>,
    /// It declares `loop:`.
    pub(super) looping: bool,
}

/// What holds at a point of the run, from the barrier's seat.
#[derive(Debug, Clone, Default)]
struct Reach {
    /// Keys something before this point may write.
    written: BTreeSet<String>,
    /// Something before this point writes what the walk cannot know.
    unknown: bool,
    /// Every path of the run reaches this point.
    guaranteed: bool,
    /// An enclosing hook may skip, hand off, retry, or stop first.
    averted: bool,
    /// Whether a control of a document route this point belongs to (the
    /// root's `initialize`, an occurrence's own `initialize`) leaves that
    /// route first: `Maybe` leaves a finding possible, `Never` drops it.
    route: RouteReach,
}

impl Reach {
    fn decisive(&self) -> bool {
        self.guaranteed && !self.averted && !self.unknown && self.route == RouteReach::Always
    }
}

/// How surely control reaches a point of a document's route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum RouteReach {
    /// No path does.
    Never,
    /// Some paths do.
    Maybe,
    /// Every path that reaches the start of the walk does.
    #[default]
    Always,
}

/// The keys a task may write for the tasks after it; `None` when unknown.
type Writes = Option<BTreeSet<String>>;

fn join(into: &mut Writes, more: Writes) {
    match (into.as_mut(), more) {
        (Some(into), Some(more)) => into.extend(more),
        _ => *into = None,
    }
}

/// What [`attach_completion`] judges besides the tasks' own occurrences.
#[derive(Default)]
pub(super) struct Handoffs {
    /// The targets the root's `start` calls ([`super::SequenceCheck::root_handoffs`]).
    pub(super) root: Vec<CheckedCompletion>,
    /// Each handoff target as it was read, by its resolved path.
    pub(super) sources: HashMap<std::path::PathBuf, ResolvedCompositionSource>,
}

/// Attach a [`CheckedCompletion`] to every prompt occurrence in `tasks`, and
/// to every handoff target a static read can follow
/// ([`CheckedTask::handoffs`]); the root's own are returned.
pub(super) fn attach_completion(tasks: &mut [CheckedTask], facts: &CompletionFacts<'_>) -> Handoffs {
    let index: HashMap<TaskIdentity, usize> =
        tasks.iter().enumerate().map(|(slot, task)| (task.site.identity.clone(), slot)).collect();
    let mut walk = Walk { facts, tasks, index, sources: HashMap::new() };
    let root_lifecycle = facts.graph.root_lifecycle.clone().unwrap_or_default();
    let root_frontmatter = facts.root.markdown.frontmatter().as_map();
    // A live barrier runs only once the root's `initialize` fell through, so
    // a guard that did not fire there leaves nothing to weaken; a dry run
    // reads it pending, and its `skip` or `proxy` may leave the run before
    // any task.
    let root_route = if facts.root_initialize_pending { initialize_route(&root_lifecycle) } else { RouteReach::Always };
    // The root's `start` fires after the barrier and before the first task;
    // its `initialize` already ran.
    let root_handoffs = {
        let here = Reach {
            written: facts.root_initialize_writes.iter().cloned().collect(),
            unknown: facts.root_initialize_unknown,
            guaranteed: !root_frontmatter.contains_key("loop"),
            averted: !facts.clean,
            route: root_route,
        };
        let mut sender: BTreeSet<String> = root_frontmatter.keys().cloned().collect();
        sender.extend(fallback_keys(root_frontmatter.get("default-values")));
        if let Some(layers) = facts.caller_layers {
            if let Some(Value::Object(setters)) = &layers.set_overrides {
                sender.extend(setters.keys().cloned());
            }
            sender.extend(layers.data_defaults.keys().cloned());
            sender.extend(layers.inherited.iter().flat_map(|inherited| inherited.values.keys().cloned()));
        }
        let site = HandoffSite {
            lifecycle: &root_lifecycle,
            calls: &[LifecycleSignal::Start],
            recovery: &[LifecycleSignal::Start, LifecycleSignal::Failure, LifecycleSignal::Finalize, LifecycleSignal::Loop],
            authoring: &facts.root.resolved_path,
            sender: &sender,
            admitted: true,
        };
        walk.handoffs(&site, &here)
    };
    let mut reach = Reach {
        // `initialize` settled before the check, and `start` fires after it:
        // what either writes may be what a task reads.
        written: entry_writes(&root_lifecycle).into_iter().chain(facts.root_initialize_writes.iter().cloned()).collect(),
        unknown: facts.root_initialize_unknown || entry_unknown(&root_lifecycle),
        guaranteed: !root_frontmatter.contains_key("loop"),
        // A refusal before the first task is the root's `blocked`; its
        // `success` and `cancelled` never run for it.
        averted: !facts.clean
            || controls(&root_lifecycle, &[LifecycleSignal::Start, LifecycleSignal::Failure, LifecycleSignal::Finalize, LifecycleSignal::Loop]),
        route: root_route,
    };
    if let Some(referenced) = &facts.referenced_root {
        match &referenced.lifecycle {
            Some(lifecycle) => reach = container_reach(&reach, lifecycle, referenced.looping),
            None => reach.averted = true,
        }
    }
    for (position, step) in facts.graph.steps.iter().enumerate() {
        let ordinal = facts.root_ordinals.get(position).copied().unwrap_or(position);
        let writes = walk.step(step, TaskIdentity::root(ordinal), &reach, None);
        match writes {
            Some(writes) => reach.written.extend(writes),
            None => reach.unknown = true,
        }
    }
    Handoffs { root: root_handoffs, sources: walk.sources }
}

struct Walk<'a, 'f> {
    facts: &'a CompletionFacts<'f>,
    tasks: &'a mut [CheckedTask],
    index: HashMap<TaskIdentity, usize>,
    /// Each handoff target read so far ([`Handoffs::sources`]).
    sources: HashMap<std::path::PathBuf, ResolvedCompositionSource>,
}

/// The entry stacks of one caller whose handoffs [`Walk::handoffs`] judges.
struct HandoffSite<'s> {
    lifecycle: &'s LifecycleConfig,
    /// The stacks whose top-level `prep`/`proxy` are followed.
    calls: &'s [LifecycleSignal],
    /// The stacks whose controls may recover from a failed call.
    recovery: &'s [LifecycleSignal],
    /// The document that wrote the events, which the targets resolve from.
    authoring: &'s Path,
    /// Every key the caller's live state may hold when the call fires: each
    /// may reach the target as inherited state.
    sender: &'s BTreeSet<String>,
    /// The walk recorded no failure and no earlier file write for the
    /// caller's occurrence.
    admitted: bool,
}

impl Walk<'_, '_> {
    /// Visit one step; `container` is the nested sequence whose document a
    /// body step composes, `None` for the root.
    fn step(&mut self, step: &PreflightStep, identity: TaskIdentity, reach: &Reach, container: Option<&PreflightSequence>) -> Writes {
        match &step.task {
            Some(task) => self.task(task, identity, reach),
            None => {
                if let Some(&slot) = self.index.get(&identity) {
                    let checked = &self.tasks[slot];
                    if checked.executable.is_none() && checked.site.frames.is_empty() == container.is_none() {
                        let mut here = reach.clone();
                        here.guaranteed &= checked.item.get("when").is_none_or(Value::is_null);
                        let completion = match container {
                            None => self.root_body(checked, &here),
                            Some(sequence) => self.facts.body_calls.get(&slot)
                                .and_then(|call| self.nested_body(checked, &here, sequence, call)),
                        };
                        self.tasks[slot].completion = completion;
                    }
                }
                // Composing the body runs its commands, which may write
                // anything a later read sees.
                let text = match container {
                    None => Some(self.facts.root.original_text.as_str()),
                    Some(sequence) => self.facts.graph.captured_text(&sequence.origin_path),
                };
                if text.is_none_or(composes_a_command) { None } else { Some(BTreeSet::new()) }
            }
        }
    }

    fn task(&mut self, task: &PreflightTask, identity: TaskIdentity, reach: &Reach) -> Writes {
        let mut here = reach.clone();
        here.guaranteed &= task.when.is_none();
        // The task's own `setup:` runs before its work.
        let setup = task_stack(task.setup.as_ref(), LifecycleSignal::Start, &task.origin_path);
        let teardown = task_stack(task.teardown.as_ref(), LifecycleSignal::Finalize, &task.origin_path);
        here.written.extend(written_keys(&setup));
        here.unknown |= darkmatter::lifecycle::writes_unknown_files(&setup);
        here.averted |= nodes_control(&setup, true);
        let mut writes: Writes = Some(written_keys(&setup).into_iter().chain(written_keys(&teardown)).collect());
        if darkmatter::lifecycle::writes_unknown_files(&setup) || darkmatter::lifecycle::writes_unknown_files(&teardown) {
            writes = None;
        }
        match &task.action {
            PreflightAction::Prompt { path, .. } => {
                if let Some(&slot) = self.index.get(&identity) {
                    let completion = self.prompt(&self.tasks[slot], &here);
                    self.tasks[slot].completion = completion;
                    let handoffs = self.prompt_handoffs(slot, &here);
                    self.tasks[slot].handoffs = handoffs;
                }
                let mut own = HashSet::new();
                // A document the walk did not read, or whose events do not
                // parse, writes what it cannot know.
                let mut unknown = true;
                if let Some(document) = self.facts.graph.prompt_document(path)
                    && let Value::Object(frontmatter) = crate::composition::prepare::frontmatter_to_value(document.markdown.frontmatter())
                {
                    super::providers::collect_events_written_keys(&frontmatter, path, &LifecycleSignal::ALL, &mut own);
                    unknown = crate::composition::parse_lifecycle_config(&Value::Object(frontmatter), path)
                        .map_or(true, |config| unknown_writer(&config, &LifecycleSignal::ALL));
                }
                join(&mut writes, (!unknown).then(|| own.into_iter().collect()));
            }
            PreflightAction::SideEffect { action, .. } => {
                let mut own = HashSet::new();
                super::providers::collect_side_effect_written_keys(action, &task.origin_path, &mut own);
                let unknown = super::providers::side_effect_action(action, &task.origin_path)
                    .is_some_and(|action| darkmatter::lifecycle::writes_unknown_files(&[LifecycleNode::Action(action)]));
                join(&mut writes, (!unknown).then(|| own.into_iter().collect()));
            }
            // A command's writes are undeclared: it may write anything.
            PreflightAction::Shell { .. } => writes = None,
            PreflightAction::Deferred(_) => writes = None,
            PreflightAction::Group(group) => {
                let inner = container_reach(&here, &group.lifecycle, group.loop_config.is_some());
                join(&mut writes, container_writes(&group.lifecycle));
                // Parallel legs start from the common pre-group state: one
                // leg's writes never establish another's. With one leg
                // admitted at a time, an earlier leg's unknown writer has
                // finished before a later leg reads its file.
                let one_at_a_time = group.max_parallel == Some(1);
                let mut serial = inner.clone();
                for (position, leg) in group.tasks.iter().enumerate() {
                    let from = if group.execution == GroupExecution::Serial {
                        serial.clone()
                    } else {
                        Reach { unknown: inner.unknown || (one_at_a_time && serial.unknown), ..inner.clone() }
                    };
                    let leg_writes = self.task(leg, identity.group_leg(position), &from);
                    match &leg_writes {
                        Some(keys) => serial.written.extend(keys.iter().cloned()),
                        None => serial.unknown = true,
                    }
                    join(&mut writes, leg_writes);
                }
            }
            PreflightAction::Sequence(sequence) => {
                if let Some(&slot) = self.index.get(&identity) {
                    let handoffs = self.sequence_handoffs(slot, sequence, &here);
                    self.tasks[slot].handoffs = handoffs;
                }
                let mut inner = container_reach(&here, &sequence.lifecycle, sequence.loop_config.is_some());
                join(&mut writes, container_writes(&sequence.lifecycle));
                for step in &sequence.steps {
                    let child = self.step(step, identity.sequence_child(step.index), &inner, Some(sequence));
                    match &child {
                        Some(keys) => inner.written.extend(keys.iter().cloned()),
                        None => inner.unknown = true,
                    }
                    join(&mut writes, child);
                }
            }
        }
        writes
    }

    /// An explicit prompt occurrence, against the document the walk read and
    /// the inputs its call folds in.
    fn prompt(&self, task: &CheckedTask, here: &Reach) -> Option<CheckedCompletion> {
        let path = task.prompt.as_deref()?;
        let document = self.facts.graph.prompt_document(path)?;
        let Value::Object(authored) = crate::composition::prepare::frontmatter_to_value(document.markdown.frontmatter()) else {
            return None;
        };
        let call = task.reference.as_ref().and_then(|reference| reference.call.as_ref());
        let values = call.map_or_else(|| authored.clone(), |call| call.folded_values(&authored));
        // The document's own events: a caller's state never carries them.
        let lifecycle = crate::composition::parse_lifecycle_config(&Value::Object(authored.clone()), path).ok()?;
        let source = super::check::prompt_source(document);
        let records = call.map(|call| call.records.clone()).unwrap_or_default();
        let supplied = call.map(|call| call.overrides.values().keys().cloned().collect()).unwrap_or_default();
        let owned = crate::composition::schema::document_owned_keys(&authored, &supplied, call.and_then(|call| call.inherited.as_ref()));
        let mut pending = here.written.clone();
        pending.extend(task.with_late.iter().cloned());
        let mode = task.prompt_mode.unwrap_or_else(|| document.mode());
        // Its own `initialize` runs at its turn, before the check, and the
        // run rereads what it rewrote.
        let rewrites = self.own_initialize_rewrites(&lifecycle, path);
        pending.extend(rewrites.keys);
        let here = Reach { route: here.route.min(initialize_route(&lifecycle)), unknown: here.unknown || rewrites.unknown_keys, ..here.clone() };
        let analysis = Occurrence {
            source: &source,
            authored: &authored,
            values: Value::Object(values),
            lifecycle,
            mode,
            runs_start: true,
            recovery: RecoveryAvailability::ALL,
            pending,
            records: &records,
            owned,
        };
        let (findings, facts) = self.analyze(analysis, &here)?;
        let decisive = here.decisive() && task.failures.is_empty() && task.turn_writes.is_none();
        Some(CheckedCompletion { document: path.to_path_buf(), findings, decisive, facts })
    }

    /// The targets an explicit prompt's own `initialize` and `start` call:
    /// its state is the caller's, and its own recovery may still take over.
    fn prompt_handoffs(&mut self, slot: usize, here: &Reach) -> Vec<CheckedCompletion> {
        let task = &self.tasks[slot];
        let Some(path) = task.prompt.clone() else { return Vec::new() };
        let Some(document) = self.facts.graph.prompt_document(&path) else { return Vec::new() };
        let Value::Object(authored) = crate::composition::prepare::frontmatter_to_value(document.markdown.frontmatter()) else {
            return Vec::new();
        };
        let Ok(lifecycle) = crate::composition::parse_lifecycle_config(&Value::Object(authored.clone()), &path) else {
            return Vec::new();
        };
        let call = task.reference.as_ref().and_then(|reference| reference.call.as_ref());
        let values = call.map_or_else(|| authored.clone(), |call| call.folded_values(&authored));
        let mut sender: BTreeSet<String> = values.keys().cloned().collect();
        sender.extend(fallback_keys(values.get("default-values")));
        sender.extend(task.with_late.iter().cloned());
        let admitted = task.failures.is_empty() && task.turn_writes.is_none();
        let site = HandoffSite {
            lifecycle: &lifecycle,
            calls: &[LifecycleSignal::Initialize, LifecycleSignal::Start],
            recovery: &LifecycleSignal::ALL,
            authoring: &path,
            sender: &sender,
            admitted,
        };
        self.handoffs(&site, here)
    }

    /// The targets a nested sequence's `initialize` and `start` call, before
    /// its first child, with the container's folded entry values as the
    /// caller's state.
    fn sequence_handoffs(&mut self, slot: usize, sequence: &PreflightSequence, here: &Reach) -> Vec<CheckedCompletion> {
        let task = &self.tasks[slot];
        let mut sender: BTreeSet<String> = sequence.prewarm_frontmatter.keys().cloned().collect();
        sender.extend(fallback_keys(sequence.prewarm_frontmatter.get("default-values")));
        sender.extend(sequence.prewarm_late.iter().cloned());
        sender.extend(sequence.frontmatter.iter().flat_map(|frontmatter| frontmatter.keys().cloned()));
        let mut here = here.clone();
        here.guaranteed &= sequence.loop_config.is_none() && sequence.lifecycle.stacks.loop_gate.is_empty();
        let admitted = task.failures.is_empty() && task.turn_writes.is_none();
        let site = HandoffSite {
            lifecycle: &sequence.lifecycle,
            calls: &[LifecycleSignal::Initialize, LifecycleSignal::Start],
            recovery: &LifecycleSignal::ALL,
            authoring: &sequence.origin_path,
            sender: &sender,
            admitted,
        };
        self.handoffs(&site, &here)
    }

    /// Each target [`entry_handoffs`] finds in `site`, judged as the prompt
    /// the call runs: its own events and recovery, under the invocation's
    /// setters, with the call's `with:` keys, everything the caller may hand
    /// down, and everything written before the call pending. A target that is
    /// no Markdown prompt document (a sequence, a group, YAML), that does not
    /// resolve, or that is the caller itself is left to the call. Each
    /// target's own entry-stack calls are followed in turn
    /// ([`Self::handoff`]).
    ///
    /// A call its event may not reach (a `stop` or other control under a
    /// guard the walk cannot decide runs first) leaves the target's findings
    /// possible. The call is decisive only when its event reaches it on every path,
    /// nothing the walk cannot list writes
    /// before it (another handoff, a command, an `edit`), no entry stack
    /// writes a file, and no control of the caller other than a `prep` can
    /// recover from the call's failure: a `prep` returns or fails its event
    /// and never hands off, retries, or skips for it.
    ///
    /// A handoff target is judged against the schema prepared here in either
    /// [`CompletionCheck`] mode: a dry run previews no handoff target, so it
    /// has no schema of its own to judge one with.
    fn handoffs(&mut self, site: &HandoffSite<'_>, here: &Reach) -> Vec<CheckedCompletion> {
        let mut chain = vec![super::canonical(site.authoring)];
        self.handoffs_in(site, here, &mut chain)
    }

    /// [`Self::handoffs`] with `chain` holding every document the current
    /// chain of calls passed through, the caller's last.
    fn handoffs_in(&mut self, site: &HandoffSite<'_>, here: &Reach, chain: &mut Vec<std::path::PathBuf>) -> Vec<CheckedCompletion> {
        let entry = [LifecycleSignal::Initialize, LifecycleSignal::Start];
        let files_written = entry.iter().any(|signal| !darkmatter::lifecycle::created_files(site.lifecycle.stack(*signal)).is_empty());
        let mut judged = Vec::new();
        for handoff in entry_handoffs(site.lifecycle, site.calls) {
            let reach = Reach {
                written: here.written.iter().cloned().chain(entry_writes(site.lifecycle)).collect(),
                unknown: here.unknown || unknown_besides(site.lifecycle, &entry, handoff.action),
                guaranteed: here.guaranteed && handoff.reach == RouteReach::Always,
                averted: here.averted || recovers_besides(site.lifecycle, site.recovery, handoff.action),
                // A control that may leave the caller's route before the call
                // leaves the target's findings possible, not only its turn.
                route: here.route.min(handoff.reach),
            };
            let admitted = site.admitted && !files_written;
            judged.extend(self.handoff(site, &handoff, &reach, admitted, chain));
        }
        judged
    }

    /// The target `handoff` runs, then the targets its own `initialize` and
    /// `start` call, in run order: its `initialize`'s before its own check,
    /// its `start`'s after. A chained call is followed by the same rules as
    /// the first (a literal target at the top of an entry stack, no
    /// `when:`, no `no_error`), with the target's own recovery able to avert
    /// it, and reached for certain only when the target is and its own check
    /// finds nothing; a call in its `start` after a schema the walk could not
    /// prepare is only possibly reached. A target with no schema to judge is still followed. A
    /// target already on `chain` (a cycle) and a chain longer than
    /// [`MAX_HANDOFF_CHAIN`] are left to the run. A target whose own
    /// `initialize` may leave its route is judged as [`RouteReach`] says.
    fn handoff(
        &mut self, site: &HandoffSite<'_>, handoff: &Handoff<'_>, reach: &Reach, admitted: bool, chain: &mut Vec<std::path::PathBuf>,
    ) -> Vec<CheckedCompletion> {
        let Some(target) = self.handoff_target(site, handoff, reach, admitted, chain) else {
            return Vec::new();
        };
        if chain.len() >= MAX_HANDOFF_CHAIN {
            return target.completion.into_iter().collect();
        }
        // A schema the walk could not prepare may refuse the target's launch.
        let passes = target.completion.as_ref().map_or(!target.declares_schema, |completion| completion.findings.is_empty());
        chain.push(target.path.clone());
        let next = |calls: &'static [LifecycleSignal]| HandoffSite {
            lifecycle: &target.lifecycle,
            calls,
            recovery: &LifecycleSignal::ALL,
            authoring: &target.path,
            sender: &target.sender,
            admitted,
        };
        let before = self.handoffs_in(&next(&[LifecycleSignal::Initialize]), reach, chain);
        // A schema the walk could not prepare may refuse the launch before
        // the target's `start` fires; a completion finding of the target
        // fails only after it.
        let unprepared = target.completion.is_none() && target.declares_schema;
        let after_reach = Reach {
            guaranteed: reach.guaranteed && passes,
            route: if unprepared { reach.route.min(RouteReach::Maybe) } else { reach.route },
            ..reach.clone()
        };
        let after = self.handoffs_in(&next(&[LifecycleSignal::Start]), &after_reach, chain);
        chain.pop();
        before.into_iter().chain(target.completion).chain(after).collect()
    }

    /// The Markdown prompt `handoff` runs, judged when it has a schema.
    fn handoff_target(
        &mut self, site: &HandoffSite<'_>, handoff: &Handoff<'_>, reach: &Reach, admitted: bool, chain: &[std::path::PathBuf],
    ) -> Option<HandoffTarget> {
        let resolved = crate::composition::resolve_proxy_target(handoff.target, site.authoring, self.facts.resolution).ok()?;
        let path = super::canonical(&resolved);
        if !super::super::data::is_markdown(&path) || chain.contains(&path) {
            return None;
        }
        let source = self.facts.graph.nested_sources.captured_document(&path).ok()?.markdown_source(&path)?;
        let Value::Object(authored) = crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter()) else {
            return None;
        };
        // The call runs a container through the sequence entry point.
        if authored.contains_key("sequence") || authored.get("kind").and_then(Value::as_str).is_some_and(|kind| matches!(kind, "sequence" | "group")) {
            return None;
        }
        let lifecycle = crate::composition::parse_lifecycle_config(&Value::Object(authored.clone()), &path).ok()?;
        let mut values = authored.clone();
        let mut supplied: BTreeSet<String> = handoff.with_keys.clone();
        if let Some(Value::Object(setters)) = self.facts.caller_layers.and_then(|layers| layers.set_overrides.as_ref()) {
            values.extend(setters.iter().map(|(key, value)| (key.clone(), value.clone())));
            supplied.extend(setters.keys().cloned());
        }
        let owned = crate::composition::schema::document_owned_keys(&authored, &supplied, None);
        let mode = if authored.get("prompt").is_some_and(Value::is_string) {
            CompositionMode::InlineFrontmatterPrompt
        } else {
            CompositionMode::ChainedDocument
        };
        let mut pending = reach.written.clone();
        pending.extend(handoff.with_keys.iter().cloned());
        pending.extend(site.sender.iter().cloned());
        // What the target may hand on: whatever reached it, and its own.
        let mut sender = site.sender.clone();
        sender.extend(handoff.with_keys.iter().cloned());
        sender.extend(values.keys().cloned());
        sender.extend(fallback_keys(values.get("default-values")));
        let records = self.facts.caller_layers.map(|layers| layers.caller_input_records.clone()).unwrap_or_default();
        // The target's own `initialize` runs before its check, and the run
        // rereads what it rewrote.
        let rewrites = self.own_initialize_rewrites(&lifecycle, &path);
        pending.extend(rewrites.keys);
        let reach = &Reach {
            route: reach.route.min(initialize_route(&lifecycle)),
            unknown: reach.unknown || rewrites.unknown_keys,
            ..reach.clone()
        };
        let analysis = Occurrence {
            source: &source,
            authored: &authored,
            values: Value::Object(values),
            lifecycle: lifecycle.clone(),
            mode,
            runs_start: true,
            recovery: RecoveryAvailability::ALL,
            pending,
            records: &records,
            owned,
        };
        let completion = self.analyze_as(analysis, reach, true).map(|(findings, facts)| CheckedCompletion {
            document: path.clone(),
            findings,
            decisive: reach.decisive() && admitted,
            facts,
        });
        if completion.is_some() {
            self.sources.entry(path.clone()).or_insert(source);
        }
        Some(HandoffTarget { completion, declares_schema: authored.contains_key("$schema"), lifecycle, sender, path })
    }

    /// A root body step: the root document composed as a prompt with its
    /// events masked for the body run (the CLI's `mask_body_events`), under
    /// the caller's setters. The root's hooks run at container scope and are
    /// the walk's enclosing facts.
    fn root_body(&self, task: &CheckedTask, here: &Reach) -> Option<CheckedCompletion> {
        let root = self.facts.root;
        let Value::Object(authored) = crate::composition::prepare::frontmatter_to_value(root.markdown.frontmatter()) else {
            return None;
        };
        let mut values = authored.clone();
        let mut supplied = BTreeSet::new();
        if let Some(Value::Object(setters)) = self.facts.caller_layers.and_then(|layers| layers.set_overrides.as_ref()) {
            values.extend(setters.iter().map(|(key, value)| (key.clone(), value.clone())));
            supplied.extend(setters.keys().cloned());
        }
        let owned = crate::composition::schema::document_owned_keys(&authored, &supplied, None);
        let mode = if authored.get("prompt").is_some_and(Value::is_string) {
            CompositionMode::InlineFrontmatterPrompt
        } else {
            CompositionMode::ChainedDocument
        };
        let records = self.facts.caller_layers.map(|layers| layers.caller_input_records.clone()).unwrap_or_default();
        let document = BodyDocument { source: root, authored: &authored, values, owned, records: &records, mode, pending: BTreeSet::new() };
        self.body(task, here, document)
    }

    /// A nested body step: the nested sequence's own document composed as a
    /// prompt, under the inputs the container was handed (the call the walk
    /// recorded for the step), in the mode the run composes it in, with that
    /// document's events masked. The container's events run at container
    /// scope and are the walk's enclosing facts ([`container_reach`]).
    fn nested_body(
        &self, task: &CheckedTask, here: &Reach, sequence: &PreflightSequence, call: &super::PromptCallInputs,
    ) -> Option<CheckedCompletion> {
        let source = self.body_source(sequence)?;
        let Value::Object(authored) = crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter()) else {
            return None;
        };
        let supplied = call.overrides.values().keys().cloned().collect();
        let owned = crate::composition::schema::document_owned_keys(&authored, &supplied, call.inherited.as_ref());
        // A Markdown sequence runs its document action for each row; any
        // other body is composed in the mode the graph's registrations give.
        let mode = sequence.markdown_action.or(task.prompt_mode).unwrap_or(CompositionMode::ChainedDocument);
        let document = BodyDocument {
            source: &source,
            values: call.folded_values(&authored),
            authored: &authored,
            owned,
            records: &call.records,
            mode,
            // The container's values that only its run decides.
            pending: sequence.prewarm_late.iter().cloned().collect(),
        };
        self.body(task, here, document)
    }

    /// The document a nested body step composes, as the walk read it; `None`
    /// when that is no Markdown document.
    fn body_source<'s>(&'s self, sequence: &'s PreflightSequence) -> Option<std::borrow::Cow<'s, ResolvedCompositionSource>> {
        use std::borrow::Cow;
        if let Some(source) = &sequence.markdown_source {
            return Some(Cow::Borrowed(source));
        }
        let path = &sequence.origin_path;
        if super::canonical(path) == super::canonical(&self.facts.root.resolved_path) {
            return Some(Cow::Borrowed(self.facts.root));
        }
        if let Some(document) = self.facts.graph.prompt_document(path) {
            return Some(Cow::Owned(super::check::prompt_source(document)));
        }
        if !super::super::data::is_markdown(path) {
            return None;
        }
        self.facts.graph.nested_sources.captured_document(path).ok()?.markdown_source(path).map(Cow::Owned)
    }

    /// A body step's occurrence: its document composed with its events
    /// masked for the body run, so it neither fires `start` nor recovers on
    /// its own.
    fn body(&self, task: &CheckedTask, here: &Reach, document: BodyDocument<'_>) -> Option<CheckedCompletion> {
        let mut pending = here.written.clone();
        pending.extend(document.pending);
        let analysis = Occurrence {
            source: document.source,
            authored: document.authored,
            values: Value::Object(document.values),
            lifecycle: LifecycleConfig::default(),
            mode: document.mode,
            runs_start: false,
            recovery: RecoveryAvailability::NONE,
            pending,
            records: document.records,
            owned: document.owned,
        };
        let (findings, facts) = self.analyze(analysis, here)?;
        let decisive = here.decisive() && task.failures.is_empty() && task.turn_writes.is_none();
        Some(CheckedCompletion { document: document.source.resolved_path.clone(), findings, decisive, facts })
    }

    /// What the `initialize` of `lifecycle`, authored in the document at
    /// `path`, rewrites in that same document on disk. A stack with a file
    /// effect but no mutation root to resolve it under counts as unknown.
    fn own_initialize_rewrites(&self, lifecycle: &LifecycleConfig, path: &Path) -> DocumentWrites {
        let created = darkmatter::lifecycle::created_files(lifecycle.stack(LifecycleSignal::Initialize));
        if created.is_empty() {
            return DocumentWrites::default();
        }
        let Some(mutation_root) = self.facts.mutation_root else {
            return DocumentWrites { keys: BTreeSet::new(), unknown_keys: true };
        };
        let resolution = self.facts.resolution.for_source(path);
        crate::composition::initializer_writes::writes_to_document(&created, path, &resolution, mutation_root)
    }

    /// The occurrence's facts and, when the request asks for them, its
    /// findings against the schema prepared here; `None` when that schema
    /// cannot be prepared or the document declares none.
    fn analyze(&self, occurrence: Occurrence<'_>, here: &Reach) -> Option<(Vec<RequiredPropertyFinding>, OccurrenceFacts)> {
        self.analyze_as(occurrence, here, self.facts.findings)
    }

    /// [`Self::analyze`], judging the findings here whenever `judge` holds.
    fn analyze_as(&self, occurrence: Occurrence<'_>, here: &Reach, judge: bool) -> Option<(Vec<RequiredPropertyFinding>, OccurrenceFacts)> {
        let mut pending = occurrence.pending;
        pending.extend(self.facts.missing_inputs.iter().cloned());
        pending.extend(pending_keys(&occurrence.values));
        let facts = OccurrenceFacts {
            authored_keys: occurrence.owned,
            authored_prompt: occurrence.authored.get("prompt").and_then(Value::as_str).map(str::to_owned),
            values: occurrence.values,
            lifecycle: occurrence.lifecycle,
            mode: occurrence.mode,
            runs_start: occurrence.runs_start,
            recovery: occurrence.recovery,
            pending,
            unknown: here.unknown,
            route: here.route,
        };
        if !judge {
            return Some((Vec::new(), facts));
        }
        let resolution = self.facts.resolution.for_source(&occurrence.source.resolved_path);
        let schema = crate::composition::schema::load_effective_schema(
            occurrence.source,
            Some(&facts.values),
            None,
            &resolution,
            occurrence.records,
            &crate::composition::schema::TriggerFindings::default(),
            None,
        )
        .ok()??;
        Some((facts.analyze(&schema), facts))
    }
}

/// What a body step composes: its document and the values it composes
/// under.
struct BodyDocument<'a> {
    source: &'a ResolvedCompositionSource,
    authored: &'a Map<String, Value>,
    values: Map<String, Value>,
    owned: BTreeSet<String>,
    records: &'a darkmatter::markdown::compose::CallerInputRecords,
    mode: CompositionMode,
    /// Keys known only when the run reaches the step, beyond the walk's.
    pending: BTreeSet<String>,
}

struct Occurrence<'a> {
    source: &'a ResolvedCompositionSource,
    authored: &'a Map<String, Value>,
    values: Value,
    lifecycle: LifecycleConfig,
    mode: CompositionMode,
    runs_start: bool,
    recovery: RecoveryAvailability,
    pending: BTreeSet<String>,
    records: &'a darkmatter::markdown::compose::CallerInputRecords,
    /// The keys whose winning value is the document's own: only these can
    /// hold a launch placeholder.
    owned: BTreeSet<String>,
}

/// The reach inside a container entered at `outer`: its entry events write
/// first, any control in its events may avert a child's failure, and a loop
/// makes no visit of a pass certain.
fn container_reach(outer: &Reach, lifecycle: &LifecycleConfig, looping: bool) -> Reach {
    let mut inner = outer.clone();
    inner.written.extend(entry_writes(lifecycle));
    inner.unknown |= entry_unknown(lifecycle);
    inner.guaranteed &= !looping && lifecycle.stacks.loop_gate.is_empty();
    inner.averted |= controls(lifecycle, &LifecycleSignal::ALL);
    inner
}

/// The keys a container's `initialize` and `start` write: both fire before
/// its first child.
fn entry_writes(lifecycle: &LifecycleConfig) -> BTreeSet<String> {
    [LifecycleSignal::Initialize, LifecycleSignal::Start].iter().flat_map(|signal| written_keys(lifecycle.stack(*signal))).collect()
}

/// Whether a container's `initialize` or `start`, which fire before its
/// first child, hold a writer the walk cannot list.
fn entry_unknown(lifecycle: &LifecycleConfig) -> bool {
    unknown_writer(lifecycle, &[LifecycleSignal::Initialize, LifecycleSignal::Start])
}

/// What a container's events write for the tasks after it; `None` when one
/// holds a writer the walk cannot list.
fn container_writes(lifecycle: &LifecycleConfig) -> Writes {
    (!unknown_writer(lifecycle, &LifecycleSignal::ALL))
        .then(|| LifecycleSignal::ALL.iter().flat_map(|signal| written_keys(lifecycle.stack(*signal))).collect())
}

/// Whether any of `signals`' stacks holds a command, an `edit`, or a call
/// whose writes are undeclared ([`darkmatter::lifecycle::writes_unknown_files`]).
fn unknown_writer(lifecycle: &LifecycleConfig, signals: &[LifecycleSignal]) -> bool {
    signals.iter().any(|signal| darkmatter::lifecycle::writes_unknown_files(lifecycle.stack(*signal)))
}

/// Whether composing `text` may run a command: a `::shell` directive or a
/// `$( … )` substitution, or a transclusion or section whose target may
/// hold one. A textual over-approximation: a false match only leaves a later
/// prompt to its own turn.
fn composes_a_command(text: &str) -> bool {
    ["$(", "::shell", "::file", "prologue", "epilogue"].iter().any(|marker| text.contains(marker))
}

fn written_keys(nodes: &[LifecycleNode]) -> BTreeSet<String> {
    let mut written = HashSet::new();
    super::providers::collect_written_keys(nodes, &mut written);
    written.into_iter().collect()
}

fn task_stack(raw: Option<&Value>, signal: LifecycleSignal, origin: &Path) -> Vec<LifecycleNode> {
    raw.and_then(|raw| crate::composition::lifecycle::parse_task_action_stack(signal, raw, origin, "setup").ok())
        .unwrap_or_default()
}

/// Whether any of `signals`' stacks holds a control that can keep a child's
/// failure from standing.
fn controls(lifecycle: &LifecycleConfig, signals: &[LifecycleSignal]) -> bool {
    signals.iter().any(|signal| {
        nodes_control(lifecycle.stack(*signal), matches!(signal, LifecycleSignal::Initialize | LifecycleSignal::Start))
    })
}

/// Whether `nodes` holds a `skip`, `proxy`, `prep`, `retry`, or `break` (and,
/// in an entry stack, an `error` that stops the run first). `stop` ends only
/// the event; a container refuses `resume` and `defer`.
fn nodes_control(nodes: &[LifecycleNode], entry: bool) -> bool {
    let mut found = false;
    for_each_action(nodes, &mut |action| {
        if let LifecycleActionKind::LifecycleControl(control) = &action.kind {
            found |= match control {
                LifecycleControlAction::Stop | LifecycleControlAction::Resume { .. } | LifecycleControlAction::Defer { .. } => false,
                LifecycleControlAction::Error { .. } => entry,
                _ => true,
            };
        }
    });
    found
}

/// A prompt a followed `prep` or `proxy` runs.
struct HandoffTarget {
    /// Its judgment; `None` when it has no schema the walk could prepare.
    completion: Option<CheckedCompletion>,
    declares_schema: bool,
    lifecycle: LifecycleConfig,
    /// Every key its live state may hold when one of its events calls on.
    sender: BTreeSet<String>,
    path: std::path::PathBuf,
}

/// How many documents a chain of followed calls may pass through, the first
/// caller's included; a longer chain's further calls are left to the run.
const MAX_HANDOFF_CHAIN: usize = 8;

/// A `prep` or `proxy` a static read can follow.
struct Handoff<'l> {
    action: &'l LifecycleAction,
    target: &'l str,
    /// The keys its `with:` names, whatever their values.
    with_keys: BTreeSet<String>,
    /// How surely its document's route reaches it; never [`RouteReach::Never`].
    reach: RouteReach,
}

/// The `prep` and `proxy` actions written at the top level of `signals`'
/// stacks (under no `when:`), with a literal target and no `no_error`, in
/// run order: a failure of each fails its event. One that an earlier action
/// of its document's route (`initialize`, then `start`) leaves before is
/// left out: a `stop` (alone, or in a `when: true` branch) ends only its own
/// event, and any other control that does not return (`skip`, `proxy`,
/// `break`, `error`, `retry`, …) ends the whole route. One that such an
/// action under a guard the walk cannot decide may leave before is
/// [`RouteReach::Maybe`].
fn entry_handoffs<'l>(lifecycle: &'l LifecycleConfig, signals: &[LifecycleSignal]) -> Vec<Handoff<'l>> {
    use darkmatter::markdown::compose::expression::{Expr, ExpressionFinder};

    let mut found = Vec::new();
    let mut route = RouteReach::Always;
    for signal in [LifecycleSignal::Initialize, LifecycleSignal::Start] {
        let collect = signals.contains(&signal);
        route = event_route(lifecycle.stack(signal), route, &mut |action, reach| {
            let LifecycleActionKind::LifecycleControl(
                LifecycleControlAction::Prep { target: Expr::StringLiteral(target), with }
                | LifecycleControlAction::Proxy { target: Expr::StringLiteral(target), with },
            ) = &action.kind
            else {
                return;
            };
            let literal = ExpressionFinder::find_all_plain(target).is_empty() && !target.contains("$(");
            if collect && literal && !action.no_error {
                found.push(Handoff {
                    action,
                    target: target.as_str(),
                    with_keys: with.iter().map(|(key, _)| key.clone()).collect(),
                    reach,
                });
            }
        });
    }
    found
}

/// How surely a document's route passes its `initialize`, read without
/// evaluating anything: a `stop` ends only the event, and any other control
/// that does not return (`skip`, `proxy`, `break`, `error`, `retry`, …)
/// leaves the route, under a guard other than a literal `true`/`false` only
/// possibly. The shared analysis ([`InvocationKnowledge::Run`]) takes
/// `initialize` as settled; a caller judging a completion before that event
/// runs must account for it with this.
#[must_use]
pub fn initialize_route(lifecycle: &LifecycleConfig) -> RouteReach {
    event_route(lifecycle.stack(LifecycleSignal::Initialize), RouteReach::Always, &mut |_, _| {})
}

/// The route past one event's `nodes` entered at `route`, calling `visit`
/// with each top-level action the event reaches and how surely. A `stop`
/// ends only the event; any other control that does not return ends the
/// route.
fn event_route<'l>(nodes: &'l [LifecycleNode], route: RouteReach, visit: &mut impl FnMut(&'l LifecycleAction, RouteReach)) -> RouteReach {
    let mut exits = Exits::default();
    let mut live = route;
    for node in nodes {
        if live == RouteReach::Never {
            break;
        }
        if let LifecycleNode::Action(action) = node {
            visit(action, live);
        }
        live = live.min(node_flow(node, &mut exits));
    }
    if !exits.leave {
        route
    } else if live == RouteReach::Never && !exits.stop {
        RouteReach::Never
    } else {
        route.min(RouteReach::Maybe)
    }
}

/// The ways a reached part of an event may end before falling through.
#[derive(Default)]
struct Exits {
    /// A `stop`, which ends only the event.
    stop: bool,
    /// A control that does not return, which ends the route.
    leave: bool,
}

/// How surely control falls through `nodes`, entered for certain.
fn nodes_flow(nodes: &[LifecycleNode], exits: &mut Exits) -> RouteReach {
    let mut live = RouteReach::Always;
    for node in nodes {
        live = live.min(node_flow(node, exits));
        if live == RouteReach::Never {
            break;
        }
    }
    live
}

fn node_flow(node: &LifecycleNode, exits: &mut Exits) -> RouteReach {
    match node {
        LifecycleNode::Action(action) => match &action.kind {
            LifecycleActionKind::LifecycleControl(LifecycleControlAction::Stop) => {
                exits.stop = true;
                RouteReach::Never
            }
            LifecycleActionKind::LifecycleControl(control) if !control.returns() => {
                exits.leave = true;
                RouteReach::Never
            }
            _ => RouteReach::Always,
        },
        LifecycleNode::Conditional(branch) => match static_guard(&branch.when) {
            Some(true) => nodes_flow(&branch.then, exits),
            Some(false) => nodes_flow(&branch.otherwise, exits),
            None => {
                let then = nodes_flow(&branch.then, exits);
                let otherwise = nodes_flow(&branch.otherwise, exits);
                if then == otherwise { then } else { RouteReach::Maybe }
            }
        },
    }
}

/// Whether an action of `signals`' stacks other than `call` writes what the
/// walk cannot list.
fn unknown_besides(lifecycle: &LifecycleConfig, signals: &[LifecycleSignal], call: &LifecycleAction) -> bool {
    let mut found = false;
    for signal in signals {
        for_each_action(lifecycle.stack(*signal), &mut |action| {
            found |= !std::ptr::eq(action, call)
                && darkmatter::lifecycle::writes_unknown_files(&[LifecycleNode::Action(action.clone())]);
        });
    }
    found
}

/// [`controls`] without `call` and without any `prep`, which never recovers
/// from a failure for its caller.
fn recovers_besides(lifecycle: &LifecycleConfig, signals: &[LifecycleSignal], call: &LifecycleAction) -> bool {
    let mut found = false;
    for signal in signals {
        let entry = matches!(signal, LifecycleSignal::Initialize | LifecycleSignal::Start);
        for_each_action(lifecycle.stack(*signal), &mut |action| {
            if std::ptr::eq(action, call) {
                return;
            }
            if let LifecycleActionKind::LifecycleControl(control) = &action.kind {
                found |= match control {
                    LifecycleControlAction::Stop
                    | LifecycleControlAction::Resume { .. }
                    | LifecycleControlAction::Defer { .. }
                    | LifecycleControlAction::Prep { .. } => false,
                    LifecycleControlAction::Error { .. } => entry,
                    _ => true,
                };
            }
        });
    }
    found
}

/// The keys of a caller's `default-values` declaration: each is a fallback
/// it hands down.
fn fallback_keys(declaration: Option<&Value>) -> impl Iterator<Item = String> + '_ {
    declaration.and_then(Value::as_object).into_iter().flat_map(|defaults| defaults.keys().cloned())
}

impl PreflightGraph {
    /// Whether the root's `start`, a container's `initialize` or `start`,
    /// or a prompt document's `initialize` or `start` calls a literal target
    /// with `prep` or `proxy` that its route can reach: a target the completion barrier
    /// ([`super::SequenceCheck::completion_refusal`]) judges.
    #[must_use]
    pub fn has_entry_handoff(&self) -> bool {
        let entry = [LifecycleSignal::Initialize, LifecycleSignal::Start];
        self.root_lifecycle.as_ref().is_some_and(|root| !entry_handoffs(root, &[LifecycleSignal::Start]).is_empty())
            || self.container_lifecycles.iter().any(|lifecycle| !entry_handoffs(lifecycle, &entry).is_empty())
            || self.prompt_documents.iter().any(|document| {
                let frontmatter = crate::composition::prepare::frontmatter_to_value(document.markdown.frontmatter());
                crate::composition::parse_lifecycle_config(&frontmatter, &document.path)
                    .is_ok_and(|lifecycle| !entry_handoffs(&lifecycle, &entry).is_empty())
            })
    }
}
