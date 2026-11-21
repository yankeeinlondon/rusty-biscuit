---
$schema: feature-review.yaml
ready: false
findings:
  - "R1-F1 (high): Cold CLI startup exceeds the L1 test budget"
  - "R1-F2 (high): Required driver input-refusal tests are missing"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: "2026-11-20T12:42:26-08:00"
spec: "2026-11-18-evidence-pipeline-readiness/spec.md"
implemented: true
description: "A **feature** review of `2026-11-18-evidence-pipeline-readiness/spec.md`"
feature: "2026-11-18-evidence-pipeline-readiness/review-1.md"
log: "/Volumes/coding/rusty-biscuit/features/2026-11-18-evidence-pipeline-readiness/log.md"
implemented_by: claude/opus
next: "2026-11-18-evidence-pipeline-readiness/review-2.md"
---

# Review 1

The readiness implementation is **not production ready**. Its behavior assertions passed in the focused runs, but the normal test commands reproduce timing failures, and two explicitly required driver refusal tests are absent. Both findings can be repaired within the approved plan. No human ruling is needed.

This review covers the three local readiness phases: the Claudine phase helper, shipped implementation prompts and routers, associated fixtures and tests, and the successor-plan and rollout handoff. It does not mistake that handoff for an activated R2 service. The approved plan assigns the remaining evidence runtime implementation to `2026-11-13-r2-evidence` and leaves production operations for separate runs after review.

## Findings

### R1-F1 (high): Cold CLI startup exceeds the L1 test budget

**Authority: spec.** The plan requires the area's test gate to pass, and the shipped implementation instructions require that “none is slow.” The review's testing contract expressly makes an L1 test over five seconds a failure, with a conditional allowance on a loaded host. Running the normal focused recipe on this tree produced a 5.002-second helper round trip; its repeat took 5.026 seconds. The first load observation after the initial run was 4.99 on the ten-core host. An isolated driver case also exceeded five seconds. These results do not establish the required passing test gate.

**Defect class:** process tests incur a repeatable startup penalty after the normal Cargo build step, so warm executable measurements alone do not prove that the canonical test invocation meets its runtime budget.

The implementation log already identifies first-exec signature verification on macOS as a contributor. This review reproduced the timing pattern without changing code: early driver cases are slow, later cases in the same invocation are much faster, and the next canonical invocation reproduces the early penalty. The precise attribution still needs diagnosis; the measurements establish the failed budget without assuming every delay comes from signing.

**Reproduction:** from `claudine`, run:

```sh
BISCUIT_TEST_NARROW='test(implementation_phase) | test(goose_long_headless) | test(goose_headless_resume)' just test
BISCUIT_TEST_NARROW='test(implementation_phase)' just test-prompts
```

The first command selected 20 tests; both runs had one slow test. The second selected 14 tests; both runs had eight slow tests. These were L1 runs, including the opt-in prompt target, rather than terminal tests.

The table sweeps every flagged test in these two boundaries. “Isolated” uses the exact test identity. Driver isolated measurements reused one binaries-metadata document with `-j 1`, without another Cargo build between cases. The loaded driver rerun began at a one-minute load of 15.55; a later observation was 19.29. Seven driver cases satisfy the loaded-run allowance through their isolated measurements; they are included as clean siblings rather than additional failures.

| Child ID | Site in `claudine-cli` | First normal run | Repeated normal run | Isolated result | Expected result / disposition |
| --- | --- | ---: | ---: | ---: | --- |
| R1-F1.1 | `implementation_phase_cli::hidden_helper_round_trips_a_runner_attempt_without_configuration_or_git_writes` | 5.002 s | 5.026 s | 4.306 s | Normal quiet-host run must stay at or below 5 s; failing instance. |
| R1-F1.2 | `implementation_phase::implementation_phase_denied_preflight_starts_neither_helper_nor_provider` | 5.679 s | 5.651 s | 5.193 s | Isolated measurement must stay at or below 5 s; failing instance. |
| R1-F1.3 | `implementation_phase::implementation_phase_explicit_plan_reaches_the_completed_driver_before_review` | 5.974 s | 5.728 s | 1.261 s | Clean under the loaded-run allowance. |
| R1-F1.4 | `implementation_phase::implementation_phase_rejects_a_quoted_phase_in_the_result` | 6.350 s | 6.178 s | 1.622 s | Clean under the loaded-run allowance. |
| R1-F1.5 | `implementation_phase::implementation_phase_feature_proxy_uses_verified_driver_for_legacy_orchestrator` | 6.366 s | 6.250 s | 1.596 s | Clean under the loaded-run allowance. |
| R1-F1.6 | `implementation_phase::implementation_phase_explicit_plan_supports_no_spec` | 6.373 s | 6.226 s | 1.495 s | Clean under the loaded-run allowance. |
| R1-F1.7 | `implementation_phase::implementation_phase_denied_signature_preserves_argv_and_index` | 6.880 s | 6.701 s | 1.947 s | Clean under the loaded-run allowance. |
| R1-F1.8 | `implementation_phase::implementation_phase_advances_only_after_each_provider_records_current_proof` | 8.130 s | 8.017 s | 3.095 s | Clean under the loaded-run allowance. |
| R1-F1.9 | `implementation_phase::implementation_phase_recomposes_after_interrupted_signed_advance` | 9.788 s | 9.570 s | 4.817 s | Clean under the loaded-run allowance. |

The remaining helper CLI cases, `hidden_helper_reports_invalid_plan_before_opening_an_attempt` and `hidden_helper_reports_invalid_journal_before_opening_an_attempt`, stayed below five seconds in both normal runs (4.910 s initially; 4.937 s on repeat). All 15 in-process helper tests and both Goose delivery tests also stayed below five seconds. The six remaining driver cases—missing result, recorded blocker, stale result, spec routing, worktree retry after denied signing, and exhausted recomposition—stayed below five seconds in both normal runs (1.662–2.396 s on repeat). This completes the sweep of the 34 selected tests.

Relevant setup and launch boundaries are [the helper CLI fixture](../../claudine/cli/tests/l1/implementation_phase_cli.rs:11), [the shipped-driver fixture](../../claudine/cli/tests/prompts/implementation_phase.rs:33), and their shared [process fixture](../../claudine/cli/tests/common/mod.rs). The finding concerns those observed test executions, not an inferred timing failure in unmeasured packages.

**Smallest repair:** diagnose and remove or explicitly handle the cold-start cost in the supported fixture/test setup, then prove the two failing instances both alone and through the canonical commands. Preserve their behavior assertions. Do not merely report warmed measurements, rename tests into another tier, raise timeouts, or remove scenarios. A general process-management layer is not warranted by this finding.

### R1-F2 (high): Required driver input-refusal tests are missing

**Authority: spec/design.** The plan's [Input Robustness Matrix](plan.md:197) explicitly requires: “Do the same for the shared frontmatter loader through the driver using a valid plan/log, a malformed log and an invalid explicit phase.” The committed shipped-driver suite tests valid documents and malformed **provider result** fields, but never supplies either a malformed pre-existing log or an invalid explicit **plan** phase before launch. The helper's direct tests do not exercise the driver's earlier composition and lifecycle handling.

**Defect class:** required rejection coverage stops at the helper boundary instead of proving that the shipped driver refuses invalid persisted input before starting a provider.

These inputs are realistic during interrupted or manually edited plans. The important outcome is a located diagnostic and no launch, not merely a parser error somewhere in the implementation. This is a coverage finding; no incorrect runtime outcome is claimed for these two inputs.

The sweep followed the common Markdown loader through its plan/log consumers, the direct helper CLI, the shipped phase driver, and both routing entry points. Existing helper matrix tests ran successfully in the 20-test selection; all 14 driver cases also passed their behavior assertions. Inspecting the declared tests and their fixture mutations produced this inventory:

| Child ID | Site | Shape or control checked | Observed coverage | Expected coverage |
| --- | --- | --- | --- | --- |
| R1-F2.1 | [Shipped driver](../../claudine/cli/tests/prompts/implementation_phase.rs) → existing log → begin | Start with the valid fixture, then give its log malformed YAML or duplicate frontmatter keys. | No test supplies an invalid existing log before launch. The blocked/stale/malformed-result tests mutate receipts after the provider starts. | One representative malformed-log case through the actual driver, asserting the log location, zero provider launches and unchanged phase/HEAD/index. |
| R1-F2.2 | Same driver → plan phase → begin | Change native `phase: 1` to an invalid explicit value, such as `phase: '1'`. | No such driver test. `implementation_phase_rejects_a_quoted_phase_in_the_result` changes `phase_result.phase`, a different field at a later boundary. | One invalid explicit-plan-phase case through the driver, asserting the plan field/location and zero provider launches or advancement. |
| R1-F2.3 | [Helper entry points](../../claudine/cli/src/commands/implementation_phase/tests.rs:412) → plan and log loader | Valid native/legacy plan controls; null/quoted/negative/out-of-range phases; invalid YAML; duplicate keys; unclosed fences; trailing tokens and another YAML document. | Clean: the existing matrix and nested-duplicate finish case exercise refusal and preserved state. | Retain these checks; do not duplicate the complete matrix in driver processes. |
| R1-F2.4 | [Direct helper CLI](../../claudine/cli/tests/l1/implementation_phase_cli.rs) | Valid round trip, quoted plan phase and duplicate-key JSON journal. | Clean: all three tests execute the shipped helper and check location/state as applicable. | Retain. |
| R1-F2.5 | Driver and [both proxies](../../prompts/implement.md) | Valid plan/log, explicit-plan restart, spec-only route, custom log and legacy orchestrator input. | Clean: the driver suite proves successful wiring and persisted advancement. | Reuse this fixture as the positive control for the two missing cases. Separate full matrices per proxy are unnecessary. |

For the affected loader column, the in-process tests cover duplicate keys, malformed YAML, unclosed frontmatter, trailing tokens, second-document syntax, legal Markdown bodies and missing/empty legacy logs. The driver column has positive controls but lacks the two planned refusal controls. For the phase-validator row, native and absent/legacy controls and explicit null, wrong type, quoted number, negative and out-of-range refusal already exist in process. Only representative driver wiring is missing; no new field validator or format is needed.

The remaining result and journal validators were also inspected. In particular, a valid `scope-exempt` completion **is** exercised by `worktree_success_recompose_and_final_receipt_leave_git_untouched`; its negative variants are in `result_field_matrix_refuses_before_writing_runner_fields`. A separate review probe through the helper CLI confirmed that both passed and scope-exempt controls advance. The journal uses required nullable fields where null is intentional and rejects duplicate JSON keys before typed deserialization. No separate robustness finding is warranted for those paths.

**Smallest repair:** add the two representative opt-in tests to the existing shipped-driver suite and run them with the current positive control. Keep all parsing matrices in process. No production code change is required unless the new tests expose a defect.

## Requirement and verification assessment

| Requirement | Strongest evidence reviewed | Assessment |
| --- | --- | --- |
| A provider's zero exit cannot advance a blocked, missing, stale or invalid attempt | L1 process tests using the shipped prompt, real helper and stand-in provider | Behavior verified, including diagnostic and absence of early success/next launch. |
| Current completion advances exactly once and preserves attempt history | L1 helper persistence tests and two-phase shipped-driver test | Behavior verified; see timing finding. |
| Explicit signed intent, exact commit arguments, rollback and restart reconciliation | L1 Git/filesystem tests, denied signer and disposable SSH-signed recovery test | Behavior verified. Signing seams are distinguished from the real signed control. No host credential was needed. |
| Strict persisted-input validation | L1 helper matrices and CLI controls | Most boundaries verified; driver refusals remain R1-F2. |
| Paths with spaces, literal commit message, optional spec, custom log and proxy routing | L1 shipped-driver process tests | Verified. No terminal keyboard or rendering behavior is promised by this feature, so L2/L3 evidence is unnecessary. |
| Large headless Goose prompts avoid Windows command-line overflow | L1 profile tests plus recorded Windows shipped-driver process evidence | Short argv, long stdin, escaped/UTF-16 budget and resume controls are present. Cross-OS proof is left to CI as required. |
| Successor scope, authority, credentials, retry ordering, recovery and retirement handoff | Read revised successor rules/tasks against the six rollout rows and readiness rulings | Consistent local planning deliverable. Simulated future behavior is clearly separated from executed fixtures. |
| Bootstrap/pin and current authority fixtures | Review reruns: distribution 499, Python launcher 19, pin/setup 35 | Commands exited 0. These are hermetic existing-behavior fixtures, not live production acceptance. |
| Current migration, hosted ingestion and isolated rollback baseline | Implementer's recorded focused L1 run: 54 passed, zero slow | Reused scoped evidence for unchanged runtime code. |
| Test placement and selection | `just check-tier-coverage claudine` | Zero stranded tests. Helper tests compile in the CLI unit/L1 targets; shipped-prompt tests use the declared opt-in `prompts` target. |

The focused helper runs were Nextest IDs `a893e372-06fd-4442-9807-eadabb84bda7` and `583e7d7c-8ea1-4146-adb2-bef0d92c0763`. The driver runs were `67a7bb17-f8f5-47ac-b7bd-59f14ec071a0` and `51f539a5-c12a-41c1-af7d-1fbf3f5a29d7`. Their assertion results do not override the timing finding. The helper's exact isolated rerun was `e5c3c1b7-3943-49d5-9627-a9127adf1107`. Isolated driver commands used `cargo nextest run --binaries-metadata <metadata> -j 1 -E 'test(=<full-name>)'`.

No live workflow was dispatched, no production evidence or credentials were changed, and no workspace-wide suite was run. Scoped `git diff --check` passed. There is no prior implementation review or carried finding in this iteration.

## Implementation decisions (informational)

The two requested independent readers examined the implementation record and spec in parallel. The following choices and retained boundaries need no human decision; the recommended disposition is to keep them.

| Decision | Assessment |
| --- | --- |
| Use a private staging index and publish the ordinary index only after verifying the signed commit. | Keeps signing rollback small and protects the caller's index; tested against real Git. |
| Limit signed retries to the recorded retained snapshot or unchanged opening snapshot; use worktree mode for otherwise interrupted edits. | A safe bounded default that avoids including unrelated edits in a later commit. |
| Accept optional explicit `--spec` on begin/finish, with sibling fallback. | Preserves caller selection through the routers; cheap to revise. |
| Record `provider/default` when the provider chooses a model that Claudine cannot identify. | Truthfully distinguishes an unknown configured default from a known model; no need to demand an explicit model. |
| Use Goose stdin for large headless prompts under one cross-platform argument budget. | Addresses the observed Windows launch failure with one tested delivery path. |
| Bind the future immutable setup receipt by reference and expected digest. | A reasonable way to retain exact setup identity across the separate merge; successor implementation remains explicit. |
| Refuse index flags that hide dirty tracked files in signed mode. | Protects the clean-baseline invariant without silently clearing user flags. |
| Use deterministic signing seams plus a disposable real SSH-signed control. | Appropriate verification split; avoids dependence on an interactive signer. |
| Pass absolute helper paths and refresh the phase counter before recovery retry. | Required by the observed lifecycle command directory and body-materialization order. |
| Replace obsolete implicit-commit tests with opt-in tests of the shipped driver, retaining ordinary synthetic routing regressions. | Matches explicit commit authorization and the repository's prompt-test policy. |
| Carry passing test identities across interrupted suite segments and verify the exact remaining inventory. | Acceptable scoped evidence accounting; does not excuse unresolved timing failures. |
| Split the eleven-route provider-overlay test into named cases with a coverage guard. | Preserves the original rows while allowing Nextest to schedule them separately. |
| Centralize compiled-helper PATH setup in the process fixture and teach the provenance stub to capture stdin. | Keeps isolation and observes both supported prompt-delivery paths. |
| Add the four frozen-fragment parser/schema cases exposed by the inventory guard. | Repairs a concrete coverage omission in an existing declared target. |
| Split the slow two-launch agent-frontmatter check into persistence/readback cases while retaining the full round-trip control. | Bounded test-layout choice; original user-visible coverage remains available. |

The first six choices were explicitly flagged in `decisions_for_review`. None needs reaffirmation: each has a recommended option within the plan, and none is a contested public or persisted contract decision for this review.

The bounded inbox discovery and refusal-retention rules are already prescribed by the readiness plan and were carried into the successor. The public transport, administrator admission, latest-main authority, protected retirement credential location and acceptance-repository archival are existing author rulings, not new implementation choices.

The work left for later is intentional and approved:

- The successor remains at Phase 1 of seven local implementation phases. It owns committed-main authority, the inbox protocol and ordering, protected integration, release acceptance, migration, retirement, and the integrated fake-forge/Git/storage rehearsal. Readiness supplies its revised plan and tabletop receipts rather than claiming that code exists.
- All six production receipt groups remain Outstanding because setup, merges, protected runs and exact live identities belong to separate post-review operations. These are not unresolved readiness findings or requests for human-only evidence in this cycle.
- Environment-forwarding engine changes remain with `2026-11-18-frontmatter-env-include`; the approved temporary production mechanism is explicit `--include` and local readiness uses fake credentials.
- Other queued features retain producer-proof, OS scheduling/admission, immutable run-record, release-proposal, npm/PyPI, planner-migration, Python-retirement and advisory change-detection work as assigned. No work was newly moved out of readiness during this review.
- Unrelated opt-in tests and pre-existing ignored tests were left outside targeted selections. Their recorded exclusion is verification scope, not deferred implementation.

## Implementation record check

No factual statement in the historical implementation record was established false by this review. Its recorded successful warm/loaded measurements are not rewritten as if they had been these new runs. R1-F1 records the newly reproduced canonical-command timing failures and the limits of the historical evidence. The spec body and implementation history were preserved; only the requested spec review counter was updated.
