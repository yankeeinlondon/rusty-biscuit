---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Rerun evidence is rejected when artifact names repeat'
  - 'R1-F2 (high): Single-artifact downloads disappear from run reports'
human_review: true
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: '2026-11-22T08:56:06-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: true
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-1.md
next: 2026-11-06-merge-triggered-os-runs/review-2.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/log.md
implemented_by: claude/opus
human_review_items:
  - 'R1-F1.10: qualification now orders two stored hosted observations of the same cell, commit and workflow run by verified attempt number (later wins), restoring the note-era rerun link; confirm this trust rule'
  - 'R1-F2: current-attempt pattern downloads add a one-day anchor artifact per job and assume it is listed immediately after upload; confirm on the first real run'
---

# Review 1

The feature is not production ready. Two defects affect ordinary scoped runs and reruns: successful retry evidence can be discarded, and a report can say a published result is missing. Both have repairs within the approved design; neither needs a human ruling.

The review covers the current working-tree implementation, including the untracked implementation files, against the revised specification and its author decisions. Concurrent archive-guard changes are present in the checkout; their plan-generation changes are treated as the implementation's starting context. This is the first review, so there are no previous finding outcomes.

## Findings

### R1-F1 (high): Rerun evidence is rejected when artifact names repeat

**Authority — defect and spec.** In the evidence-client package, [the hosted artifact reader](../../evidence-client/lib/src/hosted.rs:1233) rejects every repeated logical artifact name. A normal rerun uploads those names again. The spec requires completed cell proof from a partly failing run to remain reusable and explicitly requires verification of a retry retaining earlier outputs. Rejecting the retry's evidence prevents that behavior. The implementation log acknowledges this defect but leaves it outside the plan; that does not remove it from this review's repair scope.

**Class:** evidence identity uses a name shared across attempts instead of selecting the artifact belonging to the verified producer attempt.

The scoped retry now reruns admission and its dependents, including producers that already uploaded results. Native and WSL producers still upload unsuffixed observations, reports, completions, and command proofs. `collect_run` reads the run-wide listing through `Archives::named`, which rejects repeated names before checking their contents. Certification's separate attempt-aware status selection does not repair ingestion: reusable executed cells still need a durable qualified pass.

**Reproduction.** Use the existing `lost-runner-retry` replay through the public `collect_run`, `publish_collected`, `validate_attempt`, and `certify_attempt` APIs. Copy attempt 2's `status-alpha-L1-windows-latest/status.json` into attempt 1 and change only its result to `failure`. The replay's real envelope writer supplies the corresponding failing observation and report. Attempt 1 ingests without rejection. Attempt 2 then rejects `observation-alpha-L1-windows-latest` as “the run lists it more than once,” publishes no groups, and leaves Windows blocked with “has no durable qualified pass on main.” This models a user rerunning after a test failure, or an infrastructure loss after some evidence was uploaded.

The existing lost-runner replay passes because the Windows producer uploaded no observation in attempt 1. Other repeated observations are rejected during attempt 2, but those environments already have anchors and the test does not assert those rejections. Its passing result therefore misses the failing retry case.

**Bounded sweep.** A second temporary replay test duplicated each artifact independently in the unedited `delayed-admission` fixture. Its control has no rejections. All six executed test cells were exercised: alpha on Linux, macOS, and Windows; beta on Linux, macOS, and WSL2. Separate command-reader controls cover lint and check. Child rows group sites sharing the same reader; the repair ledger should retain these IDs.

| Instance | Site | Shape tested | Observed | Expected |
|---|---|---|---|---|
| R1-F1.1 | Native test observations, `_package-ci.yml` → `observations_of` | Repeated observation name for each native fixture cell | Observation rejected before attempt selection | Select the verified attempt's observation |
| R1-F1.2 | WSL2 observations, `_wsl-ci.yml` → `observations_of` | Repeated beta WSL2 observation name | Same rejection | Same attempt selection |
| R1-F1.3 | Native and WSL2 JUnit archives → observation report reader | Duplicate only the JUnit archive for each of the six cells | Observation rejected because its report name repeats | Resolve reports from the selected observation's producer attempt |
| R1-F1.4 | Native and WSL2 test completions → observation proof reader | Duplicate only each test completion archive | Observation rejected | Resolve the matching completion, preserving whole-cell checks |
| R1-F1.5 | Lint and check statuses → `command_of` | Duplicate only a command's status archive | Command evidence rejected | Select the verified command producer's status |
| R1-F1.6 | Lint and check completions → `command_of` | Duplicate only a command's completion archive | Command evidence rejected | Select that producer's completion |
| R1-F1.7 | Command attempt-proof archive → `command_of` / `command_proof` | Duplicate the proof archive in the passing lint-proof fixture | Command evidence rejected | Select the proof belonging to the verified producer |
| R1-F1.8 | Protected certification's area slices, producer statuses, and build statuses | Existing lost-runner and partial-rerun replays | Clean: bindings distinguish retained outputs from rerun outputs; a missing current slice is refused | Preserve these checks when fixing ingestion |
| R1-F1.9 | Resolved plan and admission selection | Existing exact-attempt tests and partial-rerun replay | Clean: attempt-qualified selection, retained-job checks, and head binding | Preserve these checks |
| R1-F1.10 | Certification and subsequent planning | Failed Windows proof followed by the passing rerun above | No durable new pass; Windows remains blocked and the earlier failure remains actionable | Make the retry evidence available to the existing qualification and retry rules |

**Recommended repair.** Extend the existing attempt-aware selection to the ingestion artifacts and their referenced members. Carry an attempt-qualified physical identity through uploads and readers, or select by verified producer binding and artifact ID. Do not silently take the newest artifact, overwrite older evidence, or weaken qualification. Add a permanent replay with an earlier published result and a successful rerun, asserting both ingestion and certification outcomes. Sweep command proofs and referenced reports/completions with the same repair; fixing observation names alone leaves the other instances broken.

### R1-F2 (high): Single-artifact downloads disappear from run reports

**Authority — spec and defect.** Under “Admission and run records,” the spec requires individual cell outcomes and planned-build stages/results when available. The reporting workflow downloads valid artifacts but then fails to read them when only one artifact matches. The same defect affects the run summary for the realistic case of a scoped plan selecting one package area.

**Class:** download consumers assume a named enclosing directory for every match, although the selected download action flattens a single match.

[The selected action's implementation](https://github.com/actions/download-artifact/blob/v7/src/download-artifact.ts) extracts directly into the requested destination whenever `artifacts.length === 1`, even with `merge-multiple: false`. In [the CI workflow](../../.github/workflows/ci.yml:2076), the summary searches only inside `ci-artifacts/ci-results-*/`. The new record downloads have the same assumption: [the slice reader](../../scripts/ci/post_merge_report.py:722) and [build reader](../../scripts/ci/post_merge_report.py:804) require `artifacts/<artifact-name>/`. A one-area run has one summary slice regardless of how many OS cells it contains. A run reusing its other proof, or failing before other uploads, can also have only one record input artifact.

**Reproduction.** Create the existing `test_post_merge_report.Scenario("full")` inputs. The named alpha slice reads successfully. Copy its members directly into a fresh destination, exactly as the action does for one match, and call `read_area_slice` with the same run, jobs, head, and plan digest. Its proof becomes null and its diagnostic says “the attempt-1 audit published no ci-results-alpha-1.” Repeat with one build-status archive: a control result of `success`, stage `publish`, becomes null result/stage with “no build-status-… was published.” The bindings and payloads are unchanged.

| Instance | Site | Shape tested | Observed | Expected |
|---|---|---|---|---|
| R1-F2.1 | Run summary's `Download this run's area result slices` and following `find` | One area's result archive; members extracted at destination root | The path expression selects no result file | Include that area's results |
| R1-F2.2 | Record's current-attempt pattern download → `read_area_slice` → cell/environment outcomes | One valid slice at destination root | `incomplete-publication`; cells unavailable | Read the published slice and its actual outcomes |
| R1-F2.3 | Same download → `build_rows` | One valid build status at destination root | Published stage/result lost | Preserve the reported build stage/result |
| R1-F2.4 | Record's retained run-wide pattern download | One matching retained slice or build status | Same flattening and directory lookup as the current-attempt path | Preserve directory identity before applying attempt checks |
| R1-F2.5 | Area audit's pattern downloads and newly added status verification | A single status is the only matching output, such as an early failed producer | Status lands at destination root; `status-*` directory verification and rollup discovery miss it | Attribute the actual producer result |
| R1-F2.6 | Admission, plan, and explicit per-cell build-status downloads | Named download with an explicitly selected fixed destination | Clean: consumers read members directly from that destination | Preserve fixed-destination behavior |
| R1-F2.7 | Rust protected ingestion/certification | Downloads selected ZIP members by artifact identity | Clean by invariant: no dependency on download-action directory layout | Preserve identity checks |

**Recommended repair.** Normalize pattern downloads into one directory per artifact, including the one-match case, before any report, binding verifier, or rollup reads them. Use artifact names/IDs to retain identity; adding an unverified root-level fallback to each reader would duplicate the workaround. Add a workflow-boundary test that exercises zero, one, and multiple matches with the selected action's actual extraction layout. Existing tests manufacture the enclosing directories and therefore cannot detect this mismatch.

## Implementation decisions (informational)

Two agents independently read the specification and implementation record. The following inventory includes decisions in `decisions_for_review` and the implementation-phase prose. These choices need no human interruption: they are already authorized, are reasonable implementation details, or have an ordinary repair recommendation above.

- Keep existing resolved-plan generations 10/11 and add optional fields in place. The plan's requested generation 8 predates the checkout's generation change. Existing readers accept the additions; older inherited coverage without probes/digests blocks certification conservatively.
- Give typed known failures origin `local`; admit exactly one legacy or typed proof representation. Both are internal representation choices consistent with an explicit nonpassing cell.
- Write `coverage-proof.json` beside the rollup result; read the skip baseline through optional inputs. An unreadable baseline invalidates the slice globally, and a clean empty selection supplies no whole-cell proof.
- Make seed environment selection eventless, show other environments as deferred, permit constraints, and reject combinations with other selection/evidence inputs. Use a frozen synthetic workspace to compare the retired schedule selection.
- Preserve a legacy check's blocked decision row without typed blocking evidence when passing Level 1 evidence already satisfies the check. Expose surviving command evidence through `CommandDecision.survivors` so typed references can be emitted.
- Refuse artifacts newer than their producer facts and multiple validating candidates. Require exact attempt names for suffixed artifacts and verified bindings for retained statuses/builds. These conservative checks should remain.
- Fail stale or unverifiable retry admission visibly, without a head or new dispatch. Perform a sparse tooling checkout before writing admission, then check out the admitted commit. The script needs to be available before it can write the record.
- Use `api-failure` for unreadable R2 anchors and `policy-uncertified` for notes/paused fallback selection.
- Warn and execute known failures again when an older pinned client lacks `blocking_evidence`; disable reuse if the present field has the wrong type. Passing evidence can still be reused during that compatibility transition.
- Fail a recheck dispatched on another branch with a main-only diagnostic. This follows the plan and gives a visible explanation.
- Use attempt-bound area slices and each area's newest slice for the advisory report. Status bindings have no area because their reusable workflow has no area input. Obtain producer identity from `job.check_run_id`; accept null identity only for the current attempt. Retained identity still requires deployment observation as the spec allows.
- Bind retry admission inside the Python retry decision helper; decline on an unreadable admission or unsupported event. Keep the final main-tip read, fence, and retry request in the workflow.
- Rerun the admission job and all dependents for scoped infrastructure retries, rather than only failed jobs. This preserves the queue-entry head check. Pull requests and positively identified full dispatches keep failed-job retries. The choice appears in the implementation prose as well as the review inventory collected here.
- Keep three workflow-shell tests Unix-only and skip the shell-stub planner wiring test on Windows. They exercise Bash on Ubuntu; their platform limits are explicit. Cross-OS evidence remains CI's responsibility.
- Route normal CI-triggered release only through a validated scoped request; keep ingestion's explicit manual recovery route. Full dispatches and invalid admissions do not authorize this route, as the plan requires.
- Return certification exit 0 after evaluating every environment, including blocked/refused results; exit 1 for an invalid scoped request and 7 for infrastructure/write errors. Treat exit 1 as a workflow notice. Require explicit `--gate-result` for the legacy plan-based form.
- Select certification artifacts by producer identity; require an area's slice for an accepted gap; compare build digests with consumer statuses. Report an anchor already at the admitted commit as unchanged without rewriting it.
- Require source digests and a minimal inherited-evidence probe for inherited certification. Allow legacy null digests in loading but block advancement when their proof cannot be verified. Trim probe builds and consumers to the cells they serve.
- Refuse to write a record for invalid admission/run/jobs/plan, but record dependent cells as unavailable for bad slices/build statuses. A missing plan is supported separately with a reason. Take nonexecuted dispositions from the plan and inherited references from the anchor; protected certification independently verifies durable coverage.
- Distinguish same-environment and shared build failures, real failed tests, unexecuted work, and incomplete publication. Classify lint failures under test failure. Count Windows build starts and retained producer starts in measured latency; exclude Linux archive builders.
- Add diagnostic/build provenance fields to records and expose request classification separately. Do not invent a replacement reason for an unexplained cancellation.
- Describe stale retry recovery without emphasizing the red admission job; document certification write-error recovery as the next scoped request because ingestion-rerun recovery was not verified.
- Put attempt-bound contracts in a separate schema README section. Advertise the Rust client's certification outcome in compatibility, while leaving the Python-only post-merge record out of the client's readable formats.

Deferred work was also checked:

- Durable R2 copies and missing-artifact records belong to the already designated OS failure reporting work. Their planned documentation is appropriate; this feature supplies the producer artifacts.
- Live main-branch queue behavior, admission timing, mixed-environment anchor advancement, retry propagation, API job identity, and artifact-listing observations remain post-merge checks explicitly permitted by the spec. R2 activation and the production client pin belong to the dependency's rollout.
- Portable executable stubs and extra JUnit/completion bindings were deferred as implementation details. However, the complete ingestion path still has to satisfy R1-F1; the repair must include referenced artifacts wherever necessary.
- Duplicate observation ingestion was deferred as pre-existing/outside the plan. It is an ordinary unblocked defect under R1-F1, so it must be repaired in this cycle.

No item warrants a separate author review or a pending ruling. No verified factual statement in the implementation log required an in-place correction.

## Verification and limits

| Requirement | Strongest evidence reviewed | Assessment |
|---|---|---|
| Current-evidence planning, failure/conflict overlays, carry-forward, seed selection | Level 1 planner/schema/qualification suites and synthetic histories | Appropriate; no interactive terminal behavior is required |
| Main-only recheck, admission and stale retry fencing, release routing | Level 1 workflow contracts, including executed workflow-shell tests | Appropriate before deployment; live observations remain post-merge |
| Independent environment certification, shared archive failure, missing/durable evidence, inherited/zero-work coverage | Level 1 public client APIs with conditional memory storage and replayed GitHub facts | Appropriate; R1-F1 exposes a missing rerun case |
| Artifact identity and partial reruns | Level 1 binding/selection tests and replay | Correct for certification bindings; incomplete for ingestion under R1-F1 |
| Failure attribution and planned-build reporting | Level 1 public record writer and CLI tests | Correct for manufactured directory layout; workflow download boundary fails R1-F2 |
| Queue replacement and actual hosted OS start times | Post-merge observation recipe | Explicitly outside branch verification; not a readiness finding |

Commands and results:

- `just test evidence-client`: 813 passed, 1 skipped; no test at or above five seconds.
- `just test repo-deps test-toolkit`: 1,733 assertions passed, 5 skipped. Five tests exceeded five seconds under load; this run was not accepted as a clean speed result without the individual rechecks below.
- Python discovery for `test_post_merge_report.py`: 70 passed; `test_artifact_binding.py`: 18 passed.
- Temporary public-API retry reproduction: observed the blocked Windows outcome described in R1-F1. The invocation ran 814 evidence-client tests, all passing, none at or above five seconds. The temporary test was removed afterward.
- Temporary artifact-by-artifact sweep: one test passed in 0.287 seconds, exercising 22 duplicate-artifact cases through `collect_run`. Temporary review probes are not part of the delivered test suite.
- Additional command sweep: one test passed in 0.100 seconds, with clean controls and duplicate-status/completion cases for both lint and check, plus the command attempt-proof archive. Its first draft failed because the manufactured check fixture lacked its required dependent list and retained an envelope bound to the original plan; the corrected command-only fixture passed. That probe-construction failure is not an implementation finding. Both temporary source edits were restored.
- Public Python slice/build reader reproductions: named-directory controls succeed; unchanged payloads in the action's single-match layout produce unavailable results.
- `/Users/ken/go/bin/actionlint` on the six reviewed workflows: only the two pre-existing `SC2153` informational reports for `COMPLETION` in `_package-ci.yml`; no new workflow syntax finding. The bare `actionlint` command was absent from PATH, so the recorded installed path was used.

The host had load averages `48.13 21.14 13.30` on 10 logical cores, confirmed with `uptime` and `sniff cpu --json`. Every slow result was below ten seconds. Each was then measured alone through `just _test` with its exact binary and test name:

| Test | Loaded package run | Individual recheck |
|---|---:|---:|
| `ci-build::archive::tests::a_real_external_dynamic_dependency_is_discovered_and_refused_when_removed` | 8.739 s | 3.568 s |
| `ci-build::archive::tests::failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` | 5.971 s | 2.826 s |
| `ci-build::archive::tests::produce_accepts_the_planned_head_and_refuses_the_merge_revision` | 5.925 s | 2.750 s |
| `kache_init_contracts::ensure_sets_up_a_fresh_qualifying_host_in_spec_order` | 5.976 s | 3.193 s |
| `kache_status_contracts::status_reports_a_kache_config_wrapper_as_active_by_name_or_path` | 6.509 s | 2.613 s |

These clear the loaded-run allowance; no slow-test finding remains. No CI workflow was dispatched, no commit was created, and no production evidence was published.

## Input robustness

The new admission, binding, slice, build-status, and run/job loaders were checked against the existing public-result matrices. Their default is a located refusal for invalid input; invalid slices/build statuses are instead attributed as unavailable to their consumers. Nullable producer/area/job facts and absent legacy probe/digest fields have explicit contracts. Tests cover absent/null/mistyped/empty fields, malformed collection members, duplicate keys, trailing content, version-first refusal, and mismatched identities. The reviewed fallback/default sites do not establish a separate realistic-input finding beyond the artifact selection and directory-layout defects above.
