---
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
kind: fix
name: darkmatter-rendering
created: 2026-12-28
area: darkmatter
status: finalized-spec
clarified: true
clarified-by: antigravity/default
reviewed: true
review-note: the clarification process served as a review
needs-rulings: false
references:
    ./spike-error-excerpt-pipeline.md: Spike 1 architectural proof and empirical verification of the cross-crate error excerpt code-block pipeline (`renderable`, `biscuit-terminal`, `darkmatter`) across styled terminal, plain, Markdown, and HTML targets, including verified rendering samples and discovered edge cases.
implemented: true
implemented-by: claude/opus
review-iterations: 2
ready: true
human-review: false
---

# Darkmatter Rendering

## Overview

Rendering Markdown documents with `md` — including `md doc.md`, `md --help`, and
`md compose README.md | md` — currently exhibits six visual, structural, and
diagnostic defects:

1. Fenced code blocks default to an inverse color scheme instead of matching the
   surrounding theme.
2. Styled terminal pages default to zero page margins instead of providing
   breathing room around the rendered document.
3. Fenced code blocks inside list items sit flush against the following
   paragraph with no trailing blank line.
4. Indented prose paragraphs wrap mid-word and drop wrapped continuation text to
   column 0, losing indentation.
5. `md --help` mixes rendering-specific options into the top-level CLI help.
6. Running `md compose README.md | md` in `darkmatter/` fails on unescaped
   inline interpolation examples and exposes multiple defects in error
   presentation (header styling and spacing, printed line/column numbers,
   dim-gray inline code and literal Markdown links in error prose, and
   mid-word-sliced raw-text source excerpts).

### Specification Status by Area

| Area | Topic | Status |
| --- | --- | --- |
| Item 1 | Default code-block color mode (`same`) | **Confirmed** |
| Item 2 | Default styled terminal page margins (`mx=2, my=1`) | **Confirmed** |
| Item 3 | Code-block internal padding and external vertical spacing | **Confirmed** |
| Item 4 | Prose word-wrapping and indentation preservation | **Confirmed** |
| Item 5 | `md --help` structure and root render option visibility | **Confirmed** |
| Item 6a | Unescaped examples in `darkmatter/README.md` (`md compose README.md \| md`) | **Confirmed** |
| Item 6b | Error entry header styling, spacing, and `StatusBlock` scope | **Confirmed** |
| Item 6c | Error location and line-number "golden rule" | **Confirmed** |
| Item 6d | Error prose rendering and source excerpt formatting | **Confirmed** (architecture proven in [spike-error-excerpt-pipeline.md](./spike-error-excerpt-pipeline.md)) |
| Cross-cutting | Pre-authorizations, backwards compatibility, and verification strategy | **Confirmed** |

---

## Requirements

Each section separates **observed behavior**, **required behavior**,
**acceptance criteria**, and **codebase context / affected surfaces**.

### 1. Default Code-Block Color Mode (Item 1)

#### Observed Behavior

When rendering a Markdown document on a dark terminal, fenced code blocks render
by default with an inverse bright light-gray panel and dark foreground text. The
stark contrast against dark prose looks garish and visually jarring.

#### Requirements

- Change the default code-block color mode from `inverse` to `same` across
  **both Terminal and HTML/browser** output so cross-target parity is preserved.
- Keep `inverse`, `dark`, `light`, and `same` as supported opt-in values via
  `style.page.code.mode`, CLI options, and library APIs.
- Update secondary defaults that currently hardcode `Inverse` to also default to
  `same`, including presentation defaults resolution and
  `md schema about --code-block`.

#### Acceptance Criteria

- [ ] `CodeBlockMode::default()` returns `CodeBlockMode::Same`.
- [ ] Rendering a Markdown document containing a fenced code block with no
      explicit `style.page.code.mode` override uses `same` mode in both
      terminal output (`md doc.md` / `TerminalOptions::default()`) and HTML
      output (`md doc.md --output html` / `HtmlOptions::default()`).
- [ ] Explicitly setting `style.page.code.mode: inverse` (or `dark`, `light`,
      `same`) in frontmatter, CLI setters, or library options continues to
      produce the requested theme mode.
- [ ] `PresentationDefaults::resolve` and `md schema about --code-block` default
      to `same` instead of `inverse`.
- [ ] Documentation and unit/browser/CLI tests reflect `same` as the default
      mode.

#### Codebase Context & Affected Surfaces

- `darkmatter/lib/src/markdown/highlighting/themes.rs`:
  `CodeBlockMode::default()`, which flows to `DarkmatterPage::new`,
  `TerminalOptions::default()`, `HtmlOptions::default()`,
  `TerminalCodeRenderer::new()`, `CodeBlock`, `YamlBlock`, and
  `darkmatter/lib/src/markdown/mod.rs`.
- `darkmatter/lib/src/style/presentation.rs`: hardcoded `Inverse` default in
  `PresentationDefaults::resolve`.
- `darkmatter/cli/src/args/target.rs` and `darkmatter/cli/src/args/wrappers.rs`:
  hardcoded `Inverse` default for `md schema about --code-block` and
  `CodeBlockArg` documentation.
- Documentation to update:
  - `darkmatter/docs/rendering/code-highlighting.md`
  - `darkmatter/docs/rendering/style.md`
  - `darkmatter/docs/topics/layouts-and-style.md`
  - `darkmatter/docs/cli/render.md`
  - Caller skills under `darkmatter/docs/use-skills/` if applicable.
- Unit, browser, and CLI tests asserting `inverse` as the default mode.

---

### 2. Default Page Margins (Item 2)

#### Observed Behavior

Styled terminal output currently starts flush at column 0 with no top, bottom,
left, or right page margin (for example, top-level bullet markers `-` sit
directly against the left edge of the terminal).

#### Requirements

- Default page margins for **styled terminal output** in `darkmatter-cli`
  (`terminal_page`) must be **2 columns left and right, 1 line top and bottom**
  (`mx=2, my=1`).
- Apply these defaults *before* document frontmatter `style.*` and CLI style
  setters, so any explicit override (such as `style.margin=0`, `style.mx=0`,
  `style.my=0`, or `style.ml=4`) continues to take precedence.
- Preserve `0` default margins for:
  - `--output plain`,
  - piped non-TTY output (which falls back to plain output),
  - `--output html`, and
  - library `DarkmatterPage::new`,
  so existing plain-text, HTML, and library contracts remain unchanged.

#### Acceptance Criteria

- [ ] Running `md doc.md` to a styled terminal target without explicit margin
      settings renders with 2 columns of left/right margin and 1 blank line of
      top/bottom margin.
- [ ] Explicit overrides in document frontmatter or CLI `--style` flags
      (`style.margin=0`, `style.mx=0`, `style.my=0`, `style.ml=4`, etc.)
      override the `mx=2, my=1` defaults.
- [ ] `--output plain`, non-TTY piped output falling back to plain,
      `--output html`, and `DarkmatterPage::new` continue to default to `0`
      margins.

#### Codebase Context & Affected Surfaces

- `darkmatter/cli/src/render.rs`: `terminal_page` default margin application
  prior to frontmatter and CLI style overrides.
- CLI rendering tests and style/rendering docs where default margins are
  described.

---

### 3. Code-Block Vertical Spacing & Internal Balance (Item 3)

#### Observed Behavior

In terminal output for a bullet list item containing a fenced code block (for
example, the `text` code block under `- Validate frontmatter against a
schema...` in `darkmatter/README.md`), the shaded code panel renders with a
right-aligned `text` language tab on its top row, 1 shaded top-padding row, the
code lines, and 1 shaded bottom-padding row. However, the continuation
paragraph immediately following the code block (`Spelling hints use the
authored object's available fields. See Schema validation.`) sits on the very
next line with **zero** blank line separating it from the bottom edge of the
shaded code panel, making the panel look visually stuck to the following prose.

#### Requirements

- **Internal vertical padding:** A shaded terminal code block panel must remain
  strictly symmetrical vertically — **1 shaded top-padding row** below the
  language tab row and **1 shaded bottom-padding row** below the last code line.
- **External vertical spacing:** Every fenced code block must have a blank line
  separating its bottom edge from following content, as well as visual
  separation above it. This must hold **inside list items** as well as at the
  document top level.
- **Margin collapsing and boundary hygiene:** Adjacent blocks and container
  boundaries must not accumulate double blank lines above the language tab row,
  between adjacent blocks, or as dangling trailing blank lines at container or
  document boundaries.

#### Acceptance Criteria

- [ ] Inside a shaded terminal code block panel, there is exactly 1 shaded
      padding row above the first code line (below the language tab row) and
      exactly 1 shaded padding row below the last code line.
- [ ] A fenced code block followed by a paragraph (or another block) inside a
      list item has exactly 1 blank line between the bottom of the shaded code
      panel and the following content.
- [ ] A fenced code block at the top level followed by prose or another block
      has exactly 1 blank line separating them, with no double blank lines above
      the language tab row or between adjacent blocks.
- [ ] A fenced code block that is the first or last child of a list item or
      document does not emit extraneous leading or trailing blank lines beyond
      the document's configured page margins.

#### Codebase Context & Affected Surfaces

- `darkmatter/lib/src/markdown/output/code_block.rs`:
  `render_terminal_code_block` (symmetrical internal shaded padding rows).
- `biscuit-terminal/lib/src/render_tree/render.rs`:
  `Writer::render_list_item` currently joins child blocks with a single `\n`,
  which causes a paragraph following a code block inside a list item to sit
  flush against the bottom of the code panel.

---

### 4. Prose Word-Wrapping & Indentation Preservation (Item 4)

#### Observed Behavior

When rendering indented continuation paragraphs inside bullet list items (for
example, the `SimplifiedSchema` paragraphs in `darkmatter/README.md` that
contain multiple styled inline code spans and clickable OSC 8 links), wrapped
lines break mid-word and lose their 2-column list indentation, dropping the
wrapped remainder to column 0:

- `object` at the end of a line breaks mid-word into `s, tuple` starting at
  column 0 on the next line.
- `suc` at the end of a line breaks mid-word into `h as allow-dashes...`
  starting at column 0 on the next line.
- `D` at the end of a line breaks mid-word into `MLS all read the same facts...`
  starting at column 0 on the next line.

#### Requirements

- **Full prose container scope:** Fix prose word-wrapping and indentation
  preservation across **all** prose containers in `biscuit-terminal`:
  - Top-level paragraphs,
  - List items (both first paragraphs and trailing continuation paragraphs, as
    well as aligned list items),
  - Block quotes,
  - Disclosures (wrap `summary_line` cleanly and eliminate body
    double-wrapping), and
  - Tables.
- **Accurate continuation-line width:** Continuation lines inside list items
  must wrap to the exact available width after the list indent (without
  double-subtracting `prefix_width`).
- **ANSI SGR & OSC 8 bleed prevention:** Whenever a styled span (such as inline
  code background/foreground SGR or an OSC 8 hyperlink) wraps across a line
  break, the active escape state must close **before** the line break and reopen
  **after** left indents, block-quote rails, and page margins (including the new
  `mx=2` default page margins), so styling never bleeds into margins, indents,
  or chrome.
- **Multi-word inline code spans:** Allow multi-word inline code spans (such as
  `` `md compose doc.md --deny all` ``) to wrap cleanly at internal spaces,
  closing and reopening their background/foreground styling cleanly across each
  wrapped line without bleeding into margins or indents.
- **Oversized unbreakable tokens & fixed-column boundary:**
  - In flowing prose containers (paragraphs, list items, block quotes,
    disclosures), when a single unbreakable token (such as a long URL, file
    path, or identifier) is wider than the available line width, place it intact
    on its own properly indented line rather than splitting it with a synthetic
    `-` hyphen.
  - **Fixed-column layout boundary (`Table` cells and `TwoColumn`):**
    Fixed-column layout components (`Table` cells and `TwoColumn` in
    `biscuit-terminal`) stay strictly width-bounded so vertical column borders
    always remain aligned; when a single token exceeds a cell's width, break it
    cleanly at the column boundary **without** injecting a synthetic `-` hyphen
    (while keeping normal word-boundary wrapping for all standard tokens).
- **TTY vs. piped `--width auto`:** Preserve Darkmatter's documented width
  contract (`darkmatter/docs/cli/output-and-width.md`): interactive TTY output
  wraps to terminal width (`OUTPUT_COLUMNS`, else TTY width), while piped
  non-TTY output stays unlimited unless `--width` or `OUTPUT_COLUMNS` is
  explicitly provided.

#### Acceptance Criteria

- [ ] Trailing paragraphs after a list item's first child (including paragraphs
      following a fenced code block inside a list item, as in
      `darkmatter/README.md`) and aligned list items wrap cleanly at word
      boundaries and preserve list indentation on every wrapped continuation
      line — no mid-word terminal wraps dropping characters to column 0.
- [ ] Continuation lines in list items use the full available inner width
      without double-subtracting `prefix_width`.
- [ ] Multi-word inline code spans wrap at internal spaces with SGR
      background/foreground closed before `\n` and reopened after the indent,
      quote rail, or page margin; no background color or OSC 8 link bleeds into
      indents, quote rails, or `mx=2` margins.
- [ ] In flowing prose containers, a single token wider than the available line
      width renders intact on its own indented line with no synthetic `-` hyphen
      inserted; in fixed-column `Table` cells and `TwoColumn` layouts, vertical
      column borders remain aligned within their bounded cell widths and
      oversized tokens break cleanly without injecting a synthetic `-` hyphen.
- [ ] Block quotes, disclosures (`summary_line` wrapped, body wrapped once rather
      than double-wrapped), and table cells wrap cleanly without breaking words
      or losing alignment.
- [ ] Interactive TTY output wraps to `OUTPUT_COLUMNS` or TTY width; piped
      non-TTY output remains unwrapped unless `--width` or `OUTPUT_COLUMNS` is
      explicitly set.

#### Codebase Context & Affected Surfaces

- **Verified root cause:** Escape-width measurement in `biscuit-terminal`
  (`visible_width` and `escape_sequence_end` in
  `biscuit-terminal/lib/src/utils/block_constraint.rs`) already ignores CSI and
  OSC 8 escape sequences. The mid-word column-0 wrap occurs because
  `Writer::render_list_item` in `biscuit-terminal/lib/src/render_tree/render.rs`
  skips wrapping entirely for trailing paragraphs once `prefix_used == true`
  (and for aligned `text_layout` list items), leaving raw overlong lines for the
  terminal emulator to hard-wrap at column 0.
- `biscuit-terminal/lib/src/render_tree/render.rs`:
  - `Writer::render_list_item`: wrap trailing paragraphs and aligned list items.
  - `render_list_text`: fix double-subtraction of `prefix_width` on continuation
    lines and ensure `sanitize_wrapped_lines` runs before indent/margin
    prefixing.
  - `wrap_prose`, `BlockQuote`, `render_disclosure` (wrap `summary_line` and
    remove body double-wrapping), and table cell wrapping: run
    `sanitize_wrapped_lines` prior to prefixing indents/rails/margins.
- `biscuit-terminal/lib/src/utils/block_constraint.rs`:
  - `wrap_lines`: stop inserting synthetic `-` hyphens (`head.push('-')`) when a
    single unbreakable token exceeds available width in flowing prose; emit it
    intact on its own line while preserving bounded-width support for
    fixed-column `Table` cells and `TwoColumn` layouts.
- `darkmatter/docs/cli/output-and-width.md`: reference contract for `--width
  auto` on TTY vs. piped non-TTY output.

---

### 5. `md --help` Structure & Root Render Option Visibility (Item 5)

#### Observed Behavior

Running `md --help` currently prints subcommands, then mixes in a `Render:`
section documenting `--style <FILE>` alongside root options, and then lists
shared/global controls. The root `long_about` intro also includes a redundant
`"Use \`md --help\` to see all available options."` sentence, and the
`` `md [ARGS] [OPTIONS]` is `md render [ARGS] [OPTIONS]` `` shortcut note sits
immediately below `Usage:` rather than at the bottom.

#### Requirements

- **Hide `--style <FILE>` and remove `Render:` from root help:** Hide
  `--style <FILE>` from `md --help` and `md -h` alongside the other 8 flattened
  `RenderOptions` flags on `Cli`, and remove the `Render:` section
  (`RENDER_HEADING`) from root help.
- **Preserve bare render shorthand behavior:** Bare `md <file> [render options]`
  — including `md doc.md --style <FILE>` — must continue to work unchanged; only
  visibility in root help changes.
- **Clean up root CLI intro (`long_about`):** Ensure `md --help` describes the
  overall Darkmatter CLI (consistent with `about = "Darkmatter CLI"`) and
  removes the redundant `"Use \`md --help\` to see all available options."`
  sentence.
- **Move rendering shortcut note to footer:** Move the one-line note
  `` `md [ARGS] [OPTIONS]` is `md render [ARGS] [OPTIONS]`; see `md render --help`. ``
  in `ROOT_HELP_TEMPLATE` from directly under `Usage:` down to the **footer**
  (after `Commands:`, `Options:`, and `Shared controls:`).
- **Consistent `-h`, `--help`, and bare-TTY help:** Apply the updated structure
  and footer consistently to `md --help`, `md -h`, and bare `md` invoked with no
  input on a TTY.

#### Acceptance Criteria

- [ ] Neither `md --help` nor `md -h` (nor bare `md` on a TTY) contains a
      `Render:` heading or lists `--style` or any other `RenderOptions` flag.
- [ ] `md --help` describes the overall Darkmatter CLI and omits the redundant
      `"Use \`md --help\` to see all available options."` sentence.
- [ ] The one-line shortcut note
      `` `md [ARGS] [OPTIONS]` is `md render [ARGS] [OPTIONS]`; see `md render --help`. ``
      appears in the footer after `Commands:`, `Options:`, and
      `Shared controls:` in `md --help`, `md -h`, and bare no-input TTY help.
- [ ] `md render --help` continues to document `--style <FILE>` and every other
      render option.
- [ ] Bare `md doc.md --style <FILE>` (and all other bare render flags)
      continues to parse and execute identically.
- [ ] `darkmatter/docs/cli/index.md` matches the generated `md --help` output
      and removes stale prose describing `--style` in root help.

#### Codebase Context & Affected Surfaces

- `darkmatter/cli/src/args/cli.rs`: `Cli` `long_about`, `ROOT_HELP_TEMPLATE`,
  `RENDER_HEADING`, and hiding `--style` on root `Cli`.
- Tests to update:
  - `darkmatter/cli/src/args/render/tests.rs`
    (`render_help_lists_every_render_option_and_root_help_does_not`)
  - `darkmatter/cli/tests/l1/help.rs`
    (`root_help_points_at_render_help_for_render_options`)
  - `darkmatter/cli/tests/level2/level2_render_no_input.rs`
  - `darkmatter/cli/tests/l1/docs_style_examples.rs`
    (`index_doc_help_sample_matches_generated_help`)
- Documentation to update:
  - `darkmatter/docs/cli/index.md` (prose referencing `--style` and verbatim
    `md --help` block).

---

### 6. Unescaped Examples in `darkmatter/README.md` (Item 6a)

#### Observed Behavior

Running `md compose README.md | md` inside `darkmatter/` fails with a fatal
`transclude/missing-file` error for `hosts.csv` and triggers silent erasure
warnings on two additional unescaped inline interpolation examples in
`darkmatter/README.md`:

- Line 13: `` (`hosts: "{{ load_data('hosts.csv') }}"`) `` — causes fatal
  `transclude/missing-file`.
- Line 20: `` `template ls {{ string }}/build` `` — triggers
  `interpolate/undefined-untyped` warning and silently erases `{{ string }}`.
- Line 51: `` `::file "{{ focus }}" when="focus && file_exists(focus)"` `` —
  triggers `interpolate/undefined-untyped` warning and silently erases
  `{{ focus }}`.

*(Note: Plain `md README.md` / `md render` does not run composition and already
exits 0; only `md compose README.md` runs the composition pipeline.)*

#### Requirements

- Fix `darkmatter/README.md` as a **documentation-only change** by reformatting
  the three unescaped inline `{{ ... }}` examples (lines 13, 20, and 51) into
  fenced code blocks (which `md compose` leaves verbatim by default) or
  non-interpolated phrasing.
- Ensure `darkmatter/README.md` both renders cleanly as raw Markdown on GitHub
  (no literal `{{{ ... }}}` triple braces) **and** composes with zero errors and
  zero warnings via `md compose README.md | md`.
- Do **not** alter Darkmatter's inline-backtick interpolation semantics
  (`ScanMode::MarkdownAware`) and do **not** introduce a new frontmatter
  `interpolate: false` key in this fix.
- Alongside Item 6c below, update line 32 of `darkmatter/README.md` (which
  currently says `"as a line and column in the complete file"`) and the schema
  validation example block immediately beneath it so `darkmatter/README.md`
  stays consistent with the line-number golden rule.

#### Acceptance Criteria

- [ ] Running `md compose darkmatter/README.md --deny all` (and
      `md compose README.md | md` inside `darkmatter/`) succeeds with exit code
      `0`, zero errors, and zero warnings.
- [ ] All three examples (formerly on lines 13, 20, and 51) remain clear,
      accurate, and readable when `darkmatter/README.md` is viewed raw on GitHub
      (no triple-brace escape artifacts).
- [ ] Line 32 and its schema validation example block in `darkmatter/README.md`
      no longer advertise human-readable line/column numbers.
- [ ] No changes are made to `ScanMode::MarkdownAware` or frontmatter schema
      keys.

#### Codebase Context & Affected Surfaces

- `darkmatter/README.md` (lines 13, 20, 32 + schema example block, and 51).

---

### 7. Error Entry Header Styling, Spacing & Shared `StatusBlock` Scope (Item 6b)

#### Observed Behavior

In `md compose README.md | md`, the error entry currently starts immediately
with no leading blank line, renders `■ Error: Missing File for Transclusion:
hosts.csv (transclude/missing-file)` in uniform normal weight (not bold, and
`(transclude/missing-file)` is not italicized), and prints the first body line
immediately below with no blank `┃` separator line.

#### Requirements

- **Uniform header typography across all severities:** Apply the updated header
  styling uniformly to `Error`, `Warning`, `Info`, and `Debug` entries in
  Darkmatter (`md` and `claudine`):
  - Severity label and title (e.g., `Error: Missing File for Transclusion:
    hosts.csv`) rendered in **bold** (`RenderNode::strong`).
  - Error/event code including its parentheses (e.g.,
    `(transclude/missing-file)`) rendered in **normal weight + italic**
    (`RenderNode::emphasis`), outside the bold span.
  - Optional `--timestamps` suffix rendered in normal weight (or dim), outside
    the bold span.
  - If a long header wraps across multiple terminal lines, preserve `strong` vs.
    `emphasis` spans cleanly across the wrap without style bleed.
- **Blank `┃` spacer row after header:** Emit a blank left-bar (`┃`) spacer row
  immediately below the header line before the body prose in **terminal** and
  **`--output plain`** outputs. For **`--output markdown`** and **`--output
  html`**, express header bold/italic semantically without injecting empty
  spacer `<p>` or empty `>` lines.
- **Leading and inter-entry vertical spacing:**
  - Always emit **1 blank line before** the first error/warning/info/debug entry
    — both for standalone entries on stderr and after a grouped report's subject
    heading (such as `doc.md` or Claudine's task heading).
  - Collapse vertical spacing between consecutive entries in multi-entry reports
    so there is **exactly 1 blank line** (never 2) between entries.
- **Shared `StatusBlock` ownership & legacy isolation:** Implement the header
  spacer row on `StatusBlock::with_rectangle_marker` (used exclusively by
  Darkmatter's `LogEntry` and `DiagnosticEntry`, covering `md` and `claudine`),
  leaving legacy `⤫` `BlockError` callers untouched.

#### Acceptance Criteria

- [ ] Terminal output for `Error`, `Warning`, `Info`, and `Debug` entries
      renders 1 blank line before the entry, a bold severity+title, a
      normal-weight italic `(type/subtype)` code, an optional non-bold
      timestamp suffix, and a blank `┃` spacer row before the first body line.
- [ ] Wrapping a long header preserves bold on the title and normal-weight
      italic on `(type/subtype)` across lines without style bleed.
- [ ] `--output plain` includes the blank spacer row after the header;
      `--output markdown` and `--output html` render bold title + italic code
      semantically without spurious empty `<p>` or `>` spacer lines.
- [ ] In multi-entry reports (both under a subject heading like `doc.md` or a
      Claudine task heading and between consecutive entries), there is exactly 1
      blank line before the first entry and exactly 1 blank line between
      adjacent entries (never 2).
- [ ] Legacy `⤫` `BlockError` callers outside `StatusBlock::with_rectangle_marker`
      are unaffected.

#### Codebase Context & Affected Surfaces

- `biscuit-terminal/lib/src/components/status_block.rs` and
  `biscuit-terminal/lib/src/render_tree/style.rs`:
  - **Spike-verified spacer mechanism:** Set
    `Layout::padding.top = TargetValue::per_target(terminal=Length::ch(1), browser=Length::Zero)`
    on `StatusBlock`'s `BlockQuote` when `rectangle_marker == true`. Because
    `style.rs` paints `Layout::padding.top` rows inside `render_border` before
    emitting `┃`, this produces the blank `┃` spacer row in Terminal and Plain
    outputs without adding an empty `Paragraph` child and without emitting
    spurious `<p>` or `>` artifacts in HTML or Markdown (see
    [spike-error-excerpt-pipeline.md](./spike-error-excerpt-pipeline.md)).
  - Legacy `⤫` `BlockError` callers remain untouched.
- `darkmatter/lib/src/user_events/presentation.rs`: `LogEntry::frame` header
  nodes (`RenderNode::strong`, `RenderNode::emphasis`, timestamp suffix).
- `darkmatter/lib/src/findings/presentation/entry.rs`: `DiagnosticEntry` header
  formatting.
- `darkmatter/cli/src/output/mod.rs` and `darkmatter/lib/src/findings/report.rs`:
  leading blank line and collapsed single-blank-line spacing between entries.

---

### 8. Error Location & Line-Number "Golden Rule" (Item 6c)

#### Observed Behavior

Human-readable error output currently prints line and column coordinates in
multiple places:

- `md compose README.md | md` prints `README.md:13:290` above the excerpt.
- `md schema validate` prints `(at line 5, column 9)` in human-readable
  validation messages.
- Reference listings, related rows, inclusion trails, data locations, portable
  Markdown/HTML links, and excerpt gutters can also expose raw line numbers or
  `line`/`column` query parameters.

Because Darkmatter documents routinely combine frontmatter, transclusions, and
generated content, raw line and column numbers in human-facing CLI errors are
misleading and violate Darkmatter's error-design golden rule.

#### Requirements

- **Never print line or column numbers** in human-readable error output across
  `md` and `claudine`:
  - No `file:line:col` or `file:line` suffixes (for example, no
    `README.md:13:290` and no `:line` / `:line:col` in related rows, reference
    listings, inclusion trails, or data locations).
  - No numbered excerpt gutter (for example, no `4 │`).
  - No `(at line 5, column 9)` text in `md schema validate`.
- **Visible location & link format:** Show **only the file path** (for example,
  `README.md`) as the visible location, rendered as a clickable OSC 8 terminal
  hyperlink (`file://...`) pointing to **the file itself**, with **no line or
  column query/fragment parameters** in the URI (OSC 8 file links do not support
  line numbers). Strip `line`/`column` query parameters and `:line:col` labels
  from reference listings, trail steps, and portable Markdown/HTML links as
  well, while **preserving `#heading` / section anchors**.
- **Primary localization cue:** Humans locate the error in the file using the
  rendered **code block excerpt**, not a line number.
- **Structured and editor outputs unchanged:** Machine-readable outputs
  (`--output json`, `--output yaml`, `--output toml`), lifecycle
  `err.location`, and `dmls` editor diagnostics must continue to carry full
  structured `line` and `column` data.
- **README consistency:** Update the sentence immediately above the schema
  validation example block in `darkmatter/README.md` (line 32, currently saying
  `"as a line and column in the complete file"`) as well as the example block
  itself so the README does not contradict this rule.

#### Acceptance Criteria

- [ ] Human-readable error output from `md` (including `md compose`, `md render`,
      and `md schema validate`) and `claudine` contains no `file:line`,
      `file:line:col`, numbered excerpt gutters (`N │`), or `(at line N, column M)`
      strings.
- [ ] Visible file locations render as the file path only (e.g., `README.md`),
      wrapped in an OSC 8 `file://...` hyperlink targeting the file path with no
      line or column query/fragment parameters.
- [ ] Reference listings, inclusion trail steps, and portable Markdown/HTML
      error links omit `:line:col` labels and `line`/`column` query parameters
      while preserving `#heading` / section anchors.
- [ ] `--output json`, `--output yaml`, `--output toml`, lifecycle
      `err.location`, and `dmls` diagnostics still populate accurate `line` and
      `column` fields.
- [ ] Error documentation, `darkmatter/README.md` (including line 32 and the
      schema validation example block), and snapshots are updated to reflect
      file-only human locations.

#### Codebase Context & Affected Surfaces

- `darkmatter/lib/src/findings/presentation/entry.rs`: `DiagnosticEntry`,
  `PlacedExcerpt`, and portable Markdown/HTML link rendering.
- `darkmatter/lib/src/findings/presentation/reference.rs`: `location_node` and
  `trail_step_text` (strip `:line:col` labels and `line`/`column` query params
  while keeping `#heading` anchors).
- `darkmatter/cli/src/commands/schema/validate.rs`: `(at line ..., column ...)`
  formatting in `md schema validate`.
- `biscuit-terminal` hyperlink rendering (if needed to omit `line`/`column`
  query parameters on OSC 8 file links).
- Downstream `claudine` diagnostic snapshots.
- Documentation to update:
  - `darkmatter/docs/errors/README.md`
  - `darkmatter/docs/errors/message-standard.md`
  - `darkmatter/docs/errors/user-events.md`
  - `darkmatter/README.md` (line 32 `"as a line and column in the complete
    file"` phrasing and schema validation example block).

---

### 9. Error Prose & Source Excerpt Formatting (Item 6d)

#### Observed Behavior

In the terminal output of `md compose README.md | md` in `darkmatter/`:

- Inline code spans in error prose (`hosts.csv`, `load_data()`,
  `load_data('hosts.csv')`) render as dim gray text instead of styled inline
  code pills.
- Markdown links in error prose are not rendered as clickable OSC 8 terminal
  hyperlinks.
- The source excerpt renders as raw, unhighlighted text lines:
  - Context lines show literal Markdown markup (such as
    `` [`::file-links`](./docs/inline/file-links.md) `` and
    `` `map(people, p => p.name)` ``) with no syntax highlighting.
  - Long context lines are hard-truncated mid-word with a trailing ellipsis
    (`filter(pe…`, `` per-row `$state… ``).
  - The offending line is horizontally sliced mid-word from the left
    (`` ▶ …ema of the frontmatter property that receives it (`hosts: "{{ load_data('hosts.csv') }}"`) ``)
    with a `^` column caret on a line beneath it.

#### Requirements

- **Error prose styling:**
  - Style inline code spans in error prose (e.g., `` `hosts.csv` ``,
    `` `load_data()` ``) using the **same mode-aware subtle tinted background
    pill** used in normal rendered Darkmatter documents (**not** literal ANSI
    reverse video `\x1b[7m`), wired as a mode-aware default in `StatusBlock` /
    `TerminalRenderContext` so both `md` and `claudine` inherit it and
    `NO_COLOR` / `--output plain` are respected.
  - Render Markdown links in error prose as clickable OSC 8 terminal hyperlinks.
  - Set `word_wrap: WordWrap::WrapProse(Some(8), None)` on `LogEntry::layout` so
    HTML error prose wraps normally instead of inheriting `white-space:nowrap`.
- **Source excerpt code blocks:**
  - Always render source excerpts as **real syntax-highlighted code blocks**
    matching the inferred source language (for example, `yaml` for frontmatter
    properties/spans unless JSON/TOML, otherwise derived from the filename such
    as `markdown`), with **no line numbers** and **no redundant language tab
    row** below the filename.
  - Run `syntect` syntax highlighting across the full unwrapped lines **before**
    word-wrapping so multi-line grammar state and exact byte-range highlight
    spans remain intact across token boundaries. Expand tabs to 4-column stops
    and escape control characters (`\x1b` → `\e`, C0/DEL/C1) to prevent terminal
    injection.
  - **Word-wrap** excerpt lines on word boundaries (replacing horizontal
    mid-word slicing in `PreparedExcerpt::window`), capped at a **maximum width
    of 120 characters** (or the available inner `StatusBlock` width when
    narrower than 120 columns).
  - Prefix the first sub-line of each offending logical line with `▶ ` and use a
    matching 2-column blank gutter (`  `) on non-offending lines and wrapped
    continuation sub-lines so code text aligns cleanly.
  - **Highlight the offending token/span inline** on styled terminal output
    using a warm rose-crimson background on dark panels / soft-rose background
    on light panels with bold + underline (never `\x1b[7m`), preserving
    `syntect` foreground colors whenever WCAG contrast against the span
    background is `>= 3.5:1` and falling back to high-contrast foregrounds when
    a token clashes. Close and reopen span styling cleanly across wrapped
    sub-lines so styling never bleeds into continuation gutters or padding.
  - Prevent styled `BlockQuote` wrapping and `Writer::cut_code_lines` from
    re-wrapping or hard-cutting pre-wrapped, syntax-highlighted excerpt rows
    mid-word.
- **Graceful non-color, plain, Markdown, and HTML projections:**
  - When color is disabled (`NO_COLOR`, `--output plain`, or piped non-TTY),
    mark the offending line with `▶ ` and underline the offending span with
    plain `^^^` directly beneath every wrapped sub-line where the span appears
    (preserving exact display-width alignment across tabs, wide Unicode, and
    escaped controls).
  - In `--output markdown`, project the excerpt as a clean fenced code block
    with the inferred language tag, raw source lines, no `▶ ` gutter, and no
    ANSI escapes.
  - In `--output html`, project the excerpt as
    `<div class="code-block code-block--excerpt"><pre><code class="language-...">`
    with `syntect` `<span style="color: ...">` runs cleanly nested inside
    semantic `<mark class="excerpt-highlight">` tags (no overlapping tags), and
    forward `code_block_mode` in `TerminalCodeRenderer::resolve_browser_surface`
    when `html_options` is `None`.
- **Oversized single tokens in narrow error excerpts:** Normal words in excerpt
  code blocks always wrap strictly at spaces. When a single unbreakable token
  (such as the 80-character Markdown link
  `callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks),`
  on `darkmatter/README.md` line 12 at an 80-column terminal width) exceeds the
  excerpt's inner width budget (`content_budget`), allow a secondary break after
  `/` or `#` — and fall back to a clean hard break without injecting a synthetic
  `-` only if a single path segment still exceeds `content_budget` — so the
  shaded code panel stays strictly rectangular and within
  `min(120, inner_status_block_width)` even on narrow 80-column terminals.

#### Acceptance Criteria

- [ ] Inline code spans in terminal error prose render with the mode-aware
      subtle tinted background pill (never dim-gray fallback and never literal
      `\x1b[7m` reverse video), respecting `NO_COLOR` and `--output plain` in
      both `md` and `claudine`.
- [ ] Markdown links in terminal error prose render as clickable OSC 8 links.
- [ ] Source excerpts in styled terminal error output render as
      syntax-highlighted code blocks with no line numbers, no redundant language
      tab row below the filename, symmetrical 1-row top/bottom shaded padding,
      and uniform rectangular band width.
- [ ] Source excerpt lines wrap cleanly on word boundaries within
      `min(120, inner_status_block_width)` columns with no mid-word slices
      (`…ema`, `filter(pe…`, etc.) and no hard mid-word truncation by
      `BlockQuote` wrapping or `Writer::cut_code_lines`; an oversized single
      token wider than `content_budget` breaks after `/` or `#` (or cleanly
      without a synthetic `-` if a single segment still exceeds the budget) so
      the shaded panel stays strictly within width on 80-column terminals.
- [ ] On styled terminal output, the offending line starts with `▶ `, other
      lines and wrapped continuation lines align with a `  ` gutter, and the
      offending span is highlighted inline (preserving `>= 3.5:1` WCAG
      foreground contrast, zero `\x1b[7m`, zero `^` caret line underneath),
      including when the offending span wraps across multiple sub-lines.
- [ ] Under `NO_COLOR`, `--output plain`, or piped non-TTY, the offending line
      is marked with `▶ ` and the offending span is underlined with `^^^`
      beneath every corresponding wrapped sub-line, aligned accurately across
      tabs, wide Unicode, and escaped control sequences.
- [ ] `--output markdown` emits a clean fenced code block with inferred language
      tag and no `▶ ` gutter or ANSI escapes; `--output html` emits
      `<pre><code class="language-...">` with `<mark class="excerpt-highlight">`
      cleanly nested around `syntect` spans, and HTML error prose wraps normally
      without `white-space:nowrap`.
- [ ] `renderable` requires zero changes, `biscuit-terminal` adds zero
      `syntect`/`darkmatter` dependencies, and `LogEntry` / `StatusBlock` /
      `claudine` public signatures remain backwards-compatible.

#### Codebase Context & Affected Surfaces

Architecture empirically proven end-to-end in
[spike-error-excerpt-pipeline.md](./spike-error-excerpt-pipeline.md):

- **`renderable` (zero changes needed):** Uses existing `NodeKind::Code`,
  `CodeRenderer`, `Layout { max_width: 120ch, word_wrap: WrapProse }`,
  `Width::capped_at(120)`, `render_markdown_node` (for clean raw fenced Markdown
  code blocks), and `NodeAttrs` hint `darkmatter.code.excerpt`.
- **`biscuit-terminal` (2 surgical changes, zero new dependencies):**
  - `biscuit-terminal/lib/src/components/status_block.rs`: add
    `code_renderer: Option<Rc<dyn CodeRenderer>>` and additive builder
    `StatusBlock::with_code_renderer(Rc<dyn CodeRenderer>)` forwarded into
    `TerminalRenderOptions` and `BrowserRenderOptions`; wire mode-aware default
    `inline_code_background` pill (matching Darkmatter docs, never `\x1b[7m`)
    and OSC 8 link rendering in `StatusBlock` / `TerminalRenderContext`.
  - `biscuit-terminal/lib/src/render_tree/render.rs`: wrap styled
    `NodeKind::BlockQuote` children per block, skipping `wrap_lines` on
    `NodeKind::Code`, `NodeKind::Table`, and `NodeKind::ThematicBreak`; bypass
    `Writer::cut_code_lines` in `Writer::render_code_node` when
    `Layout::word_wrap != WordWrap::None`.
- **`darkmatter` (source projection, excerpt engine & wiring):**
  - `darkmatter/lib/src/user_events/source.rs`: extend `ExcerptLine` with
    `highlight: Option<Range<usize>>` projected from `CapturedSite::marked`
    (with point-`caret` fallback for legacy `DiagnosticEntry`).
  - `darkmatter/lib/src/markdown/output/code_block.rs`: `EXCERPT_MAX_WIDTH`,
    `CodeExcerptHint`, `CodeExcerptLineHint`, `ExcerptAtom` tokenizer/wrapper,
    WCAG `>= 3.5:1` contrast-safe rose-crimson / soft-rose span highlighting,
    and the Terminal, Plain (`^^^`), and HTML (`<mark class="excerpt-highlight">`)
    excerpt renderers.
  - `darkmatter/lib/src/markdown/render_tree/code_renderer.rs`: intercept
    `EXCERPT_HINT` in `TerminalCodeRenderer::render_terminal_code` (before the
    `ColorDepth::None` early return) and `render_browser_code`; forward
    `self.code_block_mode` in `TerminalCodeRenderer::resolve_browser_surface`
    when `self.html_options.is_none()`.
  - `darkmatter/lib/src/findings/presentation/entry.rs`: `PlacedExcerpt::nodes()`
    emitting location + canonical `NodeKind::Code` with
    `Layout { max_width: 120ch, word_wrap: WrapProse }` and `EXCERPT_HINT`, plus
    `infer_excerpt_language`.
  - `darkmatter/lib/src/user_events/presentation.rs`: attach
    `TerminalCodeRenderer::new_with_code_block_mode(CodeBlockMode::Same)` and
    `excerpt.nodes(portable)` in `LogEntry::frame`, and set
    `word_wrap: WordWrap::WrapProse(Some(8), None)` on `LogEntry::layout`.

---

## Pre-Authorizations, Backwards Compatibility & Verification Strategy

### Explicit Pre-Authorizations

The author has explicitly pre-authorized the following cross-cutting work within
this fix:

1. **Cross-package code edits:** Modifying shared `biscuit-terminal` sources
   (`biscuit-terminal/lib/src/render_tree/render.rs`,
   `biscuit-terminal/lib/src/utils/block_constraint.rs`,
   `biscuit-terminal/lib/src/components/status_block.rs`) in addition to
   `darkmatter` and `darkmatter-cli`. (`renderable` requires zero changes, as
   proven in [spike-error-excerpt-pipeline.md](./spike-error-excerpt-pipeline.md).)
2. **Intentional test and snapshot updates:** Updating existing `insta`
   snapshots and assertions across `biscuit-terminal`, `darkmatter`,
   `darkmatter-cli`, and downstream `claudine` wherever output changes
   intentionally under this specification.
3. **Canonical documentation and caller skills:** Updating all affected
   documentation under `darkmatter/docs/` (`rendering/code-highlighting.md`,
   `rendering/style.md`, `topics/layouts-and-style.md`, `cli/index.md`,
   `cli/render.md`, `errors/README.md`, `errors/message-standard.md`,
   `errors/user-events.md`), `darkmatter/README.md` (including removing the
   `"as a line and column in the complete file"` phrasing on line 32 above the
   schema validation example block), and caller skills under
   `darkmatter/docs/use-skills/`, followed by `just publish-skills`.

### Backwards-Compatibility Guarantees

- Bare `md <file> [render options]` (including `--style <FILE>`) remains fully
  functional; only root help visibility changes.
- Structured/machine outputs (`--output json`, `--output yaml`, `--output
  toml`), lifecycle `err.location`, and `dmls` editor diagnostics keep full
  structured `line` and `column` data.
- `--output plain`, piped non-TTY plain fallback, `--output html`, and library
  `DarkmatterPage::new` remain at `0` default page margins.
- Piped `--width auto` stays unlimited unless `--width` or `OUTPUT_COLUMNS` is
  explicitly provided.
- Legacy `⤫` `StatusBlock` (`BlockError`) callers outside
  `StatusBlock::with_rectangle_marker` remain unchanged.
- `LogEntry`, `StatusBlock`, and downstream `claudine` compile and preserve
  existing public API signatures without adding `syntect` or `darkmatter`
  dependencies to `biscuit-terminal`.

### Definition of Done & Verification Plan

- [ ] `just test` and `just lint` pass in `biscuit-terminal`, `darkmatter`, and
      `claudine`.
- [ ] `md compose darkmatter/README.md --deny all` exits `0` with zero errors
      and zero warnings, and `md compose darkmatter/README.md | md` completes
      cleanly.
- [ ] Targeted L1 regression tests cover all six problem areas across styled
      terminal, `--output plain` / `NO_COLOR`, `--output html`, `--output
      markdown`, and `--output json`, explicitly verifying:
      - JSON, lifecycle `err.location`, and `dmls` retain structured `line` and
        `column` fields;
      - Piped `--width auto` stays unlimited;
      - `DarkmatterPage::new` stays zero-margin by default;
      - Legacy `⤫` `StatusBlock` callers are unchanged;
      - `md --help` / `md -h` omit `Render:` and `--style` while bare
        `md doc.md --style <FILE>` still works.
- [ ] All modified documentation and caller skills pass doc-parity tests (such
      as `index_doc_help_sample_matches_generated_help`) and
      `just publish-skills` completes cleanly.