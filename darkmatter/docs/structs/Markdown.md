---
blast_radius:
  - darkmatter/lib/src/markdown/mod.rs
  - darkmatter/lib/src/markdown/frontmatter.rs
  - darkmatter/lib/src/markdown/types.rs
  - darkmatter/lib/src/markdown/cleanup.rs
  - darkmatter/lib/src/markdown/normalize/mod.rs
  - darkmatter/lib/src/markdown/compose/mod.rs
  - darkmatter/lib/src/markdown/compose/cache/store.rs
  - darkmatter/lib/src/markdown/hash.rs
  - darkmatter/lib/src/markdown/output/mod.rs
  - darkmatter/lib/src/markdown/output/string.rs
  - darkmatter/lib/src/markdown/output/ast.rs
  - darkmatter/lib/src/markdown/output/html.rs
  - darkmatter/lib/src/markdown/output/terminal.rs
  - darkmatter/lib/src/markdown/reference/mod.rs
  - darkmatter/lib/src/markdown/reference/types.rs
  - darkmatter/lib/src/markdown/reference/graph.rs
  - darkmatter/lib/src/markdown/reference/validate.rs
  - darkmatter/lib/src/markdown/reference/meta.rs
  - darkmatter/lib/src/markdown/reference/html.rs
  - darkmatter/lib/src/markdown/toc/mod.rs
  - darkmatter/lib/src/markdown/toc/types.rs
  - darkmatter/lib/src/markdown/delta/mod.rs
  - darkmatter/lib/src/markdown/delta/types.rs
  - darkmatter/lib/src/render/link.rs
  - darkmatter/lib/src/render/image_ref.rs
  - darkmatter/docs/structs/README.md
---

# `Markdown` Struct

The `Markdown` struct is the central type in Darkmatter's library. It represents a complete markdown document -- content plus optional YAML frontmatter -- and provides a rich API for construction, introspection, transformation, and multi-format rendering.

## Overview

`Markdown` encapsulates two concerns into a single type:

1. **Frontmatter** -- structured YAML metadata at the top of the document
2. **Content** -- the markdown body itself

From this foundation, it offers methods spanning five functional areas: construction, frontmatter management, content extraction, transformation, and output rendering.

```rust
use darkmatter::markdown::Markdown;

let md: Markdown = r#"---
title: Getting Started
tags: [rust, markdown]
---
# Welcome

This is a **darkmatter** document.
"#.into();

let title: Option<String> = md.fm_get("title").unwrap();
assert_eq!(title, Some("Getting Started".to_string()));
```

## Core State

| Field | Type | Description |
|-------|------|-------------|
| `frontmatter` | `Frontmatter` | Optional YAML metadata stored in an order-preserving `IndexMap<String, serde_json::Value>` |
| `content` | `String` | The markdown body, excluding frontmatter delimiters |

Both fields are private; access is provided through dedicated methods.

## Creating a `Markdown` struct

### `new`

Creates a document with content only (empty frontmatter).

```rust
use darkmatter::markdown::Markdown;

let md = Markdown::new("# Hello\n\nSome content.");
```

### `with_frontmatter`

Creates a document with explicit frontmatter and content.

```rust
use darkmatter::markdown::{Frontmatter, Markdown};

let fm = Frontmatter::new();
let md = Markdown::with_frontmatter(fm, "# Hello");
```

### `from_url` (async)

Fetches markdown from a URL via HTTP GET and parses frontmatter automatically.

```rust
use darkmatter::markdown::Markdown;
use url::Url;

let url = Url::parse("https://example.com/doc.md").unwrap();
let md = Markdown::from_url(&url).await?;
```

### `From<&str>` and `From<String>`

The most common construction path. Auto-detects and parses YAML frontmatter if present.

```rust
use darkmatter::markdown::Markdown;

let md: Markdown = "---\ntitle: Example\n---\n# Content".into();
```

### `TryFrom<&Path>`

Loads a markdown file from disk. Returns `MarkdownError` on I/O failure.

```rust
use darkmatter::markdown::Markdown;
use std::path::Path;

let md = Markdown::try_from(Path::new("./README.md"))?;
```

## Frontmatter

Frontmatter methods provide typed access to YAML metadata. All return `MarkdownResult<T>`.

### Reading Values

**`fm_get<T>(key) -> MarkdownResult<Option<T>>`** retrieves a typed value by key. Returns `None` if the key doesn't exist; returns an error if deserialization fails.

```rust
let title: Option<String> = md.fm_get("title")?;
let count: Option<u32> = md.fm_get("word_count")?;
```

**`frontmatter()`** and **`frontmatter_mut()`** provide direct access to the underlying `Frontmatter` struct for bulk operations.

### Writing Values

**`fm_insert(key, value)`** sets a single frontmatter key, overwriting any existing value.

```rust
md.fm_insert("draft", true)?;
md.fm_insert("author", "Ken")?;
```

### Merging

Parsing one YAML frontmatter document rejects duplicate keys at every mapping
depth, including mappings nested in arrays. Darkmatter no longer accepts YAML's
last-value-wins behavior for authored duplicates. This parse rule is separate
from explicit document merging: `fm_merge_with` still resolves conflicts using
the selected strategy below.

**`fm_merge_with(data, strategy)`** merges external data into the frontmatter using a conflict resolution strategy:

| Strategy | Behavior on Duplicate Keys |
|----------|---------------------------|
| `MergeStrategy::ErrorOnConflict` | Returns an error |
| `MergeStrategy::PreferExternal` | External values win |
| `MergeStrategy::PreferDocument` | Document values win |

```rust
use darkmatter::markdown::MergeStrategy;

md.fm_merge_with(
    serde_json::json!({"author": "Ken", "draft": false}),
    MergeStrategy::PreferDocument,
)?;
```

### Defaults

**`fm_set_defaults(defaults)`** fills in missing keys without overwriting existing ones.

```rust
md.fm_set_defaults(serde_json::json!({
    "draft": true,
    "language": "en"
}))?;
```

## Content Access

| Method | Returns | Description |
|--------|---------|-------------|
| `content()` | `&str` | Immutable reference to the markdown body |
| `content_mut()` | `&mut String` | Mutable reference for direct manipulation |
| `into_parts()` | `(Frontmatter, String)` | Consumes the struct, returning ownership of both parts |

## Document References

A document can reference external assets through hyperlinks, images, media, frames, transclusions, inline CSS/scripts/fonts, and meta tags. Darkmatter provides both **local** (single-document) and **graph-aware** (transclusion-following) APIs for reference discovery, plus a validation engine.

### Reference Categories

| Category | Markdown Syntax | HTML Syntax |
|----------|----------------|-------------|
| Hyperlinks | `[text](url)` | `<a href="url">` |
| Images | `![alt](src)` | `<img src="url">` |
| Media | -- | `<video src="url">`, `<audio src="url">`, `<source src="url">` |
| Frames | -- | `<iframe src="url">` |
| Transclusions | `::file`, `::code`, `::url`, `::file-links` | -- |
| CSS | -- | `<style>`, `@import` |
| Scripts | -- | `<script>`, `<script src="...">` |
| Fonts | -- | `<link ... as="font">`, `@font-face` |
| Meta tags | -- | `<meta name="..." content="...">` |

### Transclusion Queries

**`has_transclusions() -> bool`** returns `true` if the document contains any transclusion directives (`::file`, `::code`, `::url`, `::toc-linking`, `::file-links`, `prologue`, or `epilogue`). It counts only inclusions that parse: one malformed directive hides the valid directives of its kind (a bare `::file` beside `::file ./intro.md` gives `false`), so use `transclusions_with_options` or a graph to see the error.

**`transclusions_with_options(&ComposeRequest) -> MarkdownResult<Vec<TransclusionRef>>`** returns all transclusion references with provenance, each target resolved through the request's file-resolution context. This is a local query; use `transclusion_graph()` for recursive traversal. A malformed inclusion of any kind (a directive with no target, `::toc-linking ... level=h9`, `::file-links --depth two`, or a `prologue`/`epilogue` that is not a string or list of strings) is returned as the error composition raises for it; an omitted field or `prologue: []` lists nothing. A `prologue`/`epilogue` value composition inserts as text (prose, a Markdown link, multiline or empty text) is listed with that text as `raw_target` and `resolved_target: None`, and no file resolution is attempted for it. A `::toc-linking` entry lists its authored chain (`./a.md | ./b.md`) and is not resolved.

Each `TransclusionRef` includes:

| Field | Type | Description |
|-------|------|-------------|
| `kind` | `TransclusionRefKind` | `File`, `Code`, `Url`, `TocLinking`, `FileLinks`, `Prologue`, `Epilogue` |
| `raw_target` | `String` | The target as written in the directive |
| `resolved_target` | `Option<String>` | Resolved path using `biscuit_file::FileReference` semantics (supports `@repo-root` paths) |
| `options` | `TransclusionRefOptions` | Directive options (when, replace, quotation, etc.) |
| `origin` | `ReferenceOrigin` | Source file, line, span, and syntax type |

Path resolution uses the same `FileReference` semantics as the graph builder and validator, so `resolved_target` is consistent across all three APIs.

### Reference Graph

Graph methods follow transclusion directives recursively and collect references at each node.

**`transclusion_graph(options) -> MarkdownResult<ReferenceGraph>`** builds a transclusion-only graph (no link/image extraction at leaf nodes).

Each graph record's `origin` has two coordinate frames. `line` and `span` index the prepared body (frontmatter removed, `replace:` values, `{{ … }}`, and `::block` regions applied). `authored` is the position in the loaded file: `line`, character `column`, byte `span`, and `inserted`, which is `true` when an expression, a shell step, or a `replace:` value wrote the reference, so the position names that construct. For example, a `[x](./x.md)` that `{{ link }}` wrote on line 9, column 7 reports `authored: { line: 9, column: 7, inserted: true }`. `authored` is `None` for a document built in memory or fetched from a URL. `section` is the final anchor slug of the nearest heading at or before the reference, and is available for those documents too.

**`reference_graph(options) -> MarkdownResult<ReferenceGraph>`** builds a full reference graph (transclusions + all reference types at each node). Both graph builders fail with composition's error on a malformed inclusion in any visited document, on an included file that exists but cannot be loaded, and on a `when=` condition that fails to evaluate, so `composed_references()` and `validate_references()` never report a clean result for a document they could not inspect. A request prepared with `ComposeOptions::for_reference_check` leaves those three to composition instead and omits the inclusion.

This includes `::toc-linking` as a dependency source and surfaces the generated markdown links those directives add to the effective composed document.

**`composed_references(options) -> MarkdownResult<ReferenceSet>`** flattens the reference graph into composed-order references.

**`composed_links(options) -> MarkdownResult<Vec<LinkReference>>`** returns composed-order hyperlinks.

**`composed_image_references(options) -> MarkdownResult<Vec<ImageReference>>`** returns composed-order image references.

All graph methods accept `ReferenceGraphOptions`, which wraps a prepared `ComposeRequest` and inherits its cache configuration and file-resolution context; there is no default, because every graph resolves its references through a request. Graph construction persists no semantic-result artifact; when `cache_root` is set, only raw remote URL response bodies (transport artifacts) are stored, under the path `FileStore::resolve_cache_root()` resolves with `cache_namespace` for branch/profile isolation -- matching the compose pipeline's cache semantics exactly.

```rust
let options = ComposeOptions::new()
    .with_cache_root(workspace_root)
    .with_cache_namespace("feature-branch");
let request = ComposeRequest::prepare(options, &RequestSnapshot::new(workspace_root))?;

let graph = md.reference_graph(ReferenceGraphOptions::with_compose(&request))?;
```

### Graph-Aware Inline Tag Extraction

These methods traverse the composed document graph to collect inline tags across all transcluded children:

| Method | Returns |
|--------|---------|
| `inline_css_graph(options)` | `Vec<InlineCssBlock>` |
| `css_import_graph(options)` | `Vec<ImportReference>` |
| `inline_script_graph(options)` | `Vec<InlineScriptBlock>` |
| `script_import_graph(options)` | `Vec<ImportReference>` |
| `font_import_graph(options)` | `Vec<ImportReference>` |

### Local Inline Tag Extraction

Single-document variants (no transclusion traversal):

| Method | Returns |
|--------|---------|
| `inline_css()` | `Vec<InlineCssBlock>` |
| `css_imports()` | `Vec<ImportReference>` |
| `inline_scripts()` | `Vec<InlineScriptBlock>` |
| `script_imports()` | `Vec<ImportReference>` |
| `font_imports()` | `Vec<ImportReference>` |

### Meta Tags

**`meta_tags() -> MarkdownResult<MetaTagMap>`** parses `<meta>` tags from the document content into an ordered map keyed by `name`, `property`, `http-equiv`, or `charset`.

**`merge_meta_into_frontmatter(overwrite) -> MarkdownResult<usize>`** copies meta tag values into the document's frontmatter. Returns the number of keys inserted or updated.

**`set_meta_tag(key, value) -> usize`** sets a `<meta>` tag in the document content. If a tag with the same key already exists, it is updated in place regardless of attribute order, extra whitespace, or additional attributes. A `<meta>` written in a code block, an HTML comment, or a raw-text element such as `<textarea>` is text rather than a tag, so it is left alone. Otherwise, a new tag is appended. Returns 0 for insert, 1 for update.

Key-to-attribute mapping:

| Key | HTML Attribute |
|-----|---------------|
| `charset` | `<meta charset="value">` |
| Contains `:` (e.g. `og:title`) | `<meta property="key" content="value">` |
| All other keys | `<meta name="key" content="value">` |

```rust
let mut md = Markdown::new("# Hello");
md.set_meta_tag("author", "Ken");
md.set_meta_tag("og:title", "My Page");

let meta = md.meta_tags()?;
assert_eq!(meta.get("author").unwrap().as_str(), "Ken");
```

### Reference Validation

**`validate_references(options) -> MarkdownResult<ReferenceValidationReport>`** validates all references in the document, optionally following transclusions through the reference graph.

`ReferenceValidationOptions`:

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `graph` | `ReferenceGraphOptions` | default | Controls graph traversal and cache settings |
| `validate_remote` | `bool` | `false` | Validate remote URLs via HTTP/HTTPS |
| `remote_timeout` | `Duration` | 10s | Timeout for remote URL checks |
| `validate_fragments` | `bool` | `false` | Validate `#fragment` targets |
| `fail_fast` | `bool` | `false` | Stop on first error |

`ReferenceValidationReport`:

| Field | Type | Description |
|-------|------|-------------|
| `references_scanned` | `usize` | Total references checked |
| `references_valid` | `usize` | References that passed |
| `issues` | `Vec<ReferenceIssue>` | Validation issues found |
| `warnings` | `Vec<String>` | Non-blocking warnings |
| `trigger_warnings` | `Vec<ComposeWarning>` | Schema triggers skipped as invalid (the typed cause classification) while preparing the root or a transcluded document, each in its own context; once per trigger, in discovery order; not serialized |

Helper methods: `is_valid()`, `error_count()`.

Issue codes include `MissingLocalTarget`, `EmptyTarget`, `InvalidUrl`, `RemoteUnreachable`, `RemoteDisallowed`, `MissingSourceContext`, `UnsupportedScheme`, `InvalidReference`, `MissingFragmentTarget`, and `UnreadableTarget`. A link or image target whose file reference fails to resolve is an `InvalidReference` (or, for an I/O failure, `UnreadableTarget`) issue at the link, its failure class in `ReferenceIssue::failure`; an inclusion's failing target is the error composition raises.

```rust
let options = ReferenceValidationOptions {
    validate_fragments: true,
    ..Default::default()
};
let report = md.validate_references(options)?;
if !report.is_valid() {
    for issue in &report.issues {
        eprintln!("{}: {}", issue.code, issue.message);
    }
}
```

These methods parse the markdown body and return structured data.

### `links() -> Vec<Link>`

Extracts Markdown-native hyperlinks from the document as typed [`Link`](./Link.md) structs. Preserves inline formatting in display text (bold, code, line breaks) and parses metadata from the title attribute.

```rust
let links = md.links();
for link in &links {
    println!("{} -> {}", link.display(), link.href());
}
```

### `has_inline_html() -> bool`

Returns `true` when the markdown body appears to contain raw HTML. This is a cheap fast-path that can be used before calling the HTML-specific extraction helpers.

```rust
if md.has_inline_html() {
    println!("document contains inline HTML");
}
```

### `inline_html_links() -> Vec<Link>`

Extracts HTML `<a>` tags from the markdown body as typed [`Link`](./Link.md) structs. This complements `links()`, which remains Markdown-syntax only.

Text inside a raw-text element such as `<script>` or `<textarea>` is not a link, here or in `links()`.

```rust
let html_links = md.inline_html_links();
for link in &html_links {
    println!("{} -> {}", link.display(), link.href());
}
```

### `image_references() -> Vec<ImageRef>`

Extracts Markdown-native image references as typed [`ImageRef`](./ImageRef.md) structs. Handles width specifications in alt text (e.g., `![photo|50%](img.png)`).

```rust
let images = md.image_references();
for img in &images {
    println!("{} -> {}", img.alt(), img.src());
}
```

### `inline_html_image_references() -> Vec<ImageRef>`

Extracts HTML `<img>` tags from the markdown body as typed [`ImageRef`](./ImageRef.md) structs. This complements `image_references()`, which remains Markdown-syntax only.

Text inside a raw-text element such as `<script>` or `<textarea>` is not an image, here or in `image_references()`.

```rust
let html_images = md.inline_html_image_references();
for img in &html_images {
    println!("{} -> {:?}", img.alt(), img.src());
}
```

## Cleanup and Formatting

Cleanup methods format the body under the [`style.markdown`
rules](../topics/markdown-formatting.md) without changing its meaning. When a
result would change the document's structure, the body is left unchanged. Both
return `&mut Self` for method chaining.

| Method | Behavior |
|--------|----------|
| `cleanup()` | Formats the body under the built-in default rules |
| `cleanup_with(&overrides)` | Formats with explicit `MarkdownRuleOverrides` (indentation, list spacing, width, …) taking precedence over the defaults |

These methods read neither the document's own `style.markdown` nor its
frontmatter. To clean a whole raw document the way `md clean` does
(frontmatter repair, document rules, an outcome and diagnostics), use
`markdown::cleanup::clean_document`.

```rust
use darkmatter::markdown::cleanup::rules::{Leaf, ListItemPadding, MarkdownRuleOverrides};

let mut md: Markdown = "- one\n\n- two\n".into();
md.cleanup_with(&MarkdownRuleOverrides {
    list_item_padding: Leaf::Value(ListItemPadding::None),
    ..MarkdownRuleOverrides::default()
});
```

## Section Removal

### `remove_section(pattern) -> bool`

Removes a heading section and all its content up to the next sibling or parent heading. Returns whether the section was found.

Pattern formats:

| Pattern | Behavior |
|---------|----------|
| `"## Title"` | Exact match on heading level and title |
| `"## Title*"` | Prefix match (title starts with the text before `*`) |
| `"!prelude"` | Removes all content before the first heading |

```rust
let mut md: Markdown = "# Doc\n## Keep\nyes\n## Remove\nno\n## Also Keep\nyes".into();
assert!(md.remove_section("## Remove"));
assert!(!md.content().contains("no"));
```

### `remove_sections(patterns) -> usize`

Removes multiple sections in a single pass. Returns the count of sections removed.

## Heading Validation and Normalization

### `validate_structure() -> StructureValidation`

Checks heading hierarchy for common issues:

- Headings shallower than the root level
- Skipped heading levels (e.g., H2 followed by H4)
- More than one H1

Returns a `StructureValidation` with an `is_valid` flag, detected root/min/max levels, heading count, and a list of issues.

### `normalize(target) -> Result<(Markdown, NormalizationReport), NormalizationError>`

Normalizes heading levels, producing a new `Markdown` and a report of changes.

- **`Some(HeadingLevel)`** -- adjusts all headings so the root matches the target level
- **`None`** -- keeps the current root level but fixes hierarchy violations

Fails if re-leveling would push any heading beyond H6.

### `normalize_mut(target) -> Result<NormalizationReport, NormalizationError>`

In-place variant of `normalize`. Modifies `self` and returns only the report.

### `relevel(target) -> Result<(Markdown, i8), NormalizationError>`

Simpler alternative to `normalize`: uniformly shifts all headings to the target root level without fixing structural violations. Returns the new document and the shift amount (positive = demoted, negative = promoted).

## Table of Contents

### `toc() -> MarkdownToc`

Generates a complete table of contents from the document's heading structure.

`MarkdownToc` provides:

- `title` -- the document title (first H1, if any)
- `preamble` -- content before the first heading
- `structure` -- hierarchical tree of `MarkdownTocNode` entries
- `heading_count()`, `root_level()`, `max_level()`
- `find_by_slug(slug)` -- locate a heading by its URL slug
- `all_headings()` -- flat iterator over all headings
- `code_blocks` -- collection of code block metadata
- `internal_links` -- collection of internal link references
- `has_broken_links()`, `broken_links()` -- link integrity checking
- Per-node and per-subtree content hashes for change detection

## Document Comparison

### `delta(other) -> MarkdownDelta`

Compares two markdown documents and returns a detailed change analysis.

`MarkdownDelta` provides:

| Field | Description |
|-------|-------------|
| `classification` | High-level change type (see below) |
| `statistics` | Quantifiable metrics (lines added/removed, etc.) |
| `frontmatter_changes` | Frontmatter key-level diffs |
| `added` / `removed` / `modified` / `moved` | Section-level changes |
| `code_block_changes` | Changes to fenced code blocks |
| `broken_links` | Links broken by the changes |

**`DocumentChange` classification:**

| Variant | Meaning |
|---------|---------|
| `NoChange` | Documents are identical |
| `WhitespaceOnly` | Only whitespace differs |
| `FrontmatterOnly` | Only frontmatter changed |
| `FrontmatterAndWhitespace` | Frontmatter + whitespace |
| `StructuralOnly` | Headings reorganized, content unchanged |
| `ContentMinor` | < 10% content changed |
| `ContentModerate` | 10--40% content changed |
| `ContentMajor` | 40--80% content changed |
| `Rewritten` | > 80% content changed |

Helper methods: `is_unchanged()`, `is_cosmetic_only()`, `has_broken_links()`, `summary()`.

## Output Rendering

### `as_string() -> String`

Serializes the full document back to a string, including YAML frontmatter between `---` delimiters (if present). The frontmatter is re-serialized whole, nested four spaces per level; comments and authored layout are not kept.

```rust
let output = md.as_string();
assert!(output.starts_with("---\n"));
```

### `as_string_with_indentation(indentation) -> String`

`as_string` for a document you save to a file: nested values use `indentation`, usually the destination's preference from `darkmatter::config::write::destination_indentation(path)`.

```rust
use darkmatter::config::write::destination_indentation;

let text = md.as_string_with_indentation(destination_indentation(&path));
std::fs::write(&path, text)?;
```

### `as_ast() -> MarkdownResult<Node>`

Converts to an MDAST (Markdown Abstract Syntax Tree) node for programmatic manipulation. Uses GFM extensions. The resulting tree can be serialized to JSON.

```rust
let ast = md.as_ast()?;
let json = serde_json::to_string_pretty(&ast)?;
```

### `as_html(options) -> MarkdownResult<String>`

Renders the document to HTML with syntax highlighting.

`HtmlOptions` controls:

| Option | Type | Description |
|--------|------|-------------|
| `code_theme` | `ThemePair` | Theme for code blocks |
| `prose_theme` | `ThemePair` | Theme for prose elements |
| `color_mode` | `ColorMode` | Light/dark mode |
| `include_line_numbers` | `bool` | Show line numbers in code blocks |
| `include_styles` | `bool` | Embed CSS styles in output |
| `mermaid_mode` | `MermaidMode` | How to handle Mermaid diagram blocks |

### `as_terminal(options) -> MarkdownResult<String>`

Renders the document as ANSI-styled terminal output with syntax highlighting, inline image support (Kitty/iTerm2 protocols), and configurable formatting.

`TerminalOptions` controls:

| Option | Type | Description |
|--------|------|-------------|
| `code_theme` | `ThemePair` | Theme for code blocks |
| `prose_theme` | `ThemePair` | Theme for prose elements |
| `color_mode` | `ColorMode` | Light/dark mode |
| `include_line_numbers` | `bool` | Show line numbers in code blocks |
| `image_mode` | `TerminalImageMode` | Inline image rendering strategy |
| `base_path` | `Option<PathBuf>` | Base path for resolving relative image URLs |
| `italic_mode` | Mode | Italic rendering behavior |
| `hyperlink_mode` | Mode | OSC 8 hyperlink behavior |
| `mermaid_mode` | `MermaidMode` | Mermaid diagram rendering |
| `max_width` | `Option<usize>` | Maximum output width |
| `color_depth` | `Option<ColorDepth>` | Terminal color depth |

## Decomposition

The `into_parts()` method consumes the `Markdown` and returns ownership of both the `Frontmatter` and `String` content. This is useful when you need to transfer ownership to separate processing pipelines.

```rust
let (frontmatter, content) = md.into_parts();
```

## Errors

All fallible operations use `MarkdownResult<T>`, an alias for `Result<T, MarkdownError>`.

`MarkdownError` variants:

| Variant | Cause |
|---------|-------|
| `FrontmatterParse` | Invalid YAML in frontmatter |
| `FrontmatterMerge` | Merge conflict with `ErrorOnConflict` strategy |
| `FileLoad` | File I/O failure |
| `UrlFetch` | HTTP request failure |
| `ThemeLoad` | Invalid syntax highlighting theme |
| `AstParse` | Markdown-to-AST conversion failure |
| `InvalidLineRange` | Bad line range specification |
| `Serialization` | JSON serialization failure |
| `Transform` | General transformation error |
| `Transclusion` | Transclusion processing error |
| `TocLinking` | TOC link resolution error |
| `ShellExpansion` | Shell expansion processing error |
| `PageBlock` | Page block processing error |

## Trait Implementations

| Trait | Behavior |
|-------|----------|
| `Debug` | Derived debug output |
| `Clone` | Deep copy of frontmatter and content |
| `PartialEq` | Structural equality of both fields |
| `From<&str>` | Parse string with frontmatter detection |
| `From<String>` | Parse string with frontmatter detection |
| `TryFrom<&Path>` | Load from file path |
