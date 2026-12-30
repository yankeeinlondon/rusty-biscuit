//! Word wrap inside every container that adds chrome beside its text, as a
//! real terminal displays it.
//!
//! The Level-1 `prose_wrap_containers` cases check the generated rows. These
//! show the same fixtures in a tmux pane exactly as wide as the render, so a row
//! the renderer failed to wrap appears where the terminal itself broke it, and a
//! span left open appears as painted cells in the margin, indent, or rail
//! beside it. `bt` has no flag for most of these shapes, so the render tree is
//! rendered in-process and its bytes are shown in the pane.

use crate::common::{self, OutputRow};
use crate::prose_cells::{
    attr_run_cells, background_run_cells, italic_run_cells, osc8_run_cells, underline_run_cells,
};

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::table::{Table, TableColumn};
use biscuit_terminal::components::two_column::TwoColumn;
use biscuit_terminal::discovery::detection::{ColorDepth, ImageSupport};
use biscuit_terminal::render_tree::{TerminalRenderOptions, render_terminal_node};
use biscuit_terminal::terminal::Terminal;
use biscuit_test_harness::TerminalHarness;
use biscuit_test_harness::tmux::TmuxHarness;
use renderable::layout::{Alignment, Length, TargetValue};
use renderable::style::{Style, TextEmphasis, UnderlineStyle};
use renderable::tree::{ColumnAlign, HeadingDepth, ListRenderHints, RenderNode, RenderStrictness, TextLayoutHints};
use test_toolkit::{Backend, Level, require_level};

/// The pane's and the render's width. Narrower would wrap the output markers.
const COLUMNS: u32 = 24;
/// More rows than any fixture prints, so nothing scrolls out of the capture.
const ROWS: u32 = 60;
const URL: &str = "https://example.com/reference";
/// One word wider than [`COLUMNS`].
const LONG: &str = "darkmatter_expressions_inline_collection";

fn text(value: &str) -> RenderNode {
    RenderNode::text(value)
}

fn paragraph(value: &str) -> RenderNode {
    RenderNode::paragraph(vec![text(value)])
}

fn fence(value: &str) -> RenderNode {
    RenderNode::code(Some("text".into()), None, value)
}

fn item(children: Vec<RenderNode>) -> RenderNode {
    RenderNode::list_item(None, children)
}

fn bullets(items: Vec<Vec<RenderNode>>) -> RenderNode {
    RenderNode::list(false, None, items.into_iter().map(item).collect())
}

/// An underlined hyperlink, so a link that bleeds shows twice.
fn link(label: &str) -> RenderNode {
    let mut link = RenderNode::link(URL, None, vec![text(label)]);
    link.attrs.set_style(&Style {
        emphasis: TextEmphasis { underline: Some(UnderlineStyle::Straight), ..TextEmphasis::default() },
        ..Style::default()
    });
    link
}

/// A paragraph whose code pill and hyperlink both span several words, the pill
/// breaking before `--deny`.
fn styled_paragraph() -> RenderNode {
    RenderNode::paragraph(vec![
        text("run "),
        RenderNode::inline_code("md compose doc.md --deny all"),
        text(" and read "),
        link("the complete option reference"),
        text(" first"),
    ])
}

fn terminal() -> Terminal {
    let mut term = Terminal::builder().width(COLUMNS).image_support(ImageSupport::None).build();
    term.osc_link_support = true;
    term.color_depth = ColorDepth::TrueColor;
    term.underline_support.straight = true;
    term
}

fn render(blocks: Vec<RenderNode>) -> String {
    let mut options = TerminalRenderOptions::new(&terminal(), RenderStrictness::Strict);
    options.context.wrap_prose = true;
    options.context.inline_code_color = Some((1, 2, 3));
    options.context.inline_code_background = Some((4, 5, 6));
    render_terminal_node(&RenderNode::root(blocks), &options).expect("render").output
}

/// The rows a tmux pane of [`COLUMNS`] columns displays for `output`. Each call
/// owns its session, because a shared pane must keep its geometry.
fn display(output: &str) -> Vec<OutputRow> {
    let mut harness = TmuxHarness::new();
    harness.spawn_shell().expect("spawn tmux shell");
    harness.resize(COLUMNS, ROWS).expect("resize tmux pane");
    assert_eq!(harness.pane_cols().expect("read pane width"), COLUMNS);
    common::display_bytes_rows(&mut harness, output.as_bytes()).1
}

fn plain(rows: &[OutputRow]) -> Vec<&str> {
    rows.iter().map(|row| row.plain.as_str()).collect()
}

/// A displayed row: its text, then the runs of cells drawn as code and as a link.
type Row<'a> = (&'a str, &'a [&'a str], &'a [&'a str]);

/// Checks every cell of `rows`: the text, and that the only cells with a
/// background are the code's and the only ones underlined or linked are the
/// link's. Any margin, indent, rail, or border cell a span leaked into would
/// join or add a run.
fn assert_cells(rows: &[OutputRow], expected: &[Row]) {
    assert_eq!(plain(rows), expected.iter().map(|(text, ..)| *text).collect::<Vec<_>>());
    for (row, (_, code, links)) in rows.iter().zip(expected) {
        assert_eq!(common::active_runs(&background_run_cells(&row.raw), false), *code, "background: {row:?}");
        assert_eq!(common::active_runs(&osc8_run_cells(&row.raw), false), *links, "link: {row:?}");
        assert_eq!(common::active_runs(&underline_run_cells(&row.raw), false), *links, "underline: {row:?}");
        assert!(common::osc8_destinations(&row.raw).iter().all(|uri| uri == URL), "{row:?}");
    }
}

#[test]
fn level2_wrapped_spans_stay_inside_their_list_indent() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let rows = display(&render(vec![
        styled_paragraph(),
        bullets(vec![vec![paragraph("first"), styled_paragraph(), fence("code"), styled_paragraph()]]),
    ]));
    assert_cells(
        &rows,
        &[
            ("run md compose doc.md", &["md compose doc.md"], &[]),
            ("--deny all and read the", &["--deny all"], &["the"]),
            ("complete option", &[], &["complete option"]),
            ("reference first", &[], &["reference"]),
            ("", &[], &[]),
            ("- first", &[], &[]),
            ("  run md compose doc.md", &["md compose doc.md"], &[]),
            ("  --deny all and read", &["--deny all"], &[]),
            ("  the complete option", &[], &["the complete option"]),
            ("  reference first", &[], &["reference"]),
            ("", &[], &[]),
            ("  ```text", &[], &[]),
            ("  code", &[], &[]),
            ("  ```", &[], &[]),
            ("", &[], &[]),
            ("  run md compose doc.md", &["md compose doc.md"], &[]),
            ("  --deny all and read", &["--deny all"], &[]),
            ("  the complete option", &[], &["the complete option"]),
            ("  reference first", &[], &["reference"]),
        ],
    );
}

#[test]
fn level2_wrapped_rows_hang_under_every_kind_of_prefix() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let mut aligned = item(vec![text("run "), RenderNode::inline_code("md compose doc.md"), text(" here")]);
    aligned.attrs.set_text_layout(&TextLayoutHints {
        width: Some(TargetValue::universal(Length::ch(14))),
        alignment: Alignment::Right,
        ..TextLayoutHints::default()
    });
    let mut unhung = bullets(vec![vec![styled_paragraph()]]);
    unhung.attrs.set_list_hints(&ListRenderHints { hanging_indent: false, ..ListRenderHints::default() });
    let words = "alpha beta gamma delta epsilon";
    let rows = display(&render(vec![
        RenderNode::heading(HeadingDepth::new(2).unwrap(), vec![text(words)]),
        bullets(vec![vec![paragraph("outer"), bullets(vec![vec![paragraph("one"), paragraph(words)]])]]),
        RenderNode::list(true, Some(10), vec![item(vec![paragraph(words)])]),
        RenderNode::list(false, None, vec![RenderNode::list_item(Some(true), vec![paragraph(words), paragraph(words)])]),
        RenderNode::list(false, None, vec![aligned]),
        unhung,
        RenderNode::inline_code("a standalone span that wraps"),
    ]));
    assert_cells(
        &rows,
        &[
            ("## alpha beta gamma", &[], &[]),
            ("delta epsilon", &[], &[]),
            ("", &[], &[]),
            ("- outer", &[], &[]),
            ("  - one", &[], &[]),
            ("    alpha beta gamma", &[], &[]),
            ("    delta epsilon", &[], &[]),
            ("", &[], &[]),
            ("10. alpha beta gamma", &[], &[]),
            ("    delta epsilon", &[], &[]),
            ("", &[], &[]),
            ("- [x] alpha beta gamma", &[], &[]),
            ("      delta epsilon", &[], &[]),
            ("  alpha beta gamma delta", &[], &[]),
            ("  epsilon", &[], &[]),
            ("", &[], &[]),
            ("-", &[], &[]),
            ("          run md compose", &["md compose"], &[]),
            ("          doc.md here", &["doc.md"], &[]),
            ("", &[], &[]),
            ("- run md compose doc.md", &["md compose doc.md"], &[]),
            ("--deny all and read the", &["--deny all"], &["the"]),
            ("complete option", &[], &["complete option"]),
            ("reference first", &[], &["reference"]),
            ("", &[], &[]),
            ("a standalone span that", &["a standalone span that"], &[]),
            ("wraps", &["wraps"], &[]),
        ],
    );
    let bold = |row: &OutputRow| common::active_runs(&attr_run_cells(&row.raw, "1"), true);
    assert_eq!(bold(&rows[0]), ["## alpha beta gamma"], "{:?}", rows[0]);
    assert_eq!(bold(&rows[1]), ["delta epsilon"], "{:?}", rows[1]);
    assert!(rows[2..].iter().all(|row| bold(row).is_empty()), "{rows:#?}");
}

#[test]
fn level2_quote_rails_and_disclosure_bars_stay_beside_wrapped_rows() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let row = |cells: [&str; 2]| RenderNode::table_row(cells.map(|cell| RenderNode::table_cell(vec![text(cell)])).to_vec());
    let table = RenderNode::table(vec![ColumnAlign::Left, ColumnAlign::Left], vec![row(["a", "b"]), row(["one two three", "four"])]);
    let rows = display(&render(vec![
        RenderNode::block_quote(vec![
            styled_paragraph(),
            RenderNode::block_quote(vec![paragraph("inner words that wrap here")]),
            fence("code"),
            table,
        ]),
        RenderNode::disclosure(
            vec![text("Read the complete summary first")],
            vec![bullets(vec![vec![paragraph("alpha beta gamma delta")]]), styled_paragraph()],
            None,
        ),
    ]));
    assert_cells(
        &rows,
        &[
            ("│ run md compose doc.md", &["md compose doc.md"], &[]),
            ("│ --deny all and read", &["--deny all"], &[]),
            ("│ the complete option", &[], &["the complete option"]),
            ("│ reference first", &[], &["reference"]),
            ("│", &[], &[]),
            ("│ │ inner words that", &[], &[]),
            ("│ │ wrap here", &[], &[]),
            ("│", &[], &[]),
            ("│ ```text", &[], &[]),
            ("│ code", &[], &[]),
            ("│ ```", &[], &[]),
            ("│", &[], &[]),
            ("│ ┌─────────────┬──────┐", &[], &[]),
            ("│ │ a           │ b    │", &[], &[]),
            ("│ ├─────────────┼──────┤", &[], &[]),
            ("│ │ one two     │ four │", &[], &[]),
            ("│ │ three       │      │", &[], &[]),
            ("│ └─────────────┴──────┘", &[], &[]),
            ("", &[], &[]),
            ("Read the complete", &[], &[]),
            ("summary first", &[], &[]),
            ("", &[], &[]),
            ("│ - alpha beta gamma", &[], &[]),
            ("│   delta", &[], &[]),
            ("│", &[], &[]),
            ("│ run md compose doc.md", &["md compose doc.md"], &[]),
            ("│ --deny all and read", &["--deny all"], &[]),
            ("│ the complete option", &[], &["the complete option"]),
            ("│ reference first", &[], &["reference"]),
        ],
    );
    // The body's text is dim and italic; its bar and the summary are not.
    let summary = rows.iter().position(|row| row.plain == "Read the complete").expect("the summary");
    for (index, row) in rows.iter().enumerate().skip(summary) {
        let body = row.plain.trim_start_matches(['│', ' ']);
        let expected = if index < summary + 3 || body.is_empty() { Vec::new() } else { vec![body] };
        assert_eq!(common::active_runs(&attr_run_cells(&row.raw, "2"), true), expected, "dim: {row:?}");
        assert_eq!(common::active_runs(&italic_run_cells(&row.raw), true), expected, "italic: {row:?}");
    }
}

#[test]
fn level2_cells_and_columns_stay_aligned_beside_wrapped_rows() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let row = |cells: Vec<RenderNode>| RenderNode::table_row(cells.into_iter().map(|cell| RenderNode::table_cell(vec![cell])).collect());
    let linked = RenderNode::table(
        vec![ColumnAlign::Left, ColumnAlign::Left],
        vec![row(vec![text("name"), text("b")]), row(vec![link("the complete option reference"), text("x")])],
    );
    let marked = biscuit_terminal::utils::block_constraint::unbreakable(LONG);
    let fixed = Table::new()
        .with_columns(vec![TableColumn::new("name").with_fixed_width(12), TableColumn::new("b")])
        .with_data(vec![vec![marked.into(), "x".into()]]);
    let refused = Table::new()
        .with_columns(vec![TableColumn::new("name").with_fixed_width(40)])
        .with_data(vec![vec!["value".into()]]);
    let columns = TwoColumn::new(format!("see {LONG}"), "right side of it");
    let term = terminal();
    let output = [
        render(vec![linked]),
        fixed.render(&term),
        columns.render(&term),
        refused.render(&term),
    ]
    .map(|part| part.trim_end_matches('\n').to_string())
    .join("\n\n");
    assert_cells(
        &display(&output),
        &[
            ("┌──────────────────┬───┐", &[], &[]),
            ("│ name             │ b │", &[], &[]),
            ("├──────────────────┼───┤", &[], &[]),
            ("│ the complete     │ x │", &[], &["the complete"]),
            ("│ option reference │   │", &[], &["option reference"]),
            ("└──────────────────┴───┘", &[], &[]),
            ("", &[], &[]),
            ("┌──────────────┬───┐", &[], &[]),
            ("│ name         │ b │", &[], &[]),
            ("├──────────────┼───┤", &[], &[]),
            ("│ darkmatter_e │ x │", &[], &[]),
            ("│ xpressions_i │   │", &[], &[]),
            ("│ nline_collec │   │", &[], &[]),
            ("│ tion         │   │", &[], &[]),
            ("└──────────────┴───┘", &[], &[]),
            ("", &[], &[]),
            ("see          right side", &[], &[]),
            ("darkmatter   of it", &[], &[]),
            ("_expressio", &[], &[]),
            ("ns_inline_", &[], &[]),
            ("collection", &[], &[]),
            ("", &[], &[]),
            ("Table could not be", &[], &[]),
            ("rendered in 24 columns.", &[], &[]),
            ("Fixed-width columns", &[], &[]),
            ("require 40 content", &[], &[]),
            ("columns before borders.", &[], &[]),
        ],
    );
}

#[test]
fn level2_code_in_a_list_has_one_blank_row_on_each_inner_side() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let comment = || RenderNode::html("<!-- note -->", true);
    let rows = display(&render(vec![
        bullets(vec![
            vec![paragraph("before"), fence("a"), fence("b"), paragraph("after"), paragraph("last")],
            vec![comment(), fence("c"), comment(), paragraph("after")],
            vec![paragraph("before"), fence("d")],
            vec![fence("e")],
        ]),
        paragraph("end"),
    ]));
    assert_eq!(
        plain(&rows),
        [
            "- before", "", "  ```text", "  a", "  ```", "", "  ```text", "  b", "  ```", "", "  after", "  last", //
            "-", "  ```text", "  c", "  ```", "", "  after", //
            "- before", "", "  ```text", "  d", "  ```", //
            "-", "  ```text", "  e", "  ```", "", "end",
        ]
    );
}

/// A word wider than the row is printed whole on a row of its own: the only
/// break in it is the pane's, at its last column, and no hyphen is added.
#[test]
fn level2_an_overlong_word_in_prose_is_broken_only_by_the_terminal() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    let rows = display(&render(vec![
        paragraph(&format!("see {LONG} now")),
        bullets(vec![vec![paragraph("a"), paragraph(&format!("see {LONG} now"))]]),
    ]));
    let (top, top_rest) = LONG.split_at(COLUMNS as usize);
    let (listed, listed_rest) = LONG.split_at(COLUMNS as usize - 2);
    let listed = format!("  {listed}");
    assert_eq!(plain(&rows), ["see", top, top_rest, "now", "", "- a", "  see", &listed, listed_rest, "  now"]);
}
