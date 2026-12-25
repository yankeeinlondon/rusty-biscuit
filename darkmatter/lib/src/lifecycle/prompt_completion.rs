//! Passive completion analysis for an agent prompt: which required,
//! non-`eager` top-level properties are, or may be, missing or invalid when
//! the provider's completion check runs.
//!
//! A required property that is not `eager` is due at completion, not at
//! launch: a `start` write, a frontmatter mutation, or (inline) the agent can
//! still supply it. [`analyze_completion`] reads what the caller already
//! knows (the effective schema, the working values, the parsed lifecycle,
//! and the facts in [`CompletionInputs`]) and reports each property whose
//! completion it can call into question as one [`RequiredPropertyFinding`]
//! with the registered `output/required-property` detail. It never runs an
//! action, evaluates an expression, resolves a target, reads a file, or
//! follows a handoff.
//!
//! ## What the analysis follows
//!
//! ```mermaid
//! flowchart LR
//!     Values["working values"] --> Init["initialize<br/>(passive document only)"]
//!     Init --> Start["start<br/>(when the run owns it)"]
//!     Start --> Verdict["completion check"]
//!     Verdict -.->|fails| Recovery["failure / finalize<br/>retry · resume · proxy"]
//! ```
//!
//! Each stack is walked once, in order. A `when` guard that is not a literal
//! boolean runs both bodies and their outcomes are joined, so nested branches
//! cost one visit per node, never one per path. Per property and root arm
//! the walk keeps which of *missing*, *valid*, and *invalid* can reach the
//! check, and a concrete value only while every path agrees on it.
//!
//! A root union's arms are narrowed by a literal discriminant only when no
//! action the walk follows, on any branch, may write that key: a write can
//! select another arm by the time the check runs.
//!
//! A path that leaves before the check (`skip`, `proxy`, `break`, `error`,
//! `retry`, `resume`, `defer`) and a recovery directive the run can still
//! take in `failure` or `finalize` both make any finding
//! [`Possible`](RequiredPropertyCertainty::Possible): refusing early would
//! take that route away. `prep` returns to the event and its private writes
//! never reach this document's live values.
//!
//! ## Grading
//!
//! | Situation | Severity |
//! | --- | --- |
//! | [`PromptMode::Compose`], [`InvocationKnowledge::Run`], certainly missing | error: refuse before the provider starts |
//! | every other finding | warning |
//! | [`PromptMode::Inline`] and the authored `prompt` names the property | no finding |
//!
//! Design: `claudine/docs/topics/composition.md` ("Completion verdict").

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use simplified_schema::{SchemaError, SchemaOrigin, SchemaOriginKind};

use super::LifecycleConfig;
use super::actions::{LifecycleAction, LifecycleActionKind, LifecycleControlAction, LifecycleNode, WithValue};
use super::executor::is_template_operand;
use crate::findings::{Diagnostic, DiagnosticSource, Severity};
use crate::markdown::compose::expression::{Expr, ExpressionFinder, ObjectEntry};
use crate::markdown::schemas::prompt_arms::{ArmJudgment, CompletionArms};
pub use crate::markdown::schemas::prompt_arms::pending_keys;
use crate::markdown::schemas::{EffectiveSchema, PromptLaunchReport, pending_reason};
use simplified_schema::PositionMap;

pub use crate::config::registration::registered_prompt_mode;
pub use crate::user_events::prompt_completion::{
    REQUIRED_PROPERTY_CODE, RequiredPropertyCertainty, RequiredPropertyDetail, RequiredPropertyProblem,
};

/// How the prompt's provider run reaches its completion check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptMode {
    /// `claudine compose`: the check reads the run's live values.
    Compose,
    /// `claudine inline-compose`: the agent edits the document and the
    /// check reads its accepted edits, so a finding is only ever advice.
    Inline,
}

/// What the caller knows about the invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvocationKnowledge {
    /// A document read without an invocation (an editor, `md schema
    /// validate`): `initialize` has not run, and a caller may still supply
    /// any absent value. Every finding is a warning.
    PassiveDocument,
    /// One attempt of a real or dry run, after `initialize` settled and the
    /// caller's inputs were folded in: the values are the attempt's own.
    Run,
}

/// What a frontmatter mutation's target is known to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFact {
    /// The document whose completion is analyzed.
    ActiveDocument,
    /// A file the caller proved distinct from it.
    OtherFile,
}

/// Which recovery transitions the attempt can still take after a failed
/// completion check. A spent or impossible one supplies no repair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct RecoveryAvailability {
    pub retry: bool,
    pub resume: bool,
    pub proxy: bool,
}

impl RecoveryAvailability {
    /// Every transition is still possible: the passive reader's view.
    pub const ALL: Self = Self { retry: true, resume: true, proxy: true };
    /// No transition remains.
    pub const NONE: Self = Self { retry: false, resume: false, proxy: false };
}

/// The facts [`analyze_completion`] reads. Build with [`Self::new`] and add
/// what the caller knows; anything left out is treated as unknown, which can
/// only make a finding less certain.
#[derive(Clone)]
pub struct CompletionInputs<'a> {
    schema: &'a EffectiveSchema,
    values: &'a Value,
    lifecycle: &'a LifecycleConfig,
    mode: PromptMode,
    knowledge: InvocationKnowledge,
    prompt_text: Option<&'a str>,
    pending: BTreeSet<String>,
    placeholders: BTreeSet<String>,
    producers: BTreeSet<String>,
    targets: BTreeMap<String, TargetFact>,
    runs_start: bool,
    recovery: RecoveryAvailability,
}

impl<'a> CompletionInputs<'a> {
    /// The analysis of `values`, the prompt's working frontmatter, against
    /// `schema` (the effective schema the launch verdict used) and its parsed
    /// `lifecycle`. The run owns `start`, and every recovery is available.
    #[must_use]
    pub fn new(
        schema: &'a EffectiveSchema,
        values: &'a Value,
        lifecycle: &'a LifecycleConfig,
        mode: PromptMode,
        knowledge: InvocationKnowledge,
    ) -> Self {
        Self {
            schema,
            values,
            lifecycle,
            mode,
            knowledge,
            prompt_text: None,
            pending: BTreeSet::new(),
            placeholders: BTreeSet::new(),
            producers: BTreeSet::new(),
            targets: BTreeMap::new(),
            runs_start: true,
            recovery: RecoveryAvailability::ALL,
        }
    }

    /// The authored inline `prompt` string, whose exact mention of a
    /// property suppresses an inline warning. A caller replacement or a
    /// rendered preview is not the authored text.
    #[must_use]
    pub fn with_prompt_text(mut self, text: Option<&'a str>) -> Self {
        self.prompt_text = text;
        self
    }

    /// Top-level keys whose value is not known yet: a pending expression, an
    /// earlier writer the caller could not settle, or a caller input that
    /// may still arrive.
    #[must_use]
    pub fn with_pending(mut self, keys: impl IntoIterator<Item = String>) -> Self {
        self.pending.extend(keys);
        self
    }

    /// The launch placeholders: document-authored `null`s standing for a
    /// value a later actor supplies
    /// ([`EffectiveSchema::prompt_launch_instance`]). Each counts as absent,
    /// except in a still-viable arm that accepts its `null`.
    #[must_use]
    pub fn with_placeholders(mut self, keys: impl IntoIterator<Item = String>) -> Self {
        self.placeholders.extend(keys);
        self
    }

    /// Keys a known runtime producer supplies before the check, such as the
    /// stamps of a successful inline closure. They are never reported.
    #[must_use]
    pub fn with_producers(mut self, keys: impl IntoIterator<Item = String>) -> Self {
        self.producers.extend(keys);
        self
    }

    /// What the caller already proved about a frontmatter mutation's target,
    /// keyed by the operand as written. An unlisted target may be this
    /// document, so its write is possible.
    #[must_use]
    pub fn with_target(mut self, reference: impl Into<String>, fact: TargetFact) -> Self {
        self.targets.insert(reference.into(), fact);
        self
    }

    /// Whether this provider run fires the document's `start` (a sequence
    /// body step masks it).
    #[must_use]
    pub fn with_start(mut self, runs_start: bool) -> Self {
        self.runs_start = runs_start;
        self
    }

    /// The attempt's remaining recovery transitions.
    #[must_use]
    pub fn with_recovery(mut self, recovery: RecoveryAvailability) -> Self {
        self.recovery = recovery;
        self
    }
}

/// One property the completion check may refuse.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RequiredPropertyFinding {
    /// The registered detail: property, problem, and certainty.
    pub detail: RequiredPropertyDetail,
    /// Error only for a refusal before the provider starts.
    pub severity: Severity,
    /// The schema layer declaring the property, as the effective schema
    /// attributes it; `None` when it records none.
    pub origin: Option<SchemaOrigin>,
    /// The root alternative of the document's own schema that supports the
    /// finding (the first viable one that declares the property), numbered
    /// as the document wrote them: its `$schema` sequence, or the root union
    /// of the one file `$schema` references. `None` when that schema is one
    /// object.
    pub alternative: Option<usize>,
    /// Where the document's `$schema` authors the property; `None` when
    /// another layer (the baseline, a trigger) declares it.
    pub declaration: Option<DeclarationSite>,
}

/// Where a document's `$schema` authors a [`RequiredPropertyFinding`]'s
/// property: a key of an inline mapping, or a reference whose file declares
/// it.
///
/// For `$schema: [{mode: literal(a), ticket: string(required)}, ./b.yaml]`,
/// `ticket` is the key under `["$schema", "0"]`; a property `b.yaml`
/// declares is at the reference `["$schema", "1"]`, with
/// [`Self::referenced`] naming `b.yaml`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeclarationSite {
    /// The property, as declared.
    pub property: String,
    /// The entry of the document's `$schema` sequence that writes it; `None`
    /// when `$schema` is one mapping or one reference.
    pub arm: Option<usize>,
    /// The schema file the `$schema` entry references and the declaration
    /// in it; `None` for an inline mapping.
    pub referenced: Option<ReferencedDeclaration>,
}

/// A property's declaration in a referenced schema file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReferencedDeclaration {
    /// The file as the schema was resolved from it.
    pub file: std::path::PathBuf,
    /// The root-union arm of the file that declares the property; `None`
    /// when the file's root is one object.
    pub arm: Option<usize>,
    #[allow(missing_docs)]
    pub property: String,
}

impl DeclarationSite {
    /// The frontmatter path of the mapping holding the property's key, with
    /// that key, for an inline declaration (`["$schema", "0"]`, `ticket`);
    /// the path of the reference string, with no key, for a referenced one.
    /// The shape [`PositionMap::exact_range`] reads.
    #[must_use]
    pub fn position(&self) -> (Vec<String>, Option<&str>) {
        let mut path = vec!["$schema".to_string()];
        path.extend(self.arm.map(|arm| arm.to_string()));
        let key = self.referenced.is_none().then_some(self.property.as_str());
        (path, key)
    }

    /// [`Self::position`] as one frontmatter JSON Pointer
    /// (`/$schema/0/ticket`, `/$schema/1`).
    #[must_use]
    pub fn pointer(&self) -> String {
        let (path, key) = self.position();
        path.iter()
            .map(String::as_str)
            .chain(key)
            .map(|segment| format!("/{}", segment.replace('~', "~0").replace('/', "~1")))
            .collect()
    }

    /// [`Self::position`] as a dotted frontmatter path (`$schema[0].ticket`,
    /// `$schema[1]`, `$schema.ticket`).
    #[must_use]
    pub fn dotted(&self) -> String {
        let mut dotted = "$schema".to_string();
        if let Some(arm) = self.arm {
            dotted.push_str(&format!("[{arm}]"));
        }
        if self.referenced.is_none() {
            dotted.push('.');
            dotted.push_str(&self.property);
        }
        dotted
    }
}

impl ReferencedDeclaration {
    /// The declaration's path in the file's schema source map.
    #[must_use]
    pub fn source_path(&self) -> simplified_schema::SchemaSourcePath {
        let root = simplified_schema::SchemaSourcePath::root();
        match self.arm {
            Some(arm) => root.union_arm(arm),
            None => root,
        }
        .property(self.property.clone())
    }

    /// The byte range in `text`, the file's content, of the property's key
    /// (else its definition); `None` when the text no longer declares it.
    #[must_use]
    pub fn locate(&self, text: &str) -> Option<std::ops::Range<usize>> {
        let document = simplified_schema::resolve::parse_referenced_schema_document(text, &self.file).ok()??;
        let at = self.source_path();
        [simplified_schema::SchemaSpanKind::MappingKey, simplified_schema::SchemaSpanKind::Definition]
            .into_iter()
            .find_map(|kind| document.source_map.spans(&at, kind).first().cloned())
    }
}

impl RequiredPropertyFinding {
    /// A finding built from its parts, for a caller that holds an already
    /// graded detail (a report corpus, a replayed result). It names no
    /// declaration.
    #[must_use]
    pub fn new(detail: RequiredPropertyDetail, severity: Severity, origin: Option<SchemaOrigin>) -> Self {
        Self { detail, severity, origin, alternative: None, declaration: None }
    }

    /// The property as declared.
    #[must_use]
    pub fn property(&self) -> &str {
        &self.detail.property
    }

    /// The finding as a classified `output/required-property` diagnostic,
    /// placed at `source` (the declaration) when the caller located it.
    #[must_use]
    pub fn diagnostic(&self, source: Option<DiagnosticSource>) -> Diagnostic {
        self.detail.finding(self.severity, source)
    }
}

/// [`analyze_completion`]'s findings with the work it did, for tests that
/// prove the walk stays linear in the stack's size.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct CompletionTrace {
    pub findings: Vec<RequiredPropertyFinding>,
    /// Lifecycle nodes visited, every stack together.
    pub visited: usize,
}

/// The required, non-`eager` properties the completion check may refuse,
/// in the schema's declaration order. See the module documentation.
#[must_use]
pub fn analyze_completion(inputs: CompletionInputs<'_>) -> Vec<RequiredPropertyFinding> {
    analyze_completion_traced(inputs).findings
}

#[doc(hidden)]
#[must_use]
pub fn analyze_completion_traced(inputs: CompletionInputs<'_>) -> CompletionTrace {
    let mut analysis = match Analysis::prepare(&inputs) {
        Some(analysis) => analysis,
        None => return CompletionTrace { findings: Vec::new(), visited: 0 },
    };
    let findings = analysis.run(&inputs);
    CompletionTrace { findings, visited: analysis.visited }
}

/// The passive reader's verdict on an agent prompt's stored frontmatter.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct PassivePromptReport {
    /// The launch verdict ([`EffectiveSchema::validate_prompt_launch_passive`]).
    /// A deferred property's absence is never one of its problems.
    pub launch: PromptLaunchReport,
    /// The `required; eager` top-level properties the launch verdict found
    /// missing: a caller can supply each, so a passive reader grades them
    /// as warnings.
    pub caller_inputs: Vec<String>,
    /// The completion findings, every one a warning.
    pub findings: Vec<RequiredPropertyFinding>,
}

/// Judges an agent prompt as a passive reader does (an editor, `md schema
/// validate`): the launch verdict of `stored` (its frontmatter as loaded)
/// with `authored` the top-level keys the document itself supplied, located
/// with `positions`, then [`analyze_completion`] as
/// [`InvocationKnowledge::PassiveDocument`] over the same values, with the
/// placeholders the verdict found and the keys a later rendering resolves
/// as pending.
///
/// ## Errors
///
/// See [`EffectiveSchema::validate_prompt_launch`].
pub fn validate_passive_prompt(
    schema: &EffectiveSchema,
    stored: &Value,
    authored: &BTreeSet<String>,
    positions: &PositionMap,
    lifecycle: &LifecycleConfig,
    mode: PromptMode,
) -> Result<PassivePromptReport, SchemaError> {
    let launch = schema.validate_prompt_launch_passive(stored, authored, positions)?;
    let caller_inputs = launch
        .report
        .problems
        .iter()
        .filter(|problem| {
            problem.instance_path.is_empty() && problem.code == simplified_schema::ValidationProblemCode::MissingRequired
        })
        .filter_map(|problem| problem.property.clone())
        .collect();
    let prompt_text = match mode {
        PromptMode::Inline => stored.get("prompt").and_then(Value::as_str),
        PromptMode::Compose => None,
    };
    let findings = analyze_completion(
        CompletionInputs::new(schema, stored, lifecycle, mode, InvocationKnowledge::PassiveDocument)
            .with_prompt_text(prompt_text)
            .with_pending(pending_keys(stored))
            .with_placeholders(launch.placeholders.iter().cloned()),
    );
    Ok(PassivePromptReport { launch, caller_inputs, findings })
}

/// Whether `text` holds `name` as a whole token: the text split on every
/// character other than an alphanumeric, `_`, or `-`. Case-sensitive, so
/// `release-id` and `provide` do not mention `id`.
#[must_use]
pub fn mentions_property(text: &str, name: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-')).any(|token| token == name)
}

// ── outcomes ────────────────────────────────────────────────────────────────

/// Which completion outcomes can reach the check, for one arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Outcomes {
    missing: bool,
    valid: bool,
    invalid: bool,
}

impl Outcomes {
    const PRESENT: Self = Self { missing: false, valid: true, invalid: true };

    fn of(judgment: ArmJudgment) -> Self {
        match judgment {
            ArmJudgment::Missing => Self { missing: true, ..Self::default() },
            ArmJudgment::Valid => Self { valid: true, ..Self::default() },
            ArmJudgment::Invalid => Self { invalid: true, ..Self::default() },
        }
    }

    fn or(self, other: Self) -> Self {
        Self { missing: self.missing || other.missing, valid: self.valid || other.valid, invalid: self.invalid || other.invalid }
    }
}

/// What can reach the check for one property.
#[derive(Debug, Clone, PartialEq)]
enum Fact {
    /// Every path agrees: this value (`None`: absent).
    Exact(Option<Value>),
    /// Paths disagree or a value is unknown: the outcomes per viable arm, in
    /// [`CompletionArms::viable`] order.
    Widened(Vec<Outcomes>),
}

/// The facts of every analyzed property on one path; `None` where no path
/// arrives.
type State = BTreeMap<String, Fact>;

/// How one event left: by falling through or `stop`, with the joined
/// facts, or by leaving the document's run.
#[derive(Default)]
struct EventExits {
    ended: Option<State>,
    bypass: bool,
}

struct Analysis {
    arms: CompletionArms,
    /// The analyzed properties, in declaration order.
    properties: Vec<String>,
    visited: usize,
    /// A path may leave before the check.
    bypass: bool,
}

impl Analysis {
    fn prepare(inputs: &CompletionInputs<'_>) -> Option<Self> {
        let mut base = match inputs.values {
            Value::Object(map) => map.clone(),
            _ => serde_json::Map::new(),
        };
        for key in &inputs.placeholders {
            base.remove(key);
        }
        let base = Value::Object(base);
        let mut unsettled: BTreeSet<String> = inputs.pending.union(&inputs.placeholders).cloned().collect();
        // A key the walk may write can select another arm by completion, so
        // it never prunes one; a write whose key is unknown may write any.
        let mut written = WrittenKeys::default();
        if inputs.knowledge == InvocationKnowledge::PassiveDocument {
            written.collect(&inputs.lifecycle.stacks.initialize, inputs);
        }
        if inputs.runs_start {
            written.collect(&inputs.lifecycle.stacks.start, inputs);
        }
        if written.any {
            unsettled.extend(base.as_object().into_iter().flat_map(|map| map.keys().cloned()));
        }
        unsettled.extend(written.keys);
        let arms = inputs.schema.completion_arms(&base, &unsettled).ok()?;
        if arms.viable().is_empty() {
            return None;
        }
        let properties = inputs
            .schema
            .origins
            .keys()
            .filter(|key| !inputs.producers.contains(*key) && !arms.generated(key))
            .filter(|key| arms.viable().iter().all(|arm| arms.defers(*arm, key)))
            // A value supplied at launch is judged there; a refused one is
            // the launch verdict's to report.
            .filter(|key| {
                inputs.pending.contains(*key)
                    || base.get(key.as_str()).is_none_or(|value| {
                        arms.viable().iter().all(|arm| arms.judge(*arm, key, Some(value)) != ArmJudgment::Invalid)
                    })
            })
            .cloned()
            .collect();
        Some(Self { arms, properties, visited: 0, bypass: false })
    }

    fn run(&mut self, inputs: &CompletionInputs<'_>) -> Vec<RequiredPropertyFinding> {
        if self.properties.is_empty() {
            return Vec::new();
        }
        let passive = inputs.knowledge == InvocationKnowledge::PassiveDocument;
        let mut state: State = BTreeMap::new();
        for key in &self.properties {
            let authored = inputs.values.get(key).filter(|value| !inputs.placeholders.contains(key) && pending_reason(value).is_some());
            let fact = if let Some(value) = authored {
                // The document's own template renders before launch, whose
                // verdict judges the result; only a whole-value `{{ … }}`
                // can render `null`, a placeholder that leaves it absent.
                let absent = value.as_str().is_some_and(crate::markdown::compose::expression::is_whole_value_span);
                self.widened(Outcomes { missing: absent, valid: true, invalid: false })
            } else if inputs.pending.contains(key) {
                self.widened(Outcomes { missing: true, valid: true, invalid: true })
            } else {
                let value = inputs.values.get(key).filter(|_| !inputs.placeholders.contains(key)).cloned();
                let fact = match value {
                    // A caller may still supply it; a supplied invalid value
                    // fails at launch, not here.
                    None if passive => self.widened(Outcomes { missing: true, valid: true, invalid: false }),
                    value => Fact::Exact(value),
                };
                if inputs.placeholders.contains(key) { self.placeholder(key, fact) } else { fact }
            };
            state.insert(key.clone(), fact);
        }
        let mut live = Some(state);
        if passive {
            live = self.event(&inputs.lifecycle.stacks.initialize, live, inputs);
        }
        if inputs.runs_start {
            live = self.event(&inputs.lifecycle.stacks.start, live, inputs);
        }
        let Some(state) = live else {
            // No path reaches the check.
            return Vec::new();
        };
        let repair = self.recovery(&inputs.lifecycle.stacks.failure, inputs.recovery)
            | self.recovery(&inputs.lifecycle.stacks.finalize, inputs.recovery);
        self.properties
            .iter()
            .filter_map(|key| self.finding(key, &state[key], repair, inputs))
            .collect()
    }

    /// A launch placeholder's fact: `absent`, except in a viable arm that
    /// accepts the `null` still in the live frontmatter. Launch found
    /// every arm it could select refusing that `null`, but a lifecycle write
    /// to a discriminant keeps other arms viable here.
    fn placeholder(&self, key: &str, absent: Fact) -> Fact {
        let accepts: Vec<bool> =
            self.arms.viable().iter().map(|arm| self.arms.judge(*arm, key, Some(&Value::Null)) == ArmJudgment::Valid).collect();
        if !accepts.contains(&true) {
            return absent;
        }
        let outcomes = self.outcomes(key, &absent);
        Fact::Widened(
            accepts
                .into_iter()
                .zip(outcomes)
                .map(|(accepts, outcome)| if accepts { Outcomes::of(ArmJudgment::Valid) } else { outcome })
                .collect(),
        )
    }

    fn widened(&self, outcomes: Outcomes) -> Fact {
        Fact::Widened(vec![outcomes; self.arms.viable().len()])
    }

    fn outcomes(&self, key: &str, fact: &Fact) -> Vec<Outcomes> {
        match fact {
            Fact::Widened(outcomes) => outcomes.clone(),
            Fact::Exact(value) => {
                self.arms.viable().iter().map(|arm| Outcomes::of(self.arms.judge(*arm, key, value.as_ref()))).collect()
            }
        }
    }

    fn join_fact(&self, key: &str, left: &Fact, right: &Fact) -> Fact {
        if left == right {
            return left.clone();
        }
        let joined = self.outcomes(key, left).into_iter().zip(self.outcomes(key, right)).map(|(l, r)| l.or(r)).collect();
        Fact::Widened(joined)
    }

    fn join(&self, left: Option<State>, right: Option<State>) -> Option<State> {
        match (left, right) {
            (None, state) | (state, None) => state,
            (Some(left), Some(right)) => {
                Some(left.iter().map(|(key, fact)| (key.clone(), self.join_fact(key, fact, &right[key]))).collect())
            }
        }
    }

    /// One event's stack from `live`: the facts it leaves for the next step.
    fn event(&mut self, nodes: &[LifecycleNode], live: Option<State>, inputs: &CompletionInputs<'_>) -> Option<State> {
        let mut exits = EventExits::default();
        let fell_through = self.walk(nodes, live, &mut exits, inputs);
        self.bypass |= exits.bypass;
        let ended = exits.ended.take();
        self.join(fell_through, ended)
    }

    fn walk(
        &mut self,
        nodes: &[LifecycleNode],
        mut live: Option<State>,
        exits: &mut EventExits,
        inputs: &CompletionInputs<'_>,
    ) -> Option<State> {
        for node in nodes {
            let Some(state) = live.take() else { break };
            self.visited += 1;
            live = match node {
                LifecycleNode::Action(action) => match &action.kind {
                    LifecycleActionKind::LifecycleControl(LifecycleControlAction::Stop) => {
                        let ended = exits.ended.take();
                        exits.ended = self.join(ended, Some(state));
                        None
                    }
                    LifecycleActionKind::LifecycleControl(control) if control.returns() => Some(state),
                    LifecycleActionKind::LifecycleControl(_) => {
                        exits.bypass = true;
                        None
                    }
                    _ => Some(self.apply(action, state, inputs)),
                },
                LifecycleNode::Conditional(branch) => match static_guard(&branch.when) {
                    Some(true) => self.walk(&branch.then, Some(state), exits, inputs),
                    Some(false) => self.walk(&branch.otherwise, Some(state), exits, inputs),
                    None => {
                        let then = self.walk(&branch.then, Some(state.clone()), exits, inputs);
                        let otherwise = self.walk(&branch.otherwise, Some(state), exits, inputs);
                        self.join(then, otherwise)
                    }
                },
            };
        }
        live
    }

    /// Whether a reachable recovery directive in `nodes` that the attempt
    /// can still take could reread, overlay, or replace the document.
    fn recovery(&mut self, nodes: &[LifecycleNode], available: RecoveryAvailability) -> bool {
        let mut found = false;
        for node in nodes {
            self.visited += 1;
            match node {
                LifecycleNode::Action(action) => {
                    if let LifecycleActionKind::LifecycleControl(control) = &action.kind {
                        found |= match control {
                            LifecycleControlAction::Retry { .. } => available.retry,
                            LifecycleControlAction::Resume { .. } => available.resume,
                            LifecycleControlAction::Proxy { .. } => available.proxy,
                            _ => false,
                        };
                        if !control.returns() {
                            return found;
                        }
                    }
                }
                LifecycleNode::Conditional(branch) => match static_guard(&branch.when) {
                    Some(true) => found |= self.recovery(&branch.then, available),
                    Some(false) => found |= self.recovery(&branch.otherwise, available),
                    None => {
                        found |= self.recovery(&branch.then, available);
                        found |= self.recovery(&branch.otherwise, available);
                    }
                },
            }
        }
        found
    }

    /// The facts after `action`, which runs to completion or (`no_error`)
    /// may fail and leave them as they were.
    fn apply(&self, action: &LifecycleAction, state: State, inputs: &CompletionInputs<'_>) -> State {
        let writes = writes(action, inputs);
        if writes.is_empty() {
            return state;
        }
        let mut next = state.clone();
        for write in writes {
            let targets: Vec<String> = match &write.key {
                Some(key) if self.properties.contains(key) => vec![key.clone()],
                Some(_) => continue,
                None => self.properties.clone(),
            };
            for key in targets {
                let old = &next[&key];
                let new = (write.effect)(old, self);
                let fact = if write.certain && write.key.is_some() { new } else { self.join_fact(&key, old, &new) };
                next.insert(key, fact);
            }
        }
        if action.no_error {
            return self.join(Some(state), Some(next)).expect("both states arrive");
        }
        next
    }

    fn finding(&self, key: &str, fact: &Fact, repair: bool, inputs: &CompletionInputs<'_>) -> Option<RequiredPropertyFinding> {
        let outcomes = self.outcomes(key, fact);
        // A viable arm the value can satisfy, or arms that disagree on the
        // problem, leave the ordinary verdict in charge.
        if outcomes.iter().any(|outcome| !outcome.missing && !outcome.invalid) {
            return None;
        }
        let problem_of = |outcome: &Outcomes| if outcome.missing { RequiredPropertyProblem::Missing } else { RequiredPropertyProblem::Invalid };
        let problem = problem_of(outcomes.first()?);
        if outcomes.iter().any(|outcome| problem_of(outcome) != problem) {
            return None;
        }
        if inputs.mode == PromptMode::Inline && inputs.prompt_text.is_some_and(|text| mentions_property(text, key)) {
            return None;
        }
        let only = |outcome: &Outcomes| match problem {
            RequiredPropertyProblem::Missing => !outcome.valid && !outcome.invalid,
            RequiredPropertyProblem::Invalid => !outcome.valid && !outcome.missing,
        };
        let certain = !self.bypass && !repair && outcomes.iter().all(only);
        let certainty = if certain { RequiredPropertyCertainty::Certain } else { RequiredPropertyCertainty::Possible };
        let refuses = inputs.mode == PromptMode::Compose
            && inputs.knowledge == InvocationKnowledge::Run
            && problem == RequiredPropertyProblem::Missing
            && certain;
        let alternative = self.supporting_alternative(key, inputs.schema);
        let origin = inputs.schema.origins.get(key).cloned();
        let declaration = origin.as_ref().and_then(|origin| declaration_site(key, origin, alternative, inputs.schema));
        Some(RequiredPropertyFinding {
            detail: RequiredPropertyDetail { property: key.to_string(), problem, certainty },
            severity: if refuses { Severity::Error } else { Severity::Warning },
            origin,
            alternative,
            declaration,
        })
    }

    /// The document alternative of the first viable arm whose document
    /// layer declares `key` (else of the first viable arm); `None` when the
    /// document's schema is one object.
    fn supporting_alternative(&self, key: &str, schema: &EffectiveSchema) -> Option<usize> {
        let alternatives = schema.document_alternatives().filter(|alternatives| !alternatives.is_empty())?;
        let pointer = format!("/properties/{}", key.replace('~', "~0").replace('/', "~1"));
        let declares = |alternative: usize| alternatives[alternative].pointer(&pointer).is_some();
        let mapped = self.arms.viable().iter().map(|arm| arm % alternatives.len());
        mapped.clone().find(|alternative| declares(*alternative)).or_else(|| mapped.clone().next())
    }
}

/// Where the document's `$schema` authors `key`, which `origin` attributes:
/// an inline key, or a reference whose file declares it. See
/// [`DeclarationSite`].
fn declaration_site(
    key: &str,
    origin: &SchemaOrigin,
    alternative: Option<usize>,
    schema: &EffectiveSchema,
) -> Option<DeclarationSite> {
    let property = key.to_string();
    let referenced = |file: &std::path::Path, arm: Option<usize>| ReferencedDeclaration {
        file: file.to_path_buf(),
        arm,
        property: property.clone(),
    };
    match origin.kind {
        // One referenced file: its root union holds the alternatives.
        SchemaOriginKind::ReferencedFile => Some(DeclarationSite {
            referenced: Some(referenced(origin.file()?, alternative)),
            property: property.clone(),
            arm: None,
        }),
        SchemaOriginKind::Document => match alternative {
            None => Some(DeclarationSite { property, arm: None, referenced: None }),
            Some(arm) => Some(DeclarationSite {
                referenced: schema.document_arm_file(arm).map(|file| referenced(file, None)),
                property: property.clone(),
                arm: Some(arm),
            }),
        },
        SchemaOriginKind::Baseline | SchemaOriginKind::Trigger => None,
    }
}

/// The live-frontmatter writes of `action`, in order.
fn writes(action: &LifecycleAction, inputs: &CompletionInputs<'_>) -> Vec<Write> {
    match &action.kind {
        LifecycleActionKind::RuntimeSet(set) => set.iter().map(|(destination, value)| runtime_set_write(destination, value)).collect(),
        LifecycleActionKind::SideEffect(effect) => mutation_writes(&effect.verb, &effect.args, action.call.is_some(), inputs),
        LifecycleActionKind::ExpressionFunction(function) => {
            mutation_writes(&function.function, &function.args, action.call.is_some(), inputs)
        }
        _ => Vec::new(),
    }
}

/// The top-level keys some action of a stack may write, on any branch,
/// before arms are selected.
#[derive(Default)]
struct WrittenKeys {
    keys: BTreeSet<String>,
    /// A write whose key is not known (a dynamic destination or key, a
    /// spread or computed merge).
    any: bool,
}

impl WrittenKeys {
    fn collect(&mut self, nodes: &[LifecycleNode], inputs: &CompletionInputs<'_>) {
        for node in nodes {
            match node {
                LifecycleNode::Action(action) => {
                    for write in writes(action, inputs) {
                        match write.key {
                            Some(key) => {
                                self.keys.insert(key);
                            }
                            None => self.any = true,
                        }
                    }
                }
                LifecycleNode::Conditional(branch) => {
                    self.collect(&branch.then, inputs);
                    self.collect(&branch.otherwise, inputs);
                }
            }
        }
    }
}

/// One write's transfer: the property it names (`None`: possibly any), the
/// fact it leaves given the old one, and whether it surely happens.
struct Write {
    key: Option<String>,
    certain: bool,
    effect: Transfer,
}

/// The fact a write leaves, given the old one.
type Transfer = Box<dyn Fn(&Fact, &Analysis) -> Fact>;

impl Write {
    fn new(key: Option<String>, certain: bool, effect: impl Fn(&Fact, &Analysis) -> Fact + 'static) -> Self {
        Self { key, certain, effect: Box::new(effect) }
    }

    fn present(key: Option<String>, certain: bool) -> Self {
        Self::new(key, certain, |_, analysis| analysis.widened(Outcomes::PRESENT))
    }
}

/// The write of one `set` destination: a static path's top-level property
/// is replaced (or, below it, edited); any other destination may write any
/// property.
fn runtime_set_write(destination: &str, value: &WithValue) -> Write {
    let path = crate::markdown::compose::expression::fm_namespace::strip_fm_prefix(destination);
    let segments: Vec<&str> = path.split('.').collect();
    let is_static = segments.iter().all(|segment| !segment.is_empty() && !segment.contains(['{', '}', '[', ']', '$', '(', ')', '`']));
    if !is_static {
        return Write::present(None, false);
    }
    let literal = with_value_literal(value);
    let key = segments[0].to_string();
    let nested: Vec<String> = segments[1..].iter().map(|segment| (*segment).to_string()).collect();
    match (literal, nested.is_empty()) {
        (Some(value), true) => Write::new(Some(key), true, move |_, _| Fact::Exact(Some(value.clone()))),
        (None, true) => Write::present(Some(key), true),
        (literal, false) => Write::new(Some(key), true, move |old, analysis| match (old, &literal) {
            (Fact::Exact(Some(Value::Object(object))), Some(value)) => {
                let mut object = Value::Object(object.clone());
                set_nested(&mut object, &nested, value.clone());
                Fact::Exact(Some(object))
            }
            (Fact::Exact(None), Some(value)) => {
                let mut object = Value::Object(serde_json::Map::new());
                set_nested(&mut object, &nested, value.clone());
                Fact::Exact(Some(object))
            }
            _ => analysis.widened(Outcomes::PRESENT),
        }),
    }
}

fn set_nested(target: &mut Value, path: &[String], value: Value) {
    let Some((first, rest)) = path.split_first() else {
        *target = value;
        return;
    };
    if !target.is_object() {
        *target = Value::Object(serde_json::Map::new());
    }
    let child = target.as_object_mut().expect("an object").entry(first.clone()).or_insert(Value::Null);
    set_nested(child, rest, value);
}

/// The live writes of a frontmatter-mutation side effect: the seven verbs
/// the executor mirrors into the active document's working values.
fn mutation_writes(verb: &str, args: &[Expr], call: bool, inputs: &CompletionInputs<'_>) -> Vec<Write> {
    const VERBS: [&str; 7] = [
        "set_frontmatter",
        "merge_frontmatter",
        "delete_frontmatter",
        "increment_frontmatter",
        "decrement_frontmatter",
        "append_frontmatter",
        "prepend_frontmatter",
    ];
    if !VERBS.contains(&verb) {
        return Vec::new();
    }
    let target = match args.first() {
        Some(Expr::StringLiteral(reference)) => Some(reference.clone()),
        Some(expr) => Some(format!("{{{{ {expr} }}}}")),
        None => None,
    };
    let certain = match target.as_ref().and_then(|reference| inputs.targets.get(reference)) {
        Some(TargetFact::OtherFile) => return Vec::new(),
        Some(TargetFact::ActiveDocument) => true,
        None => false,
    };
    if verb == "merge_frontmatter" {
        return match args.get(1) {
            Some(Expr::ObjectLiteral(entries)) if entries.iter().all(|entry| matches!(entry, ObjectEntry::Field { .. })) => entries
                .iter()
                .map(|entry| {
                    let ObjectEntry::Field { key, value } = entry else { unreachable!("fields only") };
                    match expr_literal(value) {
                        Some(value) => Write::new(Some(key.clone()), certain, move |_, _| Fact::Exact(Some(value.clone()))),
                        None => Write::present(Some(key.clone()), certain),
                    }
                })
                .collect(),
            _ => vec![Write::present(None, false)],
        };
    }
    let key = match args.get(1) {
        Some(key @ Expr::StringLiteral(text)) if call || !is_template_operand(key) => Some(text.clone()),
        _ => None,
    };
    let value = args.get(2).and_then(expr_literal);
    let write = match verb {
        "set_frontmatter" => match value {
            Some(value) => Write::new(key, certain, move |_, _| Fact::Exact(Some(value.clone()))),
            None => Write::present(key, certain),
        },
        "delete_frontmatter" => Write::new(key, certain, |_, _| Fact::Exact(None)),
        "increment_frontmatter" | "decrement_frontmatter" => {
            let delta = if verb == "increment_frontmatter" { 1 } else { -1 };
            Write::new(key, certain, move |old, analysis| match old {
                Fact::Exact(old) => {
                    Fact::Exact(Some(Value::from(old.as_ref().and_then(Value::as_i64).unwrap_or(0) + delta)))
                }
                Fact::Widened(_) => analysis.widened(Outcomes::PRESENT),
            })
        }
        _ => {
            let append = verb == "append_frontmatter";
            Write::new(key, certain, move |old, analysis| match (old, &value) {
                (Fact::Exact(None), Some(value)) => Fact::Exact(Some(Value::Array(vec![value.clone()]))),
                (Fact::Exact(Some(Value::Array(items))), Some(value)) => {
                    let mut items = items.clone();
                    if append { items.push(value.clone()) } else { items.insert(0, value.clone()) }
                    Fact::Exact(Some(Value::Array(items)))
                }
                (Fact::Exact(Some(other)), _) if !other.is_array() => Fact::Exact(Some(other.clone())),
                _ => analysis.widened(Outcomes::PRESENT),
            })
        }
    };
    vec![write]
}

/// A guard whose value is known without evaluating anything (`true`,
/// `false`, and their parenthesized or negated forms); `None` for any other.
pub fn static_guard(expr: &Expr) -> Option<bool> {
    match expr {
        Expr::BoolLiteral(value) => Some(*value),
        Expr::Paren(inner) => static_guard(inner),
        Expr::UnaryNot(inner) => static_guard(inner).map(|value| !value),
        _ => None,
    }
}

/// The value a typed `set`/`with` value always produces, when it is
/// written as plain data.
fn with_value_literal(value: &WithValue) -> Option<Value> {
    match value {
        WithValue::Null => Some(Value::Null),
        WithValue::Scalar(expr) => expr_literal(expr),
        WithValue::Array(items) => items.iter().map(with_value_literal).collect::<Option<Vec<_>>>().map(Value::Array),
        WithValue::Object(entries) => entries
            .iter()
            .map(|(key, value)| with_value_literal(value).map(|value| (key.clone(), value)))
            .collect::<Option<serde_json::Map<_, _>>>()
            .map(Value::Object),
        WithValue::Shell(_) => None,
    }
}

/// The value a literal expression always produces; `None` for anything
/// evaluated, including a string holding a `{{ … }}` span.
fn expr_literal(expr: &Expr) -> Option<Value> {
    let number = |number: f64| {
        if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
            #[allow(clippy::cast_possible_truncation)]
            Some(Value::from(number as i64))
        } else {
            serde_json::Number::from_f64(number).map(Value::Number)
        }
    };
    match expr {
        Expr::StringLiteral(text) => ExpressionFinder::find_all_plain(text).is_empty().then(|| Value::String(text.clone())),
        Expr::NumberLiteral(value) => number(*value),
        Expr::BoolLiteral(value) => Some(Value::Bool(*value)),
        Expr::UnaryMinus(inner) => match inner.as_ref() {
            Expr::NumberLiteral(value) => number(-*value),
            _ => None,
        },
        Expr::Paren(inner) => expr_literal(inner),
        Expr::ArrayLiteral(items) => items.iter().map(expr_literal).collect::<Option<Vec<_>>>().map(Value::Array),
        Expr::ObjectLiteral(entries) => entries
            .iter()
            .map(|entry| match entry {
                ObjectEntry::Field { key, value } => expr_literal(value).map(|value| (key.clone(), value)),
                ObjectEntry::Spread { .. } => None,
            })
            .collect::<Option<serde_json::Map<_, _>>>()
            .map(Value::Object),
        _ => None,
    }
}

impl RequiredPropertyFinding {
    /// Classifies `record` as this finding: a diagnostic its host already
    /// placed and related (an editor projection), which keeps its source and
    /// related locations and takes this finding's severity, typed detail,
    /// and the registered template's message. A record already classified
    /// is left as it is.
    pub fn classify(&self, record: &mut Diagnostic) {
        if record.event.occurrence().is_some() {
            return;
        }
        record.severity = self.severity;
        let detail = serde_json::to_value(&self.detail).expect("required-property detail serializes");
        crate::user_events::document::attach_facts(record, REQUIRED_PROPERTY_CODE, detail, None, None);
        if let Some(event) = record.user_event() {
            record.message = event.message().to_owned();
        }
    }
}
