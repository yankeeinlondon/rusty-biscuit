---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: 2026-11-21T22:53:08-08:00
spec: 2026-11-06-any-host-evidence/spec.md
implemented: false
description: A **feature** review of `2026-11-06-any-host-evidence/spec.md`
feature: 2026-11-06-any-host-evidence/review-4.md
previous: 2026-11-06-any-host-evidence/review-3.md
---

# Review 4

The feature is **production ready under this review's readiness rules**. Both
findings left open by review 3 are verified fixed, including the additional
instances in the repair ledger. No new findings or author decisions remain.

This assessment covers the implementation and its verification. Publication of
the client, activation of its verified pin, protected ingestion, and deployment
remain the operator and merge steps specified separately. No new cross-OS run
was required to reach this conclusion: the existing Windows run logs were
checked directly to verify the previously failing measurements.

The earlier reviews contain no human rulings. The spec's existing decisions
and previously accepted implementation departures remain unchanged, including
plan generation 9, the isolated-hook handoff for standalone execution, explicit
smoke status for hand-fed plans, and exact-head dependent-compilation proof for
release readiness.

## Previous Finding Verification

The two open findings were checked against the implementation, their individual
test results, and the repair ledger's complete child lists. Earlier closed
findings are included for continuity; the current suites rerun their regression
controls. No completion flag was used as verification evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Proofless test passes bypass the new qualification requirements | R1-F1.1–R1-F1.10: observations, receipts, missing listings, consumer projections and substitution | **verified fixed** | The evidence-client resolver still requires execution proof for version-9 passes. Current execution, capture, inbox and lifecycle tests pass, including proofless receipt, missing-listing and L1-substitution refusals. | None. |
| R1-F2 — Execution facts are invented, omitted, or not compared | R1-F2.1–R1-F2.14: producer observations, compiler/build/tool/browser comparisons and consumers | **verified fixed** | Shared observation and execution qualification remain wired into producers. Current observe, execution, command, hosted and hook tests pass; changed compiler, platform, build settings and required tools remain refused. | None. |
| R1-F3 — Local producers omit required reusable activities | R1-F3.1–R1-F3.13: standalone, hook, remote/seed, preparation, commands, companions and outputs | **verified fixed** | Current capture/producer and hook tests pass. Planned companion execution and staging remain present; missing work still prevents reuse. Dependency preparation is covered by the existing companion tests. Seed retains its explicit L1-only limit. | None. |
| R1-F4 — Activation restrictions are not honored across callers | R1-F4.1–R1-F4.13: launchers, workflows, local/remote callers, ingestion and release | **verified fixed** | Current activation, hosted, producer and workflow tests pass. Withheld writes still propagate to the ingestion refusal marker; the recipe performance changes do not alter activation. | None. |
| R1-F5 — A remote retry produces a collection with a missing predecessor | R1-F5.1–R1-F5.10: predecessor selection, original context, retained bytes, ordering and diagnostics | **verified fixed** | Capture retry-chain tests pass, including cross-run predecessor retention, missing/altered context refusal and an unlinked control. The hook's deliberate no-retry policy is unchanged. | None. |
| R1-F6 — A failed inbox push prevents retry of the saved submission | R1-F6.1–R1-F6.6: durable replay, rejected/uncertain pushes, idempotence and closed lifetime | **verified fixed** | Current inbox transport and replay tests pass. Saved submissions still distinguish never-created, uncertain and observed-created lifetimes. | None. |
| R1-F7 — Producer and source-ref restrictions still exclude eligible host evidence | R1-F7.1–R1-F7.9: source/scope selection, main reachability, merged-PR promotion and retries | **verified fixed** | Current recording, producer, inbox and promotion controls pass. Eligibility still follows verified source context and reachability rather than a producer-name privilege. | None. |
| R2-F1 — Hosted captures reject their companion dependency directories | R2-F1.1–R2-F1.8: hosted/native/archive outputs, hook/remote paths and Python bytecode | **verified fixed** | Current workflow output-list contracts and real-Git capture controls pass. An undeclared nested dependency directory remains refused, and its exact declared path is accepted. | None. |
| R2-F2 — Browser observation misses the supported Playwright cache | R2-F2.1–R2-F2.5: cache-only discovery, override, precedence, harness agreement and callers | **verified fixed** | Current observe and execution tests pass, including cache-only Chromium, explicit override and absent/incompatible runtime refusals. | None. |
| R2-F3 — Release-command verification retains an uncleared Windows speed failure | R2-F3.1–R2-F3.9, including both authorization-case successors | **verified fixed** | All release-driver cases and their inventory guard run in the current test-toolkit suite. The final Windows log records authorization at 4.150 s and its new later-head successor at 1.580 s; every required group is below five seconds. Detailed checks follow. | None. The former partial repair is now complete. |
| R3-F1 — Windows JUnit staging and differential tests exceed the Level 1 budget | R3-F1.1–R3-F1.19, including production bundle readers and shared recipes added by the repair sweep | **verified fixed** | Assertions and test placement inspected; current evidence-client, test-toolkit and repo-deps suites pass without slow tests. Direct Windows logs confirm the repaired timings, including isolated JUnit measurements. Detailed checks follow. | None. No newly found sibling remains open. |

### Release-driver instances

The Windows measurements below come from `/tmp/xc-win-tt-r3f.log`, checked
against the actual test output. The current local results are in
`/tmp/any-host-review4-toolkit.log`. Each row was checked; grouping multiple
successors in a row follows the existing finding ledger.

| Instance | Required sites and retained behavior | Verification |
|---|---|---|
| R2-F3.1 | Three bootstrap successors and inventory guard | Windows 2.519–2.969 s; current local successors 0.651–0.837 s. |
| R2-F3.2 | Command output/error, refusal, authorization and later-head no-op successors | Windows 1.951, 2.488, 4.150 and 1.580 s. Current local authorization 1.140 s; later-head case 0.488 s. Both have declared tests and the case-count guard includes all four command cases. |
| R2-F3.3 | Missing release, partial recovery and failing-status successors | Windows 3.052, 4.349 and 2.661 s; current local cases all pass below five seconds. |
| R2-F3.4 | Fresh clone, recorded writes and idempotent rerun | Windows 2.592, 3.875 and 1.408 s; local cases pass. The faster fixture recorder still observes clone head, origin and local tags. |
| R2-F3.5 | Inconsistent state, absent authorization, disagreement and ancestry refusal | Windows 2.689, 1.410, 1.375 and 2.551 s; local cases pass. Shared refusal setup precedes every row's no-write assertions. |
| R2-F3.6 | Credential-free dry run | Windows 2.379 s; local 0.683 s. |
| R2-F3.7 | Remote peeled-tag lookup | Windows 3.310 s; local 0.708 s. Shared origin is read-only across its cases. |
| R2-F3.8 | Head-based revision selection | Windows 2.743 s; local 0.757 s. |
| R2-F3.9 | Selection, drafts, validation, configuration, forge and case inventory | Every Windows case below five seconds; all current local cases pass. Inventory test still compares the driver cases with the complete Rust case lists. |

### JUnit, differential and production instances

Windows suite values come from `/tmp/xc-win-tt-r3f.log` and
`/tmp/xc-win-ec-r3.log`; isolated values come from
`/tmp/xc-win-tt-r3-alone3.log`. The other two final test-toolkit runs,
`/tmp/xc-win-tt-r3d.log` and `/tmp/xc-win-tt-r3e.log`, also contain no test
at or above five seconds. These are existing execution records, not new
reviewer runs.

| Instance | Required site | Verification |
|---|---|---|
| R3-F1.1 | Two-package successful staging | One real nextest/build chain remains. Windows 3.968 s isolated and 4.983 s in the final suite; current local 2.206 s. Both package reports, manifest identities and absent environment are asserted. |
| R3-F1.2 | First-package failure preserves later execution and reports | Scripted nextest drives the real recipe chain, returning 100 for the first package. Windows 2.511 s isolated / 3.768 s suite; current local 1.251 s. Both reports and the failing overall exit are asserted. |
| R3-F1.3 | Per-package flags | Assertions moved into R3-F1.1: the real alpha report contains its feature-only test and beta's does not. This retains the behavioral check while removing a duplicate build chain. |
| R3-F1.4 | Stage directory, environment and metadata-derived paths | Direct staging tests retain copy, ordering, directory and environment assertions. Windows 0.876 s for overrides and 1.559 s for metadata derivation; current local 0.237 / 0.256 s. |
| R3-F1.5 | Committed nextest profile/report path | Existing contract passes: Windows 0.019 s; local 0.011 s. |
| R3-F1.6 | Differential main-tip terminal | Windows 4.350 s; current local 1.169 s. Decision comparison retained. |
| R3-F1.7 | Differential main-tip Claudine | Windows 3.821 s; local 1.182 s. |
| R3-F1.8 | Differential main-tip workspace | Windows 3.884 s; local 1.068 s. |
| R3-F1.9 | Differential main-tip models | Windows 3.696 s; local 0.998 s. |
| R3-F1.10 | Differential merge-146 terminal | Windows 2.362 s; local 2.246 s. |
| R3-F1.11 | Differential merge-146 Claudine | Windows 2.674 s; local 0.650 s. |
| R3-F1.12 | Differential merge-146 workspace | Windows 2.259 s; local 1.902 s. |
| R3-F1.13 | Differential merge-146 models | Windows 2.358 s; local 0.569 s. |
| R3-F1.14 | Differential main-tip nightly/certification | Windows 3.786 s; local 0.921 s. |
| R3-F1.15 | Differential pruned reports | Windows 3.639 s; local 0.980 s. Durable-blob comparison retained. |
| R3-F1.16 | Differential inventory and whole-run reuse | Both pass in both logs; current local 0.018 s each. Scenario inventory still checks the frozen source list. |
| R3-F1.17 | Archive full-tree scan, allowlist and declared-tier scan | All below five seconds in the Windows suite; local 0.646, 0.634 and 0.890 s. |
| R3-F1.18 | Pending-bundle loading in import execution, import listing and inspection | Each uses the combined bundle/acknowledgment read. Member reads still verify bytes and digest; record validation still checks repository, scope, cell, inputs, original collection and attachment membership. Current pending, migration, inspection and differential controls pass. |
| R3-F1.19 | Shared test recipe and nested Windows shell discovery | JUnit, archive and hook tests pass through the shared recipes. The moved report reset remains before execution; slow-test recording keeps the same no-op conditions; commit lookup remains enabled for requested timing records. Nested shell discovery reuses its inherited selected bash directory. |

The JUnit success test's Windows margin is small: the three final suite
measurements are 4.944, 4.994 and 4.983 s. This is an observed limitation,
not an outstanding threshold violation. The earlier over-budget runs were
followed by actual recipe/fixture changes and qualifying reruns; this review
does not clear them merely on the basis of an isolated pass.

## Spec coverage and verification levels

The feature changes evidence recording and scheduling decisions, rather than
terminal input or rendering behavior. L1 public-API and hermetic subprocess
tests are the appropriate verification level for these requirements. Nothing
reviewed introduces a modifier-key, rendering, browser-interaction or focus
promise that needs a new L2/L3 check. Backend completion remains a condition
the verifier checks in the submitted evidence.

| Requirement | Implementation and verification checked | Level and result |
|---|---|---|
| Equivalent work qualifies independently of producer; dirty/shared or changed inputs do not qualify | Capture, hosted/rig/local producer controls, execution mismatch decisions and lifecycle tests | L1; pass |
| Architecture, build configuration, features, tools, browser and selected coverage must match | Shared observation and execution qualification, including native Windows and archive-only WSL2 controls | L1; pass. Actual platform execution remains CI's responsibility. |
| Reports and supplemental proof remain digest-bound and retrievable | Capture copying, pending integrity, unavailable-attachment, inbox, retention and lifecycle tests | L1; pass |
| Failures survive missing proof; retries obey ancestry/original context; combined sources remain fresh | Execution ordering, retry capture, inbox handoff/deduplication, conflicting-proof and source-change tests | L1; pass |
| Lint/check reuse needs command proof; incomplete companions cannot qualify | Command qualification and capture-to-decision controls, plus companion preparation and producer wiring | L1; pass |
| Reuse preserves dependent compilation, archive scans and selected fresh-output guards | Planner, guard-owner and workflow contracts, including empty guard selection and all-reused test cells | L1; pass |
| Deferred PR evidence reports outcomes and availability without changing the merge gate | Advisory public reader, rollup and workflow contracts; approved gaps remain distinct | L1; pass |
| Old readers/data remain safe during staged activation | Plan/record generation, activation refusal, lifecycle rollback and workflow contracts | L1; pass |

The changed tests are compiled and selected: evidence-client declares its
consolidated `l1` target and includes `differential` in `tests/l1/main.rs`;
test-toolkit's automatic integration targets compile its JUnit and workflow
tests. The new later-head test is in the release-driver inventory. Their
actual presence in the current L1 output confirms selection as well as
compilation.

## Input robustness

The default for malformed stored proof, plan, capture-session and advisory
documents remains a located validation error, with no passing credit or
publication. Exceptions remain explicit: older generations retain only their
supported legacy standing; an empty supplemental-proof map establishes no
additional facts; empty selections are explicit; a missing companion-result
file supplies no completed companion activity. Missing proof does not erase
a relevant failure.

Checked the shared validators and their public-result controls for absent,
null, wrong-type, invalid collection members and empty values. The attempt
proof tests cover both test and command selections; strict JSON controls reject
duplicate keys and trailing documents. Capture-session, advisory and pending
state controls exercise their respective loaders. The pending-load repair
changes read reuse, not document syntax or validator policy.

The bounded search for `serde(default)`, `Option`, `filter_map`,
`unwrap_or_default` and `.ok()` in the qualification and recording paths
found no new realistic case where invalid proof becomes a permissive default.
The collection projections inspected here follow validated documents;
unavailable tool/browser discovery omits proof and cannot earn credit. No
additional input-robustness finding is warranted.

## Unblocked Findings

None.

## Blocked Findings

None. No human decision is required.

## Recurrence

No open recurrence. R2-F3's remaining release-command instance and R3-F1's
JUnit/differential siblings are fully repaired. The two additional production
sites listed by the repair sweep are also verified above; neither exposes a
remaining defect.

## Verification performed

| Current reviewer run | Result | Slow-test result |
|---|---|---|
| Root `just test test-toolkit` | 617 passed, 4 skipped | None at or above 5 s |
| `just test` in `evidence-client/` | 739 passed, 1 skipped | None at or above 5 s |
| Root `just test repo-deps` | 1,116 passed, 1 skipped | None at or above 5 s |

Full outputs are `/tmp/any-host-review4-toolkit.log`,
`/tmp/any-host-review4-evidence.log` and
`/tmp/any-host-review4-repodeps.log`. The skips are reported separately and
are not counted as executed passes. No live publication, deployment, commit,
formatting pass or terminal-window test was performed.

The implementation records' final repair claims agree with the inspected code
and direct test logs. No additional factual correction to those records was
needed.
