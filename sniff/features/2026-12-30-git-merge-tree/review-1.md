---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Selecting a linked worktree from the main checkout mislabels its location
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-30T15:26:48-08:00"
spec: 2026-12-30-git-merge-tree/spec.md
implemented: true
implemented-by: claude/opus
repaired-on: "2026-12-30T15:34:00-08:00"
description: "A **feature** review of `2026-12-30-git-merge-tree/spec.md`"
feature: 2026-12-30-git-merge-tree/review-1.md
next: 2026-12-30-git-merge-tree/review-2.md
---

# Review 1

The feature is not ready: one reproducible text-report defect remains. The
merge prediction, fallback, isolation, and sharing checks run during this
review passed. No finding needs an author decision.

Reviewed the implementation through commit `e58b2157e`, the specification,
plan, implementation log, affected documentation, and the callers in Sniff,
Worktree, and Darkmatter. Two agents independently extracted implementation
decisions and specification constraints before the code review.

## Findings

### R1-F1 — Selecting a linked worktree from the main checkout mislabels its location

**Priority: high. Authority: defect.** In the Sniff CLI, running
`sniff --plain repo git-status --worktree feature` from the main checkout
prints `you are in the main worktree located at …/feature-dir`. That path
belongs to the selected linked checkout. This is an ordinary supported
selector, and the report gives the wrong identity for the displayed location.
The implementation log acknowledges this defect but leaves it unchanged
because it predates this feature; the review instructions explicitly include
such defects.

**Defect class:** a report combines the selected checkout's path with the
launch checkout's physical-location classification.

The Sniff library's [selection code](/home/build/wt/rusty-biscuit/feat-mqtt-explorer/sniff/lib/src/filesystem/git/status_report.rs:278)
replaces `repo_root` and `current_branch` while preserving the physical
`in_worktree` flag and the worktree map's `is_current` markers. The Sniff
CLI's [main-checkout rendering arm](/home/build/wt/rusty-biscuit/feat-mqtt-explorer/sniff/cli/src/output/filesystem/mod.rs:932)
then chooses the word `main` from that physical flag but the location from
the replaced root. The selected-worktree title is correct, making the
contradiction visible within one report.

**Reproduction:** initialize a `main` repository with one committed file,
create linked branches `feature` in `feature-dir` and `sibling` in
`sibling-dir`, then run the following from the main checkout:

```sh
sniff --plain repo git-status --history 0 --worktree feature
sniff --plain repo git-status --history 0 --worktree feature-dir
sniff --plain repo git-status --history 0 --worktree feature --refresh-remotes
```

All three commands succeeded and mislabeled `feature-dir` as the main
worktree. The fixture had no remote, so refresh needed no network access.
These checks used the built CLI, not a manufactured renderer value.

The sweep followed the selected root into the title, location label, branch
and divergence line, other-worktree summary, prediction suppression, and JSON
projection. Branch and directory selectors, ordinary and refreshed text, and
main and linked launch locations were checked:

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Main-checkout text arm | Main launch, `--worktree feature` | `main` labels `feature-dir`; selected branch detail is omitted | One checkout's identity, path, and available detail agree |
| R1-F1.2 | Main-checkout text arm | Main launch, `--worktree feature-dir` | Same mislabel through directory selection | Same consistent selected-checkout description |
| R1-F1.3 | Main-checkout text arm | Main launch, branch selector plus refresh | Same mislabel even with selected details available | Same consistent selected-checkout description |
| R1-F1.4 | Main-checkout text arm | Main launch, no selector | Clean: `main` labels the main root | Main root and identity agree |
| R1-F1.5 | Linked-checkout text arm | Linked launch, no selector or selector naming itself | Clean: directory, branch, and available counts agree | Current linked checkout's facts |
| R1-F1.6 | Linked-checkout text arm | Linked launch, sibling selected by branch and directory | Clean: sibling directory and branch agree; launch counts and warning are absent | Selected sibling's identity; no launch prediction attributed to it |
| R1-F1.7 | Status title and selection preparation | Both launch kinds, linked selection | Clean: title names selected branch; root and branch are selected values | Selected status and history |
| R1-F1.8 | Prediction decision and JSON projection | Main and linked launch with sibling selection | Clean: JSON remains valid; physical flags stay physical; default prediction scope remains launch-based | Preserve the spec's physical prediction scope and independent map |
| R1-F1.9 | Other-worktree summary | Main and linked launch, with and without selection | Counts remain launch-based; no additional counting defect established | Keep the chosen meaning consistent with the repaired Worktrees description |

**Recommended repair:** make explicit linked-worktree selection use a
consistent selected-worktree description in the renderer, including its
directory label and already available branch/count facts. Keep the library's
physical flags and prediction scope intact. Do not add repository discovery
to rendering. Add CLI regressions for main-launch selection by branch and
directory, with a refreshed case proving that available counts survive. This
is a bounded presentation repair, not a reason to redesign the report model.

## Implementation decisions (informational)

None of these requires a human stop or a later confirmation. Where the spec
already decides an item, it is identified below rather than sent back to the
author. Choices concerning unsupported inputs fail explicitly instead of
inventing a merge result.

| Implementation decision | Review disposition |
| --- | --- |
| Skip a nonexecutable Git candidate on `PATH`, use a later executable candidate, and report denied rather than missing if none works | Keep. Matches ordinary executable lookup while preserving the fallback boundary. |
| Reject missing or malformed alternate object-store entries instead of Git's warning-and-skip behavior | Keep. Explicit unavailability avoids reporting a result from incomplete object access. |
| Start comparison children in separate terminal sessions, including live drivers | Keep. Implements the disabled-prompt requirement without a terminal wait. |
| Refuse nested relative alternates that gix resolves incorrectly | Keep as a documented unsupported input under acceptance criterion 3's explicit-unavailability allowance. The alternate parser resolves ownership correctly; the later reader refuses the unsupported object access. Full Git-backed support was omitted to avoid another history/commit-reading route for this unusual setup. |
| Detect missing commits during gix's merge-base search | Keep. Required to avoid claiming unrelated histories after an incomplete walk. |
| Reject configured built-in-name drivers, invalid merge settings, and divergent submodules before the public predictor switched engines | Keep. Final behavior is required; landing order needs no author review. |
| Conservatively refuse some multiple-base submodule merges | Keep. Exact combined-ancestor evaluation was deferred because it requires most of a merge before deciding whether local submodule history is needed; the spec permits unknown/error here. |
| Preserve validated `merge.conflictStyle` in private config | Keep. It can affect synthesized ancestors and is data, not a command. |
| Strictly validate replacement chains, symbolic replacements, malformed history records, and unknown graft parents | Keep. Malformed or unsupported history is unavailable, as the spec requires. |
| Accept the fallback's documented lack of split-directory rename detection | Keep. The paired-engine test states the difference; acceptance criterion 1 permits legitimate engine differences. Adding a directory-rename detector or broadly refusing ordinary moves was deliberately omitted. |
| Require byte-identical committed, staged, and checkout attributes for live fallback, including refusing CRLF differences or a deleted checkout attribute file | Keep the conservative equivalence boundary. EOL-aware and deleted-file equivalence were omitted because they would duplicate version-dependent attribute rules. |
| Also refuse live fallback under inherited `git -c` settings or a sparse index | Keep. These inputs cannot be reproduced safely by the fallback. |
| Capture each detailed worktree's own effective configuration | Keep. This preserves worktree-specific settings and follows the spec's selected-worktree requirement. |
| Propagate failed counts while retaining valid counts after prediction-only failure | Required by the spec, not an unresolved decision. Corrected the contrary characterization in the log. |
| Show a selected sibling's counts only if already gathered, rather than adding another comparison | Keep lazy collection. The incorrect main-launch identity is separately covered by R1-F1. |
| Regather the full listing when merge settings change during a refresh wait | Keep. Reusing the existing full gather avoids another partial refresh implementation; comparison-only refresh was deliberately omitted. |
| Rename the performance label to `prune records`, retaining machine-readable `commit` | Keep. The visible label reflects the remaining work. |
| Leave old comparison-cache files unread and untouched | Required by the spec; no cleanup decision remains. |
| Optimize the diagram library and three font packages in the test profile | Keep. Two slow-test attempts were recorded; this is reversible test-build configuration. |
| Locate malformed Git configuration by inspecting candidate files after opening fails, and improve diagnostics across Sniff | Keep. The public input tests verify the resulting location. |
| Leave malformed CLI shallow-file errors and file-valued alternate errors without line locations on certain routes | Informational diagnostic limitation. The commands fail explicitly; pre-opening validation was omitted to avoid eager reads in every command. This does not produce an incorrect merge answer. |
| Reject `GIT_REFERENCE_BACKEND` as an unsupported override | Keep. Avoids silently using a different ref backend. |
| Cache Git's version per captured context and clones | Keep. The partial-clone version check is conditional; a new capture may ask again. |
| Use scripted runner results for byte parsing and real children for launch failure, deadline, and termination | Keep. Tests cross the boundary each requirement actually depends on. |
| Set the CLI binary name explicitly on Windows and fix the test fixture's inherited EOL setting | Keep. These are targeted portability repairs. |
| Cache the terminal library's font-size observation once per process | Keep. Removes repeated macOS subprocesses consistently with its existing font-name cache. |
| Escape branch names in worktree details and local-branch output | Keep. Preserves literal names through the existing terminal components. |
| Leave the known main-launch selected-worktree mislabel alone because it predates the feature | Ordinary repair required: R1-F1. Its age does not exclude it from this review. |
| Explicitly refuse SHA-256 and reftable instead of implementing new readers | Allowed by the spec's unsupported-format rule. |
| Record the supplied Git 2.37 usage result without rebuilding that release | Keep. Acceptance criterion 4 asks for the supplied result in the log; it is labeled as supplied evidence. |
| Use upstream release evidence to choose the no-lazy-fetch version floor | Keep. The version table includes backported patch releases and fails closed for unknown versions. |
| Defer public declarations and sharing until later implementation phases | Completed by the final implementation; no remaining deferral. |
| Stop graph/schema slow-test tuning after two attempts and avoid repeating unchanged dependent suites after test-only edits | Follow repository policy. Remaining reported slowness is recorded below; cross-OS evidence is left to CI rather than used as a readiness gate. |

The only deliberately unfinished behavior that needs repair in this review
is the selected-worktree mislabel. The other omissions above have explicit
unsupported/error outcomes, documented engine differences, or concern
diagnostics and verification scope. No choice passes the test for spending
the author's time on a ruling.

## Verification and requirement coverage

Review runs used Linux and Git 2.55.0. Test counts below refer to actual
selected tests, not the size of the available suite.

| Review run | Result |
| --- | --- |
| Sniff prediction, isolation, public configuration inputs, CLI worktree matrix | 81 passed; longest 3.084 s |
| Sniff history, attributes, both public merge engines, status preparation | 107 passed; longest 0.609 s |
| Worktree listing structures, process accounting, settings-change regather | 16 passed; longest 0.138 s |
| Worktree repository-backed comparisons, duplicate sharing, changed tips, drivers, cache removal | 23 passed; longest 0.347 s |
| Darkmatter public conflict expressions and structured errors | 15 passed; longest 0.230 s |
| Sniff real-terminal styling, through `just test-l2 level2_git_status_styling::` | 1 passed in tmux, 0.337 s |
| `just check-tier-coverage sniff` | No stranded tests |

The focused runs used the canonical `just test-slice` recipes. New integration
modules are declared in their consolidated test roots; the terminal fixture
and L2 target share the declared `test-fixtures` feature. No L1 test measured
in the review reached five seconds.

| Spec acceptance criterion | Verification level and evidence |
| --- | --- |
| 1: existing conflict behavior through both engines | Level 1: public tests run in both `with_git` and `without_git` modules, including read-only, direction, rename, and criss-cross cases. |
| 2: divergent delete/edit case avoids gix merge | Level 1: work counters in `git_alone_answers_where_gix_would_search_for_renames`. |
| 3: result table, fallback boundary, unusual histories and formats | Level 1: scripted output and real-child error tests; Git-oracle history tests; explicit format refusals in snapshot/input tests. |
| 4: old Git result, paths, direction and moved refs | Supplied Git 2.37 evidence is recorded as such; Level 1 exercises byte paths, suffixes, direction, and captured IDs after refs move. |
| 5: drivers, attributes, filters, hooks and document errors | Level 1 marker-file checks under ordinary and altered history, paired public tests, and Darkmatter's expression tests. |
| 6: source unchanged, cleanup, partial clones | Level 1 real Git children and local fixtures verify source snapshots, seeded loose/packed results, missing blobs, fetch markers, and timeout cleanup. |
| 7: sharing, cache removal, retained stores and cost | Level 1 repository-backed tests verify concurrent duplicate results, independent parallel pairs, changed tips/settings, no disk comparison cache, retained fork records, and child counts. The log records 13 performance tests with unchanged limits; this review did not rerun the performance suite. |
| 8: selection and report behavior | Level 1 public-result and CLI tests cover null/zero/false, unknown, disabled, sibling and branch selectors, filters, and wording. Direct CLI checks expose R1-F1. Existing terminal styling has Level 2 tmux verification. |
| 9: supported operating systems | Implementation log supplies macOS, native Windows, and WSL2 runs and their limits. This review reran Linux only; cross-OS evidence does not block readiness under the review rules. |
| 10: documentation and consumers | Inspected library/API docs, CLI guide, dependency notes, README overviews, Worktree guides, Darkmatter reference/caller skill, and repository skills. No stale exclusively-in-process promise found in the reviewed prediction documentation. |

There is no keyboard, mouse, paste, or terminal-input encoding requirement in
this feature, so Level 3 evidence is not required. Merge results, JSON, and
literal wording need Level 1; terminal styling has an actual Level 2 capture.

## Input robustness

The changed readers handle Git configuration, object-store lists, replacement
refs, grafts, and shallow records. Invalid values fail capture/history or
produce an unavailable prediction beside valid counts; they never become an
empty successful merge. Defaults apply only to omitted settings. Git config
has string values rather than JSON null/array/object types: literal `null`
is tested as a string, and an implicit key differs from an explicit empty
value. Repeated configuration keys intentionally follow Git's last-value
rule.

The public `comparison_inputs` tests were rerun. They cover controls and
single edits through the shared boolean, nonnegative-integer, enum, and
program-selection validators; include syntax, malformed documents, continuation,
CRLF, empty/missing values, literal `null`, overflow, and unknown values.
Shallow/graft/ref/alternate cases cover their own empty, duplicate, malformed,
missing-target, quoting, and incomplete-record outcomes. The CLI tests check
loader wiring and errors, with the known location limitations listed above.

The scan for `serde(default)`, `Option`, `filter_map`, `unwrap_or_default`, and
`.ok()` was checked against the changed readers. Invalid settings and IDs
become typed errors; unresolvable stores fail capture; unreadable versions
are unsupported; Worktree deliberately projects a failed comparison to
unavailable. The nullable output fields are serialization semantics, not
configuration validators. No additional input-shape finding was established.

## Implementation record correction

Corrected the implementation log's claim that failed counts were unspecified,
and added a dated explanation and verification. The spec explicitly requires
Sniff history errors to propagate; the public status test passed. This was a
factual correction to the record, not a finding or a human-review item. The
spec and its frontmatter were left unchanged.

### Reported slow tests

No newly measured review test was slow. The implementation's previously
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

## Repair

> **started at:** 2026-12-30T15:34:00-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Selecting a linked worktree from the main checkout mislabels its location. **Class:** a report about a selected checkout presents facts observed for the launch checkout as if they were the selected one's. | fixed | Scan: `grep -rnE 'in_worktree\|is_current\|base_repo_root\|current_branch\|\.repo_root\|\.worktrees\|\.branches\|\.tracking\|\.remotes\|current_prediction_requested' --include=*.rs`: 153 lines in `sniff/cli/src` (8 files), 241 in `sniff/lib/src` (21 files), tests included. `commands/repo.rs` is the only production caller of the status preparation, so only its text and JSON can carry a selection. Each shape was run against a fixture with different counts per branch. With the old production code restored, the five new library tests and six of the seven new CLI tests failed; the seventh is the R1-F1.4 control. The two new render tests and the R1-F1.15 additions were not checked that way. |
| R1-F1.1 | Main launch, `--worktree feature`: identity, path, branch, and available counts agree | fixed | `git_status_worktrees::selecting_from_the_main_checkout_by_branch_describes_the_selection`; the review's commands rerun on the built CLI. **Decision:** a worktree the reader is not in is headed `Selected Worktree:` and reads "the feature-dir worktree is located at …". Alternative: reuse "you are in the …", rejected as false. The `main:` line is left out from the main checkout because its path is not in the report and rendering must not discover it. |
| R1-F1.2 | Main launch, `--worktree feature-dir`: same | fixed | `git_status_worktrees::selecting_from_the_main_checkout_by_directory_describes_the_selection`; built CLI |
| R1-F1.3 | Main launch, selector plus `--refresh-remotes`: same, with the gathered counts | fixed | `git_status_worktrees::a_refreshed_selection_from_the_main_checkout_keeps_its_counts`; built CLI |
| R1-F1.4 | Main launch, no selector: `main` labels the main root | clean | `git_status_worktrees::the_main_checkout_without_a_selection_describes_itself`, which also passes on the old code |
| R1-F1.5 | Linked launch, no selector or one naming itself: its own facts and warning | clean | `git_status_worktrees::selecting_the_launch_worktree_by_branch_keeps_its_warning`, `…_by_directory_keeps_its_warning`, `text_warns_of_a_conflict` |
| R1-F1.6 | Linked launch, sibling selected: the sibling's identity, no launch prediction. "you are in the sibling-dir worktree" is false for the reader, who is in `feature-dir` | fixed | `git_status_worktrees::a_selected_sibling_is_not_called_the_readers_worktree`; `git_status_rendering` `a_selected_sibling_never_borrows_the_launch_worktrees_facts` |
| R1-F1.7 | Status title, history, and working-tree changes describe the selection | clean | `status_report::tests::a_selected_worktree_supplies_history_status_and_head_from_shared_refs`; title asserted in the R1-F1.1 test |
| R1-F1.8 | Prediction scope and physical JSON flags stay launch-based | clean | `git_status_worktrees::json_selecting_a_sibling_still_predicts_for_the_launch_worktree`; physical flags asserted in the R1-F1.11 library test |
| R1-F1.9 | Other-worktree count excludes the worktree being described: main launch selecting one of N reports N - 1, not N | fixed | The R1-F1.1–.3 and .6 CLI tests expect 1 other of 2 when selecting; the R1-F1.4 test expects 2 without a selection |
| R1-F1.10 | Relative label of the `main:` line is computed from the launch directory, not the selected one | fixed | `git_status_rendering` `the_main_worktrees_label_is_relative_to_the_launch_worktree` |
| R1-F1.11 | `branches[]` ahead/behind (JSON and `-v` text) are relative to the selected branch, as documented. Today `main - 0 ahead, 0 behind` is printed beside current `feature` | fixed | `status_report::tests::a_selected_worktree_supplies_branch_and_tracking_counts`, which also compares with a run inside the worktree; `git_status_worktrees::verbose_branch_counts_are_relative_to_the_selection`. **Decision:** recompute in the library, since the renderer has no correct counts to show; omitting them would lose documented facts. The launch checkout's own comparison is skipped, so the walk is still paid once. |
| R1-F1.12 | `tracking` (JSON and the Remotes line) is the selected branch's. Today the launch branch's counts are shown, or none from a detached launch checkout | fixed | The R1-F1.11 library test; `status_report::tests::a_detached_launch_checkout_does_not_hide_the_selected_tracking` |
| R1-F1.13 | `status.is_behind` after `--refresh-remotes` is present and is the selected branch's. Today it is missing after any selection | fixed | `status_report::tests::a_refreshed_selection_reports_its_own_remote_state` (local bare remote). The field stays absent when the branch has no tracking counts, as without a selection |
| R1-F1.14 | `recent[].remotes` after `--refresh-remotes` is present for the selected history | fixed | Same test as R1-F1.13 |
| R1-F1.15 | `remotes`, `org`, `repo`, and `config` follow the selected worktree's own configuration (`extensions.worktreeConfig`), as commit links already do | fixed | `status_report::tests::worktree_config_supplies_the_selected_worktrees_urls_over_shared_refs`, extended to remote URL, `org`/`repo`, and email |
| R1-F1.16 | A selected detached worktree reads `detached HEAD` with a null `current_branch`. Today its registration name is reported as a branch | fixed | `status_report::tests::a_selected_detached_worktree_has_no_current_branch`; `git_status_worktrees::a_selected_detached_worktree_is_not_given_a_branch`; `git_status_rendering` `a_selected_detached_worktree_has_its_own_title` |
| R1-F1.17 | A worktree that disappears between listing and selection does not leave the launch checkout's history and status under its path | fixed | `status_report::tests::a_worktree_that_vanished_after_the_listing_is_an_error`. **Decision:** fail as `Worktree not found: … (its checkout at … is gone)` instead of reporting an empty checkout |
| R1-F1.18 | `in_worktree`, `base_repo_root`, `current_worktree`, and `is_current` describe the launch checkout. The docs must say so, since `repo_root` moves with the selection | fixed | Rust docs of `GitInfo` and `GitStatusOptions`, and the JSON notes of the status guide. **Decision:** these four stay physical together, as the review asks for the flags; moving only `current_worktree` would contradict `in_worktree: false` |
| R1-F1.19 | Compact text; the no-linked-worktree arm; `--branch`; `-p` with `--worktree`; stale, `main`, and `HEAD` selectors | clean | `compact_text_has_no_worktree_lines`, `the_history_branch_does_not_change_the_warning`, `combined_selectors_apply_in_order_and_link_only_the_final_display`; unknown, `main`, and `HEAD` selectors rerun on the built CLI exit 1 and list the valid names. The no-linked-worktree arm cannot follow a successful selection |
| R1-F1.20 | An unreadable index in the selected worktree reports an empty status | clean | Existing behavior kept by the spec: "Other status and repository errors retain their current handling." No launch facts are shown |
| R1-F1.21 | Aggregate `repo --json`, `repo worktrees`, and the filesystem text report | clean | They never receive a selected report (`commands/repo.rs` is the only production caller); `git_status_worktrees::aggregate_and_worktrees_reports_do_not_carry_predictions` |
| R1-F1.22 | `sniff/docs/cli/repo_git-status.md`, Rust docs, and the `sniff` skill describe the repaired behavior | fixed | New guide section "Reporting on another worktree", Meta and JSON notes; `sniff` skill `architecture.md`; Rust docs |

> **inventory complete:** 23 rows

### Outcome

**Complete**, except that no test ran on native Windows (see below). Elapsed: 1 h 6 min.

- **Parent findings:** 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- **Open IDs:** none.

A cross-OS check applied because the change touches terminal output, a
file-system check, and text containing paths. Only Sniff's own command calls
the changed library function, so no dependent package was run.

| Check | Result |
| --- | --- |
| Linux: `just test` in `sniff` | 4242 passed, 0 failed, 0 slow |
| Linux: `just lint`; `cargo clippy -p sniff -p sniff-detection-cli --all-targets -- -D warnings` | clean |
| Linux: `just test-l2 level2_git_status_styling::` | 1 passed in tmux |
| `just check-tier-coverage sniff` | 0 stranded |
| macOS: `just cross-check` | `sniff` 3205 passed; `sniff-detection-cli` 1059 passed |
| WSL2: `just cross-check` | `sniff` 3182 passed; `sniff-detection-cli` 1060 passed |
| Windows: `just cross-check` | **Not run.** Both packages compiled and listed their tests (3085 and 1051), then the storage preflight refused: 49.0–49.9 GiB free, 50 required. Four attempts; the guard was not overridden. |

The first macOS and WSL2 runs failed three of the new library tests: the
fixture took its first branch's name from the host's `init.defaultBranch`. It
now names `main` itself. The `sniff-detection-cli` runs there preceded that
test-only edit to `sniff`.

**Slow tests:** none remain. The last full macOS run had 12 at 5.1–15.4 s, all
in fixture, parity, and parser tests this repair does not touch. The previous
full run had none, and the same 12 took 0.1–1.7 s when run apart from the
suite, so the cause was load on that host. No test was changed for it.
