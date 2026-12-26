---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: "2026-11-20T14:10:47-08:00"
spec: "2026-11-18-evidence-pipeline-readiness/spec.md"
implemented: false
description: "A **feature** review of `2026-11-18-evidence-pipeline-readiness/spec.md`"
feature: "2026-11-18-evidence-pipeline-readiness/review-3.md"
previous: "2026-11-18-evidence-pipeline-readiness/review-2.md"
---

# Review 3

The readiness feature is **production ready within its approved scope**. The previous review's test-contract finding is fully repaired, and this review found no new defect. The phase runner and the handoff are ready; production R2 activation remains the separate operation described by the plan. The successor still starts at Phase 1 of seven, and all six production receipt groups remain Outstanding.

## Previous Finding Verification

I read both earlier reviews and the repair's `### Finding Ledger` in `log.md` before inspecting the implementation. Neither earlier review contains a Human rulings section. The spec's author decisions remain authoritative: public bounded inbox reports, administrator eligibility, authority read from latest main, the retirement credential in `evidence-operator`, and archival of the acceptance repository. No decision is reopened.

Every required Review 2 child instance, including the additional timing instance identified by the repair, is checked below. Review 1's two findings were closed by Review 2; fresh runs also confirm their repairs remain intact.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1 — Review-loop tests still require removed follow-up behavior | R2-F1.1–R2-F1.7; repair-added R2-F1.8 | verified fixed | All four current rehearsal tests passed within the full 99-test prompt suite; assertions and both production readiness decisions inspected. | Nothing. |
| R2-F1.1 — Ready review termination and rerun | Finding-free ready review, no repair, no-op rerun | verified fixed | `a_ready_review_ends_the_cycle_and_a_rerun_launches_nothing`: 2.374 s. Asserts `[review]`, production-ready output, unrepaired review, then unchanged trail and “nothing to do.” | Nothing. |
| R2-F1.2 — Repair followed by ready review | Not-ready → full repair → finding-free ready review | verified fixed | `a_not_ready_review_is_repaired_and_the_next_ready_review_ends_the_cycle`: 4.816 s. Asserts `[review, repair, review]`, full repair prompt, first review implemented, second ready and unrepaired. | Nothing. |
| R2-F1.3 — Completed-spec rerun | Success and zero launches | verified fixed | `a_rerun_on_a_completed_spec_launches_nothing`: 0.303 s. Completed spec and finding-free review produce an empty trail and “already … nothing to do.” | Nothing. |
| R2-F1.4 — Empty ready-review positive control | Ready review with no findings launches no repair | verified fixed | Preserved in the first half of .1. Combining the formerly duplicate scenarios retains the required assertion. | Nothing. |
| R2-F1.5 — Review fixture construction and writer | Ready fixtures contain no findings; helper remains functional | verified fixed | `Review::ready()` accepts no findings and constructs an empty list; `not_ready` requires findings. Writer serializes that list. `stub_entrypoint`: 0.018 s; all three routes passed. | Nothing. |
| R2-F1.6 — Startup readiness decision | Existing ready review or completed spec exits without launch | verified fixed | `just/review.just` preserves its startup condition; .3 and .1's rerun exercise it through the actual recipe. | Nothing. |
| R2-F1.7 — Post-review readiness decision | Newly ready review ends the loop | verified fixed | Production condition unchanged; .1 and .2 prove termination after zero and one repair cycles. | Nothing. |
| R2-F1.8 — Repair-discovered slow rehearsal | Corrected three-launch route stays below five seconds | verified fixed | Test-profile `markdown` optimization is present in root `Cargo.toml`. Full prompt suite: 99 passed, zero at or above five seconds; .2 took 4.816 s. No retry, tier change or case removal masks the timing. | Nothing. |
| R1-F1 — Cold CLI startup exceeds the L1 test budget | Original nine instances and startup/setup sweep | verified fixed | Fresh helper selection and full prompt suite recorded zero slow tests. Original-instance timings are listed below; setup paid cold execution separately. | Nothing. |
| R1-F2 — Required driver input-refusal tests are missing | Malformed existing log, invalid explicit phase, helper matrix, helper CLI, driver/proxy controls | verified fixed | Malformed-log driver: 1.154 s; quoted-plan-phase driver: 1.726 s. Inspected located diagnostic, zero-launch and preserved-state assertions. Shared helper matrices, three helper CLI tests and successful direct/proxy controls passed. | Nothing. |

For R1-F1, these are the fresh original-instance measurements, in child-ID order:

| Child ID | Case | Time |
| --- | --- | --- |
| R1-F1.1 | Helper round trip | 0.600 s |
| R1-F1.2 | Denied preflight | 1.561 s |
| R1-F1.3 | Completed-plan restart | 1.726 s |
| R1-F1.4 | Quoted result phase | 1.695 s |
| R1-F1.5 | Feature proxy | 2.377 s |
| R1-F1.6 | No sibling spec | 2.370 s |
| R1-F1.7 | Denied signature | 3.039 s |
| R1-F1.8 | Two-phase completion | 3.809 s |
| R1-F1.9 | Interrupted signed advance | 4.705 s |

The repair's full-area run recorded two overlay tests at 5.590 s and 5.036 s on a loaded host, then cleared them individually at 3.040 s and 3.097 s. A fresh two-test selection here also passed below five seconds: repository-overlay visibility at 3.275 s and explicit provider root at 3.117 s. The earlier slow measurements are not represented as clean measurements; their recorded isolated clearance satisfies the loaded-host rule.

## Unblocked Findings

None. There is no partial repair or newly found sibling to carry forward.

## Blocked Findings

None. No repair waits on a human decision.

## Recurrence

None. The earlier startup, driver-refusal coverage and review-loop fixture classes remain repaired.

## Requirement and verification assessment

| Requirement | Strongest relevant verification | Assessment |
| --- | --- | --- |
| Current positive proof before success or advancement | L1 helper begin/finish tests and shipped-driver stand-ins | Complete, blocked, missing, stale and malformed results exercise the actual verification boundary. Provider exit alone cannot advance. |
| Preserve attempt history and advance once | L1 filesystem/journal and two-phase driver tests | New identities archive prior records as inert JSON. Duplicate finish is refused; next provider launches only after verification. |
| Commit only with explicit authorization | L1 signed-mode, rollback, retry and worktree controls | Default worktree mode leaves HEAD/index alone. Commit arguments remain literal. Failed signing retains work and restores runner fields; private staging protects the ordinary index. |
| Reconcile interrupted advancement before launch | L1 prepared-journal tests and shipped-driver disposable SSH-signing fixture | Verified committed parent/tree/signature and receipt recover without resigning. Recomposition selects the recovered phase; a second mismatch refuses launch. |
| Strict inputs and no launch on refusal | L1 helper matrices, helper CLI and shipped-driver controls | Located refusals and unchanged plan/Git state asserted at the relevant boundary. |
| Explicit plan, paths with spaces, optional spec, custom log and proxies | L1 shipped-driver and routing tests in the full prompt suite | Passed, including completed-plan restart and custom-log flow. |
| Large Goose headless prompt delivery | L1 profile controls and inspected stdin routing | Command-line budget and escaped/UTF-16 resume accounting passed. Large prompts use stdin. |
| Documentation matches the runner | Lifecycle topic, caller skill source, repo skill and prompt drift/contract tests | Worktree default, signed opt-in, receipt verification and restart behavior agree. All prompt drift tests passed. |
| Successor owns remaining runtime work | Revised successor rules/tasks and readiness plan/rehearsal | Phase 1 of seven retained. Main authority, inbox verification, ordering, hosted integration, migration, release and retirement implementation remain successor work. |
| Separate local implementation and production operations | Six rollout steps and corresponding receipt groups | Named capabilities, exact main/resource/run identities, resumable journals and retry instructions are present. Fixture results and simulated traces are distinguished; production receipts remain Outstanding. |
| Preserve approved trust and credential boundaries | Spec rulings compared with successor and rollout | Public report limits, live administrator eligibility, main authority, protected writer/retirement credentials and archive decision are retained. |
| Appropriate test placement and timing | Declared prompt target, canonical recipes and tier audit | 99 prompt tests and 20 helper/Goose tests passed with zero slow tests. Tier audit reports zero stranded tests. |

These requirements concern orchestration, persisted state and subprocess arguments. L1 tests exercise the appropriate boundaries. The spec does not require keyboard encoding or terminal-emulator rendering behavior, so no missing L2/L3 proof is inferred. Production service acceptance and cross-OS proof remain the separately approved rollout/CI responsibilities.

### Input Robustness Matrix

The default remains a located error for invalid persisted input: begin launches no provider, finish advances no pointer and publishes no success, and ambiguous recovery retains its journal. The defined exceptions are absent phase falling back to legacy `start_phase` then 1, absent total falling back to legacy `phases`, initialization of missing/blank legacy logs, missing result meaning incomplete, empty blocked `completed_work` being valid, and explicit nullable journal fields. Completion checks must be nonempty. Prior null and absent values remain distinct during rollback.

Inspected the shared Markdown/YAML loader, positive-number validator, UUID parser, nonblank string validator, result mapping/array validators and strict JSON journal loader. Fresh tests exercise these through begin/finish, plus CLI controls and the two outer-driver refusals. The cases cover duplicate and nested duplicate YAML keys, malformed/unclosed/trailing/second-document frontmatter, native and legacy controls, null and quoted phases, missing/null/wrong-type/mixed/empty result collections, and JSON duplicates, trailing content, comments, invalid encoding, version and state errors. Existing state tests cover recovery identity and preservation of runner fields. The Review 2 repair adds no configuration loader.

The requested smell search found no `serde(default)` or `unwrap_or_default()` on load-bearing helper input. Journal `Option` fields use required deserialization where absence must fail. UUID and integer `.ok()` conversions lead to explicit validation errors. The Git index `filter_map` removes empty NUL separators, rather than silently dropping configuration elements. No realistic-input defect was established in this sweep.

## Verification record

Fresh commands from `claudine`:

```sh
just test-prompts
BISCUIT_TEST_NARROW='test(implementation_phase) | test(goose_long_headless) | test(goose_headless_resume)' just test
BISCUIT_TEST_NARROW='test(=level1_provider_overlay_home::a_repo_overlay_hides_exactly_the_documented_resource_classes) | test(=level1_provider_overlay_home::an_explicit_provider_root_is_the_overlay_source_and_the_selector_names_the_overlay)' just test
```

- Prompt run `4a121d9c-2e2a-4401-a8c6-0528b91b2cdc`: 99 passed, zero skipped, zero slow. Test execution 21.742 s; cold-start setup 4.787 s outside individual tests.
- Helper/Goose run `af49353f-b821-4367-a466-8268f581d327`: 20 passed, zero slow. Other tests excluded by the explicit filter. Setup 4.350 s.
- Overlay selection `14760fa4-405c-4e2e-ad5e-fb1222f79f6b`: both passed below five seconds; setup 4.034 s.
- Root `just check-tier-coverage claudine`: passed, zero stranded tests.

Reviewed the repair's full-area L1 and lint record rather than repeating those gates. Reused the unchanged distribution, launcher/pin and evidence-client cutover/hosted/migration fixture evidence recorded in the rehearsal; those results do not establish the successor's future behavior or production acceptance. No workflow was dispatched and no live resource was changed.

## Implementation record check

No behavioral statement in `implementation-log.md` or `log.md` was verified false. The earlier three prompt failures are historical results; the repair accurately records their correction. The two loaded-run slow overlay tests have explicit isolated clearance, reinforced by this review's fresh selection. New timings differ from historical timings without contradicting them, so no record correction is needed. No item warrants a separate human review.
