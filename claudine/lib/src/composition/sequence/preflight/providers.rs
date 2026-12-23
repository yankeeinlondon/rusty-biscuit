//! Per-task provider prediction: what preflight can say about the provider
//! each `prompt:` task launches before anything launches.
//!
//! A task's `agent`/`model` come, lowest first, from its prompt document's
//! frontmatter, the sequence's live defined values, and the task's `with`.
//! Fallbacks apply when these layers leave a key unset. Prediction reads them
//! the way the launch will, but only what is knowable now: a value is
//! evaluated against early-binding state only, and one that needs a later
//! output, loop or group values, `current.*`, a runtime-written key, or a shell
//! substitution is left for the launch. Nothing here runs a lifecycle action, a
//! shell, or a provider, composes a body, or refreshes a model catalog. An
//! ordinary expression error in a value that reads none of those is a typed
//! failure, whichever layer wrote it.
//!
//! The launch-time rebuild stays authoritative: a prediction gates the run,
//! names the provider on review and preflight rows, and fails a task naming an
//! unusable provider before any task starts. See
//! `claudine/docs/topics/flow-control/sequences.md` → *Phase 1 — Static
//! preflight*.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use darkmatter::markdown::FrontmatterMap;
use darkmatter::markdown::compose::SharedFrontmatter;
use darkmatter::markdown::compose::shell_expansion::template::{
    DeferredShellRoots, derived_deferred_keys, value_read_roots,
};
use serde_json::{Map, Value};

use super::shape::first_target_identity_root;

/// Advisory emitted when a task's agent cannot be determined from defined
/// values or defaults alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAdvisory {
    /// An eligible runtime write may supply the agent.
    ConditionalSet,
    /// A deferred target is unreadable and no upstream value names an agent.
    UnverifiableTarget,
}

impl AgentAdvisory {
    /// Registered diagnostic code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::ConditionalSet => "composition.agent_conditional_set",
            Self::UnverifiableTarget => "composition.agent_unverifiable_target",
        }
    }

    /// The advisory as a `detail.reason` token of its `agent/missing` event.
    pub const fn token(self) -> &'static str {
        match self {
            Self::ConditionalSet => "conditional_set",
            Self::UnverifiableTarget => "unverifiable_target",
        }
    }

    /// Summary shown at the task whose agent is unknown.
    pub const fn message(self) -> &'static str {
        match self {
            Self::ConditionalSet => "This task relies on a runtime set to supply its agent.",
            Self::UnverifiableTarget => "The target is resolved at execution time and no upstream value supplies an agent.",
        }
    }
}

pub(super) fn initializer_agent(
    nodes: &[darkmatter::lifecycle::actions::LifecycleNode],
    mut evidence: Option<HintSource>,
    origin: &Path,
) -> Option<HintSource> {
    use darkmatter::lifecycle::actions::{LifecycleActionKind, LifecycleNode, WithValue};
    for node in nodes {
        match node {
            LifecycleNode::Action(action) => {
                if let LifecycleActionKind::RuntimeSet(set) = &action.kind
                    && let Some(value) = set.get("agent")
                {
                    evidence = (!matches!(value, WithValue::Null)).then(|| HintSource {
                        layer: HintLayer::Document, source_path: origin.to_path_buf(),
                        property: action.path.to_string(),
                    });
                }
            }
            LifecycleNode::Conditional(branch) => {
                let otherwise = initializer_agent(&branch.otherwise, evidence.clone(), origin);
                evidence = initializer_agent(&branch.then, evidence, origin).or(otherwise);
            }
        }
    }
    evidence
}

/// The selection keys a prediction reads.
pub const SELECTION_KEYS: [&str; 2] = ["agent", "model"];

/// The roots no value is known for at preflight: [`super::SEQUENCE_LATE_ROOTS`]
/// plus `current`, which is read when the task runs.
const PREDICTION_LATE_ROOTS: [&str; 4] = ["seq", crate::composition::reserved::LOOP_ROOT, "group", "current"];

/// Which layer supplied a task's hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintLayer {
    /// The prompt document's own frontmatter.
    Document,
    /// The task's `with:`.
    With,
    /// A caller `key=value` / `--set` setter.
    CallerSetter,
    /// A call's `with:` value that a called document's body step receives
    /// beside the caller's setters, ranking with them.
    CallInput,
    /// A defined value inherited from the enclosing document.
    Defined,
}

impl HintLayer {
    /// Whether the layer ranks with the caller's setters: above the called
    /// document's own value and any runtime write of the key.
    pub fn ranks_as_setter(self) -> bool {
        matches!(self, Self::CallerSetter | Self::CallInput)
    }
}

/// Where a hint was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintSource {
    #[allow(missing_docs)]
    pub layer: HintLayer,
    /// The file that wrote the hint; the sequence source for a caller setter.
    pub source_path: PathBuf,
    /// The source-rooted property (`agent`, `tasks[1].with.agent`).
    pub property: String,
}

/// Why a hint waits for the launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchDecision {
    /// It reads `seq`, `loop`, `group`, or `current`, or a value derived from one.
    LateValue,
    /// It reads a key a lifecycle `set` or `side_effect` may write first, or is
    /// such a key.
    RuntimeWritten,
    /// It, or a value it reads, is a `$( … )` shell substitution.
    ShellSubstitution,
}

/// What preflight knows about one selection key of one task.
#[derive(Debug, Clone, PartialEq)]
pub enum HintState {
    /// No layer sets the key.
    Absent,
    /// Known now: the value the launch reads unless a runtime write replaces it.
    Static {
        /// The evaluated value, in the shape `agent:`/`model:` accept.
        value: Value,
        #[allow(missing_docs)]
        source: HintSource,
    },
    /// Decided by the composition at the task's turn.
    DecidedAtLaunch {
        #[allow(missing_docs)]
        source: HintSource,
        #[allow(missing_docs)]
        reason: LaunchDecision,
    },
    /// An otherwise static value whose evaluation failed, or that reads a
    /// task `with` entry whose evaluation failed (`source` then names that
    /// entry). An expression error is never a late value.
    Failed {
        #[allow(missing_docs)]
        source: HintSource,
        /// The typed evaluation failure.
        cause: crate::composition::lifecycle_context::LifecycleCause,
    },
    /// The value reads the provider identity it selects (`env.AGENT`,
    /// `env.MODEL`, `ctx.agent`, `ctx.model`).
    Circular {
        #[allow(missing_docs)]
        source: HintSource,
        /// The identity path the value reads.
        variable: String,
    },
    /// A static `agent: []` from the prompt document or the task's `with`.
    /// The launch schema requires an `agent` list to have at least one entry,
    /// so the task would otherwise pass selection and fail when it starts,
    /// after earlier tasks ran. A caller setter's `[]` is no hint instead.
    EmptyAgentList {
        #[allow(missing_docs)]
        source: HintSource,
    },
}

/// A task's predicted `agent` and `model`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderPrediction {
    #[allow(missing_docs)]
    pub agent: HintState,
    #[allow(missing_docs)]
    pub model: HintState,
    /// The authored reads of the templated `agent` and `model` values, one
    /// closure per owner that supplied them, recorded as the prediction is
    /// built. Once the whole graph is known, preflight checks whether these
    /// read a key the graph's lifecycle writes, including one with no value
    /// before that write. Empty for a literal hint.
    pub(crate) dependencies: Vec<DependencyScope>,
}

/// One owner's part of a prediction's read graph: `entry` and every key it
/// reads, directly or through other keys of the same owner, with the
/// authored value that owner gives it. A name is only ever looked up in the
/// owner that evaluates it, so two owners' same-named keys never meet.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DependencyScope {
    /// The value the closure starts from: a selection key, or a synthetic
    /// `\0with.<key>` entry no frontmatter key can name.
    pub(crate) entry: String,
    pub(crate) values: Vec<(String, Value)>,
    /// `None` for a selection value's own closure. `Some(key)` for the
    /// sequence-scope closure of the task `with:` entry `key` that a document
    /// closure reads: when it reaches a runtime write, the document closure's
    /// read of `key` does too.
    pub(crate) feeds: Option<String>,
}

impl DependencyScope {
    pub(crate) fn reaches(&self, marked: &HashSet<String>) -> bool {
        let no_roots = DeferredShellRoots::new(std::iter::empty::<&str>());
        marked.contains(&self.entry)
            || derived_deferred_keys(self.values.iter().map(|(key, value)| (key, value)), &no_roots, marked)
                .contains(&self.entry)
    }
}

/// The three classes a prompt task's provider falls into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskProviderClass {
    /// The task's own static `agent`.
    Predicted,
    /// The task's own `agent`, decided when it launches.
    DecidedAtLaunch,
    /// No `agent` of its own (absent, a static `null`, or a caller setter's
    /// `[]`): an enclosing sequence's, a review choice, or none.
    Missing,
}

impl ProviderPrediction {
    /// The task's class, from its `agent` as the canonical hint parser reads
    /// it: a static `null`, or a caller setter's `[]`, is no hint, so the task
    /// is [`TaskProviderClass::Missing`] like one with no `agent` at all (an
    /// empty string is an invalid name, still its own hint). A failed or
    /// circular `agent`, or a document or `with` `[]`, is its own hint,
    /// so it is [`TaskProviderClass::Predicted`]; [`Self::failure`] reports it.
    #[must_use]
    pub fn class(&self) -> TaskProviderClass {
        match &self.agent {
            HintState::Absent => TaskProviderClass::Missing,
            HintState::Static { value, .. } if !crate::composition::hints::agent_value_names_a_hint(value) => {
                TaskProviderClass::Missing
            }
            HintState::DecidedAtLaunch { .. } => TaskProviderClass::DecidedAtLaunch,
            HintState::Static { .. }
            | HintState::Failed { .. }
            | HintState::Circular { .. }
            | HintState::EmptyAgentList { .. } => TaskProviderClass::Predicted,
        }
    }

    /// The first `agent`/`model` hint that cannot decide a launch: a failed,
    /// circular, or empty-list one. A circular hint stops mattering when a
    /// higher-precedence source (a provider flag for `agent`; `--model` or a
    /// model variable for `model`) decides its key, which the caller applies.
    #[must_use]
    pub fn failure(&self) -> Option<&HintState> {
        [&self.agent, &self.model]
            .into_iter()
            .find(|state| {
                matches!(state, HintState::Failed { .. } | HintState::Circular { .. } | HintState::EmptyAgentList { .. })
            })
    }

    /// The task's own static hints as a frontmatter mapping, which the
    /// canonical selection-hint parser reads exactly as it reads a document's.
    /// A key decided at launch or absent is omitted.
    #[must_use]
    pub fn static_hints(&self) -> Map<String, Value> {
        let mut hints = Map::new();
        for (key, state) in SELECTION_KEYS.iter().zip([&self.agent, &self.model]) {
            if let HintState::Static { value, .. } = state {
                hints.insert((*key).to_string(), value.clone());
            }
        }
        hints
    }

    /// Move a static, failed, or empty-list hint that reads a key the graph writes at
    /// runtime, or that is such a key, to the launch.
    pub(crate) fn defer_runtime_written(&mut self, written: &HashSet<String>) {
        let marked = (!self.dependencies.is_empty()).then(|| {
            let mut marked = written.clone();
            for scope in &self.dependencies {
                if let Some(fed) = &scope.feeds
                    && scope.reaches(written)
                {
                    marked.insert(fed.clone());
                }
            }
            marked
        });
        for (key, state) in SELECTION_KEYS.iter().zip([&mut self.agent, &mut self.model]) {
            let reads_written = marked.as_ref().is_some_and(|marked| self.dependencies.iter().any(|scope| {
                scope.feeds.is_none()
                    && (scope.entry == *key || scope.entry.strip_prefix("\0with.") == Some(*key))
                    && scope.reaches(marked)
            }));
            // A `with` entry or an invocation setter is the task's winning
            // value, above any runtime write of the same key.
            let explicit = matches!(state, HintState::Static { source, .. }
                if source.layer == HintLayer::With || source.layer.ranks_as_setter());
            if !(reads_written || (written.contains(*key) && !explicit)) {
                continue;
            }
            if let HintState::Static { source, .. }
            | HintState::Failed { source, .. }
            | HintState::EmptyAgentList { source } = state
            {
                *state = HintState::DecidedAtLaunch {
                    source: source.clone(),
                    reason: LaunchDecision::RuntimeWritten,
                };
            }
        }
    }
}

pub(super) fn apply_agent_evidence(prediction: &mut ProviderPrediction, evidence: Option<HintSource>) -> Option<AgentAdvisory> {
    // A caller setter (`agent=null`, `agent=[]`) is the task's winning
    // `agent`, above any runtime write, so no `set` can supply one at launch.
    let setter_wins = matches!(&prediction.agent, HintState::Static { source, .. } if source.layer.ranks_as_setter());
    let source = evidence.filter(|_| !setter_wins && prediction.class() == TaskProviderClass::Missing)?;
    prediction.agent = HintState::DecidedAtLaunch { source, reason: LaunchDecision::RuntimeWritten };
    Some(AgentAdvisory::ConditionalSet)
}

/// The layers one prompt task's hints are read from.
pub(crate) struct HintLayers<'a> {
    /// The prompt document's authored frontmatter, borrowed from the loaded
    /// document.
    pub(crate) document: &'a FrontmatterMap,
    pub(crate) document_path: &'a Path,
    /// The task's `with`, as authored.
    pub(crate) with: &'a Map<String, Value>,
    /// The `with` entries preflight evaluated against early-binding state.
    pub(crate) with_evaluated: &'a Map<String, Value>,
    /// The `with` keys preflight did not evaluate: those that read a late
    /// value, and those in `with_failed`.
    pub(crate) with_deferred: &'a [String],
    /// The `with` entries whose early evaluation failed, with the cause. A
    /// selection input that reads one is [`HintState::Failed`], not late.
    pub(crate) with_failed: &'a HashMap<String, crate::composition::lifecycle_context::LifecycleCause>,
    /// The file that authored `with`, and the task's source-rooted property.
    pub(crate) with_origin: &'a Path,
    pub(crate) task_property: &'a str,
    /// The early-binding state the `with` values read.
    pub(crate) step_frontmatter: &'a SharedFrontmatter,
    /// The authored values of the keys [`Self::step_frontmatter`] holds as
    /// prepared values: what a dependency closure follows in their place.
    pub(crate) step_authored: &'a Map<String, Value>,
    /// The invocation's setters, which outrank every other input.
    pub(crate) caller_setters: &'a Map<String, Value>,
    /// The tier of each [`Self::caller_setters`] key, when the layers came
    /// from a call: an `Input` key is that call's `with:`, not a setter.
    pub(crate) caller_tiers: Option<&'a std::collections::BTreeMap<String, darkmatter::markdown::compose::SourceTier>>,
    /// The calling scope's live state the document inherits, below its own
    /// frontmatter. Always data: a value here is never evaluated.
    pub(crate) inherited: &'a Map<String, Value>,
    /// Who wrote each [`Self::inherited`] value, when the call recorded it:
    /// an inherited hint is attributed to that document.
    pub(crate) inherited_sources: Option<&'a darkmatter::markdown::compose::ValueSources>,
    /// The sequence source, which a caller setter, or an inherited value with
    /// no recorded writer, is attributed to.
    pub(crate) sequence_path: &'a Path,
}

/// Predict one prompt task's `agent` and `model` from `layers`.
///
/// `evaluate` resolves a document value's `{{ … }}` spans against the
/// document's early-binding state (its frontmatter under the evaluated `with`
/// and the caller's setters); it is called only for a value that reads
/// nothing late, nothing circular, and no shell substitution. Its inner error
/// is the value's evaluation failure, which the prediction records; an inner
/// `None` is a value the evaluation could not settle, decided at launch; its outer
/// error is a resolution context that could not be built, which fails
/// preflight.
///
/// A hint written as a literal (no `{{` and no `$(`) is classified before
/// any state is built: a caller setter, a literal `with` entry, and a literal
/// document value build no prediction state at all. Only a document value
/// that reads something builds the layered state its reads are classified
/// over, and only one that is then evaluated builds the early-binding state;
/// each is built at most once per task, fresh for that task.
///
/// ## Errors
///
/// `evaluate`'s outer error, unchanged.
pub(crate) fn predict(
    layers: &HintLayers<'_>,
    evaluate: &mut Evaluator<'_>,
) -> Result<ProviderPrediction, crate::composition::CompositionError> {
    let mut dependencies = Vec::new();
    let mut states = PredictionStates::default();
    let agent = reject_empty_agent_list(predict_key("agent", layers, &mut states, &mut dependencies, evaluate)?);
    let model = predict_key("model", layers, &mut states, &mut dependencies, evaluate)?;
    Ok(ProviderPrediction { agent, model, dependencies })
}

/// The frontmatter-sized states a document hint that reads an expression
/// needs, built on first use and shared by the task's two keys.
#[derive(Default)]
struct PredictionStates {
    /// The authored layers, `with` over the caller over the document: what
    /// a document value's reads are classified over.
    authored: Option<Map<String, Value>>,
    /// The early-binding state a document value is evaluated against: the
    /// document's stored text under the evaluated `with` and the setters.
    early: Option<Map<String, Value>>,
}

impl PredictionStates {
    fn authored(&mut self, layers: &HintLayers<'_>) -> &Map<String, Value> {
        self.authored.get_or_insert_with(|| {
            crate::note_work!(PredictionStateBuild);
            let mut state = layers.inherited.clone();
            state.extend(layers.document.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())));
            state.extend(layers.with.iter().map(|(k, v)| (k.clone(), v.clone())));
            state.extend(layers.caller_setters.iter().map(|(k, v)| (k.clone(), v.clone())));
            state
        })
    }

    fn early(&mut self, layers: &HintLayers<'_>) -> &Map<String, Value> {
        self.early.get_or_insert_with(|| {
            crate::note_work!(PredictionStateBuild);
            let mut state = layers.inherited.clone();
            state.extend(layers.document.iter().filter(|(_, value)| !value.is_null())
                .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value))));
            state.extend(layers.with_evaluated.iter().map(|(key, value)| (key.clone(), value.clone())));
            state.extend(layers.caller_setters.iter().map(|(key, value)| (key.clone(), value.clone())));
            state
        })
    }
}

/// See [`HintState::EmptyAgentList`].
fn reject_empty_agent_list(state: HintState) -> HintState {
    match state {
        HintState::Static { value: Value::Array(entries), source }
            if entries.is_empty() && !source.layer.ranks_as_setter() =>
        {
            HintState::EmptyAgentList { source }
        }
        other => other,
    }
}

/// What [`predict`] evaluates a document value with.
pub(crate) type Evaluator<'a> = dyn FnMut(&Value, &Map<String, Value>) -> EvaluatedHint + 'a;

/// One [`Evaluator`] result: `Ok(Ok(Some(value)))` is the value,
/// `Ok(Ok(None))` an evaluation that left something as written (a check's
/// read of a file the run writes first), known only at launch.
pub(crate) type EvaluatedHint = Result<
    Result<Option<Value>, crate::composition::lifecycle_context::LifecycleCause>,
    crate::composition::CompositionError,
>;

fn predict_key(
    key: &str,
    layers: &HintLayers<'_>,
    states: &mut PredictionStates,
    dependencies: &mut Vec<DependencyScope>,
    evaluate: &mut Evaluator<'_>,
) -> Result<HintState, crate::composition::CompositionError> {
    if let Some(value) = layers.caller_setters.get(key) {
        let input = layers.caller_tiers.and_then(|tiers| tiers.get(key))
            == Some(&darkmatter::markdown::compose::SourceTier::Input);
        return Ok(HintState::Static {
            value: value.clone(),
            source: HintSource {
                layer: if input { HintLayer::CallInput } else { HintLayer::CallerSetter },
                source_path: layers.sequence_path.to_path_buf(),
                property: key.to_string(),
            },
        });
    }
    if let Some(value) = layers.with.get(key) {
        let source = HintSource {
            layer: HintLayer::With,
            source_path: layers.with_origin.to_path_buf(),
            property: super::property_child(&super::property_child(layers.task_property, "with"), key),
        };
        // `with` values read the enclosing sequence's state, never the
        // document's; a synthetic key keeps the entry apart from a step key of
        // the same name.
        let entry = format!("\u{0}with.{key}");
        let lookup = |name: &str| if name == entry { Some(value) } else { layers.step_frontmatter.get(name) };
        if reads_expression(value) {
            dependencies.push(with_scope(key, value, layers, None));
        }
        let decided = classify_reads(&entry, &lookup, &HashSet::new());
        if let Some(state) = decided.into_state(source.clone()) {
            return Ok(state);
        }
        if let Some(cause) = layers.with_failed.get(key) {
            return Ok(HintState::Failed { source, cause: cause.clone() });
        }
        if layers.with_deferred.iter().any(|deferred| deferred == key) {
            return Ok(HintState::DecidedAtLaunch { source, reason: LaunchDecision::LateValue });
        }
        return Ok(match layers.with_evaluated.get(key) {
            Some(value) => HintState::Static { value: value.clone(), source },
            None => HintState::DecidedAtLaunch { source, reason: LaunchDecision::LateValue },
        });
    }
    let inherited = layers.inherited.get(key).filter(|value| !value.is_null());
    // A document value that names no model (`''`, `[]`) still replaces the
    // inherited one: only `null` or absence lets the caller's value through.
    let Some(value) = layers.document.get(key).filter(|value| !value.is_null()) else {
        // The document leaves the key unset, so the caller's live value
        // fills it, as data.
        return Ok(match inherited {
            Some(value) => HintState::Static {
                value: value.clone(),
                source: HintSource {
                    layer: HintLayer::Defined,
                    source_path: layers
                        .inherited_sources
                        .and_then(|sources| sources.source_of(key))
                        .and_then(|source| source.context().source_path())
                        .map_or_else(|| layers.sequence_path.to_path_buf(), Path::to_path_buf),
                    property: key.to_string(),
                },
            },
            None => HintState::Absent,
        });
    };
    let source = HintSource {
        layer: HintLayer::Document,
        source_path: layers.document_path.to_path_buf(),
        property: key.to_string(),
    };
    // A literal reads nothing, so no layer can make it late, circular, or a
    // failed `with` read: it is the value. Whether it is runtime-written is
    // decided over the whole graph (`defer_runtime_written`).
    if !reads_expression(value) {
        return Ok(HintState::Static { value: value.clone(), source });
    }
    record_document_scopes(key, layers, dependencies);
    let raw_state = states.authored(layers);
    let late_with: HashSet<String> = layers
        .with_deferred
        .iter()
        .filter(|name| !layers.with_failed.contains_key(*name))
        .cloned()
        .collect();
    let decided = classify_reads(key, &|name| raw_state.get(name), &late_with);
    if let Some(state) = decided.into_state(source.clone()) {
        return Ok(state);
    }
    if let Some(failure) = failed_with_read(key, layers, raw_state) {
        return Ok(failure);
    }
    if !contains_expression(value) {
        return Ok(HintState::Static { value: value.clone(), source });
    }
    Ok(match evaluate(value, states.early(layers))? {
        Ok(Some(value)) => HintState::Static { value, source },
        Ok(None) => HintState::DecidedAtLaunch { source, reason: LaunchDecision::LateValue },
        Err(cause) => HintState::Failed { source, cause },
    })
}

/// The sequence-scope closure of the task `with:` entry `key` (`value`),
/// which reads the enclosing sequence's state: a key early binding holds as
/// a prepared value is followed through its authored value, so every link
/// of a derived chain is kept.
fn with_scope(key: &str, value: &Value, layers: &HintLayers<'_>, feeds: Option<String>) -> DependencyScope {
    with_value_scope(key, value, layers.step_authored, layers.step_frontmatter, feeds)
}

/// [`with_scope`] over the step view `step_frontmatter` and the authored
/// values `step_authored` of the keys it holds prepared.
pub(crate) fn with_value_scope(
    key: &str,
    value: &Value,
    step_authored: &Map<String, Value>,
    step_frontmatter: &SharedFrontmatter,
    feeds: Option<String>,
) -> DependencyScope {
    let entry = format!("\u{0}with.{key}");
    let lookup = |name: &str| {
        if name == entry {
            Some(value)
        } else {
            step_authored.get(name).or_else(|| step_frontmatter.get(name))
        }
    };
    DependencyScope { values: read_closure(&entry, &lookup).into_iter().collect(), entry, feeds }
}

/// Record the dependencies of the document value `key`: its closure over the
/// prompt document under the caller's setters, and the sequence-scope closure
/// of each task `with:` entry that closure reads. A `with:` entry no setter
/// replaces has no value in the document scope, since it is evaluated in the
/// sequence's; a document key of the same name is never read in its place.
///
/// Classification keeps reading [`PredictionStates::authored`]; only what a
/// runtime write can reach is recorded here.
fn record_document_scopes(key: &str, layers: &HintLayers<'_>, dependencies: &mut Vec<DependencyScope>) {
    let lookup = |name: &str| {
        layers.caller_setters.get(name).or_else(|| {
            if layers.with.contains_key(name) { None } else {
                layers.document.get(name).filter(|value| !value.is_null()).or_else(|| layers.inherited.get(name))
            }
        })
    };
    let closure = read_closure(key, &lookup);
    let mut fed: BTreeSet<String> = BTreeSet::new();
    for value in closure.values() {
        fed.extend(value_read_roots(value).into_iter().filter(|root| {
            layers.with.get(root).is_some_and(reads_expression)
        }));
    }
    dependencies.push(DependencyScope { entry: key.to_string(), values: closure.into_iter().collect(), feeds: None });
    for name in fed {
        let value = &layers.with[&name];
        dependencies.push(with_scope(&name, value, layers, Some(name.clone())));
    }
}

/// The failure of the first (by name) failed `with` entry `key` of
/// `raw_state` reads, directly or through another key, located at that entry.
/// An entry a caller setter replaces is not read.
fn failed_with_read(key: &str, layers: &HintLayers<'_>, raw_state: &Map<String, Value>) -> Option<HintState> {
    let no_roots = DeferredShellRoots::new(std::iter::empty::<&str>());
    let mut failed: Vec<_> = layers.with_failed.iter().collect();
    failed.sort_by(|left, right| left.0.cmp(right.0));
    failed.into_iter().find_map(|(name, cause)| {
        derived_deferred_keys(raw_state.iter(), &no_roots, &HashSet::from([name.clone()]))
            .contains(key)
            .then(|| HintState::Failed {
                source: HintSource {
                    layer: HintLayer::With,
                    source_path: layers.with_origin.to_path_buf(),
                    property: super::property_child(&super::property_child(layers.task_property, "with"), name),
                },
                cause: cause.clone(),
            })
    })
}

/// What a key's value reads that keeps it from being evaluated now.
enum ReadClass {
    Evaluable,
    Circular(String),
    Late(LaunchDecision),
}

impl ReadClass {
    fn into_state(self, source: HintSource) -> Option<HintState> {
        match self {
            Self::Evaluable => None,
            Self::Circular(variable) => Some(HintState::Circular { source, variable }),
            Self::Late(reason) => Some(HintState::DecidedAtLaunch { source, reason }),
        }
    }
}

/// Classify `key` of the state `lookup` reads by what it reads, directly or
/// through other keys of that state. `late` names keys already known to be
/// late.
///
/// Only `key` and the keys it reaches can change its class, so the
/// classification copies and scans those alone: a step state's other keys,
/// a large `sequence:` list included, are never visited.
fn classify_reads<'v>(
    key: &str,
    lookup: &dyn Fn(&str) -> Option<&'v Value>,
    late: &HashSet<String>,
) -> ReadClass {
    // A literal reads nothing.
    if !lookup(key).is_some_and(reads_expression) {
        return ReadClass::Evaluable;
    }
    let state = read_closure(key, lookup);
    crate::note_work!(PredictionWithStateNodes, crate::work_counters::value_nodes(state.iter()));
    let mut reads = BTreeSet::new();
    let no_roots = DeferredShellRoots::new(std::iter::empty::<&str>());
    let reaches = |marked: &HashSet<String>| -> bool {
        marked.contains(key) || derived_deferred_keys(state.iter(), &no_roots, marked).contains(key)
    };
    // Each key `key` derives from, for naming a circular read.
    for candidate in state.keys() {
        if candidate != key && reaches(&HashSet::from([candidate.clone()])) {
            reads.insert(candidate.trim_start_matches("\u{0}with.").to_string());
        }
    }
    let circular: HashSet<String> = state
        .iter()
        .filter(|(_, value)| value_text(value).is_some_and(|text| first_target_identity_root(&text).is_some()))
        .map(|(name, _)| name.clone())
        .collect();
    if reaches(&circular) {
        let variable = std::iter::once(key)
            .chain(reads.iter().map(String::as_str))
            .filter_map(|name| state.get(name).or_else(|| state.get(&format!("\u{0}with.{name}"))))
            .filter_map(value_text)
            .find_map(|text| first_target_identity_root(&text))
            .unwrap_or_else(|| "env.AGENT".to_string());
        return ReadClass::Circular(variable);
    }
    let shells: HashSet<String> = state
        .iter()
        .filter(|(_, value)| value_text(value).is_some_and(|text| text.contains("$(")))
        .map(|(name, _)| name.clone())
        .collect();
    if reaches(&shells) {
        return ReadClass::Late(LaunchDecision::ShellSubstitution);
    }
    let late_roots = DeferredShellRoots::new(PREDICTION_LATE_ROOTS);
    if derived_deferred_keys(state.iter(), &late_roots, late).contains(key) {
        return ReadClass::Late(LaunchDecision::LateValue);
    }
    ReadClass::Evaluable
}

/// `key` and every key of the state `lookup` reads that `key` reads, directly
/// or through other such keys, with their values.
///
/// A key is followed by the first segment of each variable its value names,
/// which is exactly what [`derived_deferred_keys`] follows, so a scan of the
/// result decides `key` as a scan of the whole state would. A name `lookup`
/// has no value for is a read of a key that does not exist yet, and has
/// nothing to follow.
fn read_closure<'v>(key: &str, lookup: &dyn Fn(&str) -> Option<&'v Value>) -> HashMap<String, Value> {
    let mut closure = HashMap::new();
    let mut pending = vec![key.to_string()];
    while let Some(name) = pending.pop() {
        if closure.contains_key(&name) {
            continue;
        }
        let Some(value) = lookup(&name) else { continue };
        pending.extend(value_read_roots(value).into_iter().filter(|root| !closure.contains_key(root)));
        closure.insert(name, value.clone());
    }
    closure
}

/// Every string of `value`, joined: the text an expression scan reads.
fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Array(_) | Value::Object(_) => Some(value.to_string()),
        _ => None,
    }
}

/// Whether `value` holds a `{{ … }}` span or a `$( … )` substitution: the
/// only forms that read another value. Anything else is a literal.
pub(crate) fn reads_expression(value: &Value) -> bool {
    value_text(value).is_some_and(|text| text.contains("{{") || text.contains("$("))
}

fn contains_expression(value: &Value) -> bool {
    value_text(value).is_some_and(|text| text.contains("{{"))
}

/// Every key a `set` action in `nodes` writes, through both branches of
/// every conditional, with an `fm.` prefix removed. A mapping
/// `set: {agent: codex}` and a call `set('agent', 'codex')` write the same
/// key. Only a parsed action counts: a data property that happens to be
/// named `set` (inside a `with:` or a frontmatter value) writes nothing.
pub fn collect_written_keys(nodes: &[darkmatter::lifecycle::actions::LifecycleNode], written: &mut HashSet<String>) {
    darkmatter::lifecycle::actions::for_each_action(nodes, &mut |action| {
        if let darkmatter::lifecycle::actions::LifecycleActionKind::RuntimeSet(set) = &action.kind {
            written.extend(set.iter().map(|(key, _)| key.strip_prefix("fm.").unwrap_or(key).to_string()));
        }
    });
}

/// [`collect_written_keys`] over `config`'s `signals` stacks.
pub(crate) fn collect_config_written_keys(
    config: &crate::composition::LifecycleConfig,
    signals: &[crate::composition::lifecycle::LifecycleSignal],
    written: &mut HashSet<String>,
) {
    for signal in signals {
        collect_written_keys(config.stack(*signal), written);
    }
}

/// [`collect_written_keys`] over the `signals` events of the document or
/// container mapping `frontmatter`, authored in `origin`, including the
/// `loop:` block's gate when `signals` holds [`LifecycleSignal::Loop`]. A
/// mapping whose events do not parse writes nothing here: its parse
/// failure is reported where the walk reads it.
///
/// [`LifecycleSignal::Loop`]: crate::composition::lifecycle::LifecycleSignal::Loop
pub(crate) fn collect_events_written_keys(
    frontmatter: &Map<String, Value>,
    origin: &Path,
    signals: &[crate::composition::lifecycle::LifecycleSignal],
    written: &mut HashSet<String>,
) {
    use crate::composition::lifecycle::LifecycleSignal;
    let events: Map<String, Value> = signals
        .iter()
        .filter(|signal| **signal != LifecycleSignal::Loop)
        .filter_map(|signal| frontmatter.get_key_value(signal.property_name()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if !events.is_empty()
        && let Ok(config) = crate::composition::parse_lifecycle_config(&Value::Object(events), origin)
    {
        collect_config_written_keys(&config, signals, written);
    }
    if signals.contains(&LifecycleSignal::Loop)
        && let Some(Value::Object(block)) = frontmatter.get("loop")
        && let Ok(gate) = crate::composition::lifecycle::parse_loop_gate(block, origin, "loop", &darkmatter::lifecycle::AuthoredOrder::default())
    {
        collect_written_keys(&gate, written);
    }
}

/// The keys a container's rows write before the walk reaches them: each
/// `side_effect:` row's one-verb action ([`collect_side_effect_written_keys`]),
/// and every event of an inline group (`group:`) or inline list
/// (`sequence: [...]`) row, with that container's own rows. `container` is a
/// sequence document, an inline list's task entry, or a group object,
/// authored in `origin`; its rows are its `sequence:` or `tasks:` list.
pub(crate) fn collect_rows_written_keys(container: &Map<String, Value>, origin: &Path, written: &mut HashSet<String>) {
    use crate::composition::lifecycle::LifecycleSignal;
    let rows = ["sequence", "tasks"].into_iter().filter_map(|key| container.get(key).and_then(Value::as_array)).flatten();
    for row in rows.filter_map(Value::as_object) {
        if let Some(action) = row.get("side_effect") {
            collect_side_effect_written_keys(action, origin, written);
        }
        if let Some(Value::Object(group)) = row.get("group") {
            collect_events_written_keys(group, origin, &LifecycleSignal::ALL, written);
            collect_rows_written_keys(group, origin, written);
        }
        if row.get("sequence").is_some_and(Value::is_array) {
            collect_events_written_keys(row, origin, &LifecycleSignal::ALL, written);
            collect_rows_written_keys(row, origin, written);
        }
    }
}

/// The keys a `side_effect:` task's action `action`, authored in `origin`,
/// writes, read through the task's one-verb action parser: a `set:` action's
/// destinations, and nothing for any other verb or an action that does not
/// parse.
pub(crate) fn collect_side_effect_written_keys(action: &Value, origin: &Path, written: &mut HashSet<String>) {
    if let Some(action) = side_effect_action(action, origin) {
        collect_written_keys(&[darkmatter::lifecycle::actions::LifecycleNode::Action(action)], written);
    }
}

/// A `side_effect:` task's action `action`, authored in `origin`, parsed as
/// the task parses it; `None` when it does not parse.
pub(crate) fn side_effect_action(action: &Value, origin: &Path) -> Option<darkmatter::lifecycle::actions::LifecycleAction> {
    crate::composition::lifecycle::parse_single_action(
        crate::composition::lifecycle::LifecycleSignal::Start, action, origin, "side_effect",
    )
    .ok()
}

#[cfg(test)]
mod tests;
