---
$schema: feature-review.yaml
ready: false
findings:
  - 'R4-F1 (high): Python planner contracts exceed the Level 1 time limit'
  - 'R4-F2 (high): Artifact listing limits reject a supported full recovery run'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: true
created: '2026-11-22T13:44:56-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: true
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-4.md
previous: 2026-11-06-merge-triggered-os-runs/review-3.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/log.md
implemented_by: claude/opus
next: 2026-11-06-merge-triggered-os-runs/review-5.md
---

# Review 4

The feature is **not production ready**. The previous planner-selection finding is repaired, including the additional instances identified in its repair ledger. Two other defects remain: local Python contract tests exceed the required execution budget, and artifact readers cannot enumerate the output of an ordinary full recovery run. Both have repairs within the approved scope and need no human decision.

This review covers the current working tree, the specification's revised decisions, all three earlier reviews, and the repair's finding ledger in [log.md](log.md). No earlier review contains a human ruling. The accepted shared queue, independent certification, manual recovery, and ownership of durable run records remain unchanged.

A **cell** is one package activity on one OS. An **anchor** records the latest commit that OS proved. The archive-path guard checks that tests use paths that survive archive relocation. The planner normally compiles unchanged consumers inside the changed package's check job; the implementation calls that compilation its **dependent seam**.

## Previous Finding Verification

The required instances below come from the repair's ledger, including its added sweep rows. Source inspection checked the final selection, compiled consumers, dispatch projections, and inherited coverage together. The 45-test focused run includes `ArchiveGuardOnlyCellTests`, `SelectedDependentReconciliationTests`, `ReopenedDependentReconciliationTests`, `DirectExecutionOracleTests`, `FullRecoveryAnchorTests`, `InheritedProbeTests`, and `QueueCarryForwardTests`.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R3-F1 — New fixture dependency breaks scoped plans for biscuit-hash source changes | R3-F1.1–.18 and the unchanged-plan control below | **verified fixed** | All focused tests pass; the resolved-plan suite's 130 assertions pass; all four shipped-command controls return valid plans | Nothing in the selection finding |
| R3-F1.1 — Guard selection before dependent attribution | Preserve guard and consumer compilation without duplicate identity | **verified fixed** | `biscuit-hash` PR/push plans have one compiling test-toolkit guard lint cell, excluded from the hash seam | Nothing |
| R3-F1.2 — Ordinary event selection | PR/push, generation 10 | **verified fixed** | Event/generation regression test and shipped commands pass | Nothing |
| R3-F1.3 — Reporting selection | PR/push, generation 11 | **verified fixed** | Same regression test checks generation 11; reporting-generation contracts pass | Nothing |
| R3-F1.4 — Incremental anchors | Fully covered anchor, both generations | **verified fixed** | `test_the_seam_owner_shape_holds_from_a_fully_covered_anchor` passes | Nothing |
| R3-F1.5 — Early source selection | Hash plus test-toolkit source | **verified fixed** | `test_an_owner_selected_by_its_own_source_keeps_its_own_shape` passes | Nothing |
| R3-F1.6 — Early suite-owner selection | Hash plus test-audit input | **verified fixed** | `test_an_owner_selected_by_a_suite_input_keeps_its_own_shape` passes | Nothing |
| R3-F1.7 — Narrowed test-input selection | Hash plus kache-host input | **verified fixed** | Narrowed L1 and guard-only shape retained by the input-selection regression | Nothing |
| R3-F1.8 — Full scope and recovery | Full dispatch and full-anchor fallback | **verified fixed** | Full-scope guard control and `FullRecoveryAnchorTests` pass; shipped full plan validates | Artifact enumeration is the separate R4-F2 defect |
| R3-F1.9 — Final validation | Reject conflicting identities before publication | **verified fixed** | Schema suite: 224 passed; refusal test retained; schema validator unchanged | Nothing |
| R3-F1.10 — Group without check host | Remove a seam that compiled nothing without adding compilation | **verified fixed** | `test_f1_10_a_seam_from_a_group_without_the_check_host_adds_nothing` passes | Nothing |
| R3-F1.11 — Full group beside incremental group | Both generations; preserve displaced consumer compilation | **verified fixed** | Both `test_f1_11_wsl2_full_beside_incremental_sniff_generation_*` tests pass and inspect each displaced consumer's own lint | Nothing |
| R3-F1.12 — Reopened/policy-delta records | Reopened L1, existing lint, policy delta, both generations | **verified fixed** | All four `ReopenedDependentReconciliationTests` pass | Nothing |
| R3-F1.13 — Merged seam/check disagreement | Inspect actual check-cell dependents as well as record seam | **verified fixed** | `test_f1_13_a_check_cell_never_compiles_a_package_another_group_selected` passes | Nothing |
| R3-F1.14 — Dispatch/build/cell contract consumers | Derive work from final cells | **verified fixed** | Cross-group tests call `producer_contracts`; resolved-plan row partition and contract tests pass | Nothing |
| R3-F1.15 — Inherited cells and probes | Added lint must leave inherited coverage and its probe | **verified fixed** | Anchored tests assert no selected/inherited overlap; reconciliation removes added cells and re-narrows the probe | Nothing |
| R3-F1.16 — Required-cell contracts | Preserve the full eligible requirement | **verified fixed** | Required contracts are captured before reconciliation; added lint is already in the Linux full requirement; anchored controls pass | Nothing |
| R3-F1.17 — Reverse-dependency readers | No selected package reported as an unselected consumer | **verified fixed** | Cross-group tests check `reverse_dependencies`; legacy and local readers consume that reconciled projection | Nothing |
| R3-F1.18 — Corpus oracle | Recognize the compiling guard through its companion | **verified fixed** | All five `DirectExecutionOracleTests` pass with the reason/one-cell assertions retained | Nothing |
| R3-F1 control — Single-group plan | Preserve canonical output when reconciliation is unnecessary | **verified fixed** | Canonical equality checked with the pass enabled/disabled, PR/push, both generations | Nothing |
| R2-F1 — Cache setup contract exceeds the loaded-host L1 time limit | R2-F1.1–.14: fresh setup, 12 status cases, all four shared-fixture binaries | **verified fixed** | `just test test-toolkit`: 586 passed, four skipped, none at or above five seconds; existing assertions and fixture sharing remain | R4-F1 concerns different tests, not a partial repair of this fixture |
| R1-F1 — Rerun evidence is rejected when artifact names repeat | R1-F1.1–.14: native/WSL observations, reports, completions, statuses, proofs, certification, admission/plan, qualification, migration, late imports, PR reruns, inbox identity | **verified fixed** | Evidence-client's 826 assertions pass, including repeated-name/digest controls and failed-then-passing certification/planning replay; same-run ordering and inbox trust refusal retained | R4-F2 is a separate listing-capacity defect before artifact selection |
| R1-F2 — Single-artifact downloads disappear from run reports | R1-F2.1–.9: summary, current slice/build, retained downloads, audit, named download, Rust member reader, distribution exception, local diff | **verified fixed** | All 24 artifact-directory tests and 288 workflow contracts pass; all shared-action call sites inspected; fixed-destination and direct-member controls remain valid | R4-F2 tests larger listings, not the repaired zero/one/many extraction layout |

The four shipped controls were:

```bash
python3 scripts/ci/affected_scope.py --resolved-plan --event pull_request biscuit-hash/lib/src/lib.rs
python3 scripts/ci/affected_scope.py --resolved-plan --event push biscuit-hash/lib/src/lib.rs
python3 scripts/ci/affected_scope.py --resolved-plan --event pull_request sniff/lib/src/lib.rs
python3 scripts/ci/affected_scope.py --resolved-plan --event push sniff/lib/src/lib.rs
```

They exit 0, with five PR cells and seven push cells. The hash change compiles the guard owner's targets; the sniff control keeps its guard-only shape. The repair preserves consumer compilation through an ordinary lint cell, whose workflow runs Clippy with `--all-targets`. It does not relax plan validation.

## Unblocked Findings

### R4-F1 (high): Python planner contracts exceed the Level 1 time limit

**Authority — defect and this review's mandatory test gate.** The review requires “any slow test ... in the implementer's recorded runs or your own” to be a finding, and a test taking at least ten seconds fails even on a loaded host. [The repair record](log.md) explicitly records individual Python tests at 32.1, 13.9, and 6.3 seconds but exempts them as “not L1 nextest tests.” That exemption is false: these are local, noninteractive planner contracts, registered as repo-deps companions under its declared L1 tier in [scripts/Cargo.toml](../../scripts/Cargo.toml:189). Their runner does not change their verification level.

**Class:** repeated repository discovery and process work inside individual local contract tests exceeds the Level 1 execution budget. This is the execution-cost class previously encountered in R2-F1, now at different test sites.

Unedited fixtures reproduce the problem. The canonical resolved-plan suite completes its assertions successfully, but individual tests take **16.697** and **25.466 seconds**. These exceed even the loaded-host allowance. The complete affected-scope suite was also instrumented, so this inventory is not limited to the three tests already acknowledged by the repair.

| Child ID | Site | Shape tested | Suite / isolated seconds | Expected result |
|---|---|---|---|---|
| R4-F1.1 | `test_resolved_plan.SuiteOwnershipCorpusTests.test_each_tooling_trigger_selects_exactly_its_owner` | Existing 11-path tooling ownership matrix | **25.466 / 25.201** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.2 | `test_resolved_plan.AreaGroupingTests.test_every_workspace_members_area_matches_sniff` | Every real workspace member; concurrent per-member Sniff processes | **16.697 / 14.042** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.3 | `test_affected_scope.ArchiveGuardConfigurationInputTests.test_a_configuration_input_adds_no_cell_at_all` | Existing configuration-input matrix | **6.918 / 5.036** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.4 | `test_affected_scope.ArchiveGuardConfigurationInputTests.test_a_workflow_without_a_trigger_keeps_the_ordinary_attachment` | Existing workflow-attachment control; package contention exceeds ten seconds | **16.150 / 1.905** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.5 | `test_affected_scope.RealWorkspaceDocumentationOnlyTests.test_each_ownership_level_selects_nothing_and_names_its_document` | Existing documentation ownership matrix | **7.612 / 7.335** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.6 | `test_affected_scope.RealWorkspaceTestInputTests.test_each_document_the_live_test_reads_selects_it` | Existing document/read-test matrix | **5.760 / 5.750** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.7 | `test_affected_scope.RealWorkspaceTestInputTests.test_every_declared_source_input_is_read_by_its_declarer` | 105 source paths and 174 declaration/path pairs in one test | **574.050 / 577.102** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.8 | `test_affected_scope.RealWorkspaceTestInputTests.test_shipped_schema_inputs_select_each_downstream_freshness_test` | Existing shipped-schema/downstream freshness matrix | **63.243 / 64.507** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.9 | `test_affected_scope.RealWorkspaceTestInputTests.test_unread_readme_typos_schedule_nothing` | Existing unread-README matrix | **8.452 / 8.632** | Repair required: below five seconds normally; the loaded-host rule does not clear this case |
| R4-F1.10 | Remaining 702 tests in both planner suites, including new reconciliation cases | Complete unedited suites | All below five seconds; max 3.983; new reconciliation classes max 0.362 | Clean; retain this coverage |
| R4-F1.11 | Four kache contract binaries sharing the repaired fixture | All 99 tests in the test-toolkit package run | All below five seconds; fresh setup 2.731, idempotence 3.136, three wrapper spellings 1.778 | Clean; R2-F1 stays fixed |
| R4-F1.12 | Evidence-client tests marked slow in this review | Both differential-merge controls, durable-disposition inbox recovery, inbox Git creation | Package 6.972 / 5.903 / 5.656 / 5.495; isolated 0.758 / 0.516 / 0.529 / 0.541 respectively | Clean under loaded-host allowance; every package result below ten and isolated result below five |

The 577.102-second isolated measurement is the single-test unittest run including class setup; all other Python table timings use per-test callbacks. Every numbered case uses its existing fixture without input changes. Prior ownership does not exempt a discovered slow L1 test from this review.

The timing wrapper delegates to `suite_runner.run_suite`, adding only `startTest`/`stopTest` wall-clock measurements. Python unittest executes these tests serially. Host discovery through `sniff hardware --json` reports ten logical cores; observed load reached **68.19** during the overlapping initial runs. All ten-second results remain failures under the generous loaded-host allowance. Five-to-ten-second results are assessed using isolated reruns below.

**Smallest recommended repair:** remove repeated workspace/index construction, reuse immutable inputs where safe, and split matrix loops into individually discovered tests with a guard that proves every source row still has a test. The all-member area comparison should obtain the same independent Sniff evidence without spawning a whole-repository discovery per member. Preserve every case and assertion. Do not change tiers, loosen deadlines, suppress cases, or add a general test-performance framework. Check the normal planner suite and isolated cases after the repair.

### R4-F2 (high): Artifact listing limits reject a supported full recovery run

**Authority — defect and spec.** “Carry unfinished coverage forward” requires “no usable anchor means a visible full eligible fallback,” and the spec preserves full-workspace manual dispatch. The [new run-wide downloader](../../scripts/ci/artifact_dirs.py:202) and [evidence-client's hosted artifact reader](../../evidence-client/lib/src/hosted.rs:1044) both stop after ten pages of 100 artifacts. A supported full run produces more artifacts than that. The downloader cannot collect retained results, and protected ingestion cannot retain completed cell proof or certify the full fallback.

**Class:** artifact enumeration has a fixed capacity below the output of the supported number of producing jobs. This is a normal-workload capacity defect, not a request to handle arbitrary unbounded data.

The shipped command:

```bash
python3 scripts/ci/affected_scope.py --resolved-plan --event workflow_dispatch --all
```

returns a valid plan with **445 cells**, **475 estimated jobs**, and **286 executing L1 cells**. Each successfully completing L1 producer uploads JUnit, status, completion, and an observation when evidence writing is enabled. Those cells alone therefore contribute **1,144 artifacts**, before lint/check proofs, higher tiers, builds, area results, admissions, download anchors, or a rerun. Both native and WSL2 workflows contain these uploads. The control with `--event push --all` returns the same 445-cell, 286-executing-L1 shape. A full eligible fallback reaches this producer pattern; a manual full run can also leave evidence the next scoped request needs.

**Public-result reproduction:** generate those standard artifact names from the real full plan, keeping valid GitHub artifact fields, then serve ordinary 100-entry pages. Call Python's public `fetch`/`list_artifacts` and Rust's public `hosted::list_artifacts` with that same listing. Both accept the 999-entry control and refuse the complete 1,144-entry listing with `run 500 ... more than 1000 artifacts`. They also incorrectly refuse a complete listing of exactly 1,000 artifacts without requesting its terminal page. The reproduction requires no downloads, malformed metadata, or changed trust claims.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R4-F2.1 | Python `list_artifacts` → public `fetch` | 999 / 1,000 / 1,144 valid listed artifacts | 999 accepted; both larger controls refused before pattern selection | Enumerate the supported full-run inventory completely |
| R4-F2.2 | Shared action's run-wide area-audit download | Same inventory; pattern selects only audit inputs | Calls the failing reader before filtering; entire download fails even when few artifacts match | Preserve required statuses/results from a full run |
| R4-F2.3 | Shared action's retained run-record download | Same inventory; retained slice/build pattern | Same unconditional listing failure | Preserve available retained outcomes |
| R4-F2.4 | Rust public `hosted::list_artifacts` → `collect_run` | Identical page controls | 999 accepted; 1,000 and 1,144 rejected; import maps the reader error to `IngestFailure::Unlisted` | Import qualifying completed cells from the supported run |
| R4-F2.5 | Protected attempt validation/certification → `collect_run` and `read_admission` | Same inventory | Both paths enumerate through that shared reader before they can accept plan/admission; certification cannot validate the attempt | Evaluate each environment from the complete inventory |
| R4-F2.6 | Migration `HostedArtifacts::load` and historical-anchor discovery | Same inventory; shared Rust reader | Both unconditionally propagate the same listing error; no independent larger-capacity reader exists | Keep these shared-reader consumers compatible with supported run size |
| R4-F2.7 | Named downloads and current-attempt layout normalization | Existing named and zero/one/many fixtures | Clean: named downloads do not call this enumeration helper; normalization preserves directories | Preserve these separate contracts |
| R4-F2.8 | Exact-attempt job pagination | Actual full plan's 475 estimated jobs | Clean for this workload: ten 100-job pages cover the plan; job-count and identity checks remain | Do not confuse job capacity with artifact capacity or weaken identity checks |
| R4-F2.9 | `_area-ci.yml` run-wide overlay capacity comment | Compare its “full-scope run carries ~350 artifacts” estimate with the shipped full plan | Estimate is stale: L1 uploads alone can exceed 1,100 | Update the capacity explanation alongside the bound |

The first and fourth rows were executed through public functions against the same generated listing. The consumer rows follow their unconditional calls and error propagation; they do not infer success from agreement between readers. `validate_attempt` calls `collect_run` before `read_admission`, so the first error already prevents certification. Migration and historical discovery are shared-reader consumers outside the immediate new downloader, included to make the repair inventory explicit.

**Smallest recommended repair:** retain a conservative bounded enumeration, but size it for the supported full-run output and ordinary reruns, and recognize a complete terminal page/count at the boundary. Apply the same contract to the Python and Rust readers, with one realistic full-plan inventory regression per reader and the existing malformed/incomplete-listing refusals preserved. Do not silently truncate, treat the run as having no evidence, or drop full recovery. This needs no new persisted format, scheduling policy, or human decision.

## Blocked Findings

None.

## Recurrence

R4-F1 repeats the test-execution-cost class of **review-2.md, R2-F1**, at Python companion tests that the earlier Rust-fixture sweep did not measure. These are unchanged slow siblings, not a regression of the repaired kache fixture. The bounded sweep now includes both planner suites, the new reconciliation tests, the shared kache binaries, and every slow result from the evidence-client run. The old fixture finding remains verified fixed.

R4-F2 is a different class from review 1's duplicate-name identity and single-match extraction defects: it fails while enumerating a large valid inventory, before either repaired decision runs. The original required cases remain verified fixed; this is a new capacity defect.

## Input Robustness Matrix

The latest repair adds no file-format loader. Its load-bearing changes concern valid selection records and cells, rather than new caller configuration. Review checked the existing admission, artifact-binding, result/build, record, and artifact-listing boundaries, including the required-value fallback smells.

The default remains a located refusal for invalid required fields/documents, with no proof published. Missing dependent slices/build statuses instead produce unavailable outcomes and prevent dependent certification. Binding `area` and `producer_job_id` require presence but explicitly allow null. A run record may explicitly represent an unavailable plan. These exceptions do not become passing coverage.

The executed Rust run-record and Python report/binding/schema suites cover absent, null, wrong-type and empty required fields; mixed/all-invalid member maps; duplicate keys; trailing content; nullable-job fields; and version refusal. Rust's string `unwrap_or_default` is followed by required-value validation, and its optional suffix parse does not default a document field. No new permissive deserialization was introduced. R4-F2 uses valid pages and producer metadata, so adding malformed-input cases would not repair it.

## Requirement Verification and Limits

| Requirement | Verification level and evidence | Assessment |
|---|---|---|
| Shared noncanceling main queue, current-main admission, manual recheck, no schedule | Level 1 workflow contracts, including executed workflow-shell tests | Appropriate before deployment |
| Pending PR never delays planning; per-cell pass/failure/conflict decisions | Level 1 planner, qualification and public replay tests | Decision behavior verified; slow-test gate remains R4-F1 |
| Separate environment anchors, carry-forward, policy changes and reopened inheritance | Level 1 focused anchor/reconciliation tests and full resolved-plan suite | Previous selection defect repaired |
| Independent certification, shared build failures, pending inbox proof, canceled/zero-work attempts | Level 1 public evidence-client tests and synthetic-history replays | Decision coverage appropriate; full-inventory availability fails R4-F2 |
| Attempt identities, retained outputs, failure attribution and build reporting | Level 1 hosted/run-record/replay, 70 report tests, 24 download-boundary tests | Original rerun/layout findings stay fixed; inventory cap is separate |
| Explicit Windows/WSL2 seeding without schedule | Level 1 seed suite, 39 assertions passed | Appropriate |
| Live queue replacement, producer identity/start times and mixed-OS anchor advancement | Spec's post-merge observation procedure | Deployment observation, not an additional branch blocker |

No promised behavior needs a real terminal or OS keyboard events; Level 2/3 terminal testing is inapplicable. Cross-OS proof remains CI's responsibility. R2 activation and the durable run-record extension retain their already decided ownership.

## Verification Results

- `just test test-toolkit`: **586 passed, four skipped, none at or above five seconds**; includes all 288 workflow contracts and 99 kache contracts.
- `just test` in `evidence-client/`: **826 assertion passes, one skipped**, with four durations of 5.495–6.972 seconds on a loaded host. Serial isolated nextest reruns measured 0.516–0.758 seconds, clearing all four under the stated allowance. None took ten seconds.
- Canonical `suite_runner.py test_resolved_plan.py`: **130 assertion passes**. An instrumented run of that same runner identified two duration failures. This suite is **not a timing-gate pass**.
- Instrumented canonical `suite_runner.run_suite("test_affected_scope")`: **581 assertion passes in 750.045 seconds**; seven individual tests exceeded five seconds. Their isolated results and the at-least-ten-second package case leave all seven as findings. This suite is **not a timing-gate pass**.
- Focused planner verification: **45 passed**, covering every previous-ledger selection/anchor consumer. Complete suite runs confirm these cases remain discovered and executable.
- Canonical Python suites: artifact directories **24 passed**; post-merge reports **70 passed**; runner-loss/retry **94 passed**; schema **224 passed**; bindings **18 passed**; seeding **39 passed**.
- Shipped planner commands: hash and sniff source edits, both PR and push, all exit 0. Full manual-dispatch and full push controls each produce 445-cell plans with 286 executing L1 cells and 475 estimated jobs.
- Public Python `fetch`/`list_artifacts` and Rust `hosted::list_artifacts`: same valid 999-entry inventory accepted; 1,000 and 1,144 entries refused with the capacity diagnostic. The Rust reproduction was compiled against the current evidence-client library, without adding a repository test target.
- `/Users/ken/go/bin/actionlint` on six relevant workflows exits 1 with the same two previously recorded `SC2153` informational diagnostics for `COMPLETION` provided in the step environment in `_package-ci.yml`; no additional diagnostic. The executable was absent from PATH, so verification used its existing absolute location.

No workflow was dispatched, code repaired, commit created, or branch/worktree changed. Reproduction programs and logs are under `/tmp/merge-review-4-*`; the evidence needed for repair is recorded in this review rather than depending on those temporary files.

## Implementation Record Corrections

Corrected [log.md](log.md)'s statement that the listed slow Python contracts were outside the L1 time limit because they do not run under nextest. They are repo-deps L1 companion suites. A dated correction gives the manifest/registry evidence and the measured resolved-plan durations, while preserving historical assertion counts. No other verified false statement in the implementation record needed an edit. The specification body was left unchanged; only its requested `review_iterations` metadata was updated.
