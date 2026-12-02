---
kind: plan
total-phases: 4
created: 2026-12-01
status: planned
phase: 5
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- claudine/lib/tests/l1/shared_type_validation_baseline.rs
- claudine/lib/tests/l1/main.rs
- darkmatter/dmls/tests/l1/recursive_schema_editor.rs
- darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
- claudine
- darkmatter-lsp
- simplified-schema
- darkmatter
- darkmatter-cli
- claudine-cli
source_files_during_phase_3:
- simplified-schema/lib/src/resolve/presentation.rs
- simplified-schema/lib/src/triggers/assemble.rs
- simplified-schema/lib/src/triggers/payload_memo_tests.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/dmls/src/overlay/analysis.rs
- darkmatter/dmls/src/overlay/event_views.rs
- darkmatter/dmls/src/overlay/hosts.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/overlay/registry.rs
- darkmatter/dmls/src/overlay/schema.rs
- darkmatter/dmls/src/overlay/yaml_contract.rs
- darkmatter/dmls/src/overlay/yaml_document.rs
- darkmatter/dmls/src/providers/mod.rs
- darkmatter/dmls/tests/l1/recursive_schema_editor.rs
- darkmatter/dmls/tests/l1/claudine_editor_parity.rs
- claudine/lib/tests/l1/shared_type_validation_baseline.rs
- claudine/lib/tests/l1/shipped_artifacts.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/darkmatter/dmls.md
- .claude/skills/simplified-schema/SKILL.md
source_files_during_phase_4:
- simplified-schema/lib/src/json_shape.rs
- simplified-schema/lib/src/scope.rs
- darkmatter/lib/src/markdown/schemas/shipped.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/schemas/catalog.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/lib/src/markdown/schemas/rewrite.rs
- darkmatter/lib/src/markdown/schemas/resolve.rs
- darkmatter/lib/src/markdown/schemas/tests/embedded_sources.rs
- darkmatter/lib/src/config/schema.rs
- darkmatter/lib/tests/l1/global_catalog.rs
- darkmatter/lib/tests/l1/shipped_artifacts.rs
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/dynamic_schema_slot_template_triggers.rs
- darkmatter/lib/tests/l1/dynamic_schema_slot_template_types.rs
- darkmatter/lib/tests/l1/slot_support.rs
- darkmatter/lib/tests/l1/host_trigger_merge.rs
- darkmatter/lib/tests/l1/lifecycle_schema_parity.rs
- darkmatter/lib/tests/l1/recursive_schema_golden.rs
- darkmatter/lib/tests/l1/recursive_schema_types.rs
- darkmatter/lib/tests/l1/schemas_named_type_merge.rs
- darkmatter/lib/tests/l1/schemas_union_completion.rs
- darkmatter/lib/tests/l1/schemas_union_postfix.rs
- darkmatter/lib/tests/l1/schemas_union_typed_consumers.rs
- darkmatter/cli/tests/l1/schema_validate.rs
- claudine/lib/src/composition/schema/shipped.rs
- claudine/lib/generated/shipped.json
- claudine/lib/tests/l1/shipped_artifacts.rs
- claudine/lib/tests/l1/claudine_schema_parity.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-content-policy.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-nested.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-overlapping.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-tagged.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-action.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-claudine.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-lifecycle.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence-types.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/content-policy-schemas-content-policy.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-lifecycle.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-md-lifecycle.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-sequence.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/messenger-probe-p15-one-line.json
- claudine/cli/tests/l1/doctor.rs
docs_updated_during_phase_4:
- simplified-schema/README.md
- simplified-schema/docs/topics/conversion.md
- simplified-schema/docs/topics/language/index.md
- simplified-schema/docs/topics/language/local-type-references.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
- simplified-schema/docs/topics/shipped-artifacts.md
- simplified-schema/docs/topics/simplified-schema-struct.md
- darkmatter/docs/topics/schemas/definition.md
- darkmatter/docs/topics/schemas/dmls-schema-support.md
- darkmatter/docs/topics/schemas/schema-triggers.md
- darkmatter/dmls/docs/hover.md
- claudine/docs/topics/schemas.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/simplified-schema/SKILL.md
- .claude/skills/simplified-schema/shipped-and-identities.md
- .claude/skills/darkmatter/schema.md
source-code:
- claudine/lib/tests/l1/shared_type_validation_baseline.rs
- claudine/lib/tests/l1/main.rs
- darkmatter/dmls/tests/l1/recursive_schema_editor.rs
- darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
- darkmatter/lib/src/markdown/errors/blocks.rs
- darkmatter/lib/src/markdown/schemas/catalog.rs
- darkmatter/lib/tests/l1/composition_defaults.rs
- darkmatter/lib/tests/l1/global_catalog.rs
- darkmatter/lib/tests/l1/recursive_schema_merge.rs
- darkmatter/lib/tests/l1/shared_acyclic_consumers.rs
- darkmatter/lib/tests/l1/shared_acyclic_selection.rs
- simplified-schema/lib/src/resolve.rs
- simplified-schema/lib/src/resolve/graph.rs
- simplified-schema/lib/src/resolve/presentation.rs
- simplified-schema/lib/src/resolve/recursive.rs
- simplified-schema/lib/src/resolve/recursive/substitute.rs
- simplified-schema/lib/src/schema/layer.rs
- simplified-schema/lib/src/work_counters.rs
- simplified-schema/lib/tests/l1/bundle_resolution.rs
- simplified-schema/lib/tests/l1/isolated_constraint.rs
- simplified-schema/lib/tests/l1/main.rs
- simplified-schema/lib/tests/l1/object_composition.rs
- simplified-schema/lib/tests/l1/required_presence.rs
- simplified-schema/lib/tests/l1/root_union_assertions.rs
- simplified-schema/lib/tests/l1/shared_error_order.rs
- simplified-schema/lib/tests/l1/shared_selection_projection.rs
- simplified-schema/lib/tests/l1/template_type_imports.rs
- simplified-schema/lib/src/triggers/assemble.rs
- simplified-schema/lib/src/triggers/payload_memo_tests.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/dmls/src/overlay/analysis.rs
- darkmatter/dmls/src/overlay/event_views.rs
- darkmatter/dmls/src/overlay/hosts.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/overlay/registry.rs
- darkmatter/dmls/src/overlay/schema.rs
- darkmatter/dmls/src/overlay/yaml_contract.rs
- darkmatter/dmls/src/overlay/yaml_document.rs
- darkmatter/dmls/src/providers/mod.rs
- darkmatter/dmls/tests/l1/claudine_editor_parity.rs
- claudine/lib/tests/l1/shipped_artifacts.rs
- simplified-schema/lib/src/json_shape.rs
- simplified-schema/lib/src/scope.rs
- darkmatter/lib/src/markdown/schemas/shipped.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/schemas/rewrite.rs
- darkmatter/lib/src/markdown/schemas/resolve.rs
- darkmatter/lib/src/markdown/schemas/tests/embedded_sources.rs
- darkmatter/lib/src/config/schema.rs
- darkmatter/lib/tests/l1/shipped_artifacts.rs
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/dynamic_schema_slot_template_triggers.rs
- darkmatter/lib/tests/l1/dynamic_schema_slot_template_types.rs
- darkmatter/lib/tests/l1/slot_support.rs
- darkmatter/lib/tests/l1/host_trigger_merge.rs
- darkmatter/lib/tests/l1/lifecycle_schema_parity.rs
- darkmatter/lib/tests/l1/recursive_schema_golden.rs
- darkmatter/lib/tests/l1/recursive_schema_types.rs
- darkmatter/lib/tests/l1/schemas_named_type_merge.rs
- darkmatter/lib/tests/l1/schemas_union_completion.rs
- darkmatter/lib/tests/l1/schemas_union_postfix.rs
- darkmatter/lib/tests/l1/schemas_union_typed_consumers.rs
- darkmatter/cli/tests/l1/schema_validate.rs
- claudine/lib/src/composition/schema/shipped.rs
- claudine/lib/generated/shipped.json
- claudine/lib/tests/l1/claudine_schema_parity.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-content-policy.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-nested.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-overlapping.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/authored-union-tagged.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-action.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-claudine.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-lifecycle.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence-types.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/claudine-schemas-sequence.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/content-policy-schemas-content-policy.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-lifecycle.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-md-lifecycle.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-sequence.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/messenger-probe-p15-one-line.json
- claudine/cli/tests/l1/doctor.rs
documentation:
- simplified-schema/README.md
- simplified-schema/docs/topics/conversion.md
- simplified-schema/docs/topics/language/index.md
- simplified-schema/docs/topics/language/local-type-references.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
- simplified-schema/docs/topics/shipped-artifacts.md
- simplified-schema/docs/topics/simplified-schema-struct.md
- darkmatter/docs/topics/schemas/definition.md
- darkmatter/docs/topics/schemas/dmls-schema-support.md
- darkmatter/docs/topics/schemas/schema-triggers.md
- darkmatter/dmls/docs/hover.md
- claudine/docs/topics/schemas.md
- .claude/skills/simplified-schema/SKILL.md
- .claude/skills/simplified-schema/shipped-and-identities.md
- .claude/skills/darkmatter/schema.md
- .claude/skills/darkmatter/dmls.md
completed-phase: 4
implemented: true
---

# Implementation plan for sharing structured named types

## Summary and Definition of Done

Prepare every value-reachable structured named type as a candidate for a
stored definition, including a type used once. Keep the existing rules for
recursion, composition, flattening, annotations, and per-use eligibility.
The regenerated Claudine artifact is at most **1,300,000 bytes** and its
typed and JSON Schema records point to pooled `loop` and lifecycle
`bundle` bodies. The prepared corpus compares equal in meaning and
declaration provenance to the pre-change corpus. Each regenerated artifact
matches uncached preparation, including the order and digests it serves.

Strict and soft validation, launch and completion checks, and headless DMLS
requests agree with the pre-change fixtures on verdicts, conversions,
ordered alternatives, diagnostics, authored locations, and editor output.
Every affected instance path gets a default repair. Generated JSON Schema
pointers identify their keywords in the schema for the run that emitted
them. The documented `UnsupportedMergeReference` refusal covers a lower
schema that gains `$defs` and an upper raw union arm with its own `$id`.

Complete the phases in order. Tasks in the same wave can edit their stated
files concurrently. Each delegated brief states that the entire session
tree is non-interactive. Integrate in the starting worktree and run
checkpoints serially because `just test-slice` holds a host-wide lock.
Use `just test-slice` in Darkmatter and Claudine. In Simplified Schema,
use `BISCUIT_TEST_NARROW='<filterset>' just test`; that area's two-build
recipe runs through `_test` and `test-minimal`, which the shared
`test-slice` recipe's preflight does not support.
Keep the fix active for review after Phase 4.

## Phase 1 — Capture the existing behavior

### Necessary Rules

1. **Select by value reachability.** In
   `simplified-schema/lib/src/resolve/graph.rs`, keep `Graph::nodes`,
   `edges`, `targets`, and the reachability walk from `value_sites`.
   Make `Graph::shared` select each reachable, acyclic node whose
   `is_structured` result is true. Remove `seen_sites`, `counted`, and
   the count predicate from ordinary preparation. Keep
   `discover_shape`'s assembled members and `discover_reference`'s
   signature probe handling. The graph already separates signature edges
   needed by `admit` from value edges needed by `shared`. A callable-only
   chain contributes no value-reachable definitions. Structure follows
   aliases and the contents of lists and unions. An object includes
   dictionaries, a tuple is structured, and a list of scalars stays inline.

2. **Keep the existing expansion and storage APIs.** `expand_imports`
   in `simplified-schema/lib/src/resolve.rs` keeps its first pass,
   `UseSummary`, final pass, and one-pass fast path. Keep the existing
   `MAX_IMPORT_DEPTH` of 32 at `expand_import`, the stack frames at
   `inline_base`, and the cyclic worklist.
   `resolve/recursive.rs::{can_reference, is_shareable, alias_use_keeps_reference,
   arm_keeps_reference, publish_definitions}` already check which uses
   survive, flatten named union arms in order, force inline through
   aliases when needed, and publish only referenced bodies. Keep
   `DefKey`, table scope, allocation order, and collision suffixes.
   `resolve/composition.rs::assemble` already determines winner order
   and retains the namespace and path of each winner. Leave that rule
   and authored YAML export in place. Keep `Sharing::Off` on
   `darkmatter/lib/src/markdown/schemas/catalog.rs::darkmatter_inline_baseline_with_mode`,
   the sole shipped consumer that needs the typed baseline without its
   table.

3. **Keep JSON representation and consumer semantics at their existing
   boundaries.** `simplified-schema/lib/src/simplified/convert.rs`
   already lowers refs via `reference_fragment`, wraps optional uses
   via `atom_to_schema`, hoists use-site metadata, and uses `MatchCopies`
   to enforce file matches inside root unions while retaining suggestions
   at ordinary uses. Required presence is applied by the containing
   object. Preserve definition-level and use-level annotations, including
   a description and `x-darkmatter-isolated` on the optional wrapper.
   Preserve arm order through the wrapper and ref using the scope-aware
   paths in `validate.rs::narrow_discriminated_union_problems`,
   `coerce.rs`, `defaults.rs::DefaultPlan`, and
   `simplified/query.rs::resolved_alternatives`. Extend or repair these
   paths at the common traversal boundary. A production pass that inlines
   all refs would defeat the purpose of storing them.

4. **Keep preparation errors at the authored use that would have
   failed first.** `lower_document` walks the root before
   `lower_reachable_definitions` lowers stored bodies. This can move a
   nested conversion error behind an error in a later root property.
   On an expansion or lowering failure after automatic discovery selected
   an acyclic candidate, replay on the same bound inputs with the
   presentation selection in Rule 5 and return its error when it
   reports one. A successful replay keeps the original failure visible
   as a preparation regression. Bound the replay to one attempt, share
   the current source observation and guards, and keep it out of
   successful preparation, pending-slot requests, and layer merging.
   Use the outer resolution boundary at `resolve.rs::resolving_entry`,
   the embedded preparation boundary at `lower_embedded_schema`, and
   the direct facade paths at `schema/layer.rs::{resolve_authored, select}`.
   Replay from the original bound inputs and the source texts retained
   by `resolve::buffers::recording`. Keep missing-read observations local
   to the attempt, with the active read guards and bundle checks still
   in force. Cover the ordering with an early imported object containing
   a callable value and a later
   inline callable value, complementing
   `shared_acyclic_selection.rs::a_callable_in_a_shared_body_is_rejected_at_a_use`.
   Keep typed constraint-conflict participants and source spans through
   aliases and composition by using the existing provenance merges in
   `resolve.rs::apply_import_postfix` and
   `recursive.rs::apply_reference_postfix`.

5. **Give DMLS a typed presentation projection.** Keep the previous
   presentation of inline and already shared types. DMLS
   `providers/frontmatter.rs::{alternative_line, schema_hover_details}`
   currently prints a stored object's name and body, but prints an
   inline object as `object`.
   `recursive_schema_editor.rs::hover_describes_the_shared_type_at_each_use`
   pins the former output, and its stored-union test pins the alternative
   list. A single formatter rule for all refs would change one of these
   displays. Reuse the resolver's expansion with a scoped
   `resolve::presentation::with_legacy_sharing<T>(run: impl FnOnce() -> T) -> T`.
   The module owns the compatibility selection, by unique declaring source, authored
   path, and target within each resolution, restricted to the graph's
   value-reachable bodies. Supply the authored sites to the projection
   only while it is requested. Apply its filter in `expand_imports`
   after graph admission. Keep counting outside `Graph::shared` and
   out of ordinary successful preparation and artifact generation.
   Explicit `Sharing::Off` takes precedence. Scope the mode with
   save-and-restore on drop, including nested scopes. Use the same
   representability and cyclic handling as ordinary expansion.

6. **Cache editor projection with the original observations.** DMLS
   `overlay/registry.rs::Preparation::run` prepares schema-root triggers,
   `overlay/hosts.rs::HostPreparation::run` loads installed registrations
   from verified members, and `overlay/mod.rs` calls
   `overlay/schema.rs::assemble` for the document and extension baselines.
   Build the presentation counterpart at those preparation seams using
   the same inputs, editor buffers, and dependency invalidation. Keep the
   ordinary and presentation results separate in the existing installed
   registry, installed host, and document overlay caches. Include the
   mode in `file_payload_memo::Key` in
   `simplified-schema/lib/src/triggers/assemble.rs` so a memo hit
   preserves the requested shape. Reuse retained reads and use the
   matching projection in the slot-worker and pinned
   replay assembly. Bind typed hover lookup to the projected shapes and
   their own definition tables in `providers/frontmatter.rs` and
   `providers/dsl.rs`, including union-item and interpolation hover.
   Keep validation and completion descent on the ordinary prepared view.
   Use the same live instance for both views and serve requests from
   the cached generation, with no schema file reopens in a hover.
   The built-in typed baseline already goes through the inline path.
   The DMLS registration worker loads verified source members, so the
   editor projection needs no extra field in a shipped payload. The two
   views belong to the same cache generation. An ordinary preparation
   failure remains the reported failure. A ready ordinary view with
   a failed presentation counterpart uses the ordinary view for hover
   and fails the matching presentation-parity fixture.

7. **Compare catalog shapes in their own scopes.**
   `darkmatter/lib/src/markdown/schemas/catalog.rs::{load, from_globals_record}`
   call `same_shape` for `current` and `ctx`. Its current equality
   compares ref keys, which would reject equal bodies from separately
   named files or a new ref beside an explicitly inline body. Pass both
   definition tables to `same_shape` and compare the two resolved values
   structurally. In Simplified Schema, reuse a stored-type body
   substitution for this comparison with the resolver's postfix merge
   rules. Open acyclic refs in their own tables, preserve ordered
   alternatives, value constraints and nested descriptions, ignore only
   the containing declarations' descriptions, and leave recursive refs
   as back-references compared by identity as before. Avoid subtyping
   equality, which deliberately ignores annotations and alternative order.
   Exercise equal inline and imported shapes and an unequal nested
   constraint through source loading and record acceptance in
   `darkmatter/lib/tests/l1/global_catalog.rs`.
   `GlobalDeclaration::shape` and the baseline extractor already follow
   top-level refs using `resolved_atom`.

8. **Keep one repair per affected instance path.** In
   `darkmatter/lib/src/markdown/errors/blocks.rs::schema_validation_remedy`,
   extend its existing first-seen deduplication key from pointer and
   origin to pointer, origin, and `AppliedDefault::path`. Keep the
   ordinary frontmatter fallback and repair wording.
   `schema_default_repair` in `errors/mod.rs` already names the instance
   path. `ImportEngine::default_files` and
   `EffectiveSchema::validate_converted` key provenance by authored
   properties, so both sites keep the declaring file even when the
   generated `default` keyword has one pointer. Generated pointers stay
   accurate to the active schema and may move into `$defs`.

9. **Keep merge scope and phase identities.**
   `resolve.rs::move_baseline_definitions` already refuses a receiving
   `anyOf` arm with its own `$id` when the lower schema has `$defs`.
   Exercise the single-use case with a raw second arm and assert
   `UnsupportedMergeReference` at `/anyOf/1`. Also test the control with
   the `$id` removed and the control without a lower definition table.
   Keep `MERGE_ALGORITHM_REVISION` at 1, `PROJECTION_REVISION` at 4,
   `CANONICAL_IDENTITY_REVISION` at 1, and `WIRE_VERSION` at 2.
   `merge_baseline`, `phase::{lower, merge_with_effective, make_passive}`
   and the canonical digest rules take the changed representation as
   input and keep the same behavior for fixed inputs. Ordinary whole
   property replacement and sticky `isolated` state stay with their
   existing owners, `merge_baseline` and Darkmatter
   `layered_isolated_keys`.

10. **Use preparation revisions 6, 7, and 9.**
    `simplified-schema/lib/src/shipped/registry.rs::PREPARATION_REVISION`
    stays at 6. The five files reached by
    `envelope.rs::EnvelopeDefinitions::prepare_uncached` have zero named
    imports and its bootstrap does not lower `schema-trigger.yaml` as a
    payload record. Bump `darkmatter/lib/src/markdown/schemas/shipped.rs`
    from 6 to 7. `schemas/darkmatter.yaml` imports the structured
    `context` type into `ctx` and `current`, and
    `catalog.rs::resolve_declaration` prepares each separately, so those
    single-use declarations change the payload. Bump
    `claudine/lib/src/composition/schema/shipped.rs` from 8 to 9. Its
    `prepare_registered` sees the newly stored `loop` and bundle bodies.
    The existing root generator owns digest and dependency fingerprint
    updates. The companion `claudine/lib/generated/globals.lifecycle.json`
    is derived from the same authored namespaces and lifecycle facts, so
    verify its bytes against the captured copy.

11. **Keep the current freshness dependency rules.** The
    `shipped_artifact_is_fresh` tests and `source-inputs` in both
    `darkmatter/lib/Cargo.toml` and `claudine/lib/Cargo.toml` already
    name `resolve.rs`, `resolve/graph.rs`, `resolve/recursive.rs`,
    `simplified/convert.rs`, and `simplified/query.rs`. Keep the
    successful payload path in those existing files and the two owners'
    `shipped.rs` files. `resolve/presentation.rs` is reached by the
    editor and preparation error paths, so it cannot change successful
    payload bytes. Repair rendering also cannot change payload bytes.
    The existing cross-package inputs cover the planned changes. Use
    normal per-owner L1 OS coverage. This work changes
    preparation of already parsed schemas and leaves the file loaders,
    schema grammar, and wire readers alone. The input robustness matrix
    is outside scope.

12. **Measure size at regeneration.** No spike. The spec already fixes
    the target and provides an estimate of about 1.13 MB. The checked-in
    starting values are 7,003 B, 1,212,723 B, and 2,418,904 B for the three
    owners in order. The compact JSON value of Darkmatter's
    `inline_baseline` is 439,721 B, measured from its payload line with
    the label, whitespace, and trailing comma removed. Use that same
    measurement after regeneration and enforce the Claudine cap with an
    artifact assertion.

### Wave 1

- [x] Capture corpus
  - Copy the current three `lib/generated/shipped.json` files and
    Claudine's lifecycle companion to
    `target/shared-type-copies-baseline` before source edits. Copy the
    working-tree bytes, which include the preceding pooling fix. Record
    owner revisions, section sizes, and inventory counts in
    `./implementation-log.md`. Run the three existing
    `shipped_artifact_is_fresh` tests before the resolver edit so the
    copies are a verified preparation baseline. Use the filter
    `test(=shipped_artifacts::shipped_artifact_is_fresh)` in each area.
  - Prepare a local comparison under the same target directory. Match
    Simplified Schema envelopes by `identity`, Darkmatter kind
    definitions by `identity` and catalog declarations by `name`,
    Claudine kinds and registered triggers by `path` and globals by
    `name`. Include Darkmatter's runtime and inline baselines, Claudine's
    `current_extension`, and the unchanged catalog/member inventories.
    Rebuild pooled tables from each record's digest lists, in their
    recorded order, using the referenced pool pairs.

- [x] Capture validation
  - Extend the tests using `claudine/lib/tests/l1/claudine_schemas.rs`'s
    `SchemaRepo::discover` and its bound document/position helpers.
    Include composition with a lifecycle stack, inline-composition with
    prompt and sections controls, sequence `level1-valid.md` and
    `both-triggers-malformed-with.md`, plus the task and group cases
    from `task_cancelled_rejects_forbidden_actions`,
    `group_cancelled_rejects_forbidden_actions`, and their imported
    counterparts in `claudine_schemas.rs`. For standalone task and group
    selection, use `kind: task` with `name: child` and `sequence: []`,
    and `kind: group` with `tasks: [{ name: leg, shell: 'echo done' }]`.
    Capture a positive and a one-edit negative per route before
    changing selection. Use
    `Prepared::{validate_strict, validate_soft}` over the effective JSON,
    `EffectiveSchema::{validate_raw_with_positions, validate_with_positions}`
    for located host reports, and
    `EffectiveSchema::validate_for_phase_with_positions` for launch and
    completion. Keep the same position map and case-specific file context
    in before and after runs.
  - Record converted values, ordered applied-default paths and values,
    kind and selected arm evidence, ordered diagnostic codes and typed
    details, instance paths, line and column, and declaring origins.
    Resolve generated pointers within the schema of each run when
    comparing the keyword and operand. Normalize temp roots to
    fixture-relative names only. Emit the report from the focused test as
    one JSON record per case and validation mode, and capture the
    `--nocapture` run under `target/shared-type-copies-baseline`.
    Keep the permanent test assertions in the checked-in suite and
    remove the comparison-only output after recording parity.

- [x] Capture editor
  - Add a baseline test to
    `darkmatter/dmls/tests/l1/recursive_schema_editor.rs` using its
    `LspWorkspace`, `completion_at`, `hover_at`, `open_text`, and
    `range_of` helpers. Install `shared.yaml`, `lifecycle-events.yaml`,
    `action.yaml`, `document.yaml`, `linking.yaml`, and
    `content-policy.yaml` from `claudine/registration` into the
    fixture's temp directory with literal `include_str!` reads. Use a
    document `$schema` that extends `common-attributes` and writes
    `loop:` with `max: 2` and a `gate` stack, and `start:` with a
    stack item containing two loose verbs (`info` and `warn`) and
    `no_error: false` so the bundle arm is selected. Change `loop.max` to
    `[bad]` for the located diagnostic. Pin complete ordered
    completion label, kind, and detail tuples, exact hover text, and the
    diagnostic code, detail, range, and hint.
  - Keep the existing named-object and recursive hovers as controls.
    Make the inline control in
    `a_shared_union_hovers_as_its_inlined_alternatives` declare the
    equivalent arms literally, since a single named use will now store
    the union. Capture before changing resolver behavior.

**Checkpoint.** The three baselines are captured from the same worktree,
their positive controls pass, and the pre-change tests reach each target
surface. Preserve the baselines across all implementation sessions.

## Phase 2 — Expand and lower shared definitions

### Wave 2

- [x] Select definitions
  - Update `Graph::shared` and `expand_imports` as in Rules 1 and 2.
    Keep the ordinary graph independent of the compatibility projection.
    Place the opt-in selector and scope in `resolve/presentation.rs`.
    Test scope restoration, selection by authored coordinates inside the
    projection, callable-only exclusion, and unchanged behavior through
    `Sharing::Off`. Preserve nested definitions through every surviving
    ref and keep the stable allocation traversal.
  - Keep reusable typed body substitution in Simplified Schema, beside
    `resolve/recursive.rs`'s reference and postfix handling. Use it for
    the structural comparison in Rule 7 and keep cycle detection local
    to each side's definition scope.

- [x] Repair diagnostics
  - Change `schema_validation_remedy` using Rule 8. Add a public
    composition regression next to
    `darkmatter/lib/tests/l1/composition_defaults.rs`'s imported
    `Holder` tests. Two written empty holder objects import the same
    holder type. Its nested
    `file(required; eager; default(./note.md))` points to an absent file.
    Assert both ordered paths, both repair lines, the common default
    pointer and origin file, and the absence of invented author
    coordinates for the inserted values. Keep the repeated-problem
    control to prove a single path still gets one repair line.
    Update the existing one-holder test to resolve its generated pointer
    back to the default keyword and assert that the pointer is now
    under `$defs`.

### Wave 3

- [x] Prove resolver
  - Update `darkmatter/lib/tests/l1/shared_acyclic_selection.rs` for
    one-use objects, dictionaries, tuples, structured lists and unions,
    parent and child references, aliases, two same-named files, callable
    signatures, and 32-level success plus the typed 33-level refusal.
    Give the callable its own structured parameter and return type
    whose nested object is reachable solely through the signature.
    Assert both are absent from the typed definitions and that a
    neighboring value type is stored.
    Assert retained reference identity and typed/JSON allocation order.
    Extend the key-exclusion cases with an alias use and an all-inline
    outcome that emits no unused definition.
  - In `simplified-schema/lib/tests/l1/object_composition.rs` and
    `isolated_constraint.rs`, cover two composed root arms using the
    same optional referenced object union, including the receiving
    description and isolated marker. Cover a named union flattened
    into two different unions with an eligible object reference at its
    authored position. Update assertions that currently assume a
    single-use list item is an inline object.
  - In `required_presence.rs` and `root_union_assertions.rs`, use
    strict and soft verdicts for omission, explicit null, valid arms
    and an invalid discriminated arm of a newly stored union. Extend
    the existing generated and eager presence fixtures to a newly
    referenced body in both phases.

- [x] Preserve error order
  - Wire Rule 4 into the resolver's preparation boundaries for ordinary
    file and embedded preparation and the `SimplifiedSchema` facade.
    Reuse error decoration for the typed failing declaration and its
    related locations. Verify the first failure with the two-callable
    fixture and cover a constrained alias that reports the inherited
    bound before the use-site bound.

- [x] Preserve layers
  - Switch both catalog `same_shape` callers to Rule 7 and update the
    shared catalog tests to expect the new outer definition and the
    same resolved baseline properties. Cover backed and inline
    declarations with equal bodies, then one differing nested bound.
  - Add the `$id` behavior and controls from Rule 9 to
    `darkmatter/lib/tests/l1/recursive_schema_merge.rs`. Extend
    `shared_acyclic_consumers.rs` to verify that a higher layer replaces
    the full property of a newly shared lower use, prunes its unused
    definition, and preserves isolation contributed by the lower layer.
    Extend that module's root-union file-match fixture with a single-use
    type and exercise both enforcing and suggesting views.

**Checkpoint.** Run focused resolver, composition, catalog, defaults,
layering and identity slices. Use source fixtures or the uncached
preparation APIs until the shipped artifacts are regenerated.

## Phase 3 — Verify the hosts

### Wave 4

- [x] Preserve editor
  - Wire the cached projection from Rules 5 and 6 through DMLS and keep
    completion and diagnostics on the ordinary definitions. Compare
    the complete Phase 1 responses, including the named-object,
    stored-union, and recursive controls. Use `refs_below` against the
    ordinary resolved fixture and the DMLS definition lookup work
    counters to show the cursor reaches the new `loop` and `bundle`
    bodies. Exercise the installed registration route with the
    `claudine_host` fixture and the real schema-root triggers with
    `claudine_editor_parity.rs`'s `claudine_schema_discovery::Fixture`.
    Compare cold assembly and a
    cached hover after updating a named-type file; the existing
    `editing_the_imported_shared_type_refreshes_every_use` fixture
    provides the watched-file path. Keep the LSP in-process.

- [x] Compare validation
  - Re-run the Phase 1 Claudine reports on ordinary prepared schemas
    and compare the reports in original order. Check that the fixture
    paths actually traverse newly stored definitions. Run the existing
    `container_schema_recursion`, `sequence_schema`, and
    `claudine_schema_shipped_corpus` coverage for deeper task/group
    defaults, phase projection, and registration selection.
  - Add targeted pooled assertions in
    `claudine/lib/tests/l1/shipped_artifacts.rs`. Resolve each payload's
    pool list before asserting body identity. For `schemas/composition.yaml`
    and each arm of `schemas/inline-composition.yaml`, require a typed
    `loop` ref and a lowered optional `loop` ref with the description and
    isolated marker at the property. Require the same pooled digest for
    the `loop` body in each of those records, separately for typed and
    JSON definitions. For `bundle`, `initialize-bundle`, and
    `cancelled-bundle`, find the definition by namespace and name and
    check that the corresponding flattened `item` and `stack` both
    point to it in their ordered arms. Check the artifact's actual
    byte length in the same test module.

**Checkpoint.** Run the in-memory DMLS and source validation slices.
Use `test(/^recursive_schema_editor::/)` and
`test(/^claudine_editor_parity::/)` in Darkmatter. Run Claudine's
`container_schema_recursion`, `sequence_schema`, and
`claudine_schema_shipped_corpus` in separate anchored slices.
Collect the fixture comparisons in the implementation log and carry the
serialized assertions forward to the regenerated artifact.

## Phase 4 — Regenerate, compare, and document

- [x] Regenerate artifacts
  - Apply the revisions in Rule 10 and run `just shipped-schemas` from
    the repository root. Use the atomic dependency order implemented in
    `scripts/shipped_schemas.py`. Keep digest generation in the existing
    owner generators. Verify Simplified Schema's original artifact and
    Claudine's lifecycle companion byte for byte, and check the
    dependency fingerprints in the two host headers against the lower
    artifacts they were generated over.
  - Compare Phase 1 and regenerated payloads. Work within each record's
    own typed and JSON definitions, match typed entries by portable
    `DefKey` and JSON entries by their scoped definition identity, and
    identify recursion from strongly connected components. Follow the
    newly stored acyclic bodies at old copy positions, including aliases,
    retaining pre-existing and cyclic references as references. Match
    keys by identity across collision renumbering. Compare pre-existing
    definition bodies too, since they can contain new refs. Merge
    use-site markers and annotations according to the expansion rules,
    compare ordered union alternatives after opening the nullable
    wrapper, and compare effective bounds and default values.
    Traverse schema-bearing keywords only so literal data that contains
    `$ref` stays untouched. Compare common definition origins and
    path-keyed default origins; verify new definition origins against the
    declarations named by their typed keys. Run the existing ordered
    served-versus-uncached round-trip tests to compare the new
    representations and stored digests directly.
  - Record all three sizes and the exact `inline_baseline` value size.
    Require the inline baseline bytes to match the captured value and
    run the typed and JSON pooled assertions. Keep the cap and all
    corpus comparisons as completion criteria.

- [x] Update documentation
  - Document single-use sharing and per-use eligibility in
    `simplified-schema/docs/topics/language/objects-and-named-types.md`,
    `language/local-type-references.md`, and `language/unions.md`.
    Update the selection summaries in `language/index.md` and the
    structured-reference file-match example in `language/types.md`.
    Update the selection diagram and show a required ref, its optional
    wrapper, and a named union flattened into another union. Link to
    the guide from the `simplified-schema/README.md` overview.
  - In `simplified-schema/docs/topics/simplified-schema-struct.md`,
    explain the scoped layering refusal and both documented workarounds
    (write the property inline in the arm or remove an unnecessary
    `$id`). Update `shipped-artifacts.md` with all measured sizes and the
    unchanged inline projection. Update the relevant resolver and
    storage comments and the simplified-schema and Darkmatter repo
    skills, including
    `.claude/skills/simplified-schema/shipped-and-identities.md` and
    `.claude/skills/darkmatter/schema.md`. Keep the authoring examples
    consistent with those guides. The Darkmatter and Claudine caller
    skills have no authored-use counting rule or example that relies
    on one, so the canonical guide and repo skill updates cover the
    documentation change.

- [x] Verify release
  - Run `just test` and `just lint` in `simplified-schema/`,
    `darkmatter/`, and `claudine/`. The Darkmatter L1 recipe includes
    DMLS and the Simplified Schema recipe includes the minimal feature
    build. Keep tests headless and use the normal per-owner L1 CI
    coverage for freshness on the repository's scheduled environments.
    Confirm the freshness inputs from Rule 11 and run
    `git diff --check`.
  - Record the test results, corpus counts, size reduction, revision
    changes, and editor/validation comparisons in
    `./implementation-log.md`. List the documented `$id` compatibility
    change and the editor projection for the post-implementation review.
    Keep the fix directory in its active location.