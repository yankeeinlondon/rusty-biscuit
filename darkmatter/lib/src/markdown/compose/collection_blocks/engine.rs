//! Structural execution of `::map` / `::filter` regions.
//!
//! One traversal walks the body's page-block and collection regions together,
//! so an inner gate sees the bindings of every enclosing iteration and no
//! stage concatenates bodies to rediscover directives afterward. Both
//! directives are modes of one executor: the positional callback either
//! selects (`::filter`) or transforms (`::map`).
//!
//! Per invocation, in order: the block gate, the source (once), then per
//! source item a budget visit, the selection predicates, an optional stable
//! sort over the selected originals, prefix selection, the map expression,
//! and finally the retained body. The traversal only copies authored text
//! (`ExpansionWriter`), recording the lexical frame each copy was prepared
//! for; `{{ }}` interpolation, shell stages, and transclusion read those
//! frames at each site afterward.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::{Number, Value};

use super::error::{CollectionError, CollectionSite, IterationFailure};
use super::parser::site;
use super::scopes::authored_origin;
use crate::markdown::compose::ComposeWarning;
use crate::markdown::compose::call_precheck::condition_start;
use crate::markdown::compose::expression::absence::Observation;
use crate::markdown::compose::expression::{evaluate_observed_with_bindings, evaluate_with_bindings};
use crate::markdown::compose::member_sites::BodyMembers;
use super::types::{CollectionKind, CollectionRegion, QuotedExpression, SortOrder};
use crate::markdown::compose::body_origin::{ExpansionWriter, ScopeRanges, Splice};
use crate::markdown::compose::conditions::ConditionSite;
use crate::markdown::compose::context::report::CandidateLocus;
use crate::markdown::compose::site_scope::AuthoredOpener;
use crate::markdown::compose::expression::iteration::{
    IterationBudget, IterationError, IterationFrame, IterationPath,
};
use crate::markdown::compose::expression::{
    BindingPattern, Callback, EvaluationLookup, ExpressionError, Expr, LexicalScope, ScopedLookup, check_local_names,
    evaluate, is_truthy, parse_callback,
};
use crate::markdown::compose::expression::iterable::{IterableSource, SourceEntry};
use crate::markdown::compose::page_blocks::PageBlockRegion;
use crate::markdown::compose::passive::{Deferral, DeferralReason, DeferredConstruct};
use crate::markdown::compose::value_origin::OverrideOrigin;
use crate::markdown::compose::{ComposeReport, conditions};
use crate::markdown::types::MarkdownError;
use biscuit_terminal::errors::SourceContext;

/// One region of the unified structural tree.
#[derive(Debug, Clone, Copy)]
enum Region<'a> {
    Page(&'a PageBlockRegion),
    Collection(&'a CollectionRegion),
}

impl Region<'_> {
    fn span(&self) -> &Range<usize> {
        match self {
            Region::Page(region) => &region.span,
            Region::Collection(region) => &region.span,
        }
    }
}

/// A region with the regions nested in its body, page blocks and collections
/// interleaved in document order.
#[derive(Debug)]
pub(crate) struct Node<'a> {
    region: Region<'a>,
    children: Vec<Node<'a>>,
}

impl Node<'_> {
    pub(crate) fn span(&self) -> &Range<usize> {
        self.region.span()
    }
}

/// The unified tree of `pages` and `collections`.
///
/// Both inputs are already nested among their own kind; this interleaves
/// them by span containment.
pub(crate) fn structure<'a>(pages: &'a [PageBlockRegion], collections: &'a [CollectionRegion]) -> Vec<Node<'a>> {
    fn flatten_pages<'a>(regions: &'a [PageBlockRegion], flat: &mut Vec<Region<'a>>) {
        for region in regions {
            flat.push(Region::Page(region));
            flatten_pages(&region.children, flat);
        }
    }
    fn flatten_collections<'a>(regions: &'a [CollectionRegion], flat: &mut Vec<Region<'a>>) {
        for region in regions {
            flat.push(Region::Collection(region));
            flatten_collections(&region.children, flat);
        }
    }
    let mut flat = Vec::new();
    flatten_pages(pages, &mut flat);
    flatten_collections(collections, &mut flat);
    flat.sort_by_key(|region| region.span().start);

    let mut roots: Vec<Node<'a>> = Vec::new();
    let mut open: Vec<Node<'a>> = Vec::new();
    let close = |open: &mut Vec<Node<'a>>, roots: &mut Vec<Node<'a>>| {
        let done = open.pop().expect("a node is open");
        match open.last_mut() {
            Some(parent) => parent.children.push(done),
            None => roots.push(done),
        }
    };
    for region in flat {
        while open.last().is_some_and(|top| top.region.span().end <= region.span().start) {
            close(&mut open, &mut roots);
        }
        open.push(Node { region, children: Vec::new() });
    }
    while !open.is_empty() {
        close(&mut open, &mut roots);
    }
    roots
}

/// Why a traversal ended before it finished.
#[derive(Debug)]
pub(crate) enum Halt {
    /// The `stop` check answered `true`: a blocking warning ends the document
    /// before the next expression runs.
    Blocked,
    /// A failure; no partial result is produced.
    Failed(Box<MarkdownError>),
    /// A dry run could not evaluate a gate, source, or callback without an
    /// effect or a value it does not have, or a reference check met a source
    /// waiting on a command it never runs. The page block or collection it
    /// belongs to keeps its authored text and records the deferral, so this
    /// never leaves the traversal.
    Unavailable(Box<DeferralReason>),
}

impl<E: Into<MarkdownError>> From<E> for Halt {
    fn from(error: E) -> Self {
        Halt::Failed(Box::new(error.into()))
    }
}

fn failed(error: CollectionError) -> Halt {
    Halt::Failed(Box::new(error.into()))
}


/// A sort key: all numbers or all strings.
#[derive(Debug, Clone, PartialEq)]
enum SortKey {
    Number(Number),
    Text(String),
}

impl SortKey {
    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (SortKey::Number(left), SortKey::Number(right)) => compare_numbers(left, right),
            (SortKey::Text(left), SortKey::Text(right)) => left.cmp(right),
            // Mixed kinds are rejected when the key is computed.
            (SortKey::Number(_), SortKey::Text(_)) => Ordering::Less,
            (SortKey::Text(_), SortKey::Number(_)) => Ordering::Greater,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            SortKey::Number(_) => "number",
            SortKey::Text(_) => "string",
        }
    }
}

fn compare_numbers(left: &Number, right: &Number) -> Ordering {
    if let (Some(left), Some(right)) = (left.as_i64(), right.as_i64()) {
        return left.cmp(&right);
    }
    if let (Some(left), Some(right)) = (left.as_u64(), right.as_u64()) {
        return left.cmp(&right);
    }
    let (left, right) = (left.as_f64().unwrap_or(0.0), right.as_f64().unwrap_or(0.0));
    left.partial_cmp(&right).unwrap_or(Ordering::Equal)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prefix {
    While,
    Until,
}

/// A callback with the authored value it came from, for located failures.
struct Located {
    callback: Callback,
    span: Range<usize>,
    /// The decoded callback text, and the body offset of its first byte:
    /// the site its member reads are joined at.
    text: String,
    start: usize,
}

/// A region's callbacks, parsed once.
struct Plan {
    positional: Option<Located>,
    filter: Option<Located>,
    sort: Option<Located>,
    sort_order: SortOrder,
    prefix: Option<(Prefix, Located)>,
    body_pattern: BindingPattern,
}

/// What the traversal reads and reports to.
pub(crate) struct Execution<'a, L: EvaluationLookup> {
    /// The body being expanded.
    pub content: &'a str,
    /// The document lookup every frame layers over.
    pub lookup: &'a L,
    /// The request's counters.
    pub budget: &'a IterationBudget,
    /// The document's error context for conditions.
    pub context: SourceContext,
    /// A directive's authored opener, when the body's map proves one.
    pub opener: AuthoredOpener<'a>,
    /// The report warnings and counters go to.
    pub report: &'a mut ComposeReport,
    /// Asked before each gate and after a false one; `true` ends the
    /// traversal with [`Halt::Blocked`].
    pub stop: &'a mut dyn FnMut(&ComposeReport) -> bool,
    /// Plans by region start, so a region invoked once per enclosing
    /// iteration parses its callbacks once.
    plans: HashMap<usize, Rc<Plan>>,
    /// Turns the member selectors a gate or callback reached into warnings.
    members: Option<BodyMembers<'a>>,
    /// Member warnings of callbacks not yet added to `report`; a callback
    /// evaluates behind a shared borrow. Added before the next gate's `stop`
    /// and when the traversal ends.
    member_warnings: RefCell<Vec<ComposeWarning>>,
    /// Whether this traversal only discovers the copies a body could have
    /// (see [`Self::new`]).
    discover: bool,
    /// Reports a gate that is always false.
    guards: Option<conditions::AuthoredGuards<'a>>,
    /// The frontmatter keys whose command a reference check left unrun (see
    /// [`Self::with_pending_outputs`]).
    pending_outputs: Option<std::collections::HashSet<String>>,
    /// The files bound to the source the innermost expanding region reads,
    /// keyed from that source, which its item locals keep.
    source_files: crate::markdown::compose::FileValueBindings,
}

/// The expansion of a body.
pub(crate) struct Expansion {
    pub output: String,
    pub splices: Vec<Splice>,
    pub scopes: ScopeRanges,
    /// Output runs a dry run or a reference check left as written and inert:
    /// a collection it could not expand. Later stages read them as data.
    pub inert: Vec<Range<usize>>,
    /// Output runs of `::block` regions a dry run could not decide, kept
    /// with their directive lines; no inclusion in one is read.
    pub unchecked: Vec<Range<usize>>,
}

impl<'a, L: EvaluationLookup> Execution<'a, L> {
    /// A traversal of `content`.
    ///
    /// With a [discovery](IterationBudget::discovery) budget the traversal
    /// is condition-blind and selection-blind, for pre-flight: every gate is
    /// taken, every source item gets a copy of the body in registration
    /// order, and no filter, sort, or prefix callback runs. Only the map
    /// expression runs, because a body's targets may read what it produces;
    /// a source, map, or pattern that cannot be read there leaves its names
    /// `null` instead of failing, since execution reports the failure if it
    /// reaches the item.
    pub(crate) fn new(
        content: &'a str,
        lookup: &'a L,
        budget: &'a IterationBudget,
        context: SourceContext,
        opener: AuthoredOpener<'a>,
        report: &'a mut ComposeReport,
        stop: &'a mut dyn FnMut(&ComposeReport) -> bool,
    ) -> Self {
        Self {
            content,
            lookup,
            budget,
            context,
            opener,
            report,
            stop,
            plans: HashMap::new(),
            members: None,
            member_warnings: RefCell::new(Vec::new()),
            discover: !budget.is_charging(),
            guards: None,
            pending_outputs: None,
            source_files: Default::default(),
        }
    }

    /// Leaves as written, like a dry run's unavailable source, a collection
    /// whose source reads one of `pending`: frontmatter keys whose command
    /// the reference check ahead of composition never runs, so they hold the
    /// command's text. Only the run knows the items, and so the copies and
    /// their inclusions. A discovery traversal reads every source as it is.
    pub(crate) fn with_pending_outputs(mut self, pending: Option<std::collections::HashSet<String>>) -> Self {
        self.pending_outputs = pending.filter(|pending| !pending.is_empty() && !self.discover);
        self
    }

    /// Reports each reached gate `guards` proves always false. A discovery
    /// traversal decides no gate.
    pub(crate) fn with_guards(mut self, guards: Option<conditions::AuthoredGuards<'a>>) -> Self {
        self.guards = guards.filter(|_| !self.discover);
        self
    }

    /// Reports the undeclared members each gate and callback reaches through
    /// `members`. A discovery traversal reports none.
    pub(crate) fn with_members(mut self, members: Option<BodyMembers<'a>>) -> Self {
        self.members = members.filter(|_| !self.discover);
        self
    }

    /// Adds the callbacks' pending member warnings to the report.
    fn flush_members(&mut self) {
        let pending = self.member_warnings.take();
        self.report.add_warnings(pending);
    }

    /// Expands the whole body: `nodes` are its top-level regions.
    ///
    /// ## Errors
    ///
    /// [`Halt::Blocked`] when `stop` ended it; [`Halt::Failed`] for the first
    /// failure.
    pub(crate) fn expand(&mut self, nodes: &[Node<'_>]) -> Result<Expansion, Halt> {
        let mut writer = ExpansionWriter::new(self.content.len(), self.budget);
        let path = IterationPath::empty();
        let rendered = self.render(&mut writer, 0..self.content.len(), nodes, None, &path);
        // Kept with a later failure, like every warning reported before it.
        self.flush_members();
        rendered?;
        let crate::markdown::compose::body_origin::WrittenExpansion { output, splices, scopes, inert, unchecked } = writer.finish();
        Ok(Expansion { output, splices, scopes, inert, unchecked })
    }

    fn render(
        &mut self,
        writer: &mut ExpansionWriter<'_>,
        range: Range<usize>,
        nodes: &[Node<'_>],
        scope: Option<&Arc<LexicalScope>>,
        path: &IterationPath,
    ) -> Result<(), Halt> {
        let mut cursor = range.start;
        for node in nodes {
            let copied = cursor..node.region.span().start;
            writer.copy(self.content, copied.clone(), path).map_err(|error| self.exhausted(copied, error))?;
            match node.region {
                Region::Page(region) => {
                    let top_level = range.start == 0 && range.end == self.content.len();
                    self.page(writer, region, node, scope, path, top_level)?;
                }
                Region::Collection(region) => self.collection(writer, region, node, scope, path)?,
            }
            cursor = node.region.span().end;
        }
        let copied = cursor..range.end;
        writer.copy(self.content, copied.clone(), path).map_err(|error| self.exhausted(copied, error))?;
        Ok(())
    }

    fn page(
        &mut self,
        writer: &mut ExpansionWriter<'_>,
        region: &PageBlockRegion,
        node: &Node<'_>,
        scope: Option<&Arc<LexicalScope>>,
        path: &IterationPath,
        top_level: bool,
    ) -> Result<(), Halt> {
        let enabled = match &region.options.when_expr {
            Some(_) if self.discover => true,
            Some(expression) => {
                let opener = &self.content[region.span.start..region.body_span.start.max(region.span.start)];
                let span = opener
                    .find(expression.as_str())
                    .map_or(region.span.start..region.span.start + 2, |at| {
                        region.span.start + at..region.span.start + at + expression.len()
                    });
                let start = condition_start(self.content, region.span.start, expression);
                match self.condition(expression, &region.span, region.start_line, scope, start) {
                    Ok(enabled) => enabled,
                    // As outside a collection, the block stays with its
                    // directive lines. Its body is expanded as if enabled,
                    // since a collection in it binds names only an
                    // expansion can.
                    Err(Halt::Unavailable(reason)) => {
                        self.defer(DeferredConstruct::BlockCondition, *reason, expression, &region.span, region.start_line);
                        let start = writer.len();
                        let opener = region.span.start..region.body_span.start;
                        writer.copy(self.content, opener.clone(), path).map_err(|error| self.exhausted(opener, error))?;
                        self.render(writer, region.body_span.clone(), &node.children, scope, path)?;
                        let closer = region.body_span.end..region.span.end;
                        writer.copy(self.content, closer.clone(), path).map_err(|error| self.exhausted(closer, error))?;
                        writer.mark_unchecked(start);
                        return Ok(());
                    }
                    Err(halt) => return Err(self.in_iteration(halt, span, path)),
                }
            }
            None => true,
        };
        if enabled {
            self.render(writer, region.body_span.clone(), &node.children, scope, path)?;
            self.report.page_blocks_rendered += 1;
        } else {
            self.report.page_blocks_skipped += 1;
            if top_level && let Some(condition) = &region.options.when_expr {
                let site = ConditionSite {
                    span: &region.span,
                    body_line: region.start_line,
                    opener: self.opener,
                    current: &|| self.context.clone(),
                };
                self.report.excluded_blocks.push(site.excluded_block(condition));
            }
        }
        Ok(())
    }

    /// Evaluates a `when` condition in `scope`: its context warnings are
    /// reported and `stop` is asked before it runs, as page blocks do. Its
    /// reached undeclared members, and an always-false warning, are reported
    /// after it runs, and `stop` is asked again when it is false; `start` is
    /// the body offset of its first byte.
    fn condition(
        &mut self,
        expression: &str,
        directive: &std::ops::Range<usize>,
        line: usize,
        scope: Option<&Arc<LexicalScope>>,
        start: usize,
    ) -> Result<bool, Halt> {
        let lookup = self.lookup;
        let context = self.context.clone();
        let current = || context.clone();
        let site = ConditionSite { span: directive, body_line: line, opener: self.opener, current: &current };
        let warnings = match scope {
            Some(scope) => conditions::collect_condition_context_warnings(
                expression,
                &ScopedLookup::new(lookup, Arc::clone(scope)),
                "condition",
            ),
            None => conditions::collect_condition_context_warnings(expression, lookup, "condition"),
        };
        for warning in warnings {
            self.report.add_warning(site.locate_warning(warning));
        }
        let pending = self.member_warnings.take();
        self.report.add_warnings(pending);
        if (self.stop)(self.report) {
            return Err(Halt::Blocked);
        }
        let mut observation = Observation::default();
        let gate = conditions::Gate::Region(directive);
        let verdict = match scope {
            Some(scope) => site.evaluate_gate(
                expression,
                &ScopedLookup::new(lookup, Arc::clone(scope)),
                &mut observation,
                self.guards,
                gate,
                self.report,
            ),
            None => site.evaluate_gate(expression, lookup, &mut observation, self.guards, gate, self.report),
        };
        // A failing gate still reports what it read before failing.
        self.report.add_unknown_root_candidates("condition", std::mem::take(&mut observation.roots), |_| {
            CandidateLocus::BodyLine(line)
        });
        if let Some(members) = &self.members {
            self.report.add_warnings(members.warnings(start, expression, &mut observation));
        }
        // A false gate may have reported itself always false.
        if matches!(verdict, Ok(false)) && (self.stop)(self.report) {
            return Err(Halt::Blocked);
        }
        verdict.map_err(|error| match &error {
            conditions::ConditionError::Eval { cause, .. } if let Some(reason) = cause.unavailable_reason() => {
                Halt::Unavailable(Box::new(reason.clone()))
            }
            _ => Halt::from(crate::markdown::compose::page_blocks::PageBlockError::from(error)),
        })
    }

    /// Records that a dry run left the `construct` at `span` (on body
    /// `line`) as written for `reason`; `authored` is its recorded text.
    fn defer(&self, construct: DeferredConstruct, reason: DeferralReason, authored: &str, span: &Range<usize>, line: usize) {
        let Some(session) = self.lookup.resolution_context_ref().and_then(|context| context.passive.as_ref()) else {
            return;
        };
        let context = self.context.clone();
        let current = || context.clone();
        let site = ConditionSite { span, body_line: line, opener: self.opener, current: &current };
        session.record(Deferral { construct, reason, authored: authored.to_string(), key: None, line: Some(site.located().1) });
    }

    fn plan(&mut self, region: &CollectionRegion) -> Result<Rc<Plan>, Halt> {
        if let Some(plan) = self.plans.get(&region.span.start) {
            return Ok(Rc::clone(plan));
        }
        let header = &region.header;
        let parse = |quoted: &QuotedExpression| -> Result<Located, Halt> {
            let callback = parse_callback(&quoted.text).map_err(|error| {
                failed(CollectionError::InvalidCallback {
                    site: self.site(quoted.span.clone(), &IterationPath::empty()),
                    message: error.to_string(),
                    rule: crate::markdown::compose::expression::CallbackRule::Syntax(error.failure),
                })
            })?;
            Ok(Located {
                callback,
                span: quoted.span.clone(),
                text: quoted.text.clone(),
                start: authored_origin(quoted),
            })
        };
        let optional = |quoted: &Option<QuotedExpression>| quoted.as_ref().map(&parse).transpose();
        let positional = optional(&header.callback)?;
        let prefix = match (&header.while_predicate, &header.until_predicate) {
            (Some(quoted), _) => Some((Prefix::While, parse(quoted)?)),
            (None, Some(quoted)) => Some((Prefix::Until, parse(quoted)?)),
            (None, None) => None,
        };
        let body_pattern = match &positional {
            Some(positional) => positional.callback.pattern.clone(),
            None => BindingPattern::Identifier("i".to_string()),
        };
        let plan = Rc::new(Plan {
            positional,
            filter: optional(&header.filter)?,
            sort: optional(&header.sort)?,
            sort_order: header.sort_order.as_ref().map_or(SortOrder::Asc, |order| order.value),
            prefix,
            body_pattern,
        });
        self.plans.insert(region.span.start, Rc::clone(&plan));
        Ok(plan)
    }

    /// An exhaustion located at `span`, the authored text whose work was
    /// being reserved.
    fn exhausted(&self, span: Range<usize>, error: IterationError) -> Halt {
        failed(CollectionError::Budget { site: Some(self.site(span, &error.path)), error: Box::new(error) })
    }

    /// A gate's failure inside a repeated copy, wrapped with the gate's site
    /// and the copy's items. The stage re-anchors the site to the loaded file
    /// with the collection failures it locates.
    fn in_iteration(&self, halt: Halt, span: Range<usize>, path: &IterationPath) -> Halt {
        match halt {
            Halt::Failed(error) if !path.is_empty() => Halt::Failed(Box::new(MarkdownError::InIteration(Box::new(
                IterationFailure {
                    location: Some(self.site(span, path).source),
                    iteration_path: path.clone(),
                    error,
                },
            )))),
            other => other,
        }
    }

    fn site(&self, span: Range<usize>, path: &IterationPath) -> CollectionSite {
        let mut located = site(self.content, Some(std::path::Path::new("document")), span);
        located.iteration_path = path.clone();
        located
    }

    fn collection(
        &mut self,
        writer: &mut ExpansionWriter<'_>,
        region: &CollectionRegion,
        node: &Node<'_>,
        scope: Option<&Arc<LexicalScope>>,
        path: &IterationPath,
    ) -> Result<(), Halt> {
        let plan = self.plan(region)?;
        self.check_names(&plan, path)?;
        let mark = writer.mark();
        match self.expand_collection(writer, region, node, &plan, scope, path) {
            // The region's names are bound only by the expansion, so its
            // text stays inert: nothing in it runs, and the empty-body
            // judgment cannot count on what it would have produced.
            Err(Halt::Unavailable(reason)) => {
                writer.rewind(mark);
                let span = region.span.clone();
                self.defer(DeferredConstruct::Collection, *reason, &self.content[span.clone()], &span, region.start_line);
                writer.copy_inert(self.content, span.clone(), path).map_err(|error| self.exhausted(span, error))
            }
            outcome => outcome,
        }
    }

    /// Runs `region`'s gate, reads its source, and expands its body.
    fn expand_collection(
        &mut self,
        writer: &mut ExpansionWriter<'_>,
        region: &CollectionRegion,
        node: &Node<'_>,
        plan: &Plan,
        scope: Option<&Arc<LexicalScope>>,
        path: &IterationPath,
    ) -> Result<(), Halt> {
        let header = &region.header;
        if !self.discover
            && let Some(when) = &header.when
            && !self
                .condition(&when.text, &region.span, region.start_line, scope, authored_origin(when))
                .map_err(|halt| self.in_iteration(halt, when.span.clone(), path))?
        {
            return Ok(());
        }

        let reference = header.source.value.as_str();
        if let Some(pending) = &self.pending_outputs
            && crate::markdown::compose::shell_expansion::template::candidate::reads_pending_target(
                &format!("{{{{ {reference} }}}}"),
                pending,
                scope.map(Arc::as_ref),
            )
        {
            // Only a reference check sets `pending_outputs`, and it records no
            // deferral (it has no passive session), so the reason is never
            // published; the source stands in for the command it waits on.
            return Err(Halt::Unavailable(Box::new(DeferralReason::Command { command: reference.to_string() })));
        }
        let value = match self.evaluate(scope, &Expr::Variable(reference.to_string())) {
            Ok(value) => value,
            Err(_) if self.discover => return Ok(()),
            Err(cause) => return Err(self.callback_failure(header.source.span.clone(), path, cause)),
        };
        let source = match IterableSource::capture(value) {
            Ok(source) => source,
            Err(_) if self.discover => return Ok(()),
            Err(error) => {
                return Err(failed(CollectionError::InvalidSource {
                    site: self.site(header.source.span.clone(), path),
                    kind: region.kind,
                    reference: reference.to_string(),
                    message: format!("`{reference}`: {error}"),
                    actual_type: error.kind().to_string(),
                    declared: false,
                }));
            }
        };

        let files = match scope {
            Some(scope) => ScopedLookup::new(self.lookup, Arc::clone(scope)).file_bindings(reference),
            None => self.lookup.file_bindings(reference),
        };
        // A nested region reads its own source; this one's comes back after.
        let outer = std::mem::replace(&mut self.source_files, files);
        writer.open_expansion();
        let outcome = self.iterate(writer, region, node, plan, &source, scope, path);
        writer.close_expansion();
        self.source_files = outer;
        outcome
    }

    /// Runs every pattern name past the protected-name check, as the passive
    /// analysis did, so a document that skipped analysis cannot shadow a
    /// reserved root.
    fn check_names(&self, plan: &Plan, path: &IterationPath) -> Result<(), Halt> {
        let callbacks = plan
            .positional
            .iter()
            .chain(plan.filter.iter())
            .chain(plan.sort.iter())
            .chain(plan.prefix.iter().map(|(_, located)| located));
        for located in callbacks {
            if let Err(protected) = check_local_names(located.callback.pattern.names(), self.lookup.binding_view()) {
                return Err(failed(CollectionError::InvalidCallback {
                    site: self.site(located.span.clone(), path),
                    message: protected.to_string(),
                    rule: crate::markdown::compose::expression::CallbackRule::ProtectedName(protected),
                }));
            }
        }
        Ok(())
    }

    fn evaluate(&self, scope: Option<&Arc<LexicalScope>>, expression: &Expr) -> Result<Value, ExpressionError> {
        match scope {
            Some(scope) => evaluate(expression, &ScopedLookup::new(self.lookup, Arc::clone(scope))),
            None => evaluate(expression, self.lookup),
        }
    }

    fn callback_failure(&self, span: Range<usize>, path: &IterationPath, cause: ExpressionError) -> Halt {
        if let Some(reason) = cause.unavailable_reason() {
            return Halt::Unavailable(Box::new(reason.clone()));
        }
        // A budget an inner callback (`map(…)` in the callback body)
        // exhausted is the region's exhaustion too, not a callback failure.
        if let ExpressionError::IterationLimit(error) = cause.without_callbacks() {
            return self.exhausted(span, (**error).clone());
        }
        failed(CollectionError::CallbackFailed { site: self.site(span, path), cause: Box::new(cause) })
    }

    /// Binds `pattern` to the entry's item in a new frame over `parent`.
    fn bind_entry(
        &self,
        parent: Option<&Arc<LexicalScope>>,
        pattern: &BindingPattern,
        entry: &SourceEntry<'_>,
        span: &Range<usize>,
        path: &IterationPath,
    ) -> Result<Arc<LexicalScope>, Halt> {
        use crate::markdown::compose::{EvaluatedValue, ValuePathSegment};
        // The item keeps the files bound to it in the source.
        let item = match entry.key() {
            Some(key) => ValuePathSegment::Key(key.to_string()),
            None => ValuePathSegment::Index(entry.index()),
        };
        let files = self.source_files.select(std::slice::from_ref(&item));
        // A dictionary entry is the object `{key, value}`: the files bound to
        // the source's value sit under its `value` member, and its `key`
        // binds none.
        let value_member = [ValuePathSegment::Key("value".to_string())];
        let item_files = match entry.key() {
            Some(_) => files.prefixed(&value_member),
            None => files,
        };
        let bindings: Vec<(String, EvaluatedValue)> = match pattern {
            BindingPattern::Identifier(name) => vec![(name.clone(), EvaluatedValue::new(entry.retained(), item_files))],
            BindingPattern::Fields(fields) => fields
                .iter()
                .map(|name| {
                    let at = [ValuePathSegment::Key(name.clone())];
                    entry
                        .field(name)
                        .map(|value| (name.clone(), EvaluatedValue::new(value.into_owned(), item_files.select(&at))))
                        .ok_or_else(|| self.missing_field("item", name, span, path))
                })
                .collect::<Result<_, _>>()?,
        };
        if bindings.iter().all(|(_, value)| value.bindings().is_empty()) {
            let plain = bindings.into_iter().map(|(name, value)| (name, value.into_value(), OverrideOrigin::Data)).collect();
            return Ok(frame(parent, plain));
        }
        Ok(match parent {
            Some(parent) => parent.child_tracked(bindings),
            None => LexicalScope::new_tracked(bindings),
        })
    }

    /// Binds `pattern` to a computed value (a map result), with the files
    /// its leaves are bound to.
    fn bind_value(
        &self,
        parent: Option<&Arc<LexicalScope>>,
        pattern: &BindingPattern,
        mapped: crate::markdown::compose::EvaluatedValue,
        span: &Range<usize>,
        path: &IterationPath,
    ) -> Result<Arc<LexicalScope>, Halt> {
        use crate::markdown::compose::{EvaluatedValue, ValuePathSegment};
        let (value, files) = mapped.into_parts();
        if !files.is_empty() {
            let tracked: Vec<(String, EvaluatedValue)> = match pattern {
                BindingPattern::Identifier(name) => vec![(name.clone(), EvaluatedValue::new(value, files))],
                BindingPattern::Fields(fields) => match value.as_object() {
                    Some(object) => fields
                        .iter()
                        .map(|name| {
                            let at = [ValuePathSegment::Key(name.clone())];
                            object
                                .get(name)
                                .map(|found| (name.clone(), EvaluatedValue::new(found.clone(), files.select(&at))))
                                .ok_or_else(|| self.missing_field("body", name, span, path))
                        })
                        .collect::<Result<_, _>>()?,
                    None => return self.bind_value(parent, pattern, EvaluatedValue::plain(value), span, path),
                },
            };
            return Ok(match parent {
                Some(parent) => parent.child_tracked(tracked),
                None => LexicalScope::new_tracked(tracked),
            });
        }
        let bindings = match pattern {
            BindingPattern::Identifier(name) => vec![(name.clone(), value, OverrideOrigin::Data)],
            BindingPattern::Fields(fields) => {
                let Some(object) = value.as_object() else {
                    return Err(failed(CollectionError::PatternMismatch {
                        site: self.site(span.clone(), path),
                        message: format!(
                            "the mapped result is {}, which cannot satisfy the pattern `{{{}}}`",
                            describe(&value),
                            fields.join(", ")
                        ),
                        mismatch: super::error::PatternFailure {
                            rule: super::error::PatternRule::NotAnObject, role: "body", field: None,
                            entry_type: Some(kind(&value).to_string()),
                        },
                    }));
                };
                fields
                    .iter()
                    .map(|name| {
                        object
                            .get(name)
                            .map(|found| (name.clone(), found.clone(), OverrideOrigin::Data))
                            .ok_or_else(|| self.missing_field("body", name, span, path))
                    })
                    .collect::<Result<_, _>>()?
            }
        };
        Ok(frame(parent, bindings))
    }

    fn missing_field(&self, role: &'static str, name: &str, span: &Range<usize>, path: &IterationPath) -> Halt {
        failed(CollectionError::PatternMismatch {
            site: self.site(span.clone(), path),
            message: format!("the item has no field `{name}`"),
            mismatch: super::error::PatternFailure {
                rule: super::error::PatternRule::MissingField, role, field: Some(name.to_string()), entry_type: None,
            },
        })
    }

    /// Evaluates `located` over `entry` in its own parameter frame.
    fn call(
        &self,
        located: &Located,
        parent: Option<&Arc<LexicalScope>>,
        entry: &SourceEntry<'_>,
        path: &IterationPath,
    ) -> Result<Value, Halt> {
        self.call_tracked(located, parent, entry, path).map(crate::markdown::compose::EvaluatedValue::into_value)
    }

    /// [`Self::call`], keeping the files the result's leaves are bound to:
    /// a mapper that returns its item, or a member of it, unchanged keeps
    /// the item's files; one that builds new text binds none.
    fn call_tracked(
        &self,
        located: &Located,
        parent: Option<&Arc<LexicalScope>>,
        entry: &SourceEntry<'_>,
        path: &IterationPath,
    ) -> Result<crate::markdown::compose::EvaluatedValue, Halt> {
        let frame = self.bind_entry(parent, &located.callback.pattern, entry, &located.span, path)?;
        let lookup = ScopedLookup::new(self.lookup, frame);
        let value = match &self.members {
            Some(members) => {
                let mut observation = Observation::default();
                let value = evaluate_observed_with_bindings(&located.callback.body, &lookup, &mut observation);
                let mut pending = self.member_warnings.borrow_mut();
                // Every item reaches the same sites; keep each warning once.
                for warning in members.warnings(located.start, &located.text, &mut observation) {
                    if !pending.contains(&warning) {
                        pending.push(warning);
                    }
                }
                value
            }
            None => evaluate_with_bindings(&located.callback.body, &lookup),
        };
        value.map_err(|cause| self.callback_failure(located.span.clone(), path, cause))
    }

    fn sort_key(
        &self,
        located: &Located,
        parent: Option<&Arc<LexicalScope>>,
        entry: &SourceEntry<'_>,
        first: Option<&SortKey>,
        path: &IterationPath,
    ) -> Result<SortKey, Halt> {
        let value = self.call(located, parent, entry, path)?;
        let key = match &value {
            Value::Number(number) => SortKey::Number(number.clone()),
            Value::String(text) => SortKey::Text(text.clone()),
            other => {
                return Err(failed(CollectionError::InvalidSortKey {
                    site: self.site(located.span.clone(), path),
                    message: format!("the sort key is {}; a key must be a number or a string", describe(other)),
                    found: describe(other).trim_start_matches("an ").trim_start_matches("a ").to_string(),
                    earlier: None,
                }));
            }
        };
        if let Some(first) = first
            && first.kind() != key.kind()
        {
            return Err(failed(CollectionError::InvalidSortKey {
                site: self.site(located.span.clone(), path),
                message: format!(
                    "the sort key is a {} but earlier keys are {}s; keys must all be numbers or all be strings",
                    key.kind(),
                    first.kind()
                ),
                found: key.kind().to_string(),
                earlier: Some(first.kind()),
            }));
        }
        Ok(key)
    }

    #[allow(clippy::too_many_arguments)]
    fn iterate(
        &mut self,
        writer: &mut ExpansionWriter<'_>,
        region: &CollectionRegion,
        node: &Node<'_>,
        plan: &Plan,
        source: &IterableSource,
        scope: Option<&Arc<LexicalScope>>,
        path: &IterationPath,
    ) -> Result<(), Halt> {
        let collection = region.header.source.value.as_str();
        let item_path = |entry: &SourceEntry<'_>| -> IterationPath {
            path.pushed(IterationFrame { collection: collection.to_string(), position: entry.position() })
        };
        // The selecting callbacks, positional first for a filter.
        let selectors = || {
            let positional = (region.kind == CollectionKind::Filter).then_some(plan.positional.as_ref()).flatten();
            positional.into_iter().chain(plan.filter.as_ref())
        };

        let stops = |plan: &Plan, this: &Self, entry: &SourceEntry<'_>, item: &IterationPath| -> Result<bool, Halt> {
            let Some((kind, located)) = &plan.prefix else {
                return Ok(false);
            };
            let truthy = is_truthy(&this.call(located, scope, entry, item)?);
            Ok(match kind {
                Prefix::While => !truthy,
                Prefix::Until => truthy,
            })
        };

        if self.discover {
            for entry in source.entries() {
                let item = item_path(&entry);
                self.emit(writer, region, node, plan, scope, &entry, &item)?;
            }
            return Ok(());
        }

        match &plan.sort {
            None => {
                for entry in source.entries() {
                    let item = item_path(&entry);
                    self.budget.reserve_visit(&item).map_err(|error| self.exhausted(region.span.start..region.header_span.end, error))?;
                    if !self.selected(selectors(), scope, &entry, &item)? {
                        continue;
                    }
                    if stops(plan, self, &entry, &item)? {
                        break;
                    }
                    self.emit(writer, region, node, plan, scope, &entry, &item)?;
                }
            }
            Some(sort) => {
                let mut kept: Vec<(SourceEntry<'_>, SortKey)> = Vec::new();
                for entry in source.entries() {
                    let item = item_path(&entry);
                    self.budget.reserve_visit(&item).map_err(|error| self.exhausted(region.span.start..region.header_span.end, error))?;
                    if !self.selected(selectors(), scope, &entry, &item)? {
                        continue;
                    }
                    let key = self.sort_key(sort, scope, &entry, kept.first().map(|(_, key)| key), &item)?;
                    kept.push((entry, key));
                }
                // `sort_by` is stable, so descending order keeps equal keys
                // in their previous order instead of reversing them.
                match plan.sort_order {
                    SortOrder::Asc => kept.sort_by(|left, right| left.1.compare(&right.1)),
                    SortOrder::Desc => kept.sort_by(|left, right| right.1.compare(&left.1)),
                }
                for (entry, _) in &kept {
                    let item = item_path(entry);
                    if stops(plan, self, entry, &item)? {
                        break;
                    }
                    self.emit(writer, region, node, plan, scope, entry, &item)?;
                }
            }
        }
        Ok(())
    }

    /// Whether every selector keeps `entry`, stopping at the first that does
    /// not.
    fn selected<'s>(
        &self,
        selectors: impl Iterator<Item = &'s Located>,
        scope: Option<&Arc<LexicalScope>>,
        entry: &SourceEntry<'_>,
        path: &IterationPath,
    ) -> Result<bool, Halt> {
        for selector in selectors {
            if !is_truthy(&self.call(selector, scope, entry, path)?) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Prepares the body for one retained item.
    #[allow(clippy::too_many_arguments)]
    fn emit(
        &mut self,
        writer: &mut ExpansionWriter<'_>,
        region: &CollectionRegion,
        node: &Node<'_>,
        plan: &Plan,
        scope: Option<&Arc<LexicalScope>>,
        entry: &SourceEntry<'_>,
        item: &IterationPath,
    ) -> Result<(), Halt> {
        let (pattern_span, positional) = match &plan.positional {
            Some(located) => (located.span.clone(), Some(located)),
            None => (region.header_span.clone(), None),
        };
        let bound = match (region.kind, positional) {
            (CollectionKind::Map, Some(mapper)) => self
                .call_tracked(mapper, scope, entry, item)
                .and_then(|mapped| self.bind_value(scope, &plan.body_pattern, mapped, &pattern_span, item)),
            _ => self.bind_entry(scope, &plan.body_pattern, entry, &pattern_span, item),
        };
        let body = match bound {
            Ok(body) => body,
            Err(Halt::Failed(_)) if self.discover => {
                frame(scope, plan.body_pattern.names().map(|name| (name.to_string(), Value::Null, OverrideOrigin::Data)).collect())
            }
            Err(halt) => return Err(halt),
        };
        writer.open_iteration(Arc::clone(&body), item.clone());
        let rendered = self.render(writer, region.body_span.clone(), &node.children, Some(&body), item);
        writer.close_iteration();
        rendered
    }
}

fn frame(parent: Option<&Arc<LexicalScope>>, bindings: Vec<(String, Value, OverrideOrigin)>) -> Arc<LexicalScope> {
    match parent {
        Some(parent) => parent.child_with_origins(bindings),
        None => LexicalScope::with_origins(bindings),
    }
}

/// The value's JSON kind as a type name, for an event's `entry_type`.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn describe(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_compare_exactly_for_integers_and_numerically_otherwise() {
        let number = |text: &str| serde_json::from_str::<Number>(text).unwrap();
        assert_eq!(compare_numbers(&number("9007199254740993"), &number("9007199254740992")), Ordering::Greater);
        assert_eq!(compare_numbers(&number("-1"), &number("0.5")), Ordering::Less);
        assert_eq!(compare_numbers(&number("2"), &number("2.0")), Ordering::Equal);
    }

    #[test]
    fn sort_keys_of_different_kinds_name_their_kind() {
        assert_eq!(SortKey::Text("a".into()).kind(), "string");
        assert_eq!(SortKey::Number(Number::from(1)).kind(), "number");
    }
}
