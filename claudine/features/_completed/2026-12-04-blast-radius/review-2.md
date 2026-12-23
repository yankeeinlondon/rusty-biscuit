---
$schema: feature-review.yaml
ready: false
findings:
    - id: R2-F1
      priority: high
      description: A searchable change hides dependent review required by a simultaneous test or golden-file change
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-18T03:19:57-08:00"
spec: 2026-12-04-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-12-04-blast-radius/spec.md`"
feature: 2026-12-04-blast-radius/review-2.md
previous: 2026-12-04-blast-radius/review-1.md
next: 2026-12-04-blast-radius/review-3.md
implemented-by: claude/opus
repaired-on: "2026-12-18T03:32:01-08:00"
---

# Review 2: repository blast radius

The feature is **not production ready**. The six previous findings' required
instances are verified fixed. One new sibling of the consumer-omission class
remains: combining an integration-test or golden-file edit with another kind of
interface change can make a dependent disappear from the report. Repairing it
requires no author decision.

Reviewed the specification, plan, implementation log, previous review and its
entire repair ledger, the current implementation and repair diff, and the
relevant tests, documentation, and skills. No earlier review in this directory
contains human rulings. The implementation uses published scope inventories in
the existing database layout; the larger planned layout is not required to
repair this finding. No request to reaffirm that implementation choice is needed.

## Previous Finding Verification

The child IDs below are the required instances in `review-1.md`'s repair ledger,
including its eight late additions. The instance verification table later in
this review records each one. There are no earlier reviews or still-open blocked
findings to import.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Slice allocation discards cases that fit the remaining budget | R1-F1.1–R1-F1.8: families, two areas, whole binaries, exact control, overlap/identity/filter packing, cutoff meaning, docs and prompt | **verified fixed** | Claudine's 67-test slice passes; allocation now truncates the ordered exact cases once, after deduplication. The 214-case family and binary select 200/14; two 130-case areas select 200/60. Documentation agrees. | No original instance remains. |
| R1-F2 — Symbol queries still enumerate and hash source files instead of querying a symbol index | R1-F2.1–R1-F2.18: all query readers, refresh/publication, permissions, observations, freshness, work counters, docs, test filtering, permission changes, storage failure | **verified fixed** | Tree Hugger inventory and transaction tests, Darkmatter expression publication tests, read-gate/slot tests, DMLS state-machine tests and protocol-level suggestion tests pass. Warm publication reads perform zero source listing/read work; current commands refresh; editor refresh handles deletions without new analysis. | No original instance remains. Layout 2 remains explicitly planned. |
| R1-F3 — The specified document-root option is rejected | R1-F3.1–R1-F3.5: both commands, repeatability, empty roots/conflict, completions and docs | **verified fixed** | Shipped CLI root test and clap tests pass. Both commands declare `--document-root`; docs, skills and completion expectations use it. | None. |
| R1-F4 — File-read witnesses put consumer tests under the reader's package | R1-F4.1–R1-F4.10: embed, transclusion, runtime read, direct test read, same-package/whole-binary control, listing selection, ordinary references, changed consumer, target collision, docs | **verified fixed** | Darkmatter bracket tests, Tree Hugger witness tests and both shipped selection tests pass. Test candidates use their own package; binary leads retain the reading target's package. | None. |
| R1-F5 — Declared module impact omits declarations in separate Rust module files | R1-F5.1–R1-F5.13: name/file forms, removal on both sides, qualification, inline/direct controls, layouts, multiple mounts, unchanged children, suggestion ambiguity, docs, raw names | **verified fixed** | Document tests and Tree Hugger module-route tests pass. Current/base module routes cover the children; removed module headers do not make unchanged children into changed declarations. | None. |
| R1-F6 — Proven consumers disappear when their tests cannot be narrowed | R1-F6.1–R1-F6.18: signatures, removals/re-exports/visibility, controls, embeds, incomplete searches, unnamed triggers alone, body-only distinction, members, reader-only/build-input-only providers, rendering and docs | **verified fixed** | Bracket, witness, export/member and renderer tests pass. Direct CLI reproduction also retains consumers for standalone golden/test changes and lists a build-input-only provider's dependent with the correct unchanged-interface skip. | No required instance remains. R2-F1 is a newly found **mixed-trigger sibling**, not a partial repair of the standalone case in R1-F6.10. |

## Unblocked Findings

### R2-F1 — A searchable change hides dependent review required by a simultaneous test or golden-file change

**Authority: spec**, author ruling 3: “the command treats a package's seam as
changed when an existing integration test was modified or removed, or a golden
file, snapshot, or embedded template or schema changed” and “errs toward running
dependents.” Under **Choosing tests**, a dependent without a trusted selector
must remain a manual-review entry. An existing golden or integration-test edit
still has that effect when the same package also changes a public signature,
re-export, or embedded file.

**Class:** an aggregate completeness check treats one searchable reason as proof
that every reason for a package's interface change has been searched.

In the Darkmatter package,
[`names_a_symbol`](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/blast_radius/brackets.rs:325)
asks whether **any** trigger is something other than `integration_test` or
`golden_input`. The dependent-classification loop uses that answer to decide
that a search is complete. If a dependent uses a different, unchanged API, no
reference witness reaches it, and the
[complete-search branch](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/blast_radius/brackets.rs:254)
omits it. Adding a public signature edit can therefore remove a review entry
that the same golden-file edit correctly produced on its own.

The reproductions use the existing Cargo-workspace fixture pattern: `kit/lib`
exports `changed(n: u8)`, `stable()`, a `render()` function embedding `page.txt`,
and `entry` as an alias. `app/lib` declares a dependency on `kit` and calls only
`kit::stable()`. The committed fixture includes an integration test and a golden
file. Each case restores those inputs and changes only the indicated files.
The actual built `target/debug/claudine` runs:

```sh
claudine blast-radius --base head --json --no-documents
```

For example, changing only `kit/lib/tests/golden/output.txt` produces:

```json
{"bracket": 3, "status": "needs_review", "reason": "evidence_incomplete"}
```

Also changing `changed(n: u8)` to `changed(n: u8, step: u8)` removes `app` from
`brackets` completely. The provider's full-run entry correctly reports both
`exported_declaration` and `golden_input`, so the loss is in the completeness
and consumer projection, not in detecting the changed files.

The bounded sweep covers all four trigger kinds, their producer, the aggregate
search check, and the consumer branches that use it. A public method/field is
also an `exported_declaration` and reaches the same aggregate check; the member
witness tests verify that wiring. There is no separate completeness validator
for each exported symbol kind.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Signature trigger → completeness → empty-consumer branch | Unused signature change plus modified golden file | `app` absent | Keep `app` as `needs_review/evidence_incomplete`. |
| R2-F1.2 | Signature trigger → completeness → empty-consumer branch | Unused signature change plus modified integration test | `app` absent | Keep `app` for review. |
| R2-F1.3 | Re-export trigger → completeness → empty-consumer branch | Unused alias redirect plus modified golden file | `app` absent | Keep `app` for review. |
| R2-F1.4 | Re-export trigger → completeness → empty-consumer branch | Unused alias redirect plus modified integration test | `app` absent | Keep `app` for review. |
| R2-F1.5 | Shipped-embed trigger → completeness → empty-consumer branch | Unused `render()` embed changed plus modified golden file | `app` absent | Keep `app` for review. |
| R2-F1.6 | Shipped-embed trigger → completeness → empty-consumer branch | Unused `render()` embed changed plus modified integration test | `app` absent | Keep `app` for review. |
| R2-F1.7 | Aggregate check with both unnamed trigger kinds | Signature, integration test and golden file changed together | `app` absent | Keep `app` for review; neither unnamed trigger is proved covered. |
| R2-F1.8 | Trigger producer and standalone completeness control | Golden file alone; integration test alone | Each keeps `app` as `needs_review/evidence_incomplete` | Same; **clean**. |
| R2-F1.9 | Named-trigger negative controls | Signature alone; alias redirect alone; embed alone, none used by `app` | No `app` entry | Same; **clean**, an unused searchable change alone adds no review work. |
| R2-F1.10 | Trigger producer with a body-only edit | Body edit plus golden file | Only the golden trigger; `app` remains for review | Same; **clean**. |
| R2-F1.11 | Completeness across different providers | `kit` golden changed; another dependency's unused signature changed | `app` remains for review | Same; **clean**. The existing `all` across providers preserves this uncertainty. |
| R2-F1.12 | Consumer already covered by bracket 2 | Mixed signature/golden change and a changed `app` test | Full `app` run; bracket 3 skipped as `covered_by_full_run` | Same; **clean**. |
| R2-F1.13 | Proven-use/no-selector consumer branch | Mixed signature/golden change; unchanged `app` calls changed API but has no test | `needs_review/no_trusted_selector`, one use | Same; **clean**, the consumer is already retained. |
| R2-F1.14 | Selected-test consumer branch | Mixed signature/golden change; unchanged `app` test calls changed API | `proposed`, one candidate | Consumer retained with its source-level candidate; **clean** for this omission class. |
| R2-F1.15 | Shared trigger producer | All failing combinations above | Both trigger kinds appear in the provider's full-run entry | Same; **clean** detection, followed by faulty aggregation in .1–.7. |

**Smallest repair:** treat an integration-test or golden-file trigger as an
unsearched part of the interface even when another trigger names a searchable
symbol. Correct the aggregate predicate used by `searched`, retain the existing
covered/selected/proven consumer branches, and add in-process public-report
regressions for the mixed cases and the clean controls above. No new persisted
format, error code, reference-search layer, or author decision is needed.

Reproduction scripts: `/tmp/blast-review2-mixed.py`,
`/tmp/blast-review2-trigger-sweep.py`, and
`/tmp/blast-review2-consumer-branches.py`. Their saved JSON results are beside
them. The fixture descriptions and observed results above are the durable
record; repair does not depend on retaining temporary files.

## Blocked Findings

None. `human-in-the-loop` is null, and no finding waits on a human review.

## Recurrence

R2-F1 belongs to the consumer-omission class in `review-1.md`, R1-F6, particularly
R1-F6.10: changes to existing tests or golden files have no searchable symbol
and must not be mistaken for proof that a dependent is unaffected.

This is a **sibling the earlier sweep missed**. The original required instance
said the interface changed *only* through a test or golden file, and that
instance now passes. The earlier sweep should also have combined each such
trigger with the other three trigger kinds and followed the resulting
completeness value to dependent omission. This review does so in R2-F1.1–.15.
It is not a regression of the repaired standalone test, and no accepted decision
is reopened. The requirement has a small, finite boundary: four trigger kinds
and one aggregate completeness decision.

## Required-instance verification detail

These checks verify the previous ledger, rather than copying its claimed
`fixed` results. Test names below identify assertions inspected in source and
selected by the canonical recipes in this review. Documentation checks are
against the current pages and skills.

| Required child ID | Verification evidence and result |
| --- | --- |
| R1-F1.1 | `a_lone_family_over_the_cap_contributes_its_first_cases_in_listing_order` and `a_family_over_the_cap_is_partly_selected_before_any_farther_test`: 200 selected, 14 overflow; farther-only cases excluded. |
| R1-F1.2 | `two_areas_share_one_budget_and_the_farther_family_is_partly_selected`: 200 selected, 60 overflow across two areas. |
| R1-F1.3 | `a_whole_binary_over_the_cap_is_partly_selected`: same 200/14 result for a binary selector. |
| R1-F1.4 | `plan_serializes_versioned`: exact-name control selects one. |
| R1-F1.5 | `overlapping_candidates_keep_the_nearest_rank_and_merge_witnesses`, `deduplication_is_by_manifest_binary_and_name`, and both filter-splitting tests pass. |
| R1-F1.6 | `a_limit_on_a_family_boundary_cuts_at_the_next_candidate` and the partial-family tests assert the first omitted rank; `SlicePlan::cutoff_rank` docs match. |
| R1-F1.7 | Claudine topic page, caller skill and `prompts/_test-scope.md` state partial family/binary selection under one budget. |
| R1-F1.8 | Claudine topic page describes multiple filters per area and splitting within a binary. |
| R1-F2.1 | `a_glob_publishes_only_the_files_it_selects_under_its_own_name` and `a_command_that_asks_for_current_declarations_sees_an_edit_at_once`: path-glob and package readers use separately refreshed scope publications. |
| R1-F2.2 | `every_function_answers_the_editor_from_the_publication_alone` checks both `find_symbol` forms; `one_request_indexes_each_scope_once_and_records_its_reads_on_every_use` checks request sharing. |
| R1-F2.3 | `a_published_scope_answers_a_command_without_listing_or_reading_even_once_its_sources_are_gone`: warm public names come from the publication. |
| R1-F2.4 | `a_warm_completion_lists_no_folder_and_reads_no_source` and `typing_captures_nothing_once_the_scope_is_verified` pass through the editor protocol. |
| R1-F2.5 | Tree Hugger's whole-publication/supersession, old-reader transaction, failed-publication rollback tests and Darkmatter's cancellation test pass. |
| R1-F2.6 | Refusal and re-admission tests inspect each published file against current authority; memo tests preserve per-use observations. |
| R1-F2.7 | `stored_declarations_equal_a_query_of_the_same_bytes` and `a_damaged_or_uncovered_file_is_unusable_and_the_others_still_answer`: stored items decode without source text. |
| R1-F2.8 | `an_empty_first_publication_is_not_an_unpublished_scope` and `a_publication_that_cannot_finish_changes_nothing`: empty publication is distinct; an unstored key returns `Incomplete`, without replacing the old mapping. |
| R1-F2.9 | `a_partial_capture_is_served_to_gated_readers_alone_and_keeps_the_rows_it_was_refused`: restricted publication cannot replace the complete inventory; re-admission remains per reader. |
| R1-F2.10 | `a_deletion_changes_the_publication_though_nothing_is_analyzed` and the editor create/edit/rename/delete test pass. |
| R1-F2.11 | DMLS refresh-state tests and protocol tests verify source watches, one extra refresh during a running job, and no recapture for typing or unrelated changes. |
| R1-F2.12 | `indexed_declarations_need_the_permission_a_content_read_needs` and `an_indexed_declaration_input_holds_whatever_became_of_the_file` pass; indexed observations retain source identities without pretending to be content hashes. |
| R1-F2.13 | `an_advisory_answer_is_verified_again_once_it_is_older_than_the_bound` and `a_changed_source_is_offered_to_the_first_command_past_the_bound`: one-hour advisory bound; current-record commands refresh immediately. |
| R1-F2.14 | Publication and warm-editor tests assert zero `SymbolScopeListing` and `SymbolSourceRead` work. |
| R1-F2.15 | Cache design/library, expression, schema-slot and DMLS pages and associated repo/caller skills distinguish existing scope inventories from planned layout 2. |
| R1-F2.16 | `test_declarations_are_never_offered_as_public_names` and `an_analysis_stored_without_flags_does_not_cover_a_query_for_them` verify the flags requirement and omission. |
| R1-F2.17 | `a_permission_change_captures_the_scope_again` passes; the router invalidates slots and symbol claims for `.darkmatter.yaml` changes. |
| R1-F2.18 | `a_capture_that_could_not_be_stored_says_so` and `a_failed_canceled_or_unstored_refresh_waits_for_the_next_request_or_change` pass. |
| R1-F3.1 | Shipped CLI `repeated_document_roots_replace_the_default_roots` passes with repeated `--document-root`. |
| R1-F3.2 | `select_tests_takes_the_report_arguments_after_it_only` verifies the same spelling after `select-tests`. |
| R1-F3.3 | `roots_are_kept_as_authored_and_no_documents_is_an_empty_list` preserves the repeated list without reinterpreting paths. |
| R1-F3.4 | The same test and `unusable_arguments_are_usage_errors` cover empty roots and the conflict. |
| R1-F3.5 | Both clap definitions share `ReportArgs`; completion expectations, topic page, repo skill and caller skill use the declared spelling. |
| R1-F4.1 | `a_test_reached_through_an_embedding_reader_is_filed_under_its_own_package`: `app` candidate is filed under `app`. |
| R1-F4.2 | `a_reached_test_keeps_the_transclusion_chain_under_its_own_package`: same attribution, with the chain preserved. |
| R1-F4.3 | `a_test_reached_through_a_runtime_reader_is_a_changed_input_run_of_its_package`: runtime-reader helper reaches `app`'s changed-input run. |
| R1-F4.4 | `a_test_that_embeds_another_packages_file_is_a_changed_input_run`: direct-read control passes. |
| R1-F4.5 | `a_whole_binary_lead_stays_with_its_reader_and_a_reader_without_tests_gets_no_entry`: lead ownership and empty-reader control pass. |
| R1-F4.6 | Both shipped `select_tests_*` consumer tests pass and select the listed consumer binary. |
| R1-F4.7 | `reference_tests_reach_depth_two_in_and_across_packages` retains ordinary `app_parses` attribution. |
| R1-F4.8 | `a_reached_test_in_a_changed_package_is_in_that_packages_bracket_1_entry` passes. |
| R1-F4.9 | `another_packages_target_of_the_same_name_keeps_the_readers_whole_binary_lead` preserves the reader's binary despite the collision. |
| R1-F4.10 | Report topic page assigns reached tests to their own package and binary leads to the reader's target. |
| R1-F5.1 | Seven-layout document test: name-form module includes changed declarations in child files. |
| R1-F5.2 | Same test: `lib.rs#api` file-form module covers those children. |
| R1-F5.3 | `a_removed_module_file_keeps_its_impact_from_the_base` checks both retained and removed module headers. |
| R1-F5.4 | Layout and ambiguity tests check authored qualified names and code-span leads. |
| R1-F5.5 | Inline-module layout control passes. |
| R1-F5.6 | Direct child and standalone path controls in the layout test pass; sibling/unmounted files are excluded. |
| R1-F5.7 | `a_child_removed_from_a_surviving_inline_module_is_covered` checks the base-side arm. |
| R1-F5.8 | Layout and module-route tests cover nested modules, `mod.rs`, `#[path]`, and an inline outer module. |
| R1-F5.9 | `a_file_mounted_by_two_crates_declares_each_item_once`: item is unique, module name is ambiguous. |
| R1-F5.10 | `unchanged_children_of_a_removed_module_header_are_not_reported` excludes unedited child declarations. |
| R1-F5.11 | `public_names_leave_out_a_spelling_another_module_file_may_answer` rejects ambiguous suggestions. |
| R1-F5.12 | Report topic page's “Modules and their files” section states cross-file coverage and qualification. |
| R1-F5.13 | `a_raw_module_name_covers_and_qualifies` and the route-layout test cover raw identifiers. |
| R1-F6.1 | `a_use_of_a_changed_signature_without_a_test_is_left_for_review`: use retained without a selector. |
| R1-F6.2 | `a_use_of_a_removed_export_is_kept_and_marked_dangling`: surviving use is retained and marked dangling. |
| R1-F6.3 | `a_use_of_a_redirected_alias_is_kept_and_still_resolves`: alias redirect retains a nondangling use. |
| R1-F6.4 | `a_test_that_uses_a_redirected_alias_is_proposed`: trusted-selector control passes. |
| R1-F6.5 | `an_unplaced_test_is_shown_once_and_needs_review`: evidence is retained once, with its placement reason. |
| R1-F6.6 | Covered/unchanged and declared-but-unused tests distinguish covered full runs, unchanged interfaces and absent uses. |
| R1-F6.7 | Removed-alias, narrowed-export and private-module tests preserve dangling uses. |
| R1-F6.8 | `a_consumer_of_an_embedding_reader_without_a_test_is_left_for_review` and Tree Hugger's reader-use test pass. |
| R1-F6.9 | Incomplete-search, name-only-use and ownerless-use-gap tests preserve uncertainty. |
| R1-F6.10 | `a_seam_changed_only_by_a_test_or_golden_file_leaves_the_consumers_for_review` and both standalone CLI controls pass. Mixed-trigger siblings are R2-F1. |
| R1-F6.11 | `a_use_of_a_body_edited_function_is_no_use_of_the_changed_interface` preserves the interface/body distinction. |
| R1-F6.12 | Public-method signature and trait-method tests raise interface triggers; removed/narrowed-method tests preserve dangling uses. |
| R1-F6.13 | `consumers_of_a_package_that_embeds_another_owners_file_are_searched` retains the embedding provider's consumer. |
| R1-F6.14 | `an_entry_without_a_candidate_shows_each_use_of_the_changed_interface` passes in Claudine's renderer tests. |
| R1-F6.15 | Report topic page's bracket table and `no_trusted_selector` explanation describe retained manual-review entries. |
| R1-F6.16 | `the_export_delta_names_the_public_members_of_exported_types`, removed-variant and public-field tests cover fields, variants and trait-associated items. |
| R1-F6.17 | Private-type/same-name and private-method controls avoid false public-interface triggers; name-only uses stay leads. |
| R1-F6.18 | Code includes build-input-affected owners when enumerating provider/dependent evidence. Direct workspace-dependency CLI reproduction yields full `kit` plus `app` skipped as `seam_unchanged`; a build-only change does not invent an interface trigger. No dedicated test of that exact consumer setup was found; this instance was verified by the direct run. |

## Verification and test rigor

The review changes only its output, the previous review's `next` link, and
verified-false implementation-log statements. It changes no production code,
tests, spec, plan, or generated artifacts. Existing worktree changes were
preserved. No formatting command or repository commit was run.

All executed tests below ran on Linux through the canonical recipes. Each
slice selected fewer than 200 tests; every selected test completed below five
seconds. The report's terminal test ran in headless tmux and took 0.315 seconds.

| Command/scope | Result | Requirement and verification level |
| --- | --- | --- |
| Claudine `just test-slice 'test(/^commands::blast_radius::/) \| test(/^blast_radius_command::/)'` | 67 passed | **L1:** allocation/listing validation, CLI flags/exits, exact selectors, redirected output, CLI/expression parity, consumer package attribution and report rendering assertions. |
| Darkmatter report/bracket slice (`blast_radius_brackets`, `blast_radius_report`) | 48 passed | **L1:** three brackets, changed inputs, retained uses, interface triggers, versioned report and coverage. |
| Darkmatter document/symbol/expression/editor slice (`blast_radius::`, expression `blast_radius::`, `symbol_suggestions::`) | 68 passed | **L1:** document impact and diagnostics, published queries, permission re-admission, scope/freshness/work counters, cold and warm editor protocol behavior, source and permission refresh. |
| Tree Hugger inventory/publication/module-route/witness/repository slice | 42 passed | **L1:** source-free stored decoding, atomic visibility/rollback/supersession, exports/members, module routes, helper-to-test witnesses and source capture. |
| Darkmatter event/function/additive/refresh-state/observation slice | 45 passed | **L1:** error codes/details, effectful versus passive calls, registered additive schema wiring, refresh state and indexed observations. |
| Darkmatter refresh-state/indexed-observation diagnostic slice | 14 passed | **L1:** subset of the previous checks, independently confirms refresh-state and permission/invalidation assertions. |
| Darkmatter `a_changed_source_is_offered_to_the_first_command_past_the_bound` slice | 1 passed | **L1:** a new schema-slot session offers an edited source's name after the advisory publication expires. |
| Tree Hugger dependency/read/grammar/Cargo-target slice | 46 passed | **L1:** dependency-field validation, renamed/inherited edges, recognized and omitted read forms, grammar tiers and target placement controls. |
| Claudine `just test-l2 level2_blast_radius_report_is_styled_in_tmux` | 1 passed; Claudine generator selected 0 tests | **L2:** actual terminal title/heading/diagnostic styling, section order, displayed selector and partial-coverage text. |
| Root `just check-tier-coverage tree-hugger darkmatter claudine` | 0 stranded tests | Declared consolidated targets, enabled test features and live tier recipes agree. |
| Direct shipped CLI reproductions in temporary committed workspaces | Mixed-trigger omissions reproduced; negative and retained-consumer controls checked | **L1:** verifies the newly reported behavior through the actual command, without compiling or executing fixture tests. |

The consolidated L1 module declarations and Cargo target/feature declarations
were checked alongside the actual listings. Internal prompt files are inspected
as workflow documentation, not read by a normal-suite test. No keypress, mouse,
paste, or other terminal-input behavior is introduced by this feature, so no
Level-3 evidence is required. Editor protocol tests prove server suggestions;
they do not claim to prove a particular editor client's completion UI. No new
cross-OS result or large-repository timing is claimed or required for readiness.

### Input robustness matrix

Default outcome: malformed load-bearing data must produce a located error or
scoped coverage limitation, rather than silently supplying an empty answer.
That does not imply that the read-only report command fails entirely: the spec
requires exit 0 when it can publish a partial report with findings.

The existing, explicit exceptions remain: absent dependency tables mean no
edges; optional Cargo settings use their declared defaults; absent or null
`blast-radius` declares no entries; `[]` is an active no-op; skipped nextest
suites may omit test cases; empty or failed suggestions leave an ordinary string.
The shared expression binder's existing scalar-to-string conversion was already
reviewed in iteration 1 and is not reopened.

| Validator/loader | Field and document checks verified |
| --- | --- |
| Nextest JSON loader and consumed-field validators | Frozen real-nextest control; absent/null distinctions; wrong whole map/scalar and one/all elements; empty listed suite; skipped-suite omission; duplicate consumed keys; trailing/malformed JSON; Unicode escapes and identity conflicts. Tests assert typed reasons/locations and that invalid listings run no test. CLI positive selection proves listing wiring. |
| Cargo manifest dependency/target validators and TOML loader | Existing controls and invalid dependency shapes, inherited and renamed dependencies, target settings and location-bearing failures; the dependency/read/target slice passes. TOML has no null literal; no invented null cell is needed. |
| Cargo lockfile TOML reader | Public strict reader, real Cargo fixture and its 11 existing tests inspected: omitted array, duplicate keys/records, trailing garbage, invalid UTF-8, missing fields, wrong scalars and wrong collection elements. The prior review's executed evidence is retained; this review did not rerun the Sniff area. |
| Authored frontmatter YAML | Document tests cover missing/null/empty controls, wrong list/element shapes, empty names, item locations, duplicate-key diagnostics, and missing/ambiguous/outdated/uncheckable results through document inspection. Markdown path/name grammar is reviewed separately from configuration shape. |
| Registered schema and function arguments | Additive schema tests and CLI/expression parity preserve host ownership and ordinary-string fallback; expression tests reject unusable query/options and explicit null where it is not a default. |
| New scope inventory reader | It reads typed internal cache records, rather than a new user configuration format. Missing/unpublished/empty scopes, missing analysis, damaged or insufficient stored records, foreign database, cancellation and failed publication are checked through cache/query results. |

Searched these paths for load-bearing `#[serde(default)]`, `Option<T>`,
`filter_map`, `.ok()` and `unwrap_or_default()`. The nextest reader uses explicit
required-field checks. Authored YAML inspects the value before projecting it;
invalid list elements become located findings. The new inventory path marks
damaged or uncovered files unusable rather than treating their declarations as
an empty collection. No additional input-shape defect was established.

### Reported slow tests

No executed test in this review reached five seconds. The following are
**historical reports**, not new measurements or readiness findings. Incomplete
names, after figures, or optimization records are stated as evidence limits;
they are not converted into claims that an attempt succeeded.

| Previously reported test/group | OS | Recorded timing and attempts |
| --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | Linux | 16.6 s in package, 13.8 s alone; measured/diagnosed, no paired speed-change result recorded. |
| `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::start::matching` | Linux | 13.5 s in package, 10.3 s alone; same measurement limitation. |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | Linux | 12.4 s in package, 10.2 s alone; same measurement limitation. |
| `task_input_precedence::a_task_file_with_decides_without_a_setter` | Linux | 9.8 s in package, 9.3 s alone; same measurement limitation. |
| DMLS registration/startup/editor group listed in review 1 | Linux | Earlier 37–41 tests at 5.0–8.0 s; later 52–56 without complete names. Examples: `a_misplaced_group_when_stays_unknown` 7.1 s package/5.2 s alone; `task_guards_root_literal` 6.6/5.2; `reads::inline_sequence` 7.9/5.8. Registration preparation diagnosed and stale artifacts repaired; paired remaining-test before/after figures absent. |
| `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | Windows | 5.27 s narrowed, later 6.1 s package, earlier 6.2 s; no speed change recorded. |
| Three `user_event_catalog` source/template/catalog tests listed in review 1 | Windows | 7.5, 6.3 and 5.9 s in package; uncached catalog parsing diagnosed; alone/after pairs absent. |
| Earlier spawn-heavy CLI group | Linux/macOS/Windows/WSL2 | Reported aggregate counts 1,079/729/2,501/2,033; complete names, per-test times and attempt pairs absent. |
| Earlier other WSL2 suites | WSL2 | Darkmatter CLI 4 and DMLS 120 slow tests; complete names/timing pairs absent. |
| First repair's remaining groups | Linux | Repair reports 959 Claudine and 50 Darkmatter tests at or above five seconds during concurrent suites. It calls them pre-existing and says Darkmatter cases are under five seconds on a quiet host; no complete per-test names or before/after measurements are supplied. This review does not independently substantiate that quiet-host claim. |

The Tree Hugger Windows fixture matrices previously split into independent tests
were reported at 1.9–4.3 seconds in their package run after the change; they are
not outstanding slow tests. No new slow-test repair was necessary in this review.

## Implementation-record corrections

Corrected statements in `implementation-log.md` in place, with dated
2026-12-18 notes and verification evidence:

- whole-family allocation now fills the budget with exact cases;
- the CLI uses `--document-root`, including its synopsis;
- symbol queries read a published scope inventory, with a separate refresh;
- publication is atomic and deletion can publish without new analysis;
- the old 1.3–2.6 second warm-query measurements describe the pre-repair
  file-walking adapter, not the current publication reader.

Historical measurements and phase history were retained and qualified where
necessary. These factual corrections are neither findings nor human-review
items. The previous review's implementation claims remain unchanged; only its
`next` link was added. The specification was not edited.

## Repair

> **started at:** 2026-12-18T03:32:01-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | A searchable change hides dependent review required by a simultaneous test or golden-file change. **Class:** one piece of positive or searchable evidence about a package's changed interface is taken as proof that no uncertainty about that interface is left, so a dependent leaves the report. **Scan:** every `any`/`all`/`else if`/discarded flag on evidence or coverage in `blast_radius/`, the Tree Hugger facts that feed it, and Claudine's consumers; each suspect then run through the built CLI (33 fixtures) | fixed | All 38 child rows closed: 26 fixed, 12 clean. The fixture sweep rerun on the rebuilt CLI gives the expected entry for every row it covers |
| R2-F1.1 | Signature + golden file, app uses neither: keep app `needs_review/evidence_incomplete` | fixed | `blast_radius_brackets` `a_searchable_change_does_not_hide_a_changed_test_or_golden_file` (failed before the fix) |
| R2-F1.2 | Signature + integration test: keep app for review | fixed | `blast_radius_brackets` `a_searchable_change_does_not_hide_a_changed_test_or_golden_file` (failed before the fix) |
| R2-F1.3 | Alias redirect + golden file: keep app for review | fixed | `blast_radius_brackets` `a_searchable_change_does_not_hide_a_changed_test_or_golden_file` (failed before the fix) |
| R2-F1.4 | Alias redirect + integration test: keep app for review | fixed | `blast_radius_brackets` `a_searchable_change_does_not_hide_a_changed_test_or_golden_file` (failed before the fix) |
| R2-F1.5 | Shipped embed + golden file: keep app for review | fixed | `blast_radius_brackets` `a_searchable_change_does_not_hide_a_changed_test_or_golden_file` (failed before the fix) |
| R2-F1.6 | Shipped embed + integration test: keep app for review | fixed | `blast_radius_brackets` `a_searchable_change_does_not_hide_a_changed_test_or_golden_file` (failed before the fix) |
| R2-F1.7 | Signature + integration test + golden file: keep app for review | fixed | `blast_radius_brackets` `every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once` |
| R2-F1.8 | Golden alone; integration test alone: app stays for review | clean | `blast_radius_brackets` `a_seam_changed_only_by_a_test_or_golden_file_leaves_the_consumers_for_review` |
| R2-F1.9 | Signature, alias or embed alone, unused: no app entry | clean | `blast_radius_brackets` `a_declared_but_unused_dependency_gets_no_entry`, `a_use_of_a_redirected_alias_is_kept_and_still_resolves`, and `idle` in `a_consumer_of_an_embedding_reader_without_a_test_is_left_for_review` |
| R2-F1.10 | Body edit + golden: only the golden trigger; app for review | clean | `blast_radius_brackets` `a_golden_file_counts_beside_a_body_edit_and_beside_another_providers_change`; it also passed before the fix |
| R2-F1.11 | One provider's golden, another's unused signature: app for review | clean | `blast_radius_brackets` `a_golden_file_counts_beside_a_body_edit_and_beside_another_providers_change`; it also passed before the fix |
| R2-F1.12 | Mixed change with app itself changed: `covered_by_full_run` | clean | `blast_radius_brackets` `every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once`; same result from the built CLI before the fix, in the review |
| R2-F1.13 | Mixed change, app uses the changed API without a test: `no_trusted_selector`, one use | clean | `blast_radius_brackets` `every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once`; same result from the built CLI before the fix, in the review |
| R2-F1.14 | Mixed change, an app test reaches the changed API: `proposed`, one candidate | clean | `blast_radius_brackets` `every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once`; same result from the built CLI before the fix, in the review |
| R2-F1.15 | Both trigger kinds listed on the provider's full run | clean | `blast_radius_brackets` `every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once` and the test of .1–.6 compare the whole trigger list |
| R2-F1.16 | `seam()` discards its own "inspection incomplete" result once any trigger exists. Limited export view (glob re-export, item macro) + an unused signature: app absent, expected for review | fixed | `blast_radius_brackets` `a_change_found_by_an_incomplete_inspection_leaves_the_consumers_for_review`. `Seam` now carries `incomplete` beside the decision. Cost, accepted under "errs toward running dependents": a package with a glob re-export leaves its consumers for review on any interface change, as it already did when its seam was `undetermined` |
| R2-F1.17 | Same site, a changed file in a grammar this build lacks (`.java`) + an unused signature: app absent, though the `.java` edit alone leaves it for review | fixed | `blast_radius_brackets` `a_change_found_by_an_incomplete_inspection_leaves_the_consumers_for_review` |
| R2-F1.18 | Same site, a source that did not parse at the base + an unused signature, and the parse repair alone adding an export: app absent, expected for review | fixed | `blast_radius_brackets` `a_change_found_by_an_incomplete_inspection_leaves_the_consumers_for_review` |
| R2-F1.19 | Same site, a current parse error + an added alias (which starts no search): app absent, expected for review | fixed | `blast_radius_brackets` `a_change_found_by_an_incomplete_inspection_leaves_the_consumers_for_review` |
| R2-F1.20 | The gate that follows a changed declaration into consumers asks only whether the seam is `undetermined`: with a second, exported change, a real use of `inner::stable` (exported by a glob) disappears. Expected: entry kept with that use, as without the second change | fixed | `blast_radius_brackets` `a_use_of_a_possibly_exported_declaration_is_shown_beside_a_proven_change`. Certainty is now decided per change, so a test reached only through a possible interface change never makes the entry `proposed` |
| R2-F1.21 | A changed-input run that selects a test of an embed edit suppresses the review a golden file of the same package requires. Expected: the `changed_input` run and a bracket 3 review | fixed | `blast_radius_brackets` `a_changed_input_run_does_not_replace_the_review_a_golden_file_needs` |
| R2-F1.22 | Same site, the golden file is another provider's | fixed | `blast_radius_brackets` `a_changed_input_run_does_not_replace_the_review_a_golden_file_needs` |
| R2-F1.23 | A removed embedding declaration is taken as "covered by its removal": a private `const` removed with its file, `render()` body edited, app calls `render()`: app absent, expected for review | fixed | `blast_radius_brackets` `an_embed_whose_reader_cannot_be_followed_leaves_the_consumers_for_review`. **Decision:** every embed whose reader is gone leaves consumers for review, including an unused public one. Alternative: keep the exemption for exported readers. Rejected because a removed public constant's text can also have reached consumers through another function, which is the same loss |
| R2-F1.24 | Same site, a surviving reader with two `#[cfg]` twins is reported as removed by Tree Hugger: app absent, expected for review | fixed | `blast_radius_brackets` `an_embed_whose_reader_cannot_be_followed_leaves_the_consumers_for_review`; `blast_radius_witnesses` `a_base_reader_is_removed_only_when_no_declaration_keeps_its_name` |
| R2-F1.25 | Golden trigger reads only a moved file's new path: a golden moved out of its folder gives `seam_unchanged`, though deleting it alone gives a trigger. Expected: `golden_input`, app for review | fixed | `blast_radius_brackets` `a_golden_file_or_integration_test_moved_away_still_changes_the_seam` |
| R2-F1.26 | Same site, an integration test moved out of `tests/` (also to a non-Rust name): expected `integration_test`, app for review | fixed | `blast_radius_brackets` `a_golden_file_or_integration_test_moved_away_still_changes_the_seam` |
| R2-F1.27 | An embedding reader counts as fully searched although uses in its own package were found by name only (a private method called on a value), so the public caller is never reached: app absent, expected for review | fixed | `blast_radius_brackets` `an_embed_reached_by_name_only_in_its_own_package_leaves_the_consumers_for_review`; `blast_radius_witnesses` `a_reader_used_by_name_only_or_outside_a_declaration_has_uncertain_callers` and `a_use_by_name_only_from_an_integration_test_leaves_the_callers_certain`. New fact `ReadEvidence::callers_uncertain` |
| R2-F1.28 | An embed in a file whose module route is unproven (`#[cfg_attr(…, path)]`) raises neither a trigger nor `undetermined`: app `seam_unchanged`, expected `undetermined` and for review | fixed | `blast_radius_brackets` `an_embed_in_a_module_of_uncertain_route_leaves_the_seam_undetermined`; `blast_radius_witnesses` `an_embed_may_ship_when_only_an_unproven_route_compiles_its_file_into_the_product`; `blast_radius_witnesses` `a_package_that_may_ship_another_owners_file_is_listed_with_its_dependents`. New fact `may_ship` |
| R2-F1.29 | Same site, such a file also mounted by a test target: the proven test read hides the possible shipped embed | fixed | `blast_radius_brackets` `an_embed_in_a_module_of_uncertain_route_leaves_the_seam_undetermined`; `blast_radius_witnesses` `an_embed_may_ship_when_only_an_unproven_route_compiles_its_file_into_the_product` |
| R2-F1.30 | `refine_workspace_inputs` clears a member whose current manifest could not be read when its base manifest does not inherit the changed dependency; its own documentation keeps it for review | fixed | `blast_radius_witnesses` `a_member_whose_current_manifest_is_refused_is_cleared_by_nothing_in_its_base_manifest` |
| R2-F1.31 | A file embedded by no crate (an unmounted source) changes: `seam_unchanged`, no review added | clean | Orphan case in the tests of .28: `may_ship` is false and the seam `unchanged` |
| R2-F1.32 | An added alias while an app source does not parse: no entry | clean | The name did not exist at the base, so no unchanged source can use it, and a changed consumer runs in full. An alias that replaces or redirects a name is searched: the built CLI leaves app for review |
| R2-F1.33 | Other aggregates: `unsearched`, `.all` across providers, `undetermined` providers, `full_run_set`, `input_key`, `changed_input` status, build-input review, document coverage, Claudine slice allocation and rendering | clean | Read site by site. `unsearched` counts every limit except the two documented exclusions; `.all` and `undetermined` span all providers; `full_run_set`, `input_key` and the build-input review only add entries; a `proposed` changed-input run still lists its unplaced tests; document coverage writes one record per reason; the slice allocator reports each absent, unavailable and overflow case. Rendering was not clean: .37 |
| R2-F1.34 | `darkmatter/docs/topics/blast-radius-report.md` says when a consumer gets no entry and when a search is incomplete; `tree-hugger/docs/` describes the read facts. Both must match the repaired rules | fixed | Both areas' pages updated, with an example of the mixed case; `claudine/docs/topics/blast-radius.md` for .37; Tree Hugger repo skill |
| R2-F1.35 | Found late: an embedding reader usable without its name being written (a trait implementation's method, a module holding an item macro, a `#[macro_export]` macro): app absent, expected for review | fixed | `blast_radius_brackets` the test of .27; `blast_radius_witnesses` `a_reader_used_by_name_only_or_outside_a_declaration_has_uncertain_callers` |
| R2-F1.36 | Found late: an unchanged source that cannot be read may hold the embed of the changed file: `seam_unchanged`, expected `undetermined` | fixed | `blast_radius_brackets` `an_unreadable_source_may_hide_an_embed` |
| R2-F1.37 | Found late: the terminal report omits every use that no test reaches as soon as the entry has one candidate, although the JSON lists it | fixed | `commands::blast_radius::render` `an_entry_shows_each_use_no_candidate_covers_after_its_candidates` |
| R2-F1.38 | Found late: `include_str!` written inside an attribute is not seen as a read | clean | A documented limit of the read rules (`tree-hugger/docs/input-reads.md`); the spec asks for the planner's spellings and omissions |

> **inventory complete:** 35 rows

### Outcome

**Complete**, after 4 h 41 min (started 2026-12-18T03:32:01-08:00).

- **Findings:** total 1 = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Its 38 children: 26 fixed, 12 clean. Nothing is open.
- **Linux:** `just test` passed in `tree-hugger` (7,497), `darkmatter` (21,951), and `claudine` (18,330); `just lint` passed in all three; `just check-tier-coverage tree-hugger darkmatter claudine` found no stranded test. An earlier `claudine` run failed 6 `dry_run_launch_values::raw_hints` tests while its lint was building beside it; they passed alone and in the full rerun. The likely cause is that the lint replaced the test build of the binary; this was not proven.
- **L2 (Linux):** only `level2_blast_radius_report_is_styled_in_tmux` was run, for the changed report text; passed.
- **Cross-OS** (report text with paths changed; more than three packages affected): the full L1 suites of `tree-hugger`, `tree-hugger-cli`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, and `claudine-cli` passed on macOS, WSL2, and native Windows, with no failing test. Three legs were rerun for reasons outside the tests: Windows ran out of paging memory while compiling `darkmatter`, the WSL2 disk filled while archiving `claudine-cli`, and one Windows `tree-hugger-cli` leg was interrupted.

#### Slow tests

Fixed: two tests of this repair built one Git repository per case in turn. The cases now run at once. In the package run:

| Test (`blast_radius_witnesses`) | Windows | Linux |
| --- | --- | --- |
| `an_embed_may_ship_when_only_an_unproven_route_compiles_its_file_into_the_product` | 12.1 s → 1.5 s | 0.63 s → 0.17 s (slice) |
| `a_reader_used_by_name_only_or_outside_a_declaration_has_uncertain_callers` | 11.8 s → 1.6 s | 0.84 s → 0.27 s (slice) |

The first Windows run also overlapped a WSL2 leg on the same machine, so part of that gain is the quieter rig. No `tree-hugger` test is slow on any OS now.

Still at or above 5 s in a package run, all in code this repair did not change. Times are unchanged, because nothing was changed for them. Given as tests ≥ 5 s / of those ≥ 10 s / worst time; the tests are too many to name here, and each host's `~/.rusty-biscuit/test-timings/` file names every one.

| Package | Linux | macOS | WSL2 | Windows | Slowest test |
| --- | --- | --- | --- | --- | --- |
| `darkmatter` | 4 / 0 / 7.1 s | none | 55 / 9 / 15.5 s | 2 / 0 / 7.6 s | `user_event_catalog::every_template_refuses_an_unread_detail_declaration` |
| `darkmatter-cli` | 5 / 0 / 9.7 s | none | 5 / 0 / 9.4 s | 5 / 1 / 10.2 s | `claudine_schema_bundle::md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` (3.9 s alone on Linux) |
| `darkmatter-lsp` | 101 / 37 / 15.1 s | 35 / 0 / 6.5 s | 99 / 35 / 14.0 s | 88 / 23 / 13.6 s | `registered_error_codes::container_events::reads::task_file` (6.5 s alone on Linux) |
| `claudine` | 247 / 7 / 11.8 s | 9 / 0 / 6.5 s | 30 / 1 / 10.8 s | 35 / 0 / 8.7 s | `composition::sequence::preflight::prepared_shell_values_tests::an_isolated_value_binds_in_its_own_document_on_every_route` (2.3 s alone on Linux) |
| `claudine-cli` | 1,293 / 70 / 20.2 s | 791 / 0 / 9.3 s | 1,949 / 382 / 34.6 s | 2,385 / 563 / 24.6 s | `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` (WSL2); `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` (elsewhere) |

- **Alone on Linux**, only seven were measured. Besides those above: `claudine_task_guards::task_guards_leave_data_when_untyped` 6.0 s, `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations` 5.6 s, `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::initialize::matching` 10.2 s, and `dry_run_body_mode::admitted_standalone_task_group_registers` 10.2 s.
- **Where the time goes**, from one profiled `claudine sequence --dry-run` of a task file with a group: about 2.6 s of 4.7 s compiles the default plans of two 1.2 MB schemas (`simplified-schema/lib/src/defaults.rs`), one location per path through their unions (79,395 and 121,346 locations). Whether the `darkmatter-lsp` tests share this cause was not checked.
- **Attempt 1** (a prototype outside the repository, not adopted): skipping every location that reaches no `default` cut those two compiles from 0.94 s to 0.82 s and from 1.37 s to 1.07 s, too little to justify changing how defaults are chosen. No second attempt was made: a real gain needs locations compiled on demand, a redesign of that module.
- **Next action:** decide whether that redesign is worth a fix of its own in `simplified-schema`.
