---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-11T00:14:11-08:00"
spec: 2026-12-04-dmls-perf-part2/spec.md
implemented: false
description: "A **fix** review of `2026-12-04-dmls-perf-part2/spec.md`"
fix: 2026-12-04-dmls-perf-part2/review-2.md
previous: 2026-12-04-dmls-perf-part2/review-1.md
---

# Review 2: DMLS performance, part 2

The fix is **production ready** under the specification's acceptance criteria.
Both previous findings are verified fixed, including the additional instances
the repair discovered. There are no new findings or decisions requiring the
author. This review leaves the specification unchanged.

## Previous Finding Verification

Read the previous review and its repair ledger before examining the repair.
There is no earlier review or human ruling in this directory. The ledger's
claims were checked against the implementation, fresh test runs, and freshly
published output; completion flags were not used as evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Recursive schema searches do not consistently invalidate when a closer candidate appears | All 37 child rows, including originally clean controls and siblings added during repair; checked individually below | **verified fixed** | Public LSP sessions now move validation, hover, and navigation to the new selection. Background preparation tests reject obsolete results. Search observations reach watches and invalidation, and process-wide caches cannot return a recursively selected result to a later resolution | Nothing |
| R1-F2 — Published caller skills lose their links to neighboring skill files | All nine child rows, including Claudine and nested/transcluded content; checked below | **verified fixed** | Fresh publication outside the checkout; public reference validation accepts the three entry pages; all 43 installed neighboring-file links reach existing files; the relocation regression passes | Nothing |

The following is the complete required-instance check. Short test names in
the evidence column refer to the named module in Darkmatter's DMLS package,
unless another package is stated. Each result reflects this review's run or
the stated code invariant, rather than the repair's claimed result.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1.1 — Trigger, file report | Markdown diagnostics and hover select nearer library | verified fixed | `generation_reads::trigger::a_reported_nearer_file` passes | Nothing |
| R1-F1.2 — YAML kind, file report | Whole-YAML diagnostics and hover select nearer library | verified fixed | `generation_reads::kind::a_reported_nearer_file` passes | Nothing |
| R1-F1.3 — Markdown inline control | Nearer file changes validation and hover | verified fixed | `generation_reads::markdown_inline::a_reported_nearer_file` passes | Nothing |
| R1-F1.4 — YAML inline control | Nearer file changes validation and hover | verified fixed | `generation_reads::yaml_inline::a_reported_nearer_file` passes | Nothing |
| R1-F1.5 — Referenced YAML control | Nearer imported file changes validation and hover | verified fixed | `generation_reads::yaml_referenced::a_reported_nearer_file` passes | Nothing |
| R1-F1.6 — Standalone control | Named-type definition moves to nearer library | verified fixed | `generation_reads::standalone::a_reported_nearer_file` passes | Nothing |
| R1-F1.7 — Markdown, folder report | Both immediate and deeply nested reported folders replace selection | verified fixed | `markdown_inline::a_reported_folder` and `a_reported_folder_far_below_the_search` pass in `generation_reads` | Nothing |
| R1-F1.8 — YAML inline, folder report | Same two folder shapes replace selection | verified fixed | Both tests pass in `generation_reads::yaml_inline` | Nothing |
| R1-F1.9 — Referenced YAML, folder report | Same two folder shapes replace selection | verified fixed | Both tests pass in `generation_reads::yaml_referenced` | Nothing |
| R1-F1.10 — Standalone, folder report | Same two folder shapes move navigation | verified fixed | Both tests pass in `generation_reads::standalone` | Nothing |
| R1-F1.11 — Trigger, folder report | Same two folder shapes change validation and hover | verified fixed | Both tests pass in `generation_reads::trigger` | Nothing |
| R1-F1.12 — Kind, folder report | Same two folder shapes change validation and hover | verified fixed | Both tests pass in `generation_reads::kind`; the deeper-folder case no longer depends on an immediate-parent watch | Nothing |
| R1-F1.13 — Markdown root reference | Validation, preview, definition, and links move together | verified fixed | `generation_reads::a_reported_closer_match_moves_validation_and_the_reference_facts_together` passes, including stable context count | Nothing |
| R1-F1.14 — YAML root reference | Validation, preview, and definition move together | verified fixed | `generation_reads::a_reported_closer_match_moves_a_yaml_contract_and_its_reference_facts_together` passes | Nothing |
| R1-F1.15 — Markdown deleted winner | Fall back to farther schema without context rebuild | verified fixed | `generation_reads::a_deleted_winning_match_moves_validation_and_the_reference_facts_back` passes | Nothing |
| R1-F1.16 — YAML deleted winner | Same fallback and stable context | verified fixed | `generation_reads::a_deleted_winning_match_moves_a_yaml_contract_and_its_reference_facts_back` passes | Nothing |
| R1-F1.17 — Deleted and ancestor folders | All six selectors reselect after either report | verified fixed | All six `a_deleted_folder` and all six `a_reported_folder_above_the_search` cases pass in `generation_reads` | Nothing |
| R1-F1.18 — YAML preparation in flight | File/folder report rejects obsolete result; unrelated report does not | verified fixed | `overlay::yaml_contract::tests::a_report_that_moves_a_search_during_a_preparation_leaves_its_result_stale` passes all three cases | Nothing |
| R1-F1.19 — Registry preparation in flight | File and folder reports reject obsolete result | verified fixed | The corresponding `overlay::registry` test passes both cases | Nothing |
| R1-F1.20 — Process-wide trigger memo | A payload with recursive selections cannot survive a later resolution through this memo | verified fixed | SimplifiedSchema's `file_payload_memo::resolve` does not store a result with observed search roots; trigger session regressions pass with the real memo active | Nothing |
| R1-F1.21 — Reference-only schema facts | Record selections even when assembly fails | verified fixed | `generation_reads::a_reported_nearer_file_moves_a_reference_of_a_schema_that_does_not_assemble` passes; the facts preparation is inside the observation collector | Nothing |
| R1-F1.22 — Search watches | Registry, host, contract, Markdown, standalone, observed-read, and slot search locations feed recursive watches outside workspace boundaries | verified fixed | `watched_search_roots` includes each store; `workspace::watch::tests::searched_folders_are_watched_at_any_depth` and `generation_reads::a_searched_folder_is_watched_at_any_depth` pass | Nothing |
| R1-F1.23 — Parent-hop reference | `%../x.yaml` records the folder actually walked | verified fixed | Biscuit File's `detailed_resolution::search_roots_are_the_folders_the_search_walks` passes; walk and observation share `recursive_prefix` | Nothing |
| R1-F1.24 — Mixed Git metadata batch | Other changed paths still invalidate schema selections | verified fixed | All three `generation_reads::reported_with_git_metadata` cases pass; router invalidates reported schema paths before its broader Git handling | Nothing |
| R1-F1.25 — Save and rescan fallback | Markdown, YAML, and standalone selections refresh without their own file report | verified fixed | All six `saved_without_watches` and `saved_without_folder_watches` cases pass | Nothing |
| R1-F1.26 — Slot and observed-property jobs | Installed and in-flight results track recursive selections | verified fixed | Both public `schema_slots_editor::a_reported_*` recursive-import tests and `slot_jobs` search tests pass. Code inspection confirms slot resolution and property observation use the same collector, stored read set, and `touched` decision | Nothing |
| R1-F1.27 — Process-wide slot cache | A recursive result cannot serve a later session from stale selections | verified fixed | Darkmatter's `SlotSession::resolve_fresh` restricts such an entry to its originating session; both public recursive-template invalidation tests pass | Nothing |
| R1-F1.28 — Refused recursive search | Retain searched folders for recovery | verified fixed | Biscuit File's `detailed_resolution::a_refused_search_reports_its_roots` passes on this Linux host; failed resolution carries the roots it could admit | Nothing |
| R1-F1.29 — Missing/aliased search folders | Recorded folder spelling matches reported file spelling | verified fixed | `overlay::tests::a_searched_folder_is_recorded_as_its_files_are_reported` passes for symlink and missing-child cases | Nothing |
| R1-F1.30 — Saved JSON candidate | Save-only fallback selects nearer JSON Schema | verified fixed | Both reported and saved JSON-schema cases pass in `generation_reads`; save classification now includes JSON | Nothing |
| R1-F1.31 — Recursive registration entry | Manifest search locations invalidate the registration | verified fixed | `overlay::hosts::tests::a_searched_manifest_is_watched_below_the_searched_folder` passes for file and folder reports; dependencies retain the entry's resolved search roots | Nothing |
| R1-F1.32 — Schema-root listing | A folder report drops listing and verifies cached root files | verified fixed | `overlay::registry::tests::a_reported_root_folder_is_listed_and_read_again` passes for root and parent reports | Nothing |
| R1-F1.33 — Failed registry preparation | Preserve prior searched folders across failure | verified fixed | `overlay::registry::tests::a_failed_preparation_keeps_the_searched_folders` passes | Nothing |
| R1-F1.34 — Links and inclusions | Folder report clears missing recursive targets | verified fixed | `generation_reads::a_reported_folder_clears_a_missing_link_target` and `a_reported_folder_clears_a_missing_inclusion_target` pass; the documented broad fallback is retained | Nothing |
| R1-F1.35 — Unsaved nearer buffer | Disk-only recursive selection remains unchanged | verified fixed | `generation_reads::an_unsaved_nearer_buffer_is_not_selected` passes | Nothing |
| R1-F1.36 — Owner refresh and analysis memo | Repaired inputs reach refresh and invalidate reused analysis | verified fixed | `affected_refresh` and `analysis_reuse` pass; notifications advance state and per-document schema invalidation drops inner preparations | Nothing |
| R1-F1.37 — Bundle/context controls | No untracked recursive member selection in either subsystem | verified fixed | SimplifiedSchema's bundle admission requires explicit relative, nonrecursive member references. Repository contexts hold discovery inputs rather than schema-search selections; `repository_contexts` passes | Nothing |
| R1-F2.1 — DMLS entry page | Ten neighboring links resolve after relocation | verified fixed | Fresh public `md validate refs`: 10 scanned, 10 valid, exit 0 | Nothing |
| R1-F2.2 — DMLS content pages | Three links in `features.md`, one in `schemas.md` retain installed destinations | verified fixed | All four targets exist in the fresh external publication; destinations retain their fragments | Nothing |
| R1-F2.3 — Darkmatter entry page | Six neighboring links resolve after relocation | verified fixed | Fresh public `md validate refs`: 6 scanned, 6 valid, exit 0 | Nothing |
| R1-F2.4 — Darkmatter authoring page | Preserve neighboring file and `#shell-commands` fragment | verified fixed | Fresh output names `./cli.md#shell-commands`, whose file and heading exist | Nothing |
| R1-F2.5 — Pages without neighboring links | Do not introduce unrelated link rewrites | verified fixed | Inspected published DMLS configuration/install and Darkmatter CLI/library pages; code examples are not counted as navigational links | Nothing |
| R1-F2.6 — Claudine siblings | All 22 neighboring links from the same publisher resolve | verified fixed | Fresh external publication: all 22 files exist; public entry-page validation accepts all eight entry links | Nothing |
| R1-F2.7 — Nested and transcluded content | Rebase from nested output directory; preserve included link, fragment, and code example | verified fixed | Darkmatter CLI's `skill_publication::a_published_skills_links_reach_the_files_installed_beside_it` passes its exact-output assertions and external CLI checks | Nothing |
| R1-F2.8 — Republish corrected skills | Verify final generated artifacts | verified fixed | Ran Darkmatter's publication recipe to `/tmp/dmls-review2-skills-20261211`, then Claudine's to the same explicit destination; checked generated artifacts outside the checkout | Nothing |
| R1-F2.9 — Canonical repository-doc links | Preserve the accepted distinction between installed neighbors and repository documentation | verified fixed | Reviewed the two recorded destinations and publisher prefix rule. These are references to repository docs, not files installed in the skill; they remain outside the repair's neighboring-file contract | Nothing |

## Unblocked Findings

None. No partial repair, regression, unresolved previous instance, or newly
found sibling remains.

## Blocked Findings

None. No human decision is needed to repair anything.

## Recurrence

None. The previous defect classes are closed; this review reports no recurring
finding. The repair's broader sweep is included in the verification above.

## Requirement verification

These requirements concern server computation, filesystem observation, LSP
messages, and generated Markdown. Level 1 is appropriate for each: a real
terminal or OS keyboard injection would not exercise an additional required
boundary. Stdio tests exercise the actual executable and transport; the other
editor tests drive the real router through an in-memory LSP connection.

| Requirement | Verification level and evidence | Assessment |
| --- | --- | --- |
| 1. Refresh the edited document and affected open owners | L1 `affected_refresh` and `work_amount`; exact publication and work-count assertions | Met |
| 2. Preserve dependency findings and clears | L1 heading/wiki/transclusion/schema/slot/kind/trigger/sequence/close sessions, plus the recursive-selection instances above | Met |
| 3. Coalesce at idle, enforce 500 ms bound, preserve ordering and current-state resumption | L1 `coalescing`, staged inbox, manual clock, correlated barriers, parked request edited before resumption | Met |
| 4. Honor visible cancellation before prerequisites; preserve termination | L1 `inbox`, including cancellation before index work and once-only parked cancellation; `stdio_subprocess` shutdown, bare exit, and disconnect cases | Met |
| 5. Reuse only current overlay/provider findings | L1 `analysis_reuse`, including installed registry before completion notification, graph changes during a request, retained diagnostic explanation, reopened document, and execute-command invalidation | Met |
| 6. Keep contexts stable while refreshing schema choices; rebuild for discovery changes | L1 `repository_contexts`, real pnpm/Go membership fixtures, Sniff discovery-input tests, and closer/deleted schema tests with context counters | Met |
| 7. Publish before optional presentation; update views without revalidation; reject obsolete presentation | L1 held-presentation session, fallback then projected hover/completion, work counters, priority/startup tests, matching-revision installation and failure unit tests | Met |
| 8. Remove ineffective debounce configuration; retain compatibility and maintain/publish docs | L1 retired-setting matrix, source/schema/documentation inspection, actual skill publication and external reference validation | Met |

The four acceptance measurements use work counters, as the spec requires:
one ordinary edit builds one overlay and publishes only its document; five
following requests add no overlay or provider-diagnostics work; twenty staged
changes produce at most two refreshes and publish the last version; an unrelated
watched Markdown change adds no context, overlay, or publication work. All four
passed. Timing estimates were not substituted for those acceptance criteria.

Also reviewed the indexing log path: `index_ms` belongs to the message that
commits the edit, or is carried into a deferred diagnostics batch when no
message does it. Reused validation work is carried to its publication rather
than silently discarded. Cache hits omit overlay/schema-build stages.

### Input robustness

The configuration change retires a key; it adds no load-bearing field or
deserializer. The default outcome for a retired `diagnostics` section is to
ignore it without a notice while applying adjacent supported settings. The
public `ConfigState` tests cover absence, null where supported, empty values,
wrong scalar/collection/object shapes, and valid/invalid adjacent settings.
TOML duplicate keys and trailing garbage remain configuration errors. All four
matrix tests passed. Existing supported fields' `Option`/default behavior is
unchanged. No changed load-bearing parse filters an invalid value into an empty
result. Search observers and link-output rebasing are not configuration readers;
the Markdown grammar does not require this matrix.

### Test placement and accepted implementation choices

Checked the consolidated `l1` declarations and package test targets. The new
modules compile and were selected by the canonical L1 recipes; feature metadata
enables the DMLS instrumentation. The publication regression is Unix-only, as
its comment states; this review does not claim native-Windows publication
evidence. That is not a cross-OS readiness gate under this review's rules.

The previous review's accepted choices remain appropriate: one server state
counter with installed-generation checks, current-state resumption after a
parked request, bounded read-ahead, optional presentation after validation,
and conservative refresh where existence ownership is not recorded. The
repair reuses the shared search observations and limits link rebasing to
publication. Avoiding process-wide reuse for recursive selections is a small,
bounded correction: proving those selections unchanged would require repeating
the search. None of these choices needs another author decision.

## Verification record

All runs below were on Linux through the canonical package-area recipes.

| Verification | Result |
| --- | --- |
| Darkmatter `just test-slice`: generation reads, affected refresh, analysis reuse, coalescing, inbox, host presentations, work amounts, retired setting | 142 passed |
| Darkmatter `just test-slice`: relevant registry/contract/host/slot/watch unit cases, slot editor regressions, repository contexts, stdio, publication | 91 passed |
| Biscuit File `just test-slice 'test(/^detailed_resolution::/)'` | 25 selected tests passed; the recipe's syntax/minimal-feature checks also passed |
| Sniff `just test-slice 'test(/^filesystem::repo::discovery_inputs::tests::/)'` | 5 passed |
| Fresh publication and external validation | DMLS 14, Darkmatter 7, Claudine 22 neighboring-file links reach installed files; entry pages validate 10/10, 6/6, and 8/8 |
| Whitespace validation | `git diff --check` passed |
| Review metadata | `md schema validate` accepts this review against `feature-review.yaml` and the default schema |

The 263 selected nextest cases had no test at or above five seconds. This
review did not repeat full-area suites, lint, terminal/browser tests, or
other operating systems; the repair records those gates, and the focused runs
independently verify the contracts and previous failing instances. No terminal
or browser window was opened, and no production/test source was changed.

### Implementation record corrections

Updated the implementation log's old “Known limit” and “Found, not changed”
passages in place, with dated corrections and direct verification evidence.
They no longer describe unresolved recursive-registry selection or broken
neighboring-file publication as current behavior. These corrections are not
findings or human-review requests. The previous review's implementation claims
remain unchanged; only its `next` frontmatter points to this review.

### Reported slow tests

The latest repair reports no slow DMLS tests on its final runs. That supersedes
the earlier implementation's DMLS list, for which two attempts were already
recorded: skip optional presentation in diagnostic/error-code fixtures, then
extend that isolation to diagnostic/completion-label fixtures. The earlier
Windows/WSL2 per-test figures remain in the previous review and implementation
log as historical measurements; individual rig timings were not taken there.

The latest repair also reports the following 18 other tests. Its statement
that a package-run time under ten seconds is not slow when an isolated run is
under five seconds does not apply to this task: **every measurement of five
seconds or more is slow**. The table retains the reported figures. These were
measured on other operating systems, are outside the changed test scope, and
are not readiness findings. No optimization attempt was recorded for this
group, and no new attempt or package/isolated measurement was made in this
Linux review. There is consequently no before/after figure beyond the reported
package-versus-isolated comparison.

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
