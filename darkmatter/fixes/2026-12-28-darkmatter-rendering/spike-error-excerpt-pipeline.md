# Spike 1: Error Excerpt Code-Block Pipeline (`biscuit-terminal` ↔ `darkmatter`)

## 1. Executive Summary

**Verdict: Architecture proven end-to-end across all 4 targets with zero edits to `renderable`, zero new crate dependencies, and zero breaking signature changes to `LogEntry`, `StatusBlock`, or `claudine`.**

In an isolated `share` workspace, a working prototype of Spec Item 6d was implemented and empirically verified — rendering syntax-highlighted, line-number-free, word-wrapped, span-highlighted source excerpt code blocks capped at `min(120, inner_status_block_width)` columns inside `biscuit-terminal`'s `StatusBlock::with_rectangle_marker`.

### What Was Proven (Empirically Verified via `just test-slice` & `cargo check`)

- **All 4 rendering targets work from one canonical `NodeKind::Code` tree projection:**
  1. **Styled Terminal (Dark & Light `same` mode):** Full `syntect` syntax highlighting across original multi-line source before wrapping; inline offending-span highlight overlaid cleanly across `syntect` token boundaries and preserved across wrapped sub-lines; `▶ ` / `  ` continuation gutters; symmetrical 1-row top & bottom shaded padding; no redundant language tab row; no line numbers; uniform rectangular shaded band width; zero `\x1b[7m` reverse video; zero corruption from `BlockQuote::wrap_lines` or `Writer::cut_code_lines`.
  2. **Plain / `NO_COLOR` / Piped Non-TTY:** Word-wrapped to `min(120, inner_width)` when bounded and `120` when `Width::Unlimited`; `▶ ` / `  ` gutters; aligned `^^^` underline directly beneath every wrapped offending sub-line; exact display-width alignment on tabs (`4`-col stops), wide Unicode (`日本語`), and escaped control sequences (`\e`, `\xNN`, `\u{NN}`); zero ANSI escape bytes.
  3. **Markdown (`LogEntry::markdown()`):** Clean fenced code block with inferred language tag (`markdown`, `yaml`, etc.), raw source lines with no `▶ ` gutter and no ANSI escapes, and zero empty `>` spacer artifacts.
  4. **HTML (`LogEntry::render_html_fragment()`):** `<div class="code-block code-block--excerpt"><pre><code class="language-...">` with `syntect` `<span style="color: ...">` runs cleanly nested inside semantic `<mark class="excerpt-highlight">` tags (never overlapping tags), with zero empty `<p></p>` spacer artifacts.
- **Zero changes to `renderable`:** Existing primitives (`NodeKind::Code`, `CodeRenderer`, `Layout::max_width = Length::ch(120)`, `Layout::word_wrap = WordWrap::WrapProse`, and `NodeAttrs::data` extension hints under `darkmatter.code`) already express the entire cross-crate contract.
- **Zero breaking changes downstream:** `biscuit-terminal` (`52/52` `status_block` + `cut_code` tests pass), `darkmatter` (`5/5` end-to-end spike tests pass), and `cargo check -p claudine --tests` compiles cleanly without touching `claudine`.

### Key Gotchas Surfaced Early

1. **`darkmatter/README.md` line 12 contains an 80-character unbreakable Markdown link token** (`callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks),`). At terminal width `80` (`inner_width = 78`, code content budget `74`), preserving it intact avoids mid-word slicing (matching Item 4 / Item 6d) and widens the shaded band from `78` to `84` columns (`86` with `┃ `). At widths `100` and `140`, it fits cleanly inside the budget. See Section 4 for the concrete trade-off recommendation.
2. **HTML `StatusBlock` spacer synergy with Item 6b:** Using `Layout::padding.top = TargetValue::per_target(terminal=Length::ch(1), browser=Length::Zero)` on `StatusBlock`'s `BlockQuote` produces the blank `┃` spacer row in terminal & plain output via `style.rs`'s existing `padding.top` path *without* adding an empty `Paragraph` child, keeping Markdown and HTML free of empty `<p>` / `>` artifacts.
3. **`TerminalCodeRenderer::resolve_browser_surface` ignored `self.code_block_mode`** when `self.html_options` was `None`, causing `TerminalCodeRenderer::new_with_code_block_mode(CodeBlockMode::Same)` to fall back to `HtmlOptions::default().code_block_mode` in HTML. Forwarding `self.code_block_mode` when `self.html_options.is_none()` fixes cross-target parity cleanly.

---

## 2. Recommended Cross-Crate Architecture

The dependency graph remains strictly one-way (`renderable` ← `biscuit-terminal` ← `darkmatter` ← `claudine` / `darkmatter-cli`). `biscuit-terminal` gains **zero** new dependencies (`syntect` and `darkmatter` stay strictly inside `darkmatter`).

```mermaid
flowchart LR
    subgraph darkmatter["darkmatter"]
        CS["CapturedSite / ExcerptLine (+ highlight)"]
        PE["PlacedExcerpt::nodes() (NodeKind::Code, max_width=120ch)"]
        LE["LogEntry::frame() (attaches TerminalCodeRenderer)"]
        TCR["TerminalCodeRenderer (impl CodeRenderer)"]
        ENG["code_block.rs excerpt engine (Terminal / Plain / HTML)"]
    end

    subgraph biscuit["biscuit-terminal"]
        SB["StatusBlock (+ with_code_renderer)"]
        WR["render_tree::Writer (skip BlockQuote re-wrap & cut_code_lines)"]
    end

    subgraph renderable["renderable (unchanged)"]
        TR["CodeRenderer trait & NodeKind::Code"]
        MD["render_markdown_node (fenced block)"]
        BR["render_browser_node (calls render_browser_code)"]
    end

    CS --> PE --> LE --> SB
    SB -->|Terminal / Plain| WR --> TCR --> ENG
    SB -->|HTML| BR --> TCR --> ENG
    SB -->|Markdown| MD
    TCR -.implements.-> TR
```

### Exact Crate Responsibilities & Symbol-Level Contract

#### `renderable` — **No Changes Needed**
Already provides:
- `renderable::tree::CodeRenderer` (`render_terminal_code` + `render_browser_code`)
- `renderable::tree::NodeKind::Code { lang, meta, value }`
- `renderable::layout::Layout { max_width: Some(TargetValue::universal(Length::ch(120))), word_wrap: WordWrap::WrapProse(None, None), .. }`
- `renderable::output::Width::capped_at(120)` — caps `Columns(n)` to `Columns(n.min(120))` and caps `Unlimited` / `Source` to `Columns(120)`.
- `NodeAttrs::set_hint(HintNamespace("darkmatter.code"), "excerpt", ...)` — passes `ValidationMode::Full` with zero warnings or errors.

#### `biscuit-terminal` — **2 Surgical Changes (No `syntect`, No `darkmatter`)**
1. **`biscuit-terminal/lib/src/components/status_block.rs`:**
   - Add private field `code_renderer: Option<Rc<dyn CodeRenderer>>` to `StatusBlock` (keep `#[derive(Clone)]`, implement `Debug` manually printing `code_renderer: self.code_renderer.is_some()`, matching `TerminalRenderOptions` and `BrowserRenderOptions`).
   - Add additive builder `pub fn with_code_renderer(mut self, code_renderer: Rc<dyn CodeRenderer>) -> Self`.
   - Forward `self.code_renderer` into `TerminalRenderOptions::code_renderer` in `render_via_tree` (and `render_bespoke`) and into `BrowserRenderOptions::code_renderer` in `render_html_fragment`.
   - Zero breaking changes to any existing `StatusBlock` constructor or `TerminalRenderable` / `BrowserRenderable` / `MarkdownRenderable` / `TreeRenderable` impl.
2. **`biscuit-terminal/lib/src/render_tree/render.rs`:**
   - **Styled `NodeKind::BlockQuote` seam:** Wrap children *per block* instead of flattening all children and running `wrap_lines` across everything. Skip `wrap_lines` for self-laying-out blocks (`NodeKind::Code { .. }`, `NodeKind::Table { .. }`, `NodeKind::ThematicBreak`), wrap prose children with `WordWrap::WrapProse(Some(8), None)` + `sanitize_wrapped_lines`, and join with the existing blank-line rule (`render_blocks`).
   - **`Writer::render_code_node` / `cut_code_lines` seam:** Compute `let pre_wrapped = attrs.layout_ref().is_some_and(|l| !matches!(l.word_wrap, WordWrap::None));` and bypass `cut_code_lines` when `pre_wrapped` is `true`. Ordinary Markdown fences keep `Layout::default().word_wrap == WordWrap::None`, so existing `cut_code_lines` behavior is 100% preserved.

#### `darkmatter` — **Source Projection, Excerpt Engine & Wiring**
1. **`darkmatter/lib/src/user_events/source.rs`:**
   - Extend `ExcerptLine` with `pub highlight: Option<Range<usize>>`.
   - In `excerpt(site, context)`: clamp `site.marked` to each line's byte span `offset .. offset + shown.len()` (excluding trailing `\r`) and store `(span_start - offset)..(span_end - offset)` when non-empty.
2. **`darkmatter/lib/src/markdown/output/code_block.rs`:**
   - Define `EXCERPT_MAX_WIDTH: u32 = 120`, `CodeExcerptHint`, and `CodeExcerptLineHint`.
   - Tokenize each logical line into normalized `ExcerptAtom { text, width, is_space, highlighted, fg }` **after** running `syntect::easy::HighlightLines` across the full unwrapped lines (preserving multi-line grammar state and exact byte-range highlight projection across token boundaries, while expanding 4-col tabs and escaping C0/ESC/DEL/C1 controls).
   - Provide `wrap_excerpt_atoms(&[ExcerptAtom], budget)` and the three renderers:
     - `render_terminal_excerpt_code_block` (styled terminal, dark & light `same` mode)
     - `render_plain_excerpt_code_block` (`NO_COLOR`, `--output plain`, piped non-TTY)
     - `render_html_excerpt_code_block` (`<div class="code-block code-block--excerpt"><pre><code>...<mark class="excerpt-highlight">...</mark>...</code></pre></div>`)
3. **`darkmatter/lib/src/markdown/render_tree/code_renderer.rs`:**
   - Add `pub(crate) const EXCERPT_HINT: &str = "excerpt"` under `CODE_HINTS`.
   - In `TerminalCodeRenderer::render_terminal_code`: intercept `EXCERPT_HINT` **before** the `ColorDepth::None` early return:
     - `ColorDepth::None` → `render_plain_excerpt_code_block(value, &hint, context.width().as_columns())`
     - Styled `ColorDepth` → resolve surface and call `render_terminal_excerpt_code_block(...)`
   - In `TerminalCodeRenderer::render_browser_code`: intercept `EXCERPT_HINT` → `render_html_excerpt_code_block(...)`.
   - In `TerminalCodeRenderer::resolve_browser_surface`: honor `self.code_block_mode` when `self.html_options.is_none()`.
4. **`darkmatter/lib/src/findings/presentation/entry.rs` & `darkmatter/lib/src/user_events/presentation.rs`:**
   - Store `language: Option<String>` and `lines: Vec<ExcerptLine>` on `PlacedExcerpt`. Infer language via `infer_excerpt_language(site)` (`yaml` for frontmatter properties / frontmatter spans unless the file is JSON/TOML; otherwise `LanguageGrammar::from_filename`).
   - `PlacedExcerpt::nodes(&self, portable: bool) -> Vec<RenderNode>` emits `[optional location Paragraph, NodeKind::Code { lang, meta: None, value }]` with `Layout { max_width: 120ch, word_wrap: WrapProse }` and `EXCERPT_HINT`.
   - `LogEntry::frame` extends `body` with `excerpt.nodes(portable)` and attaches `.with_code_renderer(Rc::new(TerminalCodeRenderer::new_with_code_block_mode(CodeBlockMode::Same)))` to `StatusBlock`.
   - `LogEntry::new`, `LogEntry::render`, `LogEntry::plain`, `LogEntry::markdown`, `LogEntry::render_html_fragment`, and `LogEntry::render_tree` keep **100% identical signatures**.

---

## 3. Verified Rendering Behavior & Samples

All outputs below were captured verbatim from running `(cd darkmatter && just test-slice 'test(spike_case)' --no-capture)` (5/5 passed) and `(cd biscuit-terminal && just test-slice 'test(/^components::status_block::/) | test(cut_code)')` (52/52 passed).

*(Note: Location labels still show `:line:col` in these spike samples because Spec Item 6c — stripping human line/column numbers — was intentionally kept out of Spike 1.)*

### Case 1: `darkmatter/README.md` Line 13 (`load_data('hosts.csv')`)

#### Styled Terminal — Dark `same` Mode, Width 80 (ANSI Stripped)
Panel rows verified to have uniform shaded band width (`84` cols due to the 80-char Markdown link on line 12), truecolor dark panel background (`OneHalfDark`), syntax foregrounds, inline bold+underline+rose-crimson span highlight on `load_data('hosts.csv')`, zero `\x1b[7m`, zero `^^^`, zero mid-word slices:

```text
■ Error: Missing File for Transclusion: hosts.csv (transclude/missing-file)
┃ No file exists at hosts.csv, which load_data() reads. Create the file, or
┃ correct the reference.
┃
┃ The call is in load_data('hosts.csv').
┃
┃ README.md:13:293
┃
┃                                                                                     
┃        - List documents with [`::file-links`](./docs/inline/file-links.md),         
┃    using directory context labels and terminal-aware icons                          
┃    - Transform expression collections with [inline                                  
┃    callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks), 
┃    such as `map(people, p => p.name)` and `filter(people, p -> p.active)`           
┃  ▶ - [Load data files](./docs/topics/loading-data.md) (YAML, JSON, JSON             
┃    Lines, CSV, TSV, TOML, JSON5) into an expression, checked against a type         
┃    in the call (`load_data("hosts.csv", "{ name: string, port: number }[]")`)       
┃    or by the schema of the frontmatter property that receives it (`hosts: "{{       
┃    load_data('hosts.csv') }}"`)                                                     
┃        - Write rosters as [list documents](./docs/topics/list-documents.md)         
┃    (`kind: list`): `load_data` returns their rows with template defaults,           
┃    generated IDs, and per-row `$state` checks applied                               
┃    - Render to [multiple output formats](./docs/topics/output-formats.md)           
┃                                                                                     
```

#### Styled Terminal — Dark `same` Mode, Width 140 (ANSI Stripped, Verified Capped at 120 Cols)
Verified `panel_w == 120` (and `120` under `Width::Unlimited` too), uniform across all 13 shaded rows:

```text
■ Error: Missing File for Transclusion: hosts.csv (transclude/missing-file)
┃ No file exists at hosts.csv, which load_data() reads. Create the file, or correct the reference.
┃
┃ The call is in load_data('hosts.csv').
┃
┃ README.md:13:293
┃
┃                                                                                                                         
┃        - List documents with [`::file-links`](./docs/inline/file-links.md), using directory context labels and          
┃    terminal-aware icons                                                                                                 
┃    - Transform expression collections with [inline                                                                      
┃    callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks), such as `map(people, p => p.name)`  
┃    and `filter(people, p -> p.active)`                                                                                  
┃  ▶ - [Load data files](./docs/topics/loading-data.md) (YAML, JSON, JSON Lines, CSV, TSV, TOML, JSON5) into an           
┃    expression, checked against a type in the call (`load_data("hosts.csv", "{ name: string, port: number }[]")`) or by  
┃    the schema of the frontmatter property that receives it (`hosts: "{{ load_data('hosts.csv') }}"`)                    
┃        - Write rosters as [list documents](./docs/topics/list-documents.md) (`kind: list`): `load_data` returns their   
┃    rows with template defaults, generated IDs, and per-row `$state` checks applied                                      
┃    - Render to [multiple output formats](./docs/topics/output-formats.md)                                               
┃                                                                                                                         
```

#### Plain / `NO_COLOR` / Piped Non-TTY — Width 80 & Width 140
Zero ANSI escapes; `^^^^^^^^^^^^^^^^^^^^^^` aligns to the exact 22 columns of `load_data('hosts.csv')` at both widths (and under `Width::Unlimited` capped at 120):

```text
--- Width 80 ---
┃   - Transform expression collections with [inline
┃   callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks),
┃   such as `map(people, p => p.name)` and `filter(people, p -> p.active)`
┃ ▶ - [Load data files](./docs/topics/loading-data.md) (YAML, JSON, JSON Lines,
┃   CSV, TSV, TOML, JSON5) into an expression, checked against a type in the
┃   call (`load_data("hosts.csv", "{ name: string, port: number }[]")`) or by
┃   the schema of the frontmatter property that receives it (`hosts: "{{
┃   load_data('hosts.csv') }}"`)
┃   ^^^^^^^^^^^^^^^^^^^^^^
┃       - Write rosters as [list documents](./docs/topics/list-documents.md)

--- Width 140 (capped at 120) ---
┃ ▶ - [Load data files](./docs/topics/loading-data.md) (YAML, JSON, JSON Lines, CSV, TSV, TOML, JSON5) into an expression,
┃   checked against a type in the call (`load_data("hosts.csv", "{ name: string, port: number }[]")`) or by the schema of
┃   the frontmatter property that receives it (`hosts: "{{ load_data('hosts.csv') }}"`)
┃                                                          ^^^^^^^^^^^^^^^^^^^^^^
```

#### Markdown (`LogEntry::markdown()`)
Clean fenced `markdown` code block, zero ANSI escapes, zero `▶ ` gutters, zero empty `>` spacer lines:

````markdown
■ Error: Missing File for Transclusion: hosts.csv (transclude/missing-file)
> No file exists at `hosts.csv`, which `load_data()` reads. Create the file, or correct the reference.
>
> The call is in `load_data('hosts.csv')`.
>
> [README.md:13:293](/workspace/darkmatter/README.md '{ qp: { line: 13, column: 293 } }')
>
> ```markdown
>     - List documents with [`::file-links`](./docs/inline/file-links.md), using directory context labels and terminal-aware icons
> - Transform expression collections with [inline callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks), such as `map(people, p => p.name)` and `filter(people, p -> p.active)`
> - [Load data files](./docs/topics/loading-data.md) (YAML, JSON, JSON Lines, CSV, TSV, TOML, JSON5) into an expression, checked against a type in the call (`load_data("hosts.csv", "{ name: string, port: number }[]")`) or by the schema of the frontmatter property that receives it (`hosts: "{{ load_data('hosts.csv') }}"`)
>     - Write rosters as [list documents](./docs/topics/list-documents.md) (`kind: list`): `load_data` returns their rows with template defaults, generated IDs, and per-row `$state` checks applied
> - Render to [multiple output formats](./docs/topics/output-formats.md)
> ```
````

#### HTML (`LogEntry::render_html_fragment()`)
Syntax-highlighted `<pre><code class="language-markdown">` with `<mark class="excerpt-highlight">` cleanly wrapping the offending span (excerpt snippet):

```html
<div class="code-block code-block--excerpt">
<pre><code class="language-markdown">...
<span class="excerpt-line excerpt-line--marked"><span class="excerpt-gutter">▶ </span><span style="color: #f4adf4;">-</span><span style="color: #e3eaf2;"> [</span><span style="color: #91d076;">Load data files</span><span style="color: #e3eaf2;">](</span><span style="color: #e6d37a;">./docs/topics/loading-data.md</span><span style="color: #e3eaf2;">) ... (`</span><span style="color: #66cccc;">hosts: "{{ </span><mark class="excerpt-highlight"><span style="color: #66cccc;">load_data('hosts.csv')</span></mark><span style="color: #66cccc;"> }}"</span><span style="color: #e3eaf2;">`)</span></span>
...</code></pre>
</div>
```

### Case 2: Multi-Word Offending Span Wrapped Across Multiple Sub-Lines (Width 54)

Styled terminal verified: inline highlight SGR (`\x1b[1;4;48;2;...m`) opens and closes cleanly on **each** wrapped sub-line without bleeding into the `  ` continuation gutter or right padding. Plain output underlines every wrapped sub-line cleanly:

```text
┃   Context line above.
┃ ▶ Here is a long sentence where the offending
┃                                 ^^^^^^^^^^^^^
┃   expression spans multiple words and wraps across
┃   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
┃   two lines inside the excerpt.
┃   ^^^^^^^^^
┃   Context line below.
```

### Case 3: Multi-Line YAML Frontmatter Excerpt (`plan.md`, Language Inferred as `yaml`)

Plain:
```text
┃   start:
┃     - then:
┃ ▶       - sya: hello
┃           ^^^^^^^^^^
┃   ---
```

Markdown emits a ` ```yaml ` fence; HTML emits `<code class="language-yaml">` with `<mark class="excerpt-highlight">` wrapping **multiple `syntect` tokens** (`sya`, `: `, `hello`) cleanly:
```html
<span class="excerpt-line excerpt-line--marked"><span class="excerpt-gutter">▶ </span><span style="color: #e3eaf2;">      - </span><mark class="excerpt-highlight"><span style="color: #6cb8e6;">sya</span><span style="color: #e3eaf2;">: </span><span style="color: #91d076;">hello</span></mark></span>
```

### Case 4: Tabs (`\t`), Wide Unicode (`日本`), and Control Sequences (`\x1b[31m`)

Both plain and styled outputs escape `\x1b` to `\e` (preventing terminal injection from authored source) and expand `\t` to 4-cell stops; `visible_width` before `TARGET_SPAN` equals `visible_width` before `^` (`17 == 17` cells):

```text
┃   before
┃ ▶     日本\e[31m TARGET_SPAN tail
┃                  ^^^^^^^^^^^
┃   after
```

---

## 4. Gotchas, Edge Cases & Design Decisions Discovered

1. **Avoiding `BlockQuote::wrap_lines` Re-Wrap & `Writer::cut_code_lines` Hard-Clipping:**
   - Styled `NodeKind::BlockQuote` in `biscuit-terminal/lib/src/render_tree/render.rs` previously flattened all child blocks with `self.render_blocks(children)` and passed every line through `wrap_lines`. Wrapping per child and skipping `wrap_lines` on `NodeKind::Code`, `NodeKind::Table`, and `NodeKind::ThematicBreak` (while adding `sanitize_wrapped_lines` on wrapped prose children) isolates code panels completely without changing prose wrapping.
   - `Writer::render_code_node` previously ran `cut_code_lines` unconditionally on styled bounded renders. Checking `attrs.layout_ref().is_some_and(|l| !matches!(l.word_wrap, WordWrap::None))` lets word-wrapped code blocks opt out cleanly using an existing `renderable::layout::Layout` field rather than adding a new `renderable` enum/field.
   - `LogEntry::render` calls `.lines().map(str::trim_end)`, which is safe for shaded code rows because every shaded row terminates with `\x1b[0m` *after* its right-padding spaces, while still trimming bare `"┃ "` spacer lines to `"┃"`.

2. **Exact Inline Span-Highlight Visual Recipe Over `syntect` Colors (Dark & Light `same` Mode):**
   - Resolve `panel_mode = mode_for_background(bg_color)` from the actual theme background (so single-variant dark themes like Dracula/Nord never misclassify contrast).
   - **Span background (`compute_span_highlight_bg`):**
     - Dark panel: warm rose-crimson shift `Color { r: bg.r.saturating_add(64).min(130), g: bg.g.saturating_sub(6), b: bg.b.saturating_sub(4) }` (on `OneHalfDark` `(40, 44, 52)` → `(104, 38, 48)`).
     - Light panel: soft rose highlight `Color { r: bg.r.saturating_add(4).min(255), g: bg.g.saturating_sub(34), b: bg.b.saturating_sub(32) }` (on `OneHalfLight` `(250, 250, 250)` → `(254, 216, 218)`).
   - **Attributes:** `\x1b[1;4;48;2;...m` (bold + underline + span background), closed cleanly with `\x1b[22;24;48;2;{bg}m` immediately after the span and *before* right-padding spaces or line breaks. Never emits `\x1b[7m`.
   - **WCAG Contrast Safeguard (`contrast_safe_span_fg`):** Keep `syntect`'s exact foreground color whenever contrast ratio against `span_bg` is `>= 3.5:1`; if a red/coral token clashes with the warm-red `span_bg`, fall back to `(250, 245, 245)` on dark panels or `(35, 35, 42)` on light panels.
   - **Marker (`▶ `):** Bold severity red `(224, 108, 117)` on dark panels / `(204, 36, 29)` on light panels on the first sub-line of each marked logical line; `  ` on context lines and wrapped continuation sub-lines.

3. **`ExcerptLine` Byte-Range Projection & Legacy `DiagnosticEntry` Point-Caret Fallback:**
   - `excerpt(site, context)` projects `site.marked` clamped to each line's `offset .. offset + shown.len()` (excluding `\r`) into `ExcerptLine::highlight: Option<Range<usize>>`, handling single-line spans, multi-line property spans, and empty lines inside multi-line ranges.
   - `effective_highlight_range` uses `hint.highlight` when valid and non-empty, and falls back to `hint.caret` (expanding to the single UTF-8 char at `caret`, or an empty `len..len` sentinel emitting a 1-cell EOL highlight/`^` when `caret == line.len()`). This lets legacy `DiagnosticEntry` (which holds a `DiagnosticExcerpt` with only a point `caret`) share the exact same renderer during implementation.
   - Note on `CapturedSite::authored_line` / `from_excerpt`: those construct `marked` covering the whole line alongside an optional `caret`. If full implementation wants point-caret rendering when a producer only proved a line+column (not a token span), `CapturedSite` can track a `whole_line_fallback: bool` flag so `ExcerptLine::highlight` stays `None` and delegates to `caret`.

4. **Oversized Unbreakable Token Behavior (`darkmatter/README.md` Line 12 at Width 80):**
   - Line 12's 80-char token `callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks),` exceeds width 80's `content_budget = 74`.
   - Keeping the token intact on its own sub-line (matching Spec Item 4 verbatim) widens `band_width` from `78` to `84` so the shaded rectangle stays uniform (`86` cols with `┃ `). On a physical 80-col terminal emulator, those 6 overflow columns will soft-wrap at column 0; at widths 100+, it fits cleanly. An optional planning refinement is allowing a secondary break after `/` or `#` *only* when a single token exceeds `content_budget`.

5. **Two Minor Observations for the Implementation Plan:**
   - **Item 6b blank `┃` spacer interaction:** `biscuit-terminal/lib/src/render_tree/style.rs` already paints `Layout::padding.top` rows inside `render_border` before emitting `┃`. Setting `padding.top = TargetValue::per_target(terminal=Length::ch(1), browser=Length::Zero)` on `StatusBlock`'s `BlockQuote` when `rectangle_marker == true` emits the blank `┃` spacer row in terminal & plain output *without* inserting an empty `Paragraph` node into `block_children` — guaranteeing zero empty `<p>` or `>` artifacts in HTML and Markdown.
   - **Existing `white-space:nowrap` in `LogEntry` HTML:** Because `LogEntry::new` overwrites `StatusBlock::layout` with `Layout::default()` (`word_wrap: WordWrap::None`), `render_browser_node` emits `white-space:nowrap` on `.status-block` and `.status-block__body`. Setting `word_wrap: WordWrap::WrapProse(Some(8), None)` on `LogEntry::layout` during full implementation ensures HTML prose wraps normally while `<pre><code>` keeps its own formatting.

---

## 5. Prototype Files Touched in Isolated Spike Workspace

The main workspace remained untouched during the spike. Seven files were prototyped and verified in the isolated `share` workspace:

| File | Diff | Purpose |
| --- | --- | --- |
| `biscuit-terminal/lib/src/components/status_block.rs` | `+136 / -5` | Optional `code_renderer` field + `with_code_renderer` builder forwarded to terminal/HTML folds + spike unit test |
| `biscuit-terminal/lib/src/render_tree/render.rs` | `+58 / -20` | Per-child styled `BlockQuote` wrapping (skip `Code`/`Table`/`HR`) + skip `cut_code_lines` when `Layout::word_wrap != WordWrap::None` |
| `darkmatter/lib/src/user_events/source.rs` | `+15 / -2` | Add `ExcerptLine::highlight: Option<Range<usize>>` projected from `CapturedSite::marked` |
| `darkmatter/lib/src/markdown/output/code_block.rs` | `+593 / -0` | `CodeExcerptHint`, atom tokenizer/wrapper, styled terminal + plain/`NO_COLOR` + HTML excerpt renderers |
| `darkmatter/lib/src/markdown/render_tree/code_renderer.rs` | `+47 / -6` | Wire `EXCERPT_HINT` in `render_terminal_code` (including `ColorDepth::None`) & `render_browser_code`; fix browser `code_block_mode` fallback |
| `darkmatter/lib/src/findings/presentation/entry.rs` | `+80 / -36` | `PlacedExcerpt::nodes()` emitting location + canonical `NodeKind::Code` with `Layout(max_width=120ch, word_wrap=WrapProse)` & `EXCERPT_HINT`, plus `infer_excerpt_language` |
| `darkmatter/lib/src/user_events/presentation.rs` | `+362 / -5` | Wire `excerpt.nodes(portable)` and `TerminalCodeRenderer(CodeBlockMode::Same)` in `LogEntry::frame` + 5 end-to-end spike tests |

**Verification commands run in isolated workspace (all green):**
- `(cd biscuit-terminal && just test-slice 'test(/^components::status_block::/) | test(cut_code)')` — 52 passed, 0 failed
- `(cd darkmatter && just test-slice 'test(spike_case)' --no-capture)` — 5 passed, 0 failed
- `cargo check -p claudine --tests` — succeeded with 0 errors
