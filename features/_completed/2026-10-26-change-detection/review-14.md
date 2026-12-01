---
$schema: feature-review.yaml
ready: false
findings:
  - 'R14-F1 (medium): Markdown header scans repeatedly read past lone carriage returns'
  - 'R14-F2 (medium): A lone carriage return can hide a frontmatter limit or diagnostic'
  - 'R14-F3 (medium): Structured report locations count lone carriage returns as text'
  - 'R13-F1 (medium): Fenced Markdown placement guidance omits the header window'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T15:54:51-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-14.md
previous: 2026-10-26-change-detection/review-13.md
next: 2026-10-26-change-detection/review-15.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 14 of Change Detection

Change Detection needs another repair before production. The scanner is
back to its earlier speed for LF and CRLF, and a fenced Markdown header
recognized within the scan window no longer establishes a Rust test
placement. The new scanner repeatedly reads the rest of the window when a
guide uses lone carriage returns. The module-placement guidance also
needs to state the window that limits its fence decision. Lone carriage
returns exposed two older defects in how the report identifies incomplete
frontmatter and locates written fields.

## Previous Finding Verification

The latest ledger has twelve child rows. Review 13 closed the remaining
earlier findings, and none of reviews 1–13 contains a Human rulings
section. The spec's rulings on captured manifests and advisory-only
delivery still apply. [Review 13](review-13.md),
[repair ledger](log.md#implementation-of-review-findings-13), [spec](spec.md)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R13-F1 — Fenced Markdown can establish a Rust test placement | R13-F1.1–.7 | **partially fixed** | The public tests and CLI replays establish the correct placement and scoped limits for the original fence shapes. The report, overview, and skill mirrors still claim that the decision applies at any size. | Finish .7. State that the decision applies when the scan sees a closer within 1 MiB plus 4 KiB. |
| R13-F2 — Scanning an undecided Markdown header takes materially longer | R13-F2.1–.5 | **verified fixed** | The original LF workload recovered its CPU time, the alias and matcher cases now select one prefix, and the early-stop and bounded-result controls from review 13 passed. | The repair introduced a separate timing regression for lone CR and mixed line endings. R14-F1 covers that sibling workload, its readers, and the counter that missed it. |

| Required instance | Verification evidence |
|---|---|
| R13-F1.1 — Disk-only module | Three- and four-dash fences, with and without a body, gave `module_path_unknown` at the new-side `notes.md`. The old `notes::deep` placement survived. [Public mode fixture](../../change-detection/lib/tests/l1/document_headers.rs#L942) |
| R13-F1.2 — Object-backed modes and read errors | Pinned worktree, staged, and commit replays gave the same result with intact objects. The public damage test exercised removal and corruption. A captured sufficient header kept the worktree result, and staged analysis gave a located object error and no inferred tests. [Mode fixture](../../change-detection/lib/tests/l1/document_headers.rs#L942), [object damage](../../change-detection/lib/tests/l1/document_headers.rs#L981) |
| R13-F1.3 — Explicit test target | The `checks` target kept its old `deep` placement and gained no new `deep` placement from the fenced root. The genuine Rust control kept both placements. [Public target fixture](../../change-detection/lib/tests/l1/document_headers.rs#L1015) |
| R13-F1.4 — Build-script placement | `deep.rs` retained old-side `build_script` evidence only. Restoring the genuine module gave evidence on both sides. [Public build-script fixture](../../change-detection/lib/tests/l1/document_headers.rs#L1054) |
| R13-F1.5 — Roles and conditional gates | The genuine ordinary module route kept the helper's production role. The fenced alias supplied neither a test role nor a descendant conditional limit. A genuine Rust alias supplied both. [Public alias fixture](../../change-detection/lib/tests/l1/document_headers.rs#L1086) |
| R13-F1.6 — Documentation and Rust controls | A valid fence kept the guide effect, four dashes kept the located malformed-document diagnostic, and genuine Rust kept both placements. The CLI reproduced those results through all four read routes. The envelope tests also kept BOM, CRLF, and end-of-file behavior. [Public controls](../../change-detection/lib/tests/l1/document_headers.rs#L942), [envelope cases](../../change-detection/lib/src/documentation/tests.rs#L895) |
| R13-F1.7 — Full-reader guidance | The original small fixtures and a large body with a short header agree with the examples. Moving the closer past the header window gives different outcomes depending on the availability of whole bytes. The overview and report omit this qualification, and the caller skill includes both pages. [Report](../../change-detection/docs/report.md#limits-and-diagnostics), [overview](../../change-detection/docs/overview.md#limits), [remaining defect](#r13-f1-medium-fenced-markdown-placement-guidance-omits-the-header-window) |
| R13-F2.1 — Worktree timing | The saved 48-copy LF replay ran in 1.64–1.69 user CPU seconds for the two undecided shapes, in both disk-only and pinned worktrees. Before the repair those shapes took 2.53–2.64 seconds in the saved runs. [Measurements](#measurements) |
| R13-F2.2 — Staged and committed timing | Staged and committed LF comparisons each took 0.04 user CPU seconds for the saved fixture. The cache reuse test also checks one selection per content on both routes. [Measurements](#measurements), [public counter fixture](../../change-detection/lib/tests/l1/document_headers.rs#L805) |
| R13-F2.3 — Full-byte aliases and cache promotion | The public test observed one selection through both suffixes and through a rename from `.txt` to `.md`, including the undecided window. A full cache reader retains its original bytes and the selected view survives. [Public aliases](../../change-detection/lib/tests/l1/document_headers.rs#L805), [cache tests](../../change-detection/lib/src/capture/snapshot.rs#L337) |
| R13-F2.4 — Complete view and matcher | The 39-byte closed view and 900,015-byte complete undecided view were each selected once and parsed once per report in every mode. The in-memory snapshot uses the same selected view. [Public counter fixture](../../change-detection/lib/tests/l1/document_headers.rs#L805), [snapshot fixture](../../change-detection/lib/src/documentation/tests.rs#L678) |
| R13-F2.5 — Earlier early-stop and reported-bound controls | The original closed LF benchmark retained its effects and small footprint. The existing early-stop, overflow, invalid UTF-8, and line-ending fixtures kept their results. Their counter measures the reported end of the scan, which is why the newly measured R14-F1 regression escaped the existing assertions. [Prefix and boundary tests](../../change-detection/lib/src/documentation/tests.rs#L753), [line equivalence](../../change-detection/lib/src/documentation/frontmatter/tests.rs) |

## Verification and spec coverage

On macOS, `just test` ran 816 Level 1 tests in 21.689 seconds of nextest
time. The longest test was 3.348 seconds, with zero skips and zero tests
at or above five seconds. `just lint` passed for both crates, and
`just check-tier-coverage change-detection` found zero stranded tests.
Both crates declare their Level 1 integration binary. The feature's
observations are report data, stream behavior, and exit codes. Level 1
can establish those requirements through the public API and binary.
[Library targets](../../change-detection/lib/Cargo.toml),
[CLI targets](../../change-detection/cli/Cargo.toml)

| User-facing requirement | Verification |
|---|---|
| Explicit worktree, staged, and commit inputs with coherent identities | Level 1 public Git fixtures cover restored staged edits, modes, direct commit comparison with a dirty checkout, ambiguous renames, conflicts, unborn repositories, raw paths, missing objects, symlinks and submodules. The report schema and direct CLI fixture cover the comparison fields. [Capture](../../change-detection/lib/tests/l1/capture.rs), [public modes](../../change-detection/lib/tests/l1/analyze.rs), [CLI](../../change-detection/cli/tests/l1/cli.rs) |
| Structured configuration, side-local Cargo ownership and dependency effects | Level 1 fixtures cover literal and dotted keys, mapping and array order, scalar types, locator redaction, lockfile rows, workspace membership and inheritance, removed edges and transitive connecting paths. [Analysis](../../change-detection/lib/tests/l1/analysis.rs), [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs), [loader projections](../../change-detection/cli/tests/l1/loaders.rs) |
| Rust declarations, test placements, roles, and uncertainty | Level 1 fixtures cover duplicate declarations, changed spans, attribute and signature changes, mixed source and tests, conditional routes, macros, and generated code. The new mode and role tests verify the previous placement repair; the published boundary remains open. [Declaration fixtures](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [module fixtures](../../change-detection/lib/tests/l1/document_headers.rs) |
| Documentation matching, legacy matching, and limits | Level 1 public fixtures cover unchanged guides, removed declarations and inputs, changed manifests, malformed entries beside valid ones, legacy Sniff matching, moved files, and size limits. The direct CLI exercises below reveal the performance regression in the shared scan. [Acceptance fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header fixtures](../../change-detection/lib/tests/l1/document_headers.rs), [JSON and plain fixtures](../../change-detection/cli/tests/l1/loaders.rs#L557) |
| Known test inputs and advisory delivery | Level 1 fixtures cover embedded files, helpers, transclusions, declared cross-package inputs, and prompt exclusions. The library returns a report and leaves planner selection and evidence untouched. The study records the author's accepted `insufficient-data` result. [Public fixtures](../../change-detection/lib/tests/l1/analysis.rs), [analysis entry point](../../change-detection/lib/src/lib.rs#L120), [study](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| Deterministic JSON, text, and exit codes | Level 1 schema, serialization, and CLI process checks establish stable output, redaction, stream separation, help, and the distinction between successful, partial, failed, and invalid invocations. [Schema](../../change-detection/docs/change-report-v1.schema.json), [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs) |

### Measurements

I used the dev CLI and macOS `/usr/bin/time -l` on the saved fixtures.
For the 48 approximately 947 KiB LF guides, all twelve JSON reports
matched the saved pre-repair CLI byte for byte. The columns below show
user CPU seconds in worktree, pinned worktree, staged, and commit order.
The earlier and current memory results are close at roughly 52–55 MiB
in the worktree for the undecided shapes and 6–8 MiB for the closed
control across modes. [Repair measurements](log.md#implementation-of-review-findings-13)

| LF fixture | Before scan repair, saved runs | Review 14 |
|---|---:|---:|
| Unclosed three-dash opener | 2.57–2.64 / 2.60–2.64 / 0.13 / 0.13 | 1.69 / 1.69 / 0.04 / 0.04 |
| Unrepeated four-dash opener | 2.56–2.63 / 2.54–2.61 / 0.10 / 0.10 | 1.64 / 1.66 / 0.04 / 0.04 |
| Closed three-dash header | 1.53–1.57 / 1.54–1.58 / 0.08 / 0.08 | 1.52 / 1.52 / 0.04 / 0.04 |

The tracked-guide series below uses the repair's saved repositories.
Peak footprints are in MiB in worktree, staged, and commit order. Each
run produced two effects per guide. Replaying the older fixtures with
distinct bodies also gave 6.3 / 6.0 / 6.0 MiB for the 48 guides near
947 KiB, and 8.3 / 7.9 / 7.9 MiB near 3.8 MiB, with 96 effects in
each mode. [Earlier measurements](review-13.md#measurements)

| Tracked guides | Repair log after | Review 14 |
|---|---:|---:|
| 24 short | 6.2 / 6.0 / 6.0 | 6.3 / 6.1 / 6.1 |
| 48 short | 6.4 / 6.2 / 5.9 | 6.4 / 6.2 / 6.1 |
| 24 near 947 KiB | 6.2 / 6.0 / 5.9 | 6.3 / 6.1 / 6.1 |
| 48 near 947 KiB | 6.3 / 6.1 / 6.0 | 7.5 / 6.2 / 6.1 |
| 48 near 1.9 MiB | 6.5 / 6.2 / 6.2 | 6.5 / 6.4 / 6.3 |
| 24 near 3.8 MiB | 10.0 / 9.9 / 9.8 | 10.3 / 10.2 / 10.1 |
| 48 near 3.8 MiB | 10.2 / 9.8 / 9.9 | 10.4 / 10.0 / 10.0 |

The seven added-guide runs retained one effect per guide. In the same
size and mode order, they peaked at 4.1 / 3.8 / 3.7, 4.2 / 3.9 / 3.8,
5.9 / 4.6 / 4.6, 6.1 / 4.8 / 4.8, 7.9 / 5.7 / 5.7, 7.7 / 7.6 / 7.3,
and 8.0 / 7.6 / 7.6 MiB. The 48 four-dash controls retained all 48
diagnostics at 5.1 / 4.9 / 4.8 MiB. The unfenced control retained
its empty documentation result at 50.3 / 4.7 / 4.6 MiB. With an
unclosed LF guide twice the original size, the worktree took 3.27
user CPU seconds, compared with 3.31 before the review 12 scanner
change and 4.29 immediately before the review 13 scan repair on this
fixture. [Earlier added-guide and over-window measurements](review-13.md#measurements)

The repository replay `change repo --base '75c6281ee^' --head 75c6281ee --json`
produced all 1,077,345 bytes, byte-identical to the saved report, in
26.83 elapsed seconds at 383.7 MiB peak footprint. Review 13 measured
26.12 seconds and 385.8 MiB. The earlier five staged controls took
25, 75, 76, 26, and 17 ms for the small Rust edit, ordinary module
tree, build-script tree, cross-package import, and JSON edit. They
preserved the declaration counts and placements. [Review 13 measurements](review-13.md#measurements)

## Input Robustness Matrix

An invalid structured input produces a diagnostic at its path and written
location where available. Unavailable detail carries its scoped limit and
independent observations survive. The repair changed the envelope scan
and the selected view passed to YAML. It used the existing field validators
and strict loaders.

- TOML, JSON, and YAML public fixtures cover duplicate keys, trailing
  content, scalar types, array order, YAML tags and extra documents, and
  explicit null. Config values retain the distinction between empty,
  absent, and null wherever the format provides it. Cargo manifests and
  lockfiles share the TOML loader. Their separate table, string, boolean,
  list, dependency, and lock-record validators preserve valid siblings of
  invalid collection entries where the plan permits it. [Public matrix](../../change-detection/lib/tests/l1/robustness.rs),
  [CLI wiring](../../change-detection/cli/tests/l1/loaders.rs), [plan exceptions](plan.md#input-robustness-matrix)
- The fenced Markdown YAML loader has positive and malformed controls for
  duplicate keys, tags, unsupported keys, trailing content, and a second
  document. The `blast_radius` control matches a path. Absent and empty
  lists supply zero targets, while explicit or implicit null, the wrong
  whole type, mixed and all-invalid elements, and empty path strings
  produce located diagnostics. `kind` classifies valid matches, and a
  wrong shape leaves the match and supplies a diagnostic. [Public fields](../../change-detection/lib/tests/l1/robustness.rs#L2404),
  [strict fenced loader cases](../../change-detection/lib/src/documentation/tests.rs#L515)
- BOM, invalid UTF-8 after a reliable close, near-miss fences within the
  window, and the existing LF and CRLF overflow controls keep their
  established results. Lone CR has gaps in work accounting, incomplete
  results, and source positions. The finding tables include the clean
  corresponding shapes and consumers. I traced `serde(default)`,
  optional fields, `filter_map`, `unwrap_or_default`, and `.ok()` around
  the affected loaders. The changed UTF-8 handling keeps the valid
  prefix for the boundary scan. [Envelope controls](../../change-detection/lib/src/documentation/tests.rs#L753),
  [line reader](../../change-detection/lib/src/documentation/frontmatter.rs#L300)

## Unblocked Findings

### R14-F1 (medium): Markdown header scans repeatedly read past lone carriage returns

**Authority — regression.** The saved CLI built immediately before the
scanner repair processed 48 copies of an approximately 947 KiB
unterminated guide using lone carriage returns in 2.71 user CPU seconds.
The current CLI took 18.60 seconds and gave byte-identical JSON. A guide
with a closed fence made from the same padding rose from 2.77 to 18.97
seconds, retaining all 48 documentation effects. I reused the previous
guide workload's CI topic text and changed the line endings. A mixed
export with a single run of lone CR lines followed by LF was also slower.
Both shapes can occur in tracked or imported documentation. [Previous
scanner repair](log.md#implementation-of-review-findings-13)

The defect class is restarting the search for LF across the remaining
window for each earlier lone CR. In the `change-detection` library,
[`line_end`](../../change-detection/lib/src/documentation/frontmatter.rs#L404)
looks for LF before locating the first CR. Each subsequent
[`HeaderScan::closing`](../../change-detection/lib/src/documentation/frontmatter.rs#L287)
iteration can search most of those same bytes again. With no LF, the
total work grows quadratically with the number of similarly sized lines
even though the window is capped. The work counter records the end of the
decoded line and misses the lookahead. A small closed header can therefore
record an early stop while the search reads into its body.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R14-F1.1 | Disk capture of unpinned and pinned worktree guides | Convert the saved 48-copy guide padding to lone CR, with a recognized closing fence, without a closer, and with an unrepeated four-dash divider. | Closed, 2.77 → 18.97 s unpinned and 2.78 → 18.83 s pinned. Unclosed, 2.71 → 18.60 s and 2.68 → 18.33 s. Four-dash divider, 2.72 → 18.85 s and 2.70 → 18.62 s. The JSON and retained bounds held. | Find the first terminator using work proportional to the header examined. Preserve the effects and bounded fallbacks, with the reporting correction in R14-F2. |
| R14-F1.2 | Staged and committed object capture | Stage or commit the same CR guides. | The closed guide rose from 0.15 to 0.42 s in both modes. The unclosed guide rose from 0.13 to 0.39 s in both. The divider reached 0.40 s in both. Object reuse confines most of the extra work to one call per content. | Preserve object reuse and scan each selected window in linear work. |
| R14-F1.3 | Full-cache alias and exact rename, changed-file dispatch, and documentation matcher | Copy the unclosed CR guide to `.txt` and `.md`, then replay a separate exact rename from `.txt` to `.md`. | A single selection and one documentation parse survive in every mode. The staged alias and rename rose from 0.07 to 0.39 s, with identical JSON. The file dispatcher and matcher use the stored view and make no additional selection. | Keep one selected view and one YAML read. Make that selection linear. |
| R14-F1.4 | Cargo's Markdown module gate, with full bytes and with the header fallback | Replace the existing `notes.md` Rust module with a closed lone-CR envelope and its quoted Rust, with about 900 KB of release-note lines before the fence. | The module still gives the scoped limit, keeps its old placement, and adds no new placement. With the prefix-only disk read the report rose from 0.18 to 2.71 s. The staged full-reader route rose from 0.19 to 2.70 s. The probe counted two scans of the new 900,053-byte header, one for capture and one for placement. Four-dash closed and longer-line module controls show the same slowdown class. | Keep the same placement and scoped limit decisions. Both calls to the shared scanner must have linear cost. |
| R14-F1.5 | Early close, mixed line endings, and no-op controls | Leave a short lone-CR header ahead of the long body, then move the closer after a mixed run of CR and LF. Replay the same guides with LF, CRLF, and an unfenced opener. | The short CR header keeps its effect and records the selected length. The LF-first search still reaches into the body before both line decisions. The mixed closed worktree guide rose from 2.78 to 6.10 s. The LF and CRLF controls got faster, and the unfenced first line bypasses the closing search. | Stop looking for a terminator at the first LF or CR, allowing one byte for CRLF. Keep the fast controls and the existing structural decisions. |
| R14-F1.6 | Work measurement and in-memory test snapshots | Run the same CR alias and early-close guide with `analyze_recording_parses`. Read the test snapshot's `DocumentHeader` construction. | The counter records the reported end of the line, so a passing scan-length assertion coexists with repeated searches. The in-memory snapshot uses the same selector, so it has no independent search algorithm. | Exercise actual work on a supported CR and mixed input so the same regression fails the test. |

Find the first CR or LF in one forward pass and keep the fast LF and
CRLF cases, the current window, and the existing invalid-UTF-8
behavior. A small Level 1 work-count check can verify that the closing
search stops at the first terminator and advances across the window.
Repeat both LF and CR CLI timings against the saved binary. The
existing header-only fallback is sufficient for undecided input.
Update the source and skill descriptions of where the search stops.
A quarter-size CR fixture took 0.71 → 1.49 s. Doubling the original
body past the retained window took 4.24 → 22.74 s with byte-identical
JSON. The cap bounds how far the lookup can go and the repeated
searches still dominate the cost.
[Line reader](../../change-detection/lib/src/documentation/frontmatter.rs#L300),
[public work counter](../../change-detection/lib/src/lib.rs#L141),
[repository skill](../../.claude/skills/change-detection/SKILL.md#invariants)

### R14-F2 (medium): A lone carriage return can hide a frontmatter limit or diagnostic

**Authority — spec.** The outcome requires “explicit incomplete-analysis
reasons.” The plan caps Markdown frontmatter at 1 MiB and requires
`analysis_limit_reached` at the affected path. I used the unchanged-guide
fixture with a `blast_radius` match on an edited manifest. I grew its
`summary` until the closing fence lay past the 1 MiB plus 4 KiB window.
With LF, a completed report gives a documentation limit at
`docs/guide.md:1:1` on both sides. Changing just the opening newline
to lone CR removes the limit and the candidate is still absent. The
same decision hides `malformed_document` when an invalid UTF-8 byte
prevents reading a closer. The saved pre-repair CLI gives the same wrong
result, so this is a newly found sibling of the earlier header findings.
[Spec outcome](spec.md#outcome-and-delivery-boundary),
[plan rule 15](plan.md#necessary-rules)

The defect class is treating a frontmatter opener as absent when
reporting an incomplete read. The `change-detection` library's
[`read_document`](../../change-detection/lib/src/documentation/frontmatter.rs#L90)
uses `biscuit-file` to find the complete block. When recovery ends before
the closer it asks [`opens_with_fence`](../../change-detection/lib/src/documentation/frontmatter.rs#L462)
whether the file had opened a fence. That fallback splits on LF. Both
the structural selector and the complete-block extractor recognize a
lone CR after the opener, so the same file loses its limit or diagnostic
depending on how far analysis gets. [Shared extractor](../../biscuit-file/lib/src/frontmatter.rs#L177)

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R14-F2.1 | Header selection and incomplete-read fallback | Compare an unchanged 1,053,625-byte closed guide with LF, CRLF, a lone CR opener followed by LF, all CR, and BOM plus CR. Run worktree, staged, and commit comparisons. | The scanner keeps the bounded view. LF and CRLF produce the both-side limit at line 1, column 1. All shapes with a lone CR opener lose it. An LF opener followed by CR in the payload is clean. | A recognized three-dash opener and a closer beyond the retained window produce the same scoped size limit for each supported line ending. |
| R14-F2.2 | UTF-8 cut at the same fallback | Restore the short valid guide and introduce an invalid byte in its second YAML field before the closing fence. Repeat with the same opener shapes and all modes. | LF and CRLF produce `malformed_document` on both sides at the invalid byte. A lone CR opener drops the diagnostic. With an LF opener and subsequent CR lines the byte is correct, and the line and column are wrong as described in R14-F3. | Report the malformed header at the invalid byte once the opener is known. |
| R14-F2.3 | Complete extraction and decidable bounds | Restore the valid guide. Move an oversized payload's closer inside the scan slack, move the bad byte after a valid closer, and remove the closer from a small valid file. | The valid and invalid-body cases keep two matches. Every ending gets the size limit when the closer is visible and the payload exceeds 1 MiB. The complete short unclosed and unrepeated near-miss controls keep their existing no-declaration result. | Preserve the complete-header, overflow, and existing fallback results. |
| R14-F2.4 | Side-specific matcher, changed-file row, and JSON/plain output | Keep the old header short and change the new one to the oversized or invalid-UTF-8 guide. Reverse the commit comparison. Also run `--plain` on the unchanged-guide fixture. | The file keeps its Markdown label and the good side keeps one effect. With LF the limit or diagnostic flips sides. With CR both CLI formats omit the record, including the guide path in the plain output. | Apply the size limit or malformed-header diagnostic to the affected side, preserve the good effect and file row, and keep exit 0 for the completed report with incomplete detail. |
| R14-F2.5 | Cargo's closed-envelope check and native configuration loaders | Reuse the bounded module fixture and the same guide with a short closed header. Inspect the independent config routes. | Cargo correctly uses the closed-envelope decision and reports `module_path_unknown` when it sees the closer. It follows the existing full-reader rule outside the window. TOML, JSON, and YAML have no Markdown fence fallback. | Keep the Cargo placement rule and the separate native loaders. |

Use the same first-line boundary for incomplete frontmatter reporting
that the extractor uses for a complete block. Preserve the distinction
between an invalid byte, a window cut, and the end of a complete file.
Verify the limit and diagnostic through the public report for LF,
CRLF, lone CR, and a mixed export. The scanner can keep the same
bounded fallback and the four-dash decision can stay as it is.
[Frontmatter reader](../../change-detection/lib/src/documentation/frontmatter.rs#L107),
[report projection](../../change-detection/lib/src/documentation.rs#L207)

### R14-F3 (medium): Structured report locations count lone carriage returns as text

**Authority — defect.** In the `change-detection` library, the report's
[`Position::at`](../../change-detection/lib/src/report.rs#L275)
converts a parser's byte offset to a user-visible line and column.
An existing guide with `kind: 42` on its third line correctly reports
the field at line 3, column 7 with LF. Converting the guide to lone CR
places the same diagnostic at line 1, column 32. A guide with an LF
opener and CR inside its YAML also points to the wrong line after a
lone CR. The CLI gives editors and readers the wrong written location
for accepted document and configuration text. [Spec location requirement](spec.md#library-cli-and-planner-boundaries),
[report position contract](../../change-detection/docs/report.md#paths-and-locations)

The defect class is converting established byte offsets with an
LF-only line counter for inputs whose readers recognize lone CR. The
byte offsets still identify the range. The same public conversion
publishes both endpoints through `Span::of` and first endpoints through
`Span::starting_at`. The Cargo TOML readers and the Rust extractor have
their own input rules, which the controls below exercise or bound.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R14-F3.1 | Frontmatter field and element spans | Convert the guide with invalid `kind`, a wrong `blast_radius` whole field, an invalid list element, and an unresolved target to lone CR. | LF and CRLF point to the written lines. For CR, the `kind`, whole field, list member, and unresolved-target limit all move to line 1 with unchanged byte offsets. Valid declarations still match. | Preserve original byte offsets and give each field or element's written line and column. |
| R14-F3.2 | Fenced YAML loader and UTF-8 cut locations | Repeat the conversion for duplicate keys, a tag, multiple documents, malformed YAML and a mixed UTF-8 cut with LF then CR. | The fenced YAML problems retain their agreed byte offsets, but the CR-only variants collapse to line 1. The mixed UTF-8 case reports line 2, column 47 for a byte on line 3, column 16. | Count the actual line boundaries in translated payload spans and cut diagnostics. |
| R14-F3.3 | Native JSON and YAML change locations and diagnostics | Use the same LF, CRLF, and CR conversion for a small config with an edited second field, a duplicate JSON key, and a tagged YAML value. Check JSON and `--plain`. | JSON reports its value at line 1, column 42 with CR, where the LF control reports 3:12. The YAML key moves from 2:1 to 1:22. The plain duplicate-key and tag diagnostics also collapse to line 1, as does the plain `kind` warning. | The start and end locations describe where the change or diagnostic was authored in each compared input. |
| R14-F3.4 | Native TOML, Cargo manifest, and lockfile | Replay the invalid typed dependency and lock version with LF, CRLF, and lone CR, plus a valid TOML scalar edit. | LF and CRLF preserve the field locations. TOML rejects standalone CR for these files and keeps malformed-input diagnostics with no invented structured result. | Preserve the existing TOML acceptance and rejection decisions. |
| R14-F3.5 | Other location sources | Trace Rust declarations and changed ranges, file paths, and pre-parser diagnostics. | Rust facts are obtained with the extractor's own source spans. The changed-range and file-level paths do not translate these structured-input positions. Capture errors supply paths independently. | Keep those source and capture conventions. |

Correct the shared byte-to-position conversion for structured readers
that accept lone CR. Keep the zero-based byte offset and count CRLF as
one line break. Verify the changed-value locations and representative
Markdown spans through the public result, then check a plain diagnostic
at a field with a lone-CR predecessor. [Shared conversion](../../change-detection/lib/src/report.rs#L275),
[configuration locations](../../change-detection/lib/src/config.rs#L473),
[frontmatter locations](../../change-detection/lib/src/documentation/frontmatter.rs#L477)

### R13-F1 (medium): Fenced Markdown placement guidance omits the header window

**Authority — spec.** Delivery and acceptance requires “package topic
pages” and the outcome requires “explicit incomplete-analysis reasons.”
The remaining part of review 13's `R13-F1.7` is to document when a
Markdown-path module gets the fence decision and when the size limits
apply. The report and overview currently promise that every closed fence
gives `module_path_unknown` in every mode, regardless of size. They
omit that capture and module discovery must see the closer within 1 MiB
plus 4 KiB. [Report](../../change-detection/docs/report.md#limits-and-diagnostics),
[overview](../../change-detection/docs/overview.md#limits),
[acceptance](spec.md#delivery-and-acceptance)

The defect class is an unqualified documentation promise about a
bounded classification. Starting with the public `notes.md` module
fixture, I left the Rust excerpt in its YAML summary and put about
1.2 MiB of release-note comment lines before the closing fence. The
disk-only worktree reported a Cargo size limit. After staging, the same
bytes could be read in full and established a new `notes::deep`
placement in pinned worktree, staged, and commit comparisons. The
three-dash guide still emitted the documentation size limit on the
new side. A four-dash opener with its repeat beyond the window also
followed the normal full-read route where bytes were available. The
repair log already discloses this boundary. [Public module fixture](../../change-detection/lib/tests/l1/document_headers.rs#L942),
[repair decision](log.md#implementation-of-review-findings-13)

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R13-F1.7 | Report, diagram, limit definition, overview, and their caller-skill mirrors | Compare a within-window closer followed by a large body with the same closer moved outside the window. Replay in disk-only and pinned worktree, staged, and commit modes. | With the early closer all modes gave `module_path_unknown`. With the late closer the report followed the file-availability rules above. The report and overview promise the first outcome for both shapes, and both caller pages inherit the promise. | State which fence decisions the bounded scan can establish and what happens when it cannot. Qualify the size language in the diagram and limit description. |
| R13-F1.8 | Repository skill and full-reader source documentation | Trace the same two fixtures from the documentation view to the module consumer. | The repository skill and `Snapshot::read` documentation describe shared fence handling without consistently stating the header window. The cache comment's claim that module discovery declines detected fenced Markdown holds under that window. | State the existing recognition bound wherever the placement guarantee is described and retain the separate full-read and capture limits. |
| R13-F1.9 | Module and documentation controls | Repeat the original short fenced, genuine Rust, and unavailable-object fixtures. | All original placements, limits, documentation effects, and required-read diagnostics agree with the bounded decision. | Preserve these outcomes. |

Qualify the published guarantee where the fence rule is introduced.
Say that a closer inside the header window makes the decision
independent of body size. When the scan cannot recognize a closed
envelope, the full-read rule applies. Keep the current bounded behavior
recorded by the previous repair. [Shared envelope decision](../../change-detection/lib/src/documentation/frontmatter.rs#L204),
[Cargo module consumer](../../change-detection/lib/src/cargo/targets.rs#L287),
[caller mirrors](../../change-detection/docs/use-skills/use-change-detection/SKILL.md)

## Blocked Findings

None.

## Recurrence

- **R14-F1 is a regression caused by the repair of review 13's R13-F2.**
  It also repeats the unnecessary scanning work class in review 12's
  R12-F2. The prior sweep compared output and recorded offsets for
  lone CR and timed the LF workload. It missed the work done by the
  terminator search on input with lone CR before the next LF or no LF
  at all. The affected sites are worktree capture, staged and committed
  object capture, aliases and cache promotion, the Cargo gate, and the
  test counter. The repair can keep the window and existing outcomes
  by changing the shared search for the first terminator. [Review 13 scanner finding](review-13.md#r13-f2-medium-scanning-an-undecided-markdown-header-takes-materially-longer),
  [review 12 scan finding](review-12.md#r12-f2-medium-markdown-capture-scans-bodies-and-repeats-frontmatter-parsing)
- **R14-F2 is a newly found sibling of review 10's R10-F1 and review 12's
  R12-F2.** The earlier sweeps covered oversized LF headers and lone-CR
  closed controls. They missed the fallback that recognizes the opener
  again after the closer becomes unreadable. The equivalent before and
  after results confirm that the scanner repair did not introduce it.
  [Review 10 size findings](review-10.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects),
  [review 12 scan findings](review-12.md#r12-f2-medium-markdown-capture-scans-bodies-and-repeats-frontmatter-parsing)
- **R14-F3 is a newly found sibling of the location class in review 4's
  R4-F3, review 5's R5-F4, and review 6's R6-F5.** Those sweeps checked
  where Cargo chose a byte range for the authored field. This case
  affects the conversion shared by already known positions and crosses
  the Markdown, YAML, and JSON paths. The earlier repairs do not need
  changes to their field selection. [Review 4](review-4.md#r4-f3-medium-inherited-dependency-diagnostics-point-to-the-wrong-manifest-field-or-span),
  [review 5](review-5.md#r5-f4-medium-cargo-dependency-diagnostics-can-point-away-from-the-written-field),
  [review 6](review-6.md#r6-f5-medium-cargo-lockfile-diagnostics-point-to-record-headers-instead-of-written-values)
- **R13-F1.7 remains partially fixed.** It repeats the size-guidance
  class of review 12's last R10-F1 instance. The prior repair correctly
  bounded envelope recognition but its guidance omitted that
  qualification when describing the result at different file sizes.
  State the same boundary in the topic pages and their mirrors. [Review 13 placement finding](review-13.md#r13-f1-high-fenced-markdown-can-establish-a-rust-test-placement),
  [review 12 size guidance](review-12.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects)

## Implementation-record corrections

The repair log now limits its scan-reuse claim to the tested paths and
describes the work that the scanner's reported end offset misses.
It also qualifies the description of what is reported when a closer lies past
the header window. The dated correction records the CLI timing, diagnostic
and public work-counter replays. [Dated corrections](log.md#record-corrections-2026-11-29-review-14)
