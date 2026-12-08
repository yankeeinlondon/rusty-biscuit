//! Effective state resolution for the compose pipeline.
//!
//! Merges frontmatter with external state to produce the effective state used
//! by replacement, interpolation, and condition stages.

use super::runtime::ComposeContext;
use super::ContextMergeDiagnostic;
use super::merge::CtxMergeError;
use super::shared_frontmatter::SharedFrontmatter;
use crate::markdown::compose::context::catalog::CONTEXT_VARIABLE_DESCRIPTORS;
use crate::markdown::frontmatter::MergeStrategy;
use serde_json::Value;
use std::collections::HashMap;

/// Which side of a [`deep_merge`] supplies the value when both sides hold a
/// non-object value for the same key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConflictWinner {
    /// The base (receiving) side's value wins.
    Base,
    /// The overlay (incoming) side's value wins.
    Overlay,
}

/// Deeply merges two JSON values.
///
/// `base` fixes key order at every depth: its keys keep their positions, and
/// overlay-only keys are appended in the overlay's order. `winner` only picks
/// which side's value survives a non-object conflict, so document precedence
/// never requires swapping the arguments (which would reorder the result).
/// When both values are objects, keys are merged recursively. A `null` on the
/// winning side means "not set" and yields to the other side's value.
pub(crate) fn deep_merge(base: &Value, overlay: &Value, winner: ConflictWinner) -> Value {
    match (base, overlay) {
        (Value::Object(base_obj), Value::Object(overlay_obj)) => {
            let mut merged = base_obj.clone();
            for (key, overlay_value) in overlay_obj {
                let next = match merged.get(key) {
                    Some(base_value) => deep_merge(base_value, overlay_value, winner),
                    None => overlay_value.clone(),
                };
                merged.insert(key.clone(), next);
            }
            Value::Object(merged)
        }
        _ => {
            let (winning, losing) = match winner {
                ConflictWinner::Base => (base, overlay),
                ConflictWinner::Overlay => (overlay, base),
            };
            if winning.is_null() {
                losing.clone()
            } else {
                winning.clone()
            }
        }
    }
}

/// `child`'s frontmatter over the state its caller hands it: the merge
/// composition applies to inherited frontmatter, for a reader that needs the
/// merged values without composing.
///
/// `child` wins every conflict and fixes key order at every depth; a mapping
/// takes only its missing or `null` leaves from `inherited`, and a `null` in
/// `child` yields.
pub fn inherit_beneath(child: &Value, inherited: &Value) -> Value {
    deep_merge(child, inherited, ConflictWinner::Base)
}

/// Deeply merges two JSON values, treating null in the overlay as a literal value.
///
/// Behaves like [`deep_merge`] except that an overlay of `Value::Null`
/// overrides the base (rather than being treated as "not set"). Arrays are
/// leaves: a higher layer array replaces the base array wholesale rather
/// than concatenating. This is the merge used when applying `::file`
/// directive `set=` / `set.NAME=` overrides so that callers can explicitly
/// set a frontmatter property to null.
pub(crate) fn deep_merge_override(base: &Value, overlay: &Value) -> Value {
    match (base, overlay) {
        (Value::Object(base_obj), Value::Object(overlay_obj)) => {
            let mut merged = base_obj.clone();
            for (key, overlay_value) in overlay_obj {
                let next = match merged.get(key) {
                    Some(base_value) => deep_merge_override(base_value, overlay_value),
                    None => overlay_value.clone(),
                };
                merged.insert(key.clone(), next);
            }
            Value::Object(merged)
        }
        _ => overlay.clone(),
    }
}

/// Applies three-layer frontmatter overrides from a `::file` transclusion directive.
///
/// Layers, from lowest to highest precedence:
///
/// 1. `base_fm` — the child file's authored frontmatter.
/// 2. `set_object` — the object-form payload from `set='{ … }'`, deep-merged onto the base.
/// 3. `set_properties` — each `set.NAME=<value>` pair, applied in order as single-key
///    overlays on top of the accumulator.
///
/// Object values deep-merge; arrays and scalars (including `null`) override the
/// lower layer. Ordering of `set_properties` is preserved so that last-write
/// semantics hold under permissive duplicate-handling mode.
pub(crate) fn apply_set_overrides(
    base_fm: &serde_json::Map<String, Value>,
    set_object: Option<&serde_json::Map<String, Value>>,
    set_properties: &[(String, Value)],
) -> serde_json::Map<String, Value> {
    let mut accumulator = Value::Object(base_fm.clone());

    if let Some(object_overlay) = set_object {
        accumulator = deep_merge_override(&accumulator, &Value::Object(object_overlay.clone()));
    }

    for (name, value) in set_properties {
        let mut single_key = serde_json::Map::with_capacity(1);
        single_key.insert(name.clone(), value.clone());
        accumulator = deep_merge_override(&accumulator, &Value::Object(single_key));
    }

    match accumulator {
        Value::Object(map) => map,
        _ => base_fm.clone(),
    }
}

/// Merges two `replace` maps with deep merge semantics.
///
/// Values from `overlay` take precedence on conflict; `base` fixes key order.
pub(crate) fn merge_replace_maps(
    base: Option<&serde_json::Map<String, Value>>,
    overlay: Option<&serde_json::Map<String, Value>>,
) -> serde_json::Map<String, Value> {
    let base = base.cloned().unwrap_or_default();
    let overlay = overlay.cloned().unwrap_or_default();
    match deep_merge(&Value::Object(base), &Value::Object(overlay), ConflictWinner::Overlay) {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    }
}

/// Coerces a named-object value to its `name` string in inline string context.
///
/// Returns `Some(name)` only when `path` exactly matches one of the
/// caller-supplied `keys` (so a dotted path such as `state.age` never matches
/// `state`), `value` is an object, and its `name` field is a string. Any other
/// shape returns `None`, leaving the normal scalar coercion in charge. This is
/// the opt-in hook behind [`ComposeOptions::with_name_coercion_keys`]; it is
/// applied on the inline `get_string` surfaces only, never on the typed `get`
/// path, so whole-value spans, dotted paths, and comparisons keep the object.
///
/// [`ComposeOptions::with_name_coercion_keys`]: super::ComposeOptions::with_name_coercion_keys
pub(crate) fn coerce_named_object(path: &str, value: &Value, keys: &[String]) -> Option<String> {
    if !keys.iter().any(|k| k == path) {
        return None;
    }
    match value {
        Value::Object(obj) => match obj.get("name") {
            Some(Value::String(name)) => Some(name.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Resolved state available to replacement and interpolation stages.
///
/// This struct holds the merged result of:
/// 1. Document frontmatter
/// 2. External state (if provided)
/// 3. Runtime context (accessible via `ctx.*` paths)
/// 4. Environment variables (accessible via `env.*` paths)
#[derive(Debug, Clone)]
pub struct EffectiveState {
    /// Merged frontmatter + external state. Shares its base with the
    /// [`SharedFrontmatter`] a builder was given when no merge was needed.
    data: SharedFrontmatter,

    /// Runtime context for `ctx.*` lookups.
    context: ComposeContext,

    /// Diagnostics from context capture and merge.
    ctx_diagnostics: Vec<ContextMergeDiagnostic>,

    /// Frontmatter keys whose object values render their `name` field when
    /// interpolated in inline string context. Empty by default; only the
    /// inline `get_string` path consults it.
    name_coercion_keys: Vec<String>,

    /// Alternate values used only when a side-effect-free variable/member/index
    /// path is rendered into Markdown body text.
    presentation_values: HashMap<String, Value>,

    /// The lazy `current` root and its per-expression memo.
    current: super::CurrentScope,

    /// The document's own `ctx` value. `build` replaces `data["ctx"]` with the
    /// materialized runtime context, so `fm.ctx` and bare `fm` read this
    /// instead.
    document_ctx: Option<Value>,
}

impl EffectiveState {
    /// Creates effective state by merging frontmatter with optional external state.
    ///
    /// ## Merge Behavior
    ///
    /// Frontmatter values win non-object conflicts, except that a frontmatter
    /// `null` yields to the external value. Frontmatter keys keep their
    /// authored positions; external-only keys are appended in external order.
    pub fn new(
        frontmatter: &serde_json::Map<String, Value>,
        external_state: Option<&Value>,
        context: ComposeContext,
    ) -> Self {
        let data: SharedFrontmatter = match external_state.and_then(Value::as_object) {
            Some(external_obj) => {
                let merged = deep_merge(
                    &Value::Object(frontmatter.clone()),
                    &Value::Object(external_obj.clone()),
                    ConflictWinner::Base,
                );
                match merged {
                    Value::Object(obj) => obj.into(),
                    _ => frontmatter.clone().into(),
                }
            }
            None => frontmatter.clone().into(),
        };

        Self {
            document_ctx: data.get("ctx").cloned(),
            data,
            context,
            ctx_diagnostics: Vec::new(),
            name_coercion_keys: Vec::new(),
            presentation_values: HashMap::new(),
            current: super::CurrentScope::default(),
        }
    }

    /// Returns context merge diagnostics.
    pub fn ctx_diagnostics(&self) -> &[ContextMergeDiagnostic] {
        &self.ctx_diagnostics
    }

    /// Looks up a value by path.
    ///
    /// Supports:
    /// - Simple keys: `"title"` -> frontmatter/state lookup
    /// - Nested keys: `"user.name"` -> nested object lookup
    /// - Context keys: `"ctx.today"` -> runtime context
    /// - Environment keys: `"env.HOME"` -> environment variable
    ///
    /// Returns `None` if the key doesn't exist or the path is invalid.
    pub fn get(&self, path: &str) -> Option<Value> {
        // `local` is bound only by a lexical scope, which wraps this lookup;
        // seen here it has no bindings and never reads a data key.
        if super::super::expression::is_local_path(path) {
            return None;
        }
        // The reserved lazy root — intercepted before every other surface, so no
        // frontmatter key, external-state key, or authored `ctx` entry can
        // shadow `current`.
        if let Some(resolved) = self.current.resolve(path, &self.context) {
            return resolved.ok().flatten();
        }

        // Reserved `fm` namespace — intercepted before normal key lookup, so
        // `fm.*` always reads the document, even for a reserved-looking key.
        if let Some(fm_path) = super::super::expression::fm_namespace::fm_namespace_path(path) {
            return self.get_fm(fm_path);
        }

        // The `ctx` and `env` namespaces, their exact roots included, so a
        // frontmatter key of either name is reachable only as `fm.<name>`.
        if let Some(ctx_key) = path.strip_prefix("ctx.") {
            return self.get_context_value(ctx_key);
        }
        if path == "ctx" {
            return self.data.get("ctx").cloned();
        }
        if let Some(env_key) = path.strip_prefix("env.") {
            return self.get_env_value(env_key);
        }
        if path == "env" {
            return Some(self.context.env_value());
        }

        // Everything else is a document property. A missing one is absent; it
        // never falls through to `ctx` (`repo` and `ctx.repo` are different
        // names).
        self.get_nested_value(path)
    }

    /// The document's own value at an `fm` path: everything but `ctx` reads
    /// `data`, and `ctx` reads [`Self::document_ctx`].
    fn get_fm(&self, fm_path: super::super::expression::fm_namespace::FmPath<'_>) -> Option<Value> {
        use super::super::expression::fm_namespace::FmPath;
        match fm_path {
            FmPath::Member(rest) => {
                let mut segments = rest.split('.');
                let mut current = match segments.next()? {
                    "ctx" => self.document_ctx.as_ref()?,
                    key => self.data.get(key)?,
                };
                for segment in segments {
                    current = current.as_object()?.get(segment)?;
                }
                Some(current.clone())
            }
            FmPath::Whole => {
                // Swap in the document's own `ctx` where it stands, so the
                // whole value keeps the document's key order.
                let whole: serde_json::Map<String, Value> = self
                    .data
                    .iter()
                    .filter_map(|(key, value)| match key.as_str() {
                        "ctx" => self.document_ctx.clone().map(|ctx| (key.clone(), ctx)),
                        _ => Some((key.clone(), value.clone())),
                    })
                    .collect();
                Some(Value::Object(whole))
            }
        }
    }

    /// Checked twin of [`get`](Self::get) for the evaluator channel.
    ///
    /// Explicit `ctx.*` paths classify against the captured groups before any
    /// user-authored `ctx` value is consulted, so an authored value cannot mask
    /// a missing capture.
    pub(crate) fn get_checked(
        &self,
        path: &str,
    ) -> Result<Option<Value>, super::super::expression::ExpressionError> {
        if let Some(resolved) = self.current.resolve(path, &self.context) {
            return resolved;
        }
        if super::super::expression::fm_namespace::is_fm_namespace(path) {
            return Ok(self.get(path));
        }
        if let Some(ctx_key) = path.strip_prefix("ctx.") {
            return self
                .classify_context_value(ctx_key)
                .into_checked(|| self.get_context_value(ctx_key));
        }
        Ok(self.get(path))
    }

    /// Classifies `ctx.<key>`; a present value keeps the merge order of
    /// [`get_context_value`](Self::get_context_value): user-authored `ctx`
    /// first, then the captured projection.
    fn classify_context_value(&self, key: &str) -> super::checked::CtxLookupOutcome {
        use super::checked::CtxLookupOutcome;

        match self.context.classify_ctx_key(key) {
            CtxLookupOutcome::Present(effective) => {
                let authored = self.data.get("ctx").and_then(|ctx| ctx.get(key));
                CtxLookupOutcome::Present(
                    authored
                        .or_else(|| self.context.get(key))
                        .cloned()
                        .unwrap_or(effective),
                )
            }
            other => other,
        }
    }

    /// Gets a string value, coercing types as needed.
    ///
    /// - `null` -> `""`
    /// - `string` -> the string
    /// - `number` -> string representation
    /// - `bool` -> `"true"` or `"false"`
    /// - `array/object` -> JSON string
    pub fn get_string(&self, path: &str) -> String {
        let value = self.get(path);
        if let Some(resolved) = &value
            && let Some(name) = coerce_named_object(path, resolved, &self.name_coercion_keys)
        {
            return name;
        }
        match value {
            None => String::new(),
            Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s,
            Some(Value::Number(n)) => super::super::expression::format_json_number(&n),
            Some(Value::Bool(b)) => b.to_string(),
            Some(v) => v.to_string(),
        }
    }

    /// Returns the merged document data, `ctx` materialized.
    pub fn data(&self) -> &SharedFrontmatter {
        &self.data
    }

    pub(crate) fn presentation_values(&self) -> &HashMap<String, Value> {
        &self.presentation_values
    }

    /// Returns the runtime context.
    pub fn context(&self) -> &ComposeContext {
        &self.context
    }

    /// Returns the `replace` key as a map if present and valid.
    ///
    /// Returns `None` if:
    /// - The `replace` key doesn't exist
    /// - The `replace` value is not a JSON object/map
    pub fn get_replace_map(&self) -> Option<&serde_json::Map<String, Value>> {
        self.data.get("replace").and_then(|v| v.as_object())
    }

    /// Gets a context value by key.
    ///
    /// First tries the materialized `ctx` namespace in `data`, then falls back
    /// to the `values` map on `ComposeContext`, then to legacy field-by-field match.
    fn get_context_value(&self, key: &str) -> Option<Value> {
        // 1. Try materialized data["ctx"][key]
        if let Some(ctx_obj) = self.data.get("ctx")
            && let Some(val) = ctx_obj.get(key)
        {
            return Some(val.clone());
        }

        // 2. Try values map on ComposeContext
        if let Some(val) = self.context.get(key) {
            return Some(val.clone());
        }

        // 3. Legacy field-by-field fallback (safety during transition)
        let value = match key {
            "now" => self.context.now(),
            "now_utc" => self.context.now_utc(),
            "today" => self.context.today(),
            "yesterday" => self.context.yesterday(),
            "tomorrow" => self.context.tomorrow(),
            "day" => self.context.day(),
            "day_abbr" => self.context.day_abbr(),
            "year" => self.context.year(),
            "month" => self.context.month(),
            "month_name" => self.context.month_name(),
            "month_name_abbr" => self.context.month_name_abbr(),
            _ => return None,
        };
        Some(Value::String(value.to_string()))
    }

    /// Gets an environment variable value.
    fn get_env_value(&self, key: &str) -> Option<Value> {
        self.context
            .env()
            .get(key)
            .map(|v| Value::String(v.clone()))
    }

    /// Gets a value from nested data using dot notation.
    fn get_nested_value(&self, path: &str) -> Option<Value> {
        let parts: Vec<&str> = path.split('.').collect();

        if parts.is_empty() {
            return None;
        }

        // Start with the first key
        let mut current = self.data.get(parts[0])?.clone();

        // Navigate nested path
        for part in &parts[1..] {
            current = match current {
                Value::Object(obj) => obj.get(*part)?.clone(),
                _ => return None,
            };
        }

        Some(current)
    }
}

impl super::super::expression::EvaluationLookup for EffectiveState {
    fn get(&self, path: &str) -> Option<Value> {
        self.get(path)
    }

    fn resolve(
        &self,
        path: &str,
    ) -> Result<super::super::expression::ResolvedBinding, super::super::expression::ExpressionError>
    {
        self.get_checked(path)
            .map(|value| super::super::expression::ResolvedBinding::classify(path, value))
    }

    fn format_resolved(&self, path: &str, value: &Value) -> String {
        coerce_named_object(path, value, &self.name_coercion_keys)
            .unwrap_or_else(|| super::super::expression::default_format(value))
    }

    fn get_string(&self, path: &str) -> String {
        self.get_string(path)
    }

    fn is_valid_context_variable(&self, name: &str) -> bool {
        if CONTEXT_VARIABLE_DESCRIPTORS.iter().any(|d| d.name == name) {
            return true;
        }
        self.get_context_value(name).is_some()
    }

    fn context_variable_names(&self) -> &[&'static str] {
        use std::sync::LazyLock;
        static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
            CONTEXT_VARIABLE_DESCRIPTORS
                .iter()
                .map(|d| d.name)
                .collect()
        });
        NAMES.as_slice()
    }

    fn begin_expression_scope(&self) {
        self.current.begin_expression_scope();
    }
}

/// Wraps an [`EffectiveState`] with a [`ResolutionContext`] so any surface that
/// evaluates the grammar against the effective state — body interpolation,
/// `when=` conditions, page blocks — can run the read-side expression
/// functions (`frontmatter`, `file_exists`, `markdown_title`,
/// `markdown_body_empty`, `validate_schema`, `absolute`, `relative`).
///
/// Bare `EffectiveState` returns `None` from `resolution_context()`, which
/// disables those functions; this adapter supplies the document-relative base
/// directory, magic search paths, and — when the supplied context enables remote
/// reads — the run's remote-fetch runtime so HTTP(S) URL arguments resolve from
/// the fetch cache. These body-side surfaces are the only ones that carry a
/// remote runtime; frontmatter surfaces are local-only (Decision B). `absolute`
/// and `relative` are local-only path transforms — they require the context for
/// the base directory but never touch the network.
pub(crate) struct ResolvingLookup<'a> {
    state: &'a EffectiveState,
    resolution_context: super::super::expression::ResolutionContext,
}

impl<'a> ResolvingLookup<'a> {
    pub(crate) fn new(
        state: &'a EffectiveState,
        resolution_context: super::super::expression::ResolutionContext,
    ) -> Self {
        Self {
            state,
            resolution_context,
        }
    }
}

impl ResolvingLookup<'_> {
    /// The host global `path` reads, when its root is one.
    fn host_global(
        &self,
        path: &str,
    ) -> Option<
        Result<super::super::expression::ResolvedBinding, super::super::expression::ExpressionError>,
    > {
        let globals = self.resolution_context.host_globals.as_ref()?;
        let root = path.split('.').next().unwrap_or(path);
        if globals.prefers_document(root) && self.state.data().contains_key(root) {
            return None;
        }
        globals.resolve(path)
    }
}

impl super::super::expression::EvaluationLookup for ResolvingLookup<'_> {
    fn get(&self, path: &str) -> Option<Value> {
        match self.host_global(path) {
            Some(global) => global.ok().and_then(super::super::expression::ResolvedBinding::into_value),
            None => self.state.get(path),
        }
    }

    fn resolve(
        &self,
        path: &str,
    ) -> Result<super::super::expression::ResolvedBinding, super::super::expression::ExpressionError>
    {
        match self.host_global(path) {
            Some(global) => global,
            None => super::super::expression::EvaluationLookup::resolve(self.state, path),
        }
    }

    fn binding_view(&self) -> Option<&super::super::expression::BindingView> {
        self.resolution_context.host_globals.as_ref().map(super::super::expression::HostGlobals::view)
    }

    fn format_resolved(&self, path: &str, value: &Value) -> String {
        super::super::expression::EvaluationLookup::format_resolved(self.state, path, value)
    }

    fn get_string(&self, path: &str) -> String {
        match self.host_global(path) {
            Some(global) => global
                .ok()
                .and_then(super::super::expression::ResolvedBinding::into_value)
                .map(|value| super::super::expression::default_format(&value))
                .unwrap_or_default(),
            None => self.state.get_string(path),
        }
    }

    fn resolution_context(&self) -> Option<super::super::expression::ResolutionContext> {
        Some(self.resolution_context.clone())
    }

    fn resolution_context_ref(&self) -> Option<&super::super::expression::ResolutionContext> {
        // Borrowed path (Finding 12): body interpolation evaluates every
        // read-side function through this adapter; returning a borrow avoids
        // cloning the context per call.
        Some(&self.resolution_context)
    }

    fn is_valid_context_variable(&self, name: &str) -> bool {
        self.state.is_valid_context_variable(name)
    }

    fn context_variable_names(&self) -> &[&'static str] {
        self.state.context_variable_names()
    }

    fn begin_expression_scope(&self) {
        self.state.begin_expression_scope();
    }
}

/// Builder for creating effective state with specific merge strategies.
#[derive(Debug, Clone)]
pub struct EffectiveStateBuilder {
    frontmatter: SharedFrontmatter,
    external_state: Option<Value>,
    merge_strategy: MergeStrategy,
    replace_parent_wins: bool,
    context: Option<ComposeContext>,
    allow_ctx_override: bool,
    name_coercion_keys: Vec<String>,
    presentation_values: HashMap<String, Value>,
    current: super::CurrentAuthority,
}

impl EffectiveStateBuilder {
    /// Creates a new builder with empty frontmatter.
    pub fn new() -> Self {
        Self {
            frontmatter: SharedFrontmatter::default(),
            external_state: None,
            merge_strategy: MergeStrategy::PreferExternal,
            replace_parent_wins: false,
            context: None,
            allow_ctx_override: false,
            name_coercion_keys: Vec::new(),
            presentation_values: HashMap::new(),
            current: super::CurrentAuthority::default(),
        }
    }

    /// Sets the frontmatter data. Its key order is the order of the built state.
    #[must_use]
    pub fn with_frontmatter(mut self, frontmatter: serde_json::Map<String, Value>) -> Self {
        self.frontmatter = frontmatter.into();
        self
    }

    /// Sets the frontmatter data from a shared view. Its iteration order is the
    /// order of the built state.
    ///
    /// Without external state, the built state shares the view's base rather
    /// than copying it: only `ctx` and the view's own writes are owned.
    #[must_use]
    pub fn with_shared_frontmatter(mut self, frontmatter: SharedFrontmatter) -> Self {
        self.frontmatter = frontmatter;
        self
    }

    /// Sets the external state.
    #[must_use]
    pub fn with_external_state(mut self, state: Value) -> Self {
        self.external_state = Some(state);
        self
    }

    /// Sets the merge strategy.
    #[must_use]
    pub fn with_merge_strategy(mut self, strategy: MergeStrategy) -> Self {
        self.merge_strategy = strategy;
        self
    }

    /// Overrides replace-map precedence so external values win over document
    /// values for this build only.
    #[must_use]
    pub fn with_replace_parent_wins(mut self, enabled: bool) -> Self {
        self.replace_parent_wins = enabled;
        self
    }

    /// Sets the runtime context.
    #[must_use]
    pub fn with_context(mut self, context: ComposeContext) -> Self {
        self.context = Some(context);
        self
    }

    /// Allow non-object ctx frontmatter (downgrade error to warning).
    #[must_use]
    pub fn with_allow_ctx_override(mut self, allow: bool) -> Self {
        self.allow_ctx_override = allow;
        self
    }

    /// Sets the frontmatter keys whose object values render their `name` field
    /// when interpolated in inline string context (`{{key}}`).
    ///
    /// Empty by default (no behavior change). See
    /// [`coerce_named_object`] for the exact coercion rule.
    #[must_use]
    pub fn with_name_coercion_keys(mut self, keys: Vec<String>) -> Self {
        self.name_coercion_keys = keys;
        self
    }

    /// Sets alternate values used only for side-effect-free body path presentation.
    #[must_use]
    pub(crate) fn with_presentation_values(mut self, values: HashMap<String, Value>) -> Self {
        self.presentation_values = values;
        self
    }

    /// Sets the request's refresh authority for the lazy `current` root.
    ///
    /// The default authority holds no capability, so every `current.<key>` read
    /// fails closed with a `PartialRuntimeCapture` diagnostic. The compose
    /// pipeline passes `ComposeOptions`' authority here.
    #[must_use]
    pub fn with_current_authority(mut self, authority: super::CurrentAuthority) -> Self {
        self.current = authority;
        self
    }

    /// Builds the effective state.
    ///
    /// After merging frontmatter/external state, materializes the runtime `ctx`
    /// namespace into `data["ctx"]` using the merge policy.
    ///
    /// ## Errors
    ///
    /// Returns `CtxMergeError::InvalidUserCtx` when the document defines `ctx`
    /// as a non-object value and `allow_ctx_override` is false.
    pub fn build(self) -> Result<EffectiveState, CtxMergeError> {
        // `build` materializes `ctx` into `data` as a fixed snapshot, and no
        // later stage re-reads it, so a group missing here renders empty rather
        // than being fetched on demand. A builder has no request to capture
        // from, so without a supplied context `ctx.*` holds only date/time;
        // callers that read runtime context pass the request's.
        let context = self.context.unwrap_or_else(ComposeContext::capture_minimal);

        let external = self
            .external_state
            .as_ref()
            .and_then(Value::as_object)
            .filter(|external| !external.is_empty());
        // Merging an empty external object yields the frontmatter itself under
        // every strategy, so that case keeps the shared view uncopied.
        let mut data = match external {
            None => self.frontmatter.clone(),
            Some(external) => {
                let frontmatter_value = Value::Object(self.frontmatter.to_map());
                let external_value = Value::Object(external.clone());
                // The document is always the base, so its keys keep their
                // authored positions; the strategy only picks which side wins
                // a conflict.
                let winner = match self.merge_strategy {
                    MergeStrategy::PreferDocument => ConflictWinner::Base,
                    MergeStrategy::PreferExternal | MergeStrategy::ErrorOnConflict => ConflictWinner::Overlay,
                };
                match deep_merge(&frontmatter_value, &external_value, winner) {
                    Value::Object(obj) => SharedFrontmatter::from(obj),
                    _ => self.frontmatter.clone(),
                }
            }
        };

        if self.replace_parent_wins {
            let doc_replace = self.frontmatter.get("replace").and_then(Value::as_object);
            let external_replace = self
                .external_state
                .as_ref()
                .and_then(|v| v.get("replace"))
                .and_then(Value::as_object);

            if doc_replace.is_some() || external_replace.is_some() {
                let merged_replace = merge_replace_maps(doc_replace, external_replace);
                data.insert("replace".to_string(), Value::Object(merged_replace));
            }
        }

        // Materialize ctx: merge user-defined ctx with runtime ctx.
        // When allow_ctx_override is false, a non-object user ctx is a hard error.
        let mut ctx_diagnostics = Vec::new();

        // Include capture diagnostics from context
        ctx_diagnostics.extend(context.diagnostics().iter().cloned());

        let document_ctx = data.get("ctx").cloned();
        let user_ctx = data.get("ctx");
        let runtime_ctx = context.as_object();

        let merge_result =
            super::merge_ctx(user_ctx, runtime_ctx, self.allow_ctx_override)?;
        data.insert("ctx".to_string(), merge_result.merged_ctx);
        ctx_diagnostics.extend(merge_result.diagnostics);

        Ok(EffectiveState {
            data,
            context,
            ctx_diagnostics,
            name_coercion_keys: self.name_coercion_keys,
            presentation_values: self.presentation_values,
            current: super::CurrentScope::new(self.current),
            document_ctx,
        })
    }
}

impl Default for EffectiveStateBuilder {
    fn default() -> Self {
        Self::new()
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn test_context() -> ComposeContext {
        ComposeContext::fixed_for_testing()
    }

    #[test]
    fn test_effective_state_simple_lookup() {
        let mut fm = serde_json::Map::new();
        fm.insert("title".to_string(), json!("Hello World"));
        fm.insert("count".to_string(), json!(42));

        let state = EffectiveState::new(&fm, None, test_context());

        assert_eq!(state.get("title"), Some(json!("Hello World")));
        assert_eq!(state.get("count"), Some(json!(42)));
        assert_eq!(state.get("missing"), None);
    }

    #[test]
    fn test_effective_state_nested_lookup() {
        let mut fm = serde_json::Map::new();
        fm.insert(
            "user".to_string(),
            json!({
                "name": "Alice",
                "address": {
                    "city": "London"
                }
            }),
        );

        let state = EffectiveState::new(&fm, None, test_context());

        assert_eq!(state.get("user.name"), Some(json!("Alice")));
        assert_eq!(state.get("user.address.city"), Some(json!("London")));
        assert_eq!(state.get("user.missing"), None);
    }

    #[test]
    fn fm_namespace_resolves_against_frontmatter_only() {
        let mut fm = serde_json::Map::new();
        fm.insert("build".to_string(), json!("frontmatter-build"));
        fm.insert("config".to_string(), json!({ "retries": 3 }));
        // A frontmatter property literally named `fm`.
        fm.insert("fm".to_string(), json!({ "child": "literal-fm" }));
        let state = EffectiveState::new(&fm, None, test_context());

        // fm.<path> resolves a frontmatter property.
        assert_eq!(state.get("fm.build"), Some(json!("frontmatter-build")));
        assert_eq!(state.get("fm.config.retries"), Some(json!(3)));

        // bare fm returns the whole frontmatter object.
        let obj = state.get("fm").expect("bare fm resolves");
        assert!(obj.is_object());
        assert_eq!(obj.get("build"), Some(&json!("frontmatter-build")));

        // a literal property named `fm` is reached as fm.fm.
        assert_eq!(state.get("fm.fm"), Some(json!({ "child": "literal-fm" })));
        assert_eq!(state.get("fm.fm.child"), Some(json!("literal-fm")));

        // missing fm.* values do NOT fall back to ctx.* — `today` exists only
        // in the runtime context, never as a frontmatter property.
        assert_eq!(state.get("ctx.today"), Some(json!("2024-06-15")));
        assert_eq!(state.get("fm.today"), None);
    }

    #[test]
    fn bare_fm_resolves_when_no_fm_property_exists() {
        let mut fm = serde_json::Map::new();
        fm.insert("title".to_string(), json!("Hello"));
        let state = EffectiveState::new(&fm, None, test_context());

        // No frontmatter property named `fm`; bare fm is still the object and
        // must not fall back to `ctx.doc`.
        let obj = state.get("fm").expect("bare fm resolves to the object");
        assert_eq!(obj.get("title"), Some(&json!("Hello")));
    }

    #[test]
    fn test_effective_state_context_lookup() {
        let fm = serde_json::Map::new();
        let state = EffectiveState::new(&fm, None, test_context());

        assert_eq!(state.get("ctx.today"), Some(json!("2024-06-15")));
        assert_eq!(state.get("ctx.year"), Some(json!("2024")));
        assert_eq!(state.get("ctx.day"), Some(json!("Saturday")));
        assert_eq!(state.get("ctx.unknown"), None);
    }

    #[test]
    fn test_effective_state_env_lookup() {
        let mut ctx = test_context();
        ctx.env_mut()
            .insert("HOME".to_string(), "/home/user".to_string());
        ctx.env_mut()
            .insert("USER".to_string(), "alice".to_string());

        let fm = serde_json::Map::new();
        let state = EffectiveState::new(&fm, None, ctx);

        assert_eq!(state.get("env.HOME"), Some(json!("/home/user")));
        assert_eq!(state.get("env.USER"), Some(json!("alice")));
        assert_eq!(state.get("env.MISSING"), None);
    }

    #[test]
    fn test_effective_state_frontmatter_overrides_external() {
        let mut fm = serde_json::Map::new();
        fm.insert("title".to_string(), json!("Original"));
        fm.insert("author".to_string(), json!("Alice"));

        let external = json!({
            "title": "Overridden",
            "new_key": "New Value"
        });

        let state = EffectiveState::new(&fm, Some(&external), test_context());

        // Frontmatter wins on conflict (external acts as defaults)
        assert_eq!(state.get("title"), Some(json!("Original")));
        // Original preserved when no conflict
        assert_eq!(state.get("author"), Some(json!("Alice")));
        // New keys added
        assert_eq!(state.get("new_key"), Some(json!("New Value")));
    }

    #[test]
    fn test_effective_state_get_string() {
        let mut fm = serde_json::Map::new();
        fm.insert("string".to_string(), json!("hello"));
        fm.insert("number".to_string(), json!(42));
        fm.insert("float".to_string(), json!(3.15));
        fm.insert("bool_true".to_string(), json!(true));
        fm.insert("bool_false".to_string(), json!(false));
        fm.insert("null".to_string(), json!(null));
        fm.insert("array".to_string(), json!([1, 2, 3]));

        let state = EffectiveState::new(&fm, None, test_context());

        assert_eq!(state.get_string("string"), "hello");
        assert_eq!(state.get_string("number"), "42");
        assert_eq!(state.get_string("float"), "3.15");
        assert_eq!(state.get_string("bool_true"), "true");
        assert_eq!(state.get_string("bool_false"), "false");
        assert_eq!(state.get_string("null"), "");
        assert_eq!(state.get_string("missing"), "");
        assert_eq!(state.get_string("array"), "[1,2,3]");
    }

    #[test]
    fn test_builder_default() {
        let state = EffectiveStateBuilder::new()
            .with_context(test_context())
            .build()
            .unwrap();

        // Only the materialized "ctx" key should be present (no user frontmatter)
        assert_eq!(state.data().len(), 1);
        assert!(state.data().contains_key("ctx"));
    }

    /// The builder materializes the runtime context into `data["ctx"]`; the
    /// document's own `ctx` key is still what `fm.ctx` and bare `fm` read.
    #[test]
    fn fm_reads_the_document_ctx_key_not_the_materialized_context() {
        let mut fm = serde_json::Map::new();
        fm.insert("ctx".to_string(), json!("document ctx"));
        fm.insert("title".to_string(), json!("T"));
        let state = EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_context(test_context())
            .with_allow_ctx_override(true)
            .build()
            .unwrap();
        assert_eq!(state.get("fm.ctx"), Some(json!("document ctx")));
        assert_eq!(state.get("fm.ctx.today"), None);
        assert_eq!(state.get("fm"), Some(json!({"ctx": "document ctx", "title": "T"})));
        assert_eq!(state.get("ctx.today"), Some(json!("2024-06-15")));

        let mut nested = serde_json::Map::new();
        nested.insert("ctx".to_string(), json!({"note": "n"}));
        let state = EffectiveStateBuilder::new()
            .with_frontmatter(nested)
            .with_context(test_context())
            .build()
            .unwrap();
        assert_eq!(state.get("fm.ctx"), Some(json!({"note": "n"})));
        assert_eq!(state.get("fm.ctx.note"), Some(json!("n")));

        let state = EffectiveStateBuilder::new().with_context(test_context()).build().unwrap();
        assert_eq!(state.get("fm"), Some(json!({})), "no document `ctx`, no `ctx` member");
        assert_eq!(state.get("fm.ctx"), None);
    }

    #[test]
    fn test_builder_with_frontmatter() {
        let mut fm = serde_json::Map::new();
        fm.insert("key".to_string(), json!("value"));

        let state = EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_context(test_context())
            .build()
            .unwrap();

        assert_eq!(state.get("key"), Some(json!("value")));
    }

    #[test]
    fn test_builder_prefer_document_strategy() {
        let mut fm = serde_json::Map::new();
        fm.insert("key".to_string(), json!("original"));

        let external = json!({"key": "external"});

        let state = EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_external_state(external)
            .with_merge_strategy(MergeStrategy::PreferDocument)
            .with_context(test_context())
            .build()
            .unwrap();

        // Document wins with PreferDocument
        assert_eq!(state.get("key"), Some(json!("original")));
    }

    #[test]
    fn test_builder_prefer_external_strategy() {
        let mut fm = serde_json::Map::new();
        fm.insert("key".to_string(), json!("original"));

        let external = json!({"key": "external"});

        let state = EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_external_state(external)
            .with_merge_strategy(MergeStrategy::PreferExternal)
            .with_context(test_context())
            .build()
            .unwrap();

        // External wins with PreferExternal
        assert_eq!(state.get("key"), Some(json!("external")));
    }

    #[test]
    fn test_builder_replace_parent_wins_override() {
        let mut fm = serde_json::Map::new();
        fm.insert(
            "replace".to_string(),
            json!({
                "TOKEN": "child",
                "ONLY_CHILD": "yes"
            }),
        );

        let external = json!({
            "replace": {
                "TOKEN": "parent",
                "ONLY_PARENT": "yes"
            }
        });

        let state = EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_external_state(external)
            .with_merge_strategy(MergeStrategy::PreferDocument)
            .with_replace_parent_wins(true)
            .with_context(test_context())
            .build()
            .unwrap();

        let replace = state.get_replace_map().unwrap();
        assert_eq!(replace.get("TOKEN"), Some(&json!("parent")));
        assert_eq!(replace.get("ONLY_CHILD"), Some(&json!("yes")));
        assert_eq!(replace.get("ONLY_PARENT"), Some(&json!("yes")));
    }

    #[test]
    fn test_deep_merge_nested_objects() {
        let base = json!({
            "a": 1,
            "nested": {
                "left": "x",
                "shared": {
                    "base": true
                }
            }
        });
        let overlay = json!({
            "nested": {
                "right": "y",
                "shared": {
                    "overlay": true
                }
            },
            "b": 2
        });

        let merged = deep_merge(&base, &overlay, ConflictWinner::Overlay);
        assert_eq!(merged["a"], json!(1));
        assert_eq!(merged["b"], json!(2));
        assert_eq!(merged["nested"]["left"], json!("x"));
        assert_eq!(merged["nested"]["right"], json!("y"));
        assert_eq!(merged["nested"]["shared"]["base"], json!(true));
        assert_eq!(merged["nested"]["shared"]["overlay"], json!(true));
    }

    #[test]
    fn test_merge_replace_maps_child_wins() {
        let parent = serde_json::json!({
            "A": "parent",
            "nested": {
                "left": "x"
            }
        });
        let child = serde_json::json!({
            "A": "child",
            "nested": {
                "right": "y"
            }
        });
        let parent_map = parent.as_object().unwrap();
        let child_map = child.as_object().unwrap();

        let merged = merge_replace_maps(Some(parent_map), Some(child_map));
        assert_eq!(merged.get("A"), Some(&json!("child")));
        assert_eq!(merged["nested"]["left"], json!("x"));
        assert_eq!(merged["nested"]["right"], json!("y"));
    }

    // ── Phase 8: Regression tests for context materialization ─────

    #[test]
    fn test_ctx_today_resolves_via_data_lookup() {
        let fm = serde_json::Map::new();
        let state = EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_context(test_context())
            .build()
            .unwrap();

        // ctx.today should resolve via the materialized data["ctx"] namespace
        assert_eq!(state.get("ctx.today"), Some(json!("2024-06-15")));
        assert_eq!(state.get("ctx.year"), Some(json!("2024")));
        assert_eq!(state.get("ctx.day"), Some(json!("Saturday")));
    }

    #[test]
    fn test_env_lookup_still_works() {
        let mut ctx = test_context();
        ctx.env_mut()
            .insert("HOME".to_string(), "/home/user".to_string());

        let state = EffectiveStateBuilder::new()
            .with_context(ctx)
            .build()
            .unwrap();

        assert_eq!(state.get("env.HOME"), Some(json!("/home/user")));
        assert_eq!(state.get("env.MISSING"), None);
    }

    #[test]
    fn test_ctx_diagnostics_empty_by_default() {
        let state = EffectiveStateBuilder::new()
            .with_context(test_context())
            .build()
            .unwrap();

        // No user ctx means no diagnostics
        assert!(state.ctx_diagnostics().is_empty());
    }

    // ── deep_merge_override (null-as-literal) ─────────────────────────

    #[test]
    fn test_deep_merge_override_null_is_literal_at_top_level() {
        let base = json!({"x": 5});
        let overlay = json!({"x": null});
        let merged = deep_merge_override(&base, &overlay);
        assert_eq!(merged, json!({"x": null}));
    }

    #[test]
    fn test_deep_merge_override_null_inside_dict_is_literal() {
        let base = json!({"author": {"name": "Alice", "handle": "@alice"}});
        let overlay = json!({"author": {"name": null}});
        let merged = deep_merge_override(&base, &overlay);
        assert_eq!(
            merged,
            json!({"author": {"name": null, "handle": "@alice"}})
        );
    }

    #[test]
    fn test_deep_merge_override_arrays_are_leaves() {
        let base = json!({"tags": ["a", "b"]});
        let overlay = json!({"tags": ["c"]});
        let merged = deep_merge_override(&base, &overlay);
        assert_eq!(merged, json!({"tags": ["c"]}));
    }

    #[test]
    fn test_deep_merge_override_deep_merges_dicts() {
        let base = json!({"a": {"x": 1}});
        let overlay = json!({"a": {"y": 2}});
        let merged = deep_merge_override(&base, &overlay);
        assert_eq!(merged, json!({"a": {"x": 1, "y": 2}}));
    }

    // ── apply_set_overrides ───────────────────────────────────────────

    fn to_map(value: Value) -> serde_json::Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn test_apply_set_overrides_worked_example() {
        let base = to_map(json!({
            "name": "Alice",
            "author": { "name": "Alice", "handle": "@alice" },
            "tags": ["red", "green"],
        }));
        let set_object = to_map(json!({
            "author": { "handle": "@bob" },
            "tags": ["blue"],
        }));
        let set_properties: Vec<(String, Value)> = vec![("name".to_string(), json!("Bob"))];

        let effective = apply_set_overrides(&base, Some(&set_object), &set_properties);

        assert_eq!(effective.get("name"), Some(&json!("Bob")));
        assert_eq!(
            effective.get("author"),
            Some(&json!({ "name": "Alice", "handle": "@bob" }))
        );
        assert_eq!(effective.get("tags"), Some(&json!(["blue"])));
    }

    #[test]
    fn test_apply_set_overrides_three_layer_precedence() {
        let base = to_map(json!({"name": "Alice"}));
        let set_object = to_map(json!({"name": "Carol"}));
        let set_properties: Vec<(String, Value)> = vec![("name".to_string(), json!("Bob"))];

        let effective = apply_set_overrides(&base, Some(&set_object), &set_properties);

        assert_eq!(effective.get("name"), Some(&json!("Bob")));
    }

    #[test]
    fn test_apply_set_overrides_null_property_is_literal() {
        let base = to_map(json!({"x": 5}));
        let set_properties: Vec<(String, Value)> = vec![("x".to_string(), Value::Null)];

        let effective = apply_set_overrides(&base, None, &set_properties);

        assert_eq!(effective.get("x"), Some(&Value::Null));
    }

    #[test]
    fn test_apply_set_overrides_dict_deep_merge_via_property() {
        let base = to_map(json!({"a": {"x": 1}}));
        let set_properties: Vec<(String, Value)> = vec![("a".to_string(), json!({"y": 2}))];

        let effective = apply_set_overrides(&base, None, &set_properties);

        assert_eq!(effective.get("a"), Some(&json!({"x": 1, "y": 2})));
    }

    #[test]
    fn test_apply_set_overrides_leaf_override() {
        let base = to_map(json!({"name": "Alice"}));
        let set_properties: Vec<(String, Value)> = vec![("name".to_string(), json!("Bob"))];

        let effective = apply_set_overrides(&base, None, &set_properties);

        assert_eq!(effective.get("name"), Some(&json!("Bob")));
    }

    #[test]
    fn test_apply_set_overrides_array_is_leaf() {
        let base = to_map(json!({"tags": ["a", "b"]}));
        let set_properties: Vec<(String, Value)> = vec![("tags".to_string(), json!(["c"]))];

        let effective = apply_set_overrides(&base, None, &set_properties);

        assert_eq!(effective.get("tags"), Some(&json!(["c"])));
    }

    #[test]
    fn test_apply_set_overrides_no_overlay_is_identity() {
        let base = to_map(json!({"a": 1, "b": {"c": 2}}));
        let effective = apply_set_overrides(&base, None, &[]);
        assert_eq!(Value::Object(effective), Value::Object(base));
    }

    // ── coerce_named_object (Sequence Plus name coercion) ─────────────

    #[test]
    fn coerce_named_object_exact_key_with_string_name() {
        let keys = vec!["state".to_string()];
        let value = json!({ "name": "alpha", "index": 1 });
        assert_eq!(
            coerce_named_object("state", &value, &keys),
            Some("alpha".to_string())
        );
    }

    #[test]
    fn coerce_named_object_non_matching_key_is_none() {
        let keys = vec!["state".to_string()];
        let value = json!({ "name": "alpha" });
        assert_eq!(coerce_named_object("other", &value, &keys), None);
    }

    #[test]
    fn coerce_named_object_object_without_string_name_is_none() {
        let keys = vec!["state".to_string()];
        // name is a number, not a string
        assert_eq!(
            coerce_named_object("state", &json!({ "name": 7 }), &keys),
            None
        );
        // no name field at all
        assert_eq!(
            coerce_named_object("state", &json!({ "index": 1 }), &keys),
            None
        );
    }

    #[test]
    fn coerce_named_object_non_object_value_is_none() {
        let keys = vec!["state".to_string()];
        assert_eq!(coerce_named_object("state", &json!("alpha"), &keys), None);
        assert_eq!(coerce_named_object("state", &json!(42), &keys), None);
    }

    #[test]
    fn coerce_named_object_dotted_path_does_not_match_exact_key() {
        // `state.age` must NOT match the `state` key — exact match only.
        let keys = vec!["state".to_string()];
        let value = json!({ "name": "alpha" });
        assert_eq!(coerce_named_object("state.age", &value, &keys), None);
    }

    fn state_with_name_coercion(fm: serde_json::Map<String, Value>, keys: Vec<String>) -> EffectiveState {
        EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_context(test_context())
            .with_name_coercion_keys(keys)
            .build()
            .unwrap()
    }

    #[test]
    fn get_string_coerces_named_object_when_key_is_set() {
        let mut fm = serde_json::Map::new();
        fm.insert("state".to_string(), json!({ "name": "alpha", "index": 1 }));

        let state = state_with_name_coercion(fm, vec!["state".to_string()]);

        // Inline string context renders the `name` field.
        assert_eq!(state.get_string("state"), "alpha");
        // Dotted path is unaffected — the age scalar still coerces normally.
        // (Here `state.index` is the scalar under the object.)
        assert_eq!(state.get_string("state.index"), "1");
        // Typed lookup keeps the full object.
        assert_eq!(
            state.get("state"),
            Some(json!({ "name": "alpha", "index": 1 }))
        );
    }

    #[test]
    fn get_string_without_coercion_keys_renders_json() {
        let value = json!({ "name": "alpha", "index": 1 });
        let mut fm = serde_json::Map::new();
        fm.insert("state".to_string(), value.clone());

        // Empty keys → legacy behavior: the whole object as a JSON string
        // (byte-identical to the value's own `to_string`, whatever key order
        // serde_json is configured for).
        let state = state_with_name_coercion(fm, Vec::new());
        assert_eq!(state.get_string("state"), value.to_string());
    }

    #[test]
    fn test_apply_set_overrides_author_null_leaf_deep_merge() {
        // Spec: set.author='{name: null}' — overlay `author.name: null` but
        // keep the surrounding dict (author.handle) from the base.
        let base = to_map(json!({
            "author": {"name": "Alice", "handle": "@alice"}
        }));
        let set_properties: Vec<(String, Value)> =
            vec![("author".to_string(), json!({"name": null}))];

        let effective = apply_set_overrides(&base, None, &set_properties);

        assert_eq!(
            effective.get("author"),
            Some(&json!({"name": null, "handle": "@alice"}))
        );
    }

    fn object_keys(value: &Value) -> Vec<&str> {
        value.as_object().unwrap().keys().map(String::as_str).collect()
    }

    fn map_keys(map: &serde_json::Map<String, Value>) -> Vec<&str> {
        map.keys().map(String::as_str).collect()
    }

    #[test]
    fn deep_merge_base_fixes_order_at_every_depth_whichever_side_wins() {
        let base = json!({"z": 1, "nested": {"y": "base-y", "b": "base-b"}, "unset": null});
        let overlay = json!({"nested": {"c": "over-c", "b": "over-b"}, "q": 2, "unset": 5, "z": 9});

        for winner in [ConflictWinner::Base, ConflictWinner::Overlay] {
            let merged = deep_merge(&base, &overlay, winner);
            assert_eq!(object_keys(&merged), ["z", "nested", "unset", "q"], "{winner:?}");
            assert_eq!(object_keys(&merged["nested"]), ["y", "b", "c"], "{winner:?}");
            // A null on the winning side yields; a null on the losing side loses.
            assert_eq!(merged["unset"], json!(5), "{winner:?}");
        }

        let base_wins = deep_merge(&base, &overlay, ConflictWinner::Base);
        assert_eq!(base_wins["z"], json!(1));
        assert_eq!(base_wins["nested"]["b"], json!("base-b"));
        let overlay_wins = deep_merge(&base, &overlay, ConflictWinner::Overlay);
        assert_eq!(overlay_wins["z"], json!(9));
        assert_eq!(overlay_wins["nested"]["b"], json!("over-b"));
    }

    /// The exported reader's contract, as a host that folds a child's values
    /// without composing relies on it.
    #[test]
    fn inherit_beneath_keeps_the_child_and_fills_only_its_gaps() {
        let child = json!({"own": "child", "unset": null, "list": [1], "nested": {"kept": "child", "gap": null}});
        let inherited = json!({"own": "parent", "unset": "parent", "list": [2, 3], "nested": {"kept": "parent", "gap": "parent", "extra": 1}, "only": true});

        let merged = inherit_beneath(&child, &inherited);

        assert_eq!(merged, json!({
            "own": "child", "unset": "parent", "list": [1],
            "nested": {"kept": "child", "gap": "parent", "extra": 1}, "only": true,
        }));
        assert_eq!(object_keys(&merged), ["own", "unset", "list", "nested", "only"]);
        assert_eq!(object_keys(&merged["nested"]), ["kept", "gap", "extra"]);
    }

    /// The precedence parameter replaced swapping the arguments; values must be
    /// exactly what the swapped call produced (`Value` equality ignores order).
    #[test]
    fn deep_merge_base_winner_matches_swapped_overlay_values() {
        let cases = [
            (json!({"k": 1}), json!({"k": 2})),
            (json!({"k": null}), json!({"k": 2})),
            (json!({"k": 1}), json!({"k": null})),
            (json!({"k": null}), json!({"k": null})),
            (json!({"k": [1, 2]}), json!({"k": [3]})),
            (json!({"k": {"a": 1}}), json!({"k": "scalar"})),
            (json!({"k": "scalar"}), json!({"k": {"a": 1}})),
            (json!({"k": {"a": null, "b": [1]}}), json!({"k": {"a": 1, "b": {"x": 1}}})),
            (json!({"only_doc": null}), json!({"only_ext": null})),
            (json!(null), json!({"k": 1})),
            (json!({"k": 1}), json!(null)),
        ];
        for (document, external) in cases {
            assert_eq!(
                deep_merge(&document, &external, ConflictWinner::Base),
                deep_merge(&external, &document, ConflictWinner::Overlay),
                "document {document} / external {external}",
            );
        }
    }

    fn doc_and_external() -> (serde_json::Map<String, Value>, Value) {
        let document = to_map(json!({"z": "doc-z", "shared": {"y": 1, "b": "doc"}, "a": "doc-a"}));
        let external = json!({"b_ext": 1, "a": "ext-a", "shared": {"c": 3, "b": "ext"}, "m_ext": 2});
        (document, external)
    }

    #[test]
    fn builder_keeps_document_order_under_every_strategy() {
        for strategy in [
            MergeStrategy::PreferDocument,
            MergeStrategy::PreferExternal,
            MergeStrategy::ErrorOnConflict,
        ] {
            let (document, external) = doc_and_external();
            let state = EffectiveStateBuilder::new()
                .with_frontmatter(document)
                .with_external_state(external)
                .with_merge_strategy(strategy)
                .with_context(test_context())
                .build()
                .unwrap();

            assert_eq!(
                map_keys(&state.data().to_map()),
                ["z", "shared", "a", "b_ext", "m_ext", "ctx"],
                "{strategy:?}"
            );
            assert_eq!(object_keys(&state.data().to_map()["shared"]), ["y", "b", "c"], "{strategy:?}");
            let (a, b) = match strategy {
                MergeStrategy::PreferDocument => ("doc-a", "doc"),
                _ => ("ext-a", "ext"),
            };
            assert_eq!(state.get("a"), Some(json!(a)), "{strategy:?}");
            assert_eq!(state.get("shared.b"), Some(json!(b)), "{strategy:?}");
        }
    }

    #[test]
    fn effective_state_new_keeps_document_order_and_document_values() {
        let (document, external) = doc_and_external();
        let state = EffectiveState::new(&document, Some(&external), test_context());

        assert_eq!(map_keys(&state.data().to_map()), ["z", "shared", "a", "b_ext", "m_ext"]);
        assert_eq!(object_keys(&state.data().to_map()["shared"]), ["y", "b", "c"]);
        assert_eq!(state.get("a"), Some(json!("doc-a")));
        assert_eq!(state.get("shared.b"), Some(json!("doc")));
        assert_eq!(state.get("shared.c"), Some(json!(3)));
    }

    #[test]
    fn bare_fm_renders_document_order_with_authored_ctx_in_place() {
        let document = to_map(json!({"zeta": 1, "ctx": {"note": "n"}, "alpha": 2}));
        let state = EffectiveStateBuilder::new()
            .with_frontmatter(document)
            .with_external_state(json!({"mid": 3}))
            .with_context(test_context())
            .build()
            .unwrap();

        let whole = state.get("fm").unwrap();
        assert_eq!(object_keys(&whole), ["zeta", "ctx", "alpha", "mid"]);
        assert_eq!(whole["ctx"], json!({"note": "n"}), "the document's own ctx, not the runtime one");
        assert_eq!(
            state.get_string("fm"),
            r#"{"zeta":1,"ctx":{"note":"n"},"alpha":2,"mid":3}"#
        );
    }

    #[test]
    fn apply_set_overrides_keeps_child_order_and_appends_new_keys() {
        let base = to_map(json!({"z": 1, "author": {"name": "Alice", "handle": "@alice"}, "a": 2}));
        let set_object = to_map(json!({"author": {"email": "e", "name": "Bob"}, "n_new": 1}));
        let set_properties = vec![
            ("q_new".to_string(), json!(true)),
            ("z".to_string(), Value::Null),
        ];

        let effective = apply_set_overrides(&base, Some(&set_object), &set_properties);

        assert_eq!(map_keys(&effective), ["z", "author", "a", "n_new", "q_new"]);
        assert_eq!(object_keys(&effective["author"]), ["name", "handle", "email"]);
        assert_eq!(effective["author"]["name"], json!("Bob"));
        assert_eq!(effective["z"], Value::Null, "a set null is a literal value");
    }

    #[test]
    fn merge_replace_maps_keeps_base_order_and_overlay_values() {
        let base = to_map(json!({"Z": "doc", "nested": {"y": 1, "b": "doc"}, "A": "doc"}));
        let overlay = to_map(json!({"B": "parent", "A": "parent", "nested": {"c": 2, "b": "parent"}}));

        let merged = merge_replace_maps(Some(&base), Some(&overlay));

        assert_eq!(map_keys(&merged), ["Z", "nested", "A", "B"]);
        assert_eq!(object_keys(&merged["nested"]), ["y", "b", "c"]);
        assert_eq!(merged["A"], json!("parent"));
        assert_eq!(merged["nested"]["b"], json!("parent"));
    }
}

#[cfg(test)]
mod shared_frontmatter_tests {
    use super::*;
    use serde_json::json;

    fn seed() -> SharedFrontmatter {
        let Value::Object(map) = json!({
            "title": "Release",
            "sequence": [{ "id": "one" }, { "id": "two" }],
            "cleared": "set",
            "ctx": { "custom": "authored" },
            "replace": { "NAME": "doc" }
        }) else {
            unreachable!()
        };
        SharedFrontmatter::from(map)
    }

    #[test]
    fn a_state_built_from_a_view_shares_its_base_and_owns_only_ctx_and_writes() {
        let seed = seed();
        let mut view = seed.clone();
        view.insert("cleared".to_string(), Value::Null);
        view.insert("seq".to_string(), json!({ "index": 1 }));

        let state = EffectiveStateBuilder::new()
            .with_shared_frontmatter(view)
            .with_context(ComposeContext::fixed_for_testing())
            .build()
            .unwrap();

        assert!(state.data().shares_base_with(&seed));
        assert_eq!(state.data().owned_len(), 3, "cleared, seq, and the materialized ctx");
        assert_eq!(state.get("title"), Some(json!("Release")));
        assert_eq!(state.get("sequence"), Some(json!([{ "id": "one" }, { "id": "two" }])));
        assert_eq!(state.get("cleared"), Some(Value::Null));
        assert_eq!(state.get("seq.index"), Some(json!(1)));
        assert_eq!(state.get("ctx.custom"), Some(json!("authored")));
        assert_eq!(state.get("ctx.today"), Some(json!("2024-06-15")));
        assert_eq!(state.get("fm.ctx"), Some(json!({ "custom": "authored" })));
        assert_eq!(state.get_replace_map().and_then(|map| map.get("NAME")), Some(&json!("doc")));
        assert_eq!(seed.get("ctx"), Some(&json!({ "custom": "authored" })), "the seed is never written");
    }

    /// The uncopied path and the merge path must agree for every builder
    /// input a caller can combine with a view.
    #[test]
    fn a_view_builds_the_same_state_as_its_materialized_map() {
        let mut view = seed();
        view.remove("title");
        view.insert("added".to_string(), json!({ "nested": true }));
        let external = json!({ "title": "external", "replace": { "OTHER": "x" }, "added": { "more": 1 } });
        let cases: [(Option<Value>, MergeStrategy, bool); 5] = [
            (None, MergeStrategy::PreferExternal, false),
            (Some(json!({})), MergeStrategy::PreferDocument, false),
            (Some(external.clone()), MergeStrategy::PreferExternal, false),
            (Some(external.clone()), MergeStrategy::PreferDocument, false),
            (Some(external), MergeStrategy::PreferExternal, true),
        ];

        for (external, strategy, parent_wins) in cases {
            let build = |builder: EffectiveStateBuilder| {
                let builder = builder
                    .with_merge_strategy(strategy)
                    .with_replace_parent_wins(parent_wins)
                    .with_context(ComposeContext::fixed_for_testing());
                match &external {
                    Some(external) => builder.with_external_state(external.clone()),
                    None => builder,
                }
                .build()
                .unwrap()
            };
            let shared = build(EffectiveStateBuilder::new().with_shared_frontmatter(view.clone()));
            let flat = build(EffectiveStateBuilder::new().with_frontmatter(view.to_map()));

            let label = format!("{external:?} {strategy:?} {parent_wins}");
            assert_eq!(shared.data(), flat.data(), "{label}");
            assert_eq!(shared.get("fm"), flat.get("fm"), "{label}");
            assert_eq!(shared.get("title"), flat.get("title"), "{label}");
        }
    }
}
