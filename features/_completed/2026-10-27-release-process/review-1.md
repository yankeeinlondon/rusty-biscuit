---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (medium): Normal notes tests depend on the live internal prompt'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-23T13:58:50-08:00
spec: 2026-10-27-release-process/spec.md
implemented: true
description: A **feature** review of `2026-10-27-release-process/spec.md`
feature: 2026-10-27-release-process/review-1.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-27-release-process/log.md
implemented_by: claude/opus
next: 2026-10-27-release-process/review-2.md
---

# Release process review, iteration 1

The feature is not ready: one test-isolation defect remains. The reviewed
release flow otherwise implements the current spec, including its later
author decisions removing the local release command. No finding needs an
author decision, and no implementation choice needs a separate human review.

## Findings

### R1-F1 (medium): Normal notes tests depend on the live internal prompt

**Authority: defect.** The ordinary Level 1 notes suite reports a failure for
a valid wording change to the internal release prompt, and all six notes
groups fail if that draft prompt is unavailable. The repository explicitly
requires that internal `prompts/` files stay out of normal tests: “Tests of a
prompt are opt-in.” A behavior test needing prompt input must use a frozen
fixture. The spec also requires deterministic fallback when the production
prompt is unavailable; it does not require normal tests to enforce particular
words in the working copy of that prompt.

**Defect class:** normal behavior tests depend on mutable authoring material
instead of isolated fixture input.

The live reader is in
[notes.test.ts](../../.github/actions/draft-release-notes/notes.test.ts#L490).
The `test-toolkit` package also includes the live prompt in the required
source list for every generated notes test in
[ci_workflow_contracts.rs](../../tools/test-toolkit/tests/ci_workflow_contracts.rs#L3189).
Consequently a later code change that runs these tests can fail because of a
prompt draft that intentionally schedules no CI work itself.

Reproduction used a temporary directory containing copies of the notes
adapter, its suite, shared JSON loader, and prompt. The original worktree was
not edited. The compiled `ci_workflow_contracts` test binary was run one exact
test at a time, with runtime `CARGO_MANIFEST_DIR` pointing at the temporary
`tools/test-toolkit` directory. Both control tests passed. Replacing only
`quoted data` with `untrusted data` made `release_notes_command_line` exit 101
on `/quoted data/i`; the standalone Node test also changed from exit 0 to 1.
Deleting only the temporary prompt made each of the six Rust wrappers exit
101 with `must exist` before its Node group ran.

The sweep includes every new live-prompt test dependency and the fixture
readers and production reader that handle the same input:

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Node test `the shipped prompt asks for the required sections and a JSON reply` | Control; equivalent wording | Control passes; equivalent wording fails | Live prompt validation runs only when explicitly requested |
| R1-F1.2 | Rust wrapper `release_notes_command_line` | Control; equivalent wording; absent prompt | Control passes; both edits fail | Normal adapter tests use fixture prompts and remain independent of the live draft |
| R1-F1.3 | Rust wrapper `release_notes_drafting` | Absent prompt | Fails the source-presence assertion | Runs with its own fixture input |
| R1-F1.4 | Rust wrapper `release_notes_reply_validation` | Absent prompt | Fails the source-presence assertion | Runs without a live prompt dependency |
| R1-F1.5 | Rust wrapper `release_notes_input_confinement` | Absent prompt | Fails the source-presence assertion | Runs with its own fixture input |
| R1-F1.6 | Rust wrapper `release_notes_report_loader` | Control; absent prompt | Control passes; absent prompt fails | Runs without a live prompt dependency |
| R1-F1.7 | Rust wrapper `release_notes_splice` | Absent prompt | Fails the source-presence assertion | Runs without a live prompt dependency |
| R1-F1.8 | Adapter behavior tests `draft reads the trusted prompt at H...` and missing-key/prompt/history fallback | Fixture prompt; absent prompt | Clean: temporary committed prompt is read; absence selects deterministic notes | Preserve these tests |
| R1-F1.9 | Production `trustedPrompt` / `draftNotes` in `notes.ts` | Committed fixture prompt; unavailable prompt | Clean: reads committed H, ignores dirty prompt, falls back without a request when unavailable | Preserve this behavior |

**Recommended repair:** remove `prompts/release.md` from the shared Rust
source-presence list and remove the live-prompt assertion from the ordinary
Node suite. If retaining that assertion is useful, move it to opt-in prompt
tests. Keep the existing temporary-Git prompt fixtures for behavior coverage.
This requires no production change or new abstraction. Verify that the normal
notes groups still pass with the live prompt absent or reworded, and that any
retained prompt-specific test has a declared opt-in target and recipe.

## Implementation decisions (informational)

Two agents independently read the implementation log and the spec in parallel.
The following inventory combines their results with the source review. None
requires a human stop: each has a safe recommendation within the author’s
decisions, or is cheap to reverse.

- Notes live in package changelogs, the PR description mirrors them, the
  branch prefix remains `release-plz-`, and formatting-only manifest edits
  use ordinary scheduling. These were already settled in the spec.
- The evidence store holds immutable PR-specific provenance. Missing proof
  retains ordinary planning and refuses publication. This follows the
  author’s storage decision.
- The slow sniff network test became an offline cached-address L1 test plus
  an opt-in live test, retaining the latter’s existing Windows exclusion.
  The related fix’s test reference was updated. This is an appropriate test
  resource split rather than deferred L1 work.
- The version-bump rehearsal additionally runs the real-workspace guard and
  expects exactly `ineligible-package`. This checks real manifest parsing;
  its expectation must change when the temporary release allowlist changes.
- Rehearsal filters travel through `BISCUIT_TEST_NARROW`, with selected-test
  counts checked. Scratch runs do not publish slow-test records and reuse
  the invocation’s target directory. These are local verification choices.
- The lean library omits unused normal dependencies from the plan;
  `serde_json` is a development dependency and `thiserror` was unnecessary.
- Notes generation, byte splicing, and final verification are separate
  commands. Only TypeScript generation receives the provider key. This
  preserves the credential boundary without making Python start Node.
- Combined splice or second-guard rejection restores all drafted sections
  to deterministic notes. This conservative fallback is acceptable for a
  failed combined validation; ordinary per-package provider failures retain
  successful siblings’ notes. No additional salvage mechanism is needed.
- Orchestration adds `not-requested`, `notes-unavailable`, and
  `notes-rejected` fallback reasons with readable descriptions.
- Credential detection avoids flagging ordinary token-related source code.
  It detects known token prefixes, private keys, bearer headers, secret paths,
  quoted secret assignments, and selected bare configuration assignments.
  It is a heuristic, not a guarantee that arbitrary committed secrets can be
  recognized; the log records its narrower bare-assignment behavior.
- Duplicate release-boundary commits are removed while preserving order.
- The new release-plz report patch has no dedicated upstream unit test.
  Instead, the implementation captured actual patched-tool output and tests
  its report and edit against reconstructed Git history. The setup still
  compiles the patched tool and runs the existing upstream patch tests.
  Routine fixture replay does not rerun the tool; this limitation is explicit.
- Six Rust wrappers run the Node groups and skip when type stripping is
  unavailable. No separately provisioned Node companion suite was added.
  The groups executed successfully during this review; the production action
  installs Node 22. The live-prompt dependency is the separate finding above.
- Every dry run builds the guard, including empty calculations. Keeping that
  simple path is reasonable for an opt-in operation.
- Release comparison now has one Rust implementation; publication invokes
  it rather than keeping a Python duplicate. Existing Python orchestration
  remains, as the spec permits.
- The Release guard job runs for an App-prefiltered event unless the trusted
  comparison proves it ordinary. An unexecuted comparison still fails the
  classified check. This preserves normal PR behavior and failure visibility.
- An unavailable comparison omits the PR number when none was identified.
  This is preferable to a fabricated identifier or a planner failure.
- Release-only forge reads use a separate trait, keeping unrelated fake
  implementations unchanged.
- Live PR association is checked before proposal-record retries. Invalid
  `--pr` on push is an argument error, and the first-parent walk stops at
  50,000 commits with an unavailable result. These are conservative internal
  choices.
- Main is checked again after creating the proposal record; a newly stale
  draft is closed. If the record write itself fails, the unrecorded draft
  remains unpublishable and a rerun replaces it. Both paths are exercised.
- PR descriptions cap copied notes at 60 KiB and link to omitted sections.
  Changelogs remain the published source.
- Shared strict JSON code moved into `.github/lib/strict-json`, with
  evidence-store re-exports. This avoids duplicate parsers.
- Fixture histories use fast-import; repeated section/tree reads are cached;
  slow cases were split. Accepted-publication fixtures use one package after
  Windows timing failures, alongside existing multi-package recovery tests.
- No live release, tag, distribution write, or full-scope hosted run occurred.
  The spec explicitly reserves live publication for a separate author action.
- The log leaves an evidence-store parity-fixture failure and a resolved-plan
  failure attributed to concurrent work outside this feature. They are
  recorded limitations, not newly verified failures in this review. No other
  unfinished in-scope deliverable is identified.

## Requirement coverage and verification

This is noninteractive release automation. Level 1 in-process and hermetic
subprocess tests are appropriate; no requirement needs terminal rendering or
OS keyboard verification. Live publication is outside this review’s authority.

| Requirement | Strongest evidence examined | Verification level |
| --- | --- | --- |
| Four version assertions survive package bumps | Implementation log’s normal and scratch bumped-version runs; rehearsal implementation and exact filters | L1; recorded runs, not repeated here |
| Parsed manifest, dependency, lockfile, and changelog equivalence; author overrides; modes and line endings | Committed Git fixtures through library and shipped guard; 94 release-area tests passed | L1, including real subprocesses and Git objects |
| Verified App PR association, original base, accepted tree, and merge forms | Evidence-client comparison fixtures and CLI failures; focused recipe passed | L1, fake forge/store plus real Git and CLI wiring |
| Zero release-only cells; retain older-range, anchor, policy, and full-run work | 17 focused planner tests, including the real guard projection | L1, canonical planner and Git fixtures |
| Exact-head PR check, trusted builds, credential separation | Workflow contracts and real extracted check script | L1, workflow inspection and subprocess execution |
| Successful notes, isolated fallback, confined history, validated splicing | Node provider fake and Git fixtures; draft-content tests using the real guard | L1; provider requests are faked |
| Author-edited notes become release body at accepted commit; stale drafts and recovery | Publication driver cases with real Git and fake external boundaries | L1; no actual GitHub publication |

Reviewer runs:

- `release/`: `just test` — 94 passed, zero skipped, none at or above 5 s.
- `BISCUIT_TEST_NARROW='test(release) | test(plan_schema) | test(notes_adapter)' just test test-toolkit`
  — 71 passed, 544 filtered out, none at or above 5 s. All six Node groups ran.
- `evidence-client/`: focused comparison, reviewed-release, and proposal
  recipe — 45 passed, 1,125 filtered out, none at or above 5 s. The name filter
  also selected several unrelated proposal tests.
- `python3 scripts/ci/test_affected_scope.py ReleaseComparisonTests ReleaseGuardProjectionTests`
  — 17 passed in 10.392 s total; this is a suite duration, not one slow L1 test.
- `python3 scripts/ci/test_schema.py ReleaseComparisonValidationTests`
  — 10 passed.
- The isolated reproductions above confirmed the live-prompt defect through
  both Node and the compiled Rust wrapper, including all six missing-file cases.
- `actionlint` could not run because the command is unavailable. The workflow
  contract tests ran successfully; that does not substitute for actionlint.

The implementation log records earlier slow tests and their repairs with
subsequent timings below the limit. No unresolved slow test was observed in
the reviewer’s canonical runs. Cross-OS proof remains CI’s responsibility and
does not affect this readiness decision.

## Input robustness

The changed structured readers cover Cargo/release TOML, lockfile TOML,
proposal records, comparison documents and plan projections, report/content/
notes JSON, and provider reply JSON. Changelog prose itself is outside this
configuration matrix.

Default invalid-input behavior is rejection with a path or field location and
no publication or release-evidence reuse. The intentional exceptions are:

- Invalid or unavailable optional notes select deterministic notes; provider
  failures are per package. Failed combined splice validation restores the
  deterministic commit.
- Absent optional release overrides use workspace defaults; empty overrides
  are an explicit empty override list. TOML has no null value.
- Absent lockfile dependency lists mean no edges, as Cargo’s format permits.
- An ordinary comparison carries no release proof; unavailable proof retains
  ordinary scheduling. Unknown PR numbers are omitted, not set to zero.
- GitHub’s documented nulls, such as an unmerged PR’s merge timestamp or a
  deleted head repository, are handled explicitly by the forge readers.

The inspected tests exercise shared scalar, array, object, identity, and
version validators, then wire fields through control and invalid cases.
They cover missing values, explicit JSON nulls, whole-field type errors,
mixed and wholly invalid collections, empty values, duplicate keys, trailing
content, and TOML dotted-key syntax where applicable. Lockfile fixtures also
cover ambiguous identities and qualified edges; proposal fixtures exercise
create-only writes and conflicting retries; comparison schema fixtures bind
head and outcome to the permitted fields. No permissive parse-to-empty defect
was found. Normal defaulting and optional collection absence were distinguished
from malformed field shapes. The optional Node-skip and patched-tool fixture
replay limitations are recorded above, rather than described as stronger
verification than they provide.

## Implementation record

No statement in the implementation log was directly disproved by this
review’s executions, so no factual correction was made to that record.
This is the first review; there are no previous findings to carry forward.
