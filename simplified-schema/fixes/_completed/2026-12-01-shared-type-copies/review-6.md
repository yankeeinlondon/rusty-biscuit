---
$schema: "feature-review.yaml"
ready: false
findings:
  - id: R5-F1
    priority: low
    description: Named-type guide incorrectly says an unconstrained use of a constrained alias is copied
    result: fixed
  - id: R6-F1
    priority: low
    description: Public Rust documentation still states the obsolete repeated-use storage rule
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.1-sol"
recurrence: true
created: "2026-12-02T08:10:10+00:00"
spec: "2026-12-01-shared-type-copies/spec.md"
implemented: true
description: "A **fix** review of `2026-12-01-shared-type-copies/spec.md`"
fix: "2026-12-01-shared-type-copies/review-6.md"
previous: "2026-12-01-shared-type-copies/review-5.md"
next: "2026-12-01-shared-type-copies/review-7.md"
implemented-by: "claude/opus"
repaired-on: "2026-12-02T08:23:15+00:00"
---

# Review 6 — Shared type copies

**The fix is not production ready under this review's readiness rules.** The previous repair fixes the validation, conversion, default preparation, and editor failures. Two documentation corrections remain. Neither needs a behavior change or an author decision.

## Previous Finding Verification

The required instances below come from review 5's repair ledger. Its completion claims were checked against the implementation, the new tests, and direct public-API and CLI runs. The remaining issue is in its documentation instance, not a recurrence of the runtime failures.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R5-F1 — Stored types report redundant size limits and reject a valid key exclusion | R5-F1.1–R5-F1.10 | partially fixed | Every behavioral instance below passes. The guide's new alias row gives an incorrect answer about whether the use remains a reference. | Correct R5-F1.9 as described under Unblocked Findings. The remaining priority is low. |
| R5-F1.1 — Direct object limits and conversion diagnostics | Tighter, looser, equal maximum; overlapping minimum; value between limits; CLI | verified fixed | `shared_merged_constraints::a_direct_object_use_reports_only_the_effective_key_bound` and `a_value_between_the_limits_converts_like_the_merged_declaration` passed in strict and soft modes. A direct `md schema validate --output json` run on the four-key fixture returned one problem at `/settings`, line 4, column 11, naming only the effective maximum of 2. | None. |
| R5-F1.2 — Alias declarations and uses | Postfix on the alias use and on the alias declaration | verified fixed | `an_alias_keeps_one_effective_bound_wherever_the_postfix_is` passed. The eligibility check follows the inherited size flag and copies the affected declaration or use. | None for validation. Storage wording is assessed separately in .9. |
| R5-F1.3 — Repeated key exclusion | Direct use, alias use, repeated exclusion plus tighter maximum | verified fixed | `a_repeated_key_exclusion_keeps_the_inherited_count` passed: the valid three-key object plus `note` prepares and validates; the tighter maximum reports once. Darkmatter's existing exclusion test keeps the ordinary use referenced and copies only the affected use. | None. |
| R5-F1.4 — Named lists and aliased lists | Required and optional maximum; alias; minimum; repeated uniqueness; item conversion | verified fixed | `a_named_list_reports_the_effective_item_bound_once` and `a_copied_named_list_still_converts_its_items` passed. Each failure is reported once, and soft validation converts `width: "1"` to a number. | None. |
| R5-F1.5 — Union diagnostic selection | Untagged root union and nested tagged union | verified fixed | `an_untagged_root_union_keeps_the_first_arm_on_a_tie` reports one constraint failure from arm 0 in strict and soft modes. `a_tagged_union_alternative_returns_one_count_failure` reports once at `/wrapper/settings`. | None. |
| R5-F1.6 — Darkmatter validation and editor routes | Unphased, launch, completion; Markdown and whole-YAML editor diagnostics | verified fixed | `shared_acyclic_consumers::a_use_site_size_constraint_over_a_bounded_type_reports_one_effective_bound_in_every_phase` passed for the bound, exclusion, and root union. Headless `recursive_schema_editor::a_size_constraint_over_a_bounded_shared_type_publishes_one_diagnostic` passed for both document routes. | None. |
| R5-F1.7 — Reference and conflict controls | No postfix; separate list container; property-union arm; unbounded body; tuple and union eligibility; contradictory bounds | verified fixed | The corresponding `shared_merged_constraints` controls passed. Ordinary uses keep their references; list cardinality counts the list separately from its objects; unbounded objects and lists match the inline report. Tuple and union value postfixes are refused by the existing eligibility checks. Contradictory bounds retain the preparation conflict. | None. |
| R5-F1.8 — Default preparation | Valid and invalid use-site defaults | verified fixed | `a_default_is_judged_against_the_effective_bound` passed: the valid default is accepted and filled in soft mode; the invalid default names only the effective maximum. | None. |
| R5-F1.9 — Named-type guide | Copy eligibility, aliases, repeated exclusion, effective bounds, conflicts, recursive exception | partially fixed | The revised merge and exclusion explanations agree with the repaired behavior. However, its `narrow@./types.yaml` row says the use is copied. Running that exact library example through the public facade produces `#/$defs/narrow`, whose stored body has `maxProperties: 2`. | Correct the alias row and distinguish copying inside a declaration from referencing that declaration at a later use. |
| R5-F1.10 — Shipped artifacts | Freshness, pooled loop and bundle references, size cap | verified fixed | All three freshness tests and Claudine's pooled-reference and size-cap tests passed. Measured sizes remain 7,003, 1,221,372, and 1,132,181 bytes. | None. |

Earlier reviews contain no outstanding blocked decisions or human rulings. Their previously repaired instances were also checked for regression in the current suites and the relevant source paths:

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R4-F1 — Editor authoring features can use a different schema file from validation | R4-F1.1–R4-F1.11 | verified fixed | `generation_reads`, `template_replay`, suggestion, standalone-schema, registered-host, and whole-YAML cases passed. Markdown authoring readers use the assembly's recorded texts and selections; whole-YAML preparation retains one selection scope. Served selections are recorded by the library. Documentation still describes that contract correctly. | None. |
| R4-F2 — Storing nested types can reorder expression completions | R4-F2.1–R4-F2.10 | verified fixed | `collection_editor::stored_nested_types_keep_the_inline_member_order_of_two_alternatives` passed, including both local spellings, callback headers and options, nested sources, body and frontmatter calls, details, ordering, and six hovers. Other callback options share the checked builder; host and option completions retain their own declaration order. | None. |
| R3-F1 — Editor preparation can select a different schema file for the same generation | R3-F1.1–R3-F1.13 | verified fixed | Generation, public replay, selection, bundle-boundary, and authored-error-order tests passed. Recorded selections survive a closer match, removal, and replacement by a directory; a later invalidation advances both views. | None. |
| R3-F2 — Stored types change expression completion labels and details | R3-F2.1–R3-F2.13 | verified fixed | Collection, host-global, `current`, option-argument, expression-guard, and shared-consumer tests passed. The presentation scope supplies display details while the ordinary scope continues to decide which members are eligible. | None. |
| R2-F1 — A template that returns an import loses the compatible hover | R2-F1.1–R2-F1.8 | verified fixed | Inline, referenced, workspace-trigger, and installed-host template cases passed, including the scalar sibling and save controls. Replay serves recorded admitted sources without evaluating slots again; bundle and unrecorded-read refusals remain intact. | None. |
| R2-F2 — Stored named types change collection and expression diagnostics | R2-F2.1–R2-F2.17 | verified fixed | Guard, sort-key, callback-member, finite-value, passive-call, compose, and CLI cases passed. The existing message choice to name a stored type remains accepted; no decision is reopened. | None. |
| R1-F1 — Standalone union validators lose schema targets named by anchors or resource IDs | R1-F1.1–R1-F1.10 | verified fixed | `arm_reference_scope`, scope unit tests, caller-file, default, eager-rewrite, and CLI controls passed. Pointers use reachable definitions; anchors, resource IDs, dynamic references, and draft-7 definitions retain the necessary broader scope. | None. |
| R1-F2 — Some editor routes expose the new stored-type representation in hover | R1-F2.1–R1-F2.9 | verified fixed | Headless YAML, configuration, template, registered-kind, and Claudine lifecycle fixtures passed. They exercise the compatibility presentation and the ordinary stored definitions together. | None. |
| R1-F3 — Editor validation and hover can read different versions of one schema | R1-F3.1–R1-F3.9 | verified fixed | Same-path edits, trigger imports, host publication, warm hover, explicit YAML contracts, workspace kinds, and template controls passed. Both views consume retained source observations. | None. |
| R1-F4 — Claudine's schema matrix exceeds the Level 1 time budget | R1-F4.1–R1-F4.20 | verified fixed | The installed and embedded matrices, full-bundle controls, and split doctor cases passed in the current Claudine package run within the timing limit. | None. |
| R1-F5 — Changes to catalog type comparison skip downstream artifact freshness tests | R1-F5.1–R1-F5.5 | verified fixed | Both downstream manifests and freshness tests retain the declared inputs for `resolve/recursive/substitute.rs`, `resolve/presentation.rs`, and `resolve/recursive.rs`. All three owner freshness tests passed. No input declaration or scope logic changed in the latest repair; review 5's individual planner checks remain applicable. | None. |

## Unblocked Findings

### R5-F1 — Named-type guide incorrectly says an unconstrained use of a constrained alias is copied

**Low, remaining instance R5-F1.9. Authority — spec.** The Documentation section requires the named-type guide to explain the eligibility rules, and section 1 requires each eligible use to reference its stored type. The revised [guide table](simplified-schema/docs/topics/language/objects-and-named-types.md#when-one-use-is-copied-instead) says `narrow@./types.yaml` does not refer to a stored body because the alias's own use of `settings` is copied. That explanation confuses two different places where the resolver decides whether to keep a reference.

I copied the guide's `settings` and `narrow: settings(max-keys(2))` definitions into a temporary library and loaded this document through Simplified Schema's public file factory and JSON Schema export:

```yaml
$schema:
  value: narrow@./types.yaml
```

The result is:

```json
{
  "properties": {
    "value": {
      "anyOf": [{ "type": "null" }, { "$ref": "#/$defs/narrow" }]
    }
  },
  "$defs": {
    "narrow": { "type": "object", "maxProperties": 2 }
  }
}
```

The excerpt omits the stored object's properties. The output is correct: the constrained `settings` use is copied into `narrow` so the limits merge; the later unconstrained use of `narrow` references that stored, merged body. The previous repair's behavioral instances all pass, so this remaining issue is low priority rather than the original high-priority validation defect.

Change that row to say **yes, it references the stored `narrow` body; the `settings(max-keys(2))` inside its declaration is copied**. Qualify the nearby alias bullet if necessary so it describes the constrained occurrence. Keep the implementation. The existing alias parity tests and the direct export above supply the necessary evidence; no new resolver machinery is needed.

### R6-F1 — Public Rust documentation still states the obsolete repeated-use storage rule

**Low. Authority — spec.** The Documentation section requires updating the resolver documentation where it describes which types are shared and removing the obsolete counting rule. Simplified Schema's public Rust documentation still tells callers that structured types are stored only when at least two authored sites reference them.

Two places retain that wording:

- The [definition-table module documentation](simplified-schema/lib/src/simplified/definitions.rs:3) says an acyclic structured type is stored when “two or more authored sites reference” it, then says every other named type inlines and produces no `$defs`.
- The [Sharing enum documentation](simplified-schema/lib/src/resolve.rs:3211), which describes the choice between ordinary storage and explicit inlining, still calls it storage of “repeated acyclic structured definitions.”

The passing public resolver case `shared_selection_projection::a_single_use_object_is_stored_and_the_projection_inlines_it` disproves the first statement directly: one ordinary use emits a definition and a reference. The [graph documentation](simplified-schema/lib/src/resolve/graph.rs), named-type guide, README, and Simplified Schema repo skill already describe ordinary storage correctly. Their repeated-use rule is explicitly limited to the editor compatibility projection, where it is still valid.

Update these two Rust documentation comments to say that ordinary preparation selects every value-reachable, acyclic structured type, subject to per-use reference eligibility. Preserve the distinct rule for the compatibility projection and the explicit inline option. This is a documentation-only repair; it needs no additional behavior tests.

## Blocked Findings

None. Both remaining repairs have a clear outcome within the spec.

## Recurrence

R5-F1 remains partially fixed because its required documentation instance, R5-F1.9 in [review 5](./review-5.md#finding-ledger), contains an incorrect alias row introduced by the repair. This is a repair-introduced documentation error, not an unchanged runtime instance or another failing size-constraint consumer. The original strict, soft, default, union-selection, phase, and editor failures no longer reproduce. The remaining repair is confined to describing the declaration and its later use separately.

R6-F1 is newly reported documentation drift concerning the original storage-count rule. It is separate from the earlier constraint-merging and editor classes.

## Spec Coverage and Verification

All behavior in this specification is appropriately verified at Level 1. The editor requirements concern returned protocol responses, so headless language-server requests exercise the relevant boundary. The spec contains no terminal-rendering, keyboard-encoding, or focus requirement that would need Level 2 or Level 3 evidence.

| Requirement | Verification and level |
| --- | --- |
| Reachable structured types, identity, aliases, composition, flattening, recursion, and the depth guard | Level 1 resolver and public-facade suites passed. The graph distinguishes value references from callable-only references. Single-use storage and the explicit inline and presentation controls passed. Definition identity, collision handling, and publication still use the existing ordered table. |
| Reference semantics and per-use copying | Level 1 required/optional/null cases and shared-selection cases passed. All 14 new `shared_merged_constraints` tests passed, including ordinary references beside a copied exclusion and a separate list-container limit. The direct CLI check confirms the effective-bound report reaches the shipped command. |
| Validation, conversion, defaults, phases, layering, and authored locations | Level 1 Simplified Schema and Darkmatter cases passed. Claudine's shipped-route fixtures cover composition, inline composition, sequence, task, and group. Default repair guidance retains both affected instance paths, layering preserves property replacement and origins, and the accepted refusal for a lower layer merged into an arm with its own `$id` remains tested. |
| Completion, hover, source observations, and diagnostic ranges | Level 1 headless editor suites passed, including the pinned loop/lifecycle/bundle fixture, newly stored-definition guards, template replay, generation reads, exact completion ordering, and both repaired size-diagnostic routes. |
| Shipped corpus meaning and declaration origins | Reran `target/shared-type-copies-baseline/tools/compare2.py` against the captured corpus and current artifacts: zero differing normalized records and zero origin problems. The comparison follows the generated acyclic references while retaining cycles. Owner freshness tests independently check current source preparation against the stored artifacts. |
| Artifact layout, pooling, revisions, and cap | The three artifacts remain 7,003 bytes (Simplified Schema, preparation revision 6), 1,221,372 bytes (Darkmatter, revision 7), and 1,132,181 bytes (Claudine, revision 9). Darkmatter's compact inline baseline remains 439,721 bytes. Claudine's 1,300,000-byte cap and pooled loop/bundle assertions passed. The latest eligibility repair changes none of these shipped payloads. |
| Current documentation | The topic pages describe single-use storage, optional references, copying, union order, the layering refusal, and measured sizes. The two remaining documentation gaps are fully listed above. |

The changes concern storage and use of already parsed type definitions. They do not add or change a file-format loader or configuration-field validator, so no new input-robustness matrix is required. Existing envelope, artifact, YAML-admission, and registration suites ran as part of Level 1 verification.

Canonical Linux verification:

- `just test` in `simplified-schema/`: 2,800 tests passed with the usual features; 2,323 passed without default features. None reached five seconds.
- `just lint` in `simplified-schema/`: passed all three feature configurations.
- `just test` in `darkmatter/`: 19,173 tests passed, ten skipped. None reached five seconds.
- `just test` in `claudine/`: 16,179 tests passed, 16 skipped. None reached five seconds; the two split doctor controls took 3.314 and 3.310 seconds.
- `just check-tier-coverage simplified-schema darkmatter claudine`: zero stranded tests. The new Simplified Schema module is declared by `tests/l1/main.rs`, the `l1` target is declared with `autotests = false`, and CI enables its required `file` feature through the normal default features.

The review's frontmatter passed `md schema validate` against `feature-review.yaml`, and `git diff --check` passed. The temporary public-API probe was removed after its result was captured. No production code, tests, artifact, or spec was changed by this review. No newly disproved statement in the implementation log required an in-place correction; the incorrect statements identified here are in the guide and Rust documentation, so they remain findings for repair.

## Repair

> **started at:** 2026-12-02T08:23:15+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R5-F1 | Named-type guide incorrectly says an unconstrained use of a constrained alias is copied. **Defect class:** documentation describes where the resolver copies a constrained occurrence without separating the occurrence inside a declaration from a later plain use of that declaration. | fixed | Both children fixed; the sweep found no other site that treats a declaration's internal copy as copying its later uses. |
| R5-F1.9a | Guide table row `narrow@./types.yaml`: expected "yes, refers to the stored `narrow` body; the `settings(max-keys(2))` inside its declaration is copied" | fixed | Row rewritten in `simplified-schema/docs/topics/language/objects-and-named-types.md` ("When one use is copied instead"). `shared_merged_constraints::an_alias_keeps_one_effective_bound_wherever_the_postfix_is` now also asserts that a plain `Narrow(required)` use lowers to a `$ref` and that `$defs.Narrow.maxProperties == 2`, which matches the reviewer's export. The same test asserts that `Alias(required; max-keys(2))` stays copied. It passed alone. |
| R5-F1.9b | Nearby alias bullet: expected to describe the constrained occurrence, not the alias's later uses | fixed | Bullet split. A postfixed alias *use* (`narrow(max-keys(1))`) copies the whole chain. An alias *declared* with a postfix copies `settings` into its own declaration, and a plain use of `narrow` refers to the stored, merged body. |
| R5-F1.9c | Sibling sweep: union guide, README, repo skills (`simplified-schema`, `darkmatter/schema.md`), Darkmatter docs, DMLS overlay docs | clean | `grep` for `narrow` and for alias-copy wording in `unions.md`, `README.md`, `.claude/skills/simplified-schema/`, and `darkmatter/docs/` found no statement that a declaration's internal copy makes its later uses copies. `unions.md` hits are the unrelated `narrows(...)` guard clause. |
| R6-F1 | Public Rust documentation still states the obsolete repeated-use storage rule. **Defect class:** comments and docs that still describe ordinary storage as depending on how many authored sites use a type. | fixed | Both named sites fixed; the sweep found no other ordinary-path statement of the counting rule. |
| R6-F1.1 | `lib/src/simplified/definitions.rs` module docs: expected to say ordinary preparation stores every value-reachable acyclic structured type, subject to per-use eligibility, and to keep the projection and inline rules distinct | fixed | Rewritten. Ordinary preparation stores every value-reachable acyclic structured type however many times it is used. Each use is a reference or a copy, and an unneeded body is not emitted. The two-site rule is limited to the compatibility projection, and `Sharing::Off` stores none. The wording matches `resolve/graph.rs` and the passing `shared_selection_projection::a_single_use_object_is_stored_and_the_projection_inlines_it`. |
| R6-F1.2 | `lib/src/resolve.rs` `Sharing` enum docs: expected not to say "repeated" | fixed | Now reads "Whether an expansion stores the acyclic structured definitions a value reaches, or inlines them." The variant docs were already correct (`Automatic`: what discovery selects; `Off`: inline). |
| R6-F1.3 | Sibling sweep of the storage-count rule in `simplified-schema/lib/src`, `simplified-schema/docs`, README, both repo skills, `darkmatter/docs`, `darkmatter/lib/src`, `darkmatter/dmls/src` | clean | `grep -E "(two or more\|at least two\|twice\|repeated).{0,80}(stor\|shar\|defs\|definition)"` and the reverse order. The remaining hits are correct as written: `resolve/graph.rs:32`, `resolve/presentation.rs:8,142`, `dmls/src/overlay/schema.rs:997`, `darkmatter/docs/topics/schemas/dmls-schema-support.md:719`, guide line 928, and the simplified-schema skill row 184 all describe the editor compatibility projection or hover, where the rule still applies. `resolve.rs:3232` ("expansion runs twice") and `definitions.rs` "stored twice" errors are unrelated. The other hits concern kind-claim duplicates, discriminants, and shell aliases. |

### Outcome

**Complete**, in about 20 minutes. The repairs were confined to documentation and one test assertion, so they were made directly rather than through subagents.

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child remains open.

Verification (Linux):

- `just test` in `simplified-schema/`: 2,800 passed with default features and 2,323 passed without; none at or above 5 s.
- `just lint` in `simplified-schema/`: passed.
- `just test-slice 'test(/shipped_artifact_is_fresh/)'` in `darkmatter/` and in `claudine/`: both passed, because `resolve.rs` is a declared freshness input.
- `just check-tier-coverage simplified-schema`: 0 stranded.
- Cross-OS check skipped: the change has no OS-specific risk.
