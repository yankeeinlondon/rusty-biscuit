---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-30T16:40:08-08:00"
spec: 2026-12-30-git-merge-tree/spec.md
implemented: false
description: "A **feature** review of `2026-12-30-git-merge-tree/spec.md`"
feature: 2026-12-30-git-merge-tree/review-2.md
previous: 2026-12-30-git-merge-tree/review-1.md
---

# Review 2

The feature is production ready under this review's criteria. The previous
finding is verified fixed across every required instance in its repair ledger.
No new findings or decisions requiring an author are identified.

Reviewed the working-tree implementation, including the uncommitted repair,
against the specification, plan, implementation log, and previous review.
The review covered the shared Sniff comparison engine, Sniff's status preparation
and CLI rendering, Worktree's listing comparisons, Darkmatter's caller, and
corresponding documentation. Accepted decisions from review 1 remain accepted;
this review does not turn their explicit unsupported cases into new requirements.

## Previous Finding Verification

Review 1 contains one finding and no human rulings. Its repair ledger expands
that finding into 22 required instances, including controls and related
consumers. All 22 were checked. The tests below were read as well as run;
completion flags and the claimed `result: fixed` were not treated as evidence.

Test names in this table refer to Sniff's `status_report::tests`, the CLI's
`git_status_worktrees` integration module, or its `git_status_rendering` unit
module, unless another site is named. The verification section below gives
the commands and actual selected test counts.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Selecting a linked worktree from the main checkout mislabels its location | R1-F1.1–R1-F1.22 below | verified fixed | Library selection now supplies the selected checkout's facts; renderer distinguishes Selected from Current while prediction and physical flags stay launch-based. Regression tests and direct CLI reproductions agree. | Nothing |
| R1-F1.1 — Selection by branch from main | Identity, path, branch, available counts | verified fixed | `selecting_from_the_main_checkout_by_branch_describes_the_selection`; direct CLI reports Selected Worktree and feature-dir, without calling it main. | Nothing |
| R1-F1.2 — Selection by directory from main | Same facts through directory selection | verified fixed | `selecting_from_the_main_checkout_by_directory_describes_the_selection`; direct CLI agrees. | Nothing |
| R1-F1.3 — Refreshed selection from main | Identity plus gathered counts | verified fixed | `a_refreshed_selection_from_the_main_checkout_keeps_its_counts` asserts the selected feature's actual divergence and location. | Nothing |
| R1-F1.4 — Main without a selector | Main label and main path | verified fixed | `the_main_checkout_without_a_selection_describes_itself` checks Current Worktree and two other linked worktrees. | Nothing |
| R1-F1.5 — Linked launch or self-selection | Own facts and prediction | verified fixed | Branch/directory self-selection tests and `text_warns_of_a_conflict`; direct CLI preserves the current checkout's warning. | Nothing |
| R1-F1.6 — Linked launch selecting a sibling | Selected identity without launch warning | verified fixed | `a_selected_sibling_is_not_called_the_readers_worktree`, renderer regression, and direct branch/directory selections. | Nothing |
| R1-F1.7 — Selected title, history, and changes | Selected HEAD and working-tree content | verified fixed | `a_selected_worktree_supplies_history_status_and_head_from_shared_refs` checks commit IDs, decorations, and selected untracked files; CLI checks selected title. | Nothing |
| R1-F1.8 — Physical prediction and JSON flags | Independent worktree map, launch prediction | verified fixed | `json_selecting_a_sibling_still_predicts_for_the_launch_worktree`; library flag assertions and direct JSON parse preserve launch is_current and prediction, with sibling prediction null. | Nothing |
| R1-F1.9 — Other-worktree count | Exclude the described linked checkout | verified fixed | Main and linked selection CLI tests and direct checks report one other of two; no-selector main control reports two. | Nothing |
| R1-F1.10 — Main path label | Relative to launch checkout | verified fixed | `the_main_worktrees_label_is_relative_to_the_launch_worktree` uses a differently nested selected path and requires ../main from the launch location. | Nothing |
| R1-F1.11 — Local branch counts | Relative to selected HEAD in JSON and verbose text | verified fixed | `a_selected_worktree_supplies_branch_and_tracking_counts` asserts explicit counts with history 0 and 10; `verbose_branch_counts_are_relative_to_the_selection` verifies CLI wiring. | Nothing |
| R1-F1.12 — Tracking counts | Selected upstream, including detached launch | verified fixed | Explicit origin counts in the same library test; `a_detached_launch_checkout_does_not_hide_the_selected_tracking` exercises both link settings. | Nothing |
| R1-F1.13 — Refreshed behind state | Selected branch's status.is_behind | verified fixed | `a_refreshed_selection_reports_its_own_remote_state` uses a local bare remote and distinguishes main's NotBehind from selected Behind. | Nothing |
| R1-F1.14 — Refreshed history remotes | Selected commits retain remote containment | verified fixed | Same refreshed-selection test checks pushed and unpushed selected-history commits separately. | Nothing |
| R1-F1.15 — Worktree-specific configuration | Remote URL, org/repo, config, and links | verified fixed | `worktree_config_supplies_the_selected_worktrees_urls_over_shared_refs` asserts selected GitLab URL, owner/repository, email, commit link, and one shared ref walk. | Nothing |
| R1-F1.16 — Detached selection | Null current_branch and detached title | verified fixed | Library, renderer, and CLI detached-selection tests assert branch absence, history, tracking, and title. | Nothing |
| R1-F1.17 — Vanished selection | Error rather than launch facts under selected path | verified fixed | `a_worktree_that_vanished_after_the_listing_is_an_error` removes the selected nested checkout after observation and asserts the selection error. | Nothing |
| R1-F1.18 — Physical metadata documentation | Four physical flags remain launch-based | verified fixed | Inspected GitInfo/GitStatusOptions Rust docs and the status guide; library assertions preserve in_worktree, base_repo_root, current_worktree, and map is_current. | Nothing |
| R1-F1.19 — Other selector/report routes | Compact, no linked checkout, branch, package plus worktree, invalid selectors | verified fixed | Compact/no-worktree renderer controls, branch-warning and combined-selector tests passed. Direct missing/main/HEAD selectors exit 1 and report Worktree not found. | Nothing |
| R1-F1.20 — Selected status failure | Existing best-effort behavior, without launch status | verified fixed | Inspected select_worktree: the selected reader's fallback unconditionally replaces both status and file_changes; it cannot retain launch values. The spec explicitly preserves other status-error handling. | Nothing |
| R1-F1.21 — Other reports | Aggregate, worktrees command, filesystem report | verified fixed | `aggregate_and_worktrees_reports_do_not_carry_predictions` passed; inspected the sole production caller of focused preparation in commands/repo.rs. Other reports never receive this selection. | Nothing |
| R1-F1.22 — Guide, Rust docs, and skill | Document the repaired selection behavior | verified fixed | Inspected the guide's Reporting on another worktree and JSON sections, GitInfo/GitStatusOptions docs, and the sniff architecture skill's selection description. | Nothing |

The expanded ledger caught related sites during the repair; these are verified
under the original finding, rather than reported as newly discovered siblings.
There is no partial repair or remaining open finding from an earlier review.

## Unblocked Findings

None.

## Blocked Findings

None. No author decision is needed to complete this implementation.

## Recurrence

None. No unchanged defect, repair regression, or missed sibling was established.

## Verification and requirement coverage

Local review evidence is from Linux with Git 2.55.0. All L1 tests listed below
ran through the canonical test-slice recipe. Excluded tests are not counted
as verification. These are focused runs, not a claim that the entire monorepo
suite was rerun.

| Run | Result |
| --- | --- |
| Sniff: status_report::tests, git_status_worktrees, git_status_rendering | 93 passed; longest 0.461 s |
| Sniff: comparison prediction, isolation, history, comparison_inputs, paired public prediction engines | 101 passed; longest 3.090 s |
| Sniff: comparison attributes, snapshot, private storage, command, object-store, settings tests | 79 passed; longest 0.570 s |
| Worktree: listing structures and settings-change pipeline | 15 passed; longest 0.132 s |
| Worktree: repository-backed listing comparisons | 23 passed; longest 0.337 s |
| Darkmatter: predict_conflicts slice | 16 passed; longest 0.236 s |
| Sniff: just test-l2 level2_git_status_styling:: | 1 passed in actual tmux, 0.311 s |
| Root: just check-tier-coverage sniff | No stranded tests |
| Direct built-CLI fixture | 12 checks passed: main/linked launch, branch/directory selection, invalid selectors, and independent JSON prediction map |

The six L1 selections used `just test-slice` in their respective areas:

```sh
# sniff
just test-slice 'test(status_report::tests::) | test(git_status_worktrees::) | test(git_status_rendering::)'
just test-slice 'test(comparison::prediction_tests::) | test(comparison::isolation_tests::) | test(comparison::history::tests::) | test(comparison_inputs::) | test(merge_conflict_prediction::)'
just test-slice 'test(comparison::attributes::tests::) | test(comparison::snapshot::tests::) | test(comparison::private::tests::) | test(comparison::command::tests::) | test(comparison::object_stores::tests::) | test(comparison::settings::tests::)'
# worktree
just test-slice 'test(/^listing::tests::/) | test(/^list::tests::pipeline::a_merge_setting_changed_during_the_wait_compares_again$/)'
just test-slice 'test(/^listing::repo_tests::/)'
# darkmatter
just test-slice 'test(predict_conflicts)'
```

The direct fixture had two linked checkouts, with an actual divergent edit
conflict between feature and main. Every successful CLI invocation checked
empty stderr; the JSON check parsed the entire stdout as one value. Fixture
Git commands disabled credential prompts and used an isolated configuration.

| Spec acceptance criterion | Required level and evidence |
| --- | --- |
| 1 — Public conflict behavior through both engines | Level 1: every public prediction case runs in with_git and without_git; reviewed the forced-engine harness and ran both, including direction, rename, structural, read-only, and criss-cross cases. |
| 2 — Delete/edit amid many additions avoids the gix merge | Level 1: git_alone_answers_where_gix_would_search_for_renames uses work counters, not elapsed-time inference. |
| 3 — Git outcomes, fallback limits, history and formats | Level 1: byte-output result matrix, real-child launch/deadline tests, bounded listing fallback versus explicit paths, Git-oracle altered-history tests, and explicit unsupported-format cases passed. |
| 4 — Git 2.37 evidence and stable path results | Supplied usage-exit evidence remains correctly labeled in the implementation log. Level 1 checks whitespace paths, literal ID suffixes, direction, and moved refs. No old-Git execution is claimed by this review. |
| 5 — Program policy and attributes | Level 1: ordinary and altered-history attribute tests, marker-file isolation tests, both public engines, and Darkmatter caller tests. Applicable custom programs are rejected under restricted policy; live policy deliberately permits drivers. |
| 6 — Isolation, cleanup and no fetch | Level 1 real-child fixtures check source contents/file sets, clean/conflicted/failed probes, seeded loose/packed results, timeout cleanup, and partial-clone missing blobs. Inspected private environment/config generation and process ownership. |
| 7 — Sharing, cache removal and costs | Level 1 repository-backed listing tests check duplicate sharing, parallel independent pairs, changed tips/settings, retained unrelated stores, and process counts. Prior implementation and review record 13 passing performance cases with unchanged limits; this review did not rerun test-perf. |
| 8 — Report matrix and nullable values | Level 1 public status and spawned CLI checks cover scope, compact/refreshed output, other bases, absent tips, disabled/unknown predictions, six null fields, concrete zero/false, filters/selectors, and wording. Actual terminal styling has Level 2 tmux evidence. |
| 9 — Operating systems and native paths | Windows object-store spellings have targeted tests; implementation records retain the cross-OS evidence and the repair's Windows storage-preflight limitation. This review reran Linux; missing new cross-OS proof does not block readiness under the review instructions. |
| 10 — Documentation and consumers | Inspected the library architecture, status guide, dependency notes, API docs, Worktree listing/performance guides, Darkmatter expression contract, and affected skill updates against the implementation. The selection documentation describes launch versus selected facts. |

Merge results, counts, JSON, and wording need Level 1. Terminal styling needs
Level 2 and was exercised through tmux. There are no keyboard, mouse, paste,
or modifier-event requirements needing Level 3.

The consolidated test roots explicitly declare comparison_inputs,
merge_conflict_prediction, and git_status_worktrees. The new selection tests
have ordinary L1 names; the real-terminal test has a declared Level 2 target
and live recipe. The tier audit confirms that none is stranded.

## Input robustness

The comparison readers accept Git configuration, replacement refs, shallow
records, graft records, and alternate-object-store lists. Their default
invalid-input outcome is a comparison error, or an unavailable prediction
beside valid counts when only merge settings are invalid. For a divergent pair, malformed input must not imply a successful empty
merge. As the spec requires, proven containment skips merge-setting checks. Exceptions are Git-defined omission and
empty-file semantics: omitted settings use defaults; absent/empty history
files contain no history overrides; an empty alternates file adds no stores.

The public comparison_inputs tests were read and rerun. Shared boolean,
nonnegative-integer, and enum validators exercise omitted, implicit, empty,
literal null, valid, and invalid values where those shapes apply. Git config
has textual values rather than JSON null/collection types. Repeated config
keys use Git's defined last-value behavior. File-loader tests cover includes,
malformed syntax and locations, quoting, continuation, CRLF and final-line
handling. Ref/history/store readers have public controls and edited malformed,
duplicate, missing-target and unsupported-shape cases; CLI tests verify their
error wiring. Existing explicit unsupported cases remain accepted.

The required scan found no serde(default) in these readers. Inspected every
filter_map, unwrap_or_default and .ok() occurrence in settings, snapshot,
object_stores, history, and attributes: failed field parses become errors;
canonicalized alternate stores are checked for omissions; the remaining
fallbacks format diagnostics or terminate exhausted input. Nullable report
fields are output semantics, not configuration validators. No additional
input-shape defect was established.

## Implementation record

No further false behavioral statement requiring correction was established in
the implementation record. Its phase-4 statement that main-launch selection
was left unfixed describes the earlier implementation, not the repaired
working tree. The previous review's dated correction of failed-count semantics
remains accurate. The spec and its frontmatter were not edited by this review.

### Reported slow tests


No L1 test measured in this iteration reached five seconds. The following is the previously reported inventory from review 1; these are not new measurements. The implementation's previously
reported slow tests remain informational. Graph tests already received two
attempts: remove repeated layout work and optimize diagram/font packages.
The table preserves the available before/after, isolated, and package figures;
later small-group measurements are labeled separately from isolated runs.

| Test in `git-wt-cli::commands::git_graph::tests` | OS | Package before → after, phase 4 | Alone before → after, phase 4 | Later phase-5 observation |
| --- | --- | --- | --- | --- |
| `gathered_graph_lays_out_sparse_lanes_at_56` | Windows | 13.9 → 7.6 s | 6.5 → 5.3 s | 7.0 s package; 6.1 s with 10 others |
| `gathered_graph_lays_out_sparse_lanes_at_56` | WSL2 | 11.5 → 10.4 s | 5.0 → 3.9 s | 5.1 s package; 4.4 s with nine others |
| `gathered_graph_lays_out_sparse_lanes_at_120` | Windows | 11.6 → 6.2 s | 5.5 → 4.5 s | 5.8 s package; 5.3 s with 10 others |
| `gathered_graph_lays_out_sparse_lanes_at_120` | WSL2 | 8.8 → 6.0 s | 4.0 → 3.2 s | No later figure recorded |
| `the_observed_graph_keeps_recent_commits_on_every_lane_at_200x60` | Windows | 10.7 → 6.6 s | 4.6 → 3.9 s | 5.8 s package; 3.7 s small group |
| `the_observed_graph_keeps_recent_commits_on_every_lane_at_200x60` | WSL2 | 8.6 → 8.5 s | 4.0 → 3.3 s | No later figure recorded |

The log also reports 33 Windows `git-wt-cli` tests at 5.0–8.2 s under load:
17 `remove`, 11 `list_prs`, three `list_flags`, and two
`powershell_wrapper_exec`. Six removal tests took 2.1–3.1 s separately.
Their individual names and paired timings were not recorded, so they cannot
be reconstructed here. Likewise, nine Windows Darkmatter tests at 5.0–6.9 s
and 13 WSL2 tests at 5.7–7.6 s are reported only as groups; the slowest
isolated values were 4.6 s and 1.9 s. These are record limitations, not new
findings.

The Linux schema-related tests below were reported slow after two shared
attempts: omitting redundant default-origin searching (reverted, no gain),
and limiting glibc memory arenas (5.1 → 4.75 s for the measured case, not
adopted). Nineteen tests were measured separately; three remained at
5.5–5.8 s. Per-test isolated before/after pairs were not recorded. The
following package-run figures are copied from the implementation record;
they are not new measurements by this review.

| Module | Tests |
| --- | --- |
| `darkmatter-cli::l1` `claudine_schema_bundle` | `md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` 7.1 s |
| `darkmatter-lsp` `providers` | `frontmatter::sequence_tests::diagnostics_then_point_requests_reuse_one_snapshot` 7.0 s |
| `darkmatter-lsp::l1` `affected_refresh` | `a_sequence_finding_is_cleared_from_its_source_by_the_owners_edit` 10.0 s, `a_sequence_finding_is_cleared_from_its_source_by_the_owners_close` 7.0 s |
| `darkmatter-lsp::l1` `claudine_editor_parity` | `depth4_start_then_branch_hovers_generated_verbs_and_parameters` 9.0 s, `depth4_start_else_branch_hovers_generated_verbs_and_parameters` 8.8 s, `the_registered_loop_hovers_inline_and_completes_its_keys` 8.6 s, `claudine_variadic_calls_run_no_actions_under_editor_requests` 7.9 s, `claudine_nonnullable_null_runs_no_actions_under_editor_requests` 7.8 s, `claudine_depth4_acting_stacks_run_no_actions_under_editor_requests` 7.8 s, `claudine_generated_verb_calls_run_no_actions_under_editor_requests` 7.7 s |
| `darkmatter-lsp::l1` `claudine_schema_discovery` | `a_registered_root_union_keeps_its_editor_declarations` 13.3 s, `trigger_payload_properties_hover_without_a_schema` 12.7 s, `an_authored_redeclaration_wins_over_the_trigger_per_property` 11.3 s, `renamed_events_hover_with_the_claudine_name` 8.9 s, `markdown_states_template_computed_name_observation` 8.8 s, `yolo_hovers_as_a_provider_request_separate_from_shell_approval` 8.6 s, `markdown_states_observes_all_authored_actions_without_evaluating_templates` 8.1 s, `the_effective_schema_in_the_repository_is_the_registered_bundle` 7.6 s, `markdown_states_template_shell_marker_observation` 7.5 s, `markdown_states_template_expression_marker_observation` 7.5 s, `markdown_states_observes_a_list_and_retires_stale_findings_after_an_unsaved_change` 7.5 s, `markdown_states_whole_list_observation` 7.3 s, `markdown_states_name_observation` 7.3 s, `markdown_states_template_observation` 7.2 s, `markdown_states_offset_observation` 7.0 s, `markdown_states_map_observation` 6.8 s, `required_property::required_property_keeps_an_arm_a_start_write_can_select` 5.5 s, `required_property::required_property_union_and_reference_shapes_locate_the_declaration` 5.5 s, `sequence_documents_use_the_state_trigger_or_the_yaml_kind` 5.4 s |
| `darkmatter-lsp::l1` `claudine_schema_key_parity` | `referenced_markdown_task_and_yaml_use_the_same_closed_role` 6.6 s, `a_task_containers_schema_does_not_declare_task_file_keys` 6.0 s, `a_group_schema_cannot_declare_closed_group_keys` 5.8 s, `utf8_crlf_publishes_the_runtime_findings` 5.5 s, `utf8_lf_publishes_the_runtime_findings` 5.2 s, `a_catalog_root_keeps_its_open_data` 5.0 s |
| `darkmatter-lsp::l1` `claudine_task_guards` | `task_guards_nested_lifecycle` 12.0 s, `task_guards_group` 11.4 s, `task_guards_check_pid_arguments` 11.0 s, `task_guards_leave_data_when_untyped` 10.1 s, `task_guards_root_literal` 9.7 s, `a_misplaced_group_when_stays_unknown` 9.7 s, `task_guards_malformed_yaml_expression_has_one_diagnostic` 9.6 s, `task_guards_root_block` 9.5 s, `task_guards_root_folded` 9.4 s, `task_guards_root_flow` 9.0 s, `markdown_lifecycle_guards_check_pid_arguments` 8.9 s, `task_guards_inline_sequence` 8.8 s, `task_guards_markdown_root_lifecycle` 7.7 s, `task_guards_local_kind_keeps_registered_globals_out` 6.9 s |
| `darkmatter-lsp::l1` `current_member_diagnostics` | `sequence_task_guard_known` 5.5 s |
| `darkmatter-lsp::l1` `edit_action_editor` | `claudine_malformed_operands_are_diagnosed_where_written_in_both_branches` 8.1 s, `claudine_completion_offers_edit_in_initialize_and_start_and_hover_describes_it` 7.7 s, `claudine_motivating_workflow_raises_no_schema_diagnostic` 7.6 s |
| `darkmatter-lsp::l1` `lifecycle_host_profile` | `resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` 10.3 s, `resume_pacing::resume_completes_delay_backoff_and_backoff_values` 10.1 s |
| `darkmatter-lsp::l1` `registered_error_codes` | `container_events::reads::catalog_document` 11.7 s, `container_events::reads::task_file` 10.9 s, `container_events::reads::inline_group` 9.7 s, `container_events::reads::catalog_file` 9.4 s, `container_events::reads::inline_sequence` 9.1 s, `container_events::reads::group_file` 9.0 s, `cold_sessions::a_typed_failure_handler_prepares_no_event_template` 8.1 s, `recovery_codes::the_outer_detail_and_the_cause_detail_narrow_independently` 6.5 s, `lifecycle_call_form::lifecycle_call_form_refusals_are_classified_in_markdown_and_yaml_stacks` 6.5 s, `container_events::judged::inline_group` 6.1 s, `container_events::a_key_named_like_an_event_is_no_stack` 6.0 s, `lifecycle_call_form::lifecycle_call_form_codes_detail_and_verbs_complete_and_validate` 5.9 s, `container_events::judged::task_file` 5.7 s, `container_events::judged::catalog_file` 5.2 s, `constant_false_guard::constant_false_guard_handler_is_accepted_and_misspellings_are_flagged_in_both_hosts` 5.2 s, `container_events::judged::inline_sequence` 5.1 s, `container_events::judged::group_file` 5.0 s |
