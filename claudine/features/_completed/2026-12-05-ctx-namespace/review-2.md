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
created: 2026-12-11T19:29:09-08:00
spec: 2026-12-05-ctx-namespace/spec.md
implemented: false
description: A **feature** review of `2026-12-05-ctx-namespace/spec.md`
feature: 2026-12-05-ctx-namespace/review-2.md
previous: 2026-12-05-ctx-namespace/review-1.md
---

# Review of Ctx Namespace

The feature is production ready under the specification's contract. The
previous finding is verified fixed, including every child entry in its
repair ledger. No new finding, blocked work, or author decision remains.

The review read the specification, its author rulings, the previous review
and repair ledger, the implementation log, the implementation after
`7f7f609c6`, and the current uncommitted repair and documentation changes.
There is no earlier review in this directory and no pending human ruling.
The specification was not edited.

Simplified Schema's
[`resolve_namespace_document`](simplified-schema/lib/src/resolve.rs)
prepares a namespace and now supplies shipped text when locating an imported
annotation. DMLS's
[`shipped_checkout_copy`](darkmatter/dmls/src/workspace/mod.rs)
finds an editor-openable copy only when its text matches the compiled
source. Darkmatter's
[`context_variable_groups`](darkmatter/lib/src/markdown/compose/context/catalog.rs)
supplies the ordered report groups from the admitted namespace catalog.

## Previous Finding Verification

The parent row records the finding's outcome. The child rows check every
required instance from `review-1.md`'s repair ledger, including the sites
that the repair identified as already clean. For those sites, “verified
fixed” means the required behavior was checked and remains correct; it does
not imply that the repair changed them.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Shipped type imports lose category annotation locations | All 19 child entries below: preparation, registration, CLI, editor diagnostics, and their projections | verified fixed | The disk resolver now serves shipped text; public preparation, host registration, CLI, and language-server protocol tests pass. The consumer sweep below found no remaining loss of category locations. | Nothing |
| R1-F1.1 — Standalone namespace parser | Parse local lists and annotations; recover the imported declaration's span | verified fixed | `namespace_categories::the_written_list_keeps_order_trimmed_metadata_and_positions`, local annotation tests, and the shipped-import test pass. Read `written_site`: the standalone parser supplies the source map used for the imported span. | Nothing |
| R1-F1.2 — Disk preparation of local imports | Direct import, second-library alias, wrong-case category, unsaved source, no extra source read | verified fixed | All `namespace_categories::files::` tests pass, including `an_inherited_annotation_is_located_in_the_file_that_wrote_it`, `an_unsaved_library_buffer_is_judged_and_located`, and `an_inherited_refusal_opens_no_further_source`. | Nothing |
| R1-F1.3 — Disk preparation of shipped imports | Refused annotation has the shipped path, carrier-qualified member path, span, line, and column; listed-name control succeeds | verified fixed | `a_shipped_import_refusal_is_located_in_the_shipped_text` asserts `types.state.mode`, the exact supplied-text span, and 5:22. `a_shipped_import_prepares_when_its_category_is_listed` passes. Read the new `Embedded` lookup over `shipped.documents()`. | Nothing |
| R1-F1.4 — Embedded-source preparation | Preserve the same shipped annotation position | verified fixed | `disk_and_embedded_preparation_locate_a_shipped_annotation_alike` asserts equal primary sites and a present position. Read the embedded entry's lookup of supplied and shipped documents. | Nothing |
| R1-F1.5 — Built-in catalog and stored artifact | Category metadata and declaration locations survive source preparation, artifact acceptance, and fallback | verified fixed | `builtin_namespaces::` and `shipped_artifacts::` pass, including accepted/fallback category parity and malformed-record refusal. Artifact freshness checks pass in all three areas. | Nothing |
| R1-F1.6 — Installed host namespace | Imported `context` annotation at 19:33; importing list at 3:13; typed refusal and no accepted profile | verified fixed | Installed namespace case of `host_namespaces::an_undeclared_category_inherited_from_a_shipped_type_is_refused_at_the_shipped_annotation` passes and checks the finished event as well as the refusal. | Nothing |
| R1-F1.7 — Installed host extension | Same annotation, extension's own list at 4:13 | verified fixed | Installed `current` extension case of the same public registration test passes. | Nothing |
| R1-F1.8 — Embedded host namespace | Same located refusal from a verified embedded bundle | verified fixed | Embedded namespace case of the same registration test passes. | Nothing |
| R1-F1.9 — Embedded host extension | Same located refusal against the extension's own list | verified fixed | Embedded extension case of the same registration test passes. | Nothing |
| R1-F1.10 — Whole-file CLI validation | Registered reason, `types.context.cwd`, shipped annotation and importing list in structured and terminal reporting | verified fixed | `schema_validate_yaml::an_undeclared_category_inherited_from_a_shipped_type_is_located_in_the_shipped_partial` passes: `schema/unknown`, `undeclared_category`, 19:33 and 3:13. The local-import test also passes its plain-output assertions for both sites. Read the shared terminal projection: it prints the same recorded location fields without resolving the virtual path. | Nothing |
| R1-F1.11 — Editor namespace diagnostic and event | Correct list range, located event, link only to a matching checkout copy | verified fixed | `yaml_document_session::an_undeclared_category_from_a_shipped_partial_links_to_a_matching_checkout_copy_only` passes all three cases: matching text, edited text, and absent file. It checks the annotation link and event coordinates, and excludes invented links. | Nothing |
| R1-F1.12 — Registration/editor event projection | Preserve primary and related sites without another source read | verified fixed | Read `locate::category_site`, registration's related-site projection, and `user_events::document_schema`. The four registration cases above assert the resulting finished event, including both locations. | Nothing |
| R1-F1.13 — Publication of registration warnings | Publish on a matching shipped-source copy, otherwise on the importing list with the shipped position in the message | verified fixed | `host_registration_watches::a_refusal_in_a_shipped_partial_is_published_on_a_matching_copy_or_at_the_importing_list` passes both protocol cases. Read the router's mapping and its merging of registration warnings with open-file diagnostics. | Nothing |
| R1-F1.14 — Registration related links | Map a shipped secondary site to a matching copy; omit it when no copy exists | verified fixed | Read `registration_related` and the shared matcher: only a recognized shipped path with matching text yields an absolute copy for URI conversion; otherwise the relative path cannot produce a file URI. `registration_diagnostic` retains an unavailable related site's textual position. The protocol publication test verifies the ordinary on-disk related-list path; it does not itself exercise a shipped secondary site. | Nothing |
| R1-F1.15 — Whole-document semantic finding | Preserve the category error when placing the problem on the importing list | verified fixed | `namespace_categories::files::the_kind_check_keeps_the_located_shipped_site` passes, asserting the public kind-check problem's line and its retained shipped annotation span. | Nothing |
| R1-F1.16 — Other embedded-source projections | Reference and trigger projections must not discard a category site | verified fixed | Read `semantic::at_reference`, `category_finding`, and `triggers::finding::host_file`. Category findings carry their error separately and set the reference site to `None`; the trigger mapper does not consume a `CategorySite`. These paths cannot strip this category evidence. | Nothing |
| R1-F1.17 — Diagnostic location guard | The repaired source projection satisfies the guard's stated contract | verified fixed | `located_diagnostic_guard::` passes. Its `category_source` exception remains justified because the other file's editor buffer need not be available. | Nothing |
| R1-F1.18 — Kind-selection related information | Preserve the accepted distinction between kind-selection failures and category failures | verified fixed | Read `selection_diagnostic`: it handles kind-selection causes, not category evidence. The previous review explicitly accepted its existing behavior; no new requirement or decision is introduced. | Nothing |
| R1-F1.19 — Host-wide warnings on Markdown | Keep textual source information and mapped related sites; router owns publication on the editable file | verified fixed | Read `host_diagnostics`: other-file warnings retain `file:line` in their message and use the shared related-site mapper. The router's separate publication is verified by R1-F1.13. Existing `registered_host_views::` protocol tests pass. | Nothing |

The repair's claim that the registration publication test also exercises a
shipped *secondary* location is broader than that test's assertions. The
R1-F1.14 row above records the actual evidence: the mapper's explicit
contract and source inspection. The required behavior is implemented; this
does not leave an open defect or require another synthetic test matrix.

## Unblocked Findings

None.

## Blocked Findings

None. No item requires a human decision.

## Recurrence

There is no recurring open class. R1-F1 is closed. The repair's additional
consumer sites were checked as part of that finding, and this review found
no unrepaired sibling or repair-induced regression.

## Verification and acceptance coverage

The independent checks in this review ran on Linux. Cross-OS results are
left to normal CI and do not affect this review's readiness judgment.

| Specification requirement | Verification level and evidence | Result |
| --- | --- | --- |
| Eleven declared categories, intended member assignments, exactly one annotation per direct built-in member | L1 built-in namespace tests and descriptor catalog tests; read the namespace, shared type, and common catalog admission rule | Passed |
| Optional lists, written-string checks, exact matching, local and imported types, overrides, recursion, and source positions | L1 public parser/preparation tests in `namespace_categories::`; whole-file CLI and host-registration tests | Passed |
| Accepted artifact/source fallback parity, required stored fields, stale and invalid data refusal, no live capture from catalog access | L1 `shipped_artifacts::`, `builtin_namespaces::`, and descriptor capture-counter tests; three artifact freshness checks | Passed |
| Removed Rust grouping table and public `subsection`; descriptor declaration order and runtime-key agreement | L1 descriptor tests, `global_catalog::`, and Git context tests; read descriptor projection and ordered grouping | Passed |
| Both Claudine reports: one table per nonempty category, interleaved member order, retained value formatting, one capture | L1 `commands::context::tests::` renderer tests and `context_command::` hermetic CLI tests | Passed |
| Verbose terminal, Markdown, and HTML references; flat structured field layout/order; generated documentation block | L1 `schema_about::` CLI and renderer checks, including generated-document parity | Passed |
| Editor completion, hover, expression checks, and navigation to shared context members; registered category-error detail fields | L1 language-server protocol tests in `built_in_definitions::`, `current_members::`, `yaml_document_session::`, `registered_host_views::`, and the undeclared-category guard test | Passed |
| Equal base `current` and `ctx` shapes, PID exclusion from `ctx`, reserved host `ctx`, isolated frontmatter context, demand-driven capture | L1 global catalog, current-member, host namespace, and Git context tests; inspected the shared declarations and unchanged capture boundary | Passed |
| Current docs and caller/repository skills describe category ownership, output ordering, and diagnostic repair | Read the changed topic pages and skills against code and the spec; generated reference parity and diagnostic contract checks pass | Passed |

These requirements concern schema results, textual grouping, and editor
protocol messages. The change reuses existing terminal table and prose
components and adds no keyboard, mouse, focus, scrolling, or terminal-style
promise needing L2 or L3 evidence. L1 is appropriate for these contracts.

Executed checks:

- Simplified Schema: `just test namespace_categories::` ran 26 focused
  tests, then the recipe's 2,368-test no-default-features suite. Both passed.
- Darkmatter: three `just test-slice` runs passed 182, 126, and 145 test
  executions covering the preparation/registration/editor repair,
  reports, catalog, capture boundaries, and diagnostic guards. Some boundary
  tests occur in more than one slice; these counts are executions, not a
  claim of unique coverage.
- Claudine: two `just test-slice` runs passed 44 context CLI tests and
  15 context renderer tests.
- `just shipped-schemas --check` passed in Simplified Schema, Darkmatter,
  and Claudine. `just user-event-catalog --check` in Darkmatter verified
  158 templates and 172 classifications.
- `just check-tier-coverage` passed for all three areas with zero stranded
  tests. The changed test modules are declared by their L1 targets and
  selected by the area's enabled test features and tier filters.
- No measured test reached five seconds. `git diff --check` passed.
- `md schema validate` accepted this review against `feature-review.yaml`
  with no problems. The previous review's link and unchanged implementation
  claims, and all 19 verification rows, were checked separately.

The repair records full area test and lint runs; those claims were read,
while the checks above were rerun independently. This review did not repeat
the full Darkmatter/Claudine suites, lint, caller-skill publication, or
cross-OS runs. It added no permanent test or implementation change.

### Input robustness

The default outcome for invalid namespace category data is a located refusal
and no prepared namespace or accepted host profile. The specified exceptions
are omission and explicit null, which leave an ordinary namespace's names
unrestricted. Built-in `ctx` requires a list. A stored record must contain
its `categories` field; null represents a namespace without a list.

The shared written-list validator is tested through public results for
non-list scalars and mappings, an empty list, a bad element beside a good
one, entirely invalid elements, and null elements. Entry validation covers
blank names, blank descriptions, trimmed duplicates with both locations,
quoted numeric strings, and exact case-sensitive names. The YAML loader is
checked for repeated keys, trailing invalid content, a second document,
flow lists, and the allowed null spellings. Controls prepare successfully.

The stored-artifact reader's tests check absent/null distinctions, wrong
whole-field and element types, empty values, required and unknown entry
fields, duplicates, invalid coordinates, category membership, and missing or
repeated built-in member annotations. Read `written_category_list`,
`DocumentChecks::categories`, `GlobalDeclarationRecord`, `admit_categories`,
and `category_verdict`. The stored optional field uses the `present`
deserializer; it does not silently treat absence as null. The reviewed
`filter_map` calls select category constraints from typed constraints, not
valid-looking elements from an unvalidated configuration list. No new
load-bearing permissive parse or silent filtering was found.

### Reported slow tests

None of this review's Linux checks reached five seconds. The following
results are retained as reported evidence from the previous review and
repair, not new measurements or readiness findings. None has a recorded
speed-changing repair; isolated reruns and diagnosis alone are not code-change
attempts. Missing figures below mean unrecorded, not zero.

The original implementation overlapped Windows and WSL2 runs on one physical
machine. Its aggregate slow counts were Windows: 4 Darkmatter library,
3 CLI, 22 DMLS, and 883 Claudine CLI; WSL2: 6 Darkmatter library, 1 CLI,
4 Claudine library, and 1,176 Claudine CLI. Individual lists remain in those
hosts' `~/.rusty-biscuit/test-timings/…/slow-tests.jsonl`; the record does
not enumerate all names or individual isolated timings. Reported samples:

| OS | Test | Package run | Alone | Attempts and after-change timing |
| --- | --- | --- | --- | --- |
| Windows | `dry_run_body_mode::rejected_group_of_referenced_sequence_does_not_register` | 10.9 s | 4.5–4.9 s aggregate sample range | No code change; not recorded |
| Windows | `dry_run_body_mode::rejected_group_from_selected_rows_does_not_register` | 10.9 s | Same sample range | No code change; not recorded |
| Windows | `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::*` | 10.8 s | Same sample range | No code change; not recorded |
| WSL2 | `dry_run_body_mode::rejected_selected_catalog_group_does_not_register` | 17.8 s | 3.5–4.97 s aggregate sample range | No code change; not recorded |
| WSL2 | `dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::*` | 16.4 s | Same sample range | No code change; not recorded |
| WSL2 | `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::*` | 15.4 s | Same sample range | No code change; not recorded |
| macOS | `registrations_command::configured_startup_never_reads_the_published_bundle::case_1_errors` | 5.23 s | 3.49 s | Diagnosed existing catalog-rendering cost; no code change or after-change timing |

The repair separately reports these 23 tests at five seconds or more, all
outside its changed tests, during concurrent rig runs. Each has one
package-run measurement; no isolated figure, speed-change attempt, or
after-change measurement is recorded:

| OS | Package | Test | Package-run time |
| --- | --- | --- | --- |
| Windows | darkmatter-cli | `schema_robustness_matrix::alphanumeric_options_through_md_schema_validate` | 5.04 s |
| Windows | darkmatter-cli | `schema_robustness_matrix::union_definition_column` | 6.63 s |
| Windows | darkmatter-cli | `schema_robustness_matrix::property_definition_column` | 7.72 s |
| Windows | darkmatter-lsp | `edit_action_editor::claudine_malformed_operands_are_diagnosed_where_written_in_both_branches` | 5.01 s |
| Windows | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` | 5.02 s |
| Windows | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 5.17 s |
| Windows | darkmatter | `host_trigger_merge::list_item_types_narrow_inside_each_covering_list` | 5.47 s |
| WSL2 | darkmatter-lsp | `current_member_diagnostics::sequence_task_guard_known` | 5.77 s |
| WSL2 | darkmatter-lsp | `current_member_diagnostics::sequence_task_guard_unknown` | 5.83 s |
| WSL2 | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` | 5.36 s |
| WSL2 | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 5.77 s |
| WSL2 | darkmatter | `user_event_catalog::builtin_error_codes_equal_the_uncached_source_catalog_for_each_host` | 9.33 s |
| WSL2 | darkmatter | `user_event_catalog::the_detail_only_reading_equals_each_prepared_templates_detail` | 6.52 s |
| WSL2 | darkmatter | `user_event_catalog::event_templates_reject_undeclared_tool_context` | 6.39 s |
| WSL2 | darkmatter | `user_event_gallery::gallery_entries_share_the_frame_and_keep_source_and_policy_evidence` | 6.19 s |
| WSL2 | darkmatter | `user_event_catalog::the_catalog_refuses_a_changed_template_that_reads_a_source_coordinate` | 6.16 s |
| WSL2 | darkmatter | `user_event_catalog::embedded_examples_and_active_classifications_are_verified` | 6.00 s |
| WSL2 | darkmatter | `user_event_catalog::cold_runtime_templates_match_full_catalog_inheritance_and_cause_validation` | 5.79 s |
| WSL2 | darkmatter | `user_event_catalog::a_code_reads_the_declaration_of_its_longest_whole_segment_prefix` | 5.50 s |
| WSL2 | darkmatter | `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | 5.48 s |
| WSL2 | darkmatter | `schema_aggregate_events::preserves_independent_problem_facts_and_validates_the_closed_list` | 5.46 s |
| WSL2 | darkmatter | `user_event_catalog::embedded_templates_equal_their_sources_and_share_their_detail_entry` | 5.25 s |
| WSL2 | darkmatter | `user_event_catalog::five_hour_gallery_child_inherits_and_weekly_overrides_the_parent_template` | 5.01 s |

## Implementation record correction

Corrected the Phase 2 location paragraph in `implementation-log.md`, which
still said disk preparation could not locate shipped imports. A dated
2026-12-11 note now records the repaired result and the public preparation,
CLI, registration, and editor checks that verified it. The earlier
correction's failure example is labeled as the pre-repair result. This is
a factual record correction, not a finding or human-review item.
