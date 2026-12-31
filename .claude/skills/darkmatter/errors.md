---
name: darkmatter-errors
description: Conventions for implementing rich, source-aware diagnostics in darkmatter — coded findings drawn as `DiagnosticEntry` log entries (display metadata, authored-line excerpts, CLI routing) and typed `BlockError` blocks with `Vec<Prose>` bodies and `SourceContext`. Use when adding a new error variant or finding, changing how `md` shows a finding on a terminal, modifying `status_block` impls, or fixing markup-leak regressions.
---

# darkmatter Error Conventions

## Contents

- Errors Are for Document Authors
- Body Contract: Vec<Prose>
- Escape User-Supplied Tokens
- SourceContext for File-Origin Errors
- Origin Attribution
- Findings and the Message Standard
- Log Entries (`DiagnosticEntry`)
- Standard Structural Layout
- Snapshot Tests
- Adding a New Error Variant
- Anti-Patterns to Avoid
- See Also

Use heading search to jump to the listed subsystem.


A classified finding (`findings::Diagnostic`) that `md` shows on a terminal or
in plain text is drawn from its captured occurrence by
`user_events::presentation::LogEntry` (see "Log Entries" below). Routine
unclassified findings use `findings::DiagnosticEntry`. Library callers can
still request typed native reports through the `BlockError` trait from
`biscuit-terminal`. Every variant follows the
structural rules below so that rendered errors are consistently rich,
actionable, and visually reviewable. The author-facing layout is
`darkmatter/docs/errors/README.md`.

## Errors Are for Document Authors

This rule covers every error Darkmatter or Claudine raises. The reader is a
Markdown author who handles it in a lifecycle `failure` event through `err.*`
and knows nothing of the implementation.

- **Give each kind of failure a specific registered code**, with typed facts in
  `err.detail`. Free text carries only what varies beneath those, such as a
  quoted parser message.
- **Never let a new error reach a catch-all.** An unclassified error is reported
  as `internal/bug`, which tells the author nothing they can act on.
  `composition.failed` is a legacy internal code; do not raise it for new errors.
- **Test it from the author's seat:** they must be able to single the error out
  with `when: "err.code == '…'"`, adding an `err.detail` token if needed, and
  never by matching message text.
- **Finish the author's side in the same change:** check that DMLS completes and
  validates the code and its detail, and add an example of the usual way to
  handle it to `docs/errors/`.

To register a code, follow
[Add a template, a code, or a fact](user-events.md#add-a-template-a-code-or-a-fact).

## Body Contract: `Vec<Prose>`

`StatusBlock::body` accepts a `Vec<Prose>` (or anything that implements
`IntoProseVec`). Each item is rendered through Prose individually and
stacked vertically with one blank line between items. This is the
mechanism that prevents `<dim>`, `<cyan>`, `<inverse>`, and other markup
tags from leaking as literal text — the bug fix that motivated this whole
contract.

Convenience shortcuts:

- `StatusBlock::body_line(prose)` — for a single Prose paragraph.
- `From<&str>` / `From<String>` for `Prose` plus `From<Prose> for Vec<Prose>`
  let `body("plain text")` keep working.

## Escape User-Supplied Tokens

Anything carried in an error variant that is user-supplied (paths,
identifiers, raw values, etc.) must be escaped before being embedded in a
Prose string. Most importantly:

```rust
.body(format!(
    "<dim>Target:</dim> <cyan>{}</cyan>",
    value.replace('_', "\\_"),
))
```

If you forget this step, identifiers like `_self` are reinterpreted by
Prose's markdown subset and rendered as italics or stripped entirely.

## `SourceContext` for File-Origin Errors

Errors that originate in a markdown file MUST carry a
`biscuit_terminal::errors::SourceContext`. The type holds:

- `absolute: PathBuf` — used for OSC 8 hyperlinks.
- `display: PathBuf` — visible label (typically relative to the cwd).
- `content: Arc<str>` — full source, shared cheaply across clones.
- `frontmatter: Option<Range<usize>>` — auto-detected on construction.

Three helper methods produce ready-to-use `Prose` segments:

- `linked_path_prose()` — `<blue><a href=ABS>DISPLAY</a></blue>` for the
  header.
- `frontmatter_prose()` — fenced ```yaml block, or `None` if absent.
- `excerpt_prose(line, context, lang)` — fenced code block with line
  numbers and a `>` gutter on the offending line.

Build `SourceContext` at the parse boundary, where the path and content
are already available. Pass it into the parser entry point and attach it
to error variants as they are constructed.

A line number is only true in the frame of the `content` it indexes.
`Markdown::full_source_context_for_errors` rebuilds its text from the
*current* body, which text replacement, page blocks, directive targets,
and interpolation may already have rewritten. To point at an
authored position, index the loaded text (`loaded_source_context_for_errors`)
and prove the location is authored first. Body and frontmatter
interpolation do this — the body through the `BodyOrigin` edit map, the
frontmatter through the YAML scalar projection, block, multi-line, tagged,
and anchored scalars included, an alias through its uniquely defined
anchor or else at the alias token — and report
`SourceRef::OnDiskSpan` with an `AuthoredSpan` (range, line, column),
falling back to file-only `SourceRef::OnDisk` when the proof fails rather
than guessing.

## Origin Attribution

A value the document did not author must not be blamed on the document.
`SourceRef` (in `markdown/types.rs`) has four sources:

| Variant | Meaning | Rendered locus |
| ------- | ------- | -------------- |
| `OnDiskSpan { context, span }` | The failing construct is provably authored at `span` | "Defined in:" + line/column + excerpt |
| `OnDisk(context)` | The file is known; the span is not provable | "Defined in:" + file (+ key excerpt) |
| `Supplied { supplier }` | Supplied from outside the document | "The value came from {supplier}, not from the document." with no excerpt |
| `Effective { .. }` | Late-binding text with no stable locus | nothing |

- The pipeline's `attribute_frontmatter_failure` rewrites a frontmatter
  interpolation failure on a setter's value, or on a key a supplier won
  (`Markdown::value_supplier`: `--set`, data override, `--state`, directive
  `set`), with `MarkdownError::with_supplier(<its SupplyFacts>)`. Other failures are
  anchored to the document (`into_anchored`, then `with_on_disk_source`,
  which passes a `Supplied` source through unchanged).
- A value filled below a mapping the document wrote (`--state` or an
  inherited parent value, deep-merged) is recorded by path
  (`Markdown::value_supplier_at`, `ValueWinners::supplied_at`); a child's
  inherited values name `the including document`. `holds_supplied_value`
  makes `authored_key_line` give no line for a key holding one.
- **Never locate a supplied key by name.** The document's line for it holds
  the displaced value. Section values go through
  `transclusion/section_site.rs`; a key line comes from
  `shell_expansion::types::authored_key_line`; frontmatter shell failures are
  unplaced from `FrontmatterProvenance::is_supplied`
  (`unplace_supplied`); schema problems and key advice lose their position in
  `schema_validation.rs::attributed_to_supplier`; a reference row's wording
  is `report_diagnostics::reference_issue_row`. The guard
  `lib/tests/l1/section_site_guard.rs` pins the locator callers; public tests
  are `section_value_origin.rs` and `supplied_value_origin.rs`.
- A host that lays values over a document (Claudine) applies the same rule to
  its own locators and excerpts
  (`CompositionError::enrich_supplied_frontmatter`,
  `Check::supplied_value_source`, `caller_supplier` with a handoff's `with:`
  and a `retry.with`, whose `Supplier` names the action:
  `Supplier::lifecycle_action`, `RetryOverlay::supplier`).
- `supplier` is a `SupplyFacts`: the `SupplySite` token and the action, key,
  event, or setter argument it proves. Events send those facts; the noun
  phrase that completes "The value came from …" is display text only. A
  consumer names another supplier with `SupplyFacts::caller` (Claudine names
  the agent).
- Data (a data override, an expression result, a decoded token) is never
  scanned, so it cannot produce an authoring error. Do not add a diagnostic
  that inspects flattened text for `{{` or `$(`. Judge the authored view.
- `ExpressionError::MalformedLiteralToken(TokenError)` renders its own
  "malformed literal token" block through `push_on_disk_locus`: file, line,
  column, and excerpt. Its hint tells the author to restore the tool-written
  value or replace the whole token with ordinary text. It is
  authoring-fatal, so a lenient policy cannot downgrade it.

## Findings and the Message Standard

A report that collects many problems (`md compose`'s combined report,
Claudine's `--dry-run` and preflight reports) is built from `findings::*`,
not from `BlockError`s:

- **Record.** `Diagnostic` (re-exported as `findings::Diagnostic`) with the
  internal `hint`, `related`, `notes`, and `trail` fields. When a classified
  occurrence is attached, serialization uses its `location`, `trail`, and
  typed `detail`. Routine records still use their own projections.
- **Builder.** `Diagnostic::actionable(code, severity, message, hint)` for a
  new finding (hint required); `Diagnostic::projected(…, Option<hint>)` only
  for projecting an older diagnostic. Add context with `with_source`,
  `with_trail`, `with_related`, `with_note`, never by formatting it into
  `message`.
- **Remedies.** One table per family: `remedy()` on `TransclusionError`,
  `PageBlockError`, `ConditionError`, `TocLinkingError`, `FileLinksError`,
  and `MarkdownError::remedy()` delegating to them. These cover frontmatter
  parse and fence, file load, URL fetch, and interpolation
  (`blocks::interpolation_remedy`). The status block shows
  `errors::remedy_hint(&remedy)`, and `leaf_diagnostic` sets `hint` from
  the same function. Never add a `.hint("…")` to one of these blocks, or a
  second hint table.
  - The remedy is chosen from the typed `findings::AuthoredConstruct`
    (`Reference(ReferenceSyntax) | Body | Host(HostConstruct)`) on the site
    or the `TargetNotFound`. Remedies are never chosen by the variant alone.
  - A body directive's site names its directive through
    `InclusionSite::written_by(kind)`.
- **Tolerated failures.** Build their warnings only with
  `ComposeWarning::from_failure(stage, code, message, &error)`.
  - `warning_diagnostic` overlays the failure record's hint, notes, and
    reference evidence, and debug-asserts that the hint is non-empty.
  - A `ComposeWarning::new` for a typed failure drops its fix.
  - When the recovery makes the failure's own advice inapplicable (a shell
    timeout already allowed), replace it with
    `with_recovery_hint(hint)`; never build the warning without the failure.
  - A hint is offered only when it works: `UnsupportedFileType` suggests
    `::code` only for a UTF-8 target, and the missing-target builder never
    asks to create a directory.
  - `md compose` and `md render` show these warnings as log entries from
    `report_diagnostics::warning_diagnostics`; Claudine's real and dry document
    runs use its shared `composition::report_diagnostics` mapping and the same
    `DiagnosticEntry`. Never show `warning.message` alone.
  - Guard: `lib/tests/l1/remedy_guard.rs`.
- **Reference identity.** `findings::reference::missing_document` returns an
  `UnidentifiedReference`. It reaches a sink only through
  `identified_by_reference()` or `identified_by(key)`, and the sink
  debug-asserts that a record requiring reference identity carries it.
- **Sink.** `FindingSink::register_subject` (authored order), `push`
  (dedups equivalent findings per subject), `not_checked` (one
  `dm.check.not_checked` info row, `related` = the blocking finding when
  located; its message is the blocker's legacy `detail.reason` sentence, or,
  for a migrated template whose `reason` is a token, the first paragraph of
  the rendered message (`sink.rs::blocking_reason`)), `finish` → `FindingReport` (`counts`, `has_problems`,
  `render_human`, `presentation`). Severity is the producer's; policy and
  exit codes read it and never rewrite it.
- **Codes.** A code `md compose` emits goes in `COMPOSE_DIAGNOSTIC_CODES`; a
  host-only code (`sequence/missing-file`) in `findings::FINDING_CODES`;
  `findings.rs::every_finding_code_is_declared_once_across_the_two_catalogs`
  guards it. A new or changed report code also joins
  `findings::REPORTED_FINDING_CODES`: `findings.rs::reported_codes` then
  requires its `lib/tests/fixtures/findings/<code>/{finding,control}/` pair
  and its plain (width 80, no color) and JSON report snapshots (an internal
  fallback, such as `internal/bug`, through a projection seam). Empty
  bodies carry `EmptyBodyCause` and render only that cause.
- **Message.** Every new message follows `docs/errors/message-standard.md`:
  what (the author's construct noun, supplied by the construct's owner),
  where (`SourceRef::OnDiskSpan` only when proven, else the file), why (only
  the established cause), fix (the hint).

## Log Entries (`DiagnosticEntry`)

`user_events::document::refresh` retains the producer's supporting locations
and appends newly proven `related` sites without duplication. Enclosing
placement must preserve the captured time, cause and shared delivery claim;
repeating an unchanged placement keeps its finished entry.

`findings/presentation/entry.rs::DiagnosticEntry::new(&Diagnostic, launch_dir)`
is a `TerminalRenderable`: a biscuit-terminal `StatusBlock` with
`with_rectangle_marker()` and `body_nodes(…)`. `LogEntry` takes its body from
the finished event's retained `PresentationPlan` (`UserEvent::plan`; prose
blocks, and each `::code` placement cut by `EventOccurrence::source_for` into
an `entry.rs::PlacedExcerpt`: a code block with an `EXCERPT_HINT`, `▶` on
marked lines, under the site's file once) and reuses `DiagnosticEntry` for captured evidence. `LogEntry` always
drops the one-line excerpt (`without_excerpt`), so a classified entry shows
source only where its template places `::code`; a rendered placement also
drops the evidence link of each placed site (`without_location`,
`without_related_location`). A classified entry has no `hint:` row and no
producer notes (`user_events::document::evidence` clears them). A fallback
event has no plan and shows its message as literal text. Its header is a bold severity and title, an italic
classification, and an unstyled time shown by the command's policy. Routine entries have a bold
severity and an italic code
(severity as recorded, even when `--deny` made it blocking); body: message,
evidence (`notes`, then `display.notes`, then `reference_evidence`: the
construct and reference as written, `resolved to …`, `failure: <class>`,
suggestions), the location, the excerpt, `related`,
inclusion context from the `Trail` (`included from a.md:3 → b.md`), and the
hint. Every authored token is a literal `RenderNode::text`/`inline_code`,
never Prose markup; only a routine record's message is read for code spans
and `http`/`https`/`mailto` links. The entry has no outer margins; the report indents it.

- **A location is a file name.** No label, trail, link, or excerpt prints a
  line or column on a terminal, in Markdown, or in HTML; those stay in the
  JSON record. `entry.rs::EntryLocation` holds the launch-relative label, the
  bare `file://` URI a terminal links to (only for an absolute path), and the
  portable `path#heading` destination Markdown and HTML use. A record with no
  file shows `(unnamed input)`. A test proves where an entry points through
  the marked excerpt (`shown_sites` for an entry and
  `assert_report_marks` for a validation row in `cli/tests/common`,
  `marks`/`placed` in Claudine's), never by a `file:4:7` string.
- **One frame, every target.** `entry_frame` builds the `StatusBlock` for both
  entry kinds. `render` passes the terminal; `markdown()` and
  `render_html_fragment()` pass none, so an excerpt is a fenced block without
  `▶` or `^`. A color terminal highlights the problem; a plain one marks it
  with a run of `^`. A caret that says more than the marked range (it lies past
  its start, or only the line is proven) narrows the mark to one character.
  `header_nodes` breaks a terminal header at spaces only, so a code or path
  stays copyable, and starts later rows under the title.
- **Spacing.** An entry's text has no blank line around it. Entries of one
  report are joined by a blank line, a group heading is followed by one, and a
  delivery writes one before its text and none after (`error_walker.rs::deliver_entries` in
  Claudine; in `md`, `output::emit_document_entries`, `StderrEntries::emit`,
  `emit_reference_report`, and the combined report's `deliver`). Never add a
  blank line anywhere else.
- **A report with its own rows.** `md schema validate` and the collection
  failure word a finding themselves and add `findings::SourceExcerpt` under
  it: `of_site` or `of_diagnostic` cuts it from captured text, `render` draws
  it for a terminal, and `portable_nodes` is its code block for a Markdown or
  HTML document. `commands/schema/validate/report.rs` words the validation
  report once (`sections`) and has two drawings, `terminal` and `portable`.
  A schema problem's site is `report_diagnostics::schema_problem_site`: the
  whole property when it is one line, else the problem's own line, and a
  missing property's declaration or parent. An HTML page that holds an
  excerpt needs `CommandValue::with_highlighted_code`, or its mark is lost.
  Links come from `terminal_file_uri` and `portable_file_destination`.

- **Display metadata.** `Diagnostic::display: DiagnosticDisplay` holds an
  optional `DiagnosticExcerpt` and display-only notes (`with_display_note`,
  for a failure class or supplier a terminal path used to print). It is
  never serialized and its `PartialEq` is always true, so it never changes
  equality, identity, or dedup; `FindingSink` fills it, never replaces it,
  when merging two reports of one problem. `Diagnostic::excerpt()` returns
  the excerpt only while `source` still names its file, line, and column and
  is not `inserted`; `set_location` drops it. Never read a file to build
  one: build it from text the producer already held when it proved the
  position. A producer holding the whole loaded file as an `Arc<str>` keeps
  it (`DiagnosticExcerpt::anchored` for a byte span, `anchored_line` for a
  line-only position, `AuthoredSpan::excerpt` for a directive opener located
  by `site_scope::authored_opener`, `AuthoredReferenceLocation::excerpt` for a
  reference), so a placed `::code` can show the neighboring lines; the
  retained `CapturedSite` is dropped if it is not on the excerpt's line.
  `at_offset`/`of_line` are for a caller that holds only the one line
  (biscuit-file `SourcePositions::line(n)`), and yield the marked line alone.
- **Where excerpts are captured.** `report_diagnostics.rs`: `located` (an
  `OnDiskSpan` source), `condition_source` (a `when=` opener), and
  `parse_failure_source` (a directive or `prologue`/`epilogue` key line);
  the inclusion site's excerpt (`InclusionSite::excerpt`, carried into
  reference locations as `AuthoredReferenceLocation::line_text`, which an
  `inserted` location never shows); undeclared-property warnings
  (`unknown_identifiers.rs`, line only, no caret); schema problems through
  `ProblemOrigins::located_in` (the loaded text their positions index). A
  supplied value (`SourceRef::Supplied`), an inserted construct, or a
  position proven only in rewritten text gets none. A template-placed
  excerpt (`::code`) comes from an anchored `CapturedSite`
  (`source::excerpt` → `CapturedExcerpt { link_line, lines }`): the site a
  `DiagnosticExcerpt` retained (body expressions, substitutions, directive
  openers, inclusions, links, images, unknown directive options, the block
  that emptied a body via `ExcludedBlock::excerpt`, call advisories and a
  recovered untyped `::map`/`::filter` source through
  `call_precheck.rs::Locator::excerpt`, lifecycle call findings in
  `lifecycle/validate.rs::reject_incompatible_calls`, a shell block's parse
  failure in `shell_block_source`), or one captured at
  schema-problem seams, near-miss key advice (`key_advice_diagnostic`, from
  the text of the document being validated, so a transcluded child shows its
  own), transcluded children's own values, `md compose`
  lifecycle refusals (`report_diagnostics::WithAuthoredSource`), a style
  key in the document or a `--style` file
  (`cli/src/render_style.rs::CliStyleInputs::captured_of`), and
  Claudine single-property frontmatter refusals. See
  [user-events.md](./user-events.md) for the source types.
- **Drawing rules.** `markdown/output/code_excerpt.rs` draws the excerpt, at
  most 120 columns wide. Tabs expand to four-cell stops, other control
  characters show as escapes (`\e`, `\x07`), and a line wider than the entry
  wraps, with the highlight continued on each row.
- **Retained host source.** `FindingReport::filling_excerpts` accepts a callback
  returning a `DiagnosticExcerpt` from the text that proved the location. It
  fills only missing excerpts, performs no file reads, and leaves serialized
  records and equality unchanged.
- **Reports.** `FindingReport::render_human` (Claudine's dry-run and
  preflight reports, `md compose`'s combined report) draws each finding as
  an entry under its bold subject heading, two cells in, one blank line
  apart, and keeps grouped `ℹ not checked: …` rows and the tally as report
  context. `ReferencePresentation`'s terminal fold does the same under the
  inclusion group headings; `ReferenceRecords::Standalone` (default; `md
  validate refs`, `md graph --validate`, the legacy record plus its detail,
  supplier, and remedy) or `ReferenceRecords::Compose` (`md compose`'s
  record) picks the record via `ValidationReportView::with_records`.
  Markdown/HTML keep the table.
- **CLI routing.** `cli/src/output/report.rs::document_failure_records(error,
  document)` returns the records a terminal shows as entries, or `None` for
  a usage error, an already reported exit, a configuration failure, or an
  error no typed document failure explains (those keep their own
  rendering). A `ClassifiedFailure` is admitted only when tagged
  `ClassifiedFailure::about_document`. `output::emit_document_entries`
  writes records to stderr by stderr's own detection (width, color, links;
  plain on a pipe or `NO_COLOR`). `md compose` routes every batch through
  `commands/compose.rs::StderrEntries`, one `FindingSink` per run, so a
  record already shown (a policy stop's earlier warnings, a skipped trigger)
  is not shown twice. Data outputs never draw entries.
- **Tests.** A piped stderr never wraps; a `test-fixtures` build reads
  `MD_TEST_STDERR_COLUMNS` to pin its width in process tests.

### No coordinates in human output

Human error output prints no line, column, or byte or character offset; an
excerpt marks the place. Data output, `err.*`, and DMLS keep them.

- `findings::without_positions` is the one stripper. Call it on a parser's own
  words only, at the point where they are printed for a person; it keeps text
  the parser quotes. Never call it on author, provider, or command text, and
  never inside `LogEntry`.
- `PreparedTemplate::render_with_sources` evaluates a template's plan (what an
  entry draws) over facts whose `parser_message`/`parser_error` were stripped;
  `message` keeps the raw words. A template needs nothing for this, but must
  not print a position fact itself.
- An unclassified record's producer gives the human wording through
  `DiagnosticDisplay::message`, which is never serialized.
- `ConfigError::without_positions()` is its `Display` for a terminal. A `md`
  failure that holds one inside other text goes through
  `cli/src/output/report.rs::human_text`.
- Legacy `BlockError` blocks still print their positions.

## Standard Structural Layout

Errors with a file origin follow this layout (rendered from top to
bottom):

1. **Header** — `<error-type>: <one-sentence summary>` with the linked
   path embedded when relevant.
2. **Frontmatter snapshot** (optional) — preceded by a phrase such as
   `The Frontmatter of this document was:`.
3. **Source excerpt** — preceded by a phrase such as
   `The opening page block was found here:`.
4. **Hint** — single sentence suggesting the corrective action.
   Directive tokens are highlighted with `<inverse>`.

Reference implementation:
`PageBlockError::UnterminatedBlock`

## Snapshot Tests

Every `BlockError` variant is exercised by an integration test under
`darkmatter/lib/tests/l1/error_snapshots/`.
Tests:

1. Construct the variant with a representative payload.
2. Render it via `BlockError::report_block_error_optimistic(Some(80))`.
3. Strip ANSI with `biscuit_terminal::utils::escape_codes::strip_escape_codes`.
4. Assert with `insta::assert_snapshot!("variant_name", out)`.
5. Use `assert_contains_all` for invariant tokens (error type, key
   identifiers, hint cues).

Accepting new snapshots locally:

```bash
cd darkmatter
INSTA_UPDATE=always cargo nextest run -p darkmatter --test l1 error_snapshots::
```

CI runs `cargo test` without `INSTA_UPDATE`, so any drift in rendered
output fails the build.

## Adding a New Error Variant

1. If the error has a file origin, add a `ctx: SourceContext` (or
   equivalently named) field to the variant.
2. Implement `BlockError::status_block` for the variant. Build the body
   as a `Vec<Prose>`. Use the `SourceContext` helpers for the linked
   header, frontmatter snapshot, and source excerpt.
3. Escape any user-supplied strings (`replace('_', "\\_")` etc.) before
   embedding them in Prose markup.
4. Add a snapshot test under `darkmatter/lib/tests/l1/error_snapshots/`,
   including both `assert_contains_all` and `insta::assert_snapshot!`.
5. Run `INSTA_UPDATE=always cargo nextest run -p darkmatter --test l1 error_snapshots::`
   to baseline the new snapshot, then review it.
6. Confirm the rendered output passes `just test` and `just lint` in the
   `darkmatter` package area.

## Anti-Patterns to Avoid

- ❌ `.body(format!("<dim>...</dim>"))` where `body` previously took a
  string — this used to render markup as literal text. The new
  `Vec<Prose>` signature always parses Prose, so this is now correct,
  but it must be reviewed against the escape rule above.
- ❌ Dropping `Arc<str>` cloning by passing `String` everywhere — `Arc<str>`
  is the canonical content type for `SourceContext`.
- ❌ Reporting a single-file `no-match` without the literal-glob hint, or
  testing for `*`/`?`/`[` yourself. Build the message with
  `errors::with_glob_hint(message, failure, reference)` (or push
  `failure.glob_hint(reference)` as a `hint:` row in a block); the hint is
  biscuit-file's and appears only for `NoMatch`. On the strict
  `parameters/missing-file` and `schema/missing-file` templates the hint is
  the boolean fact `detail.literal_glob` (set from `glob_hint(..).is_some()`
  in `user_events/document_schema.rs`, `findings/reference.rs`, and the CLI's
  `io/mod.rs` file-argument event), and the template writes the sentence.
- ❌ Adding ad-hoc fenced code in error bodies — use
  `SourceContext::excerpt_prose` or `frontmatter_prose` so the gutter and
  frontmatter framing stay consistent.

## Retained execution context

- Transparent loop/guard wrappers must project the actual typed inner error;
  walking `source()` can skip the wrapped diagnostic.
- `EventOccurrence::with_detail_fields` preserves time, cause, evidence and
  delivery while adding only fields the selected template admits. Do not add
  generic wrapper objects to closed expression detail schemas; use the
  canonical trail and display evidence for enclosing call identity.
- `document_schema::validation_problems` retains every remaining validator
  problem in an aggregate entry. The first problem selects its code/property;
  narrowing to a subset must retain that subset's typed verdicts. Each entry's
  `reason` is a problem-kind token (`missing_required`, `type_mismatch`,
  `unknown_key`, `near_miss_key`, …) with typed operands and, where no operand
  fits, a quoted `validator_message`; entries carry no `hint` or `message`,
  and `description` is report-only.

## See Also

- `docs/errors/message-standard.md` — the four-part message standard
- Error rendering reference
- biscuit-terminal/SKILL.md — Prose grammar
  and `StatusBlock` mechanics.
