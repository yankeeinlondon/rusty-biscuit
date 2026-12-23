//! The one frontmatter cursor-to-expression selection that completion, hover,
//! and definition share.
//!
//! The editor reads three kinds of frontmatter expression: a value its schema
//! types `expression`, a lifecycle stack's `{{ … }}` span or `when` guard,
//! and a `{{ … }}` span in any other string value. Each is matched to the
//! cursor through its scalar's projection: the exact map of a single-line
//! plain or quoted value (or a literal block's spans), else the cursor map
//! the shared multi-line decoder gives a folded or literal block and a
//! continued plain or quoted value ([`ScalarProjection::cursor_offset`]).
//! So the same read answers alike whichever field holds it and however the
//! YAML lays it out, and with several spans in one value only the one under
//! the cursor answers. A value neither map describes (a tag, a decoder
//! disagreement) selects nothing rather than a neighbor, and so does a fixed
//! `file` value's `{{NAME}}`, a biscuit-file environment reference.
//!
//! A stack's action slot (a list item, or a stack root's whole value) is
//! read whole, as the lifecycle action it may be written as
//! ([`CursorExpression::action`]); its readers tell the outer verb from the
//! operands ([`super::action_call`]).
//!
//! [`ScalarProjection::cursor_offset`]: crate::overlay::expressions::ScalarProjection::cursor_offset

use darkmatter::markdown::span::SourceSpan;

use super::file_value_hover::file_value_is_static;
use super::{DocumentContext, cursor_scalar, expression_value, scalar_typing, still_placed};
use crate::overlay::references::decoded_string;
use crate::overlay::event_views::{LifecycleHost, StackEvent, scalar_stack_expressions};
use crate::overlay::error_codes::{self, MemberCursor};
use crate::overlay::expressions;

/// The frontmatter expression under a cursor.
pub(super) struct CursorExpression {
    /// The expression text the parser sees.
    pub(super) text: String,
    /// The cursor's byte offset into [`text`](Self::text).
    pub(super) at: usize,
    /// The lifecycle event whose stack holds the expression, whose globals it
    /// may read; `None` outside every stack.
    pub(super) event: Option<StackEvent>,
    /// The authored range the expression answers for: its located `{{ … }}`
    /// span or whole value, else the whole scalar.
    pub(super) reach: SourceSpan,
    /// The authored range of the identifier typed before the cursor
    /// (`text[token..at]`), when a map locates it; a completion edits only
    /// this range.
    pub(super) typed: Option<SourceSpan>,
    /// A member under the cursor and the authored range of its name.
    pub(super) event_member: Option<(MemberCursor, SourceSpan)>,
    /// The frontmatter entry whose scalar holds the expression.
    pub(super) index: usize,
    /// Whether the expression is a stack action slot's whole scalar
    /// ([`StackExpression::action_slot`](crate::overlay::event_views::StackExpression::action_slot)):
    /// a call, a bare verb, or text being typed as one.
    pub(super) action: bool,
    /// When the cursor is inside a string compared with a member of `err`
    /// ([`compared_literal_start`](crate::overlay::error_codes::compared_literal_start)):
    /// where its content starts in [`text`](Self::text), and the authored
    /// range of the content typed before the cursor, when a map locates it.
    pub(super) code_literal: Option<(usize, Option<SourceSpan>)>,
}

impl CursorExpression {
    fn new(
        text: String,
        (at, index): (usize, usize),
        event: Option<StackEvent>,
        reach: SourceSpan,
        locate: impl Fn(std::ops::Range<usize>) -> Option<SourceSpan>,
    ) -> Self {
        let token = darkmatter::markdown::compose::expression::identifier_prefix_start(&text[..at]);
        let typed = locate(token..at);
        let code_literal = error_codes::compared_literal_start(&text, at).map(|start| (start, locate(start..at)));
        let event_member = event.as_ref().and_then(|_| MemberCursor::at(&text, at)).and_then(|member| {
            let span = locate(member.content.clone())?;
            Some((member, span))
        });
        Self { text, at, event, reach, typed, index, code_literal, event_member, action: false }
    }

    /// The identifier typed before the cursor.
    pub(super) fn token(&self) -> &str {
        let start = darkmatter::markdown::compose::expression::identifier_prefix_start(&self.text[..self.at]);
        &self.text[start..self.at]
    }
}

/// The frontmatter expression under `offset`, or `None` when the cursor is in
/// no expression, its scalar's maps cannot place it, or the frontmatter tree
/// is a last-good one that no longer places the scalar's entry.
pub(super) fn select(ctx: &DocumentContext, offset: usize) -> Option<CursorExpression> {
    let overlay = ctx.overlay?;
    let ast = overlay.ast.as_deref().filter(|ast| ast.contains_offset(offset))?;
    let index = cursor_scalar(ast, offset)?;
    let entry = &ast.entries()[index];
    if overlay.stale && !still_placed(ctx, entry) {
        return None;
    }
    let lifecycle = LifecycleHost::for_document(ctx);
    let event = lifecycle.stack_event(&ast.path_at(index));
    let typing = scalar_typing(ctx, index);
    if let Some(value) = typing.and_then(|typing| expression_value(ast, index, typing)) {
        let projection = value.projection();
        let at = projection.cursor_offset(offset)?;
        let text = value.expression().to_string();
        let reach = projection.locate(0..text.len()).unwrap_or_else(|| value.expression_span());
        return Some(CursorExpression::new(text, (at, index), event, reach, |range| projection.locate(range)));
    }
    if overlay.yaml_document.is_some() && (overlay.host.is_none() || event.is_none()) {
        return None;
    }
    // A fixed `file` value's `{{NAME}}` is a biscuit-file environment
    // reference, which no expression reads.
    if typing.is_some_and(|typing| typing.file)
        && decoded_string(entry, ctx.text).is_some_and(|value| file_value_is_static(&value))
    {
        return None;
    }
    if event.is_some() {
        return scalar_stack_expressions(&lifecycle, ctx.text, ast, index).into_iter().find_map(|expression| {
            let at = expression.cursor_offset(offset)?;
            let reach = expression.reach().clone();
            let mut site = CursorExpression::new(expression.text.clone(), (at, index), Some(expression.event.clone()), reach, |range| {
                expression.locate(range)
            });
            site.action = expression.action_slot().is_some();
            Some(site)
        });
    }
    expressions::scalar_interpolations(ctx.text, entry, index).into_iter().find_map(|interpolation| {
        let at = interpolation.cursor_offset(offset)?;
        let reach = interpolation.located_outer()?;
        Some(CursorExpression::new(interpolation.text.clone(), (at, index), None, reach, |range| interpolation.locate(range)))
    })
}
