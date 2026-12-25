//! How the human preview marks what a dry run left as written, and the
//! `not checked` row each such construct names.

use darkmatter::markdown::compose::passive::{Deferral, DeferralReason, DeferredConstruct};

/// Appended to a construct the preview shows as written.
const DEFERRED_MARK: &str = "[not evaluated in a dry run]";
/// Appended instead to a construct that reads a missing input.
const MISSING_MARK: &str = "[missing input]";

/// The `not checked` row's check for what `deferral` left as written.
pub(super) fn check_name(deferral: &Deferral) -> &'static str {
    match deferral.construct {
        DeferredConstruct::FrontmatterValue => "frontmatter value",
        DeferredConstruct::AppendedBody => "prompt body",
        DeferredConstruct::ShellDirective => "`::shell` directive",
        DeferredConstruct::ShellBlock => "`::shell-block`",
        DeferredConstruct::BlockCondition => "`::block` condition",
        DeferredConstruct::SchemaTemplate => "schema",
        DeferredConstruct::SchemaCheck => "schema check",
        DeferredConstruct::Transclusion => "transclusion",
        DeferredConstruct::Collection => "`::map`/`::filter` collection",
        _ => "interpolation",
    }
}

/// The mark of what `deferral` left as written.
fn mark_for(deferral: &Deferral) -> &'static str {
    match deferral.reason {
        DeferralReason::MissingInput { .. } => MISSING_MARK,
        _ => DEFERRED_MARK,
    }
}

/// `prompt` with each construct a deferral left as written marked: a
/// `{{ … }}` span after the span, a directive after its line. A directive
/// left as written because its line holds such a span carries one mark, the
/// directive's.
pub(super) fn marked(prompt: &str, deferrals: &[Deferral]) -> String {
    let directive_lines: Vec<(&str, &str)> = deferrals
        .iter()
        .filter_map(|deferral| match deferral.construct {
            DeferredConstruct::ShellDirective
            | DeferredConstruct::ShellBlock
            | DeferredConstruct::Transclusion
            | DeferredConstruct::Collection => {
                deferral.authored.lines().next().map(|line| (line.trim(), mark_for(deferral)))
            }
            _ => None,
        })
        .collect();
    let directive_mark = |line: &str| {
        let trimmed = line.trim();
        directive_lines.iter().find(|(directive, _)| *directive == trimmed).map(|(_, mark)| *mark)
    };
    let mut text = prompt.to_string();
    let mut spans: Vec<(&str, &str)> = deferrals
        .iter()
        .filter(|deferral| deferral.construct == DeferredConstruct::Interpolation)
        .map(|deferral| (deferral.authored.as_str(), mark_for(deferral)))
        .filter(|(span, _)| span.starts_with("{{"))
        .collect();
    // Longest first, so a span that contains another is marked once.
    spans.sort_by_key(|(span, _)| std::cmp::Reverse(span.len()));
    spans.dedup_by_key(|(span, _)| *span);
    for (span, mark) in spans {
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        let mut from = 0;
        while let Some(found) = text[from..].find(span) {
            let at = from + found;
            let end = at + span.len();
            let line_start = text[..at].rfind('\n').map_or(0, |newline| newline + 1);
            let line_end = text[end..].find('\n').map_or(text.len(), |newline| end + newline);
            let already = text[end..].starts_with(&format!(" {DEFERRED_MARK}")) || text[end..].starts_with(&format!(" {MISSING_MARK}"));
            if !already && directive_mark(&text[line_start..line_end]).is_none() {
                out.push_str(&text[done..end]);
                out.push(' ');
                out.push_str(mark);
                done = end;
            }
            from = end;
        }
        out.push_str(&text[done..]);
        text = out;
    }
    let conditions: Vec<(&str, &str)> = deferrals
        .iter()
        .filter(|deferral| deferral.construct == DeferredConstruct::BlockCondition)
        .map(|deferral| (deferral.authored.as_str(), mark_for(deferral)))
        .collect();
    if directive_lines.is_empty() && conditions.is_empty() {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (body, ending) = line.strip_suffix('\n').map_or((line, ""), |body| (body, "\n"));
        let trimmed = body.trim();
        let mark = directive_mark(body).or_else(|| {
            trimmed
                .starts_with("::block")
                .then(|| conditions.iter().find(|(condition, _)| trimmed.contains(condition)).map(|(_, mark)| *mark))
                .flatten()
        });
        out.push_str(body);
        if let Some(mark) = mark {
            out.push(' ');
            out.push_str(mark);
        }
        out.push_str(ending);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deferral(construct: DeferredConstruct, authored: &str) -> Deferral {
        Deferral {
            construct,
            reason: DeferralReason::Command { command: "git branch".into() },
            authored: authored.into(),
            key: None,
            line: None,
        }
    }

    #[test]
    fn each_construct_left_as_written_is_marked_and_nothing_else_is() {
        let prompt = "On {{ branch }} for main.\n::shell git log\n::file https://example.com/x.md\n::block when=\"branch == 'x'\"\nbody\n::end-block\nplain line\n";
        let deferrals = [
            deferral(DeferredConstruct::Interpolation, "{{ branch }}"),
            deferral(DeferredConstruct::ShellDirective, "::shell git log"),
            deferral(DeferredConstruct::Transclusion, "::file https://example.com/x.md"),
            deferral(DeferredConstruct::BlockCondition, "branch == 'x'"),
            deferral(DeferredConstruct::FrontmatterValue, "$(git branch)"),
        ];

        assert_eq!(
            marked(prompt, &deferrals),
            format!(
                "On {{{{ branch }}}} {DEFERRED_MARK} for main.\n::shell git log {DEFERRED_MARK}\n::file https://example.com/x.md {DEFERRED_MARK}\n::block when=\"branch == 'x'\" {DEFERRED_MARK}\nbody\n::end-block\nplain line\n"
            )
        );
        assert_eq!(marked(prompt, &[]), prompt);
    }

    #[test]
    fn a_collection_left_as_written_is_marked_on_its_opening_line() {
        let region = "::filter items \"i => length(seq.outputs) > 0\"\n- {{ i }}\n::end-filter\n";
        let prompt = format!("Before.\n{region}After.\n");
        let deferrals = [deferral(DeferredConstruct::Collection, region)];

        assert_eq!(
            marked(&prompt, &deferrals),
            format!(
                "Before.\n::filter items \"i => length(seq.outputs) > 0\" {DEFERRED_MARK}\n- {{{{ i }}}}\n::end-filter\nAfter.\n"
            )
        );
    }

    #[test]
    fn a_directive_whose_target_reads_a_missing_input_carries_one_mark() {
        let missing = |construct, authored: &str| Deferral {
            reason: DeferralReason::MissingInput { name: "topic".into() },
            ..deferral(construct, authored)
        };
        let prompt = "See {{ topic }}.\n::file ./{{ topic }}.md\n";
        let deferrals = [
            missing(DeferredConstruct::Interpolation, "{{ topic }}"),
            missing(DeferredConstruct::Transclusion, "::file ./{{ topic }}.md"),
        ];

        assert_eq!(
            marked(prompt, &deferrals),
            format!("See {{{{ topic }}}} {MISSING_MARK}.\n::file ./{{{{ topic }}}}.md {MISSING_MARK}\n")
        );
    }
}
