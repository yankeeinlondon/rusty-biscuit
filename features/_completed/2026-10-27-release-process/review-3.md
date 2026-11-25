---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-23T14:16:23-08:00
spec: 2026-10-27-release-process/spec.md
implemented: false
description: A **feature** review of `2026-10-27-release-process/spec.md`
feature: 2026-10-27-release-process/review-3.md
previous: 2026-10-27-release-process/review-2.md
---

# Release process review, iteration 3

The feature is production ready under the current specification and its
author decisions. Both previous findings are verified fixed. No new finding,
blocked repair, or author decision remains.

## Previous Finding Verification

Read both previous reviews, the repair's `Finding Ledger` sections in
`log.md`, and `implementation-log.md`. Neither previous review contains a
human ruling. Completion flags were checked against source and executable
results rather than treated as proof.

The immediate repair changes the rehearsal comment and guide. The table
checks every child row of its ledger, including the additional clean sites.
The earlier isolation finding was already closed in iteration 2; it was
also rechecked for regression here.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1 — Rehearsal documentation incorrectly describes sniff-detection-cli as ineligible | R2-F1.1–R2-F1.5 | verified fixed | All five rows below checked against their actual sources | Nothing |
| R2-F1.1 — Rehearsal source comment | Describe mixed eligibility and rejection at queue-cli | verified fixed | `release/lib/examples/version_bump_check.rs` says the combined bump includes ineligible packages, stops at `queue-cli`, and includes eligible `sniff-detection-cli`; the guard assertion still requires exactly `ineligible-package` | Nothing |
| R2-F1.2 — Guard guide | Describe the same rehearsal outcome | verified fixed | `release/docs/guard.md`, “Rehearse a version bump,” step 2 now gives those same facts without changing the eligibility policy | Nothing |
| R2-F1.3 — Sibling descriptions | Check rehearsal descriptions in release docs, release guide, and rust-devops guidance | verified fixed | Search and source inspection found no remaining claim that all five rehearsal packages are ineligible; the README and dependency guide make no such claim | Nothing |
| R2-F1.4 — Implementation record | Preserve the factual correction from iteration 2 | verified fixed | Both affected explanations in `implementation-log.md` identify mixed eligibility; its dated correction records the successful standalone sniff release fixture | Nothing |
| R2-F1.5 — Claimed first rejection | Confirm queue-cli precedes the other bumped members | verified fixed | `BUMPED` includes `queue/cli`; `manifests::compare` traverses the path-sorted member set and returns at its first ineligible bump; `release-plz.toml` disables packages by default and explicitly enables `sniff-detection-cli` | Nothing |
| R1-F1 — Normal notes tests depend on the live internal prompt | R1-F1.1–R1-F1.11, including all six wrappers, fixture readers, production reader, sibling sweep, and recipe | verified fixed | Six wrappers and the source guard pass through the canonical recipe. Their required-source lists omit the live prompt. The normal Node suite passes all 52 tests in temporary copies with the prompt present, absent, and reworded. Fixture tests still exercise committed-H prompt reads and deterministic fallback. The live-prompt assertion remains exclusively in `prompt.test.ts`, named by the opt-in root recipe | Nothing |

The prior review already directly demonstrated that a complete
`sniff-detection-cli` release edit conforms with the real release policy.
This iteration independently checked the policy and rejection order. It
did not repeat that standalone Git fixture or the expensive bumped-version
rehearsal for a prose-only repair.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

None. The test-isolation defect remains repaired, and the factual rehearsal
description now matches the implementation. No unchanged instance,
regression, or newly discovered sibling remains.

## Requirement coverage and verification

This is noninteractive release automation. Level 1 in-process tests and
hermetic subprocess fixtures are appropriate: no requirement depends on a
terminal emulator's rendering or physical keyboard encoding. The external
service boundaries use fake responses; no live release was published.

| User-facing requirement | Verification evidence | Level and limit |
| --- | --- | --- |
| Version bumps preserve the four formerly version-pinned test groups | Inspected dynamic version assertions in queue and unchained-ai, sniff's banner assertion before normalization, and tree-hugger's package-version-only normalization that preserves the extractor revision. The rehearsal updates local lock entries and requires exact passing counts for each group | L1; original normal/bumped acceptance runs are recorded in the implementation log; the expensive rehearsal was not repeated |
| Only release substitutions qualify for no-retest treatment | Guard tests cover version precedence, member eligibility, renamed/target/build/dev requirements, inherited requirements, lockfile identities and edges, first changelog creation, history preservation, formatting, modes, links, and committed-tree independence | L1; all 94 release-area tests passed this iteration |
| Optional AI notes use committed package history and fall back safely | Inspected bounded committed input, fixed provider/model, reply validation, per-package fallback, body-only splicing, final byte verification, and the second guard. Tests cover successful notes, provider failures, missing inputs, malformed replies, and restoration of deterministic sections | L1; all six Node groups ran through Rust wrappers, and the complete isolated Node suite passed in three prompt configurations |
| Notes generation receives only its provider credential | Workflow and composite action pass the provider key only to drafting; App-token creation and evidence-store writes occur in other steps | L1 workflow contracts plus source inspection; no hosted workflow execution |
| Trusted Release PR identity binds the original base and exact accepted tree | Comparison fixtures exercise immutable records, bot identity, foreign repositories, stale bases, edited heads, missing records, and squash/merge/rebase acceptance | L1; selected evidence-client library and shipped-CLI cases passed |
| Release-only planning removes only the work caused by that release | Planner fixtures retain debt from older anchors, mixed ranges, policy changes, changelog test inputs, missing/rejected comparisons, and explicit full validation. Inspection confirms one guard call and binding to committed trees | L1; 17 planner cases and 10 projection-validation cases passed |
| Latest-head PR check reports the canonical decision | Workflow fixtures bind the comparison to the validated head and test missing/stale/rejected projections and failure reporting | L1; focused workflow contracts passed |
| Accepted versions and edited changelog notes reach publication without replacing H's proof | Publication fixtures check exact author-edited notes, accepted-commit tags, refusal before writes, recovery, and changed main. Reviewed-release tests check the pinned base and accepted commit | L1 with real temporary Git histories and fake external services; no live publication |
| Current documentation describes the process | Read the relevant release guide, release planning page, guard guide, and rust-devops release contract; verified the repaired rehearsal explanation | Source review; no remaining discrepancy established |

Reviewer executions:

- In `release/`, `just test`: 94 passed, none skipped; no individual test
  reached five seconds.
- `BISCUIT_TEST_NARROW='test(release) | test(plan_schema) | test(notes_adapter)' just test test-toolkit`:
  72 passed, 544 filtered out; no individual test reached five seconds.
- In `evidence-client/`,
  `BISCUIT_TEST_NARROW='test(comparison) | test(reviewed_release) | test(proposal)' just test`:
  45 passed, 1,125 filtered out; no individual test reached five seconds.
  The name filter also selected some unrelated proposal tests.
- `python3 scripts/ci/test_affected_scope.py ReleaseComparisonTests ReleaseGuardProjectionTests`:
  17 passed in 13.688 seconds for the suite.
- `python3 scripts/ci/test_schema.py ReleaseComparisonValidationTests`:
  10 passed.
- Isolated normal Node suite: 52 passed in each of control, absent-prompt,
  and reworded-prompt configurations. All changes were confined to a
  temporary copy; the working prompt was untouched.
- `just check-tier-coverage release`: zero stranded tests.

No slow Rust test appeared in these runs. The implementation record's
earlier slow tests have recorded repairs and subsequent timings below the
limit. Full workspace validation, cross-OS execution, actionlint, the
bumped-version rehearsal, and external publication were not repeated for
this comment/documentation repair. Cross-OS evidence belongs to CI and is
not a readiness finding.

## Input robustness

The latest repair adds no reader or validator. The broader feature reads
TOML manifests and lockfiles, proposal/comparison JSON, and notes
report/content/provider JSON. Inspected their shared validation boundaries
and existing malformed-input fixtures rather than imposing a separate
matrix on each field. Markdown changelog parsing is a text grammar and is
outside the configuration matrix.

The default is rejection with a located error or an explicit unavailable
comparison; malformed inputs cannot authorize evidence reuse or publication.
For the optional notes step, unavailable or unusable input selects
deterministic notes. Intentional exceptions are:

- Missing release overrides inherit workspace policy; an empty override
  array is explicit. TOML has no null value.
- Missing lockfile dependencies mean no edges. Wrong collection types,
  malformed elements, ambiguous references, and missing bumped entries
  are rejected.
- Empty calculated package selection means no draft. Missing, null,
  wrong-type, and malformed-element report inputs are validated rather
  than silently filtered into that selection.
- Missing provenance retains ordinary scheduling and refuses publication;
  ordinary comparison documents intentionally carry no release proof.
- Legitimately nullable forge fields have explicit handling, including an
  unmerged PR's timestamp and an unavailable head repository.

The checked tests include positive controls, absent/null/type/empty input,
malformed elements, duplicate keys, trailing input, and TOML-specific forms
at their shared boundaries. The code-smell search of the guard and notes
reader found no load-bearing parse-to-empty path: manifest discovery's
non-UTF-8 filtering is over tree paths, and version parsing's `.ok()` is
immediately converted into an explicit invalid-version error. Proposal
fields use the evidence client's required-field validators rather than
Serde defaults that conflate null with absence.

## Implementation record corrections

No additional statement in `implementation-log.md` or `log.md` was verified
false during this iteration. The dated factual correction from iteration 2
is retained. No spec decision or prior implementation claim was rewritten
as a substitute for verification.

No item meets the threshold for a human stop or a separate post-cycle human
review. The feature directory remains in its active location for the
author's review-cycle closure.
