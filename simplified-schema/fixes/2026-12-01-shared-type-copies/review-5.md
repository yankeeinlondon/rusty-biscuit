---
$schema: "feature-review.yaml"
ready: false
findings:
  - id: R5-F1
    priority: high
    description: Stored types report redundant size limits and reject a valid key exclusion
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.2-sol"
recurrence: false
created: "2026-12-02T06:44:18+00:00"
spec: "2026-12-01-shared-type-copies/spec.md"
implemented: false
description: "A **fix** review of `2026-12-01-shared-type-copies/spec.md`"
fix: "2026-12-01-shared-type-copies/review-5.md"
previous: "2026-12-01-shared-type-copies/review-4.md"
---

# Review 5 — Shared type copies

**The fix is not production ready.** Both review 4 repairs are verified. A new high finding affects named objects and lists with constraints at their use sites. Storing the type can add a redundant validation error, change which root-union alternative reports the error, or prevent a valid schema from preparing. The existing per-use copying rule provides a repair without an author decision.

## Previous Finding Verification

The required instances for review 4 are the child rows in its [repair ledger](./review-4.md#finding-ledger). Earlier rows record the status of the reported instances from each earlier review.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R4-F1 — Editor authoring features can use a different schema file from validation | R4-F1.1–R4-F1.11 | verified fixed | The headless generation suite passed. .1–.2 cover Markdown and whole-YAML reference previews, hover, and navigation for scalar and union forms. .3 covers property and composition imports, including both replacement-library shapes. Spreads, transitive alias links, and related locations consume the same retained catalog. .4 and .8 cover suggestion lint and standalone schema authoring. .5 passed the library's cold and warm recording controls. .6–.7 passed the watcher, registry, bundle admission, and compiled configuration controls. For .9 the passive assembly receives the same read and selection snapshot as the authoring readers. For .10 the worker uses recorded values, the registry holds a read scope, and navigation reads the prepared facts. .11 documents reuse of successful selections and subsequent invalidation. [Generation tests](darkmatter/dmls/tests/l1/generation_reads.rs), [public recording tests](simplified-schema/lib/tests/l1/template_replay.rs), [Markdown assembly and passive retry](darkmatter/dmls/src/overlay/mod.rs#L1621), [YAML preparation](darkmatter/dmls/src/overlay/yaml_contract.rs#L431), [editor reference guide](darkmatter/dmls/docs/file-references.md#schema-references). | None for the recorded instances. |
| R4-F2 — Storing nested types can reorder expression completions | R4-F2.1–R4-F2.10 | verified fixed | The headless fixture passed for all-stored, mixed, and all-inline forms. .1–.4 cover both local spellings, map and filter headers, the filter option, a nested source, and function callbacks in body and frontmatter. Sort, while, and until share the callback builder, and lifecycle expression sites pass the compatibility scope through the frontmatter builder. .5–.6 compare details, interpolation `sortText`, and six hovers. .7–.9 are covered by the host and callable tests or by their inputs, which are declaration order, callable parameters, ranked key suggestions, or noniterable scalar labels. .10 matches the implementation. [Order and hover fixture](darkmatter/dmls/tests/l1/collection_editor.rs), [completion ranking](darkmatter/dmls/src/overlay/expressions.rs#L1019), [callback providers](darkmatter/dmls/src/providers/collections.rs), [frontmatter provider](darkmatter/dmls/src/providers/frontmatter.rs), [autocomplete guide](darkmatter/dmls/docs/autocomplete.md). | None for the recorded instances. |
| R3-F1 — Editor preparation can select a different schema file for the same generation | R3-F1.1–R3-F1.13 | verified fixed | Generation tests passed for Markdown, workspace triggers and kinds, and the three whole-YAML contract forms. The pending and public replay cases preserve the selected path across a closer match, removal, or replacement by a directory. Fresh operations, denied unrecorded reads, installed bundles, warm hover, compiled configuration, and authored error order retain their covered behavior. [Review 3 ledger](./review-3.md#finding-ledger), [generation tests](darkmatter/dmls/tests/l1/generation_reads.rs), [template replay](simplified-schema/lib/tests/l1/template_replay.rs), [error order](simplified-schema/lib/tests/l1/shared_error_order.rs). | None. |
| R3-F2 — Stored types change expression completion labels and details | R3-F2.1–R3-F2.13 | verified fixed | Collection fixtures passed for constrained types, both local spellings, and repeated-use details. Registered host and `current` members, function options, library guards, and CLI output passed. The event-global control still reads catalog declarations. [Review 3 ledger](./review-3.md#finding-ledger), [editor cases](darkmatter/dmls/tests/l1/collection_editor.rs), [registered host cases](darkmatter/dmls/tests/l1/host_globals.rs), [guard cases](darkmatter/lib/tests/l1/stored_type_guards.rs). | None. |
| R2-F1 — A template that returns an import loses the compatible hover | R2-F1.1–R2-F1.8 | verified fixed | The inline, referenced, trigger, and installed-host cases passed. Public replay, the written-import and value-slot controls, and verified bundle admission passed. Configuration and whole-YAML checks have no editor slot session. [Review 2 ledger](./review-2.md#finding-ledger), [editor cases](darkmatter/dmls/tests/l1/schema_slots_editor.rs), [public replay cases](simplified-schema/lib/tests/l1/template_replay.rs). | None. |
| R2-F2 — Stored named types change collection and expression diagnostics | R2-F2.1–R2-F2.17 | verified fixed | Guard narrowing, invalid-source and sort classification, member lookup, call diagnostics, and CLI and compose controls passed. The type-only branch without a production caller remains permissive by construction. [Review 2 ledger](./review-2.md#finding-ledger), [scope and guards](darkmatter/lib/tests/l1/stored_type_guards.rs), [call diagnostics](darkmatter/lib/tests/l1/shared_acyclic_consumers.rs), [editor cases](darkmatter/dmls/tests/l1/collection_editor.rs). | None. |
| R1-F1 — Standalone union validators lose schema targets named by anchors or resource IDs | R1-F1.1–R1-F1.10 | verified fixed | Direct pointers, anchors, resource IDs, dynamic references, legacy definitions, and root wrapper controls passed across strict and soft validation, default checks, caller-file projection, eager rewrite, and the CLI. [Review 1 ledger](./review-1.md#finding-ledger), [public validation cases](simplified-schema/lib/tests/l1/arm_reference_scope.rs), [caller-file cases](darkmatter/lib/tests/l1/recursive_schema_caller_files.rs), [CLI cases](darkmatter/cli/tests/l1/schema_validate_yaml.rs). | None. |
| R1-F2 — Some editor routes expose the new stored-type representation in hover | R1-F2.1–R1-F2.9 | verified fixed | The headless cases passed for explicit and kind-selected YAML, configuration, template slots, and the Claudine lifecycle and bundle. [Review 1 ledger](./review-1.md#finding-ledger), [YAML hover](darkmatter/dmls/tests/l1/yaml_document_editor.rs), [configuration hover](darkmatter/dmls/tests/l1/config_contracts.rs), [Claudine fixture](darkmatter/dmls/tests/l1/recursive_schema_editor.rs). | None. |
| R1-F3 — Editor validation and hover can read different versions of one schema | R1-F3.1–R1-F3.9 | verified fixed | The current headless suite passed for same-path edits, host publication, and both schema views advancing together on invalidation. [Review 1 ledger](./review-1.md#finding-ledger), [generation tests](darkmatter/dmls/tests/l1/generation_reads.rs). | None. |
| R1-F4 — Claudine's schema matrix exceeds the Level 1 time budget | R1-F4.1–R1-F4.20 | verified fixed | Installed and embedded matrices and independent full-bundle controls ran in the Claudine suite. The previously over-budget embedded JSON row took 1.427 s. The two split doctor tests took 3.229 s and 3.262 s. [Review 1 ledger](./review-1.md#finding-ledger), [installed matrix](claudine/lib/tests/l1/claudine_schemas_matrix.rs), [embedded matrix](claudine/lib/tests/l1/claudine_schemas_embedded.rs). | None. |
| R1-F5 — Changes to catalog type comparison skip downstream artifact freshness tests | R1-F5.1–R1-F5.5 | verified fixed | I ran the pull-request planner separately for each of the three Simplified Schema files from the ledger. Each selects both consumer freshness tests and retains the Simplified Schema source-change gates. All three freshness tests passed locally. [Review 1 ledger](./review-1.md#finding-ledger), [Darkmatter inputs](darkmatter/lib/Cargo.toml#L357), [Claudine inputs](claudine/lib/Cargo.toml#L181). | None. |

## Unblocked Findings

### R5-F1 — Stored types report redundant size limits and reject a valid key exclusion

**High. Authority — spec and regression.** The Fix section requires preserving “diagnostic codes, structured details, source locations, and order.” Section 1 says that when “a reference cannot express the inlined meaning, copy that use, including through aliases when necessary.” A document with a reusable `Settings` object limited to three keys and one use limited to two now reports both limits for a four-key object. In an untagged root union this changes the reported alternative and replaces the key-limit error with a number-type mismatch. A valid schema also fails to prepare when a use repeats the same `uncounted-keys(note)` declared by a bounded type. The identical authored files succeed or report the effective limit under the verified pre-change single-use selection. [Fix](./spec.md#fix), [per-use storage rule](./spec.md#1-store-every-structured-named-type-once), [pre-change selection control](simplified-schema/lib/tests/l1/shared_selection_projection.rs).

The defect class is **splitting constraints that need to be merged into separately compiled assertions**. Simplified Schema's [use-site eligibility check](simplified-schema/lib/src/resolve/recursive.rs#L710) allows these uses to stay references. The [reference postfix merger](simplified-schema/lib/src/resolve/recursive.rs#L902) checks contradictions against the inherited constraints but returns the use constraints separately. [Reference lowering](simplified-schema/lib/src/simplified/convert.rs#L285) makes those constraints siblings of `$ref`, so the stored body's constraints are evaluated independently. The inline path instead keeps one effective bound, deduplicates flags, and supplies the inherited key count to the exclusion. [Constraint merging](simplified-schema/lib/src/resolve.rs#L5214), [object count lowering](simplified-schema/lib/src/simplified/convert.rs#L1821).

I used a single-use import in the same form as the named-type guide and the existing Simplified Schema storage fixture. I compared the same authored source in ordinary and pre-change selection modes through the public API, and checked the shipped CLI and language server against the equivalent inline definition. The smallest failing example uses this library and document.

```yaml
# types.yaml
kind: schema
types:
  Settings:
    $constraints: { max-keys: 3 }
    a: number
    b: string
    c: string
    d: string
```

```yaml
# service.yaml
$schema:
  settings: Settings(required; max-keys(2))@./types.yaml
settings: { a: 1, b: b, c: c, d: d }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R5-F1.1 | Direct named object use in Simplified Schema strict and soft validation and `md schema validate` | Tighter, looser, and equal `max-keys`, and an overlapping `min-keys`, each with a value violating both bounds. Also tried a value between the limits with a numeric string in one child. | Emits two count problems when both apply. Equal maxima emit the same message twice. On the between-limits value, the public validator annotates the count problem with a failed post-conversion schema assertion that the inline form never performs. | Apply and report only the effective bound at that use, with the same conversion diagnostics as the merged declaration. |
| R5-F1.2 | Alias declarations and alias uses | `Alias: Settings` with the tighter postfix at use, and `Narrow: Settings(max-keys(2))` used once without another count bound. | Both emit the two competing maximum errors at the instance path. | The one effective bound survives either location of the postfix. |
| R5-F1.3 | Object key-exclusion lowering | Add `uncounted-keys: [note]` to the bounded library type and repeat it at the use. Repeat through a plain alias, then add a tighter `max-keys` at the use while repeating the exclusion. | Direct and aliased repetitions fail preparation with “`uncounted-keys` needs `min-keys` or `max-keys` on the same object.” With the tighter bound, preparation succeeds but an over-limit object yields both count diagnostics. | The identical exclusion keeps the inherited count and validates. Combined with a tighter bound, report that one effective count. |
| R5-F1.4 | Named list and aliased list lowering | A named `Row[](max(3))` used with `max(2)`, a `min` pair, and repeated `unique`. The upper-bound check includes required and optional uses. One in-bounds row has `width: "1"` for a soft conversion control. Repeat the upper-bound case through an alias of the named list. | Two upper- or lower-bound diagnostics, including the aliased maximum, or two non-unique diagnostics. The conversion control converts `width` to a number in both forms. | Report the effective bound or uniqueness once, and keep valid item conversion. |
| R5-F1.5 | Root-union diagnostic choice and nested tagged-union reporting | Put the required object in the first root alternative and `settings: number(required)` in the second. Also put the object in one nested tagged alternative. | In strict and soft validation the stored root chooses arm 1 and returns `TypeMismatch`. The inline root chooses arm 0 and returns `ConstraintViolation`. The nested tagged route chooses the correct arm but returns both counts. | Preserve the first root arm on a tie and return one count failure from the selected arm at either level. [Closest-arm scoring](simplified-schema/lib/src/validate.rs#L847). |
| R5-F1.6 | Darkmatter public Markdown validation and the editor's Markdown and whole-YAML routes | The same object. Mark it `eager` for launch and completion and test the repeated exclusion and untagged root union there too. Open the ordinary object fixture through the shipped language server on both document routes. | Darkmatter's unphased, launch, and completion reports duplicate the limit, reject the valid exclusion at preparation, and pick the second union arm. Both editor routes publish two `dm.schema.constraint` diagnostics at the same range. | Both phases and the editor see the effective constraint, the valid exclusion, and the original alternative. |
| R5-F1.7 | Controls for no postfix, distinct container, property-union arms, and unsupported value constraints | Use a bounded object without a count postfix. Put that object in a list with its own list cardinality. Put a constrained import directly in a property union. In the eligibility rules, inspect tuple and union restrictions and the separate array-container constraint path. | The unconstrained reference emits the one inherited bound. List cardinality and object key checks report at their own paths. An arm with a postfix is already copied, with the same result as the inline control. Tuples and unions with value constraints that cannot be represented already use the copy path. | Keep these controls and retain ordinary references. [Per-arm and per-use eligibility](simplified-schema/lib/src/resolve/recursive.rs#L533). |
| R5-F1.8 | Default preparation | Add `default(...)` to the required object use. Omit the instance property and try an in-bounds default and a four-key default. | Both modes accept the in-bounds default, and soft validation fills it. The invalid default includes both maximum failures in the preparation error, while the inline form reports only the effective maximum. | Keep valid defaults and report the one effective count for an invalid default. [Default validation](simplified-schema/lib/src/defaults.rs#L1318). |
| R5-F1.9 | Named-type guide | Its key-exclusion example explicitly promises a reference when the body already declares the same exclusion. | The direct and alias cases in R5-F1.3 fail preparation. The guide also presents object and list size postfixes as reference-safe without qualifying the merge. | Document when constraints must be merged in a copy, using the repaired exclusion and bound examples. [Named-type guide](simplified-schema/docs/topics/language/objects-and-named-types.md#when-one-use-is-copied-instead). |

Use the existing inlined path for affected acyclic uses and aliases when separating the assertions would change validation, conversion, or error reporting. Keep the reference for ordinary uses of the same type. An identical inherited exclusion can alternatively be removed from the use if its effective bounds already live together. Reject contradictory bounds through the existing constraint conflict path. The smallest repair is in use eligibility and alias handling. A diagnostic filter in each consumer would still leave the failed preparation and could count redundant errors when selecting an alternative. Add a public parity test that checks ordered problem codes, paths, and arm indices, plus valid and invalid defaults and a valid key-exclusion control beside an ordinary stored use. Recheck the shipped size cap after the eligibility change.

## Blocked Findings

None. The spec already authorizes copying a use whose reference would change its meaning.

## Verification

| Requirement | Evidence and level |
| --- | --- |
| Resolver selection and lowering | Level 1 through the public resolver and library. The suite covers single-use storage, alias and union flattening, composition markers, callable-only reachability, the import depth limit, required and optional null, and the accepted lower-layer `$id` refusal. R5-F1 is an additional failing public-API parity case. [Selection controls](simplified-schema/lib/tests/l1/shared_selection_projection.rs), [merge refusal](darkmatter/lib/tests/l1/recursive_schema_merge.rs). |
| Validation, defaults, conversion, and layering | Level 1. Claudine's shipped-route fixtures cover composition, inline composition, sequence, task, and group. Simplified Schema and Darkmatter cover located errors, authored preparation order, defaults at separate instance paths, precedence and provenance. The direct probes above exercise strict and soft results, unphased and phase-aware validation, and the CLI. [Validation baseline](claudine/lib/tests/l1/shared_type_validation_baseline.rs), [shared-type consumers](darkmatter/lib/tests/l1/shared_acyclic_consumers.rs), [default repair guidance](darkmatter/lib/tests/l1/composition_defaults.rs). |
| Editor completion, hover, and locations | Level 1 through headless language-server requests. The pinned loop, lifecycle item, and bundle fixture passed with checks that completion opens the newly stored definitions. Review 4's exact order and file-selection cases passed. R5-F1 adds a reproduced diagnostic parity gap in the server response. The spec has no terminal-emulator or keyboard behavior to verify. [Claudine editor fixture](darkmatter/dmls/tests/l1/recursive_schema_editor.rs), [generation tests](darkmatter/dmls/tests/l1/generation_reads.rs). |
| Shipped corpus, size, revisions, and freshness | The captured-to-current comparison found zero meaning differences and zero declaration-origin issues across 48 records. The artifacts measure 7,003 bytes for Simplified Schema, 1,221,372 for Darkmatter, and 1,132,181 for Claudine. Darkmatter's compact inline baseline is 439,721 bytes. The Level 1 freshness and pooled loop and bundle assertions passed, including Claudine's 1,300,000-byte cap. [Artifact guide](simplified-schema/docs/topics/shipped-artifacts.md), [pooled artifact checks](claudine/lib/tests/l1/shipped_artifacts.rs). |
| Input robustness | The fix changes resolution of already parsed references and types, compilation, and consumers of the compiled shape. File-format loaders and field-admission rules are unchanged. The existing YAML and registration admission suites ran at Level 1. |

The Linux Level 1 runs passed 2,786 Simplified Schema tests with its usual features, 2,323 without default features, 19,171 Darkmatter tests with 10 skipped, and 16,179 Claudine tests with 16 skipped. No test in those runs reached 5 seconds. The tier coverage check found zero stranded tests in the three areas. The direct probes used temporary files outside the worktree.

## Repair

> **started at:** 2026-12-02T07:30:52+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R5-F1 | Stored types report redundant size limits and reject a valid key exclusion | pending | |
| R5-F1.1 | Direct named object use with tighter, looser, equal `max-keys` and overlapping `min-keys` reports only the effective bound, with the merged declaration's conversion diagnostics | pending | |
| R5-F1.2 | Alias use and alias declaration (`Narrow: Settings(max-keys(2))`) keep one effective bound | pending | |
| R5-F1.3 | Repeated `uncounted-keys(note)` direct, through an alias, and with a tighter `max-keys` prepares and reports one count | pending | |
| R5-F1.4 | Named list and aliased named list with `max`/`min`/`unique` report once and keep item conversion | pending | |
| R5-F1.5 | Root union keeps the first arm on a tie; nested tagged union returns one count failure | pending | |
| R5-F1.6 | Darkmatter unphased, launch, completion, and the editor's Markdown and whole-YAML routes see the effective constraint | pending | |
| R5-F1.7 | Controls: no postfix, distinct list container, property-union arms, tuples and unions keep their current behavior | pending | |
| R5-F1.8 | Default preparation: valid default kept, invalid default reports one effective count | pending | |
| R5-F1.9 | Named-type guide documents when constraints merge in a copy | pending | |
| R5-F1.10 | Shipped artifacts: size cap and freshness rechecked after the eligibility change | pending | |
