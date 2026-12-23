//! External sequence-source resolution and loading.
//!
//! Resolves a `sequence: <file-ref> [-> offset] [::op(args)]` reference through
//! [`biscuit_file::FileReference`], loads the target in any supported format,
//! narrows it to a list, applies the operator, and normalizes the result into a
//! [`SequencePlan`].
//!
//! Whether the result is normalized strictly or leniently is decided here, by
//! [`is_formal_sequence`]: a root `sequence:` list reached without an offset or
//! operator is a document authored *for* sequences and stays strict; everything
//! else — an arbitrary data file, a sequence document read through an offset, or
//! any line-delimited file — is foreign data.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::{FileReference, FileResolutionContext};
use serde_json::{Map, Value};

use super::super::authored_order::AuthoredOrder;
use super::super::error::{CompositionError, SequenceLoadCause, SequenceSite};
use super::data::{self, SourceFormat};
use super::expr::{DocumentFrontmatter, SourceExpressionLookup};
use super::formal;
use super::grammar::{SequenceReference, SourceOperator};
use super::model::{ExecutableField, SequencePlan, SequenceSource};
use super::SequenceSourceOptions;
use super::normalize::normalize_plan_at;

/// Resolve an external sequence reference string to an absolute existing path.
///
/// Delegates all grammar and candidate ordering to [`FileReference`] and the
/// shared [`FileResolutionContext`] (D5/D11): implicit refs probe the source
/// directory before repository scopes; explicit refs pin to the source
/// directory; `@`/`&`/`^`/`vault:`/`~`/absolute keep their usual meanings. The
/// reference is authored inside the composition source, so the source
/// document's directory is the base and the launch directory is never a
/// fallback here. The source's context is derived from the request's
/// (`for_source`), so repository anchors come from the request, not from a
/// fresh discovery.
///
/// ## Errors
///
/// [`CompositionError::SequenceReferenceResolution`] naming `field`'s
/// construct, with the resolver's probe record once the reference parses.
/// Its site is unlocated: the caller knows the property that authored the
/// reference ([`CompositionError::locate_sequence`]).
pub fn resolve_sequence_reference(
    raw: &str,
    field: ExecutableField,
    source_path: &Path,
    request_context: &FileResolutionContext,
) -> Result<PathBuf, CompositionError> {
    let failure = |file_ref: Option<&FileReference>, source: SequenceLoadCause| {
        // The probe record is rebuilt only for a failure, so a resolving
        // reference costs one resolution.
        let resolution = file_ref.map(|file_ref| {
            let detailed = file_ref.resolve_detailed(&request_context.for_source(source_path));
            Box::new(crate::harness::ResolutionDetail::from_detailed(&detailed))
        });
        CompositionError::SequenceReferenceResolution {
            field,
            reference: raw.to_string(),
            resolution,
            site: Box::new(SequenceSite::unlocated()),
            source,
        }
    };
    let file_ref = FileReference::new(raw).map_err(|e| failure(None, e.into()))?;
    match file_ref.resolve_in_context(&request_context.for_source(source_path)) {
        Ok(Some(path)) => Ok(path),
        Ok(None) => Err(failure(Some(&file_ref), SequenceLoadCause::NotFound {
            glob_hint: biscuit_file::ResolutionFailure::NoMatch.glob_hint(raw),
        })),
        Err(error) => Err(failure(Some(&file_ref), error.into())),
    }
}

/// [`resolve_sequence_reference`] for a reference that may be bound to a
/// selected file (`file`): a bound reference opens that entry after the
/// containment check of the reference that selected it, never a same-named
/// neighbor of `source_path`; a missing entry fails as an unbound one does.
///
/// ## Errors
///
/// As [`resolve_sequence_reference`].
pub fn resolve_bound_sequence_reference(
    raw: &str,
    file: Option<&darkmatter::markdown::compose::FileValue>,
    field: ExecutableField,
    source_path: &Path,
    request_context: &FileResolutionContext,
) -> Result<PathBuf, CompositionError> {
    let Some(file) = file else {
        return resolve_sequence_reference(raw, field, source_path, request_context);
    };
    let failure = |source: SequenceLoadCause| CompositionError::SequenceReferenceResolution {
        field,
        reference: raw.to_string(),
        resolution: None,
        site: Box::new(SequenceSite::unlocated()),
        source,
    };
    match file.target().probe_file() {
        Ok(biscuit_file::ProbeDisposition::Matched) => Ok(file.path().to_path_buf()),
        Ok(_) => Err(failure(SequenceLoadCause::NotFound { glob_hint: None })),
        Err(error) => Err(failure(error.into())),
    }
}

/// The [`missing_document`] finding for `raw`, authored in `source_path`,
/// when [`resolve_sequence_reference`] would fail because no candidate
/// exists: what a check reports in place of the typed failure. Any other
/// failure is `None`; the walk keeps its typed error. Its hint
/// names paths relative to `launch_dir`, and its base is `source_path`, the
/// file the reference is written relative to.
///
/// [`missing_document`]: darkmatter::findings::reference::missing_document
pub(crate) fn reference_finding(
    raw: &str,
    source_path: &Path,
    request_context: &FileResolutionContext,
    construct: darkmatter::findings::reference::DocumentConstruct<'_>,
    memo: &mut darkmatter::findings::reference::ListingMemo,
) -> Option<darkmatter::findings::reference::UnidentifiedReference> {
    use darkmatter::findings::reference::{DocumentCheck, check_document};
    let reference = FileReference::new(raw).ok()?;
    // Darkmatter's `file-read` permission governs schema slot reads, not
    // the documents a sequence names, so every location is admitted.
    let admit_all = |_: &Path| Ok::<(), std::convert::Infallible>(());
    let mut finding = match check_document(&reference, &request_context.for_source(source_path), construct, memo, admit_all) {
        DocumentCheck::Missing(finding) => *finding,
        DocumentCheck::Refused(never) => match never {},
        DocumentCheck::Found(_) | DocumentCheck::Failed(_) => return None,
    };
    if let Some(details) = finding.record_mut().reference_details.as_mut() {
        details.base = Some(biscuit_file::to_forward_slash_string(source_path));
    }
    Some(finding)
}

/// In a sequence check, why the reference `raw`, authored in `source_path`,
/// that resolves to no file is not checked instead of missing: a candidate
/// it would resolve to is a file the run creates first, which the check's
/// passive session declares
/// ([`PassiveSession::defer_created`](darkmatter::markdown::compose::passive::PassiveSession::defer_created)).
/// `None` outside a check and for every other reference.
pub(crate) fn created_reference(
    raw: &str,
    source_path: &Path,
    request_context: &FileResolutionContext,
) -> Option<darkmatter::markdown::compose::passive::DeferralReason> {
    let session = crate::composition::passive_scope::current()?;
    let reference = FileReference::new(raw).ok()?;
    let detailed = reference.resolve_detailed(&request_context.for_source(source_path));
    session.created_among(detailed.probed_paths())
}

/// In a sequence check, why the existing file `path` a reference resolved
/// to is not read now: the run's root initializer appends to it first
/// ([`PassiveSession::initializer_changes`](darkmatter::markdown::compose::passive::PassiveSession::initializer_changes)),
/// so its rows, or its text, are known only at launch. `None` outside a
/// check and for every other file.
pub(crate) fn changed_reference(path: &Path) -> Option<darkmatter::markdown::compose::passive::DeferralReason> {
    crate::composition::passive_scope::current()?.initializer_changes(path)
}

/// The failure a check records for a file [`changed_reference`] withholds;
/// the walk reports the deferral beside it, never this error.
pub(crate) fn changed_reference_failure(path: &Path) -> CompositionError {
    CompositionError::sequence_invalid(
        crate::composition::error::Fault::of(crate::composition::error::SequenceRule::WrittenBeforeRead),
        "the run's initializer writes this file before it is read",
        crate::composition::SequenceSite::file(path),
    )
}

/// Load a referenced sequence source and normalize it into a plan.
///
/// `invocation_path` is the resolved path of the document that referenced this
/// file; it seeds the `sequence_id` payload so the token stays keyed to the
/// invocation, not the data file. `frontmatter` is that document's frontmatter,
/// which a `::map`/`::name`/`::template` operator reads below each item. A
/// whole referenced document is its own owner: its `template:` reads its own
/// values under the caller's inputs in `options`, never `frontmatter`, so a
/// key neither defines stays undefined.
///
/// ## Errors
///
/// The load, selection, and normalization errors of the source.
pub fn load_referenced_sequence(
    reference: &SequenceReference,
    path: &Path,
    invocation_path: &Path,
    frontmatter: &dyn DocumentFrontmatter,
    document_fail_fast: bool,
    options: &SequenceSourceOptions<'_>,
) -> Result<SequencePlan, CompositionError> {
    let loaded = data::load_document(path)?;
    plan_referenced_sequence(
        reference, path, &loaded.value, Arc::new(loaded.orders), invocation_path,
        frontmatter, document_fail_fast, options,
    )
}

/// [`load_referenced_sequence`] over a `document` (and its authored `orders`)
/// the caller already loaded from `path`; only the selected items are copied.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_referenced_sequence(
    reference: &SequenceReference,
    path: &Path,
    document: &Value,
    orders: Arc<darkmatter::markdown::MappingOrders>,
    invocation_path: &Path,
    frontmatter: &dyn DocumentFrontmatter,
    document_fail_fast: bool,
    options: &SequenceSourceOptions<'_>,
) -> Result<SequencePlan, CompositionError> {
    plan_referenced(reference, path, document, orders, invocation_path, frontmatter, document_fail_fast, options, false, &mut Vec::new())
        .map(|(recovered, _)| recovered.plan)
}

/// [`plan_referenced_sequence`] that sets an unreadable item aside instead
/// of failing the list, for a check that reports every item. Also returns
/// the selected items as authored, which the failures index.
///
/// ## Errors
///
/// As [`plan_referenced_sequence`], less the per-item failures.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_referenced_sequence_recovering(
    reference: &SequenceReference,
    path: &Path,
    document: &Value,
    orders: Arc<darkmatter::markdown::MappingOrders>,
    invocation_path: &Path,
    frontmatter: &dyn DocumentFrontmatter,
    document_fail_fast: bool,
    options: &SequenceSourceOptions<'_>,
    independent: &mut Vec<CompositionError>,
) -> Result<(super::normalize::RecoveredPlan, Vec<Value>), CompositionError> {
    plan_referenced(reference, path, document, orders, invocation_path, frontmatter, document_fail_fast, options, true, independent)
}

#[allow(clippy::too_many_arguments)]
fn plan_referenced(
    reference: &SequenceReference,
    path: &Path,
    document: &Value,
    orders: Arc<darkmatter::markdown::MappingOrders>,
    invocation_path: &Path,
    frontmatter: &dyn DocumentFrontmatter,
    document_fail_fast: bool,
    options: &SequenceSourceOptions<'_>,
    recover: bool,
    independent: &mut Vec<CompositionError>,
) -> Result<(super::normalize::RecoveredPlan, Vec<Value>), CompositionError> {
    let format = SourceFormat::for_path(path);

    if let Some(offset) = &reference.offset
        && format.is_line_delimited()
    {
        let _ = offset;
        return Err(CompositionError::SequenceOffsetUnsupported {
            path: path.to_path_buf(),
            format: line_delimited_label(path),
            site: Box::new(SequenceSite::file(path)),
        });
    }

    let role = options.owner.map_or(SequenceSourceRole::ExecutableTasks, |owner| {
        SequenceSourceRole::for_path(&owner.resolved_path)
    });
    let formal = role.formal(document, reference);
    if role == SequenceSourceRole::ExecutableTasks && is_whole_reference(reference) {
        reject_list_dispatch(document, path, options.reference_text, invocation_path, "sequence")?;
    }
    if !formal && let Some(owner) = options.owner && role == SequenceSourceRole::MarkdownStates
        && super::states::markdown_action(owner).is_none()
    {
        return Err(super::states::missing_action(owner));
    }
    if is_list_document(document, reference, path) {
        let root = document.as_object().expect("a list document has an object root");
        return plan_list_document(root, path, invocation_path, frontmatter, &orders, document_fail_fast, options, recover, independent);
    }

    let list_property = reference.offset.as_deref().unwrap_or("");
    // The data layer does not know the file it reads items from.
    let located = |error: CompositionError| error.locate_sequence(path, list_property, None);
    let items = select_items(document, reference, formal, path).map_err(located)?;

    let items = match &reference.operator {
        Some(operator) => apply_source_operator(items, operator, frontmatter, invocation_path, options).map_err(located)?,
        None => items,
    };

    if formal {
        let root = document.as_object().expect("formal implies an object root");
        if let Some(value) = root.get("fail_fast") {
            return Err(super::removed::removed_key(super::removed::RemovedOwner::Root, "fail_fast", value, path));
        }
        super::grammar::validate_sequence_root(root, path)?;
        let authored: Arc<Map<String, Value>> = Arc::new(
            root.iter().map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value))).collect(),
        );
        let keys = formal::formal_keys(root, path)?;
        // The referrer is prepared only where the referenced document is: a
        // template that fills nothing reads authored values on both sides.
        let prepared = formal::template_reads_values(&keys);
        let received = options.owner
            .map(|referrer| super::caller_values::whole_reference_layers(referrer, options, prepared))
            .transpose()?;
        let called = SequenceSourceOptions { caller_layers: received.as_ref().or(options.caller_layers), ..*options };
        let options = &called;
        let own = super::document::owner_values(&authored, &keys, options, Some(path), || {
            if data::is_markdown(path)
                && let Some(sources) = options.sources
                && let Some(source) = sources.captured_document(path)?.markdown_source(path)
            {
                return Ok(std::borrow::Cow::Owned(source));
            }
            whole_document_source(path, root, &orders).map(std::borrow::Cow::Owned)
        })?;
        let values = Arc::new(own);
        let owner = formal::FormalOwner { keys, declaring_path: path, list_property: "sequence", values: &*values };
        let source = SequenceSource::External { path: path.to_path_buf() };
        let authored_items = if recover { items.clone() } else { Vec::new() };
        let mut recovered = formal::render_formal_plan(
            items, owner, source, invocation_path, document_fail_fast, options.formal_render(recover),
        )?;
        let plan = &mut recovered.plan;
        // The steps are the referenced document's own `sequence:` list, read
        // without an offset or operator, so its authored key order applies
        // element for element. Data read through either of those is reshaped
        // before it becomes a step list and keeps canonical order instead.
        plan.authored = AuthoredOrder::new(orders, "/sequence");
        plan.document_scope = Some(Arc::new(super::document::SequenceDocumentScope {
            declaring_path: path.to_path_buf(),
            property: "sequence".into(),
            authored,
            values,
        }));
        return Ok((recovered, authored_items));
    }

    let source = SequenceSource::DataFile {
        path: path.to_path_buf(),
        list: list_property.to_string(),
        operator: reference.operator.clone(),
    };
    let failures = if role == SequenceSourceRole::MarkdownStates {
        let order = list_property.split('.').filter(|segment| !segment.is_empty())
            .fold(AuthoredOrder::at_root(orders), |order, segment| order.child(segment));
        super::states::StateKeys {
            document: invocation_path, source: path, property: list_property, order, reference: Some(reference),
            source_text: options.reference_text, owner_text: options.owner.map(|owner| owner.original_text.as_str()),
        }.rows(&items)
    } else {
        Vec::new()
    };
    if recover {
        let recovered = super::normalize::normalize_plan_with_refusals(
            &items, source, invocation_path, document_fail_fast, list_property, failures,
        );
        return Ok((recovered, items));
    }
    if let Some(failure) = failures.into_iter().next() {
        return Err(failure.error);
    }
    let plan = normalize_plan_at(&items, source, invocation_path, document_fail_fast, list_property)?;
    Ok((super::normalize::RecoveredPlan::whole(plan), Vec::new()))
}

/// The whole document at `path`, whose parsed `root` (and authored `orders`)
/// the caller holds, as a composition source for its owner preparation.
///
/// A Markdown document is reread, so its frontmatter keeps its own positions;
/// its body is never composed for values. A data document's root becomes the
/// frontmatter of a document with no body, as a directly invoked YAML file's
/// does ([`crate::composition::load_yaml_document`]).
pub(crate) fn whole_document_source(
    path: &Path,
    root: &Map<String, Value>,
    orders: &darkmatter::markdown::MappingOrders,
) -> Result<crate::composition::ResolvedCompositionSource, CompositionError> {
    let load_error = |source| CompositionError::MarkdownLoad {
        path: path.to_path_buf(),
        source: super::super::error::MarkdownLoadCause::Parse(Box::new(source)),
    };
    let markdown = if data::is_markdown(path) {
        darkmatter::markdown::Markdown::try_from(path).map_err(load_error)?
    } else {
        let mut frontmatter = darkmatter::markdown::Frontmatter::new();
        for (key, value) in root {
            frontmatter.insert(key, value.clone()).map_err(load_error)?;
        }
        darkmatter::markdown::Markdown::with_frontmatter(frontmatter.with_mapping_orders(orders.clone()), "")
    };
    Ok(crate::composition::ResolvedCompositionSource {
        original_ref: path.to_string_lossy().into_owned(),
        resolved_path: path.to_path_buf(),
        original_text: markdown.loaded_text().map(str::to_owned).unwrap_or_default(),
        markdown,
    })
}

/// `JSONL` or `NDJSON`, for the offset-unsupported error.
fn line_delimited_label(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("ndjson") => "NDJSON".to_string(),
        _ => "JSONL".to_string(),
    }
}

/// Whether a source is a whole-file reference.
pub(super) fn is_whole_reference(reference: &SequenceReference) -> bool {
    reference.offset.is_none() && reference.operator.is_none()
}

/// How the caller consumes the referenced source.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SequenceSourceRole {
    MarkdownStates,
    ExecutableTasks,
}

impl SequenceSourceRole {
    pub(super) fn for_path(path: &Path) -> Self {
        if data::is_markdown(path) { Self::MarkdownStates } else { Self::ExecutableTasks }
    }

    pub(super) fn formal(self, document: &Value, reference: &SequenceReference) -> bool {
        if self == Self::ExecutableTasks {
            return is_formal_sequence(document, reference);
        }
        is_whole_reference(reference)
            && match document.get("kind") {
                Some(Value::String(kind)) => kind == "sequence",
                None | Some(Value::Null) => document.get("sequence").is_some(),
                _ => false,
            }
    }
}

pub(super) fn list_not_runnable(path: &Path, text: Option<&str>, related: Option<SequenceSite>) -> CompositionError {
    CompositionError::ListNotRunnable {
        site: Box::new(super::states::site_for_pointer(path, text, "kind", "/kind", true)),
        related: related.map(Box::new),
    }
}

pub(super) fn reject_list_dispatch(
    document: &Value, path: &Path, text: Option<&str>, origin: &Path, property: &str,
) -> Result<(), CompositionError> {
    if declares_list_kind(document) {
        return Err(list_not_runnable(path, text, Some(SequenceSite::at(origin, property))));
    }
    Ok(())
}

/// A document is a *formal* sequence when its root carries `sequence:` and the
/// reference reads that root directly. Reaching into it with an offset, or
/// reshaping it with an operator, means the caller is treating it as data.
/// A document declaring `kind: list` is never one, whatever keys it holds: a
/// stray `sequence:` in it is a list diagnostic, never steps to run.
pub(crate) fn is_formal_sequence(document: &Value, reference: &SequenceReference) -> bool {
    reference.offset.is_none()
        && reference.operator.is_none()
        && !declares_list_kind(document)
        && document
            .as_object()
            .is_some_and(|root| root.contains_key("sequence"))
}

/// Whether `document`'s authored `kind` is exactly the string `list`.
pub(crate) fn declares_list_kind(document: &Value) -> bool {
    document.get("kind").and_then(Value::as_str) == Some("list")
}

/// Whether `reference` reads `document` (at `path`) as a list document: a
/// whole local YAML file declaring `kind: list`, whose rows Darkmatter's
/// shared renderer produces. An offset or operator reads the same file as
/// foreign data, and a list in another format is not a list document.
pub(crate) fn is_list_document(document: &Value, reference: &SequenceReference, path: &Path) -> bool {
    reference.offset.is_none()
        && reference.operator.is_none()
        && declares_list_kind(document)
        && !data::is_markdown(path)
        && SourceFormat::for_path(path) == SourceFormat::Yaml
}

/// A [`CompositionError::SequenceList`] for `error`, located at the file
/// and property its pointer names (a schema file the list's declaration
/// names, when the failure is there; the error keeps the list's reference)
/// and at the position the failure proved there.
pub(crate) fn list_error(error: darkmatter::markdown::lists::ListError) -> CompositionError {
    let property = pointer_property(error.property());
    let mut site = match error.source_file() {
        Some(file) if property.is_empty() => SequenceSite::file(file),
        Some(file) => SequenceSite::at(file, &property),
        None => SequenceSite::unlocated(),
    };
    if let (Some(_), Some((line, column))) = (error.source_file(), error.position()) {
        site = site.at_position(line, column);
    }
    CompositionError::SequenceList { error, site: Box::new(site) }
}

/// A list render's failure: a typed list failure; a declaration slot whose
/// read the gate refused, as the [`CompositionError::SchemaSlotFailed`] a
/// document `$schema` slot's refusal is (the slot's own code in
/// `detail.slot_code`, its needed grants in the slot record); or another
/// expression outcome in its own channel (a dry run's unavailable value,
/// which a check defers; an exhausted budget, whose code is Darkmatter's
/// `dm.iteration.*`), which stays the expression failure a sequence source
/// reports. The renderer hands each outcome over bare, beneath no callback.
pub(crate) fn list_failure(failure: darkmatter::markdown::lists::ListFailure, path: &Path) -> CompositionError {
    use darkmatter::markdown::lists::ListFailure;
    match failure {
        ListFailure::List(error) => list_error(*error),
        ListFailure::Expression(error) if let Some(refused) = slot_refusal(&error, path) => refused,
        ListFailure::Expression(error) => CompositionError::SequenceExpressionFailed {
            expression: format!("the list {}", biscuit_file::to_forward_slash_string(path)),
            source: super::super::error::SequenceExpressionCause::Evaluate(error),
            site: Box::new(SequenceSite::file(path)),
        },
    }
}

/// The [`CompositionError::SchemaSlotFailed`] for `error` when it is a read
/// a list declaration's slot gate refused, beneath any callback: the slot's
/// own code in `detail.slot_code`, its needed grants in the slot record,
/// and `path` for a record that names no file.
fn slot_refusal(error: &darkmatter::markdown::compose::expression::ExpressionError, path: &Path) -> Option<CompositionError> {
    use darkmatter::markdown::compose::expression::ExpressionError;
    if !matches!(error.without_callbacks(), ExpressionError::SlotReadRefused { .. }) {
        return None;
    }
    let mut slots = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error);
    darkmatter::markdown::compose::report_diagnostics::with_document_fallback(&mut slots, Some(path));
    Some(CompositionError::SchemaSlotFailed {
        source_path: path.to_path_buf(),
        slot_code: slots.first().map_or_else(
            || darkmatter::markdown::schemas::slots::codes::SLOT_FAILED_CODE.to_string(),
            |record| record.code.clone(),
        ),
        message: error.to_string(),
        slots,
    })
}

/// A sequence-source expression's failure, with a read that a list's slot
/// gate refused (a `load_data` of a list whose `$state` or `$schema` slot was
/// not approved) reported as that slot's
/// [`CompositionError::SchemaSlotFailed`], as a referenced list's is.
pub(crate) fn expression_failure(error: CompositionError, path: &Path) -> CompositionError {
    use super::super::error::SequenceExpressionCause;
    match &error {
        CompositionError::SequenceExpressionFailed { source: SequenceExpressionCause::Evaluate(cause), .. } => {
            slot_refusal(cause, path).unwrap_or(error)
        }
        _ => error,
    }
}

/// An RFC 6901 `pointer` as the dotted property a sequence site names
/// (`/list/1/name` is `list[1].name`); the root pointer names none.
pub(super) fn pointer_property(pointer: &str) -> String {
    let mut property = String::new();
    for token in pointer.split('/').skip(1) {
        let token = token.replace("~1", "/").replace("~0", "~");
        if !property.is_empty() && token.parse::<usize>().is_ok() {
            property.push_str(&format!("[{token}]"));
        } else {
            if !property.is_empty() {
                property.push('.');
            }
            property.push_str(&token);
        }
    }
    property
}

/// The plan of the list document `root` at `path`, rendered by Darkmatter's
/// shared renderer for the document at `invocation_path`, whose `caller`
/// values (less the keys its schema isolates) its templates and `$schema`
/// read. The shared structural checks judge the file before any template
/// runs; the completed rows then become steps through
/// [`super::normalize::plan_rendered_rows`]. The list is data the caller
/// selected: the plan has no document scope of its own.
///
/// With `recover`, a row whose failure a caller may recover from (its shape,
/// name, a reserved key it authors, its finished state, or its task grammar)
/// is set aside at its authored ordinal; the second value is the authored
/// rows the failures index.
///
/// ## Errors
///
/// [`CompositionError::SequenceList`] for the list's `dm.list.*` failure,
/// [`CompositionError::SchemaSlotFailed`] for a declaration slot whose read
/// was refused, and another expression outcome in its own channel as
/// [`CompositionError::SequenceExpressionFailed`].
#[allow(clippy::too_many_arguments)]
fn plan_list_document(
    root: &Map<String, Value>,
    path: &Path,
    invocation_path: &Path,
    caller: &dyn DocumentFrontmatter,
    orders: &Arc<darkmatter::markdown::MappingOrders>,
    document_fail_fast: bool,
    options: &SequenceSourceOptions<'_>,
    recover: bool,
    independent: &mut Vec<CompositionError>,
) -> Result<(super::normalize::RecoveredPlan, Vec<Value>), CompositionError> {
    use darkmatter::markdown::lists::{
        ListCaller, ListDeclaration, ListKind, PreparedList, RenderOptions, structural_findings,
    };
    let file_resolution_context = options.file_resolution_context();
    let rows_property = darkmatter::markdown::lists::policy::BUILTIN_ROWS_PROPERTY;
    let order = AuthoredOrder::at_root(Arc::clone(orders));
    let keys = super::states::StateKeys {
        document: invocation_path, source: path, property: rows_property, order: order.child(rows_property), reference: None,
        source_text: options.reference_text, owner_text: options.owner.map(|owner| owner.original_text.as_str()),
    };
    let mut template_failures = keys.template(root.get("template"), &order.child("template")).into_iter();
    let mut state_failures = root.get(rows_property).and_then(Value::as_array)
        .map_or_else(Vec::new, |items| keys.rows(items));
    if let Some(error) = template_failures.next() {
        if recover {
            independent.extend(template_failures);
            independent.extend(state_failures.into_iter().map(|failure| failure.error));
        }
        return Err(error);
    }
    if !recover && !state_failures.is_empty() {
        return Err(state_failures.remove(0).error);
    }
    let result = (|| {
        // The file's shape is judged before anything is evaluated; a recovering
        // read leaves a row's own failure to the render, which sets it aside.
        if let Some(finding) = structural_findings(root, path, &ListKind::Builtin)
            .into_iter()
            .find(|finding| !recover || !finding.is_recoverable())
        {
            return Err(list_error(finding));
        }
        let declaration = ListDeclaration::from_document(root, path, &ListKind::Builtin).map_err(list_error)?;
        let prepared_values = match options.owner {
            Some(owner) => match super::list_caller_values(owner, &caller.to_object(), options) {
                Ok(values) => values,
                // The recovering walk reports an owner's own preparation
                // refusal separately. The list can still read its authored state.
                Err(_) if recover => None,
                Err(error) => return Err(error),
            },
            None => None,
        };
        let caller: &dyn DocumentFrontmatter = prepared_values.as_ref().map_or(caller, |values| values);
        let mut resolution = crate::composition::document_expression_resolution_context(
            invocation_path, options.compose_context, file_resolution_context, None,
        )?;
        if let Some(session) = options.slot_session() {
            resolution = resolution.with_slot_session(std::sync::Arc::clone(session));
        }
        // A file value the invoking document prepared keeps the file it
        // selected, as the document's own composition reads it.
        if let Some(files) = caller.file_values() {
            resolution = resolution.with_file_values(files);
        }
        let lookup = SourceExpressionLookup::new(caller, file_resolution_context, invocation_path);
        let caller = ListCaller::new(&lookup, &resolution)
            .with_isolated(options.owner.map_or_else(
                || caller_isolated_keys(invocation_path, file_resolution_context),
                |owner| crate::composition::schema::document_isolated_keys(&owner.markdown, invocation_path, file_resolution_context),
            ))
            .with_document(invocation_path);
        let prepared = PreparedList::prepare(declaration, &caller).map_err(|failure| list_failure(failure, path))?;
        // A list document is data it shares with `load_data`, so its rows are
        // judged with no run field laid over them: the run's token is attached
        // only to the plan, after the boundary (the formal sequence routes keep
        // the legacy `sequence_id` view).
        let render = RenderOptions::default().excluding_ordinals(state_failures.iter().map(|failure| failure.index));
        let (rendered, failures) = if recover {
            let recovered = prepared.render_recovering(&caller, &render).map_err(|failure| list_failure(failure, path))?;
            (recovered.list, recovered.failures)
        } else {
            (prepared.render(&caller, &render).map_err(|failure| list_failure(failure, path))?, Vec::new())
        };
        let rows_property = prepared.declaration().source().rows_key().to_string();
        let source = SequenceSource::DataFile { path: path.to_path_buf(), list: rows_property.clone(), operator: None };
        let mut recovered = super::normalize::plan_rendered_rows(
            rendered.rows(),
            source,
            path,
            document_fail_fast,
            &rows_property,
            super::normalize::allocate_sequence_id(invocation_path),
            recover,
        )?;
        if !failures.is_empty() {
            recovered.failures.extend(failures.into_iter().map(|error| super::normalize::ItemFailure {
                index: error.row().map_or(0, |row| row.saturating_sub(1)),
                error: list_error(error),
            }));
        }
        let authored = if recover { prepared.declaration().rows().to_vec() } else { Vec::new() };
        Ok((recovered, authored))
    })();
    let (mut recovered, authored) = match result {
        Ok(result) => result,
        Err(error) => {
            independent.extend(state_failures.into_iter().map(|failure| failure.error));
            return Err(error);
        }
    };
    recovered.failures.append(&mut state_failures);
    recovered.failures.sort_by_key(|failure| failure.index);
    Ok((recovered, authored))
}

/// The keys the document at `invocation_path` never passes to a child, as
/// its schema declares them; Darkmatter's baseline ones when the document
/// cannot be read here (its own preparation reports why).
pub(crate) fn caller_isolated_keys(
    invocation_path: &Path,
    file_resolution_context: &FileResolutionContext,
) -> Arc<std::collections::BTreeSet<String>> {
    let markdown = if data::is_markdown(invocation_path) {
        darkmatter::markdown::Markdown::try_from(invocation_path).ok()
    } else {
        crate::composition::read_local_text(invocation_path).ok().and_then(|text| {
            crate::composition::load_sequence_data_from_text(invocation_path, &text).ok().map(|(markdown, _)| markdown)
        })
    };
    match markdown {
        Some(markdown) => {
            crate::composition::schema::document_isolated_keys(&markdown, invocation_path, file_resolution_context)
        }
        None => Arc::clone(darkmatter::markdown::schemas::darkmatter_baseline_isolated_keys()),
    }
}

/// A whole referenced document supplies authored rows. Source strings are
/// interpreted only at the invocation root.
pub(super) fn formal_sequence_items<'a>(root: &'a Map<String, Value>, path: &Path) -> Result<&'a [Value], CompositionError> {
    let list = root.get("sequence").unwrap_or(&Value::Null);
    list.as_array().map(Vec::as_slice).ok_or_else(|| CompositionError::SequenceSourceShape {
        actual_type: super::super::json_util::json_type_name(list),
        list_only: true,
        site: Box::new(SequenceSite::at(path, "sequence")),
    })
}

/// Narrow a loaded document to the item list the plan is built from.
fn select_items(
    document: &Value,
    reference: &SequenceReference,
    formal: bool,
    path: &Path,
) -> Result<Vec<Value>, CompositionError> {
    if let Some(offset) = &reference.offset {
        let node = data::apply_offset(document, offset)?;
        return data::expect_list(node, Some(offset));
    }

    let Some(root) = document.as_object() else {
        // A root array is the ordinary shape for JSON/JSONL data files.
        return data::expect_list(document, None);
    };

    if formal && root.contains_key("sequence") {
        return formal_sequence_items(root, path).map(<[_]>::to_vec);
    }

    // Clean break (RATIFIED 2026-07-12): the external-only `kind: sequence` +
    // `list:` form is retired. Naming it explicitly beats "must have `sequence`"
    // for the authors who have to migrate.
    if root.contains_key("list") {
        return Err(CompositionError::SequenceExternalWrongType {
            path: path.to_path_buf(),
            problem: "the `list:` sequence shape has been removed; rename the property to `sequence:` \
             (the same shape now works both when referenced and when invoked directly)"
                .to_string(),
            site: Box::new(SequenceSite::at(path, "list")),
        });
    }

    Err(CompositionError::SequenceExternalWrongType {
        path: path.to_path_buf(),
        problem: "it must have a root `sequence:` list, be a list at its root, or be \
         reached with a `-> offset` path"
            .to_string(),
        site: Box::new(SequenceSite::file(path)),
    })
}

/// Apply a `::map`/`::name`/`::template` operator to every item.
fn apply_source_operator(
    items: Vec<Value>,
    operator: &SourceOperator,
    frontmatter: &dyn DocumentFrontmatter,
    invocation_path: &Path,
    options: &SequenceSourceOptions<'_>,
) -> Result<Vec<Value>, CompositionError> {
    data::apply_operator(items, operator, &|expression, item| {
        let lookup = SourceExpressionLookup::new(frontmatter, options.file_resolution_context(), invocation_path)
            .with_item(item)
            .with_compose_context(options.compose_context)
            .with_slot_session(options.slot_session());
        super::expr::evaluate_whole(expression, &lookup).map_err(|error| expression_failure(error, invocation_path))
    })
}
