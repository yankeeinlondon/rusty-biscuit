//! Registered error codes in a lifecycle handler.
//!
//! A host's lifecycle artifact publishes the error codes it registers, each
//! with the `err.detail` fields that code declares
//! ([`StackEvent::error_codes`](crate::overlay::event_views::StackEvent::error_codes)).
//! Inside a stack of such a host, a string compared with `err.code` (`==` or
//! `!=`, either side) names a code, so it can be completed and checked
//! against the list; and a read of `err.detail.<field>` that a comparison
//! `err.code == '<code>'` proves the code of can be completed and checked
//! against that code's detail.
//!
//! `err.cause` is the next registered diagnostic below the selected one,
//! projected from the same catalog, so `err.cause.code` and
//! `err.cause.detail` follow the same rule as a second [`Subject`]: a
//! comparison proves a code only for the subject it compares, so
//! `err.code == 'x'` never narrows `err.cause.detail`, nor the reverse.
//!
//! A member is named by what it selects, not by its spelling: a literal
//! bracket key is the same step as a dotted name (`err['code']`,
//! `err.detail['path']`, `(err).code`), as the evaluator reads them. A
//! bracket key is one step even when it holds a dot (`err.detail['a.b']`
//! reads the field `a.b`), and a computed key selects nothing checkable.
//!
//! A comparison proves its code for what runs only when it holds: the
//! conjuncts after it in a `&&` chain, a ternary's `then` branch, and, for a
//! stack item's `when` guard, the item's other keys except `else` (its
//! `then:` body, or the actions beside a dictionary's `when`), at any depth.
//! Nothing else proves a code, so outside such a guard `err.detail` stays the
//! open object Darkmatter's `err` type declares. Passive: only the authored
//! text is read.

use darkmatter::lifecycle::registry::ERROR_GLOBAL;
use darkmatter::markdown::compose::expression::{ComparisonOp, SpannedExpr, SpannedExprKind};
use darkmatter::markdown::span::SourceSpan;

use crate::overlay::FrontmatterAst;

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

/// A code a guard proves for one [`Subject`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// Whose code is proven.
    pub subject: Subject,
    /// The proven code.
    pub code: String,
}

/// The codes `proofs` prove for `subject`.
pub fn codes_for(proofs: &[Proof], subject: Subject) -> Vec<String> {
    proofs.iter().filter(|proof| proof.subject == subject).map(|proof| proof.code.clone()).collect()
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
fn code_subject(expr: &SpannedExpr) -> Option<Subject> {
    let steps = selected(expr)?;
    match subject_of(&steps)? {
        (subject, [code]) if code.name == "code" => Some(subject),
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
fn compared_literal(expr: &SpannedExpr) -> Option<(ComparisonOp, Subject, &str, &SpannedExpr)> {
    let SpannedExprKind::Comparison { left, op, right } = &expr.kind else { return None };
    if !matches!(op, ComparisonOp::Equal | ComparisonOp::NotEqual) {
        return None;
    }
    if let Some(subject) = code_subject(left) {
        return literal(right).map(|text| (*op, subject, text, right.as_ref()));
    }
    let subject = code_subject(right)?;
    literal(left).map(|text| (*op, subject, text, left.as_ref()))
}

/// The codes `expr` proves when it is true: a `err.code == '<code>'` (or
/// `err.cause.code`) comparison, through parentheses and `&&` conjuncts.
pub fn proven_codes(expr: &SpannedExpr) -> Vec<Proof> {
    match &expr.kind {
        SpannedExprKind::Paren(inner) => proven_codes(inner),
        SpannedExprKind::FunctionCall { name, args } if name == "and" => args.iter().flat_map(proven_codes).collect(),
        _ => match compared_literal(expr) {
            Some((ComparisonOp::Equal, subject, code, _)) => vec![Proof { subject, code: code.to_string() }],
            _ => Vec::new(),
        },
    }
}

/// Every string compared with a code in `expr`: its text and the span of
/// its content (quotes excluded) in the expression text.
pub fn compared_codes(expr: &SpannedExpr) -> Vec<(String, SourceSpan)> {
    let mut found = Vec::new();
    visit(expr, &mut |node| {
        if let Some((_, _, code, literal)) = compared_literal(node) {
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
    pub codes: Vec<String>,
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
    code_subject(&operand).map(|_| quote + 1)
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
        assert_eq!(codes_for(&proven_codes(&parsed("(err.code == 'a') && x")), Subject::Error), ["a"]);
        assert!(proven_codes(&parsed("err.code != 'a'")).is_empty());
        assert!(proven_codes(&parsed("err.code == 'a' || x")).is_empty());
        let reads = detail_reads(&parsed("err.detail.p && err.code == 'a' && err.detail.q"), &[]);
        let summary: Vec<_> = reads.iter().map(|read| (read.field.as_str(), read.codes.clone())).collect();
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
        let summary: Vec<_> = reads.iter().map(|read| (read.subject, read.field.as_str(), read.codes.clone())).collect();
        assert_eq!(
            summary,
            [(Subject::Cause, "p", vec!["c".to_string()]), (Subject::Error, "q", vec!["e".to_string()])]
        );
        assert!(compared_codes(&parsed("err.cause.cause.code == 'a'")).is_empty(), "one level only");
    }
}
