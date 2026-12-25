//! Typed sequence states, sources, executables, and results shared by source
//! resolution, preflight, and container execution. Per-step `seq` values travel
//! separately from authored frontmatter.

use std::path::PathBuf;

use serde_json::{Map, Value};

use super::super::authored_order::AuthoredOrder;

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// A fully-generated per-step state — the `step_state` schema type.
///
/// Every step's authored `name` (or a normalized scalar) plus the generated
/// identity/position fields and any arbitrary authored state keys (`extra`).
/// `SequenceBinding` projects this internal row into `seq` and shallow neighbors.
#[derive(Debug, Clone, PartialEq)]
pub struct StepState {
    /// Authored (or scalar-normalized) display name. Always a non-empty string.
    pub name: String,
    /// Collision-free identity: `name` dasherized, suffixed `-<n>` on duplicates.
    pub id: String,
    /// The owning sequence's invocation token, copied unchanged into every step.
    pub sequence_id: String,
    /// `true` for the first step in the sequence.
    pub is_first: bool,
    /// `true` for the last step in the sequence.
    pub is_last: bool,
    /// One-based position in the sequence.
    pub index: usize,
    /// Total number of steps in the sequence.
    pub count: usize,
    /// Arbitrary authored state keys (everything that is not the `name`, an
    /// executable, a task option, or a reserved key).
    pub extra: Map<String, Value>,
}

impl StepState {
    /// Internal row projection. `SequenceBinding` relocates the invocation
    /// token to `seq.run_id` and omits it from neighboring rows.
    ///
    /// Generated fields are emitted first, then the authored `extra` keys. An
    /// `extra` key never shadows a generated field: normalization already
    /// rejected authored keys colliding with the reserved catalog, so the
    /// generated values are authoritative here.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("name".into(), Value::String(self.name.clone()));
        map.insert("id".into(), Value::String(self.id.clone()));
        map.insert("sequence_id".into(), Value::String(self.sequence_id.clone()));
        map.insert("is_first".into(), Value::Bool(self.is_first));
        map.insert("is_last".into(), Value::Bool(self.is_last));
        map.insert("index".into(), Value::Number(self.index.into()));
        map.insert("count".into(), Value::Number(self.count.into()));
        for (key, value) in &self.extra {
            map.insert(key.clone(), value.clone());
        }
        Value::Object(map)
    }
}

// ---------------------------------------------------------------------------
// Executable / task vocabulary
// ---------------------------------------------------------------------------

/// The single executable field a step or task declares. A step may declare zero
/// (it runs the source document body) or one; a task declares exactly one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutableField {
    /// `compose: <file-ref>` — compose a compose-class Markdown document and
    /// send the result to an agent.
    Compose,
    /// `inline-compose: <file-ref>` — run an inline-compose-class Markdown
    /// document inline.
    InlineCompose,
    /// `prompt: <file-ref>` — compose and execute the referenced document.
    Prompt,
    /// `shell: <string | string[]>` — run one or more approved shell commands.
    Shell,
    /// `side_effect: <action>` — run one Darkmatter safe side effect.
    SideEffect,
    /// `group: <group-ref | inline group>` — execute a group.
    Group,
    /// `task: <file-ref>` — expand an externalized `kind: task` file.
    Task,
    /// `sequence: <list | file-ref>` — a nested sequence container.
    Sequence,
}

impl ExecutableField {
    /// The frontmatter key this variant is spelled as.
    pub fn key(self) -> &'static str {
        match self {
            ExecutableField::Compose => "compose",
            ExecutableField::InlineCompose => "inline-compose",
            ExecutableField::Prompt => "prompt",
            ExecutableField::Shell => "shell",
            ExecutableField::SideEffect => "side_effect",
            ExecutableField::Group => "group",
            ExecutableField::Task => "task",
            ExecutableField::Sequence => "sequence",
        }
    }

    /// What a person calls the executable's target in a diagnostic, such as
    /// `prompt file`; [`key`](Self::key) is the authored property name.
    pub fn noun(self) -> &'static str {
        match self {
            ExecutableField::Compose => "compose file",
            ExecutableField::InlineCompose => "inline-compose file",
            ExecutableField::Prompt => "prompt file",
            ExecutableField::Shell => "shell command",
            ExecutableField::SideEffect => "side effect",
            ExecutableField::Group => "group",
            ExecutableField::Task => "task file",
            ExecutableField::Sequence => "sequence",
        }
    }

    /// The field as the construct a reference finding names: its key as
    /// written (`prompt:`) and what a person calls the file it references
    /// (`prompt file`, the [`noun`](Self::noun) of a document target). The
    /// finding's remedy names the key as the place to edit.
    pub fn construct(self) -> darkmatter::findings::HostConstruct {
        let (property, noun) = match self {
            ExecutableField::Compose => ("compose:", "compose file"),
            ExecutableField::InlineCompose => ("inline-compose:", "inline-compose file"),
            ExecutableField::Prompt => ("prompt:", "prompt file"),
            ExecutableField::Shell => ("shell:", "file"),
            ExecutableField::SideEffect => ("side_effect:", "file"),
            ExecutableField::Group => ("group:", "group file"),
            ExecutableField::Task => ("task:", "task file"),
            ExecutableField::Sequence => ("sequence:", "sequence file"),
        };
        darkmatter::findings::HostConstruct { property, noun }
    }

    /// Resolve a frontmatter key to its executable variant, if it is one.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "compose" => Some(ExecutableField::Compose),
            "inline-compose" => Some(ExecutableField::InlineCompose),
            "prompt" => Some(ExecutableField::Prompt),
            "shell" => Some(ExecutableField::Shell),
            "side_effect" => Some(ExecutableField::SideEffect),
            "group" => Some(ExecutableField::Group),
            "task" => Some(ExecutableField::Task),
            "sequence" => Some(ExecutableField::Sequence),
            _ => None,
        }
    }

    /// Every executable, in [`super::reserved::EXECUTABLE_KEYS`] order.
    pub const ALL: [Self; 8] = [
        Self::Compose, Self::InlineCompose, Self::Prompt, Self::Shell,
        Self::SideEffect, Self::Group, Self::Task, Self::Sequence,
    ];

    /// Whether the executable runs a Markdown document as a prompt
    /// (`compose:`, `inline-compose:`, or `prompt:`).
    pub fn runs_prompt(self) -> bool {
        matches!(self, Self::Compose | Self::InlineCompose | Self::Prompt)
    }
}

/// The executable half of a step or task: which field was declared, its raw
/// (unparsed) value, and the raw task options that accompanied it.
///
/// Phase 3 detects and validates exclusivity; the executable value and options
/// are parsed and executed in later phases (source resolution, task execution),
/// so they are retained verbatim here.
#[derive(Debug, Clone, PartialEq)]
pub struct StepExecutable {
    /// Which executable field was declared.
    pub field: ExecutableField,
    /// The declared executable value, verbatim.
    pub value: Value,
    /// The task-option keys/values (`with`, `timeout`, …) declared alongside.
    pub options: Map<String, Value>,
}

/// A reference to an externalized `kind: task` file (`task: <file-ref>`).
///
/// The reference is immutable at the referencing site in v1 — no field
/// patching — so it carries only the untouched file reference text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalTaskRef {
    /// The `<file-ref>` text, resolved via `FileReference` in later phases.
    pub reference: String,
}

/// How a group is named/located when a step declares `group:`.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupRef {
    /// The step's `group:` value is the full inline group object.
    Inline(Map<String, Value>),
    /// A `kind: group` file, referenced with the normal file-reference grammar.
    File {
        /// The untouched `<file-ref>` text.
        reference: String,
    },
    /// A named entry in a `kind: group-catalog` file: `{name}@{file-ref}`.
    Catalog {
        /// The group name (the portion before the first `@`).
        name: String,
        /// The catalog `<file-ref>` text (the portion after the first `@`).
        reference: String,
    },
}

// ---------------------------------------------------------------------------
// Sources
// ---------------------------------------------------------------------------

/// Provenance of a resolved sequence definition — where its steps came from.
///
/// Provenance is not just bookkeeping: it selects both the normalization
/// strictness ([`Self::strictness`]) and whether a zero-step result is an
/// authoring error or a graceful no-op ([`Self::is_dynamic`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequenceSource {
    /// Defined inline in the invoking document's frontmatter.
    Inline,
    /// A formal sequence document — a root `sequence:` list reached without an
    /// offset or operator, whether referenced or invoked directly.
    External {
        /// Absolute path to the resolved source file.
        path: PathBuf,
    },
    /// An arbitrary data file (or a sequence document reached through an
    /// offset/operator, or any JSONL/NDJSON file) used as foreign data.
    DataFile {
        /// Absolute path to the resolved source file.
        path: PathBuf,
        /// The authored property of the selected list in the file (`rows`
        /// for `-> rows`); empty for the file's root list.
        list: String,
        /// The operator that reshaped the selected rows, if any.
        operator: Option<super::grammar::SourceOperator>,
    },
    /// A whole-value `{{ … }}` expression in the invoking frontmatter.
    Expression,
    /// A whole-value `$( … )` shell expansion in the invoking frontmatter.
    Shell,
}

impl SequenceSource {
    /// Which normalization contract this provenance earns.
    ///
    /// Lists authored *for* sequences (inline and formal sequence documents)
    /// stay strict, so a missing `name` is caught as the typo it is. Foreign
    /// data — arbitrary files, expressions, shell output — is normalized
    /// leniently because its shape was never under the sequence author's
    /// control.
    pub fn strictness(&self) -> Strictness {
        match self {
            Self::Inline | Self::External { .. } => Strictness::Strict,
            Self::DataFile { .. } | Self::Expression | Self::Shell => Strictness::Lenient,
        }
    }

    /// Whether the entries came from runtime data rather than an authored
    /// sequence list. Either source can produce an empty sequence.
    pub fn is_dynamic(&self) -> bool {
        matches!(self, Self::DataFile { .. } | Self::Expression | Self::Shell)
    }

    /// Where item `index` of a data selection was written: the data file and
    /// the item's property in it (`[1]`, `rows[1]`). `None` for any other
    /// source, whose items are written where they resolve. The operators
    /// reshape items one for one, so the index is the authored one.
    pub fn data_row(&self, index: usize) -> Option<(PathBuf, String)> {
        match self {
            Self::DataFile { path, list, .. } => Some((path.clone(), format!("{list}[{index}]"))),
            _ => None,
        }
    }

    /// The resolved file this source was read from, when it was a file at all.
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            Self::External { path } | Self::DataFile { path, .. } => Some(path),
            Self::Inline | Self::Expression | Self::Shell => None,
        }
    }
}

/// How strictly an item list is normalized into step states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strictness {
    /// Objects must carry a string `name`; scalars must be strings.
    Strict,
    /// Number/boolean scalars coerce to string names, objects without a `name`
    /// receive their one-based ordinal as a name, and `null` items are still a
    /// typed error.
    Lenient,
}

// ---------------------------------------------------------------------------
// Plan
// ---------------------------------------------------------------------------

/// A single normalized step: its ordering index, display name, the authored
/// value (post-template, for provenance), and the generated [`StepState`].
#[derive(Debug, Clone, PartialEq)]
pub struct SequenceStep {
    /// Zero-based order in the sequence list (internal scheduling index; the
    /// author-facing one-based position lives in [`StepState::index`]).
    pub index: usize,
    /// Display name (mirrors [`StepState::name`]).
    pub name: String,
    /// The authored value verbatim: a JSON string for a scalar step, a JSON
    /// object for an object step (after any external `template` application).
    pub raw_state: Value,
    /// The generated per-step state injected into composition.
    pub state: StepState,
    /// The step's executable and task options, if it declares one. `None` runs
    /// the source document body (today's "headed" behavior).
    pub executable: Option<StepExecutable>,
}

/// A validated, normalized sequence plan ready for overlay construction.
#[derive(Debug, Clone, PartialEq)]
pub struct SequencePlan {
    /// Where the sequence definition came from.
    pub source: SequenceSource,
    /// Ordered, normalized steps.
    pub steps: Vec<SequenceStep>,
    /// Internal sequence failure policy; authored `fail_fast` is group-only.
    pub document_fail_fast: bool,
    /// The generated invocation correlation token, copied into every step's
    /// state and the root overlay.
    pub sequence_id: String,
    /// Authored mapping order for the document that declared the step list,
    /// positioned at that list — so step `i` is `authored.at(i)`.
    ///
    /// Default (no order source) whenever the steps did not come from an
    /// authored YAML list: a data file read through an offset or operator, a
    /// `{{ … }}` expression, or `$( … )` output. Those keep canonical order.
    pub authored: AuthoredOrder,
    /// The whole document that declared the list, when it came from one: the
    /// invoked document's inline list, or a whole file a root `sequence:`
    /// references (then the referenced file, not the invoking one). `None`
    /// for a data selection or a dynamic source.
    pub document_scope: Option<std::sync::Arc<super::document::SequenceDocumentScope>>,
}

impl SequencePlan {
    /// This plan carrying the invocation token `sequence_id`, in the plan and
    /// in every step's state.
    #[must_use]
    pub fn with_sequence_id(mut self, sequence_id: &str) -> Self {
        self.sequence_id = sequence_id.to_string();
        for step in &mut self.steps {
            step.state.sequence_id = sequence_id.to_string();
        }
        self
    }
}

// ---------------------------------------------------------------------------
// Overlay
// ---------------------------------------------------------------------------

/// Complete child position used to build the lexical `seq` root.
/// Neighbor rows are shallow and absent at sequence boundaries.
#[derive(Debug, Clone, PartialEq)]
pub struct SequenceStepOverlay {
    /// The current step's state.
    pub state: StepState,
    /// The previous step's state, or `None` on the first step.
    pub previous: Option<StepState>,
    /// The next step's state, or `None` on the last step.
    pub next: Option<StepState>,
    /// The invocation token exposed as `seq.run_id`.
    pub sequence_id: String,
}

impl SequenceStepOverlay {
    /// Build the internal overlay payload. `layered_set_overrides` extracts
    /// `seq` into its separate runtime channel before applying frontmatter.
    pub fn as_set_overrides(&self, user_set: Option<Value>) -> Value {
        let mut map = Map::new();

        if let Some(Value::Object(user_map)) = user_set {
            for (key, value) in user_map {
                map.insert(key, value);
            }
        }

        map.insert("seq".into(), crate::composition::lifecycle::bindings::SequenceBinding::step(self, Vec::new()).to_value());

        Value::Object(map)
    }
}

// ---------------------------------------------------------------------------
// Outputs and runtime mutation
// ---------------------------------------------------------------------------

/// One entry in the accumulating `outputs` array. A single task contributes a
/// string; a parallel group contributes one nested array in declaration order,
/// giving the whole array the shape `(string | string[])[]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputEntry {
    /// A single task's captured, undecorated final stdout.
    Single(String),
    /// A parallel group's per-task outputs, one per task in declaration order.
    Nested(Vec<String>),
}

impl OutputEntry {
    /// Render as the JSON value pushed onto `outputs`.
    pub fn to_value(&self) -> Value {
        match self {
            OutputEntry::Single(s) => Value::String(s.clone()),
            OutputEntry::Nested(items) => {
                Value::Array(items.iter().cloned().map(Value::String).collect())
            }
        }
    }
}

/// A single runtime state mutation performed by the `set` side effect: a
/// top-level key, its new typed value, and the prior value it replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeMutation {
    /// The top-level state key that was written.
    pub key: String,
    /// The value written.
    pub value: Value,
    /// The value present before the write (`null` when the key was absent).
    pub prior: Value,
    /// The file that authored the value, if the mutation came from a stack.
    pub source: Option<std::path::PathBuf>,
}
