---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F4 (high): Advertised request bounds lack the required Free CPU verification'
  - 'R3-F1 (low): Canonicalizer comment claims a CPU budget the deployed sample disproves'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-12T17:28:36-08:00'
spec: 2026-10-26-next-gen-pipeline/spec.md
implemented: false
description: 'A **feature** review of `2026-10-26-next-gen-pipeline/spec.md`'
feature: 2026-10-26-next-gen-pipeline/review-3.md
previous: 2026-10-26-next-gen-pipeline/review-2.md
next: 2026-10-26-next-gen-pipeline/review-4.md
log: '/Volumes/coding/rusty-biscuit/features/2026-10-26-next-gen-pipeline/log.md'
implemented_by: claude/opus
---

# Review 3

The feature is **not production ready**. The Free-plan checker now deploys,
and the new precondition test meets the runtime budget. The remaining finding,
R1-F4, is partially repaired: deployed measurements now demonstrate failures
at the advertised bounds, but neither the service nor its bounds were repaired.
Read-page feasibility remains unmeasured. R3-F1 is a new low-priority finding
about an inaccurate CPU-budget claim in a source comment.

I read the specification, D1 design, implementation plan, both earlier reviews,
and the repair's Finding Ledger before checking the implementation. Neither
earlier review contains a `## Human rulings` section. The repair's addition to
review-2.md's `human_review_items` is a proposed decision, not an author ruling.
The Free-tier requirement and atomic collection contract remain in force.

## Previous Finding Verification

The required instances below include the repair ledger's additional children.
Completion claims were checked against source, tests, and the stored deployed
report rather than accepted from the ledger.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1: Snapshot readers can silently cross a pruning boundary | R1-F1.1–R1-F1.8: history, both feeds, export, snapshot capture, audit, and continuation races | verified fixed | Rechecked `confirmSnapshot`, its three list-reader call sites, the sequence-bounded location tombstone join, export's missing-member query, and append-only audit triggers. All 17 snapshot-race tests pass in this review's full service run. | Nothing. No new sibling demonstrated. |
| R1-F2: Parity verification fails when Python changes diagnostic wording | R1-F2.1–R1-F2.4: JSON/UTF-8 decoding, other loader cases, remaining adapter/validator/canonical cases | verified fixed | Rechecked category/exception normalization and preservation of application-owned diagnostics in `capture-parity.ts`. Fresh full run passes all contract-parity and fixture tests, including the spawned `capture-parity --check` against the current Python contract. | Nothing. |
| R1-F3: Four L1 tests exceed the runtime budget | R1-F3.1–R1-F3.5: split worktree cases and guard, both archive scans, initialization, split planner shapes | verified fixed | Inspected the split cases/guard and scan prefilter; fresh `just test test-toolkit` runs 550 tests successfully, four skipped, none at or above 5 s. All original required sites remain selected. | Nothing at the original sites. |
| R1-F4: Advertised request bounds lack the required Free CPU verification | R1-F4.1–R1-F4.6: original D1 evidence, ingestion, both upload kinds, local correctness, reads/authentication/daily job, bound consumers | partially fixed | The stored deployed report now records native settings, a stopped calibration burn, failed maximum ingestion/transfers, and a failed daily-job probe. Source still advertises the original bounds; all four read ladders are empty. Child-by-child results follow. | Optimize/bound the actual work, finish the samples, and synchronize advertised limits with a supported result. This is unblocked work. |
| R2-F1: Free CPU checker cannot deploy on the required Free plan | R2-F1.1–R2-F1.6: probe deployment, settings/verdict, instructions, tests, calibration/cleanup, production config | verified fixed | Configuration omits `limits`; the saved deployed report reached handler samples instead of error 100328. The supported native-settings verdict and refusal paths pass the fresh 26-test checker suite. All six children checked below. | Nothing from the unsupported-configuration defect. Passing tooling does not clear R1-F4. |
| R2-F2: New CPU-check precondition test times out above the L1 budget | R2-F2.1–R2-F2.5: new precondition, D1 precondition, deploy wiring, parity capture, remaining service/Rust tests | verified fixed | The entry point checks credentials before dynamically importing the large check module. Missing-credential test: 0.273 s in isolation and 0.287 s in the full package run. All sibling checks pass below 5 s; fresh Rust run has no slow tests. | Nothing. No timeout increase, retry, skip, or tier change was used. |

These are the instance results for the findings open in review 2:

| Instance | Verification evidence and outcome |
|---|---|
| R1-F4.1 | **verified fixed:** the original D1 spike remains binding/rollback evidence only. The actual-handler CPU report is separate. |
| R1-F4.2 | **partially fixed:** 256 observations / 1 MiB down through 8 / 32 KiB were stopped. The 4 / 16 KiB rung passed eight sends, but read seeding at that same bound later failed. No bound was changed and no reliably supported ingestion limit is established. |
| R1-F4.3 | **partially fixed:** report and expected-listing transfers were attempted at 64–1 MiB. Both 1 MiB cases reached finalization and were stopped. Larger transfers generally stopped at part upload; the 32 MiB expected-listing attempt stopped at collection ingestion. Smaller objects were not sampled. |
| R1-F4.4 | **verified fixed:** fresh local correctness run passes 971 tests, all below 5 s; it is not claimed as deployed feasibility proof. |
| R1-F4.5 | **partially fixed:** the scheduled handler probe ran and was stopped. History, collection export, observation changes, and location changes have empty ladders after seed failure; no real host-token read sample completed. OIDC CPU remains explicitly excluded. |
| R1-F4.6 | **unresolved:** `LIMITS`, OpenAPI, API reference/examples, operating instructions, and bound tests still describe the original limits. There is no repaired passing configuration to propagate yet. |
| R2-F1.1 | **verified fixed:** `probeConfig` has no `limits` override; the deployed report contains actual ingestion/upload outcomes, proving deployment progressed past the former unsupported setting. |
| R2-F1.2 | **verified fixed:** `parseCpuSettings` distinguishes native, explicit, and unknown settings. `computeVerdict` accepts native plus stopped calibration when all required samples pass; explicit/unknown settings and unstopped calibration fail. Tests exercise these public results. |
| R2-F1.3 | **verified fixed:** CLI and probe headers, README, recipe text, and operating instructions describe native Free enforcement and occasional flexibility rather than a supported explicit cap or an exact per-request CPU measurement. |
| R2-F1.4 | **verified fixed:** all 26 checker tests pass, including native deployment configuration, settings shapes, calibration repetition, repeated sends, reduction, and refusal. |
| R2-F1.5 | **verified fixed:** unknown enforcement never earns a passing verdict; deployment uses `finally` cleanup for Worker, bucket, and database. The stored report has `failure: null`; the repair records read-only absence checks after cleanup. No remote mutation was repeated in this review. |
| R2-F1.6 | **verified fixed:** production Wrangler configuration does not set `limits.cpu_ms`; the `ratelimits` bindings are unrelated. Other deployment tools do not reintroduce the probe override. |
| R2-F2.1 | **verified fixed:** credential checking precedes `await import("./free-cpu-check.ts")`; the spawned wiring test passes at 0.273 s isolated / 0.287 s in-package. |
| R2-F2.2 | **verified fixed:** D1 missing-credential subprocess test remains and passes at 0.310 s in-package. |
| R2-F2.3 | **verified fixed:** deploy missing-credential wiring remains and passes at 0.327 s in-package. |
| R2-F2.4 | **verified fixed:** full parity capture comparison remains and passes at 0.790 s in-package. |
| R2-F2.5 | **verified fixed:** all 971 service tests pass with the slowest at 0.790 s; all 550 executed Test Toolkit tests pass with none at or above 5 s. |

## Unblocked Findings

### R1-F4 (high): Advertised request bounds lack the required Free CPU verification

**Authority — spec:** the storage-budget ruling says to operate “within
Cloudflare's free tier.” The plan's Phase 1 feasibility checkpoint requires
actual validation at declared maximum bounds to fit the Free CPU budget and
preauthorizes smaller bounds when needed. **Defect class:** advertised work
bounds exceed the demonstrated deployment budget, while other required paths
still lack a completed feasibility sample.

The repair made the checker work on Free, then stopped after measuring failures.
The actual service still advertises 256 observations / 1 MiB ingestion and
64 MiB objects through 1 MiB parts. The saved
[deployed report](./free-cpu-report-2026-11-12.json) records failures for those
bounds. This is now direct failure evidence, beyond the earlier uncertainty
about the execution environment. The report's `fail` verdict is correct. Cloudflare's
[limits reference](https://developers.cloudflare.com/workers/platform/limits/#cpu-time)
documents the Free CPU allowance and flexibility for occasional overruns.

The bounded sweep follows both inputs and the consumers of their limits:

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F4.1 | Original D1 guard/binding spike | Stored transaction and concurrent-conflict checks | Clean evidence of rollback and bindings; not the production validator | Preserve this distinction. |
| R1-F4.2 | `ingestionChecks` → production ingestion/contract validation | Frozen hosted-failure fixture expanded to the advertised count and bytes, then halved | Maximum through 8 observations stopped; 4 observations passed eight sends, then a later seed at that bound stopped | Actual atomic ingestion at a supported declared bound; preserve representative host/hosted ingestion. |
| R1-F4.3 | `finalizationChecks` → upload allocation, part writes, report assembly, expected-listing assembly/validation | Each kind at 64–1 MiB, with 1 MiB parts | No complete transfer passed. Both 1 MiB finalizations stopped; most larger cases failed before finalization. No sub-MiB sample | Bounded transfer and finalization that complete on Free; distinguish failures at setup, part upload, and finalization. |
| R1-F4.4 | Local contract, transfer, refusal, and recovery suites | Unmodified controls and failure cases | Clean: all 971 tests pass below 5 s | Preserve correctness while changing cost or bounds. |
| R1-F4.5 | History, exact export, observation changes, location changes, host-token authentication, and scheduled daily job | Intended maximum read pages/heads with continuations; daily job against staging left by transfers | All four read ladders empty after seed failure; host-token reads unmeasured; daily-job probe stopped | Complete each named read/authentication sample and a passing bounded daily-job sample. OIDC cost must remain labeled unmeasured. |
| R1-F4.6 | Published/implemented limit consumers: `src/contracts/api.ts`, `api/openapi.yaml`, `api/README.md`, examples, `docs/cicd/evidence-store.md`, bound tests | Compare current limits and claims with the saved report | Original limits unchanged | Propagate supported limits consistently; remove claims the actual sample disproves. |

**Recommended repair:** continue within the Free-tier contract before considering
a paid plan or a new ingestion protocol. First remove avoidable repeated work
and measure which production steps consume the budget. In the evidence-store
package, [content identity hashing](../../tools/evidence-store/src/contracts/canonical.ts)
uses pure JavaScript SHA-256 despite the existing `nodejs_compat` deployment;
a native implementation preserving the same bytes and identities is a concrete
internal optimization to evaluate. It requires no public identity or wire-format
change. Preserve the Python parity checks.

For transfers, extend the small-object sample below the arbitrary 1 MiB ladder
floor, and optimize the existing [upload handlers](../../tools/evidence-store/src/uploads.ts)
before inferring that a new upload protocol is necessary. The current protocol
already allows a shorter final part; smaller objects can be sampled without a
new protocol. Keep setup failures distinct from part and finalization results.
For the [daily job](../../tools/evidence-store/src/daily.ts), bound work per run
and retain progress when needed; cleanup currently lists all staging pages into
memory before deleting anything. The operating instructions already recommend
smaller internal batches when this job fails. This is internal implementation
work within the existing retention and cleanup promises.

After those changes, finish the same short deployed check and update limits,
examples, tests, and claims together. Seed the read sample through a supported
path; a failed seed must remain a failed check, not an empty successful ladder.
Do not split an atomically submitted collection, weaken identity validation,
delete protected evidence, or buy a paid plan to make the check pass.

This recommendation does not promise that optimization alone will fit every
original maximum. It supplies the next authorized repair, with reductions as
already permitted. If that work later demonstrates an unavoidable public
contract or scope change, describe that concrete choice then. The current
measurements do not establish such a prerequisite.

### R3-F1 (low): Canonicalizer comment claims a CPU budget the deployed sample disproves

**Authority — defect:** the evidence-store package's
[`quote` fast-path comment](../../tools/evidence-store/src/contracts/canonical.ts:73)
says that skipping the per-character loop keeps a 1 MiB collection inside the
Worker CPU budget. The actual 256-observation / 1 MiB production-handler
sample was stopped by the platform. This is an inaccurate performance claim
for the ordinary configured maximum, not a hypothetical malicious input.

Remove the budget guarantee while retaining the useful explanation that most
evidence strings need no escaping. The fast path may be useful without proving
that the complete request fits. No behavior change or new test is needed.
This is a newly found sibling of R1-F4's unsupported CPU-budget claims, not a
regression in the checker repair. A bounded search across service source, CLI,
spikes, API material, README, and operating instructions found this one
unconditional fit claim; the operating instructions describe a conditional
checker verdict and its sampling limits accurately.

## Blocked Findings

None. R1-F4 remains ordinary unfinished implementation work. A paid upgrade
would require an operator decision, but trying internal optimizations, smaller
samples, and bounded job work does not. The spec's instruction to return an
unsupported atomic D1 design to Open Questions is inapplicable: the atomic
D1 rollback experiment passed. There is no pending author ruling to collect.

## Recurrence

R1-F4 is the **unchanged unresolved class** from review-1.md and review-2.md:
actual advertised bounds still lack successful Free-budget verification.
The checker repair supplies new failure evidence; it does not repair the
service. This is a partial repair of the existing finding, not a newly found
sibling or a regression introduced by the repair. The sweep above retains
all ledger children, the four separate read projections, authentication,
the scheduled job, and the downstream limit consumers. R3-F1 is the source-comment
sibling the earlier budget-claim sweep missed: that sweep should also have
checked the canonicalizer's fast-path explanation. The current search includes
source comments as well as the checker and operating documentation.

R2-F1 and R2-F2 are closed. No new unsupported-configuration or slow-test
sibling was demonstrated. Keep this feasibility work bounded to a short
sample; repeated checker machinery is not a substitute for fixing the
measured production work.

## Spec coverage and verification levels

This is an HTTP service, with no terminal input, badge, scrolling, or browser
interaction requirement. Level 1 and deployed real-service verification are
the relevant levels; no Level 2 or Level 3 requirement is missing.

| Requirement | Verification reviewed | Assessment |
|---|---|---|
| Canonical identities, v2 adaptation, collection context, retry graphs | Level 1 frozen Python parity and adapter/public-ingestion tests; fresh capture comparison | Passing. Compatibility departures remain documented and tested; no new tightening found. |
| Idempotence, conflicts, atomic rollback | Level 1 Worker/D1 tests, plus stored deployed D1 concurrent-conflict evidence | Passing correctness evidence; deployed CPU feasibility remains R1-F4. |
| Cross-repository refusal, OIDC trust, role separation, revocation, expiry | Level 1 authentication and public-route tests; stored deployed acceptance report | Passing correctness evidence. The deployed expiry skip is complemented by movable-clock tests; no need to wait a day. |
| Interrupted upload, integrity checks, missing proof, finalization retry, withdrawal | Level 1 transfer/acceptance tests; stored real host/hosted transfers and digest checks | Correctness passes; advertised maximum feasibility remains R1-F4. |
| Finite snapshots, failures retained in history, replayable change pages | Level 1 public routes and deterministic prune/expiry interleavings | Passing, including all 17 snapshot-race tests. |
| Sanctioned retention, grace period, pins, protected failures, recovery after partial deletion | Level 1 certificate and job-state tests with injected boundary failures | Passing. Production verifier remains deliberately outside this feature. |
| Isolated backup/restore, retrieval, old-cursor refusal | Level 1 recovery tests and stored isolated restore/digest-check report | Passing for the demonstrated host collections. The later hosted demonstration is not falsely claimed as part of that earlier backup. |
| Reproducible deployment, explicit host/hosted ingestion, operating instructions | Source/configuration review, CLI loader/network wiring tests, stored deployment/demonstration records | Present; no automatic producer or authoritative-reader switch added. |
| Free-tier feasibility at advertised bounds | Stored actual-handler deployed report; fresh checker logic tests | Failing/incomplete under R1-F4. Cross-OS proof is left to CI and does not affect readiness. |

## Input robustness

Default outcome for invalid service/configuration/request shapes is a located
refusal before the operation publishes data. Defined exceptions remain:
optional request fields may be absent, explicit null is refused; empty
allowlists deny all; empty v3 collections are accepted without advancing the
revision; legacy evidence fields retain the executable Python contract rather
than receiving stricter invented rules.

Reviewed the shared strict JSON loader, request field validators, service
configuration, and CLI resume/grant/manifest loaders, together with their
public-result tests. The full run includes positive controls, field-shape
cases, duplicate keys, trailing content, invalid UTF-8/BOM, and CLI wiring
refusals. Shared string/integer/collection validators own their matrices;
per-field controls and refusals verify wiring. The contract inventory and
frozen parity cases cover legacy distinctions rather than silently converting
invalid collection members to an empty list.

The changed CPU-settings parser reads a remote API response, not a new file
format. Its tests cover a successful response with absent/empty limits,
explicit numeric settings, null/string settings, malformed response objects,
and unsuccessful responses. Unknown settings fail the public verdict. The
fallback to null on response-decoding failure leads to `unknown`, not a
successful native budget. No new file-loader matrix is required for moving
this code between CLI modules.

Searched the feature's readers for permissive-default patterns, including
`unwrap_or_default`, `.ok()`, string-filtering, and serde defaults; none of
those Rust patterns occurs in this TypeScript implementation. Reviewed the
actual `JSON.parse`, null fallback, and collection-filter sites in the changed
checker as well. No additional realistic-input defect was demonstrated.

## Verification and implementation-record corrections

- `just test` in `tools/evidence-store` could not start: the host's `pnpm`
  launcher points to a missing `pnpm.cjs`. Used the installed runner directly:
  `node node_modules/vitest/vitest.mjs run --reporter=json --outputFile=/tmp/next-gen-review3-vitest.json`.
  **971 passed, none failed or skipped; slowest individual test 0.790 s.**
- Direct installed TypeScript check:
  `node node_modules/typescript/bin/tsc --noEmit -p tsconfig.json`: passed.
- Isolated checker suite through the installed Vitest runner: **26 passed**;
  missing-credential subprocess test **0.273 s**, versus **0.287 s** in the
  full package run. Report: `/tmp/next-gen-review3-isolated.json`.
- `just test test-toolkit`: **550 passed, four skipped**, none at or above
  **5.0 s**; nextest execution 22.885 s, complete recipe about 27 s.
- Reused the saved deployed CPU, D1, ingestion, and restore evidence; no new
  remote deployment, ingestion, paid-plan change, or terminal window was needed.

Corrected false behavioral statements in `log.md` in place and added a dated
note: no **sampled** upload size passed, not proof that no smaller size can
fit; the 32 MiB expected-listing attempt failed at ingestion, not a part PUT;
and the read ladders were never measured after seed failure. Both 1 MiB
finalizations did run and were stopped. The original raw report is unchanged.
The repair's historical blocked disposition remains identifiable as its
assessment; this review explains why it does not establish a human gate.
These record corrections are not additional findings or human-review items.
