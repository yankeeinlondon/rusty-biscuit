# Status

A status indicator with themed icons for terminal rendering. Reports the state of a validation or action item using one of three visual themes (Circular, Rounded, Timeline) with Tailwind-based colorization and light/dark mode support. Unlike `Todo`, Status uses plain Unicode icons rather than GFM-compatible square brackets.

## Programmatic Use

```rust
use biscuit_terminal::prelude::*;
use biscuit_terminal::components::status::{Status, StatusState, StatusTheme};

// Create a new status (defaults to NotStarted, Circular theme)
let status = Status::new("Review pull request #42");

// Set state and theme
let status = Status::new("Deploy to production")
    .state(StatusState::Success)
    .theme(StatusTheme::Timeline);

// Create with Prose-formatted description
let status = Status::from_prose("this is a <b>test</b>")
    .state(StatusState::Success);

// Disable icon colorization
let status = Status::new("Plain check")
    .state(StatusState::Success)
    .no_color_icons();

// Render
let term = Terminal::default();
let output = status.display(&term);
```

### State Rendering

| State      | Fallback | Color        |
|------------|----------|--------------|
| NotStarted | ◻        | gray-500     |
| Active     | ◽        | gray-600/400 |
| Success    | ✓        | green-500    |
| Failure    | ⤫        | red-500      |
| Warning    | ⚠        | orange-500   |
| Info       | ℹ        | blue-500     |

Colors with `/` notation (e.g., `gray-600/400`) indicate a light-mode variant: `gray-600` in dark mode, `gray-400` in light mode.

### Themes

| Theme    | Description |
|----------|-------------|
| Circular | Circle-shaped Nerd Font icons (default) |
| Rounded  | Rounded-square shaped Nerd Font icons |
| Timeline | Vertical-bar icons for stacked timeline display |

Each theme provides a distinct set of Nerd Font icons. All themes share the same Unicode fallback characters for non-Nerd Font terminals.

### StatusState Enum

```rust
use biscuit_terminal::components::status::StatusState;

let states = vec![
    StatusState::NotStarted,
    StatusState::Active,
    StatusState::Success,
    StatusState::Failure,
    StatusState::Warning,
    StatusState::Info,
];
```

### Key API

| Method | Description |
|--------|-------------|
| `Status::new(text)` | Create with plain description |
| `Status::from_prose(text)` | Create with Prose-formatted description (an `InlineProse`; in the default soft mode a single newline joins with a space) |
| `.with_line_breaks(LineBreaks::Hard)` | Each newline in a prose description starts a new row, as written (`"failed\nhint: quote it"` renders the `hint:` row under the status line, with no added indent); each row wraps on its own |
| `.state(StatusState)` | Set the status state |
| `.theme(StatusTheme)` | Set the visual theme |
| `.no_color_icons()` | Disable icon colorization |

## Status Blocks

`StatusBlock` frames a severity header above a body that sits beside a thick
left bar in the severity color. Use it for an error, warning, or notice that
needs more than one line.

```rust
use biscuit_terminal::components::status::StatusState;
use biscuit_terminal::components::status_block::StatusBlock;
use renderable::tree::RenderNode;

let entry = StatusBlock::new(StatusState::Error)
    .with_rectangle_marker()
    .header("Error: Invalid Expression (expression/malformed)")
    .body_nodes(vec![
        RenderNode::paragraph(vec![RenderNode::text("interpolation failed")]),
        RenderNode::paragraph(vec![RenderNode::text("hint: close the call")]),
    ]);
```

Without color this renders as:

```text
■ Error: Invalid Expression (expression/malformed)
┃
┃ interpolation failed
┃
┃ hint: close the call
```

### Rectangle marker

By default the header starts with the severity icon (`⤫`, `⚠`, `ℹ`, …) and
the whole header takes the severity color. `.with_rectangle_marker()` opts
into a log-entry header instead:

- the header opens with a literal one-cell `■` in the severity color, and the
  header text keeps the ordinary foreground
- the marker and the bar always share one color: red for `Error`, orange for
  `Warning`, blue for `Info`, or the color given to `.border_color(...)`
- a terminal draws one empty bar row between the header and the body. Markdown
  and HTML add no such spacer, and a block without a header has none

Icons render at different widths across terminals and fonts, so the marker
is the reliable way to keep the header aligned with the bar. Existing callers
that do not opt in keep the icon header and their layout. A plain profile
(no color) draws the same layout with no escape codes. A custom `.border(...)`
prefix keeps the marker too, but not the empty row.

### Body content

| Method | Description |
|--------|-------------|
| `.body(prose)` / `.body_line(prose)` | Body items as `Prose`; their markup (`<b>`, backticks) is interpreted |
| `.header_nodes(nodes)` | Structured inline header; literal text, links, and emphasis survive Terminal, HTML, and Markdown |
| `.header_timestamp(text)` | Caller-formatted time, without reading a clock or selecting a timezone |
| `.render_tree_for_width(columns)` | Frame tree prepared for a known destination width; `None` keeps natural width |
| `.body_nodes(nodes)` | Prebuilt render-tree blocks, replacing any earlier body; text nodes stay literal, so authored text cannot create styling or links |
| `.with_code_renderer(Rc<dyn CodeRenderer>)` | Draws the body's code blocks, on a terminal and in HTML; without one they are plain fences |
| `.with_inline_code_colors(fg, bg)` | Paints inline code as a tinted pill; ignored without color |
| `.hint(text)` | A hint after the body, in italics |
| `.border_color(color)` | Overrides the severity color of the bar (and of the marker) |

### Structured headers and time

Use `header_nodes` when a header contains user-provided text or links. Unlike
`header`, it does not interpret Prose markup in a text node. The caller includes
the severity label so the entry remains understandable without color.

```rust
let entry = StatusBlock::new(StatusState::Warning)
    .with_rectangle_marker()
    .header_nodes(vec![RenderNode::text("warn: Undefined variable")])
    .header_timestamp("09:34:00")
    .body_nodes(vec![RenderNode::paragraph(vec![
        RenderNode::text("Declare the variable before using it."),
    ])]);
```

With the rectangle marker the time follows the header text after one space, in
every output, and takes no emphasis from the nodes before it. When the header is
wider than the terminal it wraps as ordinary prose. The time and its offset
(`09:34:00 -08:00`) always move to the next row together:

```text
■ Error: Missing File
for Transclusion 09:34:00
┃
┃ No file exists at hosts.csv.
```

`StatusBlock::render` turns that wrapping on. A caller that folds
`render_tree_for_width(...)` itself must set `wrap_prose` on its render context.

Without the marker, a terminal aligns the time at the right edge of the frame,
measuring visible columns (wide characters count as two), and moves it to its own
line under the title when it does not fit. That form needs the width when the
tree is built: pass `render_tree_for_width(Some(columns))`, or `None` for
unlimited width. Existing headers and layout defaults remain the same unless
these methods are used.

## CLI

Not directly exposed as a standalone CLI command.

Darkmatter's `LogEntry` supplies a finished event title and Markdown body to
this frame and preserves one occurrence time across terminal, HTML and data
views. `md --timestamps` opts human entries into local header time; Claudine
enables it for user entries. The UTC `at` in the record never changes. Use the
destination stream's terminal profile so `NO_COLOR`, width and OSC 8 support
apply where the entry is actually printed.
