//! Layer-3 Darkmatter DSL provider: directives, transclusion, interpolation,
//! shell awareness, and fenced-language diagnostics.
//!
//! Registered last in the chain, so its contributions merge on top of the
//! substrate, wiki, and frontmatter providers (which never match a directive or
//! interpolation offset). Every capability is **passive**: the overlay scanners
//! ([`crate::overlay::directives`] / [`expressions`](crate::overlay::expressions)
//! / [`shell`](crate::overlay::shell)) parse but never execute, the graph answers
//! cross-document transclusion queries, and the only filesystem touches are
//! read-only existence `stat`s — for broken-path diagnostics, and for
//! [`doc_links`](crate::overlay::doc_links)'s topic-doc lookup. No process is
//! ever spawned and no socket is ever opened (spec acceptance criterion 7).

use std::path::{Path, PathBuf};

use biscuit_file::ResolutionFailure;

use darkmatter::markdown::compose::directives_api::{
    DirectiveKind, ParsedDirective, scan_shell_block_commands,
};
use darkmatter::markdown::compose::target_chain::TargetSelection;
use darkmatter::markdown::compose::directive_targets::{
    TargetNullability, analyze_directive_targets,
};
use darkmatter::markdown::compose::expression::{DeclaredTypes, ExpressionFinder, SpannedExpr, TypeScope, reserved_root_descriptors};
use darkmatter::markdown::compose::{
    FRONTMATTER_SHELL_SUFFIXES, FrontmatterShellValue, describe_suffix,
    parse_frontmatter_shell_suffixes, parse_frontmatter_shell_value_spanned,
};
use darkmatter::markdown::extract_frontmatter_block;
use darkmatter::markdown::language_grammar::LanguageGrammar;
use darkmatter::markdown::span::SourceSpan;
use darkmatter::user_events::inspection::EventTypeCatalog;
use darkmatter::user_events::interpolation::{UndefinedValue, ValueSite};
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionTextEdit, Diagnostic, DiagnosticRelatedInformation,
    DiagnosticSeverity, DocumentLink, Documentation, FoldingRange, Hover, HoverContents, Location,
    MarkupContent, MarkupKind, NumberOrString, Range, TextEdit,
};

use super::DocumentContext;
use super::collections as collections_provider;
use super::frontmatter;
use super::location::line_range;
use super::option_argument;
use super::type_definition_argument::{self, Site};
use crate::diagnostics::call_check;
use crate::diagnostics::codes::{code, source};
use crate::context::{ReferenceTarget, resolution_failure_data};
use crate::overlay::shell::PolicyVerdict;
use crate::overlay::{collections, directives, doc_links, expressions, shell};
use crate::workspace::file_path_to_uri;

// ── Completion ──────────────────────────────────────────────────────────────

/// Directive-name, directive-option, and interpolation completions.
pub fn completion(ctx: &DocumentContext, offset: usize) -> Vec<CompletionItem> {
    if crate::overlay::schema::user_event_template_prefix(ctx).is_some() {
        if offset < body_base(ctx.text) { return Vec::new(); }
        return frontmatter::user_event_template_completion(ctx, offset).unwrap_or_default();
    }
    // A type-definition string argument completes as a type definition; in
    // frontmatter the frontmatter provider offers those items.
    if let Some(items) = type_definition_argument::completion(ctx, offset, Site::Body) {
        return items;
    }
    if type_definition_argument::claims(ctx, offset, Site::Frontmatter) {
        return Vec::new();
    }
    // A declared-shape object argument completes its keys and enumerated
    // values; in frontmatter the frontmatter provider offers those items.
    if let Some(items) = option_argument::completion(ctx, offset, Site::Body) {
        return items;
    }
    if option_argument::claims(ctx, offset, Site::Frontmatter) {
        return Vec::new();
    }
    let line_start = ctx.text[..offset].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let prefix = &ctx.text[line_start..offset];

    if let Some(partial) = directives::name_partial(prefix) {
        return directive_name_completions(ctx, offset, partial);
    }
    if let Some(items) = shell_suffix_completions(ctx, offset) {
        return items;
    }
    if let Some(items) = collections_provider::completion(ctx, offset, prefix) {
        return items;
    }
    // A frontmatter expression is the frontmatter provider's to complete, so
    // one cursor is never answered twice.
    if let Some((token_start, partial)) = expressions::completion_partial(ctx.text, offset) {
        if offset < body_base(ctx.text) {
            return Vec::new();
        }
        return interpolation_completions(ctx, token_start, offset, partial);
    }
    if let Some(items) = directive_option_completions(ctx, offset, prefix) {
        return items;
    }
    Vec::new()
}

/// Suffix completions after a frontmatter `$( … )` value's closing
/// parenthesis: every suffix the value can still take, filtered by the `::…`
/// partial under the cursor. A suffix already present is not offered again,
/// and neither is a second result suffix.
fn shell_suffix_completions(ctx: &DocumentContext, offset: usize) -> Option<Vec<CompletionItem>> {
    let (value_span, parsed) = frontmatter_shell_at(ctx, offset)?;
    let tail_start = value_span.start + parsed.close_span.end;
    if offset < tail_start {
        return None;
    }
    let tail = ctx.text.get(tail_start..offset)?;
    let partial_start = tail.rfind("::").unwrap_or(tail.len());
    let partial = &tail[partial_start..];
    let present: Vec<_> = parsed
        .suffixes
        .iter()
        .filter(|suffix| value_span.start + suffix.span.end <= tail_start + partial_start)
        .map(|suffix| describe_suffix(&suffix.value).label)
        .collect();
    let has_result = present.iter().any(|label| is_result_suffix(label));
    let start = tail_start + partial_start;
    Some(
        FRONTMATTER_SHELL_SUFFIXES
            .iter()
            .filter(|suffix| suffix.insert_text.starts_with(partial))
            .filter(|suffix| !present.contains(&suffix.label))
            .filter(|suffix| !(has_result && is_result_suffix(suffix.label)))
            .filter_map(|suffix| {
                text_edit_item(
                    ctx,
                    start,
                    offset,
                    CompletionCandidate {
                        label: suffix.label.to_string(),
                        new_text: suffix.insert_text.to_string(),
                        kind: CompletionItemKind::KEYWORD,
                        detail: Some(suffix.summary.to_string()),
                        documentation: None,
                    },
                )
            })
            .collect(),
    )
}

fn is_result_suffix(label: &str) -> bool {
    FRONTMATTER_SHELL_SUFFIXES[..3]
        .iter()
        .any(|suffix| suffix.label == label)
}

/// `::keyword` completions filtered by the partial typed after `::`.
fn directive_name_completions(ctx: &DocumentContext, offset: usize, partial: &str) -> Vec<CompletionItem> {
    let start = offset - partial.len() - 2; // include the leading `::`
    directives::DIRECTIVE_CATALOG
        .iter()
        .filter(|info| info.keyword[2..].starts_with(partial))
        .filter_map(|info| {
            text_edit_item(
                ctx,
                start,
                offset,
                CompletionCandidate {
                    label: info.keyword.to_string(),
                    new_text: info.keyword.to_string(),
                    kind: CompletionItemKind::KEYWORD,
                    detail: Some(info.summary.to_string()),
                    documentation: None,
                },
            )
        })
        .collect()
}

/// Option-key and option-value completions on a directive line.
fn directive_option_completions(
    ctx: &DocumentContext,
    offset: usize,
    prefix: &str,
) -> Option<Vec<CompletionItem>> {
    let directive = directives::directive_at(ctx.text, offset)?;
    // Only offer options once the cursor is past the keyword (and its target).
    if offset <= directive.keyword_span.end {
        return None;
    }
    let (token_start, token) = word_under_cursor(prefix, offset);
    match token.split_once('=') {
        Some((key, value_partial)) => {
            let values = directives::option_values(key)?;
            let value_start = offset - value_partial.len();
            Some(
                values
                    .iter()
                    .filter(|value| value.starts_with(value_partial))
                    .filter_map(|value| {
                        text_edit_item(
                            ctx,
                            value_start,
                            offset,
                            CompletionCandidate {
                                label: value.to_string(),
                                new_text: value.to_string(),
                                kind: CompletionItemKind::VALUE,
                                detail: None,
                                documentation: None,
                            },
                        )
                    })
                    .collect(),
            )
        }
        None => {
            let keys = directives::option_keys(directive.kind);
            if keys.is_empty() {
                return None;
            }
            Some(
                keys.iter()
                    .filter(|key| key.starts_with(token))
                    .filter_map(|key| {
                        text_edit_item(
                            ctx,
                            token_start,
                            offset,
                            CompletionCandidate {
                                label: key.to_string(),
                                new_text: format!("{key}="),
                                kind: CompletionItemKind::PROPERTY,
                                detail: None,
                                documentation: None,
                            },
                        )
                    })
                    .collect(),
            )
        }
    }
}

/// Frontmatter-key, `ctx.*`, and expression-function completions inside `{{ }}`.
fn interpolation_completions(
    ctx: &DocumentContext,
    token_start: usize,
    offset: usize,
    partial: &str,
) -> Vec<CompletionItem> {
    let frontmatter_keys = frontmatter::expression_property_keys(ctx);
    let view = ctx.host_view();
    let mut host = host_function_candidates(partial, &view);
    host.extend(expressions::host_global_candidates(partial, &HostCatalogs(view.presentation())));
    host.extend(frontmatter::sequence_member_candidates(ctx, partial));
    // Callback locals extend the enclosing directive scope only at this cursor.
    let start = expressions::expression_body_start(ctx.text, offset).unwrap_or(token_start);
    let expression = &ctx.text[start..offset];
    let candidates = with_site_scopes(ctx, Some(token_start), |_, site, presented| {
        let scope = expressions::cursor_scope(expression, offset - start, site);
        let presented = presented.map(|(_, presented)| expressions::cursor_scope(expression, offset - start, presented));
        expressions::scoped_completion_candidates(partial, &frontmatter_keys, host, &scope, presented.as_ref())
    });
    let prioritize = candidates.iter().any(|candidate| candidate.kind == expressions::ExprCompletionKind::LocalBinding);
    let mut items: Vec<_> = lower_candidates(candidates)
        .into_iter()
        .filter_map(|candidate| text_edit_item(ctx, token_start, offset, candidate))
        .collect();
    if prioritize { retain_completion_order(&mut items); }
    items
}

/// The selected view's host functions matching `partial`, each offered once
/// under its canonical name. A canonical name or alias matches by prefix
/// without regard to case, as dispatch resolves a host name; an `md`
/// document, or one whose host is refused or unselected, has none.
pub(crate) fn host_function_candidates(partial: &str, view: &crate::overlay::hosts::HostView) -> Vec<expressions::ExprCompletion> {
    let partial = partial.to_ascii_lowercase();
    let mut items = Vec::new();
    for set in view.functions() {
        for canonical in set.function_names() {
            let aliases = set.aliases(canonical).unwrap_or_default();
            let matches = std::iter::once(canonical)
                .chain(aliases.iter().map(String::as_str))
                .any(|name| name.to_ascii_lowercase().starts_with(&partial));
            if matches {
                items.push(expressions::ExprCompletion {
                    label: canonical.to_string(),
                    insert_text: canonical.to_string(),
                    kind: expressions::ExprCompletionKind::Function,
                    detail: Some("host function".to_string()),
                    documentation: None,
                });
            }
        }
    }
    items
}

/// Preserve lexical proximity when a client otherwise sorts by label.
pub(super) fn retain_completion_order(items: &mut [CompletionItem]) {
    for (index, item) in items.iter_mut().enumerate() {
        item.sort_text = Some(format!("{index:08}"));
    }
}

/// One completion candidate before LSP lowering. Pure data so the D3/D4 field
/// mapping is unit-testable without a [`DocumentContext`].
pub(super) struct CompletionCandidate {
    /// The completion label — the untyped `signature` for functions.
    pub(super) label: String,
    /// The eagerly inserted text — the bare name for functions (no snippet,
    /// no synthesized parentheses), the fully qualified `ctx.<name>` for
    /// context variables.
    pub(super) new_text: String,
    pub(super) kind: CompletionItemKind,
    /// D3/D4: the rendered `display_type` (`ctx.*`) or `typed_signature()`
    /// (functions).
    pub(super) detail: Option<String>,
    /// D3/D4: the catalog description, lowered to eager Markdown.
    pub(super) documentation: Option<String>,
}

/// Candidates matching `partial` (prefix-based, case-sensitive): top-level
/// frontmatter keys, fully qualified `ctx.*` variables, and expression
/// functions. Lowers the shared [`expressions::completion_candidates`] neutral
/// model — the single authority shared with the Expression-typed frontmatter
/// value surface — onto this provider's LSP candidate shape.
#[cfg(test)]
fn interpolation_candidates(
    partial: &str,
    frontmatter_keys: &[String],
) -> Vec<CompletionCandidate> {
    lower_candidates(expressions::completion_candidates(partial, frontmatter_keys))
}

/// The host global catalogs of the document's selected host view
/// ([`DocumentContext::host_view`]); none for an `md` document.
pub(crate) fn host_catalogs(ctx: &DocumentContext) -> HostCatalogs {
    HostCatalogs(ctx.host_view())
}

/// [`host_catalogs`] as completion text presents them: the selected view's
/// compatibility projection ([`HostView::presentation`](crate::overlay::hosts::HostView::presentation)),
/// where a member typed by a named type used once shows its inline shape.
/// Diagnostics and typing read [`host_catalogs`].
pub(crate) fn presented_host_catalogs(ctx: &DocumentContext) -> HostCatalogs {
    HostCatalogs(ctx.host_view().presentation())
}

/// The selected view's host global catalogs, borrowed as a slice.
pub(crate) struct HostCatalogs(std::sync::Arc<crate::overlay::hosts::HostView>);

impl std::ops::Deref for HostCatalogs {
    type Target = [darkmatter::markdown::schemas::catalog::GlobalCatalog];

    fn deref(&self) -> &Self::Target {
        self.0.catalogs()
    }
}

/// Makes the document's host functions (its selected view's) visible to
/// Darkmatter's analysis on this thread while the guards live, so its call
/// checks type, narrow, and report host calls. Each set has no handler;
/// nothing is ever invoked. An earlier set wins a name.
pub(crate) fn enter_host_functions(
    ctx: &DocumentContext,
) -> Vec<darkmatter::markdown::compose::expression::HostFunctionScope> {
    enter_view_functions(&ctx.host_view())
}

fn enter_view_functions(
    view: &crate::overlay::hosts::HostView,
) -> Vec<darkmatter::markdown::compose::expression::HostFunctionScope> {
    view.functions().iter().rev().map(|functions| functions.enter()).collect()
}

pub(super) fn lower_candidates(candidates: impl IntoIterator<Item = expressions::ExprCompletion>) -> Vec<CompletionCandidate> {
    candidates
        .into_iter()
        .map(|candidate| CompletionCandidate {
            label: candidate.label,
            new_text: candidate.insert_text,
            kind: match candidate.kind {
                expressions::ExprCompletionKind::FrontmatterKey => CompletionItemKind::FIELD,
                expressions::ExprCompletionKind::ContextVariable => CompletionItemKind::VARIABLE,
                expressions::ExprCompletionKind::ReservedRoot => CompletionItemKind::MODULE,
                expressions::ExprCompletionKind::Function => CompletionItemKind::FUNCTION,
                expressions::ExprCompletionKind::LocalBinding => CompletionItemKind::VARIABLE,
            },
            detail: candidate.detail,
            documentation: candidate.documentation,
        })
        .collect()
}

// ── Hover ─────────────────────────────────────────────────────────────────

/// Hover for a directive, interpolation, frontmatter `$()` value, or
/// interpolation literal.
pub fn hover(ctx: &DocumentContext, offset: usize) -> Option<Hover> {
    if let Some(hover) = type_definition_argument::hover(ctx, offset, Site::Body) {
        return Some(hover);
    }
    // A collection opener's source and callbacks are typed by the library's
    // region scopes; its keyword falls through to the catalog hover.
    if let Some(hover) = collections_provider::hover(ctx, offset) {
        return Some(frontmatter::with_slot_marker(ctx, hover));
    }
    if let Some(hover) = directive_hover(ctx, offset) {
        return Some(hover);
    }
    if let Some(hover) = shell_block_hover(ctx, offset) {
        return Some(hover);
    }
    if let Some(hover) = literal_hover(ctx, offset) {
        return Some(hover);
    }
    if let Some(hover) = interpolation_hover(ctx, offset) {
        return Some(frontmatter::with_slot_marker(ctx, hover));
    }
    frontmatter_shell_hover(ctx, offset)
}

/// Hover on a `::file` / `::url` `interpolate=` option. The `false` sentence
/// is the author's ruled wording; keep it verbatim.
const INTERPOLATE_OPTION_HOVER: &str = "**`interpolate`** — whether the included file's prose is interpolated.\n\n\
`interpolate=false`: interpolation in this file will not be interpolated but instead kept as literal text. \
Its frontmatter, directive targets, option values, `when=` conditions, and `::shell` commands still evaluate.\n\n\
Omitted or `null` means `true`. Every file this inclusion brings in inherits `false`; \
a nested `interpolate=true` cannot re-enable it and adds no warning.";

/// Hover describing a directive's semantics and (for a file target) its
/// resolved target; for `::shell`, the parsed command and policy verdict, and
/// the local type of a `{{ }}` hole under the cursor that a guard narrows.
fn directive_hover(ctx: &DocumentContext, offset: usize) -> Option<Hover> {
    let directive = directives::directive_at(ctx.text, offset)?;
    if let Some(option) = directives::interpolate_option_at(&directive, offset) {
        let end = option.value.as_ref().map_or(option.key.span.end, |value| value.span.end);
        return Some(markup_hover(ctx, option.key.span.start..end, INTERPOLATE_OPTION_HOVER.to_string()));
    }
    let info = directives::info_for(directive.kind)?;
    let mut lines = vec![format!("**`{}`** — {}", info.keyword, info.summary)];

    // No resolution (no context, a remote or malformed target): nothing is
    // shown, and the document already carries any context-failure diagnostic.
    match resolve_directive_target(ctx, &directive) {
        Some(DirectiveTarget::Found { path, .. }) => {
            lines.push(format!("\n→ `{}`", path.display()));
        }
        Some(DirectiveTarget::Suppressed) => {
            lines.push("\nNo alternative exists; the chain ends in `false`, so this directive renders nothing.".to_string());
        }
        Some(DirectiveTarget::Missing { alternatives, .. }) => match alternatives.as_slice() {
            [path] => lines.push(format!("\n⚠️ target `{path}` was not found")),
            _ => lines.push(format!("\n⚠️ no file matches any of {}", code_list(&alternatives))),
        },
        None => {}
    }

    if directive.kind == DirectiveKind::Shell
        && let Some(command) = &directive.target
    {
        lines.push(shell_verdict_markdown(shell::parse_directive_command(&command.value), Some(command.span.start), ctx));
        if let Some(line) = shell_hole_type_line(ctx, offset) {
            lines.push(format!("\n{line}"));
            // The hole's type is read from the document's schema.
            return Some(frontmatter::with_slot_marker(
                ctx,
                markup_hover(ctx, directive.span.clone(), lines.join("\n")),
            ));
        }
    }

    Some(markup_hover(ctx, directive.span.clone(), lines.join("\n")))
}

/// Hover on a `{{ … }}` expression: its parsed form plus, in precedence order,
/// the catalog block for the function call under the cursor (D5), the shared
/// `ctx.*` catalog block with the compose-time note (D2), a frontmatter static
/// value, or a bare function-name description; then the identifier's local
/// type when an enclosing guard narrows it.
fn interpolation_hover(ctx: &DocumentContext, offset: usize) -> Option<Hover> {
    let body_base = body_base(ctx.text);
    let interpolation = expressions::interpolation_at(ctx.text, body_base, offset)?;
    let expr_offset = offset.saturating_sub(interpolation.inner.start);
    let host = host_catalogs(ctx);
    let value = with_site_scope(ctx, Some(interpolation.inner.start), |site| {
        expressions::hover_markdown(
            &interpolation.text,
            expr_offset,
            site,
            |name| frontmatter_scalar(ctx, name),
            |name| expressions::host_global_hover(name, &host).or_else(|| schema_property_hover(ctx, name)),
        )
    });
    Some(markup_hover(ctx, interpolation.outer.clone(), value))
}

/// Runs `analyze` with the type scope of a site in this document: the
/// declared layer of every layer of its effective schema
/// (`DeclaredTypes::for_schema`), static frontmatter, and the slot worker's
/// current observed property values, narrowed, for a body `offset`, by every `::block when`
/// and `::map` / `::filter` region enclosing it ([`collections::scopes`], the
/// library's `BodyScopes`). These are the inputs composition and
/// `analyze_directive_targets` build the same site's scope from. A
/// frontmatter site (`None`) is unguarded: a lifecycle or task `when` is not
/// applied to the actions it selects (see `docs/hover.md`).
pub(crate) fn with_site_scope<R>(
    ctx: &DocumentContext,
    offset: Option<usize>,
    analyze: impl FnOnce(&TypeScope<'_>) -> R,
) -> R {
    if let Some(prefix) = crate::overlay::schema::user_event_template_prefix(ctx)
        && let Ok(prepared) = darkmatter::user_events::template::PreparedTemplate::parse_declaration(&prefix, ctx.text)
    {
        let root = prepared.expression_root();
        let declared = DeclaredTypes::new(Some(&root));
        // Claudine reports every active code, so its index types any cause.
        let declared = EventTypeCatalog::builtin("claudine").map_or(declared, |catalog| declared.with_template_causes(catalog));
        let unguarded = TypeScope::unguarded(&declared);
        return analyze(&match offset {
            Some(offset) => collections::scopes(ctx.text).scope_at(unguarded, offset),
            None => unguarded,
        });
    }
    let empty_frontmatter = serde_json::Value::Object(serde_json::Map::new());
    let bundle = ctx.overlay.and_then(|overlay| overlay.bundle());
    let static_frontmatter = bundle
        .map(|bundle| &bundle.frontmatter_json)
        .unwrap_or(&empty_frontmatter);
    let declared = DeclaredTypes::for_schema(bundle.map(|bundle| &bundle.effective))
        .with_static_frontmatter(static_frontmatter);
    let declared = crate::diagnostics::call_check::with_host_catalog(declared, ctx);
    // A current observation of an eligible property types references to it
    // by its value; diagnostics keep the declared types, so no member
    // finding rests on which optional fields the data happens to hold.
    let declared = match ctx.overlay.and_then(|overlay| overlay.properties.as_deref()) {
        Some(view) => declared.with_observed(&view.shapes).with_observed_calls(&view.calls).with_list_facts(&view.list_facts),
        None => declared,
    };
    let unguarded = TypeScope::unguarded(&declared);
    let site = match offset {
        Some(offset) => collections::scopes(ctx.text).scope_at(unguarded, offset),
        None => unguarded,
    };
    analyze(&site)
}

/// [`with_site_scope`] for completion: `analyze` gets the site's scope,
/// which decides the labels offered, and the same site over the overlay's
/// compatibility projection ([`DocumentOverlay::presentation`]), when it has
/// one, which the candidates' type details are formatted from, as hover is.
///
/// [`DocumentOverlay::presentation`]: crate::overlay::DocumentOverlay::presentation
pub(crate) fn with_site_scopes<R>(
    ctx: &DocumentContext,
    offset: Option<usize>,
    analyze: impl FnOnce(&DocumentContext, &TypeScope<'_>, Option<(&DocumentContext, &TypeScope<'_>)>) -> R,
) -> R {
    let presentation = ctx.overlay.and_then(crate::overlay::DocumentOverlay::presentation);
    let projected = presentation
        .as_ref()
        .map(|overlay| DocumentContext {
            events: None,
            overlay: Some(overlay),
            host: ctx.host.as_ref().map(crate::overlay::hosts::HostView::presentation),
            ..*ctx
        });
    with_site_scope(ctx, offset, |site| match &projected {
        Some(projected) => with_site_scope(projected, offset, |presented| analyze(ctx, site, Some((projected, presented)))),
        None => analyze(ctx, site, None),
    })
}

/// The local-type line for a `{{ … }}` hole under `offset` inside a shell
/// command, so a `::shell` or `::shell-block` hover shows what the expression
/// hover would.
fn shell_hole_type_line(ctx: &DocumentContext, offset: usize) -> Option<String> {
    let interpolation = expressions::interpolation_at(ctx.text, body_base(ctx.text), offset)?;
    let expr = expressions::parse(&interpolation.text).ok()?;
    let node = expressions::expression_at(&expr, offset.saturating_sub(interpolation.inner.start))?;
    with_site_scope(ctx, Some(interpolation.inner.start), |site| {
        expressions::local_type_line(&expr, node, site)
    })
}

/// Hover on a `{{{ … }}}` interpolation literal: identifies the span and shows
/// the composed output (`{{ content }}`) with a note that the content is inert.
fn literal_hover(ctx: &DocumentContext, offset: usize) -> Option<Hover> {
    let body_base = body_base(ctx.text);
    let literal = expressions::literal_at(ctx.text, body_base, offset)?;
    Some(markup_hover(
        ctx,
        literal.outer.clone(),
        literal_hover_markdown(&literal.content),
    ))
}

/// Pure Markdown body for a literal hover.
fn literal_hover_markdown(content: &str) -> String {
    let mut composed = String::new();
    composed.push_str("{{");
    composed.push_str(content);
    composed.push_str("}}");
    let longest_backtick_run = composed
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest_backtick_run.saturating_add(1).max(1));
    let rendered = if composed.contains('\n') || composed.contains('\r') {
        let fence = if fence.len() < 3 {
            "```".to_string()
        } else {
            fence
        };
        format!("{fence}\n{composed}\n{fence}")
    } else {
        format!("{fence}{composed}{fence}")
    };
    format!(
        "**Interpolation literal**\n\n{rendered}\n\nThe content is rendered as literal `{{{{ … }}}}` text and is not interpolated."
    )
}

/// The Markdown body of an unguarded, untyped interpolation hover through the
/// shared [`expressions::hover_markdown`] authority, for the formatting tests.
#[cfg(test)]
fn interpolation_hover_markdown(
    expression: &str,
    expr_offset: usize,
    frontmatter_scalar: impl Fn(&str) -> Option<String>,
    schema_property: impl Fn(&str) -> Option<String>,
) -> String {
    let declared = DeclaredTypes::new(None);
    expressions::hover_markdown(
        expression,
        expr_offset,
        &TypeScope::unguarded(&declared),
        frontmatter_scalar,
        schema_property,
    )
}

/// The effective-schema hover details for a bare interpolation identifier that
/// names a declared top-level property (set or unset). Reuses the frontmatter
/// provider's renderer, but without its `**`key`**` heading: the interpolation
/// hover already shows the identifier in its `**Expression**` header, so the
/// heading-less details avoid repeating the property name.
pub(super) fn schema_property_hover(ctx: &DocumentContext, name: &str) -> Option<String> {
    let shape = frontmatter::known_shape(ctx);
    let definitions = frontmatter::definitions(ctx);
    let def = frontmatter::def_at_path(shape, &[crate::overlay::FmPathSegment::Key(name)], definitions)?;
    frontmatter::schema_hover_details(def, definitions)
}

/// Hover on a frontmatter `$(...)` value: a suffix under the cursor describes
/// itself; anywhere else, the parsed command and policy verdict.
fn frontmatter_shell_hover(ctx: &DocumentContext, offset: usize) -> Option<Hover> {
    let (value_span, parsed) = frontmatter_shell_at(ctx, offset)?;
    if let Some(suffix) = parsed.suffixes.iter().find(|suffix| {
        let span = shift_span(&suffix.span, value_span.start);
        span.start <= offset && offset < span.end
    }) {
        let descriptor = describe_suffix(&suffix.value);
        let markdown = format!(
            "**Shell suffix** `{}`\n\n{}",
            suffix.value.spelling(),
            descriptor.summary
        );
        return Some(markup_hover(ctx, shift_span(&suffix.span, value_span.start), markdown));
    }
    let command = &ctx.text[shift_span(&parsed.inner_span, value_span.start)];
    let mut markdown = format!("**Shell value**\n\n`{}`", command.trim());
    markdown.push_str(&shell_verdict_markdown(shell::parse_command(command), None, ctx));
    Some(markup_hover(ctx, value_span, markdown))
}

/// Hover on a `::shell-block` body command line: the parsed command, policy
/// verdict, and the local type of a narrowed `{{ }}` hole under the cursor.
/// The opening `::shell-block` line falls outside every body span, so
/// the catalog hover on the keyword still wins there.
fn shell_block_hover(ctx: &DocumentContext, offset: usize) -> Option<Hover> {
    let (command, span) = shell_block_commands(ctx.text)
        .into_iter()
        .find(|(_, span)| span.start <= offset && offset <= span.end)?;
    let mut markdown = format!("**Shell command**\n\n`{command}`");
    markdown.push_str(&shell_verdict_markdown(shell::parse_command(&command), Some(span.start), ctx));
    if let Some(line) = shell_hole_type_line(ctx, offset) {
        markdown.push_str(&format!("\n\n{line}"));
    }
    Some(markup_hover(ctx, span, markdown))
}

/// A Markdown line describing the policy verdict of a command at body
/// offset `site` (`None` for frontmatter), typed with that site's scope.
fn shell_verdict_markdown(parsed: Option<shell::ParsedCommand>, site: Option<usize>, ctx: &DocumentContext) -> String {
    let Some(parsed) = parsed else {
        return String::new();
    };
    let permissions = match ctx.file_context() {
        Ok(context) => shell::load_permissions(context),
        Err(failure) => Err(failure.to_string()),
    };
    match with_site_scope(ctx, site, |scope| shell::verdict(&parsed, scope, &permissions)) {
        PolicyVerdict::Approved => "\n\nPolicy: ✅ approved (pre-approved by `permissions.shell-commands`).".to_string(),
        PolicyVerdict::Denied(reason) => format!("\n\nPolicy: ⛔ denied — {reason}."),
        PolicyVerdict::Unknown => match &permissions {
            Ok(_) => "\n\nPolicy: ❔ unknown (compose would prompt for approval).".to_string(),
            Err(error) => format!("\n\nPolicy: ❔ unknown (the permissions do not load: {error})."),
        },
    }
}

// ── Definition & document links ─────────────────────────────────────────────

/// Definition: transclusion or `::toc-linking` target → file; bare
/// interpolation variable → frontmatter key.
pub fn definition(ctx: &DocumentContext, offset: usize) -> Vec<Location> {
    if let Some(directive) = directives::directive_at(ctx.text, offset)
        && let Some(target) = &directive.target
        && target.span.start <= offset
        && offset <= target.span.end
        && let Some(DirectiveTarget::Found { path, .. }) = resolve_directive_target(ctx, &directive)
        && let Some(location) = file_location(&path)
    {
        return vec![location];
    }

    if let Some(location) = interpolation_definition(ctx, offset) {
        return vec![location];
    }
    Vec::new()
}

/// A bare interpolation variable's frontmatter-key declaration location, or
/// where the global or member under the cursor is declared.
fn interpolation_definition(ctx: &DocumentContext, offset: usize) -> Option<Location> {
    let body_base = body_base(ctx.text);
    let interpolation = expressions::interpolation_at(ctx.text, body_base, offset)?;
    let expr = expressions::parse(&interpolation.text).ok()?;
    // The reserved path, and a global the selected host declares, win over a
    // same-named document property.
    if let Some(name) =
        expressions::expression_at(&expr, offset.saturating_sub(interpolation.inner.start)).and_then(expressions::root_identifier)
    {
        if expressions::current_member_path(&name).is_some() {
            return current_member_definition(ctx, &name);
        }
        if let Some(location) = host_global_definition(ctx, &name).or_else(|| built_in_global_definition(ctx, &name)) {
            return Some(location);
        }
    }
    let name = expressions::root_identifier(&expr)?;
    property_key_location(ctx, &name)
}

/// Where the `current` member `name` (`current.<member>…`) is declared under
/// the document's selected host: an extension member at its key in the
/// installed namespace file, a built-in member where
/// [`built_in_location`] finds it. `None` for a member the catalog does not
/// admit, or a built-in member outside a matching checkout.
pub(crate) fn current_member_definition(ctx: &DocumentContext, name: &str) -> Option<Location> {
    use darkmatter::markdown::schemas::catalog::{CURRENT_ROOT, CurrentMemberOrigin, GlobalCatalog};

    let member = expressions::current_member_path(name)?.split('.').next()?;
    let catalog = call_check::host_catalog(ctx).unwrap_or_else(|| GlobalCatalog::darkmatter());
    match catalog.current_member(member)?.origin {
        CurrentMemberOrigin::Extension => {
            let view = ctx.host_view();
            let darkmatter::config::registration::HostSelection::Registered(profile) = view.selection() else {
                return None;
            };
            let namespace = profile.namespace(CURRENT_ROOT)?;
            let at = namespace.members.iter().find(|(key, _)| key == member)?.1.clone()?;
            declaration_location(&namespace.location, at.line, at.column, member)
        }
        CurrentMemberOrigin::Base => built_in_location(ctx, expressions::built_in_declaration(CURRENT_ROOT, Some(member))?),
    }
}

/// Where the built-in global or member `name` reads (`ctx`, `err.code`) is
/// declared, when [`built_in_location`] finds its file. A document property
/// the name reads instead is located in the document (`fm.<key>` it sets) or
/// nowhere (`fm.<key>` its own schema types, or an `err` or `timing` key of
/// its own, which those roots shadow only inside an event).
fn built_in_global_definition(ctx: &DocumentContext, name: &str) -> Option<Location> {
    let mut segments = name.split('.');
    let (root, member) = (segments.next()?, segments.next());
    let declaration = expressions::built_in_declaration(root, member)?;
    if !reserved_root_descriptors().iter().any(|reserved| reserved.name == root)
        && property_key_location(ctx, root).is_some()
    {
        return None;
    }
    if let Some(member) = member.filter(|_| root == expressions::document_root().name) {
        if let Some(location) = property_key_location(ctx, member) {
            return Some(location);
        }
        let origin = ctx.overlay.and_then(|overlay| overlay.bundle()).and_then(|bundle| bundle.effective.origins.get(member));
        if origin.is_some_and(|origin| origin.kind != simplified_schema::SchemaOriginKind::Baseline) {
            return None;
        }
    }
    built_in_location(ctx, declaration)
}

/// Where the document's frontmatter sets the dotted property `name`.
fn property_key_location(ctx: &DocumentContext, name: &str) -> Option<Location> {
    let ast = ctx.overlay.and_then(|overlay| overlay.ast.as_ref())?;
    let entry = ast.entry_by_dotted(name)?;
    let range = ctx.source_map.byte_range_to_lsp(entry.key_span.clone()?)?;
    Some(Location::new(ctx.uri.clone(), range))
}

/// `declaration`'s place in the document's repository, when that repository
/// holds the file Darkmatter was compiled from: the same path with the same
/// text, line endings aside. Any other file there is unrelated, and the
/// recorded position means nothing in it.
fn built_in_location(ctx: &DocumentContext, declaration: expressions::BuiltInDeclaration<'_>) -> Option<Location> {
    let expressions::BuiltInDeclaration { source, line, column, label } = declaration;
    let compiled = darkmatter::markdown::schemas::shipped::sources().iter().find(|document| document.path == source)?.text;
    let path = ctx.file_context().ok()?.repository_root()?.join(source);
    let authored = std::fs::read_to_string(&path).ok()?;
    let lines_match = authored.split('\n').map(without_return).eq(compiled.split('\n').map(without_return));
    lines_match.then(|| declaration_location(&path, line, column, label))?
}

fn without_return(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}

/// Where the host global or member `name` reads (`seq`, `seq.index`) is
/// declared under the document's selected registered host: a member at its
/// key in the global's namespace file, the bare global at that file's
/// `namespace` value. `None` when the selected host declares no such global
/// or member. Reads no file: the positions are the registration's.
pub(crate) fn host_global_definition(ctx: &DocumentContext, name: &str) -> Option<Location> {
    let mut segments = name.split('.');
    let root = segments.next()?;
    let view = ctx.host_view();
    let darkmatter::config::registration::HostSelection::Registered(profile) = view.selection() else {
        return None;
    };
    let namespace = profile.namespace(root).filter(|namespace| !namespace.extend)?;
    let (label, at) = match segments.next() {
        Some(member) => (member, namespace.members.iter().find(|(key, _)| key == member)?.1.clone()?),
        None => (root, namespace.at.clone()?),
    };
    declaration_location(&namespace.location, at.line, at.column, label)
}

/// The range of `label` at the 1-based `line` and `column` of `path`.
fn declaration_location(path: &Path, line: usize, column: usize, label: &str) -> Option<Location> {
    let start = lsp_types::Position::new(u32::try_from(line.checked_sub(1)?).ok()?, u32::try_from(column.checked_sub(1)?).ok()?);
    let end = lsp_types::Position::new(start.line, start.character + u32::try_from(label.len()).ok()?);
    Some(Location::new(file_path_to_uri(path)?, lsp_types::Range::new(start, end)))
}

/// Where the member the dotted read `name` selects is declared: a `current`
/// member ([`current_member_definition`]), a host global
/// ([`host_global_definition`]), or a built-in one
/// ([`built_in_global_definition`]). The one lookup body and frontmatter
/// expressions share.
pub(crate) fn expression_member_definition(ctx: &DocumentContext, name: &str) -> Option<Location> {
    if expressions::current_member_path(name).is_some() {
        return current_member_definition(ctx, name);
    }
    host_global_definition(ctx, name).or_else(|| built_in_global_definition(ctx, name))
}

/// Document links for `::file`/`::code`/`::toc-linking` targets and
/// `prologue`/`epilogue`.
pub fn document_links(ctx: &DocumentContext) -> Vec<DocumentLink> {
    let mut links = Vec::new();
    for directive in directives::directives(ctx.text) {
        // Only the alternative composition selects is linked, over its own
        // span; a suppressed or missing chain links nothing.
        if let Some(DirectiveTarget::Found { span, path }) = resolve_directive_target(ctx, &directive)
            && let Some(link) = file_link(ctx, span, &path)
        {
            links.push(link);
        }
    }
    for span in frontmatter_prologue_epilogue(ctx) {
        let path = ctx.text[span.clone()].trim().to_string();
        if let Some(link) = transclusion_link(ctx, span, &path) {
            links.push(link);
        }
    }
    links
}

/// A document link over `span` targeting the resolved local path, if it exists.
fn transclusion_link(ctx: &DocumentContext, span: SourceSpan, path: &str) -> Option<DocumentLink> {
    let ReferenceTarget::Found(resolved) = resolve_local_path(ctx, path)? else {
        return None;
    };
    file_link(ctx, span, &resolved)
}

/// A document link over `span` targeting the existing file `resolved`.
fn file_link(ctx: &DocumentContext, span: SourceSpan, resolved: &Path) -> Option<DocumentLink> {
    let range = ctx.source_map.byte_range_to_lsp(span)?;
    let target = url::Url::from_file_path(resolved).ok()?;
    Some(DocumentLink {
        range,
        target: target.as_str().parse().ok(),
        tooltip: None,
        data: None,
    })
}

// ── References ──────────────────────────────────────────────────────────────

/// References on a transclusion target: every document that transcludes the same
/// file ("who transcludes this file").
pub fn references(ctx: &DocumentContext, offset: usize, _include_declaration: bool) -> Vec<Location> {
    let Some(doc_id) = ctx.doc_id else {
        return Vec::new();
    };
    // Find the transclusion node under the cursor and its resolved target.
    let target_doc = ctx.graph.transclusions(doc_id).find_map(|(node_id, node)| {
        node.span.contains(&offset).then(|| {
            ctx.graph
                .outgoing(node_id, crate::graph::EdgeKind::Transcludes)
                .find_map(|edge| edge.target.node())
                .and_then(|target| ctx.graph.node(target))
                .map(|node| node.document)
        })
    });
    let Some(Some(target_doc)) = target_doc else {
        return Vec::new();
    };
    ctx.graph
        .transcluded_by(target_doc)
        .into_iter()
        .filter_map(|node_id| super::location::node_location(ctx.graph, node_id))
        .collect()
}

// ── Folding ─────────────────────────────────────────────────────────────────

/// Folds for `::block` / `::shell-block`, `::map` / `::filter`, and
/// `::disclosure` regions.
pub fn folding_ranges(ctx: &DocumentContext) -> Vec<FoldingRange> {
    if !ctx.profile.supports_folding {
        return Vec::new();
    }
    let mut folds = Vec::new();
    if let Ok(blocks) = directives::blocks(ctx.text) {
        for block in blocks {
            push_line_fold(ctx, &mut folds, block.start_line, block.end_line);
        }
    }
    if let Ok(disclosures) = directives::disclosures(ctx.text) {
        for disclosure in disclosures {
            push_span_fold(ctx, &mut folds, disclosure.block_span);
        }
    }
    collections_provider::folds(ctx, &mut folds);
    folds
}

// ── Diagnostics ─────────────────────────────────────────────────────────────

/// All Layer-3 DSL diagnostics for the document.
pub fn diagnostics(ctx: &DocumentContext) -> Vec<Diagnostic> {
    if crate::overlay::schema::user_event_template_prefix(ctx).is_some() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let view = ctx.host_view();
    let _host_functions = enter_view_functions(&view);
    let catalogs = HostCatalogs(view);
    unknown_directive_diagnostics(ctx, &mut out);
    malformed_option_diagnostics(ctx, &mut out);
    block_pairing_diagnostics(ctx, &mut out);
    disclosure_diagnostics(ctx, &mut out);
    transclusion_diagnostics(ctx, &mut out);
    expression_diagnostics(ctx, catalogs, &mut out);
    shell_diagnostics(ctx, &mut out);
    fence_language_diagnostics(ctx, &mut out);
    out
}

/// `::word` lines whose keyword names no directive.
fn unknown_directive_diagnostics(ctx: &DocumentContext, out: &mut Vec<Diagnostic>) {
    let mut in_fence: Option<char> = None;
    let mut offset = 0;
    for line in ctx.text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let trimmed = content.trim_start();
        if let Some(marker) = in_fence {
            if is_fence(trimmed, marker) {
                in_fence = None;
            }
        } else if let Some(marker) = fence_marker(trimmed) {
            in_fence = Some(marker);
        } else if directives::looks_like_directive(trimmed) {
            let keyword = directives::keyword_token(trimmed);
            if !directives::is_known_keyword(keyword) {
                let indent = content.len() - trimmed.len();
                let start = offset + indent;
                let span = start..start + keyword.len();
                if let Some(range) = ctx.source_map.byte_range_to_lsp(span) {
                    let found = diagnostic(range, DiagnosticSeverity::WARNING, code::DIRECTIVE_UNKNOWN, source::COMPOSE,
                        format!("unknown directive `{keyword}`"));
                    out.push(crate::diagnostics::document_events::attach(ctx, found, "directive/unknown", serde_json::json!({
                        "reason": "unknown_directive", "name": keyword,
                    })));
                }
            }
        }
        offset += line.len();
    }
}

/// Option keys a directive family does not recognize, and recognized
/// options whose value composition would reject.
fn malformed_option_diagnostics(ctx: &DocumentContext, out: &mut Vec<Diagnostic>) {
    for directive in directives::directives(ctx.text) {
        for (span, reason, value) in directives::invalid_interpolate_options(ctx.text, &directive) {
            if let Some(range) = ctx.source_map.byte_range_to_lsp(span) {
                let found = diagnostic(range, DiagnosticSeverity::ERROR, code::DIRECTIVE_INVALID_OPTION_VALUE, source::COMPOSE, reason);
                let mut detail = serde_json::json!({"reason": "missing_value", "option": "interpolate"});
                if let Some(value) = value {
                    detail["reason"] = "invalid_value".into();
                    detail["value"] = value.into();
                }
                if let Some(info) = directives::info_for(directive.kind) { detail["directive"] = info.keyword.into(); }
                out.push(crate::diagnostics::document_events::attach(ctx, found, "directive/invalid-option", detail));
            }
        }
        for option in &directive.options {
            if directives::option_recognized(directive.kind, &option.key.value) {
                continue;
            }
            if let Some(range) = ctx.source_map.byte_range_to_lsp(option.key.span.clone()) {
                let keyword = directives::info_for(directive.kind).map_or("", |info| info.keyword);
                let found = diagnostic(range, DiagnosticSeverity::WARNING, code::DIRECTIVE_MALFORMED_OPTION, source::COMPOSE,
                    format!("`{}` is not a recognized option for `{keyword}`", option.key.value));
                out.push(crate::diagnostics::document_events::attach(ctx, found, "directive/invalid-option", serde_json::json!({
                    "reason": "unknown_option", "option": option.key.value, "directive": keyword,
                })));
            }
        }
    }
}

/// Unbalanced `::block` / `::shell-block` pairs.
fn block_pairing_diagnostics(ctx: &DocumentContext, out: &mut Vec<Diagnostic>) {
    use darkmatter::markdown::compose::directives_api::BlockScanError;
    let Err(error) = directives::blocks(ctx.text) else {
        return;
    };
    let (classification, mut detail) = match &error {
        BlockScanError::UnmatchedEnd { .. } => ("directive/unopened", serde_json::json!({"reason": "unmatched_end", "directive": "end-block"})),
        BlockScanError::UnterminatedBlock { opening_text, .. } => ("directive/unclosed",
            serde_json::json!({"reason": "unterminated_block", "directive": "block", "opening": opening_text})),
        BlockScanError::TrailingContent { content, .. } => ("directive/malformed",
            serde_json::json!({"reason": "trailing_content", "directive": "end-block", "value": content})),
    };
    let (line, message, code_value) = match error {
        BlockScanError::UnmatchedEnd { line } => {
            (line, "`::end-block` has no matching opener".to_string(), code::DIRECTIVE_UNMATCHED_END)
        }
        BlockScanError::UnterminatedBlock { line, .. } => (
            line,
            "block opened here is never closed with `::end-block`".to_string(),
            code::DIRECTIVE_UNCLOSED_BLOCK,
        ),
        BlockScanError::TrailingContent { line, content } => (
            line,
            format!("unexpected content after `::end-block`: `{content}`"),
            code::DIRECTIVE_UNMATCHED_END,
        ),
    };
    let found = diagnostic(line_range(line), DiagnosticSeverity::ERROR, code_value, source::COMPOSE, message);
    if detail["directive"] == "block" && detail["opening"].as_str().is_some_and(|opening| opening.trim_start().starts_with("::shell-block")) {
        detail["directive"] = "shell-block".into();
    }
    out.push(crate::diagnostics::document_events::attach(ctx, found, classification, detail));
}

/// Structurally malformed `::disclosure` triples.
fn disclosure_diagnostics(ctx: &DocumentContext, out: &mut Vec<Diagnostic>) {
    use darkmatter::markdown::MarkdownError;
    if let Err(MarkdownError::MalformedDisclosure { reason, range, failure }) = directives::disclosures(ctx.text)
        && let Some(lsp_range) = ctx.source_map.byte_range_to_lsp(range)
    {
        let found = diagnostic(lsp_range, DiagnosticSeverity::ERROR, code::DIRECTIVE_MALFORMED_DISCLOSURE, source::COMPOSE,
            format!("malformed disclosure: {reason}"));
        out.push(crate::diagnostics::document_events::attach(ctx, found, "directive/malformed", failure.with_facts(serde_json::json!({
            "reason": "malformed_disclosure", "directive": "disclosure",
        }))));
    }
}

/// Transclusion and `::toc-linking` target warnings and transclusion cycles.
fn transclusion_diagnostics(ctx: &DocumentContext, out: &mut Vec<Diagnostic>) {
    let empty_frontmatter = serde_json::Value::Object(serde_json::Map::new());
    let bundle = ctx.overlay.and_then(|overlay| overlay.bundle());
    let effective_schema = bundle.map(|bundle| &bundle.effective);
    let static_frontmatter = bundle
        .map(|bundle| &bundle.frontmatter_json)
        .unwrap_or(&empty_frontmatter);
    if let Ok(analyses) = analyze_directive_targets(ctx.text, effective_schema, static_frontmatter) {
        for analysis in analyses {
            let TargetNullability::Nullable { root } = &analysis.nullability else {
                continue;
            };
            if analysis.is_narrowed() {
                continue;
            }
            let Some(range) = ctx
                .source_map
                .byte_range_to_lsp(analysis.expression_span.clone())
            else {
                continue;
            };
            let keyword = directives::info_for(analysis.kind)
                .map(|info| info.keyword)
                .unwrap_or("directive");
            let found = diagnostic(range, DiagnosticSeverity::WARNING, code::TRANSCLUSION_NULLABLE_TARGET, source::COMPOSE,
                format!("`{}` may be null here; a null `{keyword}` target transcludes nothing. Guard with `::block when=\"file_exists({})\"`, bind a non-null value, or make the parameter required.", root.as_str(), root.as_str()));
            out.push(crate::diagnostics::document_events::attach(ctx, found, "transclude/missing", serde_json::json!({
                "reason": "nullable_target", "name": root.as_str(), "directive": keyword.trim_start_matches("::"),
            })));
        }
    }

    for directive in directives::directives(ctx.text) {
        if !directives::has_file_target(directive.kind) {
            continue;
        }
        let Some(target) = &directive.target else {
            continue;
        };
        if !ExpressionFinder::find_all_plain(&target.value).is_empty() {
            continue;
        }
        // Without a context nothing is resolved; the document's
        // context-failure diagnostic stands in for its references. A chain
        // ending in `false` that matches nothing is intentional.
        if let Some(DirectiveTarget::Missing { alternatives, failure }) =
            resolve_directive_target(ctx, &directive)
            && let Some(range) = ctx.source_map.byte_range_to_lsp(target.span.clone())
        {
            let matches = match alternatives.as_slice() {
                [path] => format!("`{path}`"),
                _ => format!("any of {}", code_list(&alternatives)),
            };
            let mut broken = diagnostic(
                range,
                DiagnosticSeverity::WARNING,
                code::TRANSCLUSION_BROKEN_PATH,
                source::COMPOSE,
                darkmatter::markdown::errors::with_glob_hint(
                    match directive.kind {
                        DirectiveKind::TocLinking => {
                            format!("broken `::toc-linking` target: no file matches {matches}")
                        }
                        _ => format!("broken transclusion: no file matches {matches}"),
                    },
                    failure,
                    alternatives.first().map_or("", String::as_str),
                ),
            );
            broken.data = Some(resolution_failure_data(failure));
            let classification = match failure {
                biscuit_file::ResolutionFailure::InvalidReference => "transclude/malformed-path",
                biscuit_file::ResolutionFailure::MissingContext => "transclude/not-ready",
                biscuit_file::ResolutionFailure::NoMatch => "transclude/missing-file",
                biscuit_file::ResolutionFailure::Io => "transclude/not-readable",
                biscuit_file::ResolutionFailure::UnsupportedRemote => "transclude/not-approved/non-interactive",
            };
            let mut detail = serde_json::json!({
                "reason": "unresolved_target", "reference": target.value, "targets": alternatives,
                "failure": darkmatter::markdown::errors::resolution_failure_name(failure), "directive": directive.kind.keyword().trim_start_matches("::"),
            });
            if failure.glob_hint(alternatives.first().map_or("", String::as_str)).is_some() { detail["literal_glob"] = true.into(); }
            out.push(crate::diagnostics::document_events::attach(ctx, broken, classification, detail));
        }
    }

    // Cycle detection over the workspace `transcludes` graph.
    if let Some(doc_id) = ctx.doc_id
        && let Some(cycle) = ctx.graph.transclusion_cycle(doc_id)
    {
        let related = cycle
            .iter()
            .filter_map(|&doc| ctx.graph.document(doc))
            .filter_map(|record| file_path_to_uri(record.path))
            .map(|uri| DiagnosticRelatedInformation {
                location: Location::new(uri, line_range(1)),
                message: "on the transclusion cycle".to_string(),
            })
            .collect();
        let range = ctx
            .graph
            .transclusions(doc_id)
            .next()
            .and_then(|(_, node)| ctx.source_map.byte_range_to_lsp(node.span.clone()))
            .unwrap_or_else(|| line_range(1));
        let found = Diagnostic {
            range,
            severity: Some(DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::String(code::TRANSCLUSION_CYCLE.to_string())),
            source: Some(source::COMPOSE.to_string()),
            message: "transclusion cycle detected".to_string(),
            related_information: Some(related),
            ..Default::default()
        };
        let chain = darkmatter::user_events::document_reference::cycle_chain(
            cycle.iter().filter_map(|&doc| ctx.graph.document(doc)).map(|record| record.path.as_path()));
        out.push(crate::diagnostics::document_events::attach(ctx, found, "transclude/cycle", serde_json::json!({
            "reason": "cycle_detected", "chain": chain,
        })));
    }
}

/// Malformed body interpolations and undeclared document properties in any
/// operand position (see [`KnownRoots`]), both `WARNING`: a body `{{ … }}` is
/// only *inferred* to be an expression (foreign template syntax is common in
/// prose), and an undeclared property is valid and may be supplied at runtime.
/// A call to an unknown function is an `ERROR`: compose fails on it.
///
/// Every call in a body interpolation or a directive's `when` condition also
/// gets the design-time call and member checks ([`call_check`]), typed at its site under
/// the enclosing `::block when` guards.
fn expression_diagnostics(
    ctx: &DocumentContext,
    catalogs: HostCatalogs,
    out: &mut Vec<Diagnostic>,
) {
    let body_base = body_base(ctx.text);
    let known_roots = KnownRoots::with_catalogs(ctx, catalogs);
    // The body is outside every lifecycle stack.
    let view = known_roots.as_ref().map(|known_roots| known_roots.view(None));
    let declared = call_check::declared_types(ctx);
    let unguarded = TypeScope::unguarded(&declared);
    let guards = collections::scopes(ctx.text);
    let strict = ctx.config.expressions.strict;
    let calls = |expr: &SpannedExpr, text: &str, at: usize, value_site: ValueSite, project: &dyn Fn(SourceSpan) -> SourceSpan| {
        let site = guards.scope_at(unguarded.clone(), at);
        call_check::call_diagnostics(expr, text, &site, strict)
            .into_iter()
            .filter_map(|found| {
                let range = ctx.source_map.byte_range_to_lsp(project(found.span.clone()))?;
                Some(call_check::lsp_diagnostic(ctx, range, source::COMPOSE, found, value_site))
            })
            .collect::<Vec<_>>()
    };
    for directive in directives::directives(ctx.text) {
        // A collection opener's gate is an expression site of the shared
        // region analysis, checked with its callbacks below.
        if directives::is_collection(directive.kind) {
            continue;
        }
        for option in &directive.options {
            let Some(value) = option.value.as_ref().filter(|_| option.key.value == "when") else {
                continue;
            };
            // A malformed condition is composition's error to report.
            let Ok(expr) = expressions::parse(&value.value) else {
                continue;
            };
            // The value span includes its quotes. Escapes make the authored
            // bytes differ from the parsed text; range such a condition as a
            // whole.
            let authored = ctx.text.get(value.span.clone()).unwrap_or_default();
            let base = match authored.len().checked_sub(value.value.len()) {
                Some(0) if authored == value.value => Some(value.span.start),
                Some(2) if authored.get(1..authored.len() - 1) == Some(value.value.as_str()) => Some(value.span.start + 1),
                _ => None,
            };
            out.extend(calls(&expr, &value.value, directive.span.start, ValueSite::Condition, &|span: SourceSpan| match base {
                Some(base) => base + span.start..base + span.end,
                None => value.span.clone(),
            }));
            if let (Some(known), Some(view)) = (&known_roots, &view) {
                let site = guards.scope_at(unguarded.clone(), directive.span.start);
                for finding in known.findings_in(view, &expr, &value.value, expressions::parse, None, Some(&site)) {
                    let span = finding_span(&finding);
                    let doc_span = base.map_or_else(|| value.span.clone(), |base| base + span.start..base + span.end);
                    if let Some(range) = ctx.source_map.byte_range_to_lsp(doc_span) {
                        out.push(undeclared_property_diagnostic(ctx, range, source::COMPOSE, &finding, ValueSite::Condition));
                    }
                }
            }
        }
    }
    collections_provider::diagnostics(ctx, view.as_ref(), &declared, strict, out);
    for interpolation in expressions::interpolations(ctx.text, body_base) {
        match expressions::parse(&interpolation.text) {
            Err(error) => {
                // The parser's `position` is a byte offset into the expression
                // text (Phase 8); range it inside the interpolation.
                let at = (interpolation.inner.start + error.position).min(interpolation.inner.end);
                let span = at..interpolation.inner.end.max(at);
                if let Some(range) = ctx.source_map.byte_range_to_lsp(span) {
                    let found = diagnostic(
                        range, DiagnosticSeverity::WARNING,
                        error.diagnostic_code().unwrap_or(code::EXPRESSION_MALFORMED), source::COMPOSE,
                        format!("malformed expression: {}", error.message),
                    );
                    out.push(crate::diagnostics::document_events::attach(ctx, found, "expression/malformed",
                        darkmatter::markdown::compose::directive_failure::with_syntax_facts(&error.failure, serde_json::json!({
                            "reason": "parse", "expression": interpolation.text,
                        }))));
                }
            }
            Ok(expr) => {
                let base = interpolation.inner.start;
                out.extend(calls(&expr, &interpolation.text, base, ValueSite::Interpolation, &|span: SourceSpan| base + span.start..base + span.end));
                for (name, span) in expressions::unknown_function_calls(&expr, &interpolation.text) {
                    if let Some(range) =
                        ctx.source_map.byte_range_to_lsp(base + span.start..base + span.end)
                    {
                        let found = diagnostic(
                            range, DiagnosticSeverity::ERROR, code::EXPRESSION_UNKNOWN_FUNCTION, source::COMPOSE,
                            expressions::unknown_function_message(&name),
                        );
                        out.push(crate::diagnostics::document_events::unknown_function(ctx, found, &name));
                    }
                }
                let (Some(known_roots), Some(view)) = (&known_roots, &view) else {
                    continue;
                };
                // Names bound by an enclosing collection body are not
                // document properties, whichever way they are spelled.
                let site = guards.scope_at(unguarded.clone(), base);
                for finding in known_roots.findings_in(
                    view,
                    &expr,
                    &interpolation.text,
                    expressions::parse,
                    None,
                    Some(&site),
                ) {
                    let span = finding_span(&finding);
                    if let Some(range) =
                        ctx.source_map.byte_range_to_lsp(base + span.start..base + span.end)
                    {
                        out.push(undeclared_property_diagnostic(ctx, range, source::COMPOSE, &finding, ValueSite::Interpolation));
                    }
                }
            }
        }
    }
}

/// The classification for `dm.expression.undeclared_property`, computed once
/// per diagnostics pass and shared by the body-interpolation and
/// frontmatter-expression providers: the [`BindingView`] of each expression's
/// site ([`Self::view`]) plus this document's frontmatter and schema
/// membership.
///
/// Only exists when the document has frontmatter (so the intended variable
/// set is known); on a frontmatter-less document every bare identifier could
/// be a `--set` value, so none is flagged. The compose runtime has no such
/// blind spot.
///
/// A property the effective schema **declares** is not undeclared even when
/// the document leaves it unset: schema-declared properties (including
/// required ones) are the caller-supplied parameters a document interpolates,
/// validated against the merged state at compose time.
///
/// [`BindingView`]: darkmatter::markdown::compose::expression::BindingView
pub(crate) struct KnownRoots<'a> {
    catalogs: HostCatalogs,
    ast: &'a crate::overlay::FrontmatterAst,
    shape: &'a simplified_schema::SchemaShape,
}

impl<'a> KnownRoots<'a> {
    pub(crate) fn for_document(ctx: &DocumentContext<'a>) -> Option<Self> {
        Self::with_catalogs(ctx, host_catalogs(ctx))
    }

    /// [`Self::for_document`] with the document's already-loaded host catalogs.
    fn with_catalogs(
        ctx: &DocumentContext<'a>,
        catalogs: HostCatalogs,
    ) -> Option<Self> {
        let ast = ctx.overlay.and_then(|overlay| overlay.ast.as_ref())?;
        Some(Self { catalogs, ast, shape: frontmatter::known_shape(ctx) })
    }

    /// The view of an expression in `event`'s lifecycle stack, or outside
    /// every stack for `None`; see
    /// [`validation_view`](crate::overlay::event_views::validation_view).
    pub(crate) fn view(
        &self,
        event: Option<&crate::overlay::event_views::StackEvent>,
    ) -> darkmatter::markdown::compose::expression::BindingView {
        crate::overlay::event_views::validation_view(event, &self.catalogs)
    }

    fn is_key(&self, name: &str) -> bool {
        self.ast.entry_by_dotted(name).is_some() || self.shape.properties.contains_key(name)
    }

    /// See [`expressions::undeclared_property_findings`].
    pub(crate) fn findings(
        &self,
        view: &darkmatter::markdown::compose::expression::BindingView,
        expr: &darkmatter::markdown::compose::expression::SpannedExpr,
        source: &str,
        reparse: fn(
            &str,
        ) -> Result<
            darkmatter::markdown::compose::expression::SpannedExpr,
            darkmatter::markdown::compose::expression::ParseError,
        >,
        forbidden_quote: Option<char>,
    ) -> Vec<expressions::UndeclaredPropertyFinding> {
        self.findings_in(view, expr, source, reparse, forbidden_quote, None)
    }

    /// [`Self::findings`] for an expression at `site`: a root that resolves to
    /// a lexical local there is not a document property.
    pub(crate) fn findings_in(
        &self,
        view: &darkmatter::markdown::compose::expression::BindingView,
        expr: &darkmatter::markdown::compose::expression::SpannedExpr,
        source: &str,
        reparse: fn(
            &str,
        ) -> Result<
            darkmatter::markdown::compose::expression::SpannedExpr,
            darkmatter::markdown::compose::expression::ParseError,
        >,
        forbidden_quote: Option<char>,
        site: Option<&TypeScope<'_>>,
    ) -> Vec<expressions::UndeclaredPropertyFinding> {
        expressions::undeclared_property_findings(
            expr,
            source,
            reparse,
            |root| {
                !site.is_some_and(|site| site.resolves_to_local(root))
                    && expressions::is_undeclared_property(
                        root,
                        view,
                        |name| self.ast.entry_by_dotted(name).is_some(),
                        |name| self.shape.properties.contains_key(name),
                    )
            },
            |key| self.is_key(key),
            forbidden_quote,
        )
    }
}

/// The expression-relative span of a finding.
pub(crate) fn finding_span(finding: &expressions::UndeclaredPropertyFinding) -> &SourceSpan {
    match finding {
        expressions::UndeclaredPropertyFinding::Property { span, .. }
        | expressions::UndeclaredPropertyFinding::DashSeparatedKey { span, .. } => span,
    }
}

/// A `dm.expression.undeclared_property` diagnostic at `WARNING`, the severity
/// the compose runtime uses for the same condition. A proven dash-separated-key
/// fix rides in `data` as a [`expressions::KeyReferenceFix`].
pub(crate) fn undeclared_property_diagnostic(
    ctx: &DocumentContext,
    range: Range,
    source_value: &str,
    finding: &expressions::UndeclaredPropertyFinding,
    site: ValueSite,
) -> Diagnostic {
    let data = match finding {
        expressions::UndeclaredPropertyFinding::DashSeparatedKey { fix: Some(fix), .. } => {
            serde_json::to_value(fix).ok()
        }
        _ => None,
    };
    let legacy = Diagnostic {
        data,
        ..diagnostic(
            range,
            DiagnosticSeverity::WARNING,
            code::EXPRESSION_UNDECLARED_PROPERTY,
            source_value,
            expressions::undeclared_property_message(finding),
        )
    };
    let (name, suggestion) = match finding {
        expressions::UndeclaredPropertyFinding::Property { root, .. } => (root.clone(), None),
        expressions::UndeclaredPropertyFinding::DashSeparatedKey { authored, key, .. } => (authored.clone(), Some(key.clone())),
    };
    crate::diagnostics::user_events::attach(ctx, range, legacy, UndefinedValue {
        name, suggestion, member: None, declared_type: None, site,
        consequence: None, certain: false,
    })
}

/// Shell commands the built-in blacklist disallows (`::shell`,
/// `::shell-block` body lines, and frontmatter `$()`), and a frontmatter
/// `$()` suffix the suffix grammar rejects.
fn shell_diagnostics(ctx: &DocumentContext, out: &mut Vec<Diagnostic>) {
    for directive in directives::directives(ctx.text) {
        if directive.kind != DirectiveKind::Shell {
            continue;
        }
        let Some(command) = directive.target else {
            continue;
        };
        if let Some(parsed) = shell::parse_directive_command(&command.value)
            && let Some(reason) = shell::builtin_refusal(&parsed)
            && let Some(range) = ctx.source_map.byte_range_to_lsp(command.span.clone())
        {
            out.push(blocked_shell_diagnostic(ctx, range, &command.value, &reason));
        }
    }

    for (value_span, parsed) in frontmatter_shell_values(ctx) {
        let tail = shift_span(&(parsed.close_span.end..parsed.span.end), value_span.start);
        if let Err(error) = parse_frontmatter_shell_suffixes(&ctx.text[tail.clone()], tail.start)
            && let Some(range) = ctx.source_map.byte_range_to_lsp(error.span)
        {
            let found = diagnostic(range, DiagnosticSeverity::ERROR, code::SHELL_INVALID_SUFFIX, source::COMPOSE, error.message.clone());
            let mut detail = serde_json::json!({"reason": "invalid_suffix", "suffix_failure": error.rule.token()});
            for (name, fact) in [("suffix", error.suffix), ("other_suffix", error.other)] {
                if let Some(fact) = fact { detail[name] = fact.into(); }
            }
            out.push(crate::diagnostics::document_events::attach(ctx, found, "shell/malformed", detail));
        }
        let command = &ctx.text[shift_span(&parsed.inner_span, value_span.start)];
        if let Some(parsed_command) = shell::parse_command(command)
            && let Some(reason) = shell::builtin_refusal(&parsed_command)
            && let Some(range) = ctx.source_map.byte_range_to_lsp(value_span)
        {
            out.push(blocked_shell_diagnostic(ctx, range, command, &reason));
        }
    }

    // `::shell-block` bodies are shell scripts; scan each command line like a
    // `::shell` target. Block-pairing errors are surfaced by
    // `block_pairing_diagnostics`, so an unpaired block simply yields no lines.
    for (command, span) in shell_block_commands(ctx.text) {
        if let Some(parsed) = shell::parse_command(&command)
            && let Some(reason) = shell::builtin_refusal(&parsed)
            && let Some(range) = ctx.source_map.byte_range_to_lsp(span)
        {
            out.push(blocked_shell_diagnostic(ctx, range, &command, &reason));
        }
    }
}

fn blocked_shell_diagnostic(ctx: &DocumentContext, range: Range, command: &str, reason: &str) -> Diagnostic {
    let found = diagnostic(range, DiagnosticSeverity::ERROR, code::SECURITY_DISALLOWED_COMMAND, source::SECURITY,
        format!("disallowed command: {reason}"));
    crate::diagnostics::document_events::attach(ctx, found, "shell/not-approved/rejected", serde_json::json!({
        "reason": "blacklisted", "command": command,
    }))
}

/// Fenced-code info strings whose language token no grammar recognizes.
fn fence_language_diagnostics(ctx: &DocumentContext, out: &mut Vec<Diagnostic>) {
    let mut in_fence: Option<char> = None;
    let mut offset = 0;
    for line in ctx.text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let trimmed = content.trim_start();
        if let Some(marker) = in_fence {
            if is_fence(trimmed, marker) {
                in_fence = None;
            }
            offset += line.len();
            continue;
        }
        if let Some(marker) = fence_marker(trimmed) {
            in_fence = Some(marker);
            let info = trimmed.trim_start_matches(marker).trim_start();
            let token = info.split_whitespace().next().unwrap_or("");
            if !token.is_empty() && LanguageGrammar::from_token(token).is_err() {
                let token_offset = offset + (content.len() - info.len());
                let span = token_offset..token_offset + token.len();
                if let Some(range) = ctx.source_map.byte_range_to_lsp(span) {
                    let mut message = format!("unknown fenced-code language `{token}`");
                    let suggestion = nearest_language(token);
                    if let Some(suggestion) = &suggestion {
                        message.push_str(&format!(" — did you mean `{suggestion}`?"));
                    }
                    let found = diagnostic(range, DiagnosticSeverity::WARNING, code::FENCE_UNKNOWN_LANGUAGE, source::COMPOSE, message);
                    let mut detail = serde_json::json!({"reason": "unknown_language", "name": token});
                    if let Some(suggestion) = suggestion { detail["suggestions"] = serde_json::json!([suggestion]); }
                    out.push(crate::diagnostics::document_events::attach(ctx, found, "code-block/unknown", detail));
                }
            }
        }
        offset += line.len();
    }
}

// ── Shared helpers ──────────────────────────────────────────────────────────

/// Common language tokens for the fence nearest-match suggestion.
const COMMON_LANGUAGES: &[&str] = &[
    "rust", "javascript", "typescript", "python", "ruby", "go", "java", "kotlin", "swift", "php",
    "bash", "sh", "shell", "zsh", "html", "css", "scss", "json", "yaml", "toml", "markdown", "sql",
    "c", "cpp", "csharp", "text",
];

/// The closest common language token within edit distance 2, if any.
fn nearest_language(token: &str) -> Option<&'static str> {
    let lower = token.to_ascii_lowercase();
    COMMON_LANGUAGES
        .iter()
        .map(|candidate| (candidate, levenshtein(&lower, candidate)))
        .filter(|(_, distance)| *distance <= 2)
        .min_by_key(|(_, distance)| *distance)
        .map(|(candidate, _)| *candidate)
}

/// Bounded Levenshtein edit distance.
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, &ca) in a.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, &cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current.push(
                (previous[j + 1] + 1)
                    .min(current[j] + 1)
                    .min(previous[j] + cost),
            );
        }
        previous = current;
    }
    previous[b.len()]
}

/// The document byte offset where the body begins (after any frontmatter block).
pub(crate) fn body_base(text: &str) -> usize {
    match extract_frontmatter_block(text) {
        Ok(Some(extraction)) => extraction.body_span.start,
        _ => 0,
    }
}

/// Resolves a local transclusion `path` through the document's context, as
/// `md compose` resolves it. `None` for a remote target or a document without
/// a context.
fn resolve_local_path(ctx: &DocumentContext, path: &str) -> Option<ReferenceTarget> {
    if is_remote(path) {
        return None;
    }
    ctx.resolve_reference(path)
}

/// A directive's file target, read through its grammar and selected by the
/// rule `md compose` applies (see `darkmatter::markdown::compose::target_chain`).
enum DirectiveTarget {
    /// The selected alternative's span and its existing file.
    Found { span: SourceSpan, path: PathBuf },
    /// No alternative exists and the chain ends in `false`.
    Suppressed,
    /// No alternative exists. `alternatives` are the authored paths (a `#`
    /// is part of the filename, as in composition); `failure` is the first
    /// one's class.
    Missing { alternatives: Vec<String>, failure: ResolutionFailure },
}

/// `directive`'s file target, or `None` when it has none or it cannot be
/// decided passively: a malformed chain, no context, or a remote
/// alternative ahead of any existing one.
fn resolve_directive_target(ctx: &DocumentContext, directive: &ParsedDirective) -> Option<DirectiveTarget> {
    if !directives::has_file_target(directive.kind) {
        return None;
    }
    let chain = directive.target_chain(ctx.text)?.ok()?;
    let mut undecided = false;
    let selection = chain.select(|alternative| match resolve_local_path(ctx, alternative) {
        Some(ReferenceTarget::Found(path)) => Ok(path),
        Some(ReferenceTarget::Missing { failure, .. }) => Err(Some(failure)),
        None => {
            undecided = true;
            Err(None)
        }
    });
    match selection {
        TargetSelection::Found { index, resolved } => Some(DirectiveTarget::Found {
            span: chain.alternatives[index].span.clone(),
            path: resolved,
        }),
        _ if undecided => None,
        TargetSelection::Suppressed => Some(DirectiveTarget::Suppressed),
        TargetSelection::Unresolved { failure } => Some(DirectiveTarget::Missing {
            alternatives: chain
                .alternatives
                .iter()
                .map(|alternative| alternative.value.clone())
                .collect(),
            failure: failure?,
        }),
    }
}

/// `a`, `b` as inline code.
fn code_list(items: &[String]) -> String {
    items.iter().map(|item| format!("`{item}`")).collect::<Vec<_>>().join(", ")
}

/// A line-based location for a resolved local file.
fn file_location(path: &Path) -> Option<Location> {
    let uri = file_path_to_uri(path)?;
    Some(Location::new(uri, line_range(1)))
}

/// The frontmatter scalar value for a dotted key, from the overlay AST.
pub(super) fn frontmatter_scalar(ctx: &DocumentContext, dotted: &str) -> Option<String> {
    ctx.overlay
        .and_then(|overlay| overlay.ast.as_ref())
        .and_then(|ast| ast.entry_by_dotted(dotted))
        .and_then(|entry| entry.scalar.clone())
}

/// The document spans of top-level `prologue`/`epilogue` frontmatter values
/// that composition reads as file references; a value it emits as inline
/// Markdown is never a link target.
fn frontmatter_prologue_epilogue(ctx: &DocumentContext) -> Vec<SourceSpan> {
    let Some(ast) = ctx.overlay.and_then(|overlay| overlay.ast.as_ref()) else {
        return Vec::new();
    };
    ["prologue", "epilogue"]
        .into_iter()
        .filter_map(|key| ast.entry_by_dotted(key))
        .filter(|entry| {
            entry
                .scalar
                .as_deref()
                .is_some_and(|value| !darkmatter::markdown::compose::transclusion::frontmatter_value_is_inline(value))
        })
        .map(|entry| entry.value_span.clone())
        .collect()
}

/// The frontmatter `$(...)` value whose span contains `offset`.
fn frontmatter_shell_at(
    ctx: &DocumentContext,
    offset: usize,
) -> Option<(SourceSpan, FrontmatterShellValue)> {
    frontmatter_shell_values(ctx)
        .into_iter()
        .find(|(span, _)| span.start <= offset && offset <= span.end)
}

/// Every frontmatter scalar that is a whole-value `$(...)`, with its document
/// value span and parsed (value-relative) form.
fn frontmatter_shell_values(ctx: &DocumentContext) -> Vec<(SourceSpan, FrontmatterShellValue)> {
    let Some(ast) = ctx.overlay.and_then(|overlay| overlay.ast.as_ref()) else {
        return Vec::new();
    };
    ast.entries()
        .iter()
        .filter_map(|entry| {
            let value_span = unquoted_span(ctx.text, entry.value_span.clone());
            let raw = ctx.text.get(value_span.clone())?;
            let parsed = parse_frontmatter_shell_value_spanned(raw)?;
            Some((value_span, parsed))
        })
        .collect()
}

/// A YAML scalar's span without its quotes, when it is quoted. A shell value
/// is almost always quoted, and the scalar's source span includes the quotes.
fn unquoted_span(text: &str, span: SourceSpan) -> SourceSpan {
    match text.get(span.clone()).map(str::as_bytes) {
        Some([open @ (b'"' | b'\''), .., close]) if open == close => span.start + 1..span.end - 1,
        _ => span,
    }
}

/// Every executable command inside a `::shell-block` body, as
/// `(command, document_byte_span)`. Delegates to the library's compose-parity
/// splitter ([`scan_shell_block_commands`]) so hover and the disallowed-command
/// diagnostic classify exactly the commands `md compose` would run — including
/// backslash-folded continuations and block-quote-stripped commands — without
/// executing any. A block-pairing error (reported elsewhere) yields no lines.
fn shell_block_commands(text: &str) -> Vec<(String, SourceSpan)> {
    scan_shell_block_commands(text)
        .into_iter()
        .map(|command| (command.command.value, command.command.span))
        .collect()
}

/// Shifts a value-relative span into document coordinates.
fn shift_span(span: &SourceSpan, base: usize) -> SourceSpan {
    base + span.start..base + span.end
}

/// Whether a target is a remote (`http(s)://`) reference.
fn is_remote(raw: &str) -> bool {
    raw.starts_with("http://") || raw.starts_with("https://")
}

/// The word (and its start offset) under the cursor on a directive line.
pub(super) fn word_under_cursor(prefix: &str, offset: usize) -> (usize, &str) {
    let token_start = prefix
        .rfind(char::is_whitespace)
        .map(|index| index + 1)
        .unwrap_or(0);
    let line_start = offset - prefix.len();
    (line_start + token_start, &prefix[token_start..])
}

/// A fence's marker character if `trimmed` opens a fenced code block.
fn fence_marker(trimmed: &str) -> Option<char> {
    if trimmed.starts_with("```") {
        Some('`')
    } else if trimmed.starts_with("~~~") {
        Some('~')
    } else {
        None
    }
}

/// Whether `trimmed` closes a fence of `marker`.
fn is_fence(trimmed: &str, marker: char) -> bool {
    let fence = trimmed.trim_end();
    fence.len() >= 3 && fence.chars().all(|c| c == marker)
}

/// Pushes a line-only fold for a 1-indexed `[start_line, end_line]` block.
pub(super) fn push_line_fold(ctx: &DocumentContext, folds: &mut Vec<FoldingRange>, start_line: usize, end_line: usize) {
    let _ = ctx;
    if end_line > start_line {
        folds.push(FoldingRange {
            start_line: (start_line - 1) as u32,
            start_character: None,
            end_line: (end_line - 1) as u32,
            end_character: None,
            kind: None,
            collapsed_text: None,
        });
    }
}

/// Pushes a line-only fold spanning a byte range's start/end lines.
fn push_span_fold(ctx: &DocumentContext, folds: &mut Vec<FoldingRange>, span: SourceSpan) {
    let Some(start) = ctx.source_map.byte_to_lsp(span.start) else {
        return;
    };
    let end_offset = span.end.saturating_sub(1);
    let Some(end) = ctx.source_map.byte_to_lsp(end_offset) else {
        return;
    };
    if end.line > start.line {
        folds.push(FoldingRange {
            start_line: start.line,
            start_character: None,
            end_line: end.line,
            end_character: None,
            kind: None,
            collapsed_text: None,
        });
    }
}

/// Lowers a [`CompletionCandidate`] to an LSP item with an eager text edit
/// replacing `start..offset` and eager Markdown `documentation` (D3/D4 —
/// nothing is deferred to `completionItem/resolve`, which Zed never uses for
/// `textEdit`).
pub(super) fn text_edit_item(
    ctx: &DocumentContext,
    start: usize,
    offset: usize,
    candidate: CompletionCandidate,
) -> Option<CompletionItem> {
    let range = ctx.source_map.byte_range_to_lsp(start..offset)?;
    Some(CompletionItem {
        label: candidate.label,
        kind: Some(candidate.kind),
        detail: candidate.detail,
        documentation: candidate.documentation.map(|value| {
            Documentation::MarkupContent(MarkupContent {
                kind: MarkupKind::Markdown,
                value: doc_links::resolve(&value, ctx.path).into_owned(),
            })
        }),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit {
            range,
            new_text: candidate.new_text,
        })),
        ..Default::default()
    })
}

/// Builds a Markdown hover over `span`.
pub(super) fn markup_hover(ctx: &DocumentContext, span: SourceSpan, value: String) -> Hover {
    Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: doc_links::resolve(&value, ctx.path).into_owned(),
        }),
        range: ctx.source_map.byte_range_to_lsp(span),
    }
}

/// Builds a diagnostic with a namespaced source and stable code.
pub(super) fn diagnostic(
    range: Range,
    severity: DiagnosticSeverity,
    code_value: &str,
    source_value: &str,
    message: String,
) -> Diagnostic {
    Diagnostic {
        range,
        severity: Some(severity),
        code: Some(NumberOrString::String(code_value.to_string())),
        source: Some(source_value.to_string()),
        message,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeMap;
    use std::sync::Arc;

    use lsp_types::{Position, Uri};

    use crate::capabilities::{ClientProfile, HoverMediaProfile};
    use crate::config::DmlsConfig;
    use crate::graph::WorkspaceGraph;
    use crate::providers::ProviderRegistry;
    use crate::source_map::{PositionEncoding, SourceMap};

    #[test]
    fn shell_block_commands_enumerates_body_lines() {
        let text = "# Doc\n\n::shell-block\nrm -rf /tmp/x\necho hi\n::end-block\n";
        let commands = shell_block_commands(text);
        let strings: Vec<&str> = commands.iter().map(|(cmd, _)| cmd.as_str()).collect();
        assert_eq!(strings, vec!["rm -rf /tmp/x", "echo hi"]);
        // Spans point at the trimmed command text in document coordinates.
        for (cmd, span) in &commands {
            assert_eq!(&text[span.clone()], cmd);
        }
    }

    #[test]
    fn shell_block_commands_skips_blank_lines() {
        let text = "::shell-block\n\n  git status\n\n::end-block\n";
        let commands = shell_block_commands(text);
        let strings: Vec<&str> = commands.iter().map(|(cmd, _)| cmd.as_str()).collect();
        assert_eq!(strings, vec!["git status"]);
        // The span excludes the leading indentation.
        assert_eq!(&text[commands[0].1.clone()], "git status");
    }

    #[test]
    fn shell_block_commands_ignores_page_blocks() {
        let text = "::block when=\"true\"\nrm -rf /\n::end-block\n";
        assert!(shell_block_commands(text).is_empty());
    }

    /// A frontmatter lookup that knows no keys.
    fn no_frontmatter(_: &str) -> Option<String> {
        None
    }

    /// A schema lookup that declares no properties.
    fn no_schema(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn ctx_hover_shares_catalog_block_and_appends_compose_note() {
        let descriptor = expressions::ctx_descriptor("packages").unwrap();
        let block = expressions::format_ctx_hover_block(descriptor);
        let markdown = interpolation_hover_markdown("ctx.packages", 0, no_frontmatter, no_schema);
        // The catalog-backed block is the shared formatter's output verbatim —
        // the same bytes the frontmatter `ctx_hover` renders.
        assert!(markdown.contains(&block));
        // The interpolation-specific passive note follows the block, and the
        // hover carries no captured value — `ctx.*` is never evaluated here.
        assert!(markdown.ends_with(
            "The `ctx` variable is evaluated at _compose_ time (rather than now). \
             Declared in `darkmatter/registration/partials/context-variables.yaml`."
        ));
        assert!(!markdown.contains("Static value"));
    }

    #[test]
    fn bare_identifier_matching_ctx_tail_is_frontmatter_not_context() {
        // `today` is a known `ctx.*` tail, but a bare `{{ today }}` is a
        // frontmatter variable (D2 classification rule).
        let markdown = interpolation_hover_markdown(
            "today",
            0,
            |name| (name == "today").then(|| "2026-07-09".to_string()),
            no_schema,
        );
        assert!(markdown.contains("Static value: `2026-07-09` (from frontmatter `today`)"));
        assert!(!markdown.contains("Darkmatter-owned"));
        assert!(!markdown.contains("_compose_ time"));
        // Without a matching frontmatter key it still borrows nothing from the
        // ctx catalog.
        let markdown = interpolation_hover_markdown("today", 0, no_frontmatter, no_schema);
        assert!(!markdown.contains("Darkmatter-owned"));
        assert!(!markdown.contains("_compose_ time"));
    }

    #[test]
    fn unknown_ctx_name_keeps_generic_hover() {
        // An unknown `ctx.<name>` keeps the generic expression hover and does
        // not borrow a similarly named bare frontmatter key's value.
        let markdown = interpolation_hover_markdown(
            "ctx.nope",
            0,
            |name| (name == "nope").then(|| "shadow".to_string()),
            no_schema,
        );
        assert!(markdown.starts_with("**Expression**"));
        assert!(!markdown.contains("Darkmatter-owned"));
        assert!(!markdown.contains("_compose_ time"));
        assert!(!markdown.contains("Static value"));
    }

    #[test]
    fn function_call_hover_renders_catalog_block() {
        // A formatting function.
        let as_csv = expressions::function_descriptor("as_csv").unwrap();
        let markdown = interpolation_hover_markdown("as_csv(items)", 2, no_frontmatter, no_schema);
        assert!(markdown.contains(&expressions::format_function_block(as_csv)));
        // A fallible function's typed signature carries `| error`.
        let markdown = interpolation_hover_markdown("recent_commits(3)", 3, no_frontmatter, no_schema);
        let recent = expressions::function_descriptor("recent_commits").unwrap();
        assert!(markdown.contains(&recent.typed_signature()));
        assert!(markdown.contains("| error"));
        // The two serializers hover with the same catalog-backed block.
        for name in ["as_json", "as_json5"] {
            let descriptor = expressions::function_descriptor(name).unwrap();
            let markdown =
                interpolation_hover_markdown(&format!("{name}(items)"), 2, no_frontmatter, no_schema);
            assert!(
                markdown.contains(&expressions::format_function_block(descriptor)),
                "`{name}` hover should carry its catalog block: {markdown}"
            );
            assert!(markdown.contains(&descriptor.typed_signature()));
            assert!(markdown.contains(&*descriptor.description));
        }
        // An unknown function keeps the generic parsed-expression hover.
        let markdown = interpolation_hover_markdown("mystery(items)", 3, no_frontmatter, no_schema);
        assert!(markdown.starts_with("**Expression**"));
        assert!(!markdown.contains("**`mystery"));
    }

    /// Criterion 57: a call spelled with a registered alias, in any case,
    /// hovers with its canonical's catalog block.
    #[test]
    fn function_call_hover_resolves_an_alias() {
        let block = expressions::format_function_overloads_block(expressions::function_overloads("is_string"));
        for source in ["isString(x)", "isstring(x)", "IS_STRING(x)"] {
            let markdown = interpolation_hover_markdown(source, 2, no_frontmatter, no_schema);
            assert!(markdown.contains(&block), "`{source}` hover: {markdown}");
        }
    }

    #[test]
    fn function_call_hover_resolves_deepest_call_under_cursor() {
        let source = "as_csv(length(items))";
        let inner = source.find("length").unwrap() + 1;
        let markdown = interpolation_hover_markdown(source, inner, no_frontmatter, no_schema);
        let length = expressions::function_descriptor("length").unwrap();
        assert!(markdown.contains(&length.typed_signature()));
        // On the outer name the outer call answers.
        let markdown = interpolation_hover_markdown(source, 1, no_frontmatter, no_schema);
        let as_csv = expressions::function_descriptor("as_csv").unwrap();
        assert!(markdown.contains(&as_csv.typed_signature()));
    }

    #[test]
    fn function_identifier_hover_shows_catalog_block() {
        // Offset 1 is on `s` in the `as_csv` name identifier.
        let as_csv = expressions::function_descriptor("as_csv").unwrap();
        let markdown = interpolation_hover_markdown("as_csv(ctx.packages)", 1, no_frontmatter, no_schema);
        assert!(markdown.contains(&expressions::format_function_block(as_csv)));
        let packages = expressions::ctx_descriptor("packages").unwrap();
        assert!(!markdown.contains(&expressions::format_ctx_hover_block(packages)));
        assert!(!markdown.contains("_compose_ time"));
    }

    #[test]
    fn ctx_variable_inside_function_call_shows_ctx_hover() {
        // Offset 8 is on `t` in `ctx` — the argument, not the name.
        let packages = expressions::ctx_descriptor("packages").unwrap();
        let markdown = interpolation_hover_markdown("as_csv(ctx.packages)", 8, no_frontmatter, no_schema);
        assert!(markdown.contains(&expressions::format_ctx_hover_block(packages)));
        assert!(markdown.contains("_compose_ time"));
        let as_csv = expressions::function_descriptor("as_csv").unwrap();
        assert!(
            !markdown.contains(&expressions::format_function_block(as_csv)),
            "no function hover on an argument: {markdown}"
        );
    }

    #[test]
    fn ctx_hover_surfaces_through_index_access() {
        // `ctx.packages[0]` parses as
        // `Index { base: Variable("ctx.packages"), index: NumberLiteral(0) }` —
        // the lexer keeps the dotted `ctx.packages` as one Variable token, so the
        // ctx variable is the root through index access (D2). The catalog block,
        // the rendered type, and the compose-time note must all surface, with no
        // captured frontmatter value.
        let packages = expressions::ctx_descriptor("packages").unwrap();
        let block = expressions::format_ctx_hover_block(packages);

        // Offset 5 lands on `a` inside `packages` — within the ctx-rooted base.
        let markdown = interpolation_hover_markdown("ctx.packages[0]", 5, no_frontmatter, no_schema);
        assert!(markdown.contains(&block), "catalog block on base: {markdown}");
        assert!(markdown.contains("string[]"), "rendered array type: {markdown}");
        assert!(markdown.contains("_compose_ time"), "compose-time note: {markdown}");
        assert!(!markdown.contains("Static value"), "no captured value: {markdown}");

        // Cursor on the `[` bracket (byte 12) — a structural position of the
        // Index construct rather than the `ctx.packages` text — still resolves to
        // the ctx-rooted expression, confirming the Index-rooted expression is
        // handled end-to-end at the bracket offset.
        let markdown = interpolation_hover_markdown("ctx.packages[0]", 12, no_frontmatter, no_schema);
        assert!(markdown.contains(&block), "catalog block on `[`: {markdown}");
        assert!(markdown.contains("_compose_ time"), "compose-time note on `[`: {markdown}");
    }

    #[test]
    fn ctx_hover_surfaces_through_member_access_chain() {
        // `ctx.packages[0].first` parses as
        // `MemberAccess { base: Index { base: Variable("ctx.packages"), index: 0 },
        //                  name: "first" }` — the postfix dot only follows `]`, so
        // the chain is rooted at the ctx variable (D2).
        let packages = expressions::ctx_descriptor("packages").unwrap();
        let block = expressions::format_ctx_hover_block(packages);

        // Cursor on the `ctx.packages` base (offset 5 on `a`): the catalog block
        // and compose-time note surface.
        let markdown = interpolation_hover_markdown("ctx.packages[0].first", 5, no_frontmatter, no_schema);
        assert!(markdown.contains(&block), "catalog block on base: {markdown}");
        assert!(markdown.contains("string[]"), "rendered array type: {markdown}");
        assert!(markdown.contains("_compose_ time"), "compose-time note: {markdown}");

        // Cursor on the `first` member name (offset 17 on `i`): the deepest
        // sub-expression under the cursor is the MemberAccess node, so
        // `root_identifier` must recurse MemberAccess -> Index -> Variable to
        // reach `ctx.packages`. This is the genuine root-recursion proof through
        // both member-access and index nodes.
        let markdown = interpolation_hover_markdown("ctx.packages[0].first", 17, no_frontmatter, no_schema);
        assert!(markdown.contains(&block), "catalog block on member name: {markdown}");
        assert!(markdown.contains("_compose_ time"), "compose-time note on member name: {markdown}");
    }

    #[test]
    fn frontmatter_variable_inside_function_call_shows_static_value() {
        // Offset 7 is on `i` in `title` — the argument, not the name.
        let markdown = interpolation_hover_markdown(
            "upper(title)",
            7,
            |name| (name == "title").then(|| "Guide".to_string()),
            no_schema,
        );
        assert!(markdown.contains("Static value: `Guide`"));
        let upper = expressions::function_descriptor("upper").unwrap();
        assert!(
            !markdown.contains(&expressions::format_function_block(upper)),
            "no function hover on an argument: {markdown}"
        );
    }

    #[test]
    fn bare_identifier_uses_schema_block_when_unset_in_frontmatter() {
        // A schema-declared property with no static frontmatter value falls back
        // to the effective-schema block (type/constraints/description) — the
        // common "caller-supplied parameter" case where the property is declared
        // in `$schema` but never set in the document's own frontmatter.
        let markdown = interpolation_hover_markdown(
            "spec",
            0,
            no_frontmatter,
            |name| (name == "spec").then(|| "Type: **file**\n\nRequired".to_string()),
        );
        assert!(markdown.starts_with("**Expression**"));
        assert!(markdown.contains("Type: **file**"), "schema block present: {markdown}");
        // The schema details carry no `**`spec`**` heading, so the name renders
        // once (in the `**Expression**` header), never twice.
        assert!(!markdown.contains("**`spec`**"), "no duplicated name heading: {markdown}");
    }

    #[test]
    fn static_frontmatter_value_wins_over_schema_block() {
        // A set frontmatter value takes precedence over the schema block.
        let markdown = interpolation_hover_markdown(
            "spec",
            0,
            |name| (name == "spec").then(|| "draft.md".to_string()),
            |_| Some("Type: **file**".to_string()),
        );
        assert!(markdown.contains("Static value: `draft.md`"));
        assert!(!markdown.contains("Type: **file**"), "schema block suppressed: {markdown}");
    }

    #[test]
    fn parentheses_and_commas_show_no_function_hover() {
        let as_csv = expressions::function_descriptor("as_csv").unwrap();
        let block = expressions::format_function_block(as_csv);
        // Offset 6 = `(`, offset 8 = `,`, offset 11 = `)` in `as_csv(a, b)`.
        for (label, offset) in [("(", 6), (",", 8), (")", 11)] {
            let markdown = interpolation_hover_markdown("as_csv(a, b)", offset, no_frontmatter, no_schema);
            assert!(
                markdown.starts_with("**Expression**"),
                "cursor on {label} keeps the generic hover: {markdown}"
            );
            assert!(
                !markdown.contains(&block),
                "no function docs on {label}: {markdown}"
            );
        }
    }

    #[test]
    fn ctx_completion_derives_detail_and_documentation_from_descriptor() {
        let candidates = interpolation_candidates("ctx.pa", &[]);
        let packages = candidates
            .iter()
            .find(|candidate| candidate.label == "ctx.packages")
            .expect("`ctx.pa` offers `ctx.packages`");
        let descriptor = expressions::ctx_descriptor("packages").unwrap();
        assert_eq!(packages.kind, CompletionItemKind::VARIABLE);
        // D3: the rendered type rides in `detail`, the description in
        // `documentation`, and the inserted text is the fully qualified name.
        assert_eq!(packages.detail.as_deref(), Some("string[]"));
        assert_eq!(packages.documentation.as_deref(), Some(descriptor.description));
        assert_eq!(packages.new_text, "ctx.packages");
        // Removed `*_list` aliases are gone from the catalog, so none is offered.
        assert!(candidates.iter().all(|candidate| !candidate.label.ends_with("_list")));
    }

    #[test]
    fn function_completion_derives_all_fields_from_one_descriptor() {
        let candidates = interpolation_candidates("len", &[]);
        let length = candidates
            .iter()
            .find(|candidate| candidate.new_text == "length")
            .expect("`len` offers `length`");
        let descriptor = expressions::function_descriptor("length").unwrap();
        assert_eq!(length.kind, CompletionItemKind::FUNCTION);
        // D4: untyped signature label, typed-signature detail, description
        // documentation, bare-name insertion (no snippet, no parentheses).
        assert_eq!(*length.label, *descriptor.signature);
        assert_eq!(length.detail, Some(descriptor.typed_signature()));
        assert_eq!(length.documentation.as_deref(), Some(&*descriptor.description));
        assert!(!length.new_text.contains('('));
    }

    #[test]
    fn all_formatting_functions_present_with_fallible_error_detail() {
        let candidates = interpolation_candidates("", &[]);
        for name in [
            "as_csv",
            "as_tsv",
            "as_space_separated",
            "as_line_separated",
            "as_unordered_list",
            "as_ordered_list",
            "as_json",
            "as_json5",
        ] {
            assert!(
                candidates.iter().any(|candidate| candidate.new_text == name),
                "formatting function `{name}` missing from completion"
            );
        }
        // At least one fallible function's `detail` carries the `| error` suffix.
        let recent = candidates
            .iter()
            .find(|candidate| candidate.new_text == "recent_commits")
            .unwrap();
        assert!(recent.detail.as_deref().unwrap().ends_with("| error"));
    }

    #[test]
    fn completion_matching_is_prefix_based_and_case_sensitive() {
        let keys = vec!["title".to_string()];
        // Frontmatter keys remain available alongside `ctx.*` and functions.
        let candidates = interpolation_candidates("ti", &keys);
        assert!(candidates
            .iter()
            .any(|candidate| candidate.label == "title" && candidate.kind == CompletionItemKind::FIELD));
        // Case-sensitive: an uppercase partial matches no key, `ctx.*`
        // variable, or canonical name. Only a function alias matches without
        // regard to case, as dispatch does (`Ti` reaches `titlecase`), and it
        // offers the canonical.
        assert!(interpolation_candidates("CTX.", &keys).is_empty());
        let upper = interpolation_candidates("Ti", &keys);
        assert!(!upper.is_empty());
        assert!(upper
            .iter()
            .all(|candidate| candidate.kind == CompletionItemKind::FUNCTION && candidate.new_text == "title_case"));
    }

    #[test]
    fn period_outside_open_interpolation_offers_nothing() {
        // The `completion` router only reaches interpolation candidates through
        // `completion_partial`, whose open-interpolation guard rejects both a
        // period in plain prose and one after a closed `{{ … }}`.
        let prose = "plain prose ctx.";
        assert!(expressions::completion_partial(prose, prose.len()).is_none());
        let closed = "x {{ a }} ctx.";
        assert!(expressions::completion_partial(closed, closed.len()).is_none());
    }

    #[test]
    fn literal_provider_diagnostics_and_hover_respect_utf16_and_body_boundary() {
        let text = "---\nexample: '{{{ frontmatter }}}'\n---\n\n😀 See {{{ > invalid }}} here.\n";
        let uri: Uri = "file:///literal.md".parse().unwrap();
        let path = Path::new("/literal.md");
        let source_map = SourceMap::new(
            uri.clone(),
            7,
            PositionEncoding::Utf16,
            Arc::from(text),
        );
        let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
        let config = DmlsConfig::default();
        let profile = ClientProfile {
            client_name: None,
            client_version: None,
            position_encoding: PositionEncoding::Utf16,
            supports_resource_operations: false,
            supports_change_annotations: false,
            supports_code_action_resolve: false,
            supports_completion_resolve: false,
            resolve_provides_text_edit: false,
            supports_snippets: false,
            client_watches_files: false,
            needs_watch_fallback: false,
            supports_relative_watch_patterns: false,
            supports_file_operations: false,
            supports_workspace_configuration: false,
            supports_semantic_tokens: false,
            supports_semantic_tokens_refresh: false,
            supports_folding: false,
            folding_line_only: false,
            supports_selection_range: false,
            supports_linked_editing: false,
            supports_work_done_progress: false,
            hover_format: lsp_types::MarkupKind::Markdown,
            hover_media: HoverMediaProfile::default(),
            helix_one_char_selection_is_empty: false,
        };
        let ctx = DocumentContext {
            events: None,
            uri: &uri,
            path,
            text,
            source_map: &source_map,
            graph: &graph,
            doc_id: None,
            config: &config,
            profile: &profile,
            overlay: None,
            resolution: &crate::context::test_support::resolution_for(path),
            host: None,
        };
        let registry = ProviderRegistry::with_substrate();

        let diagnostics = registry.diagnostics(&ctx);
        assert!(
            diagnostics.iter().all(|diagnostic| !matches!(
                &diagnostic.code,
                Some(NumberOrString::String(code)) if code.starts_with("dm.expression.")
            )),
            "literal produced expression diagnostics: {diagnostics:#?}"
        );

        let frontmatter_cursor = text.find("frontmatter").unwrap();
        assert!(
            crate::providers::dsl::hover(&ctx, frontmatter_cursor).is_none(),
            "DSL literal hover must not cross the frontmatter/body boundary"
        );

        let literal_start = text.find("{{{ > invalid }}}").unwrap();
        let cursor = source_map
            .lsp_to_byte(Position::new(4, 13))
            .expect("UTF-16 cursor inside the body literal");
        let hover = registry.hover(&ctx, cursor).expect("literal hover");
        assert_eq!(
            hover.range,
            source_map.byte_range_to_lsp(literal_start..literal_start + "{{{ > invalid }}}".len())
        );
        assert_eq!(hover.range.unwrap().start, Position::new(4, 7));
        match hover.contents {
            HoverContents::Markup(MarkupContent { kind, value }) => {
                assert_eq!(kind, MarkupKind::Markdown);
                assert!(value.contains("**Interpolation literal**"));
                assert!(value.contains("`{{ > invalid }}`"));
                assert!(value.contains("not interpolated"));
            }
            other => panic!("literal hover must use Markdown markup, got {other:?}"),
        }
    }

    #[test]
    fn literal_provider_hover_safely_preserves_backticks_multiline_and_unicode() {
        let text = "Backticks: {{{ use `x` and ``y`` }}}\n\nMultiline: {{{ first\nsecond }}}\n\nUnicode: {{{ café 😀 東京 }}}\n";
        let uri: Uri = "file:///literal-content.md".parse().unwrap();
        let path = Path::new("/literal-content.md");
        let source_map = SourceMap::new(
            uri.clone(),
            8,
            PositionEncoding::Utf16,
            Arc::from(text),
        );
        let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
        let config = DmlsConfig::default();
        let profile = ClientProfile {
            client_name: None,
            client_version: None,
            position_encoding: PositionEncoding::Utf16,
            supports_resource_operations: false,
            supports_change_annotations: false,
            supports_code_action_resolve: false,
            supports_completion_resolve: false,
            resolve_provides_text_edit: false,
            supports_snippets: false,
            client_watches_files: false,
            needs_watch_fallback: false,
            supports_relative_watch_patterns: false,
            supports_file_operations: false,
            supports_workspace_configuration: false,
            supports_semantic_tokens: false,
            supports_semantic_tokens_refresh: false,
            supports_folding: false,
            folding_line_only: false,
            supports_selection_range: false,
            supports_linked_editing: false,
            supports_work_done_progress: false,
            hover_format: lsp_types::MarkupKind::Markdown,
            hover_media: HoverMediaProfile::default(),
            helix_one_char_selection_is_empty: false,
        };
        let ctx = DocumentContext {
            events: None,
            uri: &uri,
            path,
            text,
            source_map: &source_map,
            graph: &graph,
            doc_id: None,
            config: &config,
            profile: &profile,
            overlay: None,
            resolution: &crate::context::test_support::resolution_for(path),
            host: None,
        };
        let registry = ProviderRegistry::with_substrate();
        let hover_value = |literal: &str| {
            let cursor = text.find(literal).unwrap() + 3;
            let hover = registry.hover(&ctx, cursor).expect("literal hover");
            match hover.contents {
                HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value,
                }) => value,
                other => panic!("literal hover must use Markdown markup, got {other:?}"),
            }
        };

        let backticks = hover_value("{{{ use `x` and ``y`` }}}");
        assert!(backticks.contains("```{{ use `x` and ``y`` }}```"));

        let multiline = hover_value("{{{ first\nsecond }}}");
        assert!(multiline.contains("```\n{{ first\nsecond }}\n```"));

        let unicode = hover_value("{{{ café 😀 東京 }}}");
        assert!(unicode.contains("`{{ café 😀 東京 }}`"));
    }

    #[test]
    fn literal_hover_markdown_identifies_span_and_composed_output() {
        let markdown = literal_hover_markdown(" name ");
        assert!(markdown.contains("**Interpolation literal**"));
        assert!(markdown.contains("`{{ name }}`"));
        assert!(markdown.contains("not interpolated"));
    }

    #[test]
    fn literal_hover_markdown_preserves_content_with_inner_expression() {
        let markdown = literal_hover_markdown(" {{ x }} ");
        assert!(markdown.contains("**Interpolation literal**"));
        assert!(markdown.contains("`{{ {{ x }} }}`"));
        assert!(markdown.contains("not interpolated"));
    }

    /// A `ClientProfile` with every gate off — enough for the pure lowering
    /// tests, which read none of them.
    fn bare_profile() -> ClientProfile {
        ClientProfile {
            client_name: None,
            client_version: None,
            position_encoding: PositionEncoding::Utf16,
            supports_resource_operations: false,
            supports_change_annotations: false,
            supports_code_action_resolve: false,
            supports_completion_resolve: false,
            resolve_provides_text_edit: false,
            supports_snippets: false,
            client_watches_files: false,
            needs_watch_fallback: false,
            supports_relative_watch_patterns: false,
            supports_file_operations: false,
            supports_workspace_configuration: false,
            supports_semantic_tokens: false,
            supports_semantic_tokens_refresh: false,
            supports_folding: false,
            folding_line_only: false,
            supports_selection_range: false,
            supports_linked_editing: false,
            supports_work_done_progress: false,
            hover_format: lsp_types::MarkupKind::Markdown,
            hover_media: HoverMediaProfile::default(),
            helix_one_char_selection_is_empty: false,
        }
    }

    #[test]
    fn text_edit_item_carries_eager_edit_and_markdown_documentation() {
        let text = "hello {{ ctx.pa";
        let uri: Uri = "file:///t.md".parse().unwrap();
        let source_map = SourceMap::new(
            uri.clone(),
            1,
            PositionEncoding::Utf16,
            text.into(),
        );
        let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
        let config = DmlsConfig::default();
        let profile = bare_profile();
        let ctx = DocumentContext {
            events: None,
            uri: &uri,
            path: Path::new("/t.md"),
            text,
            source_map: &source_map,
            graph: &graph,
            doc_id: None,
            config: &config,
            profile: &profile,
            overlay: None,
            resolution: &crate::context::test_support::resolution_for("/t.md"),
            host: None,
        };
        let token_start = text.find("ctx.pa").unwrap();
        let item = text_edit_item(
            &ctx,
            token_start,
            text.len(),
            CompletionCandidate {
                label: "ctx.packages".to_string(),
                new_text: "ctx.packages".to_string(),
                kind: CompletionItemKind::VARIABLE,
                detail: Some("string[]".to_string()),
                documentation: Some("All package names.".to_string()),
            },
        )
        .unwrap();
        // The eager `textEdit` replaces exactly the typed token.
        let Some(CompletionTextEdit::Edit(edit)) = item.text_edit else {
            panic!("expected an eager text edit");
        };
        assert_eq!(edit.new_text, "ctx.packages");
        assert_eq!(edit.range.start.character as usize, token_start);
        assert_eq!(edit.range.end.character as usize, text.len());
        // Documentation is eager Markdown, not deferred to resolve.
        let Some(Documentation::MarkupContent(content)) = item.documentation else {
            panic!("expected eager Markdown documentation");
        };
        assert_eq!(content.kind, MarkupKind::Markdown);
        assert_eq!(content.value, "All package names.");
        assert_eq!(item.detail.as_deref(), Some("string[]"));
    }
}
