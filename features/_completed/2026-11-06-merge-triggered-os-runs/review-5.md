---
$schema: feature-review.yaml
ready: false
findings:
  - 'R5-F1 (high): Evidence contract matrices still exceed the Level 1 time limit'
  - 'R5-F2 (high): Rig publication failure test waits through production retry backoff'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: true
created: '2026-11-22T15:38:22-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: true
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-5.md
previous: 2026-11-06-merge-triggered-os-runs/review-4.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/log.md
implemented_by: claude/opus
next: 2026-11-06-merge-triggered-os-runs/review-6.md
---

# Review 5

The feature is **not production ready**. Both findings from review 4 are verified fixed, including every required child and the repair's additional listing reader. The remaining defects are at different test sites: three evidence contract matrices exceed the required duration limit, and a failed-publication test waits through real randomized retry delays. These are new siblings, not partial repairs of the planner timing or artifact-capacity findings.

This review covers the current working tree against the revised specification, implementation plan, earlier reviews, and the repair's Finding Ledger in [log.md](log.md). No earlier review contains a Human rulings section. Accepted decisions about queue sharing, independent certification, manual recovery, and downstream ownership of durable run records remain unchanged. Both repairs below fit the approved scope and need no human decision.

## Previous Finding Verification

Required instances come from review 4 and its repair ledger. Timings are measured in this review, not copied from the implementer's report. Every originally required instance is checked; newly discovered slow tests are identified separately below.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R4-F1 — Python planner contracts exceed the Level 1 time limit | R4-F1.1–.12 | **verified fixed** | Both complete planner suites: 707 and 141 tests passed; every test below five seconds. Child evidence follows | Nothing in these instances; separate evidence-suite sites are R5-F1 and R5-F2 |
| R4-F1.1 — Tooling ownership matrix | All 11 tooling triggers and discovery guard | **verified fixed** | Eleven discovered row tests retain owner/reader assertions; maximum 1.181 s; guard passed | Nothing |
| R4-F1.2 — All-member Sniff comparison | Every workspace member and five-layout independent comparison | **verified fixed** | All-member test 0.729 s; five-layout comparison passed. One aggregate discovery supplies package areas; undiscovered members retain the focused fallback | Nothing |
| R4-F1.3 — Configuration-input matrix | Both configuration inputs and discovery guard | **verified fixed** | Both discovered tests passed; maximum 1.533 s; guard passed | Nothing |
| R4-F1.4 — Ordinary workflow attachment | Existing no-trigger workflow control | **verified fixed** | 0.512 s in the complete affected-scope suite | Nothing |
| R4-F1.5 — Documentation ownership matrix | All ownership-level rows and discovery guard | **verified fixed** | Row tests and guard passed; ownership-prefix maximum 1.184 s | Nothing |
| R4-F1.6 — Live test's document reads | Both documents and matrix discovery guard | **verified fixed** | Both discovered rows passed; maximum 1.792 s | Nothing |
| R4-F1.7 — Declared source inputs | All 105 paths, every declarer, and manifest/table/discovery guard | **verified fixed** | All 105 discovered tests passed; maximum 1.928 s. Each path still checks all its declarers; disabled gate owners still require a live reference | Nothing |
| R4-F1.8 — Shipped-schema freshness selection | Eleven changed-path rows and artifact-owner control | **verified fixed** | Eleven rows passed, maximum 1.791 s; artifact-owner control 1.953 s; matrix guard passed | Nothing |
| R4-F1.9 — Unread README matrix | All three README paths and discovery guard | **verified fixed** | Three discovered tests passed; maximum 0.633 s | Nothing |
| R4-F1.10 — Remaining planner contracts | Every remaining test, including split kache-script rows | **verified fixed** | All 848 planner tests passed; maximum 3.665 s. Cache predicates checked independently against their original expressions across 6,217 Rust files | Nothing |
| R4-F1.11 — Shared kache fixture | All 99 tests in its four contract binaries | **verified fixed** | Complete test-toolkit run passed; all four binaries below five seconds, maximum 3.987 s | Nothing |
| R4-F1.12 — Evidence-client timing controls | Previously slow-marked tests and complete package run | **verified fixed** | 829 passed, one skipped, none at or above five seconds; maximum 3.394 s | Nothing |
| R4-F2 — Artifact listing limits reject a supported full recovery run | R4-F2.1–.9 and ledger siblings S1–S2 | **verified fixed** | Python and Rust public-reader regressions accept complete full-run inventories and exact-page boundaries; consumers retain the shared reader | Nothing in artifact capacity |
| R4-F2.1 — Python listing and fetch | 999 / 1,000 / 1,144 / 10,000 entries; full-plan inventory; invalid/incomplete pages | **verified fixed** | All 27 artifact-directory tests passed, including page-count assertions, full inventory fetch, and refusal controls | Nothing |
| R4-F2.2 — Area-audit overlay | Full inventory with repeated producer upload | **verified fixed** | Full-inventory fetch regression selects the newer upload and preserves its named directory; action call site still supplies the area pattern | Nothing |
| R4-F2.3 — Retained run-record download | Full inventory with slice/build pattern | **verified fixed** | Same public fetch test downloads the retained slice and build status into named directories; reporting call site unchanged | Nothing |
| R4-F2.4 — Rust listing and collection | Same page boundaries and a 1,150-artifact importing control | **verified fixed** | Public `list_artifacts` tests and `a_full_scope_runs_inventory_is_listed_completely_and_its_cells_still_import` passed in the complete client suite | Nothing |
| R4-F2.5 — Protected attempt evaluation | Collection, admission, certification | **verified fixed** | `validate_attempt` still uses `collect_run`; admission uses the repaired `hosted::list_artifacts`; certification and replay tests passed | Nothing |
| R4-F2.6 — Migration and historical anchors | Both shared-reader consumers | **verified fixed** | `migration/originals.rs` and `anchors/historical.rs` still call the repaired reader; migration and anchor tests passed | Nothing |
| R4-F2.7 — Named downloads and normalization | Fixed destinations and zero/one/many matches | **verified fixed** | Existing layout and reader-boundary controls passed; named downloads remain independent of run-wide enumeration | Nothing |
| R4-F2.8 — Exact-attempt jobs | Supported 475-job plan and identity checks | **verified fixed** | Job bound remains ten 100-job pages; attempt/job identity checks unchanged; client and binding tests passed | Nothing |
| R4-F2.9 — Capacity explanation | Area workflow, current docs, and skill | **verified fixed** | Stale 350-artifact estimate is historical; current explanation states at least 1,144 artifacts and 12 pages; reader bounds agree | Nothing |
| R4-F2.S1 — Notes-path hosted listing | Additional run-wide Python reader | **verified fixed** | Its listing-capacity tests passed; count/limit behavior matches the other readers. Its separate slow discovery test is R5-F1.1 | Nothing in listing capacity |
| R4-F2.S2 — Other pagination sites | PR/release lists, named artifact lookups, jobs, historical run lists | **verified fixed** | Inspected selection bounds: these grow with history, a name-filtered result, or job count, rather than full-run artifact count; no additional full-inventory reader remains at the old bound | Nothing |
| R3-F1 — Conflicting planner package identities | Original cases and all additional reconciliation/consumer ledger rows | **verified fixed** | Full planner suites include the anchor-group, policy-delta, inherited-probe and row-consumer regressions. Four shipped hash/sniff PR/push commands exit 0 | Nothing |
| R2-F1 — Cache setup contract exceeds the loaded-host limit | All 14 original ledger rows | **verified fixed** | All four shared-fixture binaries passed below five seconds in the complete test-toolkit run | Nothing |
| R1-F1 — Repeated artifact names reject rerun evidence | All 14 ledger instances | **verified fixed** | Complete client suite passed, including repeated-name selection, migration, qualification, inbox identity, retained outputs, and failed-then-passing replay; source checks retain attempt/digest attribution | Nothing |
| R1-F2 — Single-artifact downloads disappear from reports | All nine ledger instances | **verified fixed** | Artifact-directory tests, report tests and workflow contracts passed; summary/audit/record pattern downloads still use the shared action; fixed-destination and ZIP-member consumers preserve their separate contracts | Nothing |

The scanner repair caches only facts determined by file text, with manifest directory also included where bindings depend on it. Its read-only binding maps do not leak mutable state across plans. Comparing cached module declarations, root detection, and literal suffixes with the original expressions found no difference across 6,217 Rust files. Guards verify matrix discovery and source-input declarations; splitting the tests has not dropped their assertions or changed their tier.

## Unblocked Findings

### R5-F1 (high): Evidence contract matrices still exceed the Level 1 time limit

**Authority — defect and this review's mandatory test gate.** The review requires a finding for “any slow test ... in the implementer's recorded runs or your own,” and a test at ten seconds or longer fails even on a loaded host. The existing hosted-observation artifact matrix took **11.576 seconds**. Two existing evidence-reuse matrices also remained above five seconds in isolated measurements. These are declared repo-deps Level 1 companion suites, not live-service tests; the assertion runner returning success does not clear their duration failures.

**Class:** one discovered test repeatedly performs Git-backed publication or verification for an entire matrix, placing all rows inside one Level 1 time budget. This is the execution-cost class of R4-F1 at unchanged sibling sites.

The hosted test at [test_hosted_observations.py:836](../../scripts/ci/test_hosted_observations.py:836) runs eight cases in one test: positive control, altered report, altered listing, deleted artifact, expired JUnit, altered completion, expired completion, and API failure. Every row resets notes and republishes the passing fixture before verification. The evidence-reuse matrices at [test_evidence_reuse.py:2414](../../scripts/ci/test_evidence_reuse.py:2414) and [test_evidence_reuse.py:2447](../../scripts/ci/test_evidence_reuse.py:2447) similarly rewrite notes and rerun the verifier for each field/shape through `ObservationMatrixTests.walk`.

All reproductions use the existing fixtures unchanged, through the canonical suite runner. The sweep covers both complete planner suites, both complete Python evidence suites, and every slow result from the three Rust package runs. The table includes cleared cases rather than treating every loaded result as another repair.

| Child ID | Site | Shape tested | Observed result: suite / isolated seconds | Expected result |
|---|---|---|---|---|
| R5-F1.1 | Hosted `DiscoveryTests.test_altered_expired_or_missing_artifacts_earn_no_credit` | All eight existing artifact scenarios | **11.576 / 3.264**; complete repeat suite 3.383 for this test | Repair required: the first result exceeds the absolute loaded-host limit; later speed does not clear it |
| R5-F1.2 | Evidence reuse `ObservationMatrixTests.test_cell_fields` | Existing cell field/shape matrix and positive control | **8.857 / 5.708**, second isolated measurement **5.750** | Repair required: isolated result must be at most five seconds |
| R5-F1.3 | Evidence reuse `ObservationMatrixTests.test_producer_and_proof_fields` | Existing producer/proof field/shape matrix and positive control | **7.794 / 5.278**, second isolated measurement **5.330** | Repair required: isolated result must be at most five seconds |
| R5-F1.4 | Hosted `RecoveryTests.test_runs_that_are_not_completed_nightlies_of_this_workflow_are_never_collected` | Eight existing recovery exclusions | 6.687 / **2.443** | Clean under the loaded-host allowance |
| R5-F1.5 | Evidence reuse `ObservationMatrixTests.test_observation_fields` | Existing observation field/shape matrix | 5.790 / **4.480** | Clean under the loaded-host allowance |
| R5-F1.6 | Evidence reuse `ObservationMatrixTests.test_report_reference_fields` | Existing report-reference field/shape matrix | 5.125 / **2.321** | Clean under the loaded-host allowance |
| R5-F1.7 | Other hosted/evidence-reuse tests | Every other discovered case, including collection-envelope and other matrix controls | Remaining 44 hosted tests below five seconds, maximum 4.792; remaining 175 evidence-reuse tests below five seconds, maximum 3.065. The separate retry-delay case is R5-F2 | Clean apart from separately inventoried R5-F2 |
| R5-F1.8 | Planner suites and scanner consumers | All 707 affected-scope and 141 resolved-plan cases | Every test below five seconds, maximum 3.665 | Clean; R4-F1 stays verified fixed |
| R5-F1.9 | Rust evidence-client and test-toolkit suites | All 829 and 586 executed tests, including kache fixture and replay | Every test below five seconds | Clean; earlier repairs stay fixed |
| R5-F1.10 | Repo-deps archive dependency control and remaining package tests | Entire 1,151-test package run; exact isolated rerun of its one slow test | Archive dependency test 5.597 / **3.399**; all others below five seconds | Clean under the loaded-host allowance |

**Measurement conditions:** Sniff reports ten logical cores. Load was 5.02 during planner verification and reached **35.45** around the loaded evidence runs; the first hosted run overlapped other verification, including the test-toolkit run. Python unittest itself executes each suite serially. The hosted repeat ran without another review test suite, passed all 46 assertions, and had no duration over five seconds. Isolated evidence-reuse matrices still took 5.750 and 5.330 seconds when the observed one-minute load had fallen to 7.56. The absolute ten-second rule is why the hosted matrix remains a finding despite its fast repeat.

**Smallest recommended repair:** split the three failing matrices into individually discovered scenarios or bounded field groups, keeping the existing public verifier assertions, positive controls, all invalid shapes, and a guard that compares source rows with discovered tests. Reuse immutable fixture data only where it removes repeated work safely. Follow the already repaired planner pattern; no new performance framework, parser layer, timeout, tier, ignored case, or production behavior is needed. Verify the complete affected suites and each changed test's isolated duration.

### R5-F2 (high): Rig publication failure test waits through production retry backoff

**Authority — defect and this review's mandatory test gate.** The existing [rig publication failure test](../../scripts/ci/test_evidence_reuse.py:3250) took **8.402 seconds** in its suite and **6.654 seconds** alone. It therefore fails the required isolated five-second limit. The wrong result is the test's duration gate, not its publication assertions: those passed and must be preserved.

**Class:** a local contract test exercises permanent failure by waiting through the production retry schedule, rather than replacing the waiting at the test boundary.

The test changes its temporary repository's origin to a missing local bare repository, then spawns `observation_notes.py publish-receipt --kind rig`. [publish_rig_cell](../../scripts/ci/observation_notes.py:721) calls `publish` with its default five attempts. [The retry loop](../../scripts/ci/observation_notes.py:503) sleeps for `random.uniform(0.2, 1.0) * attempt` after each of the first four failures: **two to ten seconds of deliberate sleep**, before Git and fixture work. This makes the test's duration depend on random production delays even without host contention.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R5-F2.1 | `RigQualificationTests.test_an_unreachable_remote_keeps_the_proof_local_and_others_scheduled` | Existing missing-remote CLI fixture, retained local proof, independent remote reader | Assertions pass; 8.402 s in suite, 6.654 s alone; default randomized sleep is live | Repair required: keep local-proof and remote-no-proof assertions without waiting through production backoff |
| R5-F2.2 | `PublicationTests.publish_from`, direct publication race/rejection tests | Unreachable remote, repeated losing race, rebase/retry controls | Clean: explicit no-op sleep; all these tests below five seconds in the complete suite | Preserve retry-count and merge assertions |
| R5-F2.3 | Hosted publication failure tests | Refused push and unreachable remote | Clean: both call `publish_directory` with no-op sleep and bounded attempts; complete suite passed | Preserve local-proof and remote-no-proof assertions |
| R5-F2.4 | Other direct publication and rig CLI callers in these suites | Successful push, explicit no-push, validation refusal, already-local data | Clean by inspected control flow: successful first attempt or no remote cannot reach retry sleeping; remaining tests below five seconds | Preserve existing CLI wiring coverage |

The call-site sweep covers every direct `observation_notes.publish`, `publish_rig_cell`, and `publish_directory` test reference in `scripts/ci/test_*.py`, plus the `publish_rig` subprocess helper. The shared production loop is not defective for using a retry delay; the slow test is the instance needing repair.

**Smallest recommended repair:** exercise this failure case in-process through the existing rig-publication entry point with a test-injected publisher that delegates to `publish` using a no-op sleep. Existing CLI success/no-push controls retain command wiring coverage. Assert that retry handling occurred and that proof is still retained locally but absent for the independent remote reader. Do not add a public delay flag or environment variable, reduce production retries, or remove the failure case. This uses the existing publication seam and requires no human choice.

## Blocked Findings

None.

## Recurrence

R5-F1 repeats the execution-cost class from **review-4.md, R4-F1**, and **review-2.md, R2-F1**. These are unchanged sibling tests, not regressions introduced by the repaired cache or planner. Review 4's timing sweep covered the planner suites and Rust fixture; it did not inventory the hosted-observation and evidence-reuse matrices now listed in R5-F1.1–.7. This review runs both complete evidence suites and records every over-limit case, including those cleared by isolated measurements. All original R4-F1 instances remain verified fixed.

R5-F2 shares the general testing-cost concern but has a distinct immediate cause: real randomized retry sleeps. Its sweep includes intentional failure/race callers and confirms where sleep is already replaced. Neither repair needs additional production protection machinery or a broader requirement.

## Input Robustness Matrix

The latest repair changes run-wide API listing validation and scanner caching; it adds no new caller configuration format. Invalid required listing fields are refused with a run/page location and produce no selected/downloaded proof. An explicit zero count with an empty artifact list is valid. A count over 10,000, oversized page, incomplete list, or over-count list is refused.

Executed Python and Rust public-reader tests cover absent, null, string, negative, fractional and boolean counts, valid zero and exact-page boundaries, incomplete pages and oversized listings. Additional direct calls to both Python readers refused nine invalid count shapes, including empty string/list/object, while accepting the zero control. The Rust reader retains strict artifact member validation. The shared count limit is 100 pages of 100 in all three readers; job pagination retains its separate bound.

Admission, artifact-binding, slice/build and run-record readers retain their existing contracts: missing required proof is unavailable, not a pass; nullable facts have explicit nullable semantics. Required-field, member-type, duplicate-key, trailing-content, version and binding tests passed in the client, schema, binding and reporting suites. The smell sweep found no new permissive required-field fallback. Existing string fallbacks are followed by required-value validation, and artifact-name suffix parsing does not default a configuration field. R5-F1 concerns the cost of existing shape tests, not a request to remove their shapes or assertions.

## Requirement Verification and Limits

| Requirement | Strongest verification present and checked | Assessment |
|---|---|---|
| Main push/recheck share a noncanceling queue; admit current main; full dispatch stays separate; no CI schedule | Level 1 workflow contracts, executed shell contracts, workflow/source inspection | Appropriate before merge |
| PR CI never holds planning; qualifying passes/failures/conflicts affect individual cells | Level 1 planner, qualification, overlay and replay tests | Behavior verified; separate test-duration defects remain |
| Carry skipped work from separate environment anchors; reopen invalid inheritance; visible full fallback | Level 1 complete planner suites and anchor/reconciliation tests; shipped full and scoped commands | Verified |
| Certify independently; account for shared build failure, missing results, pending durable evidence, canceled attempts and zero work | Level 1 public evidence-client evaluation and replay tests using in-memory storage and GitHub fixtures | Verified; global gate conclusion remains outside coverage proof |
| Bind attempts and retained outputs; preserve failure attribution, build results and request timing | Level 1 client/report/binding/download-boundary tests; publisher tests | Verified; original artifact identity/layout repairs remain intact |
| Explicit Windows/WSL2 seeding without scheduled CI | Level 1 seed suite and planner selection controls | Verified |
| Actual queue replacement, real producer facts/start times and mixed-OS anchor advancement | Specification's ordinary post-merge observation procedure | Deployment observation, not a new branch blocker |

No requirement promises terminal rendering or keyboard behavior, so terminal Level 2/3 verification is unnecessary. Cross-OS execution evidence remains CI's responsibility. R2 activation and downstream durable-record ingestion retain their already decided ownership; they are not reopened as findings or human items.

## Verification Results

- Canonical timed Python suite runner: affected scope **707 passed**, maximum **3.665 s**; resolved plan **141 passed**, maximum **1.988 s**; artifact directories **27 passed**, maximum **0.026 s**.
- Hosted observations: **46 assertion passes**; initial run has the **11.576 s duration failure** and one cleared 6.687 s case. A complete repeat passed all 46 below five seconds, maximum 3.383 s. This does not clear the initial absolute-limit failure.
- Evidence reuse: **180 assertion passes**; five tests exceeded five seconds in the loaded run. Two clear on isolated runs, two matrices remain failing at 5.750 / 5.330 s, and the retry-backoff case remains failing at 6.654 s. This suite is **not a duration-gate pass**.
- Other timed Python suites: post-merge reports **70**, runner loss **94**, schema **224**, artifact bindings **18**, seeding **39**, reuse validation **53** passed; every test below five seconds. Maximum across these suites: 3.060 s.
- `just test` in `evidence-client/`: **829 passed, one skipped**, none at or above five seconds. `just check-tier-coverage evidence-client`: **zero stranded**. New hosted tests are declared through the consolidated `l1` target.
- `just test test-toolkit`: **586 passed, four skipped**, none at or above five seconds; includes **288 workflow contracts** and all **99 shared kache-fixture contracts**.
- `just test repo-deps`: **1,151 assertion passes, one skipped**, one 5.597 s archive test on the loaded host. Its exact isolated rerun through the canonical recipe with `BISCUIT_TEST_NARROW` passed in **3.399 s**, clearing that result under the allowance. No Rust test reached ten seconds.
- `node --test` for artifact producer/publisher: **18 passed**.
- Four shipped scoped planner commands for hash/sniff source edits on PR/push exit 0, with five/seven cells respectively. Full push and full manual-dispatch controls each produce **445 cells**, including **286 executing L1 cells**.
- `actionlint` on the six relevant workflows exits 1 with only the two previously recorded `SC2153` informational diagnostics for `COMPLETION` supplied through step environments in `_package-ci.yml`; no additional diagnostic.

Instrumentation wraps the canonical runner's result callbacks to record per-test elapsed time without changing inputs or assertions. Isolated measurements load the named unittest test directly, with setup/teardown included. Reproduction logs and timing documents are under `/tmp/merge-review5-*`; all repair-relevant names, cases and measurements are recorded here.

## Implementation Record Corrections

No statement in the two implementation records was verified false. Their earlier quiet-run timing measurements are historical evidence, not claims that later loaded runs cannot expose another failure. They have therefore not been rewritten. The new test failures belong in this review's findings inventory.

Only review metadata and this review were edited: review 4's `next` link and the specification's `review_iterations` now point to iteration 5. Review 4's implementation claims remain unchanged. No production code, tests, specification body, branch, worktree, commit, workflow dispatch, or lifecycle directory was changed.
