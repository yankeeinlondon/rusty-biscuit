//! The reference report: grouping, wording, summaries, and every output's
//! location link, from real validation runs in fixture directories wherever a
//! run can produce the case.

use std::path::{Path, PathBuf};
use std::time::Duration;

use biscuit_terminal::output::{OutputTarget, render_output};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeOptions, ComposeSource};
use darkmatter::markdown::reference::validate::{
    ReferenceIssue, ReferenceIssueCode, ReferenceReportVisibility, ReferenceSeverity, ReferenceValidationOptions,
    ReferenceValidationReport, ValidationReportView,
};
use darkmatter::markdown::reference::{
    ReferenceGraphOptions, ReferenceKind, ReferenceOrigin, ReferenceReportDocument,
    ReferenceSyntax,
};
use renderable::output::{CommandOutput, OutputOptions, TerminalProfile, Width};
use renderable::color::{ColorDepth, ColorMode};

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        Self { _dir: dir, root }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    fn report(&self, path: &Path) -> ReferenceValidationReport {
        let mut options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(
            &crate::request_support::request_at(&self.root, ComposeOptions::new()),
        ));
        options.validate_fragments = true;
        Markdown::try_from(path).unwrap().validate_references(options).unwrap()
    }

    fn view(&self, path: &Path) -> ValidationReportView {
        ValidationReportView::new(self.report(path)).with_launch_dir(&self.root)
    }

    fn uri(&self, name: &str) -> String {
        url::Url::from_file_path(self.root.join(name)).unwrap().to_string()
    }

    fn path_text(&self, name: &str) -> String {
        biscuit_file::to_forward_slash_string(&self.root.join(name))
    }
}

fn plain(view: &ValidationReportView) -> String {
    fold(view, OutputTarget::Plain, 0)
}

fn fold(view: &ValidationReportView, target: OutputTarget, verbosity: u8) -> String {
    let options = OutputOptions::new(Width::Unlimited, TerminalProfile::plain()).with_verbosity(verbosity);
    render_output(view, target, &options).unwrap().text
}

fn osc8(view: &ValidationReportView) -> String {
    let profile = TerminalProfile {
        color_depth: ColorDepth::TrueColor,
        color_mode: ColorMode::Dark,
        is_tty: true,
        hyperlinks: true,
        italics: true,
        ..TerminalProfile::plain()
    };
    render_output(view, OutputTarget::Terminal, &OutputOptions::new(Width::Unlimited, profile)).unwrap().text
}

/// An issue no local validation run produces.
fn issue(code: ReferenceIssueCode, severity: ReferenceSeverity, source: ComposeSource, reference: &str) -> ReferenceIssue {
    ReferenceIssue {
        code,
        message: reference.to_string(),
        severity,
        kind: ReferenceKind::Hyperlink,
        reference_display: reference.to_string(),
        reference_id: reference.to_string(),
        origin: ReferenceOrigin {
            source,
            line: 1,
            span: 0..1,
            syntax: ReferenceSyntax::MarkdownLink,
            authored: None,
            section: None,
        },
        included_via: Vec::new(),
        detail: None,
        failure: None,
        supplier: None,
        resolution: None,
        event: Default::default(),
        target_error: None,
    }
}

fn report_of(issues: Vec<ReferenceIssue>, scanned: usize) -> ReferenceValidationReport {
    ReferenceValidationReport { references_scanned: scanned, issues, ..Default::default() }
}

fn file_source(name: &str) -> ComposeSource {
    ComposeSource::File(PathBuf::from("/fixture").join(name))
}

fn rows_with<'a>(text: &'a str, needle: &str) -> Vec<&'a str> {
    text.lines().filter(|line| line.contains(needle)).collect()
}

/// The header rows of the report's log entries.
fn entry_headers(text: &str) -> Vec<&str> {
    text.lines().map(str::trim_start).filter(|line| line.starts_with("■ ")).collect()
}

/// `text` rendered at `columns` in a plain profile.
fn plain_at(view: &ValidationReportView, columns: u32) -> String {
    let options = OutputOptions::new(Width::Columns(columns), TerminalProfile::plain());
    render_output(view, OutputTarget::Plain, &options).unwrap().text
}

/// Every excerpt's caret sits under a cell of the source row above it.
fn assert_carets_aligned(text: &str) {
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let marks = line.trim_end_matches('^');
        if marks.len() == line.len() {
            continue;
        }
        let (margin, caret) = marks.split_once('┃').expect("the caret row is framed");
        assert!(caret.chars().all(char::is_whitespace), "a caret row holds only carets: {text}");
        let source = lines[index - 1];
        assert!(source.starts_with(&format!("{margin}┃ ")), "a source row above the caret: {text}");
        assert!(line.trim_end().chars().count() <= source.chars().count(), "the carets are past the source row: {text}");
    }
}

#[test]
fn a_report_reads_as_title_group_rows_and_summary() {
    let fixture = Fixture::new();
    let path = fixture.write(
        "docs/types.md",
        "# Types\n\n[one](./one.md)\n\n## Setup\n\n![two](./two.png) [frag](#nope)\n",
    );
    let view = ValidationReportView::new(fixture.report(&path)).with_launch_dir(&fixture.root);

    assert_eq!(
        plain(&view),
        "\
Broken references in types.md

docs/types.md

  ■ Error: Missing File for Link: ./one.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./one.md`. Create the file, or correct the link.
  ┃
  ┃ docs/types.md
  ┃
  ┃   # Types
  ┃
  ┃ ▶ [one](./one.md)
  ┃   ^^^^^^^^^^^^^^^
  ┃
  ┃   ## Setup

  ■ Error: Missing File for Image: ./two.png (image/missing-file)
  ┃
  ┃ No file exists at the image source `./two.png`. Add the image file, or correct the source.
  ┃
  ┃ docs/types.md
  ┃
  ┃   ## Setup
  ┃
  ┃ ▶ ![two](./two.png) [frag](#nope)
  ┃   ^^^^^^^^^^^^^^^^^

  ■ Error: Missing Heading for Link: #nope (link/missing-anchor)
  ┃
  ┃ The hyperlink `#nope` names the heading `#nope`, and no heading of the target matches it.
  ┃
  ┃ Correct the anchor to a heading the target has, or add that heading.
  ┃
  ┃ docs/types.md
  ┃
  ┃   ## Setup
  ┃
  ┃ ▶ ![two](./two.png) [frag](#nope)
  ┃                     ^^^^^^^^^^^^^

Checked 3 references across 1 document: 0 ok, 3 broken
  2 × file not found · 1 × no matching heading"
    );
}

/// The published message carries the remedy and the glob advice once; no
/// evidence row or hint repeats them.
#[test]
fn a_report_has_no_verdict_or_kind_heading_and_says_each_fact_once() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "[a](./a*.md)\n");
    let text = plain(&fixture.view(&path));
    for banned in ["is not valid", "Invalid Hyperlink", "references scanned"] {
        assert!(!text.contains(banned), "{banned}: {text}");
    }
    assert!(rows_with(&text, "failure: no-match").is_empty(), "{text}");
    assert_eq!(rows_with(&text, "literally").len(), 1, "{text}");
    assert_eq!(rows_with(&text, "Create the file").len(), 1, "{text}");
    assert_eq!(serde_json::to_value(fixture.view(&path).as_data()).unwrap()["issues"][0]["code"], "MissingLocalTarget");
}

#[test]
fn documents_with_equal_file_names_differ_by_relative_path() {
    let fixture = Fixture::new();
    fixture.write("a/doc.md", "[x](./x.md)\n");
    fixture.write("b/doc.md", "[y](./y.md)\n");
    let path = fixture.write("root.md", "::file a/doc.md\n\n::file b/doc.md\n");
    let text = plain(&fixture.view(&path));
    assert!(text.lines().any(|line| line == "a/doc.md (transcluded at root.md)"), "{text}");
    assert!(text.lines().any(|line| line == "b/doc.md (transcluded at root.md)"), "{text}");
    assert!(text.contains("Checked 4 references across 3 documents: 2 ok, 2 broken"), "{text}");
}

#[test]
fn a_deep_issue_shows_its_whole_trail_outermost_first() {
    let fixture = Fixture::new();
    fixture.write("leaf.md", "\n[x](./x.md)\n");
    fixture.write("mid.md", "---\ntitle: t\n---\n\n\n::file leaf.md\n");
    let path = fixture.write("root.md", "# Root\n\n::file mid.md\n");
    let view = fixture.view(&path);

    let text = plain(&view);
    assert!(text.contains("leaf.md (transcluded at root.md → mid.md)"), "{text}");
    assert!(text.contains("┃ leaf.md\n"), "{text}");

    let data = serde_json::to_value(view.as_data()).unwrap();
    let issue = &data["issues"][0];
    let via = issue["included_via"].as_array().unwrap();
    assert_eq!(via.len(), 2);
    assert_eq!(via[0]["line"], 3);
    assert_eq!(via[1]["line"], 6);
    assert_eq!(std::path::Path::new(via[1]["file"].as_str().unwrap()), fixture.root.join("mid.md"));
}

#[test]
fn a_child_included_twice_is_two_groups_and_one_document() {
    let fixture = Fixture::new();
    fixture.write("child.md", "[x](./x.md)\n");
    let path = fixture.write("twice.md", "::file child.md\n\ntext\n\n::file child.md\n");
    let report = fixture.report(&path);
    assert_eq!(report.document_count(), 2);
    assert_eq!(report.issues.len(), 2);
    assert_eq!(report.references_scanned, 4, "references count per occurrence");

    let text = plain(&ValidationReportView::new(report).with_launch_dir(&fixture.root));
    assert_eq!(text.matches("child.md (transcluded at twice.md)").count(), 2, "{text}");
    assert!(text.contains("Checked 4 references across 2 documents: 2 ok, 2 broken"), "{text}");
}

#[test]
fn copies_of_a_nested_child_keep_their_own_whole_trails() {
    let fixture = Fixture::new();
    fixture.write("leaf.md", "[x](./x.md)\n");
    fixture.write("mid.md", "text\n\n::file leaf.md\n");
    let path = fixture.write("root.md", "::file mid.md\n\ntext\n\n::file mid.md\n");
    let text = plain(&fixture.view(&path));
    assert_eq!(text.matches("leaf.md (transcluded at root.md → mid.md)").count(), 2, "{text}");
}

#[test]
fn the_root_group_comes_first_whatever_the_walk_reaches_first() {
    let fixture = Fixture::new();
    fixture.write("child.md", "[in child](./child-missing.md)\n");
    let path = fixture.write("root.md", "::file child.md\n\n[in root](./root-missing.md)\n");
    let text = plain(&fixture.view(&path));
    let root = text.find("./root-missing.md").unwrap();
    let child = text.find("./child-missing.md").unwrap();
    assert!(root < child, "{text}");
}

#[test]
fn clean_documents_still_count() {
    let fixture = Fixture::new();
    fixture.write("clean.md", "no references here\n");
    let path = fixture.write("root.md", "::file clean.md\n");
    let report = fixture.report(&path);
    assert_eq!(
        report.documents,
        vec![
            ReferenceReportDocument {
                source: ComposeSource::File(path.clone()),
                included_via: Vec::new(),
                tolerates_invalid_references: false,
            },
            ReferenceReportDocument {
                source: ComposeSource::File(fixture.root.join("clean.md")),
                included_via: vec![darkmatter::markdown::reference::ReferenceTrailStep {
                    file: ComposeSource::File(path.clone()),
                    line: Some(1),
                    authored_offset: None,
                    section: None,
                }],
                tolerates_invalid_references: false,
            },
        ]
    );
    assert_eq!(plain(&fixture.view(&path)), "Checked 1 reference across 2 documents: all ok");
}

/// Each copy records whether composition tolerates an invalid inclusion it
/// writes, decided on the copy as prepared: its own `ignore_invalid`. The
/// baseline isolates the key, so a parent's never reaches a child.
#[test]
fn each_document_copy_records_whether_it_tolerates_invalid_inclusions() {
    let fixture = Fixture::new();
    fixture.write("own.md", "---\nignore_invalid: true\n---\n::file gone.md\n");
    fixture.write("plain.md", "::file gone.md\n");
    fixture.write("refuses.md", "---\nignore_invalid: false\n---\n::file gone.md\n");
    let tolerance = |root: &Path| -> Vec<(String, bool)> {
        fixture
            .report(root)
            .documents
            .iter()
            .map(|document| {
                let ComposeSource::File(path) = &document.source else { panic!("a file copy") };
                (path.file_name().unwrap().to_string_lossy().into_owned(), document.tolerates_invalid_references)
            })
            .collect()
    };

    let root = fixture.write("root.md", "::file own.md\n::file plain.md\n");
    assert_eq!(tolerance(&root), [("root.md".into(), false), ("own.md".into(), true), ("plain.md".into(), false)]);
    let root = fixture.write("tolerant.md", "---\nignore_invalid: true\n---\n::file plain.md\n::file refuses.md\n");
    assert_eq!(
        tolerance(&root),
        [("tolerant.md".into(), true), ("plain.md".into(), false), ("refuses.md".into(), false)]
    );
}

#[test]
fn a_remote_group_shows_its_url_unlinked() {
    let url: url::Url = "https://example.com/page.md".parse().unwrap();
    let source = ComposeSource::Url(url);
    let report = report_of(
        vec![issue(ReferenceIssueCode::MissingFragmentTarget, ReferenceSeverity::Error, source.clone(), "#x")],
        1,
    );
    let view = ValidationReportView::new(report).with_root_source(source);

    let text = plain(&view);
    assert_eq!(
        text,
        "\
Broken references in https://example.com/page.md

https://example.com/page.md

  ■ Error: Missing Heading for Link: #x (link/missing-anchor)
  ┃
  ┃ The hyperlink `#x` names the heading `#x`, and no heading of the target matches it.
  ┃
  ┃ Correct the anchor to a heading the target has, or add that heading.
  ┃
  ┃ https://example.com/page.md

Checked 1 reference across 0 documents: 0 ok, 1 broken"
    );
    assert!(!osc8(&view).contains("\x1b]8;;https"), "{:?}", osc8(&view));
    assert!(!fold(&view, OutputTarget::Markdown, 0).contains("](https"));
}

#[test]
fn an_in_memory_row_shows_its_source_name_without_a_position() {
    let md = Markdown::new("[a](https://[bad)\n");
    let options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(
        &crate::request_support::request(ComposeOptions::new()),
    ));
    let report = md.validate_references(options).unwrap();
    assert_eq!(report.issues[0].code, ReferenceIssueCode::InvalidUrl);
    let text = plain(&ValidationReportView::new(report));
    assert_eq!(rows_with(&text, "invalid IPv6 address").len(), 1, "{text}");
    assert_eq!(entry_headers(&text), ["■ Error: Malformed URL for Link: https://[bad (link/malformed-url)"], "{text}");
    // The group heading names the input; the entry claims no position in it.
    assert!(!text.contains("<stdin>:"), "{text}");
    assert!(!text.contains('▶') && !text.contains(" │ "), "no authored line to show: {text}");
    assert!(text.starts_with("Broken references in <stdin>\n\n<stdin>\n"), "{text}");
}

#[test]
fn every_issue_code_has_its_reason() {
    // A `link/*` or `style/*` template words its own message from the
    // issue's token, so only the families that still read the phrase show it.
    let reasons = [
        (ReferenceIssueCode::MissingLocalTarget, "file not found", false),
        (ReferenceIssueCode::MissingFragmentTarget, "no matching heading", false),
        (ReferenceIssueCode::UnreadableTarget, "unreadable target", false),
        (ReferenceIssueCode::InvalidUrl, "malformed URL", false),
        (ReferenceIssueCode::RemoteUnreachable, "unreachable", false),
        (ReferenceIssueCode::UnsupportedScheme, "unsupported scheme", false),
        (ReferenceIssueCode::MissingSourceContext, "no document context", true),
        (ReferenceIssueCode::RemoteDisallowed, "remote check disabled", true),
        (ReferenceIssueCode::MalformedHtmlTag, "malformed HTML tag", false),
        (ReferenceIssueCode::MalformedCssImport, "malformed CSS import", false),
        (ReferenceIssueCode::MalformedMetaTag, "malformed meta tag", false),
    ];
    for (code, reason, shown) in reasons {
        assert_eq!(code.reason_phrase(), reason);
        let report = report_of(vec![issue(code, ReferenceSeverity::Error, file_source("a.md"), "x")], 1);
        let text = plain(&ValidationReportView::new(report));
        if shown { assert!(text.contains(reason), "{reason}: {text}"); } else { assert!(!text.contains("could not be prepared"), "{reason}: {text}"); }
    }
}

#[test]
fn every_syntax_has_its_construct() {
    let constructs = [
        (ReferenceSyntax::MarkdownLink, "in hyperlink"),
        (ReferenceSyntax::HtmlAnchor, "in hyperlink"),
        (ReferenceSyntax::MarkdownImage, "in image"),
        (ReferenceSyntax::HtmlImage, "in image"),
        (ReferenceSyntax::HtmlVideoTag, "in <video>"),
        (ReferenceSyntax::HtmlAudioTag, "in <audio>"),
        (ReferenceSyntax::HtmlSourceTag, "in <source>"),
        (ReferenceSyntax::HtmlIframeTag, "in <iframe>"),
        (ReferenceSyntax::DirectiveFile, "in ::file"),
        (ReferenceSyntax::DirectiveCode, "in ::code"),
        (ReferenceSyntax::DirectiveUrl, "in ::url"),
        (ReferenceSyntax::DirectiveTocLinking, "in ::toc-linking"),
        (ReferenceSyntax::DirectiveFileLinks, "in ::file-links"),
        (ReferenceSyntax::FrontmatterPrologue, "in prologue:"),
        (ReferenceSyntax::FrontmatterEpilogue, "in epilogue:"),
        (ReferenceSyntax::HtmlLinkTag, "in <link>"),
        (ReferenceSyntax::HtmlScriptTag, "in <script>"),
        (ReferenceSyntax::HtmlStyleTag, "in <style>"),
        (ReferenceSyntax::CssAtImport, "in CSS @import"),
        (ReferenceSyntax::CssFontFaceSrc, "in CSS @font-face"),
        (ReferenceSyntax::HtmlMetaTag, "in <meta>"),
    ];
    for (syntax, construct) in constructs {
        assert_eq!(syntax.construct_phrase(), construct);
        let mut only = issue(ReferenceIssueCode::MissingLocalTarget, ReferenceSeverity::Error, file_source("a.md"), "x");
        only.origin.syntax = syntax;
        let text = plain(&ValidationReportView::new(report_of(vec![only], 1)));
        let named = format!("the {} destination `x`", construct.trim_start_matches("in "));
        assert!(text.contains(&named), "{construct}: {text}");
    }
}

/// A broken link, a link in inserted data (a warning), and a `mailto:` (info).
fn mixed_severity_report() -> ReferenceValidationReport {
    report_of(
        vec![
            issue(ReferenceIssueCode::MissingLocalTarget, ReferenceSeverity::Error, file_source("a.md"), "./gone.md"),
            issue(ReferenceIssueCode::MissingLocalTarget, ReferenceSeverity::Warning, file_source("a.md"), "./data.md"),
            issue(ReferenceIssueCode::UnsupportedScheme, ReferenceSeverity::Info, file_source("a.md"), "mailto:x"),
        ],
        3,
    )
}

#[test]
fn errors_visibility_hides_warnings_and_info_entirely() {
    let text = plain(&ValidationReportView::new(mixed_severity_report()));
    assert!(text.contains("./gone.md"), "{text}");
    assert!(!text.contains("./data.md"), "{text}");
    assert!(!text.contains("mailto:x"), "{text}");
    assert!(!text.contains("warning"), "{text}");
    assert!(text.ends_with("2 ok, 1 broken"), "{text}");
}

#[test]
fn all_visibility_lists_every_severity_and_counts_them_apart() {
    let view = ValidationReportView::new(mixed_severity_report()).with_visibility(ReferenceReportVisibility::All);
    let text = plain(&view);
    for reference in ["./gone.md", "./data.md", "mailto:x"] {
        assert!(text.contains(reference), "{reference}: {text}");
    }
    assert!(text.ends_with("2 ok, 1 broken\n  1 warning · 1 info"), "{text}");

    assert_eq!(
        entry_headers(&text),
        [
            "■ Error: Missing File for Link: ./gone.md (link/missing-file)",
            "■ Warning: Missing File for Link: ./data.md (link/missing-file)",
            "■ Info: Malformed URL for Link: mailto:x (link/malformed-url)",
        ],
        "{text}"
    );

    // Each entry's bar takes its severity's color.
    let colored = osc8(&view);
    let bar = |reference: &str| -> String {
        let row = rows_with(&colored, reference).into_iter().find(|row| row.contains('┃')).expect("an entry body row");
        row[..row.find('┃').unwrap()].to_string()
    };
    let (red, orange, blue) = (bar("./gone.md"), bar("./data.md"), bar("mailto:x"));
    assert!(red.starts_with("  \x1b[38;2;"), "{red:?}");
    assert_ne!(red, orange, "{colored:?}");
    assert_ne!(red, blue, "{colored:?}");
    assert_ne!(orange, blue, "{colored:?}");
}

#[test]
fn warnings_do_not_make_a_report_broken() {
    let warning = issue(ReferenceIssueCode::MissingSourceContext, ReferenceSeverity::Warning, file_source("a.md"), "x");
    let info = issue(ReferenceIssueCode::UnsupportedScheme, ReferenceSeverity::Info, file_source("a.md"), "y");
    let other = issue(ReferenceIssueCode::MissingSourceContext, ReferenceSeverity::Warning, file_source("a.md"), "z");
    let report = report_of(vec![warning, info, other], 3);
    assert!(report.is_valid());

    let all = ValidationReportView::new(report.clone()).with_visibility(ReferenceReportVisibility::All);
    let text = plain(&all);
    assert!(!text.contains("Broken references"), "{text}");
    assert!(text.contains("no document context"), "{text}");
    assert!(text.ends_with("Checked 3 references across 0 documents: all ok\n  2 warnings · 1 info"), "{text}");

    assert_eq!(
        plain(&ValidationReportView::new(report)),
        "Checked 3 references across 0 documents: all ok"
    );
}

fn broken(code: ReferenceIssueCode) -> ReferenceIssue {
    issue(code, ReferenceSeverity::Error, file_source("a.md"), "x")
}

#[test]
fn a_tally_runs_from_most_common_to_least() {
    use ReferenceIssueCode::{InvalidUrl, MissingFragmentTarget, MissingLocalTarget};
    let report = report_of(vec![broken(InvalidUrl), broken(MissingLocalTarget), broken(MissingLocalTarget), broken(MissingFragmentTarget), broken(MissingLocalTarget), broken(MissingFragmentTarget)], 6);
    let text = plain(&ValidationReportView::new(report));
    assert!(text.ends_with("  3 × file not found · 2 × no matching heading · 1 × malformed URL"), "{text}");
}

#[test]
fn a_tally_tie_keeps_first_occurrence() {
    use ReferenceIssueCode::{InvalidUrl, MissingLocalTarget};
    let report = report_of(vec![broken(InvalidUrl), broken(MissingLocalTarget)], 2);
    let text = plain(&ValidationReportView::new(report));
    assert!(text.ends_with("  1 × malformed URL · 1 × file not found"), "{text}");
}

#[test]
fn one_reason_adds_no_tally() {
    let report = report_of(vec![broken(ReferenceIssueCode::InvalidUrl), broken(ReferenceIssueCode::InvalidUrl)], 2);
    let text = plain(&ValidationReportView::new(report));
    assert!(text.ends_with("0 ok, 2 broken"), "{text}");
    assert!(!text.contains('×'), "{text}");
}

#[test]
fn singular_forms_and_empty_documents() {
    let fixture = Fixture::new();
    let empty = fixture.write("empty.md", "nothing here\n");
    assert_eq!(plain(&fixture.view(&empty)), "Checked 0 references across 1 document: all ok");

    let one_ok = fixture.write("ok.md", "[a](https://example.com)\n");
    assert_eq!(plain(&fixture.view(&one_ok)), "Checked 1 reference across 1 document: all ok");

    let one_broken = fixture.write("broken.md", "[a](./gone.md)\n");
    assert!(
        plain(&fixture.view(&one_broken)).ends_with("Checked 1 reference across 1 document: 0 ok, 1 broken"),
    );
}

/// An issue's detail sits in its own entry, once: here the published message
/// already carries both the glob remedy and the URL parser's reason.
#[test]
fn detail_lines_sit_in_their_own_entries_once() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "[glob](./a*.md) [url](https://[bad)\n");
    let report = fixture.report(&path);
    let records = darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostics(&report.issues);
    let malformed = serde_json::to_value(&records[1]).unwrap();
    assert_eq!(malformed["code"], "link/malformed-url");
    assert_eq!(malformed["detail"]["reason"], "invalid_url");
    assert_eq!(malformed["detail"]["parser_message"], "invalid IPv6 address");
    assert!(malformed["message"].as_str().unwrap().contains("invalid IPv6 address"));
    let view = ValidationReportView::new(report).with_launch_dir(&fixture.root);
    let text = plain(&view);
    assert_eq!(
        text,
        "\
Broken references in doc.md

doc.md

  ■ Error: Missing File for Link: ./a*.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./a*.md`. Create the file, or correct the link.
  ┃
  ┃ A link target reads `*`, `?`, and `[` literally. To link a set of files, use `::file-links`, which accepts a glob.
  ┃
  ┃ doc.md
  ┃
  ┃ ▶ [glob](./a*.md) [url](https://[bad)
  ┃   ^^^^^^^^^^^^^^^

  ■ Error: Malformed URL for Link: https://[bad (link/malformed-url)
  ┃
  ┃ The hyperlink destination `https://[bad` is not a valid URL.
  ┃
  ┃ Correct the URL's spelling.
  ┃
  ┃ The URL parser reported: invalid IPv6 address
  ┃
  ┃ doc.md
  ┃
  ┃ ▶ [glob](./a*.md) [url](https://[bad)
  ┃                   ^^^^^^^^^^^^^^^^^^^

Checked 2 references across 1 document: 0 ok, 2 broken
  1 × file not found · 1 × malformed URL"
    );
}

#[test]
fn a_detail_line_wraps_at_a_bounded_width() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "[glob](./a*.md)\n");
    let options = OutputOptions::new(Width::Columns(60), TerminalProfile::plain());
    let text = render_output(&fixture.view(&path), OutputTarget::Plain, &options).unwrap().text;
    assert!(text.lines().all(|line| line.chars().count() <= 60), "{text}");
    assert!(text.contains("literally"), "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_remote_failure_says_its_status_and_a_timeout_its_limit() {
    use wiremock::matchers::any;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    let server = MockServer::start().await;
    Mock::given(any()).respond_with(ResponseTemplate::new(404)).mount(&server).await;
    let slow = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(4)))
        .mount(&slow)
        .await;

    let fixture = Fixture::new();
    let path = fixture.write("doc.md", &format!("[a]({}/a)\n\n[b]({}/b)\n", server.uri(), slow.uri()));
    let mut options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(
        &crate::request_support::request_at(&fixture.root, ComposeOptions::new()),
    ));
    options.validate_remote = true;
    options.remote_timeout = Duration::from_secs(1);
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).unwrap();

    assert_eq!(report.references_scanned, 2);
    assert_eq!(report.references_valid, 0);
    let records = darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostics(&report.issues);
    let events: Vec<_> = records.iter().map(|record| serde_json::to_value(record).unwrap()).collect();
    assert_eq!(events[0]["code"], "system/network/error-response");
    assert_eq!(events[0]["detail"]["status_code"], 404);
    assert_eq!(events[1]["code"], "system/network/slow");
    assert_eq!(events[1]["detail"]["timeout_ms"], 1000);
    assert_eq!(events[1]["disposition"], "transient");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    assert_eq!(slow.received_requests().await.unwrap().len(), 1);
    let text = plain(&ValidationReportView::new(report).with_launch_dir(&fixture.root));
    assert!(text.contains("(system/network/error-response)"), "{text}");
    assert!(text.contains("(system/network/slow)"), "{text}");
    assert_eq!(rows_with(&text, "was answered with HTTP status 404").len(), 1, "{text}");
    assert_eq!(rows_with(&text, "time limit of 1000 ms").len(), 1, "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_redirect_loop_reports_failure_without_claiming_connection_or_timeout() {
    use wiremock::matchers::any;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    let server = MockServer::start().await;
    Mock::given(any()).respond_with(ResponseTemplate::new(302).insert_header("location", "/loop"))
        .mount(&server).await;
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", &format!("[loop]({}/loop)\n", server.uri()));
    let mut options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(
        &crate::request_support::request_at(&fixture.root, ComposeOptions::new()),
    ));
    options.validate_remote = true;
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).unwrap();
    assert_eq!(report.references_valid, 0);
    assert_eq!(report.issues.len(), 1);
    let record = darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostic(&report.issues[0]);
    let event = serde_json::to_value(record).unwrap();
    assert_eq!(event["code"], "system/network/failed");
    assert_eq!(event["disposition"], "correctable");
    assert!(event["detail"].get("status_code").is_none());
    assert!(event["detail"].get("timeout_ms").is_none());
    assert!(plain(&ValidationReportView::new(report).with_launch_dir(&fixture.root)).contains("(system/network/failed)"));
}

#[test]
fn a_refused_connection_keeps_its_typed_event_across_report_views() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let fixture = Fixture::new();
    let url = format!("http://{address}/unreachable");
    let path = fixture.write("doc.md", &format!("[gone]({url})\n"));
    let mut options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(
        &crate::request_support::request_at(&fixture.root, ComposeOptions::new()),
    ));
    options.validate_remote = true;
    options.remote_timeout = Duration::from_secs(4);
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).unwrap();
    assert_eq!(report.references_valid, 0);
    assert_eq!(report.issues.len(), 1);
    let record = darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostic(&report.issues[0]);
    let event = serde_json::to_value(&record).unwrap();
    assert_eq!(event["code"], "system/network/unreachable");
    assert_eq!(event["detail"]["url"], url);
    assert_eq!(event["origin"], "environment");
    assert_eq!(event["disposition"], "transient");
    let legacy = darkmatter::markdown::compose::report_diagnostics::reference_issue_legacy_diagnostic(&report.issues[0]);
    assert_eq!(serde_json::to_value(&legacy).unwrap(), event);
    let view = ValidationReportView::new(report).with_launch_dir(&fixture.root);
    assert!(plain(&view).contains("(system/network/unreachable)"));
    assert!(fold(&view, OutputTarget::Html, 0).contains("system/network/unreachable"));
}

#[test]
fn markdown_writes_the_exact_location_link() {
    let fixture = Fixture::new();
    let path = fixture.write("docs/types.md", "# Simplified Schema Types\n\n[one](./one.md)\n");
    let view = fixture.view(&path);
    let expected = format!(
        "[docs/types.md]({}#simplified-schema-types)",
        fixture.path_text("docs/types.md"),
    );
    for target in [OutputTarget::Markdown, OutputTarget::MarkdownPlus] {
        let text = fold(&view, target, 0);
        assert!(text.contains(&expected), "{target:?}: {text}");
        assert!(text.contains("hyperlink destination `./one.md`"), "{target:?}: {text}");
    }
    let text = fold(&view, OutputTarget::Markdown, 0);
    assert!(text.contains(&format!("[docs/types.md]({})", fixture.path_text("docs/types.md"))), "{text}");
}

#[test]
fn markdown_location_above_the_first_heading_has_no_fragment() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "[one](./one.md)\n");
    let text = fold(&fixture.view(&path), OutputTarget::Markdown, 0);
    let expected = format!("[doc.md]({})", fixture.path_text("doc.md"));
    assert!(text.contains(&expected), "{text}");
}

#[test]
fn html_links_the_file_and_its_section_with_no_position() {
    let fixture = Fixture::new();
    let path = fixture.write("docs/types.md", "# Simplified Schema Types\n\n[one](./one.md)\n");
    let text = fold(&fixture.view(&path), OutputTarget::Html, 0);
    let expected = format!("href=\"{}#simplified-schema-types\"", fixture.path_text("docs/types.md"));
    assert!(text.contains(&expected), "{text}");
    assert!(!text.contains("line=") && !text.contains("column="), "{text}");
}

#[test]
fn osc8_links_carry_a_bare_uri_and_no_parameters() {
    let fixture = Fixture::new();
    let path = fixture.write("docs/types.md", "# Simplified Schema Types\n\n[one](./one.md)\n");
    let text = osc8(&fixture.view(&path));
    let expected = format!(
        "\x1b]8;;{}\x1b\\",
        fixture.uri("docs/types.md"),
    );
    // The link sits on the entry's primary location line, around its label.
    let linked = rows_with(&text, &expected);
    let at = linked.iter().find(|row| row.contains('┃')).unwrap_or_else(|| panic!("no linked location: {text:?}"));
    assert!(at.contains(&format!("{expected}docs/types.md\x1b]8;;\x1b\\")), "{text:?}");
    assert!(linked.len() > 1, "the headings link the file: {text:?}");
    for key in ["line=", "column=", "heading="] {
        assert!(!text.contains(key), "{key}: {text:?}");
    }
}

#[test]
fn verbose_plain_prints_the_bare_file_uri() {
    let fixture = Fixture::new();
    let path = fixture.write("docs/types.md", "# Types\n\n[one](./one.md)\n");
    let text = fold(&fixture.view(&path), OutputTarget::Plain, 1);
    let expected = format!("docs/types.md <{}>", fixture.uri("docs/types.md"));
    assert!(text.lines().any(|line| line == expected), "{text}");
    // The entry's location line stays the label: a terminal carries no
    // verbosity into the entry.
    assert!(text.contains("┃ docs/types.md\n"), "{text}");
}

#[test]
fn a_path_with_url_delimiters_stays_one_destination() {
    let fixture = Fixture::new();
    let path = fixture.write("c#/doc.md", "[one](./one.md)\n");
    let text = fold(&fixture.view(&path), OutputTarget::Html, 0);
    assert!(text.contains("c%23/doc.md\""), "{text}");
}

#[test]
fn group_paths_come_from_the_launch_directory_given() {
    let fixture = Fixture::new();
    let path = fixture.write("a/b/doc.md", "[one](./one.md)\n");
    let elsewhere = fixture.root.join("a/c");
    let text = plain(&ValidationReportView::new(fixture.report(&path)).with_launch_dir(&elsewhere));
    assert!(text.lines().any(|line| line == "../b/doc.md"), "{text}");

    let unanchored = plain(&ValidationReportView::new(fixture.report(&path)));
    assert!(unanchored.lines().any(|line| line == fixture.path_text("a/b/doc.md")), "{unanchored}");
}

#[test]
fn a_narrow_terminal_wraps_without_losing_the_location() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "[one](./a-rather-long-reference-name.md)\n");
    let options = OutputOptions::new(Width::Columns(50), TerminalProfile::plain());
    let text = render_output(&fixture.view(&path), OutputTarget::Plain, &options).unwrap().text;
    assert!(text.lines().all(|line| line.chars().count() <= 50), "{text}");
    assert!(text.contains("┃ doc.md\n"), "{text}");
}

#[test]
fn the_data_form_is_the_report_and_the_listing_adds_references() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "# Head\n\n[one](./one.md) [ok](https://example.com)\n");
    let view = fixture.view(&path);
    let data = serde_json::to_value(view.as_data()).unwrap();
    assert_eq!(data, serde_json::to_value(fixture.report(&path)).unwrap());
    assert!(data.get("references").is_none());
    let issue = &data["issues"][0];
    assert_eq!(issue["line"], 3);
    assert_eq!(issue["column"], 1);
    assert_eq!(issue["section"], "head");
    assert_eq!(issue["inserted"], false);

    let listed = view.clone().with_reference_listing();
    let data = serde_json::to_value(listed.as_data()).unwrap();
    assert_eq!(data["references"].as_array().unwrap().len(), 2);
    assert_eq!(data["valid"], false);

    let text = plain(&listed);
    assert!(text.contains("All references"), "{text}");
    assert!(text.contains("https://example.com"), "{text}");
    assert!(text.contains("Remote URL not verified: https://example.com"), "{text}");
    assert!(text.ends_with("1 ok, 1 broken"), "{text}");
}

#[test]
fn an_inserted_reference_points_at_its_construct_in_the_report() {
    let fixture = Fixture::new();
    let path = fixture.write(
        "doc.md",
        "---\nlink: \"[l](./nope.md)\"\n---\nsee {{ link }}\n",
    );
    let view = fixture.view(&path).with_visibility(ReferenceReportVisibility::All);
    let data = serde_json::to_value(view.as_data()).unwrap();
    let issue = &data["issues"][0];
    assert_eq!(issue["severity"], "warning");
    assert_eq!(issue["inserted"], true);
    assert_eq!(issue["line"], 4);
    assert_eq!(issue["column"], 5);
}

/// One long reference needs more than 60 columns for its word, and a very
/// narrow width barely holds an entry; either way no entry or location is
/// lost, and each excerpt keeps its caret under the reference.
#[test]
fn a_width_too_narrow_for_the_reference_keeps_every_entry() {
    let fixture = Fixture::new();
    let long = "./a-very-long-directory-name/with/several/levels/of/nesting/that-goes-on-for-a-while/missing-document-name.md";
    let path = fixture.write("doc.md", &format!("# T\n\n[x]({long}) [y](./gone.md)\n"));

    for columns in [20, 30, 40, 60] {
        let text = plain_at(&fixture.view(&path), columns);
        assert!(!text.contains("could not be rendered"), "{columns}: {text}");
        assert_eq!(entry_headers(&text).len(), 2, "{columns}: {text}");
        assert_eq!(text.matches("┃ doc.md\n").count(), 2, "{columns}: {text}");
        assert!(text.contains("./gone.md"), "{columns}: {text}");
        assert!(text.contains("Create"), "{columns}: {text}");
        assert_carets_aligned(&text);
    }
}

#[test]
fn a_glob_hint_wraps_between_words_at_every_width() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "[x](./gone*.md)\n");

    for columns in 30..=120 {
        let options = OutputOptions::new(Width::Columns(columns), TerminalProfile::plain());
        let text = render_output(&fixture.view(&path), OutputTarget::Plain, &options).unwrap().text;
        // A break after a hyphen is between words; any other is inside one.
        let joined = text
            .lines()
            .map(|line| line.trim().trim_start_matches('┃').trim())
            .collect::<Vec<_>>()
            .join("\n")
            .replace("-\n", "-");
        assert!(joined.contains("`::file-links`"), "{columns}: {text}");
    }
}

/// The entry's title names the reference. Every width keeps the reference and
/// the location whole on one row, and no body row is wider than the width.
#[test]
fn a_reference_is_never_split_at_any_width() {
    let fixture = Fixture::new();
    let path = fixture.write("doc.md", "# T\n\n[x](./missing-one.md)\n");

    for columns in [30, 40, 50, 60, 61, 62, 70, 80, 120, 200] {
        let text = plain_at(&fixture.view(&path), columns);
        assert!(text.lines().any(|line| line.contains("./missing-one.md") && !line.contains('▶')), "{columns}: {text}");
        assert!(text.contains("┃ doc.md\n"), "{columns}: {text}");
        // An entry's header holds its whole code, which may be the wider.
        let body = text.lines().filter(|line| !line.trim_start().starts_with("■ "));
        assert!(body.into_iter().all(|line| line.chars().count() <= columns as usize), "{columns}: {text}");
        assert_carets_aligned(&text);
    }
    // Narrower than the location row, the location and caret still hold.
    for columns in [20, 24] {
        let text = plain_at(&fixture.view(&path), columns);
        assert!(text.contains("┃ doc.md\n"), "{columns}: {text}");
        assert!(text.contains("┃ ▶ [x](./"), "{columns}: {text}");
        assert_carets_aligned(&text);
    }
}

/// A location through a folder and file with spaces and non-ASCII names, in a
/// CRLF file: the same line and column, a percent-encoded `file://` URI that
/// holds no native separator, and `/` in every displayed path, on every OS.
#[test]
fn a_location_is_portable_through_spaces_unicode_and_crlf() {
    let fixture = Fixture::new();
    let name = "my docs/Café/a b.md";
    let crlf = fixture.write(name, "# Intro\r\n\r\nCafé — [gone](./nope.md)\r\n");
    let view = fixture.view(&crlf);

    let text = plain(&view);
    assert!(text.contains("my docs/Café/a b.md\n"), "{text}");
    assert!(text.contains("┃ my docs/Café/a b.md\n"), "{text}");
    assert!(!text.contains('\\'), "{text}");

    let uri = fixture.uri(name);
    assert!(uri.starts_with("file:///"), "{uri}");
    assert!(uri.ends_with("my%20docs/Caf%C3%A9/a%20b.md"), "{uri}");
    assert!(!uri.contains('\\'), "{uri}");
    #[cfg(windows)]
    {
        let drive = uri.strip_prefix("file:///").unwrap();
        assert_eq!(drive.as_bytes()[1], b':', "a Windows URI spells its drive: {uri}");
    }
    let terminal = osc8(&view);
    assert!(terminal.contains(&format!("\x1b]8;;{uri}\x1b\\my docs/Café/a b.md\x1b]8;;")), "{terminal:?}");

    let markdown = fold(&view, OutputTarget::Markdown, 0);
    let destination = fixture.path_text(name);
    assert!(markdown.contains(&format!("(<{destination}#intro>)")), "{markdown}");
    assert!(!destination.contains('\\'), "{destination}");

    let lf = fixture.write("my docs/Café/lf.md", "# Intro\n\nCafé — [gone](./nope.md)\n");
    assert!(plain(&fixture.view(&lf)).contains("┃ my docs/Café/lf.md\n"));
}

#[test]
fn the_view_delegates_to_the_findings_reference_presentation() {
    let fixture = Fixture::new();
    fixture.write("child.md", "[x](./x.md)\n\n![y](./y.png)\n");
    let path = fixture.write("root.md", "# Root\n\n[gone](./gone.md)\n\n::file child.md\n");
    let report = fixture.report(&path);
    let view = ValidationReportView::new(report.clone())
        .with_launch_dir(&fixture.root)
        .with_visibility(ReferenceReportVisibility::All)
        .with_reference_listing();
    let presentation = darkmatter::findings::ReferencePresentation::new(report)
        .with_launch_dir(&fixture.root)
        .with_visibility(ReferenceReportVisibility::All)
        .with_reference_listing();

    let options = OutputOptions::new(Width::Unlimited, TerminalProfile::plain());
    let terminal = presentation.render_terminal(&options).unwrap();
    assert_eq!(view.render_terminal(&options).unwrap(), terminal);
    assert!(terminal.contains("child.md (transcluded at root.md)"), "{terminal}");
    assert_eq!(fold(&view, OutputTarget::Plain, 0), terminal);
    assert_eq!(view.as_prose(), presentation.as_prose());
}

#[test]
fn classified_reference_entries_share_terminal_and_html_frames() {
    let fixture = Fixture::new();
    let document = fixture.write("doc.md", "[missing](./gone.md)\n");
    let view = fixture.view(&document);
    let terminal = plain(&view);
    let html = fold(&view, OutputTarget::Html, 0);
    assert!(terminal.contains("(link/missing-file)"), "{terminal}");
    assert!(terminal.contains("■ Error:"), "{terminal}");
    assert!(html.contains("status-block__header"), "{html}");
    assert!(html.contains("status-block__body"), "{html}");
    assert!(html.contains("link/missing-file"), "{html}");
}

/// A target bound to a caller's file is reported at that file, for the same
/// occurrence composition reads: in a checkout whose receiving document has
/// a same-named neighbor, the bound `::file` and the bound item of a
/// collection copy name the caller's file, while the copy whose item is a
/// plain string with equal text names the neighbor.
#[test]
fn file_value_reference_report_names_the_bound_file_for_each_occurrence() {
    use darkmatter::markdown::compose::{CallerInputRecord, ComposeContext};
    use darkmatter::markdown::reference::ReferenceTarget;

    let fixture = Fixture::new();
    gix::init(&fixture.root).unwrap();
    let bound = fixture.write("sub/mod.md", "# Bound\n");
    let neighbor = fixture.write("docs/sub/mod.md", "# Neighbor\n");
    let document = "---\n$schema:\n  spec: file(required; eager)\n  files: string[]\nfiles: \"{{ [spec, 'sub/mod.md'] }}\"\n---\n::file {{ spec }}\n\n::map files\n::file {{ i }}\n::end-map\n";
    let path = fixture.write("docs/prompt.md", document);
    let origin = crate::request_support::context_at(&fixture.root);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&fixture.root, document))
        .with_source_file(&path)
        .with_set_overrides(serde_json::json!({"spec": "sub/mod.md"}))
        .with_caller_input_records(
            [("spec".to_string(), CallerInputRecord::new(serde_json::json!("sub/mod.md"), origin))].into_iter().collect(),
        );
    let request = crate::request_support::request_at(&fixture.root, options);
    let report = Markdown::try_from(path.as_path())
        .unwrap()
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);

    let included: Vec<&ComposeSource> = report.documents.iter().map(|document| &document.source).collect();
    let bound_source = ComposeSource::File(bound.clone());
    let neighbor_source = ComposeSource::File(neighbor);
    assert_eq!(included.iter().filter(|source| ***source == bound_source).count(), 2, "{included:?}");
    assert_eq!(included.iter().filter(|source| ***source == neighbor_source).count(), 1, "{included:?}");

    let inclusions: Vec<PathBuf> = report
        .references
        .iter()
        .filter(|record| record.kind == ReferenceKind::Transclusion)
        .filter_map(|record| match &record.target {
            ReferenceTarget::LocalPath { raw } => Some(raw.clone()),
            _ => None,
        })
        .collect();
    let bound_text = PathBuf::from(biscuit_file::faithful_path_text(&bound).unwrap());
    assert_eq!(inclusions.iter().filter(|raw| **raw == bound_text).count(), 2, "{inclusions:?}");
    assert!(inclusions.contains(&PathBuf::from("sub/mod.md")), "the plain item keeps its text: {inclusions:?}");
}

/// Trail steps and locations name files in both link modes, and no link
/// carries a position.
#[test]
fn an_inclusion_trail_names_files_with_and_without_links() {
    let fixture = Fixture::new();
    fixture.write("leaf.md", "# Leaf\n\n[gone](./gone.md)\n");
    fixture.write("mid.md", "::file leaf.md\n");
    let view = fixture.view(&fixture.write("root.md", "::file mid.md\n"));

    let text = plain(&view);
    assert!(text.contains("leaf.md (transcluded at root.md → mid.md)"), "{text}");
    assert!(text.contains("  ┃ leaf.md\n"), "{text}");
    let positioned = |text: &str| ["root.md:", "mid.md:", "leaf.md:"].iter().any(|label| text.contains(label));
    assert!(!positioned(&text), "{text}");

    let terminal = osc8(&view);
    for name in ["root.md", "mid.md", "leaf.md"] {
        // The trail is dim, so its label can start with that style.
        let opened = format!("\x1b]8;;{}\x1b\\", fixture.uri(name));
        let labeled = |rest: &str| rest.trim_start_matches("\x1b[2m").starts_with(name);
        assert!(terminal.split(&opened).skip(1).any(labeled), "{name}: {terminal:?}");
    }
    let markdown = fold(&view, OutputTarget::Markdown, 0);
    let html = fold(&view, OutputTarget::Html, 0);
    assert!(markdown.contains("leaf.md#leaf)"), "the heading survives: {markdown}");
    assert!(html.contains("leaf.md#leaf\""), "the heading survives: {html}");
    for view in [terminal, markdown, html] {
        assert!(!positioned(&view), "{view:?}");
        for key in ["line=", "column=", "line:", "column:", "heading="] {
            assert!(!view.contains(key), "{key}: {view:?}");
        }
    }
}

/// Entries are one blank row apart, and one blank row follows the heading.
#[test]
fn a_report_leaves_one_blank_row_around_each_entry() {
    let fixture = Fixture::new();
    let text = plain(&fixture.view(&fixture.write("doc.md", "[a](./a.md)\n\n[b](./b.md)\n")));
    assert_eq!(text.matches("\n\n  ■ ").count(), 2, "{text}");
    assert!(!text.contains("\n\n\n"), "{text}");
}

/// Code in a report's HTML is drawn by the hook the entries use.
#[test]
fn report_html_highlights_its_code() {
    use darkmatter::findings::{Diagnostic, DiagnosticExcerpt, DiagnosticSource, FindingSink, Severity, Subject};

    let text = "---\ntitle: T\n---\nHello {{ upper( }}.\n";
    let file = PathBuf::from("doc.md");
    let record = Diagnostic::projected("dm.test.code", Severity::Error, "failed", None)
        .with_source(DiagnosticSource::at(Some(file.clone()), 4, 7))
        .with_excerpt(DiagnosticExcerpt::at_offset(Some(file), text, text.find("{{").unwrap(), 4, 7));
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, record);
    let html = render_output(&sink.finish().presentation(), OutputTarget::Html, &OutputOptions::new(Width::Unlimited, TerminalProfile::plain())).unwrap().text;
    assert!(html.contains("<pre") && html.contains("excerpt-highlight"), "{html}");
    assert!(html.contains("doc.md") && !html.contains("doc.md:4"), "{html}");
}
