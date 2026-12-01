---
$schema: feature-review.yaml
ready: false
findings:
  - 'R17-F1 (low): Test-input guidance conflates identical file content with matching inventory IDs'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T19:03:17-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-17.md
previous: 2026-10-26-change-detection/review-16.md
next: 2026-10-26-change-detection/review-18.md
---

# Review 17 of Change Detection

Change Detection has one remaining documentation finding. Both Review 16
repairs are verified. One fact set now applies to both sides when their
inventory IDs match, and the CLI guidance correctly explains which reports
carry a missing-facts limit. The library guidance still describes identical
file content as sufficient to share an inventory ID.

## Previous Finding Verification

I checked all ten instances in the latest repair ledger. The earlier
reviews closed their carried findings and contain no outstanding human
rulings. Captured manifests remain the authority for each side. The
recorded `insufficient-data` study verdict closes automatic test selection
for this feature, leaving the library and CLI advisory. [Review 16](review-16.md), [repair ledger](log.md#implementation-of-review-findings-16), [spec rulings](spec.md), [savings study](implementation-log.md#potential-savings-study-task-measure-potential-savings)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R16-F1 — Matching test-input facts are reported missing when both revisions resolve to one commit | R16-F1.1–R16-F1.6 | **verified fixed** | The public library replay and declared Level 1 tests verified both matches, the completed report, unsupported rules, stale and absent facts, distinct sides in all three modes, and the early failure path. | None for the fact matching repair. R17-F1 concerns new explanatory wording. |
| R16-F2 — CLI guidance promises a test-input limit on failed captures | R16-F2.1–R16-F2.4 | **verified fixed** | All four guidance locations now qualify the limit by outcome. Direct CLI runs confirmed failed, partial and completed cases. The installed caller skill contains the qualified statement. | None. |

| Required instance | Independent verification |
|---|---|
| R16-F1.1 — Shared identity | Compared a branch and tag pointing to one commit through the public library. The reported IDs were equal and both one and two copies of a supported fact set matched. The Level 1 binder test also verified that one set can produce one relationship per matching side. [Public fixture](../../change-detection/lib/tests/l1/analyze.rs#L247), [binder fixture](../../change-detection/lib/src/impact.rs#L514) |
| R16-F1.2 — Report projection | The same comparison was completed and had zero changed files, reader relationships, or test-input limits. The public fixture validated the report against the JSON schema. [Public fixture](../../change-detection/lib/tests/l1/analyze.rs#L247) |
| R16-F1.3 — Unsupported rule | Changing the rule alone produced `test_input_facts_unsupported` on the old and new sides. Neither side reported missing facts. [Public fixture](../../change-detection/lib/tests/l1/analyze.rs#L247) |
| R16-F1.4 — Stale and absent controls | An unrelated ID produced `test_input_facts_stale` and one missing limit per side. Omitting the facts produced one both-sides missing limit. [Public fixture](../../change-detection/lib/tests/l1/analyze.rs#L247) |
| R16-F1.5 — Distinct identities | Compared an edited guide in committed, staged and worktree modes. In each mode the IDs differed and supplying the fact set for each ID produced one relationship per side without a test-input limit. [Public fixture](../../change-detection/lib/tests/l1/analyze.rs#L301) |
| R16-F1.6 — Failed capture and CLI | A missing revision failed with no test-input limits. The library returns before analysis on failed capture. The CLI builds the same request without supplied facts in every mode. [Report assembly](../../change-detection/lib/src/lib.rs#L191), [CLI request builder](../../change-detection/cli/src/main.rs#L22) |
| R16-F2.1 — CLI guide | The guide scopes the limit to completed and partial reports. Outside Git, a missing revision and a missing changed blob each gave exit 1, `failed`, an empty limits list and the corresponding capture diagnostic. A clean comparison gave exit 0 and the both-sides limit. Removing read permission from a tracked guide in a scratch checkout produced exit 1, `partial`, a path-scoped capture diagnostic and the same both-sides limit. [CLI guide](../../change-detection/docs/cli.md#what-you-can-do-with-a-report), [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs) |
| R16-F2.2 — Overview | The limits section distinguishes completed and partial reports from failed reports, matching the direct CLI results. [Overview](../../change-detection/docs/overview.md#limits) |
| R16-F2.3 — Report reference | The relationships section qualifies the limit, and the linked failed-report example shows an empty limits list. [Relationships](../../change-detection/docs/report.md#relationships), [failed example](../../change-detection/docs/report.md#a-failed-report) |
| R16-F2.4 — Caller skill | The canonical caller skill and the installed `use-change-detection` copy both qualify the limit by outcome. [Caller skill source](../../change-detection/docs/use-skills/use-change-detection/SKILL.md) |

## Verification and spec coverage

On macOS, `just test` in `change-detection/` passed 845 Level 1 tests in
22.752 seconds of nextest time, with zero skipped. The longest took 3.401
seconds. `just lint` passed for both crates. `just check-tier-coverage
change-detection` found zero stranded tests. The public fixtures ran in
the two declared `l1` targets. Level 1 exercises this feature's file and
process boundaries because its CLI consumes arguments and writes streams.
[Library targets](../../change-detection/lib/Cargo.toml), [CLI targets](../../change-detection/cli/Cargo.toml)

| User-facing requirement | Verification level and evidence |
|---|---|
| Compare the requested Git sides and retain file changes | Level 1 public fixtures verify staged bytes that differ from disk, an undone staged edit, clean and dirty commit comparisons, unborn branches, conflict and object failures, lossless paths, rename pairing, mode and type replacements, symlinks, and submodule pointers. [Comparison fixtures](../../change-detection/lib/tests/l1/analyze.rs), [capture fixtures](../../change-detection/lib/tests/l1/capture.rs) |
| Describe configuration, Cargo dependencies, and ownership | Level 1 public fixtures verify scalar types, ordered arrays, literal key segments, located failures, old and new Cargo membership, inherited requirements, declared and resolved dependency changes, and reverse paths through cycles. [Analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs), [invalid inputs](../../change-detection/lib/tests/l1/robustness.rs), [unreadable manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs) |
| Report Rust declaration changes and test candidates | Level 1 public fixtures verify repeated names, changed facets, ranges outside declarations, re-exports, mixed roles, side-local test identities, and uncertainty from macros, trait implementations and generated code. [Declaration spans](../../change-detection/lib/tests/l1/declaration_spans.rs), [forwarding](../../change-detection/lib/tests/l1/reexports.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs) |
| Explain documentation candidates and analysis limits | Level 1 public fixtures verify unchanged guides, removed metadata, deleted inputs, malformed entries alongside valid entries, changed manifest matches, the legacy Sniff projection, and the bounded header behavior. The earlier final-character tests still pass, including the valid controls and both JSON and plain CLI projections. [Metadata fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header cases](../../change-detection/lib/tests/l1/document_headers.rs), [CLI case](../../change-detection/cli/tests/l1/loaders.rs#L691) |
| Apply supplied test-input relationships and preserve the advisory boundary | Level 1 public fixtures verify matching, stale, unsupported and incomplete data, embedded reads, helper scope, deleted inputs, transclusions, declared inputs and the three internal prompt exclusions. The Level 1 public replay in R17-F1 also verifies the equal-content and distinct-identity case. Planner and evidence parity retain their recorded Phase 3 verification. [Fact fixtures](../../change-detection/lib/tests/l1/analyze.rs#L162), [coverage limits](../../change-detection/lib/tests/l1/analysis.rs#L720), [Phase 3 verification](implementation-log.md#final-verification) |
| Produce deterministic, redacted reports with distinct outcomes and exit codes | Level 1 public and CLI tests exercise repeatable JSON, schema validation, redaction, output channels, exit status and human-readable diagnostics. The direct CLI runs above distinguish the three report outcomes. [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs), [loader fixtures](../../change-detection/cli/tests/l1/loaders.rs), [report schema](../../change-detection/docs/change-report-v1.schema.json) |

### Measurements

The previous CLI measurements pass no test-input facts, so the CLI exits
the binder before the repaired match loop. I replayed the saved guide
series and the historical comparison with macOS `/usr/bin/time -l` because
this worktree also contains the preceding Markdown repair. All 36 saved
guide runs retained the same reports. The scanner work counters and public
header-sharing tests passed in the area run. [Review 16 measurements](review-16.md#measurements), [scanner counters](../../change-detection/lib/src/documentation/frontmatter/tests.rs), [public counters](../../change-detection/lib/tests/l1/document_headers.rs#L803)

| Saved fixture | Review 16 | Review 17 |
|---|---:|---:|
| 48 unclosed LF guides, disk-only worktree, user CPU | 1.74 s | 1.79 s |
| Same fixture, pinned worktree / staged / commits, user CPU | 1.74 / 0.05 / 0.04 s | 1.80 / 0.05 / 0.05 s |
| 48 unclosed lone-CR guides, disk-only / pinned / staged / commits, user CPU | 1.73 / 1.73 / 0.04 / 0.04 s | 1.70 / 1.71 / 0.04 / 0.04 s |
| 48 guides with a late lone-CR closer, disk-only / pinned / staged / commits, user CPU | 2.40 / 2.41 / 0.72 / 0.71 s | 2.36 / 2.37 / 0.70 / 0.70 s |
| 48 tracked closed guides, 947 KiB each, worktree footprint | 6.3 MiB | 6.1 MiB |
| 48 tracked closed guides, 3.8 MiB each, worktree footprint | 10.1 MiB | 10.0 MiB |
| Historical commit comparison, wall time / peak footprint / output bytes | 26.40 s / 383.0 MiB / 1,077,345 | 25.28 s / 377.2 MiB / 1,077,345 |

The alias and rename controls each used 0.03 user CPU seconds. The Cargo
module controls used 0.06 and 0.05 seconds, and the historical lockfile replay
took 0.12 seconds elapsed. The historical commit comparison used
`change repo --base '75c6281ee^' --head 75c6281ee --json`. The measurements
show no material regression. [Prior timings](review-16.md#measurements)

## Input Robustness Matrix

Invalid structured input produces a diagnostic for the affected analysis
with a location when available. A header that reaches the documented
window while still undecided gets the size limit. Valid results from other
analyses remain in the report. The repair of fact matching handles typed
library input, so it adds no file loader or field validator. [Plan matrix](plan.md#input-robustness-matrix)

- The native TOML, JSON and YAML loaders have passing controls for valid
  documents and rejection cases for duplicate keys and invalid trailing
  content. Native YAML covers a second document, tags, non-string keys,
  aliases, and explicit null and empty values. The fenced YAML loader has
  its own document-shape and location cases. The bounded Markdown cases
  distinguish malformed UTF-8 from a character cut at the size limit and
  preserve a valid closed header when only its body bytes are damaged.
  [Native and fenced loader cases](../../change-detection/lib/tests/l1/robustness.rs), [header cases](../../change-detection/lib/tests/l1/document_headers.rs)
- For `blast_radius`, an omitted key or an empty list yields zero targets.
  Null, a wrong whole-field type, invalid list elements and an empty string
  yield field or element diagnostics. A valid entry alongside an invalid
  entry can still match. Invalid `kind` is separately diagnosed and leaves
  valid matches in place. [Public field cases](../../change-detection/lib/tests/l1/robustness.rs)
- Cargo manifests and lockfiles share the TOML loader. The public validator
  tests exercise omitted defaults, valid empty lists, wrong scalar and
  container types, mixed and fully invalid lists, inheritance, and partial
  results from invalid records. I checked the parse paths for defaults,
  optional fields and silently discarded errors. The Markdown decoder's
  empty fallback takes a slice already proven valid by UTF-8 validation.
  [Cargo field cases](../../change-detection/lib/tests/l1/robustness.rs), [decoder](../../change-detection/lib/src/documentation/frontmatter.rs#L90)

## Unblocked Findings

### R17-F1 (low): Test-input guidance conflates identical file content with matching inventory IDs

**Authority — defect.** The library overview and caller skill describe one
set of test-input facts applying to both sides when they capture the same
content. The binding loop's comment similarly says that the same Git tree
implies a shared ID. A developer can compare a commit with its empty child
commit, for example after using an empty commit to rerun validation. Both
commits have the same tree and the report has zero changed files. The
public library replay returned two different `inventory_id` values and
`test_input_facts_missing` on the new side when given only the base side's
ID. Supplying one set per reported ID cleared the limit. The branch and
tag on one commit still shared an ID and accepted one set. A clean index
and a clean worktree also each have an ID distinct from that of `HEAD`.
[Overview](../../change-detection/docs/overview.md#using-the-library), [caller skill source](../../change-detection/docs/use-skills/use-change-detection/SKILL.md), [binding comment](../../change-detection/lib/src/impact.rs#L204), [identity definition](../../change-detection/docs/report.md#identity-generation-1)

Describe the condition using equality of the reported `inventory_id`
values in the overview, caller skill and binding comment. Use a branch and
tag on the same commit as the positive example, and explain that two
distinct commits with the same tree still have different side identities.
In the `change-detection` library, the public documentation for
[`SideTestInputFacts`](../../change-detection/lib/src/lib.rs#L73) can use
the same wording in place of “the two captures are identical.” Republish
the caller skill so the installed guidance matches. This repair only needs
wording changes because the analyzer already follows the documented
identity formula. [Commit identity code](../../change-detection/lib/src/capture/identity.rs#L31)

## Blocked Findings

None.

## Recurrence

R17-F1 is a newly found guidance sibling of Review 16's R16-F2, where an
explanation described a broader set of reports than the library actually
produces. It is in the overview and caller skill passages expanded for
Review 16's R16-F1 shared-identity repair, their installed mirror, and the
comment next to the match. That repair verified a branch and a tag for one
commit, plus different contents on each side. The new control exercises
distinct identities with the same file contents. The report's identity
formula, the CLI outcome qualification, and the library's actual matching
all agree with that control. [Review 16](review-16.md#unblocked-findings), [identity definition](../../change-detection/docs/report.md#identity-generation-1)

## Implementation-record correction

I corrected the repair log's summary of which inputs can share a supplied
set and added a dated note with both public library controls.
[Record correction](log.md#record-correction-2026-11-29-review-17)
