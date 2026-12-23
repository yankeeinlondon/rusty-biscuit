//! Pre-flight shell command approval for provider sessions.
//!
//! Scans all sources of shell commands (template directives and lifecycle
//! stacks), checks them against the captured `permissions`, prompts the user for any that
//! need approval, and returns the full pre-approved set.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use darkmatter::lifecycle::preflight::{
    LifecycleShellSites, ShellAuditBindings, ShellWalkOptions, collect_lifecycle_shell_audit,
};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::{BindingView, ExpressionError, RuntimeBinding};
use darkmatter::markdown::compose::{ComposeContext, ComposeRequest};

use crate::composition::error::{CompositionError, ShellApprovalFailure};
use crate::composition::prepare::PromptOrigin;
use darkmatter::markdown::compose::ShellCommandOrigin;
use crate::composition::lifecycle::{LifecycleConfig, LifecycleSignal};
use crate::composition::lifecycle::bindings::{
    EnclosingLoop, LifecycleScope, LifecycleValues, approval_diagnostics, runtime_bindings_enclosed,
};
use crate::harness::shell::{ResolvedSiteApproval, ShellApprovalOptions, tokenize_words_strict};
use darkmatter::markdown::compose::shell_expansion::template::{
    ModeRequirement, ShellCandidate, ShellPreApprovals,
};

/// Result of pre-flight shell command approval.
#[derive(Debug)]
pub struct PreFlightResult {
    /// The approvals granted: normalized resolved bytes, and template shapes
    /// for sites approved by shape.
    pub approved_commands: ShellPreApprovals,
    /// Total commands discovered across all sources.
    pub total_discovered: usize,
    /// Commands the captured `permissions` already pre-approved.
    pub already_whitelisted: usize,
    /// Commands the user approved interactively.
    pub user_approved: usize,
}

/// Judge each authoring file of an open audit by its own repository's
/// permissions: `owner`, the document the audit's options were built for,
/// keeps those options, and every other file is judged by the permissions
/// `invocation` captures for it.
#[derive(Clone, Copy)]
pub struct PerSourcePolicy<'a> {
    /// The invocation every other file's source context is derived from.
    pub invocation: &'a crate::invocation_context::InvocationContext,
    /// The document the supplied approval options were built for.
    pub owner: &'a Path,
}

/// Scans all sources of shell commands, checks the captured `permissions`, prompts user,
/// returns the full pre-approved set: resolved bytes, and the shapes of
/// document sites approved by a template rule or as templates.
///
/// ## Sources
///
/// 1. Template `::shell` directives (via Darkmatter's document graph walker)
/// 2. Lifecycle stack shell commands (from every reachable `shell` action
///    across the six shell-capable lifecycle events). A lifecycle command with
///    a placeholder is a site like a document command, and the approval records
///    on it whether it runs its resolved bytes or its template.
///
/// ## Errors
///
/// - `ShellCommandDenied` if the user denies any command
/// - `PreFlightDiscoveryFailed` if Darkmatter's document graph walk fails
///   (`RemovedGrammar` when it failed on a retired `_loop_*` read)
/// - `ShellApprovalUnavailable` for blacklisted commands or missing approval handler
/// - `PreFlightShellAuditFailed` for a shell-audit failure outside the approval
///   family, carrying the raised `HarnessError` as its typed source
///
/// ## Arguments
///
/// * `markdown` — Markdown source for condition-blind template `::shell`
///   discovery, which can dereference body includes. For staged live entry,
///   pass the stabilized reread after initialization.
/// * `compose_request` — the prepared Darkmatter request for the template
///   walker.
/// * `approval_options` — shell approval policy, handler, and cache.
/// * `lifecycle` — parsed lifecycle configuration; when present, every
///   reachable `shell` action command (and `on_error` command) across all
///   six shell-capable lifecycle events is collected and audited alongside the other
///   sources. `lifecycle_source_path` names the composition source file for
///   diagnostics.
/// * `lifecycle_source_path` — source path for lifecycle-stack shell
///   commands; ignored when `lifecycle` is `None`.
pub fn resolve_shell_approvals(
    markdown: Option<&Markdown>,
    compose_request: Option<&ComposeRequest>,
    approval_options: &ShellApprovalOptions,
    lifecycle: Option<&LifecycleConfig>,
    lifecycle_source_path: Option<&std::path::Path>,
) -> Result<PreFlightResult, CompositionError> {
    resolve_approvals(markdown.zip(compose_request), approval_options, lifecycle, lifecycle_source_path, None, None)
}

/// [`resolve_shell_approvals`] for one document's template surface, whose
/// discovered sites in an inline run's generated body are published at
/// `prompt` (see [`PromptOrigin`]). With `per_source`, an open audit judges
/// each command by the permissions of the file that authored it (see
/// [`approve_commands_by_source`]); without it, `approval_options` decide
/// every command.
pub(crate) fn resolve_document_shell_approvals(
    document: &Markdown,
    compose_request: &ComposeRequest,
    approval_options: &ShellApprovalOptions,
    prompt: Option<&PromptOrigin<'_>>,
    per_source: Option<PerSourcePolicy<'_>>,
) -> Result<PreFlightResult, CompositionError> {
    resolve_approvals(Some((document, compose_request)), approval_options, None, None, prompt, per_source)
}

/// The condition-blind discovery walk of `document`'s template surface, as
/// approval makes it: a failure is the document's own (named by its file,
/// else `fallback_path`), published at the inline `prompt` when there is one.
pub(crate) fn discover_document_surface(
    document: &Markdown,
    request: &ComposeRequest,
    fallback_path: Option<&Path>,
    prompt: Option<&PromptOrigin<'_>>,
) -> Result<darkmatter::markdown::compose::ComposePreflightReport, CompositionError> {
    document.compose_preflight(request).map_err(|error| {
        let source_path = match document.source() {
            Some(darkmatter::markdown::compose::ComposeSource::File(path)) => path.as_path(),
            _ => fallback_path.unwrap_or(Path::new("")),
        };
        let error = discovery_failed(source_path, error);
        match prompt {
            Some(prompt) => prompt.composition_error(error),
            None => error,
        }
    })
}

fn resolve_approvals(
    document: Option<(&Markdown, &ComposeRequest)>,
    approval_options: &ShellApprovalOptions,
    lifecycle: Option<&LifecycleConfig>,
    lifecycle_source_path: Option<&std::path::Path>,
    prompt: Option<&PromptOrigin<'_>>,
    per_source: Option<PerSourcePolicy<'_>>,
) -> Result<PreFlightResult, CompositionError> {
    let mut all_commands: Vec<DiscoveredCommand> = Vec::new();
    let mut candidates: Vec<ShellCandidate> = Vec::new();
    let mut exact: HashSet<String> = HashSet::new();

    // -- Source 1: Template ::shell directives ---------------------------------
    // Darkmatter discovers condition-blind: every command that could run under
    // any document state (including dead branches). Claudine authorizes the
    // union of these plus lifecycle stack commands below.
    if let Some((md, opts)) = document {
        let preflight = discover_document_surface(md, opts, lifecycle_source_path, prompt)?;
        publish_discovered(preflight, prompt, &mut all_commands, &mut candidates);
    }

    // -- Source 2: Lifecycle stack shell commands ------------------------------
    // Condition-blind, matching the template posture: every reachable
    // `shell` action is gathered regardless of the
    // `when:` guard, because the guard may evaluate differently under
    // document states the audit cannot predict.
    if let Some(lifecycle_config) = lifecycle {
        let source_file = lifecycle_source_path
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| std::path::PathBuf::from("<lifecycle-stack>"));
        let audit = collect_lifecycle_shell_audit(lifecycle_config, &LifecycleSignal::ALL, &source_file);
        exact.extend(audit.exact_calls.iter().map(|(command, _)| command.clone()));
        for (command, _property_path) in audit.commands.into_iter().chain(audit.exact_calls) {
            all_commands.push((command, source_file.clone(), CommandLocation::default()));
        }
        candidates.extend(audit.candidates);
    }

    let result = approve_commands_by_source(all_commands, &candidates, &exact, approval_options, per_source)?;
    if let Some(lifecycle_config) = lifecycle {
        settle_lifecycle_shell_modes(
            lifecycle_config,
            &LifecycleSignal::ALL,
            &result.approved_commands,
        );
    }
    Ok(result)
}

/// Approve every shell command a sequence's preflight graph can reach.
///
/// Three sources feed the gate, and all are condition-blind:
///
/// 1. the graph's resolved-byte commands — the first task's `shell:`
///    commands and `setup:`/`teardown:` shell sites whose values all exist
///    now, which preflight resolved once; their valid templates also permit
///    choosing shape approval instead;
/// 2. the graph's typed candidates — first-task sites eligible for either
///    mode, and every later task command with a placeholder or late read
///    approved only by its typed shape;
/// 3. every referenced prompt document's shell directives, frontmatter shell
///    values, and lifecycle stacks, discovered once per reference with that reference's late roots and
///    parameters, so a document composed at its turn can never stop
///    mid-sequence for approval. A later task's document has every command
///    with a placeholder approved as a template.
///
/// With `per_source`, an open audit judges each command by the permissions of
/// the file that authored it (see [`approve_commands_by_source`]); without
/// it, `approval_options` decide every command.
///
/// ## Errors
///
/// As [`resolve_shell_approvals`]: denial, a missing handler, a blacklisted
/// command, or a document-graph walk failure; a source whose context cannot
/// be built.
pub fn resolve_graph_shell_approvals(
    graph: &crate::composition::sequence::preflight::PreflightGraph,
    approval_options: &ShellApprovalOptions,
    prompt_compose_request: &dyn Fn(
        &crate::composition::sequence::preflight::PromptReference,
    ) -> Result<ComposeRequest, CompositionError>,
    per_source: Option<PerSourcePolicy<'_>>,
) -> Result<PreFlightResult, CompositionError> {
    graph.record_shell_authorization(ShellPreApprovals::new(), approval_options.permissions.clone());
    let mut all_commands: Vec<DiscoveredCommand> = Vec::new();
    let mut candidates: Vec<ShellCandidate> = graph.template_candidates.clone();
    let mut exact: HashSet<String> =
        graph.shell_commands.iter().filter(|command| command.exact_call).map(|command| command.command.clone()).collect();

    for command in &graph.shell_commands {
        all_commands.push((command.command.clone(), command.source_file.clone(), CommandLocation::default()));
    }

    for (index, reference) in graph.prompt_references.iter().enumerate() {
        let Some(document) = graph.prompt_document(&reference.path) else {
            continue;
        };
        let options = prompt_compose_request(reference)?;
        let mode = document.mode();
        let original_text = document.markdown.as_string();
        let prompt = PromptOrigin::for_mode(mode, &document.path, &original_text);
        let preflight = discover_prompt_document(&document.markdown, &document.path, mode, &options)?;
        publish_discovered(preflight, prompt.as_ref(), &mut all_commands, &mut candidates);
        // Resolve only frontmatter data; discovery never executes document shells.
        let roots = lifecycle_document_roots(&document.markdown, &reference.deferred_shell_roots());
        let excluded: Vec<String> = super::lifecycle::claudine_registry().authored_event_keys().into_iter().map(str::to_string)
            .chain(roots.iter().map(str::to_string)).collect();
        let passive = options.clone().map_options(|options| options.only(
            &[darkmatter::markdown::compose::ComposeOperation::FrontmatterInterpolation])
            .with_exclude_keys(excluded));
        let (composed, report) = document.markdown.compose_with(&passive)
            .map_err(|error| discovery_failed(&document.path, error))?;
        let effective = super::prepare::frontmatter_to_value(composed.frontmatter());
        // The document as written is the authored source of its composed
        // frontmatter: a `no_error` a schema filled is not authored.
        let authored_values = super::prepare::frontmatter_to_value(document.markdown.frontmatter());
        let mut lifecycle = super::lifecycle::parse_lifecycle_config_with_orders(
            &effective, &document.path, Some(composed.frontmatter()), Some(&authored_values))?;
        let mut lifecycle_options = super::PrepareOptions::new(options.resolution_context().clone());
        lifecycle_options.deferred_shell_roots = roots;
        let source = super::ResolvedCompositionSource { original_ref: document.path.display().to_string(),
            resolved_path: document.path.clone(), original_text: document.markdown.as_string(), markdown: document.markdown.clone() };
        let schema = super::schema::load_authored_schema_types(&source, None, options.resolution_context(), &Default::default())?;
        let enclosing = if effective.get("loop").is_some_and(serde_json::Value::is_object) { EnclosingLoop::Pending } else { EnclosingLoop::Outside };
        resolve_lifecycle_shell_commands_in_sequence(
            &mut lifecycle, &effective, options.context(), &document.path,
            options.resolution_context(), None, enclosing, schema.as_ref(), Some(&lifecycle_options), &report.file_values,
        )?;
        let audit = collect_lifecycle_shell_audit(&lifecycle, &LifecycleSignal::ALL, &document.path);
        // The occurrence runs these bytes when its task prepares, whatever
        // state it meets then.
        graph.record_call_stamps(index, audit.exact_calls.clone());
        exact.extend(audit.exact_calls.iter().map(|(command, _)| command.clone()));
        all_commands.extend(audit.commands.into_iter().chain(audit.exact_calls)
            .map(|(command, _)| (command, document.path.clone(), CommandLocation::default())));
        candidates.extend(audit.candidates);
    }

    let result = approve_commands_by_source(all_commands, &candidates, &exact, approval_options, per_source)?;
    graph.record_shell_authorization(result.approved_commands.clone(), approval_options.permissions.clone());
    Ok(result)
}

/// The approval discovery of one referenced prompt document, which a real
/// sequence makes of every prompt before any task runs: the document `mode`
/// composes, walked by Darkmatter's condition-blind
/// [`Markdown::compose_preflight`] under `request`, whose override layers are
/// the ones the task composes under. An explicit `with:` value that reads
/// task-time state is deferred even when the caller already has that key.
/// No `seq`, `loop`, or `group` value is bound here.
///
/// ## Errors
///
/// [`CompositionError::PreFlightDiscoveryFailed`] (or the removed-loop-read
/// refusal) for a walk failure, published at the inline `prompt` when the
/// failure is in its generated body.
pub fn discover_prompt_document(
    markdown: &Markdown,
    path: &Path,
    mode: super::CompositionMode,
    request: &ComposeRequest,
) -> Result<darkmatter::markdown::compose::ComposePreflightReport, CompositionError> {
    // An inline document's body is generated from the `prompt` the task
    // composes with.
    let prompt_override = request.options().override_value("prompt").map(|prompt| serde_json::json!({ "prompt": prompt }));
    let original_text = markdown.as_string();
    let generated = super::prepare::document_for_mode(markdown, path, mode, prompt_override.as_ref(), request.options().passive_session())?;
    let prompt = PromptOrigin::for_mode(mode, path, &original_text);
    generated.compose_preflight(request).map_err(|error| {
        let error = discovery_failed(path, error);
        match &prompt {
            Some(prompt) => prompt.composition_error(error),
            None => error,
        }
    })
}

/// Whether `markdown` reads `seq`, `loop`, or `group` as a host global
/// anywhere [`discover_prompt_document`] might evaluate it: a frontmatter
/// value (an inline `prompt:` included), a body interpolation or directive
/// target, or a `::map`/`::filter` source, callback, or option. The walk
/// binds none of them, so only a document that reads one can compose there
/// differently from its turn, when they are bound. Static and
/// over-inclusive (every branch, code blocks, conditions, and any document
/// that includes another): a `true` costs one more discovery, never a
/// missed one. `fm.seq` is authored data, not the namespace.
pub fn reads_sequence_late_root(markdown: &Markdown) -> bool {
    reads_root(markdown, &super::sequence::preflight::SEQUENCE_LATE_ROOTS)
}

/// Whether `markdown` reads one of `roots` (`env`, `ctx`) as a global
/// anywhere [`discover_prompt_document`] might evaluate it, by the rule of
/// [`reads_sequence_late_root`]: static, over-inclusive, and `true` for a
/// document that includes another.
pub fn reads_root(markdown: &Markdown, roots: &[&str]) -> bool {
    use darkmatter::markdown::compose::collection_blocks::scan_collection_regions_lenient;
    use darkmatter::markdown::compose::expression::{
        ExpressionFinder, parse, parse_callback_spanned, static_access_reads, static_callback_reads,
    };

    let late = |root: &str| roots.contains(&root);
    let expression = |text: &str| {
        parse(text.trim()).is_ok_and(|expr| static_access_reads(&expr).iter().any(|read| late(read.root())))
            || parse_callback_spanned(text.trim())
                .is_ok_and(|callback| static_callback_reads(&callback, &[]).iter().any(|read| late(read.root())))
    };
    let text_reads = |text: &str| {
        ExpressionFinder::find_all_plain(text).iter().any(|span| expression(&span.expression))
            || (text.contains("::")
                && scan_collection_regions_lenient(text).regions.iter().any(|region| {
                    let header = &region.header;
                    late(header.source.value.split('.').next().unwrap_or_default())
                        || [&header.callback, &header.when, &header.filter, &header.sort, &header.while_predicate, &header.until_predicate]
                            .into_iter()
                            .flatten()
                            .any(|quoted| expression(&quoted.text))
                }))
    };
    fn any_string(value: &serde_json::Value, reads: &impl Fn(&str) -> bool) -> bool {
        match value {
            serde_json::Value::String(text) => reads(text),
            serde_json::Value::Array(items) => items.iter().any(|item| any_string(item, reads)),
            serde_json::Value::Object(map) => map.values().any(|item| any_string(item, reads)),
            _ => false,
        }
    }
    // An inclusion's own document is not scanned here, so a prompt that
    // includes anything is walked too.
    let includes = ["prologue", "epilogue"].into_iter().any(|key| markdown.frontmatter().as_map().contains_key(key))
        || markdown.content().lines().any(|line| {
            let line = line.trim_start();
            ["::file", "::code", "::template"].into_iter().any(|directive| line.starts_with(directive))
        });
    includes
        || markdown.frontmatter().as_map().values().any(|value| any_string(value, &text_reads))
        || text_reads(markdown.content())
}

/// A command to approve by its bytes, with the file and place it was
/// authored in.
type DiscoveredCommand = (String, std::path::PathBuf, CommandLocation);

/// Where an approval prompt or failure says a command was authored; `None`
/// for a lifecycle command, which has no document origin.
#[derive(Debug, Clone, Default)]
struct CommandLocation(Option<ShellCommandOrigin>);

impl CommandLocation {
    fn of(origin: &ShellCommandOrigin) -> Self {
        Self(Some(origin.clone()))
    }

    /// 1-based line; `0` when no line is proven.
    fn line(&self) -> usize {
        self.0.as_ref().map_or(0, ShellCommandOrigin::line_number)
    }

    /// The command's opener in its file, when discovery proved it.
    fn authored(&self) -> Option<Box<darkmatter::markdown::AuthoredSpan>> {
        match &self.0 {
            Some(ShellCommandOrigin::Authored { at, .. }) => Some(at.clone()),
            _ => None,
        }
    }

    /// The frontmatter property holding the command.
    fn property(&self) -> Option<String> {
        match &self.0 {
            Some(ShellCommandOrigin::Frontmatter { key, .. }) => Some(key.clone()),
            _ => None,
        }
    }
}

/// Add a discovery report's commands and sites to the approval inputs,
/// published at `prompt` when they are an inline run's generated body.
fn publish_discovered(
    preflight: darkmatter::markdown::compose::ComposePreflightReport,
    prompt: Option<&PromptOrigin<'_>>,
    all_commands: &mut Vec<DiscoveredCommand>,
    candidates: &mut Vec<ShellCandidate>,
) {
    for mut entry in preflight.entries {
        if let Some(prompt) = prompt {
            prompt.site(&entry.source_file, &mut entry.origin);
        }
        all_commands.push((entry.normalized, entry.source_file, CommandLocation::of(&entry.origin)));
    }
    for mut candidate in preflight.candidates {
        if let Some(prompt) = prompt {
            prompt.site(&candidate.site.source_file, &mut candidate.site.origin);
        }
        candidates.push(candidate);
    }
}

/// [`approve_commands`] once per authoring file, each pass deciding with the
/// permissions of that file (see [`PerSourcePolicy`]), when `per_source` is
/// supplied and the approval window is open.
///
/// A repository's rules approve only the commands its own files wrote: two
/// sites with the same bytes in two repositories are judged separately, and
/// a refusal in any file fails the whole audit. Sources are taken in the
/// order their commands were discovered, then any source that holds only
/// sites, so prompts keep the preflight's documented order; bytes are
/// deduplicated only within one source. Every pass shares the handler,
/// the decision cache, and the run's rules. A command with no file (an
/// unlocated lifecycle stack) is judged by `approval_options` as given, as is
/// the owner's own. A recorded (closed) set is checked as a whole, before any
/// grouping.
fn approve_commands_by_source(
    all_commands: Vec<DiscoveredCommand>,
    candidates: &[ShellCandidate],
    exact: &HashSet<String>,
    approval_options: &ShellApprovalOptions,
    per_source: Option<PerSourcePolicy<'_>>,
) -> Result<PreFlightResult, CompositionError> {
    let Some(per_source) = per_source.filter(|_| approval_options.closed_approvals.is_none()) else {
        return approve_commands(all_commands, candidates, exact, approval_options);
    };
    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    let mut sites: HashMap<std::path::PathBuf, Vec<ShellCandidate>> = HashMap::new();
    let mut bytes: HashMap<std::path::PathBuf, Vec<DiscoveredCommand>> = HashMap::new();
    let note = |source: &Path, sources: &mut Vec<std::path::PathBuf>| {
        if !sources.iter().any(|known| known == source) {
            sources.push(source.to_path_buf());
        }
    };
    for command in all_commands {
        note(&command.1, &mut sources);
        bytes.entry(command.1.clone()).or_default().push(command);
    }
    for candidate in candidates {
        note(&candidate.site.source_file, &mut sources);
        sites.entry(candidate.site.source_file.clone()).or_default().push(candidate.clone());
    }
    let mut merged = PreFlightResult {
        approved_commands: ShellPreApprovals::new(),
        total_discovered: 0,
        already_whitelisted: 0,
        user_approved: 0,
    };
    let owner = biscuit_file::canonicalize_simplified(per_source.owner).unwrap_or_else(|_| per_source.owner.to_path_buf());
    for source in sources {
        let options = source_approval_options(per_source.invocation, &owner, &source, approval_options)?;
        let result = approve_commands(
            bytes.remove(&source).unwrap_or_default(),
            sites.get(&source).map_or(&[][..], Vec::as_slice),
            exact,
            options.as_ref(),
        )?;
        merged.approved_commands.extend(result.approved_commands);
        merged.total_discovered += result.total_discovered;
        merged.already_whitelisted += result.already_whitelisted;
        merged.user_approved += result.user_approved;
    }
    Ok(merged)
}

/// `approval_options` deciding with the permissions captured for `source`;
/// unchanged for the `owner` they were built for and for a source that
/// names no file.
fn source_approval_options<'a>(
    invocation: &crate::invocation_context::InvocationContext,
    owner: &Path,
    source: &Path,
    approval_options: &'a ShellApprovalOptions,
) -> Result<std::borrow::Cow<'a, ShellApprovalOptions>, CompositionError> {
    use crate::invocation_context::InvocationContextError;
    if !source.is_absolute()
        || source == owner
        || biscuit_file::canonicalize_simplified(source).is_ok_and(|canonical| canonical == owner)
    {
        return Ok(std::borrow::Cow::Borrowed(approval_options));
    }
    let context = invocation.derive_source(source).map_err(|error| match error {
        InvocationContextError::ResolutionContext(error) => CompositionError::ResolutionContext(error),
        InvocationContextError::SourceWithoutParent(path) => CompositionError::sequence_invalid(
            crate::composition::error::Fault::of(crate::composition::error::SequenceRule::DocumentWithoutFolder),
            format!("shell command source '{}' has no parent directory", path.display()),
            crate::composition::SequenceSite::file(&path),
        ),
    })?;
    let mut options = approval_options.clone();
    options.permissions = crate::harness::CapturedPermissions::for_source(invocation, context.file_resolution_context());
    Ok(std::borrow::Cow::Owned(options))
}

/// Approve every document command site, then the remaining resolved bytes.
///
/// A site that may run only as a template is approved by its shape. A
/// resolved-byte site whose bytes no `exact` rule covers, but whose shape a
/// `template` rule covers, is approved by its shape too: an exact rule wins,
/// then a template rule, then a prefix rule. A resolved-byte site with a
/// placeholder that no rule covers is asked about as a site, so its prompt
/// offers the shape beside the exact bytes. The bytes of a site approved by
/// its shape are still checked against the built-in blacklist; they join the exact
/// set only when another site needs them as bytes.
///
/// The bytes in `exact` belong to `shell` calls, which run only as those
/// bytes: they always need an exact approval, which a site approved by its
/// shape and resolving to the same text never supplies.
fn approve_commands(
    all_commands: Vec<DiscoveredCommand>,
    candidates: &[ShellCandidate],
    exact: &HashSet<String>,
    approval_options: &ShellApprovalOptions,
) -> Result<PreFlightResult, CompositionError> {
    if let Some(approved) = &approval_options.closed_approvals {
        let uncovered = candidates.iter().find(|candidate| !candidate.authorized_by(approved))
            .map(|candidate| (candidate.display_command(), None))
            .or_else(|| all_commands.iter().find(|(command, _, _)| {
                !approved.contains_exact(command) && (exact.contains(command) || !candidates.iter().any(|candidate| {
                    candidate.authorized_by(approved) && candidate.resolved.as_ref().is_some_and(|keys| keys.contains(command))
                }))
            }).map(|(command, file, _)| (command.clone(), Some(file))));
        if let Some((command, file)) = uncovered {
            return Err(CompositionError::SequenceShellResolution {
                command, task: "sequence descendant".into(),
                approval_closed: true, message: "introduced an unapproved command after sequence approval closed".into(), source: None,
                site: Box::new(file.map_or_else(super::SequenceSite::unlocated, |file| super::SequenceSite::file(file))),
            });
        }
        return Ok(PreFlightResult { approved_commands: approved.clone(),
            total_discovered: all_commands.len() + candidates.len(), already_whitelisted: all_commands.len(), user_approved: 0 });
    }
    let mut templates = ShellPreApprovals::new();
    let mut by_shape: HashSet<String> = HashSet::new();
    let mut by_bytes: HashSet<String> = HashSet::new();
    let mut prompted_bytes: HashSet<String> = HashSet::new();
    for candidate in candidates {
        let location = CommandLocation::of(&candidate.site.origin);
        let source_file = &candidate.site.source_file;
        let audit = |error| audit_failure(error, candidate.display_command(), source_file, &location, approval_options);
        if candidate.requirement == ModeRequirement::TemplateRequired {
            let shape = crate::harness::shell::validate_and_approve_template_site(candidate, approval_options)
                .map_err(audit)?;
            templates.insert_template(shape);
            continue;
        }
        let Some(keys) = &candidate.resolved else {
            continue;
        };
        let shape = match crate::harness::shell::template_rule_covers(candidate, approval_options).map_err(audit)? {
            Some(shape) => Some(shape),
            None => {
                let prompted =
                    crate::harness::shell::prompt_resolved_site(candidate, approval_options).map_err(audit)?;
                if prompted.is_some() {
                    prompted_bytes.extend(keys.iter().cloned());
                }
                match prompted {
                    Some(ResolvedSiteApproval::Shape(shape)) => Some(shape),
                    Some(ResolvedSiteApproval::Bytes) | None => None,
                }
            }
        };
        match shape {
            Some(shape) => {
                templates.insert_template(shape);
                by_shape.extend(keys.iter().cloned());
            }
            None => by_bytes.extend(keys.iter().cloned()),
        }
    }
    let shape_only: HashSet<String> =
        by_shape.difference(&by_bytes).filter(|command| !exact.contains(*command)).cloned().collect();
    let mut result = approve_discovered_commands_with(all_commands, &shape_only, approval_options)?;
    // A site answered at its own prompt leaves its bytes looking whitelisted
    // to the byte pass, which runs after the answer was recorded.
    result.user_approved += prompted_bytes.len();
    result.already_whitelisted = result.already_whitelisted.saturating_sub(prompted_bytes.len());
    result.total_discovered += candidates
        .iter()
        .filter(|candidate| candidate.requirement == ModeRequirement::TemplateRequired)
        .count();
    result.approved_commands.extend(templates);
    Ok(result)
}

/// Audit only the shell commands reachable from `signals`.
///
/// Initialization is shell-free. Audit later events only after initialization
/// and the stabilized reread; cached approvals remain invocation-scoped.
///
/// `lifecycle` must be the C3-resolved config from canonical preparation — the
/// approved bytes are the executed bytes only when the `{{ }}` spans have
/// already been stamped.
///
/// ## Errors
///
/// The same typed failures as [`resolve_shell_approvals`]: a denial, a
/// blacklisted command, or a missing approval handler.
pub fn resolve_lifecycle_shell_approvals(
    lifecycle: &LifecycleConfig,
    lifecycle_source_path: &std::path::Path,
    signals: &[LifecycleSignal],
    approval_options: &ShellApprovalOptions,
) -> Result<PreFlightResult, CompositionError> {
    let audit = collect_lifecycle_shell_audit(lifecycle, signals, lifecycle_source_path);
    let exact = audit.exact_calls.iter().map(|(command, _)| command.clone()).collect();
    let commands = audit
        .commands
        .into_iter()
        .chain(audit.exact_calls)
        .map(|(command, _property)| (command, lifecycle_source_path.to_path_buf(), CommandLocation::default()))
        .collect();
    let result = approve_commands(commands, &audit.candidates, &exact, approval_options)?;
    settle_lifecycle_shell_modes(
        lifecycle,
        signals,
        &result.approved_commands,
    );
    Ok(result)
}

/// Record on each lifecycle shell site the mode `approved` grants it: an
/// exact member runs its bytes, a shape member its template, and a site that
/// is neither runs in no mode.
pub(crate) fn settle_lifecycle_shell_modes(
    lifecycle: &LifecycleConfig,
    signals: &[LifecycleSignal],
    approved: &ShellPreApprovals,
) {
    darkmatter::lifecycle::preflight::settle_lifecycle_shell_modes(lifecycle, signals, approved);
}

/// Deduplicate `all_commands` and run each survivor through shell policy.
/// The bytes in `shape_only` belong only to sites already approved by their
/// shape: they are checked against the built-in blacklist and neither prompted for
/// nor added to the exact set.
fn approve_discovered_commands_with(
    all_commands: Vec<DiscoveredCommand>,
    shape_only: &HashSet<String>,
    approval_options: &ShellApprovalOptions,
) -> Result<PreFlightResult, CompositionError> {
    // -- Deduplicate -----------------------------------------------------------
    let unique: Vec<DiscoveredCommand> = {
        let mut seen = HashSet::new();
        all_commands
            .into_iter()
            .filter(|(normalized, _, _)| seen.insert(normalized.clone()))
            .collect()
    };

    let total_discovered = unique.len();
    let mut approved = ShellPreApprovals::new();

    // Snapshot the approval cache size before we start so we can distinguish
    // whitelisted commands from interactively-approved ones.
    let cache_size_before = approval_options
        .approval_cache
        .lock()
        .map(|c| c.len())
        .unwrap_or(0);

    // -- Check each command against policy -------------------------------------
    for (normalized, source_file, location) in &unique {
        // Split normalized command back into parts for the existing validator.
        let parts: Vec<String> =
            tokenize_words_strict(normalized).unwrap_or_else(|_| vec![normalized.clone()]);

        if shape_only.contains(normalized) {
            crate::harness::shell::check_command_builtin_blacklist(&parts).map_err(|error| {
                audit_failure(error, normalized.clone(), source_file, location, approval_options)
            })?;
            continue;
        }

        match crate::harness::shell::validate_and_approve_command_at(
            &parts,
            approval_options,
            Some(source_file.as_path()),
            location.0.clone().unwrap_or(ShellCommandOrigin::Body { line: 0 }),
        ) {
            Ok(_) => {
                approved.insert_exact(normalized.clone());
            }
            Err(crate::harness::error::HarnessError::ShellCommandDenied { command }) => {
                return Err(CompositionError::ShellCommandDenied {
                    command,
                    source_file: source_file.clone(),
                    line: location.line(),
                    property: location.property(),
                    authored: location.authored(),
                });
            }
            Err(crate::harness::error::HarnessError::ShellApprovalUnavailable { command }) => {
                return Err(CompositionError::ShellApprovalUnavailable {
                    command,
                    source_file: source_file.clone(),
                    line: location.line(),
                    property: location.property(),
                    failure: ShellApprovalFailure::NoHandler,
                    authored: location.authored(),
                });
            }
            Err(crate::harness::error::HarnessError::ShellCommandBlacklisted {
                command,
                reason,
            }) => {
                return Err(CompositionError::ShellApprovalUnavailable {
                    command,
                    source_file: source_file.clone(),
                    line: location.line(),
                    property: location.property(),
                    failure: ShellApprovalFailure::Blacklisted(reason),
                    authored: location.authored(),
                });
            }
            Err(e) => {
                return Err(CompositionError::PreFlightShellAuditFailed { source: e });
            }
        }
    }

    // Count how many were newly approved by the handler vs already whitelisted.
    let cache_size_after = approval_options
        .approval_cache
        .lock()
        .map(|c| c.len())
        .unwrap_or(0);
    let user_approved = cache_size_after.saturating_sub(cache_size_before);
    let already_whitelisted = total_discovered.saturating_sub(user_approved);

    Ok(PreFlightResult {
        approved_commands: approved,
        total_discovered,
        already_whitelisted,
        user_approved,
    })
}

/// The refusal the built-in blacklist makes of the resolved `command`,
/// authored in `source_file` at `location`, before any rule, cache, or
/// handler: the check [`approve_commands`] makes of every command's bytes.
fn blacklisted_bytes(command: &str, source_file: &Path, location: &CommandLocation) -> Option<CompositionError> {
    let parts = tokenize_words_strict(command).unwrap_or_else(|_| vec![command.to_string()]);
    let error = crate::harness::shell::check_command_builtin_blacklist(&parts).err()?;
    Some(blacklist_failure(error, command.to_string(), source_file, location))
}

/// The refusal the built-in blacklist makes of `candidate` by its shape,
/// for a site that may run only as a template: the first check
/// [`approve_commands`] makes of it. A site that may run as its bytes is
/// judged by those ([`blacklisted_bytes`]).
fn blacklisted_shape(candidate: &ShellCandidate) -> Option<CompositionError> {
    if candidate.requirement != ModeRequirement::TemplateRequired {
        return None;
    }
    let reason = darkmatter::markdown::compose::shell_expansion::policy::check_template_blacklist(&candidate.shape()?)?;
    let error = crate::harness::HarnessError::ShellCommandBlacklisted { command: candidate.display_command(), reason };
    Some(blacklist_failure(
        error,
        candidate.display_command(),
        &candidate.site.source_file,
        &CommandLocation::of(&candidate.site.origin),
    ))
}

/// The typed refusal of a blacklisted command, as [`audit_failure`] makes it.
fn blacklist_failure(
    error: crate::harness::HarnessError,
    command: String,
    source_file: &Path,
    location: &CommandLocation,
) -> CompositionError {
    let crate::harness::HarnessError::ShellCommandBlacklisted { reason, .. } = error else {
        unreachable!("only a blacklist refusal is mapped here");
    };
    CompositionError::ShellApprovalUnavailable {
        command,
        source_file: source_file.to_path_buf(),
        line: location.line(),
        property: location.property(),
        failure: ShellApprovalFailure::Blacklisted(reason),
        authored: location.authored(),
    }
}

/// Every refusal the built-in blacklist makes of `commands` and
/// `candidates`, once per distinct command, in discovery order. No rule,
/// cache, or handler can approve one, so a dry run reports each without
/// asking anything or running a command.
fn blacklist_refusals(commands: &[DiscoveredCommand], candidates: &[ShellCandidate]) -> Vec<CompositionError> {
    let mut seen = HashSet::new();
    candidates
        .iter()
        .filter_map(blacklisted_shape)
        .chain(
            commands
                .iter()
                .filter(|(command, _, _)| seen.insert(command.clone()))
                .filter_map(|(command, file, location)| blacklisted_bytes(command, file, location)),
        )
        .collect()
}

/// The built-in blacklist's refusals of the commands a sequence's walk
/// discovered: each resolved-byte command and each template-only site, as
/// [`resolve_graph_shell_approvals`] judges them first.
pub(crate) fn graph_blacklist_refusals(
    commands: &[crate::composition::sequence::preflight::DiscoveredCommand],
    candidates: &[ShellCandidate],
) -> Vec<CompositionError> {
    let commands: Vec<DiscoveredCommand> = commands
        .iter()
        .map(|command| {
            let location = CommandLocation(command.property.as_ref().map(|key| ShellCommandOrigin::Frontmatter {
                key: key.clone(), line: None,
            }));
            (command.command.clone(), command.source_file.clone(), location)
        })
        .collect();
    blacklist_refusals(&commands, candidates)
}

/// The built-in blacklist's refusal of a `$( … )` list authored as
/// `source_file`'s `sequence`, judged without running it: the error the real
/// run's expansion raises before the command could run.
pub(crate) fn shell_source_blacklist_refusal(command: &str, source_file: &Path) -> Option<CompositionError> {
    let parts = tokenize_words_strict(command).ok()?;
    let harness = crate::harness::shell::check_command_builtin_blacklist(&parts).err()?;
    let refusal = shell_approval_refusal(
        &harness,
        command,
        source_file,
        0,
        Some("sequence".to_string()),
        &ShellApprovalOptions::default(),
    )?;
    Some(CompositionError::SequenceShellFailed {
        command: command.to_string(),
        source: crate::composition::error::SequenceShellCause::Refused { refusal: Box::new(refusal), harness },
        site: Box::new(crate::composition::SequenceSite::at(source_file, "sequence")),
    })
}

/// The built-in blacklist's refusals of the `shell` actions of every
/// lifecycle event of `lifecycle`, authored in `source_path`, as the real
/// run's lifecycle shell audit judges them before it asks anything.
pub fn lifecycle_blacklist_refusals(lifecycle: &LifecycleConfig, source_path: &Path) -> Vec<CompositionError> {
    let audit = collect_lifecycle_shell_audit(lifecycle, &LifecycleSignal::ALL, source_path);
    let commands: Vec<DiscoveredCommand> = audit
        .commands
        .into_iter()
        .chain(audit.exact_calls)
        .map(|(command, _)| (command, source_path.to_path_buf(), CommandLocation::default()))
        .collect();
    blacklist_refusals(&commands, &audit.candidates)
}

/// The built-in blacklist's refusals of a discovery report's commands
/// (frontmatter `$(…)` values aside, which composition itself refuses),
/// published at `prompt` when they are an inline run's generated body.
pub(crate) fn report_blacklist_refusals(
    mut report: darkmatter::markdown::compose::ComposePreflightReport,
    prompt: Option<&PromptOrigin<'_>>,
) -> Vec<CompositionError> {
    // Judged before an inline body's sites are published at its `prompt`,
    // which reads as a frontmatter origin too.
    let frontmatter = |origin: &ShellCommandOrigin| matches!(origin, ShellCommandOrigin::Frontmatter { .. });
    report.entries.retain(|entry| !frontmatter(&entry.origin));
    report.candidates.retain(|candidate| !frontmatter(&candidate.site.origin));
    let mut commands = Vec::new();
    let mut candidates = Vec::new();
    publish_discovered(report, prompt, &mut commands, &mut candidates);
    blacklist_refusals(&commands, &candidates)
}

/// The typed preflight failure for a site or command the shell audit refused.
fn audit_failure(
    error: crate::harness::error::HarnessError,
    command: String,
    source_file: &Path,
    location: &CommandLocation,
    approval_options: &ShellApprovalOptions,
) -> CompositionError {
    let mut refusal = shell_approval_refusal(&error, &command, source_file, location.line(), location.property(), approval_options)
        .unwrap_or(CompositionError::PreFlightShellAuditFailed { source: error });
    if let CompositionError::ShellApprovalUnavailable { authored, .. } | CompositionError::ShellCommandDenied { authored, .. } = &mut refusal {
        *authored = location.authored();
    }
    refusal
}

/// The approval family's typed refusal of `command` for `error`: a decline is
/// [`CompositionError::ShellCommandDenied`], while an unavailable approver is
/// [`CompositionError::ShellApprovalUnavailable`] (`no_handler`);
/// a built-in blacklist hit is `ShellApprovalUnavailable`
/// (`blacklisted`). `None` for an error outside the family.
///
/// `line` is 1-based, `0` when the source proves none; `property` is the
/// frontmatter key holding the command, `None` for a body or lifecycle one.
pub fn shell_approval_refusal(
    error: &crate::harness::error::HarnessError,
    command: &str,
    source_file: &Path,
    line: usize,
    property: Option<String>,
    _approval_options: &ShellApprovalOptions,
) -> Option<CompositionError> {
    use crate::harness::error::HarnessError;
    let (command, source_file) = (command.to_string(), source_file.to_path_buf());
    Some(match error {
        HarnessError::ShellCommandDenied { .. } => {
            CompositionError::ShellCommandDenied { command, source_file, line, property, authored: None }
        }
        HarnessError::ShellApprovalUnavailable { .. } => CompositionError::ShellApprovalUnavailable {
            command,
            source_file,
            line,
            property,
            failure: ShellApprovalFailure::NoHandler,
            authored: None,
        },
        HarnessError::ShellCommandBlacklisted { reason, .. } => CompositionError::ShellApprovalUnavailable {
            command,
            source_file,
            line,
            property,
            failure: ShellApprovalFailure::Blacklisted(reason.clone()),
            authored: None,
        },
        _ => return None,
    })
}

/// Resolves the `{{ }}` interpolation inside every lifecycle `shell` command
/// and `set` shell value at pre-flight (C3), stamping the resolved bytes back
/// so the approved command equals the executed command.
///
/// Darkmatter's [`LifecycleShellSites`] fixes each site; Claudine supplies the
/// binding catalog: the lifecycle shell approval scope, where `loop` follows
/// `enclosing_loop`, and a late-binding reference (`err`, `timing`, `group`,
/// `current`) is refused.
///
/// ## Errors
///
/// Returns [`CompositionError::LifecycleShellResolution`] when a command's
/// interpolation references a late-binding global, fails to parse, calls an
/// unknown function, or reads a missing value no enclosing guard proves
/// present, and when such a guarded command is not a valid template. The error names the
/// authored property path (e.g. `failure[0].else[1].shell.command`) and the
/// raw command string. Commands in both branches of every conditional are
/// resolved: approval never depends on which branch runs.
#[allow(clippy::too_many_arguments)]
pub fn resolve_lifecycle_shell_commands(
    lifecycle: &mut LifecycleConfig,
    effective_frontmatter: &serde_json::Value,
    context: &ComposeContext,
    source_path: &Path,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    file_ref_fallback_dir: Option<&Path>,
    enclosing_loop: EnclosingLoop<'_>,
    owner_schema: Option<&darkmatter::markdown::schemas::EffectiveSchema>,
) -> Result<(), CompositionError> {
    resolve_lifecycle_shell_commands_in_sequence(lifecycle, effective_frontmatter, context, source_path,
        file_resolution_context, file_ref_fallback_dir, enclosing_loop, owner_schema, None, &Default::default())
}

/// [`resolve_lifecycle_shell_commands`] for a document a sequence references:
/// `options` carries its late roots, lexical group and sequence bindings, and
/// the sequence's closed approvals. `file_values` binds leaves of
/// `effective_frontmatter` to their selected files, so a placeholder reading
/// one through a file operand (`{{ absolute(spec) }}`) resolves to the bytes
/// the event will run.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_lifecycle_shell_commands_in_sequence(
    lifecycle: &mut LifecycleConfig,
    effective_frontmatter: &serde_json::Value,
    context: &ComposeContext,
    source_path: &Path,
    file_resolution_context: &biscuit_file::FileResolutionContext,
    file_ref_fallback_dir: Option<&Path>,
    enclosing_loop: EnclosingLoop<'_>,
    owner_schema: Option<&darkmatter::markdown::schemas::EffectiveSchema>,
    options: Option<&super::PrepareOptions>,
    file_values: &darkmatter::markdown::compose::FileValueBindings,
) -> Result<(), CompositionError> {
    let sites = LifecycleShellSites {
        effective_frontmatter,
        context,
        source_path,
        registry: super::lifecycle::claudine_registry(),
        owner_schema,
        bindings: &ClaudineShellAuditBindings { enclosing_loop },
        options: options.map(|options| ShellWalkOptions {
            deferred_shell_roots: &options.deferred_shell_roots,
            lifecycle_group: options.lifecycle_group.as_ref(),
            sequence_binding: options.sequence_binding.as_ref(),
            pre_approved_commands: options.pre_approved_commands.as_ref(),
            validate_deferred_shell_values: options.validate_deferred_shell_values,
            document_shell_values: options.document_shell_values.as_ref(),
            call_stamps: options.shell_call_stamps.as_deref(),
        }),
    };
    sites.stamp(lifecycle, || {
        super::document_expression_resolution_context(source_path, Some(context), file_resolution_context, file_ref_fallback_dir)
            .map(|resolution| resolution.with_file_values(file_values))
    })?;
    Ok(())
}

/// Claudine's binding catalog as the lifecycle shell walk reads it.
pub(crate) struct ClaudineShellAuditBindings<'a> {
    pub(crate) enclosing_loop: EnclosingLoop<'a>,
}

impl ShellAuditBindings for ClaudineShellAuditBindings<'_> {
    fn approval_findings(&self, raw: &str) -> Vec<ExpressionError> {
        approval_diagnostics(raw, LifecycleScope::LifecycleShellApproval)
            .map(|diagnostics| diagnostics.into_iter().map(|diagnostic| diagnostic.error).collect())
            .unwrap_or_default()
    }

    fn approval_bindings(&self) -> (Arc<BindingView>, HashMap<String, RuntimeBinding<'static>>) {
        runtime_bindings_enclosed(LifecycleScope::LifecycleShellApproval, LifecycleValues::default(), self.enclosing_loop)
    }

    fn task_setup_bindings(
        &self,
        group: Option<&serde_json::Map<String, serde_json::Value>>,
        seq: Option<&serde_json::Value>,
    ) -> (Arc<BindingView>, HashMap<String, RuntimeBinding<'static>>) {
        runtime_bindings_enclosed(LifecycleScope::TaskSetup, LifecycleValues { group, seq, ..Default::default() }, self.enclosing_loop)
    }

    fn loop_pending(&self) -> bool {
        matches!(self.enclosing_loop, EnclosingLoop::Pending)
    }
}

/// A document-graph walk failure as the error the caller reports.
///
/// The walk composes transcluded documents, so it can be the first to meet a
/// retired `_loop_*` read that only a transclusion introduces; that read is
/// [`CompositionError::RemovedGrammar`], exactly as when the same read fails
/// the document's composition.
fn discovery_failed(
    source_path: &Path,
    error: darkmatter::markdown::MarkdownError,
) -> CompositionError {
    crate::composition::lifecycle::bindings::removed_loop_read_in_composition(source_path, &error)
        .unwrap_or(CompositionError::PreFlightDiscoveryFailed(error))
}

pub(crate) use darkmatter::lifecycle::preflight::approval_failure;

pub mod checks;

#[cfg(test)]
mod tests;

/// Keep derived inputs late after frontmatter interpolation replaces their expressions.
pub(crate) fn lifecycle_document_roots(
    markdown: &Markdown,
    roots: &darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots,
) -> darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots {
    darkmatter::lifecycle::preflight::lifecycle_document_roots(markdown, roots)
}
