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
created: "2026-12-16T14:46:17-08:00"
spec: 2026-12-05-repo-relative-file-values/spec.md
implemented: false
description: "A **fix** review of `2026-12-05-repo-relative-file-values/spec.md`"
fix: 2026-12-05-repo-relative-file-values/review-7.md
previous: 2026-12-05-repo-relative-file-values/review-6.md
---

# Review of repository-relative file values

The fix is **production ready** under the specification. The previous
finding is verified fixed across all 31 required child cases, including the
three cases added by the repair's sweep. No new findings or author
decisions remain. Two previously reported slow tests remain reported below.

## Previous Finding Verification

Read the specification, reviews 1–6, and the previous repair ledger. No
earlier review contains a human ruling. The earlier findings were already
verified closed by subsequent reviews: R1-F1–R1-F4, R2-F1/R2-F2, R3-F1,
R4-F1/R4-F2, and R5-F1. None remains blocked or unresolved. Their file-value,
setter, transclusion, selected-default, and launch regressions were included
again as controls; no accepted fallback or printed-copy limitation is
reopened.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R6-F1 — Nested defaults report the schema location of an unselected alternative | R6-F1.1–.31, including the planner, ten reader/container shapes, success/refusal projections, controls, and the repair's additional sweep | **verified fixed** | Public strict/soft schema tests, Darkmatter composition and CLI tests, editor protocol tests, and Claudine validation/launch-control tests pass. Each required child is accounted for below; projection invariants were read in their consumers. | Nothing. There is no partial repair or newly found sibling. |

The child inventory checks the implementation rather than accepting the
ledger's completion claims. Test names below refer to existing declared L1
tests run during this review.

| Required child | Verified behavior and evidence |
| --- | --- |
| R6-F1.1 | `required_defaults::matched_arm_pointers::a_nested_object` checks both discriminators through public strict and soft validation; the pointer names the selected outer alternative. |
| R6-F1.2 | `matched_arm_pointers::a_list_item` checks the corresponding selected pointer under `items`. |
| R6-F1.3 | `matched_arm_pointers::a_dictionary_value` checks the selected pointer under `additionalProperties`. |
| R6-F1.4 | `matched_arm_pointers::a_tuple_position` checks the selected pointer under `prefixItems/0`. |
| R6-F1.5 | `matched_arm_pointers::a_pattern_key` checks the selected pattern declaration for written null. |
| R6-F1.6 | `matched_arm_pointers::a_catch_all_key` checks the selected catch-all declaration. `a_recursive_union_names_each_levels_arm` checks opposite discriminators at successive recursive depths. |
| R6-F1.7 | `file_value_composition::nested_union_defaults::object::reports_the_selected_alternative` locates the actual default keyword under the selected discriminator and pairs it with that alternative's declaring file. The planner's `schema_file_arms_name_the_selected_files_declaration` also checks the public contested-origin lookup. |
| R6-F1.8 | `nested_union_defaults::list::reports_the_selected_alternative` performs those checks for an imported type in a list item. |
| R6-F1.9 | `nested_union_defaults::dictionary::reports_the_selected_alternative` performs them for an imported dictionary value. |
| R6-F1.10 | `nested_union_defaults::root_pattern::reports_the_selected_alternative` performs them for a root-pattern value. |
| R6-F1.11 | `nested_union_defaults::tuple::reports_the_selected_alternative` performs them for a tuple position. |
| R6-F1.12 | `nested_union_defaults::referenced_root::reports_the_selected_alternative` checks the referenced-root reader. |
| R6-F1.13 | `nested_union_defaults::inline_arms::reports_the_selected_alternative` checks nested defaults in inline root alternatives. |
| R6-F1.14 | `nested_union_defaults::whole_files::reports_the_selected_alternative` checks the Markdown whole-schema-file alternative reader. |
| R6-F1.15 | `nested_union_defaults::mixed::reports_the_selected_alternative` checks mixed inline/file alternatives, including the inline declaration's document origin. |
| R6-F1.16 | `nested_union_defaults::union_file::reports_the_selected_alternative` checks the standalone union-file reader. |
| R6-F1.17 | `nested_union_defaults::a_trigger_payload_names_the_selected_alternative` checks both a successful trigger default and its missing-file refusal. |
| R6-F1.18 | All ten `nested_union_defaults::<shape>::refusal_names_the_selected_alternative` tests check public composition errors after removing the selected note: the pointer, declaring file, message, structured record, and repair text agree. |
| R6-F1.19 | All ten actual CLI `file_value_cli::nested_union_defaults::<shape>` tests check successful `md schema validate --output json` records against expected pointer/file pairs for both discriminators. |
| R6-F1.20 | The same CLI tests remove the selected note and check failure, the problem's default record and message, and `md compose --output json` event detail. |
| R6-F1.21 | DMLS `required_defaults::a_nested_union_file_default_names_the_selected_alternatives_location_and_file` checks the emitted diagnostic's `data.schema_default` for both alternatives. |
| R6-F1.22 | `required_defaults::an_equal_default_on_several_arms_names_the_matched_arms_declaration` preserves direct-property selection beside the discriminator. |
| R6-F1.23 | Every planner shape and all ten library/CLI shapes check the first alternative as well as the second; the repair preserves their distinct locations and files. |
| R6-F1.24 | The complete `file_value_composition` selection passes, including selected file identity, nested computed inputs, copies, later eager leaves, conversion, and dependent transclusions. |
| R6-F1.25 | The equal-default test's third alternative declares no default; it still reports the accepted first-declaration fallback. Read `finish`: it uses that fallback only when no declaration passes the selector. |
| R6-F1.26 | Claudine's `composition::schema::defaults_tests` and `file_value_contract` tests preserve valid/defaulted status, missing-selected-file handling, and actual fake-provider compose/sequence launches. |
| R6-F1.27 | Claudine's `a_nested_union_default_record_names_the_selected_alternative` checks both prompt and container modes, both discriminators, no dropped values or refusals, and the exact pointer/file pair returned by launch controls. |
| R6-F1.28 | Read `SchemaDefaultOrigin::from`, document-schema event construction, report diagnostics, and `schema_default_repair`: they carry the producer's location and file without selecting another declaration. The composition-error, CLI-event, and editor tests above exercise the resulting records. |
| R6-F1.29 | `matched_arm_pointers::an_equal_default_one_arm_refuses_is_reported_at_that_arms_declaration` checks `InvalidDefault.pointer` on the refusing alternative. Read `Fill::check`: it records refusing arms and reports a declaration on one of them. |
| R6-F1.30 | `nested_union_defaults::a_literal_or_root_pattern_default_follows_the_selected_alternative` checks literal versus root-pattern defaults from different imported files, both discriminators and both declaration orders. Read `DefaultSites::origin` and `top_level_declaration`: the applied pointer determines which declaration supplies the file. |
| R6-F1.31 | Read `EffectiveSchema::complete`, `attribute_problems`, and repair deduplication: the produced pointer/origin pair stays together; deduplication compares pointer, origin, and value path. Public success/error assertions above verify the pair and its message. |

The repaired selector in Simplified Schema's
[default planner](simplified-schema/lib/src/defaults.rs) retains the union
members a declaration was reached through. During preparation it records
which value depth chose each member, then judges the completed value at
those depths. That supplies the enclosing discriminator the former
immediate-owner test could not see. The recursive control verifies that a
reused union is judged at the current value's depth. The existing fallback
is preserved. Darkmatter's
[default-origin selection](darkmatter/lib/src/markdown/schemas/mod.rs)
uses the applied location when choosing literal versus pattern provenance.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No finding in this review repeats an earlier class. R6-F1's earlier
recurrence is closed by the verified repair; no new sibling was found.

## Verification and requirement coverage

Reviewed with the Darkmatter, biscuit-file, Simplified Schema, Claudine,
Rust, Rust testing, and Just guidance. All executions in this review were
on Linux. No production code or tests were edited.

| Spec acceptance criterion | Appropriate verification level and result |
| --- | --- |
| 1 — Git-list comparisons and caller spellings | L1 public composition plus both actual CLIs: root/subdirectory and implicit/explicit/absolute references, dirty/clean and staged/untracked/source lists pass. |
| 2 — File leaves, defaults, selected alternatives, and eager/lazy behavior | L1 planner, composition, setter, CLI, and editor tests pass. They check imported/default origins, nested containers, ambiguous and ordinary-string controls, converted discriminators, and caller versus document lazy behavior. |
| 3 — Bound reads despite neighbors; mutation containment | L1 public reads, transclusions, reference checks, and effects pass. Missing lazy values do not read a neighbor, equal plain strings use ordinary lookup, and writes outside the mutation root are refused. |
| 4 — Child inheritance, sequences, isolation, reuse, and replacement | L1 transclusion/setter tests and Claudine fake-provider subprocess tests pass for proxy/prep, inline/referenced/nested sequences, retry/loop reuse, explicit inputs, isolation, and equal-text replacement. Two known container tests are slow, as reported below. |
| 5 — Checkout identity, outside paths, aliases, and separators | L1 launch-spelling tests pass for linked worktrees, known nested checkouts, no checkout, aliases, and Unix file symlinks. Reviewed the existing Windows drive-letter/Git-membership test and forward-slash assertions; Windows execution remains CI evidence, not a claim from this Linux run. |
| 6 — Shell spelling and approved arguments | L1 actual CLI argument-recorder, lifecycle, and preflight tests pass for launch-root spellings, below-root absolute operands, and exact/template approval behavior. |
| 7 — Structured persistence and reread | L1 `file_value_effects` tests pass for unshadowed, shadowed, missing-planned, and nested-checkout destinations, nested leaves/JSONL, faithful-reference failure, and subsequent reads. |
| 8 — Printed frontmatter and report Markdown | L1 actual CLI tests pass for both output forms. |

These contracts concern file selection, data, diagnostics, and process
arguments. They add no keyboard or visual rendering requirement needing
L2 or L3 evidence. Test modules are included by declared L1 targets;
nextest's selected-test output confirms they execute in that tier. The
file-feature planner test ran in the enabled build, while the text-only
planner cases also ran without default features.

Canonical runs below overlap; their counts must not be added as a count of
distinct tests.

| Area and command/selection | Result |
| --- | --- |
| Simplified Schema: `just test` | 2,868 passed with recipe features; 2,379 passed without default features; none slow. |
| Darkmatter: `just test-slice` selecting nested-default composition/CLI/editor cases | 33 passed; none slow. |
| Darkmatter: `file_value_composition`, `file_value_reads`, `file_value_effects` | 188 passed; none slow. |
| Darkmatter: `file_value_transclusion`, `compose_setters`, editor `required_defaults` | 184 passed; none slow. |
| Darkmatter: `file_value_cli`, `schema_union_pipeline`, `reference_report_baselines` | 74 passed; none slow. |
| Darkmatter: launch spelling, binding operations, tracked expressions, schema-validation default cases, root-pattern trigger controls | 40 passed; none slow. |
| Claudine: `file_value_contract`, `with_file_provenance`, `composition::schema::defaults_tests` | 123 passed their assertions; two slow tests listed below. |

The Simplified Schema area does not support `test-slice`; an attempted
filtered `just test` also failed at recipe argument quoting before running
tests. Used its complete canonical `just test` instead. No failing test was
retried or omitted. No new lint, full Darkmatter/Claudine suite, or remote
OS result is claimed.

### Input robustness matrix

No file-format loader or configuration-field validator was introduced by
the reviewed repair. The changed logic chooses provenance for defaults in
an already parsed schema; schema grammar and structured-data writers are
outside this matrix. Inspected the default/origin/materialization paths
for permissive serde defaults, optional-field conflation, filtered string
elements, `unwrap_or_default()`, and discarded parse failures. No new
configuration-admission defect was established. Public default tests retain
the explicitly defined absent/null defaulting behavior and non-null-value
controls. The separate config default-placement change traverses existing
objects/arrays; it does not change field admission or its loader.

### Reported slow tests

The review-1 repair already spent two attempts on the shared container
default-plan cost: plan synchronization/scratch-memory changes measured
11.83 s without improvement and were reverted; cheaper fixtures still took
about 8.9 s. Review-5 additionally records validator memoization and A/B
measurements of the shared cost. These are reports, not reopened findings;
no third speed repair or repeat timing run was made here.

| Test in `claudine-cli::l1` | OS | Earlier alone / package-or-module evidence | Current 123-test slice |
| --- | --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | Linux | Before earlier attempts: 11.8 s alone, 13.1–16.5 s in-module; latest repair: 13.5 s alone, 15.24 s in-package. | 15.473 s |
| `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` | Linux | Before earlier attempts: 9.4 s alone, 13.3 s under load; latest repair: 10.7 s alone, 11.51 s in-package. | 12.003 s |
| `with_file_provenance::file_value_an_inline_nested_list_inherits_the_documents_binding` | Linux | Review-6 slice: 5.049 s; no individual historical alone/package pair was recorded for this shared-cost family. | 3.083 s |
| `with_file_provenance::file_value_rows_owned_by_a_root_reference_keep_the_documents_binding` | Linux | Review-6 slice: 5.419 s; no individual historical alone/package pair was recorded. | 3.040 s |

The previous repair also reported 31 Linux DMLS editor tests at 5.0–7.4 s
in its package run. Its named alone measurements were
`registered_error_codes::container_events::reads::task_file` at 5.94 s and
`claudine_task_guards::a_misplaced_group_when_stays_unknown` at 5.28 s;
earlier history already recorded 5.1–7.4 s and 6.0–7.1 s. It reported
1,022 slow Linux Claudine CLI tests under load, with
`dry_run_body_mode::empty_leg_name_cannot_register` at 5.95 s alone versus
6.1–7.1 s earlier, and 3,143 slow native-Windows Claudine CLI tests.
Those full populations were not rerun here. Missing individual historical
figures are acknowledged rather than invented or converted into findings.

## Implementation record corrections

Corrected two Phase 2 current-status statements in
[the implementation log](./implementation-log.md) that still said the
nested schema-location defect remained. The public planner, CLI, editor,
and Claudine results above establish that it is repaired. Added a dated
2026-12-16 note explaining the false statements, the current behavior, and
the verification. Historical measurements and the spec were left intact.
These record corrections are not findings or human-review items.

Set the previous review's `next` link to this review, preserving its
`implemented`, `implemented-by`, and repair results. Implementation is
complete and ready for review; no lifecycle move or commit was made.
