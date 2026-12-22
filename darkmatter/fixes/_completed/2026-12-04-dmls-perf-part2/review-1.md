---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Recursive schema searches do not consistently invalidate when a closer candidate appears
      result: fixed
    - id: R1-F2
      priority: high
      description: Published caller skills lose their links to neighboring skill files
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-10T22:28:17-08:00"
spec: 2026-12-04-dmls-perf-part2/spec.md
implemented: true
implemented-by: claude/opus
repaired-on: "2026-12-10T22:37:58-08:00"
description: "A **fix** review of `2026-12-04-dmls-perf-part2/spec.md`"
fix: 2026-12-04-dmls-perf-part2/review-1.md
next: 2026-12-04-dmls-perf-part2/review-2.md
---

# Review 1: DMLS performance, part 2

The fix is **not production ready**. Two findings remain: some recursive schema searches retain an obsolete selection, and published caller skills cannot follow their neighboring-file links outside this repository. Neither repair requires an author decision.

The core performance changes have useful, direct evidence. The focused Linux run passed 133 tests, including the four work-counter requirements, without a test reaching 5 seconds. Additional review probes reproduced the schema-selection failures described below. This is the first review; there are no previous findings to disposition.

## Findings

### R1-F1 — Recursive schema searches do not consistently invalidate when a closer candidate appears

**Authority: spec.** “Refresh the open documents a change can affect” explicitly includes schema owners that “searched for a candidate there,” including “directory changes that affect a recorded search.” “Rebuild a repository context only when a discovery input changes” requires invalidating schema selection on “the appearance of a nearer candidate.” Requirements 2 and 6 require those changes to reach diagnostics and the corresponding reference facts.

**Class:** incomplete search-dependency tracking lets a cached schema selection survive a reported change that should replace it.

A developer can create a nearer `types.yaml` while working on schemas. A trigger payload or YAML kind that imports `box@%types.yaml` continues using the farther library even after DMLS receives the new file's notification. Direct Markdown and YAML schema readers handle that file notification correctly, but retain the old selection when the reported path is the containing directory. A standalone schema's Go to Definition can likewise keep pointing at the old library.

The narrowed invalidation code has two omissions:

- Darkmatter's DMLS [trigger registry dependency check](darkmatter/dmls/src/overlay/registry.rs:1182) checks file dependencies, direct probes, schema roots, and immediate dependency folders. It does not retain and consult recursive search roots. The new `search_roots` observation added to SimplifiedSchema therefore does not reach this registry's invalidation decision.
- DMLS's [recursive-search change classifier](darkmatter/dmls/src/overlay/mod.rs:554), used by Markdown schema caches, observed reads, standalone resolution, and [YAML contracts](darkmatter/dmls/src/overlay/yaml_contract.rs:515), requires the changed path to have a schema extension or a previously read filename. A directory such as `lib/` satisfies neither test. Refreshing an owner without invalidating its inner preparation does not repair the selection.

#### Reproduction and bounded sweep

The review temporarily extended `generation_reads.rs`, using its existing `LspWorkspace`, `watching_session`, `open_text`, `open_yaml`, `changed`, `hover`, and `definition_paths` helpers. No production code was changed. The probes were compiled by the existing `l1` target and run through `just test-slice`; they were removed after verification.

For each new probe:

1. Place the existing `BOX_TYPES` fixture at `lib/deep/types.yaml`. It declares `box.width` as a number. For trigger and kind registries, place that tree under `schemas/` instead.
2. Open a document whose schema imports `box@%types.yaml`. For the registry cases, put that import in `schemas/box.trigger.yaml` or the existing `kind: yaml-schema` fixture. For a referenced YAML contract, put it in `service.schema.yaml` and use `$schema: ./service.schema.yaml`.
3. Check the control: `width: 1` has no diagnostics and hover reports `number`. For the standalone schema, verify that Go to Definition opens the farther library.
4. Write the existing `BOX_SAVED` fixture at `lib/types.yaml`; it changes the width to Boolean. Report either that file or `lib/` through `workspace/didChangeWatchedFiles`, then call `flush_server`.
5. Check the same public editor result. Data documents should now reject `width: 1` and describe a Boolean. Standalone navigation should open the nearer library.

The directory case exercises the spec's explicit directory-report requirement. Both directory and file reports use the existing helper's `CHANGED` notification; the newly written file is real, rather than an injected resolver result.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Trigger payload registry → Markdown diagnostics and hover | Nearer library file reported | No replacement diagnostics; hover remains `number` | Reprepare the registry, report the type mismatch, show `boolean` |
| R1-F1.2 | YAML kind registry → whole-YAML diagnostics and hover | Nearer library file reported | No replacement diagnostics; hover remains `number` | Reprepare the kind, report the type mismatch, show `boolean` |
| R1-F1.3 | Markdown inline schema → diagnostics and hover | Nearer library file reported | **Clean:** hover changes to `boolean` | Use the nearer library |
| R1-F1.4 | YAML inline root schema → diagnostics and hover | Nearer library file reported | **Clean:** hover changes to `boolean` | Use the nearer library |
| R1-F1.5 | YAML referenced schema → diagnostics and hover | Nearer imported library file reported | **Clean:** hover changes to `boolean` | Use the nearer library |
| R1-F1.6 | Standalone schema → named-type navigation | Nearer library file reported | **Clean:** definition moves to `lib/types.yaml` | Use the nearer library |
| R1-F1.7 | Markdown inline schema → diagnostics and hover | Containing directory reported | No replacement diagnostics; hover remains `number` | Invalidate the search and use the nearer library |
| R1-F1.8 | YAML inline root schema → diagnostics and hover | Containing directory reported | No replacement diagnostics; hover remains `number` | Invalidate the search and use the nearer library |
| R1-F1.9 | YAML referenced schema → diagnostics and hover | Containing directory reported | No replacement diagnostics; hover remains `number` | Invalidate the search and use the nearer library |
| R1-F1.10 | Standalone schema → named-type navigation | Containing directory reported | Definition remains `lib/deep/types.yaml` | Definition moves to `lib/types.yaml` |
| R1-F1.11 | Trigger payload registry → Markdown diagnostics and hover | Containing directory reported | Publishes an empty list; hover remains `number` | Reprepare the payload and reject the numeric width |
| R1-F1.12 | YAML kind registry → whole-YAML diagnostics and hover | Containing directory reported | **Clean:** hover changes to `boolean` | Use the nearer library |
| R1-F1.13 | Markdown root `$schema` → validation, preview, definition, links | Nearer schema file reported | **Clean:** existing closer-match test moves all four together | Move all projections together without a context rebuild |
| R1-F1.14 | YAML root `$schema` → validation, preview, definition | Nearer schema file reported | **Clean:** existing closer-match test moves all three together | Move all projections together without a context rebuild |
| R1-F1.15 | Markdown root `$schema` → validation and reference facts | Selected schema deleted | **Clean:** existing deletion test restores the farther selection | Restore the farther selection without a context rebuild |
| R1-F1.16 | YAML root `$schema` → validation and reference facts | Selected schema deleted | **Clean:** existing deletion test restores the farther selection | Restore the farther selection without a context rebuild |

The twelve new probes produced five passes and seven failures, all below 0.3 seconds. The four existing controls in the final rows passed in the 133-test run. The sweep follows the selected schema into validation, hover, and navigation; it does not infer correctness merely because two internal caches agree.

**Recommended repair:** carry the existing recursive-search observations into trigger registry dependencies and their invalidation checks. Make reported directory changes overlapping a recorded search invalidate the same preparations as a candidate-file change. Keep the existing context generation stable and reuse the shared observations rather than adding a second search mechanism. Apply the rule to changes observed while preparation is in flight as well as installed entries. Check watch planning for those search locations so an external search scope can actually report a new candidate. Keep focused public-result regressions for the failing rows and retain the clean controls. This is bounded dependency bookkeeping; broad context invalidation would give back the performance improvement.

### R1-F2 — Published caller skills lose their links to neighboring skill files

**Authority: defect**, in the shared publication command read during this review, and **spec requirement 8**, which requires publishing the updated DMLS caller skill. A normal consumer loads an installed skill outside this monorepo. Its entry page directs that consumer to `features.md`, `configuration.md`, or `schemas.md`, but publication rewrites those destinations into repository paths that do not exist beside the installed skill.

**Class:** publication preserves the source repository's link coordinates instead of the installed artifact's coordinates.

The shared [caller-skill publisher](just/skills.just:49) runs ordinary composition and copies the result to another directory. For example:

```markdown
Source:    [features.md](features.md)
Published: [features.md](darkmatter/docs/use-skills/use-dmls/features.md)
Required:  [features.md](./features.md)
```

The implementation log already identifies this defect under “Found, not changed.” Its age does not remove it from this review's repair inventory.

#### Reproduction and bounded sweep

Ran `just publish-skills /home/build/wt/rusty-biscuit/feat-fix-sequence/target/review-dmls-skills` from `darkmatter/`; publication succeeded. Copied the resulting skill folders into a temporary directory outside the checkout, preserving every file, then ran the built `md validate refs <skill>/SKILL.md --output json` there. DMLS's entry page returned status 1 with **10 missing targets out of 10 links**. The sibling Darkmatter entry page returned status 1 with **6 missing targets out of 6 links**. Checking the generated files while they remained under the checkout returned success, because repository lookup concealed the broken relocation. The source DMLS entry page was also a successful control.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Published `use-dmls/SKILL.md` | Entry page installed outside the checkout | All 10 neighboring-file links are missing | All 10 reach the files installed beside it |
| R1-F2.2 | Published `use-dmls/features.md` and `schemas.md` | Same publication of neighboring-file links | Three and one destinations, respectively, acquire the same repository prefix | Preserve destinations relative to the installed skill |
| R1-F2.3 | Published `use-darkmatter/SKILL.md` | Same publisher; entry page installed outside the checkout | All 6 neighboring-file links are missing | All 6 reach the files installed beside it |
| R1-F2.4 | Published `use-darkmatter/authoring.md` | Same publication of a neighboring-file link | Its `cli.md#shell-commands` link acquires the repository prefix | Preserve the neighboring file and fragment |
| R1-F2.5 | Other files emitted by this invocation | `use-dmls/configuration.md`, `install.md`; `use-darkmatter/cli.md`, `library.md` | **Clean for this class:** no links to neighboring skill files to relocate | No change needed for neighboring-file links |

The content rows were checked in the freshly published output for the exact destination transformation demonstrated by the two entry-page CLI reproductions. Links shown inside code examples are excluded from this finding, as are deliberate references to canonical repository documentation.

**Recommended repair:** make caller-skill publication preserve or rebase links whose targets belong to the published skill tree, retaining fragments. Limit the change to publication; ordinary document composition should retain its existing link behavior. Add one relocation test of the published output from outside the checkout, including a fragment and the second skill using the shared command, then republish. This needs a small publication correction, not a general new link syntax or protection layer.

## Requirement verification

All eight requirements concern server computation, editor protocol messages, or publication artifacts. Level 1 is the appropriate boundary; none asserts terminal rendering or OS keyboard behavior that would require Level 2 or Level 3.

| Requirement | Strongest reviewed evidence | Result |
| --- | --- | --- |
| 1. Refresh the edited document and affected owners | L1 `affected_refresh` sessions and the one-edit work-counter test | Pass for covered graph, buffer, and sequence cases |
| 2. Preserve dependency updates and clears | L1 heading, wiki, transclusion, schema, slot, kind, trigger, sequence, close tests; review probes | **R1-F1:** recursive search invalidation remains incomplete |
| 3. Coalescing, request ordering, 500 ms bound | L1 staged inbox, manual-clock, barrier, parked-request tests | Pass |
| 4. Cancellation before prerequisites; shutdown and exit | L1 admitted-inbox cancellation and real stdio subprocess tests | Pass |
| 5. Reuse only current analysis | L1 `analysis_reuse`, installed-before-notification gate, graph-sensitive request, reopened instance, request counters | Pass |
| 6. Stable contexts and independent schema reselection | L1 repository-context, real Go/pnpm membership, closer-match/deleted-winner tests; review probes | Context tests pass; **R1-F1** affects schema reselection |
| 7. Validation before host presentation; presentation-only updates | L1 held presentation, fallback and projected views, unchanged reload, priority/startup tests, obsolete-version unit check | Pass for the implemented paths |
| 8. Retire debounce, maintain docs, publish caller skill | L1 retired-setting matrix; source documentation review; fresh publication and relocation check | Setting tests pass; **R1-F2** affects the published skill |

The four required work amounts passed through the normal session fixture: one edit builds and publishes only its document; five following requests add no overlay or provider-diagnostics work; twenty staged changes refresh at most twice and publish the final version; an unrelated watched Markdown change adds no context, overlay, or publication work.

Test modules are declared in the consolidated L1 target, their ordinary names select L1, and the focused canonical recipe built and executed them. No test was counted merely because its source file exists.

### Input robustness

The changed configuration reader removes a setting rather than introducing a new load-bearing field. Its defined exception is to ignore the retired diagnostics section, including null and wrong-shaped values. The public `ConfigState` tests cover absent, empty, scalar, array, object, null where the format allows it, valid adjacent settings, invalid adjacent settings, duplicate TOML keys, and trailing garbage. All four tests passed. The remaining changed readers classify paths or observe schema searches; they do not introduce another configuration deserializer. The configuration matrix does not apply to the Markdown grammar, schema presentation, or skill-output renderer.

## Implementation decisions (informational)

Two sub-agents independently read the implementation record and spec, in parallel, before the code comparison. The twelve frontmatter decisions are settled choices, not pending approvals. The following also covers choices recorded in the phase narrative. I recommend retaining these choices except for the two deferrals covered by findings. None passes the test for interrupting the author.

| Decision | Review judgment |
| --- | --- |
| Preserve an error exit when the editor disconnects after `shutdown` without `exit` | Keep: preserves existing behavior, as the spec requires, despite the plan's inaccurate expectation |
| Use a 32-message pump channel and 32-message admitted queue | Keep: bounded internal sizing, cheap to change |
| Handle one input, one ready worker result, and due timers per loop turn | Keep: prevents starvation while preserving ordered state updates |
| Use the existing shutdown helper and its timeout | Keep: no new public shutdown contract |
| Consume admitted cancellations through the existing ledger, including duplicates | Keep: preserves one answer and request-ID reuse |
| Add an observer event proving dispatch reached an inbox hold | Keep: admission alone was not a sufficient test boundary |
| Add explicit barriers before three existing tests release worker gates; migrate other timing-dependent waits | Keep: establishes the intended order without weakening assertions |
| Publish startup file-list diagnostics before ending progress, even with input queued | Keep: preserves the previous progress-completion promise at a bounded startup boundary |
| Publish close diagnostics immediately | Keep: cancels the closed instance and clears its markers |
| Add panic boundaries around deferred indexing and refresh | Keep: moving work outside notification handlers should preserve their containment |
| Count and log deferred batches separately, including slow batches | Keep: deferred work remains visible |
| Include close-buffer indexing in `index_ms` | Keep: attributes indexing where it actually occurs |
| Compare current graph facts with the facts retained from the last diagnostics run | Keep: equivalent relevant history with less repeated work than per-mutation before/after snapshots |
| Remove two waits for unaffected publications and change seven assertions expecting redundant work | Keep: those publications/rebuilds contradict the performance goal; retained behavior assertions still run |
| Conservatively invalidate path-only schema reads and reported probes without content/presence comparison | Keep: avoids hiding changes that race with recording; bounded extra refresh is acceptable |
| Add recursive-search-folder reporting to Biscuit File and SimplifiedSchema | Keep: necessary evidence for independent reselection; complete its consumers under R1-F1 |
| Re-resolve links when an unlisted target appears or disappears | Keep: preserves image/data-link behavior exposed by narrowing |
| Read the slot stamp after overlay construction, with other installed stamps read before it | Keep: construction itself demands slot work, while workers can install the other inputs independently |
| Use a weak graph reference for memo identity | Keep: prevents address reuse without retaining replaced graph contents |
| Include repository-context generation in analysis freshness | Keep: additional direct evidence of changed resolution inputs |
| Carry request-produced validation timings to the publication that reuses them | Keep: avoids hiding or double-counting analysis work |
| Retain presentation input texts and rebuild each document's presentation at its next request on the router thread | Keep: preserves the exact schema bytes and avoids another per-document worker protocol |
| Store awaited host versions per cache instead of copying a global presentation revision into each one | Keep: unrelated hosts need not wake those caches |
| Move the presentation projection to the document overlay while retaining its analysis | Keep: reused diagnostic explanations retain the occurrences that produced them |
| Do not advance the general analysis epoch for presentation-only results | Keep: the spec explicitly requires presentation installation to avoid diagnostics work |
| Omit presentation bookkeeping for frontmatter-less documents and test unchanged views | Keep: admitted host triggers cannot select an empty frontmatter mapping |
| Test supersession with a held session and a version-rejection unit test | Keep: one worker cannot run a replacement load while held in the older job; the two checks cover the real boundaries |
| Queue presentation jobs only after both startup phases finish | Keep: prevents optional work from delaying startup prerequisites |
| Skip presentation through a test-only switch in diagnostics/error/label tests | Keep: those tests do not inspect presentation; presentation tests retain it |
| Refresh all open documents for file appearance/disappearance when existence-read ownership is unknown | Accept the conservative fallback the spec permits when recorded facts cannot narrow the change; do not extend it to unrelated content updates |
| Skip unchanged downstream consumers where there is no dependent or exported signature change | Keep: normal verification-scope choice |
| Defer intermediate cross-OS runs to the final phase and run Windows/WSL2 sequentially | Keep: final evidence is recorded; cross-OS proof is left to CI for readiness purposes |

The following omissions and deferrals were also reviewed:

- **Recursive trigger-search invalidation:** not accepted as finished behavior; repaired through R1-F1. The record's “Known limit” is broader in practice than missing watcher delivery: the file can be reported and still fail to invalidate.
- **Published skill links:** not accepted as a follow-up outside this cycle; repaired through R1-F2, with the same shared publisher exercised for both skills.
- **Whole-YAML presentation when its second preparation fails:** no direct session test was added. The reviewed `YamlContracts::present` retains the existing projection when preparation returns `None`, then settles the awaited entry. This omission does not establish a realistic wrong result requiring another finding.
- **A separate busy-inbox host-reload-timer test:** omitted because reloads also start before every message. The router still services due timers between input messages; a separate timer-only assertion would not distinguish the behavior being protected.
- **Separate pending-publication assertions on bare `exit` and disconnect:** omitted; those paths leave the loop without its flush, and stdio tests exercise termination. Shutdown's suppression has a direct assertion. No new finding.
- **A dedicated listed-pnpm disk-facts test:** omitted; the reviewed watcher handler routes non-Git discovery inputs through the disk-facts update as well as context invalidation. Membership and context changes have public session tests.
- **Early watched-creation isolation and intermediate whole-suite repetitions:** some phase-local proof was postponed or replaced by focused runs after test-only fixes. Final phase suites are recorded, and the current focused review run supplies direct evidence; this is not outstanding implementation work.
- **Wall-clock performance reruns:** not performed; the spec explicitly makes work counters the acceptance mechanism and treats latency figures as investigatory estimates.
- **Further Windows/WSL2 slow-test optimization and individual rig measurements:** stopped after the two recorded attempts. These are reported below, not readiness findings.

No verified false factual statement required an in-place correction to the implementation record. Its acknowledged limitations are assessed above rather than silently accepted as scope changes. The spec was not edited.

## Verification record

- Ran the canonical Darkmatter `just test-slice` over `affected_refresh`, `analysis_reuse`, `coalescing`, `inbox`, `host_presentations`, `work_amount`, `retired_debounce_setting`, `repository_contexts`, `generation_reads`, and `stdio_subprocess`: **133 passed**, 2.297 seconds of test execution; slowest 2.289 seconds.
- Ran twelve temporary schema-selection probes through two more canonical slices: **five passed, seven reproduced R1-F1**. Every probe completed below 0.3 seconds; no production code or permanent tests were changed.
- Fresh caller-skill publication succeeded. Public CLI checks of the relocated entry pages reproduced R1-F2. Source and in-checkout output controls passed, demonstrating why a check made only in the checkout misses it.
- `git diff --check` passed. The temporary probe additions were removed, leaving `generation_reads.rs` unchanged from the implementation under review.
- Did not repeat the area's 20,000-test suite, lint, real-terminal tests, or other operating systems. The implementation record reports those final gates; this review independently exercised the relevant L1 contracts and concrete failures. No terminal or browser focus was requested.

### Reported slow tests

The implementation's final phase reports no slow tests on Linux or macOS, and 63 on WSL2 plus 40 on native Windows after two attempts. Earlier phases' WSL2-only observations are superseded by that final inventory. Attempt 1 skipped host presentation in diagnostics/error-code tests; attempt 2 extended that isolation to diagnostics and completion-label tests in `claudine_schema_discovery`. A representative Linux test went from about 1.8 to 1.0 seconds alone. Individual Windows/WSL2 measurements were not taken; the figures below are package-run measurements as reported, not measurements independently repeated in this review. The current Linux review slice had no slow test. These recorded attempts close the review's slow-test readiness condition even where a test remains slow.

| Test | WSL2 (s) | Windows (s) |
| --- | --- | --- |
| `affected_refresh::a_sequence_finding_is_cleared_from_its_source_by_the_owners_close` | 7.0 → 6.4 | 9.5 → 7.1 |
| `affected_refresh::a_sequence_finding_is_cleared_from_its_source_by_the_owners_edit` | 9.6 → 5.8 | under 5 |
| `claudine_editor_parity::claudine_depth4_acting_stacks_run_no_actions_under_editor_requests` | 8.6 → 9.2 | 5.3 → 7.5 |
| `claudine_editor_parity::claudine_generated_verb_calls_run_no_actions_under_editor_requests` | 8.3 → 9.9 | 9.1 → 7.4 |
| `claudine_editor_parity::claudine_nonnullable_null_runs_no_actions_under_editor_requests` | 10.8 → 9.7 | 5.3 → 6.3 |
| `claudine_editor_parity::claudine_variadic_calls_run_no_actions_under_editor_requests` | 10.9 → 7.3 | 7.7 → 5.8 |
| `claudine_editor_parity::depth4_initialize_branches_offer_generated_verbs_but_not_shell` | 8.3 → 5.8 | under 5 |
| `claudine_editor_parity::depth4_start_else_branch_hovers_generated_verbs_and_parameters` | 6.4 → 5.5 | 5.0 → 6.8 |
| `claudine_editor_parity::depth4_start_then_branch_hovers_generated_verbs_and_parameters` | 8.3 → 6.3 | 5.3 → 6.2 |
| `claudine_editor_parity::the_cli_rejected_handwritten_action_malformed_template_is_rejected_at_each_template` | 7.9 → 5.0 | under 5 |
| `claudine_editor_parity::the_registered_loop_hovers_inline_and_completes_its_keys` | 8.5 → 10.5 | 5.1 → 5.8 |
| `claudine_schema_discovery::a_non_boolean_yolo_is_reported_at_yolo` | 10.2 → 5.0 | under 5 |
| `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations` | 10.7 → 8.5 | 7.0 → 7.8 |
| `claudine_schema_discovery::an_authored_redeclaration_wins_over_the_trigger_per_property` | 9.7 → 8.1 | 6.7 → 5.7 |
| `claudine_schema_discovery::markdown_states_completes_declared_template_and_observed_state_fields` | 8.0 → 6.1 | 7.4 → 6.4 |
| `claudine_schema_discovery::markdown_states_map_observation` | 8.4 → 7.3 | 6.7 → 6.4 |
| `claudine_schema_discovery::markdown_states_name_observation` | 7.0 → 7.4 | 4.8 → 5.3 |
| `claudine_schema_discovery::markdown_states_observes_a_list_and_retires_stale_findings_after_an_unsaved_change` | 10.1 → 7.6 | 5.0 → 5.3 |
| `claudine_schema_discovery::markdown_states_observes_all_authored_actions_without_evaluating_templates` | 6.8 → 7.9 | 4.7 → 5.4 |
| `claudine_schema_discovery::markdown_states_offset_observation` | 7.1 → 9.1 | under 5 |
| `claudine_schema_discovery::markdown_states_template_computed_name_observation` | 6.6 → 6.8 | 4.0 → 5.9 |
| `claudine_schema_discovery::markdown_states_template_empty_suffix_is_unavailable` | 8.7 → 5.2 | under 5 |
| `claudine_schema_discovery::markdown_states_template_expression_marker_missing_action` | 9.2 → 5.0 | under 5 |
| `claudine_schema_discovery::markdown_states_template_expression_marker_observation` | 7.9 → 9.4 | 6.9 → 6.9 |
| `claudine_schema_discovery::markdown_states_template_observation` | 7.7 → 8.4 | under 5 |
| `claudine_schema_discovery::markdown_states_template_shell_marker_observation` | 8.4 → 8.8 | 6.6 → 5.5 |
| `claudine_schema_discovery::markdown_states_whole_list_observation` | 7.1 → 6.8 | 6.5 → 5.7 |
| `claudine_schema_discovery::md_and_claudine_type_their_own_event_names` | 11.0 → 5.0 | under 5 |
| `claudine_schema_discovery::removed_sequence_keys_are_reported_at_their_paths` | 11.4 → 5.1 | under 5 |
| `claudine_schema_discovery::renamed_events_hover_with_the_claudine_name` | 7.4 → 7.2 | 7.4 → 6.4 |
| `claudine_schema_discovery::sequence_documents_use_the_state_trigger_or_the_yaml_kind` | 7.3 → 5.7 | under 5 |
| `claudine_schema_discovery::the_effective_schema_in_the_repository_is_the_registered_bundle` | 7.0 → 7.2 | under 5 |
| `claudine_schema_discovery::trigger_payload_keys_complete_without_a_schema` | 7.4 → 5.3 | under 5 |
| `claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema` | 6.5 → 8.8 | under 5 |
| `claudine_schema_discovery::yolo_hovers_as_a_provider_request_separate_from_shell_approval` | 9.3 → 10.0 | 7.3 → 6.9 |
| `claudine_schema_key_parity::a_group_schema_cannot_declare_closed_group_keys` | 8.0 → 6.6 | under 5 |
| `claudine_schema_key_parity::a_task_containers_schema_does_not_declare_task_file_keys` | 11.7 → 6.1 | 5.5 → 5.8 |
| `claudine_schema_key_parity::referenced_markdown_group_and_yaml_publish_group_and_leg_keys` | 5.8 → 6.7 | under 5 |
| `claudine_schema_key_parity::referenced_markdown_task_and_yaml_use_the_same_closed_role` | 6.2 → 5.6 | under 5 |
| `claudine_schema_key_parity::utf16_crlf_publishes_the_runtime_findings` | 7.7 → 7.4 | under 5 |
| `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown` | 11.7 → 8.9 | 7.0 → 6.2 |
| `claudine_task_guards::task_guards_group` | 6.9 → 11.4 | under 5 |
| `claudine_task_guards::task_guards_inline_sequence` | 7.5 → 7.0 | 5.9 → 8.7 |
| `claudine_task_guards::task_guards_leave_data_when_untyped` | 6.9 → 9.3 | 6.1 → 5.5 |
| `claudine_task_guards::task_guards_local_kind_keeps_registered_globals_out` | 5.6 → 7.3 | 5.5 → 6.0 |
| `claudine_task_guards::task_guards_malformed_yaml_expression_has_one_diagnostic` | 7.0 → 9.1 | under 5 |
| `claudine_task_guards::task_guards_markdown_root_lifecycle` | 9.3 → 6.8 | under 5 |
| `claudine_task_guards::task_guards_nested_lifecycle` | 6.6 → 8.9 | 4.5 → 8.4 |
| `claudine_task_guards::task_guards_root_block` | 11.0 → 7.5 | under 5 |
| `claudine_task_guards::task_guards_root_flow` | 6.4 → 9.8 | 3.9 → 7.5 |
| `claudine_task_guards::task_guards_root_folded` | 10.5 → 8.0 | under 5 |
| `claudine_task_guards::task_guards_root_literal` | 6.2 → 8.5 | under 5 |
| `current_member_diagnostics::default_darkmatter_has_no_pid_member_and_placeholders_stay_clean` | 8.9 → 5.7 | under 5 |
| `current_member_diagnostics::filter_callback` | 8.9 → 5.3 | under 5 |
| `current_member_diagnostics::sequence_task_guard_known` | 10.1 → 5.6 | 8.6 → 5.5 |
| `current_member_diagnostics::sequence_task_guard_unknown` | under 5 | 6.7 → 5.5 |
| `edit_action_editor::claudine_completion_offers_edit_in_initialize_and_start_and_hover_describes_it` | 6.9 → 8.7 | 5.8 → 7.8 |
| `edit_action_editor::claudine_malformed_operands_are_diagnosed_where_written_in_both_branches` | 8.2 → 8.5 | 7.8 → 6.9 |
| `edit_action_editor::claudine_motivating_workflow_raises_no_schema_diagnostic` | 6.5 → 6.6 | under 5 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_00` | under 5 | 5.9 → 6.9 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_01` | under 5 | 6.6 → 6.2 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_02` | under 5 | 7.4 → 6.2 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_03` | under 5 | 6.2 → 6.2 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_04` | under 5 | 7.9 → 6.0 |
| `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 9.4 → 8.8 | 6.2 → 7.6 |
| `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` | 9.8 → 8.1 | 6.1 → 6.4 |
| `registered_error_codes::cold_sessions::a_typed_failure_handler_prepares_no_event_template` | 8.5 → 6.8 | 5.5 → 5.3 |
| `registered_error_codes::recovery_codes::the_outer_detail_and_the_cause_detail_narrow_independently` | 10.7 → 6.8 | under 5 |
| `user_event_occurrences::native_expression_value_keeps_passive_facts` | 5.9 → 5.1 | under 5 |

## Repair

> **started at:** 2026-12-10T22:37:58-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Recursive schema searches do not consistently invalidate when a closer candidate appears. **Class:** something selected by a recursive (`%`) search stays in use after a reported change (a nearer file, a removed file, or a folder) that could change what the search selects | fixed | All 37 child rows are closed. Full L1 and lint pass; see the outcome |
| R1-F1.1 | Trigger payload registry → Markdown diagnostics and hover; nearer file reported | fixed | `generation_reads` `trigger::a_reported_nearer_file`, seen failing first |
| R1-F1.2 | YAML kind registry → diagnostics and hover; nearer file reported | fixed | `generation_reads` `kind::a_reported_nearer_file`, seen failing first |
| R1-F1.3 | Markdown inline schema; nearer file reported (reviewed clean) | clean | `generation_reads` `markdown_inline::a_reported_nearer_file` passed before the repair; kept |
| R1-F1.4 | YAML inline root schema; nearer file reported (reviewed clean) | clean | `generation_reads` `yaml_inline::a_reported_nearer_file`, likewise |
| R1-F1.5 | YAML referenced schema; nearer imported file reported (reviewed clean) | clean | `generation_reads` `yaml_referenced::a_reported_nearer_file`, likewise |
| R1-F1.6 | Standalone schema → named-type navigation; nearer file reported (reviewed clean) | clean | `generation_reads` `standalone::a_reported_nearer_file`, likewise |
| R1-F1.7 | Markdown inline schema; containing folder reported | fixed | `generation_reads` `markdown_inline::a_reported_folder` and `…_far_below_the_search`, seen failing first |
| R1-F1.8 | YAML inline root schema; containing folder reported | fixed | The same two tests in `yaml_inline`, seen failing first |
| R1-F1.9 | YAML referenced schema; containing folder reported | fixed | The same two tests in `yaml_referenced`, seen failing first |
| R1-F1.10 | Standalone schema → navigation; containing folder reported | fixed | The same two tests in `standalone`, seen failing first |
| R1-F1.11 | Trigger payload registry → Markdown diagnostics and hover; containing folder reported | fixed | The same two tests in `trigger`, seen failing first. The payload memo of R1-F1.20 was the reason the rescanned registry still served the old payload |
| R1-F1.12 | YAML kind registry; containing folder reported (reviewed clean) | fixed | Clean only by accident: the reported folder sat directly below a folder the registry already tracked. `kind::a_reported_folder_far_below_the_search` failed first |
| R1-F1.13 | Markdown root `$schema`; nearer file reported (reviewed clean) | clean | Existing closer-match test passes, including its context-build count |
| R1-F1.14 | YAML root `$schema`; nearer file reported (reviewed clean) | clean | Existing YAML closer-match test passes |
| R1-F1.15 | Markdown root `$schema`; selected file deleted (reviewed clean) | clean | Existing deletion test passes |
| R1-F1.16 | YAML root `$schema`; selected file deleted (reviewed clean) | clean | Existing YAML deletion test passes |
| R1-F1.17 | Every cache: the folder holding the selected file is deleted, or a folder above a search folder is reported → the search runs again | fixed | `generation_reads` `*::a_deleted_folder` and `*::a_reported_folder_above_the_search`; most failed first |
| R1-F1.18 | YAML contract job in flight when a folder is reported → its result is replaced | fixed | `overlay::yaml_contract` `a_report_that_moves_a_search_during_a_preparation_leaves_its_result_stale`, seen failing first |
| R1-F1.19 | Registry preparation in flight when a nearer file or its folder is reported → its result is replaced | fixed | The test of the same name in `overlay::registry`, seen failing first |
| R1-F1.20 | Process-wide trigger payload memo (`simplified-schema` `file_payload_memo`) → does not return a payload whose recursive search could now select another file | fixed | A payload that made a recursive search is not kept. Dropping entries on editor reports was rejected: the memo is process-wide and other hosts send none. `generation_reads` `trigger::a_reported_nearer_file` fails with only this change removed |
| R1-F1.21 | Named types, `$schema` facts, and reference suggestions selected outside the observed scope in `overlay/mod.rs` → their search folders are recorded | fixed | `generation_reads` `a_reported_nearer_file_moves_a_reference_of_a_schema_that_does_not_assemble`, seen failing first |
| R1-F1.22 | Watch planning → search folders of registries, contracts, Markdown, and standalone schemas are watched, including ones outside the workspace | fixed | Search folders are watched at any depth for YAML and JSON; a filesystem root is not watched. `workspace::watch` `searched_folders_are_watched_at_any_depth` and `generation_reads` `a_searched_folder_is_watched_at_any_depth`. Added with the behavior, not seen failing |
| R1-F1.23 | `%../x.yaml` → the recorded search folder is the folder actually walked | fixed | `biscuit-file` `detailed_resolution::search_roots_are_the_folders_the_search_walks`; not seen failing |
| R1-F1.24 | A watched batch that also holds Git metadata → the other paths still invalidate the schema caches | fixed | `generation_reads` `reported_with_git_metadata::markdown_inline`, seen failing first; YAML and standalone are controls |
| R1-F1.25 | Server rescan, fallback save, and other path-less invalidations → Markdown and standalone selections made by a search are prepared again | fixed | `generation_reads` `saved_without_watches` and `saved_without_folder_watches`, Markdown case seen failing first |
| R1-F1.26 | Slot and observed-property jobs, installed and in flight → a search folder is one of their inputs | fixed | `schema_slots_editor::a_reported_nearer_file_…` and `a_reported_folder_moves_a_templates_recursive_import`, and `slot_jobs` `a_report_that_moves_a_search_marks_the_entry_stale`, seen failing first. Observed properties share the collection and check; no test of that half alone |
| R1-F1.27 | Process-wide resolved-template (slot) cache → does not return a result whose recursive search could now select another file | fixed | Such a resolution serves only the session that made it. The two `schema_slots_editor` tests fail with only this change removed |
| R1-F1.28 | A recursive search that fails (containment or walk error) → the folders are still recorded so recovery is noticed | fixed | `detailed_resolution::a_refused_search_reports_its_roots` (Unix); not seen failing |
| R1-F1.29 | A search folder that does not exist yet, or is reached through a link → compared in the same spelling as reported paths | fixed | `overlay::tests::a_searched_folder_is_recorded_as_its_files_are_reported` (Unix), seen failing first |
| R1-F1.30 | A saved `.json` candidate in a client without reliable watches → the search runs again | fixed | `generation_reads` `a_saved_nearer_json_schema_is_selected`, seen failing first |
| R1-F1.31 | Host registration named by a recursive manifest reference → its selection reloads when a nearer manifest appears | fixed | `overlay::hosts` `a_searched_manifest_is_watched_below_the_searched_folder`, seen failing first |
| R1-F1.32 | A reported schema-root folder holding a new trigger or kind file → the cached listing is dropped | fixed | `overlay::registry` `a_reported_root_folder_is_listed_and_read_again`, seen failing first |
| R1-F1.33 | A trigger or kind registry whose preparation failed → keeps the folders it searched, as it keeps its probed candidates | fixed | `overlay::registry` `a_failed_preparation_keeps_the_searched_folders`, seen failing first |
| R1-F1.34 | Markdown links and `::file` using `%`; folder reported as changed → re-resolved | fixed | `generation_reads` `a_reported_folder_clears_a_missing_link_target` and `…_inclusion_target`, seen failing first. A folder reported as changed now refreshes every open document, the fallback the spec permits when nothing narrower is recorded |
| R1-F1.35 | Unsaved new buffer below a search folder | clean | A recursive search reads only the disk; `generation_reads` `an_unsaved_nearer_buffer_is_not_selected` |
| R1-F1.36 | Owner refresh and the per-document analysis memo | clean | Both follow the caches repaired above and advance on every watched notification; `affected_refresh` and `analysis_reuse` pass |
| R1-F1.37 | Registered-host bundle members and repository contexts | clean | Bundle members refuse recursive references and contexts hold no search; `repository_contexts` passes |
| R1-F2 | Published caller skills lose their links to neighboring skill files. **Class:** publication leaves a link in the source repository's coordinates although its target is installed with the skill. The sweep published every area's skills and listed every local link: 43 in-tree links, all broken outside the checkout | fixed | All 43 links resolve outside the checkout. The recipe respells, after composition, only links under the skill's own source folder. New test `darkmatter-cli` `skill_publication`, seen failing first; composition itself is unchanged |
| R1-F2.1 | `use-dmls/SKILL.md`: 10 neighboring-file links reach the installed files | fixed | `md validate refs` outside the checkout: 10 references, all ok |
| R1-F2.2 | `use-dmls/features.md` (3) and `schemas.md` (1) links | fixed | Targets and fragments exist |
| R1-F2.3 | `use-darkmatter/SKILL.md`: 6 links | fixed | `md validate refs` outside the checkout: 6 references, all ok |
| R1-F2.4 | `use-darkmatter/authoring.md`: `cli.md#shell-commands` keeps its file and fragment | fixed | Target and fragment exist |
| R1-F2.5 | Files with no neighboring-file links: `use-dmls/configuration.md`, `install.md`; `use-darkmatter/cli.md`, `library.md` | clean | No neighboring-file links in the published output |
| R1-F2.6 | `use-claudine`, published by the same recipe: `SKILL.md` 8, `cli.md` 4, `composition.md` 4, `sequences.md` 3, `config.md`, `library.md`, `lifecycle.md` 1 each | fixed | All 22 resolve; `SKILL.md`: 8 references, all ok |
| R1-F2.7 | A skill file in a subfolder, and a link arriving from an included passage | fixed | `skill_publication` covers both |
| R1-F2.8 | The corrected Darkmatter skills are republished | fixed | `just publish-skills` from `darkmatter/`, then checked from outside the checkout. During the sweep a subagent, told not to, replaced the installed `use-darkmatter`, `use-dmls`, and `use-claudine` by accident: its scratch justfile lost the destination argument and the recipe fell back to the home folder. `use-claudine` was not meant to be published; it now holds this worktree's text with working links, and its earlier copy cannot be recovered |
| R1-F2.9 | Found late: two links to repository docs (`use-dmls/schemas.md`, `use-darkmatter/authoring.md`) publish with a leading `./` | clean | Not this class: the targets are not installed with the skill. The spelling comes from ordinary composition, which the review says to leave alone: `resolve_absolute` in `link_resolve.rs` fell back to the document's folder for a link with a fragment |

> **inventory complete:** 47 rows

### Outcome

**Complete**, in 1 h 36 min. Findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. None is open.

The cross-OS check applied because the repair changes path handling. Final verification:

| Command | Result |
| --- | --- |
| `just test` in `biscuit-file/`, `simplified-schema/`, `darkmatter/` (Linux) | 1,354, 2,811, and 20,545 passed; none slow |
| `just lint` in the same three areas; `just check-tier-coverage` | pass |
| `just cross-check` of `biscuit-file`, `simplified-schema`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp` on macOS | 24,621 passed; none slow |
| The same five packages on WSL2 | 24,617 passed. The first `darkmatter-lsp` run stopped before any test because the rig's disk was full; it passed after clearing this worktree's own incremental build cache there |
| The same five packages on native Windows | 24,511 passed |

`skill_publication` runs on Linux, macOS, and WSL2 only; nothing proves publication under Git Bash on Windows.

Eighteen tests took 5.1–7.4 s inside a rig's package run and 1.2–2.8 s alone. By the `rust-testing` skill's rule for a loaded run (under 10 s there, under 5 s alone) none is slow, so no attempt was made. `darkmatter-lsp`, which had the slow tests listed above, had none.

| Test | OS | Package run (s) | Alone (s) |
| --- | --- | --- | --- |
| `document_reference_events::quoted_malformed_link` | WSL2 | 5.1 | 1.5 |
| `document_reference_events::missing_transclusion` | WSL2 | 5.2 | 1.7 |
| `schemas_constraints_block_matrix::constraints_block_matrix_yaml_part_2` | Windows | 5.1 | 1.2 |
| `user_event_catalog::every_template_refuses_an_unread_detail_declaration` | Windows | 5.4 | 2.5 |
| `schema_enhancements_matrix::raw_schema::raw_json_schema_keyword_matrix` | Windows | 5.4 | 1.9 |
| `user_event_catalog::embedded_templates_equal_their_sources_and_share_their_detail_entry` | Windows | 5.5 | 2.8 |
| `section_value_origin::a_missing_section_target_cites_its_winning_supplier` | Windows | 5.8 | 2.0 |
| `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | Windows | 6.5 | 1.8 |
| `host_trigger_merge::list_item_types_narrow_inside_each_covering_list` | Windows | 6.7 | 2.1 |
| `schemas_constraints_block_matrix::constraints_block_matrix_json_form_part_1` | Windows | 7.0 | 1.9 |
| `schemas_constraints_block_matrix::constraints_block_matrix_yaml_part_1` | Windows | 7.4 | 1.8 |
| `render_alias_parity::style_setter_parity_second_half` | Windows | 5.1 | 1.6 |
| `reference_bare_schema::nested_checkout_toc_target_compose` | Windows | 5.1 | 2.6 |
| `validate_refs::commands_keep_specific_codes_for_tolerated_failures_conditions_and_references` | Windows | 5.5 | 2.7 |
| `schema_robustness_matrix::union_definition_column` | Windows | 5.6 | 1.6 |
| `schema_robustness_matrix::alphanumeric_options_through_md_schema_validate` | Windows | 5.7 | 1.3 |
| `schema_robustness_matrix::instance_side_matrix` | Windows | 6.1 | 1.3 |
| `schema_robustness_matrix::property_definition_column` | Windows | 6.5 | 2.0 |
