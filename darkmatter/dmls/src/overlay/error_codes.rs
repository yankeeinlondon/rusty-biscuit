//! Passive lifecycle classification proofs and the detail fields they establish.
//!
//! Built-in hosts use the active event catalog and embedded template declarations.
//! External hosts retain their published code inventory, or the open legacy list
//! fallback when they publish none. Equality on code is exact; equality on type,
//! subtype, and kind intersects the codes reachable on that host's surface.
//! Detail completion offers fields common to every reachable template. Error and
//! immediate cause proofs are independent. Only true conjunctions, then branches,
//! and enclosing when guards establish facts; inequality and else branches do not.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use darkmatter::lifecycle::registry::ERROR_GLOBAL;
use darkmatter::markdown::compose::expression::{ComparisonOp, Expr, SpannedExpr, SpannedExprKind};
use darkmatter::markdown::lists::{LIST_CATEGORY, ListErrorCode};
use darkmatter::markdown::schemas::catalog::GlobalCatalog;
use darkmatter::markdown::span::SourceSpan;
use simplified_schema::SimplifiedSchema;
use darkmatter::user_events::inspection::{EventTypeCatalog, TypedEventField, TypedEventMembers, matches_selection, schema_members};
use simplified_schema::completion::PathStep;

use crate::overlay::FrontmatterAst;

/// One `err.detail` field a code declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailField {
    /// The field name.
    pub name: String,
    /// Its type (`file`, `number`, …); `None` where the declaring catalog
    /// names fields only, as a host's lifecycle artifact does.
    pub kind: Option<String>,
    /// Whether the detail can carry null.
    pub optional: bool,
}

/// The error codes a host's lifecycle stacks know, with their detail.
#[derive(Debug)]
pub struct KnownCodes {
    codes: BTreeMap<String, Vec<DetailField>>,
    templates: EventTypeCatalog,
    closed: bool,
    classified: bool,
    state_fields: Vec<DetailField>,
}

impl KnownCodes {
    /// Published external codes plus shared list codes. Empty metadata keeps
    /// the external-host fallback open.
    #[cfg(test)]
    pub fn for_host(published: &BTreeMap<String, Vec<String>>) -> Arc<Self> {
        Self::for_host_with_states(published, None)
    }

    pub(crate) fn for_host_with_states(
        published: &BTreeMap<String, Vec<String>>,
        states: Option<&darkmatter::config::registration::MarkdownSequenceStates>,
    ) -> Arc<Self> {
        Self::from_metadata(published, states, false)
    }

    fn from_metadata(
        published: &BTreeMap<String, Vec<String>>,
        states: Option<&darkmatter::config::registration::MarkdownSequenceStates>,
        builtin: bool,
    ) -> Arc<Self> {
        use darkmatter::config::registration::SequenceDetailType;

        if published.is_empty() && states.is_none() {
            return Self::open();
        }
        let mut codes = if builtin { BTreeMap::new() } else { list_codes() };
        let mut templates = EventTypeCatalog::default();
        for (code, fields) in published {
            if codes.contains_key(code) {
                continue;
            }
            let schema = builtin.then(|| template_detail(code)).flatten();
            if builtin { templates.insert(code.clone(), schema); }
            let fields = if let Some(schema) = schema {
                schema.properties().iter().map(|(name, declaration)| {
                    TypedEventField::from_def(name, declaration.def(), declaration.definitions()).into()
                }).collect()
            } else {
                fields.iter().map(|name| DetailField { name: name.clone(), kind: None, optional: true }).collect()
            };
            codes.insert(code.clone(), fields);
        }
        let mut state_fields = BTreeMap::<String, DetailField>::new();
        if let Some(states) = states {
            for (code, detail) in &states.errors {
                let fields = detail.iter().map(|(name, declaration)| {
                    let kind = match declaration.value_type {
                        SequenceDetailType::String => "string",
                        SequenceDetailType::Number => "number",
                    };
                    let field = DetailField { name: name.clone(), kind: Some(kind.to_string()), optional: declaration.optional };
                    state_fields.entry(name.to_string()).and_modify(|held| {
                        if held.kind != field.kind {
                            held.kind = None;
                        }
                    }).or_insert_with(|| DetailField { optional: true, ..field.clone() });
                    field
                }).collect();
                if builtin { templates.insert(code.clone(), None); }
                codes.insert(code.clone(), fields);
            }
        }
        Arc::new(Self { codes, templates, closed: !published.is_empty(), classified: builtin, state_fields: state_fields.into_values().collect() })
    }

    pub(crate) fn builtin_with_states(
        host: &str,
        states: Option<&darkmatter::config::registration::MarkdownSequenceStates>,
    ) -> Arc<Self> {
        static MD: OnceLock<Arc<KnownCodes>> = OnceLock::new();
        static CLAUDINE: OnceLock<Arc<KnownCodes>> = OnceLock::new();
        let build = |states| Self::from_metadata(darkmatter::lifecycle::host_profile::builtin_error_codes(host), states, true);
        // States change the table only through `errors`.
        if states.is_some_and(|states| !states.errors.is_empty()) {
            return build(states);
        }
        match host {
            "md" => Arc::clone(MD.get_or_init(|| build(None))),
            "claudine" => Arc::clone(CLAUDINE.get_or_init(|| build(None))),
            _ => build(states),
        }
    }

    /// A built-in host's closed active event surface, shared by every document.
    pub fn builtin(host: &str) -> Arc<Self> {
        Self::builtin_with_states(host, None)
    }

    /// The external-host fallback when no error metadata was published.
    pub fn open() -> Arc<Self> {
        static OPEN: OnceLock<Arc<KnownCodes>> = OnceLock::new();
        Arc::clone(OPEN.get_or_init(|| Arc::new(Self { codes: list_codes(), templates: EventTypeCatalog::default(), closed: false, classified: false, state_fields: Vec::new() })))
    }

    /// The detail `code` declares, when it is known.
    pub fn detail(&self, code: &str) -> Option<&[DetailField]> {
        self.codes.get(code).map(Vec::as_slice)
    }

    /// Whether code segments have the shared classification semantics.
    pub fn uses_classifications(&self) -> bool { self.classified }

    /// Codes reachable under every supplied guard. External metadata only
    /// defines identity by exact code.
    fn reachable(&self, selectors: &[ClassificationComparison]) -> impl Iterator<Item = (&str, &[DetailField])> {
        self.iter().filter(|(code, _)| !selectors.is_empty() && selectors.iter().all(|selector| {
            (self.classified || selector.member == "code") && matches_selection(code, selector.member, &selector.value)
        }))
    }

    /// Common detail fields of every code reachable under all supplied guards.
    pub fn narrowed_detail(&self, selectors: &[ClassificationComparison]) -> Option<Vec<DetailField>> {
        let mut reachable = self.reachable(selectors);
        let (_, first) = reachable.next()?;
        let mut fields = first.to_vec();
        for (_, detail) in reachable {
            intersect(&mut fields, detail);
        }
        Some(fields)
    }

    /// Members at an authored event path. Shared fields come from the global
    /// schema. Detail replaces that view only for its own subject's guard.
    pub fn members(&self, steps: &[Step<'_>], proofs: &[Proof]) -> Members {
        let Some((subject, tail)) = subject_of(steps) else { return Members::open() };
        if let [detail, tail @ ..] = tail
            && detail.key() == Some("detail")
        {
            let selectors = codes_for(proofs, subject);
            return self.detail_members(tail, &selectors);
        }
        if !self.classified {
            return Members::open();
        }
        let Some(global) = GlobalCatalog::darkmatter().global(ERROR_GLOBAL) else {
            return Members::open();
        };
        let path: Vec<_> = steps[1..].iter().map(Step::path).collect();
        schema_members(&[global.definition()], global.definitions(), &path, false).into()
    }

    fn detail_members(&self, tail: &[Step<'_>], selectors: &[ClassificationComparison]) -> Members {
        if tail.is_empty() {
            return match self.narrowed_detail(selectors) {
                Some(fields) => Members { fields, open: false },
                None if selectors.is_empty() => Members { fields: self.unguarded_fields().cloned().collect(), open: true },
                None => Members::open(),
            };
        }
        let path: Vec<_> = tail.iter().map(Step::path).collect();
        let selections: Vec<_> = selectors.iter().map(|selection| (selection.member, selection.value.as_str())).collect();
        self.templates.members(&path, &selections).into()
    }

    /// Prepared template types for passive expression call checking.
    pub fn template_types(&self) -> Option<&EventTypeCatalog> {
        self.classified.then_some(&self.templates)
    }

    /// Every known code with its detail, sorted by code.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[DetailField])> {
        self.codes.iter().map(|(code, detail)| (code.as_str(), detail.as_slice()))
    }

    /// Whether the set is closed: the host published its codes.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Whether a compared `code` that is not known is an error: any code in
    /// a closed set, only a `dm.list` code in an open one.
    pub fn checks(&self, code: &str) -> bool {
        self.closed || code.strip_prefix(LIST_CATEGORY).is_some_and(|rest| rest.starts_with('.'))
    }

    /// The optional members visible before a guard proves the error code.
    pub fn unguarded_fields(&self) -> impl Iterator<Item = &DetailField> {
        let shared = if self.codes.contains_key("dm.list.cycle") { Self::shared_fields() } else { &[] };
        self.state_fields.iter().chain(shared)
    }

    /// Every detail field some shared list code declares, once each, in
    /// catalog order: what `err.detail` may hold when no code is proven.
    pub fn shared_fields() -> &'static [DetailField] {
        static SHARED: OnceLock<Vec<DetailField>> = OnceLock::new();
        SHARED.get_or_init(|| {
            let mut fields: Vec<DetailField> = Vec::new();
            for field in ListErrorCode::ALL.into_iter().flat_map(list_detail) {
                if !fields.iter().any(|known| known.name == field.name) {
                    fields.push(field);
                }
            }
            fields
        })
    }
}

fn template_detail(code: &str) -> Option<&'static SimplifiedSchema> {
    let classification = code.parse().ok()?;
    Some(darkmatter::user_events::catalog::embedded_detail(classification).ok()??.schema())
}

fn intersect(fields: &mut Vec<DetailField>, other: &[DetailField]) {
    fields.retain_mut(|field| {
        let Some(matching) = other.iter().find(|other| field.name == other.name && field.kind == other.kind) else {
            return false;
        };
        field.optional |= matching.optional;
        true
    });
}

impl From<TypedEventField> for DetailField {
    fn from(field: TypedEventField) -> Self {
        let kind = Some(field.kind());
        Self { name: field.name, kind, optional: field.optional }
    }
}

/// Named fields of a passive schema view. An open arm may allow other names
/// even when its siblings supply useful completion candidates.
#[derive(Default)]
pub struct Members {
    pub fields: Vec<DetailField>,
    pub open: bool,
}

impl Members {
    fn open() -> Self {
        Self { fields: Vec::new(), open: true }
    }
}

impl From<TypedEventMembers> for Members {
    fn from(members: TypedEventMembers) -> Self {
        Self { fields: members.fields.into_iter().map(Into::into).collect(), open: members.open }
    }
}

/// The shared `dm.list.*` codes, from Darkmatter's catalog.
fn list_codes() -> BTreeMap<String, Vec<DetailField>> {
    ListErrorCode::ALL.into_iter().map(|code| (code.as_str().to_string(), list_detail(code))).collect()
}

fn list_detail(code: ListErrorCode) -> Vec<DetailField> {
    code.detail().iter().map(|(name, kind)| DetailField { name: (*name).to_string(), kind: Some(kind.as_str().to_string()), optional: false }).collect()
}

/// Whose registered code a comparison or detail read concerns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// The selected error: `err.code`, `err.detail`.
    Error,
    /// Its one-level registered cause: `err.cause.code`, `err.cause.detail`.
    Cause,
}

impl Proof {
    /// A guard for the fallback call checker when there is no typed stack walk.
    pub fn guard(&self) -> Expr {
        let root = match self.subject {
            Subject::Error => ERROR_GLOBAL,
            Subject::Cause => "err.cause",
        };
        Expr::Comparison {
            left: Box::new(Expr::Variable(format!("{root}.{}", self.selection.member))),
            op: ComparisonOp::Equal,
            right: Box::new(Expr::StringLiteral(self.selection.value.clone())),
        }
    }
}

/// A classification comparison a guard proves for one [`Subject`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// Whose code is proven.
    pub subject: Subject,
    /// The exact code or derived classification member proved by the guard.
    pub selection: ClassificationComparison,
}

/// A constant comparison on a classification member. Keeping the member separate
/// preserves arbitrary external code spellings, including colons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassificationComparison {
    /// `code`, `type`, `subtype`, or `kind`.
    pub member: &'static str,
    /// The compared literal.
    pub value: String,
}

impl std::fmt::Display for ClassificationComparison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.member == "code" { f.write_str(&self.value) }
        else { write!(f, "{} == {}", self.member, self.value) }
    }
}

/// The classification comparisons `proofs` establish for `subject`.
pub fn codes_for(proofs: &[Proof], subject: Subject) -> Vec<ClassificationComparison> {
    proofs.iter().filter(|proof| proof.subject == subject).map(|proof| proof.selection.clone()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access<'e> {
    Key(&'e str),
    Index,
}

/// A constant member selection. The span of a bracket key includes its quotes.
#[derive(Debug)]
pub struct Step<'e> {
    access: Access<'e>,
    pub span: SourceSpan,
}

impl<'e> Step<'e> {
    fn path(&self) -> PathStep<'e> {
        match self.access {
            Access::Key(key) => PathStep::Key(key),
            Access::Index => PathStep::Index(0),
        }
    }

    pub fn key(&self) -> Option<&'e str> {
        match self.access {
            Access::Key(key) => Some(key),
            Access::Index => None,
        }
    }
}

/// The constant chain the expression selects. Computed keys end static lookup
/// but their base and index expressions can still be checked independently.
fn selected(expr: &SpannedExpr) -> Option<Vec<Step<'_>>> {
    match &expr.kind {
        SpannedExprKind::Variable(name) => Some(dotted(name, expr.span.start)),
        SpannedExprKind::MemberAccess { base, name } => {
            let mut steps = selected(base)?;
            steps.extend(dotted(name, expr.span.end - name.len()));
            Some(steps)
        }
        SpannedExprKind::Index { base, index } => {
            let access = match &index.kind {
                SpannedExprKind::StringLiteral(key) => Access::Key(key),
                _ if integer_index(index) => Access::Index,
                _ => return None,
            };
            let mut steps = selected(base)?;
            steps.push(Step { access, span: index.span.clone() });
            Some(steps)
        }
        SpannedExprKind::Paren(inner) => selected(inner),
        _ => None,
    }
}

fn integer_index(expr: &SpannedExpr) -> bool {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    let number = match &expr.kind {
        SpannedExprKind::Paren(inner) => return integer_index(inner),
        SpannedExprKind::NumberLiteral(number) => *number,
        SpannedExprKind::UnaryMinus(inner) => {
            let SpannedExprKind::NumberLiteral(number) = &inner.kind else { return false };
            -*number
        }
        _ => return false,
    };
    number.fract() == 0.0 && (-LIMIT..LIMIT).contains(&number)
}

fn dotted(name: &str, start: usize) -> Vec<Step<'_>> {
    let mut at = start;
    name.split('.').map(|part| {
        let step = Step { access: Access::Key(part), span: at..at + part.len() };
        at += part.len() + 1;
        step
    }).collect()
}

fn subject_of<'s, 'e>(steps: &'s [Step<'e>]) -> Option<(Subject, &'s [Step<'e>])> {
    let (root, rest) = steps.split_first()?;
    if root.key() != Some(ERROR_GLOBAL) { return None; }
    match rest {
        [cause, rest @ ..] if cause.key() == Some("cause") => Some((Subject::Cause, rest)),
        _ => Some((Subject::Error, rest)),
    }
}

/// The subject whose code `expr` reads, when it reads exactly a code.
fn classification_subject(expr: &SpannedExpr) -> Option<(Subject, &str)> {
    let steps = selected(expr)?;
    match subject_of(&steps)? {
        (subject, [field]) => field.key().filter(|name| matches!(*name, "code" | "type" | "subtype" | "kind")).map(|name| (subject, name)),
        _ => None,
    }
}

/// The text of a string literal node.
fn literal(expr: &SpannedExpr) -> Option<&str> {
    match &expr.kind {
        SpannedExprKind::StringLiteral(text) => Some(text),
        _ => None,
    }
}

/// The string literal `expr` compares with a code by `==`/`!=`, with the
/// code's subject and the literal's node.
fn compared_literal(expr: &SpannedExpr) -> Option<(ComparisonOp, Subject, &str, &str, &SpannedExpr)> {
    let SpannedExprKind::Comparison { left, op, right } = &expr.kind else { return None };
    if !matches!(op, ComparisonOp::Equal | ComparisonOp::NotEqual) {
        return None;
    }
    if let Some((subject, field)) = classification_subject(left) {
        return literal(right).map(|text| (*op, subject, field, text, right.as_ref()));
    }
    let (subject, field) = classification_subject(right)?;
    literal(left).map(|text| (*op, subject, field, text, left.as_ref()))
}

/// Exact and derived classification comparisons `expr` proves when true,
/// through parentheses and conjunctions, independently for error and cause.
pub fn proven_codes(expr: &SpannedExpr) -> Vec<Proof> {
    match &expr.kind {
        SpannedExprKind::Paren(inner) => proven_codes(inner),
        SpannedExprKind::FunctionCall { name, args } if name == "and" => args.iter().flat_map(proven_codes).collect(),
        _ => match compared_literal(expr) {
            Some((ComparisonOp::Equal, subject, field, value, _)) => vec![Proof {
                subject, selection: ClassificationComparison {
                    member: match field { "type" => "type", "subtype" => "subtype", "kind" => "kind", _ => "code" },
                    value: value.to_string(),
                },
            }],
            _ => Vec::new(),
        },
    }
}

/// Every string compared with a code in `expr`: its text and the span of
/// its content (quotes excluded) in the expression text.
pub fn compared_codes(expr: &SpannedExpr) -> Vec<(String, SourceSpan)> {
    let mut found = Vec::new();
    visit(expr, &mut |node| {
        if let Some((_, _, "code", code, literal)) = compared_literal(node) {
            let span = literal.span.start + 1..literal.span.end.saturating_sub(1).max(literal.span.start + 1);
            found.push((code.to_string(), span));
        }
    });
    found
}

/// A constant event read and the proofs in effect at its occurrence.
pub struct EventRead<'e> {
    pub steps: Vec<Step<'e>>,
    pub proofs: Vec<Proof>,
}

/// The exact event reads in `expr`, including the proofs of the enclosing
/// guards and any facts established earlier in the expression.
pub fn event_reads<'e>(expr: &'e SpannedExpr, outer: &[Proof]) -> Vec<EventRead<'e>> {
    let mut found = Vec::new();
    reads(expr, outer, &mut found);
    found
}

fn reads<'e>(expr: &'e SpannedExpr, proven: &[Proof], out: &mut Vec<EventRead<'e>>) {
    if let Some(steps) = selected(expr) {
        if subject_of(&steps).is_some() && steps.len() > 1 {
            out.push(EventRead { steps, proofs: proven.to_vec() });
        }
        return;
    }
    match &expr.kind {
        SpannedExprKind::FunctionCall { name, args } if name == "and" => {
            let mut acc = proven.to_vec();
            for arg in args {
                reads(arg, &acc, out);
                acc.extend(proven_codes(arg));
            }
        }
        SpannedExprKind::Ternary { condition, then_branch, else_branch } => {
            reads(condition, proven, out);
            let mut acc = proven.to_vec();
            acc.extend(proven_codes(condition));
            reads(then_branch, &acc, out);
            reads(else_branch, proven, out);
        }
        _ => {
            for child in children(expr) {
                reads(child, proven, out);
            }
        }
    }
}

/// The member whose name is under the cursor and its replaceable content.
pub struct MemberCursor {
    pub content: SourceSpan,
    quote: Option<char>,
    close: bool,
}

impl MemberCursor {
    pub fn at(text: &str, at: usize) -> Option<Self> {
        let prefix = text.get(..at)?;
        if let Some((quote, start)) = open_quote(prefix) {
            if !prefix[..start].trim_end().ends_with('[') { return None; }
            let content = start + quote.len_utf8();
            let end = closing_quote(text.get(content..)?, quote).map(|end| content + end);
            let close = end.is_none();
            return Some(Self { content: content..end.unwrap_or(at), quote: Some(quote), close });
        }
        let identifier = |ch: char| ch.is_alphanumeric() || ch == '_' || ch == '-';
        let start = prefix.char_indices().rev().find(|&(_, ch)| !identifier(ch)).map(|(at, ch)| at + ch.len_utf8())?;
        if !prefix[..start].ends_with('.') { return None; }
        let end = text[at..].find(|ch| !identifier(ch)).map_or(text.len(), |end| at + end);
        Some(Self { content: start..end, quote: None, close: false })
    }

    pub fn probe(&self, text: &str, marker: &str) -> String {
        format!("{}{}{}{}", &text[..self.content.start], marker, self.closing(), &text[self.content.end..])
    }

    pub fn closing(&self) -> String {
        match self.quote {
            Some(quote) if self.close => format!("{quote}]"),
            _ => String::new(),
        }
    }

    pub fn label(&self, parent: &str, name: &str) -> String {
        match self.quote {
            Some(quote) => format!("{parent}[{quote}{name}{quote}]"),
            None => format!("{parent}.{name}"),
        }
    }
}

fn closing_quote(text: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (at, ch) in text.char_indices() {
        if escaped { escaped = false; }
        else if ch == '\\' { escaped = true; }
        else if ch == quote { return Some(at); }
    }
    None
}

/// A readable spelling for a selected chain, retaining literal bracket keys
/// and indices while ignoring grouping whitespace.
pub fn spelling(text: &str, steps: &[Step<'_>]) -> String {
    let mut rendered = String::new();
    for step in steps {
        let as_written = &text[step.span.clone()];
        if step.access == Access::Index || as_written.starts_with(['\'', '"']) {
            rendered.push('[');
            rendered.push_str(as_written);
            rendered.push(']');
        } else {
            if !rendered.is_empty() { rendered.push('.'); }
            rendered.push_str(as_written);
        }
    }
    rendered
}

pub fn detail_proofs(steps: &[Step<'_>], proofs: &[Proof]) -> Option<Vec<ClassificationComparison>> {
    let (subject, [detail, ..]) = subject_of(steps)? else { return None };
    (detail.key() == Some("detail")).then(|| codes_for(proofs, subject))
}

/// The proofs of the `when` guards around the frontmatter entry `index`:
/// each enclosing mapping's `when`, unless the entry is that guard or lies
/// under its `else`. A guard holding a `{{ … }}` span or not parsing proves
/// nothing.
pub fn guard_codes(ast: &FrontmatterAst, index: usize) -> Vec<Proof> {
    let Some(entry) = ast.entries().get(index) else { return Vec::new() };
    let segments: Vec<&str> = entry.pointer.split('/').skip(1).collect();
    let mut codes = Vec::new();
    for depth in 1..segments.len() {
        if matches!(segments[depth], "when" | "else") {
            continue;
        }
        let parent = format!("/{}", segments[..depth].join("/"));
        let Some(guard) = ast.child_entry(&parent, "when").and_then(|guard| guard.scalar.as_deref()) else {
            continue;
        };
        if guard.contains("{{") {
            continue;
        }
        if let Ok(parsed) = crate::overlay::expressions::parse(guard) {
            codes.extend(proven_codes(&parsed));
        }
    }
    codes
}

/// Where the content of a string compared with a code starts, when `offset`
/// in `text` is inside it: after the opening quote of a string whose
/// preceding text ends in a code read (`err.code`, `err['code']`,
/// `err.cause.code`, …) and `==` or `!=`. Reads the text, so an unterminated
/// string being typed counts.
pub fn code_literal_start(text: &str, offset: usize) -> Option<usize> {
    let (_, quote) = open_quote(text.get(..offset)?)?;
    let before = text[..quote].trim_end();
    let before = before.strip_suffix("==").or_else(|| before.strip_suffix("!="))?.trim_end();
    let operand = crate::overlay::expressions::parse(&before[chain_start(before)?..]).ok()?;
    classification_subject(&operand).map(|_| quote + 1)
}

fn open_quote(text: &str) -> Option<(char, usize)> {
    let mut open: Option<(char, usize)> = None;
    let mut escaped = false;
    for (at, ch) in text.char_indices() {
        match open {
            Some(_) if escaped => escaped = false,
            Some(_) if ch == '\\' => escaped = true,
            Some((quote, _)) if ch == quote => open = None,
            Some(_) => {}
            None if matches!(ch, '\'' | '"') => open = Some((ch, at)),
            None => {}
        }
    }
    open
}

/// The classification member on the left of the literal currently being edited.
pub fn literal_field(text: &str, start: usize) -> Option<String> {
    let before = text.get(..start.checked_sub(1)?)?.trim_end();
    let before = before.strip_suffix("==").or_else(|| before.strip_suffix("!="))?.trim_end();
    let operand = crate::overlay::expressions::parse(&before[chain_start(before)?..]).ok()?;
    classification_subject(&operand).map(|(_, field)| field.to_string())
}

/// Where the member chain `text` ends with starts: the run of name
/// characters, dots, and balanced `[…]`/`(…)` groups before its end. A
/// group's opener that is not found is `None`.
fn chain_start(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = bytes.len();
    while let Some(&byte) = at.checked_sub(1).and_then(|last| bytes.get(last)) {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'.' => at -= 1,
            b']' | b')' => {
                let mut depth = 0usize;
                loop {
                    at = at.checked_sub(1)?;
                    match bytes[at] {
                        b']' | b')' => depth += 1,
                        b'[' | b'(' => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                }
            }
            _ => break,
        }
    }
    Some(at)
}

fn visit(expr: &SpannedExpr, on: &mut impl FnMut(&SpannedExpr)) {
    on(expr);
    for child in children(expr) {
        visit(child, on);
    }
}

fn children(expr: &SpannedExpr) -> Vec<&SpannedExpr> {
    match &expr.kind {
        SpannedExprKind::UnaryNot(inner) | SpannedExprKind::UnaryMinus(inner) | SpannedExprKind::Paren(inner) => {
            vec![inner]
        }
        SpannedExprKind::Binary { left, right, .. }
        | SpannedExprKind::Comparison { left, right, .. }
        | SpannedExprKind::LogicalOr { left, right } => vec![left, right],
        SpannedExprKind::Index { base, index } => vec![base, index],
        SpannedExprKind::MemberAccess { base, .. } => vec![base],
        SpannedExprKind::Ternary { condition, then_branch, else_branch } => vec![condition, then_branch, else_branch],
        SpannedExprKind::ArrayLiteral(items) => items.iter().collect(),
        SpannedExprKind::ObjectLiteral(entries) => entries.iter().map(|entry| entry.value()).collect(),
        SpannedExprKind::FunctionCall { args, .. } => args.iter().collect(),
        SpannedExprKind::CallbackCall { args, .. } => args.iter().map(|arg| arg.expression()).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> SpannedExpr {
        crate::overlay::expressions::parse(text).expect("parses")
    }

    #[test]
    fn every_host_knows_the_list_codes_and_only_a_closed_set_checks_any_code() {
        let open = KnownCodes::open();
        assert_eq!(open.iter().count(), ListErrorCode::ALL.len());
        assert!(open.checks("dm.list.requirment") && !open.checks("my.custom.code") && !open.checks("dm.listx"));
        let published = BTreeMap::from([
            ("cap.plan_limit".to_string(), vec!["scope".to_string()]),
            ("dm.list.cycle".to_string(), vec!["own".to_string()]),
        ]);
        let closed = KnownCodes::for_host(&published);
        assert!(closed.is_closed() && closed.checks("my.custom.code"));
        assert!(closed.detail("dm.list.state").is_some_and(|detail| detail.iter().any(|field| field.name == "row")));
        let cycle = closed.detail("dm.list.cycle").expect("the shared entry");
        assert!(cycle.iter().all(|field| field.name != "own" && field.kind.is_some()), "the shared catalog's entry wins");
        assert!(cycle.iter().any(|field| field.name == "trail"));
        assert!(!KnownCodes::for_host(&BTreeMap::new()).is_closed());
        let shared: Vec<&str> = KnownCodes::shared_fields().iter().map(|field| field.name.as_str()).collect();
        assert_eq!(shared, ["source", "property", "key", "reason", "row", "id", "document", "trail", "limit"]);
    }

    #[test]
    fn builtin_catalog_is_closed_and_uses_typed_template_fields() {
        let md = KnownCodes::builtin("md");
        assert!(md.is_closed());
        assert!(md.detail("interpolate/undefined-untyped").is_some());
        assert!(md.detail("dm.expression.undeclared_property").is_none());
        assert!(md.detail("agent/plan-capped").is_none());
        assert!(md.detail("list/cycle").is_some());
        let claudine = KnownCodes::builtin("claudine");
        let fields = claudine.detail("interpolate/undefined-untyped").unwrap();
        assert!(fields.iter().any(|field| field.name == "name" && field.kind.as_deref() == Some("string") && !field.optional));
        let expression = claudine.detail("expression/unknown").unwrap();
        assert!(expression.iter().any(|field| field.name == "suggestion" && field.kind.as_deref() == Some("string") && field.optional));
        let external = KnownCodes::for_host(&BTreeMap::from([("agent/plan-capped".into(), vec!["external_field".into()])]));
        assert_eq!(external.detail("agent/plan-capped").unwrap(), &[DetailField {
            name: "external_field".into(), kind: None, optional: true,
        }]);
        let external = KnownCodes::for_host(&BTreeMap::from([("type:agent".into(), vec!["external_field".into()])]));
        let proofs = proven_codes(&parsed("err.code == 'type:agent'"));
        assert_eq!(external.narrowed_detail(&codes_for(&proofs, Subject::Error)).unwrap()[0].name, "external_field");
    }

    fn states(errors: serde_json::Value) -> darkmatter::config::registration::MarkdownSequenceStates {
        serde_json::from_value(serde_json::json!({"action-keys": [], "task-option-keys": [], "errors": errors})).unwrap()
    }

    #[test]
    fn documents_without_state_errors_share_one_table_per_builtin_host() {
        let empty = states(serde_json::json!({}));
        for host in ["md", "claudine"] {
            let base = KnownCodes::builtin(host);
            assert!(Arc::ptr_eq(&base, &KnownCodes::builtin(host)), "{host}");
            assert!(Arc::ptr_eq(&base, &KnownCodes::builtin_with_states(host, None)), "{host}");
            assert!(Arc::ptr_eq(&base, &KnownCodes::builtin_with_states(host, Some(&empty))), "{host}");
        }
        assert!(!Arc::ptr_eq(&KnownCodes::builtin("md"), &KnownCodes::builtin("claudine")));
        assert!(Arc::ptr_eq(&KnownCodes::builtin("relay"), &KnownCodes::open()), "a host that is not built in has no inventory");
    }

    #[test]
    fn a_documents_state_errors_override_a_code_in_that_documents_table_only() {
        let names = |codes: &KnownCodes, code: &str| codes.detail(code)
            .map(|fields| fields.iter().map(|field| field.name.clone()).collect::<Vec<_>>());
        let types = |codes: &KnownCodes, code: &str, member: &str| codes.template_types().unwrap()
            .members(&[PathStep::Key(member)], &[("code", code)]);
        for host in ["md", "claudine"] {
            let base = KnownCodes::builtin(host);
            let code = "data/malformed";
            let untouched = format!("{:?}", base.detail(code));
            assert!(!types(&base, code, "data_location").fields.is_empty(), "{host}: the control: the template types this field");

            let first = states(serde_json::json!({
                code: {"step": {"type": "number", "optional": false}},
                "relay/first-only": {"own": {"type": "string", "optional": true}},
            }));
            let second = states(serde_json::json!({"relay/second-only": {"own": {"type": "string", "optional": true}}}));
            let first = KnownCodes::builtin_with_states(host, Some(&first));
            let second = KnownCodes::builtin_with_states(host, Some(&second));
            assert!(!Arc::ptr_eq(&first, &base) && !Arc::ptr_eq(&second, &base) && !Arc::ptr_eq(&first, &second), "{host}");

            assert_eq!(first.detail(code).unwrap(), &[DetailField { name: "step".into(), kind: Some("number".into()), optional: false }], "{host}");
            let cleared = types(&first, code, "data_location");
            assert!(cleared.fields.is_empty() && cleared.open, "{host}: an overridden code loses its template's types");
            assert_eq!(first.detail("expression/unknown"), base.detail("expression/unknown"), "{host}");
            assert_eq!(names(&first, "relay/first-only").unwrap(), ["own"], "{host}");
            assert!(first.unguarded_fields().any(|field| field.name == "step"), "{host}");

            assert_eq!(second.detail(code), base.detail(code), "{host}");
            assert_eq!(names(&second, "relay/first-only"), None, "{host}");

            let after = KnownCodes::builtin(host);
            assert!(Arc::ptr_eq(&base, &after), "{host}");
            assert_eq!(format!("{:?}", after.detail(code)), untouched, "{host}");
            assert_eq!(names(&after, "relay/first-only"), None, "{host}");
            assert_eq!(after.unguarded_fields().count(), 0, "{host}");
        }
    }

    #[test]
    fn classification_guards_intersect_reachable_detail_and_keep_cause_independent() {
        let codes = KnownCodes { codes: BTreeMap::from([
            ("agent/plan-capped".into(), vec![DetailField { name: "common".into(), kind: Some("string".to_string()), optional: false }]),
            ("agent/plan-capped/weekly".into(), vec![
                DetailField { name: "common".into(), kind: Some("string".to_string()), optional: false },
                DetailField { name: "weekly".into(), kind: Some("number".to_string()), optional: true },
            ]),
            ("agent/rate-limited".into(), vec![]),
        ]), templates: EventTypeCatalog::default(), closed: true, classified: true, state_fields: Vec::new() };
        let proofs = proven_codes(&parsed("err.type == 'agent' && err.subtype == 'plan-capped' && err.cause.code == 'agent/rate-limited'"));
        let selected = codes_for(&proofs, Subject::Error);
        assert_eq!(codes.narrowed_detail(&selected).unwrap().iter().map(|field| field.name.as_str()).collect::<Vec<_>>(), ["common"]);
        assert!(codes.narrowed_detail(&codes_for(&proofs, Subject::Cause)).unwrap().is_empty());
        let exact = proven_codes(&parsed("err.code == 'agent/plan-capped/weekly'"));
        assert!(codes.narrowed_detail(&codes_for(&exact, Subject::Error)).unwrap().iter().any(|field| field.name == "weekly"));
        assert!(codes.narrowed_detail(&[ClassificationComparison { member: "type", value: "agent".into() }]).unwrap().is_empty());
        assert!(proven_codes(&parsed("err.type != 'agent' || err.kind == 'weekly'")).is_empty());
    }

    #[test]
    fn nested_partial_guards_keep_only_common_compatible_children() {
        static REJECTED: OnceLock<SimplifiedSchema> = OnceLock::new();
        static EXCLUDED: OnceLock<SimplifiedSchema> = OnceLock::new();
        let mut types = EventTypeCatalog::default();
        types.insert("shell/not-approved/rejected".to_string(), Some(REJECTED.get_or_init(|| {
            SimplifiedSchema::try_from("$schema:\n  evidence: '{ common: string(required), limit: number(required), rules: string[] }(required)'\n").unwrap()
        })));
        types.insert("shell/not-approved/non-interactive".to_string(), Some(EXCLUDED.get_or_init(|| {
            SimplifiedSchema::try_from("$schema:\n  evidence: '{ common: string(required), limit: string(required) }(required)'\n").unwrap()
        })));
        let path = [PathStep::Key("evidence")];
        let partial = types.members(&path, &[("type", "shell"), ("subtype", "not-approved")]);
        let fields: Vec<_> = partial.fields.iter().map(|field| (field.name.as_str(), field.kind(), field.optional)).collect();
        assert_eq!(fields, [("common", "string".to_string(), false)]);
        assert!(!partial.open);
        let exact = types.members(&path, &[("code", "shell/not-approved/rejected")]);
        let fields: Vec<_> = exact.fields.iter().map(|field| (field.name.as_str(), field.kind())).collect();
        assert_eq!(fields, [("common", "string".to_string()), ("limit", "number".to_string()), ("rules", "string[]".to_string())]);
    }

    #[test]
    fn scope_projects_the_guarded_detail_from_the_host_templates() {
        use darkmatter::markdown::compose::expression::{DeclaredTypes, Polarity, TypeScope, check_expression_calls};
        let codes = KnownCodes::builtin("claudine");
        let declared = DeclaredTypes::new(None).with_host_globals(&["err"]).with_event_types(codes.template_types().unwrap());
        let scope = TypeScope::unguarded(&declared)
            .assume(&parsed("err.code == 'data/malformed' && err.detail.data_location.column != null").erase(), Polarity::True);
        let code = scope.type_of_expr(&parsed("err.code").erase()).unwrap();
        let column = scope.type_of_expr(&parsed("err.detail.data_location.column").erase()).unwrap();
        let expr = parsed("keys(err.detail.data_location.column)");
        let checks = check_expression_calls(&expr, &scope);
        assert!(checks.iter().any(|check| check.rejection_diagnostic().is_some()), "{code:?} {column:?} {checks:?}");
    }

    #[test]
    fn a_compared_string_is_a_code_on_either_side() {
        for text in ["err.code == 'a.b'", "'a.b' != err.code", "x && (err.code == 'a.b')"] {
            let found = compared_codes(&parsed(text));
            assert_eq!(found.len(), 1, "{text}");
            assert_eq!(&text[found[0].1.clone()], "a.b", "{text}");
        }
        assert!(compared_codes(&parsed("err.msg == 'a.b'")).is_empty());
        assert!(compared_codes(&parsed("err.code > 'a.b'")).is_empty());
    }

    #[test]
    fn only_equality_proves_and_only_for_what_follows() {
        assert_eq!(codes_for(&proven_codes(&parsed("(err.code == 'a') && x")), Subject::Error), [ClassificationComparison { member: "code", value: "a".into() }]);
        assert!(proven_codes(&parsed("err.code != 'a'")).is_empty());
        assert!(proven_codes(&parsed("err.code == 'a' || x")).is_empty());
        let expression = parsed("err.detail.p && err.code == 'a' && err.detail.q");
        let reads = event_reads(&expression, &[]);
        let summary: Vec<_> = reads.iter().filter(|read| detail_proofs(&read.steps, &read.proofs).is_some()).map(|read| (read.steps.last().unwrap().key().unwrap(), read.proofs.iter().map(|proof| proof.selection.value.clone()).collect::<Vec<_>>())).collect();
        assert_eq!(summary, [("p", vec![]), ("q", vec!["a".to_string()])]);
        let expression = parsed("err.code == 'a' ? err.detail.p : err.detail.q");
        let ternary = event_reads(&expression, &[]);
        assert_eq!(ternary.iter().filter(|read| detail_proofs(&read.steps, &read.proofs).is_some()).map(|read| read.proofs.len()).collect::<Vec<_>>(), [1, 0]);
    }

    #[test]
    fn a_cursor_inside_a_compared_string_is_found_while_typed() {
        let text = "err.code == 'comp";
        assert_eq!(code_literal_start(text, text.len()), Some(13));
        assert_eq!(code_literal_start("x.err.code == 'c", 16), None);
        assert_eq!(code_literal_start("err.msg == 'c", 13), None);
        assert_eq!(code_literal_start("err.code == 'a' && b", 20), None);
        for prefix in ["err.cause.code == '", "err['code'] != '", "(err)[\"cause\"].code == '", "x && err.code == \""] {
            assert_eq!(code_literal_start(prefix, prefix.len()), Some(prefix.len()), "{prefix}");
        }
        for prefix in ["err.detail == '", "err.cause.cause.code == '", "f(err).code == '", "err[k] == '"] {
            assert_eq!(code_literal_start(prefix, prefix.len()), None, "{prefix}");
        }
    }

    #[test]
    fn a_literal_bracket_key_selects_like_a_dotted_name() {
        let found = compared_codes(&parsed("err['code'] == 'a' || 'b' == (err).cause['code']"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(compared_codes(&parsed("err[k] == 'a'")).is_empty(), "a computed key selects nothing");
        let text = "err.code == 'a' ? err.detail['p'] + err['detail'].q + err.detail['a.b'] : ''";
        let expression = parsed(text);
        let reads = event_reads(&expression, &[]);
        let summary: Vec<_> = reads.iter().filter(|read| detail_proofs(&read.steps, &read.proofs).is_some()).map(|read| (read.steps.last().unwrap().key().unwrap(), &text[read.steps.last().unwrap().span.clone()], read.proofs.len())).collect();
        assert_eq!(summary, [("p", "'p'", 1), ("q", "q", 1), ("a.b", "'a.b'", 1)]);
        assert_eq!(spelling(text, &reads[3].steps), "err.detail['a.b']");
    }

    #[test]
    fn a_cause_comparison_proves_only_the_causes_code() {
        let text = "err.cause.code == 'c' && err.code == 'e' && err.cause.detail.p + err.detail.q";
        let expression = parsed(text);
        let reads = event_reads(&expression, &[]);
        let summary: Vec<_> = reads.iter().filter(|read| detail_proofs(&read.steps, &read.proofs).is_some()).map(|read| {
            let (subject, _) = subject_of(&read.steps).unwrap();
            (subject, read.steps.last().unwrap().key().unwrap(), codes_for(&read.proofs, subject).into_iter().map(|proof| proof.value).collect::<Vec<_>>())
        }).collect();
        assert_eq!(
            summary,
            [(Subject::Cause, "p", vec!["c".to_string()]), (Subject::Error, "q", vec!["e".to_string()])]
        );
        assert!(compared_codes(&parsed("err.cause.cause.code == 'a'")).is_empty(), "one level only");
    }
}
