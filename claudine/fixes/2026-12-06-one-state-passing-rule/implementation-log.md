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
source_files_during_phase_2:
  - claudine/cli/src/commands/compose/mod.rs
  - claudine/cli/src/commands/compose/prep.rs
  - claudine/cli/src/commands/compose/setters.rs
  - claudine/cli/src/commands/document_check/mod.rs
  - claudine/cli/src/commands/document_check/preview.rs
  - claudine/cli/src/commands/document_check/tasks.rs
  - claudine/cli/src/commands/document_check/tasks/tests.rs
  - claudine/cli/src/commands/sequence.rs
  - claudine/cli/src/commands/wrap/sequence/container.rs
  - claudine/cli/src/commands/wrap/sequence/iterate.rs
  - claudine/cli/src/commands/wrap/sequence/jit.rs
  - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
  - claudine/cli/src/commands/wrap/sequence/mod.rs
  - claudine/cli/src/commands/wrap/sequence/phase1c.rs
  - claudine/cli/src/commands/wrap/sequence/task_run.rs
  - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
  - claudine/cli/tests/l1/compose_caller_file_provenance.rs
  - claudine/cli/tests/l1/dry_run_collection_deferrals.rs
  - claudine/cli/tests/l1/dry_run_interactive_session.rs
  - claudine/cli/tests/l1/dry_run_later_state.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/l1/provider_tail_ownership.rs
  - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
  - claudine/cli/tests/l1/sequence_frozen_graph.rs
  - claudine/cli/tests/l1/sequence_jit.rs
  - claudine/cli/tests/l1/sequence_planned_model.rs
  - claudine/cli/tests/l1/sequence_referenced_state.rs
  - claudine/cli/tests/l1/sequence_task_providers.rs
  - claudine/cli/tests/l1/supplied_launch_origin.rs
  - claudine/cli/tests/l1/task_input_precedence.rs
  - claudine/lib/src/composition/child_inputs.rs
  - claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
  - claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs
  - claudine/lib/src/composition/prepare.rs
  - claudine/lib/src/composition/schema/mod.rs
  - claudine/lib/src/composition/schema/tests.rs
  - claudine/lib/src/composition/sequence/caller_values.rs
  - claudine/lib/src/composition/sequence/document.rs
  - claudine/lib/src/composition/sequence/document/tests.rs
  - claudine/lib/src/composition/sequence/mod.rs
  - claudine/lib/src/composition/sequence/preflight/inputs.rs
  - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
  - claudine/lib/src/composition/sequence/preflight/mod.rs
  - claudine/lib/src/composition/sequence/preflight/providers.rs
  - claudine/lib/src/composition/sequence/preflight/providers/tests.rs
  - claudine/lib/src/composition/sequence/preflight/providers/tests/literal_hints.rs
  - claudine/lib/src/composition/sequence/preflight/shape.rs
  - claudine/lib/src/composition/sequence/preflight/tests.rs
  - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
  - claudine/lib/src/composition/sequence/source.rs
  - claudine/lib/src/composition/sequence/task/container_regressions.rs
  - claudine/lib/src/composition/sequence/task/mod.rs
  - claudine/lib/src/composition/sequence/task/sequence.rs
  - claudine/lib/src/composition/sequence/task/tests.rs
  - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
  - claudine/lib/src/composition/types.rs
  - claudine/lib/src/pipeline_spike/tests.rs
  - darkmatter/lib/src/markdown/compose/context/effective_state.rs
  - darkmatter/lib/src/markdown/compose/mod.rs
docs_updated_during_phase_2:
  - darkmatter/docs/topics/frontmatter-recursion.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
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
  - |-
    (Phase 2) A command-line setter given the value `null` is not passed on to documents a
    sequence calls. The spec says a setter applies to every document and defines `null` as "clear
    this value" only for a call's `with:`. A `null` setter is treated as "names no value": the
    called document keeps its own value, and a `with:` value for that key still applies. This
    matches what the product did before and what an existing test pins. Alternative: a `null`
    setter clears the key in every called document, leaving only fallbacks. If the reviewer
    prefers that, remove one null check where call inputs are built and flip the two tests that
    pin it (one library provider-prediction test, one command-line provider test).
  - |-
    (Phase 2) A called document that writes `model: ''` (an empty text) still takes the model its
    caller holds. Under the general rule a child's own non-null value wins, and `''` is a value,
    so strictly the child would have no model from its frontmatter. An empty model was already
    read as "no model named" before this work and a test pins that a task with an empty model can
    use its enclosing sequence's model, so both the launch and the dry-run prediction keep that.
    This is a rule that treats one named key specially, which the spec's last acceptance
    criterion discourages. Alternative: treat `''` as the child's value, so the model falls to
    the environment or the provider default. If rejected, remove the empty-model branch in model
    selection and in the prediction, and change that test.
  - |-
    (Phase 2) Provider selection for a task that names no provider of its own still looks at the
    enclosing sequence documents' raw `agent` and `model` text as a last resort. The plan said
    this lookup must read the same winning values as everything else, including a cleared value.
    It was left alone because the winning values now already include what a task inherits, so the
    lookup only matters when inheritance supplied nothing, and rewriting it means rewriting how
    the "provider came from the sequence" explanation is traced and shown. Known consequence:
    a task with `with: {agent: null}` can still run on the enclosing sequence's provider, which
    an existing test expects ("null inherits") but the spec says should fall only to fallbacks.
    Alternative: remove the lookup and let a cleared provider reach the picker or fail headless.
    If chosen, that test and the selection trace output change.
  - |-
    (Phase 2) For a sequence scope that is not itself a prepared document (an inline list, a
    group, rows of a data file), the record of where each of its values came from is rebuilt by
    comparing its current values with what it was handed, plus a list of keys the earlier check
    recorded as "only taken from a fallback". The plan asked that origins never be inferred from
    equal values. A fully recorded origin would need every scope to keep a report of its own
    preparation, which most scopes do not have. Known limit: a scope that received a value and
    then had the same value written again at run time reports the original supplier. Alternative:
    give every scope a recorded source map. If chosen, the scope walk in the pre-flight check and
    the task runner must carry and update that map.
  - |-
    (Phase 2) An inline list, which has no frontmatter and no schema, reads its enclosing
    document's already-resolved value for a key a command-line setter supplied, not the raw
    setter text. Example: the document types `input` as a file and the command gives
    `input=my file.md`; a shell command inside the inline list sees the absolute path, as a
    command directly in the document does. The strict reading of the rule would give the inline
    list the raw text, because setters outrank inherited values, and approval and execution then
    disagreed. A called document with its own frontmatter still gets the raw setter and resolves
    it with its own schema. If rejected, shell commands inside an inline list receive the
    unresolved text and two existing tests change.
  - |-
    (Phase 2) Inside the invoked document itself, a value its own lifecycle step writes at run
    time still replaces a command-line setter for that document's own reads, as before. Every
    document it calls receives the setter, as the spec requires. So with `word=caller` on the
    command line and a root step that sets `word: initialized`, the root reads `initialized` and
    a called prompt reads `caller`. The spec is about what a parent passes to a child and says
    in-document behavior is unchanged, so both were kept. Alternative: make the setter win inside
    the invoked document too. If chosen, the root's own preparation and several existing tests
    of run-time writes change.
  - |-
    (Phase 2) The command line's setters are recovered, where a call is built, from the inputs
    the calling scope was handed (each setter is labeled as such), and are carried as a separate
    captured copy only once a run-time write has replaced one. The plan described capturing the
    invocation once at the command and threading that one object to every call. The labels give
    the same answer with far fewer signature changes. If rejected, thread the captured invocation
    through the sequence planner, the pre-flight walk, and the task runner and delete the
    recovery from labels.
  - |-
    (Phase 2) When a root document names a whole sequence file and that file's row template reads
    no values, the root's contribution to planning is its frontmatter as written, not its
    composed values. Composing the root at that point made a failure in the root's context mask
    the referenced file's own, better-located error. Rows, shell commands, and prompts are not
    affected: they are built later from the root's composed state. Known limit: on that planning
    path a root value containing `{{ ... }}` reaches a `$state` default as text. If rejected,
    always compose the root there and accept the changed error on that route.
message-to-agent: |-
  Phase 2 moved every sequence call onto `build_child_inputs`. `called_layers` is gone. What a
  Phase 3 implementer needs:
  - The sequence side is `claudine/lib/src/composition/sequence/caller_values.rs::Sender`
    (`snapshot`, then `call`). Lifecycle `proxy`/`prep` still use `proxy_overlay` and
    `merge_frontmatter_overlay`; move them to `build_child_inputs` with
    `CallInputs::lifecycle(..)` and do not add a third path.
  - `CallerInputLayers` gained `invocation: Option<InvocationInputLayers>`.
    `InvocationInputLayers::from_layers` returns it when set, else recovers the setters from
    `value_tiers` (`SourceTier::Invocation`). `RootPlanRequest::layers`
    (`claudine/cli/src/commands/wrap/sequence/phase1c.rs`) sets it when a root runtime write
    shares the override map with a setter. A handoff must keep it, or a setter is lost after a
    write of the same key.
  - Everything that judges a document from "frontmatter plus overrides" must also read
    `inherited`, or the dry run and the launch disagree. Fixed so far: provider prediction,
    `schema::pre_validate_layered_for_mode` (new `inherited` argument), the passive preview, and
    the CLI step path (`StepScope`, `StepComposeContext`, `PromptTaskRequest` carry `inherited`
    and `value_tiers`). `compose/prep.rs` (`inherited_selection`, near the `read_selection_hints`
    call) reads the overlay and `data_defaults` only; check it when proxy/prep carry `inherited`.
  - `sequence/document.rs::handoff_data_defaults` is still used by the container proxy
    (`wrap/sequence/container.rs::run_proxy`). The earlier attempt already made it filter by the
    source's isolation only. The plan (rule 8) deletes it once handoffs carry fallbacks in the
    layers.
  - `container.rs::run_proxy` builds its `StepScope` with `inherited: None` and empty
    `value_tiers`; that is the Phase 3 gap, not an oversight.
  - Not done, recorded in decisions-for-review: `wrap/sequence/providers.rs::enclosing_target`
    still reads raw enclosing hints, and `wrap/sequence/jit.rs::step_set_overrides` still folds
    setters and runtime writes for the root's own body steps (in-document behavior).
  - Tests: the plan says to run the proxy cases of `sequence_referenced_state.rs` after Phase 3
    adopts the layers; they were left untouched and pass today on the old overlay. The new
    agreement tests are `claudine/cli/tests/l1/sequence_child_inputs_agreement.rs`; copy their
    dry/live helper shape for proxy and prep.
  - `claudine/docs/` still describes the old precedence (docs are Phase 5). Only the repo skill
    `.claude/skills/claudine/SKILL.md` ("Sequence call inputs and provider evidence") is current.
  - A full `just test` in `claudine/` takes about 11 minutes and was green (17,222 tests, none
    slow) at the end of Phase 2.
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

## Phase 2

### Starting state

The working tree already held an unfinished attempt at this phase (35 files, no log section). It
compiled. The first full `just test --no-fail-fast` in `claudine/` ran 17,147 tests with 77
failures, none slow. They fell into two groups: tests that asserted the old rule (the caller's live
value beat the child's authored value, `with:` beat an invocation setter, a child's schema blocked
incoming values, a root reference read nothing from its referrer), and real regressions in the
migrated code. The work of this session was triaging and closing those 77, then finishing the
plan's remaining items.

### What was implemented

- **Invocation projection.** `project_caller_flags` returns an `InvocationProjection`: the
  invocation setters, and the provider/model flags a data sequence takes as root `default-values`
  fallbacks. `apply_to_root` and `reload_root` put the fallbacks on the invoked root at the first
  read and at every reread; no called or handed-off document gets them projected again.
  `run_composition_inner`, `run_sequence_inner`, and `Check::run` consume it.
- **Sequence owners.** `called_layers` is deleted. Every sequence call goes through
  `caller_values::Sender` (`snapshot`, `call`) over `build_child_inputs`: the pre-flight walk
  (`preflight/mod.rs`, including `called_markdown`, `record_call_inputs`, and the new
  `whole_reference_call`), input discovery (`preflight/inputs.rs::call_layers`), the task runner
  (`task/mod.rs::call_layers_with_writes`, `task/sequence.rs`), and a root's whole `sequence:`
  reference (`whole_reference_layers`), which is now a call like any other. Deleted with it:
  `caller_defined`, `authored_default_keys`, the receiver-schema isolation unions, the per-site
  `ROOT_OVERLAY_KEYS` and declaration-name filters at the call boundary, and the pinned-`model`
  carry. Only the sender's schema isolates.
- **CLI step path.** `StepScope`, `StepComposeContext`, and `PromptTaskRequest` carry `inherited`
  and `value_tiers` beside `data_defaults`, and `step_prepare_options`, `eager_shell_preflight`,
  `execute_loop_or_single`, and `approval_compose_request` apply them. The dead second assembly
  in `task_run.rs::task_caller_records` is removed; it returns the request's retained records.
- **Passive agreement.** Provider prediction reads the inherited state (`HintLayers::inherited`)
  and ranks an invocation setter above `with:`; the passive preview carries `inherited` and
  tiers; schema pre-validation reads the inherited state.
- **Darkmatter.** One additive export, `compose::inherit_beneath`, so a reader that needs a
  child's merged values without composing uses Darkmatter's merge and Claudine holds no second
  implementation of it.

### Regressions found in the migrated code and fixed

Each was found by a test that asserted the new rule and failed.

| Defect | Fix |
| --- | --- |
| A root runtime write of a key the command line also set erased the setter for called documents. | `CallerInputLayers::invocation` keeps the setters as captured; `RootPlanRequest::layers` sets it before folding writes; `InvocationInputLayers::from_layers` prefers it. |
| A `null` setter cleared a called document's key at launch while the prediction said "missing". | `build_child_inputs` does not carry a `null` setter (decision for review). |
| A plan resolved without setters lost them for every row of a root-referenced document; input discovery prepared a root-referenced owner with no caller state. | The walk builds a root reference's layers itself (`Loader::whole_reference_call`); discovery gives a root reference call layers. |
| Preparing the referrer at plan time surfaced a context error ahead of the referenced file's own located declaration error. | The referrer is prepared only when the referenced template reads values (decision for review). |
| The dry run skipped an input a setter decides when the task's `with:` for that key was only known later. | A late `with:` key a setter decides is not late (`document_check/tasks.rs`). |
| A setter's missing file was attributed to the task's `with:` on the task's row. | The passive preview names the `with:` supplier only for keys no setter decides (`preview.rs`, `tasks.rs::schema_problem_site`). |
| An inline list read a setter's raw text where its document had resolved a file path, so approval and execution disagreed. | `CallerInputLayers::folded_values` gives a frontmatter-less list its sender's resolved value (decision for review). |
| The prediction did not let an empty `model` hint yield to the inherited model, as launch does. | `predict_key` agrees with `apply_model_input` (decision for review). |
| A late `with:` key was filled from the sender's raw template in the preview; a key the called document authors was deferred as "written earlier" though its own value wins. | `passive_prepare_options` drops late keys from the inherited layer; `tasks.rs::written_before_called`. |
| `--model` on a Markdown root stopped reaching tasks after a root `initialize` wrote `model`. | `RootPlanRequest::layers` names tiers when writes are folded in. |
| A document requiring a property only its sequence supplies passed the dry run and failed at its turn with `parameters/missing`. | `schema::pre_validate_layered_for_mode` takes the inherited state. |

### Tests

Requirement to test mapping. All are L1. The boundary is the `claudine` binary reading files and
launching a provider, so the behavior tests spawn the real CLI against a fake provider (F2); the
library tests cover prediction, discovery, and the task runner in-process (F1).

| Behavior | Tests |
| --- | --- |
| Child-authored value beats the caller's live value; an unset key inherits; `with:` forces | `sequence_referenced_state` (`authored_then_inherited!` rows for yaml/json/json5, group leg, external task, initialize, finalize, condition, runtime set, children, shell execute, shell approve, inline-in-called, mutation, caller runtime mutation; `a_calls_with_forces_the_callers_value_over_the_referenced_property`), lib `phase7::referenced_sequence_shells_use_their_own_value_then_the_callers`, `inputs::tests::a_called_templates_prompt_reads_its_own_value_then_the_callers` |
| Only the sender isolates; a child's marker blocks its own outbound call | `child_scope::{inline,referenced}_schema_receives_the_parents_value_and_sends_none_on` (the plan's named replacements), `a_schema_initialize_adds_keeps_an_inherited_runtime_value_and_sends_none_on`, lib `a_targets_isolation_marker_admits_the_value_its_caller_defines`, `an_isolated_value_only_the_invoking_document_defines_stays_missing`, `provider_tail_ownership::a_tasks_own_isolated_marker_does_not_block_the_invocations_argv` |
| Invocation setter beats `with:` on every route (dry run, approval, blacklist, live) with a no-setter control per route | all of `task_input_precedence` (rewritten), `compose_caller_file_provenance::a_sequence_cli_setter_outranks_the_same_named_task_file_input`, `child_scope::{inline,referenced}_cli_setter_outranks_explicit`, lib `a_caller_setter_outranks_task_with`, `setters_override_task_inputs_which_override_runtime_mutations` |
| A setter survives a root runtime write for called documents | `task_input_precedence::a_setter_is_approved_over_an_initialize_write`, `a_setter_is_approved_over_a_with_and_an_initialize_write` |
| A root reference is a call | `a_root_referenced_template_reads_the_referrers_property`, lib `a_referenced_template_reads_its_referrers_value_beneath_its_own`, `caller_setter_overrides_stay_static::root_reference` |
| Inherited value judged by the receiver's schema; child-authored value shields it | `*_against_an_inherited_invalid_write`, `*_keeps_its_authored_value_over_an_earlier_invalid_write`, lib `referenced_owner_schema` |
| Provider and model: setter over `with`, child-authored over caller, data-sequence flag is a fallback, authored equals fallback stays live | `sequence_task_providers` (updated rows, `identity_shell_document_agent_under_an_agent_setter`), `sequence_planned_model::{a_markdown_model_flag_survives_runtime_writes_and_outranks_task_inputs, task_model_inputs_decide_without_an_invocation_model}`, `sequence_frozen_graph::{an_authored_value_equal_to_a_fallback_remains_defined_on_the_next_call, a_value_taken_from_a_fallback_yields_to_a_nearer_fallback_on_the_next_call}` |
| Preview, pre-flight, and execution agree; a later write is checked at execution; a dry run fires no event | new `sequence_child_inputs_agreement` (16 tests: inherited required property and its missing control; wrong-type inherited value with authored and `with:` controls; competing file targets resolving beside their writers; competing shell runners with approval on the winner; later invalid and valid writes; a required key only a later row writes is deferred; no lifecycle event in a dry run) |
| Inline list and extracted list agree; relative paths in moved rows | existing `sequence_list_parity` (unchanged, green), `sequence_shell_templates::shell_schema_owner_*` |
| Darkmatter export contract | `effective_state::tests::inherit_beneath_keeps_the_child_and_fills_only_its_gaps` |

The plan's slice
`test(sequence_list_parity) | test(dry_run_file_choices) | test(/sequence_referenced_state::.*_schema_/)`
passes within the full run.

Input robustness matrix: not applicable. No file loader, parser, or validator was added or
changed; `default-values` and `with:` shapes keep `grammar.rs::validate_default_values` and the
lifecycle action parser unchanged, and no error code, typed detail, or located-diagnostic
construction was added or moved (both `located_diagnostic_guard` tests pass untouched).

### Gates

- `claudine/`: `just test --no-fail-fast` ran 17,222 tests, 17,222 passed, 16 skipped, none at or
  above 5 s. Three full runs in the session: 77 failed, then 1 failed, then 0.
- `claudine/`: `just lint` exit 0. Repository root: `just check-tier-coverage claudine` exit 0,
  0 stranded.
- `darkmatter/`: `just test --no-fail-fast` ran 20,182 tests, all passed, 10 skipped, none slow;
  `just lint` exit 0.
- No failures skipped and none pre-existing. No test was load-sensitive. No slow tests, so no
  slow-test attempts were needed. `just slow-tests fresh` exits 1 because files were touched
  after the last recorded run; it is not a gate and the runs above are the record.

Test scope by bracket:

1. Bracket 1 (changed symbols): skipped. The change touches the input layers of every sequence
   call, well over 200 dependent tests, so work started at bracket 2.
2. Bracket 2 (changed packages in full): `claudine`, `claudine-cli`, and the rest of the
   `claudine` area in one run; `darkmatter` in one run. Both green.
3. Bracket 3 (dependents): `claudine`'s dependents (`claudine-cli`, `claudine-gen`) are inside
   the area run. Darkmatter's only seam change is the added `inherit_beneath`; a search shows
   only `claudine` uses it, and `claudine` ran in full. No other dependent was run.

Cross-OS: left to the final phase. The source diff adds no `#[cfg]`, no OS-specific crate, and no
path, file-system, or process code; it changes which already-captured file context travels with
a value.

### Verification of the gate-skip rule

Not used. `python3 scripts/ci/affected_scope.py` over the doc and skill edits alone reports
`packages: ["darkmatter"]`, `change_class: package`, so every gate ran.

### Drift and leftovers

- The earlier attempt had already changed `sequence/document.rs::handoff_data_defaults` (a
  lifecycle handoff, Phase 3 work) to filter by the source's isolation only. Left as found.
- `claudine/docs/` still describes the old precedence; the plan puts those pages in Phase 5. The
  repo skill `.claude/skills/claudine/SKILL.md` and
  `darkmatter/docs/topics/frontmatter-recursion.md` (the new export) were updated now.
- `wrap/sequence/providers.rs::enclosing_target` and `wrap/sequence/jit.rs::step_set_overrides`
  were not migrated (see decisions-for-review).
- Comment drift found and resolved: the `//!` headers of `task_input_precedence.rs`,
  `sequence_referenced_state.rs`, `dry_run_later_state.rs`, `prepared_shell_values.rs`, and
  `referenced_owner_schema.rs` described the old rule and were rewritten to match the code, as
  was the row comment on
  `dry_run_later_state::with_literal_under_a_write_of_its_key_passes_both_runs`. That comment was
  edited after the full gate run; `just test-slice 'test(/^dry_run_later_state::/)'` was rerun
  on it.
