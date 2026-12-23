//! Completion and hover inside a lifecycle action written as one call
//! (`- set_frontmatter(spec, 'open-rulings', [])`, `finalize: info('done')`).
//!
//! The text of an action slot is split by the shared expression tokens
//! ([`region`]): the identifier the scalar starts with is the outer name,
//! which completes the lifecycle verbs the document's host runs in that
//! event, each with its positional signatures; after the opening
//! parenthesis the operands complete like any expression of that event's
//! stack. The same split reads a value no current frontmatter tree places
//! yet (an unfinished quote, a continued line) through the shared prefix
//! decoder ([`unplaced_completion`]). A whole `then:`/`else:` value, a key
//! beside `when:`, and a key outside every stack are no action slot, so
//! nothing here answers there. Passive: no action runs.

use darkmatter::markdown::compose::expression::identifier_prefix_start;
use lsp_types::{CompletionItem, CompletionItemKind, Hover};
use simplified_schema::decode_scalar_node_prefix;
use simplified_schema::expression::{Token, lex_spanned};

use super::cursor_expression::CursorExpression;
use super::{
    DocumentContext, continued_line_holder, enclosing_path, expression_candidates, item, line_prefix, mapping_separator,
    markup_hover, value_cursor,
};
use crate::overlay::event_views::{LifecycleHost, StackEvent};

/// Where a cursor is in an action slot's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Region {
    /// On the outer name, which starts at this offset of the text.
    Name(usize),
    /// After the outer call's opening parenthesis.
    Operands,
    /// Anywhere else: after a name that no parenthesis follows, or in text
    /// that does not start with a name.
    Other,
}

/// The region of `text`, an action slot's decoded text, that offset `at`
/// is in, from the tokens authored before it. A prefix that does not lex (a
/// string literal still open) is in the operands when its name and opening
/// parenthesis do.
pub(super) fn region(text: &str, at: usize) -> Region {
    let Some(prefix) = text.get(..at) else { return Region::Other };
    let tokens = match lex_spanned(prefix) {
        Ok(tokens) => tokens,
        Err(_) => {
            let Some(open) = prefix.find('(') else { return Region::Other };
            return match lex_spanned(&prefix[..=open]).as_deref() {
                Ok([name, paren, _]) if is_name(&name.value) && paren.value == Token::LParen => Region::Operands,
                _ => Region::Other,
            };
        }
    };
    match tokens.as_slice() {
        [end] if end.value == Token::Eof => Region::Name(at),
        [name, end] if is_name(&name.value) && end.value == Token::Eof && name.span.end == at => Region::Name(name.span.start),
        [name, paren, ..] if is_name(&name.value) && paren.value == Token::LParen => Region::Operands,
        _ => Region::Other,
    }
}

fn is_name(token: &Token) -> bool {
    matches!(token, Token::Variable(name) if !name.contains('.'))
}

/// The lifecycle verbs `event`'s stack takes whose names start with
/// `typed`, replacing `start..offset`: each labeled by its name, with its
/// positional signatures as the detail.
fn verb_items(
    ctx: &DocumentContext,
    host: &LifecycleHost,
    event: &StackEvent,
    typed: &str,
    (start, offset): (usize, usize),
) -> Vec<CompletionItem> {
    host.call_verbs(event)
        .into_iter()
        .filter(|verb| verb.starts_with(typed))
        .filter_map(|verb| {
            let detail = darkmatter::lifecycle::call_signatures(verb).map(|signatures| signatures.join(" | "));
            item(ctx, start, offset, verb, verb, CompletionItemKind::FUNCTION, detail)
        })
        .collect()
}

/// Completion at `site`, an action slot's expression under the cursor:
/// the verbs on the outer name, nothing where no call can be written, and
/// `None` in the operands, which complete as any stack expression.
pub(super) fn completion(ctx: &DocumentContext, site: &CursorExpression, offset: usize) -> Option<Vec<CompletionItem>> {
    match region(&site.text, site.at) {
        Region::Operands => None,
        Region::Other => Some(Vec::new()),
        Region::Name(start) => {
            let event = site.event.as_ref()?;
            let typed = &site.text[start..site.at];
            let located = site.typed.clone().filter(|span| span.end == offset && ctx.text.get(span.clone()) == Some(typed));
            let Some(located) = located else { return Some(Vec::new()) };
            Some(verb_items(ctx, &LifecycleHost::for_document(ctx), event, typed, (located.start, offset)))
        }
    }
}

/// What a hover on an action slot answers.
pub(super) enum SlotHover {
    /// The outer verb's signatures (`None` for a name no verb has).
    Verb(Option<Hover>),
    /// The operands, which hover as any expression.
    Expression,
    /// Text that is not a call (a bare verb), which keeps the schema's hover.
    Schema,
}

/// The hover at `site`, an action slot's expression under the cursor.
pub(super) fn hover(ctx: &DocumentContext, site: &CursorExpression) -> SlotHover {
    let Ok(call) = darkmatter::lifecycle::parse_call_scalar(&site.text) else {
        return SlotHover::Schema;
    };
    if !(call.name_span.start..=call.name_span.end).contains(&site.at) {
        return SlotHover::Expression;
    }
    let Some(signatures) = darkmatter::lifecycle::call_signatures(&call.verb) else {
        return SlotHover::Verb(None);
    };
    let event = site.event.as_ref().map_or_else(String::new, |event| format!(" in `{}`", event.name()));
    let lines: Vec<String> = signatures.iter().map(|signature| format!("`{signature}`")).collect();
    let markdown = format!("**`{}`** — lifecycle action{event}\n\n{}", call.verb, lines.join("\n\n"));
    SlotHover::Verb(markup_hover(ctx, site.reach.clone(), markdown))
}

/// Completion in an action slot no current frontmatter tree places, read
/// from the authored text through [`decode_scalar_node_prefix`]: a quoted
/// value whose closing quote is not typed yet, or a value continued onto the
/// cursor's line. `None` when the cursor is in no action slot's scalar.
pub(super) fn unplaced_completion(ctx: &DocumentContext, offset: usize) -> Option<Vec<CompletionItem>> {
    let (value_start, column, keys, item_slot) = slot_holder(ctx, offset)?;
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let host = LifecycleHost::for_document(ctx);
    let event = host.action_slot_of_keys(&keys, item_slot)?;
    let scalar = decode_scalar_node_prefix(ctx.text, value_start, column, offset)?;
    let text = scalar.decoded();
    let at = text.len();
    // The cursor must be the prefix's end, or no edit range can be proven.
    if scalar.raw_offset(at) != Some(offset) {
        return None;
    }
    let found = region(text, at);
    let start = match found {
        Region::Other => return Some(Vec::new()),
        Region::Name(start) => start,
        Region::Operands => identifier_prefix_start(text),
    };
    let typed = &text[start..at];
    let located = scalar.project(start..at).filter(|span| ctx.text.get(span.clone()) == Some(typed))?;
    Some(match found {
        Region::Name(_) => verb_items(ctx, &host, &event, typed, (located.start, offset)),
        _ => expression_candidates(ctx, (located.start, offset, typed), Some(&event), (text, at)),
    })
}

/// Where the scalar holding `offset` starts, the column of the collection
/// holding it, the keys above it (its own key last for a mapping value),
/// and whether it is a list item: read from the cursor's line, else from the
/// earlier line whose scalar continues onto it.
fn slot_holder(ctx: &DocumentContext, offset: usize) -> Option<(usize, usize, Vec<String>, bool)> {
    let (line_start, prefix) = line_prefix(ctx.text, offset);
    if let Some(found) = holder_on_line(ctx, offset, line_start, prefix) {
        return Some(found);
    }
    let (holder_end, _) = continued_line_holder(ctx.text, offset)?;
    let (line_start, prefix) = line_prefix(ctx.text, holder_end);
    holder_on_line(ctx, holder_end, line_start, prefix)
}

/// [`slot_holder`] for the line starting at `line_start` whose text before
/// `offset` is `prefix`.
fn holder_on_line(
    ctx: &DocumentContext,
    offset: usize,
    line_start: usize,
    prefix: &str,
) -> Option<(usize, usize, Vec<String>, bool)> {
    let trimmed = prefix.trim_start();
    let indent = prefix.len() - trimmed.len();
    if let Some(after_dash) = trimmed.strip_prefix("- ") {
        let value = after_dash.trim_start_matches([' ', '\t']);
        // An item that is a mapping (`- info: …`) holds no call, wherever
        // on its line the cursor is.
        let line_end = ctx.text[offset..].find(['\n', '\r']).map_or(ctx.text.len(), |end| offset + end);
        if mapping_separator(&ctx.text[offset - value.len()..line_end], false).is_some() {
            return None;
        }
        let keys = enclosing_path(ctx, offset, line_start, indent);
        return Some((line_start + prefix.len() - value.len(), indent, keys, true));
    }
    let (key, partial) = value_cursor(ctx, offset, line_start, trimmed)?;
    let mut keys = enclosing_path(ctx, offset, line_start, indent);
    keys.push(key);
    Some((offset - partial.len(), indent, keys, false))
}
