---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F4 (high): Advertised request bounds lack the required Free CPU verification'
  - 'R2-F1 (high): Free CPU checker cannot deploy on the required Free plan'
  - 'R2-F2 (high): New CPU-check precondition test times out above the L1 budget'
human_review: true
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-12T17:00:53-08:00'
spec: 2026-10-26-next-gen-pipeline/spec.md
implemented: false
description: 'A **feature** review of `2026-10-26-next-gen-pipeline/spec.md`'
feature: 2026-10-26-next-gen-pipeline/review-2.md
previous: 2026-10-26-next-gen-pipeline/review-1.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-next-gen-pipeline/log.md
implemented_by: claude/opus
human_review_items:
  - 'R1-F4: on Free, uploads (even one 1 MiB part) and the daily job exceed 10 ms CPU and ingestion fits only 4 obs; choose a redesign to fit, an explicit Workers Paid move, or a scope change'
next: 2026-10-26-next-gen-pipeline/review-3.md
---

# Review 2

The feature is **not production ready**. Three previous findings are verified
fixed. The required Free CPU check remains incomplete, and this review found
two defects in its new tooling/tests. None requires an author decision.

The review checked the specification, its proposed D1 model, the implementation
plan, the previous review, and the repair's Finding Ledger before assessing
the changes. There are no human rulings in the previous review to reconcile.
The specification's free-tier and retention decisions remain in force.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1: Snapshot readers can silently cross a pruning boundary | R1-F1.1–R1-F1.7 from the review, plus continuation coverage R1-F1.8 in the repair ledger | verified fixed | Checked each site below; all 17 public-route race tests pass. The readers recheck validity after materializing rows and before deriving page completion. | Nothing from the original finding. |
| R1-F2: Parity verification fails when Python changes diagnostic wording | R1-F2.1–R1-F2.4, including the ledger's validator-crash and adapter OS-error siblings | verified fixed | Fresh `capture-parity --check` under Python 3.15.2: all 297 generated files match. The 270 contract-parity tests and eight fixture tests pass; code inspection confirms application-owned errors and canonical identities remain checked. | Nothing. |
| R1-F3: Four L1 tests exceed the runtime budget | R1-F3.1–R1-F3.5, including every split worktree-base and planner case | verified fixed | `just test test-toolkit`: 550 passed, four skipped, none at or above 5 s. All 16 selected tests also pass serially below 5 s. Exact timings and coverage preservation are below. | Nothing at the original sites. R2-F2 concerns a newly added test in a different package. |
| R1-F4: Advertised request bounds lack the required Free CPU verification | R1-F4.1–R1-F4.4, plus R1-F4.5 in the repair ledger | newly unblocked | The repair stopped on missing credentials. This session's root environment has an active token (`GET /user/tokens/verify`: 200, active). The actual deployed attempt reached Cloudflare and failed on unsupported Free-plan configuration, not authentication. | No maximum ingestion or finalization sample exists. Repair R2-F1, run the bounded check, and apply any required limit reduction. |

Every child in the repair ledger was checked; these are the instance-level results:

| Instance | Verification evidence and outcome |
|---|---|
| R1-F1.1 | **verified fixed:** first, pinned, continuation, and mid-prune history pages refuse with `snapshot_pruned`; the control returns the three expected observations. |
| R1-F1.2 | **verified fixed:** observation-feed prune plus expiry refuses; expiry without a new epoch change gives `cursor_expired` at `/after_sequence`. |
| R1-F1.3 | **verified fixed:** location-feed prune, prune plus expiry, continuation, and mid-prune cases refuse. The tombstone join now includes `q.seq <= ?3`, preventing future deletion events from entering an older snapshot. |
| R1-F1.4 | **verified fixed:** exact-export control returns its member; pruning after the bounds read produces 410 `collection_pruned`. The manifest/member queries preserve missing-member detection. |
| R1-F1.5 | **verified fixed:** prune without expiry now explicitly refuses an observation-feed page when its epoch changes. This satisfies the original recommendation to return consistent data or refuse; retained event rows alone no longer allow an old-epoch success. |
| R1-F1.6 | **verified fixed:** snapshot capture still reads every repository counter in one `readRepository` SELECT and promises no subsequent row projection. |
| R1-F1.7 | **verified fixed:** audit pagination remains sequence-bounded over append-only audit rows; the migration's no-update/no-delete triggers exclude retention deletion. |
| R1-F1.8 | **verified fixed:** all three paginated readers have continuation-race tests asserting refusal at `/cursor`. |
| R1-F2.1 | **verified fixed:** Python JSON decoding failures use an input-derived category and exception class; no interpreter sentence or offset is compared. The trailing-comma case matches under 3.15.2. |
| R1-F2.2 | **verified fixed:** UTF-8 decoding failures record `invalid-utf8` and `UnicodeDecodeError`, without the interpreter's message. All frozen decode cases match. |
| R1-F2.3 | **verified fixed:** the remaining loader fixtures retain acceptance/rejection, category, and canonical-byte checks. Project-owned duplicate-key/nonfinite diagnostics remain exact; unknown project `ValueError`s fail capture. |
| R1-F2.4 | **verified fixed:** all remaining collection, adapter, validator, and canonical fixtures match. Validator crashes retain the exception class; missing-report adapter errors retain the project sentence and OS exception class. Identity comparisons were not weakened. |
| R1-F3.1 | **verified fixed:** all nine worktree-base cases remain, each selected as L1, with a table-to-test inventory guard. Package timings: 1.017–1.382 s per case, guard 0.011 s. Serial timings: 0.748–1.206 s, guard 0.010 s. |
| R1-F3.2 | **verified fixed:** archive-path scan 1.194 s in the package, 0.663 s serially. The source prefilter only skips files lacking every literal the tokenizer could recognize; raw-string regression coverage remains. |
| R1-F3.3 | **verified fixed:** live-allowlist scan 1.194 s in the package, 0.585 s serially. It still checks the real checkout and live sites. |
| R1-F3.4 | **verified fixed:** initialization idempotency 4.870 s in the package, 4.123 s serially. Both initialization runs remain; `config-source` removes the redundant report/probe work at setup step 3. |
| R1-F3.5 | **verified fixed:** all three planner shapes remain in declared tests. Package timings: changed 0.273 s, full tree 0.299 s, unselected 3.205 s; serially 0.217/0.253/2.727 s. Reusing regex matches does not change scanner decisions. |
| R1-F4.1 | **verified fixed** for its original clean scope: the stored D1 experiment proves binding/transaction behavior, not the real validator's CPU cost. |
| R1-F4.2 | **newly unblocked:** credentials work, but deployment failed before the 256-observation / 1 MiB request could run. No CPU clearance. |
| R1-F4.3 | **newly unblocked:** deployment failed before report or proof finalization at 64 MiB could run. No CPU or maximum-proof memory clearance. |
| R1-F4.4 | **verified fixed** for its original clean scope: local correctness suites pass on the second complete run; they do not establish a deployed CPU budget. R2-F2 separately records the first run's timeout. |
| R1-F4.5 | **newly unblocked:** the added read-page, host-authentication, and daily-job sample paths exist, but none ran remotely. OIDC CPU remains explicitly excluded rather than claimed as measured. |

The repaired snapshot code and tests are in the evidence-store package's
[read handlers](../../tools/evidence-store/src/reads.ts),
[database reads](../../tools/evidence-store/src/db/reads.ts), and
[race tests](../../tools/evidence-store/tests/service/snapshot-races.test.ts).
The additional observation-by-ID race also passes: reading locations followed
by the final observation lookup returns 404 when pruning removes the record.
No remaining defect of the original snapshot class was demonstrated.

## Unblocked Findings

### R1-F4 (high): Advertised request bounds lack the required Free CPU verification

**Authority — spec:** the storage-budget ruling requires operation “within
Cloudflare's free tier.” The plan's Phase 1 feasibility checkpoint requires
the real validator at declared maximum bounds to complete within the Free
budget, with a bounded reduction if it cannot. **Defect class:** the required
deployment-budget evidence is still absent; local proxies and a D1 experiment
using another canonicalizer cannot supply it.

The credential prerequisite has changed. A token was present and verified
active from the repository root. The reviewer then ran the shipped
`cli/prove-free-cpu.ts` command with the installed `tsx` runner, saving its
report to `/tmp/next-gen-review2-free-cpu.json`. It exited 1 before sampling:
Cloudflare rejected deployment with error 100328 because explicit CPU-limit
configuration is unsupported on Free. R2-F1 describes that new defect.

| Instance | Site | Shape/check | Observed result | Expected result |
|---|---|---|---|---|
| R1-F4.1 | Original deployed D1 spike | Stored concurrent rollback/binding demonstration | Clean D1 evidence; different CPU proxy | Retain as D1 evidence only. |
| R1-F4.2 | Actual ingestion | Advertised 256 observations / 1 MiB | No request ran in this review; earlier real ingestion did not establish its execution budget | One short sample of the actual handler under a known Free-compatible budget; reduce bounds if required. |
| R1-F4.3 | Report and proof finalization | Advertised 64 MiB, through 1 MiB parts | No request ran; local timing/memory concerns remain proxies | Sample the flagged finalization paths under that budget and lower bounds if needed. |
| R1-F4.4 | Local Worker correctness | Unmodified API fixtures and refusal cases | Clean correctness evidence in the second 969-test run | Preserve it; distinguish it from deployed feasibility evidence. |
| R1-F4.5 | Added sibling sample paths | History/export/both change feeds, maximum reachable heads, real host-token reads, scheduled cleanup | Tooling exists; all remote samples remain empty after deployment failure | Close the already-recorded sample inventory without claiming unmeasured authentication paths. |

**Recommended repair:** first make the checker operate on the actual Free
account as described in R2-F1. Run the short feasibility check, record its
actual environment and result, then apply the plan's authorized reductions
to limits, API documents, examples, and tests together. No paid upgrade,
performance campaign, or author decision is needed. This is ordinary
unfinished work, not a finding blocked on a human ruling.

### R2-F1 (high): Free CPU checker cannot deploy on the required Free plan

**Authority — defect:** running the newly shipped feasibility command with
working credentials on the required Free account fails before it can test
anything. The spec expressly requires operation within Free and forbids
automatic paid upgrades. **Defect class:** verification tooling assumes a
paid-plan-only configuration mechanism is available in its target environment.

In the evidence-store package,
[the CPU probe configuration](../../tools/evidence-store/cli/prove-free-cpu.ts:648)
always sets `limits: { cpu_ms: 10 }`. The actual deploy returned Cloudflare
API error **100328**: “CPU limits are not supported for the Free plan.” The
new documentation's normal command therefore cannot complete on the very
account it is intended to validate. The plan's known-budget requirement does
not require this particular mechanism for establishing that budget.

The same assumption flows into settings parsing and the final verdict:
even after removing the unsupported setting, `computeVerdict` requires an
explicit `settings_cpu_ms === 10`. A direct call to that exported function
with absent explicit settings, successful sample outcomes, and a stopped
calibration burn returns `fail` solely because the setting is absent.
Cloudflare documents Free's native 10 ms budget separately from configurable
Paid limits. [Cloudflare Workers limits](https://developers.cloudflare.com/workers/platform/limits/#cpu-time)
also explains that occasional execution has flexibility, so report native
budget verification accurately rather than claiming a successful invocation
measures an exact CPU duration.

| Instance | Site | Shape tested or ruling invariant | Observed result | Expected result |
|---|---|---|---|---|
| R2-F1.1 | `probeConfig` → actual Wrangler deployment | Real Free account, valid credentials, unchanged generated config | Error 100328; no handler sample | Deploy using Free's supported native budget. |
| R2-F1.2 | `parseCpuLimit` → `computeVerdict` and report output | No explicit CPU setting; calibration `resource_limit`; passing ladder | `fail`: setting is “nothing, not 10” | An independently established native Free budget must be representable without an unsupported explicit setting; unknown/Paid budgets must still fail closed. |
| R2-F1.3 | Operating instructions and module comments | Same documented command on the real account | The statement that the cap works regardless of account plan is false; the docs prescribe the rejected setting | Describe a supported Free-plan path and the evidence it establishes. Update `docs/cicd/evidence-store.md`, the probe CLI/Worker comments, and the README's description as needed. |
| R2-F1.4 | Probe configuration/verdict tests | Existing fixture asserts explicit `cpu_ms: 10`; fake runs populate that setting | All pass while the actual Free deployment fails | Add focused coverage for the supported Free path, retaining unknown-budget refusal. |
| R2-F1.5 | Calibration and cleanup | Budget not established; failed deployment | Clean: no sample is published as passing. Subsequent authenticated API listings show no disposable database, bucket, or Worker remaining. | Preserve fail-closed behavior and cleanup. |
| R2-F1.6 | Production deployment configuration | Production `wrangler.jsonc`, unlike the new probe | Clean for this class: it does not inject the rejected CPU override | Keep the correction scoped to the probe and its claims. |

**Smallest recommended repair:** use the account's verified native Free plan
without an explicit CPU override, and carry that verified budget source into
the verdict. Retain refusal when the execution budget is unknown. Adjust the
small configuration/verdict tests and operating instructions to match. Do not
buy a paid plan to make the verification command work. The failed attempt
created only disposable D1/R2 resources and removed them; it changed no
development-service evidence.

### R2-F2 (high): New CPU-check precondition test times out above the L1 budget

**Authority — defect:** the normal service-suite invocation failed in the newly
added test, which took **11.980 seconds**. The review's explicit runtime rule
treats an L1 test at 10 seconds or longer as failing even on a loaded host.
**Defect class:** subprocess startup in an L1 precondition check can exceed
the test's execution budget.

The evidence-store package's
[new precondition test](../../tools/evidence-store/tests/node/prove-free-cpu.test.ts:290)
spawns the TypeScript CLI synchronously to verify a missing-credential exit.
The first complete Vitest run reported **968 passed, one failed** with
`Test timed out in 5000ms`; its duration for this test was 11,980 ms. This
was ordinary missing-credential input, not an adversarial fixture. The host
has ten logical cores (`sniff hardware --json`); the following `uptime`
sample reported load averages 15.95 / 74.26 / 51.94. Even applying the loaded
host allowance does not clear 11.980 seconds.

The isolated measurement was **0.295 seconds**, and a subsequent complete run
was **0.356 seconds** for this test, with all 969 tests passing below five
seconds. These establish that the failure is intermittent; they do not erase
the recorded over-ten-second failure. The exact cause of the slow startup was
not isolated, so this review does not attribute it to a particular import or
subprocess beyond the synchronous CLI invocation the test performs.

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R2-F2.1 | New `prove-free-cpu` missing-credential subprocess test | Both Cloudflare variables removed by the existing test | 11.980 s and timeout in the first full run; 0.295 s alone; 0.356 s in the second full run | A bounded L1 check that completes below the runtime gate under normal package execution. |
| R2-F2.2 | Existing `prove-d1` subprocess precondition test | Same missing-credential shape | Clean: no timeout in either full run; 0.322 s in the second | Retain coverage; no demonstrated slow sibling. |
| R2-F2.3 | Deploy CLI wiring test | Same missing-credential shape | Clean: passed both full runs, below 5 s | Retain coverage. |
| R2-F2.4 | Parity capture subprocess test | Unchanged 268-case input inventory | Clean: passed both full runs; 0.779 s in the second | Preserve full capture comparison. |
| R2-F2.5 | Remaining service tests and repaired Rust timing sites | Full package runs | No other service test exceeded 5 s; 550 Rust tests also had none above 5 s | Clean in the measured runs. |

**Recommended repair:** investigate the new command's startup/precondition
path and remove avoidable work before it can report missing credentials.
Keep the subprocess wiring assertion, and verify the result alone and in
the package run. If a fast credential check can precede loading the probe's
validation/deployment machinery, prefer that small change. Do not increase
timeouts, retry, skip, or move this resource-free test into another tier.

## Blocked Findings

None. The previous credential obstacle is no longer present in the root
invocation. The remaining work has a recommended path within the existing
decisions, so neither a missing author ruling nor human-only verification
blocks repair.

## Recurrence

- **R1-F4 repeats unchanged from review-1.md:** the real ingestion and
  finalization bounds still lack the required deployed budget evidence.
  New tooling is progress, not completed verification.
- **R2-F1 is a new verification-environment defect introduced by that repair,**
  in the same budget-verification class as review-1.md's R1-F4. It is not an
  unchanged original instance or a claim that the original sweep missed code
  that did not yet exist. This review follows the assumption through probe
  configuration, settings, verdict, tests, documentation, and cleanup.
- **R2-F2 is a newly introduced sibling of review-1.md's R1-F3 runtime class.**
  The original Rust instances are fixed; the repair added a different test
  that failed the same runtime contract. The sweep above includes the other
  missing-credential subprocess checks and parity capture, rather than
  reopening the repaired Rust cases.

## Spec coverage and verification levels

| User-facing requirement | Verification present and reviewed | Assessment |
|---|---|---|
| Preserve canonical identities, collection context, version-2 adaptation, and retry graphs | L1 frozen Python parity, public contract/ingestion tests, database assertions; fresh capture matches under Python 3.15.2 | Appropriate level; no new gap found. |
| Atomic ingestion, idempotency, and concurrent conflict rollback | L1 local D1/batch tests plus the retained deployed D1 experiment with concurrent conflicts | Appropriate separation of local and deployed evidence. |
| Repository/workflow denial, role separation, actual publisher, expiry, and revocation | L1 real authentication logic with signed-token fixtures and movable clocks; retained deployed acceptance and genuine hosted OIDC demonstration | Expiry is tested with a movable local clock; the recorded real-suite expiry skip is not claimed as remote proof. |
| Snapshot-bounded finite pages, visible failures, and replayable changes | L1 API pagination/write tests and 17 deterministic prune/expiry race tests | R1-F1 repaired; no terminal-emulator or keyboard requirement. |
| Byte integrity, interrupted upload/resume, proof validation, withdrawal without revival | L1 upload/fetch/CLI tests plus retained host/hosted retrieval digest checks | Appropriate correctness evidence; maximum-budget feasibility remains R1-F4. |
| Sanctioned retention, protected passes/failures/conflicts/release references, partial-failure recovery | L1 certificate, job, daily-cleanup, and fault-injection tests | No additional demonstrated defect. Automatic verifier/producer wiring remains outside this spec. |
| Backup boundary, isolated restore, retrieval, job replay, old-cursor rejection | L1 maintenance/recovery tests plus the retained isolated-restore report and byte-digest evidence | Existing deployment evidence retained; not repeated solely for review. |
| Free-tier request feasibility | Local proxy and new fake-probe tests; actual deployed attempt refused before sampling | Insufficient: R1-F4 and R2-F1. |
| Fast, reliably selected tests | Declared Rust targets/L1 names; Vitest project globs select both new files | Original Rust timing repair passes; new service timeout is R2-F2. |

The strongest appropriate boundary for the service's deterministic behavior is
Level 1 through its public API, database, and byte-storage bindings. Deployed
D1/network/budget behavior needs the real-service evidence identified above.
There is no terminal rendering, keyboard, mouse, or browser interaction in
this spec requiring Level 2 or Level 3. Cross-OS evidence is left to CI and
does not affect the verdict.

## Input robustness

The default remains a located rejection of invalid runtime input before
evidence writes, with the documented staging/integrity exception. Absence
defaults only where specified: for example, omitted page size selects 100,
whereas explicit null is rejected; empty reachable heads and empty allowlists
have their explicit empty/deny meanings. Empty v3 collections remain valid;
empty v2 receipt cells do not silently become one.

Reviewed the shared loader/readers and the existing matrix tests in
`contracts-robustness.test.ts`, `requests.test.ts`, `service-config.test.ts`,
proof tests, retention request tests, and CLI recovery/resume tests. The
selected complete service run exercises them. The shared string, integer,
array, and object validators distinguish absent, null, whole-field wrong
types, invalid elements, and explicit empties; arrays reject invalid elements
rather than filtering them out. Loader coverage includes duplicate keys,
trailing content, invalid UTF-8, BOMs, blank input, nonfinite numbers, and
unsupported syntax. Parity normalization changes diagnostics, not acceptance
or canonicalization. Searches for permissive defaults/parse fallbacks did not
demonstrate a new silently accepted malformed input.

The repair adds no new runtime file-format/configuration loader: the CPU
tool builds test requests and reads frozen fixtures through the existing
strict loader. Its remote settings-budget decision is covered by R2-F1's
consumer sweep, rather than a new field-by-format test matrix. No independent
input-robustness finding was demonstrated.

## Verification record and record corrections

- `just test` in `tools/evidence-store` failed before test execution because
  this host's pnpm launcher references a missing file. Used the installed
  `node node_modules/vitest/vitest.mjs run` instead. First run: 968 passes,
  one 11.980 s timeout. Second full run with a JSON report: 969 passes,
  no individual test at or above 5 s. R2-F2 preserves the first failure.
- TypeScript `tsc --noEmit -p tools/evidence-store/tsconfig.json`: exit 0.
- Fresh parity capture under Python 3.15.2: 297 generated files match.
- Canonical `just test test-toolkit`: 550 passed, four skipped, zero slow
  tests. Subsequent serial filtered nextest run: 16 passed, every measured
  test below 5 s. No tests were renamed, skipped, or modified by this review.
- Real CPU probe: active credentials, D1/R2 creation and migrations reached;
  deploy rejected with 100328, command exit 1, no request samples. Read-only
  API checks confirmed all disposable resources absent. No paid plan,
  development Worker deployment, or development evidence mutation occurred.
- Corrected the implementation record's unsupported claim that the earlier
  accepted request established the advertised Free CPU bounds. Corrected
  the repair log's false claim that the new explicit CPU-limit setting works
  on every account plan, and updated its current prerequisite status. Both
  records contain dated notes with the verification. Historical missing-token
  and test-run observations remain labeled as historical. These corrections
  are not additional findings or human-review items.

No author interruption is warranted. The recommendations retain the existing
API/retention decisions and need no new policy, persisted format, or trust
default. The spec is left incomplete for review purposes; its review iteration
is updated to 2, and the previous review links forward here without changing
the implementer's completion claims.
