//! What a page looks like when no style says otherwise: `md`'s own page
//! margins on a color terminal, no margins anywhere else, and a code panel
//! that matches the page.
//!
//! `md` styles its output only on a TTY, so these tests resolve the output from
//! an injected [`OutputEnvironment`], give it a color terminal's profile, and
//! build the page the way both callers do (`ResolvedOutput::page_terminal`,
//! then `terminal_page`). `level2_layout_dimensions` proves the same margins
//! through the binary on a real terminal.

use crate::common::style::{page_inputs, prepared, with_presentation};
use crate::common::CliProcessFixture;
use biscuit_terminal::discovery::detection::ColorMode as TerminalColorMode;
use biscuit_terminal::output::{OutputTarget, WidthRequest, render_output};
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::escape_codes::strip_escape_codes;
use darkmatter::layout::DarkmatterPage;
use darkmatter::markdown::highlighting::{CodeHighlighter, ColorMode, ThemePair};
use darkmatter::markdown::output::command::DocumentOutput;
use darkmatter_cli::output::{OutputEnvironment, ResolvedOutput, resolve_output};
use darkmatter_cli::render::terminal_page;
use renderable::{TerminalProfile, Width};

/// Longer than every width used here, in words short enough to fill a row.
const PROSE: &str = "one two six ten one two six ten one two six ten one two six ten one two six ten one two six ten one two six ten\n";
const CODE: &str = "```rust\nfn panelanchor() {}\n```\n";

/// A `columns`-wide stdout terminal, with `OUTPUT_COLUMNS` as given.
fn tty(columns: u32, output_columns: Option<&str>) -> OutputEnvironment {
    OutputEnvironment {
        output_columns: output_columns.map(str::to_string),
        stdout_is_terminal: true,
        stdout_columns: Some(columns),
        ..OutputEnvironment::default()
    }
}

/// Resolves `target` in `environment` with no `--width`. The profile is stated,
/// since resolving one for a terminal reads this process's own.
fn resolved(target: OutputTarget, environment: &OutputEnvironment, profile: TerminalProfile) -> ResolvedOutput {
    let mut output = resolve_output(target, None, WidthRequest::Auto, 0, environment).expect("the width resolves");
    output.options.terminal_profile = profile;
    output
}

fn color() -> TerminalProfile {
    Terminal::new_optimistic(80).output_profile()
}

/// The bytes `md`'s render writer prints for `doc` and `args` to `output`.
fn rendered(doc: &str, args: &[&str], output: &ResolvedOutput) -> String {
    let (md, style, options) = prepared(doc, args);
    let page = with_presentation(&style, &options.features, options.mermaid, |presentation| {
        terminal_page(None, &page_inputs(), presentation, &output.page_terminal()).expect("terminal page")
    });
    let document = DocumentOutput::prepare(&md, &page, output.target, &output.options).expect("document renders");
    render_output(&document, output.target, &output.options).expect("output renders").text
}

/// [`rendered`]'s visible rows on a 40-column color terminal.
fn styled_rows(doc: &str, args: &[&str]) -> Vec<String> {
    rows(&rendered(doc, args, &resolved(OutputTarget::Terminal, &tty(40, None), color())))
}

fn rows(text: &str) -> Vec<String> {
    strip_escape_codes(text).lines().map(|line| line.trim_end().to_string()).collect()
}

/// Blank rows above the content, its left indent, its widest row's end column,
/// and blank rows below it.
#[derive(Debug, PartialEq, Eq)]
struct Frame {
    top: usize,
    left: usize,
    end: usize,
    bottom: usize,
}

fn frame(rows: &[String]) -> Frame {
    let content: Vec<&String> = rows.iter().filter(|row| !row.is_empty()).collect();
    Frame {
        top: rows.iter().take_while(|row| row.is_empty()).count(),
        left: content.iter().map(|row| row.len() - row.trim_start().len()).min().expect("content"),
        end: content.iter().map(|row| row.chars().count()).max().expect("content"),
        bottom: rows.iter().rev().take_while(|row| row.is_empty()).count(),
    }
}

#[test]
fn a_styled_terminal_page_has_two_column_and_one_row_margins() {
    // 36 columns between the margins hold nine `one ` words, the last ending
    // at column 37 of 40.
    assert_eq!(frame(&styled_rows(PROSE, &["doc.md"])), Frame { top: 1, left: 2, end: 37, bottom: 1 });
}

#[test]
fn both_spellings_share_the_default_margins() {
    assert_eq!(styled_rows(PROSE, &["doc.md"]), styled_rows(PROSE, &["render", "doc.md"]));
}

#[test]
fn a_setter_replaces_only_the_sides_it_names() {
    let sides = |setter: &str| {
        let Frame { top, left, bottom, .. } = frame(&styled_rows(PROSE, &["doc.md", setter]));
        (top, left, bottom)
    };
    for (setter, expected) in [
        ("style.margin=0", (0, 0, 0)),
        ("style.mx=0", (1, 0, 1)),
        ("style.my=0", (0, 2, 0)),
        ("style.ml=4", (1, 4, 1)),
        ("style.mt=0", (0, 2, 1)),
        ("style.mb=3", (1, 2, 3)),
        ("style.margin=3", (3, 3, 3)),
    ] {
        assert_eq!(sides(setter), expected, "{setter}");
    }
    // The right margin shows as where rows end.
    assert_eq!(frame(&styled_rows(PROSE, &["doc.md", "style.mr=6"])).end, 33);
}

#[test]
fn a_document_replaces_only_the_sides_it_names_and_a_setter_outranks_it() {
    let doc = |style: &str| format!("---\nstyle:\n  {style}\n---\n{PROSE}");
    let sides = |doc: &str, args: &[&str]| {
        let Frame { top, left, bottom, .. } = frame(&styled_rows(doc, args));
        (top, left, bottom)
    };
    assert_eq!(sides(&doc("margin: 0"), &["doc.md"]), (0, 0, 0));
    assert_eq!(sides(&doc("page: { margin-left: 0 }"), &["doc.md"]), (1, 0, 1));
    assert_eq!(sides(&doc("page: { margin-left: 0 }"), &["doc.md", "style.ml=5"]), (1, 5, 1));
}

#[test]
fn a_target_that_shows_no_color_has_no_default_margins() {
    let unstyled = Frame { top: 0, left: 0, end: 39, bottom: 0 };
    // `plain` on a color terminal: the resolved options still carry its color.
    let plain = resolved(OutputTarget::Plain, &tty(40, None), color());
    assert_eq!(frame(&rows(&rendered(PROSE, &["doc.md"], &plain))), unstyled);
    // `terminal` where color is off (`NO_COLOR`).
    let mut colorless = color();
    colorless.color_depth = renderable::color::ColorDepth::None;
    let colorless = resolved(OutputTarget::Terminal, &tty(40, None), colorless);
    assert_eq!(frame(&rows(&rendered(PROSE, &["doc.md"], &colorless))), unstyled);
    // An explicit margin still applies.
    assert_eq!(frame(&rows(&rendered(PROSE, &["doc.md", "style.ml=3"], &plain))).left, 3);
}

#[test]
fn a_piped_or_html_page_and_the_library_page_have_no_default_margins() {
    let fixture = CliProcessFixture::named("page-defaults-unstyled");
    fixture.write_file("cwd/doc.md", PROSE);
    let run = |args: &[&str]| {
        let output = fixture.command().args(args).output().expect("md runs");
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
    };
    assert_eq!(run(&["doc.md"]), PROSE, "a pipe gets the unwrapped text");
    let html = run(&["doc.md", "--output", "html"]);
    assert!(!html.contains("darkmatter-page\""), "a margin would add the page wrapper:\n{html}");

    let (md, ..) = prepared(PROSE, &["doc.md"]);
    let page = DarkmatterPage::new(&Terminal::new_optimistic(40));
    let library = rows(&page.render(&md).expect("library page renders"));
    assert_eq!((frame(&library).top, frame(&library).left), (0, 0));
}

#[test]
fn automatic_width_wraps_a_terminal_and_never_a_pipe() {
    let end = |environment: &OutputEnvironment| {
        frame(&rows(&rendered(PROSE, &["doc.md"], &resolved(OutputTarget::Terminal, environment, color())))).end
    };
    assert_eq!(end(&tty(40, None)), 37, "the terminal's columns");
    assert_eq!(end(&tty(80, Some("40"))), 37, "`OUTPUT_COLUMNS` outranks them");

    let pipe = OutputEnvironment::default();
    let piped = resolved(OutputTarget::Terminal, &pipe, TerminalProfile::plain());
    assert_eq!(piped.options.width, Width::Unlimited);
    assert_eq!(rendered(PROSE, &["doc.md"], &piped).trim_end(), PROSE.trim_end());
    let bounded = OutputEnvironment { output_columns: Some("40".into()), ..pipe };
    let bounded = resolved(OutputTarget::Terminal, &bounded, TerminalProfile::plain());
    assert_eq!(frame(&rows(&rendered(PROSE, &["doc.md"], &bounded))).end, 39);
}

#[test]
fn a_code_panel_matches_the_terminal_unless_a_mode_is_chosen() {
    let panel = |mode| {
        let background = CodeHighlighter::new(ThemePair::OneHalf, mode).theme().settings.background.expect("background");
        format!("48;2;{};{};{}", background.r, background.g, background.b)
    };
    for (terminal, page) in [(TerminalColorMode::Dark, ColorMode::Dark), (TerminalColorMode::Light, ColorMode::Light)] {
        let mut screen = Terminal::new_optimistic(40);
        screen.color_mode = terminal;
        let output = resolved(OutputTarget::Terminal, &tty(40, None), screen.output_profile());
        for (setter, expected) in [
            (None, page),
            (Some("style.page.code.mode=same"), page),
            (Some("style.page.code.mode=inverse"), page.inverted()),
            (Some("style.page.code.mode=dark"), ColorMode::Dark),
            (Some("style.page.code.mode=light"), ColorMode::Light),
        ] {
            let args: Vec<&str> = std::iter::once("doc.md").chain(setter).collect();
            let text = rendered(CODE, &args, &output);
            assert!(text.contains(&panel(expected)), "{setter:?} on a {page:?} page: {text:?}");
            assert!(!text.contains(&panel(expected.inverted())), "{setter:?} on a {page:?} page: {text:?}");
        }
    }
}
