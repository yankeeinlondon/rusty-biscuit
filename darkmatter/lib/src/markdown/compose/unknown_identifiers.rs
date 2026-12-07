//! Turns one document's undeclared-property candidates into
//! `dm.expression.undeclared_property` advisories.
//!
//! An undeclared property is valid: it evaluates to `null` unless something
//! supplies it at runtime. The advisory only tells the author that nothing in
//! the document declares it.
//!
//! Every runtime surface records a candidate when an evaluated read resolves
//! as an absent document property (never a namespace or a global) and no
//! absence construct handles it. Frontmatter interpolation pass 1 runs before
//! schema validation and shell expansion, so a candidate is not yet a verdict.
//! Each document's pipeline calls [`reconcile`] once, after every stage has
//! run and before its report merges into a parent's: a root that is a key of
//! the final effective state or declared by the effective schema is dropped,
//! and each remaining root is reported once for the document. Under a
//! blocking policy the pipeline also reads the pending verdict
//! ([`pending_warnings`]) before each body stage, once the state and schema
//! are final, so a blocking undeclared read stops the document there.

use super::context::report::{CandidateLocus, UnknownRootCandidate};
use super::expression::DiagnosticExcerpt;
use super::schema_validation::PreparedSchemas;
use super::shell_expansion::types::authored_key_line;
use super::util::abbreviate_path;
use super::{ComposeReport, ComposeSource, ComposeWarning, EffectiveState};
use crate::markdown::Markdown;
use biscuit_terminal::components::prose::Prose;

/// Reconciles `report`'s candidates for `markdown` into warnings.
///
/// Declared roots are the keys of the final effective state (frontmatter,
/// `--set`, caller files, inherited parent state), any caller input record
/// (even one whose value never reached the state), and the effective schema's
/// top-level properties. A runtime-context name such as `branch` is not a
/// declaration: a bare name is a document property, never `ctx.branch`.
///
/// A non-terminal discovery pass (preflight command collection) composes
/// without page blocks, so it reads roots that the real run may never reach;
/// its candidates are dropped, never reported.
pub(crate) fn reconcile(
    report: &mut ComposeReport,
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    state: &EffectiveState,
    schemas: &PreparedSchemas,
) {
    let candidates = report.unknown_root_candidates.take();
    for warning in undeclared_warnings(&candidates, markdown, options, state, schemas) {
        report.add_warning(warning);
    }
}

/// The warnings [`reconcile`] would report for the candidates `report` holds
/// now, leaving them in place.
///
/// Its verdict is final only once `state` and `schemas` are: after the
/// frontmatter stages, when no later stage of the document adds a key or
/// changes which schema applies.
pub(crate) fn pending_warnings(
    report: &ComposeReport,
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    state: &EffectiveState,
    schemas: &PreparedSchemas,
) -> Vec<ComposeWarning> {
    undeclared_warnings(report.unknown_root_candidates.as_slice(), markdown, options, state, schemas)
}

/// The undeclared-property warnings `candidates` would report, under the
/// same verdict as [`reconcile`].
pub(crate) fn undeclared_warnings(
    candidates: &[UnknownRootCandidate],
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    state: &EffectiveState,
    schemas: &PreparedSchemas,
) -> Vec<ComposeWarning> {
    if options.defer_expression_failures {
        return Vec::new();
    }
    let unknown: Vec<&UnknownRootCandidate> = candidates
        .iter()
        .filter(|candidate| {
            !state.data().contains_key(&candidate.root)
                && !options.caller_input_records().contains_key(&candidate.root)
        })
        .collect();
    if unknown.is_empty() {
        return Vec::new();
    }

    // `required` is not consulted: a required property left unset already
    // failed schema validation before this point, and an optional one is
    // declared, so either way the schema owns it.
    let schema = schemas.effective_for(markdown);
    let document = match markdown.source().as_ref().unwrap_or(&options.source) {
        ComposeSource::File(path) => Some(path.clone()),
        ComposeSource::Url(url) => Some(std::path::PathBuf::from(url.to_string())),
        ComposeSource::Unknown => None,
    };
    let home = options.resolution_context().home_dir();
    let display = document.as_deref().map(|path| abbreviate_path(path, home));
    let source = markdown.full_source_context_for_errors();
    // Built only when a warning has a line to show.
    let full = std::cell::LazyCell::new(|| biscuit_file::SourcePositions::new(&*source.content));
    let loaded = std::cell::LazyCell::new(|| markdown.loaded_source().map(|loaded| biscuit_file::SourcePositions::new(&*loaded.text)));

    let mut warnings = Vec::new();
    for candidate in unknown {
        if schema
            .as_ref()
            .is_some_and(|schema| schema.declares_top_level_property(&candidate.root))
        {
            continue;
        }
        // The line's text is read from the text that proved the line: the
        // loaded file for a directive's line, the source the key was found in.
        let (line, key, text) = match &candidate.locus {
            CandidateLocus::Line(line) => (Some(*line), None, (*loaded).as_ref()),
            CandidateLocus::FrontmatterKey(key) => {
                (authored_key_line(markdown, &source, key), Some(key.as_str()), Some(&*full))
            }
            CandidateLocus::BodyLine(_) | CandidateLocus::Document => (None, None, None),
        };
        // The loaded file is retained around the line whenever that line
        // of it is the text that proved the position; a line proven only in
        // the reconstructed source stays one line.
        let excerpt = line.zip(text).and_then(|(line, text)| {
            let proven = text.line(line)?;
            let authored = markdown.loaded_source()
                .and_then(|loaded| DiagnosticExcerpt::anchored_line(document.clone(), &loaded.text, line, None, None))
                .filter(|excerpt| excerpt.text() == proven.trim_end_matches(['\r', '\n']));
            Some(authored.unwrap_or_else(|| DiagnosticExcerpt::of_line(document.clone(), proven, line, None, None)))
        });
        let message = message(&candidate.root, display.as_deref(), line, key);
        let mut warning = ComposeWarning::undeclared_property(candidate.stage, message, &candidate.root, document.clone(), line)
            .with_excerpt(excerpt);
        candidate.event.get_or_init(|| {
            use crate::user_events::interpolation::{UndefinedValue, ValueSite};
            let site = if candidate.stage == "condition" { ValueSite::Condition } else { ValueSite::Interpolation };
            let location = document.as_ref().map(|file| crate::user_events::EventLocation {
                file: biscuit_file::to_forward_slash_string(file),
                line: line.and_then(std::num::NonZeroUsize::new), column: None, section: None,
            });
            UndefinedValue {
                name: candidate.root.clone(), suggestion: None, member: None, declared_type: None,
                site, consequence: Some(crate::user_events::interpolation::ReadConsequence::Null), certain: true,
            }.occurrence(location).with_evidence(warning.display.clone())
        });
        warning.event = candidate.event.clone();
        warnings.push(warning);
    }
    warnings
}

/// Locates a directive whose `when=` read an undeclared root, given its
/// one-based `body_line` in the document's current (possibly rewritten) body.
///
/// The line is claimed only when provable: the authored file has the same
/// text at that line, or has that directive text on exactly one line.
pub(crate) fn directive_locus(markdown: &Markdown, body_line: usize) -> CandidateLocus {
    let Some(current) = markdown.content().lines().nth(body_line.saturating_sub(1)) else {
        return CandidateLocus::Document;
    };
    let Some(loaded) = markdown.loaded_source_context_for_errors() else {
        return CandidateLocus::Document;
    };
    let authored = body_line + markdown.frontmatter_line_count();
    if loaded.content.lines().nth(authored - 1) == Some(current) {
        return CandidateLocus::Line(authored);
    }
    let mut matches = loaded
        .content
        .lines()
        .enumerate()
        .filter(|(_, line)| *line == current);
    match (matches.next(), matches.next()) {
        (Some((index, _)), None) => CandidateLocus::Line(index + 1),
        _ => CandidateLocus::Document,
    }
}

/// The one-based line of `text` in `loaded` when it occurs there exactly once,
/// which proves where an expression rescanned from rewritten text was authored.
pub(crate) fn unique_authored_line(loaded: &str, text: &str) -> Option<usize> {
    let mut found = loaded.match_indices(text);
    match (found.next(), found.next()) {
        (Some((start, _)), None) => Some(loaded[..start].matches('\n').count() + 1),
        _ => None,
    }
}

/// The published advisory includes its location. Paths and keys retain the
/// escaping from the original Prose report as part of the message contract.
fn message(root: &str, document: Option<&str>, line: Option<usize>, key: Option<&str>) -> String {
    let document = document.map(Prose::escape_text);
    let mut location = match (document.as_deref(), line) {
        (Some(document), Some(line)) => format!(" at {document}:{line}"),
        (Some(document), None) => format!(" in {document}"),
        (None, Some(line)) => format!(" at line {line}"),
        (None, None) => String::new(),
    };
    if let Some(key) = key.map(Prose::escape_text) {
        location.push_str(&format!(" (frontmatter key '{key}')"));
    }
    format!(
        "`{root}`{location} is an undeclared document property (unknown type; `null` unless \
         supplied at runtime)"
    )
}

#[cfg(test)]
mod tests {
    use super::{message, unique_authored_line};

    #[test]
    fn unique_authored_line_claims_only_a_single_occurrence() {
        let loaded = "---\na: 1\n---\none {{ x }}\ntwo {{ y }} {{ y }}\n";
        assert_eq!(unique_authored_line(loaded, "{{ x }}"), Some(4));
        assert_eq!(unique_authored_line(loaded, "{{ y }}"), None);
        assert_eq!(unique_authored_line(loaded, "{{ z }}"), None);
    }

    #[test]
    fn message_names_the_root_and_the_most_precise_location() {
        assert_eq!(
            message("spec-name", Some("prompts/a.md"), Some(12), None),
            "`spec-name` at prompts/a.md:12 is an undeclared document property (unknown type; \
             `null` unless supplied at runtime)"
        );
        assert!(message("x", Some("a.md"), None, None).starts_with("`x` in a.md is "));
        assert!(
            message("x", Some("a.md"), Some(3), Some("label"))
                .starts_with("`x` at a.md:3 (frontmatter key 'label') is ")
        );
        assert!(message("x", None, Some(3), None).starts_with("`x` at line 3 is "));
        assert!(message("x", None, None, None).starts_with("`x` is an undeclared document property"));
    }

    #[test]
    fn message_preserves_the_published_path_and_key_escaping() {
        let text = message("a_b", Some("prompts/_add/_workflow.md"), Some(2), Some("k_y"));
        assert!(text.starts_with(r"`a_b` at prompts/\_add/\_workflow.md:2"), "{text}");
        assert!(text.contains(r"(frontmatter key 'k\_y')"), "{text}");
        let windows = message("x", Some(r"C:\Temp\doc.md"), Some(5), None);
        assert!(windows.starts_with(r"`x` at C:\\Temp\\doc.md:5"), "{windows}");
    }
}
