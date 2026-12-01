---
kind: feature
created: 2026-11-30
status: human-in-the-loop
area: darkmatter
needs-rulings: true
required-rulings:
    - Decide whether standalone validation and cleanup result rows join this renderer migration.
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-12-01"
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

The same authoring mistake can look different depending on the command and
whether the author is checking the document or running it.

| Style | Where it appears today |
|---|---|
| Finding rows (`✗ … / at file:line:col / hint: …`) | `md compose` reference failures, Claudine dry runs and some real sequence preflight failures |
| A `⤫ MarkdownError: …` / `⤫ PageBlockError: …` / `⤫ CompositionError: …` box | Expression and directive failures in `md compose` and real Claudine runs |
| A one-line `⚠ …` status or `warning:` line | Warnings in `md compose` and real Claudine runs, including runs that succeed |
| JSON records | `md compose --output json`, `claudine … --dry-run --json` |

Darkmatter already turns typed failures and warnings into coded records for
data output. Some terminal paths use those records, while others draw from
the original error or warning.
[Darkmatter's record builders](darkmatter/lib/src/markdown/compose/report_diagnostics.rs)

Claudine has the same split. A real run can draw a box from the typed error,
while the dry run builds a finding for the same problem. Improving one message
can leave the other untouched.
[Claudine's real-run renderer](claudine/cli/src/output/error_walker.rs)
[Claudine's document checks](claudine/cli/src/commands/document_check/mod.rs)

`2026-11-22-better-errors-and-dry-run` set out to share report rendering.
Its rule about skipping the standard error box applied only to dry runs.
This spec applies one format to both routes.

## Summary

Give each reported document error or warning in scope one terminal **log
entry**. Build it from Darkmatter's
[`Diagnostic`](darkmatter/lib/src/markdown/compose/expression/diagnostics.rs),
the structured record that holds the problem's code, severity, message,
location, and hint. When a command also offers data output, it serializes its
existing form of the same record.

A log entry is the frame `2026-11-30-log-entries` designs. It has a colored
rectangle, a title line, and a body beside a bar of the same color.
biscuit-terminal's `StatusBlock` supplies the framed layout. This spec is
that design's slice 0: it establishes the frame with today's report words. Later slices supply
classifications, record fields, and templates through the same route.
[biscuit-terminal's `StatusBlock`](biscuit-terminal/lib/src/components/status_block.rs)

```mermaid
flowchart LR
    E[Typed error or warning] --> P[Build or reuse diagnostic records]
    P --> H[Terminal entry with a rectangle marker]
    P --> J[Existing machine report]
    E --> L[Existing lifecycle error for handlers]
```

Where the old terminal wording and the existing record differ, the entry uses
the record's wording. The data contract and the error available to lifecycle
handlers stay stable.

## Before and after

The examples use the files shown and are run from their directory. They omit
color. A color terminal shows a red rectangle and bar for an error and an
orange rectangle and bar for a warning.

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

The message and hint come from the record `--output json` already reports for
this file.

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

The existing message includes the absolute path. The location line uses the
shorter path label used by the terminal report.

### The same parse error in a real Claudine run

Today `claudine compose e.md` draws a box and `claudine compose e.md --dry-run`
draws a finding row. After Phase 2, both use the entry above when they have
the same record and source excerpt. The real run still exits `1`. The dry
run still exits `2` and keeps its report heading and summary.

## Scope and output

- **Darkmatter.** Migrate terminal diagnostics for document failures and
  warnings, including top-level command failures, `md compose` and
  `md render` warnings, and `md compose`'s reference-only, combined, and
  lifecycle reports. Cover reference findings in the terminal reports of
  `md validate refs` and `md graph --validate` through their existing coded
  records. The proposed boundary for other standalone command results is
  under [Open Questions](#open-questions).
- **Claudine.** Migrate document errors and warnings from `compose`,
  `inline-compose`, and `sequence`, including warnings on successful
  runs, dry-run findings, and findings in real sequence preflight reports.
  Include errors emitted before the lifecycle runs its failure or cleanup
  actions. Keep the existing filters on what each mode reports.
- **Other output.** Command-line usage, application configuration, provider
  runtime failures, approval prompts, progress, and messages authored by
  lifecycle actions keep their own output contracts. Classify by what the
  error is about. An unreadable prompt is a document problem even without a
  source position. A provider runtime error can name a prompt without
  becoming a document problem. DMLS, browser output, and Markdown report
  exports keep their existing per-target presentation.

Keep each report on its current stream. For `md compose`, the composed
document goes to stdout and terminal findings to stderr. A Claudine dry run
keeps its human report on stderr and its previews on stdout. Use the width,
color, and hyperlink capabilities of the stream receiving the entry. The
plain entry has the same label and layout without terminal styling. Honor
`NO_COLOR` and the destination stream's plain-output settings.

Follow [Darkmatter's data-output contract](darkmatter/docs/cli/data-contracts.md#streams-and-exit-status).
JSON, JSON5, YAML, and TOML retain their documented envelopes, field values,
field omissions, and diagnostic order. A parsed `md` invocation in a data
format writes one value to stdout and keeps stderr empty, with the existing
interrupt behavior. Claudine dry-run JSON keeps its envelope, stream, and
status. Terminal entries belong only to the terminal and plain views.

## The entry

Use one Darkmatter renderer for a coded document finding. It composes
biscuit-terminal's `StatusBlock` frame through that package's shared
terminal rendering interface. Add an opt-in rectangle marker to
`StatusBlock` so other callers keep their existing headers. An entry never
shows an icon or emoji: icons render differently across terminals and fonts,
and are rarely centered in their cell, so the body bar would not line up
with the marker. The renderer
takes the record and display context from its caller.

- **Heading.** A rectangle followed by the severity and the code, as in
  `■ Error (dm.expression.parse_failure)`. Use `Error`, `Warning`, or
  `Info` as recorded. The rectangle and body bar share the severity color.
- **Body.** Show the message, then the evidence already carried by the
  report, such as notes, the reference as written, the resolved path, the
  resolution failure class, and any existing suggestions. Show the primary
  location and optional excerpt, then any related locations already shown
  by the report, and end with the recorded hint when present.
- **Context.** Keep subject headings, summaries, and the existing
  grouping of skipped checks by reason. A grouped `not checked:` line is
  report context. Its individual `dm.check.not_checked` records still appear
  in data output. Keep a task or inclusion context visible where the report
  currently shows it, using the existing trail data. A heading that already
  names a task supplies that context for its entries.
- **Literal text.** Use the terminal library's literal text and code
  components for authored tokens, paths, and snippets. Preserve punctuation
  such as underscores and backticks. Treat document text as text so it
  cannot create formatting, links, or terminal controls. Keep links the
  application already builds for proven locations where the stream supports
  them.

Render findings in each report's existing order and retain its existing
filtering and deduplication. Preserve any known failure class or supplier
attribution that a terminal-only path used to show by carrying it from the
typed input as display detail. The renderer uses the captured launch
directory for path labels, with the current shortening rules. Obtain any
filesystem-dependent path labels using the existing display helpers before
drawing the entry.

## Building the records

**Darkmatter.** Reuse the CLI's
[`failure_diagnostics`](darkmatter/cli/src/output/report.rs), which gets
records for a command failure, and the library's
[`error_diagnostics` and `warning_diagnostics`](darkmatter/lib/src/markdown/compose/report_diagnostics.rs),
which build records from typed composition errors and warnings. Reuse
already collected records in reference and combined reports. `md compose`
uses its existing data report's message and hint when an older human report
phrases the finding differently. Standalone reference commands keep their
published legacy fields. The shared renderer receives those records with
any already available display detail. Keep the existing policy verdict when
a warning is made blocking by `--deny`.

**Claudine.** Put the reusable mapping from a typed composition failure or
warning to report records in the Claudine library. Reuse Darkmatter records
for facts owned by Darkmatter, and use the existing dry-run record builders
for Claudine facts, including `composition.optional_dropped` for a value
the schema rejected and the run discarded.
Move their shared message, hint, and source attribution into the reusable
mapping. A caller supplies facts it already captured, such as the task site
and whether its input was supplied externally. It still chooses which
checks to run, which findings to keep, and which task heading to use.
Some records express what an interactive run *could* resolve. Keep those
conditions and the resulting severity and wording.

Claudine's
[`select_effective_diagnostic`](claudine/lib/src/diagnostics/discovery.rs)
chooses the typed failure a lifecycle handler reads. Preserve that
selection and the `err.*` fields it supplies. The report mapping follows
that cause through wrappers, with the existing rules for reusing more
specific Darkmatter findings. For example, a wrapped expression failure can
produce `dm.expression.parse_failure` in a report while a handler still
receives the existing Claudine code. The distinction is part of
[Claudine's error architecture](claudine/docs/topics/error-architecture.md#findings-one-record-for-a-report).

**Reader's note.** Sharing the renderer changes old terminal wording where a
coded report already carries different wording. Keeping the typed error and
the report record as separate outputs lets the same message reach both
terminal routes without breaking an author's `when: "err.code == …"`
condition. No code is added, remapped, or retired by this migration.

### Errors a run has already reported

When preflight stops a real Claudine sequence, its
[`CompositionError::CheckFailed`](claudine/lib/src/composition/error/mod.rs)
carries both the collected findings and the failure that stopped the run.
Render the collected report once, using its existing heading and the
existing footer that identifies the stopping failure when the report has
yet to state it. The wrapped failure remains available to handlers.

In both CLIs, replace the output at the existing catch point when a
document error is printed before failure or cleanup actions. Preserve the
already-reported marker so the final handler skips the same error. A
projector can supply several findings for one failure or include warnings
already emitted. Keep earlier warnings and their order, and use the
existing delivery tracking to avoid printing them twice. Preserve the
command's exit status, check and stop points, and failure and cleanup order.

## Source excerpts

An excerpt is one authored source line, with a caret when there is a
proven column. A known line with no column shows just the numbered line.
A location with no available excerpt still appears. A supplied value, an
inserted construct, or a position proven only in transformed text gets no
excerpt of the document. See the
[message standard](darkmatter/docs/errors/message-standard.md#origins-are-honest).

Attach the line while building the record, using only the retained authored
source that established that file and position. When a caller changes or
drops the source location, discard any excerpt that no longer matches it.
Keep the optional excerpt out of serialized data, finding identity, and
deduplication. Carry only the line and enough position information to place
the caret. Use the source position's column convention to locate the
character, then align the caret to the terminal cells actually shown,
including tabs and wide characters. Keep the source line and caret aligned
at narrow widths. Reuse retained source and existing position information
so collecting excerpts adds no file reads or repeated scans of each
document. The single line replaces any wider source or full-frontmatter
appendix on the migrated paths.

## Phases

### Phase 1 — Darkmatter and the frame

1. Add the rectangle-marker form to biscuit-terminal's `StatusBlock`.
2. Carry the optional source line alongside the record, with the rules in
   [Source excerpts](#source-excerpts).
3. Add the shared terminal renderer. Use it in both Darkmatter finding
   report presentations, including the one used by `md compose`'s combined
   report, and in the reference-only presentation. Claudine's dry-run and
   sequence preflight reports use one of those presentations already. Update
   their snapshots in this phase if that shared change reaches them.
4. Route the in-scope `md` errors and warnings through the shared renderer,
   including those reported inside lifecycle handling. Remove the replaced
   terminal drawing code where it has no remaining callers. Add the
   Darkmatter half of the [acceptance corpus](#acceptance-corpus) and update
   existing snapshots for the changed paths.

### Phase 2 — Claudine

1. Share the library mapping for composition errors and warnings between
   dry-run checks and real runs. Keep preflight report collection,
   warning filters, and the typed failure used by lifecycle handlers.
2. Use the shared entry renderer on the in-scope command paths, including
   early error emission, successful-run warnings, and preflight reports.
3. Remove the replaced per-variant message and drawing code where it has
   no remaining callers. Keep any `BlockError` implementation still used
   for diagnostic selection or by other surfaces.
4. Add the Claudine half of the [acceptance corpus](#acceptance-corpus).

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

The checked-in [gallery](./corpus/gallery.md) records the current output.
Snapshot the new output at a fixed width without color, and compare each
route's stdout, stderr, and exit status with its established contract.

1. **One entry per finding.** Each reported document problem uses the
   rectangle frame. For example, a real sequence that stops at preflight
   shows the findings once, with the task headings and any skipped-check
   context. Assertions target the diagnostic entries so a provider banner
   or a system-prompt block can keep its current presentation.
2. **Real and dry agree on shared facts.** Compare the entry for the same
   problem when both runs have the same facts and display settings.
   Compare common fields when a run has extra context or a proven excerpt
   unavailable to the other. Verify differences in verdicts against the
   baseline. A real Claudine run can warn and launch the provider for an
   undeclared property or a dropped optional value. Both warnings must
   render as entries, and the dry run still exits `2`.
3. **Data and terminal agree where they share a record.** Compare code,
   severity, message, location, and hint, allowing for wrapping and
   display-relative paths. Check the existing machine envelopes and record
   order, including warning records before a failure and the empty stderr
   of a parsed `md` data run. Excerpts are terminal display data.
4. **Source and lifecycle contracts survive the swap.** Use existing
   focused tests where they cover these paths. Verify a warning made
   blocking by `--deny` keeps its warning label, a supplied value gets no
   excerpt, and an authored excerpt has the caret at the proven column.
   Exercise a document failure emitted before lifecycle cleanup and check
   that it appears once and the handler sees the same `err.*`. Cover the
   actual entry points that the gallery does not exercise with focused
   checks, including `md render` and `claudine inline-compose`.

Use the repository's Level 1 command fixtures with an isolated environment
and the fake provider for real Claudine runs. Use the existing terminal
component tests for the marker, including a plain profile and compatibility
with the default header. The corpus needs no real terminal or provider.

The fixtures start in `./corpus/`. Add them to each package's test suite in
its implementation phase. Keep the gallery script usable against the test
inputs so readers can see all routes and their exit statuses.
[`gallery.py`](./corpus/gallery.py)

## Documentation to update

- Darkmatter's [error rendering guide](darkmatter/docs/errors/README.md) and
  [message standard](darkmatter/docs/errors/message-standard.md) describe the
  entry layout, excerpt rule, and report context. Update command examples in
  the Darkmatter docs that show the replaced terminal paths.
- Claudine's [error architecture](claudine/docs/topics/error-architecture.md)
  explains the common mapping, the distinction between report and lifecycle
  codes, and which errors keep their current output. Update its dry-run and
  preflight examples.
- biscuit-terminal's [status documentation](biscuit-terminal/docs/components/status.md)
  describes how to opt into the rectangle marker.
- Update the package READMEs where they show changed output, the repository
  skills that describe the old rendering paths, and affected caller-skill
  examples. Republish caller skills that change through the package recipe.

## Scope boundary for review

This spec is small on purpose. Its predecessor grew from a rendering and
dry-run change into a sweep of every diagnostic route. Review the migrated
paths for the shared frame and record mapping. Verify the stream and data
contracts, the typed failure that lifecycle handlers receive, and the checks
and outcomes the commands had before the change.

The following are **not** findings against this spec. A review records them
for the follow-up work:

- the wording, accuracy, or helpfulness of an existing message, hint, or
  location, and the heading's temporary content (severity and code),
- which supplier or value a record attributes (source attribution),
- which checks run, and duplicate or missing records produced before this
  spec,
- classifications, templates, timestamps, log levels, and other output
  targets, which belong to the next log-entry slices.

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
   lookups. The review of `2026-11-22-better-errors-and-dry-run` reported
   that lifecycle reference checks in `md compose` can run before
   `initialize` values are applied. Verify that behavior as part of this
   follow-up.
3. **`md` and Claudine agree about a mistake.** The corpus shows several
   differences worth addressing in a separate design.
   [Corpus gallery](./corpus/gallery.md)

    - A `$schema` type mismatch fails `md compose` with
      `dm.schema.type_mismatch`. A real `claudine compose` drops the value
      and launches the provider with an incomplete prompt. The dry run
      reports `composition.optional_dropped`.
    - A missing required input is `dm.schema.missing_required` in
      `md` and `composition.missing_properties` in Claudine.
    - A sequence step without `name` carries the catch-all
      `composition.failed` in dry-run JSON.

   Those differences need their own design because they affect severity,
   codes, and exit status. The log-entries classification gives
   each of these one code (`parameters/invalid-type`, `parameters/missing`,
   `sequence/missing`), which is where the two packages converge.

## Decisions

- **One spec with two phases** (2026-11-30, author). Phase 1 can ship and be
  reviewed alone.
- **Use one authored source line** (2026-11-30, author). A caret marks the
  column when the source position proves one.
- **Use the existing report wording** (2026-11-30). This gives the later
  wording work a consistent baseline.
- **Draw log entries with a rectangle marker** (2026-12-01, author).
  Adopting the frame from `2026-11-30-log-entries` now lets later slices
  change the entry text without another replacement of the frame.

## Open Questions

### Should standalone validation and cleanup result rows use log entries in this migration?

`md schema validate` delivers one result per file on stdout. A missing
property is in that file's `problems[]`, with `kind: missing`, a property,
a message, and a location. The run-level `diagnostics` array is empty for
that case. `md clean` similarly has command-specific diagnostics for its
edits. The draft's promise to cover every document problem reaches these
rows, but the commands' data contracts place those results outside the
shared report record. The choice determines whether this migration also
builds adapters for command-specific results.
[Darkmatter's command-specific data formats](darkmatter/docs/cli/data-contracts.md)

1. **Migrate existing shared diagnostics first (recommended).** Move the
   command's coded document failures and warnings to the new frame now. For
   example, a warning about a schema trigger skipped for a document can use
   its existing code in a `■ Warning (…)` entry, while a file's
   missing-property result keeps its per-file layout. This keeps the
   migration tied to records the commands already share and preserves the
   per-file results on stdout.
   The trade-off is that standalone result rows keep their present look
   until they have a separate design.
2. **Include command-specific result rows now.** Turn an existing per-file
   `kind: missing` problem into an entry such as
   `■ Error (dm.schema.missing_required)` within the file's terminal
   report. Derive it from the same typed result used for stdout data and
   keep the current `files[].problems[]` and cleanup data schemas. Authors
   get the new frame even in standalone reports. The cost is a mapping
   from each result kind to a registered report code, along with tests
   for ordering, advisory visibility, and multiple files. A terminal code
   for a result that currently has none also creates a public code choice
   to maintain through the later log-entry migration.

Start with shared diagnostics. Most of the duplicate rendering comes from
those routes, and the larger log-entry design can decide whether the
standalone result types should acquire coded entries.
