//! The shared terminal log entry of a finding (`DiagnosticEntry`): the frame,
//! literal text, links, evidence, and the authored excerpt at any width.

use std::path::{Path, PathBuf};

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::discovery::detection::ColorDepth;
use biscuit_terminal::terminal::Terminal;
use renderable::browser::BrowserRenderable;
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
         ┃\n\
         ┃ interpolation of `upper(name` failed: parse error: Expected ')', found '<EOF>'\n\
         ┃ at position 10\n\
         ┃\n\
         ┃ e.md\n\
         ┃\n\
         ┃ ▶ Hello {{ upper(name }}.\n\
         ┃         ^\n\
         ┃\n\
         ┃ hint: review the expression and the values it references"
    );
}

#[test]
fn every_severity_has_its_label_and_a_plain_profile_writes_no_escapes() {
    for (severity, label) in [(Severity::Error, "Error"), (Severity::Warning, "Warning"), (Severity::Info, "Info")] {
        let record = Diagnostic::projected("dm.test.code", severity, "message", None);
        let rendered = DiagnosticEntry::new(&record, None).render(&plain(80));
        assert_eq!(rendered, format!("■ {label} (dm.test.code)\n┃\n┃ message"));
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
fn authored_markup_and_controls_stay_literal_text() {
    let record = Diagnostic::actionable(
        "dm.test.code",
        Severity::Warning,
        "<b>bold</b> `code` snake_case [x](https://example.com) \u{1b}[31mred\u{7}",
        "keep `a_b`",
    );
    let rendered = DiagnosticEntry::new(&record, None).render(&terminal(120, false, true));
    assert!(rendered.contains("<b>bold</b> `code` snake_case "), "{rendered:?}");
    assert!(rendered.contains(" \\e[31mred\\x07"), "{rendered:?}");
    assert!(rendered.contains("hint: keep `a_b`"), "{rendered:?}");
    // The message's own web link is the one escape that reaches the terminal.
    assert_eq!(rendered.replace("\u{1b}]8;;https://example.com\u{1b}\\x\u{1b}]8;;\u{1b}\\", "").matches('\u{1b}').count(), 0, "{rendered:?}");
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
    assert!(open.starts_with("\u{1b}]8;;file://"), "{open:?}");
    assert!(rendered.contains("e.md\u{1b}\\e.md\u{1b}]8;;"), "a bare URI around a file-only label: {rendered:?}");
    // A relative path is never linked.
    let relative = Diagnostic::projected("dm.test.code", Severity::Error, "m", None)
        .with_source(DiagnosticSource::at(Some("notes/e.md".into()), 2, 1));
    let rendered = DiagnosticEntry::new(&relative, None).render(&terminal(80, false, true));
    assert!(!rendered.contains("\u{1b}]8;"), "{rendered:?}");
    assert!(rendered.ends_with("┃ notes/e.md"));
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
         ┃\n\
         ┃ file not found\n\
         ┃\n\
         ┃ a note\n\
         ┃ the value came from a command-line override\n\
         ┃ ::file ./gone.md\n\
         ┃ resolved to gone.md\n\
         ┃ did you mean: ./gome.md\n\
         ┃ failure: no-match\n\
         ┃\n\
         ┃ doc.md\n\
         ┃\n\
         ┃ other.md: first declared here\n\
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
        assert!(lines.contains(&"┃ wide.md"), "{rendered}");
        let at = lines.iter().position(|row| row.ends_with('^')).expect("the caret row");
        let (source, caret) = (at - 1, lines[at]);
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
    assert!(rendered.ends_with("┃ ▶     日本 {{ x }}\n┃            ^"), "{rendered}");
}

#[test]
fn a_stale_or_inserted_excerpt_is_not_shown() {
    let mut record = parse_failure();
    record.source.as_mut().unwrap().line = Some(5);
    let rendered = DiagnosticEntry::new(&record, None).render(&plain(80));
    assert!(!rendered.contains('▶'), "a moved location drops its excerpt: {rendered}");
    let mut inserted = parse_failure();
    inserted.source.as_mut().unwrap().inserted = true;
    let rendered = DiagnosticEntry::new(&inserted, None).render(&plain(80));
    assert!(!rendered.contains('▶'), "inserted text has no document excerpt: {rendered}");
    // A file-only location still appears.
    let file_only = Diagnostic::projected("dm.test.code", Severity::Error, "m", None)
        .with_source(DiagnosticSource::file_only(Some(absolute("f.md"))));
    let rendered = DiagnosticEntry::new(&file_only, Some(Path::new(&absolute("")))).render(&plain(80));
    assert!(rendered.ends_with("┃\n┃ f.md"), "{rendered}");
}

#[test]
fn the_header_is_a_bold_severity_and_an_italic_code() {
    let rendered = DiagnosticEntry::new(&parse_failure(), None).render(&terminal(120, true, false));
    let header = rendered.lines().next().unwrap();
    let title = header.find("Error").expect("the severity");
    let code = header.find("(dm.expression.parse_failure)").expect("the code");
    assert!(header[..title].contains("\u{1b}[1m"), "{header:?}");
    assert!(!header[..title].contains("\u{1b}[3m"), "{header:?}");
    assert!(header[title..code].contains("\u{1b}[3m"), "{header:?}");
    let ended = header[title..code].contains("\u{1b}[22m") || header[title..code].contains("\u{1b}[0m");
    assert!(ended, "the code is not bold: {header:?}");
}

#[test]
fn a_message_draws_its_code_as_a_pill_and_links_only_web_addresses() {
    let message = "use `max(a)`, see [the guide](https://example.com/g) not [here](./x.md) or [run](file:///etc/passwd)";
    let record = Diagnostic::projected("dm.test.code", Severity::Error, message, None);
    let rendered = DiagnosticEntry::new(&record, None).render(&terminal(200, true, true));
    assert!(!rendered.contains("\u{1b}[7m"), "no reverse video: {rendered:?}");
    let code = rendered.find("max(a)").expect("the code span");
    let opened = &rendered[rendered[..code].rfind("use ").unwrap()..code];
    assert!(opened.contains("48;2;"), "a background behind the code: {rendered:?}");
    assert!(rendered.contains("\u{1b}]8;;https://example.com/g\u{1b}\\"), "{rendered:?}");
    assert_eq!(rendered.matches("\u{1b}]8;").count(), 2, "one link, opened and closed: {rendered:?}");
    assert!(rendered.contains("[here](./x.md) or [run](file:///etc/passwd)"), "{rendered:?}");
    let html = DiagnosticEntry::new(&record, None).render_html_fragment().render();
    assert!(html.contains("<code>max(a)</code>") && html.contains("href=\"https://example.com/g\""), "{html}");
    assert!(!html.contains("href=\"./x.md\"") && !html.contains("href=\"file:"), "{html}");
}

#[test]
fn the_portable_views_hold_a_code_block_and_the_plain_entry_keeps_its_caret() {
    let entry = DiagnosticEntry::new(&parse_failure(), Some(&absolute("")));
    let markdown = entry.markdown();
    assert!(markdown.contains("**Error** _(dm.expression.parse_failure)_"), "{markdown}");
    assert!(markdown.contains("Hello {{ upper(name }}.\n> ```"), "{markdown}");
    assert!(markdown.contains("> ```m"), "the fence names the file's language: {markdown}");
    for absent in ["▶", "^", "│", "\u{1b}"] {
        assert!(!markdown.contains(absent), "{absent:?}: {markdown}");
    }
    let html = entry.render_html_fragment().render();
    assert!(html.contains("<pre") && html.contains("<code"), "{html}");
    assert!(html.contains("status-block__header") && html.contains("excerpt-highlight"), "{html}");
    assert!(!html.contains("white-space:nowrap"), "a long message wraps on a page: {html}");
    assert!(entry.render(&plain(80)).contains("┃ ▶ Hello {{ upper(name }}.\n┃         ^\n"));
}

#[test]
fn a_heading_anchor_survives_only_in_the_portable_link() {
    let file = absolute("doc.md");
    let mut source = DiagnosticSource::at(Some(file.clone()), 12, 3);
    source.section = Some("set-up".into());
    let record = Diagnostic::projected("dm.test.code", Severity::Error, "m", None).with_source(source);
    let entry = DiagnosticEntry::new(&record, Some(&absolute("")));
    let markdown = entry.markdown();
    let html = entry.render_html_fragment().render();
    assert!(markdown.contains("[doc.md](") && markdown.contains("doc.md#set-up"), "{markdown}");
    assert!(html.contains("doc.md#set-up\""), "{html}");
    let uri = url::Url::from_file_path(&file).unwrap();
    let terminal = entry.render(&terminal(120, false, true));
    assert!(terminal.contains(&format!("\u{1b}]8;;{uri}\u{1b}\\doc.md\u{1b}]8;;")), "{terminal:?}");
    for view in [markdown, html, terminal] {
        for position in ["line=", "column=", "heading=", ":12"] {
            assert!(!view.contains(position), "{position}: {view:?}");
        }
    }
}
