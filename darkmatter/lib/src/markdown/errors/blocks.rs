//! Leaf-block helper constructors for [`MarkdownError`] variants.
//!
//! These helpers build fully configured [`StatusBlock`] values for the
//! `MarkdownError` variants whose inner error type does not (or cannot)
//! implement [`BlockError`] directly — typically foreign `std`/third-party
//! error types such as [`std::io::Error`], [`reqwest::Error`], and
//! [`serde_json::Error`].
//!
//! Helpers live in their own module so they can be unit-tested in isolation
//! and swapped as the error surface evolves.
//!
//! [`MarkdownError`]: crate::markdown::MarkdownError
//! [`BlockError`]: biscuit_terminal::errors::BlockError
//! [`StatusBlock`]: biscuit_terminal::components::status_block::StatusBlock

use biscuit_file::YamlParseError;
use biscuit_terminal::components::prose::{LineBreaks, Prose};
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use biscuit_terminal::errors::{ErrorHeader, SourceContext, StatusBlockExt, YamlKeyPath};
use renderable::markdown::code_span;

use crate::markdown::compose::expression::file_suggestions::DEFAULT_MAX_SUGGESTIONS;
use crate::markdown::compose::expression::{
    Expr, ExpressionError, FileRefFailure, parse, suggest_sibling_files,
};
use crate::markdown::highlighting::highlight_yaml_lines;
use simplified_schema::{ValidationProblem, ValidationProblemKind};
use crate::markdown::types::{AuthoredSpan, SourceRef};

/// The remedies [`MarkdownError::remedy`](crate::markdown::MarkdownError::remedy)
/// gives its leaf failures, which their blocks show as their hint.
pub(crate) const FILE_LOAD_REMEDY: &str = "confirm the path exists and your process has permission to read it";
pub(crate) const URL_FETCH_REMEDY: &str = "verify the URL is reachable and that any required auth headers are set";
pub(crate) const LIFECYCLE_CALL_REMEDY: &str =
    "write the action as one call of its lifecycle verb, with the arguments that verb takes";
pub(crate) const FENCE_MISMATCH_REMEDY: &str = "use exactly three dashes (`---`) for Markdown frontmatter fences";
pub(crate) const FRONTMATTER_PARSE_REMEDY: &str = "check the YAML between the leading `---` markers for syntax errors";
pub(crate) const FRONTMATTER_MERGE_REMEDY: &str = "review the frontmatter merge strategy for conflicting keys";
pub(crate) const FRONTMATTER_TEXT_EDIT_REMEDY: &str = "edit the frontmatter text by hand";
pub(crate) const THEME_LOAD_REMEDY: &str = "use `md --list-themes` to see available theme names";
pub(crate) const AST_PARSE_REMEDY: &str = "the document is not well-formed GFM markdown — check the reported location";
pub(crate) const INVALID_LINE_RANGE_REMEDY: &str = "line ranges are 1-based and must satisfy `start <= end` within the file";
pub(crate) const SERIALIZATION_REMEDY: &str = "check the input for invalid JSON tokens or unsupported types";
pub(crate) const TRANSFORM_REMEDY: &str = "review the transform pipeline inputs and any configured rules";
pub(crate) const BLOCKED_DIAGNOSTICS_REMEDY: &str =
    "these warnings fail the command because its policy denies them; fix them, or narrow the denial";
pub(crate) const CALLER_FILE_CLASSIFICATION_REMEDY: &str = "make this property's eager `file(eager)` declaration \
     unconditional in the baseline or document schema, or remove the frontmatter dependency on it";
pub(crate) const MALFORMED_STORED_HASH_REMEDY: &str =
    "fix or remove the `hash` frontmatter property, or rerun `md hash --save` to rewrite it";
pub(crate) const MALFORMED_DISCLOSURE_REMEDY: &str = "disclosure blocks need `::disclosure`, `::details`, and \
     `::end-disclosure`; the summary must contain only phrasing content";
pub(crate) const PARAMETER_BINDING_REMEDY: &str =
    "use `file(eager)` when the reference needs filesystem search or recursive matching";
pub(crate) const SETTER_REMEDY: &str =
    "correct the `key=value` setter argument so its path and value fit the document's schema";
pub(crate) const STRICT_RENDER_REMEDY: &str =
    "rewrite the content strict rendering rejects, or render without strict mode";
pub(crate) const PAGE_FEATURE_REMEDY: &str =
    "remove the page feature the message names, or render to a target that supports it";
/// The hint of a schema preparation failure whose error has none of its own.
const SCHEMA_PREPARATION_REMEDY: &str =
    "check that the document's `$schema` (or the baseline schema) is well-formed and resolvable";

/// Build the [`StatusBlock`] for [`MarkdownError::FileLoad`].
pub(crate) fn file_load_block(source: &std::io::Error) -> StatusBlock {
    let kind = format!("{:?}", source.kind());
    let body = format!(
        "<dim>I/O:</dim> <b>{}</b>\n<dim>Kind:</dim> {}",
        source, kind
    );
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "file load failed"))
        .body(Prose::new(body).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(FILE_LOAD_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::UrlFetch`].
pub(crate) fn url_fetch_block(source: &reqwest::Error) -> StatusBlock {
    let url = source
        .url()
        .map(|u| u.to_string())
        .unwrap_or_else(|| "<unknown>".to_string());

    let status = source
        .status()
        .map(|s| format!("HTTP {s}"))
        .unwrap_or_else(|| "(no response)".to_string());

    let body = format!("<dim>URL:</dim> <cyan>{url}</cyan>\n<dim>Status:</dim> {status}\n{source}");

    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "URL fetch failed"))
        .body(Prose::new(body).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(URL_FETCH_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::FrontmatterFenceMismatch`].
///
/// Highlights the offending delimiter line in the source document so the user
/// sees exactly which fence is malformed and where to apply the fix.
pub(crate) fn frontmatter_fence_mismatch_block(
    ctx: SourceContext,
    found: &str,
    line: usize,
) -> StatusBlock {
    let mut body = Vec::new();

    if ctx.display != std::path::Path::new("unknown") {
        body.push(ctx.linked_path_prose());
    }

    body.push(Prose::new(format!(
        "<dim>Fence:</dim> <b>{}</b> on line {}",
        Prose::escape_text(found),
        line
    )));

    body.push(Prose::new("Frontmatter fence mismatch here:"));
    body.push(frontmatter_excerpt_prose(&ctx, line, 1));

    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new(
            "MarkdownError",
            "frontmatter fence mismatch",
        ))
        .body(body)
        .hint(super::remedy_hint(FENCE_MISMATCH_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::FrontmatterParse`].
///
/// When `serde_yaml_ng` reports a [`Location`](serde_yaml_ng::Location), the
/// body includes a one-line snippet of the offending YAML so users can see
/// exactly which line broke parsing without re-running the command.
pub(crate) fn frontmatter_parse_block(ctx: SourceContext, source: &YamlParseError) -> StatusBlock {
    let location = source.location();

    let mut body = Vec::new();

    // Name the offending file when the context carries a real path (loads from
    // disk do; in-memory/stdin parses leave it as "unknown"). Directory hashing
    // hashes many files, so identifying which one failed is the actionable bit.
    if ctx.display != std::path::Path::new("unknown") {
        body.push(ctx.linked_path_prose());
    }

    body.push(Prose::new(format!("<dim>YAML:</dim> {source}")));

    if let Some(loc) = location {
        body.push(Prose::new("Frontmatter parsing failed here:"));
        body.push(frontmatter_excerpt_prose(
            &ctx,
            frontmatter_doc_line(&ctx, loc.line()),
            1,
        ));
    }

    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new(
            "MarkdownError",
            "frontmatter parse failed",
        ))
        .body(body)
        .hint(super::remedy_hint(FRONTMATTER_PARSE_REMEDY))
}

/// Translate a `serde_yaml_ng` error line into a 1-based line in the full
/// source document.
///
/// `serde_yaml_ng` reports the line relative to the YAML it was handed — the
/// text *between* the `---` markers, with the opening delimiter already
/// stripped. When the context's content includes that delimiter (the on-disk
/// load path), the excerpt numbers lines document-absolutely, so the
/// YAML-relative line must be shifted past the opening `---`. When no
/// frontmatter delimiters are detected (e.g. a bare-YAML context), the reported
/// line already addresses the right content line and is returned unchanged.
fn frontmatter_doc_line(ctx: &SourceContext, yaml_line: usize) -> usize {
    match ctx.frontmatter.as_ref() {
        Some(range) => {
            let opening_delim_line = ctx.content[..range.start]
                .bytes()
                .filter(|&b| b == b'\n')
                .count()
                + 1;
            opening_delim_line + yaml_line
        }
        None => yaml_line,
    }
}

/// Render a syntax-highlighted, gutter-numbered excerpt centered on `line`
/// (1-based, document-absolute) with `context` lines above and below.
///
/// The offending line carries a leading `>` gutter marker. YAML content is
/// highlighted through [`highlight_yaml_lines`] — a lexical highlighter that
/// tolerates the malformed input that produced the error — then escaped so
/// literal `<`, `{`, etc. in the source render verbatim instead of being parsed
/// as Prose markup ([`Prose::escape_text`] passes the highlighter's ANSI
/// sequences through untouched). Falls back to unstyled text when the
/// highlighter does not return one line per input line.
fn frontmatter_excerpt_prose(ctx: &SourceContext, line: usize, context: usize) -> Prose {
    use std::fmt::Write as _;

    let lines: Vec<&str> = ctx.content.lines().collect();
    let total = lines.len();
    let start = line.saturating_sub(context + 1).min(total);
    let end = (line + context).min(total);
    let gutter_width = end.to_string().len();

    let window = &lines[start..end];
    let highlighted = highlight_yaml_lines(&window.join("\n"));
    let use_highlight = highlighted.len() == window.len();

    let mut buf = String::new();
    for (idx, raw) in window.iter().enumerate() {
        let n = start + idx + 1;
        let marker = if n == line { ">" } else { " " };
        let content = if use_highlight {
            Prose::escape_text(&highlighted[idx])
        } else {
            Prose::escape_text(raw)
        };
        let _ = writeln!(buf, "<dim>{marker} {n:>gutter_width$} │</dim> {content}");
    }

    Prose::new(buf.trim_end_matches('\n').to_string()).with_line_breaks(LineBreaks::Hard)
}

/// Build the [`StatusBlock`] for [`MarkdownError::FrontmatterMerge`].
pub(crate) fn frontmatter_merge_block(message: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new(
            "MarkdownError",
            "frontmatter merge failed",
        ))
        .body(Prose::new(message.to_string()).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(FRONTMATTER_MERGE_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::ThemeLoad`].
pub(crate) fn theme_load_block(message: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "theme load failed"))
        .body(Prose::new(message.to_string()).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(THEME_LOAD_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::AstParse`].
pub(crate) fn ast_parse_block(message: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "AST parse failed"))
        .body(Prose::new(message.to_string()).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(AST_PARSE_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::InvalidLineRange`].
pub(crate) fn invalid_line_range_block(message: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "invalid line range"))
        .body(Prose::new(message.to_string()).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(INVALID_LINE_RANGE_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::Serialization`].
pub(crate) fn serialization_block(source: &serde_json::Error) -> StatusBlock {
    let body = format!(
        "{source}\n<dim>Position:</dim> line {}, column {}",
        source.line(),
        source.column()
    );
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "serialization failed"))
        .body(Prose::new(body).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(SERIALIZATION_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::Transform`].
pub(crate) fn transform_block(message: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "transform failed"))
        .body(Prose::new(message.to_string()).with_line_breaks(LineBreaks::Hard))
}

/// Build the block for [`MarkdownError::LifecycleCall`](crate::markdown::MarkdownError::LifecycleCall).
pub(crate) fn lifecycle_call_block(message: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "lifecycle call refused"))
        .body(Prose::new(message.to_string()).with_line_breaks(LineBreaks::Hard))
}

/// Build the policy stop with each warning's own details and code.
pub(crate) fn blocked_diagnostics_block(blocking: &[crate::markdown::compose::ComposeWarning]) -> StatusBlock {
    let rows: Vec<String> = blocking
        .iter()
        .map(|warning| warning.terminal_markup(None, true))
        .collect();
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "blocking diagnostics"))
        .body(Prose::new(rows.join("\n")).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(BLOCKED_DIAGNOSTICS_REMEDY))
}

/// Build the block for unstable caller file typing.
pub(crate) fn caller_file_classification_changed_block(property: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new(
            "MarkdownError",
            "caller file parameter typing changed",
        ))
        .body(format!(
            "The caller-supplied <inverse>{}</inverse> property changed file modes after frontmatter expressions had begun.",
            Prose::escape_text(property)
        ))
        .hint(super::remedy_hint(CALLER_FILE_CLASSIFICATION_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::Interpolation`].
///
/// The headline and hint are derived from the typed `cause` (never the mechanism
/// word "interpolation"), so the author sees the real problem — an invalid file
/// path, an unknown function — rather than the layer that surfaced it. The scope
/// (`key`, `expression`) names where the failing expression lives, and `source`
/// supplies the on-disk locus: an OSC8 link to the prompt file
/// ([`SourceRef::OnDisk`]), plus the authored line and column when the
/// expression is located ([`SourceRef::OnDiskSpan`]), then a focused
/// `$schema`/key excerpt for a frontmatter key or a numbered excerpt around a
/// body line — or the resolved text plus origin key for the late-binding path
/// ([`SourceRef::Effective`]). A glob-reference cause (`find_files()`) ends
/// with the `failure: <class>` row every file-reference failure carries.
///
/// [`MarkdownError::Interpolation`]: crate::markdown::MarkdownError::Interpolation
pub(crate) fn interpolation_block(
    key: Option<&str>,
    expression: &str,
    source: &SourceRef,
    cause: &ExpressionError,
) -> StatusBlock {
    let scope = match key {
        Some(k) => format!(
            "The <inverse>{}</inverse> frontmatter property",
            Prose::escape_text(k)
        ),
        None => "A document expression".to_string(),
    };

    // A refused host was reported as a generic evaluation failure before it
    // was typed, and still renders as one. A contract import renders like the
    // data file it belongs to.
    let file_reference = cause.file_reference_diagnostic().filter(|diagnostic| {
        !matches!(diagnostic.kind, FileRefFailure::RemoteDenied | FileRefFailure::RemoteNeedsApproval)
    });
    let hint = super::remedy_hint(&interpolation_remedy(cause));
    match cause {
        // The callback is where the inner failure ran; its remedy is the
        // inner failure's.
        ExpressionError::Callback { function, position, source: inner } => {
            interpolation_block(key, expression, source, inner)
                .prepend_body_line(Prose::new(format!("<dim>Callback:</dim> {}", Prose::escape_text(&format!("{function}[{position}]")))))
        }
        _ if let Some(diagnostic) = file_reference => {
            let headline = match diagnostic.kind {
                FileRefFailure::RemoteNotEnabled => "remote reference not enabled",
                _ => "invalid file path",
            };

            let mut body: Vec<Prose> = Vec::new();
            body.push(Prose::new(format!(
                "{scope} references the file <orange>{}</orange>, which could not be resolved.",
                Prose::escape_text(&diagnostic.reference)
            )));

            // Source locus: an OSC8-linked prompt file and a focused excerpt for
            // the on-disk path, or the resolved text + origin key for late
            // binding (DM2 event-time resolution has no stable file region).
            match source {
                SourceRef::OnDisk(_) | SourceRef::OnDiskSpan { .. } | SourceRef::Supplied { .. } => {
                    push_on_disk_locus(&mut body, key, expression, source);
                }
                SourceRef::Effective {
                    rendered,
                    origin_key,
                } => {
                    if let Some(origin) = origin_key {
                        body.push(Prose::new(format!(
                            "<dim>Resolved from:</dim> <inverse>{}</inverse>",
                            Prose::escape_text(origin)
                        )));
                    }
                    body.push(Prose::new(format!(
                        "<dim>Expression:</dim> {}",
                        code_span(rendered)
                    )));
                }
            }

            // Did-you-mean: for a *missing* (not malformed/remote) reference, rank
            // the siblings of the expected path against its leaf name. Computed
            // here at render time only — the hot eval loop never touches disk.
            if let Some(hint) = diagnostic.glob_hint() {
                body.push(Prose::new(format!("<dim>hint:</dim> {hint}")));
            }
            if matches!(diagnostic.kind, FileRefFailure::NotFound) {
                let expected = diagnostic.cwd.join(&diagnostic.reference);
                let suggestions = suggest_sibling_files(&expected, DEFAULT_MAX_SUGGESTIONS);
                if !suggestions.is_empty() {
                    let mut hint = String::from("<b>Did you mean?</b>");
                    for suggestion in suggestions {
                        hint.push_str(&format!(
                            "\n- <green>{}</green>",
                            Prose::escape_text(&suggestion)
                        ));
                    }
                    body.push(Prose::new(hint).with_line_breaks(LineBreaks::Hard));
                }
            }
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("MarkdownError", headline))
                .body(body)
                .hint(hint)
        }
        ExpressionError::ContextNotCaptured { .. }
        | ExpressionError::ContextProjectionInvariant { .. } => {
            let mut body = vec![Prose::new(format!(
                "{scope} failed to evaluate <dim>{}</dim>:\n\n{}",
                code_span(expression),
                Prose::escape_text_outside_code_spans(&cause.to_string())
            ))];
            match source {
                SourceRef::OnDisk(ctx) if ctx.display != std::path::Path::new("unknown") => {
                    body.push(Prose::new("Defined in:"));
                    body.push(ctx.linked_path_prose());
                }
                SourceRef::OnDiskSpan { context, span } => {
                    push_authored_position(&mut body, context, span);
                    if key.is_none() {
                        body.push(context.excerpt_prose(span.line(), 2, "markdown"));
                    }
                }
                SourceRef::Supplied { .. } => push_on_disk_locus(&mut body, key, expression, source),
                _ => {}
            }
            let headline = match cause {
                ExpressionError::ContextNotCaptured { .. } => "runtime context not captured",
                _ => "runtime context projection invariant",
            };
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("MarkdownError", headline))
                .body(body)
                .hint(hint)
        }
        ExpressionError::MalformedLiteralToken(reason) => {
            let mut body = vec![Prose::new(format!(
                "{scope} holds <dim>{}</dim>, which is not a valid literal token:\n\n{}",
                code_span(expression),
                Prose::escape_text_outside_code_spans(&reason.to_string())
            ))];
            push_on_disk_locus(&mut body, key, expression, source);
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("MarkdownError", "malformed literal token"))
                .body(body)
                .hint(hint)
        }
        other => {
            let mut body = vec![Prose::new(format!(
                "{scope} failed to evaluate <dim>{}</dim>:\n\n{}",
                code_span(expression),
                Prose::escape_text_outside_code_spans(&other.to_string())
            ))];
            push_on_disk_locus(&mut body, key, expression, source);
            if let ExpressionError::GlobReference { source, .. } = other {
                body.push(crate::markdown::errors::resolution_failure_row(source.resolution_failure()));
            }
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("MarkdownError", "interpolation failed"))
                .body(body)
                .hint(hint)
        }
    }
}

/// The remedy of an interpolation failure with `cause`: the hint of its
/// block ([`interpolation_block`]) and of its record alike.
pub(crate) fn interpolation_remedy(cause: &ExpressionError) -> String {
    let file_reference = cause.file_reference_diagnostic().filter(|diagnostic| {
        !matches!(diagnostic.kind, FileRefFailure::RemoteDenied | FileRefFailure::RemoteNeedsApproval)
    });
    match cause {
        ExpressionError::Callback { source, .. } => interpolation_remedy(source),
        _ if file_reference.is_some() => "confirm the path is correct, or guard an optional reference with \
             `file_exists(...)` so a missing file is not treated as an error"
            .to_string(),
        ExpressionError::ContextNotCaptured { .. } => "composition reads `ctx.*` only from the request's captured \
             context and never captures a group on demand"
            .to_string(),
        ExpressionError::ContextProjectionInvariant { .. } => {
            "this is a Darkmatter bug; please report it with the variable name".to_string()
        }
        ExpressionError::MalformedLiteralToken(_) => "a literal token stores one string as data and is written by \
             tools, not by hand. Restore the value the tool wrote, or replace the whole token with ordinary text"
            .to_string(),
        _ => "review the expression and the values it references".to_string(),
    }
}

/// Appends the on-disk locus of a failing expression: the linked file, the
/// authored line and column when known ([`SourceRef::OnDiskSpan`]), and an
/// excerpt — of the receiving frontmatter key for a keyed error, else of the
/// authored body line. A [`SourceRef::Supplied`] value names who supplied it
/// instead of the document, and a late-binding [`SourceRef::Effective`] source
/// has no locus and adds nothing.
fn push_on_disk_locus(
    body: &mut Vec<Prose>,
    key: Option<&str>,
    expression: &str,
    source: &SourceRef,
) {
    match source {
        SourceRef::OnDisk(ctx) => {
            if ctx.display != std::path::Path::new("unknown") {
                body.push(Prose::new("Defined in:"));
                body.push(ctx.linked_path_prose());
            }
            // A body expression has no frontmatter region to excerpt.
            if key.is_some() {
                let excerpt = ctx.focused_yaml_excerpt(&involved_keys(key, expression));
                if !excerpt.content().is_empty() {
                    body.push(excerpt);
                }
            }
        }
        SourceRef::OnDiskSpan { context, span } => {
            push_authored_position(body, context, span);
            if key.is_some() {
                let excerpt = context.focused_yaml_excerpt(&involved_keys(key, expression));
                if !excerpt.content().is_empty() {
                    body.push(excerpt);
                }
            } else {
                body.push(context.excerpt_prose(span.line(), 2, "markdown"));
            }
        }
        SourceRef::Supplied { supplier } => {
            body.push(Prose::new(format!(
                "The value came from {}, not from the document.",
                Prose::escape_text_outside_code_spans(&supplier.noun)
            )));
        }
        SourceRef::Effective { .. } => {}
    }
}

/// Appends the linked file and the authored line and column of a located
/// expression.
fn push_authored_position(body: &mut Vec<Prose>, context: &SourceContext, span: &AuthoredSpan) {
    body.push(Prose::new("Defined in:"));
    body.push(context.linked_path_prose());
    body.push(Prose::new(format!(
        "Expression at line: {}, column: {}",
        span.line(),
        span.column()
    )));
}

/// The frontmatter keys the focused excerpt should surface for an interpolation
/// failure: the receiving key plus every frontmatter variable root the failing
/// expression references (e.g. the `spec` argument of `frontmatter(spec, …)`).
///
/// Each involved key is offered both bare (a top-level property) and nested
/// under a `$schema` parent (the spec's reference shape, where `spec` and
/// `iteration` live under `$schema:`). [`SourceContext::focused_yaml_excerpt`]
/// unions whichever paths resolve and falls back to the whole block when none
/// do, so offering both candidate shapes is safe — an unresolved path simply
/// contributes nothing.
fn involved_keys(key: Option<&str>, expression: &str) -> Vec<YamlKeyPath> {
    let mut names: Vec<String> = Vec::new();
    if let Some(k) = key {
        names.push(k.to_string());
    }
    if let Ok(expr) = parse(expression) {
        collect_frontmatter_roots(&expr, &mut names);
    }
    names.sort();
    names.dedup();

    let mut paths = Vec::with_capacity(names.len() * 2);
    for name in names {
        paths.push(YamlKeyPath::new([name.clone()]));
        paths.push(YamlKeyPath::new(["$schema".to_string(), name]));
    }
    paths
}

/// Pushes the root segment of every frontmatter `Expr::Variable` onto `names`,
/// skipping `ctx.*`/`env.*` (which resolve from the runtime context, not the
/// frontmatter block the excerpt slices) and bare `fm` (a whole-object
/// snapshot that names no one key). `fm.<key>` and a literal `fm['<key>']`
/// name the same key as bare `<key>`.
fn collect_frontmatter_roots(expr: &Expr, names: &mut Vec<String>) {
    use crate::markdown::compose::expression::{AccessStep, static_access_reads};
    for read in static_access_reads(expr) {
        let path = read.variable;
        let explicit = path.starts_with("fm.") || path == "fm";
        let root = if path == "fm" {
            match read.steps.first() {
                Some(AccessStep::Key(key) | AccessStep::Member(key)) => *key,
                _ => continue,
            }
        } else {
            path.strip_prefix("fm.").unwrap_or(path).split('.').next().unwrap_or(path)
        };
        if root.is_empty() { continue; }
        if !explicit && (path.starts_with("ctx.") || path.starts_with("env.")) { continue; }
        names.push(root.to_string());
    }
}

/// Build the [`StatusBlock`] for [`MarkdownError::RenderTree`].
pub(crate) fn render_tree_block(message: &str) -> StatusBlock {
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "render failed"))
        .body(Prose::new(message.to_string()).with_line_breaks(LineBreaks::Hard))
}

/// Build the [`StatusBlock`] for [`MarkdownError::MalformedStoredHash`].
pub(crate) fn malformed_stored_hash_block(property: &str, reason: &str) -> StatusBlock {
    let body = format!(
        "<dim>Property:</dim> <inverse>{}</inverse>\n{}",
        Prose::escape_text(property),
        Prose::escape_text_outside_code_spans(reason),
    );
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "malformed stored hash"))
        .body(Prose::new(body).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(MALFORMED_STORED_HASH_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::MalformedDisclosure`].
pub(crate) fn malformed_disclosure_block(reason: &str, range: &std::ops::Range<usize>) -> StatusBlock {
    let body = format!(
        "<dim>Reason:</dim> {}\n<dim>Range:</dim> {}..{}",
        Prose::escape_text_outside_code_spans(reason),
        range.start,
        range.end
    );
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "malformed disclosure block"))
        .body(Prose::new(body).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(MALFORMED_DISCLOSURE_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::ParameterBinding`].
pub(crate) fn parameter_binding_block(
    property: &str,
    provided: &str,
    reason: &str,
) -> StatusBlock {
    let body = format!(
        "<dim>Property:</dim> <inverse>{}</inverse>\n<dim>Value:</dim> {}\n{}",
        Prose::escape_text(property),
        Prose::escape_text(provided),
        Prose::escape_text_outside_code_spans(reason),
    );
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "parameter binding failed"))
        .body(Prose::new(body).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(PARAMETER_BINDING_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::Setter`].
pub(crate) fn setter_block(argument: &str, path: &str, reason: &str) -> StatusBlock {
    let body = format!(
        "<dim>Setter:</dim> <inverse>{}</inverse>\n<dim>Path:</dim> {}\n{}",
        Prose::escape_text(argument),
        Prose::escape_text(path),
        Prose::escape_text_outside_code_spans(reason),
    );
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "invalid setter"))
        .body(Prose::new(body).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(SETTER_REMEDY))
}

/// Build the [`StatusBlock`] for [`MarkdownError::SchemaValidationFailed`].
///
/// When `problems` is empty the failure represents a schema *preparation*
/// error (malformed `$schema`, unresolved reference, baseline build failure,
/// etc.) rather than an instance validation failure. In that case the
/// `summary` carries the underlying diagnostic and is rendered as a body
/// line so authors see the root cause instead of an empty problem list, and
/// `preparation_hint` (the preparation error's own hint, when it has one)
/// replaces the generic hint.
///
/// A problem on a property a whole-value `{{ … }}` produced is placed at the
/// expression, and a direct load's problem adds a linked data file position,
/// projected exactly as the structured diagnostics project it.
pub(crate) fn schema_validation_failed_block(
    path: &std::path::Path,
    problems: &[ValidationProblem],
    summary: &str,
    description: Option<&str>,
    preparation_hint: Option<&'static str>,
    expression_origins: &std::collections::BTreeMap<String, crate::markdown::ExpressionMetadata>,
) -> StatusBlock {
    let path_attr = Prose::quoted_attr(&path.to_string_lossy());
    let path_escaped = Prose::escape_text(&path.to_string_lossy());

    let mut body_lines: Vec<String> = Vec::new();

    // OSC8 link to the source file
    body_lines.push(format!(
        "<blue><a href={}>{}</a></blue>",
        path_attr, path_escaped
    ));

    // Description line when present
    if let Some(desc) = description {
        body_lines.push(format!("<i><dim>{}</dim></i>", Prose::escape_text_outside_code_spans(desc)));
    }

    // Preparation failures arrive with an empty problem list; render the
    // summary so authors see the actual diagnostic (e.g. "schema could not
    // be prepared: ...") instead of just the path.
    if problems.is_empty() {
        let hint = if summary.is_empty() {
            "schema could not be prepared"
        } else {
            summary
        };
        let (label, detail) = match hint.split_once(':') {
            Some((head, tail)) => (head.trim(), tail.trim()),
            None => ("schema preparation failed", hint),
        };
        body_lines.push(format!(
            "<red>{}</red>: {}",
            Prose::escape_text(label),
            Prose::escape_text_outside_code_spans(detail),
        ));

        return StatusBlock::new(StatusState::Error)
            .error_header(ErrorHeader::new(
                "MarkdownError",
                "schema validation failed",
            ))
            .body(Prose::new(body_lines.join("\n")).with_line_breaks(LineBreaks::Hard))
            .hint(super::remedy_hint(&schema_validation_remedy(problems, preparation_hint)));
    }

    // One bullet per problem. The category label is chosen from
    // `ValidationProblem::kind` rather than inferred from `property.is_some()`
    // or substring-matched against `message`, so the renderer cannot drift
    // when the underlying validator surfaces new error shapes.
    let mut projector = crate::markdown::compose::report_diagnostics::ExpressionProjector::new(expression_origins);
    for problem in problems {
        let expression = projector.project(problem);
        let authored = expression.as_ref().and_then(|expression| expression.span.as_ref());
        let loc = match (authored, problem.line, problem.column) {
            (Some(span), ..) => format!(" at {}:{}", span.line(), span.column()),
            (None, Some(l), Some(c)) => format!(" at {l}:{c}"),
            (None, Some(l), None) => format!(" at {l}:1"),
            _ => String::new(),
        };

        let arm = match problem.arm_index {
            Some(idx) => format!(" (schema arm {idx})"),
            None => String::new(),
        };

        // The full instance path, spelled as `md schema validate` spells it
        // (`content_policy/1/rule`); a missing property has no node of its
        // own, so its name is appended to the parent's path.
        let instance = problem.path.trim_start_matches('/');
        let missing = problem
            .property
            .as_deref()
            .filter(|_| problem.kind == ValidationProblemKind::Missing);
        let target = match (instance.is_empty(), missing) {
            (true, Some(property)) => Prose::escape_text(property),
            (false, Some(property)) => Prose::escape_text(&format!("{instance}/{property}")),
            (true, None) => problem
                .property
                .as_deref()
                .map_or_else(|| "<root>".to_string(), Prose::escape_text),
            (false, None) => Prose::escape_text(instance),
        };

        let bullet = match problem.kind {
            ValidationProblemKind::Missing => format!(
                "<red>missing</red> <inverse>{target}</inverse>: required but not provided{loc}{arm}"
            ),
            ValidationProblemKind::Type => format!(
                "<red>type</red> <inverse>{target}</inverse>: {}{loc}{arm}",
                Prose::escape_text_outside_code_spans(&problem.message)
            ),
            ValidationProblemKind::Invalid => format!(
                "<red>invalid</red> <inverse>{target}</inverse>: {}{loc}{arm}",
                Prose::escape_text_outside_code_spans(&problem.message)
            ),
        };

        body_lines.push(bullet);
        if let Some(data) = expression.and_then(|expression| expression.data) {
            let position = match (data.line, data.column) {
                (Some(line), Some(column)) => format!(":{line}:{column}"),
                (Some(line), None) => format!(":{line}"),
                _ => String::new(),
            };
            let pointer = data.pointer.as_deref().filter(|pointer| !pointer.is_empty()).map(|pointer| format!(" ({pointer})"));
            body_lines.push(format!(
                "<dim>data:</dim> <blue><a href={}>{}{}</a></blue>{}",
                Prose::quoted_attr(&data.file),
                Prose::escape_text(&data.file),
                position,
                Prose::escape_text(&pointer.unwrap_or_default()),
            ));
        }

        // Per-problem declared description, reusing the dimmed-italic treatment
        // the document-level `description:` line above already uses. Enrichment
        // suppressed empty / message-equal descriptions, so a `Some` renders.
        if let Some(desc) = &problem.description {
            body_lines.push(format!("<i><dim>{}</dim></i>", Prose::escape_text_outside_code_spans(desc)));
        }
        if let Some(reference) = &problem.file_reference {
            body_lines.push(format!(
                "<dim>failure:</dim> {}",
                crate::markdown::errors::resolution_failure_name(reference.resolution_failure())
            ));
        }
    }

    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("MarkdownError", "schema validation failed"))
        .body(Prose::new(body_lines.join("\n")).with_line_breaks(LineBreaks::Hard))
        .hint(super::remedy_hint(&schema_validation_remedy(problems, preparation_hint)))
}

/// The remedy of a schema-validation failure, one line per step: correct
/// the frontmatter when some problem is about authored text; a problem about
/// a value a schema default supplied, which no frontmatter text holds, names
/// the default to repair instead, one line per default and instance path.
/// Paths that share a stored type share its default's pointer, so each keeps
/// its own line. A preparation failure (no problems) gives its schema
/// error's own hint, when it has one.
pub(crate) fn schema_validation_remedy(problems: &[ValidationProblem], preparation_hint: Option<&str>) -> String {
    const FRONTMATTER: &str = "correct the frontmatter so it satisfies the declared `$schema` (or baseline schema)";
    if problems.is_empty() {
        return preparation_hint.map_or_else(|| SCHEMA_PREPARATION_REMEDY.to_string(), markup_as_code_spans);
    }
    let mut defaults: Vec<&simplified_schema::AppliedDefault> = Vec::new();
    for applied in problems.iter().filter_map(|problem| problem.default.as_ref()) {
        if !defaults
            .iter()
            .any(|seen| seen.pointer == applied.pointer && seen.origin == applied.origin && seen.path == applied.path)
        {
            defaults.push(applied);
        }
    }
    let mut rows: Vec<String> = Vec::new();
    if problems.iter().any(|problem| problem.default.is_none()) {
        rows.push(FRONTMATTER.to_string());
    }
    rows.extend(defaults.into_iter().map(crate::markdown::errors::schema_default_repair));
    rows.join("\n")
}

/// The remedy of one schema problem's record when the problem carries no
/// hint of its own: its line of [`schema_validation_remedy`].
pub(crate) fn schema_problem_remedy(problem: &ValidationProblem) -> String {
    schema_validation_remedy(std::slice::from_ref(problem), None)
}

/// `hint`, a schema error's Prose hint, as plain text: its highlighted
/// literals become code spans.
fn markup_as_code_spans(hint: &str) -> String {
    hint.replace("<cyan>", "`").replace("</cyan>", "`")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use biscuit_terminal::components::renderable::TerminalRenderable;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    use super::*;

    fn span_of(text: &str, needle: &str) -> std::ops::Range<usize> {
        let start = text.find(needle).expect("needle present");
        start..start + needle.len()
    }

    fn render_block(block: &StatusBlock) -> String {
        strip_escape_codes(block.render_optimistic(Some(80)))
    }

    #[test]
    fn file_load_block_renders_io_kind_and_message() {
        let err = std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
        let out = render_block(&file_load_block(&err));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(out.contains("file load failed"), "missing summary: {out}");
        assert!(out.contains("NotFound"), "missing I/O kind: {out}");
        assert!(out.contains("no such file"), "missing error message: {out}");
    }

    fn effective_source(key: &str) -> SourceRef {
        SourceRef::Effective {
            rendered: String::new(),
            origin_key: Some(key.to_string()),
        }
    }

    /// A refused host became a typed file-reference failure; its message and
    /// block stay those of the untyped failure it replaced.
    #[test]
    fn a_denied_remote_host_renders_as_the_evaluation_failure_it_replaced() {
        use crate::markdown::compose::expression::FileReferenceDiagnostic;

        let denied = ExpressionError::FileReference(FileReferenceDiagnostic {
            function: "frontmatter",
            reference: "https://blocked.example/doc.md".to_string(),
            kind: FileRefFailure::RemoteDenied,
            cwd: PathBuf::from("/repo"),
            fallback_dir: None,
            source: None,
            caller: None,
        });
        let untyped = ExpressionError::Other {
            function: "frontmatter".to_string(),
            message: "remote read denied for host 'blocked.example'".to_string(),
            fault: None,
        };
        assert_eq!(denied.to_string(), untyped.to_string());
        let source = effective_source("doc");
        let block = |cause| render_block(&interpolation_block(None, "frontmatter(url)", &source, cause));
        assert_eq!(block(&denied), block(&untyped));
    }

    #[test]
    fn interpolation_block_file_reference_offers_did_you_mean() {
        use crate::markdown::compose::expression::FileReferenceDiagnostic;

        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("spec.md"), b"x").unwrap();
        // A near-miss leaf (`specs.md` vs the real `spec.md`) must rank as a
        // suggestion alongside the cause-driven headline and receiving-key scope.
        let cause = ExpressionError::FileReference(FileReferenceDiagnostic {
            function: "frontmatter",
            reference: "specs.md".to_string(),
            kind: FileRefFailure::NotFound,
            cwd: dir.path().to_path_buf(),
            fallback_dir: None,
            source: None,
            caller: None,
        });
        let out = render_block(&interpolation_block(
            Some("result"),
            "frontmatter('specs.md')",
            &effective_source("result"),
            &cause,
        ));
        assert!(out.contains("invalid file path"), "cause-driven headline: {out}");
        assert!(out.contains("result"), "must name the receiving key: {out}");
        assert!(out.contains("Did you mean"), "must offer suggestions: {out}");
        assert!(out.contains("spec.md"), "must suggest the sibling: {out}");
    }

    /// The `Effective` (late-binding) branch renders the origin key and the
    /// resolved text instead of a file link, since DM2 event-time resolution
    /// has no stable on-disk region to slice (design §6).
    #[test]
    fn interpolation_block_effective_source_renders_origin_and_text() {
        use crate::markdown::compose::expression::FileReferenceDiagnostic;

        let cause = ExpressionError::FileReference(FileReferenceDiagnostic {
            function: "frontmatter",
            reference: "missing.md".to_string(),
            kind: FileRefFailure::Malformed,
            cwd: PathBuf::from("/repo"),
            fallback_dir: None,
            source: None,
            caller: None,
        });
        let source = SourceRef::Effective {
            rendered: "frontmatter('missing.md')".to_string(),
            origin_key: Some("iteration".to_string()),
        };
        let out = render_block(&interpolation_block(
            Some("iteration"),
            "frontmatter('missing.md')",
            &source,
            &cause,
        ));
        assert!(out.contains("invalid file path"), "cause headline: {out}");
        assert!(out.contains("iteration"), "must name the origin key: {out}");
        assert!(
            out.contains("frontmatter('missing.md')"),
            "must show the resolved expression text: {out}"
        );
        // No file link / excerpt for the late-binding branch.
        assert!(!out.contains("Defined in:"), "no file link for Effective: {out}");
    }

    /// The spec's reference report: an `OnDisk` source renders the root-cause
    /// headline, names the receiving key, links the prompt file (OSC8 when the
    /// terminal supports it), and shows a focused excerpt containing `$schema`
    /// plus the involved keys and NOT unrelated keys.
    /// A parse or arity failure is an authoring error in a full document, so
    /// it names its authored body line like every other located cause.
    #[test]
    fn interpolation_block_generic_cause_renders_the_authored_body_line() {
        let doc = "---\ntitle: Hello\n---\n{{ title }} {{ > invalid }}\n";
        let context = SourceContext::new(PathBuf::from("/repo/doc.md"), PathBuf::from("doc.md"), doc);
        let span = AuthoredSpan::locate(doc, span_of(doc, "{{ > invalid }}")).unwrap();
        let block = interpolation_block(
            None,
            "> invalid",
            &SourceRef::OnDiskSpan { context, span },
            &ExpressionError::Parse("Expected expression".into()),
        );

        let out = strip_escape_codes(block.render_optimistic(Some(80)));
        assert!(out.contains("interpolation failed"), "{out}");
        assert!(out.contains("doc.md"), "must name the file: {out}");
        assert!(out.contains("Expression at line: 4, column: 13"), "must name the position: {out}");
        assert!(out.contains("> 4 │ {{ title }} {{ > invalid }}"), "must mark the line: {out}");
    }

    /// A glob-reference failure carries the stable `failure` row its class
    /// names, as a `::file-links` block for the same glob does.
    #[test]
    fn interpolation_block_glob_reference_cause_renders_the_failure_row() {
        let error = biscuit_file::GlobReference::new(["&*.md"])
            .unwrap()
            .list_files(&biscuit_file::FileResolutionContext::from_snapshot(
                "/no-repository",
                None,
                std::collections::HashMap::new(),
            ))
            .expect_err("`&` needs a repository");
        let block = interpolation_block(
            None,
            "find_files('&*.md')",
            &SourceRef::OnDisk(SourceContext::new(PathBuf::from("/doc.md"), PathBuf::from("doc.md"), "")),
            &ExpressionError::GlobReference { function: "find_files", source: std::sync::Arc::new(error) },
        );

        let out = strip_escape_codes(block.render_optimistic(Some(80)));
        assert!(out.contains("failure: missing-context"), "{out}");
    }

    /// A mixed-text frontmatter failure links the file, names the authored
    /// position, and excerpts its key.
    #[test]
    fn interpolation_block_generic_cause_renders_the_frontmatter_key() {
        let doc = "---\ntitle: Hello\nnote: \"x {{ min(1) }}\"\n---\nbody\n";
        let context = SourceContext::new(PathBuf::from("/repo/doc.md"), PathBuf::from("doc.md"), doc);
        let span = AuthoredSpan::locate(doc, span_of(doc, "{{ min(1) }}")).unwrap();
        let block = interpolation_block(
            Some("note"),
            "min(1)",
            &SourceRef::OnDiskSpan { context, span },
            &ExpressionError::Parse("arity".into()),
        );

        let out = strip_escape_codes(block.render_optimistic(Some(80)));
        assert!(out.contains("Defined in:") && out.contains("doc.md"), "{out}");
        assert!(out.contains("Expression at line: 3, column: 10"), "{out}");
        assert!(out.contains("note:"), "excerpt missing the receiving key: {out}");
        assert!(!out.contains("title:"), "leaked an unrelated key: {out}");
    }

    /// Without an on-disk source the generic block keeps its text-only shape.
    #[test]
    fn interpolation_block_generic_cause_without_a_file_has_no_locus() {
        let block = interpolation_block(
            None,
            "> invalid",
            &SourceRef::Effective { rendered: "> invalid".to_string(), origin_key: None },
            &ExpressionError::Parse("Expected expression".into()),
        );

        let out = strip_escape_codes(block.render_optimistic(Some(80)));
        assert!(out.contains("> invalid"), "{out}");
        assert!(!out.contains("Defined in:"), "{out}");
    }

    #[test]
    fn interpolation_block_on_disk_renders_link_and_focused_excerpt() {
        use crate::markdown::compose::expression::FileReferenceDiagnostic;

        let doc = "---\nagent: \"codex\"\n$schema:\n    spec: \"features/x/spec.md\"\n    iteration: \"frontmatter(spec, 'n')\"\nyolo: false\n---\n# Body\n";
        let ctx = SourceContext::new(
            PathBuf::from(if cfg!(windows) { "C:/repo/prompt.md" } else { "/repo/prompt.md" }),
            PathBuf::from("prompt.md"),
            doc,
        );
        let cause = ExpressionError::FileReference(FileReferenceDiagnostic {
            function: "frontmatter",
            reference: "features/x/spec.md".to_string(),
            kind: FileRefFailure::NotFound,
            cwd: PathBuf::from(if cfg!(windows) { "C:/repo" } else { "/repo" }),
            fallback_dir: None,
            source: None,
            caller: None,
        });
        let block = interpolation_block(
            Some("iteration"),
            "frontmatter(spec, 'n')",
            &SourceRef::OnDisk(ctx),
            &cause,
        );

        // OSC8 link survives to the optimistic (capable) terminal raw output.
        let raw = block.render_optimistic(Some(80));
        assert!(
            raw.contains(if cfg!(windows) {
                "\x1b]8;;file:///C:/repo/prompt.md"
            } else {
                "\x1b]8;;file:///repo/prompt.md"
            }),
            "expected OSC8 hyperlink to the prompt file. raw:\n{raw}"
        );

        let out = strip_escape_codes(&raw);
        assert!(out.contains("invalid file path"), "root-cause headline: {out}");
        assert!(out.contains("iteration"), "must name the receiving key: {out}");
        assert!(out.contains("prompt.md"), "must link the prompt file: {out}");
        // Focused excerpt: `$schema` parent + the involved `spec`/`iteration`
        // keys (the expression references `spec`; the receiving key is
        // `iteration`).
        assert!(out.contains("$schema:"), "excerpt missing $schema parent: {out}");
        assert!(out.contains("spec:"), "excerpt missing involved spec key: {out}");
        assert!(out.contains("iteration:"), "excerpt missing receiving key: {out}");
        // Unrelated keys must be excluded from the focused excerpt.
        assert!(!out.contains("agent:"), "leaked unrelated key agent: {out}");
        assert!(!out.contains("yolo:"), "leaked unrelated key yolo: {out}");
    }

    /// `involved_keys` collects the receiving key and the frontmatter variable
    /// roots the expression references, offering each both bare and
    /// `$schema`-nested. `ctx.*` references are excluded.
    #[test]
    fn involved_keys_unions_receiving_key_and_expression_refs() {
        let keys = involved_keys(Some("iteration"), "frontmatter(spec, 'n') ? ctx.today : 1");
        let segments: Vec<Vec<String>> =
            keys.iter().map(|k| k.segments().to_vec()).collect();
        assert!(segments.contains(&vec!["iteration".to_string()]));
        assert!(segments.contains(&vec!["$schema".to_string(), "iteration".to_string()]));
        assert!(segments.contains(&vec!["spec".to_string()]));
        assert!(segments.contains(&vec!["$schema".to_string(), "spec".to_string()]));
        // `ctx.today` resolves from the runtime context, not the frontmatter
        // block, so it must not become an excerpt key.
        assert!(!segments.iter().any(|s| s.last() == Some(&"ctx".to_string())));
        assert!(!segments.iter().any(|s| s.last() == Some(&"today".to_string())));
    }

    #[test]
    fn frontmatter_parse_block_renders_yaml_error() {
        let yaml = ": [broken";
        let ctx = SourceContext::new(PathBuf::from("/test.md"), PathBuf::from("test.md"), yaml);
        let err = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml).unwrap_err();
        let out = render_block(&frontmatter_parse_block(ctx, &err));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(
            out.contains("frontmatter parse failed"),
            "missing summary: {out}"
        );
        assert!(
            out.contains("error") || out.contains("Error"),
            "missing YAML error detail: {out}",
        );
    }

    /// Regression: a quoted scalar followed by trailing unquoted text is a
    /// real-world YAML error pattern (e.g. `- finding: '@' magic ...`). The
    /// rendered block should include the offending line so the user can see
    /// exactly what to fix.
    #[test]
    fn frontmatter_parse_block_includes_offending_line() {
        let yaml = "phases: 5\nfindings:\n  - id: '@' magic lookup emits results\n";
        let ctx = SourceContext::new(PathBuf::from("/test.md"), PathBuf::from("test.md"), yaml);
        let err = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml).unwrap_err();
        let out = render_block(&frontmatter_parse_block(ctx, &err));

        assert!(
            out.contains("'@' magic lookup emits results"),
            "missing offending line snippet: {out}",
        );
        assert!(out.contains(">"), "missing gutter marker: {out}");
    }

    /// Regression: when the context holds the full document (the on-disk load
    /// path), `serde_yaml_ng`'s YAML-relative line must be shifted past the
    /// opening `---` so the gutter marks the real document line — not the
    /// delimiter. Mirrors the `prompt: |--` case from the field report.
    #[test]
    fn frontmatter_parse_block_marks_document_line_not_yaml_line() {
        // Full document INCLUDING delimiters; serde only parses the inner YAML.
        let doc = "---\nprompt: |--\nbody: ok\n---\n";
        let inner = "prompt: |--\nbody: ok";
        let ctx = SourceContext::new(PathBuf::from("/test.md"), PathBuf::from("test.md"), doc);
        assert!(
            ctx.frontmatter.is_some(),
            "delimiters should be detected for the offset shift"
        );
        let err = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(inner).unwrap_err();
        let out = render_block(&frontmatter_parse_block(ctx, &err));

        // The offending `prompt: |--` is document line 2; the gutter marks it.
        assert!(
            out.contains("> 2 │ prompt: |--"),
            "expected marker on document line 2: {out}",
        );
        // The line FOLLOWING the error is shown as trailing context.
        assert!(
            out.contains("3 │ body: ok"),
            "expected following line shown: {out}",
        );
        // The opening delimiter shows as the preceding context line.
        assert!(out.contains("1 │ ---"), "expected preceding line shown: {out}");
    }

    #[test]
    fn frontmatter_fence_mismatch_block_names_fence_and_suggests_fix() {
        let doc = "----\ntitle: Test\n----\n# Hello\n";
        let ctx = SourceContext::new(PathBuf::from("/test.md"), PathBuf::from("test.md"), doc);
        let out = render_block(&frontmatter_fence_mismatch_block(ctx, "----", 1));

        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(
            out.contains("frontmatter fence mismatch"),
            "missing summary: {out}"
        );
        assert!(out.contains("----"), "missing offending fence: {out}");
        assert!(
            out.contains("Use exactly three dashes"),
            "missing fix hint: {out}"
        );
    }

    #[test]
    fn frontmatter_fence_mismatch_block_includes_source_path() {
        let doc = "----\ntitle: Test\n----\n# Hello\n";
        let ctx = SourceContext::new(
            PathBuf::from("/tmp/test.md"),
            PathBuf::from("test.md"),
            doc,
        );
        let out = render_block(&frontmatter_fence_mismatch_block(ctx, "----", 1));

        assert!(out.contains("test.md"), "missing source path: {out}");
    }

    #[test]
    fn frontmatter_fence_mismatch_block_highlights_document_line_one() {
        let doc = "----\ntitle: Test\n----\n# Hello\n";
        let ctx = SourceContext::new(PathBuf::from("/t.md"), PathBuf::from("t.md"), doc);
        let out = render_block(&frontmatter_fence_mismatch_block(ctx, "----", 1));

        assert!(
            out.contains("> 1 │ ----"),
            "expected marker on document line 1: {out}"
        );
    }

    /// The excerpt body carries syntax-highlight SGR (best-effort, tolerant of
    /// the malformed line) while the stripped output still shows a correctly
    /// numbered gutter and the following line.
    #[test]
    fn frontmatter_excerpt_prose_highlights_and_marks_line() {
        use biscuit_terminal::terminal::Terminal;

        let doc = "---\nprompt: |--\nbody: ok\n---\n";
        let ctx = SourceContext::new(PathBuf::from("/t.md"), PathBuf::from("t.md"), doc);
        // Document line 2 is `prompt: |--`.
        let raw = frontmatter_excerpt_prose(&ctx, 2, 1).render(&Terminal::new_optimistic(80));

        assert!(
            raw.contains("\x1b[38;2;"),
            "expected truecolor highlight SGR in excerpt: {raw:?}",
        );

        let plain = strip_escape_codes(&raw);
        assert!(
            plain.contains("> 2 │ prompt: |--"),
            "expected gutter marker on doc line 2: {plain:?}",
        );
        assert!(
            plain.contains("3 │ body: ok"),
            "expected following line in excerpt: {plain:?}",
        );
    }

    #[test]
    fn frontmatter_merge_block_renders_message() {
        let out = render_block(&frontmatter_merge_block("conflict in 'title'"));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(
            out.contains("frontmatter merge failed"),
            "missing summary: {out}"
        );
        assert!(
            out.contains("conflict in 'title'"),
            "missing message: {out}"
        );
    }

    #[test]
    fn theme_load_block_renders_message() {
        let out = render_block(&theme_load_block("unknown theme `neon`"));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(out.contains("theme load failed"), "missing summary: {out}");
        // The message's code span renders as styled text; stripping the
        // styling leaves the bare name.
        assert!(out.contains("unknown theme neon"), "missing message: {out}");
    }

    #[test]
    fn ast_parse_block_renders_message() {
        let out = render_block(&ast_parse_block("line 3: unexpected token"));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(out.contains("AST parse failed"), "missing summary: {out}");
        assert!(
            out.contains("line 3: unexpected token"),
            "missing message: {out}"
        );
    }

    #[test]
    fn invalid_line_range_block_renders_message() {
        let out = render_block(&invalid_line_range_block("start > end"));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(out.contains("invalid line range"), "missing summary: {out}");
        assert!(out.contains("start > end"), "missing message: {out}");
    }

    #[test]
    fn serialization_block_renders_position() {
        let err = serde_json::from_str::<serde_json::Value>("{ bogus }").unwrap_err();
        let out = render_block(&serialization_block(&err));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(
            out.contains("serialization failed"),
            "missing summary: {out}"
        );
        assert!(out.contains("line"), "missing line position: {out}");
        assert!(out.contains("column"), "missing column position: {out}");
    }

    #[test]
    fn transform_block_renders_message() {
        let out = render_block(&transform_block("pipeline stalled"));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(out.contains("transform failed"), "missing summary: {out}");
        assert!(out.contains("pipeline stalled"), "missing message: {out}");
    }

    #[test]
    fn malformed_stored_hash_block_renders_property_and_reason() {
        let out = render_block(&malformed_stored_hash_block(
            "hash",
            "expected one of: fm, body, simple, structured, detailed",
        ));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(out.contains("malformed stored hash"), "missing summary: {out}");
        assert!(out.contains("hash"), "missing property: {out}");
        assert!(
            out.contains("expected one of"),
            "missing reason: {out}"
        );
    }

    /// Preparation failures (malformed `$schema`, unresolved baseline) arrive
    /// with an empty problem list and stash the underlying diagnostic in
    /// `summary`. The rendered block must surface that summary so the user
    /// sees the actual root cause instead of just the path.
    #[test]
    fn schema_validation_failed_block_renders_summary_when_problems_empty() {
        let path = std::path::PathBuf::from("/tmp/test/bad-schema.md");
        let summary = "schema could not be prepared: could not resolve ./missing.yaml";
        let block = schema_validation_failed_block(&path, &[], summary, None, None, &Default::default());
        let out = render_block(&block);
        assert!(out.contains("schema could not be prepared"), "missing summary: {out}");
        assert!(out.contains("could not resolve ./missing.yaml"), "missing detail: {out}");
        assert!(out.contains("bad-schema.md"), "missing path: {out}");
    }

    /// When the summary is empty the block should still render a non-empty
    /// body so the user understands schema preparation failed.
    #[test]
    fn schema_validation_failed_block_handles_empty_summary() {
        let path = std::path::PathBuf::from("/tmp/test/empty.md");
        let block = schema_validation_failed_block(&path, &[], "", None, None, &Default::default());
        let out = render_block(&block);
        assert!(out.contains("schema could not be prepared"), "missing fallback summary: {out}");
    }

    fn problem_with_description(description: Option<&str>) -> ValidationProblem {
        ValidationProblem {
            validator_words_end: None,
            supplier: None,
            hint: None,
            path: "/title".to_string(),
            message: "expected string".to_string(),
            kind: ValidationProblemKind::Type,
            property: Some("title".to_string()),
            line: Some(2),
            column: Some(1),
            arm_index: None,
            description: description.map(String::from),
            code: simplified_schema::ValidationProblemCode::TypeMismatch,
            instance_path: simplified_schema::JsonPointer::parse("/title"),
            schema_path: None,
            offending_property: None,
            offending_properties: Vec::new(),
            file_reference: None,
            caller_file: None,
            evidence: None,
            default: None,
        }
    }

    /// Track C: the per-problem declared description renders as its own sub-line
    /// after the problem bullet, surfacing what the failing property is *for*.
    #[test]
    fn schema_validation_failed_block_renders_problem_description() {
        let path = std::path::PathBuf::from("/tmp/test/post.md");
        let problem = problem_with_description(Some("The headline shown in listing pages"));
        let block = schema_validation_failed_block(&path, std::slice::from_ref(&problem), "", None, None, &Default::default());
        let out = render_block(&block);
        assert!(out.contains("type"), "missing problem bullet: {out}");
        assert!(
            out.contains("The headline shown in listing pages"),
            "missing per-problem description sub-line: {out}",
        );
    }

    /// Track C: the document-level `description:` line and the per-problem
    /// description coexist without one clobbering the other.
    #[test]
    fn schema_validation_failed_block_coexists_doc_and_problem_descriptions() {
        let path = std::path::PathBuf::from("/tmp/test/post.md");
        let problem = problem_with_description(Some("The headline shown in listing pages"));
        let block = schema_validation_failed_block(
            &path,
            std::slice::from_ref(&problem),
            "",
            Some("A blog post about anything"),
            None, &Default::default(),
        );
        let out = render_block(&block);
        assert!(
            out.contains("A blog post about anything"),
            "missing document-level description: {out}",
        );
        assert!(
            out.contains("The headline shown in listing pages"),
            "missing per-problem description: {out}",
        );
    }

    /// Track C: a problem without a description emits only its bullet — no
    /// stray description sub-line (Decision #8).
    #[test]
    fn schema_validation_failed_block_omits_absent_problem_description() {
        let path = std::path::PathBuf::from("/tmp/test/post.md");
        let problem = problem_with_description(None);
        let block = schema_validation_failed_block(&path, std::slice::from_ref(&problem), "", None, None, &Default::default());
        let out = render_block(&block);
        // The bullet is present, but no extra description text rides beneath it.
        assert!(out.contains("type"), "missing problem bullet: {out}");
        assert!(
            out.contains("expected string"),
            "missing problem message: {out}",
        );
    }

    /// A nested problem names its whole instance path, and a missing nested
    /// property names its parent's path plus its own name.
    #[test]
    fn schema_validation_failed_block_names_nested_instance_paths() {
        let path = std::path::PathBuf::from("/tmp/test/post.md");
        let nested = |pointer: &str, kind, property: Option<&str>| ValidationProblem {
            path: pointer.to_string(),
            kind,
            property: property.map(String::from),
            instance_path: simplified_schema::JsonPointer::parse(pointer),
            ..problem_with_description(None)
        };
        let problems = [
            nested("/content_policy/1/rule", ValidationProblemKind::Invalid, None),
            nested("/content_policy/0", ValidationProblemKind::Missing, Some("rule")),
            nested("", ValidationProblemKind::Missing, Some("title")),
        ];
        let out = render_block(&schema_validation_failed_block(&path, &problems, "", None, None, &Default::default()));
        assert!(out.contains("invalid content_policy/1/rule: "), "{out}");
        assert!(out.contains("missing content_policy/0/rule: "), "{out}");
        assert!(out.contains("missing title: "), "{out}");
    }

    /// A schema default is repaired once per instance path it filled: two
    /// problems at one path give one repair line, and two paths that share
    /// a stored type's default pointer give one line each, in problem order.
    #[test]
    fn schema_validation_remedy_keeps_one_repair_per_default_and_instance_path() {
        let defaulted = |path: &str, message: &str| {
            let pointer = format!("/{}", path.replace('.', "/"));
            ValidationProblem {
                path: pointer.clone(),
                message: message.to_string(),
                line: None,
                column: None,
                instance_path: simplified_schema::JsonPointer::parse(&pointer),
                default: Some(simplified_schema::AppliedDefault {
                    path: simplified_schema::PropertyPath::parse(path).expect("path"),
                    value: "./note.md".into(),
                    pointer: "/$defs/Holder/properties/target/default".to_string(),
                    origin: Some(simplified_schema::SchemaOrigin::referenced_file("/tmp/test/types.yaml")),
                }),
                ..problem_with_description(None)
            }
        };
        let repair = |path: &str| {
            format!(
                "Repair the schema default at schema location `/$defs/Holder/properties/target/default` in \
                 `/tmp/test/types.yaml`, or set `{path}` in the frontmatter so the default is not used."
            )
        };

        let repeated = schema_validation_remedy(
            &[defaulted("first.target", "file not found"), defaulted("first.target", "not a Markdown file")],
            None,
        );
        let shared = schema_validation_remedy(
            &[defaulted("first.target", "file not found"), defaulted("second.target", "file not found")],
            None,
        );

        assert_eq!(repeated, repair("first.target"));
        assert_eq!(shared, [repair("first.target"), repair("second.target")].join("\n"));
    }

    /// `reqwest::Error` cannot be constructed without firing a real HTTP
    /// request. This smoke test exercises the helper by sending a request to
    /// an address that is guaranteed to refuse connections, producing a real
    /// `reqwest::Error` cheaply.
    ///
    /// ## Notes
    ///
    /// The request targets a loopback port whose listener has been bound
    /// then dropped, guaranteeing `ECONNREFUSED` immediately on both Linux
    /// and macOS. `no_proxy()` skips system-proxy detection (which can be
    /// slow on macOS via SCDynamicStore) and `tcp_nodelay`/short timeouts
    /// ensure the test exits quickly even if the kernel queues the RST.
    #[tokio::test]
    async fn url_fetch_block_renders_with_reqwest_error() {
        let listener =
            std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local_addr").port();
        drop(listener);
        let url = format!("http://127.0.0.1:{port}");
        let client = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(std::time::Duration::from_millis(500))
            .timeout(std::time::Duration::from_secs(1))
            .build()
            .expect("client builder should not fail");
        let result = client.get(&url).send().await;
        let err = result.expect_err("request to closed port should fail");
        let out = render_block(&url_fetch_block(&err));
        assert!(out.contains("MarkdownError"), "missing header type: {out}");
        assert!(out.contains("URL fetch failed"), "missing summary: {out}");
        assert!(out.contains(&url), "missing URL: {out}");
    }
}
