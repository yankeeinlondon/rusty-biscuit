//! The document that owns a sequence's step list, and the values it fills
//! that list with.
//!
//! A sequence document has two views. Its *authored* view keeps the
//! `$state`/`template` declarations, its own and those of every inline
//! container beneath it, and is what the plan is built from. Its
//! *composition* view
//! ([`without_formal_sequence_keys`](crate::composition::without_formal_sequence_keys))
//! drops them, and is what Darkmatter composes. An owner's `template:` is
//! filled against the document's *prepared* values: its own properties under
//! the caller's setters, coerced and defaulted by its `$schema` exactly as its
//! full preparation would, but read from the frontmatter alone, with no shell
//! run and no body read. [`prepare_sequence_document_values`] produces them.
//!
//! [`SequenceDocumentScope`] records which whole document declared a plan, so
//! a root `sequence: child.yaml` is judged by `child.yaml`, never by the
//! invoking file that merely names it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::markdown::compose::expression::CallerFileOrigins;
use serde_json::{Map, Value};

use super::super::error::{CompositionError, DroppedOptional};
use super::super::prepare::PrepareOptions;
use super::super::schema::SchemaUse;
use super::super::types::{CallerInputLayers, CompositionMode, LaunchSchema, ResolvedCompositionSource};

/// A root sequence document as the sender of the handoff its own lifecycle
/// makes: `values` is the state its events read, and `received` the layers
/// the command handed it.
pub fn root_call_sender(
    source: &ResolvedCompositionSource,
    values: &Map<String, Value>,
    received: &CallerInputLayers,
    resolution: &biscuit_file::FileResolutionContext,
) -> crate::composition::CallSender {
    let context = resolution.for_source(&source.resolved_path);
    let isolation = super::source::caller_isolated_keys(&source.resolved_path, &context);
    let authored: Map<String, Value> = source.markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), value.clone())).collect();
    super::caller_values::Sender { isolation: &isolation, context: &context, received: Some(received), authored: Some(&authored) }
        .call_sender(values.iter())
}

/// The whole sequence document that declared a plan's step list.
///
/// Carried on [`SequencePlan::document_scope`](super::SequencePlan::document_scope)
/// for a list read from a whole document: the invoked file, or a whole file a
/// root `sequence:` references. A list selected out of a data file (an offset
/// or operator) has none, and neither does a dynamic source.
#[derive(Debug, Clone, PartialEq)]
pub struct SequenceDocumentScope {
    /// The file whose root declares the list.
    pub declaring_path: PathBuf,
    /// The list's property path within that file.
    pub property: String,
    /// The file's root as authored, declarations included.
    pub authored: Arc<Map<String, Value>>,
    /// The values the document's `template:` expressions read below each
    /// item's own fields: its prepared values when the caller supplied a
    /// captured context, else its authored values under the caller's setters.
    pub values: Arc<OwnerValues>,
}

/// A sequence document's prepared values, with no prompt: nothing launches
/// from it.
#[derive(Debug, Clone)]
pub struct SequenceDocumentPreparation {
    /// The document the values belong to.
    pub resolved_path: PathBuf,
    /// The composed frontmatter: authored properties under the caller's
    /// layers, after schema coercion, defaults, and interpolation. A value a
    /// frontmatter `$( … )` would produce keeps its authored text.
    pub values: Map<String, Value>,
    /// Whether the schema verdict was withheld
    /// ([`PrepareOptions::defer_schema_verdict`]), as for a bootstrap read.
    /// The values are coerced either way.
    pub schema_verdict_deferred: bool,
    /// The document's resolved `$schema` and, unless the verdict was
    /// withheld, its launch report.
    pub launch_schema: Option<LaunchSchema>,
    /// Invalid optional values the verdict dropped from [`Self::values`].
    pub dropped_optionals: Vec<DroppedOptional>,
    /// The caller layers the values were prepared under, with their records.
    pub input_layers: CallerInputLayers,
    /// The snapshot the values' `ctx.*` reads resolved against.
    pub compose_context: darkmatter::markdown::compose::ComposeContext,
    /// The caller file values the schema projected into [`Self::values`],
    /// with each caller's spelling.
    pub caller_file_origins: CallerFileOrigins,
}

/// The values an owner's `template:` reads, with the caller file values its
/// preparation projected into them.
///
/// A file a caller supplied for a `file(…)` property is already the caller's
/// file here (an absolute path); the origins keep how the caller wrote it and
/// where, so a template's failed read of it names the caller's reference, as
/// the owner's own composition would.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnerValues {
    /// The owner's prepared values, or its authored values under the
    /// caller's setters.
    pub values: Map<String, Value>,
    /// The caller file values among them; empty for authored values.
    pub caller_file_origins: CallerFileOrigins,
}

impl OwnerValues {
    /// Values no preparation made: none of them is a projected caller file.
    #[must_use]
    pub fn authored(values: Map<String, Value>) -> Self {
        Self { values, caller_file_origins: CallerFileOrigins::default() }
    }
}

impl From<SequenceDocumentPreparation> for OwnerValues {
    fn from(prepared: SequenceDocumentPreparation) -> Self {
        Self { values: prepared.values, caller_file_origins: prepared.caller_file_origins }
    }
}

impl super::expr::DocumentFrontmatter for OwnerValues {
    fn top_level(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    fn to_object(&self) -> Map<String, Value> {
        self.values.clone()
    }

    fn caller_file_origins(&self) -> Option<&CallerFileOrigins> {
        Some(&self.caller_file_origins)
    }
}

/// Prepare the values of the sequence document `source` under `options`, as
/// a container ([`SchemaUse::Container`]): the values it reads to build and
/// feed its children, every `required` one due now.
///
/// This is the canonical preparation of `mode` narrowed to the document's
/// frontmatter, in its composition view: the body is never read, no shell
/// runs (frontmatter `$( … )` expansion is disabled, not refused), and
/// nothing is launched. Caller setters keep their recorded origins, supplied
/// values are converted (`file(eager)`, `number`, …) before a derived
/// property reads them, and defaults apply. With
/// [`PrepareOptions::defer_schema_verdict`] the verdict is withheld, as a
/// bootstrap read withholds it; otherwise a missing or invalid document input
/// is the same typed error a full preparation reports.
///
/// ## Errors
///
/// The frontmatter-side errors of a full preparation:
/// [`CompositionError::MissingProperties`],
/// [`CompositionError::SchemaValidation`], [`CompositionError::SchemaLoad`],
/// and composition failures.
pub fn prepare_sequence_document_values(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
) -> Result<SequenceDocumentPreparation, CompositionError> {
    prepare_values(source, options, mode, SchemaUse::Container)
}

/// [`prepare_sequence_document_values`] for a document read as the agent
/// prompt it sends in `mode` ([`SchemaUse::Prompt`]): judged by the prompt
/// launch verdict, so only a `required; eager` property is missing now and a
/// required-but-not-eager one is left for the completion verdict. A dry run
/// inspects a prompt's inputs this way, without its body.
///
/// ## Errors
///
/// As [`prepare_sequence_document_values`].
pub fn prepare_prompt_values_with_schema(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
) -> Result<SequenceDocumentPreparation, CompositionError> {
    prepare_values(source, options, mode, SchemaUse::Prompt)
}

fn prepare_values(
    source: &ResolvedCompositionSource,
    options: PrepareOptions,
    mode: CompositionMode,
    schema_use: SchemaUse,
) -> Result<SequenceDocumentPreparation, CompositionError> {
    let view = super::super::resolve::composition_view(source);
    let deferred = options.defer_schema_verdict;
    let prepared = if deferred {
        super::super::prepare::prepare_values_on(&view, options, mode, schema_use)?
    } else {
        super::super::schema::prepare_values_with_schema(&view, options, mode, schema_use)?
    };
    let values = match prepared.effective_frontmatter {
        Value::Object(values) => values
            .iter()
            .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value)))
            .collect(),
        _ => Map::new(),
    };
    Ok(SequenceDocumentPreparation {
        resolved_path: prepared.resolved_path,
        values,
        schema_verdict_deferred: deferred,
        launch_schema: prepared.launch_schema,
        dropped_optionals: prepared.dropped_optionals,
        input_layers: prepared.input_layers,
        compose_context: prepared.compose_context,
        caller_file_origins: prepared.caller_file_origins,
    })
}

/// The values an owner's `template:` reads below each item's own fields.
///
/// `authored` is the owner's root as authored (literal tokens decoded) and
/// `keys` its declarations. When the template has an expression to fill and
/// `options` carries the invocation's captured context, these are the owner's
/// prepared values ([`prepare_sequence_document_values`], verdict withheld:
/// the owner's inputs are judged at its own preparation, not here), prepared
/// from `source`, which is only loaded then. Otherwise they are `authored`
/// under the caller's setters, by top-level key.
///
/// `referenced` is the path of a referenced owner (`None` for the invoked
/// document). With an invocation in `options`, a referenced owner's authored
/// values resolve from its own folder, through the context the invocation
/// derives for it; the caller's setters keep their recorded origins.
///
/// ## Errors
///
/// `source`'s load error, a referenced owner's context that cannot be built,
/// and the preparation's composition errors.
pub(crate) fn owner_values<'s>(
    authored: &Map<String, Value>,
    keys: &super::formal::FormalKeys<'_>,
    options: &super::SequenceSourceOptions<'_>,
    referenced: Option<&Path>,
    source: impl FnOnce() -> Result<std::borrow::Cow<'s, ResolvedCompositionSource>, CompositionError>,
) -> Result<OwnerValues, CompositionError> {
    if options.compose_context.is_some() && super::formal::template_reads_values(keys) {
        return prepared_owner_values(options, referenced, source).map(Option::unwrap_or_default);
    }
    Ok(OwnerValues::authored(match options.caller_layers {
        Some(layers) => layers.folded_values(Some(authored)),
        None => authored.clone(),
    }))
}

/// An owner's prepared values ([`prepare_sequence_document_values`], verdict
/// withheld) under `options`' caller layers, read from `source`, which is
/// only loaded here; `None` when `options` carries no captured context.
///
/// `referenced` is as for [`owner_values`].
///
/// ## Errors
///
/// As [`owner_values`].
pub(crate) fn prepared_owner_values<'s>(
    options: &super::SequenceSourceOptions<'_>,
    referenced: Option<&Path>,
    source: impl FnOnce() -> Result<std::borrow::Cow<'s, ResolvedCompositionSource>, CompositionError>,
) -> Result<Option<OwnerValues>, CompositionError> {
    let Some(context) = options.compose_context else { return Ok(None) };
    let mut prepare = PrepareOptions::new(options.file_resolution_context.clone());
    if let Some(layers) = options.caller_layers {
        prepare = layers.apply_to(prepare).resolving_document_from(options.file_resolution_context.clone());
    }
    if let (Some(invocation), Some(path)) = (options.invocation, referenced) {
        prepare = prepare.resolving_document_from(owner_resolution(invocation, path)?);
    }
    prepare.prepared_context = Some(context.clone());
    prepare.defer_schema_verdict = true;
    let source = source()?;
    let mode = super::states::markdown_action(&source).unwrap_or(CompositionMode::ChainedDocument);
    Ok(Some(prepare_sequence_document_values(&source, prepare, mode)?.into()))
}

/// The file-resolution context of the referenced owner at `path`, derived as
/// the graph walk derives each origin document's.
pub(crate) fn owner_resolution(
    invocation: &crate::invocation_context::InvocationContext,
    path: &Path,
) -> Result<biscuit_file::FileResolutionContext, CompositionError> {
    use crate::invocation_context::InvocationContextError;
    let path = biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf());
    match invocation.derive_source(&path) {
        Ok(context) => Ok(context.file_resolution_context().clone()),
        Err(InvocationContextError::ResolutionContext(error)) => Err(CompositionError::ResolutionContext(error)),
        Err(InvocationContextError::SourceWithoutParent(path)) => Err(CompositionError::sequence_invalid(
            crate::composition::error::Fault::of(crate::composition::error::SequenceRule::DocumentWithoutFolder),
            format!("referenced sequence document '{}' has no parent directory", path.display()),
            crate::composition::SequenceSite::file(&path),
        )),
    }
}

#[cfg(test)]
mod tests;
