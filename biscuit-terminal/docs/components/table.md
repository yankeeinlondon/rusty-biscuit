# Table

Columnar data display component with support for typed cell content, automatic column width calculation, alignment, word wrapping, and ANSI-aware rendering. Handles text, integers (with thousands separators), floats, currency values, and styled [`InlineProse`](./prose.md) content.

## Programmatic Use

```rust
use biscuit_terminal::prelude::*;

// Basic table with typed cell content
let table = Table::new()
    .with_columns(vec![
        TableColumn::new("Name").with_type(ColumnType::Text),
        TableColumn::new("Count").with_type(ColumnType::Integer),
        TableColumn::new("Price").with_type(ColumnType::Currency(Currency::USD)),
    ])
    .with_data(vec![
        vec!["Widget".into(), 1234567i64.into(), TableCellContent::Currency(Currency::USD, 19.99)],
        vec!["Gadget".into(), 42i64.into(), TableCellContent::Currency(Currency::USD, 149.50)],
    ]);

// A styled cell with capability-aware inline content
let styled = Table::new()
    .with_columns(vec![TableColumn::new("Feature"), TableColumn::new("Status")])
    .with_data(vec![vec![
        InlineProse::new("**Bold** feature").into(),
        InlineProse::new("[docs](https://example.com) — _ready_").into(),
    ]]);

let term = Terminal::default();
println!("{}", table.display(&term));
```

### Cell Content Types

| Type | Example Input | Rendered Output |
|------|--------------|-----------------|
| `Text(String)` | `"Hello World"` | `Hello World` (terminal rendering uses `Terminal::tab_width`) |
| `Integer(i64)` | `1234567` | `1,234,567` |
| `Float(f64)` | `12345.678` | `12,345.68` |
| `Currency(Currency, f64)` | `(USD, 1234.56)` | `$1,234.56` |
| `StyledInlineProse(Box<InlineProse>)` | `InlineProse::new("<b>Bold</b>")` | `Bold` (styled) |

Convenience `From` implementations allow using `&str`, `String`, `i64`, `f64`, and `InlineProse` directly. A table cell is phrasing content, so it takes `InlineProse`, not the block `Prose`. Strings stay literal `Text` cells; markup in them is not parsed.

A `StyledInlineProse` cell embeds capability-aware inline content; the cell hint records `kind == "styled_inline_prose"` with a null `raw_value`. The tree path projects the cell's semantic inline nodes (Terminal/Browser/Markdown); the terminal bespoke path resolves every styled cell to `Text(prose.render(term))` exactly once before width planning. The cell keeps everything on its own row:

- a code span or a fenced block becomes inline code — a fence is one code value with its line endings turned into spaces and no language hint;
- a single newline is a soft break (a space); call `.with_line_breaks(LineBreaks::Hard)` when each `\n` should start a new line inside the cell.

```rust
let cell: TableCellContent = InlineProse::new("run\n```sh\nmd hash\n```").into();
// renders as: run `md hash`   (the backticks appear only on an unstyled terminal)
```

A layout set on the `InlineProse` is never applied — the table owns cell geometry. Header labels are `InlineProse` too (`TableColumn::header_prose`). See [InlineProse in table cells](./prose.md#inlineprose-in-table-cells) for details.

### Key API

| Method | Description |
|--------|-------------|
| `Table::new()` | Create an empty table |
| `.with_columns(Vec<TableColumn>)` | Define column definitions |
| `.with_data(Vec<Vec<TableCellContent>>)` | Set row data |
| `.with_headers(bool)` | Toggle header row display |
| `.alternate_background_color()` / `.with_stripe_bg(Color)` | Stripe odd-indexed data rows (1, 3, 5, …) with a background tint |
| `.alternate_text_color()` / `.with_stripe_text(Color)` | Stripe the same rows with a text tint |
| `.highlight_row(row: usize, color: Color)` | Paint one data row's background (see below) |
| `.with_min_width(cells: u32)` | Never draw the table narrower than `cells`, borders included (see below) |

### Row Highlight

`highlight_row(row, color)` paints a single data row, for example the current
item in a list. `row` is the 0-based **data** row index: the header is not
counted, so `0` is the first row below the header separator. An index past the
last data row highlights nothing, and calling it again replaces the earlier
highlight.

```rust
use renderable::color::{BasicColor, Color, RgbColor};

let table = Table::new()
    .with_columns(vec![TableColumn::new("Branch"), TableColumn::new("Path")])
    .with_data(rows)
    .alternate_background_color()
    .highlight_row(current, Color::Rgb(RgbColor::new(40, 44, 64, BasicColor::Black)));
```

- **Striping:** the highlight wins on its row, replacing both the background
  and text stripe; every other row keeps its striping.
- **Cell styles:** a cell's foreground and emphasis are kept. The highlight
  background is restored after every SGR reset inside the cell, and a
  background that a cell sets itself still wins within that styled span.
- **Extent:** the background covers the cell padding and inter-column gaps and
  stops inside the outer `│` borders, exactly like a stripe, on the tree, the
  space-padded, and the cursor-positioned render paths.
- **Color degradation:** the color degrades to 256 or 16 colors like the
  stripe (an `RgbColor`'s basic fallback is used on 16-color terminals) and is
  dropped when the terminal has no color support.
- **Other targets:** the highlight is a terminal-only appearance carried on
  `TableTerminalHints`. Browser and Markdown output ignore it, as they ignore
  striping.

### When No Layout Fits

A table that cannot fit the available width is replaced by a notice that starts
`Table could not be rendered in N columns`. The notice wraps between words like
prose, so code that looks for it in rendered output must treat a line break as a
space. `plan_widths(width)` returns the same condition as a typed
`TableWidthError`.

### Minimum Width

`with_min_width(cells)` sets the narrowest the whole table is drawn, borders
included. Use it to line a short table up with something printed beside it,
such as a legend:

```rust
let table = Table::new()
    .with_columns(vec![TableColumn::new("A"), TableColumn::new("B")])
    .with_min_width(30);
assert_eq!(table.plan_widths(80).unwrap().table_width, 30);
```

- **Where the width goes:** the last visible column takes all of it, the same
  column that grows when a `width: 100%` table fills its line, and it stops at
  that column's `max_width`. The other columns keep their natural widths.
- **Limits:** a table already wider is unchanged, and the available width
  still caps the minimum, so it never causes wrapping or overflow.
- **Render paths:** it applies on the tree, the space-padded, and the
  cursor-positioned paths. It is carried on `TableTerminalHints`; Browser and
  Markdown output ignore it.

### Column Configuration

Columns support type hints (`ColumnType::Text`, `Integer`, `Float`, `Currency`), alignment (`VerticalAlign`), and automatic width measurement that accounts for ANSI escape codes.

## CLI

`bt table` renders a table through the render tree (`render_terminal_node`),
so the typed `TableStyle` striping and header/body slot styling are applied by
the terminal tree renderer.

```bash
bt table --columns "Name,Score" --row "Ann,90" --row "Bob,75"
bt table --columns "Name,Score" --row "Ann,90" --row "Bob,75" --striped
bt table --columns "Name,Score" --row "Ann,90" --row "Bob,75" --striped --stripe-bg blue
bt table --columns "Name,Score" --row "Ann,90" --bold-header --body-color cyan
```

Options:

- `--columns`: Comma-separated column headers (required)
- `--row`: Comma-separated cell values (repeatable — one per data row)
- `--striped`: Apply an alternating background stripe to even data rows
- `--stripe-bg`: Explicit stripe background color (named or `#rrggbb`)
- `--stripe-text`: Explicit stripe text color (named or `#rrggbb`)
- `--bold-header`: Render every column header in bold
- `--header-color`: Header text color (named or `#rrggbb`)
- `--body-color`: Body (data cell) text color (named or `#rrggbb`)

Tables are also used programmatically and rendered by other tools (e.g.,
`darkmatter` for GFM table rendering).
