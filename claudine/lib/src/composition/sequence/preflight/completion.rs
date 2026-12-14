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
//! first. It reads no file the walk did not read and runs nothing.
//! Under [`CompletionCheck::Facts`] it keeps those facts and prepares no
//! schema: a dry run judges them with [`CheckedCompletion::analyze`] against
//! the launch schema its own preview already prepared.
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
use darkmatter::lifecycle::actions::{LifecycleActionKind, LifecycleControlAction, LifecycleNode, for_each_action};
use darkmatter::lifecycle::prompt_completion::{
    CompletionInputs, InvocationKnowledge, PromptMode, RecoveryAvailability, RequiredPropertyCertainty,
    RequiredPropertyFinding, analyze_completion, pending_keys,
};
use darkmatter::markdown::schemas::EffectiveSchema;
use serde_json::{Map, Value};

use super::check::CheckedTask;
use super::{GroupExecution, PreflightAction, PreflightGraph, PreflightStep, PreflightTask, TaskIdentity};
use crate::composition::lifecycle::LifecycleSignal;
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
    /// for it and [`CheckedCompletion::findings`] stays empty.
    Facts,
    /// The facts and their findings, each prompt's schema prepared under the
    /// call's inputs.
    Findings,
}

/// The completion analysis of one checked prompt occurrence: an explicit
/// prompt task (or the prompt a `task:` file names), or a root body step.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CheckedCompletion {
    /// The prompt whose completion is judged: the task's document, or the
    /// root sequence for a body step.
    pub document: std::path::PathBuf,
    /// [`Self::analyze`] against the schema the walk prepared for the
    /// occurrence ([`CompletionCheck::Findings`]); empty under
    /// [`CompletionCheck::Facts`]. An [`Severity::Error`] finding is a
    /// refusal at the task's own admission point, once its turn comes with
    /// these facts.
    pub findings: Vec<RequiredPropertyFinding>,
    /// Whether an error finding refuses the whole run before its first
    /// task: the visit is guaranteed (no `when:` on it or an enclosing
    /// container, no loop, nothing before it with an unknown effect), and
    /// no enclosing container's hook can skip, hand off, retry, or stop
    /// first.
    pub decisive: bool,
    facts: OccurrenceFacts,
}

impl CheckedCompletion {
    /// [`analyze_completion`] for this occurrence as a run's attempt
    /// ([`InvocationKnowledge::Run`]) in the target's mode against `schema`,
    /// the prompt's effective launch schema, with every key an earlier task,
    /// an enclosing container's entry event, or a late `with:` may supply
    /// counted as pending.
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
}

impl OccurrenceFacts {
    fn analyze(&self, schema: &EffectiveSchema) -> Vec<RequiredPropertyFinding> {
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
        // key: nothing is certain past it.
        if self.unknown {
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
    /// Owner inputs the run still asks for.
    pub(super) missing_inputs: BTreeSet<String>,
    /// `root_ordinals[i]` is root plan step `i`'s authored position.
    pub(super) root_ordinals: &'a [usize],
    /// The walk read the whole graph and recorded no failure: anything less
    /// and no occurrence is decisive.
    pub(super) clean: bool,
    /// Whether to prepare each prompt's schema and judge it here
    /// ([`CompletionCheck::Findings`]) or only keep the facts.
    pub(super) findings: bool,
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
}

impl Reach {
    fn decisive(&self) -> bool {
        self.guaranteed && !self.averted && !self.unknown
    }
}

/// The keys a task may write for the tasks after it; `None` when unknown.
type Writes = Option<BTreeSet<String>>;

fn join(into: &mut Writes, more: Writes) {
    match (into.as_mut(), more) {
        (Some(into), Some(more)) => into.extend(more),
        _ => *into = None,
    }
}

/// Attach a [`CheckedCompletion`] to every prompt occurrence in `tasks`.
pub(super) fn attach_completion(tasks: &mut [CheckedTask], facts: &CompletionFacts<'_>) {
    let index: HashMap<TaskIdentity, usize> =
        tasks.iter().enumerate().map(|(slot, task)| (task.site.identity.clone(), slot)).collect();
    let mut walk = Walk { facts, tasks, index };
    let root_lifecycle = facts.graph.root_lifecycle.clone().unwrap_or_default();
    let root_frontmatter = facts.root.markdown.frontmatter().as_map();
    let mut reach = Reach {
        // `initialize` settled before the check, and `start` fires after it:
        // what either writes may be what a task reads.
        written: entry_writes(&root_lifecycle).into_iter().chain(facts.root_initialize_writes.iter().cloned()).collect(),
        unknown: false,
        guaranteed: !root_frontmatter.contains_key("loop"),
        // A refusal before the first task is the root's `blocked`; its
        // `success` and `cancelled` never run for it.
        averted: !facts.clean
            || controls(&root_lifecycle, &[LifecycleSignal::Start, LifecycleSignal::Failure, LifecycleSignal::Finalize, LifecycleSignal::Loop]),
    };
    for (position, step) in facts.graph.steps.iter().enumerate() {
        let ordinal = facts.root_ordinals.get(position).copied().unwrap_or(position);
        let writes = walk.step(step, TaskIdentity::root(ordinal), &reach, true);
        match writes {
            Some(writes) => reach.written.extend(writes),
            None => reach.unknown = true,
        }
    }
}

struct Walk<'a, 'f> {
    facts: &'a CompletionFacts<'f>,
    tasks: &'a mut [CheckedTask],
    index: HashMap<TaskIdentity, usize>,
}

impl Walk<'_, '_> {
    /// Visit one step; `root` says whether a body step composes the root.
    fn step(&mut self, step: &PreflightStep, identity: TaskIdentity, reach: &Reach, root: bool) -> Writes {
        match &step.task {
            Some(task) => self.task(task, identity, reach),
            None => {
                // A nested body step composes its container's document with
                // that document's events masked; it is left to its turn.
                if root && let Some(&slot) = self.index.get(&identity) {
                    let checked = &self.tasks[slot];
                    if checked.executable.is_none() && checked.site.frames.is_empty() {
                        let mut here = reach.clone();
                        here.guaranteed &= checked.item.get("when").is_none_or(Value::is_null);
                        let completion = self.root_body(&self.tasks[slot], &here);
                        self.tasks[slot].completion = completion;
                    }
                }
                Some(BTreeSet::new())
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
        here.averted |= nodes_control(&setup, true);
        let mut writes: Writes = Some(written_keys(&setup).into_iter().chain(written_keys(&teardown)).collect());
        match &task.action {
            PreflightAction::Prompt { path, .. } => {
                if let Some(&slot) = self.index.get(&identity) {
                    let completion = self.prompt(&self.tasks[slot], &here);
                    self.tasks[slot].completion = completion;
                }
                let mut own = HashSet::new();
                if let Some(document) = self.facts.graph.prompt_document(path)
                    && let Value::Object(frontmatter) = crate::composition::prepare::frontmatter_to_value(document.markdown.frontmatter())
                {
                    super::providers::collect_events_written_keys(&frontmatter, path, &LifecycleSignal::ALL, &mut own);
                }
                join(&mut writes, Some(own.into_iter().collect()));
            }
            PreflightAction::SideEffect { action, .. } => {
                let mut own = HashSet::new();
                super::providers::collect_side_effect_written_keys(action, &task.origin_path, &mut own);
                join(&mut writes, Some(own.into_iter().collect()));
            }
            PreflightAction::Shell { .. } => {}
            PreflightAction::Deferred(_) => writes = None,
            PreflightAction::Group(group) => {
                let inner = container_reach(&here, &group.lifecycle, group.loop_config.is_some());
                join(&mut writes, Some(all_writes(&group.lifecycle)));
                // Parallel legs start from the common pre-group state: one
                // leg's writes never establish another's.
                let mut serial = inner.clone();
                for (position, leg) in group.tasks.iter().enumerate() {
                    let from = if group.execution == GroupExecution::Serial { &serial } else { &inner };
                    let leg_writes = self.task(leg, identity.group_leg(position), &from.clone());
                    match &leg_writes {
                        Some(keys) => serial.written.extend(keys.iter().cloned()),
                        None => serial.unknown = true,
                    }
                    join(&mut writes, leg_writes);
                }
            }
            PreflightAction::Sequence(sequence) => {
                let mut inner = container_reach(&here, &sequence.lifecycle, sequence.loop_config.is_some());
                join(&mut writes, Some(all_writes(&sequence.lifecycle)));
                for step in &sequence.steps {
                    let child = self.step(step, identity.sequence_child(step.index), &inner, false);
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
        let mut pending = here.written.clone();
        pending.extend(task.with_late.iter().cloned());
        let mode = task.prompt_mode.unwrap_or_else(|| document.mode());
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
        };
        let (findings, facts) = self.analyze(analysis, here)?;
        let decisive = here.decisive() && task.failures.is_empty() && task.turn_writes.is_none();
        Some(CheckedCompletion { document: path.to_path_buf(), findings, decisive, facts })
    }

    /// A root body step: the root document composed as a prompt with its
    /// events masked for the body run (the CLI's `mask_body_events`), so it
    /// neither fires `start` nor recovers on its own. The root's hooks run at
    /// container scope and are the walk's enclosing facts.
    fn root_body(&self, task: &CheckedTask, here: &Reach) -> Option<CheckedCompletion> {
        let root = self.facts.root;
        let Value::Object(authored) = crate::composition::prepare::frontmatter_to_value(root.markdown.frontmatter()) else {
            return None;
        };
        let mut values = authored.clone();
        if let Some(Value::Object(setters)) = self.facts.caller_layers.and_then(|layers| layers.set_overrides.as_ref()) {
            values.extend(setters.iter().map(|(key, value)| (key.clone(), value.clone())));
        }
        let mode = if authored.get("prompt").is_some_and(Value::is_string) {
            CompositionMode::InlineFrontmatterPrompt
        } else {
            CompositionMode::ChainedDocument
        };
        let masked = LifecycleConfig::default();
        let records = self.facts.caller_layers.map(|layers| layers.caller_input_records.clone()).unwrap_or_default();
        let analysis = Occurrence {
            source: root,
            authored: &authored,
            values: Value::Object(values),
            lifecycle: masked,
            mode,
            runs_start: false,
            recovery: RecoveryAvailability::NONE,
            pending: here.written.clone(),
            records: &records,
        };
        let (findings, facts) = self.analyze(analysis, here)?;
        let decisive = here.decisive() && task.failures.is_empty() && task.turn_writes.is_none();
        Some(CheckedCompletion { document: root.resolved_path.clone(), findings, decisive, facts })
    }

    /// The occurrence's facts and, when the request asks for them, its
    /// findings against the schema prepared here; `None` when that schema
    /// cannot be prepared or the document declares none.
    fn analyze(&self, occurrence: Occurrence<'_>, here: &Reach) -> Option<(Vec<RequiredPropertyFinding>, OccurrenceFacts)> {
        let mut pending = occurrence.pending;
        pending.extend(self.facts.missing_inputs.iter().cloned());
        pending.extend(pending_keys(&occurrence.values));
        let facts = OccurrenceFacts {
            authored_keys: occurrence.authored.keys().cloned().collect(),
            authored_prompt: occurrence.authored.get("prompt").and_then(Value::as_str).map(str::to_owned),
            values: occurrence.values,
            lifecycle: occurrence.lifecycle,
            mode: occurrence.mode,
            runs_start: occurrence.runs_start,
            recovery: occurrence.recovery,
            pending,
            unknown: here.unknown,
        };
        if !self.facts.findings {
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
}

/// The reach inside a container entered at `outer`: its entry events write
/// first, any control in its events may avert a child's failure, and a loop
/// makes no visit of a pass certain.
fn container_reach(outer: &Reach, lifecycle: &LifecycleConfig, looping: bool) -> Reach {
    let mut inner = outer.clone();
    inner.written.extend(entry_writes(lifecycle));
    inner.guaranteed &= !looping && lifecycle.stacks.loop_gate.is_empty();
    inner.averted |= controls(lifecycle, &LifecycleSignal::ALL);
    inner
}

/// The keys a container's `initialize` and `start` write: both fire before
/// its first child.
fn entry_writes(lifecycle: &LifecycleConfig) -> BTreeSet<String> {
    [LifecycleSignal::Initialize, LifecycleSignal::Start].iter().flat_map(|signal| written_keys(lifecycle.stack(*signal))).collect()
}

fn all_writes(lifecycle: &LifecycleConfig) -> BTreeSet<String> {
    LifecycleSignal::ALL.iter().flat_map(|signal| written_keys(lifecycle.stack(*signal))).collect()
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
