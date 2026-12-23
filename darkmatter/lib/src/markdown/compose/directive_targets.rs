//! Typed evaluation and rewriting for interpolated transclusion targets.

use crate::markdown::compose::ComposeWarning;
use crate::markdown::compose::site_scope::SiteHook;
use crate::markdown::compose::body_origin::{DataRanges, TextEdit};
use crate::markdown::compose::directives_api::{
    BlockScanError, DirectiveKind, scan_darkmatter_blocks, scan_darkmatter_directives,
    scan_darkmatter_directives_in,
};
use crate::markdown::compose::expression::{
    BindingId, DeclaredType, DeclaredTypes, EvaluationLookup, Expr, Member, Subject, TypeScope, parse,
    scalar_string,
};
use crate::markdown::compose::collection_blocks::BodyScopes;
use crate::markdown::compose::pipeline::operations::ComposeOperationSet;
use crate::markdown::compose::expression::absence;
use crate::markdown::compose::expression::lint::whole_value_span;
use crate::markdown::compose::expression::ExpressionFinder;
use crate::markdown::compose::interpolation::rewrite::{
    BeforeEval, interpolate_text_deferring, interpolate_value_deferring, reborrow, show_new_warnings,
};
use crate::markdown::compose::interpolation::{
    Evaluator, ExpressionFailurePolicy, LocatedInterpolationError, ScanMode, ScanSite,
};
use crate::markdown::span::Spanned;
use crate::markdown::schemas::EffectiveSchema;
use crate::markdown::span::SourceSpan;
use crate::user_events::{Classification, classification::Transclude};

/// A normalized property path used by passive target and guard analysis.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExpressionPath(String);

impl ExpressionPath {
    /// Returns the normalized dotted path.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether a parsed whole-value target can be null without evaluating it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetNullability {
    /// The available static authority proves the target is present.
    NonNullable,
    /// The target may be null at this use site.
    Nullable {
        /// The nullable property path.
        root: ExpressionPath,
    },
    /// Static authority is absent or the expression/schema shape is unsupported.
    Unknown,
}

/// Passive analysis of one whole-value transclusion target.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectiveTargetAnalysis {
    /// The directive family owning the target.
    pub kind: DirectiveKind,
    /// Byte span of the authored target token.
    pub target_span: SourceSpan,
    /// Byte span of the complete `{{ ... }}` expression.
    pub expression_span: SourceSpan,
    /// The parsed expression, without evaluating it.
    pub expression: Expr,
    /// Normalized property root when the expression is a supported path.
    pub root: Option<ExpressionPath>,
    /// Schema-, descriptor-, and frontmatter-derived nullability, before any
    /// guard.
    pub nullability: TargetNullability,
    /// The paths the enclosing page-block guards prove present at the target,
    /// sorted.
    pub narrowed_paths: Vec<ExpressionPath>,
}

impl DirectiveTargetAnalysis {
    /// Whether the enclosing page-block guards prove this target's root
    /// present.
    pub fn is_narrowed(&self) -> bool {
        self.root
            .as_ref()
            .is_some_and(|root| self.narrowed_paths.binary_search(root).is_ok())
    }
}

/// Classifies a parsed target expression from already-assembled static state.
///
/// The target's type is read from an unguarded [`TypeScope`] over the
/// document's authored schema projection (`EffectiveSchema.simplified`) and
/// `static_frontmatter`: a top-level schema property, a cataloged `ctx`
/// member (by its descriptor), or a concrete static scalar. Anything else,
/// including a nested path and a property no authored schema declares, is
/// [`TargetNullability::Unknown`].
pub fn classify_target_nullability(
    expression: &Expr,
    effective_schema: Option<&EffectiveSchema>,
    static_frontmatter: &serde_json::Value,
) -> TargetNullability {
    let declared = declared_types(effective_schema, static_frontmatter);
    target_nullability(&TypeScope::unguarded(&declared), expression)
}

/// The declared layer of every layer of `effective_schema`, and
/// `static_frontmatter`.
fn declared_types<'s>(
    effective_schema: Option<&'s EffectiveSchema>,
    static_frontmatter: &'s serde_json::Value,
) -> DeclaredTypes<'s> {
    DeclaredTypes::for_schema(effective_schema).with_static_frontmatter(static_frontmatter)
}

/// The nullability of target `expression` at a site whose types are `scope`.
fn target_nullability(scope: &TypeScope<'_>, expression: &Expr) -> TargetNullability {
    let Some(root) = expression_path(expression) else {
        return TargetNullability::Unknown;
    };
    let Some(target) = scope.type_of_expr(expression) else {
        return TargetNullability::Unknown;
    };
    match target.declared() {
        _ if target.proves_present() => TargetNullability::NonNullable,
        DeclaredType::Property(_) | DeclaredType::Context { .. } => TargetNullability::Nullable { root },
        _ => TargetNullability::Unknown,
    }
}

/// Passively analyzes whole-value targets and all enclosing guards and
/// collection regions.
///
/// Each target's site is typed by [`BodyScopes`]: on the true side of every
/// `::block when=` and `::map` / `::filter when=` gate around it, and inside
/// every enclosing region's body frame, the facts composition can rely on
/// once those regions were selected. A target in a collection body may read
/// the region's locals; they never narrow a document property.
/// [`DirectiveTargetAnalysis::narrowed_paths`] lists the document paths those
/// guards prove present there.
///
/// This function parses only in-memory source and supplied schema/frontmatter
/// state. It does not evaluate expressions, resolve paths, fetch URLs, execute
/// processes, or mutate its inputs.
pub fn analyze_directive_targets(
    source: &str,
    effective_schema: Option<&EffectiveSchema>,
    static_frontmatter: &serde_json::Value,
) -> Result<Vec<DirectiveTargetAnalysis>, BlockScanError> {
    let directives = scan_darkmatter_directives(source);
    // Unpaired block markers are this analysis's error; `BodyScopes` would
    // only drop their facts.
    scan_darkmatter_blocks(source)?;
    let guards = BodyScopes::scan(source, &ComposeOperationSet::all());
    let declared = declared_types(effective_schema, static_frontmatter);

    let mut analyses = Vec::new();
    for directive in directives {
        if !matches!(directive.kind, DirectiveKind::File | DirectiveKind::Code | DirectiveKind::Url)
        {
            continue;
        }
        let Some(target) = directive.target else {
            continue;
        };
        let raw = &source[target.span.clone()];
        let Some(location) = whole_value_span(raw) else {
            continue;
        };
        let Ok(expression) = parse(&location.expression) else {
            continue;
        };
        let root = expression_path(&expression);
        let nullability = target_nullability(&TypeScope::unguarded(&declared), &expression);
        let site = guards.scope_at(TypeScope::unguarded(&declared), target.span.start);
        let mut narrowed: Vec<ExpressionPath> =
            site.guarded_subjects().iter().filter_map(subject_path).collect();
        narrowed.sort();
        narrowed.dedup();
        analyses.push(DirectiveTargetAnalysis {
            kind: directive.kind,
            target_span: target.span.clone(),
            expression_span: target.span.start + location.start
                ..target.span.start + location.end,
            expression,
            root,
            nullability,
            narrowed_paths: narrowed,
        });
    }
    Ok(analyses)
}

/// The dotted path of `subject`, as [`expression_path`] names a target root:
/// a document property without its `fm.` prefix, a namespace member with its
/// root. A subject with an index step has no dotted path.
fn subject_path(subject: &Subject) -> Option<ExpressionPath> {
    let mut path = match subject.binding() {
        BindingId::Document(key) => key.clone(),
        BindingId::Namespace(root) | BindingId::Global(root) => root.clone(),
        BindingId::Local(_) | BindingId::CurrentListing => return None,
    };
    for member in subject.path() {
        let Member::Field(name) = member else {
            return None;
        };
        path.push('.');
        path.push_str(name);
    }
    Some(ExpressionPath(path))
}

fn expression_path(expression: &Expr) -> Option<ExpressionPath> {
    let path = match expression {
        Expr::Variable(path) => path.as_str(),
        Expr::Paren(inner) => return expression_path(inner),
        _ => return None,
    };
    if let Some(crate::markdown::compose::expression::FmPath::Member(document_path)) =
        crate::markdown::compose::expression::fm_namespace_path(path)
    {
        if document_path.is_empty() || document_path.contains('.') {
            return None;
        }
        return Some(ExpressionPath(document_path.to_string()));
    }
    if path.is_empty() || absence::is_reserved_root(path) {
        return None;
    }
    Some(ExpressionPath(path.to_string()))
}

/// Why a successfully evaluated directive target has no target value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbsentTargetReason {
    /// The expression evaluated to JSON `null`.
    Null,
    /// The expression evaluated to an empty string.
    EmptyString,
}

impl AbsentTargetReason {
    fn description(self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::EmptyString => "an empty string",
        }
    }
}

/// The typed result of evaluating one directive target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvaluatedDirectiveTarget {
    /// A target that remains eligible for ordinary directive parsing.
    Concrete(String),
    /// A target whose value intentionally denotes absence.
    Absent {
        /// The sentinel produced by evaluation.
        reason: AbsentTargetReason,
        /// The referenced expression path when the expression is a property path.
        root: Option<String>,
    },
    /// A dry run could not produce the target without an effect, so it stays
    /// as written.
    Deferred(crate::markdown::compose::passive::DeferralReason),
}

/// One evaluated target with its authored directive identity and source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectiveTargetEvaluation {
    /// The directive family owning the target.
    pub kind: DirectiveKind,
    /// Byte span of the authored target in the scanned body.
    pub span: SourceSpan,
    /// The typed evaluation result.
    pub target: EvaluatedDirectiveTarget,
}

/// One scanned `::file`, `::code`, or `::url` target.
pub(crate) struct InclusionTarget<'a> {
    pub kind: DirectiveKind,
    /// The decoded target (quotes removed, escapes resolved) and the span of
    /// its token in the scanned text, quotes included.
    pub token: &'a Spanned<String>,
    /// The token as written: the scanned text at `token.span`.
    pub raw: &'a str,
    /// The directive's line, for a warning no later stage places.
    pub line: usize,
}

impl InclusionTarget<'_> {
    /// Where a template's decoded text lies in the scanned text: byte for
    /// byte after its opening quote, unless an escape changed it.
    fn template_site(&self) -> ScanSite {
        let span = &self.token.span;
        let quoted = self.raw.starts_with(['"', '\'']);
        let inner = if quoted { self.raw.get(1..self.raw.len().saturating_sub(1)) } else { Some(self.raw) };
        if inner == Some(self.token.value.as_str()) {
            ScanSite::At(span.start + usize::from(quoted))
        } else {
            ScanSite::Within { start: span.start, end: span.end }
        }
    }
}

/// What [`evaluate_inclusion_target`] produced for one target.
pub(crate) struct InclusionTargetValue {
    pub target: EvaluatedDirectiveTarget,
    pub replacements: usize,
    pub warnings: Vec<ComposeWarning>,
}

/// Evaluates the target slot of one inclusion directive.
///
/// The decoded token is read the same way for both quoting forms: a single
/// `{{ … }}` occupying the whole value is a typed value, so `null` and `""`
/// are [`EvaluatedDirectiveTarget::Absent`] with one `transclude/missing`
/// warning, and anything else is a path template whose `{{{ … }}}` literals
/// become text. `None` for a target with no expression, which is a literal
/// path and is never rewritten.
///
/// A whole value fails under either `policy`; a template follows `policy`.
/// Every failure is located at the token's span except a policy stop, which
/// is about no one target. A value a dry run cannot produce leaves the
/// whole target [`EvaluatedDirectiveTarget::Deferred`] with its reason, even
/// when other holes of a template could be evaluated.
pub(crate) fn evaluate_inclusion_target<L: EvaluationLookup>(
    target: &InclusionTarget<'_>,
    evaluator: &Evaluator<L>,
    policy: ExpressionFailurePolicy,
    mut before_eval: BeforeEval<'_>,
    site: Option<&dyn SiteHook>,
) -> Result<Option<InclusionTargetValue>, LocatedInterpolationError> {
    let decoded = target.token.value.as_str();
    let span = target.token.span.clone();
    let whole = whole_value_span(decoded);
    if whole.is_none() && ExpressionFinder::scan_plain(decoded).expressions.is_empty() {
        return Ok(None);
    }
    if let Some(site) = site {
        site.enter(span.start);
    }
    let deferred = std::cell::RefCell::new(None);
    let on_unavailable = |reason: &crate::markdown::compose::passive::DeferralReason| {
        deferred.borrow_mut().get_or_insert_with(|| reason.clone());
    };
    let at_token = |failure: LocatedInterpolationError| LocatedInterpolationError {
        // A policy stop is about no one target.
        span: (!matches!(*failure.error, crate::markdown::types::MarkdownError::BlockedDiagnostics { .. }))
            .then(|| span.clone()),
        ..failure
    };
    // A template's reads are the body's: its absent roots and member reads
    // are reported at their place in the scanned text, as the body pass
    // reports them. A whole value's absent root is reported as a skipped
    // target instead, and it reports no member read.
    let mark = evaluator.missing_root_mark();
    evaluator.set_scan_site(match &whole {
        Some(_) => ScanSite::Within { start: span.start, end: span.end },
        None => target.template_site(),
    });
    let evaluated = (|| match &whole {
        Some(_) => {
            let (value, count, warnings, trace) = interpolate_value_deferring(
                decoded,
                evaluator,
                policy,
                "interpolation",
                reborrow(&mut before_eval),
                None,
                Some(&on_unavailable),
            )
            .map_err(at_token)?;
            Ok((value, count, warnings, trace.and_then(|trace| trace.files.get(&[]).cloned())))
        }
        None => {
            let rewrite = interpolate_text_deferring(
                decoded,
                None,
                evaluator,
                ScanMode::Plain,
                policy,
                "interpolation",
                reborrow(&mut before_eval),
                None,
                None,
                Some(&on_unavailable),
            )
            .map_err(at_token)?;
            // A template builds new text, which is looked up as written.
            Ok((serde_json::Value::String(rewrite.output), rewrite.replacements, rewrite.warnings, None))
        }
    })();
    evaluator.set_scan_site(ScanSite::Described);
    if whole.is_some() {
        evaluator.discard_missing_roots_since(mark);
    }
    let (value, replacements, mut warnings, bound) = evaluated?;
    if let Some(reason) = deferred.into_inner() {
        return Ok(Some(InclusionTargetValue {
            target: EvaluatedDirectiveTarget::Deferred(reason),
            replacements: 0,
            warnings,
        }));
    }
    let root = || {
        whole
            .as_ref()
            .and_then(|location| parse(&location.expression).ok())
            .as_ref()
            .and_then(expression_root)
    };
    let evaluated = match value {
        // Only a whole value is typed; a template's text is a path even when
        // it renders empty.
        serde_json::Value::Null if whole.is_some() => {
            EvaluatedDirectiveTarget::Absent { reason: AbsentTargetReason::Null, root: root() }
        }
        serde_json::Value::String(ref value) if value.is_empty() && whole.is_some() => {
            EvaluatedDirectiveTarget::Absent { reason: AbsentTargetReason::EmptyString, root: root() }
        }
        serde_json::Value::String(ref spelling) => match bound.filter(|_| target.kind != DirectiveKind::Url) {
            Some(file) => EvaluatedDirectiveTarget::Concrete(bound_target_text(&file, spelling).map_err(|error| {
                at_token(LocatedInterpolationError::new(
                    crate::markdown::compose::transclusion::TransclusionError::from(error).into(),
                    None,
                ))
            })?),
            None => EvaluatedDirectiveTarget::Concrete(spelling.clone()),
        },
        value => EvaluatedDirectiveTarget::Concrete(scalar_string(&value)),
    };
    match &evaluated {
        EvaluatedDirectiveTarget::Concrete(value) => {
            crate::markdown::compose::interpolation::rewrite::charge(site, span.start, value.len(), Some(span.clone()))?;
        }
        EvaluatedDirectiveTarget::Absent { reason, root } => {
            let expression = whole.as_ref().map_or("", |location| location.expression.trim());
            warnings.push(absent_target_warning(target.kind, *reason, root.as_deref().unwrap_or(expression), target.line));
        }
        EvaluatedDirectiveTarget::Deferred(_) => {}
    }
    Ok(Some(InclusionTargetValue { target: evaluated, replacements, warnings }))
}

/// The target text that names the entry `file` selected, for a whole-value
/// target whose value is `file`'s `spelling`.
///
/// The spelling is relative to the launch checkout, so looked up again from
/// the receiving document it can select a same-named neighbor. The selected
/// entry's absolute path names only that entry, so every reader of the
/// rewritten directive (composition, its pre-flight walk, and the reference
/// graph) selects the same file through its ordinary lookup and admission
/// checks, and two equal spellings bound to different files never share a
/// text-keyed cache entry. An entry with no faithful text keeps the spelling.
///
/// ## Errors
///
/// The selecting reference's boundary failure
/// ([`SelectedLocalTarget::check_containment`](biscuit_file::SelectedLocalTarget::check_containment)):
/// an absolute path carries no boundary of its own, so a bound entry that
/// now leads outside the tree that selected it is refused here.
pub(crate) fn bound_target_text(
    file: &crate::markdown::compose::FileValue,
    spelling: &str,
) -> Result<String, biscuit_file::FileReferenceError> {
    file.target().check_containment()?;
    Ok(biscuit_file::faithful_path_text(file.path()).unwrap_or_else(|| spelling.to_string()))
}

/// The `transclude/missing` warning for a target that evaluated to `reason`.
fn absent_target_warning(kind: DirectiveKind, reason: AbsentTargetReason, name: &str, line: usize) -> ComposeWarning {
    let directive_name = kind.keyword();
    let message = format!(
        "nullable target `{name}` for {directive_name} evaluated to {}; directive skipped",
        reason.description(),
    );
    let failure = match reason {
        AbsentTargetReason::Null => "null_target",
        AbsentTargetReason::EmptyString => "empty_target",
    };
    let detail = serde_json::json!({
        "reason": "absent_target", "name": name,
        "directive": directive_name.trim_start_matches("::"), "failure": failure,
    });
    ComposeWarning::new("interpolation", message)
        .with_event_facts(Classification::Transclude(Transclude::Missing), detail)
        .at_line(line)
}

/// `value` as one directive target token that every directive reader decodes
/// back to `value`.
///
/// A value the bare-token grammar reads back unchanged is written as is, so
/// an ordinary path keeps its bytes. Anything else (whitespace, a leading
/// quote or bracket, the empty string) is double-quoted with `\\`, `\"`, and
/// line-break escapes: the quoted grammar of
/// [`Cursor::read_quoted_value_mapped`](super::parse_utils::Cursor) closes
/// only on an unescaped quote, so nothing inside can end the token or start
/// an option.
pub(crate) fn encode_target_token(value: &str) -> String {
    let bare = !value.is_empty()
        && !value.starts_with(['"', '\'', '{', '['])
        && !value.chars().any(char::is_whitespace);
    if bare {
        return value.to_string();
    }
    let mut token = String::with_capacity(value.len() + 2);
    token.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => token.push_str("\\\\"),
            '"' => token.push_str("\\\""),
            '\n' => token.push_str("\\n"),
            '\r' => token.push_str("\\r"),
            '\t' => token.push_str("\\t"),
            other => token.push(other),
        }
    }
    token.push('"');
    token
}

pub(crate) struct DirectiveTargetRewrite {
    pub output: String,
    pub replacements: usize,
    pub warnings: Vec<ComposeWarning>,
    /// The edits that turned `source` into `output`, in source order.
    pub edits: Vec<TextEdit>,
    /// Each absent-target warning (an index into `warnings`) with the span of
    /// the authored target token in `source` it is about.
    pub absent_targets: Vec<(usize, SourceSpan)>,
}

/// Evaluates whole-value `::file`, `::code`, and `::url` targets before the
/// ordinary body interpolation pass consumes their typed values.
///
/// A whole value is a single `{{ … }}` filling the token, quoted or not. A
/// path template (`{{ dir }}/notes.md`, `'./notes/{{ name }}.md'`) is
/// rendered here as one value too, quoted or not: its undeclared and member
/// reads are reported as the body pass reports its own. A target is part of
/// a full document, so every expression failure is fatal and located at the
/// target's span in `source`.
///
/// Only authored directives are considered, and only a target that lies wholly
/// in authored text is evaluated. A concrete value is written back as one
/// token ([`encode_target_token`]) and is data, so it can add no option or
/// directive. A whole value bound to a selected file is written as that
/// file's entry ([`bound_target_text`]), never as its spelling.
///
/// `before_eval` is checked before each target is evaluated and after the
/// last (see [`BeforeEval`]). `select`, given a target's span and expression,
/// declines the targets this call leaves as written.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rewrite_directive_targets<L: EvaluationLookup>(
    source: &str,
    data: Option<&DataRanges>,
    evaluator: &Evaluator<L>,
    line_offset: usize,
    mut before_eval: BeforeEval<'_>,
    site: Option<&dyn SiteHook>,
    select: crate::markdown::compose::interpolation::rewrite::SpanSelection<'_>,
) -> Result<DirectiveTargetRewrite, LocatedInterpolationError> {
    let mut output = source.to_string();
    let mut replacements = 0usize;
    let mut warnings = Vec::new();
    let mut shown = 0;
    let mut edits = Vec::new();
    let mut absent_targets = Vec::new();

    // Every failure below keeps the warnings reported before it.
    let rewritten = (|| {
        for directive in scan_darkmatter_directives_in(source, data).into_iter().rev() {
            if !matches!(directive.kind, DirectiveKind::File | DirectiveKind::Code | DirectiveKind::Url)
            {
                continue;
            }
            let Some(target) = directive.target.as_ref() else {
                continue;
            };
            if data.is_some_and(|data| data.intersects(&target.span)) {
                continue;
            }
            let raw = &source[target.span.clone()];
            let expressions: Vec<String> = match whole_value_span(&target.value) {
                Some(location) => vec![location.expression],
                // A path template, quoted or not, is rendered here too, so its
                // value is encoded as one token: rendered in place by the body
                // pass, a value with whitespace or the token's own quote
                // would end the token and start an option.
                None => ExpressionFinder::scan_plain(&target.value)
                    .expressions
                    .into_iter()
                    .map(|location| location.expression)
                    .collect(),
            };
            if expressions.is_empty() {
                continue;
            }

            // `all` stops at the first declined expression, so a selector that
            // records a late read records it once for the token.
            if select.is_some_and(|select| {
                !expressions.iter().all(|expression| select(target.span.clone(), Some(expression)))
            }) {
                continue;
            }
            show_new_warnings(&mut before_eval, &warnings, &mut shown)?;
            let inclusion = InclusionTarget { kind: directive.kind, token: target, raw, line: directive.line + line_offset };
            let Some(value) = evaluate_inclusion_target(
                &inclusion,
                evaluator,
                ExpressionFailurePolicy::Strict,
                reborrow(&mut before_eval),
                site,
            )?
            else {
                continue;
            };
            replacements += value.replacements;
            warnings.extend(value.warnings);
            shown = warnings.len();

            match value.target {
                EvaluatedDirectiveTarget::Concrete(value) => {
                    let token = encode_target_token(&value);
                    output.replace_range(target.span.clone(), &token);
                    edits.push(TextEdit::data(target.span.clone(), token.len()));
                }
                EvaluatedDirectiveTarget::Absent { .. } => {
                    // The warning was pushed last.
                    absent_targets.push((warnings.len() - 1, target.span.clone()));
                    let line = directive.span.start..line_end_including_terminator(source, directive.span.end);
                    output.replace_range(line.clone(), "");
                    edits.push(TextEdit::authored(line, 0));
                }
                // The token stays as written, and as data, so the body pass
                // does not defer it a second time.
                EvaluatedDirectiveTarget::Deferred(_) => {
                    edits.push(TextEdit::data(target.span.clone(), target.span.len()));
                }
            }
        }
        show_new_warnings(&mut before_eval, &warnings, &mut shown)
    })();
    if let Err(failure) = rewritten {
        return Err(failure.after(warnings));
    }
    // Directives were rewritten end to start.
    edits.reverse();

    Ok(DirectiveTargetRewrite {
        output,
        replacements,
        warnings,
        edits,
        absent_targets,
    })
}

/// How composition reaches one parsed `::file`, `::code`, or `::url`
/// directive, given the guards written around it.
#[derive(Debug, Clone, Default)]
pub(crate) enum InclusionReach {
    /// No guard can leave it out before its target is read, or its target
    /// was already read with the body.
    #[default]
    Ordinary,
    /// A guard can leave it out, so the body passes left its target as
    /// written: it is read only once every guard around it holds.
    Late(LateTarget),
    /// It lies in a region a dry run could not decide, which stays as
    /// written: nothing of it is read or recorded. Holds the span of its
    /// target token, if it has one.
    Unchecked(Option<SourceSpan>),
}

impl InclusionReach {
    /// The target token the body passes leave as written.
    pub(crate) fn reserved(&self) -> Option<&SourceSpan> {
        match self {
            Self::Ordinary => None,
            Self::Late(late) => Some(&late.token.span),
            Self::Unchecked(target) => target.as_ref(),
        }
    }
}

/// A guarded target the body passes leave as written (see
/// [`InclusionReach::Late`]).
#[derive(Debug, Clone)]
pub(crate) struct LateTarget {
    pub kind: DirectiveKind,
    /// The decoded target and the span of its token in the current body,
    /// quotes included.
    pub token: Spanned<String>,
    /// Where the token starts in the authored body: the key of the call
    /// advisories the passive check held for it
    /// ([`ComposeReport::deliver_held_advisories`](super::ComposeReport::deliver_held_advisories)).
    pub authored: usize,
}

/// The targets of `current` read late (see [`InclusionReach::Late`]), with
/// the reach of every inclusion in an `unchecked` region, keyed by the start
/// of their directive's line.
///
/// A target is read late when an authored guard can leave its inclusion out
/// ([`InclusionSites::is_guarded`] under `operations`), its token is still
/// the authored one and holds an expression, and the token ends at a word
/// boundary; an unquoted token runs through its `{{ … }}` segments to the
/// next whitespace outside one (`{{ a }}/b.md` and `./x-{{ f(a, b) }}.md` are
/// each one target). A token the target grammar
/// cuts short is read with the body. Nothing is read late without the map to
/// the authored body.
pub(crate) fn inclusion_reach(
    current: &str,
    data: &DataRanges,
    authored: Option<&crate::markdown::compose::body_origin::AuthoredBody>,
    unchecked: &[SourceSpan],
    operations: &ComposeOperationSet,
) -> Vec<(usize, InclusionReach)> {
    let Some(authored) = authored else {
        return Vec::new();
    };
    if !current.contains("::") {
        return Vec::new();
    }
    let in_unchecked = |offset: usize| unchecked.iter().any(|range| range.start <= offset && offset < range.end);
    let mut reach = Vec::new();
    for directive in scan_darkmatter_directives_in(current, Some(data)) {
        if !matches!(directive.kind, DirectiveKind::File | DirectiveKind::Code | DirectiveKind::Url) {
            continue;
        }
        let line_start = current[..directive.span.start].rfind('\n').map_or(0, |at| at + 1);
        if in_unchecked(directive.keyword_span.start) {
            reach.push((line_start, InclusionReach::Unchecked(directive.target.map(|target| target.span))));
            continue;
        }
        let Some(target) = directive.target else {
            continue;
        };
        let bounded = current[target.span.end..].chars().next().is_none_or(char::is_whitespace);
        let holds_expression = whole_value_span(&target.value).is_some()
            || !ExpressionFinder::scan_plain(&target.value).expressions.is_empty();
        if !bounded || !holds_expression || data.intersects(&target.span) {
            continue;
        }
        let Some(site) = authored.inclusion_at(current, &directive.keyword_span) else {
            continue;
        };
        let Some(authored_target) = authored.project(current, &target.span).filter(|span| Some(span) == site.target.as_ref())
        else {
            continue;
        };
        if authored.inclusion_sites().is_guarded(site, operations) {
            reach.push((
                line_start,
                InclusionReach::Late(LateTarget { kind: directive.kind, token: target, authored: authored_target.start }),
            ));
        }
    }
    reach
}

pub(crate) use inclusion_sites::{GuardOwner, InclusionSite, InclusionSites, when_value};

/// The authored inclusion index ([`InclusionSites`]).
mod inclusion_sites {
    use super::*;

    /// The construct that owns a guard around a body inclusion.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum GuardOwner {
        File,
        Code,
        Url,
        Block,
        Map,
        Filter,
    }

    impl GuardOwner {
        pub(crate) fn of_inclusion(kind: DirectiveKind) -> Option<Self> {
            match kind {
                DirectiveKind::File => Some(Self::File),
                DirectiveKind::Code => Some(Self::Code),
                DirectiveKind::Url => Some(Self::Url),
                _ => None,
            }
        }

        /// The directive's name without `::`, as `condition/always-false`
        /// sends it.
        pub(crate) fn token(self) -> &'static str {
            match self {
                Self::File => "file",
                Self::Code => "code",
                Self::Url => "url",
                Self::Block => "block",
                Self::Map => "map",
                Self::Filter => "filter",
            }
        }
    }

    /// A `::block`, `::map`, or `::filter` that can leave out the inclusions in
    /// its body: it has a `when=`, or (a collection) a predicate that selects
    /// which copies of its body are composed.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct GuardRegion {
        pub owner: GuardOwner,
        /// Where the whole region, opener line included, starts in the
        /// authored text.
        pub start: usize,
        /// The region's body in the authored text, both wrapper lines excluded.
        pub body: SourceSpan,
        /// The authored `when=` value, delimiters excluded.
        pub when: Option<SourceSpan>,
        /// The authored callbacks that select the copies, delimiters
        /// excluded: a `::filter` predicate, `filter=`, `while=`, and
        /// `until=`, in that order. A `::map` transform and `sort=` select
        /// nothing.
        pub selections: Vec<SourceSpan>,
    }

    impl GuardRegion {
        /// Whether a selecting callback chooses which copies are composed.
        pub(crate) fn selects(&self) -> bool {
            !self.selections.is_empty()
        }
    }

    /// One authored `::file`, `::code`, or `::url` directive with the guards
    /// around it. Spans index the authored text.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct InclusionSite {
        pub kind: DirectiveKind,
        pub keyword: SourceSpan,
        /// The target token, quotes included.
        pub target: Option<SourceSpan>,
        /// The value of its own winning (last) `when=`, delimiters excluded.
        pub when: Option<SourceSpan>,
        /// Indexes into [`InclusionSites::regions`] of every enclosing guard
        /// region, outermost first.
        regions: Vec<usize>,
    }

    /// Every authored body inclusion of one text and the guards around each.
    ///
    /// Built once from the text before any stage rewrote it (see
    /// [`AuthoredBody::inclusion_sites`](super::body_origin::AuthoredBody::inclusion_sites)),
    /// so a copy of a directive in an expanded, pruned, or interpolated body is
    /// found by projecting its keyword back. Directives in code regions are not
    /// sites. The index is structural: it knows nothing of what a guard or target
    /// evaluates to. A region is recorded whatever operations are enabled; a
    /// query names the operations whose regions take effect.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub(crate) struct InclusionSites {
        /// Sorted by keyword offset.
        pub(super) sites: Vec<InclusionSite>,
        regions: Vec<GuardRegion>,
    }

    impl InclusionSites {
        /// Scans `authored` for its inclusions and their guards.
        ///
        /// Regions are paired as composition pairs them. A text whose blocks do
        /// not pair has no region facts (composition rejects it), and a
        /// collection header that does not validate contributes no region.
        pub(crate) fn scan(authored: &str) -> Self {
            if !authored.contains("::") {
                return Self::default();
            }
            let directives = scan_darkmatter_directives(authored);
            let mut regions = Vec::new();
            let context = biscuit_terminal::errors::SourceContext::new(Default::default(), Default::default(), "");
            if let Ok(blocks) = crate::markdown::compose::page_blocks::parser::parse_page_blocks(authored, context) {
                collect_page_guards(authored, &blocks, &directives, &mut regions);
            }
            collect_collection_guards(
                &crate::markdown::compose::collection_blocks::scan_collection_regions_lenient(authored).regions,
                &mut regions,
            );
            // Enclosing regions are listed outermost first.
            regions.sort_by_key(|region| (region.body.start, std::cmp::Reverse(region.body.end)));

            let sites = directives
                .into_iter()
                .filter_map(|directive| {
                    GuardOwner::of_inclusion(directive.kind)?;
                    let when = directive
                        .options
                        .iter()
                        .rev()
                        .find(|option| option.key.value == "when")
                        .and_then(|option| option.value.as_ref())
                        .map(|value| unquoted(authored, &value.span));
                    let enclosing = regions
                        .iter()
                        .enumerate()
                        .filter(|(_, region)| region.body.start <= directive.keyword_span.start
                            && directive.keyword_span.start < region.body.end)
                        .map(|(index, _)| index)
                        .collect();
                    Some(InclusionSite {
                        kind: directive.kind,
                        keyword: directive.keyword_span,
                        target: directive.target.map(|target| target.span),
                        when,
                        regions: enclosing,
                    })
                })
                .collect();
            Self { sites, regions }
        }

        /// The site whose keyword starts at authored byte `keyword`.
        pub(crate) fn at_keyword(&self, keyword: usize) -> Option<&InclusionSite> {
            let index = self.sites.binary_search_by_key(&keyword, |site| site.keyword.start).ok()?;
            self.sites.get(index)
        }

        /// The regions around `site` that `operations` enables, outermost first.
        pub(crate) fn guards_of<'s>(
            &'s self,
            site: &'s InclusionSite,
            operations: &'s ComposeOperationSet,
        ) -> impl Iterator<Item = &'s GuardRegion> + 's {
            site.regions
                .iter()
                .filter_map(|index| self.regions.get(*index))
                .filter(|region| region_enabled(region.owner, operations))
        }

        /// Whether a guard can leave `site` out before its target is read: its
        /// own `when=`, or an enabled region around it with a `when=` or a
        /// selecting predicate.
        pub(crate) fn is_guarded(&self, site: &InclusionSite, operations: &ComposeOperationSet) -> bool {
            site.when.is_some()
                || self.guards_of(site, operations).any(|region| region.when.is_some() || region.selects())
        }

        /// The sites a guard can leave out under `operations` (see
        /// [`Self::is_guarded`]), in authored order.
        pub(crate) fn guarded<'s>(
            &'s self,
            operations: &'s ComposeOperationSet,
        ) -> impl Iterator<Item = &'s InclusionSite> + 's {
            self.sites.iter().filter(move |site| self.is_guarded(site, operations))
        }

        /// The guard region whose whole span starts at authored byte `start`.
        pub(crate) fn region_at(&self, start: usize) -> Option<&GuardRegion> {
            self.regions.iter().find(|region| region.start == start)
        }

        /// Whether an authored inclusion lies in `body`.
        pub(crate) fn has_inclusion_in(&self, body: &SourceSpan) -> bool {
            let first = self.sites.partition_point(|site| site.keyword.start < body.start);
            self.sites.get(first).is_some_and(|site| site.keyword.start < body.end)
        }
    }

    fn region_enabled(owner: GuardOwner, operations: &ComposeOperationSet) -> bool {
        use crate::markdown::compose::pipeline::operations::ComposeOperation;
        match owner {
            GuardOwner::Block => operations.contains(ComposeOperation::PageBlocks),
            GuardOwner::Map | GuardOwner::Filter => operations.contains(ComposeOperation::CollectionBlocks),
            GuardOwner::File | GuardOwner::Code | GuardOwner::Url => true,
        }
    }

    /// The value of the winning (last) `when=` of the directive whose line
    /// starts at `line_start` of `text`, delimiters excluded.
    pub(crate) fn when_value(text: &str, line_start: usize) -> Option<SourceSpan> {
        let line = &text[line_start..text[line_start..].find('\n').map_or(text.len(), |end| line_start + end)];
        let directive = scan_darkmatter_directives_in(line, None).into_iter().next()?;
        let option = directive.options.iter().rev().find(|option| option.key.value == "when")?;
        let value = unquoted(line, &option.value.as_ref()?.span);
        Some(line_start + value.start..line_start + value.end)
    }

    /// `span` of `text` without its surrounding quotes, when it has them.
    fn unquoted(text: &str, span: &SourceSpan) -> SourceSpan {
        let token = &text[span.clone()];
        match token.as_bytes() {
            [open @ (b'"' | b'\''), .., close] if token.len() >= 2 && open == close => span.start + 1..span.end - 1,
            _ => span.clone(),
        }
    }

    /// Pre-order, so a parent precedes its children.
    fn collect_page_guards(
        authored: &str,
        blocks: &[crate::markdown::compose::page_blocks::PageBlockRegion],
        directives: &[crate::markdown::compose::directives_api::ParsedDirective],
        regions: &mut Vec<GuardRegion>,
    ) {
        for block in blocks {
            let when = directives
                .iter()
                .find(|directive| {
                    directive.kind == DirectiveKind::Block
                        && block.span.start <= directive.keyword_span.start
                        && directive.keyword_span.start < block.body_span.start
                })
                .and_then(|opener| opener.options.iter().rev().find(|option| option.key.value == "when"))
                .and_then(|option| option.value.as_ref())
                .map(|value| unquoted(authored, &value.span));
            if block.options.when_expr.is_some() {
                regions.push(GuardRegion {
                    owner: GuardOwner::Block,
                    start: block.span.start,
                    body: block.body_span.clone(),
                    when,
                    selections: Vec::new(),
                });
            }
            collect_page_guards(authored, &block.children, directives, regions);
        }
    }

    fn collect_collection_guards(
        collections: &[crate::markdown::compose::collection_blocks::CollectionRegion],
        regions: &mut Vec<GuardRegion>,
    ) {
        use crate::markdown::compose::collection_blocks::CollectionKind;
        for collection in collections {
            let header = &collection.header;
            let authored = |quoted: &crate::markdown::compose::collection_blocks::QuotedExpression| {
                quoted.authored_range(0..quoted.text.len())
            };
            let predicate = header.callback.as_ref().filter(|_| collection.kind == CollectionKind::Filter);
            let selections: Vec<SourceSpan> = [predicate, header.filter.as_ref(), header.while_predicate.as_ref(), header.until_predicate.as_ref()]
                .into_iter()
                .flatten()
                .filter_map(authored)
                .collect();
            let when = header.when.as_ref().and_then(authored);
            if when.is_some() || !selections.is_empty() {
                regions.push(GuardRegion {
                    start: collection.span.start,
                    owner: match collection.kind {
                        CollectionKind::Map => GuardOwner::Map,
                        CollectionKind::Filter => GuardOwner::Filter,
                    },
                    body: collection.body_span.clone(),
                    when,
                    selections,
                });
            }
            collect_collection_guards(&collection.children, regions);
        }
    }
}

fn expression_root(expression: &Expr) -> Option<String> {
    match expression {
        Expr::Variable(path) => Some(path.clone()),
        Expr::Paren(inner) => expression_root(inner),
        _ => None,
    }
}

fn line_end_including_terminator(source: &str, line_end: usize) -> usize {
    match source.as_bytes().get(line_end..) {
        Some([b'\r', b'\n', ..]) => line_end + 2,
        Some([b'\n', ..]) => line_end + 1,
        _ => line_end,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::ComposeContext;
    use crate::markdown::compose::EffectiveStateBuilder;
    use crate::markdown::compose::expression::{ExpressionError, ResolvedBinding};
    use crate::markdown::compose::passive::DeferralReason;
    use crate::markdown::compose::pipeline::operations::ComposeOperation;
    use serde_json::{Value, json};

    fn text_of<'t>(text: &'t str, span: &SourceSpan) -> &'t str {
        &text[span.clone()]
    }

    fn only_site(sites: &InclusionSites) -> &InclusionSite {
        assert_eq!(sites.sites.len(), 1, "{sites:#?}");
        &sites.sites[0]
    }

    // ── Index ────────────────────────────────────────────────────────

    #[test]
    fn index_records_the_target_token_and_own_when_value() {
        for (body, target, when) in [
            ("::file \"{{ a }}\" when=\"x\"\n", "\"{{ a }}\"", Some("x")),
            ("::code './a b.rs' when='file_exists(\"a\")'\n", "'./a b.rs'", Some("file_exists(\"a\")")),
            ("::url {{ u }} when=x\n", "{{ u }}", Some("x")),
            // An unquoted token runs through its `{{ … }}` segments to the
            // next whitespace outside one.
            ("::file {{ dir }}/notes.md when=\"dir\"\n", "{{ dir }}/notes.md", Some("dir")),
            ("::file ./x-{{ f(a, b) }}.md when=\"a\"\n", "./x-{{ f(a, b) }}.md", Some("a")),
            ("::code {{ a }}{{ b }}.md when=\"a\"\n", "{{ a }}{{ b }}.md", Some("a")),
            ("::file ./a.md\n", "./a.md", None),
        ] {
            let sites = InclusionSites::scan(body);
            let site = only_site(&sites);
            assert_eq!(text_of(body, site.target.as_ref().unwrap()), target, "{body}");
            assert_eq!(site.when.as_ref().map(|when| text_of(body, when)), when, "{body}");
            assert_eq!(&body[site.keyword.clone()], site.kind.keyword());
            assert_eq!(sites.is_guarded(site, &ComposeOperationSet::all()), when.is_some(), "{body}");
        }
    }

    #[test]
    fn index_keeps_an_escaped_condition_as_authored_and_the_last_when() {
        let body = "::file ./a.md when=\"first\" when=\"a == \\\"b\\\"\"\n";
        let sites = InclusionSites::scan(body);
        let site = only_site(&sites);
        assert_eq!(text_of(body, site.when.as_ref().unwrap()), "a == \\\"b\\\"");
    }

    /// Every guard span the index keeps decodes, through
    /// [`decoded_value`](crate::markdown::compose::conditions::decoded_value),
    /// to the expression the gate or callback evaluates.
    #[test]
    fn index_guard_spans_decode_to_the_evaluated_expressions() {
        let body = concat!(
            r#"::block when="flag != \"off\"""#, "\n",
            r#"::filter names "n => flag != \"off\"" until='n => n == \'x\''"#, "\n",
            r#"::file ./a.md when="a == \"b\"""#, "\n",
            "::end-filter\n",
            "::end-block\n",
        );
        let sites = InclusionSites::scan(body);
        let all = ComposeOperationSet::all();
        let site = only_site(&sites);
        let decoded = |span: &SourceSpan| {
            crate::markdown::compose::conditions::decoded_value(body, span).map(|value| value.into_owned())
        };
        assert_eq!(decoded(site.when.as_ref().unwrap()).as_deref(), Some(r#"a == "b""#));
        let guards: Vec<_> = sites.guards_of(site, &all).collect();
        assert_eq!(decoded(guards[0].when.as_ref().unwrap()).as_deref(), Some(r#"flag != "off""#));
        let selections: Vec<_> = guards[1].selections.iter().map(decoded).collect();
        assert_eq!(selections, [Some(r#"n => flag != "off""#.to_string()), Some("n => n == 'x'".to_string())]);
    }

    #[test]
    fn index_spans_come_from_tokens_not_text_search() {
        // The target's text also appears in the keyword's line as the
        // condition and inside an earlier option-like word.
        let body = "intro x\n::file x when=\"x\"\n";
        let sites = InclusionSites::scan(body);
        let site = only_site(&sites);
        let target = site.target.clone().unwrap();
        let when = site.when.clone().unwrap();
        assert_eq!((&body[target.clone()], &body[when.clone()]), ("x", "x"));
        assert_eq!(target.start, body.find("::file").unwrap() + "::file ".len());
        assert_eq!(when.start, body.rfind('x').unwrap());
    }

    #[test]
    fn index_lists_mixed_nested_guards_outermost_first() {
        let body = concat!(
            "::block when=\"outer\"\n",
            "::filter items \"item => item.on\"\n",
            "::block\n",
            "::map item.paths \"path => path\" when=\"inner\"\n",
            "::file \"{{ path }}\"\n",
            "::end-map\n",
            "::end-block\n",
            "::end-filter\n",
            "::end-block\n",
            "::file ./after.md\n",
        );
        let sites = InclusionSites::scan(body);
        assert_eq!(sites.sites.len(), 2);
        let all = ComposeOperationSet::all();
        let inner = &sites.sites[0];
        let guards: Vec<_> = sites
            .guards_of(inner, &all)
            .map(|guard| (guard.owner, guard.when.as_ref().map(|when| &body[when.clone()]), guard.selects()))
            .collect();
        // The `::block` with no `when=` is no guard.
        assert_eq!(
            guards,
            [(GuardOwner::Block, Some("outer"), false), (GuardOwner::Filter, None, true), (GuardOwner::Map, Some("inner"), false)]
        );
        assert!(sites.is_guarded(inner, &all));
        let after = &sites.sites[1];
        assert_eq!(sites.guards_of(after, &all).count(), 0);
        assert!(!sites.is_guarded(after, &all));
    }

    #[test]
    fn index_keeps_each_selecting_callback_as_authored() {
        let body = concat!(
            "::filter items \"item => item.on\" filter=\"item => item.ok\"\n",
            "::map item.paths \"path => path\" while=\"p => p != 'stop'\" sort=\"p => p\"\n",
            "::map path.parts until=\"part => part == 'end'\"\n",
            "::file \"{{ part }}\"\n",
            "::end-map\n",
            "::end-map\n",
            "::end-filter\n",
        );
        let sites = InclusionSites::scan(body);
        let all = ComposeOperationSet::all();
        let selections: Vec<(GuardOwner, Vec<&str>)> = sites
            .guards_of(&sites.sites[0], &all)
            .map(|guard| (guard.owner, guard.selections.iter().map(|span| &body[span.clone()]).collect()))
            .collect();
        // A `::map` transform and `sort=` select nothing.
        assert_eq!(
            selections,
            [
                (GuardOwner::Filter, vec!["item => item.on", "item => item.ok"]),
                (GuardOwner::Map, vec!["p => p != 'stop'"]),
                (GuardOwner::Map, vec!["part => part == 'end'"]),
            ]
        );
    }

    #[test]
    fn index_skips_inclusions_in_code_regions() {
        let body = "::block when=\"false\"\n```md\n::file ./sample.md\n```\n::end-block\n";
        let sites = InclusionSites::scan(body);
        assert!(sites.sites.is_empty());
        let block_body = body.find("```").unwrap()..body.rfind("::end-block").unwrap();
        assert!(!sites.has_inclusion_in(&block_body));

        let body = "::block when=\"false\"\n::code ./a.rs\n::end-block\n";
        let sites = InclusionSites::scan(body);
        let block_body = body.find("::code").unwrap()..body.rfind("::end-block").unwrap();
        assert!(sites.has_inclusion_in(&block_body));
        assert!(!sites.has_inclusion_in(&(0..body.find("::code").unwrap())));
    }

    #[test]
    fn index_honors_disabled_region_stages() {
        let body = "::map items \"item => item\" when=\"on\"\n::file ./a.md\n::end-map\n::block when=\"on\"\n::url ./b.md\n::end-block\n";
        let sites = InclusionSites::scan(body);
        let [in_map, in_block] = &sites.sites[..] else { panic!("{sites:#?}") };
        let all = ComposeOperationSet::all();
        assert!(sites.is_guarded(in_map, &all) && sites.is_guarded(in_block, &all));

        let mut no_collections = all;
        no_collections.remove(ComposeOperation::CollectionBlocks);
        assert!(!sites.is_guarded(in_map, &no_collections));
        assert!(sites.is_guarded(in_block, &no_collections));

        let mut no_blocks = all;
        no_blocks.remove(ComposeOperation::PageBlocks);
        assert!(sites.is_guarded(in_map, &no_blocks));
        assert!(!sites.is_guarded(in_block, &no_blocks));
    }

    #[test]
    fn index_treats_only_selection_as_a_collection_guard() {
        let all = ComposeOperationSet::all();
        for (header, guarded) in [
            ("::map items \"item => item.path\"", false),
            ("::map items \"item => item\" sort=\"item => item.path\"", false),
            ("::map items", false),
            ("::filter items \"item => file_exists(item)\"", true),
            ("::map items \"item => item\" filter=\"item => item.on\"", true),
            ("::map items while=\"item => item.on\"", true),
            ("::filter items \"item => true\" until=\"item => item.done\"", true),
        ] {
            let closer = if header.starts_with("::map") { "::end-map" } else { "::end-filter" };
            let body = format!("{header}\n::file \"{{{{ item }}}}\"\n{closer}\n");
            let sites = InclusionSites::scan(&body);
            let site = only_site(&sites);
            assert_eq!(sites.is_guarded(site, &all), guarded, "{header}");
        }
    }

    #[test]
    fn index_spans_locate_with_crlf_and_multibyte_columns() {
        let body = "é intro\r\n::block when=\"ünï\"\r\n  ::file \"ö {{ p }}\" when=\"ä\"\r\n::end-block\r\n";
        let sites = InclusionSites::scan(body);
        let site = only_site(&sites);
        let at = |span: &SourceSpan| {
            let located = crate::markdown::AuthoredSpan::locate(body, span.clone()).unwrap();
            (located.line(), located.column())
        };
        assert_eq!(text_of(body, site.target.as_ref().unwrap()), "\"ö {{ p }}\"");
        assert_eq!(at(site.target.as_ref().unwrap()), (3, 10));
        assert_eq!(at(site.when.as_ref().unwrap()), (3, 28));
        let all = ComposeOperationSet::all();
        let [block] = &sites.guards_of(site, &all).collect::<Vec<_>>()[..] else {
            panic!("one guard");
        };
        assert_eq!(text_of(body, block.when.as_ref().unwrap()), "ünï");
        assert_eq!(at(block.when.as_ref().unwrap()), (2, 15));
    }

    #[test]
    fn a_copied_keyword_finds_its_authored_site_and_data_finds_none() {
        use crate::markdown::compose::body_origin::{BodyProvenance, TextEdit};
        let authored = "::block when=\"on\"\n::file \"{{ p }}\"\n::end-block\n";
        let markdown = crate::markdown::Markdown::from(authored.to_string());
        let body = BodyProvenance::capture(&markdown);
        let authored_body = body.authored.clone().unwrap();
        // An earlier stage rewrote the opener line away and inserted a
        // directive line as data in front.
        let inserted = "::file ./data.md\n";
        let after = format!("{inserted}::file \"{{{{ p }}}}\"\n::end-block\n");
        let edits = [TextEdit::data(0..0, inserted.len()), TextEdit::authored(0.."::block when=\"on\"\n".len(), 0)];
        let advanced = authored_body.clone().advanced(authored, &edits, &after).unwrap();

        let copied = after.rfind("::file").unwrap();
        let site = advanced.inclusion_at(&after, &(copied..copied + "::file".len())).unwrap();
        assert_eq!(site.keyword.start, authored.find("::file").unwrap());
        assert!(advanced.inclusion_sites().is_guarded(site, &ComposeOperationSet::all()));
        assert!(advanced.inclusion_at(&after, &(0.."::file".len())).is_none());
        // Every version of the body shares the one scan.
        assert!(std::ptr::eq(advanced.inclusion_sites(), authored_body.inclusion_sites()));
    }

    // ── Target values ────────────────────────────────────────────────

    fn state(frontmatter: Value) -> crate::markdown::compose::EffectiveState {
        let Value::Object(map) = frontmatter else { panic!("object") };
        EffectiveStateBuilder::new()
            .with_frontmatter(map.into_iter().collect())
            .with_context(ComposeContext::fixed_for_testing())
            .build()
            .unwrap()
    }

    fn evaluate_token(
        token: &str,
        lookup: &impl EvaluationLookup,
        policy: ExpressionFailurePolicy,
    ) -> Result<Option<InclusionTargetValue>, LocatedInterpolationError> {
        let line = format!("::file {token}");
        let directive = scan_darkmatter_directives(&line).pop().unwrap();
        let target = directive.target.unwrap();
        let evaluator = Evaluator::new(lookup);
        evaluate_inclusion_target(&InclusionTarget { kind: DirectiveKind::File, token: &target, raw: &line[target.span.clone()], line: 4 }, &evaluator, policy, None, None)
    }

    fn value_of(token: &str, frontmatter: Value) -> InclusionTargetValue {
        evaluate_token(token, &state(frontmatter), ExpressionFailurePolicy::Strict).unwrap().expect("an evaluated target")
    }

    #[test]
    fn a_whole_value_is_typed_in_either_quoting_form() {
        for token in ["{{ focus }}", "\"{{ focus }}\"", "'{{ focus }}'", "\"{{focus}}\""] {
            let null = value_of(token, json!({ "focus": null }));
            assert_eq!(null.target, EvaluatedDirectiveTarget::Absent { reason: AbsentTargetReason::Null, root: Some("focus".into()) }, "{token}");
            let [warning] = &null.warnings[..] else { panic!("{token}: one warning") };
            let detail = warning.event.pending_facts().unwrap().detail().clone();
            assert_eq!(detail, json!({"reason": "absent_target", "name": "focus", "directive": "file", "failure": "null_target"}));
            assert_eq!(warning.line_number, Some(4));

            let empty = value_of(token, json!({ "focus": "" }));
            assert_eq!(empty.target, EvaluatedDirectiveTarget::Absent { reason: AbsentTargetReason::EmptyString, root: Some("focus".into()) }, "{token}");
            assert_eq!(empty.warnings[0].event.pending_facts().unwrap().detail()["failure"], "empty_target");

            let concrete = value_of(token, json!({ "focus": "my notes/a b.md" }));
            assert_eq!(concrete.target, EvaluatedDirectiveTarget::Concrete("my notes/a b.md".into()), "{token}");
            assert!(concrete.warnings.is_empty());
            assert_eq!(concrete.replacements, 1);
        }
    }

    #[test]
    fn a_template_renders_text_and_keeps_literal_braces() {
        let frontmatter = json!({ "dir": "docs", "empty": "" });
        for (token, rendered) in [
            ("\"{{ dir }}/log.md\"", "docs/log.md"),
            // Unquoted, a token that opens with `{` is read as one balanced
            // value, so a bare template starts with path text.
            ("./{{dir}}/{{dir}}.md", "./docs/docs.md"),
            ("\"{{ dir }}/{{{ raw }}}.md\"", "docs/{{ raw }}.md"),
            // A template is a path even when it renders empty; the parser
            // rejects the empty target.
            ("\"{{ empty }}{{ empty }}\"", ""),
        ] {
            let value = value_of(token, frontmatter.clone());
            assert_eq!(value.target, EvaluatedDirectiveTarget::Concrete(rendered.into()), "{token}");
            assert!(value.warnings.is_empty(), "{token}");
        }
    }

    #[test]
    fn a_literal_target_is_not_evaluated() {
        for token in ["./a.md", "\"./a b.md\"", "\"\"", "\"{{{ literal }}}\""] {
            assert!(evaluate_token(token, &state(json!({})), ExpressionFailurePolicy::Strict).unwrap().is_none(), "{token}");
        }
    }

    #[test]
    fn a_failure_is_located_at_the_whole_token() {
        for (token, policy) in [
            ("\"{{ > bad }}\"", ExpressionFailurePolicy::Strict),
            // A whole value fails under either policy.
            ("'{{ > bad }}'", ExpressionFailurePolicy::Lenient),
            ("\"{{ dir }}/{{ > bad }}\"", ExpressionFailurePolicy::Strict),
        ] {
            let Err(failure) = evaluate_token(token, &state(json!({ "dir": "d" })), policy) else {
                panic!("{token} must fail");
            };
            let at = "::file ".len();
            assert_eq!(failure.span, Some(at..at + token.len()), "{token}");
        }
        // A template follows the lenient policy: the hole stays as written.
        let value = evaluate_token("\"{{ dir }}/{{ > bad }}\"", &state(json!({ "dir": "d" })), ExpressionFailurePolicy::Lenient)
            .unwrap()
            .unwrap();
        assert_eq!(value.target, EvaluatedDirectiveTarget::Concrete("d/{{ > bad }}".into()));
        assert_eq!(value.warnings.len(), 1);
    }

    /// A lookup whose `late` value only a command could produce.
    struct LateLookup;

    impl EvaluationLookup for LateLookup {
        fn get(&self, path: &str) -> Option<Value> {
            (path == "dir").then(|| json!("docs"))
        }

        fn resolve(&self, path: &str) -> Result<ResolvedBinding, ExpressionError> {
            if path == "late" {
                return Err(ExpressionError::Unavailable(Box::new(DeferralReason::Command { command: "make-path".into() })));
            }
            Ok(ResolvedBinding::classify(path, self.get(path)))
        }
    }

    #[test]
    fn an_unavailable_value_defers_the_whole_target_with_its_reason() {
        let reason = DeferralReason::Command { command: "make-path".into() };
        for token in ["{{ late }}", "\"{{ late }}\"", "\"{{ dir }}/{{ late }}.md\""] {
            let value = evaluate_token(token, &LateLookup, ExpressionFailurePolicy::Strict).unwrap().unwrap();
            assert_eq!(value.target, EvaluatedDirectiveTarget::Deferred(reason.clone()), "{token}");
            assert!(value.warnings.is_empty(), "{token}");
        }
    }

    /// A lookup whose `spec` is spelled `sub/mod.md` and bound to the file
    /// that spelling planned from `root`; `label` has the same text, unbound.
    struct BoundLookup {
        file: crate::markdown::compose::FileValue,
    }

    impl BoundLookup {
        fn new(root: &std::path::Path) -> Self {
            let context = biscuit_file::FileResolutionContext::new(root.to_path_buf());
            let target = biscuit_file::FileReference::new("sub/mod.md").unwrap().plan_local_target(&context).unwrap();
            let file = crate::markdown::compose::FileValue::new(
                target,
                context,
                vec![crate::markdown::compose::ValuePathSegment::Key("spec".into())],
                None,
                crate::markdown::compose::FileValueMode::PlannedLazy,
            );
            Self { file }
        }
    }

    impl EvaluationLookup for BoundLookup {
        fn get(&self, path: &str) -> Option<Value> {
            matches!(path, "spec" | "label").then(|| json!("sub/mod.md"))
        }

        fn file_bindings(&self, path: &str) -> crate::markdown::compose::FileValueBindings {
            let mut files = crate::markdown::compose::FileValueBindings::default();
            if path == "spec" {
                files.insert(Vec::new(), self.file.clone());
            }
            files
        }
    }

    #[test]
    fn a_whole_value_bound_to_a_file_names_the_selected_entry() {
        let dir = tempfile::tempdir().unwrap();
        let lookup = BoundLookup::new(dir.path());
        let entry = biscuit_file::faithful_path_text(lookup.file.path()).unwrap();
        for token in ["{{ spec }}", "\"{{ spec }}\"", "{{ (spec) }}"] {
            let value = evaluate_token(token, &lookup, ExpressionFailurePolicy::Strict).unwrap().unwrap();
            assert_eq!(value.target, EvaluatedDirectiveTarget::Concrete(entry.clone()), "{token}");
        }
        // Equal text that is not the bound occurrence, and text a template
        // builds, are looked up as written.
        for token in ["{{ label }}", "{{ spec + '' }}", "\"{{ spec }}/x.md\"", "./{{ spec }}"] {
            let value = evaluate_token(token, &lookup, ExpressionFailurePolicy::Strict).unwrap().unwrap();
            let EvaluatedDirectiveTarget::Concrete(text) = value.target else { panic!("{token}: concrete") };
            assert_ne!(text, entry, "{token}");
            assert!(text.contains("sub/mod.md"), "{token}: {text}");
        }
    }

    // ── Target tokens ────────────────────────────────────────────────

    #[test]
    fn an_encoded_target_reads_back_as_one_token() {
        for value in [
            "./a.md",
            "C:\\docs\\a.md",
            "my notes/a b.md",
            "a.md\" when=\"false",
            "a.md when=false",
            "a.md\n::file ./secret.md",
            "tab\there\r\n",
            "{\"not\": \"json\"}",
            "[x]",
            "'quoted'",
            "x-{{y",
            "x-{{ y }}",
            "back\\slash \"q\"",
            "./notes/authors' notes.md",
            "./notes/the \"final\" report.md",
            "",
        ] {
            let token = encode_target_token(value);
            let line = format!("{token} when=\"keep\"");
            let mut cursor = crate::markdown::compose::parse_utils::Cursor::new(&line);
            assert_eq!(cursor.read_value(1).unwrap(), value, "{token}");
            assert_eq!(&line[cursor.pos()..], " when=\"keep\"", "{token}");
            assert!(!token.contains('\n') && !token.contains('\r'), "{token}");
        }
        // An ordinary path keeps its bytes.
        assert_eq!(encode_target_token("./docs/a.md"), "./docs/a.md");
        assert_eq!(encode_target_token("a b"), "\"a b\"");
    }
}
