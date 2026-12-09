//! Top-level composition commands.
//!
//! - `claudine compose <file>` — chained composition (no file mutation)
//! - `claudine inline-compose <file>` — inline composition (replaces body)
//!
//! Both commands are thin request builders that delegate to
//! [`crate::commands::wrap::composition::execute_composition_request_inner`]
//! for wrapper-grade execution.

// `CompositionError` carries variants with several `PathBuf` and other
// owned fields (e.g. `LoopIterationFailed`, `LoopRateLimited`) so the
// enum-on-the-stack is sizable. Boxing the inner data would ripple
// through every existing call site for marginal benefit; the closures
// in this file legitimately propagate the typed error and that's the
// shape they need to keep.
#![allow(clippy::result_large_err)]

use std::collections::BTreeSet;
use std::io::IsTerminal;

use clap::Args;
use claudine::composition::{
    CompositionError, CompositionMode, PrepareOptions,
    PreparedComposition, ResolvedCompositionSource, ResolvedSessionInteractivity,
};
use claudine::provider::Provider;
use claudine::system_prompt::SystemPromptArgs;
use color_eyre::eyre::Result;

use crate::provider_values::provider_value_parser;

// `pub(crate)` because the Windows console-control handler in
// `wrap::exec::termination::windows` drives the compose ladder from a thread
// that owns no part of the compose run.
pub(crate) mod interrupt;
mod loop_run;
pub(crate) mod ownership;
pub(crate) mod prep;
mod setters;

#[cfg(test)]
pub(crate) use setters::merge_set_overrides;
pub(crate) use setters::{CallerSetterError, InvocationProjection, has_setters_beyond_selection_flags, json_type_name, parse_composition_positionals, project_caller_flags};
pub(crate) use loop_run::{TriggerWarningDrain, emit_compose_warnings, emit_trigger_warnings};

/// The invocation document's declaration, before optional schema cleanup or
/// caller overlays. An omitted value is available to a later input layer.
#[allow(clippy::result_large_err)]
pub(crate) fn authored_prompt(source: &ResolvedCompositionSource) -> Result<Option<&str>, CompositionError> {
    match source.markdown.frontmatter().as_map().get("prompt") {
        None => Ok(None),
        Some(serde_json::Value::Null) if source.markdown.frontmatter().as_map().contains_key("sequence") => Ok(None),
        Some(serde_json::Value::String(prompt)) => Ok(Some(prompt)),
        Some(value) => Err(CompositionError::PromptPropertyWrongType(json_type_name(value).to_owned())),
    }
}

/// `inline-compose` refuses a sequence document before judging its prompt.
#[allow(clippy::result_large_err)]
pub(crate) fn inline_prompt_declaration(source: &ResolvedCompositionSource) -> Result<Option<&str>, CompositionError> {
    if claudine::composition::classify_document(&source.resolved_path, Some(source.markdown.frontmatter()))
        == Some(claudine::composition::DocumentClass::InlineSequence)
    {
        return Err(CompositionError::InlineComposeSequenceMismatch { source_path: source.resolved_path.clone() });
    }
    authored_prompt(source)
}

/// The help footer shared by the composition commands: one command-specific
/// example of the positional syntax and the `--` forwarding boundary.
macro_rules! composition_help_footer {
    ($command:literal, $file:literal) => {
        concat!(
            "Example:\n  claudine ",
            $command,
            " ",
            $file,
            " name=Ken -- --help\n\n",
            "Everything after `--` is forwarded to the provider unchanged, so this example asks\n",
            "the provider for its own help. Provider-native options are not listed above."
        )
    };
}
pub(crate) use composition_help_footer;

/// Shared flags for composition commands.
///
/// ## Notes
///
/// The provider boolean fields are handled entirely by the pre-clap argv
/// normalizer in [`crate::argv`]: Rule 1 derives the supported flags from the
/// provider catalog and rewrites each `--<provider>` token to the canonical
/// `--provider <slug>` pair before clap ever sees it. The struct fields and
/// clap `#[arg(...)]` declarations are retained as user-facing help entries
/// only. Runtime argument ownership reads the canonical `provider` field.
///
/// Retiring these fields is tracked in the
/// `2026-04-17-cli-pre-processing` spec follow-ups.
#[derive(Debug, Clone, Args)]
pub struct SharedComposeArgs {
    /// Use a specific provider.
    #[arg(long, value_parser = provider_value_parser(), group = "compose_provider")]
    pub provider: Option<Provider>,

    /// Use Claude Code.
    #[arg(long, group = "compose_provider")]
    pub claude: bool,

    /// Use Codex CLI.
    #[arg(long, group = "compose_provider")]
    pub codex: bool,

    /// Use Gemini CLI.
    #[arg(long, group = "compose_provider")]
    pub gemini: bool,

    /// Use Goose.
    #[arg(long, group = "compose_provider")]
    pub goose: bool,

    /// Use Kimi Code.
    #[arg(long = "kimi", group = "compose_provider")]
    pub kimicode: bool,

    /// Use OpenCode.
    #[arg(long, group = "compose_provider")]
    pub opencode: bool,

    /// Use Qwen Code.
    #[arg(long = "qwen", group = "compose_provider")]
    pub qwen: bool,

    /// Use Kilo.
    #[arg(long, group = "compose_provider")]
    pub kilo: bool,

    /// Use Pi.
    #[arg(long, group = "compose_provider")]
    pub pi: bool,

    /// Use Antigravity.
    #[arg(long, group = "compose_provider")]
    pub antigravity: bool,

    /// Exclude providers from automatic selection (repeatable).
    #[arg(long = "exclude", value_name = "PROVIDER", value_parser = provider_value_parser())]
    pub exclude: Vec<Provider>,

    /// Enable the provider's auto-approval (YOLO) mode.
    #[arg(short = 'y', long, env = "CLAUDINE_YOLO")]
    pub yolo: bool,

    /// Run the provider session in interactive mode.
    #[arg(short = 'i', long, conflicts_with_all = ["timeout", "step_timeout"])]
    pub interactive: bool,

    /// Run the provider session in non-interactive mode.
    #[arg(long, conflicts_with = "interactive")]
    pub no_interactive: bool,

    /// Preserve this env var even when it matches sensitive-name filters.
    #[arg(long = "include", value_name = "ENV_NAME")]
    pub include: Vec<String>,

    /// Override the model used by the provider.
    #[arg(short = 'm', long = "model", value_name = "MODEL")]
    pub model: Option<String>,

    /// Not implemented: declared only so the run is refused with Claudine's
    /// own message ([`crate::args::refuse_output_option`]) rather than
    /// clap's "unexpected argument". Hidden from help.
    #[arg(short = 'o', long = "output", value_name = "TARGET", hide = true)]
    pub output: Option<String>,

    /// Append a system prompt from a file.
    #[arg(
        long = "append-system-prompt",
        visible_alias = "asp",
        value_name = "FILE",
        conflicts_with = "replace_system_prompt"
    )]
    pub append_system_prompt: Option<String>,

    /// Replace the provider's system prompt with contents from a file.
    #[arg(
        long = "replace-system-prompt",
        visible_alias = "rsp",
        value_name = "FILE",
        conflicts_with = "append_system_prompt"
    )]
    pub replace_system_prompt: Option<String>,

    /// Wall-clock timeout (e.g. `30s`, `5m`, `2h`). Sends SIGTERM then SIGKILL.
    /// Only valid in non-interactive mode.
    #[arg(short = 't', long = "timeout", value_name = "DURATION")]
    pub timeout: Option<String>,

    /// Step-silence timeout (e.g. `30s`, `5m`). Kills the child when no stream
    /// event is observed for this long. Only valid in non-interactive
    /// structured-stream mode.
    #[arg(long = "step-timeout", value_name = "DURATION")]
    pub step_timeout: Option<String>,

    /// OpenCode stalled-generation backstop budget (e.g. `10m`). Aborts when
    /// OpenCode repeatedly drops generations with no progress for this long.
    /// OpenCode-scoped, structured-stream only; `0s` disables. Default `10m`.
    #[arg(long = "stall-timeout", value_name = "DURATION")]
    pub stall_timeout: Option<String>,

    /// Set the OPERATION env var for the composed session.
    #[arg(long = "operation", visible_alias = "op", value_name = "OP")]
    pub operation: Option<String>,

    /// Enable provider-specific sandboxing.
    #[arg(long)]
    pub sandbox: bool,

    /// Use only repo-scoped skills, commands, and agents via a provider overlay.
    #[arg(long)]
    pub repo: bool,

    /// Check the document and preview what composes, without running
    /// anything: no provider, command, lifecycle event, prompt, or write.
    /// Exits 0 for a clean or informational report, 1 for warnings only,
    /// and 2 for errors or invalid CLI usage.
    ///
    /// Reports findings on stderr and previews on stdout.
    #[arg(long)]
    pub dry_run: bool,

    /// Emit the dry-run report as one JSON envelope on stdout, with no
    /// preview; requires `--dry-run`.
    #[arg(long, requires = "dry_run")]
    pub json: bool,

    /// Removed: dry runs skip commands. Declared only so the run is refused
    /// with a targeted usage error rather than clap's "unexpected argument".
    #[arg(long, hide = true)]
    pub dry_run_shell: bool,

    /// Suppress env details and info messages, but still show the system prompt when set.
    #[arg(short = 'q', long)]
    pub quiet: bool,

    /// Suppress all output except the composition result.
    #[arg(long, conflicts_with = "quiet")]
    pub silent: bool,

    /// Override frontmatter values as JSON/JSON5 (e.g. `--set '{"key":"val"}'`).
    #[arg(long, value_name = "JSON")]
    pub set: Option<String>,

    /// The inputs a lifecycle `prep` captured for this command's document,
    /// which runs as that call's child: its override values replace the
    /// command's own setters, and the caller's state and fallbacks sit
    /// beneath the document's frontmatter. Not parsed by clap.
    #[arg(skip)]
    pub handed: Option<std::sync::Arc<claudine::composition::CallerInputLayers>>,

    /// Enable Claudine-managed MCP session composition.
    #[arg(long)]
    pub mcp: bool,

    /// Activate specific MCP servers by ID or alias (comma-separated).
    #[arg(long = "use", value_name = "ID", value_delimiter = ',')]
    pub mcp_use: Vec<String>,

    /// Treat unresolved or ambiguous MCP tags as hard errors.
    #[arg(long)]
    pub strict: bool,

    /// Emit a performance report to stderr after command completion.
    #[arg(long)]
    pub perf: bool,

    /// Maximum number of loop iterations (overrides `loop.max` frontmatter).
    #[arg(long = "max-iterations", value_name = "N")]
    pub max_iterations: Option<usize>,

    /// What to do when a completed loop iteration reports a provider
    /// rate-limit signal. Overrides `loop.on_rate_limit` frontmatter.
    ///
    /// `pause` (default) sleeps until the provider's reset time, then runs
    /// the next iteration. `abort` halts the loop with a structured error
    /// (exit code 75 — `EX_TEMPFAIL`). `continue` proceeds without pausing.
    /// If `reset_at` is missing or already past, `pause` falls back to
    /// `abort` to avoid unbounded sleeps.
    #[arg(long = "on-rate-limit", value_name = "POLICY", value_enum)]
    pub on_rate_limit: Option<OnRateLimitArg>,

    /// The arguments after the composition file, as the pre-clap partition
    /// left them ([`crate::argv::partition_composition_tail`]). Populated in
    /// `main` after the parse; type-aware ownership
    /// ([`ownership::own_caller_arguments`]) classifies them once the file is
    /// read.
    #[arg(skip)]
    pub caller_arguments: claudine::composition::ArgumentsAfterFile,

    /// Provider-argument tail forwarded to the underlying agent, set by
    /// type-aware ownership from [`Self::caller_arguments`]. Not parsed by
    /// clap.
    #[arg(skip)]
    pub provider_tail: claudine::composition::ProviderTail,

    /// Forwarding notices already shown by this command. Created with the
    /// parse, so it lives exactly as long as the top-level command; every
    /// request built from these args shares it.
    #[arg(skip)]
    pub provider_tail_notices: claudine::composition::ProviderTailNotices,
}

/// CLI-facing wrapper for [`claudine::composition::OnRateLimit`], exposed
/// as a [`clap::ValueEnum`] so that `--on-rate-limit` accepts the canonical
/// `pause | abort | continue` tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OnRateLimitArg {
    /// Pause until the provider's reset time, then continue (default).
    Pause,
    /// Halt the loop with a structured error (exit code 75).
    Abort,
    /// Proceed without pausing.
    Continue,
}

impl From<OnRateLimitArg> for claudine::composition::OnRateLimit {
    fn from(value: OnRateLimitArg) -> Self {
        match value {
            OnRateLimitArg::Pause => Self::Pause,
            OnRateLimitArg::Abort => Self::Abort,
            OnRateLimitArg::Continue => Self::Continue,
        }
    }
}

/// A caller's duration has no authored file position, unlike harness frontmatter.
#[derive(Debug, thiserror::Error)]
#[error("invalid {option} value: {source}")]
pub(crate) struct DurationFlagError {
    pub(crate) option: &'static str,
    pub(crate) value: String,
    #[source]
    source: claudine::harness::HarnessError,
}

impl DurationFlagError {
    /// The refusal's typed facts: a zero duration, or the duration grammar
    /// rule the value breaks (with the unit as written). The value is masked.
    pub(crate) fn event_detail(&self) -> serde_json::Value {
        let value = claudine::secrets::mask_secrets(&self.value).into_owned();
        match darkmatter::lifecycle::duration::parse_duration_secs(&self.value) {
            Ok(_) => serde_json::json!({"reason":"zero_duration", "option":self.option, "value":value}),
            Err(error) => {
                let mut detail = serde_json::json!({"reason":"invalid_duration", "option":self.option, "value":value,
                    "duration_fault":error.rule.token()});
                if let Some(unit) = &error.unit {
                    detail["unit"] = claudine::secrets::mask_secrets(unit).into_owned().into();
                }
                detail
            }
        }
    }
}

pub(crate) fn parse_duration_flag(raw: &str, option: &'static str, allow_zero: bool) -> std::result::Result<std::time::Duration, DurationFlagError> {
    let synthetic = format!("<{option}>");
    let path = std::path::Path::new(&synthetic);
    let parsed = if allow_zero { claudine::harness::parse_timeout_allow_zero(raw, path) }
        else { claudine::harness::parse_timeout(raw, path) };
    parsed.map_err(|source| DurationFlagError { option, value: raw.to_string(), source })
}

impl SharedComposeArgs {
    pub(crate) fn excluded(&self) -> BTreeSet<Provider> {
        self.exclude.iter().copied().collect()
    }

    pub(crate) fn system_prompt_args(&self) -> SystemPromptArgs {
        SystemPromptArgs {
            append_file: self.append_system_prompt.clone(),
            replace_file: self.replace_system_prompt.clone(),
        }
    }

    /// Parse `--step-timeout DURATION` into seconds using the same
    /// [`claudine::harness::parse_timeout`] grammar frontmatter uses, so CLI
    /// and frontmatter errors share one vocabulary. Returns `Ok(None)` when
    /// the flag was not supplied.
    pub(crate) fn step_timeout_secs(&self) -> Result<Option<u64>> {
        match self.step_timeout.as_deref() {
            Some(raw) => {
                let duration = parse_duration_flag(raw, "--step-timeout", false)?;
                Ok(Some(duration.as_secs()))
            }
            None => Ok(None),
        }
    }

    /// Parse `--stall-timeout DURATION` into seconds using the same
    /// [`claudine::harness::parse_timeout_allow_zero`] grammar frontmatter
    /// uses, so CLI and frontmatter errors share one vocabulary. A `0s` literal
    /// is the disable sentinel and parses to `Some(0)`; a fractional value such
    /// as `0.5s` is a valid 500ms budget (rounded down to `Some(0)` seconds
    /// only by integer seconds truncation, never disabled). Returns `Ok(None)`
    /// when the flag was not supplied.
    pub(crate) fn stall_timeout_secs(&self) -> Result<Option<u64>> {
        match self.stall_timeout.as_deref() {
            Some(raw) => {
                let duration = parse_duration_flag(raw, "--stall-timeout", true)?;
                Ok(Some(duration.as_secs()))
            }
            None => Ok(None),
        }
    }

    /// The refusal of the first of `--timeout`, `--step-timeout`, and
    /// `--stall-timeout` whose value the duration grammar rejects, in the
    /// order `compose`, `inline-compose`, and `sequence` check them before
    /// they start. The dry run reports it.
    pub(crate) fn invalid_duration_flag(&self) -> Option<DurationFlagError> {
        let flag = |raw: Option<&str>, option: &'static str, allow_zero: bool| {
            parse_duration_flag(raw?, option, allow_zero).err()
        };
        flag(self.timeout.as_deref(), "--timeout", false)
            .or_else(|| flag(self.step_timeout.as_deref(), "--step-timeout", false))
            .or_else(|| flag(self.stall_timeout.as_deref(), "--stall-timeout", true))
    }

    /// Resolve the session interactivity from CLI flags and frontmatter.
    ///
    /// Precedence (highest → lowest): `--no-interactive` flag, `-i` / `--interactive`
    /// flag, authored `interactive` frontmatter value, then default non-interactive.
    pub(crate) fn resolve_session_interactivity(
        &self,
        frontmatter_interactive: Option<bool>,
    ) -> ResolvedSessionInteractivity {
        if self.no_interactive {
            ResolvedSessionInteractivity {
                value: false,
                source: claudine::composition::SessionInteractivitySource::NoInteractiveFlag,
            }
        } else if self.interactive {
            ResolvedSessionInteractivity {
                value: true,
                source: claudine::composition::SessionInteractivitySource::InteractiveFlag,
            }
        } else if let Some(value) = frontmatter_interactive {
            ResolvedSessionInteractivity {
                value,
                source: claudine::composition::SessionInteractivitySource::Frontmatter,
            }
        } else {
            ResolvedSessionInteractivity {
                value: false,
                source: claudine::composition::SessionInteractivitySource::Default,
            }
        }
    }
}

/// Identifies which composition command is running so the shared scaffold
/// can branch on the small set of command-specific differences.
#[derive(Debug, Clone, Copy)]
pub(crate) enum CompositionKind {
    /// `claudine compose` — chained document, no file mutation.
    Direct,
    /// `claudine inline-compose` — frontmatter prompt replaces body.
    Inline,
}

/// Prompt-property state captured during inline-compose source validation
/// and consumed by deferred post-header reporting.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InlinePromptState {
    /// Whether the frontmatter contained any `prompt` key.
    pub has_prompt: bool,
    /// Whether the `prompt` value is a non-empty string.
    pub is_non_empty: bool,
}

impl CompositionKind {
    /// Returns `true` for `inline-compose`.
    pub(crate) fn is_inline(self) -> bool {
        matches!(self, Self::Inline)
    }

    /// Execution mode passed to the wrapper pipeline.
    pub(crate) fn mode(self) -> CompositionMode {
        match self {
            Self::Direct => CompositionMode::ChainedDocument,
            Self::Inline => CompositionMode::InlineFrontmatterPrompt,
        }
    }

    /// Prepare through the canonical document service at an explicit schema
    /// stage.
    ///
    /// The only schema-aware prepare on either execution path. A document whose
    /// own `initialize` may add or repair a schema property must not be judged
    /// before that event runs (R4), and the canonical service records the
    /// deferral on the prepared composition so the harness knows a stabilized
    /// reread is still owed.
    ///
    /// ## Errors
    ///
    /// Propagates the composer's typed [`CompositionError`]. A deferred stage
    /// surfaces every non-schema preparation failure and no schema verdict.
    pub(crate) fn prepare_staged(
        self,
        source: &ResolvedCompositionSource,
        options: PrepareOptions,
        entry: claudine::composition::DocumentEntryReason,
        schema: claudine::composition::SchemaStage,
    ) -> Result<PreparedComposition, CompositionError> {
        claudine::composition::prepare_document(claudine::composition::DocumentPreparation {
            entry,
            mode: self.mode(),
            source,
            prompt_source: claudine::composition::PromptSource::ComposedBody,
            schema,
            options,
        })
    }

    /// Command-specific validation that runs immediately after source
    /// resolution.
    ///
    /// For `inline-compose` this enforces the inline/sequence contract and
    /// the `prompt` *type* contract, returning prompt state for deferred
    /// reporting; the *missing*-prompt verdict waits for
    /// [`Self::finalize_inline_prompt_state`]. For `compose` this is a no-op.
    ///
    /// ## Errors
    ///
    /// Returns [`CompositionError::InlineComposeSequenceMismatch`] or
    /// [`CompositionError::PromptPropertyWrongType`] for inline-compose
    /// contract violations.
    pub(crate) fn on_source_resolved(
        self,
        source: ResolvedCompositionSource,
        shared: &SharedComposeArgs,
    ) -> Result<(ResolvedCompositionSource, Option<InlinePromptState>), CompositionError> {
        match self {
            Self::Direct => Ok((source, None)),
            Self::Inline => {
                // Captured once for frontmatter-excerpt enrichment of any inline
                // contract error returned below; gates whether the YAML block is
                // shown (TTY or FORCE_COLOR) or withheld (pipe/CI/NO_COLOR).
                let stderr_is_tty = std::io::stderr().is_terminal()
                    || std::env::var_os("FORCE_COLOR").is_some();

                let declared = inline_prompt_declaration(&source);
                if let Err(error @ CompositionError::InlineComposeSequenceMismatch { .. }) = declared {
                    return Err(error.enrich_frontmatter(&source, stderr_is_tty));
                }
                let has_prompt = !matches!(&declared, Ok(None));
                let is_non_empty = matches!(&declared, Ok(Some(prompt)) if !prompt.trim().is_empty());

                // A present value with no prompt text is reported before the
                // header; the success line is deferred to the reporting block
                // after the early header so nothing precedes the execution line.
                // A *missing* prompt is not judged here: the schema-aware
                // pre-validation that follows may collect an eager `prompt`
                // interactively or receive one from the caller, and
                // [`finalize_inline_prompt_state`] reaches the missing verdict
                // after that opportunity.
                if has_prompt && !is_non_empty && !shared.silent {
                    let term = crate::log::terminal();
                    claudine::harness::report::report_prompt_property(
                        has_prompt, is_non_empty, &term,
                    );
                }

                declared.map_err(|error| error.enrich_frontmatter(&source, stderr_is_tty))?;

                Ok((
                    source,
                    Some(InlinePromptState {
                        has_prompt,
                        is_non_empty,
                    }),
                ))
            }
        }
    }

    /// Reach the inline `prompt` verdict after caller overlays and eager
    /// collection have had their chance.
    ///
    /// The delivered prompt is the effective input layer's `prompt`: the
    /// caller's `--set`/positional value or an interactively collected eager
    /// value wins over the authored one, and neither is written to the file.
    /// Only when no layer supplies a prompt is the run refused.
    ///
    /// ## Errors
    ///
    /// Returns [`CompositionError::PromptPropertyMissing`] (frontmatter
    /// enriched) for `inline-compose` when no layer supplies a `prompt`.
    pub(crate) fn finalize_inline_prompt_state(
        self,
        state: Option<InlinePromptState>,
        source: &ResolvedCompositionSource,
        set_overrides: Option<&serde_json::Value>,
        shared: &SharedComposeArgs,
        stderr_is_tty: bool,
    ) -> Result<Option<InlinePromptState>, CompositionError> {
        let Self::Inline = self else {
            return Ok(state);
        };
        let mut state = state.unwrap_or(InlinePromptState {
            has_prompt: false,
            is_non_empty: false,
        });
        if let Some(serde_json::Value::String(prompt)) = set_overrides
            .and_then(serde_json::Value::as_object)
            .and_then(|overrides| overrides.get("prompt"))
        {
            state.has_prompt = true;
            state.is_non_empty = !prompt.trim().is_empty();
        }
        if !state.has_prompt {
            if !shared.silent {
                let term = crate::log::terminal();
                claudine::harness::report::report_prompt_property(false, false, &term);
            }
            let supplied = prep::layered_keys(set_overrides);
            return Err(CompositionError::PromptPropertyMissing
                .enrich_supplied_frontmatter_from_source(source, &supplied, stderr_is_tty));
        }
        Ok(Some(state))
    }

    /// Command-specific reporting that runs after the execution header is
    /// emitted.
    ///
    /// For `inline-compose` this emits the deferred source-file and
    /// prompt-property success lines after the header. For `compose` this
    /// is a no-op.
    pub(crate) fn on_header_emitted(
        self,
        source: &ResolvedCompositionSource,
        shared: &SharedComposeArgs,
        file: &str,
        inline_state: Option<InlinePromptState>,
    ) -> Result<(), CompositionError> {
        match self {
            Self::Direct => Ok(()),
            Self::Inline => {
                // Deferred success reports: the execution header has now been
                // emitted, so the source-file and prompt-property confirmations
                // belong here in the reporting section (success messages must
                // not precede the header). The missing / present-but-empty
                // variants already printed fail-fast in `on_source_resolved`.
                if !shared.silent {
                    let term = crate::log::terminal();
                    claudine::harness::report::report_source_file(file, &source.resolved_path, &term);
                    if let Some(state) = inline_state
                        && state.has_prompt
                        && state.is_non_empty
                    {
                        claudine::harness::report::report_prompt_property(
                            state.has_prompt,
                            state.is_non_empty,
                            &term,
                        );
                    }
                }
                Ok(())
            }
        }
    }
}

/// Compose a Markdown document through an agentic CLI.
///
/// Positional tokens are one file reference plus optional `key=value` setters
/// in any order. Inline setters override `--set` on overlapping keys.
#[derive(Debug, Clone, Args)]
#[command(after_help = composition_help_footer!("compose", "prompt.md"))]
pub struct ComposeArgs {
    #[command(flatten)]
    pub shared: SharedComposeArgs,

    /// One required file reference, then optional `key=value` setters
    /// (overriding `--set`) and arguments for the provider.
    #[arg(value_name = "ARG", num_args = 1.., required = true)]
    pub args: Vec<String>,
}

/// Inline composition: use frontmatter `prompt`, replace body with output.
///
/// Positional tokens are one file reference plus optional `key=value` setters
/// in any order. Inline setters override `--set` on overlapping keys.
#[derive(Debug, Clone, Args)]
#[command(after_help = composition_help_footer!("inline-compose", "prompt.md"))]
pub struct InlineComposeArgs {
    #[command(flatten)]
    pub shared: SharedComposeArgs,

    /// One required file reference, then optional `key=value` setters
    /// (overriding `--set`) and arguments for the provider.
    #[arg(value_name = "ARG", num_args = 1.., required = true)]
    pub args: Vec<String>,
}

/// Entry point for `claudine compose`; returns the process exit code.
///
/// Errors returned here bubble up to the top-level walker in `main.rs`,
/// which renders darkmatter `BlockError` reports for typed Markdown
/// failures and falls back to `color_eyre` otherwise.
pub fn run_compose(
    args: ComposeArgs,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
) -> Result<i32> {
    let ComposeArgs { shared, args } = args;
    let _prep = super::prep_target::install_for(&shared, verbose);
    prep::run_composition_inner(
        shared,
        args,
        verbose,
        startup_timings,
        CompositionKind::Direct,
    )
}

/// Entry point for `claudine inline-compose`; returns the process exit code.
///
/// Errors returned here bubble up to the top-level walker in `main.rs`,
/// which renders darkmatter `BlockError` reports for typed Markdown
/// failures and falls back to `color_eyre` otherwise.
pub fn run_inline_compose(
    args: InlineComposeArgs,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
) -> Result<i32> {
    let InlineComposeArgs { shared, args } = args;
    let _prep = super::prep_target::install_for(&shared, verbose);
    prep::run_composition_inner(
        shared,
        args,
        verbose,
        startup_timings,
        CompositionKind::Inline,
    )
}

#[cfg(test)]
mod tests;

/// The caller-input records of `set_overrides`: each value's record from the
/// launch context `launch`, unless `shared` was handed inputs
/// ([`SharedComposeArgs::handed`]), whose overrides `set_overrides` then
/// holds: a handed value keeps the record it was authored with.
pub(crate) fn caller_input_records(
    shared: &SharedComposeArgs,
    set_overrides: Option<serde_json::Value>,
    launch: biscuit_file::FileResolutionContext,
) -> darkmatter::markdown::compose::CallerInputRecords {
    let mut records =
        claudine::composition::CallerInputLayers::from_caller_overrides(set_overrides, launch).caller_input_records;
    if let Some(handed) = shared.handed.as_ref() {
        for (key, record) in &mut records {
            if let Some(authored) = handed.caller_input_records.get(key) {
                *record = authored.clone();
            }
        }
    }
    records
}

/// `records` after pre-validation turned `before` into `after`: a dropped
/// value loses its record, and a value collection supplied (absent or `null`
/// before) is recorded from `launch`, where it was typed, even when it
/// repeats a handed value's text. A value pre-validation left as it was keeps
/// its record.
pub(crate) fn records_after_collection(
    mut records: darkmatter::markdown::compose::CallerInputRecords,
    before: Option<&serde_json::Value>,
    after: Option<&serde_json::Value>,
    launch: &biscuit_file::FileResolutionContext,
) -> darkmatter::markdown::compose::CallerInputRecords {
    let after = after.and_then(serde_json::Value::as_object);
    records.retain(|key, _| after.is_some_and(|after| after.contains_key(key)));
    for (key, value) in after.into_iter().flatten() {
        let supplied = before.and_then(|before| before.get(key)).is_none_or(serde_json::Value::is_null);
        if supplied || records.get(key).is_none_or(|record| record.raw() != value) {
            records.insert(key.clone(), darkmatter::markdown::compose::CallerInputRecord::new(value.clone(), launch.clone()).explicit());
        }
    }
    records
}
