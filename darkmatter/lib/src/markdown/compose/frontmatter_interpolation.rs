//! Frontmatter interpolation engine.
//!
//! Resolves `{{ variable }}` expressions inside frontmatter values. Lookups
//! read non-templated (seed) frontmatter values, the reserved `fm` / `fm.*`
//! namespace (the incrementally-resolved frontmatter object), `ctx.*`, and
//! `env.*`. When a [`ResolutionContext`] is attached, the read-side functions
//! (`file_exists`, `frontmatter`, `absolute`, `relative`, …) resolve their path
//! arguments here too — the same capability every other expression surface has.
//!
//! ## Incremental Seed Semantics
//!
//! Top-level frontmatter entries are partitioned into:
//! - **Seed** values: contain no authored `{{ }}` expression. A data value
//!   (see [`value_origin`](super::value_origin)) is always a seed, even when
//!   it contains `{{`.
//! - **Templated** values: contain at least one authored `{{ }}` expression
//! - **Shell-pending** values: top-level strings whose authored value is a
//!   whole-value `$( … )` awaiting frontmatter shell expansion
//!
//! Templated keys are resolved in dependency order: a key is only processed
//! once all other templated keys it references have been resolved. After
//! each key is resolved its value is added to the seed map so that
//! subsequent keys can reference it. This allows a frontmatter variable
//! like `area` to be defined as `{{ctx.current_package_area}}` and then
//! referenced by `success.stderr` as `{{area}}`.
//!
//! When `defer_shell_pending` is enabled, templated keys whose references
//! include shell-pending keys are deferred — they remain unresolved so the
//! caller can run frontmatter shell expansion and then run
//! [`FrontmatterPass::Deferred`] over exactly those keys. Every authored string
//! is scanned once; its result, like shell output, is data.

use super::context::catalog::CONTEXT_VARIABLE_DESCRIPTORS;
use super::expression::{
    EvaluationLookup, Expr, ExpressionError, ExpressionFinder, HostGlobals, ResolutionContext,
    ResolvedBinding, fm_namespace, parse,
};
use super::interpolation::{
    BeforeEval, Evaluator, ExpressionFailurePolicy, LocatedInterpolationError, convert_literals,
    ScanMode,
};
use super::interpolation::rewrite::{interpolate_value_traced, reborrow};
use super::expression::absence::MissingRoot;
use super::member_sites::{MemberCandidates, MemberFrame};
use super::{ComposeContext, ComposeWarning, SharedFrontmatter};
use super::value_origin::{DataPaths, ExpressionOrigin, FrontmatterProvenance};
use crate::markdown::frontmatter::Frontmatter;
use crate::markdown::literal_token::{self, TokenError};
use crate::markdown::types::{AuthoredSpan, MarkdownError, SourceRef};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Returns `true` if the JSON value tree contains any `{{ }}` interpolation expressions.
pub(crate) fn contains_interpolation(value: &Value) -> bool {
    match value {
        Value::String(s) => !ExpressionFinder::find_all_plain(s).is_empty(),
        Value::Array(arr) => arr.iter().any(contains_interpolation),
        Value::Object(obj) => obj.values().any(contains_interpolation),
        _ => false,
    }
}

/// Lookup state for frontmatter interpolation.
///
/// Resolves the reserved `fm` namespace (the incrementally-resolved seed map),
/// the non-templated (seed) top-level frontmatter values, and `ctx.*` / `env.*`
/// from the runtime context. An optional [`ResolutionContext`] enables the
/// read-side expression functions (`file_exists`, `frontmatter`, …) during
/// frontmatter interpolation; it is `None` for context-free callers.
pub(crate) struct FrontmatterSeedState {
    declared_properties: HashSet<String>,
    /// Read through its shared base and private overlay; resolved keys are
    /// written to the overlay, so the base is never copied.
    data: SharedFrontmatter,
    context: ComposeContext,
    resolution_context: Option<ResolutionContext>,
    name_coercion_keys: Vec<String>,
    /// The lazy `current` root and its per-expression memo.
    current: super::context::CurrentScope,
}

impl FrontmatterSeedState {
    pub(crate) fn new(data: impl Into<SharedFrontmatter>, context: ComposeContext) -> Self {
        let data = data.into();
        Self {
            declared_properties: data.keys().cloned().collect(),
            data,
            context,
            resolution_context: None,
            name_coercion_keys: Vec::new(),
            current: super::context::CurrentScope::default(),
        }
    }

    fn with_document_properties(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.declared_properties.extend(names);
        self
    }

    /// Sets the request's refresh authority for the lazy `current` root. The
    /// default holds no capability, so every `current.<key>` read fails closed.
    #[must_use]
    pub(crate) fn with_current_authority(
        mut self,
        authority: super::context::CurrentAuthority,
    ) -> Self {
        self.current = super::context::CurrentScope::new(authority);
        self
    }

    /// Attaches a [`ResolutionContext`] so the read-side expression functions
    /// (`file_exists`, `frontmatter`, `absolute`, `relative`, …) can evaluate
    /// during frontmatter interpolation. Passing `None` leaves the state
    /// context-free (read-side functions remain disabled).
    #[must_use]
    pub(crate) fn with_resolution_context(
        mut self,
        resolution_context: Option<ResolutionContext>,
    ) -> Self {
        self.resolution_context = resolution_context;
        self
    }

    /// Sets the frontmatter keys whose object values render their `name` field
    /// when interpolated in inline string context. Empty by default; only the
    /// inline `get_string` path consults it.
    #[must_use]
    pub(crate) fn with_name_coercion_keys(mut self, keys: Vec<String>) -> Self {
        self.name_coercion_keys = keys;
        self
    }
}

impl FrontmatterSeedState {
    fn host_globals(&self) -> Option<&super::expression::HostGlobals> {
        self.resolution_context.as_ref()?.host_globals.as_ref()
    }

    /// The host global `path` reads, when its root is one.
    fn host_global(&self, path: &str) -> Option<Result<ResolvedBinding, ExpressionError>> {
        let globals = self.host_globals()?;
        let root = path.split('.').next().unwrap_or(path);
        if globals.prefers_document(root) && self.declared_properties.contains(root) { return None; }
        globals.resolve(path)
    }
}

impl EvaluationLookup for FrontmatterSeedState {
    fn get(&self, path: &str) -> Option<Value> {
        // `local` is bound only by a lexical scope, which wraps this lookup;
        // seen here it has no bindings and never reads a data key.
        if super::expression::is_local_path(path) {
            return None;
        }
        // The reserved lazy root, intercepted before every other surface so no
        // frontmatter key can shadow `current`.
        if let Some(resolved) = self.current.resolve(path, &self.context) {
            return resolved.ok().flatten();
        }

        // Reserved `fm` namespace, intercepted before key/ctx/env lookup.
        if fm_namespace::is_fm_namespace(path) {
            return fm_namespace::resolve_fm_namespace_in_map(path, &self.data);
        }

        // The `ctx` and `env` namespaces, their exact roots included, so a
        // frontmatter key of either name is reachable only as `fm.<name>`.
        if let Some(ctx_key) = path.strip_prefix("ctx.") {
            return self.context.get_effective(ctx_key);
        }
        if path == "ctx" {
            return Some(Value::Object(self.context.values().clone()));
        }
        if let Some(env_key) = path.strip_prefix("env.") {
            return self
                .context
                .env()
                .get(env_key)
                .map(|v| Value::String(v.clone()));
        }
        if path == "env" {
            return Some(self.context.env_value());
        }

        // A declared host global, ahead of any same-named frontmatter key.
        if let Some(global) = self.host_global(path) {
            return global.ok().and_then(ResolvedBinding::into_value);
        }

        // Dotted nested path in seed data
        if let Some(dot_pos) = path.find('.') {
            let root = &path[..dot_pos];
            let rest = &path[dot_pos + 1..];
            let root_val = self.data.get(root)?;
            return get_nested(root_val, rest);
        }

        // Simple key in seed data
        self.data.get(path).cloned()
    }

    fn resolve(&self, path: &str) -> Result<ResolvedBinding, ExpressionError> {
        let value = if let Some(resolved) = self.current.resolve(path, &self.context) {
            resolved?
        } else if let Some(global) = self.host_global(path) {
            return global;
        } else {
            match path.strip_prefix("ctx.") {
                Some(ctx_key) => self
                    .context
                    .classify_ctx_key(ctx_key)
                    .into_checked(|| self.context.get_effective(ctx_key))?,
                None => self.get(path),
            }
        };
        Ok(ResolvedBinding::classify(path, value))
    }

    fn format_resolved(&self, path: &str, value: &Value) -> String {
        super::context::effective_state::coerce_named_object(path, value, &self.name_coercion_keys)
            .unwrap_or_else(|| super::expression::default_format(value))
    }

    fn binding_view(&self) -> Option<&super::expression::BindingView> {
        self.host_globals().map(super::expression::HostGlobals::view)
    }

    fn resolution_context(&self) -> Option<ResolutionContext> {
        self.resolution_context.clone()
    }

    fn resolution_context_ref(&self) -> Option<&ResolutionContext> {
        // Borrowed path (Finding 12): the fixpoint reuses one state across every
        // key, so returning a borrow keeps each read-side function call from
        // deep-cloning the context.
        self.resolution_context.as_ref()
    }

    /// Mirrors `EffectiveState`'s catalog-aware validation so frontmatter
    /// interpolation does not flag valid `ctx.*` references as unknown. Without
    /// this override the trait default (`false`) marks *every* `ctx.*` reference
    /// in frontmatter as unknown, and the catalog-backed suggester then suggests
    /// the same name back ("unknown context variable 'ctx.area' — did you mean:
    /// area"). The body path already validates against the catalog via
    /// `EffectiveState`, so the bug surfaced only on frontmatter keys.
    fn is_valid_context_variable(&self, name: &str) -> bool {
        if CONTEXT_VARIABLE_DESCRIPTORS.iter().any(|d| d.name == name) {
            return true;
        }
        self.context.get_effective(name).is_some()
    }

    fn context_variable_names(&self) -> &[&'static str] {
        use std::sync::LazyLock;
        static NAMES: LazyLock<Vec<&'static str>> =
            LazyLock::new(|| CONTEXT_VARIABLE_DESCRIPTORS.iter().map(|d| d.name).collect());
        NAMES.as_slice()
    }

    /// A key this pass rewrote answers with the files its new value bound
    /// (none for new text); any other with the document's.
    fn file_bindings(&self, path: &str) -> crate::markdown::compose::FileValueBindings {
        use super::expression::{FmPath, document_file_bindings, fm_namespace_path};
        let member = match fm_namespace_path(path) {
            Some(FmPath::Member(member)) => member,
            Some(FmPath::Whole) => "",
            None => path,
        };
        let root = member.split('.').next().unwrap_or(member);
        let rewritten = self.data.owned().any(|(key, _)| key == root);
        if rewritten {
            return document_file_bindings(self.data.bindings(), path);
        }
        let mut files = self
            .resolution_context
            .as_ref()
            .map(|context| context.file_values.clone())
            .unwrap_or_default();
        if member.is_empty() {
            // A whole `fm` read: the rewritten keys' files replace the document's.
            for (key, _) in self.data.owned() {
                let at = [ValuePathSegment::Key(key.clone())];
                files.replace(&at, self.data.bindings().select(&at));
            }
        }
        document_file_bindings(&files, path)
    }

    fn begin_expression_scope(&self) {
        self.current.begin_expression_scope();
    }
}

/// Walks a dotted path through a JSON value.
fn get_nested(value: &Value, path: &str) -> Option<Value> {
    let mut current = value;
    for segment in path.split('.') {
        match current {
            Value::Object(map) => {
                current = map.get(segment)?;
            }
            _ => return None,
        }
    }
    Some(current.clone())
}

/// Where one frontmatter value sits, and which of its leaves are data.
struct LeafScope<'a, 'g> {
    /// Segments from the frontmatter root to the value.
    segments: Vec<ValuePathSegment>,
    /// Display path (`key`, `key.child`, `key[0]`) for warning scopes.
    display: String,
    data: &'a DataPaths,
    /// Authored strings this rewrite scanned. Their results are data.
    scanned: Vec<Vec<ValuePathSegment>>,
    /// The origin of a top-level key's value when it is wholly one
    /// `{{ expr }}` that evaluated.
    origin: Option<ExpressionOrigin>,
    /// Checked before each expression, given its warnings as the pass
    /// reports them (scoped to their leaf and key).
    before_eval: BeforeEval<'g>,
    /// The files bound to the rewritten leaves, keyed from the frontmatter
    /// root: a whole-value expression keeps what it copied; mixed text
    /// builds new text, bound to nothing.
    files: crate::markdown::compose::FileValueBindings,
}

/// The top-level key a leaf's `segments` start with.
fn scope_key(segments: &[ValuePathSegment]) -> &str {
    match segments.first() {
        Some(ValuePathSegment::Key(key)) => key,
        _ => "",
    }
}

/// Recursively rewrites interpolation expressions in a JSON value tree.
///
/// Each authored string is scanned once, for `{{ … }}` expressions and
/// `{{{ … }}}` literals together, and recorded in `scope.scanned` so its
/// result is data from then on. A data leaf is returned unchanged. Each
/// string is a separately scanned text, so its expression-failure warnings
/// are scoped to it. A failure records where below this value its expression
/// sits.
fn rewrite_value<L: EvaluationLookup>(
    value: &Value,
    evaluator: &Evaluator<L>,
    policy: ExpressionFailurePolicy,
    scope: &mut LeafScope<'_, '_>,
) -> Result<(Value, usize, Vec<ComposeWarning>), LocatedFrontmatterError> {
    if scope.data.is_data(&scope.segments) {
        return Ok((value.clone(), 0, vec![]));
    }
    match value {
        Value::String(s) => {
            if !s.contains("{{") {
                return Ok((value.clone(), 0, vec![]));
            }
            // A whole-value `{{ expr }}` is executable state, not text: it is
            // parsed and evaluated directly (preserving its typed result), and
            // a parse/eval failure is always fatal. Mixed text rewrites as a
            // string under `policy`. See [`interpolate_value_located`].
            let display = scope.display.clone();
            let key = scope_key(&scope.segments);
            let present = |warning: ComposeWarning| {
                let mut warning = warning.in_scope(&display);
                warning.message = format!("key '{key}': {}", warning.message);
                warning
            };
            evaluator.set_member_leaf(super::call_precheck::path_label(&scope.segments));
            let mut scoped = reborrow(&mut scope.before_eval).map(|check| {
                move |new: &[ComposeWarning]| check(&new.iter().cloned().map(present).collect::<Vec<_>>())
            });
            let item_scopes = collection_item_scopes(s);
            let outside_item_scope = |span: Range<usize>, expression: Option<&str>| {
                !reads_item_binding(&item_scopes, &span, expression)
            };
            let (value, count, warnings, trace) = interpolate_value_traced(
                s,
                evaluator,
                policy,
                "frontmatter-interpolation",
                scoped.as_mut().map(|check| check as &mut dyn FnMut(&[ComposeWarning]) -> Result<(), MarkdownError>),
                (!item_scopes.is_empty()).then_some(&outside_item_scope as &dyn Fn(Range<usize>, Option<&str>) -> bool),
            )
            .map_err(|failure| {
                let mut failure = LocatedFrontmatterError::in_string(s, failure);
                failure.warnings =
                    failure.warnings.drain(..).map(|warning| warning.in_scope(&scope.display)).collect();
                failure
            })?;
            let warnings =
                warnings.into_iter().map(|warning| warning.in_scope(&scope.display)).collect();
            if let Some(trace) = &trace
                && !trace.files.is_empty()
            {
                scope.files.replace(&scope.segments, trace.files.clone());
            }
            if scope.segments.len() == 1 {
                scope.origin =
                    trace.map(|trace| ExpressionOrigin { scanned: s.clone(), span: trace.span, load: trace.load });
            }
            scope.scanned.push(scope.segments.clone());
            Ok((value, count, warnings))
        }
        Value::Array(arr) => {
            let mut new_arr = Vec::with_capacity(arr.len());
            let mut total_count = 0;
            let mut all_warnings = Vec::new();
            for (index, item) in arr.iter().enumerate() {
                let child = format!("{}[{index}]", scope.display);
                let display = std::mem::replace(&mut scope.display, child);
                scope.segments.push(ValuePathSegment::Index(index));
                let outcome = rewrite_value(item, evaluator, policy, scope);
                scope.segments.pop();
                scope.display = display;
                let (new_val, count, warnings) = outcome.map_err(|failure| {
                    failure.within(ValuePathSegment::Index(index)).after(std::mem::take(&mut all_warnings))
                })?;
                new_arr.push(new_val);
                total_count += count;
                all_warnings.extend(warnings);
            }
            Ok((Value::Array(new_arr), total_count, all_warnings))
        }
        Value::Object(obj) => {
            let mut new_obj = serde_json::Map::with_capacity(obj.len());
            let mut total_count = 0;
            let mut all_warnings = Vec::new();
            for (key, val) in obj {
                let child = format!("{}.{key}", scope.display);
                let display = std::mem::replace(&mut scope.display, child);
                scope.segments.push(ValuePathSegment::Key(key.clone()));
                let outcome = rewrite_value(val, evaluator, policy, scope);
                scope.segments.pop();
                scope.display = display;
                let (new_val, count, warnings) = outcome.map_err(|failure| {
                    failure.within(ValuePathSegment::Key(key.clone())).after(std::mem::take(&mut all_warnings))
                })?;
                new_obj.insert(key.clone(), new_val);
                total_count += count;
                all_warnings.extend(warnings);
            }
            Ok((Value::Object(new_obj), total_count, all_warnings))
        }
        // Number, Bool, Null — pass through
        other => Ok((other.clone(), 0, vec![])),
    }
}

/// The body of each `::map`/`::filter` region in `text`, with every name the
/// region (or one enclosing it) binds for its items: the positional
/// callback's pattern, or the default `i`.
///
/// A frontmatter value holding such a region (an inline `prompt:`) is a
/// template whose regions only body composition expands, item by item. Its
/// frontmatter interpolation has no item to bind, so an expression there
/// that reads an item name is the collection's, left as written, never an
/// undeclared document property read as `null`.
fn collection_item_scopes(text: &str) -> Vec<(Range<usize>, Vec<String>)> {
    use super::collection_blocks::{CollectionRegion, scan_collection_regions_lenient};
    use super::expression::parse_callback_spanned;

    fn walk(regions: &[CollectionRegion], enclosing: &[String], scopes: &mut Vec<(Range<usize>, Vec<String>)>) {
        for region in regions {
            let mut names = enclosing.to_vec();
            match region.header.callback.as_ref().map(|callback| parse_callback_spanned(callback.text.trim())) {
                Some(Ok(callback)) => names.extend(callback.pattern.erase().names().map(str::to_string)),
                Some(Err(_)) => {}
                None => names.push("i".to_string()),
            }
            walk(&region.children, &names, scopes);
            scopes.push((region.body_span.clone(), names));
        }
    }

    if !text.contains("::map") && !text.contains("::filter") {
        return Vec::new();
    }
    let mut scopes = Vec::new();
    walk(&scan_collection_regions_lenient(text).regions, &[], &mut scopes);
    scopes
}

/// Whether the `{{ … }}` at `span`, whose source is `expression`, sits in a
/// body of `scopes` and reads one of the names bound there.
fn reads_item_binding(scopes: &[(Range<usize>, Vec<String>)], span: &Range<usize>, expression: Option<&str>) -> bool {
    use super::expression::static_access_reads;
    let Some(expression) = expression else { return false };
    let names: Vec<&String> = scopes
        .iter()
        .filter(|(body, _)| body.start <= span.start && span.end <= body.end)
        .flat_map(|(_, names)| names)
        .collect();
    !names.is_empty()
        && parse(expression.trim())
            .is_ok_and(|parsed| static_access_reads(&parsed).iter().any(|read| names.iter().any(|name| *name == read.root())))
}

/// Replaces each authored whole-leaf literal token below `segments` with the
/// string it holds and records the leaf's path, so the decoded text is data.
///
/// A malformed token, or one that is not the whole leaf, fails under every
/// policy, best-effort included: it never falls back to expression parsing.
/// The failure's path is relative to the top-level key, which the caller adds.
fn decode_authored_tokens(
    value: &mut Value,
    segments: &mut Vec<ValuePathSegment>,
    data: &DataPaths,
    decoded: &mut Vec<Vec<ValuePathSegment>>,
) -> Result<(), LocatedFrontmatterError> {
    if data.is_data(segments) {
        return Ok(());
    }
    match value {
        Value::String(s) => {
            let Some((span, whole)) = literal_token::first_token(s) else {
                return Ok(());
            };
            let outcome = if whole { literal_token::decode(s) } else { Err(TokenError::Embedded) };
            match outcome {
                Ok(text) => {
                    *s = text;
                    decoded.push(segments.clone());
                }
                Err(cause) => {
                    return Err(LocatedFrontmatterError {
                        error: Box::new(MarkdownError::Interpolation {
                            key: None,
                            expression: s[span.clone()].to_string(),
                            source: Box::new(SourceRef::Effective {
                                rendered: s[span.clone()].to_string(),
                                origin_key: None,
                            }),
                            cause: Box::new(ExpressionError::MalformedLiteralToken(cause)),
                        }),
                        location: Some(FrontmatterExpressionLocation {
                            path: segments[1..].to_vec(),
                            scanned: s.clone(),
                            span,
                        }),
                        warnings: Vec::new(),
                    });
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                segments.push(ValuePathSegment::Index(index));
                let outcome = decode_authored_tokens(item, segments, data, decoded);
                segments.pop();
                outcome?;
            }
        }
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                segments.push(ValuePathSegment::Key(key.clone()));
                let outcome = decode_authored_tokens(item, segments, data, decoded);
                segments.pop();
                outcome?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Converts the `{{{ … }}}` literals in every authored string of `value` to
/// `{{ … }}`, recording each converted leaf so its result stays data.
fn convert_authored_literals(
    value: &mut Value,
    segments: &mut Vec<ValuePathSegment>,
    data: &DataPaths,
    converted: &mut Vec<Vec<ValuePathSegment>>,
) {
    if data.is_data(segments) {
        return;
    }
    match value {
        Value::String(s) if s.contains("{{{") => {
            *s = convert_literals(s, ScanMode::Plain);
            converted.push(segments.clone());
        }
        Value::Array(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                segments.push(ValuePathSegment::Index(index));
                convert_authored_literals(item, segments, data, converted);
                segments.pop();
            }
        }
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                segments.push(ValuePathSegment::Key(key.clone()));
                convert_authored_literals(item, segments, data, converted);
                segments.pop();
            }
        }
        _ => {}
    }
}

/// A frontmatter interpolation failure, plus where its expression sits in the
/// frontmatter when that is known.
#[derive(Debug)]
pub(crate) struct LocatedFrontmatterError {
    /// Boxed so the pair stays within clippy's `result_large_err` budget.
    pub error: Box<MarkdownError>,
    /// `None` for a failure that is not about one expression (a rejected
    /// dependency) or whose expression a rescan found in replacement output.
    pub location: Option<FrontmatterExpressionLocation>,
    /// The warnings the pass had reported before it failed, as the pass's
    /// report would carry them; the caller adds them to the failing
    /// document's report. Empty for a policy stop, which carries its own.
    pub warnings: Vec<ComposeWarning>,
}

/// The string value holding a failing `{{ … }}`, and the construct's span in
/// it.
#[derive(Debug, Clone)]
pub(crate) struct FrontmatterExpressionLocation {
    /// Keys and indices from the frontmatter root down to the string.
    pub path: Vec<ValuePathSegment>,
    /// The string as it was scanned, which the authored scalar must still
    /// decode to for the span to project.
    pub scanned: String,
    /// Byte span of the `{{ … }}` in `scanned`.
    pub span: Range<usize>,
}

pub(crate) use super::value_origin::ValuePathSegment;

impl From<MarkdownError> for LocatedFrontmatterError {
    fn from(error: MarkdownError) -> Self {
        Self {
            error: Box::new(error),
            location: None,
            warnings: Vec::new(),
        }
    }
}

impl LocatedFrontmatterError {
    fn in_string(scanned: &str, failure: LocatedInterpolationError) -> Self {
        Self {
            error: failure.error,
            location: failure.span.map(|span| FrontmatterExpressionLocation {
                path: Vec::new(),
                scanned: scanned.to_string(),
                span,
            }),
            warnings: failure.warnings,
        }
    }

    /// This failure, after `earlier` were reported by the same pass (see
    /// [`LocatedInterpolationError::after`]).
    fn after(mut self, mut earlier: Vec<ComposeWarning>) -> Self {
        if self.error.blocked_diagnostics().is_none() {
            earlier.append(&mut self.warnings);
            self.warnings = earlier;
        }
        self
    }

    fn within(mut self, segment: ValuePathSegment) -> Self {
        if let Some(location) = &mut self.location {
            location.path.insert(0, segment);
        }
        self
    }

    /// The error, anchored to its expression's authored span in `context`'s
    /// loaded text when the frontmatter there still authors the scanned
    /// string.
    pub(crate) fn into_anchored(
        self,
        context: Option<biscuit_terminal::errors::SourceContext>,
    ) -> MarkdownError {
        let error = *self.error;
        let Some(context) = context else {
            return error;
        };
        match self
            .location
            .and_then(|location| location.project(&context.content))
            .and_then(|range| AuthoredSpan::locate(&context.content, range))
        {
            Some(span) => error.with_authored_span(context, span),
            None => error,
        }
    }
}

impl FrontmatterExpressionLocation {
    /// The `{{ … }}`'s byte range in `loaded`, projected through the quoting,
    /// escaping, line folding, and indentation of the YAML scalar that authors
    /// it (plain, quoted, literal `|`, or folded `>`, on one line or several,
    /// with or without a tag or anchor). A value authored as an alias projects
    /// into the scalar that defines its anchor.
    ///
    /// An alias whose defining scalar cannot be proven (a redefined anchor, the
    /// anchor's name repeated in a comment or string) yields the alias token's
    /// own range: the value is certainly referenced there, so the error keeps a
    /// line and column without guessing between definitions.
    ///
    /// `None` when the path does not lead to a scalar that decodes to exactly
    /// [`scanned`](Self::scanned) and is no alias: the value changed after
    /// loading (a schema coercion, a shell expansion) or is authored in a form
    /// the shared decoder does not model (a plain flow-collection member).
    pub(crate) fn project(&self, loaded: &str) -> Option<Range<usize>> {
        let block = crate::markdown::extract_frontmatter_block(loaded).ok()??;
        // The frontmatter parser reads the YAML lines joined without the last
        // line's terminator, so a clipped or kept block scalar ending the
        // frontmatter has no final newline there; decode the same extent.
        let end = block.yaml_span.end;
        let end = end
            - [&b"\r\n"[..], b"\n", b"\r"]
                .into_iter()
                .find(|terminator| loaded.as_bytes()[..end].ends_with(terminator))
                .map_or(0, <[u8]>::len);
        self.project_in(loaded, block.yaml, block.yaml_span.start, end)
    }

    /// [`Self::project`] for a YAML mapping `yaml` at byte `start` of
    /// `loaded`, whose scalars are read up to byte `end`.
    fn project_in(&self, loaded: &str, yaml: &str, start: usize, end: usize) -> Option<Range<usize>> {
        use simplified_schema::SchemaValueKind;
        use simplified_schema::decode_scalar_node;
        use simplified_schema::simplified::yaml_scalar::alias_token;

        let root = simplified_schema::simplified::locate_frontmatter_value(yaml, start)?;
        let mut node = &root;
        // The column of the key or `-` holding the node, which fixes a block
        // scalar's explicit indentation and a plain scalar's continuations.
        let mut parent_indent = 0;
        for segment in &self.path {
            node = match (segment, &node.kind) {
                (ValuePathSegment::Key(key), SchemaValueKind::Mapping(entries)) => {
                    let entry = entries.iter().find(|entry| entry.key == *key)?;
                    parent_indent = column_of(loaded, entry.key_span.start);
                    &entry.value
                }
                (ValuePathSegment::Index(index), SchemaValueKind::Sequence(items)) => {
                    parent_indent = column_of(loaded, node.span.start);
                    items.get(*index)?
                }
                _ => return None,
            };
        }
        if !matches!(node.kind, SchemaValueKind::Scalar) {
            return None;
        }
        let yaml = &loaded[..end];
        match decode_scalar_node(yaml, node.span.start, parent_indent)
            .filter(|(scalar, _)| scalar.decoded() == self.scanned)
        {
            Some((scalar, _)) => scalar.project(self.span.clone()),
            None => alias_token(yaml, node.span.start),
        }
    }
}

/// The byte range in `loaded` of `span` in the frontmatter string leaf at
/// `path`, which must still decode to `scanned`
/// ([`FrontmatterExpressionLocation::project`]).
pub(crate) fn locate_frontmatter_span(
    loaded: &str,
    path: Vec<ValuePathSegment>,
    scanned: &str,
    span: Range<usize>,
) -> Option<Range<usize>> {
    FrontmatterExpressionLocation { path, scanned: scanned.to_string(), span }.project(loaded)
}

/// [`locate_frontmatter_span`] in a whole YAML document.
pub(crate) fn locate_yaml_span(
    loaded: &str,
    path: Vec<ValuePathSegment>,
    scanned: &str,
    span: Range<usize>,
) -> Option<Range<usize>> {
    let start = ["---\n", "---\r\n"].into_iter().find(|marker| loaded.starts_with(marker)).map_or(0, str::len);
    FrontmatterExpressionLocation { path, scanned: scanned.to_string(), span }
        .project_in(loaded, &loaded[start..], start, loaded.len())
}

/// The character column of byte `offset` on its line of `text`.
fn column_of(text: &str, offset: usize) -> usize {
    let line_start = text[..offset].rfind(['\n', '\r']).map_or(0, |index| index + 1);
    text[line_start..offset].chars().count()
}

/// Attaches the receiving frontmatter `key` to a whole-value interpolation
/// failure so the rendered error names the offending property as structured
/// scope rather than as a prose prefix. Non-`Interpolation` errors pass through
/// untouched.
fn key_scoped_error(key: &str, err: MarkdownError) -> MarkdownError {
    match err {
        MarkdownError::Interpolation {
            expression,
            source,
            cause,
            ..
        } => MarkdownError::Interpolation {
            key: Some(key.to_string()),
            expression,
            // Record the origin key on the late-binding fallback; the on-disk
            // excerpt (when available) is layered on at the pipeline boundary.
            source: match *source {
                SourceRef::Effective { rendered, .. } => Box::new(SourceRef::Effective {
                    rendered,
                    origin_key: Some(key.to_string()),
                }),
                on_disk => Box::new(on_disk),
            },
            cause,
        },
        other => other,
    }
}

/// [`key_scoped_error`] for a located failure in the value of top-level `key`.
fn key_scoped_failure(key: &str, failure: LocatedFrontmatterError) -> LocatedFrontmatterError {
    let LocatedFrontmatterError { error, location, warnings } =
        failure.within(ValuePathSegment::Key(key.to_string()));
    LocatedFrontmatterError {
        error: Box::new(key_scoped_error(key, *error)),
        location,
        warnings,
    }
}

/// Result of frontmatter interpolation.
#[derive(Debug)]
pub(crate) struct FrontmatterInterpolationReport {
    /// Number of expressions successfully replaced.
    pub replacements: usize,
    /// Warnings generated during rewrite.
    pub warnings: Vec<ComposeWarning>,
    /// Best-effort only: the first key error that was a missing runtime
    /// context capture. The compose pass raises the same error for that key.
    pub missing_runtime_context: Option<MarkdownError>,
    /// Undeclared-property reads, each with the top-level key whose value read it.
    /// Candidates only: this pass may run before the final state and schema
    /// exist. Best-effort (discovery) runs record none.
    pub missing_roots: Vec<(String, MissingRoot)>,
    /// Templated keys left unscanned because they read a shell-pending value.
    /// [`FrontmatterPass::Deferred`] scans exactly these after shell expansion.
    pub deferred_keys: Vec<String>,
    /// Templated keys a pass 1 without shell deferral resolved against the
    /// unexpanded text of a whole-value `$( … )` key, directly or through
    /// another templated key. Their value is provisional: a pass that runs
    /// shell expansion resolves them again from the command's output.
    pub provisional_keys: HashSet<String>,
    /// The keys this pass rewrote, and the files bound to their new values,
    /// keyed from the frontmatter root. A rewritten key's earlier bindings
    /// are replaced by these, even where none is listed.
    pub rewritten_files: Vec<(String, crate::markdown::compose::FileValueBindings)>,
}

/// Which frontmatter keys one interpolation pass scans.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FrontmatterPass<'a> {
    /// Pass 1: every authored key. With `defer_shell_pending`, a templated key
    /// that reads a whole-value `$( … )` key (directly or through another
    /// templated key) is left for pass 2.
    First { defer_shell_pending: bool },
    /// Pass 2: only the keys pass 1 deferred, scanned once from their authored
    /// text. Everything else, shell output included, is a seed value.
    Deferred(&'a [String]),
}

/// Interpolates templated frontmatter values using seed values.
///
/// A **templated** key holds at least one authored `{{ }}` expression; every
/// other key is a **seed**. Templated keys are resolved in dependency order: a
/// key is only processed once all other templated keys it references have been
/// resolved. After each key is resolved its value is added to the seed map so
/// that later keys can reference it.
///
/// Each authored string is scanned exactly once, for expressions and
/// `{{{ … }}}` literals together, and its result is recorded as data in
/// `provenance`. A data leaf is never scanned, so a seed may contain `{{`.
///
/// `exclude_keys` names top-level keys deferred from every compose-time
/// resolution pass (DM1); `$schema` is always excluded, because its slots are
/// the slot resolver's to evaluate. An excluded key is neither classified as seed nor
/// templated — its value survives raw and is invisible to other keys'
/// resolution. A non-excluded templated key that references an excluded key
/// is rejected during dependency analysis (DM1a), except through a bare read
/// of a host global the resolution context declares under the same name.
///
/// `resolution_context` enables the read-side expression functions
/// (`file_exists`, `frontmatter`, `absolute`, `relative`, …) during both
/// interpolation passes. Pass `None` for context-free callers (e.g. tests).
///
/// A whole-value expression that cannot be parsed or evaluated is always
/// fatal; mixed text follows `policy`, which a full-document pass sets to
/// [`ExpressionFailurePolicy::Strict`].
///
/// A failure reports where its `{{ … }}` sits in the frontmatter, so the
/// compose pipeline can anchor it to its authored span
/// ([`LocatedFrontmatterError::into_anchored`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn interpolate_frontmatter_located(
    frontmatter: &mut Frontmatter,
    provenance: &mut FrontmatterProvenance,
    context: &ComposeContext,
    policy: ExpressionFailurePolicy,
    pass: FrontmatterPass<'_>,
    resolution_context: Option<ResolutionContext>,
    exclude_keys: &HashSet<String>,
    name_coercion_keys: &[String],
    before_eval: BeforeEval<'_>,
    members: Option<std::sync::Arc<MemberCandidates>>,
    document_files: Option<&super::document_files::DocumentFiles<'_>>,
) -> Result<FrontmatterInterpolationReport, LocatedFrontmatterError> {
    interpolate_frontmatter_impl(
        frontmatter,
        provenance,
        context,
        policy,
        pass,
        resolution_context,
        false,
        exclude_keys,
        name_coercion_keys,
        before_eval,
        members,
        document_files,
    )
}

/// [`interpolate_frontmatter_located`] for a pass 1 over a document whose
/// values are all authored, without the location, for unit tests that inspect
/// only the error.
#[cfg(test)]
pub(crate) fn interpolate_frontmatter(
    frontmatter: &mut Frontmatter,
    context: &ComposeContext,
    policy: ExpressionFailurePolicy,
    defer_shell_pending: bool,
    resolution_context: Option<ResolutionContext>,
    exclude_keys: &HashSet<String>,
    name_coercion_keys: &[String],
) -> Result<FrontmatterInterpolationReport, MarkdownError> {
    let mut provenance = FrontmatterProvenance::all_authored(frontmatter);
    interpolate_frontmatter_located(
        frontmatter,
        &mut provenance,
        context,
        policy,
        FrontmatterPass::First { defer_shell_pending },
        resolution_context,
        exclude_keys,
        name_coercion_keys,
        None,
        None,
        None,
    )
    .map_err(|failure| *failure.error)
}

/// Best-effort pass 1 for condition-blind pre-flight shell-command collection.
///
/// Identical to [`interpolate_frontmatter_located`] except that a per-key evaluation
/// failure is swallowed for that one key instead of aborting the whole pass.
/// The motivating case: pre-flight collection runs context-free
/// (`resolution_context = None`), so a key invoking a filesystem function such
/// as `frontmatter()` or `file_exists()` (which require a resolution context)
/// errors. Aborting the pass on that error starves the post-main *fallback*
/// pass — the only place a shell-pending `$(...)` key whose template is
/// transitively blocked (e.g. `dir: "$(dirname '{{ spec || design }}')"` where
/// `design` references `dir`) gets resolved. The collector would then approve
/// the command with its raw `{{ … }}` template intact while execution runs the
/// resolved form, producing a spurious "command not pre-approved" failure.
///
/// Tolerating per-key failures keeps the approval set a faithful superset of
/// what execution will run; keys that legitimately cannot evaluate here are
/// irrelevant to shell-command discovery, and the real run surfaces their
/// errors with full diagnostics.
///
/// Mixed text is rewritten leniently too: a bad span stays in place and the
/// key's other spans still resolve, so discovery sees the most concrete
/// command text available.
#[allow(clippy::too_many_arguments)]
pub(crate) fn interpolate_frontmatter_best_effort(
    frontmatter: &mut Frontmatter,
    provenance: &mut FrontmatterProvenance,
    context: &ComposeContext,
    defer_shell_pending: bool,
    resolution_context: Option<ResolutionContext>,
    exclude_keys: &HashSet<String>,
    name_coercion_keys: &[String],
    document_files: Option<&super::document_files::DocumentFiles<'_>>,
) -> Result<FrontmatterInterpolationReport, MarkdownError> {
    interpolate_frontmatter_impl(
        frontmatter,
        provenance,
        context,
        ExpressionFailurePolicy::Lenient,
        FrontmatterPass::First { defer_shell_pending },
        resolution_context,
        true,
        exclude_keys,
        name_coercion_keys,
        None,
        None,
        document_files,
    )
    .map_err(|failure| *failure.error)
}

fn record_missing_runtime_context(first: &mut Option<MarkdownError>, error: MarkdownError) {
    if first.is_none() && error.missing_runtime_context().is_some() {
        *first = Some(error);
    }
}

/// `exclude_keys` with the document's `$schema` key added.
fn with_schema_excluded(exclude_keys: &HashSet<String>) -> std::borrow::Cow<'_, HashSet<String>> {
    if exclude_keys.contains(SCHEMA_KEY) {
        return std::borrow::Cow::Borrowed(exclude_keys);
    }
    let mut excluded = exclude_keys.clone();
    excluded.insert(SCHEMA_KEY.to_string());
    std::borrow::Cow::Owned(excluded)
}

const SCHEMA_KEY: &str = "$schema";

/// Shared implementation behind [`interpolate_frontmatter_located`] and
/// [`interpolate_frontmatter_best_effort`]. When `best_effort` is `true`, a
/// per-key rewrite error is skipped (the key is left unresolved) rather than
/// propagated, so the remaining keys — including fallback-resolved shell-pending
/// keys — still reach their final shape.
#[allow(clippy::too_many_arguments)]
fn interpolate_frontmatter_impl(
    frontmatter: &mut Frontmatter,
    provenance: &mut FrontmatterProvenance,
    context: &ComposeContext,
    policy: ExpressionFailurePolicy,
    pass: FrontmatterPass<'_>,
    resolution_context: Option<ResolutionContext>,
    best_effort: bool,
    exclude_keys: &HashSet<String>,
    name_coercion_keys: &[String],
    mut before_eval: BeforeEval<'_>,
    members: Option<std::sync::Arc<MemberCandidates>>,
    document_files: Option<&super::document_files::DocumentFiles<'_>>,
) -> Result<FrontmatterInterpolationReport, LocatedFrontmatterError> {
    // A `$schema` subtree is schema syntax, and its `{{ … }}` are slots that
    // only the slot resolver evaluates, after their reads are approved;
    // interpolating it here would read a slot's targets ungated and turn its
    // lists into text.
    let exclude_keys = &with_schema_excluded(exclude_keys);
    // Pass 1 first decodes every authored whole-leaf literal token, so no scan
    // below ever sees one. Excluded (event-time) keys keep their raw text for
    // the caller that evaluates them.
    if let FrontmatterPass::First { .. } = pass {
        let mut decoded = Vec::new();
        let data = provenance.data().clone();
        for (key, value) in frontmatter.as_map_mut().iter_mut() {
            if exclude_keys.contains(key) {
                continue;
            }
            let mut segments = vec![ValuePathSegment::Key(key.clone())];
            decode_authored_tokens(value, &mut segments, &data, &mut decoded)
                .map_err(|failure| key_scoped_failure(key, failure))?;
        }
        for path in decoded {
            provenance.data_mut().mark(path);
        }
    }

    // Pass 1 scans every authored seed's `{{{ … }}}` literals once, before any
    // key reads it, so a dependent sees the converted text as a data value.
    // Excluded (event-time) keys keep their raw text here too: converting
    // `{{{ x }}}` to an unmarked `{{ x }}` would turn the caller's literal
    // escape into an expression its event-time evaluation then runs.
    if let FrontmatterPass::First { .. } = pass {
        let mut converted = Vec::new();
        let data = provenance.data().clone();
        for (key, value) in frontmatter.as_map_mut().iter_mut() {
            if exclude_keys.contains(key) {
                continue;
            }
            let mut segments = vec![ValuePathSegment::Key(key.clone())];
            if contains_interpolation(&data.authored_view(&mut segments, value)) {
                continue;
            }
            convert_authored_literals(value, &mut segments, &data, &mut converted);
        }
        for path in converted {
            provenance.data_mut().mark(path);
        }
    }

    let fm = frontmatter.as_map();
    let data = provenance.data().clone();

    let defer_shell_pending = matches!(pass, FrontmatterPass::First { defer_shell_pending: true });
    // Pass 1 always knows which keys are unexpanded shell commands; only a
    // deferring pass leaves their readers unscanned. A non-deferring pass 1
    // resolves those readers provisionally and reports them.
    let unexpanded_shell_keys: HashSet<String> = if matches!(pass, FrontmatterPass::First { .. }) {
        fm.keys()
            .filter(|k| !exclude_keys.contains(*k) && provenance.is_authored_shell_candidate(k))
            .cloned()
            .collect()
    } else {
        HashSet::new()
    };
    let shell_pending_keys: HashSet<String> = if defer_shell_pending {
        unexpanded_shell_keys.clone()
    } else {
        HashSet::new()
    };

    // What each key authored: data leaves read as `null`, so classification and
    // dependency analysis only ever see authored templates.
    let authored_values: HashMap<String, Value> = fm
        .iter()
        .filter(|(k, _)| !exclude_keys.contains(k.as_str()))
        .map(|(k, v)| {
            let mut segments = vec![ValuePathSegment::Key(k.clone())];
            (k.clone(), data.authored_view(&mut segments, v))
        })
        .collect();
    let in_pass = |key: &str| match pass {
        FrontmatterPass::First { .. } => true,
        FrontmatterPass::Deferred(keys) => keys.iter().any(|deferred| deferred == key),
    };

    // Excluded keys are deferred from resolution (DM1): they are neither
    // seed nor templated. Their values survive raw in frontmatter and are
    // invisible to other keys' resolution (a non-excluded key that
    // references one is rejected by the DM1a dependency check below).
    let mut seed_map = serde_json::Map::new();
    let templated_keys: Vec<String> = fm
        .keys()
        .filter(|k| {
            in_pass(k) && authored_values.get(k.as_str()).is_some_and(contains_interpolation)
        })
        .cloned()
        .collect();
    let templated_set: HashSet<String> = templated_keys.iter().cloned().collect();

    for (key, value) in fm.iter() {
        if exclude_keys.contains(key) || templated_set.contains(key) {
            continue;
        }
        seed_map.insert(key.clone(), value.clone());
    }

    if templated_keys.is_empty() {
        return Ok(FrontmatterInterpolationReport {
            replacements: 0,
            warnings: vec![],
            missing_runtime_context: None,
            missing_roots: Vec::new(),
            deferred_keys: Vec::new(),
            provisional_keys: HashSet::new(),
            rewritten_files: Vec::new(),
        });
    }

    let original_values: HashMap<String, Value> = templated_keys
        .iter()
        .filter_map(|k| fm.get(k).cloned().map(|v| (k.clone(), v)))
        .collect();
    let authored_templates: HashMap<String, Value> = templated_keys
        .iter()
        .filter_map(|k| authored_values.get(k).cloned().map(|v| (k.clone(), v)))
        .collect();

    // DM1a: a compose-time (non-deferred) key must not read a deferred
    // (excluded) key. Such a reference would inject a raw lifecycle subtree
    // into an early-bound value and make the result depend on a binding-time
    // accident. Reject with a clear error naming both keys before resolution.
    // A bare read of a declared host global reads the global, never the
    // deferred key of the same name, so it is exempt.
    if !exclude_keys.is_empty() {
        let globals = resolution_context.as_ref().and_then(|context| context.host_globals.as_ref());
        for (composed_key, original) in &authored_templates {
            if let Some(deferred_key) =
                collect_deferred_key_references(original, exclude_keys, globals).into_iter().next()
            {
                return Err(LocatedFrontmatterError::from(MarkdownError::DeferredKeyRead {
                    property: composed_key.clone(), dependency: deferred_key,
                }));
            }
        }
    }

    // F11: extract each templated key's interpolation dependencies **once**,
    // then drive the fixpoint from maintained dependency counts + reverse edges
    // instead of re-parsing every value on every sweep. `dep_count[key]` is the
    // number of distinct *templated* references the key still waits on;
    // `dependents[dep]` are the keys to decrement when `dep` resolves;
    // `blocked_by_shell` is the set of keys that directly reference a
    // shell-pending (`$(...)`) value and therefore defer to the fallback pass.
    let refs_by_key: HashMap<String, Vec<String>> = templated_keys
        .iter()
        .filter_map(|k| {
            authored_templates.get(k).map(|v| (k.clone(), extract_frontmatter_key_refs(v)))
        })
        .collect();
    let mut dep_count: HashMap<String, usize> = HashMap::with_capacity(templated_keys.len());
    let mut dependents: HashMap<String, Vec<String>> = HashMap::new();
    let mut blocked_by_shell: HashSet<String> = HashSet::new();
    for key in &templated_keys {
        let Some(refs) = refs_by_key.get(key) else {
            continue;
        };
        let mut count = 0usize;
        for r in refs {
            if shell_pending_keys.contains(r) {
                blocked_by_shell.insert(key.clone());
            }
            if templated_set.contains(r) {
                count += 1;
                dependents.entry(r.clone()).or_default().push(key.clone());
            }
        }
        dep_count.insert(key.clone(), count);
    }

    let mut resolved: HashSet<String> = HashSet::new();
    // Best-effort only: keys whose evaluation failed here (e.g. a context-free
    // call to a filesystem function such as `file_exists`). A key that errors
    // contributes no value to the seed map, so any sibling that references it
    // must NOT be finalized — resolving it would substitute the errored key as
    // empty/undefined and bake a value execution will never produce into the
    // result (and, for a `$(...)` key, into the pre-flight approval set). Such
    // dependents are propagated into this set and left unresolved, mirroring the
    // shell-pending deferral.
    let mut errored: HashSet<String> = HashSet::new();
    let mut missing_runtime_context: Option<MarkdownError> = None;
    let mut total_replacements = 0;
    let mut all_warnings = Vec::new();
    let mut missing_roots = Vec::new();
    let mut scanned_leaves: Vec<Vec<ValuePathSegment>> = Vec::new();
    // A best-effort pass is discovery: it reports no undeclared reads.
    fn evaluator_for<'s>(
        state: &'s FrontmatterSeedState,
        best_effort: bool,
        members: Option<&std::sync::Arc<MemberCandidates>>,
    ) -> Evaluator<'s, FrontmatterSeedState> {
        let evaluator = Evaluator::new(state);
        match (best_effort, members) {
            (true, _) => evaluator,
            (false, None) => evaluator.observing_missing_roots(),
            (false, Some(members)) => evaluator
                .observing_missing_roots()
                .with_member_sites(members.clone(), MemberFrame::Leaf(Default::default())),
        }
    }
    // Rewrites one templated key's authored leaves; its data leaves pass
    // through untouched.
    let mut origins: Vec<(String, Option<ExpressionOrigin>)> = Vec::new();
    let mut rewritten_files: Vec<(String, crate::markdown::compose::FileValueBindings)> = Vec::new();
    let rewrite_key = |key: &str,
                       original: &Value,
                       evaluator: &Evaluator<'_, FrontmatterSeedState>,
                       scanned_leaves: &mut Vec<Vec<ValuePathSegment>>,
                       origins: &mut Vec<(String, Option<ExpressionOrigin>)>,
                       rewritten_files: &mut Vec<(String, crate::markdown::compose::FileValueBindings)>,
                       before_eval: BeforeEval<'_>| {
        let mut scope = LeafScope {
            segments: vec![ValuePathSegment::Key(key.to_string())],
            display: key.to_string(),
            data: &data,
            scanned: Vec::new(),
            origin: None,
            before_eval,
            files: Default::default(),
        };
        let session = evaluator.passive_session();
        // The key's own record: another key holding the same text records an
        // equal deferral, which the session's list keeps only once.
        let recording = session.map(crate::markdown::compose::passive::PassiveSession::recording_scope);
        let outcome = rewrite_value(original, evaluator, policy, &mut scope)
            .map_err(|e| key_scoped_failure(key, e));
        // A value that read a deferred value is deferred in turn, so every
        // read of it is unavailable too.
        if let (Some(session), Some(recording), Ok((Value::String(text), _, _))) = (session, &recording, &outcome)
            && let Some(first) = recording.first()
        {
            session.defer_value(key, text, first.reason, None);
        }
        if outcome.is_ok() {
            scanned_leaves.extend(scope.scanned);
            origins.push((key.to_string(), scope.origin));
            rewritten_files.push((key.to_string(), scope.files));
        }
        outcome
    };

    // F11/F12: a single reused lookup whose seed map is mutated **in place** as
    // keys resolve, instead of cloning the whole seed map, the `ComposeContext`,
    // and the `ResolutionContext` for every key on every sweep. The evaluator
    // borrows `&state` per key and is dropped before the next mutation.
    // The request's lazy-root authority travels on the resolution context, so
    // frontmatter reads `current.*` through the same capability the body does.
    let current_authority = resolution_context
        .as_ref()
        .map(|context| context.current.clone())
        .unwrap_or_default();
    let mut state = FrontmatterSeedState::new(seed_map, context.clone())
        .with_document_properties(authored_values.keys().cloned())
        .with_current_authority(current_authority)
        .with_resolution_context(resolution_context)
        .with_name_coercion_keys(name_coercion_keys.to_vec());

    // Decrements the dependency count of every key that referenced `key`.
    // Marks `key` resolved (used by the eligibility check above). Returns
    // nothing; the sweep re-scans in original key order for newly-eligible keys.
    fn mark_resolved(
        key: &str,
        resolved: &mut HashSet<String>,
        dep_count: &mut HashMap<String, usize>,
        dependents: &HashMap<String, Vec<String>>,
    ) {
        resolved.insert(key.to_string());
        if let Some(deps) = dependents.get(key) {
            for dependent in deps {
                if let Some(count) = dep_count.get_mut(dependent) {
                    *count = count.saturating_sub(1);
                }
            }
        }
    }

    loop {
        let mut made_progress = false;

        for key in &templated_keys {
            if resolved.contains(key) || blocked_by_shell.contains(key) {
                continue;
            }
            // Still waiting on an unresolved templated dependency.
            if dep_count.get(key).copied().unwrap_or(0) > 0 {
                continue;
            }
            let Some(original) = original_values.get(key) else {
                continue;
            };
            let refs = refs_by_key.get(key);

            // A dependency errored in best-effort mode: this key cannot resolve
            // to a faithful value. Mark it errored too (so its own dependents
            // defer transitively) and leave its original text in place. The
            // dependency-order sweep guarantees the errored ref is already known
            // by the time this key becomes eligible.
            if best_effort
                && refs.is_some_and(|refs| refs.iter().any(|r| errored.contains(r)))
            {
                errored.insert(key.clone());
                mark_resolved(key, &mut resolved, &mut dep_count, &dependents);
                made_progress = true;
                continue;
            }

            // Scope the evaluator so its `&state` borrow ends before we mutate
            // `state.data` below.
            let prior = bound_files(&state);
            let scanned_from = scanned_leaves.len();
            let outcome = {
                let evaluator = evaluator_for(&state, best_effort, members.as_ref());
                let outcome = rewrite_key(key, original, &evaluator, &mut scanned_leaves, &mut origins, &mut rewritten_files, reborrow(&mut before_eval));
                missing_roots.extend(
                    evaluator.take_missing_roots().into_iter().map(|root| (key.clone(), root)),
                );
                outcome
            };
            let (new_value, count, mut warnings) = match outcome {
                Ok(triple) => triple,
                Err(error) if best_effort => {
                    record_missing_runtime_context(&mut missing_runtime_context, *error.error);
                    // Record the failure and mark resolved so the fixpoint
                    // loop makes progress and the fallback pass still runs
                    // for the other keys; leave this key's original
                    // (unresolved) value in place.
                    errored.insert(key.clone());
                    mark_resolved(key, &mut resolved, &mut dep_count, &dependents);
                    made_progress = true;
                    continue;
                }
                Err(failure) => return Err(keyed_failure(key, failure, all_warnings)),
            };

            for w in &mut warnings {
                w.message = format!("key '{}': {}", key, w.message);
            }

            let pending = still_pending(&templated_keys, &resolved, key, &unexpanded_shell_keys);
            store_resolved(
                key,
                new_value,
                &prior,
                &scanned_leaves[scanned_from..],
                frontmatter,
                &mut state,
                &mut rewritten_files,
                document_files,
                &pending,
            );
            total_replacements += count;
            all_warnings.extend(warnings);
            mark_resolved(key, &mut resolved, &mut dep_count, &dependents);
            made_progress = true;
        }

        if !made_progress {
            break;
        }
    }

    // Keys that transitively depend on a shell-pending value must survive the
    // fallback pass untouched so the post-shell second pass can resolve them
    // against expanded values. A direct-ref check is not enough: a key like
    // `review_path: "@{{area}}/{{review}}"` reaches a shell-pending `dir` only
    // through `review`, and finalizing it here would bake in an empty `review`.
    let shell_blocked = transitively_shell_blocked_keys(
        &templated_keys,
        &authored_templates,
        &shell_pending_keys,
        &state.data,
    );

    let mut deferred_keys = Vec::new();
    for key in &templated_keys {
        if resolved.contains(key) {
            continue;
        }

        let original = match original_values.get(key) {
            Some(v) => v,
            None => continue,
        };

        if shell_blocked.contains(key) {
            deferred_keys.push(key.clone());
            continue;
        }

        // Same errored-dependency guard as the main sweep: a key reaching the
        // fallback that still references an errored key must stay raw rather
        // than finalize with the errored key substituted as empty.
        if best_effort
            && refs_by_key
                .get(key)
                .is_some_and(|refs| refs.iter().any(|r| errored.contains(r)))
        {
            errored.insert(key.clone());
            continue;
        }

        let prior = bound_files(&state);
        let scanned_from = scanned_leaves.len();
        let outcome = {
            let evaluator = evaluator_for(&state, best_effort, members.as_ref());
            let outcome = rewrite_key(key, original, &evaluator, &mut scanned_leaves, &mut origins, &mut rewritten_files, reborrow(&mut before_eval));
            missing_roots.extend(
                evaluator.take_missing_roots().into_iter().map(|root| (key.clone(), root)),
            );
            outcome
        };
        let (new_value, count, mut warnings) = match outcome {
            Ok(triple) => triple,
            // Best-effort: leave this key's original value in place and keep
            // resolving the rest (see [`interpolate_frontmatter_best_effort`]).
            Err(error) if best_effort => {
                record_missing_runtime_context(&mut missing_runtime_context, *error.error);
                continue;
            }
            Err(failure) => return Err(keyed_failure(key, failure, all_warnings)),
        };

        for w in &mut warnings {
            w.message = format!("key '{}': {}", key, w.message);
        }

        let pending = still_pending(&templated_keys, &resolved, key, &unexpanded_shell_keys);
        store_resolved(
            key,
            new_value,
            &prior,
            &scanned_leaves[scanned_from..],
            frontmatter,
            &mut state,
            &mut rewritten_files,
            document_files,
            &pending,
        );
        resolved.insert(key.clone());
        total_replacements += count;
        all_warnings.extend(warnings);
    }

    for path in scanned_leaves {
        provenance.data_mut().mark(path);
    }
    for (key, origin) in origins {
        provenance.set_expression_origin(&key, origin);
    }

    let provisional_keys = if defer_shell_pending {
        HashSet::new()
    } else {
        transitively_shell_blocked_keys(
            &templated_keys,
            &authored_templates,
            &unexpanded_shell_keys,
            &state.data,
        )
    };

    Ok(FrontmatterInterpolationReport {
        replacements: total_replacements,
        warnings: all_warnings,
        missing_runtime_context,
        missing_roots,
        deferred_keys,
        provisional_keys,
        rewritten_files,
    })
}

/// Every file bound in `state`: the document's (its resolution context's),
/// each key this pass rewrote holding its rewrite's instead.
fn bound_files(state: &FrontmatterSeedState) -> crate::markdown::compose::FileValueBindings {
    let mut files =
        state.resolution_context.as_ref().map(|context| context.file_values.clone()).unwrap_or_default();
    for (key, _) in state.data.owned() {
        let at = [ValuePathSegment::Key(key.clone())];
        files.replace(&at, state.data.bindings().select(&at));
    }
    files
}

/// The top-level keys still awaiting this pass or a command, besides `key`.
fn still_pending(
    templated: &[String],
    resolved: &HashSet<String>,
    key: &str,
    shell: &HashSet<String>,
) -> HashSet<String> {
    templated
        .iter()
        .filter(|templated| templated.as_str() != key && !resolved.contains(*templated))
        .chain(shell.iter())
        .cloned()
        .collect()
}

/// Stores `key`'s rewritten `value` in `frontmatter` and `state`.
///
/// A leaf the rewrite did not scan (one of `scanned`, paths from the root)
/// keeps the file `prior` (keyed from the root) bound to it: a literal
/// beside a template is still the value it was. Then `document_files` binds
/// each eager file the resolved value, or a root-union arm it selected,
/// newly holds, so a key read next sees the file; each key that binds one is
/// recorded in `rewritten` too.
#[allow(clippy::too_many_arguments)]
fn store_resolved(
    key: &str,
    value: Value,
    prior: &crate::markdown::compose::FileValueBindings,
    scanned: &[Vec<ValuePathSegment>],
    frontmatter: &mut Frontmatter,
    state: &mut FrontmatterSeedState,
    rewritten: &mut Vec<(String, crate::markdown::compose::FileValueBindings)>,
    document_files: Option<&super::document_files::DocumentFiles<'_>>,
    pending: &HashSet<String>,
) {
    let at = [ValuePathSegment::Key(key.to_string())];
    if let Some((_, files)) = rewritten.iter_mut().rev().find(|(rewritten, _)| rewritten == key) {
        for (path, file) in prior.select(&at).prefixed(&at).iter() {
            if files.get(path).is_none() && !scanned.iter().any(|leaf| path.starts_with(leaf)) {
                files.insert(path.to_vec(), file.clone());
            }
        }
    }
    frontmatter.as_map_mut().insert(key.to_string(), value.clone());
    state.data.insert_evaluated(key.to_string(), rewritten_value(key, value, rewritten));
    let Some(document_files) = document_files else {
        return;
    };
    let mut files = bound_files(state);
    for changed in document_files.materialize(frontmatter.as_map_mut(), &mut files, pending) {
        let at = [ValuePathSegment::Key(changed.clone())];
        let bound = files.select(&at);
        let value = frontmatter.as_map().get(&changed).cloned().unwrap_or(Value::Null);
        state.data.insert_evaluated(changed.clone(), crate::markdown::compose::EvaluatedValue::new(value, bound.clone()));
        rewritten.push((changed, bound.prefixed(&at)));
    }
}

/// `key`'s rewritten `value` with the files its rewrite bound, the last
/// rewrite of `key` recorded in `rewritten`.
fn rewritten_value(
    key: &str,
    value: Value,
    rewritten: &[(String, crate::markdown::compose::FileValueBindings)],
) -> crate::markdown::compose::EvaluatedValue {
    let files = rewritten
        .iter()
        .rev()
        .find(|(rewritten, _)| rewritten == key)
        .map(|(_, files)| files.select(&[ValuePathSegment::Key(key.to_string())]))
        .unwrap_or_default();
    crate::markdown::compose::EvaluatedValue::new(value, files)
}

/// `failure` of top-level `key`, after the `earlier` warnings of the keys
/// before it, its own named for `key` as a success names them.
fn keyed_failure(key: &str, mut failure: LocatedFrontmatterError, earlier: Vec<ComposeWarning>) -> LocatedFrontmatterError {
    for warning in &mut failure.warnings {
        warning.message = format!("key '{key}': {}", warning.message);
    }
    failure.after(earlier)
}

/// An authored section entry that cannot name a target before a frontmatter
/// command runs. The authored value is kept for locating an interpolated entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingSectionTarget {
    pub(crate) key: &'static str,
    pub(crate) index: usize,
    pub(crate) listed: bool,
    pub(crate) authored: String,
    pub(crate) dependency: String,
}

pub(crate) fn pending_section_targets(
    frontmatter: &Frontmatter,
    provenance: &FrontmatterProvenance,
    inherited: HashSet<String>,
    excluded: &HashSet<String>,
    interpolation_enabled: bool,
) -> (HashSet<String>, Vec<PendingSectionTarget>) {
    let mut shell_roots = inherited;
    let fm = frontmatter.as_map();
    shell_roots.extend(fm.keys().filter(|key| {
        !excluded.contains(*key) && provenance.is_authored_shell_candidate(key)
    }).cloned());
    if shell_roots.is_empty() {
        return (shell_roots, Vec::new());
    }

    let authored: HashMap<String, Value> = fm.iter()
        .filter(|(key, _)| !excluded.contains(*key))
        .map(|(key, value)| {
            let mut path = vec![ValuePathSegment::Key(key.clone())];
            (key.clone(), provenance.data().authored_view(&mut path, value))
        })
        .collect();
    let templated: Vec<_> = if interpolation_enabled {
        authored.iter().filter(|(_, value)| contains_interpolation(value)).map(|(key, _)| key.clone()).collect()
    } else {
        Vec::new()
    };
    let seed: SharedFrontmatter = fm.iter()
        .filter(|(key, _)| !templated.contains(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let blocked = transitively_shell_blocked_keys(&templated, &authored, &shell_roots, &seed);

    let mut sections = Vec::new();
    for key in ["prologue", "epilogue"] {
        let Some(value) = fm.get(key) else { continue };
        let raw = value.as_array().map(Vec::as_slice).unwrap_or(std::slice::from_ref(value));
        let authored_values = authored.get(key)
            .map(|value| value.as_array().map(Vec::as_slice).unwrap_or(std::slice::from_ref(value)));
        for (index, value) in raw.iter().enumerate() {
            let Some(text) = value.as_str() else { continue };
            let dependency = if shell_roots.contains(key) {
                Some(key.to_string())
            } else if blocked.contains(key) {
                authored_values.and_then(|values| values.get(index)).and_then(|value| {
                    extract_frontmatter_key_refs_for_shell_blocking(value, &shell_roots, &blocked, &seed)
                        .into_iter().find(|name| shell_roots.contains(name) || blocked.contains(name))
                })
            } else {
                None
            };
            if let Some(dependency) = dependency {
                sections.push(PendingSectionTarget {
                    key, index, listed: fm.get(key).is_some_and(Value::is_array), authored: text.to_string(), dependency,
                });
            }
        }
    }
    shell_roots.extend(blocked);
    (shell_roots, sections)
}

/// Computes the templated keys that transitively depend on a shell-pending
/// (`$(...)`) value.
///
/// A key is blocked when it references a shell-pending key directly, or
/// references another templated key that is itself blocked; the result is the
/// fixpoint of that relation. Returns an empty set when no keys are
/// shell-pending (e.g. the post-shell second pass), so the fallback resolution
/// pass behaves exactly as before for non-deferred runs.
fn transitively_shell_blocked_keys(
    templated_keys: &[String],
    original_values: &HashMap<String, Value>,
    shell_pending_keys: &HashSet<String>,
    seed_map: &SharedFrontmatter,
) -> HashSet<String> {
    let mut blocked: HashSet<String> = HashSet::new();
    if shell_pending_keys.is_empty() {
        return blocked;
    }

    loop {
        let mut changed = false;
        for key in templated_keys {
            if blocked.contains(key) {
                continue;
            }
            let Some(original) = original_values.get(key) else {
                continue;
            };
            let is_blocked = extract_frontmatter_key_refs_for_shell_blocking(
                original,
                shell_pending_keys,
                &blocked,
                seed_map,
            )
                .iter()
                .any(|r| shell_pending_keys.contains(r) || blocked.contains(r));
            if is_blocked {
                blocked.insert(key.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    blocked
}

fn extract_frontmatter_key_refs_for_shell_blocking(
    value: &Value,
    shell_pending_keys: &HashSet<String>,
    blocked_keys: &HashSet<String>,
    seed_map: &SharedFrontmatter,
) -> Vec<String> {
    let mut refs = Vec::new();
    collect_frontmatter_key_refs_for_shell_blocking(
        value,
        &mut refs,
        shell_pending_keys,
        blocked_keys,
        seed_map,
    );
    refs.sort();
    refs.dedup();
    refs
}

fn collect_frontmatter_key_refs_for_shell_blocking(
    value: &Value,
    refs: &mut Vec<String>,
    shell_pending_keys: &HashSet<String>,
    blocked_keys: &HashSet<String>,
    seed_map: &SharedFrontmatter,
) {
    match value {
        Value::String(s) => {
            for loc in ExpressionFinder::find_all_plain(s) {
                let Ok(expr) = parse(&loc.expression) else {
                    continue;
                };
                collect_variable_roots_for_shell_blocking(
                    &expr,
                    refs,
                    shell_pending_keys,
                    blocked_keys,
                    seed_map,
                );
            }
        }
        Value::Array(arr) => arr.iter().for_each(|v| {
            collect_frontmatter_key_refs_for_shell_blocking(
                v,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            )
        }),
        Value::Object(obj) => obj.values().for_each(|v| {
            collect_frontmatter_key_refs_for_shell_blocking(
                v,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            )
        }),
        _ => {}
    }
}

fn collect_variable_roots_for_shell_blocking(
    expr: &Expr,
    refs: &mut Vec<String>,
    shell_pending_keys: &HashSet<String>,
    blocked_keys: &HashSet<String>,
    seed_map: &SharedFrontmatter,
) {
    match expr {
        Expr::LogicalOr { left, right } => match static_truthiness(left, seed_map) {
            Some(true) => collect_variable_roots(left, refs),
            Some(false) => collect_variable_roots_for_shell_blocking(
                right,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            ),
            None => {
                let mut left_refs = Vec::new();
                collect_variable_roots(left, &mut left_refs);
                let left_depends_on_shell = left_refs
                    .iter()
                    .any(|r| shell_pending_keys.contains(r) || blocked_keys.contains(r));
                refs.extend(left_refs);
                if left_depends_on_shell {
                    collect_variable_roots_for_shell_blocking(
                        right,
                        refs,
                        shell_pending_keys,
                        blocked_keys,
                        seed_map,
                    );
                } else {
                    collect_variable_roots(right, refs);
                }
            }
        },
        Expr::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_variable_roots_for_shell_blocking(
                condition,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            );
            collect_variable_roots_for_shell_blocking(
                then_branch,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            );
            collect_variable_roots_for_shell_blocking(
                else_branch,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            );
        }
        Expr::UnaryNot(inner)
        | Expr::UnaryMinus(inner)
        | Expr::Paren(inner)
        | Expr::MemberAccess { base: inner, .. } => collect_variable_roots_for_shell_blocking(
            inner,
            refs,
            shell_pending_keys,
            blocked_keys,
            seed_map,
        ),
        Expr::Comparison { left, right, .. } | Expr::Binary { left, right, .. } => {
            collect_variable_roots_for_shell_blocking(
                left,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            );
            collect_variable_roots_for_shell_blocking(
                right,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            );
        }
        Expr::Index { base, index } => {
            collect_variable_roots_for_shell_blocking(
                base,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            );
            collect_variable_roots_for_shell_blocking(
                index,
                refs,
                shell_pending_keys,
                blocked_keys,
                seed_map,
            );
        }
        Expr::FunctionCall { args, .. } => {
            for arg in args {
                collect_variable_roots_for_shell_blocking(
                    arg,
                    refs,
                    shell_pending_keys,
                    blocked_keys,
                    seed_map,
                );
            }
        }
        _ => collect_variable_roots(expr, refs),
    }
}

fn static_truthiness(expr: &Expr, seed_map: &SharedFrontmatter) -> Option<bool> {
    match expr {
        Expr::StringLiteral(value) => Some(!value.is_empty()),
        Expr::NumberLiteral(value) => Some(*value != 0.0),
        Expr::BoolLiteral(value) => Some(*value),
        Expr::Paren(inner) => static_truthiness(inner, seed_map),
        Expr::Variable(path) => {
            let root = fm_namespace::strip_fm_prefix(path);
            if root == fm_namespace::FRONTMATTER_ROOT
                || root.starts_with("ctx.")
                || root.starts_with("env.")
            {
                return None;
            }
            let (root, rest) = root.split_once('.').unwrap_or((root, ""));
            let value = seed_map.get(root)?;
            if rest.is_empty() {
                Some(super::expression::is_truthy(value))
            } else {
                get_nested(value, rest).map(|nested| super::expression::is_truthy(&nested))
            }
        }
        Expr::LogicalOr { left, right } => match static_truthiness(left, seed_map) {
            Some(true) => Some(true),
            Some(false) => static_truthiness(right, seed_map),
            None => None,
        },
        _ => None,
    }
}

/// Extracts frontmatter-key references from a JSON value tree.
///
/// Parses each interpolation expression as an AST and collects the root names
/// of every `Expr::Variable` that resolves against frontmatter (i.e. not
/// prefixed with `ctx.` or `env.`). This descends through ternary conditions
/// and both branches, fallback expressions, comparisons, parenthesized
/// expressions, unary operators, and function arguments — so that
/// `{{ use ? spec : 'none' }}` is recognised as depending on `use` and `spec`.
///
/// Expressions that fail to parse contribute no dependencies; the rewrite
/// pass surfaces those errors with full diagnostics.
fn extract_frontmatter_key_refs(value: &Value) -> Vec<String> {
    let mut refs = Vec::new();
    collect_frontmatter_key_refs(value, &mut refs);
    refs.sort();
    refs.dedup();
    refs
}

fn collect_frontmatter_key_refs(value: &Value, refs: &mut Vec<String>) {
    match value {
        Value::String(s) => {
            for loc in ExpressionFinder::find_all_plain(s) {
                let Ok(expr) = parse(&loc.expression) else {
                    continue;
                };
                collect_variable_roots(&expr, refs);
            }
        }
        Value::Array(arr) => arr
            .iter()
            .for_each(|v| collect_frontmatter_key_refs(v, refs)),
        Value::Object(obj) => obj
            .values()
            .for_each(|v| collect_frontmatter_key_refs(v, refs)),
        _ => {}
    }
}

/// Walks an `Expr` AST and pushes the root segment of every `Variable` node
/// onto `refs`, skipping `ctx.*` and `env.*` since those resolve from the
/// runtime context, not seed frontmatter.
///
/// The reserved `fm` namespace mirrors bare-name dependencies (Decision C):
/// `fm.<root>` contributes the same dependency root as bare `<root>`, so
/// `{{ fm.a }}` waits for templated key `a` and `fm.fm` waits for a literal
/// key named `fm`. A literal index on bare `fm` names one whole key:
/// `fm['release.channel']` waits for the key `release.channel`, not `release`.
/// Bare `fm` is a snapshot of the currently-resolved values and contributes no
/// dependency, avoiding all-key dependencies and self-cycles.
fn collect_variable_roots(expr: &Expr, refs: &mut Vec<String>) {
    collect_roots(expr, refs, None);
}

/// [`collect_variable_roots`], skipping a bare read of a declared host
/// global: it reads the global, not the same-named frontmatter key. An
/// explicit `fm.<name>` read is still a key reference.
fn collect_roots(expr: &Expr, refs: &mut Vec<String>, globals: Option<&HostGlobals>) {
    use crate::markdown::compose::expression::{AccessStep, static_access_reads};
    for read in static_access_reads(expr) {
        let path = read.variable;
        let explicit = path.starts_with("fm.") || path == "fm";
        let root = if path == "fm" {
            match read.steps.first() {
                Some(AccessStep::Key(key) | AccessStep::Member(key)) => *key,
                _ => continue,
            }
        } else {
            path.strip_prefix("fm.").unwrap_or(path).split('.').next().unwrap_or(path)
        };
        if root.is_empty() { continue; }
        if !explicit && (path.starts_with("ctx.") || path.starts_with("env.") || globals.is_some_and(|globals| globals.declares(root))) { continue; }
        refs.push(root.to_string());
    }
}

/// Collects the roots of variable references inside a JSON value's
/// interpolation expressions that match an excluded (deferred) key.
///
/// Handles both bare references (`{{ failure }}`, `{{ failure.message }}`) and
/// `fm.<key>` references (`{{ fm.failure.message }}`), mirroring the root
/// extraction in [`collect_variable_roots`]. Returns the matching deferred
/// keys in order of first discovery, deduplicated.
fn collect_deferred_key_references(
    value: &Value,
    exclude_keys: &HashSet<String>,
    globals: Option<&HostGlobals>,
) -> Vec<String> {
    let mut roots = Vec::new();
    collect_variable_roots_in_value(value, &mut roots, globals);
    let mut seen = HashSet::new();
    let mut matched = Vec::new();
    for root in &roots {
        if exclude_keys.contains(root) && seen.insert(root.clone()) {
            matched.push(root.clone());
        }
    }
    matched
}

fn collect_variable_roots_in_value(value: &Value, refs: &mut Vec<String>, globals: Option<&HostGlobals>) {
    match value {
        Value::String(s) => {
            for loc in ExpressionFinder::find_all_plain(s) {
                let Ok(expr) = parse(&loc.expression) else {
                    continue;
                };
                collect_roots(&expr, refs, globals);
            }
        }
        Value::Array(arr) => arr
            .iter()
            .for_each(|v| collect_variable_roots_in_value(v, refs, globals)),
        Value::Object(obj) => obj
            .values()
            .for_each(|v| collect_variable_roots_in_value(v, refs, globals)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback_frontmatter_dependencies_preserve_explicit_reads() {
        let expr = parse("map(items, p => [p.name, local.p, fm.p, fm['p.name'], outer])").unwrap();
        let mut roots = Vec::new();
        collect_variable_roots(&expr, &mut roots);
        assert_eq!(roots, ["items", "p", "p.name", "outer"]);
    }

    use serde_json::json;

    /// [`interpolate_frontmatter_best_effort`] over a frontmatter whose values
    /// are all authored.
    fn best_effort_authored(
        frontmatter: &mut Frontmatter,
        context: &ComposeContext,
        defer_shell_pending: bool,
        resolution_context: Option<ResolutionContext>,
        exclude_keys: &HashSet<String>,
        name_coercion_keys: &[String],
    ) -> Result<FrontmatterInterpolationReport, MarkdownError> {
        let mut provenance = FrontmatterProvenance::all_authored(frontmatter);
        interpolate_frontmatter_best_effort(
            frontmatter,
            &mut provenance,
            context,
            defer_shell_pending,
            resolution_context,
            exclude_keys,
            name_coercion_keys,
            None,
        )
    }

    mod contains_interpolation_tests {
        use super::*;

        #[test]
        fn plain_string_returns_false() {
            assert!(!contains_interpolation(&json!("hello world")));
        }

        #[test]
        fn string_with_expression_returns_true() {
            assert!(contains_interpolation(&json!("{{ foo }}")));
        }

        #[test]
        fn nested_object_with_expression_returns_true() {
            assert!(contains_interpolation(
                &json!({"outer": {"inner": "{{ bar }}"}})
            ));
        }

        #[test]
        fn array_with_expression_returns_true() {
            assert!(contains_interpolation(&json!(["plain", "{{ x }}"])));
        }

        #[test]
        fn number_returns_false() {
            assert!(!contains_interpolation(&json!(42)));
        }

        #[test]
        fn bool_returns_false() {
            assert!(!contains_interpolation(&json!(true)));
        }

        #[test]
        fn null_returns_false() {
            assert!(!contains_interpolation(&json!(null)));
        }

        #[test]
        fn literal_returns_false() {
            assert!(!contains_interpolation(&json!("{{{ x }}}")));
        }
    }

    mod seed_state_tests {
        use super::*;
        use crate::markdown::compose::ComposeContext;

        fn test_context() -> ComposeContext {
            ComposeContext::fixed_for_testing()
        }

        #[test]
        fn simple_key_resolves() {
            let mut data = serde_json::Map::new();
            data.insert("base".to_string(), json!("/path"));
            let state = FrontmatterSeedState::new(data, test_context());
            assert_eq!(state.get("base"), Some(json!("/path")));
        }

        #[test]
        fn ctx_today_resolves() {
            let state = FrontmatterSeedState::new(serde_json::Map::new(), test_context());
            assert_eq!(state.get("ctx.today"), Some(json!("2024-06-15")));
        }

        #[test]
        fn env_resolves() {
            // A context's environment is whatever its request supplied.
            let mut ctx = test_context();
            ctx.env_mut().insert("HOME".to_string(), "/home/me".to_string());
            let state = FrontmatterSeedState::new(serde_json::Map::new(), ctx);
            assert_eq!(state.get("env.HOME"), Some(json!("/home/me")));
        }

        #[test]
        fn env_missing_returns_none() {
            let state = FrontmatterSeedState::new(serde_json::Map::new(), test_context());
            assert_eq!(state.get("env.NONEXISTENT_VAR_12345"), None);
        }

        #[test]
        fn dotted_path_resolves_nested() {
            let mut data = serde_json::Map::new();
            data.insert("meta".to_string(), json!({"author": "Alice"}));
            let state = FrontmatterSeedState::new(data, test_context());
            assert_eq!(state.get("meta.author"), Some(json!("Alice")));
        }

        #[test]
        fn missing_key_returns_none() {
            let state = FrontmatterSeedState::new(serde_json::Map::new(), test_context());
            assert_eq!(state.get("nonexistent"), None);
        }

        #[test]
        fn fm_namespace_resolves_against_seed_only() {
            let mut data = serde_json::Map::new();
            data.insert("build".to_string(), json!("seed-build"));
            data.insert("fm".to_string(), json!({ "child": "literal-fm" }));
            let state = FrontmatterSeedState::new(data, test_context());

            // fm.<path> resolves a seed property.
            assert_eq!(state.get("fm.build"), Some(json!("seed-build")));

            // bare fm returns the whole seed object.
            let obj = state.get("fm").expect("bare fm resolves");
            assert!(obj.is_object());
            assert_eq!(obj.get("build"), Some(&json!("seed-build")));

            // a literal property named `fm` is reached as fm.fm.
            assert_eq!(state.get("fm.fm.child"), Some(json!("literal-fm")));

            // missing fm.* values do not fall back to ctx.*.
            assert_eq!(state.get("ctx.today"), Some(json!("2024-06-15")));
            assert_eq!(state.get("fm.today"), None);
        }

        #[test]
        fn resolution_context_defaults_to_none() {
            let state = FrontmatterSeedState::new(serde_json::Map::new(), test_context());
            assert!(state.resolution_context().is_none());
        }

        #[test]
        fn get_string_returns_empty_for_missing() {
            let state = FrontmatterSeedState::new(serde_json::Map::new(), test_context());
            assert_eq!(state.get_string("nonexistent"), "");
        }

        #[test]
        fn get_string_coerces_number() {
            let mut data = serde_json::Map::new();
            data.insert("count".to_string(), json!(42));
            let state = FrontmatterSeedState::new(data, test_context());
            assert_eq!(state.get_string("count"), "42");
        }

        #[test]
        fn get_string_coerces_named_object_when_key_is_set() {
            let mut data = serde_json::Map::new();
            data.insert("state".to_string(), json!({ "name": "alpha", "index": 1 }));
            let state = FrontmatterSeedState::new(data, test_context())
                .with_name_coercion_keys(vec!["state".to_string()]);
            // Inline string context renders the `name` field.
            assert_eq!(state.get_string("state"), "alpha");
            // Typed lookup keeps the object.
            assert_eq!(
                state.get("state"),
                Some(json!({ "name": "alpha", "index": 1 }))
            );
        }

        #[test]
        fn get_string_named_object_without_keys_renders_json() {
            let value = json!({ "name": "alpha", "index": 1 });
            let mut data = serde_json::Map::new();
            data.insert("state".to_string(), value.clone());
            let state = FrontmatterSeedState::new(data, test_context());
            assert_eq!(state.get_string("state"), value.to_string());
        }
    }

    mod interpolate_frontmatter_tests {
        use super::*;
        use crate::markdown::compose::ComposeContext;
        use crate::markdown::frontmatter::Frontmatter;

        fn test_context() -> ComposeContext {
            ComposeContext::fixed_for_testing()
        }

        fn fm_from_json(data: serde_json::Value) -> Frontmatter {
            let map: crate::markdown::types::FrontmatterMap = match data {
                Value::Object(obj) => obj.into_iter().collect(),
                _ => Default::default(),
            };
            Frontmatter::from_map(map)
        }

        #[test]
        fn spec_example() {
            let mut fm = fm_from_json(json!({
                "base": "/path/to/something",
                "spec": "{{base}}/spec.md",
                "plan": "{{base}}/plan.md"
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(report.replacements, 2);
            assert_eq!(
                fm.as_map().get("spec"),
                Some(&json!("/path/to/something/spec.md"))
            );
            assert_eq!(
                fm.as_map().get("plan"),
                Some(&json!("/path/to/something/plan.md"))
            );
            // base is unchanged
            assert_eq!(fm.as_map().get("base"), Some(&json!("/path/to/something")));
        }

        /// Frontmatter mirroring the `review-feature.md` shape that surfaced the
        /// pre-flight "command not pre-approved" bug:
        ///
        /// - `dir` is a shell-pending `$(...)` directive whose template
        ///   (`{{ spec || design }}`) is transitively blocked, so it resolves
        ///   only in the post-main fallback pass;
        /// - `iteration` invokes the `frontmatter()` filesystem function, which
        ///   errors in a context-free pass (`resolution_context = None`).
        fn review_feature_shape() -> Frontmatter {
            fm_from_json(json!({
                "spec": "fixes/x/spec.md",
                "dir": "$(dirname '{{ spec || design }}')",
                "design": "{{ file_exists(dir + '/design.md') ? dir + '/design.md' : null }}",
                "iteration": "{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') + 1 : 1 }}",
            }))
        }

        #[test]
        fn best_effort_resolves_shell_pending_when_unrelated_key_errors() {
            // Regression: a context-requiring key (`iteration` -> `frontmatter()`)
            // errors in the context-free pre-flight pass, but that must NOT abort
            // before the fallback pass resolves the shell-pending `dir`. The
            // command collector relies on `dir` reaching its final shape so the
            // approval set matches what execution runs.
            let mut fm = review_feature_shape();
            best_effort_authored(&mut fm, &test_context(), true, None, &HashSet::new(), &[])                .expect("best-effort tolerates the per-key error");

            // `dir`'s `{{ spec || design }}` is fully resolved — no template left.
            assert_eq!(
                fm.as_map().get("dir"),
                Some(&json!("$(dirname 'fixes/x/spec.md')")),
                "shell-pending dir must resolve via the fallback pass"
            );
            // The unrelated context-requiring key is left untouched (its real
            // error is surfaced later by the context-bearing execution pass).
            assert_eq!(
                fm.as_map().get("iteration"),
                Some(&json!(
                    "{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') + 1 : 1 }}"
                )),
                "context-requiring key stays unresolved in best-effort mode"
            );
        }

        #[test]
        fn best_effort_does_not_finalize_command_depending_on_errored_key() {
            // Regression (review-4): a context-requiring key (`exists` ->
            // `file_exists`) errors in the context-free best-effort pass. A
            // sibling shell-pending `$(...)` command interpolates that key
            // (`{{ exists }}`). The best-effort pass must NOT substitute the
            // errored key as empty/undefined — doing so would collect
            // `$(echo '')` into the approval set while execution runs
            // `$(echo 'true')`. The command must keep its raw template so the
            // collector can reject it as a dynamic shape rather than approving a
            // value execution will never produce.
            let mut fm = fm_from_json(json!({
                "exists": "{{ file_exists('existing.md') }}",
                "cmd": "$(echo '{{ exists }}')",
            }));
            best_effort_authored(&mut fm, &test_context(), true, None, &HashSet::new(), &[])                .expect("best-effort tolerates the per-key error");

            // The errored key is left untouched (its real error surfaces later
            // with a resolution context).
            assert_eq!(
                fm.as_map().get("exists"),
                Some(&json!("{{ file_exists('existing.md') }}")),
                "context-requiring key stays unresolved in best-effort mode"
            );
            // The dependent command is NOT finalized with an empty `exists` —
            // its template survives verbatim rather than collapsing to
            // `$(echo '')`.
            assert_eq!(
                fm.as_map().get("cmd"),
                Some(&json!("$(echo '{{ exists }}')")),
                "command depending on an errored key must not substitute it as empty"
            );
        }

        #[test]
        fn best_effort_defers_transitive_dependent_of_errored_key() {
            // The errored-dependency deferral is transitive: `mid` references the
            // errored `exists`, and `cmd` references `mid`. Neither `mid` nor the
            // `$(...)` command may finalize against the missing value.
            let mut fm = fm_from_json(json!({
                "exists": "{{ file_exists('existing.md') }}",
                "mid": "{{ exists }}-suffix",
                "cmd": "$(echo '{{ mid }}')",
            }));
            best_effort_authored(&mut fm, &test_context(), true, None, &HashSet::new(), &[])                .expect("best-effort tolerates the per-key error");

            assert_eq!(
                fm.as_map().get("mid"),
                Some(&json!("{{ exists }}-suffix")),
                "transitive dependent of an errored key must stay unresolved"
            );
            assert_eq!(
                fm.as_map().get("cmd"),
                Some(&json!("$(echo '{{ mid }}')")),
                "command transitively depending on an errored key must not finalize"
            );
        }

        #[test]
        fn plain_interpolate_aborts_when_unrelated_key_errors() {
            // The non-resilient variant must still propagate the per-key error
            // (so the execution pipeline surfaces it). This guards against the
            // best-effort behavior accidentally leaking into the default path.
            let mut fm = review_feature_shape();
            let result = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]);
            let err = match result {
                Ok(_) => panic!("plain variant must abort on the context-requiring key error"),
                Err(e) => e,
            };
            assert!(
                err.to_string().contains("frontmatter"),
                "error should name the failing filesystem function; got: {err}"
            );
            // Because the pass aborted before the fallback, `dir` is left raw —
            // exactly the state that produced the spurious approval mismatch.
            assert_eq!(
                fm.as_map().get("dir"),
                Some(&json!("$(dirname '{{ spec || design }}')")),
                "aborted pass leaves dir's template unresolved"
            );
        }

        #[test]
        fn best_effort_matches_plain_when_no_key_errors() {
            // With no context-requiring key, best-effort and plain must agree:
            // best-effort only changes behavior on a per-key evaluation error.
            let make = || {
                fm_from_json(json!({
                    "spec": "fixes/x/spec.md",
                    "dir": "$(dirname '{{ spec || design }}')",
                    "design": "{{ file_exists(dir + '/design.md') ? dir + '/design.md' : null }}",
                }))
            };
            let mut a = make();
            let mut b = make();
            interpolate_frontmatter(&mut a, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();
            best_effort_authored(&mut b, &test_context(), true, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(a.as_map().get("dir"), b.as_map().get("dir"));
            assert_eq!(
                a.as_map().get("dir"),
                Some(&json!("$(dirname 'fixes/x/spec.md')"))
            );
        }

        #[test]
        fn no_templated_keys_returns_zero() {
            let mut fm = fm_from_json(json!({
                "title": "Hello",
                "count": 42
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(report.replacements, 0);
        }

        /// F11 worklist correctness at scale: a wide fan-out (many keys off one
        /// base) plus a deep dependency chain (each key referencing the prior)
        /// must all resolve in dependency order — the incremental dependency
        /// counts + reverse edges must reach every key.
        #[test]
        fn wide_and_deep_graph_resolves_in_dependency_order() {
            let mut obj = serde_json::Map::new();
            obj.insert("base".into(), json!("/root"));
            // Wide fan-out: 20 keys each depending only on `base`.
            for i in 0..20 {
                obj.insert(format!("wide_{i:02}"), json!(format!("{{{{base}}}}/w{i:02}")));
            }
            // Deep chain: chain_00 -> base, chain_N -> chain_{N-1}.
            obj.insert("chain_00".into(), json!("{{base}}"));
            for i in 1..=15 {
                obj.insert(format!("chain_{i:02}"), json!(format!("{{{{chain_{:02}}}}}/l{i}", i - 1)));
            }
            let mut fm = fm_from_json(Value::Object(obj));

            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[])
                .unwrap();

            assert_eq!(fm.as_map().get("wide_00"), Some(&json!("/root/w00")));
            assert_eq!(fm.as_map().get("wide_19"), Some(&json!("/root/w19")));
            // The deepest chain link only resolves if every prior link did.
            assert_eq!(
                fm.as_map().get("chain_15"),
                Some(&json!("/root/l1/l2/l3/l4/l5/l6/l7/l8/l9/l10/l11/l12/l13/l14/l15"))
            );
        }

        /// F11 termination: a self-referential templated key must not loop the
        /// fixpoint forever. Its dependency count never reaches zero, so it is
        /// left for the fallback pass, where it resolves against the (still
        /// absent) seed value — i.e. to empty — exactly as before.
        #[test]
        fn self_referential_key_terminates_and_resolves_empty() {
            let mut fm = fm_from_json(json!({ "a": "{{a}}/tail" }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[])
                .unwrap();
            assert_eq!(fm.as_map().get("a"), Some(&json!("/tail")));
        }

        /// F11 termination: a mutual cycle (`a` ⇄ `b`) never satisfies the main
        /// sweep's dependency counts, so both keys fall through to the fallback
        /// pass and resolve against each other's absent seed values (empty)
        /// without hanging.
        #[test]
        fn mutual_cycle_terminates_without_hang() {
            let mut fm = fm_from_json(json!({ "a": "A{{b}}", "b": "B{{a}}" }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[])
                .unwrap();
            // Deterministic fallback order (map insertion): both resolve, no raw
            // template survives, and the run terminates.
            let a = fm.as_map().get("a").and_then(|v| v.as_str()).unwrap();
            let b = fm.as_map().get("b").and_then(|v| v.as_str()).unwrap();
            assert!(!a.contains("{{"), "a left raw: {a}");
            assert!(!b.contains("{{"), "b left raw: {b}");
        }

        #[test]
        fn nested_object_rewrite() {
            let mut fm = fm_from_json(json!({
                "base": "/docs",
                "metadata": {
                    "home": "{{base}}/home",
                    "owner": "Alice"
                }
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(report.replacements, 1);
            let meta = fm.as_map().get("metadata").unwrap();
            assert_eq!(meta.get("home"), Some(&json!("/docs/home")));
            assert_eq!(meta.get("owner"), Some(&json!("Alice")));
        }

        #[test]
        fn array_rewrite() {
            let mut fm = fm_from_json(json!({
                "base": "/root",
                "paths": ["{{base}}/a", "{{base}}/b"]
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(report.replacements, 2);
            let paths = fm.as_map().get("paths").unwrap().as_array().unwrap();
            assert_eq!(paths[0], json!("/root/a"));
            assert_eq!(paths[1], json!("/root/b"));
        }

        #[test]
        fn missing_variable_resolves_to_empty() {
            let mut fm = fm_from_json(json!({
                "spec": "{{missing}}/spec.md"
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(report.replacements, 1);
            assert_eq!(fm.as_map().get("spec"), Some(&json!("/spec.md")));
        }

        #[test]
        fn ctx_lookup() {
            let mut fm = fm_from_json(json!({
                "date": "{{ctx.today}}"
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(report.replacements, 1);
            assert_eq!(fm.as_map().get("date"), Some(&json!("2024-06-15")));
        }

        #[test]
        fn valid_ctx_vars_in_frontmatter_do_not_warn() {
            // Regression: frontmatter interpolation ran through
            // `FrontmatterSeedState`, which did not override
            // `is_valid_context_variable`, so the trait default (`false`) flagged
            // every `ctx.*` reference in frontmatter as unknown — even catalog
            // variables like `ctx.area`. The catalog-backed suggester then
            // suggested the same name back ("unknown context variable 'ctx.area'
            // — did you mean: area"). The body path was unaffected because it
            // validates against the catalog via `EffectiveState`.
            let mut fm = fm_from_json(json!({
                "review_file": "{{ctx.area}}/review.md",
                "summary": "{{ctx.current_package_area}}"
            }));
            let context = ComposeContext::fixed_for_testing_with([
                ("area", json!("darkmatter")),
                ("current_package_area", json!("darkmatter")),
            ]);
            let report =
                interpolate_frontmatter(&mut fm, &context, ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert!(
                !report
                    .warnings
                    .iter()
                    .any(|w| w.message.contains("unknown context variable")),
                "valid ctx.* vars must not warn, got: {:?}",
                report.warnings
            );
        }

        #[test]
        fn unknown_ctx_var_in_frontmatter_still_warns() {
            // The override must not blanket-approve every `ctx.*`: a genuine typo
            // still warns and suggests the nearest catalog variable.
            let mut fm = fm_from_json(json!({
                "review_file": "{{ctx.aera}}/review.md"
            }));
            let report =
                interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            let warning = report
                .warnings
                .iter()
                .find(|w| w.message.contains("unknown context variable"))
                .expect("typo'd ctx.* must warn");
            assert!(
                warning.message.contains("ctx.aera"),
                "warning should name the offending reference, got: {}",
                warning.message
            );
            assert!(
                warning.message.contains("did you mean: area"),
                "warning should suggest the nearest catalog variable, got: {}",
                warning.message
            );
        }

        #[test]
        fn chained_reference_resolved_incrementally() {
            // spec is templated but resolved before plan, so plan can reference spec
            let mut fm = fm_from_json(json!({
                "base": "/root",
                "spec": "{{base}}/spec.md",
                "plan": "{{spec}}.plan.md"
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("spec"), Some(&json!("/root/spec.md")));
            assert_eq!(
                fm.as_map().get("plan"),
                Some(&json!("/root/spec.md.plan.md"))
            );
            assert!(report.replacements >= 2);
        }

        #[test]
        fn unknown_function_errors_instead_of_leaking_raw_template() {
            // Regression: an unknown function used to be demoted to a warning
            // in non-fail-fast mode, leaving the raw `{{ … }}` text in
            // `review` to poison the downstream `review_path` file reference.
            let mut fm = fm_from_json(json!({
                "spec": "features/x/spec.md",
                "review": "{{ unknown_fn(spec) + '/review.md' }}",
                "review_path": "@area/{{review}}"
            }));
            let result = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]);
            let Err(err) = result else {
                panic!("unknown function must abort interpolation");
            };
            assert!(err.to_string().contains("Unknown function: unknown_fn"));
        }

        #[test]
        fn malformed_whole_value_returns_error() {
            let mut fm = fm_from_json(json!({
                "bad": "{{ > invalid }}"
            }));
            let result = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]);
            assert!(result.is_err());
        }

        #[test]
        fn whole_value_parse_failure_is_fatal_without_fail_fast() {
            // A frontmatter value that is exactly one malformed `{{ … }}` is
            // executable state: it must abort composition on a parse failure
            // even when fail_fast is off, instead of leaking the raw template
            // downstream. The receiving key is captured as structured scope (no
            // prose prefix), and the typed cause is a parse error.
            use crate::markdown::compose::expression::ExpressionError;

            let mut fm = fm_from_json(json!({
                "bad": "{{ > invalid }}"
            }));
            let result = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]);
            let Err(err) = result else {
                panic!("malformed whole-value interpolation must abort");
            };
            let MarkdownError::Interpolation { key, cause, .. } = &err else {
                panic!("expected Interpolation error, got: {err:?}");
            };
            assert_eq!(key.as_deref(), Some("bad"), "error must capture the key");
            assert!(
                matches!(cause.as_ref(), ExpressionError::Parse(_)),
                "cause must be a parse error, got: {cause:?}"
            );
        }

        #[test]
        fn mixed_malformed_interpolation_is_fatal() {
            // Mixed text is not whole-value state, but it is still part of the
            // document: a span that cannot parse fails the pass, scoped to its
            // key, instead of warning and leaving the raw span in place.
            use crate::markdown::compose::expression::ExpressionError;

            let mut fm = fm_from_json(json!({
                "note": "prefix {{ > invalid }}"
            }));
            let Err(err) =
                interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[])
            else {
                panic!("a malformed mixed-text span must abort frontmatter interpolation");
            };
            let MarkdownError::Interpolation { key, cause, .. } = &err else {
                panic!("expected Interpolation error, got: {err:?}");
            };
            assert_eq!(key.as_deref(), Some("note"));
            assert!(matches!(cause.as_ref(), ExpressionError::Parse(_)), "cause: {cause:?}");
        }

        #[test]
        fn mixed_unevaluatable_interpolation_is_fatal() {
            let mut fm = fm_from_json(json!({
                "note": "min is {{ min(1) }}"
            }));
            let Err(err) =
                interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[])
            else {
                panic!("an unevaluatable mixed-text span must abort frontmatter interpolation");
            };
            let MarkdownError::Interpolation { key, .. } = &err else {
                panic!("expected Interpolation error, got: {err:?}");
            };
            assert_eq!(key.as_deref(), Some("note"));
        }

        #[test]
        fn best_effort_keeps_mixed_text_failures_lenient() {
            // Preflight discovery is not output: a bad span stays in place and
            // the key's other spans still resolve.
            let mut fm = fm_from_json(json!({
                "name": "x",
                "note": "{{ name }} {{ > invalid }}"
            }));
            let report = best_effort_authored(
                &mut fm,
                &test_context(),
                false,
                None,
                &HashSet::new(),
                &[],
            )
            .unwrap();
            assert_eq!(report.warnings.len(), 1, "warnings: {:?}", report.warnings);
            assert_eq!(fm.as_map().get("note"), Some(&json!("x {{ > invalid }}")));
        }

        #[test]
        fn whole_value_array_reference_preserves_typed_value() {
            // Decision: a whole-value `{{ expr }}` keeps its evaluated JSON type
            // for arrays and objects too (not just scalars). A reference to a
            // seed array resolves to that typed array rather than a stringified
            // form.
            let mut fm = fm_from_json(json!({
                "tags": ["a", "b"],
                "copy": "{{ tags }}",
            }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("copy"), Some(&json!(["a", "b"])));
        }

        #[test]
        fn defer_shell_pending_leaves_dependent_keys_unresolved() {
            let mut fm = fm_from_json(json!({
                "pwd": "$(pwd)",
                "uname": "$(uname)",
                "combined": "cwd is {{pwd}} and os is {{uname}}",
                "plain": "literal"
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();
            // combined depends on shell-pending keys, so it stays templated.
            assert_eq!(
                fm.as_map().get("combined"),
                Some(&json!("cwd is {{pwd}} and os is {{uname}}"))
            );
            // shell-pending values are untouched.
            assert_eq!(fm.as_map().get("pwd"), Some(&json!("$(pwd)")));
            assert_eq!(fm.as_map().get("uname"), Some(&json!("$(uname)")));
            assert_eq!(report.replacements, 0);
        }

        #[test]
        fn defer_shell_pending_defers_transitive_dependents() {
            // Regression: `review_path` reaches the shell-pending `dir` only
            // through `review`. The fallback pass used to finalize `review_path`
            // against an empty `review`, yielding "@area/" before shell
            // expansion ever ran. Both `review` (direct) and `review_path`
            // (transitive) must stay deferred in the first pass.
            let mut fm = fm_from_json(json!({
                "spec": "features/x/spec.md",
                "iteration": 1,
                "dir": "$(dirname '{{spec}}')",
                "review": "{{ dir + '/review-' + iteration + '.md' }}",
                "review_path": "@area/{{review}}"
            }));

            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(
                fm.as_map().get("review"),
                Some(&json!("{{ dir + '/review-' + iteration + '.md' }}"))
            );
            assert_eq!(
                fm.as_map().get("review_path"),
                Some(&json!("@area/{{review}}"))
            );

            // Simulate frontmatter shell expansion producing a concrete dir.
            fm.as_map_mut()
                .insert("dir".to_string(), json!("features/x"));

            // Second pass resolves the whole chain against the expanded value.
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(
                fm.as_map().get("review"),
                Some(&json!("features/x/review-1.md"))
            );
            assert_eq!(
                fm.as_map().get("review_path"),
                Some(&json!("@area/features/x/review-1.md"))
            );
            assert!(report.replacements >= 2);
        }

        #[test]
        fn fallback_with_truthy_seed_does_not_shell_block_primary_key() {
            let mut fm = fm_from_json(json!({
                "spec": "features/example/spec.md",
                "dir": "$(dirname '{{spec || design}}')",
                "design": "{{ file_exists(dir + '/design.md') ? dir + '/design.md' : null }}"
            }));

            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();

            assert_eq!(
                fm.as_map().get("dir"),
                Some(&json!("$(dirname 'features/example/spec.md')"))
            );
            assert_eq!(
                fm.as_map().get("design"),
                Some(&json!(
                    "{{ file_exists(dir + '/design.md') ? dir + '/design.md' : null }}"
                ))
            );
        }

        #[test]
        fn defer_shell_pending_resolves_after_shell_values_become_concrete() {
            let mut fm = fm_from_json(json!({
                "pwd": "$(pwd)",
                "combined": "cwd is {{pwd}}"
            }));
            // First pass: defer because pwd is shell-pending.
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("combined"), Some(&json!("cwd is {{pwd}}")));

            // Simulate frontmatter shell expansion completing.
            fm.as_map_mut()
                .insert("pwd".to_string(), json!("/real/path"));

            // Second pass: pwd is now concrete (no longer starts with `$(`).
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(
                fm.as_map().get("combined"),
                Some(&json!("cwd is /real/path"))
            );
            assert_eq!(report.replacements, 1);
        }

        #[test]
        fn whole_value_interpolation_preserves_scalar_type() {
            // A frontmatter value that is exactly one `{{ expr }}` keeps its
            // scalar type (bool/number/null) instead of stringifying. Mixed
            // text and string results stay strings.
            let mut fm = fm_from_json(json!({
                "b": "{{ false }}",
                "n": "{{ 1 + 1 }}",
                "nul": "{{ null }}",
                "s": "{{ 'x' }}",
                "mixed": "prefix {{ false }}",
            }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();

            let map = fm.as_map();
            assert_eq!(map.get("b"), Some(&json!(false)));
            assert_eq!(map.get("n"), Some(&json!(2)));
            assert_eq!(map.get("nul"), Some(&Value::Null));
            assert_eq!(map.get("s"), Some(&json!("x")));
            assert_eq!(map.get("mixed"), Some(&json!("prefix false")));
        }

        #[test]
        fn read_side_functions_resolve_with_context_pre_shell_pass() {
            // The pre-shell pass (`defer_shell_pending = true`) carries the
            // resolution context, so read-side functions resolve in frontmatter.
            let dir = tempfile::TempDir::new().unwrap();
            std::fs::write(dir.path().join("spec.md"), "# Spec").unwrap();
            let ctx = ResolutionContext::at(dir.path().to_path_buf());

            let mut fm = fm_from_json(json!({
                "exists": "{{ file_exists('spec.md') }}",
                "missing": "{{ file_exists('nope.md') }}",
                "abs": "{{ absolute('spec.md') }}",
                "rel": "{{ relative('spec.md') }}",
            }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, Some(ctx), &HashSet::new(), &[]).unwrap();

            assert_eq!(fm.as_map().get("exists"), Some(&json!(true)));
            assert_eq!(fm.as_map().get("missing"), Some(&json!(false)));
            assert_eq!(
                fm.as_map().get("abs"),
                Some(&json!(
                    dir.path().join("spec.md").to_string_lossy().to_string()
                ))
            );
            assert_eq!(fm.as_map().get("rel"), Some(&json!("spec.md")));
        }

        #[test]
        fn read_side_functions_resolve_with_context_post_shell_pass() {
            // The post-shell pass (`defer_shell_pending = false`) carries the
            // same resolution context.
            let dir = tempfile::TempDir::new().unwrap();
            std::fs::write(dir.path().join("spec.md"), "# Spec").unwrap();
            let ctx = ResolutionContext::at(dir.path().to_path_buf());

            let mut fm = fm_from_json(json!({
                "exists": "{{ file_exists('spec.md') }}",
                "abs": "{{ absolute('spec.md') }}",
                "rel": "{{ relative('spec.md') }}",
            }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, Some(ctx), &HashSet::new(), &[]).unwrap();

            assert_eq!(fm.as_map().get("exists"), Some(&json!(true)));
            assert_eq!(
                fm.as_map().get("abs"),
                Some(&json!(
                    dir.path().join("spec.md").to_string_lossy().to_string()
                ))
            );
            assert_eq!(fm.as_map().get("rel"), Some(&json!("spec.md")));
        }

        #[test]
        fn read_side_functions_unavailable_without_context() {
            // Without a resolution context, read-side functions fail to evaluate
            // (the recoverable "requires a document resolution context" error),
            // which aborts interpolation rather than silently leaking.
            let mut fm = fm_from_json(json!({
                "exists": "{{ file_exists('spec.md') }}",
            }));
            let result = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]);
            assert!(result.is_err());
        }

        #[test]
        fn fm_root_dependency_orders_like_bare_name() {
            // `{{ fm.a }}` must wait for the templated key `a` exactly as a bare
            // `{{ a }}` reference would (Decision C).
            let mut fm = fm_from_json(json!({
                "base": "/root",
                "a": "{{ base }}/spec.md",
                "b": "{{ fm.a }}",
            }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("a"), Some(&json!("/root/spec.md")));
            assert_eq!(fm.as_map().get("b"), Some(&json!("/root/spec.md")));
        }

        #[test]
        fn defer_shell_pending_false_resolves_against_literal_shell_text() {
            let mut fm = fm_from_json(json!({
                "pwd": "$(pwd)",
                "combined": "cwd is {{pwd}}"
            }));
            // With defer disabled, the literal `$(pwd)` flows through.
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("combined"), Some(&json!("cwd is $(pwd)")));
            assert_eq!(report.replacements, 1);
        }

        #[test]
        fn pure_literal_is_converted_after_final_pass() {
            let mut fm = fm_from_json(json!({
                "title": "{{{ name }}}"
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("title"), Some(&json!("{{ name }}")));
            assert_eq!(report.replacements, 0);
        }

        #[test]
        fn literal_containing_expression_is_not_evaluated() {
            let mut fm = fm_from_json(json!({
                "x": "replaced",
                "title": "{{{ {{ x }} }}}"
            }));
            let report = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("title"), Some(&json!("{{ {{ x }} }}")));
            assert_eq!(report.replacements, 0);
        }

        #[test]
        fn literal_in_templated_value_survives_deferral_and_converts_after_second_pass() {
            // Simulate a document with shell-pending value and a templated key
            // that also contains a literal.
            let mut fm = fm_from_json(json!({
                "y": "$(echo hi)",
                "greeting": "{{{ x }}} {{ y }}"
            }));

            // First pass: shell-pending `y` defers `greeting`; literal untouched.
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, true, None, &HashSet::new(), &[]).unwrap();
            assert_eq!(fm.as_map().get("greeting"), Some(&json!("{{{ x }}} {{ y }}")));

            // Simulate frontmatter shell expansion completing.
            fm.as_map_mut().insert("y".to_string(), json!("hi"));

            // Second pass: resolve expression and convert literal.
            let report = interpolate_frontmatter(
                &mut fm,
                &test_context(),
                ExpressionFailurePolicy::Strict,
                false,
                None,
                &HashSet::new(),
                &[],
            )
            .unwrap();
            assert_eq!(fm.as_map().get("greeting"), Some(&json!("{{ x }} hi")));
            assert_eq!(report.replacements, 1);
        }
    }

    /// DM1 / DM1a tests: excluding top-level keys from frontmatter interpolation.
    mod exclude_keys_tests {
        use super::*;
        use crate::markdown::compose::ComposeContext;
        use crate::markdown::frontmatter::Frontmatter;

        fn test_context() -> ComposeContext {
            ComposeContext::fixed_for_testing()
        }

        fn fm_from_json(data: serde_json::Value) -> Frontmatter {
            let map: crate::markdown::types::FrontmatterMap = match data {
                Value::Object(obj) => obj.into_iter().collect(),
                _ => Default::default(),
            };
            Frontmatter::from_map(map)
        }

        fn empty_exclude() -> HashSet<String> {
            HashSet::new()
        }

        // ── DM1: excluded key is left raw ───────────────────────────

        #[test]
        fn excluded_key_left_raw_for_interpolation() {
            let mut fm = fm_from_json(json!({
                "base": "/root",
                "failure": "{{base}}/failed"
            }));
            let exclude = ["failure"].into_iter().map(String::from).collect::<HashSet<_>>();
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[]).unwrap();
            // The excluded key keeps its raw `{{ }}` span.
            assert_eq!(
                fm.as_map().get("failure"),
                Some(&json!("{{base}}/failed")),
                "excluded key must survive raw"
            );
            // The non-excluded seed key is unaffected (it has no interpolation).
            assert_eq!(fm.as_map().get("base"), Some(&json!("/root")));
        }

        #[test]
        fn excluded_key_left_raw_for_whole_value_expansion() {
            let mut fm = fm_from_json(json!({
                "area": "docs",
                "failure": "{{ area }}"
            }));
            let exclude = ["failure"].into_iter().map(String::from).collect::<HashSet<_>>();
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[]).unwrap();
            // A whole-value `{{ area }}` would normally resolve to "docs" (typed
            // string), but as an excluded key it must stay raw.
            assert_eq!(
                fm.as_map().get("failure"),
                Some(&json!("{{ area }}")),
                "whole-value expansion must be skipped for excluded keys"
            );
        }

        /// The caller evaluates an excluded key itself, so its literal escape
        /// must reach that caller still meaning "literal"; a pass-1 rewrite to
        /// `{{ title }}` would hand it an expression instead.
        #[test]
        fn excluded_key_keeps_triple_brace_escape_as_authored() {
            let mut fm = fm_from_json(json!({
                "title": "probe",
                "note": "N=[{{{ title }}}]",
                "initialize": {
                    "stderr": "A=[{{{ title }}}]",
                    "set": { "stored": "{{{ title }}}" }
                }
            }));
            let exclude = ["initialize"].into_iter().map(String::from).collect::<HashSet<_>>();
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[]).unwrap();
            assert_eq!(
                fm.as_map().get("initialize"),
                Some(&json!({
                    "stderr": "A=[{{{ title }}}]",
                    "set": { "stored": "{{{ title }}}" }
                })),
            );
            // An ordinary key still converts its escape to literal text.
            assert_eq!(fm.as_map().get("note"), Some(&json!("N=[{{ title }}]")));
        }

        #[test]
        fn non_excluded_key_still_resolves_normally() {
            let mut fm = fm_from_json(json!({
                "base": "/root",
                "failure": "{{base}}/failed",
                "summary": "{{base}}/summary"
            }));
            let exclude = ["failure"].into_iter().map(String::from).collect::<HashSet<_>>();
            let report =
                interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[]).unwrap();
            // Non-excluded templated key still resolves.
            assert_eq!(fm.as_map().get("summary"), Some(&json!("/root/summary")));
            // Excluded key stays raw.
            assert_eq!(fm.as_map().get("failure"), Some(&json!("{{base}}/failed")));
            // Only one replacement (summary), not two.
            assert_eq!(report.replacements, 1);
        }

        #[test]
        fn excluded_value_object_type_preserved() {
            let mut fm = fm_from_json(json!({
                "initialize": {
                    "say": "hello {{base}}",
                    "notify": true
                },
                "base": "world"
            }));
            let exclude = ["initialize"].into_iter().map(String::from).collect::<HashSet<_>>();
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[]).unwrap();
            // The excluded key preserves its object shape with raw spans intact.
            let init = fm.as_map().get("initialize").expect("initialize present");
            assert!(init.is_object(), "object type preserved");
            assert_eq!(init.get("say"), Some(&json!("hello {{base}}")));
            assert_eq!(init.get("notify"), Some(&json!(true)));
        }

        #[test]
        fn excluded_value_array_type_preserved() {
            let mut fm = fm_from_json(json!({
                "steps": ["{{base}}", "literal"],
                "base": "root"
            }));
            let exclude = ["steps"].into_iter().map(String::from).collect::<HashSet<_>>();
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[]).unwrap();
            let steps = fm.as_map().get("steps").expect("steps present");
            assert!(steps.is_array(), "array type preserved");
            assert_eq!(steps.get(0), Some(&json!("{{base}}")));
            assert_eq!(steps.get(1), Some(&json!("literal")));
        }

        #[test]
        fn empty_exclude_set_is_no_op() {
            let mut fm = fm_from_json(json!({
                "base": "/root",
                "spec": "{{base}}/spec.md"
            }));
            interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &empty_exclude(), &[]).unwrap();
            assert_eq!(fm.as_map().get("spec"), Some(&json!("/root/spec.md")));
        }

        // ── DM1a: composed key referencing a deferred key is rejected ──

        #[test]
        fn composed_key_referencing_deferred_bare_root_rejected() {
            let mut fm = fm_from_json(json!({
                "summary": "{{ failure.message }}",
                "failure": {
                    "message": "{{err.msg}}"
                }
            }));
            let exclude = ["failure"].into_iter().map(String::from).collect::<HashSet<_>>();
            let err = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[])
                .unwrap_err();
            let msg = err.to_string();
            assert!(
                msg.contains("summary"),
                "error names the composed key: {msg}"
            );
            assert!(
                msg.contains("failure"),
                "error names the deferred key: {msg}"
            );
        }

        #[test]
        fn composed_key_referencing_deferred_fm_namespace_rejected() {
            let mut fm = fm_from_json(json!({
                "summary": "{{ fm.failure.message }}",
                "failure": {
                    "message": "{{err.msg}}"
                }
            }));
            let exclude = ["failure"].into_iter().map(String::from).collect::<HashSet<_>>();
            let err = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[])
                .unwrap_err();
            let msg = err.to_string();
            assert!(msg.contains("summary"), "error names the composed key: {msg}");
            assert!(msg.contains("failure"), "error names the deferred key: {msg}");
        }

        #[test]
        fn composed_key_referencing_deferred_root_only_rejected() {
            // Bare `{{ failure }}` (root-only reference) should also be rejected.
            let mut fm = fm_from_json(json!({
                "echo": "{{ failure }}",
                "failure": "raw value"
            }));
            let exclude = ["failure"].into_iter().map(String::from).collect::<HashSet<_>>();
            let err = interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[])
                .unwrap_err();
            let msg = err.to_string();
            assert!(msg.contains("echo"), "error names the composed key: {msg}");
            assert!(msg.contains("failure"), "error names the deferred key: {msg}");
        }

        #[test]
        fn composed_key_not_referencing_deferred_key_unaffected() {
            let mut fm = fm_from_json(json!({
                "summary": "{{ base }}/summary",
                "base": "/root",
                "failure": "{{err.msg}}"
            }));
            let exclude = ["failure"].into_iter().map(String::from).collect::<HashSet<_>>();
            let report =
                interpolate_frontmatter(&mut fm, &test_context(), ExpressionFailurePolicy::Strict, false, None, &exclude, &[]).unwrap();
            // summary resolves normally (it does not reference the deferred key).
            assert_eq!(fm.as_map().get("summary"), Some(&json!("/root/summary")));
            assert_eq!(report.replacements, 1);
            // failure stays raw.
            assert_eq!(fm.as_map().get("failure"), Some(&json!("{{err.msg}}")));
        }
    }
}
