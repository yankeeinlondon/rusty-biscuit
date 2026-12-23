//! Composition-specific error types.

use std::ops::Range;
use std::path::{Path, PathBuf};

use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::errors::{BlockError, ErrorHeader, StatusBlockExt};
use biscuit_terminal::prelude::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use chrono::{DateTime, Utc};
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::context::merge::CtxMergeError;
use darkmatter::markdown::compose::shell_expansion::{ShellCommandOrigin, ShellExpansionError};

use darkmatter::markdown::compose::expression::file_suggestions::DEFAULT_MAX_SUGGESTIONS;
use darkmatter::markdown::compose::expression::{
    ExpressionError, FileRefFailure, FileReferenceDiagnostic, ParseError, suggest_sibling_files,
};
use serde_json::{Value, json};

use super::frontmatter_excerpt::FrontmatterExcerpt;
use super::sequence::task::RunawayTrip;
use super::types::{LoopOwner, ResolutionMode, ResolvedCompositionSource, SessionInteractivitySource};
use crate::diagnostics::{
    Category, Diagnostic, DiagnosticRole, DiagnosticSnapshot, Disposition, Origin, code_spec,
    null_detail_for,
};
use crate::harness::ResolutionDetail;
use crate::provider::Provider;
use thiserror::Error;

mod empty_prompt;
mod fault;
mod lifecycle_authoring;
mod lifecycle_preflight;
mod site;
mod user_events;
#[cfg(test)]
#[path = "user_events/tests.rs"]
mod execution_user_events;
pub use empty_prompt::{InlinePromptInput, prompt_body};
pub use fault::{Fault, FaultFacts, LoopActionRule, LoopRule, ProxyBootstrapStage, RemovedSpelling, Rule, SequenceRule};
pub use darkmatter::lifecycle::error::{RemovedRule, ShapeFault, ShapeRule};
pub use site::{SequenceSite, SequenceStateFinding, SettingOrigin};
#[allow(missing_docs)]
mod render;
pub use render::LaunchTask;
pub(crate) use render::unknown_current_member_in;
pub(crate) use render::{offending_pointer, pointer_to_dotted};
#[cfg(test)]
use render::render_agent_resolution_failed_body;

/// Exit code emitted when a loop run halts because a provider rate-limit
/// signal was observed and the configured policy was `abort` (or pause was
/// unsafe due to a missing `reset_at`).
///
/// Mirrors `EX_TEMPFAIL` (`75`) from BSD `sysexits.h` so shell wrappers can
/// distinguish a transient rate-limit halt from a generic non-zero exit
/// (typically `1`).
pub const LOOP_RATE_LIMITED_EXIT_CODE: i32 = 75;

pub(crate) fn indexed_property(property: &str, index: usize) -> String {
    format!("{property}[{index}]")
}

/// Why a shell command could not be approved at pre-flight.
///
/// The `reason` facet of `composition.shell_approval`. Deliberately a closed
/// enum rather than the prose it replaced: an author who wants to react to a
/// blacklist hit but not to a missing approval handler needs a value to match,
/// and re-deriving one by parsing `Display` is what this feature exists to stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellApprovalFailure {
    /// The command matched Claudine's blacklist; carries the catalog's reason.
    Blacklisted(String),
    /// Approval was required, but no approval handler was available — a
    /// non-interactive run with an unwhitelisted command.
    NoHandler,
}

impl ShellApprovalFailure {
    /// The stable snake_case slug projected to `err.detail.reason`.
    pub fn as_str(&self) -> &'static str {
        match self {
            ShellApprovalFailure::Blacklisted(_) => "blacklisted",
            ShellApprovalFailure::NoHandler => "no_handler",
        }
    }

    /// The human-facing message, byte-identical to the prose each of these
    /// failures carried inside `PreFlightFailed(String)` before the approval
    /// family was typed — the text is a user-visible surface, and typing the
    /// error is not a licence to reword it.
    fn message(&self, command: &str, source_file: &Path, line: usize, property: Option<&str>) -> String {
        let location = match (line, property) {
            (1.., _) => format!("{}:{line}", biscuit_file::to_forward_slash_string(source_file)),
            (0, Some(property)) => format!("{} (frontmatter `{property}`)", biscuit_file::to_forward_slash_string(source_file)),
            (0, None) => biscuit_file::to_forward_slash_string(source_file),
        };
        match self {
            ShellApprovalFailure::Blacklisted(reason) => {
                format!("Shell command '{command}' at {location} is blacklisted: {reason}")
            }
            ShellApprovalFailure::NoHandler => format!(
                "Shell command '{command}' at {location} requires approval but no approval \
                 handler is available. Add to whitelist or run interactively."
            ),
        }
    }
}

/// Where [`CompositionError::ShellCommandDenied`] says the command was written.
fn denied_location(source_file: &Path, line: usize, property: Option<&str>) -> String {
    match (line, property) {
        (0, Some(property)) => format!("{}, frontmatter `{property}`", source_file.display()),
        _ => format!("{}, line {line}", source_file.display()),
    }
}

/// Why a task's `when:` guard raised at its turn.
#[derive(Error, Debug)]
pub enum TaskGuardFailure {
    /// The guard no longer parses. Preflight checks it, so this is the
    /// fail-closed path for a guard that changed after preflight.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The guard raised while it was evaluated.
    #[error(transparent)]
    Evaluate(#[from] super::lifecycle::context::LifecycleCause),
}

/// Errors that can occur during composition workflows.
#[derive(Error, Debug)]
pub enum CompositionError {
    /// The file reference string could not be parsed.
    #[error("invalid file reference `{reference}`: {source}")]
    InvalidReference {
        /// The raw reference string that failed to resolve.
        reference: String,
        /// The typed resolution failure from `biscuit-file`.
        #[source]
        source: biscuit_file::FileReferenceError,
    },

    /// The request's file-resolution context could not be built, so no
    /// reference could be resolved.
    #[error(transparent)]
    ResolutionContext(#[from] darkmatter::markdown::compose::ContextBuildError),

    /// A file reference the author wrote in their prompt document could not be
    /// resolved to a usable file.
    ///
    /// The semantic boundary between a lower-layer resolution failure and the
    /// authoring surface that asked for it: the typed [`source`] says *why*
    /// resolution failed, and this wrapper says *which authored value* asked,
    /// *where* it was written, and *which lifecycle event* was running.
    ///
    /// It owns `composition.invalid_file_reference` for **every** such surface
    /// — proxying, expressions, schemas, transclusion. A surface is told apart
    /// by the `event` and `property` keys in structured detail, never by a
    /// surface-specific code, so one `when: err.code == "…"` clause keeps
    /// matching as new surfaces adopt it.
    ///
    #[error("{}: cannot resolve `{}`: {source}", context.property, context.reference)]
    InvalidFileReference {
        /// Where the reference was authored. Boxed so the context's five
        /// fields do not widen every `Result<_, CompositionError>` in the
        /// crate — the *context* is the safe thing to box, not the `source`.
        context: Box<FileReferenceContext>,
        /// The typed resolution failure.
        ///
        /// Deliberately **not** boxed: `#[source]` on a `Box<ConcreteError>`
        /// publishes `Box<ConcreteError>` to the cause chain, and `Box`'s own
        /// `Error::source` skips straight to the inner error's *source* — so
        /// the concrete error would never be a chain member and
        /// [`as_diagnostic`](crate::diagnostics::as_diagnostic) could never
        /// downcast to it.
        #[source]
        source: crate::harness::HarnessError,
    },

    /// Legacy unstructured representation of a resolved file that does not exist.
    ///
    /// New top-level resolution uses [`Self::FileReferenceNoMatch`] so the
    /// candidate record is retained. This arm remains for compatibility with
    /// callers that construct the historical error directly.
    #[error("{}", darkmatter::markdown::errors::with_glob_hint(format!("file not found: {}", .0), biscuit_file::ResolutionFailure::NoMatch, .0))]
    FileNotFound(String),

    /// A top-level operation-file reference produced a clean resolver no-match.
    #[error("{}", darkmatter::markdown::errors::with_glob_hint(format!("file not found: {}", .reference), biscuit_file::ResolutionFailure::NoMatch, .reference))]
    FileReferenceNoMatch {
        /// The exact reference authored at the command boundary.
        reference: String,
        /// The captured resolver inputs and ordered probe record.
        resolution: Box<ResolutionDetail>,
        /// Repository-local advisory paths computed by the recovery layer.
        suggestions: Vec<String>,
    },

    /// The file is not a Markdown document.
    #[error("not a Markdown file (expected .md or .markdown): {0}")]
    NotMarkdown(String),

    /// The Markdown file could not be loaded or parsed.
    #[error(
        "failed to load Markdown: {}: {source}",
        biscuit_file::to_forward_slash_string(path)
    )]
    MarkdownLoad {
        /// The file whose load/parse failed.
        path: PathBuf,
        /// The typed lower-layer cause.
        #[source]
        source: MarkdownLoadCause,
    },

    /// The document's frontmatter (the YAML between the leading `---` markers)
    /// is present but failed to parse.
    ///
    /// Distinct from [`Self::PromptPropertyMissing`]: the frontmatter block
    /// exists but is malformed, so *no* properties — including `prompt` — could
    /// be read. Surfacing this separately stops a YAML syntax error (e.g.
    /// inconsistent block-scalar indentation) from masquerading as a missing
    /// property.
    ///
    /// Carries the typed `MarkdownError` so the CLI's top-level walker renders
    /// Darkmatter's rich frontmatter-parse block (file link, YAML location,
    /// offending-line excerpt) instead of a flat string.
    #[error("failed to parse frontmatter: {0}")]
    FrontmatterParse(#[source] MarkdownError),

    /// Inline composition requires a `prompt` frontmatter property.
    #[error("frontmatter is missing a `prompt` property")]
    PromptPropertyMissing,

    /// The `prompt` frontmatter property is not a string.
    #[error("frontmatter `prompt` must be a string, got {0}")]
    PromptPropertyWrongType(String),

    /// `inline-compose` was run on a document that authors both a non-null
    /// `prompt` and a non-null `sequence` — i.e. an inline sequence. Such a
    /// document must be run with `claudine sequence` so each sequence state
    /// invokes an inline-compose using `prompt`.
    ///
    /// Detected against the *authored* frontmatter (not command-line overrides),
    /// before prompt-type validation, schema processing, composition, provider
    /// selection, or execution. The authored frontmatter is shown as a YAML
    /// block by enriching this error via
    /// [`enrich_frontmatter`](CompositionError::enrich_frontmatter); the block
    /// is TTY-gated by the [`FrontmatterExcerpt`] like every other
    /// frontmatter-rooted error.
    #[error("`inline-compose` cannot run a document configured as a sequence")]
    InlineComposeSequenceMismatch {
        /// The resolved absolute path to the source document.
        source_path: PathBuf,
    },

    /// Darkmatter composition failed for a reason other than a known
    /// structured shell-expansion failure.
    ///
    /// Carries the typed `MarkdownError` so the CLI's top-level walker can
    /// render a rich `BlockError` report (transclusion cycles, reference
    /// errors, etc.) instead of a flat string.
    #[error("compose failed: {0}")]
    ComposeFailed(#[source] MarkdownError),

    /// A shell expansion directive inside the composed document failed in a
    /// structurally-known way. Carries the underlying `ShellExpansionError`
    /// so the CLI layer can render a rich, source-aware error report.
    ///
    /// The `Display` impl of this variant intentionally matches the legacy
    /// `ComposeFailed` wrapper so callers that only use `to_string()` stay
    /// compatible, while callers that want structured data can `match` on
    /// the variant itself.
    #[error("compose failed: Shell expansion failed: {error}")]
    ShellExpansionFailed {
        /// The file being composed when the shell expansion error fired.
        source_path: PathBuf,
        /// The underlying structured shell expansion error.
        #[source]
        error: Box<ShellExpansionError>,
    },

    /// A block or transclusion directive of the body an inline run generates
    /// from a frontmatter property (its `prompt`) failed, and Darkmatter
    /// located the failure only in that generated body.
    ///
    /// The generated body's lines and text are not the file's, and nothing
    /// proves which line of the YAML holds the directive, so this names the
    /// file and the property alone: `message` carries no position. A failing
    /// `::shell-block` command's own failure is `command`, reported at the
    /// same property. Its code is the `composition.failed` a `ComposeFailed`
    /// of the same directive has.
    #[error("compose failed: {} (frontmatter `{property}`): {message}", biscuit_file::to_forward_slash_string(source_path))]
    InlinePromptDirectiveFailed {
        /// The source file the property was authored in.
        source_path: PathBuf,
        /// The frontmatter property whose text was composed.
        property: String,
        /// Darkmatter's reason, without the generated body's position.
        message: String,
        /// The failure's own next step (Darkmatter's remedy for the
        /// directive that failed), which the block's hint and the dry run's
        /// row both show.
        remedy: String,
        /// A failing block command's shell failure, at `property`.
        #[source]
        command: Option<Box<ShellExpansionError>>,
        /// Darkmatter's typed failure of a `::toc-linking` chain no
        /// alternative of which resolves, kept so a host can tell it is the
        /// same cause as another report of that directive. It names no
        /// document and no line (`0`), as `message` names no position.
        cause: Option<Box<MarkdownError>>,
        /// The grammar rule and operands Darkmatter's `directive/malformed`
        /// event proved for the failing directive, which this error's event
        /// sends in place of `message`. `None` for a failure of another
        /// family (a block command, a condition, a reference).
        facts: Option<Box<serde_json::Map<String, serde_json::Value>>>,
    },

    /// No installed providers can run composition.
    #[error("no runnable providers available (all excluded or uninstalled)")]
    NoRunnableProviders,

    /// The `agent` frontmatter hint does not match any known provider.
    #[error("agent hint `{0}` does not match any known provider")]
    AgentHintInvalid(String),

    /// Agent resolution could not select a runnable provider in the current
    /// session (non-TTY, or the user cancelled the interactive picker).
    #[error("agent resolution failed for {source_path}: {state:?}")]
    AgentResolutionFailed {
        /// The prompt file whose `agent` hint could not be resolved.
        source_path: PathBuf,
        /// Classified state explaining why resolution failed.
        state: super::types::AgentResolutionState,
        /// Installed providers at the time of resolution (for diagnostic lists).
        installed: Vec<Provider>,
    },

    /// A sequence task's own provider hint can never select a provider, found
    /// at preflight before any task launched or, for a hint decided at
    /// launch, when the task's document is prepared, before it spawns.
    #[error("{task} cannot select a provider from `{property}` in {}: {problem}", hint_path.display())]
    SequenceTaskProviderSelection {
        /// A label locating the task.
        task: String,
        /// The document that authored the task.
        task_path: PathBuf,
        /// The file that wrote the hint: the task's prompt document, the file
        /// whose `with` set it, or the sequence for a caller setter.
        hint_path: PathBuf,
        /// The hint's source-rooted property (`agent`, `tasks[1].with.agent`).
        property: String,
        /// The enclosing containers, outermost first (`group \`review\``).
        /// A boxed slice, so the variant stays within the error size limit.
        containers: Box<[String]>,
        /// Why no provider can be selected. Boxed: the classified state it
        /// may carry would otherwise widen every `CompositionError`.
        problem: Box<SequenceTaskProviderProblem>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// The `agent` frontmatter property is not a valid type.
    #[error("frontmatter `agent` must be a string or array of strings, got {0}")]
    AgentHintWrongType(String),

    /// The `model` frontmatter property is not a valid type.
    #[error("frontmatter `model` must be a string or array of strings, got {0}")]
    ModelHintWrongType(String),

    /// The `interactive` frontmatter property is not a boolean.
    #[error("frontmatter `interactive` must be a boolean (true/false), got {0}")]
    InteractiveHintWrongType(String),

    /// The `yolo` frontmatter property is not a boolean.
    #[error("frontmatter `yolo` must be a boolean (true/false), got {0}")]
    YoloHintWrongType(String),

    /// The `agent` frontmatter hint matches multiple providers.
    #[error("agent hint `{hint}` is ambiguous; matches: {matches}")]
    AgentHintAmbiguous {
        hint: String,
        matches: String,
        /// The matched providers for interactive disambiguation.
        providers: Vec<Provider>,
    },

    /// Provider selection could not resolve in the current mode.
    #[error(
        "could not resolve provider in {mode} mode; installed: {installed:?}, \
         favorite_agent: {favorite_agent:?}, frontmatter_agent_present: {frontmatter_agent_present}"
    )]
    SelectionUnavailable {
        mode: ResolutionMode,
        installed: Vec<Provider>,
        favorite_agent: Option<Provider>,
        frontmatter_agent_present: bool,
    },

    /// A model is required but none was resolved.
    #[error("model selection failed for {provider}: {reason}")]
    ModelSelectionFailed { provider: Provider, reason: String },

    /// Interactive selection is required but no TTY is available.
    #[error(
        "interactive provider selection required but no TTY available; use an explicit provider flag (--claude, --codex, etc.) or add an `agent` frontmatter property"
    )]
    InteractiveSelectionRequired,

    /// Inline composition in interactive mode is not supported for this provider
    /// because it cannot capture the final assistant message.
    #[error(
        "inline-compose in interactive mode (from {source_kind}) is not supported for {provider}; \
         the provider cannot capture the final assistant message"
    )]
    InlineInteractiveUnsupported {
        /// Provider that does not support interactive inline closure.
        provider: String,
        /// Why the session resolved to interactive mode.
        source_kind: SessionInteractivitySource,
        /// Who set the session interactive, when known.
        origin: Option<Box<SettingOrigin>>,
    },

    /// An interactive session was given a wall-clock or step-silence timeout,
    /// which an interactive session never honors.
    #[error("interactive mode (from {source_kind}) cannot be used with {flag}")]
    InteractiveTimeoutConflict {
        /// Why the session resolved to interactive mode.
        source_kind: SessionInteractivitySource,
        /// The timeout named, `--timeout` or `--step-timeout`, whether the
        /// flag, the frontmatter key, or the environment variable set it.
        flag: &'static str,
        /// Who set the session interactive, when known.
        interactive_origin: Option<Box<SettingOrigin>>,
        /// Who supplied the timeout: the flag, the document's key, or the
        /// environment variable; `None` when unknown.
        timeout_origin: Option<Box<SettingOrigin>>,
    },

    /// A provider argument forwarded after the composition file does not
    /// fit the switch types researched for the provider the run resolved:
    /// a value the switch needs, does not take, or takes only attached.
    #[error("{0}")]
    ProviderTailMismatch(super::ownership::TailMismatch),

    /// The provider needs a model in a non-interactive run, and neither the
    /// `-m` flag, the document, the provider's variables, nor its own
    /// configuration supplied one.
    // The text is the one the untyped refusal printed before this variant.
    #[error(
        "No model specified! {provider} requires a model in non-interactive mode.\n\
         You can set one with any of the following methods:\n\
         \n  • use the CLI switch --model <model>{}\
         \n  • add a model entry to {provider}'s own configuration",
        if env_vars.is_empty() { String::new() } else { format!("\n  • set {} to a valid model name", env_vars.join(" or ")) }
    )]
    ModelRequired {
        /// The provider, as it is displayed.
        provider: String,
        /// The provider's model variables, any of which would supply one.
        env_vars: Vec<String>,
        /// Who chose the provider, when a document's `agent` did.
        provider_origin: Option<Box<SettingOrigin>>,
    },

    /// Inline completion was requested without the active document's guard.
    ///
    /// A wiring error, not an authoring one: the guard is captured whenever an
    /// inline document is invoked or adopted, so its absence means a caller
    /// assembled a [`CompletionContext`] the mode cannot serve.
    ///
    /// [`CompletionContext`]: super::completion::CompletionContext
    #[error(
        "inline completion for {} requires the active document's inline guard",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    InlineGuardMissing {
        /// The active document whose guard was absent.
        source_path: PathBuf,
    },

    /// The agent's inline document could not be read back after the run.
    #[error(
        "could not read the inline document {}: {source}",
        biscuit_file::to_forward_slash_string(path)
    )]
    InlineArtifactUnreadable {
        /// The active document the agent was asked to edit.
        path: PathBuf,
        /// The typed OS failure the read raised.
        #[source]
        source: std::io::Error,
    },

    /// The agent's inline document could not be reconciled with the
    /// closure-owned nodes.
    ///
    /// Carries the typed `MarkdownError` so the CLI's top-level walker renders
    /// Darkmatter's frontmatter-edit block (malformed YAML, a non-mapping root,
    /// or a duplicate owned key) instead of a flat string. The document path is
    /// deliberately absent: `MarkdownError` alone already sits at the
    /// `clippy::result_large_err` floor, and the caller names the file.
    #[error("could not reconcile the inline document: {0}")]
    InlineArtifactEditFailed(#[source] MarkdownError),

    /// The agent's frontmatter edit cannot be saved as written.
    ///
    /// Either it is not valid YAML after the closure's narrow repair (a
    /// duplicate key, bad nesting, a missing delimiter), or a value the agent
    /// wrote that must be stored as a literal token has no exact source span.
    /// The caller rolls the document back to its pre-run bytes.
    #[error(
        "the agent's frontmatter edit to {} cannot be saved: {rejection}",
        biscuit_file::to_forward_slash_string(path)
    )]
    InlineAgentFrontmatterRejected {
        /// The active document the agent edited.
        path: PathBuf,
        /// The line, value, and reason at fault.
        rejection: Box<super::closure::AgentFrontmatterRejection>,
    },

    /// The agent left the document body empty or semantically unchanged.
    ///
    /// The body half of the completion verdict (spec §D5). Never carries a
    /// stamp: the closure refuses before writing anything.
    #[error(
        "the agent did not update {} (body {reason})",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    CompletionBodyUnchanged {
        /// The active document the verdict was taken against.
        source_path: PathBuf,
        /// Whether the candidate body was empty or unchanged.
        reason: super::closure::BodyRejection,
    },

    /// The document does not satisfy its `$schema` at the completion seam.
    ///
    /// The schema half of the completion verdict (spec §D5). For
    /// `inline-compose` the successfully written artifact is intentionally
    /// kept; only the run's terminal signal changes.
    #[error(
        "{} does not satisfy its schema at completion ({} {})",
        biscuit_file::to_forward_slash_string(source_path),
        problems.len(),
        if problems.len() == 1 { "problem" } else { "problems" }
    )]
    CompletionSchemaFailed {
        /// The active document the verdict was taken against.
        source_path: PathBuf,
        /// Per-property failures, in schema declaration order.
        problems: Vec<super::completion::CompletionProblem>,
        /// Full per-property status rendered by the same component used before
        /// launch.
        status: super::schema::SchemaStatusReport,
    },

    /// A required prompt property is certainly missing at completion, and
    /// nothing the attempt can still do before the check supplies it.
    ///
    /// Raised before the provider starts, so the attempt routes through
    /// `blocked` with `err.code == 'output/required-property'`. The finding
    /// carries the registered detail; the registered template words it.
    #[error(
        "{} cannot complete: its required property `{}` is missing and nothing before completion supplies it",
        biscuit_file::to_forward_slash_string(source_path),
        finding.property()
    )]
    RequiredProperty {
        /// The prompt document the attempt would launch.
        source_path: PathBuf,
        /// The refusal ([`Severity::Error`](darkmatter::findings::Severity::Error)).
        finding: Box<darkmatter::lifecycle::prompt_completion::RequiredPropertyFinding>,
    },

    /// Restoring the inline guard's captured baseline failed.
    ///
    /// The rollback cause attached to an initiating failure (spec §D4). Its
    /// presence means the document on disk is whatever the run left behind:
    /// the initiating diagnostic is retained, and nothing may claim the file
    /// was restored.
    #[error(
        "could not restore {} to its pre-run state: {source}",
        biscuit_file::to_forward_slash_string(path)
    )]
    InlineRollbackFailed {
        /// The active document whose restoration failed.
        path: PathBuf,
        /// The typed OS failure the restoring write raised.
        #[source]
        source: std::io::Error,
    },

    /// The document's existing `hash` frontmatter property is malformed.
    ///
    /// Carries the typed `MarkdownError` so the CLI's top-level walker renders
    /// Darkmatter's `MalformedStoredHash` block instead of a flat string.
    #[error("malformed stored `hash` property: {0}")]
    InlineHashMalformed(#[source] MarkdownError),

    /// The inline closure could not edit the document's captured baseline, so
    /// inline composition refused to start.
    ///
    /// Raised by inline preparation before the prompt is composed (so before
    /// any frontmatter `$(…)` runs) and before the guardrail file is written.
    /// It reports only that the baseline itself is unusable; a document that
    /// passes can still become uneditable through later agent or external
    /// edits, which the closure reports as its own errors.
    ///
    /// The cause is boxed because `MarkdownError` already sits at the
    /// `clippy::result_large_err` floor, so the chain carries
    /// `Box<MarkdownError>`.
    #[error(
        "inline-compose cannot start: the frontmatter of {} cannot be edited by the inline \
         closure: {source}",
        biscuit_file::to_forward_slash_string(path)
    )]
    InlineBaselineUnstampable {
        /// The active document whose baseline was rehearsed.
        path: PathBuf,
        /// Darkmatter's typed refusal, usually `FrontmatterTextEdit` or
        /// `MalformedStoredHash`.
        #[source]
        source: Box<MarkdownError>,
    },

    /// Atomic file write failed during inline composition.
    ///
    /// Carries the file path and the unboxed [`std::io::Error`] that
    /// `atomic_write` raised, so both reach the CLI walker instead of being
    /// flattened to a string.
    ///
    /// The source was a `Box<ClaudineError>` until `atomic_write` was narrowed
    /// to `io::Result`. The box was mandatory then — `ClaudineError` can itself
    /// hold a `CompositionError`, so an unboxed field made the type infinitely
    /// sized — and it made the cause invisible to `as_diagnostic`, which is a
    /// downcast list over concrete types and cannot see through a `Box`. An
    /// `io::Error` source has neither problem.
    #[error("atomic write to {path} failed: {source}")]
    AtomicWriteFailed {
        /// The file whose atomic write failed.
        path: PathBuf,
        /// The underlying typed write failure.
        #[source]
        source: std::io::Error,
    },

    /// Repository discovery at the launch directory failed, so a lifecycle
    /// run cannot know the caller's working tree and does not run. Only a
    /// successful observation of no working tree lets the launch directory
    /// bound lifecycle writes instead.
    #[error(
        "lifecycle actions cannot run: repository discovery at the launch directory {} failed: {source}",
        launch_dir.display()
    )]
    LaunchRepositoryUnreadable {
        /// The directory Claudine was launched from.
        launch_dir: PathBuf,
        /// The retained discovery failure.
        #[source]
        source: std::sync::Arc<sniff::SniffError>,
    },

    /// The composition target file lacks required read/write permissions.
    ///
    /// Carries the unboxed [`std::io::Error`] the read+write open probe raised,
    /// so the OS-level reason (`permission denied`, `is a directory`, a broken
    /// symlink) reaches a handler instead of only the flattened `Display` text.
    #[error(
        "insufficient file permissions (need read+write): {}: {source}",
        biscuit_file::to_forward_slash_string(path)
    )]
    InsufficientFilePermissions {
        /// The file whose read+write probe failed.
        path: PathBuf,
        /// The typed OS failure the probe raised.
        #[source]
        source: std::io::Error,
    },

    /// Pre-flight shell command discovery failed.
    ///
    /// Carries the typed `MarkdownError` so the CLI's top-level walker can
    /// render a rich `BlockError` report (e.g. transclusion cycles or
    /// reference errors encountered while walking the document graph) instead
    /// of a flat string.
    #[error("pre-flight discovery failed: {0}")]
    PreFlightDiscoveryFailed(#[source] MarkdownError),

    /// A pre-flight failure carrying only prose.
    ///
    /// This variant is **not** the shell-approval surface: it carries prose, so
    /// it cannot claim `composition.shell_approval` without parsing its own
    /// `Display` to find out which failure it is. The approval failures have
    /// [`ShellApprovalUnavailable`] and [`ShellCommandDenied`] instead.
    ///
    /// Both of its former production constructors are now typed —
    /// [`PreFlightShellAuditFailed`] and [`PreFlightStateBuildFailed`] — so
    /// nothing in `lib/src` builds this variant today. It is retained as the
    /// enum's documented prose anchor: `error-architecture.md` cites it as the
    /// worked example of why a prose error must not claim a code, and its
    /// `composition.failed` mapping is pinned by
    /// `preflight_failed_does_not_claim_the_approval_code`.
    ///
    /// [`ShellApprovalUnavailable`]: CompositionError::ShellApprovalUnavailable
    /// [`ShellCommandDenied`]: CompositionError::ShellCommandDenied
    /// [`PreFlightShellAuditFailed`]: CompositionError::PreFlightShellAuditFailed
    /// [`PreFlightStateBuildFailed`]: CompositionError::PreFlightStateBuildFailed
    #[error("pre-flight shell approval failed: {0}")]
    PreFlightFailed(String),

    /// A shell-audit failure outside the approval family, raised while checking
    /// a discovered command against policy.
    ///
    /// Split out of [`PreFlightFailed`]'s prose so the [`HarnessError`] the
    /// audit raised stays a downcastable member of the cause chain. The two
    /// approval-family `HarnessError` variants are destructured before this arm
    /// and become [`ShellCommandDenied`] / [`ShellApprovalUnavailable`]; every
    /// other variant lands here.
    ///
    /// The source is deliberately **not** boxed, for the reason
    /// [`InvalidFileReference`] records: a `#[source]` on a `Box<HarnessError>`
    /// publishes the *box* to the chain, so
    /// [`as_diagnostic`](crate::diagnostics::as_diagnostic) — a downcast list
    /// over concrete types — could never resolve the `HarnessError` behind it.
    ///
    /// `Display` is byte-identical to the `PreFlightFailed(e.to_string())` it
    /// replaced; `err.code` and `err.detail` are the `HarnessError`'s.
    ///
    /// [`PreFlightFailed`]: CompositionError::PreFlightFailed
    /// [`HarnessError`]: crate::harness::HarnessError
    /// [`ShellCommandDenied`]: CompositionError::ShellCommandDenied
    /// [`ShellApprovalUnavailable`]: CompositionError::ShellApprovalUnavailable
    /// [`InvalidFileReference`]: CompositionError::InvalidFileReference
    #[error("pre-flight shell approval failed: {source}")]
    PreFlightShellAuditFailed {
        /// The typed shell-audit failure.
        #[source]
        source: crate::harness::HarnessError,
    },

    /// Building the early-binding state for lifecycle shell resolution failed.
    ///
    /// Split out of [`PreFlightFailed`]'s prose so the [`CtxMergeError`] stays a
    /// chain member. `Display` is byte-identical to the `format!` it replaced.
    ///
    /// [`PreFlightFailed`]: CompositionError::PreFlightFailed
    #[error(
        "pre-flight shell approval failed: lifecycle shell pre-flight: \
         building early-binding state failed: {source}"
    )]
    PreFlightStateBuildFailed {
        /// The typed `ctx` merge failure from Darkmatter's state builder.
        #[source]
        source: CtxMergeError,
    },

    /// A shell command the author wrote could not be approved at pre-flight,
    /// for a reason other than the user declining it.
    ///
    /// Split out of [`PreFlightFailed`]'s prose so the approval family can own
    /// `composition.shell_approval` and project `command` / `source_path` /
    /// `line` / `reason` as structured detail. `failure` is what tells a
    /// blacklist hit from a missing handler, so no surface needs its own code.
    ///
    /// [`PreFlightFailed`]: CompositionError::PreFlightFailed
    #[error("pre-flight shell approval failed: {}", failure.message(command, source_file, *line, property.as_deref()))]
    ShellApprovalUnavailable {
        /// The authored command that could not be approved.
        command: String,
        /// The document the command was written in.
        source_file: PathBuf,
        /// 1-based line of the command; `0` when the source carries no line.
        line: usize,
        /// The frontmatter property the command was written in: a `$(...)`
        /// value, or an inline run's `prompt`, whose commands have no proven
        /// line. `None` for a body or lifecycle command.
        property: Option<String>,
        /// Why approval could not be obtained.
        failure: ShellApprovalFailure,
        /// The command's opener in `source_file`, with that file's text,
        /// when discovery proved where it was written: a report shows the
        /// line and its neighbors from it.
        authored: Option<Box<darkmatter::markdown::AuthoredSpan>>,
    },

    /// The user denied a shell command during pre-flight approval.
    #[error(
        "Aborted: shell command '{command}' was denied during pre-flight approval \
         (source: {}). No provider session was started.",
        denied_location(source_file, *line, property.as_deref())
    )]
    ShellCommandDenied {
        command: String,
        source_file: PathBuf,
        line: usize,
        /// As [`CompositionError::ShellApprovalUnavailable`]'s `property`.
        property: Option<String>,
        /// As [`CompositionError::ShellApprovalUnavailable`]'s `authored`.
        authored: Option<Box<darkmatter::markdown::AuthoredSpan>>,
    },

    /// A lifecycle frontmatter property has an invalid value.
    #[error("invalid lifecycle property `{property}`: {message}")]
    LifecycleInvalid {
        /// The frontmatter property that failed to parse (e.g. `"success"`).
        property: String,
        /// The underlying deserialization error message.
        message: String,
        /// The source file whose frontmatter contained the invalid property.
        source_file: PathBuf,
        /// The unknown field name extracted from the serde error (e.g. `"speak"`).
        unknown_field: Option<String>,
        /// The valid field names, when the error is an unknown field.
        expected_fields: Vec<String>,
        /// The grammar rule the value breaks; an event sends it in place of
        /// `message`.
        fault: ShapeFault,
    },

    /// One lifecycle dictionary holds both `say` and its alias `speak`.
    ///
    /// The two keys name the same canonical verb, and a dictionary holds each
    /// canonical verb at most once. Carries the dictionary's authored path.
    #[error("lifecycle dictionary `{0}` has both `say` and `speak`; they are the same verb, so use one")]
    LifecycleSayConflict(String),

    /// A lifecycle `effect` action names an unknown sound effect.
    ///
    /// Carries the action's authored path and the name.
    #[error("lifecycle property `{0}` references unknown sound effect `{1}`")]
    LifecycleUnknownEffect(String, String),

    /// A single-pass lifecycle expression authors a `{{ … }}` span inside a
    /// quoted string literal.
    ///
    /// A whole-value communication field, a `when`/`while`/`until` predicate, a
    /// stack action operand, and a `proxy … with` value are each evaluated
    /// exactly once, so the nested span can never interpolate: it would reach
    /// the side effect as raw text. Raised at prepare time, or for a referenced
    /// sequence document by the preflight pre-scan before shell approval, so no
    /// provider process exists yet.
    #[error(
        "lifecycle property `{property}` nests `{nested}` inside the string literal {literal} ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleNestedSpanInLiteral {
        /// The prompt file whose lifecycle frontmatter holds the literal.
        source_path: PathBuf,
        /// Authored lifecycle path, e.g. `success[0].say.text` or
        /// `finalize[0].when`.
        property: String,
        /// The authored literal, quotes included.
        literal: String,
        /// The nested span as authored, e.g. `{{ctx.repo_name}}`.
        nested: String,
        /// The complete bare-expression rewrite from Darkmatter's lint, when
        /// one can be proven equivalent. Illustrative: it carries no YAML
        /// quoting and no `{{ }}` wrapper.
        suggestion: Option<String>,
    },

    /// A lifecycle expression makes a call Darkmatter's design-time check
    /// proves wrong (category 5): the verdict that rejects the same call in
    /// the body. Raised at prepare time, before any lifecycle event runs.
    #[error(
        "lifecycle `{property}` calls a function with an argument that can never bind ({source_path}): {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleCallRejected {
        /// The prompt file whose lifecycle frontmatter holds the call.
        source_path: PathBuf,
        /// Authored lifecycle path of the surface, e.g. `success[0].say.text`.
        property: String,
        /// The expression holding the call, as authored.
        expression: String,
        /// Darkmatter's shared category 5 record for the call: the code,
        /// message, types, and authored position DMLS reports for it.
        diagnostic: Box<darkmatter::markdown::compose::expression::Diagnostic>,
        /// Darkmatter's `ExpressionError::CallCheck` verdict.
        #[source]
        source: Box<darkmatter::markdown::compose::expression::ExpressionError>,
    },

    /// A removed harness validation or handler DSL key was found in the
    /// frontmatter.
    ///
    /// The `pre_checks`, `post_checks`, `handle`, `deviate`, and
    /// `handle_<subject>` DSL keys were retired when the lifecycle stack model
    /// replaced the harness validation and handler execution layers. This
    /// variant surfaces a typed, actionable diagnostic that names the offending
    /// key and points to the lifecycle surface that replaces it.
    #[error(
        "removed validation/handler key `{key}` in {source_path}: {replacement}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    RemovedValidationKey {
        /// The prompt file whose frontmatter contained the removed key.
        source_path: PathBuf,
        /// The removed key exactly as authored (e.g. `"pre_checks"`).
        key: String,
        /// Human-readable replacement guidance.
        replacement: String,
    },

    /// A frontmatter document uses removed lifecycle, loop, or container grammar.
    ///
    /// One variant covers every retired spelling: the `stack:` key, the
    /// `action:` item aggregator (including the `{action: verb, …}`
    /// discriminator map), `say_first`, the communication `message`/`sound`/
    /// `route` parameters, task `setup`/`teardown`, group `execution`, sequence
    /// `fail_fast`, misplaced container events, and reads of the five `_loop_*` names. It is not
    /// `Lifecycle*`-prefixed because a `_loop_*` read in a document body is not
    /// lifecycle grammar. There is no acceptance period: the old spelling never
    /// runs.
    #[error(
        "`{path}` uses the removed `{removed}` grammar ({source_path}); {replacement}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    RemovedGrammar {
        /// The document that holds the removed spelling.
        source_path: PathBuf,
        /// The authored path of the removed spelling, e.g. `start.stack`,
        /// `failure[0].say.message`, or `loop.while`.
        path: String,
        /// The removed spelling, e.g. `stack`, `say_first`, `_loop_count`.
        removed: String,
        /// What to write instead.
        replacement: String,
        /// A retired read's authored position or property, when available.
        site: Option<Box<SequenceSite>>,
        /// Which removed spelling this is; an event sends it in place of
        /// `replacement`.
        spelling: Box<RemovedSpelling>,
    },

    /// A lifecycle stack, item, or body has an invalid shape (wrong type, an
    /// empty explicit branch, an orphan `then`/`else`, a sixth nesting level,
    /// a misplaced `no_error`, and so on).
    ///
    /// Raised at parse time. The `property` is the authored path of the
    /// offending node so the diagnostic can point at the right line.
    #[error(
        "invalid lifecycle stack item in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleStackInvalidShape {
        /// The prompt file whose lifecycle frontmatter held the malformed stack.
        source_path: PathBuf,
        /// The authored path of the offending node (e.g. `start[0].then`).
        property: String,
        /// Human-readable description of the shape problem.
        message: String,
        /// The grammar rule the shape breaks; an event sends it in place of
        /// `message`.
        fault: ShapeFault,
    },

    /// A lifecycle `when:` condition failed to parse.
    ///
    /// The typed sibling of [`LifecycleStackInvalidShape`] for the one shape
    /// site that holds a concrete [`ParseError`]; every other site rejects a
    /// value on its own JSON shape and has no typed error to retain. It shares
    /// that variant's `Display`, code, `detail`, and status block — `message`
    /// keeps the prose so all four render from one string — and adds only the
    /// recoverable source.
    ///
    /// Staged here for the lifecycle-execution burn-down batch, which owns
    /// `lifecycle/parse.rs`; see `features/2026-07-13-error-propogation/burndown-triage.md`.
    ///
    /// [`LifecycleStackInvalidShape`]: CompositionError::LifecycleStackInvalidShape
    #[error(
        "invalid lifecycle stack item in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleWhenExpressionInvalid {
        /// The prompt file whose lifecycle frontmatter held the condition.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// Human-readable description of the parse failure.
        message: String,
        /// The typed expression parse failure.
        #[source]
        source: ParseError,
    },

    /// A short-form lifecycle action `verb(args)` failed to parse.
    ///
    /// Covers: missing verb, unbalanced parens, trailing characters, argument
    /// splitter errors, and argument expression parse errors. The bare
    /// "unquoted multi-word literal" case (e.g. `say(using codex)`) is also
    /// reported through this variant with a `message` that names the cause.
    #[error(
        "invalid lifecycle action `{raw}` in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionInvalidShortForm {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The raw short-form string exactly as authored.
        raw: String,
        /// Human-readable parse failure description.
        message: String,
    },

    /// A long-form lifecycle action supplied an unknown field, wrong value
    /// type, or missing required parameter.
    #[error(
        "invalid lifecycle action `{action}` in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionInvalidLongForm {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb (e.g. `"set_frontmatter"`, `"shell"`).
        action: String,
        /// Human-readable description of the long-form problem.
        message: String,
        /// Typed cause when the failure came from converting an action value
        /// into an expression (`action_value_to_expr`). `None` for the
        /// shape failures — missing parameter, unknown key, wrong value type —
        /// that never had a lower cause. The enum is carried unboxed so
        /// `Error::source()` publishes [`ActionExprError`] directly rather than
        /// an undowncastable `Box` (decisions.md §D-7); the heavy [`ParseError`]
        /// is boxed *inside* the enum instead, keeping `CompositionError` under
        /// `clippy::result_large_err`.
        #[source]
        source: Option<ActionExprError>,
        /// The grammar rule the action breaks when `source` is `None`; an
        /// event sends it in place of `message`.
        fault: ShapeFault,
    },

    /// A lifecycle action verb is not recognized at parse time.
    ///
    /// Raised for single-key positional objects whose only key is not a known
    /// lifecycle verb.
    #[error(
        "unknown lifecycle action `{verb}` in `{property}` ({source_path}){rewrite}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleUnknownVerb {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The unrecognized verb.
        verb: String,
        /// Did-you-mean rewrite, empty when no suggestion is available.
        rewrite: String,
    },

    /// A positional lifecycle action received a direct YAML map value.
    ///
    /// Object-valued side-effect arguments must be passed through a whole-value
    /// `{{ … }}` interpolation span; direct nested YAML objects are rejected.
    #[error(
        "lifecycle action `{verb}` in `{property}` received an object value where a scalar or array is expected; \
         pass object data through a whole-value `{{{{ ... }}}}` interpolation ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleObjectDataThroughInterpolationPositional {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb.
        verb: String,
    },

    /// The removed positional lifecycle `set: [key, value]` form was used.
    #[error(
        "lifecycle `{property}.{path}` uses the removed positional `set` form ({source_path}); \
         use `set: {{property: value}}`",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleSetPositionalRemoved {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the node that holds the `set` verb (e.g.
        /// `start[0]`, `start` for a root dictionary, or a task's
        /// `tasks[0].side_effect`).
        property: String,
        /// The `set`-rooted path below `property`.
        path: String,
    },

    /// Lifecycle `set:` received a non-mapping payload.
    #[error(
        "lifecycle `{property}.{path}` must be a mapping, got {actual} ({source_path}); \
         use `set: {{property: value}}`",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleSetNotMapping {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the node that holds the `set` verb (e.g.
        /// `start[0]`, `start` for a root dictionary, or a task's
        /// `tasks[0].side_effect`).
        property: String,
        /// The `set`-rooted path below `property`.
        path: String,
        /// The authored payload type or named unsupported whole-value form.
        actual: String,
    },

    /// A lifecycle `set:` destination key is empty or dynamic.
    #[error(
        "lifecycle `{property}.{path}` has invalid destination key `{key}`: {message} \
         ({source_path}); use literal non-empty keys in `set: {{property: value}}`",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleSetInvalidKey {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the node that holds the `set` verb.
        property: String,
        /// The deepest representable `set` path.
        path: String,
        /// The invalid key, verbatim.
        key: String,
        /// Why the key is invalid.
        message: String,
    },

    /// A key/value lifecycle action parameter received a direct YAML map value.
    ///
    /// Object-valued side-effect arguments must be passed through a whole-value
    /// `{{ … }}` interpolation span; direct nested YAML objects are rejected.
    #[error(
        "lifecycle action `{verb}` parameter `{param}` in `{property}` received an object value where a scalar is expected; \
         pass object data through a whole-value `{{{{ ... }}}}` interpolation ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleObjectDataThroughInterpolationParameter {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb.
        verb: String,
        /// The parameter name.
        param: String,
    },

    /// A `with:` — a prompt task's, or a `proxy`, `retry`, or `prep`
    /// directive's — was authored with something other than a YAML mapping
    /// (including `null`).
    #[error(
        "`{at}` must be a mapping, got {actual} ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        at = with_property_path(property, path)
    )]
    LifecycleWithNotMapping {
        /// The file that authored the `with`.
        source_path: PathBuf,
        /// The authored path of the `with`'s owner: the action (e.g.
        /// `failure[0].retry`) or the task (`sequence[1]`; empty for the task
        /// an external `kind: task` file is).
        property: String,
        /// The `with`-rooted path below the action (`with`). Joined to
        /// `property` for the rendered property path.
        path: String,
        /// The JSON type name of the authored value.
        actual: String,
    },

    /// A `with` overlay was supplied as a single whole-mapping interpolation
    /// (`with: "{{ payload }}"`) rather than explicit keys.
    ///
    /// Named out-of-scope for v1: authors write the mapping explicitly and may
    /// inject typed object or array values at individual keys.
    #[error(
        "`{at}` cannot be supplied as a whole-mapping interpolation `{raw}` ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        at = with_property_path(property, path)
    )]
    LifecycleWithWholeMapping {
        /// The file that authored the `with`.
        source_path: PathBuf,
        /// The authored path of the `with`'s owner (action or task).
        property: String,
        /// The `with`-rooted path below the action.
        path: String,
        /// The authored string, verbatim.
        raw: String,
    },

    /// A `with` overlay key carries an interpolation span. Keys name target
    /// frontmatter properties and are never interpolated.
    #[error(
        "`{at}` has a dynamic key `{key}`; `with:` keys must be static strings ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        at = with_property_path(property, path)
    )]
    LifecycleWithDynamicKey {
        /// The file that authored the `with`.
        source_path: PathBuf,
        /// The authored path of the `with`'s owner (action or task).
        property: String,
        /// The `with`-rooted path below the action. It gains a trailing
        /// `.{key}` segment only when the key is a safe path segment — a
        /// dotted path built from an unrepresentable key would point at a
        /// property that does not exist.
        path: String,
        /// The offending key, verbatim.
        key: String,
    },

    /// A `with` value could not be resolved: a directive's when it fired, a
    /// prompt task's at the task's turn.
    ///
    /// The message carries the underlying expression-layer reason. Neither it
    /// nor any other field echoes a resolved overlay value: an overlay may
    /// carry secrets, so a diagnostic names properties, not contents.
    #[error(
        "`{at}` could not be resolved for {purpose}: {message} ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        at = with_property_path(property, path),
        purpose = with_purpose(property, target)
    )]
    LifecycleWithEvaluationFailed {
        /// The file that authored the `with`.
        source_path: PathBuf,
        /// The authored path of the `with`'s owner: the action that fired
        /// (e.g. `failure[0].proxy`), whose last segment is the directive
        /// ([`overlay_directive`]; the verb is not stored separately so the
        /// error enum stays within its size budget), or the prompt task
        /// (`sequence[1]`; empty for an external `kind: task` file).
        property: String,
        /// The failing path below the action, carried down to the exact nested
        /// value (e.g. `with.metadata.area`).
        path: String,
        /// The document the overlay was built for: the evaluated proxy target,
        /// the current document for `retry`, or the task's prompt reference.
        target: String,
        /// The expression-layer reason.
        message: String,
        /// The typed evaluation failure, when the expression layer raised one.
        #[source]
        cause: Option<super::lifecycle_context::LifecycleCause>,
    },

    /// A `with` overlay was authored on an action that does not take one.
    ///
    /// Only `proxy`, `retry`, and `prep` accept `with`.
    #[error(
        "lifecycle action `{verb}` in `{property}` does not accept a `with` overlay; \
         `with` is only valid on `proxy`, `retry`, and `prep` ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleWithUnsupported {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the action (e.g. `failure[0].resume`).
        property: String,
        /// The action verb that received the overlay.
        verb: String,
    },

    /// A positional lifecycle action received the wrong number of arguments.
    #[error(
        "lifecycle action `{verb}` in `{property}` has the wrong arity ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleWrongArity {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb.
        verb: String,
        /// Human-readable arity description.
        message: String,
        /// The arity rule with its counts; an event sends it in place of
        /// `message`.
        fault: ShapeFault,
    },

    /// An action written as a call scalar does not parse, is not one call,
    /// or does not bind its verb: Darkmatter's typed failure, unchanged.
    #[error(transparent)]
    LifecycleCall(Box<darkmatter::lifecycle::error::LifecycleCallFailure>),

    /// A variadic expression-function action was authored in long form.
    ///
    /// Variadic functions (`and`, `or`) accept a variable number of positional
    /// arguments and have no deterministic named-parameter mapping, so they
    /// reject the `verb: { param: value }` shape. Authors must use the
    /// positional array form (`and: [a, b, c]`).
    #[error(
        "lifecycle expression function `{verb}` in `{property}` does not support long form; \
         use the positional array form (`{verb}: [...]`) ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleExpressionFunctionKeyValueUnsupported {
        /// The prompt file whose frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The variadic expression-function verb.
        verb: String,
    },

    /// An action was used in a forbidden event: a shell in `initialize`, or
    /// a lifecycle control outside its placement matrix.
    ///
    /// Raised at parse time after the action identity is known, so the
    /// diagnostic can name both the action and the event.
    #[error(
        "lifecycle action `{action}` is not valid in the `{event}` event ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionPlacement {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The rejected action verb (e.g. `"skip"`, `"retry"`).
        action: String,
        /// The event name the action was placed in (e.g. `"start"`).
        event: String,
    },

    /// A Claudine document authors Darkmatter's spelling of an event Claudine
    /// renamed: `composed:` (Claudine's `start:`) or `failed:` (`blocked:`).
    ///
    /// Raised at parse time, before any lifecycle effect.
    #[error(
        "lifecycle event `{authored}` is named `{replacement}` by this host; write `{replacement}:` instead ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleRenamedEvent {
        /// The prompt file whose frontmatter holds the key.
        source_path: PathBuf,
        /// The authored Darkmatter spelling (e.g. `"composed"`).
        authored: String,
        /// Claudine's spelling of the same event (e.g. `"start"`).
        replacement: String,
    },

    /// One lifecycle dictionary holds more than one flow-control directive.
    ///
    /// A dictionary bundle expands with its directive last, so it may hold at
    /// most one.
    #[error(
        "lifecycle dictionary `{property}` has more than one flow-control directive; \
         at most one is allowed per dictionary ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleMultipleLifecycleActions {
        /// The prompt file whose lifecycle frontmatter held the dictionary.
        source_path: PathBuf,
        /// The authored path of the dictionary (e.g. `start[0]`).
        property: String,
    },

    /// An unconditional flow-control directive is followed by another item in
    /// the same list.
    ///
    /// A directive ends the whole event, so anything after it in its list
    /// could never run. The rule is list-local: a guarded (`when`) item never
    /// counts as unconditional.
    #[error(
        "flow-control directive `{property}` must be the last item in its list ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionOrder {
        /// The prompt file whose lifecycle frontmatter held the list.
        source_path: PathBuf,
        /// The authored path of the directive (e.g. `success[0].stop`).
        property: String,
    },

    /// A lifecycle action received the wrong number or type of arguments.
    ///
    /// Distinct from [`Self::LifecycleActionInvalidShortForm`] (which covers
    /// syntax-level failures): this variant covers semantic-argument errors
    /// such as `retry(-1)` (negative max attempts) or `proxy()` (missing the
    /// required target).
    #[error(
        "lifecycle action `{action}` in `{property}` has invalid arguments ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleInvalidArgs {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb (e.g. `"retry"`, `"proxy"`).
        action: String,
        /// Human-readable description of the argument problem.
        message: String,
        /// The argument rule the action breaks; an event sends it in place
        /// of `message`.
        fault: ShapeFault,
    },

    /// A `retry` or `resume` delay literal is not a positive duration.
    #[error(
        "`{property}` in the `{event}` event is not a usable delay ({source_path}): {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleInvalidDuration {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: PathBuf,
        /// The authored path of the delay operand (e.g. `failure[0].resume.delay`).
        property: String,
        /// The lifecycle event holding the action, as authored.
        event: String,
        /// Why the value is not a positive duration.
        source: darkmatter::lifecycle::duration::PositiveDurationError,
    },

    /// A reference to the lifecycle-stack-only `err` global appeared in a
    /// no-error event (`initialize`, `start`, `success`, `loop`).
    ///
    /// The `err` global is only meaningful when the iteration may have errored
    /// (`blocked`, `failure`, and the optional-error `finalize`). Elsewhere the
    /// lifecycle binding catalog declares it unavailable, and Darkmatter's
    /// passive validation rejects a read in any branch at preparation. The
    /// `fm.err` escape hatch is exempt — it reads the document.
    #[error(
        "lifecycle property `{property}` references `err` in the `{event}` event, \
         which never carries an error ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleErrNotAvailable {
        /// The prompt file whose lifecycle frontmatter held the reference.
        source_path: PathBuf,
        /// Authored lifecycle path, e.g. `"start[1].shell"`.
        property: String,
        /// The event name the reference appeared in (e.g. `"start"`).
        event: String,
        /// Darkmatter's typed unavailable-binding error, when Darkmatter
        /// produced the finding.
        #[source]
        source: Option<Box<darkmatter::markdown::compose::expression::ExpressionError>>,
    },

    /// A lifecycle shell command failed pre-flight resolution via DM2 (C3).
    ///
    /// Shell commands live inside the deferred lifecycle subtree, so they are
    /// unresolved after main compose. Pre-flight resolves each one via DM2 in
    /// the lifecycle shell approval scope (`fm.*`, `ctx.*`, `env.*`, document
    /// properties, read-side functions) and stamps the resolved bytes back so
    /// the approved command equals the executed command. This variant covers
    /// every failure DM2 surfaces: malformed expressions, unknown functions,
    /// and late-binding references (`err`/`timing`/`group`/`current`), which
    /// are rejected because shell commands are approved at pre-flight time,
    /// before any event fires.
    #[error(
        "lifecycle shell command at `{property}` failed pre-flight resolution: {message} \
         (raw: `{raw}`) ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleShellResolution {
        /// The prompt file whose lifecycle frontmatter held the command.
        source_path: PathBuf,
        /// Authored lifecycle path, e.g. `"start[0].shell.command"`.
        property: String,
        /// The raw command string exactly as authored (pre-resolution).
        raw: String,
        /// Human-readable resolution failure (parse error, unknown function,
        /// late-binding reference, etc.).
        message: String,
        /// The typed DM2 failure. A late-binding refusal found by passive
        /// validation is carried as the `Interpolation` error composition would
        /// raise, so every producer supplies one. Boxed because `MarkdownError`
        /// is heavy and this variant already carries four fields; it is not a
        /// registered Claudine diagnostic, so it never changes the rendering.
        #[source]
        source: Option<Box<MarkdownError>>,
    },

    /// A lifecycle `shell` command or `set` value approved by its typed shape
    /// was refused when its action executed, before anything started: a
    /// placeholder's value was missing or rejected by its declared type, the
    /// filled command matched a blacklist, or a program needs an interpreter.
    ///
    /// An input and authorization error, not a command failure, so `no_error`
    /// never suppresses it. The message names the placeholder, its type, and
    /// the authored command, never a value.
    #[error(
        "lifecycle shell command `{command}` at `{property}` was refused before it ran: {message} \
         ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleShellTemplateRefused {
        /// The prompt file whose lifecycle held the command.
        source_path: PathBuf,
        /// Authored lifecycle path, e.g. `"start[0].shell"`.
        property: String,
        /// The command as authored, placeholders included.
        command: String,
        /// Why it was refused, without any value.
        message: String,
        /// Darkmatter's typed `MissingValue`, `TemplateValueRejected`,
        /// `Blacklisted`, or `TemplateTarget`.
        #[source]
        source: Box<MarkdownError>,
    },

    /// Cancellation cleanup cannot start a new attempt or transfer ownership.
    #[error("lifecycle `{action}` cannot recover a cancelled primitive ({source_path})", source_path = biscuit_file::to_forward_slash_string(source_path))]
    LifecycleCancellationRecovery {
        /// Document whose cleanup requested recovery.
        source_path: PathBuf,
        /// Refused recovery directive.
        action: String,
    },

    /// A `failure` stack requested `resume(...)` but the agentic loop did
    /// not surface a provider session id, so there is nothing to resume.
    ///
    /// Raised at runtime (not parse time): whether a session id exists is
    /// only known after the provider runs. Surfacing it as a typed error
    /// keeps the control from silently no-opping.
    #[error(
        "lifecycle `resume` requires a live provider session to resume, but none \
         was captured (the provider had not launched) ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleResumeWithoutSession {
        /// The prompt file whose stack requested resume.
        source_path: PathBuf,
    },

    /// A `resume` retained a live provider session, but a canonical refresh of
    /// the document changed a launch property the provider fixed when the
    /// session was opened (spec R8). Feeding the refreshed launch plan into the
    /// old session would run it under a stale contract, so the resume refuses.
    ///
    /// Raised at runtime, after the refresh and before any provider attempt:
    /// the session-compatibility key of the launch that opened the session no
    /// longer matches the key of the freshly prepared plan.
    #[error(
        "lifecycle `resume` cannot reuse the live session: a canonical refresh \
         changed incompatible launch propert{plural} ({properties}); retry instead \
         to start a fresh session ({source_path})",
        plural = if changed.len() == 1 { "y" } else { "ies" },
        properties = changed
            .iter()
            .map(|change| change.property.as_token())
            .collect::<Vec<_>>()
            .join(", "),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleResumeIncompatible {
        /// The prompt file whose stack requested resume.
        source_path: PathBuf,
        /// The launch facets that changed across the refresh, in comparison
        /// order; nonempty.
        changed: Vec<crate::composition::SessionCompatibilityChange>,
    },

    /// A provider cannot carry a launch setting the opening session used
    /// across a resume, so continuing it would run under different settings.
    ///
    /// Raised at runtime after the compatibility check passes and before any
    /// provider attempt. `settings` holds stable setting names only, never
    /// their values or artifact paths.
    #[error(
        "lifecycle `resume` cannot keep launch setting{plural} ({settings}) for provider \
         `{provider}`; retry instead to open a fresh session ({source_path})",
        plural = if settings.len() == 1 { "" } else { "s" },
        settings = settings.join(", "),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleResumeSettingUnsupported {
        /// The prompt file whose stack requested resume.
        source_path: PathBuf,
        /// The provider whose session would continue.
        provider: String,
        /// The settings the provider cannot keep, sorted and unique; nonempty.
        settings: Vec<String>,
    },

    /// A flow-control action is valid in the event (placement is universal),
    /// but its runtime effect — run-loop re-entry (`retry`), hand-off
    /// (`proxy`), or deferred re-execution (`defer`) — is not wired for events
    /// outside the provider run loop: `initialize`, a compose pre-flight
    /// `blocked`, and the `loop` gate. The control is surfaced as a clear error
    /// rather than a silent no-op. (`resume` reports `ResumeWithoutSession`
    /// separately when no session exists.)
    #[error(
        "lifecycle `{action}` at `{event}` is accepted, but its runtime effect is \
         not wired for this event; move the recovery to a post-launch event \
         (`failure`/`finalize`/`success`) ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleSetupPhaseRecoveryUnsupported {
        /// The prompt file whose stack requested the action.
        source_path: PathBuf,
        /// The originating event (`initialize` / `blocked` / `loop`).
        event: String,
        /// The deferred action verb (`retry` / `proxy`).
        action: String,
    },

    /// A lifecycle stack requested `defer(...)` (deferred re-execution). The
    /// action parses and is valid in every event, but its runtime home — the
    /// rendezvous deferred-execution scheduler — is not ready to receive
    /// prompts yet, so the control is surfaced as a clear "not implemented"
    /// error rather than silently dropped or half-enqueued.
    #[error(
        "lifecycle `defer` is not implemented yet: deferred re-execution (running \
         this prompt again later, via the rendezvous scheduler) is not ready to \
         receive prompts — use `retry`/`resume` for in-run recovery for now \
         ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleDeferNotImplemented {
        /// The prompt file whose stack requested `defer`.
        source_path: PathBuf,
    },

    /// A `break` fired in a page that no loop encloses. Whether a loop
    /// encloses a `break` is a run-time fact, so the directive fails its
    /// event when it fires; `no_error` does not suppress it.
    #[error(
        "lifecycle `break` at `{property}` fired outside any loop ({source_path}); `break` ends \
         the nearest enclosing loop of a document, group, or sequence",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleBreakWithoutLoop {
        /// The file whose stack fired the `break`.
        source_path: PathBuf,
        /// The authored path of the directive, e.g. `start[1].break`.
        property: String,
    },

    /// A `prep` target did not return successfully: it failed, ended with a
    /// non-zero status (a non-zero root `break` code included), or could not
    /// be resolved, prepared, or approved. The caller's event fails with the
    /// target's failure as its cause.
    #[error(
        "`prep` of `{target}` failed: {message} (`{property}` in {source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecyclePrepFailed {
        /// The file whose stack made the call.
        source_path: PathBuf,
        /// The authored path of the directive, e.g. `initialize[0].prep`.
        property: String,
        /// The target reference as the directive evaluated it.
        target: String,
        /// What the target reported.
        message: String,
        /// The non-zero status the target ended with, when it raised no error.
        exit_code: Option<i32>,
        /// The target failure's own diagnostic identity, when its error chain
        /// carried one. Boxed to keep `CompositionError` small.
        snapshot: Option<Box<DiagnosticSnapshot>>,
        /// The original selected occurrence, shared with the target's report.
        event: darkmatter::user_events::catalog::EventAttachment,
    },

    /// A lifecycle `edit` action could not open its file, or its editor
    /// failed. The reason comes before the target: lifecycle messages are
    /// clamped to one short line, and most reasons already name the target.
    #[error(
        "`{property}` could not edit the file: {} ({source_path})",
        edit_failure_detail(error, target),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleEditFailed {
        /// The file whose stack ran the action.
        source_path: PathBuf,
        /// The authored path of the action, e.g. `initialize[0].edit`.
        property: String,
        /// The resolved file the action was to open.
        target: PathBuf,
        /// The typed cause.
        #[source]
        error: Box<darkmatter::editor::EditError>,
    },

    /// A `prep` call would re-enter a document with an active call or handoff
    /// (a self-call, or A calling B calling A), or exceed the hop limit.
    #[error(
        "`prep` of `{target}` would re-enter an active call or exceed the hop limit ({limit}); \
         active chain: {chain} (`{property}` in {source_path})",
        chain = chain.join(" -> "),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecyclePrepCycle {
        /// The file whose stack made the call.
        source_path: PathBuf,
        /// The authored path of the directive.
        property: String,
        /// The target that would close the cycle or overflow the limit.
        target: String,
        /// The active chain of calls (resolved paths, outermost first).
        chain: Vec<String>,
        /// The maximum number of hops permitted.
        limit: usize,
    },

    /// A `prep` was reached by a caller that runs no targets: an in-process
    /// library caller with no installed target runner.
    #[error(
        "lifecycle `prep` at `{property}` cannot run here: this caller runs no `prep` targets ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecyclePrepUnavailable {
        /// The file whose stack made the call.
        source_path: PathBuf,
        /// The authored path of the directive.
        property: String,
    },

    /// A lifecycle stack requested `defer`, but the runtime could not record
    /// the prompt in the deferred-execution queue.
    ///
    /// **Planned:** nothing raises this yet; `defer` reports
    /// [`Self::LifecycleDeferNotImplemented`] until the rendezvous scheduler
    /// can receive prompts.
    #[error(
        "lifecycle `defer` (delay `{delay}`{reason}) could not enqueue the \
         prompt via rendezvous: {message} ({source_path})",
        reason = match reason {
            Some(r) => format!(", reason `{r}`"),
            None => String::new(),
        },
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleRequeueEnqueueFailed {
        /// The prompt file whose stack requested `defer`.
        source_path: PathBuf,
        /// The requested delay duration string.
        delay: String,
        /// The optional authored reason.
        reason: Option<String>,
        /// Human-readable enqueue failure.
        message: String,
    },

    /// A lifecycle `proxy(...)` hand-off would re-enter a document already on
    /// the active proxy chain (a self-proxy or an A→B→A cycle), or exceeded the
    /// maximum proxy hop count.
    ///
    /// Surfaced as a typed error rather than looping forever: a `failure`
    /// stack that proxies back to a document whose own `failure` stack proxies
    /// again has no terminal state, so the runtime stops the chain loudly.
    #[error(
        "lifecycle `proxy` hand-off to `{target}` forms a cycle or exceeds the \
         proxy hop limit ({limit}); active chain: {chain} ({source_path})",
        chain = chain.join(" -> "),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleProxyCycle {
        /// The prompt file whose stack requested the cyclic proxy.
        source_path: PathBuf,
        /// The proxy target that would close the cycle or overflow the limit.
        target: String,
        /// The active proxy chain (resolved paths, in hand-off order).
        chain: Vec<String>,
        /// The maximum number of proxy hops permitted.
        limit: usize,
    },

    /// A lifecycle stack returned a transition that is real and well-formed,
    /// but that no coordinator at this point in the run can consume.
    ///
    /// `retry`, `resume`, and `defer` all need a provider attempt to act on —
    /// there is nothing to retry before one has run. Reaching this means the
    /// authored control is valid everywhere (`is_valid_for` makes every control
    /// except `skip` universally placeable) but meaningless *here*, so the
    /// diagnostic names the stage rather than claiming the action is invalid.
    #[error(
        "lifecycle `{verb}` cannot be honored at `{stage}`: {reason} ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleTransitionUnownedAtStage {
        /// The document whose stack returned the transition.
        source_path: PathBuf,
        /// The action's authored path, e.g. `failure[0].proxy`.
        property: String,
        /// The control verb, as authored (`retry`, `resume`, `defer`).
        verb: &'static str,
        /// The run stage that has no coordinator for it.
        stage: &'static str,
        /// Why this stage cannot own it.
        reason: String,
    },

    /// A lifecycle `proxy` hand-off is well-formed, but the command that
    /// launched this run owns no active-document coordinator able to consume
    /// it.
    ///
    /// The direct provider wrappers (`claudine claude`, `claudine goose`, …)
    /// run a provider memory file as their harness document and take the prompt
    /// from argv or stdin. They carry no run ledger and no composition
    /// coordinator, so there is nothing to re-enter the canonical
    /// selection/MCP/argv pipeline with. Adopting the target in place instead
    /// would run it against the *invocation's* launch bundle — the reduced path
    /// R3 forbids and R6/AC10 require rebuilt — so the hand-off is refused
    /// rather than silently mis-run. The composition commands (`compose`,
    /// `inline-compose`, `sequence`) do own a coordinator and consume the same
    /// hand-off normally.
    #[error(
        "lifecycle `proxy` hand-off to `{target}` has no owning coordinator: \
         `{command}` prepares no active document to hand off to ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleProxyWithoutOwningCoordinator {
        /// The document whose stack authored the proxy.
        source_path: PathBuf,
        /// The action's authored path, e.g. `failure[0].proxy`.
        property: String,
        /// The proxy target, as the source authored it.
        target: String,
        /// The invoked command that owns no coordinator (e.g. `claudine claude`).
        command: String,
    },

    /// A proxy target could not be brought up far enough to run: the
    /// coordinator committed the hand-off, but the target's staged boot could
    /// not produce the surface the next stage requires.
    ///
    /// Carries the source and the action location so a bootstrap failure is
    /// attributable to the `proxy` that requested it — the target itself is
    /// often blameless, and without provenance the user sees a document they
    /// never named failing for a reason they cannot trace. This is the typed
    /// replacement for what was a bare `eyre!` string on the adoption path.
    #[error(
        "proxy target `{target_path}` could not be prepared: {reason} \
         (requested by {property} in {source_path})",
        target_path = biscuit_file::to_forward_slash_string(target_path),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleProxyTargetBootstrapFailed {
        /// The resolved target that failed to bootstrap.
        target_path: PathBuf,
        /// The document whose lifecycle requested the hand-off.
        source_path: PathBuf,
        /// The authored path, e.g. `failure[0].proxy`, of the
        /// `proxy` action.
        property: String,
        /// What the staged boot could not produce.
        reason: String,
        /// Which read of the target produced no lifecycle surface; an event
        /// sends it in place of `reason`.
        stage: ProxyBootstrapStage,
    },

    /// A lifecycle `initialize` stack raised an explicit `error(...)` (or an
    /// unintentional action error routed to `failure`), so the run aborts
    /// before any iteration runs.
    ///
    /// Mirrors the non-loop path's `eyre!("...")` failure at initialize: the
    /// `failure` and `finalize` events fire through the lifecycle guard before
    /// this error is returned, so callers should not double-emit them.
    #[error(
        "lifecycle `initialize` raised an error: {reason} ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleInitializeFailed {
        /// The prompt file whose `initialize` stack raised the error.
        source_path: PathBuf,
        /// Evaluated reason (explicit `error(...)` argument or captured
        /// action-error message).
        reason: String,
    },

    /// A `loop:` gate stack raised an explicit `error(...)`, converting the
    /// loop's final outcome to failure and exiting the loop.
    ///
    /// Only the **explicit** `Error` lifecycle action lands here. The `loop`
    /// gate is a terminal-phase event, so an *unintentional* action error there
    /// leaves the composition outcome unchanged (per the action error-
    /// propagation table) and never produces this variant.
    #[error(
        "lifecycle `loop` gate raised an error after pass {iteration}: {} ({source_path})",
        reason.as_deref().unwrap_or("lifecycle loop gate error"),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleLoopGateFailed {
        /// The file whose `loop:` gate stack raised the error.
        source_path: PathBuf,
        /// The 1-based pass the gate followed.
        iteration: usize,
        /// The explicit `error(...)` argument as evaluated; `None` for a
        /// reasonless `error`.
        reason: Option<String>,
    },

    /// A late-binding lifecycle expression *raised* at event time — a `when:`
    /// guard, a communication text, or an action-value
    /// interpolation that threw (an unknown function, a read of an unavailable
    /// lifecycle global, a malformed `{{ … }}` span, or a read-side function
    /// error).
    ///
    /// Unlike a side-effect **dispatch** failure (which honors `no_error: true`
    /// and the per-phase routing policy), an evaluation error halts on **every**
    /// event phase and is surfaced to the user. A terminal-phase event
    /// (`success`/`failure`/`finalize`/`loop`) produces this and exits non-zero
    /// without retroactively firing `failure`; a setup-phase event
    /// (`initialize`/`start`/`blocked`) routes it through `failure`/`finalize`
    /// like any other setup failure.
    #[error(
        "lifecycle `{event}` evaluation error in `{location}`: {message} ({source_path})",
        location = property.as_deref().unwrap_or(surface),
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleEvaluationError {
        /// The prompt file whose lifecycle event raised the error.
        source_path: PathBuf,
        /// The lifecycle event name (e.g. `success`, `finalize`, `loop`).
        event: String,
        /// The offending surface — `when`, `interpolation`, or an action verb
        /// (taken from the raised [`super::lifecycle_context::LifecycleErrorInfo::variant`]).
        surface: String,
        /// The raised expression's message.
        message: String,
        /// Source-rooted authored path that raised (`success[0].say`,
        /// `failure[0].when`, `start[1].set.metadata.files[2]`), when the
        /// executor located it.
        property: Option<String>,
        /// Why evaluation failed; selects the remediation hint. A fieldless
        /// enum, so it costs `CompositionError` one byte at most.
        reason: LifecycleEvaluationReason,
        /// The typed evaluation failure (the Darkmatter error is its source),
        /// when the expression layer raised one.
        #[source]
        cause: Option<super::lifecycle_context::LifecycleCause>,
    },

    /// An executor's action failure crossing an error-return boundary.
    #[error("{message}")]
    LifecycleActionFailed {
        /// Original action reason retained for the error chain.
        message: String,
        /// The classified occurrence and snapshot already exposed to handlers.
        info: Box<super::lifecycle_context::LifecycleErrorInfo>,
        /// Original typed cause, when the executor retained one.
        #[source]
        cause: Option<super::lifecycle_context::LifecycleCause>,
    },

    // -- Sequence errors -------------------------------------------------------
    /// A sequence definition is not well formed.
    #[error("invalid sequence definition: {message}")]
    SequenceInvalid {
        /// What is wrong, naming the authored key.
        message: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// A `sequence:` source has a type the reading route does not accept.
    #[error("invalid `sequence:` source: expected {expected}, got {actual_type}",
        expected = if *list_only { "a list" } else { "a list, a file reference, an expression, or a shell expansion" })]
    SequenceSourceShape {
        /// The authored value's type.
        actual_type: &'static str,
        /// A whole referenced document must provide a list.
        list_only: bool,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// The sequence list is empty.
    #[error("sequence list is empty; at least one step is required")]
    SequenceEmpty {
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A reference a sequence construct authors (`prompt:`, `task:`, `group:`,
    /// `sequence:`) did not resolve to a file.
    #[error("{} `{reference}` could not be resolved: {source}", field.noun())]
    SequenceReferenceResolution {
        /// The executable field that authored the reference; its noun names
        /// the construct.
        field: super::sequence::model::ExecutableField,
        /// The reference as authored.
        reference: String,
        /// The resolver's probe record, when the reference parsed. Boxed: it
        /// holds every candidate the resolver tried.
        resolution: Option<Box<ResolutionDetail>>,
        /// The referencing construct.
        site: Box<SequenceSite>,
        /// Why it did not resolve: [`SequenceLoadCause::Reference`],
        /// [`SequenceLoadCause::NotFound`], or [`SequenceLoadCause::HomeDir`].
        #[source]
        source: SequenceLoadCause,
    },

    /// A file a sequence construct references resolved but could not be read.
    #[error("could not read {} `{}`: {source}", source_noun(*field), biscuit_file::to_forward_slash_string(path))]
    SequenceSourceRead {
        /// The executable field that referenced the file, once the caller
        /// that knows it says so.
        field: Option<super::sequence::model::ExecutableField>,
        /// The file that could not be read.
        path: PathBuf,
        /// The referencing construct, or the file itself.
        site: Box<SequenceSite>,
        /// The read failure.
        #[source]
        source: std::io::Error,
    },

    /// A file a sequence construct references was read but could not be
    /// parsed; [`SourceParseStage`] says which operation failed.
    #[error("{} `{}` {}: {source}", source_noun(*field), biscuit_file::to_forward_slash_string(path), stage.phrase())]
    SequenceSourceParse {
        /// The executable field that referenced the file, once the caller
        /// that knows it says so.
        field: Option<super::sequence::model::ExecutableField>,
        /// The file that could not be parsed.
        path: PathBuf,
        /// The operation that failed.
        stage: SourceParseStage,
        /// The referencing construct, or the file itself.
        site: Box<SequenceSite>,
        /// The typed parse failure.
        #[source]
        source: SequenceLoadCause,
    },

    /// A referenced sequence file has an unexpected root shape.
    #[error("`{}` has the wrong structure: {problem}", biscuit_file::to_forward_slash_string(path))]
    SequenceExternalWrongType {
        /// The referenced file.
        path: PathBuf,
        /// What shape it has and which it needs.
        problem: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `kind: list` document a sequence read did not render, or a
    /// `kind: sequence` file run directly with its rows under the retired
    /// `list:` key: Darkmatter's typed `dm.list.*` failure, which speaks for the failure with its own
    /// code and detail ([`ListError::find_in`] reaches it through this
    /// variant's source).
    ///
    /// [`ListError::find_in`]: darkmatter::markdown::lists::ListError::find_in
    #[error("{error}")]
    SequenceList {
        /// The list's failure.
        #[source]
        error: darkmatter::markdown::lists::ListError,
        /// The list file and the authored property the failure names.
        site: Box<SequenceSite>,
    },

    /// An object step is missing the required `name` property.
    #[error("step {} is missing its required `name` property", index + 1)]
    SequenceStepNameMissing {
        /// Zero-based step index; prose shows it one-based.
        index: usize,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// The `name` property of an object step is not a string.
    #[error("step {} has a `name` of type {found}; expected a string", index + 1)]
    SequenceStepNameWrongType {
        /// Zero-based step index; prose shows it one-based.
        index: usize,
        /// The JSON type found.
        found: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A template key collides with a reserved sequence overlay key.
    #[error("sequence template key `{key}` collides with reserved sequence key")]
    SequenceReservedTemplateKey {
        /// The reserved key.
        key: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A step declared more than one executable field.
    ///
    /// A step runs the document body (no executable) or exactly one of
    /// [`EXECUTABLE_KEYS`](super::sequence::reserved::EXECUTABLE_KEYS) —
    /// never several.
    #[error(
        "step {} declares more than one executable field ({}); a step declares at most one of {}",
        index + 1,
        fields.join(", "),
        super::sequence::reserved::EXECUTABLE_KEYS.join(", ")
    )]
    SequenceExclusiveExecutable {
        /// Zero-based step index; prose shows it one-based.
        index: usize,
        /// The executable field names found on the step.
        fields: Vec<String>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An authored step state key collides with a generated or root reserved key.
    #[error(
        "step {} uses reserved key `{key}` as state; it is generated by Claudine and cannot be authored",
        index + 1
    )]
    SequenceReservedStateKey {
        /// Zero-based step index; prose shows it one-based.
        index: usize,
        /// The offending reserved key.
        key: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task option its executable and authored form do not take: `with:`
    /// on a `task:` reference, `loop:` beside a `sequence:` reference, any
    /// option on a step that runs the document body.
    #[error("`{option}` is not accepted on {}: {hint}", task_form(*executable, *inline))]
    SequenceTaskOptionInvalid {
        /// The option as authored.
        option: String,
        /// The executable the task declared; `None` for a step that runs the
        /// document body.
        executable: Option<super::sequence::model::ExecutableField>,
        /// Whether the executable is an inline `sequence: [ … ]` list.
        inline: bool,
        /// Where the option belongs instead, or what to do without it.
        hint: String,
        /// Where it was authored: the option's own property.
        site: Box<SequenceSite>,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// An explicit `compose:` or `inline-compose:` task names a document of
    /// another class, or a file that is not Markdown.
    #[error(
        "`{}:` cannot run `{reference}`: it is {}",
        executable.key(),
        class.map_or("not a Markdown document", super::document_class::DocumentClass::noun)
    )]
    SequenceOperationMismatch {
        /// The executable the task declared.
        executable: super::sequence::model::ExecutableField,
        /// The target reference as written.
        reference: String,
        /// The resolved target file.
        target: PathBuf,
        /// The target's class; `None` for a format no task can run.
        class: Option<super::document_class::DocumentClass>,
        /// Where the executable was authored.
        site: Box<SequenceSite>,
    },

    /// A sequence's, task's, or prompt document's `default-values:` is not
    /// a mapping, or names a reserved sequence key.
    #[error("invalid `default-values`: {problem}")]
    SequenceDefaultValuesInvalid {
        /// What is wrong.
        problem: String,
        /// The reserved key it names, when that is the problem.
        key: Option<String>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `compose:`, `inline-compose:`, or `prompt:` target that is not a
    /// plain file reference: a `-> offset` or `::operator` suffix, or a whole
    /// `$( … )` expansion.
    #[error("invalid `{}:` target `{authored}`: {problem}", executable.key())]
    SequenceTaskTargetInvalid {
        /// The executable the task declared.
        executable: super::sequence::model::ExecutableField,
        /// The target text as authored or resolved.
        authored: String,
        /// What is wrong.
        problem: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `kind: task` file or group leg names a key that is no field of its
    /// executable's task.
    #[error("`{key}` is not a field of a `{}` task", executable.key())]
    SequenceUnknownTaskField {
        /// The key as authored.
        key: String,
        /// The task's executable.
        executable: super::sequence::model::ExecutableField,
        /// The unoccupied fields that executable's task accepts here.
        allowed: Vec<String>,
        /// The nearest declared spelling, when that field can be added to
        /// the authored task.
        suggestion: Option<String>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// The `<file-ref> [-> offset] [::op(args)]` suffix could not be parsed.
    #[error("invalid sequence source `{authored}`: {problem}")]
    SequenceSourceSyntax {
        /// The full authored source string.
        authored: String,
        /// What specifically was wrong with it.
        problem: SourceSyntaxProblem,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An operator name is not one of `map`, `name`, or `template`.
    #[error("unknown sequence source operator `{operator}`; expected `map`, `name`, or `template`")]
    SequenceUnknownOperator {
        /// The operator as authored.
        operator: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An operator was given the wrong number of arguments.
    #[error("sequence source operator `{operator}` takes {expected} argument(s), got {found}")]
    SequenceOperatorArity {
        /// The operator name.
        operator: String,
        /// How many arguments the operator requires.
        expected: usize,
        /// How many were supplied.
        found: usize,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An offset path segment does not exist in the source document.
    #[error(
        "sequence offset `{path}` does not exist: `{failed_at}` is not present \
         (found {found} at that point)"
    )]
    SequenceOffsetMissing {
        /// The full dot-notation path attempted.
        path: String,
        /// The path prefix at which traversal failed.
        failed_at: String,
        /// The JSON type of the value the failing segment was looked up on.
        found: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An offset path resolved to something that is not a list.
    #[error("sequence offset `{path}` resolved to {found}, expected a list")]
    SequenceOffsetNotAList {
        /// The dot-notation path (or `<root>` for the document root).
        path: String,
        /// The JSON type actually found.
        found: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `->` offset was used against a line-delimited file.
    ///
    /// JSONL/NDJSON documents are always a list at the root, so there is
    /// nothing for an offset to select.
    #[error(
        "`->` offsets are not supported for {format} files ({path}); \
         their root is always the list"
    )]
    SequenceOffsetUnsupported {
        /// The resolved data-file path.
        path: PathBuf,
        /// The rejected format's display name (`JSONL`/`NDJSON`).
        format: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An operator was applied to an item that is not an object.
    #[error(
        "sequence operator `{operator}` requires object items, but item {} is {found}",
        index + 1
    )]
    SequenceOperatorItemNotObject {
        /// The operator name.
        operator: String,
        /// Zero-based item index.
        index: usize,
        /// The JSON type actually found.
        found: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An operator's source field is missing from an item.
    #[error(
        "sequence operator `{operator}` cannot read `{field}`: item {} does not have it",
        index + 1
    )]
    SequenceOperatorMissingField {
        /// The operator name.
        operator: String,
        /// The field the operator reads.
        field: String,
        /// Zero-based item index.
        index: usize,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `template(expr)` operator produced an empty or null name.
    #[error(
        "sequence operator `template({expression})` produced an empty name for item {}; \
         a name must be a non-empty string",
        index + 1
    )]
    SequenceOperatorEmptyName {
        /// Zero-based item index.
        index: usize,
        /// The template expression source.
        expression: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A dynamic `{{ … }}` or `template(...)` expression failed.
    #[error("sequence expression `{expression}` failed: {source}")]
    SequenceExpressionFailed {
        /// The expression source.
        expression: String,
        /// Whether it failed to parse or to evaluate, and why.
        #[source]
        source: SequenceExpressionCause,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `$( … )` sequence source could not be expanded.
    #[error("sequence shell source `$({command})` failed: {source}")]
    SequenceShellFailed {
        /// The command inside the `$( … )` span.
        command: String,
        /// Where in approval or execution it failed.
        #[source]
        source: SequenceShellCause,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// An item was explicitly `null`, in either an authored or a data list.
    #[error("sequence item {} is null; every item must be a scalar or an object", index + 1)]
    SequenceNullItem {
        /// Zero-based item index.
        index: usize,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A sequence declaration (`$schema`, `$state`, or `template`) written
    /// where no inline list owns it, or supplied through a value route.
    #[error(
        "`{property}` is not accepted here ({source_path}): {hint}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    SequenceDeclarationMisplaced {
        /// The file holding the declaration, or the document a value route
        /// targeted.
        source_path: PathBuf,
        /// The authored path of the declaration (`sequence[0].$state`).
        property: String,
        /// Where the declaration belongs instead.
        hint: String,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// A sequence declaration has a shape its key never accepts (a `null`
    /// `$state`, an empty union, a non-mapping `template`, …).
    #[error(
        "invalid sequence declaration `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    SequenceDeclarationShape {
        /// The file holding the declaration.
        source_path: PathBuf,
        /// The authored path of the declaration.
        property: String,
        /// What is wrong with it.
        message: String,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// A well-shaped schema declaration failed to parse or resolve (an
    /// unparsable type string, a missing referenced file, a bad import).
    #[error(
        "sequence declaration `{property}` ({source_path}) could not be loaded: {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    SequenceDeclarationLoad {
        /// The file holding the declaration.
        source_path: PathBuf,
        /// The authored path of the declaration.
        property: String,
        /// The schema layer's typed failure.
        #[source]
        source: Box<simplified_schema::SchemaError>,
    },

    /// The values an inline sequence container sees at its turn failed its
    /// own `$schema` check, so the container never opened.
    #[error(
        "sequence container `{container}` ({source_path}) failed its `$schema` check at `{property}`: {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    SequenceContainerSchemaViolation {
        /// The file declaring the container.
        source_path: PathBuf,
        /// The container task's authored path (`sequence[1]`).
        container: String,
        /// The failing property path.
        property: String,
        /// The validation message.
        message: String,
        /// The validator's verdict before its summary is rendered by the wrapper.
        diagnostic: Box<darkmatter::findings::Diagnostic>,
    },

    // -- Sequence preflight graph (phase 5) ------------------------------------
    /// A task/group/prompt reference chain returned to a document already on the
    /// ancestry stack. The chain is reported whole so the author can see which
    /// hop closed the loop rather than only the repeated file.
    #[error("sequence reference cycle: {}", render_reference_chain(chain))]
    SequenceReferenceCycle {
        /// The full canonical chain, from the entry document to the repeat.
        chain: Vec<PathBuf>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A referenced document could not be loaded or is not the expected `kind`.
    #[error("{context} ({path}): {problem}")]
    SequenceReferenceInvalid {
        /// What the reference was being loaded as (`task file`, `group file`, …).
        context: String,
        /// The resolved path.
        path: PathBuf,
        /// What was wrong with it.
        problem: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// A `prompt:` task referenced a document that itself declares `sequence:`.
    ///
    /// A sequence document needs an explicit container executable.
    #[error(
        "`{path}` declares `sequence:` but is referenced as a prompt task from \
         `{referenced_from}`; use `sequence: <file>` instead"
    )]
    SequenceNestedSequence {
        /// The referenced prompt document.
        path: PathBuf,
        /// The document that referenced it.
        referenced_from: PathBuf,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// The file run as a sequence has no `sequence` key: `claudine sequence`
    /// runs only a document that declares its task list (an empty list
    /// included), so a prompt or data file is refused before any task.
    // The file is the site's, so the message stays the same wherever it runs.
    #[error("the file does not define a `sequence` property, so it is not a sequence document")]
    SequenceUndefined {
        /// The file run as the sequence.
        path: PathBuf,
        /// The file, with `sequence` as the missing property.
        site: Box<SequenceSite>,
    },

    /// A Markdown sequence row or its template declares a task action.
    #[error("Markdown sequence declares a `{property}` action{location}", location = row.map_or_else(|| " in its template".into(), |row| match name { Some(name) => format!(" on row {row} ({name})"), None => format!(" on row {row}") }))]
    MarkdownRowAction {
        /// The Markdown sequence consuming these states.
        document: PathBuf,
        /// The file contributing the row or template.
        source_path: PathBuf,
        /// The authored action key.
        property: String,
        /// The one-based ordinal, absent for a template.
        row: Option<usize>,
        /// The row's authored string name, when available.
        name: Option<String>,
        /// The action key or source expression.
        site: Box<SequenceSite>,
        /// The other end of a file reference, when available.
        related: Option<Box<SequenceSite>>,
    },

    /// A Markdown sequence has no authored prompt source to run for its rows.
    #[error("Markdown sequence declares no prompt source")]
    MarkdownSequenceWithoutAction {
        /// The authored sequence declaration.
        site: Box<SequenceSite>,
    },

    /// A data list was dispatched as an executable.
    #[error("a whole `kind: list` document cannot run as an executable")]
    ListNotRunnable {
        /// The resolved list's kind declaration.
        site: Box<SequenceSite>,
        /// The authoring document and its dispatch property, if any.
        related: Option<Box<SequenceSite>>,
    },

    /// A construct that preflight recognizes but v1 deliberately does not run.
    ///
    /// Covers nested groups, group `loop` (commit semantics unratified — spec →
    /// *Open Questions*), and direct execution of a `kind: group` document.
    #[error("{construct} is not supported: {detail}")]
    SequenceUnsupportedConstruct {
        /// The rejected construct, named as the author wrote it.
        construct: String,
        /// Why it is rejected and what to do instead.
        detail: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// A `prompt:` task's document could not be launched at all.
    ///
    /// Distinct from [`Self::SequenceTaskPromptFailed`], which reports a
    /// provider that ran and exited non-zero: this is the wrapper failing before
    /// or around the run, so the message is the wrapper's, not the agent's.
    #[error("task `{task}` could not run prompt `{path}`: {message}")]
    SequenceTaskPromptLaunch {
        /// The task's name or generated label.
        task: String,
        /// The resolved document path.
        path: PathBuf,
        /// What the wrapper reported.
        message: String,
        /// The launch failure's own diagnostic identity, when the wrapper's
        /// error chain carried one.
        ///
        /// The wrapper returns an erased `Report`, which cannot become a
        /// `#[source]`. Projecting the chain's selected diagnostic here keeps
        /// `code`, `category`, `detail`, and the one-level cause that `message`
        /// alone would discard (spec §D9). `None` when the chain held only
        /// prose.
        /// Boxed to keep `CompositionError` small — it is the `Err` type of
        /// most composition `Result`s.
        snapshot: Option<Box<DiagnosticSnapshot>>,
        /// The original selected occurrence, shared with the launch report.
        event: darkmatter::user_events::catalog::EventAttachment,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A step has neither an executable nor a body to run.
    ///
    /// A step without an executable field runs the sequence document's own
    /// body. When that body composes to nothing there is no work to send, and
    /// silently launching a provider with an empty prompt is worse than saying
    /// so — the author either meant to write a body or to declare a task.
    #[error(
        "step {step} (`{name}`) has nothing to run: `{path}` composed to an empty body and the \
         step declares no executable ({})",
        super::sequence::reserved::EXECUTABLE_KEYS.join(", ")
    )]
    SequenceStepNotExecutable {
        /// One-based step position.
        step: usize,
        /// The step's display name.
        name: String,
        /// The sequence document whose body composed empty.
        path: PathBuf,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `{group}@{file-ref}` catalog reference did not resolve to one group.
    #[error(
        "group `{name}` {problem} in catalog `{path}`{}",
        render_available_groups(available)
    )]
    SequenceGroupCatalogLookup {
        /// The requested group name.
        name: String,
        /// The resolved catalog path.
        path: PathBuf,
        /// `is not defined` or `is defined more than once`.
        problem: String,
        /// The catalog lookup's typed verdict.
        failure: GroupCatalogFailure,
        /// The names the catalog does define, for a did-you-mean list.
        available: Vec<String>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A group definition violates the group schema.
    #[error("group `{group}` ({origin}) is invalid: {problem}")]
    SequenceGroupInvalid {
        /// The group's name, or `<inline>` when it has none yet.
        group: String,
        /// The document the group was authored in.
        origin: PathBuf,
        /// The specific schema violation.
        problem: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// Two tasks in the same parallel group write back to the same document.
    ///
    /// Racing inline-compose write-backs are never legal, and preflight holds
    /// the whole graph, so the collision is caught before anything launches.
    #[error(
        "parallel group `{group}` would write back to `{target}` from more than one task \
         (`{first}` and `{second}`); inline-compose targets must be distinct"
    )]
    SequenceWriteBackCollision {
        /// The owning parallel group.
        group: String,
        /// The canonical target path both tasks would rewrite.
        target: PathBuf,
        /// The first task's label.
        first: String,
        /// The second task's label.
        second: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command reads a value no approval can cover: `err`,
    /// `timing`, or `current`, which exist only once an event fires, or
    /// `group` outside any group. The late values a sequence produces
    /// (`outputs`, `loop`, and `group` inside a group) are approved as
    /// templates instead.
    #[error(
        "shell command `{command}` in {task} references `{root}`, which is not available to a \
         sequence shell command; shell commands are approved before the sequence starts, so \
         they may read early-binding values (step values, a task's `with`, `fm.*`, `ctx.*`, \
         `env.*`) and \
         the values earlier steps produce (`outputs`, `loop`, and `group` inside a group)"
    )]
    SequenceShellLateBinding {
        /// The authored command.
        command: String,
        /// The offending root (`err`, `timing`, `current`, or `group` outside
        /// a group).
        root: String,
        /// A label locating the task.
        task: String,
        /// Darkmatter's typed unavailable-binding error.
        #[source]
        source: Option<Box<darkmatter::markdown::compose::expression::ExpressionError>>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A graph-phase shell command references the resolved target's identity.
    ///
    /// Graph preflight resolves shell bytes before per-task target selection,
    /// and execution runs exactly those bytes, so a `ctx.agent`/`ctx.model`/
    /// `env.AGENT`/`env.MODEL` reference here would expand a pre-selection
    /// value with no second resolution to catch the divergence. Task-scoped
    /// commands — where the selected target's environment is available — keep
    /// permitting these roots.
    #[error(
        "shell command `{command}` in {task} references `{root}`, which depends on the \
         selected agent/model; sequence shell commands are resolved before any task's target \
         is selected, so move this command into the task that owns the target"
    )]
    SequenceShellTargetIdentity {
        /// The authored command.
        command: String,
        /// The offending canonical identity path, or a computed `ctx`/`env`
        /// access that could select one.
        root: String,
        /// A label locating the task.
        task: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command failed approval-time resolution or runtime
    /// template preparation. A typed lower-layer refusal remains its source.
    #[error("shell command `{command}` in {task} could not be prepared: {message}")]
    SequenceShellResolution {
        /// The authored command.
        command: String,
        /// A label locating the task.
        task: String,
        /// Whether the command first appeared after the sequence's approval
        /// closed, so no approval could cover it.
        approval_closed: bool,
        /// The underlying resolution failure.
        message: String,
        /// The typed lower-layer failure, when one was raised.
        #[source]
        source: Option<Box<MarkdownError>>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A late value a task's shell command reads was missing or invalid when
    /// the task was reached, so the task failed before any of its commands
    /// ran. Earlier steps' effects stand. The value is never shown.
    #[error("shell command `{command}` in {task} cannot run: {message}")]
    SequenceShellLateValue {
        /// The authored command.
        command: String,
        /// A label locating the task.
        task: String,
        /// Which placeholder failed and why, without its value.
        message: String,
        /// Darkmatter's typed `MissingValue` or `TemplateValueRejected`.
        #[source]
        source: Box<MarkdownError>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's preflight-approved shell command resolves to different text
    /// under the environment its own document captured.
    ///
    /// Sequence preflight resolves a command whose values all exist at
    /// approval under the launch environment, before any later task captures
    /// its own. A task whose captured environment, or a runtime value an
    /// earlier loop pass wrote, changes that text is refused before it runs:
    /// resolved text never authorizes other text.
    #[error(
        "shell command `{command}` in {task} was approved at sequence preflight as `{approved}`, \
         but this task now resolves it to `{resolved}` ({}); a preflight \
         approval covers only the exact text it approved, so the command was refused before it ran",
        if changed.is_empty() { "its environment changed".to_string() } else { format!("changed: {}", changed.join(", ")) }
    )]
    SequenceShellApprovalChanged {
        /// The authored command.
        command: String,
        /// A label locating the task.
        task: String,
        /// The text sequence preflight approved.
        approved: String,
        /// The text the task's environment resolves the command to.
        resolved: String,
        /// The environment variables and runtime values the command names
        /// whose values changed; empty when the change is not attributable to
        /// a named one.
        changed: Vec<String>,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    // -- Atomic task execution (phase 7) ---------------------------------------
    /// A task's `timeout:` value is not a duration the repository's parser
    /// accepts.
    ///
    /// A bare integer is deliberately rejected along with `0s`: the unit is part
    /// of the grammar, and an unbounded shell command has no expression here
    /// (spec → *Task Resolution and Lifecycle Semantics*).
    #[error("`timeout` in {} is not a valid duration: {source}", context.task)]
    SequenceTaskTimeoutInvalid {
        /// Where it was authored and what it said. Boxed — the *context*, never
        /// the cause — so the variant stays under the `result_large_err` floor
        /// while the `HarnessError` remains an unboxed, downcastable chain
        /// member (the rule [`InvalidFileReference`] records).
        ///
        /// [`InvalidFileReference`]: CompositionError::InvalidFileReference
        context: Box<TaskTimeoutContext>,
        /// The parser's typed rejection.
        #[source]
        source: crate::harness::HarnessError,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command finished with a non-zero exit code.
    #[error("command `{command}` in {task} exited with code {code}")]
    SequenceTaskShellExit {
        /// A label locating the task.
        task: String,
        /// The approved command bytes that ran.
        command: String,
        /// The process exit code.
        code: i32,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command exceeded its per-command timeout and was killed.
    #[error("command `{command}` in {task} timed out after {seconds}s")]
    SequenceTaskShellTimeout {
        /// A label locating the task.
        task: String,
        /// The approved command bytes that ran.
        command: String,
        /// The elapsed budget, in seconds.
        seconds: f64,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command was killed because it breached the per-task
    /// runaway output-volume guard.
    ///
    /// Distinct from [`SequenceTaskShellTimeout`]: that command was too slow,
    /// this one was too loud. A flood is deterministic in a way a deadline
    /// breach is not, so this fails the task outright rather than inviting a
    /// retry on a quieter machine.
    ///
    /// [`SequenceTaskShellTimeout`]: CompositionError::SequenceTaskShellTimeout
    #[error("command `{command}` in {task} produced runaway output ({trip}) and was stopped")]
    SequenceTaskShellRunaway {
        /// A label locating the task.
        task: String,
        /// The approved command bytes that ran.
        command: String,
        /// Which capture limit tripped, the observed count, and the configured
        /// limit — what separates a slightly oversized command from a flood.
        trip: RunawayTrip,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command could not be spawned at all.
    #[error("command `{command}` in {task} failed to run: {source}")]
    SequenceTaskShellSpawn {
        /// A label locating the task.
        task: String,
        /// The approved command bytes that were attempted.
        command: String,
        /// The underlying spawn failure.
        #[source]
        source: std::io::Error,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command spawned and ran, but waiting on it failed, so
    /// its exit status is unknown.
    ///
    /// Distinct from [`SequenceTaskShellSpawn`]: that command never started,
    /// this one did — its output may already be on screen — so reporting it
    /// as "failed to run" would misstate what the user watched happen.
    ///
    /// [`SequenceTaskShellSpawn`]: CompositionError::SequenceTaskShellSpawn
    #[error("command `{command}` in {task} ran, but waiting for it failed: {source}")]
    SequenceTaskShellWait {
        /// A label locating the task.
        task: String,
        /// The approved command bytes that ran.
        command: String,
        /// The underlying wait failure.
        #[source]
        source: std::io::Error,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's shell command spawned, but exclusive ownership of its process
    /// tree could not be established, so it was killed without running.
    ///
    /// Fail-closed by design: the per-command deadline and the runaway guards
    /// are only enforceable against a tree owned by Sniff's process-tree
    /// owner, so a command that could only be given
    /// direct-child cleanup is refused rather than run degraded.
    #[error("command `{command}` in {task} could not be isolated into an owned process tree: {source}")]
    SequenceTaskShellIsolation {
        /// A label locating the task.
        task: String,
        /// The approved command bytes that were attempted.
        command: String,
        /// The underlying ownership failure.
        #[source]
        source: std::io::Error,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's `prompt:` document ran to completion but reported failure.
    #[error("prompt `{path}` in {task} exited with code {code}")]
    SequenceTaskPromptFailed {
        /// A label locating the task.
        task: String,
        /// The composed document.
        path: PathBuf,
        /// The provider's exit code.
        code: i32,
        /// The document's classified failure that decided this exit, attached
        /// as the event's one-level `err.cause`; empty for a plain exit.
        cause: darkmatter::user_events::catalog::EventAttachment,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task's `side_effect:` value is not a side-effect action.
    ///
    /// The value uses the standard lifecycle action grammar, which also admits
    /// communication and flow-control verbs; only a side effect is executable
    /// work, so anything else is an authoring error rather than a silent no-op.
    #[error("`side_effect` in {task} is not a side-effect action: {problem}")]
    SequenceTaskInvalidSideEffect {
        /// A label locating the task.
        task: String,
        /// What the value was instead.
        problem: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// A task `with:` key targets a reserved key: a generated step field or
    /// executor-owned sequence bindings and declarations.
    #[error(
        "`with.{key}` in {task} targets a reserved key; generated step fields and \
         `seq`, `group`, and `loop` are executor-owned, and the sequence declarations \
         `$state`, `template`, and `default-values` cannot be assigned here"
    )]
    SequenceTaskWithReserved {
        /// A label locating the task.
        task: String,
        /// The refused `with` key.
        key: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task value failed just-in-time evaluation against the effective state.
    #[error("`{field}` in {task} could not be evaluated: {message}")]
    SequenceTaskValueResolution {
        /// A label locating the task.
        task: String,
        /// The task field being evaluated (`timeout`, `variables.topic`).
        field: String,
        /// The underlying evaluation failure.
        message: String,
        /// The typed Darkmatter failure. A [`LifecycleCause`] rather than the
        /// bare error so it survives into the cloneable
        /// [`LifecycleErrorInfo`](super::lifecycle_context::LifecycleErrorInfo)
        /// a task outcome reports.
        ///
        /// [`LifecycleCause`]: super::lifecycle_context::LifecycleCause
        #[source]
        cause: super::lifecycle_context::LifecycleCause,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A task shape reached execution that only a later phase can schedule.
    #[error("{construct} in {task} is not executable yet: {detail}")]
    SequenceTaskUnsupported {
        /// A label locating the task.
        task: String,
        /// The construct that was reached.
        construct: String,
        /// What the author should do instead.
        detail: String,
        /// Where it was authored.
        site: Box<SequenceSite>,
        /// The sequence rule this breaks; an event sends it in place of the
        /// variant's native text.
        fault: Fault<SequenceRule>,
    },

    /// One or more sequence steps or sequence documents have missing
    /// required schema properties and Interactive Mode is not allowed.
    ///
    /// Aggregated so the user can fix the full sequence in a single edit
    /// pass instead of discovering each owner's gaps one at a time.
    #[error(
        "sequence schema validation failed for {failure_count} step(s) or document(s); missing required properties"
    )]
    SequenceMissingProperties {
        /// Missing-property records in discovery order.
        failures: Vec<SequenceMissingPropertiesEntry>,
        /// Number of entries that reported missing properties.
        failure_count: usize,
        /// Where it was authored.
        site: Box<SequenceSite>,
    },

    /// A `sequence` document authored `interactive: true` in its frontmatter.
    ///
    /// Sequences are serial automation. No flag overrides the key: it is
    /// refused with `--interactive` and `--no-interactive` alike, so the
    /// remedy removes it before choosing a session mode for a run.
    #[error(
        "`interactive: true` is not allowed in a sequence document ({}), \
         with or without `--interactive`; remove the key, then choose a session \
         mode per run or per task",
        path.display()
    )]
    SequenceInteractiveRejected {
        /// The sequence document.
        path: PathBuf,
        /// Its `interactive` property.
        site: Box<SequenceSite>,
    },

    // -- Loop errors -----------------------------------------------------------
    /// A `loop:` block's configuration is invalid.
    ///
    /// Raised before the loop starts, for a document, group, or sequence loop
    /// alike. `property` is the authored path of the offending key (`loop.max`,
    /// `tasks[2].loop.until`), or of the block itself when the block is wrong
    /// as a whole; `message` names keys by the same rooted path.
    #[error(
        "invalid loop definition ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LoopInvalid {
        /// The file that holds the `loop:` block.
        source_path: PathBuf,
        /// The authored path of the offending key or block.
        property: String,
        /// What is wrong, naming the key.
        message: String,
        /// The loop rule the block breaks; an event sends it in place of
        /// `message`.
        fault: Fault<LoopRule>,
    },

    /// A templated `loop.max` failed to parse or evaluate during its one
    /// resolution before the loop starts.
    #[error(
        "invalid loop definition ({source_path}): `{property}` template `{template}` failed \
         to {stage}: {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        stage = source.stage()
    )]
    LoopMaxTemplateInvalid {
        /// The file that holds the `loop:` block.
        source_path: PathBuf,
        /// The authored path of the cap (`loop.max`).
        property: String,
        /// The template as authored.
        template: String,
        /// The typed parse-or-evaluate failure.
        #[source]
        source: LoopExpressionCause,
    },

    /// `on_rate_limit` under a container's `loop:`.
    ///
    /// The policy reads the rate-limit signal a provider reports on a
    /// document iteration; a group or sequence pass has no such signal.
    #[error(
        "`{property}` is not accepted on a {owner} loop ({source_path}); `on_rate_limit` \
         applies only to a document loop, whose provider reports rate limits",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LoopRateLimitPolicyNotAccepted {
        /// The file that holds the `loop:` block.
        source_path: PathBuf,
        /// The authored path of the key (`tasks[2].loop.on_rate_limit`).
        property: String,
        /// The container that owns the loop.
        owner: LoopOwner,
    },

    /// A task's `when:` guard is not a non-empty string holding a valid
    /// expression.
    #[error(
        "invalid task guard `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    TaskWhenInvalid {
        /// The file that holds the task.
        source_path: PathBuf,
        /// The authored path of the guard (`sequence[0].when`).
        property: String,
        /// What is wrong.
        message: String,
        /// The JSON type of a guard that is not a string; `None` for an
        /// empty or unparsable string.
        actual_type: Option<&'static str>,
        /// The expression parse failure, when the guard is a string that
        /// does not parse.
        #[source]
        source: Option<ParseError>,
    },

    /// A task's `when:` guard raised when its task's turn came: the task
    /// fails rather than reading the guard as false.
    #[error(
        "task guard `{property}` could not be evaluated ({source_path}): {cause}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    TaskWhenEvaluationFailed {
        /// The file that holds the task.
        source_path: PathBuf,
        /// The authored path of the guard (`sequence[0].when`).
        property: String,
        /// Why the guard raised.
        #[source]
        cause: TaskGuardFailure,
    },

    /// `when:` at a sequence document's root, or on a group object.
    #[error(
        "`{property}` is not accepted here ({source_path}): {hint}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    WhenMisplaced {
        /// The file that holds the key.
        source_path: PathBuf,
        /// The authored path of the key (`when`, `sequence[0].group.when`).
        property: String,
        /// Why it cannot go there, and where a guard goes instead.
        hint: String,
    },

    /// `CLAUDINE_MAX_ITERATIONS` holds something other than a positive
    /// integer while a loop reads it as its runtime cap override.
    #[error(
        "invalid `CLAUDINE_MAX_ITERATIONS` value `{value}` for the loop of {source_path}: \
         {reason}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LoopMaxIterationsEnvInvalid {
        /// The looping document.
        source_path: PathBuf,
        /// The variable's value as read.
        value: String,
        /// Why it is not a cap.
        reason: String,
    },

    /// A `loop.while` / `loop.until` condition failed to parse or evaluate.
    ///
    /// Raised while the loop runs, so it carries the typed cause rather than a
    /// location. Unlike the lifecycle shape family, this variant derives
    /// its prose at `Display` time from `kind`, `condition`, and the cause's
    /// stage rather than storing a `message`: it is the only renderer of that
    /// prose, so a second copy would be a field that can drift from the one
    /// string that reads it.
    ///
    /// Staged here for the looping burn-down batch, which owns
    /// `looping/expression.rs`; see `features/2026-07-13-error-propogation/burndown-triage.md`.
    #[error(
        "invalid loop definition: failed to {stage} loop.{kind} `{condition}`: {source}",
        stage = source.stage()
    )]
    LoopExpressionInvalid {
        /// The condition keyword — `while` or `until`.
        kind: String,
        /// The condition expression exactly as authored.
        condition: String,
        /// The typed parse-or-evaluate failure.
        #[source]
        source: LoopExpressionCause,
    },

    /// A loop's condition or staged action failed after a pass.
    ///
    /// Belongs to the loop owner: nothing of the failing action is committed,
    /// it is never condition completion, and no terminal event or `finalize`
    /// runs again for the pass that already finished.
    #[error(
        "`{property}` failed after pass {iteration} ({source_path}): {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LoopEvaluationFailed {
        /// The file that authors the `loop:` block.
        source_path: PathBuf,
        /// The authored key that failed (`loop.until`, `sequence[1].loop.action`).
        property: String,
        /// The 1-based pass the condition or action followed.
        iteration: usize,
        /// The parse, evaluation, or action failure.
        #[source]
        source: Box<CompositionError>,
    },

    /// A container loop's staged action wrote a key the runtime layer
    /// refuses (a reserved root, or a key that is not a plain property name).
    /// Nothing of the action is committed.
    #[error(
        "`{property}` failed after pass {iteration} ({source_path}): {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LoopActionWriteRefused {
        /// The file that authors the `loop:` block.
        source_path: PathBuf,
        /// The authored action key (`loop.action`).
        property: String,
        /// The 1-based pass the action followed.
        iteration: usize,
        /// Why the runtime layer refused the write.
        #[source]
        source: Box<super::runtime_state::RuntimeMutationError>,
    },

    /// Loop execution exceeded its configured safety cap.
    #[error(
        "loop limit exceeded for {prompt_path} at iteration {iteration}; cap is {cap}",
        prompt_path = biscuit_file::to_forward_slash_string(prompt_path)
    )]
    LoopLimitExceeded {
        /// Maximum allowed iteration count.
        cap: usize,
        /// Prompt file being executed.
        prompt_path: PathBuf,
        /// 1-based iteration that exceeded the limit.
        iteration: usize,
    },

    /// A loop action failed validation or execution.
    #[error(
        "invalid loop action at iteration {iteration}, action {action_index} of {total_actions}: {message}"
    )]
    InvalidAction {
        /// 1-based iteration index.
        iteration: usize,
        /// 1-based action index.
        action_index: usize,
        /// Total actions in this iteration.
        total_actions: usize,
        /// Human-readable failure reason.
        message: String,
        /// The rule the action breaks; an event sends it in place of
        /// `message`.
        fault: Fault<LoopActionRule>,
    },

    /// A loop action's `{{ … }}` template failed to parse or evaluate.
    ///
    /// The typed sibling of [`InvalidAction`] for the two template sites that
    /// hold a concrete cause. `InvalidAction` stays as-is because its shared
    /// `invalid_action` constructor also serves sites with nothing to retain (a
    /// reserved property name, a rejected value shape), so a mandatory source
    /// field there would have no value to take.
    ///
    /// Staged here for the looping burn-down batch, which owns
    /// `looping/actions.rs`; see `features/2026-07-13-error-propogation/burndown-triage.md`.
    ///
    /// [`InvalidAction`]: CompositionError::InvalidAction
    #[error(
        "invalid loop action at iteration {iteration}, action {action_index} \
         of {total_actions}: {}",
        source.action_message(expression)
    )]
    LoopActionExpressionInvalid {
        /// 1-based iteration index.
        iteration: usize,
        /// 1-based action index.
        action_index: usize,
        /// Total actions in this iteration.
        total_actions: usize,
        /// The template's inner expression text, trimmed, without its braces.
        expression: String,
        /// The typed parse-or-evaluate failure.
        #[source]
        source: LoopExpressionCause,
    },

    /// Increment targeted a property with an unsupported type.
    #[error(
        "invalid increment at iteration {iteration}, action {action_index} of {total_actions}: property `{property}` has type {found} (value: {value_excerpt})"
    )]
    InvalidIncrementType {
        /// 1-based iteration index.
        iteration: usize,
        /// 1-based action index.
        action_index: usize,
        /// Total actions in this iteration.
        total_actions: usize,
        /// Property that was targeted.
        property: String,
        /// Actual property type.
        found: String,
        /// Excerpt of the offending value, including a stage note when it is an
        /// unresolved template.
        value_excerpt: String,
    },

    /// Decrement targeted a property with an unsupported type.
    #[error(
        "invalid decrement at iteration {iteration}, action {action_index} of {total_actions}: property `{property}` has type {found} (value: {value_excerpt})"
    )]
    InvalidDecrementType {
        /// 1-based iteration index.
        iteration: usize,
        /// 1-based action index.
        action_index: usize,
        /// Total actions in this iteration.
        total_actions: usize,
        /// Property that was targeted.
        property: String,
        /// Actual property type.
        found: String,
        /// Excerpt of the offending value, including a stage note when it is an
        /// unresolved template.
        value_excerpt: String,
    },

    /// Loop execution was interrupted by the user (SIGINT / Ctrl+C).
    #[error(
        "user interrupted looping operation in {prompt_path}",
        prompt_path = biscuit_file::to_forward_slash_string(prompt_path)
    )]
    LoopInterrupted {
        /// Prompt file being executed when the interrupt was observed.
        prompt_path: PathBuf,
    },

    /// A loop iteration's provider exited non-zero.
    ///
    /// This is a *runtime* failure distinct from [`Self::LoopInvalid`] (a
    /// frontmatter parse problem) and from [`Self::LoopInterrupted`]
    /// (Ctrl+C). The `reason` field carries a human-readable cause derived
    /// from the iteration's `session_end` JSONL row (e.g. `step_timeout`,
    /// `wall-clock timeout`, `signal SIGTERM`, `provider exited non-zero`).
    /// The `exit_reason` field carries the structured `error_kind` string
    /// for downstream tooling.
    #[error(
        "loop iteration {iteration} of {prompt_path}: {reason} (exit code {exit_code})",
        prompt_path = biscuit_file::to_forward_slash_string(prompt_path)
    )]
    LoopIterationFailed {
        /// 1-based iteration that failed.
        iteration: usize,
        /// Prompt file being executed.
        prompt_path: PathBuf,
        /// Process-style exit code for the failed iteration.
        exit_code: i32,
        /// Human-readable cause. Never empty.
        reason: String,
        /// Structured `error_kind` from the iteration's session_end row when
        /// one is present (e.g. `step_timeout`, `wall_clock_timeout`,
        /// `signal`, `usage_limit_reached`). `None` when no row was written.
        exit_reason: Option<String>,
        /// The iteration failure's own diagnostic identity, when the wiring
        /// error chain carried one.
        ///
        /// Pre-spawn wiring returns an erased `Report`, which cannot become a
        /// `#[source]`. Projecting the chain's selected diagnostic here keeps
        /// `code`, `category`, `detail`, and the one-level cause that `reason`
        /// alone would discard (spec §D9). `None` for the provider-exited
        /// path, whose `reason` is assembled from session_end fields rather
        /// than from a typed error.
        /// Boxed to keep `CompositionError` small — it is the `Err` type of
        /// most composition `Result`s.
        snapshot: Option<Box<DiagnosticSnapshot>>,
        /// The original selected occurrence, shared with the iteration report.
        event: darkmatter::user_events::catalog::EventAttachment,
    },

    // -- Schema errors --------------------------------------------------------
    /// A `$schema` reference could not be *resolved* — a missing file, an
    /// unsupported `http://` / `https://` URL, or a referenced file that is
    /// neither a SimplifiedSchema nor a JSON Schema.
    ///
    /// This is strictly a reference-resolution failure. A *syntax* error in the
    /// schema body itself is [`SchemaParse`], whose remediation is about
    /// constraint grammar rather than file paths.
    ///
    /// [`SchemaParse`]: CompositionError::SchemaParse
    #[error(
        "schema load failed for {}: {message}",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    SchemaLoad {
        /// The prompt file whose `$schema` reference failed to load.
        source_path: PathBuf,
        /// Human-readable description of the failure.
        message: String,
        /// Typed schema findings captured before the legacy message erases the cause.
        diagnostics: Vec<darkmatter::findings::Diagnostic>,
    },

    /// A `$schema` template's `{{ … }}` slot could not be resolved, so the
    /// document has no schema to be judged by: a read the captured
    /// `permissions` refuse (`permissions.network: deny`) or that needs an
    /// approval this run did not give (`ask` with no terminal to ask on), or
    /// a slot whose evaluation failed.
    ///
    /// `slot_code` is Darkmatter's code for the first failed slot
    /// (`dm.schema.slot_network_denied`, `dm.schema.slot_approval_required`,
    /// `dm.schema.slot_failed`, …), the code a dry run reports for it.
    #[error(
        "schema slot failed for {}: {message}",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    SchemaSlotFailed {
        /// The prompt file whose `$schema` holds the template.
        source_path: PathBuf,
        /// Darkmatter's code for the first failed slot.
        slot_code: String,
        /// Human-readable description of the failure.
        message: String,
        /// Darkmatter's typed record of each failed slot, at the slot where
        /// its position is proven: what a dry run reports in place of this
        /// launch-time wrapper.
        slots: Vec<darkmatter::findings::Diagnostic>,
    },

    /// A `$schema` declaration could not be *parsed* or lowered to a JSON Schema.
    ///
    /// Distinct from [`SchemaLoad`] (reference resolution): this is a syntax
    /// error in the inline SimplifiedSchema body — a malformed type-and-constraint
    /// expression, an invalid constraint conversion, or an unsupported `$schema`
    /// shape. The remediation names the constraint grammar, not the file path,
    /// because the path is fine and the body is wrong.
    ///
    /// [`SchemaLoad`]: CompositionError::SchemaLoad
    #[error(
        "schema parse failed for {}: {message}",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    SchemaParse {
        /// The prompt file whose `$schema` body failed to parse.
        source_path: PathBuf,
        /// The schema property the failure is attributed to, when the typed
        /// cause identifies one (`None` for whole-shape failures).
        property: Option<String>,
        /// The grammar / conversion error message from the schema subsystem.
        message: String,
        /// Byte span of the offending token within the type-and-constraint
        /// string, when the typed cause carries one. Retained for the focused
        /// excerpt; `None` for conversion / shape failures that have no span.
        span: Option<Range<usize>>,
        /// Typed schema findings captured before the legacy message erases the cause.
        diagnostics: Vec<darkmatter::findings::Diagnostic>,
    },

    /// One or more present frontmatter properties failed schema validation.
    ///
    /// This is a hard error: required and optional properties with the wrong
    /// type are reported together. Optional invalid values get dropped during
    /// run-time validation (see Phase 2) but raw validation surfaces them
    /// here so callers can choose their handling.
    #[error(
        "schema validation failed for {}: {message}",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    SchemaValidation {
        /// The prompt file being validated.
        source_path: PathBuf,
        /// Human-readable failure summary.
        message: String,
        /// JSON pointer paths (or property names) of failures, in
        /// declaration order. Empty when the underlying validator did not
        /// expose structured locations.
        problems: Vec<String>,
        /// The validator's individual problems when available.
        violations: Vec<simplified_schema::ValidationProblem>,
        /// The resolution failure class of each problem that is a failed
        /// file reference, in problem order; each renders as a `failure:`
        /// row.
        failures: Vec<biscuit_file::ResolutionFailure>,
    },

    /// Required schema properties are missing and cannot be collected
    /// interactively from the current session.
    ///
    /// Returned both when Interactive Mode is not allowed (non-TTY, silent
    /// flag, etc.) and when the user has opted out via `prompt_for_missing`.
    #[error(
        "missing required schema {plural} for {}: {names}",
        biscuit_file::to_forward_slash_string(source_path),
        plural = if missing.len() == 1 { "property" } else { "properties" },
        names = format_missing_names(missing)
    )]
    MissingProperties {
        /// The prompt file whose schema declares the missing properties.
        source_path: PathBuf,
        /// Missing properties in declaration order. Empty `missing` is
        /// permitted only when `pointer_paths` is populated.
        missing: Vec<MissingProperty>,
        /// Frontmatter `description` value, if any, for additional context
        /// when rendering the error.
        frontmatter_description: Option<String>,
        /// JSON pointer paths from Darkmatter's validation problems used
        /// when the document has raw JSON Schema and no typed metadata is
        /// available.
        pointer_paths: Vec<String>,
    },

    /// A missing required property cannot be mapped to a `biscuit-tui`
    /// widget, so Interactive Mode would fail.
    ///
    /// Examples: raw JSON Schema documents, root-level unions without a
    /// SimplifiedSchema projection, `object`, `any`.
    #[error(
        "missing required property `{property}` in {} has an unsupported \
         schema shape for interactive collection: {shape}",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    UnsupportedInteractiveSchema {
        /// The prompt file whose schema cannot be collected.
        source_path: PathBuf,
        /// The property name (declaration form).
        property: String,
        /// Describes the unsupported shape (e.g. `"object"`, `"any"`,
        /// `"property-level union"`, `"raw JSON Schema"`).
        shape: String,
    },

    /// A **provided** `file`/`file[]` value with non-empty `match(...)`
    /// patterns did not resolve to an existing path.
    ///
    /// Distinct from [`Self::MissingProperties`] (the value was *absent*) and
    /// from the generic [`Self::SchemaValidation`] (a wrong-type value): the
    /// user supplied a value that is best interpreted as a **partial** — a
    /// substring to match against the property's `match(...)` glob candidates.
    /// The CLI catches this variant and, when interactive, offers a
    /// confirmation dialog (single glob+substring match) or chooser (multiple).
    /// Zero matches / non-interactive re-surface this error unchanged, whose
    /// `reason` preserves the original file-reference failure text.
    #[error(
        "unresolved file reference for `{property}` in {}: {reason}",
        biscuit_file::to_forward_slash_string(source_path)
    )]
    UnresolvedFileReference {
        /// The prompt file whose schema declares the property.
        source_path: PathBuf,
        /// Property name as declared in the schema.
        property: String,
        /// The value the user provided (frontmatter or `key=value`/`--set`),
        /// used as a case-insensitive path substring against the candidates.
        provided: String,
        /// The property's `match(...)` groups as alternatives: a file
        /// qualifies when it satisfies **every** group of **some**
        /// alternative, each group being one `match(...)` list (positives plus
        /// `!` exclusions). A single schema gives one alternative; an undecided
        /// root union gives one per contending arm. Never empty for this
        /// variant (a bare `file` has no glob to walk).
        alternatives: Vec<Vec<Vec<String>>>,
        /// `true` when the property is declared `file[]`.
        is_array: bool,
        /// The original file-reference failure message (e.g. `no existing file
        /// matched reference …`), preserved so the non-interactive / zero-match
        /// fall-through shows the same actionable text as before.
        reason: String,
        /// Original typed verdict retained when interactive completion is unavailable.
        problem: Box<simplified_schema::ValidationProblem>,
    },

    /// A loop iteration completed but reported a provider rate limit, and
    /// either the configured `on_rate_limit` policy was `abort` or no
    /// `reset_at` was available to safely pause.
    ///
    /// Maps to exit code [`LOOP_RATE_LIMITED_EXIT_CODE`] (`75`, `EX_TEMPFAIL`).
    #[error(
        "loop halted at iteration {iteration} of {prompt_path}: provider rate limited{}{}{}",
        provider.as_ref().map(|p| format!(" ({p})")).unwrap_or_default(),
        reset_at.as_ref().map(|r| format!("; resets at {}", r.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S"))).unwrap_or_default(),
        message.as_ref().map(|m| format!("\n  ↳ {m}")).unwrap_or_default(),
        prompt_path = biscuit_file::to_forward_slash_string(prompt_path)
    )]
    LoopRateLimited {
        /// 1-based iteration that produced the rate-limit trailer.
        iteration: usize,
        /// Prompt file being executed.
        prompt_path: PathBuf,
        /// Provider id reported by the throttling source, when known.
        provider: Option<String>,
        /// Model id reported by the throttling source, when known.
        model: Option<String>,
        /// When the cap is reported to reset, when known.
        reset_at: Option<DateTime<Utc>>,
        /// Provider-supplied human-readable message, when known.
        message: Option<String>,
    },

    // -- Autocomplete errors --------------------------------------------------
    /// No files matched the autocomplete query.
    #[error("no files matched autocomplete query `{query}`")]
    AutocompleteNoMatches {
        /// The user's typed query token.
        query: String,
    },

    /// Too many files matched the autocomplete query; the user must narrow it.
    #[error(
        "more than {cap} files matched autocomplete query `{query}`; narrow your query"
    )]
    AutocompleteOverCap {
        /// The user's typed query token.
        query: String,
        /// The candidate cap that was exceeded.
        cap: usize,
    },

    /// Autocomplete requires an interactive terminal.
    #[error("autocomplete requires an interactive terminal")]
    AutocompleteNotInteractive,

    /// The user cancelled the autocomplete dialog or chooser.
    #[error("autocomplete cancelled for query `{query}`")]
    AutocompleteCancelled {
        /// The user's typed query token.
        query: String,
    },

    /// Composition succeeded but produced an empty prompt.
    ///
    /// The Markdown composed cleanly (no transclusion or shell-expansion
    /// failures), but the prompt is empty; `cause` says why. Sending the result to a provider
    /// CLI would surface as `"Input must be provided ..."` from the provider
    /// rather than naming the real cause, so the composition layer short-
    /// circuits here with an actionable error.
    #[error("{}", empty_prompt::empty_prompt_message(source_path, *inline_input, cause, provided_overrides))]
    ComposedBodyEmpty {
        /// The prompt file that produced the empty body.
        source_path: PathBuf,
        /// Composition mode in effect when the body was produced.
        mode: super::types::CompositionMode,
        /// The winning input for inline composition.
        inline_input: Option<InlinePromptInput>,
        /// Top-level keys of `key=value` / `--set` overrides applied during
        /// composition, in declaration order. Useful for telling the user
        /// which variables were actually visible to `::block when=…`
        /// conditions when the body collapsed to nothing.
        provided_overrides: Vec<String>,
        /// Why the body is empty, as far as the composition proved it.
        cause: darkmatter::findings::EmptyBodyCause,
    },

    /// A failure captured once before report and lifecycle delivery.
    #[error("{inner}")]
    Captured {
        /// The original typed failure and its unchanged source chain.
        #[source]
        inner: Box<CompositionError>,
        /// Ordered report records sharing the selected occurrence.
        records: Vec<darkmatter::findings::Diagnostic>,
    },

    /// A frontmatter-rooted error carrying a captured source excerpt for
    /// rendering.
    ///
    /// Produced at the render boundary by
    /// [`enrich_frontmatter`](CompositionError::enrich_frontmatter), never at a
    /// construction site, so control-flow `match`es upstream operate on the
    /// unwrapped variant. `Display` delegates to `inner`. The CLI error walker
    /// recognizes this wrapper, renders the deepest block from `inner`, and
    /// appends the [`FrontmatterExcerpt`] after it.
    #[error("{inner}")]
    WithFrontmatter {
        /// The original frontmatter-rooted error.
        inner: Box<CompositionError>,
        /// The captured frontmatter block, appended after the inner diagnostic.
        excerpt: FrontmatterExcerpt,
    },

    /// A lifecycle evaluation error whose styled block was already rendered to
    /// stderr at its catch point (Decision #2), before any catch events
    /// (`failure`/`finalize`) fired.
    ///
    /// Constructed by [`already_emitted`](CompositionError::already_emitted)
    /// once the early emit has happened, so the outer CLI renderer recognizes
    /// the error has been surfaced and suppresses the duplicate styled block —
    /// while still propagating a non-zero exit. `Display` delegates to `inner`
    /// so any plain-text fallback keeps the original message.
    #[error("{inner}")]
    LifecycleEvaluationAlreadyEmitted {
        /// The original evaluation error (a
        /// [`Self::LifecycleEvaluationError`]).
        inner: Box<CompositionError>,
    },

    /// A real sequence run stopped at preflight with `cause`, and the passive
    /// check found `report`'s problems at the same point.
    ///
    /// Every lifecycle and persisted field (`err.code`, `err.type`,
    /// `err.disposition`, `err.origin`, `err.detail`, `err.message`, severity,
    /// and the one-level `err.cause`) is the cause's, so a `when:` clause
    /// matches exactly what it matched before the report existed. The
    /// wrapper adds no code of its own and no entry to the stored cause
    /// chain: [`Diagnostic::diagnostic_source`] continues below the cause.
    /// The CLI renders `report` in place of the cause's block, once.
    #[error("{}", render::checked_diagnostic(cause))]
    CheckFailed {
        /// Every problem the passive check observed, in report order; its
        /// first row need not be `cause`.
        report: Box<darkmatter::findings::FindingReport>,
        /// The typed failure the run returned, chosen in the old preflight
        /// order.
        cause: Box<CompositionError>,
    },
}

/// Where a file reference was authored, for
/// [`CompositionError::InvalidFileReference`].
///
/// `event` and `property` are what tell one authoring surface from another in
/// `err.detail.*`, which is why the wrapper needs no surface-specific code.
#[derive(Debug, Clone)]
pub struct FileReferenceContext {
    /// The document that authored the reference.
    pub source_path: PathBuf,
    /// The lifecycle event that was running, when the reference was authored
    /// inside a lifecycle stack. `None` for a non-lifecycle surface.
    pub event: Option<String>,
    /// Dotted property path naming the authored value, e.g.
    /// `"initialize[0].proxy"`.
    pub property: String,
    /// The reference exactly as authored, before any resolution.
    pub reference: String,
    /// Remediation naming the contract the reference violated.
    pub hint: String,
}

/// Heterogeneous lower-layer cause of a Markdown source-load failure.
///
/// Carried as the typed `#[source]` of [`CompositionError::MarkdownLoad`] so a
/// programmatic handler can recover the concrete lower-layer type via
/// [`std::error::Error::source`] instead of inspecting a flattened string.
#[derive(Error, Debug)]
pub enum MarkdownLoadCause {
    /// The file could not be read.
    #[error(transparent)]
    Read(#[from] std::io::Error),
    /// A non-frontmatter Markdown parse failure.
    ///
    /// Boxed to keep `MarkdownLoadCause` (and thus the `MarkdownLoad`
    /// `Err` variant) small — `MarkdownError` is the heavy member here,
    /// mirroring how `MarkdownError` itself boxes its own large children.
    #[error(transparent)]
    Parse(#[from] Box<MarkdownError>),
    /// A YAML load/convert failure (CLI sequence YAML path).
    #[error(transparent)]
    Yaml(#[from] biscuit_file::YamlError),
}

/// What a person calls the file a sequence error is about: the noun of the
/// construct that referenced it, or `file` while no caller has said.
fn source_noun(field: Option<super::sequence::model::ExecutableField>) -> &'static str {
    field.map_or("file", super::sequence::model::ExecutableField::noun)
}

/// The authored form a [`CompositionError::SequenceTaskOptionInvalid`] names.
fn task_form(executable: Option<super::sequence::model::ExecutableField>, inline: bool) -> String {
    use super::sequence::model::ExecutableField;
    match executable {
        None => "a step that runs the document body".into(),
        Some(ExecutableField::Sequence) if inline => "an inline `sequence: [ … ]` task".into(),
        Some(ExecutableField::Sequence) => "a `sequence:` reference task".into(),
        Some(field) => format!("a `{}:` task", field.key()),
    }
}

/// The operation a [`CompositionError::SequenceSourceParse`] failed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceParseStage {
    /// Assembling a Markdown frontmatter from the file's values.
    Frontmatter,
    /// Parsing YAML text.
    Yaml,
    /// Converting parsed YAML to the data model (a non-string key, a tag).
    YamlConversion,
    /// Parsing JSON or JSON5 text.
    Json5,
    /// The duplicate-key check of a JSON-family document.
    DuplicateKey,
    /// Parsing one JSONL/NDJSON record.
    JsonLine,
}

/// Why a named group could not be loaded from a catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupCatalogFailure {
    /// No group has the requested name.
    Missing,
    /// More than one group has the requested name.
    Duplicate,
    /// The matching entry is not a group object.
    NotObject,
}

/// What a `<file-ref> [-> offset] [::op(args)]` sequence source got wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSyntaxProblem {
    /// `->` with no offset path after it.
    OffsetWithoutPath,
    /// A suffix with no file reference before it.
    MissingReference,
    /// An operator not written `name(args)`.
    OperatorForm,
    /// An operator whose argument list never closes.
    UnclosedOperator {
        /// The operator as authored.
        operator: String,
    },
    /// A second `::operator` after the first.
    ExtraOperator,
    /// Text after the operator's closing `)`.
    TrailingText {
        /// The text as authored.
        text: String,
    },
}

impl SourceSyntaxProblem {
    /// The `sequence/not-allowed` reason token naming this problem.
    #[must_use]
    pub fn token(&self) -> &'static str {
        match self {
            Self::OffsetWithoutPath => "source_offset_without_path",
            Self::MissingReference => "source_missing_reference",
            Self::OperatorForm => "source_operator_form",
            Self::UnclosedOperator { .. } => "source_unclosed_operator",
            Self::ExtraOperator => "source_extra_operator",
            Self::TrailingText { .. } => "source_trailing_text",
        }
    }
}

impl std::fmt::Display for SourceSyntaxProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OffsetWithoutPath => f.write_str("`->` must be followed by a dot-notation offset path"),
            Self::MissingReference => f.write_str("missing the file reference before the suffix"),
            Self::OperatorForm => f.write_str("an operator must be written `name(args)`"),
            Self::UnclosedOperator { operator } => write!(f, "operator `{operator}` is missing its closing `)`"),
            Self::ExtraOperator => f.write_str("only one operator is allowed per reference"),
            Self::TrailingText { text } => write!(f, "unexpected trailing text after the operator: `{text}`"),
        }
    }
}

impl GroupCatalogFailure {
    pub(crate) fn phrase(self) -> &'static str {
        match self {
            Self::Missing => "is not defined",
            Self::Duplicate => "is defined more than once",
            Self::NotObject => "is not an object",
        }
    }
}

impl SourceParseStage {
    /// The failure in prose, after the file's name.
    #[must_use]
    pub fn phrase(self) -> &'static str {
        match self {
            Self::Frontmatter => "could not be read as frontmatter",
            Self::Yaml => "is not valid YAML",
            Self::YamlConversion => "could not be converted from YAML",
            Self::Json5 => "is not valid JSON",
            Self::DuplicateKey => "repeats a key",
            Self::JsonLine => "has a record that is not valid JSON",
        }
    }
}

/// Heterogeneous lower-layer cause of a sequence reference, read, or parse
/// failure.
///
/// Carried as the typed `#[source]` of
/// [`CompositionError::SequenceReferenceResolution`] and
/// [`CompositionError::SequenceSourceParse`] so a programmatic handler can
/// recover the concrete lower-layer type via [`std::error::Error::source`]
/// instead of inspecting a flattened string.
#[derive(Error, Debug)]
pub enum SequenceLoadCause {
    /// A file-reference resolution failure.
    #[error(transparent)]
    Reference(#[from] biscuit_file::FileReferenceError),
    /// A YAML load/convert failure.
    #[error(transparent)]
    Yaml(#[from] biscuit_file::YamlError),
    /// A JSON/JSON5 load/convert failure.
    #[error(transparent)]
    Json5(#[from] biscuit_file::Json5Error),
    /// A line-delimited (JSONL/NDJSON) entry failed to parse.
    ///
    /// The line number is the whole point of this arm: a bare `serde_json`
    /// error locates itself within the single line it was handed, which is
    /// useless for finding the offending record in the file.
    #[error("line {line}: {source}")]
    JsonLine {
        /// One-based line number within the file.
        line: usize,
        /// The underlying parse failure.
        #[source]
        source: serde_json::Error,
    },
    /// A JSON-family mapping repeats a key. JSON parsers keep the last value,
    /// which would silently discard authored configuration, so the file is
    /// rejected instead.
    #[error(
        "{}duplicate key `{key}` at `{path}`; each key may appear once per object",
        line.map(|line| format!("line {line}: ")).unwrap_or_default()
    )]
    DuplicateKey {
        /// The repeated key.
        key: String,
        /// The path of the object holding it (`<root>`, `sequence[1].group`).
        path: String,
        /// The one-based line of the JSONL/NDJSON record, when line-delimited.
        line: Option<usize>,
    },
    /// Building or running the step-state schema validator failed.
    ///
    /// Boxed to keep the enum small — `SchemaError` is by far its heaviest
    /// member.
    #[error(transparent)]
    Schema(#[from] Box<simplified_schema::SchemaError>),
    /// A generated step-state frontmatter could not be assembled for
    /// validation.
    #[error(transparent)]
    Frontmatter(#[from] Box<darkmatter::markdown::MarkdownError>),
    /// The file could not be read from disk.
    #[error(transparent)]
    Read(#[from] std::io::Error),
    /// The reference resolved but no file exists at the resolved path.
    /// `glob_hint` is the reference's literal-glob hint
    /// ([`ResolutionFailure::glob_hint`](biscuit_file::ResolutionFailure::glob_hint)).
    #[error("{}", darkmatter::markdown::errors::with_hint_line("file not found", *glob_hint))]
    NotFound {
        /// The literal-glob hint, when the reference's text looks like a glob.
        glob_hint: Option<&'static str>,
    },
    /// `~` expansion failed because no home directory is known.
    #[error("unable to resolve home directory")]
    HomeDir,
}

/// Which stage of a sequence-source expression failed.
///
/// The sequence source layer evaluates expressions at three sites (a
/// whole-value `{{ … }}` source, a `::template(expr)` operator, and a formal
/// document's `template:` values); all three share this cause so a handler can
/// recover the concrete Darkmatter error by downcasting once.
#[derive(Error, Debug)]
pub enum SequenceExpressionCause {
    /// The expression could not be parsed.
    #[error("{}", .0.cause)]
    Prepare(#[from] darkmatter::markdown::compose::expression::PreparationError),
    /// The expression parsed but could not be evaluated.
    ///
    /// Boxed to keep the enum small, matching [`LoopExpressionCause`].
    #[error(transparent)]
    Evaluate(#[from] Box<ExpressionError>),
    /// Interpolating a template string failed outside one expression.
    #[error(transparent)]
    Compose(Box<MarkdownError>),
}

/// Where a `$( … )` sequence source failed.
#[derive(Error, Debug)]
pub enum SequenceShellCause {
    /// The shell-approval gate failed for a reason outside the approval
    /// family ([`Self::Refused`]), such as invalid `permissions`.
    ///
    /// Carried unboxed on purpose: `as_diagnostic` cannot downcast through a
    /// `Box`, so boxing this would render an approval denial as a generic
    /// `Error:` line instead of its own diagnostic.
    #[error(transparent)]
    Approval(#[from] crate::harness::HarnessError),
    /// The shell-approval gate refused the command for a reason the approval
    /// family names: the user declined it, the built-in blacklist refuses
    /// it, or no handler could ask.
    ///
    /// `refusal` is the [`CompositionError::ShellCommandDenied`] or
    /// [`CompositionError::ShellApprovalUnavailable`] pre-flight raises for
    /// the same refusal, whose code and detail the wrapper carries
    /// (`composition.shell_approval` with `reason`); the message stays the
    /// gate's own.
    #[error("{harness}")]
    Refused {
        /// The approval family's typed refusal.
        refusal: Box<CompositionError>,
        /// What the approval gate reported.
        harness: crate::harness::HarnessError,
    },
    /// The approved command could not be spawned.
    #[error(transparent)]
    Spawn(#[from] std::io::Error),
    /// The command ran but reported failure.
    #[error("exited with {status}: {stderr}")]
    Exited {
        /// The rendered exit status.
        status: String,
        /// The command's trimmed stderr.
        stderr: String,
    },
    /// No approval-capable runner was available to expand the source.
    ///
    /// This arm genuinely has no lower cause: nothing was attempted.
    #[error("shell sequence sources are not available in this context")]
    Unavailable,
}

/// Heterogeneous lower-layer cause of a loop expression failure.
///
/// Carried as the typed `#[source]` of [`CompositionError::LoopExpressionInvalid`]
/// and [`CompositionError::LoopActionExpressionInvalid`]. Both variants can fail
/// at either of two stages against the same authored expression, and the stage
/// is what their `Display` prose turns on — so the cause carries it rather than
/// each variant re-declaring a discriminant beside its source.
///
/// Like [`MarkdownLoadCause`], the arms are `transparent`: they replace the
/// concrete error in the chain rather than adding a hop to it, so a handler
/// recovers the stage by downcasting to this enum and matching, not by walking
/// one level deeper.
#[derive(Error, Debug)]
pub enum LoopExpressionCause {
    /// The expression could not be parsed.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The expression parsed but could not be evaluated.
    ///
    /// Boxed to keep the enum small: `ExpressionError` is the heavy member,
    /// mirroring how `MarkdownError::Interpolation` boxes the same type.
    #[error(transparent)]
    Evaluate(#[from] Box<ExpressionError>),
}

/// Lower-layer cause of an `action_value_to_expr` failure; see
/// [`darkmatter::lifecycle::error::ActionExprError`].
pub use darkmatter::lifecycle::error::ActionExprError;

impl LoopExpressionCause {
    /// The failing stage, as the verb both loop variants' `Display` reads.
    pub fn stage(&self) -> &'static str {
        match self {
            LoopExpressionCause::Parse(_) => "parse",
            LoopExpressionCause::Evaluate(_) => "evaluate",
        }
    }

    /// The loop-action prose for `expression`, byte-identical to the two
    /// `format!` strings [`CompositionError::InvalidAction`] carried before the
    /// stage was typed — the text is a user-visible surface, and typing the
    /// error is not a licence to reword it.
    fn action_message(&self, expression: &str) -> String {
        match self {
            LoopExpressionCause::Parse(error) => {
                format!("invalid template `{{{{{expression}}}}}` in loop action: {error}")
            }
            LoopExpressionCause::Evaluate(error) => {
                format!("failed to evaluate template `{{{{{expression}}}}}`: {error}")
            }
        }
    }
}

/// A single required schema property that is missing from frontmatter.
///
/// Carries enough metadata to render an actionable error (declaration name,
/// type label, optional description) without holding a Darkmatter schema
/// reference. Constructed by the validation layer after consulting the
/// effective SimplifiedSchema.
#[derive(Debug, Clone, PartialEq)]
pub struct MissingProperty {
    /// Property name as it appears in the schema.
    pub name: String,
    /// Schema type label (e.g. `string`, `enum(a|b|c)`, `file`, `number`).
    /// `None` when the underlying schema is raw JSON Schema and no typed
    /// metadata is available.
    pub type_label: Option<String>,
    /// Optional description from the schema for the property.
    pub description: Option<String>,
    /// Interactive widget shape used by the CLI to drive a `biscuit-tui`
    /// prompt. `None` when the property has a shape that cannot be
    /// collected interactively (raw JSON Schema, property-level union,
    /// `object`, `any`, etc.).
    pub interactive_shape: Option<InteractiveShape>,
}

/// Widget mapping for interactively collecting a missing property value.
///
/// Produced by the validation layer from the property's
/// [`SimplifiedType`][simplified_schema::SimplifiedType] plus
/// any enum members. The CLI layer chooses the concrete `biscuit-tui`
/// widget from this enum.
#[derive(Debug, Clone, PartialEq)]
pub enum InteractiveShape {
    /// Plain text input (string, date, datetime, time, url, email).
    Text {
        /// Hint about the expected text format. Used for placeholder /
        /// help text only — Darkmatter handles validation post-submission.
        format: TextFormat,
        /// Optional minimum string length (Unicode code points) from the
        /// SimplifiedSchema `min` constraint.
        min_len: Option<usize>,
        /// Optional maximum string length (Unicode code points) from the
        /// SimplifiedSchema `max` constraint.
        max_len: Option<usize>,
    },
    /// Numeric input with parse-and-retry validation.
    Number {
        /// `true` when the property is constrained to integer values
        /// (via the SimplifiedSchema `integer` constraint).
        integer: bool,
        /// Optional inclusive minimum from the SimplifiedSchema `min`
        /// constraint.
        min: Option<f64>,
        /// Optional inclusive maximum from the SimplifiedSchema `max`
        /// constraint.
        max: Option<f64>,
    },
    /// Boolean on/off toggle (covers both `boolean` and `boolish`).
    Boolean,
    /// Single-choice enum from a fixed member list.
    EnumOne {
        /// Enum member names in declaration order.
        members: Vec<String>,
    },
    /// Multiple-choice enum from a fixed member list.
    EnumMany {
        /// Enum member names in declaration order.
        members: Vec<String>,
    },
    /// File reference chooser.
    File {
        /// `true` when the property is declared as `file[]`.
        is_array: bool,
        /// The property's `match(...)` groups as alternatives, read as for
        /// [`CompositionError::UnresolvedFileReference`]; one alternative
        /// holding every group, or empty for a bare `file`/`file[]` property
        /// (uses the default glob).
        alternatives: Vec<Vec<Vec<String>>>,
    },
}

/// Hint about the expected text format for a [`InteractiveShape::Text`]
/// prompt.
///
/// Used for placeholder text and help hints only — Darkmatter runs the
/// authoritative validation after the user submits a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFormat {
    /// Plain string with no special format.
    Plain,
    /// ISO-8601 date (`YYYY-MM-DD`).
    Date,
    /// ISO-8601 datetime.
    DateTime,
    /// Time-of-day with optional timezone.
    Time,
    /// Absolute URL.
    Url,
    /// Email address.
    Email,
    /// File reference (resolved via `biscuit-file::FileReference`).
    File,
}

impl TextFormat {
    /// One-line human-readable label for the format.
    pub fn label(self) -> &'static str {
        match self {
            TextFormat::Plain => "string",
            TextFormat::Date => "date (YYYY-MM-DD)",
            TextFormat::DateTime => "datetime (ISO-8601)",
            TextFormat::Time => "time",
            TextFormat::Url => "URL",
            TextFormat::Email => "email",
            TextFormat::File => "file path or reference",
        }
    }
}

/// Pipeline stage where a [`DroppedOptional`] was elided.
///
/// Schema validation runs in three places. Each stage surfaces dropped
/// optionals so the CLI can attribute the warning to its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DroppedOptionalStage {
    /// Dropped during pre-flight pre-validation against the raw
    /// frontmatter + setter overrides.
    PreValidation,
    /// Dropped during the prepare-time retry against the post-interpolation
    /// effective frontmatter (Darkmatter compose stage).
    Composition,
    /// Dropped during the post-shell-expansion re-validation against the
    /// final effective frontmatter.
    PostShellExpansion,
}

impl DroppedOptionalStage {
    /// Short human-readable label used in CLI warnings.
    pub fn label(self) -> &'static str {
        match self {
            DroppedOptionalStage::PreValidation => "pre-validation",
            DroppedOptionalStage::Composition => "composition",
            DroppedOptionalStage::PostShellExpansion => "post-shell expansion",
        }
    }
}

/// A schema-optional frontmatter property whose value failed validation
/// and was elided from the run.
///
/// Carries enough metadata for the CLI to render an actionable warning
/// to stderr so users notice when their supplied value silently dropped
/// out of the prompt context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedOptional {
    /// The top-level property the run discarded. A failure inside its value
    /// is named by `pointer`, never here: this is the drop's identity.
    pub property: String,
    /// Source of the invalid value: file frontmatter, setter override,
    /// or composed effective frontmatter.
    pub source: DroppedOptionalSource,
    /// Pipeline stage where the property was dropped.
    pub stage: DroppedOptionalStage,
    /// The validator's own words for the refusal, with nothing added.
    pub reason: String,
    /// Where the refused part lies when it is inside the property's value:
    /// the refused member (`/config/size`), or the undeclared, removed, or
    /// missing key itself (`/settings/keeep`). `None` when the value itself
    /// is refused.
    pub pointer: Option<String>,
    /// Every key of the value the schema does not declare or has removed,
    /// in the validator's order; `pointer` names the first.
    pub offending_properties: Vec<String>,
    /// The declared key an undeclared one most likely meant.
    pub suggestion: Option<String>,
    /// The schema author's `removed(…)` text for a removed key.
    pub replacement: Option<String>,
    /// Validator verdict retained independently of the rendered reason.
    pub code: simplified_schema::ValidationProblemCode,
    /// The SimplifiedSchema keyword that refused the value, when one did;
    /// the event sends it in place of `reason`.
    pub keyword: Option<Box<simplified_schema::KeywordFault>>,
    /// The typed reference failure when a file contract rejected the value.
    pub file_reference: Option<simplified_schema::FileReferenceDiagnostic>,
}

impl DroppedOptional {
    /// The warning a run prints for this drop, which a dry run reports as its
    /// warning row too.
    pub fn message(&self) -> String {
        format!(
            "dropped optional schema property `{property}` (from {source}, at {stage}): {pointer}{reason}",
            property = self.property,
            source = self.source.label(),
            stage = self.stage.label(),
            pointer = self.pointer.as_ref().map(|pointer| format!("{pointer}: ")).unwrap_or_default(),
            reason = self.reason,
        )
    }
}

/// Where the invalid value originated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DroppedOptionalSource {
    /// File-authored frontmatter value.
    Frontmatter,
    /// CLI `key=value` setter or `--set` JSON override.
    Override,
    /// Composed effective frontmatter (post template / shell expansion).
    Composed,
}

impl DroppedOptionalSource {
    /// Short human-readable label used in CLI warnings.
    pub fn label(self) -> &'static str {
        match self {
            DroppedOptionalSource::Frontmatter => "frontmatter",
            DroppedOptionalSource::Override => "override",
            DroppedOptionalSource::Composed => "composed",
        }
    }
}

/// Render a reference-cycle chain as `a.md → b.yaml → a.md`.
/// An `edit` failure's reason, naming the target only when the reason does
/// not already.
fn edit_failure_detail(error: &darkmatter::editor::EditError, target: &Path) -> String {
    let reason = error.to_string();
    let target = target.display().to_string();
    if reason.contains(&target) { reason } else { format!("{reason} ({target})") }
}

fn render_reference_chain(chain: &[PathBuf]) -> String {
    chain
        .iter()
        .map(|path| biscuit_file::to_forward_slash_string(path))
        .collect::<Vec<_>>()
        .join(" → ")
}

/// Render the "; catalog defines: …" tail of a catalog-lookup failure, or an
/// empty string when the catalog defines nothing to suggest.
fn render_available_groups(available: &[String]) -> String {
    if available.is_empty() {
        String::new()
    } else {
        format!("; catalog defines: {}", available.join(", "))
    }
}

fn format_missing_names(missing: &[MissingProperty]) -> String {
    missing
        .iter()
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Where a rejected task `timeout:` was authored, for
/// [`CompositionError::SequenceTaskTimeoutInvalid`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskTimeoutContext {
    /// A label locating the task.
    pub task: String,
    /// The authored value, rendered.
    pub raw: String,
}

/// Who owes the missing properties of one
/// [`CompositionError::SequenceMissingProperties`] entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequenceMissingSubject {
    /// A root step's prompt document.
    Step {
        /// 1-based step number.
        number: usize,
        /// Display name of the step.
        name: String,
    },
    /// A sequence document that owns a step list: the invoked root, or a
    /// whole document a `sequence:` references. It may have no steps at all,
    /// so it is never given a step number.
    Document {
        /// The container property path of the reference that reached it
        /// (`sequence[1].sequence`); empty for the invoked root.
        property: String,
    },
}

/// One owner's missing-property record for
/// [`CompositionError::SequenceMissingProperties`].
///
/// Carries the same fields as a single-document
/// [`CompositionError::MissingProperties`] so the CLI can render each report
/// without having to re-validate.
#[derive(Debug, Clone, PartialEq)]
pub struct SequenceMissingPropertiesEntry {
    /// The step or sequence document the properties are missing from.
    pub subject: SequenceMissingSubject,
    /// The file whose schema declared the missing properties.
    pub source_path: PathBuf,
    /// Missing properties in declaration order.
    pub missing: Vec<MissingProperty>,
    /// Frontmatter `description` value, if any.
    pub frontmatter_description: Option<String>,
    /// JSON pointer paths from Darkmatter's validation problems used
    /// when the document has raw JSON Schema and no typed metadata.
    pub pointer_paths: Vec<String>,
}

impl CompositionError {
    /// The remedy for [`CompositionError::SequenceInteractiveRejected`],
    /// which its block and the dry run's row both give: the key is refused
    /// under every flag, so it goes first.
    pub const SEQUENCE_INTERACTIVE_REMEDY: &'static str = "remove `interactive` from the sequence document; \
         then choose a session mode for one run with `--interactive` or `--no-interactive`, \
         or for one task with `interactive` in its prompt document or its `with:`";

    /// The remedy for [`CompositionError::ProviderTailMismatch`], which its
    /// block and the dry run's row both give.
    pub const PROVIDER_TAIL_REMEDY: &'static str = "pass the provider arguments after `--` to forward them as written";

    /// The typed `composition.model_required` refusal of `provider`, whose
    /// model variables would each supply a model; `provider_origin` is the
    /// document `agent` that chose it, when one did.
    #[must_use]
    pub fn model_required(provider: Provider, provider_origin: Option<SettingOrigin>) -> Self {
        CompositionError::ModelRequired {
            provider: provider.to_string(),
            env_vars: crate::provider::provider_info(provider).model_env_vars.iter().map(|var| (*var).to_string()).collect(),
            provider_origin: provider_origin.map(Box::new),
        }
    }

    /// The next step for a refusal a launch makes before it spawns the
    /// provider (`InlineInteractiveUnsupported`, `InteractiveTimeoutConflict`,
    /// `ProviderTailMismatch`, `ModelRequired`): what its block's hint says,
    /// and what the dry run's row for the same cause carries. `None` for any
    /// other error.
    #[must_use]
    pub fn launch_remedy(&self) -> Option<String> {
        // A session `-i` made interactive is changed by dropping the flag:
        // `interactive: false` does not outrank it.
        let non_interactive = |source: &SessionInteractivitySource| match source {
            SessionInteractivitySource::InteractiveFlag => "run it without `--interactive`",
            _ => "run it non-interactively (`--no-interactive`, or `interactive: false`)",
        };
        Some(match self.presented() {
            CompositionError::InlineInteractiveUnsupported { source_kind, .. } => {
                format!("{}, or choose another provider", non_interactive(source_kind))
            }
            CompositionError::InteractiveTimeoutConflict { source_kind, .. } => {
                format!("drop the timeout, or {}", non_interactive(source_kind))
            }
            CompositionError::ProviderTailMismatch(_) => Self::PROVIDER_TAIL_REMEDY.to_string(),
            CompositionError::ModelRequired { env_vars, .. } => {
                let variables = env_vars.iter().map(|var| format!("`{var}`")).collect::<Vec<_>>();
                if variables.is_empty() {
                    "pass `-m <model>`, or add `model:` to the prompt's frontmatter".to_string()
                } else {
                    format!("pass `-m <model>`, set {}, or add `model:` to the prompt's frontmatter", variables.join(" or "))
                }
            }
            _ => return None,
        })
    }
}

impl CompositionError {
    /// Preserve the executor's occurrence and the caller-proven phase on return.
    /// Phase scope is display evidence; native error text and public facts stay intact.
    pub fn from_lifecycle_error(signal: super::LifecycleSignal, info: &super::lifecycle_context::LifecycleErrorInfo) -> Self {
        let mut info = info.clone();
        let scope = format!("lifecycle {} failed", signal.property_name());
        let notes = if let Some(occurrence) = info.event.occurrence() {
            let mut evidence = occurrence.evidence().clone();
            if !evidence.notes.contains(&scope) { evidence.notes.push(scope); }
            let notes = evidence.notes.clone();
            info.event = occurrence.clone().with_evidence(evidence).into();
            notes
        } else { vec![scope] };
        let event = info.event.clone();
        let mut error = Self::LifecycleActionFailed { message: info.msg.clone(), cause: info.cause.clone(), info: Box::new(info) }
            .capture_user_event_from(event);
        if let Self::Captured { records, .. } = &mut error {
            for record in records {
                for note in &notes {
                    if !record.display.notes.contains(note) && !record.notes.contains(note) { record.display.notes.push(note.clone()); }
                }
                darkmatter::user_events::document::refresh(record);
            }
        }
        error
    }

    /// Retain one typed projection before sending this failure to several readers.
    pub fn capture_user_event(self) -> Self {
        if self.captured_records().is_some() || matches!(self, Self::CheckFailed { .. }) { return self; }
        let records = crate::composition::report_diagnostics::failure_diagnostics(&self, &crate::composition::report_diagnostics::ReportContext::default());
        Self::Captured { inner: Box::new(self), records }
    }

    /// Retain an executor's original occurrence while placing its report evidence.
    pub fn capture_user_event_from(self, event: darkmatter::user_events::catalog::EventAttachment) -> Self {
        let captured = self.capture_user_event();
        let Self::Captured { inner, mut records } = captured else { return captured };
        if event.occurrence().is_some() && let Some(record) = records.first_mut() {
            record.event = event;
            darkmatter::user_events::document::refresh(record);
        }
        Self::Captured { inner, records }
    }

    /// Ordered records retained through report-only wrappers.
    pub fn captured_records(&self) -> Option<&[darkmatter::findings::Diagnostic]> {
        match self {
            Self::Captured { records, .. } => Some(records),
            Self::WithFrontmatter { inner, .. } | Self::LifecycleEvaluationAlreadyEmitted { inner } => inner.captured_records(),
            Self::CheckFailed { cause, .. } => cause.captured_records(),
            _ => None,
        }
    }

    /// The error a display wrapper presents: through
    /// [`Self::WithFrontmatter`], [`Self::LifecycleEvaluationAlreadyEmitted`],
    /// and [`Self::CheckFailed`], which change how an error is shown but not
    /// what it is; any other error is itself.
    #[must_use]
    pub fn presented(&self) -> &Self {
        match self {
            Self::Captured { inner, .. } | Self::WithFrontmatter { inner, .. }
            | Self::LifecycleEvaluationAlreadyEmitted { inner }
            | Self::CheckFailed { cause: inner, .. } => inner.presented(),
            other => other,
        }
    }

    /// The typed `::toc-linking` failure a composition or its approval
    /// discovery met, looking through [`Self::presented`], a `::map`/
    /// `::filter` copy, and an inline prompt's flattened directive failure;
    /// `None` for any other error.
    #[must_use]
    pub fn toc_linking_failure(&self) -> Option<&darkmatter::markdown::compose::TocLinkingError> {
        fn within(error: &MarkdownError) -> Option<&darkmatter::markdown::compose::TocLinkingError> {
            match error {
                MarkdownError::TocLinking(toc) => Some(toc),
                MarkdownError::InIteration(failure) => within(&failure.error),
                _ => None,
            }
        }
        match self.presented() {
            Self::ComposeFailed(error) | Self::PreFlightDiscoveryFailed(error) => within(error),
            Self::InlinePromptDirectiveFailed { cause: Some(error), .. } => within(error),
            _ => None,
        }
    }

    /// An [`Self::InlinePromptDirectiveFailed`] keeping Darkmatter's typed
    /// `cause`; any other error is unchanged.
    #[must_use]
    pub(crate) fn with_directive_cause(mut self, error: MarkdownError) -> Self {
        if let Self::InlinePromptDirectiveFailed { cause, .. } = &mut self {
            *cause = Some(Box::new(error));
        }
        self
    }

    /// An [`Self::InlinePromptDirectiveFailed`] carrying `directive` as its
    /// typed facts unless it already holds some; any other error is unchanged.
    #[must_use]
    pub(crate) fn with_directive_facts(mut self, directive: Option<Box<serde_json::Map<String, serde_json::Value>>>) -> Self {
        if let Self::InlinePromptDirectiveFailed { facts, .. } = &mut self
            && facts.is_none()
        {
            *facts = directive;
        }
        self
    }

    /// The site of a `Sequence…` error, looking through its display wrappers
    /// ([`Self::presented`]); `None` for any other error.
    #[must_use]
    pub fn sequence_site(&self) -> Option<&SequenceSite> {
        match self.presented() {
            Self::SequenceInvalid { site, .. }
            | Self::SequenceSourceShape { site, .. }
            | Self::SequenceEmpty { site, .. }
            | Self::SequenceReferenceResolution { site, .. }
            | Self::SequenceSourceRead { site, .. }
            | Self::SequenceSourceParse { site, .. }
            | Self::SequenceExternalWrongType { site, .. }
            | Self::SequenceList { site, .. }
            | Self::SequenceStepNameMissing { site, .. }
            | Self::SequenceStepNameWrongType { site, .. }
            | Self::SequenceReservedTemplateKey { site, .. }
            | Self::SequenceExclusiveExecutable { site, .. }
            | Self::SequenceReservedStateKey { site, .. }
            | Self::SequenceTaskOptionInvalid { site, .. }
            | Self::SequenceOperationMismatch { site, .. }
            | Self::SequenceDefaultValuesInvalid { site, .. }
            | Self::SequenceTaskTargetInvalid { site, .. }
            | Self::SequenceSourceSyntax { site, .. }
            | Self::SequenceUnknownOperator { site, .. }
            | Self::SequenceOperatorArity { site, .. }
            | Self::SequenceOffsetMissing { site, .. }
            | Self::SequenceOffsetNotAList { site, .. }
            | Self::SequenceOffsetUnsupported { site, .. }
            | Self::SequenceOperatorItemNotObject { site, .. }
            | Self::SequenceOperatorMissingField { site, .. }
            | Self::SequenceOperatorEmptyName { site, .. }
            | Self::SequenceExpressionFailed { site, .. }
            | Self::SequenceShellFailed { site, .. }
            | Self::SequenceNullItem { site, .. }
            | Self::SequenceReferenceCycle { site, .. }
            | Self::SequenceReferenceInvalid { site, .. }
            | Self::SequenceNestedSequence { site, .. }
            | Self::SequenceUnsupportedConstruct { site, .. }
            | Self::SequenceUndefined { site, .. }
            | Self::MarkdownRowAction { site, .. }
            | Self::MarkdownSequenceWithoutAction { site, .. }
            | Self::ListNotRunnable { site, .. }
            | Self::SequenceTaskPromptLaunch { site, .. }
            | Self::SequenceStepNotExecutable { site, .. }
            | Self::SequenceGroupCatalogLookup { site, .. }
            | Self::SequenceGroupInvalid { site, .. }
            | Self::SequenceWriteBackCollision { site, .. }
            | Self::SequenceShellLateBinding { site, .. }
            | Self::SequenceShellTargetIdentity { site, .. }
            | Self::SequenceShellResolution { site, .. }
            | Self::SequenceShellLateValue { site, .. }
            | Self::SequenceShellApprovalChanged { site, .. }
            | Self::SequenceTaskTimeoutInvalid { site, .. }
            | Self::SequenceTaskShellExit { site, .. }
            | Self::SequenceTaskShellTimeout { site, .. }
            | Self::SequenceTaskShellRunaway { site, .. }
            | Self::SequenceTaskShellSpawn { site, .. }
            | Self::SequenceTaskShellWait { site, .. }
            | Self::SequenceTaskShellIsolation { site, .. }
            | Self::SequenceTaskPromptFailed { site, .. }
            | Self::SequenceTaskInvalidSideEffect { site, .. }
            | Self::SequenceTaskWithReserved { site, .. }
            | Self::SequenceTaskValueResolution { site, .. }
            | Self::SequenceTaskUnsupported { site, .. }
            | Self::SequenceMissingProperties { site, .. }
            | Self::SequenceTaskProviderSelection { site, .. }
            | Self::SequenceInteractiveRejected { site, .. }
            | Self::SequenceUnknownTaskField { site, .. } => Some(site),
            _ => None,
        }
    }

    fn sequence_site_mut(&mut self) -> Option<&mut SequenceSite> {
        match self {
            Self::SequenceInvalid { site, .. }
            | Self::SequenceSourceShape { site, .. }
            | Self::SequenceEmpty { site, .. }
            | Self::SequenceReferenceResolution { site, .. }
            | Self::SequenceSourceRead { site, .. }
            | Self::SequenceSourceParse { site, .. }
            | Self::SequenceExternalWrongType { site, .. }
            | Self::SequenceList { site, .. }
            | Self::SequenceStepNameMissing { site, .. }
            | Self::SequenceStepNameWrongType { site, .. }
            | Self::SequenceReservedTemplateKey { site, .. }
            | Self::SequenceExclusiveExecutable { site, .. }
            | Self::SequenceReservedStateKey { site, .. }
            | Self::SequenceTaskOptionInvalid { site, .. }
            | Self::SequenceOperationMismatch { site, .. }
            | Self::SequenceDefaultValuesInvalid { site, .. }
            | Self::SequenceTaskTargetInvalid { site, .. }
            | Self::SequenceSourceSyntax { site, .. }
            | Self::SequenceUnknownOperator { site, .. }
            | Self::SequenceOperatorArity { site, .. }
            | Self::SequenceOffsetMissing { site, .. }
            | Self::SequenceOffsetNotAList { site, .. }
            | Self::SequenceOffsetUnsupported { site, .. }
            | Self::SequenceOperatorItemNotObject { site, .. }
            | Self::SequenceOperatorMissingField { site, .. }
            | Self::SequenceOperatorEmptyName { site, .. }
            | Self::SequenceExpressionFailed { site, .. }
            | Self::SequenceShellFailed { site, .. }
            | Self::SequenceNullItem { site, .. }
            | Self::SequenceReferenceCycle { site, .. }
            | Self::SequenceReferenceInvalid { site, .. }
            | Self::SequenceNestedSequence { site, .. }
            | Self::SequenceUnsupportedConstruct { site, .. }
            | Self::SequenceUndefined { site, .. }
            | Self::MarkdownRowAction { site, .. }
            | Self::MarkdownSequenceWithoutAction { site, .. }
            | Self::ListNotRunnable { site, .. }
            | Self::SequenceTaskPromptLaunch { site, .. }
            | Self::SequenceStepNotExecutable { site, .. }
            | Self::SequenceGroupCatalogLookup { site, .. }
            | Self::SequenceGroupInvalid { site, .. }
            | Self::SequenceWriteBackCollision { site, .. }
            | Self::SequenceShellLateBinding { site, .. }
            | Self::SequenceShellTargetIdentity { site, .. }
            | Self::SequenceShellResolution { site, .. }
            | Self::SequenceShellLateValue { site, .. }
            | Self::SequenceShellApprovalChanged { site, .. }
            | Self::SequenceTaskTimeoutInvalid { site, .. }
            | Self::SequenceTaskShellExit { site, .. }
            | Self::SequenceTaskShellTimeout { site, .. }
            | Self::SequenceTaskShellRunaway { site, .. }
            | Self::SequenceTaskShellSpawn { site, .. }
            | Self::SequenceTaskShellWait { site, .. }
            | Self::SequenceTaskShellIsolation { site, .. }
            | Self::SequenceTaskPromptFailed { site, .. }
            | Self::SequenceTaskInvalidSideEffect { site, .. }
            | Self::SequenceTaskWithReserved { site, .. }
            | Self::SequenceTaskValueResolution { site, .. }
            | Self::SequenceTaskUnsupported { site, .. }
            | Self::SequenceMissingProperties { site, .. }
            | Self::SequenceTaskProviderSelection { site, .. }
            | Self::SequenceInteractiveRejected { site, .. }
            | Self::SequenceUnknownTaskField { site, .. } => Some(site),
            Self::Captured { inner, .. } | Self::WithFrontmatter { inner, .. } | Self::CheckFailed { cause: inner, .. } => inner.sequence_site_mut(),
            _ => None,
        }
    }

    /// The other authored location involved in a sequence refusal.
    pub fn sequence_related_site(&self) -> Option<&SequenceSite> {
        match self.presented() {
            Self::MarkdownRowAction { related, .. } | Self::ListNotRunnable { related, .. } => related.as_deref(),
            _ => None,
        }
    }

    /// Identifies one state finding independently of its rendered message or
    /// the report subject that encountered it.
    pub fn sequence_state_finding(&self) -> Option<SequenceStateFinding> {
        let (code, row, property) = match self.presented() {
            Self::MarkdownRowAction { row, property, .. } => ("composition.markdown_row_action", *row, Some(property.clone())),
            Self::MarkdownSequenceWithoutAction { .. } => ("composition.markdown_sequence_without_action", None, None),
            Self::ListNotRunnable { .. } => ("composition.list_not_runnable", None, None),
            _ => return None,
        };
        let without_task = |site: &SequenceSite| SequenceSite { task: None, ..site.clone() };
        Some(SequenceStateFinding {
            code,
            site: without_task(self.sequence_site()?),
            related: self.sequence_related_site().map(without_task),
            row,
            property,
        })
    }

    /// A [`Self::SequenceUndefined`] for the file run as a sequence.
    pub fn sequence_undefined(path: &Path) -> Self {
        Self::SequenceUndefined { path: path.to_path_buf(), site: Box::new(SequenceSite::at(path, "sequence")) }
    }

    /// A [`Self::SequenceInvalid`] breaking `fault`'s rule at `site`;
    /// `message` is its native `Display`.
    pub fn sequence_invalid(fault: Fault<SequenceRule>, message: impl Into<String>, site: SequenceSite) -> Self {
        Self::SequenceInvalid { message: message.into(), site: Box::new(site), fault }
    }

    /// Locate a `Sequence…` error raised by a layer that did not know where:
    /// fill its site's unknown parts with `property` of `file` and the task
    /// named `task` ([`SequenceSite::fill`]). A located site, and any other
    /// error, is returned unchanged, so the innermost caller that knows the
    /// site decides it.
    #[must_use]
    pub fn locate_sequence(mut self, file: &Path, property: &str, task: Option<&str>) -> Self {
        if let Some(site) = self.sequence_site_mut() {
            site.fill(file, property, task);
        }
        self
    }

    /// Name the construct that referenced the file a
    /// [`Self::SequenceSourceRead`] or [`Self::SequenceSourceParse`] is
    /// about, when the reading layer did not know it.
    #[must_use]
    pub fn referenced_as(mut self, referencing: super::sequence::model::ExecutableField) -> Self {
        if let Self::SequenceSourceRead { field, .. } | Self::SequenceSourceParse { field, .. } = &mut self
            && field.is_none()
        {
            *field = Some(referencing);
        }
        self
    }

    /// Why a dry run left a sequence-source expression without a value, when
    /// that is this failure: the expression called an effectful function or
    /// read a deferred value under the check's passive session. A check
    /// reports it as not checked, never as an error.
    #[must_use]
    pub fn deferral_reason(&self) -> Option<&darkmatter::markdown::compose::passive::DeferralReason> {
        match self {
            Self::SequenceExpressionFailed { source: SequenceExpressionCause::Evaluate(cause), .. } => {
                cause.unavailable_reason()
            }
            _ => None,
        }
    }
}

impl CompositionError {
    /// Preserve a shared resolver no-match as a structured composition error.
    ///
    /// For a direct magic (`@`) reference the resolving context's ordered
    /// search roots are recorded beside the probe record, so the
    /// human-readable miss report can list the directories an `@` reference
    /// searches instead of the joined candidate paths (R4 of
    /// 2026-09-23-local-before-home). The structured candidate list is kept
    /// unchanged for tools that inspect it.
    pub fn from_detailed_no_match(
        detailed: &biscuit_file::DetailedResolution,
        context: &biscuit_file::FileResolutionContext,
    ) -> Self {
        debug_assert!(matches!(
            detailed.outcome(),
            biscuit_file::DetailedOutcome::Failed(biscuit_file::ResolutionFailure::NoMatch)
        ));
        let mut resolution = ResolutionDetail::from_detailed(detailed);
        if detailed.class().kind == biscuit_file::FileReferenceKind::Magic {
            resolution = resolution.with_magic_search_roots(context.magic_search_roots());
        }
        Self::FileReferenceNoMatch {
            reference: detailed.raw().to_string(),
            resolution: Box::new(resolution),
            suggestions: Vec::new(),
        }
    }

    /// Attach the final ordered advisory paths to a structured no-match.
    pub fn with_file_reference_suggestions(mut self, paths: Vec<String>) -> Self {
        if let Self::FileReferenceNoMatch { suggestions, .. } = &mut self {
            *suggestions = paths
                .into_iter()
                .map(|path| biscuit_file::to_forward_slash_string(Path::new(&path)))
                .collect();
        }
        self
    }

    /// Darkmatter's shared record of the lifecycle call this error rejects,
    /// when it is a [`CompositionError::LifecycleCallRejected`]: the fields
    /// `md compose --output json` and DMLS report for the same call.
    pub fn lifecycle_call_diagnostic(&self) -> Option<&darkmatter::markdown::compose::expression::Diagnostic> {
        match self {
            Self::LifecycleCallRejected { diagnostic, .. } => Some(diagnostic),
            _ => None,
        }
    }

    /// The biscuit-file failure class of a prompt-argument reference that did
    /// not resolve, rendered as the block's `failure:` row.
    ///
    /// The autocomplete family is reached only after the argument matched no
    /// file (the picker is the recovery for a clean bare miss), so each of its
    /// variants is a `NoMatch` whatever the picker then did. Other variants
    /// carry no class here.
    pub fn resolution_failure(&self) -> Option<biscuit_file::ResolutionFailure> {
        use biscuit_file::ResolutionFailure;
        match self.presented() {
            Self::InvalidReference { source, .. } => Some(source.resolution_failure()),
            Self::FileNotFound(_)
            | Self::FileReferenceNoMatch { .. }
            | Self::AutocompleteNoMatches { .. }
            | Self::AutocompleteOverCap { .. }
            | Self::AutocompleteNotInteractive
            | Self::AutocompleteCancelled { .. } => Some(ResolutionFailure::NoMatch),
            _ => None,
        }
    }

    /// The literal-glob hint for a file-reference no-match whose authored
    /// text looks like a glob
    /// ([`ResolutionFailure::glob_hint`](biscuit_file::ResolutionFailure::glob_hint));
    /// `None` for every other error, including a no-match the picker reached.
    pub fn glob_hint(&self) -> Option<&'static str> {
        match self {
            Self::FileNotFound(reference) | Self::FileReferenceNoMatch { reference, .. } => {
                biscuit_file::ResolutionFailure::NoMatch.glob_hint(reference)
            }
            _ => None,
        }
    }

    /// Inspect the retained no-match evidence without coupling to rendering.
    pub fn file_reference_no_match(
        &self,
    ) -> Option<(&str, &ResolutionDetail, &[String])> {
        match self {
            Self::FileReferenceNoMatch {
                reference,
                resolution,
                suggestions,
            } => Some((reference, resolution, suggestions)),
            _ => None,
        }
    }

    /// The error Claudine reports for a lifecycle recovery `refusal` in
    /// `source_path`'s stack; `None` for an abort that needs facts a refusal
    /// does not carry (a proxy budget's chain, an evaluation error).
    pub fn from_lifecycle_refusal(
        refusal: &darkmatter::lifecycle::policy::Refusal,
        source_path: &std::path::Path,
    ) -> Option<Self> {
        use darkmatter::lifecycle::policy::Refusal;
        use darkmatter::lifecycle::runtime::LifecycleTransitionAbort;
        let source_path = source_path.to_path_buf();
        match refusal {
            Refusal::SetupRecoveryUnsupported { event, action } => Some(Self::LifecycleSetupPhaseRecoveryUnsupported {
                source_path,
                event: event.property_name().to_string(),
                action: action.name().to_string(),
            }),
            Refusal::Abort(LifecycleTransitionAbort::ResumeWithoutSession) => {
                Some(Self::LifecycleResumeWithoutSession { source_path })
            }
            Refusal::Abort(LifecycleTransitionAbort::DeferredExecutionUnsupported) => {
                Some(Self::LifecycleDeferNotImplemented { source_path })
            }
            Refusal::Abort(
                LifecycleTransitionAbort::ProxyBudgetExhausted | LifecycleTransitionAbort::EvaluationAfterFinalize,
            ) => None,
        }
    }

    /// Build a [`Self::LifecycleEvaluationError`] from the raised lifecycle
    /// error snapshot.
    ///
    /// `event` is the lifecycle event whose stack raised (e.g. `success`); the
    /// offending surface and message are lifted from `info` so a single
    /// snapshot constructed at the executor layer renders consistently
    /// regardless of which orchestrator caught it. The typed cause travels
    /// with it as this error's source.
    pub fn lifecycle_evaluation(
        event: impl Into<String>,
        source_path: impl Into<PathBuf>,
        info: &super::lifecycle_context::LifecycleErrorInfo,
    ) -> Self {
        let message = info
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.detail.get("message"))
            .and_then(Value::as_str)
            .unwrap_or(info.msg.as_str())
            .to_string();
        Self::LifecycleEvaluationError {
            source_path: source_path.into(),
            event: event.into(),
            surface: info.variant.clone(),
            message,
            property: info.property.clone(),
            reason: info.reason.clone(),
            cause: info.cause.clone(),
        }.capture_user_event_from(info.event.clone())
    }

    /// The typed lifecycle or sequence-task-value evaluation failure this
    /// error reports, seeing through the transparent render wrappers.
    ///
    /// Its [`source`](std::error::Error::source) is the original Darkmatter
    /// error, so a library caller can inspect it without parsing rendered
    /// text.
    pub fn lifecycle_cause(&self) -> Option<&super::lifecycle_context::LifecycleCause> {
        match self {
            Self::LifecycleEvaluationError { cause, .. }
            | Self::LifecycleWithEvaluationFailed { cause, .. } => cause.as_ref(),
            Self::SequenceTaskValueResolution { cause, .. } => Some(cause),
            Self::Captured { inner, .. } | Self::WithFrontmatter { inner, .. }
            | Self::LifecycleEvaluationAlreadyEmitted { inner }
            | Self::CheckFailed { cause: inner, .. } => inner.lifecycle_cause(),
            _ => None,
        }
    }

    /// Wrap a preflight failure with the passive check's `report`.
    ///
    /// A `cause` that already carries a report keeps it: the first report
    /// observed at the failure's boundary is the one rendered.
    pub fn check_failed(cause: Self, report: darkmatter::findings::FindingReport) -> Self {
        match cause {
            already @ Self::CheckFailed { .. } => already,
            cause => Self::CheckFailed { report: Box::new(report), cause: Box::new(cause.capture_user_event()) },
        }
    }

    /// The passive check's report, when this is a [`Self::CheckFailed`].
    pub fn check_report(&self) -> Option<&darkmatter::findings::FindingReport> {
        match self {
            Self::CheckFailed { report, .. } => Some(report),
            _ => None,
        }
    }

    /// The typed failure a [`Self::CheckFailed`] reports for; `self`
    /// otherwise.
    pub fn checked_cause(&self) -> &Self {
        match self {
            Self::Captured { inner, .. } => inner.checked_cause(),
            Self::CheckFailed { cause, .. } => cause.checked_cause(),
            other => other,
        }
    }

    /// Mark this evaluation error as already styled-emitted to stderr at its
    /// catch point (Decision #2).
    ///
    /// Wraps `self` in [`Self::LifecycleEvaluationAlreadyEmitted`] so the outer
    /// CLI renderer suppresses the duplicate styled block while preserving the
    /// non-zero exit. Idempotent: an already-marked error is returned as-is.
    /// `self` is expected to be a [`Self::LifecycleEvaluationError`]; any other
    /// variant is wrapped unchanged (suppression is keyed on the wrapper, not
    /// the inner shape).
    pub fn already_emitted(self) -> Self {
        if matches!(self, CompositionError::LifecycleEvaluationAlreadyEmitted { .. }) {
            return self;
        }
        CompositionError::LifecycleEvaluationAlreadyEmitted {
            inner: Box::new(self),
        }
    }

    /// Whether this error was already styled-emitted at its catch point, so the
    /// outer renderer must not re-render it.
    pub fn is_already_emitted(&self) -> bool {
        match self {
            Self::LifecycleEvaluationAlreadyEmitted { .. } => true,
            Self::Captured { inner, .. } => inner.is_already_emitted(),
            _ => false,
        }
    }

    /// Attach a captured frontmatter excerpt to a frontmatter-rooted error.
    ///
    /// Called at the render boundary — after all control-flow `match`es on the
    /// unwrapped variant — so the wrapper never interferes with upstream
    /// decision-making. For errors that do not relate to frontmatter, when
    /// `source` has no parseable frontmatter block, or when nothing the error
    /// names can be located in it, the error is returned unchanged.
    /// Idempotent: an already-wrapped error is returned as-is.
    pub fn enrich_frontmatter(
        self,
        source: &ResolvedCompositionSource,
        stderr_is_tty: bool,
    ) -> Self {
        self.enrich_supplied_frontmatter_from_source(source, &Default::default(), stderr_is_tty)
    }

    /// Attach retained authored lines with their document identity, excluding
    /// properties displaced by the run. Raw-text capture cannot prove which
    /// document owns a line; use this form once the source has loaded.
    pub fn enrich_supplied_frontmatter_from_source(
        self,
        source: &ResolvedCompositionSource,
        supplied: &std::collections::BTreeSet<String>,
        stderr_is_tty: bool,
    ) -> Self {
        if matches!(self, Self::WithFrontmatter { .. }) { return self; }
        // A lifecycle call is located only in the text of the file that wrote
        // it; another file can write the same property.
        if let Self::LifecycleCall(failure) = self.presented()
            && failure.source_path != source.resolved_path
        {
            return self;
        }
        match self.enrich_supplied_frontmatter(&source.original_text, supplied, stderr_is_tty) {
            Self::WithFrontmatter { inner, excerpt } => Self::WithFrontmatter {
                inner, excerpt: excerpt.in_document(&source.resolved_path),
            },
            other => other,
        }
    }

    /// [`Self::enrich_frontmatter_text`] where `source_text` is the text of
    /// `document`: a Markdown document, or a whole YAML or JSON file. The
    /// excerpt names that file, so a report locates the failure there even
    /// when it reports on another document.
    #[must_use]
    pub(crate) fn enrich_document_text(self, source_text: &str, document: &Path, stderr_is_tty: bool) -> Self {
        match self.enrich_frontmatter_text(source_text, stderr_is_tty) {
            Self::WithFrontmatter { inner, excerpt } => Self::WithFrontmatter { inner, excerpt: excerpt.in_document(document) },
            other => other,
        }
    }

    /// Attach the authored site of a refused sequence `loop:` from the text
    /// `source` already holds, so the real run names the token the dry run
    /// names: the key of a `loop` with no condition and of an unknown key,
    /// else the value of the property the refusal is about.
    ///
    /// Unchanged for any other failure, for a `loop` in another file, for a
    /// property under a `supplied` top-level key (a setter's value has no
    /// site in the document), and for a property the text does not write.
    #[must_use]
    pub fn locate_loop_refusal(
        self,
        source: &ResolvedCompositionSource,
        supplied: &std::collections::BTreeSet<String>,
        stderr_is_tty: bool,
    ) -> Self {
        if self.frontmatter_excerpt().is_some() {
            return self;
        }
        let Self::LoopInvalid { source_path, property, fault, .. } = self.presented() else {
            return self;
        };
        if source_path != &source.resolved_path || supplied.contains(top_level_key(property)) {
            return self;
        }
        let at_key = matches!(fault.rule, LoopRule::ConditionMissing | LoopRule::UnknownKey);
        match FrontmatterExcerpt::capture_token(&source.original_text, source_path, property, at_key, stderr_is_tty) {
            Some(excerpt) => Self::WithFrontmatter { inner: Box::new(self), excerpt },
            None => self,
        }
    }

    /// Retain the authored token of a sequence refusal that stops the real
    /// run before any report locates it, from the text `source` already
    /// holds, so the run shows what the dry run shows: the line at the
    /// position its raising layer proved, else the value of the property
    /// the refusal names, or that key when the key itself is refused.
    ///
    /// A lifecycle call failure in the events of a sequence or group the
    /// document writes is located at its action's property, with a caret
    /// inside the call scalar where the text proves one.
    ///
    /// Unchanged for any other failure, for a site in another file, for an
    /// unpositioned property under a `supplied` top-level key, and for a
    /// position or property the text does not hold.
    #[must_use]
    pub fn locate_sequence_refusal(
        mut self,
        source: &ResolvedCompositionSource,
        supplied: &std::collections::BTreeSet<String>,
        stderr_is_tty: bool,
    ) -> Self {
        use darkmatter::user_events::source::{CapturedSite, authored_path};

        if self.frontmatter_excerpt().is_some() {
            return self;
        }
        let presented = self.presented();
        // A lifecycle call in a sequence's or group's events: its action's
        // property, with the caret its scalar proves.
        if let Self::LifecycleCall(failure) = presented {
            if failure.source_path != source.resolved_path || supplied.contains(top_level_key(&failure.property)) {
                return self;
            }
            return self.enrich_document_text(&source.original_text, &source.resolved_path, stderr_is_tty);
        }
        let (file, property, position) = match presented {
            Self::WhenMisplaced { source_path, property, .. }
            | Self::SequenceDeclarationMisplaced { source_path, property, .. }
            | Self::LifecycleStackInvalidShape { source_path, property, .. }
            | Self::TaskWhenInvalid { source_path, property, .. }
            | Self::SequenceDeclarationShape { source_path, property, .. }
            | Self::SequenceDeclarationLoad { source_path, property, .. } => (source_path, Some(property.as_str()), None),
            _ => match self.sequence_site() {
                Some(SequenceSite { file: Some(file), property, position, captured: None, .. }) => (file, property.as_deref(), *position),
                _ => return self,
            },
        };
        if file != &source.resolved_path {
            return self;
        }
        let text = source.original_text.as_str();
        if let Some((line, column)) = position {
            let named = Some(file.clone());
            let captured = text_offset(text, line, column).and_then(|offset| {
                let shared = std::sync::Arc::from(text);
                let site = if super::sequence::data::is_markdown(file) {
                    CapturedSite::authored_text(named.clone(), shared, offset..offset)
                } else {
                    CapturedSite::data_text(named.clone(), shared, offset..offset)
                };
                Some(darkmatter::findings::DiagnosticExcerpt::at_offset(named, text, offset, line, column)?.with_site(site))
            });
            if let Some(site) = self.sequence_site_mut() {
                site.captured = captured.map(Box::new);
            }
            return self;
        }
        let Some(property) = property.filter(|property| !supplied.contains(top_level_key(property))) else {
            return self;
        };
        // A reserved key is refused by name, and may hold a dot the
        // property path would split.
        let reserved = match presented {
            Self::SequenceTaskWithReserved { key, .. } | Self::SequenceDefaultValuesInvalid { key: Some(key), .. } => {
                property.strip_suffix(key.as_str()).and_then(|owner| owner.strip_suffix('.')).map(|owner| (owner, key))
            }
            _ => None,
        };
        let at_key = reserved.is_some()
            || matches!(presented, Self::WhenMisplaced { .. } | Self::SequenceDeclarationMisplaced { .. } | Self::SequenceInteractiveRejected { .. });
        let path = match reserved {
            Some((owner, key)) => authored_path(owner).and_then(|owner| {
                simplified_schema::PropertyPath::from_segments(owner.segments().iter().cloned().chain([key.clone()])).ok()
            }),
            None => authored_path(property),
        };
        let excerpt = path.and_then(|path| FrontmatterExcerpt::capture_token_at(text, file, &path, at_key, stderr_is_tty));
        match excerpt {
            Some(excerpt) => Self::WithFrontmatter { inner: Box::new(self), excerpt },
            None => self,
        }
    }

    /// Retain where `text`, the site file's own text, writes the refused
    /// task duration at `property`, so the run shows the value and a
    /// handler reads its position.
    ///
    /// Unchanged for any other failure, for a site already placed, and
    /// unless `text` writes the refused string as that property's value: a
    /// duration an expression or a template supplied has no site in the
    /// file.
    #[must_use]
    pub(crate) fn locate_task_timeout(mut self, text: &str, property: &str) -> Self {
        let Self::SequenceTaskTimeoutInvalid { context, site, .. } = &mut self else {
            return self;
        };
        let (Some(file), None, None) = (site.file.clone(), site.position, &site.captured) else {
            return self;
        };
        let token = FrontmatterExcerpt::capture_token(text, &file, property, false, false);
        if let Some(written) = token.as_ref().and_then(FrontmatterExcerpt::captured)
            && let Some(caret) = written.caret()
            && let Some(value) = written.source().get(caret..)
            && value.strip_prefix(['"', '\'']).unwrap_or(value).starts_with(context.raw.as_str())
            && let Some((line, column)) = biscuit_file::source_position(written.source(), caret)
        {
            site.position = Some((line, column));
            site.captured = darkmatter::findings::DiagnosticExcerpt::at_offset(Some(file), written.source(), caret, line, column)
                .map(|excerpt| Box::new(excerpt.with_site(Some(written.as_ref().clone()))));
        }
        self
    }

    /// Retain the authored site of a retired read from the text `source`
    /// already holds: the line at the position its producer counted in that
    /// file, else the value of the property it names, whose position this
    /// proves.
    ///
    /// Unchanged for any other failure, for a read in another file, for a
    /// property under a `supplied` top-level key, and for a position or
    /// property the text does not hold.
    #[must_use]
    pub fn locate_removed_read(mut self, source: &ResolvedCompositionSource, supplied: &std::collections::BTreeSet<String>) -> Self {
        use darkmatter::findings::DiagnosticExcerpt;

        let Self::RemovedGrammar { site: Some(site), .. } = &mut self else {
            return self;
        };
        if site.file.as_deref() != Some(source.resolved_path.as_path()) || site.captured.is_some() || !holds_loaded_text(source) {
            return self;
        }
        let text = source.original_text.as_str();
        match (site.position, &site.property) {
            (Some((line, column)), _) => {
                // The producer counted the line in the parsed body; the
                // text proves it only while it still holds that line.
                let read = line.checked_sub(1 + source.markdown.frontmatter_line_count()).and_then(|index| source.markdown.content().lines().nth(index));
                let offset = text_offset(text, line, column).filter(|_| read.is_some() && read == text.lines().nth(line - 1));
                site.captured = offset
                    .and_then(|offset| DiagnosticExcerpt::anchored(site.file.clone(), &std::sync::Arc::from(text), offset..offset, line, column))
                    .map(Box::new);
            }
            (None, Some(property)) if !supplied.contains(top_level_key(property)) => {
                let token = FrontmatterExcerpt::capture_token(text, &source.resolved_path, property, false, false);
                if let Some(written) = token.as_ref().and_then(FrontmatterExcerpt::captured)
                    && let Some(caret) = written.caret()
                    && let Some((line, column)) = biscuit_file::source_position(written.source(), caret)
                {
                    site.position = Some((line, column));
                    site.captured = DiagnosticExcerpt::at_offset(site.file.clone(), written.source(), caret, line, column)
                        .map(|excerpt| Box::new(excerpt.with_site(Some(written.as_ref().clone()))));
                }
            }
            _ => {}
        }
        self
    }

    /// Attach the authored property of a frontmatter command the built-in
    /// list refused, that nothing could approve, or that the user declined,
    /// from the text `source` already holds, so the real run shows the
    /// property the dry run shows.
    ///
    /// Unchanged for any other failure, for a command whose opener discovery
    /// placed, for a command in another file, for a property under a
    /// `supplied` top-level key, and for a property the text does not write.
    #[must_use]
    pub fn locate_refused_command(self, source: &ResolvedCompositionSource, supplied: &std::collections::BTreeSet<String>) -> Self {
        if self.frontmatter_excerpt().is_some() {
            return self;
        }
        let (Self::ShellApprovalUnavailable { source_file, property: Some(property), authored: None, .. }
        | Self::ShellCommandDenied { source_file, property: Some(property), authored: None, .. }) = self.presented()
        else {
            return self;
        };
        if source_file != &source.resolved_path || supplied.contains(top_level_key(property)) || !holds_loaded_text(source) {
            return self;
        }
        // The refusal's entry places the site itself; the TTY-gated
        // appendix is never drawn for it.
        match FrontmatterExcerpt::capture(&source.original_text, property, false) {
            Some(excerpt) => Self::WithFrontmatter { inner: Box::new(self), excerpt: excerpt.in_document(&source.resolved_path) },
            None => self,
        }
    }

    /// Attach a captured frontmatter excerpt from raw source text.
    ///
    /// This is used for source-load failures where parsing failed before a
    /// [`ResolvedCompositionSource`] could be built.
    pub fn enrich_frontmatter_text(self, source_text: &str, stderr_is_tty: bool) -> Self {
        self.enrich_supplied_frontmatter(source_text, &Default::default(), stderr_is_tty)
    }

    /// [`Self::enrich_frontmatter_text`] for a failure judged on values the
    /// run layered over the document. `supplied` names the top-level keys a
    /// caller setter, a task's `with:`, a `proxy.with:`, or a lifecycle
    /// `set` won: the document's line for one holds the value it displaced,
    /// so no excerpt is focused on such a property, its `$schema`
    /// declaration included (the surrounding context would show that line).
    pub fn enrich_supplied_frontmatter(
        self,
        source_text: &str,
        supplied: &std::collections::BTreeSet<String>,
        stderr_is_tty: bool,
    ) -> Self {
        if matches!(self, CompositionError::WithFrontmatter { .. }) {
            return self;
        }
        let Some(spec) = self.frontmatter_block_spec() else {
            return self;
        };
        let authored = |property: &str| !supplied.contains(top_level_key(property));
        let excerpt = match spec {
            FrontmatterHighlight::Line(line) => {
                FrontmatterExcerpt::capture_line(source_text, line, stderr_is_tty)
            }
            FrontmatterHighlight::Property(property) => authored(&property)
                .then(|| FrontmatterExcerpt::capture(source_text, &property, stderr_is_tty))
                .flatten(),
            FrontmatterHighlight::Call(failure) => authored(&failure.property)
                .then(|| FrontmatterExcerpt::capture_call(source_text, &failure, stderr_is_tty))
                .flatten(),
            // The document's line for a supplied anchor holds the value the
            // run displaced, so the failure has no site in this document.
            FrontmatterHighlight::Properties { properties, anchor } => authored(&anchor)
                .then(|| {
                    let properties: Vec<_> = properties.into_iter().filter(|property| authored(property)).collect();
                    FrontmatterExcerpt::capture_properties(source_text, &properties, stderr_is_tty)
                })
                .flatten()
                .map(|excerpt| excerpt.anchored_at(&anchor)),
            FrontmatterHighlight::SchemaProperties(properties) => {
                let properties: Vec<_> = properties.into_iter().filter(|property| authored(property)).collect();
                if let Self::SchemaValidation { violations, .. } = self.presented() {
                    FrontmatterExcerpt::capture_validation_properties(source_text, &properties, violations, supplied, stderr_is_tty)
                } else {
                    let excerpt = FrontmatterExcerpt::capture_schema_properties(source_text, &properties, stderr_is_tty);
                    // A failure about one property is anchored at it; several
                    // missing inputs each read their own site.
                    match properties.as_slice() {
                        [property] => excerpt.map(|excerpt| excerpt.anchored_at(property)),
                        _ => excerpt,
                    }
                }
            }
            FrontmatterHighlight::SchemaSpan {
                property,
                span_start,
            } => authored("$schema")
                .then(|| {
                    FrontmatterExcerpt::capture_schema_span(source_text, property.as_deref(), span_start, stderr_is_tty)
                })
                .flatten(),
        };
        match excerpt {
            Some(excerpt) => CompositionError::WithFrontmatter {
                inner: Box::new(self),
                excerpt,
            },
            None => self,
        }
    }

    /// The captured frontmatter excerpt, when this is a wrapped error.
    pub fn frontmatter_excerpt(&self) -> Option<&FrontmatterExcerpt> {
        match self {
            CompositionError::Captured { inner, .. } => inner.frontmatter_excerpt(),
            CompositionError::WithFrontmatter { excerpt, .. } => Some(excerpt),
            CompositionError::CheckFailed { cause, .. } => cause.frontmatter_excerpt(),
            _ => None,
        }
    }

    /// How a frontmatter-rooted error should be excerpted.
    fn frontmatter_block_spec(&self) -> Option<FrontmatterHighlight> {
        match self {
            Self::Captured { inner, .. } => inner.frontmatter_block_spec(),
            CompositionError::FrontmatterParse(md_err) => match md_err {
                MarkdownError::FrontmatterFenceMismatch { line, .. } => {
                    Some(FrontmatterHighlight::Line(*line))
                }
                // The YAML parser numbers lines within the block's interior;
                // the opening `---` is source line 1.
                MarkdownError::FrontmatterParse { source, .. } => source
                    .location()
                    .map(|location| FrontmatterHighlight::Line(location.line() + 1)),
                _ => None,
            },
            CompositionError::LifecycleNestedSpanInLiteral { property, .. }
            | CompositionError::LifecycleCallRejected { property, .. }
            | CompositionError::LifecycleInvalid { property, .. }
            | CompositionError::LifecycleStackInvalidShape { property, .. }
            | CompositionError::LifecycleWhenExpressionInvalid { property, .. }
            | CompositionError::LifecycleActionInvalidShortForm { property, .. }
            | CompositionError::LifecycleActionInvalidLongForm { property, .. }
            | CompositionError::LifecycleUnknownVerb { property, .. }
            | CompositionError::LifecycleObjectDataThroughInterpolationPositional { property, .. }
            | CompositionError::LifecycleObjectDataThroughInterpolationParameter { property, .. }
            | CompositionError::LifecycleWrongArity { property, .. }
            | CompositionError::LifecycleActionPlacement { property, .. }
            | CompositionError::LifecycleMultipleLifecycleActions { property, .. }
            | CompositionError::LifecycleActionOrder { property, .. }
            | CompositionError::LifecycleInvalidArgs { property, .. }
            | CompositionError::LifecycleInvalidDuration { property, .. }
            | CompositionError::LifecycleErrNotAvailable { property, .. }
            | CompositionError::LifecycleWithUnsupported { property, .. }
            // The target failed, but the `proxy` that named it is the line the
            // user can act on — and the only one in a document they authored.
            | CompositionError::LifecycleProxyTargetBootstrapFailed { property, .. }
            | CompositionError::LifecycleProxyWithoutOwningCoordinator { property, .. }
            | CompositionError::LifecycleTransitionUnownedAtStage { property, .. } => {
                Some(FrontmatterHighlight::Property(property.clone()))
            }
            CompositionError::LifecycleRenamedEvent { authored, .. } => {
                Some(FrontmatterHighlight::Property(authored.clone()))
            }
            CompositionError::LifecycleCall(failure) => Some(FrontmatterHighlight::Call(failure.clone())),
            CompositionError::LifecycleEvaluationError {
                property: Some(property),
                ..
            } => Some(FrontmatterHighlight::Property(property.clone())),
            CompositionError::InvalidFileReference { context, .. } => {
                Some(FrontmatterHighlight::Property(context.property.clone()))
            }
            // The `with`-rooted family names the deepest representable path;
            // the excerpt renderer walks back to the most specific line it can
            // locate.
            CompositionError::LifecycleWithNotMapping { property, path, .. }
            | CompositionError::LifecycleWithWholeMapping { property, path, .. }
            | CompositionError::LifecycleWithDynamicKey { property, path, .. }
            | CompositionError::LifecycleWithEvaluationFailed { property, path, .. } => {
                Some(FrontmatterHighlight::Property(with_property_path(property, path)))
            }
            CompositionError::LifecycleSetPositionalRemoved { property, path, .. }
            | CompositionError::LifecycleSetNotMapping { property, path, .. }
            | CompositionError::LifecycleSetInvalidKey { property, path, .. } => {
                Some(FrontmatterHighlight::Property(format!("{property}.{path}")))
            }
            CompositionError::LifecycleSayConflict(property)
            | CompositionError::LifecycleUnknownEffect(property, _) => {
                Some(FrontmatterHighlight::Property(property.clone()))
            }
            CompositionError::RemovedValidationKey { key, .. } => {
                Some(FrontmatterHighlight::Property(key.clone()))
            }
            CompositionError::RemovedGrammar { path, .. } => {
                Some(FrontmatterHighlight::Property(path.clone()))
            }
            CompositionError::LoopInvalid { property, .. }
            | CompositionError::LoopMaxTemplateInvalid { property, .. }
            | CompositionError::LoopRateLimitPolicyNotAccepted { property, .. } => {
                Some(FrontmatterHighlight::Property(property.clone()))
            }
            CompositionError::PromptPropertyMissing
            | CompositionError::PromptPropertyWrongType(_) => {
                Some(FrontmatterHighlight::Property("prompt".to_string()))
            }
            CompositionError::AgentHintWrongType(_)
            | CompositionError::AgentResolutionFailed { .. } => {
                Some(FrontmatterHighlight::Property("agent".to_string()))
            }
            CompositionError::ModelHintWrongType(_) => {
                Some(FrontmatterHighlight::Property("model".to_string()))
            }
            CompositionError::YoloHintWrongType(_) => {
                Some(FrontmatterHighlight::Property("yolo".to_string()))
            }
            CompositionError::InteractiveHintWrongType(_) => {
                Some(FrontmatterHighlight::Property("interactive".to_string()))
            }
            CompositionError::SchemaLoad { .. } | CompositionError::SchemaSlotFailed { .. } => {
                Some(FrontmatterHighlight::Property("$schema".to_string()))
            }
            CompositionError::SchemaParse {
                property, span, ..
            } => match span {
                // A grammar `span` lets the excerpt land on the exact line of a
                // multi-line schema value; the property name scopes it to the
                // right `$schema.<prop>` entry (or the `$schema` parent when the
                // failure is structural and carries no real property name).
                Some(range) => Some(FrontmatterHighlight::SchemaSpan {
                    property: property
                        .as_deref()
                        .map(|prop| format!("$schema.{prop}")),
                    span_start: range.start,
                }),
                // Convert / shape failures carry no span; highlight the property
                // line when named, else the `$schema` parent.
                None => match property {
                    Some(prop) => Some(FrontmatterHighlight::Property(format!("$schema.{prop}"))),
                    None => Some(FrontmatterHighlight::Property("$schema".to_string())),
                },
            },
            CompositionError::InlineHashMalformed(_) => {
                Some(FrontmatterHighlight::Property("hash".to_string()))
            }
            // A refused baseline names a property only when its stored hash was
            // the problem; an indentation or shape refusal has no single line.
            CompositionError::InlineBaselineUnstampable { source, .. } => match source.as_ref() {
                MarkdownError::MalformedStoredHash { property, .. } => {
                    Some(FrontmatterHighlight::Property(property.clone()))
                }
                _ => None,
            },
            CompositionError::UnsupportedInteractiveSchema { property, .. } => {
                Some(FrontmatterHighlight::SchemaProperties(vec![property.clone()]))
            }
            // The property is absent at completion, so its declaration (the
            // supporting alternative's, or the `$schema` reference to the
            // file declaring it) is the site; another layer's has none here.
            CompositionError::RequiredProperty { finding, .. } => {
                finding.declaration.as_ref().map(|site| FrontmatterHighlight::Property(site.dotted()))
            }
            // A missing property is absent from the frontmatter by definition,
            // so its `$schema` declaration is what can be shown.
            CompositionError::MissingProperties {
                missing,
                pointer_paths,
                ..
            } => Some(FrontmatterHighlight::SchemaProperties(
                missing
                    .iter()
                    .map(|property| property.name.clone())
                    .chain(pointer_paths.iter().map(|pointer| pointer_to_dotted(pointer)))
                    .collect(),
            )),
            CompositionError::SchemaValidation { problems, violations, .. } => {
                // `problems` holds each violation's path, which for an
                // undeclared or removed key names the object that owns it.
                let pointers = if violations.is_empty() { problems.clone() } else { violations.iter().map(offending_pointer).collect() };
                Some(FrontmatterHighlight::SchemaProperties(
                    pointers.iter().map(|pointer| pointer_to_dotted(pointer)).collect(),
                ))
            }
            CompositionError::UnresolvedFileReference { property, .. } => {
                Some(FrontmatterHighlight::SchemaProperties(vec![property.clone()]))
            }
            // A whole-value frontmatter interpolation failure names its receiving
            // key. Body interpolation (key `None`) and every other compose
            // failure point into the body, so they get no excerpt.
            CompositionError::ComposeFailed(MarkdownError::Interpolation {
                key: Some(key),
                ..
            }) => Some(FrontmatterHighlight::Property(key.clone())),
            // Both keys are authored whenever this error fires; `sequence`
            // is the one that makes the document a sequence.
            CompositionError::InlineComposeSequenceMismatch { .. } => Some(FrontmatterHighlight::Properties {
                properties: vec!["prompt".to_string(), "sequence".to_string()],
                anchor: "sequence".to_string(),
            }),
            CompositionError::ShellExpansionFailed { error, .. } => match error.origin() {
                Some(ShellCommandOrigin::Frontmatter { key, .. }) => {
                    Some(FrontmatterHighlight::Property(key.clone()))
                }
                _ => None,
            },
            CompositionError::InlinePromptDirectiveFailed { property, .. } => {
                Some(FrontmatterHighlight::Property(property.clone()))
            }
            _ => None,
        }
    }
}

pub use darkmatter::lifecycle::LifecycleEvaluationReason;

/// The top-level frontmatter key a dotted property path (`a.b[0]`) is under.
/// Whether `source`'s text is the text its document was loaded from, and
/// not a serialization of a document a stage has since rebuilt: only the
/// loaded text proves where a property was written.
fn holds_loaded_text(source: &ResolvedCompositionSource) -> bool {
    source.markdown.loaded_text().is_none_or(|loaded| loaded == source.original_text)
}

/// The byte of `text` at one-based `line` and character `column`; `None`
/// when the text has no such position.
fn text_offset(text: &str, line: usize, column: usize) -> Option<usize> {
    let start: usize = text.split_inclusive('\n').take(line.checked_sub(1)?).map(str::len).sum();
    let written = text.get(start..)?.lines().next()?;
    let caret = written.char_indices().map(|(byte, _)| byte).chain([written.len()]).nth(column.checked_sub(1)?)?;
    Some(start + caret)
}

fn top_level_key(property: &str) -> &str {
    property.split(['.', '[']).next().unwrap_or(property)
}

/// What a frontmatter-rooted error's excerpt should focus on.
///
/// An error whose focus cannot be located in the document gets no excerpt.
enum FrontmatterHighlight {
    /// A dotted frontmatter property key.
    Property(String),
    /// Several dotted frontmatter property keys, shown together; `anchor`
    /// is the one the failure is located at.
    Properties { properties: Vec<String>, anchor: String },
    /// Properties a schema problem names: each at its frontmatter key, when
    /// the document sets one, and at its `$schema` declaration (in every arm
    /// of a union).
    SchemaProperties(Vec<String>),
    /// A lifecycle call scalar: its action's property, with a caret at the
    /// failure's span when the scalar proves it.
    Call(Box<darkmatter::lifecycle::error::LifecycleCallFailure>),
    /// Highlight a 1-based document line (used for delimiter-level errors).
    Line(usize),
    /// Highlight a schema property whose type-and-constraint string failed to
    /// parse, using the grammar `span` to land on the right line of a multi-line
    /// value. `property` is the dotted key (`None` for whole-shape failures);
    /// `span_start` is the byte offset into the property's type string.
    SchemaSpan {
        property: Option<String>,
        span_start: usize,
    },
}

#[cfg(test)]
mod tests;

/// The directive (`proxy`, `retry`, or `prep`) whose `with` overlay a
/// `LifecycleWith*` error names — the last segment of the action's authored
/// path — or `None` when the owner is a prompt task.
pub(crate) fn overlay_directive(property: &str) -> Option<&str> {
    property.rsplit('.').next().filter(|verb| matches!(*verb, "proxy" | "retry" | "prep"))
}

/// The rendered path of a `LifecycleWith*` error: `path` below its owner,
/// or `path` alone when the owner is the external task file itself.
pub(crate) use darkmatter::lifecycle::error::with_property_path;

/// What a `with` was resolved for, in a sentence: "the `proxy` to `x.md`", or
/// "the task running `x.md`".
pub(crate) fn with_purpose(property: &str, target: &str) -> String {
    match overlay_directive(property) {
        Some(verb) => format!("the `{verb}` to `{target}`"),
        None => format!("the task running `{target}`"),
    }
}

/// Why a sequence task's provider hint selects no provider; see
/// [`CompositionError::SequenceTaskProviderSelection`].
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SequenceTaskProviderProblem {
    /// The canonical non-interactive rule cannot select from the hint: an
    /// unknown name, a provider that is not installed, or a list with no
    /// single installed member.
    #[error("{}", unresolvable_reason(state))]
    Unresolvable {
        /// The classified hint.
        state: super::types::AgentResolutionState,
        /// The installed providers, for the diagnostic list.
        installed: Vec<Provider>,
    },
    /// The hint is not a string or a list of strings.
    #[error("`{key}` must be a string or a list of strings, got {found}")]
    WrongType {
        /// `agent` or `model`.
        key: &'static str,
        /// The JSON type it has (`number`, an array member's `boolean`).
        found: String,
    },
    /// An otherwise static hint failed to evaluate.
    #[error("it could not be evaluated: {0}")]
    Evaluation(#[source] super::lifecycle_context::LifecycleCause),
    /// The hint reads the provider identity it selects.
    #[error("it reads `{0}`, which is the identity it selects")]
    Circular(String),
    /// A document's `agent` is an empty list, which the launch schema rejects.
    #[error("an `agent` list needs at least one entry")]
    EmptyAgentList,
}

impl SequenceTaskProviderProblem {
    /// What can repair the failure. A provider flag replaces any `agent`
    /// hint, and `--model` or a model variable any `model` hint, so a remedy
    /// names one only where it would help: such a failure never occurs under
    /// the source it would recommend.
    pub fn remedy(&self) -> &'static str {
        match self {
            Self::Unresolvable { .. } => {
                "Name an installed provider in that `agent`, or pass --claude, --codex, etc. to run every task on one provider."
            }
            Self::Circular(variable) if variable.ends_with("model") || variable.ends_with("MODEL") => {
                "Write the model in that `model`, or pass --model or set MODEL so the hint is not read."
            }
            Self::Circular(_) => "Name the provider in that `agent`, or pass --claude, --codex, etc. so the hint is not read.",
            Self::WrongType { .. } | Self::Evaluation(_) | Self::EmptyAgentList => {
                "Correct that value: the task's prompt still reads it, whatever provider or model is chosen."
            }
        }
    }
}

fn unresolvable_reason(state: &super::types::AgentResolutionState) -> String {
    use super::types::AgentResolutionState as State;
    match state {
        State::NoAgent => "it names no provider".into(),
        State::SingleInvalid { hint } => format!("`{hint}` is not a known provider"),
        State::SingleNotInstalled { provider } => format!("{provider} is not installed"),
        State::ZeroInstalledList { .. } => "no provider it lists is installed".into(),
        State::ListMultipleInstalled { installed, .. } => format!(
            "it lists {} installed providers and nothing chooses between them without a terminal",
            installed.len()
        ),
        State::Selected { provider } | State::ListOneInstalled { selected: provider, .. } => {
            format!("{provider} was selected")
        }
    }
}
