//! What a handler's guards prove about `err`, and the members and values the
//! host's contract index ([`EventTypeCatalog`]) gives it there.
//!
//! A guard proves facts about one record: the error, its immediate cause, or
//! the record that began a cancellation (`err.detail.cause`). Only true
//! conjunctions, then branches, and enclosing `when` guards establish facts;
//! inequality and else branches do not.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use darkmatter::lifecycle::registry::ERROR_GLOBAL;
use darkmatter::markdown::compose::expression::{ComparisonOp, Expr, SpannedExpr, SpannedExprKind};
use darkmatter::markdown::lists::{LIST_CATEGORY, ListErrorCode};
use darkmatter::markdown::span::SourceSpan;
use darkmatter::user_events::inspection::{EventTypeCatalog, RecordFacts, TypedEventField, TypedEventMembers};
use simplified_schema::completion::PathStep;
use simplified_schema::{Constraint, PropertyAtom, SimplifiedSchema, SimplifiedType, TypeExpr};

use crate::overlay::FrontmatterAst;

/// The error records a document's lifecycle stacks can receive.
#[derive(Debug)]
pub struct KnownCodes {
    catalog: Cow<'static, EventTypeCatalog>,
    /// What an unguarded `err.detail` may hold, for completion.
    unguarded: Vec<TypedEventField>,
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
        static OPEN: OnceLock<Arc<KnownCodes>> = OnceLock::new();
        let build = || Self::build(Cow::Owned(EventTypeCatalog::external(published)), states);
        if published.is_empty() && states.is_none() { Arc::clone(OPEN.get_or_init(build)) } else { build() }
    }

    /// The external-host fallback when no error metadata was published.
    #[cfg(test)]
    pub fn open() -> Arc<Self> {
        Self::for_host_with_states(&BTreeMap::new(), None)
    }

    /// A built-in host's closed active event surface, shared by every document.
    /// A sequence state's own codes name findings, which a built-in host
    /// reports under a classification, so no `err` of its carries one.
    pub fn builtin(host: &str) -> Arc<Self> {
        static MD: OnceLock<Arc<KnownCodes>> = OnceLock::new();
        static CLAUDINE: OnceLock<Arc<KnownCodes>> = OnceLock::new();
        let Some(catalog) = EventTypeCatalog::builtin(host) else {
            return Self::for_host_with_states(&BTreeMap::new(), None);
        };
        Arc::clone(if host == "md" { &MD } else { &CLAUDINE }.get_or_init(|| Self::build(Cow::Borrowed(catalog), None)))
    }

    fn build(
        mut catalog: Cow<'static, EventTypeCatalog>,
        states: Option<&darkmatter::config::registration::MarkdownSequenceStates>,
    ) -> Arc<Self> {
        let mut unguarded: Vec<TypedEventField> = Vec::new();
        for (code, detail) in states.iter().flat_map(|states| &states.errors) {
            let Some(declaration) = declared_detail(detail) else { continue };
            for (name, declared) in declaration.properties() {
                let field = TypedEventField { optional: true, ..TypedEventField::from_def(name, declared.def(), declared.definitions()) };
                match unguarded.iter_mut().find(|known| known.name == field.name) {
                    Some(known) if known.kind() != field.kind() => known.arms.clear(),
                    Some(_) => {}
                    None => unguarded.push(field),
                }
            }
            catalog.to_mut().insert(code.clone(), declaration);
        }
        if !catalog.is_classified() {
            unguarded.extend(shared_fields());
        }
        Arc::new(Self { catalog, unguarded })
    }

    /// The host's contracts, for passive expression call checking.
    pub fn template_types(&self) -> &EventTypeCatalog { &self.catalog }

    /// The detail members of `code`; none when it is unknown.
    pub fn detail(&self, code: &str) -> Vec<TypedEventField> {
        let proof = Proof { record: Vec::new(), selection: ClassificationComparison { member: "code", value: code.to_string() } };
        self.record_members(&[PathStep::Key("detail")], &[proof]).fields
    }

    /// Whether the host reports `code`.
    pub fn contains(&self, code: &str) -> bool { self.catalog.contains(code) }

    /// Every known code, sorted.
    pub fn codes(&self) -> impl Iterator<Item = &str> { self.catalog.codes() }

    /// Whether the set is closed: the host published its codes.
    pub fn is_closed(&self) -> bool { self.catalog.is_closed() }

    /// Whether a compared `code` that is not known is an error: any code in
    /// a closed set, only a `dm.list` code in an open one.
    pub fn checks(&self, code: &str) -> bool {
        self.is_closed() || code.strip_prefix(LIST_CATEGORY).is_some_and(|rest| rest.starts_with('.'))
    }

    /// Members at an authored event path under `proofs`.
    pub fn members(&self, steps: &[Step<'_>], proofs: &[Proof]) -> TypedEventMembers {
        let Some((subject, below)) = subject_of(steps) else {
            return TypedEventMembers { fields: Vec::new(), open: true };
        };
        let path: Vec<_> = steps[1..].iter().map(Step::path).collect();
        let mut members = self.record_members(&path, proofs);
        // Nothing selects a contract here: offer what some record may hold.
        if members.open && members.fields.is_empty()
            && let [detail] = below
            && detail.key() == Some("detail") && codes_for(proofs, &subject).is_empty()
        {
            members.fields = self.unguarded.clone();
        }
        members
    }

    fn record_members(&self, path: &[PathStep<'_>], proofs: &[Proof]) -> TypedEventMembers {
        self.catalog.record_members(path, &|record| RecordFacts {
            selectors: proofs.iter().filter(|proof| proof.concerns(record))
                .map(|proof| (proof.selection.member, proof.selection.value.clone())).collect(),
            present: false,
        })
    }

    /// Every string the member at `steps` can hold under `proofs`, when its
    /// type lists them.
    pub fn values(&self, steps: &[Step<'_>], proofs: &[Proof]) -> Option<Vec<String>> {
        let (name, parent) = steps.split_last()?;
        let name = name.key()?;
        let field = self.members(parent, proofs).fields.into_iter().find(|field| field.name == name)?;
        let mut values = Vec::new();
        for arm in &field.arms {
            match &arm.ty {
                _ if arm.is_array => return None,
                TypeExpr::Primitive(SimplifiedType::Null) => {}
                TypeExpr::Primitive(SimplifiedType::Enum) => values.extend(enum_members(arm)?.iter().cloned()),
                TypeExpr::Primitive(SimplifiedType::Literal) => values.push(arm.literal_value()?.as_str()?.to_string()),
                _ => return None,
            }
        }
        (!values.is_empty()).then_some(values)
    }
}

fn enum_members(arm: &PropertyAtom) -> Option<&[String]> {
    arm.constraints.iter().find_map(|constraint| match constraint {
        Constraint::Members(members) => Some(members.as_slice()),
        _ => None,
    })
}

/// How a member's type reads in completion and hover; `None` when only its
/// name is known. An enum lists its members while they are few.
pub fn type_label(field: &TypedEventField) -> Option<String> {
    const LISTED: usize = 8;
    if !field.is_typed() { return None; }
    let mut labels: BTreeSet<String> = field.arms.iter().map(|arm| {
        let label = match &arm.ty {
            TypeExpr::Primitive(SimplifiedType::Number) if arm.constraints.contains(&Constraint::Integer) => "number(integer)".to_string(),
            TypeExpr::Primitive(SimplifiedType::Enum) => match enum_members(arm) {
                Some(members) if members.len() <= LISTED => format!("enum({})", members.join(", ")),
                _ => "enum".to_string(),
            },
            TypeExpr::Primitive(SimplifiedType::Literal) => arm.literal_value().map_or_else(|| "literal".to_string(), |value| format!("literal({})",
                value.as_str().map_or_else(|| value.to_string(), str::to_string))),
            TypeExpr::Primitive(kind) => kind.as_keyword().to_string(),
            _ => "object".to_string(),
        };
        if arm.is_array { format!("{label}[]") } else { label }
    }).collect();
    let null = SimplifiedType::Null.as_keyword();
    let nullable = labels.remove(null) || field.optional;
    let mut labels: Vec<String> = labels.into_iter().collect();
    if nullable { labels.push(null.to_string()); }
    Some(labels.join(" | "))
}

/// The detail a document's sequence states declare for one error code.
fn declared_detail(detail: &BTreeMap<String, darkmatter::config::registration::SequenceDetailField>) -> Option<SimplifiedSchema> {
    use darkmatter::config::registration::SequenceDetailType;
    let members: serde_json::Map<String, serde_json::Value> = detail.iter().map(|(name, field)| {
        let kind = match field.value_type {
            SequenceDetailType::String => "string",
            SequenceDetailType::Number => "number",
        };
        (name.clone(), if field.optional { kind.into() } else { format!("{kind}(required)").into() })
    }).collect();
    SimplifiedSchema::try_from(serde_json::json!({ "$schema": members }).to_string().as_str()).ok()
}

/// Every detail field some shared list code names, once each, in catalog
/// order.
fn shared_fields() -> Vec<TypedEventField> {
    let mut fields: Vec<TypedEventField> = Vec::new();
    for (name, _) in ListErrorCode::ALL.into_iter().flat_map(ListErrorCode::detail) {
        if !fields.iter().any(|known| known.name == *name) {
            fields.push(TypedEventField::untyped(name));
        }
    }
    fields
}

/// The error record a comparison or read concerns: its path below `err`,
/// such as `["cause"]`; empty for the error itself.
pub type Subject = Vec<&'static str>;

/// A classification comparison a guard proves for one record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// The record whose code is proven.
    pub record: Subject,
    /// The exact code or derived classification member proved by the guard.
    pub selection: ClassificationComparison,
}

impl Proof {
    /// A guard for the fallback call checker when there is no typed stack walk.
    pub fn guard(&self) -> Expr {
        let path: Vec<&str> = std::iter::once(ERROR_GLOBAL).chain(self.record.iter().copied()).chain([self.selection.member]).collect();
        Expr::Comparison {
            left: Box::new(Expr::Variable(path.join("."))),
            op: ComparisonOp::Equal,
            right: Box::new(Expr::StringLiteral(self.selection.value.clone())),
        }
    }

    fn concerns(&self, record: &[PathStep<'_>]) -> bool {
        self.record.len() == record.len()
            && self.record.iter().zip(record).all(|(name, step)| matches!(step, PathStep::Key(key) if key == name))
    }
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

/// The classification comparisons `proofs` establish for `record`.
pub fn codes_for(proofs: &[Proof], record: &[&str]) -> Vec<ClassificationComparison> {
    proofs.iter().filter(|proof| proof.record == record).map(|proof| proof.selection.clone()).collect()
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

/// The record `steps` read, and the steps below it. A `detail.cause` step
/// names a record only under a cancellation's code, which the index decides.
fn subject_of<'s, 'e>(steps: &'s [Step<'e>]) -> Option<(Subject, &'s [Step<'e>])> {
    let (root, mut rest) = steps.split_first()?;
    if root.key() != Some(ERROR_GLOBAL) { return None; }
    let mut record = Subject::new();
    while let [detail, cause, tail @ ..] = rest
        && detail.key() == Some("detail") && cause.key() == Some("cause")
    {
        record.extend(["detail", "cause"]);
        rest = tail;
    }
    if let [cause, tail @ ..] = rest && cause.key() == Some("cause") {
        record.push("cause");
        rest = tail;
    }
    Some((record, rest))
}

/// Whether `steps` read a record's own classification member.
pub fn is_classification(steps: &[Step<'_>]) -> bool {
    subject_of(steps).is_some_and(|(_, below)| matches!(below, [member] if matches!(member.key(), Some("code" | "type" | "subtype" | "kind"))))
}

/// The record and classification member `expr` reads, when it reads exactly
/// one.
fn classification_subject(expr: &SpannedExpr) -> Option<(Subject, &'static str)> {
    let steps = selected(expr)?;
    let (record, [field]) = subject_of(&steps)? else { return None };
    let member = ["code", "type", "subtype", "kind"].into_iter().find(|member| field.key() == Some(*member))?;
    Some((record, member))
}

/// The text of a string literal node.
fn literal(expr: &SpannedExpr) -> Option<&str> {
    match &expr.kind {
        SpannedExprKind::StringLiteral(text) => Some(text),
        _ => None,
    }
}

/// A comparison of an operand with a string literal by `==` or `!=`.
fn literal_comparison(expr: &SpannedExpr) -> Option<(ComparisonOp, &SpannedExpr, &str, &SpannedExpr)> {
    let SpannedExprKind::Comparison { left, op, right } = &expr.kind else { return None };
    if !matches!(op, ComparisonOp::Equal | ComparisonOp::NotEqual) {
        return None;
    }
    match (literal(left), literal(right)) {
        (None, Some(text)) => Some((*op, left, text, right)),
        (Some(text), None) => Some((*op, right, text, left)),
        _ => None,
    }
}

/// Exact and derived classification comparisons `expr` proves when true,
/// through parentheses and conjunctions, independently for each record.
pub fn proven_codes(expr: &SpannedExpr) -> Vec<Proof> {
    match &expr.kind {
        SpannedExprKind::Paren(inner) => proven_codes(inner),
        SpannedExprKind::FunctionCall { name, args } if name == "and" => args.iter().flat_map(proven_codes).collect(),
        _ => match literal_comparison(expr) {
            Some((ComparisonOp::Equal, operand, value, _)) => classification_subject(operand).map(|(record, member)| Proof {
                record, selection: ClassificationComparison { member, value: value.to_string() },
            }).into_iter().collect(),
            _ => Vec::new(),
        },
    }
}

/// A member of `err` compared with a string.
pub struct ComparedValue<'e> {
    pub steps: Vec<Step<'e>>,
    pub value: &'e str,
    /// The string's content in the expression text, quotes excluded.
    pub span: SourceSpan,
    pub proofs: Vec<Proof>,
}

impl<'e> ComparedValue<'e> {
    /// The member's name.
    pub fn member(&self) -> &'e str {
        self.steps.last().and_then(Step::key).unwrap_or_default()
    }

    /// Every value the member can have here: for a classification member,
    /// whatever else is proven about its record.
    pub fn known_values(&self, codes: &KnownCodes) -> Option<Vec<String>> {
        match subject_of(&self.steps) {
            Some((record, _)) if is_classification(&self.steps) => {
                let others: Vec<Proof> = self.proofs.iter().filter(|proof| proof.record != record).cloned().collect();
                codes.values(&self.steps, &others)
            }
            _ => codes.values(&self.steps, &self.proofs),
        }
    }
}

/// Every member of `err` that `expr` compares with a string.
pub fn compared_values<'e>(expr: &'e SpannedExpr, outer: &[Proof]) -> Vec<ComparedValue<'e>> {
    let mut found = Vec::new();
    walk(expr, outer, &mut |node, proofs| {
        if let Some((_, operand, value, literal)) = literal_comparison(node)
            && let Some(steps) = selected(operand)
            && steps.len() > 1 && subject_of(&steps).is_some()
        {
            let span = literal.span.start + 1..literal.span.end.saturating_sub(1).max(literal.span.start + 1);
            found.push(ComparedValue { steps, value, span, proofs: proofs.to_vec() });
        }
        true
    });
    found
}

/// The member compared with the string whose content starts at `start` in
/// `text` and is being typed at `at`, with the values it can have there.
pub fn values_at(codes: &KnownCodes, text: &str, start: usize, at: usize, outer: &[Proof]) -> Option<(String, Option<Vec<String>>)> {
    let quote = &text[start.checked_sub(1)?..start];
    let closed = format!("{}{quote}", &text[..at]);
    [text, &closed].into_iter().find_map(|text| {
        let parsed = crate::overlay::expressions::parse(text).ok()?;
        let compared = compared_values(&parsed, outer);
        let compared = compared.iter().find(|compared| compared.span.start == start)?;
        Some((compared.member().to_string(), codes.values(&compared.steps, &compared.proofs)))
    })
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
    walk(expr, outer, &mut |node, proofs| {
        let Some(steps) = selected(node) else { return true };
        if subject_of(&steps).is_some() && steps.len() > 1 {
            found.push(EventRead { steps, proofs: proofs.to_vec() });
        }
        false
    });
    found
}

/// Calls `on` for each node with the proofs in effect there; `false` skips
/// its children.
fn walk<'e>(expr: &'e SpannedExpr, proven: &[Proof], on: &mut impl FnMut(&'e SpannedExpr, &[Proof]) -> bool) {
    if !on(expr, proven) {
        return;
    }
    match &expr.kind {
        SpannedExprKind::FunctionCall { name, args } if name == "and" => {
            let mut acc = proven.to_vec();
            for arg in args {
                walk(arg, &acc, on);
                acc.extend(proven_codes(arg));
            }
        }
        SpannedExprKind::Ternary { condition, then_branch, else_branch } => {
            walk(condition, proven, on);
            let mut acc = proven.to_vec();
            acc.extend(proven_codes(condition));
            walk(then_branch, &acc, on);
            walk(else_branch, proven, on);
        }
        _ => {
            for child in children(expr) {
                walk(child, proven, on);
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
    let (record, [detail, ..]) = subject_of(steps)? else { return None };
    (detail.key() == Some("detail")).then(|| codes_for(proofs, &record))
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

/// Where the content of a string compared with a member of `err` starts, when
/// `offset` in `text` is inside it: after the opening quote of a string whose
/// preceding text ends in an event read (`err.code`, `err['code']`,
/// `err.cause.severity`, …) and `==` or `!=`. Reads the text, so an
/// unterminated string being typed counts.
pub fn compared_literal_start(text: &str, offset: usize) -> Option<usize> {
    let (_, quote) = open_quote(text.get(..offset)?)?;
    let before = text[..quote].trim_end();
    let before = before.strip_suffix("==").or_else(|| before.strip_suffix("!="))?.trim_end();
    let operand = crate::overlay::expressions::parse(&before[chain_start(before)?..]).ok()?;
    let steps = selected(&operand)?;
    (steps.len() > 1 && subject_of(&steps).is_some()).then_some(quote + 1)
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

    fn names(fields: &[TypedEventField]) -> Vec<&str> {
        fields.iter().map(|field| field.name.as_str()).collect()
    }

    /// The members at `text` under the proofs of `guard`.
    fn under(codes: &KnownCodes, guard: &str, text: &str) -> TypedEventMembers {
        let proofs = proven_codes(&parsed(guard));
        codes.members(&selected(&parsed(text)).unwrap(), &proofs)
    }

    #[test]
    fn every_host_knows_the_list_codes_and_only_a_closed_set_checks_any_code() {
        let open = KnownCodes::open();
        assert_eq!(open.codes().count(), ListErrorCode::ALL.len());
        assert!(open.checks("dm.list.requirment") && !open.checks("my.custom.code") && !open.checks("dm.listx"));
        let published = BTreeMap::from([
            ("cap.plan_limit".to_string(), vec!["scope".to_string()]),
            ("dm.list.cycle".to_string(), vec!["own".to_string()]),
        ]);
        let closed = KnownCodes::for_host(&published);
        assert!(closed.is_closed() && closed.checks("my.custom.code"));
        assert!(names(&closed.detail("dm.list.state")).contains(&"row"));
        let cycle = closed.detail("dm.list.cycle");
        assert!(names(&cycle).contains(&"trail") && !names(&cycle).contains(&"own"), "the shared catalog's entry wins");
        assert!(!KnownCodes::for_host(&BTreeMap::new()).is_closed());
        let shared = under(&open, "true", "err.detail");
        assert!(shared.open);
        assert_eq!(names(&shared.fields), ["source", "property", "key", "reason", "row", "id", "document", "trail", "limit"]);
    }

    #[test]
    fn builtin_catalog_is_closed_and_uses_typed_template_fields() {
        let md = KnownCodes::builtin("md");
        assert!(md.is_closed());
        assert!(md.contains("interpolate/undefined-untyped") && md.contains("list/cycle"));
        assert!(!md.contains("dm.expression.undeclared_property") && !md.contains("agent/plan-capped"));
        let claudine = KnownCodes::builtin("claudine");
        let label = |code: &str, name: &str| claudine.detail(code).iter().find(|field| field.name == name).and_then(type_label);
        assert_eq!(label("interpolate/undefined-untyped", "name").as_deref(), Some("string"));
        assert_eq!(label("expression/unknown", "suggestion").as_deref(), Some("string | null"));
        assert_eq!(label("shell/failed", "exit_code").as_deref(), Some("number(integer) | null"));
        let external = KnownCodes::for_host(&BTreeMap::from([("agent/plan-capped".into(), vec!["external_field".into()])]));
        let detail = external.detail("agent/plan-capped");
        assert_eq!(names(&detail), ["external_field"]);
        assert_eq!(type_label(&detail[0]), None);
        assert!(under(&external, "err.type == 'agent'", "err.detail").open, "an external code has no segments");
        let external = KnownCodes::for_host(&BTreeMap::from([("type:agent".into(), vec!["external_field".into()])]));
        assert_eq!(names(&under(&external, "err.code == 'type:agent'", "err.detail").fields), ["external_field"]);
        assert!(under(&external, "true", "err").open, "an external host may add members");
    }

    fn states(errors: serde_json::Value) -> darkmatter::config::registration::MarkdownSequenceStates {
        serde_json::from_value(serde_json::json!({"action-keys": [], "task-option-keys": [], "errors": errors})).unwrap()
    }

    #[test]
    fn a_built_in_host_has_one_table() {
        for host in ["md", "claudine"] {
            assert!(Arc::ptr_eq(&KnownCodes::builtin(host), &KnownCodes::builtin(host)), "{host}");
        }
        assert!(!Arc::ptr_eq(&KnownCodes::builtin("md"), &KnownCodes::builtin("claudine")));
        assert!(Arc::ptr_eq(&KnownCodes::builtin("relay"), &KnownCodes::open()), "a host that is not built in has no inventory");
    }

    #[test]
    fn an_external_documents_state_errors_join_that_documents_table_only() {
        let published = BTreeMap::from([("relay/down".to_string(), vec!["own".to_string()])]);
        let first = states(serde_json::json!({
            "relay/down": {"step": {"type": "number", "optional": false}},
            "relay/first-only": {"own": {"type": "string", "optional": true}},
            "relay/bare": {},
        }));
        let second = states(serde_json::json!({"relay/second-only": {"own": {"type": "string", "optional": true}}}));
        let first = KnownCodes::for_host_with_states(&published, Some(&first));
        let second = KnownCodes::for_host_with_states(&published, Some(&second));

        let step = first.detail("relay/down");
        assert_eq!(names(&step), ["step"]);
        assert_eq!(type_label(&step[0]).as_deref(), Some("number"));
        assert!(first.contains("relay/bare") && !first.contains("relay/second-only"));
        let unguarded = under(&first, "true", "err.detail").fields;
        assert!(names(&unguarded).starts_with(&["step", "own"]), "{:?}", names(&unguarded));
        assert_eq!(names(&second.detail("relay/down")), ["own"]);
        assert!(!second.contains("relay/first-only"));
    }

    #[test]
    fn classification_guards_intersect_reachable_detail_and_keep_each_record_independent() {
        let codes = KnownCodes::builtin("claudine");
        let guard = "err.type == 'data' && err.cause.code == 'shell/failed'";
        let family = under(&codes, guard, "err.detail").fields;
        let exact = under(&codes, "err.code == 'data/malformed'", "err.detail").fields;
        assert!(!exact.is_empty() && family.len() < exact.len(), "{:?} {:?}", names(&family), names(&exact));
        assert!(names(&under(&codes, guard, "err.cause.detail").fields).contains(&"exit_code"));
        assert!(!names(&family).contains(&"exit_code"));
        assert!(proven_codes(&parsed("err.type != 'agent' || err.kind == 'weekly'")).is_empty());
        let nested = "err.code == 'composition.cancelled' && err.detail.cause.code == 'shell/failed'";
        assert!(names(&under(&codes, nested, "err.detail.cause.detail").fields).contains(&"exit_code"));
        assert!(under(&codes, "err.detail.cause.code == 'shell/failed'", "err.detail.cause.detail").open, "only a cancellation holds a record there");
    }

    /// No shipped family has two codes with an equally named object of
    /// different members, so `md`, which reports no `agent` code, is given
    /// two.
    #[test]
    fn a_family_guard_offers_and_types_only_the_nested_members_every_code_declares() {
        let mut catalog = EventTypeCatalog::builtin("md").unwrap().clone();
        for (code, evidence) in [
            ("agent/exited", "{ shared: number(integer; required), first: number(required) }(required)"),
            ("agent/plan-capped", "{ shared: number(integer; required), second: string(required) }(required)"),
        ] {
            let detail = serde_json::json!({"$schema": {"evidence": evidence}}).to_string();
            catalog.insert(code.to_string(), SimplifiedSchema::try_from(detail.as_str()).unwrap());
        }
        let codes = KnownCodes::build(Cow::Owned(catalog), None);
        let members = |guard: &str| under(&codes, guard, "err.detail.evidence");
        assert_eq!(names(&members("err.code == 'agent/exited'").fields), ["first", "shared"]);
        assert_eq!(names(&members("err.type == 'agent'").fields), ["shared"]);

        use darkmatter::markdown::compose::expression::{DeclaredTypes, Polarity, TypeScope};
        let baseline = DeclaredTypes::new(None);
        let failed = crate::overlay::event_views::LifecycleHost::md().event_of_key("failed").unwrap();
        let declared = baseline.with_event_types(codes.template_types()).with_binding_view(failed.globals());
        let rejected = |guard: &str, call: &str| {
            let scope = proven_codes(&parsed(guard)).iter().fold(TypeScope::unguarded(&declared), |scope, proof| {
                scope.assume(&proof.guard(), Polarity::True)
            });
            !crate::diagnostics::call_check::call_diagnostics(&parsed(call), call, &scope, false).is_empty()
        };
        assert!(rejected("err.type == 'agent'", "keys(err.detail.evidence.shared)"));
        assert!(rejected("err.code == 'agent/exited'", "keys(err.detail.evidence.first)"));
        assert!(!rejected("err.type == 'agent'", "keys(err.detail.evidence.first)"));
    }

    #[test]
    fn a_members_values_come_from_the_records_the_host_can_report() {
        let values = |host: &str, guard: &str, text: &str| {
            let proofs = proven_codes(&parsed(guard));
            KnownCodes::builtin(host).values(&selected(&parsed(text)).unwrap(), &proofs)
        };
        assert_eq!(values("md", "true", "err.severity").unwrap(), ["error", "warn", "info", "debug"]);
        assert!(values("claudine", "true", "err.severity").unwrap().contains(&"warning".to_string()));
        assert_eq!(values("claudine", "err.code == 'composition.cancelled'", "err.severity").unwrap(), ["info", "warning", "error"]);
        assert_eq!(values("md", "true", "err.cause.app").unwrap(), ["md", "claudine", "dmls"]);
        assert!(!values("claudine", "true", "err.cause.code").unwrap().contains(&"composition.cancelled".to_string()));
        assert_eq!(values("claudine", "err.code == 'agent/plan-capped/weekly'", "err.kind").unwrap(), ["weekly"]);
        assert_eq!(values("md", "true", "err.message"), None);
        assert_eq!(values("md", "true", "err.detail.reason"), None);
        assert!(values("md", "err.code == 'expression/unknown'", "err.detail.reason").unwrap().contains(&"unknown_function".to_string()));
    }

    #[test]
    fn a_value_being_typed_is_read_under_the_proofs_before_it() {
        let codes = KnownCodes::builtin("claudine");
        for text in ["err.code == 'expression/unknown' && err.detail.reason == 'unk", "err.code == 'expression/unknown' && err.detail.reason == 'unk' && x"] {
            let at = text.find("'unk").unwrap() + 4;
            let start = compared_literal_start(text, at).unwrap();
            let (member, values) = values_at(&codes, text, start, at, &[]).unwrap();
            assert_eq!(member, "reason");
            assert!(values.unwrap().contains(&"unknown_root".to_string()), "{text}");
        }
    }

    #[test]
    fn scope_projects_the_guarded_detail_from_the_host_templates() {
        use darkmatter::markdown::compose::expression::{DeclaredTypes, Polarity, TypeScope, check_expression_calls};
        let codes = KnownCodes::builtin("claudine");
        let declared = DeclaredTypes::new(None).with_host_globals(&["err"]).with_event_types(codes.template_types());
        let scope = TypeScope::unguarded(&declared)
            .assume(&parsed("err.code == 'data/malformed' && err.detail.data_location.column != null").erase(), Polarity::True);
        let code = scope.type_of_expr(&parsed("err.code").erase()).unwrap();
        let column = scope.type_of_expr(&parsed("err.detail.data_location.column").erase()).unwrap();
        let expr = parsed("keys(err.detail.data_location.column)");
        let checks = check_expression_calls(&expr, &scope);
        assert!(checks.iter().any(|check| check.rejection_diagnostic().is_some()), "{code:?} {column:?} {checks:?}");
    }

    fn compared_codes(expr: &SpannedExpr) -> Vec<(String, SourceSpan)> {
        compared_values(expr, &[]).into_iter().filter(|compared| is_classification(&compared.steps))
            .map(|compared| (compared.value.to_string(), compared.span)).collect()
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
        assert_eq!(codes_for(&proven_codes(&parsed("(err.code == 'a') && x")), &[]), [ClassificationComparison { member: "code", value: "a".into() }]);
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
        assert_eq!(compared_literal_start(text, text.len()), Some(13));
        assert_eq!(compared_literal_start("x.err.code == 'c", 16), None);
        assert_eq!(compared_literal_start("ctx.msg == 'c", 13), None);
        assert_eq!(compared_literal_start("err.code == 'a' && b", 20), None);
        for prefix in ["err.cause.code == '", "err.detail.reason == '", "err['code'] != '", "(err)[\"cause\"].code == '", "x && err.code == \""] {
            assert_eq!(compared_literal_start(prefix, prefix.len()), Some(prefix.len()), "{prefix}");
        }
        for prefix in ["err == '", "f(err).code == '", "err[k] == '"] {
            assert_eq!(compared_literal_start(prefix, prefix.len()), None, "{prefix}");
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
            let proven = codes_for(&read.proofs, &subject).into_iter().map(|proof| proof.value).collect::<Vec<_>>();
            (subject, read.steps.last().unwrap().key().unwrap(), proven)
        }).collect();
        assert_eq!(
            summary,
            [(vec!["cause"], "p", vec!["c".to_string()]), (vec![], "q", vec!["e".to_string()])]
        );
        assert!(compared_codes(&parsed("err.cause.cause.code == 'a'")).is_empty(), "one level only");
    }
}
