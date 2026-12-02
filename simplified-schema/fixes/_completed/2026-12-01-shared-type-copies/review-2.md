---
$schema: "feature-review.yaml"
ready: false
findings:
  - id: R2-F1
    priority: high
    description: A template that returns an import loses the compatible hover
    result: fixed
  - id: R2-F2
    priority: high
    description: Stored named types change collection and expression diagnostics
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.2-sol"
recurrence: true
created: "2026-12-02T03:37:10+00:00"
spec: "2026-12-01-shared-type-copies/spec.md"
implemented: true
description: "A **fix** review of `2026-12-01-shared-type-copies/spec.md`"
fix: "2026-12-01-shared-type-copies/review-2.md"
previous: "2026-12-01-shared-type-copies/review-1.md"
next: "2026-12-01-shared-type-copies/review-3.md"
implemented-by: "claude/opus"
repaired-on: "2026-12-02T03:50:20+00:00"
---

# Review 2 — Shared type copies

**The fix is not production ready.** A schema template that returns an import still changes hover. A stored union can make the language server report an error on a correctly guarded collection, while a stored alias can hide a real sort-key error. The repairs fit the existing compatibility and type-checking rules.

## Previous Finding Verification

The instance IDs below come from the repair ledger in [review-1.md](./review-1.md#finding-ledger).

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Standalone union validators lose schema targets named by anchors or resource IDs | R1-F1.1–R1-F1.10 | verified fixed | .1 passed public strict and soft validation and `md schema validate` on the anchored YAML fixture. .2 passed nested discriminant diagnostics. .3 and .9 passed anchored, resource, and dynamic-reference default checks. .4–.6 passed eager file rewrite at root and property positions and caller-path projection. .7–.8 passed direct pointer pruning, the dynamic reference control, and the whole-table wrapper check. .10 passed the root `definitions` pointer check in strict and soft validation. [Public reference-scope cases](simplified-schema/lib/tests/l1/arm_reference_scope.rs), [scope and pruning](simplified-schema/lib/src/scope.rs#L155), [CLI route](darkmatter/cli/tests/l1/schema_validate_yaml.rs#L289), [caller-file cases](darkmatter/lib/tests/l1/recursive_schema_caller_files.rs). | None. |
| R1-F2 — Some editor routes expose the new stored-type representation in hover | R1-F2.1–R1-F2.9 | verified fixed | .1–.3 passed workspace-kind and file and inline root schema hover. .4–.5 passed local and workspace-trigger template hover with a static object import plus a separate value slot. .6 passed registered kind hover. .7 and .9 passed the Darkmatter and Claudine configuration controls. .8 passed ordinary Markdown, registered host, Claudine lifecycle and completion controls. [YAML editor cases](darkmatter/dmls/tests/l1/yaml_document_editor.rs), [template controls](darkmatter/dmls/tests/l1/schema_slots_editor.rs#L705), [registered YAML kinds](darkmatter/dmls/tests/l1/registered_yaml_kinds.rs), [configuration contracts](darkmatter/dmls/tests/l1/config_contracts.rs), [recursive editor cases](darkmatter/dmls/tests/l1/recursive_schema_editor.rs). | The ledger's cases passed. R2-F1 covers a newly found sibling where the template returns the import. |
| R1-F3 — Editor validation and hover can read different versions of one schema | R1-F3.1–R1-F3.9 | verified fixed | .1–.3 and .5–.6 passed the generation tests for Markdown, trigger imports, host publication, explicit YAML contracts, and workspace kinds. .4 passed the warm-hover check. .7 passed the template's written-import read check. .8 uses compiled configuration text. For .9, the first read of each path is what `buffers::recording` keeps. I traced that recorded text into the hashes for Markdown, trigger dependencies, kind dependencies, and YAML contracts. The generation tests advance both views on a later save. [Generation tests](darkmatter/dmls/tests/l1/generation_reads.rs), [read recording](simplified-schema/lib/src/resolve/buffers.rs#L452), [Markdown hashes](darkmatter/dmls/src/overlay/mod.rs#L1745), [registry hashes](darkmatter/dmls/src/overlay/registry.rs#L583), [YAML contract hashes](darkmatter/dmls/src/overlay/yaml_contract.rs#L465). | None for the reported observations. R2-F1 concerns the hover shape even when both views use the same bytes. |
| R1-F4 — Claudine's schema matrix exceeds the Level 1 time budget | R1-F4.1–R1-F4.20 | verified fixed | The Claudine matrix cases .1–.19 passed in 1.071–1.504 seconds in the full package invocation. The reduced fixtures still run the original verdict assertions. Full-bundle controls and coverage guards passed. Both split doctor controls in .20 passed in 3.602 and 3.786 seconds. [Installed matrix](claudine/lib/tests/l1/claudine_schemas_matrix.rs), [embedded matrix](claudine/lib/tests/l1/claudine_schemas_embedded.rs). | None. |
| R1-F5 — Changes to catalog type comparison skip downstream artifact freshness tests | R1-F5.1–R1-F5.5 | verified fixed | I ran the pull-request scope planner with each of `resolve/recursive/substitute.rs`, `resolve/presentation.rs`, and `resolve/recursive.rs` as the sole changed path. Each plan includes Linux Level 1 cells for the Darkmatter and Claudine `shipped_artifact_is_fresh` tests and preserves Simplified Schema's regular lint, check and Level 1 cells. [Darkmatter inputs](darkmatter/lib/Cargo.toml), [Claudine inputs](claudine/lib/Cargo.toml). | None. |

## Unblocked Findings

### R2-F1 — A template that returns an import loses the compatible hover

**High. Authority — spec.** The Fix section requires preserving “the editor's completion and hover content and order.” The plan's rule for editor preparation also covers templates served from a completed background job. In the existing single-use object fixture, I moved `box@./types.yaml` from the written schema into a template expression. The document still validates, but hover changes from `Type: **object**` to `Type: **box**` plus the definition body. [Fix](./spec.md#fix), [editor preparation rule](./plan.md#L365), [existing object and template fixtures](darkmatter/dmls/tests/l1/schema_slots_editor.rs#L705).

The defect class is **hover falls back to the stored type when replay of a successfully resolved template cannot use the import the template returned**. Darkmatter's `SlotSession` holds the result and the values the template returned. Simplified Schema's `PendingSchema::replay` applies a policy that refuses every returned-definition file probe or read, including a read the background job already approved. Darkmatter then serves its stored type. Even a returned scalar import can prevent an unrelated object in that template from displaying inline. [Pinned resolution and fallback](darkmatter/lib/src/markdown/schemas/slots/session.rs#L618), [replay](simplified-schema/lib/src/slots/pending.rs#L321), [template read gate](simplified-schema/lib/src/slots/reads.rs#L63).

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Language server, Markdown inline `$schema` | `solo: "{{ 'box@./types.yaml' }}"` and a valid `solo.width`. | Validation accepts. Hover names `box` and prints its body. | The single use displays `object`. |
| R2-F1.2 | Language server, Markdown referencing a schema file | Move that same template into `local.yaml` and use `$schema: ./local.yaml`. | Validation accepts. Hover names `box` and prints its body. | The single use displays `object`. |
| R2-F1.3 | Language server, selected workspace trigger | Move the templated property into the matching trigger. The returned type names its sibling library. | Validation accepts. Hover names `box` and prints its body. | The single use displays `object`. |
| R2-F1.4 | Language server, selected installed host trigger | Adapt the registered `widget` fixture to return `widget@./library.yaml` from within its verified release. | Validation accepts. Hover names `widget` and prints its body. | The single use displays `object`, using the verified member's bytes. |
| R2-F1.5 | Language server, another property of a resolved inline template | `status` returns a scalar `Status` import. `solo` still imports `box` directly from the same library. | Validation accepts. The unrelated `solo` hover names `box`. | The scalar import resolves, and the single-use `solo` displays `object`. |
| R2-F1.6 | Control, local and workspace-trigger templates | A value slot loads enum members. The object import is written directly in the schema. | Existing tests retain the inline `object` hover. | Same result. |
| R2-F1.7 | Control, installed host bundle boundary | Return a listed member, an unlisted sibling, or a file outside the release. | Level 1 library and compose checks accept the verified member and report the other two at the slot. | Keep those same boundaries through presentation. |
| R2-F1.8 | Whole-YAML contracts, editor extension baselines, and static configuration and namespace definitions | A template would need a slot worker to produce a returned import. | Editor whole-YAML contract preparation supplies no slot session. Extension baselines explicitly refuse slots. The registered YAML-kind and namespace refusal controls passed. These routes cannot reach the pinned replay. | Keep these contracts. |

Capture the successful resolution's admitted file selections and exact source texts, or produce the presentation result on the worker from those same observations. Use the recorded slot values in either case. Keep permissions and verified-bundle boundaries in force, and preserve the requirement that a hover request performs no slot evaluation or fresh schema read. Add parity coverage for the four routes above, including a save that advances both views and the scalar sibling case. Qualify the repo skill's current claim that resolved templates replay successfully for presentation. [Editor replay contract](.claude/skills/darkmatter/dmls.md#schema-slots), [verified template controls](darkmatter/lib/tests/l1/host_template_bundle_scope.rs), [extension admission](darkmatter/dmls/src/overlay/schema.rs#L1239).

### R2-F2 — Stored named types change collection and expression diagnostics

**High. Authority — spec.** The Fix section requires preserving diagnostic codes, details, locations and order. Section 2 requires consumers to see the same ordered alternatives through a reference. I extracted the type of the collection source in the editor fixture into a single-use named union of `enum(disabled)` and an object with `age: number(required)`. With `when="is_object(target)"`, the language server reports `dm.collection.invalid_source` on `target`. The same declaration inline is accepted. A separate edit to the sort fixture replaced its callback's key with an object exposed through a named alias. The language server dropped the invalid sort-key diagnostic it emits for the direct object reference. [Fix and reference semantics](./spec.md#2-lower-references-with-the-same-meaning-as-the-copy), [collection editor fixture](darkmatter/dmls/tests/l1/collection_editor.rs#L477).

The defect class is **expression analysis treats an acyclic stored union or alias as one opaque type where a decision needs its concrete alternatives**. Darkmatter's expression `Shape` captures the stored reference as one alternative. Type predicates can keep the whole union when they should retain only the matching arm. Scalar equality and inequality cannot narrow its individual arms. The sort-key check opens one definition and treats a further alias as potentially any type. These paths feed collection checks and the types exposed by expression sites. [Shape construction and sorting](darkmatter/lib/src/markdown/compose/expression/scope/shape.rs#L221), [guard facts](darkmatter/lib/src/markdown/compose/expression/scope/facts.rs#L120), [collection decisions](darkmatter/lib/src/markdown/compose/collection_blocks/scopes.rs#L246).

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F2.1 | True side of a type predicate, consumed by collection source checking | `::map target when="is_object(target)"` over the named enum/object union. | `dm.collection.invalid_source` on `target`. | The object arm is iterable and the region is accepted. |
| R2-F2.2 | False side of a type predicate, consumed by collection source checking | Same union with `!is_string(target)`. | Same false diagnostic. | The guard removes the string arm and the region is accepted. |
| R2-F2.3 | Comparison with a scalar literal, consumed by collection source checking | Same union with `target != 'disabled'`. | Same false diagnostic. | Removing the sole string value leaves an iterable object. |
| R2-F2.4 | Comparison with a second subject of known finite type | Same union and a separate `disabled: literal(disabled; required)`, with `target != disabled`. | Same false diagnostic. | The finite comparison removes the string arm. |
| R2-F2.5 | Comparison with an object literal | Same union with `target == { age: 3 }`. | Same false diagnostic. | The equality guard leaves only the object arm. |
| R2-F2.6 | Sort-key classification for a callback field | A `team` array whose entries have `contact: Contact`, where `Contact` aliases an object named `Profile`. Sort by `p => p.contact`. | The alias case emits no diagnostic. The direct `Profile` control emits `dm.collection.invalid_sort_key` at `p.contact`. | Both report an object sort key at the callback expression. |
| R2-F2.7 | Controls for collection source checking | Same union with `target != null` and separately `target == 'disabled'`. | Both stored and inline declarations produce `dm.collection.invalid_source`. | The first leaves a possible scalar. The second selects a scalar. |
| R2-F2.8 | Passive member and iterable lookup after selecting a type | Direct `Profile` member lookup and the existing named schema completion and lifecycle controls. | Existing Level 1 controls still descend into the stored bodies. The collection reader's reference branch can open a named body on its own, so the false source error comes from the guard retaining a scalar alternative. | Keep lookup through named types and preserve valid guard decisions. |
| R2-F2.9 | A predicate that proves its argument suitable for a type | Analyze `is_file_type(contact)` with the alias from the sort fixture. Also check `is_file_type(choice)` with the enum/object union. | The Darkmatter type-scope API gives the object alias a `file` type. Both representations of `Choice` narrow to `file`, as its string arm can be file text. | Retain the object type for the impossible guard on `contact`, as the compatibility run does. Keep the union control. |
| R2-F2.10 | Type inferred on the equal side of a scalar comparison | Examine the type of `choice` after `choice == 'disabled'`, using the enum/object fixture. | The type-scope API still reports the whole `Choice` reference. The compatibility run reports `literal(disabled)`. | The narrowed type is `literal(disabled)`. |
| R2-F2.11 | Normal and dry-run composition | The stored union and object guard from R2-F2.1, with an actual value `target: { age: 3 }`. | Both public compose calls reject the source because its type includes `enum(disabled)`. The inline control renders `- 3` in both modes. | Both modes accept the guarded value and render `- 3`. |
| R2-F2.12 | Shipped `md compose` command for both collection directives | Run R2-F2.11 with `::map` and `::filter`. | Both stored versions exit 1 with `dm.collection.invalid_source` on the source at line 7. Both inline versions exit 0 and render `- 3`. | All four versions accept the guarded value and render `- 3`. |
| R2-F2.13 | Found in sweep: DMLS member completion for a callback variable over a stored type | fixed | `local_member_candidates` (`darkmatter/dmls/src/overlay/expressions.rs`) listed only inline object keys, so `p.` and `p.contact.` offered nothing for a stored type. It now opens references first. `collection_editor::a_local_of_a_stored_type_offers_its_declared_members` checks `p.name`, `p.contact`, and `p.contact.name`, and failed without the fix. |
| R2-F2.14 | Found in sweep: a comparison between two subjects reads finite values | fixed | `scope/facts.rs` read finite values from an unopened shape and now opens it. Exercised by the R2-F2.4 test. |
| R2-F2.15 | Found in sweep: the passive call check's argument fit over a stored type | clean | `call_check.rs` `arm_fit`/`fit` follow `Shape::Ref` through the definition table. `shared_acyclic_consumers::the_call_check_sees_through_each_use` passes with the same categories for the inlined form, one use, and two uses. |
| R2-F2.16 | Found in sweep: `ScopedType::admits` | clean | A reference arm admits any value, so it can never reject wrongly, and no production code calls it. |
| R2-F2.17 | Found in reconciliation: call-check finding text for a single stored use | fixed | Decision: a stored use's message names the type as written (`… (\`a\`) is entry, expected number …`). The inlined projection spells out the whole body. Span, category, and argument are identical, and one use equals two uses exactly. Alternative rejected: printing the opened body, which makes the message depend on how many times the type is used (the copy artifact this fix removes) and on a multi-line body. The spec preserves codes, structured details, locations, and order, not message prose, and a type used at two sites was already reported by name. The extended `shared_acyclic_consumers::the_call_check_sees_through_each_use` asserts this contract for `min(a, 5)`, `length(a.tags)`, and `upper(a)`, and passes. |

Expose acyclic alternatives for expression analysis before it decides which variants a guard leaves or whether a type can be used as a sort key. Reuse the existing reference-aware type traversal with bounded handling of recursive bodies. Preserve the compiled schema and its stored references. Exercise the same authored shape through guard analysis, collection preflight, and language server diagnostics. [Definition-aware schema queries](simplified-schema/lib/src/simplified/query.rs), [expression type shape](darkmatter/lib/src/markdown/compose/expression/scope/shape.rs#L395).

## Blocked Findings

None. Both repairs can follow the existing spec and plan.

## Recurrence

R2-F1 is a newly found sibling of [review-1.md, R1-F2](./review-1.md#r1-f2--some-editor-routes-expose-the-new-stored-type-representation-in-hover). That sweep exercised imports declared in the schema next to value slots, including local and workspace-trigger preparation. It missed file imports named by a template's returned definition, the corresponding referenced and installed-host template routes, and the effect on a static sibling. The original named instances passed. R2-F2 affects static guard and sort decisions using the ordinary type view, a separate class from hover reading the wrong view.

## Verification

| Requirement | Evidence and level |
| --- | --- |
| Type selection and lowering | Simplified Schema's Level 1 suite passed 2,769 tests with the usual features and 2,323 without default features. Tests covered single-use objects and aliases, flattened unions, composed annotations, definition pruning, required and optional uses, callable-only exclusion, and the import depth guard. |
| Validation, conversion, layering and authored locations | The recorded comparison of 140 ordered results across 20 Claudine fixtures was equal. The review reran the fixture tests with the Claudine suite, and the Darkmatter slice covered default repair at two instance paths, raw reference scope, file matching and caller file projection. The accepted refusal for a lower layer merged under an arm's own `$id` remains in scope as ruled. R2-F2 identifies additional static diagnostics outside the shipped examples. |
| Editor responses | The headless Level 1 language server is the relevant level for completion, hover and diagnostic responses. The 156-test repair slice passed. Follow-up probes found R2-F1 and R2-F2. The original Claudine fixture still exercises the stored `loop` and `bundle` bodies and compares completion order, hover and diagnostic ranges. |
| Shipped corpus, layout and size | I reran the captured-corpus comparison. There were zero differing normalized records and zero reported origin issues. All three Level 1 freshness tests passed. The checked-in artifacts measured 7,003 bytes for Simplified Schema, 1,221,372 for Darkmatter and 1,132,181 for Claudine against the 1,300,000-byte cap. Darkmatter's compact inline baseline remains 439,721 bytes. Claudine's pooled loop and bundle assertions passed. |
| Input robustness matrix | The work changes the use of already parsed schema data. The YAML and JSON loaders and field validators retain their existing rules. The Claudine repair changed the matrix fixtures, with full-bundle controls retaining the same acceptance and refusal evidence. |

### Level 1 timing

Claudine's full invocation recorded 16,179 passing assertions and 16 skips. Three tests exceeded 5 seconds while the host was loaded. A concurrently running Darkmatter slice recorded one overrun. The one-minute load reading was 29.84 on 16 cores when the overruns were observed. Each test ran alone again and finished below 5 seconds, clearing the loaded-host timing allowance. One-minute load immediately before each rerun is in the last column.

| Case | Package run or slice | Run alone | Rerun load |
| --- | ---: | ---: | ---: |
| Claudine CLI, referenced prompt uses the terminal task file in all reports | 5.472 s | 2.532 s | 15.95 |
| Claudine CLI, prompt accepts its provider flag or mapping | 6.221 s | 2.909 s | 14.83 |
| Claudine CLI, rejected group cannot register the earlier write-back | 5.071 s | 2.385 s | 13.81 |
| Darkmatter editor, generated verb calls run no actions under editor requests | 8.627 s | 4.019 s | 13.18 |

The temporary review probes used existing test targets and were removed after verification. The implementation log now records the verified behavior of returned imports in hover and stored types in expression analysis. [Implementation log](./implementation-log.md#phase-4).

## Repair

> **started at:** 2026-12-02T03:50:20+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | A template that returns an import loses the compatible hover | fixed | Class: hover falls back to the stored type whenever replaying a successfully resolved template cannot repeat a read its returned definition made, because replay refused every returned-definition read. Repair: `PendingSchema::resolve_recording` wraps the host policy in `Recording` (`simplified-schema/lib/src/slots/reads.rs`), which keeps each admitted read/probe and the exact text read inside the returned `SlotValues`. `replay` (`slots/pending.rs`) admits only the recorded reads and serves the recorded texts through the `SourceBuffers` overlay. Any other read is refused, and the result then falls back to the pinned resolution. Rejected: building a second presentation view on the worker, which would need new plumbing through `SlotSession`, the cache, and the overlays; re-asking the host policy, which re-reads disk and can disagree with validation after a save. Sweep: `SlotSession::resolve_in_mode` is the only `replay` caller. The `with_legacy_sharing` sites in `dmls/src` reach templates only through that pin. Claudine and the CLI have no replay callers. Without the fix, 6 of the 7 new DMLS tests failed. Library: new `template_replay::*` (5 tests) pass. Docs: `.claude/skills/darkmatter/dmls.md` qualifies the replay claim; `.claude/skills/simplified-schema/templates.md` and `simplified-schema/docs/topics/language/slots.md` describe recorded replay. Parity test `schema_slots_editor::a_save_of_a_returned_import_advances_both_views` passes: one open serves both views, and after a save both report the new bytes. Known limit: if a file appears at a location that was empty when probed, replay is refused and hover falls back. Unrecorded bytes are never served. |
| R2-F1.1 | Inline `$schema` template returning `box@./types.yaml`: hover shows `object` | fixed | `schema_slots_editor::an_inline_template_returning_an_import_hovers_the_single_use_inline` passes (hover `Type: **object**`). |
| R2-F1.2 | Same template in a referenced schema file: hover shows `object` | fixed | `schema_slots_editor::a_referenced_schema_files_template_returning_an_import_hovers_inline` passes. |
| R2-F1.3 | Selected workspace trigger returning a sibling-library import: hover shows `object` | fixed | `schema_slots_editor::a_selected_triggers_template_returning_a_sibling_import_hovers_inline` passes. |
| R2-F1.4 | Installed host trigger returning `widget@./library.yaml`: hover shows `object` from the verified member | fixed | `schema_slots_editor::an_installed_hosts_template_returning_a_member_import_hovers_inline_from_the_release` passes. The hover shows the verified member's description text. |
| R2-F1.5 | Scalar import returned by one property; unrelated `solo` still hovers `object` | fixed | `schema_slots_editor::a_returned_scalar_import_leaves_a_direct_single_use_import_inline` passes. It also asserts that `status: dim` is reported at `/status`. Library `template_replay::a_returned_scalar_import_leaves_a_direct_import_inline` passes. |
| R2-F1.6 | Control: value slot beside a written import keeps `object` hover | clean | These existing tests pass: `a_resolved_local_slot_keeps_…`, `a_selected_trigger_slots_single_use_object_hovers_inline_from_the_pins`, and `a_resolved_local_slots_two_views_read_its_import_once`. |
| R2-F1.7 | Control: host bundle boundary (listed member accepted, unlisted sibling and outside file refused) holds through presentation | clean | The existing `host_template_bundle_scope::*` tests pass and refuse both the unlisted sibling and the file outside the release at the slot. Bundle reads still run first during replay, so only verified member bytes are served. New `schema_slots_editor::an_installed_hosts_template_returning_an_unlisted_file_is_refused_and_never_hovered` passes. A failed resolution pins no values, so nothing replays. |
| R2-F1.8 | Control: whole-YAML contracts, extension baselines, static config/namespace routes cannot reach replay | clean | Code reading: the whole-YAML contract builds schemas with no slot session (`darkmatter/dmls/src/overlay/yaml_contract.rs`). Extension baselines refuse slots (`overlay/schema.rs`). Configuration and namespace definitions are static. The `registered_yaml_kinds::*` and `config_contracts::*` controls pass. |
| R2-F2 | Stored named types change collection and expression diagnostics | fixed | Class: expression analysis treated a stored acyclic union or alias as one opaque type where it decides which alternatives a guard keeps or whether a type can be a sort key. Repair: new `Shape::with_references_opened` (`darkmatter/lib/src/markdown/compose/expression/scope/shape.rs`) follows alias chains using a set of definitions already being opened. It flattens union bodies in order and turns a `null` arm into `nullable`. A recursive, missing, use-site-constrained, list-of-list, or unknown target stays as written. `TypeScope::refine` (`scope/mod.rs`) applies it before every guard narrows a type, and keeps the declared shape when the guard removes nothing. `arm_families` now uses the existing `resolved_alternatives` query, so the sort-key check, `of_family`, `without_family`, and `suitable_for` follow alias chains. Lowering, the compiled schema, and the artifacts are unchanged. Rejected: opening references in `Shape::of_type`, which has about 30 callers, no definition table, and would rename the declared type shown in hover; opening references separately in each narrowing operation, which duplicates the logic. Sites swept: `expression/scope/{shape,facts,mod,iterable,projection}.rs`, `collection_blocks/scopes.rs`, `call_check.rs`, and DMLS `overlay/expressions.rs`. With the fix disabled, 9 of the 10 new library tests, both DMLS tests, and the CLI test fail. The R2-F2.7 control passes either way. Regression slices passed (about 1,000 tests across scope, collection, call-check, narrowing, recursive-schema, and slot modules), and `just lint` passed in `darkmatter/`. |
| R2-F2.1 | `is_object(target)` guard over stored enum/object union: accepted | fixed | `darkmatter/lib/tests/l1/stored_type_guards.rs` `a_type_predicate_keeps_the_object_arm_of_a_stored_union`: the stored and inline forms, under both `::map` and `::filter`, render `- 3`. DMLS `collection_editor::stored_named_types_are_narrowed_and_sorted_like_inline_ones` publishes no `dm.collection.*` diagnostic. |
| R2-F2.2 | `!is_string(target)` guard: accepted | fixed | `stored_type_guards::a_negated_type_predicate_drops_the_string_arm_of_a_stored_union` passes. |
| R2-F2.3 | `target != 'disabled'`: accepted | fixed | `stored_type_guards::inequality_with_a_literal_drops_the_sole_enum_member_of_a_stored_union` passes. |
| R2-F2.4 | `target != disabled` with finite second subject: accepted | fixed | `stored_type_guards::inequality_with_a_finite_subject_drops_the_enum_arm_of_a_stored_union` passes. |
| R2-F2.5 | `target == { age: 3 }`: accepted | fixed | `stored_type_guards::equality_with_an_object_literal_keeps_only_the_object_arm_of_a_stored_union` passes. |
| R2-F2.6 | Sort by `p.contact` where `Contact` aliases object `Profile`: `dm.collection.invalid_sort_key` | fixed | `stored_type_guards::a_sort_key_through_an_object_alias_is_rejected_like_the_object`: `ByAlias` and the direct `ByProfile` control both report `dm.collection.invalid_sort_key` at the same line and column of `p.contact`. The DMLS test above reports it at line 5, in the column of `p.contact`. |
| R2-F2.7 | Controls `target != null` and `target == 'disabled'`: still `dm.collection.invalid_source` | clean | `stored_type_guards::guards_that_leave_a_scalar_still_reject_a_stored_union_source`: `target != null` and `target == 'disabled'` give `dm.collection.invalid_source` in both forms, with or without the fix. DMLS rejects `target == 'disabled'` at 5:6. |
| R2-F2.8 | Control: passive member/iterable lookup through named types | clean | Member, declaration, and spread lookup (`arm_member`, `arm_declares`, `arm_spread_fields`) and iteration (`arm_entries`, `arm_fields`) already open references. These pass: `markdown::compose::expression::scope::*` (including `a_reference_is_checked_through_its_definition`), `recursive_schema_typed_consumers`, `member_check`, `variable_type_projection`, `recursive_schema_editor`, and `shared_acyclic_consumers`. |
| R2-F2.9 | `is_file_type(contact)` keeps the object type; `is_file_type(choice)` narrows to `file` | fixed | `stored_type_guards::is_file_type_narrows_a_stored_alias_and_union_like_their_inline_copies`: `contact` keeps its declared type (not `file`) in both forms, and `choice` narrows to `file` in both forms. |
| R2-F2.10 | `choice == 'disabled'` narrows to `literal(disabled)` | fixed | `stored_type_guards::equality_with_an_enum_member_narrows_a_stored_union_to_the_literal` gives `literal(disabled)`, and `is_object(choice)` gives the object arm, in both forms. |
| R2-F2.11 | Normal and dry-run compose accept guarded stored union and render `- 3` | fixed | `stored_type_guards::a_dry_run_accepts_the_guarded_stored_union_like_composition`: normal and dry-run composition both render `- 3`. |
| R2-F2.12 | `md compose` with `::map` and `::filter` over stored union exits 0, renders `- 3` | fixed | `darkmatter/cli/tests/l1/compose_collection_controls.rs` `a_guard_narrows_a_stored_named_union_for_both_directives`: shipped `md compose` exits 0 and renders `- 3` for `::map` and `::filter`. Without the fix it exits 1. |

### Outcome

**Complete.** Elapsed: about 43 minutes (03:50–04:33 UTC).

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row remains open.

Final verification, run after the last change with no subagent running:

- `just test` in `simplified-schema/`: 2,774 passed (default features) and 2,323 passed (`--no-default-features`); none at or above 5 s.
- `just test` in `darkmatter/`: 19,133 passed and 10 skipped; none at or above 5 s.
- `just test` in `claudine/` (it depends on both changed libraries): 16,179 passed and 16 skipped; none at or above 5 s. The one-minute load reached 18.6 on 16 cores during this run.
- `just lint` in `simplified-schema/` and `darkmatter/`: pass. Claudine's sources were not changed in this cycle.
- `just check-tier-coverage simplified-schema` and `just check-tier-coverage darkmatter`: pass.
- Cross-OS check not run. The repair adds no path, process, or OS-specific code: recorded reads are compared with paths the same process resolved.
