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
created: 2026-12-10T17:45:33-08:00
spec: 2026-12-04-dmls-hot-paths/spec.md
implemented: false
description: A **fix** review of `2026-12-04-dmls-hot-paths/spec.md`
fix: 2026-12-04-dmls-hot-paths/review-2.md
previous: 2026-12-04-dmls-hot-paths/review-1.md
---

# Review 2

The fix is **production ready**. Both previous findings are verified fixed,
including every child instance in the repair ledger. There are no new
findings, blocked findings, or decisions requiring the author.

Reviewed the specification, plan, implementation log, previous review and
repair, changed library/editor code, the inventory consumers in Claudine,
and the associated tests, docs, skills, and release measurements. The working
tree contains the uncommitted repair, so this assessment includes that code.
There are no earlier human rulings in this directory.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Uppercase HTML blocks in containers expose fenced samples as references | R1-F1.1–R1-F1.40, including the repair's expanded sweep | **verified fixed** | Read the shared adapter and downstream consumers; reran all 218 HTML-discovery tests, HTML units, both composition stages, editor graph and stored-facts regression tests, and CLI report baselines. Individual checks follow. | Nothing |
| R1-F2 — Example validation errors lose their containing path | R1-F2.1–R1-F2.27 | **verified fixed** | Read nested path construction, validation-error projection, catalog callers, and the shared locator; reran public-reader path/offset checks and the catalog verifier. Individual checks follow. | Nothing |

The ledger actually contains **69 rows: two parent findings and 67 child
instances**; its “68 rows” annotation is a counting error. Every child is
accounted for below. “Verified fixed” on a previously clean child means its
required control or source invariant remains satisfied, not that it was
previously defective. Neither finding is partially repaired, and no newly
found sibling remains open.

### HTML required-instance checks

Test names without a module prefix in this table belong to the Darkmatter
library's [HTML discovery tests](darkmatter/lib/tests/l1/reference_html_discovery.rs).
The graph regression is the DMLS test
`graph::substrate::tests::a_sample_after_a_contained_raw_block_is_not_indexed_while_an_active_tag_is`
in [substrate.rs](darkmatter/dmls/src/graph/substrate.rs).
The stored-facts regression is the DMLS test
`index_store::facts::tests::a_sample_after_a_contained_raw_block_is_neither_stored_nor_a_candidate`
in [facts.rs](darkmatter/dmls/src/index_store/facts.rs).
Both were run in this review.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1.1 — HTML reference classification | Quote, STYLE; LF and CRLF | verified fixed | `quoted_uppercase_style` | Nothing |
| R1-F1.2 — HTML reference classification | Quote, SCRIPT; LF and CRLF | verified fixed | `quoted_uppercase_script` | Nothing |
| R1-F1.3 — HTML reference classification | Quote, PRE; LF and CRLF | verified fixed | `quoted_uppercase_pre` | Nothing |
| R1-F1.4 — HTML reference classification | Quote, TEXTAREA; LF and CRLF | verified fixed | `quoted_uppercase_textarea` | Nothing |
| R1-F1.5 — HTML reference classification | List, STYLE; LF and CRLF | verified fixed | `listed_uppercase_style` | Nothing |
| R1-F1.6 — HTML reference classification | List, SCRIPT; LF and CRLF | verified fixed | `listed_uppercase_script` | Nothing |
| R1-F1.7 — HTML reference classification | List, PRE; LF and CRLF | verified fixed | `listed_uppercase_pre` | Nothing |
| R1-F1.8 — HTML reference classification | List, TEXTAREA; LF and CRLF | verified fixed | `listed_uppercase_textarea` | Nothing |
| R1-F1.9 — HTML reference classification | All lowercase raw elements at root, in quotes, and in lists | verified fixed | `lowercase_raw_blocks_leave_only_the_active_image_in_every_container` | Nothing |
| R1-F1.10 — HTML reference classification | All four uppercase raw elements at root | verified fixed | All four `top_level_uppercase_*` tests | Nothing |
| R1-F1.11 — HTML reference classification | Graph anchor classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.12 — HTML reference classification | Graph image classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.13 — HTML reference classification | Graph video classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.14 — HTML reference classification | Graph audio classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.15 — HTML reference classification | Graph source classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.16 — HTML reference classification | Graph iframe classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.17 — HTML reference classification | Graph script classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.18 — HTML reference classification | Graph link classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.19 — HTML reference classification | Graph meta classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.20 — HTML reference classification | Graph style classifier: fenced sample excluded; active tag retained | verified fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` | Nothing |
| R1-F1.21 — HTML reference classification | Link resolution: all eight destination-bearing kinds; fenced samples unchanged | verified fixed | `link_resolution_rewrites_the_tag_after_a_fence_not_the_sample_in_it` checks zero sample rewrites and one active rewrite | Nothing |
| R1-F1.22 — HTML reference classification | Link normalization: the same eight kinds, using absolute destinations | verified fixed | `link_normalization_rewrites_the_tag_after_a_fence_not_the_sample_in_it` checks the same distinction | Nothing |
| R1-F1.23 — HTML reference classification | Composition meta/style samples: unchanged | verified fixed | Meta and style controls in both composition tests above | Nothing |
| R1-F1.24 — HTML reference classification | Editor graph: no fenced anchor link | verified fixed | Graph regression named above | Nothing |
| R1-F1.25 — HTML reference classification | Stored facts: no fenced anchor or candidate key | verified fixed | Stored-facts regression named above | Nothing |
| R1-F1.26 — HTML reference classification | Editor graph: no fenced image file use | verified fixed | Graph regression checks file uses as well as links | Nothing |
| R1-F1.27 — HTML reference classification | Editor and stored projections of the eight other HTML kinds | verified fixed | Both projection regressions exercise every tag kind; production kind filters exclude these records | Nothing |
| R1-F1.28 — HTML reference classification | Stored image: no link or candidate key | verified fixed | Stored-facts regression compares all candidate keys with the sample-free control; `FileFacts::from_index` stores hyperlinks | Nothing |
| R1-F1.29 — HTML reference classification | Public one-kind image reader, all root/container/raw-element pairs | verified fixed | `html_image_sources` assertion inside each uppercase/lowercase row above | Nothing |
| R1-F1.30 — HTML reference classification | Ordered/task/footnote/nested containers | verified fixed | All eight container-specific `tag_in_a_fence_after_*_raw_block` tests | Nothing |
| R1-F1.31 — HTML reference classification | Mixed/mismatched closers, same-line closers, CRLF, multiple raw blocks | verified fixed | Closer-specific graph tests and HTML unit `every_raw_block_of_a_document_ends_at_its_own_closing_line` | Nothing |
| R1-F1.32 — HTML reference classification | Tilde fences, indented code, inline code after the closer | verified fixed | `tag_in_a_tilde_fence_after_a_quoted_uppercase_block` and the quoted/listed indented/inline-code rows | Nothing |
| R1-F1.33 — HTML reference classification | Fence holds a lowercase closer or an unclosed textarea; following active tag survives | verified fixed | `tag_after_a_fence_holding_a_lowercase_closer`, `tag_after_a_fence_holding_an_unclosed_textarea`, and listed control | Nothing |
| R1-F1.34 — HTML reference classification | Lazy continuation after the closer | verified fixed | `tag_on_a_lazy_line_after_a_quoted_uppercase_block` | Nothing |
| R1-F1.35 — HTML reference classification | Link definitions on either side, including quoted blocks | verified fixed | All four `tag_in_alt_text_whose_definition_*` rows; image-alt tags stay inert | Nothing |
| R1-F1.36 — HTML reference classification | Inactive ranges and masking: source offsets retained; code closers inert | verified fixed | HTML units `a_contained_raw_block_ends_before_the_code_after_it`, `a_contained_blocks_inert_range_starts_at_the_blocks_end_in_the_source`, and `masking_a_contained_raw_body_leaves_the_code_and_tags_after_it` | Nothing |
| R1-F1.37 — HTML reference classification | One-kind style/script/link/meta readers and meta writer | verified fixed | `one_kind_readers_leave_a_sample_after_a_contained_raw_block_alone` and `setting_a_meta_tag_skips_a_sample_after_a_contained_raw_block` | Nothing |
| R1-F1.38 — HTML reference classification | Markdown-native link/image parser behavior | verified fixed | Source inspection: their parser/options are retained; complete-record fixtures also compare both public accessors | Nothing |
| R1-F1.39 — HTML reference classification | Template-expression HTML rejection | verified fixed | Source invariant in `template/expressions.rs`: rejection occurs at the first HTML event, without using the block end | Nothing |
| R1-F1.40 — HTML reference classification | Unclosed contained block final newline | verified fixed | Source comparison: repair only patches a block with an earlier closer. The unclosed-block difference accepted in review 1 is unchanged | Nothing |

The Darkmatter library's [HTML-node adapter](darkmatter/lib/src/markdown/reference/html.rs)
now retries with the full document context and equal byte offsets, while
reading returned node text from the original source. This preserves list
and quote boundaries, reference definitions, CRLF, and Unicode source spans.
The repair is shared by graph extraction, composition, indexing, and the
one-kind readers. It introduces no separate filtering policy in consumers.
A retry occurs for each overrun raw block; ordinary input keeps the single
shared parse. This bounded fallback preserves the parser decision already
accepted in review 1; repeated uppercase blocks are not a new benchmark
requirement.

### Template-location required-instance checks

The example-code matrix is `an_invalid_example_code_is_located_in_its_own_mapping`. Unqualified
test names here belong to the Darkmatter library's
[template-reader tests](darkmatter/lib/tests/l1/user_event_templates.rs).
They run `PreparedTemplate::parse` and `PreparedTemplate::parse_declaration`
through their public results, including exact byte offsets; the detail-only
reader accepts edits to example data. Catalog checks are in the library's
[catalog tests](darkmatter/lib/tests/l1/user_event_catalog.rs).

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F2.1 — Template error location | `example.code` absent: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.2 — Template error location | `example.code` null: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.3 — Template error location | `example.code` number: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.4 — Template error location | `example.code` list: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.5 — Template error location | `example.code` empty string: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.6 — Template error location | `example.code` invalid classification: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.7 — Template error location | `example.cause.code` absent: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.8 — Template error location | `example.cause.code` null: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.9 — Template error location | `example.cause.code` number: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.10 — Template error location | `example.cause.code` list: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.11 — Template error location | `example.cause.code` empty string: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.12 — Template error location | `example.cause.code` invalid classification: correct path and key, or containing mapping when absent | verified fixed | Example-code matrix checks exact public classification, path, and byte offset in both prepared readers, with a passing control and detail-only acceptance | Nothing |
| R1-F2.13 — Template error location | Cause with its own severity and invalid/missing code | verified fixed | Example-code matrix repeats cause-code shapes both with explicit severity and inherited severity | Nothing |
| R1-F2.14 — Template error location | Invalid/missing cause identity, app, and timestamps | verified fixed | `an_invalid_example_fact_is_located_in_its_own_mapping` checks top-level and cause paths/offsets | Nothing |
| R1-F2.15 — Template error location | Catalog cause-code pre-read | verified fixed | `user_event_catalog::an_invalid_cause_example_code_names_its_own_field` | Nothing |
| R1-F2.16 — Template error location | Unknown top-level body key | verified fixed | `a_dotted_or_body_key_is_located_at_the_key`; separate Markdown-body control | Nothing |
| R1-F2.17 — Template error location | Dotted keys at root, in usage, and in detail declarations | verified fixed | Same dotted/body-key test through applicable public readers | Nothing |
| R1-F2.18 — Template error location | Undeclared/missing keys in example location, detail, and cause | verified fixed | `an_undeclared_or_missing_example_key_is_located` checks exact keys and enclosing mappings | Nothing |
| R1-F2.19 — Template error location | List elements and members, including flow mappings | verified fixed | `an_invalid_example_list_element_is_located` checks member, missing member, null, and scalar-element offsets | Nothing |
| R1-F2.20 — Template error location | Escaped JSON Pointer segments | verified fixed | `a_validation_path_is_decoded` checks slash, tilde, and dotted names | Nothing |
| R1-F2.21 — Template error location | Catalog verification of a cause message failure | verified fixed | `user_event_catalog::a_cause_examples_failing_message_names_the_cause` | Nothing |
| R1-F2.22 — Template error location | Identity, optional nulls, and cause-detail checks | verified fixed | `passive_authoring_uses_the_cause_templates_detail_contract` and nested example/list tests; source audit of caller path qualification | Nothing |
| R1-F2.23 — Template error location | Detail-only, compile/facts schema, title/body/directive errors | verified fixed | Declaration-envelope and YAML-loader tests; source audit of paths in `template/`; paths already start at their owning field | Nothing |
| R1-F2.24 — Template error location | Live event facts have no template-source location | verified fixed | Source invariant: live validation/render errors are not passed to template-source `locate`; catalog render/cause tests pass | Nothing |
| R1-F2.25 — Template error location | Invalid prefix argument comes from the caller, not frontmatter | verified fixed | Source invariant in `declaration_unlocated`: classification-prefix error names the external `code` argument | Nothing |
| R1-F2.26 — Template error location | Malformed shipped cause severity | verified fixed | Source invariant: embedded sources are fixed; `just user-event-catalog --check` verifies every shipped template before admission | Nothing |
| R1-F2.27 — Template error location | A literal dotted key and equivalent nested path coexist | verified fixed | Source inspection of `deepest_field`: reported dotted paths remain ambiguous; review 1 accepted either matching source position. No new precision guarantee is imposed | Nothing |

The library's [template schema reader](darkmatter/lib/src/user_events/template/schema.rs)
now qualifies required-text failures with the containing example path and
carries that path during cause normalization. Validation uses decoded path
segments and retains an undeclared property's name. The source locator uses
the YAML position map to find keys and list elements, with an enclosing
mapping fallback for absent fields. YAML-loader offsets and Markdown-body
offsets remain covered by controls. No new error code or document syntax is
needed.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No remaining or newly discovered finding repeats either previous defect
class. The expanded repair sweep is verified above; it does not create a
new finding merely because it checked more instances.

## Specification and verification levels

These requirements concern library results and editor protocol responses.
Level 1 is appropriate: no requirement depends on terminal rendering,
keyboard encoding, or OS input. The CLI comparisons below verify report
content, not terminal-emulator behavior.

| User-facing requirement | Verification level and evidence | Assessment |
| --- | --- | --- |
| Detail lookup selects the longest whole-segment prefix and preserves ordered fields and complete types | L1 comparison of every active classification against independently source-prepared templates, plus supplied-source isolation tests | Satisfied |
| Detail-only use avoids full preparation; full preparation stays lazy and shares its detail/facts values | L1 positive work-counter controls, first-use/concurrent lookup checks, full-catalog preparation counts, and runtime/full-catalog parity | Satisfied |
| Built-in host inventories are shared without changing codes, field order, artifact data, cancellation context, or CLI severity | L1 map identity/source comparisons, lifecycle artifact tests, and Claudine JSON/inventory comparisons | Satisfied |
| Clean Markdown and a valid guarded Claudine failure handler stay free of diagnostics while opening, editing, completing, and reopening | L1 fresh-process LSP scenarios; counters start before fixture creation; full-template and facts counts remain zero | Satisfied |
| Sequence-state overrides remain document-specific; error and cause guards narrow independently | L1 known-code identity/isolation tests and guarded completion/diagnostic scenarios | Satisfied |
| A real diagnostic prepares its presentation lazily and preserves range and payload | L1 published occurrence tests, including the rendered-warning work-count check | Satisfied |
| HTML references share a traversal, and text without `<` skips it | L1 extraction and both link-stage work-counter tests; source audit of classifier order and shared inactive ranges | Satisfied; raw-block fallback described above |
| HTML parser change preserves complete records, source slices, masking, and composition behavior | L1 original complete-record snapshots, contained-block LF/CRLF snapshots, uppercase/container cases, and byte-comparison CLI reports | Satisfied within the parser differences accepted in review 1 |
| Root/single-object schema lookup borrows; unions, recursive definitions, missing keys, and literal dotted keys preserve classification | L1 pointer-identity test and merged-union/recursive editor classification test | Satisfied |
| Documented APIs and lifetimes match implementation | Source review against `docs/errors/user-events.md`, `docs/lsp/indexing.md`, and the Darkmatter repo skill references | Satisfied |
| Release performance sample | Existing Linux release report records all targets met: 65.8 ms first diagnostics, 71 MB memory, 1.6 ms tiny edit, 4.60 CPU-seconds cold index, 18.7 ms large edit, 3.3 ms completion, and 2.6 ms semantic tokens | Recorded implementation evidence; no new timing gate |

The plan-authorized omission of inter-template schema interning remains
accepted: only 6 of 158 declarations repeat, below the plan's one-third
threshold. The replacement cold-test field `reason`, private facts storage,
fixed tiny measurement fixture, and five unusual parser differences remain
the accepted decisions from review 1. No new evidence invalidates their
premises, and none needs the author to reaffirm it.

### Input robustness matrix

Default for invalid template metadata: return a located refusal, publish no
prepared template, and execute nothing. The exceptions are intentional:
the detail-only reader does not judge title, severity, examples, usage, or
body; a closed detail mapping with no data fields is valid; missing example
code is rejected at its containing mapping. Normalized example facts retain
the existing defaults for omitted severity, app, and list fields.

Reran the shared declaration-validator matrix for absent, null, wrong-type,
and empty `$schema`, `detail`, `$constraints`, and `closed`, with positive
controls. Reran nested example-code shape checks through both public
prepared readers, including causes with and without their own severity.
Lists exercise invalid members and elements through the public error result.
These are shared validators, so they do not need one duplicated matrix per
field or reader. The scalar code field has no element shapes.

Reran the YAML loader cases for duplicate keys, invalid/trailing content,
a second document, unclosed frontmatter, and valid quoted YAML. CLI template
authoring wiring was already verified in review 1; this repair changes no
loader or command wiring. Source inspection of the declaration reader and
changed normalization/location paths found no permissive `serde(default)`,
`filter_map(as_str)`, `unwrap_or_default`, or `.ok()` on a required field.
The existing timestamp `.ok()` is used to detect and reject an invalid
value. HTML and Markdown are text grammars, so this configuration matrix
does not apply to them.

## Review runs

All **555 selected Level-1 tests passed on Linux**, with no test taking
5 seconds or longer. Runs used the canonical `just test-slice` recipes:

| Area | Selection | Passed |
| --- | --- | --- |
| Darkmatter | `reference_html_discovery` names beginning a–m | 88 |
| Darkmatter | `reference_html_discovery` names beginning n–z | 130 |
| Darkmatter | `user_event_templates`, `user_event_catalog`, `hot_path_work_counters` | 105 |
| Darkmatter | HTML units, registered error-code LSP scenarios, event occurrences, known-code tables, both index-projection regressions, borrowed/merged schema lookup | 155 |
| Darkmatter | Both composition link-stage unit modules and CLI reference report baselines | 57 |
| Claudine | Host catalog/artifact, errors-command, and inventory unit tests | 20 |

The first combined selection (315 tests), then the complete HTML-discovery
module selection (218), exceeded the recipe's 200-test limit and were refused
before execution. The successful runs split those selections; no failing
test was excluded.

`just user-event-catalog --check` verified **158 templates and 172 active
classifications**. `just check-tier-coverage darkmatter` found no stranded
tests. Confirmed the changed tests are declared by their consolidated test
targets and that work counters are enabled in the package test features.
`git diff --check` passed. The current build of `md schema validate`
accepted this review against `feature-review.yaml`. The repair's full-area test/lint and cross-OS
results remain recorded evidence in review 1; the table above contains this
review's new executions. Cross-OS proof is left to the normal CI process.

### Reported slow tests

No selected test was slow on this review's Linux host. The following earlier
`claudine-cli` results are carried from review 1 and Phase 6; they were not
remeasured on Windows or WSL2 here and do not block readiness. Values are
seconds. The source record's “alone” measurement is a 19-test slice, not a
separate one-test measurement. Its two reported attempts separated the OS
runs and narrowed the selection; neither changed code or tests, so these
were diagnostic reruns rather than optimization attempts. Individual times
for the initial 2,193 combined-run slow results were not recorded.

| Test | OS | Package run | Separate 19-test run |
| --- | --- | --- | --- |
| `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does` | Windows | 5.3 | 5.3 |
| `doctor::a_broken_repository_reference_without_a_claudine_file_is_a_located_error_in_both_formats` | Windows | 5.3 | 5.7 |
| `doctor::a_repaired_home_exits_zero_and_a_second_run_changes_nothing` | Windows | 5.1 | 5.7 |
| `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Windows | 6.2 | 7.2 |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | Windows | 5.1 | 6.6 |
| `dry_run_body_mode::removed_external_group_grammar_does_not_register` | Windows | 5.0 | 6.3 |
| `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | Windows | 5.1 | 6.3 |
| `dry_run_body_sections::task_file_references_rewritten_sequence` | Windows | 5.7 | 6.3 |
| `dry_run_root_probe::kind_task_file::nonzero_completes` | Windows | 5.1 | 5.8 |
| `dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::finalize::matching` | Windows | 5.0 | 5.4 |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | WSL2 | 5.2 | 5.4 |
| `dry_run_body_mode::referenced_registering_group_respects_capacity` | WSL2 | 5.2 | 5.6 |
| `dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::initialize::matching` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::start::matching` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `commands::errors::tests::inventory_equals_the_uncached_source_catalog` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `shell_options::tests::a_bypass_request_leaves_the_prompt_and_its_answers_unchanged` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `shell_options::tests::a_matching_exclusion_refuses_an_otherwise_allowed_command_in_either_state` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `agent_text_is_data::inline_agent_values_are_stored_as_data_and_read_back_exactly` | WSL2 | ≥5, exact time not recorded | <5, exact time not recorded |

Phase 4 also recorded an unnamed Linux CLI test at 5.4 seconds while
skill publication rebuilt its executable, followed by 1.5 seconds without
the competing build. The missing name remains a record limitation. The
review-1 repair later reported 189 slow Windows/WSL2 results during
simultaneous OS runs, with every selected rerun below 5 seconds after
separating the operating systems; it supplies no per-test duration table.
These reports do not establish a new unattempted slow test on this host.

## Implementation record correction

Updated the implementation log's decision notes in place and added a dated
review-2 verification note. They previously described containers as
unrepaired and example-code paths as still unqualified. The passing public
extraction/composition and prepared-reader checks now show the opposite.
The older Phase 3 correction is explicitly phrased as a historical result.
This is a record correction, not a finding or an author-review request.
The specification and its frontmatter were not edited.
