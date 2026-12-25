---
$schema: feature-review.yaml
ready: false
findings:
  - 'R2-F1 (high): Cache setup contract exceeds the loaded-host L1 time limit'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: '2026-11-22T11:56:09-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: true
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-2.md
previous: 2026-11-06-merge-triggered-os-runs/review-1.md
next: 2026-11-06-merge-triggered-os-runs/review-3.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/log.md
implemented_by: claude/opus
---

# Review 2

Both previous findings are verified fixed, including every child in the
repair ledger. No new functional defect was found in merge-triggered
planning, evidence ingestion, certification, or reporting. Readiness
remains false because an existing test exceeded the review's mandatory L1
time limit. This is a new, unrelated test performance finding, not a
partial repair or a sibling of either previous finding.

This review covers the current working tree against the revised spec and
its author decisions, including the repair's migration, pull-request
rerun, inbox, and retention changes. Review 1 contains no pending human
ruling. No new decision requires a human.

## Previous Finding Verification

Required instances come from the repair's `### Finding Ledger` in
[log.md](log.md). Test names below refer to the evidence-client package
unless another package or Python suite is named. Its full L1 suite was
rerun through `just test`; artifact-directory boundary tests were rerun
through the Python suite runner. Source inspection supplements those runs.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Rerun evidence is rejected when artifact names repeat | R1-F1.1–R1-F1.14 below | **verified fixed** | Public replay checks ingestion, certification, preservation of the earlier failure, and subsequent planning | Nothing |
| R1-F1.1 — Native observations | Select the imported attempt's observation | **verified fixed** | `hosted::each_repeated_name_is_read_from_the_upload_of_the_attempt_being_imported`; ambiguous-upload refusal test; envelope attempt selection | Nothing |
| R1-F1.2 — WSL2 observations | Apply the same selection to WSL2 | **verified fixed** | Same tests' WSL2 cases; lost-runner replay requires no rejected observations | Nothing |
| R1-F1.3 — JUnit archives | Read cited reports across repeated native/WSL2 names | **verified fixed** | Repeated-name tests select recorded report digests, refuse nonmatching bytes, and accept identical cited bytes | Nothing |
| R1-F1.4 — Test completions | Match completion and retain whole-cell checks | **verified fixed** | Repeated-name completion cases, digest-mismatch refusals, certification suite | Nothing |
| R1-F1.5 — Command statuses | Select lint/check status by verified attempt | **verified fixed** | Repeated lint status selects attempt 2; ambiguous/unbound candidates refused. Lint/check share `command_of` and `attempt_status`; both gates have hosted controls | Nothing |
| R1-F1.6 — Command completions | Use that command attempt's completion | **verified fixed** | Current completion selected; failed rerun cannot borrow the earlier completion. Lint/check share `command_completion` | Nothing |
| R1-F1.7 — Command proofs | Select proof for the verified attempt | **verified fixed** | `hosted::a_command_proof_is_read_from_the_attempt_it_proves`: current, only older, and ambiguous current proofs | Nothing |
| R1-F1.8 — Certification bindings | Preserve current/retained slice, status, build checks | **verified fixed** | Certification/run-record suites and lost-runner/partial-rerun replays; shared `bound_producer` preserves the producer check | Nothing |
| R1-F1.9 — Plan and admission | Preserve exact-attempt/head checks | **verified fixed** | Selection tests and replays, including foreign/expired/newer-than-producer refusal | Nothing |
| R1-F1.10 — Certification and planning | Passing rerun supersedes earlier failure without erasing it | **verified fixed** | `replay::a_failed_producer_rerun_certifies_the_later_attempts_pass_and_keeps_the_earlier_failure` asserts Windows anchor creation, retained failure, and later accepted planning decision; qualification, command, retention controls bound the ordering | Nothing |
| R1-F1.11 — Migration | Resolve repeated report/completion names by digest | **verified fixed** | `migration::a_hosted_member_is_read_from_the_upload_holding_the_recorded_bytes`; caller still checks digest if no copy matches | Nothing |
| R1-F1.12 — Late earlier import | Ignore future attempt-qualified plans | **verified fixed** | `run_records::an_earlier_attempt_read_late_ignores_a_later_attempts_upload`; replay reimports attempt 1 after attempt 2 | Nothing |
| R1-F1.13 — Pull-request reruns | Bind all statuses and select repeated unsuffixed plan | **verified fixed** | Native/WSL workflows bind statuses on every event; workflow contract and two `a_repeated_unsuffixed_plan…` tests cover selection and refusal without identifying claims | Nothing |
| R1-F1.14 — Inbox identity | Refuse public submissions claiming hosted identity | **verified fixed** | `inbox::inbox_refuses_a_test_observation_claiming_a_hosted_producer`; `safe_metadata` rejects the claim | Nothing |
| R1-F2 — Single-artifact downloads disappear from run reports | R1-F2.1–R1-F2.9 below | **verified fixed** | Shared download action normalizes the boundary; reader tests reproduce old layout failures and verify corrected outcomes | Nothing |
| R1-F2.1 — Summary | Preserve one area's directory | **verified fixed** | Summary uses shared action with `key: report`; test-toolkit pattern-download contract passes | Nothing |
| R1-F2.2 — Current record slice | Preserve cells from a single slice | **verified fixed** | `RecordBoundaryTests` compares raw/normalized layouts through slice reader and full record writer | Nothing |
| R1-F2.3 — Current build status | Preserve result/stage | **verified fixed** | Single-build boundary case restores `success`/`publish` through `build_rows` | Nothing |
| R1-F2.4 — Retained downloads | Preserve directory identity before binding | **verified fixed** | `FetchTests`: zero/one/many, paging, newest repeated name, digest mismatch, expiration, malformed listing, escaping members | Nothing |
| R1-F2.5 — Area audit | Expose lone status to verification/rollup | **verified fixed** | Both pattern downloads use shared action; `AuditBoundaryTests` verifies discovery and binding | Nothing |
| R1-F2.6 — Named downloads | Preserve fixed destinations | **verified fixed** | Explicit `name:` downloads remain direct-to-destination; no pattern normalization applied | Nothing |
| R1-F2.7 — Protected Rust readers | Preserve artifact/member identity | **verified fixed** | Hosted/certification readers select ZIP members by artifact identity; anchor names match none of their evidence prefixes | Nothing |
| R1-F2.8 — Distribution | Verify multiple-match invariant | **verified fixed** | Selection requires complete target set; uploads fail on missing files; workflow contract permits only this guarded exception | Nothing |
| R1-F2.9 — Local CI diff | Preserve pattern-download directories | **verified fixed** | `just ci-diff` uses `gh run download -p`, whose pattern path separates artifacts; repair leaves it unchanged | Nothing |

All added sibling cases in the repair are included above. The inventory
has 23 child rows: 17 repairs and six clean controls. No instance remains
open. The attempt-ordering rule is limited to the same verified hosted
workflow run, cell, commit, and applicable test filter; unrelated runs,
equal attempts, and non-hosted producers remain unordered. The inbox
refusal protects that identity. The repair is consistent with the spec's
retry behavior and needs no separate author approval.

## Unblocked Findings

### R2-F1 (high): Cache setup contract exceeds the loaded-host L1 time limit

**Authority — defect and the review's mandatory test gate.** The review
instructions say “a test at 10 s or longer fails, whatever it takes alone”
and require reporting slow tests discovered outside this feature. In the
test-toolkit package,
[`ensure_sets_up_a_fresh_qualifying_host_in_spec_order`](../../tools/test-toolkit/tests/kache_init_contracts.rs:167)
took **11.027 seconds** in the canonical package run. Its assertions
passed, but the duration gate failed. This uses the existing realistic
fixture without an input mutation.

**Class:** subprocess-heavy tests compete for shared host resources and
exceed the L1 duration budget in a package run despite being fast alone.

The command was `just test test-toolkit --test ci_workflow_contracts`.
The root recipe ran the whole package despite the target arguments:
nextest reported 586 executed tests, four skipped, and 13 slow. This
review does not describe that run as passing. All 288 workflow contract
tests passed without a slow result.

`sniff hardware --json` reported ten logical cores. `uptime` immediately
after the package run reported load averages **22.78, 11.32, 8.89**,
so the loaded-host allowance applies. Every slow test was then run in its
own nextest invocation:

```bash
cargo nextest run -p test-toolkit --test <binary> -E 'test(=<test-name>)'
```

**Instance sweep:** all 13 slow results were remeasured. Twelve were below
ten seconds in the package and below five seconds alone, clearing them
under the stated allowance. The setup test remains failing despite its
fast isolated result. Times below are seconds.

| Child ID | Site / test | Shape tested | Observed package / alone | Expected result |
|---|---|---|---|---|
| R2-F1.1 | `kache_init_contracts::ensure_sets_up_a_fresh_qualifying_host_in_spec_order` | Existing fresh qualifying host | **11.027 / 2.426** | Under 5 seconds normally, under 10 loaded; **repair required** |
| R2-F1.2 | `kache_status_contracts::status_fails_when_the_kache_wrapper_is_another_executable` | Existing fixture | 5.181 / 0.828 | Clean under loaded-host allowance |
| R2-F1.3 | `kache_status_contracts::status_fails_when_the_pin_names_another_store_than_kache_resolves` | Existing fixture | 5.170 / 0.810 | Clean under loaded-host allowance |
| R2-F1.4 | `kache_status_contracts::status_fails_when_the_kache_wrapper_path_does_not_exist` | Existing fixture | 5.347 / 0.859 | Clean under loaded-host allowance |
| R2-F1.5 | `kache_status_contracts::status_fails_when_the_store_cannot_clone_into_the_checkout` | Existing fixture | 5.320 / 0.851 | Clean under loaded-host allowance |
| R2-F1.6 | `kache_status_contracts::status_fails_when_the_store_is_not_pinned` | Existing fixture | 5.272 / 1.152 | Clean under loaded-host allowance |
| R2-F1.7 | `kache_status_contracts::status_fails_when_the_store_cannot_clone_into_the_worktree_base` | Existing fixture | 5.616 / 0.892 | Clean under loaded-host allowance |
| R2-F1.8 | `kache_status_contracts::status_honors_an_empty_rustc_wrapper_env_over_a_kache_config` | Existing fixture | 5.255 / 0.820 | Clean under loaded-host allowance |
| R2-F1.9 | `kache_status_contracts::status_reports_a_kache_rustc_wrapper_env_without_config_as_active` | Existing fixture | 5.351 / 0.800 | Clean under loaded-host allowance |
| R2-F1.10 | `kache_status_contracts::status_reports_a_kache_wrapper_in_a_parent_directory_config_as_active` | Existing fixture | 5.263 / 0.872 | Clean under loaded-host allowance |
| R2-F1.11 | `kache_status_contracts::status_reports_a_kache_wrapper_hidden_by_a_legacy_config_as_inactive` | Existing fixture | 6.653 / 0.953 | Clean under loaded-host allowance |
| R2-F1.12 | `kache_status_contracts::status_reports_a_kache_wrapper_in_a_legacy_config_as_active` | Existing fixture | 6.776 / 1.058 | Clean under loaded-host allowance |
| R2-F1.13 | `kache_status_contracts::status_reports_a_kache_config_wrapper_as_active_by_name_or_path` | Existing three-spelling fixture | 9.614 / 2.452 | Clean under loaded-host allowance |

Remaining tests in these two binaries were below five seconds in the
same package run. The shared fixture is
[`KacheHostFixture`](../../tools/test-toolkit/tests/common/kache.rs:105).
The failing setup test invokes `_ensure-kache`, verifies setup order and
configuration, then invokes `kache-status` to verify the resulting host.
The fake shell tools also launch Python for daemon/configuration work.
These measurements establish contention, not which subprocess causes it.

**Recommended repair:** profile the test and shared fixture, remove
redundant subprocess work while preserving setup-order and final-state
assertions, and verify both the isolated test and `just test test-toolkit`.
Keep the repair focused on execution cost. Do not raise timeouts, move the
test to another tier, drop assertions, or clear the finding solely from
its isolated pass. A small measured fixture repair is preferable to a new
testing framework. No merge-triggered behavior or author decision needs
to change.

## Blocked Findings

None. R2-F1 can be repaired within the current test contract.

## Recurrence

None. R2-F1 concerns test execution cost and does not repeat review 1's
artifact-identity or download-layout classes. Both previous findings
remain verified fixed.

## Input Robustness Matrix

The repaired hosted readers retain strict JSON loading and public
validation after upload selection. Tests cover wrong attempt/run, absent
or ambiguous binding, member digest mismatch, missing completion/proof,
and incompatible plan claims. Claims select a candidate; they do not by
themselves qualify its evidence.

The admission, binding, slice, and record contracts retain their existing
field/document-shape tests. Invalid identity documents fail before
publication; invalid dependent slices/build statuses make dependent
results unavailable. Null area/producer identity is an intentional binding
exception; retained evidence still needs a verified producer. No new file
format or configuration loader was introduced by the repair. The new REST
listing helper has malformed-listing, expiration, digest, and extraction
tests. No permissive fallback was found that changes a load-bearing
decision in this repair.

## Requirement Verification and Limits

| Requirement | Verification level and evidence | Assessment |
|---|---|---|
| Plan from available evidence without waiting for PR CI; retain failures and execute missing cells | Level 1 planner contracts, typed decisions and qualification; scope reads anchors after promotion and contains no PR wait | Appropriate |
| Carry unproved work from independent environment anchors | Level 1 synthetic histories, inherited probes, qualification and certification | Appropriate |
| Main-only recheck, unchanged merge gate, stale retry fences | Level 1 workflow contracts, executed workflow-shell tests, retry suite and admission validation | Appropriate |
| Independent certification; shared archive failure; pending inbox proof; canceled attempts; zero-work coverage | Level 1 public APIs with fixture GitHub facts and conditional memory storage; certification/replays rerun | Appropriate |
| Repeated artifact names and retained/rerun outputs | Level 1 public ingestion/certification/planning replay, command/migration/inbox/retention controls | Previous finding fixed |
| Cell outcomes, build stage/result, failure attribution, attempt identity | Level 1 record suite and raw-versus-normalized download-boundary tests | Previous finding fixed |
| Seeding independent of retired nightly event | Explicit environment selector, seed suite and frozen selection comparison | Appropriate |
| Queue replacement, live producer identity, start latency, mixed-OS anchor advancement | Spec's post-merge observation procedure | Deployment observation remains; not a branch-readiness finding |

No interactive terminal behavior is required here. Real-terminal or OS
keyboard tests would not strengthen these planning/evidence checks.
Cross-OS evidence remains CI's responsibility. Durable R2 run-record
copies and missing-artifact consumption remain owned by the designated
follow-on work, as already decided.

## Verification Results

- `just test` in `evidence-client/`: **826 passed, one skipped, none at or
  above five seconds**. Includes all hosted, replay, qualification,
  migration, inbox, retention, run-record, and certification tests above.
- Python canonical suite runner: artifact directories **24 passed**,
  post-merge reports **70 passed**, retry decisions **94 passed**, artifact
  bindings **18 passed**, resolved plans **130 passed**, seeding **39
  passed**.
- Root `just test test-toolkit --test ci_workflow_contracts`: **586
  executed, four skipped, 13 slow; duration gate failed**. All 13 slow
  tests were remeasured individually, with the twelve cleared controls and
  remaining failure listed above. All 288 workflow contracts passed.
- `actionlint` on the six reviewed workflows reports only the two existing
  `SC2153` informational diagnostics in `_package-ci.yml`, where
  `COMPLETION` is supplied in the step environment.

The package-run log is `/tmp/merge-review-workflow-tests.log`; isolated
timings are `/tmp/merge-review-alone-<test-name>.log`. The canonical
slow-test record also captured the package run. Timings are retained in
this review so it does not depend on temporary files.

## Implementation Record Corrections

Corrected two stale statements in
[implementation-log.md](implementation-log.md) that described repeated-name
ingestion as unfixed and outside the plan. Dated notes explain the repaired
behavior and public replay used to verify it. Also corrected
[log.md](log.md)'s arithmetic: 23 child rows and 17 repairs, rather than
24 and 18. These are record corrections, not findings or author-review
requests.
