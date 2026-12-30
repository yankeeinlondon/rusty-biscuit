//! `md compose` subcommand implementation: positional argument parsing, the
//! compose pipeline runner, the shell-command report, and the compose
//! performance report.

use crate::args::policy::ResolvedPolicy;
use crate::args::Cli;
use crate::artifact::{OutputArtifact, open_output_artifact};
use crate::io::{load_markdown, open_argument, resolve_file_path};
use crate::request::MdRequest;
use color_eyre::eyre::{Context, Result, eyre};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::cleanup::rules::{Indentation, ListItemPadding};
use darkmatter::markdown::compose::setters::{RawSetter, SetterPlan, TokenClass, classify_token};
use darkmatter::markdown::compose::{ComposeFailure, ComposeOptions, ComposeRequest};
use darkmatter::markdown::reference::validate::ReferenceValidationReport;
use std::path::{Path, PathBuf};
use tracing::{info, instrument};

mod combined;
mod initialized;
mod lifecycle;

use initialized::Initialized;

use crate::output::report::{ClassifiedFailure, ReportSink, ReportedExit};
use crate::output::{ResolvedOutput, stderr_report};
use biscuit_terminal::output::OutputTarget;
use darkmatter::markdown::output::command::ReferenceSummary;
use renderable::Width;

/// Whether `policy` recovers `issue`: only a missing target
/// ([`is_missing_target`](darkmatter::markdown::reference::validate::ReferenceIssue::is_missing_target)),
/// and only under its kind's allowance. An invalid, unreadable, or malformed
/// target refuses whatever is allowed.
fn recovers_missing(policy: &ResolvedPolicy, issue: &darkmatter::markdown::reference::validate::ReferenceIssue) -> bool {
    use darkmatter::markdown::reference::types::ReferenceKind;
    use darkmatter::user_events::document_reference::classification;
    if !issue.is_missing_target() {
        return false;
    }
    let recovery = match issue.kind {
        ReferenceKind::Hyperlink => "missing-hyperlinks",
        ReferenceKind::Image => "missing-image-refs",
        ReferenceKind::Transclusion => "missing-transclusions",
        _ => return false,
    };
    policy.recovers_classified(recovery, classification(issue))
}

// ── Compose positional classification ─────────────────────────────────

#[derive(Debug)]
pub(crate) struct ParsedComposeArgs {
    pub(crate) input: Option<PathBuf>,
    /// The setters in command-line order, unread: only a document's schema can say
    /// what a value means.
    pub(crate) setters: Vec<RawSetter>,
}

pub(crate) fn parse_compose_positionals(args: &[String]) -> Result<ParsedComposeArgs> {
    let mut input: Option<PathBuf> = None;
    let mut setters = Vec::new();

    for token in args {
        match classify_token(token) {
            TokenClass::Setter(setter) => setters.push(setter),
            TokenClass::EmptyKey => {
                return Err(eyre!("Invalid setter '{}': setter key must not be empty", token));
            }
            TokenClass::Path => {
                if input.is_some() {
                    return Err(eyre!(
                        "expected at most one input path, but got multiple: {}",
                        args.iter()
                            .filter(|t| classify_token(t) == TokenClass::Path)
                            .map(|t| t.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                input = Some(PathBuf::from(token));
            }
        }
    }

    Ok(ParsedComposeArgs { input, setters })
}

pub(crate) fn build_remote_read_config(
    allowed_hosts: &[String],
    concurrency: Option<usize>,
    ttl_secs: Option<u64>,
    refresh: bool,
    freshness: crate::args::RemoteFreshness,
) -> darkmatter::markdown::compose::RemoteReadConfig {
    use crate::args::RemoteFreshness;
    use darkmatter::markdown::compose::{RemoteFreshnessMode, resolve_remote_concurrency};

    let freshness_mode = match freshness {
        RemoteFreshness::Optimistic => RemoteFreshnessMode::Optimistic,
        RemoteFreshness::Strict => RemoteFreshnessMode::Strict,
        RemoteFreshness::Fallback => RemoteFreshnessMode::Fallback,
    };

    darkmatter::markdown::compose::RemoteReadConfig {
        allowed_hosts: allowed_hosts.to_vec(),
        // Precedence: CLI `--remote-concurrency` > env var > spec default.
        remote_concurrency: resolve_remote_concurrency(concurrency),
        remote_ttl: ttl_secs.map(std::time::Duration::from_secs),
        refresh,
        freshness_mode,
    }
}

/// Refuses `--shell` beside a data output or `--show`: `--shell` is a report of
/// its own, composing nothing there is to open, and a data value is the
/// command's only output.
///
/// ## Errors
///
/// A clap `ArgumentConflict` usage error.
pub(crate) fn reject_report_conflicts(output: OutputTarget, shell: bool, show: bool) -> Result<()> {
    if !shell {
        return Ok(());
    }
    let conflict = if output.is_data() {
        format!("--output {output}")
    } else if show {
        "--show".to_string()
    } else {
        return Ok(());
    };
    Err(crate::args::policy::usage_error(
        crate::args::policy::PolicyCommand::Compose,
        clap::error::ErrorKind::ArgumentConflict,
        format!("the argument '{conflict}' cannot be used with '--shell'"),
    )
    .into())
}

/// The width composition reflows at, when `--width` asked for one. Without it,
/// composition's output is what it always was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComposeOutputWidth(Option<Width>);

impl ComposeOutputWidth {
    pub(crate) fn from_resolved(resolved: &ResolvedOutput) -> Self {
        Self(resolved.explicit_width.then_some(resolved.options.width))
    }
}

/// The collection limits given on the command line; `None` leaves the
/// library default in force.
#[derive(Clone, Copy, Debug, Default)]
pub struct CollectionLimits {
    pub max_iteration_visits: Option<std::num::NonZeroU64>,
    pub max_expansion_bytes: Option<std::num::NonZeroU64>,
}

impl CollectionLimits {
    fn apply(self, mut options: ComposeOptions) -> ComposeOptions {
        if let Some(visits) = self.max_iteration_visits {
            options = options.with_max_iteration_visits(visits);
        }
        if let Some(bytes) = self.max_expansion_bytes {
            options = options.with_max_expansion_bytes(bytes);
        }
        options
    }
}

/// Run the compose pipeline.
///
/// Once the document is read, `failure_entries` holds where a formatted run
/// shows its findings, so the caller shows the run's failure the same way
/// ([`StderrEntries::failure`]).
#[allow(clippy::too_many_arguments)]
#[instrument(skip_all, fields(command = "compose"))]
pub fn run_compose(
    input: Option<&PathBuf>,
    state_json: Option<&str>,
    set_json: Option<&str>,
    setters: Vec<RawSetter>,
    output_width: ComposeOutputWidth,
    show: bool,
    include_frontmatter: bool,
    list_spacing: ListItemPadding,
    indent: Option<usize>,
    policy: &ResolvedPolicy,
    baseline_schema: Option<&PathBuf>,
    timeout_secs: Option<u64>,
    collection_limits: CollectionLimits,
    shell_report: bool,
    perf: bool,
    remote_config: darkmatter::markdown::compose::RemoteReadConfig,
    cache_root: Option<&PathBuf>,
    cli: &Cli,
    request: &MdRequest,
    sink: Option<&ReportSink>,
    failure_entries: &std::cell::OnceCell<StderrEntries>,
) -> Result<()> {
    info!("starting compose pipeline");

    // Overlapping setters are settled before any document is read.
    let setters = SetterPlan::new(setters)?;
    use std::time::Instant;

    let cmd_start = perf.then(Instant::now);

    let perf_stage = |name: &str, elapsed: std::time::Duration| {
        if let Some(sink) = sink {
            sink.perf_stage(name, elapsed);
        }
    };

    let launch_dir = request.launch_dir().to_path_buf();

    // Resolve the input path once through FileReference (handles @-prefixed paths)
    // and reuse for both loading and source_file.
    let resolve_start = perf.then(Instant::now);
    let opened_input = if let Some(path) = input
        && path.to_str() != Some("-")
    {
        Some(open_argument(path, request)?)
    } else {
        None
    };
    let resolved_input = opened_input.as_ref().map(|opened| opened.path().to_path_buf());
    let resolve_input_dur = resolve_start.map(|s| s.elapsed()).unwrap_or_default();
    perf_stage("resolve input", resolve_input_dur);

    let load_start = perf.then(Instant::now);
    let md = if let Some(ref resolved) = resolved_input {
        Markdown::try_from(resolved.as_path())
            .wrap_err_with(|| format!("Failed to load file: {:?}", resolved))?
    } else {
        load_markdown(None, request)?
    };
    if let Some(sink) = sink {
        sink.composes(md.source().as_ref());
    }
    let entries = failure_entries.get_or_init(|| StderrEntries::new(&launch_dir, md.source().as_ref()));
    let load_input_dur = load_start.map(|s| s.elapsed()).unwrap_or_default();
    perf_stage("load input", load_input_dur);
    // One context for validation, pre-flight, and compose: the document's own
    // (derived from the launch context, or built at the document when it lies
    // in another repository), or the launch context itself for stdin. It
    // derives from the input as authored, so a quoted `~/…` or `{{VAR}}/…`
    // argument supplies the document's tree root (an unquoted `~` was already
    // expanded by the shell and carries no anchor).
    let file_resolution_context = match &opened_input {
        Some(opened) => opened.document_context(request)?,
        None => request.launch_context()?.clone(),
    };
    // The invocation's configuration for the document's repository, loaded
    // before anything runs; every request below shares it.
    let config_snapshot = request.config_snapshot(&file_resolution_context)?;

    // The request boundary (D3): one demand-driven context capture for the
    // document plus the request's repository observation, both anchored on the
    // launch directory and fixed before validation, pre-flight, and compose
    // run against the same options.
    // A root that authors one of `md`'s events composes as a lifecycle run.
    // Its stacks are parsed now, before anything can run, and stay deferred
    // through every interpolation pass.
    let lifecycle_source = resolved_input.clone().unwrap_or_else(|| launch_dir.join("<stdin>"));
    // The invocation's registered hosts, loaded once from the configuration
    // snapshot; the root document's selection warnings are reported once. A
    // root a registered host identifies is a foreign document: `md` analyzes
    // it with that host's passive profile and runs only the events it shares
    // with the host.
    let registered_hosts =
        if policy.disables("schema-triggers") { None } else { request.registered_hosts(&file_resolution_context) };
    let foreign = registered_hosts.as_ref().and_then(|hosts| {
        let document = md.source().as_ref().and_then(|source| match source {
            darkmatter::markdown::compose::ComposeSource::File(path) => Some(path),
            _ => None,
        });
        let identified = hosts.identify(
            &darkmatter::markdown::schemas::frontmatter_as_json(&md),
            document.map(std::path::PathBuf::as_path),
            &file_resolution_context,
        );
        request.report_host_diagnostics(&identified.diagnostics);
        identified.selection.registered().cloned()
    });
    if let Some(profile) = &foreign {
        let shared = darkmatter::lifecycle::md_host::shared_event_keys(profile.lifecycle().registry());
        request.report_host_diagnostics(&[profile.foreign_document_notice(&lifecycle_source, &shared)]);
    }
    // The selected host's functions are declared for analysis and typing
    // only, for the rest of this request (reference check, call check,
    // lifecycle, and composition; transcluded children inherit them): an
    // analysis-only set has no handler, so a call fails when evaluated with
    // `host function <name>() requires the host runtime`.
    let _host_functions: Vec<_> = foreign
        .iter()
        .flat_map(|profile| profile.functions().iter().map(|set| set.functions.enter()))
        .collect();
    let lifecycle = lifecycle::root_lifecycle(&md, &lifecycle_source, foreign.as_deref())?;

    let ctx_start = perf.then(Instant::now);
    let mut options = ComposeOptions::for_document(&launch_dir, &md);
    let capture_context_dur = ctx_start.map(|s| s.elapsed()).unwrap_or_default();
    perf_stage("capture context", capture_context_dur);
    if let Some(width) = output_width.0 {
        options = options.with_output_width(width);
    }
    if let Some(keys) = lifecycle::deferred_keys(lifecycle.is_some(), foreign.as_deref()) {
        options = options.with_exclude_keys(keys);
    }
    // Keep a cheap Arc clone for perf report context timings
    let options_ctx_ref = options.context().clone();

    // ── Parse --state and --set early ────────────────────────────────────
    // These must be available before reference validation so that
    // interpolation inside transclusion targets (e.g., `::file @{{ctx.pkg}}/{{plan}}`)
    // can resolve user-provided variables during the validation pass.
    let opts_start = perf.then(Instant::now);
    options = apply_compose_baseline_schema(options, baseline_schema, policy.disables("baseline-schema"), request)?;
    options = options.with_trigger_schemas(!policy.disables("schema-triggers"));
    if let Some(hosts) = registered_hosts {
        options = options.with_registered_hosts(hosts);
    }
    if let Some(profile) = &foreign {
        options = options.with_selected_host(std::sync::Arc::clone(profile));
    }
    let blocking = policy.blocking_policy();
    options = options.with_blocking_policy(blocking.clone());
    // Collection controls must be in force before reference validation,
    // lifecycle, or pre-flight read the options.
    options = collection_limits.apply(options);
    options = options
        .with_allow_untyped_map_variables(policy.recovers("untyped-map-variables"))
        .with_allow_untyped_filter_variables(policy.recovers("untyped-filter-variables"));
    if policy.disables("collection-blocks") {
        options = options.disable(darkmatter::markdown::compose::ComposeOperation::CollectionBlocks);
    }

    // Parse --state as JSON or JSON5
    if let Some(json_str) = state_json {
        let parsed = biscuit_file::Json5::from_str(json_str)
            .wrap_err("Invalid JSON/JSON5 in --state argument")?;
        simplified_schema::numeric::reject_non_finite_json5(&parsed)
            .map_err(|reason| eyre!("Invalid --state argument: a number is {reason}"))?;
        let state = parsed.value().clone();
        if !state.is_object() {
            return Err(eyre!(
                "Invalid --state argument: expected a JSON object like {{\"name\":\"Alice\"}}"
            ));
        }
        options = options.with_external_state(state);
    }

    // Parse --set as JSON or JSON5
    let override_map: serde_json::Map<String, serde_json::Value> =
        if let Some(json_str) = set_json {
            let parsed = biscuit_file::Json5::from_str(json_str)
                .wrap_err("Invalid JSON/JSON5 in --set argument")?;
            simplified_schema::numeric::reject_non_finite_json5(&parsed)
                .map_err(|reason| eyre!("Invalid --set argument: a number is {reason}"))?;
            let set = parsed.value().clone();
            if let serde_json::Value::Object(map) = set {
                map
            } else {
                return Err(eyre!(
                    "Invalid --set argument: expected a JSON object like {{\"name\":\"Alice\"}}"
                ));
            }
        } else {
            serde_json::Map::new()
        };

    if !override_map.is_empty() || !setters.is_empty() {
        options = options.with_file_ref_fallback_dir(&launch_dir);
    }
    if !override_map.is_empty() {
        options = options.with_set_overrides(serde_json::Value::Object(override_map));
    }
    if !setters.is_empty() {
        options = options.with_setters(setters);
    }
    // One data memo and read set for the whole command: the reference check,
    // the lifecycle, pre-flight, and composition below all clone these
    // options, so a file is read once across them and every pass's reads are
    // reported together.
    let data_runtime = darkmatter::markdown::compose::DataRuntime::new();
    if let Some(sink) = sink {
        sink.reads_from(&data_runtime);
    }
    options = options.with_data_runtime(data_runtime);
    // Likewise one single-flight remote-fetch runtime for every pass (the
    // reference check, a combined report's passive composition, pre-flight,
    // and composition), so each URL is fetched once. It is built under the
    // remote-read configuration and cache root, and after the configuration
    // snapshot so it fetches under the configured `network` permission; the
    // configuration itself (its ICMP grants) reaches only composition.
    if let Some(cache_root) = cache_root {
        options = options.with_cache_root(cache_root);
    }
    options = options
        .with_config_snapshot(std::sync::Arc::clone(&config_snapshot))
        .with_shared_remote_fetch_under(&remote_config);
    let prepare_request = |options: ComposeOptions| -> Result<ComposeRequest> {
        ComposeRequest::with_context(
            options.with_config_snapshot(std::sync::Arc::clone(&config_snapshot)),
            file_resolution_context.clone(),
        )
            .wrap_err("Failed to prepare the compose request")
    };

    // The check prepares the document, and a failed preparation fails the run,
    // so it must judge the document under the same recoveries as composition.
    options = options.with_allow_ctx_override(policy.recovers("ctx-override"));
    options = options.with_allow_missing_transclusions(policy.recovers_classified("missing-transclusions", Some("transclude/missing-file")));
    options = options
        .with_allow_invalid_frontmatter_assignment(policy.recovers("invalid-frontmatter-assignment"));
    options = options
        .with_allow_reassigned_frontmatter_property(policy.recovers("reassigned-frontmatter-property"));

    // ── Reference validation ───────────────────────────────────────────
    // Validate before composing so broken references are caught early.
    // Uses the same options (including --state/--set) so interpolation
    // inside transclusion targets resolves correctly.
    let val_start = perf.then(Instant::now);
    let mut pending_triggers = PendingTriggerWarnings::default();
    // A lifecycle run checks references after `initialize`, which may create
    // the files the body includes.
    // The request of the reference check, kept for the passive checks a
    // later reference stop (the pre-flight walk's) runs.
    let check_request = if resolved_input.is_some() && lifecycle.is_none() {
        Some(Initialized::without_initialize(prepare_request(options.clone())?))
    } else {
        None
    };
    let deferred_report = if let Some(check_request) = &check_request {
        let check = match check_references(&md, check_request, policy) {
            Ok(check) => check,
            Err(error) => {
                deliver_check_failure_warnings(&error, check_request.request(), &mut pending_triggers, sink, entries);
                return Err(match combined::after_check_failure(&md, check_request, policy, &error, &launch_dir) {
                    Some(combined) => {
                        combined.deliver(sink, &launch_dir);
                        ReportedExit(1).into()
                    }
                    None => error,
                });
            }
        };
        match check {
            ReferenceCheck::Clean(summary) => {
                if let Some(sink) = sink {
                    sink.summary(summary);
                }
                None
            }
            ReferenceCheck::Report(mut report) => {
                pending_triggers.hold(&report.trigger_warnings);
                if let Some(sink) = sink {
                    sink.references(&report);
                } else {
                    add_recovered_reference_hints(&mut report);
                }
                Some(report)
            }
            ReferenceCheck::Refused { report, .. } => {
                deliver_refused_check_warnings(&report, &mut pending_triggers, sink, entries);
                let combined = combined::after_refusal(&md, check_request, &report, &launch_dir);
                if let Some(sink) = sink {
                    match &combined {
                        Some(combined) => {
                            sink.summary(ReferenceSummary::from_report(&report));
                            combined.deliver(Some(sink), &launch_dir);
                        }
                        None => sink.references(&report),
                    }
                    perf_stage("validate references", val_start.map(|s| s.elapsed()).unwrap_or_default());
                    return Err(ReportedExit(1).into());
                }
                match combined {
                    Some(combined) => combined.deliver(None, &launch_dir),
                    None => {
                        emit_reference_report(&report, &launch_dir);
                        entries.references(&report);
                    }
                }
                return Err(ReportedExit(1).into());
            }
        }
    } else {
        None
    };
    let validate_refs_dur = val_start.map(|s| s.elapsed()).unwrap_or_default();
    perf_stage("validate references", validate_refs_dur);

    // Set source file for relative transclusion resolution
    if let Some(ref resolved) = resolved_input {
        options = options.with_source_file(resolved);
    }

    // Build shell expansion options. The per-directive `approval_handler`
    // is intentionally left `None` on the runtime shell options: the CLI
    // runs the v2 pre-flight approval lifecycle (`compose_preflight` →
    // policy check → batched prompt → `with_pre_approved_commands`) just
    // before `compose_with`, so the in-stage handler is no longer the
    // approval path. The pre-flight handler is held locally and used once.
    use darkmatter::markdown::compose::shell_expansion::ShellExpansionOptions;
    use std::sync::Arc;

    let is_file_input = resolved_input.is_some();

    let shell_opts = ShellExpansionOptions {
        timeout: timeout_secs
            .map(std::time::Duration::from_secs)
            .unwrap_or(std::time::Duration::from_secs(10)),
        approval_handler: None,
        ..Default::default()
    };

    options = options.with_shell(shell_opts);

    // The handler used for the single batched pre-flight prompt. Built once
    // so we can hand it to `compose_preflight_approvals` (and reuse it on
    // the off-chance a future re-preflight needs to run in the same flow).
    let preflight_handler: Option<Arc<dyn darkmatter::markdown::compose::shell_expansion::ShellApprovalHandler>> =
        // A data output owns stderr, so nothing may prompt on it.
        if is_file_input && sink.is_none() && crate::approval::can_prompt_interactively() {
            Some(Arc::new(crate::approval::CliShellApprovalHandler))
        } else {
            None
        };
    if policy.recovers("shell-timeout") {
        options = options.with_allow_shell_timeout(true);
    }
    options = options.with_list_spacing(list_spacing);
    options = options.with_perf(perf);
    options = options.with_remote_read_config(remote_config);
    options = options.with_allow_remote_transclusion(true);
    // `--indent` only parses 2, 4, or 8.
    if let Some(indentation) = indent.and_then(Indentation::from_spaces) {
        options = options.with_indentation(indentation);
    }
    let mut compose_request = prepare_request(options).inspect_err(|_| {
        if sink.is_none() {
            report_deferred_references(deferred_report.as_ref(), entries);
        }
    })?;
    let build_options_dur = opts_start.map(|s| s.elapsed()).unwrap_or_default();
    perf_stage("build options", build_options_dur);
    let lifecycle_warnings = match &lifecycle {
        Some(config) => {
            lifecycle::reject_incompatible_calls(&md, config, &lifecycle_source, &compose_request, &mut pending_triggers)
                .inspect_err(|_| pending_triggers.deliver(sink, None, entries))?
        }
        None => Vec::new(),
    };
    if let Some(sink) = sink {
        sink.warnings(&lifecycle_warnings);
    }
    // The lifecycle check is passive: a warning it blocks stops the command
    // before `initialize` or any composition runs.
    blocked_diagnostics(&blocking, &lifecycle_warnings, &[])
        .inspect_err(|_| pending_triggers.deliver(sink, None, entries))?;

    if shell_report {
        // `--shell` reports condition-blind approval candidates: every command
        // that *could* run under any document state, routed through the same
        // pre-flight collector that authorization uses.
        let mut preflight = match md.compose_preflight(&compose_request) {
            Ok(preflight) => preflight,
            Err(error) => {
                pending_triggers.hold(&compose_request.options().take_preflight_failure_warnings());
                pending_triggers.deliver(sink, error.blocked_diagnostics(), entries);
                return Err(error.into());
            }
        };
        if let Some(config) = &lifecycle {
            // Report-only: the stacks are read, never run.
            preflight.entries.extend(lifecycle::report_candidates(config, &lifecycle_source));
        }
        print_shell_command_report(&preflight.entries);
        print_icmp_effect_report(&preflight.icmp_probes);
        pending_triggers.hold(&preflight.warnings);
        pending_triggers.deliver(sink, None, entries);
        drop(options_ctx_ref);
        return Ok(());
    }

    let document = ComposedDocument { show, include_frontmatter, sink };

    if let Some(config) = lifecycle {
        drop(options_ctx_ref);
        return lifecycle::run(lifecycle::LifecycleCompose {
            md: &md,
            request: compose_request,
            config,
            source_path: lifecycle_source,
            launch_dir: launch_dir.clone(),
            approval_handler: preflight_handler,
            check_references: is_file_input.then_some(policy),
            document,
            verbose: cli.verbose,
            call_warnings: lifecycle_warnings,
            pending_triggers,
            started: cmd_start,
            stdin_is_input: !is_file_input,
        });
    }

    let compose_start = perf.then(Instant::now);

    // Pre-flight approval lifecycle (v2 design step 4): condition-blind
    // collect every command, validate against the built-in blacklist and the
    // captured `permissions.shell-commands`,
    // and route the remainder through a single batched prompt. The
    // resulting set becomes the execution membership source so the
    // pipeline never prompts per directive and never executes a command
    // before the full approval set is known. Skipped when shell expansion
    // is disabled (nothing to approve) and the per-`::shell` per-shell-block
    // stages never need to gate against an approval set.
    use darkmatter::markdown::compose::ComposeOperation;
    let options = compose_request.options();
    let preflight_failed = |e: darkmatter::markdown::compose::ShellExpansionError, compose_request: &ComposeRequest, pending_triggers: &mut PendingTriggerWarnings| {
        let mut warnings = compose_request.options().take_preflight_failure_warnings();
        pending_triggers.merge_into(&mut warnings);
        match sink {
            Some(sink) => sink.warnings(&warnings),
            None => report_failure_trigger_warnings(&warnings, preflight_blocked(&e), entries),
        }
        let error = preflight_approval_error(e);
        // The walk is condition-blind, so it can stop at an inclusion the
        // reference check left out with its block; the passive checks then
        // join the stop's report.
        match check_request
            .as_ref()
            .and_then(|check_request| combined::after_inclusion_stop(&md, check_request, policy, &error, &launch_dir, sink.is_some()))
        {
            Some(combined) => {
                if sink.is_none() && let Some(report) = &deferred_report {
                    // The combined stop already lists the reference warnings.
                    emit_reference_report(report, &launch_dir);
                }
                combined.deliver(sink, &launch_dir);
                ReportedExit(1).into()
            }
            None => {
                if sink.is_none() {
                    report_deferred_references(deferred_report.as_ref(), entries);
                }
                error
            }
        }
    };
    let slot_grants = if options.is_enabled(ComposeOperation::ShellExpansion)
        || options.is_enabled(ComposeOperation::ShellBlocks)
        || options.is_enabled(ComposeOperation::FrontmatterShellExpansion)
    {
        match md.compose_preflight_approvals(&compose_request, preflight_handler.clone()) {
            Ok(approvals) => {
                // A trigger only a child composition skips holds is reported
                // by this walk alone.
                pending_triggers.hold(&approvals.warnings);
                if cli.verbose > 0 && sink.is_none() {
                    eprintln!(
                        "pre-flight: {} discovered, {} whitelisted, {} approved",
                        approvals.stats.total_discovered,
                        approvals.stats.already_whitelisted,
                        approvals.stats.user_approved
                    );
                }
                // Reuse the graph the preflight walk already resolved so the
                // transclusion stage skips a redundant target-resolution pass
                // (v2 design "reuse the collection walk").
                compose_request = compose_request.map_options(|options| {
                    options
                        .with_pre_approved_commands(approvals.pre_approved_commands)
                        .with_preflight_graph(approvals.preflight_graph)
                });
                approvals.slot_grants
            }
            Err(e) => return Err(preflight_failed(e, &compose_request, &mut pending_triggers)),
        }
    } else {
        // No shell operation to approve, but a schema template's slot reads
        // are still asked about before anything resolves.
        match md.compose_slot_approvals(&compose_request, preflight_handler.clone()) {
            Ok(grants) => grants,
            Err(e) => return Err(preflight_failed(e, &compose_request, &mut pending_triggers)),
        }
    };
    compose_request = with_command_slot_session(compose_request, slot_grants, preflight_handler.clone());

    let (composed, mut report) = md.compose_with_warnings(&compose_request).map_err(|failure| {
        if sink.is_none() {
            report_deferred_references(deferred_report.as_ref(), entries);
        }
        report_compose_failure(*failure, deferred_report.as_ref(), &mut pending_triggers, sink, entries)
    })?;
    pending_triggers.merge_into(&mut report.warnings);
    if let Some(warning) = combined::empty_body_warning(&md, composed.content(), &report) {
        report.add_warning(warning);
    }
    if let Some(checked) = &deferred_report {
        drop_held_by_references(&mut report.warnings, checked);
    }
    if let Some(sink) = sink {
        sink.warnings(&report.warnings);
        if let Some(perf_report) = &report.perf {
            sink.perf_pipeline(perf_report);
        }
    }
    // The lifecycle surfaces' call warnings lead: their check ran first.
    report.warnings.splice(0..0, lifecycle_warnings);
    // Composition already stopped at a blocking warning reported before a
    // later stage or command; one reported by the last stages (an
    // undeclared read reconciled at the end, link normalization) stops the
    // command here, before the document is written. Effects are not undone.
    blocked_diagnostics(&blocking, &report.warnings, &[]).inspect_err(|_| {
        if sink.is_none() {
            report_deferred_references(deferred_report.as_ref(), entries);
        }
    })?;
    let compose_pipeline_dur = compose_start.map(|s| s.elapsed()).unwrap_or_default();
    perf_stage("compose pipeline", compose_pipeline_dur);

    // Verbose compose summary
    if cli.verbose > 0 && sink.is_none() {
        use biscuit_terminal::components::renderable::TerminalRenderable;
        use biscuit_terminal::prelude::{Status, StatusState};
        let terminal = entries.stderr_terminal();
        let status = Status::from_prose(format!(
            "Composed <b>{}</b> transclusions, <b>{}</b> interpolations, <b>{}</b> replacements",
            report.transclusions_applied,
            report.interpolations_applied,
            report.replacements_applied,
        ))
        .state(StatusState::Success);
        eprintln!("{}", status.render(terminal));
    }

    if cli.verbose > 1
        && sink.is_none()
        && let Some(perf_report) = &report.perf
    {
        use biscuit_terminal::components::renderable::TerminalRenderable;
        use biscuit_terminal::prelude::Status;
        let terminal = entries.stderr_terminal();
        for metric in &perf_report.metrics {
            let status = Status::from_prose(format!(
                "<dim>{:20}</dim> {:>8.2}ms",
                metric.stage.to_string(),
                metric.elapsed.as_secs_f64() * 1000.0
            ));
            eprintln!("{}", status.render(terminal));
        }
    }

    // The warnings follow the document, so a document that cannot be
    // written still delivers its skipped triggers with the failure.
    document.emit(&composed).inspect_err(|_| {
        if sink.is_none() {
            report_failure_trigger_warnings(&report.warnings, None, entries);
            report_deferred_references(deferred_report.as_ref(), entries);
        }
    })?;
    if sink.is_none() {
        report_compose_diagnostics(&report, deferred_report.as_ref(), entries);
    }

    let elapsed = cmd_start.map(|s| s.elapsed()).unwrap_or_default();
    perf_stage("elapsed", elapsed);
    // Emit perf report to stderr (after all other diagnostics)
    if perf && sink.is_none() {
        let cli_perf = CliComposePerfReport {
            load_input: load_input_dur,
            resolve_input: resolve_input_dur,
            capture_context: capture_context_dur,
            capture_context_details: options_ctx_ref.capture_timings().to_vec(),
            validate_references: validate_refs_dur,
            build_options: build_options_dur,
            compose_pipeline: compose_pipeline_dur,
            elapsed,
        };
        let rendered = format_compose_perf_report(&cli_perf, report.perf.as_ref(), entries.stderr_terminal());
        eprint!("\n{rendered}");
    }

    // Drop the context reference (only held for perf timings)
    drop(options_ctx_ref);

    Ok(())
}

/// `request` with the command's one schema-slot session attached: built from
/// the request (its data runtime, so slot reads join the command's read set;
/// its repository, home, and `--allow host=HOST` values), holding the
/// run-only `grants` pre-flight gave, and asking `handler` (present only on
/// an interactive, formatted run) about a computed target no grant decides.
pub(crate) fn with_command_slot_session(
    request: ComposeRequest,
    grants: Vec<darkmatter::markdown::schemas::slots::grants::Grant>,
    handler: Option<std::sync::Arc<dyn darkmatter::markdown::compose::shell_expansion::ShellApprovalHandler>>,
) -> ComposeRequest {
    use darkmatter::markdown::schemas::slots::SlotSession;
    let mut session = SlotSession::for_request(&request).with_run_grants(grants);
    if let Some(handler) = handler {
        session = session.with_handler(handler);
    }
    let session = std::sync::Arc::new(session);
    request.map_options(|options| options.with_slot_session(session))
}

/// `request` with a reference-check schema-slot session attached, for a
/// command that checks references without composing (`md graph`, `md
/// validate refs`): a template resolves with the automatic and persisted
/// grants only, nothing is ever asked, and a template a read nobody granted
/// stops is deferred, as the check defers any value only composition can
/// judge.
pub(crate) fn with_reference_check_slot_session(request: ComposeRequest) -> ComposeRequest {
    use darkmatter::markdown::schemas::slots::{SessionMode, SlotSession};
    let session = std::sync::Arc::new(SlotSession::for_request(&request).with_mode(SessionMode::ReferenceCheck));
    request.map_options(|options| options.with_slot_session(session))
}

/// How `md compose` writes the composed document.
pub(crate) struct ComposedDocument<'a> {
    pub(crate) show: bool,
    pub(crate) include_frontmatter: bool,
    /// A data output: the document goes into its envelope instead of stdout,
    /// and the warnings into its diagnostics.
    pub(crate) sink: Option<&'a ReportSink>,
}

impl ComposedDocument<'_> {
    /// The composed Markdown, which is what every output carries.
    pub(crate) fn artifact(&self, composed: &Markdown) -> OutputArtifact {
        let content = if self.include_frontmatter {
            composed.as_string()
        } else {
            // Frontmatter drives the pipeline; once composition is complete, discard it.
            composed.content().to_string()
        };
        OutputArtifact {
            content: darkmatter::markdown::render_tree::embedded::without_embedded_metadata(&content),
            extension: "md",
            label: "markdown",
        }
    }

    fn emit(&self, composed: &Markdown) -> Result<()> {
        let artifact = self.artifact(composed);
        if let Some(sink) = self.sink {
            sink.document(artifact.content);
            return Ok(());
        }
        println!("{}", artifact.content);
        if self.show {
            open_output_artifact(&artifact)?;
        }
        Ok(())
    }
}

/// The outcome of reference validation before composition.
pub(crate) enum ReferenceCheck {
    /// Nothing to report; the totals of what it checked.
    Clean(ReferenceSummary),
    /// Issues that never fail the run, reported after the content.
    Report(darkmatter::markdown::reference::validate::ReferenceValidationReport),
    /// `selected` indexes the issue that stopped composition in the report's
    /// existing order, after applying recovery and denial policy.
    Refused { report: ReferenceValidationReport, selected: usize },
}

/// Validates references with the same request composition will use, so
/// interpolation inside transclusion targets resolves as it will compose:
/// on a lifecycle run, the state `initialize` left ([`Initialized`]).
///
/// An error `policy` does not recover refuses the document (an allowance
/// recovers a missing target only, never an invalid or unreadable one), and
/// so does a reported issue its blocking policy selects. The direct and the
/// lifecycle route both decide here.
///
/// The check is passive: body `::shell` directives stay unexpanded, because
/// running one here would be an effect ahead of the shell-approval walk and
/// its policy stop (a lifecycle request already carries the document's
/// approvals), and would run it again when the document composes.
///
/// ## Errors
///
/// The check could not run: a document it had to prepare failed, or a file
/// reference is invalid. That is a composition failure, never a clean result.
pub(crate) fn check_references(md: &Markdown, state: &Initialized, policy: &ResolvedPolicy) -> Result<ReferenceCheck> {
    use darkmatter::markdown::compose::expression::Severity;
    use darkmatter::markdown::compose::policy::missing_reference_code;
    use darkmatter::markdown::reference::validate::{ReferenceIssueCode, ReferenceSeverity};

    let report = reference_report(md, state.request())?;
    let has_errors = report.issues.iter().any(|i| i.severity == ReferenceSeverity::Error);
    if let Some(selected) = report
        .issues
        .iter()
        .position(|i| i.severity == ReferenceSeverity::Error && !recovers_missing(policy, i))
    {
        return Ok(ReferenceCheck::Refused { report, selected });
    }
    // Warnings (a missing link inside inserted data, a link with an empty
    // target) never fail the run unless denied; report them after the content.
    let has_warnings = report.issues.iter().any(|i| i.is_reported_warning());
    let blocking = policy.blocking_policy();
    let blocked = report.issues.iter().position(|issue| {
        let severity = match issue.severity {
            ReferenceSeverity::Error => Severity::Error,
            ReferenceSeverity::Warning if issue.is_reported_warning() => Severity::Warning,
            // Not reported, so never blocking.
            ReferenceSeverity::Warning | ReferenceSeverity::Info => return false,
        };
        let code = matches!(issue.code, ReferenceIssueCode::MissingLocalTarget | ReferenceIssueCode::EmptyTarget)
            .then(|| missing_reference_code(issue.kind))
            .flatten();
        blocking.blocks_classified(code, darkmatter::user_events::document_reference::classification(issue), severity)
    });
    if let Some(selected) = blocked {
        return Ok(ReferenceCheck::Refused { report, selected });
    }
    if has_errors || has_warnings {
        return Ok(ReferenceCheck::Report(report));
    }
    Ok(ReferenceCheck::Clean(ReferenceSummary::from_report(&report)))
}

/// The passive reference report of `md` under `request`
/// ([`ComposeOptions::for_reference_check`]).
///
/// ## Errors
///
/// As [`check_references`].
fn reference_report(
    md: &Markdown,
    request: &ComposeRequest,
) -> Result<darkmatter::markdown::reference::validate::ReferenceValidationReport> {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
    let passive = request.clone().map_options(ComposeOptions::for_reference_check);
    let val_options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&passive));
    md.validate_references(val_options).map_err(compose_error)
}

/// [`reference_report`], or `None` when the check could not run.
fn validate(md: &Markdown, request: &ComposeRequest) -> Option<darkmatter::markdown::reference::validate::ReferenceValidationReport> {
    reference_report(md, request).ok()
}

/// Delivers the warnings of a reference check that refused the document:
/// those held so far, its skipped triggers, and those its preparation found,
/// which composition would have reported had it run.
pub(crate) fn deliver_refused_check_warnings(
    report: &darkmatter::markdown::reference::validate::ReferenceValidationReport,
    pending_triggers: &mut PendingTriggerWarnings,
    sink: Option<&ReportSink>,
    entries: &StderrEntries,
) {
    let mut warnings = report.earlier_warnings.clone();
    pending_triggers.hold(&report.trigger_warnings);
    pending_triggers.merge_into(&mut warnings);
    match sink {
        Some(sink) => sink.warnings(&warnings),
        None => report_failure_trigger_warnings(&warnings, None, entries),
    }
}

/// Delivers what the failed reference check `error` had found before it
/// stopped: the warnings held so far and those of the documents it prepared.
pub(crate) fn deliver_check_failure_warnings(
    error: &color_eyre::eyre::Report,
    request: &ComposeRequest,
    pending_triggers: &mut PendingTriggerWarnings,
    sink: Option<&ReportSink>,
    entries: &StderrEntries,
) {
    let mut warnings = request.options().take_preflight_failure_warnings();
    pending_triggers.merge_into(&mut warnings);
    match sink {
        Some(sink) => sink.warnings(&warnings),
        None => {
            let blocking = error
                .chain()
                .find_map(|cause| cause.downcast_ref::<darkmatter::markdown::MarkdownError>())
                .and_then(darkmatter::markdown::MarkdownError::blocked_diagnostics);
            report_failure_trigger_warnings(&warnings, blocking, entries);
        }
    }
}

/// Fails with the warnings of `warnings` that `blocking` selects, carrying
/// the rest as earlier warnings.
///
/// ## Errors
///
/// [`MarkdownError::BlockedDiagnostics`](darkmatter::markdown::MarkdownError::BlockedDiagnostics)
/// when any warning blocks.
pub(crate) fn blocked_diagnostics(
    blocking: &darkmatter::markdown::compose::policy::BlockingPolicy,
    warnings: &[darkmatter::markdown::compose::ComposeWarning],
    earlier: &[darkmatter::markdown::compose::ComposeWarning],
) -> Result<()> {
    let selected = blocking.blocking(warnings);
    if selected.is_empty() {
        return Ok(());
    }
    let earlier = earlier
        .iter()
        .chain(warnings.iter().filter(|warning| !blocking.blocks_warning(warning)))
        .cloned()
        .collect();
    Err(compose_error(darkmatter::markdown::MarkdownError::BlockedDiagnostics {
        blocking: selected.into_iter().cloned().collect(),
        earlier,
    }))
}

/// The report of `report`'s broken references for stderr, empty when it has
/// none: compose has no success case to announce, and warnings are reported
/// as entries of their own ([`StderrEntries::references`]).
pub(crate) fn render_reference_report(
    report: &darkmatter::markdown::reference::validate::ReferenceValidationReport,
    launch_dir: &Path,
) -> String {
    use darkmatter::markdown::reference::validate::ValidationReportView;
    if report.error_count() == 0 {
        return String::new();
    }
    let view = ValidationReportView::new(report.clone()).with_timestamps(crate::output::timestamps_enabled())
        .with_launch_dir(launch_dir)
        .with_records(darkmatter::findings::ReferenceRecords::Compose);
    let mut rendered = stderr_report(&view);
    rendered.push('\n');
    rendered
}

/// Writes [`render_reference_report`] to stderr after a blank line, as every
/// batch of findings is; nothing for an empty one.
pub(crate) fn emit_reference_report(report: &ReferenceValidationReport, launch_dir: &Path) {
    let rendered = render_reference_report(report, launch_dir);
    if !rendered.is_empty() {
        eprint!("\n{rendered}");
    }
}

/// Gives each recovered inclusion its existing diagnostic remedy in the
/// plain reference report. A refusal and the standalone reference views
/// retain their existing detail rows.
pub(crate) fn add_recovered_reference_hints(report: &mut ReferenceValidationReport) {
    use darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostic;
    use darkmatter::markdown::reference::types::ReferenceKind;
    use darkmatter::markdown::reference::validate::ReferenceSeverity;

    for issue in &mut report.issues {
        if issue.kind == ReferenceKind::Transclusion && issue.severity == ReferenceSeverity::Error
            && issue.is_missing_target() && issue.detail.is_none()
        {
            issue.detail = reference_issue_diagnostic(issue).hint;
        }
    }
}

/// Maps a composition failure to the report `md` prints.
///
/// Shell refusals and failures retain the typed records shared by terminal,
/// data, and lifecycle output. A configuration failure keeps its own report.
pub(crate) fn compose_error(e: darkmatter::markdown::MarkdownError) -> color_eyre::eyre::Report {
    use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
    if let darkmatter::markdown::MarkdownError::ShellExpansion(inner) = &e {
        use darkmatter::markdown::compose::ShellExpansionError;
        let document = !matches!(**inner, ShellExpansionError::Config(_));
        let diagnostics = error_diagnostics(&e);
        let failure = ClassifiedFailure::report(shell_compose_error(e), diagnostics);
        return if document { ClassifiedFailure::about_document(failure) } else { failure };
    }
    if let darkmatter::markdown::MarkdownError::Collection(inner) = e {
        return crate::collection_failure::CollectionFailure::new(*inner).into();
    }
    e.into()
}

fn shell_compose_error(e: darkmatter::markdown::MarkdownError) -> color_eyre::eyre::Report {
    use darkmatter::markdown::MarkdownError::ShellExpansion;
    use darkmatter::markdown::compose::ShellExpansionError;

    match e {
        ShellExpansion(inner) => match *inner {
            ShellExpansionError::ExecutionFailed {
                command,
                code,
                stderr,
                origin,
                ..
            } => {
                let detail = stderr.trim();
                if detail.is_empty() {
                    eyre!("Shell command failed (exit {code}) at {origin}: '{command}'")
                } else {
                    eyre!(
                        "Shell command failed (exit {code}) at {origin}: '{command}'\n{detail}"
                    )
                }
            }
            ShellExpansionError::CommandNotFound { command, origin, .. } => {
                eyre!(
                    "Command not found: '{command}' ({origin})\n\
                     Ensure '{command}' is installed and available on your PATH."
                )
            }
            ShellExpansionError::Timeout {
                command,
                timeout,
                origin,
                ..
            } => {
                eyre!("Shell command timed out after {timeout:?} at {origin}: '{command}'")
            }
            ShellExpansionError::Blacklisted {
                command,
                reason,
                origin,
                ..
            } => {
                eyre!("Blocked command at {origin}: '{command}'\nReason: {reason}")
            }
            ShellExpansionError::Denied { command, origin, .. } => {
                eyre!("Command denied at {origin}: '{command}'")
            }
            ShellExpansionError::ApprovalRequired {
                command,
                save_target,
                exclusion,
                suggested_rules,
                ..
            } => approval_required_report(&command, save_target.as_deref().map(std::path::PathBuf::as_path), exclusion.as_deref(), &suggested_rules),
            ShellExpansionError::Config(error) => configuration_refusal(&error),
            other => eyre!("{other}"),
        },
        other => other.into(),
    }
}

/// The skipped-trigger warnings (`dm.schema.invalid_trigger`) and unsaved
/// approvals (`dm.config.not_saved`) a failed composition found before it
/// failed, on stderr ahead of the error, so the failure does not hide them.
/// Those the error itself shows as blocking are left to it. Other warning
/// families keep their success-only delivery.
pub(crate) fn report_failure_trigger_warnings(
    warnings: &[darkmatter::markdown::compose::ComposeWarning],
    blocking: Option<&[darkmatter::markdown::compose::ComposeWarning]>,
    entries: &StderrEntries,
) {
    use darkmatter::markdown::schemas::SCHEMA_INVALID_TRIGGER_CODE;

    let blocking = blocking.unwrap_or_default();
    entries.warnings(warnings.iter().filter(|warning| {
        let held = matches!(
            warning.code.as_deref(),
            Some(SCHEMA_INVALID_TRIGGER_CODE | darkmatter::config::load::CONFIG_NOT_SAVED_CODE)
        );
        held && !blocking.iter().any(|shown| shown.code == warning.code && shown.message == warning.message)
    }));
}

/// The skipped-trigger warnings (`dm.schema.invalid_trigger`) a pass found
/// ahead of the report that delivers the invocation's warnings: reference
/// validation, the lifecycle call check, the lifecycle bootstrap, the
/// `--shell` walk, and the shell-approval walk; and the shell-approval walk's
/// `dm.config.not_saved` warnings (an "always allow" rule it could not save).
/// A run that stops before that report delivers them itself; a report that
/// does arrive carries each trigger, and each unsaved rule, once, whichever
/// passes found it.
#[derive(Default)]
pub(crate) struct PendingTriggerWarnings(Vec<darkmatter::markdown::compose::ComposeWarning>);

/// What makes two held warnings the same: a trigger's source, or the
/// message of an approval that was not saved.
fn held_identity(warning: &darkmatter::markdown::compose::ComposeWarning) -> Option<String> {
    if let Some(trigger) = warning.invalid_trigger_source() {
        return Some(format!("trigger\u{0}{trigger:?}"));
    }
    (warning.code.as_deref() == Some(darkmatter::config::load::CONFIG_NOT_SAVED_CODE))
        .then(|| format!("not-saved\u{0}{}", warning.message))
}

impl PendingTriggerWarnings {
    /// Holds the trigger and not-saved warnings in `warnings` not already
    /// held.
    pub(crate) fn hold(&mut self, warnings: &[darkmatter::markdown::compose::ComposeWarning]) {
        for warning in warnings {
            if let Some(identity) = held_identity(warning)
                && !self.0.iter().any(|held| held_identity(held).as_ref() == Some(&identity))
            {
                self.0.push(warning.clone());
            }
        }
    }

    /// Puts the held warnings that `warnings` does not already carry ahead
    /// of it, which then delivers them; nothing stays held.
    pub(crate) fn merge_into(&mut self, warnings: &mut Vec<darkmatter::markdown::compose::ComposeWarning>) {
        let missing = Self::missing_from(std::mem::take(&mut self.0), warnings);
        warnings.splice(0..0, missing);
    }

    /// Delivers the held warnings, for a run that ends before a report
    /// carries them. Those `blocking` shows as the failure are left to it.
    pub(crate) fn deliver(
        &mut self,
        sink: Option<&ReportSink>,
        blocking: Option<&[darkmatter::markdown::compose::ComposeWarning]>,
        entries: &StderrEntries,
    ) {
        let held = std::mem::take(&mut self.0);
        match sink {
            Some(sink) => sink.warnings(&held),
            None => report_failure_trigger_warnings(&held, blocking, entries),
        }
    }

    fn missing_from(
        candidates: Vec<darkmatter::markdown::compose::ComposeWarning>,
        present: &[darkmatter::markdown::compose::ComposeWarning],
    ) -> Vec<darkmatter::markdown::compose::ComposeWarning> {
        candidates
            .into_iter()
            .filter(|candidate| {
                let identity = held_identity(candidate);
                !present.iter().any(|warning| held_identity(warning) == identity)
            })
            .collect()
    }
}

/// The blocking warnings a failed preflight walk stopped at, if it stopped
/// at any.
pub(crate) fn preflight_blocked(
    error: &darkmatter::markdown::compose::ShellExpansionError,
) -> Option<&[darkmatter::markdown::compose::ComposeWarning]> {
    match error {
        darkmatter::markdown::compose::ShellExpansionError::Preflight(inner) => inner.blocked_diagnostics(),
        _ => None,
    }
}

/// Delivers the warnings found before composition stopped. A policy error
/// carries its earlier warnings too, so reconcile that batch before it is
/// projected into diagnostics.
pub(crate) fn report_compose_failure(
    mut failure: ComposeFailure,
    checked: Option<&ReferenceValidationReport>,
    pending: &mut PendingTriggerWarnings,
    sink: Option<&ReportSink>,
    entries: &StderrEntries,
) -> color_eyre::eyre::Report {
    pending.merge_into(&mut failure.warnings);
    if let Some(checked) = checked {
        drop_held_by_references(&mut failure.warnings, checked);
    }
    if let Some(sink) = sink {
        // The sink already holds the reference check's rows, so the policy
        // error's own copies of the warnings it carries add nothing.
        sink.warnings(&failure.warnings);
        return compose_error(failure.error);
    }
    report_failure_trigger_warnings(&failure.warnings, failure.error.blocked_diagnostics(), entries);
    compose_error(failure.error)
}

/// Removes from `warnings` (one composition's report) each warning the
/// reference check's reported rows in `checked` already hold: composition's
/// warning about an inclusion it removed, which the check reported at the
/// same occurrence. A [`FindingSink`](darkmatter::findings::FindingSink)
/// decides, by the records' identities, so repeated occurrences stay apart;
/// a formatted run then prints the reference report and the warnings left,
/// and a data run's sink would merge them the same way.
pub(crate) fn drop_held_by_references(
    warnings: &mut Vec<darkmatter::markdown::compose::ComposeWarning>,
    checked: &ReferenceValidationReport,
) {
    use darkmatter::findings::{FindingSink, Subject, number_rendered};
    use darkmatter::markdown::compose::report_diagnostics::{reference_issue_diagnostics, warning_diagnostics};
    use darkmatter::markdown::reference::validate::ReferenceSeverity;
    let reported = checked
        .issues
        .iter()
        .filter(|issue| issue.severity == ReferenceSeverity::Error || issue.is_reported_warning());
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document(String::new(), None));
    let held = sink.push_all(subject, reference_issue_diagnostics(reported));
    if held.is_empty() {
        return;
    }
    let mut records = warning_diagnostics(warnings.iter());
    // A warning no producer identified keeps its own row, as printed.
    number_rendered(records.iter_mut());
    let mut new = sink.push_all(subject, records).into_iter().map(|id| !held.contains(&id));
    warnings.retain(|_| new.next().unwrap_or(true));
}

/// The compose warnings and deferred validation issues, on stderr after the
/// content.
pub(crate) fn report_compose_diagnostics(
    report: &darkmatter::markdown::compose::ComposeReport,
    deferred_report: Option<&ReferenceValidationReport>,
    entries: &StderrEntries,
) {
    entries.warnings(&report.warnings);
    report_deferred_references(deferred_report, entries);
}

/// An accepted reference check still has authored findings to report, even
/// if composition stops later.
pub(crate) fn report_deferred_references(deferred_report: Option<&ReferenceValidationReport>, entries: &StderrEntries) {
    if let Some(report) = deferred_report {
        emit_reference_report(report, &entries.launch_dir);
        entries.references(report);
    }
}

/// Where a formatted `md compose` run shows its document's findings: log
/// entries on stderr, with paths under the launch directory relative to it.
/// A record that names no file takes the run's document, as a data output's
/// [`ReportSink`] gives it.
///
/// Every batch passes through one [`FindingSink`](darkmatter::findings::FindingSink),
/// as a data output's does: a record an earlier batch already showed under
/// the same identity (a policy stop's earlier warnings, a skipped trigger
/// delivered ahead of the failure) is not shown again, while a batch's own
/// repeated rows stay apart.
///
/// Stderr's terminal is detected once, when first needed, and shared with
/// the run's other stderr rendering ([`Self::stderr_terminal`]).
#[derive(Debug)]
pub(crate) struct StderrEntries {
    launch_dir: PathBuf,
    document: Option<PathBuf>,
    shown: std::cell::RefCell<(darkmatter::findings::FindingSink, darkmatter::findings::SubjectId, Vec<darkmatter::findings::FindingId>)>,
    /// Stderr's terminal, the one entries render with, and the timestamp preference.
    terminals: std::cell::OnceCell<(biscuit_terminal::terminal::Terminal, biscuit_terminal::terminal::Terminal, bool)>,
}

impl StderrEntries {
    pub(crate) fn new(launch_dir: &Path, source: Option<&darkmatter::markdown::compose::ComposeSource>) -> Self {
        let mut sink = darkmatter::findings::FindingSink::new();
        let subject = sink.register_subject(darkmatter::findings::Subject::document(String::new(), None));
        Self {
            launch_dir: launch_dir.to_path_buf(),
            document: source.and_then(darkmatter::markdown::compose::ComposeSource::document_path),
            shown: std::cell::RefCell::new((sink, subject, Vec::new())),
            terminals: std::cell::OnceCell::new(),
        }
    }

    fn terminals(&self) -> &(biscuit_terminal::terminal::Terminal, biscuit_terminal::terminal::Terminal, bool) {
        self.terminals.get_or_init(|| {
            let environment = crate::output::OutputEnvironment::detect();
            let terminal = environment.stderr_terminal();
            let entry = environment.entry_terminal(terminal.clone(), false);
            (terminal, entry, environment.timestamps)
        })
    }

    /// The run's stderr [`Terminal`](biscuit_terminal::terminal::Terminal),
    /// for its status lines.
    pub(crate) fn stderr_terminal(&self) -> &biscuit_terminal::terminal::Terminal {
        &self.terminals().0
    }

    /// Writes `records` to stderr as log entries; nothing for none.
    fn emit(&self, records: &[darkmatter::findings::Diagnostic]) {
        if records.is_empty() {
            return;
        }
        let (_, terminal, timestamps) = self.terminals();
        let text = crate::output::document_entries_text_with_timestamps(records, Some(&self.launch_dir), terminal, *timestamps);
        eprintln!("\n{}", crate::output::stderr_text(text));
    }

    /// Shows the records of `records` no earlier batch showed; nothing for
    /// none.
    pub(crate) fn records(&self, mut records: Vec<darkmatter::findings::Diagnostic>) {
        darkmatter::markdown::compose::report_diagnostics::with_document_fallback(&mut records, self.document.as_deref());
        self.show(records);
    }

    /// Shows the reported warnings of the reference check `report` (a
    /// missing link inside text an expression inserted, a link with an
    /// empty target): compose's reference view lists errors only
    /// ([`render_reference_report`]), so each warning is an entry of its
    /// own. Its errors count as shown, so a later failure that repeats one
    /// (composition's warning about an inclusion it removed) adds nothing.
    pub(crate) fn references(&self, report: &ReferenceValidationReport) {
        use darkmatter::markdown::reference::validate::ReferenceSeverity;
        let reported: Vec<_> =
            report.issues.iter().filter(|issue| issue.severity == ReferenceSeverity::Error || issue.is_reported_warning()).collect();
        let warning: Vec<bool> = reported.iter().map(|issue| issue.severity != ReferenceSeverity::Error).collect();
        let records = darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostics(reported);
        let fresh = self.fresh(records);
        let shown: Vec<_> = fresh.into_iter().zip(warning).filter_map(|(record, warning)| record.filter(|_| warning)).collect();
        self.emit(&shown);
    }

    fn show(&self, records: Vec<darkmatter::findings::Diagnostic>) {
        let fresh: Vec<_> = self.fresh(records).into_iter().flatten().collect();
        self.emit(&fresh);
    }

    /// Records `records` as one batch; each is `None` when an earlier batch
    /// already held it.
    fn fresh(&self, mut records: Vec<darkmatter::findings::Diagnostic>) -> Vec<Option<darkmatter::findings::Diagnostic>> {
        darkmatter::findings::number_rendered(records.iter_mut());
        let mut shown = self.shown.borrow_mut();
        let (sink, subject, seen) = &mut *shown;
        let ids = sink.push_all(*subject, records.clone());
        let new: Vec<bool> = ids.iter().map(|id| !seen.contains(id)).collect();
        seen.extend(ids);
        records.into_iter().zip(new).map(|(record, new)| new.then_some(record)).collect()
    }

    /// Shows `warnings` as their published records.
    pub(crate) fn warnings<'w>(&self, warnings: impl IntoIterator<Item = &'w darkmatter::markdown::compose::ComposeWarning>) {
        self.records(darkmatter::markdown::compose::report_diagnostics::warning_diagnostics(warnings));
    }

    /// Shows the typed document failure `error` and ends the run as
    /// [`ReportedExit`]; any other error is returned unchanged, for `main`
    /// to report.
    pub(crate) fn failure(&self, error: color_eyre::eyre::Report) -> color_eyre::eyre::Report {
        if self.document_failure(&error) { ReportedExit(1).into() } else { error }
    }

    /// Shows `error` when it is a typed document failure
    /// ([`document_failure_records`](crate::output::report::document_failure_records)),
    /// and says whether it was one.
    pub(crate) fn document_failure(&self, error: &color_eyre::eyre::Report) -> bool {
        match crate::output::report::document_failure_records(error, self.document.as_deref()) {
            Some(records) => {
                self.show(records);
                true
            }
            None => false,
        }
    }
}

fn apply_compose_baseline_schema(
    options: ComposeOptions,
    baseline_schema: Option<&PathBuf>,
    no_baseline_schema: bool,
    request: &MdRequest,
) -> Result<ComposeOptions> {
    Ok(match compose_baseline(baseline_schema, no_baseline_schema, request)? {
        ComposeBaseline::None => options,
        ComposeBaseline::Custom(schema) => options.with_baseline_schema(schema),
        ComposeBaseline::Darkmatter => options.with_darkmatter_baseline_schema(),
    })
}

/// The baseline `md compose` selected.
enum ComposeBaseline {
    None,
    Custom(simplified_schema::SchemaRoot),
    Darkmatter,
}

/// Selects the baseline: `--disable baseline-schema`, then `--baseline-schema`,
/// then a disabling [`NO_BASELINE_SCHEMA_ENV`], then the built-in one. Unlike
/// `md schema validate`, `BASELINE_SCHEMA` selects nothing here.
fn compose_baseline(baseline_schema: Option<&PathBuf>, no_baseline_schema: bool, request: &MdRequest) -> Result<ComposeBaseline> {
    if no_baseline_schema {
        return Ok(ComposeBaseline::None);
    }

    if let Some(path) = baseline_schema {
        let resolved = resolve_file_path(path, request.launch_context()?)?;
        // Read as the schema resolver reads a source, so a completion's read-once
        // accounting sees it.
        // The record's location names the baseline file; the detail carries a
        // typed token and the OS's or YAML parser's own words.
        let baseline_failure = |error: color_eyre::eyre::Report, code: &str, detail: serde_json::Value, position: Option<(usize, usize)>| {
            use darkmatter::findings::{Diagnostic, DiagnosticSource, Severity};
            let mut record = Diagnostic::projected("dm.schema.baseline", Severity::Error, error.to_string(), None);
            record.source = Some(DiagnosticSource {
                file: Some(resolved.clone()), line: position.map(|at| at.0), column: position.map(|at| at.1),
                section: None, inserted: false,
            });
            darkmatter::user_events::document::attach(&mut record, code, detail, true);
            ClassifiedFailure::about_document(ClassifiedFailure::located(error, vec![record]))
        };
        let raw = simplified_schema::resolve::buffers::read_to_string(&resolved)
            .map_err(|error| {
                let detail = serde_json::json!({"reason": "baseline_unreadable", "os_error": error.to_string()});
                baseline_failure(
                    eyre!(error).wrap_err(format!("Failed to read baseline schema: {}", resolved.display())),
                    "schema/not-readable", detail, None,
                )
            })?;
        let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(&raw).map_err(|error: serde_yaml_ng::Error| {
            let position = error.location().map(|at| (at.line(), at.column()));
            let detail = serde_json::json!({"reason": "baseline_yaml", "parser_message": error.to_string()});
            baseline_failure(
                eyre!(error).wrap_err(format!("Failed to parse baseline schema YAML: {}", resolved.display())),
                "schema/malformed", detail, position,
            )
        })?;
        let schema_value = yaml.get("$schema").unwrap_or(&yaml);
        let schema = simplified_schema::parse_yaml_schema(schema_value).map_err(|error| {
            let records = darkmatter::markdown::compose::report_diagnostics::schema_error_diagnostics(&error, &resolved)
                .expect("typed schema parsing always produces definition diagnostics");
            ClassifiedFailure::about_document(ClassifiedFailure::located(
                eyre!(error).wrap_err(format!("Invalid baseline schema: {}", resolved.display())), records,
            ))
        })?;
        return Ok(ComposeBaseline::Custom(schema));
    }

    if disables_baseline_schema(request.snapshot().env().get(NO_BASELINE_SCHEMA_ENV).map(String::as_str)) {
        return Ok(ComposeBaseline::None);
    }

    Ok(ComposeBaseline::Darkmatter)
}

/// The schema entry point composition assembles for the baseline flags given, at
/// the launch context, for a caller with no use for a whole compose request.
///
/// ## Errors
///
/// As composition refuses the same baseline.
pub(crate) fn compose_baseline_schemas(baseline_schema: Option<&PathBuf>, no_baseline_schema: bool, request: &MdRequest) -> Result<darkmatter::markdown::schemas::DarkmatterSchemas> {
    let schemas = darkmatter::markdown::schemas::DarkmatterSchemas::new(request.launch_context()?.clone());
    Ok(match compose_baseline(baseline_schema, no_baseline_schema, request)? {
        ComposeBaseline::None => schemas,
        ComposeBaseline::Custom(schema) => schemas.with_baseline(schema)?,
        ComposeBaseline::Darkmatter => schemas.with_darkmatter_baseline_json_schema()?,
    })
}

/// Environment variable whose truthy value switches the embedded baseline
/// schema off; see [`disables_baseline_schema`] for the accepted values.
pub(crate) const NO_BASELINE_SCHEMA_ENV: &str = "DARKMATTER_NO_BASELINE_SCHEMA";

/// Reads [`NO_BASELINE_SCHEMA_ENV`] from the live process environment, for
/// `md clean`. Every other route reads the variable from its captured request and
/// applies [`disables_baseline_schema`] to that value.
pub(crate) fn env_disables_baseline_schema() -> bool {
    disables_baseline_schema(std::env::var(NO_BASELINE_SCHEMA_ENV).ok().as_deref())
}

/// Whether a [`NO_BASELINE_SCHEMA_ENV`] value disables the baseline schema.
///
/// Exactly `1`, `true`, `TRUE`, `yes`, and `YES` disable it; every other
/// value, including other casings and padded spellings, and an absent
/// variable leave it on.
pub(crate) fn disables_baseline_schema(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true" | "TRUE" | "yes" | "YES"))
}

fn print_shell_command_report(
    commands: &[darkmatter::markdown::compose::shell_expansion::ShellCommandEntry],
) {
    if commands.is_empty() {
        println!("No shell commands discovered.");
        return;
    }

    println!("Shell commands discovered: {}", commands.len());
    println!();
    println!("| Command | Source | Origin |");
    println!("| --- | --- | --- |");

    for command in commands {
        println!(
            "| {} | {} | {} |",
            escape_table_cell(&command.normalized),
            escape_table_cell(&command.source_file.display().to_string()),
            escape_table_cell(&command.origin.to_string()),
        );
    }
}

/// Reports the ICMP probes the document graph could send.
///
/// Printed alongside the shell approval candidates because both answer the
/// same question: which effects would a compose run perform. `Granted` is
/// whether an existing `--allow host=HOST` entry already permits the target; an
/// ungranted probe is the one that needs a new grant.
fn print_icmp_effect_report(probes: &[darkmatter::markdown::compose::PlannedIcmpProbe]) {
    println!();
    if probes.is_empty() {
        println!("No ICMP probes discovered.");
        return;
    }

    println!("ICMP probes discovered: {}", probes.len());
    println!();
    println!("| Function | Target | Timeout (ms) | Attempts | Granted |");
    println!("| --- | --- | --- | --- | --- |");

    for probe in probes {
        println!(
            "| {} | {} | {} | {} | {} |",
            escape_table_cell(&probe.function),
            escape_table_cell(&probe.target.to_string()),
            probe.timeout.as_millis(),
            probe.attempts,
            probe.granted,
        );
    }
}

fn escape_table_cell(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('\n', " ")
}

/// The non-interactive report for a command that needs approval.
///
/// For a command no rule covers, the rules are the ones its approval prompt
/// would offer (exact bytes, template shape, program prefixes), each a
/// `permissions.shell-commands` entry that approves it. For a command an
/// exclusion matches, no rule helps: the report names the exclusion, and the
/// command runs only when approved interactively.
fn approval_required_report(
    command: &str,
    save_target: Option<&std::path::Path>,
    exclusion: Option<&darkmatter::config::permissions::PolicyExclusion>,
    rules: &darkmatter::markdown::compose::shell_expansion::template::SuggestedRules,
) -> color_eyre::eyre::Report {
    // Backslash-escape backslashes and underscores so Prose (used by `main`
    // to render error chains) neither consumes a key's `\\` escapes nor reads
    // `_..._` in paths or command names as italic markdown: a printed rule
    // must copy into the configuration byte for byte.
    let escape_prose = |s: &str| s.replace('\\', "\\\\").replace('_', "\\_");
    if let Some(exclusion) = exclusion {
        return eyre!(
            "Approval required for '{}': it is excluded by '{}' in {}.\nAn excluded command runs only when approved interactively.",
            escape_prose(command),
            escape_prose(&exclusion.entry),
            escape_prose(&exclusion.file.display().to_string()),
        );
    }
    if rules.is_empty() {
        return eyre!("Approval required for '{}'.", escape_prose(command));
    }
    let file = save_target.map_or_else(|| "your `~/.darkmatter.yaml`".to_string(), |path| path.display().to_string());
    eyre!(
        "Approval required for '{}'.\nTo allow in non-interactive mode, add one of these to `permissions.shell-commands` in {}:\n{}",
        escape_prose(command),
        escape_prose(&file),
        escape_prose(&rules.render()),
    )
}

/// Keeps the pre-flight approval verdict available to every compose reader.
pub(crate) fn preflight_approval_error(
    err: darkmatter::markdown::compose::ShellExpansionError,
) -> color_eyre::eyre::Report {
    use darkmatter::markdown::compose::ShellExpansionError;
    use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
    if matches!(err, ShellExpansionError::Preflight(_)) {
        return preflight_approval_message(err);
    }
    let document = !matches!(err, ShellExpansionError::Config(_));
    let diagnostics = error_diagnostics(&err);
    let failure = ClassifiedFailure::report(preflight_approval_message(err), diagnostics);
    if document { ClassifiedFailure::about_document(failure) } else { failure }
}

fn preflight_approval_message(err: darkmatter::markdown::compose::ShellExpansionError) -> color_eyre::eyre::Report {
    use darkmatter::markdown::compose::ShellExpansionError;
    match err {
        // A rich error surfaced during pre-flight (transform parse, ctx merge,
        // schema validation, remote fetch, …). Convert the inner MarkdownError
        // straight to a report so `main`'s BlockError path renders its styled
        // block, identical to the `compose_with` failure path.
        ShellExpansionError::Preflight(inner) => compose_error(*inner),
        ShellExpansionError::Blacklisted {
            command,
            reason,
            origin,
            ..
        } => eyre!("Blocked command at {origin}: '{command}'\nReason: {reason}"),
        ShellExpansionError::Denied { command, origin, .. } => {
            eyre!("Command denied at {origin}: '{command}'")
        }
        ShellExpansionError::ApprovalRequired {
            command,
            save_target,
            exclusion,
            suggested_rules,
            ..
        } => approval_required_report(&command, save_target.as_deref().map(std::path::PathBuf::as_path), exclusion.as_deref(), &suggested_rules),
        ShellExpansionError::Config(error) => configuration_refusal(&error),
        other => eyre!("{other}"),
    }
}

/// The refusal as a person reads it; its records keep the line and column.
fn configuration_refusal(error: &darkmatter::config::load::ConfigError) -> color_eyre::eyre::Report {
    eyre!("shell commands cannot run: {}", error.without_positions())
}

// ── Compose performance report ────────────────────────────────────────

/// CLI-envelope timings for the compose command.
struct CliComposePerfReport {
    load_input: std::time::Duration,
    resolve_input: std::time::Duration,
    capture_context: std::time::Duration,
    capture_context_details: Vec<(String, std::time::Duration)>,
    validate_references: std::time::Duration,
    build_options: std::time::Duration,
    compose_pipeline: std::time::Duration,
    elapsed: std::time::Duration,
}

/// Formats a duration as a human-readable string with appropriate units.
///
/// Uses the most readable unit for the magnitude:
/// - Under 1ms: microseconds (e.g., "42µs")
/// - Under 1s: milliseconds with decimals (e.g., "5.2ms")
/// - 1s and above: seconds with decimals (e.g., "2.60s")
fn format_duration(d: std::time::Duration) -> String {
    let micros = d.as_micros();
    if micros < 1_000 {
        format!("{}µs", micros)
    } else if micros < 1_000_000 {
        format!("{:.1}ms", micros as f64 / 1_000.0)
    } else {
        format!("{:.2}s", d.as_secs_f64())
    }
}

/// Formats a single metric line with optional dim/italic for skipped stages.
fn format_metric_line(name: &str, elapsed: std::time::Duration, calls: usize) -> String {
    if calls == 0 {
        format!("<dim><i>{:24}--</i></dim>", format!("{}:", name))
    } else {
        let calls_suffix = if calls > 1 {
            format!(" <dim>({} calls)</dim>", calls)
        } else {
            String::new()
        };
        format!(
            "{:24}{}{}",
            format!("{}:", name),
            format_duration(elapsed),
            calls_suffix,
        )
    }
}

/// The widest the two-column perf report renders.
const PERF_REPORT_MAX_COLUMNS: u32 = 120;

/// Builds the full perf report string for the compose command.
fn format_compose_perf_report(
    cli_perf: &CliComposePerfReport,
    compose_perf: Option<&darkmatter::markdown::compose::ComposePerfReport>,
    terminal: &biscuit_terminal::terminal::Terminal,
) -> String {
    use biscuit_terminal::components::block_quote::BlockQuote;
    use biscuit_terminal::components::prose::{LineBreaks, Prose};
    use biscuit_terminal::components::renderable::TerminalRenderable as _;
    use biscuit_terminal::components::two_column::TwoColumn;
    use biscuit_terminal::utils::color::{Color, Tailwind};

    // ── Left column: Command Setup ───────────────────────────────────
    let mut left = format!(
        "<b>Command Setup</b> <dim>(</dim><i>elapsed</i> {}<dim>)</dim>\n",
        format_duration(cli_perf.elapsed)
    );
    let cli_metrics: &[(&str, std::time::Duration)] = &[
        ("load input", cli_perf.load_input),
        ("resolve input", cli_perf.resolve_input),
        ("capture context", cli_perf.capture_context),
    ];
    for (name, dur) in cli_metrics {
        left.push_str(&format!(
            "  {:22}{}\n",
            format!("{}:", name),
            format_duration(*dur)
        ));
    }
    for (name, elapsed) in &cli_perf.capture_context_details {
        left.push_str(&format!(
            "    <dim>{:20}{}</dim>\n",
            format!("{}:", name),
            format_duration(*elapsed),
        ));
    }
    let remaining: &[(&str, std::time::Duration)] = &[
        ("validate references", cli_perf.validate_references),
        ("build options", cli_perf.build_options),
        ("compose pipeline", cli_perf.compose_pipeline),
    ];
    for (name, dur) in remaining {
        left.push_str(&format!(
            "  {:22}{}\n",
            format!("{}:", name),
            format_duration(*dur)
        ));
    }

    // ── Right column: Compose Pipeline ───────────────────────────────
    let right = if let Some(perf) = compose_perf {
        let mut col = format!(
            "<b>Compose Pipeline</b> <dim>(</dim><i>elapsed</i> {}<dim>)</dim>\n",
            format_duration(perf.total)
        );
        for metric in &perf.metrics {
            col.push_str(&format_metric_line(
                &metric.stage.to_string(),
                metric.elapsed,
                metric.calls,
            ));
            col.push('\n');
        }
        col
    } else {
        String::new()
    };

    // ── Title ────────────────────────────────────────────────────────
    let mut terminal = terminal.clone();
    terminal.fixed_width = terminal.fixed_width.map(|width| width.min(PERF_REPORT_MAX_COLUMNS));
    let title = Prose::new("<b><yellow>Compose Performance</yellow></b>").render(&terminal);

    // ── Two-column layout ────────────────────────────────────────────
    let columns = TwoColumn::new(
        Prose::new(left.trim_end()).with_line_breaks(LineBreaks::Hard),
        Prose::new(right.trim_end()).with_line_breaks(LineBreaks::Hard),
    )
        .with_left_percent(0.5)
        .with_gap(2);

    let body = columns.render(&terminal);

    // ── Wrap in a styled block quote ─────────────────────────────────
    let content = format!("{title}\n{body}");
    let mut rendered = BlockQuote::from(content.trim_end())
        .with_left_block_color(Color::Tailwind(Tailwind::Yellow400))
        .with_border("▌ ")
        .render(&terminal);
    if !rendered.ends_with('\n') {
        rendered.push('\n');
    }
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disables_baseline_schema_accepts_exactly_the_documented_spellings() {
        for value in ["1", "true", "TRUE", "yes", "YES"] {
            assert!(disables_baseline_schema(Some(value)), "{value:?} disables");
        }
        for value in ["", "0", "false", "no", "True", "Yes", " yes", "yes ", "on"] {
            assert!(!disables_baseline_schema(Some(value)), "{value:?} keeps the baseline");
        }
        assert!(!disables_baseline_schema(None), "an absent value keeps the baseline");
    }

    #[test]
    fn parse_compose_positionals_empty_args_have_no_input_or_setters() {
        let parsed = parse_compose_positionals(&[]).expect("expected parse to succeed");
        assert!(parsed.input.is_none());
        assert!(parsed.setters.is_empty());
    }

    #[test]
    fn parse_compose_positionals_setter_only_args_keep_input_empty() {
        let args = vec!["iteration=1".to_string(), "draft=false".to_string()];
        let parsed = parse_compose_positionals(&args).expect("expected parse to succeed");
        assert!(parsed.input.is_none());
        let written: Vec<&str> = parsed.setters.iter().map(|setter| setter.argument.as_str()).collect();
        assert_eq!(written, ["iteration=1", "draft=false"]);
    }

    #[test]
    fn parse_compose_positionals_finds_the_input_on_either_side_of_a_dotted_setter() {
        for args in [["author.name=Alice", "./a.b=c.md"], ["./a.b=c.md", "author.name=Alice"]] {
            let args = args.map(String::from);
            let parsed = parse_compose_positionals(&args).expect("expected parse to succeed");
            assert_eq!(parsed.input, Some(PathBuf::from("./a.b=c.md")));
            assert_eq!(parsed.setters[0].path.segments(), ["author", "name"]);
        }
    }

    #[test]
    fn parse_compose_positionals_invalid_empty_key_surfaces_error() {
        let args = vec!["=value".to_string()];
        let err = parse_compose_positionals(&args).expect_err("expected parse to fail");
        assert!(err.to_string().contains("Invalid setter '=value'"));
    }

    #[test]
    fn parse_compose_positionals_treats_numeric_leading_key_as_input() {
        let args = vec!["9key=value".to_string()];
        let parsed = parse_compose_positionals(&args).expect("expected parse to succeed");
        assert_eq!(parsed.input, Some(PathBuf::from("9key=value")));
        assert!(parsed.setters.is_empty());
    }

    #[test]
    fn format_duration_microseconds() {
        assert_eq!(format_duration(std::time::Duration::from_micros(0)), "0µs");
        assert_eq!(
            format_duration(std::time::Duration::from_micros(42)),
            "42µs"
        );
        assert_eq!(
            format_duration(std::time::Duration::from_micros(999)),
            "999µs"
        );
    }

    #[test]
    fn format_duration_milliseconds() {
        assert_eq!(
            format_duration(std::time::Duration::from_micros(1_000)),
            "1.0ms"
        );
        assert_eq!(
            format_duration(std::time::Duration::from_millis(42)),
            "42.0ms"
        );
        assert_eq!(
            format_duration(std::time::Duration::from_micros(5_200)),
            "5.2ms"
        );
    }

    #[test]
    fn format_duration_seconds() {
        assert_eq!(
            format_duration(std::time::Duration::from_millis(1000)),
            "1.00s"
        );
        assert_eq!(
            format_duration(std::time::Duration::from_millis(2600)),
            "2.60s"
        );
    }

    #[test]
    fn format_compose_perf_report_contains_sections() {
        use darkmatter::markdown::compose::{ComposePerfMetric, ComposePerfReport, ComposeStage};

        let cli_perf = CliComposePerfReport {
            load_input: std::time::Duration::from_millis(8),
            resolve_input: std::time::Duration::from_millis(1),
            capture_context: std::time::Duration::from_millis(50),
            capture_context_details: vec![
                ("git".to_string(), std::time::Duration::from_millis(20)),
                ("repo".to_string(), std::time::Duration::from_millis(15)),
            ],
            validate_references: std::time::Duration::from_millis(100),
            build_options: std::time::Duration::from_millis(2),
            compose_pipeline: std::time::Duration::from_millis(54),
            elapsed: std::time::Duration::from_millis(215),
        };

        let compose_perf = ComposePerfReport {
            total: std::time::Duration::from_millis(54),
            metrics: vec![
                ComposePerfMetric {
                    stage: ComposeStage::Cleanup,
                    elapsed: std::time::Duration::from_millis(3),
                    calls: 1,
                },
                ComposePerfMetric {
                    stage: ComposeStage::Normalization,
                    elapsed: std::time::Duration::from_millis(5),
                    calls: 1,
                },
            ],
            ..Default::default()
        };

        let rendered = format_compose_perf_report(&cli_perf, Some(&compose_perf), &biscuit_terminal::terminal::Terminal::new_optimistic(120));

        assert!(rendered.contains("Command Setup"));
        assert!(rendered.contains("Compose Pipeline"));
        assert!(rendered.contains("Compose Performance"));
        assert!(rendered.contains("load input:"));
        assert!(rendered.contains("cleanup:"));
        assert!(rendered.contains("normalization:"));
        // Verify the border is present
        assert!(rendered.contains("▌"));
    }

    #[test]
    fn format_compose_perf_report_without_pipeline() {
        let cli_perf = CliComposePerfReport {
            load_input: std::time::Duration::from_millis(1),
            resolve_input: std::time::Duration::ZERO,
            capture_context: std::time::Duration::ZERO,
            capture_context_details: Vec::new(),
            validate_references: std::time::Duration::ZERO,
            build_options: std::time::Duration::ZERO,
            compose_pipeline: std::time::Duration::ZERO,
            elapsed: std::time::Duration::from_millis(1),
        };

        let rendered = format_compose_perf_report(&cli_perf, None, &biscuit_terminal::terminal::Terminal::new_optimistic(120));

        assert!(rendered.contains("Command Setup"));
        assert!(!rendered.contains("Compose Pipeline"));
    }
}
