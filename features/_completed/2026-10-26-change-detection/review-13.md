---
$schema: feature-review.yaml
ready: false
findings:
  - 'R13-F1 (high): Fenced Markdown can establish a Rust test placement'
  - 'R13-F2 (medium): Scanning an undecided Markdown header takes materially longer'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T14:40:08-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-13.md
previous: 2026-10-26-change-detection/review-12.md
next: 2026-10-26-change-detection/review-14.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 13 of Change Detection

Change Detection needs another repair before production. The previous
missing-object cases now preserve readable worktree inputs, and copied
guides with closed fences keep their documentation results with much less
memory. Two new cases remain. A Rust code example inside YAML frontmatter
can establish a false test placement. The scanner also takes materially
longer when a large guide opens with a fence but has no matching closer.

## Previous Finding Verification

The twelve child rows in the latest repair ledger cover the two review 12
findings and the last instance carried from review 10. Earlier reviews
contain no `Human rulings` section. The spec's rulings on captured manifests
and advisory-only delivery still apply. [Review 12](review-12.md),
[repair ledger](log.md#implementation-of-review-findings-12), [spec rulings](spec.md)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R12-F1 — A referenced Git blob can replace readable worktree module bytes | R12-F1.1–.6 | **verified fixed** | The public tests and CLI replays preserved the placements and effects from the captured copy, retained the Git-only failures, and confirmed both size bounds. | None in the required cases. R13-F1 uses different content at the module path and concerns the validity of its placement. |
| R12-F2 — Markdown capture scans bodies and repeats frontmatter parsing | R12-F2.1–.5 | **verified fixed** | Closed guide headers stop at the deciding line and leave YAML analysis to the content cache. The original undecided cases keep their results and bounded window. The instance checks below cover both. | R13-F2 records a new runtime regression in the undecided case and additional repeated structural work. |
| R10-F1 — Markdown body size can hide valid documentation effects | R10-F1.13 | **verified fixed** | The report and overview explain the full-reader size cap and the lower bound for worktree-only bytes. Public tests and CLI replays confirm the bounds and preserve large-guide documentation effects. | None for the size guidance. R13-F1 identifies a separate overstatement about what happens when a module opens with a closed fence. |

| Required instance | Verification evidence |
|---|---|
| R12-F1.1 — Staged module object unavailable | With the old short module intact and its staged replacement still on disk, removing or corrupting the index blob left the worktree report `completed` with `notes::deep`. Staged and commits exited 1 with the new-side object error at `pkg/src/notes.md`. [Public fixture](../../change-detection/lib/tests/l1/document_headers.rs#L568) |
| R12-F1.2 — HEAD and index name the same unavailable module | The unchanged short module's captured copy served both sides of the comparison. Worktree analysis kept the module path and completed. Staged and commits reported the unavailable object and emitted no test changes. [Public fixture](../../change-detection/lib/tests/l1/document_headers.rs#L607) |
| R12-F1.3 — Ordinary and moved Markdown guides | The public fixture asserted four effects for the unchanged and renamed guides, including both sides. The CLI replays confirmed that removing the disk copy yields the located old-side error and no effect for that guide. [Public fixture](../../change-detection/lib/tests/l1/document_headers.rs#L638) |
| R12-F1.4 — Git-only modes | The module, unchanged guide, and rename controls all returned exit 1 with `object_missing` or `object_unreadable` when the report needed the damaged object. These failed reports contain no inferred placements or effects. [Object capture](../../change-detection/lib/src/capture/snapshot.rs#L144) |
| R12-F1.5 — Renames to an unsupported suffix | JSON, Rust, `Cargo.toml`, `Cargo.lock`, and Markdown renamed to `.disabled` kept their detailed-side label and the new-side unsupported-format limit when the readable copy was on disk. The damaged staged and committed controls failed without detail. The earlier oversized rename sweep also preserved the Markdown label and scoped size limits. [Rename fixture](../../change-detection/lib/tests/l1/rename_routing.rs) |
| R12-F1.6 — Module size controls | The short disk-only Rust module placed its descendant. The disk-only closed-header fixture with a body emitted a located Cargo limit. With an intact object, a Rust module just above the header window placed its descendant in every mode. The 9 MiB fixture had a limit on each side. [Disk-only controls](../../change-detection/lib/tests/l1/document_headers.rs#L430), [pinned controls](../../change-detection/lib/tests/l1/document_headers.rs#L697) |
| R12-F2.1 — Worktree prefix selection | The small-shape equivalence test and the named envelope tests passed. The 48-copy closed four-dash replay retained the same 48 diagnostics and used 5.2 MiB of peak footprint, down from 53.3 MiB using the saved pre-repair executable. [Envelope tests](../../change-detection/lib/src/documentation/tests.rs#L751) |
| R12-F2.2 — Pinned closed guide and Git-only capture | The known worktree replay kept 48 diagnostics at 5.2 MiB. The staged and committed controls each selected one 41-byte view for identical closed guides with a body, and made one documentation parse. The worktree takes a bounded prefix while reading each disk file and shares the selected result by object id. [Capture](../../change-detection/lib/src/capture.rs#L552), [cache](../../change-detection/lib/src/capture/snapshot.rs#L93) |
| R12-F2.3 — Full-byte aliases and memory snapshot | Both cache unit tests passed. In the staged and committed alias replays with a closed header and body, the public counter observed one prefix selection and kept the full reader's output. The test-only memory snapshot uses the same structural selection. [Cache tests](../../change-detection/lib/src/capture/snapshot.rs#L323), [memory snapshot](../../change-detection/lib/src/documentation/tests.rs#L691) |
| R12-F2.4 — Documentation outcomes and parse reuse | The public copied-guide test asserted one documentation parse per text. The one- and 48-guide CLI replays yielded respectively one or 48 matches for intact fences, one or 48 line-1 diagnostics for four dashes, and no matches or diagnostics for the unfenced control. JSON and plain projection tests passed. [Public counter test](../../change-detection/lib/tests/l1/document_headers.rs#L743), [CLI fixtures](../../change-detection/cli/tests/l1/loaders.rs) |
| R12-F2.5 — Ambiguous envelopes | LF, CRLF, lone CR, BOM, invalid UTF-8, incomplete fences and overflow kept their expected results in the public and envelope tests. When a fence remains undecided at the window, the report preserves the existing fallback. R13-F2 measures the cost of reaching this boundary. [Envelope tests](../../change-detection/lib/src/documentation/tests.rs), [public headers](../../change-detection/lib/tests/l1/document_headers.rs) |
| R10-F1.13 — Retention and full-reader guidance | The full-reader table and overview state 8 MiB for full reads and 1 MiB plus 4 KiB for retaining a disk-only Markdown-path module. The repository skill and `Snapshot::read` state the distinction. The within-bound and 9 MiB controls pass in each mode, and oversized ordinary guides still yield effects. [Report](../../change-detection/docs/report.md#limits-and-diagnostics), [overview](../../change-detection/docs/overview.md#limits), [repository skill](../../.claude/skills/change-detection/SKILL.md#invariants) |

## Verification and spec coverage

On macOS, `just test` in `change-detection/` ran all 808 Level 1 tests in
21.936 seconds of nextest time with zero skips. The longest test was
3.491 seconds. `just lint` passed for both crates. The tier audit found zero
stranded tests, and both crates declare the Level 1 integration binary.
The two new findings are outside the passing suite. [Library targets](../../change-detection/lib/Cargo.toml),
[CLI targets](../../change-detection/cli/Cargo.toml)

| User-facing requirements | Verification level and result |
|---|---|
| Worktree, index and direct commit comparisons, staging, raw paths and entry changes | Level 1 public Git and CLI fixtures cover staged bytes independent of disk, undone staged edits, unborn and conflicted repositories, clean and dirty checkouts, unreadable objects, exact and ambiguous renames, file modes, symlinks and submodules. [Capture fixtures](../../change-detection/lib/tests/l1/capture.rs), [CLI invocations](../../change-detection/cli/tests/l1/cli.rs) |
| Typed configuration changes, Cargo ownership, dependencies, lockfile resolutions and transitive effects | Level 1 fixtures verify literal keys, locations, scalar types, array order, side-local membership and inheritance, retained old edges, conditional paths and cycles. JSON and plain tests check redaction. [Analysis](../../change-detection/lib/tests/l1/analysis.rs), [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs), [loader projections](../../change-detection/cli/tests/l1/loaders.rs) |
| Rust declarations, test identities and uncertainty | Level 1 fixtures assert roles, duplicate names, unassigned edits, visibility and signature changes, macro and generated-code limits, file-local references, and side-local targets. The direct fenced Markdown test exposed R13-F1. [Declarations](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [parse reuse](../../change-detection/lib/tests/l1/parse_sharing.rs) |
| Documentation candidates and legacy matching | Level 1 fixtures cover unchanged guides, deleted targets, removed declarations, malformed entries alongside valid entries, changed manifests, and Sniff's existing behavior. Direct CLI replays confirm the reported effects and reveal the runtime regression in R13-F2. [Documentation acceptance fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header controls](../../change-detection/lib/tests/l1/document_headers.rs) |
| Known test inputs and advisory delivery | Level 1 fixtures cover embedded files, helpers, transclusions, declared cross-package inputs, and prompt exclusions. The entry point only returns an advisory report, and the saved savings study records the author's accepted `insufficient-data` endpoint. [Public fixtures](../../change-detection/lib/tests/l1/analysis.rs), [analysis entry point](../../change-detection/lib/src/lib.rs#L120), [study](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| Deterministic JSON, plain text, streams and exit codes | Level 1 schema, CLI process and serialization tests check stable output, success and failure outcomes, diagnostics, and stream separation. These requirements concern report data and exit codes and are verifiable at Level 1. [Report schema](../../change-detection/docs/change-report-v1.schema.json), [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs) |

### Measurements

I repeated the tracked-guide fixture from review 12 with the current dev
CLI and macOS `/usr/bin/time -l`. Peak footprints are in MiB in worktree,
staged, and commit order. Each run completed with two documentation
effects per guide. [Review 12 measurements](review-12.md#measurements)

| Guides | Review 12 | Review 13 |
|---|---:|---:|
| 24 short | 4.2 / 4.0 / 4.0 | 4.2 / 4.0 / 3.9 |
| 48 short | 4.4 / 4.2 / 4.0 | 4.5 / 4.2 / 4.1 |
| 24 at about 947 KiB | 7.8 / 8.1 / 7.8 | 6.1 / 6.0 / 5.0 |
| 48 at about 947 KiB | 7.1 / 6.5 / 6.4 | 6.4 / 6.0 / 6.0 |
| 48 at about 1.9 MiB | 8.9 / 8.8 / 8.3 | 6.3 / 6.0 / 6.0 |
| 24 at about 3.8 MiB | 8.9 / 8.3 / 8.3 | 8.0 / 7.8 / 7.8 |
| 48 at about 3.8 MiB | 9.0 / 8.8 / 8.7 | 8.3 / 8.0 / 8.0 |

The committed repository replay `change repo --base '75c6281ee^' --head
75c6281ee --json` produced 1,077,345 bytes, byte-identical to the repair's
saved JSON. It took 26.12 seconds and peaked at 385.8 MiB. The repair
recorded 58.33 seconds and 382.0 MiB under a different host load. The five
staged controls took 25, 76, 74, 24 and 16 ms for the small Rust edit,
ordinary module tree, build-script tree, cross-package import and JSON
edit respectively. They retained the same declarations and placements.
[Repair measurements](log.md#implementation-of-review-findings-12), [earlier staged controls](review-12.md#measurements)

The 48 identical guide copies used in the repair log retained all 48
intact effects at 5.1 / 4.9 / 4.9 MiB, all 48 four-dash diagnostics at
5.2 / 5.0 / 4.8 MiB, and no observations for the unfenced fixture at
50.3 / 4.8 / 4.7 MiB. The unfenced worktree control still includes
the bounded full-file fallback for Rust paths. R13-F2 uses the same
guide body and changes the opening or closing fence.

I also repeated the repair log's full size series with byte-identical
guides added on the new side. Each comparison completed with one effect
per guide. The footprints, in the same size and mode order as the table
above, were 4.0 / 3.8 / 3.7, 4.3 / 4.0 / 3.8, 4.9 / 4.7 / 4.6,
5.1 / 4.8 / 4.8, 6.1 / 5.9 / 5.6, 7.8 / 7.6 / 7.5, and
8.1 / 7.7 / 7.6 MiB. [Repair series](log.md#implementation-of-review-findings-12)

## Input Robustness Matrix

An invalid structured input produces a diagnostic scoped to its path and
written location when available. Unreadable detail keeps its limit and any
independent observations. The review 12 repair changed the Markdown
envelope selection and which bytes feed full-file reads. It left the
load-bearing YAML and Cargo field validators in place.

- **Native config loaders.** Public fixture controls and CLI wiring passed
  for TOML, JSON, and YAML. The cases cover duplicate keys, trailing
  content, scalar types and order, YAML tags and additional documents,
  and explicit null distinct from empty and absent values when the format
  allows it. [Public matrix](../../change-detection/lib/tests/l1/robustness.rs),
  [CLI loaders](../../change-detection/cli/tests/l1/loaders.rs)
- **Cargo manifests and lockfiles.** The public matrix covers the shared
  table, string, boolean, list, dependency and lock-record validators. A
  missing field uses the convention documented in the plan where one
  exists. An invalid written field keeps its diagnostic and prevents a
  dependent claim from being established. Mixed collections retain
  independent valid siblings. [Plan exceptions](plan.md#input-robustness-matrix),
  [Cargo validator](../../change-detection/lib/src/cargo/shape.rs),
  [public matrix](../../change-detection/lib/tests/l1/robustness.rs)
- **Markdown frontmatter.** The distinct fenced loader checks duplicate
  keys and their translated locations, bad trailing or second-document
  content, tags, and unsupported keys. An absent `blast_radius` supplies
  no declaration. An empty list supplies zero targets. Explicit and
  implicit null, bad whole fields, mixed and all-invalid lists, and empty
  path strings produce diagnostics. A written `kind` classifies otherwise
  valid matches, and invalid shapes keep their location. The envelope
  controls preserve fence diagnostics, limits, and valid effects.
  [Public frontmatter and declaration cases](../../change-detection/lib/tests/l1/robustness.rs),
  [envelope sweep](../../change-detection/lib/src/documentation/tests.rs)
- **Load-bearing defaults.** I traced the validators and projections for
  optional values, `serde(default)`, `filter_map`, `unwrap_or_default` and
  `.ok()`. The changed prefix selector uses the valid UTF-8 prefix for
  boundary decisions and delegates reporting to the existing reader.
  The Cargo module consumer independently treats captured Markdown as
  recoverable Rust syntax in R13-F1. [Envelope selector](../../change-detection/lib/src/documentation/frontmatter.rs#L177),
  [module consumer](../../change-detection/lib/src/cargo/targets.rs#L287)

## Unblocked Findings

### R13-F1 (high): Fenced Markdown can establish a Rust test placement

**Authority — spec.** “Identify tests by package and target when those are
known, plus module path and declaration name on each side.” The spec also
requires the report to keep uncertainty and separate it from established
relationships. In the existing `notes.md` Rust module fixture, replace the
module with Markdown whose YAML `summary: |` contains the original
`#[path = "deep.rs"]` and `mod deep;` as a code example. Edit the test in
`deep.rs` as the fixture already does. With the closing fence at the end of
the file, `change repo --json` reports one modified test at
`notes::deep::probe` with both old and new paths and no limit at
`notes.md`. The new module contains only documentation. The old placement
is still supported by genuine Rust bytes. [Spec test identities](spec.md#tests-and-coverage),
[module fixture](../../change-detection/lib/tests/l1/document_headers.rs#L530)

The defect class is accepting code recovered from a known Markdown
envelope as a side-local Rust module route. In the `change-detection`
library, [`walk`](../../change-detection/lib/src/cargo/targets.rs#L254)
reads a Rust target's module tree and uses the returned routes for test
identity and build-script participation. A full byte source can feed the
code example to the Rust recovery parser. The unpinned worktree control
with a body happens to avoid this because capture retains only the prefix.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R13-F1.1 | Disk-only Markdown at an ordinary Rust module path | Replace `notes.md` with the fenced YAML example and end the file at the closing line. Repeat with a brief Markdown body and with four-dash fences. | The header-only file establishes `notes::deep` on both sides. With a body the new side emits a located limit and leaves its placement unknown. Both fence variants show the same split. | Decline the new placement with a located limit when the file opens with the recognized closed Markdown envelope. Keep the old placement. |
| R13-F1.2 | Full reads in known worktree, staged and commit modes | Stage or commit the same edits, with and without the body, while keeping the object readable. | The Markdown examples establish `notes::deep` on both sides in all three reads. The false placement survives adding the body. | Make the same side-local Rust placement decision in every mode. Preserve Git-object failures when an actual required read fails. |
| R13-F1.3 | Cargo explicit Rust target root | Point `[[test]]` at the same `notes.md` and repeat the edit. | The full-read routes report an established `checks` test-target placement at `deep` on both sides. The prefix-only worktree route leaves the new module path unknown. | Retain the declared target metadata and old placement. Its Markdown contents cannot establish a descendant on the new side. |
| R13-F1.4 | Build-script tree and its role projection | Import the same module from `build.rs` and edit the descendant test. | Full reads add a `build_script` limit with side `both` to `deep.rs`. The disk-only prefix case gives that limit on the old side only. | Keep the old-side evidence for the actual build-script route and report a scoped limit for the new branch. |
| R13-F1.5 | Declaration roles and conditional compilation limits | Give the edited Rust file a genuine ordinary route. Put the Markdown alias behind `#[cfg(test)]` and edit an ordinary helper and the existing test in the descendant. | With full reads, the Markdown route adds a `test` role to the ordinary helper and a new-side `conditional_compilation` limit to the descendant. The disk-only prefix control reports the helper as production only. | Keep the genuine production role. Report uncertainty on the Markdown branch without attributing its test gate to the descendant. |
| R13-F1.6 | Documentation matcher, file row and genuine Rust controls | Replay the valid three-dash header, four-dash typo, and original Rust `notes.md` in the same routes. | The document gives its own effect or a four-dash diagnostic. Actual Rust establishes the ordinary and explicit placements and build-script involvement. These controls are clean. | Preserve the documentation result, file row, genuine Rust paths and normal syntax recovery on Rust files. |
| R13-F1.7 | Full-reader guidance and source comments | Compare the two disk-only worktree shapes from .1 with the report, overview, caller skill mirror and `GitSnapshot::read` comment. | The guidance says adding a closed block makes the worktree route a limit. The example ending at the fence supplies full bytes and produces no such limit. | Describe how the shared Rust-placement check handles recognized fenced Markdown and when a size limit applies. |

Reject the recognized closed Markdown envelope before Rust module recovery
for that path. Use the existing located uncertainty or size outcome
for the unestablished route. Cover one genuine Rust control, both extents of
the fenced input, and the target, role and build-script projections at Level 1.
Use the same structural fence decision as documentation. The repair can
leave broader Rust syntax recovery intact. [Full reader](../../change-detection/lib/src/capture/snapshot.rs#L266),
[Rust module facts](../../change-detection/lib/src/source.rs#L112),
[full-read example](../../change-detection/docs/report.md#limits-and-diagnostics)

### R13-F2 (medium): Scanning an undecided Markdown header takes materially longer

**Authority — regression.** The repair's saved pre-change dev CLI ran the
48-guide workload with the same report results and substantially less
CPU time when the guide lacked a closing fence. Starting from the repair's
947 KiB guide, remove its closing fence and keep the body. I used padding
from the CI guide and replaced its standalone three-dash lines with
asterisks so that the appended text would supply no accidental close.
The current dev CLI's worktree run rose from 1.65 to 2.57 user CPU
seconds. A leading four-dash Markdown divider with no repeated fence
rose from 1.64 to 2.56 user CPU seconds. Both commands completed
with the same documentation observations as before. These are ordinary
Markdown forms and the scan remains within its specified window.
[Repair sample](log.md#implementation-of-review-findings-12), [plan bound](plan.md#necessary-rules)

The defect class is doing avoidable structural work to resolve or reuse a
bounded Markdown prefix. In the `change-detection` library,
[`header_len`](../../change-detection/lib/src/documentation/frontmatter.rs#L177)
decides how many document bytes to keep. For a possible opener, the
closing-line search decodes each character and then validates the line
slice again. Readers can also discard or recompute a prefix that has
already been selected.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R13-F2.1 | Unpinned and pinned worktree capture | Run 48 copies of the previous 947 KiB fixture with the closer removed, or with an opening four-dash divider and no repeat. Test before and after staging. | Removing the closer increased user time from 1.65 to 2.57 s unpinned and 1.79 to 2.58 s pinned. The divider increased it from 1.64 to 2.56 s and 1.80 to 2.53 s respectively. The output and the existing memory bounds held. | Keep the bounded fallback and its output without the material scan cost increase. |
| R13-F2.2 | Staged and committed object capture | Stage or commit the same copies. | Object-id reuse limits the increase to one structural selection per content. The unterminated sample still moved from around 0.03 to 0.07 user CPU seconds. The divider sample moved from around 0.03 to 0.04–0.05 s. | Use the same efficient bounded search on both stored-object routes. |
| R13-F2.3 | Header-to-full cache promotion and full-file aliases | Rename the unterminated guide from `.txt` to `.md`, and copy the same bytes to both suffixes. Run the public counter with the undecided window at 1 MiB plus 4 KiB. | With the full-reader alias, the counter records two 1,052,672-byte scans in each mode. The Markdown-only control records one. For the short closed header with a body, the worktree rename selects the header twice, while staging and commits select it once. Both full and header outputs survive. | Reuse an already selected view when caching the full bytes or handing the view to a consumer. Keep the independently requested full read. |
| R13-F2.4 | Matcher and memory snapshot | Give the same guide a closed header with no body, or an undecided opening with a complete input below the window. Compare with its closed-header-and-body control. | The matcher runs selection again when the returned view is complete. The public counter records two 39-byte scans for the short header and two 900,015-byte scans for the complete undecided guide in all three modes, with one documentation parse per text. The test-only snapshot uses the same prefix selector. | Carry the selected length through the snapshot so the matcher can use it directly. Preserve one semantic parse and located outcomes. |
| R13-F2.5 | Early-stop and reported-bound controls | Restore the closed three- or four-dash fence, or remove the opener and closer. Compare with the existing public overflow, invalid-byte and line-ending cases. | The closed guides retain their effects or located diagnostics with less memory. The unfenced control has no metadata. Oversized headers retain the located limit. These outcome controls are clean. | Keep these results, the existing frontmatter window and early stopping at a decisive line. |

Use a line-oriented search within the existing byte window, with UTF-8
handling that preserves the current decisions at invalid bytes and cuts.
Keep the selected boundary with the header across full-file reads. The
remaining ambiguous inputs can stay on the existing bounded fallback, with
the same limits and diagnostics. No further fence recovery is needed.
[Structural scan](../../change-detection/lib/src/documentation/frontmatter.rs#L254),
[object cache](../../change-detection/lib/src/capture/snapshot.rs#L71),
[documentation reader](../../change-detection/lib/src/documentation.rs#L183)

Two additional runs put the unterminated worktree case at 1.69–1.71 user
CPU seconds before and 2.62–2.63 after. Doubling the body past the
frontmatter window kept the located limit and moved the worktree case from
3.11–3.21 to 4.09–4.15 user CPU seconds. Both runs support the regression
even when the comparison is limited to CPU time on the same host.

## Blocked Findings

None.

## Recurrence

- **R13-F1 is a newly found sibling of the module-placement class in review
  7's R7-F2, review 8's R8-F2 and review 10's R10-F1.10.** Those sweeps
  established valid Markdown-path Rust and checked which readers could
  reach it. The worktree size-limit control in review 12's R12-F1.6 covered
  a closed header with a body. The earlier sweeps missed a complete
  fenced block returned as full bytes and the projections driven by
  recovered declarations from it. The repair belongs at the common
  module reader and should keep the established Rust routes.
  [Review 7 placement](review-7.md#r7-f2-high-rust-reports-lose-test-roles-and-target-identities-established-by-module-placement),
  [review 8 placement](review-8.md#r8-f2-high-rust-module-walks-omit-statically-resolved-placements),
  [review 10 header coverage](review-10.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects)
- **R13-F2 is a runtime regression from the R12-F2 repair and repeats
  the unnecessary-work class in review 1's R1-F3.** Review 12 measured
  the decisive-header route and checked semantics at the fallback. The
  repair made the borrowed fallback window slower to scan and left two
  routes that can reselect an already bounded view. The smallest repair
  keeps the early stop and minimum retained view, speeds up the fallback
  search, and carries the selection across the reader handoff.
  [Review 12 scan finding](review-12.md#r12-f2-medium-markdown-capture-scans-bodies-and-repeats-frontmatter-parsing),
  [review 1 cache finding](review-1.md#r1-f3-high-rust-module-discovery-bypasses-the-shared-parse-cache)

## Implementation-record corrections

I narrowed the repair log's claims about fence-only worktree reads and
single selection of a cached prefix. The CLI and public work counter
showed when a whole file stays readable and when the selected prefix is
recomputed. [Dated correction](log.md#record-corrections-2026-11-29-review-13)
