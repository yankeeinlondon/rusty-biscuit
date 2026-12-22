---
spike: S2
spec: 2026-12-04-dmls-hot-paths
question: Can HTML reference extraction parse a document once, and is the Markdown AST parser the right one for it?
answer: yes to once, no to the parser. One traversal with the existing parser cuts the cold index from 153 to 22 CPU-seconds. Taking the HTML nodes from pulldown-cmark, which the same module already uses for Markdown links, cuts it to 4 CPU-seconds, and produced identical records for all 7,290 Markdown files in this repository
confidence: high for the one-traversal change; medium for the parser change, whose evidence is one corpus plus the existing unit tests
date: 2026-12-04
---

## Answer

**There were twelve parses, not ten.** `extract_all_references` calls ten HTML
extractors, each of which parses the document into a Markdown AST with the
`markdown` crate. The two Markdown extractors (links, images) each parse it
again through `inert_ranges` whenever they found a record and the text holds a
`<`.

Three changes were measured, each on top of the one before:

1. **One traversal.** Run all ten classifiers in one visit of the document's
   HTML elements, return each classifier's records as its own group so the
   final order is unchanged, and skip the parse when the text has no `<`.
2. **HTML nodes from pulldown-cmark.** `visit_html_elements` needs only the
   document's HTML nodes (text, span, line). pulldown-cmark reports those as
   events, and parses this corpus 34 times faster than the AST parser.
3. **Share the inert ranges.** The traversal already computes the ranges that
   hide references inside a raw-text element (`<script>`, `<style>`, …). Pass
   them to the Markdown link and image extraction instead of re-deriving them.

## Measurements

Extraction alone, over this repository's 7,290 readable Markdown files
(136 MB, 3,870 containing `<`, 35,775 records), one thread:

| Variant | Time | Files whose records differ from today's |
| --- | --- | --- |
| Today (ten HTML passes) | 156.9 s | — |
| 1. One traversal, AST parser | 19.5 s | 0 |
| 2. One traversal, pulldown-cmark nodes | 1.29 s | 0 |
| 3. Plus shared inert ranges | 1.20 s | 0 |
| For scale: one AST parse per file, nothing else | 14.9 s | |
| For scale: one pulldown-cmark pass per file, nothing else | 0.44 s | |

`dmls --bench-index` over this repository (7,173 files indexed):

| Variant | Wall | CPU | Peak resident (cold fill) |
| --- | --- | --- | --- |
| Today | 19.3 s | 153 s | 568 MB (the review's figure) |
| 1. One traversal, AST parser | 4.7 s | 22 s | not read |
| 3. pulldown-cmark, shared ranges | 1.65 s | 4.1 s | 111 MB |

Keystroke in the large document (median):

| Variant | Keystroke | 20 queued changes |
| --- | --- | --- |
| Today | 140–155 ms | 2,800–2,900 ms |
| 1. One traversal, AST parser | 45–46 ms | 860–900 ms |
| 2. pulldown-cmark nodes | 25 ms | 480 ms |
| 3. Plus shared ranges | 22 ms | 390–440 ms |

The review's targets were a cold fill under 30 CPU-seconds and this keystroke
under 30 ms. Step 1 meets the first; only step 2 meets the second.

## How the pulldown-cmark nodes were built

- An HTML block (`Start(HtmlBlock)` … `End(HtmlBlock)`) becomes one node: the
  concatenated `Html` event texts with trailing line ends removed, starting at
  the block's first non-blank byte (at most three bytes of indentation).
- An `InlineHtml` event, or an `Html` event outside a block, becomes one node
  with the event's own span.
- Options: tables, strikethrough, task lists, footnotes.

That mapping was written once and matched on the first run; it was not tuned
against the corpus.

## Risks not retired

- **Parser disagreement outside this corpus.** The two parsers can split HTML
  differently for shapes this repository does not contain. The 714 library unit
  tests that passed include `reference/html.rs`'s own cases (multi-line tags,
  raw-text elements spanning nodes, container prefixes, `\r\n`), and they ran
  with pulldown-cmark as the node source. No L1 suite and none of
  `cli/tests/fixtures/reference_baselines/` was run.
- **A block's end is computed wrongly in the prototype** (found in the spec
  review, not by the spike). The adapter sets a block's end to its start plus
  the length of the joined event text. Inside a block quote or list item that
  text omits each continuation line's prefix, so the end falls short of the
  real one. The end is where an inert range begins when a raw-text element
  opens in that block and closes in a later node. No file in the corpus has
  that shape, which is why zero differences were seen. The implementation
  takes the end from the event offsets.
- **Other callers.** `inert_ranges` and `blank_raw_text_bodies` also go through
  `visit_html_elements`, so composition (`markdown/mod.rs`, `inline_html.rs`)
  changed parser too in the prototype. Its tests were in the 714 only where the
  filter matched.
- **Composition's own passes.** `compose/link_resolve.rs` and
  `compose/link_normalization.rs` each call eight of the extractors. They were
  not changed or measured.
