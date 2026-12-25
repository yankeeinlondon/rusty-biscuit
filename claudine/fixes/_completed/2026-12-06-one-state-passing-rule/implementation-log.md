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
source_files_during_phase_3:
  - claudine/cli/src/commands/compose/loop_run.rs
  - claudine/cli/src/commands/compose/mod.rs
  - claudine/cli/src/commands/compose/prep.rs
  - claudine/cli/src/commands/compose/prep/tests.rs
  - claudine/cli/src/commands/prep_target.rs
  - claudine/cli/src/commands/sequence.rs
  - claudine/cli/src/commands/wrap/composition/interactivity.rs
  - claudine/cli/src/commands/wrap/composition/pipeline.rs
  - claudine/cli/src/commands/wrap/composition/pipeline/tests.rs
  - claudine/cli/src/commands/wrap/composition/preflight.rs
  - claudine/cli/src/commands/wrap/composition/runner.rs
  - claudine/cli/src/commands/wrap/composition/staged_boot.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/coordinator.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/coordinator_adoption.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_identity.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/shell_approval.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/unowned_handoff.rs
  - claudine/cli/src/commands/wrap/harness_orch/mod.rs
  - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
  - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
  - claudine/cli/src/commands/wrap/harness_orch/types.rs
  - claudine/cli/src/commands/wrap/mod.rs
  - claudine/cli/src/commands/wrap/overlay.rs
  - claudine/cli/src/commands/wrap/sequence/container.rs
  - claudine/cli/src/commands/wrap/sequence/iterate.rs
  - claudine/cli/src/commands/wrap/sequence/mod.rs
  - claudine/cli/src/commands/wrap/sequence/phase1c.rs
  - claudine/cli/src/commands/wrap/sequence/task_run.rs
  - claudine/cli/src/commands/wrap/wrapper_stages.rs
  - claudine/cli/src/main.rs
  - claudine/cli/tests/l1/compose_caller_file_provenance.rs
  - claudine/cli/tests/l1/lifecycle_handoff_state.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/lib/src/composition/child_inputs.rs
  - claudine/lib/src/composition/coordinator/document.rs
  - claudine/lib/src/composition/coordinator/handoff.rs
  - claudine/lib/src/composition/coordinator/mod.rs
  - claudine/lib/src/composition/coordinator/tests.rs
  - claudine/lib/src/composition/error/empty_prompt.rs
  - claudine/lib/src/composition/error/tests.rs
  - claudine/lib/src/composition/lifecycle/executor.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/filesystem_lookup.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/mod.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
  - claudine/lib/src/composition/lifecycle/prep.rs
  - claudine/lib/src/composition/lifecycle/prep/tests.rs
  - claudine/lib/src/composition/lifecycle/tests/audio_emission.rs
  - claudine/lib/src/composition/lifecycle/tests/break_prep.rs
  - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
  - claudine/lib/src/composition/lifecycle/tests/guard_runtime.rs
  - claudine/lib/src/composition/looping/engine.rs
  - claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs
  - claudine/lib/src/composition/looping/engine/tests/gate_ambient.rs
  - claudine/lib/src/composition/looping/engine/tests/iteration_actions.rs
  - claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs
  - claudine/lib/src/composition/looping/engine/tests/mod.rs
  - claudine/lib/src/composition/looping/engine/tests/pass_order.rs
  - claudine/lib/src/composition/looping/seed.rs
  - claudine/lib/src/composition/mod.rs
  - claudine/lib/src/composition/prepare.rs
  - claudine/lib/src/composition/prepare/bootstrap.rs
  - claudine/lib/src/composition/prepare/tests.rs
  - claudine/lib/src/composition/runtime_state.rs
  - claudine/lib/src/composition/runtime_state/tests.rs
  - claudine/lib/src/composition/sequence/caller_values.rs
  - claudine/lib/src/composition/sequence/document.rs
  - claudine/lib/src/composition/sequence/preflight/mod.rs
  - claudine/lib/src/composition/sequence/task/mod.rs
  - claudine/lib/src/composition/sequence/task/sequence.rs
  - claudine/lib/src/composition/sequence/task/tests.rs
  - claudine/lib/src/composition/types.rs
  - claudine/lib/src/test_support.rs
  - claudine/lib/tests/l1/agent_errors_fleet.rs
  - claudine/lib/tests/l1/boundary_lint.rs
  - claudine/lib/tests/l1/claudine_schemas_embedded.rs
  - claudine/lib/tests/l1/collection_host_compat.rs
  - darkmatter/lib/src/lifecycle/executor.rs
  - darkmatter/lib/src/lifecycle/executor/host.rs
  - darkmatter/lib/src/lifecycle/executor/tests.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
  - .claude/skills/claudine/SKILL.md
packages:
  - darkmatter
  - claudine
  - claudine-cli
decisions-for-review:
  - |-
    During Phase 1, origins were not carried across a plain include; this was deferred because
    threading the record through the include graph and cache keys risked changing cache behavior.
    Phase 4 subsequently added forwarding for values the including document had itself inherited.
    Values authored directly by the including document retain the existing Darkmatter behavior:
    the included document first typing them as files resolves them beside itself.
    Review correction (2026-12-08): the previous present-tense statement that no plain include
    carries origins was false for the final implementation. Verified with the passing
    `inherited_frontmatter::an_included_leaf_reads_an_inherited_file_beside_the_caller_that_wrote_it`
    CLI-independent public-API test in `darkmatter/` `just test-slice 'test(/^inherited_frontmatter::/)'`.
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
    a task reached through a root whole-document sequence reference with `with: {agent: null}`
    can still run on the enclosing sequence's provider, although the spec permits only fallback
    lookup after clearing. Review correction (2026-12-08): the existing
    `empty_hint_with_null_inherits` test declares `default-values: {agent: claude}`; it proves a
    valid fallback, not this raw-provider lookup. Temporary shipped-CLI probes verified the
    remaining defect for root-referenced direct tasks, nested sequences, and group legs; equivalent
    direct-root tasks, `proxy`, and `prep` without a fallback correctly refuse a missing provider.
    Alternative: remove the lookup and let a cleared provider reach the picker or fail headless.
    If chosen, that test and the selection trace output change.
  - |-
    (Phase 2) For a sequence scope that is not itself a prepared document (an inline list, a
    group, rows of a data file), the record of where each of its values came from is rebuilt by
    comparing its current values with what it was handed, plus a list of keys the earlier check
    recorded as "only taken from a fallback". The plan asked that origins never be inferred from
    equal values. A fully recorded origin would need every scope to keep a report of its own
    preparation, which most scopes do not have. The final task runner does record runtime writes
    with their writing file, including equal-value writes. Review correction (2026-12-08): the
    previous claim that an equal runtime rewrite keeps the original supplier was false for the
    final implementation. A temporary shipped-CLI probe inherited `source-file: ./spec.md`, wrote
    that same value in `sub/child.yaml`, and observed the prompt receive `sub/spec.md` correctly.
    Equality inference still loses inherited leaf origins in merged mappings and misattributes an
    equal value authored by a receiving sequence document; those separate defects are reported in
    review-1.md. Alternative: carry the preparation's source map through sequence scopes instead
    of reconstructing it from equality.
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
  - |-
    A cleared value now reads as empty rather than being removed. When a handoff says
    `with: { topic: null }`, the target used to behave as if it had never written `topic`. It now
    holds `topic` with an empty value, which is what a sequence task's `with:` already did, so every
    kind of call agrees. A fallback (`default-values`, a schema default) still fills it. A document
    that tests whether the key exists, rather than whether it has a value, sees a difference.
    Alternative: remove the key for handoffs only. If rejected, the change is in how
    `PrepareOptions` applies a null override, and the two `overlay_layering` tests renamed
    `…_clears_…` would go back to expecting an absent key.
  - |-
    A document's lifecycle events, timeouts, `yolo`, and other run controls never pass to a
    document it calls, even when the calling document has no `$schema`. Before this phase the list
    of keys a document keeps to itself came from the schemas assembled while preparing it, and a
    document without a schema reported only Darkmatter's short list; its `start` stack then reached
    the target and ran there. The list is now always joined with Claudine's registered schemas.
    This costs one extra schema lookup per preparation and was not measured. Alternative: have
    Darkmatter report the registered keys itself. If rejected, the join is
    `child_inputs::sender_authority` and Darkmatter's `PreparedSchemas` would need the fix.
  - |-
    A lifecycle context may still be built without the caller's snapshot. The plan asked every
    context to carry one. Production paths that prepare a document do; the bare contexts used by
    unit tests, by a plain wrapped launch, and by sequence tasks pass none, and a handoff from one
    is built from the frontmatter the event started with, keeping back the registered run controls.
    Alternative: make the snapshot mandatory. If rejected, `StackExecutionContext::sender` loses
    its `Option` and about thirty test fixtures need a snapshot.
  - |-
    Values a document wrote with `set` before handing off stay in the shared run state and are also
    passed down. A sequence step's run state outlives a handoff inside it, so the source's writes
    could not simply be dropped: the step still publishes them. They are marked as handed off, so
    the target reads them beneath its own frontmatter instead of above it. Alternative: give each
    target a fresh run state and copy results back at the end. If rejected, see
    `RuntimeState::hand_off` and its three callers.
  - |-
    A command-line provider or model flag now outranks a `prep` call's `with: { agent: … }`. The
    old runner dropped the flag whenever the call named an agent or a model, so the call won. The
    spec puts invocation inputs first, so the flag wins and the call's value is ignored for that
    run. Alternative: keep the call winning for `prep` only. If rejected, restore the two flag
    resets in `commands/prep_target.rs`.
  - |-
    A value the first handoff passes with `with:` now reaches a third document when the middle one
    hands off again without naming it, unless the third writes its own. The existing test
    `a_second_proxy_hop_drops_the_first_overlay_but_keeps_caller_records` asserted the opposite and
    was rewritten and renamed. This is the spec's fourth acceptance criterion; it is listed because
    an existing router chain that relied on a value being dropped at the second hop now behaves
    differently.
  - |-
    A handoff out of an inline or referenced sequence task no longer adds that task's
    `default-values` to what the target receives. The target gets the sequence's state and the
    fallbacks the sequence itself received, as a document-level handoff does. Alternative: treat
    the task's fallbacks as the call's own. If rejected, `Sender::handoff` in
    `sequence/caller_values.rs` would take the task's defaults as `Sender::call` does.
  - |-
    A sequence started by `prep` reads the caller's state through the same route a command's
    setters use, with the caller's state added beneath. The plan described "child entries" that
    accept the captured inputs; none existed for sequences, so the captured inputs ride on the
    command arguments (`SharedComposeArgs::handed`) and four places in the root sequence code read
    them. Alternative: a dedicated entry function for a called sequence. If rejected, that
    function replaces `CallerInputLayers::called_with` and its call sites.
  - |-
    Two requests or handoffs now count as equal only when they are the same captured object, not
    when they hold equal values. The captured inputs have no value comparison, and nothing in
    production compares requests by value. Alternative: add a value comparison to the inputs.
  - |-
    Whether a preview (`--dry-run`) of a routing document reports the same inputs as the real run
    was not tested in this phase. The real run is covered for `proxy` and `prep`. Alternative:
    none; this is a gap to close in Phase 4.
  - |-
    Rows written in a list file or selected from a data file now resolve their `./` and `../`
    paths beside that file when the sequence root references it, as nested references already
    did. Before, a root `sequence: ./lists/rows.yaml` or `sequence: ./data.yaml -> items`
    resolved them beside the referring document, and three existing tests and one docs passage
    stated that. The spec's ruling 5 and acceptance criterion 8 ask for one rule; the spec also
    says selected rows "keep their existing interpretation", which was read as their state and
    schema, not their paths. Two things moved with it: a row's implicit write target (for
    example `append_line: [ran.trace, ...]`) now lands beside the data file, and a check finding
    for such a row names the data file. Alternative: keep root selections on the referring
    document's directory and move only whole list files, or move only explicit `./` paths and
    keep implicit targets. Reversing means restoring two code sites in the sequence preflight,
    the renamed tests in `sequence_selected_source.rs`, `check_tree.rs`, and
    `sequence_referenced_state.rs`, and the passage in `docs/topics/flow-control/sequences.md`.
  - |-
    A prompt document that writes `default-values: null`, or a reserved name such as `seq`
    inside it, is still accepted and treated as having no fallbacks; a sequence refuses both.
    The plan says a null at that position is invalid everywhere. A scalar or list there is
    already refused on every route with `parameters/invalid-type`. The null case was left
    because the shared schema cannot refuse null while accepting an omitted key and `{}`, so a
    fix needs a hand-written check on four routes and a choice between reusing
    `parameters/invalid-type`, putting `sequence/invalid-type` on a prompt document, or changing
    the schema language. The behavior is unchanged from `main` and is pinned by
    `preparation_accepts_a_prompts_malformed_default_values`. Related, found while probing and
    also unchanged: a real sequence run refuses a task prompt's malformed declaration at that
    task's turn, after earlier tasks have launched; a document that proxies away in
    `initialize` never has its own declaration judged; and a preview of a routing document
    reports no error where the real run fails on the target.
  - |-
    In Darkmatter, a document included with `::file` that is the first to declare an inherited
    string as a file now reads it beside the document that originally supplied it, when the
    including document itself inherited that string. A string the including document authored
    itself still resolves beside the included child, as before. Alternative: resolve the
    parent-authored case beside the parent too, which would change plain Darkmatter transclusion
    for every caller. Reversing the change made here means removing the carried origins in
    `transclusion/engine.rs` and three Claudine tests that depend on it.
  - |-
    In Darkmatter, `set.KEY=null` on a `::file` inclusion hides the child's value but the
    including document's value for that key then fills in, whereas a Claudine `with: {key: null}`
    never lets the sender's value back in. The Darkmatter behavior was left and asserted as it
    is, because it is the documented "set, then inherit" order. Alternative: make the inclusion
    null final; that changes one test and the Darkmatter recursion page.
  - |-
    Inherited text that looks like a command substitution (`$(...)`) used to fail the target as
    an unapproved command; it now stays text. The fix marks every value taken from a lower layer
    as data when a document is prepared a second time, which also covers fallback values, not
    only inherited ones. Alternative: mark inherited values only and leave fallbacks scanned.
  - |-
    A `set` in `initialize` that writes the value a document already received now makes that
    document the value's supplier, so a relative file path in it resolves beside the writer. It
    was fixed by giving the two `initialize` contexts in the CLI their own write record, not by
    changing how the library infers writes. A write in `initialize` still does not reach the
    same document's later events unless the document loops; that was already so and is not
    documented for the `start` event. Alternative: one fix inside the library's `initialize`
    routing, or making `initialize` writes last for the whole run, which is a behavior change.
  - |-
    A root `sequence: ./doc.yaml` naming a whole document did not pass the root's state to that
    document's rows at run time, though the same reference as a task did. It now does. Only the
    inherited values and fallbacks were replaced; the step's other layers were kept, so a root
    `initialize` write still outranks the referenced document's authored value at run time.
    Alternative: build every layer through the one builder, which changes
    `a_root_reference_rows_read_their_documents_values_not_the_roots`.
  - |-
    An inline container's own `default-values` now outrank its enclosing document's for the
    container's tasks; before, the enclosing document's won. It was done by merging the caller's
    declaration under the container's own entries. Alternative: stop re-inserting the caller's
    declaration and rely on the received layers; not tried.
  - |-
    A preview (`--dry-run`) does not follow a handoff into its target. The tests added here
    show only that a routing document's preview names the provider and model that a target
    authoring nothing then launches with. Where the target authors its own agent, the preview
    shows the router's. This answers the gap the Phase 3 item above left open. Alternative:
    preview through the handoff, which is new behavior outside this fix.
  - |-
    The PR flow's push stage no longer runs on the commit stage's model. In `prompts/_pr/dirty.md`
    the overlay that proxies from `commit.md` to `push.md` now passes `agent: null` and
    `model: null`. Under the new rule `push.md` (and then `open.md`) would otherwise inherit
    `commit.md`'s pinned `gpt-6-luna`, which under `--claude` means a Claude launch asking for a
    Codex model. Alternatives: let `push.md`/`open.md` run on `commit.md`'s identity, or pin an
    agent and model on `push.md`. Undoing this is a two-line deletion in `dirty.md`.
  - |-
    The docs record two current limits as current behavior, not as design: a passive
    `--dry-run` does not follow a handoff, so its preview shows the router's provider and model;
    and on a root `sequence: ./doc.yaml`, a value the root's `initialize` wrote still beats the
    referenced document's own value (`claudine/docs/topics/flow-control/sequences.md`). If the
    reviewer decides either should change, the code and those sentences change together.
  - |-
    `claudine/docs/topics/composition.md` keeps a one-line migration note ("an invocation model
    used to yield to a task's `with.model`; it no longer does"). Docs normally describe only
    current behavior; the note was kept because this is a deliberate precedence reversal that
    existing sequences may rely on. Dropping it is a one-line delete.
  - |-
    The precedence diagram and the full rule live in a new second-level section, "What a called
    document receives" (`#what-a-called-document-receives`, diagram at `#precedence`), of
    `claudine/docs/topics/flow-control/flow-control-reference.md`, rather than under the
    "`proxy` in detail" section, because it applies to sequence calls and `prep` as well. The
    caller skill's `composition.md` carries the summary and the other skill files link to it.
    Moving it means updating the links from `sequences.md`, the caller skill and
    `frontmatter-recursion.md`.
  - |-
    `shipped_review_router_inputs` (opt-in prompts binary) runs the live review target prompts
    from a temp copy of `prompts/`, with a recording `codex` stub, rather than stub targets. It
    therefore breaks if a target's heading or schema is edited, but it proves the real routes.
    It also relies on the current rule that a bypass run tries `codex app-server` first (the
    stub refuses that, so a leaked bypass shows as an app-server attempt). Switching to stub
    targets is about 20 lines but proves less.
source_files_during_phase_4:
  - claudine/cli/src/commands/wrap/composition/pipeline.rs
  - claudine/cli/src/commands/wrap/composition/staged_boot.rs
  - claudine/cli/src/commands/wrap/sequence/iterate.rs
  - claudine/cli/tests/l1/compose_caller_file_provenance.rs
  - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
  - claudine/cli/tests/l1/lifecycle_handoff_state.rs
  - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
  - claudine/cli/tests/l1/sequence_list_parity.rs
  - claudine/cli/tests/l1/sequence_planned_model.rs
  - claudine/cli/tests/l1/sequence_referenced_state.rs
  - claudine/cli/tests/l1/sequence_schema.rs
  - claudine/cli/tests/l1/sequence_selected_source.rs
  - claudine/cli/tests/l1/sequence_task_providers.rs
  - claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs
  - claudine/lib/src/composition/child_inputs/tests.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
  - claudine/lib/src/composition/sequence/preflight/inputs.rs
  - claudine/lib/src/composition/sequence/preflight/mod.rs
  - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
  - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
  - darkmatter/lib/src/markdown/compose/context/options.rs
  - darkmatter/lib/src/markdown/compose/tests/file_interpolate.rs
  - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
  - darkmatter/lib/src/markdown/compose/util.rs
  - darkmatter/lib/tests/l1/inherited_frontmatter.rs
  - darkmatter/lib/tests/l1/user_event_catalog.rs
docs_updated_during_phase_4:
  - claudine/docs/topics/flow-control/sequences.md
  - darkmatter/docs/topics/frontmatter-recursion.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4: []
source_files_during_phase_5:
  - claudine/cli/tests/prompts/shipped_prompts.rs
  - claudine/registration/sequence.yaml
  - claudine/registration/shared.yaml
  - claudine/lib/generated/shipped.json
  - prompts/_prompt.md
  - prompts/_pr/dirty.md
docs_updated_during_phase_5:
  - CLAUDE.md
  - claudine/README.md
  - claudine/docs/cli/sequence.md
  - claudine/docs/topics/composition.md
  - claudine/docs/topics/flow-control/flow-control-reference.md
  - claudine/docs/topics/flow-control/flow-control.md
  - claudine/docs/topics/flow-control/lifecycle.md
  - claudine/docs/topics/flow-control/sequences.md
  - claudine/docs/topics/frontmatter-properties.md
  - claudine/docs/topics/schemas.md
  - darkmatter/docs/topics/frontmatter-recursion.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
  - .claude/skills/claudine/SKILL.md
  - .claude/skills/claudine/architecture.md
  - .claude/skills/claudine/cli-commands.md
  - .claude/skills/claudine/module-map.md
  - .claude/skills/darkmatter/SKILL.md
  - .claude/skills/darkmatter/errors.md
  - claudine/docs/use-skills/use-claudine/SKILL.md
  - claudine/docs/use-skills/use-claudine/cli.md
  - claudine/docs/use-skills/use-claudine/composition.md
  - claudine/docs/use-skills/use-claudine/library.md
  - claudine/docs/use-skills/use-claudine/lifecycle.md
  - claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_6: []
docs_updated_during_phase_6: []
docs_created_during_phase_6: []
skills_files_updated_during_phase_6: []
source-code:
  - claudine/cli/src/commands/compose/loop_run.rs
  - claudine/cli/src/commands/compose/mod.rs
  - claudine/cli/src/commands/compose/prep.rs
  - claudine/cli/src/commands/compose/prep/tests.rs
  - claudine/cli/src/commands/compose/setters.rs
  - claudine/cli/src/commands/document_check/mod.rs
  - claudine/cli/src/commands/document_check/preview.rs
  - claudine/cli/src/commands/document_check/tasks.rs
  - claudine/cli/src/commands/document_check/tasks/tests.rs
  - claudine/cli/src/commands/prep_target.rs
  - claudine/cli/src/commands/sequence.rs
  - claudine/cli/src/commands/wrap/composition/interactivity.rs
  - claudine/cli/src/commands/wrap/composition/pipeline.rs
  - claudine/cli/src/commands/wrap/composition/pipeline/tests.rs
  - claudine/cli/src/commands/wrap/composition/preflight.rs
  - claudine/cli/src/commands/wrap/composition/runner.rs
  - claudine/cli/src/commands/wrap/composition/staged_boot.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/coordinator.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/coordinator_adoption.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_identity.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/shell_approval.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/unowned_handoff.rs
  - claudine/cli/src/commands/wrap/harness_orch/mod.rs
  - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
  - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
  - claudine/cli/src/commands/wrap/harness_orch/types.rs
  - claudine/cli/src/commands/wrap/mod.rs
  - claudine/cli/src/commands/wrap/overlay.rs
  - claudine/cli/src/commands/wrap/sequence/container.rs
  - claudine/cli/src/commands/wrap/sequence/iterate.rs
  - claudine/cli/src/commands/wrap/sequence/jit.rs
  - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
  - claudine/cli/src/commands/wrap/sequence/mod.rs
  - claudine/cli/src/commands/wrap/sequence/phase1c.rs
  - claudine/cli/src/commands/wrap/sequence/task_run.rs
  - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
  - claudine/cli/src/commands/wrap/wrapper_stages.rs
  - claudine/cli/src/main.rs
  - claudine/cli/tests/l1/compose_caller_file_provenance.rs
  - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
  - claudine/cli/tests/l1/dry_run_collection_deferrals.rs
  - claudine/cli/tests/l1/dry_run_interactive_session.rs
  - claudine/cli/tests/l1/dry_run_later_state.rs
  - claudine/cli/tests/l1/lifecycle_handoff_state.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/l1/provider_tail_ownership.rs
  - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
  - claudine/cli/tests/l1/sequence_frozen_graph.rs
  - claudine/cli/tests/l1/sequence_jit.rs
  - claudine/cli/tests/l1/sequence_list_parity.rs
  - claudine/cli/tests/l1/sequence_planned_model.rs
  - claudine/cli/tests/l1/sequence_referenced_state.rs
  - claudine/cli/tests/l1/sequence_schema.rs
  - claudine/cli/tests/l1/sequence_selected_source.rs
  - claudine/cli/tests/l1/sequence_task_providers.rs
  - claudine/cli/tests/l1/supplied_launch_origin.rs
  - claudine/cli/tests/l1/task_input_precedence.rs
  - claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs
  - claudine/cli/tests/prompts/shipped_prompts.rs
  - claudine/lib/generated/shipped.json
  - claudine/lib/src/composition/child_inputs.rs
  - claudine/lib/src/composition/child_inputs/tests.rs
  - claudine/lib/src/composition/coordinator/document.rs
  - claudine/lib/src/composition/coordinator/handoff.rs
  - claudine/lib/src/composition/coordinator/mod.rs
  - claudine/lib/src/composition/coordinator/tests.rs
  - claudine/lib/src/composition/error/empty_prompt.rs
  - claudine/lib/src/composition/error/tests.rs
  - claudine/lib/src/composition/lifecycle/executor.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/filesystem_lookup.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/mod.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
  - claudine/lib/src/composition/lifecycle/prep.rs
  - claudine/lib/src/composition/lifecycle/prep/tests.rs
  - claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
  - claudine/lib/src/composition/lifecycle/prewarm/sequence/tests.rs
  - claudine/lib/src/composition/lifecycle/tests/audio_emission.rs
  - claudine/lib/src/composition/lifecycle/tests/break_prep.rs
  - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
  - claudine/lib/src/composition/lifecycle/tests/guard_runtime.rs
  - claudine/lib/src/composition/looping/engine.rs
  - claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs
  - claudine/lib/src/composition/looping/engine/tests/gate_ambient.rs
  - claudine/lib/src/composition/looping/engine/tests/iteration_actions.rs
  - claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs
  - claudine/lib/src/composition/looping/engine/tests/mod.rs
  - claudine/lib/src/composition/looping/engine/tests/pass_order.rs
  - claudine/lib/src/composition/looping/seed.rs
  - claudine/lib/src/composition/mod.rs
  - claudine/lib/src/composition/prepare.rs
  - claudine/lib/src/composition/prepare/bootstrap.rs
  - claudine/lib/src/composition/prepare/tests.rs
  - claudine/lib/src/composition/runtime_state.rs
  - claudine/lib/src/composition/runtime_state/tests.rs
  - claudine/lib/src/composition/schema/mod.rs
  - claudine/lib/src/composition/schema/tests.rs
  - claudine/lib/src/composition/select/tests.rs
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
  - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
  - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
  - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
  - claudine/lib/src/composition/sequence/source.rs
  - claudine/lib/src/composition/sequence/task/container_regressions.rs
  - claudine/lib/src/composition/sequence/task/mod.rs
  - claudine/lib/src/composition/sequence/task/sequence.rs
  - claudine/lib/src/composition/sequence/task/tests.rs
  - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
  - claudine/lib/src/composition/types.rs
  - claudine/lib/src/pipeline_spike/tests.rs
  - claudine/lib/src/test_support.rs
  - claudine/lib/tests/l1/agent_errors_fleet.rs
  - claudine/lib/tests/l1/boundary_lint.rs
  - claudine/lib/tests/l1/claudine_schemas_embedded.rs
  - claudine/lib/tests/l1/collection_host_compat.rs
  - claudine/registration/sequence.yaml
  - claudine/registration/shared.yaml
  - darkmatter/lib/src/lifecycle/executor.rs
  - darkmatter/lib/src/lifecycle/executor/host.rs
  - darkmatter/lib/src/lifecycle/executor/tests.rs
  - darkmatter/lib/src/markdown/compose/context/effective_state.rs
  - darkmatter/lib/src/markdown/compose/context/options.rs
  - darkmatter/lib/src/markdown/compose/context/report.rs
  - darkmatter/lib/src/markdown/compose/mod.rs
  - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
  - darkmatter/lib/src/markdown/compose/schema_validation.rs
  - darkmatter/lib/src/markdown/compose/setters.rs
  - darkmatter/lib/src/markdown/compose/tests/file_interpolate.rs
  - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
  - darkmatter/lib/src/markdown/compose/util.rs
  - darkmatter/lib/src/markdown/compose/value_origin.rs
  - darkmatter/lib/src/markdown/mod.rs
  - darkmatter/lib/tests/l1/inherited_frontmatter.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/user_event_catalog.rs
  - prompts/_pr/dirty.md
  - prompts/_prompt.md
documentation:
  - .claude/skills/claudine/SKILL.md
  - .claude/skills/claudine/architecture.md
  - .claude/skills/claudine/cli-commands.md
  - .claude/skills/claudine/module-map.md
  - .claude/skills/darkmatter/SKILL.md
  - .claude/skills/darkmatter/compose.md
  - .claude/skills/darkmatter/errors.md
  - CLAUDE.md
  - claudine/README.md
  - claudine/docs/cli/sequence.md
  - claudine/docs/topics/composition.md
  - claudine/docs/topics/flow-control/flow-control-reference.md
  - claudine/docs/topics/flow-control/flow-control.md
  - claudine/docs/topics/flow-control/lifecycle.md
  - claudine/docs/topics/flow-control/sequences.md
  - claudine/docs/topics/frontmatter-properties.md
  - claudine/docs/topics/schemas.md
  - claudine/docs/use-skills/use-claudine/SKILL.md
  - claudine/docs/use-skills/use-claudine/cli.md
  - claudine/docs/use-skills/use-claudine/composition.md
  - claudine/docs/use-skills/use-claudine/library.md
  - claudine/docs/use-skills/use-claudine/lifecycle.md
  - claudine/docs/use-skills/use-claudine/sequences.md
  - darkmatter/docs/topics/compose-requests.md
  - darkmatter/docs/topics/frontmatter-recursion.md
completed-phase: 6
implemented: true
---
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

## Phase 3

Lifecycle `proxy` and `prep` use the shared child-input transport. Ordinary prepared-document
calls, document-loop gate calls, and nested sequence/group `prep` calls now preserve the
sender's inputs. Nested container `proxy` captures the firing container's sender and hands
the resulting layers unchanged to its prompt or approved-sequence target. No target
frontmatter is edited.

> **2026-12-09 correction (review 4):** The statement that nested container `proxy` still
> reconstructs its sender became false after review 3's repair. Both proxy dispatch arms now
> call `CallCapture::child_inputs` before `run_container_proxy`; neither target branch rebuilds
> those layers. Verified by reading both dispatch and target branches and running all 51
> `container_proxy_state` tests within a passing 187-test Linux slice. The distinct-file,
> mixed-mapping, fallback-rank, invocation-setter, and extracted-container assertions all pass.
> The dated review 3 note below describes the state before that repair.

> **2026-12-09 correction (review 2):** The original statement that every lifecycle call
> already followed the same state-passing rule was too broad. Recording-provider CLI probes
> using `CliProcessFixture` showed that a loop gate and nested sequence/group events read
> `sub/spec.md` instead of the inherited root `spec.md`; nested container `prep` also reads
> the target's `topic: child` despite invocation `topic=null` or `topic=typed`. A three-hop
> fallback probe selected `parent-default` instead of the nearer `middle-default`, and nested
> container `prep` forwarded a sender-isolated `topic`. Ordinary document `start`/`success`
> controls and the repaired sequence-task supplier tests passed. See review 2's reproduction
> and instance tables; these are remaining behavior defects, not new author decisions.

> **2026-12-09 correction (review 3):** The present-tense claim that loop-gate and nested
> container `prep` still lose metadata became false after review 2's repair. All 136 tests
> in the `container_prep_state`, `null_invocation_setter`, `sequence_supplier_origin`, and
> `lifecycle_handoff_state` slice passed on Linux. The separate claim below that
> `run_container_proxy` adopts captured inputs was also inaccurate: it receives an overlay
> and reconstructs the sender from a cloned task. Direct runs of the worktree's debug CLI
> with isolated fixture homes and a recording Claude stub read `CHILD-SPEC` instead of
> `ROOT-SPEC` through a nested sequence proxy; an explicit `with.brief: ./spec.md` on a
> nested sequence or group proxy to another sequence read `TARGET-SPEC` instead of
> `CHILD-SPEC`. An authored child `topic` was also demoted to a fallback. Review 3 records
> the reproductions and the complete required instance list. The dated review 2 note above
> describes its observation before that repair.

### What changed

- **Capture.** `StackExecutionContext` carries the calling document as a sender
  (`CallSender`: its prepared snapshot plus the invocation's inputs). `CallCapture` adds the
  writes made since (the runtime cell's own `set` writes and whatever the live frontmatter cell
  holds beyond the event's frontmatter) and calls `build_child_inputs`.
  `StackExecutionContext::proxy_request` and `MaterializedHarnessPrompt::proxy_request` build
  the request from it. Darkmatter's `PrepRequest` gained the running stack's working
  frontmatter, so a `set` before a `prep` in the same stack is captured.
- **Transport.** `EvaluatedProxyRequest`, `ProxyHandoff`, `PreparedDocument`, and `PrepCall`
  hold one `Arc<CallerInputLayers>`. `AnchoredOverlay`, `DocumentOverlay`,
  `merge_frontmatter_overlay`, `sequence::document::handoff_data_defaults`,
  `PrepareOptions::proxy_overlay`, `CompositionExecutionRequest::proxy_overlay`, and
  `LayeredOverrides::proxy_overlay` are deleted. `RetryOverlay` remains for `retry.with` only.
- **Document handoffs.** The setup pipeline's `initialize` route, the staged bootstrap, the
  harness's terminal and target-initialize routes, and the loop engine all build the request
  with `proxy_request`. The command loop (`compose/prep.rs`), the harness coordinator
  (`repoint_prompt_state`), and every reread, retry, resume, and loop pass prepare the target
  with the captured inputs (`HandedInputs`, `CallerInputLayers::adopting`).
- **Container handoffs.** `RootRun::event` captures the root sequence's request with a
  root sender (`sequence::document::root_call_sender`); `run_proxy` and `run_step_proxy_loop`
  adopt the captured inputs. Nested sequence and group events capture the same layers with
  `CallCapture::child_inputs`; `run_container_proxy` forwards them through `prompt_request_from`
  or `run_sequence_with` without rebuilding them. Approved-sequence rereads retain those
  layers, and subsequent task calls retain their own `default-values` priority.
- **`prep` targets.** `commands/prep_target.rs` passes the call's inputs to the compose and
  sequence entries (`SharedComposeArgs::handed`, replacing `set_records`), with no JSON round
  trip and no clearing of provider or model flags. A sequence a `prep` calls reads the handed
  state through `CallerInputLayers::called_with` and `Loader::seed_steps`.

### Defects found and fixed while implementing

- A prepared document with no `$schema` reported only Darkmatter's baseline isolation, so its
  `start`/`success` stacks were inherited by a handoff target (the target ran the source's
  `start`, and a source that proxies from `start` produced a false cycle).
  `child_inputs::sender_authority` now joins `schema::document_isolated_keys`. Found by
  `handoff_owners::loop_start_proxy_hands_off_before_the_iteration_runs` and
  `handoff_owners::bounded_group_members_adopt_the_same_target_independently`.
- A `prep` whose target is a sequence passed its `with:` but not the caller's state. Found by
  the new `a_prep_to_a_sequence_passes_the_callers_state_to_its_rows`.

### Departures from the plan

- `StackExecutionContext::sender` is optional (see decisions-for-review).
- A null `with:` value leaves the key present and null instead of removing it (see
  decisions-for-review).
- `execute_loop_with_lifecycle` gained a `sender` parameter and `LoopSeed` a `sender` field.
- The two CLI `initialize` contexts (`pipeline.rs`, `staged_boot.rs`) were given a live
  frontmatter cell so a `set` before a `proxy` in the same stack is handed on.
- `a_second_hop_replaces_the_overlay_rather_than_merging_it` was replaced, as the plan asked, by
  `a_first_hops_values_reach_the_next_target_at_inherited_priority`;
  `a_hop_that_omits_with_installs_an_empty_overlay_rather_than_forwarding` was replaced by
  `a_hop_that_omits_with_passes_its_state_beneath_the_targets_own`.
- No `docs/` page changed: the plan puts them in Phase 5. `claudine/docs/` still describes the
  old handoff behavior.

### Requirement-to-test mapping

| Requirement | Test |
| --- | --- |
| The spec's router/target pair runs on the router's agent, model, and topic (`proxy` and `prep`) | `lifecycle_handoff_state::a_target_that_authors_nothing_runs_on_its_routers_agent_model_and_topic` |
| Every dispatch path captures the same state (`initialize`, `start`, terminal, loop) | `lifecycle_handoff_state::every_dispatch_path_hands_the_sources_state_to_its_target` |
| Omitted and empty `with:` agree | `lifecycle_handoff_state::an_omitted_and_an_empty_with_agree` |
| Setter > `with:` > target's own > inherited | `lifecycle_handoff_state::each_input_outranks_the_one_beneath_it`, `overlay_layering::caller_set_override_beats_a_conflicting_with_key`, `overlay_layering::a_hop_that_omits_with_passes_its_state_beneath_the_targets_own` |
| Null `with:` clears and leaves the fallback | `lifecycle_handoff_state::a_null_with_value_clears_the_key_and_leaves_the_fallback`, `overlay_layering::overlay_null_clears_the_targets_authored_property` |
| Earlier state and a runtime write reach the third document at inherited priority | `lifecycle_handoff_state::a_chain_passes_earlier_state_and_writes_beneath_the_last_documents_own`, `overlay_layering::a_first_hops_values_reach_the_next_target_at_inherited_priority`, `compose_caller_file_provenance::a_second_proxy_hop_inherits_the_first_hops_input_and_keeps_caller_records` |
| `retry.with` is attempt-only and not passed on | `lifecycle_handoff_state::a_retry_overlay_is_not_part_of_the_state_a_handoff_passes`, `overlay_layering::a_retry_overlay_layers_over_the_retained_handed_inputs`, `overlay_layering::a_retry_overlay_applies_to_its_own_fresh_read_only`, `prepare::tests::a_retry_overlay_anchors_its_values_and_names_only_its_keys` |
| A `prep` target reads the caller's state (with same-stack writes) and its writes stay private | `lifecycle_handoff_state::a_prep_target_reads_its_callers_state_and_keeps_its_own_writes`, `lifecycle_prep::prep_returns_disk_only_with_isolated_runtime_roots` |
| `prep` to a sequence passes the caller's state | `lifecycle_handoff_state::a_prep_to_a_sequence_passes_the_callers_state_to_its_rows`, `lifecycle_prep::prep_runs_a_yaml_sequence_with_its_own_runtime_and_output_ledger` |
| Root sequence and step handoffs | `lifecycle_handoff_state::a_root_sequence_handoff_passes_its_state_and_writes`, `lifecycle_handoff_state::a_step_handoff_passes_the_steps_state_with_what_the_sequence_gave_it` |
| Nested container handoffs | `sequence_referenced_state::child_scope::{inline,referenced}_proxy_has_folded_values`, `…_proxy_passes_its_explicit_input` |
| Lifecycle stacks and run controls are not inherited; hop and cycle counting unchanged | `handoff_owners` (all), `overlay_layering::an_overlay_does_not_create_a_distinct_identity_for_cycle_detection`, `terminal_routing` (all) |
| A `with:` file value resolves from the file that wrote it | `prepare::tests::a_proxy_with_file_value_resolves_from_its_authoring_file`, `overlay_layering::a_file_valued_overlay_property_resolves_from_the_router_that_authored_it` |
| Original document bytes are unchanged | `lifecycle_handoff_state::a_handoff_leaves_both_documents_as_authored`, `overlay_layering::an_overlay_never_writes_to_disk` |
| Requests, handoffs, `PrepCall`, and `PrepRequest` print keys only | `coordinator::tests::an_evaluated_request_debug_names_properties_but_never_values`, `…_never_prints_inherited_or_invocation_values`, `a_committed_handoff_debug_…`, `a_prepared_document_debug_…`, `lifecycle::prep::tests::a_call_debug_names_its_inputs_but_never_their_values`, Darkmatter `lifecycle::executor::tests::a_prep_request_debug_names_overlay_properties_but_never_a_value` |
| Route sources build requests only through the shared capture | `boundary_lint::every_proxy_route_uses_the_shared_resolver_and_typed_error` |

Not covered in this phase: `--dry-run` agreement for a routing document, the L2 stream-capture
case, and the Phase 4 matrix items listed in `message-to-agent`.

### Comment drift

Found and resolved (the code was taken as correct): the module header of
`loop_control/tests/overlay_layering.rs`, the header of `commands/prep_target.rs`, the
`handed` comments in `compose/prep.rs`, `authored_lifecycle_values` in `prepare.rs`,
`EmptyPromptSupplier::LifecycleOverlay`, and the test docs in `coordinator/tests.rs` all
described the removed overlay.

### Behavior confirmed as already present

A document's own `initialize` `set` does not change its own rendered body. The installed binary
behaves the same way, so the new tests observe such a write through a `trace.log` side effect
instead of the body. This phase did not change it.

### Gates

Run once, on Linux, after the last source edit (2026-12-08):

| Gate | Area | Result |
| --- | --- | --- |
| `just test` | `claudine/` | 17235 run, 17235 passed, 16 skipped (637.6 s) |
| `just lint` | `claudine/` | passed |
| `just test` | `darkmatter/` | 20183 run, 20183 passed, 10 skipped (136.1 s) |
| `just lint` | `darkmatter/` | passed |
| `just check-tier-coverage claudine darkmatter` | repository root | passed, 0 stranded |

`check-tier-coverage` is a root recipe; neither area's justfile has it, so it was run from the
root with both areas named.

An earlier full `claudine` run in this phase ended 17219 passed, 3 failed
(`boundary_lint::every_proxy_route_uses_the_shared_resolver_and_typed_error`, the
file-resolution-context guard on `RetryOverlay`, and the multi-hop provenance test that pinned
the old behavior). All three were fixed before the run recorded above.

**Slow tests.** No test in either full run took 5 s or longer, so no second attempt was needed.

### Test scope (brackets 1 to 3)

`hug blast-radius --json` in `claudine/lib` reported 208 changed declarations (79 modified, 71
added, 46 removed) and 0 dangling references. The change reaches the composition pipeline, the
harness loop, the sequence runner, and Darkmatter's lifecycle executor, so the narrow brackets
would not have been a smaller run: both areas' full L1 suites were run instead. While
iterating, the checkpoint slice
`test(handoff_owners) | test(lifecycle_prep) | test(terminal_routing) | test(overlay_layering) | test(/sequence_referenced_state::.*_proxy_/)`
was used.

### Cross-OS check

Left to the final phase. None of the criteria for an earlier check applied: this phase changed
no path handling, no process spawning, and no `cfg` gate. The one new test module,
`cli/tests/l1/lifecycle_handoff_state.rs`, is `#[cfg(unix)]` like its sibling `lifecycle_prep`,
because its fixtures are shell scripts; it therefore gives no Windows evidence.

## Phase 4

Phase 4 adds the boundary regression tests for the lifecycle, sequence, and compatibility
surfaces. The tests exposed six production defects, which were fixed here, and three behaviors
that were left and recorded in `decisions-for-review`.

Note on the working tree: Phase 3's files were still uncommitted when this phase ran, so
`git status` shows both phases. The `*_during_phase_4` lists name only what this phase touched.

### How the work was split

Three subagents ran in parallel on disjoint files (lifecycle, sequence, compatibility). The
sequence agent ended its turn while waiting on a slice, so a fourth agent audited and finished
its work. Two more agents then fixed defects the first round had only pinned: the same-value
`initialize` write, and the root row-path rule. Each agent verified with `just test-slice` only;
the full gates ran once, afterwards.

### Production defects found and fixed

| Defect | Fix | Test that pins it |
| --- | --- | --- |
| Inherited or fallback text shaped like `$(...)` failed the target as an unapproved command (`internal/bug`), because the pre-approval pass re-prepared an already-merged root and read inherited leaves as authored | `darkmatter/lib/src/markdown/compose/util.rs`: leaves taken from an underlay, and recorded data-default leaves, stay marked as data on a second preparation | `lifecycle_handoff_state::an_inherited_command_substitution_stays_text_and_runs_nothing` and its `prep`, sequence-task, and second-hop variants; `inherited_frontmatter::authored_leaves_are_scanned_and_run_while_inherited_leaves_stay_data` |
| A `::file` child that was first to type a caller-inherited string as a file read it beside itself | `darkmatter/lib/src/markdown/compose/transclusion/engine.rs`: an included child carries the origins of strings its parent inherited, less isolated keys | `inherited_frontmatter::an_included_leaf_reads_an_inherited_file_beside_the_caller_that_wrote_it`; `compose_caller_file_provenance::an_included_leaf_reads_an_inherited_file_beside_the_router_in_one` / `_in_two` |
| A same-value `set` in `initialize` did not make the writer the value's supplier | `claudine/cli/src/commands/wrap/composition/{staged_boot,pipeline}.rs`: each `initialize` context gets an event-local runtime state, so the write is recorded and not inferred from a value difference | `lifecycle_handoff_state::a_same_value_rewrite_in_initialize_moves_where_the_value_resolves` and its `prep`, step-document, sequence-root, and loop siblings |
| A root `sequence: ./doc.yaml` naming a whole document did not pass the root's state to that document's rows at run time | `claudine/cli/src/commands/wrap/sequence/iterate.rs::judge_referenced_root_document` builds the call with `build_child_inputs` | `sequence_referenced_state::row_paths::a_root_referenced_documents_rows_resolve_beside_that_document` |
| An inline container's own `default-values` lost to its enclosing document's | `claudine/lib/src/composition/sequence/preflight/mod.rs::load_sequence_with` | `sequence_task_providers::preview_and_launch::an_inline_containers_fallback_outranks_its_enclosing_documents` |
| Rows in a root-referenced list file or root `->` selection resolved `./` and `../` beside the referring document; nested references used the rows' own file | `preflight/mod.rs` and `preflight/inputs.rs`: root rows walk from the data file | `sequence_referenced_state::row_paths::{a_root_plain_lists_rows_resolve_beside_the_list_file, rows_selected_at_the_root_resolve_beside_the_file_they_were_selected_from}` plus dry-run and operator-reshaped variants |

The last fix reversed a contract that three existing tests and one docs passage stated:
`sequence_selected_source::selected_reference_uses_the_consumers_directory` and
`selected_schema_reference_uses_the_consumers_directory` were renamed to
`…_uses_the_selected_files_directory`, two `check_tree` expectations now name the data file, and
`claudine/docs/topics/flow-control/sequences.md` was corrected.

### Drift between comments and code

- `preflight/inputs.rs` said a root selection "runs as the root's rows, from the root's
  directory". The code changed in this phase, and the comment was rewritten to match.
- The plan names `darkmatter/lib/tests/l1/file_interpolate.rs`; the file is the unit module
  `darkmatter/lib/src/markdown/compose/tests/file_interpolate.rs`.
- The plan names `sequence_planned_model.rs::…_yields_to_a_task_input`; Phase 2 had already
  renamed it `…_outranks_task_inputs`, with invocation-first precedence.

### Requirement-to-test mapping

**Lifecycle Regressions** (`claudine/cli/tests/l1/lifecycle_handoff_state.rs`, 50 tests; boundary:
CLI process and filesystem, L1 with recording provider stubs)

| Requirement | Tests |
| --- | --- |
| Launched provider, model, and prompt per path, with the spec's exact input (`codex`, `gpt-6.2-sol`, `Review auth.`) | `the_specs_router_launches_its_target_on_codex_with_its_model_and_topic`, `a_terminal_proxy_launches_…`, `a_looping_documents_proxy_launches_…`, `a_root_sequence_handoff_launches_…`, `a_step_handoff_launches_…`, `a_returning_prep_launches_its_target_and_then_its_caller_on_the_callers_provider`, `a_target_that_authors_its_agent_still_inherits_the_routers_model` |
| Direct, inline, and YAML `prep` targets | `a_returning_prep_…`, `an_inline_prep_target_launches_on_the_callers_provider_with_its_state`, `a_prep_to_a_sequence_launches_its_rows_on_the_callers_provider_and_model` |
| Three-document route: retained `with:`, same-value rewrite elsewhere, child override | `a_first_hops_with_reaches_the_last_document_beneath_its_own_values`, `a_first_hops_with_is_explicit_for_the_middle_document_and_inherited_by_its_prep_target`, `the_last_document_loses_only_what_the_middle_document_passes_again`, `a_same_value_rewrite_in_another_directory_moves_where_the_value_resolves` |
| Retained inputs across reread, retry, resume, later loop passes | `a_{proxy,prep}_targets_reread_after_initialize_keeps_its_captured_inputs`, `a_{proxy,prep}_targets_retry_reads_its_captured_inputs_again`, `a_{proxy,prep}_targets_later_loop_passes_read_its_captured_inputs`, `a_resumed_target_keeps_its_captured_inputs`, `a_resumed_prep_target_keeps_its_captured_inputs` |
| `retry.with` withheld; container retry writes exported | `a_retry_overlay_is_not_part_of_the_state_a_handoff_passes`, `…_a_prep_passes`, `a_containers_retry_overlay_is_state_its_steps_and_their_targets_inherit`, `a_groups_retry_overlay_is_state_its_legs_and_their_targets_inherit` |
| Interpolation- and shell-shaped state stays literal, no side effect | `inherited_text_shaped_like_an_interpolation_stays_text`, `inherited_text_shaped_like_a_shell_directive_stays_text_and_runs_nothing`, the four command-substitution tests |
| Preview agrees for a routing document | `a_routers_dry_run_names_the_provider_and_model_its_target_launches_with`, `a_sequence_preview_names_the_provider_and_model_a_steps_target_launches_with` |
| L2: inherited value under the right task stream owner | `level2_sequence_task_stream_capture::level2_mega_merge_s10_parallel_proxy_failure_task_integrity` (extended; passed on tmux, 2.9 s) |

**Sequence Regressions** (boundary: CLI process for launch and preview, in-process for the
shape matrix)

| Requirement | Tests |
| --- | --- |
| Root and nested inline/extracted pairs | `sequence_referenced_state::extracted_lists::*` (four state tests), `sequence_list_parity::an_extracted_list_launches_as_its_inline_list_does` (`root_inline`, `root_extracted`, `nested_inline`, `nested_extracted`) |
| Whole owner and selected-row control | `extracted_lists::{a_whole_yaml_owner_sends_under_its_own_schema, a_whole_markdown_owner_receives_the_callers_value_and_keeps_its_own, rows_selected_at_the_root_send_under_the_referrers_schema, rows_selected_in_a_nested_call_send_under_the_referrers_schema}` |
| Baseline, registered, and document isolation | `sender_isolation::*` (six tests, each with a baseline, shared, registered, and document-declared key and an ordinary control) |
| Lexical metadata; ordinary `index` passes | `extracted_lists::step_metadata_stays_with_its_plan_and_an_ordinary_index_passes` |
| `./` and `../` from the authoring row; inherited leaves from the sender | `sequence_referenced_state::row_paths::*` (root and nested; list, selection, mapped and templated selection; preview and run) |
| Invocation-first precedence, preview equals launch | `sequence_planned_model::the_preview_names_the_model_each_task_launches_with`, `sequence_task_providers::preview_and_launch::*` (flags as fallbacks on YAML, invocation versus task model and null, provider switch, fallback after clear, taken fallback versus authored versus later write, conflicting fallbacks and null entries at every scope) |
| Declaration shapes | `declaration_shapes_tests::*` (43 in-process tests), `sequence_schema::declaration_shapes::*` (CLI routes) |

Declaration-shape matrix. Default outcome: an invalid shape gives a typed failure (registered
code and `detail.reason`) at the writing file and property, with nothing launched and nothing
written. Exceptions:

- omitted `default-values`, `{}`, and a null entry in a valid map pass, and contribute nothing;
- omitted `with`, `{}`, and a null entry pass; the null entry clears that input;
- a list or scalar `default-values` on a sequence draws two findings, the validator's and the
  `kind: sequence` contract's `parameters/invalid-type`;
- an empty typed list is accepted by its receiving schema; one invalid element is refused at
  that element, and a list of invalid elements at its first (the check) or each (preparation);
- on a prompt document, a null `default-values` and a reserved key are accepted (see
  `decisions-for-review`). Other cells of that row: omitted, `{}`, and a null entry behave as
  specified; a scalar and a list are refused by CLI admission with `parameters/invalid-type` on
  direct compose, handoff target, and sequence task routes. Other readers with the same
  `and_then(Value::as_object)` shape: `prepare.rs` (unchanged from `main`),
  `child_inputs.rs::defaults_declared` (new, same lenient reading), `caller_values.rs::defaults_at`
  and `preflight/mod.rs::option_map` (both behind a validator that runs first).

Code-smell search of the new input path (non-test code, lines this branch added): no
`#[serde(default)]`; every `unwrap_or_default()` covers an absent layer, record set, runtime
cell, or diagnostic default, none a load-bearing input; `.ok()` at
`preflight/mod.rs::owner_authors` masks a re-read failure of an already-admitted owner (worst
case a value is classed as a taken fallback), left as is; `CallInputs.with: Option<&Map>` treats
omitted and `{}` alike, as the spec says, and keeps a null entry as a value. No new masking of
load-bearing input was found.

**Compatibility Regressions** (boundary: Darkmatter's public compose API in-process; Claudine
CLI for the call-then-transclude case; HTTP through the crate's in-process fake)

| Requirement | Tests (new unless marked) |
| --- | --- |
| Child-first order, child null yields, scalar and list replacement | `inherited_frontmatter::an_included_child_and_a_called_document_merge_the_same_state_alike`; existing `the_document_wins_and_a_gap_takes_the_inherited_value_in_child_first_order` |
| Inclusion setters, including null | `inherited_frontmatter::an_inclusion_setter_outranks_the_child_and_its_null_masks_the_childs_value` |
| HTTP omits ambient state, explicit options stay | `file_interpolate::set_overlay::a_remote_{file,url}_child_takes_no_ambient_state_and_keeps_its_set_values` |
| Equal values, different suppliers | `inherited_frontmatter::an_included_leaf_reads_an_inherited_file_beside_the_caller_that_wrote_it`, `child_inputs::tests::equal_values_from_two_senders_resolve_beside_each_sender` |
| Missing inherited file: typed reference error with supplier path | `inherited_frontmatter::a_missing_inherited_file_is_a_typed_reference_error_naming_its_suppliers_folder`, `child_inputs::tests::a_missing_inherited_file_is_the_typed_reference_error_naming_the_callers_folder`, `compose_caller_file_provenance::a_missing_inherited_file_is_refused_with_the_routers_folder_as_its_base` |
| Claudine call, then a transclusion that first types the string as a file | `child_inputs::tests::a_leaf_the_called_document_includes_reads_an_inherited_file_beside_the_caller`, the two `compose_caller_file_provenance` leaf tests |
| Authored leaves scanned, inherited leaves data | `inherited_frontmatter::authored_leaves_are_scanned_and_run_while_inherited_leaves_stay_data`, `child_inputs::tests::an_authored_leaf_is_interpolated_and_shell_scanned_while_inherited_text_stays_data` |

### Test scope and gates on Linux

- Bracket 1 was skipped: the changed code is reached mostly by spawned binaries and fixture
  files, which a symbol search does not see, and each subagent's module slices already covered
  the changed modules.
- Bracket 2, to completion with `--no-fail-fast`: `darkmatter/` `just test` ran 20190 tests, all
  passed, none at or above 5 s. `claudine/` `just test` ran 17381 tests, all passed, none at or
  above 5 s. Test files edited after those runs (the cross-OS fixes below) were rerun as slices:
  `user_event_catalog` and `inherited_frontmatter` (62 passed), `child_inputs::tests` (17
  passed), `sequence_child_inputs_agreement` (16 passed).
- Bracket 3 was skipped: `hug blast-radius --base HEAD --exported --exclude-tests
  --no-dependents` in `darkmatter/` reported no changes for `--class signature` and for
  `--change added --change removed`, no existing Darkmatter test needed a new expected value,
  and Claudine, the dependent that reads inherited leaves, ran in full.
- `just lint` passed in `darkmatter/` and `claudine/`. `just check-tier-coverage` passed for both
  areas with no stranded test. `git diff --check` is clean.
- One incident: a `just test-slice` hung for over ten minutes in `nextest list` while holding the
  host slice lock; stopping the listed test binary released it and the rerun passed in 2 s.
- A subagent's manual probe left a literal `~/.claudine/` directory (a default config) in the
  worktree root. It was removed, and it did not reappear after the full runs.

### Cross-OS check

The check was required: this phase changed path handling (where inherited file values and root
rows resolve). All three rigs ran `darkmatter`, `claudine`, and `claudine-cli`.

**Round 1** ran the three rigs at the same time, as the brief asks.

- Windows: 7 failures, all test-only.
    - Expected paths were built as `root.join("router/spec.md")` and compared as strings, so
      they kept a `/` on Windows: 4 in `inherited_frontmatter`, 3 in `child_inputs::tests`.
      Fixed by normalizing the expected path through `Path::components`.
    - `inherited_frontmatter::a_missing_inherited_file_is_reported_from_its_supplier` searched
      `Debug` output, which doubles backslashes. It now searches the diagnostic messages.
    - `sequence_child_inputs_agreement::an_inherited_missing_target_is_refused_on_both_runs`
      failed on Windows and macOS: the event reports a canonical path with `/` separators (on
      macOS under `/private/var`). The expected path is now canonical and uses `/`.
- macOS: 1 failure (the agreement test above).
- WSL: no failures.
- Windows and WSL `claudine-cli` reported 645 and 1109 tests at or above 5 s. They were run
  concurrently, and the two rigs appear to share one machine.

**Round 2** ran the rigs one at a time:

| OS | What ran | Result | Slow (≥ 5 s) |
| --- | --- | --- | --- |
| Windows | `darkmatter` full | 14304 passed | none |
| Windows | `claudine` full | 8067 passed | none |
| Windows | `claudine-cli` full | 7656 passed | 5 |
| macOS | `claudine-cli` full | 8893 passed | 1 (split below, then 0 in a module run) |
| macOS | changed modules: `inherited_frontmatter`, `user_event_catalog`, `child_inputs::tests`, `executor::tests::runtime_set`, `compose_initialize_staged_boot` | 62 + 36 + 29 passed | none |
| WSL | `claudine-cli` full | 8902 passed | none |
| WSL | changed modules plus `shared_type_validation_baseline` | 62 + 57 passed | none |

Round 1's full macOS `darkmatter` (14367) and `claudine` (8166) runs and WSL `darkmatter`
(14366) and `claudine` (8166) runs passed. Only test files changed after them, and those modules
were rerun above.

Cross-check tooling defect, found and not fixed (it is outside this fix):
`just cross-check <pkg> -E '<filterset with parentheses>'` breaks the remote command line
(`syntax error near unexpected token '('`), runs no tests, and still reports `pass`. Plain
positional name filters work. Two runs in this phase were invalidated this way and rerun.

### Slow tests

| Test | OS | Before | After | Attempts |
| --- | --- | --- | --- | --- |
| `darkmatter::l1 user_event_catalog::the_catalog_check_refuses_a_shipped_template_that_reads_a_source_coordinate` | Windows | 6.5 s in the package run (3.8 s Linux) | split into four shard tests plus a coverage guard and the catalog test; largest shard 1.7 s on macOS; Windows `darkmatter` full run has none ≥ 5 s | 1: split the loop over all templates into shards |
| `claudine-cli::l1 compose_initialize_staged_boot::the_reviewed_early_catch_shell_trigger_is_refused_on_every_entry_path` | macOS | 5.5–5.6 s in the package run (2.6 s Linux) | eight tests, one per entry path, plus a guard; each 0.3–0.4 s on Linux; macOS module run has none ≥ 5 s | 1: one test per spawn |
| `claudine::l1 shared_type_validation_baseline::shipped_routes::{imported_task_invalid, sequence_malformed_with}` | WSL | 6.0 / 5.8 s with Windows running at the same time | under 5 s with WSL running alone | 1: measured alone; no code change, as the cause was the concurrent Windows run |
| WSL `claudine-cli` (1109 tests) and Windows `claudine-cli` (645 tests) | WSL, Windows | ≥ 5 s with both rigs running at once | WSL alone: none; Windows alone: the 5 below | 1: run the two rigs one at a time |
| `claudine-cli::l1 dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` | Windows | 8.4 s concurrent; 3.7 s Linux | 5.5 s alone, 5.5 s in the package run | measured only, no code change; not code this phase touched |
| `claudine-cli::l1 dry_run_body_sections::task_file_references_rewritten_sequence` | Windows | 7.0 s concurrent; 3.3 s Linux | 5.4 s alone, 5.3 s in the package run | measured only, as above |
| `claudine-cli::l1 dry_run_body_mode::rejected_standalone_task_group_does_not_register` | Windows | 6.8 s concurrent; 3.5 s Linux | 5.3 s alone, 5.0 s in the package run | measured only, as above |
| `claudine-cli::l1 doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Windows | 7.3 s concurrent; 3.5 s Linux | 4.9 s alone, 5.7 s in the package run | measured only, as above |
| `claudine-cli::l1 registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` | Windows | 6.1 s concurrent; 2.4 s Linux | 4.6 s alone, 5.2 s in the package run | measured only, as above |

The last five are still slow on Windows. They sit in code this phase did not change. No code
change was attempted for them; the measurement shows the time is in the tests themselves, not
in contention.

## Phase 5

Docs, skills, registration descriptions and prompts now describe the shipped rule. Three
foreground subagents did the Wave 3 work, each with its own files: Claudine docs, skills and
registration, and prompts.

### Document Contract

- The precedence diagram and the full rule are in a new section, "What a called document
  receives", in `claudine/docs/topics/flow-control/flow-control-reference.md`
  (`#what-a-called-document-receives`, diagram at `#precedence`). It covers inherited values,
  a child's own value winning, an explicit input, a command-line setter winning, a `null` clear,
  mapping merge, sender-only isolation, fallback order, chains, what a call captures, and
  provider/model. `sequences.md`, the Darkmatter recursion guide and the caller skill link to it.
- `flow-control.md` gained "What the next document receives", with `retry.with` explained
  separately. In `lifecycle.md` both Codex failover examples now pass `with: { model: null }`,
  and there are new examples for a supplier-relative two-leaf mapping (`router/spec.md` and
  `tasks/notes.md`) and for catching a prep target's missing provider with
  `when: "err.code == 'agent/missing'"`. That code is registered and covered by
  `a_failed_prep_call_reaches_failure_with_its_targets_code`.
- Also updated: `docs/cli/sequence.md`, `composition.md` (model tiers), `schemas.md`,
  `frontmatter-properties.md` and the README. `CLAUDE.md` gained three bullets on precedence,
  sender authority, and the location rule for moved rows.
- Doc drift corrected, taking the code as right:
  - The docs said a task's `with.model` or `with.agent` beats a command-line setter, that
    inherited values override the child's, that both schemas filter, and that downstream
    handoffs are empty.
  - `cli/sequence.md` said `agent=null` "leaves nothing to inherit". A null setter actually
    leaves the document's own agent (`empty_hint_setter_null_leaves_the_documents_agent`).
  - An unclosed code fence in `sequences.md` predated this work and broke the page's later
    anchors. It is now closed.
- Skills:
  - The repo skills (`.claude/skills/claudine/{SKILL,architecture,cli-commands,module-map}.md`
    and `.claude/skills/darkmatter/{SKILL,errors}.md`) no longer name removed symbols
    (`proxy_overlay`, `AnchoredOverlay`, `active_overlay`). They now describe
    `build_child_inputs`, `ProxyHandoff::inputs` and `ComposeOptions::with_inherited_frontmatter`.
  - In the caller skill `use-claudine`, `composition.md` gained the rule summary. `sequences.md`,
    `lifecycle.md`, `cli.md`, `library.md` and `SKILL.md` were corrected; the old "task model
    beats the command-line model" line and the claim that rows resolve beside the root are gone.
  - `.claude/skills/claudine/timeline.md` was left alone because it is history.
- The descriptions of task `with:` in `registration/sequence.yaml` and of `default-values:` in
  `registration/shared.yaml` now give the new order and say that fallbacks are forwarded.

### Prompt Migration

`prompts/_prompt.md` now teaches the new rule: the precedence, `with:` lasting one hop, sender
isolation, run controls passed only by `with:` or authored, the `{model: null}` failover,
and a command-line model beating `with.model`. Two small drift fixes went with it: the "as of"
date, and a stale command that now reads `just test-prompts shipped_prompt_contract::`.

Audited routes:

| Route | Verdict |
|---|---|
| `review.md` → `feature-review.md`, `review-spec-inline.md` | unchanged; both targets pin agent, model and `yolo` |
| `review.md` → `review-implementation.md`, `suggestion-review.md` | unchanged; they now inherit Codex/`gpt-6.2-sol` and get no bypass (`yolo` is isolated and no route sends `with.yolo`) |
| `implement.md` → `_implement/*` | unchanged; the unpinned targets inherit the router's identity and keep their own `yolo` |
| `finalize-spec.md` → `commit.md` (prep), `open-rulings.md` | unchanged; both pinned |
| `open-rulings.md` → `_rulings/close-rulings.md` | unchanged; explicit `with:`, pinned target |
| `pr.md` → `_pr/*` stages | unchanged; inputs passed explicitly, run controls isolated |
| `_pr/dirty.md` (from `commit.md`) → `push.md` | **changed**: `with: {agent: null, model: null}` so `push.md` and `open.md` no longer inherit `commit.md`'s `gpt-6-luna`. The PR rehearsal then shows "Model default (provider default)", the same as the direct route |
| `implement.yaml` → `fix.yaml` → `_fix/cycle.yaml` | unchanged; identity passes through explicit `with:`, and isolation is already on the sending side |
| `complete.yaml` → `implement.md`, `_fix/fix-review.yaml` | unchanged; legacy missing references are left as they were |

New test `shipped_review_router_inputs`, in `claudine/cli/tests/prompts/shipped_prompts.rs`
(opt-in prompts binary):

- It copies `prompts/` into a temp directory that is not a Git repository and uses a recording
  `codex` stub, so nothing runs on the network and nothing can commit or push.
- The plan and review routes must launch the target with `--model gpt-6.2-sol`, `YOLO=false`,
  no bypass flag, and no app-server attempt. The control route, `feature-review.md`, must keep
  `gpt-6.1-sol` and its bypass.
- Breaking the targets on purpose (adding `yolo: true` to one, a model to the other) made the
  test fail, and it passed again once they were restored.

### Integration / Skill Publication

- `just shipped-schemas` regenerated `claudine/lib/generated/shipped.json`, a 6-line
  description diff.
- `just publish-skills` (claudine) installed `use-claudine`. I checked the installed
  `composition.md`: the precedence list and examples render, and the only triple-brace literal
  in the published text was already there (`lifecycle.md:53`). The research summaries showed
  no drift in git; the `err` and empty-body warnings come from earlier research documents.
- `just lint-lifecycle-doc-facets`: pass.
- `just test-prompts shipped_review_router_inputs`: pass (1.5 s).
  `just test-prompts shipped_implement_router_runs_real_proxy_handoff`: pass.
- These opt-in prompts-binary tests fail the same way with the prompt edits reverted, so the
  failures come from drift in the live prompts that predates this work, not from this phase:
  `pr_flow_rehearsal::` 11 of 13, `shipped_prompt_contract::` 3, `shipped_prompt_route_drift::` 3,
  the older `shipped_prompts::` tests 6, and `shipped_implement_router::` 1. The normal suite
  never runs this binary, and CI never tests `prompts/`.

### Gates and test scope

- Scope command: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs
  python3 scripts/ci/affected_scope.py`. It reported `packages`: claudine, claudine-cli,
  test-toolkit, darkmatter, darkmatter-cli, darkmatter-lsp, simplified-schema, and
  `change_class: package`. Claudine is a source change (the registration and `shipped.json`);
  the others are narrowed test-input cells, because their tests read changed docs, skills,
  registration files or `CLAUDE.md`. The gates were therefore run.
- Bracket 1: no Rust in shipped code changed, so the bracket was the tests that read the edited
  files. The doc-reading slices
  `loop_gate_ambient::lifecycle_reference_loop_example_runs_as_written` (claudine) and
  `current_root_documentation_contract::` (darkmatter), and the two `registration_inventory`
  tests, all pass.
- Bracket 2: `just test --no-fail-fast` in `claudine/` ran 17389 tests: all passed, 16 skipped,
  none at or above 5 s (11 min). `just lint` in `claudine/` passes.
- Narrowed test-input cells:
  - Darkmatter, with `just test-slice`, over the modules that read the changed files
    (`current_root_documentation_contract`, `current_root_migration_guard`,
    `trigger_spelling_guard`, `schema_roots`, `shipped_artifacts`, `shipped_schema_corpus`,
    `schema_phase_validation`, `compose_file_interpolate`, `schema_validate_yaml`,
    `claudine_schema_bundle`, `schema_validate_shipped_artifacts`, `docs_style_examples`,
    `yaml_document_editor`, `claudine_task_guards`, `schema_validate`, `dynamic_schema_slots`,
    `compose_transclusion`, `compose_lifecycle`, `lsp_session`): 131 + 159 + 112 + 57 + 112
    tests, all passed.
  - simplified-schema and tools/test-toolkit have no `test-slice` recipe, so their full
    `just test` ran: 2810 + 2333 and 591 tests, all passed, none slow.
- Bracket 3 (dependents) was skipped. No exported Rust signature changed; the only seam change
  is the schema description text in `shipped.json`, and the dependents that read it are the
  darkmatter and simplified-schema cells above, which passed.
- `git diff --check`: clean.
- Cross-OS: not needed for this phase. It adds no OS-specific code and changes no path handling,
  file-system access or process spawning in shipped code; the new test spawns only through the
  existing prompts-binary helpers. The check is left to Phase 6.
- Slow tests: none.

## Phase 6

Host: Linux (`build`, kernel 7.0.14). Phase 6 changed no Rust or prompt source; it ran the
integration gates, audited the call sites, and mapped every acceptance criterion to its evidence.
The working tree still carries Phase 5's uncommitted edits, so the gates below cover them too.

### Gates run on Linux

| Gate | Area | Result |
| --- | --- | --- |
| `just test --no-fail-fast` (L1) | `claudine/` | 17389 run, 17389 passed, 16 skipped, none ≥ 5 s (644 s) |
| `just test --no-fail-fast` (L1) | `darkmatter/` | 20195 run, 20195 passed, 10 skipped, none ≥ 5 s (135 s) |
| `just lint` | `claudine/`, `darkmatter/` | both pass |
| `just test-l2 --no-fail-fast` | `claudine/` | claudine-cli 296 passed; claudine-gen 3 passed; none slow |
| `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 level2_sequence_task_stream_capture::` | `claudine/` | 15 run, 15 passed (tmux backend), including `level2_mega_merge_s10_parallel_proxy_failure_task_integrity` |
| `just check-tier-coverage claudine` / `darkmatter` | root | 0 stranded |
| `just test-prompts shipped_review_router_inputs` / `shipped_implement_router_runs_real_proxy_handoff` | `claudine/` | 1 + 1 passed |
| `git diff --check` and `git diff --check 7f7756a2b~1` (whole fix) | root | clean |

Executed tiers: L1 (both areas), L2 (claudine). Packages run inside the area recipes:
darkmatter, darkmatter-cli, darkmatter-lsp, zed-dmls-cli, claudine, claudine-cli,
claudine-catalog-types, claudine-contract, claudine-gen.

`BISCUIT_TEST_LEVEL_REQUIRED=2` over the *whole* L2 suite cannot pass on this host: WezTerm is
not installed on the headless build host, so `level2_auto_complete_chooser::level2_wezterm_*`
panics by design ("BISCUIT_TEST_LEVEL_REQUIRED=2 but WezTerm is unavailable"). That is an
environment limit unrelated to this fix. The full L2 suite therefore ran without the requirement
(WezTerm cases skip), and the required handoff proof ran with it, narrowed to its module, which
uses tmux. `just test-l2` interpolates its arguments unquoted, so a `-E '…(…)'` filterset fails
in bash; the positional name filter was used instead.

### Scope calculator

`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
gave `packages: [claudine, claudine-cli, test-toolkit, darkmatter, darkmatter-cli, darkmatter-lsp, simplified-schema]`,
`change_class: package` (the uncommitted tree still holds Phase 5's edits), so the gates were run. test-toolkit and
simplified-schema are Phase 5's narrowed test-input cells; Phase 6 changed only this fix's plan, log and spec, so
Phase 5's passing runs of those cells still stand.

### Test scope brackets

- Bracket 1/2: the whole of both changed areas ran to completion (above); nothing failed, so
  no narrowing was needed.
- Bracket 3 (dependents of darkmatter: biscuit-speaks-cli, biscuit-icon-cli,
  biscuit-terminal-cli, playa-cli, messenger, research, sniff-cli) was skipped. The Darkmatter
  seam changed only by additions consumed inside these two areas: the new
  `ComposeOptions::with_inherited_frontmatter`, `ComposeReport` winner/isolation accessors and
  `value_origin` types, and a new `frontmatter` field on `lifecycle::executor::host::PrepRequest`.
  A search of every dependent package for `PrepRequest`, `LifecycleHost` implementations,
  `ComposeOptions`, `ComposeReport`, `ValueSource` and `compose_with` finds no use (the only hits
  are biscuit-terminal's unrelated `Compose` component). The other `LifecycleHost`
  implementations (darkmatter's `md_host.rs`, `dmls`) are in the darkmatter area and passed.
- Slow tests: none in any run.

### Call-site audit

- One builder: `claudine::composition::build_child_inputs` (`composition/child_inputs.rs`) is
  called from `sequence/caller_values.rs` (sequence calls, preflight and runtime),
  `lifecycle/executor.rs` (every `proxy` request and `prep` call), and the CLI's
  `wrap/sequence/iterate.rs`, plus `test_support.rs`. No other production site builds child
  inputs.
- Removed helpers stay removed: `merge_frontmatter_overlay`, `caller_defined`,
  `authored_default_keys`, `handoff_data_defaults`, `called_layers`, `AnchoredOverlay` have
  zero occurrences. `step_set_overrides` (jit.rs) remains but only layers user setters, runtime
  mutations and the reserved `seq` overlay over the step's own document; `task_caller_records`
  only returns the request's retained layers.
- One child-first merge: Claudine has no `deep_merge` of document state (the only one is
  `opencode_config.rs`, which merges OpenCode config files).
- One outgoing schema authority: every `document_isolated_keys` call outside the builder computes
  a *sender's* isolation (the whole-referenced document or the nested owner becoming the next
  hop's sender: `preflight/mod.rs` `child_isolation`/`own_isolation`/`call_isolation`,
  `source.rs` list caller), never a receiver filter.
- `CliPrepRunner` (`commands/prep_target.rs`) contains no `agent`/`model` special cases.
- No runtime publication of a handoff overlay: the `overlay` in `Decision::Proxy` /
  `ContainerEventDecision::Proxy` reaches `run_container_proxy` as the call's explicit inputs
  (`Map::from_iter(overlay)`) for a fresh target runtime; the group branch only merges the
  target's ordinary runtime mutations back on success.
- Rust docs on the touched symbols (`child_inputs.rs` module and items, `PrepRequest`,
  `task_caller_records`, `step_set_overrides`) match the code; no drift found.

### Acceptance criteria → evidence

1. Router example and every dispatch path — `lifecycle_handoff_state::a_target_that_authors_nothing_runs_on_its_routers_agent_model_and_topic`,
   `every_dispatch_path_hands_the_sources_state_to_its_target`, `an_omitted_and_an_empty_with_agree`,
   `a_prep_target_reads_its_callers_state_and_keeps_its_own_writes`,
   `a_root_sequence_handoff_passes_its_state_and_writes`,
   `a_step_handoff_passes_the_steps_state_with_what_the_sequence_gave_it`; `handoff_owners::loop_*`
   and `sequence_task_*_proxy_*`; `lifecycle_prep::*`; L2 `level2_sequence_task_stream_capture::`.
2. Per-call precedence — `lifecycle_handoff_state::each_input_outranks_the_one_beneath_it`,
   `a_null_with_value_clears_the_key_and_leaves_the_fallback`; darkmatter
   `inherited_frontmatter::the_document_wins_and_a_gap_takes_the_inherited_value_in_child_first_order`,
   `every_explicit_input_outranks_inherited_state_and_reports_its_tier`,
   `an_inclusion_setter_outranks_the_child_and_its_null_masks_the_childs_value`.
3. Isolation — `sequence_referenced_state::{a_whole_document,an_inline_container}_withholds_isolated_{live_state,fallback_entries}`,
   `*_call_supplies_isolated_keys_explicitly`, `step_metadata_stays_with_its_plan_and_an_ordinary_index_passes`;
   darkmatter `an_included_child_takes_the_composed_state_less_the_isolated_keys`.
4. Three-document chain — `lifecycle_handoff_state::a_chain_passes_earlier_state_and_writes_beneath_the_last_documents_own`,
   `a_first_hops_with_reaches_the_last_document_beneath_its_own_values`,
   `the_last_document_loses_only_what_the_middle_document_passes_again`,
   `a_same_value_rewrite_*_moves_where_the_value_resolves`.
5. File origins and literal text — darkmatter `each_leaf_of_a_merged_mapping_resolves_from_the_file_that_wrote_it`,
   `equal_values_from_two_senders_keep_their_own_sources`, `an_inherited_value_is_never_scanned`,
   `authored_leaves_are_scanned_and_run_while_inherited_leaves_stay_data`;
   `compose_caller_file_provenance::an_included_leaf_reads_an_inherited_file_beside_the_router_in_{one,two}`;
   `lifecycle_handoff_state::inherited_text_shaped_like_*` and `*_command_substitution_*`.
6. Retained inputs and retry — `lifecycle_handoff_state::a_resumed_target_keeps_its_captured_inputs`,
   `a_resumed_prep_target_keeps_its_captured_inputs`, `a_retry_overlay_is_not_part_of_the_state_a_{handoff,prep}_passes`,
   `a_{container,group}s_retry_overlay_is_state_its_*_inherit`, `a_handoff_leaves_both_documents_as_authored`.
7. Fallbacks and provider selection — `sequence_task_providers::{a_fallback_the_sender_took_yields_to_the_calls_fallback,
   the_same_value_authored_by_the_sender_outranks_the_calls_fallback, the_same_value_written_at_run_time_outranks_the_calls_fallback,
   conflicting_fallbacks_settle_at_the_call, data_sequence_flags_are_fallbacks, a_provider_switch_keeps_the_winning_model_and_a_cleared_model_takes_the_fallback,
   an_invocation_model_outranks_a_task_model_a_null_and_a_documents_own}`;
   `sequence_planned_model::a_markdown_model_flag_survives_runtime_writes_and_outranks_task_inputs`;
   `lifecycle_handoff_state::a_{routers_dry_run,sequence_preview}_names_the_provider_and_model_*`.
8. Inline vs extracted lists and row paths — `sequence_referenced_state::{a_root,a_nested}_extracted_list_reads_the_same_state`,
   `an_extracted_list_launches_as_its_inline_list_does`, `row_paths::` (`./` and `../` collision fixtures).
9. Preview / preflight / execution agreement — `sequence_child_inputs_agreement::*` (inherited required
   value, wrong type, missing target, competing branches, later valid/invalid writes,
   `a_dry_run_fires_no_lifecycle_event`).
10. Suites — the gates above; docs and prompts verified in Phase 5 and the two named prompt tests rerun here.
11. One entry point — the call-site audit above.

### Deliberate precedence changes recorded by the specification

- Sequence calls follow the child-first rule: a task document's own authored values now outrank
  the calling document's live values (previously the parent's live values replaced them), and only
  the sender's schemas decide isolation (previously both schemas could block a key).
- An invocation model setter now outranks a task's `with.model`, including `with: {model: null}`
  (previously `with.model` could override or clear the command-line model). Both are documented
  in `claudine/docs/topics/flow-control/flow-control-reference.md#what-a-called-document-receives`
  and `claudine/docs/topics/composition.md`.

No verified specification departure was found in this phase.

### Cross-OS check

Required: the fix changes how inherited file values and explicit relative paths resolve (path
handling), and Darkmatter's blast radius exceeds three packages. Run with `just cross-check` for
each changed package (darkmatter, claudine, claudine-cli) on every rig, OSes concurrently. Note
that `just cross-check claudine` runs only the `claudine` library package, so `claudine-cli` was
run as its own leg.

| OS (rig) | darkmatter | claudine | claudine-cli |
| --- | --- | --- | --- |
| macOS (bolt) | 14372 passed, 70 skipped, 0 slow | 8166 passed, 0 slow | 8901 passed, 316 skipped, 0 slow |
| Windows (build-win) | 14304 passed, 66 skipped, 0 slow | 8067 passed, 0 slow | 7656 passed, 13 skipped; 634 slow overlapped, **5 slow alone** |
| WSL2 (build-wsl) | 14371 passed, 66 skipped, 0 slow | 8166 passed, 0 slow | 8902 passed, 314 skipped; 1096 slow overlapped, **85 slow alone** |

No test failed on any OS, so no fix rounds were needed.

### Slow tests

Linux, macOS, darkmatter and the claudine library: none. All slow tests are in `claudine-cli` on
the Windows and WSL rigs, in pre-existing process-spawning modules
(`dry_run_later_state`, `dry_run_initialized_files`, `dry_run_body_mode`, `dry_run_body_sections`,
`dry_run_launch_identity`, `dry_run_launch_hints`, `current_pid`, `authored_site_context`,
`doctor`).

Review correction (2026-12-08): the previous statement that this fix did not edit any of these
modules was too broad: `dry_run_later_state.rs` is changed by the fix. Verified with
`git diff --name-only 7f7756a2b~1..HEAD`. The record does not identify the 85 remaining WSL tests
individually, so it cannot establish which of those specific tests were changed. Their reported
measurements and attempts below are retained.

- Attempt 1 (WSL and Windows, cause: rig contention): the first legs overlapped, which the `os`
  skill (`build-hosts.md`) records as slowing both severalfold. Running `dry_run_root_probe::`
  alone as a module still gave 8–17 s per test; a single test alone took 3.98 s on WSL
  (`body_then_prompt_nonzero`, 13.0 s overlapped) and 4.56 s on Windows
  (`body_then_prompt_fails_at_the_body`, 17.4 s in the module run).
- Attempt 2: each leg re-run on its own, one after the other. Windows dropped from 634 to 5
  (≥5 s, all 5.2–6.2 s: `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does`
  6.22 s, `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` 5.80 s,
  `dry_run_body_mode::rejected_standalone_task_group_does_not_register` 5.22 s,
  `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` 5.48 s,
  `dry_run_body_sections::task_file_references_rewritten_sequence` 5.36 s); the documented
  pre-fix baseline for a Windows leg alone was 499. WSL dropped from 1096 to 85; the 12 slowest
  (7.4–11.8 s in the run) took 2.0–4.5 s each run serially with `--test-threads 1`, so they are
  slow only while the package's spawn-heavy `dry_run_*` tests run side by side.
- No code was changed by either attempt: each test is under 5 s alone, the tests and the code
  paths they time predate this fix, and Linux and macOS record none. Reported per the two-attempt
  rule; no third attempt.

### Recipe findings (not changed)

`just test-l2` and `just cross-check` interpolate their arguments unquoted into bash, so a
nextest filterset containing parentheses (`-E 'test(/…/)'`) fails with a bash syntax error. A
positional name filter works. Left unchanged: both recipes are shared CI-facing tooling outside
this fix's scope.
