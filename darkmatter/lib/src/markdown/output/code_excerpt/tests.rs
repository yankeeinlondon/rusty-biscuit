//! Excerpts drawn through the code hook with explicit terminal contexts, as a
//! render tree draws them.
#![allow(deprecated)]

use renderable::color::{ColorMode as PageMode, TerminalCodeContext};
use renderable::tree::{CodeRenderer as _, NodeAttrs};

use super::*;
use crate::markdown::highlighting::{CodeBlockMode, ThemePair};
use crate::markdown::render_tree::code_renderer::{CODE_HINTS, EXCERPT_HINT, TerminalCodeRenderer};
use crate::testing::strip_ansi_codes;

/// `darkmatter/README.md` line 12 before its links were shortened: one
/// 80-column token between ordinary words.
const README_LINE: &str = "  [inline collection callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks), such as `map(people, p => p.name)`";
const README_TOKEN: &str = "callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks),";

const WIDTHS: [Width; 4] = [Width::Columns(54), Width::Columns(80), Width::Columns(140), Width::Unlimited];

fn renderer() -> TerminalCodeRenderer {
    TerminalCodeRenderer::new_with_code_block_mode(CodeBlockMode::Same).with_theme_override(Some(ThemePair::OneHalf))
}

fn attrs(lines: Vec<CodeExcerptLineHint>) -> NodeAttrs {
    let mut attrs = NodeAttrs::default();
    let hint = serde_json::to_value(CodeExcerptHint { lines }).unwrap();
    attrs.set_hint(CODE_HINTS, EXCERPT_HINT, hint);
    attrs
}

fn context() -> CodeExcerptLineHint {
    CodeExcerptLineHint::default()
}

/// Marks the first `token` of `line`.
fn span(line: &str, token: &str) -> CodeExcerptLineHint {
    let start = line.find(token).expect("token");
    CodeExcerptLineHint { marked: true, highlight: Some(start..start + token.len()), caret: Some(start) }
}

fn point(at: usize) -> CodeExcerptLineHint {
    CodeExcerptLineHint { marked: true, highlight: None, caret: Some(at) }
}

fn draw(lang: &str, code: &str, hints: &[CodeExcerptLineHint], width: Width, depth: ColorDepth, page: PageMode) -> String {
    let context = TerminalCodeContext::new(width, depth, page);
    renderer().render_terminal_code(Some(lang), code, None, &attrs(hints.to_vec()), context).expect("excerpt")
}

fn styled(lang: &str, code: &str, hints: &[CodeExcerptLineHint], width: Width) -> String {
    draw(lang, code, hints, width, ColorDepth::TrueColor, PageMode::Dark)
}

fn plain(lang: &str, code: &str, hints: &[CodeExcerptLineHint], width: Width) -> Vec<String> {
    let output = draw(lang, code, hints, width, ColorDepth::None, PageMode::Dark);
    assert!(!output.contains('\x1b'), "{output:?}");
    output.lines().map(str::to_string).collect()
}

fn html(lang: &str, code: &str, hints: &[CodeExcerptLineHint]) -> String {
    renderer().render_browser_code(Some(lang), code, None, &attrs(hints.to_vec())).expect("excerpt").render()
}

/// The panel's rows without color, side padding, or the two shaded rows.
fn panel_rows(output: &str) -> Vec<String> {
    let rows: Vec<String> = output.lines().map(strip_ansi_codes).map(|row| row.to_string()).collect();
    assert!(rows[0].trim().is_empty() && rows.last().unwrap().trim().is_empty(), "{rows:#?}");
    rows[1..rows.len() - 1].iter().map(|row| row[1..].trim_end().to_string()).collect()
}

/// Every piece of text drawn on the span background, with the escape state
/// open around it.
fn span_text(output: &str, background: &str) -> Vec<String> {
    output
        .lines()
        .flat_map(|row| row.split(background).skip(1))
        .map(|piece| strip_ansi_codes(piece.split("\x1b[22;24m").next().unwrap()).to_string())
        .collect()
}

const DARK_SPAN: &str = "\x1b[48;2;142;36;77m";
const LIGHT_SPAN: &str = "\x1b[48;2;249;198;211m";

#[test]
fn a_panel_is_one_rectangle_no_wider_than_the_cap() {
    let code = format!("before\n{README_LINE}\nafter");
    let hints = [context(), span(README_LINE, README_TOKEN), context()];
    for width in WIDTHS {
        let expected = width.as_columns().unwrap_or(u32::MAX).min(EXCERPT_MAX_WIDTH);
        let output = styled("markdown", &code, &hints, width);
        assert!(output.lines().all(|row| visible_width(row) == expected), "{width:?}: {output}");
        assert!(!output.contains("\x1b[7m") && !output.contains('^') && !output.contains('…'), "{output:?}");
        assert!(output.lines().all(|row| row.starts_with("\x1b[0m\x1b[48;2;") && row.ends_with("\x1b[0m")), "{output:?}");
        let rows = panel_rows(&output);
        assert_eq!(rows[0], "  before");
        assert_eq!(rows.last().unwrap(), "  after");
        assert_eq!(rows.iter().filter(|row| row.starts_with("▶ ")).count(), 1, "{rows:#?}");
        assert!(rows.iter().all(|row| row.starts_with("▶ ") || row.starts_with("  ")), "{rows:#?}");
    }
}

#[test]
fn an_oversized_token_breaks_after_a_separator_and_ordinary_words_do_not() {
    let hints = [span(README_LINE, README_TOKEN)];
    assert_eq!(
        plain("markdown", README_LINE, &hints, Width::Columns(80)),
        [
            "▶   [inline collection",
            "  callbacks](./docs/topics/darkmatter-expressions.md#",
            "  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^",
            "  inline-collection-callbacks), such as `map(people, p => p.name)`",
            "  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^",
        ]
    );
    // Wide enough for the token, so it is never split.
    let rows = plain("markdown", README_LINE, &hints, Width::Columns(140));
    assert!(rows.iter().any(|row| row.contains(README_TOKEN)), "{rows:#?}");
    for width in WIDTHS {
        let output = styled("markdown", README_LINE, &hints, width);
        assert_eq!(span_text(&output, DARK_SPAN).concat(), README_TOKEN, "{width:?}");
    }
}

#[test]
fn a_segment_without_a_separator_is_cut_without_a_hyphen() {
    let code = "k: abcdefghijklmnop";
    assert_eq!(plain("yaml", code, &[context()], Width::Columns(10)), ["  k:", "  abcdefgh", "  ijklmnop"]);
}

#[test]
fn a_wrapped_span_is_underlined_beneath_each_row_it_reaches() {
    let code = "aaaa bbbb cccc dddd";
    assert_eq!(
        plain("text", code, &[span(code, "bbb cccc d")], Width::Columns(11)),
        ["▶ aaaa bbbb", "        ^^^", "  cccc dddd", "  ^^^^^^"]
    );
}

#[test]
fn grammar_state_crosses_lines_and_ignores_the_span() {
    let code = "/* one\ntwo let x */\nlet y = 1;";
    let color = |output: &str, token: &str| {
        let at = output.find(token).unwrap_or_else(|| panic!("{token}: {output:?}"));
        output[..at].rfind("\x1b[38;2;").map(|start| output[start..at].split('m').next().unwrap().to_string()).unwrap()
    };
    let output = styled("rust", code, &[context(), context(), context()], Width::Columns(80));
    let comment = color(&output, "one");
    assert_eq!(color(&output, "two let x"), comment, "the second row is still a comment");
    assert_ne!(color(&output, "let"), color(&output, " y"), "{output:?}");

    // Cutting `true` in half leaves the outer half its own syntax color.
    let line = "flag: true";
    let whole = styled("yaml", line, &[context()], Width::Columns(80));
    let cut = CodeExcerptLineHint { marked: true, highlight: Some(8..10), caret: None };
    let output = styled("yaml", line, &[cut], Width::Columns(80));
    assert_eq!(color(&output, "tr\x1b"), color(&whole, "true"));
    assert_eq!(span_text(&output, DARK_SPAN), ["ue"]);
}

#[test]
fn a_blank_marked_row_shows_only_its_marker_and_an_end_point_one_cell() {
    let blank = CodeExcerptLineHint { marked: true, ..CodeExcerptLineHint::default() };
    let output = styled("yaml", "a: 1\n", &[context(), blank.clone()], Width::Columns(20));
    assert_eq!(panel_rows(&output), ["  a: 1", "▶"]);
    assert!(!output.contains(DARK_SPAN));
    assert_eq!(plain("yaml", "a: 1\n", &[context(), blank], Width::Columns(20)), ["  a: 1", "▶"]);

    // A point past the last character, and on an empty line.
    let hints = [point(4), point(0)];
    assert_eq!(plain("yaml", "a: 1\n", &hints, Width::Columns(20)), ["▶ a: 1", "      ^", "▶", "  ^"]);
    let output = styled("yaml", "a: 1\n", &hints, Width::Columns(20));
    assert_eq!(span_text(&output, DARK_SPAN), [" ", " "]);
    let output = html("yaml", "a: 1\n", &hints);
    assert_eq!(output.matches(r#"<mark class="excerpt-highlight"></mark>"#).count(), 2, "{output}");
}

#[test]
fn a_final_newline_adds_no_row() {
    assert_eq!(plain("yaml", "a: 1\r\n", &[point(0)], Width::Columns(20)), ["▶ a: 1", "  ^"]);
}

#[test]
fn a_point_or_an_empty_or_reversed_span_marks_one_character() {
    #[allow(clippy::reversed_empty_ranges)]
    for highlight in [None, Some(3..3), Some(5..2), Some(40..50)] {
        let hint = CodeExcerptLineHint { marked: true, highlight, caret: Some(3) };
        assert_eq!(plain("text", "ab 日本", &[hint], Width::Columns(20)), ["▶ ab 日本", "     ^^"]);
    }
    // Offsets inside a character mark that character.
    let hint = CodeExcerptLineHint { marked: true, highlight: Some(4..5), caret: None };
    assert_eq!(plain("text", "ab 日本", &[hint], Width::Columns(20)), ["▶ ab 日本", "     ^^"]);
}

#[test]
fn tabs_wide_and_combining_characters_keep_the_carets_aligned() {
    let line = "a\t日本 e\u{301}x\tz";
    let hint = |token| [span(line, token)];
    assert_eq!(plain("text", line, &hint("e\u{301}x"), Width::Columns(40)), ["▶ a   日本 e\u{301}x z", "           ^^"]);
    assert_eq!(plain("text", line, &hint("\t日"), Width::Columns(40))[1], "   ^^^^^");
    assert_eq!(plain("text", line, &hint("z"), Width::Columns(40))[1], "              ^");
}

#[test]
fn controls_never_reach_an_output_as_controls() {
    let line = "x\u{1b}[31m\u{7}\u{9b}2J\u{7f} end";
    let shown = "x\\e[31m\\x07\\u{9b}2J\\x7f end";
    let hints = [span(line, "\u{7}")];
    assert_eq!(plain("text", line, &hints, Width::Columns(60)), [format!("▶ {shown}"), format!("{}^^^^", " ".repeat(9))]);
    let output = styled("text", line, &hints, Width::Columns(60));
    assert_eq!(panel_rows(&output), [format!("▶ {shown}")]);
    assert!(!output.contains('\u{7}') && !output.contains('\u{9b}') && !output.contains('\u{7f}'));
    let output = html("text", line, &hints);
    assert!(output.chars().all(|ch| ch == '\n' || !ch.is_control()), "{output:?}");
}

#[test]
fn a_span_of_whitespace_survives_a_wrap() {
    let line = "aaaa   bbbb";
    let hints = [CodeExcerptLineHint { marked: true, highlight: Some(4..7), caret: None }];
    let output = styled("text", line, &hints, Width::Columns(9));
    assert_eq!(span_text(&output, DARK_SPAN).concat(), "   ");
}

#[test]
fn every_width_ends_and_keeps_every_character() {
    let line = "  日本語/path#frag\tword  x";
    let letters = |rows: &[String]| rows.concat().chars().filter(|ch| ch.is_ascii_alphabetic()).collect::<String>();
    for columns in 1..=30 {
        let output = styled("text", line, &[context()], Width::Columns(columns));
        assert!(output.lines().all(|row| visible_width(row) == columns), "{columns}: {output:?}");
        if columns >= 9 {
            let rows: Vec<String> = output.lines().map(|row| strip_ansi_codes(row).to_string()).collect();
            assert_eq!(letters(&rows), "pathfragwordx", "{columns}");
        }
    }
}

/// `(foreground, background)` of every truecolor run drawn on the span.
fn span_foregrounds(output: &str, background: &str) -> Vec<(u8, u8, u8)> {
    output
        .lines()
        .flat_map(|row| row.split(background).skip(1))
        .map(|piece| piece.split("\x1b[22;24m").next().unwrap())
        .flat_map(|piece| piece.split("\x1b[38;2;").skip(1))
        .map(|run| {
            let rgb: Vec<u8> = run.split('m').next().unwrap().split(';').map(|part| part.parse::<u8>().unwrap()).collect();
            (rgb[0], rgb[1], rgb[2])
        })
        .collect()
}

#[test]
fn span_text_is_readable_on_dark_and_light_panels() {
    let code = "# note\nkey: \"text\" # 12\nflag: true";
    let hints: Vec<_> = code.lines().map(|line| span(line, line)).collect();
    for (page, sgr, background, marker, fallback) in [
        (PageMode::Dark, DARK_SPAN, (142, 36, 77), "\x1b[38;2;224;108;117m\x1b[1m▶", (255, 255, 255)),
        (PageMode::Light, LIGHT_SPAN, (249, 198, 211), "\x1b[38;2;204;36;29m\x1b[1m▶", (0x1a, 0x1a, 0x1a)),
    ] {
        let output = draw("yaml", code, &hints, Width::Columns(60), ColorDepth::TrueColor, page);
        assert!(output.contains(marker), "{output:?}");
        assert!(output.contains(&format!("{sgr}\x1b[1;4m")), "{output:?}");
        let colors = span_foregrounds(&output, sgr);
        assert!(colors.iter().all(|color| contrast(*color, background) >= MIN_CONTRAST), "{colors:?}");
        assert!(colors.contains(&fallback), "a clashing token falls back: {colors:?}");
    }
    // A readable syntax color is kept.
    let output = styled("yaml", code, &hints, Width::Columns(60));
    assert!(span_foregrounds(&output, DARK_SPAN).iter().any(|color| *color != (255, 255, 255)), "{output:?}");
}

#[test]
fn contrast_follows_wcag() {
    assert!((contrast((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 0.001);
    assert!((contrast((119, 119, 119), (255, 255, 255)) - 4.48).abs() < 0.01);
}

#[test]
fn a_smaller_palette_still_sets_the_span_apart() {
    let code = "key: value";
    let hints = [span(code, "value")];
    for page in [PageMode::Dark, PageMode::Light] {
        for (depth, span_sgr) in [
            (ColorDepth::Enhanced, "\x1b[48;5;"),
            (ColorDepth::Basic, if page == PageMode::Dark { "\x1b[41m" } else { "\x1b[45m" }),
            (ColorDepth::Minimal, if page == PageMode::Dark { "\x1b[41m" } else { "\x1b[45m" }),
        ] {
            let output = draw("yaml", code, &hints, Width::Columns(40), depth, page);
            assert!(!output.contains(";2;"), "{depth:?}: {output:?}");
            let before = &output[..output.find("\x1b[1;4m").expect("a span")];
            let span = &before[before.rfind("\x1b[").unwrap()..];
            assert!(span.starts_with(span_sgr), "{depth:?}: {span:?}");
            let panel = &output["\x1b[0m".len()..=output[4..].find('m').unwrap() + 4];
            assert_ne!(span, panel, "{depth:?}");
            assert_eq!(panel_rows(&output), ["▶ key: value"]);
        }
    }
}

#[test]
fn html_nests_whole_syntax_runs_inside_the_mark() {
    let line = "key: \"a < b\"\t# note";
    let hint = CodeExcerptLineHint { marked: true, highlight: Some(1..9), caret: None };
    let output = html("yaml", &format!("top: 1\n{line}"), &[context(), hint]);
    assert!(
        output.starts_with(
            r#"<div class="code-block code-block--excerpt" style="background-color: #282c34; color: #dcdfe4;"><pre><code class="language-yaml">"#
        ),
        "{output}"
    );
    assert_eq!(output.matches(r#"<mark class="excerpt-highlight">"#).count(), 1);
    assert!(!output.contains('▶') && !output.contains("ln-gutter"), "{output}");
    // Tags close in the order they opened.
    let mut open: Vec<&str> = Vec::new();
    for tag in output.split('<').skip(1).map(|part| part.split('>').next().unwrap()) {
        match tag.strip_prefix('/') {
            Some(name) => assert_eq!(open.pop(), Some(name), "{output}"),
            None => open.push(tag.split(' ').next().unwrap()),
        }
    }
    assert!(open.is_empty());
    let marked = output.split("<mark class=\"excerpt-highlight\">").nth(1).unwrap().split("</mark>").next().unwrap();
    let mut text = String::new();
    let mut rest = marked;
    while let Some(at) = rest.find('<') {
        text.push_str(&rest[..at]);
        rest = &rest[at + rest[at..].find('>').unwrap() + 1..];
    }
    assert_eq!(html_escape::decode_html_entities(&(text + rest)), &line[1..9]);
    assert!(marked.starts_with("<span style=\"color: #") && marked.contains("background-color: #8e244d;"), "{marked}");
}

#[test]
fn the_hooks_block_mode_reaches_a_fragment_without_page_options() {
    let draw = |mode| {
        TerminalCodeRenderer::new_with_code_block_mode(mode)
            .with_theme_override(Some(ThemePair::OneHalf))
            .render_browser_code(Some("yaml"), "a: 1", None, &attrs(vec![point(0)]))
            .unwrap()
            .render()
    };
    assert_ne!(draw(CodeBlockMode::Same), draw(CodeBlockMode::Inverse));
}

#[test]
fn a_block_without_a_usable_hint_is_an_ordinary_block() {
    let mut malformed = NodeAttrs::default();
    malformed.set_hint(CODE_HINTS, EXCERPT_HINT, serde_json::json!("yes"));
    for attrs in [NodeAttrs::default(), malformed] {
        let context = |depth| TerminalCodeContext::new(Width::Columns(30), depth, PageMode::Dark);
        let hook = renderer();
        assert_eq!(hook.render_terminal_code(Some("yaml"), "a: 1", None, &attrs, context(ColorDepth::None)), None);
        let output = hook.render_terminal_code(Some("yaml"), "a: 1", None, &attrs, context(ColorDepth::TrueColor)).unwrap();
        assert!(strip_ansi_codes(&output).lines().any(|row| row.trim_end() == " a: 1"), "{output:?}");
        assert!(!hook.render_browser_code(Some("yaml"), "a: 1", None, &attrs).unwrap().render().contains("excerpt"));
    }
}

/// The whole path an entry uses: a marked status block around an excerpt node.
#[test]
fn a_status_block_draws_the_excerpt_uncut_beside_its_rail() {
    use biscuit_terminal::components::renderable::TerminalRenderable as _;
    use biscuit_terminal::components::status::StatusState;
    use biscuit_terminal::components::status_block::StatusBlock;
    use biscuit_terminal::terminal::Terminal;
    use renderable::layout::{Layout, Length, TargetValue};
    use renderable::markdown::MarkdownRenderable as _;
    use renderable::output::{OutputOptions, TerminalProfile};
    use renderable::tree::RenderNode;
    use renderable::wrap_policy::WordWrap;

    let mut node = RenderNode::code(Some("markdown".into()), None, README_LINE);
    node.attrs = attrs(vec![span(README_LINE, README_TOKEN)]);
    node.attrs.set_layout(&Layout {
        max_width: Some(TargetValue::universal(Length::ch(120))),
        word_wrap: WordWrap::WrapProse(None, None),
        ..Layout::default()
    });
    let mut block = StatusBlock::new(StatusState::Error)
        .with_rectangle_marker()
        .header("Error")
        .body_nodes(vec![node])
        .with_code_renderer(std::rc::Rc::new(renderer()));

    block.layout_mut().margin = Default::default();

    for (columns, panel) in [(54, 52), (80, 78), (140, 120)] {
        let mut term = Terminal::new_optimistic(columns);
        term.color_depth = biscuit_terminal::discovery::detection::ColorDepth::TrueColor;
        let output = block.render(&term);
        let rows: Vec<&str> = output.lines().skip(2).collect();
        assert!(rows.iter().all(|row| visible_width(row) == panel + 2), "{columns}: {rows:#?}");
        assert_eq!(span_text(&output, DARK_SPAN).concat(), README_TOKEN, "{columns}");
    }
    let plain = block.render(&Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain())));
    let carets = format!("{}{}", " ".repeat("▶   [inline collection ".chars().count()), "^".repeat(README_TOKEN.len()));
    assert!(plain.contains(&format!("┃ ▶   [inline collection {README_TOKEN} such as\n┃ {carets}\n")), "{plain}");
    let markdown = block.render_markdown();
    assert!(markdown.contains("```markdown") && markdown.contains(README_LINE) && !markdown.contains('▶'), "{markdown}");
}
