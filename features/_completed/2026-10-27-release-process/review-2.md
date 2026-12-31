---
$schema: feature-review.yaml
ready: false
findings:
  - 'R2-F1 (low): Rehearsal documentation incorrectly describes sniff-detection-cli as ineligible'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-23T14:09:09-08:00
spec: 2026-10-27-release-process/spec.md
implemented: true
log: /Volumes/coding/rusty-biscuit/features/2026-10-27-release-process/log.md
implemented_by: claude/opus
description: A **feature** review of `2026-10-27-release-process/spec.md`
feature: 2026-10-27-release-process/review-2.md
previous: 2026-10-27-release-process/review-1.md
next: 2026-10-27-release-process/review-3.md
---

# Release process review, iteration 2

The previous test-isolation finding is verified fixed. No new functional
failure was found in the release guard, planning exception, notes adapter,
or publication handoff. One low-priority correction remains in a source
comment and the guard guide, so `ready` remains false. It requires no
behavior change or author decision.

## Previous Finding Verification

Read `review-1.md` and the repair's `Finding Ledger` in `log.md` before
verification. There are no earlier reviews or pending human rulings in this
feature directory. The table checks the nine original instances and the two
additional ledger rows; completion claims alone were not used as evidence.

For the isolation reproduction, copied the action, shared strict JSON loader,
and root justfile into a temporary directory. Ran the normal Node suite and
each compiled Rust wrapper with runtime `CARGO_MANIFEST_DIR` pointing to the
temporary `tools/test-toolkit` directory. Repeated with the original prompt,
no prompt, and the prompt's `quoted data` wording changed to `untrusted data`.
All three configurations passed. No working prompt was edited or removed.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Normal notes tests depend on the live internal prompt | R1-F1.1–R1-F1.11 | verified fixed | All rows below checked; normal suite and wrappers pass for control, absent, and reworded prompt | Nothing |
| R1-F1.1 — Live-prompt Node assertion | Assertion runs only on explicit request | verified fixed | Removed from `notes.test.ts`; retained in `prompt.test.ts`; root `test-prompts` explicitly invokes it; direct opt-in control passes | Nothing |
| R1-F1.2 — Command-line wrapper | No live prompt dependency | verified fixed | Source-presence list excludes the prompt; exact compiled wrapper passes in all three configurations | Nothing |
| R1-F1.3 — Drafting wrapper | No live prompt dependency | verified fixed | Exact compiled wrapper passes in all three configurations | Nothing |
| R1-F1.4 — Reply-validation wrapper | No live prompt dependency | verified fixed | Exact compiled wrapper passes in all three configurations | Nothing |
| R1-F1.5 — Input-confinement wrapper | No live prompt dependency | verified fixed | Exact compiled wrapper passes in all three configurations | Nothing |
| R1-F1.6 — Report-loader wrapper | No live prompt dependency | verified fixed | Exact compiled wrapper passes in all three configurations | Nothing |
| R1-F1.7 — Splice wrapper | No live prompt dependency | verified fixed | Exact compiled wrapper passes in all three configurations | Nothing |
| R1-F1.8 — Fixture-based adapter behavior | Preserve committed-prompt and fallback behavior | verified fixed | Normal suite still commits its own temporary prompt, ignores dirty worktree wording, and verifies no-request fallback; passes in all three configurations | Nothing |
| R1-F1.9 — Production prompt reader | Preserve committed-H reader and fallback | verified fixed | Inspected `trustedPrompt` and `draftNotes`; the preceding fixture tests exercise these functions, including absent/empty prompt fallback | Nothing |
| R1-F1.10 — Other live-prompt dependencies | Sweep feature-added tests | verified fixed | Searches of the action and workflow contracts find the opt-in reader and temporary fixture writes; no normal wrapper source list names the live prompt | Nothing |
| R1-F1.11 — Regression guard and recipe | Guard runs; opt-in test has a runnable recipe | verified fixed | `notes_adapter_suite_reads_no_repository_file` passes both canonically and in all three isolated configurations; `just --dry-run test-prompts` succeeds | Nothing |

The new source guard is a narrow check for the former path-resolution
pattern, not a general detector of filesystem reads. The direct absence and
rewording reproductions above provide the behavioral evidence for this repair.

## Unblocked Findings

### R2-F1 (low): Rehearsal documentation incorrectly describes sniff-detection-cli as ineligible

**Authority: spec.** The scope explicitly retains the “temporary eligibility
list of `sniff-detection-cli`, `git-wt-cli`, and `evidence-client-cli`.”
However, the comment in the release package's
[version-bump rehearsal](../../release/lib/examples/version_bump_check.rs#L44)
says “None of these packages is release-eligible,” although its five-package
list includes `sniff-detection-cli`. The
[rehearsal guide](../../release/docs/guard.md#L147) repeats that the selected
packages are not eligible. This incorrectly describes an explicitly enabled
package and can mislead someone interpreting the rehearsal's rejection.

The executable behavior is correct. `release-plz.toml` explicitly enables
`sniff-detection-cli`. A direct run of the shipped `release-guard check`
against two temporary committed trees, using that actual configuration and a
`sniff-detection-cli`-only bump with its lockfile update and new changelog
section, exited 0 with `outcome: conforming` and the package in `packages`.
The combined rehearsal instead encounters the ineligible `queue-cli` first;
the implementation's recorded rehearsal identifies
`queue/cli/Cargo.toml: ineligible-package`.

**Smallest repair:** change the source comment and guide to say that the
rehearsal includes ineligible packages and currently stops at `queue-cli`.
Keep the eligibility policy, assertion, fixture scope, and test behavior.
No new test or protection layer is needed. This does not reopen the accepted
decision to run the guard during the rehearsal.

## Blocked Findings

None. Every remaining change has a straightforward recommendation within
the spec and author decisions.

## Recurrence

None. R1-F1's test-isolation class is repaired in every required instance.
R2-F1 is a newly identified factual documentation error, not a partial repair,
regression, or sibling of that class.

## Requirement coverage and verification

This feature automates noninteractive release work. Level 1 in-process tests
and hermetic subprocesses are appropriate for the specified behavior; no
requirement handles terminal rendering or physical keyboard input. External
publication remains a separate author action, as the spec requires.

| Requirement | Evidence examined | Verification level and limit |
| --- | --- | --- |
| Four version-sensitive groups survive package version bumps | Dynamic package-version assertions in queue, unchained-ai, and sniff; tree-hugger normalizes only the package version and retains extractor revision; rehearsal refreshes local lock entries and enforces exact selected-test counts | L1; inspected implementation and original recorded normal/bumped runs; expensive rehearsal not repeated |
| Guard permits only parsed release substitutions | Release-area suite checks member eligibility, increasing versions, renamed/target/build/dev requirements, inherited root requirements, lock identities/edges, changelog history, first creation, formatting, modes, links, and committed-tree independence | L1; 94 tests passed through the area recipe |
| Trusted Release PR identity and original base survive author edits and merge forms | Comparison tests use immutable proposal records, real Git histories, fake forge/store responses, and fetch wiring; check stale bases, foreign identity, changed trees, squash, merge, and rebase | L1; library tests and three shipped-CLI cases passed |
| Release-only changes add no new test cells while prior work remains scheduled | Canonical planner fixtures cover a conforming PR, accepted release, older ranges/anchors, unavailable/rejected comparisons, changelog inputs, policy work, and explicit full runs | L1; 17 planner cases passed |
| Latest-head PR check uses the trusted comparison | Workflow contracts and extracted reporting-script fixtures bind the plan to the validated head and preserve failure visibility; inspection confirms protected-main builds and step-specific credentials | L1; focused workflow contracts passed; no hosted workflow run |
| Optional AI notes use confined history, fixed provider/model, and isolated fallback | Normal Node groups cover package-scoped committed input, trusted prompt, missing key/prompt/history, provider errors, reply validation, and byte splicing; Rust content tests verify the guarded combined result | L1; fake provider, no external request |
| Author edits supply published notes at the accepted commit; stale drafts and partial publication recover safely | Publication driver cases verify accepted changelog text, exact selection, refusal before writes, changing main, missing proposal records, and recovery; reviewed-release tests retain H's evidence while authorizing A | L1; real Git with fake external boundaries, no live tag or Release |
| Documentation and skills describe the implemented process | Reviewed release guide, guard guide, planner integration, and rust-devops guidance | R2-F1 is the remaining factual correction |

Reviewer executions:

- `release/`: `just test` — 94 passed, none skipped; no individual test at
  or above 5 seconds in Nextest's output.
- `BISCUIT_TEST_NARROW='test(release) | test(plan_schema) | test(notes_adapter)' just test test-toolkit`
  — 72 passed, 544 filtered out, none at or above 5 seconds. All six Node
  groups ran.
- `evidence-client/`: filtered comparison, reviewed-release, and proposal
  run — 42 passed, 1,128 filtered out, none at or above 5 seconds. The name
  filter also matched several unrelated proposal tests.
- `evidence-client/`: `BISCUIT_TEST_NARROW='test(release::comparison_)' just test`
  — all three CLI cases passed, 1,167 filtered out, none at or above 5 seconds.
- `python3 scripts/ci/test_affected_scope.py ReleaseComparisonTests ReleaseGuardProjectionTests`
  — 17 passed in 10.424 seconds for the suite, not one slow test.
- `python3 scripts/ci/test_schema.py ReleaseComparisonValidationTests`
  — 10 passed.
- Isolated prompt controls — the normal Node suite plus six exact Rust
  wrappers and the source guard passed with the original, absent, and
  reworded prompt. The explicitly invoked live-prompt test passed on the
  original checkout.
- `just check-tier-coverage release` and `just check-tier-coverage test-toolkit`
  — no stranded tests. `just --dry-run test-prompts` parses and includes the
  new opt-in Node test; the full prompt recipe was not run.
- Direct temporary-Git eligibility reproduction — the real release
  configuration accepts the `sniff-detection-cli` release-only bump.

No unresolved slow test appeared in these runs. Earlier slow tests have
recorded subsequent passing timings below the limit. Actionlint, full
workspace suites, cross-OS runs, the bumped-version rehearsal, and live
publication were not rerun for this small test-isolation repair. Cross-OS
evidence remains CI's responsibility and does not affect this review's
readiness decision.

## Input robustness

The repair adds no structured loader. Rechecked the feature's existing TOML
manifest/lockfile readers, proposal and comparison readers, planner
projection, and report/content/notes/provider JSON boundaries against their
tests. Changelog Markdown is outside the configuration matrix.

Default invalid-input behavior remains a located rejection with no
publication or release-evidence reuse. Intentional exceptions remain:

- Missing optional release overrides use workspace defaults; an empty
  override list is explicit. TOML has no null value.
- An absent lockfile dependency list means no edges; malformed lists or
  elements are rejected.
- Missing or unusable notes use deterministic sections. Provider failures
  are isolated per package; combined splice/guard failure restores the
  deterministic edit.
- Missing/unavailable release provenance retains ordinary scheduling and
  cannot authorize publication. Ordinary comparison results carry no proof.
- Forge fields that legitimately contain null, such as an unmerged PR's
  merge timestamp or a deleted head repository, have explicit handling.

Existing tests exercise shared field validators and document loaders with
control inputs, absent/null/type/empty shapes, malformed collection elements,
duplicate keys, trailing input, and relevant TOML syntax. The code-smell
search found no new permissive parse-to-empty path. Manifest discovery's
non-UTF-8 filtering does not filter configuration collection elements, and
version parsing's `.ok()` is followed by an explicit invalid-version error.
No additional input-robustness finding was established.

## Implementation record corrections

Corrected both statements in `implementation-log.md` that said none of the
five rehearsal packages was eligible, and appended a dated note describing
the actual rule and the direct guard reproduction. The record now says that
the combined rehearsal includes ineligible packages and first rejects
`queue-cli`, while `sniff-detection-cli` is eligible. This factual record
correction is not a separate finding or human-review item. The corresponding
source comment and current guide remain R2-F1 for the repair step.

No author decision is required, and no implementation choice meets the
threshold for a separate post-cycle human review.
