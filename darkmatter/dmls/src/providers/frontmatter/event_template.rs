//! Completion in a user-event template (`user-events/**/event.md`).
//!
//! A template reads facts only beneath `err` (and the item `i` inside a
//! `::map`), calls only pure built-ins and `template_value`, and writes only
//! the directives its restricted body program admits. Every candidate comes
//! from the same passive declaration the catalog prepares
//! ([`PreparedTemplate::parse_declaration`]), so the editor never offers a
//! name the template would refuse.

use darkmatter::user_events::template::{self, PreparedTemplate};
use lsp_types::{CompletionItem, CompletionItemKind, CompletionTextEdit, TextEdit};

use super::{DocumentContext, cursor_expression};
use crate::overlay::expressions;

/// Template completion at `offset`, or `None` where the template grammar
/// has nothing to say (a frontmatter key, plain prose).
pub(crate) fn completion(ctx: &DocumentContext, offset: usize) -> Option<Vec<CompletionItem>> {
    let prefix = crate::overlay::schema::user_event_template_prefix(ctx)?;
    let prepared = PreparedTemplate::parse_declaration(&prefix, ctx.text).ok();
    if offset < crate::providers::dsl::body_base(ctx.text) {
        if let Some(items) = detail_usage(ctx, offset, prepared.as_ref()) {
            return Some(items);
        }
        let site = cursor_expression::select(ctx, offset)?;
        let typed = site.typed.as_ref().filter(|typed| typed.end == offset)?;
        return Some(prepared.map_or_else(Vec::new, |prepared| expression(ctx, &prepared, typed.start, site.token(), offset, true)));
    }
    if let Some((start, partial)) = expressions::completion_partial(ctx.text, offset) {
        return Some(prepared.map_or_else(Vec::new, |prepared| expression(ctx, &prepared, start, partial, offset, true)));
    }
    let line_start = ctx.text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let line = &ctx.text[line_start..offset];
    let trimmed = line.trim_start();
    let trimmed_start = offset - trimmed.len();
    if trimmed.starts_with(':') && trimmed.chars().all(|ch| ch == ':' || ch == '-' || ch.is_ascii_alphabetic()) {
        return Some(items(ctx, trimmed_start, offset, template::DIRECTIVES.iter().copied().filter(|name| name.starts_with(trimmed)),
            CompletionItemKind::KEYWORD));
    }
    let prepared = prepared?;
    if let Some(rest) = trimmed.strip_prefix("::block") {
        // Inside the still-open quoted `when` condition.
        let condition = rest.split_once("when=").map(|(_, value)| value)?;
        let quote = condition.chars().next().filter(|ch| matches!(ch, '"' | '\''))?;
        if condition[1..].contains(quote) {
            return Some(Vec::new());
        }
        let start = darkmatter::markdown::compose::expression::identifier_prefix_start(line).max(line.len() - condition.len() + 1);
        return Some(expression(ctx, &prepared, line_start + start, &line[start..], offset, true));
    }
    if let Some(rest) = trimmed.strip_prefix("::map ") {
        let source = rest.trim_start();
        if source.contains(char::is_whitespace) {
            return Some(Vec::new());
        }
        return Some(expression(ctx, &prepared, offset - source.len(), source, offset, false));
    }
    if let Some(rest) = trimmed.strip_prefix("::code")
        && let Some((_, options)) = rest.rsplit_once("}}")
    {
        if !options.starts_with(char::is_whitespace) {
            return Some(Vec::new());
        }
        let option = options.rsplit(char::is_whitespace).next().unwrap_or("");
        if option.contains('=') {
            return Some(Vec::new());
        }
        let candidates = template::CODE_OPTIONS.iter().map(|name| format!("{name}=")).filter(|name| name.starts_with(option)).collect::<Vec<_>>();
        return Some(items(ctx, offset - option.len(), offset, candidates.iter().map(String::as_str), CompletionItemKind::PROPERTY));
    }
    None
}

/// The roots, members, and functions an expression may name where `partial`
/// (written from `start`) is typed. A `::map` source names no function.
fn expression(ctx: &DocumentContext, prepared: &PreparedTemplate, start: usize, partial: &str, offset: usize, functions: bool) -> Vec<CompletionItem> {
    if let Some((parent, typed)) = partial.rsplit_once('.') {
        let names = prepared.completion_members(ctx.text, offset, parent);
        let mut found = items(ctx, start + parent.len() + 1, offset, names.iter().map(String::as_str).filter(|name| name.starts_with(typed)),
            CompletionItemKind::FIELD);
        for item in &mut found {
            item.label = format!("{parent}.{}", item.label);
        }
        return found;
    }
    let roots = prepared.completion_roots(ctx.text, offset);
    let mut found = items(ctx, start, offset, roots.into_iter().filter(|root| root.starts_with(partial)), CompletionItemKind::VARIABLE);
    if functions {
        found.extend(items(ctx, start, offset, template::admitted_functions().into_iter().filter(|name| name.starts_with(partial)),
            CompletionItemKind::FUNCTION));
    }
    found
}

/// Keys and consumers inside the top-level `detail-usage:` mapping: the
/// declared detail leaves, and `lifecycle` or `report` after a key.
fn detail_usage(ctx: &DocumentContext, offset: usize, prepared: Option<&PreparedTemplate>) -> Option<Vec<CompletionItem>> {
    let line_start = ctx.text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let line = &ctx.text[line_start..offset];
    let trimmed = line.trim_start();
    if trimmed.len() == line.len() {
        return None;
    }
    let owner = ctx.text[..line_start].lines().rev()
        .find(|row| !row.trim().is_empty() && !row.starts_with([' ', '\t']))?;
    if owner.trim_end() != "detail-usage:" {
        return None;
    }
    if let Some((_, value)) = trimmed.split_once(':') {
        let typed = value.trim_start();
        return Some(items(ctx, offset - typed.len(), offset, template::USAGE_CONSUMERS.iter().copied().filter(|name| name.starts_with(typed)),
            CompletionItemKind::ENUM_MEMBER));
    }
    let leaves = prepared.map(PreparedTemplate::detail_leaves).unwrap_or_default();
    Some(items(ctx, offset - trimmed.len(), offset, leaves.iter().map(String::as_str).filter(|leaf| leaf.starts_with(trimmed)),
        CompletionItemKind::FIELD))
}

/// One item per name, each replacing `start..offset` with the name.
fn items<'n>(
    ctx: &DocumentContext,
    start: usize,
    offset: usize,
    names: impl Iterator<Item = &'n str>,
    kind: CompletionItemKind,
) -> Vec<CompletionItem> {
    let Some(range) = ctx.source_map.byte_range_to_lsp(start..offset) else {
        return Vec::new();
    };
    names.map(|name| CompletionItem {
        label: name.to_string(),
        kind: Some(kind),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: name.to_string() })),
        ..Default::default()
    }).collect()
}
