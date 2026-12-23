---
$schema: feature-review.yaml
ready: false
findings:
  - id: R2-F1
    priority: high
    description: Nested eager defaults still arrive after their readers
    result: fixed
  - id: R2-F2
    priority: high
    description: Transclusion setters drop file identity for computed indexes
    result: fixed
human-review: true
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-15T11:03:46-08:00"
spec: 2026-12-05-repo-relative-file-values/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-repo-relative-file-values/spec.md`"
fix: 2026-12-05-repo-relative-file-values/review-2.md
previous: 2026-12-05-repo-relative-file-values/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-15T11:17:11-08:00"
human-review-items:
  - "R2-F1.18: schema defaults of every type, not only eager files, are now in place before first-pass frontmatter readers, restoring authoring-schemas.md's documented promise; confirm this scope widening beyond file values"
next: 2026-12-05-repo-relative-file-values/review-3.md
---

# Review of repository-relative file values

The fix is **not production ready**. The previous review's enumerated
reproductions are repaired, but two newly found siblings remain: eager file
defaults inside some containers become available too late, and transclusion
setters discard a copied file's identity when an index is computed. Both
have ordinary authoring examples and need no author decision before repair.

## Previous Finding Verification

The required-instance ranges include the additional children in review-1.md's
repair ledger. Outcomes verify those listed instances; newly found siblings
have their own IDs below. No earlier review or pending human ruling exists
in this directory.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Eager file leaves are not consistently materialized before use | R1-F1.1–R1-F1.21: expressions, mapping/dictionary leaves, expression-produced array items, literal mapping default, shell output, selected root arms, caller templates, lazy/ambiguity controls, normalization, preflight, Claudine consumers and spelling assertions | verified fixed | Existing public `file_value_composition` tests passed, asserting spelling, selected paths and dependent reads. Claudine's document-expression test passed. Rewrite, recursive-schema, union-pipeline, pending-setter and launch-spelling tests passed. Inspected materialization after interpolation/shell output, operand validation and the documented text-only normalization API. | New default-container siblings are R2-F1. The listed literal mapping-default reproduction stays fixed. |
| R1-F2 — Value-only handoffs discard selected file identity | R1-F2.1–R1-F2.49: referenced/nested sequences, guards, shell approvals, sections and reference checks, collections, literal-selector setters, nested Markdown, caches, lifecycle/loop/retry transfers, body-step inputs, isolation, replacement, lookup and composition guards | verified fixed | All 105 `file_value_contract`, `with_file_provenance` and `preflight_execution_parity` tests passed, with four slow tests below. Darkmatter transclusion tests passed, including scalar/list prologue/epilogue, dictionary/mapped copies, dot/object setters, graph, preflight and cache controls. Inspected bound owners/senders and input discovery; remote children share the repaired options builder; prewarm rejects function calls. Lookup and composition seam guards passed. The unchanged body-section test associated with the recorded macOS flake passed locally. | New computed-selector siblings are R2-F2. The listed scalar/literal-selector transfers stay fixed. |
| R1-F3 — Validation confuses equal file text from different origins | R1-F3.1–R1-F3.14: object/array/dictionary occurrences, reversed supplier order, authored controls, portable/native text, match keywords, cache, reference traversal, removed second pass, context guard and diagnostic expectations | verified fixed | All 42 public caller-origin tests passed on Linux. Supplied-occurrence keyword, validator/cache and context-guard tests passed in the 90-test Simplified Schema slice. Rewrite-reference and recursive-caller diagnostic tests passed. Origins bind instance nodes; compiled validators exclude occurrence state; text-based authored-copy validation is removed. Windows-specific assertions and recorded native results were inspected; no new native run is claimed. | None. R1-F3.12's standalone slice-recipe limitation is accommodated by the existing shared `_test` recipe; it is not a file-value defect. |
| R1-F4 — Reference baseline normalization corrupts overlapping path aliases | R1-F4.1–R1-F4.8: five failing reports, ten controls, combined-report helper and other redactors | verified fixed | All 106 reference/combined-report tests passed with `TMPDIR` pointing to an alias whose canonical spelling contains its addressed spelling. Both alias regressions passed against unchanged baselines. Repaired helpers replace longer spellings first; other redactors retain longest-first or positional replacement invariants on inspection. | None. |

## Unblocked Findings

### R2-F1 — Nested eager defaults still arrive after their readers

**Authority: spec.** “Make a resolved eager value available to frontmatter
expressions that consume it” and “Apply the rule at each selected file leaf,
including lists, mappings, defaults, and selected union arms.” Acceptance
criterion 2 includes document defaults and nested file leaves. This is a
new sibling of R1-F1; its repaired literal mapping example works.

**Defect class:** default preparation skips some containers before dependency
evaluation, then fills the file after expressions consumed its absence.

In Darkmatter, [the early default binder](darkmatter/lib/src/markdown/compose/schema_validation.rs)
turns every applied-default path segment into a mapping key. An array index
therefore never reaches `fragments_below`'s existing `items` branch;
`ensure_slot` also supports mappings only. The binder skips an entire
top-level key if pending or caller-supplied, including a missing child owned
by a schema default. [Interpolation's materialization hook](darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs)
selects present leaves but does not prepare defaults exposed by a newly
evaluated container. Later schema validation inserts them after readers
finish. [Document-file selection](darkmatter/lib/src/markdown/compose/document_files.rs)
also excludes a default below a caller-owned container from later binding.

Reproduce in the existing `file_value_composition` checkout: root
`sub/mod.md` is staged and the document is `docs/prompt.md`:

```yaml
---
$schema:
  paths: "{ spec: file(eager; default(../sub/mod.md)), label: string }[]"
paths:
  - label: the spec
dirty: "{{ contains(ctx.dirty_files, paths[0].spec) }}"
copy: "{{ paths[0].spec }}"
---
```

Public `Markdown::compose_with` succeeds with the final nested value
`sub/mod.md` bound correctly, but returns `dirty: false` and `copy: null`.
Expected: dirty true, copy `sub/mod.md`, with identity on the copied occurrence.
The accepting final schema verdict cannot repair the earlier wrong result.

The sweep reused that fixture through public composition and command
collection. Imported `Paths` declares the same default in `types/types.yaml`,
whose explicit relative path selects the same root file.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Early default binding and first expression pass | Literal inline mapping missing `spec` | Clean: dirty true, copied spelling and both bindings correct | Retain repaired R1-F1.8 control |
| R2-F1.2 | Default path conversion and array traversal | Inline mapping inside a list, missing `spec` | Dirty false; copy null; nested value bound later | Insert and bind before readers |
| R2-F1.3 | Same path conversion through a named type | List of imported `Paths`, missing `spec` | Same failure as R2-F1.2 | Same result as mapping control |
| R2-F1.4 | Pending-key exclusion and interpolation storage | `paths: "{{ {label: 'the spec'} }}"`, missing `spec` | Dirty false; copy null; default bound later | Prepare newly exposed default before dependents |
| R2-F1.5 | Caller-container exclusion and later selection | Caller supplies object `{label: "the spec"}` under `paths`; schema supplies missing `spec` | Dirty false; copy null; final `spec` is `../sub/mod.md`; bindings empty | Default leaf uses its declaring context and binds before readers |
| R2-F1.6 | Dictionary and named mapping traversal | Literal dictionary value missing `spec`; imported mapping missing `spec` | Clean in both compositions: dirty true, correct copy and bindings | Preserve both paths |
| R2-F1.7 | Shell preflight projection and derived-value read | R2-F1.2 plus `::shell echo '{{ copy }}'` | `ShellExpansion::MissingValue` for `copy`; collection fails | Collect command containing `sub/mod.md`, as for mapping control |
| R2-F1.8 | Existing scalar/default and resolved-value controls | Top-level/imported eager default, literal/expression-produced file items, lazy document value | Clean in existing public contract tests | Keep eager bindings and lazy literal behavior |

Use the existing Simplified Schema default-preparation result where readers
can first see these containers. Resolve property paths against their values
so list indexes remain indexes, and distinguish schema-owned missing leaves
from supplied containers. Preserve each default's declaring-file context.
Do not add a second defaulting grammar or rerun completed expressions to
compensate for late insertion. Add regressions for failing rows and retain
the controls. The schema-validation topic and repository skill's claim that
no reader runs first belongs in the same repair's documentation pass;
narrowing that promise would not satisfy the spec.

### R2-F2 — Transclusion setters drop file identity for computed indexes

**Authority: spec.** “A direct copy, including a nested member or list item”
must carry identity with spelling, and transclusion follows that rule.
Acceptance criteria 3 and 4 require the receiver to use the bound file beside
a same-named neighbor. This is a new sibling of R1-F2's setter transfers.

**Defect class:** setter transfer reconstructs provenance with a narrower
selector grammar than the evaluator, turning copied file occurrences into
plain strings.

Darkmatter's [setter-binding reconstruction](darkmatter/lib/src/markdown/compose/transclusion/engine.rs)
accepts indexes only when their syntax node is a numeric or string literal.
It rejects `files[index]`, `files[-1]` (a unary expression), and
`dict[chosen]`, although [the expression evaluator](darkmatter/lib/src/markdown/compose/expression/mod.rs)
already preserves those selections' bindings. Both setter forms share this
restriction, as do composition, reference checking and shell preflight.

Supply `spec=sub/mod.md` from the existing `file_value_transclusion`
checkout's root and compose `docs/prompt.md`:

```yaml
---
$schema:
  spec: file(required; eager)
files: "{{ [spec] }}"
index: 0
---
::file ./child.md set.bound_copy='{{ files[index] }}'
```

If `docs/child.md` contains `{{ absolute(bound_copy) }}`, the result names
`docs/sub/mod.md`, the neighbor. Replacing only `index` in the setter with
literal `0` correctly names root `sub/mod.md`. The object form
`set='{bound_copy: "{{ files[index] }}"}'` has the same failure.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F2.1 | Dot-form setter | `files[index]`, `index: 0` | Child's `absolute(bound_copy)` names neighbor | Root selected file |
| R2-F2.2 | Object-form setter leaf | Same variable index | Same neighbor | Root selected file |
| R2-F2.3 | Dot-form setter | `files[-1]` | Same neighbor | Root selected file |
| R2-F2.4 | Object-form setter leaf | Same negative index | Same neighbor | Root selected file |
| R2-F2.5 | Dot-form setter | `dict[chosen]`; `dict: "{{ {main: spec} }}"`, `chosen: main` | Same neighbor | Root selected file |
| R2-F2.6 | Object-form setter leaf | Same computed dictionary key | Same neighbor | Root selected file |
| R2-F2.7 | Scalar and literal-selector controls in both forms | `spec`, `files[0]`, `dict['main']` | Clean: root file in all six combinations | Preserve repaired routes |
| R2-F2.8 | Child transclusion after either setter form | Variable-index copy; child uses `::file {{ bound_copy }}` | Includes neighbor's body | Include caller's body |
| R2-F2.9 | Reference graph/check after either form | Same copy; only neighbor has a broken link | `MissingLocalTarget` from `docs/sub/mod.md` | Check clean root file; no issue |
| R2-F2.10 | Shell preflight after either form | Same copy; root has `::shell echo caller`, neighbor has `::shell echo neighbor` | Approval set `echo neighbor` | Approval set `echo caller` |
| R2-F2.11 | Frontmatter and direct body-target controls | `copy: "{{ files[index] }}"`, `absolute(copy)`, `::file {{ files[index] }}` | Clean: identity retained, root read | Preserve evaluator-based selection |
| R2-F2.12 | Receiving schema, plain text, precedence and cache controls | Scalar copy into eager child with `match(../sub/*.md)`; concatenation/plain replacement; equal-text cached children | Clean in added eager-child probe and existing setter/cache tests | Preserve validation, plain-text lookup and occurrence-specific cache |

Carry the evaluator's tracked selection through the setter transfer, or
extend its side-effect-free selector handling to these computed and negative
indexes. Keep the rule that building new string text drops identity. Do not
reevaluate arbitrary effectful expressions to recover bindings. The shared
helper must give composition, preflight and reference checking the same
result. Update the transclusion topic and repository skill if their copy
handling explanation changes.

## Blocked Findings

None. Both repairs fit the existing spelling-and-identity contract and need
no public-format, permission-policy or scope decision.

## Recurrence

- **R2-F1 repeats R1-F1 in review-1.md:** newly found siblings of default
  materialization, not a regression of its literal mapping reproduction.
  The previous sweep should also have checked list indexes, containers
  revealed by interpolation, and partially supplied objects. All three are
  included here, following their values into comparisons, copies, bindings
  and shell discovery.
- **R2-F2 repeats R1-F2 in review-1.md:** newly found setter-transfer siblings.
  Scalar and literal-index repairs work. The reconstruction helper added in
  repair should have been checked with computed list/dictionary selectors
  and negative indexes, both setter forms and all three consumers. Those
  sites are enumerated above.

These are bounded omissions in supported default/container and selector
behavior, not a request for an escaping layer or adversarial-name guarantees.
No accepted decision is reopened.

## Verification and requirement coverage

Temporary probes extended the existing public-API checkout fixtures and were
removed. No source or test changes remain from this review. The spec was
not edited. Full package and cross-OS runs were not repeated.

| Acceptance criterion | Verification level and evidence | Result |
| --- | --- | --- |
| 1: Git comparisons, caller spellings, launch directories, both CLIs | L1 public composition and both real CLIs with isolated fixtures | Existing cases pass; late-default comparison is R2-F1 |
| 2: Eager/document/default/with values, nesting, ambiguity, matches, lazy behavior | L1 composition, caller-origin, recursive and union tests; default probes | Listed repairs pass; R2-F1 remains |
| 3: Functions, transclusion/actions, plain text, missing lazy values, mutation boundary | L1 reads, actual structured writes, transclusion and reference tests | Direct cases pass; computed setters are R2-F2 |
| 4: Proxy/transclusion, inline/referenced sequences, reuse, isolation, replacement | L1 Claudine CLI with fake provider and Darkmatter transfer/cache tests | Listed transfers pass; R2-F2 remains |
| 5: Checkout/worktree, outside/nested/no repository, symlinks and separators | L1 launch-spelling/CLI boundary tests; target-specific source and recorded native evidence | Local cases pass; no new native run claimed |
| 6: Shell spelling, absolute arguments, approval parity | L1 real CLI argument recorders, sequence parity tests and command collection | Existing controls pass; discovery failures itemized above |
| 7: Persistence and reread from each destination context | L1 `file_value_effects`: stored strings, selected files and mutation refusal | Pass |
| 8: Printed frontmatter and Markdown inside data report | L1 CLI deliverable assertions | Pass |

Successful focused runs:

- Darkmatter file-value/public caller-origin slice: **116/116**.
- Claudine file-value/provenance/approval slice: **105/105**, with four slow
  tests below; composition guard/body-section follow-up: **20/20**.
- Darkmatter reference/combined-report slice under overlapping alias:
  **106/106**, unchanged baselines.
- Darkmatter rewrite, recursive, union, pending setter, origin, spelling,
  lookup and context-guard slice: **95/95**.
- Simplified Schema match/validator/context-guard slice: **90/90**, using
  `BISCUIT_TEST_NARROW` with the area's shared `just _test simplified-schema
  --features work-counters,terminal` recipe. Its standalone slice limitation
  was already recorded by the repair.

Each failing public probe took less than one second. Test modules are
declared in consolidated L1 targets, their names select L1, and CI enables
their required features. No keyboard, terminal encoding, focus, browser or
glyph-rendering requirement is introduced; Level 1 is appropriate.
`just check-tier-coverage darkmatter` and `just check-tier-coverage claudine`
both report zero stranded tests.

The input robustness matrix adds no loader/field-shape matrix: these changes
handle schema-selected values and provenance after loading, not a new
configuration loader or field-admission rule. Sequence format loaders are
unchanged. Inspection of `serde(default)`, `Option`, `filter_map`,
`unwrap_or_default` and `.ok()` sites found no additional changed
load-bearing format admission. `DocumentFiles` leaves selection failures to
schema validation. Default placement and copy selection are checked through
public results above.

### Reported slow tests

The Linux Claudine slice measured four tests above five seconds. The repair
already records two attempts for their shared default-plan compilation cost;
this review makes no third attempt and raises no speed finding.

| Test in `claudine-cli::l1` | Repair's earlier measurement | Review slice | Recorded attempts |
| --- | --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | 11.8 s alone; 13.1–16.5 s in-module | 13.995 s | Shared attempts below |
| `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` | 9.4 s alone; 13.3 s under load | 10.835 s | Shared attempts below |
| `preflight_execution_parity::a_task_files_inline_body_step_runs_its_approved_command` | About 7.2 s; alone/package split unspecified | 8.757 s | Shared attempts below |
| `preflight_execution_parity::a_task_files_inline_body_step_refuses_an_unapproved_command_before_the_run` | About 7.2 s; alone/package split unspecified | 7.554 s | Shared attempts below |

Attempt 1 changed plan-compilation synchronization and scratch-memory release,
measured 11.83 s without improvement, and was reverted. Attempt 2 tried cheaper
fixtures: a plain dry run still took 8.9 s; a Markdown sequence alternative was
rejected as `sequence/not-allowed`. No new package-wide or alone measurements
are claimed here.

The repair also reports existing `with_file_provenance::a_task_file_with_resolves_from_the_task_file_in_another_directory`
at 3.9–5.7 s, six older Linux DMLS cases at 5.0–6.5 s, and 921 Claudine tests
under concurrent load. The DMLS cases are
`claudine_task_guards::{task_guards_root_block, task_guards_root_literal, task_guards_inline_sequence}`,
`claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema`,
`lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key`,
and `registered_error_codes::container_events::reads::task_file`. No new
attempt is recorded for those older sets, nor a full identity/timing list
for the 921. Earlier remote counts and missing individual figures remain as
reported in review-1.md; these are not new measurements or findings.

## Implementation record corrections

The implementation log's Phase 2 mapping/default and interpolation limitations
were still phrased as current behavior. They were corrected in place, with a
dated note separating the historical implementation from the repaired
behavior verified here. This is informational, not a finding or human-review
item.

## Repair

> **started at:** 2026-12-15T11:17:11-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | Nested eager defaults still arrive after their readers. Class: schema default preparation skips or mis-addresses some containers before frontmatter expressions run, so an eager file default is inserted and bound only after readers consumed its absence. Sweep: `grep -rnE "applied_defaults\|AppliedDefault\|prepare_defaults\|DefaultPlan\|insert_defaults\|set_at\(" darkmatter/lib/src darkmatter/cli/src claudine/` → 75 hits, each classified; flawed sites are the early binder, `ensure_slot`, the interpolation hook, `DocumentFiles::select`'s caller-prefix exclusion and preflight projection | fixed | All 22 required, sibling and late rows closed: 16 fixed, 6 clean (controls .1/.6/.8, Claudine .9/.10 covered by the shared repair, .19 by contract). One default-preparation path (`DocumentFiles` via `EffectiveSchema::applied_defaults`) replaced the early binder |
| R2-F1.1 | Control: literal inline mapping missing `spec` → dirty true, copy and bindings correct (R1-F1.8) | clean | `file_value_document_nested_default_is_materialized_before_dependents` still passes after the binder was replaced |
| R2-F1.2 | Inline mapping inside a list missing `spec` (index path segment read as mapping key) → default inserted and bound before readers; dirty true, copy `sub/mod.md` with identity | fixed | `file_value_default_inside_a_list_item_is_bound_before_dependents` (review reproduction; failed before): dirty true, copy `sub/mod.md` bound at `paths/0/spec` and on `copy`. `DocumentFiles::materialize` now prepares `EffectiveSchema::applied_defaults` first and resolves paths with `PropertyPath::resolve_map(..).steps()`, so indexes stay indexes; `bind_file_defaults` and mapping-only `ensure_slot` removed |
| R2-F1.3 | List of imported `Paths` missing `spec` → same as mapping control | fixed | `file_value_default_inside_an_imported_list_item_is_bound_before_dependents` (`(Paths@../types/types.yaml)[]`; failed before) |
| R2-F1.4 | `paths: "{{ {label: 'the spec'} }}"` (pending key, container exposed by evaluation) → default prepared before dependents | fixed | `file_value_default_exposed_by_an_evaluated_container_is_bound_before_dependents` (failed before): defaults are prepared at each interpolated-key store, skipping keys still pending or holding templates |
| R2-F1.5 | Caller supplies `{label: "the spec"}` under `paths`; schema supplies missing `spec` → default leaf uses its declaring context and binds before readers | fixed | `file_value_default_below_a_caller_container_is_bound_before_dependents` (launched from root and `sub/`; failed with `../sub/mod.md` unbound) and `…_below_a_data_override_container_…`: a default below a caller container is recorded as schema-owned, so the caller-prefix exclusion no longer drops it |
| R2-F1.6 | Controls: literal dictionary value and imported mapping missing `spec` → stay clean | clean | Existing dictionary and imported-mapping tests in `file_value_composition` pass (34/34) |
| R2-F1.7 | Shell preflight projection: R2-F1.2 plus `::shell echo '{{ copy }}'` → collected command contains `sub/mod.md`, no `MissingValue` | fixed | `file_value_preflight_collects_a_list_item_default`: `collect_shell_commands` collects a command containing `sub/mod.md`, no `MissingValue`; preflight shares `materialize` |
| R2-F1.8 | Controls: top-level/imported eager default, literal/expression-produced file items, lazy document value → unchanged | clean | Existing top-level/imported default, file-item and lazy-literal tests pass; `file_value_*` + `composition_defaults::` slice 139/139 |
| R2-F1.9 | Sibling: Claudine sequence `default-values` container missing a schema-defaulted eager child (becomes a caller record) → bound before readers, like R2-F1.5 | clean | No Claudine change needed: Darkmatter's repaired caller-container rule covers `default-values` records. Tests in `claudine/cli/tests/l1/file_value_contract.rs`: `file_value_a_default_below_own_default_values_items_is_bound_before_its_readers`, `…_below_an_own_default_values_object_…`, `file_value_a_task_default_below_own_default_values_items_…`, `…_below_a_sequences_default_values_container_…` (child reads `copy=sub/mod.md dirty=true read=root`). All four fail with the old caller-container guard restored, so they are not vacuous |
| R2-F1.10 | Sibling: `with:`/proxy/prep data override or inherited parent container missing a schema-defaulted eager child (caller-record path) → bound before readers | clean | Same Darkmatter repair. Tests `file_value_a_default_below_a_with_container_is_bound_before_its_readers`, `…_below_a_proxy_with_container_…`, `…_below_a_prep_with_container_…` (fail with old guard), and `…_below_an_inherited_container_…` (control: an inherited container is merged as document state, never a caller record) |
| R2-F1.11 | Sibling: declaring-file context for defaults inside list items and pattern/dictionary keys (`default_files` omits them) → a relative default from `types/types.yaml` resolves beside that file, not the document | fixed | `file_value_imported_list_item_default_resolves_from_its_declaring_file`, `…_imported_dictionary_default_…` (both failed, resolving beside the document; now `types/note.md`). `simplified-schema` `default_files` records list-item (`<item>`) and pattern-key segments with new `default_file_at` lookup; tests `a_default_below_a_list_item_or_pattern_key_names_its_declaring_file`, updated `resolution_records_the_file_declaring_each_imported_default` Consequence: `claudine/lib/generated/shipped.json` regenerated with `just shipped-schemas` (new `<item>` default-file entries; `shipped_artifacts::{shipped_artifact_is_fresh, the_generator_checks_emits_and_writes, the_checked_in_artifact_round_trips_to_fresh_preparation_in_order}` failed until regenerated, pass after). |
| R2-F1.12 | Sibling: interpolation-time and preflight `DocumentFiles` built without default contexts → an exposed default resolves from its declaring file | fixed | `file_value_imported_default_exposed_by_an_evaluated_container_resolves_from_its_declaring_file`; all five `materialize` callers (adoption, interpolation, shell output, schema stage, preflight) use the defaults' declaring origin |
| R2-F1.13 | Sibling probe: root union whose arm is chosen by a template value → arm's eager default bound before readers, or recorded as preserved pending-value behavior | fixed | Probe failed (dirty false, copy null). `file_value_default_of_a_root_union_arm_selected_by_a_template_is_bound_before_dependents` now passes; readers ordered after the template selecting the arm |
| R2-F1.14 | Sibling probe: default reached through more than one eager fragment (layered declarations) → still bound early | fixed | Probe failed (binder required exactly one eager fragment). `file_value_default_declared_by_several_union_arms_is_bound_before_dependents` passes |
| R2-F1.15 | Sibling probe: eager default beside a sibling nested `{{ }}` template (`NestedTemplates`) → readers see the default | fixed | Probe failed (copy null). `file_value_default_beside_a_sibling_template_is_bound_before_dependents` passes |
| R2-F1.16 | Sibling: Darkmatter config `apply_defaults` indexes array parents by string key → no panic for a default below an array | fixed | Not reachable today: every list in `darkmatter/registration/darkmatter-config.yaml` holds strings and every default sits on an object property. Made index-safe anyway: `apply_defaults` walks through new `default_parent`, treating a segment under a list as an index and placing nothing (no panic, no stray `null` parent) on a bad path. Test `config::load::tests::a_default_below_an_array_goes_into_its_element` |
| R2-F1.17 | Docs: `darkmatter/docs/inline/schema-validation.md` (promise and stale flowchart), `darkmatter/docs/topics/schemas/authoring-schemas.md`, `.claude/skills/darkmatter/compose.md`, `.claude/skills/darkmatter/schema.md` (stale pass-2 claim) → consistent with repaired behavior | fixed | `darkmatter/docs/inline/schema-validation.md` new flowchart, eager-default and caller-container rules; `authoring-schemas.md`; `.claude/skills/darkmatter/compose.md` and `schema.md` stale pass-2 claim corrected; `.claude/skills/simplified-schema/SKILL.md` and `simplified-schema/docs/topics/validation.md` describe the new default-file segments |
| R2-F1.18 | Found late: a non-file schema default read in interpolation pass 1 (`x: string(default(hello))`, `y: "{{ x }}"`) yields `y: null`, contradicting `authoring-schemas.md`'s pre-existing "before anything reads it" promise on `main` → every default prepared before readers | fixed | Decision: restore `main`'s documented contract (every default in place before any reader) rather than narrowing the doc to an eager-file-only exception; alternative kept a split rule authors would have to learn. `DocumentFiles` now writes every schema default through the same preparation path (non-file written, eager bound, lazy literal), gated by `rewrite::declares_defaults` so default-free documents pay nothing; filled defaults recorded as `FilledDefault`s so attribution and `authored_view` still treat them as defaults. Tests `composition_defaults::first_pass_readers::{a_first_pass_template_reads_a_string_default_and_the_body_sees_both, a_first_pass_template_reads_a_default_inside_a_list_item, a_default_under_a_key_an_expression_produces_is_read_by_a_later_key, a_written_value_wins_over_the_default_for_a_first_pass_reader, a_written_null_takes_the_default_for_a_first_pass_reader}` (four fail with the gate forced off). No existing expectation changed. Docs aligned in `authoring-schemas.md`, `inline/schema-validation.md`, both skill files |
| R2-F1.19 | Found late: prepared trigger bundles drop `default_files` (`simplified-schema/lib/src/triggers/prepared.rs`) → an imported default in a prepared trigger payload resolves from its declaring file | clean | Contract: prepared bundles exist only for embedded bundles, and the unprepared path (`lower_embedded_schema` in `simplified-schema/lib/src/resolve.rs`, `triggers/assemble.rs`) also yields no `default_files`; `ResolvedSchema::default_files` and `ResolvedPayload::default_files` document that an embedded namespace has no file holding the default. Prepared and unprepared agree, and no file on disk exists to resolve from |
| R2-F1.20 | Found late: Darkmatter `build_default_files` keeps an entry only when its first segment is a literal top-level key → a root-level pattern-key default resolves from its declaring file | fixed | `build_default_files` keeps root `<pattern::…>`/`<string::…>` entries (document entry wins, then last trigger). Test `file_value_imported_root_pattern_default_resolves_from_its_declaring_file` (`<string>` and `<starting::ma>`; fails without the change) Consequence: `md schema validate` now names `schema_file` for a root pattern-key default, as it already did for literal keys; `darkmatter-cli` `output_commands::conforms_validate_and_compose_complete_an_entry_a_pattern_key_selects` updated to assert the declaring `defaults.yaml` (output still conforms to its schema). |
| R2-F1.21 | Found late: root walk in `darkmatter/lib/src/markdown/schemas/rewrite.rs` (`Walk::object`) read only literal `properties`, so an authored eager file under a root pattern key or catch-all was never bound or respelled → bound like nested objects | fixed | Walk now uses `member_schemas`, the rule nested objects use. Test `file_value_authored_below_a_root_pattern_key_is_bound`; materialization trigger list in `inline/schema-validation.md` mentions keys directly under `$schema` |
| R2-F1.22 | Found late: a literal top-level key in one schema layer that another layer's root pattern also matches → the default is attributed to the layer that declares it | fixed | Probe failed first (literal trigger default `./note.md` resolved via the document's root-pattern import to `types/note.md`). `DefaultSites::origin` consults only the literal declaration's files when the literal declares a default at the path (`literal_declares_default`), else the pattern's. Test `file_value_literal_default_beside_another_layers_root_pattern_resolves_from_the_literal`. A trigger payload cannot declare a root pattern (`dm.schema.invalid_trigger`: only properties + required), so a two-pattern clash cannot arise; a second test case that relied on a rejected `<string>` trigger was vacuous and was removed |
| R2-F2 | Transclusion setters drop file identity for computed indexes. Class: a handoff reconstructs file provenance from expression syntax with a narrower selector grammar than the evaluator, so copies selected by computed, negative or composite expressions become plain strings. Sweep: `Expr::Index {` 52, `SpannedExprKind::Index {` 19, literal-node match arms 17, `whole_value_span` 35, `evaluate(_observed)?_with_bindings` 16 hits; only the setter `copies` filter reconstructs provenance from syntax, all other handoffs use the evaluator's tracked value | fixed | All 20 rows closed: 16 fixed, 3 clean (controls .7/.11/.12), 1 disputed (.20, outside the file-identity class). One shared `bind_setter_files` serves composition, preflight and reference checking |
| R2-F2.1 | Dot setter `files[index]` → child's `absolute(bound_copy)` names root file | fixed | `file_value_transclusion_setter_variable_index` (dot and object forms); `copies` literal-only filter replaced by exhaustive `call_free` predicate in `bind_setter_files`, so the evaluator's tracked selection decides |
| R2-F2.2 | Object setter leaf `files[index]` → root file | fixed | `file_value_transclusion_setter_variable_index` object-form case |
| R2-F2.3 | Dot setter `files[-1]` → root file | fixed | `file_value_transclusion_setter_negative_index` (both forms) |
| R2-F2.4 | Object setter leaf `files[-1]` → root file | fixed | `file_value_transclusion_setter_negative_index` object-form case |
| R2-F2.5 | Dot setter `dict[chosen]` → root file | fixed | `file_value_transclusion_setter_computed_key` (`dict[chosen]`, both forms) |
| R2-F2.6 | Object setter leaf `dict[chosen]` → root file | fixed | `file_value_transclusion_setter_computed_key` object-form case |
| R2-F2.7 | Controls `spec`, `files[0]`, `dict['main']` in both forms → root file (persist as regressions) | clean | Now persisted: `…_setter_scalar_copy`, `…_setter_literal_index`, `…_setter_literal_key`, both forms, root file |
| R2-F2.8 | Child `::file {{ bound_copy }}` after variable-index copy → includes caller's body | fixed | `file_value_transclusion_computed_index_setter_reaches_every_consumer`: child `::file {{ bound_copy }}` includes CALLER for `files[index]`, `files[-1]`, `dict[chosen]`, both forms |
| R2-F2.9 | Reference graph/check after either form → checks root file, no `MissingLocalTarget` | fixed | Same test: reference check reports no issue and visits root `sub/mod.md`; only the neighbor has the broken link |
| R2-F2.10 | Shell preflight after either form → approval set `echo caller` | fixed | Same test: preflight approval set is exactly `echo caller`; one shared `bind_setter_files` serves composition, preflight and graph |
| R2-F2.11 | Controls: frontmatter copy, `absolute(copy)`, `::file {{ files[index] }}` → unchanged | clean | `…_computed_index_frontmatter_and_target_select_the_bound_file` asserts frontmatter `copy`, `absolute(copy)` and `::file {{ files[index] }}` select root |
| R2-F2.12 | Controls: receiving schema `match`, plain text/concatenation, precedence, equal-text cache → unchanged | clean | `…_setter_concatenation_is_plain_text` (`spec + ""` reaches neighbor, both forms); existing eager-child, precedence and equal-text cache tests in `file_value_transclusion` pass (35/35) |
| R2-F2.13 | Sibling: setter whole value `{{ ok ? spec : other }}` / `{{ spec || 'x' }}` (both forms) → selected arm's file | fixed | `…_setter_ternary_arm`, `…_setter_or_left`, `…_setter_or_right`, both forms |
| R2-F2.14 | Sibling: setter constructors `{{ [spec] }}` / `{{ {a: spec} }}` → per-leaf identity, as for frontmatter | fixed | `…_setter_constructors_carry_each_leaf`: dot form `{{ [spec] }}`/`{{ {a: spec} }}`; object form uses JSON5 list/object around `"{{ spec }}"` because an object member holding a constructor template is inserted as text |
| R2-F2.15 | Sibling: chained computed selectors `dict[chosen].path`, `(files)[index]` → root file | fixed | `…_setter_computed_key_then_member` (`nested[chosen].x`), `…_setter_parenthesized_base_index` (`(files)[index]`) |
| R2-F2.16 | Sibling: computed index inside `::map` scope → item-selected file | fixed | `…_setter_computed_index_in_a_map_reads_the_item`: `::map` with `files[i]` yields the plain item then the bound item, both forms |
| R2-F2.17 | Effect guard: setter whose expression contains a function call or callback → not reevaluated; plain lookup | fixed | `…_setter_with_a_call_is_plain_text`: `files[length(files) - 1]` is not reevaluated and reaches the neighbor in both forms; predicate has no `_` arm so a new call-bearing variant forces a decision |
| R2-F2.18 | Docs: `darkmatter/docs/topics/transclusion.md` copy definition and `.claude/skills/darkmatter/compose.md` setter notes → state computed/negative selectors carry identity and calls do not | fixed | `darkmatter/docs/topics/transclusion.md` lists computed/negative indexes, keys, ternary, `||`, constructor leaves with a `files[-1]` example and states a call is plain text; `.claude/skills/darkmatter/compose.md` describes `call_free` |
| R2-F2.19 | Found late: object-form setter whose `{{ }}` contains the option's own quote character, e.g. `set='{ bound_copy: "{{ spec \|\| 'x' }}" }'` (and dot-form equivalent): `bind_setter_files` rescans the raw authored line with `scan_darkmatter_directives`, which ends the option at the inner quote, while composition interpolates first → identity carried as for other copies | fixed | Dot form was affected too (scanner closes a quote followed by whitespace). `bind_setter_files` now masks each `{{ … }}`/`{{{ … }}}` span with a quote-free private-use token before `scan_darkmatter_directives`, and restores template text into dot values and JSON5 leaves; shared scanner grammar unchanged. Tests `…_setter_template_holding_the_option_quote_carries_the_binding` (single/double quote, dot/object, multi-template line; failed before the fix), `…_built_text_holding_the_option_quote_is_plain_text` control, `…_template_holding_the_option_quote_reaches_every_consumer` (composition, reference check, preflight) |
| R2-F2.20 | Found late: `darkmatter/lib/src/markdown/reference/graph.rs` pending-shell-input target map scans the raw authored body, so a quoted `::file '{{ a \|\| 'b' }}'` target could be cut at the inner quote | disputed | No spec authority: this map decides whether a target reads a pending shell output and carries no file identity. The quote-inside-template reading is a property of the shared directive scanner used raw by about 15 consumers (`grep -rn "scan_darkmatter_directives\w*(" darkmatter/lib/src`), not of the file-value contract; changing that grammar is a separate decision. Not reproduced |

> **inventory complete:** 37 rows

### Outcome

**Complete.** Elapsed about 4 h 43 min (11:17 to 16:00).

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Every instance row is closed. The only disputed row is R2-F2.20, a late-found site outside the file-identity class. No finding or child remains open.

Final verification on Linux:

- `just test` in `darkmatter`: 21577 passed. The run had 7 slow tests, all `darkmatter-lsp::l1` Claudine/lifecycle DMLS cases at 5.0–6.0 s under load. Run alone, all 7 took 3.8–4.7 s, so they are load-sensitive and were not chased.
- `just test` in `claudine`: 18239 passed (first run 3 `shipped_artifacts` failures, fixed by `just shipped-schemas`, see R2-F1.11). Of the 575 slow tests, the 4 recorded in review-2's "Reported slow tests" table ran at 13.2, 11.4 and about 7–8 s, unchanged from earlier measurements. The rest were recorded at a host load average of about 18 from other sessions, a count within this branch's earlier full runs (532–921), with per-test times matching history (for example `dry_run_body_mode::admitted_standalone_task_group_registers` 11.0 s against 10.0–13.1 s). No new attempt was made.
- `just test` in `simplified-schema`: 2370 + 2857 passed.
- `just lint` in `darkmatter`, `claudine` and `simplified-schema`: clean.
- `just check-tier-coverage` for `darkmatter`, `claudine` and `simplified-schema`: no stranded tests.

Cross-OS check (required: path handling, and Simplified Schema widens the blast radius past three packages). `just cross-check <pkg> --os <os>` ran for `simplified-schema`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine` and `claudine-cli`:

- macOS (bolt): all six packages passed: 2857, 15360, 3461, 2737, 8388 and 9529 tests.
- WSL (build-wsl): all six passed: 2857, 15359, 3459, 2736, 8388 and 9530 tests, 12 slow. The first two `claudine-cli` attempts stopped before testing because the rig's disk was full. `just sweep build-wsl` reclaimed about 29 GiB of incremental caches, and the third attempt passed.
- Windows (build-win): 2856, 15269, 3434, 8289 and 8087 passed. `darkmatter-lsp` had 2729 of 2730 pass. `claudine_editor_parity::depth4_start_then_branch_hovers_generated_verbs_and_parameters` timed out at 16.7 s in the package run ("presentations still outstanding after 10s"). Rerun alone, it passed in 6.56 s, so it is load-sensitive and slow on Windows. It is a pre-existing editor-parity test this repair does not touch; no speed attempt was made.
