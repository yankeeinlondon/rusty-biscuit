---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: The editor skips template-operator sequence sources
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: "codex/gpt-6.1-sol"
created: "2026-12-02T20:24:51+00:00"
spec: "2026-11-26-markdown-sequence-states/spec.md"
implemented: true
description: "A **feature** review of `2026-11-26-markdown-sequence-states/spec.md`"
feature: "2026-11-26-markdown-sequence-states/review-1.md"
next: "2026-11-26-markdown-sequence-states/review-2.md"
implemented-by: "codex/gpt-6.1-sol"
repaired-on: "2026-12-02T20:33:59+00:00"
---

# Review 1: Markdown sequence states

The feature is **not production ready**. Runtime state rendering, caller
inheritance, lifecycle timing, and the preserved whole-YAML route passed the
focused checks. One editor source-classification defect suppresses diagnostics
and state completion for a supported operator. It can be repaired within the
spec; no author decision is needed.

## Findings

### R1-F1 — High: The editor skips template-operator sequence sources

**Authority: spec.** “For a data selection, inspect the effective row after the
offset and operator have run”; “The live run, dry run, and Darkmatter's Markdown
language server (DMLS) use the same codes, detail, and locations for the facts
they can observe”; and “DMLS offers state-field completion on Markdown rows.”
The success criterion also requires checking diagnostic parity wherever the
same facts are available. A literal local file with `::template(name)` loses
both independently knowable errors and its observed state fields in the editor.

**Defect class:** an incomplete source classifier treats a supported
name-computing operator as an unavailable source, and that classification
suppresses later validation and completion.

In the `darkmatter-lsp` package,
[`Literal::parse`](darkmatter/dmls/src/overlay/sequence_states.rs:239) accepts
only `map` and `name` operators. It returns `None` for `template`, although
Claudine's source grammar supports it. Its callers interpret that result as
nothing they can check. The editor neither reports a missing prompt nor
observes the literal data file; completion consequently receives no row fields.

Use this `rows.yaml` beside `owner.md`:

```yaml
kind: list
list:
  - name: draft
    heading: Review
    shell: null
```

```markdown
---
sequence: './rows.yaml -> list::template(name)'
---
Review {{ seq.name }}.
```

The live command reports `composition.markdown_row_action`, with row `1`,
property `shell`, and the data file's authored key location. The dry-run JSON
reports that same error. A registered format-4 DMLS session publishes **no
diagnostic** for this document. Delete the Markdown body: live and dry runs
report `composition.markdown_sequence_without_action`, but DMLS still publishes
no diagnostic. Remove `shell` and request completion after `seq.`: the editor
omits `seq.heading`. These are ordinary uses of an existing source operator;
no unavailable shell, lifecycle result, or computed file target is involved.

#### Class sweep

The sweep followed the classification through each decision that consumes it.
The editor probes reused the existing registered-host protocol fixture in
`darkmatter/dmls/tests/l1/claudine_schema_discovery.rs`, changing the source
suffix, prompt presence, or one row field per case. Runtime controls used the
compiled CLI with an isolated home and temporary authored files.

| Instance | Site | Shape checked | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | `darkmatter/dmls/src/overlay/sequence_states.rs`: `Literal::parse`, `immediate_action_check`, and `authored` | `-> list::template(name)` without a prompt | No missing-action diagnostic | `composition.markdown_sequence_without_action` at the owner's `sequence` key |
| R1-F1.2 | `darkmatter/dmls/src/overlay/sequence_states.rs`: `has_literal_source`; `darkmatter/dmls/src/overlay/mod.rs`: observation scheduling | The same literal source with a body and `shell: null` | No sequence observation is scheduled; no row-action diagnostic | Observe the available file and report `composition.markdown_row_action` |
| R1-F1.3 | `darkmatter/dmls/src/overlay/sequence_states.rs`: `observe_markdown` | The same `template` suffix | Its repeated `Literal::parse` guard also excludes the source, so scheduling alone cannot repair the defect | Retain the file and offset and inspect independently known row keys |
| R1-F1.4 | `darkmatter/dmls/src/providers/frontmatter.rs`: `markdown_state_keys` and `sequence_member_candidates` | Valid row with `heading`, `::template(name)`, completion after `seq.` | Only built-in sequence members; no `seq.heading` | Offer the known row field |
| R1-F1.5 | Editor authored check and observation | Whole list, `-> list`, `::map(name, label)`, and `::name(label)` without a prompt | Each reports the missing-action error | Same — clean |
| R1-F1.6 | Editor row-key check | `::map(name, label)` and `::name(label)` with `shell: null` and a body | Each reports the row-action error | Same — clean |
| R1-F1.7 | Editor completion | Offset alone, `::map(name, label)`, and `::name(name)` with a `heading` field | Each offers `seq.heading` | Same — clean |
| R1-F1.8 | Claudine library source grammar, authored action check, and referenced-row planning, reached by the live CLI | Whole list, offset, `map`, `name`, and `template`, with a forbidden row key; `template` without a prompt | Correct row-action errors, and correct early missing-action error | Same — clean |
| R1-F1.9 | Claudine passive root planning and CLI diagnostic projection | The same five row sources and actionless `template` case | Matching registered codes and typed details; no action launches | Same — clean |
| R1-F1.10 | Editor inline checks and computed-source handling | Inline forbidden key and empty actionless list; unavailable expression source | Existing protocol tests report authored errors and defer unavailable rows | Same — clean |
| R1-F1.11 | Editor `observe_dispatch` / `dispatch_sites`, which also use `Literal::parse` | Executable task references | Claudine's `plain_target` contract rejects source operators on prompt/task/group targets; a sequence task selection is data rather than whole-list dispatch | No executable-list refusal is required for a selected source — clean by grammar contract |

All action keys share the registered catalog and the same `States::keys`
validator. This omission happens before that validator, rather than in one
particular action-key branch. It also prevents observed state keys from
reaching completion. The existing stale-buffer withdrawal rules must remain
intact when restoring observation.

**Recommended repair:** recognize `template(expr)` as a literal-file source
with a name-computing suffix. Keep prompt-source checking independent of the
expression's value, and observe the file and offset for unchanged row keys and
state completion. Leave any genuinely unavailable computed name deferred;
this repair does not require executing arbitrary expressions in the editor.
Add protocol regressions for the three failing instances, alongside the
existing `map` and `name` controls. No new syntax, public error, or broad
protection layer is needed.

## Requirement verification

These requirements concern files, execution order, returned values, and editor
protocol results. L1 verification through the public library, compiled CLI,
and headless language server is appropriate. The spec adds no key handling,
terminal-emulator rendering, or browser interaction requiring L2 or L3 proof.

| Requirement | Strongest relevant verification checked | Result |
| --- | --- | --- |
| Inline, whole-list, and `load_data` parity, generated fields, provider choice, and outputs | L1 real CLI with recorded fake-provider prompts; `inline_list_and_load_data_share_prepared_rows_and_live_results`; public-library parity tests | Passed |
| YAML calls inherit ordinary inputs and respect isolation, through both row sources | L1 CLI `yaml_prompt_call_runs_a_markdown_sequence_with_filtered_caller_inputs` and `yaml_sequence_call_runs_an_inline_markdown_sequence_after_its_initialize`, both cases | Passed |
| Forbidden actions, including null and template keys, are rejected before execution | L1 public planning and passive reports; live root, referenced-list, and computed-child lifecycle traces | Passed for runtime; editor operator gap is R1-F1 |
| Prompt-source detection, inline/prologue-only execution, and composed-empty errors | L1 CLI controls and public source-shape matrix; existing live/dry empty-body tests inspected | Passed within the specified whole-file exception |
| Whole-list refusal precedes executable-shape errors; selections remain raw data | L1 public graph tests for prompt, sequence, task, group, compose, and inline-compose dispatch; CLI/editor controls | Passed |
| Row order and template values remain frozen on retry and loop passes | L1 CLI rewrites the list during the first failed launch and checks subsequent prompts | Passed |
| Codes, typed detail, authored locations, and editor state completion | L1 CLI live/dry controls and DMLS protocol tests | Existing controls pass; R1-F1 blocks full parity |
| Whole YAML compatibility, research fixtures, docs, schemas, and skills | Source/diff review; library and CLI compatibility controls; direct replay of all five non-research fleet inputs | Preserved route confirmed; the implementation records the full 27-command comparison and unchanged research tests |

Verification performed for this review:

- `just test-slice 'test(/^sequence_list_parity::/) | test(/^list_sequence_routes::/)'`
  in `claudine/`: **68 passed**, slowest 2.787 s.
- `just test-slice 'test(/^claudine_schema_discovery::markdown_states_/)'`
  in `darkmatter/`, after removing temporary probes: **7 passed**, slowest
  2.089 s.
- Temporary L1 protocol probes: six diagnostic controls and three completion
  controls passed. The two `template` diagnostic assertions failed with an
  empty diagnostic list in 1.705/1.723 s; its completion assertion failed in
  1.679 s. The initial probe incorrectly waited for a worker job that this
  defect never schedules and timed out; it was corrected to inspect the
  published result without that wait. That probe-only timeout is not an
  implementation slow-test finding. All temporary Rust edits were removed.
- `just check-tier-coverage claudine darkmatter`: **zero stranded tests**.
- Direct isolated CLI probes confirmed live/dry behavior for each supported
  operator and retained `composition.no_executable` in all five preserved
  non-research fleets. The review did not rerun the entire package suite;
  the implementation records 16,236 passing L1 tests with none reaching 5 s.

### Input robustness scope

The Markdown text grammar itself is excluded from the configuration matrix.
The added host-registration descriptor is configuration, so its loading and
validation were also inspected. It uses the existing strict YAML manifest
loader, then the shipped `markdown-state-descriptor` and `detail-field`
validators before serde constructs the public snapshot.

A temporary test edited a real format-4 published manifest one field at a
time and called Darkmatter's public `bundle::load_snapshot`. Invalid required
field shapes returned a located `dm.host.registration` refusal and no
snapshot: required child absence, null, scalar collection values, mixed and
all-wrong collection elements, empty action keys, invalid detail types, and
null/wrong-type `optional` flags. The valid control loaded. Exceptions observed
under the current schema are that an absent or null optional descriptor is
admitted, and an explicit empty `errors` map is admitted. No malformed required
collection was silently filtered or read as empty. The probe completed in
0.795 s and was removed. Existing document loading supplies duplicate-key and
single-document syntax enforcement; no second manifest loader was introduced.
This check found no additional realistic-input defect to report.

## Implementation decisions (informational)

Two agents independently read the implementation log and the full spec before
implementation comparison. The log has five `decisions-for-review` entries
and no “Decided during implementation” heading. None of these choices needs
a new author decision or post-cycle approval.

- **Store the baseline in the feature directory.** It survives the later
  comparison and avoids embedding about 300 KB in the log. Keep it as the
  implementation evidence; its location is inexpensive to change.
- **Capture JSON and human dry-run reports together.** Successful JSON reports
  omit the task tree; ordered prompt previews and human counts preserve the
  compatibility evidence without adding unrelated report behavior.
- **Comparison dates.** The initial choice was same-day old/new runs. The
  final phase instead records normalization of December 1/December 2 in
  rendered previews, alongside matching JSON, reports, and exit codes. This
  is a verification-method change, not a change to sequence behavior. Keeping
  that narrowly stated method is reasonable; no author choice is required.
- **Use one unambiguous installed editor descriptor.** YAML dispatch uses the
  descriptor only when exactly one host supplies it. Competing hosts remain
  unchecked rather than receiving an invented ownership rule. Keep this
  conservative choice.
- **Keep Markdown root-probe owners.** Move their executable rows into whole
  YAML wrappers while retaining the Markdown body and authored-location
  assertions. This preserves the purpose of those tests.
- **Retain authored Markdown for per-row composition.** Reapply caller inputs
  for each row so a prematurely prepared prompt cannot consume its `seq`
  expressions. This internal choice supports the required behavior.
- **Use unkinded YAML for tests of later parsing boundaries.** Separate formal
  YAML controls retain schema coverage; this keeps the intended failure from
  being preempted by the whole-document schema.
- **Split slow matrices and defect fixtures into independently scheduled
  tests; reuse prepared contracts within cancellation cases.** The cases and
  assertions remain covered while meeting the L1 time budget.
- **Use fake providers, temporary files, and headless editor sessions.** These
  exercise the required workflow and protocol boundaries without involving
  real provider behavior. No terminal input or rendering claim needs a
  stronger verification level here.
- **Keep the shared invalid-name rule for blank authored shorthand.** Blank
  lines in line-delimited data remain separators. These are distinct input
  forms, so retaining their established rules is appropriate.
- **Recover root test-selector failures with area recipes.** Changing the
  runner is unnecessary to obtain the required package evidence.
- **Sort and deduplicate editor document identifiers in a vector.** This
  resolves the lint failure while preserving publication order and uniqueness;
  moving the existing test module is also an internal layout choice.
- **Preserve the ergonomic feature's existing hold.** Its matching spec/plan
  edits do not authorize starting held work. The author's existing approval
  requirement remains external to this review.

Historical deferrals were also checked. Phases 2 and 3 postponed the executable
fixture migration and dependent sweep while the primary gate was red; Phase 4
migrated the fixtures, and Phase 5 records the passing area gate, including the
direct dependent. The broader matrix/editor checks were completed in later
phases. Broader unchanged Darkmatter/Simplified Schema suites, real providers,
real terminals, cross-OS execution, and sixteen pre-existing ignored probes
were outside the recorded Linux L1 scope. The research-fleet redesign and
future section execution remain with their existing features. None is an
unfinished repair deferred from this feature.

## Implementation record correction

Corrected the original baseline interpretation in `implementation-log.md` in
place and added a dated verification note. It previously said that this
feature would make the five state-roster fleets runnable and change their
plans. Direct current-binary checks confirm the compatibility route preserves
their refusals, matching the saved baseline code sets. This is a record
correction, not a finding or an author-review item. The spec was not edited.

## Repair

> **started at:** 2026-12-02T20:33:59+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | An incomplete source classifier suppresses validation and completion for supported name-computing operators. | fixed | Shared classifier restores literal template sources, known row diagnostics, and completion without expression execution. Every required and discovered instance below is reconciled, including final-gate fixture, schema-corpus, and source-guard defects. All new/renamed tests are in declared L1 modules; no new format loader, terminal/browser behavior, or OS-specific path logic. The configuration matrix and higher tiers do not apply. |
| R1-F1.1 | Template operator without a prompt reports the missing-action code at the owner sequence key. | fixed | Protocol `markdown_states_template_missing_action` reproduced an empty diagnostic list before repair (1.554 s), then passed (1.681 s); asserts registered missing-action code at owner line 1, character 0 and property sequence. |
| R1-F1.2 | Literal template source schedules observation and reports shell: null as a row action. | fixed | `markdown_states_template_observation` reaches the slot worker and asserts exactly one shell refusal, owner/source paths, row 1, source key line 4, character 4, and referring key line 1, character 0. |
| R1-F1.3 | Observation retains file and offset and validates independently known row keys. | fixed | Template observation controls inspect selected /list, reject shell, and ignore the unrelated /other task. Literal::parse now preserves the file and offset through the template suffix. |
| R1-F1.4 | Completion offers observed seq.heading after a template operator. | fixed | Both template observation controls require seq.heading and reject seq.shell/seq.task; completion consumes the restored observation through markdown_state_keys and sequence_member_candidates. |
| R1-F1.5 | Whole list, offset, map, and name sources retain missing-action diagnostics. | clean | New whole-list, offset, map, and name missing-action protocol controls independently assert the registered code and owner key location. |
| R1-F1.6 | Map and name controls retain row-action diagnostics. | clean | New map/name observation controls assert exactly one shell refusal at its source key; existing projected-map control verifies an action created by projection is located at the operator. |
| R1-F1.7 | Offset, map, and name controls retain observed state completion. | clean | Offset/map/name protocol controls require seq.heading, reject forbidden or unselected members, and check stale completion withdrawal. |
| R1-F1.8 | Live source grammar and planning retain action refusal and early missing-action errors. | clean | Inspected SourceOperator and parse_operator: map/name/template are the supported suffixes. Claudine `just test-slice 'test(/^sequence_list_parity::/) \| test(/^list_sequence_routes::/)'`: 68 passed, slowest 2.727 s; public source matrix and live refusal controls retain registered errors. |
| R1-F1.9 | Passive planning and CLI projections retain matching codes/details without action launches. | clean | Same 68-test Claudine slice passed. Passive source matrix, inert shell-source checks, and live/dry lifecycle fixtures assert codes, detail, and no action/provider effects. |
| R1-F1.10 | Inline checks and unavailable computed sources retain authored errors and deferral. | clean | Unchanged authored-null/empty-list and unavailable-whole-source protocol controls passed, including typed lifecycle detail completion and computed-row deferral. |
| R1-F1.11 | Executable dispatch retains whole-list refusal only where its grammar admits a whole target. | clean | dispatch_sites and observe_dispatch still filter Literal::whole: any suffix makes whole false. Observation controls reject incorrect list_not_runnable diagnostics; existing whole-YAML dispatch test passes. |
| R1-F1.12 | Computed template names remain unavailable in diagnostic detail while unaffected row keys stay observable. | fixed | Template expressions replace name; States now withholds the unobserved result. The replace(name, name, runtime_suffix) protocol control asserts null name alongside the required row error and heading completion. Deferring evaluation follows the review recommendation and avoids adding an editor evaluator. |
| R1-F1.13 | Template-source observations and completions retire stale data after unsaved source or owner changes. | clean | New observation controls withdraw row errors and seq.heading immediately on an unsaved source edit, then restore current fields from the buffer while disk stays unchanged. Owner revisions still key slot jobs through base_key in overlay/mod.rs; no invalidation policy changed. |
| R1-F1.14 | Template expressions with nested calls or commas keep their literal path and selection; malformed suffixes remain unavailable. | clean | Protocol controls cover nested/comma expressions and empty, unclosed, or trailing/chained template suffixes. Malformed suffixes expose neither observed row errors nor completion fields. |
| R1-F1.15 | Expression markers inside template arguments do not hide an independently literal file and offset; markers in the target itself still defer it. | fixed | Exact shell-marker suffix reproduction failed with no missing-action diagnostic (1.554 s) and passed after the guard was scoped to the file/offset portion (1.677 s). Shell/expression-marker argument controls assert missing-action, row refusal, required completion, and stale withdrawal; computed file/offset controls remain unavailable. No expression evaluation was added. |
| R1-F1.16 | The passive shipped-schema corpus catalogs the new Markdown state schema and its core type usage. | fixed | Full L1 and exact rerun exposed CORE_TYPE_USERS missing the feature schema (exact failure 0.192 s). Verified its open state fields declare unknown and added the exact expected inventory entry without relaxing assertions. Sibling published fixtures already include it; the older base-schema fixture excludes sequence types by contract. Exact green: 0.195 s; corpus slice: 27 passed, slowest 1.150 s. |
| R1-F1.17 | Editor task-guard fixtures use executable YAML sequences while preserving typed PID completion, hover, definitions, invalid calls, and misplaced-key checks at every depth. | fixed | Migrated executable probes to YAML and reused shared schema-typed expression analysis on registered kinds. Preserved Markdown lifecycle controls and every original editor assertion; final task-guard slice: 13 passed, slowest 2.826 s. |
| R1-F1.17.1 | PID task guards at root, inline sequence, group, and nested lifecycle sites retain completion, hover, and declaration navigation across YAML layouts. | fixed | Named L1 cases cover root block/flow/literal/folded guards, inline sequence, group, and nested lifecycle sites, asserting both PID members, replacement ranges, typed hover, and installed declaration navigation. |
| R1-F1.17.2 | Invalid PID calls retain located diagnostics and misplaced group.when remains unknown on the executable route. | fixed | YAML bad-call probe retains diagnostics at lines 4, 9, 11, and 13; misplaced group.when remains a schema error. Markdown lifecycle bad calls independently assert lines 3 and 5. |
| R1-F1.17.3 | Non-expression when data stays untyped, and Markdown lifecycle guards retain their independent editor coverage. | fixed | Dedicated data-when test requires four untyped reads with no member completions, typed hover, or definitions. Separate Markdown root-lifecycle case preserves four PID pairs. |
| R1-F1.18 | Current-member diagnostics exercise sequence task guards on the YAML executable route and preserve all known/unknown member assertions. | fixed | Exact sibling reproduced missing member diagnostics in 1.890 s; YAML fixture retains all six known/unknown member variants and incompatible-call control. Consumer slice: 66 passed, slowest 3.936 s, including this case. |
| R1-F1.19 | YAML expression analysis uses the host that supplied the selected registered kind, preserves catalog presentation, and excludes local kind overrides and ordinary data. | fixed | Host provenance flows from YamlContract::registered through exact registered-definition identity to cached YamlState.host and the shared expression consumers; local override control excludes registered completions, typed hover, and definitions. Reuses the existing presentation projection. The contract cache keys host revisions; selected schema remains the shape authority. |
| R1-F1.20 | Every PID guard site stays covered by declared L1 tests that meet the 5-second budget. | fixed | The migrated matrix measured 5.219 s alone. Split all eight unchanged sites into named L1 tests and added exact set equality plus uniqueness checks against the declared matrix. Final 13-test slice has no slow tests; maximum 2.826 s. No performance measurement was deferred. |
| R1-F1.19.1 | Malformed registered-YAML expressions publish one typed diagnostic, without a duplicate generic schema error; ordinary YAML keeps its selected-schema diagnostics. | fixed | Exact malformed-expression regression reproduced duplicate diagnostics. YAML schema suppression now reads the shared typed-expression inventory; task_guards_malformed_yaml_expression_has_one_diagnostic requires exactly one dm.expression.malformed at line 4. Existing YAML-schema consumers passed. |
| R1-F1.19.2 | Ordinary YAML interpolation strings stay data while schema-typed guards and registered lifecycle sites retain expression editing. | fixed | Existing ordinary-YAML interpolation regression reproduced completion overreach. Cursor selection now admits only schema-typed expressions or registered lifecycle sites; YAML skips Markdown line fallback and generic string interpolation diagnostics. The 66-test consumer slice passed, including existing YAML data controls. |
| R1-F1.21 | Canonical docs, repo guidance, and published caller guidance describe registered YAML expression editing and preserve plain-data boundaries. | fixed | Updated host-registration docs and the DMLS repo/caller skills for registered-kind expression editing, source ownership, and YAML data boundaries; corrected the older repo-skill claim that YAML replaces every expression pass. Darkmatter `just publish-skills` passed; read-back of installed use-dmls/schemas.md confirms the new guidance. |
| R1-F1.22 | The runtime-root catalog guard distinguishes authored YAML group dispatch fields from independently declared runtime roots. | fixed | Exact rerun confirmed the three authored group fields were misclassified as runtime roots. Narrow allowances match those exact dispatch branches; a synthetic root-catalog declaration in the same file remains rejected, and every allowance must match live code. Exact green: 0.069 s; entire undeclared-property slice: 7 passed, slowest 0.144 s. |

### Outcome

**Complete** in 45m 55s.

Parent findings: **1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed**. Remaining finding or instance IDs: **none**.

| Area | Final verification command | Result |
| --- | --- | --- |
| Darkmatter | `just build` | Passed for the library, CLI, language server, and Zed CLI. |
| Darkmatter | `just test` | 19,214 passed; 10 existing ignored tests; zero tests at or above 5 s; slowest 4.206 s. |
| Darkmatter | `just lint` | Passed, including the Zed WebAssembly check. |
| Repository root | `just check-tier-coverage darkmatter` | Passed; zero stranded tests. |
| Darkmatter | `just publish-skills` | Published use-darkmatter and use-dmls; installed caller guidance verified. |
| Claudine | `just test-slice 'test(/^sequence_list_parity::/) \| test(/^list_sequence_routes::/)'` | 68 passed; slowest 2.727 s. |
