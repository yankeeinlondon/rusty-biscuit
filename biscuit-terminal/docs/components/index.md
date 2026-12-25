# Components

Every component on this page renders to the terminal through the [`TerminalRenderable`](biscuit-terminal/lib/src/components/renderable.rs) trait. It gives you three ways to produce output:

- `render(&term)` uses the capabilities of the `Terminal` you pass in (width, color depth, image support) and falls back to what that terminal supports.
- `render_optimistic(width)` assumes a modern terminal at the given width (80 columns when `None`) without detecting anything. Prefer `render` unless you have a reason not to.
- `display(&term)` is `render` plus a trailing newline. Use it when you print a component directly; use `render` when you embed one component's output in another.

### Layout and style

Components that take part in the shared render tree carry two kinds of settings:

- **Layout** places a block: its margins, padding, width and maximum width, alignment, and word wrapping.
- **Style** paints it: foreground and background colors, borders, and text styling such as bold, italic, and underline.

Each output target applies these settings in its own way:

| Target | What it does with layout and style |
|--------|------------------------------------|
| Terminal | Translates each supported property into character cells and terminal styling. Colors and underline styles step down to what the terminal reports it can show. |
| Browser | Translates the same properties into CSS on the generated HTML. |
| Markdown | Keeps the structure (headings, lists, links, tables, and the text itself) and leaves out every layout and style setting, because plain Markdown cannot express them. |

For example, a block with a border and a maximum width is drawn in a terminal with box-drawing characters and capped at that many columns. In a browser it gets `border` and `max-width` CSS. In Markdown it is just its text.

Where a target cannot honor a property fully, the [Renderable layout and style guide](renderable/docs/layout-and-style.md) says so. For example, it covers how terminal colors fall back with the color depth, and why the browser aligns a box only when the box has a maximum width.

## Component Index

| Component | Description |
|-----------|-------------|
| [BlockQuote](./block_quote.md) | Quoted text with a colored left border and optional attribution |
| [Compose](./compose.md) | Combines multiple renderable parts into a single output |
| [Csv](./csv.md) | Renders CSV data into a Table for the terminal |
| [FileSystem](./file_system.md) | File/directory tree rendering with icons and gitignore awareness |
| [InlineContent](./inline_content.md) | Inline concatenation of items without newlines |
| [OrderedList / UnorderedList](./list.md) | Numbered and bullet-point lists with nested renderable support |
| [PadLeft](./pad_left.md) | Right-align content by padding with spaces on the left |
| [PadRight](./pad_right.md) | Left-align content by padding with spaces on the right |
| [Progress](./progress.md) | Horizontal progress bar with configurable width, characters, and colors |
| [InlineProse](./prose.md) | Inline styled text for table cells, labels, and values inside a line; the inline form of Prose |
| [Prose](./prose.md) | Block styled text: paragraphs and fenced code from bracketed tags (`<b>...</b>`, `<red>...</red>`) and a Markdown subset |
| [Section](./section.md) | Heading (h1-h6) with optional content body |
| [Spinner](./spinner.md) | Live single-line activity spinner on stderr (not a `TerminalRenderable`) |
| [Status](./status.md) | Status items with icons (success, failure, warning, info, active, not-started) |
| [Table](./table.md) | Box-drawing table with auto-sized columns and rich formatting |
| [TerminalImage](./terminal_image.md) | Inline images via Kitty/iTerm2 protocols with graceful fallback |
| [TextBlock](./text_block.md) | Uniformly styled text block with color, weight, and underline support |
| [Todo](./todo.md) | Task items with checkboxes (open, in-progress, completed, blocked, cancelled) |
| [TwoColumn](./two_column.md) | Side-by-side two-column layout with cursor-based positioning |

Diagram components are part of `biscuit-visualized` (its `terminal` feature) and draw through `TerminalImage`: [MermaidDiagram](../../../biscuit-visualized/docs/components/mermaid_diagram.md), [GraphExpression](../../../biscuit-visualized/docs/components/graph_expression.md), and [GitGraph](../../../biscuit-visualized/docs/components/git_graph.md).
