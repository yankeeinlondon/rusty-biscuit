---
$schema: feature-review.yaml
ready: false
findings:
  - 'R2-F1 (high): Legacy hook submissions cannot carry maintenance evidence'
  - 'R2-F2 (high): Hook captures discard planned reader filters'
  - 'R2-F3 (low): Current documentation still describes 14 sweep cases'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: true
created: 2026-11-27T02:42:00-08:00
spec: 2026-11-17-too-much-work/spec.md
implemented: true
description: A **fix** review of `2026-11-17-too-much-work/spec.md`
fix: 2026-11-17-too-much-work/review-2.md
previous: 2026-11-17-too-much-work/review-1.md
next: 2026-11-17-too-much-work/review-3.md
log: '/Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/log.md'
implemented_by: claude/opus
---

# Review 2

The fix is not production ready. The previous review's concrete failing cases are repaired, including the active evidence reader and hosted Bash proof. Two newly checked hook scenarios still prevent reuse of passing work: legacy publication, and a plan selecting specific reader tests. Current documentation also needs its case counts updated. None needs a human decision.

## Previous Finding Verification

I read `review-1.md` and the repair log's Finding Ledger before examining the repair. There are no earlier human rulings or blocked findings to reopen. The outcomes below concern the required instances actually enumerated in that review and ledger; the newly found siblings are identified separately below.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1: CDPATH can defeat protection of active build directories | R1-F1.1–R1-F1.7: relative root, relative Cargo target, candidate resolution, absolute controls, bare relative scan, Linux launcher, other path captures | **verified fixed** | All three deletion-authorizing captures clear `CDPATH`; both launcher captures do likewise. The actual 16-case runner passes under Apple Bash and the PATH-selected Bash, including both new orphan-protection cases. Details below. | Nothing from the enumerated instances. |
| R1-F2: Active evidence readers reject the new maintenance contract | R1-F2.1–R1-F2.12 and R1-F2.S1–R1-F2.S10: both readers, hosted proof, CLI, local projection, inbox, mixed reports, Rust recording, platform metadata, remaining consumers | **verified fixed** | Six actual planner-output-to-reader CLI runs now exit 0. Active hosted Ubuntu/WSL2 and hook companion-only/mixed tests pass; malformed proofs remain refused. Each ledger instance is checked below. | New siblings R2-F1 and R2-F2 extend the sweep to legacy publication and narrowed hook capture. They are not regressions of the original version-13 whole-tier reproductions. |
| R1-F3: Invalid maintenance ownership claims still produce runnable plans | R1-F3.1–R1-F3.10: valid, missing, wrong, duplicate and unknown claims; compiled registration; deleted inputs; ordinary companions; entry points | **verified fixed** | Planning now invokes the existing ownership audit before selection. Public scope tests cover the invalid claims in normal/full/release modes; the shipped CLI refusal test checks that no plan is written. Real-manifest validation and valid real-repository plans pass. | Nothing from the enumerated instances. |

### Instance verification

These checks include clean controls; an unchanged implementation claim was not used as its own evidence.

| Ledger instances | Evidence checked |
| --- | --- |
| R1-F1.1, R1-F1.2 | `orphan_cdpath_relative_root` and `orphan_cdpath_relative_target` execute the real script, preserve the tagged active directories and artifacts, and remove the unrelated stale candidate. Both shells pass. |
| R1-F1.3, R1-F1.4, R1-F1.5 | The target case covers `.`, bare `scan`, and absolute scan paths; all three path captures in `scripts/sweep.sh` clear `CDPATH` before comparing identities and deleting. |
| R1-F1.6 | Both path substitutions in `scripts/linux-cargo-sweep.sh` clear `CDPATH`; the resulting launcher path cannot contain `cd`'s extra output. |
| R1-F1.7 | Fixture captures already clear it; the planner launcher unsets it. The remaining cited helper capture reads stderr rather than a deletion-authorizing path. |
| R1-F2.1, R1-F2.2, R1-F2.3, R1-F2.4 | Actual PR, push, mixed justfile, and ordinary-source version-13 plans pass `evidence-client inputs`. The public planner-to-reader test also checks native/profile-free WSL2 Bash requirements, mixed Cargo profiles, and the independent governed Cargo gap. |
| R1-F2.5, R1-F2.6, R1-F2.7, R1-F2.8 | Actual version-12 PR/push controls pass. Syntax and Cargo controls retain their distinct mode/profile rules; reporting uses the shared mode rule. Python schema/completion tests pass. |
| R1-F2.9, R1-F2.10 | Hosted end-to-end tests publish and qualify toolchain-free Ubuntu/WSL2 proofs. Wrong OS, wrong WSL2 status, dirty checkout, changed selection/cases, missing proof/listing, and toolchain-free Cargo proofs are refused. Mixed Cargo proofs and syntax release-readiness controls remain distinct. |
| R1-F2.11, R1-F2.12 | The declared L1 planner-to-reader test exercises both generations; active hosted emit/publish/qualify and active whole-tier hook record/project/capture/inbox/qualify tests pass. The additional legacy/narrowed cases are the new findings below. |
| R1-F2.S1 | CLI flags for Rust facts are an all-or-none group; the Bash-only hosted capture no longer requires irrelevant flags. CLI hosted tests pass. |
| R1-F2.S2 | Public hook projection copies case results/listings; mixed cells additionally project their JUnit reports. Both active hook controls pass. |
| R1-F2.S3 | Capture derives WSL2's required mode using the cell's companion-only flag; native Bash capture is permitted while Cargo archive requirements remain. |
| R1-F2.S4 | The inbox's proof projection handles absent Rust/build/target fields together; toolchain-free proof and active inbox tests pass. |
| R1-F2.S5 | Active companion-only and mixed hook submissions pass prepare, read-back, and qualification. Strict case-member refusal tests pass. Legacy submission is a newly checked sibling, R2-F1. |
| R1-F2.S6 | Rollup and push document projections consume identities/status, while promotion, anchors, release, and retention use the shared evidence contracts/verifier. No independent requirement for Rust fields remains at these consumers. |
| R1-F2.S7 | Rust receipt recording preserves mixed JUnit paths in `cargo_reports`; Rust, Python, and TypeScript adapters consume and remove this receipt-only field. The active mixed hook test verifies both report citations and combined counts. |
| R1-F2.S8 | `ci-push` calls Rust `staged::record_cells` through its bucket adapter, rather than the Python recorder. Companion-only staging and missing-results tests exercise the Rust public recorder. |
| R1-F2.S9 | Windows receipt metadata now reads the client build number and maps Windows 10/11, rather than omitting the release. I inspected the implementation; I did not independently rerun the recorded Windows cross-check. Cross-OS evidence is not a readiness gate here. |
| R1-F2.S10 | The hook still requires real local Rust/nextest facts and fails rather than fabricating them. This accepted developer-host prerequisite is unchanged. |
| R1-F3.1, R1-F3.2, R1-F3.3, R1-F3.4 | Valid owner-only claims plan successfully; missing, wrong-owner, and duplicate claims refuse through the public scope API in every covered planning mode. |
| R1-F3.5, R1-F3.6, R1-F3.7 | Scope calls `ownership_problems`, which reuses `validate_suite_registry`. Compiled registration invariants and unknown-suite policy errors remain enforced. |
| R1-F3.8 | Public selection tests cover removed/renamed bound inputs and report the missing path. Historical snapshots without a registration record retain conservative broad ownership. |
| R1-F3.9 | Ordinary companions now undergo the same owner audit; the repository-manifest test reads actual claims. Both newly claimed Python suites are present in `scripts/Cargo.toml`. |
| R1-F3.10 | Normal, full, release, and anchored selection reach the shared scope boundary; CLI wiring checks refusal before output. Published selection reuse binds planner implementation and head tree. Finished-plan projections do not independently calculate ownership. |

## Unblocked Findings

### R2-F1 (high): Legacy hook submissions cannot carry maintenance evidence

**Authority: spec.** “Reuse qualifying proof within each environment” and “Both local and hosted runners execute the work described by the same plan” apply before attempt-proof activation as well as afterward. A passing maintenance run under the supported version-12/legacy path cannot be submitted to the public inbox. This affects an ordinary script-only push, or a mixed script/Rust push, when the evidence authority is R2 but the pinned client has not activated version 13.

**Defect class:** an evidence transport requires a newer generation's reference even when its producer correctly writes the supported older generation.

In the evidence-client package, [`payload::observation`](../../evidence-client/lib/src/inbox/payload.rs#L317), which validates public test reports, requires a case listing cited by `manifest.attempt_proofs` whenever a hook observation reports maintenance cases. Legacy capture intentionally writes version-1 cell records without that map. [`prepare_with_listings`](../../evidence-client/lib/src/inbox.rs#L228) cannot supply the missing reference: the hook's listings map contains nextest listings, and attempt-proof attachments are collected only from version-2 records. Copying the case file into the public staging directory does not bind it into a legacy submission.

I reused the repaired end-to-end hook fixture, changed its plan from version 13 to 12 (removing the three reporting-only arrays), and selected `ProofWrites::Legacy`. The public recorder, projection, adaptation, and capture all completed. Public inbox preparation then refused both tests with:

```text
the case results of queue/L1 need the case listing
companions/L1/queue/companions-expected.json,
cited by the observation's attempt proof
```

The diagnostic tests were compiled through the existing declared L1 target and run with `just test a_hook_recorded_`; both failed at inbox preparation in about 0.18 seconds. Their source changes were restored. The original active controls pass.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Hook capture → inbox, companion-only | Version 12, legacy writes, complete passing cases | Inbox refuses the absent attempt-proof listing reference | Submit and qualify on the executing environment under legacy rules |
| R2-F1.2 | Hook capture → inbox, mixed | Same generation/writes, passing JUnit plus cases | Same refusal | Preserve both report kinds and submit under legacy rules |
| R2-F1.3 | Active hook transport, both cell forms | Version 13, attempt-proof writes | Both public end-to-end controls pass | Clean control |
| R2-F1.4 | Hosted legacy producer, both cell forms | Version-12 public hosted emission tests | Emits case reports and its own observation-level listing digest; mixed emission retains nextest provenance | Clean: hosted envelopes have their own listing binding and do not use the hook-only fallback |
| R2-F1.5 | Legacy qualification decision | Version-12 maintenance observations with matching environment/input identity | Public maintenance reuse tests accept; wrong environment/changed inputs refuse | Clean: legacy qualification itself does not require an attempt proof |
| R2-F1.6 | Submission preparation/read-back/ingestion | Hook record generation determines manifest generation; all validate through the same payload reader | No alternate legacy case-listing binding exists | Repair the shared public contract, so prepare and subsequent reads agree |

**Recommended repair:** carry and validate the exact case listing through the legacy hook submission using an explicit binding supported by that generation. Keep the strict public case/result validation and per-environment identity checks. Do not activate attempt-proof writes early, fabricate a proof, bypass payload validation, or disable legacy reuse. Extend the end-to-end tests across both write generations and both cell forms. This is a bounded transport repair, not a request for another evidence system.

### R2-F2 (high): Hook captures discard planned reader filters

**Authority: spec and defect.** The spec requires “carrying narrowed selection unchanged through execution,” preserving filters through the producer handoff, and reusing qualifying per-environment evidence. A realistic `justfile` change produces narrowed reader cells. In the repo-deps package, [`begin`](../../scripts/ci-push/capture.rs#L112), which starts the pre-push run's evidence capture, always supplies `filter: None`, even when those cells have `test_filter`. The resulting proof describes a different selection and cannot establish the planned passing work.

**Defect class:** a run-wide default replaces a cell's actual planned selection before evidence is recorded and qualified.

The evidence-client package's [`capture::begin`](../../evidence-client/lib/src/recording/capture.rs#L284) correctly marks that mismatch as smoke-only. Its finish step records `document.filter` in each test proof; [`test_refusal`](../../evidence-client/lib/src/qualification/execution.rs#L292), the execution verifier, correctly rejects a filter different from the planned cell. Thus changing the verifier to accept the inaccurate proof would weaken the contract rather than fix the producer.

The active hook fixture currently covers a mixed whole-tier cell only. I added a valid narrowed binary filter to its mixed cell and matching reporting requirement, retaining the hook's actual `filter: None` capture request. `just test a_hook_recorded_` then failed the mixed test's `finished.reusable` assertion in 0.299 seconds, while the unchanged companion-only whole-tier control passed in 0.309 seconds. The run had no missing companion evidence (`unproved` was empty); the capture's filter comparison supplies the smoke-only reason. I restored the diagnostic source edit. I did not claim this diagnostic reached the later qualification rejection; that rejection follows directly from the proof filter written by finish and the verifier's explicit comparison. This reproduction and the actual justfile plan establish the following sweep:

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F2.1 | Hook mixed reader/maintenance capture | Active plan with `test_filter: binary_id(queue::l1)`, passing nextest and cases | Capture's selection differs from the planned cell; run is not reusable | Capture and qualify the exact planned selection |
| R2-F2.2 | Hook ordinary narrowed reader capture | The same unconditional request handles document-only narrowed cells | By the same enforced comparison, any non-null planned filter differs from `None` | Retain that cell's filter; the defect also affects this existing caller |
| R2-F2.3 | Hook capture with several cells | A normal plan may contain whole-tier companions and one or more narrowed readers | One run-wide `None` cannot represent the individual selections | Bind selections per cell, or use captures grouped by compatible selection |
| R2-F2.4 | Hook whole-tier control | Active companion-only and mixed plans without a filter | Original public end-to-end tests pass | Clean control |
| R2-F2.5 | Hosted package producer | `_package-ci.yml` passes `TEST_FILTER` to `capture begin --filter` and the planned filter to execution | Explicit handoff preserves the value | Clean by the direct forwarding invariant |
| R2-F2.6 | Hosted WSL2 producer | `_wsl-ci.yml` forwards the row's filter in capture selection | Same direct forwarding | Clean |
| R2-F2.7 | Cross-check producer | `capture_args` in `scripts/cross-check.sh` forwards nonempty `capture_filter` | Same direct forwarding | Clean |
| R2-F2.8 | Capture finish → execution verifier | Proof selection is the captured filter; qualifier compares it to the planned cell | Mismatch is refused, not credited | Clean safety behavior; repair the hook producer |

**Recommended repair:** preserve the actual selection for each captured cell. The hook can run several differently narrowed cells, so copying one arbitrary filter into the existing shared request is insufficient. Use per-cell selection bindings or separate captures for compatible selections, and keep invocation/listing evidence tied to those bindings. Add public hook tests for a narrowed reader alone and beside maintenance/whole-tier work, then qualify their emitted proofs. No public product behavior or new scope decision is needed.

### R2-F3 (low): Current documentation still describes 14 sweep cases

**Authority: defect.** The current registration and executable runner contain 16 cases, including the two new active-directory protection cases, but current documentation and the repo skill still say 14. This is documentation drift from the repair, not a request to change the historical measurements in the implementation record.

Update these current descriptions together:

- `docs/cicd/test-inputs.md:320` and `:348`: plan examples and registration example.
- `docs/topics/ci-cd.md:1485` and `:1507`: maintenance overview and PR execution table.
- `.claude/skills/rust-devops/ci-cd.md:243`: agent guidance for the registered suite.

Prefer describing the registered case set without duplicating a count where the count does not help the reader. Historical 14-case timing samples and saved before/after records remain historical evidence and should not be rewritten as 16-case measurements.

## Blocked Findings

None. Every finding has a recommended repair within the existing decisions. No human ruling or subsequent spec is a prerequisite.

## Recurrence

R2-F1 and R2-F2 are newly found siblings of the producer/consumer disagreement reported as **review-1.md, R1-F2, “Active evidence readers reject the new maintenance contract.”** The repaired original reporting-reader and hosted-proof cases pass. These are not unchanged original failures.

The expanded repair swept active whole-tier hook publication but did not test legacy hook publication or a hook capture containing a narrowed reader. Its local evidence sweep should have included both activation states and every planned selection shape through record, projection, capture, inbox, and qualification. This review checks those boundaries and lists the clean hosted/cross-check siblings alongside the failing hook paths. Neither finding asks for adversarial input handling or a stronger contract than the spec states.

## Verification and requirement coverage

The required verification level is **Level 1**: public API calls, real CLI handoffs, isolated subprocesses, and filesystem effects. This spec has no terminal-emulator rendering or OS-keyboard promise requiring Level 2 or Level 3. Changed consolidated test files are declared in their L1 `main.rs` modules; the executed nextest listings confirm selection by a live tier.

| Requirement | Verification | Assessment |
| --- | --- | --- |
| Focused maintenance selection; broad Rust/CI counterexamples; mixed union; deletion/rename; full/release modes; ownership refusals | ci-planner `just test maintenance policy plan_generations wiring`: 223 passed, none at or above 5 seconds | Pass |
| Actual planner output accepted by evidence reader | Six shipped-CLI select → inputs runs: PR13, push13, mixed13, source13, PR12, push12; all commands exit 0 | Original reporting defect fixed; sweep-only PR has 3 cells/0 builds, push 4 cells/0 builds |
| Active contracts, recorder, inbox, capture, malformed shapes | evidence-client focused contract/inbox/capture run: 152 passed, none at or above 5 seconds | Pass for existing cases |
| Hosted platform proof, case listing, legacy maintenance recording, reporting generations | evidence-client `just test hosted:: maintenance_evidence:: plan_generations::`: 105 passed, none at or above 5 seconds | Pass; active Ubuntu/WSL2 qualify through the public store/verifier |
| Active whole-tier hook publication | Restored `just test a_hook_recorded_`: both controls pass | Pass; new legacy/narrowed diagnostics expose the gaps above |
| Syntax, cases, completion, local and hosted routing mirrors | Python `test_schema test_companion_suites test_completion test_ci_local test_hosted_observations`: 582 tests, OK | Pass; expected failing fake suites in output are assertions, not failed tests |
| Sweep behavior, isolation, caps, failed queries, combined caches, overrides, preservation and CDPATH | Actual 16-case runner under `/bin/bash` and PATH Bash | Every case's behavioral assertions pass |
| Timing | Apple Bash batch: slowest 1.732 seconds, total 7.587 seconds. Concurrent Rust compilation affected the other preliminary batch: one unnamed case took 5.826 seconds. A named remeasurement of all 16 cases, each in its own process, took at most 2.859 seconds; no case reached 10 seconds. Host: sniff reports 10-core Apple M1 Max; sampled load 8.56/8.23/7.88, with heavy Cargo builds visibly running. | Preliminary batch is not claimed as an entirely sub-five-second run; named remeasurement clears the busy-host timing anomaly. Canonical nextest runs report no slow tests. |
| Before/after work and justified justfile expansion | Saved inventory, baseline/replay artifacts, implementation record's expected/observed identity tables | Present. Genuine whole-binary readers still justify compilation; historical count samples remain historical. |
| Current docs and skills | Ownership, registration, execution, evidence, schema and platform pages inspected | Rules present; R2-F3 corrects the stale case counts |

Diagnostic source edits are temporary and restored; their intentionally failing runs are evidence of findings, not passing validation. No implementation repair, formatting pass, commit, push, remote publication, or terminal focus change was performed.

### Input robustness matrix

The changed configuration readers cover plan coverage fields, optional proof Rust/build/target facts, the receipt's optional `cargo_reports`, and public case listings/results. Their default is a located refusal for malformed values, without publication. Explicit exceptions are: omitted `cargo_reports` means no extra Cargo report; all three Rust facts omitted together describe toolchain-free work; historical plans can lack reporting arrays; an ordinary cell can lack a maintenance attachment. Explicit null is not the same as these absence contracts.

The existing public tests exercise missing/null/wrong-container/scalar values, wrong collection elements, empty required values, duplicate keys/trailing JSON, inconsistent result counts, missing/extra cases, unknown fields, changed identities, and partial Rust-fact groups. The reporting tests also refuse null/ungoverned/misplaced Cargo gaps. `cargo_reports` tests distinguish absent from null, empty, scalar, and bad elements. Control fixtures prove the accepted shapes are load-bearing.

The smell search covered `serde(default)`, `unwrap_or_default`, `filter_map`, and `.ok()` in the changed proof, receipt, maintenance, reporting, and ownership readers. The inspected fallbacks follow validation or implement the documented absence contracts; no additional realistic coercion defect was established. R2-F1 is rejection of a valid legacy transport shape, rather than acceptance of malformed data. R2-F2 is lost selection information after parsing, rather than a field validator defect. The strict JSON loader is shared; there is no new YAML/JSON5/JSONL loader requiring another document matrix.

## Implementation record corrections

The repair log's broad statement that hosted/local producers and the inbox now agree was too broad. I narrowed it to the active, whole-tier scenarios actually proved and added a dated correction describing the legacy submission refusal and narrowed-filter capture mismatch. Historical phase measurements and the implementer's completion flags remain distinguishable from this review's assessment.

The repair's schema amendments, in-process Rust recorder, and ownership enforcement have safe recommended outcomes within the existing design. They do not warrant another author interruption. No `human_review_items` or pending human rulings are requested.
