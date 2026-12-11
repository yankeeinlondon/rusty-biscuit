//! Which [`BindingView`] an expression is classified against, and under which
//! host's lifecycle.
//!
//! A document's lifecycle stacks are analyzed under one [`LifecycleHost`]:
//! the lifecycle of the host the document's selected host view names
//! ([`crate::overlay::hosts::HostView`]): a registered host's profile, or
//! the `md` host ([`md_host::registry`]). Its
//! registry decides which root frontmatter keys are stacks, and its parse
//! options which verbs carry expression operands. An expression inside the
//! value of a root key the registry resolves to one of its events reads that
//! event's view, at any depth of the stack: `when` guards, action operands,
//! and `set`/`with` data alike. Every other expression reads Darkmatter's
//! baseline view. Event names come from the registry's descriptors, never
//! from a list kept here.
//!
//! A host's grammar can also put stacks inside other values (a sequence
//! task's `failure:`). [`LifecycleHost::for_document`] finds those through
//! the document's own schema: an event key deeper in the document holds a
//! stack only where its type admits lifecycle actions, so a user's own key of
//! the same name stays data.
//!
//! Passive: views are built from descriptors, catalogs, and artifacts only;
//! DMLS never runs host code and does not depend on any host.

use std::path::Path;
use std::sync::Arc;

use darkmatter::lifecycle::host_profile::HostLifecycleProfile;
use darkmatter::lifecycle::md_host;
use darkmatter::lifecycle::registry::{EventId, EventRegistry, KeyResolution, Role};
use darkmatter::lifecycle::{AuthoredSegment, LifecycleConfig};
use darkmatter::lifecycle::error::LifecycleError;
use darkmatter::markdown::compose::expression::{
    Availability, BindingView, ParseError, SpannedExpr, is_reserved_namespace,
};
use darkmatter::markdown::schemas::catalog::GlobalCatalog;
use darkmatter::markdown::span::SourceSpan;

use crate::overlay::error_codes::KnownCodes;
use crate::overlay::expressions::{self, ScalarProjection};
use crate::overlay::{FmEntry, FmPathSegment, FmValueKind, FrontmatterAst};

/// The host whose lifecycle a document's stacks are analyzed under.
#[derive(Debug, Clone)]
pub struct LifecycleHost {
    registry: Arc<EventRegistry>,
    profile: Option<Arc<HostLifecycleProfile>>,
    error_codes: Arc<KnownCodes>,
    /// The paths of the document's stacks that are not at a root key, each
    /// ending in its event key.
    nested: Arc<[Vec<AuthoredSegment>]>,
}

/// The stack a frontmatter path lies in, and where in the path.
#[derive(Debug, Clone)]
pub struct StackSite {
    /// The event whose stack it is.
    pub event: StackEvent,
    /// How many leading segments name the stack: its event key is the last.
    pub depth: usize,
}

impl LifecycleHost {
    /// The `md` host.
    pub fn md() -> Self {
        Self { registry: md_host::registry().clone(), profile: None, error_codes: KnownCodes::builtin("md"), nested: Arc::default() }
    }

    /// The lifecycle host of the document's selected host view
    /// ([`HostView`](crate::overlay::hosts::HostView)): a registered host's
    /// profile, or the `md` host, with the document's nested stacks. Reads no
    /// file: the view was selected when the document's schema was prepared.
    pub fn for_document(ctx: &crate::providers::DocumentContext) -> Self {
        let mut host = ctx.host_view().lifecycle().clone();
        host.nested = host.nested_stacks(ctx).into();
        host
    }

    fn nested_stacks(&self, ctx: &crate::providers::DocumentContext) -> Vec<Vec<AuthoredSegment>> {
        let Some(ast) = ctx.overlay.and_then(|overlay| overlay.ast.as_deref()) else {
            return Vec::new();
        };
        let mut found: Vec<Vec<AuthoredSegment>> = Vec::new();
        let mut memo = None;
        for (index, entry) in ast.entries().iter().enumerate() {
            if self.event_of_key(&entry.key).is_none() {
                continue;
            }
            let path = ast.path_at(index);
            // A sequence item has no key of its own, and whatever lies inside
            // a stack (the `success` verb, for one) belongs to that stack.
            if path.len() < 2
                || !matches!(path.last(), Some(FmPathSegment::Key(_)))
                || matches!(path[0], FmPathSegment::Key(root) if self.event_of_key(root).is_some())
                || found.iter().any(|stack| starts_with(&path, stack))
            {
                continue;
            }
            let memo = memo.get_or_insert_with(|| crate::providers::frontmatter::lifecycle_shapes(ctx));
            if memo.holds_lifecycle_actions(&path) {
                found.push(path.iter().map(authored_segment).collect());
            }
        }
        found
    }

    /// The paths of the document's stacks below its root keys, in document
    /// order, each ending in its event key.
    pub fn nested(&self) -> &[Vec<AuthoredSegment>] {
        &self.nested
    }

    /// `profile`'s host, with the typed detail its sequence `states` declare
    /// for an external host's codes. A built-in host's contracts are its own.
    pub(crate) fn of_with_states(
        profile: Arc<HostLifecycleProfile>,
        states: Option<&darkmatter::config::registration::MarkdownSequenceStates>,
    ) -> Self {
        let error_codes = if matches!(profile.registry().host(), "md" | "claudine") {
            KnownCodes::builtin(profile.registry().host())
        } else {
            KnownCodes::for_host_with_states(profile.error_codes(), states)
        };
        Self { registry: profile.registry().clone(), profile: Some(profile), error_codes, nested: Arc::default() }
    }

    /// The host's event registry.
    pub fn registry(&self) -> &Arc<EventRegistry> {
        &self.registry
    }

    /// The contracts of the error records the host can report.
    pub fn template_types(&self) -> &darkmatter::user_events::inspection::EventTypeCatalog {
        self.error_codes.template_types()
    }

    /// Parses and statically validates the document's lifecycle under this
    /// host's parse options, as the host does before anything runs.
    ///
    /// ## Errors
    ///
    /// The parser's [`LifecycleError`].
    // `LifecycleError` is 136 bytes (144 on Windows, where `PathBuf` is 8
    // bytes wider): its shape variants carry a boxed typed fault beside the
    // fields Claudine's twin enum copies. Shrinking it means changing those
    // public fields, so the lint is allowed here instead.
    #[allow(clippy::result_large_err)]
    pub fn parse_lifecycle(&self, frontmatter: &serde_json::Value, path: &Path) -> Result<LifecycleConfig, LifecycleError> {
        let Some(profile) = &self.profile else {
            return md_host::parse_lifecycle(frontmatter, path, None);
        };
        let config = darkmatter::lifecycle::parse_lifecycle_config_with(frontmatter, path, &profile.parse_options(None))?;
        darkmatter::lifecycle::validate_no_nested_spans_in_literals_in(frontmatter, &config, path, &self.registry)?;
        Ok(config)
    }

    /// The event whose stack `path` (rooted at the frontmatter) lies in.
    pub fn stack_event(&self, path: &[FmPathSegment<'_>]) -> Option<StackEvent> {
        self.stack_site(path).map(|site| site.event)
    }

    /// The stack `path` lies in, at a root key or nested.
    pub fn stack_site(&self, path: &[FmPathSegment<'_>]) -> Option<StackSite> {
        let FmPathSegment::Key(root) = path.first()? else {
            return None;
        };
        if let Some(event) = self.event_of_key(root) {
            return Some(StackSite { event, depth: 1 });
        }
        let stack = self.nested.iter().find(|stack| starts_with(path, stack))?;
        let AuthoredSegment::Key(key) = stack.last()? else {
            return None;
        };
        Some(StackSite { event: self.event_of_key(key)?, depth: stack.len() })
    }

    /// Whether the value at `path` is a predicate of the stack it lies in.
    pub fn is_predicate(&self, path: &[FmPathSegment<'_>]) -> bool {
        use crate::diagnostics::nested_span::lifecycle;
        match self.stack_site(path) {
            Some(site) if site.depth > 1 => site.holds_predicate(path),
            _ => lifecycle::is_predicate(path),
        }
    }

    /// [`stack_event`](Self::stack_event) for a path known only by its keys,
    /// as a buffer that does not parse leaves it.
    pub fn stack_event_of_keys(&self, keys: &[&str]) -> Option<StackEvent> {
        if let Some(event) = self.event_of_key(keys.first()?) {
            return Some(event);
        }
        self.nested.iter().find_map(|stack| {
            let names: Vec<&str> = stack
                .iter()
                .filter_map(|segment| match segment {
                    AuthoredSegment::Key(key) => Some(key.as_str()),
                    AuthoredSegment::Index(_) => None,
                })
                .collect();
            keys.starts_with(&names).then(|| self.event_of_key(names.last()?)).flatten()
        })
    }

    /// The event a root frontmatter key holds the stack of.
    pub fn event_of_key(&self, key: &str) -> Option<StackEvent> {
        match self.registry.resolve_key(key) {
            KeyResolution::Event(id) => Some(StackEvent {
                registry: self.registry.clone(),
                id,
                error_codes: Arc::clone(&self.error_codes),
            }),
            KeyResolution::Renamed { .. } | KeyResolution::Data => None,
        }
    }
}

impl StackSite {
    /// Whether `path`, the one this site was found for, is a guard of its
    /// stack or a predicate of the loop block.
    fn holds_predicate(&self, path: &[FmPathSegment<'_>]) -> bool {
        use crate::diagnostics::nested_span::lifecycle;
        // The iteration gate's key holds the loop block, whose `while`,
        // `until`, and `gate` item guards are its predicates.
        if self.event.is_iteration_gate() {
            lifecycle::is_loop_predicate(&path[self.depth..])
        } else {
            lifecycle::is_stack_predicate(&path[self.depth..])
        }
    }
}

/// `segment` as a lifecycle location spells it.
pub(crate) fn authored_segment(segment: &FmPathSegment<'_>) -> AuthoredSegment {
    match segment {
        FmPathSegment::Key(key) => AuthoredSegment::Key((*key).to_string()),
        FmPathSegment::Index(index) => AuthoredSegment::Index(*index),
    }
}

fn starts_with(path: &[FmPathSegment<'_>], stack: &[AuthoredSegment]) -> bool {
    path.len() >= stack.len()
        && stack.iter().zip(path).all(|(stack, path)| match (stack, path) {
            (AuthoredSegment::Key(stack), FmPathSegment::Key(path)) => stack == path,
            (AuthoredSegment::Index(stack), FmPathSegment::Index(path)) => stack == path,
            _ => false,
        })
}

/// One event of a [`LifecycleHost`], with the registry it belongs to.
#[derive(Debug, Clone)]
pub struct StackEvent {
    registry: Arc<EventRegistry>,
    id: EventId,
    error_codes: Arc<KnownCodes>,
}

impl StackEvent {
    /// The event's identity in its registry.
    pub fn id(&self) -> EventId {
        self.id
    }

    /// The event's authored name.
    pub fn name(&self) -> &str {
        self.registry.name(self.id)
    }

    /// The registry's own view of the event, without host-catalog globals.
    pub fn globals(&self) -> &BindingView {
        self.registry.globals(self.id)
    }

    /// Active built-in classifications or the external host's published codes.
    pub fn error_codes(&self) -> &KnownCodes {
        &self.error_codes
    }

    /// Whether this is the host's iteration gate, whose root key holds the
    /// loop block (`while`/`until`, a `gate` stack, loose verbs) rather than
    /// a stack.
    pub fn is_iteration_gate(&self) -> bool {
        self.registry.role(self.id) == Some(Role::IterationGate)
    }
}

/// The view DMLS classifies an expression's roots against: the registry view
/// of `event`, or Darkmatter's baseline outside a lifecycle stack, plus every
/// global a host catalog declares.
///
/// This is the one place a host-catalog global's availability is decided.
/// DMLS has no host runtime context: it cannot know whether an expression runs
/// inside a loop or a group, and it does not depend on any host. So a
/// host-catalog global is declared `ExecutionDependent`, inside a stack or
/// not, which is the availability a host gives when membership is unknown
/// (Claudine's `binding_view_in`). Passive validation defers such a global, so
/// it is never undeclared and never unavailable. Without a catalog the root
/// stays a document property. A registry declaration of the same
/// root wins over a catalog's, and a catalog name that cannot be a global
/// (a reserved namespace or a non-identifier) is ignored.
pub fn validation_view(event: Option<&StackEvent>, catalogs: &[GlobalCatalog]) -> BindingView {
    let baseline = BindingView::baseline();
    let base: &BindingView = match event {
        Some(event) => event.globals(),
        None => &baseline,
    };
    let mut builder = BindingView::builder(base.scope().clone());
    let mut declared: Vec<&str> = Vec::new();
    for global in base.globals() {
        builder = builder.declare(global.root(), global.description(), global.availability().clone());
        declared.push(global.root());
    }
    for global in catalogs.iter().flat_map(GlobalCatalog::globals) {
        let name = global.name();
        if declared.contains(&name) || is_reserved_namespace(name) || !is_declarable(name) {
            continue;
        }
        builder = builder.declare(
            name,
            global.description().unwrap_or("host global"),
            Availability::ExecutionDependent,
        );
        declared.push(name);
    }
    builder.build().unwrap_or_else(|_| base.clone())
}

/// Whether `name` is a root a view accepts, asked of Darkmatter's builder.
fn is_declarable(name: &str) -> bool {
    BindingView::builder(BindingView::baseline().scope().clone())
        .declare(name, "", Availability::ExecutionDependent)
        .build()
        .is_ok()
}

/// One expression inside a lifecycle stack value.
#[derive(Debug, Clone)]
pub struct StackExpression<'a> {
    /// The event whose stack holds it.
    pub event: StackEvent,
    /// The scalar entry holding it.
    pub entry: &'a FmEntry,
    /// The entry's arena index.
    pub index: usize,
    /// The expression text the parser sees.
    pub text: String,
    /// Where `text` starts in the scalar's analyzed text.
    start: usize,
    /// The authored range a cursor must be in: the `{{ … }}` span, or the
    /// whole guard scalar.
    reach: SourceSpan,
    projection: ScalarProjection,
}

impl StackExpression<'_> {
    /// Projects a range of [`text`](Self::text) to authored bytes, or `None`
    /// without an exact map.
    pub fn project(&self, range: std::ops::Range<usize>) -> Option<SourceSpan> {
        self.projection.project(self.start + range.start..self.start + range.end)
    }

    /// The exact authored range of a range of the text, else the whole scalar.
    pub fn range(&self, range: std::ops::Range<usize>) -> SourceSpan {
        self.project(range).unwrap_or_else(|| self.projection.scalar_span())
    }

    /// The exact authored range of a range of the whole scalar's analyzed
    /// text (not of [`text`](Self::text)), else the whole scalar.
    pub fn scalar_range(&self, range: std::ops::Range<usize>) -> SourceSpan {
        self.projection.project(range).unwrap_or_else(|| self.projection.scalar_span())
    }

    /// Whether the projection is exact.
    pub fn is_exact(&self) -> bool {
        self.projection.is_exact()
    }

    /// The authored range a hover or completion cursor must fall in: the
    /// located `{{ … }}` span, else the whole scalar.
    pub fn reach(&self) -> &SourceSpan {
        &self.reach
    }

    /// The offset into [`text`](Self::text) of a document cursor inside
    /// [`reach`](Self::reach), through the scalar's exact map or its cursor
    /// map ([`ScalarProjection::cursor_offset`]); `None` when the cursor is
    /// elsewhere or neither map describes it.
    pub fn cursor_offset(&self, document_offset: usize) -> Option<usize> {
        if !self.reach.contains(&document_offset) {
            return None;
        }
        let analyzed = self.projection.cursor_offset(document_offset)?;
        let offset = analyzed.checked_sub(self.start)?;
        (offset <= self.text.len()).then_some(offset)
    }

    /// The authored range of a range of [`text`](Self::text), through
    /// [`ScalarProjection::locate`]: for a hover's range or a cursor match,
    /// never an edit.
    pub fn locate(&self, range: std::ops::Range<usize>) -> Option<SourceSpan> {
        self.projection.locate(self.start + range.start..self.start + range.end)
    }

    pub fn parse(&self) -> Result<SpannedExpr, ParseError> {
        expressions::parse(&self.text)
    }
}

/// Every expression inside a lifecycle stack value, in document order: the
/// `{{ … }}` spans of any scalar beneath the stack, and each item's `when`
/// guard that holds no span. `skip` names entries another surface already
/// analyzes (an Expression-typed value), which contribute nothing here.
///
/// This walks the whole document; a request about one cursor uses
/// [`scalar_stack_expressions`] instead, which yields the same expressions for
/// its one scalar.
pub fn stack_expressions<'a>(
    host: &LifecycleHost,
    document: &str,
    ast: &'a FrontmatterAst,
    skip: impl Fn(usize) -> bool,
) -> Vec<StackExpression<'a>> {
    crate::work_counters::record_stack_walk();
    let mut out = Vec::new();
    for index in 0..ast.entries().len() {
        if !skip(index) {
            out.extend(scalar_stack_expressions(host, document, ast, index));
        }
    }
    out.sort_by_key(|expression| expression.reach.start);
    out
}

/// The lifecycle expressions inside the one scalar entry `index`, in order:
/// its `{{ … }}` spans, or, for a `when` guard holding no span, the guard
/// itself. Empty for a non-scalar entry or one outside every stack.
pub fn scalar_stack_expressions<'a>(
    host: &LifecycleHost,
    document: &str,
    ast: &'a FrontmatterAst,
    index: usize,
) -> Vec<StackExpression<'a>> {
    let Some(entry) = ast.entries().get(index).filter(|entry| entry.kind == FmValueKind::Scalar) else {
        return Vec::new();
    };
    let path = ast.path_at(index);
    let Some(site) = host.stack_site(&path) else {
        return Vec::new();
    };
    let predicate = site.holds_predicate(&path);
    let event = site.event;
    let spans: Vec<StackExpression<'a>> = expressions::scalar_interpolations(document, entry, index)
        .into_iter()
        .map(|interpolation| StackExpression {
            event: event.clone(),
            entry,
            index,
            start: interpolation.analyzed_start(),
            reach: interpolation.located_outer().unwrap_or_else(|| interpolation.outer_span()),
            projection: interpolation.projection().clone(),
            text: interpolation.text,
        })
        .collect();
    if !spans.is_empty() || !predicate {
        return spans;
    }
    let Some((projection, analyzed)) = ScalarProjection::for_value(entry, document) else {
        return spans;
    };
    // A guard holding a `{{ … }}` span is analyzed through that span.
    if analyzed.contains("{{") || analyzed.trim().is_empty() {
        return spans;
    }
    vec![StackExpression {
        event,
        entry,
        index,
        start: 0,
        reach: entry.value_span.clone(),
        projection,
        text: analyzed,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ast(text: &str) -> FrontmatterAst {
        FrontmatterAst::parse(text).and_then(|parse| parse.ast).expect("frontmatter parses")
    }

    #[test]
    fn every_registry_event_key_is_a_stack_and_nothing_else_is() {
        let host = LifecycleHost::md();
        for key in md_host::registry().authored_event_keys() {
            let event = host.event_of_key(key).unwrap_or_else(|| panic!("{key}"));
            assert_eq!(event.name(), key);
        }
        for key in ["start", "success", "failure", "loop", "title", "err"] {
            assert!(host.event_of_key(key).is_none(), "{key}");
        }
    }

    #[test]
    fn a_host_catalog_global_is_execution_dependent_in_every_view() {
        let catalog = GlobalCatalog::from_documents(
            "virtual/globals.yaml",
            &[("virtual/globals.yaml", "kind: schema\ndescription: host\n$schema:\n    seq:\n        index: \"number -> The position.\"\n")],
            &[darkmatter::markdown::schemas::catalog::GlobalRequirement::shape("seq")],
        )
        .expect("the test catalog loads");
        let catalogs = [catalog];
        let host = LifecycleHost::md();
        for event in std::iter::once(None).chain(
            md_host::registry().authored_event_keys().into_iter().map(|key| host.event_of_key(key)),
        ) {
            let view = validation_view(event.as_ref(), &catalogs);
            assert_eq!(
                view.global("seq").map(|global| global.availability()),
                Some(&Availability::ExecutionDependent),
                "{event:?}"
            );
            assert!(!view.names_document_property("seq"));
        }
        assert!(validation_view(None, &[]).names_document_property("seq"));
    }

    #[test]
    fn guards_and_spans_beneath_an_event_key_are_stack_expressions() {
        let text = "---\ncomposed:\n  - when: err.message != ''\n    then:\n      - info: \"{{ err.message }}\"\nnotes:\n  - info: \"{{ err }}\"\n---\n";
        let ast = ast(text);
        let found = stack_expressions(&LifecycleHost::md(), text, &ast, |_| false);
        let texts: Vec<&str> = found.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["err.message != ''", "err.message"]);
        assert!(found.iter().all(|e| e.event.name() == "composed"));
    }

    /// `(index, text, reach)` of each expression, comparable.
    fn summary(found: &[StackExpression<'_>]) -> Vec<(usize, String, SourceSpan)> {
        found.iter().map(|e| (e.index, e.text.clone(), e.reach().clone())).collect()
    }

    #[test]
    fn one_scalar_yields_exactly_its_share_of_the_document_walk() {
        let text = concat!(
            "---\n",
            "title: \"{{ outside }}\"\n",
            "composed:\n",
            "  - when: plain != ''\n",
            "    then:\n",
            "      - info: '{{ first }} and {{ second }}'\n",
            "      - info: \"{{ quoted }}\"\n",
            "      - info: |\n",
            "          {{ block }}\n",
            "      - info: !!str \"{{ tagged }}\"\n",
            "  - when: \"{{ wrapped }}\"\n",
            "    then: [stop]\n",
            "  - when: typed == 1\n",
            "    then: [stop]\n",
            "---\n",
        );
        let ast = ast(text);
        let host = LifecycleHost::md();
        let typed = ast.entries().iter().position(|entry| entry.scalar.as_deref() == Some("typed == 1")).unwrap();
        let skip = |index: usize| index == typed;

        let walked = stack_expressions(&host, text, &ast, skip);
        let mut per_scalar: Vec<StackExpression<'_>> = (0..ast.entries().len())
            .filter(|&index| !skip(index))
            .flat_map(|index| scalar_stack_expressions(&host, text, &ast, index))
            .collect();
        per_scalar.sort_by_key(|expression| expression.reach.start);
        assert_eq!(summary(&walked), summary(&per_scalar));

        let texts: Vec<&str> = walked.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(
            texts,
            ["plain != ''", "first", "second", "quoted", "block", "tagged", "wrapped"],
            "a span-holding guard is analyzed through its span; the typed guard is skipped"
        );
        // Two spans of one scalar come from that scalar alone, in order.
        let pair = walked.iter().find(|e| e.text == "first").unwrap().index;
        let own: Vec<String> =
            scalar_stack_expressions(&host, text, &ast, pair).into_iter().map(|e| e.text).collect();
        assert_eq!(own, ["first", "second"]);
        // A value outside every stack, and a container, yield nothing.
        let outside = ast.entries().iter().position(|entry| entry.key == "title").unwrap();
        assert!(scalar_stack_expressions(&host, text, &ast, outside).is_empty());
        let container = ast.entries().iter().position(|entry| entry.key == "composed").unwrap();
        assert!(scalar_stack_expressions(&host, text, &ast, container).is_empty());
        assert!(scalar_stack_expressions(&host, text, &ast, ast.entries().len()).is_empty());
        // The typed guard, asked for directly, is still a guard: skipping is
        // the caller's decision.
        let guard = scalar_stack_expressions(&host, text, &ast, typed);
        assert_eq!(summary(&guard).len(), 1);
        assert_eq!(guard[0].text, "typed == 1");
        assert_eq!(guard[0].reach(), &ast.entries()[typed].value_span);
    }

    #[test]
    fn only_the_document_walk_is_counted_as_one() {
        let text = "---\ncomposed:\n  - when: a\n    then: [stop]\n---\n";
        let ast = ast(text);
        let before = crate::work_counters::work_counts();
        for index in 0..ast.entries().len() {
            let _ = scalar_stack_expressions(&LifecycleHost::md(), text, &ast, index);
        }
        assert_eq!(crate::work_counters::work_counts().since(before).stack_walks, 0);
        let _ = stack_expressions(&LifecycleHost::md(), text, &ast, |_| false);
        assert_eq!(crate::work_counters::work_counts().since(before).stack_walks, 1);
    }

    /// A document a registered host identifies is analyzed under that host's
    /// lifecycle; one it does not identify is `md`'s, even beside a catalog
    /// and lifecycle artifact in its schema root.
    #[test]
    fn the_lifecycle_host_is_the_registered_host_that_identifies_the_document() {
        let fixture = crate::host_fixtures::Fixture::new();
        fixture.install_relay("relay");
        fixture.root_catalog("work/schemas", "acme");
        let installed = crate::overlay::hosts::InstalledHosts {
            hosts: fixture.hosts(&[&format!("../relay/{}", crate::host_fixtures::MANIFEST_NAME)]),
            presentation: crate::overlay::hosts::HostPresentation::Pending,
            version: 1,
            load_error: None,
        };
        let context = fixture.repository(None);
        let path = fixture.path("work/doc.md");
        let select = |frontmatter: serde_json::Value| {
            crate::overlay::hosts::HostView::select(Some(&installed), &frontmatter, &path, &context.for_source(&path))
        };

        let relay = select(serde_json::json!({ "start": [] }));
        assert_eq!(relay.lifecycle().registry().host(), "relay", "{relay:?}");
        assert!(relay.lifecycle().event_of_key("start").is_some(), "the relay renames `composed` to `start`");

        let plain = select(serde_json::json!({ "title": "x" }));
        assert_eq!(plain.lifecycle().registry().host(), "md", "{plain:?}");
        assert!(plain.catalogs().is_empty(), "a root-local catalog supplies no host globals");
    }
}
