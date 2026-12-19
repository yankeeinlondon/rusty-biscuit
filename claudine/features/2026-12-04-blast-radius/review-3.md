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
created: "2026-12-18T08:13:14-08:00"
spec: 2026-12-04-blast-radius/spec.md
implemented: false
description: "A **feature** review of `2026-12-04-blast-radius/spec.md`"
feature: 2026-12-04-blast-radius/review-3.md
previous: 2026-12-04-blast-radius/review-2.md
---

# Review 3: repository blast radius

The feature is **production ready** under the specification's contract. R2-F1
is verified fixed across all 38 required instances in the previous repair
ledger. No remaining defect or new finding was established. The six findings
closed by review 2 remain fixed; there is no partial repair or newly found
sibling to carry forward.

Read the specification, previous reviews and repair ledgers, relevant
implementation-log and plan sections, and the report, document, symbol,
reference, selection, editor, diagnostic, and registration implementations and
tests. Neither earlier review contains author rulings under `## Human rulings`.
The previously accepted scope-inventory implementation and documented static
analysis limits are not reopened. No decision needs an author response.

## Previous Finding Verification

The repair's dispositions were checked against code, assertions, executed
regressions, and independent command runs. A `clean` disposition in that ledger
is a required control, not an exemption from verification.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1 — A searchable change hides dependent review required by a simultaneous test or golden-file change | R2-F1.1–R2-F1.38, including the additions made during repair | **verified fixed** | Every child is accounted for below. The public-report regressions, Tree Hugger fact regressions, and Claudine renderer tests pass. Independent shipped-command runs retain review entries for all six mixed-trigger pairs and the three-trigger case. | Nothing. No partial repair or new sibling was found. |

No finding from review 1 was still open after review 2. Its closed findings
were also checked for regression in this review:

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Slice allocation discards cases that fit the remaining budget | R1-F1.1–R1-F1.8 | **verified fixed** | Claudine's selection tests exercise a 214-case family and whole binary, two 130-case areas, exact cases, overlapping selectors, identity, filter packing, and cutoff rank. Exact cases are deduplicated before one global cut. The command guide and workflow prompt describe partial families. | Nothing. |
| R1-F2 — Symbol queries still enumerate and hash source files instead of querying a symbol index | R1-F2.1–R1-F2.18 | **verified fixed** | Published-scope expression tests assert zero source listings/reads for warm advisory and editor answers. Current queries refresh separately. Inventory/store tests verify atomic publication, rollback, supersession, empty scopes, damaged records, and freshness. Permission and editor protocol tests pass. | Nothing. The separately planned database layout is not required by this repair. |
| R1-F3 — The specified document-root option is rejected | R1-F3.1–R1-F3.5 | **verified fixed** | Both command forms use shared `ReportArgs` with repeated `--document-root`; clap and shipped-command tests cover roots, conflicts, and empty selection. Completion expectations and canonical command documentation agree. | Nothing. |
| R1-F4 — File-read witnesses put consumer tests under the reader's package | R1-F4.1–R1-F4.10 | **verified fixed** | Public-report and witness tests cover embeds, transclusions, runtime/direct reads, changed consumers, ordinary references, and target-name collisions. Candidates use the test's package; whole-binary leads use the reading target's package. Shipped selection regressions pass. | Nothing. |
| R1-F5 — Declared module impact omits declarations in separate Rust module files | R1-F5.1–R1-F5.13 | **verified fixed** | Document tests exercise module-name and file forms, both comparison sides, qualified names, inline/direct controls, alternate layouts, multiple mounts, unchanged children, ambiguous suggestions, and raw identifiers. The module-route implementation supplies current/base coverage without inventing declaration edits. | Nothing. |
| R1-F6 — Proven consumers disappear when their tests cannot be narrowed | R1-F6.1–R1-F6.18 | **verified fixed** | Bracket, witness, export/member, and renderer regressions retain proven uses and incomplete searches, distinguish body-only edits, and exclude full runs already proposed. R2-F1's previously missed mixed cases now pass as well. | Nothing. |

### R2-F1 required-instance evidence

Test names in this table are names in the relevant package's executed L1
suite. The report tests are in Darkmatter's
`lib/tests/l1/blast_radius_brackets.rs`; the source-fact tests are in Tree
Hugger's `lib/tests/l1/blast_radius_witnesses.rs`. These are in-process public
API checks over committed temporary Cargo-workspace fixtures, so they exercise
the input and report decisions without building fixture programs.

| Child ID | Required instance | Verified evidence and result |
| --- | --- | --- |
| R2-F1.1 | Signature plus golden file | `a_searchable_change_does_not_hide_a_changed_test_or_golden_file` retains the unused dependent as `needs_review/evidence_incomplete`; independent CLI run agrees. |
| R2-F1.2 | Signature plus existing integration test | Same public-report test and independent CLI run retain the dependent. |
| R2-F1.3 | Alias redirect plus golden file | Same test covers the alias pair; CLI retains the dependent. |
| R2-F1.4 | Alias redirect plus existing integration test | Same test covers the alias pair; CLI retains the dependent. |
| R2-F1.5 | Shipped embed plus golden file | Same test covers the embed pair; CLI retains the dependent. |
| R2-F1.6 | Shipped embed plus existing integration test | Same test covers the embed pair; CLI retains the dependent. |
| R2-F1.7 | Signature, integration test, and golden file together | `every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once` asserts all three triggers and one retained dependent; independent CLI run agrees. |
| R2-F1.8 | Standalone golden/integration controls | `a_seam_changed_only_by_a_test_or_golden_file_leaves_the_consumers_for_review` passes; CLI retains each standalone dependent. |
| R2-F1.9 | Unused searchable changes alone | Signature, alias, and embed controls in the independent CLI fixture produce no dependent entry. The report regressions preserve this distinction. |
| R2-F1.10 | Body edit plus golden file | `a_golden_file_counts_beside_a_body_edit_and_beside_another_providers_change` asserts only the golden trigger and retains the dependent. |
| R2-F1.11 | Uncertainty from a different provider | The same test changes one provider's golden file and another's signature; dependent review remains. |
| R2-F1.12 | Dependent already scheduled in full | `every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once` asserts `covered_by_full_run`. |
| R2-F1.13 | Proven use with no test | Same test retains `no_trusted_selector` and the use. |
| R2-F1.14 | Proven use reached by a test | Same test retains the proposed dependent candidate. |
| R2-F1.15 | Trigger producer retains both reasons | The mixed-pair and three-trigger tests compare the trigger lists, not just consumer presence. |
| R2-F1.16 | Limited export inspection beside a signature change | `a_change_found_by_an_incomplete_inspection_leaves_the_consumers_for_review` covers glob exports and item macros; incomplete inspection survives the positive trigger. |
| R2-F1.17 | Unavailable grammar beside a signature change | The same test retains review for the Java edit alone and with the Rust signature change. |
| R2-F1.18 | Base parse failure repaired beside another change | The same test retains review for the repaired source alone and with the signature change. |
| R2-F1.19 | Current parse failure plus added alias | The same test retains review; a positive alias trigger does not clear the failed inspection. |
| R2-F1.20 | Possibly exported declaration beside a proven change | `a_use_of_a_possibly_exported_declaration_is_shown_beside_a_proven_change` retains the use and the test lead without treating uncertain interface membership as proven. |
| R2-F1.21 | Changed-input selection plus same provider's golden file | `a_changed_input_run_does_not_replace_the_review_a_golden_file_needs` retains both the changed-input run and dependent review. |
| R2-F1.22 | Changed-input selection plus another provider's golden file | The same test retains both entries across providers. |
| R2-F1.23 | Removed private embedding reader | `an_embed_whose_reader_cannot_be_followed_leaves_the_consumers_for_review` retains dependent review when the reader and input disappear. `embeds_unsearched` no longer exempts an unfollowed removed reader. |
| R2-F1.24 | Surviving conditional twins | The same report test and `a_base_reader_is_removed_only_when_no_declaration_keeps_its_name` preserve the distinction between ambiguous identity and actual removal. |
| R2-F1.25 | Golden file moved out of its directory or package | `a_golden_file_or_integration_test_moved_away_still_changes_the_seam` checks both sides, including another owner's destination and a rename within the golden directory. |
| R2-F1.26 | Integration test moved out of `tests/` | The same test covers an example destination and a non-Rust destination; the old test path remains a trigger. |
| R2-F1.27 | Name-only internal callers of an embed | `an_embed_reached_by_name_only_in_its_own_package_leaves_the_consumers_for_review` and the source-fact uncertainty/control tests retain review for an unwritten receiver type and preserve the proven typed control. |
| R2-F1.28 | Potentially shipped embed under an uncertain module route | `an_embed_in_a_module_of_uncertain_route_leaves_the_seam_undetermined`, `an_embed_may_ship_when_only_an_unproven_route_compiles_its_file_into_the_product`, and `a_package_that_may_ship_another_owners_file_is_listed_with_its_dependents` retain provider/full-run and dependent evidence. |
| R2-F1.29 | Same uncertain route also mounted by a test | The report and fact tests above preserve `may_ship` alongside the proven test read. |
| R2-F1.30 | Refused current manifest during workspace-input refinement | `a_member_whose_current_manifest_is_refused_is_cleared_by_nothing_in_its_base_manifest` keeps the member for review unless the base positively establishes that it is affected. |
| R2-F1.31 | Unmounted source control | The orphan controls in the report and fact tests leave the interface unchanged and do not invent a shipped embed. |
| R2-F1.32 | Added alias while consumer source is unparseable | An added alias has no base name to search. Unchanged code cannot have used that newly introduced name; a changed consumer already runs in full. Redirected/removed aliases are separately searched and retain dangling or surviving uses in the executed alias tests. This control remains clean. |
| R2-F1.33 | Other aggregation/projection consumers | Checked `unsearched`, `damaged`, all-provider completeness, per-change certainty, `full_run_set`, `input_key`, changed-input status, build-input review, document coverage, and slice allocation. Incomplete inspection is retained independently of positive triggers; full-run exclusion remains explicit. The renderer's separate defect is checked in .37. |
| R2-F1.34 | Documentation and skill agreement | Darkmatter's report page explains mixed triggers and incomplete searches; Tree Hugger's input-read/repository-facts pages explain uncertain callers and possible shipment; Claudine's command page describes uncovered uses. Relevant repo skills match these rules. |
| R2-F1.35 | Implicit uses of embedding readers | `a_reader_used_by_name_only_or_outside_a_declaration_has_uncertain_callers` checks trait implementations, their helpers, item macros, enclosing modules, exported macros, and private/direct/test controls. The report test also checks `Display` dispatch without a written method call. |
| R2-F1.36 | Unreadable unchanged source may hold an embed | `an_unreadable_source_may_hide_an_embed` refuses the embedding source through the public observer and retains dependent review. |
| R2-F1.37 | Human report drops uncovered uses beside candidates | Claudine's `an_entry_shows_each_use_no_candidate_covers_after_its_candidates` passes. `entry_lines` appends uncovered uses independently of candidate count. Plain-output and real-terminal captures also pass. |
| R2-F1.38 | `include_str!` inside an attribute | The stated input-read contract deliberately excludes attributes, matching the specification's bounded static-read rules. No expanded attribute-reading requirement is introduced. |

The key repair is in Darkmatter's
[brackets.rs](darkmatter/lib/src/blast_radius/brackets.rs): `Seam` retains
inspection completeness independently of its changed/unchanged decision, and
`searchable` checks every trigger. Per-change evidence still determines which
uses and tests can be trusted. Tree Hugger supplies the separate
`callers_uncertain` and `may_ship` facts rather than letting a positive test
placement erase uncertainty about shipped code.

## Unblocked Findings

None.

## Blocked Findings

None. No finding waits on an author decision.

## Recurrence

No open finding repeats an earlier class. The consumer-omission class reported
in reviews 1 and 2 is closed for every required instance above. This review
found no additional sibling or repair regression, so `recurrence` is false.

## Specification and verification coverage

The evidence below is local Linux evidence from this review, not a repetition
of the repair's claimed full-suite or cross-OS results. No production source
or test was changed, so focused review checks were used instead of another
full-area gate. Every selected L1 test completed below five seconds.

| Executed check | Result | User-facing requirements and verification level |
| --- | --- | --- |
| Darkmatter `just test-slice 'test(blast_radius_brackets) \| test(blast_radius_report) \| test(blast_radius_functions) \| test(blast_radius_events) \| test(blast_radius_publication)'` | 76 passed | **L1:** three brackets, interface triggers, uncertain consumers, changed inputs, report shape/coverage, expression behavior, and registered error details. |
| Tree Hugger slice selecting `blast_radius*`, `blast_depth*`, `symbols_cache::`, `cache::inventory::`, and Rust workspace-reference tests | 688 passed | **L1:** pinned/current source facts, moves/removals, renamed dependencies, re-exports, unrelated same-spelling references, target placement, helper/test witnesses, read classification, module routes, inventory queries, and cache controls. |
| Claudine `just test-slice 'test(/^commands::blast_radius::/) \| test(/^blast_radius_command::/)'` | 67 passed | **L1:** command flags/exits, CLI/expression report parity for the four required fixture states, roots, runtime expansion, one slice budget, identity collisions, absent selectors, strict listings, plain report, and uncovered uses. |
| Darkmatter slice selecting `blast_radius`, `symbol_jobs`, `symbol_suggestions`, `additive_triggers`, `claudine_schema_bundle`, and schema-slot scope tests | 190 passed | **L1:** document findings/locations and passive transclusions, symbol query/publication work counters, permissions, editor background refresh and invalidation, scoped suggestions, additive schema ownership, failed/empty suggestions, and actual `md compose` wiring. Includes tests from the first Darkmatter slice. |
| Tree Hugger cache-store, dependency-edge, manifest-loader, grammar-tier, Rust read/export slice | 199 passed | **L1:** publication transaction/rollback/supersession, malformed load-bearing manifest fields, dependency/target interpretation, grammar recognition, and read/export controls. |
| Independent `target/debug/claudine blast-radius --base head --json --no-documents` runs | 13 controls/edits passed | **L1:** clean control, three unused searchable changes, standalone golden/integration edits, all six mixed pairs, and the three-trigger case. Each comparison leaves the consumer unchanged, so a full-run entry cannot mask omission. |
| Claudine `just test-l2 level2_blast_radius_capture::` | 1 passed in 0.314 s; generator selected 0 | **L2:** headless tmux capture verifies styled title/headings/diagnostic, section order, filter text, and partial-coverage text through a real terminal. No focus change. |
| Root `just check-tier-coverage tree-hugger darkmatter claudine` | 0 stranded tests | Consolidated test declarations, enabled features, test-name tiers, and live recipes agree. |

The two larger Tree Hugger slices used explicit `BISCUIT_SLICE_MAX_TESTS`
values of 1,000 and 600 respectively. An initial broader filter was refused
before execution because it selected 2,216 tests against a 1,500 cap; it was
narrowed before the successful 688-test run. No failing test was retried.

The independent CLI fixture was reconstructed from an existing temporary
fixture's committed tree, preserving its consumer and integration test, with
one edit per input category. Its results are under
`/tmp/blast-review3-clean-triggers-pm8yy0vu/`. The durable evidence is the
fixture description and outcomes above; review conclusions do not require
those temporary files to survive. An initial copied fixture did not match the
older reproduction script's assumed consumer; that run was discarded and is
not counted as verification.

Read-only reports, expressions, static analysis, selectors, and editor protocol
results are appropriately verified at L1. The report's terminal appearance has
L2 evidence. This feature adds no keyboard, mouse, paste, or modifier handling
that would require OS input injection. Editor tests verify server responses,
not a particular editor application's UI. Cross-OS proof remains a CI concern
and is not asserted as a result of this review.

### Input robustness matrix

Default outcome: invalid load-bearing input produces a located typed error or
a scoped coverage limitation, rather than silently becoming an empty success.
The report can still exit 0 with partial coverage, as the specification requires.

Exceptions are explicit: absent dependency tables mean no dependencies;
optional Cargo settings use their declared defaults; absent/null
`blast-radius` declares no entries; `[]` declares none explicitly; a skipped
nextest suite may omit cases; empty/failed advisory suggestions leave an ordinary
string field. TOML has no null literal. The already reviewed expression
binder's coercion behavior is unchanged.

| Shared validator or loader | Checked shapes and public outcome |
| --- | --- |
| Nextest JSON loader and field validators | Frozen nextest control, absent/null/wrong scalar or collection values, invalid members, empty collections, skipped suites, duplicate keys, trailing/invalid JSON, and identity conflicts. The executed decoder/selection tests retain typed reasons and locations; invalid listing tests launch no test. CLI selection tests prove wiring. |
| Cargo TOML dependency/target validators | Executed manifest and edge tests cover valid controls, missing required values, wrong types and collection members, empty settings where permitted/refused, inherited/renamed dependencies, and located failures. Shared validators are tested once; target/dependency forms prove their wiring. |
| Cargo lockfile loader | Inspected the existing strict Sniff reader and its Cargo fixture/malformed-input tests: missing fields, wrong scalar/member types, duplicate records/keys, invalid bytes, and trailing content. This review did not rerun Sniff; the report's build-input regression tests did run. |
| Authored frontmatter YAML | Executed document tests check absent/null/empty controls, wrong whole list and invalid elements, malformed/duplicate YAML, and item locations. Missing, ambiguous, outdated, and uncheckable entries remain distinct public diagnostics. Path/name text grammar is separate from these configuration shapes. |
| Function arguments and registered schema | Executed expression/schema tests cover invalid query/options, explicit null, scope, failure recovery, empty suggestions, and host preservation. CLI/expression parity checks actual command wiring. |
| Stored scope inventory | Executed cache/publication tests distinguish unpublished, empty, damaged, insufficient, foreign-database, failed-publication, and superseded states; unusable declarations do not become a successful empty file. |

Searched the relevant readers for `#[serde(default)]`, `Option<T>`,
`filter_map`, `.ok()`, and `unwrap_or_default()`, then checked the decisions
around them. No additional input-shape defect was established. The repair adds
evidence/completeness facts, not a new authored configuration format.

### Reported slow tests

No test executed by this review reached five seconds. The following carry
forward the earlier records, including their evidence limits. They are not new
measurements and do not create a new readiness finding. Missing per-test names
or before/after pairs remain gaps in those records, not proof of a speedup.

| Previously reported test or group | OS | Recorded measurements and attempts |
| --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | Linux | Review 2 carries 16.6 s package / 13.8 s alone. Its repair later lists this as a slowest CLI test without a new individual time. The schema-default profiling/prototype attempt below concerns this broader group; no paired per-test after figure was recorded. |
| `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::start::matching` | Linux | 13.5 s package / 10.3 s alone in the earlier record; no paired after figure. |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | Linux | 12.4 s package / 10.2 s alone; repair repeats 10.2 s alone; no paired after figure. |
| `task_input_precedence::a_task_file_with_decides_without_a_setter` | Linux | 9.8 s package / 9.3 s alone; no paired after figure. |
| `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::initialize::matching` | Linux | Repair reports 10.2 s alone; package and paired after figures absent. |
| `claudine_task_guards::task_guards_leave_data_when_untyped` | Linux | Repair reports 6.0 s alone; package and paired after figures absent. |
| `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations` | Linux | Repair reports 5.6 s alone; package and paired after figures absent. |
| `registered_error_codes::container_events::reads::task_file` | Linux | Repair reports 6.5 s alone; no individual package or after figure. Earlier DMLS examples were `a_misplaced_group_when_stays_unknown` 7.1/5.2 s, `task_guards_root_literal` 6.6/5.2 s, and `reads::inline_sequence` 7.9/5.8 s (package/alone). |
| `user_event_catalog::every_template_refuses_an_unread_detail_declaration` | Linux | Repair identifies it as the slowest library test; the package's worst was 7.1 s. No individual alone/after pair. Earlier Windows catalog tests were reported at 7.5, 6.3, and 5.9 s, without complete paired figures. |
| `claudine_schema_bundle::md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` | Linux | Repair reports 3.9 s alone and names it as a slowest CLI test; the package's worst was 9.7 s without attributing that time to this individual test. This review measured 3.907 s in its focused slice, not a new full-package result. |
| `composition::sequence::preflight::prepared_shell_values_tests::an_isolated_value_binds_in_its_own_document_on_every_route` | Linux | Repair reports 2.3 s alone; package's worst 11.8 s without an individual attribution. |
| `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | WSL2 | Repair identifies it as the slowest CLI test, with package worst 34.6 s; no alone/after pair. |
| `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | Windows | Earlier 5.27 s slice, 6.1 s package, and 6.2 s historical; no adopted speed change recorded. |

Review 2's repair reports these remaining package-run counts (tests at or above
five seconds / tests at or above ten seconds / worst seconds):

| Package | Linux | macOS | WSL2 | Windows |
| --- | --- | --- | --- | --- |
| `darkmatter` | 4 / 0 / 7.1 | none | 55 / 9 / 15.5 | 2 / 0 / 7.6 |
| `darkmatter-cli` | 5 / 0 / 9.7 | none | 5 / 0 / 9.4 | 5 / 1 / 10.2 |
| `darkmatter-lsp` | 101 / 37 / 15.1 | 35 / 0 / 6.5 | 99 / 35 / 14.0 | 88 / 23 / 13.6 |
| `claudine` | 247 / 7 / 11.8 | 9 / 0 / 6.5 | 30 / 1 / 10.8 | 35 / 0 / 8.7 |
| `claudine-cli` | 1,293 / 70 / 20.2 | 791 / 0 / 9.3 | 1,949 / 382 / 34.6 | 2,385 / 563 / 24.6 |

The record points to each host's `~/.rusty-biscuit/test-timings/` for the full
names. This review has not independently collected those other-host files.
Earlier aggregate reports (including 959 Claudine and 50 Darkmatter slow tests
during concurrent suites) likewise lack a complete per-test before/after record.
They are retained as historical reports rather than treated as independent
current measurements.

The repair's recorded attempt profiled schema-default preparation, then tried
an external prototype that skipped locations reaching no default. Two compile
measurements improved from 0.94 to 0.82 s and 1.37 to 1.07 s; it was not adopted.
No second attempt or paired remaining-test after measurements are recorded.
That is an existing recorded attempt, so it is not reopened as a missing-attempt
finding. No performance source change was made during this review.

Two repaired Tree Hugger tests are no longer reported slow:
`an_embed_may_ship_when_only_an_unproven_route_compiles_its_file_into_the_product`
and `a_reader_used_by_name_only_or_outside_a_declaration_has_uncertain_callers`.
The repair records Windows package times of 12.1 → 1.5 s and 11.8 → 1.6 s,
after parallelizing independent fixture cases; Linux slice times were
0.63 → 0.17 s and 0.84 → 0.27 s. It also notes that the earlier Windows run
overlapped WSL2 work. These figures do not isolate the change from host load.
Both tests completed below five seconds in this review's Tree Hugger slice.

## Implementation-record corrections and review changes

No additional verified-false behavior statement was established in the
implementation log. The corrections made during review 2 remain qualified as
historical versus current behavior. No separate implementation record was
found among this feature directory's documents.

This review writes only this file and the previous review's `next` property.
The previous review's `implemented` and `implemented-by` claims are unchanged;
the verification tables above record this review's assessment. The spec,
production code, tests, plan, and existing worktree edits are unchanged. No
formatting command, repository commit, new branch, or worktree was created.
