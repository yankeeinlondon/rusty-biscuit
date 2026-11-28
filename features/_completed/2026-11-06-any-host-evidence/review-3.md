---
$schema: feature-review.yaml
ready: false
findings:
  - 'R2-F3 (high): Release-command verification retains an uncleared Windows speed failure'
  - 'R3-F1 (high): Windows JUnit staging and differential tests exceed the Level 1 budget'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: 2026-11-21T21:20:31-08:00
spec: 2026-11-06-any-host-evidence/spec.md
implemented: true
description: A **feature** review of `2026-11-06-any-host-evidence/spec.md`
feature: 2026-11-06-any-host-evidence/review-3.md
previous: 2026-11-06-any-host-evidence/review-2.md
next: 2026-11-06-any-host-evidence/review-4.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-any-host-evidence/log.md
implemented_by: claude/opus
---

# Review 3

The feature is **not production ready**. The producer, generated-output, and
browser-discovery repairs are verified fixed. The original bootstrap test is
also repaired, but the release-command sweep retains an uncleared Windows
timing. Five additional Windows tests have unresolved speed results. These
are measured test defects, not a request for missing cross-OS evidence.

No author decision is needed. Reducing repeated test setup or narrowing a
test to the behavior it verifies is reversible and within the existing scope.
The fact that changing a shared recipe would select more CI work does not
reserve that choice for the author. Prefer the smallest test-local repair
that preserves the assertions and the end-to-end behavior being proved.

Neither earlier review contains human rulings. This review preserves the
spec's rulings and accepted implementation choices: plan generation 9,
clean standalone execution through the isolated hook, explicit hand-fed
plans remaining smoke runs, and exact-head dependent-compilation proof for
release readiness. Operator cutover, client publication/pinning, and CI's
cross-OS evidence remain outside this readiness decision.

## Previous Finding Verification

Required instances include the repair ledger's added child rows. Evidence
below combines code inspection with public-API and producer tests; ledger
completion flags were not used as proof. The earlier closed findings are
included to make the verification history explicit.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Proofless test passes bypass the new qualification requirements | R1-F1.1–R1-F1.10: test/receipt projections, listings, companion/command proof, failures, advisory/release, L1 substitution, reusable result | **verified fixed** | The v9 proof requirement remains in `qualification/resolve.rs`; proofless receipts and L1 substitution remain refused. The 739-test evidence-client run includes execution, inbox, capture and lifecycle controls. | None. |
| R1-F2 — Execution facts are invented, omitted, or not compared | R1-F2.1–R1-F2.14: hook/native/archive observations, build/tool/browser comparison, consumers, schema mirrors and lint flags | **verified fixed** | Shared `recording/observe.rs` and `qualification/execution.rs` still observe and compare the facts. Observe/execution/command tests pass; hook tests and hosted workflow contracts pass. The later browser-cache sibling is verified separately below. | None. |
| R1-F3 — Local producers omit required reusable activities | R1-F3.1–R1-F3.13: standalone, hook staging/preparation, identity, remote/seed, hosted, verifier/result, build settings, names and Node outputs | **verified fixed** | `companion_suites.py --install-node` installs from the frozen lockfile before selected Node suites. Hook invokes it in its bound private capture. `cross-check.sh` selects planned companions for Unix legs, runs them before the after-check, and stages their results. CLI `rig_companions` and hook `local_activities` both use `capture::staged_companions`. The public capture test proves full results qualify and omitted work remains unproved. Preparation tests cover fresh dependencies, missing pnpm and failed install; hook and capture suites pass. Seed's current Windows/WSL2 L1-only classification is preserved; registered companions are Ubuntu-only. | None. The formerly missing producer execution/preparation is implemented, not merely rejected safely. |
| R1-F4 — Activation restrictions are not honored across callers | R1-F4.1–R1-F4.13: launcher, workflows, preview/hook/remote/seed, status ingestion, promotion/release/publication | **verified fixed** | Refused credit/writes still propagate through the workflow inputs and refusal artifact; hosted collection refuses that marker. Rust activation, hosted, producer and workflow contract tests pass. | None. |
| R1-F5 — A remote retry produces a collection with a missing predecessor | R1-F5.1–R1-F5.10: selection, carried collections/reports, hook policy, command chains, readers/order/filter/context/diagnostics | **verified fixed** | `recording/retry.rs` retains original context and verified report bytes; capture tests cover cross-run predecessors, compaction, invalid context and unlinked controls. The hook retains its explicit no-retry policy. | None. |
| R1-F6 — A failed inbox push prevents retry of the saved submission | R1-F6.1–R1-F6.6: rejected push, durable recovery, generic transport, idempotence, closed lifetime and retry instructions | **verified fixed** | Saved transport still distinguishes never-created, uncertain and observed-created lifetimes. Temporary-remote rejection/replay and closed-lifetime tests pass in the evidence-client run. | None. |
| R1-F7 — Producer and source-ref restrictions still exclude eligible host evidence | R1-F7.1–R1-F7.9: branch/main scope, truthfulness, inbox admission, merged-PR promotion, legacy restriction, retry scope and explanation | **verified fixed** | `tested_scope` and inbox eligibility still use verified reachability and branch/PR context. Branch, already-main and squash-merge controls pass. Legacy-only restrictions remain separate. | None. |
| R2-F1 — Hosted captures reject their companion dependency directories | R2-F1.1–R2-F1.8: hosted test/lint/check, hook, remote/WSL, downstream refusal, added Python-bytecode sibling | **verified fixed** | Hosted test/lint, hook and remote output lists cover root plus all three pnpm workspace members' `node_modules`. Contract tests derive the set from `pnpm-workspace.yaml`; the public real-Git capture test rejects an undeclared nested directory and accepts its exact declaration. Hosted check/WSL paths do no Node work. Workflow and remote environments suppress Python bytecode before captured commands; effective WSL forwarding is checked. Checkout refusal remains conservative. | None. The additional workspace member and Python-cache sibling discovered during repair are included. |
| R2-F2 — Browser observation misses the supported Playwright cache | R2-F2.1–R2-F2.5: cache-only runtime, override, conventional paths/order, harness agreement and all observer callers/refusal | **verified fixed** | Observer and harness now share the same branch order and macOS cache layout. Observe tests cover cache-only Chromium, first-listed choice, explicit/missing override, conventional precedence and no browser. Execution still refuses absent or incompatible browser proof. | None. |
| R2-F3 — The bootstrap workflow test exceeds the Level 1 time budget | R2-F3.1–R2-F3.9: bootstrap and every release-path driver group, including the command group's split successors | **partially fixed** | Three independent bootstrap tests retain the inventory/length guard; they and the other original groups pass locally below five seconds. Windows bootstrap measurements are 2.420, 2.775 and 3.200 s. The split authorization-command case is still 5.362 s in its package run; 2.740 s isolated does not establish the required loaded-host clearance. | R2-F3.2's command-group successor remains uncleared, detailed below. The bootstrap repair itself is complete. |

## Unblocked Findings

### R2-F3 (high): Release-command verification retains an uncleared Windows speed failure

**Authority: spec and review test contract.** The spec requires verification
using the repository's `rust-testing` skill. This review's explicit rule says
an L1 test over five seconds fails; a five-to-ten-second loaded-run result
needs both a qualifying load measurement and an isolated result at most five
seconds. The repair's final Windows run records
`release_path_commands_act_only_on_the_clients_authorization` at **5.362 s**.
Its **2.740 s** isolated result has no corresponding load evidence establishing
the exception. This is the remaining instance of R2-F3, not a bootstrap
behavior failure.

**Class:** repeated release-driver setup leaves an ordinary L1 verification
case over its execution budget in its containing suite.

The test lives in test-toolkit's
[workflow contracts](../../tools/test-toolkit/tests/ci_workflow_contracts.rs:2968)
and runs the existing Python release driver. All instances below use the
same shipped fixture driver and declared L1 target. Windows timings are read
directly from `/tmp/xc-win-tt-final2.log`; the isolated result is in
`/tmp/xc-win-alone4.log`. These agree with the repair log, except that the
completion claim incorrectly treats the whole finding as fixed.

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R2-F3.1 | Three `release_path_the_bootstrap_*` successors | Publish only client; refuse existing tag; check/publish once | Clean: 2.420–3.200 s on Windows; all three run locally | Each case within budget; keep inventory guard |
| R2-F3.2 | Command-group successors | Outputs/errors; refusal without authorization; action on authorization | First two clean: 2.028/2.732 s. Authorization action: **5.362 s suite / 2.740 s isolated**, no qualifying load recorded | Within budget in suite, or documented loaded-host clearance |
| R2-F3.3 | Recovery-group successors | Missing release, partial recovery, failing status | Clean: 3.061, 4.657, 2.862 s | Within budget with all cases retained |
| R2-F3.4 | Publication-group successors | Fresh clone, recorded writes, idempotent rerun | Clean: 2.832, 4.342, 1.347 s | Same |
| R2-F3.5 | Refusal-group successors | Inconsistent state, missing authorization, mismatched Git/forge, ancestry | Clean: 2.731, 4.461, 1.546, 2.843 s | Same |
| R2-F3.6 | Dry-run commands | Calculate without credentials | Clean: 2.232 s | Same |
| R2-F3.7 | Remote tags | Resolve peeled origin commits | Clean: 4.547 s | Same |
| R2-F3.8 | Revision selection | Only untagged versions at head | Clean: 2.363 s | Same |
| R2-F3.9 | Selection/drafts/validation/configuration/forge/inventory | Existing driver controls and case inventory | Clean: each below 3 s in the Windows log; local suite also below five seconds | Keep every case selected by L1 |

**Smallest repair:** measure the authorization case's remaining driver work
and remove redundant setup or independent repeated invocations without
dropping its assertions. Recheck the case alone and within test-toolkit's
Windows package run. If relying on the loaded-host exception, record host
load at the suite run, not an inference from concurrent tests. Do not change
the production release protocol to repair a fixture-speed problem.

### R3-F1 (high): Windows JUnit staging and differential tests exceed the Level 1 budget

**Authority: defect and review test contract.** Normal Windows L1 package
runs exceed the required per-test budget for the existing JUnit staging
fixture and one evidence-client differential scenario. The author explicitly
requires findings for slow tests in the implementer's recorded runs,
including tests outside the original edits. Repair-log X2 and X3 acknowledge
these failures but leave them unresolved. Recording `os_failing: windows`
does not repair or waive them.

**Class:** resource-heavy integration fixtures repeat subprocess or repository
setup until normal L1 execution exceeds its per-test budget; these are newly
identified siblings of review-2's R2-F3 speed finding.

Test-toolkit's [JUnit fixture](../../tools/test-toolkit/tests/junit_staging_contracts.rs)
builds a fresh two-package workspace and drives the whole nested `just test`
chain in four independent tests. The success case still takes **5.992 s
alone**, so the problem is not only package-run contention. Evidence-client's
[differential fixture](../../evidence-client/lib/tests/l1/differential.rs:733)
rebuilds a frozen Git repository, imports evidence and evaluates a scenario.
Its terminal scenario is **5.041 s** in the package run and **2.734 s alone**;
the record supplies no load measurement that clears the former result.

The sweep below includes every current JUnit staging test, every differential
scenario sharing that setup, and the already-repaired expensive tree scans.
Inputs are the existing frozen fixtures, without synthetic payload changes.
Windows source logs: `/tmp/xc-win-tt-final2.log`, `/tmp/xc-win-alone4.log`,
`/tmp/xc-win-ec.log`, and `/tmp/xc-win-alone5.log`. Current macOS runs pass
these same tests below five seconds. R2-F3 above owns release-driver cases;
they are not duplicated in this finding's repair inventory.

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R3-F1.1 | JUnit `two_package_success_stages_one_report_per_package` | Successful two-package recipe, names, absent environment | **9.149 s suite; 5.992 s isolated** | At most five seconds alone and in a quiet suite; apply loaded-host rule only with its evidence |
| R3-F1.2 | JUnit `first_package_failure_still_runs_and_stages_the_rest` | First package fails, later package still executes | **9.111 s suite** | Same; preserve failure propagation and both reports |
| R3-F1.3 | JUnit `per_package_flags_reach_only_their_own_package` | Feature flag applied to one package | **9.082 s suite** | Same; preserve package-specific flag behavior |
| R3-F1.4 | JUnit `the_stage_dir_override_and_the_ci_environment_shape_the_staged_reports` | Explicit report root and environment | **9.193 s suite** | Same; preserve both output contracts |
| R3-F1.5 | JUnit `repo_ci_profile_writes_the_report_path_staging_expects` | Committed profile/report path agreement | Clean: 0.026 s | Preserve |
| R3-F1.6 | Differential `main-tip-terminal` | Existing terminal-package evidence scenario | **5.041 s suite; 2.734 s isolated**, load not recorded | Within budget or valid loaded-host clearance |
| R3-F1.7 | Differential `main-tip-claudine` | Existing Claudine scenario | Clean: 4.780 s | Preserve comparison |
| R3-F1.8 | Differential `main-tip-workspace` | Existing workspace scenario | Clean: 4.715 s | Preserve comparison |
| R3-F1.9 | Differential `main-tip-models` | Existing model scenario | Clean: 4.711 s | Preserve comparison |
| R3-F1.10 | Differential `merge-146-terminal` | Existing merged terminal scenario | Clean: 2.772 s | Preserve comparison |
| R3-F1.11 | Differential `merge-146-claudine` | Existing merged Claudine scenario | Clean: 2.914 s | Preserve comparison |
| R3-F1.12 | Differential `merge-146-workspace` | Existing merged workspace scenario | Clean: 2.419 s | Preserve comparison |
| R3-F1.13 | Differential `merge-146-models` | Existing merged model scenario | Clean: 2.630 s | Preserve comparison |
| R3-F1.14 | Differential `main-tip-nightly` | Existing nightly/certification scenario | Clean: 4.921 s | Preserve comparison |
| R3-F1.15 | Differential `main-tip-pruned` | Existing missing-report scenario | Clean: 4.926 s | Preserve durable-report check |
| R3-F1.16 | Differential inventory and whole-run reuse | Scenario completeness and frozen reuse answers | Clean: 0.029/0.024 s | Preserve inventory guard and comparison |
| R3-F1.17 | Archive full-tree scan, allowlist maintenance, declared-tier scan | Existing repository policy scans | Clean after repair: 1.189/1.208/2.326 s | Preserve full-tree semantics and untracked/modified-file coverage |

**Smallest repair:** retain a genuine end-to-end multi-package recipe check,
but avoid paying the whole chain for assertions that can exercise the report
stager directly. If that remaining end-to-end case still exceeds the budget,
remove measured redundant recipe/setup work. For the differential scenario,
first remeasure the containing suite with load recorded; if it remains slow,
reduce repeated fixture/import work while retaining all decision comparisons
and the scenario inventory. Recheck every affected sibling alone and in its
package run. Raising timeouts, changing tiers or dropping assertions does
not resolve this finding. These repairs require no human decision.

## Blocked Findings

None. Both findings have ordinary, reversible repairs within the existing
verification contract.

## Recurrence

R2-F3 is a **partial repair of review-2 R2-F3**. Splitting the bootstrap cases
fixed that original instance; splitting the command group left an uncleared
Windows authorization case. This is a remaining sibling in the release-driver
sweep, not a regression in bootstrap functionality.

R3-F1 contains **siblings outside the earlier release-driver sweep**. The repair
itself discovered them as X2/X3 and did not finish them. Review 2's sweep
covered release-driver groups on macOS; the later Windows runs exposed JUnit
recipe-chain cost and differential-scenario contention. This review enumerates
both complete fixture families and the repaired tree-scan controls so another
cycle need not discover them one test at a time. The requirement has a finite
boundary: current test fixtures and the explicit per-test budget. No new
evidence format or generalized protection layer is recommended.

## Input robustness and verification levels

The default remains a located validation refusal with no credit or publication
for malformed stored proof, plan or capture documents. Deliberate exceptions
remain: older records without supplemental proof keep only their supported
legacy standing; empty proof maps prove nothing extra; empty selections are
explicit; missing companion results leave required work unproved. A failure
does not disappear because passing-proof bytes are missing.

Reviewed the plan's matrix and changed reader paths for `serde(default)`,
`Option`, `filter_map`, `unwrap_or_default` and `.ok()`. Public-result tests
exercise attempt-proof field/command shapes, capture-session fields, inbox
proof maps, versioned wrappers and strict JSON loading. The new staged
companion helper uses the existing strict projection: non-object, empty,
wrong-type or invalid-outcome results are rejected; a missing file explicitly
means no activity. Counts and durations are intentionally projected out of
the public outcome record. Browser probing's unavailable file/list/version
results omit the runtime and cannot earn browser credit. No additional
realistic input-validation defect was found in this pass.

| User-facing requirement | Verification checked | Assessment |
|---|---|---|
| Checkout/input/environment/build/mode/features/selection qualification | L1 public capture, execution, qualification and lifecycle tests | Appropriate for these decisions |
| Native Windows versus archive-only WSL2; archive preservation | L1 environment/mode tests and workflow contracts | Appropriate; actual OS proof remains CI's responsibility |
| Complete companions, commands and generated outputs across producers | L1 preparation tests, real-Git capture control, staged-results-to-qualification tests, shell/workflow wiring tests | Previous functional gaps verified fixed |
| Ordering, explicit retry, report retention, inbox/R2 handoff, source freshness | L1 public fake-store and temporary-Git tests | Appropriate; no live credential required |
| Deferred evidence, gaps, unavailable sources, guard retention and merge independence | L1 advisory/lifecycle tests and workflow/planner contracts | Appropriate; no terminal input or rendering promise added |
| Browser runtime discovery | L1 scripted observer branch controls and execution refusal tests | Appropriate; no browser window needed |
| Test speed | Current macOS suites plus the repair's raw Windows suite/isolated logs | R2-F3 and R3-F1 remain |

Tests added by the repair are compiled by declared targets: evidence-client's
`tests/l1/main.rs` declares the modules; CLI companion staging is a binary unit
test; test-toolkit's integration targets compile the workflow and JUnit files.
Their names select L1. No L2/L3/browser resource or focus change is needed for
the behavior this feature adds.

## Verification performed

- `evidence-client/just test`: **739 passed, 1 skipped**, 13.732 s test
  execution; no test at five seconds.
- Root `just test test-toolkit`: **616 passed, 4 skipped**, 23.485 s test
  execution; no test at five seconds.
- `just _test repo-deps --lib ci_push`: **385 passed, 30 skipped**, 3.663 s
  test execution; no test at five seconds.
- Python preparation/companion/seed checks:
  `scripts.ci.test_ci_local.HookCompanionPreparationTests`,
  `scripts.ci.test_affected_scope.CompanionRunnerTests`, and
  `scripts.ci.test_seed`: **50 passed**, 6.506 s total.
- Python `scripts.ci.test_cross_check`, `scripts.ci.test_resolved_plan` and
  `scripts.ci.test_evidence_client`: **249 passed**, 224.906 s total.
- Read the repair's raw Windows logs to verify the reported speed results and
  sibling controls. No remote run, production workflow, commit, push or
  formatter was invoked by this review.

## Implementation record corrections

Corrected `log.md`'s R2-F3 disposition and four-fixed completion count to
distinguish the repaired bootstrap from the uncleared Windows command case.
Its final Windows summaries now distinguish assertion passes from a clean
test gate. A dated note records the exact suite/isolated timings and raw logs
used to verify the correction. Historical phase results were left historical;
no additional false current-behavior claim requiring a correction to
`implementation-log.md` was established.
