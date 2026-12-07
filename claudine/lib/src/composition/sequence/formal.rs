//! The one pipeline for authored sequence lists.
//!
//! An authored list's owner is the document whose root carries the
//! `sequence:` list together with the optional `template:` and `$state:`
//! declarations ([`super::declarations`]), or an inline container task whose
//! `sequence:` is a list. A document root's `$schema` is the document schema
//! and is not read here. Every route (a document invoked directly, a whole
//! document another one references through [`super::source`], an inline
//! nested container) renders through Darkmatter's shared list renderer
//! ([`darkmatter::markdown::lists`]) under Claudine's registered `sequence`
//! row-key policy, then reads each completed row with the task grammar
//! ([`super::normalize::plan_rendered_rows`]).
//!
//! Claudine judges what it always refused in an authored row (a retired task
//! key, a reserved state key, a row or name of the wrong kind, a name no
//! template supplies) before any template runs, with its own diagnostics.
//! What the renderer judges after that is reported with its `dm.list.*`
//! code: a blank name, a template failure, a `$state` that does not resolve,
//! and a finished row its `$state` refuses. The run's `sequence_id` is laid
//! over each row's `$state` view only, so a legacy `$state` requiring it
//! still validates. User docs:
//! `claudine/docs/topics/flow-control/sequences.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, LazyLock};

use darkmatter::markdown::lists::{
    ListCaller, ListDeclaration, ListParts, ListSource, OriginKind, PreparedList, RenderOptions, RowKeyPolicy,
};
use serde_json::{Map, Value};

use super::super::error::{CompositionError, SequenceSite};
use super::super::json_util::json_type_name;
use super::declarations;
use super::expr::{DocumentFrontmatter, SourceExpressionLookup};
use super::model::{SequencePlan, SequenceSource};
use super::normalize::{ItemFailure, RecoveredPlan};
use super::reserved;

/// The declarations a formal sequence document carries beside its
/// `sequence:` list, as authored.
#[derive(Default, Clone, Copy)]
pub struct FormalKeys<'a> {
    /// The document's `template:` map: defaults filled into every row, in
    /// authored order.
    pub template: Option<&'a Map<String, Value>>,
    /// The document's `$state`, applied to each row's finished state.
    pub state_schema: Option<&'a Value>,
}

/// Read the formal declarations off the root of the document at
/// `source_path`, judging their placement and shape
/// ([`declarations::root_declarations`]).
///
/// ## Errors
///
/// The `SequenceDeclaration*` placement and shape errors, and
/// [`CompositionError::SequenceReservedTemplateKey`].
pub fn formal_keys<'a>(root: &'a Map<String, Value>, source_path: &Path) -> Result<FormalKeys<'a>, CompositionError> {
    if let Some(value) = root.get("fail_fast") {
        return Err(super::removed::removed_key(super::removed::RemovedOwner::Root, "fail_fast", value, source_path));
    }
    let declarations = declarations::root_declarations(root, source_path)?;
    Ok(FormalKeys {
        template: declarations.template,
        state_schema: declarations.state,
    })
}

/// The document that declares an authored list, as the formal pipeline
/// reads it.
pub struct FormalOwner<'a> {
    /// The owner's declarations ([`formal_keys`]).
    pub keys: FormalKeys<'a>,
    /// The file that declares the list. Its context resolves `$state` and
    /// anchors `template:` expressions, and it names the file in a
    /// declaration or state failure.
    pub declaring_path: &'a Path,
    /// The list's property path within that file (`sequence`,
    /// `sequence[1].sequence`), which locates every row diagnostic.
    pub list_property: &'a str,
    /// The owner's values, which `template:` expressions read below each
    /// row's own fields. The keys the owner's schema isolates never reach a
    /// template, and a caller file value among them keeps its caller's
    /// origin ([`DocumentFrontmatter::caller_file_origins`]).
    pub values: &'a dyn DocumentFrontmatter,
}

/// What a formal render reads beyond its owner.
#[derive(Clone, Copy)]
pub struct FormalRender<'a> {
    /// The request's file-resolution context.
    pub file_resolution_context: &'a biscuit_file::FileResolutionContext,
    /// The invocation's captured context, when the caller holds one; without
    /// it a template's `ctx.*` read is captured on demand.
    pub compose_context: Option<&'a darkmatter::markdown::compose::ComposeContext>,
    /// Set a row whose failure a check can recover from aside instead of
    /// failing the list.
    pub recover: bool,
    /// The run's schema-slot session, through which the list's `$state`
    /// slots resolve; without one Darkmatter builds one that asks nothing.
    pub slot_session: Option<&'a Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
}

impl<'a> FormalRender<'a> {
    /// A strict render through `file_resolution_context`.
    #[must_use]
    pub fn new(file_resolution_context: &'a biscuit_file::FileResolutionContext) -> Self {
        Self { file_resolution_context, compose_context: None, recover: false, slot_session: None }
    }
}

/// Normalize an owner's authored item list into a [`SequencePlan`].
///
/// `invocation_path` is the document that *ran* the sequence: it seeds the
/// `sequence_id` token. Everything else about the list comes from `owner`,
/// which differs from the invoking document only when the list was read from
/// a referenced whole document.
///
/// ## Errors
///
/// As [`render_formal_plan`].
pub fn normalize_formal_plan(
    items: Vec<Value>,
    owner: FormalOwner<'_>,
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Result<SequencePlan, CompositionError> {
    render_formal_plan(items, owner, source, invocation_path, document_fail_fast, FormalRender::new(file_resolution_context))
        .map(|recovered| recovered.plan)
}

/// Render an owner's authored rows into a plan: Claudine's checks of each
/// authored row, the shared renderer (shorthand, ordered template defaults,
/// generated fields, `$state`), then the task grammar over each completed
/// row.
///
/// With `render.recover`, a row whose failure a check can recover from is
/// set aside as an [`ItemFailure`] at its authored position; the rows kept
/// keep their authored ordinals.
///
/// ## Errors
///
/// The first authored-row refusal ([`CompositionError::SequenceNullItem`],
/// [`CompositionError::SequenceStepNameMissing`],
/// [`CompositionError::SequenceStepNameWrongType`],
/// [`CompositionError::SequenceReservedStateKey`],
/// [`CompositionError::RemovedGrammar`], or an invalid row), then the
/// renderer's [`CompositionError::SequenceList`] (or an expression outcome in
/// its own channel), then the task grammar's refusal of a completed row.
/// Recovering, only what fails the whole list: a declaration, a template
/// failure, or an expression outcome in its own channel.
pub fn render_formal_plan(
    items: Vec<Value>,
    owner: FormalOwner<'_>,
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
    render: FormalRender<'_>,
) -> Result<RecoveredPlan, CompositionError> {
    render_formal_plan_with_refusals(items, owner, source, invocation_path, document_fail_fast, render, &mut Vec::new())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_formal_plan_with_refusals(
    items: Vec<Value>,
    owner: FormalOwner<'_>,
    source: SequenceSource,
    invocation_path: &Path,
    document_fail_fast: bool,
    render: FormalRender<'_>,
    state_failures: &mut Vec<ItemFailure>,
) -> Result<RecoveredPlan, CompositionError> {
    let FormalOwner { keys, declaring_path, list_property, values } = owner;
    let template_names = keys.template.is_some_and(|template| template.contains_key("name"));
    let mut refused = BTreeMap::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(error) = authored_row_refusal(index, item, template_names, declaring_path, list_property) {
            if !render.recover {
                return Err(error);
            }
            refused.insert(index, error);
        }
    }

    let declaration = declaration(declaring_path, list_property, keys, Some(Value::Array(items.clone())))?;
    let resolution = resolution(declaring_path, &render, values)?;
    let lookup = SourceExpressionLookup::new(values, render.file_resolution_context, declaring_path);
    let caller = ListCaller::new(&lookup, &resolution)
        .with_isolated(isolated_keys(&keys, declaring_path, render.file_resolution_context))
        .with_document(declaring_path);
    if keys.state_schema.is_some() {
        crate::note_work!(SequenceSchemaPrepare, 1);
    }
    let failed = |failure| super::source::list_failure(failure, declaring_path);
    let prepared = PreparedList::prepare(declaration, &caller).map_err(failed)?;
    // The run's token exists before the rows render, so a legacy `$state`
    // that requires `sequence_id` judges the value the steps carry.
    let sequence_id = super::normalize::allocate_sequence_id(invocation_path);
    let mut options = RenderOptions::default()
        .excluding_ordinals(state_failures.iter().map(|failure| failure.index));
    if !super::data::is_markdown(declaring_path) || !matches!(source, SequenceSource::Inline) {
        options = options.with_validation_fields(Map::from_iter([("sequence_id".to_string(), Value::String(sequence_id.clone()))]));
    }
    let (rendered, list_failures) = if render.recover {
        let recovered = prepared.render_recovering(&caller, &options).map_err(failed)?;
        (recovered.list, recovered.failures)
    } else {
        (prepared.render(&caller, &options).map_err(failed)?, Vec::new())
    };

    let mut recovered = super::normalize::plan_rendered_rows(
        rendered.rows(), source, declaring_path, document_fail_fast, list_property, sequence_id, render.recover,
    )?;
    // A row the template filled nothing into keeps its authored value
    // (`- blue` stays a string) as its provenance.
    for (step, ordinal) in recovered.plan.steps.iter_mut().zip(&recovered.ordinals) {
        let row = rendered.rows().iter().find(|row| row.ordinal() == *ordinal);
        let templated = row.is_some_and(|row| row.value().keys().any(|key| {
            row.origin(key).is_some_and(|origin| origin.kind == OriginKind::Template)
        }));
        if !templated && let Some(item) = items.get(*ordinal) {
            step.raw_state = item.clone();
        }
    }
    if render.recover {
        // Claudine's own refusal of an authored row speaks for it; the
        // renderer's refusal of the same row is the same fault.
        let mut failures: BTreeMap<usize, CompositionError> = list_failures
            .into_iter()
            .map(|error| (error.row().map_or(0, |row| row.saturating_sub(1)), super::source::list_error(error)))
            .collect();
        failures.extend(refused);
        recovered.failures.extend(failures.into_iter().map(|(index, error)| ItemFailure { index, error }));
        recovered.failures.append(state_failures);
        recovered.failures.sort_by_key(|failure| failure.index);
    }
    Ok(recovered)
}

/// The value `key` takes in the authored `item` (zero-based `ordinal` in
/// the list at `list_property`) once its owner's `template:` defaults before
/// `key` are filled: the item's own value, the default, or `None`. Input
/// discovery reads a row's executable this way before the list renders.
///
/// ## Errors
///
/// The renderer's failure of that template default.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_template_default(
    template: &Map<String, Value>,
    key: &str,
    item: &Map<String, Value>,
    ordinal: usize,
    values: &dyn DocumentFrontmatter,
    declaring_path: &Path,
    list_property: &str,
    render: FormalRender<'_>,
) -> Result<Option<Value>, CompositionError> {
    let keys = FormalKeys { template: Some(template), state_schema: None };
    let declaration = declaration(declaring_path, list_property, keys, Some(Value::Array(Vec::new())))?;
    let resolution = resolution(declaring_path, &render, values)?;
    let lookup = SourceExpressionLookup::new(values, render.file_resolution_context, declaring_path);
    let caller = ListCaller::new(&lookup, &resolution)
        .with_isolated(isolated_keys(&keys, declaring_path, render.file_resolution_context))
        .with_document(declaring_path);
    let failed = |failure| super::source::list_failure(failure, declaring_path);
    let prepared = PreparedList::prepare(declaration, &caller).map_err(failed)?;
    prepared.fill_default(item, ordinal, key, &caller).map_err(failed)
}

/// Whether filling `keys`' template reads the owner's values at all: only a
/// string default is an expression; any other default is a literal.
#[must_use]
pub fn template_reads_values(keys: &FormalKeys<'_>) -> bool {
    keys.template.is_some_and(|template| template.values().any(Value::is_string))
}

/// The row-key policy of a Claudine-authored list: the registered
/// `sequence` list kind's, so execution keys stay in the row and out of the
/// `$state` view.
pub(crate) fn sequence_policy() -> Arc<RowKeyPolicy> {
    static POLICY: LazyLock<Arc<RowKeyPolicy>> = LazyLock::new(|| {
        Arc::new(RowKeyPolicy::from_rendering(&crate::composition::registration::sequence_list_rendering()))
    });
    Arc::clone(&POLICY)
}

/// The shared list declaration of `keys`' list authored at `list_property`
/// in `declaring_path`.
fn declaration(
    declaring_path: &Path,
    list_property: &str,
    keys: FormalKeys<'_>,
    rows: Option<Value>,
) -> Result<ListDeclaration, CompositionError> {
    let policy = sequence_policy();
    let owner = list_property.strip_suffix(policy.rows_property()).map_or("", |owner| owner.strip_suffix('.').unwrap_or(owner));
    ListDeclaration::from_parts(ListParts {
        source: ListSource::new(declaring_path, property_pointer(owner), policy.rows_property()),
        policy,
        rows,
        template: keys.template.map(|template| Value::Object(template.clone())),
        state: keys.state_schema.cloned(),
        requirements: None,
    })
    .map_err(super::source::list_error)
}

/// The expression context a list declared in `declaring_path` renders under,
/// attributing a read of one of the owner's caller file `values` to its
/// caller.
fn resolution(
    declaring_path: &Path,
    render: &FormalRender<'_>,
    values: &dyn DocumentFrontmatter,
) -> Result<darkmatter::markdown::compose::expression::ResolutionContext, CompositionError> {
    let mut context = crate::composition::document_expression_resolution_context(
        declaring_path, render.compose_context, render.file_resolution_context, None,
    )?;
    if let Some(session) = render.slot_session {
        context = context.with_slot_session(Arc::clone(session));
    }
    Ok(match values.caller_file_origins() {
        Some(origins) => context.with_caller_file_origins(origins),
        None => context,
    })
}

/// The keys the owner's schema isolates. Only a template with an expression
/// reads the owner's values, so no other list prepares the schema for them.
fn isolated_keys(
    keys: &FormalKeys<'_>,
    declaring_path: &Path,
    file_resolution_context: &biscuit_file::FileResolutionContext,
) -> Arc<BTreeSet<String>> {
    if template_reads_values(keys) {
        super::source::caller_isolated_keys(declaring_path, file_resolution_context)
    } else {
        Arc::clone(darkmatter::markdown::schemas::darkmatter_baseline_isolated_keys())
    }
}

/// An RFC 6901 pointer for a dotted property path (`sequence[1].group` is
/// `/sequence/1/group`); the empty path is the root.
fn property_pointer(property: &str) -> String {
    let mut pointer = String::new();
    for segment in property.split('.').filter(|segment| !segment.is_empty()) {
        let (key, indices) = segment.split_once('[').map_or((segment, ""), |(key, rest)| (key, rest));
        pointer.push('/');
        pointer.push_str(&darkmatter::markdown::lists::declaration::pointer_token(key));
        for index in indices.split('[').map(|index| index.trim_end_matches(']')).filter(|index| !index.is_empty()) {
            pointer.push('/');
            pointer.push_str(index);
        }
    }
    pointer
}

/// What Claudine refuses in the authored `item` before any template runs,
/// with the diagnostic the task grammar has always given it.
pub(super) fn authored_row_refusal(
    index: usize,
    item: &Value,
    template_names: bool,
    declaring_path: &Path,
    list_property: &str,
) -> Option<CompositionError> {
    let property = format!("{list_property}[{index}]");
    let map = match item {
        Value::String(_) => return None,
        Value::Object(map) => map,
        Value::Null => {
            return Some(CompositionError::SequenceNullItem { index, site: Box::new(SequenceSite::at(declaring_path, &property)) });
        }
        other => {
            return Some(CompositionError::sequence_invalid(
                crate::composition::error::Fault::of(crate::composition::error::SequenceRule::StepType).item(index + 1).actual_type(json_type_name(other)),
                format!("step {} must be a string or object, got {}", index + 1, json_type_name(other)),
                SequenceSite::at(declaring_path, &property),
            ));
        }
    };
    if let Err(error) = super::removed::refuse_removed(super::removed::RemovedOwner::Task, map, declaring_path, &property) {
        return Some(error);
    }
    let name = match map.get("name") {
        Some(Value::String(name)) => Some(name.clone()),
        Some(other) => {
            return Some(CompositionError::SequenceStepNameWrongType {
                index,
                found: json_type_name(other).to_string(),
                site: Box::new(SequenceSite::at(declaring_path, &format!("{property}.name"))),
            });
        }
        None if template_names => None,
        None => {
            return Some(CompositionError::SequenceStepNameMissing { index, site: Box::new(SequenceSite::at(declaring_path, &property)) });
        }
    };
    let reserved = map.keys().find(|key| {
        !reserved::is_executable_key(key) && !reserved::is_task_option_key(key) && reserved::is_reserved_state_key(key)
    })?;
    let site = SequenceSite::at(declaring_path, &format!("{property}.{reserved}"));
    Some(CompositionError::SequenceReservedStateKey {
        index,
        key: reserved.clone(),
        site: Box::new(match name {
            Some(name) => site.in_task(name),
            None => site,
        }),
    })
}

#[cfg(test)]
mod tests;
