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
share report rendering", but its "never the standard error report" rule
applied only under `--dry-run`, so a real run and a dry run still draw the
same problem differently. This spec makes them the same.

## Summary

Every author-facing problem, an error or a warning about a document, is drawn
by one renderer as one **log entry**, from one projection of the error into
`Diagnostic` records. Plain output renders those records and JSON serializes
them, so the two forms cannot disagree.

A log entry is the frame `2026-11-30-log-entries` designs: a colored
rectangle, a title line, and a body beside a bar of the same color, built on
biscuit-terminal's `StatusBlock`. This spec is that design's first step
(slice 0): it puts every document problem through one route, in the final
frame, **with today's words**. The log-entries slices then change what the
entry says (classification, record, templates) behind the same route.

```mermaid
flowchart LR
    E[typed error or warning] --> P[one projection<br/>Vec&lt;Diagnostic&gt;]
    P --> H[log entry<br/>StatusBlock, rectangle marker]
    P --> J[serde<br/>JSON]
```

This spec changes **where and how problems are drawn, not what they say.**
Each record keeps its current code, severity, message, location, and hint.

## Before and after

The examples use the files shown and are run from their directory. The
entries are shown without color; on a color terminal the rectangle and bar are
red for an error and orange for a warning.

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
■ Error (dm.expression.parse_failure)
┃ interpolation of `upper(name` failed: parse error: Expected ')', found
┃ '<EOF>' at position 10
┃
┃ e.md:4:7
┃ 4 │ Hello {{ upper(name }}.
┃   │       ^
┃
┃ hint: review the expression and the values it references
```

The message and hint are the record `--output json` already reports for this
file. Only the presentation changes.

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

After: the composed document on stdout as today, and on stderr:

```text
■ Warning (dm.expression.undeclared_property)
┃ `nmae` at /home/me/notes/d.md:4 is an undeclared document property (…)
┃
┃ d.md:4
┃ 4 │ Hello {{ nmae }}.
```

The message text still names the absolute path; correcting that is wording,
not rendering.

### The same parse error in a real Claudine run

Today `claudine compose e.md` renders the failure with a `⤫ CompositionError`
box, and `claudine compose e.md --dry-run` renders it as a finding row with
different surrounding text. After Phase 2, both print the same entry as `md`
does above, and a real run then exits with the status it uses today.

## Rules

### R1. One renderer, one frame

One Darkmatter function draws a `Diagnostic` as a log entry. It is the only
human renderer for a document problem in `md` and `claudine`, covering:

- a failure that stops a real run,
- warnings printed on a successful run,
- each finding in a preflight report and a dry-run report. The report keeps
  its heading, preview, and summary lines; only the findings change from rows
  to entries.

The entry is a `StatusBlock`:

- **Marker:** a colored rectangle and a bar of the same color down the body,
  never an icon. `StatusBlock` draws a state icon in its header today
  (`⤫`, `⚠`), so this spec adds a rectangle-marker form to it. Other
  `StatusBlock` users keep their current header.
- **Title line:** the severity as a word (`Error`, `Warning`), then the code
  in parentheses. This is the slot where the log-entries design later puts
  the template's title and the classification.
- **Body**, in order: the message; the location (`file:line:column`, as much
  as is known); the excerpt (R3); the hint.
- **Plain output** (`NO_COLOR`, or not a terminal) keeps the same text and
  layout without color, so the severity word still tells an error from a
  warning.

Each problem is one entry, in the report's existing order. In `md compose`,
entries go to stderr so stdout holds only the composed document.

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
line, the entry shows that one source line and a caret under the column,
after the location. When the position is not proven, the entry shows no
excerpt, as the current message standard requires.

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
  message is weak today renders the same weak message in its entry.
- **Which problems are detected.** No check is added or removed, and no
  stop point moves.

### R5. What is removed

- `md`'s top-level box rendering for document errors (`main.rs` handling
  through `as_darkmatter_block_error`) and the `⚠` single-line warning path
  in `md compose` (`warning_rows`, `render_reference_warnings`).
- The finding-row drawing in `FindingReport::render_human` for document
  problems; it draws entries instead.
- Claudine's per-variant `StatusBlock` bodies for every `CompositionError`
  variant that the Phase 2 projection covers, and `document_check`'s
  per-variant message rewrites. `StatusBlock` itself stays: it is the frame.
- A `BlockError` implementation in either crate that no longer has a caller.

Nothing is deprecated or kept for compatibility. There are no external users.

## Phases

### Phase 1 — Darkmatter (`md`) and the frame

1. Add the rectangle-marker form to `StatusBlock` in biscuit-terminal.
2. Add the excerpt (R3) to `Diagnostic`, attached by the projections that
   hold source text.
3. Add the Darkmatter function that draws a `Diagnostic` as a log entry (R1),
   and use it in `FindingReport::render_human`.
4. Plain-output failures of `md` commands and `md compose` warnings on a
   successful run render through it.
5. Remove the box, `⚠`, and finding-row paths for document problems (R5).
   Update the snapshots that recorded them.
6. Add the `md` half of the [acceptance corpus](#acceptance-corpus).

Phase 1 is complete and useful on its own: `md` output has one style.

### Phase 2 — Claudine

1. Add the single `CompositionError` projection (R2) to the Claudine library.
2. Switch `document_check` to it, deleting the per-variant rewrites.
3. A real `claudine compose`, `inline-compose`, or `sequence` failure about a
   document renders the projection through the same entry renderer. Its typed
   error and exit status are unchanged.
4. Delete the per-variant `StatusBlock` bodies the projection replaced, and
   any `BlockError` implementations left without a caller.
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

1. **One style.** Every document problem is a log entry. No snapshot
   contains a `⤫` box, a single-line `⚠` status, or a finding row for a
   document problem, and no entry contains an icon.
2. **Real equals dry.** For each problem a real Claudine run reports, its
   entry is identical to the dry run's entry for the same problem.
   The dry run's heading, preview, and summary lines are excluded from the
   comparison. Where a real run does not report the problem at all (cases 1
   and 9 today: it launches the provider), the snapshot records that, and the
   difference belongs to the follow-up on agreement between `md` and Claudine.
3. **Plain equals JSON.** Each entry's code, severity, message, location,
   and hint equal the JSON record for the same fixture.

The corpus is Level 1 and uses the fake provider for real Claudine runs.

The fixtures are in `./corpus/`. `./corpus/gallery.py` runs every case
through every route and writes `./corpus/gallery.md`, one page with a grid of
the style and exit status per route followed by every output, so a change
to any of the follow-up specs shows as a diff of that page. Phase 1 moves the
fixtures into the test suites; the gallery stays as the author's view.

## Documentation to update

- `darkmatter/docs/errors/README.md` and
  `darkmatter/docs/errors/message-standard.md`: an author-facing problem is
  one log entry (marker, title line, body order, excerpt rule, no icons).
- `claudine/docs/topics/error-architecture.md`: one projection, drawn by the
  shared entry renderer for real and dry runs; `StatusBlock` with its current
  header for the R1 exceptions.
- biscuit-terminal's `StatusBlock` documentation: the rectangle-marker form.
- Any `docs/` page or caller skill (`use-darkmatter`, `use-claudine`) that
  shows a `⤫` box or a finding row as the output of a document error.

## Scope boundary for review

This spec is small on purpose. Its predecessor grew from a rendering and
dry-run change into a sweep of every diagnostic route. A review of this spec
judges:

- whether each document problem on the corpus and on the paths this spec
  changes is drawn as one entry, by the one renderer, from the one
  projection,
- whether real and dry output, and plain and JSON output, agree,
- whether R4's invariants hold.

The following are **not** findings against this spec. A review records them
for the follow-up specs:

- the wording, accuracy, or helpfulness of a message, hint, or location that
  this spec renders unchanged, and the title line's temporary content
  (severity and code),
- classifications, templates, timestamps, and log levels, which belong to
  `2026-11-30-log-entries`,
- which supplier or value a record attributes (provenance),
- duplicate or missing records that the projection produced before this spec,
- checks that do not exist yet ("did you mean", typo detection).

## What comes next

1. **`2026-11-30-log-entries`, slice 1 onward.** The classification, the
   user-event record, and Markdown templates replace each entry's code and
   words behind this spec's renderer: the title line gains the template's
   title and the classification, and the body becomes the template's message.
   The corpus snapshots become the before and after for each migrated type.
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
   nor wording, and it is its own spec. The log-entries classification gives
   each of these one code (`parameters/invalid-type`, `parameters/missing`,
   `sequence/missing`), which is where the two packages converge.

## Decisions

- **One spec with two phases** (2026-11-30, author). Phase 1 can ship and be
  reviewed alone.
- **The excerpt is one line and a caret** (2026-11-30, author), shown only
  for a proven position.
- **The renderer swap does not change wording** (2026-11-30). This keeps the
  change reviewable and gives the wording work a clean baseline.
- **Draw log entries, not finding rows** (2026-12-01, author). The draft
  moved every document problem to finding rows with icons; the
  `2026-11-30-log-entries` design rejects icons and builds on `StatusBlock`.
  Drawing the final frame now means each snapshot changes once, and the
  log-entries slices change only what an entry says.
