# Code Highlighting

Darkmatter syntax-highlights fenced code blocks (and `YamlBlock`) with
[`syntect`](https://github.com/trishume/syntect) and bat-curated themes from
[`two-face`](https://github.com/CosmicHorrorDev/two-face). Highlighting is the
one part of darkmatter rendering that is **theme- and color-mode-driven**.

## `ThemePair` — a mode-agnostic theme name

The user-facing theme is a [`ThemePair`] — an **abstract name** (`github`,
`one-half`, `dracula`, …), *not* a concrete light or dark theme. The concrete
theme is chosen at render time by resolving the pair against a [`ColorMode`]:

```text
ThemePair::resolve(ColorMode) -> Theme
  (Github,  Dark)  -> GithubDark
  (Github,  Light) -> GithubLight
  (OneHalf, Dark)  -> OneHalfDark
  ...
```

> **Do not conflate the name with a concrete theme.** `style.page.code.theme=github`
> does not mean "the dark GitHub theme"; it means "GitHub, resolved for the
> current mode."

### Pairs that share a light theme

A `ThemePair` is a (light theme, dark theme) couple; `resolve` returns one or the
other for the requested mode. The two slots are always distinct themes. Several
pairs use the same theme in their light slot:

| ThemePair | Light | Dark |
|-----------|-------|------|
| `dracula` | One Half Light | Dracula |
| `nord` | One Half Light | Nord |
| `monokai` | One Half Light | Monokai Extended |
| `vs-dark` | GitHub Light | VS Dark |

Because the two slots differ, the same `ThemePair` always produces different
output for a dark and a light page. (`dracula`, `nord`, and `monokai` share One
Half Light, so their light panels are identical to each other.)

## Code blocks match the page

By **default**, a code block uses the same color mode as the page around it: a
*dark* code panel on a dark page, and a *light* panel on a light one. The panel's
own background color is what separates it from the surrounding prose. In a
terminal the mode is the **terminal's** (the same source the page uses), so the
panel and the prose always agree.

You can ask for a contrasting panel instead, or pin one variant, with the mode
described next.

### `style.page.code.mode` / `CodeBlockMode`

Choose the panel's variant per document with the `style.page.code.mode`
frontmatter value (`same`, `inverse`, `dark`, or `light`), backed by the [`CodeBlockMode`] enum and
`DarkmatterPage::with_code_block_mode(...)`. `md schema about --code-block
<MODE>` sets the same mode for that report (it is not a rendering flag):

| Mode | Code-block variant |
|------|--------------------|
| `same` (default) | match the page: dark panel on dark, light panel on light |
| `inverse` | opposite of the page: light panel on dark, dark panel on light |
| `dark` | always the dark variant |
| `light` | always the light variant |

Set the code theme and mode in frontmatter, or for one render with style
setters on the command line; a setter wins over the document's value:

```yaml
---
style:
    page:
        code:
            theme: github
            mode: inverse
---
```

```sh
md notes.md style.page.code.theme=dracula style.page.code.mode=light
md notes.md --output html style.page.code.mode=inverse
```

With no `page.code.theme`, the code theme is the `CODE_THEME` environment
variable, else the pair matching the prose theme (`page.theme`); see
[Themes, Code Blocks, and Line Numbers](../topics/layouts-and-style.md#themes-code-blocks-and-line-numbers).
A fence's own `theme=` still wins for that block.

`CodeBlockMode::resolve(page_mode)` produces the concrete [`ColorMode`] the code
highlighter resolves the theme against (`same` → `page_mode`, `inverse` →
`page_mode.inverted()`).
The terminal render-tree path threads the mode through `TerminalCodeRenderer`
and builds the highlighter with `CodeHighlighter::new(theme, resolved_mode)`.
The HTML/browser path honors the mode too: it travels on
`HtmlOptions::code_block_mode` (set from `DarkmatterPage::with_code_block_mode`),
and `render_browser_code` resolves the panel variant against it through the same
`ThemePair::resolve_for_surface` boundary the terminal uses.

Theme *selection* uses the resolved mode; the panel's
*internal* contrast decisions — the header-pill text color and the
highlighted-line background math — key off the **resolved theme background** via
`code_block::mode_for_background`, not the requested mode. That keeps the panel
chrome readable whichever of a pair's two themes is shown — e.g. light header
text when `mode: inverse` puts a pair's dark theme on a light page.

```rust
use darkmatter::markdown::highlighting::{CodeBlockMode, ColorMode};

assert_eq!(CodeBlockMode::default(), CodeBlockMode::Same);
assert_eq!(CodeBlockMode::Same.resolve(ColorMode::Dark), ColorMode::Dark);
assert_eq!(CodeBlockMode::Inverse.resolve(ColorMode::Dark), ColorMode::Light);
// On a dark page:
// `github` code theme, `same`     -> GithubDark panel
// `github` code theme, `inverse`  -> GithubLight panel
// `dracula` code theme, `inverse` -> OneHalfLight panel (dracula's light theme)
```

## HTML follows the same rule

HTML/browser code blocks choose their variant exactly as the terminal does. The
terminal detects the live light/dark mode; for HTML the `HtmlOptions::color_mode` is the
caller-declared page mode. In both cases the *code* theme resolves against the
mode produced by `CodeBlockMode::resolve(page_mode)`, so by default a dark page
emits a dark code panel, and a Markdown ` ```yaml ` fence gets the same
highlighted markup as a `YamlBlock`.

The browser path renders the highlighted markup from the page's resolved
`HtmlOptions` — the same options that build the injected `.code-block` panel
background — so markup and stylesheet always agree on theme and variant.
`style.page.code.mode` and
`DarkmatterPage::with_code_block_mode` therefore apply to **both** terminal and
browser. A `CodeBlock::with_theme(theme)` / `md code-block --theme` override
wins over the page/context theme on both surfaces.

### Where the panel colors come from

Highlighted code sets a text color on every token, but those colors are only
readable on the theme's own background: a dark theme's pale text disappears on a
white page. So HTML code always comes with its panel, a background color and a
text color for anything the highlighter does not color, such as line numbers.
Which form it takes depends on whether the HTML has a stylesheet:

| HTML | Panel colors |
|------|--------------|
| A full document (`md --output html`, `render_to_browser_document`, `Markdown::as_html`), or the wrapped fragment of a page with margins, a background, or browser features | one `.code-block` rule in a `<style>` element |
| A fragment with no stylesheet: `CodeBlock`, `YamlBlock`, a log entry, `render_to_browser` for an undecorated page | a `style` attribute on each code block |
| A report or code output from a command: `md validate refs`, `md graph`, `md schema validate`, `md schema detect`, `md code-block` | a `style` attribute on each code block |

```html
<!-- in a full document -->
<style>.code-block{background-color: #282c34; color: #dcdfe4;}</style>
<div class="code-block">…</div>

<!-- in a fragment or a report -->
<div class="code-block" style="background-color: #282c34; color: #dcdfe4;">…</div>
```

Your own stylesheet can restyle `.code-block` in a full document. An inline
`style` attribute wins over a stylesheet, so in a fragment or report use
`!important`.

Fragments and reports cannot know whether the reader's page is light or dark, so
they use the dark variant of their theme: the one you choose (`md code-block
--theme`, `CodeBlock::with_theme`), else `CODE_THEME` or `THEME`, else the
default. The panel keeps them readable on either kind of page.

`HtmlOptions::include_styles = false` turns the `.code-block` rule off and adds
nothing in its place: a caller that sets it supplies the panel colors.

## Where this lives

- `darkmatter/lib/src/markdown/highlighting/themes.rs` — `ThemePair`,
  `ColorMode`, `ColorMode::inverted`, `ThemePair::resolve`, the `Theme` enum,
  `CodeBlockMode` (+ `resolve`), and the `two-face` embedded-theme mapping.
- `darkmatter/lib/src/markdown/highlighting/mod.rs` — `CodeHighlighter`.
- `darkmatter/lib/src/markdown/output/code_block.rs` — shared terminal/HTML
  code-block rendering, `mode_for_background`, padding behavior.
- `darkmatter/lib/src/markdown/render_tree/code_renderer.rs` —
  `TerminalCodeRenderer`, which threads `CodeBlockMode` and resolves the
  terminal code-block variant via `CodeHighlighter::new`.
- `darkmatter/cli/src/args/target.rs` — `md schema about --code-block`.
- HTML/browser variant selection: `markdown/render_tree/code_renderer.rs`
  (`render_browser_code`) and the `as_html` path.

[`ThemePair`]: ../../lib/src/markdown/highlighting/themes.rs
[`ColorMode`]: ../../lib/src/markdown/highlighting/themes.rs
[`ColorMode::inverted()`]: ../../lib/src/markdown/highlighting/themes.rs
[`CodeBlockMode`]: ../../lib/src/markdown/highlighting/themes.rs
