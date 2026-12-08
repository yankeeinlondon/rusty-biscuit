---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/fixes/2026-12-06-one-state-passing-rule/spec.md"
plan: "claudine/fixes/2026-12-06-one-state-passing-rule/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
  - darkmatter/lib/src/markdown/compose/value_origin.rs
  - darkmatter/lib/src/markdown/compose/mod.rs
  - darkmatter/lib/src/markdown/mod.rs
  - darkmatter/lib/src/markdown/compose/context/options.rs
  - darkmatter/lib/src/markdown/compose/context/report.rs
  - darkmatter/lib/src/markdown/compose/util.rs
  - darkmatter/lib/src/markdown/compose/setters.rs
  - darkmatter/lib/src/markdown/compose/schema_validation.rs
  - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
  - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/inherited_frontmatter.rs
  - claudine/lib/src/composition/child_inputs.rs
  - claudine/lib/src/composition/child_inputs/tests.rs
  - claudine/lib/src/composition/types.rs
  - claudine/lib/src/composition/prepare.rs
  - claudine/lib/src/composition/mod.rs
  - claudine/lib/src/composition/coordinator/tests.rs
  - claudine/lib/src/composition/select/tests.rs
  - claudine/lib/src/composition/error/tests.rs
  - claudine/cli/src/commands/compose/prep.rs
docs_updated_during_phase_1:
  - darkmatter/docs/topics/frontmatter-recursion.md
  - darkmatter/docs/topics/compose-requests.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
  - .claude/skills/darkmatter/compose.md
  - .claude/skills/claudine/SKILL.md
packages:
  - darkmatter
  - claudine
  - claudine-cli
decisions-for-review:
  - |-
    Origins are not carried across a plain include. The plan asked that when one document includes
    another with `::file`, a value the child takes from the parent keeps a record of which file
    first wrote it. That was built for the new caller-state input but not for ordinary includes:
    there, a value the child takes is recorded as if the child wrote it, exactly as before this
    phase. Doing it for includes means threading the record through the include graph and cache
    keys at many call sites, with a real risk of changing cache behavior. Alternative: thread it
    now. If rejected, the include path (`markdown_child_options` / `inherited_child_options` in
    Darkmatter) must forward the parent's source map, and the Phase 4 include-compatibility test
    that expects a nested relative file to resolve beside its original writer depends on it.
  - |-
    The host names the kind of each explicit input. Darkmatter cannot tell a value written by a
    running step from a value given at a call, so an unnamed data override is reported as a call
    input and an unnamed `--set` as an invocation setter; a host that knows better names it with
    `with_value_tiers`. Until later phases name them, values Claudine writes at run time are
    reported as call inputs. Alternative: a separate Darkmatter input per kind. If rejected, add
    those inputs and move Claudine's writers onto them.
  - |-
    The winner record lists only values that did not come from the document itself. A value with
    no entry is the document's own. The plan describes a winner for every value. Listing every
    authored value would grow the record with the document and add nothing a reader cannot infer.
    If rejected, record a document entry for each authored key during preparation.
  - |-
    A root document's report now carries its list of isolated properties. Before, only an included
    child's report did. Claudine needs the list to know what a sender must not pass down. If
    rejected, Claudine would have to work the list out again from the schema, a second copy of the
    rule.
  - |-
    Invocation setters travel as Claudine's existing layered overrides, not as Darkmatter's
    property-path setter plan. Claudine does not use that plan today, and switching would change
    how `--set` is parsed. If rejected, convert the invocation layer to a setter plan and recheck
    every `--set` test.
  - |-
    A sender prepared without Markdown frontmatter (a whole-YAML sequence file) takes its isolated
    properties from the built-in sequence contract. The spec says the sender's schema decides;
    such a file has no schema of its own, so the built-in one stands in. If rejected, a whole-YAML
    sender would isolate nothing.
  - |-
    The old code that builds call inputs for sequence tasks and for `proxy` was left in place and
    nothing uses the new entry point yet. The plan's Phase 1 only establishes the layers; later
    phases move each caller over. If rejected, the callers must be switched in this phase, which
    is the work of Phases 2 and 3.
  - |-
    The file context a child uses for values with no recorded writer is the place the call was
    written, matching today's behavior for sequence tasks. If rejected, choose another default
    (for example the sender document) and recheck relative paths in `with:`.
message-to-agent: |-
  Phase 1 built the layers and left every caller on the old path. What exists now:
  - `claudine::composition::build_child_inputs(&DocumentInputSnapshot, CallInputs, &InvocationInputLayers)
    -> CallerInputLayers` in `claudine/lib/src/composition/child_inputs.rs`. Pure; 13 tests beside it.
  - Build a sender with `DocumentInputSnapshot::from_prepared(&PreparedComposition, ..)`; it reads the
    new `PreparedComposition::value_winners` and `isolated_keys`. Record a value written after
    preparation with `with_runtime_write`, and fallbacks with `with_local_defaults` /
    `with_received_defaults`. Build a call with `CallInputs::task(..)` or `CallInputs::lifecycle(..)`.
  - `CallerInputLayers` and `PrepareOptions` have `inherited` and `value_tiers`;
    `canonical_compose_options` passes them to Darkmatter
    (`ComposeOptions::with_inherited_frontmatter`, `with_value_tiers`).
  - Not done: `sequence/caller_values.rs::called_layers` and the lifecycle `proxy_overlay` still
    build inputs the old way. Replace them; do not add a third path.
  - A runtime write is reported at the input tier unless you name its tier in `value_tiers`.
  - Darkmatter does not carry value origins across a plain `::file` include (see
    decisions-for-review). A test that expects it will fail until that is built.
  - The child's default file context is the call site, as `called_layers` does today.
  - Read the signatures in `child_inputs.rs` before use; this note is a summary, not the contract.
---

# Implementation Log for 2026-12-06-one-state-passing-rule (6 phases)

## Phase 1

### Darkmatter Merge

- Added `ComposeOptions::with_inherited_frontmatter(values, sources)`: an ordered value map and a
  shared, path-indexed `ValueSources` map. `prepare_frontmatter_for_compose` now sends both this
  input and transclusion's existing `external_state` through one function, `merge_underlay`, which
  keeps the existing `deep_merge(..., ConflictWinner::Base)` call and the existing filled-leaf
  traversal. Inherited state applies first, so the nearer sender fills a gap before `--state`.
- New public types in `value_origin.rs`: `SourceTier`, `ValueSource` (tier, `Supplier`,
  `FileResolutionContext`), and `ValueSources`. `ValuePathSegment` became public so a host can key
  the map. A `ValueSources` entry covers its subtree until a deeper entry says otherwise.
- The winner of each value is recorded where it is chosen: the inherited and external merges, the
  directive `set` overlay, `--set` and data overrides (`prepare_frontmatter_for_compose`), setters
  (`apply_setter_plan`), data defaults (`apply_data_defaults`), and schema defaults
  (`insert_defaults`). `ComposeReport::value_winners()` exports the map and
  `ComposeReport::isolated_keys()` exports the sender-side isolation set; both are set for a
  frontmatter-only preparation and a full one. A value with no entry is the document's own.
- `ComposeOptions::with_value_tiers` lets a host name the tier of an override key. Unnamed, a
  `--set` key is `Invocation` and a data override is `Input`.
- An inherited string the receiving schema selects as a file resolves from its source's context,
  per leaf, through the existing `CallerInput` / `resolve_supplied_leaves` projection. A whole-key
  string becomes a derived caller record, as a taken data default already does.
- Graph and cache identity encode the inherited values and each source path's file context. The
  supplier and tier change no composed byte and are not encoded, matching `value_suppliers`.
- A transcluded child never receives `inherited_frontmatter` directly (`directive_child_request`
  clears it): it takes the parent's composed state less the parent's isolated keys, and a remote
  child takes nothing.

### Claudine Layers

- New module `claudine/lib/src/composition/child_inputs.rs` holds the one library entry point,
  `build_child_inputs(sender, call, invocation) -> CallerInputLayers`. It is pure: it reads a
  `DocumentInputSnapshot` (the sender's effective values, isolated keys, per-path winners, and
  local and received fallbacks), a `CallInputs` (the call's `with:` values, the file each was
  written in, and call-level fallbacks), and `InvocationInputLayers` (the original setters and
  the launch directory's file context).
- The result carries the sender's live values as `inherited` (isolated keys and values the sender
  took from a fallback are left out), `with:` values as data overrides at the input tier with one
  record per key, invocation setters layered last at the invocation tier, and fallbacks settled
  nearest first (call, then the sender's own, then the ones the sender received). A null fallback
  is skipped; an explicit null in `with:` is kept so Darkmatter clears the key.
- `DocumentInputSnapshot::from_prepared` builds a sender from a `PreparedComposition` and unions
  the registered sequence contract's isolated keys, so a whole-YAML sender and a Markdown sender
  with `sequence.*` schema properties behave alike. `with_runtime_write` records a value written
  after preparation as live state from its writer.
- `CallerInputLayers` gained `inherited` and `value_tiers`; `PrepareOptions` gained the same two
  fields and `canonical_compose_options` hands them to Darkmatter. `PreparedComposition` gained
  `value_winners` and `isolated_keys`, filled from the compose report at all three construction
  sites through `sender_authority`.
- Every new transport type prints key names only in `Debug`.
- Nothing calls `build_child_inputs` yet. The existing adapters
  (`sequence/caller_values.rs::called_layers` and the lifecycle `proxy_overlay`) are untouched;
  later phases replace them.

### Drift found

- `prepare_frontmatter_for_compose` carried a comment describing an ordering step that the code no
  longer performed. The code was taken as correct and the comment removed.

### Requirement-to-test mapping

Darkmatter Merge (`darkmatter/lib/tests/l1/inherited_frontmatter.rs` unless noted):

| Requirement | Test |
| --- | --- |
| Child-first recursive merge; the document's own value wins | `the_document_wins_and_a_gap_takes_the_inherited_value_in_child_first_order` |
| Inherited values are data and are never scanned | `an_inherited_value_is_never_scanned` |
| Each leaf of a mixed mapping resolves from its writer | `each_leaf_of_a_merged_mapping_resolves_from_the_file_that_wrote_it` |
| A mapping taken whole keeps the sources below it | `a_mapping_taken_whole_keeps_the_sources_recorded_below_it` |
| Equal values from two senders keep separate sources | `equal_values_from_two_senders_keep_their_own_sources` |
| A missing inherited file is reported at its supplier | `a_missing_inherited_file_is_reported_from_its_supplier` |
| Setters, `--set`, and data overrides outrank inherited state and report a tier | `every_explicit_input_outranks_inherited_state_and_reports_its_tier` |
| Transclusion keeps its own rule and the parent's isolation | `an_included_child_takes_the_composed_state_less_the_isolated_keys` |
| A frontmatter-only preparation exports winners and isolation | `a_frontmatter_only_preparation_reports_winners_and_isolation` |
| Inherited values and file contexts are part of graph and cache identity | `compose::context::options::tests::inherited_frontmatter_and_its_origins_participate_in_graph_and_cache_identity` |
| Existing transclusion and data-default behavior is unchanged | existing `file_interpolate`, `compose::tests::transclusion`, `data_defaults`, `supplied_value_origin` suites |

Claudine Layers (`claudine/lib/src/composition/child_inputs/tests.rs`):

| Requirement | Test |
| --- | --- |
| A target with no frontmatter takes the sender's provider, model, and topic | `a_target_with_no_frontmatter_inherits_the_routers_provider_model_and_topic` |
| Mixed mapping keeps child order, each leaf beside its writer | `a_mixed_mapping_keeps_child_order_and_resolves_each_leaf_beside_its_writer` |
| A forwarded value keeps its first supplier across two calls | `a_forwarded_value_keeps_its_first_supplier_after_two_calls` |
| Inherited text is data; a `with:` value replaces the whole key | `inherited_text_is_data_and_a_with_value_replaces_the_whole_key` |
| Invocation setter outranks `with:` and the child, and reaches isolated keys | `an_invocation_setter_outranks_with_and_the_child_and_reaches_isolated_keys` |
| Explicit null clears, then only a fallback fills | `an_explicit_null_clears_the_key_so_only_a_fallback_fills_it` |
| A fallback the sender took stays a fallback | `a_fallback_the_sender_took_stays_a_fallback_and_an_equal_authored_value_is_live` |
| Fallbacks settle nearest first; sender isolation filters them | `fallbacks_settle_nearest_first_and_the_senders_isolation_filters_them` |
| A runtime write is live state from its writer | `a_runtime_write_is_live_state_from_its_writer_even_at_the_same_value` |
| A whole-YAML sender isolates what the registered contract isolates | `a_whole_yaml_sender_isolates_what_the_registered_sequence_contract_isolates` |
| Isolation is the sender's, not the receiver's | `a_child_schema_marker_admits_the_value_and_blocks_it_on_the_next_call` |
| A wrong-typed inherited value fails the receiving schema with its registered error | `a_wrong_typed_inherited_value_fails_the_receiving_schema_with_its_registered_error` |
| No transport prints a value | `debug_output_of_every_transport_names_keys_and_never_values` |

### Gates

| Gate | Result |
| --- | --- |
| `just test --no-fail-fast` in `darkmatter/` | 20181 passed, 0 failed, 10 skipped, no slow test |
| `just test --no-fail-fast` in `claudine/` | 17147 passed, 0 failed, 16 skipped, 2 slow |
| `just lint` in `darkmatter/` | passed (includes the Zed WASM extension check) |
| `just lint` in `claudine/` | passed |
| `just check-tier-coverage darkmatter claudine` | passed, nothing stranded |
| `git diff --check` | clean |

Slices run while iterating, all green: the new `inherited_frontmatter` tests (9) and the identity
test; `test(/::file_interpolate::/) | test(/compose::tests::transclusion::/)` (182); the
data-default, supplied-origin, and section-origin tests (30); `composition::child_inputs::tests`
(13). One slice was refused at 212 tests and was split in two rather than raising
`BISCUIT_SLICE_MAX_TESTS`.

No test failed, so there is no pre-existing failure to report, and no test was skipped or ignored
by this phase.

### Slow tests

Two tests crossed 5 s in the full Claudine run and passed. Both were already recorded as slow on
earlier commits, and this phase does not touch them. A second attempt, alone, ran under the
threshold, so they are reported and left:

- `claudine-cli::l1 dry_run_body_mode::referenced_group_conflict_precedes_competing_group`:
  5.2 s in the full run, 2.6 s alone
- `claudine-cli::l1 dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`:
  5.3 s in the full run, 3.4 s alone

### Test scope

- Bracket 1 (changed declarations and their in-package dependents): `hug blast-radius` in
  `darkmatter/lib` and `claudine/lib`. The Darkmatter change modifies
  `prepare_frontmatter_for_compose`, `apply_setter_plan`, `insert_defaults`, `CallerInput::new`,
  and the options identity encoders, which nearly every compose test reaches, so no narrow slice
  covers it. Covered by the full Darkmatter suite.
- Bracket 2 (the changed areas): full `just test` in `darkmatter/` and `claudine/`.
- Bracket 3 (dependents outside the changed areas: `biscuit-icon-cli`, `biscuit-speaks-cli`,
  `biscuit-terminal-cli`, `messenger`, `playa-cli`, `research`, `sniff-cli`): not run. The
  Darkmatter public surface only grew (new types, two `ComposeOptions` builders, two
  `ComposeReport` accessors, `ValuePathSegment` made public); every new struct field is
  crate-private, so no outside struct literal or match can break. None of those packages passes
  inherited state, and behavior without it is what the full Darkmatter suite proves unchanged.
  `claudine/lint` also type-checked `messenger` and `biscuit-speaks` against the changed library.

### OS decision

Stayed on Linux. The phase adds no `#[cfg]`, starts no process, and reads or writes no file. It
does not change how a path is built or compared: it chooses which existing
`FileResolutionContext` a value resolves from, and resolution itself is unchanged. The new tests
compare paths through the repository's `canonicalize_simplified` helper. Cross-OS proof is left
to the final phase.
