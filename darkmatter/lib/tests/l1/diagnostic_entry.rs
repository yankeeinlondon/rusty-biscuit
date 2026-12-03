//! The shared terminal log entry of a finding (`DiagnosticEntry`): the frame,
//! literal text, links, evidence, and the authored excerpt at any width.

use std::path::{Path, PathBuf};

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::discovery::detection::ColorDepth;
use biscuit_terminal::terminal::Terminal;
use darkmatter::findings::{
    Diagnostic, DiagnosticEntry, DiagnosticExcerpt, DiagnosticRelated, DiagnosticSource, ReferenceDetails, Severity,
};

fn terminal(width: u32, color: bool, links: bool) -> Terminal {
    let mut term = Terminal::new_optimistic(width);
    term.color_depth = if color { ColorDepth::TrueColor } else { ColorDepth::None };
    term.osc_link_support = links;
    term
}

fn plain(width: u32) -> Terminal {
    terminal(width, false, false)
}

/// A file path that is absolute on the host OS.
fn absolute(name: &str) -> PathBuf {
    std::env::temp_dir().join("entry-fixture").join(name)
}

/// The parse failure of the spec's example, located with its excerpt.
fn parse_failure() -> Diagnostic {
    let file = absolute("e.md");
    let text = "---\nname: World\n---\nHello {{ upper(name }}.\n";
    let offset = text.find("{{").unwrap();
    Diagnostic::actionable(
        "dm.expression.parse_failure",
        Severity::Error,
        "interpolation of `upper(name` failed: parse error: Expected ')', found '<EOF>' at position 10",
        "review the expression and the values it references",
    )
    .with_source(DiagnosticSource::at(Some(file.clone()), 4, 7))
    .with_excerpt(DiagnosticExcerpt::at_offset(Some(file), text, offset, 4, 7))
}

#[test]
fn an_entry_frames_the_record_with_its_location_excerpt_and_hint() {
    let launch = absolute("");
    let rendered = DiagnosticEntry::new(&parse_failure(), Some(&launch)).render(&plain(80));
    assert_eq!(
        rendered,
        "■ Error (dm.expression.parse_failure)\n\
         ┃ interpolation of `upper(name` failed: parse error: Expected ')', found\n\
         ┃ '<EOF>' at position 10\n\
         ┃\n\
         ┃ e.md:4:7\n\
         ┃ 4 │ Hello {{ upper(name }}.\n\
         ┃   │       ^\n\
         ┃\n\
         ┃ hint: review the expression and the values it references"
    );
}

#[test]
fn every_severity_has_its_label_and_a_plain_profile_writes_no_escapes() {
    for (severity, label) in [(Severity::Error, "Error"), (Severity::Warning, "Warning"), (Severity::Info, "Info")] {
        let record = Diagnostic::projected("dm.test.code", severity, "message", None);
        let rendered = DiagnosticEntry::new(&record, None).render(&plain(80));
        assert_eq!(rendered, format!("■ {label} (dm.test.code)\n┃ message"));
        assert!(!rendered.contains('\u{1b}'));
        // A color terminal colors the marker and the bar alike.
        let colored = DiagnosticEntry::new(&record, None).render(&terminal(80, true, false));
        let (header, body) = colored.split_once('\n').unwrap();
        let marker_at = header.find('■').unwrap();
        let sgr = &header[header[..marker_at].rfind('\u{1b}').unwrap()..marker_at];
        assert!(sgr.starts_with("\u{1b}[38;2;"), "{header:?}");
        assert!(body.contains(sgr), "the bar shares the marker's color: {colored:?}");
    }
}

#[test]
fn authored_markup_links_and_controls_stay_literal_text() {
    let record = Diagnostic::actionable(
        "dm.test.code",
        Severity::Warning,
        "<b>bold</b> `code` snake_case [x](https://example.com) \u{1b}[31mred\u{7}",
        "keep `a_b`",
    );
    let rendered = DiagnosticEntry::new(&record, None).render(&terminal(120, false, true));
    assert!(rendered.contains("<b>bold</b> `code` snake_case [x](https://example.com) \\e[31mred\\x07"), "{rendered:?}");
    assert!(rendered.contains("hint: keep `a_b`"), "{rendered:?}");
    // No authored link and no raw control reaches the terminal.
    assert!(!rendered.contains('\u{1b}'), "{rendered:?}");
    assert!(!rendered.contains('\u{7}'));
}

#[test]
fn only_the_proven_location_is_a_link() {
    let record = parse_failure();
    let rendered = DiagnosticEntry::new(&record, Some(&absolute(""))).render(&terminal(80, false, true));
    let opens: Vec<&str> = rendered.match_indices("\u{1b}]8;").map(|(at, _)| &rendered[at..]).collect();
    // One link: open and close.
    assert_eq!(opens.len(), 2, "{rendered:?}");
    let open = opens[0];
    assert!(open.starts_with("\u{1b}]8;line=4:column=7;file://"), "{open:?}");
    let location_line = rendered.lines().find(|line| line.contains("e.md:4:7")).unwrap();
    assert!(location_line.contains("\u{1b}]8;line=4"), "the link sits on the location line: {location_line:?}");
    // A relative path is never linked.
    let relative = Diagnostic::projected("dm.test.code", Severity::Error, "m", None)
        .with_source(DiagnosticSource::at(Some("notes/e.md".into()), 2, 1));
    let rendered = DiagnosticEntry::new(&relative, None).render(&terminal(80, false, true));
    assert!(!rendered.contains("\u{1b}]8;"), "{rendered:?}");
    assert!(rendered.contains("notes/e.md:2:1"));
}

#[test]
fn reference_evidence_and_related_locations_are_listed_in_order() {
    let launch = absolute("");
    let record = Diagnostic::actionable("dm.reference.missing_transclusion", Severity::Error, "file not found", "create it")
        .with_source(DiagnosticSource::at(Some(absolute("doc.md")), 3, 1))
        .with_note("a note")
        .with_display_note("the value came from a command-line override")
        .with_reference_details(ReferenceDetails {
            construct: Some("::file".into()),
            reference: Some("./gone.md".into()),
            failure: Some("no-match".into()),
            resolved: Some(biscuit_file::to_forward_slash_string(&absolute("gone.md"))),
            suggestions: Some(vec!["./gome.md".into()]),
            ..Default::default()
        })
        .with_related(DiagnosticRelated {
            message: "first declared here".into(),
            source: DiagnosticSource::at(Some(absolute("other.md")), 7, 2),
        });
    let rendered = DiagnosticEntry::new(&record, Some(&launch)).render(&plain(80));
    assert_eq!(
        rendered,
        "■ Error (dm.reference.missing_transclusion)\n\
         ┃ file not found\n\
         ┃\n\
         ┃ a note\n\
         ┃ the value came from a command-line override\n\
         ┃ ::file ./gone.md\n\
         ┃ resolved to gone.md\n\
         ┃ did you mean: ./gome.md\n\
         ┃ failure: no-match\n\
         ┃\n\
         ┃ doc.md:3:1\n\
         ┃\n\
         ┃ other.md:7:2: first declared here\n\
         ┃\n\
         ┃ hint: create it"
    );
}

#[test]
fn a_narrow_width_keeps_the_location_and_the_caret_on_its_character() {
    let file = absolute("wide.md");
    let line = format!("{}{{{{ bad( }}}}{}", "x".repeat(70), "y".repeat(40));
    let offset = line.find("{{").unwrap();
    let record = Diagnostic::projected("dm.test.code", Severity::Error, "failed", None)
        .with_source(DiagnosticSource::at(Some(file.clone()), 1, offset + 1))
        .with_excerpt(DiagnosticExcerpt::at_offset(Some(file), &line, offset, 1, offset + 1));
    for width in [30u32, 40, 60] {
        let rendered = DiagnosticEntry::new(&record, Some(&absolute(""))).render(&plain(width));
        let lines: Vec<&str> = rendered.lines().collect();
        assert!(
            lines.iter().all(|row| biscuit_terminal::utils::block_constraint::visible_width(row) <= width),
            "{width}: {rendered}"
        );
        assert!(lines.iter().any(|row| *row == format!("┃ wide.md:1:{}", offset + 1)), "{rendered}");
        let source = lines.iter().position(|row| row.starts_with("┃ 1 │ ")).expect("the source row");
        let caret = lines[source + 1];
        let column = caret.chars().count() - 1;
        let marked: String = lines[source].chars().skip(column).take(2).collect();
        assert_eq!(marked, "{{", "{width}: {rendered}");
    }
}

#[test]
fn tabs_and_wide_characters_keep_the_caret_aligned() {
    let file = absolute("t.md");
    let line = "\t日本 {{ x }}";
    let offset = line.find("{{").unwrap();
    let record = Diagnostic::projected("dm.test.code", Severity::Warning, "m", None)
        .with_source(DiagnosticSource::at(Some(file.clone()), 9, 5))
        .with_excerpt(DiagnosticExcerpt::at_offset(Some(file), line, offset, 9, 5));
    let rendered = DiagnosticEntry::new(&record, Some(&absolute(""))).render(&plain(80));
    assert!(rendered.ends_with("┃ 9 │     日本 {{ x }}\n┃   │          ^"), "{rendered}");
}

#[test]
fn a_stale_or_inserted_excerpt_is_not_shown() {
    let mut record = parse_failure();
    record.source.as_mut().unwrap().line = Some(5);
    let rendered = DiagnosticEntry::new(&record, None).render(&plain(80));
    assert!(!rendered.contains(" │ "), "a moved location drops its excerpt: {rendered}");
    let mut inserted = parse_failure();
    inserted.source.as_mut().unwrap().inserted = true;
    let rendered = DiagnosticEntry::new(&inserted, None).render(&plain(80));
    assert!(!rendered.contains(" │ "), "inserted text has no document excerpt: {rendered}");
    // A file-only location still appears.
    let file_only = Diagnostic::projected("dm.test.code", Severity::Error, "m", None)
        .with_source(DiagnosticSource::file_only(Some(absolute("f.md"))));
    let rendered = DiagnosticEntry::new(&file_only, Some(Path::new(&absolute("")))).render(&plain(80));
    assert!(rendered.ends_with("┃\n┃ f.md"), "{rendered}");
}
