---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Snapshot readers can silently cross a pruning boundary'
  - 'R1-F2 (high): Parity verification fails when Python changes diagnostic wording'
  - 'R1-F3 (high): Four L1 tests exceed the runtime budget'
  - 'R1-F4 (high): Advertised request bounds lack the required Free CPU verification'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-12T15:24:08-08:00'
spec: 2026-10-26-next-gen-pipeline/spec.md
implemented: false
description: 'A **feature** review of `2026-10-26-next-gen-pipeline/spec.md`'
feature: 2026-10-26-next-gen-pipeline/review-1.md
next: 2026-10-26-next-gen-pipeline/review-2.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-next-gen-pipeline/log.md
implemented_by: claude/opus
---

# Review 1

The feature is **not production ready**. Four findings need repair. None needs an author decision, and there are no previous implementation-review findings to reconcile.

The service implements the intended separation: it stores attempts and bytes without deciding coverage, keeps Git notes authoritative, restricts producers and verifiers separately, and leaves evaluation publication disabled. The recorded deployed D1 rollback, genuine host/hosted ingestion, and isolated restore demonstrations are useful evidence. They do not resolve the defects and verification gap below.

## Findings

### R1-F1 (high): Snapshot readers can silently cross a pruning boundary

**Authority — spec:** “page all reads against those bounds” and “never truncate history.” The implementation's necessary rule “Pruning and snapshot validity” also explicitly requires refusal after the captured retention epoch becomes obsolete. **Defect class:** a reader checks snapshot validity before separate database reads, allowing deletion between the check and the rows that determine its response.

In the evidence-store package, [queryHistory and queryChanges](../../tools/evidence-store/src/reads.ts) first read the repository counters, then separately read history or events. They never check whether pruning or event expiry invalidated those counters before returning success. [The location-event query](../../tools/evidence-store/src/db/reads.ts) also joins later pruning events without bounding those joined events by the captured watermark.

A normal daily retention run can therefore make a history response silently omit an observation while claiming the earlier snapshot. The location feed can project a future deletion into an earlier event. If old pruning events expire during the read, either feed can lose previously bounded events and still report completion. Persisting that response's final sequence can permanently skip the missing events.

**Reproduction:** a temporary Workers-runtime test reused `pruneScenario()` from `tests/service/retention-fixtures.ts` unchanged. A database wrapper awaited the repository SELECT, ran the real `advanceRetentionJobs(env, scenario.runAt)` before returning that SELECT's result, then allowed the public reader to continue. This deterministically schedules an ordinary concurrent prune at the vulnerable boundary. The expiry variants additionally ran `expireChangeTombstones` 31 days later. All six diagnostic scenarios completed in 0.300 seconds of test time; the temporary test was removed after verification.

| Instance | Site | Shape tested | Observed | Expected |
|---|---|---|---|---|
| R1-F1.1 | History reader | Three real-shaped observations; prune finishes after snapshot SELECT | Success, epoch 0, only two items, `has_more: false`; database epoch is 1 | Reject the invalidated snapshot, or return all rows from a consistent captured state |
| R1-F1.2 | Observation change feed | Same prune, then expiry of its old events before the event SELECT | Success at epoch 0 with two accepted events instead of three | Refuse the invalidated snapshot/replay range |
| R1-F1.3 | Location change feed | Same prune before the event SELECT; also tested with event expiry | Before expiry: two original events appear as later `pruned` items under the old watermark. After expiry: only the retained location remains, with success at epoch 0 | Refuse the invalidated snapshot, preserving the captured event boundary |
| R1-F1.4 | Exact collection export | Same prune after repository-bounds SELECT | `collection_pruned` error | Clean: refuse incomplete export |
| R1-F1.5 | Observation change feed, prune without expiry | Same prune, original accepted-event rows still retained | All three captured accepted events remain present | Clean for event contents in this schedule; expiry exposes R1-F1.2 |
| R1-F1.6 | Snapshot capture | Repository counters read together | One primary SELECT returns the counters together | Clean by the single-read contract; it promises no later row projection |
| R1-F1.7 | Operator audit pagination | Retention runs while audit history is read | Audit rows are outside the sanctioned evidence-deletion path; pagination bounds their sequence | Clean by the append-only audit invariant |

**Smallest recommended repair:** make the data read and its validity check consistent, or recheck generation, retention epoch, and the relevant replay horizon after materializing the bounded rows and before returning them. Refuse when the captured state was invalidated. Ensure the location projection cannot import later tombstones into a supposedly earlier snapshot. Add deterministic in-process tests for the same interleavings, including continuation cursors. No general database abstraction or retry layer is needed.

### R1-F2 (high): Parity verification fails when Python changes diagnostic wording

**Authority — defect:** the evidence-store test suite fails on this host with its installed Python 3.15.2, although both parsers reject the same malformed document. **Defect class:** compatibility tests freeze interpreter-generated error sentences as though they were stable application behavior.

[The parity capture command](../../tools/evidence-store/cli/capture-parity.ts) records `str(error)` for Python loader failures. [The parity test](../../tools/evidence-store/tests/node/parity-fixtures.test.ts) compares the entire generated manifest byte for byte. Running `node node_modules/vitest/vitest.mjs run` in `tools/evidence-store` produced **926 passed, 1 failed**, across 37 files. The failure is the normal `capture-parity --check` test.

I independently regenerated all 268 cases into a temporary directory and compared them with the frozen set. Only the manifest entry for `loader-trailing-comma` differs:

- Frozen: `Expecting property name enclosed in double quotes: line 1 column 8 (char 7)`.
- Current: `Illegal trailing comma before end of object: line 1 column 7 (char 6)`.

Both report `accepts: false`, parsing stage, and `JSONDecodeError`. The input and all canonical bytes and identities are unchanged.

| Instance | Site | Shape tested | Observed | Expected |
|---|---|---|---|---|
| R1-F2.1 | Python parse-error capture → manifest comparison | Existing trailing-comma fixture | False compatibility failure caused solely by diagnostic wording/offset | Stable comparison of rejection category and contract-relevant behavior |
| R1-F2.2 | Python decode-error capture → same comparison | Existing invalid, overlong, surrogate, and truncated UTF-8 fixtures | All match today; same raw interpreter-message coupling exists | Apply the same normalization to interpreter diagnostics |
| R1-F2.3 | Remaining loader cases | Duplicate keys, trailing content, empty input, JSON5 syntax, numbers, escapes, and whitespace | All match in the complete regeneration | Clean today; preserve their acceptance/rejection and canonicalization assertions |
| R1-F2.4 | Collection, receipt-adapter, validator, and canonical fixture projections | All remaining cases in the 268-case manifest | Match the frozen set | Clean; retain application-owned error and identity checks |

This is a test-harness defect, not evidence that the service accepts trailing commas. The production strict-loader and request-loader robustness tests passed.

**Recommended repair:** normalize interpreter-owned loader diagnostics to stable categories before comparing captures. Keep rejection stage, exception category, project-owned validation codes, canonical bytes, and IDs checked. Merely regenerating the manifest would exchange compatibility with one Python version for incompatibility with another.

### R1-F3 (high): Four L1 tests exceed the runtime budget

**Authority — defect:** ordinary invocations of the Test Toolkit's tests exceed the repository's mandatory five-second L1 budget. The review instructions explicitly include slow tests recorded by the implementer, including unchanged code. **Defect class:** whole-repository scans and serial subprocess-heavy fixtures exceed the test runtime contract.

The implementation log recorded five slow tests in Phase 1 and a 5.4-second planner test in Phase 6 without clearing their timing status. I swept the five names from the recorded 2026-11-11 run in `target/slow-tests/runs.jsonl`, measured each without competing test execution, then ran `just test test-toolkit` once. The full run reported **538 assertion passes, 4 skipped, 4 slow**; its L1 timing gate is red.

The host has 10 logical cores, as reported by `sniff hardware --json`. Load averages around the measurements were `10.05 / 7.23 / 5.67` and `9.98 / 7.83 / 6.06`; these are not well above the core count. The ordinary five-second limit applies. Two tests also exceed five seconds when measured without other tests running.

| Instance | Test Toolkit site/test | Recorded earlier | Alone or serial `-j 1` | Full package run | Required result |
|---|---|---|---|---|---|
| R1-F3.1 | `kache_host_contracts::report_resolves_the_worktree_base_by_the_wt_contract` | 8.108 s | 9.260 s alone | 8.732 s | At most 5 s |
| R1-F3.2 | `archive_path_guard::no_archive_executed_target_bakes_in_a_producer_path` | 7.100 s | 6.206 s | 6.910 s | At most 5 s |
| R1-F3.3 | `archive_path_guard::every_allowlist_entry_still_names_a_live_site` | 5.235 s | 4.521 s | 5.094 s | At most 5 s in the package run too |
| R1-F3.4 | `kache_init_contracts::ensure_is_idempotent_on_a_second_run` | 5.054 s | 4.349 s | 5.018 s | At most 5 s in the package run too |
| R1-F3.5 | `ci_workflow_contracts::the_shipped_planner_emits_plans_the_guards_reader_accepts` | 6.097 s; later log says 5.4 s | 4.254 s | 4.581 s | Clean in current measurements |

The sources are [worktree-base fixture](../../tools/test-toolkit/tests/kache_host_contracts.rs), [archive scans](../../tools/test-toolkit/tests/archive_path_guard.rs), and [initialization fixture](../../tools/test-toolkit/tests/kache_init_contracts.rs). The worktree-base test loops over independent command scenarios; the archive tests scan the checkout; initialization repeats the production setup command. These are concrete places to reduce repeated work without dropping behavior.

**Recommended repair:** split independent worktree-base cases into individually scheduled tests with a case-inventory guard, reduce unnecessary scan work, and remove redundant setup/process work in the initialization fixture. Preserve the full-scan assertions where the checkout is the subject. Remeasure all four alone and in the package run; do not rename, skip, or increase timeouts. The implementation log's historical gate descriptions were corrected to distinguish assertion totals from timing clearance; that record correction is not an additional finding.

### R1-F4 (high): Advertised request bounds lack the required Free CPU verification

**Authority — spec:** the storage-budget ruling requires operation “within Cloudflare's free tier.” The implementation plan's deployed feasibility check requires the actual validator at the declared maximum to complete within Free CPU limits, with smaller bounds as the preauthorized fallback. **Verification-gap class:** success under an unidentified execution budget is being used as evidence for the required, more restrictive budget.

The credentialed implementation record explicitly says it could not establish whether its deployed request ran on Workers Free or Paid. It reports a successful 256-observation, 925,964-byte request and about 750 ms wall time. Wall time does not measure CPU time, and lack of a CPU-limit error under an unknown plan does not establish the required budget. Earlier local measurement of the real validator was about 29 ms, so this was a material feasibility question, not speculative optimization.

| Instance | Site | Check/evidence | Observed | Expected |
|---|---|---|---|---|
| R1-F4.1 | Deployed spike | `prove-d1-development.json`: 256 observations, 1,044,480 request bytes | D1 correctness and CPU proxy pass; proxy uses a different canonicalizer | Clean evidence for D1; insufficient for the actual validator's CPU budget |
| R1-F4.2 | Actual collection ingestion | Credentialed maximum-count validator sample | Request accepted; plan/CPU budget unknown; sampled bytes below the 1 MiB advertised request ceiling | Actual contract work at declared bounds under a known Free-compatible CPU budget |
| R1-F4.3 | Actual upload finalization | Native incremental hash plus optional proof parsing, up to the advertised 64 MiB | Real demonstrations verify smaller files; log flags maximum finalization CPU as needing measurement, with no closing CPU result | Include the flagged bounded finalization path in the same quick feasibility check |
| R1-F4.4 | Local contract, part-upload, and finalization tests | Installed Workers-runtime suite | Correctness tests pass | Clean correctness evidence; not deployed CPU-limit evidence |

**Recommended repair:** use a documented, reproducible Free-compatible execution budget for one short deployed check of the real ingestion and flagged finalization paths. If those bounds fail, apply the plan's authorized reduction and update the API limits, examples, and tests together. Do not enable a paid plan to close the check. This is an unblocked verification task, not a request for a performance campaign or human approval.

## Verification and input robustness

- `just test` in the evidence-store directory failed before tests because the global `pnpm` launcher references a missing `/Users/ken/pnpm-global/5/node_modules/pnpm/bin/pnpm.cjs`. This is a host setup limitation, not a product finding. The installed runner was used directly instead.
- `node node_modules/vitest/vitest.mjs run`: 926 passed, one failed, 37 files, 5.88 seconds total. No individual evidence-store test was reported above five seconds. R1-F2 identifies the failure.
- `node tools/evidence-store/node_modules/typescript/bin/tsc --noEmit -p tools/evidence-store/tsconfig.json`: exit 0.
- Six temporary in-process retention/read interleavings reproduced the outcomes in R1-F1; their final diagnostic run passed all six observed-result assertions. No probe source remains in the package.
- Scoped nextest measurements and the canonical `just test test-toolkit` run are detailed in R1-F3. The latter exited 0 for assertions, but **did not pass the timing gate**.
- Reviewed the checked-in deployed D1, acceptance, host/hosted digest, inventory, and isolated recovery evidence. No new deployments, credential issuance, workflow dispatches, commits, or remote mutations were performed.

The configuration/input work uses a shared strict JSON loader and shared presence/type readers. The default for invalid request/configuration shapes is a located rejection before business writes; invalid service configuration denies operation. Explicit empty allowlists deny access, empty v3 collections are valid, empty v2 collections are refused, and legacy observation-field exceptions preserve the existing executable contract. The contract tests exercise absent/null/type/empty cases through public parsing results; request and Worker tests exercise wiring and refusal without publication. Expected-listing and completion-record checks use the same strict loader. Resume, credential, retention-certificate, backup-manifest, and service-configuration inputs have focused parser/wiring tests in the selected suites.

The loader sweep covered duplicate keys, trailing content, invalid UTF-8, blank documents, JSON5-only syntax, nonfinite numbers, and accepted whitespace/scalars. No additional acceptance-shape defect was demonstrated. The only failed matrix-related check is diagnostic comparison, fully swept in R1-F2. Searches of the new TypeScript readers did not reveal a silently filtered string-array parser; these validators reject an invalid element rather than discard it. Rust-specific `serde(default)`, `Option<T>`, `filter_map(as_str)`, and `unwrap_or_default` concerns do not apply to these TypeScript readers.

Verification levels match the service boundary: Level 1 covers parser/API results, authorization decisions, byte integrity, local D1 transactions, cursor behavior, and deterministic failure interleavings; the opt-in real-service tier supplies deployed D1/binding/network evidence. There is no terminal keyboard, badge, scrolling, or browser UX requirement needing Level 2 or Level 3. The shared deployed acceptance suite records six passes and one skipped credential-expiry case; local movable-clock authentication tests cover expiry. That skip alone does not require waiting a day or adding a human gate. Free CPU feasibility remains separately unproved under R1-F4. Cross-OS evidence is left to CI and does not affect this verdict.

## Implementation decisions (informational)

Two parallel readers independently examined the implementation log and spec. The spec allows choosing credentials, bounds, staging cleanup, and a short timing sample; the plan supplies bounded fallback for CPU limits. It does not grant blanket authority to change retention, buy a paid plan, or weaken atomic ingestion. The following inventory includes decisions flagged in `decisions_for_review`, other discretionary choices, and deferrals. None warrants an author interruption: retain the choices below, except for the ordinary repairs explicitly identified above.

- **Hosted demonstration and restore ordering:** assembling a collection from the retained observation, JUnit, and completion artifacts preserves the original observation ID and is the right adaptation to CI's actual artifact layout. The three later hosted files were digest-checked on development; the isolated restore covered the two host collections' 41 files. Repeating restore solely to add those same object kinds has little value; keep the distinction explicit in the record.
- **Latest-pass admission and capacity forecast:** retain the author's instruction to send only latest passes and unresolved failures until retention verification exists. Its enforcement is a restriction on future automatic producers, not a latest-pass uniqueness rule in this store. Automatic producers remain disabled; the later client records the restriction. Retention-bounded R2 forecasting, informational never-pruned forecasting, and unpruned D1 forecasting are reasonable under that condition; they do not authorize automatic import yet.
- **Tooling choices:** keep the maintained Cloudflare Vitest plugin and its pinned Vitest 4 dependency, strict TypeScript compilation as lint, and delayed Wrangler configuration until a real Worker existed. Continuing local Phase 2 code while credentials blocked deployment did not bypass the eventual deployed atomicity check.
- **Parity and compatibility:** keep reproducible TypeScript-driven isolated Python fixture capture, the lossless canonicalizer, and preservation of historical numeric/count quirks. Keep located refusals for Python crash cases, nonfinite numbers, excessive nesting, invalid identity/container fields, and unreadable `~user` paths; aggregate adapter errors. Preserve historical absolute/parent-relative paths during local receipt adaptation and omit unreachable Python helpers. Interpreter diagnostic comparison needs R1-F2's repair.
- **API identifiers and responses:** decimal repository/owner IDs, random 32-hex server IDs, caller UUIDs for event/certificate identities, and hashed canonical locator keys are reasonable. Keep 201 for creation, 200 for replay/ingestion, an unavailable operator grant through public issuance, and sequence-based feed continuation after cursor lifetime.
- **Publisher and storage semantics:** keep the actual authenticated publisher as JSON, detection of unknown repositories inside ingestion's batch, stored empty manifests without revision changes, one revision per new observation, retained collection membership after pruning, explicit pruned-export errors, first located error plus remaining-error count, and nonempty version-2 adaptation.
- **Cursors and feed state:** landing export cursors earlier than planned is immaterial. Keep page size bound into the query identity, explicit generation/epoch/age errors, replay horizons, and rejection of ahead-of-store snapshots. Tombstones and reused event identities need to remain distinguishable. Snapshot/read consistency needs R1-F1's repair.
- **Configuration and rates:** keep one fail-closed configuration binding, repository allowlists in addition to registration, fixed Cloudflare rate-limit bindings, query POSTs charged as reads, and denial when bindings are missing. Rate values in configuration currently require manual agreement with bindings; this is disclosed rather than dynamic tuning. No extra D1 write per request is needed for this stage.
- **Authentication and auditing:** keep 401 for invalid authentication, 403 for authenticated but untrusted contexts, best-effort role-denial audit, and no trusted-actor audit for unverified identities. Keep requested credential scope separately from effective grants, per-repository issuance audit, and refusal to replace repository ownership. Per-host digest-backed bearer tokens follow the spec's recommendation.
- **Roles and locations:** keep the separate retention-verifier role and the decision to build location writes before read acceptance checks. Require a matching upload for object locators, reserve object verification for finalization, and include path in reference identity so equal bytes in distinct files remain distinct.
- **Bootstrap and secret handling:** direct Node/Wrangler subprocess arguments, owner-restricted token files, and digest-only bootstrap SQL are appropriate. Windows ACL behavior was deferred to platform verification, not a reason to stop this review. Bootstrap's new operator identifying itself in its audit event is acceptable.
- **Upload implementation:** individual immutable 1 MiB staging parts resolve the plan's incompatible multipart minimum without changing published part size. Native incremental hashing is appropriate. Keep deterministic finalization-event identity, rejection of mismatched/proof-invalid bytes, and recoverable R2/D1 steps. Simultaneous opens may create separate uploads for the same reference; the current CLI sends one per file, so deferred uniqueness machinery is unnecessary.
- **Object expiry:** fetching immutable service-owned bytes after the location attestation expires is reasonable; withdrawal/unavailability still denies retrieval, and expiration does not authorize reuse. External host/artifact attestation lifetime remains separate from byte retention. Keep this distinction documented.
- **Proof validation:** retain structural and cell-binding checks without importing coverage policy. Bind completion head/run/attempt only for hosted producers, matching the existing executable contract; expected-listing nextest version must exist but need not equal the completion-derived version. Avoid uploaded contents in errors.
- **Ingestion CLI:** keep explicit endpoint flags, the retained-directory proof layout, safe report-path resolution, loopback-only plaintext HTTP, producer staging separate from verifier finalization, caller-relative paths, quoted recipe arguments, and state-file resume rather than overwrite. One-second retry base and storing endpoint/repository/token-file path in state are reasonable; secrets themselves stay out of it. Expired/rejected uploads returning to producer resume is appropriate.
- **Retention jobs:** keep persistent first-certification grace, exact candidate-set/snapshot checks, canonical replay comparison, typed stale versus invalid errors, and immediate atomic start for already-aged certificates. Retryable cell locks, deterministic withdrawal identities, transactional event expiry/horizons, and recovery of partial jobs preserve the intended safety boundary. No production retention verifier is provisioned yet, as planned.
- **Capacity reservations:** reserve upload storage and R2 writes before admission; never evict retained evidence. Per-request D1/Worker accounting was omitted to avoid consuming the allowance being measured. Keep conservative baselines and operational alerts; maximum-request feasibility still needs R1-F4, rather than a paid-plan decision.
- **Backup operations:** database-enforced quiescence, audit and revocation during maintenance, backup-window revocation replay, seven operator-owned local backups, and operator scheduling are acceptable. The Worker cannot export its own database. Scheduling installation remains an operator responsibility rather than an automatic service mutation.
- **Restore operations:** keep embedded pending-job/upload/credential bookkeeping, loading rows before triggers, rejection of shared source/destination resources, generation/cursor/operator rotation, expired pending uploads, verification of objects, and controlled reopening. Report recovered/replayed/unrecoverable acknowledged IDs and unknown post-backup loss when replay inputs are absent. Later revocations on the source must be repeated after restore; they are not secretly assumed restored.
- **Acceptance and deployment:** keep shared local/deployed API cases, local clock-based expiry coverage, a separate acceptance repository, and authenticated `workers.dev` endpoints. Hosted OIDC stages as producer; a separately credentialed host verifier finalizes. Absolute deployment-manifest paths and a fail-closed opt-in real-test recipe are appropriate.
- **Superseded deferrals:** the original missing credentials, deployed D1 checks, actual Wrangler restore ordering, provisioning, account inventory, real transfer/recovery, hosted ingestion, staging cleanup, and reservations were subsequently completed. Their historical failed checkpoints remain history, not pending author questions. The live CPU-budget premise remains open as R1-F4.
- **Intentional scope boundary:** automatic producer wiring, historical import, qualification/verifier policy, authority cutover, release-readiness publication, and attestation renewal policy stay with the later Rust evidence client. This follows the spec and requires no new ruling.

## Implementation-record correction

The historical test totals remain preserved, but the implementation log now labels the Phase 1 and Phase 6 slow runs as uncleared L1 timing gates. A dated correction records the concrete timings and verification commands. Historical credential/deployment failures were not erased: the dated credentialed completion section supersedes them. No specification decision was rewritten.
