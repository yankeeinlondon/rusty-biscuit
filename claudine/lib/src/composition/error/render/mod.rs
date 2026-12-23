//! Terminal rendering and diagnostics for [`CompositionError`].
//!
//! [`BlockError::status_block`] is a thin exhaustive dispatcher: it groups the
//! error variants by family and delegates the actual block construction to a
//! per-family module. Each family renderer returns the same [`StatusBlock`]
//! and reuses the shared path/link helpers below rather than copying styles or
//! prose. The [`Diagnostic`] impl (error codes and machine-facing `detail`
//! payloads) lives here alongside the shared helpers.

use super::*;

mod launch;
pub use launch::LaunchTask;
mod lifecycle;
mod provider;
mod schema;
mod selection;
mod sequence;
mod sequence_loop;

#[cfg(test)]
pub(crate) use selection::render_agent_resolution_failed_body;

impl BlockError for CompositionError {
    fn status_block(&self, term: &Terminal) -> StatusBlock {
        match self {
            // Transparent wrappers render their inner error directly, so the
            // deepest typed block survives (see the CLI error walker).
            CompositionError::Captured { inner, .. } | CompositionError::WithFrontmatter { inner, .. }
            | CompositionError::LifecycleEvaluationAlreadyEmitted { inner } => {
                inner.status_block(term)
            }
            // The CLI renders a check failure's report instead of a block;
            // any other surface shows the cause it reports for.
            CompositionError::CheckFailed { cause, .. } => checked_diagnostic(cause).status_block(term),

            // Semantic over a typed Darkmatter cause: this layer owns the code
            // (a Darkmatter error supplies no facets), but the cause is what
            // holds the path, line, and source excerpt — so the block comes
            // from it. Owning the identity and borrowing the pixels is the
            // split `ShellExpansionFailed` already makes.
            CompositionError::ComposeFailed(md)
            | CompositionError::FrontmatterParse(md)
            | CompositionError::InlineHashMalformed(md)
            | CompositionError::InlineArtifactEditFailed(md)
            | CompositionError::PreFlightDiscoveryFailed(md) => md.status_block(term),
            // `InlineBaselineUnstampable` also carries a typed Darkmatter cause
            // but renders in the schema family below: its cause (a text-edit
            // refusal) has no path, line, or excerpt to borrow, and the block
            // must name the document the editor could not.

            // Lifecycle authoring / evaluation family.
            CompositionError::LifecycleInvalid { .. }
            | CompositionError::LifecycleNestedSpanInLiteral { .. }
            | CompositionError::LifecycleCallRejected { .. }
            | CompositionError::LifecycleCall(_)
            | CompositionError::LifecycleEvaluationError { .. }
            | CompositionError::RemovedValidationKey { .. }
            | CompositionError::RemovedGrammar { .. }
            | CompositionError::LifecycleStackInvalidShape { .. }
            | CompositionError::LifecycleWhenExpressionInvalid { .. }
            | CompositionError::LifecycleActionInvalidShortForm { .. }
            | CompositionError::LifecycleActionInvalidLongForm { .. }
            | CompositionError::LifecycleUnknownVerb { .. }
            | CompositionError::LifecycleObjectDataThroughInterpolationPositional { .. }
            | CompositionError::LifecycleObjectDataThroughInterpolationParameter { .. }
            | CompositionError::LifecycleSetPositionalRemoved { .. }
            | CompositionError::LifecycleSetNotMapping { .. }
            | CompositionError::LifecycleSetInvalidKey { .. }
            | CompositionError::LifecycleWrongArity { .. }
            | CompositionError::LifecycleActionPlacement { .. }
            | CompositionError::LifecycleRenamedEvent { .. }
            | CompositionError::LifecycleMultipleLifecycleActions { .. }
            | CompositionError::LifecycleActionOrder { .. }
            | CompositionError::LifecycleInvalidArgs { .. }
            | CompositionError::LifecycleInvalidDuration { .. }
            | CompositionError::LifecycleErrNotAvailable { .. }
            | CompositionError::InvalidFileReference { .. } => lifecycle::status_block(self),
            | CompositionError::LifecycleWithNotMapping { .. }
            | CompositionError::LifecycleWithWholeMapping { .. }
            | CompositionError::LifecycleWithDynamicKey { .. }
            | CompositionError::LifecycleWithEvaluationFailed { .. }
            | CompositionError::LifecycleWithUnsupported { .. }
            | CompositionError::LifecycleProxyCycle { .. }
            | CompositionError::LifecycleProxyTargetBootstrapFailed { .. }
            | CompositionError::LifecycleProxyWithoutOwningCoordinator { .. }
            | CompositionError::LifecycleResumeIncompatible { .. }
            | CompositionError::LifecycleResumeSettingUnsupported { .. }
            | CompositionError::LifecycleTransitionUnownedAtStage { .. } => {
                lifecycle::status_block(self)
            }

            // Schema / frontmatter validation family.
            CompositionError::SchemaLoad { .. }
            | CompositionError::SchemaSlotFailed { .. }
            | CompositionError::SchemaParse { .. }
            | CompositionError::SchemaValidation { .. }
            | CompositionError::MissingProperties { .. }
            | CompositionError::CompletionBodyUnchanged { .. }
            | CompositionError::CompletionSchemaFailed { .. }
            | CompositionError::RequiredProperty { .. }
            | CompositionError::InlineAgentFrontmatterRejected { .. }
            | CompositionError::InlineBaselineUnstampable { .. }
            | CompositionError::UnsupportedInteractiveSchema { .. } => schema::status_block(self),

            // Selection / target family.
            CompositionError::AgentResolutionFailed { .. }
            | CompositionError::SequenceTaskProviderSelection { .. }
            | CompositionError::AutocompleteNoMatches { .. }
            | CompositionError::AutocompleteOverCap { .. }
            | CompositionError::AutocompleteNotInteractive
            | CompositionError::AutocompleteCancelled { .. } => selection::status_block(self),

            // Sequence / loop family.
            CompositionError::LoopIterationFailed { .. }
            | CompositionError::LoopRateLimited { .. }
            | CompositionError::SequenceMissingProperties { .. }
            | CompositionError::SequenceInteractiveRejected { .. }
            | CompositionError::InlineComposeSequenceMismatch { .. } => {
                sequence_loop::status_block(self)
            }

            // Sequence errors: a block per variant, its site as data.
            CompositionError::SequenceInvalid { .. }
            | CompositionError::SequenceSourceShape { .. }
            | CompositionError::SequenceEmpty { .. }
            | CompositionError::SequenceReferenceResolution { .. }
            | CompositionError::SequenceSourceRead { .. }
            | CompositionError::SequenceSourceParse { .. }
            | CompositionError::SequenceExternalWrongType { .. }
            | CompositionError::SequenceList { .. }
            | CompositionError::SequenceStepNameMissing { .. }
            | CompositionError::SequenceStepNameWrongType { .. }
            | CompositionError::SequenceReservedTemplateKey { .. }
            | CompositionError::SequenceExclusiveExecutable { .. }
            | CompositionError::SequenceReservedStateKey { .. }
            | CompositionError::SequenceTaskOptionInvalid { .. }
            | CompositionError::SequenceOperationMismatch { .. }
            | CompositionError::SequenceDefaultValuesInvalid { .. }
            | CompositionError::SequenceTaskTargetInvalid { .. }
            | CompositionError::SequenceUnknownTaskField { .. }
            | CompositionError::SequenceSourceSyntax { .. }
            | CompositionError::SequenceUnknownOperator { .. }
            | CompositionError::SequenceOperatorArity { .. }
            | CompositionError::SequenceOffsetMissing { .. }
            | CompositionError::SequenceOffsetNotAList { .. }
            | CompositionError::SequenceOffsetUnsupported { .. }
            | CompositionError::SequenceOperatorItemNotObject { .. }
            | CompositionError::SequenceOperatorMissingField { .. }
            | CompositionError::SequenceOperatorEmptyName { .. }
            | CompositionError::SequenceExpressionFailed { .. }
            | CompositionError::SequenceShellFailed { .. }
            | CompositionError::SequenceNullItem { .. }
            | CompositionError::SequenceDeclarationMisplaced { .. }
            | CompositionError::SequenceDeclarationShape { .. }
            | CompositionError::SequenceDeclarationLoad { .. }
            | CompositionError::SequenceContainerSchemaViolation { .. }
            | CompositionError::SequenceReferenceCycle { .. }
            | CompositionError::SequenceReferenceInvalid { .. }
            | CompositionError::SequenceNestedSequence { .. }
            | CompositionError::SequenceUnsupportedConstruct { .. }
            | CompositionError::SequenceUndefined { .. }
            | CompositionError::MarkdownRowAction { .. }
            | CompositionError::MarkdownSequenceWithoutAction { .. }
            | CompositionError::ListNotRunnable { .. }
            | CompositionError::SequenceTaskPromptLaunch { .. }
            | CompositionError::SequenceStepNotExecutable { .. }
            | CompositionError::SequenceGroupCatalogLookup { .. }
            | CompositionError::SequenceGroupInvalid { .. }
            | CompositionError::SequenceWriteBackCollision { .. }
            | CompositionError::SequenceShellLateBinding { .. }
            | CompositionError::SequenceShellTargetIdentity { .. }
            | CompositionError::SequenceShellResolution { .. }
            | CompositionError::SequenceShellLateValue { .. }
            | CompositionError::SequenceShellApprovalChanged { .. }
            | CompositionError::SequenceTaskTimeoutInvalid { .. }
            | CompositionError::SequenceTaskShellExit { .. }
            | CompositionError::SequenceTaskShellTimeout { .. }
            | CompositionError::SequenceTaskShellRunaway { .. }
            | CompositionError::SequenceTaskShellSpawn { .. }
            | CompositionError::SequenceTaskShellWait { .. }
            | CompositionError::SequenceTaskShellIsolation { .. }
            | CompositionError::SequenceTaskPromptFailed { .. }
            | CompositionError::SequenceTaskInvalidSideEffect { .. }
            | CompositionError::SequenceTaskWithReserved { .. }
            | CompositionError::SequenceTaskValueResolution { .. }
            | CompositionError::SequenceTaskUnsupported { .. } => sequence::status_block(self),

            // Refusals a launch makes before it spawns the provider.
            CompositionError::InlineInteractiveUnsupported { .. }
            | CompositionError::InteractiveTimeoutConflict { .. }
            | CompositionError::ProviderTailMismatch(_)
            | CompositionError::ModelRequired { .. } => launch::status_block(self),

            // Provider / execution / file-reference family, plus the generic
            // catch-all for every variant without a dedicated block.
            _ => provider::status_block(self, term),
        }
    }

    /// Strips escape bytes from the rendered status block when the terminal has
    /// no color depth.
    ///
    /// `StatusBlock`'s bespoke path (entered whenever the error header carries
    /// `<b>` markup, i.e. every variant here) emits SGR styling and OSC 8 links
    /// even at [`ColorDepth::None`]. On a piped / `NO_COLOR` / JSON terminal
    /// those bytes must be removed so pipeable output stays plain text per the
    /// error-formatting contract. Frontmatter YAML blocks are appended
    /// separately by the CLI error walker (see `output::error_walker`).
    ///
    /// [`ColorDepth::None`]: biscuit_terminal::discovery::detection::ColorDepth::None
    fn report_block_error(&self, term: &Terminal) -> String {
        let out = self.status_block(term).render(term);
        if matches!(
            term.color_depth,
            biscuit_terminal::discovery::detection::ColorDepth::None
        ) {
            biscuit_terminal::utils::escape_codes::strip_escape_codes(&out)
        } else {
            out
        }
    }
}

/// Convert a JSON pointer (`/success/message`) or a bare property name into the
/// dotted form (`success.message`) that
/// [`locate_property_line`](super::frontmatter_excerpt::locate_property_line)
/// expects. A leading `/` and any pointer escaping (`~1` → `/`, `~0` → `~`) are
/// normalized; a value without a leading `/` is treated as already-dotted.
pub(crate) fn pointer_to_dotted(pointer: &str) -> String {
    let trimmed = pointer.trim_start_matches('/');
    if pointer.starts_with('/') {
        trimmed
            .split('/')
            .map(|seg| seg.replace("~1", "/").replace("~0", "~"))
            .collect::<Vec<_>>()
            .join(".")
    } else {
        trimmed.to_string()
    }
}

/// The JSON pointer of the key `problem` is about. An undeclared or removed
/// key is reported at the object that owns it (`""` at the root), so the key
/// is appended (`/settings/keeep`); any other problem's path is its value.
pub(crate) fn offending_pointer(problem: &simplified_schema::ValidationProblem) -> String {
    let mut pointer = problem.path.clone();
    if let Some(key) = &problem.offending_property {
        pointer.push('/');
        pointer.push_str(&key.replace('~', "~0").replace('/', "~1"));
    }
    pointer
}

/// Render an absolute OSC8 file hyperlink to `path` showing its portable form.
///
/// The Prose layer downgrades `<a href>` to plain text when the terminal
/// does not support OSC8.
/// `body` followed by `err`'s `failure: <class>` row, when it has a class
/// ([`CompositionError::resolution_failure`]). The class name is the stable
/// spelling Darkmatter renders, so one reader parses both.
/// A paragraph whose single newlines separate display rows, such as a bold
/// heading followed by one `- item` row per entry. Default [`Prose`] would
/// join those rows into one wrapped line.
pub(super) fn rows(text: impl Into<String>) -> Prose {
    Prose::new(text).with_line_breaks(biscuit_terminal::components::prose::LineBreaks::Hard)
}

/// The `failure:` row [`with_failure_row`] appends, as its own body paragraph.
pub(super) fn failure_row(err: &CompositionError) -> Option<Prose> {
    err.resolution_failure().map(|failure| {
        Prose::new(format!(
            "<dim>failure:</dim> {}",
            darkmatter::markdown::errors::resolution_failure_name(failure)
        ))
    })
}

pub(super) fn with_failure_row(mut body: String, err: &CompositionError) -> String {
    if let Some(failure) = err.resolution_failure() {
        body.push_str(&format!(
            "\n\n<dim>failure:</dim> {}",
            darkmatter::markdown::errors::resolution_failure_name(failure)
        ));
    }
    body
}

pub(super) fn render_file_link(path: &std::path::Path) -> String {
    let label = biscuit_file::to_forward_slash_string(path);
    let escaped_label = escape_prose_path(&label);
    let absolute = biscuit_file::canonicalize_simplified(path).ok().or_else(|| {
        if path.is_absolute() {
            Some(path.to_path_buf())
        } else {
            std::env::current_dir().ok().map(|cwd| cwd.join(path))
        }
    });
    match absolute.and_then(|path| url::Url::from_file_path(path).ok()) {
        Some(href) => format!(
            "<a href={}>{escaped_label}</a>",
            Prose::quoted_attr(href.as_str())
        ),
        None => escaped_label,
    }
}

/// Project a 1-based line number, or `null` for the `0` sentinel the
/// composition layer uses to mean "the source carried no line".
/// A task-grammar error's located file and property, as its detail reads them.
fn site_detail(base: &mut Value, site: &SequenceSite) {
    base["source_path"] = json!(site.file.as_deref().map(biscuit_file::to_forward_slash_string));
    base["property"] = json!(site.property);
}

/// The class a `composition.operation_mismatch` detail names.
pub(super) fn document_class_name(class: crate::composition::DocumentClass) -> &'static str {
    use crate::composition::DocumentClass as C;
    match class {
        C::Compose => "compose",
        C::InlineCompose => "inline-compose",
        C::ComposeSequence => "compose-sequence",
        C::InlineSequence => "inline-sequence",
        C::DataSequence => "data-sequence",
    }
}

fn optional_line(line: usize) -> Value {
    if line > 0 { json!(line) } else { Value::Null }
}

/// Escape author or diagnostic text for splicing into Prose markup, so paths,
/// identifiers such as `last_exit_code`, and messages render exactly as written.
/// Code spans a message marks with backticks stay literal.
///
/// Never use it for a value placed inside a code span: a span's contents are
/// literal, so the added backslashes would show. Fence such a value with
/// [`renderable::markdown::code_span`] instead.
pub(super) fn escape_prose_path(input: &str) -> String {
    Prose::escape_text_outside_code_spans(input)
}

/// Map a `ComposeFailed`'s inner [`MarkdownError`] to a composition code,
/// reading an interpolation failure's typed cause for a finer one.
///
/// This is a match over Darkmatter's own error tree, not the selection walk: a
/// `MarkdownError` is not a `Diagnostic`, so `select_effective_diagnostic`
/// cannot see inside it. `ComposeFailed` is `Semantic` and owns whichever code
/// this returns (decisions.md §D-3).
fn compose_failed_code(md: &MarkdownError) -> &'static str {
    // A failure inside a repeated `::map` / `::filter` copy keeps the code of
    // the failure it wraps.
    match md.without_iteration() {
        MarkdownError::Interpolation { cause, .. } => match cause.as_ref() {
            _ if interpolation_file_reference(cause).is_some() => "composition.invalid_file_reference",
            ExpressionError::UnknownFunction { .. } => "composition.unknown_function",
            _ => "composition.expression_invalid",
        },
        MarkdownError::FrontmatterParse { .. } | MarkdownError::FrontmatterFenceMismatch { .. } => {
            "composition.frontmatter_parse"
        }
        MarkdownError::ShellExpansion(_) => "composition.shell_expansion",
        MarkdownError::SchemaValidationFailed { problems, .. }
            if problems.iter().any(|problem| problem.caller_file.is_some()) =>
        {
            "composition.invalid_file_reference"
        }
        MarkdownError::SchemaValidationFailed { .. }
        | MarkdownError::CallerFileClassificationChanged { .. } => "composition.schema_validation",
        _ => "composition.failed",
    }
}

/// Claudine's code for a `current` read naming no member, the twin of
/// Darkmatter's `dm.expression.unknown_current_member`.
const UNKNOWN_CURRENT_MEMBER: &str = "composition.unknown_current_member";

/// The authored `current` path (`current.claudine_pidd`) an evaluation
/// failed on because it names no member, wherever `error`'s chain carries
/// that read.
///
/// The one rule that gives the failure its code and `err.detail.path`: every
/// wrapper that only says where it failed (a task value, a loop control, a
/// lifecycle event, a `prep` target, a directive condition, a collection
/// callback) reports it through this lookup. It walks the source chain and
/// reads, at each link, Darkmatter's typed carriers
/// ([`unknown_current_member_at`](darkmatter::markdown::compose::expression::unknown_current_member_at))
/// and Claudine's own transparent ones, which hide their cause from
/// `source()`.
pub(crate) fn unknown_current_member_in<'e>(error: &'e (dyn std::error::Error + 'static)) -> Option<&'e str> {
    use darkmatter::markdown::compose::expression::unknown_current_member_at;
    let mut current = Some(error);
    while let Some(link) = current {
        let found = unknown_current_member_at(link).or_else(|| match link.downcast_ref::<LoopExpressionCause>() {
            Some(LoopExpressionCause::Evaluate(cause)) => unknown_current_member_at(cause.as_ref()),
            _ => match link.downcast_ref::<TaskGuardFailure>() {
                Some(TaskGuardFailure::Evaluate(cause)) => unknown_current_member_at(cause),
                _ => None,
            },
        });
        if found.is_some() {
            return found;
        }
        current = link.source();
    }
    None
}

/// The file-reference diagnostic an interpolation failure reports at its own
/// level: a read-side function's failure, or a `load_data` source or contract
/// import that could not be read. A callback wrapper keeps its generic code,
/// so it is not looked through.
fn interpolation_file_reference(cause: &ExpressionError) -> Option<&FileReferenceDiagnostic> {
    match cause {
        ExpressionError::Callback { .. } => None,
        other => other.file_reference_diagnostic(),
    }
}

/// Build the `composition.invalid_file_reference` `detail` payload from a
/// [`FileReferenceDiagnostic`].
///
/// Emits the full field set the registry declares, seeding it from
/// [`null_detail_for`] so every declared key is present. `kind` is the catalog
/// snake_case slug, never the `Debug` form. `suggestions` reuses the **same**
/// render-time did-you-mean computation as the interpolation block (a missing
/// reference, joined onto the diagnostic's `cwd`, ranked against its siblings) so
/// `err.detail.suggestions` is byte-for-byte what the human report shows.
///
/// A schema-projected caller value also carries its raw authoring context and
/// selected candidate. Those fields replace only the corresponding seeded
/// `null`s. The candidate disposition and `failure` remain unavailable because
/// the retained caller record is an unprobed candidate-plan entry and
/// Darkmatter's read-side classifier does not distinguish clean misses from
/// permission failures.
fn file_reference_detail(diagnostic: &FileReferenceDiagnostic) -> Value {
    // Mirror the render gate (errors/blocks.rs): suggestions are computed only
    // for a *missing* reference — a malformed/remote reference has no sibling
    // hint, so the array stays empty rather than fabricating one.
    let suggestions = if matches!(diagnostic.kind, FileRefFailure::NotFound) {
        let expected = diagnostic.cwd.join(&diagnostic.reference);
        suggest_sibling_files(&expected, DEFAULT_MAX_SUGGESTIONS)
    } else {
        Vec::new()
    };
    let mut base = null_detail_for("composition.invalid_file_reference");
    base["reference"] = json!(diagnostic.reference);
    base["kind"] = json!(diagnostic.kind.as_str());
    // The published key predates the `cwd` vocabulary; it is the document
    // directory, not the tree root.
    base["base_dir"] = json!(biscuit_file::to_forward_slash_string(&diagnostic.cwd));
    base["suggestions"] = json!(suggestions);
    base["fallback_dir"] = json!(
        diagnostic
            .fallback_dir
            .as_ref()
            .map(|path| biscuit_file::to_forward_slash_string(path))
    );
    if let Some(caller) = &diagnostic.caller {
        base["source_path"] = json!(
            caller
                .origin
                .source_path()
                .map(biscuit_file::to_forward_slash_string)
        );
        base["property"] = json!(caller.property);
        base["repository_root"] = json!(
            caller
                .origin
                .repository_root()
                .map(biscuit_file::to_forward_slash_string)
        );
        base["candidates"] = json!([{
            "path": biscuit_file::to_forward_slash_string(&caller.candidate),
            "provenance": caller_root_provenance_slug(caller.candidate_provenance),
            "disposition": null,
        }]);
    }
    base
}

fn caller_schema_file_reference_detail(md: &MarkdownError) -> Option<Value> {
    let MarkdownError::SchemaValidationFailed { problems, .. } = md else {
        return None;
    };
    let problem = problems.iter().find(|problem| problem.caller_file.is_some())?;
    let caller = problem.caller_file.as_ref()?;
    let reference = match problem.file_reference.as_ref()? {
        simplified_schema::FileReferenceDiagnostic::InvalidSyntax { raw }
        | simplified_schema::FileReferenceDiagnostic::ResolutionFailed { raw, .. }
        | simplified_schema::FileReferenceDiagnostic::NoMatch { raw, .. } => raw,
    };
    let mut detail = null_detail_for("composition.invalid_file_reference");
    detail["reference"] = json!(reference);
    detail["kind"] = json!(match problem.file_reference.as_ref()? {
        simplified_schema::FileReferenceDiagnostic::InvalidSyntax { .. } => "malformed",
        _ => "not_found",
    });
    detail["base_dir"] = json!(biscuit_file::to_forward_slash_string(caller.origin.cwd()));
    detail["source_path"] = json!(caller
        .origin
        .source_path()
        .map(biscuit_file::to_forward_slash_string));
    detail["property"] = json!(problem.path.strip_prefix('/').unwrap_or(&problem.path));
    detail["repository_root"] = json!(caller
        .origin
        .repository_root()
        .map(biscuit_file::to_forward_slash_string));
    detail["suggestions"] = json!([]);
    if let Some(candidate) = &caller.candidate {
        detail["candidates"] = json!([{
            "path": biscuit_file::to_forward_slash_string(candidate.path()),
            "provenance": caller_root_provenance_slug(candidate.provenance()),
            "disposition": null,
        }]);
    }
    if matches!(
        problem.file_reference,
        Some(simplified_schema::FileReferenceDiagnostic::NoMatch { .. })
    ) {
        detail["failure"] = json!("no_match");
    }
    Some(detail)
}

fn caller_root_provenance_slug(provenance: biscuit_file::RootProvenance) -> &'static str {
    match provenance {
        biscuit_file::RootProvenance::Repository => "repository",
        biscuit_file::RootProvenance::Source => "source",
        biscuit_file::RootProvenance::PackageRoot => "package",
        biscuit_file::RootProvenance::PackageArea => "package-area",
        biscuit_file::RootProvenance::Home => "home",
        biscuit_file::RootProvenance::Magic => "magic",
        biscuit_file::RootProvenance::Vault => "vault",
        biscuit_file::RootProvenance::Absolute => "absolute",
        biscuit_file::RootProvenance::LocalRoot => "local-root",
    }
}

impl Diagnostic for CompositionError {
    fn role(&self) -> DiagnosticRole {
        match self {
            // Capturing a report must not promote a transparent wrapper to a semantic cause.
            CompositionError::Captured { inner, .. } => inner.role(),
            // These wrappers change presentation without introducing an error identity.
            CompositionError::WithFrontmatter { .. }
            | CompositionError::LifecycleEvaluationAlreadyEmitted { .. } => {
                DiagnosticRole::Transparent
            }
            // Every other variant owns its code, including the ones that carry
            // a typed `MarkdownError`: a Darkmatter cause supplies no facets,
            // so delegating to it would leave the failure unclassified.
            _ => DiagnosticRole::Semantic,
        }
    }

    fn diagnostic_source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CompositionError::Captured { inner, .. } => inner.diagnostic_source(),
            CompositionError::WithFrontmatter { inner, .. }
            | CompositionError::LifecycleEvaluationAlreadyEmitted { inner } => Some(inner.as_ref()),
            // Below the cause, not the cause: the wrapper speaks with the
            // cause's identity, so the cause must not appear a second time
            // as its own `err.cause`.
            CompositionError::CheckFailed { cause, .. } => checked_diagnostic(cause).diagnostic_source(),
            other => match carried_identity(other) {
                Some((_, Carried::Typed(cause))) => cause.diagnostic_source(),
                _ => std::error::Error::source(other),
            },
        }
    }

    fn code(&self) -> &'static str {
        match self {
            // Transparent wrappers: classify by the cause they carry (§6), the
            // same delegation their `status_block` and `Display` already do.
            CompositionError::Captured { inner, .. } | CompositionError::WithFrontmatter { inner, .. }
            | CompositionError::LifecycleEvaluationAlreadyEmitted { inner } => inner.code(),
            CompositionError::CheckFailed { cause, .. } => checked_diagnostic(cause).code(),
            // A list a sequence read speaks with Darkmatter's shared
            // `dm.list.*` code, never a Claudine one.
            CompositionError::SequenceList { error, .. } => error.code().as_str(),
            // An exhausted iteration budget, beneath any callback that met
            // it, speaks with Darkmatter's `dm.iteration.*` code, as a list
            // failure keeps its `dm.list.*` one.
            CompositionError::SequenceExpressionFailed { source: SequenceExpressionCause::Evaluate(cause), .. }
                if let ExpressionError::IterationLimit(limit) = cause.without_callbacks() =>
            {
                limit.kind.code()
            }
            // A `current` read naming no member, met by any site and kept
            // by any wrapper: the one evaluation failure an author can fix
            // by spelling, so it keeps its own code.
            other if unknown_current_member_in(other).is_some() => UNKNOWN_CURRENT_MEMBER,
            CompositionError::ComposeFailed(md)
            | CompositionError::PreFlightDiscoveryFailed(md) => compose_failed_code(md),
            CompositionError::InvalidReference { .. }
            | CompositionError::FileNotFound { .. }
            | CompositionError::FileReferenceNoMatch { .. }
            | CompositionError::InvalidFileReference { .. } => {
                "composition.invalid_file_reference"
            }
            CompositionError::CompletionBodyUnchanged { .. } => "composition.body_unchanged",
            CompositionError::RequiredProperty { .. } => "composition.required_property",
            CompositionError::LifecycleEditFailed { .. } => "composition.lifecycle_edit_failed",
            CompositionError::MarkdownRowAction { .. } => "composition.markdown_row_action",
            CompositionError::MarkdownSequenceWithoutAction { .. } => "composition.markdown_sequence_without_action",
            CompositionError::ListNotRunnable { .. } => "composition.list_not_runnable",
            CompositionError::SequenceUndefined { .. } => "composition.sequence_undefined",
            CompositionError::SequenceSourceShape { .. } => "composition.sequence_shape",
            CompositionError::SequenceTaskOptionInvalid { .. } => "composition.task_option_invalid",
            CompositionError::SequenceOperationMismatch { .. } => "composition.operation_mismatch",
            CompositionError::SequenceDefaultValuesInvalid { .. } => "composition.default_values_invalid",
            CompositionError::SequenceTaskWithReserved { .. } => "composition.task_with_reserved",
            CompositionError::SequenceTaskTargetInvalid { .. } => "composition.task_target_invalid",
            CompositionError::InlineInteractiveUnsupported { .. } => {
                "composition.inline_interactive_unsupported"
            }
            CompositionError::InteractiveTimeoutConflict { .. } => {
                "composition.interactive_timeout_conflict"
            }
            CompositionError::ProviderTailMismatch(_) => "composition.provider_tail_mismatch",
            CompositionError::ModelRequired { .. } => "composition.model_required",
            // A wrapper that carried a registered cause speaks with that
            // cause's identity, so a `when:` clause can tell a task that
            // never launched for a missing model from any other.
            other if let Some((code, _)) = carried_identity(other) => code,
            // The agent produced the document, so its output postcondition
            // failed, not the author's document.
            CompositionError::InlineAgentFrontmatterRejected { .. } => {
                "document.invalid_frontmatter"
            }
            CompositionError::CompletionSchemaFailed { .. } => "composition.completion_schema",
            // The author's document cannot start inline composition; the
            // cause, not a finer code, names the fix.
            CompositionError::InlineBaselineUnstampable { .. } => "composition.failed",
            CompositionError::InlineArtifactUnreadable { .. } => "io.read_failed",
            CompositionError::InlineGuardMissing { .. } => "usage.invalid_argument",
            CompositionError::SchemaLoad { .. } => "composition.schema_load",
            CompositionError::SchemaSlotFailed { .. } => "composition.schema_slot_failed",
            CompositionError::SchemaParse { .. } => "composition.schema_parse",
            CompositionError::SchemaValidation { .. }
            | CompositionError::UnresolvedFileReference { .. } => "composition.schema_validation",
            CompositionError::MissingProperties { .. }
            | CompositionError::SequenceMissingProperties { .. } => "composition.missing_properties",
            CompositionError::FrontmatterParse(_) => "composition.frontmatter_parse",
            CompositionError::ShellExpansionFailed { .. } => "composition.shell_expansion",
            CompositionError::InlinePromptDirectiveFailed { .. } => "composition.failed",
            // The approval family: a user declining and the catalog refusing
            // are the same authoring problem with the same fix, so they share a
            // code and `err.detail.reason` tells them apart. `PreFlightFailed`
            // is deliberately *not* here — it is prose, and claiming this code
            // would mean parsing its `Display` to find its reason.
            CompositionError::ShellCommandDenied { .. }
            | CompositionError::ShellApprovalUnavailable { .. } => "composition.shell_approval",
            // A failed rollback *is* a failed write, and its remediation is the
            // same one `io.write_failed` names; the variant facet is what tells
            // a handler the write was a restoration.
            CompositionError::AtomicWriteFailed { .. }
            | CompositionError::InlineRollbackFailed { .. } => "io.write_failed",
            CompositionError::LaunchRepositoryUnreadable { .. } => "io.read_failed",
            // The lifecycle-stack family shares one authoring-error code; the
            // `variant` facet still distinguishes them for finer handlers.
            CompositionError::LifecycleInvalid { .. }
            | CompositionError::LifecycleSayConflict(_)
            | CompositionError::LifecycleUnknownEffect(..)
            | CompositionError::LifecycleNestedSpanInLiteral { .. }
            | CompositionError::LifecycleCallRejected { .. }
            | CompositionError::LifecycleCall(_)
            | CompositionError::LifecycleStackInvalidShape { .. }
            | CompositionError::LifecycleWhenExpressionInvalid { .. }
            | CompositionError::LifecycleActionInvalidShortForm { .. }
            | CompositionError::LifecycleActionInvalidLongForm { .. }
            | CompositionError::LifecycleUnknownVerb { .. }
            | CompositionError::LifecycleWrongArity { .. }
            | CompositionError::LifecycleActionPlacement { .. }
            | CompositionError::LifecycleRenamedEvent { .. }
            | CompositionError::LifecycleActionOrder { .. }
            | CompositionError::LifecycleMultipleLifecycleActions { .. }
            | CompositionError::LifecycleInvalidArgs { .. }
            | CompositionError::LifecycleInvalidDuration { .. }
            | CompositionError::LifecycleErrNotAvailable { .. }
            | CompositionError::LifecycleWithNotMapping { .. }
            | CompositionError::LifecycleWithWholeMapping { .. }
            | CompositionError::LifecycleWithDynamicKey { .. }
            | CompositionError::LifecycleWithEvaluationFailed { .. }
            | CompositionError::LifecycleWithUnsupported { .. }
            | CompositionError::RemovedGrammar { .. }
            | CompositionError::LifecycleSetPositionalRemoved { .. }
            | CompositionError::LifecycleSetNotMapping { .. }
            | CompositionError::LifecycleSetInvalidKey { .. }
            | CompositionError::LifecycleCancellationRecovery { .. }
            | CompositionError::LifecycleEvaluationError { .. } => "composition.lifecycle_invalid",
            // Everything else is a composition failure without a finer code yet.
            _ => "composition.failed",
        }
    }

    fn category(&self) -> Category {
        if let CompositionError::CheckFailed { cause, .. } = self {
            return checked_diagnostic(cause).category();
        }
        code_spec(self.code())
            .map(|spec| spec.category)
            .unwrap_or(Category::Composition)
    }

    fn disposition(&self) -> Disposition {
        if let CompositionError::CheckFailed { cause, .. } = self {
            return checked_diagnostic(cause).disposition();
        }
        code_spec(self.code())
            .map(|spec| spec.disposition)
            .unwrap_or(Disposition::Correctable)
    }

    fn origin(&self) -> Origin {
        if let CompositionError::CheckFailed { cause, .. } = self {
            return checked_diagnostic(cause).origin();
        }
        code_spec(self.code())
            .map(|spec| spec.origin)
            .unwrap_or(Origin::Author)
    }

    fn severity(&self) -> crate::diagnostics::Severity {
        match self {
            CompositionError::CheckFailed { cause, .. } => Diagnostic::severity(checked_diagnostic(cause)),
            _ => self.disposition().default_severity(),
        }
    }

    fn detail(&self) -> Value {
        // Seed every key the mapped code declares to `null` so an unavailable
        // optional still projects its key (error-catalog §2.5). Explicit arms
        // overwrite the keys they can populate; variants with no extractable
        // specifics keep the all-`null` base.
        match self {
            CompositionError::Captured { inner, .. } | CompositionError::WithFrontmatter { inner, .. }
            | CompositionError::LifecycleEvaluationAlreadyEmitted { inner } => {
                return inner.detail();
            }
            CompositionError::CheckFailed { cause, .. } => return checked_diagnostic(cause).detail(),
            CompositionError::SequenceList { error, .. } => return error.detail(),
            _ => {}
        }
        if let Some(path) = unknown_current_member_in(self) {
            let mut base = null_detail_for(UNKNOWN_CURRENT_MEMBER);
            base["path"] = json!(path);
            return base;
        }
        if let Some((_, carried)) = carried_identity(self) {
            return carried.detail();
        }
        let mut base = null_detail_for(self.code());

        match self {
            CompositionError::MarkdownRowAction { document, source_path, property, row, name, .. } => {
                base["document"] = json!(biscuit_file::to_forward_slash_string(document));
                base["source"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["property"] = json!(property);
                base["row"] = json!(row);
                base["name"] = json!(name);
            }
            CompositionError::MarkdownSequenceWithoutAction { site } => {
                base["document"] = json!(site.file.as_deref().map(biscuit_file::to_forward_slash_string));
                base["property"] = json!("sequence");
            }
            CompositionError::ListNotRunnable { site, related } => {
                base["source"] = json!(site.file.as_deref().map(biscuit_file::to_forward_slash_string));
                base["document"] = json!(related.as_deref().and_then(|site| site.file.as_deref()).map(biscuit_file::to_forward_slash_string));
                base["property"] = json!(related.as_deref().and_then(|site| site.property.as_deref()));
            }
            CompositionError::SequenceSourceShape { actual_type, .. } => {
                base["actual_type"] = json!(actual_type);
            }
            CompositionError::SequenceTaskOptionInvalid { option, executable, site, .. } => {
                site_detail(&mut base, site);
                base["option"] = json!(option);
                base["executable"] = json!(executable.map(|field| field.key()));
            }
            CompositionError::SequenceOperationMismatch { executable, target, class, site, .. } => {
                site_detail(&mut base, site);
                base["executable"] = json!(executable.key());
                base["target"] = json!(biscuit_file::to_forward_slash_string(target));
                base["class"] = json!(class.map(document_class_name));
            }
            CompositionError::SequenceDefaultValuesInvalid { key, site, .. } => {
                site_detail(&mut base, site);
                base["key"] = json!(key);
            }
            CompositionError::SequenceTaskWithReserved { key, site, .. } => {
                site_detail(&mut base, site);
                base["key"] = json!(key);
            }
            CompositionError::SequenceTaskTargetInvalid { executable, authored, site, .. } => {
                site_detail(&mut base, site);
                base["executable"] = json!(executable.key());
                base["authored"] = json!(authored);
            }
            CompositionError::ComposeFailed(MarkdownError::Interpolation {
                cause,
                expression,
                ..
            }) => match cause.as_ref() {
                _ if let Some(diagnostic) = interpolation_file_reference(cause) => {
                    return file_reference_detail(diagnostic);
                }
                // `composition.unknown_function` declares `name`, `suggestions`.
                // The interpolation cause carries no sibling-name ranking, so
                // `suggestions` stays the seeded empty array.
                ExpressionError::UnknownFunction { name } => {
                    base["name"] = json!(name);
                    base["suggestions"] = json!([]);
                }
                other => {
                    base["expression"] = json!(expression);
                    base["message"] = json!(other.to_string());
                }
            },
            CompositionError::PreFlightDiscoveryFailed(MarkdownError::Interpolation {
                cause,
                ..
            }) => {
                if let Some(diagnostic) = interpolation_file_reference(cause) {
                    return file_reference_detail(diagnostic);
                }
            }
            CompositionError::ComposeFailed(md)
                if caller_schema_file_reference_detail(md).is_some() =>
            {
                return caller_schema_file_reference_detail(md).unwrap();
            }
            CompositionError::PreFlightDiscoveryFailed(md)
                if caller_schema_file_reference_detail(md).is_some() =>
            {
                return caller_schema_file_reference_detail(md).unwrap();
            }
            // The semantic wrapper owns the code, so its payload is the union
            // of what the resolver knew (`reference`, `failure`, `source_path`
            // — taken from the typed source's own projection, never re-derived)
            // and the authoring context only this layer has. `event` and
            // `property` are what tell the surfaces apart, which is why no
            // surface needs a code of its own.
            CompositionError::InvalidFileReference { context, source } => {
                if let Value::Object(from_source) = source.detail() {
                    for (key, value) in from_source {
                        if !value.is_null() {
                            base[&key] = value;
                        }
                    }
                }
                base["reference"] = json!(context.reference);
                base["source_path"] =
                    json!(biscuit_file::to_forward_slash_string(&context.source_path));
                base["property"] = json!(context.property);
                base["event"] = json!(context.event);
            }
            // The typed-source and legacy resolved-not-found constructors
            // carry no `FileReferenceDiagnostic`, so only `reference` is
            // recoverable. The detailed no-match arm below retains the probe.
            CompositionError::InvalidReference { reference, .. } => {
                base["reference"] = json!(reference);
            }
            CompositionError::FileNotFound(reference) => {
                base["reference"] = json!(reference);
            }
            CompositionError::FileReferenceNoMatch {
                resolution,
                suggestions,
                ..
            } => {
                resolution.apply_to_diagnostic(&mut base);
                base["failure"] = json!("no_match");
                base["suggestions"] = json!(suggestions);
            }
            CompositionError::SchemaParse {
                source_path,
                property,
                message,
                ..
            } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["property"] = json!(property);
                base["message"] = json!(message);
            }
            CompositionError::SchemaLoad {
                source_path,
                message,
                ..
            } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["message"] = json!(message);
            }
            CompositionError::SchemaSlotFailed {
                source_path,
                slot_code,
                message,
                ..
            } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["slot_code"] = json!(slot_code);
                base["message"] = json!(message);
            }
            // `composition.schema_validation` declares `source_path`,
            // `problems`, `pointer_paths`.
            CompositionError::SchemaValidation {
                source_path,
                problems,
                ..
            } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["problems"] = json!(problems);
                base["pointer_paths"] = json!([]);
            }
            CompositionError::ComposeFailed(
                MarkdownError::CallerFileClassificationChanged { property },
            ) => {
                let pointer = format!("/{property}");
                base["problems"] = json!([pointer.clone()]);
                base["pointer_paths"] = json!([pointer]);
            }
            // Shares the `composition.schema_validation` code; project the
            // property pointer as its single problem.
            CompositionError::UnresolvedFileReference {
                source_path,
                property,
                ..
            } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["problems"] = json!([format!("/{property}")]);
                base["pointer_paths"] = json!([]);
            }
            // `composition.missing_properties` declares `missing`,
            // `pointer_paths`.
            CompositionError::MissingProperties {
                missing,
                pointer_paths,
                ..
            } => {
                base["missing"] =
                    json!(missing.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
                base["pointer_paths"] = json!(pointer_paths);
            }
            // `composition.shell_expansion` declares `command`: the failed
            // authored shell command, NOT the Markdown source path. Most
            // `ShellExpansionError` variants carry it; the command-less variants
            // (`ParseDirective`, `PolicyIo`, `Preflight`) leave the seeded
            // `null` in place rather than substitute the file path.
            CompositionError::ShellExpansionFailed { error, .. } => {
                if let Some(command) = error.command() {
                    base["command"] = json!(command);
                }
            }
            CompositionError::InlinePromptDirectiveFailed { source_path, .. } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
            }
            // `io.write_failed` declares `path`.
            CompositionError::AtomicWriteFailed { path, .. }
            | CompositionError::InlineRollbackFailed { path, .. } => {
                base["path"] = json!(biscuit_file::to_forward_slash_string(path));
            }
            // `io.read_failed` declares `path`.
            CompositionError::LaunchRepositoryUnreadable { launch_dir, .. } => {
                base["path"] = json!(biscuit_file::to_forward_slash_string(launch_dir));
            }
            // `document.invalid_frontmatter` declares `doc`, `property`,
            // `problems`.
            CompositionError::InlineAgentFrontmatterRejected { path, rejection } => {
                base["doc"] = json!(biscuit_file::to_forward_slash_string(path));
                base["property"] = json!(rejection.property);
                base["problems"] = json!([rejection.to_string()]);
            }
            // Keeps `composition.failed`: an author-correctable document that
            // cannot start, whose remediation the cause names. `source_path`
            // is the one key that code declares.
            CompositionError::InlineBaselineUnstampable { path, .. } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(path));
            }
            // `composition.inline_interactive_unsupported` declares
            // `provider`, `source`.
            CompositionError::InlineInteractiveUnsupported { provider, source_kind, .. } => {
                base["provider"] = json!(provider);
                base["source"] = json!(source_kind.to_string());
            }
            // `composition.interactive_timeout_conflict` declares `source`,
            // `flag`.
            CompositionError::InteractiveTimeoutConflict { source_kind, flag, .. } => {
                base["source"] = json!(source_kind.to_string());
                base["flag"] = json!(flag);
            }
            // `composition.provider_tail_mismatch` declares `provider`,
            // `switch`, `reason`.
            CompositionError::ProviderTailMismatch(mismatch) => {
                base["provider"] = json!(mismatch.provider.to_string());
                base["switch"] = json!(mismatch.switch);
                base["reason"] = json!(mismatch.kind.as_str());
            }
            // `composition.model_required` declares `provider`.
            CompositionError::ModelRequired { provider, .. } => {
                base["provider"] = json!(provider);
            }
            // `io.read_failed` declares `path`.
            CompositionError::InlineArtifactUnreadable { path, .. } => {
                base["path"] = json!(biscuit_file::to_forward_slash_string(path));
            }
            // `usage.invalid_argument` declares `argument`, `expected`.
            CompositionError::InlineGuardMissing { .. } => {
                base["argument"] = json!("inline_guard");
                base["expected"] = json!("the active document's captured inline guard");
            }
            // `composition.lifecycle_edit_failed` declares `source_path`,
            // `property`, `target`, `reason`.
            CompositionError::LifecycleEditFailed { source_path, property, target, error } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["property"] = json!(property);
                base["target"] = json!(biscuit_file::to_forward_slash_string(target));
                base["reason"] = json!(error.to_string());
            }
            // `composition.body_unchanged` declares `source_path`, `reason`.
            CompositionError::CompletionBodyUnchanged {
                source_path,
                reason,
            } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["reason"] = json!(reason.as_str());
            }
            // `composition.required_property` declares `source_path` and the
            // registered finding's `property`, `problem`, `certainty`.
            CompositionError::RequiredProperty { source_path, finding } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["property"] = json!(finding.detail.property);
                base["problem"] = json!(finding.detail.problem);
                base["certainty"] = json!(finding.detail.certainty);
            }
            // `composition.completion_schema` declares `source_path`,
            // `properties`.
            CompositionError::CompletionSchemaFailed {
                source_path,
                problems,
                ..
            } => {
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_path));
                base["properties"] = json!(
                    problems
                        .iter()
                        .map(|problem| json!({
                            "property": problem.property,
                            "message": problem.message,
                            "kind": problem.kind.as_str(),
                        }))
                        .collect::<Vec<_>>()
                );
            }
            // `composition.shell_approval` declares `command`, `source_path`,
            // `line`, `property`, `reason`. A `line` of 0 means the source carried none, so
            // it projects `null` rather than a line number that does not exist.
            CompositionError::ShellCommandDenied {
                command,
                source_file,
                line,
                property,
                ..
            } => {
                base["command"] = json!(command);
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_file));
                base["line"] = optional_line(*line);
                base["property"] = json!(property);
                base["reason"] = json!("denied");
            }
            CompositionError::ShellApprovalUnavailable {
                command,
                source_file,
                line,
                property,
                failure,
                ..
            } => {
                base["command"] = json!(command);
                base["source_path"] = json!(biscuit_file::to_forward_slash_string(source_file));
                base["line"] = optional_line(*line);
                base["property"] = json!(property);
                base["reason"] = json!(failure.as_str());
            }
            // `composition.lifecycle_invalid` declares `property`, `message`.
            // The lifecycle family threads a `property` (and usually a
            // `message`); project both where the variant carries them.
            CompositionError::LifecycleInvalid {
                property, message, ..
            } => {
                base["property"] = json!(property);
                base["message"] = json!(message);
            }
            CompositionError::LifecycleStackInvalidShape {
                property, message, ..
            }
            | CompositionError::LifecycleWhenExpressionInvalid {
                property, message, ..
            } => {
                base["property"] = json!(property);
                base["message"] = json!(message);
            }
            CompositionError::LifecycleActionInvalidShortForm {
                property, message, ..
            }
            | CompositionError::LifecycleActionInvalidLongForm {
                property, message, ..
            }
            | CompositionError::LifecycleWrongArity {
                property, message, ..
            }
            | CompositionError::LifecycleInvalidArgs {
                property, message, ..
            } => {
                base["property"] = json!(property);
                base["message"] = json!(message);
            }
            CompositionError::LifecycleInvalidDuration {
                property, source, ..
            } => {
                base["property"] = json!(property);
                base["message"] = json!(source.to_string());
            }
            CompositionError::LifecycleUnknownVerb {
                property, verb, ..
            } => {
                base["property"] = json!(property);
                base["message"] = json!(format!("unknown lifecycle action `{verb}`"));
            }
            CompositionError::LifecycleActionPlacement {
                property, action, ..
            } => {
                base["property"] = json!(property);
                base["message"] = json!(format!("action `{action}` is not valid here"));
            }
            CompositionError::LifecycleRenamedEvent {
                authored, replacement, ..
            } => {
                base["property"] = json!(authored);
                base["message"] = json!(format!("this host names the event `{replacement}`"));
            }
            CompositionError::LifecycleErrNotAvailable {
                property, event, ..
            } => {
                base["property"] = json!(property);
                base["message"] = json!(format!("`err` is not available in the `{event}` event"));
            }
            // The `with`-rooted family projects the deepest representable
            // path as `property`. The message names the failure without
            // echoing an overlay value.
            CompositionError::LifecycleWithNotMapping {
                property,
                path,
                actual,
                ..
            } => {
                base["property"] = json!(with_property_path(property, path));
                base["message"] = json!(format!("`with` must be a mapping, got {actual}"));
            }
            CompositionError::LifecycleWithWholeMapping { property, path, .. } => {
                base["property"] = json!(with_property_path(property, path));
                base["message"] =
                    json!("`with` cannot be supplied as a whole-mapping interpolation");
            }
            CompositionError::LifecycleWithDynamicKey {
                property, path, key, ..
            } => {
                base["property"] = json!(with_property_path(property, path));
                base["message"] = json!(format!("`with` key `{key}` is not a static string"));
            }
            CompositionError::LifecycleWithEvaluationFailed {
                property,
                path,
                target,
                message,
                ..
            } => {
                base["property"] = json!(with_property_path(property, path));
                base["message"] = json!(format!(
                    "could not be resolved for {}: {message}",
                    with_purpose(property, target)
                ));
            }
            CompositionError::LifecycleSetPositionalRemoved { property, path, .. } => {
                base["property"] = json!(format!("{property}.{path}"));
                base["message"] = json!("positional `set` form has been removed");
            }
            CompositionError::LifecycleSetNotMapping {
                property,
                path,
                actual,
                ..
            } => {
                base["property"] = json!(format!("{property}.{path}"));
                base["message"] = json!(format!("`set` must be a mapping, got {actual}"));
            }
            CompositionError::LifecycleSetInvalidKey {
                property,
                path,
                message,
                ..
            } => {
                base["property"] = json!(format!("{property}.{path}"));
                base["message"] = json!(message);
            }
            CompositionError::LifecycleWithUnsupported { property, verb, .. } => {
                base["property"] = json!(property);
                base["message"] = json!(format!(
                    "`with` is only valid on `proxy`, `retry`, and `prep`, not `{verb}`"
                ));
            }
            CompositionError::RemovedGrammar {
                path,
                removed,
                replacement,
                ..
            } => {
                base["property"] = json!(path);
                base["message"] =
                    json!(format!("removed `{removed}` grammar; {replacement}"));
            }
            CompositionError::LifecycleEvaluationError {
                event,
                message,
                property,
                ..
            } => {
                base["property"] = json!(property.as_deref().unwrap_or(event));
                base["message"] = json!(message);
            }
            CompositionError::LifecycleCall(failure) => {
                base["property"] = json!(failure.property);
                base["message"] = json!(self.to_string());
            }
            CompositionError::LifecycleSayConflict(property)
            | CompositionError::LifecycleUnknownEffect(property, _)
            | CompositionError::LifecycleNestedSpanInLiteral { property, .. }
            | CompositionError::LifecycleCallRejected { property, .. }
            // These two cardinality errors carry no dedicated `message` field,
            // so synthesize one from the `#[error]` rendering like the other
            // message-less lifecycle variants above.
            | CompositionError::LifecycleActionOrder { property, .. }
            | CompositionError::LifecycleMultipleLifecycleActions { property, .. } => {
                base["property"] = json!(property);
                base["message"] = json!(self.to_string());
            }
            // Every other variant maps to a code (`composition.failed`,
            // `composition.frontmatter_parse`, …) whose declared keys it cannot
            // populate from extractable instance data; the all-`null` base
            // already satisfies the registry key set.
            _ => {}
        }

        base
    }
}

/// The cause a wrapper speaks for, when the wrapper adds only where the
/// cause failed: a task, a loop pass, a `prep` call, a pre-flight stage, a
/// `$( … )` sequence source.
enum Carried<'a> {
    /// A cause that crossed an erased `Report` boundary as a snapshot.
    Snapshot(&'a DiagnosticSnapshot),
    /// A typed cause the wrapper holds, as the selector would choose it.
    Typed(&'a (dyn Diagnostic + 'static)),
}

impl Carried<'_> {
    fn detail(&self) -> Value {
        match self {
            Carried::Snapshot(snapshot) => snapshot.detail.clone(),
            Carried::Typed(cause) => cause.detail(),
        }
    }
}

/// The registered code, and the cause it comes from, that a wrapper takes
/// as its own identity, so `err.code`, `err.detail`, and the facets are the
/// cause's while the message still names the wrapper's task or pass.
///
/// `None` for every other variant, and for a wrapper with no cause or one
/// whose code is unregistered or the catch-all itself: that wrapper keeps
/// `composition.failed`.
fn carried_identity(err: &CompositionError) -> Option<(&'static str, Carried<'_>)> {
    let carried = match err {
        CompositionError::SequenceTaskPromptLaunch { snapshot: Some(snapshot), .. }
        | CompositionError::LoopIterationFailed { snapshot: Some(snapshot), .. }
        | CompositionError::LifecyclePrepFailed { snapshot: Some(snapshot), .. } => Carried::Snapshot(snapshot),
        CompositionError::LifecycleActionFailed { info, .. } => Carried::Snapshot(info.snapshot.as_deref()?),
        CompositionError::PreFlightShellAuditFailed { source }
        | CompositionError::SequenceTaskTimeoutInvalid { source, .. } => Carried::Typed(effective(source)),
        CompositionError::LoopEvaluationFailed { source, .. } => Carried::Typed(effective(source.as_ref())),
        CompositionError::SequenceShellFailed {
            source: SequenceShellCause::Refused { refusal, .. }, ..
        } => Carried::Typed(refusal.as_ref()),
        _ => return None,
    };
    let code = match &carried {
        Carried::Snapshot(snapshot) => code_spec(&snapshot.code)?.code,
        Carried::Typed(cause) => code_spec(cause.code())?.code,
    };
    (code != "composition.failed").then_some((code, carried))
}

/// The diagnostic the selector chooses for `cause` alone, looking through
/// a transparent wrapper; `cause` itself when it chooses none.
fn effective<E: Diagnostic + 'static>(cause: &E) -> &(dyn Diagnostic + 'static) {
    crate::diagnostics::select_effective_diagnostic(cause)
        .and_then(crate::diagnostics::EffectiveDiagnostic::diagnostic)
        .unwrap_or(cause)
}

/// The diagnostic that speaks for a [`CompositionError::CheckFailed`]'s
/// cause: the one [`select_effective_diagnostic`](crate::diagnostics::select_effective_diagnostic)
/// chooses for the cause alone, so the wrapper reports what the unwrapped
/// failure reported, through a transparent wrapper too.
pub(crate) fn checked_diagnostic(cause: &CompositionError) -> &(dyn Diagnostic + 'static) {
    crate::diagnostics::select_effective_diagnostic(cause)
        .and_then(crate::diagnostics::EffectiveDiagnostic::diagnostic)
        .unwrap_or(cause)
}
