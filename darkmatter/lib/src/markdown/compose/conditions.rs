//! Shared condition evaluation for `when=` expressions.
//!
//! This module provides the condition evaluator used by both page blocks
//! and transclusion `when` clauses. It was promoted from
//! `transclusion/conditions.rs` to avoid cross-module coupling.
//!
//! Conditions parse and evaluate using the shared
//! [`expression`](super::expression) engine; the same operators, helpers,
//! truthiness rules, and access semantics are available here as in
//! `{{ ... }}` interpolation. See the
//! [Darkmatter Expressions](../../../../docs/topics/darkmatter-expressions.md)
//! topic for the full grammar.

use super::expression::absence::MissingRootObserver;
use super::site_scope::AuthoredOpener;
use crate::markdown::types::AuthoredSpan;
use super::expression::{
    CtxLookup, EvaluationLookup, ExpressionError, ResolutionContext, ResolvedBinding, fm_namespace,
    evaluate,
    evaluate_observed, is_truthy,
    parse, parse_spanned,
};
use super::interpolation::Evaluator;
use super::body_origin::{AuthoredBody, BodyOrigin};
use super::directive_targets::{GuardOwner, when_value};
use crate::markdown::Markdown;
use crate::markdown::compose::{ComposeReport, ComposeWarning};
use crate::user_events::{Classification, classification::Condition};
use super::expression::{SpannedExpr, SpannedExprKind};
use super::parse_utils::Cursor;
use std::borrow::Cow;
use biscuit_terminal::errors::SourceContext;
use serde_json::Value;
use std::ops::Range;
use std::path::PathBuf;
use tracing::{debug, trace};

/// The code of the warning for a `when=` condition that is always false
/// where it guards an inclusion.
pub(crate) const CONSTANT_FALSE_CONDITION_CODE: &str = "condition/always-false";

/// Errors from condition parsing or evaluation.
#[derive(Debug, thiserror::Error)]
pub enum ConditionError {
    /// Failed to parse a condition expression.
    #[error("Failed to parse condition '{expr}' at line {line}: {message}")]
    Parse {
        ctx: Box<SourceContext>,
        expr: String,
        line: usize,
        message: String,
        /// The syntax rule the condition broke, which an event sends in
        /// place of `message`.
        failure: simplified_schema::expression::SyntaxFailure,
        /// Byte range in `expr` that the parser identified as problematic.
        ///
        /// When the parser reports only a single byte position, darkmatter
        /// records a single-point span at that offset. If no position can be
        /// recovered, the span falls back to the full expression.
        span: Range<usize>,
        /// The directive's opener when `ctx` is its loaded file, which makes
        /// `line` an authored line; `None` when `ctx` is the current body.
        authored: Option<AuthoredSpan>,
    },
    /// Failed to evaluate a condition expression.
    #[error("Failed to evaluate condition '{expr}' at line {line}: {cause}")]
    Eval {
        ctx: Box<SourceContext>,
        expr: String,
        line: usize,
        /// The typed evaluation failure, kept so a caller can tell a missing
        /// runtime context capture from an authoring mistake.
        #[source]
        cause: Box<ExpressionError>,
        /// As for [`Self::Parse`].
        authored: Option<AuthoredSpan>,
    },
}

/// Where one `when=` condition sits, for its failure and its warnings: the
/// loaded file and its authored opener when the body's map proves them,
/// otherwise the current body and its line. Resolved only for a finding: a
/// repeated body evaluates its gates once per copy, and resolving one reads
/// the filesystem.
pub(crate) struct ConditionSite<'a> {
    /// The directive in the current body.
    pub(crate) span: &'a Range<usize>,
    /// Its one-based line there.
    pub(crate) body_line: usize,
    /// [`authored_opener`](super::site_scope::authored_opener) of the body.
    pub(crate) opener: AuthoredOpener<'a>,
    /// The current body's error context.
    pub(crate) current: &'a dyn Fn() -> SourceContext,
}

impl ConditionSite<'_> {
    pub(crate) fn located(&self) -> (SourceContext, usize, Option<AuthoredSpan>) {
        match (self.opener)(self.span) {
            Some((context, span)) => (context, span.line(), Some(span)),
            None => ((self.current)(), self.body_line, None),
        }
    }

    pub(crate) fn excluded_block(&self, condition: &str) -> crate::findings::ExcludedBlock {
        let (context, authored) = (self.opener)(self.span).unzip();
        crate::findings::ExcludedBlock {
            line: authored.as_ref().map_or(self.body_line, AuthoredSpan::line),
            authored_column: authored.as_ref().map(AuthoredSpan::column),
            condition: condition.to_owned(),
            excerpt: authored.zip(context).and_then(|(span, context)| span.excerpt(Some(context.display))),
        }
    }

    /// `warning`, a finding of this condition, at this site.
    pub(crate) fn locate_warning(&self, warning: ComposeWarning) -> ComposeWarning {
        let warning = warning.at_line(self.body_line);
        match (self.opener)(self.span) {
            Some((context, span)) => warning.at_authored(Some(context.display), &span),
            None => warning,
        }
    }

    /// [`evaluate_condition_observed`] at this site.
    pub(crate) fn evaluate<L: EvaluationLookup, O: MissingRootObserver>(
        &self,
        expr: &str,
        state: &L,
        observer: &mut O,
    ) -> Result<bool, ConditionError> {
        evaluate_at(expr, state, observer, || self.located()).map(|(_, holds)| holds)
    }

    /// [`Self::evaluate`] for the reached `when=` of `gate`. When `guards`
    /// proves the gate guards an authored inclusion and the condition is
    /// [constant](is_constant) and false, `report` also gets one
    /// `condition/always-false` warning per authored condition.
    pub(crate) fn evaluate_gate<L: EvaluationLookup, O: MissingRootObserver>(
        &self,
        expr: &str,
        state: &L,
        observer: &mut O,
        guards: Option<AuthoredGuards<'_>>,
        gate: Gate<'_>,
        report: &mut ComposeReport,
    ) -> Result<bool, ConditionError> {
        let (parsed, holds) = evaluate_at(expr, state, observer, || self.located())?;
        if !holds
            && is_constant(&parsed)
            && let Some(guard) = guards.and_then(|guards| guards.constant_guard(gate, expr))
        {
            let warning = ComposeWarning::new(
                "condition",
                format!(
                    "The `{}` condition is always false, so composition skips the inclusion or region it guards.",
                    guard.owner.token()
                ),
            )
            .with_event_facts(
                Classification::Condition(Condition::AlwaysFalse),
                serde_json::json!({ "directive": guard.owner.token() }),
            )
            .at_line(self.body_line);
            let warning = match guard.located {
                Some((context, span)) => warning.at_authored(Some(context.display), &span),
                None => warning,
            };
            report.add_constant_false_condition(guard.condition, warning);
        }
        Ok(holds)
    }
}

/// Where a reached `when=` sits in the current body.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Gate<'a> {
    /// The `::block`, `::map`, or `::filter` region at this span.
    Region(&'a Range<usize>),
    /// The `::file`, `::code`, or `::url` directive line at this span.
    Inclusion(&'a Range<usize>),
}

/// What tells a reached `when=` whether it reports `condition/always-false`:
/// the document, the map from its current body to its loaded text, and its
/// authored body. Only composition and its preview report the warning:
/// reference analysis and approval discovery walk the same gates and get
/// none ([`Self::new`]).
#[derive(Clone, Copy)]
pub(crate) struct AuthoredGuards<'a> {
    markdown: &'a Markdown,
    origin: Option<&'a BodyOrigin>,
    authored: &'a AuthoredBody,
}

/// A constant-false gate's authored facts.
struct ConstantGuard {
    owner: GuardOwner,
    /// The authored condition's range in the loaded text, or in the authored
    /// body when the document has no loaded text.
    condition: Range<usize>,
    located: Option<(SourceContext, AuthoredSpan)>,
}

impl<'a> AuthoredGuards<'a> {
    /// `None` unless `options` composes `markdown` (or previews it) and its
    /// body keeps its authored map. `origin` maps the current body to the
    /// loaded text.
    pub(crate) fn new(
        markdown: &'a Markdown,
        origin: Option<&'a BodyOrigin>,
        authored: Option<&'a AuthoredBody>,
        options: &crate::markdown::compose::ComposeRequest,
    ) -> Option<Self> {
        use super::context::options::BodyInclusionMode;
        (options.body_inclusion_mode == BodyInclusionMode::Compose).then_some(())?;
        Some(Self { markdown, origin, authored: authored? })
    }

    /// The authored facts of `gate` when its `when=` value, evaluated as
    /// `evaluated`, is authored syntax copied unchanged into the current body
    /// (compared once its quoted escapes are [decoded](decoded_value)) and the
    /// gate guards an authored inclusion: its own, or (a region) one
    /// in its body. `None` otherwise, including for a condition written with
    /// `{{ }}`.
    fn constant_guard(&self, gate: Gate<'_>, evaluated: &str) -> Option<ConstantGuard> {
        let current = self.markdown.content();
        let sites = self.authored.inclusion_sites();
        let (owner, when, line_start) = match gate {
            Gate::Region(span) => {
                let start = self.authored.project(current, &(span.start..span.start + 1))?.start;
                let region = sites.region_at(start)?;
                if !sites.has_inclusion_in(&region.body) {
                    return None;
                }
                (region.owner, region.when.clone()?, span.start)
            }
            Gate::Inclusion(span) => {
                let line = current.get(span.clone())?;
                let keyword = span.start + (line.len() - line.trim_start_matches([' ', '\t']).len());
                let site = self.authored.inclusion_at(current, &(keyword..keyword + 2))?;
                (GuardOwner::of_inclusion(site.kind)?, site.when.clone()?, span.start)
            }
        };
        let written = decoded_value(self.authored.text(), &when)?;
        if written != evaluated || written.contains("{{") {
            return None;
        }
        // The value the gate read is that authored value, copied unchanged.
        let value = when_value(current, line_start)?;
        if self.authored.project(current, &value).as_ref() != Some(&when) {
            return None;
        }
        let loaded = self
            .origin
            .filter(|origin| origin.describes(current))
            .zip(self.markdown.loaded_source_context_for_errors())
            .and_then(|(origin, context)| {
                let range = origin.project_whole(&value, &context.content)?;
                let span = AuthoredSpan::locate(&context.content, range.clone())?.retaining(&context.content);
                Some((range, context, span))
            });
        Some(match loaded {
            Some((range, context, span)) => ConstantGuard { owner, condition: range, located: Some((context, span)) },
            None => ConstantGuard { owner, condition: when, located: None },
        })
    }
}

/// The value authored at `when` (delimiters excluded) as the gate reads it:
/// a quoted value with its escapes decoded, a bare value as written. `None`
/// when the quoted value does not close exactly at `when.end`.
pub(crate) fn decoded_value<'t>(text: &'t str, when: &Range<usize>) -> Option<Cow<'t, str>> {
    let written = text.get(when.clone())?;
    let quote = when.start.checked_sub(1).and_then(|open| text.as_bytes().get(open));
    let Some(&quote @ (b'"' | b'\'')) = quote else {
        return Some(Cow::Borrowed(written));
    };
    if text.as_bytes().get(when.end) != Some(&quote) {
        return Some(Cow::Borrowed(written));
    }
    let quoted = text.get(when.start - 1..=when.end)?;
    let mut cursor = Cursor::new(quoted);
    let mapped = cursor.read_quoted_value_mapped(1).ok()?;
    cursor.is_eof().then_some(Cow::Owned(mapped.decoded))
}

/// Whether `expr` reads nothing at all: no property, global, or call in any
/// branch, including one that evaluation skips. `null` parses as a variable
/// read and so is not constant. `a && b` parses as the call `and(a, b)`
/// spanning from its first operand, which tells it from an authored
/// `and(a, b)` call: the operator is constant, the call is not.
fn is_constant(expr: &SpannedExpr) -> bool {
    match &expr.kind {
        SpannedExprKind::Variable(_) | SpannedExprKind::CallbackCall { .. } => false,
        SpannedExprKind::FunctionCall { name, args } => {
            name == "and"
                && args.len() == 2
                && args[0].span.start == expr.span.start
                && args.iter().all(is_constant)
        }
        SpannedExprKind::StringLiteral(_) | SpannedExprKind::NumberLiteral(_) | SpannedExprKind::BoolLiteral(_) => true,
        SpannedExprKind::ArrayLiteral(items) => items.iter().all(is_constant),
        SpannedExprKind::ObjectLiteral(entries) => entries.iter().all(|entry| is_constant(entry.value())),
        SpannedExprKind::UnaryNot(inner) | SpannedExprKind::UnaryMinus(inner) | SpannedExprKind::Paren(inner) => {
            is_constant(inner)
        }
        SpannedExprKind::MemberAccess { base, .. } => is_constant(base),
        SpannedExprKind::Binary { left, right, .. }
        | SpannedExprKind::LogicalOr { left, right }
        | SpannedExprKind::Comparison { left, right, .. }
        | SpannedExprKind::Index { base: left, index: right } => is_constant(left) && is_constant(right),
        SpannedExprKind::Ternary { condition, then_branch, else_branch } => {
            is_constant(condition) && is_constant(then_branch) && is_constant(else_branch)
        }
    }
}

impl ConditionError {
    /// The one next step for this failure: its status block's hint and its
    /// diagnostic's.
    pub fn remedy(&self) -> String {
        match self {
            Self::Parse { .. } => "correct the `when=` condition's expression syntax".to_string(),
            Self::Eval { .. } => "correct the `when=` condition, or supply the values it reads".to_string(),
        }
    }
}

impl biscuit_terminal::errors::BlockError for ConditionError {
    fn status_block(
        &self,
        _term: &biscuit_terminal::terminal::Terminal,
    ) -> biscuit_terminal::components::status_block::StatusBlock {
        use biscuit_terminal::components::prose::Prose;
        use biscuit_terminal::components::status::StatusState;
        use biscuit_terminal::components::status_block::StatusBlock;
        use biscuit_terminal::errors::{ErrorHeader, StatusBlockExt};

        let operator_hint = "Operators: <cyan>&&  ||  !  ==  !=  >  >=  <  <=  +  -  *  /  %  []  .</cyan> | Helpers: <cyan>has_key, contains, length, number, round, min, max, abs, first, last, is_string, is_number, is_array, is_null, is_object, is_empty, starts_with, ends_with, lower, upper, capitalize, kebab_case, snake_case, camel_case, pascal_case, title_case, is_date, is_date_time, is_today, is_yesterday, is_tomorrow, is_this_month, is_this_year</cyan>";

        let hint = crate::markdown::errors::remedy_hint(&self.remedy());
        let block = match self {
            ConditionError::Parse {
                ctx,
                expr,
                line,
                message,
                span,
                ..
            } => {
                let body = vec![
                    Prose::new(format!(
                        "Condition parsing failed for <cyan>when=\"{}\"</cyan>:",
                        expr
                    )),
                    ctx.excerpt_prose(*line, 1, "md"),
                    Prose::new(format!(
                        "{} <red><b>^</b></red> (near position {})",
                        " ".repeat(span.start),
                        span.start
                    )),
                    Prose::new(format!("<dim>Message:</dim> {message}")),
                    Prose::new(operator_hint),
                ];

                StatusBlock::new(StatusState::Error)
                    .error_header(ErrorHeader::new("ConditionError", "parse failed"))
                    .body(body)
            }

            ConditionError::Eval {
                ctx,
                expr,
                line,
                cause,
                ..
            } => {
                let body = vec![
                    Prose::new(format!(
                        "Condition evaluation failed for <cyan>when=\"{}\"</cyan>:",
                        expr
                    )),
                    ctx.excerpt_prose(*line, 1, "md"),
                    Prose::new(crate::markdown::errors::hint_rows(&format!("<dim>Error:</dim> {cause}"))),
                ];

                StatusBlock::new(StatusState::Error)
                    .error_header(ErrorHeader::new("ConditionError", "evaluation failed"))
                    .body(body)
            }
        };
        block.hint(hint)
    }
}

/// Evaluates a `when` condition expression against an effective state.
///
/// This is the primary entry point for condition evaluation in the compose
/// pipeline. It parses the expression with the one expression grammar and
/// judges the result by truthiness.
///
/// ## Returns
///
/// - `Ok(true)` when the expression evaluates to a truthy value
/// - `Ok(false)` when the expression evaluates to a falsy value
///
/// ## Errors
///
/// Returns [`ConditionError::Parse`] when the expression cannot be parsed,
/// or [`ConditionError::Eval`] when evaluation fails (e.g. unknown function).
/// Both variants include the source expression, line number, and source context.
pub fn evaluate_condition<L: EvaluationLookup>(
    expr: &str,
    state: &L,
    line: usize,
    ctx: SourceContext,
) -> Result<bool, ConditionError> {
    evaluate_condition_observed(expr, state, line, ctx, &mut ())
}

/// [`evaluate_condition`], reporting each evaluated read of an absent property to
/// `observer`. The whole condition is an ordinary position: a bare
/// `when="x"` is a gate, not an absence check, so a misspelled gate is
/// reported rather than silently disabling content.
pub(crate) fn evaluate_condition_observed<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &str,
    state: &L,
    line: usize,
    ctx: SourceContext,
    observer: &mut O,
) -> Result<bool, ConditionError> {
    trace!(expr = %expr, line, "conditions: evaluating");
    evaluate_at(expr, state, observer, || (ctx, line, None)).map(|(_, holds)| holds)
}

/// [`evaluate_condition_observed`], asking `site` for the context, line, and
/// authored opener a failure names only if it fails. Returns the parsed
/// condition, spans kept, with its verdict.
fn evaluate_at<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &str,
    state: &L,
    observer: &mut O,
    site: impl FnOnce() -> (SourceContext, usize, Option<AuthoredSpan>),
) -> Result<(SpannedExpr, bool), ConditionError> {
    let parsed = match parse_spanned(expr) {
        Ok(parsed) => parsed,
        Err(error) => {
            let (ctx, line, authored) = site();
            return Err(ConditionError::Parse {
                ctx: Box::new(ctx),
                expr: expr.to_string(),
                line,
                message: error.message.clone(),
                failure: error.failure.clone(),
                span: parse_error_span(expr, error.position),
                authored,
            });
        }
    };

    let value = match evaluate_observed(&parsed.erase(), state, observer) {
        Ok(value) => value,
        Err(error) => {
            let (ctx, line, authored) = site();
            return Err(ConditionError::Eval {
                ctx: Box::new(ctx),
                expr: expr.to_string(),
                line,
                cause: Box::new(error),
                authored,
            });
        }
    };

    let result = is_truthy(&value);
    debug!(expr = %expr, result, "conditions: evaluated");

    Ok((parsed, result))
}

/// Collects context-typo warnings for a `when=` condition expression.
///
/// Parses `expr` and walks the resulting AST for `ctx.*`
/// references that do not resolve to a known runtime context variable, reusing
/// the same AST-based check as `{{ ... }}` interpolation. Because the walk is
/// parser-aware, a string literal such as `state == "ctx.toady"` never triggers
/// a warning — only genuine `ctx.*` variable references do.
///
/// Parse failures yield no warnings here: a malformed condition is surfaced as
/// a fatal [`ConditionError::Parse`] by [`evaluate_condition`] at evaluation
/// time, so this additive diagnostic stays silent rather than double-reporting.
///
/// `warning_stage` labels the produced [`ComposeWarning`]s (e.g. `"condition"`).
pub fn collect_condition_context_warnings<L: EvaluationLookup>(
    expr: &str,
    state: &L,
    warning_stage: &'static str,
) -> Vec<ComposeWarning> {
    let Ok(parsed) = parse(expr) else {
        return Vec::new();
    };
    Evaluator::new(state).collect_context_warnings(&parsed, warning_stage)
}

fn parse_error_span(expr: &str, position: usize) -> Range<usize> {
    if expr.is_empty() {
        return 0..0;
    }

    let start = position.min(expr.len());
    let end = (start.saturating_add(1)).min(expr.len());
    if start == end {
        0..expr.len()
    } else {
        start..end
    }
}

#[allow(dead_code)]
fn caret_marker(input: &str, byte_offset: usize) -> String {
    let clamped = byte_offset.min(input.len());
    let column = input
        .char_indices()
        .take_while(|(idx, _)| *idx < clamped)
        .count();
    format!("  {}^", " ".repeat(column))
}

/// Evaluates a condition expression against plain JSON data without
/// constructing an [`EffectiveState`].
///
/// This is a shortcut for external callers who only need the boolean
/// DSL with no frontmatter pipeline involvement.
///
/// ## Resolution Order
///
/// 1. **Top-level properties** are resolved against the provided `data`.
/// 2. **`env.*` properties** are resolved against `context`'s environment.
/// 3. **`ctx.*` properties** are resolved via lazy runtime context capture
///    based on the referenced context group.
/// 4. **Unprefixed missing keys** fall back to the `ctx.*` namespace
///    (same behavior as [`EffectiveState`]).
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::compose::conditions::evaluate_condition_against;
/// use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
/// use serde_json::json;
///
/// let context = build_resolution_context(&RequestSnapshot::new(std::env::temp_dir())).unwrap();
/// let data = json!({ "draft": true, "audience": "internal" });
/// let result = evaluate_condition_against(
///     "draft && audience == 'internal'",
///     &data,
///     &context,
/// ).unwrap();
/// assert!(result);
/// ```
///
/// ## Returns
///
/// - `Ok(true)` when the expression evaluates to a truthy value
/// - `Ok(false)` when the expression evaluates to a falsy value
///
/// ## Errors
///
/// Returns [`ConditionError::Parse`] when the expression cannot be parsed,
/// or [`ConditionError::Eval`] when evaluation fails (e.g. unknown function).
/// Both variants use line `1` for the shortcut API.
///
/// ## Notes
///
/// - [`ConditionError`] implements [`biscuit_terminal::errors::BlockError`],
///   so parse and evaluation failures can be rendered as status blocks.
/// - Context capture is lazy: only the context groups actually referenced
///   by the expression are captured, and only when needed.
pub fn evaluate_condition_against(
    expr: &str,
    data: &Value,
    context: &biscuit_file::FileResolutionContext,
) -> Result<bool, ConditionError> {
    // A standalone context owns its own data runtime, so a read here joins
    // no composition's read set.
    evaluate_condition_in(expr, data, &ResolutionContext::new(context.clone()))
}

/// [`evaluate_condition_against`] in an expression context the caller
/// already owns.
///
/// A caller inside a composition passes the context its request built, so a
/// read-side call in the condition (`file_exists`, `frontmatter`, …) reports
/// into the command's read set and shares its data memo. The context's
/// remote runtime, if any, also serves URL arguments.
///
/// ## Errors
///
/// As [`evaluate_condition_against`].
pub fn evaluate_condition_in(
    expr: &str,
    data: &Value,
    resolution: &ResolutionContext,
) -> Result<bool, ConditionError> {
    let work_dir = resolution.cwd.as_path();
    trace!(expr = %expr, "conditions: evaluating against plain data");

    // Shortcut API uses a synthetic source context since it's typically
    // evaluating in-memory or transient expressions.
    let ctx = SourceContext::new(
        work_dir.join("<transient>"),
        PathBuf::from("<transient>"),
        expr.to_string(),
    );

    let parsed = parse(expr).map_err(|e| ConditionError::Parse {
        ctx: Box::new(ctx.clone()),
        expr: expr.to_string(),
        line: 1,
        message: e.message.clone(),
        failure: e.failure.clone(),
        span: parse_error_span(expr, e.position),
        authored: None,
    })?;

    let lookup = ShortcutLookup::in_context(data, resolution);
    let value = evaluate(&parsed, &lookup).map_err(|error| ConditionError::Eval {
        ctx: Box::new(ctx),
        expr: expr.to_string(),
        line: 1,
        cause: Box::new(error),
        authored: None,
    })?;

    let result = is_truthy(&value);
    debug!(expr = %expr, result, "conditions: evaluated against plain data");

    Ok(result)
}

/// Lookup implementation for the shortcut API that resolves variables
/// against plain JSON data, environment variables, and lazily-captured
/// runtime context.
pub(crate) struct ShortcutLookup<'a> {
    /// Plain data payload for top-level and nested lookups.
    data: &'a Value,
    /// Lazy-capturing `ctx.*` resolver.
    ctx: CtxLookup<'a>,
    /// The caller's context: read-side functions resolve through it and
    /// `env.*` reads its environment.
    resolution_context: ResolutionContext,
}

impl<'a> ShortcutLookup<'a> {
    /// A lookup with its own standalone context, as
    /// [`evaluate_condition_against`] builds.
    #[cfg(test)]
    pub(crate) fn new(data: &'a Value, context: &'a biscuit_file::FileResolutionContext) -> Self {
        Self {
            data,
            ctx: CtxLookup::new(context.cwd(), context.env()),
            // Local-only: `absolute`/`relative`/`file_exists`/… need the
            // context but no remote runtime.
            resolution_context: ResolutionContext::new(context.clone()),
        }
    }

    /// Looks up a value from the plain data payload using dot notation.
    fn get_from_data(&self, path: &str) -> Option<Value> {
        let parts: Vec<&str> = path.split('.').collect();
        if parts.is_empty() {
            return None;
        }

        let mut current = self.data.get(parts[0])?.clone();

        for part in &parts[1..] {
            current = match current {
                Value::Object(obj) => obj.get(*part)?.clone(),
                _ => return None,
            };
        }

        Some(current)
    }

    /// A lookup reading `data` whose read-side functions resolve through
    /// `resolution`, sharing its data runtime and remote runtime.
    pub(crate) fn in_context(data: &'a Value, resolution: &'a ResolutionContext) -> Self {
        let context = &resolution.file_resolution_context;
        Self {
            data,
            ctx: CtxLookup::new(context.cwd(), context.env()),
            resolution_context: resolution.clone(),
        }
    }

    #[cfg(test)]
    fn captured_groups(&self) -> Vec<super::context::capture::ContextGroup> {
        self.ctx.captured_groups()
    }

    /// The digests of the `ctx` groups this lookup captured
    /// ([`CtxLookup::group_digests`]).
    pub(crate) fn ctx_group_digests(&self) -> Vec<(String, [u8; 32])> {
        self.ctx.group_digests()
    }
}

impl EvaluationLookup for ShortcutLookup<'_> {
    fn get(&self, path: &str) -> Option<Value> {
        // `local` is bound only by a lexical scope, which wraps this lookup;
        // seen here it has no bindings and never reads a data key.
        if super::expression::is_local_path(path) {
            return None;
        }
        // Reserved namespaces first, their exact roots included, so no data
        // key can shadow `fm`, `ctx`, or `env`.
        if fm_namespace::is_fm_namespace(path) {
            return fm_namespace::resolve_fm_namespace(path, self.data);
        }
        if path == "ctx" || path.starts_with("ctx.") {
            return self.ctx.resolve_ctx(path);
        }
        if let Some(env_key) = path.strip_prefix("env.") {
            return self
                .resolution_context
                .file_resolution_context
                .env()
                .get(env_key)
                .cloned()
                .map(Value::String);
        }
        if path == "env" {
            return Some(Value::Object(
                self.resolution_context
                    .file_resolution_context
                    .env()
                    .iter()
                    .map(|(key, value)| (key.clone(), Value::String(value.clone())))
                    .collect(),
            ));
        }

        // Everything else is a data property; a missing one never falls
        // through to `ctx`.
        self.get_from_data(path)
    }

    fn resolve(&self, path: &str) -> Result<ResolvedBinding, ExpressionError> {
        let value = if path == "ctx" || path.starts_with("ctx.") {
            self.ctx.resolve_ctx_checked(path)?
        } else {
            self.get(path)
        };
        Ok(ResolvedBinding::classify(path, value))
    }

    fn resolution_context(&self) -> Option<ResolutionContext> {
        Some(self.resolution_context.clone())
    }

    fn resolution_context_ref(&self) -> Option<&ResolutionContext> {
        // Borrowed path (Finding 12) — condition evaluation reuses the context
        // without cloning it per read-side function call.
        Some(&self.resolution_context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use biscuit_file::FileResolutionContext;

    /// The old no-context behavior: a context at `.` with process home and env.
    fn dot_context() -> FileResolutionContext {
        FileResolutionContext::new(".")
    }

    #[test]
    fn is_constant_accepts_expressions_that_read_nothing() {
        for expression in [
            "false",
            "1 > 2",
            "0",
            "''",
            "!true",
            "-1 + 1",
            "(1 == 2)",
            "[1, 2][0] == 2",
            "{ a: 0 }.a",
            "{ ...{ a: 1 } }['a'] > 1",
            "true ? 0 : 1",
            "false || ''",
            "false && true",
            "(false) && true && 1 > 2",
            "!(false && true)",
        ] {
            assert!(is_constant(&parse_spanned(expression).unwrap()), "{expression}");
        }
    }

    /// A read in a branch evaluation skips still disqualifies the condition.
    #[test]
    fn is_constant_rejects_any_read_or_call_in_any_branch() {
        for expression in [
            "draft",
            "null",
            "ctx.os == 'x'",
            "env.HOME",
            "false && file_exists('x')",
            "true ? 0 : draft",
            "false || length('a') > 5",
            "[draft][0]",
            "{ draft }.draft",
            "lower('A') == 'b'",
            "and(false, draft)",
            "and(false, true)",
            "and((false), true)",
            "and(false, true) && true",
            "true && and(false, true)",
            "!and(false, true)",
            "any([1], x => x > 1)",
        ] {
            assert!(!is_constant(&parse_spanned(expression).unwrap()), "{expression}");
        }
    }

    /// A quoted `when=` is compared as the gate reads it, escapes decoded; a
    /// bare value as written.
    #[test]
    fn decoded_value_decodes_a_quoted_value_and_keeps_a_bare_one() {
        let cases: [(&str, &str, Option<&str>); 4] = [
            (r#"::file x when="\"a\" == \"b\"""#, r#"\"a\" == \"b\""#, Some(r#""a" == "b""#)),
            ("::file x when='1 > 2'", "1 > 2", Some("1 > 2")),
            ("::file x when=false", "false", Some("false")),
            (r#"::file x when="a \\ b""#, r#"a \\ b"#, Some(r"a \ b")),
        ];
        for (line, value, expected) in cases {
            let start = line.find(value).unwrap();
            let decoded = decoded_value(line, &(start..start + value.len()));
            assert_eq!(decoded.as_deref(), expected, "{line}");
        }
    }

    /// The public condition API shares the checked `ctx.*` path: a capture
    /// that omits a cataloged key fails evaluation instead of reading `null`.
    #[test]
    fn shortcut_lookup_reports_a_projection_invariant_failure() {
        let data = json!({});
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        lookup.ctx.mark_captured_without_projection(super::super::context::capture::ContextGroup::Os);

        for expression in ["ctx.os == 'macos'", "ctx.os"] {
            let parsed = parse(expression).unwrap();
            assert!(
                matches!(
                    evaluate(&parsed, &lookup),
                    Err(ExpressionError::ContextProjectionInvariant { .. })
                ),
                "{expression} must surface the invariant",
            );
        }
        assert!(evaluate(&parse("ctx.oss").unwrap(), &lookup).is_ok());
    }

    /// The public standalone entry point classifies like its lookup: an
    /// unknown `ctx.*` name is falsy rather than an error, and a short-circuited
    /// known name is never read.
    #[test]
    fn evaluate_condition_against_keeps_unknown_names_falsy_and_skips_unreached_groups() {
        let data = json!({ "flag": false });
        let dir = &dot_context();

        assert!(!evaluate_condition_against("ctx.oss", &data, dir).unwrap());
        assert!(!evaluate_condition_against("flag && ctx.os == 'macos'", &data, dir).unwrap());
        assert!(evaluate_condition_against("ctx.year > 2000", &data, dir).unwrap());
    }
    use crate::markdown::compose::{ComposeContext, EffectiveState, EffectiveStateBuilder};
    use serde_json::{Value, json};
    use std::collections::HashMap;

    fn test_state(data: Value) -> EffectiveState {
        let fm: serde_json::Map<String, Value> = match data {
            Value::Object(map) => map.into_iter().collect(),
            _ => serde_json::Map::new(),
        };

        EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_context(ComposeContext::fixed_for_testing())
            .build()
            .unwrap()
    }

    fn dummy_ctx() -> SourceContext {
        SourceContext::new(PathBuf::from("/test.md"), PathBuf::from("test.md"), "")
    }

    /// Test shim that supplies a dummy `SourceContext` so call sites stay terse.
    fn eval_cond(expr: &str, state: &EffectiveState, line: usize) -> Result<bool, ConditionError> {
        super::evaluate_condition(expr, state, line, dummy_ctx())
    }

    #[test]
    fn evaluates_unary_not() {
        let state = test_state(json!({}));
        assert!(evaluate_condition("!missing", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn evaluates_has_key() {
        let state = test_state(json!({ "user": {"name": "Alice"} }));
        assert!(evaluate_condition(r#"has_key(user, "name")"#, &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn evaluates_and_or() {
        let state = test_state(json!({ "a": true, "b": false }));
        assert!(!evaluate_condition("and(a, b)", &state, 1, dummy_ctx()).unwrap());
        assert!(evaluate_condition("or(a, b)", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn numeric_comparison_coerces_non_numeric_to_zero() {
        let state = test_state(json!({ "name": "Alice" }));
        assert!(evaluate_condition("name >= 0", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn null_equal_null_is_true() {
        let state = test_state(json!({}));
        assert!(evaluate_condition("missing_a == missing_b", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn null_not_equal_null_is_false() {
        let state = test_state(json!({}));
        assert!(!evaluate_condition("missing_a != missing_b", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn defined_equal_null_is_false() {
        let state = test_state(json!({ "color": "red" }));
        assert!(!evaluate_condition("color == missing", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn defined_not_equal_null_is_true() {
        let state = test_state(json!({ "color": "red" }));
        assert!(evaluate_condition("color != missing", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn equality_with_string_literal() {
        let state = test_state(json!({ "color": "red" }));
        assert!(evaluate_condition(r#"color == "red""#, &state, 1, dummy_ctx()).unwrap());
        assert!(!evaluate_condition(r#"color == "blue""#, &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn equality_with_single_quoted_string() {
        let state = test_state(json!({ "color": "red" }));
        assert!(evaluate_condition("color == 'red'", &state, 1, dummy_ctx()).unwrap());
        assert!(!evaluate_condition("color == 'blue'", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn env_equality_with_string_literal() {
        let mut ctx = ComposeContext::fixed_for_testing();
        ctx.env_mut()
            .insert("AGENT".to_string(), "claude".to_string());

        let state = EffectiveStateBuilder::new()
            .with_frontmatter(serde_json::Map::new())
            .with_context(ctx)
            .build()
            .unwrap();

        assert!(evaluate_condition("env.AGENT == 'claude'", &state, 1, dummy_ctx()).unwrap());
        assert!(!evaluate_condition("env.AGENT == 'opencode'", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn unset_env_equality_with_string_literal_is_false() {
        let state = test_state(json!({}));
        assert!(!evaluate_condition("env.AGENT == 'claude'", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn mutual_exclusion_pattern() {
        let mut ctx = ComposeContext::fixed_for_testing();
        ctx.env_mut()
            .insert("AGENT".to_string(), "claude".to_string());
        let state = EffectiveStateBuilder::new()
            .with_frontmatter(serde_json::Map::new())
            .with_context(ctx)
            .build()
            .unwrap();

        assert!(evaluate_condition("env.AGENT == 'claude'", &state, 1, dummy_ctx()).unwrap());
        assert!(!evaluate_condition("env.AGENT == 'opencode'", &state, 1, dummy_ctx()).unwrap());
        assert!(!evaluate_condition("!env.AGENT", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn mutual_exclusion_pattern_unset() {
        let state = test_state(json!({}));

        assert!(!evaluate_condition("env.AGENT == 'claude'", &state, 1, dummy_ctx()).unwrap());
        assert!(!evaluate_condition("env.AGENT == 'opencode'", &state, 1, dummy_ctx()).unwrap());
        assert!(evaluate_condition("!env.AGENT", &state, 1, dummy_ctx()).unwrap());
    }

    // ── Infix `&&` / `||` coverage ────────────────────────────────────────

    #[test]
    fn infix_and_both_true() {
        let state = test_state(json!({ "a": true, "b": true }));
        assert!(evaluate_condition("a && b", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_and_one_false() {
        let state = test_state(json!({ "a": true, "b": false }));
        assert!(!evaluate_condition("a && b", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_or_both_false() {
        let state = test_state(json!({ "a": false, "b": false }));
        assert!(!evaluate_condition("a || b", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_or_one_true() {
        let state = test_state(json!({ "a": false, "b": true }));
        assert!(evaluate_condition("a || b", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_and_binds_tighter_than_or() {
        // (false && true) || true => true
        let state = test_state(json!({ "a": false, "b": true, "c": true }));
        assert!(evaluate_condition("a && b || c", &state, 1, dummy_ctx()).unwrap());

        // false || (true && false) => false
        let state = test_state(json!({ "a": false, "b": true, "c": false }));
        assert!(!evaluate_condition("a || b && c", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_parenthesized_or_then_and() {
        // (a || b) && c
        let state = test_state(json!({ "a": false, "b": true, "c": true }));
        assert!(evaluate_condition("(a || b) && c", &state, 1, dummy_ctx()).unwrap());

        let state = test_state(json!({ "a": false, "b": true, "c": false }));
        assert!(!evaluate_condition("(a || b) && c", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_or_with_literal() {
        // a || (missing || "default") — Or short-circuits on `a`.
        let state = test_state(json!({ "a": true }));
        assert!(
            evaluate_condition(r#"a || (missing || "default")"#, &state, 1, dummy_ctx()).unwrap()
        );
    }

    #[test]
    fn legacy_and_or_function_still_works() {
        let state = test_state(json!({ "a": true, "b": false }));
        assert!(!evaluate_condition("and(a, b)", &state, 1, dummy_ctx()).unwrap());
        assert!(evaluate_condition("or(a, b)", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_and_short_circuits_on_false() {
        // UnknownFn would raise `Unknown function` — but short-circuit on
        // leading `false` means the rhs is never evaluated.
        let state = test_state(json!({}));
        assert!(!evaluate_condition("false_flag && UnknownFn(x)", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn infix_or_short_circuits_on_true() {
        let state = test_state(json!({ "truthy_flag": true }));
        assert!(evaluate_condition("truthy_flag || UnknownFn(x)", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn function_and_short_circuits_on_false() {
        let state = test_state(json!({}));
        assert!(
            !evaluate_condition("and(false_flag, UnknownFn(x))", &state, 1, dummy_ctx()).unwrap()
        );
    }

    #[test]
    fn function_or_short_circuits_on_true() {
        let state = test_state(json!({ "truthy_flag": true }));
        assert!(
            evaluate_condition("or(truthy_flag, UnknownFn(x))", &state, 1, dummy_ctx()).unwrap()
        );
    }

    #[test]
    fn infix_and_without_short_circuit_propagates_eval_error() {
        // When short-circuit doesn't kick in, unknown functions must surface
        // as an evaluation error.
        let state = test_state(json!({ "truthy_flag": true }));
        let result = evaluate_condition("truthy_flag && UnknownFn(x)", &state, 1, dummy_ctx());
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), ConditionError::Eval { .. }));
    }

    #[test]
    fn infix_with_comparison_operands() {
        let state = test_state(json!({ "count": 5, "name": "alice" }));
        assert!(
            evaluate_condition(r#"count > 0 && name == "alice""#, &state, 1, dummy_ctx()).unwrap()
        );
        assert!(
            !evaluate_condition(r#"count > 0 && name == "bob""#, &state, 1, dummy_ctx()).unwrap()
        );
        assert!(
            evaluate_condition(r#"count > 10 || name == "alice""#, &state, 1, dummy_ctx()).unwrap()
        );
    }

    // ── Shortcut API: evaluate_condition_against ──────────────────────

    #[test]
    fn shortcut_top_level_lookup() {
        let data = json!({ "draft": true, "title": "Hello" });
        assert!(evaluate_condition_against("draft", &data, &dot_context()).unwrap());
        assert!(
            evaluate_condition_against("title == 'Hello'", &data, &dot_context())
                .unwrap()
        );
    }

    #[test]
    fn shortcut_nested_lookup() {
        let data = json!({ "user": { "name": "Alice", "admin": true } });
        assert!(
            evaluate_condition_against("user.name == 'Alice'", &data, &dot_context())
                .unwrap()
        );
        assert!(
            evaluate_condition_against("user.admin", &data, &dot_context()).unwrap()
        );
    }

    #[test]
    fn shortcut_missing_values() {
        let data = json!({});
        assert!(!evaluate_condition_against("missing", &data, &dot_context()).unwrap());
        assert!(evaluate_condition_against("!missing", &data, &dot_context()).unwrap());
    }

    #[test]
    fn shortcut_comparisons_and_helpers() {
        let data = json!({ "count": 5, "items": [1, 2, 3], "user": { "name": "Alice" } });
        assert!(evaluate_condition_against("count > 0", &data, &dot_context()).unwrap());
        assert!(
            evaluate_condition_against("count >= 5", &data, &dot_context()).unwrap()
        );
        assert!(
            evaluate_condition_against("count < 10", &data, &dot_context()).unwrap()
        );
        assert!(
            evaluate_condition_against("length(items) == 3", &data, &dot_context())
                .unwrap()
        );
        assert!(
            evaluate_condition_against("has_key(user, 'name')", &data, &dot_context())
                .unwrap()
        );
    }

    #[test]
    fn shortcut_short_circuits() {
        let data = json!({ "false_flag": false, "truthy_flag": true });
        // Infix AND short-circuits on false
        assert!(
            !evaluate_condition_against(
                "false_flag && UnknownFn(x)",
                &data,
                &dot_context()
            )
            .unwrap()
        );
        // Infix OR short-circuits on true
        assert!(
            evaluate_condition_against(
                "truthy_flag || UnknownFn(x)",
                &data,
                &dot_context()
            )
            .unwrap()
        );
    }

    #[test]
    fn shortcut_and_or_functions() {
        let data = json!({ "a": true, "b": false });
        assert!(
            !evaluate_condition_against("and(a, b)", &data, &dot_context()).unwrap()
        );
        assert!(evaluate_condition_against("or(a, b)", &data, &dot_context()).unwrap());
    }

    #[test]
    fn shortcut_ternary() {
        let data = json!({ "enabled": true, "yes": "yes", "empty": "" });
        assert!(
            evaluate_condition_against("enabled ? yes : empty", &data, &dot_context())
                .unwrap()
        );
        let data = json!({ "enabled": false, "yes": "yes", "empty": "" });
        assert!(
            !evaluate_condition_against("enabled ? yes : empty", &data, &dot_context())
                .unwrap()
        );
    }

    #[test]
    fn shortcut_parse_error_shape() {
        let data = json!({});
        let result = evaluate_condition_against("&& invalid", &data, &dot_context());
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(matches!(err, ConditionError::Parse { line: 1, .. }));
    }

    #[test]
    fn shortcut_eval_error_shape() {
        let data = json!({ "truthy_flag": true });
        let result = evaluate_condition_against(
            "truthy_flag && UnknownFn(x)",
            &data,
            &dot_context(),
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(matches!(err, ConditionError::Eval { line: 1, .. }));
    }

    #[test]
    fn shortcut_env_lookup() {
        // `env.*` reads the resolution context's environment, not the process.
        let context = dot_context().with_env(HashMap::from([(
            "DM_TEST_AGENT".to_string(),
            "claude".to_string(),
        )]));
        let data = json!({});
        assert!(
            evaluate_condition_against("env.DM_TEST_AGENT == 'claude'", &data, &context).unwrap()
        );
        assert!(
            !evaluate_condition_against("env.DM_TEST_AGENT == 'opencode'", &data, &context)
                .unwrap()
        );
    }

    #[test]
    fn shortcut_ctx_datetime_lookup() {
        let data = json!({});
        // ctx.today and ctx.year are cheap (no I/O)
        let result = evaluate_condition_against("ctx.today", &data, &dot_context());
        assert!(result.is_ok());
        // The result depends on the actual date, but it should evaluate without error
    }

    /// A bare name is a data property only (R3): `year` is absent even though
    /// `ctx.year` resolves, and `ctx`/`env` are namespaces even when the data
    /// holds keys of those names.
    #[test]
    fn shortcut_bare_name_never_reads_ctx() {
        let context = dot_context();
        assert!(!evaluate_condition_against("year", &json!({}), &context).unwrap());
        assert!(evaluate_condition_against("ctx.year > 2000", &json!({}), &context).unwrap());
        assert!(evaluate_condition_against("year == 1", &json!({ "year": 1 }), &context).unwrap());

        let shadowing = json!({ "ctx": "data", "env": "data" });
        let lookup = ShortcutLookup::new(&shadowing, &context);
        assert!(lookup.get("env").is_some_and(|env| env.is_object()));
        assert_ne!(lookup.get("ctx"), Some(json!("data")));
        assert_eq!(lookup.get("fm.ctx"), Some(json!("data")));
        assert_eq!(lookup.get("fm.env"), Some(json!("data")));
    }

    #[test]
    fn shortcut_fm_namespace_resolves_against_data_only() {
        let data = json!({
            "build": "from-data",
            "fm": { "child": "literal-fm" },
        });
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);

        // fm.<path> resolves a data property.
        assert_eq!(lookup.get("fm.build"), Some(json!("from-data")));

        // bare fm returns the whole data object.
        let obj = lookup.get("fm").expect("bare fm resolves");
        assert!(obj.is_object());
        assert_eq!(obj.get("build"), Some(&json!("from-data")));

        // a literal property named `fm` is reached as fm.fm.
        assert_eq!(lookup.get("fm.fm.child"), Some(json!("literal-fm")));

        // missing fm.* values do not fall back to ctx.*.
        assert_eq!(lookup.get("fm.year"), None);
        // The shortcut lookup now carries a work-dir-rooted resolution context
        // so read-side functions resolve for external callers.
        assert!(lookup.resolution_context().is_some());
    }

    #[test]
    fn shortcut_read_side_functions_resolve_against_work_dir() {
        // `evaluate_condition_against` now supplies a `work_dir`-rooted
        // resolution context, so read-side functions resolve for external
        // callers.
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("spec.md"), "# Spec").unwrap();
        let data = json!({});
        let context = FileResolutionContext::new(dir.path());

        assert!(evaluate_condition_against("file_exists('spec.md')", &data, &context).unwrap());
        assert!(!evaluate_condition_against("file_exists('nope.md')", &data, &context).unwrap());
        assert!(
            evaluate_condition_against("absolute('spec.md') != ''", &data, &context).unwrap()
        );
        assert!(
            evaluate_condition_against("relative('spec.md') == 'spec.md'", &data, &context)
                .unwrap()
        );
    }

    // ── Lazy Context Resolution ─────────────────────────────────────────

    #[test]
    fn shortcut_and_short_circuits_prevents_ctx_capture() {
        use crate::markdown::compose::expression;

        let data = json!({ "false_flag": false });
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        let parsed = expression::parse("false_flag && ctx.repo == 'x'").unwrap();
        let _ = expression::evaluate(&parsed, &lookup);
        let captured = lookup.captured_groups();
        assert!(
            captured.is_empty(),
            "Repo context should not be captured when short-circuited: captured {:?}",
            captured
        );
    }

    #[test]
    fn shortcut_or_short_circuits_prevents_ctx_capture() {
        use crate::markdown::compose::expression;

        let data = json!({ "true_flag": true });
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        let parsed = expression::parse("true_flag || ctx.gpu").unwrap();
        let _ = expression::evaluate(&parsed, &lookup);
        let captured = lookup.captured_groups();
        assert!(
            captured.is_empty(),
            "GPU context should not be captured when short-circuited: captured {:?}",
            captured
        );
    }

    #[test]
    fn shortcut_plain_data_expression_does_not_capture_context() {
        use crate::markdown::compose::expression;

        let data = json!({ "draft": true });
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        let parsed = expression::parse("draft == true").unwrap();
        let _ = expression::evaluate(&parsed, &lookup);
        let captured = lookup.captured_groups();
        assert!(
            captured.is_empty(),
            "No context should be captured for plain-data expressions: captured {:?}",
            captured
        );
    }

    #[test]
    fn shortcut_unknown_ctx_key_does_not_capture() {
        use crate::markdown::compose::expression;

        let data = json!({});
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        let parsed = expression::parse("missing_repo_name").unwrap();
        let _ = expression::evaluate(&parsed, &lookup);
        let captured = lookup.captured_groups();
        assert!(
            captured.is_empty(),
            "Unknown context keys should not trigger capture: captured {:?}",
            captured
        );
    }

    #[test]
    fn shortcut_ctx_reference_captures_needed_group() {
        use crate::markdown::compose::context::capture::ContextGroup;
        use crate::markdown::compose::expression;

        let data = json!({});
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        let parsed = expression::parse("ctx.today").unwrap();
        let _ = expression::evaluate(&parsed, &lookup);
        let captured = lookup.captured_groups();
        assert!(
            captured.contains(&ContextGroup::DateTime),
            "DateTime group should be captured when ctx.today is referenced"
        );
    }

    #[test]
    fn shortcut_same_group_captured_only_once() {
        use crate::markdown::compose::context::capture::ContextGroup;
        use crate::markdown::compose::expression;

        let data = json!({});
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        let parsed = expression::parse("ctx.today && ctx.year").unwrap();
        let _ = expression::evaluate(&parsed, &lookup);
        let captured = lookup.captured_groups();
        assert_eq!(
            captured.len(),
            1,
            "DateTime should only be captured once, but got: {:?}",
            captured
        );
        assert!(
            captured.contains(&ContextGroup::DateTime),
            "DateTime group should be in captured set"
        );
    }

    #[test]
    fn shortcut_ternary_short_circuits_then_branch() {
        use crate::markdown::compose::expression;

        let data = json!({ "false_flag": false });
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        // Condition is false, so `ctx.repo` (then-branch) should NOT be evaluated or captured
        let parsed = expression::parse("false_flag ? ctx.repo : 'default'").unwrap();
        let result = expression::evaluate(&parsed, &lookup).unwrap();
        let captured = lookup.captured_groups();
        assert_eq!(
            result,
            serde_json::Value::String("default".to_string()),
            "Ternary should return else-branch when condition is false"
        );
        assert!(
            captured.is_empty(),
            "Repo context should NOT be captured when ternary short-circuits then-branch: captured {:?}",
            captured
        );
    }

    #[test]
    fn shortcut_ternary_short_circuits_else_branch() {
        use crate::markdown::compose::expression;

        let data = json!({ "true_flag": true });
        let context = dot_context();
        let lookup = ShortcutLookup::new(&data, &context);
        // Condition is true, so `ctx.repo` (else-branch) should NOT be evaluated or captured
        let parsed = expression::parse("true_flag ? 'default' : ctx.repo").unwrap();
        let result = expression::evaluate(&parsed, &lookup).unwrap();
        let captured = lookup.captured_groups();
        assert_eq!(
            result,
            serde_json::Value::String("default".to_string()),
            "Ternary should return then-branch when condition is true"
        );
        assert!(
            captured.is_empty(),
            "Repo context should NOT be captured when ternary short-circuits else-branch: captured {:?}",
            captured
        );
    }

    // ── Condition context-typo diagnostics ───────────────────────────────
    //
    // `collect_condition_context_warnings` surfaces the same AST-based ctx-typo
    // check used by interpolation, so `when=` conditions (transclusion /
    // page-block / loop) warn on unknown `ctx.*` references without changing
    // evaluation results.

    #[test]
    fn condition_ctx_typo_emits_warning_with_suggestion() {
        let state = test_state(json!({}));
        let warnings = collect_condition_context_warnings("ctx.toady", &state, "condition");
        assert!(warnings.iter().any(|w| {
            w.message.contains("unknown context variable") && w.message.contains("today")
        }));
    }

    #[test]
    fn condition_ctx_typo_does_not_change_evaluation() {
        // The warning is additive: the typo'd `ctx.toady` still evaluates to a
        // falsy null, exactly as before, without erroring.
        let state = test_state(json!({}));
        assert!(!evaluate_condition("ctx.toady", &state, 1, dummy_ctx()).unwrap());
    }

    #[test]
    fn condition_string_literal_does_not_warn() {
        // Comparing against the literal string "ctx.toady" must not warn —
        // the check walks the AST, so a string literal is never a ctx ref.
        let state = test_state(json!({ "name": "x" }));
        let warnings =
            collect_condition_context_warnings(r#"name == "ctx.toady""#, &state, "condition");
        assert!(!warnings.iter().any(|w| w.message.contains("unknown context variable")));
    }

    #[test]
    fn condition_valid_ctx_does_not_warn() {
        let state = test_state(json!({}));
        let warnings = collect_condition_context_warnings("ctx.repo", &state, "condition");
        assert!(!warnings.iter().any(|w| w.message.contains("unknown context variable")));
    }

    #[test]
    fn condition_parse_failure_yields_no_warnings() {
        // A malformed condition is reported fatally by `evaluate_condition`;
        // the additive diagnostic stays silent rather than double-reporting.
        let state = test_state(json!({}));
        let warnings = collect_condition_context_warnings("&& invalid", &state, "condition");
        assert!(warnings.is_empty());
    }

    /// Integration coverage for the operators, access forms, and helpers
    /// added during the expression-syntax expansion. These tests exercise
    /// the same parser and evaluator from the `when=` surface to confirm
    /// behavioral parity with `{{ ... }}` interpolation.
    mod expression_syntax_integration {
        use super::*;

        #[test]
        fn less_than_or_equal_in_when_clause() {
            let state = test_state(json!({ "count": 3 }));
            assert!(eval_cond("count <= 5", &state, 1).unwrap());
            assert!(eval_cond("count <= 3", &state, 1).unwrap());
            assert!(!eval_cond("count <= 2", &state, 1).unwrap());
        }

        #[test]
        fn arithmetic_in_when_clause() {
            let state = test_state(json!({ "count": 10 }));
            assert!(eval_cond("count + 5 == 15", &state, 1).unwrap());
            assert!(eval_cond("count - 5 == 5", &state, 1).unwrap());
            assert!(eval_cond("count * 2 > 15", &state, 1).unwrap());
            assert!(eval_cond("count % 3 == 1", &state, 1).unwrap());
        }

        #[test]
        fn bracket_index_in_when_clause() {
            let state = test_state(json!({ "items": ["a", "b", "c"] }));
            assert!(eval_cond("items[0] == 'a'", &state, 1).unwrap());
            assert!(eval_cond("items[-1] == 'c'", &state, 1).unwrap());
            // Out-of-range -> null -> string compare against literal is false
            assert!(!eval_cond("items[99] == 'a'", &state, 1).unwrap());
        }

        #[test]
        fn bracket_object_key_in_when_clause() {
            let state = test_state(json!({ "config": { "theme": "dark" } }));
            assert!(eval_cond(r#"config["theme"] == 'dark'"#, &state, 1).unwrap());
        }

        #[test]
        fn type_predicates_in_when_clause() {
            let state = test_state(json!({
                "tags": ["one", "two"], "title": "doc", "missing_field": null
            }));
            assert!(eval_cond("is_array(tags)", &state, 1).unwrap());
            assert!(eval_cond("is_string(title)", &state, 1).unwrap());
            assert!(eval_cond("is_null(missing_field)", &state, 1).unwrap());
            assert!(eval_cond("is_empty(missing)", &state, 1).unwrap());
            assert!(!eval_cond("is_empty(tags)", &state, 1).unwrap());
        }

        #[test]
        fn math_helpers_in_when_clause() {
            let state = test_state(json!({ "a": 7, "b": 3 }));
            assert!(eval_cond("min(a, b) == 3", &state, 1).unwrap());
            assert!(eval_cond("max(a, b) == 7", &state, 1).unwrap());
            assert!(eval_cond("abs(-4) == 4", &state, 1).unwrap());
        }

        #[test]
        fn collection_helpers_in_when_clause() {
            let state = test_state(json!({ "items": [10, 20, 30] }));
            assert!(eval_cond("first(items) == 10", &state, 1).unwrap());
            assert!(eval_cond("last(items) == 30", &state, 1).unwrap());
        }

        #[test]
        fn string_predicates_in_when_clause() {
            let state = test_state(json!({ "title": "Hello World" }));
            assert!(eval_cond(r#"starts_with(title, "Hello")"#, &state, 1).unwrap());
            assert!(eval_cond(r#"ends_with(title, "World")"#, &state, 1).unwrap());
            assert!(!eval_cond(r#"starts_with(title, "world")"#, &state, 1).unwrap());
        }

        #[test]
        fn string_mutations_in_when_clause() {
            let state = test_state(json!({ "title": "Hello World" }));
            assert!(eval_cond("lower(title) == 'hello world'", &state, 1).unwrap());
            assert!(eval_cond("kebab_case(title) == 'hello-world'", &state, 1).unwrap());
            assert!(eval_cond("upper(title) == 'HELLO WORLD'", &state, 1).unwrap());
        }

        #[test]
        fn strict_date_validators_in_when_clause() {
            let state = test_state(json!({
                "good_date": "2024-06-15",
                "bad_date": "06-15-2024",
                "dt": "2024-06-15T12:30:00Z"
            }));
            assert!(eval_cond("is_date(good_date)", &state, 1).unwrap());
            assert!(!eval_cond("is_date(bad_date)", &state, 1).unwrap());
            assert!(eval_cond("is_date_time(dt)", &state, 1).unwrap());
            assert!(!eval_cond("is_date(missing)", &state, 1).unwrap());
        }

        #[test]
        fn shortcut_arithmetic_and_bracket_access() {
            let data = json!({
                "count": 5,
                "items": ["a", "b", "c"],
                "config": { "theme": "dark" }
            });
            assert!(
                evaluate_condition_against("count * 2 == 10", &data, &dot_context())
                    .unwrap()
            );
            assert!(
                evaluate_condition_against("items[-1] == 'c'", &data, &dot_context())
                    .unwrap()
            );
            assert!(
                evaluate_condition_against(
                    r#"config["theme"] == 'dark'"#,
                    &data,
                    &dot_context()
                )
                .unwrap()
            );
        }

        #[test]
        fn shortcut_helpers_in_complex_expression() {
            let data = json!({ "items": [1, 2, 3], "title": "Important Notes" });
            assert!(
                evaluate_condition_against(
                    "is_array(items) && length(items) >= 2",
                    &data,
                    &dot_context()
                )
                .unwrap()
            );
            assert!(
                evaluate_condition_against(
                    r#"starts_with(lower(title), "important")"#,
                    &data,
                    &dot_context()
                )
                .unwrap()
            );
        }

        #[test]
        fn condition_diagnostic_includes_new_operators() {
            // Force a parse error and confirm the operator hint includes <=,
            // arithmetic operators, bracket access, and the expanded helper
            // catalog so users can discover the new syntax from diagnostics.
            use biscuit_terminal::errors::BlockError;
            use biscuit_terminal::terminal::Terminal;

            let err = ConditionError::Parse { failure: crate::markdown::compose::expression::SyntaxFailure::of(crate::markdown::compose::expression::SyntaxRule::UnexpectedToken),
                ctx: Box::new(dummy_ctx()),
                expr: "&& invalid".to_string(),
                line: 1,
                message: "Unexpected token".to_string(),
                span: 0..1,
                authored: None,
            };
            let terminal = Terminal::default();
            let block = err.status_block(&terminal);
            let rendered = format!("{block:?}");
            for needle in [
                "<=",
                "+",
                "*",
                "%",
                "[]",
                "min, max, abs",
                "first, last",
                "is_string",
                "starts_with",
                "kebab_case",
                "is_date",
            ] {
                assert!(
                    rendered.contains(needle),
                    "operator hint missing {needle:?}: {rendered}"
                );
            }
        }
    }
}
