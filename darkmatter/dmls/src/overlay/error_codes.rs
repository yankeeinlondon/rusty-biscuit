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
use darkmatter::markdown::compose::expression::{ComparisonOp, SpannedExpr, SpannedExprKind};
use darkmatter::markdown::lists::{LIST_CATEGORY, ListErrorCode};
use darkmatter::markdown::span::SourceSpan;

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
        for (code, fields) in published {
            if codes.contains_key(code) {
                continue;
            }
            let fields = builtin.then(|| template_detail(code)).flatten().unwrap_or_else(|| fields.iter()
                .map(|name| DetailField { name: name.clone(), kind: None, optional: true }).collect());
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
                    state_fields.entry(name.clone()).and_modify(|held| {
                        if held.kind != field.kind {
                            held.kind = None;
                        }
                    }).or_insert_with(|| DetailField { optional: true, ..field.clone() });
                    field
                }).collect();
                codes.insert(code.clone(), fields);
            }
        }
        Arc::new(Self { codes, closed: !published.is_empty(), classified: builtin, state_fields: state_fields.into_values().collect() })
    }

    pub(crate) fn builtin_with_states(
        host: &str,
        states: Option<&darkmatter::config::registration::MarkdownSequenceStates>,
    ) -> Arc<Self> {
        Self::from_metadata(&darkmatter::lifecycle::host_profile::builtin_error_codes(host), states, true)
    }

    /// A built-in host's closed active event surface.
    pub fn builtin(host: &str) -> Arc<Self> {
        Self::builtin_with_states(host, None)
    }

    /// The external-host fallback when no error metadata was published.
    pub fn open() -> Arc<Self> {
        static OPEN: OnceLock<Arc<KnownCodes>> = OnceLock::new();
        Arc::clone(OPEN.get_or_init(|| Arc::new(Self { codes: list_codes(), closed: false, classified: false, state_fields: Vec::new() })))
    }

    /// The detail `code` declares, when it is known.
    pub fn detail(&self, code: &str) -> Option<&[DetailField]> {
        self.codes.get(code).map(Vec::as_slice)
    }

    /// Whether code segments have the shared classification semantics.
    pub fn uses_classifications(&self) -> bool { self.classified }

    /// Common detail fields of every code reachable under all supplied guards.
    pub fn narrowed_detail(&self, selectors: &[ClassificationComparison]) -> Option<Vec<DetailField>> {
        if selectors.is_empty() || (!self.classified && selectors.iter().any(|selection| selection.member != "code")) {
            return None;
        }
        let mut reachable = self.codes.iter().filter(|(code, _)| selectors.iter().all(|selector| {
            if selector.member == "code" { return *code == &selector.value; }
            if code.parse::<darkmatter::user_events::Classification>().is_err() { return false; }
            let mut parts = code.split('/');
            let part = match selector.member { "type" => parts.next(), "subtype" => parts.nth(1), "kind" => parts.nth(2), _ => None };
            part == Some(selector.value.as_str())
        }));
        let (_, first) = reachable.next()?;
        let mut fields = first.clone();
        for (_, detail) in reachable {
            fields.retain(|field| detail.iter().any(|other| field.name == other.name && field.kind == other.kind));
            for field in &mut fields {
                field.optional |= detail.iter().find(|other| field.name == other.name).is_some_and(|other| other.optional);
            }
        }
        Some(fields)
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

fn template_detail(code: &str) -> Option<Vec<DetailField>> {
    let classification = code.parse().ok()?;
    let template = darkmatter::user_events::catalog::embedded_catalog().ok()?.select(classification)?;
    template.detail_declaration().as_object()?.keys().filter(|name| !name.starts_with('$')).map(|name| {
        let declaration = template.detail_schema().property(name)?;
        let atoms: &[simplified_schema::PropertyAtom] = match declaration.def() {
            simplified_schema::PropertyDef::Single(atom) => std::slice::from_ref(atom),
            simplified_schema::PropertyDef::Union(atoms) => atoms,
        };
        let kinds: Vec<String> = atoms.iter().map(|atom| {
            let kind = match &atom.ty {
                simplified_schema::TypeExpr::Primitive(kind) => kind.as_keyword(),
                _ => "object",
            };
            if atom.is_array { format!("{kind}[]") } else { kind.to_string() }
        }).collect();
        Some(DetailField { name: name.clone(), kind: Some(kinds.join(" | ")), optional: !declaration.is_required() })
    }).collect()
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

impl Subject {
    /// The dotted root of this subject's detail object.
    pub fn detail_root(self) -> &'static str {
        match self {
            Self::Error => "err.detail",
            Self::Cause => "err.cause.detail",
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

/// One constant step of a member chain and its span in the expression text
/// (a bracket key's span includes its quotes).
struct Step<'e> {
    name: &'e str,
    span: SourceSpan,
}

/// The constant member chain `expr` selects (`err.detail.path`,
/// `err['detail']['path']`, `(err).detail`), step by step; `None` for any
/// other node, a computed bracket key included.
fn selected(expr: &SpannedExpr) -> Option<Vec<Step<'_>>> {
    match &expr.kind {
        SpannedExprKind::Variable(name) => Some(dotted(name, expr.span.start)),
        SpannedExprKind::MemberAccess { base, name } => {
            let mut steps = selected(base)?;
            steps.extend(dotted(name, expr.span.end - name.len()));
            Some(steps)
        }
        SpannedExprKind::Index { base, index } => {
            let SpannedExprKind::StringLiteral(key) = &index.kind else { return None };
            let mut steps = selected(base)?;
            steps.push(Step { name: key, span: index.span.clone() });
            Some(steps)
        }
        SpannedExprKind::Paren(inner) => selected(inner),
        _ => None,
    }
}

/// The steps of a dotted `name` written from `start`.
fn dotted(name: &str, start: usize) -> Vec<Step<'_>> {
    let mut at = start;
    name.split('.')
        .map(|part| {
            let step = Step { name: part, span: at..at + part.len() };
            at += part.len() + 1;
            step
        })
        .collect()
}

/// The subject a chain under `err` reads, and the steps below it
/// (`err.cause.detail.path` is [`Subject::Cause`] with `detail.path`).
fn subject_of<'s, 'e>(steps: &'s [Step<'e>]) -> Option<(Subject, &'s [Step<'e>])> {
    match steps {
        [root, cause, rest @ ..] if root.name == ERROR_GLOBAL && cause.name == "cause" => Some((Subject::Cause, rest)),
        [root, rest @ ..] if root.name == ERROR_GLOBAL => Some((Subject::Error, rest)),
        _ => None,
    }
}

/// The subject whose code `expr` reads, when it reads exactly a code.
fn classification_subject(expr: &SpannedExpr) -> Option<(Subject, &str)> {
    let steps = selected(expr)?;
    match subject_of(&steps)? {
        (subject, [field]) if matches!(field.name, "code" | "type" | "subtype" | "kind") => Some((subject, field.name)),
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

/// One `err.detail.<field>` (or `err.cause.detail.<field>`) read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailRead {
    /// Whose detail is read.
    pub subject: Subject,
    /// The field name.
    pub field: String,
    /// The field's span in the expression text: its name, or a bracket key
    /// with its quotes.
    pub span: SourceSpan,
    /// The codes proven for [`subject`](Self::subject) where the read runs
    /// (`outer` plus what the expression itself proves before it); empty
    /// when none is.
    pub codes: Vec<ClassificationComparison>,
}

impl DetailRead {
    /// The read as an author would write it dotted, or with a bracket key
    /// when the field is no plain name.
    pub fn spelling(&self) -> String {
        let root = self.subject.detail_root();
        if self.field.chars().all(|ch| ch.is_alphanumeric() || ch == '_') && !self.field.is_empty() {
            format!("{root}.{}", self.field)
        } else {
            format!("{root}['{}']", self.field)
        }
    }
}

/// Every detail read in `expr`, each with the codes proven for its subject
/// where it runs; `outer` are the proofs of the enclosing guards.
pub fn detail_reads(expr: &SpannedExpr, outer: &[Proof]) -> Vec<DetailRead> {
    let mut found = Vec::new();
    reads(expr, outer, &mut found);
    found
}

fn reads(expr: &SpannedExpr, proven: &[Proof], out: &mut Vec<DetailRead>) {
    // A constant chain holds no further expression, so it is read whole.
    if let Some(steps) = selected(expr) {
        if let Some((subject, [detail, field, ..])) = subject_of(&steps)
            && detail.name == "detail"
        {
            out.push(DetailRead {
                subject,
                field: field.name.to_string(),
                span: field.span.clone(),
                codes: codes_for(proven, subject),
            });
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

/// The proofs at `offset` in `expr` (the guards around it and the conjuncts
/// before it), starting from `outer`.
pub fn codes_at(expr: &SpannedExpr, offset: usize, outer: &[Proof]) -> Vec<Proof> {
    if !(expr.span.start..=expr.span.end).contains(&offset) {
        return outer.to_vec();
    }
    match &expr.kind {
        SpannedExprKind::FunctionCall { name, args } if name == "and" => {
            let mut acc = outer.to_vec();
            for arg in args {
                if (arg.span.start..=arg.span.end).contains(&offset) {
                    return codes_at(arg, offset, &acc);
                }
                acc.extend(proven_codes(arg));
            }
            acc
        }
        SpannedExprKind::Ternary { condition, then_branch, .. }
            if (then_branch.span.start..=then_branch.span.end).contains(&offset) =>
        {
            let mut acc = outer.to_vec();
            acc.extend(proven_codes(condition));
            codes_at(then_branch, offset, &acc)
        }
        _ => children(expr)
            .into_iter()
            .find(|child| (child.span.start..=child.span.end).contains(&offset))
            .map_or_else(|| outer.to_vec(), |child| codes_at(child, offset, outer)),
    }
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
    let mut open: Option<(char, usize)> = None;
    let mut escaped = false;
    for (at, ch) in text.get(..offset)?.char_indices() {
        match open {
            Some(_) if escaped => escaped = false,
            Some(_) if ch == '\\' => escaped = true,
            Some((quote, _)) if ch == quote => open = None,
            Some(_) => {}
            None if matches!(ch, '\'' | '"') => open = Some((ch, at)),
            None => {}
        }
    }
    let (_, quote) = open?;
    let before = text[..quote].trim_end();
    let before = before.strip_suffix("==").or_else(|| before.strip_suffix("!="))?.trim_end();
    let operand = crate::overlay::expressions::parse(&before[chain_start(before)?..]).ok()?;
    classification_subject(&operand).map(|_| quote + 1)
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
        assert!(expression.iter().any(|field| field.name == "suggestions" && field.kind.as_deref() == Some("string[]")));
        let external = KnownCodes::for_host(&BTreeMap::from([("agent/plan-capped".into(), vec!["external_field".into()])]));
        assert_eq!(external.detail("agent/plan-capped").unwrap(), &[DetailField {
            name: "external_field".into(), kind: None, optional: true,
        }]);
        let external = KnownCodes::for_host(&BTreeMap::from([("type:agent".into(), vec!["external_field".into()])]));
        let proofs = proven_codes(&parsed("err.code == 'type:agent'"));
        assert_eq!(external.narrowed_detail(&codes_for(&proofs, Subject::Error)).unwrap()[0].name, "external_field");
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
        ]), closed: true, classified: true, state_fields: Vec::new() };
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
        let reads = detail_reads(&parsed("err.detail.p && err.code == 'a' && err.detail.q"), &[]);
        let summary: Vec<_> = reads.iter().map(|read| (read.field.as_str(), read.codes.iter().map(|code| code.value.clone()).collect::<Vec<_>>())).collect();
        assert_eq!(summary, [("p", vec![]), ("q", vec!["a".to_string()])]);
        let ternary = detail_reads(&parsed("err.code == 'a' ? err.detail.p : err.detail.q"), &[]);
        assert_eq!(ternary.iter().map(|read| read.codes.len()).collect::<Vec<_>>(), [1, 0]);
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
        let reads = detail_reads(&parsed(text), &[]);
        let summary: Vec<_> = reads.iter().map(|read| (read.field.as_str(), &text[read.span.clone()], read.codes.len())).collect();
        assert_eq!(summary, [("p", "'p'", 1), ("q", "q", 1), ("a.b", "'a.b'", 1)]);
        assert_eq!(reads[2].spelling(), "err.detail['a.b']");
    }

    #[test]
    fn a_cause_comparison_proves_only_the_causes_code() {
        let text = "err.cause.code == 'c' && err.code == 'e' && err.cause.detail.p + err.detail.q";
        let reads = detail_reads(&parsed(text), &[]);
        let summary: Vec<_> = reads.iter().map(|read| (read.subject, read.field.as_str(), read.codes.iter().map(|code| code.value.clone()).collect::<Vec<_>>())).collect();
        assert_eq!(
            summary,
            [(Subject::Cause, "p", vec!["c".to_string()]), (Subject::Error, "q", vec!["e".to_string()])]
        );
        assert!(compared_codes(&parsed("err.cause.cause.code == 'a'")).is_empty(), "one level only");
    }
}
