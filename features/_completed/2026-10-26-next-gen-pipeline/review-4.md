---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F4 (high): Advertised request bounds lack the required Free CPU verification'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-12T18:06:50-08:00'
spec: 2026-10-26-next-gen-pipeline/spec.md
implemented: false
description: 'A **feature** review of `2026-10-26-next-gen-pipeline/spec.md`'
feature: 2026-10-26-next-gen-pipeline/review-4.md
previous: 2026-10-26-next-gen-pipeline/review-3.md
next: 2026-10-26-next-gen-pipeline/review-5.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-next-gen-pipeline/log.md
implemented_by: claude/opus
---

# Review 4

The feature is **not production ready**. R3-F1 is verified fixed. R1-F4 is
partially fixed: the repair reduces local processing costs and database reads,
but has not established supported deployed bounds or updated their consumers.
There are no new findings and no decision requiring the author.

Read the specification, implementation plan, D1 design, all three earlier
reviews, implementation record, and repair Finding Ledger before assessing the
changes. None of the earlier reviews contains author rulings under a Human
rulings section. The proposed paid-plan choice added to review 2 is not a
ruling. The specification's Free-tier, atomicity, and retention decisions remain
binding.

## Previous Finding Verification

Required instances include the repair ledger's child rows, including its new
R1-F4.7. A local optimization is distinguished from a passing deployed sample.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1: Snapshot readers can silently cross a pruning boundary | R1-F1.1–R1-F1.8: history, both change streams, exact export, snapshot capture, audit, continuations | verified fixed | All 17 snapshot-race tests pass freshly. History and change readers check validity after reading rows; the location projection bounds joined tombstones. Export retains missing-member refusal; snapshot capture uses one SELECT; audit is outside evidence pruning. | Nothing. |
| R1-F2: Parity verification fails when Python changes diagnostic wording | R1-F2.1–R1-F2.4: loader diagnostics, application errors, validator crashes, adapter OS errors | verified fixed | Fresh full suite includes the spawned Python capture comparison and contract parity. Capture distinguishes interpreter-owned diagnostics while preserving application-owned errors, canonical bytes, IDs, and acceptance. | Nothing. |
| R1-F3: Four L1 tests exceed the runtime budget | R1-F3.1–R1-F3.5: split worktree scenarios/guard, both archive scans, initialization, split planner cases | verified fixed | Retained review 3's 550-pass nextest run with no slow tests; those Rust sites have not changed since that verification. This repair changes TypeScript/SQL rather than those tests. | Nothing at the required sites; no new Rust timing claim is made. |
| R1-F4: Advertised request bounds lack the required Free CPU verification | R1-F4.1–R1-F4.7, detailed below | partially fixed | Native hashing, canonical-text reuse, native upload streams, bounded staging listing, ordered joins, retry index selection, and tombstone indexes are present. Fresh local suite passes. The fresh deployed checker fails during migrations with daily-limit error 7500, before handler samples. Limits remain unchanged. | Establish passing deployed ingestion, transfer, read/authentication, and daily-job results; propagate supported bounds. |
| R2-F1: Free CPU checker cannot deploy on the required Free plan | R2-F1.1–R2-F1.6: deployment, settings/verdict, instructions, tests, calibration/cleanup, production config | verified fixed | Neither probe nor production config sets a CPU override. Settings classification, repeated calibration, refusal, and verdict tests pass in the fresh 27-test checker suite. The old saved report proves deployment past the original unsupported-setting error. This run fails earlier on database allowance, not CPU configuration. Cleanup listings are empty. | Nothing from the unsupported-setting defect; R1-F4 remains separate. |
| R2-F2: New CPU-check precondition test times out above the L1 budget | R2-F2.1–R2-F2.5: CPU, D1, deployment preconditions, parity capture, sibling tests | verified fixed | Credential checks still precede the dynamic checker import. All 980 service tests pass; slowest is the parity capture at 0.765 s. The checker suite's slowest test is 0.386 s. Prior unchanged Rust timing evidence is retained. | Nothing. |
| R3-F1: Canonicalizer comment claims a CPU budget the deployed sample disproves | R3-F1.1: fast-path comment; R3-F1.2: sibling claim sweep | verified fixed | The comment now explains only avoiding the per-unit loop for strings needing no escape. Repeated the claim search across source, CLI, spikes, API material, README, and operating instructions; remaining CPU statements describe allowances, conditional verdicts, or explicitly labeled local proxies. | Nothing. |

## Unblocked Findings

### R1-F4 (high): Advertised request bounds lack the required Free CPU verification

**Authority — spec:** the storage ruling requires operation “within Cloudflare's
free tier.” The plan's Phase 1 feasibility checkpoint requires actual
canonicalization/validation at declared maximum bounds and explicitly permits
reducing those bounds after a failing sample. **Defect class:** the published
work bounds lack successful verification against the deployment budget.

The evidence-store package still accepts up to 256 observations / 1 MiB per
collection, 1 MiB upload parts, and 64 MiB objects. The older
[deployed report](./free-cpu-report-2026-11-12.json) records failures before the
latest optimizations. It cannot establish how the optimized handlers perform.
The repair's informal timings likewise do not replace the required bounded
check. The [fresh checker report](./free-cpu-report-review-4.json) records a
migration failure with Cloudflare code 7500, before calibration, ingestion,
transfer, read, or scheduled-job measurements. All largest-passing values are
null. This is not evidence that the optimization failed; it is incomplete
acceptance evidence.

The complete bounded sweep retains the original children and the ledger's
additional database-read child:

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F4.1 | Original D1 rollback/binding spike | Existing concurrent-conflict and rollback evidence; local spike tests | Clean: retained as correctness evidence, not production CPU evidence | Preserve this distinction. |
| R1-F4.2 | Production collection ingestion and contracts | Frozen host/hosted controls, parity/robustness cases, fresh attempted deployed check | Local checks pass. Hashing uses native SHA-256; observations' canonical text is reused. Remote setup fails before ingestion; no passing bound is established | Atomic host/hosted ingestion at a demonstrated declared bound. |
| R1-F4.3 | Allocation, part upload, report finalization, expected-listing finalization; shared completion-proof path | Public upload tests for integrity, proof structure, interruption, retry after D1 failure; checker step/ladder tests | All 28 upload tests pass. Finalization uses native streams/digests and R2 verifies the final write's digest. Checker reaches 64 KiB and distinguishes setup/parts/finalize. No fresh remote transfer sample | Complete bounded transfers on Free; retain integrity and recoverability for all reference kinds. |
| R1-F4.4 | Local contract, transfer, refusal, recovery suites | Entire configured local Vitest suite | Clean: 980 passed, zero failed/skipped; slowest 0.765 s | Preserve correctness and L1 timing while changing cost/bounds. |
| R1-F4.5 | History, exact collection export, observation changes, location changes, host-token authentication; scheduled daily job | Public read/authentication/race/job tests; checker seed-failure tests; attempted deployed check | Local controls pass. Cleanup inspects at most five listing pages; migration adds tombstone indexes. Failed seeding cannot yield a passing verdict. All four fresh read ladders are empty and the daily job is unsampled because setup failed | Complete each named deployed read/authentication sample and a passing bounded daily job; continue labeling OIDC CPU unmeasured. |
| R1-F4.6 | `LIMITS`, OpenAPI, API reference/examples, operating instructions, bound tests | Compare implemented and published limits with saved reports | Original limits remain. No optimized passing result exists to propagate | Apply supported bounds consistently after measurement; reject oversized collections whole. |
| R1-F4.7 | Ingest outcome, cell lookup, withdrawal join, retry lookup; both tombstone streams | Fresh row-read regression tests against 600 stored observations; retention/job controls and migration wiring | Clean for the repaired sites: three row-read tests pass (ingestion below 150 rows, cell/retry lookups below 10); array-driven joins use `CROSS JOIN`, retry lookup selects its index, migration 0009 indexes both tombstone streams. Retention and migration tests pass | Preserve these fixes; they do not prove the remaining deployed paths. |

**Recommended repair:** after the daily allowance becomes available, run the
existing short deployed check once and save the result. Do not repeat the
exploratory traffic that exhausted the allowance. Use its passing bounds to
update the service, OpenAPI, examples, tests, and operating instructions together.
If a handler still fails at every sampled size, reduce its internal work or
extend the small-size sample only as needed to decide a supported bound. Preserve
atomic collections, original identities, integrity checks, and retained evidence.
No paid upgrade or new public protocol is authorized or necessary to recommend
at this point.

Cloudflare documents both the [Free Worker CPU allowance](https://developers.cloudflare.com/workers/platform/limits/#cpu-time)
and [D1 invocation/batch limits](https://developers.cloudflare.com/d1/platform/limits/).
A request that succeeds in local workerd does not establish that it fits those
deployed limits. The fresh code-7500 refusal is an external execution
prerequisite, not an author decision or proof of a supported bound.

## Blocked Findings

None under this review's definition: no finding waits on a human decision.
R1-F4's remaining deployed verification currently encounters an exhausted
account allowance. The repair can resume under the existing decisions once
that prerequisite is available. `blocked` and `has_blocked_findings` are false
because neither denotes an infrastructure outage in the requested schema.

## Recurrence

R1-F4 is the **partially repaired existing finding** from reviews 1–3. This
repair adds real optimizations and local regression checks, but leaves the
same deployed acceptance and limit propagation incomplete. It is neither a
new sibling finding nor a demonstrated regression caused by the optimization.
The sweep includes all seven ledger children, every read projection,
authentication, the scheduled job, and the downstream limit consumers.

The repair itself discovered and fixed the database-read sibling R1-F4.7;
this review verifies it rather than creating a second repair inventory for it.
R3-F1 and the previously closed findings remain closed. No additional
reportable defect was demonstrated.

## Spec coverage and verification levels

This feature is an HTTP service and explicit ingestion tool. It has no terminal
rendering or keyboard-input acceptance requirement. Level 1 checks and the
specified deployed service demonstrations are appropriate; no Level 2 or Level 3
verification gap applies.

| Requirement | Strongest relevant verification reviewed | Assessment |
|---|---|---|
| Original identities, v2 adaptation, collection context, retry graph | Fresh Level 1 Python parity, adapter, public ingestion, and robustness checks | Passing; native hashing/canonical reuse preserves the checked contract. |
| Idempotence, conflicts, concurrent atomic rollback | Fresh Level 1 database/service checks; retained deployed D1 conflict/rollback report | Correctness supported; CPU feasibility is R1-F4. |
| Repository isolation, OIDC workflow trust, roles, revocation, expiry | Fresh Level 1 signed-token/public-route checks; retained deployed acceptance and hosted demonstration | Supported; expiry is exercised with a movable clock rather than a day-long wait. |
| Bounded uploads, proof integrity, interrupted transfer, finalization retry, withdrawal | Fresh Level 1 public upload/acceptance checks; retained genuine host/hosted digest checks | Correctness supported; optimized maximum feasibility is incomplete. |
| Finite snapshot pagination and replayable observation/location changes | Fresh Level 1 readers and 17 deterministic prune/expiry race tests | Passing, including continuations and refusal of invalidated snapshots. |
| Protected evidence, 14-day grace, release pins, recoverable pruning and cleanup | Fresh Level 1 certificate/job/daily tests with injected failures | Correctness supported; deployed daily-job feasibility remains open. No production retention verifier has been enabled. |
| Isolated restore, object retrieval, generation/cursor refusal, acknowledgment boundary | Fresh Level 1 recovery tests; retained isolated restore/digest report | Supported within the recorded demonstration boundary. |
| Reproducible deployment, explicit host and hosted ingestion, current instructions | Configuration/API/CLI review, fresh loader/wiring tests, retained deployment and demonstration records | Present; notes remain authoritative and automatic publication remains outside this feature. |
| Free-tier operation at advertised bounds | Old failing handler report and fresh setup-failure report | Incomplete under R1-F4. |

## Input robustness

The default remains a located error before evidence publication for invalid
configuration or request shapes. Defined exceptions remain unchanged: optional
request fields may be omitted but not null; empty allowlists deny everything;
empty v3 collections are valid no-ops; legacy evidence acceptance follows the
executable Python contract. Integrity failure may leave an immutable observation
and unusable staging state, as specified.

Reviewed the changed strict loader, lossless JSON objects, field validation,
canonicalization reuse, and their public-result tests. The fresh suite includes
112 contract-robustness tests, 32 service-config tests, request-validator tests,
and CLI loader wiring. Shared validators exercise absent/null/wrong scalar or
member types/empty shapes; per-field controls establish wiring. Loader cases
exercise duplicate keys, trailing content, invalid UTF-8/BOM, blank input,
nonfinite numbers, and concatenated documents. The fast string scan and deferred
pointer construction retain located failures. Positive parity controls also
check escaped strings, Unicode key order, and number identities.

Repeated the permissive-default search in the relevant readers. The changed
`.filter` in JSON key-order recovery selects still-present keys rather than
silently discarding malformed configuration. Required arrays distinguish absent,
null, wrong whole/member types, and explicit empty values. Configuration parse
failures become public errors; they do not grant a default allowlist. No new
field-shape or document-loader finding was demonstrated. Native streams and
hashing do not introduce a configuration format requiring another matrix.

## Verification and implementation-record correction

- `just test` in `tools/evidence-store` failed before tests started because the
  global pnpm launcher references a missing `pnpm.cjs`. Used the installed
  equivalent: `node node_modules/vitest/vitest.mjs run --reporter=json
  --outputFile=/tmp/next-gen-review4-vitest.json` in that package.
  **980 passed; zero failed/skipped; slowest 0.765 s.**
- `node node_modules/typescript/bin/tsc --noEmit -p tsconfig.json`: passed.
- Relevant fresh subsets: checker 27, uploads 28, database row-read 3, and
  snapshot-race 17 tests, all passing and below five seconds. Vitest's configured
  Node/Workers/service globs select these files; real-service tests remain opt-in.
- The direct CLI attempt from the package directory lacked its scoped token and
  exited 2 before mutation. Running from the repository root, where unattended
  credentials are available, reached the remote migration step and exited 1 with
  code 7500. The report is saved beside this review. No handler sample ran.
- Read-only Cloudflare API listings confirm no `evidence-cpu-probe-*` database,
  bucket, or Worker remains. No paid plan, production deployment change,
  terminal window, Git commit, or cross-OS run was needed.

Corrected the repair record in `log.md` in place and added a dated note. Its
claim that **every** D1 query must fail until the next reset was too broad:
a direct API call on the existing development database returned HTTP 200,
`success: true`, one row, and `rows_read: 1` for
`SELECT repository_id FROM repositories LIMIT 1`. The actual checker still
failed to apply migrations to its new database at 2026-11-13T02:09:12Z with
code 7500. Both observations are preserved; the successful SELECT is not
misrepresented as a cleared deployment prerequisite. This record correction
is not a finding or a human-review item.
