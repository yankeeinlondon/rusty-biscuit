---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F5 (high): The recorded Windows L1 run still has twelve uncleared slow tests'
  - 'R2-F1 (high): Missing reports let unordered passes resolve retained test findings'
  - 'R2-F2 (low): The new fixture cache bypasses biscuit-hash'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-23T08:05:56-08:00'
spec: 2026-11-06-os-failure-reports/spec.md
implemented: true
description: 'A **feature** review of `2026-11-06-os-failure-reports/spec.md`'
feature: 2026-11-06-os-failure-reports/review-2.md
previous: 2026-11-06-os-failure-reports/review-1.md
next: 2026-11-06-os-failure-reports/review-3.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/log.md
implemented_by: claude/opus
---

# Review 2: OS failure reports

The feature is **not production ready**. Five previous findings are verified fixed. The Windows speed finding is partially fixed: nine original cases cleared the package-run limit, but twelve remain open. Two new findings concern incorrect resolution after report attachments disappear and use of the required hashing library. None needs an author decision.

## Previous Finding Verification

Read `review-1.md`, its implementation decisions, and the repair's `Finding Ledger` in `log.md` before reviewing the repairs. There is no earlier review or pending `Human rulings` section. The previous review's recommendation to stop visibly when finding history cannot be recovered is retained; it does not require another approval.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1: Incomplete evaluations leave existing reports stale | R1-F1.1–R1-F1.6: proposal, existing report, new report, complete-update control, nonactionable/stale-input controls, rehearsal | **verified fixed** | `ReportProposal::build` no longer uses the global completeness flag. `deliver` reaches existing episodes on partial proposals and requires established active findings only for a new episode. Ran the per-environment proposal, incomplete-refresh, verified-failure draft, no-finding, changed-input, ordinary-refresh tests and the two-environment rehearsal in the complete L1 suite. | None. Attribution and input-version checks remain in place. |
| R1-F2: Delivery state drops slow-test measurements and threshold history | R1-F2.1–R1-F2.6: proposal, pending and completed state, restored measurements, threshold explanation, failed-and-slow, untimed and in-memory controls | **verified fixed** | `FindingRecord::from_finding` and `to_retained` preserve `duration`. `slow_measurements_survive_the_state_and_proposal_round_trips` checks all three history projections, including failed and untimed findings. Both threshold-change tests pass, including the serialized state path; the restored finding equals the in-memory result. Reader/writer measurement validation also passes. | None of these required instances. R2-F1 separately identifies a later classification consumer that ignores retained outcome history when report bytes disappear. |
| R1-F3: Removed slow tests never become no longer applicable | R1-F3.1–R1-F3.5: failed and slow tests, cell/build controls, scoped omission; also the listed-slow and narrowed-slow twins added by repair | **verified fixed** | `Builder::retained` matches every test identity before invoking the same whole-tier listing check. Ran both removal tests, listed slow without timing, whole-cell pass, canonical build removal, and both narrowed-pass tests. Scoped omission still proves no removal. | None. |
| R1-F4: Retained build records outside the current boundary are not reread | R1-F4.1–R1-F4.6: cell indexes, typed run references, out-of-boundary reread, in-boundary discovery, no coverage credit, truncated consumer/resolution lists | **verified fixed** | Inspected typed references through proposal/state/request validation and `reread_attempt`. Tests check an additional record GET, recovered diagnostic, original citation, consulted reference version, no current failure/pass credit, later-build resolution, discovery deduplication and unavailable-record isolation. State tests count truncated lists; `a_build_whose_impacted_cells_were_truncated_is_never_proven_removed` checks the dependent removal decision. All pass in L1. | None. |
| R1-F5: The recorded Windows L1 run has uncleared slow tests | R1-F5.1–R1-F5.21: all original slow cases; R1-F5.22–R1-F5.24: evidence-client/macOS controls and repaired stale tier-filter names | **partially fixed** | Independently matched every original identity against recorded Windows package run `7bbfb568-7587-47a5-8bc0-a9a890014cef` and the twelve-case sequential run `568ebf3e-47ad-41be-8a43-80ea0877cea5`. Nine are below five seconds in the package run; twelve are not. The sequential measurements do not clear a package run without qualifying load evidence. Dead filter names are removed; tier checks find zero stranded tests. This review's evidence-client run has no slow tests. | The same twelve instances listed below; no new slow-test sibling was found in that final run. |
| R1-F6: State reconstruction loses finding history and closure suppression | R1-F6.1–R1-F6.7: open-history preservation, deleted-branch closure, episode identity, ambiguity, ordinary suppression, merged recovery, body-edit handoff | **verified fixed** | `reconstruct` discovers report PR history independently of branch refs and verifies the signed initial spec commit. Ran lost-history stop/restore, closed and merged episodes with deleted branch/state, foreign and ambiguous PRs, draft-before-comment recovery, ordinary suppression/resume, and pre-loss body-edit detection. Transport tests exercise the added PR listing and rejection paths. | None. Stopping before overwriting unrecoverable history is the previous review's permitted repair, not a new blocked decision. |

## Verification and requirement coverage

Reviewed the complete specification and current plan, initial implementation record, repair log, reporting decisions, qualification projection, run-record storage, delivery and GitHub transport, CLI wiring, workflows, documentation and the performance repairs. Existing working-tree changes were preserved.

- `just test` in `evidence-client`: **1,122 passed, two skipped, none at or above five seconds**; Nextest run `99f2b77a-47e7-4020-89cd-70dc905131b1`. The skipped tests are not claimed as passing evidence.
- `just _test test-toolkit os_failure_reports`: **four passed**, each below 0.013 seconds; run `4ad8e77e-94b5-4aae-b664-2fc1fb2aeede`. These check default-branch execution, credential scope, authority/compatibility gates and token timing.
- `just check-tier-coverage evidence-client` and `just check-tier-coverage scripts`: **zero stranded tests**. Checked the consolidated L1 module declarations and package feature/target declarations as well.
- Temporary in-process public-API probe: sixteen combinations of environment, finding kind, attachment availability and explicit retry. Final run `acd6d179-6366-4647-9411-317d3dfb118e`, **0.076 seconds**, reproduced R2-F1 and checked its state/rendering consumers and cell-conflict control. The probe asserts the observed defects, so its pass is reproduction evidence, not acceptance coverage. An initial probe had an invalid retry fixture; the final probe includes both linked observations in the collection. Restored the original test file byte for byte afterward.
- Read the complete final Windows package and sequential-run logs rather than treating the repair ledger as evidence. No additional Windows run was needed to establish the already recorded, explicitly uncleared speed gate.

| User-facing requirement | Strongest relevant verification reviewed | Assessment |
| --- | --- | --- |
| Exact failing test identity; compile failure without an invented test; Linux build blocking WSL2 | L1 public evaluation with stored attempts, canonical plans and structured reports | Implemented; ordinary fixture cases pass. |
| Retry ordering, unordered conflict, late attempts and missed notifications | L1 shared-verifier and reconciliation cases | Ordinary cases pass; R2-F1 adds the missing attachment-loss combination. |
| Partial reads and incomplete ingestion remain visible without hiding verified findings | L1 evaluation, proposal, delivery and two-environment rehearsal | Previous publication defect repaired. |
| Slow successes and failures, absolute threshold, policy changes, removed tests and expired evidence | L1 threshold/JUnit readers and public evaluation/state round trips | Previous persistence/removal defects repaired; unordered timing after attachment loss remains R2-F1. |
| Canonical required coverage, inherited certification and accepted gaps | L1 public evaluation and certification fixtures | Empty scope and accepted gaps do not become green; inherited proof requires verification. |
| Safe diagnostics and bounded reports | L1 renderer, malformed input and whole-proposal safety tests | Reviewed controls for terminal sequences, markup, mentions, credentials, excerpt bounds and generated links. |
| One report per environment; retries and concurrent writes; human ownership; closure, resume and merge | L1 fake forge, temporary repository, transport and rehearsal | Required local acceptance level is present; previous recovery defects repaired. |
| Trusted workflow, source attribution, read-only bucket access and advisory publication | L1 CLI/transport tests and workflow contracts plus source inspection | No added blocking merge job, test dispatch or bucket-writing reporter capability. |
| Replay, preview, regenerated reports and deployment setup | L1 CLI wiring and documentation inspection | Live R2 preview, App setup, client pin and enablement remain the deployment prerequisites already accepted in review 1. |

These are report decisions and service writes, not keyboard or terminal-emulator behavior; the spec explicitly requests fixture/fake-service verification for local acceptance. No L2 or L3 requirement is substituted with manufactured terminal bytes. Cross-OS certification itself is not a readiness finding; the recorded Windows speed failures are.

## Unblocked Findings

### R1-F5 (high): The recorded Windows L1 run still has twelve uncleared slow tests

**Authority — review readiness rule:** An L1 test at or above five seconds fails the speed gate. A package-run result between five and ten seconds can be cleared by an individual result below five seconds only with the required loaded-host evidence. The repair explicitly records that load was not sampled during its final package run and does not claim that allowance.

**Defect class:** Package-level resource contention still pushes otherwise faster individual tests over the L1 execution budget.

This is a partial repair of the original finding, not a new cross-OS requirement. The final Windows package run contains exactly twelve slow results. Its exit zero and 1,145 Nextest passes do not make the speed gate green. The later sequential run puts these twelve below five seconds but does not establish the missing load prerequisite for the package measurement. Earlier load measurements describe an earlier run and cannot be transferred to the final run.

The complete original inventory follows. All rows have the same expected result: below five seconds in the package run, or clearance under the specified loaded-host rule with the required measurements. Times come from Windows archive runs `7bbfb568-7587-47a5-8bc0-a9a890014cef` (package) and `568ebf3e-47ad-41be-8a43-80ea0877cea5` (sequential). A dash means that the final twelve-case sequential run did not include that already-fast row.

| Child ID | Binary and exact test | Package seconds | Sequential seconds | Outcome |
| --- | --- | --- | --- | --- |
| R1-F5.1 | `repo-deps::ci-push parity::a_blocked_strict_failure_publishes_its_note_but_ci_reruns_the_cell` | 5.926 | 4.152 | Unresolved |
| R1-F5.2 | `repo-deps::ci-push parity::a_branch_creating_push_records_the_remote_main_tip_and_says_so` | 5.873 | 2.713 | Unresolved |
| R1-F5.3 | `repo-deps::ci-push parity::a_broken_python3_hands_the_fallback_to_every_helper_and_the_gates` | 5.999 | 2.905 | Unresolved |
| R1-F5.4 | `repo-deps::ci-push parity::a_complete_warn_failure_publishes_its_note` | 4.968 | — | Verified fixed |
| R1-F5.5 | `repo-deps::ci-push parity::a_docs_only_follow_up_skips_the_cells_prior_evidence_covers` | 5.010 | 2.878 | Unresolved |
| R1-F5.6 | `repo-deps::ci-push parity::a_failed_validation_note_publication_keeps_the_durable_reports` | 4.509 | — | Verified fixed |
| R1-F5.7 | `repo-deps::ci-push parity::a_published_receipt_names_retained_readable_reports` | 4.768 | — | Verified fixed |
| R1-F5.8 | `repo-deps::ci-push parity::a_record_in_the_default_store_binds_a_fresh_session` | 4.763 | — | Verified fixed |
| R1-F5.9 | `repo-deps::ci-push parity::a_recipe_gate_failure_records_a_complete_failure` | 5.453 | 2.780 | Unresolved |
| R1-F5.10 | `repo-deps::ci-push parity::a_rerun_cells_newest_pass_supersedes_its_prior_failure` | 4.657 | — | Verified fixed |
| R1-F5.11 | `repo-deps::ci-push parity::a_stacked_pull_request_records_its_target_tip_as_the_receipt_base` | 6.155 | 3.120 | Unresolved |
| R1-F5.12 | `repo-deps::ci-push parity::an_advanced_non_main_target_publishes_exact_receipts` | 5.903 | 3.199 | Unresolved |
| R1-F5.13 | `repo-deps::ci-push parity::an_advanced_non_main_target_reuses_prior_cells_and_publishes_exact_receipts` | 5.564 | 3.115 | Unresolved |
| R1-F5.14 | `repo-deps::ci-push parity::seeded_evidence_is_what_a_hook_push_records` | 5.976 | 3.355 | Unresolved |
| R1-F5.15 | `repo-deps::bin/ci-build archive::tests::the_canonical_l1_recipe_runs_the_fixture_archive_without_rebuilding_it` | 3.585 | — | Verified fixed |
| R1-F5.16 | `repo-deps::bin/ci-build archive::tests::failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` | 6.606 | 4.076 | Unresolved |
| R1-F5.17 | `repo-deps::bin/ci-build archive::tests::the_canonical_headless_web_recipe_runs_the_fixture_archive_without_rebuilding_it` | 3.686 | — | Verified fixed |
| R1-F5.18 | `repo-deps::bin/ci-build archive::tests::the_canonical_l2_recipe_runs_the_fixture_archive_without_rebuilding_it` | 3.714 | — | Verified fixed |
| R1-F5.19 | `repo-deps::bin/ci-build archive::tests::produce_accepts_the_planned_head_and_refuses_the_merge_revision` | 6.803 | 3.459 | Unresolved |
| R1-F5.20 | `repo-deps::bin/feature-attribution tests::a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` | 3.806 | — | Verified fixed |
| R1-F5.21 | `repo-deps::bin/feature-attribution tests::a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` | 5.421 | 3.902 | Unresolved |

R1-F5.22 is clean: this review's 1,122-test evidence-client run has no result at or above five seconds. R1-F5.23 remains the recorded clean macOS control: the repair's 1,160-test repo-deps run has no slow result. R1-F5.24 is clean: the two nonexistent names are gone from the fixture-compilation group and both reviewed areas have no stranded tier tests.

The repair narrowed process startup costs and improved nine cases. Finish the remaining twelve without dropping assertions, renaming tiers, ignoring tests, or increasing timeouts. Measure actual contention while rerunning the package; reduce redundant helper/process work, or use a measured nextest resource group if that addresses the shared bottleneck. The required instances remain R1-F5.1, .2, .3, .5, .9, .11, .12, .13, .14, .16, .19 and .21.

### R2-F1 (high): Missing reports let unordered passes resolve retained test findings

**Authority — spec, Resolution and history:** “strict descendant commits and valid explicit retry links can supersede attempts; timestamps and upload order cannot” and “Unordered pass/fail attempts remain a visible conflict.” The slow-test policy likewise says unordered measurements on opposite sides of the threshold keep the finding open. The evidence rules require decisions depending on missing bytes to remain unverified and validated failure metadata to survive loss of diagnostic bytes.

**Defect class:** A resolution decision discards a retained observation's known outcome when its diagnostic attachment becomes unavailable, then mistakes the remaining positive evidence for supersession.

In evidence-client, [`Builder::test_state`](../../evidence-client/lib/src/failure_reports/reconcile.rs:1107) leaves a failed observation out of the test frontier if its report is missing. [`Builder::test_findings`](../../evidence-client/lib/src/failure_reports/reconcile.rs:1238) then resolves the retained named failure from the surviving passing entry, without proving that the pass supersedes its previous failure. [`Builder::slow`](../../evidence-client/lib/src/failure_reports/reconcile.rs:1312) similarly compares only measurements recovered from current report bytes; if the old slow report is gone, any remaining fast measurement resolves the retained slow finding. The repaired state correctly retains the old measurement and citation, but these terminal decisions do not use them to guard resolution.

Realistic input: an open report survives long enough for its old JUnit attachment to expire or become unavailable, then another run or host submits a pass at the same unchanged `main` commit without an explicit retry link. The spec permits those unordered observations. Their arrival must not resolve the previous finding merely because its diagnostic bytes disappeared.

Reproduction through `EvidenceClient::evaluate_failure_report`:

1. Use the existing `world`, `admit`, `alpha_plan`, `observation`, `publish` and `junit` fixtures. Admit run 900 at C3. Publish `alpha::alpha / tests::broken` as a failing 0.2-second observation, or a passing seven-second observation against the five-second threshold.
2. Evaluate and retain the real finding through `FindingRecord`, `DeliveryState::to_bytes`, `DeliveryState::parse` and `retained`, including the original cell-index source.
3. Publish a second 0.2-second pass at C3. Include both observations in the collection; omit `retry_of` for the unordered case.
4. Remove only the original report blob, leaving its cell record and the retained finding intact. Reevaluate.

The named failure and slow finding both become `Resolved`. With the same old blob present they are correctly `Conflicting` and `Slow`. With an explicit retry link they correctly resolve in either attachment state. Every combination was exercised for both Windows and WSL2. The incorrect result also survives the next state round trip and appears in the report comment's Resolved section.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Named-failure frontier and resolution, both environments | Old failing report missing; same-commit pass unordered | Named finding resolved | Keep named finding unverified unless sufficient evidence establishes the conflict; never resolve from an unordered pass |
| R2-F1.2 | Slow classification, both environments | Old seven-second report missing; same-commit 0.2-second pass unordered | Slow finding resolved | Keep it open/unverified until an ordered qualifying measurement or policy decision clears it |
| R2-F1.3 | Named-failure control, both environments | Both reports available; pass unordered | Conflicting | Conflicting; clean |
| R2-F1.4 | Slow control, both environments | Both reports available; fast observation unordered | Slow, with unordered-measurement explanation | Slow; clean |
| R2-F1.5 | Named-failure ordered controls, both environments | Explicit retry; old report available and missing | Resolved in both shapes | Resolved; clean |
| R2-F1.6 | Slow ordered controls, both environments | Explicit retry; old report available and missing | Resolved in both shapes | Resolved; clean |
| R2-F1.7 | Cell-failure decision, both environments | Same missing failed report and unordered pass | Cell finding remains conflicting | Preserve the cell conflict; clean. The cell frontier retains the verified failure metadata. |
| R2-F1.8 | Build-failure decision | Diagnostic is part of the digest-bound run record, not the detachable JUnit blob | JUnit loss cannot remove its compile-failure row; retained resolution checks every cited attempt's ordering | Clean by the run-record contract and `ordered_after` guard; unavailable retained record and later-build controls pass in L1 |
| R2-F1.9 | Test-removal decision | Missing report with unordered cell failure, or no whole-tier listing proof | Failure frontier/listing requirements prevent removal | Clean by `removed`: every whole-tier frontier member must pass and supply a verified listing omitting the identity |
| R2-F1.10 | State projection after classification, both environments | Persist the incorrectly resolved named/slow finding | Incorrect resolution survives serialization | Persist an unresolved status until resolution is established; affected consumer, not a second serialization omission |
| R2-F1.11 | Comment rendering after classification, both environments | Render the same result | Named/slow finding appears in Resolved | Show it as unresolved/unverified; affected consumer, no renderer workaround needed |

Existing no-pass retention controls also pass: a named failure whose report expired remains unverified beside its cell failure, and a listed slow test without a measurement remains unverified. The defect is the interaction with an unordered positive observation, not attachment loss alone.

Recommend the smallest repair at the two resolution decisions: before clearing a retained test finding, use the existing shared ordering rule against the retained adverse observation and relevant verified observations. If its report cannot be reread and no qualifying supersession or threshold reclassification is established, retain an unverified finding with its original evidence references. Do not invent a test failure from an anonymous cell failure, introduce a second ordering policy, or make every missing attachment prevent independent valid resolutions. Add focused L1 public-result cases for failure and slowness, including the ordinary unordered and explicit-retry controls above.

### R2-F2 (low): The new fixture cache bypasses biscuit-hash

**Authority — spec, Workflow permissions and implementation boundaries:** “Use … `biscuit-hash` for any new hashing.” The repository instructions make the same requirement without excluding fixture code.

The new [`repository_template`](../../scripts/ci-push/integration/evidence_fixture.rs:197) helper in package `repo-deps` fingerprints the test binary, interpreter and source files using `std::collections::hash_map::DefaultHasher`. This is a new explicit cache fingerprint, rather than a collection's incidental internal hashing. `biscuit-hash` is already enabled for this test target.

Use the existing `biscuit-hash` byte or streaming hash API for that fingerprint, keeping the current inputs and template layout. No new cache abstraction or synthetic test matrix is needed. Inspected the new reporting, transport and performance-repair hashing sites; the report code already uses `biscuit-hash`, and this is the one explicit standard-hasher cache fingerprint found within the change.

## Blocked Findings

None. All three findings can be repaired within the specification and existing decisions. The live deployment prerequisites remain separate and do not create a new human stop or readiness finding.

## Recurrence

- **R1-F5 repeats review-1.md, R1-F5:** twelve original instances remain, rather than a new slow-test sibling or a regression introduced by the repair. The earlier fix did sweep all three affected binaries; the incomplete part is clearing their measured package-level contention. This review preserves their original child IDs.
- **R2-F1 is a newly found consumer sibling of review-1.md, R1-F2's retained-history problem.** The earlier repair fixed every required serialization instance and correctly restores the old measurement. It checked the threshold-change consumer, but did not sweep resolution against an unordered positive observation after attachment loss. That consumer omission is separate from the verified serialization repair. This review sweeps both named-failure and slow resolution, their cell/build/removal siblings, and the state/rendering consumers. It does not reclassify R1-F2 as partially repaired.

The recommendation stays bounded: preserve an unverified entry when the existing evidence cannot justify clearing it. It does not require a new recovery format or an expanding set of synthetic payload defenses.

## Input robustness review

The changed readers cover strict JSON documents, the Nextest TOML configuration and Nextest JUnit XML. The default outcome is a located error or explicitly unverified evidence, with no passing credit inferred from invalid input. Deliberate exceptions remain explicit: nullable state members represent no value; missing or unusable JUnit duration means unknown timing while the outcome remains usable; legitimate empty collections remain empty.

Reviewed and ran the shared JSON document-loader tests, state/proposal malformed-field tests, typed retained-source tests, measurement reader/writer tests, run-record contracts, threshold cases and JUnit cases. The state/proposal fields use the shared required/nullable validators; they do not rely on serde's absent/null conflation. The new `duration` field rejects absence and wrong types, accepts explicit null as no measurement, validates finite nonnegative seconds, and retains threshold blob/commit identity. Typed source collections reject invalid elements rather than filtering them out.

Document-loader tests cover duplicate JSON keys and trailing bytes; TOML cases cover both supported threshold forms, duplicate declarations and malformed content; JUnit cases cover truncation, duplicate identities/attributes, invalid nesting and trailing content. Grepped the changed readers for `serde(default)`, `Option`, `filter_map`, `unwrap_or_default()` and swallowed `.ok()` parses. The deliberate duration parse is consistent with the input contract. R2-F1 is a semantic resolution defect after successful loading, not another malformed-field case.

## Implementation record accuracy

The repair log accurately calls its result partial and explicitly leaves the twelve final Windows timing cases unresolved. The dated repair note in `implementation-log.md` correctly supersedes its earlier global-completeness and state-recovery descriptions. No additional behavioral statement in those two records was verified false during this review, so no record correction was necessary. The specification's decisions were left intact.
