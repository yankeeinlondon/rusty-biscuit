---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F3
      priority: high
      description: Native Windows context-construction guard still exceeds the L1 time budget
      result: fixed
    - id: R2-F1
      priority: low
      description: Operations section still promises operation on every step
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: 2026-12-03T10:44:57+00:00
spec: 2026-11-18-ergonomic-sequences/spec.md
implemented: true
description: A **feature** review of `2026-11-18-ergonomic-sequences/spec.md`
feature: 2026-11-18-ergonomic-sequences/review-2.md
previous: 2026-11-18-ergonomic-sequences/review-1.md
next: 2026-11-18-ergonomic-sequences/review-3.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-12-03T11:01:29+00:00"
---

# Review 2: Ergonomic Sequences

The feature is **not production ready**. The two previous execution defects
are repaired, as are the error-size and original documentation findings.
The test-speed finding is partially repaired: one native Windows source
guard still has a recorded package-run failure. This review adds one low
documentation finding. Neither repair needs an author decision.

## Previous Finding Verification

The required instances come from every child row of the previous review's
repair ledger, including consumers discovered during repair. There are no
earlier reviews or author rulings in this directory. Source inspection and
the new test runs below supply the functional verification; the repair's
`result` flags are not used as proof. Native Windows durations below are
recorded measurements, not measurements made by this review.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Inline child sequences read the parent's lifecycle state | R1-F1.1–R1-F1.25: events, three implicit input channels, explicit inputs, group/task/nested routes and referenced controls; guards, shells, prompts, loops, writes, proxies, schema refresh, templates, approval scaling, and pre-warm | **verified fixed** | The child runner creates its own live cell from folded inputs for both call forms, with caller writes entering through the isolation filter. The 196-test selected-source/referenced-state run verifies paired execution. Scaling, scoped-graph, template, pre-warm, and container-state runs check the additional consumers, including both approved shell branches and exact prepared speech. | None of the listed instances. |
| R1-F2 — Child sequences in selected data rows fail during execution | R1-F2.1–R1-F2.33: six formats × three dispatches; groups, task files, direct effects, whole-file controls, blank records, edited declarations, frozen children/approval, projection, directories, group freshness, deferred calls, locations, computed rows, shell-source control | **verified fixed** | All 55 `sequence_selected_source` tests pass through the CLI. `AuthoredTask` carries the selected file/address separately from reference resolution, and all three rereaders consume it. The scoped-graph diagnostic case and 215-test CLI grammar run pass. | None of the listed instances. |
| R1-F3 — Nine native Windows L1 tests remain over five seconds | R1-F3.1–R1-F3.85: original measurements, related split suites and fixtures/scans, 52 additional native timing cases, and the context-construction guard | **partially fixed** | Split cases retain their assertions; fleet batches have an ordered-roster guard; executable installation uses a hard link with a copy fallback. New Linux runs pass the affected fleet/refusal/report/editor, parity, shell-template, scaling and context checks without a five-second test. Recorded final native measurements clear .1–.84; .85 is explicitly 5.389 s on a quiet host. Neither the guard nor its scanner has a repair in the working-tree diff. | R1-F3.85, carried below under R1-F3. The original nine cases are not nine remaining failures. |
| R1-F4 — Native Windows lint still fails on oversized error results | R1-F4.1–R1-F4.9: data error, four Markdown-error wrappers, TOC error, shared Markdown payload, language-server assembly error, inclusive size guard | **verified fixed** | `DataError` boxes its optional tabular source; `MarkdownError` boxes optional description text. The four wrappers retain typed Markdown causes. TOC remains compact; the language server shares its typed cause through `Arc`. Both inclusive 136-byte guards, 17 other Markdown error cases, the typed schema-source-chain case and 95 data-diagnostic cases pass. No lint suppression or string-only cause replacement was introduced. The repair records complete native lint runs in both areas; no new native run is claimed here. | None of the listed representation or cause-preservation defects. |
| R1-F5 — Skill and source comments retain superseded sequence behavior | R1-F5.1–R1-F5.16: status references, source/module/template comments, three help surfaces, caller inheritance, root roster ownership, research guidance, help-routing sentinel | **verified fixed** | Read every named comment/reference against the contract. Status references and three help definitions say 0/1/2; the compact help-routing test passes. Referenced-state and fleet runs verify inheritance and root-roster descriptions. The executable comment no longer gives an obsolete count. | No original required instance. R2-F1 is a newly found sibling in another passage of the sequence guide, not a failed repair of the original statements. |

### Functional instance audit

This index identifies the checks for every functional ledger instance.
Passing a descendant shell alone would not prove the container event scope.

| Ledger instances | Checks and observed result |
| --- | --- |
| R1-F1.1–.8 | Paired `sequence_referenced_state::child_scope` tests assert exact initialize/start/success/finalize output, empty implicitly isolated values, explicit values and unchanged parent values across all listed routes. |
| R1-F1.9–.15 | Guard trace assertions, explicit shell output and missing-value refusal, one-pass loop output, parent output and recorded provider prompt pass in both forms. |
| R1-F1.16–.22 | Child writes survive refresh and reach the parent; the loop gate sees finalize's write; proxy inputs, both schema edges, inherited template values and both live schema-edit probes pass. |
| R1-F1.23 | `scaling_tests::counted::a_conditional_shell_set_value_copies_bounded_state_per_step` passes with both commands and its work/copy assertions. |
| R1-F1.24 | `container_state::a_speaking_container_start_copies_the_same_state_beside_10_and_100_siblings` passes with exactly `Release starts`, two resolutions per container and zero copied pre-warm state nodes. |
| R1-F1.25 | Library sequence pre-warm and CLI `tts_prewarm` cases pass, including lexical frontmatter, explicit inputs remaining late, proxies, retries and no publication during dry-run. |
| R1-F2.1–.18 | YAML, JSON, JSON5, Markdown, JSONL and NDJSON × inline sequence, referenced sequence and `prompt:` sequence dispatch: exit 0 and exactly one `ran` trace line. |
| R1-F2.19–.23 | All six group/task/direct-effect controls, whole YAML/JSON controls and the blank-JSONL-line group control pass. |
| R1-F2.24–.28 | Tightened declarations refuse before initialize; added children remain frozen; new shells are refused; mapped executables descend correctly; conflicting-directory targets and selected group legs execute the intended child. |
| R1-F2.29–.33 | Edited group events/variables refresh; both deferred dispatches execute once; selected diagnostic locations and schema resolution remain distinct; four computed-row cases preserve frozen values; the shell-source string-list control passes. |
| R1-F4.1–.6 | Checked each named error variant and its embedding. The data source remains typed; four wrappers retain Markdown causes; the TOC repair retains its structured variant. Rendering and data-location cases pass. |
| R1-F4.7–.9 | Description remains rendered; schema errors remain downcastable through `Error::source`; assembly causes retain their type; both size guards use `<= 136`. |
| R1-F5.1–.4, .6–.9, .11, .14, .16 | Skill command table/reference/index, canonical output table, compose/inline/sequence help and help routing agree on the three statuses. The exact routing test passes in 0.064 s. |
| R1-F5.5, .10, .12, .13, .15 | Template/source comments, caller skill, fleet guidance and repo skill distinguish a root roster source from a child call. Live child values and fleet graph/preview assertions pass. |

All 85 R1-F3 child rows were reconciled: .1–.12 are the original measured
cases; .13–.32 their expanded consumers and related setup; .33–.84 the 52
additional observations; .85 the remaining guard. The complete instance
inventory is below. Linux results are not treated as native speed evidence.

## Unblocked Findings

### R1-F3 — Native Windows context-construction guard still exceeds the L1 time budget

**Authority: spec**, the cross-cutting definition of done requires passing
package tests, together with this review's explicit rule that an L1 test
over five seconds on a quiet host fails. The previous repair records
`context_construction_guard::production_source_builds_contexts_only_through_the_builder`
in the Claudine library at **5.389 s** in the final native Windows package
run. That run had 30.8–46% processor utilization and an empty runnable queue
on twelve logical processors; the loaded-host allowance did not apply.

**Defect class:** production-source guard work exceeds the L1 execution
budget in its normal package context.

The required instance is
[Claudine's library guard](claudine/lib/tests/l1/context_construction_guard.rs),
which calls the shared
[context scanner](darkmatter/cli/tests/common/context_guard.rs:92) and
[source walker](darkmatter/cli/tests/common/source_scan.rs:195). Its 0.678 s
isolated native result does not clear the quiet package failure. The new
Linux context-guard slice passes but answers a different environment's
question. The guard and these shared helpers have no changes in the repair
diff. This is an explicitly recorded failure with no subsequent repair,
not a finding about missing cross-OS evidence.

**Recommended repair:** profile filesystem reads, sanitization and repeated
lexical scans on native Windows, then remove redundant work while retaining
every production-source and allowance check. The walker already offers a
filtered-source entry point; use it if profiling supports that choice,
with a control proving no guarded hit is lost. A focused scan improvement
is preferable to another layer of runner configuration. Re-measure the
exact guard and its package run. Do not raise the budget, change its tier,
or clear it with another isolated-only pass. The other recorded native
cases remain the regression inventory if shared scanning changes.

#### Complete timing instance inventory

Every row below expects at most five seconds. Native durations are the
previous repair's recorded measurements, kept distinct from this review's
new Linux checks. The original nine failures have bounded replacements;
only .85 remains open. The row-by-row inventory follows this paragraph.

| Child ID | Site | Shape checked | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Claudine CLI `dry_run_launch_refusals::a_blacklisted_body_shell_line_is_refused` | Original fixture and retained/replacement assertions | Both split cases assert the refusal status, retain exactly `composition.shell_approval` in dry-run, and prove no launch or marker. Linux took 1.068 and 1.450 s. Native Windows serial maximum was 2.950 s, and in-package durations were 2.269 and 3.907 s. | At most 5 s; retain all assertions |
| R1-F3.2 | Darkmatter `invalid_trigger_warnings::compose_approval_failure_keeps_a_child_only_warning` | Original fixture and retained/replacement assertions | All four independent text and JSON cases preserve exit 1, one child warning, and the matching refusal. Linux maximum 0.100 s. Native Windows maxima were 0.494 s serial and 1.023 s in-package. | At most 5 s; retain all assertions |
| R1-F3.3 | Claudine CLI research graph `agent_permissions` | Original fixture and retained/replacement assertions | Full graph control and four bounded previews assert exact roster order, provider, and model without launches or audio. Linux maximum 2.045 s. Native Windows maxima were 2.446 s serial and 4.682 s in-package. | At most 5 s; retain all assertions |
| R1-F3.4 | Claudine CLI research graph `coordinator_example_previews_the_model_config_roster` | Original fixture and retained/replacement assertions | Four bounded model-config previews assert the exact tasks, providers, and models without a launch or audio. Linux maximum 1.636 s. Native Windows maxima were 2.260 s serial and 4.249 s in-package. | At most 5 s; retain all assertions |
| R1-F3.5 | Claudine CLI research graph `local_runners` | Original fixture and retained/replacement assertions | A full graph and two bounded previews assert the local-runner roster, tasks, providers, and models. Linux maximum 2.058 s. Native Windows maxima were 2.900 s serial and 4.480 s in-package. | At most 5 s; retain all assertions |
| R1-F3.6 | Claudine CLI research graph `non_interactive_sessions` | Original fixture and retained/replacement assertions | A full graph and four bounded previews retain every non-interactive case. The first two shards cover the former initial checks. Linux maximum 2.492 s. Native Windows maxima across the group were 2.919 s serial and 4.619 s in-package. | At most 5 s; retain all assertions |
| R1-F3.7 | Claudine CLI research graph `remaining_rows::non_interactive_sessions` | Original fixture and retained/replacement assertions | Shards two through four cover the former remaining non-interactive rows with exact selection and no side effects. Linux maximum 2.492 s. Native Windows maxima were 2.919 s serial and 4.619 s in-package. | At most 5 s; retain all assertions |
| R1-F3.8 | Claudine CLI `sequence_list_parity::inline_list_and_load_data_share_prepared_rows_and_live_results` | Original fixture and retained/replacement assertions | Both cases assert the exact three prepared rows, three provider launches, and three empty outputs. Linux maximum 1.502 s. Native Windows maximum was 2.119 s serial and 3.630 s in-package. | At most 5 s; retain all assertions |
| R1-F3.9 | Claudine CLI `sequence_shell_templates::forbidden_roots_are_still_refused` | Original fixture and retained/replacement assertions | Separate `err`, `timing`, and `current` cases assert the exact refusal and no executed command. Linux maximum 1.349 s. Native Windows maxima were 1.870 s serial and 3.047 s in-package. | At most 5 s; retain all assertions |
| R1-F3.10 | Darkmatter `claudine_editor_parity::claudine_generated_verb_calls_run_no_actions_under_editor_requests` | Original fixture and retained/replacement assertions | Separate editor documents preserve diagnostics, hover, completion, nullable rejection, and absence of effects, with a live tool control. The generated-verb case took 2.562 s serial and 3.897 s in the native package. The nullable case took 4.119 s in the native package. Linux focused maximum 1.828 s. | At most 5 s; retain all assertions |
| R1-F3.11 | Darkmatter `compose_report_diagnostics::other_families_report_their_positions_and_no_reference_details` | Original fixture and retained/replacement assertions | Ten separate report cases preserve exact code, status, document positions, and absent reference detail. Linux maximum 0.086 s. Native Windows maxima were 1.240 s serial and 0.623 s in-package. | At most 5 s; retain all assertions |
| R1-F3.12 | Claudine CLI research graph `signals` | Original fixture and retained/replacement assertions | A full graph and four bounded previews retain the complete signals roster and exact task and model results. Linux maximum 2.013 s. Native Windows maxima were 2.511 s serial and 4.277 s in-package. | At most 5 s; retain all assertions |
| R1-F3.13 | Related Claudine refusal and control cases keep exact live and dry-run assertions within bounded tests. | Original fixture and retained/replacement assertions | Thirty-eight split cases preserve live and dry-run refusal and positive controls. Linux focused checks passed. The complete native refusal module passed 43 tests, maximum 3.907 s. | At most 5 s; retain all assertions |
| R1-F3.14 | All shipped fleet graph and preview cases preserve coverage of the complete roster in bounded tests. | Original fixture and retained/replacement assertions | Each shipped fleet has its full graph control and bounded previews. The roster guard asserts exact ordered coverage for all three sources. The Linux module passed 124 tests and the native Windows module passed its 121 selected tests, maximum 4.682 s. | At most 5 s; retain all assertions |
| R1-F3.15 | Related Darkmatter child-warning and denial cases preserve warning counts, output, and effect checks in bounded tests. | Original fixture and retained/replacement assertions | Fifty split warning and denial cases retain the expected warning counts, refusal, and absence of effects. The native Windows module passed all 83 selected cases, maximum 1.023 s. The Linux focused maximum was 0.140 s. | At most 5 s; retain all assertions |
| R1-F3.16 | Related diagnostic report families preserve independent position and detail assertions in bounded tests. | Original fixture and retained/replacement assertions | The related report cases retain independent position, document, and policy assertions. The native module passed all 27 cases, maximum 1.016 s. The 17 related Linux cases passed, maximum 0.329 s. | At most 5 s; retain all assertions |
| R1-F3.17 | The editor depth control and generated, nullable, and variadic probes preserve document-specific editor results within the timing budget. | Original fixture and retained/replacement assertions | The depth-four control keeps distinct editor paths and hover assertions, observes no effects, and retains the live counter control. Linux took 1.881 s and the native package case took 2.983 s. The complete native editor module passed 42 tests. | At most 5 s; retain all assertions |
| R1-F3.18 | Task-input precedence approval cases keep their live and dry-run assertions within the same timing budget. | Original fixture and retained/replacement assertions | All seven native Windows serial baseline cases passed at 2.803–2.934 s. The repaired candidate passed all seven at 2.794–3.360 s, with the same exact output and launch assertions. | At most 5 s; retain all assertions |
| R1-F3.19 | The production-source transport guard stays within the L1 timing budget and checks every registered scan. | Original fixture and retained/replacement assertions | The first native lint invocation took 5.374 s and the loaded package run took 6.263 s. An individual native sample passed in 3.477 s and updated native `just lint` ran the unchanged complete guard in 3.511 s. The exact scan assertions passed each time. | At most 5 s; retain all assertions |
| R1-F3.20 | Late-template shell approval checks each decision and its saved rules within the L1 timing budget. | Original fixture and retained/replacement assertions | Native baseline package 8.017 s and individual 3.97 s. One discovered candidate now serves five independent permission directories and caches, each asserting exactly one prompt and the saved rules. Linux final 0.195 s, native serial 0.683 s, native final package 1.197 s. | At most 5 s; retain all assertions |
| R1-F3.21 | The corresponding resolved-site approval test covers all decisions without re-capturing its request. | Original fixture and retained/replacement assertions | The native full run completed in 2.298 s. One request serves every decision; each gets a fresh configuration directory and asserts the offered rules, exact command, saved rules, and permit or denial outcome. | At most 5 s; retain all assertions |
| R1-F3.22 | The shell-program approval matrix covers every adapter, lifecycle event, and command shape within the L1 timing budget. | Original fixture and retained/replacement assertions | Earlier native package had 74 cases at or above 5 s, max 15.633 s. Reused preparation preserves 96 cases × five isolated decisions and ten single-command boundaries. Linux focused 109 passed, max 1.434 s. Native serial 106 passed, max 1.476 s. The final native package passed those 106 and the first-task control, max 2.199 s. | At most 5 s; retain all assertions |
| R1-F3.23 | Conditional shell-state scaling retains exact branch, step, and copy counts within the L1 timing budget. | Original fixture and retained/replacement assertions | The native package took 5.071 s at 100% CPU with eight runnable threads queued on 12 cores. The single native case passed in 3.12 s and Linux full took 1.673 s. All three sizes must stay together to measure both increments. | At most 5 s; retain all assertions |
| R1-F3.24 | Inline-template owner preparation covers all six sites, four value shapes, and three build routes within the L1 timing budget. | Original fixture and retained/replacement assertions | Native baseline package 5.158 s and individual 6.32 s. Six site tests retain the complete four-value and three-build grid, with a roster guard. All seven passed, max 1.206 s in final Linux, 1.717 s in native serial, and 1.990 s in the final native package. | At most 5 s; retain all assertions |
| R1-F3.25 | The occurrence-matrix tolerance case asserts the full, reduced, and repaired diagnostic counts within the L1 timing budget. | Original fixture and retained/replacement assertions | Earlier native package 7.393 s and serial 5.835 s. Each of the 16 combinations now exercises its original, reduced, and repaired counts in independent launches with the same status assertions. Linux focused 48 passed (max 1.475 s), the native replacements passed serially at 1.585–1.864 s, and all 48 passed in the native package (max 1.679 s). | At most 5 s; retain all assertions |
| R1-F3.26 | The task-file child start test preserves exact entry and matching outcomes within the L1 timing budget. | Original fixture and retained/replacement assertions | Earlier Linux package 5.052 s under load, individual 3.296 s, and later package 3.500 s. Native loaded package 6.960 s, individual 4.690 s, and updated package 4.599 s. The exact entry-event assertions passed. | At most 5 s; retain all assertions |
| R1-F3.27 | The task-file sequence finalize test preserves exact following-sibling state within the L1 timing budget. | Original fixture and retained/replacement assertions | Earlier Linux package 5.007 s under load, individual 3.318 s, and later package 3.313 s. Native loaded package 6.823 s, individual 4.637 s, and updated package 4.653 s. The exact following-sibling assertions passed. | At most 5 s; retain all assertions |
| R1-F3.28 | First-position shell commands read a literal property as written within the L1 timing budget. | Original fixture and retained/replacement assertions | Native earlier loaded package 6.049 s, updated individual 4.078 s, and updated package 4.184 s. The 12-core rig read 99% CPU and a runnable queue of 15 during the earlier CLI phase. Each run checked the exact literal output. | At most 5 s; retain all assertions |
| R1-F3.29 | Frozen implementation-prompt routes keep their exact recorded commands and avoid repeated executable copies in each fixture. | Original fixture and retained/replacement assertions | Earlier native package empty-default 11.926 s, six siblings 5.123–8.228 s. The fixture links immutable binaries where supported with a copy fallback. All seven passed with the same exact launches and commands and no real commits. Maxima were 1.959 s in the Linux slice, 2.844 s in native serial, and 3.480 s in the updated native package. | At most 5 s; retain all assertions |
| R1-F3.30 | CLI refusal and sequence fixture siblings share immutable recorder and provider binaries while keeping their per-fixture state separate. | Original fixture and retained/replacement assertions | The relevant CLI suites share immutable installers for their provider, recorder, and echo fixtures. Linux focused 158 passed. The recorder tests remain selected in L1, both passed exactly, and the tier audit reported zero stranded tests. Native Windows passed all 552 selected cases across the four affected suites, maximum 4.184 s. | At most 5 s; retain all assertions |
| R1-F3.31 | The Darkmatter repository migration guard scans the complete declared scope within the L1 timing budget. | Original fixture and retained/replacement assertions | Earlier native package 10.796 s and serial 6.105 s. Four disjoint regions constrain Git and filesystem work. Their union matches independent expected paths and the unrestricted and unfiltered controls, including edited, ignored, untracked, and prompt files. Maxima were 0.134 s in Linux, 0.824 s in native serial, 1.222 s in the six-worker native package, and 0.966 s in the final three-worker package. | At most 5 s; retain all assertions |
| R1-F3.32 | The renamed-trigger guard scans its complete declared scope within the L1 timing budget. | Original fixture and retained/replacement assertions | Earlier native package 10.961 s and serial 2.361 s. Canonical starting paths, listed no-follow entry types, and a file-level gate avoid redundant filesystem and line work while preserving exact positives and negatives. Linux workspace 0.208 s, updated native serial 0.750 s, six-worker native package 0.846 s, and final three-worker package 4.692 s. | At most 5 s; retain all assertions |
| R1-F3.33 | `claudine-cli::l1 doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_the_human_report_and_is_left_without_fix` | Existing fixture: exact individual and package execution | Recorded final native package 3.697 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.34 | `claudine-cli::l1 doctor::a_repair_blocked_by_a_held_lock_fails_in_both_formats_keeps_every_file_and_a_retry_repairs_it` | Existing fixture: exact individual and package execution | Recorded final native package 4.374 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.35 | `claudine-cli::l1 doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Existing fixture: exact individual and package execution | Recorded final native package 4.063 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.36 | `claudine-cli::l1 dry_run_body_mode::a_group_with_a_failed_start_cannot_register_the_earlier_write_back` | Existing fixture: exact individual and package execution | Recorded final native package 3.152 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.37 | `claudine-cli::l1 dry_run_body_mode::a_prompt_file_accepts_the_suggested_provider_flag_or_its_own_mapping` | Existing fixture: exact individual and package execution | Recorded final native package 3.588 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.38 | `claudine-cli::l1 dry_run_body_mode::admitted_group_from_whole_root_reference_registers` | Existing fixture: exact individual and package execution | Recorded final native package 3.697 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.39 | `claudine-cli::l1 dry_run_body_mode::admitted_standalone_task_group_registers` | Existing fixture: exact individual and package execution | Recorded final native package 3.933 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.40 | `claudine-cli::l1 dry_run_body_mode::referenced_group_conflict_precedes_competing_group` | Existing fixture: exact individual and package execution | Recorded final native package 3.703 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.41 | `claudine-cli::l1 dry_run_body_mode::referenced_registering_group_respects_capacity` | Existing fixture: exact individual and package execution | Recorded final native package 3.855 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.42 | `claudine-cli::l1 dry_run_body_mode::rejected_group_from_whole_root_reference_does_not_register` | Existing fixture: exact individual and package execution | Recorded final native package 3.871 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.43 | `claudine-cli::l1 dry_run_body_mode::rejected_group_of_referenced_sequence_does_not_register` | Existing fixture: exact individual and package execution | Recorded final native package 3.910 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.44 | `claudine-cli::l1 dry_run_body_mode::rejected_standalone_task_group_does_not_register` | Existing fixture: exact individual and package execution | Recorded final native package 4.212 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.45 | `claudine-cli::l1 dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` | Existing fixture: exact individual and package execution | Recorded final native package 4.398 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.46 | `claudine-cli::l1 dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | Existing fixture: exact individual and package execution | Recorded final native package 3.881 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.47 | `claudine-cli::l1 dry_run_body_sections::earlier_sequence_finalize_adds_section` | Existing fixture: exact individual and package execution | Recorded final native package 3.781 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.48 | `claudine-cli::l1 dry_run_body_sections::earlier_sequence_success_adds_section` | Existing fixture: exact individual and package execution | Recorded final native package 3.838 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.49 | `claudine-cli::l1 dry_run_body_sections::entry_merges_literal_section` | Existing fixture: exact individual and package execution | Recorded final native package 3.969 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.50 | `claudine-cli::l1 dry_run_body_sections::entry_replaces_blank` | Existing fixture: exact individual and package execution | Recorded final native package 3.684 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.51 | `claudine-cli::l1 dry_run_body_sections::prompt_success_adds_section` | Existing fixture: exact individual and package execution | Recorded final native package 3.957 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.52 | `claudine-cli::l1 dry_run_body_sections::root_start_adds_section` | Existing fixture: exact individual and package execution | Recorded final native package 3.739 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.53 | `claudine-cli::l1 dry_run_body_sections::task_file_references_rewritten_sequence` | Existing fixture: exact individual and package execution | Recorded final native package 4.651 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.54 | `claudine-cli::l1 dry_run_collection_deferrals::a_map_beside_an_unrelated_write_composes` | Existing fixture: exact individual and package execution | Recorded final native package 3.741 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.55 | `claudine-cli::l1 dry_run_collection_deferrals::a_map_transform_reading_outputs_is_not_checked` | Existing fixture: exact individual and package execution | Recorded final native package 3.790 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.56 | `claudine-cli::l1 dry_run_collection_deferrals::inline_item_binding::a_sequence_inline_prompt_map_reading_its_item_is_not_an_undeclared_read` | Existing fixture: exact individual and package execution | Recorded final native package 3.768 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.57 | `claudine-cli::l1 dry_run_dropped_optionals::a_referenced_documents_body_step_refuses_its_invalid_optional` | Existing fixture: exact individual and package execution | Recorded final native package 3.447 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.58 | `claudine-cli::l1 dry_run_dropped_optionals::an_inline_prompt_task_refuses_its_documents_invalid_optional` | Existing fixture: exact individual and package execution | Recorded final native package 3.480 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.59 | `claudine-cli::l1 dry_run_group_scope::a_catalog_entry_leg_bracket_read_is_conditional` | Existing fixture: exact individual and package execution | Recorded final native package 3.926 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.60 | `claudine-cli::l1 dry_run_group_scope::a_catalog_entry_leg_dotted_read_is_conditional` | Existing fixture: exact individual and package execution | Recorded final native package 3.968 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.61 | `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_bracket_read_is_conditional` | Existing fixture: exact individual and package execution | Recorded final native package 4.022 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.62 | `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_dotted_read_is_conditional` | Existing fixture: exact individual and package execution | Recorded final native package 3.975 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.63 | `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_parenthesized_read_is_conditional` | Existing fixture: exact individual and package execution | Recorded final native package 4.051 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.64 | `claudine-cli::l1 dry_run_group_scope::an_inline_prompt_on_a_leg_is_conditional` | Existing fixture: exact individual and package execution | Recorded final native package 3.614 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.65 | `claudine-cli::l1 dry_run_initialized_files::a_templated_sequence_inline_prompt_inclusion_is_not_checked::generated` | Existing fixture: exact individual and package execution | Recorded final native package 3.631 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.66 | `claudine-cli::l1 dry_run_interactive_session::model_presence::inline_task::populated` | Existing fixture: exact individual and package execution | Recorded final native package 3.627 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.67 | `claudine-cli::l1 dry_run_later_state::a_body_interpolation_on_the_step_position_passes_both_runs_in_every_spelling::s0` | Existing fixture: exact individual and package execution | Recorded final native package 3.581 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.68 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch` | Existing fixture: exact individual and package execution | Recorded final native package 3.532 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.69 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s0` | Existing fixture: exact individual and package execution | Recorded final native package 3.539 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.70 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s1` | Existing fixture: exact individual and package execution | Recorded final native package 3.505 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.71 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s2` | Existing fixture: exact individual and package execution | Recorded final native package 3.511 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.72 | `claudine-cli::l1 dry_run_later_state::a_page_block_on_later_outputs_is_conditional_in_every_spelling::s3` | Existing fixture: exact individual and package execution | Recorded final native package 3.716 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.73 | `claudine-cli::l1 dry_run_later_state::a_root_body_step_on_later_outputs_is_the_probes_empty_body_in_every_spelling::s3` | Existing fixture: exact individual and package execution | Recorded final native package 3.486 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.74 | `claudine-cli::l1 dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s0` | Existing fixture: exact individual and package execution | Recorded final native package 3.800 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.75 | `claudine-cli::l1 dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s1` | Existing fixture: exact individual and package execution | Recorded final native package 3.872 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.76 | `claudine-cli::l1 dry_run_later_state::an_enum_property_on_later_outputs_is_refused_by_discovery_and_not_judged_in_every_spelling::s2` | Existing fixture: exact individual and package execution | Recorded final native package 3.553 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.77 | `claudine-cli::l1 dry_run_later_state::schema_after_a_write_of_its_key_is_not_judged` | Existing fixture: exact individual and package execution | Recorded final native package 3.934 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.78 | `claudine-cli::l1 dry_run_later_state::schema_after_an_unrelated_write_is_the_proven_constraint` | Existing fixture: exact individual and package execution | Recorded final native package 3.688 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.79 | `claudine-cli::l1 dry_run_later_state::with_chain_to_a_written_key_is_known_at_the_tasks_turn` | Existing fixture: exact individual and package execution | Recorded final native package 3.844 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.80 | `claudine-cli::l1 dry_run_later_state::with_chain_under_another_name_is_known_at_the_tasks_turn` | Existing fixture: exact individual and package execution | Recorded final native package 3.810 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.81 | `claudine-cli::l1 dry_run_later_state::with_literal_under_a_write_of_its_key_passes_both_runs` | Existing fixture: exact individual and package execution | Recorded final native package 3.809 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.82 | `claudine-cli::l1 pi_managed_rpc::automatic_help_turned_off_by_environment_prints_nothing_and_stops_the_same` | Existing fixture: exact individual and package execution | Recorded final native package 4.396 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.83 | `claudine-cli::l1 section_value_origin::a_task_with_section_is_cited_at_its_supplier` | Existing fixture: exact individual and package execution | Recorded final native package 4.549 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.84 | `darkmatter-lsp::l1 current_member_diagnostics::sequence_task_guard` | Existing fixture: exact individual and package execution | Recorded final native package 4.631 s; no new native measurement | At most 5 s; retain all assertions |
| R1-F3.85 | `claudine::l1 context_construction_guard::production_source_builds_contexts_only_through_the_builder` | Full native package versus isolated execution | Recorded native package 5.389 s, isolated 0.678 s; still open; new Linux guard run passes | At most 5 s; retain all assertions |

### R2-F1 — Operations section still promises operation on every step

**Authority: spec**, Decision 1's allowed-options table permits `operation`
on composition tasks and forbids it on `shell`, `side_effect`, `group`,
`task` and child `sequence` tasks. Generic `prompt` also forbids it when
the target is a sequence. “Documentation to update” requires the sequence
topic to state that shipped contract.

The canonical guide's
[Operations section](claudine/docs/topics/flow-control/sequences.md:2713)
still says, “Any step may define `operation`.” A developer following that
advice can write this ordinary shell task:

```yaml
kind: sequence
sequence:
    - name: check
      shell: echo hello
      operation: review
```

With an isolated home/workspace, the built
`claudine sequence root.yaml --goose --dry-run --json` exits **2** and
reports `composition.task_option_invalid` at `sequence[0].operation`.
Removing only `operation` exits **0**. The code is correct; the sentence
overpromises.

The same control/edit was checked for side effects, inline and referenced
sequences, `prompt:` sequence dispatch, groups and task-file calls: every
control exits 0 and adding `operation` exits 2. With the compiled offline
Goose fixture installed, `compose`, `inline-compose` and `prompt:` to a
compose document each exit 0 both with and without `operation`. The public
task-option matrix also passes across steps, group legs and task files.

The earlier option table and following `prompt:` sequence caveat in this
guide are correct. The group-fields table describes group-level defaults,
a different allowed site. Searches of the CLI guide, composition topic,
caller skill and repo skill found no other blanket promise that every
executable accepts `operation`.

**Recommended repair:** limit the Operations paragraph to `compose:`,
`inline-compose:` and `prompt:` targeting a composition document, and point
to the existing option table. Keep the parser and tests. This needs no new
mechanism or synthetic test matrix.

## Blocked Findings

None. Both repairs have a spec-compatible default and require no change
to scope, persisted formats, credentials or author decisions.

## Recurrence

- **R1-F3 repeats review-1.md's R1-F3.** Its remaining .85 instance was
  discovered and explicitly left unresolved during repair. It is an
  unchanged instance, not a regression or a newly discovered sibling.
  The complete 85-row inventory is retained above.
- **R2-F1 is a sibling of review-1.md's R1-F5**, the stale-contract
  documentation class. The earlier sweep checked status references,
  inheritance comments, executable counts and root-roster explanations,
  but missed the guide's separate Operations paragraph. Those repaired
  statements remain correct. This review checked the paragraph against
  every relevant executable family and checked the other option
  references, bounding the repair to the inaccurate passage.

## Spec Coverage and Verification Levels

The feature adds document/configuration behavior and preserves the existing
interactive provider picker. It introduces no new requirement dependent on
a terminal's keyboard encoder. Level 1 is appropriate for grammar, state,
selection, passivity and launch contracts; the picker needs a real terminal
capture at Level 2.

| Requirement | Appropriate level | Verification present and reviewed |
| --- | --- | --- |
| Executables, authored classification, options, plain references and source formats | L1 public library and CLI | Public task grammar, CLI grammar matrix, selected-source and dry-run runs; positive controls and typed refusals pass |
| Caller precedence, null clearing/defaults, isolation on both edges, inline/referenced equivalence, upward writes | L1 public preparation/execution and CLI | Paired child-scope, referenced-state, model/provider and data-default cases pass with exact values and launch records |
| Isolation lowering, required semantics, export/import/unions | L1 public schema API | Fourteen `isolated_constraint` cases pass, including all property forms and forbidden root/match forms |
| Sticky schema union and four Darkmatter inheritance consumers | L1 public compose/discovery/reference APIs | Isolation/default slice passes 22 cases, including every inheritance consumer and trigger-pruning controls |
| Passive provider defaults, malformed fallthrough, caps, memoization and environment rules | L1 public lookup | Provider-default tests in the 81-test run pass, including ten adapters and shared format/field validators |
| Provider/model flags, six-tier selection and model provenance | L1 public selection and recorded CLI launches | Provider/model and dry-run cases pass; actual prompt, argv, model environment and structured report assertions are retained |
| Overlay-aware Tier-6 forwarding | L1 launch preparation and CLI | Reviewed final-overlay ordering and existing Codex/Gemini MCP and additive OpenCode controls; no changed forwarding defect found |
| Three dry-run statuses, conflicts and no effects | L1 CLI | `dry_run_check` passes 151 cases, including exact statuses, diagnostics, preview and no-write assertions; help-routing check passes |
| Provider review, display, submission, cancellation and silent refusal | L2 detached real terminal | Seven required-backend tmux tests pass: row rendering/choices, free-text model, read-only rows, Escape/Ctrl+C, silent refusal and descendant cancellation |
| Research migration | L1 graph and hermetic CLI previews | Complete fleet graphs, bounded ordered previews and the batch roster guard pass |
| Test speed | L1 package execution | New local selected runs have no five-second test; known native package failure remains R1-F3 |

### Commands and results

All new runs were on Linux, using canonical `just`/nextest recipes, compiled
offline providers and temporary homes/workspaces. No external provider was
called. Audio publication was disabled except where a pre-warm recorder
explicitly tests preparation without playback.

| Area and command/filter | Selected result |
| --- | --- |
| Claudine `just test-slice`: `sequence_selected_source` + `sequence_referenced_state` | 196 passed |
| Claudine slice: `sequence_task_providers` + `sequence_planned_model` + library sequence pre-warm | 92 passed |
| Claudine slice: passive defaults + provider prediction + pre-warm entry tests | 81 passed |
| Claudine slice: `dry_run_check` | 151 passed |
| Claudine slice: scaling, scoped graphs, owner templates, CLI pre-warm, context guards | 64 passed |
| Claudine `just test-cli sequence_grammar_matrix::` | 215 passed |
| Claudine slice: fleet graphs/previews, launch refusals, container state, compact help | 165 passed |
| Claudine slice: public task grammar, list parity and forbidden shell roots | 19 passed |
| Darkmatter slice: shared error layouts and Markdown error rendering | 19 passed |
| Darkmatter slice: isolation and data-default origins | 22 passed |
| Darkmatter slice: trigger warnings, composition reports and editor parity | 187 passed |
| Darkmatter slice: load-data diagnostics and typed schema cause | 96 passed |
| Simplified Schema `just _test simplified-schema --features work-counters,terminal isolated` | 14 passed |
| Claudine `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 sequence_review_screen sequence_container_ctrl_c` | 7 passed in detached tmux; generator's same filter selects 0 and is not counted |
| Root `just check-tier-coverage claudine darkmatter simplified-schema` | Zero stranded tests |

These are **1,321 selected L1 executions and seven L2 executions**, passing
their assertions and the local timing budget. They are scoped review
evidence, not a claim to have rerun every full package gate or any native
Windows gate. Over-broad slice attempts were refused before execution and
narrowed. Simplified Schema does not support `test-slice`; its shared
canonical package recipe with a simple positional filter supplied its run.

The consolidated targets declare the selected modules, including the new
`sequence_selected_source` module. Normal CLI test features enable the
compiled fixtures. This review added no tests, ignores, tier markers or
runner settings.

## Input Robustness Matrix

The default authored-configuration outcome is a located error before
execution/publication. Provider-native configuration is deliberately
different: an unusable candidate produces informational detail and falls
through. These are the established spec/plan contracts, without imposing
a stronger general format guarantee.

- **Task value maps:** shared `with` and `default-values` validators are
  exercised through public preflight. Absent and empty mappings add
  nothing; a whole null or non-mapping is refused. Null entries retain
  clearing/no-fallback semantics. Reserved keys are refused, including
  dotted/indexed spellings. Root/inline default wiring, group legs and task
  files are checked. Element-shape rows do not apply to object-valued options.
- **Options and document markers:** key presence controls legality,
  including null; forbidden options are refused before judging payloads.
  Authored null markers classify as absent. Public grammar tests cover
  both rules and every executable form.
- **Provider model fields:** absent, null, empty and whitespace text mean
  no model; wrong root/intermediate/model types produce unreadable detail.
  Each of ten adapters has a control and invalid-type case; the shared
  extractor owns other shapes. Pi has compound-merge and invalid-priority
  cases for its two fields.
- **Provider loaders:** strict JSON, JSONC/JSON5, TOML and YAML have
  duplicate/trailing/syntax controls through public lookup. YAML null and
  multiple documents, comment/trailing-comma support, limits, UTF-8,
  non-files, fallthrough and deduplication retain explicit tests.
- **Sequence loaders:** YAML, Markdown frontmatter, shared JSON/JSON5 and
  shared JSONL/NDJSON branches retain format and malformed-content
  coverage. Blank line-delimited records are intentionally skipped;
  selected addresses retain record ordinals. The 215 CLI grammar cases
  and 55 selected-source cases exercise runtime wiring and refusal controls.

The smell search covered grammar, selected-data loading, caller folding and
provider defaults. No new permissive load-bearing default, null/absence
conflation outside declared semantics, or silent invalid-element filter
was found. The executable-key `filter_map` classifies recognized keys;
it does not discard malformed configuration elements.

## Implementation Record and Decisions

The Phase 7 log's native lint/timing failures describe its pre-repair
checkpoint; the later repair record gives subsequent results and retains
the remaining guard failure. This review does not rewrite historical
measurements as current failures or infer repair from completion flags.
No newly verified false behavior statement in the implementation log or
implementation record required an in-place correction. The false statement
in a current topic page is R2-F1, as the review instructions require.

Accepted choices from review 1 remain accepted, including the actual
baseline's schema revision increment, mapping-only fallback declarations,
structured model provenance and the generator's existing read-only check
route. Neither finding changes them. No item warrants a later human review
or pending ruling.

## Repair

> **started at:** 2026-12-03T11:01:29+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F3 | Production-source guards exceed the L1 execution budget in normal package runs. Spec authority is the cross-cutting requirement for passing package tests. | fixed | The unfiltered native Claudine run passed 7,755 tests with the guard at 0.392 s and the slowest test at 4.823 s. The scanner retains its existing inputs, output positions, exact allowlists, and independently asserted exclusions. |
| R1-F3.1 | Claudine CLI `dry_run_launch_refusals::a_blacklisted_body_shell_line_is_refused` — At most 5 s; retain all assertions | already fixed | Both split cases assert the refusal status, retain exactly `composition.shell_approval` in dry-run, and prove no launch or marker. Linux took 1.068 and 1.450 s. Native Windows serial maximum was 2.950 s, and in-package durations were 2.269 and 3.907 s. |
| R1-F3.2 | Darkmatter `invalid_trigger_warnings::compose_approval_failure_keeps_a_child_only_warning` — At most 5 s; retain all assertions | already fixed | All four independent text and JSON cases preserve exit 1, one child warning, and the matching refusal. Linux maximum 0.100 s. Native Windows maxima were 0.494 s serial and 1.023 s in-package. |
| R1-F3.3 | Claudine CLI research graph `agent_permissions` — At most 5 s; retain all assertions | already fixed | Full graph control and four bounded previews assert exact roster order, provider, and model without launches or audio. Linux maximum 2.045 s. Native Windows maxima were 2.446 s serial and 4.682 s in-package. |
| R1-F3.4 | Claudine CLI research graph `coordinator_example_previews_the_model_config_roster` — At most 5 s; retain all assertions | already fixed | Four bounded model-config previews assert the exact tasks, providers, and models without a launch or audio. Linux maximum 1.636 s. Native Windows maxima were 2.260 s serial and 4.249 s in-package. |
| R1-F3.5 | Claudine CLI research graph `local_runners` — At most 5 s; retain all assertions | already fixed | A full graph and two bounded previews assert the local-runner roster, tasks, providers, and models. Linux maximum 2.058 s. Native Windows maxima were 2.900 s serial and 4.480 s in-package. |
| R1-F3.6 | Claudine CLI research graph `non_interactive_sessions` — At most 5 s; retain all assertions | already fixed | A full graph and four bounded previews retain every non-interactive case. The first two shards cover the former initial checks. Linux maximum 2.492 s. Native Windows maxima across the group were 2.919 s serial and 4.619 s in-package. |
| R1-F3.7 | Claudine CLI research graph `remaining_rows::non_interactive_sessions` — At most 5 s; retain all assertions | already fixed | Shards two through four cover the former remaining non-interactive rows with exact selection and no side effects. Linux maximum 2.492 s. Native Windows maxima were 2.919 s serial and 4.619 s in-package. |
| R1-F3.8 | Claudine CLI `sequence_list_parity::inline_list_and_load_data_share_prepared_rows_and_live_results` — At most 5 s; retain all assertions | already fixed | Both cases assert the exact three prepared rows, three provider launches, and three empty outputs. Linux maximum 1.502 s. Native Windows maximum was 2.119 s serial and 3.630 s in-package. |
| R1-F3.9 | Claudine CLI `sequence_shell_templates::forbidden_roots_are_still_refused` — At most 5 s; retain all assertions | already fixed | Separate `err`, `timing`, and `current` cases assert the exact refusal and no executed command. Linux maximum 1.349 s. Native Windows maxima were 1.870 s serial and 3.047 s in-package. |
| R1-F3.10 | Darkmatter `claudine_editor_parity::claudine_generated_verb_calls_run_no_actions_under_editor_requests` — At most 5 s; retain all assertions | already fixed | Separate editor documents preserve diagnostics, hover, completion, nullable rejection, and absence of effects, with a live tool control. The generated-verb case took 2.562 s serial and 3.897 s in the native package. The nullable case took 4.119 s in the native package. Linux focused maximum 1.828 s. |
| R1-F3.11 | Darkmatter `compose_report_diagnostics::other_families_report_their_positions_and_no_reference_details` — At most 5 s; retain all assertions | already fixed | Ten separate report cases preserve exact code, status, document positions, and absent reference detail. Linux maximum 0.086 s. Native Windows maxima were 1.240 s serial and 0.623 s in-package. |
| R1-F3.12 | Claudine CLI research graph `signals` — At most 5 s; retain all assertions | already fixed | A full graph and four bounded previews retain the complete signals roster and exact task and model results. Linux maximum 2.013 s. Native Windows maxima were 2.511 s serial and 4.277 s in-package. |
| R1-F3.13 | Related Claudine refusal and control cases keep exact live and dry-run assertions within bounded tests — At most 5 s; retain all assertions | already fixed | Thirty-eight split cases preserve live and dry-run refusal and positive controls. Linux focused checks passed. The complete native refusal module passed 43 tests, maximum 3.907 s. |
| R1-F3.14 | All shipped fleet graph and preview cases preserve coverage of the complete roster in bounded tests — At most 5 s; retain all assertions | already fixed | Each shipped fleet has its full graph control and bounded previews. The roster guard asserts exact ordered coverage for all three sources. The Linux module passed 124 tests and the native Windows module passed its 121 selected tests, maximum 4.682 s. |
| R1-F3.15 | Related Darkmatter child-warning and denial cases preserve warning counts, output, and effect checks in bounded tests — At most 5 s; retain all assertions | already fixed | Fifty split warning and denial cases retain the expected warning counts, refusal, and absence of effects. The native Windows module passed all 83 selected cases, maximum 1.023 s. The Linux focused maximum was 0.140 s. |
| R1-F3.16 | Related diagnostic report families preserve independent position and detail assertions in bounded tests — At most 5 s; retain all assertions | already fixed | The related report cases retain independent position, document, and policy assertions. The native module passed all 27 cases, maximum 1.016 s. The 17 related Linux cases passed, maximum 0.329 s. |
| R1-F3.17 | The editor depth control and generated, nullable, and variadic probes preserve document-specific editor results within the timing budget — At most 5 s; retain all assertions | already fixed | The depth-four control keeps distinct editor paths and hover assertions, observes no effects, and retains the live counter control. Linux took 1.881 s and the native package case took 2.983 s. The complete native editor module passed 42 tests. |
| R1-F3.18 | Task-input precedence approval cases keep their live and dry-run assertions within the same timing budget — At most 5 s; retain all assertions | already fixed | All seven native Windows serial baseline cases passed at 2.803–2.934 s. The repaired candidate passed all seven at 2.794–3.360 s, with the same exact output and launch assertions. |
| R1-F3.19 | The production-source transport guard stays within the L1 timing budget and checks every registered scan — At most 5 s; retain all assertions | already fixed | The independent syn transport scanner passed at 3.511 s in prior native lint and 2.459 s in the new Linux slice. |
| R1-F3.20 | Late-template shell approval checks each decision and its saved rules within the L1 timing budget — At most 5 s; retain all assertions | already fixed | Native baseline package 8.017 s and individual 3.97 s. One discovered candidate now serves five independent permission directories and caches, each asserting exactly one prompt and the saved rules. Linux final 0.195 s, native serial 0.683 s, native final package 1.197 s. |
| R1-F3.21 | The corresponding resolved-site approval test covers all decisions without re-capturing its request — At most 5 s; retain all assertions | already fixed | The native full run completed in 2.298 s. One request serves every decision; each gets a fresh configuration directory and asserts the offered rules, exact command, saved rules, and permit or denial outcome. |
| R1-F3.22 | The shell-program approval matrix covers every adapter, lifecycle event, and command shape within the L1 timing budget — At most 5 s; retain all assertions | already fixed | Earlier native package had 74 cases at or above 5 s, max 15.633 s. Reused preparation preserves 96 cases × five isolated decisions and ten single-command boundaries. Linux focused 109 passed, max 1.434 s. Native serial 106 passed, max 1.476 s. The final native package passed those 106 and the first-task control, max 2.199 s. |
| R1-F3.23 | Conditional shell-state scaling retains exact branch, step, and copy counts within the L1 timing budget — At most 5 s; retain all assertions | already fixed | The native package took 5.071 s at 100% CPU with eight runnable threads queued on 12 cores. The single native case passed in 3.12 s and Linux full took 1.673 s. All three sizes must stay together to measure both increments. The new unfiltered native Claudine run measured 4.823 s for the same checks. |
| R1-F3.24 | Inline-template owner preparation covers all six sites, four value shapes, and three build routes within the L1 timing budget — At most 5 s; retain all assertions | already fixed | Native baseline package 5.158 s and individual 6.32 s. Six site tests retain the complete four-value and three-build grid, with a roster guard. All seven passed, max 1.206 s in final Linux, 1.717 s in native serial, and 1.990 s in the final native package. |
| R1-F3.25 | The occurrence-matrix tolerance case asserts the full, reduced, and repaired diagnostic counts within the L1 timing budget — At most 5 s; retain all assertions | already fixed | Earlier native package 7.393 s and serial 5.835 s. Each of the 16 combinations now exercises its original, reduced, and repaired counts in independent launches with the same status assertions. Linux focused 48 passed (max 1.475 s), the native replacements passed serially at 1.585–1.864 s, and all 48 passed in the native package (max 1.679 s). |
| R1-F3.26 | The task-file child start test preserves exact entry and matching outcomes within the L1 timing budget — At most 5 s; retain all assertions | already fixed | Earlier Linux package 5.052 s under load, individual 3.296 s, and later package 3.500 s. Native loaded package 6.960 s, individual 4.690 s, and updated package 4.599 s. The exact entry-event assertions passed. |
| R1-F3.27 | The task-file sequence finalize test preserves exact following-sibling state within the L1 timing budget — At most 5 s; retain all assertions | already fixed | Earlier Linux package 5.007 s under load, individual 3.318 s, and later package 3.313 s. Native loaded package 6.823 s, individual 4.637 s, and updated package 4.653 s. The exact following-sibling assertions passed. |
| R1-F3.28 | First-position shell commands read a literal property as written within the L1 timing budget — At most 5 s; retain all assertions | already fixed | Native earlier loaded package 6.049 s, updated individual 4.078 s, and updated package 4.184 s. The 12-core rig read 99% CPU and a runnable queue of 15 during the earlier CLI phase. Each run checked the exact literal output. |
| R1-F3.29 | Frozen implementation-prompt routes keep their exact recorded commands and avoid repeated executable copies in each fixture — At most 5 s; retain all assertions | already fixed | Earlier native package empty-default 11.926 s, six siblings 5.123–8.228 s. The fixture links immutable binaries where supported with a copy fallback. All seven passed with the same exact launches and commands and no real commits. Maxima were 1.959 s in the Linux slice, 2.844 s in native serial, and 3.480 s in the updated native package. |
| R1-F3.30 | CLI refusal and sequence fixture siblings share immutable recorder and provider binaries while keeping their per-fixture state separate — At most 5 s; retain all assertions | already fixed | The relevant CLI suites share immutable installers for their provider, recorder, and echo fixtures. Linux focused 158 passed. The recorder tests remain selected in L1, both passed exactly, and the tier audit reported zero stranded tests. Native Windows passed all 552 selected cases across the four affected suites, maximum 4.184 s. |
| R1-F3.31 | The Darkmatter repository migration guard scans the complete declared scope within the L1 timing budget — At most 5 s; retain all assertions | already fixed | The four source-region scans still match their independent path expectations. Linux guard slice passes at 0.139 s and the review records the native package maximum of 0.966 s. |
| R1-F3.32 | The renamed-trigger guard scans its complete declared scope within the L1 timing budget — At most 5 s; retain all assertions | already fixed | The source filter still preserves the exact positive and negative controls. Linux guard slice passes at 0.209 s and the review records a native package maximum of 4.692 s. |
| R1-F3.33 | `claudine-cli::l1 doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_the_human_report_and_is_left_without_fix` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.697 s; no new native measurement |
| R1-F3.34 | `claudine-cli::l1 doctor::a_repair_blocked_by_a_held_lock_fails_in_both_formats_keeps_every_file_and_a_retry_repairs_it` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.374 s; no new native measurement |
| R1-F3.35 | `claudine-cli::l1 doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.063 s; no new native measurement |
| R1-F3.36 | `claudine-cli::l1 dry_run_body_mode::a_group_with_a_failed_start_cannot_register_the_earlier_write_back` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.152 s; no new native measurement |
| R1-F3.37 | `claudine-cli::l1 dry_run_body_mode::a_prompt_file_accepts_the_suggested_provider_flag_or_its_own_mapping` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.588 s; no new native measurement |
| R1-F3.38 | `claudine-cli::l1 dry_run_body_mode::admitted_group_from_whole_root_reference_registers` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.697 s; no new native measurement |
| R1-F3.39 | `claudine-cli::l1 dry_run_body_mode::admitted_standalone_task_group_registers` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.933 s; no new native measurement |
| R1-F3.40 | `claudine-cli::l1 dry_run_body_mode::referenced_group_conflict_precedes_competing_group` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.703 s; no new native measurement |
| R1-F3.41 | `claudine-cli::l1 dry_run_body_mode::referenced_registering_group_respects_capacity` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.855 s; no new native measurement |
| R1-F3.42 | `claudine-cli::l1 dry_run_body_mode::rejected_group_from_whole_root_reference_does_not_register` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.871 s; no new native measurement |
| R1-F3.43 | `claudine-cli::l1 dry_run_body_mode::rejected_group_of_referenced_sequence_does_not_register` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.910 s; no new native measurement |
| R1-F3.44 | `claudine-cli::l1 dry_run_body_mode::rejected_standalone_task_group_does_not_register` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.212 s; no new native measurement |
| R1-F3.45 | `claudine-cli::l1 dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.398 s; no new native measurement |
| R1-F3.46 | `claudine-cli::l1 dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.881 s; no new native measurement |
| R1-F3.47 | `claudine-cli::l1 dry_run_body_sections::earlier_sequence_finalize_adds_section` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.781 s; no new native measurement |
| R1-F3.48 | `claudine-cli::l1 dry_run_body_sections::earlier_sequence_success_adds_section` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.838 s; no new native measurement |
| R1-F3.49 | `claudine-cli::l1 dry_run_body_sections::entry_merges_literal_section` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.969 s; no new native measurement |
| R1-F3.50 | `claudine-cli::l1 dry_run_body_sections::entry_replaces_blank` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.684 s; no new native measurement |
| R1-F3.51 | `claudine-cli::l1 dry_run_body_sections::prompt_success_adds_section` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.957 s; no new native measurement |
| R1-F3.52 | `claudine-cli::l1 dry_run_body_sections::root_start_adds_section` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.739 s; no new native measurement |
| R1-F3.53 | `claudine-cli::l1 dry_run_body_sections::task_file_references_rewritten_sequence` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.651 s; no new native measurement |
| R1-F3.54 | `claudine-cli::l1 dry_run_collection_deferrals::a_map_beside_an_unrelated_write_composes` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.741 s; no new native measurement |
| R1-F3.55 | `claudine-cli::l1 dry_run_collection_deferrals::a_map_transform_reading_outputs_is_not_checked` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.790 s; no new native measurement |
| R1-F3.56 | `claudine-cli::l1 dry_run_collection_deferrals::inline_item_binding::a_sequence_inline_prompt_map_reading_its_item_is_not_an_undeclared_read` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.768 s; no new native measurement |
| R1-F3.57 | `claudine-cli::l1 dry_run_dropped_optionals::a_referenced_documents_body_step_refuses_its_invalid_optional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.447 s; no new native measurement |
| R1-F3.58 | `claudine-cli::l1 dry_run_dropped_optionals::an_inline_prompt_task_refuses_its_documents_invalid_optional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.480 s; no new native measurement |
| R1-F3.59 | `claudine-cli::l1 dry_run_group_scope::a_catalog_entry_leg_bracket_read_is_conditional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.926 s; no new native measurement |
| R1-F3.60 | `claudine-cli::l1 dry_run_group_scope::a_catalog_entry_leg_dotted_read_is_conditional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.968 s; no new native measurement |
| R1-F3.61 | `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_bracket_read_is_conditional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.022 s; no new native measurement |
| R1-F3.62 | `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_dotted_read_is_conditional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.975 s; no new native measurement |
| R1-F3.63 | `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_parenthesized_read_is_conditional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.051 s; no new native measurement |
| R1-F3.64 | `claudine-cli::l1 dry_run_group_scope::an_inline_prompt_on_a_leg_is_conditional` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.614 s; no new native measurement |
| R1-F3.65 | `claudine-cli::l1 dry_run_initialized_files::a_templated_sequence_inline_prompt_inclusion_is_not_checked::generated` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.631 s; no new native measurement |
| R1-F3.66 | `claudine-cli::l1 dry_run_interactive_session::model_presence::inline_task::populated` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.627 s; no new native measurement |
| R1-F3.67 | `claudine-cli::l1 dry_run_later_state::a_body_interpolation_on_the_step_position_passes_both_runs_in_every_spelling::s0` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.581 s; no new native measurement |
| R1-F3.68 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.532 s; no new native measurement |
| R1-F3.69 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s0` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.539 s; no new native measurement |
| R1-F3.70 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s1` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.505 s; no new native measurement |
| R1-F3.71 | `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s2` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.511 s; no new native measurement |
| R1-F3.72 | `claudine-cli::l1 dry_run_later_state::a_page_block_on_later_outputs_is_conditional_in_every_spelling::s3` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.716 s; no new native measurement |
| R1-F3.73 | `claudine-cli::l1 dry_run_later_state::a_root_body_step_on_later_outputs_is_the_probes_empty_body_in_every_spelling::s3` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.486 s; no new native measurement |
| R1-F3.74 | `claudine-cli::l1 dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s0` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.800 s; no new native measurement |
| R1-F3.75 | `claudine-cli::l1 dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s1` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.872 s; no new native measurement |
| R1-F3.76 | `claudine-cli::l1 dry_run_later_state::an_enum_property_on_later_outputs_is_refused_by_discovery_and_not_judged_in_every_spelling::s2` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.553 s; no new native measurement |
| R1-F3.77 | `claudine-cli::l1 dry_run_later_state::schema_after_a_write_of_its_key_is_not_judged` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.934 s; no new native measurement |
| R1-F3.78 | `claudine-cli::l1 dry_run_later_state::schema_after_an_unrelated_write_is_the_proven_constraint` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.688 s; no new native measurement |
| R1-F3.79 | `claudine-cli::l1 dry_run_later_state::with_chain_to_a_written_key_is_known_at_the_tasks_turn` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.844 s; no new native measurement |
| R1-F3.80 | `claudine-cli::l1 dry_run_later_state::with_chain_under_another_name_is_known_at_the_tasks_turn` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.810 s; no new native measurement |
| R1-F3.81 | `claudine-cli::l1 dry_run_later_state::with_literal_under_a_write_of_its_key_passes_both_runs` — At most 5 s; retain all assertions | already fixed | Recorded final native package 3.809 s; no new native measurement |
| R1-F3.82 | `claudine-cli::l1 pi_managed_rpc::automatic_help_turned_off_by_environment_prints_nothing_and_stops_the_same` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.396 s; no new native measurement |
| R1-F3.83 | `claudine-cli::l1 section_value_origin::a_task_with_section_is_cited_at_its_supplier` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.549 s; no new native measurement |
| R1-F3.84 | `darkmatter-lsp::l1 current_member_diagnostics::sequence_task_guard` — At most 5 s; retain all assertions | already fixed | Recorded final native package 4.631 s; no new native measurement |
| R1-F3.85 | `claudine::l1 context_construction_guard::production_source_builds_contexts_only_through_the_builder` — At most 5 s; retain all assertions | fixed | The unfiltered native Claudine package run measured 0.392 s, with the exact guard assertions passing. The original quiet-package failure took 5.389 s. The repaired guard took 0.666 s in isolation on Windows and 0.235 s in the full Linux Claudine run. |
| R1-F3.86 | Shared context scanner preserves exact qualified, aliased, invocation-local and allowlist hits through source sanitization. | clean | The scanner predicates and exact-count allowlist are intact. Before/after Linux profiling yielded the same 202 ordered sites across 11 production roots; exact planted Darkmatter fixture results pass. |
| R1-F3.87 | Shared source walker preserves the existing traversal and source inventory, production sanitization, test exclusions and locations. | fixed | Scan skips impossible raw-string and cfg-marker starts and reads character width from the original UTF-8 string. On Windows the original and candidate emitted the same 512 byte-identical production files and 61 exact sites. Native debug median over three iterations fell from 0.521 s to 0.286 s and CPU time fell 42%. The raw-text file filter measured 0.521–0.561 s in the stage profile, so the repair keeps the full guard scan. The fixture asserts the two retained located hits and excludes the raw/byte-string and test-only hits. |
| R1-F3.88 | Claudine CLI and generator context guards retain exact coverage and meet the L1 budget. | clean | Both exact-allowlist guards passed in the full Linux Claudine run at 0.122 s (CLI) and 0.020 s (generator). |
| R1-F3.89 | Darkmatter library, CLI and language-server context guards retain exact coverage and meet the L1 budget. | clean | The 82-test guard slice and full Linux Darkmatter run passed. The library, CLI, and language-server guards took 0.299 s, 0.047 s, and 0.073 s in the full run. |
| R1-F3.90 | Other shared walker consumers retain production scan coverage and meet the L1 budget. | clean | The Linux comparison covered 11 roots with 1,780 byte-identical sanitized files and 202 identical ordered sites. The planted controls assert independently expected sites and exclusions. |
| R1-F3.91 | Messenger lib and CLI context guards retain exact allowlist coverage under any shared scanner change. | clean | Both exact-allowlist guards passed in the full Linux Messenger run at 0.030 s for the library and 0.011 s for the CLI. |
| R1-F3.92 | Simplified Schema context guard retains the complete source inventory plus exact optional-context and allowlist checks. | clean | The full and minimal Linux variants passed the complete-roster, single allowed optional-context site, and exact ambient allowlist checks at 0.034 s and 0.028 s. |
| R1-F3.93 | Biscuit File and Simplified Schema path/dependency guards retain coverage if shared source walking or sanitization changes. | clean | Biscuit File and Simplified Schema full Linux runs passed their source, dependency and path guard assertions. Byte-equivalence checks also covered their production roots. |
| R1-F3.94 | Claudine library path-lookup guard retains target/allowlist coverage. | clean | Claudine shared guard slice passed, maximum 0.332 s in this module. |
| R1-F3.95 | Claudine CLI path-lookup guard retains target/allowlist coverage. | clean | Claudine shared guard slice passed, maximum 0.160 s in this module. |
| R1-F3.96 | Claudine library lifecycle implementation guard retains its exact shared-seam requirements. | clean | Claudine shared guard slice passed, maximum 0.294 s in this module. |
| R1-F3.97 | Claudine CLI lifecycle implementation guard retains its exact shared-seam requirements. | clean | Claudine shared guard slice passed, maximum 0.175 s in this module. |
| R1-F3.98 | Claudine library type-scope ownership guard retains its provider and consumer coverage. | clean | Claudine shared guard slice passed, maximum 0.274 s in this module. |
| R1-F3.99 | Darkmatter library path-lookup guard retains target/allowlist and caller coverage. | clean | Darkmatter guard slice passed, maximum 0.477 s in this module. |
| R1-F3.100 | Darkmatter library dependency direction guard preserves its source and dependency checks. | clean | Darkmatter guard slice passed, maximum 0.320 s in this module. |
| R1-F3.101 | Darkmatter library semantic-results guard checks every cache boundary. | clean | Darkmatter guard slice passed, maximum 0.306 s in this module. |
| R1-F3.102 | Darkmatter library schema-language ownership guard detects every prohibited grammar dependency. | clean | Darkmatter guard slice passed, maximum 0.843 s in this module. |
| R1-F3.103 | Darkmatter library type-scope ownership guard retains its provider and consumer coverage. | clean | Darkmatter guard slice passed, maximum 0.314 s in this module. |
| R1-F3.104 | Darkmatter library glob-implementation guard retains all registered scopes and allowances. | clean | Darkmatter guard slice passed, maximum 0.392 s in this module. |
| R1-F3.105 | Darkmatter CLI spawn-site guard retains source-scanner and excluded-helper coverage. | clean | Darkmatter guard slice passed, maximum 0.067 s in this module. |
| R1-F3.106 | Darkmatter language-server type-scope guard retains its provider-dependency checks. | clean | Darkmatter guard slice passed, maximum 0.243 s in this module. |
| R1-F3.107 | Biscuit File library path-lookup guard retains target/allowlist coverage. | clean | Production path guard passed in Biscuit File's full Linux run at 0.035 s. |
| R1-F3.108 | Biscuit File CLI path-lookup guard retains target/allowlist coverage. | clean | Production path guard passed in Biscuit File CLI's full Linux run at 0.005 s with an empty allowance list. |
| R1-F3.109 | Simplified Schema path-lookup guard retains target/allowlist coverage. | clean | Simplified Schema's production path and ambient-state guard passed in the full and minimal runs at 0.045 s and 0.044 s. |
| R1-F3.110 | Simplified Schema dependency direction guard retains source and dependency checks. | clean | All four dependency checks passed in both Linux variants. The positive violation controls and source and manifest scope assertions passed; maximum 0.041 s. |
| R1-F3.111 | Darkmatter CLI path-lookup guard retains dependency import, boundary, branch and exact-allowance checks. | clean | All 21 tests passed, with the production guard at 0.037 s and a maximum of 0.041 s. |
| R1-F3.112 | Claudine CLI's independent sanitizer still supports the exit, override, spawn, switch and test placement guards within the L1 budget. | clean | Anchored Linux slice passed 78 tests, with a maximum of 0.900 s for these consumers and exact positive and excluded controls retained. Transport is separately accounted for in .19. |
| R1-F3.113 | Darkmatter CLI depth-four container schema control meets the native L1 timing rule and retains its located failures. | clean | The package assertions passed at 5.964 s and the exact native test passed alone at 3.535 s. During the package run the rig sampled 96.4–99.9% CPU and a runnable queue of 8–28 on 12 logical processors. |
| R1-F3.114 | Darkmatter CLI post-initialize prologue control meets the native L1 timing rule and reads the changed target. | clean | The package assertions passed at 5.061 s under the load measured in .113. The exact native test passed alone at 4.193 s. |
| R2-F1 | Docs overstate which sequence executable forms accept composition-only options. Decision 1 supplies the allowed options and diagnostic. | fixed | The canonical topic, CLI, schema guidance, source comments and both skill audiences agree with Decision 1. The final focused L1 slice passed all 30 cases; the slowest took 1.526 s. |
| R2-F1.1 | Canonical Operations prose permits the option on composition tasks and links to the allowed-options table. | fixed | Operations describes the three eligible task keys, the prompt target qualification, and the OPERATION value and links to the option table. |
| R2-F1.2 | Allowed controls cover compose, inline-compose, and prompt dispatch to either composition document class. | clean | Public graph asserts the exact document path and operation/flow values for compose, inline-compose, and both prompt composition targets. Test passed at 0.745 s in the full Linux Claudine run. |
| R2-F1.3 | Forbidden controls cover shell, side_effect, groups, task files, inline and referenced child sequences, and prompt dispatch to a child sequence. | clean | Both options are refused on each of the eight listed forms with no-option positive controls. The public discovery and graph APIs assert the code, executable, file and their respective authored and normalized paths. Test passed at 0.890 s in the full Linux Claudine run. |
| R2-F1.4 | Task option table, group defaults and the prompt dispatch caveat express their distinct scopes. | fixed | The table and caveat separate accepted options, group defaults, and the ignored defaults when prompt calls a child sequence. The group test checks exact values and absent inherited values. |
| R2-F1.5 | CLI guide, composition topic, caller and repo skills, help and source comments use the same option contract. | fixed | CLI docs, caller/repo skills, and the shared preflight comments now match resolved dispatch. Composition docs and the three help surfaces already matched the contract; the focused help routing checks passed. |
| R2-F1.6 | Recurrence controls cover dry-run statuses, inheritance, executable classification counts and root-roster ownership already repaired in R1-F5. | already fixed | The focused checks retained 0/1/2 dry-run statuses, help routing, inline/referenced inheritance, the eight-executable count, and the ordered research fleet roster guard. |
| R2-F1.7 | Canonical referenced-sequence table cell and target-qualified prompt rows match Decision 1 for both operation and flow. | fixed | Two prompt rows express their distinct targets and permissions. The existing referenced-sequence row already rejects both options; both rejections pass the public checks. |
| R2-F1.8 | Caller sequence skill qualifies prompt support by the target class and its published copy carries the same rule. | fixed | Claudine just publish-skills exited 0. The installed sequences.md spells out compose and inline-compose targets for prompt operations. |
| R2-F1.9 | The canonical executable table describes all supported prompt target formats and roles. | fixed | The executable table links prompt dispatch to the document class matrix, covering Markdown, YAML, JSON, JSON5, JSONL and NDJSON. |
| R2-F1.10 | The canonical group fields table limits operation and flow defaults to the legs that consume them. | fixed | The group field describes defaults for composition document legs and precedence for their explicit values. The public graph test checks each eligible leg and the shell and both kinds of sequence leg. |
| R2-F1.11 | The sequence CLI environment table and frontmatter topic qualify per-task overrides by target class. | fixed | The sequence CLI environment table and frontmatter topic name composition tasks and the CLI fallback. The OPERATION handoff and group override regressions passed. |
| R2-F1.12 | Repo skill describes both executable/form validation and prompt target validation. | fixed | The repo skill distinguishes authored option advice from target-specific validation and names both input discovery and graph preparation. Each public entry point runs the paired refusal checks. |
| R2-F1.13 | Registered schema docs distinguish executable/form advice from resolved prompt-target option validation. | fixed | Schema docs distinguish executable/form spelling advice from resolved-target refusal, including the diagnostic code. |
| R2-F1.14 | The neighboring completion-verdict passage limits per-step composition verdicts to steps that compose documents. | fixed | The sequence guide scopes completion verdicts to document composition and links executable tasks to their grammar. The existing runtime dispatch distinguishes documents, shell commands and side effects. |

### Outcome

**Complete** in 43 min 47 s. Parent findings total 2 = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. The ledger closes all 128 instance rows. No findings remain open.

| Verification | Result |
| --- | --- |
| Linux `just test` and `just lint` in `claudine`, `darkmatter`, `simplified-schema`, `biscuit-file`, and `messenger` | All five lint gates passed. L1 passed 16,556 Claudine, 19,285 Darkmatter, 5,123 Simplified Schema, 1,356 Biscuit File, and 788 Messenger test executions, with no timing violations. |
| Claudine `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 sequence_review_screen sequence_container_ctrl_c` | Seven passed in detached tmux. |
| Root `just check-tier-coverage claudine darkmatter simplified-schema biscuit-file messenger` | All five areas listed with zero stranded tests. |
| `just cross-check claudine --os windows` and `just cross-check claudine --os windows context_construction_guard::production_source_builds_contexts_only_through_the_builder` | The unfiltered native run passed 7,755 tests without timing violations. The isolated guard passed. |
| `just cross-check darkmatter-cli --os windows` | All 3,027 assertions passed. The two tests over five seconds on the loaded rig cleared the timing rule in the individual runs below. |
| `just cross-check darkmatter-cli --os windows claudine_schema_bundle::depth_four_container_controls_validate_and_their_innermost_defects_are_located` and `just cross-check darkmatter-cli --os windows compose_after_initialize::a_prologue_reads_the_post_initialize_target` | Each selected and passed one test within the time limit. |
| Claudine `just publish-skills` and repository `git diff --check` | Passed. The installed caller skill was checked against the corrected operation and flow contract. |
