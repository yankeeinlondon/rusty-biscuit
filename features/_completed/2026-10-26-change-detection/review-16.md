---
$schema: feature-review.yaml
ready: false
findings:
  - 'R16-F1 (medium): Matching test-input facts are reported missing when both revisions resolve to one commit'
  - 'R16-F2 (low): CLI guidance promises a test-input limit on failed captures'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T18:25:28-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-16.md
previous: 2026-10-26-change-detection/review-15.md
next: 2026-10-26-change-detection/review-17.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 16 of Change Detection

Change Detection needs two repairs before production. The Markdown repair
correctly tells a damaged final character from a read cut at the size bound.
In a separate library case, an empty comparison between two names for the
same commit incorrectly asks for test-input facts already supplied by the
caller. The CLI guidance also promises a test-input limit in reports that
failed before analysis could start.

## Previous Finding Verification

I checked every child row in the latest repair ledger. I reviewed the earlier
findings for open work and human rulings. The preceding reviews closed the
earlier findings, and none has a Human rulings section. The spec's decisions
to use the captured manifests on each side and finish with advisory reporting
still apply. The documented `insufficient-data` verdict closes automatic test
selection for this feature. [Review 15](review-15.md), [repair ledger](log.md#implementation-of-review-findings-15), [spec](spec.md), [savings study](implementation-log.md#potential-savings-study-task-measure-potential-savings)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R15-F1 — A short Markdown header ending mid-character reports a size limit | R15-F1.1–R15-F1.5 | **verified fixed** | Direct CLI replays and the public fixtures give the located diagnostic on the damaged side in all modes. They preserve the true window limit, valid matches, and the native configuration and Cargo fallback behavior. See the instance checks below. | None. |

| Required instance | Independent verification |
|---|---|
| R15-F1.1 — Short unclosed guide | In disk-only and pinned worktree, staged, and committed comparisons, ending the summary at the first two bytes of an em dash reports `malformed_document` at the unfinished character. The original LF fixture points to 3:12 at byte 42. CR, CRLF and a mixed opener point to the same written column. The BOM case passes through the public API. [Public header fixtures](../../change-detection/lib/tests/l1/document_headers.rs#L1432) |
| R15-F1.2 — Apparent closing line | Moving the same two bytes directly after three dashes on the last line points to 3:4 in all four CLI routes and emits no documentation size limit. The public fixtures check the line and byte offsets, including the BOM. [Public header fixtures](../../change-detection/lib/tests/l1/document_headers.rs#L1432) |
| R15-F1.3 — Ordinary damage, a true window cut, and valid controls | The ordinary invalid byte before a closer still points to 3:12. A complete dash straddling the fixed window keeps `analysis_limit_reached` at 1:1. Completing the character preserves the existing empty result without a closer and the effect with a closer. Damage after a terminated closer preserves the effect. The same bytes with the whole-file flag turned off keep the window result in the unit control. [Public controls](../../change-detection/lib/tests/l1/document_headers.rs#L1483), [unit controls](../../change-detection/lib/src/documentation/tests.rs), [captured header](../../change-detection/lib/src/side.rs#L84) |
| R15-F1.4 — Side, report row, and CLI output | Forward and reversed comparisons flip the diagnostic and preserve the good side's effect and the Markdown file row. Staged JSON and plain replays exit 0, and plain writes the path and 3:12 or 3:4 to stderr. [Side fixture](../../change-detection/lib/tests/l1/document_headers.rs#L1526), [CLI fixture](../../change-detection/cli/tests/l1/loaders.rs#L691) |
| R15-F1.5 — Native readers and Cargo module fallback | TOML, JSON, and YAML end mid-character with path-scoped `malformed_document` and a `structured_comparison_unavailable` limit. The Cargo module fallback on an edited `notes.md` still gives a new-side `module_path_unknown` in all four routes for either damaged guide. The documentation diagnostic stays scoped to documentation. The closed-envelope unit controls reject both as confirmed envelopes. [Native loader fixture](../../change-detection/lib/tests/l1/robustness.rs#L156), [envelope controls](../../change-detection/lib/src/documentation/tests.rs), [Cargo module reader](../../change-detection/lib/src/cargo/targets.rs#L287) |

## Verification and spec coverage

On macOS, `just test` in `change-detection/` ran 842 Level 1 tests in
23.016 seconds of nextest time. Zero were skipped and none reached five
seconds. The longest took 3.351 seconds. `just lint` passed for both
crates, and `just check-tier-coverage change-detection` found zero stranded
tests. The repair tests ran through the two declared `l1` targets and
the library's unit target. The CLI acceptance cases concern output,
diagnostics, exit status, and repository state. Level 1 direct invocation
exercises those behaviors. [Library targets](../../change-detection/lib/Cargo.toml), [CLI targets](../../change-detection/cli/Cargo.toml)

| User-facing requirement | Verification level and evidence |
|---|---|
| Coherent worktree, index, and commit comparisons | Level 1 public tests cover a staged edit undone on disk, dirty versus clean commit comparisons, conflicts, unborn branches, missing objects, exact and ambiguous renames, modes and entry types, byte-native paths, symlinks, and submodules. [Comparisons](../../change-detection/lib/tests/l1/analyze.rs), [capture fixtures](../../change-detection/lib/tests/l1/capture.rs) |
| Structured configuration and Cargo dependency observations | Level 1 tests compare dotted keys, scalar types, ordered arrays, version and source changes, manifest ownership, workspace inheritance, lockfile changes, and reverse paths through cycles. They check partial evidence when a manifest region cannot be read. [Analysis](../../change-detection/lib/tests/l1/analysis.rs), [loader cases](../../change-detection/lib/tests/l1/robustness.rs), [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs) |
| Rust declarations and test placement | Level 1 tests check repeated names, declaration facets, file-level changed ranges, forwarding, mixed roles, side-local test identities, and limits for macro, trait, generated, and conditional code. [Declarations](../../change-detection/lib/tests/l1/declaration_spans.rs), [forwarding](../../change-detection/lib/tests/l1/reexports.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [analysis](../../change-detection/lib/tests/l1/analysis.rs) |
| Documentation candidates and incomplete analysis | Level 1 tests cover unchanged guides, deleted inputs, removed metadata, malformed entries beside valid ones, manifest matches, and the unchanged legacy Sniff behavior. Direct CLI replays confirm the bounded header results and the repaired final-character diagnostic. [Metadata fixtures](../../change-detection/lib/tests/l1/analysis.rs#L859), [bounded guides](../../change-detection/lib/tests/l1/document_headers.rs) |
| Supplied test-input facts and advisory delivery | Level 1 tests cover distinct side identities, stale facts, missing coverage, embedded files, shared readers, transclusions, declared inputs, and prompt exclusions. The public API probe in R16-F1 exposes the missing equal-identity case. The resolved feature stops at advisory reporting. [Fact fixtures](../../change-detection/lib/tests/l1/analyze.rs#L162), [coverage cases](../../change-detection/lib/tests/l1/analysis.rs#L720), [delivery boundary](implementation-log.md#resolved-boundary) |
| Deterministic output, redaction, streams, and outcomes | Level 1 tests validate the JSON schema and check completed, partial, failed, and usage output. The CLI loader cases check stream routing, located diagnostics, preserved file rows and independent results, and omission of source values. R16-F2 corrects the prose describing an early capture failure. [CLI cases](../../change-detection/cli/tests/l1/cli.rs), [loader cases](../../change-detection/cli/tests/l1/loaders.rs), [report schema](../../change-detection/docs/change-report-v1.schema.json) |

### Measurements

I replayed the previous guide fixtures on the current dev CLI with macOS
`/usr/bin/time -l`. The scanner's unit tests and the public parse counters
also passed, including the first-terminator control and the shared-prefix
checks for aliases. The four-mode public counter stops one byte after the
closing lone carriage return.
The table gives user CPU seconds for the 48-guide, roughly 947 KiB series.
[Prior measurements](review-15.md#measurements), [scanner counters](../../change-detection/lib/src/documentation/frontmatter/tests.rs), [public counters](../../change-detection/lib/tests/l1/document_headers.rs#L803)

| Guide case | Disk-only worktree | Pinned worktree | Staged | Commits |
|---|---:|---:|---:|---:|
| LF unclosed opener | 1.74 | 1.74 | 0.05 | 0.04 |
| LF unrepeated four-dash divider | 1.73 | 1.74 | 0.04 | 0.04 |
| LF short closed header | 1.52 | 1.51 | 0.04 | 0.04 |
| CR unclosed opener | 1.73 | 1.73 | 0.04 | 0.04 |
| CR unrepeated four-dash divider | 1.73 | 1.74 | 0.04 | 0.04 |
| CR short closed header | 1.52 | 1.52 | 0.04 | 0.04 |
| CR late closer | 2.40 | 2.41 | 0.72 | 0.71 |
| Mixed CR header and LF body | 2.25 | 2.25 | 0.68 | 0.67 |
| CR early-close control | 1.51 | 1.51 | 0.04 | 0.04 |

In a same-session comparison, the saved pre-repair build used 1.78 user CPU
seconds for the unclosed LF worktree fixture and 0.09 staged. Its footprints
were 52.8 and 8.0 MiB, matching the current measurements at that precision.
The quarter-size and double-size runs took 0.44–0.45 and 3.25–3.31 user CPU
seconds across LF, CR, and CRLF. The alias and rename each took 0.03 user CPU
seconds. The saved small Cargo module-gate cases took 0.06 and 0.05.

The retained-header memory series covered 24 and 48 guides, from short
headers through roughly 3.8 MiB per guide, in worktree, staged, and commit
modes. These are representative footprints from the full replay.

| Fixture | Worktree MiB | Staged MiB | Commits MiB |
|---|---:|---:|---:|
| 48 tracked guides, 947 KiB | 6.3 | 5.9 | 6.1 |
| 48 tracked guides, 3.8 MiB | 10.1 | 9.9 | 9.9 |
| 48 added guides, 947 KiB | 5.2 | 4.9 | 4.9 |
| 48 added guides, 3.8 MiB | 8.2 | 7.8 | 7.7 |
| 48 added guides with a four-dash pair | 5.2 | 4.9 | 4.8 |
| 48 added guides with no fence | 50.4 | 4.9 | 4.7 |
| 48 distinct tracked guides, 947 KiB | 7.4 | 7.1 | 6.1 |
| 48 distinct tracked guides, 3.8 MiB | 10.2 | 10.0 | 9.9 |

Tracked guides kept 96 effects for 48 documents, and added guides kept 48.
The four-dash fixture kept 48 diagnostics. The two distinct-body controls
kept 96 effects each, with similar same-session pre-repair measurements.
The historical commit comparison `change repo --base '75c6281ee^'
--head 75c6281ee --json` took 26.40 seconds and peaked at 383.0 MiB. The
saved pre-repair build took 58.19 seconds and peaked at 376.7 MiB. Each
emitted 1,077,345 bytes. Review 14 also observed a 26.83-second run,
so I treat the faster elapsed time as variation across runs and builds.
Five small staged controls took at most 20 ms each, and the historical
lockfile replay took 130 ms. On saved repositories the guide, alias, module,
lockfile and historical comparison records differ only in
`analyzer_version` and its bound `comparison_id`. The rebuilt fixtures
also have new repository or commit identities. Their observations agree.
The replays show no material performance regression. [Earlier measurements](review-14.md#measurements), [identity definition](../../change-detection/lib/src/capture/identity.rs#L113)

## Input Robustness Matrix

Invalid structured input produces a diagnostic scoped to the affected
analysis. A known text position includes a location. An undecided header
clipped at the documented bound produces the size limit. The public cases
check that independently valid results survive.

- The controls for the changed Markdown reader start with a valid
  YAML mapping that names an edited source or manifest. It covers a
  malformed final character, an ordinary bad byte, a true window cut, a
  completed character, and damage beyond the closed header. The fenced
  loader's existing cases cover duplicate keys, trailing or extra YAML,
  tags, and errors translated back to the written line. [Header fixtures](../../change-detection/lib/tests/l1/document_headers.rs), [public loader cases](../../change-detection/lib/tests/l1/robustness.rs)
- For documentation fields, an absent `blast_radius` and an empty list
  both contribute zero targets. Null, a wrong type, a mixed or wholly
  invalid list, and an empty string produce field or element diagnostics.
  Valid targets beside malformed ones still match. An invalid `kind`
  supplies a diagnostic while keeping the match. [Field cases](../../change-detection/lib/tests/l1/robustness.rs), [plan matrix](plan.md#input-robustness-matrix)
- Native TOML, JSON, and YAML and the Cargo validators retain their
  duplicate, trailing-content, valid-shape, and invalid-field controls.
  Generic YAML distinguishes null, absent keys, and empty values. Cargo
  manifests and lockfiles share the TOML reader. I traced defaults,
  optional fields, filtering, and suppressed parse errors around the
  inspected paths. The changed decoder's fallback receives a slice that
  UTF-8 validation has already proven valid. [Native cases](../../change-detection/lib/tests/l1/robustness.rs), [decoder](../../change-detection/lib/src/documentation/frontmatter.rs#L90)

## Unblocked Findings

### R16-F1 (medium): Matching test-input facts are reported missing when both revisions resolve to one commit

**Authority — spec.** The tests and coverage section says “Reuse facts from
the existing index when they describe the requested comparison” and to
report a gap when matching data is unavailable. A branch and a release tag
can point to the same commit. I compared such a branch and tag through the
public library API, read the identical inventory IDs, and supplied one
supported fact set for that ID, with empty coverage because the comparison
has zero changed files. The report completed and incorrectly returned
`test_input_facts_missing` on the new side. This requires the optional
library input on an empty comparison, so its current impact is an
unnecessary uncertainty limit. [Spec coverage contract](spec.md#tests-and-coverage), [public request type](../../change-detection/lib/src/lib.rs#L68)

The defect class is treating a content identity that can belong to both
sides as a unique lookup key for one side. In the `change-detection`
library, [`bind_test_input_facts`](../../change-detection/lib/src/impact.rs#L190)
decides whether a supplied fact set describes a captured side. Its
`position` lookup marks only the first match. The subsequent per-side
loop reads that mark both to emit missing-data limits and to decide where
to validate and apply the supplied facts.

I adapted the public fact-binding fixture to a package with one test
reading an embedded Markdown guide. With `main` and a tag `same` on the
first commit, I varied the supplied fact set. For the positive changed
input control, I used a second commit editing the guide and supplied its
existing test reader with both real side IDs. [Source fixture to adapt](../../change-detection/lib/tests/l1/analyze.rs#L162)

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R16-F1.1 | Capture and matching lookup | Commit comparison `main` to `same`, supported fact set with the common inventory ID and empty coverage. Repeat with two copies of that fact set. | Capture correctly reports equal inventory IDs. Either request leaves the new side marked missing. | The same fact set can match both sides. Zero changed paths and empty coverage are consistent. |
| R16-F1.2 | Completeness and report projection | Inspect the public report from the equal-identity case. | Completed outcome, zero changed files, zero readers, and a spurious new-side missing-data limit. | Completed outcome with zero readers and no test-input limit. |
| R16-F1.3 | Rule validation on matched sides | Change only the rule name in the equal-identity fact set to an unsupported rule. | `test_input_facts_unsupported` on the old side, `test_input_facts_missing` on the new side. | Both sides should reach rule validation and identify the supplied rule as unsupported. |
| R16-F1.4 | Stale and absent facts | Replace the shared ID with an unrelated ID, then omit the supplied facts altogether. | The unrelated ID yields a stale limit and missing limits for each side. Omitting facts yields the both-sides missing limit. | These outcomes correctly describe unavailable matching facts. |
| R16-F1.5 | Distinct-side capture and relationship application | Compare the edited guide with matching facts for each distinct ID in committed, staged, and worktree modes. | One established test-input relationship per side and no test-input limit in all three modes. | Preserve distinct-side association and scope. |
| R16-F1.6 | Failed captures and CLI entry point | Request a missing revision. Trace the CLI request builder. | The failed comparison emits the capture diagnostic and bypasses fact binding. The CLI supplies no fact set through any mode. | Keep capture failure separate from fact binding. The CLI cannot trigger the equal-identity supplied-facts defect. |

Match each supplied inventory ID against both captured sides, marking
every match. Classify a supplied set as stale when it matched zero sides.
Keep rule and coverage decisions in the existing per-side loop. Add a
Level 1 public API control using two revision names for one commit, with
supported and unsupported rule cases. Use the existing report fields.
[Fact matching](../../change-detection/lib/src/impact.rs#L197), [report assembly](../../change-detection/lib/src/lib.rs#L424)

### R16-F2 (low): CLI guidance promises a test-input limit on failed captures

**Authority — defect.** The CLI guide, overview, report reference, and
published caller skill say every CLI report carries
`test_input_facts_missing`. A script running `change repo --json` outside
a repository receives exit 1, `outcome: failed`, a `not_a_repository`
diagnostic and an empty limits collection. The same result holds for an
unresolved revision or a missing blob that prevents capture, with
`revision_not_found` or `object_missing` as appropriate. A valid empty
comparison completes and includes the missing-facts limit. The report
reference's own failed example already shows the empty limits correctly.
[CLI guide](../../change-detection/docs/cli.md#what-you-can-do-with-a-report), [overview](../../change-detection/docs/overview.md#limits), [report reference](../../change-detection/docs/report.md#relationships), [caller skill source](../../change-detection/docs/use-skills/use-change-detection/SKILL.md)

Qualify the four statements so the limit applies to reports that reach
analysis. Keep the failed-capture behavior and the existing failed-report
example. This distinguishes an unavailable comparison from an available
comparison with unknown test-input coverage. [Failed-capture return](../../change-detection/lib/src/lib.rs#L206), [failed report example](../../change-detection/docs/report.md#a-failed-report)

## Blocked Findings

None.

## Recurrence

The earlier stage-only effects finding concerned which paths represented
actual changes. The earlier identity findings concerned root-dependent
documentation results. R16-F1 concerns how supplied facts match the already
captured inventory IDs, even when the changed-path set is correctly empty.
R16-F2 concerns the documentation for a failed capture, which exits before
that matching step. [Review 4](review-4.md), [review 3](review-3.md)

## Implementation-record correction

The implementation record's description of declared Cargo source inputs
still reflected its behavior before the prompt-exclusion repair. I corrected
it in place and added a dated note citing the passing public fixture.
[Record correction](implementation-log.md#record-correction-2026-11-29-review-16)
