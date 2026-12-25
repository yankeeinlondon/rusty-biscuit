---
$schema: feature-review.yaml
ready: false
findings:
  - 'R15-F1 (medium): A short Markdown header ending mid-character reports a size limit'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T17:39:49-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-15.md
previous: 2026-10-26-change-detection/review-14.md
next: 2026-10-26-change-detection/review-16.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 15 of Change Detection

Change Detection needs one repair before production. All four previous
findings are verified fixed. A separate incomplete-read case gives the
wrong reason when a short Markdown guide ends halfway through a UTF-8
character. The report directs the reader to a size limit instead of the
location of the damaged text.

## Previous Finding Verification

I checked all 19 instance rows in the latest repair ledger. The preceding
review closed or carried the remaining earlier work, and reviews 1–14
contain no Human rulings section. The spec's decisions to use captured
manifests, stay advisory, and accept the recorded `insufficient-data`
study result still apply. [Review 14](review-14.md), [repair ledger](log.md#implementation-of-review-findings-14), [spec](spec.md)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R14-F1 — Markdown header scans repeatedly read past lone carriage returns | R14-F1.1–.6 | **verified fixed** | The scanner stops at the first LF or CR. The direct timing replays, cache controls, and public and unit work counters agree. [Measurements](#measurements) | None. |
| R14-F2 — A lone carriage return can hide a frontmatter limit or diagnostic | R14-F2.1–.5 | **verified fixed** | Every tested opener ending produces the required window limit or the diagnostic at the bad byte. Valid headers and independent effects survive. [Public header tests](../../change-detection/lib/tests/l1/document_headers.rs#L1265) | R15-F1 covers a newly found sibling at physical end of file. The prior cases retain their repaired behavior. |
| R14-F3 — Structured report locations count lone carriage returns as text | R14-F3.1–.5 | **verified fixed** | The public tests check byte offsets, written lines and columns across the structured readers. JSON and plain output agree, and Rust keeps its own line index. [Location fixtures](../../change-detection/lib/tests/l1/line_endings.rs) | None. |
| R13-F1 — Fenced Markdown placement guidance omits the header window | R13-F1.7–.9 | **verified fixed** | The report, overview, installed caller skill, repository skill, and source comments explain the window and the full-read fallback. Direct boundary replays and the earlier module fixtures agree. [Report](../../change-detection/docs/report.md#limits-and-diagnostics), [overview](../../change-detection/docs/overview.md#limits) | None. The original module placement and the later guidance repair both hold. |

| Required instance | Independent verification |
|---|---|
| R14-F1.1 — Disk-only and pinned capture | The 48-guide lone-CR scan took 1.84 seconds of user CPU for unclosed and divider guides and 2.45–2.49 seconds for late closers. Captured LF and CRLF controls preserve the boundary. [Measurements](#measurements) |
| R14-F1.2 — Staged and committed capture | The undecided lone-CR replays took 0.09 seconds of user CPU and the late closer took 0.75 seconds in both modes. The cache fixture checks that identical object content shares the selected prefix. [Measurements](#measurements), [public cache fixture](../../change-detection/lib/tests/l1/document_headers.rs#L845) |
| R14-F1.3 — Aliases, rename, dispatch, and matcher | An exact rename and a full-cache alias each took 0.03 seconds of user CPU and reproduced the saved reports. The public counters check one prefix selection and one documentation parse for the shared content. [Public cache fixture](../../change-detection/lib/tests/l1/document_headers.rs#L845) |
| R14-F1.4 — Cargo module gate | The saved disk and staged long-header controls each took 0.13 seconds of user CPU, reproduced the saved JSON, and retained the old placement and new-side `module_path_unknown`. The gate uses the same linear search for either kind of read. [Module consumer](../../change-detection/lib/src/cargo/targets.rs#L287) |
| R14-F1.5 — Early close, mixed endings, and unfenced control | A short CR header keeps its effect and the search extent is its length plus one byte. Mixed CR and LF, ordinary LF, CRLF, and unfenced controls kept their expected results. [Unit controls](../../change-detection/lib/src/documentation/frontmatter/tests.rs#L59), [measurements](#measurements) |
| R14-F1.6 — Work accounting and memory snapshot | One test compares each search extent with a first-terminator reference. Another bounds summed search work across a full lone-CR window. The public test measures the short close in all four modes, and the memory snapshot uses the same prefix selector. [Unit tests](../../change-detection/lib/src/documentation/frontmatter/tests.rs), [public test](../../change-detection/lib/tests/l1/document_headers.rs#L803), [memory snapshot](../../change-detection/lib/src/documentation/tests.rs#L678) |
| R14-F2.1 — Window cut | The five named limit tests passed for LF, CRLF, a CR opener followed by LF, all CR, and BOM plus CR. Each checks worktree, staged and commits, with a scoped limit on both sides at byte 0. [Window cut tests](../../change-detection/lib/tests/l1/document_headers.rs#L1295) |
| R14-F2.2 — Bad byte before the closer | The five opener cases give `malformed_document` at the inserted invalid byte. Independent LF, CRLF, CR and mixed CLI fixtures agreed. [Public test](../../change-detection/lib/tests/l1/document_headers.rs#L1308) |
| R14-F2.3 — Complete extraction and nearby bounds | The oversized payload with a visible closer keeps the limit. A damaged byte after a recognized closer keeps the effect. A short valid unclosed opener and an unrepeated four-dash opener keep the established no-declaration result. [Public tests](../../change-detection/lib/tests/l1/document_headers.rs#L1265) |
| R14-F2.4 — Side, file row and output | Forward and reversed commit fixtures put the limit or malformed diagnostic on the damaged side, retain the other side's effect and preserve the Markdown row. The CLI loader case checks exit 0 and the located size limit in both formats. [Side fixture](../../change-detection/lib/tests/l1/document_headers.rs#L1350), [CLI fixture](../../change-detection/cli/tests/l1/loaders.rs) |
| R14-F2.5 — Adjacent readers | The new blank-CR-line test emits no finding. Cargo's closed-envelope gate retains its decisions in the module suite. The native loaders take whole config documents and have no Markdown fallback. [Blank first line](../../change-detection/lib/tests/l1/document_headers.rs#L1390), [native readers](../../change-detection/lib/src/config.rs#L250) |
| R14-F3.1 — Frontmatter fields and elements | `kind` points to 3:7, the invalid element to 6:5, the unresolved target to 7:5, and the invalid whole field to 3:15 across all three endings. The valid target still matches on both sides. [Public location assertions](../../change-detection/lib/tests/l1/line_endings.rs#L96) |
| R14-F3.2 — Fenced YAML and clipped input | Duplicate key, tag, extra document and malformed YAML retain their written locations. The mixed-endings cut gives 3:16 at byte 32. In the long-guide replay, the duplicate key at byte 22,332 now starts at 296:1. [Public location assertions](../../change-detection/lib/tests/l1/line_endings.rs#L96), [mixed cut](../../change-detection/lib/tests/l1/line_endings.rs#L163) |
| R14-F3.3 — Native JSON, YAML, and plain output | Both sides of the JSON change point to 3:12 and the YAML key points to 2:1. Duplicate JSON and tagged YAML positions survive CR. The CLI tests check the written diagnostic lines in JSON and plain, and the unit tests check CRLF, the offset between its bytes, and a Unicode column. [Public locations](../../change-detection/lib/tests/l1/line_endings.rs#L96), [CLI fixtures](../../change-detection/cli/tests/l1/loaders.rs), [position tests](../../change-detection/lib/src/report/tests.rs) |
| R14-F3.4 — TOML, manifests, and lockfiles | LF and CRLF keep the scalar, dependency and diagnostic locations. A lone CR remains a parser rejection with no structured change. [TOML controls](../../change-detection/lib/tests/l1/line_endings.rs#L206) |
| R14-F3.5 — Rust, file and capture locations | Rust declarations and changed ranges use the source comparator's LF-only index. Capture reports identify the affected Git path independently of the structured position converter. Public source and capture suites passed. [Source line index](../../change-detection/lib/src/source/compare.rs#L38), [capture fixtures](../../change-detection/lib/tests/l1/capture.rs) |
| R13-F1.7 — Published guidance | The report's limit row, decision diagram, example and full-read table, the overview, and the two installed skill mirrors state the same 1 MiB plus 4 KiB recognition window. In the direct `notes.md` replays, an early closer yields the Cargo limit in all four routes. A later closer yields the Cargo size limit for disk-only capture and allows the normal pinned full read. The three-dash case separately reports the documentation size limit. [Report](../../change-detection/docs/report.md#limits-and-diagnostics), [overview](../../change-detection/docs/overview.md#limits), [caller source](../../change-detection/docs/use-skills/use-change-detection/SKILL.md) |
| R13-F1.8 — Internal reader guidance | The repository skill and the capture, snapshot, and module comments describe the window, the captured copy and the pinned-object route. The module gate uses the same window with a full read or a header fallback. [Repository skill](../../.claude/skills/change-detection/SKILL.md#invariants), [read rules](../../change-detection/lib/src/side.rs#L146), [module gate](../../change-detection/lib/src/cargo/targets.rs#L353) |
| R13-F1.9 — Original controls | The every-mode fenced and genuine-Rust controls, explicit test root, build script, role and object damage tests passed. Early closers with a long body keep the scoped Cargo limit. [Public module tests](../../change-detection/lib/tests/l1/document_headers.rs#L982) |

## Verification and spec coverage

On macOS, `just test` ran 835 Level 1 tests in 22.424 seconds of nextest
time, with zero skips. The longest test took 3.331 seconds. `just lint`
passed for both crates and `just check-tier-coverage change-detection`
reported zero stranded tests. Both crates register their Level 1 test
binaries. The CLI promises report content, stream routing and exit
status, which Level 1 verifies through the binary. No acceptance case
specifies real-terminal encoding, input gestures or styling that requires
a higher tier. [Library targets](../../change-detection/lib/Cargo.toml), [CLI targets](../../change-detection/cli/Cargo.toml)

| User-facing requirement | Verification level and evidence |
|---|---|
| Coherent comparison modes, identities and filesystem boundaries | Level 1 public fixtures cover staged bytes that differ from disk, staged edits undone on disk, direct commit comparisons with a dirty checkout, conflicts, unborn branches, exact and ambiguous moves, raw names, object failures, symlinks and submodules. [Comparisons](../../change-detection/lib/tests/l1/analyze.rs), [capture](../../change-detection/lib/tests/l1/capture.rs) |
| Structural configuration, Cargo ownership and dependency effects | Level 1 fixtures check literal key segments, types, ordered arrays, sanitized locators, separate manifest and lock effects, workspace inheritance, connecting paths and cycles. [Analysis](../../change-detection/lib/tests/l1/analysis.rs), [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs), [public loader matrix](../../change-detection/lib/tests/l1/robustness.rs) |
| Rust declarations, test roles and qualified placements | Level 1 checks duplicate declarations, signature and attribute changes, unassigned ranges, tests alongside production code, route conditions and known syntax limits. The prior module-control replays check the published Markdown boundary. [Declarations](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [module cases](../../change-detection/lib/tests/l1/document_headers.rs) |
| Documentation candidates and incomplete analysis | Level 1 checks unchanged guides, deleted targets, removed metadata, valid entries beside malformed ones, changed manifests, exact paths, legacy Sniff behavior and size limits. The direct CLI probe finds the end-of-file outcome in R15-F1. [Acceptance fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header cases](../../change-detection/lib/tests/l1/document_headers.rs) |
| Supplied test-input facts and advisory-only behavior | Level 1 checks matched and stale side identities, exact and unknown coverage, embedded inputs, transclusions, declared cross-package inputs and prompt exclusions. The library returns an advisory report. The accepted study verdict remains recorded. [Test-input fixtures](../../change-detection/lib/tests/l1/analysis.rs#L720), [public API](../../change-detection/lib/src/lib.rs#L120), [study](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| Deterministic output, redaction, streams and exit codes | Level 1 checks the schema and invokes the binary to cover successful, failed and invalid invocations, with detailed partial results and separate diagnostics. [Schema](../../change-detection/docs/change-report-v1.schema.json), [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs), [loader redaction](../../change-detection/cli/tests/l1/loaders.rs) |

### Measurements

The replays used the current dev CLI and macOS `/usr/bin/time -l`. Times
are user CPU seconds in worktree, pinned worktree, staged, and commits
order. Each case has 48 guides near 947 KiB. The fixed scanner recovers
its prior lone-CR performance and the LF controls remain within about
0.15 seconds of review 14 in worktree mode. [Review 14 timings](review-14.md#measurements), [repair timings](log.md#implementation-of-review-findings-14)

| Guide case | User CPU seconds |
|---|---:|
| LF unclosed opener | 1.79 / 1.79 / 0.09 / 0.09 |
| LF unrepeated four-dash divider | 1.79 / 1.79 / 0.08 / 0.08 |
| LF short closed header | 1.61 / 1.61 / 0.08 / 0.08 |
| CR unclosed opener | 1.84 / 1.84 / 0.09 / 0.09 |
| CR unrepeated four-dash divider | 1.84 / 1.84 / 0.09 / 0.09 |
| CR short closed header | 1.61 / 1.62 / 0.08 / 0.08 |
| CR late closer | 2.49 / 2.45 / 0.75 / 0.75 |
| Mixed CR header and LF body | 2.31 / 2.30 / 0.71 / 0.71 |
| CR early-close control | 1.56 / 1.57 / 0.08 / 0.08 |

Twenty-eight of the 36 JSON reports matched the saved scanner reports
byte for byte. The eight CR-late and mixed reports changed only the line
and column of their 48 duplicate-key diagnostics per report. The
underlying byte ranges, paths and diagnostic codes stayed identical.
The unfenced, closed-header and bounded-window controls each retained
their prior classification. [Record correction](log.md#record-corrections-2026-11-29-review-15)

Peak memory footprints below are in MiB in worktree, staged, and
commits order. The tracked fixtures retained two effects per guide and
the added fixtures retained one. The largest closed-guide worktree
footprints stayed near 10 MiB for tracked guides and 8 MiB for added
guides. The 48-guide four-dash control retained 48 diagnostics at
5.1 / 4.8 / 4.8 MiB. The unfenced control retained an empty
documentation result at 51.1 / 4.7 / 4.6 MiB. The unfenced worktree
includes the bounded full-file fallback for possible Rust modules.
[Previous footprint series](review-14.md#measurements)

| Guide count and approximate size | Tracked peak MiB | Added peak MiB |
|---|---:|---:|
| 24 short | 6.2 / 5.9 / 6.0 | 3.8 / 3.7 / 3.7 |
| 48 short | 6.4 / 6.1 / 5.8 | 4.2 / 3.8 / 3.8 |
| 24 at 947 KiB | 6.1 / 6.0 / 5.9 | 5.8 / 4.6 / 4.5 |
| 48 at 947 KiB | 6.4 / 6.1 / 6.0 | 6.0 / 4.8 / 4.7 |
| 48 at 1.9 MiB | 8.4 / 6.2 / 6.1 | 8.0 / 5.8 / 5.7 |
| 24 at 3.8 MiB | 9.9 / 9.7 / 9.7 | 7.7 / 7.5 / 7.5 |
| 48 at 3.8 MiB | 10.1 / 9.8 / 9.7 | 7.9 / 7.6 / 7.5 |


The reconstructed 48-guide controls with distinct body bytes retained 96
effects in each mode. The 947 KiB control peaked at 6.5 / 6.2 / 6.1 MiB
and the 3.8 MiB control at 10.3 / 10.0 / 10.0 MiB. On the same fixtures,
the saved pre-repair scanner peaked at 6.4 / 6.3 / 6.1 and
10.2 / 10.0 / 10.1 MiB. User CPU differed by at most 0.03 seconds per
mode and the reports were byte-identical.

With the 48-guide unclosed fixture scaled to a quarter of its original
size, LF, lone CR, and CRLF each took 0.51 user CPU seconds in worktree
mode. At double the original body length they took 3.41, 3.41, and
3.47 seconds respectively. The lone-CR double-length case had reached
22.74 seconds in review 14. The reconstructed CRLF body has one extra
byte per terminator. [Earlier size scaling](review-14.md#r14-f1-medium-markdown-header-scans-repeatedly-read-past-lone-carriage-returns)

The historical monorepo comparison `change repo --base '75c6281ee^'
--head 75c6281ee --json` produced 1,077,345 bytes in 58.70 elapsed seconds
and 380.4 MiB peak footprint. In the same measurement session, the saved
pre-repair scanner builds took 59.43 and 60.95 seconds and peaked at
385.3 and 386.0 MiB. All three reports match the saved JSON byte for byte.
The same-session comparison found no regression corresponding to the
26.83-second observation in review 14. The five small staged controls
reproduced their saved reports in 60, 60, 60, 60, and 10 ms elapsed time.
A staged comparison of two historical workspace lockfiles produced
identical JSON in 130 ms elapsed on both the current and saved builds.
[Prior repository and staged measurements](review-14.md#measurements)

## Input Robustness Matrix

Invalid structured input produces a scoped diagnostic with a location
where available. A read clipped by a documented bound produces its
scoped limit. Independently valid observations survive. The repair
changes the Markdown prefix scan and shared position conversion. The
existing field validators still decide YAML, JSON and TOML shapes.

- The native config fixtures cover duplicate and trailing content,
  YAML tags and second documents, and valid scalar and collection
  controls. Explicit null, an absent key and an empty value remain
  distinct where the format supports them. Cargo manifests and lockfiles
  share the TOML reader. Their public tests cover the table, string,
  boolean, list and lock-record validation exceptions in the plan.
  I checked defaulting, optional fields, filtering and suppressed parse
  errors near the changed paths. [Public matrix](../../change-detection/lib/tests/l1/robustness.rs), [plan](plan.md#input-robustness-matrix)
- The fenced loader covers malformed YAML, duplicate keys, tags, extra
  documents and translated spans. `blast_radius` absent or empty
  contributes zero paths. Null, a wrong whole type, either a mixed or
  wholly invalid list, and empty path strings produce diagnostics.
  Invalid `kind` leaves a valid match intact and supplies a diagnostic.
  The window-cut, invalid-byte and valid-closure controls passed. The
  physically truncated final character was missing from the public
  matrix. Its reader and projection checks appear in R15-F1. [Field fixtures](../../change-detection/lib/tests/l1/robustness.rs#L2404), [header fixtures](../../change-detection/lib/tests/l1/document_headers.rs#L1265)

## Unblocked Findings

### R15-F1 (medium): A short Markdown header ending mid-character reports a size limit

**Authority — spec.** The outcome requires “explicit incomplete-analysis
reasons.” The plan's input robustness matrix requires a located
diagnostic for invalid structured input. Starting with the public
`blast_radius` guide referring to an edited `src/lib.rs`, I simulated an
interrupted write by ending its `summary` after the first two bytes
(`E2 80`) of an em dash. The captured file has 44 bytes with LF. The CLI
reported `analysis_limit_reached` for documentation at 1:1. The reason
should be `malformed_document` at 3:12, byte 42, where the incomplete
character begins. The reported size limit falsely identifies a small,
readable file as oversized. [Spec outcome](spec.md#outcome-and-delivery-boundary), [plan matrix](plan.md#input-robustness-matrix), [affected public fixture](../../change-detection/lib/tests/l1/document_headers.rs#L1308)

The defect class is treating a UTF-8 decoder's incomplete sequence as a
scan-window cut even when the reader knows it reached the physical end
of the file. In the `change-detection` library, [`read_document`](../../change-detection/lib/src/documentation/frontmatter.rs#L90)
knows whether it received the whole file. Its decoder sets `invalid_utf8`
only when `Utf8Error::error_len()` returns a length. The decoder supplies
no length for an unfinished sequence, whether it ends at the fixed
window or at the end of a damaged file. Both incomplete-read branches
use that flag to choose the diagnostic or size limit.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R15-F1.1 | Frontmatter read with no recoverable closer | End a short guide's `summary` at `E2 80`. Replay LF, CRLF, CR and a mixed opener, through disk-only and pinned worktrees, staged objects, and a commit comparison. | Every recognized opener receives the size limit at 1:1. In the LF case the first bad byte is byte 42. | Emit `malformed_document` at the first byte of the unfinished character. |
| R15-F1.2 | Frontmatter read where the decoded prefix appears to end in a closer | Move the two bytes immediately after the three dashes of the closing line with no line break. Replay the same endings and modes. | The apparent closing line ends at the decoded prefix. The reader emits the size limit at 1:1. | Emit the malformed-header diagnostic at the bad byte, as for other UTF-8 failures on an unconfirmed closing line. |
| R15-F1.3 | Prefix selection, full-byte metadata, and valid bounds | Keep an ordinary invalid byte before the closer. Cut the fixed window through a complete em dash in an oversized guide. Complete the small em dash with and without a closer, and put the incomplete em dash after an already terminated close. | The ordinary bad byte is diagnosed at 3:12. A true window cut keeps its limit at 1:1. A valid short unclosed guide keeps its established no-declaration result, and both valid closure and damaged body controls keep their effects. Capture preserves the entire small undecided prefix. | Keep these outcomes and use the existing whole-file flag to distinguish the two incomplete sequences. |
| R15-F1.4 | Matcher, affected-side evidence and projections | Change just one side of the valid guide to the short EOF case, reverse the commit comparison, and run staged JSON and plain. | The good side keeps its effect and the file row stays Markdown. Both formats put a size limit on the damaged side, and reversing commits flips the side. The report completes with exit 0. | Keep the file, side and outcome semantics and emit the located malformed-header diagnostic on the plain diagnostic stream and in the JSON report. |
| R15-F1.5 | Other readers and the Cargo envelope decision | End each native config inside the same character. Trace the `.md` module gate on a missing closer or apparent closer followed by the unfinished bytes. | The native whole-file UTF-8 check already gives a path-scoped `malformed_document` for TOML, JSON and YAML. The module gate requires a terminated closing line or a closing line ending at the full input length. The incomplete character satisfies neither condition. | Keep the native malformed-input result and the existing bounded Cargo fallback. |

Use the existing whole-file flag when interpreting
`Utf8Error::error_len()`. An incomplete sequence is malformed when the
reader reached the actual file end. A sequence cut by the header window
stays a size limit. Apply the distinction in both existing fallback
branches and add a public regression with the true window cut and the
post-closure control. The repair requires no further lookahead or wider
scan. [Decoder and fallback branches](../../change-detection/lib/src/documentation/frontmatter.rs#L95), [captured header completion](../../change-detection/lib/src/side.rs#L47), [public projection](../../change-detection/lib/src/documentation.rs#L207)

## Blocked Findings

None.

## Recurrence

R15-F1 is a newly found sibling of review 14's R14-F2 and the incomplete
header cases in review 10's R10-F1 and review 12's R12-F2. The earlier
sweeps exercised an ordinary invalid byte before a closer, a complete
unclosed guide and a real window cut. They missed the decoder outcome
shared by a partial character at the end of the window and a partial
character at the end of a small file. The prior saved CLI reproduces the
false size limit for LF, so the lone-CR repair did not introduce it. The
bounded window already supplies the needed incomplete result for an
actual cut. Use the file-completion information the reader already has.
[Review 14 fallback finding](review-14.md#r14-f2-medium-a-lone-carriage-return-can-hide-a-frontmatter-limit-or-diagnostic), [review 10 size finding](review-10.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects), [review 12 header finding](review-12.md#r12-f2-medium-markdown-capture-scans-bodies-and-repeats-frontmatter-parsing)

## Implementation-record corrections

The repair log now counts its actual 19 child rows, distinguishes the
scanner-only JSON snapshots from the final build's eight corrected
reports, and records the physical-end case separately from the tested
ordinary invalid byte. [Dated correction](log.md#record-corrections-2026-11-29-review-15)
