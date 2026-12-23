//! Condition-blind shell-command collection across the document graph.
//!
//! Walks frontmatter, body `::shell`/`::shell-block` directives, and the
//! transclusion graph **without** evaluating any `when=`/page-block condition,
//! so the resulting approval set is a superset of anything reachable under any
//! document state. This is the *approval* half of pre-flight; condition-aware
//! *execution* stays in the inline shell-expansion stage.
//!
//! The walk is a single recursive pass per document: each visited file resolves
//! its own inline state (frontmatter interpolation, text replacement, body
//! interpolation) — never page blocks, never transclusion, never shell
//! execution — then contributes its commands and recurses into every
//! referenced child. There is no second discovery compose that runs the full
//! transclusion merge.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;

use serde_json::Value;

use crate::markdown::Markdown;
use crate::markdown::compose::site_scope::DirectiveSite;
use crate::markdown::compose::ComposeOperation;
use crate::markdown::compose::ComposeRequest;
use crate::markdown::compose::ComposeSource;
use crate::markdown::compose::DeferredCapabilities;
use crate::markdown::compose::frontmatter_interpolation::interpolate_frontmatter_best_effort;
use crate::markdown::compose::frontmatter_shell_expansion::{
    directive_reachable_pipelines, parse_shell_value, scan_frontmatter, unplace_supplied, unplaced_supplied,
};
use crate::markdown::compose::prepare_frontmatter_for_compose;
use crate::markdown::compose::value_origin::FrontmatterProvenance;
use crate::markdown::compose::shell_expansion::alias::AliasResolutions;
use crate::markdown::compose::shell_expansion::probe::login_shell;
use crate::markdown::compose::expression::ExpressionFinder;
use crate::markdown::compose::expression::{Expr, ResolutionContext, parse};
use simplified_schema::expression::ObjectEntry;
use crate::markdown::compose::icmp::PlannedIcmpProbe;
use crate::markdown::compose::shell_expansion::policy::normalize_command;
use crate::markdown::compose::shell_expansion::types::{
    ShellCommandEntry, ShellCommandOrigin, ShellDirective, ShellExpansionError, authored_key_line, frontmatter_key_line,
};
use crate::markdown::compose::shell_expansion::template::{ModeRequirement, ShellCandidate};
use crate::markdown::compose::shell_expansion::template::candidate::{CandidateScope, derived_deferred_keys};
use crate::markdown::compose::nested::{NestedComposeSlot, RootSource};
use crate::markdown::compose::transclusion;
use crate::markdown::compose::remote_fetch;
use crate::markdown::types::MarkdownResult;

use super::super::block_pairs;
use super::super::parse_utils::strip_blockquote_prefix;

/// Renders a single action back to its raw command form for display in
/// discovery output (without any preceding chain operator).
fn render_action(executable: &str, args: &[String]) -> String {
    if args.is_empty() {
        return executable.to_string();
    }
    let mut out = String::from(executable);
    for arg in args {
        out.push(' ');
        if arg.contains(' ') || arg.contains('"') || arg.contains('\'') {
            out.push('"');
            out.push_str(&arg.replace('"', "\\\""));
            out.push('"');
        } else {
            out.push_str(arg);
        }
    }
    out
}

/// Yields one tuple per executable action in a directive: the per-action raw
/// command rendering, the executable, and its args. For non-pipeline
/// directives this yields a single entry.
fn directive_action_iter(directive: &ShellDirective) -> Vec<(String, String, Vec<String>)> {
    if let Some(ref pipeline) = directive.pipeline
        && pipeline.actions.len() > 1
    {
        return pipeline
            .actions
            .iter()
            .map(|a| {
                let exe = a.command.executable.clone();
                let args = a.command.args.clone();
                let raw = render_action(&exe, &args);
                (raw, exe, args)
            })
            .collect();
    }
    vec![(
        directive.raw_command.clone(),
        directive.executable.clone(),
        directive.args.clone(),
    )]
}

/// Resolves an executable through alias expansion, mirroring the runtime path.
///
/// `login_shell` is the request's
/// [`login_shell`](crate::markdown::compose::shell_expansion::probe::login_shell),
/// the shell asked for alias definitions; `aliases` is the request's lookup
/// record, which execution reads too.
pub(crate) fn resolve_executable(
    aliases: &AliasResolutions,
    login_shell: Option<&str>,
    exe_raw: &str,
    args_raw: &[String],
) -> (String, Vec<String>) {
    if which::which(exe_raw).is_ok() {
        (exe_raw.to_string(), args_raw.to_vec())
    } else if let Some(resolved) = aliases.resolve(login_shell, exe_raw) {
        let mut merged_args = resolved.args;
        merged_args.extend_from_slice(args_raw);
        (resolved.executable, merged_args)
    } else {
        (exe_raw.to_string(), args_raw.to_vec())
    }
}

/// Walks the full document graph and returns every shell command that *could*
/// run under any document state.
///
/// Collection is **condition-blind**: commands inside `when=`-false page blocks
/// and false-condition transclusions are still collected, so the approval set
/// covers every branch. Interpolation and text replacement resolve normally so
/// commands have their final shape; page blocks, transclusion, and shell
/// execution never run. Entries are deduped by normalized command string.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::Markdown;
/// use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, RequestSnapshot};
/// use darkmatter::markdown::compose::preflight::collect_shell_commands;
///
/// let md: Markdown = "# Test\n::shell echo hello\n".into();
/// let request =
///     ComposeRequest::prepare(ComposeOptions::new(), &RequestSnapshot::new(std::env::temp_dir())).unwrap();
/// let entries = collect_shell_commands(&md, &request).unwrap();
/// assert_eq!(entries.len(), 1);
/// assert_eq!(entries[0].executable, "echo");
/// ```
///
/// ## Errors
///
/// - Propagates interpolation/transclusion-resolution failures.
/// - Propagates `::shell` directive parse errors.
/// - Returns [`ShellExpansionError::DynamicCommandShape`] when a body command
///   embeds a frontmatter value still pending frontmatter-shell expansion.
pub fn collect_shell_commands(
    markdown: &Markdown,
    request: &ComposeRequest,
) -> MarkdownResult<Vec<ShellCommandEntry>> {
    let (entries, _graph) = collect_shell_commands_with_graph(markdown, request)?;
    Ok(entries)
}

/// Like [`collect_shell_commands`], but also returns the hierarchical graph
/// metadata the walk discovered.
///
/// The graph is the reusable artifact the v2 design calls for (tech-design §
/// "Reusing the collection walk"): the resolved child sources, the per-child
/// shell entries, and the nested child tree. The flat `entries` vector is
/// still returned for callers that only need the deduped approval set.
pub fn collect_shell_commands_with_graph(
    markdown: &Markdown,
    request: &ComposeRequest,
) -> MarkdownResult<(Vec<ShellCommandEntry>, super::PreflightGraphNode)> {
    let collected = collect_effects(markdown, request)?;
    Ok((collected.entries, collected.graph))
}

/// Like [`collect_shell_commands_with_graph`], but also returns the ICMP
/// probes the graph could send.
///
/// The walk never sends one: its ICMP authority runs in discovery mode, so a
/// `ping` records its target, timeout, and attempt count and answers `null`.
/// A probe inside `as_markdown` content is found the same way, because that
/// content is walked as a child of the document that named it.
///
/// `options` are a prepared request's root options. They are extended for the
/// groups `markdown` names, as the compose pass extends them, so discovery
/// reads the context the real pass will.
pub(crate) fn collect_effects(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
) -> MarkdownResult<CollectedEffects> {
    // The root as composition admits it, so the walk prepares the schemas
    // and triggers the compose pass will.
    let admitted = options.admitted_document(markdown);
    let markdown = admitted.as_ref();
    let extended = options.extended_for(markdown);
    let options = &*extended;
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    let mut candidates = Vec::new();
    let mut icmp = Vec::new();
    let mut capabilities = DeferredCapabilities::default();
    let mut trigger_warnings = Vec::new();
    let mut visited = HashSet::new();
    // Reuse the caller-supplied shared runtime when present so the terminal
    // compose pass that follows fetches each remote URL once (single-flight),
    // not twice. Absent a shared runtime, build a private one.
    let remote_fetch = options.remote_fetch_runtime();
    let root = (options.source.clone(), options.source_derivation.clone(), options.source_opening.clone());
    let graph = collect_recursive(
        markdown,
        options,
        &mut seen,
        &mut entries,
        &mut candidates,
        &mut icmp,
        &mut capabilities,
        &mut trigger_warnings,
        &mut visited,
        &remote_fetch,
        &root,
        None,
        &InheritedDiscovery::default(),
    )?;
    Ok(CollectedEffects {
        entries,
        candidates,
        icmp,
        capabilities,
        trigger_warnings,
        graph,
    })
}

/// Everything one condition-blind discovery walk found.
pub(crate) struct CollectedEffects {
    /// Resolved-byte entries, one per unique normalized command.
    pub entries: Vec<ShellCommandEntry>,
    /// One candidate per command site, never merged by bytes.
    pub candidates: Vec<ShellCandidate>,
    pub icmp: Vec<PlannedIcmpProbe>,
    pub capabilities: DeferredCapabilities,
    /// The skipped-trigger warnings the walked documents reported, once per
    /// trigger, in discovery order.
    pub trigger_warnings: Vec<crate::markdown::compose::ComposeWarning>,
    pub graph: super::PreflightGraphNode,
}

/// Collects the frontmatter `$(...)` commands of one document, without reading
/// its body.
///
/// This is the approval set for a
/// [`ComposeOptions::only_frontmatter_surface`] compose: every command that
/// projection could execute, including every non-empty ternary branch. Body
/// `::shell`/`::shell-block` directives, transclusions, and
/// prologue/epilogue children are neither parsed nor dereferenced, so a body
/// that includes a file which does not exist yet does not fail here. Keys in
/// `ComposeOptions::exclude_keys` contribute no commands.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::Markdown;
/// use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, RequestSnapshot};
/// use darkmatter::markdown::compose::preflight::collect::collect_frontmatter_shell_commands;
///
/// let md: Markdown = "---\nwho: \"$(whoami)\"\n---\n::shell echo body\n::file ./missing.md\n".into();
/// let request =
///     ComposeRequest::prepare(ComposeOptions::new(), &RequestSnapshot::new(std::env::temp_dir())).unwrap();
/// let entries = collect_frontmatter_shell_commands(&md, &request).unwrap();
/// assert_eq!(entries.len(), 1);
/// assert_eq!(entries[0].normalized, "whoami");
/// ```
///
/// ## Errors
///
/// - Propagates frontmatter `$(...)` parse errors.
/// - Returns [`ShellExpansionError::DynamicCommandShape`] when a command's text
///   still depends on a value that cannot be resolved before execution.
pub fn collect_frontmatter_shell_commands(
    markdown: &Markdown,
    request: &ComposeRequest,
) -> MarkdownResult<Vec<ShellCommandEntry>> {
    frontmatter_shell_commands(markdown, request).map(|(entries, _candidates)| entries)
}

/// [`collect_frontmatter_shell_commands`] over a prepared request's root
/// options, extended for the groups `markdown` names.
pub(crate) fn frontmatter_shell_commands(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
) -> MarkdownResult<(Vec<ShellCommandEntry>, Vec<ShellCandidate>)> {
    let extended = options.extended_for(markdown);
    let options = &*extended;
    let source_file = match &options.source {
        ComposeSource::File(p) => p.clone(),
        ComposeSource::Url(u) => PathBuf::from(u.as_str()),
        ComposeSource::Unknown => PathBuf::from("<unknown>"),
    };
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    let mut local_entries = Vec::new();
    let mut candidates = Vec::new();
    scan_one_frontmatter(
        markdown,
        options,
        &source_file,
        &mut seen,
        &mut entries,
        &mut local_entries,
        &mut candidates,
        &HashSet::new(),
    )?;
    Ok((entries, candidates))
}

/// Collects every command from one document and recurses into its referenced
/// children, condition-blind.
///
/// Returns a [`super::PreflightGraphNode`] describing this document's resolved
/// source, its locally-discovered shell entries, and its nested children.
///
/// `root` is the request root's source, the resolution base of `as_markdown`
/// content. `nested_key` is `Some` for such content: it identifies the node in
/// `visited` instead of the root source its options carry.
///
/// A local child is walked with the options composition gives it
/// ([`transclusion::markdown_child_options`]): its parent's effective state as
/// inherited data, so a command that interpolates a parent default, a
/// derived value, a `proxy.with:` overlay, or a caller override has the bytes
/// it will execute with. `inherited` names the inherited values whose
/// executed form discovery cannot know (see [`InheritedDiscovery`]); a
/// command built from one fails exactly as it does in the document that
/// authored the value.
///
/// When the walk fails after this document's inline pass, the request's
/// pre-flight failure sink gets this document's warnings, then the trigger
/// warnings of the descendants it walked successfully, ahead of whatever its
/// failed descendant kept: the failure carries every warning discovered
/// before it, in discovery order.
#[allow(clippy::too_many_arguments)]
fn collect_recursive(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    seen: &mut HashSet<String>,
    entries: &mut Vec<ShellCommandEntry>,
    candidates: &mut Vec<ShellCandidate>,
    icmp: &mut Vec<PlannedIcmpProbe>,
    capabilities: &mut DeferredCapabilities,
    trigger_warnings: &mut Vec<crate::markdown::compose::ComposeWarning>,
    visited: &mut HashSet<String>,
    remote_fetch: &remote_fetch::RemoteFetchRuntime,
    root: &RootSource,
    nested_key: Option<String>,
    inherited: &InheritedDiscovery,
) -> MarkdownResult<super::PreflightGraphNode> {
    // A source already being walked further up this branch is a cycle,
    // which composition rejects; walking it again under new values (an
    // expression-valued `set` can produce new ones on every level) would
    // never end.
    let walking = walk_source_key(options, nested_key.clone()).map(|key| format!("{key}\0walking"));
    if let Some(marker) = &walking
        && !visited.insert(marker.clone())
    {
        return Ok(super::PreflightGraphNode::default());
    }
    let start = trigger_warnings.len();
    let mut kept = None;
    let walked = collect_document(
        markdown,
        options,
        seen,
        entries,
        candidates,
        icmp,
        capabilities,
        trigger_warnings,
        visited,
        remote_fetch,
        root,
        nested_key,
        inherited,
        &mut kept,
    );
    if let Some(marker) = &walking {
        visited.remove(marker);
    }
    if walked.is_err()
        && let Some(KeptOnFailure { mut warnings, own_end }) = kept
    {
        // A failed descendant already took its own triggers off the list, so
        // what follows this document's own are its successful descendants'.
        warnings.extend(trigger_warnings.drain(own_end..));
        trigger_warnings.truncate(start);
        options.preflight_failure_warnings.prepend(warnings);
    }
    walked
}

/// A walked document's warnings after its inline pass, and where its own
/// skipped triggers end in the walk's trigger list: what
/// [`collect_recursive`] keeps if the walk then fails.
struct KeptOnFailure {
    warnings: Vec<crate::markdown::compose::ComposeWarning>,
    own_end: usize,
}

/// [`collect_recursive`]'s walk of one document.
#[allow(clippy::too_many_arguments)]
fn collect_document(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    seen: &mut HashSet<String>,
    entries: &mut Vec<ShellCommandEntry>,
    candidates: &mut Vec<ShellCandidate>,
    icmp: &mut Vec<PlannedIcmpProbe>,
    capabilities: &mut DeferredCapabilities,
    trigger_warnings: &mut Vec<crate::markdown::compose::ComposeWarning>,
    visited: &mut HashSet<String>,
    remote_fetch: &remote_fetch::RemoteFetchRuntime,
    root: &RootSource,
    nested_key: Option<String>,
    inherited: &InheritedDiscovery,
    kept: &mut Option<KeptOnFailure>,
) -> MarkdownResult<super::PreflightGraphNode> {
    let source_file = match &options.source {
        ComposeSource::File(p) => p.clone(),
        ComposeSource::Url(u) => PathBuf::from(u.as_str()),
        _ => PathBuf::from("<unknown>"),
    };

    let is_nested = nested_key.is_some();
    if let Some(key) = walk_source_key(options, nested_key)
        && !visited.insert(visited_key(key, options, markdown, inherited))
    {
        return Ok(super::PreflightGraphNode::default());
    }

    // The compose pass hands each source its parent's context plus the groups
    // the source names; discovery must read that same context, and its
    // children inherit it.
    let extended = options.extended_for(markdown);
    let options = extended.as_ref();

    // Discovery evaluates this document's expressions but must not launch a
    // login shell (R8) or compose nested content: `as_markdown` records what
    // it was given, and that content is walked below like a child.
    let mut discovery = options.clone();
    if options.is_enabled(ComposeOperation::FrontmatterShellExpansion) && discovery.pending_shell_inputs.is_none() {
        discovery.pending_shell_inputs = Some(HashSet::new());
    }
    discovery.suppress_shell_probes = true;
    discovery.nested_compose = NestedComposeSlot::discover();
    discovery.icmp = options.icmp.discovering();
    discovery.current = options.current_authority().discovering();
    // The inline passes below read URLs through the walk's runtime, so a URL
    // they and a child fetch both read is requested once.
    discovery.remote_fetch = Some(remote_fetch.clone());

    // Per-document accumulator: shell entries first discovered *here* (so the
    // returned graph node can attribute them to this document). The global
    // `entries` and `seen` are still updated so the flat list stays deduped
    // across the whole graph.
    let mut local_entries: Vec<ShellCommandEntry> = Vec::new();
    let mut edges: Vec<super::PreflightGraphEdge> = Vec::new();
    let mut targets: Vec<super::PreflightTargetEdge> = Vec::new();

    // ── Deferred context reads ─────────────────────────────────────
    // Metadata only (R30): planning names the lazy reads and function calls
    // this source can reach, and observes none of them.
    *capabilities = std::mem::take(capabilities).union(&DeferredCapabilities::for_document_with(markdown, options.prose_enabled()));

    // ── Frontmatter commands ───────────────────────────────────────
    let deferred_keys = derived_deferred_keys(
        markdown.frontmatter().as_map().iter(),
        options.deferred_shell_roots(),
        &inherited.deferred,
    );
    scan_one_frontmatter(
        markdown,
        &discovery,
        &source_file,
        seen,
        entries,
        &mut local_entries,
        candidates,
        &deferred_keys,
    )?;

    let authored_ctx = markdown.full_source_context_for_errors();
    let authored_pending = pending_shell_literals(
        markdown,
        &FrontmatterProvenance::all_authored(markdown.frontmatter()),
        &authored_ctx,
    );
    detect_authored_dynamic_target(
        markdown.content(),
        &authored_pending,
        &authored_ctx,
        markdown.frontmatter_line_count(),
    )?;
    let unobserved = unobserved_keys(markdown, options, &inherited.unobserved);
    detect_unevaluated_dependency_shape(
        markdown,
        &authored_pending,
        &unobserved,
        &authored_ctx,
        markdown.frontmatter_line_count(),
    )?;
    detect_dynamic_collection_source(
        markdown.content(),
        options,
        &authored_pending,
        &deferred_keys,
        &authored_ctx,
        markdown.frontmatter_line_count(),
    )?;

    // ── Resolve this document's inline state ───────────────────────
    // Interpolation + text replacement only: never page blocks (so
    // `when=`-false regions survive), never transclusion (we walk children
    // ourselves), never shell execution.
    let inline_ops: Vec<_> = [
        ComposeOperation::FrontmatterInterpolation,
        ComposeOperation::TextReplacement,
        ComposeOperation::Interpolation,
    ]
    .into_iter()
    .filter(|op| options.is_enabled(*op))
    .collect();

    // Discovery is a non-terminal pass: it strips FrontmatterShellExpansion to
    // avoid executing commands. Run schema validation so a genuinely-invalid
    // frontmatter value (e.g. an empty required string) fails fast *before* the
    // approval gate or any shell execution — matching the design's
    // "schema validation → approval → shell" ordering. Defer problems on
    // still-literal `$(...)` values: the terminal compose pass expands and
    // re-validates them, so they are not yet final violations here.
    let mut inline_exclude_keys = options.exclude_keys.clone();
    inline_exclude_keys.insert("$schema".to_string());
    let inline_options_for = |ops: &[ComposeOperation]| {
        let mut inline_options = discovery
            .clone()
            .derive(|options| options.only(ops).with_exclude_keys(inline_exclude_keys.clone()));
        inline_options.defer_shell_pending_schema_problems = true;
        inline_options.defer_missing_runtime_context = true;
        inline_options.defer_expression_failures = true;
        // The call check covers what the terminal pass composes, so a rejection
        // here is the one that pass would raise, with the same earlier warnings.
        inline_options.call_check_operations = Some(discovery.enabled_operations);
        inline_options.body_inclusion_mode = crate::markdown::compose::context::options::BodyInclusionMode::Discovery {
            operations: discovery.inclusion_operations(),
        };
        inline_options
    };
    let inline_options = inline_options_for(&inline_ops);
    let mut prepared = markdown.clone();
    let (outcome, failed_warnings) = prepared.run_root_pipeline_collecting(inline_options, None);
    let mut prepared_report = outcome.inspect_err(|_| options.preflight_failure_warnings.record(failed_warnings))?;
    // Any later failure in this walk, a child's included, is reported after
    // this document's passive call-check warnings, as the compose pass
    // reports it. The rest of this lenient pass's warnings stand in for
    // failures the compose pass would raise, so they are not kept.
    prepared_report.warnings.truncate(prepared_report.passive_warnings);
    // A skipped trigger is reported whether or not the walk goes on to
    // compose, so an inspection-only caller can deliver it.
    for warning in &prepared_report.warnings {
        if let Some(trigger) = warning.invalid_trigger_source()
            && !trigger_warnings.iter().any(|kept| kept.invalid_trigger_source().as_ref() == Some(&trigger))
        {
            trigger_warnings.push(warning.clone());
        }
    }
    *kept = Some(KeptOnFailure {
        warnings: std::mem::take(&mut prepared_report.warnings),
        own_end: trigger_warnings.len(),
    });
    // The bytes of the prepared body that interpolation inserted. Discovery
    // reads the body through the same data-aware scanners as the compose pass,
    // so the approval set is exactly what can execute.
    // Where each byte of the prepared body was written, for a directive's
    // parse failure.
    let pending_sections = std::mem::take(&mut prepared_report.pending_sections);
    let mut excused_targets = std::mem::take(&mut prepared_report.excused_targets);
    // The files this document bound go to its children with the state that
    // carries them, as the compose pass passes them
    // (`transclusion::inherited_child_options`), so a child is walked with
    // the values and bindings it executes with.
    let files = std::mem::take(&mut prepared_report.file_values);
    let child_options = (prepared_report.pending_shell_outputs.is_some() || !files.is_empty()).then(|| {
        let mut child_options = options.clone();
        if let Some(pending) = prepared_report.pending_shell_outputs.take() {
            child_options.pending_shell_inputs = Some(pending);
        }
        child_options.file_values = files;
        child_options
    });
    let options = child_options.as_ref().unwrap_or(options);
    let prepared_origin = prepared_report.body_origin.take();
    let prepared_authored = std::mem::take(&mut prepared_report.body_sites).authored;
    // The keys of this document's state its children never inherit, as the
    // compose pass derives them.
    let isolated_keys = prepared_report
        .isolated_keys
        .take()
        .unwrap_or_else(|| std::sync::Arc::clone(crate::markdown::schemas::darkmatter_baseline_isolated_keys()));
    let body_data = prepared_report.body_data.unwrap_or_else(|| {
        crate::markdown::compose::body_origin::DataRanges::none_for(prepared.content())
    });
    body_data.ensure_describes(prepared.content())?;
    let line_offset = prepared.frontmatter_line_count();
    let prepared_ctx = prepared.full_source_context_for_errors();

    // ── Every candidate copy of each collection body ───────────────
    // Discovery is condition-blind: a `::map` / `::filter` body is repeated
    // for every item of its source, ignoring gates, selection, order, and
    // prefix, so a child any item could reach is walked and approved. The
    // copies carry the frame of their item, so a target that reads it
    // resolves per item.
    let expansion = if options.is_enabled(ComposeOperation::CollectionBlocks)
        && (markdown.content().contains("::map") || markdown.content().contains("::filter"))
    {
        let mut ops = inline_ops.clone();
        ops.push(ComposeOperation::CollectionBlocks);
        let mut expanded = markdown.clone();
        let (outcome, failed_warnings) = expanded.run_root_pipeline_collecting(inline_options_for(&ops), None);
        let mut report = outcome.inspect_err(|_| options.preflight_failure_warnings.record(failed_warnings))?;
        excused_targets.append(&mut report.excused_targets);
        let data = report
            .body_data
            .clone()
            .unwrap_or_else(|| crate::markdown::compose::body_origin::DataRanges::none_for(expanded.content()));
        data.ensure_describes(expanded.content())?;
        Some((expanded, report.body_sites, data, report.body_origin))
    } else {
        None
    };

    // ── Planned ICMP effects ───────────────────────────────────────
    // What discovery evaluated (which may include a target computed from
    // `ctx.*`), plus every all-literal call in the authored source so a branch
    // discovery did not take still contributes. Neither path sends a packet.
    let mut planned = discovery.icmp.take_discovered();
    planned.extend(authored_icmp_probes(markdown, options));
    for probe in planned {
        if !icmp.contains(&probe) {
            icmp.push(probe);
        }
    }

    // ── Dynamic command shape (chicken-and-egg) ────────────────────
    // A body command whose text embeds a frontmatter value still pending
    // frontmatter-shell expansion cannot be approved condition-blind: its
    // approved shape (with `$(...)`) differs from its executed shape. Reject it
    // here rather than letting it surface as a late `NotPreApproved`.
    let mut with_setters = markdown.clone();
    let mut prepared_provenance = prepare_frontmatter_for_compose(&mut with_setters, options);
    crate::markdown::compose::setters::apply_setter_plan_for_preflight(&mut with_setters, options, &mut prepared_provenance)?;
    crate::markdown::compose::util::apply_data_defaults(&mut with_setters, options, &mut prepared_provenance);
    let mut pending = pending_shell_literals(&prepared, &prepared_provenance, &prepared_ctx);
    pending.extend(still_inherited_pending(&prepared, &inherited.pending));
    let for_children = InheritedDiscovery {
        pending: pending.clone(),
        unobserved,
        deferred: deferred_keys.clone(),
    };
    detect_dynamic_command_shape(prepared.content(), &pending, &prepared_ctx, line_offset)?;

    // ── The state this document's local children inherit ──────────
    // Built exactly as the compose pass builds the state its transclusion
    // stage hands to children, less the parent's `$schema`: the parent
    // already coerced these values, and re-judging them here would resolve
    // the parent's relative file values from the child's directory, which
    // composition does not do. Schema judgment changes no command bytes.
    let child_state =
        crate::markdown::compose::pipeline::document_state_builder(&prepared, options).build()?;
    let mut child_state_data = child_state.data().clone();
    child_state_data.remove("$schema");

    // ── Body `::shell` directives ──────────────────────────────────
    let directive_lines = crate::markdown::compose::shell_expansion::parser::scan_directive_lines(
        prepared.content(),
        Some(&body_data),
        prepared_ctx.clone(),
        line_offset,
    );

    // ── Authored command sites ─────────────────────────────────────
    // Each `::shell` and `::shell-block` command is also read as authored,
    // before interpolation, so its placeholders stay expression nodes. A
    // site is matched to its resolved form by document order; interpolation
    // inserts data, never a directive, so the orders agree.
    let site_ctx = DiscoverySiteContext::new(&prepared, &discovery, &child_state, remote_fetch);
    let scope = CandidateScope {
        deferred: options.deferred_shell_roots(),
        derived: &deferred_keys,
        source_file: source_file.clone(),
        owner: owner_key(options, is_nested),
        ctx: &authored_ctx,
    };
    let authored_directives = crate::markdown::compose::shell_expansion::parser::authored_directive_commands(
        markdown.content(),
        markdown.frontmatter_line_count(),
    );
    // Discovery is condition-blind, so every site is collected; each is
    // typed on the true side of the `::block when=` guards around it, as the
    // compose pass types it once those guards have selected it.
    let body_scopes = crate::markdown::compose::collection_blocks::BodyScopes::scan_body(
        markdown.content(),
        markdown.frontmatter_line_count(),
        &options.enabled_operations,
    );
    let authored_offset = markdown.frontmatter_line_count();
    let mut body_sites = Vec::with_capacity(authored_directives.len());
    let mut body_awaiting = Vec::with_capacity(authored_directives.len());
    for (authored, line) in &authored_directives {
        let template = crate::markdown::compose::shell_expansion::parser::authored_template(authored);
        body_sites.push(site_ctx.build(
            &scope,
            authored,
            template,
            ShellCommandOrigin::Body { line: *line },
            &|types| body_scopes.scope_at_line(types, line - authored_offset),
        )?);
        body_awaiting.push(site_ctx.awaits_execution(authored));
    }
    let body_linked = body_sites.len() == directive_lines.len();

    for (index, directive_line) in directive_lines.into_iter().enumerate() {
        // Its value does not exist yet, so neither do its bytes; the
        // preparation that binds the value audits the command.
        if body_linked && body_awaiting[index] {
            continue;
        }
        let site = body_linked.then(|| &mut body_sites[index]);
        // A value holding quotes, operators, or command syntax makes the
        // interpolated text unreadable as a command. Its site can still run
        // as a template, but never as those bytes.
        let (directive, site) = match (directive_line.parsed, site) {
            (Ok(directive), site) => (directive, site),
            (Err(_), Some(site)) if site.shape().is_some() => {
                site.requirement = ModeRequirement::TemplateRequired;
                continue;
            }
            (Err(error), _) => {
                return Err(error.at_authored_directive(&prepared, prepared_origin.as_ref(), &directive_line.span).into());
            }
        };
        // The line it was written on: the prepared body's count is shifted
        // by whatever interpolation inserted. A site keeps only the moved
        // line, because its errors are raised in the root's context; an
        // entry also keeps the opener and the file that wrote it, so a
        // refused command is shown where it was authored.
        let mut directive = directive;
        let mut authored = None;
        if let DirectiveSite::Authored(context, at) = DirectiveSite::of_span(&prepared, prepared_origin.as_ref(), &directive_line.span) {
            directive.origin = ShellCommandOrigin::Body { line: at.line() };
            authored = Some((Box::new(context), Box::new(at)));
        }
        let directive = &directive;
        let line = directive.origin.line_number();
        let template_required = site
            .as_ref()
            .is_some_and(|site| site.requirement == ModeRequirement::TemplateRequired);
        let mut site_keys = Vec::new();
        for (raw_action, exe_raw, args_raw) in directive_action_iter(directive) {
            let (executable, args) = resolve_executable(
                &options.alias_resolutions,
                login_shell(options.context().env()),
                &exe_raw,
                &args_raw,
            );
            let normalized = normalize_command(&executable, &args);
            site_keys.push(normalized.clone());
            // A late value has no resolved bytes: the interpolated text is not
            // what runs, so it is never an approval candidate.
            if !template_required && seen.insert(normalized.clone()) {
                let entry = ShellCommandEntry {
                    raw_command: raw_action,
                    executable,
                    args,
                    normalized,
                    source_file: source_file.clone(),
                    origin: match &authored {
                        Some((_, at)) => ShellCommandOrigin::Authored { site: Box::new(ShellCommandOrigin::Body { line }), at: at.clone() },
                        None => ShellCommandOrigin::Body { line },
                    },
                    context: authored.as_ref().map(|(context, _)| context.clone()),
                };
                local_entries.push(entry.clone());
                entries.push(entry);
            }
        }
        if let Some(site) = site {
            site.site.origin = directive.origin.clone();
            if !template_required {
                site.resolved = Some(site_keys);
            }
        }
    }
    candidates.extend(
        body_sites
            .into_iter()
            .zip(body_awaiting)
            .filter(|(_, awaiting)| !(body_linked && *awaiting))
            .map(|(site, _)| site),
    );

    // ── Body `::shell-block` commands ──────────────────────────────
    // A malformed block (e.g. an unterminated `::block`) is surfaced richly by
    // the terminal compose pass (page-blocks / shell-blocks stage) with a source
    // link and excerpt. Pre-flight discovery must not pre-empt it with a
    // flattened Transform string — and a document that fails to scan has no
    // well-formed shell block to approve anyway. Skip discovery on a scan
    // failure and let the compose pass produce the real, styled error.
    let pairs = block_pairs::scan_block_pairs_in(prepared.content(), Some(&body_data))
        .unwrap_or_default();
    // The authored commands of each block, in document order, beside the
    // site discovery built for each.
    let mut authored_blocks: Vec<Vec<(ShellCandidate, String, usize, bool)>> = Vec::new();
    for pair in block_pairs::scan_block_pairs_in(markdown.content(), None).unwrap_or_default() {
        if !matches!(pair.kind, block_pairs::BlockOpenKind::Shell) {
            continue;
        }
        let body_text = &markdown.content()[pair.body_span.clone()];
        let (commands, _dangling) =
            super::super::shell_blocks::body::group_logical_commands(body_text, pair.start_line + 1);
        let mut block = Vec::with_capacity(commands.len());
        for command in commands {
            let template =
                crate::markdown::compose::shell_expansion::template::parse_authored(&command.raw_command);
            let site = site_ctx.build(
                &scope,
                &command.raw_command,
                template,
                ShellCommandOrigin::ShellBlock {
                    start_line: pair.start_line + authored_offset,
                    command_line: command.start_line + authored_offset,
                },
                &|types| body_scopes.scope_at_line(types, command.start_line),
            )?;
            let awaiting = site_ctx.awaits_execution(&command.raw_command);
            block.push((site, command.raw_command, command.start_line, awaiting));
        }
        authored_blocks.push(block);
    }
    let resolved_pairs: Vec<_> = pairs
        .into_iter()
        .filter(|pair| matches!(pair.kind, block_pairs::BlockOpenKind::Shell))
        .collect();
    let blocks_linked = authored_blocks.len() == resolved_pairs.len();
    let mut add_entries = |pipeline: &crate::markdown::compose::shell_expansion::types::ShellPipeline,
                           (origin, context): &(ShellCommandOrigin, Option<Box<biscuit_terminal::errors::SourceContext>>),
                           template_required: bool|
     -> Vec<String> {
        let mut site_keys = Vec::new();
        for action in &pipeline.actions {
            let exe_raw = action.command.executable.clone();
            let args_raw = action.command.args.clone();
            let raw_command = render_action(&exe_raw, &args_raw);
            let (executable, args) = resolve_executable(
                &options.alias_resolutions,
                login_shell(options.context().env()),
                &exe_raw,
                &args_raw,
            );
            let normalized = normalize_command(&executable, &args);
            site_keys.push(normalized.clone());
            if template_required || !seen.insert(normalized.clone()) {
                continue;
            }
            let entry = ShellCommandEntry {
                raw_command,
                executable,
                args,
                normalized,
                source_file: source_file.clone(),
                origin: origin.clone(),
                context: context.clone(),
            };
            local_entries.push(entry.clone());
            entries.push(entry);
        }
        site_keys
    };
    // A block failure is the shell-blocks stage's own typed error, placed as
    // that stage places it: its file is this document's, so its authored
    // line is published too.
    let block_file = matches!(options.source, ComposeSource::File(_)).then(|| source_file.clone());
    let block_failure = |error: super::super::shell_blocks::ShellBlockError| -> crate::markdown::types::MarkdownError {
        error
            .with_source_file(block_file.clone())
            .at_authored_lines(&prepared, prepared_origin.as_ref(), line_offset, Some(&body_data))
            .into()
    };
    for (index, pair) in resolved_pairs.into_iter().enumerate() {
        let body_text = &prepared.content()[pair.body_span.clone()];
        let resolved = super::super::shell_blocks::split_block_commands(body_text, pair.start_line + 1, line_offset)
            .and_then(|commands| {
                if body_data.intersects(&pair.body_span) {
                    super::super::shell_blocks::reject_data_shaped_commands(
                        &commands,
                        &body_data.masked(prepared.content())[pair.body_span.clone()],
                        pair.start_line + 1,
                        body_text,
                        line_offset,
                        Some(source_file.clone()),
                    )?;
                }
                Ok(commands)
            });
        let sites = blocks_linked.then(|| &mut authored_blocks[index]);
        let commands = match (resolved, sites) {
            (Ok(commands), sites) => (commands, sites),
            // A value holding command syntax makes the block's interpolated
            // text unreadable. Its template sites can still run as templates,
            // and a command without a placeholder is its own authored bytes.
            (Err(_), Some(sites))
                if sites.iter().all(|(site, raw, _, _)| {
                    site.shape().is_some()
                        || ExpressionFinder::scan_plain(raw).expressions.is_empty()
                }) =>
            {
                for (site, raw, start_line, _) in sites.iter_mut() {
                    if site.shape().is_some() {
                        site.requirement = ModeRequirement::TemplateRequired;
                        continue;
                    }
                    // The site's lines count the loaded file; the body's are
                    // `authored_offset` fewer.
                    let placed = match &site.site.origin {
                        ShellCommandOrigin::ShellBlock { start_line: opener, .. } => placed_block_command(
                            markdown,
                            crate::markdown::compose::body_origin::BodyOrigin::capture(markdown).as_ref(),
                            opener.saturating_sub(authored_offset),
                            *start_line,
                            site.site.origin.clone(),
                        ),
                        origin => (origin.clone(), None),
                    };
                    let mut keys = Vec::new();
                    // Its authored bytes, so its lines are the loaded file's.
                    let authored = |error: super::super::shell_blocks::ShellBlockError| {
                        crate::markdown::types::MarkdownError::from(
                            error.with_source_file(block_file.clone()).at_authored_lines(
                                markdown,
                                crate::markdown::compose::body_origin::BodyOrigin::capture(markdown).as_ref(),
                                authored_offset,
                                None,
                            ),
                        )
                    };
                    for command in super::super::shell_blocks::split_block_commands(raw, *start_line, authored_offset)
                        .map_err(authored)?
                    {
                        keys.extend(add_entries(&command.pipeline, &placed, false));
                    }
                    site.resolved = Some(keys);
                }
                continue;
            }
            (Err(error), _) => return Err(block_failure(error)),
        };
        let (commands, mut sites) = commands;
        let linked = sites.as_ref().is_some_and(|sites| sites.len() == commands.len());
        for (position, command) in commands.into_iter().enumerate() {
            // The lines it was written on, as for a `::shell` line above.
            let authored_line = |line: usize| match DirectiveSite::of_line(&prepared, prepared_origin.as_ref(), line) {
                DirectiveSite::Authored(_, at) => at.line(),
                _ => line + line_offset,
            };
            let origin = ShellCommandOrigin::ShellBlock {
                start_line: authored_line(pair.start_line),
                command_line: authored_line(command.start_line),
            };
            let awaiting = linked && sites.as_ref().is_some_and(|sites| sites[position].3);
            let site = sites
                .as_mut()
                .filter(|_| linked)
                .map(|sites| &mut sites[position].0);
            let template_required = site
                .as_ref()
                .is_some_and(|site| site.requirement == ModeRequirement::TemplateRequired);
            let placed =
                placed_block_command(&prepared, prepared_origin.as_ref(), pair.start_line, command.start_line, origin.clone());
            let keys = add_entries(&command.pipeline, &placed, template_required || awaiting);
            if let Some(site) = site {
                site.site.origin = origin;
                if site.requirement == ModeRequirement::AnyMode {
                    site.resolved = Some(keys);
                }
            }
        }
    }
    candidates.extend(
        authored_blocks
            .into_iter()
            .flatten()
            .filter(|(_, _, _, awaiting)| !(blocks_linked && *awaiting))
            .map(|(site, _, _, _)| site),
    );

    // ── Recurse into referenced children (condition-blind) ─────────
    let transclusion_opts = options.transclusion_options();

    let (scan_document, scan_content, scan_data, scan_ctx, scan_sites, scan_origin, scan_authored) = match &expansion {
        Some((expanded, sites, data, origin)) => (
            expanded,
            expanded.content(),
            data,
            expanded.full_source_context_for_errors(),
            Some(sites),
            origin.as_ref(),
            sites.authored.as_ref(),
        ),
        None => (
            &prepared,
            prepared.content(),
            &body_data,
            prepared_ctx.clone(),
            None,
            prepared_origin.as_ref(),
            prepared_authored.as_ref(),
        ),
    };
    // Discovery reads every candidate, but a guarded target whose file does
    // not exist is one a guard can leave out: it is skipped, so a missing
    // optional file never hides its siblings. Only the lookup's own miss is
    // excused; every other failure keeps its handling.
    let inclusion_operations = options.inclusion_operations();
    // A guarded target that names no file, or whose complete target the
    // body passes excused at this site (it names nothing yet; see
    // `ExcusedTarget`), is one the guard may keep from ever being read.
    let guarded_miss = |directive: &transclusion::BlockDirective, error: &transclusion::TransclusionError| {
        scan_authored.is_some_and(|authored| {
            let keyword = directive_keyword(scan_content, directive);
            authored.inclusion_at(scan_content, &keyword).is_some_and(|site| {
                authored.inclusion_sites().is_guarded(site, &inclusion_operations)
                    && (error.resolution_failure() == Some(biscuit_file::ResolutionFailure::NoMatch)
                        || excused_targets.iter().any(|excused| excused.excuses(site.target.as_ref(), &directive.raw_target)))
            })
        })
    };
    // The site of a directive a collection body repeated, and the
    // children already walked for a repeated site's target and values.
    let scoped_site = |span: &std::ops::Range<usize>| -> Option<super::ScopedSite> {
        scan_sites?.site_at(scan_content, span, line_offset)
    };
    let mut scoped_walked: HashMap<(String, u64), std::sync::Arc<super::PreflightGraphNode>> = HashMap::new();
    // A dry run leaves a directive whose line holds a value it could not
    // produce as written, as composition does: its target is no path.
    let session = options.passive_session();
    let deferred = |line: &str| session.and_then(|session| session.deferred_span_in(line));
    let (mut directives, set_aside) =
        transclusion::parse_directives_deferring(scan_content, Some(scan_data), scan_ctx.clone(), line_offset, &deferred)
            .map_err(|error| error.at_authored_directive(scan_document, scan_origin, line_offset))?;
    // A setter that copies a bound value hands the child its file, as in
    // composition.
    transclusion::bind_setter_files(&mut directives, scan_content, Some(scan_data));
    if let Some(session) = session {
        for directive in set_aside {
            session.record(crate::markdown::compose::passive::Deferral {
                construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                reason: directive.reason,
                authored: directive.text,
                key: None,
                line: None,
            });
        }
    }
    for directive in directives {
        let site = scoped_site(&directive.span);
        // A target failure names the directive's opener in its file.
        let inclusion = || {
            let opener = crate::markdown::compose::site_scope::DirectiveSite::of_span(scan_document, scan_origin, &directive.span);
            transclusion::InclusionSite::of_directive(scan_document, &opener).map(|site| site.written_by(directive.kind))
        };
        let at_directive = |error: transclusion::TransclusionError| error.at_inclusion(inclusion());
        // `::file` and `::url` can both reference Markdown children that
        // contain shell directives. `::code` inserts literal code (no shell
        // directives): its target is resolved but never read.
        if directive.kind == transclusion::DirectiveKind::Code {
            if !options.is_enabled(ComposeOperation::CodeTransclusion) {
                continue;
            }
            let resolved_target = match transclusion::resolve_target(
                directive.kind,
                &directive.raw_target,
                &transclusion_opts,
                &options.source,
                directive.line,
                scan_ctx.clone(),
            ) {
                // A file the run's initializer changes is not walked;
                // composition leaves it unchecked.
                Ok(transclusion::ResolvedTarget::File { path, .. }) if transclusion::changed_before_read(options, &path) => continue,
                Ok(transclusion::ResolvedTarget::File { path, resolved, .. }) => {
                    super::PreflightResolvedTarget::File { path, resolved }
                }
                Ok(transclusion::ResolvedTarget::Url { url, .. }) => super::PreflightResolvedTarget::Url(url),
                Err(transclusion::TransclusionError::UrlExecutionDisabled { .. }) => continue,
                // Composition removes it, so nothing of it can run.
                // A target the run creates first is not walked; composition
                // leaves it unchecked.
                Err(e) if transclusion::created_before_read(options, &e).is_some() => continue,
                Err(e) if transclusion::skips_unresolved(options, &prepared, &e) => continue,
                Err(e) if guarded_miss(&directive, &e) => continue,
                Err(e) => return Err(at_directive(e).into()),
            };
            targets.push(super::PreflightTargetEdge {
                site: site.clone(),
                kind: super::PreflightTargetKind::Code,
                parameters: None,
                line: directive.line,
                raw_target: directive.raw_target.clone(),
                resolved_target,
            });
            continue;
        }

        // No `when=` evaluation: a false-condition transclusion still
        // contributes its commands to the approval set.
        let resolved = match transclusion::resolve_target(
            directive.kind,
            &directive.raw_target,
            &transclusion_opts,
            &options.source,
            directive.line,
            scan_ctx.clone(),
        ) {
            // A file the run's initializer changes is not walked;
            // composition leaves it unchecked.
            Ok(transclusion::ResolvedTarget::File { path, .. }) if transclusion::changed_before_read(options, &path) => continue,
            Ok(r) => r,
            // Remote transclusion disabled: the child cannot appear in the
            // composed output, so its commands can never execute.
            Err(transclusion::TransclusionError::UrlExecutionDisabled { .. }) => continue,
            // A target composition removes (absent under the recovery, or
            // any failure under `ignore_invalid`) contributes no command.
            // A target the run creates first is not walked; composition
            // leaves it unchecked.
            Err(e) if transclusion::created_before_read(options, &e).is_some() => continue,
            Err(e) if transclusion::skips_unresolved(options, &prepared, &e) => continue,
            Err(e) if guarded_miss(&directive, &e) => continue,
            Err(e) => return Err(at_directive(e).into()),
        };

        match resolved {
            transclusion::ResolvedTarget::File { path, resolved, .. } => {
                let parameters = super::parameters_identity(&directive.options);
                let walked_key = site.as_ref().map(|_| {
                    let canonical = biscuit_file::canonicalize_simplified(&path).unwrap_or_else(|_| path.clone());
                    (canonical.to_string_lossy().to_string(), parameters)
                });
                let reused = walked_key.as_ref().and_then(|key| scoped_walked.get(key).cloned());
                let child = match reused {
                    Some(child) => child,
                    None => {
                        let mut child = Markdown::load_observed(path.as_path(), options.passive_session().map(|session| session.observations().local_reads()))
                            .map_err(|error| transclusion::target_failure_at(error, &path, inclusion()))?;
                        transclusion::apply_directive_set_overlay(&mut child, &directive.options);
                        let child_options = transclusion::markdown_child_options(
                            options,
                            &child_state_data,
                            &isolated_keys,
                            &directive.options,
                            &path,
                            transclusion::source_opening(&directive.raw_target, &resolved),
                        );
                        // The same file with other values is another child: a
                        // sibling copy that walked it before must not hide it.
                        if let Some((canonical, _)) = &walked_key
                            && scoped_walked.keys().any(|(walked, _)| walked == canonical)
                        {
                            visited.remove(&visited_key(canonical.clone(), &child_options, &child, &for_children));
                        }
                        let child = std::sync::Arc::new(collect_recursive(
                            &child,
                            &child_options,
                            seen,
                            entries,
                            candidates,
                            icmp,
                            capabilities,
                            trigger_warnings,
                            visited,
                            remote_fetch,
                            root,
                            None,
                            &for_children,
                        )?);
                        if let Some(key) = walked_key {
                            scoped_walked.insert(key, std::sync::Arc::clone(&child));
                        }
                        child
                    }
                };
                edges.push(super::PreflightGraphEdge {
                    site,
                    parameters,
                    directive: directive.clone(),
                    resolved_target: super::PreflightResolvedTarget::File { path, resolved },
                    child,
                });
            }
            transclusion::ResolvedTarget::Url { url, .. } => {
                let parameters = super::parameters_identity(&directive.options);
                let Some(body) = read_remote_child_body(&url, remote_fetch) else {
                    // A repeated copy is still matched by its site; the copy
                    // composition reaches reports the read's own failure.
                    if site.is_some() {
                        targets.push(super::PreflightTargetEdge {
                            site,
                            kind: super::PreflightTargetKind::UnreadRemoteMarkdown,
                            parameters: Some(parameters),
                            line: directive.line,
                            raw_target: directive.raw_target.clone(),
                            resolved_target: super::PreflightResolvedTarget::Url(url),
                        });
                    }
                    continue;
                };
                // Composition gives a remote child its parent's options with
                // the directive's own inputs (`interpolate=`, `replace=`) and
                // its `set` overlay written over the child's frontmatter, and
                // nothing of the parent's state; its commands are approved for
                // exactly that. A child that does not parse names its URL, as
                // in composition.
                let mut child = Markdown::try_from_named_content(body, url.as_str())?;
                transclusion::apply_directive_set_overlay(&mut child, &directive.options);
                let child_options = transclusion::remote_child_options(options, &directive.options, url.clone());
                let child = collect_recursive(
                    &child,
                    &child_options,
                    seen,
                    entries,
                    candidates,
                    icmp,
                    capabilities,
                    trigger_warnings,
                    visited,
                    remote_fetch,
                    root,
                    None,
                    &InheritedDiscovery::default(),
                )?;
                edges.push(super::PreflightGraphEdge {
                    site,
                    parameters,
                    directive: directive.clone(),
                    resolved_target: super::PreflightResolvedTarget::Url(url),
                    child: std::sync::Arc::new(child),
                });
            }
        }
    }

    // ── `::toc-linking` targets (resolved, never read) ─────────────
    // The chain's selection rule is composition's: the first existing
    // alternative wins, a trailing `false` suppresses, and otherwise the
    // first alternative's failure class is the error. In a dry run, a chain
    // whose selection the run's initializer may change is selected only by
    // the run, as in composition and the reference graph.
    if options.is_enabled(ComposeOperation::TocLinking) {
        // Each failure names this document, and the line it was written on,
        // as the compose pass does.
        let in_document = |error: crate::markdown::compose::TocLinkingError| {
            error.with_document(prepared.error_document()).at_authored_line(&prepared, prepared_origin.as_ref())
        };
        for directive in crate::markdown::compose::toc_linking::parse_directives_in(prepared.content(), Some(&body_data))
            .map_err(in_document)?
        {
            if let Some(session) = options.passive_session()
                && crate::markdown::compose::toc_linking::changed_at_launch(
                    &directive,
                    &options.source,
                    &transclusion_opts,
                    prepared.source_context_for_errors(),
                    session,
                )
                .is_some()
            {
                continue;
            }
            if let Some((raw_target, path)) = crate::markdown::compose::toc_linking::resolve_target_chain(
                &directive,
                &options.source,
                &transclusion_opts,
                prepared.source_context_for_errors(),
            )
            .map_err(|error| {
                error.with_document(prepared.error_document()).at_site(
                    &crate::markdown::compose::site_scope::DirectiveSite::of_span(
                        &prepared,
                        prepared_origin.as_ref(),
                        &directive.span,
                    ),
                )
            })?
            {
                targets.push(super::PreflightTargetEdge {
                    site: None,
                    kind: super::PreflightTargetKind::TocLinking,
                    parameters: None,
                    line: directive.line + line_offset,
                    raw_target,
                    // The chain yields only the canonical path.
                    resolved_target: super::PreflightResolvedTarget::File { resolved: path.clone(), path },
                });
            }
        }
    }

    let refs = transclusion::parse_frontmatter_refs_observing(
        &prepared,
        markdown.frontmatter_error_context(),
        &options.source,
        options.passive_session(),
    )?;
    // Refcount bumps, not subtree deep-clones (Finding 16): each entry is the
    // same `Arc` already held by the corresponding edge.
    let mut children: Vec<std::sync::Arc<super::PreflightGraphNode>> =
        edges.iter().map(|e| std::sync::Arc::clone(&e.child)).collect();
    let values = refs.prologue.iter().enumerate().map(|(index, value)| ("prologue", index, value));
    for (key, index, reference) in values.chain(refs.epilogue.iter().enumerate().map(|(index, value)| ("epilogue", index, value))) {
        // A target failure names the key, or the list entry, that wrote it.
        // The prepared copy records who won the key, so a supplied value is
        // never placed at the document's displaced one.
        let inclusion = || transclusion::InclusionSite::of_section_value(&prepared, key, index, reference);
        let at_value = |error: transclusion::TransclusionError| match crate::findings::SectionKey::named(key) {
            Some(section) => error
                .in_section(section, transclusion::section_supplier(&prepared, key))
                .at_inclusion(inclusion()),
            None => error.at_inclusion(inclusion()),
        };
        if let Some(pending) = pending_sections.iter().find(|entry| entry.key == key && entry.index == index) {
            let site = transclusion::InclusionSite::of_section_value(&prepared, key, index, &pending.authored);
            return Err(transclusion::TransclusionError::PendingSectionTarget {
                section: key,
                dependency: pending.dependency.clone(),
            }.at_inclusion(site).into());
        }
        // A dry run's value it could not produce names no target, as in
        // composition.
        if let Some((session, reason)) =
            options.passive_session().and_then(|session| Some((session, session.section_read_deferral(reference, false)?)))
        {
            session.record(crate::markdown::compose::passive::Deferral {
                construct: crate::markdown::compose::passive::DeferredConstruct::Transclusion,
                reason,
                authored: reference.to_string(),
                key: Some(key.to_string()),
                line: inclusion().as_ref().and_then(transclusion::InclusionSite::authored).map(crate::markdown::types::AuthoredSpan::line),
            });
            continue;
        }
        // A value bound to a selected file names that entry, as in
        // composition.
        let target = transclusion::section_target_text(&prepared, &options.file_values, key, index, reference)
            .map_err(at_value)?;
        let file_ref = match transclusion::classify_frontmatter_reference(&target) {
            transclusion::FrontmatterReference::Inline => continue,
            transclusion::FrontmatterReference::Parsed(file_ref) => file_ref,
            transclusion::FrontmatterReference::ParseError(error) => {
                return Err(at_value(transclusion::TransclusionError::from(error)).into());
            }
        };

        let resolved = match transclusion::resolve_parsed_target(
            transclusion::DirectiveKind::File,
            &file_ref,
            &transclusion_opts,
            &options.source,
            0,
            prepared_ctx.clone(),
        ) {
            Ok(transclusion::ResolvedTarget::File { path, .. }) if transclusion::changed_before_read(options, &path) => continue,
            Ok(r) => r,
            Err(transclusion::TransclusionError::UrlExecutionDisabled { .. }) => continue,
            // An entry composition removes contributes nothing; its siblings
            // are still walked.
            // A target the run creates first is not walked; composition
            // leaves it unchecked.
            Err(e) if transclusion::created_before_read(options, &e).is_some() => continue,
            Err(e) if transclusion::skips_unresolved(options, &prepared, &e) => continue,
            Err(e) => return Err(at_value(e).into()),
        };

        let child = match resolved {
            transclusion::ResolvedTarget::File { path, resolved, .. } => {
                let child = Markdown::load_observed(path.as_path(), options.passive_session().map(|session| session.observations().local_reads()))
                    .map_err(|error| transclusion::target_failure_at(error, &path, inclusion()))?;
                let child_options = transclusion::markdown_child_options(
                    options,
                    &child_state_data,
                    &isolated_keys,
                    &transclusion::BlockOptions::default(),
                    &path,
                    Some(crate::markdown::compose::context::options::SourceOpening {
                        reference: file_ref.clone(),
                        resolved,
                    }),
                );
                collect_recursive(
                    &child,
                    &child_options,
                    seen,
                    entries,
                    candidates,
                    icmp,
                    capabilities,
                    trigger_warnings,
                    visited,
                    remote_fetch,
                    root,
                    None,
                    &for_children,
                )?
            }
            transclusion::ResolvedTarget::Url { url, .. } => {
                let Some(body) = fetch_remote_child_body(&url, remote_fetch, inclusion())? else {
                    continue;
                };
                let child = Markdown::from(body);
                collect_recursive(
                    &child,
                    &transclusion::remote_child_options(options, &transclusion::BlockOptions::default(), url),
                    seen,
                    entries,
                    candidates,
                    icmp,
                    capabilities,
                    trigger_warnings,
                    visited,
                    remote_fetch,
                    root,
                    None,
                    &InheritedDiscovery::default(),
                )?
            }
        };
        // Frontmatter prologue/epilogue references have no parsed
        // directive; they appear in the `children` view (so callers that
        // want a flat list of referenced documents still get them) but are
        // NOT added to `edges` — the transclusion engine treats them as
        // section slots rather than replace-target directives, and
        // resolving them a second time is cheap.
        children.push(std::sync::Arc::new(child));
    }

    // ── Nested `as_markdown` content (condition-blind) ─────────────
    // What discovery evaluated, plus every string-literal argument in the
    // authored source, so a branch discovery did not take still contributes.
    // Runtime composes the content against the root source, inheriting this
    // document's state as a `::file` child does; so does this walk.
    let mut nested_contents = discovery.nested_compose.take_discovered();
    nested_contents.extend(authored_as_markdown_literals(markdown, options.prose_enabled()));
    for content in nested_contents {
        let key = format!("as_markdown:{}", biscuit_hash::xx_hash(&content));
        let mut nested_options = transclusion::inherited_child_options(
            options,
            &child_state_data,
            &isolated_keys,
            &transclusion::BlockOptions::default(),
        );
        nested_options.source = root.0.clone();
        nested_options.source_derivation = root.1.clone();
        nested_options.source_opening = root.2.clone();
        let child = Markdown::from(content);
        let mut node = collect_recursive(
            &child,
            &nested_options,
            seen,
            entries,
            candidates,
            icmp,
            capabilities,
            trigger_warnings,
            visited,
            remote_fetch,
            root,
            Some(key),
            &for_children,
        )?;
        node.source = None;
        children.push(std::sync::Arc::new(node));
    }

    let source = match (&options.source, is_nested) {
        (_, true) | (ComposeSource::Unknown, _) => None,
        (ComposeSource::File(p), _) => Some(p.clone()),
        (ComposeSource::Url(u), _) => Some(PathBuf::from(u.to_string())),
    };

    Ok(super::PreflightGraphNode {
        source,
        entries: local_entries,
        edges,
        children,
        targets,
    })
}

/// The span of `directive`'s keyword (`::file`, …) in `content`, the text it
/// was parsed from.
fn directive_keyword(content: &str, directive: &transclusion::BlockDirective) -> std::ops::Range<usize> {
    let line = &content[directive.span.clone()];
    let start = directive.span.start + (line.len() - line.trim_start().len());
    start..start + 2 + directive.kind.as_str().len()
}

/// `origin`, a shell-block command's, with the block opener and command line
/// in the file that wrote them and that file's context, when `document`'s
/// body map proves both lines (one-based lines of its current body).
fn placed_block_command(
    document: &Markdown,
    body_origin: Option<&crate::markdown::compose::body_origin::BodyOrigin>,
    opener_line: usize,
    command_line: usize,
    origin: ShellCommandOrigin,
) -> (ShellCommandOrigin, Option<Box<biscuit_terminal::errors::SourceContext>>) {
    let opener = DirectiveSite::of_line(document, body_origin, opener_line);
    let command = DirectiveSite::of_line(document, body_origin, command_line);
    let context = match (&opener, &command) {
        (DirectiveSite::Authored(..), DirectiveSite::Authored(context, _)) => Some(Box::new(context.clone())),
        _ => None,
    };
    (origin.placed_in_block(&opener, &command), context)
}

/// The body of a remote Markdown child a body inclusion names, when
/// discovery can obtain it.
///
/// Discovery inspects the child whatever guards surround the inclusion, so
/// it cannot tell whether composition will read it at all. Not obtaining the
/// bytes is therefore no failure here: a host the run denies or that still
/// needs an approval is never contacted, and a failed fetch is left to the
/// composition that reaches the inclusion, which reports it at its site. The
/// fetch registers on `remote_fetch`, which composition shares, so the child
/// is requested once across both passes.
fn read_remote_child_body(url: &url::Url, remote_fetch: &remote_fetch::RemoteFetchRuntime) -> Option<String> {
    remote_fetch.check_allowed(url).ok()?;
    remote_fetch.register_nested(url.clone());
    remote_fetch.get_content_typed(url).ok().flatten()
}

/// Fetches a frontmatter `prologue` / `epilogue` child for pre-flight
/// collection.
///
/// Registers the URL on demand (the eager pre-scan only covers the root) and
/// blocks until the fetch completes. Returns `None` when the URL was not
/// registered, produced no body, or needs a network approval (`ask`) the run
/// did not give, which is never fetched. A failed fetch is composition's own
/// [`RemoteFetchFailed`](transclusion::TransclusionError::RemoteFetchFailed),
/// at the inclusion `site` that named the URL.
fn fetch_remote_child_body(
    url: &url::Url,
    remote_fetch: &remote_fetch::RemoteFetchRuntime,
    site: Option<transclusion::InclusionSite>,
) -> MarkdownResult<Option<String>> {
    // A child whose host needs an approval is never fetched, so it has no
    // commands to approve; composition reports (or a dry run defers) it.
    if remote_fetch.needs_approval(url) {
        return Ok(None);
    }
    remote_fetch.register_nested(url.clone());
    remote_fetch.get_content_typed(url).map_err(|failure| {
        transclusion::TransclusionError::RemoteFetchFailed { url: url.to_string(), reason: failure.message, cause: failure.cause, config: failure.config }
            .at_inclusion(site)
            .into()
    })
}

/// `options` with the caller's selected files, and the document's own eager
/// files, projected into `markdown` as the compose pass projects them: each
/// value spelled and bound, so a command reading `{{ spec }}` or
/// `{{ absolute(spec) }}` is approved as the bytes it executes. The effective
/// schema comes with it, for binding the eager files the frontmatter's
/// expressions produce. `None` when the schema cannot be prepared:
/// composition reports that failure at its own stage.
fn project_caller_files(
    markdown: &mut Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    provenance: &mut FrontmatterProvenance,
    data_default_winners: crate::markdown::compose::CallerInputRecords,
) -> Option<(crate::markdown::compose::ComposeRequest, Option<crate::markdown::schemas::EffectiveSchema>)> {
    use crate::markdown::compose::schema_validation;
    let mut projected = options.clone();
    projected.data_default_winners = data_default_winners;
    projected.inherited_leaves = std::sync::Arc::new(crate::markdown::compose::util::inherited_leaves(markdown, &projected));
    let mut prepared = schema_validation::prepare_schemas(markdown, &projected, &mut None).ok()?;
    prepared.adopt_data_defaults(&projected);
    let projection = schema_validation::prepare_caller_projection(markdown, &projected, &prepared, provenance.data()).ok()?;
    projection.install(markdown);
    projection.install_files(&mut projected);
    projected.adopt_inherited_file_values(markdown);
    projected.adopt_caller_file_values(markdown);
    for default in schema_validation::materialize_document_files(markdown, &mut projected, &prepared, provenance.data()) {
        provenance.data_mut().mark(default.path().to_vec());
    }
    let effective = prepared.effective_for(markdown);
    Some((projected, effective))
}

/// Collects the frontmatter `$(...)` commands for a single document.
#[allow(clippy::too_many_arguments)]
fn scan_one_frontmatter(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    source_file: &std::path::Path,
    seen: &mut HashSet<String>,
    entries: &mut Vec<ShellCommandEntry>,
    local_entries: &mut Vec<ShellCommandEntry>,
    candidates_out: &mut Vec<ShellCandidate>,
    deferred_keys: &HashSet<String>,
) -> MarkdownResult<()> {
    let mut fm_clone = markdown.clone();
    let mut provenance = prepare_frontmatter_for_compose(&mut fm_clone, options);
    crate::markdown::compose::setters::apply_setter_plan_for_preflight(&mut fm_clone, options, &mut provenance)?;
    let data_default_winners = crate::markdown::compose::util::apply_data_defaults(&mut fm_clone, options, &mut provenance);
    let (projected, effective) = match project_caller_files(&mut fm_clone, options, &mut provenance, data_default_winners) {
        Some((projected, effective)) => (Some(projected), effective),
        None => (None, None),
    };
    let options = projected.as_ref().unwrap_or(options);
    let document_files = crate::markdown::compose::document_files::DocumentFiles::new(effective, options);
    let mut preflight_exclude_keys = options.exclude_keys.clone();
    preflight_exclude_keys.insert("$schema".to_string());
    let mut best_effort_missing_context = None;
    if options.is_enabled(ComposeOperation::FrontmatterInterpolation) {
        // Defer templated keys that reference a shell-pending (`$(...)`) value.
        // Without this, a key like `review: "{{ dir + '/x' }}"` resolves against
        // `dir`'s still-literal `$(...)` text and becomes `$(...)/x`, which then
        // trips `scan_frontmatter`'s "trailing content" guard. Deferral keeps it
        // as template text so only the real `$(...)` directive (`dir`) is scanned.
        //
        // Preflight only: shell-command discovery enumerates the reachable
        // pipelines for the approval workflow. It must use the same local
        // read-side resolution context as the real frontmatter pass so
        // request-scoped inputs supplied via set overrides (for example
        // `spec=reviews/x/spec.md`) resolve during derived-key interpolation.
        //
        // Best-effort: a key that still cannot resolve is left for the real
        // compose pass. This keeps command discovery resilient while avoiding a
        // false schema failure when a required property is derived through
        // `file_exists()` or `frontmatter()`.
        best_effort_missing_context = interpolate_frontmatter_best_effort(
            fm_clone.frontmatter_mut(),
            &mut provenance,
            options.context(),
            true,
            Some(options.frontmatter_resolution_context()),
            &preflight_exclude_keys,
            &options.name_coercion_keys,
            document_files.as_ref(),
        )
        .ok()
        .and_then(|report| report.missing_runtime_context);
    }

    let scan_ctx = fm_clone.full_source_context_for_errors();

    // ── Dynamic frontmatter command shape ──────────────────────────
    // A top-level `$(...)` value that still carries `{{ … }}` after best-effort
    // interpolation depends on a key that could not be resolved context-free —
    // either a context-requiring function (`file_exists`, `frontmatter`, …) or
    // another shell-pending `$(...)` sibling. Its executed shape (e.g.
    // `echo true`) differs from any statically-collectable form, and collecting
    // it verbatim would leak template syntax into the approval set. Reject it
    // here with a clear dynamic-shape error rather than letting it surface later
    // as the misleading "command not pre-approved … bug in the pre-flight
    // scanner". This mirrors `detect_dynamic_command_shape` for body directives.
    //
    // A key left raw because it read an uncaptured runtime context group is not
    // a dynamic shape: the compose pass fails that key in frontmatter
    // interpolation whatever the document's conditions, so report that error.
    if let Err(error) =
        detect_dynamic_frontmatter_command_shape(fm_clone.frontmatter(), &provenance, &scan_ctx)
    {
        return Err(best_effort_missing_context.unwrap_or_else(|| unplaced_supplied(error, &provenance)));
    }

    let candidates = scan_frontmatter(
        fm_clone.frontmatter(),
        &provenance,
        &scan_ctx,
        &preflight_exclude_keys,
    )?;

    let authored_ctx = markdown.full_source_context_for_errors();
    let mut site_ctx: Option<DiscoverySiteContext> = None;
    let scope = CandidateScope {
        deferred: options.deferred_shell_roots(),
        derived: deferred_keys,
        source_file: source_file.to_path_buf(),
        owner: owner_key(options, false),
        ctx: &authored_ctx,
    };

    for candidate in candidates {
        let origin = ShellCommandOrigin::Frontmatter {
            key: candidate.key.clone(),
            line: candidate.line,
        };
        let authored = markdown
            .frontmatter()
            .as_map()
            .get(&candidate.key)
            .and_then(Value::as_str)
            .and_then(|value| {
                crate::markdown::compose::frontmatter_shell_expansion::authored_shell_template(
                    value,
                    &candidate.key,
                    &scan_ctx,
                )
            });
        let mut site = match authored {
            Some((authored, template)) => {
                let site_ctx = match &mut site_ctx {
                    Some(site_ctx) => site_ctx,
                    None => site_ctx.insert(DiscoverySiteContext::for_frontmatter(&fm_clone, options)?),
                };
                // A standalone `$( … )` value is unguarded: a body block that
                // later reads the key grants it nothing.
                Some(site_ctx.build(&scope, &authored, template, origin.clone(), &|types| types)?)
            }
            None => None,
        };
        // A value whose interpolated text does not parse has no resolved
        // bytes: it can run only as its template.
        if matches!(
            candidate.ast,
            crate::markdown::compose::frontmatter_shell_expansion::FrontmatterShellAst::Unparsed { .. }
        ) && let Some(site) = &mut site
        {
            site.requirement = ModeRequirement::TemplateRequired;
        }
        let template_required = site
            .as_ref()
            .is_some_and(|site| site.requirement == ModeRequirement::TemplateRequired);
        let mut site_keys = Vec::new();

        // Walk every pipeline this directive could run — for a plain pipeline
        // there is exactly one; for a ternary, every non-empty branch
        // contributes a pipeline so both reachable command sets surface. The
        // legacy `executable`/`args` fields on the candidate are placeholders
        // for the ternary case and cannot be used directly.
        let pipelines = directive_reachable_pipelines(
            &candidate,
            fm_clone.frontmatter(),
            options,
            &scan_ctx,
        )
        .map_err(|mut error| {
            unplace_supplied(&mut error, &provenance);
            error
        })?;

        for pipeline in pipelines {
            let executable = pipeline
                .actions
                .first()
                .map(|a| a.command.executable.clone())
                .unwrap_or_default();
            let args = pipeline
                .actions
                .first()
                .map(|a| a.command.args.clone())
                .unwrap_or_default();
            let raw_command = pipeline.display_string();

            let directive = ShellDirective {
                raw_command,
                executable,
                args,
                span: 0..0,
                indent: String::new(),
                origin: ShellCommandOrigin::Frontmatter {
                    key: candidate.key.clone(),
                    line: candidate.line,
                },
                error_handling: Default::default(),
                timeout_override: candidate.timeout_override,
                // Collection only enumerates commands for approval; it never
                // executes, so the cache flag is irrelevant here.
                no_cache: false,
                pipeline: Some(pipeline),
                ctx: scan_ctx.clone(),
            };

            for (raw_action, exe_raw, args_raw) in directive_action_iter(&directive) {
                let (executable, args) = resolve_executable(
                &options.alias_resolutions,
                login_shell(options.context().env()),
                &exe_raw,
                &args_raw,
            );
                let normalized = normalize_command(&executable, &args);
                site_keys.push(normalized.clone());
                if !template_required && seen.insert(normalized.clone()) {
                    let entry = ShellCommandEntry {
                        raw_command: raw_action,
                        executable,
                        args,
                        normalized,
                        source_file: source_file.to_path_buf(),
                        origin: origin.clone(),
                        // The file whose frontmatter holds the key: for a
                        // transcluded child, not the root's.
                        context: Some(Box::new(authored_ctx.clone())),
                    };
                    local_entries.push(entry.clone());
                    entries.push(entry);
                }
            }
        }
        if let Some(mut site) = site.take() {
            if !template_required {
                site.resolved = Some(site_keys);
            }
            candidates_out.push(site);
        }
    }

    Ok(())
}

/// The discovery state a command site's approval-time placeholders are read
/// against, and the owner schema they are typed by. The schema is assembled
/// only when a site has a placeholder.
struct DiscoverySiteContext {
    /// The host globals whose values exist only once execution supplies them
    /// (Claudine's `loop` before the first iteration).
    pending: Vec<String>,
    state: crate::markdown::compose::EffectiveState,
    resolution: crate::markdown::compose::expression::ResolutionContext,
    markdown: Markdown,
    options: crate::markdown::compose::ComposeRequest,
    effective: std::cell::OnceCell<Option<crate::markdown::schemas::EffectiveSchema>>,
}

impl DiscoverySiteContext {
    fn new(
        prepared: &Markdown,
        discovery: &crate::markdown::compose::ComposeRequest,
        state: &crate::markdown::compose::EffectiveState,
        remote_fetch: &remote_fetch::RemoteFetchRuntime,
    ) -> Self {
        let pending = discovery
            .host_globals
            .as_ref()
            .map(|globals| {
                globals
                    .view()
                    .globals()
                    .filter(|global| {
                        *global.availability() == crate::markdown::compose::expression::Availability::ExecutionDependent
                    })
                    .map(|global| global.root().to_string())
                    .collect()
            })
            .unwrap_or_default();
        Self {
            pending,
            state: state.clone(),
            resolution: discovery.expression_resolution_context(remote_fetch),
            markdown: prepared.clone(),
            options: discovery.clone(),
            effective: std::cell::OnceCell::new(),
        }
    }

    /// The context for a document's frontmatter commands, read against its
    /// best-effort interpolated frontmatter.
    fn for_frontmatter(
        frontmatter: &Markdown,
        options: &crate::markdown::compose::ComposeRequest,
    ) -> MarkdownResult<Self> {
        let state = crate::markdown::compose::pipeline::document_state_builder(frontmatter, options).build()?;
        let remote_fetch = options.remote_fetch_runtime();
        Ok(Self::new(frontmatter, options, &state, &remote_fetch))
    }

    /// Whether `authored` reads a host global whose value does not exist
    /// until execution supplies it. Such a body command has no bytes yet, so
    /// this discovery leaves it to the preparation that binds the value.
    fn awaits_execution(&self, authored: &str) -> bool {
        let pending: Vec<&str> = self.pending.iter().map(String::as_str).collect();
        !pending.is_empty()
            && ExpressionFinder::scan_plain(authored).expressions.iter().any(|location| {
                parse(&location.expression).is_ok_and(|expr| {
                    crate::markdown::compose::shell_expansion::template::candidate::reads_global_root(&expr, &pending)
                })
            })
    }

    fn effective(&self) -> Option<&crate::markdown::schemas::EffectiveSchema> {
        self.effective
            .get_or_init(|| {
                crate::markdown::compose::schema_validation::prepare_schemas(
                    &self.markdown,
                    &self.options,
                    &mut None,
                )
                .ok()
                .and_then(|schemas| schemas.effective_for(&self.markdown))
            })
            .as_ref()
    }

    fn build(
        &self,
        scope: &CandidateScope<'_>,
        authored: &str,
        template: Result<
            crate::markdown::compose::shell_expansion::template::CommandTemplate,
            crate::markdown::compose::shell_expansion::template::TemplateGrammarError,
        >,
        origin: ShellCommandOrigin,
        types_at: crate::markdown::compose::shell_expansion::site::SiteTypes<'_>,
    ) -> MarkdownResult<ShellCandidate> {
        let has_holes = template
            .as_ref()
            .map(|template| template.placeholders().next().is_some())
            .unwrap_or(false);
        let host_globals = host_global_roots(&self.options);
        let host_roots: Vec<&str> = host_globals.iter().map(String::as_str).collect();
        let effective = if has_holes { self.effective() } else { None };
        let declared =
            crate::markdown::compose::expression::DeclaredTypes::for_schema(effective).with_host_globals(&host_roots);
        // `SiteScope::site` narrows the compose pass's site by the same
        // guards and collection bodies, so the approved shape is the shape
        // that runs.
        let types = types_at(crate::markdown::compose::expression::TypeScope::unguarded(&declared));
        let lookup = crate::markdown::compose::context::effective_state::ResolvingLookup::new(
            &self.state,
            self.resolution.clone(),
        );
        // A host global whose value exists only once execution supplies it is
        // unknown here, not missing; the preparation that binds it checks its
        // presence.
        let pending: Vec<&str> = self.pending.iter().map(String::as_str).collect();
        let evaluate = |expr: &Expr| {
            if crate::markdown::compose::shell_expansion::template::candidate::reads_global_root(expr, &pending) {
                return None;
            }
            crate::markdown::compose::expression::evaluate(expr, &lookup).ok()
        };
        let candidate = scope
            .build(authored, template, origin.clone(), &types, &evaluate)
            .map_err(|error| crate::markdown::types::MarkdownError::ShellExpansion(Box::new(error)))?;
        if self.options.validate_deferred_shell_values && let Ok(template) = &candidate.template {
            use crate::markdown::compose::shell_expansion::template::{LookupEvaluator, resolve_late_values};
            let late = resolve_late_values([(authored, template)], &LookupEvaluator::new(&lookup)).map_err(|error| {
                crate::markdown::types::MarkdownError::ShellExpansion(Box::new(
                    error.error.into_shell_error(scope.ctx, authored, &origin),
                ))
            })?;
            if let (Some(snapshot), Some(values)) = (&self.options.document_shell_values, late.site(authored)) {
                snapshot.insert(&candidate, values.clone());
            }
        }
        Ok(candidate)
    }
}

/// The host-declared global roots, typed as reserved-root fallbacks.
fn host_global_roots(options: &crate::markdown::compose::ComposeRequest) -> Vec<String> {
    options
        .host_globals
        .as_ref()
        .map(|globals| globals.roots().map(str::to_string).collect())
        .unwrap_or_default()
}

/// The source key of the document `options` compose: its canonical path or
/// URL, or `None` for in-memory or nested content.
fn owner_key(options: &crate::markdown::compose::ComposeRequest, nested: bool) -> Option<String> {
    if nested {
        return None;
    }
    match &options.source {
        ComposeSource::File(path) => Some(
            biscuit_file::canonicalize_simplified(path)
                .unwrap_or_else(|_| path.clone())
                .to_string_lossy()
                .to_string(),
        ),
        ComposeSource::Url(url) => Some(url.to_string()),
        ComposeSource::Unknown => None,
    }
}

/// Fails with [`ShellExpansionError::DynamicCommandShape`] when a top-level
/// `$(...)` frontmatter value still carries a `{{ … }}` expression after
/// best-effort interpolation.
///
/// Such a value depends on a key the context-free pre-flight pass could not
/// resolve (a context-requiring function, or a shell-pending sibling), so its
/// executed shape is not yet known. The error names the unresolved key the
/// command depends on so the failure is actionable instead of surfacing later
/// as a `NotPreApproved` "bug in the pre-flight scanner".
fn detect_dynamic_frontmatter_command_shape(
    frontmatter: &crate::markdown::frontmatter::Frontmatter,
    provenance: &FrontmatterProvenance,
    ctx: &biscuit_terminal::errors::SourceContext,
) -> MarkdownResult<()> {
    for (key, value) in frontmatter.as_map().iter() {
        let serde_json::Value::String(s) = value else {
            continue;
        };
        if !provenance.is_authored_shell_candidate(key) {
            continue;
        }
        let locations = ExpressionFinder::find_all_plain(s);
        let Some(first) = locations.first() else {
            continue;
        };
        // Name the dependency root the surviving template references; fall back
        // to the raw expression text when it is not a simple variable.
        let dependency = first
            .expression
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
            .find(|t| !t.is_empty())
            .unwrap_or(first.expression.as_str())
            .to_string();
        return Err(ShellExpansionError::DynamicCommandShape {
            ctx: Box::new(ctx.clone()),
            command: s.clone(),
            key: dependency,
            origin: ShellCommandOrigin::Frontmatter {
                key: key.clone(),
                line: frontmatter_key_line(ctx, key),
            },
        }
        .into());
    }
    Ok(())
}

/// Returns the `(key, "$(...)")` frontmatter values still pending
/// frontmatter-shell expansion after pass-1 interpolation.
///
/// These are the only values whose literal `$(...)` text can leak into a body
/// command via `{{ fm.key }}` interpolation, which is the dynamic-shape case.
fn pending_shell_literals(
    prepared: &Markdown,
    provenance: &FrontmatterProvenance,
    ctx: &biscuit_terminal::errors::SourceContext,
) -> Vec<(String, String)> {
    let mut pending = Vec::new();
    for (key, value) in prepared.frontmatter().as_map().iter() {
        if let serde_json::Value::String(s) = value
            && provenance.is_authored_shell_candidate(key)
            && s.starts_with("$(")
            && matches!(parse_shell_value(s, key, None, ctx), Ok(Some(_)))
        {
            pending.push((key.clone(), s.clone()));
        }
    }
    pending
}

/// A walked source's key in `visited`: the same source is walked again
/// whenever anything that can change what it evaluates differs.
///
/// That is the child's starting frontmatter (which a directive's `set`
/// overlay writes), the request's compose-cache fingerprint (the same option
/// identity a composed child's cache key uses: the prose setting, the values
/// it inherits from its parent as external state and their origin, caller
/// overrides, replacement options, and the opening anchor), and what
/// discovery alone carries for its parent's unexecuted values. Cycles are
/// bounded separately by [`collect_recursive`]'s source-only marker.
fn visited_key(
    source_key: String,
    options: &crate::markdown::compose::ComposeRequest,
    markdown: &Markdown,
    inherited: &InheritedDiscovery,
) -> String {
    format!(
        "{source_key}\0{:016x}\0{:016x}\0{:016x}",
        frontmatter_digest(markdown),
        options.compose_cache_fingerprint(),
        inherited.digest(),
    )
}

/// The digest of the frontmatter a walked document starts from.
fn frontmatter_digest(markdown: &Markdown) -> u64 {
    biscuit_hash::xx_hash(&serde_json::to_string(markdown.frontmatter().as_map()).unwrap_or_default())
}

/// The source identity of a walk: `nested_key` for `as_markdown` content,
/// otherwise the document's canonical file or URL.
fn walk_source_key(options: &crate::markdown::compose::ComposeRequest, nested_key: Option<String>) -> Option<String> {
    nested_key.or_else(|| match &options.source {
        ComposeSource::File(path) => Some(
            biscuit_file::canonicalize_simplified(path)
                .unwrap_or_else(|_| path.clone())
                .to_string_lossy()
                .to_string(),
        ),
        ComposeSource::Url(url) => Some(url.to_string()),
        ComposeSource::Unknown => None,
    })
}

/// What a local child inherits from the discovery of its parent, beyond the
/// parent's state itself: the inherited values whose executed form discovery
/// cannot know.
#[derive(Debug, Default)]
struct InheritedDiscovery {
    /// Parent `$(...)` values, still unexpanded here, that the child receives
    /// as the executed output of that command.
    pending: Vec<(String, String)>,
    /// Keys whose value reads something discovery does not evaluate (a shell
    /// probe, `as_markdown`, a lazy `current` read), directly or
    /// through another such key.
    unobserved: Vec<String>,
    /// Keys whose value reads a host-declared late root, directly or through
    /// another such key (see `ComposeOptions::with_deferred_shell_roots`).
    deferred: HashSet<String>,
}

impl InheritedDiscovery {
    /// An order-independent identity of these sets, for [`visited_key`].
    fn digest(&self) -> u64 {
        let mut pending: Vec<String> = self.pending.iter().map(|(key, value)| format!("{key}={value}")).collect();
        pending.sort();
        let mut unobserved = self.unobserved.clone();
        unobserved.sort();
        let mut deferred: Vec<&String> = self.deferred.iter().collect();
        deferred.sort();
        biscuit_hash::xx_hash(&format!("{pending:?}\0{unobserved:?}\0{deferred:?}"))
    }
}

/// The keys of `markdown` whose value discovery cannot observe as composition
/// will: every inherited such key the document does not replace, plus every
/// key whose authored value reads a shell probe, `as_markdown`, a lazy root,
/// or another such key. A caller override replaces the authored value, so an
/// overridden key is observable.
fn unobserved_keys(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    inherited: &[String],
) -> Vec<String> {
    let frontmatter = markdown.frontmatter().as_map();
    let overridden = |key: &str| {
        [options.set_overrides.as_ref(), options.data_overrides.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .any(|overrides| overrides.contains_key(key))
            || options.setters.names_whole_key(key)
    };
    let mut unobserved: Vec<String> = inherited
        .iter()
        .filter(|key| !frontmatter.contains_key(*key) && !overridden(key))
        .cloned()
        .collect();
    loop {
        let before = unobserved.len();
        for (key, value) in frontmatter {
            if unobserved.contains(key) || overridden(key) {
                continue;
            }
            let Some(text) = value.as_str() else { continue };
            let reads_unobserved = ExpressionFinder::find_all_plain(text).iter().any(|location| {
                parse(&location.expression).is_ok_and(|expression| {
                    let mut roots = Vec::new();
                    collect_expression_roots(&expression, &mut roots);
                    unevaluated_call(&expression).is_some()
                        || lazy_root_read(&expression).is_some()
                        || roots.iter().any(|root| unobserved.contains(root))
                })
            });
            if reads_unobserved {
                unobserved.push(key.clone());
            }
        }
        if unobserved.len() == before {
            return unobserved;
        }
    }
}

/// The parent's still-unexpanded `$(...)` values that reach this document
/// unchanged through its inherited state.
///
/// A document that sets the key itself (or receives it from a directive
/// `set`) no longer carries the parent's value, so it drops out.
fn still_inherited_pending(
    prepared: &Markdown,
    inherited_pending: &[(String, String)],
) -> Vec<(String, String)> {
    let frontmatter = prepared.frontmatter().as_map();
    inherited_pending
        .iter()
        .filter(|(key, literal)| {
            frontmatter
                .get(key)
                .is_some_and(|value| value.as_str() == Some(literal.as_str()))
        })
        .cloned()
        .collect()
}

/// Rejects an authored transclusion target that reads a frontmatter value whose
/// shell expansion has not run yet.
fn detect_authored_dynamic_target(
    content: &str,
    pending: &[(String, String)],
    ctx: &biscuit_terminal::errors::SourceContext,
    line_offset: usize,
) -> MarkdownResult<()> {
    if pending.is_empty() {
        return Ok(());
    }

    for directive in crate::markdown::compose::directives_api::scan_darkmatter_directives(content)
    {
        if !matches!(
            directive.kind,
            crate::markdown::compose::directives_api::DirectiveKind::File
                | crate::markdown::compose::directives_api::DirectiveKind::Code
                | crate::markdown::compose::directives_api::DirectiveKind::Url
        ) {
            continue;
        }
        let Some(target) = directive.target else {
            continue;
        };
        for location in ExpressionFinder::find_all_plain(&target.value) {
            let Ok(expression) = parse(&location.expression) else {
                continue;
            };
            let mut roots = Vec::new();
            collect_expression_roots(&expression, &mut roots);
            let Some((key, _)) = pending.iter().find(|(key, _)| roots.contains(key)) else {
                continue;
            };
            return Err(ShellExpansionError::DynamicCommandShape {
                ctx: Box::new(ctx.clone()),
                command: content[directive.span.clone()].to_string(),
                key: key.clone(),
                origin: ShellCommandOrigin::Body {
                    line: directive.line + line_offset,
                },
            }
            .into());
        }
    }

    Ok(())
}

/// Rejects a `::file` / `::code` / `::url` target that a collection body
/// repeats for items whose source is not available before execution: a
/// frontmatter value a shell command has yet to produce, or a root the host
/// declares late.
///
/// The target's own text may read only a local (`{{ i }}`), so
/// [`detect_authored_dynamic_target`] cannot see the dependency; it is the
/// region's source that carries it. The error names the authored target and
/// the key it depends on, and nothing has run.
fn detect_dynamic_collection_source(
    content: &str,
    options: &crate::markdown::compose::ComposeRequest,
    pending: &[(String, String)],
    derived: &HashSet<String>,
    ctx: &biscuit_terminal::errors::SourceContext,
    line_offset: usize,
) -> MarkdownResult<()> {
    use crate::markdown::compose::collection_blocks::{CollectionRegion, parser::parse_collection_regions_in};
    use crate::markdown::compose::directives_api::{DirectiveKind, scan_darkmatter_directives};

    if (pending.is_empty() && derived.is_empty() && options.deferred_shell_roots().is_empty())
        || !options.is_enabled(ComposeOperation::CollectionBlocks)
        || !(content.contains("::map") || content.contains("::filter"))
    {
        return Ok(());
    }
    let Ok(regions) = parse_collection_regions_in(content, None, &options.enabled_operations, None) else {
        // The compose pass reports a malformed region with its source link.
        return Ok(());
    };
    let unavailable = |reference: &str| -> Option<String> {
        let root = crate::markdown::compose::expression::fm_namespace::strip_fm_prefix(reference)
            .split('.')
            .next()
            .unwrap_or_default()
            .to_string();
        let pending_key = pending.iter().any(|(key, _)| *key == root);
        (pending_key || derived.contains(&root) || options.deferred_shell_roots().contains(&root)).then_some(root)
    };
    fn walk<'r>(regions: &'r [CollectionRegion], out: &mut Vec<&'r CollectionRegion>) {
        for region in regions {
            out.push(region);
            walk(&region.children, out);
        }
    }
    let mut flat = Vec::new();
    walk(&regions, &mut flat);
    let directives: Vec<_> = scan_darkmatter_directives(content)
        .into_iter()
        .filter(|directive| matches!(directive.kind, DirectiveKind::File | DirectiveKind::Code | DirectiveKind::Url))
        .collect();
    for region in flat {
        let Some(key) = unavailable(&region.header.source.value) else {
            continue;
        };
        if let Some(directive) = directives
            .iter()
            .find(|directive| region.body_span.start <= directive.span.start && directive.span.end <= region.body_span.end)
        {
            return Err(ShellExpansionError::DynamicCommandShape {
                ctx: Box::new(ctx.clone()),
                command: content[directive.span.clone()].to_string(),
                key,
                origin: ShellCommandOrigin::Body { line: directive.line + line_offset },
            }
            .into());
        }
    }
    Ok(())
}

/// Functions whose discovery value differs from their compose value: shell
/// probes answer `false` without launching (R8), `as_markdown` composes
/// nothing, and `ping`/`ping_under` answer `null` without sending ICMP (R6).
const UNEVALUATED_IN_DISCOVERY: &[&str] = &[
    "has_alias",
    "has_builtin_function",
    "has_user_function",
    "can_execute",
    "as_markdown",
    "ping",
    "ping_under",
];

/// Every string-literal `as_markdown` argument in the authored frontmatter and
/// body, including conditional branches and regions discovery never reaches
/// (but not prose an `interpolate=false` inclusion keeps as written).
fn authored_as_markdown_literals(markdown: &Markdown, prose_enabled: bool) -> Vec<String> {
    let mut literals = Vec::new();
    for expression in authored_expressions(markdown, prose_enabled) {
        visit_calls(&expression, &mut |name, args, _locals| {
            if name == "as_markdown"
                && let [Expr::StringLiteral(content)] = args
            {
                literals.push(content.clone());
            }
        });
    }
    literals
}

/// Every `ping`/`ping_under` call in the authored frontmatter and body whose
/// arguments are all literals, including branches discovery never evaluates
/// (but not prose an `interpolate=false` inclusion keeps as written).
///
/// A call whose arguments do not validate is left to the compose pass to
/// reject: preflight reports effects, it does not diagnose authoring.
fn authored_icmp_probes(markdown: &Markdown, options: &crate::markdown::compose::ComposeRequest) -> Vec<PlannedIcmpProbe> {
    let authority = options.icmp_authority().discovering();
    for expression in authored_expressions(markdown, options.prose_enabled()) {
        visit_calls(&expression, &mut |name, args, _locals| {
            if name != "ping" && name != "ping_under" {
                return;
            }
            let literals: Option<Vec<Value>> = args.iter().map(literal_value).collect();
            if let Some(literals) = literals {
                let context = ResolutionContext {
                    icmp: authority.clone(),
                    ..ResolutionContext::new(options.source_file_resolution_context())
                };
                let _ = super::super::expression::functions::call_function(name, &literals, Some(&context));
            }
        });
    }
    authority.take_discovered()
}

/// The JSON value of a literal expression node, or `None` when it is computed.
fn literal_value(expression: &Expr) -> Option<Value> {
    match expression {
        Expr::StringLiteral(text) => Some(Value::String(text.clone())),
        Expr::NumberLiteral(number) => serde_json::Number::from_f64(*number).map(Value::Number),
        _ => None,
    }
}

/// Parsed `{{ … }}` expressions from frontmatter string values and the whole
/// body, code blocks included; with `prose_enabled` false (an
/// `interpolate=false` inclusion), only the body's directive inputs.
fn authored_expressions(markdown: &Markdown, prose_enabled: bool) -> Vec<Expr> {
    let body = match prose_enabled {
        true => std::borrow::Cow::Borrowed(markdown.content()),
        false => std::borrow::Cow::Owned(crate::markdown::compose::interpolation::active_inputs::mask_prose(
            markdown.content(),
            None,
        )),
    };
    markdown
        .frontmatter()
        .as_map()
        .values()
        .filter_map(serde_json::Value::as_str)
        .chain(std::iter::once(body.as_ref()))
        .flat_map(ExpressionFinder::find_all_plain)
        .filter_map(|location| parse(&location.expression).ok())
        .collect()
}

/// Calls `visit` with the name and arguments of every function call in
/// `expression`, outermost first, retaining the enclosing callback bindings.
fn visit_calls(expression: &Expr, visit: &mut impl FnMut(&str, &[Expr], &[&str])) {
    visit_calls_in_scope(expression, &[], visit);
}

fn visit_calls_in_scope(expression: &Expr, locals: &[&str], visit: &mut impl FnMut(&str, &[Expr], &[&str])) {
    match expression {
        Expr::CallbackCall { args, .. } => {
            use crate::markdown::compose::expression::CallArgument;
            for arg in args {
                match arg {
                    CallArgument::Value(value) => visit_calls_in_scope(value, locals, visit),
                    CallArgument::Callback(callback) => {
                        let mut inner = locals.to_vec();
                        inner.extend(callback.pattern.names());
                        visit_calls_in_scope(&callback.body, &inner, visit);
                    }
                }
            }
        }
        Expr::FunctionCall { name, args } => {
            visit(name, args, locals);
            for argument in args {
                visit_calls_in_scope(argument, locals, visit);
            }
        }
        Expr::UnaryNot(inner)
        | Expr::UnaryMinus(inner)
        | Expr::Paren(inner)
        | Expr::MemberAccess { base: inner, .. } => visit_calls_in_scope(inner, locals, visit),
        Expr::LogicalOr { left, right } => {
            visit_calls_in_scope(left, locals, visit);
            visit_calls_in_scope(right, locals, visit);
        }
        Expr::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            visit_calls_in_scope(condition, locals, visit);
            visit_calls_in_scope(then_branch, locals, visit);
            visit_calls_in_scope(else_branch, locals, visit);
        }
        Expr::Comparison { left, right, .. } | Expr::Binary { left, right, .. } => {
            visit_calls_in_scope(left, locals, visit);
            visit_calls_in_scope(right, locals, visit);
        }
        Expr::Index { base, index } => {
            visit_calls_in_scope(base, locals, visit);
            visit_calls_in_scope(index, locals, visit);
        }
        Expr::ArrayLiteral(items) => {
            for item in items {
                visit_calls_in_scope(item, locals, visit);
            }
        }
        Expr::ObjectLiteral(entries) => {
            for value in entries.iter().map(ObjectEntry::value) {
                visit_calls_in_scope(value, locals, visit);
            }
        }
        Expr::Variable(_) | Expr::StringLiteral(_) | Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => {}
    }
}

/// The lazy `current` root, if `expression` reads it.
///
/// Discovery observes no lazy value, and composition reads one when the
/// command is reached, so a command built from one has no bytes discovery can
/// approve.
fn lazy_root_read(expression: &Expr) -> Option<String> {
    let mut roots = Vec::new();
    collect_expression_roots(expression, &mut roots);
    roots
        .into_iter()
        .find(|root| root == "current")
        .map(|root| format!("`{root}.*`, which is read when the command runs"))
}

/// The unobserved frontmatter key `expression` reads, if any.
fn unobserved_read(expression: &Expr, unobserved: &[String]) -> Option<String> {
    let mut roots = Vec::new();
    collect_expression_roots(expression, &mut roots);
    roots
        .into_iter()
        .find(|root| unobserved.contains(root))
        .map(|key| format!("frontmatter.{key}, whose value discovery does not observe"))
}

/// The first function in [`UNEVALUATED_IN_DISCOVERY`] that `expression` calls.
fn unevaluated_call(expression: &Expr) -> Option<String> {
    let mut found = None;
    visit_calls(expression, &mut |name, _, _locals| {
        if found.is_none() && UNEVALUATED_IN_DISCOVERY.contains(&name) {
            found = Some(format!("{name}()"));
        }
    });
    found
}

/// Fails with [`ShellExpansionError::UnevaluatedDependencyShape`] when the
/// approved shape of a command or nested content would depend on a value
/// discovery does not produce faithfully:
///
/// - a body `::shell` line, shell-block body, or transclusion target, or a
///   top-level frontmatter `$(...)` value, embedding an expression that calls
///   a function in [`UNEVALUATED_IN_DISCOVERY`];
/// - an `as_markdown` call whose argument is not a string literal and reads
///   such a function or a frontmatter value still pending shell expansion.
///
/// A non-literal `as_markdown` argument built only from values discovery
/// evaluates is recorded during discovery and walked like any other content.
fn detect_unevaluated_dependency_shape(
    markdown: &Markdown,
    pending: &[(String, String)],
    unobserved: &[String],
    ctx: &biscuit_terminal::errors::SourceContext,
    line_offset: usize,
) -> MarkdownResult<()> {
    let error = |command: String, dependency: String, origin: ShellCommandOrigin| {
        Err(ShellExpansionError::UnevaluatedDependencyShape {
            ctx: Box::new(ctx.clone()),
            command,
            dependency,
            origin,
        }
        .into())
    };

    for (key, value) in markdown.frontmatter().as_map() {
        let Some(text) = value.as_str() else { continue };
        let origin = || ShellCommandOrigin::Frontmatter {
            key: key.clone(),
            line: authored_key_line(markdown, ctx, key),
        };
        for location in ExpressionFinder::find_all_plain(text) {
            let Ok(expression) = parse(&location.expression) else { continue };
            if text.trim_start().starts_with("$(")
                && let Some(dependency) = unevaluated_call(&expression)
                    .or_else(|| lazy_root_read(&expression))
                    .or_else(|| unobserved_read(&expression, unobserved))
            {
                return error(text.to_string(), dependency, origin());
            }
            if let Some(dependency) = dynamic_nested_dependency(&expression, pending, unobserved) {
                return error(text.to_string(), dependency, origin());
            }
        }
    }

    let content = markdown.content();
    let mut effect_spans: Vec<Range<usize>> = block_pairs::scan_block_pairs(content)
        .unwrap_or_default()
        .into_iter()
        .filter(|pair| matches!(pair.kind, block_pairs::BlockOpenKind::Shell))
        .map(|pair| pair.body_span)
        .collect();
    effect_spans.extend(
        crate::markdown::compose::directives_api::scan_darkmatter_directives(content)
            .into_iter()
            .filter(|directive| {
                matches!(
                    directive.kind,
                    crate::markdown::compose::directives_api::DirectiveKind::File
                        | crate::markdown::compose::directives_api::DirectiveKind::Code
                        | crate::markdown::compose::directives_api::DirectiveKind::Url
                )
            })
            .filter_map(|directive| directive.target.map(|target| target.span)),
    );
    for location in ExpressionFinder::new(content).find_all() {
        let Ok(expression) = parse(&location.expression) else { continue };
        let line_start = content[..location.start].rfind('\n').map_or(0, |at| at + 1);
        let line_end = content[location.start..]
            .find('\n')
            .map_or(content.len(), |at| location.start + at);
        let line = strip_blockquote_prefix(content[line_start..line_end].trim());
        let origin = ShellCommandOrigin::Body {
            line: content[..location.start].matches('\n').count() + 1 + line_offset,
        };
        let in_effect = line == "::shell"
            || line.starts_with("::shell ")
            || line.starts_with("::shell\t")
            || effect_spans
                .iter()
                .any(|span| location.start >= span.start && location.start < span.end);
        if in_effect
            && let Some(dependency) = unevaluated_call(&expression)
                .or_else(|| lazy_root_read(&expression))
                .or_else(|| unobserved_read(&expression, unobserved))
        {
            return error(line.to_string(), dependency, origin);
        }
        if let Some(dependency) = dynamic_nested_dependency(&expression, pending, unobserved) {
            return error(line.to_string(), dependency, origin);
        }
    }
    Ok(())
}

/// The unevaluated dependency of a non-literal `as_markdown` argument, if any.
fn dynamic_nested_dependency(
    expression: &Expr,
    pending: &[(String, String)],
    unobserved: &[String],
) -> Option<String> {
    let mut found = None;
    visit_calls(expression, &mut |name, args, locals| {
        if found.is_some() || name != "as_markdown" {
            return;
        }
        let [argument] = args else { return };
        if matches!(argument, Expr::StringLiteral(_)) {
            return;
        }
        let mut roots = Vec::new();
        collect_expression_roots_in_scope(argument, locals, &mut roots);
        found = unevaluated_call(argument)
            .or_else(|| lazy_root_read(argument))
            .or_else(|| roots.iter().find(|root| unobserved.contains(root))
                .map(|key| format!("frontmatter.{key}, whose value discovery does not observe")))
            .or_else(|| {
                pending
                    .iter()
                    .find(|(key, _)| roots.contains(key))
                    .map(|(key, _)| format!("frontmatter.{key}, which frontmatter shell expansion resolves"))
            });
    });
    found
}

fn collect_expression_roots(expression: &Expr, roots: &mut Vec<String>) {
    collect_expression_roots_in_scope(expression, &[], roots);
}

fn collect_expression_roots_in_scope(expression: &Expr, locals: &[&str], roots: &mut Vec<String>) {
    use crate::markdown::compose::expression::{AccessStep, static_access_reads_in_scope};
    for read in static_access_reads_in_scope(expression, locals) {
        let path = read.variable;
        let root = if path == "fm" {
            match read.steps.first() {
                Some(AccessStep::Key(key) | AccessStep::Member(key)) => *key,
                _ => continue,
            }
        } else {
            path.strip_prefix("fm.").unwrap_or(path).split('.').next().unwrap_or(path)
        };
        if root.is_empty() { continue; }
        roots.push(root.to_string());
    }
}

/// Fails with [`ShellExpansionError::DynamicCommandShape`] when a pending
/// frontmatter shell value has been interpolated into a body shell command or
/// transclusion target.
fn detect_dynamic_command_shape(
    content: &str,
    pending: &[(String, String)],
    ctx: &biscuit_terminal::errors::SourceContext,
    line_offset: usize,
) -> MarkdownResult<()> {
    if pending.is_empty() {
        return Ok(());
    }

    let shell_block_spans: Vec<Range<usize>> = block_pairs::scan_block_pairs(content)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| matches!(p.kind, block_pairs::BlockOpenKind::Shell))
        .map(|p| p.body_span)
        .collect();
    let transclusion_target_spans: Vec<Range<usize>> =
        crate::markdown::compose::directives_api::scan_darkmatter_directives(content)
            .into_iter()
            .filter(|directive| {
                matches!(
                    directive.kind,
                    crate::markdown::compose::directives_api::DirectiveKind::File
                        | crate::markdown::compose::directives_api::DirectiveKind::Code
                        | crate::markdown::compose::directives_api::DirectiveKind::Url
                )
            })
            .filter_map(|directive| directive.target.map(|target| target.span))
            .collect();

    for (key, literal) in pending {
        let mut from = 0usize;
        while let Some(rel) = content[from..].find(literal.as_str()) {
            let at = from + rel;
            from = at + literal.len();

            let line_start = content[..at].rfind('\n').map(|p| p + 1).unwrap_or(0);
            let line_end = content[at..]
                .find('\n')
                .map(|p| at + p)
                .unwrap_or(content.len());
            let line = strip_blockquote_prefix(content[line_start..line_end].trim());
            let in_shell_directive =
                line == "::shell" || line.starts_with("::shell ") || line.starts_with("::shell\t");
            let in_shell_block = shell_block_spans
                .iter()
                .any(|span| at >= span.start && at < span.end);
            let in_transclusion_target = transclusion_target_spans
                .iter()
                .any(|span| at >= span.start && at < span.end);

            if in_shell_directive || in_shell_block || in_transclusion_target {
                let line_number = content[..at].matches('\n').count() + 1 + line_offset;
                return Err(ShellExpansionError::DynamicCommandShape {
                    ctx: Box::new(ctx.clone()),
                    command: line.to_string(),
                    key: key.clone(),
                    origin: ShellCommandOrigin::Body { line: line_number },
                }
                .into());
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Markdown;
    use crate::markdown::compose::ComposeOptions;
    use std::io::Write;
    use tempfile::TempDir;

    /// A nested composition named in a spread operand is walked, even when
    /// a later field overwrites the key it supplies.
    #[test]
    fn object_spread_operands_are_scanned_even_when_overwritten() {
        let md: Markdown = "---\nv: \"{{ { ...{ k: as_markdown('fm.md') }, k: 1 } }}\"\n---\n{{ { ...{ k: as_markdown('body.md') }, k: 1 } }}\n".into();
        assert_eq!(authored_as_markdown_literals(&md, true), ["fm.md", "body.md"]);
    }

    #[test]
    fn authored_target_and_pending_shell_data_identify_the_same_dependency() {
        let md: Markdown = "---\nchild: \"$(printf child.md)\"\n---\n::file {{child}}\n".into();
        let ctx = md.full_source_context_for_errors();
        let pending = pending_shell_literals(
            &md,
            &FrontmatterProvenance::all_authored(md.frontmatter()),
            &ctx,
        );
        assert_eq!(pending, vec![("child".to_string(), "$(printf child.md)".to_string())]);

        let directive = crate::markdown::compose::directives_api::scan_darkmatter_directives(
            md.content(),
        )
        .into_iter()
        .next()
        .expect("authored directive");
        let target = directive.target.expect("authored target span");
        assert_eq!(&md.content()[target.span.clone()], "{{child}}");
        let expressions = ExpressionFinder::find_all_plain(&target.value);
        assert_eq!(expressions.len(), 1);
        assert_eq!(expressions[0].expression, pending[0].0);
    }

    #[test]
    fn runtime_page_blocks_suppress_guarded_null_target() {
        let content = "---\n$schema:\n  log: file\n---\n\n::block when=\"file_exists(log)\"\n::file {{log}}\n::end-block\n";
        let md: Markdown = content.into();
        let (composed, report) = md.compose_with(&crate::markdown::compose::test_request(ComposeOptions::new())).unwrap();
        assert!(!composed.content().contains("::file"), "{}", composed.content());
        assert!(
            report.warnings.iter().all(|warning| !warning.message.contains("nullable target")),
            "a runtime-suppressed directive must not warn: {:?}",
            report.warnings
        );
    }

    #[test]
    fn condition_blind_preflight_skips_null_edge_but_keeps_concrete_sibling() {
        let temp = TempDir::new().unwrap();
        let child = temp.path().join("child.md");
        std::fs::write(&child, "# Child\n::shell echo sibling-command\n").unwrap();
        let root = temp.path().join("root.md");
        let content = "---\n$schema:\n  log: file\n---\n\n::block when=\"file_exists(log)\"\n::file {{log}}\n::end-block\n\n::file ./child.md when=false\n";
        std::fs::write(&root, content).unwrap();
        let md = Markdown::try_from(root.as_path()).unwrap();
        let (entries, graph) = collect_shell_commands_with_graph(
            &md,
            &crate::markdown::compose::test_request(ComposeOptions::new().with_source_file(&root)),
        )
        .expect("nullable target must not abort condition-blind preflight");
        assert_eq!(entries.len(), 1, "entries: {entries:?}");
        assert_eq!(entries[0].raw_command, "echo sibling-command");
        assert_eq!(graph.edges.len(), 1, "only the concrete child forms an edge");
        assert_eq!(graph.children.len(), 1, "only the concrete child is retained");
    }

    /// A guarded local target that does not exist is a candidate a guard can
    /// leave out: discovery skips it without a target or warning and still
    /// walks its sibling. The same miss with no guard, or a guard that is
    /// only a `sort=`, keeps the ordinary failure.
    #[test]
    fn guarded_inclusion_discovery_skips_a_guarded_local_miss_only() {
        let temp = TempDir::new().unwrap();
        std::fs::write(temp.path().join("child.md"), "::shell echo sibling-command\n").unwrap();
        let root = temp.path().join("root.md");
        let discover = |body: &str| {
            std::fs::write(&root, format!("---\nnames: [a]\n$schema:\n  names: string[](required)\n---\n{body}\n::file ./child.md when=\"false\"\n")).unwrap();
            let md = Markdown::try_from(root.as_path()).unwrap();
            collect_shell_commands_with_graph(
                &md,
                &crate::markdown::compose::test_request(ComposeOptions::new().with_source_file(&root)),
            )
        };
        for body in [
            "::file ./absent.md when=\"false\"",
            "::file ./absent.md when=\"file_exists('./absent.md')\"",
            "::code ./absent.rs when=\"false\"",
            "::block when=\"false\"\n::file ./absent.md\n::end-block",
            "::block when=\"false\"\n::code ./absent.rs\n::end-block",
            "::filter names \"n => false\"\n::file ./absent-{{ n }}.md\n::end-filter",
            "::map names filter=\"n => false\"\n::file ./absent-{{ i }}.md\n::end-map",
        ] {
            let (entries, graph) = discover(body).unwrap_or_else(|error| panic!("{body}: {error}"));
            let commands: Vec<_> = entries.iter().map(|entry| entry.raw_command.as_str()).collect();
            assert_eq!(commands, ["echo sibling-command"], "{body}");
            assert_eq!(graph.edges.len(), 1, "{body}: only the sibling is an edge");
            assert!(graph.targets.is_empty(), "{body}: a missing guarded target records nothing");
        }
        for body in [
            "::file ./absent.md",
            "::code ./absent.rs",
            "::block\n::file ./absent.md\n::end-block",
            "::map names sort=\"n => n\"\n::file ./absent-{{ i }}.md\n::end-map",
        ] {
            let error = discover(body).expect_err(body);
            let crate::markdown::types::MarkdownError::Transclusion(transclusion) = error.without_iteration() else {
                panic!("{body}: {error:?}");
            };
            assert_eq!(transclusion.resolution_failure(), Some(biscuit_file::ResolutionFailure::NoMatch), "{body}");
        }
    }

    #[test]
    fn unguarded_null_target_is_skipped_with_one_warning() {
        let content = "---\n$schema:\n  log: file\n---\n\n::file {{log}}\n";
        let md: Markdown = content.into();
        let (composed, report) = md
            .compose_with(&crate::markdown::compose::test_request(ComposeOptions::new()))
            .expect("unguarded null target must compose");
        assert!(!composed.content().contains("::file"));
        let warnings: Vec<_> = report
            .warnings
            .iter()
            .filter(|warning| warning.message.contains("nullable target"))
            .collect();
        assert_eq!(warnings.len(), 1, "warnings: {:?}", report.warnings);
        assert!(warnings[0].message.contains("log"));
        assert!(warnings[0].message.contains("null"));
    }

    #[test]
    fn unguarded_empty_string_target_keeps_its_typed_reason() {
        let content = "---\nlog: \"\"\n---\n\n::file {{log}}\n";
        let md: Markdown = content.into();
        let (composed, report) = md
            .compose_with(&crate::markdown::compose::test_request(ComposeOptions::new()))
            .expect("empty-string target must compose");
        assert!(!composed.content().contains("::file"));
        let warnings: Vec<_> = report
            .warnings
            .iter()
            .filter(|warning| warning.message.contains("nullable target"))
            .collect();
        assert_eq!(warnings.len(), 1, "warnings: {:?}", report.warnings);
        assert!(warnings[0].message.contains("log"));
        assert!(warnings[0].message.contains("empty string"));
        assert!(!warnings[0].message.contains("evaluated to null"));
    }

    #[test]
    fn authored_empty_targets_remain_errors_and_mixed_targets_remain_paths() {
        for content in ["::file\n", "::file \"\"\n"] {
            let md: Markdown = content.into();
            assert!(md.compose_with(&crate::markdown::compose::test_request(ComposeOptions::new())).is_err(), "{content:?}");
        }

        let content = "::file \"{{dir}}/log.md\"\n";
        let parsed = transclusion::parse_directives(
            content,
            Markdown::from(content).source_context_for_errors(),
        )
        .unwrap();
        assert_eq!(parsed[0].raw_target, "{{dir}}/log.md");
    }

    #[test]
    fn malformed_directive_in_false_block_has_distinct_runtime_and_preflight_outcomes() {
        let content = "---\nenabled: false\n---\n\n::block when=\"enabled\"\n::file\n::end-block\n";
        let md: Markdown = content.into();
        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(ComposeOptions::new())).unwrap();
        assert!(!composed.content().contains("::file"));

        let error = collect_shell_commands(&md, &crate::markdown::compose::test_request(ComposeOptions::new()))
            .expect_err("condition-blind preflight must reject authored malformed syntax");
        assert!(error.to_string().contains("Failed to parse directive"));
    }

    #[test]
    fn preflight_parse_errors_use_file_relative_lines() {
        for frontmatter in [
            "---\na: 1\n---\n",
            "---\na: 1\nb: 2\nc: 3\n---\n",
            "---\na: 1\nb: 2\nc: 3\nd: 4\ne: 5\nf: 6\n---\n",
        ] {
            let content = format!("{frontmatter}\n# Body\n::file\n");
            let expected_line = content[..content.find("::file").unwrap()].matches('\n').count() + 1;
            let md: Markdown = content.into();
            let error = collect_shell_commands(&md, &crate::markdown::compose::test_request(ComposeOptions::new()))
                .expect_err("malformed directive");
            let crate::markdown::types::MarkdownError::Transclusion(error) = error else {
                panic!("expected transclusion error");
            };
            let transclusion::TransclusionError::ParseDirective { line, ctx, .. } = *error else {
                panic!("expected directive parse error");
            };
            assert_eq!(line, expected_line, "reported line must be the directive's file line");
            assert!(ctx.content.lines().nth(line - 1).is_some_and(|line| line.contains("::file")));
        }
    }

    #[test]
    fn pending_shell_target_is_rejected_before_child_command_approval() {
        let temp = TempDir::new().unwrap();
        let child = temp.path().join("child.md");
        std::fs::write(&child, "::shell touch should-not-be-approved\n").unwrap();
        let root = temp.path().join("root.md");
        let content = "---\nchild: \"$(printf child.md)\"\n---\n::file {{child}}\n";
        std::fs::write(&root, content).unwrap();
        let md = Markdown::try_from(root.as_path()).unwrap();
        let error = collect_shell_commands(
            &md,
            &crate::markdown::compose::test_request(ComposeOptions::new().with_source_file(&root)),
        )
        .expect_err("pending target must fail as a dynamic command shape");
        let message = error.to_string();
        assert!(message.contains("child"), "pending target must fail as a dynamic command shape: {message}");
        assert!(message.contains("dynamic"), "pending target must fail as a dynamic command shape: {message}");
        assert!(!message.contains("should-not-be-approved"), "{message}");
    }

    #[test]
    fn discovers_shell_directives_in_simple_document() {
        let content = "# Test\n::shell echo hello\n::shell ls -la\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].executable, "echo");
        assert_eq!(entries[0].args, vec!["hello"]);
        assert_eq!(entries[1].executable, "ls");
        assert_eq!(entries[1].args, vec!["-la"]);
    }

    #[test]
    fn discovers_directives_in_transcluded_files() {
        let temp_dir = TempDir::new().unwrap();

        let child_path = temp_dir.path().join("child.md");
        let mut child_file = std::fs::File::create(&child_path).unwrap();
        writeln!(child_file, "::shell echo child").unwrap();

        let root_path = temp_dir.path().join("root.md");
        let mut root_file = std::fs::File::create(&root_path).unwrap();
        writeln!(root_file, "::shell echo root").unwrap();
        writeln!(root_file, "::file ./child.md").unwrap();

        let root_content = std::fs::read_to_string(&root_path).unwrap();
        let md: Markdown = root_content.into();
        let options = ComposeOptions::new().with_source_file(&root_path);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 2);
        let raw_commands: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(raw_commands.contains(&"echo root"));
        assert!(raw_commands.contains(&"echo child"));
    }

    #[test]
    fn deduplicates_by_normalized_form() {
        let content = "::shell echo hello\n::shell echo hello\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].normalized, "echo hello");
    }

    #[test]
    fn defers_keys_referencing_shell_pending_values() {
        let content = "---\ndir: \"$(dirname '{{spec}}')\"\nreview: \"{{ dir + '/review-' + iteration + '.md' }}\"\n---\nbody\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new().with_set_overrides(serde_json::json!({
            "spec": "features/rough-edges/spec.md",
            "iteration": "1",
        }));

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].executable, "dirname");
        assert_eq!(entries[0].args, vec!["features/rough-edges/spec.md"]);
    }

    /// Regression for the `review-feature.md` "command not pre-approved" bug.
    ///
    /// `dir` is a shell-pending directive whose template (`{{ spec || design }}`)
    /// is transitively blocked because `design` references `dir`, so it resolves
    /// only in the post-main fallback pass. A sibling `iteration` key calls
    /// `file_exists()` — a filesystem function that errors in the context-free
    /// pre-flight pass. Before the fix, that error aborted the interpolation
    /// before the fallback ran, so the command was collected with its raw
    /// `{{ … }}` template; execution then ran the resolved form, yielding a
    /// spurious "command not pre-approved". The collected argument must be the
    /// resolved path.
    #[test]
    fn collects_resolved_command_despite_context_requiring_sibling_key() {
        let content = "---\n\
dir: \"$(dirname '{{ spec || design }}')\"\n\
design: \"{{ file_exists(dir + '/design.md') ? dir + '/design.md' : null }}\"\n\
iteration: \"{{ file_exists('design.md') ? 2 : 1 }}\"\n\
---\nbody\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new().with_set_overrides(serde_json::json!({
            "spec": "fixes/x/spec.md",
        }));

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1, "exactly one shell command (dir)");
        assert_eq!(entries[0].executable, "dirname");
        assert_eq!(
            entries[0].args,
            vec!["fixes/x/spec.md"],
            "must collect the resolved argument, not the raw {{{{ }}}} template"
        );
        assert!(
            !entries[0].normalized.contains("{{"),
            "no template syntax should survive into the approval set: {:?}",
            entries[0].normalized
        );
    }

    #[test]
    fn preflight_resolves_launch_relative_derived_required_file() {
        let launch_dir = TempDir::new().unwrap();
        gix::init(launch_dir.path()).unwrap();
        let prompt_dir = launch_dir.path().join("prompts");
        std::fs::create_dir_all(&prompt_dir).unwrap();
        let review_dir = launch_dir.path().join("reviews/2026-06-30-replace-expression");
        std::fs::create_dir_all(&review_dir).unwrap();
        std::fs::write(review_dir.join("spec.md"), "# Spec\n").unwrap();
        std::fs::write(
            review_dir.join("plan.md"),
            "---\nstart_phase: 2\ntotal_phases: 3\n---\n# Plan\n",
        )
        .unwrap();

        let prompt_path = prompt_dir.join("implement-plan.md");
        let yaml = "\
$schema:
  phase: 'number(required)'
  total_phases: 'number(required)'
  plan: 'file(required)'
  spec: file
plan: \"{{ file_exists(spec) ? dirname(spec) + '/plan.md' : null }}\"
phase: \"{{ file_exists(plan) ? frontmatter(plan, 'start_phase') || 1 : null }}\"
total_phases: \"{{ file_exists(plan) ? frontmatter(plan, 'total_phases') : 0 }}\"
spec: \"{{ file_exists(plan) ? dirname(plan) + '/spec.md' : null }}\"
";
        let content = format!("---\n{yaml}---\nbody\n");
        std::fs::write(&prompt_path, &content).unwrap();
        let md = Markdown::try_from_content(content.to_string()).unwrap();
        assert!(
            md.frontmatter().as_map().get("$schema").is_some_and(|v| v.is_object()),
            "fixture must parse $schema as an object, got {:?}",
            md.frontmatter().as_map().get("$schema")
        );
        let options = ComposeOptions::new()
            .with_source_file(&prompt_path)
            .with_file_ref_fallback_dir(launch_dir.path())
            .with_set_overrides(serde_json::json!({
                "spec": "reviews/2026-06-30-replace-expression/spec.md",
            }));

        md.compose_preflight(&crate::markdown::compose::test_request(options.clone()))
            .expect("preflight should resolve the derived plan through the request context");
    }

    /// Regression for the review-4 "approves the WRONG command" bug.
    ///
    /// `cmd` is a `$(...)` directive whose argument interpolates `exists`, a
    /// sibling that calls `frontmatter()` on a file that does not exist — a
    /// context-requiring filesystem function that errors in the pre-flight
    /// resolution pass. Before the fix, the best-effort interpolation
    /// substituted the errored key as empty, so the collector approved `echo`
    /// (empty arg) while execution ran the resolved form, yielding the
    /// misleading "command not pre-approved … bug in the pre-flight scanner".
    /// The collector must instead reject the command as a dynamic shape and
    /// never put the wrong (or template-bearing) command in the approval set.
    ///
    /// `file_exists()` no longer drives this path: since pre-flight gained a
    /// resolution context (launch-relative derived-file support), a missing
    /// local path resolves to `false` — the same value execution produces — so
    /// such a command is correctly approved (see
    /// `collects_resolved_command_despite_context_requiring_sibling_key`).
    /// `frontmatter()` on an absent file still errors, keeping the
    /// errored-dependency deferral live.
    #[test]
    fn rejects_command_depending_on_context_requiring_sibling_key() {
        let content = "---\n\
exists: \"{{ frontmatter('missing-sibling.md', 'x') }}\"\n\
cmd: \"$(echo '{{ exists }}')\"\n\
---\nbody\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let err = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("frontmatter.cmd") && msg.contains("'exists'"),
            "error must name the dynamic command and its dependency: {msg}"
        );
        assert!(
            !msg.contains("not pre-approved"),
            "must not surface as the late NotPreApproved scanner-bug error: {msg}"
        );
        assert!(
            !msg.contains("bug in the pre-flight scanner"),
            "must be a clear dynamic-shape error, not the misleading scanner-bug message: {msg}"
        );
    }

    /// The dynamic-shape rejection must be scoped to keys that genuinely cannot
    /// resolve context-free. A `$(...)` command whose argument interpolates a
    /// sibling that IS context-free-resolvable (here a plain templated key that
    /// folds to a literal) must still collect its fully-resolved command — the
    /// fix must not over-reject.
    #[test]
    fn still_collects_command_depending_on_context_free_sibling_key() {
        let content = "---\n\
name: \"{{ 'wor' + 'ld' }}\"\n\
cmd: \"$(echo '{{ name }}')\"\n\
---\nbody\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();
        assert_eq!(entries.len(), 1, "entries: {entries:?}");
        assert_eq!(entries[0].executable, "echo");
        assert_eq!(entries[0].args, vec!["world"]);
        assert!(
            !entries[0].normalized.contains("{{"),
            "no template syntax should survive: {:?}",
            entries[0].normalized
        );
    }

    #[test]
    fn resolves_interpolated_variables_before_scanning() {
        let content = "---\ncmd_arg: world\n---\n::shell echo {{cmd_arg}}\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo world");
    }

    #[test]
    fn ignores_directives_in_code_blocks() {
        let content = "::shell echo outside\n\n```bash\n::shell echo inside\n```\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo outside");
    }

    #[test]
    fn empty_document_returns_empty_vec() {
        let md: Markdown = "# Just a heading\n\nSome text.\n".into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert!(entries.is_empty());
    }

    /// T1: approval is condition-blind — a command in a `when=`-false page block
    /// is still collected.
    #[test]
    fn includes_directives_inside_false_page_blocks() {
        let content = "\
---
include_shell: false
---
::shell echo always
::block when=\"include_shell\"
::shell echo conditional
::end-block
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(raw.contains(&"echo always"), "raw: {raw:?}");
        assert!(raw.contains(&"echo conditional"), "raw: {raw:?}");
    }

    /// T1: a command inside a `when=`-false page block nested in a shell block
    /// is still collected.
    #[test]
    fn includes_shell_block_commands_inside_false_page_blocks() {
        let content = "\
---
include_shell: false
---
::shell echo always
::block when=\"include_shell\"
::shell-block
echo conditional
::end-block
::end-block
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(raw.contains(&"echo always"), "raw: {raw:?}");
        assert!(raw.contains(&"echo conditional"), "raw: {raw:?}");
    }

    /// T1: a command in a false-condition transclusion is still collected.
    #[test]
    fn includes_frontmatter_shell_commands_in_false_transclusions() {
        let temp_dir = TempDir::new().unwrap();

        let child_path = temp_dir.path().join("child.md");
        std::fs::write(&child_path, "---\ncmd: \"$(echo hidden)\"\n---\n# Child\n").unwrap();

        let root_path = temp_dir.path().join("root.md");
        std::fs::write(
            &root_path,
            "---\ninclude_child: false\n---\n::file ./child.md when=\"include_child\"\n",
        )
        .unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let options = ComposeOptions::new().with_source_file(&root_path);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1, "entries: {entries:?}");
        assert_eq!(entries[0].raw_command, "echo hidden");
    }

    /// T1: a body command in a false-condition transclusion is still collected.
    #[test]
    fn includes_body_shell_commands_in_false_transclusions() {
        let temp_dir = TempDir::new().unwrap();

        let child_path = temp_dir.path().join("child.md");
        std::fs::write(&child_path, "# Child\n::shell echo hidden-body\n").unwrap();

        let root_path = temp_dir.path().join("root.md");
        std::fs::write(
            &root_path,
            "---\ninclude_child: false\n---\n::file ./child.md when=\"include_child\"\n",
        )
        .unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let options = ComposeOptions::new().with_source_file(&root_path);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1, "entries: {entries:?}");
        assert_eq!(entries[0].raw_command, "echo hidden-body");
    }

    #[test]
    fn discovers_directives_introduced_by_text_replacement() {
        let content = "\
---
replace:
  PLACEHOLDER: \"echo replaced\"
---
::shell PLACEHOLDER
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo replaced");
    }

    #[test]
    fn transclusion_provenance_attributes_to_child_file() {
        let temp_dir = TempDir::new().unwrap();

        let child_path = temp_dir.path().join("child.md");
        let mut child_file = std::fs::File::create(&child_path).unwrap();
        writeln!(child_file, "# Child").unwrap();
        writeln!(child_file, "::shell echo from-child").unwrap();

        let root_path = temp_dir.path().join("root.md");
        let mut root_file = std::fs::File::create(&root_path).unwrap();
        writeln!(root_file, "::shell echo from-root").unwrap();
        writeln!(root_file, "::file ./child.md").unwrap();

        let root_content = std::fs::read_to_string(&root_path).unwrap();
        let md: Markdown = root_content.into();
        let options = ComposeOptions::new().with_source_file(&root_path);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 2);

        let root_entry = entries
            .iter()
            .find(|e| e.raw_command == "echo from-root")
            .unwrap();
        assert_eq!(
            root_entry.source_file.canonicalize().unwrap(),
            root_path.canonicalize().unwrap()
        );

        let child_entry = entries
            .iter()
            .find(|e| e.raw_command == "echo from-child")
            .unwrap();
        assert_eq!(
            child_entry.source_file.canonicalize().unwrap(),
            child_path.canonicalize().unwrap()
        );
        let ShellCommandOrigin::Authored { site, at } = &child_entry.origin else {
            panic!("a file-backed body command is placed: {:?}", child_entry.origin);
        };
        assert_eq!(**site, ShellCommandOrigin::Body { line: 2 }, "line should be 2 in the child file");
        assert_eq!((at.line(), at.column()), (2, 1));
        // The entry holds the child's own context, so a refusal is never
        // reported at the child's line in the root.
        let context = child_entry.context.as_ref().expect("a placed entry keeps its file's context");
        assert_eq!(context.absolute.canonicalize().unwrap(), child_path.canonicalize().unwrap());
        assert!(context.content.contains("echo from-child"), "{:?}", context.content);
    }

    #[test]
    fn discovers_frontmatter_shell_commands() {
        let content = "---\nfiles: \"$(sniff repo dirty-files)\"\n---\n# Doc\n::shell echo body\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 2, "entries: {entries:?}");
        let executables: Vec<&str> = entries.iter().map(|e| e.executable.as_str()).collect();
        assert!(executables.contains(&"sniff"), "Missing sniff: {executables:?}");
        assert!(executables.contains(&"echo"), "Missing echo: {executables:?}");
    }

    #[test]
    fn discovers_frontmatter_command_when_schema_constrains_the_value() {
        let content = "---\n$schema:\n  tier: 'enum(small, medium, large; required)'\ntier: $(echo small)\n---\n# Doc\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1, "entries: {entries:?}");
        assert_eq!(entries[0].executable, "echo");
        assert_eq!(entries[0].raw_command, "echo small");
    }

    #[test]
    fn discovers_frontmatter_shell_commands_in_transcluded_files() {
        let temp_dir = TempDir::new().unwrap();

        let child_path = temp_dir.path().join("child.md");
        std::fs::write(
            &child_path,
            "---\nchild_cmd: \"$(echo child-frontmatter)\"\n---\n# Child\n",
        )
        .unwrap();

        let root_path = temp_dir.path().join("root.md");
        std::fs::write(&root_path, "::file ./child.md\n").unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let options = ComposeOptions::new().with_source_file(&root_path);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo child-frontmatter");
        assert_eq!(
            entries[0].source_file.canonicalize().unwrap(),
            child_path.canonicalize().unwrap()
        );
        assert_eq!(
            entries[0].origin,
            ShellCommandOrigin::Frontmatter {
                key: "child_cmd".to_string(),
                line: Some(2),
            }
        );
    }

    #[test]
    fn frontmatter_shell_commands_use_frontmatter_origin() {
        let content = "---\nfiles: \"$(echo fm-cmd)\"\n---\n# Doc\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        match &entries[0].origin {
            ShellCommandOrigin::Frontmatter { key, .. } => assert_eq!(key, "files"),
            other => panic!("Expected Frontmatter origin, got: {other:?}"),
        }
    }

    #[test]
    fn frontmatter_and_body_commands_deduplicate() {
        let content = "---\nval: \"$(echo hello)\"\n---\n::shell echo hello\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn frontmatter_interpolation_resolves_before_discovery() {
        let content = "---\nname: world\ncmd: \"$(echo {{name}})\"\n---\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo world");
    }

    #[test]
    fn discovery_uses_external_state_before_frontmatter_scan() {
        let content = "---\ncmd: \"{{tool}}\"\n---\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new()
            .with_external_state(serde_json::json!({"tool": "$(echo external)"}));

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo external");
    }

    #[test]
    fn discovery_uses_set_overrides_before_frontmatter_scan() {
        let content = "---\ncmd: \"$(echo before)\"\n---\n";
        let md: Markdown = content.into();
        let options =
            ComposeOptions::new().with_set_overrides(serde_json::json!({"cmd": "$(echo after)"}));

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo after");
    }

    #[test]
    fn discovery_rejects_interpolated_frontmatter_executable() {
        let content = "---\ncmd_name: echo\ncmd: \"$({{cmd_name}} hello)\"\n---\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let err = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap_err();
        assert!(
            err.to_string()
                .contains("Frontmatter shell executable may not come from interpolation")
        );
    }

    /// T10: a body command embedding a shell-pending frontmatter value is a hard
    /// pre-flight error, not a late `NotPreApproved`.
    #[test]
    fn dynamic_command_shape_in_body_directive_is_rejected() {
        let content = "---\nbranch: $(git branch --show-current)\n---\n::shell git log {{ fm.branch }} -1\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let err = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("depends on frontmatter key 'branch'"),
            "unexpected error: {msg}"
        );
        assert!(
            !msg.contains("not pre-approved"),
            "must not surface as NotPreApproved: {msg}"
        );
    }

    /// A pending frontmatter value referenced only as prose content is fine;
    /// dynamic-shape detection is scoped to shell directives.
    #[test]
    fn dynamic_value_in_prose_is_not_rejected() {
        let content = "---\nbranch: $(git branch --show-current)\n---\nThe branch is {{ fm.branch }}.\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();
        // Only the frontmatter command itself is collected.
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].executable, "git");
    }

    #[test]
    fn body_chain_emits_one_entry_per_action() {
        let content = "::shell echo ok && pwd || ls\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(raw.contains(&"echo ok"), "missing echo ok: {raw:?}");
        assert!(raw.contains(&"pwd"), "missing pwd: {raw:?}");
        assert!(raw.contains(&"ls"), "missing ls: {raw:?}");
    }

    #[test]
    fn frontmatter_chain_emits_one_entry_per_action() {
        let content = "---\nfiles: \"$(echo first || pwd)\"\n---\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let executables: Vec<&str> = entries.iter().map(|e| e.executable.as_str()).collect();
        assert!(executables.contains(&"echo"), "missing echo: {executables:?}");
        assert!(executables.contains(&"pwd"), "missing pwd: {executables:?}");
    }

    #[test]
    fn body_chain_with_redirection_emits_per_action_entries() {
        let content = "::shell echo silent > /dev/null && pwd\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let executables: Vec<&str> = entries.iter().map(|e| e.executable.as_str()).collect();
        assert!(executables.contains(&"echo"));
        assert!(executables.contains(&"pwd"));
    }

    #[test]
    fn discovers_shell_block_commands() {
        let content = "::shell-block\necho hello\necho world\n::end-block\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].raw_command, "echo hello");
        assert_eq!(entries[1].raw_command, "echo world");
        assert_eq!(
            entries[0].origin,
            ShellCommandOrigin::ShellBlock {
                start_line: 1,
                command_line: 2,
            }
        );
    }

    #[test]
    fn shell_block_chain_emits_one_entry_per_action() {
        let content = "::shell-block\necho ok && pwd || ls\n::end-block\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(raw.contains(&"echo ok"), "missing echo ok: {raw:?}");
        assert!(raw.contains(&"pwd"), "missing pwd: {raw:?}");
        assert!(raw.contains(&"ls"), "missing ls: {raw:?}");

        let blocks: Vec<_> = entries
            .iter()
            .filter(|e| matches!(e.origin, ShellCommandOrigin::ShellBlock { .. }))
            .collect();
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn discovers_mixed_shell_and_shell_block_commands() {
        let content = "::shell echo standalone\n::shell-block\necho block\n::end-block\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 2);
        let standalones: Vec<_> = entries
            .iter()
            .filter(|e| matches!(e.origin, ShellCommandOrigin::Body { .. }))
            .collect();
        let blocks: Vec<_> = entries
            .iter()
            .filter(|e| matches!(e.origin, ShellCommandOrigin::ShellBlock { .. }))
            .collect();
        assert_eq!(standalones.len(), 1);
        assert_eq!(blocks.len(), 1);
        assert_eq!(standalones[0].raw_command, "echo standalone");
        assert_eq!(blocks[0].raw_command, "echo block");
    }

    #[test]
    fn shell_block_commands_deduplicate_with_shell_directives() {
        let content = "::shell echo hello\n::shell-block\necho hello\n::end-block\n";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
    }

    /// T1: both branches of a frontmatter ternary surface, condition-blind.
    #[test]
    fn frontmatter_ternary_emits_both_branch_commands() {
        let content = "\
---
flag: true
out: \"$(flag ? echo yes : basename README.md)\"
---
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(raw.contains(&"echo yes"), "missing echo yes: {raw:?}");
        assert!(
            raw.contains(&"basename README.md"),
            "missing basename README.md: {raw:?}"
        );
    }

    #[test]
    fn frontmatter_ternary_empty_branch_emits_nothing() {
        let content = "\
---
flag: true
out: \"$(flag ? echo only : '')\"
---
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].raw_command, "echo only");
    }

    #[test]
    fn frontmatter_ternary_branch_chain_emits_one_entry_per_action() {
        let content = "\
---
flag: true
out: \"$(flag ? echo a && pwd : ls)\"
---
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        let executables: Vec<&str> = entries.iter().map(|e| e.executable.as_str()).collect();
        assert!(executables.contains(&"echo"), "missing echo: {executables:?}");
        assert!(executables.contains(&"pwd"), "missing pwd: {executables:?}");
        assert!(executables.contains(&"ls"), "missing ls: {executables:?}");
    }

    #[test]
    fn frontmatter_ternary_branch_arguments_are_interpolated() {
        let content = "\
---
flag: true
name: README.md
out: \"$(flag ? basename {{name}} : '')\"
---
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].executable, "basename");
        assert_eq!(entries[0].args, vec!["README.md"]);
    }

    #[test]
    fn frontmatter_ternary_branch_rejects_interpolated_executable() {
        let content = "\
---
flag: true
cmd_name: echo
out: \"$(flag ? {{cmd_name}} hi : '')\"
---
";
        let md: Markdown = content.into();
        let options = ComposeOptions::new();

        let err = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap_err();
        assert!(
            err.to_string().contains("may not come from interpolation"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn discovers_shell_block_commands_in_transcluded_files() {
        let temp_dir = TempDir::new().unwrap();

        let child_path = temp_dir.path().join("child.md");
        let mut child_file = std::fs::File::create(&child_path).unwrap();
        writeln!(child_file, "# Child").unwrap();
        writeln!(child_file, "::shell-block").unwrap();
        writeln!(child_file, "echo from-child").unwrap();
        writeln!(child_file, "::end-block").unwrap();

        let root_path = temp_dir.path().join("root.md");
        let mut root_file = std::fs::File::create(&root_path).unwrap();
        writeln!(root_file, "::shell echo from-root").unwrap();
        writeln!(root_file, "::file ./child.md").unwrap();

        let root_content = std::fs::read_to_string(&root_path).unwrap();
        let md: Markdown = root_content.into();
        let options = ComposeOptions::new().with_source_file(&root_path);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        assert_eq!(entries.len(), 2);

        let child_entry = entries
            .iter()
            .find(|e| e.raw_command == "echo from-child")
            .unwrap();
        assert_eq!(
            child_entry.source_file.canonicalize().unwrap(),
            child_path.canonicalize().unwrap()
        );
        // Placed in the child's file, whose context the entry holds.
        let ShellCommandOrigin::Authored { site, at } = &child_entry.origin else {
            panic!("expected a placed origin, got: {:?}", child_entry.origin);
        };
        assert_eq!(**site, ShellCommandOrigin::ShellBlock { start_line: 2, command_line: 3 });
        assert_eq!((at.line(), at.column()), (3, 1));
        let context = child_entry.context.as_ref().expect("a placed entry keeps its file's context");
        assert_eq!(context.absolute.canonicalize().unwrap(), child_path.canonicalize().unwrap());
    }

    /// T1 (remote): a `::url` remote transclusion child contributes its commands
    /// to the approval set. The directive is `::url`-prefixed, not `::file`, so
    /// the collector must traverse both shapes.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn remote_url_transclusion_child_participates_in_preflight() {
        use crate::markdown::compose::remote::RemoteReadConfig;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/child.md"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "# Remote child\n::shell echo remote-body\n::shell echo remote-body-2\n",
            ))
            .mount(&server)
            .await;

        let remote_url = format!("{}/child.md", server.uri());

        let temp_dir = TempDir::new().unwrap();
        let root_path = temp_dir.path().join("root.md");
        std::fs::write(
            &root_path,
            format!("# Root\n::url {remote_url}\n"),
        )
        .unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let config = RemoteReadConfig {
            allowed_hosts: vec!["127.0.0.1".into()],
            ..Default::default()
        };
        let options = ComposeOptions::new()
            .with_source_file(&root_path)
            .with_allow_remote_transclusion(true)
            .with_remote_read_config(config);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();
        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(
            raw.contains(&"echo remote-body"),
            "remote child body command missing from approval set: {raw:?}"
        );
        assert!(
            raw.contains(&"echo remote-body-2"),
            "remote child body command 2 missing from approval set: {raw:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn mixed_case_http_file_target_participates_in_preflight() {
        use crate::markdown::compose::remote::RemoteReadConfig;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/mixed-child.md"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "# Remote child\n::shell echo mixed-case-remote\n",
            ))
            .mount(&server)
            .await;

        let remote_url = server.uri().replacen("http://", "HtTp://", 1);
        let temp_dir = TempDir::new().unwrap();
        let root_path = temp_dir.path().join("root.md");
        std::fs::write(
            &root_path,
            format!("# Root\n::file {remote_url}/mixed-child.md\n"),
        )
        .unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let config = RemoteReadConfig {
            allowed_hosts: vec!["127.0.0.1".into()],
            ..Default::default()
        };
        let options = ComposeOptions::new()
            .with_source_file(&root_path)
            .with_allow_remote_transclusion(true)
            .with_remote_read_config(config);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();
        assert!(
            entries
                .iter()
                .any(|entry| entry.raw_command == "echo mixed-case-remote"),
            "mixed-case HTTP ::file child must participate in preflight: {entries:?}"
        );
    }

    /// T1 (remote, false-`when`): the collector must ignore `when=` even on a
    /// `::url` directive so a dead-branch remote child still appears in the
    /// approval set. Without this, the v2 condition-blind invariant is broken
    /// for remote transclusion.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn remote_url_transclusion_false_when_still_collected() {
        use crate::markdown::compose::remote::RemoteReadConfig;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/hidden.md"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "# Remote child\n::shell echo hidden-remote\n",
            ))
            .mount(&server)
            .await;

        let remote_url = format!("{}/hidden.md", server.uri());

        let temp_dir = TempDir::new().unwrap();
        let root_path = temp_dir.path().join("root.md");
        std::fs::write(
            &root_path,
            format!("---\ninclude_remote: false\n---\n# Root\n::url {remote_url} when=\"include_remote\"\n"),
        )
        .unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let config = RemoteReadConfig {
            allowed_hosts: vec!["127.0.0.1".into()],
            ..Default::default()
        };
        let options = ComposeOptions::new()
            .with_source_file(&root_path)
            .with_allow_remote_transclusion(true)
            .with_remote_read_config(config);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();
        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(
            raw.contains(&"echo hidden-remote"),
            "false-when remote child command must still be in the approval set: {raw:?}"
        );
    }

    /// T1 (remote, frontmatter `prologue`): a `prologue:` URL reference is
    /// resolved by the collector the same way a body `::url` directive is —
    /// the child document's commands are part of the approval set.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn remote_url_frontmatter_prologue_participates_in_preflight() {
        use crate::markdown::compose::remote::RemoteReadConfig;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/prologue-child.md"))
            .respond_with(ResponseTemplate::new(200)
                .set_body_string("# Prologue child\n::shell echo prologue-cmd\n"))
            .mount(&server)
            .await;

        let remote_url = format!("{}/prologue-child.md", server.uri());

        let temp_dir = TempDir::new().unwrap();
        let root_path = temp_dir.path().join("root.md");
        std::fs::write(
            &root_path,
            format!("---\nprologue: \"{remote_url}\"\n---\n# Root\n"),
        )
        .unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let config = RemoteReadConfig {
            allowed_hosts: vec!["127.0.0.1".into()],
            ..Default::default()
        };
        let options = ComposeOptions::new()
            .with_source_file(&root_path)
            .with_allow_remote_transclusion(true)
            .with_remote_read_config(config);

        let entries = collect_shell_commands(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();
        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(
            raw.contains(&"echo prologue-cmd"),
            "remote prologue child command missing from approval set: {raw:?}"
        );
    }

    /// The graph metadata captures the resolved child sources, per-child shell
    /// entries, and the nested child tree. The flat `entries` list is
    /// unchanged — this is additive metadata for downstream reuse.
    #[test]
    fn preflight_graph_attributes_entries_to_their_source_document() {
        let temp_dir = TempDir::new().unwrap();

        let child_path = temp_dir.path().join("child.md");
        std::fs::write(
            &child_path,
            "---\nchild_cmd: \"$(echo child-frontmatter)\"\n---\n# Child\n::shell echo child-body\n",
        )
        .unwrap();

        let root_path = temp_dir.path().join("root.md");
        std::fs::write(
            &root_path,
            "---\nroot_cmd: \"$(echo root-frontmatter)\"\n---\n::shell echo root-body\n::file ./child.md\n",
        )
        .unwrap();

        let md = Markdown::try_from(root_path.as_path()).unwrap();
        let options = ComposeOptions::new().with_source_file(&root_path);

        let (entries, graph) = collect_shell_commands_with_graph(&md, &crate::markdown::compose::test_request(options.clone())).unwrap();

        // The flat approval set is the union, deduped.
        let raw: Vec<&str> = entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(raw.contains(&"echo child-frontmatter"));
        assert!(raw.contains(&"echo child-body"));
        assert!(raw.contains(&"echo root-frontmatter"));
        assert!(raw.contains(&"echo root-body"));

        // The graph node for the root documents its resolved source.
        assert_eq!(
            graph
                .source
                .as_ref()
                .and_then(|p| std::fs::canonicalize(p).ok()),
            std::fs::canonicalize(&root_path).ok(),
            "root graph node must carry the root's resolved source"
        );

        // The root's own entries include only what the root document contains.
        let root_raw: Vec<&str> = graph.entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(root_raw.contains(&"echo root-frontmatter"));
        assert!(root_raw.contains(&"echo root-body"));
        assert!(
            !root_raw.contains(&"echo child-body"),
            "child entries must not be attributed to the root"
        );

        // Exactly one nested child, and its entries are attributed to itself.
        assert_eq!(graph.children.len(), 1, "children: {:?}", graph.children);
        let child = &graph.children[0];
        assert_eq!(
            child
                .source
                .as_ref()
                .and_then(|p| std::fs::canonicalize(p).ok()),
            std::fs::canonicalize(&child_path).ok(),
            "child graph node must carry the child's resolved source"
        );
        let child_raw: Vec<&str> = child.entries.iter().map(|e| e.raw_command.as_str()).collect();
        assert!(child_raw.contains(&"echo child-frontmatter"));
        assert!(child_raw.contains(&"echo child-body"));
        assert!(
            child.children.is_empty(),
            "leaf transclusion should have no nested children"
        );

        // `flattened_entries` gives the union through the graph — the caller
        // gets the same deduped set the flat `entries` carries, just from the
        // hierarchical view.
        let flattened_raw: Vec<&str> = graph
            .flattened_entries()
            .iter()
            .map(|e| e.raw_command.as_str())
            .collect();
        for cmd in ["echo child-frontmatter", "echo child-body", "echo root-frontmatter", "echo root-body"] {
            assert!(flattened_raw.contains(&cmd), "missing {cmd} in flattened: {flattened_raw:?}");
        }
    }

    /// R10-F2: a remote child pre-flight cannot fetch is composition's own
    /// `RemoteFetchFailed` (`dm.transclusion.failure`), not a
    /// `dm.compose.failure` string.
    #[test]
    fn a_failed_remote_child_fetch_keeps_the_transclusion_code() {
        let runtime = remote_fetch::RemoteFetchRuntime::with_policy(
            biscuit_file::file_reference::fetch::FetchPolicy::deny_all(),
        );
        let url = url::Url::parse("https://example.com/child.md").unwrap();
        let error = fetch_remote_child_body(&url, &runtime, None).expect_err("a denied host fails the fetch");
        assert!(
            matches!(&error, crate::markdown::types::MarkdownError::Transclusion(inner)
                if matches!(inner.as_ref(), transclusion::TransclusionError::RemoteFetchFailed { .. })),
            "{error:?}"
        );
        let records = crate::markdown::compose::report_diagnostics::error_diagnostics(&error);
        assert_eq!(records[0].code, "dm.transclusion.failure", "{records:#?}");
    }
}
