//! Word wrap inside every container that adds chrome beside its text: list
//! markers and indentation, quote rails, disclosure bars, table cells, and
//! columns.
//!
//! Each case checks the drawn rows: the exact cells, and that a styled span or
//! hyperlink closes before a row ends and reopens after the chrome of the next.

use std::rc::Rc;

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::table::{Table, TableColumn};
use biscuit_terminal::components::two_column::TwoColumn;
use biscuit_terminal::discovery::detection::{ColorDepth, ImageSupport};
use biscuit_terminal::discovery::eval::strip_ansi_codes;
use biscuit_terminal::render_tree::{TerminalRenderOptions, render_terminal_node};
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::block_constraint::visible_width;
use renderable::browser::fragment::{BrowserFragment, Ready};
use renderable::color::TerminalCodeContext;
use renderable::layout::{Alignment, Layout, Length, TargetValue};
use renderable::output::{OutputOptions, TerminalProfile, Width};
use renderable::style::{Border, BorderSides, Style};
use renderable::tree::{
    CodeRenderer, ColumnAlign, ColumnWidthKind, ColumnsHints, HeadingDepth, ListRenderHints, NodeAttrs, RenderNode,
    RenderStrictness, TextLayoutHints,
};
use renderable::wrap_policy::WordWrap;

const URL: &str = "https://example.com/reference";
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

fn bullets(children: Vec<RenderNode>) -> RenderNode {
    RenderNode::list(false, None, vec![item(children)])
}

/// A paragraph whose code pill and hyperlink both span several words.
fn styled_paragraph() -> RenderNode {
    RenderNode::paragraph(vec![
        text("run "),
        RenderNode::inline_code("md compose doc.md --deny all"),
        text(" and read "),
        RenderNode::link(URL, None, vec![text("the complete option reference")]),
        text(" first"),
    ])
}

fn options(width: u32) -> TerminalRenderOptions {
    let mut term = Terminal::builder().width(width).image_support(ImageSupport::None).build();
    term.osc_link_support = true;
    term.color_depth = ColorDepth::TrueColor;
    let mut options = TerminalRenderOptions::new(&term, RenderStrictness::Strict);
    options.context.wrap_prose = true;
    options.context.inline_code_color = Some((1, 2, 3));
    options.context.inline_code_background = Some((4, 5, 6));
    options
}

fn draw(node: RenderNode, options: &TerminalRenderOptions) -> Vec<String> {
    draw_document(vec![node], options)
}

fn draw_document(blocks: Vec<RenderNode>, options: &TerminalRenderOptions) -> Vec<String> {
    render_terminal_node(&RenderNode::root(blocks), options)
        .expect("render")
        .output
        .split('\n')
        .map(str::to_string)
        .collect()
}

fn shown(rows: &[String]) -> Vec<String> {
    rows.iter().map(|row| strip_ansi_codes(row).trim_end().to_string()).collect()
}

fn plain(node: RenderNode, width: u32) -> Vec<String> {
    plain_document(vec![node], width)
}

fn plain_document(blocks: Vec<RenderNode>, width: u32) -> Vec<String> {
    let output = OutputOptions::new(Width::Columns(width), TerminalProfile::plain());
    let mut options = TerminalRenderOptions::from_output_options(&output, RenderStrictness::Strict);
    options.context.wrap_prose = true;
    draw_document(blocks, &options)
}

/// Each row closes what it opened, so the chrome of the next starts unstyled.
fn assert_rows_self_contained(rows: &[String]) {
    for row in rows {
        let opened = row.matches(&format!("\x1b]8;;{URL}\x1b\\")).count();
        let closed = row.matches("\x1b]8;;\x1b\\").count();
        assert!(closed >= opened, "hyperlink left open: {row:?}");
        if let Some(at) = row.rfind("\x1b[") {
            let last = &row[at..];
            assert!(last.starts_with("\x1b[0m") || last.starts_with("\x1b[39m"), "style left open: {row:?}");
        }
    }
}

/// The pill and the hyperlink each cross a row boundary in `rows`.
fn assert_spans_wrap(rows: &[String]) {
    assert!(rows.iter().filter(|row| row.contains("48;2;4;5;6m")).count() > 1, "{rows:#?}");
    assert!(rows.iter().filter(|row| row.contains(URL)).count() > 1, "{rows:#?}");
}

#[test]
fn a_top_level_paragraph_closes_spans_at_each_row() {
    let rows = draw(styled_paragraph(), &options(22));
    assert_eq!(
        shown(&rows),
        ["run md compose doc.md", "--deny all and read", "the complete option", "reference first"]
    );
    assert_spans_wrap(&rows);
    assert_rows_self_contained(&rows);
}

#[test]
fn a_trailing_list_paragraph_wraps_inside_the_indent() {
    let rows = draw(bullets(vec![paragraph("first"), styled_paragraph()]), &options(24));
    assert_eq!(
        shown(&rows),
        ["- first", "  run md compose doc.md", "  --deny all and read", "  the complete option", "  reference first"]
    );
    assert!(rows[1..].iter().all(|row| row.starts_with("  ") && !row.starts_with("  \x1b[0m")), "{rows:#?}");
    assert_spans_wrap(&rows);
    assert_rows_self_contained(&rows);
}

#[test]
fn list_continuation_rows_use_the_whole_inner_width() {
    // "bbbb cccc" fills the eight cells after "10. " plus one: at width 13 the
    // text column is nine cells wide on every row.
    let list = |hints: Option<ListRenderHints>| {
        let mut list = RenderNode::list(true, Some(10), vec![item(vec![paragraph("aaaa bbbb cccc dddd eeee")])]);
        if let Some(hints) = hints {
            list.attrs.set_list_hints(&hints);
        }
        list
    };
    assert_eq!(plain(list(None), 13), ["10. aaaa bbbb", "    cccc dddd", "    eeee"]);
    let flush = ListRenderHints { hanging_indent: false, ..ListRenderHints::default() };
    assert_eq!(plain(list(Some(flush)), 14), ["10. aaaa bbbb", "cccc dddd eeee"]);
}

#[test]
fn a_marker_wider_than_the_terminal_keeps_the_text() {
    let list = RenderNode::list(true, Some(1000), vec![item(vec![paragraph("ab cd")])]);
    assert_eq!(plain(list, 4), ["1000. ab", "      cd"]);
}

#[test]
fn an_aligned_list_body_wraps_to_its_field_and_keeps_inline_runs_together() {
    let mut entry = item(vec![text("run "), RenderNode::inline_code("md compose doc.md"), text(" here")]);
    entry.attrs.set_text_layout(&TextLayoutHints {
        width: Some(TargetValue::universal(Length::ch(14))),
        alignment: Alignment::Right,
        ..TextLayoutHints::default()
    });
    let rows = draw(RenderNode::list(false, None, vec![entry]), &options(20));
    assert_eq!(shown(&rows), ["-", "      run md compose", "      doc.md here"]);
    assert_rows_self_contained(&rows);
}

#[test]
fn code_in_a_list_item_has_one_blank_row_on_each_inner_side() {
    let children = vec![paragraph("before"), fence("a"), fence("b"), paragraph("after"), paragraph("last")];
    assert_eq!(
        plain(bullets(children), 40),
        ["- before", "", "  ```text", "  a", "  ```", "", "  ```text", "  b", "  ```", "", "  after", "  last"]
    );
}

#[test]
fn a_leading_or_trailing_fence_adds_no_outer_blank_row() {
    let list = RenderNode::list(
        false,
        None,
        vec![item(vec![fence("a"), paragraph("after")]), item(vec![paragraph("before"), fence("b")]), item(vec![fence("c")])],
    );
    assert_eq!(
        plain(list, 40),
        [
            "-", "  ```text", "  a", "  ```", "", "  after", "- before", "", "  ```text", "  b", "  ```", "-", "  ```text",
            "  c", "  ```"
        ]
    );
}

#[test]
fn an_unseen_comment_neither_widens_the_gap_beside_code_nor_takes_the_marker() {
    let comment = || RenderNode::html("<!-- note -->", true);
    let children = vec![comment(), fence("a"), comment(), paragraph("after")];
    assert_eq!(plain(bullets(children), 40), ["-", "  ```text", "  a", "  ```", "", "  after"]);
}

#[test]
fn top_level_fences_are_one_blank_row_apart() {
    let document = vec![fence("a"), fence("b"), paragraph("after")];
    assert_eq!(plain_document(document, 40), ["```text", "a", "```", "", "```text", "b", "```", "", "after"]);
}

#[test]
fn a_nested_list_wraps_inside_both_indents() {
    let nested = bullets(vec![paragraph("outer"), bullets(vec![paragraph("one"), paragraph("two three four")])]);
    assert_eq!(plain(nested, 13), ["- outer", "  - one", "    two three", "    four"]);
}

#[test]
fn quote_rails_are_drawn_once_beside_wrapped_rows() {
    let quote = |children| RenderNode::block_quote(children);
    let rows = draw(quote(vec![styled_paragraph(), quote(vec![paragraph("inner words here")])]), &options(14));
    let cells = shown(&rows);
    assert!(cells.iter().all(|row| row.starts_with('│')), "{cells:#?}");
    assert!(rows.iter().all(|row| visible_width(row) <= 14), "{cells:#?}");
    assert_eq!(cells[cells.len() - 2..], ["│ │ inner", "│ │ words here"]);
    assert_spans_wrap(&rows);
    assert_rows_self_contained(&rows);
}

fn styled_quote(children: Vec<RenderNode>) -> RenderNode {
    let mut quote = RenderNode::block_quote(children);
    quote.attrs.set_style(&Style {
        border: Some(Border {
            sides: BorderSides::Sides { top: false, right: false, bottom: false, left: true },
            ..Border::default()
        }),
        ..Style::default()
    });
    quote
}

#[test]
fn a_styled_quote_wraps_prose_without_the_context_asking() {
    let mut options = options(16);
    options.context.wrap_prose = false;
    let rows = draw(
        styled_quote(vec![
            RenderNode::heading(HeadingDepth::new(2).unwrap(), vec![text("A heading that wraps")]),
            styled_paragraph(),
            bullets(vec![paragraph(LONG)]),
        ]),
        &options,
    );
    let cells = shown(&rows);
    assert_eq!(cells[..2], ["│## A heading", "│that wraps"]);
    // A token wider than the row stays whole beside its marker.
    assert_eq!(cells.last().unwrap(), &format!("│- {LONG}"));
    assert_spans_wrap(&rows);
    assert_rows_self_contained(&rows);
}

/// Draws rows of its own width, and records nothing else.
struct WideCode;

impl CodeRenderer for WideCode {
    fn render_terminal_code(
        &self,
        _lang: Option<&str>,
        _value: &str,
        _meta: Option<&str>,
        _attrs: &NodeAttrs,
        _context: TerminalCodeContext,
    ) -> Option<String> {
        Some("one two three four five\nsix".to_string())
    }

    fn render_browser_code(
        &self,
        _lang: Option<&str>,
        _value: &str,
        _meta: Option<&str>,
        _attrs: &NodeAttrs,
    ) -> Option<BrowserFragment<Ready>> {
        None
    }
}

#[test]
fn only_a_code_node_with_a_wrap_policy_keeps_the_hooks_rows() {
    let mut options = options(11);
    options.code_renderer = Some(Rc::new(WideCode));
    assert_eq!(shown(&draw(styled_quote(vec![fence("x")]), &options)), ["│one two th", "│six"]);

    let mut wrapped = fence("x");
    wrapped.attrs.set_layout(&Layout { word_wrap: WordWrap::WrapProse(None, None), ..Layout::default() });
    assert_eq!(shown(&draw(styled_quote(vec![wrapped]), &options)), ["│one two three four five", "│six"]);
}

#[test]
fn a_quote_leaves_table_and_rule_rows_alone() {
    let row = |cells: [&str; 2]| {
        RenderNode::table_row(cells.map(|cell| RenderNode::table_cell(vec![text(cell)])).to_vec())
    };
    let table = RenderNode::table(vec![ColumnAlign::Left, ColumnAlign::Left], vec![row(["a", "b"]), row(["one two three four five six seven", "eight nine ten"])]);
    let alone = shown(&draw(table.clone(), &options(50)));
    let quoted = shown(&draw(styled_quote(vec![table, RenderNode::thematic_break()]), &options(51)));
    let expected: Vec<String> = alone.iter().map(|row| format!("│{row}")).collect();
    assert_eq!(quoted[..expected.len()], expected);
    assert_eq!(visible_width(quoted.last().unwrap()), 51);
}

#[test]
fn a_disclosure_wraps_its_summary_and_its_body_once() {
    let disclosure = |body| RenderNode::disclosure(vec![text("Read the complete summary")], body, None);
    let rows = draw(disclosure(vec![bullets(vec![paragraph("alpha beta gamma delta")]), styled_paragraph()]), &options(18));
    let cells = shown(&rows);
    assert_eq!(
        cells[..6],
        ["Read the complete", "summary", "", "│ - alpha beta", "│   gamma delta", "│"],
        "{cells:#?}"
    );
    assert!(rows[3].contains("\x1b[2m") && rows[3].contains("\x1b[3m"), "{:?}", rows[3]);
    assert_spans_wrap(&rows);
    assert_rows_self_contained(&rows);

    // A plain render has no bar: the body is ordinary blocks.
    assert_eq!(
        plain(disclosure(vec![paragraph("alpha beta gamma")]), 12),
        ["Read the", "complete", "summary", "", "alpha beta", "gamma"]
    );
}

#[test]
fn a_token_wider_than_the_row_is_whole_and_indented_in_prose() {
    let document = vec![
        paragraph(&format!("see {LONG} now")),
        bullets(vec![paragraph("a"), paragraph(&format!("see {LONG} now"))]),
        RenderNode::block_quote(vec![paragraph(LONG)]),
    ];
    let rows = plain_document(document, 16);
    assert_eq!(
        rows,
        [
            "see".to_string(),
            LONG.to_string(),
            "now".to_string(),
            String::new(),
            "- a".to_string(),
            "  see".to_string(),
            format!("  {LONG}"),
            "  now".to_string(),
            String::new(),
            format!("> {LONG}"),
        ]
    );
}

/// Every token of `expected` survives, split only at cell edges.
fn assert_letters_kept(rows: &[String], expected: &str) {
    let letters: String = rows.join("").chars().filter(|ch| ch.is_alphanumeric() || *ch == '_').collect();
    assert!(letters.contains(expected), "{rows:#?}");
    assert!(rows.iter().all(|row| !row.contains("-")), "synthetic hyphen: {rows:#?}");
}

#[test]
fn a_table_cell_closes_a_wrapped_hyperlink_before_its_border() {
    let row = |cell| RenderNode::table_row(vec![RenderNode::table_cell(vec![cell])]);
    let link = RenderNode::link(URL, None, vec![text("the complete option reference for composing")]);
    let rows = draw(RenderNode::table(vec![ColumnAlign::Left], vec![row(text("name")), row(link)]), &options(24));
    let widths: Vec<u32> = rows.iter().map(|row| visible_width(row)).collect();
    assert!(widths.iter().all(|width| *width == widths[0] && *width <= 24), "{widths:?}\n{:#?}", shown(&rows));
    assert!(rows.iter().filter(|row| row.contains(URL)).count() > 1, "{rows:#?}");
    assert_rows_self_contained(&rows);
}

#[test]
fn a_fixed_table_column_splits_an_overlong_token_without_a_hyphen() {
    let marked = biscuit_terminal::utils::block_constraint::unbreakable(LONG);
    let table = Table::new()
        .with_columns(vec![TableColumn::new("name").with_fixed_width(12)])
        .with_data(vec![vec![marked.into()]]);
    let rows: Vec<String> = strip_ansi_codes(&table.render_optimistic(Some(40))).lines().map(str::to_string).collect();
    let width = visible_width(&rows[0]);
    assert!(rows.iter().all(|row| visible_width(row) == width), "{rows:#?}");
    assert_letters_kept(&rows, LONG);
}

#[test]
fn a_printed_url_is_split_in_a_cell_and_whole_in_prose() {
    let link = || RenderNode::link(URL, None, vec![text("docs")]);
    let output = OutputOptions::new(Width::Columns(18), TerminalProfile::plain()).with_verbosity(1);
    let mut options = TerminalRenderOptions::from_output_options(&output, RenderStrictness::Strict);
    options.context.wrap_prose = true;
    let prose = draw(RenderNode::paragraph(vec![link()]), &options);
    assert!(prose.iter().any(|row| row.contains(URL)), "{prose:#?}");

    let mut columns = RenderNode::block_quote(vec![RenderNode::paragraph(vec![link()]), paragraph("right")]);
    columns.attrs.set_columns_hints(&ColumnsHints {
        left_count: 1,
        gap: 2,
        left_width: ColumnWidthKind::Fixed(10),
        stack_below: false,
    });
    let rows = draw(columns, &options);
    assert!(rows.iter().all(|row| visible_width(row) <= 18), "{rows:#?}");
    let left: String = rows.iter().map(|row| row.chars().take(10).collect::<String>().trim_end().to_string()).collect();
    assert!(left.contains(URL), "{rows:#?}");
}

#[test]
fn two_columns_stay_within_their_edges() {
    let columns = TwoColumn::new(format!("see {LONG}"), "right side");
    let output = strip_ansi_codes(&columns.render_optimistic(Some(40)));
    let rows: Vec<String> = output.lines().map(str::to_string).collect();
    assert!(rows.iter().all(|row| visible_width(row) <= 40), "{rows:#?}");
    let edge = rows[0].find("right").expect("the right column");
    assert!(rows[1..].iter().all(|row| row.chars().skip(edge).all(|ch| "side ".contains(ch))), "{rows:#?}");
    assert_letters_kept(&rows, "darkmatter");
}

#[test]
fn the_notice_for_a_table_that_cannot_fit_wraps_like_prose() {
    let table = Table::new()
        .with_columns(vec![TableColumn::new("name").with_fixed_width(40)])
        .with_data(vec![vec!["value".into()]]);
    let cursor = table.clone().prefer_cursor_alignment();
    let mut term = Terminal::builder().width(20).build();
    term.is_tty = true;
    for table in [&table, &cursor] {
        let rows: Vec<String> = table.render(&term).lines().map(str::to_string).collect();
        assert!(rows.len() > 1 && rows.iter().all(|row| visible_width(row) <= 20), "{rows:#?}");
        assert_eq!(
            rows.join(" "),
            "Table could not be rendered in 20 columns. \
             Fixed-width columns require 40 content columns before borders."
        );
    }
}
