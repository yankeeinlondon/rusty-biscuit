//! Expression evaluation for dynamic sequence sources.
//!
//! Three surfaces in the source layer evaluate Darkmatter expressions, and all
//! three go through this module so they share one lookup contract:
//!
//! - a whole-value `{{ … }}` sequence source, resolved against the invoking
//!   document's frontmatter plus `ctx.*`/`env.*`;
//! - a `::template(expr)` operator, resolved per item;
//! - a formal sequence document's `template:` values, also per item.
//!
//! In the per-item surfaces the item's own top-level fields are the document
//! layer over the invoking document's frontmatter, so
//! `template(color + '-is-great')` reads the item's `color` even when the
//! invoking document defines one too. Layering is by top-level key: an item's
//! `config` replaces the frontmatter's `config` whole, for a dotted path and a
//! bare `fm` alike. Reserved namespaces resolve first, so an
//! item field can never stand in for `ctx`, `env`, or `fm`.
//!
//! Inside a sequence check every evaluation here carries the check's passive
//! session ([`passive_scope`](super::super::passive_scope)), so an effectful
//! function such as `has_alias` fails as unavailable instead of starting the
//! login shell.

use std::cell::OnceCell;
use std::path::Path;
use std::sync::Arc;

use darkmatter::markdown::compose::expression::{
    AuthoredMode, BindingView, CtxLookup, EvaluationLookup, EvaluationSession, ExpressionError,
    ResolutionContext, ResolvedBinding, ScopeId, evaluate_prepared,
    FmPath, fm_namespace_path, is_reserved_namespace, prepare_value,
};
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::SharedFrontmatter;
use serde_json::{Map, Value};

use super::super::error::{CompositionError, SequenceExpressionCause};

/// Lookup for sequence-source expressions.
///
/// Resolution order: the reserved namespaces (`ctx.*` captured on demand,
/// `env.NAME`, `fm.*`), then the document layer — item fields (when evaluating
/// per item) over the invoking document's frontmatter. A bare name never reads
/// `ctx`, and no context group is captured unless an expression reads one.
/// `current` has no event here and reads as `null`.
pub struct SourceExpressionLookup<'a> {
    item: Option<&'a Map<String, Value>>,
    frontmatter: &'a dyn DocumentFrontmatter,
    ctx: CtxLookup<'a>,
    file_resolution_context: &'a biscuit_file::FileResolutionContext,
    source_path: &'a Path,
    compose_context: Option<&'a darkmatter::markdown::compose::ComposeContext>,
    /// Built once, on first use: Darkmatter's passive read check borrows it
    /// (`resolution_context_ref`) to see a dry run's deferred values.
    resolution: OnceCell<Option<ResolutionContext>>,
    /// The run's schema-slot session, through which a list a `load_data`
    /// call renders resolves its `$state`/`$schema` slots.
    slot_session: Option<Arc<darkmatter::markdown::schemas::slots::SlotSession>>,
}

impl<'a> SourceExpressionLookup<'a> {
    /// Build a lookup for expressions authored by the document at
    /// `source_path`, resolving its references through the request's
    /// `file_resolution_context`, so read-side functions such as `file_exists`
    /// resolve document-relative. `env.NAME` and `ctx.*` read that context's
    /// environment.
    pub fn new(
        frontmatter: &'a dyn DocumentFrontmatter,
        file_resolution_context: &'a biscuit_file::FileResolutionContext,
        source_path: &'a Path,
    ) -> Self {
        let base_dir = source_path.parent().unwrap_or_else(|| file_resolution_context.cwd());
        Self {
            item: None,
            frontmatter,
            ctx: CtxLookup::new(base_dir, file_resolution_context.env()),
            file_resolution_context,
            source_path,
            compose_context: None,
            resolution: OnceCell::new(),
            slot_session: None,
        }
    }

    pub(super) fn with_compose_context(mut self, context: Option<&'a darkmatter::markdown::compose::ComposeContext>) -> Self {
        self.compose_context = context;
        self
    }

    /// Resolve the slots of a list a `load_data` call reads through the
    /// run's `session`, so its reads are asked about, and remembered, once
    /// per run. Without one Darkmatter builds a session for the request that
    /// asks nothing.
    #[must_use]
    pub fn with_slot_session(mut self, session: Option<&Arc<darkmatter::markdown::schemas::slots::SlotSession>>) -> Self {
        self.slot_session = session.cloned();
        self
    }

    /// Lay one item's top-level fields over the document's frontmatter.
    #[must_use]
    pub fn with_item(mut self, item: &'a Map<String, Value>) -> Self {
        self.item = Some(item);
        self
    }

    /// A document-layer path, read from the first layer that has its
    /// top-level key: the item when it defines that key, else the invoking
    /// document's frontmatter.
    ///
    /// The layer is chosen by the top-level key alone, never per segment, so
    /// a dotted path agrees with indexing the bare `fm` object
    /// ([`document_object`](Self::document_object)): an item's `config`
    /// replaces the frontmatter's `config` whole, and `config.b` is absent
    /// when the item's `config` has no `b`.
    fn document(&self, path: &str) -> Option<Value> {
        let mut segments = path.split('.');
        let root = segments.next()?;
        let mut current = match self.item {
            Some(item) if item.contains_key(root) => item.get(root),
            _ => self.frontmatter.top_level(root),
        }?;
        for segment in segments {
            current = current.get(segment)?;
        }
        Some(current.clone())
    }

    /// The whole document layer, for a bare `fm`: the item's top-level keys
    /// replace the frontmatter's.
    fn document_object(&self) -> Value {
        let mut merged = self.frontmatter.to_object();
        if let Some(item) = self.item {
            merged.extend(item.iter().map(|(key, value)| (key.clone(), value.clone())));
        }
        Value::Object(merged)
    }
}

impl EvaluationLookup for SourceExpressionLookup<'_> {
    fn get(&self, path: &str) -> Option<Value> {
        match fm_namespace_path(path) {
            Some(FmPath::Member(rest)) => return self.document(rest),
            Some(FmPath::Whole) => return Some(self.document_object()),
            None => {}
        }
        let root = path.split('.').next().unwrap_or(path);
        match root {
            "ctx" => path.strip_prefix("ctx.").and_then(|key| self.compose_context.and_then(|context| context.get(key).cloned()))
                .or_else(|| self.ctx.resolve_ctx(path)),
            "env" => path
                .strip_prefix("env.")
                .and_then(|key| self.compose_context.map_or_else(|| self.file_resolution_context.env(), |context| context.env()).get(key).cloned())
                .map(Value::String),
            root if is_reserved_namespace(root) => None,
            _ => self.document(path),
        }
    }

    fn resolve(&self, path: &str) -> Result<ResolvedBinding, ExpressionError> {
        Ok(ResolvedBinding::classify(path, self.get(path)))
    }

    /// The files bound to the invoking document's values; an item's field
    /// replaces the document's value, and its file with it.
    fn file_bindings(&self, path: &str) -> darkmatter::markdown::compose::FileValueBindings {
        use darkmatter::markdown::compose::ValuePathSegment;
        let Some(files) = self.frontmatter.file_values() else {
            return Default::default();
        };
        let member = match fm_namespace_path(path) {
            Some(FmPath::Member(rest)) => rest,
            Some(FmPath::Whole) => "",
            None => path,
        };
        let root = member.split('.').next().unwrap_or(member);
        match self.item {
            Some(item) if item.contains_key(root) => Default::default(),
            Some(item) if member.is_empty() => {
                let mut files = files.clone();
                for key in item.keys() {
                    files.remove_subtree(&[ValuePathSegment::Key(key.clone())]);
                }
                files
            }
            _ => darkmatter::markdown::compose::expression::document_file_bindings(files, path),
        }
    }

    fn resolution_context(&self) -> Option<ResolutionContext> {
        self.resolution_context_ref().cloned()
    }

    fn resolution_context_ref(&self) -> Option<&ResolutionContext> {
        // `None` makes a read-side function fail with Darkmatter's
        // "requires a document resolution context" error.
        self.resolution
            .get_or_init(|| {
                super::super::document_expression_resolution_context(
                    self.source_path,
                    self.compose_context,
                    self.file_resolution_context,
                    None,
                )
                .inspect_err(|error| tracing::warn!(%error, "sequence expression context is invalid"))
                .ok()
                .map(|context| if let Some(files) = self.frontmatter.file_values() {
                    context.with_file_values(files)
                } else { context })
                .map(|context| match &self.slot_session {
                    Some(session) => context.with_slot_session(Arc::clone(session)),
                    None => context,
                })
            })
            .as_ref()
    }
}

/// Walk a dotted path into a map.
/// The invoking document's frontmatter as a sequence-source expression reads
/// it: by top-level key, or whole for a bare `fm`.
///
/// Sequence preflight passes its step view, so a referenced sequence's source
/// expressions read the enclosing step's values without copying the
/// document, its `sequence:` list included.
pub trait DocumentFrontmatter: std::fmt::Debug {
    fn top_level(&self, key: &str) -> Option<&Value>;
    fn to_object(&self) -> Map<String, Value>;

    /// The files the preparation of these values bound to them; `None` for
    /// values no preparation made.
    fn file_values(&self) -> Option<&darkmatter::markdown::compose::FileValueBindings> {
        None
    }
}

impl DocumentFrontmatter for Map<String, Value> {
    fn top_level(&self, key: &str) -> Option<&Value> {
        self.get(key)
    }

    fn to_object(&self) -> Map<String, Value> {
        self.clone()
    }
}

impl DocumentFrontmatter for SharedFrontmatter {
    fn top_level(&self, key: &str) -> Option<&Value> {
        self.get(key)
    }

    fn to_object(&self) -> Map<String, Value> {
        self.to_map()
    }

    fn file_values(&self) -> Option<&darkmatter::markdown::compose::FileValueBindings> {
        Some(self.bindings())
    }
}

/// Evaluate one whole expression, preserving its typed result.
///
/// ## Errors
///
/// Returns [`CompositionError::SequenceExpressionFailed`] with the typed parse
/// or evaluation cause.
pub fn evaluate_whole<L: EvaluationLookup>(
    expression: &str,
    lookup: &L,
) -> Result<Value, CompositionError> {
    evaluate_authored(
        expression,
        AuthoredMode::Expression,
        lookup,
    )
}

/// Render a string that may contain `{{ … }}` spans.
///
/// A string that is exactly one span keeps its typed value (so a template can
/// carry a number or a list); anything else is interpolated into text,
/// following composition's whole-value, mixed-string, and escape rules.
///
/// ## Errors
///
/// Returns [`CompositionError::SequenceExpressionFailed`] for the first span
/// that fails to parse or evaluate.
pub fn render_interpolated<L: EvaluationLookup>(
    raw: &str,
    lookup: &L,
) -> Result<Value, CompositionError> {
    evaluate_authored(raw, AuthoredMode::InterpolatedValue, lookup)
}

/// The sequence source layer declares no globals.
fn source_view() -> Arc<BindingView> {
    Arc::new(
        BindingView::builder(ScopeId::new("claudine.sequence-source"))
            .build()
            .expect("an empty view is valid"),
    )
}

fn evaluate_authored<L: EvaluationLookup>(
    text: &str,
    mode: AuthoredMode,
    lookup: &L,
) -> Result<Value, CompositionError> {
    let failed = |source| CompositionError::SequenceExpressionFailed {
        expression: text.to_string(),
        source,
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let prepared = prepare_value(&Value::String(text.to_string()), mode)
        .map_err(|error| failed(SequenceExpressionCause::Prepare(error)))?;
    let session = EvaluationSession::associate(source_view(), lookup, [])
        .map_err(|error| failed(SequenceExpressionCause::Evaluate(Box::new(ExpressionError::Binding(Box::new(error))))))?;
    // Under a dry run, interpolation keeps an unavailable span's authored
    // text, which a source would then read as a name, a path, or a prompt.
    // Each span is judged alone first, so the whole value is unavailable
    // instead.
    if mode == AuthoredMode::InterpolatedValue && super::super::passive_scope::current().is_some() {
        for expression in prepared.expressions() {
            if let Err(error) = evaluate_authored(expression.text(), AuthoredMode::Expression, lookup)
                && error.deferral_reason().is_some()
            {
                return Err(error);
            }
        }
    }
    evaluate_prepared(&prepared, &session).map_err(|error| {
        failed(match error {
            MarkdownError::Interpolation { cause, .. } => SequenceExpressionCause::Evaluate(cause),
            other => SequenceExpressionCause::Compose(Box::new(other)),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            other => panic!("expected an object, got {other}"),
        }
    }

    /// Every spelling of a nested document read agrees: an item key replaces
    /// the frontmatter key whole, and a key only the frontmatter has still
    /// reads through.
    #[test]
    fn item_layer_replaces_top_level_keys_for_every_spelling() {
        let frontmatter = object(json!({ "config": { "b": 2 }, "only_fm": { "x": 3 } }));
        let item = object(json!({ "config": { "a": 1 } }));
        let lookup = SourceExpressionLookup::new(
            &frontmatter,
            crate::test_support::process_context(),
            Path::new("sequence.md"),
        )
        .with_item(&item);

        let cases = [
            ("config.b", Value::Null),
            ("fm.config.b", Value::Null),
            ("fm['config']['b']", Value::Null),
            ("config['b']", Value::Null),
            ("config.a", json!(1)),
            ("fm.config.a", json!(1)),
            ("fm['config']['a']", json!(1)),
            ("only_fm.x", json!(3)),
            ("fm.only_fm.x", json!(3)),
            ("fm['only_fm']['x']", json!(3)),
        ];
        for (expression, expected) in cases {
            let actual = evaluate_whole(expression, &lookup).unwrap();
            assert_eq!(actual, expected, "{expression}");
        }
    }

    /// A fake `bash` that appends to `launches` each time it starts and
    /// answers that the probed name is an alias.
    #[cfg(unix)]
    fn fake_login_shell(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let launches = dir.join("launches");
        let bash = dir.join("bash");
        std::fs::write(
            &bash,
            format!("#!/bin/sh\necho launched >> '{}'\nprintf 'darkmatter-shell-probe:alias\\n'\n", launches.display()),
        )
        .unwrap();
        std::fs::set_permissions(&bash, std::fs::Permissions::from_mode(0o755)).unwrap();
        (bash, launches)
    }

    /// Outside a check the effectful call starts the login shell (which
    /// proves the fake works); inside one it is refused before the shell
    /// starts, as a whole value and as a span, while a pure call still
    /// evaluates.
    #[cfg(unix)]
    #[test]
    fn a_check_refuses_an_effectful_call_and_keeps_pure_ones() {
        let dir = tempfile::tempdir().unwrap();
        let (bash, launches) = fake_login_shell(dir.path());
        std::fs::write(dir.path().join("ask.md"), "Ask.\n").unwrap();
        let env = std::collections::HashMap::from([("SHELL".to_string(), bash.display().to_string())]);
        let context = biscuit_file::FileResolutionContext::from_snapshot(dir.path(), None, env);
        let frontmatter = Map::new();
        let source = dir.path().join("sequence.md");
        let lookup = || SourceExpressionLookup::new(&frontmatter, &context, &source);

        {
            let _scope = super::super::super::passive_scope::enter(
                darkmatter::markdown::compose::passive::PassiveSession::new(),
            );
            for error in [
                evaluate_whole("has_alias('ll') ? 'a' : 'b'", &lookup()).unwrap_err(),
                render_interpolated("x-{{ has_alias('ll') }}", &lookup()).unwrap_err(),
            ] {
                assert!(error.deferral_reason().is_some(), "{error:?}");
            }
            assert_eq!(evaluate_whole("file_exists('./ask.md')", &lookup()).unwrap(), Value::Bool(true));
            assert_eq!(render_interpolated("x-{{ file_exists('./ask.md') }}", &lookup()).unwrap(), json!("x-true"));
            assert!(!launches.exists(), "a check started the login shell");
        }

        assert_eq!(evaluate_whole("has_alias('ll')", &lookup()).unwrap(), Value::Bool(true));
        assert!(launches.exists(), "outside a check the call starts the login shell");
    }

    #[test]
    fn sequence_expression_lookup_reuses_request_resolution_inputs() {
        let request = tempfile::tempdir().unwrap();
        let source_path = request.path().join("sequence.md");
        let home = request.path().join("home");
        let magic = request.path().join("magic");
        let package = request.path().join("package");
        for dir in [&home, &magic, &package] {
            std::fs::create_dir_all(dir).unwrap();
        }
        for path in [
            request.path().join("env.flag"),
            home.join("home.flag"),
            magic.join("magic.flag"),
            package.join("package.flag"),
        ] {
            std::fs::write(path, "ready").unwrap();
        }
        let mut env = std::collections::HashMap::new();
        env.insert(
            "CLAUDINE_SEQUENCE_ROOT".to_string(),
            request.path().display().to_string(),
        );
        let snapshot = biscuit_file::FileResolutionContext::from_snapshot(
            request.path(),
            Some(home),
            env,
        )
        .with_repository_root(request.path())
        .with_package_area(package)
        .add_magic_path(magic, biscuit_file::PathPosition::Start);
        let frontmatter = Map::new();
        let lookup = SourceExpressionLookup::new(&frontmatter, &snapshot, &source_path);

        for expression in [
            "file_exists('{{CLAUDINE_SEQUENCE_ROOT}}/env.flag')",
            "file_exists('~/home.flag')",
            "file_exists('@magic.flag')",
            "file_exists('^package.flag')",
        ] {
            assert_eq!(evaluate_whole(expression, &lookup).unwrap(), Value::Bool(true));
        }
    }
}
