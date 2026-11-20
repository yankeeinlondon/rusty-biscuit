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
message_to_agent: |-
  Phase 2 should wire the hidden implementation-phase helper with an explicit phase, disk paths, mode and the UUID captured at start. Both calls accept optional --spec, with sibling spec.md as the default. Begin prints one of UUID, recompose, or complete. Finish prints nothing and exits nonzero for a blocker, malformed or stale receipt, or an already-closed attempt. The plan stores last_completed_attempt as a {phase, id} mapping. The log retains phase_attempt and the agent-authored phase_result until the next begin archives them. Pass the actual provider/model as --implemented-by. Run the real driver loader and stand-in cases in Phase 2 after wiring the prompt, which still uses the old path in Phase 1.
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
