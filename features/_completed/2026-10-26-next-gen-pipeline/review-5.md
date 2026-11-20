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
created: '2026-11-12T18:16:19-08:00'
spec: 2026-10-26-next-gen-pipeline/spec.md
implemented: false
description: 'A **feature** review of `2026-10-26-next-gen-pipeline/spec.md`'
feature: 2026-10-26-next-gen-pipeline/review-5.md
previous: 2026-10-26-next-gen-pipeline/review-4.md
---

# Review 5

> **Closed 2026-11-13 by the `r2-only-evidence` ruling** (spec frontmatter).
> R1-F4 was not repaired: the author retired the Worker, D1, and HTTP API
> this review assessed, so no bound remains to verify, and the review/fix
> cycle ends here with no review 6. The replacement design is
> `2026-11-13-r2-evidence`. The findings below are kept as the record of the
> retired implementation.

The feature is **not production ready**. R1-F4 remains partially fixed: local
correctness and the earlier optimizations are verified, but the required
deployed check and supported-limit propagation are unfinished. There are no
new findings, regressions demonstrated by this review, or decisions requiring
the author.

Read review 4 and the repair's Finding Ledger before assessing new work.
Compared all earlier reviews, the specification, implementation plan, D1
design, implementation record, saved deployment reports, and current service
and checker code. Earlier reviews contain no Human rulings section. The
paid-plan suggestion in review 2 is not an author ruling; the specification's
Free-tier and retention decisions remain binding.

## Previous Finding Verification

The required instances below include every child in the repair ledger. Closed
findings remain closed; retained verification is explicitly distinguished from
fresh execution.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1: Snapshot readers can silently cross a pruning boundary | R1-F1.1–R1-F1.8: history, both change streams, exact export, snapshot capture, audit, continuations | verified fixed | Fresh full suite includes all 17 snapshot-race tests. Reviewed post-read validity checks and the location tombstone watermark predicate. Exact export refuses missing members; snapshot capture is one SELECT; audit is outside evidence pruning. | Nothing. |
| R1-F2: Parity verification fails when Python changes diagnostic wording | R1-F2.1–R1-F2.4: parse/decode diagnostics, remaining loader controls, application/adapter projections | verified fixed | Fresh capture comparison and parity tests pass. Capture classifies interpreter-owned errors while retaining application errors, canonical bytes, and identities. Prior multi-Python verification remains applicable. | Nothing. |
| R1-F3: Four L1 tests exceed the runtime budget | R1-F3.1–R1-F3.5: worktree cases and guard, two archive scans, initialization, planner cases | verified fixed | Retain the previously verified 550-pass nextest run with no slow tests. This repair records no Rust or test-source change; the review does not claim a new Rust timing measurement. | Nothing from these instances. |
| R1-F4: Advertised request bounds lack the required Free CPU verification | R1-F4.1–R1-F4.8, enumerated below | partially fixed | Fresh 980-test local suite and strict TypeScript check pass. Actual limits remain 256 observations / 1 MiB, 1 MiB parts, and 64 MiB objects. Saved latest deployed report has migration error 7500 and no handler samples. The repair adds prerequisite/footprint analysis, not a deployed result. | Demonstrate supported ingestion, transfer, read/authentication, and daily-job bounds; update all limit consumers. |
| R2-F1: Free CPU checker cannot deploy on the required Free plan | R2-F1.1–R2-F1.6: deployment, budget classification/verdict, instructions, tests, calibration/cleanup, production config | verified fixed | Fresh 27-test checker suite passes. Probe and production configuration have no CPU override; settings classification and repeated calibration fail closed. Existing saved deployment evidence already passed the original unsupported-setting failure. | Nothing from the unsupported-setting defect. |
| R2-F2: New CPU-check precondition test times out above the L1 budget | R2-F2.1–R2-F2.5: CPU, D1 and deployment preconditions, parity capture, siblings | verified fixed | Credentials are checked before the costly dynamic import. Fresh full suite passes; slowest individual test is 0.786 s, including all named precondition and parity tests. Retain unchanged Rust timing evidence. | Nothing. |
| R3-F1: Canonicalizer comment claims a CPU budget the deployed sample disproves | R3-F1.1–R3-F1.2: fast-path comment and sibling claim sweep | verified fixed | Canonicalizer comment only explains avoiding per-unit escape work. Rechecked source/config CPU claims and current operating instructions; no repaired comment claims a proven deployed budget. | Nothing. |

## Unblocked Findings

### R1-F4 (high): Advertised request bounds lack the required Free CPU verification

**Authority — spec:** the storage-budget ruling requires operation “within
Cloudflare's free tier.” The plan's Phase 1 feasibility checkpoint requires
the actual canonicalizer/validator at the declared maximum and permits smaller
bounds after a failing deployed sample. **Defect class:** published work bounds
are not supported by the required deployment-budget verification.

The repair made no new source change and produced no new deployed handler
result. The latest saved attempt, `free-cpu-report-review-4.json`, failed during
migrations at 2026-11-13T02:09:12Z with daily-limit error 7500. Its ingestion,
transfer, and read ladders are empty, the scheduled job is unsampled, and every
largest-passing value is null. The older handler report predates the
optimizations and cannot establish their supported bounds.

The complete sweep includes the repair's additional footprint child. Clean
local controls establish correctness; they do not establish deployed cost.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F4.1 | Original D1 rollback/binding spike | Existing concurrent-conflict and rollback report; fresh local spike controls | Clean: retained D1 correctness evidence, explicitly separate from production CPU evidence | Preserve that distinction. |
| R1-F4.2 | Host/hosted collection ingestion, canonicalization and validation | Frozen parity/robustness controls; actual declared maximum; saved deployed attempt | Local controls pass; native hashing and canonical-text reuse remain present. No optimized deployed ingestion sample | Atomic acceptance at a demonstrated declared bound. |
| R1-F4.3 | Upload allocation, parts, report finalization, expected-listing finalization, shared completion-proof path | Fresh public upload/integrity/retry tests; checker transfer-step and ladder tests | All 28 upload tests pass. Streaming/digest checks remain. Latest deployed run never reached transfers | Bounded successful transfers on Free while preserving integrity and retry recovery for each reference kind. |
| R1-F4.4 | Local contract, transfer, refusal and recovery suites | Full configured local Vitest suite | Clean: 980 passed, none failed/skipped; slowest 0.786 s | Preserve correctness and L1 timing. |
| R1-F4.5 | History, exact export, observation changes, location changes, host-token authentication, scheduled daily job | Fresh public read/race/auth/job controls and checker failure controls; saved report | Local tests pass; all four deployed read ladders remain empty and the daily job unsampled. OIDC CPU remains explicitly unmeasured | Passing deployed samples for the named paths and bounded daily job; preserve the OIDC measurement boundary. |
| R1-F4.6 | `LIMITS`, OpenAPI, API reference/examples, operating instructions, bound tests | Compare current limits, API-contract tests, and saved report | API-contract tests pass, but original limits have no optimized passing sample to support them | Propagate measured supported limits together; refuse oversized collections whole. |
| R1-F4.7 | Ingest outcome, cell lookup, withdrawal join, retry lookup, both tombstone streams | Fresh three-test row-read suite; retention/migration controls; query inspection | Clean: request-driven joins, indexed retry lookup, and migration 0009 tombstone indexes remain; local row-read tests pass | Preserve these fixes during remaining feasibility work. |
| R1-F4.8 | Deployed checker's own D1 footprint | Inspect fresh-delivery repetition, descending ladders and read seed against ledger calculation | The stated eight-send estimate is conditional, not a measured run: ingestion stops at the first passing rung; repetition is at least four sends and twice calibration burns, up to 64. Read seed adds 512 observations and location events. There is no new account-headroom or completed-run evidence | Before the single deployed check, account for its actual repetition and available daily allowance; do not treat the eight-send estimate as a guarantee for every calibration. |

**Recommended repair:** retain the existing optimizations and run the existing
short deployed check once when daily allowance is available. The repair records
the next reset as 2026-11-14T00:00Z (November 13 at 4 p.m. PST). At this review's
clock check, 2026-11-13T02:17:23Z, that prerequisite had not elapsed. Do not repeat
the known-failing deployment before it merely to obtain another empty report.
Check available allowance and the checker's conditional footprint first; its
purpose is to decide bounds, not to conduct a performance campaign.

Save the result and apply its supported limits consistently to the service,
OpenAPI, examples, instructions and tests. If a path fails at every sampled
size, reduce its internal work or extend only the small-size sample needed to
establish a supported bound. Preserve atomic collections, original identities,
integrity and protected evidence. The existing decisions authorize this work;
no paid upgrade, new public protocol, scope change or author ruling is needed.

## Blocked Findings

None under the requested review schema: no finding waits on a human decision.
R1-F4 has an external execution prerequisite, recorded as blocked in the repair
ledger, while its overall implementation is partially fixed. `blocked` and
`has_blocked_findings` remain false because these fields describe findings
waiting on `human_in_the_loop`, not account allowance exhaustion.

## Recurrence

R1-F4 is the **unchanged remaining instance** of the finding carried through
reviews 1–4. It is a partial repair, not a new sibling or a repair-caused
regression. This cycle adds no implementation that could close its remaining
deployed acceptance requirement. The sweep includes all eight ledger children,
the read/authentication/job decisions, and the published-limit consumers.
No additional defect is demonstrated in the footprint analysis; its assumptions
remain explicit in R1-F4.8 rather than creating another machinery requirement.

## Spec coverage and verification levels

This feature is an HTTP service and explicit ingestion tool. It promises no
terminal rendering or keyboard behavior requiring Level 2 or Level 3.

| User-facing requirement | Relevant verification level and evidence | Assessment |
|---|---|---|
| Original IDs, v2 adaptation, collection context, retry graph | Fresh L1 public contract/parity/ingestion tests | Passing. |
| Idempotence, conflicts and atomic rollback | Fresh L1 database/service tests and retained deployed D1 conflict/rollback report | Correctness supported; deployed cost remains R1-F4. |
| Repository/workflow isolation, roles, revocation, expiry | Fresh L1 public-route/signed-token tests; retained deployed acceptance and hosted demonstration | Supported; movable-clock tests cover expiry. |
| Authorized bytes, proof integrity, interrupted transfer, retry, withdrawal | Fresh L1 upload/location/fetch tests; retained host/hosted digest checks | Correctness supported; advertised deployed bounds remain open. |
| Finite snapshots, continuations, replayable changes | Fresh L1 read tests and 17 deterministic prune/expiry race tests | Passing. |
| Protected evidence, grace period, release pins, recoverable cleanup | Fresh L1 retention/certificate/job failure tests | Correctness supported; deployed daily-job feasibility remains open; no production retention verifier is claimed. |
| Isolated restore, object retrieval, old-generation refusal, recovery boundary | Fresh L1 recovery tests; retained isolated restore/digest demonstration | Supported within the recorded backup boundary. |
| Versioned examples, deployment, explicit host/hosted ingestion, current instructions | Fresh L1 API/CLI/loader tests, configuration review, retained demonstration reports | Present; notes remain authoritative and automatic publication remains outside scope. |
| Operation at declared bounds within Free allowances | Saved older failing handler report and latest setup-failure report | Incomplete: R1-F4. |

## Input robustness

Invalid request/configuration shapes default to a located rejection before
business writes; invalid service configuration refuses service. Exceptions are
explicit: absent optional request fields are allowed but null is refused; empty
allowlists deny access; empty v3 collections are valid no-ops; legacy observation
semantics follow the executable Python contract. A failed byte-integrity check
may retain the immutable observation and unusable staging state, as designed.

Rechecked the strict JSON loader, shared presence/type readers and configuration
loader, together with their fresh public-result robustness and CLI wiring tests.
The shared validators distinguish absent, null, wrong whole/member types and
empty values. Loader tests cover duplicate keys, trailing/concatenated content,
invalid UTF-8/BOM, blank input, nonfinite numbers and JSON5-only syntax. Positive
controls retain canonicalization and identity checks. Expected-listing,
completion-record, resume, credential, retention and backup inputs remain in
the selected local suite.

The permissive-default search found no Rust `serde(default)`,
`filter_map(as_str)`, `unwrap_or_default()` or swallowed `.ok()` parse in the
TypeScript service. Inspection of shared array/presence readers confirms they
reject malformed members rather than filtering them or treating null as absent.
No changed loader or field validator was introduced in this repair, and no new
field-shape or document-shape defect was demonstrated.

## Verification and record accuracy

- `just test` in `tools/evidence-store` failed before tests because the global
  pnpm launcher references a missing `pnpm.cjs`. The installed equivalent,
  `node node_modules/vitest/vitest.mjs run --reporter=json
  --outputFile=/tmp/next-gen-review5-vitest.json`, passed **980 tests**, with
  zero failed or pending tests. Slowest individual test: **0.786 s**. No L1
  timing failure was observed in this run.
- `node node_modules/typescript/bin/tsc --noEmit -p tsconfig.json` passed.
- The configured Node, Workers and service globs select the reviewed tests;
  real-service tests are explicitly opt-in. Fresh passing subsets include
  checker 27, uploads 28, snapshot races 17 and database row-read 3 tests.
- Retained prior Rust timing evidence rather than rerunning unchanged packages.
  No new deployed run, workflow dispatch, credential issuance, Cloudflare
  mutation, terminal window, Git commit or cross-OS run was performed.
- The repair records account analytics of 25,817,549 reads and 108,709 writes
  for November 13 UTC and a zero-row SELECT that succeeds. These are retained
  observations, not independently refreshed analytics in this review. A
  successful zero-row SELECT does not establish migration/handler allowance.

No implementation-record statement was verified false in this iteration, so
no factual correction was required. Historical Phase 1 proxy results and older
failure records are not treated as evidence for the optimized implementation.
