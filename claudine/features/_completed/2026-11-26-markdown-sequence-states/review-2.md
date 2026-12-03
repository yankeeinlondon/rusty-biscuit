---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: "codex/gpt-6.1-sol"
created: "2026-12-02T21:20:20+00:00"
spec: "2026-11-26-markdown-sequence-states/spec.md"
implemented: false
description: "A **feature** review of `2026-11-26-markdown-sequence-states/spec.md`"
feature: "2026-11-26-markdown-sequence-states/review-2.md"
previous: "2026-11-26-markdown-sequence-states/review-1.md"
---

# Review 2: Markdown sequence states

The feature is **production ready** within the specification's contract.
The previous finding is verified fixed, including all 27 child entries in
its repair ledger. No remaining defect or new finding was identified. No
author decision or post-cycle human review is requested.

## Previous Finding Verification

The previous review contains one parent finding, R1-F1, and no human
rulings. Its repair expanded the instance inventory to cover YAML editor
consumers, schema inventory, documentation, and the source guard. Those
entries were checked along with the original instances; their recorded
`fixed` and `clean` dispositions were not treated as proof.

The table names the relevant tests and code contracts. Commands and measured
results appear under Verification below. Every row has outcome **verified
fixed**, including control sites that were already clean: no required
instance remains open.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — The editor skips template-operator sequence sources | All 27 child entries below, including the repair's added consumers | verified fixed | Read the literal classifier through observation scheduling, row checks, completion, dispatch, and invalidation; reran the corresponding public library, CLI, and editor tests | None |
| R1-F1.1 — Template source without a prompt | Early missing-action diagnostic at the owner's sequence key | verified fixed | `markdown_states_template_missing_action` asserts the registered code, line 1, character 0, and `property: sequence` | None |
| R1-F1.2 — Template source observation scheduling | Observe the literal source and flag `shell: null` | verified fixed | `markdown_states_template_observation` waits for the source job and requires exactly one row-action diagnostic | None |
| R1-F1.3 — Retain source file and offset | Inspect only selected rows and retain their source location | verified fixed | The same observation test selects `/list`, excludes the `/other` task, and asserts source line 4, character 4 and the referring key | None |
| R1-F1.4 — Observed state completion | Offer `seq.heading` after a template operator | verified fixed | The observation test requests completion, requires `seq.heading`, and excludes `seq.shell` and `seq.task` | None |
| R1-F1.5 — Missing-action controls | Whole list, offset, map, and name sources | verified fixed | All four named missing-action protocol controls pass with the registered code and owner key location | None |
| R1-F1.6 — Map/name row-action controls | Selected row checks and an action created by projection | verified fixed | Map/name observation controls and `markdown_states_projects_a_literal_map_action_at_the_operator` pass | None |
| R1-F1.7 — Other operators' completion | Offset, map, and name state fields | verified fixed | All three observation controls require current `seq.heading` completion and withdraw stale fields | None |
| R1-F1.8 — Live source grammar and planning | Whole list, offset, map, name, template, and missing prompt | verified fixed | Claudine's `list_sequence_routes` public planning matrix and runtime parity slice pass; the shared grammar still admits the three supported operators | None |
| R1-F1.9 — Passive and CLI projections | Matching registered errors and no action launch | verified fixed | Passive row recovery, inert shell-source tests, and live refusal/lifecycle tests in the 68-test Claudine slice pass | None |
| R1-F1.10 — Inline and unavailable sources | Inline null actions, empty actionless list, computed-source deferral | verified fixed | Authored-null/missing-action and typed-detail/computed-row protocol tests pass | None |
| R1-F1.11 — Executable dispatch | Whole-file dispatch refusal; selected sources remain data | verified fixed | Editor YAML dispatch/raw-selection test and Claudine's dispatch matrix pass; the editor's dispatch collectors still require a whole literal target | None |
| R1-F1.12 — Unavailable computed names | Do not claim the authored name is the template result | verified fixed | Computed-name observation requires null diagnostic `name` while retaining the row error and heading completion; the classifier never evaluates the expression | None |
| R1-F1.13 — Observation invalidation | Source edits withdraw stale findings and completion; owner edits change job identity | verified fixed | Every source observation control edits an unsaved source, checks withdrawal, and restores current buffer fields while disk stays unchanged; owner revisions remain part of the guarded job key | None |
| R1-F1.14 — Nested and malformed suffixes | Nested calls/commas are accepted; empty, unclosed, and chained suffixes defer | verified fixed | Computed-name control uses `replace(name, name, runtime_suffix)`; three malformed-suffix controls publish neither row errors nor observed fields | None |
| R1-F1.15 — Markers in operator arguments | Argument markers preserve literal source observation; computed targets defer | verified fixed | Shell-marker and expression-marker missing-action/observation controls pass; computed-file and computed-offset controls stay unavailable | None |
| R1-F1.16 — Shipped schema inventory | Catalog the new state schema and its core type use | verified fixed | All 27 `shipped_schema_corpus` tests pass, including exact shipped-table accounting, passive parsing, and lowering; the inventory explicitly names the new schema | None |
| R1-F1.17 — Executable task-guard fixtures | Preserve all editor assertions on YAML executable routes | verified fixed | All 13 `claudine_task_guards` tests pass; task documents use YAML and independent Markdown lifecycle coverage remains | None |
| R1-F1.17.1 — Guard completion, hover, navigation | Root block/flow/literal/folded, inline sequence, group, and nested lifecycle guards | verified fixed | Named site tests assert both PID members, completion replacement ranges, declared types, and installed declaration locations | None |
| R1-F1.17.2 — Invalid guard calls and misplaced keys | Typed call diagnostics at each executable depth; group-level `when` stays invalid | verified fixed | Bad-call test requires YAML lines 4, 9, 11, 13, separate Markdown lines 3 and 5, and a schema refusal of misplaced `group.when` | None |
| R1-F1.17.3 — Data and Markdown controls | Data `when` remains untyped; Markdown lifecycle guards stay typed | verified fixed | Data test checks four reads with no member completion, typed hover, or navigation; Markdown root lifecycle retains four PID pairs | None |
| R1-F1.18 — Current-member diagnostics | Known/unknown members and invalid calls in executable guards | verified fixed | All 10 `current_member_diagnostics` tests pass, including the migrated YAML `sequence_task_guard` and its existing member assertions | None |
| R1-F1.19 — YAML host provenance | Use the selected registered kind's host; respect local overrides and presentation | verified fixed | Read registered-source identity matching and contract-cache host revision; local-override task-guard test and registered-kind/editor agreement tests pass | None |
| R1-F1.19.1 — Duplicate malformed-expression diagnostics | One typed error; ordinary YAML keeps its schema judgment | verified fixed | Malformed guard test requires exactly one `dm.expression.malformed`; YAML document editor/session tests pass | None |
| R1-F1.19.2 — Ordinary YAML interpolation | Plain strings remain data; typed guards and lifecycle sites retain expression editing | verified fixed | `an_interpolation_string_is_ordinary_data_in_a_yaml_document`, untyped-data controls, and typed task/lifecycle controls pass; YAML completion declines the generic Markdown line fallback | None |
| R1-F1.20 — Test placement and speed | Every guard site is compiled, selected, and below five seconds | verified fixed | Exact set/uniqueness guard passes; named tests run through the declared L1 binary; all 13 finish at or below 2.745 seconds; tier audit finds no stranded tests | None |
| R1-F1.21 — Docs and skills | Describe registered YAML expression editing and plain-data boundaries consistently | verified fixed | Read canonical host-registration docs, repository DMLS guidance, caller source, and published `/home/build/.claude/skills/use-dmls/schemas.md`; each states owning-host selection, typed guards/lifecycle sites, and ordinary strings as data | None |
| R1-F1.22 — Runtime-root source guard | Allow authored group dispatch branches without permitting a second runtime-root catalog | verified fixed | All seven `undeclared_property` tests pass; allowances match exact live lines and a synthetic root-catalog declaration remains rejected | None |

## Unblocked Findings

None.

## Blocked Findings

None.

## Requirement verification

Reviewed the specification, implementation log, original implementation and
fixture migrations, repair commit, and existing uncommitted repair changes.
The whole-file compatibility decision remains authoritative: a Markdown
owner naming a whole `kind: sequence` file or unkinded `sequence:` wrapper
keeps executable YAML behavior. Such a file is not silently converted into
a state list.

The requirements here concern filesystem inputs, execution ordering,
returned values, and editor protocol results. **L1** is the appropriate
verification level for each. The spec adds no keyboard interaction,
terminal-emulator rendering, or browser behavior needing L2 or L3 evidence.

| User-facing requirement | Verification level and evidence checked | Result |
| --- | --- | --- |
| Inline and whole-list forms match `load_data`, including generated fields, provider choice, and outputs | L1: public-library parity tests and compiled CLI `inline_list_and_load_data_share_prepared_rows_and_live_results`, using recorded fake-provider prompts and outputs | Passed |
| Called Markdown documents keep their own values, inherit ordinary inputs, and exclude isolated caller inputs | L1: both inline/whole-list cases of the YAML prompt-call and sequence-call CLI tests; prompt calls also check explicit inputs and nested outputs | Passed |
| Forbidden actions are refused by key presence before execution, including null values and template keys | L1: public planning/source matrix, passive recovery, authored template tests, live root/computed/called lifecycle traces, and observed-file editor diagnostics | Passed |
| Source selection keeps its grammar and strictness; selected data skips file declarations | L1: raw selections, map/name/template projections, foreign-name normalization, formal-name validation, and registered YAML compatibility controls | Passed |
| Missing prompt sources fail at the specified time; inline and prologue-only prompts run | L1: public source-shape matrix and headless editor controls; CLI inline/prologue-only launches and authored-refusal traces; inspected existing live/dry composed-empty assertions | Passed |
| Whole lists cannot run at executable sites and kind classification precedes task-shape errors | L1: public graph dispatch matrix across prompt, sequence, task, group, compose, and inline-compose; malformed-list dispatch/consumption distinction; editor dispatch control | Passed |
| Live, passive, and editor errors agree on code, typed detail, and authored locations for available facts | L1: shared forbidden-action fixtures, CLI lifecycle/passive assertions, and editor primary/related-location assertions; repaired operator controls now cover previously missing editor facts | Passed |
| Passive checks leave shell/computed/initializer-dependent rows unavailable without running effects | L1: inert shell-source controls, public passive deferral tests, and headless editor unavailable-source controls | Passed |
| Row order, identifiers, and template values stay frozen on retries and loops | L1: compiled CLI changes the list during its first failed launch and checks all subsequent recorded prompts | Passed |
| Existing fleets and protected rosters retain their behavior | L1: unchanged research/roster source comparison, synthetic research-preview control, and saved-baseline fleet replay described below | Passed |
| Schemas, examples, docs, and caller guidance describe the implemented routes | L1 schema-corpus checks plus source/document review; YAML executable fixture migrations retain their original behavior assertions | Passed |

### Input robustness scope

Markdown and source-operator text grammars are excluded from the configuration
matrix. The feature's registration descriptor is configuration. Its loader
and validators are unchanged by this repair: the existing whole-manifest
YAML loader checks syntax and duplicate keys, then the shipped
`markdown-state-descriptor` and `detail-field` definitions validate the
descriptor before typed deserialization.

Rechecked the load-bearing fields and the previous review's public
`bundle::load_snapshot` shape-probe evidence against that implementation.
Required arrays reject missing, null, scalar, mixed/all-invalid elements,
and empty arrays; diagnostic detail entries require their declared type and
boolean optional flag. The descriptor itself may be absent or null, and an
empty errors map is admitted by its current schema. These are the existing
stated exceptions. No new loader, permissive default, element filtering, or
shape decision was introduced by the repair. The schema-corpus and YAML
document tests independently retain strict document-loading controls.

## Verification

Ran these canonical recipes against the reviewed working tree, sequentially
for the test slices:

| Area | Command | Result |
| --- | --- | --- |
| Darkmatter | `just test-slice 'test(/^claudine_schema_discovery::markdown_states_/) \| test(/^claudine_task_guards::/)'` | 41 passed; slowest 2.745 seconds |
| Claudine | `just test-slice 'test(/^sequence_list_parity::/) \| test(/^list_sequence_routes::/)'` | 68 passed; slowest 2.793 seconds |
| Darkmatter | `just test-slice 'test(/^shipped_schema_corpus::/) \| test(/^undeclared_property::/) \| test(/^current_member_diagnostics::/) \| test(/^yaml_document::/)'` | 44 passed; slowest 4.074 seconds. The first three selectors supplied the tests; whole-YAML coverage is in the next row. |
| Darkmatter | `just test-slice 'test(/^yaml_document_editor::/) \| test(/^yaml_document_session::/) \| test(/^registered_yaml_kinds::/) \| test(/^registered_host_editor_agreement::/)'` | 98 passed; slowest 0.249 seconds |
| Repository root | `just check-tier-coverage claudine darkmatter` | Passed; zero stranded tests |

All **251** selected tests passed, with none reaching five seconds. The
consolidated L1 targets explicitly include the repaired test modules, and
Claudine's fixture-enabled tests are enabled by its local recipe and declared
CI feature set. No full package gate is claimed for this review; the previous
repair records its separate full Darkmatter build/test/lint results.

Replayed `baseline/capture.sh` from the repository root with the compiled
`target/debug/claudine` and `target/debug/claudine-fake-goose`, a temporary
home, isolated provider stubs, and audio disabled. All **27** fleet inputs
produced the same results as `baseline/before`: **111 artifacts compared,
zero mismatches**. JSON was compared structurally; commands, statuses,
stderr, and human reports matched exactly after the capture's standard path
normalization. Prompt previews matched after additionally replacing their
rendered current date, December 1 in the baseline and December 2 now, with a
common marker. The revision record was excluded from comparison.

Both output modes retained **18 successful checks and nine pre-existing
refusals**. In particular, all five non-research state-roster fleets retain
`composition.no_executable`, as the whole-YAML compatibility decision
requires. Their existing failures are preserved behavior rather than new
state-list execution. No provider or lifecycle action was launched by the
passive replay.

## Implementation record and decisions

The implementation log's earlier baseline correction correctly states that
the five preserved state-roster fleets retain `composition.no_executable`.
The repair's implementation record agrees with the behavior verified here;
no additional false statement requiring an in-place correction was found.
The specification was not edited.

Keeping computed template names unavailable in editor error detail follows
the previous review's explicit recommendation; the literal source's row
keys remain independently observable. Using the host that supplied the
winning registered YAML definition preserves local overrides. Both choices
fit the spec and need no new author approval.

## Recurrence

None. R1-F1 and every required repair instance are verified fixed; no new
instance of its source-classification defect was found.
