use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

/// A `success`/`blocked` `error()` downgrade that no `failure` or `finalize`
/// recovery took, returned as the run's error.
///
/// Displays as the authored message, the same text the same `error` raised
/// from `start` renders. It is a type rather than prose only so a loop can
/// count the iteration as failed (the provider ran and every terminal event
/// fired) instead of as an iteration that never ran.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub(crate) struct UnrecoveredLifecycleDowngrade {
    pub(crate) message: String,
    #[source]
    pub(crate) error: claudine::composition::CompositionError,
}

/// The root source a document loop composes its later ordinary passes from,
/// and the shell approvals it earned when it was validated.
///
/// Taken from the read that owned the loop's first launch verdict, so a later
/// pass never rereads the root from disk: an edit to the root after startup
/// takes effect on a new run, not mid-loop. Retry and resume still prepare
/// their recovery attempt from disk; that read is never retained.
#[derive(Debug, Clone)]
pub(crate) struct RetainedLoopSource {
    /// The resolved document, with its caller and proxy overlay merged into
    /// its authored frontmatter.
    pub(crate) source: claudine::composition::ResolvedCompositionSource,
    pub(crate) approvals: darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals,
}

/// The preparation one loop pass actually ran with, for the loop gate,
/// condition, and actions that follow that pass.
///
/// Recorded after the pass's preparation is installed on the lifecycle guard
/// and before `start`, so a recovery attempt (retry, resume) replaces it with
/// its own fresh read. `frontmatter` is the effective frontmatter before any
/// event mutation; event-time `set` writes travel through the runtime cell.
#[derive(Debug, Clone)]
pub(crate) struct LoopPassPreparation {
    pub(crate) context: darkmatter::markdown::compose::ComposeContext,
    pub(crate) frontmatter: serde_json::Map<String, serde_json::Value>,
    pub(crate) document_epoch: Option<claudine::invocation_context::DocumentEpoch>,
    /// The pass's last attempt: the gate and condition read its child as
    /// `current.agent_pid`.
    pub(crate) attempt_pid: claudine::invocation_context::AttemptPid,
    /// The same materialization as the sender of the gate's calls.
    pub(crate) sender: Option<claudine::composition::CallSender>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HarnessPromptMode {
    Passthrough,
    Inline,
    Compose,
}

pub(crate) fn harness_prompt_mode_label(mode: HarnessPromptMode) -> &'static str {
    match mode {
        HarnessPromptMode::Passthrough => "passthrough",
        HarnessPromptMode::Inline => "inline",
        HarnessPromptMode::Compose => "compose",
    }
}

#[derive(Debug, Clone)]
pub(crate) struct HarnessPromptState {
    pub(crate) mode: HarnessPromptMode,
    pub(crate) source_path: PathBuf,
    /// The original file reference string (for reporting).
    pub(crate) original_ref: String,
    pub(crate) base_prompt: Option<String>,
    /// This document as the sender of its lifecycle calls, as its latest
    /// canonical read left it and without the values a `retry.with` layered
    /// over one attempt.
    ///
    /// Retained across reads so a retried attempt's read can restore the keys
    /// its retry overlay replaced: a document a `proxy` or `prep` reaches
    /// inherits the document's own state, never the attempt's. `None` until
    /// the first read, and again once the run is repointed at a proxy target.
    pub(crate) sender: Option<claudine::composition::CallSender>,
    /// The evaluated `retry.with` mapping of the retry that is re-entering this
    /// document — in memory only, never written to disk.
    ///
    /// Layered over the inputs this document was called with (the retry wins
    /// a shared key) for the reads of exactly one retried attempt, then consumed by that
    /// attempt's canonical materialization. Set by the retry dispatch (`None`
    /// for a retry without `with`) and cleared by a resume and by proxy
    /// adoption, so a later retry or resume never sees it.
    pub(crate) pending_retry_overlay: Option<claudine::composition::RetryOverlay>,
    pub(crate) prompt_tail: Vec<String>,
    /// The caller's input layers, reapplied at every canonical preparation of
    /// this document. Sourced from
    /// [`PreparedComposition::input_layers`][claudine::composition::PreparedComposition].
    /// Empty for direct-wrapper passthrough runs, which have no compose params.
    /// The invocation-local runtime state cell.
    ///
    /// Lives here rather than on [`MaterializedHarnessPrompt`] because it must
    /// outlive every re-materialization: a `set` written in iteration 1 is
    /// still visible in iteration 5, and the `outputs` accumulator grows across
    /// the whole invocation. Each materialization clones the handle so the
    /// lifecycle executor writes through to this one cell.
    pub(crate) runtime_state: std::sync::Arc<claudine::composition::RuntimeState>,
    /// Withhold this run's `outputs` commit because the caller owns output
    /// timing (the sequence task executor appends only after `teardown`).
    /// [`Self::last_final_output`] still carries the captured text out.
    pub(crate) suppress_output_commit: bool,
    /// The most recent successful run's captured final text.
    ///
    /// Recorded whether or not the commit was suppressed, so a caller that
    /// withheld the commit can still read what the run produced.
    pub(crate) last_final_output: Option<String>,
    /// The provider each attempt of this document spawned, in order. A retry
    /// or resume whose refreshed `agent:` moved the provider records the new
    /// one; an attempt that never spawned records nothing.
    pub(crate) launched_providers: Vec<claudine::provider::Provider>,
    pub(crate) input_layers: claudine::composition::CallerInputLayers,
    /// Why the next preparation of this document is happening — stamped by the
    /// control dispatch that decided the re-entry, so preparation reads the
    /// stage row rather than re-deriving it from loop-local state.
    pub(crate) entry: claudine::composition::DocumentEntryReason,
    /// Request owner reused when this document is refreshed or proxies.
    pub(crate) invocation_context: Option<claudine::invocation_context::InvocationContext>,
    /// Definitive repository and file-resolution evidence for the active source.
    ///
    /// `Some` with no repository is authoritative: callers must not replace it
    /// with the launch repository merely because the source is outside Git.
    pub(crate) source_context: Option<claudine::invocation_context::SourceContext>,
    /// The active document epoch's launch snapshot, without target overrides.
    ///
    /// Seeded from the caller's canonical preparation
    /// ([`PreparedComposition::compose_context`][pcs]) for a directly-invoked
    /// document and constructed at a fresh epoch's first read otherwise
    /// (adopted proxy target, retry, resume). The stabilized reread extends
    /// this exact snapshot rather than constructing a new one, so one epoch
    /// owns one capture. Cleared when the coordinator
    /// repoints the run at a new document and when retry/resume dispatch starts
    /// a fresh epoch for the active document.
    ///
    /// [pcs]: claudine::composition::PreparedComposition::compose_context
    pub(crate) epoch_context:
        Option<darkmatter::markdown::compose::ComposeContext>,
    /// Work recorder paired with `epoch_context` for this exact epoch.
    pub(crate) document_epoch: Option<claudine::invocation_context::DocumentEpoch>,
    /// The source the harness's stabilized reread validated, set only by a
    /// successful first-attempt stabilization; the owning loop composes its
    /// later passes from it. `None` for every other route.
    pub(crate) stabilized_source: Option<RetainedLoopSource>,
    /// The last preparation this run installed for execution (its first
    /// attempt, or the recovery attempt that replaced it). `None` until one is
    /// installed, and for passthrough.
    pub(crate) pass_preparation: Option<LoopPassPreparation>,
    /// The cell of the attempt this document is preparing or running: what
    /// `current.agent_pid` reads in its composition and events.
    ///
    /// Each materialization clones the handle, so the outgoing attempt's
    /// cleanup keeps reading its own child. Replaced by a new, empty cell at
    /// every re-entry (retry, resume, proxy adoption); never cleared in place.
    pub(crate) attempt_pid: claudine::invocation_context::AttemptPid,
}

impl HarnessPromptState {
    /// The active source's context, else the request context the caller's
    /// inputs were captured in.
    pub(crate) fn file_resolution_context(&self) -> &biscuit_file::FileResolutionContext {
        self.source_context.as_ref().map_or(
            &self.input_layers.file_resolution_context,
            claudine::invocation_context::SourceContext::file_resolution_context,
        )
    }

    /// The `permissions` captured for the active source: the invocation's
    /// configuration projected onto the source's repository, else what its
    /// epoch context captured.
    pub(crate) fn shell_permissions(&self) -> claudine::harness::CapturedPermissions {
        claudine::harness::CapturedPermissions::resolve(
            self.invocation_context.as_ref(),
            self.epoch_context.as_ref(),
            self.file_resolution_context(),
        )
    }

    pub(crate) fn repository_root_or<'a>(
        &'a self,
        compatibility_fallback: Option<&'a std::path::Path>,
    ) -> Option<&'a std::path::Path> {
        match self.source_context.as_ref() {
            Some(source_context) => source_context.repository_root(),
            None => compatibility_fallback,
        }
    }
}

#[derive(Debug)]
pub(crate) struct MaterializedHarnessPrompt {
    pub(crate) frontmatter: serde_json::Value,
    pub(crate) prompt: String,
    pub(crate) env_overrides: Vec<(String, String)>,
    /// The provider/model selection hints canonical preparation parsed from this
    /// document's effective frontmatter.
    ///
    /// Carried so the R6 target launch rebuild can re-resolve a proxied target's
    /// provider/model from the target's *own* `agent:`/`model:` hints (honoring
    /// immutable CLI precedence) rather than inheriting the router's resolved
    /// identity. Empty for the passthrough seed and the synthesized empty prompt.
    pub(crate) selection_hints: claudine::composition::EffectiveSelectionHints,
    pub(crate) inline_closure_plan: Option<claudine::composition::InlineClosurePlan>,
    /// The `$schema` this read resolved at stabilized launch, retained for the
    /// completion verdict.
    ///
    /// Carried rather than re-resolved at the end of the run: completion is
    /// passive, so it judges the contract the launch was planned against. A run
    /// that edits its own `$schema` therefore cannot weaken the verdict it is
    /// about to face (spec §D5). `None` when the document declares no schema,
    /// and for the passthrough seed.
    pub(crate) launch_schema: Option<claudine::composition::LaunchSchema>,
    /// The request context this materialization resolved its references in.
    pub(crate) file_resolution_context: biscuit_file::FileResolutionContext,
    /// Exact early-binding context used for this materialization.
    pub(crate) compose_context: Option<darkmatter::markdown::compose::ComposeContext>,
    /// Exact Claudine-local work recorder paired with `compose_context`.
    pub(crate) document_epoch: Option<claudine::invocation_context::DocumentEpoch>,
    /// The lifecycle config canonical preparation parsed for this document,
    /// with its shell commands already C3-resolved.
    ///
    /// Carried rather than re-parsed from [`Self::frontmatter`]: a re-parse
    /// yields the *authored* commands with their `{{ }}` spans intact, so the
    /// bytes the bootstrap gate approves would not be the bytes the executor
    /// runs. `None` only for the passthrough seed and the synthesized empty
    /// prompt, neither of which has a document lifecycle.
    pub(crate) lifecycle: Option<claudine::composition::LifecycleConfig>,
    /// The document as the sender of the `proxy` and `prep` calls this
    /// materialization's events make. `None` for the passthrough seed and the
    /// synthesized empty prompt, which have no document lifecycle.
    pub(crate) sender: Option<claudine::composition::CallSender>,
    /// Shared cross-event live document frontmatter for the current attempt.
    ///
    /// Seeded from `frontmatter` when the prompt is materialized and threaded
    /// into every lifecycle event's [`claudine::composition::lifecycle_executor::StackExecutionContext`]
    /// for this iteration. A lifecycle frontmatter side effect that targets the
    /// document persists here so a *later* event in the same attempt
    /// (`start` → `success`/`finalize`) reads the mutated value, per the
    /// late-binding spec's "current effective document state at the moment the
    /// event fires" contract. Re-created each loop iteration (a retry
    /// re-materializes from disk), giving the correct per-attempt lifetime.
    pub(crate) live_frontmatter: std::sync::Mutex<darkmatter::markdown::compose::SharedFrontmatter>,
    /// [`Self::frontmatter`] as the view every event's stack reads as its base:
    /// built with, and sharing its values with, [`Self::live_frontmatter`].
    pub(crate) frontmatter_view: darkmatter::markdown::compose::SharedFrontmatter,
    /// Handle to the invocation-local runtime cell owned by
    /// [`HarnessPromptState`]. Threaded into every lifecycle event so a `set`
    /// accumulates across attempts instead of dying with `live_frontmatter`.
    pub(crate) runtime_state: std::sync::Arc<claudine::composition::RuntimeState>,
    /// The `loop` global of the loop iteration this materialization belongs
    /// to, read by every lifecycle event it fires. `None` outside an
    /// iteration.
    pub(crate) loop_values: Option<claudine::composition::LoopAmbient>,
    /// The MCP `#tag`s this document's **canonically composed** body selects,
    /// sorted and deduped.
    ///
    /// Captured here rather than re-lexed downstream because neither surviving
    /// text can stand in for it. [`Self::prompt`] is the provider input, which a
    /// resume deliberately replaces with the follow-up message; the document on
    /// disk is raw authored Markdown, so it predates `proxy.with`, caller
    /// overrides, and frontmatter interpolation — a body of `#{{ mcp_server }}`
    /// names a server there only after composition. The launch rebuild reads
    /// this field so retry and resume select the same servers a direct
    /// invocation of the composed document selects (review-11 finding 3).
    pub(crate) mcp_body_tags: Vec<String>,
    /// The cell of the attempt this materialization was made for, taken from
    /// [`HarnessPromptState::attempt_pid`] when it was made. Its events read
    /// `current.agent_pid` here; the attempt's spawn publishes into it.
    pub(crate) attempt_pid: claudine::invocation_context::AttemptPid,
}

impl MaterializedHarnessPrompt {
    /// The request a `proxy` one of this materialization's events returned
    /// makes of the coordinator, capturing the target's inputs from the
    /// document's state as it stands now: before the source is reset.
    pub(crate) fn proxy_request(
        &self,
        source_path: &std::path::Path,
        target: claudine::composition::lifecycle::executor::ProxyTarget,
        with: &indexmap::IndexMap<String, serde_json::Value>,
        with_files: &darkmatter::markdown::compose::FileValueBindings,
        location: claudine::composition::ActionLocation,
        chain: Vec<PathBuf>,
    ) -> claudine::composition::EvaluatedProxyRequest {
        claudine::composition::lifecycle::executor::CallCapture {
            sender: self.sender.as_ref(),
            frontmatter: &self.frontmatter_view,
            live_frontmatter: Some(&self.live_frontmatter),
            runtime_state: Some(&self.runtime_state),
            file_resolution_context: &self.file_resolution_context,
            source_path,
        }
        .proxy_request(target, with, with_files, location, chain)
    }

    /// The sorted, deduped MCP tag set of a composed body.
    ///
    /// Single-sources the normalization the invocation pipeline applies when it
    /// records its own launch facets (`composition::pipeline`), so a rebuilt
    /// facet set compares equal to the recorded one for an unchanged document.
    pub(crate) fn lex_body_mcp_tags(body: &str) -> Vec<String> {
        let (_cleaned, mut tags) = claudine::mcp::session::lex_tags(body);
        tags.sort();
        tags.dedup();
        tags
    }

    /// Build the per-attempt live-frontmatter cell from a frontmatter value.
    ///
    /// A non-object frontmatter (e.g. the synthesized `Null` used when
    /// materialization failed) seeds an empty map, matching the stack-context
    /// builder's empty-frontmatter fallback.
    /// The base view of a fresh live cell, sharing its values.
    pub(crate) fn view_of(
        live: &std::sync::Mutex<darkmatter::markdown::compose::SharedFrontmatter>,
    ) -> darkmatter::markdown::compose::SharedFrontmatter {
        live.lock().expect("a fresh live cell").clone()
    }

    pub(crate) fn live_cell_from(
        frontmatter: &serde_json::Value,
        files: &darkmatter::markdown::compose::FileValueBindings,
    ) -> std::sync::Mutex<darkmatter::markdown::compose::SharedFrontmatter> {
        let view: darkmatter::markdown::compose::SharedFrontmatter = frontmatter.as_object().cloned().unwrap_or_default().into();
        std::sync::Mutex::new(view.with_bindings(files.clone()))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AttemptLaunch {
    pub(crate) args: Vec<String>,
    /// The forwarded provider tail [`Self::args`] contains, kept typed so the
    /// attempt can mask echoes of its values in the provider's diagnostics.
    pub(crate) provider_tail: claudine::composition::ProviderTail,
    pub(crate) env: HashMap<OsString, OsString>,
    pub(crate) stdin_seed: Option<String>,
    /// Wire-mode JSON-RPC prompt body, when the provider's prompt
    /// delivery requested transport via [`super::super::wire_io::run_kimi_wire_session`]
    /// instead of stdin / argv. Mutually exclusive with `stdin_seed` for
    /// the same launch.
    pub(crate) wire_prompt: Option<String>,
    /// Unified timeout configuration resolved through the full precedence
    /// chain (CLI > frontmatter > env > built-in default). Drives the
    /// timeout watchdog ticker for `timeout` (wall-clock) and
    /// `step_timeout` (stream silence). Carries the supporting knobs
    /// `kill_grace` and `interval` from `CLAUDINE_KILL_GRACE` /
    /// `CLAUDINE_WATCHDOG_INTERVAL`.
    pub(crate) timeout_config: super::super::subagent_watchdog::TimeoutConfig,
    /// True when `step_timeout` came from CLI, frontmatter, or a valid env
    /// value instead of Claudine's built-in default.
    pub(crate) step_timeout_user_configured: bool,
    /// Resolved OpenCode stalled-generation backstop budget (CLI > env >
    /// built-in `10m`). `None` disables the backstop.
    /// Honored only by the OpenCode bridge in structured-stream mode; passed
    /// to `build_structured_plumbing`, ignored on every other path.
    pub(crate) stall_timeout: Option<std::time::Duration>,
    /// True when `stall_timeout` came from CLI or a valid env value instead of
    /// Claudine's built-in `10m` default. Drives the
    /// "only enforced in structured-stream mode" warning on non-structured
    /// attempts.
    pub(crate) stall_timeout_user_configured: bool,
}
