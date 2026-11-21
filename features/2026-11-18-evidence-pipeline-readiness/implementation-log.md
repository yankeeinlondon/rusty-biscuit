---
spec: "/Volumes/coding/rusty-biscuit/features/2026-11-18-evidence-pipeline-readiness/spec.md"
plan: "features/2026-11-18-evidence-pipeline-readiness/plan.md"
implemented_by: "codex/gpt-6.2-sol"
started_phase: "1"
decisions_for_review:
  - |-
    The plan called for restoring the initially clean index after signing failure. The helper stages through a private Git index so failure leaves the ordinary index untouched. Git hooks still see the staged content. Writing to the ordinary index up front would mirror interactive Git but require proving ownership of every staged entry during rollback. Reversing this choice would change staging, rollback, and crash recovery together.
  - |-
    The plan allows a failed or interrupted signed attempt to reuse verified retained work. The helper permits a signed retry against the recorded rollback snapshot, or against an open attempt whose work still matches its opening snapshot. If the provider disappeared after editing and before an advance was prepared, rerunning in worktree mode preserves its changes. Automatically trusting newly dirty files after an interrupted provider could include unrelated edits in a later commit. Supporting that route in signed mode would require a way to distinguish phase edits from other edits made before the interruption.
  - |-
    The plan's helper command listed plan and log paths, while the routing rule also lets the caller select a spec. Both operations accept an optional spec path and use the sibling spec when no path is supplied. Inferring the sibling alone would keep the command smaller but drop explicit selection. Reversing this would change the helper arguments and the Phase 2 proxy contract.
  - |-
    The plan asks the driver to record the provider and model that ran. When Claudine knows the selected model, the driver records that value. When the provider chooses the model itself, the driver records the provider with the label default. Requiring a model would give more precise attribution and would require callers who rely on the provider's configuration to pass a model on restart. Changing this choice would require updating the driver's author field and testing the missing-model refusal.
  - |-
    Windows could not launch Goose with the full driver prompt on its command line. Claudine uses Goose's stdin mode for large headless prompts and applies the same command-line budget on every platform. A Windows-only fallback would preserve argv delivery of large prompts on Unix and would exercise a different launch path on macOS. Reversing this choice would restrict the fallback to Windows and move its large-prompt process proof to the Windows run.
  - |-
    The plan requires runtime acceptance to consume the immutable setup receipt. The successor plan requires a receipt reference and expected digest so the protected run can identify the author’s exact receipt after the separate pin merge. A protected artifact ID alone would require fewer inputs and tie receipt lookup to the forge's artifact retention. A digest in committed configuration would be durable and need an update when setup changes. Either option would change the Phase 5 workflow inputs and rollout receipts.
source_files_during_phase_1:
  - claudine/cli/Cargo.toml
  - claudine/cli/src/args.rs
  - claudine/cli/src/commands/implementation_phase.rs
  - claudine/cli/src/commands/implementation_phase/document.rs
  - claudine/cli/src/commands/implementation_phase/git.rs
  - claudine/cli/src/commands/implementation_phase/journal.rs
  - claudine/cli/src/commands/implementation_phase/tests.rs
  - claudine/cli/src/commands/mod.rs
  - claudine/cli/src/main.rs
  - claudine/cli/src/telemetry.rs
  - claudine/cli/tests/l1/implementation_phase_cli.rs
  - claudine/cli/tests/l1/level1_provider_overlay_home.rs
  - claudine/cli/tests/l1/main.rs
docs_updated_during_phase_1:
  - claudine/docs/dependencies.md
  - features/2026-11-18-evidence-pipeline-readiness/plan.md
docs_created_during_phase_1:
  - features/2026-11-18-evidence-pipeline-readiness/implementation-log.md
skills_files_updated_during_phase_1:
  - .claude/skills/claudine/SKILL.md
packages:
  - claudine-cli
  - claudine
source_files_during_phase_2:
  - claudine/cli/src/commands/wrap/profile/goose.rs
  - claudine/cli/src/commands/wrap/profile/mod.rs
  - claudine/cli/src/commands/wrap/profile/tests/positional.rs
  - claudine/cli/tests/bin/fake_goose/main.rs
  - claudine/cli/tests/common/mod.rs
  - claudine/cli/tests/common/provenance.rs
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_finish-before-exit.md
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_frontmatter_edits.md
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_slow-tests-fail.md
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_test-scope.md
  - claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md
  - claudine/cli/tests/fixtures/shipped_implement_route/_implement/implement-plan.md
  - claudine/cli/tests/fixtures/shipped_implement_route/shipped-hashes.json
  - claudine/cli/tests/l1/compose_initialize_acceptance.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/level2/level2_lifecycle_control.rs
  - claudine/cli/tests/prompts/implementation_phase.rs
  - claudine/cli/tests/prompts/main.rs
  - claudine/cli/tests/prompts/shipped_prompt_contract.rs
  - claudine/cli/tests/prompts/shipped_prompt_route_drift.rs
  - claudine/cli/tests/prompts/shipped_prompts.rs
  - prompts/_implement/implement-feature.md
  - prompts/_implement/implement-plan.md
  - prompts/implement.md
docs_updated_during_phase_2:
  - claudine/README.md
  - claudine/docs/topics/flow-control/lifecycle.md
  - features/2026-11-18-evidence-pipeline-readiness/implementation-log.md
  - features/2026-11-18-evidence-pipeline-readiness/plan.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
  - .claude/skills/claudine/SKILL.md
  - .claude/skills/os/windows.md
  - claudine/docs/use-skills/use-claudine/lifecycle.md
phase_attempt:
  phase: 3
  id: c0583751-3c49-4cd6-ba04-9d39f5764d4e
source_files_during_phase_3:
  - claudine/cli/tests/l1/agent_text_is_data.rs
  - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
docs_updated_during_phase_3:
  - features/2026-11-13-r2-evidence/plan.md
  - features/2026-11-18-evidence-pipeline-readiness/implementation-log.md
  - features/2026-11-18-evidence-pipeline-readiness/plan.md
docs_created_during_phase_3:
  - features/2026-11-18-evidence-pipeline-readiness/rollout-rehearsal.md
skills_files_updated_during_phase_3: []
source_code:
  - claudine/cli/Cargo.toml
  - claudine/cli/src/args.rs
  - claudine/cli/src/commands/implementation_phase.rs
  - claudine/cli/src/commands/implementation_phase/document.rs
  - claudine/cli/src/commands/implementation_phase/git.rs
  - claudine/cli/src/commands/implementation_phase/journal.rs
  - claudine/cli/src/commands/implementation_phase/tests.rs
  - claudine/cli/src/commands/mod.rs
  - claudine/cli/src/main.rs
  - claudine/cli/src/telemetry.rs
  - claudine/cli/tests/l1/implementation_phase_cli.rs
  - claudine/cli/tests/l1/level1_provider_overlay_home.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/src/commands/wrap/profile/goose.rs
  - claudine/cli/src/commands/wrap/profile/mod.rs
  - claudine/cli/src/commands/wrap/profile/tests/positional.rs
  - claudine/cli/tests/bin/fake_goose/main.rs
  - claudine/cli/tests/common/mod.rs
  - claudine/cli/tests/common/provenance.rs
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_finish-before-exit.md
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_frontmatter_edits.md
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_slow-tests-fail.md
  - claudine/cli/tests/fixtures/frozen_prompts/prompts/_test-scope.md
  - claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md
  - claudine/cli/tests/fixtures/shipped_implement_route/_implement/implement-plan.md
  - claudine/cli/tests/fixtures/shipped_implement_route/shipped-hashes.json
  - claudine/cli/tests/l1/compose_initialize_acceptance.rs
  - claudine/cli/tests/level2/level2_lifecycle_control.rs
  - claudine/cli/tests/prompts/implementation_phase.rs
  - claudine/cli/tests/prompts/main.rs
  - claudine/cli/tests/prompts/shipped_prompt_contract.rs
  - claudine/cli/tests/prompts/shipped_prompt_route_drift.rs
  - claudine/cli/tests/prompts/shipped_prompts.rs
  - prompts/_implement/implement-feature.md
  - prompts/_implement/implement-plan.md
  - prompts/implement.md
  - claudine/cli/tests/l1/agent_text_is_data.rs
  - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
  - claudine/cli/tests/l1/implement_plan_commit_message.rs
documentation:
  - claudine/docs/dependencies.md
  - features/2026-11-18-evidence-pipeline-readiness/plan.md
  - features/2026-11-18-evidence-pipeline-readiness/implementation-log.md
  - .claude/skills/claudine/SKILL.md
  - claudine/README.md
  - claudine/docs/topics/flow-control/lifecycle.md
  - .claude/skills/os/windows.md
  - claudine/docs/use-skills/use-claudine/lifecycle.md
  - features/2026-11-13-r2-evidence/plan.md
  - features/2026-11-18-evidence-pipeline-readiness/rollout-rehearsal.md
phase_result:
  phase: 3
  id: "c0583751-3c49-4cd6-ba04-9d39f5764d4e"
  status: complete
  checks:
    - command: "just distribution-test"
      outcome: passed
      evidence: "499 tests passed. Distribution, bootstrap provenance and R2 release-proof fixtures."
    - command: "python3 -m unittest discover -s scripts/ci -p 'test_evidence_client.py'"
      outcome: passed
      evidence: "19 tests passed."
    - command: "python3 -m unittest discover -s scripts/ci -p 'test_setup_evidence_client.py'"
      outcome: passed
      evidence: "35 tests passed, including the CLI pin round trip."
    - command: "cd evidence-client && BISCUIT_TEST_NARROW='test(/(^|::)(cutover|hosted|migration)::/)' just test"
      outcome: passed
      evidence: "54 tests passed, 439 filtered out, zero slow tests."
    - command: "cd claudine && BISCUIT_TEST_NARROW='test(claudine_schema_shipped_corpus::)' just test"
      outcome: passed
      evidence: "73 tests passed, including the four frozen snippets and the previously failing inventory guard, with zero slow tests."
    - command: "cd claudine && just test"
      outcome: passed
      evidence: "12,680 tests passed, with 15 pre-existing ignored cases. The focused post-edit results replace one slow two-launch test with two passing cases. Combined final coverage is 12,681 tests."
    - command: "cd claudine && BISCUIT_TEST_NARROW='test(agent_text_is_data::)' just test"
      outcome: passed
      evidence: "35 tests passed, including both replacement cases. Timing verified by the same-binary run and exact isolated checks."
    - command: "NEXTEST_TEST_THREADS=1 cargo nextest run --binaries-metadata /tmp/rb-readiness-0jYR5h/binaries.json -E 'binary_id(=claudine-cli::l1) & test(agent_text_is_data::)'"
      outcome: passed
      evidence: "35 tests passed with zero slow tests. The eight exact single-test reruns passed in 0.474–1.110 seconds. All timings are recorded in Phase 3."
    - command: "cd claudine && just lint"
      outcome: passed
      evidence: "Diagnostic transport and lifecycle document guards and Clippy passed for all five packages."
    - command: "just check-tier-coverage claudine"
      outcome: passed
      evidence: "Zero stranded tests. Both changed targets select their added tests at L1."
    - command: "cd tools/test-toolkit && BISCUIT_ARCHIVE_GUARD_PLAN=/tmp/rb-readiness-0jYR5h/archive-guard-plan.json just archive-path-guard"
      outcome: passed
      evidence: "2 guard tests passed. Both changed Rust files checked, zero violations."
    - command: "git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py"
      outcome: passed
      evidence: "change_class package, packages claudine, claudine-cli, test-toolkit and darkmatter. The unchanged direct reverse dependency claudine-contract passed in the area suite."
    - command: "ruby -r yaml -r date -e <Phase 3 readiness validation script>"
      outcome: passed
      evidence: "Four unique-key frontmatter blocks parsed, phase totals 3 and 7, successor phase 1, protected dispatch input and workflow phase ownership checks passed, and six production receipts remain Outstanding."
    - command: "git diff --check -- <changed feature documents and tests>"
      outcome: passed
      evidence: "Tracked whitespace check and untracked rehearsal check passed."
    - command: "md get <plan and log> source_code documentation"
      outcome: passed
      evidence: "Both cumulative inventories match, with 39 source paths and 10 documentation paths. Phase fields and the successor environment allowlist were read back as well."
completed_phase: 3
implemented: true
---

# Implementation Log for 2026-11-18-evidence-pipeline-readiness (3 phases)

## Phase 1

Test design recorded before implementation. All helper cases are L1. The typed begin and finish entry points exercise the same logic as the hidden CLI.

| Requirement | Planned verification |
| --- | --- |
| Current result is required and phase identity survives retry | Temp Git worktree with a runner-generated attempt. Exercise absent, stale, blocked, and complete results. Assert diagnostics, provider-facing token, preserved log history, plan phase, HEAD, and index. F2 for Git and Darkmatter persistence, F1 for result shapes. |
| Markdown and journal validation fail closed | Start with the kinded plan and real runner-generated log and journal. Mutate individual fields or document shapes, assert located errors and unchanged downstream state. Round-trip through the helper and exercise the actual hidden CLI on success and representative invalid frontmatter and journal inputs. F2 for Darkmatter and process wiring. |
| Worktree advancement and restart | Interrupt before and after the plan replacement. Assert rollback or verified advance, prior field restoration, inert history, terminal token and no Git writes. F2 for filesystem and Git observations. |
| Signed transaction and recovery | Use real disposable Git repositories and a deterministic signing/verification seam. Assert one explicit argv commit, exact parent and records, index synchronization, failed signing rollback, exact retained retry, and refusal of an unrelated HEAD or concurrent index edits. F2 for Git; the signing credential boundary is stubbed. |

Implementation uses one private staging index in signed mode. Git hooks see that index and the commit incorporates its exact tree. Failed signing leaves the caller's actual index unchanged. On restart, a verified signed HEAD with the expected parent, tree and receipts lets the helper synchronize the caller's index and finish the advance. Worktree mode publishes by replacing the plan atomically after the log and any final spec edits.

Worktree recovery deliberately tracks absence separately from explicit null, and validates the observed plan pointer before applying any rollback. The helper adds optional `--spec` on both operations so Phase 2 can pass the actual spec selected by the proxy, with a sibling `spec.md` as the direct-call default.

The first focused run passed all 13 in-process tests. The two CLI tests reached their final assertions and exposed a fixture assumption: Git can create an empty index when making the initial empty commit. The tests now record the fixture's actual index before launch and compare it after, and the invalid input cases run separately. A disposable SSH-signed Git fixture also ran the compiled helper successfully, verified the resulting signature, checked its parent and clean index, and observed the terminal token.

The existing regression `shell_nonzero_at_terminal_does_not_route_to_failure` establishes that an ordinary shell error on the success stack does not route to failure. The helper provides the explicit result for the Phase 2 guard. No live prompt changed in this phase.

The required scope command, `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`, returned `change_class: package`, `packages: [claudine-cli, test-toolkit, claudine, darkmatter]`, `source_packages: [claudine-cli]`, and no reverse dependencies. The full status includes other plans already in the worktree. The directly changed source belongs to Claudine and requires both area gates. The source files and dependency notes for this phase are listed in frontmatter.

The signed-index review identified a separate Git boundary: `git status` can hide a dirty file marked assume-unchanged or skip-worktree, even though staging from a fresh private index would pick it up. The test `signed_begin_refuses_git_flags_that_hide_dirty_paths` uses the exact Git flags and checks that the helper opens no attempt or journal. It is L1, F2 against Git's index output.

### Targeted verification

`cd claudine && just test-cli implementation_phase` passed all 18 tests with none at or above five seconds. The positional filter selects the same tests as `test(implementation_phase)` without the nested Just recipe losing shell quotes. The two invalid CLI inputs and the CLI round trip also passed in isolated reruns. `just check-tier-coverage claudine` found zero stranded tests. These paths are selected by the binary's unit-test target and the declared L1 integration target.

| Boundary | Targeted tests |
| --- | --- |
| Current attempt, blocked or missing proof, retry and archival | `provider_exit_alone_blocker_and_stale_completion_never_advance`, `result_field_matrix_refuses_before_writing_runner_fields` |
| Strict YAML/JSON parsing and located field refusal | `plan_and_markdown_loader_matrix_matches_native_fields_and_legacy_defaults`, `nested_yaml_duplicate_on_finish_leaves_original_attempt_open`, `journal_json_matrix_rejects_ambiguity_without_advancing_or_replacing` |
| Filesystem commit point, final flags, lock and isolation | `worktree_success_recompose_and_final_receipt_leave_git_untouched`, `abandoned_worktree_journal_recovers_on_each_side_of_plan_replacement`, `active_lock_and_outside_paths_refuse_without_opening_an_attempt`, `linked_worktree_keeps_its_attempt_journal_and_advance_local` |
| Signed argv, exact commit, index and recovery | `signed_success_uses_one_commit_and_synchronizes_the_index`, `denied_signing_restores_authored_values_and_retains_exact_retry_snapshot`, `signed_precommit_recovery_rolls_back_with_old_or_new_pointer`, `signed_head_reconciles_without_resigning_and_restores_runner_fields`, `unrelated_head_or_pointer_and_concurrent_index_are_refused`, `signed_begin_refuses_git_flags_that_hide_dirty_paths` |
| Shipped binary and ordinary kinded plan round trip | `hidden_helper_round_trips_a_runner_attempt_without_configuration_or_git_writes`, `hidden_helper_reports_invalid_plan_before_opening_an_attempt`, `hidden_helper_reports_invalid_journal_before_opening_an_attempt` |

The helper probe exercised the shipped binary. The prompt invocation, actual preflight, and provider launch counts depend on the new driver wiring and are assigned to Phase 2.

### Broader verification

The final `GIT_TERMINAL_PROMPT=0 just cross-check claudine-cli --os windows implementation_phase` passed all 18 selected archive tests, including the index-flag case, with none at or above five seconds. An earlier Windows run passed the 17 tests available before that case was added. The targeted runs excluded the rest of the package suite. The rig used synthetic snapshots for these filtered runs and reported that they did not qualify for publication against the local HEAD.

The Claudine L1 inventory identified these 15 existing `#[ignore]` cases. Every new helper test was selected.

- `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_a4_group_step`
- `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_c1_group_leg_state`
- `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_c3_container_snapshots`
- `claudine pipeline_spike::tests::prediction::pipeline_spike_c7_literal_hint_prediction`
- `claudine pipeline_spike::tests::prewarm::pipeline_spike_c6_prewarm_batch`
- `claudine-cli::l1 completion_perf::perf_compose_empty_partial_meets_target`
- `claudine-cli::l1 completion_perf::perf_compose_long_prefix_meets_target`
- `claudine-cli::l1 completion_perf::perf_enter_compose_partial_meets_target`
- `claudine-cli::l1 completion_perf::perf_inline_compose_empty_partial_meets_target`
- `claudine-cli::l1 compose_ttff_perf::compose_emits_first_stderr_byte_within_budget`
- `claudine-cli::l1 system_prompt_perf_bench::bench_raw_darkmatter_compose_passes`
- `claudine-cli::l1 system_prompt_perf_bench::bench_request_topology_probe_and_reuse`
- `claudine-cli::l1 system_prompt_perf_bench::bench_resolve_and_prepare_step_by_step`
- `claudine-cli::l1 system_prompt_perf_bench::bench_system_prompt_resolution_cold_and_warm`
- `claudine-cli::bin/claudine completion::schema_completion::tests::x2_spike::x2_spike_alternative_walks`

The initial area `just test` passed 7,935 tests and stopped on `error_guards::production_sources_pass_every_scan_backed_guard`, leaving 4,734 eligible tests unstarted. The lint recipe's transport step found the same failure. The isolated guard reproduced it. The helper now wraps I/O and parsing errors with located context and retains their typed causes through the rendering boundary, where it sanitizes the displayed message. The isolated guard and all 18 helper tests passed on the corrected source.

Nextest's experimental `--rerun` could not resume a run recorded with the repository defaults. The remaining-run filter was derived from the exact initial test inventory minus all 7,935 `PASS` identities. It includes the previously failing guard and the 4,734 unstarted cases. The unchanged passing tests were carried forward, and the helper suite was re-run on the corrected source.

The remaining-run selection was checked against a fresh Nextest listing and matched all 4,735 pending identities exactly. The final `cd claudine && just lint` passed the diagnostic transport tests, lifecycle document guard, and Clippy for all five packages. The native Windows run on the corrected source passed all 18 targeted tests in 4.442 seconds with no slow tests.

The resumed area run passed 1,915 additional cases and stopped on `spawn_site_guard::migrated_l1_tests_keep_the_isolation_the_builder_gave_them`. Its isolated rerun reproduced a fixture-source issue. The CLI fixture's host-side Git setup now uses explicit `git -C` arguments, following the existing fixture pattern. Every Claudine launch still uses `CliProcessFixture`. The next inventory subtraction carries forward 9,850 distinct passing cases and leaves 2,820, including the guard.

Three shell fixture cases cleared the timing rule after isolated measurement. The existing provider-overlay activation test remained slow in two isolated runs (9.184 and 9.145 seconds). It contained eleven sequential CLI launches. Each existing activation route is being moved to a named L1 test using the same fixture and assertions. A coverage guard checks that every row in the case table has a test. The original slow input was the complete eleven-row table. The split retains all rows, including the inline path with no selector and both direct and composition launches.

The fixture-source guard passed on the corrected Git invocation, and all 18 helper tests passed again. The final remainder filter matched exactly 2,820 identities. The overlay split retained one L1 test for each of `activation_home_{claude,codex,gemini,kimi,pi,qwen}_repo`, `activation_home_codex_repo_prompt`, `activation_home_{codex,gemini}_mcp`, `activation_home_opencode_inline_mcp`, and `activation_home_compose_codex_repo`, plus `activation_home_schedule_covers_the_case_table`. All twelve passed. The tests still observe the provider and its nested tools through the process boundary.

The host has 10 cores. The resumed area run had a one-minute load average of 23.35 when the first slow tests were reported and 15.35 when the fourth was reported. Isolated reruns used a Nextest exact-name filter with one test thread.

| Test | Loaded run | Isolated measurements |
| --- | --- | --- |
| `guarded_shell_values::a_selected_lifecycle_guard_passes_its_commit_message_as_one_argument` | 5.120 s | 5.143 s at 16.16 load, then 4.941 s at 11.51 |
| `guarded_shell_values::a_prompt_documents_with_value_settles_under_the_sequence_approval` | 5.211 s | 5.053 s at 19.94 load, then 4.994 s at 13.05 |
| `guarded_shell_values::a_retried_attempt_dispatches_the_overlays_guarded_value` | 5.344 s | 4.798 s at 21.19 load |
| `level1_provider_overlay_home::every_activation_reason_leaves_the_launch_home_variables_unchanged` | 5.302 s | 9.184 s at 18.55 load and 9.145 s at 12.33, replaced by the eleven individual route tests |
| `level1_provider_overlay_home::activation_home_codex_mcp` | 5.108 s with host load above 20 | 4.598 s |

The final area segment passed all 2,820 tests without a slow case. Comparing the union of the area passes with the original inventory yielded every one of its 12,670 eligible tests. Replacing the old overlay matrix test with its eleven L1 cases and coverage guard gives 12,681 distinct passing tests for the current suite. The fifteen ignored cases are listed above. No timing failures remain under the isolated-measurement rule. The final `just _lint claudine-cli` passed after the test-only fixture and timing fixes.

Phase 1 is implemented and ready for review. Both Phase 1 checkboxes are checked. The working repository has no staged changes. The driver wiring and provider stand-in tests are assigned to Phase 2.

## Phase 2

Test design recorded before editing the driver. The affected boundary is the shipped prompt, through Claudine's compose loader, approval preflight, lifecycle executor, provider process, and the phase helper's Git and Markdown persistence (F2, opt-in prompt tests). Phase 1's in-process matrix owns validation of journal and receipt fields. This phase uses representative bad receipts to prove lifecycle wiring.

| Behavior | Observable regression check |
| --- | --- |
| Zero-exit provider with missing, blocked, stale or malformed receipt | One provider launch, failure diagnostic with receipt location, no success announcement, no phase advance or Git mutation. The missing receipt reproduces the old exit-zero behavior. |
| Valid current result and a two-phase loop | Launch history includes the rendered phase and the plan/log records visible to each provider. Phase 2 sees the persisted Phase 1 receipt. Read the final records, invoke again, and prove no provider launches after the terminal pointer. |
| Reconciliation changes the phase seen by start | An interrupted signed advance with a verified commit resumes at the reconciled phase even when the composed phase is stale. An exhausted recomposition must fail before launch. |
| Explicit commit and typed permissions | Use a plan path with spaces and the original message `msg with spaces; and $chars`. Worktree mode preserves HEAD and index with a caller message. Signed mode takes the exact message as one argument, and a denied commit can be resumed. Exact-only approval blocks before either the helper or provider runs. |
| Direct invocation, explicit-plan router, spec router and feature proxy | Run the shipped artifacts. Check pending-review precedence separately and prove the legacy orchestrator input still uses verified per-phase launches. |

The shipped driver captures the helper result during each lifecycle event, uses a guarded shape-approved argument for the phase and UUID, and checks the helper's exit before reporting success. Worktree mode leaves Git unchanged even when the caller supplies a commit message. The implementation and feature routers forward the plan, spec, log, and commit inputs while a spec-only invocation retains pending-review precedence. The log is created during begin, after approval and baseline checks.

The first live runs found two integration constraints. File values used by the shell runner need to be absolute because it executes beside the prompt. A signed recovery can change the plan while the primary loop already holds the old counter. The start event now updates that counter from disk before applying the retry overlay, and the recovered provider receives Phase 2 on its first launch.

The two work items from Wave 1 are checked in the plan. The executable prompt files, fixture files, tests, docs, and skills are listed in the Phase 2 metadata. The previous implicit-commit L1 tests and terminal tests were replaced with opt-in process tests. The synthetic routing copies still create a log for the existing initialization regressions.

The affected-scope command `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` reported `change_class: package`, `packages: [claudine-cli, test-toolkit, claudine, darkmatter]`, `source_packages: [claudine-cli]`, and no direct reverse dependencies. The Claudine test and lint gates are required.

### Targeted verification

The Claudine `test-prompts` recipe ran all 29 selected driver, router, drift, and logging tests. The selection used `BISCUIT_TEST_NARROW='test(implementation_phase) | test(shipped_implement) | test(implement_plan_logging)'` because Nextest combines a second `-E` with the recipe's L1 filter by union. A follow-up run reused the exact built binaries with Nextest's `--binaries-metadata` and added the schema/expression and lifecycle grammar tests. All 31 tests passed, with zero slow tests. The other 65 opt-in tests were outside the selection.

| Requirement | Targeted tests |
| --- | --- |
| Current completion identity, persistence between phases, completed-plan restart, and worktree mode with a caller message | `implementation_phase_advances_only_after_each_provider_records_current_proof`, `implementation_phase_explicit_plan_reaches_the_completed_driver_before_review` |
| Refusal after a zero exit and reporting the recorded prerequisite | `implementation_phase_rejects_missing_result_after_zero_exit`, `implementation_phase_reports_the_blockers_prerequisite`, `implementation_phase_rejects_a_stale_result`, `implementation_phase_rejects_a_quoted_phase_in_the_result` |
| Typed argv and no helper or provider on denied approval | `implementation_phase_denied_preflight_starts_neither_helper_nor_provider`, `implementation_phase_denied_signature_preserves_argv_and_index`, `implementation_phase_retries_a_denied_signed_commit_in_worktree_mode` |
| Restart after the signed HEAD transition and bound the recovery retry | `implementation_phase_recomposes_after_interrupted_signed_advance`, `implementation_phase_second_recompose_fails_before_launch` |
| Large Goose prompts and the argv boundary | `goose_long_headless_prompt_uses_stdin_at_the_inline_command_limit`, `goose_headless_resume_counts_escaped_and_utf16_units`, and the shipped-driver cases on native Windows |
| Both routers, optional spec, custom log and handoff, and pending-review precedence | `implementation_phase_explicit_plan_supports_no_spec`, `implementation_phase_spec_router_opens_the_default_log`, `implementation_phase_feature_proxy_uses_verified_driver_for_legacy_orchestrator`, `shipped_implement_router_prefers_an_unimplemented_review_over_the_completed_plan` |
| Shipped artifact, schema, fixtures, logging and routing contracts | `shipped_implement_prompts_have_not_drifted_from_their_fixture`, `shipped_implement_fixture_preserves_the_schema_and_loop_semantics`, `shipped_implement_fixture_body_matches_the_shipped_body`, and the existing `shipped_implement` and `implement_plan_logging` cases |

Four cold-run timings crossed five seconds. On macOS a Cargo invocation recreates the executable's inode and the OS checks its code signature on the first exec. The four tests passed alone after warming the exact executable after Cargo's build step. The measured one-minute load was 10.15, 10.15, 9.41, and 9.54, respectively, on a ten-core host. The 31-test run also stayed under the limit.

| Case | First gate | Isolated, same executable | Final targeted suite |
| --- | ---: | ---: | ---: |
| Denied preflight | 5.419 s | 1.094 s | 1.146 s |
| Two-phase proof and terminal restart | 8.643 s | 4.197 s | 4.249 s |
| Denied signature and retry | 9.225 s | 4.623 s | 4.764 s |
| Interrupted signed publication | 5.005 s | 4.673 s | 4.895 s |

Native Windows reproduced launch error 206 with the full shipped prompt. The test reached preflight and passed the helper's begin step. Goose received the composed Markdown as one command-line argument, and Windows refused the oversized command. Before changing provider delivery, the existing short Goose argv test and the failing shipped-driver cases formed the control and regression. The new profile test will assert that long instructions move to stdin for fresh and resumed headless launches, including command-line expansion from quotes. The shipped-driver tests will exercise stdin through the actual wrapper and assert the whole prompt reaches the stand-in. Goose documents its stdin mode as `goose run --instructions -`. [Goose task guide](https://goose-docs.ai/docs/guides/running-tasks/#with-stdin)

The Windows recheck passed all 12 selected tests and had zero slow tests. The previously slow two-phase test took 4.617 seconds after separating the completed-plan check and letting the fixture find the compiled helper on PATH. Signed refusal and the separate worktree retry took 3.788 and 3.734 seconds. The native Windows invocation was `GIT_TERMINAL_PROMPT=0 just cross-check claudine-cli --os windows --features prompt-tests,test-fixtures --test prompts -j 1 implementation_phase`. Sixty-four unrelated opt-in cases were filtered out. The two POSIX-only cases use a shell shim or hook and were exercised on macOS.

### Area verification

The first Claudine `just test` segment passed 7,485 cases and stopped on three frozen router tests. Their common staging path used the older transclusion list and missed four files read by the new body. The fix adds those four frozen inputs and stages them for the existing regression. All three failed names passed in isolation in 1.265–1.295 seconds. The area retry measured 5.749–5.763 seconds on the first executions of a fresh binary inode.

The next segment carried forward those passes and stopped at the dispatch inventory guard. Its isolated rerun confirmed the inventory counted two new `Provider::Goose` references from tests under `src/`. The tests now call the Goose profile directly. The guard passed in isolation in 0.449 seconds. The area test inventory then had 12,676 eligible cases and 15 pre-existing ignored cases. The remainder filter included exactly the 4,867 identities with no recorded pass, including the two new Goose profile tests.

The third segment passed 2,040 more cases and stopped on three spawn-isolation checks. The prompt fixture's helper search used raw binary and PATH access at the call site. The fixture now opts into the compiled helper's directory through `CliProcessFixture`'s builder, retaining the fixture's binary directory first. The three guards passed individually in 0.223–0.274 seconds. This moved the same Windows PATH order behind the shared builder.

The last `just test` segment passed all 2,827 selected cases with zero slow tests. The union of all passes matches every one of the final inventory's 12,676 eligible identities, including both Goose delivery unit tests. Fifteen tests are ignored in the area. They are the same named tests listed in Phase 1, as verified from the final inventory. No direct reverse-dependent packages were selected.

The first three slow rows below occurred at the start of the second area segment. The fourth occurred at the start of the third segment. The shared host's one-minute load ranged from approximately 13 to 15 near those run starts, on ten cores. The isolated timing runs used the same compiled executables after the Cargo build step, with one Nextest thread. The one-minute load before those runs was 13.65.

| Area case | In the suite | Isolated |
| --- | ---: | ---: |
| `the_shipped_router_excludes_the_reported_guarded_log_include_in_phase_one` | 5.749 s | 1.252 s |
| `the_shipped_router_implements_a_spec_whose_log_does_not_exist_yet` | 5.749 s | 1.254 s |
| `the_shipped_router_reaches_the_reported_guarded_log_include_in_a_later_phase` | 5.763 s | 1.268 s |
| `a_resumed_attempt_reads_the_map_its_document_captured` | 5.129 s | 0.733 s |

The initial `just lint` passed all five Claudine packages. `just check-tier-coverage claudine` found zero stranded tests. `just publish-skills` completed, and the installed caller skill contains the driver restart and commit opt-in instructions. The obsolete implicit-commit test file `claudine/cli/tests/l1/implement_plan_commit_message.rs` was removed.

The detached tmux checks `level2_lifecycle_shipped_implement_direct_runs_every_phase` and `level2_lifecycle_shipped_implement_route_matches_direct_run` both passed with the tmux backend required. The remaining 301 L2 cases were filtered out. The package CLI Clippy check passed after the shared fixture builder change.

The final Windows verification after the fixture builder change passed 12 of 12 selected driver cases in 33.650 seconds, with zero slow tests. The two-phase case took 4.606 seconds.

The macOS shipped-prompt follow-up found that the older review-precedence fixture recorded only argv. The exact case reproduced the missing body even though routing had reached Goose. The shared provenance stub now records any stdin prompt as well, covering both short review prompts and large composed ones through the same assertions.

The corrected review-precedence case passed alone in 1.374 seconds. The closing macOS run passed 33 shipped-prompt tests and 53 L1 provenance checks with zero slow tests. The selection included the two schema and lifecycle corpus checks, the signed recovery case, the routing snapshots, and the ordinary caller-file boundary checks. The closing CLI Clippy check passed for both test targets with `prompt-tests,test-fixtures` enabled.

All three Phase 2 tasks are checked. The plan and implementation log metadata parse, and the source inventory and handoff are ready for Phase 3.


### Phase 3 attempt c0583751-3c49-4cd6-ba04-9d39f5764d4e

## Phase 3

The changes in this phase are the successor plan and the readiness records. The successor starts at Phase 1 of seven under the explicit worktree driver and keeps its existing spec, caller ledger, historical log and prior proof. Its empty environment allowlist uses stand-ins for implementation. Operator provisioning, protected runs, merges and retirement follow review.

| Successor phase | Rule or rollout checkpoint |
| --- | --- |
| 1 | Preserve the Rust baseline, source inventory, log and qualifying proof. Rule 20 starts the verified driver with the explicit plan. |
| 2 | Rules 2–4 and 6–11 govern committed-main authority, scoped credential outcomes, provenance, the public inbox and object ordering. Share discovery ceilings across retries. An unreadable durable lane cannot turn a pending pass into reuse. |
| 3 | Rules 14–16 protect release proposals and accepted release proof separately from hosted ingestion. |
| 4 | Rules 5 and 12–13 govern successful and refusal acknowledgments, exact leases, protected recovery, historical fallback, and canonical workflow integration. The PR health workflow keeps ordinary branch pushes, and both push workflows exclude inbox refs. The workflow contract belongs to this phase. |
| 5 | Rules 4 and 17–19 give author setup and protected runtime separate capability checks and receipts. Bootstrap and pin bind exact run heads. Monitoring, cutover and migration verify the required source runs and admitted main. |
| 6 | Rules 17–18 bind retirement to a protected inventory and exact ownership, with explicit must-survive reads. Stage caller cleanup and Worker removal for their respective production receipts. |
| 7 | Rehearse the complete integrated sequence with fake forge, Git refs and storage. Production receipts stay outstanding after implementation. |

R2 owns the submission envelope, ingress, acknowledgments, candidate adapter and protected integration. Any-host evidence owns producer proof outside the envelope. Merge-triggered OS runs owns scheduling, admission and infrastructure retries. OS failure reports owns the immutable `rb/runs/{run_id}/{attempt}/` schema. Release process owns the draft Release PR and release-only proof. Publish-more-channels owns npm and PyPI setup. The Rust CI planner owns scope-note replacement. Python retirement refreshes its inventory after caller consolidation and planner migration. The earlier Rust evidence client design is superseded by R2. Change detection is independent and treats insufficient evidence as advisory. Each feature retains its own lifecycle and completion criteria.

The [rollout rehearsal](rollout-rehearsal.md) records the exact receipt keys and first safe retry for all six steps. The setup receipt uses an immutable reference and digest, while protected jobs independently prove the runtime access they need. Static inspection confirmed the checked-in App, writer and metrics bindings and the existing distinction between CI's main-only push and PR health's main exclusion. The future inbox exclusion and protected dispatches are assigned to the successor. No live workflow was dispatched, and no live mutations were made.

### Requirement-to-test mapping

Phase 3 changes planning and rehearsal documents. It changes no executable parser, configuration loader or shipped prompt. The inherited fixture coverage repair adds cases to the existing Claudine L1 target. The existing fixtures below prove current behavior at the Python CLI/tool and Rust L1/F2 boundaries. The committed-main authority, inbox workflow and exact retirement sequence are tabletop outcomes for the successor's integrated test.

| Requirement | Fixture result |
| --- | --- |
| Exact-head notes bootstrap, five digests and refusal on a changed head or malformed certificate | Distribution `BootstrapProofTests`, `BootstrapCertificateTests` and `BootstrapRunTests`. `just distribution-test` exited 0, 499 passed. |
| Validate release/provenance and refuse digest/version/compatibility mismatches | Setup `GeneratorTests` and `InstallTests`, including the pin generator CLI round trip. `python3 -m unittest discover -s scripts/ci -p 'test_setup_evidence_client.py'` exited 0, 35 passed. |
| Capture the current bucket-control authority baseline | Python `AuthorityTests` and the Rust CLI and library `cutover` modules. `python3 -m unittest discover -s scripts/ci -p 'test_evidence_client.py'` exited 0, 19 passed. |
| Read-only inventory, replay after interruption, preserve missing-report history and isolate rollback output | Rust `migration` modules in both consolidated L1 targets. The focused run included `import_dry_run_plans_the_inventory_and_writes_nothing`, `import_resumes_after_an_interrupted_write_without_repeating_an_effect`, and `export_writes_post_cutover_failures_back_to_notes_in_an_isolated_repository`. |
| Validate retained hosted data and gate distribution on independent authorization | Rust `hosted` modules and distribution `GitHubR2ProofTests`. The focused command `cd evidence-client && BISCUIT_TEST_NARROW='test(/(^|::)(cutover|hosted|migration)::/)' just test` exited 0, 54 passed, 439 filtered out, zero slow tests. |
| Start, advance and restart the actual shipped successor driver using disk receipts | Reused Phase 2's final macOS 33-prompt and native Windows 12-driver receipts. The Phase 2 cases exercised the disposable repository, two-phase control, refusals and same-invocation restart. |
| Setup and retirement capability refusal and survival | Checked the committed bindings and replayed the six tabletop rows. Production checks remain outstanding and the successor owns the executable fake-forge and retirement verification. |

### Claudine gate regression

The full affected-scope invocation included inherited Phase 2 changes. Claudine's area suite passed 5,728 tests before `claudine_schema_shipped_corpus::every_shipped_document_has_one_test` failed. The difference was exactly the four new frozen fragments `_finish-before-exit.md`, `_frontmatter_edits.md`, `_slow-tests-fail.md`, and `_test-scope.md`. The inventory guard is the failing control. Each existing exact file gets one ordinary L1 schema-and-parser case, matching the existing frozen-fragment contract of no schema trigger, valid schema verdict and an accepting parser. The test cases read their own explicit fixtures and sit in the existing declared `claudine::l1` target. This is an F2 shipped-document contract with passive schema validation and lifecycle parsing. The tests preserve the original failing input and require the inventory guard to cover it.

The exact inventory guard reproduced the failure in 0.038 seconds. `BISCUIT_TEST_NARROW='test(claudine_schema_shipped_corpus::)' just test` from `claudine` then passed all 73 corpus cases with zero slow tests. The new cases are `frozen_cli_finish_before_exit` (0.317 s), `frozen_cli_frontmatter_edits` (0.316 s), `frozen_cli_slow_tests_fail` (0.276 s), and `frozen_cli_test_scope` (0.282 s). The guard passed in 0.028 seconds. A separate library-only invocation was canceled during compilation and replaced with the exact area-filtered rerun, which reused the full gate's compiled graph.

Before the test repair, the phase document paths alone classified as `change_class: documentation`, `packages: []`. The required full worktree command `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` selected the inherited work and the test repair with `change_class: package`, `packages: [claudine, claudine-cli, test-toolkit, darkmatter]`, `source_packages: [claudine, claudine-cli]` and `reverse_dependencies: [claudine-contract]`. Claudine's area gate includes the reverse dependency's tests. Phase 3 changes test code in that area. The checks use the existing portable schema corpus and established CLI fixture.

Claudine's full rerun passed all 12,680 selected tests and skipped the same 15 pre-existing ignored cases listed in Phase 1. Of four suite timings above five seconds, the second-run inline case remained over five seconds in isolation at 5.025, 5.518 and 5.061 seconds. It uses two complete CLI launches. Split the persistence and readback checks into two L1 cases with one CLI launch each. The first starts with the exact original authored document and verifies the saved literal and the prompt data needed by a fresh launch. The second stages the same persisted values and verifies the provider sees the exact original agent text through normal inline composition. The existing more complete `inline_agent_values_are_stored_as_data_and_read_back_exactly` case still exercises the full round trip in one fixture.

The replacement tests are `inline_agent_added_frontmatter_is_persisted_as_literal_data` and `inline_agent_added_frontmatter_is_read_back_exactly`. Both are ordinary L1 cases in `claudine-cli::l1` and keep the file and provider boundaries. `cd claudine && BISCUIT_TEST_NARROW='test(agent_text_is_data::)' just test` passed all 35 cases. The first eight after the rebuild crossed the timing threshold. The serial run against the same Nextest binaries passed all 35 with zero slow tests. Combining the full area pass and the post-edit module pass by test identity covers all 12,681 final eligible cases, including the 48 `claudine-contract` and 5,351 `claudine-cli` passes. The 15 existing ignored tests stayed skipped.

The full run was under load when Nextest reported the four flagged cases. The one-minute average was 18.89 on ten cores. The post-rebuild module run reported eight flagged cases near 5 seconds. The serial module run started at 9.08 and passed with zero slow tests. Each flagged case on the final tree was also isolated using the same built binaries and exact Nextest name filter.

| Agent-text case | Full suite | First isolated measurements | Post-edit parallel module | Final exact isolated |
| --- | --- | --- | --- | --- |
| `an_absent_property_in_an_authored_lifecycle_span_is_not_an_error` | 5.184 s | 5.015 s, then 4.590 s | 5.094 s | 0.474 s |
| `crlf_and_block_scalar_documents_keep_their_formatting` | 5.126 s | 5.022 s, then 4.756 s | 5.194 s | 0.608 s |
| `initialize_proxy_with_from_file_data_stays_inert_in_a_looping_target` | 5.554 s | 4.899 s | 5.385 s | 0.660 s |
| `inline_agent_added_frontmatter_survives_a_second_run` | 5.708 s | 5.025 s, 5.518 s, 5.061 s | Split into the next two cases | Covered by the replacements |
| `inline_agent_added_frontmatter_is_persisted_as_literal_data` | Added after this run | — | 5.292 s | 0.618 s |
| `inline_agent_added_frontmatter_is_read_back_exactly` | Added after this run | — | 5.322 s | 0.617 s |
| `inline_agent_values_are_stored_as_data_and_read_back_exactly` | Passed below 5 s | — | 5.812 s | 1.110 s |
| `lifecycle_field_from_a_stored_literal_token_is_sent_as_its_text` | Passed below 5 s | — | 5.296 s | 0.500 s |
| `lifecycle_field_from_agent_written_file_is_sent_verbatim` | Passed below 5 s | — | 5.127 s | 0.475 s |

`cd claudine && just lint` passed the diagnostic transport and document guards and Clippy for all five packages after the last edit. `just check-tier-coverage claudine` reported zero stranded tests. Both replacement cases are selected by the unchanged L1 target and filter. `cd tools/test-toolkit && BISCUIT_ARCHIVE_GUARD_PLAN=/tmp/rb-readiness-0jYR5h/archive-guard-plan.json just archive-path-guard` passed both guard tests, checking both changed Rust files with zero violations.

Ruby Psych parsed all four changed Markdown frontmatter blocks with unique keys. The readiness and successor plans have three and seven phase headings respectively. The successor has `phase: 1` and an empty environment allowlist. The six rollout steps match the successor's dispatch inputs and Phase 4 workflow assertion ownership. Feature-document whitespace checks passed, including the untracked rehearsal file. Phase 3's three tasks are checked. The implementation is ready for review, with the final result left to the verified driver to consume and all six production receipt groups outstanding.

## Post-implementation change (2026-11-20): helper removed

The author rejected the hidden `claudine implementation-phase` helper that
Phases 1–2 built (journal, lock, attempt UUIDs, and an exact-HEAD guard). That
guard discarded a completed r2-evidence Phase 5 because commits landed on the
branch while the phase ran. The phase driver now meets the spec's "Stop the
implementation runner at an incomplete phase" requirement with its own
lifecycle events:

- `start` deletes any `phase_result` from the log, so an earlier attempt's
  result cannot satisfy the current one
- `success` raises `error` unless `phase_result` names this phase as a number,
  is `complete`, and lists `checks`; a `blocked` result reports its reason and
  prerequisite. Only then does it write the plan's `phase`, the log's
  `completed_phase`, and, after the last phase, the `implemented` flags
- `commit_phase=true` makes a signed commit that includes the next-phase
  pointer; a failed stage or commit restores `phase` and leaves the work

Departures from the spec: earlier `phase_result` records are not kept in the
log frontmatter (each phase's log section remains), and there is no separate
reconciliation of an interrupted commit-mode advance; the plan's `phase` is the
only progress record. Coverage: `claudine/cli/tests/prompts/implementation_phase.rs`
(11 tests: two passes, completed plan, missing/blocked/stale/quoted results,
both routers, no spec, signed commit, refused commit).
