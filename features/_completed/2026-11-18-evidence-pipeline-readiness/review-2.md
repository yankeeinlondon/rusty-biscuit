---
$schema: feature-review.yaml
ready: false
findings:
  - "R2-F1 (high): Review-loop tests still require removed follow-up behavior"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: "2026-11-20T13:37:22-08:00"
spec: "2026-11-18-evidence-pipeline-readiness/spec.md"
implemented: true
description: "A **feature** review of `2026-11-18-evidence-pipeline-readiness/spec.md`"
feature: "2026-11-18-evidence-pipeline-readiness/review-2.md"
previous: "2026-11-18-evidence-pipeline-readiness/review-1.md"
next: "2026-11-18-evidence-pipeline-readiness/review-3.md"
log: "/Volumes/coding/rusty-biscuit/features/2026-11-18-evidence-pipeline-readiness/log.md"
implemented_by: claude/opus
---

# Review 2

The feature is **not production ready** because three existing review-loop tests assert an obsolete workflow and fail. Both findings from Review 1 are verified fixed. The new finding is a separate test-contract defect, not a partial repair or a newly discovered sibling of either previous finding. Updating those tests requires no human decision.

This review preserves the approved boundary: readiness implements the local phase runner and prepares the successor plan and rollout receipts. It does not activate production R2. The author-approved public inbox, administrator eligibility, latest-main authority, protected retirement credential and acceptance-repository archival decisions remain in force. The successor's seven local phases and subsequent production operations remain separate work.

## Previous Finding Verification

I read `review-1.md` and the repair's `### Finding Ledger` in `log.md` before checking the implementation. Review 1 has no Human rulings section. The following results come from code inspection and fresh canonical-command runs; the repair ledger alone is not treated as proof.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Cold CLI startup exceeds the L1 test budget | All nine original child instances and the repair ledger's setup-boundary sweep | verified fixed | Helper/Goose selection: 20 passed. Driver/routing/logging selection: 33 passed. Both recorded zero tests at or above five seconds. Individual results follow. | Nothing. |
| R1-F1.1 — Helper round trip | Normal canonical helper invocation | verified fixed | `hidden_helper_round_trips_a_runner_attempt_without_configuration_or_git_writes`: 0.547 s. The macOS setup script ran first and paid 4.019 s outside the test. | Nothing. |
| R1-F1.2 — Denied preflight | Refusal before helper/provider launch | verified fixed | `implementation_phase_denied_preflight_starts_neither_helper_nor_provider`: 1.639 s; no-launch/no-attempt assertions retained. | Nothing. |
| R1-F1.3 — Completed-plan restart | Explicit plan reaches completed driver | verified fixed | `implementation_phase_explicit_plan_reaches_the_completed_driver_before_review`: 1.942 s. | Nothing. |
| R1-F1.4 — Quoted result phase | Invalid provider receipt | verified fixed | `implementation_phase_rejects_a_quoted_phase_in_the_result`: 1.744 s. | Nothing. |
| R1-F1.5 — Feature proxy | Legacy orchestrator route | verified fixed | `implementation_phase_feature_proxy_uses_verified_driver_for_legacy_orchestrator`: 2.409 s. | Nothing. |
| R1-F1.6 — No sibling spec | Explicit plan without a spec | verified fixed | `implementation_phase_explicit_plan_supports_no_spec`: 2.398 s. | Nothing. |
| R1-F1.7 — Denied signature | Preserve arguments and ordinary index | verified fixed | `implementation_phase_denied_signature_preserves_argv_and_index`: 2.995 s. | Nothing. |
| R1-F1.8 — Two-phase completion | Current proof required for each launch | verified fixed | `implementation_phase_advances_only_after_each_provider_records_current_proof`: 4.257 s. | Nothing. |
| R1-F1.9 — Interrupted signed advance | Reconcile before launch without a redundant final pass | verified fixed | `implementation_phase_recomposes_after_interrupted_signed_advance`: 4.934 s. Inspected disposable SSH signing, saved prepared journal, recovered Phase 2 prompt, one new commit and no “already implemented” message. Live/frozen loop conditions read the final disk pointer; drift tests passed. | Nothing. |
| R1-F1.S — Repair's sibling sweep | Shared process fixture, helper launches, Goose and startup setup | verified fixed | Setup is filtered to `claudine-cli` on macOS and precedes both runs. All selected process tests stayed below five seconds; Goose controls took 0.017–0.018 s. No scenarios were removed or moved to another tier. | Nothing in the original class. |
| R1-F2 — Required driver input-refusal tests are missing | All five original child instances | verified fixed | Both missing tests now execute the shipped driver. Helper matrices, CLI controls and successful routes also passed. | Nothing. |
| R1-F2.1 — Malformed existing log | Located refusal, zero launches, preserved state | verified fixed | `implementation_phase_malformed_log_fails_before_launch`: 0.924 s. Duplicate `message_to_agent` keys fail composition; checks log diagnostic, identical log bytes, phase 1, no journal, zero launches and unchanged HEAD/index. | Nothing. |
| R1-F2.2 — Invalid explicit plan phase | Quoted plan phase refused before launch | verified fixed | `implementation_phase_quoted_plan_phase_fails_before_launch`: 1.682 s. Checks `plan.md: phase must be a positive integer`, identical plan bytes, no log/journal, zero launches and unchanged HEAD/index. | Nothing. |
| R1-F2.3 — Helper loader matrix | Native/legacy controls and invalid plan/log/journal | verified fixed | In-process plan/Markdown, result, nested-duplicate and journal matrices passed through begin/finish. Shared strict validators remain intact. | Nothing. |
| R1-F2.4 — Direct helper CLI | Round trip, invalid plan and invalid journal | verified fixed | All three `implementation_phase_cli` tests passed, 0.285–0.547 s. | Nothing. |
| R1-F2.5 — Driver/proxy positive controls | Explicit plan, spec route, feature proxy, custom log | verified fixed | All 16 driver tests passed. Inspected both proxies forwarding selected paths into the common driver. Custom-log and optional-spec controls remain present. Representative driver refusals satisfy the plan; separate full matrices per proxy are unnecessary. | Nothing. |

## Unblocked Findings

### R2-F1 (high): Review-loop tests still require removed follow-up behavior

**Authority: defect.** In the existing `claudine-cli` [review-loop rehearsal](../../claudine/cli/tests/prompts/review_fix_rehearsal.rs:294), three tests expect an additional repair after a review reports production readiness. Their declared opt-in recipe produces three assertion failures against the shipped [review/fix recipe](../../just/review.just:17), which deliberately stops at readiness. Two fixtures also write `ready: true` alongside open findings, contradicting the current review contract that readiness requires an empty findings list. The real repository test command therefore reports false failures for intended behavior. This is the pre-existing failure the repair log labels `U-1`; being outside the original implementation does not exempt a concrete defect under this review's instructions.

**Defect class:** test fixtures and expected launch sequences retain a retired review lifecycle, so correct stop-on-ready behavior fails the suite.

Reproduction, from `claudine`:

```sh
BISCUIT_TEST_NARROW='test(review_fix_rehearsal)' just test-prompts
```

Fresh Nextest run `d793ec1f-1ac2-430f-9b15-239d110da1ab` ran all five tests in the module: two passed, three failed, none took five seconds. This uses the existing committed fixture unchanged. The tests compile in the declared `prompts` target, included by `tests/prompts/main.rs`, and run through `just test-prompts` with `prompt-tests` enabled.

The sweep covers every rehearsal test, its common review writer and both production decisions consuming readiness. The production decisions are clean; retain them.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | `a_ready_review_gets_one_follow_up_pass_and_no_further_review` | Scripted ready review containing one finding | Fails: actual trail `[review]`, expected `[review, repair]` (2.093 s). | Use a finding-free ready review and assert termination, including a no-op rerun. A repairable finding uses `ready: false`. |
| R2-F1.2 | `a_not_ready_review_is_repaired_and_the_ready_one_gets_its_follow_up_pass` | Not-ready review followed by ready review containing a low finding | Fails: actual `[review, repair, review]`, expected another repair (4.614 s). | Retain repair-and-review coverage; make the terminal review finding-free and assert termination there. |
| R2-F1.3 | `a_rerun_on_a_ready_spec_runs_its_open_follow_up_pass` | Completed spec and ready review with legacy observations | Fails: actual trail `[]`, expected `[repair]` (0.362 s). | Assert “already production ready; nothing to do” and zero launches. Legacy observations, if retained as data, do not request a repair. |
| R2-F1.4 | `a_ready_review_with_nothing_open_launches_no_repair` | Ready review with empty findings/observations | Clean: `[review]`, passing (2.089 s). | Retain the positive control. |
| R2-F1.5 | `stub_entrypoint`, common `Review` and `write_review` | Reviews written by stand-in providers | Helper passes (0.023 s); constructor permits the contradictory ready-with-findings controls in .1 and .2. | Keep the stand-in; simplify the ready constructor to represent a finding-free review, or otherwise prevent those contradictory controls. |
| R2-F1.6 | `just/review.just` startup readiness check | Ready latest review or completed spec | Clean: success without a launch, reproduced by .3. | Preserve this decision. |
| R2-F1.7 | `just/review.just` post-review readiness check | Newly ready review after zero or one repair cycle | Clean: immediate success, reproduced by .1, .2 and .4. | Preserve this decision. |

**Smallest repair:** update the three stale scenarios and their names to current terminal behavior, removing obsolete follow-up assertions. Preserve the not-ready → repair → review route, the ready terminal route and rerun idempotence. Do not restore the retired follow-up mechanism, weaken readiness, ignore these tests or exclude them from the recipe. A new orchestration layer would add cost without protecting anything here.

## Blocked Findings

None. The test-only repair requires no new public format, scope reassignment or credential decision.

## Recurrence

No recurrence. Review 1's classes were startup timing and missing driver input-refusal coverage; both are fully repaired. R2-F1 concerns existing review-loop expectations, which Review 1 did not report as a finding. The repair log disclosed it as unrelated, but that disclosure does not establish a passing test or an accepted decision to retain the defect.

## Requirement and verification assessment

| Requirement | Verification level and evidence | Assessment |
| --- | --- | --- |
| Zero provider exit cannot advance missing, blocked, stale or malformed completion | L1 shipped-driver process and in-process helper tests, rerun here | Verified: current identity and positive checks gate advancement and success. |
| Preserve attempts and advance exactly once | L1 persistence and two-phase driver tests | Verified, including retry and final flags. |
| Explicit signing intent, literal arguments, rollback and restart | L1 filesystem/Git tests; denied signer and disposable real SSH-signed recovery | Verified. Worktree mode preserves index/HEAD; signed recovery verifies the committed transition before launching the next phase. |
| Strict persisted inputs and no launch on refusal | L1 shared-validator matrices, helper CLI and driver wiring | Verified at required boundaries, including the two new refusals. |
| Spaces in paths, optional spec, custom log and proxies | L1 shipped-driver controls | Verified. |
| Large headless Goose prompts avoid command-line overflow | L1 profile controls, stdin delivery inspection and existing recorded process evidence | Short argv/long stdin and resume-budget controls retained. Cross-OS proof remains CI's responsibility. |
| L1 tests stay within budget | Fresh 20-test helper/Goose and 33-test driver/routing runs | Zero slow tests; setup time reported separately. Recovery took 4.934 s. No load exemption needed. |
| Successor retains its initial phase and owns the remaining runtime | Revised successor, readiness rules and six rollout rows | Consistent: successor is phase 1 of seven. Authority, inbox ordering, protected integration, migration, release and retirement implementation remain assigned there. |
| Production operations require capabilities, exact identities and resumable receipts | Rollout sequence and rehearsal | All six production receipt groups remain Outstanding. Simulations are labeled separately from executed fixtures. These are intentional post-review operations. |
| Current storage/bootstrap baseline | Earlier recorded Python distribution/launcher/pin fixtures and 54 cutover/hosted/migration tests | Reused for unchanged code; these do not prove future successor behavior. |
| Review-loop tests match current workflow | Fresh L1 opt-in rehearsal run | Three false failures: R2-F1. |
| Test compilation and tier selection | `just check-tier-coverage claudine` | Passed, zero stranded tests; live prompt tests remain opt-in. |

No feature requirement promises keyboard input or terminal-emulator rendering behavior. L1 process/filesystem evidence is appropriate for these orchestration contracts; L2/L3 input evidence is unnecessary.

### Input Robustness Matrix

The plan's default is a located refusal of invalid persisted input, without advancement or provider launch. Exceptions remain defined: absent phase uses valid legacy `start_phase` or defaults to 1; absent `total_phases` uses legacy `phases`; missing/blank legacy logs can be initialized; absent result is incomplete; empty blocked-work lists are valid; completion checks must be nonempty; allowed journal nulls are explicit. Prior absent values remain distinct from explicit null during rollback.

I inspected the Markdown loader, positive-integer validator, result mapping/string/array validators and strict JSON journal loader, then reran their begin/finish and CLI controls. Existing matrices exercise malformed/duplicate YAML, trailing/second-document content, native/legacy controls, null/quoted/wrong-type phases, missing/null/wrong-type/mixed/empty result collections, and JSON duplicates, invalid encoding, trailing content, comments and version/state refusals. The new driver cases prove outer wiring without duplicating the full matrix in subprocesses.

The requested code-smell search found no permissive defaults on load-bearing helper fields. Journal nullable fields use required deserialization. UUID/numeric `.ok()` conversions feed explicit errors rather than success defaults. The index-entry `filter_map` handles empty NUL separators, not configuration elements. No additional realistic-input defect was established in these readers. R2-F1 changes no loader and needs no new parsing matrix.

## Verification record

All commands ran in the starting worktree. From `claudine`:

```sh
BISCUIT_TEST_NARROW='test(implementation_phase) | test(goose_long_headless) | test(goose_headless_resume)' just test
BISCUIT_TEST_NARROW='test(implementation_phase) | test(shipped_implement) | test(implement_plan_logging)' just test-prompts
BISCUIT_TEST_NARROW='test(review_fix_rehearsal)' just test-prompts
```

The first run, `a650196a-05de-4223-96e8-eea42e3f5cbd`, passed 20 tests. The second, `48c3d867-9350-4ffb-81bc-5dcbddce0577`, passed 33. The third ran five and failed three as inventoried above. Every run recorded zero tests at or above five seconds. Root `just check-tier-coverage claudine` passed. The repair's full-area L1 and lint evidence was reviewed rather than repeated; those gates do not include the opt-in prompt target containing R2-F1.

## Implementation record check

No statement in `implementation-log.md` or `log.md` was verified false. The repair accurately distinguishes its 95-test passing prompt selection from the full prompt run's three failures. Those failures are now reproduced and inventoried as R2-F1. No historical measurement was rewritten, and no record correction or human review item is needed. The spec body and existing author decisions are unchanged.
