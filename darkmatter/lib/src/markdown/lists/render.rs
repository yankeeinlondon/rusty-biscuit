//! Rendering a declared list into rows.
//!
//! [`PreparedList::prepare`] runs once per reached render, before any row is
//! read: it enters the list on the caller's evaluation path (refusing a
//! cycle or a list nested too deep), derives the list's own expression
//! context, parses each template default, and resolves `$state` and the
//! caller requirements through the caller's read gates. [`PreparedList::render`]
//! then checks the caller requirements and renders every row in authored
//! order: string shorthand, template defaults filled in authored template
//! order, the generated fields, and `$state` judged on a working copy.
//!
//! A template reads the row being rendered (its authored fields plus the
//! defaults filled before the one being evaluated) over the caller's
//! values. Reserved namespaces, host globals, and lexical locals keep their
//! meaning; a row field replaces the caller's same-named document field
//! whole, for a bare path, an `fm.` path, and a bare `fm` alike; a template
//! key not filled yet reads as unset; and a key the caller isolates never
//! reaches the list. See `darkmatter/docs/topics/loading-data.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};
use simplified_schema::{SchemaRoot, ValidationProblemKind};

use super::declaration::{ListDeclaration, ListSource, REQUIREMENTS_KEY, STATE_KEY, check_name, check_row, pointer_token};
use super::error::{ListError, ListErrorCode, ListReason};
use super::ids::allocate_row_metadata;
use crate::markdown::compose::expression::binding::{BindingView, EvaluationSession, ResolvedBinding, ScopeId};
use crate::markdown::compose::expression::iteration::IterationPath;
use crate::markdown::compose::expression::{
    AuthoredMode, EvaluationLookup, ExpressionError, FmPath, LexicalScope, PreparedValue, ResolutionContext,
    evaluate_prepared, fm_namespace_path, is_reserved_namespace, prepare_value,
};
use crate::markdown::schemas::{DarkmatterSchemas, EffectiveSchema, ValidationReport};
use crate::markdown::{Markdown, MarkdownError};

/// The function name a list's schema reads are judged as.
const SCHEMA_READER: &str = "load_data";

/// The outer values and authority a list renders under.
pub struct ListCaller<'a> {
    lookup: &'a dyn EvaluationLookup,
    context: &'a ResolutionContext,
    isolated: Arc<BTreeSet<String>>,
    document: Option<PathBuf>,
}

/// A lookup with no document values: a standalone call's caller.
struct NoValues;

impl EvaluationLookup for NoValues {
    fn get(&self, _path: &str) -> Option<Value> {
        None
    }
}

static NO_VALUES: NoValues = NoValues;

impl<'a> ListCaller<'a> {
    /// A caller whose visible values `lookup` answers, with the read
    /// authority of `context`. Darkmatter's baseline isolated keys never
    /// reach the list.
    #[must_use]
    pub fn new(lookup: &'a dyn EvaluationLookup, context: &'a ResolutionContext) -> Self {
        Self {
            lookup,
            context,
            isolated: Arc::clone(crate::markdown::schemas::darkmatter_baseline_isolated_keys()),
            document: None,
        }
    }

    /// A caller with no document values, only `context`'s authority: a
    /// standalone call.
    #[must_use]
    pub fn standalone(context: &'a ResolutionContext) -> Self {
        Self::new(&NO_VALUES, context)
    }

    /// The top-level keys the caller's schema isolates; they never reach the
    /// list, so a template or requirement reads them as unset.
    #[must_use]
    pub fn with_isolated(mut self, isolated: Arc<BTreeSet<String>>) -> Self {
        self.isolated = isolated;
        self
    }

    /// The calling document a requirement failure names.
    #[must_use]
    pub fn with_document(mut self, document: impl Into<PathBuf>) -> Self {
        self.document = Some(document.into());
        self
    }

    /// The caller's values as the list inherits them: its document object
    /// less every isolated key.
    fn inherited(&self) -> Map<String, Value> {
        let mut values = match self.lookup.get("fm") {
            Some(Value::Object(values)) => values,
            _ => Map::new(),
        };
        values.retain(|key, _| !self.isolated.contains(key));
        values
    }
}

/// Why a list did not render: a typed list failure, or an expression outcome
/// that keeps its own channel (a dry run's or an editor's pending read, a
/// slot's refused read, an exhausted iteration budget), unwrapped from any
/// collection callback that raised it.
#[derive(Debug, Clone)]
pub enum ListFailure {
    List(Box<ListError>),
    Expression(Box<ExpressionError>),
}

impl ListFailure {
    /// The typed list failure, when this is one.
    #[must_use]
    pub fn as_list(&self) -> Option<&ListError> {
        match self {
            Self::List(error) => Some(error),
            Self::Expression(_) => None,
        }
    }
}

impl fmt::Display for ListFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::List(error) => error.fmt(f),
            Self::Expression(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ListFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::List(error) => Some(error.as_ref()),
            Self::Expression(error) => Some(error.as_ref()),
        }
    }
}

impl From<ListError> for ListFailure {
    fn from(error: ListError) -> Self {
        Self::List(Box::new(error))
    }
}

/// The outcome beneath `error`'s collection callback wrappers when it keeps
/// its own channel instead of becoming a list failure: a withheld read
/// ([`ExpressionError::withholds_result`]) or an exhausted budget. It is not
/// the list's fault and no caller may recover from it, so it leaves the
/// renderer bare, whatever callback (`map`, `try(map(…))`) raised it, and
/// every consumer of [`ListFailure::Expression`] reads its top-level variant.
fn channel_outcome(error: &ExpressionError) -> Option<&ExpressionError> {
    let outcome = error.without_callbacks();
    (outcome.withholds_result() || matches!(outcome, ExpressionError::IterationLimit(_))).then_some(outcome)
}

/// The cycle or depth failure a template's nested list read raised: it
/// fails the whole chain of lists, never one row.
fn recursion_failure(error: &ExpressionError) -> Option<&ListError> {
    error
        .list_failure()
        .map(|list| &list.error)
        .filter(|error| matches!(error.code(), ListErrorCode::Cycle | ListErrorCode::Depth))
}

/// One template default, ready to fill.
#[derive(Debug, Clone)]
enum TemplateDefault {
    /// Copied as written.
    Literal(Value),
    /// A top-level string, interpolated per row.
    Evaluated(Box<PreparedValue>),
}

/// A resolved `$state` or requirement declaration.
#[derive(Clone)]
struct PreparedSchema {
    /// `None` for a declaration that constrains nothing (`{}`).
    schema: Option<Arc<EffectiveSchema>>,
}

impl PreparedSchema {
    fn validate(&self, instance: &Value) -> Option<ValidationReport> {
        self.schema.as_ref().map(|schema| schema.validate(instance))
    }
}

/// A list whose declarations are resolved for one caller.
pub struct PreparedList {
    declaration: ListDeclaration,
    context: ResolutionContext,
    template: Vec<(String, TemplateDefault)>,
    template_keys: BTreeSet<String>,
    state: Option<PreparedSchema>,
    requirements: Option<PreparedSchema>,
    view: Arc<BindingView>,
}

impl fmt::Debug for PreparedList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedList")
            .field("source", self.declaration.source())
            .field("template", &self.template_keys)
            .field("state", &self.state.is_some())
            .field("requirements", &self.requirements.is_some())
            .finish_non_exhaustive()
    }
}

/// What the renderer adds for one render beyond the list itself.
#[derive(Debug, Clone, Default)]
pub struct RenderOptions {
    validation_fields: Map<String, Value>,
    excluded_ordinals: BTreeSet<usize>,
}

impl RenderOptions {
    /// Skip rows the host refused during its structural check. Remaining
    /// rows retain their original authored ordinals.
    #[must_use]
    pub fn excluding_ordinals(mut self, ordinals: impl IntoIterator<Item = usize>) -> Self {
        self.excluded_ordinals.extend(ordinals);
        self
    }

    /// Lays `fields` over each row's `$state` view only: a runner's
    /// invocation values (`sequence_id`), judged and never returned.
    #[must_use]
    pub fn with_validation_fields(mut self, fields: Map<String, Value>) -> Self {
        self.validation_fields = fields;
        self
    }
}

/// Where a rendered field's value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginKind {
    /// Written in the row (a string row's name included).
    Authored,
    /// Filled from the template.
    Template,
    /// Generated for the row.
    Generated,
}

/// A rendered field's origin: its kind and the RFC 6901 pointer, in the list
/// source, of the authored value that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldOrigin {
    pub kind: OriginKind,
    pub pointer: String,
}

/// One rendered row.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedRow {
    value: Map<String, Value>,
    ordinal: usize,
    origins: BTreeMap<String, FieldOrigin>,
}

#[allow(missing_docs)]
impl RenderedRow {
    #[must_use]
    pub fn value(&self) -> &Map<String, Value> {
        &self.value
    }

    #[must_use]
    pub fn into_value(self) -> Map<String, Value> {
        self.value
    }

    /// The row's zero-based position in the authored list.
    #[must_use]
    pub const fn ordinal(&self) -> usize {
        self.ordinal
    }

    /// Where the top-level field `key` came from.
    #[must_use]
    pub fn origin(&self, key: &str) -> Option<&FieldOrigin> {
        self.origins.get(key)
    }
}

/// A rendered list: its rows in authored order, each with its origins.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedList {
    source: ListSource,
    rows: Vec<RenderedRow>,
}

#[allow(missing_docs)]
impl RenderedList {
    #[must_use]
    pub fn source(&self) -> &ListSource {
        &self.source
    }

    #[must_use]
    pub fn rows(&self) -> &[RenderedRow] {
        &self.rows
    }

    /// The rows as the array `load_data` returns.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Array(self.rows.iter().map(|row| Value::Object(row.value.clone())).collect())
    }

    /// The pointer, in the list source, of the authored value behind the
    /// returned value at `path` below row `row` (a returned-array index):
    /// an authored field descends into its row's value, a template default
    /// and a generated field stop at their declaration and row.
    #[must_use]
    pub fn origin_pointer(&self, row: usize, path: &[String]) -> Option<String> {
        let rendered = self.rows.get(row)?;
        let Some((key, rest)) = path.split_first() else {
            return Some(self.source.row(rendered.ordinal));
        };
        let origin = rendered.origins.get(key)?;
        Some(match origin.kind {
            OriginKind::Authored if origin.pointer != self.source.row(rendered.ordinal) => {
                rest.iter().fold(origin.pointer.clone(), |pointer, segment| format!("{pointer}/{}", pointer_token(segment)))
            }
            _ => origin.pointer.clone(),
        })
    }
}

/// The rows a recovering render could render, and why the others could not.
#[derive(Debug, Clone)]
pub struct RecoveredList {
    /// The rendered rows; their generated fields count only these rows.
    pub list: RenderedList,
    /// The authored rows that failed, in authored order.
    pub failures: Vec<ListError>,
}

/// A row that passed its shape, name, and template checks, before its
/// generated fields.
struct StagedRow {
    value: Map<String, Value>,
    ordinal: usize,
    origins: BTreeMap<String, FieldOrigin>,
    name: String,
}

impl PreparedList {
    /// Resolves `declaration` for `caller`.
    ///
    /// ## Errors
    ///
    /// `dm.list.cycle` or `dm.list.depth` when the list is already active on
    /// the caller's path or would nest too deep; `dm.list.invalid_declaration`
    /// for a `$state` or requirement declaration that does not resolve (or a
    /// requirement that is not an object schema); an exhausted iteration
    /// budget, a slot's refused schema read, or (in a dry run) a slot left
    /// unresolved for a read the run may not ask for, in its own channel.
    ///
    /// A declaration's `{{ … }}` slots resolve through the evaluating slot's
    /// session inside a slot, else the caller context's
    /// ([`ResolutionContext::with_slot_session`]), else a session built for
    /// the caller's own context: they run with the request's grants, never
    /// passively.
    pub fn prepare(declaration: ListDeclaration, caller: &ListCaller<'_>) -> Result<Self, ListFailure> {
        let path = declaration.source().path().to_path_buf();
        let lists = caller.context.lists.enter(&path)?;
        caller
            .context
            .iteration
            .reserve_visit(&IterationPath::empty())
            .map_err(|error| ListFailure::Expression(Box::new(ExpressionError::IterationLimit(Box::new(error)))))?;
        let mut context = caller.context.clone();
        // Its `{{ … }}` slots resolve in the request, through the command's
        // session (decided with the caller's permissions, never the list
        // checkout's).
        if context.slot_session.is_none() && (declaration.state().is_some() || declaration.requirements().is_some()) {
            context.slot_session = Some(request_slot_session(caller.context));
        }
        // The list's written references are its own: they resolve in the
        // list's source context (its own checkout when it lies in another
        // one), while the read gates, grants, and runtime stay the caller's.
        let source_context = lists.source_context(&caller.context.file_resolution_context, &path);
        context.cwd = source_context.cwd().to_path_buf();
        context.repository_root = source_context.repository_root().map(Path::to_path_buf);
        context.package_area = source_context.package_area().map(Path::to_path_buf);
        context.file_resolution_context = source_context;
        // The outer call's file argument is not this list's file.
        context.active_file_value = None;
        context.lists = lists;

        let mut template = Vec::new();
        for (key, default) in declaration.template().into_iter().flatten() {
            let prepared = match default {
                Value::String(_) => {
                    let prepared = prepare_value(default, AuthoredMode::InterpolatedValue).map_err(|error| {
                        declaration
                            .source()
                            .error(
                                ListErrorCode::InvalidDeclaration,
                                declaration.source().template_field(key),
                                format!("the template default for `{key}` does not parse: {error}"),
                            )
                            .with_key(key.clone())
                            .with_reason(ListReason::Invalid)
                            .with_cause(error)
                    })?;
                    TemplateDefault::Evaluated(Box::new(prepared))
                }
                literal => TemplateDefault::Literal(literal.clone()),
            };
            template.push((key.clone(), prepared));
        }
        let template_keys = template.iter().map(|(key, _)| key.clone()).collect();

        let state = declaration
            .state()
            .map(|value| prepare_schema(value, STATE_KEY, false, declaration.source(), &context))
            .transpose()?;
        let requirements = declaration
            .requirements()
            .map(|value| prepare_schema(value, REQUIREMENTS_KEY, true, declaration.source(), &context))
            .transpose()?;
        let view = Arc::new(
            BindingView::builder(ScopeId::new("darkmatter.list-template")).build().expect("an empty view is valid"),
        );
        Ok(Self { declaration, context, template, template_keys, state, requirements, view })
    }

    #[must_use]
    pub fn declaration(&self) -> &ListDeclaration {
        &self.declaration
    }

    /// The list's own expression context: the caller's authority, anchored
    /// at the list's file, with the list entered on the evaluation path.
    #[must_use]
    pub fn context(&self) -> &ResolutionContext {
        &self.context
    }

    /// Renders every row; the first failure fails the whole list.
    ///
    /// `caller` must be the caller the list was prepared for.
    ///
    /// ## Errors
    ///
    /// The first failure in the order: caller requirements, then each row's
    /// shape, name, and template defaults in authored order, then each
    /// finished row's `$state` in authored order.
    pub fn render(&self, caller: &ListCaller<'_>, options: &RenderOptions) -> Result<RenderedList, ListFailure> {
        self.run(caller, options, false).map(|recovered| recovered.list)
    }

    /// Renders every row it can, setting aside each row whose failure a
    /// caller may recover from ([`ListError::is_recoverable`]). The rows
    /// rendered are numbered among themselves; each keeps its authored
    /// ordinal, and a row whose finished state fails is removed after
    /// numbering.
    ///
    /// ## Errors
    ///
    /// A failure no row recovery covers: an unmet requirement, a template
    /// failure, or an expression outcome in its own channel.
    pub fn render_recovering(&self, caller: &ListCaller<'_>, options: &RenderOptions) -> Result<RecoveredList, ListFailure> {
        self.run(caller, options, true)
    }

    fn run(&self, caller: &ListCaller<'_>, options: &RenderOptions, recover: bool) -> Result<RecoveredList, ListFailure> {
        self.check_requirements(caller)?;
        let source = self.declaration.source();
        let mut staged = Vec::with_capacity(self.declaration.rows().len());
        let mut failures = Vec::new();
        for (ordinal, row) in self.declaration.rows().iter().enumerate() {
            if options.excluded_ordinals.contains(&ordinal) {
                continue;
            }
            self.context
                .iteration
                .reserve_visit(&IterationPath::empty())
                .map_err(|error| ListFailure::Expression(Box::new(ExpressionError::IterationLimit(Box::new(error)))))?;
            match self.stage(ordinal, row, caller) {
                Ok(row) => staged.push(row),
                Err(ListFailure::List(error)) if recover && error.is_recoverable() => failures.push(*error),
                Err(failure) => return Err(failure),
            }
        }
        let metadata = allocate_row_metadata(staged.iter().map(|row| row.name.as_str()));
        let mut rows = Vec::with_capacity(staged.len());
        for (mut row, metadata) in staged.into_iter().zip(metadata) {
            metadata.write_into(&mut row.value);
            for key in super::ids::GENERATED_KEYS {
                row.origins.insert(key.to_string(), FieldOrigin { kind: OriginKind::Generated, pointer: source.row(row.ordinal) });
            }
            match self.check_state(&row, &metadata.id, options) {
                Ok(()) => rows.push(RenderedRow { value: row.value, ordinal: row.ordinal, origins: row.origins }),
                Err(error) if recover => failures.push(error),
                Err(error) => return Err(error.into()),
            }
        }
        failures.sort_by_key(|failure| failure.row());
        Ok(RecoveredList { list: RenderedList { source: source.clone(), rows }, failures })
    }

    /// Judges the caller's inherited values against the list's requirements
    /// on a working copy.
    fn check_requirements(&self, caller: &ListCaller<'_>) -> Result<(), ListFailure> {
        let Some(report) = self.requirements.as_ref().and_then(|schema| schema.validate(&Value::Object(caller.inherited()))) else {
            return Ok(());
        };
        let Some(problem) = report.problems.first() else { return Ok(()) };
        let source = self.declaration.source();
        let key = problem_key(problem);
        let declared = key.as_deref().is_some_and(|key| {
            self.declaration.requirements().and_then(Value::as_object).is_some_and(|declared| declared.contains_key(key))
        });
        let property = match key.as_deref() {
            Some(key) if declared => format!("{}/{}", source.declaration(REQUIREMENTS_KEY), pointer_token(key)),
            _ => source.declaration(REQUIREMENTS_KEY),
        };
        let mut error = source
            .error(ListErrorCode::Requirement, property, format!("the caller does not meet the list's requirements: {}", problem.message))
            .with_reason(problem_reason(problem))
            .with_validator_refusal(crate::user_events::document_schema::ValidatorRefusal::of(problem));
        if let Some(key) = key {
            error = error.with_key(key);
        }
        if let Some(document) = &caller.document {
            error = error.with_document(document.clone());
        }
        Err(error.into())
    }

    /// One row's shape, its shorthand, its template defaults, and its name.
    fn stage(&self, ordinal: usize, row: &Value, caller: &ListCaller<'_>) -> Result<StagedRow, ListFailure> {
        let source = self.declaration.source();
        let policy = self.declaration.policy();
        let template_names = self.template_keys.contains("name");
        check_row(ordinal, row, source, policy, template_names, &mut Err)?;
        let (mut value, mut origins) = match row {
            Value::String(name) => {
                let origin = FieldOrigin { kind: OriginKind::Authored, pointer: source.row(ordinal) };
                (Map::from_iter([("name".to_string(), Value::String(name.clone()))]), BTreeMap::from([("name".to_string(), origin)]))
            }
            Value::Object(map) => {
                let origins = map
                    .keys()
                    .map(|key| (key.clone(), FieldOrigin { kind: OriginKind::Authored, pointer: source.row_field(ordinal, key) }))
                    .collect();
                (map.clone(), origins)
            }
            _ => unreachable!("`check_row` admits only a string or a mapping"),
        };
        for (key, default) in &self.template {
            if value.contains_key(key) {
                continue;
            }
            let filled = self.fill(key, default, &value, ordinal, caller)?;
            value.insert(key.clone(), filled);
            origins.insert(key.clone(), FieldOrigin { kind: OriginKind::Template, pointer: source.template_field(key) });
        }
        if origins.get("name").is_some_and(|origin| origin.kind == OriginKind::Template) {
            let name = value.get("name").expect("a filled default is present");
            check_name(name, source.template_field("name"), ordinal, source, &mut Err)?;
        }
        let name = value.get("name").and_then(Value::as_str).expect("a checked name is a string").to_string();
        Ok(StagedRow { value, ordinal, origins, name })
    }

    /// The default for `key` filled for the zero-based authored row
    /// `ordinal`, `row` being the row filled so far.
    fn fill(
        &self,
        key: &str,
        default: &TemplateDefault,
        row: &Map<String, Value>,
        ordinal: usize,
        caller: &ListCaller<'_>,
    ) -> Result<Value, ListFailure> {
        let source = self.declaration.source();
        match default {
            TemplateDefault::Literal(literal) => Ok(literal.clone()),
            TemplateDefault::Evaluated(prepared) => self.evaluate(prepared, row, caller).map_err(|error| {
                if let Some(outcome) = channel_outcome(&error) {
                    return ListFailure::Expression(Box::new(outcome.clone()));
                }
                if let Some(nested) = recursion_failure(&error) {
                    // The innermost list whose template made the read
                    // names itself and the template field; outer lists
                    // pass the failure on unchanged.
                    return if nested.key().is_some() {
                        nested.clone().into()
                    } else {
                        nested.clone().with_source(source.path()).at(source.template_field(key)).with_key(key).into()
                    };
                }
                source
                    .error(
                        ListErrorCode::TemplateExpression,
                        source.template_field(key),
                        format!("the template default for `{key}` failed for row {}: {error}", ordinal + 1),
                    )
                    .with_row(ordinal + 1)
                    .with_key(key)
                    .with_cause(error)
                    .into()
            }),
        }
    }

    /// The value `key` takes in the zero-based authored row `ordinal` once
    /// the template defaults before it are filled in authored template
    /// order: the row's own value when it authors `key`, the default
    /// otherwise, `None` when neither supplies it. Nothing else of the row is
    /// judged, so a host can learn one field (an executable, say) before the
    /// row renders.
    ///
    /// `caller` must be the caller the list was prepared for.
    ///
    /// ## Errors
    ///
    /// A template failure, as [`Self::render`] reports it for that row.
    pub fn fill_default(
        &self,
        row: &Map<String, Value>,
        ordinal: usize,
        key: &str,
        caller: &ListCaller<'_>,
    ) -> Result<Option<Value>, ListFailure> {
        if let Some(value) = row.get(key) {
            return Ok(Some(value.clone()));
        }
        let mut value = row.clone();
        for (name, default) in &self.template {
            if value.contains_key(name) {
                continue;
            }
            let filled = self.fill(name, default, &value, ordinal, caller)?;
            if name == key {
                return Ok(Some(filled));
            }
            value.insert(name.clone(), filled);
        }
        Ok(None)
    }

    /// Evaluates one template default for the row filled so far.
    fn evaluate(&self, prepared: &PreparedValue, row: &Map<String, Value>, caller: &ListCaller<'_>) -> Result<Value, ExpressionError> {
        let lookup = RowLookup { caller: caller.lookup, isolated: &caller.isolated, row, template_keys: &self.template_keys, context: &self.context };
        let session = EvaluationSession::associate(Arc::clone(&self.view), &lookup, [])
            .map_err(|error| ExpressionError::Binding(Box::new(error)))?;
        let deferrals = self.context.passive.as_ref().map(crate::markdown::compose::passive::PassiveSession::recording_scope);
        let value = evaluate_prepared(prepared, &session).map_err(|error| match error {
            MarkdownError::Interpolation { cause, .. } => *cause,
            other => ExpressionError::failed(
                "template",
                other.to_string(),
                crate::markdown::compose::expression::FunctionFault::new(crate::markdown::compose::expression::FunctionRule::TemplateFailed),
            ),
        })?;
        // A dry run leaves an expression it cannot evaluate as written, which
        // would put the template's text in the row: the whole read defers.
        if let Some(deferral) = deferrals.and_then(|scope| scope.first()) {
            return Err(ExpressionError::Unavailable(Box::new(deferral.reason)));
        }
        Ok(value)
    }

    /// Judges a finished row's `$state` view (its execution keys left out,
    /// the validation-only fields laid over it) on a working copy.
    fn check_state(&self, row: &StagedRow, id: &str, options: &RenderOptions) -> Result<(), ListError> {
        let policy = self.declaration.policy();
        let mut view = policy.state_view(&row.value);
        view.extend(options.validation_fields.iter().map(|(key, value)| (key.clone(), value.clone())));
        let Some(report) = self.state.as_ref().and_then(|schema| schema.validate(&Value::Object(view))) else {
            return Ok(());
        };
        let Some(problem) = report.problems.first() else { return Ok(()) };
        let source = self.declaration.source();
        let key = problem_key(problem);
        let execution_only = key
            .as_deref()
            .is_some_and(|key| policy.is_execution_only(key) && !options.validation_fields.contains_key(key));
        let reason = if execution_only { ListReason::ExecutionOnly } else { problem_reason(problem) };
        let property = match (&problem.kind, key.as_deref()) {
            (ValidationProblemKind::Missing, _) if problem.path.is_empty() => source.row(row.ordinal),
            (_, Some(key)) => {
                let below: Vec<String> = problem.instance_path.segments().iter().skip(1).cloned().collect();
                match row.origins.get(key) {
                    Some(origin) if origin.kind == OriginKind::Authored && origin.pointer != source.row(row.ordinal) => {
                        below.iter().fold(origin.pointer.clone(), |pointer, segment| format!("{pointer}/{}", pointer_token(segment)))
                    }
                    Some(origin) => origin.pointer.clone(),
                    None => source.row(row.ordinal),
                }
            }
            _ => source.row(row.ordinal),
        };
        let message = if execution_only {
            format!(
                "row {}'s `$state` requires `{}`, which only the host's runner supplies; a data read has none",
                row.ordinal + 1,
                key.as_deref().unwrap_or_default()
            )
        } else {
            format!("row {} does not satisfy `$state`: {}", row.ordinal + 1, problem.message)
        };
        let mut error = source
            .error(ListErrorCode::State, property, message)
            .with_row(row.ordinal + 1)
            .with_id(id)
            .with_reason(reason);
        if !execution_only {
            error = error.with_validator_refusal(crate::user_events::document_schema::ValidatorRefusal::of(problem));
        }
        if let Some(key) = key {
            error = error.with_key(key);
        }
        Err(error)
    }
}

/// The top-level key a validation problem is about: the missing property,
/// or the first segment of the failing value's path.
fn problem_key(problem: &simplified_schema::ValidationProblem) -> Option<String> {
    match (&problem.kind, &problem.property) {
        (ValidationProblemKind::Missing, Some(name)) if problem.path.is_empty() => Some(name.clone()),
        _ => problem.instance_path.first().map(ToString::to_string),
    }
}

fn problem_reason(problem: &simplified_schema::ValidationProblem) -> ListReason {
    match problem.kind {
        ValidationProblemKind::Missing => ListReason::Missing,
        ValidationProblemKind::Type => ListReason::WrongType,
        ValidationProblemKind::Invalid => ListReason::Invalid,
    }
}

/// Resolves the schema declaration `value` (`key` of the list owner) in the
/// list's context, through the caller's read gates, observing what it reads.
fn prepare_schema(
    value: &Value,
    key: &str,
    object_only: bool,
    source: &ListSource,
    context: &ResolutionContext,
) -> Result<PreparedSchema, ListFailure> {
    let declaration = |reason: ListReason, message: String| {
        source.error(ListErrorCode::InvalidDeclaration, source.declaration(key), message).with_key(key.to_string()).with_reason(reason)
    };
    let mut frontmatter = crate::markdown::Frontmatter::new();
    frontmatter
        .insert("$schema", value.clone())
        .map_err(|error| declaration(ListReason::Invalid, format!("`{key}` cannot be read as a schema: {error}")))?;
    let view = Markdown::with_frontmatter(frontmatter, "");
    let schema_context = context.file_resolution_context.clone();
    // Inside a slot's evaluation the evaluating session (and its stricter
    // gate) resolves the list's slots; elsewhere the request's session.
    let session = crate::markdown::schemas::slots::session::active_session().or_else(|| context.slot_session.clone());
    let resolved = context.data.observe_schema_preparation(context, SCHEMA_READER, || {
        let schemas = DarkmatterSchemas::new(schema_context.clone());
        let schemas = match &session {
            Some(session) => schemas.with_slot_session(Arc::clone(session)),
            None => schemas,
        };
        schemas.effective_for(&view)
    });
    let (resolved, texts) = resolved.map_err(|error| ListFailure::Expression(Box::new(error)))?;
    let schema = match resolved {
        Ok(schema) => schema,
        Err(error) => {
            if let Some(failure) = slot_outcome(&error, key, session.as_deref(), context) {
                return Err(ListFailure::Expression(Box::new(failure)));
            }
            return Err(resolution_failure(error, value, key, source, &texts).into());
        }
    };
    if object_only
        && let Some(schema) = &schema
        && let Some(found) = non_object_root(schema)
    {
        let named = match value {
            Value::String(reference) => format!("`{reference}`"),
            _ => "the declaration".to_string(),
        };
        let message = format!("`{key}` must declare one object schema, but {named} resolves to {found}");
        return Err(declaration(ListReason::WrongType, message).into());
    }
    Ok(PreparedSchema { schema: schema.map(Arc::new) })
}

/// What the resolved document schema `schema` is when it is not one object
/// schema, `None` when it is. The resolved root decides, never the lowered
/// JSON alone: a root union lowers to `anyOf` with no top-level `type`, so
/// a referenced union would otherwise pass for an object. A JSON Schema
/// target has no SimplifiedSchema root and is judged by its own root
/// keywords.
fn non_object_root(schema: &EffectiveSchema) -> Option<String> {
    match &schema.simplified {
        Some(SchemaRoot::Single(_)) => None,
        Some(SchemaRoot::Union(arms)) => Some(format!("a root union of {} arms", arms.len())),
        None => json_non_object_root(&schema.json_schema, &schema.json_schema, 0),
    }
}

/// [`non_object_root`] for a JSON Schema target: the root's own keywords,
/// then each `allOf` arm and any document-local `$ref` it reaches, so a
/// union is found however indirectly the root names it. A reference that
/// leaves the document is judged when validation follows it.
fn json_non_object_root(json: &Value, document: &Value, depth: usize) -> Option<String> {
    const MAX_DEPTH: usize = 16;
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(keyword) = ["anyOf", "oneOf"].into_iter().find(|keyword| json.get(*keyword).is_some()) {
        return Some(format!("a root union (`{keyword}`)"));
    }
    match json.get("type") {
        None => {}
        Some(Value::String(kind)) if kind == "object" => {}
        Some(kind) => return Some(format!("a schema of type {kind}")),
    }
    let referenced = json
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix('#'))
        .and_then(|pointer| document.pointer(pointer));
    let arms = json.get("allOf").and_then(Value::as_array).into_iter().flatten();
    referenced.into_iter().chain(arms).find_map(|inner| json_non_object_root(inner, document, depth + 1))
}

/// The declaration failure `error` is, raised resolving `value` (the list's
/// `key`): located at the declaration the resolver refused, in a file the
/// list names when it is there (the list's reference kept as the call
/// site), else at the list's own declaration the resolver recorded.
fn resolution_failure(
    error: simplified_schema::SchemaError,
    value: &Value,
    key: &str,
    source: &ListSource,
    texts: &simplified_schema::resolve::buffers::ReadSources,
) -> ListError {
    let site = super::site::resolution_site(&error, value, &source.declaration(key), source.path(), texts);
    // A reference the resolver could not follow is unresolved where it is
    // written; anything refused inside what it reached is invalid.
    let reason = if site.reference.is_none() && value_at(value, &source.declaration(key), &site.pointer).is_some_and(Value::is_string) {
        ListReason::Unresolved
    } else {
        ListReason::Invalid
    };
    let mut failure = ListError::new(ListErrorCode::InvalidDeclaration, format!("`{key}` does not resolve: {error}"))
        .with_source(site.file)
        .at(site.pointer)
        .with_key(key.to_string())
        .with_reason(reason);
    if let Some((line, column)) = site.position {
        failure = failure.with_position(line, column);
    }
    if let Some(reference) = site.reference {
        failure = failure.with_reference(source.path().to_path_buf(), reference);
    }
    failure.with_cause(error)
}

/// The node of the declaration `value` (written at `carrier`) at `pointer`,
/// when `pointer` is at or below `carrier`.
fn value_at<'v>(value: &'v Value, carrier: &str, pointer: &str) -> Option<&'v Value> {
    value.pointer(pointer.strip_prefix(carrier)?)
}

/// The session a list read resolves its declarations' slots through when
/// its surface carried none: one for the request's own context, whose
/// configuration decides the reads, with no handler (an unapproved read is
/// refused, never asked). In a dry run it asks nothing and reads through the
/// run's shared observations, as a dry run's own session does.
fn request_slot_session(context: &ResolutionContext) -> Arc<crate::markdown::schemas::slots::SlotSession> {
    use crate::markdown::schemas::slots::{SessionMode, SlotSession};
    let mut session = SlotSession::for_context(context.data.clone(), &context.file_resolution_context);
    if let Some(passive) = &context.passive {
        session = session.with_mode(SessionMode::ReferenceCheck).with_passive_observations(passive.observations().clone());
    }
    Arc::new(session)
}

/// What a declaration's unresolved template means in its own channel: a
/// dry run's deferral when the session left it unresolved for a read it
/// may not ask for, or the gate's refusal when a slot's read was refused.
/// `None` for anything else, which is the declaration's own failure.
fn slot_outcome(
    error: &simplified_schema::SchemaError,
    key: &str,
    session: Option<&crate::markdown::schemas::slots::SlotSession>,
    context: &ResolutionContext,
) -> Option<ExpressionError> {
    use crate::markdown::compose::passive::DeferralReason;
    use simplified_schema::SchemaError;
    match error {
        SchemaError::UnresolvedSlots(_) if context.passive.is_some() => {
            let url = session.and_then(|session| session.take_unapproved_urls().into_iter().next());
            let reason = match url {
                Some(url) => DeferralReason::NetworkNeedsApproval { url },
                None => DeferralReason::ReadNeedsApproval { target: format!("a file the list's `{key}` schema slot names") },
            };
            Some(ExpressionError::Unavailable(Box::new(reason)))
        }
        SchemaError::SlotResolution(failure) => crate::markdown::schemas::slots::session::gate_refusal(&failure.error),
        _ => None,
    }
}

/// The values a template default reads: the row filled so far over the
/// caller's values.
struct RowLookup<'a> {
    caller: &'a dyn EvaluationLookup,
    isolated: &'a BTreeSet<String>,
    row: &'a Map<String, Value>,
    template_keys: &'a BTreeSet<String>,
    context: &'a ResolutionContext,
}

impl RowLookup<'_> {
    /// Whether the row owns the top-level key `root`: it authors it, or a
    /// template default fills (or will fill) it.
    fn owns(&self, root: &str) -> bool {
        self.row.contains_key(root) || self.template_keys.contains(root)
    }

    /// A document-layer read of `path` (no `fm.` prefix) whose caller answer
    /// `outer` gives when the row does not own its root.
    fn document(&self, path: &str, outer: impl FnOnce() -> Result<ResolvedBinding, ExpressionError>) -> Result<ResolvedBinding, ExpressionError> {
        let mut segments = path.split('.');
        let root = segments.next().unwrap_or(path);
        if self.owns(root) {
            let value = segments.try_fold(self.row.get(root), |current, segment| Some(current?.get(segment)));
            return Ok(ResolvedBinding::Document { value: value.flatten().cloned() });
        }
        if self.isolated.contains(root) {
            return Ok(ResolvedBinding::Document { value: None });
        }
        outer()
    }

    /// The whole document layer, for a bare `fm`.
    fn document_object(&self) -> Value {
        let mut merged = match self.caller.get("fm") {
            Some(Value::Object(values)) => values,
            _ => Map::new(),
        };
        merged.retain(|key, _| !self.isolated.contains(key) && !self.template_keys.contains(key));
        merged.extend(self.row.iter().map(|(key, value)| (key.clone(), value.clone())));
        Value::Object(merged)
    }
}

/// Runs `probe` over a row lookup for `row` beneath `caller`, with no
/// isolated or template keys, for the lookup parity inventory.
#[cfg(test)]
pub(crate) fn with_row_lookup_for_tests<R>(
    caller: &dyn EvaluationLookup,
    row: &Map<String, Value>,
    context: &ResolutionContext,
    probe: impl FnOnce(&dyn EvaluationLookup) -> R,
) -> R {
    let none = BTreeSet::new();
    probe(&RowLookup { caller, isolated: &none, row, template_keys: &none, context })
}

impl EvaluationLookup for RowLookup<'_> {
    fn get(&self, path: &str) -> Option<Value> {
        self.resolve(path).ok().and_then(ResolvedBinding::into_value)
    }

    fn resolve(&self, path: &str) -> Result<ResolvedBinding, ExpressionError> {
        match fm_namespace_path(path) {
            Some(FmPath::Member(rest)) => return self.document(rest, || self.caller.resolve(path)),
            Some(FmPath::Whole) => return Ok(ResolvedBinding::Document { value: Some(self.document_object()) }),
            None => {}
        }
        let root = path.split('.').next().unwrap_or(path);
        if is_reserved_namespace(root) {
            return self.caller.resolve(path);
        }
        // A host global or a lexical local outranks every document field.
        match self.caller.resolve(path)? {
            ResolvedBinding::Document { value } => self.document(path, || Ok(ResolvedBinding::Document { value })),
            other => Ok(other),
        }
    }

    fn format_resolved(&self, path: &str, value: &Value) -> String {
        self.caller.format_resolved(path, value)
    }

    fn resolution_context(&self) -> Option<ResolutionContext> {
        Some(self.context.clone())
    }

    fn resolution_context_ref(&self) -> Option<&ResolutionContext> {
        Some(self.context)
    }

    fn is_valid_context_variable(&self, name: &str) -> bool {
        self.caller.is_valid_context_variable(name)
    }

    fn context_variable_names(&self) -> &[&'static str] {
        self.caller.context_variable_names()
    }

    fn begin_expression_scope(&self) {
        self.caller.begin_expression_scope();
    }

    fn iteration_budget(&self) -> Option<&crate::markdown::compose::expression::iteration::IterationBudget> {
        Some(&self.context.iteration)
    }

    fn lexical_scope(&self) -> Option<&Arc<LexicalScope>> {
        self.caller.lexical_scope()
    }

    /// A row field, and a key the row hides, is bound to no file of the
    /// caller's; every other read takes the caller's.
    fn file_bindings(&self, path: &str) -> crate::markdown::compose::FileValueBindings {
        use crate::markdown::compose::value_origin::ValuePathSegment;
        let member = match fm_namespace_path(path) {
            Some(FmPath::Member(rest)) => rest,
            Some(FmPath::Whole) => {
                let mut files = self.caller.file_bindings(path);
                for key in self.row.keys().chain(self.isolated.iter()).chain(self.template_keys.iter()) {
                    files.remove_subtree(&[ValuePathSegment::Key(key.clone())]);
                }
                return files;
            }
            None => path,
        };
        let root = member.split('.').next().unwrap_or(member);
        let hidden = self.row.contains_key(root) || self.isolated.contains(root) || self.template_keys.contains(root);
        if hidden && !is_reserved_namespace(root) {
            return Default::default();
        }
        self.caller.file_bindings(path)
    }
}

