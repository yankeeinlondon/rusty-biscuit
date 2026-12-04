---
kind: fix
created: 2026-12-04
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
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
---

# DMLS hot paths: three functions that cost most of the time and memory

## Why this exists

The DMLS performance review of 2026-12-04 (`2026-12-04-dmls-perf`, under
`darkmatter/reviews/`) found six problems and proposed twelve spikes. This
spec covers the first four spikes, which were run the same day. Their
findings are in [spikes/](./spikes/README.md).

Three defects account for most of what the review measured, and each is one
function doing work it does not need to repeat:

| Defect | Where | What a user sees today |
| --- | --- | --- |
| Opening any document prepares all 153 user-event message templates | `darkmatter` library, reached from DMLS | The first diagnostics take 0.7–1.0 s and the server holds 165 MB it never frees |
| Collecting a document's references parses it twelve times | `darkmatter` library, used by DMLS and `md` | A keystroke in a large document takes 140 ms; indexing this repository takes 153 CPU-seconds |
| Looking up the schema of a frontmatter entry copies the whole schema first | DMLS | Completion in a lifecycle document takes 27 ms, of which 26 ms is copying |

With prototypes of all three fixes in one build:

| Measure (release build, this repository) | Today | With the three fixes |
| --- | --- | --- |
| First diagnostics, 14-line document in an empty repository | 700 ms | 60–90 ms |
| First diagnostics, lifecycle document | 800 ms | 146 ms |
| Resident memory after the first document | 270 MB | 107 MB |
| Resident memory after the index build | 790–820 MB | 284 MB |
| Cold index of 7,173 Markdown files | 153 CPU-s, 19 s wall | 4 CPU-s, 1.7 s wall |
| Keystroke, 89 KB document | 140 ms | 18 ms |
| Keystroke, lifecycle document | 46 ms | 17 ms |
| Completion, lifecycle document | 27 ms | 3.3 ms |
| Semantic tokens, lifecycle document | 14 ms | 2.4 ms |
| 325 DMLS unit tests, wall time | 41 s | 7.3 s |

"Lifecycle document" is `prompts/_implement/implement-plan.md` (22 KB, 150
frontmatter lines, Claudine's lifecycle schema). The 89 KB document is
`darkmatter/docs/lsp/indexing.md`.

## The rule behind all three: share, do not copy

Each defect has the same shape. A value that is built once and never changes
(a prepared template, a parsed document, a schema) is rebuilt or deep-copied
by every reader. The fix in each case is to hand readers a reference to the
one value.

This spec applies that rule in the three places the spikes measured, and
states it so reviewers can hold later work to it:

- **A function that only reads takes a reference and returns a reference.**
  It does not clone its input to get an owned value it can walk, and it does
  not return a fresh copy of something that already exists.
- **A value computed from compiled-in data is computed once per process**,
  not once per document or per request.
- **A value many documents share is held once and referenced** (`Arc`), not
  copied into each document's state.

The heap profile in [spike S3](./spikes/S3-heap-attribution.md) shows the rule
has more to give. Every open document holds about 3.6 MB of private copies of
schema shapes, schema JSON, and compiled validators that most open documents
could share. That is recorded under [What this does not
cover](#what-this-does-not-cover) as the next piece of work, not done here.

## Change 1: stop preparing the whole catalog to open a document

### What happens today

A *user-event template* is one of 153 Markdown files under
`darkmatter/user-events/`, compiled into the library. Each declares the
`detail` fields of one class of error or warning and the message text for it.
*Preparing* a template parses it, compiles two schemas (the detail schema and
a larger "facts" schema that wraps it), checks its example, and parses its
message expressions.

When DMLS opens a document it decides which host the document belongs to
(`select_host`). That builds the host's table of error codes, so it can
complete and check `err.code` and `err.detail.*` in a lifecycle `failure`
event. Building the table calls
[`builtin_error_codes`](darkmatter/lib/src/lifecycle/host_profile.rs), which asks
for the fully prepared catalog of all 153 templates. It does this for every
document, including the great majority that have no lifecycle at all.

Three facts from [spike S1](./spikes/S1-catalog-off-the-open-path.md) shape
the fix:

- The table needs each template's **detail declaration** (the field names and
  their types). It needs nothing else from the template.
- 70% of preparing a template is building the facts schema, which this path
  never reads.
- The 153 templates contain only **14 distinct** detail declarations. Most
  repeat one shared 64-field block.

### What changes

**1a. A detail-only accessor in the library.** `user_events::catalog` gains a
public function that returns, for a classification, the detail declaration of
the template it selects: the field names in declared order and the prepared
detail schema. It prepares nothing else. It is memoized per template, and
templates whose `$schema.detail` text is identical share one prepared schema.
It returns references into that process-wide store.

**1b. The full catalog shares too.** Preparing a whole template
(`PreparedTemplate`) reuses the detail schema, facts schema, and facts shape
already prepared for an identical detail declaration. This is for the callers
that really need the full catalog: the verifier (`just user-event-catalog`),
`claudine errors`, an editor session on an `event.md` template, and every test
that calls `embedded_catalog()`. Measured: 610 ms to 96 ms, and about 165 MB
to about 40 MB.

**1c. `builtin_error_codes` uses 1a and computes once.** It reads detail
names through the new accessor, builds each built-in host's table once per
process, and returns a reference to it. Today it returns a new map of about
9,700 strings on every call. Its three callers (DMLS, `claudine errors`,
`lifecycle_artifact_with_errors`) change to borrow.

**1d. DMLS builds a host's code table once.** `KnownCodes::builtin(host)`
returns one shared table per built-in host when no sequence states apply.
Today it is rebuilt for every document on every keystroke; sharing it took a
keystroke in a small document from 4.7 ms to 2.7 ms. DMLS reads typed detail
fields through 1a and no longer calls `embedded_catalog()` on any path that
opening or editing an ordinary document reaches.

**1e. A check that fails if this comes back.** A work counter records each
full template preparation. A DMLS test opens a document with no lifecycle and
one with a lifecycle `failure` event that reads `err.detail`, and asserts
that no full template was prepared. The regression this spec fixes landed
without any test failing; this is the test that would have failed.

### What must stay true

- The detail schema 1a returns is the one full preparation produces. The
  spike compared the lowered JSON Schema for all 167 active classifications
  and found them equal; the implementation keeps that comparison as a test.
- A template whose detail declaration is invalid is still refused by the
  required verifier. 1a may skip the declaration checks that only the
  verifier needs, because it reads only compiled-in templates the verifier
  has passed.
- Sharing is keyed on the declaration's content, so two templates share only
  when their declarations are identical.

### Note for the implementer

The spike was built on commit `a27d291b2`. The worktree held uncommitted
changes to `darkmatter/dmls/src/overlay/error_codes.rs` that day which replace
the function the prototype patched (`template_detail` now returns the
template's `SimplifiedSchema` for an `EventTypeCatalog`). The accessor in 1a
returns exactly that type, so the change is the same one line there; apply it
to the code as it stands.

## Change 2: collect a document's references in one pass

### What happens today

`extract_all_references`
([graph.rs](darkmatter/lib/src/markdown/reference/graph.rs)) finds every link,
image, script, stylesheet, and similar reference in a Markdown document. DMLS
calls it for every file it indexes and for the edited document on every
keystroke; `md`'s reference graph calls it too.

It calls ten extractors for HTML tags, one per tag kind. Each one parses the
whole document into a Markdown syntax tree to find the HTML in it. The two
extractors for Markdown-native links and images then each parse it again to
learn which ranges sit inside a `<script>` or `<style>` body. That is up to
twelve full parses of the same text, with the slowest parser in the library.

```mermaid
flowchart LR
    subgraph today["Today: up to 12 parses"]
        D1[document] --> A1["&lt;a&gt; pass"] & A2["&lt;img&gt; pass"] & A3["... 8 more"] & A4["links: inert ranges"] & A5["images: inert ranges"]
    end
    subgraph after["After: 1 pass for HTML"]
        D2[document] --> N[HTML nodes] --> V["one visit:<br/>all 10 classifiers<br/>+ inert ranges"]
        V --> L["links and images<br/>reuse the ranges"]
    end
```

### What changes

**2a. One traversal.** `reference/html.rs` gains one function that visits the
document's HTML elements once and applies every requested classifier to each
element. It returns each classifier's records as a separate group, in the
order the classifiers were given, together with the inert ranges the visit
found. A document with no `<` returns at once without parsing.

**2b. The same record order.** `extract_all_references` appends the groups in
today's order (anchors, images, video, audio, source, iframe, script, link,
meta, then style blocks and what their CSS references) before its final sort.
That sort is stable, so records on the same line and offset keep today's
relative order and every consumer sees byte-identical output.

**2c. Markdown links and images reuse the inert ranges** from 2a instead of
computing them again.

**2d. Composition uses the same function.** `compose/link_resolve.rs` and
`compose/link_normalization.rs` each call eight of the per-kind extractors,
so composition repeats the same parse eight times at each of those two
stages. They move to 2a. This was not measured. The per-kind functions stay only where a caller wants one kind
(`reference/meta.rs`, the style, script, and link accessors on `Markdown`).

**2e. The HTML nodes come from pulldown-cmark.** `visit_html_elements` takes
its nodes from one pulldown-cmark pass instead of the syntax-tree parser. See
[Decided: pulldown-cmark finds the HTML
nodes](#decided-pulldown-cmark-finds-the-html-nodes) for the mapping, the
reason, and the order the work lands in.

**2f. Checks.**

- A work counter for "document parsed to find HTML nodes", and a test that
  one `extract_all_references` call records at most one.
- A test over a fixture set of documents that the reference records equal a
  stored expectation, covering the shapes `reference/html.rs` documents:
  several tags in one node, a tag spanning lines, a raw-text element spanning
  nodes and paragraphs, HTML inside a block quote and a list item, `\r\n`
  line ends, HTML in a table cell, and a closing tag inside a code span.
- `cli/tests/fixtures/reference_baselines/` stays byte-identical.

### What must stay true

- The records, their order, their spans, and their line numbers do not
  change. The spike compared old and new output for all 7,290 Markdown files
  in this repository and found no difference in any variant.
- `visit_html_elements` remains the one place that decides what is an active
  HTML element and what is inert. The change is how often it runs and where
  its nodes come from, not what it decides.

## Change 3: look up a frontmatter entry's schema without copying the schema

### What happens today

To colour and complete frontmatter, DMLS finds the schema definition for each
entry (`frontmatter_authoring` in
[overlay/schema.rs](darkmatter/dmls/src/overlay/schema.rs)). For each of the
document's entries it calls `def_at_path`, whose first statement copies the
entire root schema, and which copies again at each parent key. A lifecycle
document has 150 entries under a large schema, and this runs every time the
document's overlay is built, which is once or twice per request.

### What changes

`def_at_path` in `overlay/schema.rs` reads in place:

- the root schema is borrowed;
- a parent key with one inline-object alternative is borrowed;
- a parent key with several inline-object alternatives is merged into a new
  shape, as today, because the merged shape does not exist anywhere to borrow;
- the caller reads the definition through a reference and copies nothing.

The answer is the same by construction: merging a single shape copies its
properties and nothing else, and only the properties are read.

A unit test covers the three cases (one alternative, several alternatives
whose properties differ, a recursive reference opened through the definition
table) and asserts the same definition as before.

[Spike S4](./spikes/S4-borrow-in-def-at-path.md): the server's own
overlay-build time for the lifecycle document went from 12–26 ms to 1–2 ms.

### A consequence for later work

The review's sixth finding was that the overlay is rebuilt for every request,
and it proposed a per-version cache (its spike S7). At 1–2 ms per rebuild that
cache is no longer worth its invalidation rules. It should be re-measured
after this lands and probably dropped.

## Decided: pulldown-cmark finds the HTML nodes

**Ruling (author, 2026-12-04): use pulldown-cmark.**

**Context.** Change 2 needs the list of HTML nodes in a document: each node's
text, where it starts and ends, and its line. Today that list comes from the
`markdown` crate's syntax-tree parser. The same module already uses a second
Markdown parser, pulldown-cmark, to find Markdown links and images. The two
implement the same specification, but they are separate code and could split
unusual HTML differently.

**What was weighed.**

| | pulldown-cmark (chosen) | Syntax-tree parser, run once |
| --- | --- | --- |
| Cold index, this repository | 4 CPU-s | 22 CPU-s |
| Keystroke, 89 KB document | 22 ms | 45 ms |
| Peak memory while indexing | 111 MB | not read (568 MB today) |
| Risk of different records | An HTML shape outside this repository and the tests | None |

Keeping the syntax-tree parser would have missed the review's 30 ms keystroke
target and left 85% of the remaining indexing time in one parse. The evidence
for pulldown-cmark is identical records for all 7,290 Markdown files here, and
the 714 selected library unit tests, including `reference/html.rs`'s own edge
cases, passing with it.

**The mapping** (from [spike S2](./spikes/S2-one-pass-html-extraction.md)):

- An HTML block (`Start(HtmlBlock)` to `End(HtmlBlock)`) is one node: the
  block's `Html` event texts joined, trailing line ends removed, starting at
  the block's first non-blank byte.
- An `InlineHtml` event, or an `Html` event outside a block, is one node with
  the event's own span.
- Options: tables, strikethrough, task lists, footnotes.

**What it also changes.** `inert_ranges` and `blank_raw_text_bodies` go
through `visit_html_elements`, so composition's HTML handling
(`markdown/mod.rs`, `markdown/inline_html.rs`) changes parser with it. Their
tests are part of this change's verification.

**The order the work lands in.** The parser switch is the only step that can
change output, so it is isolated:

1. 2a–2d on the existing syntax-tree parser. Output cannot change.
2. The fixture test in 2f, first seen passing on the syntax-tree parser.
3. The node source switched to pulldown-cmark, as its own commit, with the
   fixture test and the pinned reference baselines unchanged.

If step 3 changes any record, the difference is a finding to report with the
document shape that caused it, not something to absorb by updating the
expectation.

## What done looks like

Measured on the review's host with the review's scripts, release build. Each
figure is a ceiling, set with headroom over what the prototype reached.

| Measure | Ceiling | Today |
| --- | --- | --- |
| First diagnostics, tiny workspace | 120 ms | 700 ms |
| Resident memory after the first document, tiny workspace | 90 MB | 232 MB |
| Keystroke, tiny workspace | 3.5 ms | 4.7 ms |
| Cold index, this repository | 8 CPU-s | 153 CPU-s |
| Keystroke, 89 KB document | 30 ms | 140 ms |
| Completion and semantic tokens, lifecycle document | 6 ms | 27 ms, 14 ms |

And, independent of any host:

- the three new tests (1e, 2f, change 3) pass, and the catalog-preparation
  test fails when 1c or 1d is reverted;
- `just test` and `just lint` pass in `darkmatter/`, and Claudine's tests
  pass, since `builtin_error_codes` changes its return type;
- reference output is byte-identical where it is pinned.

Every package must build and pass on macOS, Linux, and Windows. Nothing here
is platform-specific, but none of it was measured off Linux.

## What this does not cover

- **Per-document schema copies.** About 3.6 MB of live memory per open
  document, mostly private copies of shared schema data
  ([spike S3](./spikes/S3-heap-attribution.md)). Same rule, larger change: it
  alters who owns the effective schema. It deserves its own spec.
- **Refreshing every open document on every keystroke, and coalescing queued
  changes** (the review's findings 4 and 5). Unchanged here. They are now the
  largest remaining keystroke costs and should be re-measured on top of this
  work before being designed.
- **Memory the allocator keeps after an index build.** Change 2 removes most
  of it (resident 790 MB to 284 MB). Trimming or limiting allocator arenas is
  Linux-only and is not proposed.
- **A performance benchmark in CI** (the review's spike S8). The tests in this
  spec catch these three regressions by counting work, not by timing.
- **The 14 repeated detail declarations.** Change 1 makes the repetition
  cheap. Whether templates should stop repeating the block is a question for
  the catalog's own design.
- **Unifying the two `def_at_path` functions.** DMLS has a second one in
  `providers/frontmatter.rs` that follows only the first alternative. They
  answer different questions.

## Documentation and skills to update

- `darkmatter/docs/errors/user-events.md`: say that a reader which needs only
  a class's detail fields uses the detail accessor, and that full preparation
  is for verification and message rendering.
- `darkmatter/docs/lsp/indexing.md`: its account of what indexing a file
  costs, if it describes the reference pass.
- `.claude/skills/darkmatter/SKILL.md` (the user-events row) and
  `.claude/skills/darkmatter/dmls.md`: the detail accessor, the one-pass
  reference function as the only way to collect HTML references of several
  kinds, and the share-do-not-copy rule.
- `darkmatter/docs/dependencies.md` needs no change: no crate is added or
  removed: pulldown-cmark is already a dependency of the library.
