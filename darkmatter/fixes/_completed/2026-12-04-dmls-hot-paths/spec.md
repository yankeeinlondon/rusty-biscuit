---
kind: fix
created: 2026-12-04
status: finalized-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-04
review-iterations: 2
implemented: true
implemented-by: claude/opus
related:
    - 2026-12-04-dmls-perf
    - 2026-11-30-log-entries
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
ready: true
human-review: false
---

# Reduce document open, indexing, and editing costs in DMLS

## Why this exists

The Darkmatter language server (DMLS) supplies editor diagnostics and
completion. The performance review `2026-12-04-dmls-perf` found three
particularly expensive operations. The prototypes tested on December 4,
2026 reduced these costs by sharing data that readers can use as-is and
eliminating repeated parsing. The measurements below are from release
builds on one Linux host. [Prototype results](./spikes/README.md)

| Measure | Before | With the prototypes |
| --- | --- | --- |
| First diagnostics for a 14-line document in a tiny workspace | 700 ms | 60–90 ms |
| First diagnostics for the lifecycle document | 800 ms | 146 ms |
| Resident memory after opening the lifecycle document in this repository | 270 MB | 107 MB |
| Resident memory after opening 20 documents and building the index | 790–820 MB | 284 MB |
| Cold index of 7,173 Markdown files | 153 CPU-seconds, 19 s elapsed | 4 CPU-seconds, 1.7 s elapsed |
| Keystroke in the 89 KB document | 140 ms | 18 ms |
| Keystroke in the lifecycle document | 46 ms | 17 ms |
| Completion in the lifecycle document | 27 ms | 3.3 ms |
| Semantic tokens for highlighting the lifecycle document | 14 ms | 2.4 ms |
| Elapsed time for 325 selected DMLS unit tests | 41 s | 7.3 s |

The lifecycle document is `prompts/_implement/implement-plan.md` (22 KB,
150 lines of frontmatter, Claudine's lifecycle schema). The 89 KB document is
`darkmatter/docs/lsp/indexing.md`.

## Read shared data in place

Borrow existing values for read-only work. When an answer has to be built
temporarily, keep it alive for the code that reads it. Share immutable data
prepared from compiled-in sources for the lifetime of the process. Data
supplied by a workspace or a document keeps its existing scope and refresh
rules.

## Prepare only the fields the editor needs

A user-event template declares the typed fields of an error or warning and
the message shown when it occurs. Opening a document builds a list of error
codes and fields for completion and validation of expressions such as
`err.detail.name` in a lifecycle `failure` handler. Today, the Darkmatter
library prepares all 153 embedded templates for that list, including their
examples and message expressions, even when the document uses no lifecycle
handler. About 70% of the preparation time goes into building the larger
schema used to validate the entire event. The embedded templates in the
prototype contained only 14 distinct detail declarations. [Catalog measurements](./spikes/S1-catalog-off-the-open-path.md)

### Read and share embedded declarations

Add a detail accessor in the Darkmatter library that selects the same
template as the existing full catalog. Selection uses the longest match on
whole slash-delimited code segments. For example, `agent/plan-capped/5-hour`
inherits the parent template and `agent/plan-capped/weekly` uses its own.
The accessor borrows the field names in declaration order, excluding schema
keys that start with `$`, and the prepared detail schema, including nested
types and constraints. It reads the embedded source and prepares just that
declaration. [Catalog selection and preparation](darkmatter/lib/src/user_events/catalog.rs)

Reuse the declaration reader and detail checks in the full preparation path.
Remember the result for each embedded template and share prepared schemas
across identical declarations. Match the complete parsed declaration with
mapping order intact. Field names alone miss type and constraint changes,
and sorting the keys would lose the order used in published inventories.
Keep the shared storage bounded by the compiled-in templates. Parsing a
template from an editor buffer or from a caller's own catalog still uses its
supplied text and does not add it to that storage.

For full preparation of embedded templates, reuse the detail schema and
prepare the event-wide schema and its property shape on first full use of
that declaration. Reuse those values both when a live error renders and
when a caller explicitly requests the full catalog. Severity, example
facts, message text and expressions, and source locations remain specific
to the selected template. In the prototype, preparing the full catalog
fell from about 610 ms to 96 ms. Keep the embedded detail lookup independent of
full preparation so reading a declaration during example or cause validation
cannot reenter the full catalog. Preserve the verifier's checks of every
template and its inheritance, examples, immediate causes, and messages.
Malformed declarations still produce the existing typed, located errors.
[Full template validation](darkmatter/lib/src/user_events/template/mod.rs)

### Share the host's error inventory

In the Darkmatter library, make [`builtin_error_codes`](darkmatter/lib/src/lifecycle/host_profile.rs),
which supplies the built-in lifecycle inventories, return a borrowed map
built once for each of `md` and `claudine`. Preserve each host's active code
set, the field order, and Claudine's routine `composition.cancelled` entry.
Other host names continue to return an empty built-in map. Update the editor,
lifecycle artifact writer, and Claudine's `errors` command to borrow from
the map. Keep the generated artifact and CLI output unchanged, including the
CLI's template-derived severity. [Claudine inventory consumer](claudine/cli/src/commands/errors.rs)

In DMLS, [`KnownCodes`](darkmatter/dmls/src/overlay/error_codes.rs) holds the
codes and typed fields used by lifecycle completion and validation. Share
one immutable table per built-in host when there are no document-specific
sequence states. For a document that supplies states, use the same embedded
detail lookup and keep the state-derived fields in that document's view,
including the existing precedence when a state overrides a code. Preserve
the published inventories and open fallback used by external hosts.
Checking a guard for `err` still narrows only that subject. Guards for
`err.cause` narrow the cause independently.

### Verify the catalog and editor behavior

- Extend the library's catalog tests to compare the selected prefix, ordered
  field names, and lowered detail schema for all active classifications
  against a catalog prepared directly from source, independently of the
  embedded cache. Keep the required catalog verifier and use the existing
  catalog and gallery tests to check rendered examples and causes.
  [Catalog tests](darkmatter/lib/tests/l1/user_event_catalog.rs)
- In a fresh DMLS test process, open and edit a clean Markdown document and
  a valid Claudine document with a `failure` handler guarded by
  `err.code == 'agent/exited'`. Exercise completion for a typed field such
  as `err.detail.native_line` and check that the valid read produces no
  diagnostic. Count actual full-template preparations with Darkmatter's
  test-only work counters and require zero in each scenario. Start the
  counter before the first open so an already populated catalog cannot hide
  the regression. Check that repeated opens and edits reuse the same
  built-in table when no sequence states apply.
  [Existing editor scenarios](darkmatter/dmls/tests/l1/registered_error_codes.rs)
- When the editor publishes a real error or warning with a rendered event,
  it may still prepare the selected template, its ancestors, and the
  immediate cause. Keep that path lazy and preserve the diagnostic payload
  and range. Use the existing editor coverage for rendered events, cause
  proofs, and registered sequence error fields.
  [Published event diagnostics](darkmatter/dmls/tests/l1/user_event_occurrences.rs)

## Collect HTML references in one pass per document text

The Darkmatter library's [`extract_all_references`](darkmatter/lib/src/markdown/reference/graph.rs)
collects links, images, and other references for the editor index and the
`md` reference graph. It currently parses the document once for each of ten
HTML tag classifiers. The Markdown-native link and image extractors can
each parse it again to find ranges that count as text inside elements such
as `<script>` and `<style>`.

```mermaid
flowchart LR
    A[Document text] --> B[Find HTML nodes once]
    B --> C[Collect references by tag kind]
    B --> D[Find ranges where links and images are inactive]
    D --> E[Filter Markdown links and images]
    C --> F[Reference records in existing order]
    E --> F
```

### Share a scan across the reference readers

Make one visit to the active HTML elements and apply the requested
classifiers during that visit. Return each classifier's records as a
separate group in request order, along with the inactive ranges used by the
Markdown-native link and image readers. Skip the HTML parse entirely when
the input contains no `<`. The existing Markdown-native link and image
parsers keep their options and behavior. A record starting inside an
inactive range is suppressed. A record starting before it is kept.

Keep the reference graph's current input order to its stable sort by line
and starting byte. Start with Markdown links and images, then HTML anchors,
images, video, audio, sources, iframes, scripts, link tags, and meta tags.
Emit each style block's CSS imports and font references in their existing
order before the style block records. This preserves output even when two
records share a location.

Use the same collector in Darkmatter's two composition link stages,
one that resolves links before transclusion and one that normalizes them
afterward. Each takes its existing eight HTML tag groups in its own existing
order (link tags before scripts) and passes the inactive ranges to both
Markdown-native readers. Share the scan within each stage because composition
can change the text between stages. Keep the one-kind accessors used by
callers that request only one kind of HTML reference.
[Link resolution](darkmatter/lib/src/markdown/compose/link_resolve.rs),
[Link normalization](darkmatter/lib/src/markdown/compose/link_normalization.rs)

### Use pulldown-cmark for the HTML nodes

**Author ruling, December 4, 2026.** Use pulldown-cmark to find HTML nodes.
With one scan, the existing parser brought the cold index down to 22
CPU-seconds and the large-document keystroke to 45 ms. The pulldown-cmark
prototype brought those to about 4 CPU-seconds and 22 ms, with identical
reference records on 7,290 repository documents. The tests cover common
edge cases, and parser differences can still occur on other inputs.
[Parser comparison and measurements](./spikes/S2-one-pass-html-extraction.md)

Use pulldown-cmark's offset events with tables, strikethrough, task lists,
and footnotes enabled for this HTML pass. Treat the text events between
`Start(HtmlBlock)` and `End(HtmlBlock)` as one node, with the same leading
indent and trailing line-end boundaries as today. Treat a standalone
`InlineHtml` or `Html` event as its own node. The Darkmatter library's
[`visit_html_elements`](darkmatter/lib/src/markdown/reference/html.rs)
continues to decide which elements are active, where a raw-text body
ends, and which ranges are inactive across nodes.

**Reader's note.** The prototype derived the end of a block from the length
of its joined event text. In a multiline block quote, the event text can
omit `> ` on continuation lines, so that length can put the end too early
in the original document. Derive boundaries from the original input using
the event offsets and the existing source mapping. Preserve byte offsets,
line numbers, and UTF-8 boundaries with quote or list prefixes and CRLF
line endings. Composition uses those offsets to mask raw-text bodies and
rewrite destinations, so matching the extracted URLs alone is insufficient.
[Prototype parser adapter](./spikes/prototype.patch)

### Verify the parser change separately

1. Capture the current behavior in a small fixture before switching parsers.
   Check the complete records, including order, spans, IDs, and attributes.
   Cover multiple tags in one node, multiline tags, multiline quoted or
   listed HTML blocks with CRLF and non-ASCII text, tables, footnotes,
   and raw-text bodies spanning nodes and paragraphs. Include a closing tag
   in a code span that must not close a raw-text body and a reference after
   the real closer that must still be found.
2. Land the shared traversal and range reuse as a distinct reviewable step
   on the existing parser. A work-counter test must observe one HTML parse
   for an input containing HTML alongside Markdown links and images, and
   zero for an input with no `<`.
3. Switch the HTML node source and rerun the same checks. Keep the CLI's
   recorded reference reports byte-identical. Also verify the original
   source slices, raw-text masking, and composition output for the edge
   cases, including a relative destination in active HTML that must be
   rewritten and a tag inside a raw-text body that must be left alone.
   Correct differences in the adapter. Equivalent records allow existing
   editor indexes to remain valid. If a mismatch requires changing public
   behavior, record the input and both outputs and ask the author to decide
   how to handle the difference and existing indexes.
   [CLI reference report tests](darkmatter/cli/tests/l1/reference_report_baselines.rs)

## Borrow frontmatter definitions during editor analysis

DMLS checks the schema for each authored frontmatter key to decide which
values contain schema declarations. [`def_at_path`](darkmatter/dmls/src/overlay/schema.rs)
currently copies the root property shape for every entry, copies each
ancestor's inline object, and returns an owned leaf definition.

Read the root and any single inline object in place. Continue merging the
properties of multiple inline alternatives in their current order, including
how overlapping definitions are combined. Open recursive references one
level per path step through the existing definition lookup. Give the caller
a reference scoped to the walk so it can determine the value's schema kind
and whether it is a schema table while a temporary merge is still alive.
Keep the existing handling of missing keys, non-object ancestors, and
literal keys containing dots.

Add a focused test that confirms a root or single-object lookup reads the
original definition. Check the editor's classification for a union with
overlapping properties that must retain the contributions from both arms,
and for a recursive definition reached after a merge. The other frontmatter
lookup serves a different caller
and follows only the first inline alternative. Keep its behavior.
[Separate completion lookup](darkmatter/dmls/src/providers/frontmatter.rs),
[Schema lookup measurements](./spikes/S4-borrow-in-def-at-path.md)

The measured cost of rebuilding the editor's analysis for a request fell
from 12–26 ms to 1–2 ms on the lifecycle document. That answers the review's
question about whether the rebuild justifies caching an entire analysis per
document version. Drop the proposed follow-up measurement.

## What done looks like

Run `just test`, `just lint`, and `just user-event-catalog --check` from
`darkmatter/`. Run the Claudine library and CLI tests affected by the shared
inventory, including the existing lifecycle artifact and `claudine errors`
checks. The work-counter tests and output comparisons are the regression
checks. Keep them independent of machine speed. The supported environments
are macOS, Linux, native Windows, and WSL2, as covered by the repository's
normal verification.

Take a quick release-build sample of the implementation on the review's
Linux host using the existing scenarios. Compare to the draft's existing
targets below as a local check on the prototypes' gains. The memory
measure here is for the tiny workspace, while the memory figures in the
opening table are for sessions in this repository.
[Measurement scripts and fixtures](./spikes/README.md)

| Existing measure | Local target | Before |
| --- | --- | --- |
| First diagnostics, tiny workspace | 120 ms | 700 ms |
| Resident memory after the first document, tiny workspace | 90 MB | 232 MB |
| Keystroke, tiny workspace | 3.5 ms | 4.7 ms |
| Cold index, this repository | 8 CPU-seconds | 153 CPU-seconds |
| Keystroke, 89 KB document | 30 ms | 140 ms |
| Completion and semantic tokens, lifecycle document | 6 ms each | 27 ms and 14 ms |

## Outside this fix

- **Private schema copies in open documents.** The heap profile attributes
  about 2 MB per document to private schema trees, lowered JSON, and
  validators, out of about 3.6 MB attributed per document overall.
  Sharing effective schemas would change their ownership.
  [Heap profile](./spikes/S3-heap-attribution.md)
- **Refreshing open documents and combining queued edits.** These remain
  separate from making each refresh cheaper.
- **Memory the allocator retains after indexing.** The measured drop came
  from avoiding repeated parses. Platform-specific allocator tuning is
  outside this fix.
- **A timed benchmark in CI and changes to the template authoring format.**

## Documentation and skills to update

- Describe the detail accessor and full preparation in the Darkmatter
  [user-event guide](darkmatter/docs/errors/user-events.md). Keep the
  example of authoring a guarded `err.detail` read.
- In the [DMLS indexing guide](darkmatter/docs/lsp/indexing.md), describe
  the shared HTML scan and how it preserves source locations for editor
  actions. Keep the scope clear because indexing also does other parsing.
- Record the shared accessors and the lifetime rules in the Darkmatter
  repo skills. [Darkmatter skill](.claude/skills/darkmatter/SKILL.md),
  [DMLS skill reference](.claude/skills/darkmatter/dmls.md)

## Open Questions

All design decisions needed for implementation are recorded above.