//! An HTML code panel's light/dark variant follows
//! `HtmlOptions::code_block_mode`: by default the page's own variant (`same`),
//! and the opposite one under `inverse`. Prose is unaffected.

use darkmatter::markdown::Markdown;
use darkmatter::markdown::highlighting::{CodeBlockMode, CodeHighlighter, ColorMode, ThemePair};
use darkmatter::markdown::output::HtmlOptions;

/// `#rrggbb` background of a resolved (theme-pair, mode) pair.
fn theme_bg_hex(pair: ThemePair, mode: ColorMode) -> String {
    let bg = CodeHighlighter::new(pair, mode)
        .theme()
        .settings
        .background
        .expect("theme has a background");
    format!("#{:02x}{:02x}{:02x}", bg.r, bg.g, bg.b)
}

/// A fenced block on a `page` surface; `None` leaves the default code mode.
fn html(pair: ThemePair, page: ColorMode, code_block_mode: Option<CodeBlockMode>) -> String {
    let md: Markdown = "```rust\nfn main() {}\n```\n".into();
    let mut opts = HtmlOptions::default();
    opts.code_theme = pair;
    opts.prose_theme = pair;
    opts.color_mode = page;
    if let Some(mode) = code_block_mode {
        opts.code_block_mode = mode;
    }
    md.as_html(opts).expect("as_html")
}

/// The panel paints `pair`'s `panel` variant and never the other one.
fn assert_panel(html: &str, pair: ThemePair, panel: ColorMode) {
    let rule = |mode| format!("background-color: {};", theme_bg_hex(pair, mode));
    assert!(html.contains(&rule(panel)), "expected the {panel:?} {pair:?} panel");
    assert!(!html.contains(&rule(panel.inverted())), "unexpected {:?} {pair:?} panel", panel.inverted());
}

#[test]
fn html_code_block_matches_the_page_by_default() {
    // Dracula pairs with OneHalfLight, so no pair is mode-invariant.
    for pair in [ThemePair::Github, ThemePair::Dracula] {
        for page in [ColorMode::Dark, ColorMode::Light] {
            assert_panel(&html(pair, page, None), pair, page);
        }
    }
}

#[test]
fn html_code_block_honors_every_explicit_mode() {
    for page in [ColorMode::Dark, ColorMode::Light] {
        for (mode, panel) in [
            (CodeBlockMode::Same, page),
            (CodeBlockMode::Inverse, page.inverted()),
            (CodeBlockMode::Dark, ColorMode::Dark),
            (CodeBlockMode::Light, ColorMode::Light),
        ] {
            assert_panel(&html(ThemePair::Github, page, Some(mode)), ThemePair::Github, panel);
        }
    }
}
