//! The restricted template body program.
//!
//! A body compiles into Markdown fragments, `::block when="…"` conditions,
//! `::map` over one declared list, and `::code` excerpt placements. Nothing
//! else a document may write is admitted, and every branch is checked before
//! any condition is evaluated. Directive lines inside fenced code stay text.

use std::ops::Range;

use renderable::tree::{Document, SourceDescriptor};
use simplified_schema::expression::parse;

use super::expressions::{self, Scope, Seg, exact_index};
use super::{Slot, TemplateError, TemplateReason};
use crate::markdown::compose::directives_api::{DirectiveKind, ParsedDirective, scan_darkmatter_directives};
use crate::markdown::compose::expression::Expr;
use crate::markdown::render_tree::fold_markdown_to_document;
use crate::user_events::source::ExcerptTarget;

/// The virtual source every template body fold names.
pub(super) const FOLD_SOURCE: &str = "event-template";

/// The context an excerpt shows around its marked lines when none is written.
pub(super) const DEFAULT_CONTEXT: usize = 2;

#[derive(Debug, Clone)]
pub(super) enum Node {
    /// Markdown whose expressions are replaced by slot markers, with its
    /// fold: a chunk of prose that is exactly one fragment reuses it.
    Fragment { text: String, slots: Vec<Slot>, document: Box<Document> },
    Block { condition: Condition, children: Vec<Node> },
    /// Children render once per item of the list at `source` (a path below
    /// `err`), with the item bound to `i`.
    Map { source: String, children: Vec<Node> },
    Excerpt { target: ExcerptTarget, context: usize },
}

#[derive(Debug, Clone)]
pub(super) struct Condition {
    pub(super) expr: Expr,
    pub(super) intrinsic: bool,
}

enum Open {
    Block { condition: Condition, proven: Option<String> },
    Map { source: Vec<Seg> },
}

struct Frame {
    open: Open,
    offset: usize,
    children: Vec<Node>,
}

fn refuse(code: &str, offset: usize, reason: TemplateReason, subject: Option<String>, message: impl ToString) -> TemplateError {
    let mut error = TemplateError::typed(code, "body", reason, subject, message);
    error.offset = offset;
    error
}

/// Compile and admit `body`; offsets in errors are relative to the body.
pub(super) fn compile(body: &str, root: &Scope<'_>, reads: &mut Vec<String>) -> Result<Vec<Node>, TemplateError> {
    let directives = scan_darkmatter_directives(body);
    reject_unknown_directives(body, &directives)?;
    let mut stack: Vec<Frame> = Vec::new();
    let mut top: Vec<Node> = Vec::new();
    let mut cursor = 0;
    for directive in &directives {
        let line_start = body[..directive.span.start].rfind('\n').map_or(0, |index| index + 1);
        let line_end = body[directive.span.end..].find('\n').map_or(body.len(), |index| directive.span.end + index + 1);
        let scope = scope_for(root, &stack);
        let fragment = fragment(body, cursor..line_start, &scope, reads)?;
        cursor = line_end;
        let children = stack.last_mut().map_or(&mut top, |frame| &mut frame.children);
        children.extend(fragment);
        let keyword = directive.keyword_span.start;
        match directive.kind {
            DirectiveKind::Block => {
                let condition = block_condition(body, directive, &scope, reads)?;
                let proven = expressions::proven_cause(&condition.expr);
                stack.push(Frame { open: Open::Block { condition, proven }, offset: keyword, children: Vec::new() });
            }
            DirectiveKind::Map => {
                if stack.iter().any(|frame| matches!(frame.open, Open::Map { .. })) {
                    return Err(refuse("directive/not-allowed", keyword, TemplateReason::NestedMap, Some("::map".into()),
                        "a `::map` cannot appear inside another `::map`"));
                }
                let source = map_source(directive, &scope)?;
                reads_source(&source, reads);
                stack.push(Frame { open: Open::Map { source }, offset: keyword, children: Vec::new() });
            }
            DirectiveKind::EndBlock | DirectiveKind::EndMap => {
                let block = directive.kind == DirectiveKind::EndBlock;
                let matches = stack.last().is_some_and(|frame| matches!(frame.open, Open::Block { .. }) == block);
                if !matches {
                    return Err(refuse("directive/unopened", keyword, TemplateReason::Unopened, Some(directive.kind.keyword().into()),
                        format!("`{}` closes nothing that is open here", directive.kind.keyword())));
                }
                let frame = stack.pop().expect("checked open frame");
                let node = match frame.open {
                    Open::Block { condition, .. } => Node::Block { condition, children: frame.children },
                    Open::Map { source } => Node::Map { source: expressions::render(&source, false), children: frame.children },
                };
                stack.last_mut().map_or(&mut top, |frame| &mut frame.children).push(node);
            }
            DirectiveKind::Code => {
                let excerpt = excerpt(body, directive)?;
                stack.last_mut().map_or(&mut top, |frame| &mut frame.children).push(excerpt);
            }
            other => return Err(refuse("directive/not-allowed", keyword, TemplateReason::ForbiddenDirective, Some(other.keyword().into()),
                format!("`{}` is not admitted in event templates", other.keyword()))),
        }
    }
    if let Some(frame) = stack.last() {
        let keyword = match frame.open { Open::Block { .. } => "::block", Open::Map { .. } => "::map" };
        return Err(refuse("directive/unclosed", frame.offset, TemplateReason::Unclosed, Some(keyword.into()),
            format!("`{keyword}` is never closed")));
    }
    let scope = scope_for(root, &stack);
    top.extend(fragment(body, cursor..body.len(), &scope, reads)?);
    Ok(top)
}

/// The scope inside the open frames: the innermost map binds `i`, and every
/// enclosing condition that proves a cause code narrows `err.cause.detail`.
fn scope_for<'a>(root: &Scope<'a>, stack: &[Frame]) -> Scope<'a> {
    let mut scope = root.clone();
    for frame in stack {
        scope = match &frame.open {
            Open::Block { proven, .. } => scope.with_cause(proven.clone()),
            Open::Map { source } => {
                let mut item = source.clone();
                item.push(Seg::Index(0));
                scope.with_item(item)
            }
        };
    }
    scope
}

fn fragment(body: &str, range: Range<usize>, scope: &Scope<'_>, reads: &mut Vec<String>) -> Result<Option<Node>, TemplateError> {
    if range.is_empty() { return Ok(None); }
    let base = range.start;
    let shift = |mut error: TemplateError| { error.offset += base; error };
    let (text, slots) = expressions::prepare(&body[range], scope, false, reads).map_err(shift)?;
    let (document, _) = fold_markdown_to_document(SourceDescriptor::Virtual { name: FOLD_SOURCE.into() }, &text);
    let markers = slots.iter().map(|slot| slot.marker.as_str()).collect::<Vec<_>>();
    expressions::check_positions(&document.root, &markers).map_err(shift)?;
    Ok(Some(Node::Fragment { text, slots, document: Box::new(document) }))
}

/// A `::word` line outside code whose keyword names no directive.
fn reject_unknown_directives(body: &str, known: &[ParsedDirective]) -> Result<(), TemplateError> {
    let code = crate::markdown::compose::parse_utils::find_code_regions(body);
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let start = offset + (line.len() - trimmed.len());
        offset += line.len();
        let Some(rest) = trimmed.strip_prefix("::") else { continue };
        if !rest.starts_with(|ch: char| ch.is_ascii_alphabetic())
            || crate::markdown::compose::parse_utils::is_in_code_region(start, &code)
            || known.iter().any(|directive| directive.keyword_span.start == start) {
            continue;
        }
        let keyword = trimmed.split_whitespace().next().unwrap_or(trimmed).to_string();
        return Err(refuse("directive/unknown", start, TemplateReason::UnknownDirective, Some(keyword.clone()),
            format!("`{keyword}` is not a directive")));
    }
    Ok(())
}

fn block_condition(body: &str, directive: &ParsedDirective, scope: &Scope<'_>, reads: &mut Vec<String>) -> Result<Condition, TemplateError> {
    let keyword = directive.keyword_span.start;
    let mut condition = None;
    for option in &directive.options {
        if option.key.value != "when" {
            return Err(refuse("directive/invalid-option", option.key.span.start, TemplateReason::UnknownOption, Some(option.key.value.clone()),
                format!("`::block` takes only `when`, not `{}`", option.key.value)));
        }
        if condition.is_some() {
            return Err(refuse("directive/invalid-option", option.key.span.start, TemplateReason::DuplicateOption, Some("when".into()),
                "`::block` takes exactly one `when`"));
        }
        condition = Some(option.value.as_ref().ok_or_else(|| refuse("directive/invalid-option", option.key.span.start,
            TemplateReason::MissingCondition, Some("when".into()), "`when` needs a condition"))?);
    }
    let value = condition.ok_or_else(|| refuse("directive/invalid-option", keyword, TemplateReason::MissingCondition, Some("when".into()),
        "`::block` needs `when=\"…\"`"))?;
    let offset = value.span.start + usize::from(body[value.span.clone()].starts_with(['"', '\'']));
    let expr = parse(&value.value).map_err(|error| refuse("expression/malformed", offset, TemplateReason::InvalidExpression, None, error))?;
    expressions::admit(&expr, scope, false, reads).map_err(|mut error| { error.offset = offset; error })?;
    let intrinsic = expressions::uses_intrinsic(&expr);
    Ok(Condition { expr, intrinsic })
}

fn map_source(directive: &ParsedDirective, scope: &Scope<'_>) -> Result<Vec<Seg>, TemplateError> {
    let keyword = directive.keyword_span.start;
    if directive.callback.is_some() || !directive.options.is_empty() {
        let at = directive.callback.as_ref().map(|callback| callback.span.start)
            .or_else(|| directive.options.first().map(|option| option.key.span.start)).unwrap_or(keyword);
        return Err(refuse("directive/not-allowed", at, TemplateReason::MapCallback, Some("::map".into()),
            "a template `::map` takes only its source; write the item's wording in the body with `i`"));
    }
    let invalid = |at: usize, written: Option<String>| refuse("directive/invalid-option", at, TemplateReason::InvalidSource, written,
        "a template `::map` source is a declared list at `err.detail.…` or `err.related`");
    let source = directive.target.as_ref().ok_or_else(|| invalid(keyword, None))?;
    let at = source.span.start;
    let Ok(Expr::Variable(path)) = parse(&source.value) else { return Err(invalid(at, Some(source.value.clone()))) };
    let segs = path.split('.').skip(1).map(|key| Seg::Key(key.to_string())).collect::<Vec<_>>();
    let admitted = path == "err.related"
        || (path.starts_with("err.detail.") && expressions::is_declared_array(scope.shape(), &segs));
    if !admitted { return Err(invalid(at, Some(source.value.clone()))); }
    Ok(segs)
}

/// A map source is a container read of the list itself.
fn reads_source(source: &[Seg], reads: &mut Vec<String>) {
    let path = expressions::render(source, true);
    if let Some(rest) = path.strip_prefix("err.detail.") { reads.push(rest.to_string()); }
}

fn excerpt(body: &str, directive: &ParsedDirective) -> Result<Node, TemplateError> {
    let line = &body[directive.keyword_span.end..directive.span.end];
    let lead = line.len() - line.trim_start().len();
    let rest = line.trim_start();
    let rest_start = directive.keyword_span.end + lead;
    let invalid_target = |at: usize| refuse("directive/invalid-option", at, TemplateReason::InvalidTarget, Some("::code".into()),
        "a template `::code` target is exactly `{{ err.location }}`, `{{ err.related[N] }}`, or `{{ err.cause.location }}`");
    let Some(inner) = rest.strip_prefix("{{") else { return Err(invalid_target(rest_start)) };
    let Some(close) = inner.find("}}") else { return Err(invalid_target(rest_start)) };
    let target = match parse(inner[..close].trim()) {
        Ok(Expr::Variable(path)) if path == "err.location" => ExcerptTarget::Primary,
        Ok(Expr::Variable(path)) if path == "err.cause.location" => ExcerptTarget::Cause,
        Ok(Expr::Index { base, index }) => match (base.as_ref(), index.as_ref()) {
            (Expr::Variable(path), Expr::NumberLiteral(number)) if path == "err.related" => match exact_index(*number) {
                Some(position) => ExcerptTarget::Related(position),
                None => return Err(invalid_target(rest_start)),
            },
            _ => return Err(invalid_target(rest_start)),
        },
        _ => return Err(invalid_target(rest_start)),
    };
    let options_start = rest_start + 2 + close + 2;
    let mut context = None;
    let mut position = options_start;
    for token in body[options_start..directive.span.end].split_inclusive(char::is_whitespace) {
        let at = position;
        position += token.len();
        let token = token.trim_end();
        if token.is_empty() { continue; }
        let Some((key, value)) = token.split_once('=') else {
            return Err(refuse("directive/invalid-option", at, TemplateReason::UnknownOption, Some(token.to_string()),
                format!("`::code` takes only `context=N`, not `{token}`")));
        };
        if key != "context" {
            return Err(refuse("directive/invalid-option", at, TemplateReason::UnknownOption, Some(key.to_string()),
                format!("`::code` takes only `context=N`, not `{key}`")));
        }
        if context.is_some() {
            return Err(refuse("directive/invalid-option", at, TemplateReason::DuplicateOption, Some("context".into()),
                "`context` is written more than once"));
        }
        let parsed = (!value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())).then(|| value.parse::<usize>().ok()).flatten();
        context = Some(parsed.ok_or_else(|| refuse("directive/invalid-option", at + key.len() + 1, TemplateReason::InvalidContext,
            Some("context".into()), format!("`context` is a nonnegative whole number of lines, not `{value}`")))?);
    }
    Ok(Node::Excerpt { target, context: context.unwrap_or(DEFAULT_CONTEXT) })
}
