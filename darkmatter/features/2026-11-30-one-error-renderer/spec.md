---
kind: feature
created: 2026-11-30
status: draft-spec
area: darkmatter
needs-rulings: false
reviewed: false
review-iterations: 0
related:
    - 2026-11-22-better-errors-and-dry-run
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

# One renderer for author-facing errors

## Problem

A document author who makes a mistake sees one of four unrelated output
styles, depending on which command they ran and whether they passed
`--dry-run`:

| Style | Where it appears today |
|---|---|
| Finding rows (`✗ … / at file:line:col / hint: …`) | `md compose` reference failures, every Claudine `--dry-run` |
| A `⤫ MarkdownError: …` / `⤫ PageBlockError: …` / `⤫ CompositionError: …` box | every other `md` failure, every real Claudine run |
| A one-line `⚠ …` status | `md compose` warnings on a successful run |
| JSON records | `md compose --output json`, `claudine … --dry-run --json` |

The same mistake reads differently in each, so an improvement made in one
style does not reach the others. Two facts make this cheap to fix in
Darkmatter and necessary to fix in Claudine:

- **Darkmatter already has the records.** Every `md` failure is projected to
  coded `Diagnostic` records (`failure_diagnostics` in
  `darkmatter/cli/src/output/report.rs`, built on `error_diagnostics` in
  `darkmatter/lib/src/markdown/compose/report_diagnostics.rs`). JSON output
  prints them. Plain output ignores them and draws a box from the error's
  `BlockError` implementation instead.
- **Claudine writes most document errors twice.** A real run renders a
  `CompositionError` through its `StatusBlock` bodies
  (`claudine/lib/src/composition/error/render/`). The dry run separately
  rewrites the same errors into finding rows inside
  `claudine/cli/src/commands/document_check/`, sometimes with different words.
  A fix to one message leaves the other copy unchanged.

`2026-11-22-better-errors-and-dry-run` set a goal that "terminal commands
share report rendering" and, in its message standard, also kept
"`StatusBlock` with a `Vec<Prose>` body" as the rendering convention. Its
"never the standard error report" rule applied only under `--dry-run`. This
spec replaces that convention: a real run and a dry run render a document
problem the same way.

## Summary

Every author-facing problem — an error or a warning about a document — is
rendered by one renderer, Darkmatter's `FindingReport::render_human`, from
one projection of the error into `Diagnostic` records. Plain output renders
those records and JSON serializes them, so the two forms cannot disagree.

```mermaid
flowchart LR
    E[typed error or warning] --> P[one projection<br/>Vec&lt;Diagnostic&gt;]
    P --> H[FindingReport::render_human<br/>plain text]
    P --> J[serde<br/>JSON]
```

This spec changes **where messages are rendered, not what they say.** Each
message keeps its current text, code, severity, location, and hint. Better
wording is the next spec's work (see [What comes next](#what-comes-next)).

## Before and after

The examples use the files shown and are run from their directory.

### A broken expression in `md compose`

```markdown
---
name: World
---
Hello {{ upper(name }}.
```

Before (excerpt):

```text
⤫ MarkdownError: interpolation failed
┃
┃ A document expression failed to evaluate `upper(name`:
┃
┃ parse error: Expected ')', found '<EOF>' at position 10
┃
┃ Defined in:
┃
┃ /home/me/notes/e.md
┃
┃ Expression at line: 4, column: 7
┃ …
```

After:

```text
e.md
  ✗ interpolation of `upper(name` failed: parse error: Expected ')', found
    '<EOF>' at position 10
      at e.md:4:7
      4 │ Hello {{ upper(name }}.
        │       ^
      hint: review the expression and the values it references
```

The message and hint are the record `--output json` already reports for
this file (`dm.expression.parse_failure`). Only the presentation changes.

### A warning on a successful `md compose`

```markdown
---
name: World
---
Hello {{ nmae }}.
```

Before, on one line:

```text
⚠ `nmae` at /home/me/notes/d.md:4 is an undeclared document property (…)
```

After: the composed document on stdout as today, and on stderr the
`dm.expression.undeclared_property` record as a `⚠` finding row under
`d.md`, with `at d.md:4` and the excerpt line. The message text still
names the absolute path; correcting that is wording, not rendering.

### The same parse error in a real Claudine run

Today `claudine compose e.md` renders the failure with a `⤫ CompositionError`
box, and `claudine compose e.md --dry-run` renders it as a finding row with
different surrounding text. After Phase 2, the real run prints the same
finding rows the dry run prints for that failure, followed by the exit
status a real run uses today.

## Rules

### R1. One renderer

`FindingReport::render_human` is the only human renderer for a document
problem in `md` and `claudine`. That covers:

- a failure that stops a real run,
- warnings printed on a successful run,
- a preflight report and a dry-run report (already the case).

A problem with no document subject keeps its current rendering. That means
command-line usage errors (clap), provider runtime errors (`provider.*`), and
Claudine configuration errors, whose output `2026-11-22-claudine-doctor`
owns.

### R2. One projection per error

Each typed error has one function that turns it into `Diagnostic` records:

- **Darkmatter:** the existing `error_diagnostics` / `failure_diagnostics` and
  `warning_diagnostics`. No second projection is added.
- **Claudine (new in Phase 2):** one library function that projects a
  `CompositionError` to records, selecting through the existing
  `select_effective_diagnostic` so the rendered cause is the one
  `err.code` reports. `document_check` calls it instead of its own per-variant
  rewrites, and a real run renders its output.

Plain and JSON output render the same records. A message is never assembled
separately for plain output.

### R3. The excerpt

When a record's position is proven, meaning its source is on disk at a known
line, the row shows that one source line and a caret under the column,
between `at …` and `hint:`. When the position is not proven, the row shows
no excerpt, as the current message standard requires.

The renderer never reads a file. The projection attaches the excerpt line
from the source text the error already holds; the box's `SourceContext`
excerpt comes from the same text today. When the projection does not have the
text (stdin input that was not retained, a supplied value), it attaches none.
In this spec the excerpt is not serialized, so JSON output is unchanged.

### R4. What does not change

- **Exit status** of every command.
- **Codes and lifecycle identity:** every `dm.*` and `composition.*` code,
  and what a lifecycle `failure` handler reads from `err.*`.
- **JSON output**, field for field.
- **Message text, location, and hint** of every record. A record whose
  message is weak today renders the same weak message as a row.
- **Which problems are detected.** No check is added or removed, and no
  stop point moves.

### R5. What is removed

- `md`'s top-level box rendering for document errors (`main.rs` handling
  through `as_darkmatter_block_error`) and the `⚠` single-line warning path
  in `md compose` (`warning_rows`, `render_reference_warnings`).
- Claudine's `StatusBlock` bodies for every `CompositionError` variant that
  the Phase 2 projection covers, and `document_check`'s per-variant message
  rewrites.
- A `BlockError` implementation in either crate that no longer has a caller.

Nothing is deprecated or kept for compatibility. There are no external users.

## Phases

### Phase 1 — Darkmatter (`md`)

1. Add the excerpt (R3) to `Diagnostic` and to `FindingReport::render_human`,
   attached by the projections that hold source text.
2. Plain-output failures of `md` commands render `failure_diagnostics(error)`
   through `FindingReport` under a subject for the document.
3. `md compose` warnings on a successful run render as finding rows.
4. Remove the box and `⚠` paths for document problems (R5). Update the
   snapshots that recorded them.
5. Add the `md` half of the [acceptance corpus](#acceptance-corpus).

Phase 1 is complete and useful on its own: `md` output no longer has a
second style.

### Phase 2 — Claudine

1. Add the single `CompositionError` projection (R2) to the Claudine library.
2. Switch `document_check` to it, deleting the per-variant rewrites.
3. A real `claudine compose`, `inline-compose`, or `sequence` failure about a
   document renders the projection through `FindingReport`. Its typed error
   and exit status are unchanged.
4. Delete the `StatusBlock` bodies the projection replaced, and any
   `BlockError` implementations left without a caller.
5. Add the Claudine half of the acceptance corpus.

## Acceptance corpus

A fixed set of common authoring mistakes, each a small fixture with a
plain-text snapshot. It is the acceptance test for this spec and the baseline
the wording spec improves.

| # | Mistake | `md compose` | `claudine compose` (real and `--dry-run`) | `claudine sequence` (real and `--dry-run`) |
|---|---|---|---|---|
| 1 | Undeclared property typo (`nmae` for `name`, as above) | ✓ | ✓ | |
| 2 | Expression parse error (an unclosed call, as above) | ✓ | ✓ | |
| 3 | Missing `::file` target | ✓ | ✓ | |
| 4 | Missing `prologue:` target | ✓ | ✓ | |
| 5 | Frontmatter YAML syntax error | ✓ | ✓ | |
| 6 | Unterminated `::block` | ✓ | ✓ | |
| 7 | Invalid `when=` expression on `::block` | ✓ | ✓ | |
| 8 | Required `$schema` input not supplied | ✓ | ✓ | |
| 9 | `$schema` type mismatch | ✓ | ✓ | |
| 10 | Sequence prompt file missing | | | ✓ |
| 11 | Misspelled `with:` key for a required input | | | ✓ |
| 12 | Sequence step missing `name` | | | ✓ |

Each snapshot records what the author sees today through the new renderer,
including weak wording. The corpus asserts:

1. **One style.** No snapshot contains a `⤫` box or a single-line `⚠`
   status for a document problem.
2. **Real equals dry.** For each problem a real Claudine run reports, its
   finding rows are identical to the dry run's rows for the same problem.
   The dry run's heading, preview, and summary lines are excluded from the
   comparison. Where a real run does not report the problem at all (cases 1
   and 9 today: it launches the provider), the snapshot records that, and the
   difference belongs to the follow-up on agreement between `md` and Claudine.
3. **Plain equals JSON.** Each row's code, message, location, and hint equal
   the JSON record for the same fixture.

The corpus is Level 1 and uses the fake provider for real Claudine runs.

The fixtures are in `./corpus/`. `./corpus/gallery.py` runs every case
through every route and writes `./corpus/gallery.md`, one page with a grid of
the style and exit status per route followed by every output, so a change
to any of the three specs shows as a diff of that page. Phase 1 moves the
fixtures into the test suites; the gallery stays as the author's view.

## Documentation to update

- `darkmatter/docs/errors/README.md` and
  `darkmatter/docs/errors/message-standard.md`: author-facing problems are
  rendered as finding rows with the excerpt rule. The `StatusBlock` guidance
  remains for non-document errors only.
- `claudine/docs/topics/error-architecture.md`: one projection, rendered by
  `FindingReport` for real and dry runs; `StatusBlock` for the R1 exceptions.
- Any `docs/` page or caller skill (`use-darkmatter`, `use-claudine`) that
  shows a `⤫` box as the output of a document error.

## Scope boundary for review

This spec is small on purpose. Its predecessor grew from a rendering and
dry-run change into a sweep of every diagnostic route. A review of this spec
judges:

- whether each document problem on the corpus and on the paths this spec
  changes renders through the one renderer from the one projection,
- whether real and dry output, and plain and JSON output, agree,
- whether R4's invariants hold.

The following are **not** findings against this spec. A review records them
for the follow-up specs:

- the wording, accuracy, or helpfulness of a message, hint, or location that
  this spec renders unchanged,
- which supplier or value a record attributes (provenance),
- duplicate or missing records that the projection produced before this spec,
- checks that do not exist yet ("did you mean", typo detection).

## What comes next

These are expected to follow. Each is its own small spec, created when this
one closes; the order of the second and third is the author's call:

1. **Wording for the corpus.** Improve the message, location, and hint of each
   corpus mistake, for example a "did you mean `name`?" suggestion for an
   undeclared property, the `topc` typo for a missing required input, a
   launch-relative path in place of an absolute one, and a parse error in the
   author's terms instead of the parser's position. The corpus snapshots
   become the before and after.
2. **Effective values recorded once.** After every supplier, including
   `initialize`, has run, build one record per frontmatter key: the value,
   who supplied it, and where it was written. Pass it to reference checking,
   approval, composition, and Claudine preflight in place of their own
   lookups. This includes a defect reported in review 24 of
   `2026-11-22-better-errors-and-dry-run` and not yet reproduced
   independently: lifecycle reference checks in `md compose` run before
   `initialize` values are applied.
3. **`md` and Claudine agree about a mistake.** The 2026-11-30 gallery shows
   the same document judged differently:
    - A `$schema` type mismatch (case 9) fails `md compose` with
      `dm.schema.type_mismatch`. A real `claudine compose` drops the value
      with a `warning:` line and launches the provider with the prompt
      "Write  paragraphs.". The dry run reports `composition.optional_dropped`.
    - A missing required input (case 8) is `dm.schema.missing_required` in
      `md` and `composition.missing_properties` in Claudine.
    - A sequence step without `name` (case 12) carries the catch-all
      `composition.failed` in dry-run JSON.

   This changes severity, codes, and exit status, so it is neither rendering
   nor wording, and it is its own spec.

## Decisions

- **One spec with two phases** (2026-11-30, author). Phase 1 can ship and be
  reviewed alone.
- **The excerpt is one line and a caret** (2026-11-30, author), shown only
  for a proven position.
- **The renderer swap does not change wording** (2026-11-30). This keeps the
  change reviewable and gives the wording spec a clean baseline.
