//! Terminal rendering for the provider / execution / file-reference error
//! family, plus the catch-all generic block.
//!
//! Covers the empty-composed-body abort, shell-expansion delegation, and every
//! variant without a dedicated block (which render their `Display` message).
//! The dispatcher in [`super`] routes this family here, including its `_` arm.

use super::super::*;
use biscuit_file::{FileReference, FileReferenceKind, RootProvenance};
use super::rows;
use crate::composition::types::CompositionMode;
use crate::harness::ResolutionDetail;
use renderable::markdown::code_span;

/// Render the [`StatusBlock`] for a provider/execution/file-reference-family
/// [`CompositionError`], or the generic block for any remaining variant.
pub(super) fn status_block(err: &CompositionError, term: &Terminal) -> StatusBlock {
    match err {
        CompositionError::ComposedBodyEmpty {
            source_path,
            mode,
            inline_input,
            provided_overrides,
            cause,
        } => {
            let mut file_link = super::render_file_link(source_path);
            let position = match inline_input {
                Some(InlinePromptInput::Frontmatter { position }) => *position,
                Some(_) => None,
                None => cause.authored_position(),
            };
            if let Some((line, column)) = position {
                file_link.push_str(&format!(":{line}:{column}"));
            }
            let mode_label = match mode {
                CompositionMode::ChainedDocument => "chained (compose)",
                CompositionMode::InlineFrontmatterPrompt => "inline (inline-compose)",
            };
            let subject = if inline_input.is_some() { "inline prompt" } else { "prompt body" };
            let mut body = vec![Prose::new(format!(
                "Composition produced an <b>empty {subject}</b> for {file_link}.\n\n\
                 Mode: <i>{mode_label}</i>"
            ))];
            if provided_overrides.is_empty() {
                body.push(Prose::new("No `key=value` overrides were provided."));
            } else {
                let mut overrides = String::from("<b>Provided overrides:</b>");
                for key in provided_overrides {
                    overrides.push_str(&format!("\n- <cyan>`{key}`</cyan>"));
                }
                body.push(rows(overrides));
            }
            let (explanation, hint) = match inline_input {
                Some(input) => {
                    let (message, hint) = input.finding_text(cause);
                    (Prose::new(message), hint)
                }
                None => (empty_body_explanation(cause), cause.hint(crate::composition::error::prompt_body())),
            };
            body.push(explanation);
            body.push(Prose::new(
                "The provider CLI would otherwise reject this as \"Input must be provided …\" \
                 without naming the real cause.",
            ));
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "composed prompt is empty",
                ))
                .body(body)
                .hint(hint)
        }
        CompositionError::ShellExpansionFailed { error, .. } => {
            // Delegate to the structured shell-expansion block so the
            // linked source path, source excerpt, composed frontmatter
            // block, and captured stderr/stdout all survive the claudine
            // boundary instead of being flattened by the catch-all arm.
            error.status_block(term)
        }
        CompositionError::InlinePromptDirectiveFailed { source_path, property, message, remedy, command, .. } => match command {
            // A block command's own block, already reported at the property.
            Some(command) => command.status_block(term),
            None => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "prompt directive failed"))
                .body(rows(format!(
                    "<dim>Source:</dim> {} (frontmatter {})\n<dim>Message:</dim> {}",
                    super::render_file_link(source_path),
                    code_span(property),
                    super::escape_prose_path(message)
                )))
                .hint(remedy_markup(remedy)),
        },
        CompositionError::FileReferenceNoMatch {
            reference,
            resolution,
            suggestions,
        } => {
            // A direct magic (`@`) miss reports the directories the `@`
            // chain searched, not the joined candidate paths: a nonmatching
            // join such as `<root>/prompts/prompts/<x>` is just the rules
            // applied and reads as a resolver bug (R4 of
            // 2026-09-23-local-before-home). Every other reference kind
            // keeps the "Tried:" candidate list, because a bare or explicit
            // relative reference has no search chain to name.
            let body = if resolution.kind() == FileReferenceKind::Magic
                && !resolution.magic_search_roots().is_empty()
            {
                render_magic_no_match_body(reference, resolution, suggestions)
            } else {
                render_candidate_no_match_body(reference, resolution, suggestions)
            };
            let body: Vec<Prose> = body.into_iter().chain(super::failure_row(err)).collect();

            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "Unresolvable file reference",
                ))
                .body(body)
                .hint(err.glob_hint().unwrap_or("Correct the reference and try again."))
        }
        _ => {
            // A variant's message can carry its own rows (a `hint:` line).
            let body: Vec<Prose> =
                std::iter::once(rows(err.to_string())).chain(super::failure_row(err)).collect();
            let block = StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "composition failed"))
                .body(body);
            match err.remedy() {
                Some(remedy) => block.hint(remedy_markup(&remedy)),
                None => block,
            }
        }
    }
}

/// `remedy`, a plain-text next step with code spans, as a block's hint: a
/// capitalized sentence, its text outside code spans escaped.
pub(super) fn remedy_markup(remedy: &str) -> String {
    let mut chars = remedy.chars();
    let mut sentence: String = chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default();
    if !sentence.ends_with('.') {
        sentence.push('.');
    }
    Prose::escape_text_outside_code_spans(&sentence)
}

impl CompositionError {
    /// The one next step for this error, in plain text: the hint its block
    /// and its dry-run row both show. A sequence error's comes from its
    /// typed parts, an inline prompt's directive failure carries
    /// Darkmatter's remedy for the directive, and any other error the
    /// remedy of the Darkmatter failure it wraps, when one does; `None`
    /// when nothing proves a fix.
    #[must_use]
    pub fn remedy(&self) -> Option<String> {
        if let Some(hint) = self.sequence_hint() {
            return Some(hint);
        }
        if let Some(hint) = self.launch_remedy() { return Some(hint); }
        match self.presented() {
            Self::SequenceInteractiveRejected { .. } => Some(Self::SEQUENCE_INTERACTIVE_REMEDY.to_string()),
            Self::InlinePromptDirectiveFailed { remedy, .. } => Some(remedy.clone()),
            Self::RemovedGrammar { replacement, .. } => Some(replacement.clone()),
            presented => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(presented)
                .into_iter()
                .rev()
                .find_map(|record| record.hint),
        }
    }
}

/// The human-readable body for a direct magic (`@`) reference miss.
///
/// Names the reference payload once, then lists the `@` search roots in
/// priority order — every local root before the first home root, exactly as
/// resolution searched them. Only configured roots carry the `(*)` marker; the
/// intrinsic roots (package, package area, local root, home) do not. No joined
/// candidate paths and no provenance labels appear in this branch (R4).
fn render_magic_no_match_body(
    reference: &str,
    resolution: &ResolutionDetail,
    suggestions: &[String],
) -> Vec<Prose> {
    // The reference already parsed to reach a no-match, so the fallback to the
    // authored text is unreachable in practice.
    let parsed = FileReference::new(reference).ok();
    let payload = parsed.as_ref().map_or(reference, FileReference::payload);
    let mut roots = format!(
        "<cyan>{}</cyan> was not found under any directory an <b>`@` reference</b> searches:",
        code_span(payload),
    );
    for root in resolution.magic_search_roots() {
        let path = biscuit_file::to_forward_slash_string(root.path());
        let marker = (root.provenance() == RootProvenance::Magic).then_some(" (*)");
        roots.push_str(&format!(
            "\n- <cyan>{}</cyan>{}",
            code_span(&path),
            marker.unwrap_or_default(),
        ));
    }
    let mut body = vec![
        rows(roots),
        Prose::new("<i>(*) searched in addition to the standard `@` roots, for this context</i>"),
    ];
    body.extend(suggestions_rows(suggestions));
    body
}

/// The human-readable body for a non-magic reference miss: the anchor the
/// reference resolved from plus the ordered candidate list with provenance
/// labels. Bare, explicit-relative, absolute, and vault references have no
/// search chain to name, so their joined candidates remain the report.
fn render_candidate_no_match_body(
    reference: &str,
    resolution: &ResolutionDetail,
    suggestions: &[String],
) -> Vec<Prose> {
    let mut body = vec![Prose::new(format!(
        "Cannot resolve <cyan>{}</cyan> from launch directory <cyan>{}</cyan>.",
        code_span(reference),
        code_span(&biscuit_file::to_forward_slash_string(resolution.base_dir())),
    ))];

    if !resolution.candidates().is_empty() {
        let mut tried = String::from("<b>Tried:</b>");
        for probed in resolution.candidates() {
            let provenance = match probed.candidate().provenance() {
                RootProvenance::Repository => "repository",
                RootProvenance::Source => "launch directory",
                RootProvenance::PackageRoot => "package",
                RootProvenance::PackageArea => "package area",
                RootProvenance::Home => "home",
                RootProvenance::Magic => "magic",
                RootProvenance::Vault => "vault",
                RootProvenance::Absolute => "absolute",
                RootProvenance::LocalRoot => "local root",
            };
            let path = biscuit_file::to_forward_slash_string(probed.candidate().path());
            tried.push_str(&format!(
                "\n- <b>{provenance}</b>: <cyan>{}</cyan>",
                code_span(&path),
            ));
        }
        body.push(rows(tried));
    }

    body.extend(suggestions_rows(suggestions));
    body
}

/// The `Did you mean:` heading and one row per suggested path, if any.
fn suggestions_rows(suggestions: &[String]) -> Option<Prose> {
    if suggestions.is_empty() {
        return None;
    }
    let mut listed = String::from("<b>Did you mean:</b>");
    for path in suggestions {
        listed.push_str(&format!("\n- <cyan>{}</cyan>", code_span(path)));
    }
    Some(rows(listed))
}

/// What the composition proved about an empty body, in the author's terms:
/// each excluded block by its line and condition, and no claim the cause does
/// not carry.
fn empty_body_explanation(cause: &darkmatter::findings::EmptyBodyCause) -> Prose {
    use darkmatter::findings::EmptyBodyCause;
    match cause {
        EmptyBodyCause::AuthoredEmpty => Prose::new("The document has no body after its frontmatter."),
        EmptyBodyCause::Whitespace => Prose::new("The document's body contains only whitespace."),
        EmptyBodyCause::ExcludedBlocks { blocks } => {
            let mut text = String::from("Every block of the body was left out because its condition was false:");
            for block in blocks {
                text.push_str(&format!("\n- line {}: {}", block.line, code_span(&block.condition)));
            }
            rows(text)
        }
        EmptyBodyCause::EmptyRendered => Prose::new("The composed prompt rendered to nothing."),
    }
}
