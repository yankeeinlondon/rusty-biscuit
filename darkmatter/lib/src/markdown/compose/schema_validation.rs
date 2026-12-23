//! Schema validation stage for the compose pipeline.
//!
//! This module implements the always-on Schema Validation stage that runs
//! after `--set` / `--state` overrides are applied to frontmatter AND after
//! frontmatter interpolation has resolved `{{ }}` expressions, but BEFORE
//! frontmatter shell expansion runs. Validating after interpolation lets
//! schema-constrained fields derive from templates
//! (e.g. `runtime_agent: '{{ env.AGENT }}'`); validating before shell
//! expansion preserves fail-fast behavior so an invalid schema does not
//! trigger expensive or side-effectful shell commands. When frontmatter
//! shell expansion is enabled, values that depend on shell-expanded inputs
//! have their problems deferred here and judged by the pipeline's post-shell
//! pass of this stage, whether or not trigger schemas are enabled. A caller
//! that re-validates the post-shell frontmatter itself (claudine's
//! `prepare_*_with_schema`) takes over that verdict with
//! `ComposeOptions::with_caller_owned_post_shell_verdict`. When shell
//! expansion is disabled,
//! no later stage re-resolves those values, so every problem is reported
//! here rather than deferred.
//!
//! When the effective frontmatter violates the resolved schema, compose aborts
//! with a styled [`BlockError`] that names the offending property.
//!
//! This stage also MUTATES the stored frontmatter. It inserts each default the
//! schema's default preparation applies, filling a missing or `null` value
//! (the source file is never edited; the inserted paths are recorded as data).
//! It never writes a key the author did not write and no default supplies: a
//! declared but unset property stays absent, and the undeclared-name warning
//! consults the schema's declarations instead of the data. It then converts
//! values to their declared types through the one conversion engine (e.g. the
//! string `"yes"` against a `boolean` field becomes a real JSON bool) via
//! [`coerce_frontmatter_with_pending`] and writes the converted top-level
//! properties back into `markdown.frontmatter_mut()`, so the effective bindings
//! and real types flow to every later stage and into the composed output. A
//! conversion is written back only when the whole document then satisfies the
//! schema; a value that fails anywhere leaves every value as written. Values
//! still composition-pending — holding a `$(...)` shell expression or an
//! unresolved `{{ ... }}` template — are left untouched here; their real type
//! is resolved at post-shell re-validation.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[cfg(test)]
pub(crate) static TRIGGER_DISCOVERY_COUNT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

use crate::markdown::Markdown;
use crate::markdown::compose::ComposeReport;
use crate::markdown::compose::{ComposeOperation, ComposeSource};
use crate::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};
use simplified_schema::{
    CallerFileReferenceProvenance, FileReferenceDiagnostic, JsonPointer,
    ValidationProblem, ValidationProblemCode, ValidationProblemKind,
};
use simplified_schema::coerce::coerce_frontmatter_with_pending;
use crate::markdown::types::{MarkdownError, MarkdownResult};
use super::value_origin::{DataPaths, ExpressionOrigin, FrontmatterProvenance, ValuePathSegment};

/// Which schema problems a pass of this stage may defer as pending
/// composition, decided by whether a later stage resolves the value.
#[derive(Debug, Clone, Copy)]
pub(crate) enum PendingDeferral<'a> {
    /// The pass before frontmatter shell expansion. A whole-value `$( … )`
    /// key is expanded later, a `{{ … }}` template left unresolved is
    /// rendered by interpolation pass 2, and a `provisional` key was resolved
    /// from a command's unexpanded text and is resolved again from its
    /// output. `$( … )` text anywhere else is never expanded, so it is judged
    /// as written.
    BeforeShell {
        provenance: &'a FrontmatterProvenance,
        provisional: &'a HashSet<String>,
    },
    /// The post-shell pass when the caller owns that verdict: problems on any
    /// value still holding `$( … )` or `{{ … }}` text are left to the caller.
    CallerOwned,
    /// The post-shell pass compose owns: no later stage resolves frontmatter,
    /// so every problem is final.
    Final,
}

impl PendingDeferral<'_> {
    /// Whether every problem on top-level `key`, holding `value`, waits for a
    /// later stage.
    ///
    /// Key-level: it governs which keys conversion and normalization leave
    /// unwritten, where a key holding a template anywhere must keep its
    /// literal form for the stage that renders it. Problem reporting uses the
    /// path-precise [`Self::defers_problem`].
    fn defers(&self, key: &str, value: Option<&serde_json::Value>, data: &DataPaths) -> bool {
        match self {
            Self::BeforeShell { provenance, provisional } => {
                provisional.contains(key)
                    || provenance.is_authored_shell_candidate(key)
                    || value.is_some_and(|value| {
                        let authored =
                            data.authored_view(&mut vec![ValuePathSegment::Key(key.to_string())], value);
                        holds_template_syntax(&authored)
                    })
            }
            Self::CallerOwned => value_pending_composition(key, value, data),
            Self::Final => false,
        }
    }

    /// Whether the problem at JSON `pointer` waits for a later stage.
    ///
    /// A wholly later-resolved key (`provisional`, an authored shell
    /// candidate) defers every problem beneath it. Otherwise only the authored
    /// value at the problem's own path is consulted (the nearest existing
    /// ancestor when the pointer names an absent node): rendering a template
    /// changes only the value at its own path, so it can resolve a problem
    /// there or on an ancestor, never one on a literal sibling. A pointer
    /// naming no top-level key, or an absent one, is never deferred.
    fn defers_problem(
        &self,
        problem: &simplified_schema::ValidationProblem,
        deferred: &[String],
        frontmatter: &indexmap::IndexMap<String, serde_json::Value>,
        data: &DataPaths,
    ) -> bool {
        let Some((key, path, node)) = authored_node_at(&problem.path, frontmatter) else {
            return false;
        };
        let node_pointer = path_pointer(&path);
        let awaits = |holds: &dyn Fn(&str) -> bool| {
            let view = data.authored_view(&mut path.clone(), node);
            crate::markdown::schemas::awaits_rendering(problem, &view, &node_pointer, deferred, holds)
        };
        match self {
            Self::BeforeShell { provenance, provisional } => {
                provisional.contains(&key)
                    || provenance.is_authored_shell_candidate(&key)
                    || awaits(&|text: &str| text.contains("{{") && crate::markdown::literal_token::holds_pending_syntax(text))
            }
            Self::CallerOwned => awaits(&crate::markdown::literal_token::holds_pending_syntax),
            Self::Final => false,
        }
    }

    /// Top-level keys of `markdown` whose value waits for a later stage, beyond
    /// those [`build_validation_instance`] finds by their text.
    fn later_resolved_keys(&self, markdown: &Markdown, data: &DataPaths) -> Vec<String> {
        markdown
            .frontmatter()
            .as_map()
            .iter()
            .filter(|(key, value)| self.defers(key, Some(value), data))
            .map(|(key, _)| key.clone())
            .collect()
    }
}

/// Single-pass convenience wrapper used by this module's tests.
#[cfg(test)]
pub(crate) fn run(markdown: &mut Markdown, options: &crate::markdown::compose::ComposeRequest) -> MarkdownResult<()> {
    let mut trigger_registry = None;
    let mut prepared = prepare_schemas(markdown, options, &mut trigger_registry)?;
    let data = DataPaths::default();
    let projection = prepare_caller_projection(markdown, options, &prepared, &data)?;
    projection.install(markdown);
    prepared.adopt_supplied_values(&projection);
    let consumer = source_path(markdown, options);
    let mut report = ComposeReport::new();
    let provenance = FrontmatterProvenance::all_authored(markdown.frontmatter());
    let provisional = HashSet::new();
    run_with_registry(
        markdown,
        options,
        &prepared,
        &projection,
        &data,
        PendingDeferral::BeforeShell { provenance: &provenance, provisional: &provisional },
        provenance.expression_origins(),
        &consumer,
        &mut report,
        &mut Vec::new(),
        &mut Default::default(),
    )
    .map(drop)
}

/// Request-owned schema state assembled once before frontmatter interpolation.
pub(crate) struct PreparedSchemas {
    schemas: Option<DarkmatterSchemas>,
    /// [`Self::isolated_keys_for`], taken once.
    isolated_keys: std::sync::OnceLock<std::sync::Arc<std::collections::BTreeSet<String>>>,
}

/// The effective schema composing `markdown` under `request` validates
/// against: the same document `$schema`, baseline, and trigger layers the
/// pipeline assembles. `None` when no layer applies or the schema cannot be
/// resolved; composition reports that failure itself.
///
/// A host checks its own lifecycle syntax against this before a run starts
/// ([`crate::lifecycle::reject_incompatible_calls`]).
///
/// ## Returns
///
/// The schema, and the warnings for the schema triggers discovery skipped
/// as invalid (`dm.schema.invalid_trigger`), as composition reports them,
/// so a host that stops before composing can still deliver them.
///
/// ## Errors
///
/// A schema configuration composition itself would refuse.
pub fn effective_schema_for(
    markdown: &Markdown,
    request: &crate::markdown::compose::ComposeRequest,
) -> MarkdownResult<(Option<crate::markdown::schemas::EffectiveSchema>, Vec<super::ComposeWarning>)> {
    // Rooted as composition roots the document, so the host judges against
    // the schema composition will use.
    let rooted_markdown = request.admitted_document(markdown);
    let markdown = rooted_markdown.as_ref();
    let rooted_request = request.rooted_at(markdown);
    let request = rooted_request.as_ref();
    let mut trigger_registry = None;
    let prepared = prepare_schemas(markdown, request, &mut trigger_registry)?;
    let consumer = source_path(markdown, request);
    let warnings = prepared
        .discovery_findings()
        .iter()
        .map(|finding| super::ComposeWarning::from_invalid_trigger(finding, consumer.clone()))
        .collect();
    Ok((prepared.effective_for(markdown), warnings))
}

impl PreparedSchemas {
    /// Judges the data defaults `options` installed after these schemas were
    /// prepared ([`ComposeOptions::with_data_defaults`](crate::markdown::compose::ComposeOptions::with_data_defaults))
    /// from the contexts that authored them, as every other caller value is.
    pub(crate) fn adopt_data_defaults(&mut self, options: &crate::markdown::compose::ComposeRequest) {
        if options.data_default_winners.is_empty() && options.inherited_leaves.is_empty() {
            return;
        }
        if let Some(schemas) = self.schemas.take() {
            self.schemas = Some(schemas.with_caller_input_records(&caller_input_records(options)));
        }
    }

    /// Judges the file values `projection` installed below a top-level property
    /// from the contexts that authored them, in every later validation.
    pub(crate) fn adopt_supplied_values(&mut self, projection: &CallerProjection) {
        if projection.supplied.is_empty() {
            return;
        }
        if let Some(schemas) = self.schemas.take() {
            let origins = schemas.caller_origins().clone().with_supplied_occurrences(projection.supplied.iter().cloned());
            self.schemas = Some(schemas.with_caller_origins(origins));
        }
    }

    /// The schema templates `markdown`'s effective schema would resolve
    /// ([`DarkmatterSchemas::pending_templates_for`]); empty without schemas.
    pub(crate) fn pending_templates_for(&self, markdown: &Markdown) -> Vec<crate::markdown::schemas::PendingTemplate> {
        self.schemas.as_ref().map_or_else(Vec::new, |schemas| schemas.pending_templates_for(markdown))
    }

    /// The keys a child of `markdown` never inherits implicitly: its
    /// effective schema's isolated keys
    /// ([`DarkmatterSchemas::isolated_keys_for`]) and always Darkmatter's
    /// baseline ones, even when the request does not validate against the
    /// baseline or the document's schema cannot be resolved.
    ///
    /// Taken once per document, at the first call: callers ask after the
    /// document's frontmatter is settled (its effective state is built), and
    /// every child the document nests reads the same set.
    ///
    /// [`DarkmatterSchemas::isolated_keys_for`]: crate::markdown::schemas::DarkmatterSchemas::isolated_keys_for
    pub(crate) fn isolated_keys_for(&self, markdown: &Markdown) -> std::sync::Arc<std::collections::BTreeSet<String>> {
        std::sync::Arc::clone(self.isolated_keys.get_or_init(|| self.compute_isolated_keys(markdown)))
    }

    fn compute_isolated_keys(&self, markdown: &Markdown) -> std::sync::Arc<std::collections::BTreeSet<String>> {
        isolated_keys_with_baseline(self.schemas.as_ref(), markdown)
    }

    /// [`Self::isolated_keys_for`] as the lists `markdown`'s expressions read
    /// see them: the set already taken, else one computed from the document
    /// as it is now when a list first asks, so a document that reads no list
    /// resolves nothing for it.
    pub(crate) fn list_isolated_keys(&self, markdown: &Markdown) -> crate::markdown::lists::IsolatedKeys {
        use crate::markdown::lists::IsolatedKeys;
        if let Some(keys) = self.isolated_keys.get() {
            return IsolatedKeys::known(std::sync::Arc::clone(keys));
        }
        let Some(schemas) = self.schemas.clone() else {
            return IsolatedKeys::known(std::sync::Arc::clone(crate::markdown::schemas::darkmatter_baseline_isolated_keys()));
        };
        let markdown = markdown.clone();
        IsolatedKeys::deferred(move || isolated_keys_with_baseline(Some(&schemas), &markdown))
    }
}

/// `schemas`' isolated keys for `markdown` joined with Darkmatter's baseline
/// ones (the baseline's alone without `schemas`).
fn isolated_keys_with_baseline(
    schemas: Option<&DarkmatterSchemas>,
    markdown: &Markdown,
) -> std::sync::Arc<std::collections::BTreeSet<String>> {
    let baseline = crate::markdown::schemas::darkmatter_baseline_isolated_keys();
    let Some(schemas) = schemas else {
        return std::sync::Arc::clone(baseline);
    };
    let keys = schemas.isolated_keys_for(markdown);
    if baseline.is_subset(&keys) {
        return keys;
    }
    let mut union = keys.as_ref().clone();
    union.extend(baseline.iter().cloned());
    std::sync::Arc::new(union)
}

impl PreparedSchemas {
    /// The schema triggers discovery skipped as invalid, in discovery order;
    /// empty when discovery did not run.
    pub(crate) fn discovery_findings(&self) -> &[simplified_schema::triggers::InvalidTriggerFinding] {
        self.schemas.as_ref().map_or(&[], DarkmatterSchemas::discovery_findings)
    }

    /// The effective schema for `markdown` in its current state: document
    /// `$schema`, baseline, and matched triggers. `None` when there is none or
    /// it cannot be resolved; the validation stage owns reporting that.
    pub(crate) fn effective_for(
        &self,
        markdown: &Markdown,
    ) -> Option<crate::markdown::schemas::EffectiveSchema> {
        self.schemas
            .as_ref()
            .and_then(|schemas| schemas.effective_for(markdown).ok().flatten())
    }

    /// The schema expression sites of `markdown` are typed by: its effective
    /// schema, or, while a layer holds unresolved slots, its document
    /// template ([`DarkmatterSchemas::site_schema_for`]). An error is
    /// [`SiteSchema::Effective`]`(None)`, as [`Self::effective_for`] gives
    /// `None`; the validation stage owns reporting it.
    ///
    /// [`DarkmatterSchemas::site_schema_for`]: crate::markdown::schemas::DarkmatterSchemas::site_schema_for
    /// [`SiteSchema::Effective`]: crate::markdown::schemas::SiteSchema::Effective
    pub(crate) fn site_schema_for(&self, markdown: &Markdown) -> crate::markdown::schemas::SiteSchema {
        self.schemas
            .as_ref()
            .and_then(|schemas| schemas.site_schema_for(markdown).ok())
            .unwrap_or(crate::markdown::schemas::SiteSchema::Effective(None))
    }
}

/// Caller-file values projected from the captured launch context.
#[derive(Default)]
pub(crate) struct CallerProjection {
    /// Each whole-key caller file value as the selected path's native text:
    /// what validation judges, so a file check reads the entry the caller's
    /// reference selected wherever the document lives.
    native: serde_json::Map<String, serde_json::Value>,
    /// The same values as the run shows them: each file's spelling.
    spelled: serde_json::Map<String, serde_json::Value>,
    modes: HashMap<String, CallerFileMode>,
    classified: HashSet<String>,
    /// The files bound to the projected leaves, keyed from the frontmatter root.
    files: crate::markdown::compose::FileValueBindings,
    /// File values supplied below a top-level property, as native paths. Each is
    /// written over the value at its own path, so what is authored beside it stays.
    nested_native: Vec<(Vec<ValuePathSegment>, serde_json::Value)>,
    /// [`Self::nested_native`] as the run shows them.
    nested_spelled: Vec<(Vec<ValuePathSegment>, serde_json::Value)>,
    /// The occurrence (JSON pointer) of each projected `nested_native` value and
    /// the context that authored it: a validator judges that value, and only
    /// that one, in that context.
    supplied: Vec<(String, biscuit_file::FileResolutionContext)>,
    /// Why a caller's file value had no projection when no union arm applied. The
    /// value was never projected, so the final verdict would judge it from the
    /// document; a verdict accepting it there must not stand.
    unprojected: Option<Box<ValidationProblem>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CallerFileMode {
    Eager,
    Lazy,
}

impl CallerProjection {
    /// Writes each projected value's spelling into `markdown`.
    pub(crate) fn install(&self, markdown: &mut Markdown) {
        let frontmatter = markdown.frontmatter_mut().as_map_mut();
        for (key, value) in &self.spelled {
            frontmatter.insert(key.clone(), value.clone());
        }
        self.install_nested(markdown);
    }

    fn install_nested(&self, markdown: &mut Markdown) {
        install_below(markdown, &self.nested_spelled);
    }

    /// `markdown` with each projected value as its selected path's native
    /// text, for a validator: a file check and a `match()` judge the entry the
    /// caller's reference selected. `None` when nothing was projected.
    fn operand_view(&self, markdown: &Markdown) -> Option<Markdown> {
        if self.native == self.spelled && self.nested_native == self.nested_spelled {
            return None;
        }
        let mut view = markdown.clone();
        let frontmatter = view.frontmatter_mut().as_map_mut();
        for (key, value) in &self.native {
            if frontmatter.get(key) == self.spelled.get(key) {
                frontmatter.insert(key.clone(), value.clone());
            }
        }
        install_below(&mut view, &self.nested_native);
        Some(view)
    }

    /// `value`, converted from [`Self::operand_view`] for top-level `key`,
    /// with each projected file shown in its spelling again.
    fn respell(&self, key: &str, mut value: serde_json::Value) -> serde_json::Value {
        if let (Some(native), Some(spelled)) = (self.native.get(key), self.spelled.get(key))
            && *native == value
        {
            return spelled.clone();
        }
        for ((path, native), (_, spelled)) in self.nested_native.iter().zip(&self.nested_spelled) {
            let [ValuePathSegment::Key(top), below @ ..] = path.as_slice() else {
                continue;
            };
            if top == key
                && let Some(slot) = slot_below(&mut value, below)
                && *slot == *native
            {
                *slot = spelled.clone();
            }
        }
        value
    }

    /// Binds the projected files on `options`, for every lookup of the
    /// document's values built from it.
    pub(crate) fn install_files(&self, options: &mut crate::markdown::compose::ComposeRequest) {
        options.file_values = self.files.clone();
    }

    /// Replaces every native value with the text the run shows for its file
    /// (`spell`), and records the binding of each leaf. `supplier` names who
    /// supplied the top-level property.
    fn spell(
        &mut self,
        mut spell: impl FnMut(&crate::markdown::compose::FileValue) -> Result<String, CallerProjectionFailure>,
        supplier: impl Fn(&str) -> Option<crate::markdown::compose::Supplier>,
        resolved: Vec<(Vec<ValuePathSegment>, ResolvedCallerFileValue)>,
    ) -> Result<(), CallerProjectionFailure> {
        for (path, value) in resolved {
            let mut spelled = value.native.clone();
            let key = match path.first() {
                Some(ValuePathSegment::Key(key)) => key.clone(),
                _ => continue,
            };
            for (below, file) in value.files.iter() {
                let file = crate::markdown::compose::FileValue::new(
                    file.target().clone(),
                    file.context().clone(),
                    file.property().to_vec(),
                    supplier(&key),
                    file.mode(),
                );
                let text = spell(&file)?;
                if let Some(slot) = slot_below(&mut spelled, below) {
                    *slot = serde_json::Value::String(text);
                }
                self.files.insert(path.iter().cloned().chain(below.iter().cloned()).collect(), file);
            }
            if path.len() == 1 {
                self.native.insert(key.clone(), value.native);
                self.spelled.insert(key, spelled);
            } else {
                self.nested_native.push((path.clone(), value.native));
                self.nested_spelled.push((path, spelled));
            }
        }
        Ok(())
    }
}

/// Writes each value over the one at its path below a top-level property.
fn install_below(markdown: &mut Markdown, values: &[(Vec<ValuePathSegment>, serde_json::Value)]) {
    for (path, value) in values {
        let [ValuePathSegment::Key(key), below @ ..] = path.as_slice() else {
            continue;
        };
        let parent = markdown.frontmatter_mut().as_map_mut().get_mut(key);
        if let Some(slot) = parent.and_then(|parent| slot_below(parent, below)) {
            *slot = value.clone();
        }
    }
}

/// The value `steps` below `value`, if the path exists.
fn slot_below<'v>(value: &'v mut serde_json::Value, steps: &[ValuePathSegment]) -> Option<&'v mut serde_json::Value> {
    steps.iter().try_fold(value, |parent, step| match step {
        ValuePathSegment::Key(key) => parent.get_mut(key),
        ValuePathSegment::Index(index) => parent.get_mut(index),
    })
}

/// The lifecycle's refusal of a call `markdown`'s `md` events write, which
/// the schema stage reports in place of its own verdict.
///
/// The schema's string arm refuses such a call as a `parameters/*` problem,
/// but the lifecycle classifies it under its registered code at the operand
/// (or the point where a missing one belongs): the parser for a call's shape
/// or operand count, the call check, which `md compose` runs on its root
/// before composing, for an operand's type. This stage is the only judge of
/// a transcluded child's events, and of every document a library caller
/// composes, so preferring the lifecycle here gives root, child, and
/// library caller the same diagnostic. `None` when the document writes no
/// event, its stacks fail for another reason (the schema verdict stands),
/// or nothing is refused.
fn rejected_lifecycle_call(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    path: &Path,
    schema: Option<&EffectiveSchema>,
) -> Option<MarkdownError> {
    let host = options.selected_host().map(|profile| profile.lifecycle().registry().as_ref());
    let refused = lifecycle_call_refusal(markdown, path, host, schema)?;
    let diagnostic = classified_call_record(&refused, path, markdown)?;
    Some(MarkdownError::LifecycleCall { error: Box::new(refused), diagnostic: Box::new(diagnostic) })
}

/// The classified record of `refused`, a refusal [`lifecycle_call_refusals`]
/// returned for `markdown` loaded from `path`: the call check's own located
/// record, or the parser's refusal located at its call's site in the loaded
/// text. `None` for any other error.
pub(crate) fn classified_call_record(
    refused: &crate::lifecycle::error::LifecycleError,
    path: &Path,
    markdown: &Markdown,
) -> Option<crate::markdown::compose::expression::Diagnostic> {
    use crate::lifecycle::error::LifecycleError;
    use crate::markdown::compose::report_diagnostics::{WithAuthoredSource, error_diagnostics};
    let records = match refused {
        // A nested call's record is classified as any rejected call is.
        LifecycleError::LifecycleCallRejected { .. } => error_diagnostics(refused),
        LifecycleError::Call(failure) => {
            error_diagnostics(&WithAuthoredSource::new(LifecycleError::Call(failure.clone()), path, markdown))
        }
        _ => return None,
    };
    // A rejection's earlier call warnings precede it.
    records.into_iter().rev().find(|record| record.event.occurrence().is_some())
}

/// The lifecycle refusal of a call scalar in `markdown`'s `md` events, as
/// the lifecycle itself classifies it: the parser's
/// [`LifecycleError::Call`](crate::lifecycle::error::LifecycleError::Call)
/// (a call of the wrong shape or operand count), or the passive call check's
/// [`LifecycleError::LifecycleCallRejected`](crate::lifecycle::error::LifecycleError::LifecycleCallRejected)
/// (an operand of the wrong type, at any depth). The first of
/// [`lifecycle_call_refusals`], which is the one judge both the compose
/// schema stage and [`DarkmatterSchemas::lifecycle_call_refusals`] read, so
/// they cannot disagree.
///
/// `host` is the registry of the registered host the document is analyzed
/// as, whose shared events are the ones `md` reads; `None` for `md`'s own
/// document. `None` when the document writes no event, its stacks fail for
/// another reason, or no call is refused.
pub(crate) fn lifecycle_call_refusal(
    markdown: &Markdown,
    path: &Path,
    host: Option<&crate::lifecycle::registry::EventRegistry>,
    schema: Option<&EffectiveSchema>,
) -> Option<crate::lifecycle::error::LifecycleError> {
    let (frontmatter, parsed) = parsed_events(markdown, path, host)?;
    match parsed {
        Err(refused) => Some(refused),
        Ok(config) => crate::lifecycle::reject_incompatible_calls(
            &frontmatter,
            &config,
            path,
            markdown.loaded_text(),
            crate::lifecycle::md_host::registry(),
            schema,
        )
        .err()
        .filter(|rejected| matches!(rejected, crate::lifecycle::error::LifecycleError::LifecycleCallRejected { .. })),
    }
}

/// Every lifecycle call scalar `markdown`'s `md` events refuse, each as the
/// lifecycle classifies it (see [`lifecycle_call_refusal`], which is the
/// first of these): one checker rejection per refused scalar, in event
/// order and then authored order.
///
/// The parser stops at the first call it refuses in a stack. When the
/// document's events do not parse because of a refused call, each event is
/// parsed on its own: an event whose stack holds a parser-refused call
/// contributes that first call only, and every other event its checker
/// rejections. Events are then taken in the `md` host's authored-key order.
pub(crate) fn lifecycle_call_refusals(
    markdown: &Markdown,
    path: &Path,
    host: Option<&crate::lifecycle::registry::EventRegistry>,
    schema: Option<&EffectiveSchema>,
) -> Vec<crate::lifecycle::error::LifecycleError> {
    use crate::lifecycle::{error::LifecycleError, md_host};
    let Some((frontmatter, parsed)) = parsed_events(markdown, path, host) else { return Vec::new() };
    let checked = |frontmatter: &serde_json::Value, config: &crate::lifecycle::LifecycleConfig| {
        crate::lifecycle::every_rejected_call(frontmatter, config, path, markdown.loaded_text(), md_host::registry(), schema)
    };
    match parsed {
        Ok(config) => checked(&frontmatter, &config),
        Err(_) => {
            let Some(events) = frontmatter.as_object() else { return Vec::new() };
            md_host::registry()
                .authored_event_keys()
                .iter()
                .filter_map(|key| Some(serde_json::json!({ *key: events.get(*key)? })))
                .flat_map(|event| match md_host::parse_lifecycle(&event, path, Some(markdown.frontmatter())) {
                    Ok(config) => checked(&event, &config),
                    Err(refused @ LifecycleError::Call(_)) => vec![refused],
                    Err(_) => Vec::new(),
                })
                .collect()
        }
    }
}

/// `markdown`'s `md` events (projected to the ones a registered `host`
/// shares) and their parse: `Err` only for a refused call scalar. `None`
/// when the document writes no event or its stacks fail for another reason.
fn parsed_events(
    markdown: &Markdown,
    path: &Path,
    host: Option<&crate::lifecycle::registry::EventRegistry>,
) -> Option<(serde_json::Value, Result<crate::lifecycle::LifecycleConfig, crate::lifecycle::error::LifecycleError>)> {
    use crate::lifecycle::{error::LifecycleError, md_host};
    let frontmatter = serde_json::Value::Object(
        markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
    );
    // A registered host's document runs only the events it shares with `md`,
    // as `md compose` reads them at the root.
    let frontmatter = match host {
        Some(registry) => md_host::execution_projection(&frontmatter, registry),
        None => frontmatter,
    };
    if !md_host::authors_lifecycle(&frontmatter) {
        return None;
    }
    match md_host::parse_lifecycle(&frontmatter, path, Some(markdown.frontmatter())) {
        Ok(config) => Some((frontmatter, Ok(config))),
        Err(refused @ LifecycleError::Call(_)) => Some((frontmatter, Err(refused))),
        Err(_) => None,
    }
}

/// The schema roots (trigger discovery and bare-name lookup) are searched only
/// for a source whose own context is inside a repository. An enclosing
/// request's repository never extends to a child or link target opened
/// outside it (a note opened through `~`): eligibility, like the roots
/// themselves, belongs to each source document.
fn searches_schema_roots(source_context: &biscuit_file::FileResolutionContext) -> bool {
    source_context.repository_root().is_some()
}

pub(crate) fn prepare_schemas(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    trigger_registry: &mut Option<simplified_schema::triggers::TriggerRegistry>,
) -> MarkdownResult<PreparedSchemas> {
    let has_document_schema = markdown.frontmatter().as_map().contains_key("$schema");
    if !has_document_schema && options.baseline_schema.is_none() && !options.trigger_schemas {
        return Ok(PreparedSchemas { schemas: None, isolated_keys: std::sync::OnceLock::new() });
    }

    let path = source_path(markdown, options);
    let description = markdown
        .frontmatter()
        .as_map()
        .get("description")
        .and_then(|value| value.as_str().map(Box::from));
    let prepare_error = |summary: String, source| MarkdownError::SchemaValidationFailed {
        path: path.clone(),
        problems: Vec::new(),
        summary,
        description: description.clone(),
        source: Some(Box::new(source)),
        expression_origins: Default::default(),
    };

    // The source's own context: a child opened through `~`, or a source
    // outside the request's tree, resolves its `file` values in the tree it
    // was opened in, as its transclusions do.
    let source_context = options.source_file_resolution_context();
    let searches_roots = searches_schema_roots(&source_context);
    let mut schemas = DarkmatterSchemas::new(source_context);
    if let Some(fallback) = options.file_ref_fallback_dir.clone() {
        schemas = schemas.with_file_ref_fallback_dir(fallback);
    }
    schemas = schemas.with_caller_input_records(&caller_input_records(options));
    // A pass that defers what only composition can judge (a reference check,
    // a pre-flight discovery walk) reads nothing a slot names: it uses only a
    // snapshot an earlier pass pinned.
    if let Some(session) = &options.slot_session {
        schemas = schemas
            .with_slot_session(std::sync::Arc::clone(session))
            .with_slot_pins_only(options.defer_shell_pending_schema_problems);
    }
    if options.baseline_is_darkmatter_default {
        schemas = schemas.with_darkmatter_baseline_json_schema().map_err(|err| {
            prepare_error(format!("schema could not be prepared: {err}"), err)
        })?;
    } else if let Some(baseline) = &options.baseline_schema {
        schemas = schemas.with_baseline_and_definitions(baseline, &options.baseline_definitions).map_err(|err| {
            prepare_error(format!("schema could not be prepared: {err}"), err)
        })?;
    }
    if options.trigger_schemas
        && let Some(ComposeSource::File(_)) = markdown.source()
        && searches_roots
    {
        schemas = if let Some(registry) = trigger_registry.take() {
            schemas.with_trigger_registry(registry)
        } else {
            #[cfg(test)]
            TRIGGER_DISCOVERY_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            schemas
                .with_trigger_discovery()
                .map_err(|err| {
                    prepare_error(format!("trigger schemas could not be prepared: {err}"), err)
                })?
        };
        if let Some(registry) = schemas.trigger_registry() {
            *trigger_registry = Some(registry.clone());
        }
    }
    // Bare-name lookup in the schema roots does not depend on triggers: a
    // request without them (the standalone reference and graph commands,
    // `--disable schema-triggers`) still resolves the `$schema` and
    // `Name@file` imports the document names.
    if schemas.trigger_registry().is_none()
        && let Some(ComposeSource::File(_)) = markdown.source()
        && searches_roots
    {
        schemas = schemas
            .with_schema_root_lookup()
            .map_err(|err| prepare_error(format!("schema could not be prepared: {err}"), err))?;
    }
    // Registration is its own trigger source, judged in the source's own
    // context; `--disable schema-triggers` turns it off with root trigger
    // discovery (bare-name lookup stays), and a
    // caller's own host options are never replaced.
    if options.trigger_schemas
        && let Some(hosts) = options.applied_registered_hosts()
    {
        schemas = schemas.with_registered_hosts(std::sync::Arc::clone(hosts));
    }

    Ok(PreparedSchemas {
        schemas: Some(schemas),
        isolated_keys: std::sync::OnceLock::new(),
    })
}

/// Runs schema validation against the document's effective frontmatter,
/// materializing eligible optional bindings, coercing schema-recognized scalar
/// values to their declared types, and writing the effective values back into
/// the document's frontmatter.
///
/// 1. Checks whether document `$schema`, `ComposeOptions::baseline_schema`, or
///    trigger schemas are in play; if none, returns `Ok(())` without
///    constructing a validator.
/// 2. Builds `DarkmatterSchemas::new(context)` over the request's context plus
///    the baseline: the process-cached
///    compiled JSON Schema when the baseline is the Darkmatter default (F9),
///    else `.with_baseline(...)` for a caller-supplied `SchemaRoot`.
/// 3. Resolves the effective schema once.
/// 4. Inserts every default the schema's default preparation still applies
///    ([`EffectiveSchema::applied_defaults`]; most were filled before their
///    readers by [`DocumentFiles`](super::document_files::DocumentFiles))
///    into the frontmatter
///    (never into the source file, never into a composition-pending or
///    caller-owned key), so conversion, every later stage, and the composed
///    output see it.
/// 5. Converts the frontmatter against that schema via
///    [`coerce_frontmatter_with_pending`] and writes converted top-level
///    properties back into `markdown.frontmatter_mut()` (skipping any value
///    still composition-pending — a `$(...)` shell expression or an unresolved
///    `{{ ... }}` template). The pending-key set is passed through so a
///    conversion is committed when its only residual problems are
///    composition-pending keys, letting resolved siblings still convert and
///    write back.
/// 6. Validates the coerced frontmatter through the held [`EffectiveSchema`]
///    (F5); with active triggers, re-resolves via `schemas.validate` because
///    trigger matching depends on the coerced values. A default the verdict
///    still reports (a trigger the inserted values newly match can require
///    more) is inserted and the completed frontmatter judged again.
/// 7. Converts schema-preparation `SchemaError` into
///    `MarkdownError::SchemaValidationFailed`, preserving the original error
///    on the variant's `source` field for `Error::source()` recovery.
/// 8. Projects typed schema advisories into the root compose report, then
///    converts an invalid validation report into the same error variant. On
///    success, returns `Ok(())`.
///
/// `prepared` owns the schema assembly and trigger registry discovered before
/// frontmatter interpolation. `projection` owns launch-resolved caller values;
/// this stage verifies their selected file mode is still stable before it
/// mutates frontmatter for validation.
///
/// Returns the paths of the defaults it inserted, which the caller records
/// as data: a schema default is never scanned for `{{ … }}` or `$( … )`.
/// Each is also pushed onto `filled`, which holds every default this
/// document's composition has inserted so far, an earlier pass's included:
/// the verdict reads it to tell a filled lifecycle flag from an authored one
/// ([`authored_view`]), and since the frontmatter holds the defaults from
/// then on, a later verdict's problem with one of them is attributed to its
/// schema default through it, never to an authored position.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_with_registry(
    markdown: &mut Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    prepared: &PreparedSchemas,
    projection: &CallerProjection,
    data: &DataPaths,
    deferral: PendingDeferral<'_>,
    origins: &HashMap<String, ExpressionOrigin>,
    consumer: &Path,
    compose_report: &mut ComposeReport,
    filled: &mut Vec<FilledDefault>,
    files: &mut crate::markdown::compose::FileValueBindings,
) -> MarkdownResult<Vec<Vec<ValuePathSegment>>> {
    let mut inserted = Vec::new();
    let Some(schemas) = prepared.schemas.as_ref() else {
        return Ok(inserted);
    };

    let path = source_path(markdown, options);
    let description = markdown
        .frontmatter()
        .as_map()
        .get("description")
        .and_then(|v| v.as_str().map(Box::from));

    // Build the effective schema once; the same instance is reused for the
    // eager-`file` rewrite pass after validation accepts the instance.
    // `effective_for` returns an owned schema (no borrow of `markdown`), so it
    // can outlive the frontmatter mutations below.
    let effective = match schemas.effective_for(markdown) {
        Ok(effective) => effective,
        // A schema that cannot even be prepared is still not this pass's verdict
        // to report when the caller deferred it; coercion simply has nothing to
        // work from.
        Err(_) if options.defer_schema_verdict => return Ok(inserted),
        Err(err) if defers_template(&err, options) => return Ok(inserted),
        Err(err) => {
            return Err(MarkdownError::SchemaValidationFailed {
                path: path.clone(),
                problems: Vec::new(),
                summary: format!("schema could not be prepared: {err}"),
                description: description.clone(),
                source: Some(Box::new(err)),
                expression_origins: Default::default(),
            });
        }
    };

    ensure_projection_stable(effective.as_ref(), markdown, options, projection, data)?;

    if let Some(effective) = effective.as_ref() {
        // Convert values to their declared types and write the converted
        // top-level properties back, so real types flow to every later stage
        // and into the composed output.
        // Conversion picks arms (a `match()`, a file check) by the entry a
        // projected value selected, so it reads the operand view.
        let instance_of = |markdown: &Markdown| {
            let operands = operand_view(markdown, projection, files);
            let (instance, pending) = build_validation_instance(operands.view.as_ref().unwrap_or(markdown), options, data);
            (instance, pending, operands.bound)
        };
        let (mut instance, mut composition_pending, mut bound) = instance_of(markdown);
        composition_pending.extend(deferral.later_resolved_keys(markdown, data));
        // Defaults go in before conversion: conversion commits only a value
        // the whole schema accepts, which an absent required property would
        // prevent. A default the engine refuses is not reported here; the
        // verdict reports it as a problem at the schema default.
        if let Ok(defaults) = effective.applied_defaults(&instance)
            && insert_defaults(markdown, &defaults, &composition_pending, options, &mut inserted, filled)
        {
            (instance, _, bound) = instance_of(markdown);
        }
        // A bound leaf picks its arm as the verdict judges it: from the
        // context its file was selected in.
        let judged = (!bound.is_empty()).then(|| effective.clone().with_supplied_occurrences(bound));
        let effective = judged.as_ref().unwrap_or(effective);
        let outcome = if prompt_launch(options) {
            effective.coerce_prompt_launch(&instance, &document_keys(markdown), &composition_pending)
        } else {
            effective.coerce_frontmatter_with_pending(&instance, &composition_pending)
        };
        if outcome.changed
            && let serde_json::Value::Object(coerced) = outcome.value
        {
            let fm_map = markdown.frontmatter_mut().as_map_mut();
            for (key, value) in coerced {
                // A value still holding `$(...)` or an unresolved `{{ ... }}`
                // template is resolved (and coerced) later at post-shell
                // re-validation; writing back here would clobber the literal
                // form shell expansion and template re-evaluation must consume.
                if composition_pending.contains(&key) {
                    continue;
                }
                let value = respell_bound(options, files, &key, projection.respell(&key, value));
                fm_map.insert(key, value);
            }
        }
    }

    // Conversion above runs in every pass; the verdict does not. A pass that does not
    // own the verdict stops here, before a validator is even built: a schema
    // that cannot be *prepared* is likewise not this pass's failure to report.
    if options.defer_schema_verdict {
        return Ok(inserted);
    }

    // A launch-preparing caller judges the instance at its runtime phase so a
    // required-but-not-eager property may still be absent; every other caller
    // keeps the unphased authoring verdict. An agent prompt's launch also
    // treats the document's own placeholders as absent.
    let judge = |schemas: &DarkmatterSchemas, markdown: &Markdown, filled: &[FilledDefault]| {
        verdict_view(schemas, markdown, projection, files, filled, |schemas, markdown| {
            let authored = authored_view(markdown, options, filled);
            if prompt_launch(options) {
                schemas
                    .validate_prompt_launch_with_authored(markdown, &authored, &document_keys(markdown))
                    .map(|(report, _)| report)
            } else {
                schemas.validate_with_authored(markdown, options.schema_phase, &authored)
            }
        })
            .map_err(|err| MarkdownError::SchemaValidationFailed {
                path: path.clone(),
                problems: Vec::new(),
                summary: format!("schema could not be prepared: {err}"),
                description: description.clone(),
                source: Some(Box::new(err)),
                expression_origins: Default::default(),
            })
    };
    let mut report = judge(schemas, markdown, filled)?;
    // The verdict re-matches triggers on the completed frontmatter; one the
    // inserted values newly match can require further defaults. Each round
    // only fills absent paths, so this ends.
    while !report.defaults.is_empty() {
        let composition_pending = composition_pending_keys(markdown, options, data, deferral);
        if !insert_defaults(markdown, &report.defaults, &composition_pending, options, &mut inserted, filled) {
            break;
        }
        report = judge(schemas, markdown, filled)?;
    }
    simplified_schema::defaults::attribute_problems(&mut report.problems, &applied_defaults(filled));

    for advisory in &report.advisories {
        compose_report.add_schema_advisory(advisory, consumer);
    }
    let located_in = located_text(markdown);
    for advice in &report.key_advice {
        let advice = attributed_to_supplier(advice.clone(), markdown, options);
        compose_report.add_warning(crate::markdown::compose::ComposeWarning::schema_key_advice(
            &advice,
            &path,
            located_in.as_ref(),
        ));
    }

    // Defer only the problems on values a later stage resolves; `deferral`
    // names them for this pass (see [`PendingDeferral`]). Deferral is sound
    // only when shell expansion will actually run: either this pass runs
    // frontmatter shell expansion, or the caller is a discovery pass that
    // strips it but promises a terminal compose pass will re-validate
    // (`defer_shell_pending_schema_problems`). Otherwise nothing later expands
    // or re-validates these values, and every problem is final here.
    let defer_shell_pending = options.is_enabled(ComposeOperation::FrontmatterShellExpansion)
        || options.defer_shell_pending_schema_problems;
    let fm_map = markdown.frontmatter().as_map();
    let authored_frontmatter = std::cell::OnceCell::new();
    let composition_independent: Vec<_> = report
        .problems
        .iter()
        .filter(|p| {
            // DM1b: a deferred (excluded) key is never rendered here. A caller
            // that runs the document's events owns their validation and judges
            // them later. A caller composing a registered host's document
            // (`with_selected_host`) runs no host event, so nothing judges
            // them later: this verdict keeps their problems, setting aside
            // only what `md schema validate` sets aside as awaiting rendering.
            if let Some(name) = top_level_pointer_segment(&p.path)
                && options.exclude_keys.contains(&name)
            {
                return options.selected_host().is_some()
                    && !crate::markdown::schemas::pending_rendering_sets_aside(
                        p,
                        &name,
                        authored_frontmatter.get_or_init(|| {
                            serde_json::Value::Object(fm_map.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                        }),
                        &report.deferred,
                    );
            }
            // Caller-originated files were materialized against their
            // invocation-fixed launch context above. A target document may
            // live across a repository boundary, where rechecking that
            // absolute value as document-authored can only produce a
            // contradictory provenance failure.
            if matches!(
                p.code,
                simplified_schema::ValidationProblemCode::InvalidFileReference
            ) && (top_level_pointer_segment(&p.path)
                .is_some_and(|name| projection.native.contains_key(&name))
                || projection.nested_native.iter().any(|(path, _)| nested_occurrence(path) == p.path))
            {
                return false;
            }
            // A dry run keeps a value it deferred as written (and as data,
            // so the deferral below cannot see its syntax); nothing judges
            // that text, since no run resolved it.
            if let Some(session) = options.passive_session()
                && let Some(name) = top_level_pointer_segment(&p.path)
                && fm_map
                    .get(&name)
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|text| session.deferred_value(text).is_some())
            {
                return false;
            }
            // …nor reports a value it declared absent as missing: the dry
            // run reports that input itself.
            if let Some(session) = options.passive_session()
                && p.code == simplified_schema::ValidationProblemCode::MissingRequired
                && p.instance_path.segments().is_empty()
                && p.property.as_deref().is_some_and(|name| session.absent_value(name).is_some())
            {
                return false;
            }
            // …nor judges a value the run writes before this composition:
            // what it holds now is not what the run reads.
            if let Some(session) = options.passive_session()
                && let Some(name) = top_level_pointer_segment(&p.path).or_else(|| {
                    (p.instance_path.segments().is_empty()).then(|| p.property.clone()).flatten()
                })
                && let Some(reason) = session.written_value(&name)
            {
                session.record(crate::markdown::compose::passive::Deferral {
                    construct: crate::markdown::compose::passive::DeferredConstruct::SchemaCheck,
                    reason,
                    authored: name.clone(),
                    key: Some(name),
                    line: None,
                });
                return false;
            }
            if !defer_shell_pending {
                return true;
            }
            !deferral.defers_problem(p, &report.deferred, fm_map, data)
        })
        .cloned()
        .map(|problem| attributed_to_supplier(reported_from_caller_origin(problem, options), markdown, options))
        .collect();

    if !report.valid && !composition_independent.is_empty() {
        if let Some(rejected) = rejected_lifecycle_call(markdown, options, &path, effective.as_ref()) {
            return Err(rejected);
        }
        let expression_origins = problem_origins(markdown, expression_metadata(markdown, origins, &composition_independent), options, &composition_independent);
        return Err(MarkdownError::SchemaValidationFailed {
            path,
            problems: composition_independent,
            summary: "frontmatter did not satisfy the schema".to_string(),
            description,
            // Schema was prepared successfully; the failure detail lives in
            // `problems`, so there is no upstream `SchemaError` cause.
            source: None,
            expression_origins,
        });
    }
    if let Some(problem) = projection.unprojected.as_deref() {
        return Err(MarkdownError::SchemaValidationFailed {
            path,
            problems: vec![attributed_to_supplier(problem.clone(), markdown, options)],
            summary: "frontmatter did not satisfy the schema".to_string(),
            description,
            source: None,
            expression_origins: problem_origins(markdown, Default::default(), options, std::slice::from_ref(problem)),
        });
    }
    // Eager-`file` normalization (Decision #4: "a document with final
    // validation problems is never rewritten"). We only reach here when the
    // composition-independent gate passed. Every eager leaf holding final
    // text is bound ([`super::document_files::DocumentFiles`]): one bound
    // before (a caller's projected value, a document value bound before it
    // was read) shows its binding's spelling, and one not yet bound (a
    // default this pass inserted) is selected from the context that wrote
    // it. A caller value the projection could not classify is never
    // resolved from the document. Pending keys are left for a later pass.
    let document = super::document_files::DocumentFiles::new(effective, options).map(|document| {
        document.with_defaults(filled.iter().filter_map(|default| {
            let origin = default.applied.origin.as_ref()?.source.as_ref()?;
            let simplified_schema::SchemaSourceId::File(declared) = origin else {
                return None;
            };
            Some((default.path.clone(), options.local_expression_resolution_context().file_context().for_source(declared)))
        }))
    });
    if let Some(document) = document {
        let (_, mut composition_pending) = build_validation_instance(markdown, options, data);
        composition_pending.extend(deferral.later_resolved_keys(markdown, data));
        document.materialize(markdown.frontmatter_mut().as_map_mut(), files, &composition_pending);
        for default in document.record_defaults(markdown) {
            inserted.push(default.path().to_vec());
            filled.push(default);
        }
    }

    Ok(inserted)
}

/// `markdown` with each bound file leaf as its selected entry's path, for a
/// validator: a file check, a `match()`, and a union arm judge the entry the
/// value selected, never its spelling looked up from the document. `None`
/// when nothing is bound.
///
/// Also returns each bound leaf's occurrence (JSON pointer) in that view and
/// the context its file was selected in: a `match()` glob is judged from
/// there ([`OperandView::judged`]). An absolute operand names the entry but
/// not the folder a relative glob reads from, and a verdict that judges an
/// already filled default (a later pass, or pre-flight's nested composition)
/// has nothing else that remembers its declaring file.
fn operand_view(
    markdown: &Markdown,
    projection: &CallerProjection,
    files: &crate::markdown::compose::FileValueBindings,
) -> OperandView {
    let view = projection.operand_view(markdown);
    if files.is_empty() {
        return OperandView { view, bound: Vec::new() };
    }
    let mut view = view.unwrap_or_else(|| markdown.clone());
    let mut occurrences = Vec::new();
    for (key, value) in view.frontmatter_mut().as_map_mut().iter_mut() {
        let top = [ValuePathSegment::Key(key.clone())];
        let bound = files.select(&top);
        if bound.is_empty() {
            continue;
        }
        *value = bound.operands(value).into_owned();
        for (below, file) in bound.iter() {
            let pointer = crate::markdown::compose::file_values::pointer_of(below);
            if value.pointer(&pointer).is_some_and(serde_json::Value::is_string) {
                let at: Vec<ValuePathSegment> = top.iter().chain(below).cloned().collect();
                occurrences.push((crate::markdown::compose::file_values::pointer_of(&at), file.context().clone()));
            }
        }
    }
    OperandView { view: Some(view), bound: occurrences }
}

/// What [`operand_view`] gives a validator.
struct OperandView {
    /// The document with each bound leaf as its entry's path; `None` when
    /// nothing changed.
    view: Option<Markdown>,
    /// Each bound leaf's occurrence in [`Self::view`] and the context its
    /// file was selected in.
    bound: Vec<(String, biscuit_file::FileResolutionContext)>,
}

impl OperandView {
    /// `schemas` judging each bound leaf from the context its file was
    /// selected in; `None` when nothing is bound.
    fn judged(&self, schemas: &DarkmatterSchemas) -> Option<DarkmatterSchemas> {
        (!self.bound.is_empty()).then(|| {
            let origins = schemas.caller_origins().clone().with_supplied_occurrences(self.bound.iter().cloned());
            schemas.clone().with_caller_origins(origins)
        })
    }
}

/// Runs `judge` over `schemas` and `markdown` as a verdict reads them: a
/// caller's file as the entry its reference selected (the document shows its
/// spelling, which names that entry only from the launch checkout), each
/// bound leaf as its entry judged from the context that selected it
/// ([`operand_view`]), and a default a schema file declared as the file it
/// selects from that file's folder, bound or not
/// ([`declared_default_view`]).
fn verdict_view<T>(
    schemas: &DarkmatterSchemas,
    markdown: &Markdown,
    projection: &CallerProjection,
    files: &crate::markdown::compose::FileValueBindings,
    filled: &[FilledDefault],
    judge: impl FnOnce(&DarkmatterSchemas, &Markdown) -> T,
) -> T {
    let operands = operand_view(markdown, projection, files);
    let markdown = operands.view.as_ref().unwrap_or(markdown);
    let bound = operands.judged(schemas);
    let schemas = bound.as_ref().unwrap_or(schemas);
    let declared = declared_default_view(schemas, markdown, filled);
    let (schemas, markdown) = declared.as_ref().map_or((schemas, markdown), |(schemas, view)| (schemas, view));
    judge(schemas, markdown)
}

/// `markdown` with each eager `file` leaf of a default in `filled` that a
/// schema file declared replaced by the entry it selects from that file's
/// folder, and `schemas` judging each such leaf's `match()` from there
/// ([`EffectiveSchema::select_default_files`]). `None` when no such leaf
/// selects a file.
fn declared_default_view(
    schemas: &DarkmatterSchemas,
    markdown: &Markdown,
    filled: &[FilledDefault],
) -> Option<(DarkmatterSchemas, Markdown)> {
    let declared: Vec<(Vec<ValuePathSegment>, PathBuf)> = filled
        .iter()
        .filter_map(|default| match default.applied.origin.as_ref()?.source.as_ref()? {
            simplified_schema::SchemaSourceId::File(declared) => Some((default.path.clone(), declared.clone())),
            _ => None,
        })
        .collect();
    if declared.is_empty() {
        return None;
    }
    // The schema the verdict judges, which a trigger the defaults newly
    // match may extend.
    let effective = schemas.effective_for(markdown).ok().flatten()?;
    let mut instance = crate::markdown::schemas::frontmatter_as_json(markdown);
    let occurrences = effective.select_default_files(&mut instance, &declared);
    if occurrences.is_empty() {
        return None;
    }
    let mut view = markdown.clone();
    if let serde_json::Value::Object(selected) = instance {
        let map = view.frontmatter_mut().as_map_mut();
        for (key, value) in selected {
            if let Some(slot) = map.get_mut(&key) {
                *slot = value;
            }
        }
    }
    let origins = schemas.caller_origins().clone().with_supplied_occurrences(occurrences);
    Some((schemas.clone().with_caller_origins(origins), view))
}

/// `value`, converted from [`operand_view`] for top-level `key`, with each
/// bound leaf that still holds its entry's path shown in its spelling again.
fn respell_bound(
    options: &crate::markdown::compose::ComposeRequest,
    files: &crate::markdown::compose::FileValueBindings,
    key: &str,
    mut value: serde_json::Value,
) -> serde_json::Value {
    for (path, file) in files.select(&[ValuePathSegment::Key(key.to_string())]).iter() {
        let native = biscuit_file::faithful_path_text(file.path()).unwrap_or_else(|| file.path().to_string_lossy().into_owned());
        if let Some(slot) = slot_below(&mut value, path)
            && slot.as_str() == Some(native.as_str())
            && let Ok(text) = spell_file_value(options, file, options.is_dry_run())
        {
            *slot = serde_json::Value::String(text);
        }
    }
    value
}

/// Whether `options` judges its launch as an agent prompt's
/// ([`ComposeOptions::with_prompt_launch_validation`](crate::markdown::compose::ComposeOptions::with_prompt_launch_validation)).
fn prompt_launch(options: &crate::markdown::compose::ComposeRequest) -> bool {
    options.prompt_launch_validation && options.schema_phase == Some(simplified_schema::SchemaPhase::Launch)
}

/// The top-level keys of `markdown` whose current value is the document's
/// own: written in its frontmatter and won by no supplier (`--set`, a setter,
/// a data override, a directive's `set`, a caller default, or inherited
/// state). The winner is the recorded one, so a document expression that
/// beat an inherited value stays the document's even when it resolves to
/// `null`, while an inherited `null` that met the document's `null` is the
/// caller's (`util::merge_underlay` records it).
fn document_keys(markdown: &Markdown) -> std::collections::BTreeSet<String> {
    let written = markdown.frontmatter().authored_values();
    markdown
        .frontmatter()
        .as_map()
        .keys()
        .filter(|key| markdown.value_supplier(key).is_none())
        .filter(|key| written.as_ref().is_none_or(|written| written.get(key.as_str()).is_some()))
        .cloned()
        .collect()
}

/// The top-level keys whose values a later stage resolves, as the
/// conversion step computes them.
fn composition_pending_keys(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    data: &DataPaths,
    deferral: PendingDeferral<'_>,
) -> HashSet<String> {
    let (_, mut composition_pending) = build_validation_instance(markdown, options, data);
    composition_pending.extend(deferral.later_resolved_keys(markdown, data));
    composition_pending
}

/// A default composition wrote into a document's frontmatter.
#[derive(Debug, Clone)]
pub(crate) struct FilledDefault {
    /// Where, as it stands in the frontmatter.
    path: Vec<ValuePathSegment>,
    /// Whether it replaced a written `null` rather than a missing key.
    replaced_null: bool,
    /// The default itself, which a later verdict's problem with it is
    /// attributed to.
    applied: simplified_schema::AppliedDefault,
}

impl FilledDefault {
    pub(crate) fn new(path: Vec<ValuePathSegment>, replaced_null: bool, applied: simplified_schema::AppliedDefault) -> Self {
        Self { path, replaced_null, applied }
    }

    /// Where it stands in the frontmatter, with list indexes as indexes.
    pub(crate) fn path(&self) -> &[ValuePathSegment] {
        &self.path
    }
}

/// The defaults in `filled` that filled a missing key, which
/// [`simplified_schema::defaults::attribute_problems`] attributes problems to;
/// one that replaced a written `null` sits under the author's key.
fn applied_defaults(filled: &[FilledDefault]) -> Vec<simplified_schema::AppliedDefault> {
    filled.iter().filter(|default| !default.replaced_null).map(|default| default.applied.clone()).collect()
}

/// The frontmatter of `markdown` as written, before composition filled any
/// default into it: the authored counterpart the verdict reads lifecycle
/// `no_error` flags from, so a filled `false` is never a placement while one
/// the author wrote, `null` included, still is.
///
/// Each top-level value comes from where its flags were written:
///
/// - a value that still has the shape of the loaded text (only scalars
///   converted, only keys or `null`s filled) is that text's, read from
///   [`Frontmatter::raw_source`](crate::markdown::Frontmatter::raw_source);
/// - a value a caller supplied in its place (`--set`, a data override, a
///   setter, a whole-value template) is the frontmatter's value with
///   `filled` undone;
/// - a value inherited from the document nesting this one, which that
///   document already judged, holds nothing authored here.
///
/// A document with no loaded text is its own authored source, less `filled`.
fn authored_view(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    filled: &[FilledDefault],
) -> serde_json::Value {
    let mut unfilled = crate::markdown::schemas::frontmatter_as_json(markdown);
    for default in filled {
        undo_default(&mut unfilled, default);
    }
    let serde_json::Value::Object(unfilled) = unfilled else {
        return serde_json::Value::Null;
    };
    let frontmatter = markdown.frontmatter();
    let Some(serde_json::Value::Object(raw)) = frontmatter.authored_values() else {
        return serde_json::Value::Object(unfilled);
    };
    let supplied = |key: &str| {
        [&options.set_overrides, &options.data_overrides]
            .into_iter()
            .flatten()
            .any(|overrides| overrides.get(key).is_some())
            || options.setters.names_whole_key(key)
    };
    let inherited = |key: &str| {
        options.external_state.as_ref().is_some_and(|state| state.get(key).is_some())
            || options.inherited_frontmatter.as_ref().is_some_and(|state| state.values.contains_key(key))
    };
    let current = frontmatter.as_map();
    let authored = unfilled
        .into_iter()
        .filter_map(|(key, value)| match (raw.get(&key), current.get(&key)) {
            (Some(written), Some(now)) if !supplied(&key) && keeps_shape(written, now) => Some((key, written.clone())),
            (None, _) if inherited(&key) && !supplied(&key) => None,
            _ => Some((key, value)),
        })
        .collect();
    serde_json::Value::Object(authored)
}

/// Whether `now` is `written` with only scalars changed (conversion,
/// interpolation of a scalar) and keys added or `null`s filled (defaults, an
/// inherited mapping merged in): its structure is still the written one.
fn keeps_shape(written: &serde_json::Value, now: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (written, now) {
        (Value::Null, now) => !now.is_object() && !now.is_array(),
        (Value::Object(written), Value::Object(now)) => written.iter().all(|(key, value)| match now.get(key) {
            Some(now) => keeps_shape(value, now),
            None => value.is_null(),
        }),
        (Value::Array(written), Value::Array(now)) => {
            written.len() == now.len() && written.iter().zip(now).all(|(written, now)| keeps_shape(written, now))
        }
        (Value::Object(_) | Value::Array(_), _) | (_, Value::Object(_) | Value::Array(_)) => false,
        _ => true,
    }
}

/// Puts back what `default` replaced in `value`: removes its key, or writes
/// the `null` it filled. A path no longer present is left alone.
fn undo_default(value: &mut serde_json::Value, default: &FilledDefault) {
    let Some((last, parents)) = default.path.split_last() else {
        return;
    };
    let mut node = value;
    for segment in parents {
        let next = match (segment, node) {
            (ValuePathSegment::Key(key), serde_json::Value::Object(map)) => map.get_mut(key),
            (ValuePathSegment::Index(index), serde_json::Value::Array(items)) => items.get_mut(*index),
            _ => None,
        };
        let Some(next) = next else {
            return;
        };
        node = next;
    }
    match (last, node) {
        (ValuePathSegment::Key(key), serde_json::Value::Object(map)) if default.replaced_null => {
            if let Some(slot) = map.get_mut(key) {
                *slot = serde_json::Value::Null;
            }
        }
        (ValuePathSegment::Key(key), serde_json::Value::Object(map)) => {
            map.shift_remove(key);
        }
        (ValuePathSegment::Index(index), serde_json::Value::Array(items)) => {
            if let Some(slot) = items.get_mut(*index) {
                *slot = serde_json::Value::Null;
            }
        }
        _ => {}
    }
}

/// Writes each of `defaults` into the document's frontmatter where its path
/// is still absent or `null`, and pushes each written path onto `inserted`
/// and, with what it replaced, onto `filled`. A default
/// below a composition-pending key (a later stage writes that value), a
/// caller-owned `exclude_keys` key, or `$schema` is skipped. Returns whether
/// anything was written.
fn insert_defaults(
    markdown: &mut Markdown,
    defaults: &[simplified_schema::AppliedDefault],
    composition_pending: &HashSet<String>,
    options: &crate::markdown::compose::ComposeRequest,
    inserted: &mut Vec<Vec<ValuePathSegment>>,
    filled: &mut Vec<FilledDefault>,
) -> bool {
    let mut wrote = false;
    let mut sourced = Vec::new();
    let fm_map = markdown.frontmatter_mut().as_map_mut();
    for applied in defaults {
        let segments = applied.path.segments();
        let key = &segments[0];
        if key == "$schema" || composition_pending.contains(key) || options.exclude_keys.contains(key) {
            continue;
        }
        // A default replaces a missing or `null` value, never another one.
        let replaced_null = match applied.path.resolve_map(fm_map).value() {
            Some(value) if !value.is_null() => continue,
            found => found.is_some(),
        };
        if simplified_schema::set_at(fm_map, &applied.path, applied.value.clone()).is_err() {
            continue;
        }
        let path = value_path(fm_map, segments);
        filled.push(FilledDefault { path: path.clone(), replaced_null, applied: applied.clone() });
        inserted.push(path.clone());
        sourced.push(path);
        wrote = true;
    }
    if !sourced.is_empty() {
        use crate::markdown::compose::value_origin::{SourceTier, Supplier, SupplySite, ValueSource};
        let source = ValueSource::new(
            SourceTier::SchemaDefault,
            Supplier::new("a default of the document's schema").with_site(SupplySite::Default),
            options.source_file_resolution_context(),
        );
        for path in sourced {
            markdown.record_value_source(path, source.clone());
        }
    }
    wrote
}

/// `segments`, a path that exists in `frontmatter`, as value-path steps: a
/// segment under a list is an index.
fn value_path(frontmatter: &indexmap::IndexMap<String, serde_json::Value>, segments: &[String]) -> Vec<ValuePathSegment> {
    let mut steps = vec![ValuePathSegment::Key(segments[0].clone())];
    let mut node = frontmatter.get(&segments[0]);
    for segment in &segments[1..] {
        match node {
            Some(serde_json::Value::Array(items)) => {
                let index = segment.parse::<usize>().unwrap_or_default();
                steps.push(ValuePathSegment::Index(index));
                node = items.get(index);
            }
            Some(serde_json::Value::Object(map)) => {
                steps.push(ValuePathSegment::Key(segment.clone()));
                node = map.get(segment);
            }
            _ => steps.push(ValuePathSegment::Key(segment.clone())),
        }
    }
    steps
}

/// Judges the values a frontmatter shell result suffix (`::ok`,
/// `::exit-code`, `::result`) produced, after shell expansion.
///
/// Runs only when the caller owns the post-shell verdict: the first pass
/// deferred these keys while they still held `$( … )`, and a typed value is a
/// new kind of value that caller does not expect to coerce, so this pass
/// reports a problem on any of `keys` as final. Unsuffixed stdout text is left
/// to that caller. Nothing is written back.
///
/// ## Errors
///
/// [`MarkdownError::SchemaValidationFailed`] naming the typed values that do
/// not satisfy the schema.
pub(crate) fn validate_typed_shell_values(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    prepared: &PreparedSchemas,
    projection: &CallerProjection,
    keys: &HashSet<String>,
    filled: &[FilledDefault],
    origins: &HashMap<String, ExpressionOrigin>,
) -> MarkdownResult<()> {
    let Some(schemas) = prepared.schemas.as_ref() else {
        return Ok(());
    };
    if keys.is_empty() || options.defer_schema_verdict {
        return Ok(());
    }
    let path = source_path(markdown, options);
    let description = markdown
        .frontmatter()
        .as_map()
        .get("description")
        .and_then(|v| v.as_str().map(Box::from));
    // The other values are judged as the verdict judges them, so a bound
    // default selects the root-union arm that types these values.
    let report = verdict_view(schemas, markdown, projection, &options.file_values, filled, |schemas, view| {
        schemas.validate_with_authored(view, options.schema_phase, &authored_view(view, options, filled))
    })
    .map_err(|err| MarkdownError::SchemaValidationFailed {
        path: path.clone(),
        problems: Vec::new(),
        summary: format!("schema could not be prepared: {err}"),
        description: description.clone(),
        source: Some(Box::new(err)),
        expression_origins: Default::default(),
    })?;
    let problems: Vec<_> = report
        .problems
        .into_iter()
        .filter(|problem| {
            top_level_pointer_segment(&problem.path).is_some_and(|name| keys.contains(&name))
        })
        .map(|problem| attributed_to_supplier(problem, markdown, options))
        .collect();
    if problems.is_empty() {
        return Ok(());
    }
    let expression_origins = problem_origins(markdown, expression_metadata(markdown, origins, &problems), options, &problems);
    Err(MarkdownError::SchemaValidationFailed {
        path,
        problems,
        summary: "a shell result value did not satisfy the schema".to_string(),
        description,
        source: None,
        expression_origins,
    })
}

/// The loaded text that problem positions in `markdown`'s frontmatter count,
/// shared, not copied. `None` for a frontmatter with no source of its own,
/// which is located in a rendering of its values, not in the loaded text.
fn located_text(markdown: &Markdown) -> Option<std::sync::Arc<str>> {
    markdown.loaded_source().filter(|_| markdown.frontmatter().raw_source().is_some()).map(|loaded| loaded.text.clone())
}

/// The origins of problems located in `markdown`: expressions, winning
/// suppliers, and the loaded text their positions were drawn from
/// ([`positions_for`](crate::markdown::schemas::positions_for)).
fn problem_origins(
    markdown: &Markdown,
    expressions: std::collections::BTreeMap<String, crate::markdown::ExpressionMetadata>,
    options: &crate::markdown::compose::ComposeRequest,
    problems: &[ValidationProblem],
) -> Box<crate::markdown::ProblemOrigins> {
    let located_in = located_text(markdown);
    let suppliers = problems.iter().filter_map(|problem| {
        let key = crate::user_events::document_schema::property_pointer(problem);
        let path = pointer_segments(&key);
        let data_owned = path.first().is_some_and(|step| match step {
            ValuePathSegment::Key(key) => options.data_overrides.as_ref().and_then(serde_json::Value::as_object)
                .is_some_and(|data| data.contains_key(key)),
            ValuePathSegment::Index(_) => false,
        });
        let supplier = if !data_owned {
            options.setters.argument_covering(&path).map(crate::markdown::compose::Supplier::setter)
        } else { None };
        supplier.or_else(|| markdown.value_supplier_at(&path).cloned()).map(|supplier| (key, supplier))
    }).collect();
    Box::new(crate::markdown::ProblemOrigins { expressions, suppliers, located_in })
}

/// The expression metadata of each top-level property `problems` name whose
/// current value a whole-value `{{ … }}` produced (`origins`), keyed by the
/// decoded property name: the expression's authored span in the document's
/// loaded text, when it still authors the scanned string, and the direct
/// load's source. A missing top-level property, or an unknown one, is no
/// expression's value and gets nothing.
fn expression_metadata(
    markdown: &Markdown,
    origins: &HashMap<String, ExpressionOrigin>,
    problems: &[simplified_schema::ValidationProblem],
) -> std::collections::BTreeMap<String, crate::markdown::ExpressionMetadata> {
    let mut metadata = std::collections::BTreeMap::new();
    if origins.is_empty() {
        return metadata;
    }
    let fm_map = markdown.frontmatter().as_map();
    for problem in problems {
        let Some(key) = problem.instance_path.segments().first() else {
            continue;
        };
        if metadata.contains_key(key) {
            continue;
        }
        let (Some(origin), Some(value)) = (origins.get(key), fm_map.get(key)) else {
            continue;
        };
        let span = markdown.source_text().and_then(|loaded| {
            let range = super::frontmatter_interpolation::locate_frontmatter_span(
                loaded,
                vec![ValuePathSegment::Key(key.clone())],
                &origin.scanned,
                origin.span.clone(),
            )?;
            crate::markdown::AuthoredSpan::locate(loaded, range)
        });
        metadata.insert(
            key.clone(),
            crate::markdown::ExpressionMetadata { span, load: origin.load.clone(), value: value.clone() },
        );
    }
    metadata
}

/// Whether `err` is a schema template a discovery pass leaves to the
/// terminal pass: its slots resolve only after the approvals the discovery
/// pass exists to collect, so nothing can be judged against it yet. A
/// reference-check session (`md graph`, `md validate refs`) defers the same
/// way: it never asks, so a slot no grant allows leaves its template
/// unresolved.
fn defers_template(err: &simplified_schema::SchemaError, options: &crate::markdown::compose::ComposeRequest) -> bool {
    let reference_check = options
        .slot_session
        .as_ref()
        .is_some_and(|session| session.mode() == crate::markdown::schemas::slots::SessionMode::ReferenceCheck);
    let defers = (options.defer_shell_pending_schema_problems || reference_check)
        && matches!(err, simplified_schema::SchemaError::UnresolvedSlots(_));
    // A dry run is a reference-check session: the schema it could not
    // resolve without asking is left unchecked, and said so: by the URLs it
    // needed network approval for, else by the file read it needed
    // approval for.
    if defers && let Some(session) = options.passive_session() {
        use crate::markdown::compose::passive::{Deferral, DeferralReason, DeferredConstruct};
        let urls = options.slot_session.as_ref().map(|slots| slots.take_unapproved_urls()).unwrap_or_default();
        let reasons: Vec<DeferralReason> = if urls.is_empty() {
            vec![DeferralReason::ReadNeedsApproval { target: "a file its schema slot names".to_string() }]
        } else {
            urls.into_iter().map(|url| DeferralReason::NetworkNeedsApproval { url }).collect()
        };
        for reason in reasons {
            session.record(Deferral {
                construct: DeferredConstruct::SchemaTemplate,
                reason,
                authored: err.to_string(),
                key: Some("$schema".to_string()),
                line: None,
            });
        }
    }
    defers
}

/// Rechecks only caller-file classification against the current effective
/// schema, without taking ownership of validation or frontmatter mutation.
pub(crate) fn verify_projection_stability(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    prepared: &PreparedSchemas,
    projection: &CallerProjection,
    data: &DataPaths,
) -> MarkdownResult<()> {
    let Some(schemas) = prepared.schemas.as_ref() else {
        return Ok(());
    };
    let effective = match schemas.effective_for(markdown) {
        Ok(effective) => effective,
        Err(_) if options.defer_schema_verdict => return Ok(()),
        Err(err) if defers_template(&err, options) => return Ok(()),
        Err(err) => {
            return Err(MarkdownError::SchemaValidationFailed {
                path: source_path(markdown, options),
                problems: Vec::new(),
                summary: format!("schema could not be prepared: {err}"),
                description: markdown
                    .frontmatter()
                    .as_map()
                    .get("description")
                    .and_then(|value| value.as_str().map(Box::from)),
                source: Some(Box::new(err)),
                expression_origins: Default::default(),
            });
        }
    };
    ensure_projection_stable(effective.as_ref(), markdown, options, projection, data)
}

pub(crate) fn prepare_caller_projection(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    prepared: &PreparedSchemas,
    data: &DataPaths,
) -> MarkdownResult<CallerProjection> {
    let Some(schemas) = prepared.schemas.as_ref() else {
        return Ok(CallerProjection::default());
    };
    let effective = match schemas.effective_for(markdown) {
        Ok(effective) => effective,
        Err(_) if options.defer_schema_verdict => None,
        Err(err) if defers_template(&err, options) => None,
        Err(err) => {
            return Err(MarkdownError::SchemaValidationFailed {
                path: source_path(markdown, options),
                problems: Vec::new(),
                summary: format!("schema could not be prepared: {err}"),
                description: markdown
                    .frontmatter()
                    .as_map()
                    .get("description")
                    .and_then(|value| value.as_str().map(Box::from)),
                source: Some(Box::new(err)),
                expression_origins: Default::default(),
            });
        }
    };
    let (instance, composition_pending) = caller_classification_instance(markdown, options, data);
    resolve_caller_file_overrides(
        effective.as_ref(),
        options,
        &instance,
        &composition_pending,
    )
    .map_err(|failure| {
        MarkdownError::SchemaValidationFailed {
            path: source_path(markdown, options),
            problems: vec![attributed_to_supplier(*failure.problem, markdown, options)],
            summary: "frontmatter did not satisfy the schema".to_string(),
            description: markdown
                .frontmatter()
                .as_map()
                .get("description")
                .and_then(|value| value.as_str().map(Box::from)),
            source: None,
            expression_origins: Default::default(),
        }
    })
}

/// Fills the document's schema defaults and binds its own eager `file`
/// leaves that already hold final text, after the caller's values are
/// projected and bound on `options` ([`CallerProjection::install_files`]):
/// each default a value not still pending takes is written into `markdown`,
/// and each literal leaf, whatever its siblings hold, is spelled in
/// `markdown` and bound on `options`, so the first interpolation pass reads
/// both. See [`DocumentFiles`](super::document_files::DocumentFiles).
///
/// ## Returns
///
/// The defaults it wrote, which the caller marks as data and keeps with the
/// ones the schema stage inserts.
pub(crate) fn materialize_document_files(
    markdown: &mut Markdown,
    options: &mut crate::markdown::compose::ComposeRequest,
    prepared: &PreparedSchemas,
    data: &DataPaths,
) -> Vec<FilledDefault> {
    let (_, pending) = build_validation_instance(markdown, options, data);
    let mut files = options.file_values.clone();
    let Some(document) = super::document_files::DocumentFiles::new(prepared.effective_for(markdown), options) else {
        return Vec::new();
    };
    document.materialize(markdown.frontmatter_mut().as_map_mut(), &mut files, &pending);
    let filled = document.record_defaults(markdown);
    drop(document);
    options.file_values = files;
    filled
}

/// The paths of the values a caller supplied: each whole top-level key, and
/// each leaf supplied below a document's property. Only the caller
/// projection binds a file there.
pub(crate) fn caller_owned_paths(options: &crate::markdown::compose::ComposeRequest) -> Vec<Vec<ValuePathSegment>> {
    let records = caller_input_records(options);
    let input = CallerInput::new(options, &records);
    records
        .keys()
        .map(|key| vec![ValuePathSegment::Key(key.clone())])
        .chain(input.leaves.iter().map(|leaf| leaf.path.clone()))
        .collect()
}

/// Each caller-supplied value that is itself a template (`spec='{{ … }}'`),
/// with the context it was supplied from and who supplied it. Composition
/// evaluates it like any frontmatter template; the eager file its result
/// names is then selected from this origin, never from the document's folder
/// ([`DocumentFiles`](super::document_files::DocumentFiles)).
pub(crate) fn caller_template_origins(
    options: &crate::markdown::compose::ComposeRequest,
) -> Vec<(Vec<ValuePathSegment>, biscuit_file::FileResolutionContext, crate::markdown::compose::Supplier)> {
    let records = caller_input_records(options);
    let input = CallerInput::new(options, &records);
    let supplier = |key: &str| {
        options.value_suppliers.get(key).cloned().unwrap_or_else(|| crate::markdown::compose::Supplier::new("the caller"))
    };
    records
        .iter()
        .filter(|(key, record)| {
            !options.exclude_keys.contains(*key) && composed_template(record.raw())
        })
        .map(|(key, record)| (vec![ValuePathSegment::Key(key.clone())], record.origin().clone(), supplier(key)))
        .chain(input.leaves.iter().filter(|leaf| composed_template(&leaf.raw)).filter_map(|leaf| {
            Some((leaf.path.clone(), leaf.origin.clone(), supplier(leaf.top_level_key()?)))
        }))
        .collect()
}

fn ensure_projection_stable(
    effective: Option<&EffectiveSchema>,
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    projection: &CallerProjection,
    data: &DataPaths,
) -> MarkdownResult<()> {
    let (instance, composition_pending) = caller_classification_instance(markdown, options, data);
    let current = classify_caller_overrides(effective, options, &instance, &composition_pending);
    for key in &projection.classified {
        if projection.modes.get(key) != current.get(key) {
            return Err(MarkdownError::CallerFileClassificationChanged {
                property: key.clone(),
            });
        }
    }
    Ok(())
}

fn caller_classification_instance(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    data: &DataPaths,
) -> (serde_json::Value, HashSet<String>) {
    let (mut instance, mut composition_pending) = build_validation_instance(markdown, options, data);
    let Some(object) = instance.as_object_mut() else {
        return (instance, composition_pending);
    };
    for (key, record) in caller_input_records(options) {
        if !options.exclude_keys.contains(&key) {
            if value_pending_composition(&key, Some(record.raw()), data) {
                composition_pending.insert(key.clone());
            } else {
                composition_pending.remove(&key);
            }
            // A bound value is judged as the file it names.
            object.insert(key, record.operand().into_owned());
        }
    }
    (instance, composition_pending)
}

/// Resolve schema-selected file values from immutable caller records before
/// frontmatter interpolation.
///
/// A value passed by a caller resolves from the caller's captured base: the
/// effective frontmatter shows its spelling and the projection binds the
/// entry it selected, so later consumers never reinterpret it as
/// document-authored. The schema tells us which override strings are file
/// references; ordinary string overrides are never probed. The document's own
/// values and the schema's defaults are bound by
/// [`materialize_document_files`].
fn resolve_caller_file_overrides(
    effective: Option<&crate::markdown::schemas::EffectiveSchema>,
    options: &crate::markdown::compose::ComposeRequest,
    instance: &serde_json::Value,
    composition_pending: &HashSet<String>,
) -> Result<CallerProjection, CallerProjectionFailure> {
    let records = caller_input_records(options);
    let input = CallerInput::new(options, &records);
    let mut resolved = CallerProjection::default();
    let mut projected = Vec::new();
    resolved.classified.extend(
        records
            .keys()
            .filter(|key| !options.exclude_keys.contains(*key))
            .cloned(),
    );
    resolved.classified.extend(input.leaves.iter().map(|leaf| nested_occurrence(&leaf.path)));
    let document_context = options.local_expression_resolution_context();
    let Some(effective) = effective else {
        return Ok(resolved);
    };
    let root = effective.json_schema.as_ref();
    let applicable = collect_applicable_root_schema_fragments(
        root,
        root,
        instance,
        &document_context,
        &input,
        composition_pending,
    );
    resolved.unprojected = input.unprojected.take();
    let Some(fragments_by_property) = applicable else {
        return Ok(resolved);
    };
    for (key, record) in &records {
        if options.exclude_keys.contains(key) {
            continue;
        }
        let Some(fragments) = fragments_by_property.get(key) else {
            continue;
        };
        let selections: Vec<_> = fragments
            .iter()
            .filter_map(|fragment| select_file_mode(&record.operand(), fragment, root, record.origin()))
            .collect();
        if selections.len() != 1 {
            continue;
        }
        let mode = selections[0];
        resolved.modes.insert(key.clone(), mode);
        // A template names no file until composition evaluates it; the
        // document's files then select its result from this record's origin
        // ([`caller_template_origins`]).
        if composition_pending.contains(key) && composed_template(record.raw()) {
            continue;
        }
        for fragment in fragments {
            if select_file_mode(&record.operand(), fragment, root, record.origin()) != Some(mode) {
                continue;
            }
            if let Some(mut value) = resolve_caller_file_value(
                &record.operand(),
                fragment,
                root,
                record.origin(),
                key,
                &[ValuePathSegment::Key(key.clone())],
                mode,
            )? {
                keep_bound_files(&mut value, record.file_values());
                projected.push((vec![ValuePathSegment::Key(key.clone())], value));
                break;
            }
        }
    }
    resolve_supplied_leaves(&input, root, instance, &fragments_by_property, composition_pending, &mut resolved, &mut projected)?;
    let callers: HashSet<String> = projected.iter().filter_map(|(path, _)| match path.first() {
        Some(ValuePathSegment::Key(key)) => Some(key.clone()),
        _ => None,
    }).collect();
    let passive = options.is_dry_run();
    resolved.spell(
        |file| spell_file_value(options, file, passive),
        |key| {
            callers.contains(key).then(|| {
                options.value_suppliers.get(key).cloned().unwrap_or_else(|| crate::markdown::compose::Supplier::new("the caller"))
            })
        },
        projected,
    )?;
    Ok(resolved)
}

/// Whether any string in `value` still holds a template or a shell
/// substitution, which a later stage resolves.
pub(crate) fn holds_template(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(text) => text.contains("{{") || text.contains("$("),
        serde_json::Value::Array(items) => items.iter().any(holds_template),
        serde_json::Value::Object(members) => members.values().any(holds_template),
        _ => false,
    }
}

/// The text the run shows for `file`: its path in the launch checkout
/// ([`ComposeRequest::spell_selected_path`]). Only an eager value outside a
/// dry run may look the launch root's other spellings up; a lazy or passive
/// one matches only those the request has seen.
///
/// [`ComposeRequest::spell_selected_path`]: crate::markdown::compose::ComposeRequest::spell_selected_path
fn spell_file_value(
    options: &crate::markdown::compose::ComposeRequest,
    file: &crate::markdown::compose::FileValue,
    passive: bool,
) -> Result<String, CallerProjectionFailure> {
    let aliases = if file.mode() == crate::markdown::compose::FileValueMode::Eager && !passive {
        crate::markdown::compose::LaunchRootAliases::Discover
    } else {
        crate::markdown::compose::LaunchRootAliases::Known
    };
    options
        .spell_selected_path(file.context().repository_root(), file.path(), aliases)
        .map(crate::markdown::compose::SelectedSpelling::into_string)
        .map_err(|unrepresentable| {
            let raw = file.reference().to_string();
            let key = file.top_level_property().unwrap_or_default().to_string();
            caller_projection_failure(
                &key,
                unrepresentable.to_string(),
                FileReferenceDiagnostic::ResolutionFailed {
                    raw,
                    failure: biscuit_file::ResolutionFailure::InvalidReference,
                },
                file.context(),
                None,
            )
            .at(&nested_occurrence(file.property()))
        })
}

/// [`spell_file_value`] for a host that leaves an unrepresentable path as it
/// was: `None` when the selected path has no faithful text.
pub(crate) fn file_spelling(options: &crate::markdown::compose::ComposeRequest, file: &crate::markdown::compose::FileValue) -> Option<String> {
    spell_file_value(options, file, options.is_dry_run()).ok()
}

/// The steps of a JSON pointer from the frontmatter root, each a mapping key.
fn pointer_segments(pointer: &str) -> Vec<ValuePathSegment> {
    pointer
        .split('/')
        .skip(1)
        .map(|segment| ValuePathSegment::Key(segment.replace("~1", "/").replace("~0", "~")))
        .collect()
}

/// `problem`, named for whoever supplied its value: a setter covering it, else
/// the supplier that won its value in `markdown`
/// ([`Markdown::value_supplier_at`]). A supplied value has no position, because
/// the document's line there holds the value it displaced, or none. A key a
/// data override supplied never took a setter's value.
fn attributed_to_supplier(
    mut problem: ValidationProblem,
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
) -> ValidationProblem {
    let data_owned = top_level_pointer_segment(&problem.path).is_some_and(|name| {
        options.data_overrides.as_ref().and_then(serde_json::Value::as_object).is_some_and(|data| data.contains_key(&name))
    });
    if !data_owned && options.setters.attribute_problem(&mut problem) {
        return problem;
    }
    // A missing or unknown-key problem names its key apart from the mapping
    // that holds it.
    let mut path = pointer_segments(&problem.path);
    let supplier = markdown.value_supplier_at(&path).or_else(|| {
        let key = problem.property.as_ref().or_else(|| problem.offending_properties.first())?;
        path.push(ValuePathSegment::Key(key.clone()));
        markdown.value_supplier_at(&path)
    });
    if let Some(supplier) = supplier {
        problem.attribute_to(&format!(" (the value came from {})", supplier.noun()), supplier.facts().problem_supplier());
        problem.line = None;
        problem.column = None;
    }
    problem
}

/// Projects each supplied string below a top-level property from its own origin,
/// as a whole-key caller value is. An ordinary value, and every authored value
/// beside a setter, stays as it is.
fn resolve_supplied_leaves(
    input: &CallerInput<'_>,
    root: &serde_json::Value,
    instance: &serde_json::Value,
    fragments_by_property: &HashMap<String, Vec<&serde_json::Value>>,
    composition_pending: &HashSet<String>,
    resolved: &mut CallerProjection,
    projected: &mut Vec<(Vec<ValuePathSegment>, ResolvedCallerFileValue)>,
) -> Result<(), CallerProjectionFailure> {
    for leaf in &input.leaves {
        let Some(key) = leaf.top_level_key() else {
            continue;
        };
        if resolved.modes.contains_key(key) {
            continue;
        }
        let Some((mode, fragments)) = leaf.selection(root, fragments_by_property, instance) else {
            continue;
        };
        let occurrence = nested_occurrence(&leaf.path);
        resolved.modes.insert(occurrence.clone(), mode);
        if composition_pending.contains(key) && composed_template(&leaf.raw) {
            continue;
        }
        if let Some(value) = leaf.project(&fragments, root, mode)? {
            if value.native.is_string() {
                resolved.supplied.push((occurrence, leaf.origin.clone()));
            }
            projected.push((leaf.path.clone(), value));
        }
    }
    Ok(())
}

/// What a caller supplied, for the stages that judge it: the whole-key records,
/// and every string below a top-level property with the context that authored it.
struct CallerInput<'a> {
    records: &'a crate::markdown::compose::CallerInputRecords,
    leaves: Vec<SuppliedLeaf>,
    /// The first failure to project a value when a union had no arm to apply.
    unprojected: std::cell::RefCell<Option<Box<ValidationProblem>>>,
}

impl<'a> CallerInput<'a> {
    fn new(
        options: &crate::markdown::compose::ComposeRequest,
        records: &'a crate::markdown::compose::CallerInputRecords,
    ) -> Self {
        let mut leaves = Vec::new();
        let setter_origin = crate::markdown::compose::context::options::caller_origin(
            options.resolution_context(),
            options.file_ref_fallback_dir.as_deref(),
        );
        for record in &options.setter_bindings.nested {
            let excluded = matches!(record.path.first(), Some(ValuePathSegment::Key(key)) if options.exclude_keys.contains(key));
            if !excluded {
                collect_leaves(&record.raw, &mut record.path.clone(), &record.argument, &setter_origin, &Default::default(), &mut leaves);
            }
        }
        for (key, record) in records {
            if !options.exclude_keys.contains(key) && !record.raw().is_string() {
                let mut path = vec![ValuePathSegment::Key(key.clone())];
                let bound = record.file_values().clone().prefixed(&path);
                collect_leaves(record.raw(), &mut path, key, record.origin(), &bound, &mut leaves);
            }
        }
        for leaf in options.inherited_leaves.iter() {
            let Some(ValuePathSegment::Key(key)) = leaf.path.first() else {
                continue;
            };
            if leaf.path.len() > 1 && !options.exclude_keys.contains(key) && !records.contains_key(key) {
                leaves.push(SuppliedLeaf {
                    path: leaf.path.clone(), raw: leaf.raw.clone(), label: key.clone(), origin: leaf.origin.clone(),
                    files: leaf.files.clone(),
                });
            }
        }
        Self { records, leaves, unprojected: std::cell::RefCell::default() }
    }

    fn note_unprojected(&self, problem: Box<ValidationProblem>) {
        self.unprojected.borrow_mut().get_or_insert(problem);
    }
}

/// `problem`, reporting from the caller's origin where it says no file matched a
/// caller's value. No union arm applied, so the value stayed raw and the validator
/// looked in the document's folder, which is not where that value is judged.
fn reported_from_caller_origin(
    mut problem: ValidationProblem,
    options: &crate::markdown::compose::ComposeRequest,
) -> ValidationProblem {
    let Some(FileReferenceDiagnostic::NoMatch { raw, .. }) = &problem.file_reference else {
        return problem;
    };
    let raw = raw.clone();
    let records = caller_input_records(options);
    let input = CallerInput::new(options, &records);
    let whole_key = input
        .records
        .iter()
        .find(|(key, record)| record.raw().as_str() == Some(raw.as_str()) && caller_occurrence(key) == problem.path);
    let leaf = input
        .leaves
        .iter()
        .find(|leaf| leaf.raw.as_str() == Some(raw.as_str()) && nested_occurrence(&leaf.path) == problem.path);
    let origin = match (whole_key, leaf) {
        (Some((_, record)), _) => record.origin(),
        (None, Some(leaf)) => &leaf.origin,
        (None, None) => return problem,
    };
    match biscuit_file::FileReference::new(&raw).and_then(|reference| reference.resolve_in_context(origin)) {
        Ok(Some(_)) => {
            problem.message =
                format!("`{raw}` resolved from `{}`, but no schema arm accepts it", origin.cwd().display());
            problem.file_reference = None;
        }
        Ok(None) => {
            let failure = simplified_schema::format::FileReferenceFailure::NoMatch {
                raw: raw.clone(),
                resolved_from: Some(origin.cwd().to_path_buf()),
            };
            problem.message = failure.to_string();
            problem.file_reference = Some(FileReferenceDiagnostic::NoMatch {
                raw,
                resolved_from: Some(origin.cwd().to_path_buf()),
            });
        }
        Err(_) => {}
    }
    problem
}

/// One string a caller supplied below a top-level property.
struct SuppliedLeaf {
    path: Vec<ValuePathSegment>,
    raw: serde_json::Value,
    /// The setter as written, or the record's property, naming the value in a failure.
    label: String,
    origin: biscuit_file::FileResolutionContext,
    /// The file the supplier already bound this leaf to, keyed from the
    /// leaf (the empty path); empty when none.
    files: crate::markdown::compose::FileValueBindings,
}

/// Collects `value`'s string leaves. `bound` is keyed from the frontmatter
/// root, as `path` is.
fn collect_leaves(
    value: &serde_json::Value,
    path: &mut Vec<ValuePathSegment>,
    label: &str,
    origin: &biscuit_file::FileResolutionContext,
    bound: &crate::markdown::compose::FileValueBindings,
    leaves: &mut Vec<SuppliedLeaf>,
) {
    match value {
        serde_json::Value::String(_) => leaves.push(SuppliedLeaf {
            path: path.clone(),
            raw: value.clone(),
            label: label.to_string(),
            origin: origin.clone(),
            files: bound.select(path),
        }),
        serde_json::Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                path.push(ValuePathSegment::Index(index));
                collect_leaves(item, path, label, origin, bound, leaves);
                path.pop();
            }
        }
        serde_json::Value::Object(members) => {
            for (key, member) in members {
                path.push(ValuePathSegment::Key(key.clone()));
                collect_leaves(member, path, label, origin, bound, leaves);
                path.pop();
            }
        }
        _ => {}
    }
}

impl SuppliedLeaf {
    fn operand(&self) -> std::borrow::Cow<'_, serde_json::Value> {
        crate::markdown::compose::context::options::operand_of(&self.raw, &self.files)
    }

    fn top_level_key(&self) -> Option<&str> {
        match self.path.first() {
            Some(ValuePathSegment::Key(key)) => Some(key),
            _ => None,
        }
    }

    /// The file mode the fragments at this path agree on, and those that name it.
    /// `None` when this value is no file there, or they name different modes.
    ///
    /// A union above the value contributes only the arms that accept the
    /// value it holds in `instance` (all of them when none does), judged
    /// from this leaf's origin, so an arm a discriminator rules out never
    /// makes the value a file.
    fn selection<'r>(
        &self,
        root: &'r serde_json::Value,
        fragments_by_property: &HashMap<String, Vec<&'r serde_json::Value>>,
        instance: &serde_json::Value,
    ) -> Option<(CallerFileMode, Vec<&'r serde_json::Value>)> {
        let [_, below @ ..] = self.path.as_slice() else {
            return None;
        };
        let key = self.top_level_key()?;
        let held = instance.get(key);
        let applies = |arm: &serde_json::Value, value: &serde_json::Value| arm_accepts_in(arm, root, value, &self.origin);
        let mut fragments = Vec::new();
        for fragment in fragments_by_property.get(key).into_iter().flatten() {
            applicable_fragments_below(fragment, root, below, held, Some(&applies), &[], &mut fragments);
        }
        let mut selected = fragments
            .into_iter()
            .filter_map(|fragment| Some((fragment, select_file_mode(&self.operand(), fragment, root, &self.origin)?)));
        let (first, mode) = selected.next()?;
        let mut naming = vec![first];
        for (fragment, other) in selected {
            if other != mode {
                return None;
            }
            naming.push(fragment);
        }
        Some((mode, naming))
    }

    fn project(
        &self,
        fragments: &[&serde_json::Value],
        root: &serde_json::Value,
        mode: CallerFileMode,
    ) -> Result<Option<ResolvedCallerFileValue>, CallerProjectionFailure> {
        let occurrence = nested_occurrence(&self.path);
        for fragment in fragments {
            let projected = resolve_caller_file_value(&self.operand(), fragment, root, &self.origin, &self.label, &self.path, mode)
                .map_err(|failure| failure.at(&occurrence))?;
            if let Some(mut projected) = projected {
                keep_bound_files(&mut projected, &self.files);
                return Ok(Some(projected));
            }
        }
        Ok(None)
    }
}

/// Every schema fragment that can describe the value `steps` below `schema`,
/// through references and combinators, which a path alone cannot choose among.
pub(crate) fn fragments_below<'r>(
    schema: &'r serde_json::Value,
    root: &'r serde_json::Value,
    steps: &[ValuePathSegment],
    entered: &[&'r serde_json::Value],
    found: &mut Vec<&'r serde_json::Value>,
) {
    applicable_fragments_below(schema, root, steps, None, None, entered, found);
}

/// Judges whether a union arm accepts the value a path reaches.
type ArmApplies<'f> = dyn Fn(&serde_json::Value, &serde_json::Value) -> bool + 'f;

/// [`fragments_below`], where `value` is the value `schema` describes: an
/// `anyOf`/`oneOf` above the last step contributes only the arms `applies`
/// accepts that value under, or every arm when it accepts none (or there is
/// no value or judge).
fn applicable_fragments_below<'r>(
    schema: &'r serde_json::Value,
    root: &'r serde_json::Value,
    steps: &[ValuePathSegment],
    value: Option<&serde_json::Value>,
    applies: Option<&ArmApplies<'_>>,
    entered: &[&'r serde_json::Value],
    found: &mut Vec<&'r serde_json::Value>,
) {
    let Some((step, rest)) = steps.split_first() else {
        found.push(schema);
        return;
    };
    if let Ok(Some(target)) = caller_reference_target(schema, root, entered) {
        applicable_fragments_below(target, root, steps, value, applies, &[entered, &[target]].concat(), found);
    }
    for combinator in ["allOf", "anyOf", "oneOf"] {
        let arms: Vec<&'r serde_json::Value> =
            schema.get(combinator).and_then(serde_json::Value::as_array).into_iter().flatten().collect();
        let accepted: Vec<&'r serde_json::Value> = match (combinator, value, applies) {
            ("anyOf" | "oneOf", Some(value), Some(applies)) => arms.iter().copied().filter(|arm| applies(arm, value)).collect(),
            _ => Vec::new(),
        };
        for arm in if accepted.is_empty() { arms } else { accepted } {
            applicable_fragments_below(arm, root, steps, value, applies, entered, found);
        }
    }
    let mut children = Vec::new();
    match step {
        ValuePathSegment::Key(key) => {
            children.extend(schema.get("properties").and_then(|properties| properties.get(key)));
            children.extend(
                schema
                    .get("patternProperties")
                    .and_then(serde_json::Value::as_object)
                    .into_iter()
                    .flatten()
                    .filter(|(pattern, _)| fancy_regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(key).unwrap_or(false)))
                    .map(|(_, fragment)| fragment),
            );
            if children.is_empty() {
                children.extend(schema.get("additionalProperties").filter(|fragment| fragment.is_object()));
            }
        }
        ValuePathSegment::Index(index) => children.extend(
            schema
                .get("prefixItems")
                .and_then(|items| items.get(index))
                .or_else(|| schema.get("items").filter(|fragment| fragment.is_object())),
        ),
    }
    let below = value.and_then(|value| match step {
        ValuePathSegment::Key(key) => value.get(key),
        ValuePathSegment::Index(index) => value.get(index),
    });
    for child in children {
        applicable_fragments_below(child, root, rest, below, applies, &[], found);
    }
}

/// Whether union `arm` of `root` accepts `value` judged from `context`,
/// whatever a contested `match` says: an arm a glob rules out is still the
/// arm that types the value. The arm compiles alone, so it takes its
/// root's definitions, whose enforcing copies carry `match` too.
fn arm_accepts_in(
    arm: &serde_json::Value,
    root: &serde_json::Value,
    value: &serde_json::Value,
    context: &biscuit_file::FileResolutionContext,
) -> bool {
    simplified_schema::validate::build_validator_in_context(
        &without_match_keyword(&simplified_schema::scope::with_root_definitions(arm, root)),
        Some(context.cwd()),
        None,
        context,
    )
    .is_ok_and(|validator| validator.is_valid(value))
}

fn nested_occurrence(path: &[ValuePathSegment]) -> String {
    path.iter()
        .map(|step| match step {
            ValuePathSegment::Key(key) => caller_occurrence(key),
            ValuePathSegment::Index(index) => format!("/{index}"),
        })
        .collect()
}

fn classify_caller_overrides(
    effective: Option<&EffectiveSchema>,
    options: &crate::markdown::compose::ComposeRequest,
    instance: &serde_json::Value,
    composition_pending: &HashSet<String>,
) -> HashMap<String, CallerFileMode> {
    let Some(effective) = effective else {
        return HashMap::new();
    };
    let records = caller_input_records(options);
    let input = CallerInput::new(options, &records);
    let document_context = options.local_expression_resolution_context();
    let root = effective.json_schema.as_ref();
    let Some(fragments_by_property) = collect_applicable_root_schema_fragments(
        root,
        root,
        instance,
        &document_context,
        &input,
        composition_pending,
    ) else {
        return HashMap::new();
    };
    let mut modes: HashMap<String, CallerFileMode> = records
        .iter()
        .filter_map(|(key, record)| {
            if options.exclude_keys.contains(key) {
                return None;
            }
            let fragments = fragments_by_property.get(key)?;
            let modes: Vec<_> = fragments
                .iter()
                .filter_map(|fragment| select_file_mode(&record.operand(), fragment, root, record.origin()))
                .collect();
            (modes.len() == 1).then(|| (key.clone(), modes[0]))
        })
        .collect();
    for leaf in &input.leaves {
        if leaf.top_level_key().is_some_and(|key| modes.contains_key(key)) {
            continue;
        }
        if let Some((mode, _)) = leaf.selection(root, &fragments_by_property, instance) {
            modes.insert(nested_occurrence(&leaf.path), mode);
        }
    }
    modes
}

/// The caller's values with the base their file references resolve from.
///
/// Without explicit records, every override is a caller value: authored
/// (`--set`) and data alike. Origin decides whether a value is scanned for
/// templates, not where a relative path in it points.
///
/// A data default the document took displaces the record of the input it
/// replaced (an explicit `null`), so its file references resolve from the
/// default's own origin.
fn caller_input_records(options: &crate::markdown::compose::ComposeRequest) -> crate::markdown::compose::CallerInputRecords {
    let mut records = if options.caller_input_records().is_empty() {
        crate::markdown::compose::caller_input_records_for_overrides(
            // The later a layer, the higher its precedence.
            [&options.set_overrides, &options.setter_bindings.whole_keys, &options.data_overrides].into_iter().flatten(),
            options.resolution_context(),
            options.file_ref_fallback_dir.as_deref(),
        )
    } else {
        options.caller_input_records().clone()
    };
    // An inherited top-level string the document took is its supplier's, and
    // a caller value for the same key displaced it.
    for leaf in options.inherited_leaves.iter() {
        if let [ValuePathSegment::Key(key)] = leaf.path.as_slice() {
            records.entry(key.clone()).or_insert_with(|| {
                crate::markdown::compose::CallerInputRecord::new(leaf.raw.clone(), leaf.origin.clone()).with_file_values(leaf.files.clone())
            });
        }
    }
    records.extend(options.data_default_winners.iter().map(|(key, record)| (key.clone(), record.clone())));
    records
}

/// The context each caller-supplied property was authored in, for the
/// `match()` judgment of its value.
fn caller_origins(
    records: &crate::markdown::compose::CallerInputRecords,
) -> simplified_schema::validate::CallerOrigins {
    simplified_schema::validate::CallerOrigins::new(
        records
            .iter()
            .map(|(key, record)| (key.clone(), record.origin().clone())),
    )
}

fn select_file_mode(
    value: &serde_json::Value,
    schema: &serde_json::Value,
    root: &serde_json::Value,
    context: &biscuit_file::FileResolutionContext,
) -> Option<CallerFileMode> {
    select_file_mode_on_path(value, schema, root, context, &[])
}

/// The definition a local `$ref` in `schema` names in `root`, unless `entered`
/// already holds it.
///
/// `entered` is the definitions followed since the value last descended (into
/// an array item), so a cycle that consumes no value ends instead of
/// recursing. `Err(())` is a reference that names nothing or closes such a
/// cycle: classification must not guess past it.
fn caller_reference_target<'r>(
    schema: &serde_json::Value,
    root: &'r serde_json::Value,
    entered: &[&'r serde_json::Value],
) -> Result<Option<&'r serde_json::Value>, ()> {
    let Some(text) = schema.get("$ref").and_then(serde_json::Value::as_str) else {
        return Ok(None);
    };
    let Some(target) = simplified_schema::scope::SchemaScope::new(root)
        .resolve_text(text, "")
        .map_err(|_| ())?
    else {
        return Ok(None);
    };
    if entered.iter().any(|seen| std::ptr::eq(*seen, target)) {
        return Err(());
    }
    Ok(Some(target))
}

fn select_file_mode_on_path<'r>(
    value: &serde_json::Value,
    schema: &serde_json::Value,
    root: &'r serde_json::Value,
    context: &biscuit_file::FileResolutionContext,
    entered: &[&'r serde_json::Value],
) -> Option<CallerFileMode> {
    match caller_reference_target(schema, root, entered) {
        Err(()) => return None,
        Ok(Some(target)) => {
            // The value must satisfy the target and the reference's siblings
            // alike, so they must not name different modes.
            let path = [entered, &[target]].concat();
            let through = select_file_mode_on_path(value, target, root, context, &path);
            let mut siblings = schema.clone();
            if let Some(map) = siblings.as_object_mut() {
                map.remove("$ref");
            }
            let beside = select_file_mode_on_path(value, &siblings, root, context, entered);
            return match (through, beside) {
                (Some(through), Some(beside)) => (through == beside).then_some(through),
                (mode, None) | (None, mode) => mode,
            };
        }
        Ok(None) => {}
    }
    let mode = match schema.get("format").and_then(serde_json::Value::as_str) {
        Some(simplified_schema::format::DARKMATTER_FILE_FORMAT) => {
            Some(CallerFileMode::Eager)
        }
        Some(simplified_schema::format::DARKMATTER_FILE_REFERENCE_FORMAT) => {
            Some(CallerFileMode::Lazy)
        }
        _ => None,
    };
    if mode.is_some() {
        return value.is_string().then_some(mode).flatten();
    }
    if let Some(items) = schema.get("items") && let Some(values) = value.as_array() {
        let modes: Vec<_> = values
            .iter()
            .filter_map(|item| select_file_mode_on_path(item, items, root, context, &[]))
            .collect();
        if !values.is_empty() && modes.len() == values.len() && modes.iter().all(|m| *m == modes[0])
        {
            return Some(modes[0]);
        }
    }
    for combinator in ["allOf", "anyOf", "oneOf"] {
        if let Some(arms) = schema.get(combinator).and_then(serde_json::Value::as_array) {
            let applicable: Vec<_> = arms.iter().filter(|arm| arm_accepts_in(arm, root, value, context)).collect();
            let pending = value.as_str().is_some_and(crate::markdown::literal_token::holds_pending_syntax);
            if applicable.is_empty() && combinator != "allOf" && !pending {
                // The file does not exist where the caller named it, which rules
                // out the file arm. It is still that arm's value to report: left
                // unclassified, it would be judged from the document's folder.
                let modes: Vec<_> = arms
                    .iter()
                    .filter_map(|arm| select_file_mode_on_path(value, arm, root, context, entered))
                    .collect();
                return modes.first().copied().filter(|mode| modes.iter().all(|other| other == mode));
            }
            if applicable.len() != 1 {
                return None;
            }
            return select_file_mode_on_path(value, applicable[0], root, context, entered);
        }
    }
    None
}

fn without_match_keyword(schema: &serde_json::Value) -> serde_json::Value {
    match schema {
        serde_json::Value::Object(map) => map
            .iter()
            .filter(|(key, _)| {
                key.as_str() != simplified_schema::file_match::DARKMATTER_MATCH_KEYWORD
            })
            .map(|(key, value)| (key.clone(), without_match_keyword(value)))
            .collect(),
        serde_json::Value::Array(items) => items.iter().map(without_match_keyword).collect(),
        other => other.clone(),
    }
}

/// The schema fragments each top-level property is projected through.
///
/// A root `anyOf`/`oneOf` contributes the one arm that applies. When no single
/// arm applies (several fit, or none does), it contributes only the caller
/// file properties its contending arms agree on
/// ([`caller_file_fragments_shared_by`]). Returns `None` only when an `allOf`
/// arm cannot apply.
fn collect_applicable_root_schema_fragments<'a>(
    schema: &'a serde_json::Value,
    root: &'a serde_json::Value,
    instance: &serde_json::Value,
    document_context: &super::expression::ResolutionContext,
    input: &CallerInput<'_>,
    composition_pending: &HashSet<String>,
) -> Option<HashMap<String, Vec<&'a serde_json::Value>>> {
    let mut selected: HashMap<String, Vec<&serde_json::Value>> = schema
        .get("properties")
        .and_then(serde_json::Value::as_object)
        .map(|properties| {
            properties
                .iter()
                .map(|(key, fragment)| (key.clone(), vec![fragment]))
                .collect()
        })
        .unwrap_or_default();

    if let Some(arms) = schema.get("allOf").and_then(serde_json::Value::as_array) {
        for arm in arms {
            let arm_fragments = collect_applicable_root_schema_fragments(
                arm,
                root,
                instance,
                document_context,
                input,
                composition_pending,
            )?;
            let (applicability, failure) = root_schema_arm_applies(
                arm,
                root,
                instance,
                document_context,
                input,
                composition_pending,
                &arm_fragments,
            );
            // An arm of an `allOf` applies whatever the document authored, so
            // a problem with an authored value alone leaves it typing the
            // caller's values; the verdict reports that problem.
            if applicability == RootArmApplicability::None {
                if let Some(failure) = failure {
                    input.note_unprojected(failure);
                }
                return None;
            }
            for (key, fragments) in arm_fragments {
                selected.entry(key).or_default().extend(fragments);
            }
        }
    }

    for combinator in ["anyOf", "oneOf"] {
        let Some(arms) = schema.get(combinator).and_then(serde_json::Value::as_array) else {
            continue;
        };
        let judged: Vec<_> = arms
            .iter()
            .filter_map(|arm| {
                let fragments = collect_applicable_root_schema_fragments(
                    arm,
                    root,
                    instance,
                    document_context,
                    input,
                    composition_pending,
                )?;
                let (applicability, failure) = root_schema_arm_applies(
                    arm,
                    root,
                    instance,
                    document_context,
                    input,
                    composition_pending,
                    &fragments,
                );
                Some((applicability, failure, fragments))
            })
            .collect();
        let with = |wanted: RootArmApplicability| -> Vec<_> {
            judged
                .iter()
                .filter(|(applicability, _, _)| *applicability == wanted)
                .map(|(_, _, fragments)| fragments)
                .collect()
        };
        // With no arm accepting the instance, the one arm refused only for a
        // document's value outside its glob types the caller's values, so they
        // are judged as supplied rather than reported for the document's mistake.
        let authored = with(RootArmApplicability::Authored);
        let exact = with(RootArmApplicability::Exact);
        let pending = with(RootArmApplicability::Pending);
        let contending = match (exact.len(), pending.len()) {
            (1, _) | (0, 1) => exact.into_iter().chain(pending).take(1).collect(),
            (0, 0) => match authored.as_slice() {
                [fragments] => vec![*fragments],
                _ => {
                    if let Some(failure) = judged.iter().find_map(|(_, failure, _)| failure.clone()) {
                        input.note_unprojected(failure);
                    }
                    judged.iter().map(|(_, _, fragments)| fragments).collect()
                }
            },
            (0, _) => pending,
            _ => exact,
        };
        let undecided;
        let selected_arm = match contending.as_slice() {
            [fragments] => *fragments,
            arms => {
                undecided = caller_file_fragments_shared_by(arms, root, instance, input);
                &undecided
            }
        };
        for (key, fragments) in selected_arm.iter() {
            selected
                .entry(key.clone())
                .or_default()
                .extend(fragments.iter().copied());
        }
    }

    Some(selected)
}

/// The caller-record properties whose file mode every contending arm agrees
/// on, for a root union that could not commit to one arm.
///
/// A caller's file value resolves from the caller's origin whichever arm
/// finally applies, so an undecided union must not drop that origin and leave
/// the value to be judged from the document's directory. A property qualifies
/// only when every contending arm declares it with exactly one file fragment of
/// the same mode; an arm that omits it or types it otherwise would read the
/// projected absolute path as a different value. The first arm's fragments
/// stand for all of them, since the mode alone decides how the value resolves.
/// A value supplied below a property qualifies its property by the same rule.
fn caller_file_fragments_shared_by<'a>(
    arms: &[&HashMap<String, Vec<&'a serde_json::Value>>],
    root: &'a serde_json::Value,
    instance: &serde_json::Value,
    input: &CallerInput<'_>,
) -> HashMap<String, Vec<&'a serde_json::Value>> {
    let Some((first, rest)) = arms.split_first() else {
        return HashMap::new();
    };
    let arm_mode = |fragments: &HashMap<String, Vec<&serde_json::Value>>,
                    key: &str,
                    record: &crate::markdown::compose::CallerInputRecord| {
        let modes: Vec<_> = fragments
            .get(key)?
            .iter()
            .filter_map(|fragment| select_file_mode(&record.operand(), fragment, root, record.origin()))
            .collect();
        (modes.len() == 1).then(|| modes[0])
    };
    let mut shared: HashMap<String, Vec<&'a serde_json::Value>> = input
        .records
        .iter()
        .filter_map(|(key, record)| {
            let mode = arm_mode(first, key, record)?;
            rest.iter()
                .all(|arm| arm_mode(arm, key, record) == Some(mode))
                .then(|| (key.clone(), first[key].clone()))
        })
        .collect();
    for leaf in &input.leaves {
        let Some(key) = leaf.top_level_key() else {
            continue;
        };
        let leaf_mode = |arm: &HashMap<String, Vec<&'a serde_json::Value>>| leaf.selection(root, arm, instance).map(|(mode, _)| mode);
        if let Some(mode) = leaf_mode(first)
            && rest.iter().all(|arm| leaf_mode(arm) == Some(mode))
            && let Some(fragments) = first.get(key)
        {
            shared.entry(key.to_string()).or_insert_with(|| fragments.clone());
        }
    }
    shared
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RootArmApplicability {
    Exact,
    Pending,
    /// Accepted once `match()` judges only the caller's values: refused only
    /// for a value the document authored outside its glob.
    Authored,
    None,
}

fn root_schema_arm_applies(
    arm: &serde_json::Value,
    root: &serde_json::Value,
    instance: &serde_json::Value,
    document_context: &super::expression::ResolutionContext,
    input: &CallerInput<'_>,
    composition_pending: &HashSet<String>,
    fragments_by_property: &HashMap<String, Vec<&serde_json::Value>>,
) -> (RootArmApplicability, Option<Box<ValidationProblem>>) {
    // The arm converts alone, with its root's definitions, and then under
    // the keywords a raw root declares beside its `anyOf`: the wrapped arm the
    // validator judges below holds the arm in an `allOf`, which drives no
    // conversion.
    let mut candidate = coerce_frontmatter_with_pending(
        &simplified_schema::scope::with_root_definitions(arm, root),
        instance,
        composition_pending,
    )
    .value;
    if let Some(siblings) = simplified_schema::validate::root_union_sibling_schema(root) {
        candidate = coerce_frontmatter_with_pending(&siblings, &candidate, composition_pending).value;
    }
    let supplied = match project_root_arm_caller_values(&mut candidate, root, input, fragments_by_property) {
        Ok(supplied) => supplied,
        Err(failure) => return (RootArmApplicability::None, Some(failure.problem)),
    };
    let wrapped = simplified_schema::validate::wrap_arm_as_root_schema(arm, root);
    let origins = caller_origins(input.records).with_supplied_occurrences(supplied);
    let Ok(validator) = simplified_schema::validate::build_validator_with_callers(
        &wrapped,
        Some(&document_context.cwd),
        None,
        &document_context.file_resolution_context,
        origins.clone(),
    ) else {
        return (RootArmApplicability::None, None);
    };
    if origins.judging(&candidate, || validator.is_valid(&candidate)) {
        return (RootArmApplicability::Exact, None);
    }
    let names_pending = |error: &jsonschema::ValidationError<'_>| {
        error.instance_path().iter().next().is_some_and(|segment| match segment {
            jsonschema::paths::LocationSegment::Property(property) => composition_pending.contains(property.as_ref()),
            jsonschema::paths::LocationSegment::Index(_) => false,
        })
    };
    let applicability = if !composition_pending.is_empty()
        && origins.judging(&candidate, || validator.iter_errors(&candidate).all(|error| names_pending(&error)))
    {
        RootArmApplicability::Pending
    } else if origins.judging_supplied_alone(&candidate, || validator.is_valid(&candidate)) {
        RootArmApplicability::Authored
    } else {
        RootArmApplicability::None
    };
    (applicability, None)
}

/// Writes each caller file value this arm types into `candidate`, as projected
/// from its own origin, and returns the occurrence (JSON pointer) and origin of
/// each one written below a top-level property.
fn project_root_arm_caller_values(
    candidate: &mut serde_json::Value,
    root: &serde_json::Value,
    input: &CallerInput<'_>,
    fragments_by_property: &HashMap<String, Vec<&serde_json::Value>>,
) -> Result<Vec<(String, biscuit_file::FileResolutionContext)>, CallerProjectionFailure> {
    let mut projected_keys = HashSet::new();
    let mut supplied = Vec::new();
    for (key, record) in input.records {
        let Some(fragments) = fragments_by_property.get(key) else {
            continue;
        };
        let modes: Vec<_> = fragments
            .iter()
            .filter_map(|fragment| select_file_mode(&record.operand(), fragment, root, record.origin()))
            .collect();
        if modes.len() != 1 {
            continue;
        }
        let mode = modes[0];
        projected_keys.insert(key.as_str());
        for fragment in fragments {
            if select_file_mode(&record.operand(), fragment, root, record.origin()) != Some(mode) {
                continue;
            }
            let projected = resolve_caller_file_value(
                &record.operand(), fragment, root, record.origin(), key, &[ValuePathSegment::Key(key.clone())], mode,
            )?;
            if let Some(projected) = projected {
                if let Some(object) = candidate.as_object_mut() {
                    object.insert(key.clone(), projected.native);
                }
                break;
            }
        }
    }
    for leaf in &input.leaves {
        if leaf.top_level_key().is_some_and(|key| projected_keys.contains(key)) {
            continue;
        }
        let Some((mode, fragments)) = leaf.selection(root, fragments_by_property, candidate) else {
            continue;
        };
        if let Some(projected) = leaf.project(&fragments, root, mode)?
            && let Some(slot) = slot_below(candidate, &leaf.path)
        {
            if projected.native.is_string() {
                supplied.push((nested_occurrence(&leaf.path), leaf.origin.clone()));
            }
            *slot = projected.native;
        }
    }
    Ok(supplied)
}

struct CallerProjectionFailure {
    problem: Box<ValidationProblem>,
}

impl CallerProjectionFailure {
    /// This failure, as the value at JSON pointer `occurrence`.
    fn at(mut self, occurrence: &str) -> Self {
        self.problem.path = occurrence.to_string();
        self.problem.instance_path = JsonPointer::parse(occurrence);
        self
    }
}

/// A caller's value with each file leaf as its selected path's native text,
/// and the files selected for those leaves, keyed from the value.
struct ResolvedCallerFileValue {
    native: serde_json::Value,
    files: crate::markdown::compose::FileValueBindings,
}

fn caller_occurrence(property: &str) -> String {
    format!("/{}", property.replace('~', "~0").replace('/', "~1"))
}

/// `value` resolved from `context` where `schema` selects files in `mode`.
/// `property` is the value's path from the frontmatter root, which each
/// selected file records.
fn resolve_caller_file_value(
    value: &serde_json::Value,
    schema: &serde_json::Value,
    root: &serde_json::Value,
    context: &biscuit_file::FileResolutionContext,
    key: &str,
    property: &[ValuePathSegment],
    mode: CallerFileMode,
) -> Result<Option<ResolvedCallerFileValue>, CallerProjectionFailure> {
    resolve_caller_file_value_on_path(value, schema, root, context, key, property, mode, &[])
}

/// [`resolve_caller_file_value`] below the definitions `entered` since the
/// value last descended; see [`caller_reference_target`].
#[allow(clippy::too_many_arguments)]
fn resolve_caller_file_value_on_path<'r>(
    value: &serde_json::Value,
    schema: &serde_json::Value,
    root: &'r serde_json::Value,
    context: &biscuit_file::FileResolutionContext,
    key: &str,
    property: &[ValuePathSegment],
    mode: CallerFileMode,
    entered: &[&'r serde_json::Value],
) -> Result<Option<ResolvedCallerFileValue>, CallerProjectionFailure> {
    let failure = |message, diagnostic, candidate| {
        caller_projection_failure(key, message, diagnostic, context, candidate)
    };
    if select_file_mode(value, schema, root, context) == Some(mode)
        && schema.get("format").and_then(serde_json::Value::as_str).is_some()
    {
        let Some(raw) = value.as_str() else {
            return Ok(None);
        };
        let reference = biscuit_file::FileReference::new(raw).map_err(|err| {
            failure(
                format!("`{raw}` is not a valid file reference: {err}"),
                FileReferenceDiagnostic::InvalidSyntax {
                    raw: raw.to_string(),
                },
                None,
            )
        })?;
        if mode == CallerFileMode::Lazy {
            if reference.class().recursive {
                return Err(failure(
                    format!(
                        "recursive caller file reference `{raw}` has no single lazy identity; declare the parameter as `file(eager)`"
                    ),
                    FileReferenceDiagnostic::ResolutionFailed {
                        raw: raw.to_string(),
                        failure: biscuit_file::ResolutionFailure::InvalidReference,
                    },
                    None,
                ));
            }
            if reference.class().kind == biscuit_file::FileReferenceKind::Url {
                let target = reference.resolve_target_in_context(context).map_err(|err| {
                    failure(
                        format!("could not classify remote file reference `{raw}`: {err}"),
                        FileReferenceDiagnostic::ResolutionFailed {
                            raw: raw.to_string(),
                            failure: err.resolution_failure(),
                        },
                        None,
                    )
                })?;
                let Some(biscuit_file::Resolved::Remote(url)) = target else {
                    return Err(failure(
                        format!("remote file reference `{raw}` did not produce a remote target"),
                        FileReferenceDiagnostic::ResolutionFailed {
                            raw: raw.to_string(),
                            failure: biscuit_file::ResolutionFailure::UnsupportedRemote,
                        },
                        None,
                    ));
                };
                return Ok(Some(ResolvedCallerFileValue {
                    native: serde_json::Value::String(url.to_string()),
                    files: Default::default(),
                }));
            }
            let candidates = reference
                .candidate_plan_with_order(
                    context,
                    biscuit_file::CandidatePlanOrder::AuthoringBaseFirst,
                )
                .map_err(|err| {
                    failure(
                        format!(
                            "could not bind file reference `{raw}` from `{}`: {err}",
                            context.cwd().display()
                        ),
                        FileReferenceDiagnostic::ResolutionFailed {
                            raw: raw.to_string(),
                            failure: err.resolution_failure(),
                        },
                        None,
                    )
                })?;
            let candidate = candidates.first().ok_or_else(|| {
                failure(
                    format!(
                        "file reference `{raw}` produced no candidate from `{}`",
                        context.cwd().display()
                    ),
                    FileReferenceDiagnostic::ResolutionFailed {
                        raw: raw.to_string(),
                        failure: biscuit_file::ResolutionFailure::NoMatch,
                    },
                    None,
                )
            })?;
            let path = candidate.path().to_path_buf();
            if !path.is_absolute() {
                return Err(failure(
                    format!(
                        "file reference `{raw}` produced a non-absolute candidate from `{}`",
                        context.cwd().display(),
                    ),
                    FileReferenceDiagnostic::ResolutionFailed {
                        raw: raw.to_string(),
                        failure: biscuit_file::ResolutionFailure::InvalidReference,
                    },
                    Some(candidate.clone()),
                ));
            }
            if let Some(repository_root) = context.repository_root() {
                // `&`/`^` references must stay inside the repository that anchors
                // them even though a lazy candidate is never probed.
                reference
                    .validate_repository_candidate(&path, repository_root)
                    .map_err(|err| {
                        failure(
                            format!("file reference `{raw}` escapes its repository root: {err}"),
                            FileReferenceDiagnostic::ResolutionFailed {
                                raw: raw.to_string(),
                                failure: err.resolution_failure(),
                            },
                            Some(candidate.clone()),
                        )
                    })?;
            }
            // The checks above chose the same first candidate; this keeps the
            // boundary it was planned under for the checks a later use repeats.
            let target = reference.plan_local_target(context).map_err(|err| {
                failure(
                    format!("could not bind file reference `{raw}` from `{}`: {err}", context.cwd().display()),
                    FileReferenceDiagnostic::ResolutionFailed { raw: raw.to_string(), failure: err.resolution_failure() },
                    Some(candidate.clone()),
                )
            })?;
            return Ok(Some(selected_file_value(target, context, property, crate::markdown::compose::FileValueMode::PlannedLazy)));
        }
        let detailed = reference.resolve_detailed(context);
        let resolved = detailed.matched_path().map(Path::to_path_buf).ok_or_else(|| {
            if let Some(err) = detailed.error() {
                return failure(
                    format!(
                        "could not resolve file reference `{raw}` from `{}`: {err}",
                        context.cwd().display()
                    ),
                    FileReferenceDiagnostic::ResolutionFailed {
                        raw: raw.to_string(),
                        failure: err.resolution_failure(),
                    },
                    detailed
                        .candidates()
                        .first()
                        .map(|candidate| candidate.candidate().clone()),
                );
            }
            failure(
                crate::markdown::errors::with_glob_hint(
                    format!(
                        "file reference `{raw}` did not match a file from `{}`",
                        context.cwd().display()
                    ),
                    biscuit_file::ResolutionFailure::NoMatch,
                    raw,
                ),
                FileReferenceDiagnostic::NoMatch {
                    raw: raw.to_string(),
                    resolved_from: Some(context.cwd().to_path_buf()),
                },
                detailed
                    .candidates()
                    .first()
                    .map(|candidate| candidate.candidate().clone()),
            )
        })?;
        let target = detailed
            .selected_local_target()
            .expect("a resolution that matched a path selected that path");
        debug_assert_eq!(target.path(), resolved);
        return Ok(Some(selected_file_value(target, context, property, crate::markdown::compose::FileValueMode::Eager)));
    }
    match caller_reference_target(schema, root, entered) {
        Err(()) => return Ok(None),
        Ok(Some(target)) => {
            let path = [entered, &[target]].concat();
            if let Some(resolved) = resolve_caller_file_value_on_path(
                value, target, root, context, key, property, mode, &path,
            )? {
                return Ok(Some(resolved));
            }
        }
        Ok(None) => {}
    }
    if let Some(items) = schema.get("items")
        && let Some(values) = value.as_array()
    {
        let mut changed = false;
        let mut native = Vec::with_capacity(values.len());
        let mut files = crate::markdown::compose::FileValueBindings::default();
        for (index, value) in values.iter().enumerate() {
            let item_property: Vec<_> = property.iter().cloned().chain([ValuePathSegment::Index(index)]).collect();
            if let Some(resolved) = resolve_caller_file_value(
                value,
                items,
                root,
                context,
                key,
                &item_property,
                mode,
            )? {
                changed = true;
                native.push(resolved.native);
                for (below, file) in resolved.files.iter() {
                    files.insert([ValuePathSegment::Index(index)].into_iter().chain(below.iter().cloned()).collect(), file.clone());
                }
            } else {
                native.push(value.clone());
            }
        }
        if changed {
            return Ok(Some(ResolvedCallerFileValue { native: serde_json::Value::Array(native), files }));
        }
    }
    for combinator in ["allOf", "anyOf", "oneOf"] {
        if let Some(arms) = schema.get(combinator).and_then(serde_json::Value::as_array) {
            for arm in arms {
                if let Some(resolved) = resolve_caller_file_value_on_path(
                    value, arm, root, context, key, property, mode, entered,
                )? {
                    return Ok(Some(resolved));
                }
            }
        }
    }
    Ok(None)
}

/// A file leaf: `target`'s native text, bound to the file it names.
/// Keeps each binding `bound` (keyed like `resolved`'s) already held for the
/// entry `resolved` selected again: the receiving schema chose the leaf's mode
/// and checked the entry, but the file keeps the reference and context that
/// first selected it.
fn keep_bound_files(resolved: &mut ResolvedCallerFileValue, bound: &crate::markdown::compose::FileValueBindings) {
    if bound.is_empty() {
        return;
    }
    let rebound: Vec<_> = resolved
        .files
        .iter()
        .filter_map(|(path, file)| {
            let original = bound.get(path).filter(|original| original.path() == file.path())?;
            Some((
                path.to_vec(),
                crate::markdown::compose::FileValue::new(
                    original.target().clone(),
                    original.context().clone(),
                    file.property().to_vec(),
                    file.supplier().or(original.supplier()).cloned(),
                    file.mode(),
                ),
            ))
        })
        .collect();
    for (path, file) in rebound {
        resolved.files.insert(path, file);
    }
}

fn selected_file_value(
    target: biscuit_file::SelectedLocalTarget,
    context: &biscuit_file::FileResolutionContext,
    property: &[ValuePathSegment],
    mode: crate::markdown::compose::FileValueMode,
) -> ResolvedCallerFileValue {
    let native = serde_json::Value::String(target.path().to_string_lossy().into_owned());
    let mut files = crate::markdown::compose::FileValueBindings::default();
    files.insert(Vec::new(), crate::markdown::compose::FileValue::new(target, context.clone(), property.to_vec(), None, mode));
    ResolvedCallerFileValue { native, files }
}

fn caller_projection_failure(
    key: &str,
    message: String,
    diagnostic: FileReferenceDiagnostic,
    origin: &biscuit_file::FileResolutionContext,
    candidate: Option<biscuit_file::ResolutionCandidate>,
) -> CallerProjectionFailure {
    let pointer = format!("/{}", key.replace('~', "~0").replace('/', "~1"));
    CallerProjectionFailure {
        problem: Box::new(ValidationProblem {
            validator_words_end: None,
            supplier: None,
            hint: None,
            path: pointer.clone(),
            message,
            kind: ValidationProblemKind::Invalid,
            property: None,
            line: None,
            column: None,
            arm_index: None,
            description: None,
            code: ValidationProblemCode::InvalidFileReference,
            instance_path: JsonPointer::parse(&pointer),
            schema_path: None,
            offending_property: None,
            offending_properties: Vec::new(),
            file_reference: Some(diagnostic),
            caller_file: Some(CallerFileReferenceProvenance {
                origin: origin.clone(),
                candidate,
            }),
            evidence: None,
            default: None,
        }),
    }
}

/// Returns `true` when top-level `key`'s `value` is still composition-pending:
/// an authored string descendant holds a frontmatter shell expression
/// (`$(...)`) or an unresolved Darkmatter template (`{{ ... }}`).
///
/// This stage runs after template interpolation but before shell expansion.
/// A value that survives interpolation still holding `{{ ... }}` could not be
/// evaluated yet — typically because it transitively depends on a `$(...)`
/// value, which interpolation leaves in literal form (e.g. `possible_spec:
/// "{{dir}}/spec.md"` where `dir` is `$(...)`). Such templated values, like
/// their `$(...)` counterparts, must not be failed here: the consumer
/// re-validates the post-shell effective frontmatter once every expression
/// has resolved.
///
/// Data is final: a data leaf (a runtime override, an expression result, a
/// decoded literal token) and a stored literal token are never pending,
/// whatever text they hold.
fn value_pending_composition(
    key: &str,
    value: Option<&serde_json::Value>,
    data: &DataPaths,
) -> bool {
    let Some(value) = value else { return false };
    let authored = data.authored_view(&mut vec![ValuePathSegment::Key(key.to_string())], value);
    holds_pending_syntax(&authored)
}

/// Whether `value` holds an unresolved `{{ … }}` template; a whole-leaf
/// literal token is data.
fn holds_template_syntax(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(s) => {
            s.contains("{{") && crate::markdown::literal_token::holds_pending_syntax(s)
        }
        serde_json::Value::Array(items) => items.iter().any(holds_template_syntax),
        serde_json::Value::Object(map) => map.values().any(holds_template_syntax),
        _ => false,
    }
}

/// Whether a caller's file value is a template composition evaluates: a
/// string holding `{{ … }}` that is not a file reference. A reference's own
/// `{{VAR}}` environment interpolation is resolved by the caller projection,
/// from the request's environment, before anything is evaluated.
fn composed_template(value: &serde_json::Value) -> bool {
    value.as_str().is_some_and(|text| {
        crate::markdown::literal_token::holds_pending_syntax(text) && biscuit_file::FileReference::new(text).is_err()
    })
}

fn holds_pending_syntax(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(s) => crate::markdown::literal_token::holds_pending_syntax(s),
        serde_json::Value::Array(items) => items.iter().any(holds_pending_syntax),
        serde_json::Value::Object(map) => map.values().any(holds_pending_syntax),
        _ => false,
    }
}

/// Builds the validation instance and the composition-pending key set from
/// the document's current frontmatter.
///
/// Excludes `$schema` (a Darkmatter control key, not document data — this
/// must match `schemas::frontmatter_as_json`) and every key in
/// `options.exclude_keys` (DM1b: caller-owned control keys). Both the
/// coercion pass and the eager-`file` rewrite pass consume this same
/// instance construction so the two never diverge on which keys are in
/// scope.
fn build_validation_instance(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    data: &DataPaths,
) -> (serde_json::Value, std::collections::HashSet<String>) {
    let fm_map = markdown.frontmatter().as_map();
    let mut object = serde_json::Map::with_capacity(fm_map.len());
    let mut composition_pending = std::collections::HashSet::new();
    for (key, value) in fm_map {
        if key == "$schema" {
            continue;
        }
        if options.exclude_keys.contains(key) {
            continue;
        }
        if value_pending_composition(key, Some(value), data) {
            composition_pending.insert(key.clone());
        }
        object.insert(key.clone(), value.clone());
    }
    (serde_json::Value::Object(object), composition_pending)
}

/// Resolves JSON `pointer` against `frontmatter` to its top-level key, the
/// path of the deepest node that exists, and that node.
///
/// `None` when the pointer names no top-level key or the key is absent; a
/// deeper segment that does not exist stops the walk at its parent.
fn authored_node_at<'a>(
    pointer: &str,
    frontmatter: &'a indexmap::IndexMap<String, serde_json::Value>,
) -> Option<(String, Vec<ValuePathSegment>, &'a serde_json::Value)> {
    let mut segments = pointer
        .strip_prefix('/')?
        .split('/')
        .map(|segment| segment.replace("~1", "/").replace("~0", "~"));
    let key = segments.next().filter(|key| !key.is_empty())?;
    let mut node = frontmatter.get(&key)?;
    let mut path = vec![ValuePathSegment::Key(key.clone())];
    for segment in segments {
        let (child, step) = match node {
            serde_json::Value::Object(map) => match map.get(&segment) {
                Some(child) => (child, ValuePathSegment::Key(segment)),
                None => break,
            },
            serde_json::Value::Array(items) => {
                match segment.parse::<usize>().ok().and_then(|index| items.get(index).map(|item| (item, index))) {
                    Some((child, index)) => (child, ValuePathSegment::Index(index)),
                    None => break,
                }
            }
            _ => break,
        };
        node = child;
        path.push(step);
    }
    Some((key, path, node))
}

/// The JSON Pointer of a value path.
fn path_pointer(path: &[ValuePathSegment]) -> String {
    path.iter()
        .map(|segment| match segment {
            ValuePathSegment::Key(key) => format!("/{}", key.replace('~', "~0").replace('/', "~1")),
            ValuePathSegment::Index(index) => format!("/{index}"),
        })
        .collect()
}

fn top_level_pointer_segment(pointer: &str) -> Option<String> {
    let stripped = pointer.strip_prefix('/')?;
    let first = stripped.split('/').next()?;
    if first.is_empty() {
        return None;
    }
    Some(first.replace("~1", "/").replace("~0", "~"))
}

/// Determines the source path to report in validation errors.
///
/// Prefers the document's own source, falling back to the compose options
/// source. Returns `<stdin>` when no source is known.
///
/// ## Notes
///
/// The error variant carries a [`PathBuf`] because file sources dominate the
/// real-world usage. For non-file sources (`Url`, `Unknown`) the returned
/// `PathBuf` is constructed from the source's [`ComposeSource::display()`]
/// form and is semantically a *display carrier*, not a filesystem path —
/// renderers use [`Path::to_string_lossy`] to surface it, which is correct
/// for both file paths and the URL/`<stdin>` strings.
pub(crate) fn source_path(markdown: &Markdown, options: &crate::markdown::compose::ComposeRequest) -> PathBuf {
    fn carrier(source: &ComposeSource) -> Option<PathBuf> {
        match source {
            ComposeSource::Unknown => None,
            ComposeSource::File(p) => Some(p.clone()),
            // URL is wrapped in a PathBuf as a display carrier — the
            // rendered block reads it back via `to_string_lossy()`.
            ComposeSource::Url(_) => Some(PathBuf::from(source.display().as_ref())),
        }
    }

    markdown
        .source()
        .as_ref()
        .and_then(carrier)
        .or_else(|| carrier(&options.source))
        .unwrap_or_else(|| PathBuf::from(ComposeSource::Unknown.display().as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::ComposeOptions;

    /// Runs the stage under a test request for `options`.
    fn run(markdown: &mut Markdown, options: &ComposeOptions) -> MarkdownResult<()> {
        super::run(markdown, &crate::markdown::compose::test_request(options.clone()))
    }

    /// Runs the stage launched at the root of the checkout `repo`.
    fn run_in_checkout(markdown: &mut Markdown, options: &ComposeOptions, repo: &std::path::Path) -> MarkdownResult<()> {
        let launch = biscuit_file::FileResolutionContext::new(repo).with_repository_root(repo);
        super::run(markdown, &crate::markdown::compose::test_request_in(options.clone(), launch))
    }

    /// The text a selected file outside the launch checkout shows: its
    /// faithful absolute path.
    fn spelling(path: &std::path::Path) -> String {
        biscuit_file::faithful_path_text(path).expect("a Unicode fixture path")
    }
    use simplified_schema::{Constraint, PropertyAtom, PropertyDef, SchemaShape, SchemaRoot, SimplifiedType, TypeExpr};
    use indexmap::IndexMap;

    fn md_with_schema(yaml_body: &str) -> Markdown {
        let content = format!("---\n{yaml_body}---\nbody\n");
        content.as_str().into()
    }

    fn md_with_schema_and_source(yaml_body: &str, path: &std::path::Path) -> Markdown {
        let content = format!("---\n{yaml_body}---\nbody\n");
        let md: Markdown = content.as_str().into();
        md.with_source(ComposeSource::File(path.into()))
    }

    fn baseline_required_string(property: &str) -> SchemaRoot {
        let mut properties = IndexMap::new();
        properties.insert(
            property.into(),
            PropertyDef::Single(PropertyAtom {
                ty: TypeExpr::Primitive(SimplifiedType::String),
                is_array: false,
                constraints: vec![Constraint::Required],
                array_constraints: vec![],
                description: None,
            }),
        );
        SchemaRoot::Single(SchemaShape {
            properties,
            ..Default::default()
        })
    }

    // ── No-op cases ───────────────────────────────────────────────────

    #[test]
    fn no_schema_no_baseline_is_no_op() {
        let mut md = md_with_schema("name: alice\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
    }

    #[test]
    fn schema_root_search_needs_a_source_repository() {
        let repo = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        let request = biscuit_file::FileResolutionContext::new(repo.path())
            .with_repository_root(repo.path());
        let in_repo = request.for_source(repo.path().join("doc.md"));
        // A source the request accepted outside its tree keeps no
        // repository root, so it searches no schema roots even though the
        // request itself is inside a repository.
        let external = request.for_trusted_external_source(outside.path().join("note.md"));
        // A context without a repository root discovers nothing, even when
        // the document itself sits inside a repository.
        let unbounded = biscuit_file::FileResolutionContext::new(repo.path()).for_source(repo.path().join("doc.md"));

        assert!(searches_schema_roots(&in_repo));
        assert!(!searches_schema_roots(&external));
        assert!(!searches_schema_roots(&unbounded));
    }

    #[test]
    fn no_schema_no_baseline_downstream_stages_untouched() {
        let mut md = md_with_schema("title: Hello\n");
        let options = ComposeOptions::new();
        let result = run(&mut md, &options);
        assert!(result.is_ok());
        // Frontmatter should remain intact
        assert_eq!(
            md.frontmatter().as_map().get("title"),
            Some(&serde_json::json!("Hello"))
        );
    }

    // ── Deferred verdict ──────────────────────────────────────────────

    #[test]
    fn deferred_verdict_reports_no_problem() {
        let mut md = md_with_schema("$schema:\n  title: 'string(required)'\nother: stuff\n");
        let options = ComposeOptions::new().with_deferred_schema_verdict(true);
        assert!(
            run(&mut md, &options).is_ok(),
            "a pass that does not own the verdict reports no violation"
        );
    }

    #[test]
    fn deferred_verdict_still_coerces() {
        let mut md = md_with_schema("$schema:\n  enabled: boolean\nenabled: \"true\"\n");
        let options = ComposeOptions::new().with_deferred_schema_verdict(true);
        assert!(run(&mut md, &options).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("enabled"),
            Some(&serde_json::json!(true)),
            "coercion is unconditional; only the verdict is withheld"
        );
    }

    // ── Document $schema honored ──────────────────────────────────────

    #[test]
    fn document_schema_valid() {
        let mut md = md_with_schema("$schema:\n  title: 'string(required)'\ntitle: Hello\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
    }

    #[test]
    fn absent_optional_document_properties_are_never_written_and_reruns_are_stable() {
        let mut md = md_with_schema("$schema:\n  first: string\n  count: number\n");
        let options = ComposeOptions::new();

        assert!(run(&mut md, &options).is_ok());
        let first_pass = md.frontmatter().as_map().clone();
        assert!(!first_pass.contains_key("first"), "a declared name is not a written key");
        assert!(!first_pass.contains_key("count"));

        assert!(run(&mut md, &options).is_ok());
        assert_eq!(md.frontmatter().as_map(), &first_pass);
    }

    #[test]
    fn a_referenced_schema_s_absent_optional_property_is_never_written() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("schema.yaml"), "$schema:\n  optional: string\n")
            .unwrap();
        let doc_path = dir.path().join("doc.md");
        let mut md = md_with_schema_and_source("$schema: ./schema.yaml\n", &doc_path);
        let options = ComposeOptions::new().with_source_file(&doc_path);

        assert!(run(&mut md, &options).is_ok());
        assert!(!md.frontmatter().as_map().contains_key("optional"));
    }

    #[test]
    fn present_optional_values_are_preserved() {
        let cases = [
            ("null", serde_json::Value::Null),
            ("''", serde_json::json!("")),
            ("false", serde_json::json!(false)),
            ("0", serde_json::json!(0)),
            ("[]", serde_json::json!([])),
            ("{}", serde_json::json!({})),
        ];

        let dir = tempfile::tempdir().unwrap();
        let request = crate::markdown::compose::ComposeRequest::prepare(
            ComposeOptions::new(),
            &crate::markdown::compose::RequestSnapshot::new(dir.path()),
        )
        .unwrap();

        for (yaml, expected) in cases {
            let mut md = md_with_schema(&format!("$schema:\n  value: any\nvalue: {yaml}\n"));
            assert!(super::run(&mut md, &request).is_ok(), "value: {yaml}");
            assert_eq!(md.frontmatter().as_map().get("value"), Some(&expected));
        }
    }

    #[test]
    fn baseline_root_union_and_nested_properties_are_never_written() {
        let mut baseline_only = md_with_schema("title: hi\n");
        let baseline = SchemaRoot::Single({
            let mut shape = SchemaShape::new();
            shape.properties.insert(
                "baseline_optional".into(),
                PropertyDef::Single(PropertyAtom::bare(SimplifiedType::String)),
            );
            shape
        });
        let options = ComposeOptions::new().with_baseline_schema(baseline);
        assert!(run(&mut baseline_only, &options).is_ok());
        assert!(
            !baseline_only
                .frontmatter()
                .as_map()
                .contains_key("baseline_optional")
        );

        let mut root_union = md_with_schema(
            "$schema:\n  - first: string\n  - second: string\nkind: existing\n",
        );
        assert!(run(&mut root_union, &ComposeOptions::new()).is_ok());
        assert!(!root_union.frontmatter().as_map().contains_key("first"));
        assert!(!root_union.frontmatter().as_map().contains_key("second"));

        let mut nested = md_with_schema("$schema:\n  config:\n    child: string\nconfig: {}\n");
        assert!(run(&mut nested, &ComposeOptions::new()).is_ok());
        assert_eq!(
            nested.frontmatter().as_map().get("config"),
            Some(&serde_json::json!({}))
        );
    }

    #[test]
    fn defaulted_document_property_takes_its_default_rather_than_null() {
        let mut md = md_with_schema(
            "$schema:\n  mode:\n    - 'string(default(auto))'\n    - 'literal(auto; default(auto))'\n",
        );

        assert!(run(&mut md, &ComposeOptions::new()).is_ok());
        assert_eq!(md.frontmatter().as_map().get("mode"), Some(&serde_json::json!("auto")));
    }

    #[test]
    fn a_raw_json_schema_property_is_never_written() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("schema.json"),
            r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"optional":{"type":["string","null"]}}}"#,
        )
        .unwrap();
        let doc_path = dir.path().join("doc.md");
        let mut md = md_with_schema_and_source("$schema: ./schema.json\n", &doc_path);
        let options = ComposeOptions::new().with_source_file(&doc_path);

        assert!(run(&mut md, &options).is_ok());
        assert!(!md.frontmatter().as_map().contains_key("optional"));
    }

    #[test]
    fn a_trigger_payload_property_is_never_written() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        std::fs::create_dir_all(repo.path().join("schemas")).unwrap();
        std::fs::write(
            repo.path().join("schemas/test.trigger.yaml"),
            "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: payload.yaml\n",
        )
        .unwrap();
        std::fs::write(
            repo.path().join("schemas/payload.yaml"),
            "$schema:\n  trigger_optional: string\n",
        )
        .unwrap();
        let doc_path = repo.path().join("doc.md");
        let mut md = md_with_schema_and_source("prompt: hello\n", &doc_path);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_trigger_schemas(true);

        assert!(run(&mut md, &options).is_ok());
        assert!(!md.frontmatter().as_map().contains_key("trigger_optional"));
    }

    #[test]
    fn normal_darkmatter_baseline_does_not_flood_frontmatter() {
        let mut md = md_with_schema("$schema:\n  optional: string\ntitle: hi\n");
        let options = ComposeOptions::new().with_darkmatter_baseline_schema();

        assert!(run(&mut md, &options).is_ok());
        let map = md.frontmatter().as_map();
        assert!(!map.contains_key("optional"));
        assert_eq!(map.len(), 2, "only $schema and title remain");
    }

    #[test]
    fn document_schema_missing_required_fails() {
        let mut md = md_with_schema("$schema:\n  title: 'string(required)'\nother: stuff\n");
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, summary, .. } => {
                assert!(!problems.is_empty());
                assert_eq!(summary, "frontmatter did not satisfy the schema");
                assert!(problems.iter().any(|p| p.property.as_deref() == Some("title")));
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
        assert!(!md.frontmatter().as_map().contains_key("title"));
    }

    #[test]
    fn document_schema_number_coerces_to_string_and_writes_back() {
        // `42` against a `string` field is coercible (`42` -> `"42"`), so under
        // coercion this now validates AND the stored value is the string "42".
        let mut md = md_with_schema("$schema:\n  spec: 'string(required)'\nspec: 42\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("42"))
        );
    }

    #[test]
    fn document_schema_uncoercible_type_still_fails() {
        // An array against a `string` field is outside the coercion matrix, so
        // coercion never masks it — the type problem must still be reported.
        let mut md = md_with_schema("$schema:\n  spec: 'string(required)'\nspec:\n  - a\n  - b\n");
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(!problems.is_empty());
                assert!(
                    problems.iter().any(|p| p.path == "/spec"),
                    "expected problem on /spec, got {problems:?}"
                );
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
        // Write-back must not have partially mutated the uncoercible value.
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!(["a", "b"]))
        );
    }

    // ── Coercion write-back ───────────────────────────────────────────

    #[test]
    fn write_back_produces_real_boolean() {
        // Post-interpolation literal form: the resolved string "true" against a
        // `boolean` field is coerced and written back as a real JSON bool.
        let mut md = md_with_schema("$schema:\n  has_spec: boolean\nhas_spec: \"true\"\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("has_spec"),
            Some(&serde_json::json!(true))
        );
    }

    #[test]
    fn write_back_produces_real_number() {
        let mut md = md_with_schema("$schema:\n  n: number\nn: \"42\"\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("n"),
            Some(&serde_json::json!(42))
        );
    }

    #[test]
    fn write_back_serializes_native_value_for_yaml_content_format() {
        // A native mapping under a `yaml` content-format field is serialized to
        // its YAML string and written back (the write-back is the only surface
        // that exposes the serialized form; validation-only stays non-mutating).
        let mut md =
            md_with_schema("$schema:\n  frontmatter: yaml\nfrontmatter:\n  title: Foo\n  n: 1\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let stored = md.frontmatter().as_map().get("frontmatter").cloned();
        let yaml = match stored {
            Some(serde_json::Value::String(yaml)) => yaml,
            other => panic!("expected a serialized YAML string, got {other:?}"),
        };
        // The written-back string parses back to the original native mapping.
        let round_trip: serde_json::Value = biscuit_file::Yaml::from_str(&yaml)
            .expect("valid yaml")
            .as_json()
            .expect("as_json");
        assert_eq!(round_trip, serde_json::json!({ "title": "Foo", "n": 1 }));
    }

    #[test]
    fn write_back_handles_root_union() {
        // Mirrors prompts/implement.md: a 3-arm root union where every arm types
        // `has_*` as boolean. Frontmatter holds them as strings; after run they
        // must be stored as real booleans.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 - review: string(required)\n\
             \x20   has_spec: boolean\n\
             \x20   has_plan: boolean\n\
             \x20   has_review: boolean\n\
             \x20 - spec: string(required)\n\
             \x20   has_spec: boolean\n\
             \x20   has_plan: boolean\n\
             \x20   has_review: boolean\n\
             \x20 - plan: string(required)\n\
             \x20   has_spec: boolean\n\
             \x20   has_plan: boolean\n\
             \x20   has_review: boolean\n\
             spec: design.md\n\
             has_spec: \"true\"\n\
             has_plan: \"false\"\n\
             has_review: \"false\"\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let fm = md.frontmatter();
        let map = fm.as_map();
        assert_eq!(map.get("has_spec"), Some(&serde_json::json!(true)));
        assert_eq!(map.get("has_plan"), Some(&serde_json::json!(false)));
        assert_eq!(map.get("has_review"), Some(&serde_json::json!(false)));
    }

    #[test]
    fn write_back_skips_shell_pending_value() {
        // A `$(...)`-bearing typed value is deferred (run returns Ok) AND left
        // untouched so its literal form survives into shell expansion.
        let mut md = md_with_schema("$schema:\n  n: number\nn: \"$(echo 1)\"\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("n"),
            Some(&serde_json::json!("$(echo 1)"))
        );
    }

    #[test]
    fn write_back_skips_template_pending_value() {
        // A typed value still holding an unresolved `{{ ... }}` template is
        // deferred (run returns Ok) AND left untouched, so the template survives
        // to be resolved and re-validated after shell expansion. This mirrors a
        // frontmatter expression that could not evaluate during the pre-shell
        // interpolation pass because it transitively references a `$(...)` value
        // — e.g. `spec: "{{ file_exists(possible_spec) ? possible_spec : '' }}"`
        // where `possible_spec` resolves from a `$(dirname ...)` field.
        let mut md = md_with_schema("$schema:\n  n: number\nn: \"{{ some_expr }}\"\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("n"),
            Some(&serde_json::json!("{{ some_expr }}"))
        );
    }

    #[test]
    fn write_back_root_union_defers_pending_and_coerces_sibling() {
        // A root-union arm declares both a shell-pending typed field (`n:
        // number`) and a non-shell boolean (`flag`). The pending `n` must be
        // deferred (left as its literal `$(...)` form, run returns Ok) while the
        // non-shell `flag` still coerces and is written back as a real bool —
        // even though `n` keeps the raw arm candidate from validating.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 - kind: string(required)\n\
             \x20   n: number\n\
             \x20   flag: boolean\n\
             \x20 - other: string(required)\n\
             kind: implement\n\
             n: \"$(echo 1)\"\n\
             flag: \"false\"\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let fm = md.frontmatter();
        let map = fm.as_map();
        assert_eq!(map.get("flag"), Some(&serde_json::json!(false)));
        assert_eq!(map.get("n"), Some(&serde_json::json!("$(echo 1)")));
    }

    // ── Baseline merging ──────────────────────────────────────────────

    #[test]
    fn baseline_applies_when_document_has_no_schema() {
        let mut md = md_with_schema("title: hi\n");
        let options = ComposeOptions::new().with_baseline_schema(baseline_required_string("owner"));
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(problems.iter().any(|p| p.property.as_deref() == Some("owner")));
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    #[test]
    fn baseline_applies_when_document_has_no_schema_and_valid() {
        let mut md = md_with_schema("owner: alice\n");
        let options = ComposeOptions::new().with_baseline_schema(baseline_required_string("owner"));
        assert!(run(&mut md, &options).is_ok());
    }

    #[test]
    fn baseline_merges_with_document_schema() {
        let mut md = md_with_schema("$schema:\n  title: 'string(required)'\ntitle: hi\n");
        let options = ComposeOptions::new().with_baseline_schema(baseline_required_string("owner"));
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(problems.iter().any(|p| p.property.as_deref() == Some("owner")));
                // Document schema property should not be reported as missing
                assert!(!problems.iter().any(|p| p.property.as_deref() == Some("title")));
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    #[test]
    fn document_wins_when_both_declare_same_property() {
        // Baseline says `spec` is required string; document says `spec` is number.
        // Document wins, so `spec: 42` should validate successfully.
        let mut baseline_props = IndexMap::new();
        baseline_props.insert(
            "spec".into(),
            PropertyDef::Single(PropertyAtom {
                ty: TypeExpr::Primitive(SimplifiedType::String),
                is_array: false,
                constraints: vec![Constraint::Required],
                array_constraints: vec![],
                description: None,
            }),
        );
        let baseline = SchemaRoot::Single(SchemaShape {
            properties: baseline_props,
            ..Default::default()
        });

        let mut md = md_with_schema("$schema:\n  spec: 'number(required)'\nspec: 42\n");
        let options = ComposeOptions::new().with_baseline_schema(baseline);
        assert!(run(&mut md, &options).is_ok());
    }

    // ── Override interaction ──────────────────────────────────────────

    #[test]
    fn set_override_can_fix_validation_failure() {
        // Set overrides are applied by the pipeline before schema_validation::run
        // is called. To unit-test the interaction, we manually apply the override
        // to the frontmatter and then call run.
        let mut md = md_with_schema("$schema:\n  spec: 'string(min(1);required)'\nspec: \"\"\n");
        md.frontmatter_mut()
            .as_map_mut()
            .insert("spec".into(), serde_json::json!("design.md"));
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
    }

    #[test]
    fn set_override_can_introduce_validation_failure() {
        // Set overrides are applied by the pipeline before schema_validation::run
        // is called. To unit-test the interaction, we manually apply the override
        // to the frontmatter and then call run.
        let mut md = md_with_schema("$schema:\n  spec: 'string(min(1);required)'\nspec: 'design.md'\n");
        md.frontmatter_mut()
            .as_map_mut()
            .insert("spec".into(), serde_json::json!(""));
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(problems.iter().any(|p| p.path == "/spec"));
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    // ── Error path and description ────────────────────────────────────

    #[test]
    fn error_includes_document_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.md");
        let mut md = md_with_schema_and_source(
            "$schema:\n  title: 'string(required)'\nother: stuff\n",
            &path,
        );
        let options = ComposeOptions::new().with_source_file(&path);
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { path: err_path, .. } => {
                assert_eq!(err_path, path);
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    #[test]
    fn error_includes_description_when_present() {
        let mut md = md_with_schema(
            "$schema:\n  title: 'string(required)'\ndescription: My doc\nother: stuff\n",
        );
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed {
                description: Some(desc),
                ..
            } => {
                assert_eq!(&*desc, "My doc");
            }
            other => panic!("expected SchemaValidationFailed with description, got {other:?}"),
        }
    }

    // ── Shell-dependent deferral gating ───────────────────────────────

    #[test]
    fn shell_dependent_problem_deferred_when_shell_expansion_enabled() {
        // `spec` holds a `$(...)` value and shell expansion is enabled (the
        // default), so the type violation is deferred to post-shell
        // re-validation and run returns Ok.
        let mut md = md_with_schema("$schema:\n  spec: 'number(required)'\nspec: \"$(echo 1)\"\n");
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
    }

    /// The paths of the problems `run` reports for `yaml`, or `None` when it
    /// passes.
    fn reported_paths(yaml: &str) -> Option<Vec<String>> {
        let mut md = md_with_schema(yaml);
        match run(&mut md, &ComposeOptions::new()) {
            Ok(()) => None,
            Err(MarkdownError::SchemaValidationFailed { problems, .. }) => {
                Some(problems.into_iter().map(|p| p.path).collect())
            }
            Err(other) => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    #[test]
    fn nested_template_defers_only_its_own_path_before_shell() {
        let paths = reported_paths(
            "$schema:\n  cfg: \"{ counts: number[] }\"\ncfg:\n  counts: [three, \"{{ x }}\"]\n",
        )
        .expect("the literal sibling is judged");
        assert_eq!(paths, vec!["/cfg/counts/0".to_string()]);
    }

    #[test]
    fn nested_template_alone_is_deferred_before_shell() {
        assert_eq!(
            reported_paths("$schema:\n  cfg: \"{ counts: number[] }\"\ncfg:\n  counts: [3, \"{{ x }}\"]\n"),
            None,
            "the template's own problem waits for interpolation pass 2"
        );
    }

    #[test]
    fn literal_sibling_of_deferred_operand_is_reported_before_shell() {
        let paths = reported_paths(
            "$schema:\n  ops: \"{ min: tuple([number(deferred), number(deferred)]) }\"\n\
             ops:\n  min: [three, \"{{ x }}\"]\n",
        )
        .expect("the literal operand is judged");
        assert_eq!(paths, vec!["/ops/min/0".to_string()]);
    }

    #[test]
    fn problem_on_ancestor_of_template_is_deferred_before_shell() {
        // `counts` is too long, and only the template element can change; the
        // problem lands on the list itself, which holds the template.
        assert_eq!(
            reported_paths("$schema:\n  cfg: \"{ counts: number[](max(1)) }\"\ncfg:\n  counts: [3, 4]\n"),
            Some(vec!["/cfg/counts".to_string()]),
            "the constraint reports on the list"
        );
        assert_eq!(
            reported_paths(
                "$schema:\n  cfg: \"{ counts: number[](max(1)) }\"\n\
                 cfg:\n  counts: [3, \"{{ x }}\"]\n"
            ),
            None
        );
    }

    #[test]
    fn caller_owned_defers_only_pending_paths() {
        let frontmatter: IndexMap<String, serde_json::Value> = [(
            "cfg".to_string(),
            serde_json::json!({ "counts": ["three", "$(echo 1)"], "name": "{{ x }}" }),
        )]
        .into_iter()
        .collect();
        let data = DataPaths::default();
        let deferral = PendingDeferral::CallerOwned;

        let defers = |path: &str, code: ValidationProblemCode| {
            let problem = ValidationProblem {
                validator_words_end: None,
                supplier: None,
                hint: None,
                path: path.to_string(),
                message: String::new(),
                kind: ValidationProblemKind::Type,
                property: None,
                line: None,
                column: None,
                arm_index: None,
                description: None,
                code,
                instance_path: simplified_schema::JsonPointer::parse(path),
                schema_path: None,
                offending_property: None,
                offending_properties: Vec::new(),
                file_reference: None,
                caller_file: None,
                evidence: None,
                default: None,
            };
            deferral.defers_problem(&problem, &[], &frontmatter, &data)
        };
        let type_mismatch = ValidationProblemCode::TypeMismatch;

        assert!(!defers("/cfg/counts/0", type_mismatch));
        assert!(defers("/cfg/counts/1", type_mismatch));
        assert!(defers("/cfg/name", type_mismatch));
        assert!(defers("/cfg/counts", type_mismatch));
        assert!(defers("/cfg/missing", type_mismatch), "an absent node falls back to its parent");
        assert!(
            !defers("/cfg/missing", ValidationProblemCode::MissingRequired),
            "rendering a value never supplies a missing key"
        );
        assert!(
            !defers("/cfg", ValidationProblemCode::UnknownKey),
            "rendering a value never removes an unknown key"
        );
        assert!(!defers("/absent", type_mismatch));
        assert!(!defers("", type_mismatch));
    }

    #[test]
    fn shell_dependent_problem_not_deferred_when_shell_expansion_disabled() {
        // Same document, but FrontmatterShellExpansion is disabled. Nothing
        // downstream will expand or re-validate `spec`, so the schema
        // violation must be reported rather than silently deferred.
        let mut md = md_with_schema("$schema:\n  spec: 'number(required)'\nspec: \"$(echo 1)\"\n");
        let options = ComposeOptions::new().disable(ComposeOperation::FrontmatterShellExpansion);
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(
                    problems.iter().any(|p| p.path == "/spec"),
                    "expected problem on /spec, got {problems:?}"
                );
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    #[test]
    fn schema_preparation_error_carries_message() {
        // An invalid baseline schema triggers a preparation error.
        // We use with_baseline_schema which already validates the schema,
        // so we construct an invalid one indirectly by passing something
        // that will fail at validation time. A simpler approach: use a
        // malformed inline schema in the document.
        let mut md = md_with_schema("$schema: 42\n");
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, summary, .. } => {
                assert!(problems.is_empty());
                assert!(
                    summary.contains("schema could not be prepared"),
                    "expected preparation summary, got: {summary}"
                );
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    #[test]
    fn schema_preparation_error_preserves_source_chain() {
        use std::error::Error;

        // A malformed inline `$schema` (an integer, not a mapping/sequence/
        // string) fails during schema preparation. The compose error must
        // expose the underlying `SchemaError` via `Error::source()` so
        // programmatic callers can recover and inspect the original cause
        // rather than only reading the formatted summary.
        let mut md = md_with_schema("$schema: 42\n");
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();

        let source = err
            .source()
            .expect("preparation failure should expose a source error");
        let schema_err = source
            .downcast_ref::<simplified_schema::SchemaError>()
            .expect("source should downcast to SchemaError");
        assert!(
            matches!(
                schema_err,
                simplified_schema::SchemaError::FrontmatterShape { .. }
            ),
            "expected FrontmatterShape, got {schema_err:?}"
        );
    }

    #[test]
    fn validation_failure_has_no_source_chain() {
        use std::error::Error;

        // A successfully prepared schema that the frontmatter simply does not
        // satisfy carries its detail in `problems`, not an upstream
        // `SchemaError`. `Error::source()` must be `None` so callers can
        // distinguish "schema could not be prepared" from "frontmatter did
        // not satisfy the prepared schema".
        let mut md = md_with_schema("$schema:\n  title: 'string(required)'\nother: stuff\n");
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        assert!(err.source().is_none(), "validation failure should have no source");
    }

    // ── Inline object coercion (Phase 2) ─────────────────────────────────

    #[test]
    fn inline_object_nested_scalar_coercion() {
        // `enabled: "true"` against `boolean` and `retries: "3"` against
        // `number` are coerced through the inline object fragment.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 config: \"{ enabled: boolean, retries: number }\"\n\
             config:\n\
             \x20 enabled: \"true\"\n\
             \x20 retries: \"3\"\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let map = md.frontmatter().as_map();
        let config = map.get("config").expect("config written back");
        assert_eq!(config["enabled"], serde_json::json!(true));
        assert_eq!(config["retries"], serde_json::json!(3));
    }

    #[test]
    fn inline_object_mixed_opaque_sibling_still_coerces_recognized_field() {
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 config: \"{ enabled: boolean, metadata: object }\"\n\
             config:\n\
             \x20 enabled: \"true\"\n\
             \x20 metadata:\n\
             \x20   source: user\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let config = &md.frontmatter().as_map()["config"];
        assert_eq!(config["enabled"], serde_json::json!(true));
        assert_eq!(config["metadata"], serde_json::json!({ "source": "user" }));
    }

    #[test]
    fn inline_object_array_nested_coercion() {
        // Each array item's nested scalar is converted independently; the
        // `numberlike` field is validated and kept as written.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 authors: \"{ active: boolean, score: number, code: numberlike }[]\"\n\
             authors:\n\
             \x20 - active: \"true\"\n\
             \x20   score: \"4.5\"\n\
             \x20   code: \"02134\"\n\
             \x20 - active: \"False\"\n\
             \x20   score: \"-2\"\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let authors = &md.frontmatter().as_map()["authors"];
        assert_eq!(authors[0]["active"], serde_json::json!(true));
        assert_eq!(authors[0]["score"], serde_json::json!(4.5));
        assert_eq!(authors[0]["code"], serde_json::json!("02134"));
        assert_eq!(authors[1]["active"], serde_json::json!(false));
        assert_eq!(authors[1]["score"], serde_json::json!(-2));
    }

    #[test]
    fn inline_object_array_mixed_opaque_sibling_still_coerces_recognized_field() {
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 authors: \"{ active: boolean, metadata: object }[]\"\n\
             authors:\n\
             \x20 - active: \"true\"\n\
             \x20   metadata:\n\
             \x20     role: admin\n\
             \x20 - active: \"false\"\n\
             \x20   metadata:\n\
             \x20     role: reader\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let authors = &md.frontmatter().as_map()["authors"];
        assert_eq!(authors[0]["active"], serde_json::json!(true));
        assert_eq!(authors[1]["active"], serde_json::json!(false));
        assert_eq!(authors[0]["metadata"], serde_json::json!({ "role": "admin" }));
    }

    #[test]
    fn inline_object_uncoercible_value_left_alone() {
        // An array nested inside an inline object property that declares
        // `string` is outside the matrix; coercion must not touch it and
        // validation still fails.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 config: \"{ name: string(required) }\"\n\
             config:\n\
             \x20 name:\n\
             \x20   - Ada\n\
             \x20   - Lovelace\n",
        );
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(
                    problems
                        .iter()
                        .any(|p| p.path == "/config" || p.path.contains("/name")),
                    "expected a problem under /config or /config/name, got {problems:?}"
                );
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
        // The value is not coerced (array is outside the matrix), so it
        // survives unchanged for the validator to reject.
        let config = &md.frontmatter().as_map()["config"];
        assert_eq!(config["name"], serde_json::json!(["Ada", "Lovelace"]));
    }

    #[test]
    fn inline_object_unambiguous_union_coercion() {
        // `metadata: [inline-object, string]` with a value that satisfies
        // exactly one arm after coercion. The inline object arm wins and the
        // nested string coerces to a number; the original value is replaced.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 metadata:\n\
             \x20   - \"{ key: string(required), count: number }\"\n\
             \x20   - string\n\
             metadata:\n\
             \x20   key: visits\n\
             \x20   count: \"42\"\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let metadata = &md.frontmatter().as_map()["metadata"];
        assert_eq!(metadata["key"], serde_json::json!("visits"));
        assert_eq!(metadata["count"], serde_json::json!(42));
    }

    #[test]
    fn inline_object_union_with_opaque_sibling_coerces_recognized_field() {
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 metadata:\n\
             \x20   - \"{ kind: string(required), enabled: boolean(required), details: object(required) }\"\n\
             \x20   - string\n\
             metadata:\n\
             \x20 kind: config\n\
             \x20 enabled: \"true\"\n\
             \x20 details:\n\
             \x20   source: user\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        let metadata = &md.frontmatter().as_map()["metadata"];
        assert_eq!(metadata["enabled"], serde_json::json!(true));
        assert_eq!(metadata["kind"], serde_json::json!("config"));
        assert_eq!(metadata["details"], serde_json::json!({ "source": "user" }));
    }

    #[test]
    fn inline_object_zero_match_union_coercion() {
        // An object value that no arm can accept — the inline object arm
        // needs `{key, count}` and the string arm needs a string. An array
        // value satisfies neither, so per-arm coercion yields no candidates
        // and the original value is left untouched; normal validation then
        // reports the failure.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 metadata:\n\
             \x20   - \"{ key: string(required), count: number }\"\n\
             \x20   - string\n\
             metadata:\n\
             \x20 - a\n\
             \x20 - b\n",
        );
        let options = ComposeOptions::new();
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(!problems.is_empty(), "expected at least one problem");
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
        // The original array survives untouched — no coercion happened.
        assert_eq!(
            md.frontmatter().as_map()["metadata"],
            serde_json::json!(["a", "b"])
        );
    }

    #[test]
    fn inline_object_ambiguous_union_coercion_leaves_value_alone() {
        // `42` (a number) coerces to `"42"` (string) and validates against
        // both arms after coercion — the number arm accepts `42` directly
        // and the string arm accepts `"42"`. Per-arm coercion sees two
        // matching arms, leaves the value untouched (no guessing), and
        // normal validation runs against the unchanged `42`.
        let mut md = md_with_schema(
            "$schema:\n\
             \x20 count:\n\
             \x20   - number\n\
             \x20   - string\n\
             count: \"42\"\n",
        );
        let options = ComposeOptions::new();
        assert!(run(&mut md, &options).is_ok());
        // `"42"` was unambiguous against the string arm AND ambiguous with
        // the number arm (`"42"` coerces to 42, which matches number), so
        // both arms validate; coercion bails out and the value is left
        // alone. The string arm still validates the original `"42"`, so
        // the document is valid.
        assert_eq!(
            md.frontmatter().as_map()["count"],
            serde_json::json!("42")
        );
    }

    // ── Motivating case: lazy `file` output + eager `file` input ──────

    #[test]
    fn motivating_lazy_plan_composes_while_eager_review_present() {
        // Mirrors `sniff/prompts/plan-review-implementation.md` post-migration:
        // `review` is an eager INPUT that must exist; `plan` is a lazy OUTPUT
        // path this run is about to create. With the review file present and
        // `plan` naming a not-yet-existing path, schema validation must pass —
        // lazy `file` never checks existence, while eager `review` resolves
        // explicitly source-relative to the present review file.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("design-review.md"), b"# review\n").unwrap();
        let doc_path = dir.path().join("prompt.md");
        let mut md = md_with_schema_and_source(
            "$schema:\n\
             \x20 review: 'file(eager; required; match(**/*review*.md))'\n\
             \x20 plan: 'file'\n\
             \x20 iteration: 'number'\n\
             review: design-review.md\n\
             plan: plan-1.md\n\
             iteration: 1\n",
            &doc_path,
        );
        let options = ComposeOptions::new().with_source_file(&doc_path);
        assert!(
            run(&mut md, &options).is_ok(),
            "lazy `plan` output path must compose even though it does not exist \
             yet, while eager `review` resolves to the present review file",
        );
    }

    #[test]
    fn motivating_missing_eager_review_still_fails() {
        // The companion: with the eager `review` input absent from disk, schema
        // validation still fails on `/review` — `eager` restores the existence
        // check the default lazy `file` no longer performs. `plan` remains a
        // lazy output and is not the cause of the failure.
        let dir = tempfile::tempdir().unwrap();
        let doc_path = dir.path().join("prompt.md");
        let mut md = md_with_schema_and_source(
            "$schema:\n\
             \x20 review: 'file(eager; required; match(**/*review*.md))'\n\
             \x20 plan: 'file'\n\
             \x20 iteration: 'number'\n\
             review: missing-review.md\n\
             plan: plan-1.md\n\
             iteration: 1\n",
            &doc_path,
        );
        let options = ComposeOptions::new().with_source_file(&doc_path);
        let err = run(&mut md, &options).unwrap_err();
        match err {
            MarkdownError::SchemaValidationFailed { problems, .. } => {
                assert!(
                    problems.iter().any(|p| p.path == "/review"),
                    "expected an existence problem on /review, got {problems:?}",
                );
                assert!(
                    !problems.iter().any(|p| p.path == "/plan"),
                    "lazy `plan` must not contribute a problem, got {problems:?}",
                );
            }
            other => panic!("expected SchemaValidationFailed, got {other:?}"),
        }
    }

    // ── DM1b: deferred keys excluded from user schema validation ─────

    fn baseline_two_string_properties(
        required: &str,
        optional: &str,
    ) -> SchemaRoot {
        let mut properties = IndexMap::new();
        properties.insert(
            required.into(),
            PropertyDef::Single(PropertyAtom {
                ty: TypeExpr::Primitive(SimplifiedType::String),
                is_array: false,
                constraints: vec![Constraint::Required],
                array_constraints: vec![],
                description: None,
            }),
        );
        properties.insert(
            optional.into(),
            PropertyDef::Single(PropertyAtom {
                ty: TypeExpr::Primitive(SimplifiedType::String),
                is_array: false,
                constraints: vec![],
                array_constraints: vec![],
                description: None,
            }),
        );
        SchemaRoot::Single(SchemaShape {
            properties,
            ..Default::default()
        })
    }

    #[test]
    fn deferred_key_with_lifecycle_syntax_not_rejected_by_user_schema() {
        // A deferred lifecycle key containing `{{err.msg}}` would fail a string
        // schema check if validated, but DM1b skips it.
        let mut md = md_with_schema(
            "name: my-prompt\n\
             failure:\n\
             \x20 message: \"{{err.msg}}\"\n",
        );
        let options = ComposeOptions::new()
            .with_baseline_schema(baseline_two_string_properties("name", "failure"))
            .with_exclude_keys(["failure"]);
        let result = run(&mut md, &options);
        assert!(
            result.is_ok(),
            "deferred key should not be schema-validated: {:?}",
            result.err()
        );
        // The ordinary `name` key still validates fine.
    }

    #[test]
    fn ordinary_schema_validation_runs_alongside_deferred_key() {
        // `name` is required by the baseline schema but missing from the
        // document; `failure` is deferred. The missing-required violation on
        // the non-deferred key must still be reported.
        let mut md = md_with_schema(
            "failure:\n\
             \x20 message: \"{{err.msg}}\"\n",
        );
        let options = ComposeOptions::new()
            .with_baseline_schema(baseline_two_string_properties("name", "failure"))
            .with_exclude_keys(["failure"]);
        let result = run(&mut md, &options);
        assert!(
            result.is_err(),
            "missing required 'name' must still be reported alongside a deferred key"
        );
    }

    #[test]
    fn deferred_key_not_coerced_by_schema() {
        // A deferred key's value must not be coerced — it stays raw.
        let mut md = md_with_schema(
            "failure:\n\
             \x20 flag: \"true\"\n",
        );
        let options = ComposeOptions::new()
            .with_baseline_schema(baseline_required_string("failure"))
            .with_exclude_keys(["failure"]);
        let _ = run(&mut md, &options);
        // The deferred key's nested "flag" stays as the string "true",
        // not coerced to a boolean.
        let failure = md.frontmatter().as_map().get("failure").expect("present");
        assert_eq!(failure.get("flag"), Some(&serde_json::json!("true")));
    }

    // ── Phase 3: eager-`file` value normalization write-back ──────────

    /// The prompt lives in `area/` and references a file beside it; the
    /// effective value shows the file's path in the launch checkout.
    #[test]
    fn eager_file_value_rewritten_to_repo_relative_after_run() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        std::fs::create_dir_all(repo.path().join("area")).unwrap();
        std::fs::write(repo.path().join("area/spec.md"), "# Spec\n").unwrap();
        let doc_path = repo.path().join("area/prompt.md");
        let mut md = md_with_schema_and_source(
            "$schema:\n  spec: 'file(eager; required)'\nspec: ./spec.md\n",
            &doc_path,
        );
        let options = ComposeOptions::new().with_source_file(&doc_path);
        assert!(run_in_checkout(&mut md, &options, repo.path()).is_ok());
        // The raw `./spec.md` shows its launch-checkout path.
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("area/spec.md")),
        );
    }

    /// Idempotence at the compose level (Decision #6): running the stage on
    /// an already-rewritten value is a fixpoint — the stored value does not
    /// drift across runs. The checkout-relative value resolves to the same
    /// file on the second pass through the launch-area fallback.
    #[test]
    fn eager_file_rewrite_is_idempotent_across_runs() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        std::fs::create_dir_all(repo.path().join("area")).unwrap();
        std::fs::write(repo.path().join("area/spec.md"), "# Spec\n").unwrap();
        let doc_path = repo.path().join("area/prompt.md");
        let mut md = md_with_schema_and_source(
            "$schema:\n  spec: 'file(eager; required)'\nspec: ./spec.md\n",
            &doc_path,
        );
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(repo.path().to_path_buf());
        assert!(run_in_checkout(&mut md, &options, repo.path()).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("area/spec.md")),
        );
        // Re-run on the persisted (rewritten) value — it must not change.
        assert!(run_in_checkout(&mut md, &options, repo.path()).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("area/spec.md")),
            "re-running the stage on a rewritten value must be a fixpoint",
        );
    }

    /// A `$(...)`-pending eager-`file` value is left verbatim by the rewrite
    /// (Decision #4) — its literal form survives into shell expansion, where
    /// the post-shell re-validation will handle it.
    #[test]
    fn eager_file_rewrite_skips_pending_value() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let doc_path = repo.path().join("prompt.md");
        let mut md = md_with_schema_and_source(
            "$schema:\n  spec: 'file(eager; required)'\nspec: \"$(echo spec.md)\"\n",
            &doc_path,
        );
        let options = ComposeOptions::new().with_source_file(&doc_path);
        assert!(run(&mut md, &options).is_ok(), "pending value is deferred");
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("$(echo spec.md)")),
            "pending eager-file value must be left verbatim",
        );
    }

    /// A lazy (bare) `file` property is never rewritten even when its value
    /// happens to resolve to an existing file (Decision #1: only the eager
    /// marker triggers).
    #[test]
    fn lazy_file_value_not_rewritten_by_compose() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let doc_path = repo.path().join("prompt.md");
        let mut md = md_with_schema_and_source(
            "$schema:\n  spec: 'file'\nspec: ./spec.md\n",
            &doc_path,
        );
        let options = ComposeOptions::new().with_source_file(&doc_path);
        assert!(run(&mut md, &options).is_ok());
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("./spec.md")),
            "lazy `file` value must be left verbatim",
        );
    }

    #[test]
    fn eager_file_set_override_resolves_from_the_callers_launch_area() {
        let dir = tempfile::tempdir().unwrap();
        let document_dir = dir.path().join("document");
        let launch_dir = dir.path().join("launch");
        std::fs::create_dir_all(&document_dir).unwrap();
        std::fs::create_dir_all(&launch_dir).unwrap();
        let resolved = launch_dir.join("spec.md");
        std::fs::write(&resolved, "# Spec\n").unwrap();
        let doc_path = document_dir.join("prompt.md");
        let content = "---\n$schema:\n  spec: 'file(eager; required)'\nspec: authored.md\n---\nspec says: {{ spec }}\n";
        let md: Markdown = content.into();
        let md = md.with_source(ComposeSource::File(doc_path.clone()));
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!(spelling(&resolved))),
        );
        assert_eq!(
            composed.content(),
            format!(
                "spec says: {}",
                resolved.to_string_lossy().replace('\\', "/")
            ),
            "Markdown presentation uses forward slashes without changing effective frontmatter",
        );
    }

    #[test]
    fn eager_file_set_override_keeps_launch_area_across_target_repository_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let launch_repo = dir.path().join("launch-repo");
        let target_repo = dir.path().join("target-repo");
        std::fs::create_dir_all(launch_repo.join(".git")).unwrap();
        std::fs::create_dir_all(target_repo.join(".git")).unwrap();
        let resolved = launch_repo.join("spec.md");
        std::fs::write(&resolved, "# Spec\n").unwrap();
        let doc_path = target_repo.join("prompt.md");

        for schema in ["file(required;eager)", "'file(required;eager)'"] {
            let md = md_with_schema_and_source(
                &format!("$schema:\n  spec: {schema}\nspec: authored.md\n"),
                &doc_path,
            );
            let target_context = biscuit_file::FileResolutionContext::new(&target_repo)
                .with_repository_root(&target_repo)
                .with_source_path(&doc_path);
            let options = ComposeOptions::new()
                .with_source_file(&doc_path)
                .with_file_ref_fallback_dir(&launch_repo)
                .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));

            let (composed, _) = md.compose_with(&crate::markdown::compose::test_request_in(options, target_context)).unwrap();
            assert_eq!(
                composed.frontmatter().as_map().get("spec"),
                Some(&serde_json::json!(spelling(&resolved))),
                "caller-originated `spec.md` must stay anchored to the launch area for {schema}",
            );
        }
    }

    #[test]
    fn eager_file_array_set_override_resolves_each_launch_area_value() {
        let dir = tempfile::tempdir().unwrap();
        let document_dir = dir.path().join("document");
        let launch_dir = dir.path().join("launch");
        std::fs::create_dir_all(&document_dir).unwrap();
        std::fs::create_dir_all(&launch_dir).unwrap();
        let first = launch_dir.join("first.md");
        let second = launch_dir.join("second.md");
        std::fs::write(&first, "# First\n").unwrap();
        std::fs::write(&second, "# Second\n").unwrap();
        let doc_path = document_dir.join("prompt.md");
        let content = "---\n$schema:\n  specs: 'file(eager)[]'\nspecs: []\n---\nfirst: {{ specs[0] }}\n";
        let md: Markdown = content.into();
        let md = md.with_source(ComposeSource::File(doc_path.clone()));
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "specs": ["first.md", "second.md"] }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("specs"),
            Some(&serde_json::json!([
                spelling(&first),
                spelling(&second),
            ])),
        );
        assert_eq!(
            composed.content(),
            format!(
                "first: {}",
                first.to_string_lossy().replace('\\', "/")
            ),
            "indexed eager-file presentation uses forward slashes without changing the native array",
        );
    }

    #[test]
    fn ordinary_string_set_override_is_not_treated_as_a_file_reference() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("launch");
        std::fs::create_dir_all(&launch_dir).unwrap();
        std::fs::write(launch_dir.join("spec.md"), "# Spec\n").unwrap();
        let doc_path = dir.path().join("prompt.md");
        let md = md_with_schema_and_source(
            "$schema:\n  label: 'string(required)'\nlabel: authored\n",
            &doc_path,
        );
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "label": "spec.md" }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("label"),
            Some(&serde_json::json!("spec.md")),
        );
    }

    #[test]
    fn lazy_file_set_override_materializes_the_unprobed_launch_candidate() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("launch");
        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&launch_dir).unwrap();
        std::fs::create_dir_all(&target_dir).unwrap();
        std::fs::write(target_dir.join("spec.md"), "target copy").unwrap();
        let doc_path = target_dir.join("prompt.md");
        let md = md_with_schema_and_source("$schema:\n  spec: file\nspec: authored.md\n", &doc_path);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!(spelling(&launch_dir.join("spec.md")))),
            "lazy caller values choose the first launch-context plan candidate even when absent",
        );
    }

    #[test]
    fn eager_file_set_override_selects_the_first_existing_candidate() {
        let repo = tempfile::tempdir().unwrap();
        let launch_dir = repo.path().join("area");
        std::fs::create_dir_all(&launch_dir).unwrap();
        std::fs::write(repo.path().join("spec.md"), "repository copy").unwrap();
        let doc_path = repo.path().join("prompt.md");
        let md = md_with_schema_and_source(
            "$schema:\n  spec: file(eager)\nspec: authored.md\n",
            &doc_path,
        );
        let context = biscuit_file::FileResolutionContext::new(&launch_dir)
            .with_repository_root(repo.path());
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request_in(options, context)).unwrap();
        assert_eq!(composed.frontmatter().as_map().get("spec"), Some(&serde_json::json!("spec.md")));
    }

    #[test]
    fn lazy_file_arrays_and_unions_materialize_only_the_selected_file_values() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("launch");
        std::fs::create_dir_all(&launch_dir).unwrap();
        let doc_path = dir.path().join("prompt.md");
        let md = md_with_schema_and_source(
            "$schema:\n  specs: file[]\n  selected:\n    - number\n    - file\nspecs: []\nselected: 1\n",
            &doc_path,
        );
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({
                "specs": ["one.md", "two.md"],
                "selected": "union.md",
            }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("specs"),
            Some(&serde_json::json!([
                spelling(&launch_dir.join("one.md")),
                spelling(&launch_dir.join("two.md")),
            ])),
        );
        assert_eq!(
            composed.frontmatter().as_map().get("selected"),
            Some(&serde_json::json!(spelling(&launch_dir.join("union.md")))),
        );
    }

    #[test]
    fn discriminated_root_union_materializes_only_the_selected_file_property() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("launch");
        std::fs::create_dir_all(&launch_dir).unwrap();
        let doc_path = dir.path().join("prompt.md");
        let schema = "$schema:\n  - kind: literal(file)\n    spec: file\n  - kind: literal(label)\n    spec: string\nkind: label\nspec: authored\n";

        let file_options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "kind": "file", "spec": "spec.md" }));
        let (file_result, _) = md_with_schema_and_source(schema, &doc_path)
            .compose_with(&crate::markdown::compose::test_request(file_options))
            .unwrap();
        assert_eq!(
            file_result.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!(spelling(&launch_dir.join("spec.md")))),
        );

        let label_options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "kind": "label", "spec": "spec.md" }));
        let (label_result, _) = md_with_schema_and_source(schema, &doc_path)
            .compose_with(&crate::markdown::compose::test_request(label_options))
            .unwrap();
        assert_eq!(
            label_result.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("spec.md")),
        );
    }

    /// Two arms both accept the caller's path, so no single arm is committed;
    /// the value still resolves from the launch area, not the document's
    /// directory, whichever arm finally applies.
    #[test]
    fn undecided_root_union_resolves_a_caller_file_from_the_launch_area() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("launch");
        let resolved = launch_dir.join("fixes").join("x").join("spec.md");
        std::fs::create_dir_all(resolved.parent().unwrap()).unwrap();
        std::fs::write(&resolved, "# Spec\n").unwrap();
        let doc_path = dir.path().join("prompts/prompt.md");
        let schema = "$schema:\n  - kind: 'literal(feature)'\n    spec: 'file(required;eager;match(**/features/**/spec.md))'\n  - kind: 'literal(fix)'\n    spec: 'file(required;eager;match(**/fixes/**/spec.md))'\n";

        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "spec": "fixes/x/spec.md" }));
        // The caller's value resolves from the launch area: the request
        // directory, not the document's.
        let request = crate::markdown::compose::ComposeRequest::prepare(
            options,
            &crate::markdown::compose::RequestSnapshot::new(&launch_dir),
        )
        .unwrap();
        let (composed, _) = md_with_schema_and_source(schema, &doc_path)
            .compose_with(&request)
            .unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!(spelling(&resolved))),
        );
    }

    /// Arms that disagree on whether the property is a file leave the caller's
    /// value unprojected, and the eager-file rewrite does not re-anchor it on
    /// the document's repository either.
    #[test]
    fn undecided_root_union_leaves_a_caller_value_whose_file_mode_is_disputed_verbatim() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let resolved = repo.join("fixes/x/spec.md");
        std::fs::create_dir_all(resolved.parent().unwrap()).unwrap();
        std::fs::write(&resolved, "# Spec\n").unwrap();
        let doc_path = repo.join("prompts/prompt.md");
        let schema = "$schema:\n  - spec: 'file(required;eager)'\n  - spec: 'string(required)'\n";
        let absolute = resolved.to_string_lossy().into_owned();

        let context = biscuit_file::FileResolutionContext::new(&repo)
            .with_repository_root(&repo)
            .with_source_path(&doc_path);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&repo)
            .with_set_overrides(serde_json::json!({ "spec": absolute }));
        let (composed, _) = md_with_schema_and_source(schema, &doc_path)
            .compose_with(&crate::markdown::compose::test_request_in(options, context))
            .unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!(absolute)),
            "a caller value is never rewritten to the repository-relative `fixes/x/spec.md`",
        );
    }

    #[test]
    fn native_and_quoted_lazy_file_schema_values_materialize_identically() {
        let dir = tempfile::tempdir().unwrap();
        let doc_path = dir.path().join("prompt.md");
        for declaration in ["file", "'file'", "\"file\""] {
            let schema = format!("$schema:\n  spec: {declaration}\nspec: authored.md\n");
            let options = ComposeOptions::new()
                .with_source_file(&doc_path)
                .with_file_ref_fallback_dir(dir.path())
                .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));
            let (composed, _) = md_with_schema_and_source(&schema, &doc_path)
                .compose_with(&crate::markdown::compose::test_request(options))
                .unwrap();
            assert_eq!(
                composed.frontmatter().as_map().get("spec"),
                Some(&serde_json::json!(spelling(&dir.path().join("spec.md")))),
                "declaration {declaration}",
            );
        }
    }

    #[test]
    fn lazy_recursive_file_override_is_a_typed_binding_error() {
        let dir = tempfile::tempdir().unwrap();
        let doc_path = dir.path().join("prompt.md");
        let md = md_with_schema_and_source("$schema:\n  spec: file\nspec: authored.md\n", &doc_path);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(dir.path())
            .with_set_overrides(serde_json::json!({ "spec": "%spec.md" }));

        let error = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap_err();
        assert!(matches!(
            &error,
            MarkdownError::SchemaValidationFailed { problems, .. }
                if problems.iter().any(|problem| {
                    problem.path == "/spec"
                        && problem.message.contains("%spec.md")
                        && problem.message.contains("file(eager)")
                })
        ), "unexpected error: {error:?}");
    }

    #[test]
    fn lazy_remote_override_stays_a_typed_remote_reference() {
        let dir = tempfile::tempdir().unwrap();
        let doc_path = dir.path().join("prompt.md");
        let md = md_with_schema_and_source("$schema:\n  spec: file\nspec: authored.md\n", &doc_path);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(dir.path())
            .with_set_overrides(serde_json::json!({ "spec": "https://example.com/spec.md" }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("https://example.com/spec.md")),
        );
    }

    #[test]
    fn removed_bang_sigil_is_rejected_for_a_lazy_file_override() {
        let dir = tempfile::tempdir().unwrap();
        let doc_path = dir.path().join("prompt.md");
        let md = md_with_schema_and_source("$schema:\n  spec: file\nspec: authored.md\n", &doc_path);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(dir.path())
            .with_set_overrides(serde_json::json!({ "spec": "!spec.md" }));

        assert!(matches!(
            md.compose_with(&crate::markdown::compose::test_request(options)).unwrap_err(),
            MarkdownError::SchemaValidationFailed { .. }
        ));
    }

    #[cfg(unix)]
    #[test]
    fn lazy_repository_override_rejects_a_symlink_escape() {
        use std::os::unix::fs::symlink;

        let repo = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let launch_dir = repo.path().join("area");
        std::fs::create_dir_all(&launch_dir).unwrap();
        symlink(outside.path(), repo.path().join("escape")).unwrap();
        let doc_path = repo.path().join("prompt.md");
        let context = biscuit_file::FileResolutionContext::new(&launch_dir)
            .with_repository_root(repo.path());

        for provided in ["&escape/missing.md", "^escape/missing.md"] {
            let md = md_with_schema_and_source(
                "$schema:\n  spec: file\nspec: authored.md\n",
                &doc_path,
            );
            let options = ComposeOptions::new()
                .with_source_file(&doc_path)
                .with_file_ref_fallback_dir(&launch_dir)
                .with_set_overrides(serde_json::json!({ "spec": provided }));
            let error = md.compose_with(&crate::markdown::compose::test_request_in(options, context.clone())).unwrap_err();
            assert!(matches!(
                &error,
                MarkdownError::SchemaValidationFailed { problems, .. }
                    if problems.iter().any(|problem| {
                        problem.path == "/spec" && problem.message.contains(provided)
                    })
            ), "unexpected error for `{provided}`: {error:?}");
        }
    }

    #[test]
    fn caller_origin_directory_decides_materialization_before_handoff() {
        let dir = tempfile::tempdir().unwrap();
        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&target_dir).unwrap();
        let doc_path = target_dir.join("prompt.md");

        for origin in ["caller", "proxy-source", "sequence-source"] {
            let origin_dir = dir.path().join(origin);
            std::fs::create_dir_all(&origin_dir).unwrap();
            let md = md_with_schema_and_source(
                "$schema:\n  spec: file\nspec: authored.md\n",
                &doc_path,
            );
            let options = ComposeOptions::new()
                .with_source_file(&doc_path)
                .with_file_ref_fallback_dir(&origin_dir)
                .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));
            let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
            assert_eq!(
                composed.frontmatter().as_map().get("spec"),
                Some(&serde_json::json!(spelling(&origin_dir.join("spec.md")))),
                "origin {origin}",
            );
        }
    }

    #[test]
    fn per_property_origins_preserve_independently_authored_override_layers() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("launch");
        let sequence_dir = dir.path().join("sequence/nested");
        let target_dir = dir.path().join("target");
        for path in [&launch_dir, &sequence_dir, &target_dir] {
            std::fs::create_dir_all(path).unwrap();
        }
        let doc_path = target_dir.join("prompt.md");
        let md = md_with_schema_and_source(
            "$schema:\n  launch_spec: file\n  task_spec: 'file'\n  label: string\n",
            &doc_path,
        );
        let records = crate::markdown::compose::CallerInputRecords::from([
            (
                "launch_spec".to_string(),
                crate::markdown::compose::CallerInputRecord::new(
                    serde_json::json!("launch.md"),
                    biscuit_file::FileResolutionContext::new(&launch_dir),
                ),
            ),
            (
                "task_spec".to_string(),
                crate::markdown::compose::CallerInputRecord::new(
                    serde_json::json!("task.md"),
                    biscuit_file::FileResolutionContext::new(&sequence_dir),
                ),
            ),
        ]);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_caller_input_records(records)
            .with_set_overrides(serde_json::json!({
                "launch_spec": "launch.md",
                "task_spec": "task.md",
                "label": "ordinary",
            }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options.clone())).unwrap();
        let effective = composed.frontmatter().as_map();

        assert_eq!(
            effective.get("launch_spec"),
            Some(&serde_json::json!(spelling(&launch_dir.join("launch.md")))),
        );
        assert_eq!(
            effective.get("task_spec"),
            Some(&serde_json::json!(spelling(&sequence_dir.join("task.md")))),
        );
        assert_eq!(effective.get("label"), Some(&serde_json::json!("ordinary")));
        assert_eq!(
            options.set_overrides.as_ref().unwrap()["task_spec"],
            serde_json::json!("task.md"),
            "the raw caller layer must remain available for a fresh epoch",
        );
    }

    #[test]
    fn caller_file_materialization_is_idempotent_and_retains_the_raw_override() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("launch");
        std::fs::create_dir_all(&launch_dir).unwrap();
        let doc_path = dir.path().join("prompt.md");
        let md = md_with_schema_and_source("$schema:\n  spec: file\nspec: authored.md\n", &doc_path);
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));

        let (first, _) = md.compose_with(&crate::markdown::compose::test_request(options.clone())).unwrap();
        let (second, _) = first.compose_with(&crate::markdown::compose::test_request(options.clone())).unwrap();
        let expected = serde_json::json!(spelling(&launch_dir.join("spec.md")));
        assert_eq!(first.frontmatter().as_map().get("spec"), Some(&expected));
        assert_eq!(second.frontmatter().as_map().get("spec"), Some(&expected));
        assert_eq!(
            options.set_overrides.as_ref().unwrap()["spec"],
            serde_json::json!("spec.md"),
            "the input layer keeps the caller's raw value for a fresh epoch",
        );
    }

    /// A caller's lazy remote `file` value takes its `{{VAR}}` host from the
    /// request's environment, never the process's.
    #[test]
    fn caller_remote_file_value_interpolates_from_the_request_environment() {
        let dir = tempfile::tempdir().unwrap();
        let doc_path = dir.path().join("prompt.md");
        let md = md_with_schema_and_source("$schema:\n  spec: file\nspec: authored.md\n", &doc_path);
        let variable = "DM_CALLER_REMOTE_HOST_PROBE";
        assert!(std::env::var_os(variable).is_none(), "the process must not define {variable}");
        let mut context = crate::markdown::compose::ComposeContext::capture_minimal();
        context.env_mut().insert(variable.to_string(), "docs.example.com".to_string());
        let options = ComposeOptions::new_with_context(context)
            .with_source_file(&doc_path)
            .with_set_overrides(serde_json::json!({ "spec": format!("https://{{{{{variable}}}}}/guide.md") }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(
            composed.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("https://docs.example.com/guide.md")),
        );
    }

    #[test]
    fn caller_anchor_survives_target_context_for_parent_dir_sibling_reads() {
        let dir = tempfile::tempdir().unwrap();
        let launch_dir = dir.path().join("caller");
        let target_dir = dir.path().join("shared-prompts");
        std::fs::create_dir_all(&launch_dir).unwrap();
        std::fs::create_dir_all(&target_dir).unwrap();
        std::fs::write(
            launch_dir.join("other-file.md"),
            "---\nresult: caller sibling\n---\n",
        )
        .unwrap();
        let doc_path = target_dir.join("review.md");
        let md: Markdown = "---\n$schema:\n  spec: file\nspec: authored.md\n---\n{{ frontmatter(dirname(spec) + '/other-file.md', 'result') }}\n".into();
        let md = md.with_source(ComposeSource::File(doc_path.clone()));
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(&launch_dir)
            .with_set_overrides(serde_json::json!({ "spec": "spec.md" }));

        let (composed, _) = md.compose_with(&crate::markdown::compose::test_request(options)).unwrap();
        assert_eq!(composed.content(), "caller sibling");
        assert_eq!(
            composed.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!(spelling(&launch_dir.join("spec.md")))),
        );
    }

    // The rewrite consumes the `ResolutionContext` carried by `EffectiveSchema`
    // and must not introduce an ambient-CWD anchor. With process CWD mutated to
    // an unrelated directory, compose still produces the repository-relative
    // value.

    /// RAII guard that restores the process CWD on drop, even on panic.
    struct CwdGuard {
        prior: std::path::PathBuf,
    }

    impl CwdGuard {
        fn enter(dir: &std::path::Path) -> Self {
            let prior = std::env::current_dir().expect("read CWD");
            std::env::set_current_dir(dir).expect("set CWD");
            Self { prior }
        }
    }

    impl Drop for CwdGuard {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.prior);
        }
    }

    /// With the process CWD mutated to an unrelated directory, compose's
    /// eager-`file` value is still spelled from the launch checkout. The file
    /// resolves through the document base directory, never the ambient CWD.
    #[test]
    #[serial_test::serial(darkmatter_file_cwd)]
    fn eager_file_rewrite_is_independent_of_process_cwd() {
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        std::fs::create_dir_all(repo.path().join("area")).unwrap();
        std::fs::write(repo.path().join("area/spec.md"), "# Spec\n").unwrap();
        let doc_path = repo.path().join("area/prompt.md");

        let unrelated = tempfile::tempdir().unwrap();

        let mut md = md_with_schema_and_source(
            "$schema:\n  spec: 'file(eager; required)'\nspec: ./spec.md\n",
            &doc_path,
        );
        let options = ComposeOptions::new()
            .with_source_file(&doc_path)
            .with_file_ref_fallback_dir(repo.path().to_path_buf());

        let _cwd = CwdGuard::enter(unrelated.path());
        assert!(run_in_checkout(&mut md, &options, repo.path()).is_ok(), "compose must succeed from an unrelated CWD");
        assert_eq!(
            md.frontmatter().as_map().get("spec"),
            Some(&serde_json::json!("area/spec.md")),
            "the value is spelled from the launch checkout regardless of process CWD",
        );
    }

    /// An arm's enforcing copy of a recursive definition, reached through
    /// `$ref`, the way root-union lowering emits it.
    fn match_copy_root() -> serde_json::Value {
        serde_json::json!({
            "$defs": {
                "node@match:spec": {
                    "anyOf": [
                        {
                            "type": "string",
                            "format": simplified_schema::format::DARKMATTER_FILE_FORMAT,
                            simplified_schema::file_match::DARKMATTER_MATCH_KEYWORD: ["./*.md"],
                            simplified_schema::file_match::DARKMATTER_MATCH_PROPERTY_KEYWORD: "spec",
                        },
                        {
                            "type": "object",
                            "properties": {
                                "children": { "type": "array", "items": { "$ref": "#/$defs/node@match:spec" } }
                            }
                        }
                    ]
                }
            },
            "properties": {
                "spec": { "anyOf": [{ "$ref": "#/$defs/node@match:spec" }, { "type": "number" }] }
            }
        })
    }

    /// A file the copy's glob rules out is still a file alternative: which
    /// mode applies does not depend on a contested `match`, also when the
    /// property union's arm is a `$ref` and the keyword sits in the root
    /// `$defs` rather than on the arm.
    #[test]
    fn a_file_outside_a_match_copy_reached_through_a_reference_is_still_eager() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("notes")).unwrap();
        std::fs::write(dir.path().join("spec.md"), "# Spec\n").unwrap();
        std::fs::write(dir.path().join("notes/notes.md"), "# Notes\n").unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        let root = match_copy_root();
        let fragment = &root["properties"]["spec"];
        for raw in ["spec.md", "notes/notes.md"] {
            assert_eq!(
                select_file_mode(&serde_json::json!(raw), fragment, &root, &context),
                Some(CallerFileMode::Eager),
                "{raw}",
            );
        }
        assert_eq!(
            select_file_mode(&serde_json::json!({ "children": [] }), fragment, &root, &context),
            None,
            "an object is not a caller file",
        );
    }

    /// A reference cycle that consumes no value ends unclassified instead of
    /// recursing, in both the classifier and the resolver.
    #[test]
    fn a_reference_cycle_ends_caller_file_classification() {
        let context = biscuit_file::FileResolutionContext::new(std::env::temp_dir());
        let root = serde_json::json!({
            "$defs": { "a": { "$ref": "#/$defs/b" }, "b": { "$ref": "#/$defs/a" } },
            "properties": { "spec": { "$ref": "#/$defs/a" } }
        });
        let fragment = &root["properties"]["spec"];
        let value = serde_json::json!("spec.md");
        assert_eq!(select_file_mode(&value, fragment, &root, &context), None);
        let resolved = resolve_caller_file_value(
            &value,
            fragment,
            &root,
            &context,
            "spec",
            &[ValuePathSegment::Key("spec".to_string())],
            CallerFileMode::Eager,
        );
        assert!(matches!(resolved, Ok(None)));
    }
}
